//! One multiplayer turn, both sides (plans 4.3 and 4.10): commit, reveal,
//! the turn's orders, and the hash check.
//!
//! * Each client sends `Commit` for its orders.
//! * The host collects every commit, then sends each client everyone
//!   else's commits (its own included) and `RevealRequest`. Nobody sees
//!   orders before every commit is in.
//! * Each client sends `Reveal`. The host checks every reveal against its
//!   commit and sends `TurnOrders` with all of them.
//! * Every machine checks the reveals against the commits it saw, runs
//!   the turn, and the clients send `StateHash`. The host compares each
//!   with its own and answers `TurnOk`, or names the machine that differs.
//!
//! Chat (plan 6.6) runs beside the turns. A client sends `Chat` with who
//! it is for; the host passes it on to each player it is for (everyone,
//! one empire, or those with a treaty or at war with the sender) as
//! `Chat` with `Recipients::One(sender)`, so the receiver knows who wrote
//! it. Lines may come in the middle of a turn's messages and are set
//! aside as [`Heard`]; between turns [`host_listen`] and
//! [`client_listen`] read them, and a turn message that comes early is
//! kept for the turn.
//!
//! Every machine sends `Heartbeat` every two seconds from the game's start,
//! whatever it is doing ([`Connection::stay_heard`]). The host drops a
//! player it hears nothing from for a minute ([`Seat::silence`]),
//! during a turn or between turns, and a client gives up a host silent for
//! [`HOST_SILENCE`]. Only time spent listening counts ([`Quiet`]). After
//! [`HOST_QUIET`] the others hear that they are waiting for a silent player.
//!
//! The host passes each commit on as it comes, so that everyone can show
//! who has ended their turn ([`News`]).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4a6350: Waits for every player's key (PCMDBUFK) before orders are read; the port's reveal
//   step.
// - 0x6fb020: The host passes each event on to its recipients but itself.

use crate::battles::{client_round, host_round, needed, BattleSide, NoBattles, Round};
use crate::commit::{commit_hash, new_salt, reveal_matches};
use crate::conn::{Connection, NetError};
use crate::message::{Digest, Message, Recipients};
use crate::session::{Quiet, DROP_AFTER};
use moo3_core::EmpireId;
use moo3_sim::desync::{compare, Divergence};
use moo3_sim::diplomacy::Stance;
use moo3_sim::{CommandBuffer, Controller, GameState, TurnReport};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Why a turn did not finish.
#[derive(Debug)]
pub enum TurnError {
    Net(NetError),
    /// An empire's reveal did not match its commit.
    Cheat {
        empire: u8,
    },
    /// A machine's state came out different after the turn.
    Desync {
        empire: u8,
        divergence: Divergence,
    },
    /// The host said a machine desynced; a `Resync` follows (4.6).
    HostSaysDesync,
    /// The host lost its last player before the turn's orders were in, and
    /// wants to look for them first ([`BattleSide::alone`]).
    Alone,
}

impl std::fmt::Display for TurnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TurnError::Net(e) => write!(f, "{e}"),
            TurnError::Cheat { empire } => {
                write!(f, "empire {empire}'s orders do not match its commit")
            }
            TurnError::Desync { empire, divergence } => write!(
                f,
                "empire {empire} desynced on turn {}: {:?}",
                divergence.turn, divergence.parts
            ),
            TurnError::HostSaysDesync => write!(f, "the host found a desync"),
            TurnError::Alone => write!(f, "the last other player is lost"),
        }
    }
}

impl std::error::Error for TurnError {}

impl From<NetError> for TurnError {
    fn from(e: NetError) -> Self {
        TurnError::Net(e)
    }
}

pub(crate) fn unexpected(m: Message) -> TurnError {
    TurnError::Net(NetError::Unexpected(Box::new(m)))
}

/// A client connection and the empire it plays.
#[derive(Debug)]
pub struct Seat {
    pub conn: Connection,
    pub empire: u8,
    /// Turn messages read early (between turns, while listening for
    /// chat), oldest first.
    pub held: Vec<Message>,
    /// How long nothing has come from this player.
    quiet: Quiet,
    /// How long they may say nothing before they count as gone
    /// ([`DROP_AFTER`]; heartbeats come every
    /// [`HEARTBEAT_EVERY`](crate::HEARTBEAT_EVERY)).
    pub silence: Duration,
    /// How long they may say nothing before the others hear of it
    /// ([`HOST_QUIET`]).
    pub patience: Duration,
    /// Whether the others have heard that they say nothing.
    told_quiet: bool,
}

impl Seat {
    /// A player in the game that starts now: the host says it is there from
    /// here on.
    pub fn new(mut conn: Connection, empire: u8) -> Seat {
        conn.stay_heard();
        conn.plays_with(empire);
        Seat {
            conn,
            empire,
            held: Vec::new(),
            quiet: Quiet::new(Instant::now()),
            silence: DROP_AFTER,
            patience: HOST_QUIET,
            told_quiet: false,
        }
    }

    /// Says, also once this seat is gone, whether its player left on purpose
    /// ([`crate::conn::Farewell`]) and was not just lost.
    pub fn goodbye(&self) -> Arc<AtomicBool> {
        self.conn.goodbye()
    }

    /// Read the next message, waiting at most `silence`: a player who
    /// says nothing for that long is gone (a timed-out read, which
    /// [`host_turn_heard`] drops). Only a player already gone has a
    /// message cut by it. One who says goodbye is gone too.
    fn recv(&mut self) -> Result<Message, NetError> {
        while !self.conn.ready(LOOK)? {
            if self.silent() {
                return Err(too_quiet());
            }
        }
        self.conn.set_timeout(Some(self.silence));
        let m = self.conn.recv();
        self.conn.set_timeout(None);
        if m.is_ok() {
            self.quiet.heard(Instant::now());
        }
        m
    }

    /// Whether the others have been told that this player says nothing.
    pub fn is_quiet(&self) -> bool {
        self.told_quiet
    }

    /// Nothing is there from them now: whether that has been so for longer
    /// than `silence`.
    fn silent(&mut self) -> bool {
        self.quiet.nothing(Instant::now()) > self.silence
    }
}

/// A chat line this machine's player is to see: the sender's empire and
/// what they wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub from: u8,
    pub text: String,
}

/// What a machine learns about the other players beside the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    /// `empire`'s player has ended turn `turn`: their commit is in.
    Ended { turn: u32, empire: u8 },
    /// `empire`'s player is gone.
    Left { empire: u8 },
    /// `empire`'s player is back.
    Back { empire: u8 },
    /// Where `empire`'s player is now, for this machine to find them.
    At { empire: u8, ip: IpAddr },
    /// `empire`'s player, the `host` or another, has said nothing for
    /// [`HOST_QUIET`].
    Silent { empire: u8, host: bool },
    /// They say something again.
    Answers { empire: u8 },
    /// The host is gone, and `empire`'s player hosts the game now.
    Hosts { empire: u8 },
    /// The host is gone, with an empire that still stood, and nobody else is
    /// left: this machine goes on by itself. `open` when players can join it again.
    Alone { open: bool },
    /// This machine hosts alone and could not be joined; now it can.
    Open,
    /// This host stood still for a while. Its players are gone, but nobody
    /// plays on without it.
    Woke,
}

impl News {
    /// The news a message from the host at `conn` holds, if it is news.
    pub(crate) fn of(m: &Message, conn: &Connection) -> Option<News> {
        Some(match *m {
            Message::Commit { turn, empire, .. } => News::Ended { turn, empire },
            Message::PlayerLeft { empire } => News::Left { empire },
            Message::PlayerJoined { empire } => News::Back { empire },
            Message::PlayerQuiet { empire, quiet } => match quiet {
                true => News::Silent {
                    empire,
                    host: false,
                },
                false => News::Answers { empire },
            },
            Message::PlayerAt { empire, ip } => News::At {
                empire,
                ip: seen_from_here(ip, conn.peer().ok().map(|a| a.ip())),
            },
            _ => return None,
        })
    }
}

/// Where a player is that the `host` sees at `ip`: one on the host's own machine
/// is where the host is.
fn seen_from_here(ip: IpAddr, host: Option<IpAddr>) -> IpAddr {
    host.filter(|_| ip.is_loopback()).unwrap_or(ip)
}

/// How long a client hears nothing from the host before it counts as gone.
pub const HOST_SILENCE: Duration = Duration::from_secs(60);
/// How long a machine hears nothing from another before its player is told so
/// ([`BattleSide::host_quiet`], [`News::Silent`]): five heartbeats missed.
pub const HOST_QUIET: Duration = Duration::from_secs(10);

/// How long a machine waiting for the others looks for messages before it
/// looks at what its own player says.
const LOOK: Duration = Duration::from_millis(20);

pub(crate) fn too_quiet() -> NetError {
    NetError::Io(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "no word for too long",
    ))
}

/// Whether empire `e` is one of `to` for a line from `from`. Allies are
/// those with a treaty in force, enemies those at war.
pub fn hears(state: &GameState, from: u8, to: Recipients, e: u8) -> bool {
    if e == from {
        return false;
    }
    let stance = || {
        state
            .diplomacy
            .relation(EmpireId(from.into()), EmpireId(e.into()))
            .map(|r| r.stance)
    };
    match to {
        Recipients::All => true,
        Recipients::One(x) => x == e,
        Recipients::Allies => stance() == Some(Stance::Treaty),
        Recipients::Enemies => stance() == Some(Stance::War),
    }
}

/// The host passes on a line from empire `from` to everyone it is for:
/// the seats over the network, and the host's own player (`me`) through
/// `heard`.
fn relay(
    seats: &mut [Seat],
    state: &GameState,
    me: Option<u8>,
    (from, to, text): (u8, Recipients, &str),
    heard: &mut Vec<Heard>,
) -> Result<(), TurnError> {
    for s in seats.iter_mut() {
        if hears(state, from, to, s.empire) {
            // A player who is gone is found and dropped when next read.
            let _ = s.conn.send(&Message::Chat {
                to: Recipients::One(from),
                text: text.to_owned(),
            });
        }
    }
    if let Some(m) = me {
        if hears(state, from, to, m) {
            heard.push(Heard {
                from,
                text: text.to_owned(),
            });
        }
    }
    Ok(())
}

/// The host's own player (empire `me`) says `text` to `to`.
pub fn host_say(
    seats: &mut [Seat],
    state: &GameState,
    me: u8,
    to: Recipients,
    text: &str,
) -> Result<(), TurnError> {
    relay(seats, state, None, (me, to, text), &mut Vec::new())
}

/// Between turns, the host reads the chat waiting on every seat (each
/// waits at most `wait` for something to come) and passes it on. Returns
/// the lines for the host's own player (`me`).
pub fn host_listen(
    seats: &mut Vec<Seat>,
    state: &GameState,
    me: Option<u8>,
    wait: Duration,
) -> Result<Vec<Heard>, TurnError> {
    host_listen_news(seats, state, me, wait, &mut Vec::new())
}

/// [`host_listen`], adding who has ended their turn to `news`.
pub fn host_listen_news(
    seats: &mut Vec<Seat>,
    state: &GameState,
    me: Option<u8>,
    wait: Duration,
    news: &mut Vec<News>,
) -> Result<Vec<Heard>, TurnError> {
    let mut heard = Vec::new();
    let mut i = 0;
    while i < seats.len() {
        match listen_seat(seats, i, state, me, wait, &mut heard, news) {
            Ok(()) => i += 1,
            // A player who is gone is dropped; the next turn hands their
            // empire to the AI.
            Err(e) if dropped(&e) => {
                seats.remove(i);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(heard)
}

/// Reads what seat `i` has sent, waiting at most `wait` while it has no turn
/// message. The others, and `news`, hear when its player falls silent and when
/// they answer again.
pub(crate) fn listen_seat(
    seats: &mut [Seat],
    i: usize,
    state: &GameState,
    me: Option<u8>,
    wait: Duration,
    heard: &mut Vec<Heard>,
    news: &mut Vec<News>,
) -> Result<(), TurnError> {
    // Also with their commit read already: one who goes then is gone at once.
    loop {
        let wait = match seats[i].held.is_empty() {
            true => wait,
            false => Duration::ZERO,
        };
        if !seats[i].conn.ready(wait)? {
            break;
        }
        match seats[i].recv()? {
            Message::Chat { to, text } => {
                let from = seats[i].empire;
                relay(seats, state, me, (from, to, &text), heard)?;
            }
            Message::Heartbeat { .. } => {}
            m => {
                if let Message::Commit { turn, empire, .. } = m {
                    if empire == seats[i].empire {
                        news.push(News::Ended { turn, empire });
                        for s in seats.iter_mut().filter(|s| s.empire != empire) {
                            // Who is gone is found when next read.
                            let _ = s.conn.send(&m);
                        }
                    }
                }
                seats[i].held.push(m);
            }
        }
    }
    // A player whose machine has gone quiet (no heartbeat) is gone.
    if seats[i].silent() {
        return Err(too_quiet().into());
    }
    let s = &mut seats[i];
    let quiet = s.quiet.so_far() >= s.patience;
    if std::mem::replace(&mut s.told_quiet, quiet) != quiet {
        let empire = s.empire;
        for s in seats.iter_mut().filter(|s| s.empire != empire) {
            // Who is gone is found when next read.
            let _ = s.conn.send(&Message::PlayerQuiet { empire, quiet });
        }
        news.push(match quiet {
            true => News::Silent {
                empire,
                host: false,
            },
            false => News::Answers { empire },
        });
    }
    Ok(())
}

/// Takes out seat `i`, whose player is gone, and tells the others.
pub(crate) fn lose_seat(seats: &mut Vec<Seat>, i: usize, side: &mut dyn BattleSide) {
    let empire = seats.remove(i).empire;
    for s in seats.iter_mut() {
        // Who is gone is found when next read.
        let _ = s.conn.send(&Message::PlayerLeft { empire });
    }
    side.news(News::Left { empire });
}

/// Sends each player what `of` makes for them. Who cannot be reached loses
/// their seat.
fn send_each(
    seats: &mut Vec<Seat>,
    side: &mut dyn BattleSide,
    of: impl Fn(&Seat) -> Vec<Message>,
) -> Result<(), TurnError> {
    let mut i = 0;
    while i < seats.len() {
        let words = of(&seats[i]);
        match words.iter().try_for_each(|m| seats[i].conn.send(m)) {
            Ok(()) => i += 1,
            Err(NetError::Io(_)) => lose_seat(seats, i, side),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// Waits until every player has sent their next turn message, listening to all
/// of them at once: two who are silent hold the others up no longer than one.
/// Who is gone loses their seat; `stops` as for [`read_seats`].
fn hear_all(
    seats: &mut Vec<Seat>,
    state: &GameState,
    me: Option<u8>,
    stops: bool,
    heard: &mut Vec<Heard>,
    side: &mut dyn BattleSide,
) -> Result<(), TurnError> {
    while seats.iter().any(|s| s.held.is_empty()) {
        read_seats(seats, state, me, LOOK, stops, heard, side)?;
    }
    Ok(())
}

/// Between a turn's messages, the host reads once what each player has sent,
/// waiting at most `wait` for each. A player who is gone loses their seat, and
/// the others hear of it while they wait. With `stops`, a host that has lost
/// its last player may stop the turn for it ([`BattleSide::alone`]): only until
/// the turn's orders are known.
fn read_seats(
    seats: &mut Vec<Seat>,
    state: &GameState,
    me: Option<u8>,
    wait: Duration,
    stops: bool,
    heard: &mut Vec<Heard>,
    side: &mut dyn BattleSide,
) -> Result<(), TurnError> {
    let mut i = 0;
    while i < seats.len() {
        let mut news = Vec::new();
        match listen_seat(seats, i, state, me, wait, heard, &mut news) {
            Ok(()) => i += 1,
            Err(e) if dropped(&e) => {
                if stops && seats.len() == 1 && side.alone() {
                    seats.clear();
                    return Err(TurnError::Alone);
                }
                lose_seat(seats, i, side);
                continue;
            }
            Err(e) => return Err(e),
        }
        for n in news {
            side.news(n);
        }
    }
    Ok(())
}

/// Lets in who comes back while the host waits for commits: they hear who has
/// ended the turn, and everyone that they are back. What they ended before they
/// left counts no more.
fn seat_returned(
    seats: &mut Vec<Seat>,
    state: &GameState,
    me: Option<u8>,
    commits: &mut BTreeMap<u8, Digest>,
    side: &mut dyn BattleSide,
) {
    let before = seats.len();
    side.let_in(seats, state);
    for i in before..seats.len() {
        let empire = seats[i].empire;
        commits.remove(&empire);
        let there: Vec<u8> = seats.iter().map(|s| s.empire).chain(me).collect();
        for (&empire, &hash) in commits.iter().filter(|(e, _)| there.contains(e)) {
            // Who is gone is found when next read.
            let _ = seats[i].conn.send(&Message::Commit {
                turn: state.turn,
                empire,
                hash,
            });
        }
        let silent = seats.iter().filter(|s| s.told_quiet);
        for empire in silent.map(|s| s.empire).collect::<Vec<_>>() {
            let word = Message::PlayerQuiet {
                empire,
                quiet: true,
            };
            let _ = seats[i].conn.send(&word);
        }
        for s in seats.iter_mut() {
            let _ = s.conn.send(&Message::PlayerJoined { empire });
        }
        side.news(News::Back { empire });
    }
}

/// The host waits for every player's commit, adding them to `commits` and
/// passing each on as it comes, with chat both ways meanwhile. A player who is
/// gone loses their seat, and one who comes back gets it again.
fn gather_commits(
    seats: &mut Vec<Seat>,
    state: &GameState,
    me: Option<u8>,
    commits: &mut BTreeMap<u8, Digest>,
    heard: &mut Vec<Heard>,
    side: &mut dyn BattleSide,
) -> Result<(), TurnError> {
    loop {
        let mut missing = false;
        read_seats(seats, state, me, LOOK, true, heard, side)?;
        for seat in seats.iter_mut() {
            if let std::collections::btree_map::Entry::Vacant(slot) = commits.entry(seat.empire) {
                if seat.held.is_empty() {
                    missing = true;
                } else {
                    match seat.held.remove(0) {
                        Message::Commit { turn, hash, .. } if turn == state.turn => {
                            slot.insert(hash);
                        }
                        other => return Err(unexpected(other)),
                    }
                }
            }
        }
        if !missing {
            return Ok(());
        }
        seat_returned(seats, state, me, commits, side);
        for (to, text) in side.said() {
            if let Some(me) = me {
                host_say(seats, state, me, to, &text)?;
            }
        }
    }
}

/// A client's player says `text` to `to`; the host passes it on.
pub fn client_say(conn: &mut Connection, to: Recipients, text: &str) -> Result<(), TurnError> {
    conn.send(&Message::Chat {
        to,
        text: text.to_owned(),
    })?;
    Ok(())
}

/// The host's line as a client hears it.
fn heard_of(to: Recipients, text: String) -> Option<Heard> {
    match to {
        Recipients::One(from) => Some(Heard { from, text }),
        _ => None,
    }
}

/// The next turn message on a client's connection, setting chat aside and
/// telling `side` the news. While it waits, what its player says goes out;
/// a host silent for [`HOST_SILENCE`] is gone.
fn client_recv(
    conn: &mut Connection,
    heard: &mut Vec<Heard>,
    side: &mut dyn BattleSide,
) -> Result<Message, TurnError> {
    let mut quiet = Quiet::new(Instant::now());
    loop {
        for (to, text) in side.said() {
            client_say(conn, to, &text)?;
        }
        if !conn.ready(LOOK)? {
            let silence = quiet.nothing(Instant::now());
            if silence > HOST_SILENCE {
                return Err(too_quiet().into());
            }
            side.host_quiet(silence);
            continue;
        }
        quiet.heard(Instant::now());
        // A connection that has closed is no word from the host.
        let m = conn.recv()?;
        side.host_heard();
        match m {
            Message::Chat { to, text } => heard.extend(heard_of(to, text)),
            Message::Heartbeat { .. } => {}
            m => {
                let news = News::of(&m, conn);
                if let Some(n) = news {
                    side.news(n);
                }
                // A commit is news and a turn message too.
                if news.is_none() || matches!(m, Message::Commit { .. }) {
                    return Ok(m);
                }
            }
        }
    }
}

/// Between turns, a client reads the chat waiting for it (waiting at most
/// `wait` for some). Only news of the other players comes beside it: the
/// host starts a turn only after this client's commit.
pub fn client_listen(conn: &mut Connection, wait: Duration) -> Result<Vec<Heard>, TurnError> {
    let mut quiet = Quiet::new(Instant::now());
    client_listen_news(conn, wait, &mut Vec::new(), &mut quiet)
}

/// [`client_listen`], adding what it learns of the other players to
/// `news`. `quiet` is how long the host has said nothing, which this keeps;
/// one silent for [`HOST_SILENCE`] is gone.
pub fn client_listen_news(
    conn: &mut Connection,
    wait: Duration,
    news: &mut Vec<News>,
    quiet: &mut Quiet,
) -> Result<Vec<Heard>, TurnError> {
    let mut heard = Vec::new();
    while conn.ready(wait)? {
        quiet.heard(Instant::now());
        match conn.recv()? {
            Message::Chat { to, text } => heard.extend(heard_of(to, text)),
            Message::Heartbeat { .. } => {}
            // The others' commits come again when the turn is on.
            m => match News::of(&m, conn) {
                Some(n) => news.push(n),
                None => return Err(unexpected(m)),
            },
        }
    }
    if quiet.nothing(Instant::now()) > HOST_SILENCE {
        return Err(too_quiet().into());
    }
    Ok(heard)
}

/// A turn played over the network: its report and everyone's orders, as
/// a save records them.
#[derive(Debug, Clone)]
pub struct Played {
    pub report: TurnReport,
    pub orders: Vec<CommandBuffer>,
}

/// The host's side of a turn. `mine` is the host's own orders (empire
/// `my_empire`), if it plays one. Returns the turn's report.
pub fn host_turn(
    state: &mut GameState,
    my_empire: Option<u8>,
    mine: Option<CommandBuffer>,
    seats: &mut Vec<Seat>,
) -> Result<TurnReport, TurnError> {
    host_turn_played(state, my_empire, mine, seats).map(|p| p.report)
}

/// [`host_turn`], keeping the turn's orders too.
pub fn host_turn_played(
    state: &mut GameState,
    my_empire: Option<u8>,
    mine: Option<CommandBuffer>,
    seats: &mut Vec<Seat>,
) -> Result<Played, TurnError> {
    host_turn_heard(state, my_empire, mine, seats, &mut Vec::new())
}

/// [`host_turn_played`], passing on chat that comes during the turn and
/// adding the lines for the host's own player to `heard`.
///
/// A player whose connection fails is dropped (plan 4.7): their seat is
/// taken out of `seats` and the turn goes on without them. Every person's
/// empire with no seat (other than the host's own) is handed to the AI by
/// a system order at the head of the turn's orders, which every machine
/// runs, so all of them make the same change. An empire the AI plays that
/// has a seat again (a player rejoined) goes back to its person the same
/// way.
pub fn host_turn_heard(
    state: &mut GameState,
    my_empire: Option<u8>,
    mine: Option<CommandBuffer>,
    seats: &mut Vec<Seat>,
    heard: &mut Vec<Heard>,
) -> Result<Played, TurnError> {
    host_turn_fought(state, my_empire, mine, seats, heard, &mut NoBattles)
}

/// [`host_turn_heard`], with the host's own person in the turn's battles
/// as `side` (plan 4.8, [`crate::battles`]).
pub fn host_turn_fought(
    state: &mut GameState,
    my_empire: Option<u8>,
    mine: Option<CommandBuffer>,
    seats: &mut Vec<Seat>,
    heard: &mut Vec<Heard>,
    side: &mut dyn BattleSide,
) -> Result<Played, TurnError> {
    let turn = state.turn;
    let mut commits: BTreeMap<u8, Digest> = BTreeMap::new();
    let mut revealed: BTreeMap<u8, (CommandBuffer, Digest)> = BTreeMap::new();
    let_go_of_fallen(state, seats);
    // Writing to a player who has left can lose the goodbye they sent.
    read_seats(seats, state, my_empire, Duration::ZERO, true, heard, side)?;
    if let (Some(e), Some(b)) = (my_empire, mine) {
        let salt = new_salt();
        let hash = commit_hash(&b, &salt);
        commits.insert(e, hash);
        revealed.insert(e, (b, salt));
        for s in seats.iter_mut() {
            // Who is gone is found when next read.
            let _ = s.conn.send(&Message::Commit {
                turn,
                empire: e,
                hash,
            });
        }
    }
    gather_commits(seats, state, my_empire, &mut commits, heard, side)?;
    send_each(seats, side, |s| {
        let others = commits.iter().filter(|(&empire, _)| empire != s.empire);
        let commit = |(&empire, &hash): (&u8, &Digest)| Message::Commit { turn, empire, hash };
        let ask = Message::RevealRequest { turn };
        others.map(commit).chain([ask]).collect()
    })?;
    hear_all(seats, state, my_empire, true, heard, side)?;
    for s in seats.iter_mut() {
        let empire = s.empire;
        match s.held.remove(0) {
            Message::Reveal {
                turn: t,
                buffer,
                salt,
                ..
            } if t == turn => {
                if !reveal_matches(&commits[&empire], &buffer, &salt) {
                    return Err(TurnError::Cheat { empire });
                }
                revealed.insert(empire, (buffer, salt));
            }
            other => return Err(unexpected(other)),
        }
    }
    // One buffer for them all: a second from the system would be refused.
    let mut changes = CommandBuffer::new(moo3_sim::Issuer::System, turn);
    let gone = unseated(state, my_empire, seats);
    // A player who rejoined plays their empire again from this turn, and so
    // does one who hosts since: the old host went before that turn.
    let mut back = reseated(state, seats);
    let ai = |e: &u8| {
        let empire = state.empire(EmpireId((*e).into()));
        empire.is_some_and(|x| x.controller == Controller::Ai)
    };
    back.extend(my_empire.filter(ai));
    for (empires, to) in [(gone, Controller::Ai), (back, Controller::Human)] {
        for empire in empires {
            let b = crate::session::controller(empire, to, turn);
            changes.commands.extend(b.commands);
        }
    }
    let mut orders: Vec<(CommandBuffer, Digest)> = Vec::new();
    if !changes.commands.is_empty() {
        orders.push((changes, [0; 32]));
    }
    orders.extend(revealed.into_values());
    send_each(seats, side, |_| {
        let orders = orders.clone();
        vec![Message::TurnOrders { turn, orders }]
    })?;
    let buffers: Vec<CommandBuffer> = orders.into_iter().map(|(b, _)| b).collect();
    let before = state.clone();
    let report = state.advance(&buffers);
    let (report, buffers) = if needed(&report) {
        let mut round = Round {
            before,
            buffers,
            state: state.clone(),
            report,
        };
        host_round(&mut round, seats, my_empire, side, heard)?;
        *state = round.state;
        (round.report, round.buffers)
    } else {
        (report, buffers)
    };
    hear_all(seats, state, my_empire, false, heard, side)?;
    let mut bad = None;
    for s in seats.iter_mut() {
        match s.held.remove(0) {
            Message::StateHash { turn: t, hash } if t == report.turn => {
                if let Some(d) = compare(t, &report.hash, &hash) {
                    bad.get_or_insert((s.empire, d));
                }
            }
            other => return Err(unexpected(other)),
        }
    }
    match bad {
        None => {
            seats.retain_mut(|s| s.conn.send(&Message::TurnOk { turn: report.turn }).is_ok());
            Ok(Played {
                report,
                orders: buffers,
            })
        }
        Some((empire, divergence)) => {
            for s in seats.iter_mut() {
                let _ = s.conn.send(&Message::Desync {
                    turn: report.turn,
                    empire,
                });
            }
            Err(TurnError::Desync { empire, divergence })
        }
    }
}

/// Whether a failure means the other machine is gone (the connection
/// closed or broke), so the game goes on without it: a player without
/// their seat, a host's players with a new host.
pub fn dropped(e: &TurnError) -> bool {
    matches!(e, TurnError::Net(NetError::Io(_)))
}

/// Whether `empire`'s player is out of the game for good: it died, or another
/// empire has its slot since ([`moo3_sim::events::Events::fallen`]).
pub fn fallen(state: &GameState, empire: u8) -> bool {
    let id = EmpireId(empire.into());
    state.empire(id).is_some_and(|e| !e.alive) || state.events.fallen.iter().any(|f| f.empire == id)
}

/// No turn waits for a player whose empire has fallen. They mostly leave by
/// themselves as they hear it; one who is slow to must still get the end of the
/// turn it fell in, which closing the connection at once could lose.
fn let_go_of_fallen(state: &GameState, seats: &mut Vec<Seat>) {
    let (gone, playing) = std::mem::take(seats)
        .into_iter()
        .partition(|s| fallen(state, s.empire));
    *seats = playing;
    let gone: Vec<Seat> = gone;
    for mut s in gone {
        std::thread::spawn(move || {
            let until = std::time::Instant::now() + DROP_AFTER;
            s.conn.set_timeout(Some(DROP_AFTER));
            while std::time::Instant::now() < until && s.conn.recv().is_ok() {}
        });
    }
}

/// The empires the AI plays that a person has a seat for again: players
/// who rejoined.
pub fn reseated(state: &GameState, seats: &[Seat]) -> Vec<u8> {
    seats
        .iter()
        .map(|s| s.empire)
        .filter(|&e| {
            state
                .empire(EmpireId(e.into()))
                .is_some_and(|x| x.controller == Controller::Ai)
        })
        .collect()
}

/// The empires people play that nobody plays any more: still a person's
/// in the state, but neither the host's own nor at a seat.
pub fn unseated(state: &GameState, me: Option<u8>, seats: &[Seat]) -> Vec<u8> {
    state
        .empires
        .iter()
        .filter(|e| e.controller == Controller::Human)
        .map(|e| e.id.0 as u8)
        .filter(|&e| Some(e) != me && !seats.iter().any(|s| s.empire == e))
        .collect()
}

/// A client's side of a turn: send `mine` for `empire`, run the turn with
/// everyone's orders, and have the host check the result.
pub fn client_turn(
    state: &mut GameState,
    conn: &mut Connection,
    empire: u8,
    mine: CommandBuffer,
) -> Result<TurnReport, TurnError> {
    client_turn_played(state, conn, empire, mine).map(|p| p.report)
}

/// [`client_turn`], keeping the turn's orders too.
pub fn client_turn_played(
    state: &mut GameState,
    conn: &mut Connection,
    empire: u8,
    mine: CommandBuffer,
) -> Result<Played, TurnError> {
    client_turn_heard(state, conn, empire, mine, &mut Vec::new())
}

/// [`client_turn_played`], adding the chat that comes during the turn
/// to `heard`.
///
/// Once the turn's orders have come and been run, the turn stands even if
/// the host is lost before it checks the result: every machine the host
/// sent the orders to has played the same turn, and the next contact
/// finds the host gone (when a new host takes over, plan 4.7).
pub fn client_turn_heard(
    state: &mut GameState,
    conn: &mut Connection,
    empire: u8,
    mine: CommandBuffer,
    heard: &mut Vec<Heard>,
) -> Result<Played, TurnError> {
    client_turn_fought(state, conn, empire, mine, heard, &mut NoBattles)
}

/// [`client_turn_heard`], with this machine's person in the turn's
/// battles as `side` (plan 4.8, [`crate::battles`]).
pub fn client_turn_fought(
    state: &mut GameState,
    conn: &mut Connection,
    empire: u8,
    mine: CommandBuffer,
    heard: &mut Vec<Heard>,
    side: &mut dyn BattleSide,
) -> Result<Played, TurnError> {
    let turn = state.turn;
    conn.stay_heard();
    let salt = new_salt();
    conn.send(&Message::Commit {
        turn,
        empire,
        hash: commit_hash(&mine, &salt),
    })?;
    let mut commits: BTreeMap<u8, Digest> = BTreeMap::new();
    loop {
        match client_recv(conn, heard, side)? {
            Message::Commit {
                turn: t,
                empire: e,
                hash,
            } if t == turn => {
                commits.insert(e, hash);
            }
            Message::RevealRequest { turn: t } if t == turn => break,
            other => return Err(unexpected(other)),
        }
    }
    conn.send(&Message::Reveal {
        turn,
        empire,
        buffer: mine,
        salt,
    })?;
    let orders = match client_recv(conn, heard, side)? {
        Message::TurnOrders { turn: t, orders } if t == turn => orders,
        other => return Err(unexpected(other)),
    };
    for (b, salt) in &orders {
        if let moo3_sim::Issuer::Empire(id) = b.issuer {
            let e = id.0 as u8;
            if e != empire && !commits.get(&e).is_some_and(|c| reveal_matches(c, b, salt)) {
                return Err(TurnError::Cheat { empire: e });
            }
        }
    }
    let buffers: Vec<CommandBuffer> = orders.into_iter().map(|(b, _)| b).collect();
    let before = state.clone();
    let report = state.advance(&buffers);
    let (report, buffers) = if needed(&report) {
        let mut round = Round {
            before,
            buffers,
            state: state.clone(),
            report,
        };
        client_round(&mut round, conn, empire, side, heard)?;
        *state = round.state;
        (round.report, round.buffers)
    } else {
        (report, buffers)
    };
    let checked = conn
        .send(&Message::StateHash {
            turn: report.turn,
            hash: report.hash.clone(),
        })
        .map_err(TurnError::from)
        .and_then(|()| client_recv(conn, heard, side));
    match checked {
        Ok(Message::TurnOk { turn: t }) if t == report.turn => Ok(Played {
            report,
            orders: buffers,
        }),
        Err(e) if dropped(&e) => Ok(Played {
            report,
            orders: buffers,
        }),
        Ok(Message::Desync { .. }) => Err(TurnError::HostSaysDesync),
        Ok(other) => Err(unexpected(other)),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_on_the_hosts_machine_is_where_the_host_is() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let host = Some(ip("10.0.0.5"));
        assert_eq!(seen_from_here(ip("127.0.0.1"), host), ip("10.0.0.5"));
        assert_eq!(seen_from_here(ip("10.0.0.9"), host), ip("10.0.0.9"));
        assert_eq!(seen_from_here(ip("127.0.0.1"), None), ip("127.0.0.1"));
    }
}
