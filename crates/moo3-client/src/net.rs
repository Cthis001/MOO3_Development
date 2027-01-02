//! Playing over the network (plan 6.6): gathering the players, then each
//! turn's commit, reveal and hash check on a thread of its own, so the
//! window keeps drawing while the other players finish their turns.
//!
//! The lobby here is the plainest one: the host waits for a number of
//! players, seats them in the order they arrive, and starts. The lobby
//! screens come later.

use moo3_core::EmpireId;
use moo3_net::{
    client_listen_news, client_say, client_turn_fought, fallen, host_listen_news, host_say,
    host_turn_fought, relay, Awake, BattleMove, BattleNews, BattleSide, BattleStep, Caller,
    Connection, GameInfo, Heard, Host, Listing, Lobby, LobbyChoice, Message, NetError, News, Quiet,
    Recipients, RelayRoom, SaveGame, SavedTurn, Settings, StartGame, Stored, Ticket, TurnError,
    Versions,
};
use moo3_sim::{Command, CommandBuffer, GameState, StartPreference, TurnReport};

use crate::choose_race::{senate_pick, SenatePicks};
use crate::net_words;
use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, SendError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// One machine's place in a networked game.
pub enum Role {
    /// The host, with a connection to each other player.
    Host(Vec<moo3_net::turn::Seat>),
    /// Another player, with its connection to the host.
    Guest(Connection),
}

impl Role {
    /// Another player in the game that starts now. The game still has to be
    /// made, or played again up to where it is, which can take longer than the
    /// host waits for a silent player: this says they are there meanwhile.
    fn guest(mut conn: Connection) -> Role {
        conn.stay_heard();
        Role::Guest(conn)
    }

    /// For a guest that has lost its host: how it looks for the game the others
    /// may play on without it. `None` when the host has gone and not this
    /// machine ([`Connection::given_up`]).
    fn look(&self, awake: &Awake) -> Option<Look> {
        let look = Look::new(LOOK);
        if awake.just_back() {
            return Some(look);
        }
        // Nothing came, but this machine was there: it is most likely the
        // host that is gone, and asking once is enough.
        matches!(self, Role::Guest(conn) if conn.given_up()).then(|| Look {
            until: Instant::now(),
            unsure: false,
            ..look
        })
    }
}

/// A game set up over the network: the start message every machine
/// builds the same game from, this machine's empire (as an id) and its
/// connections.
pub struct Joined {
    pub start: StartGame,
    /// [`SaveGame::build`] of the saved game that is resumed, which tells the
    /// rules to try first: every machine must try the same. Else this build's.
    pub build: moo3_net::Digest,
    /// The turns already played, when a saved game is resumed: every
    /// machine plays them again from the start.
    pub turns: Vec<SavedTurn>,
    /// The original's save the game was loaded from, if it was.
    pub original: Option<Vec<u8>>,
    /// The orders this machine's player had given when the game was saved.
    pub waiting: Option<CommandBuffer>,
    /// The Master's notes a resumed game's save says were seen.
    pub notes: Vec<(u32, bool)>,
    /// The state the save holds, to go on from it.
    pub stored: Option<Stored>,
    pub empire: u8,
    /// Whose players are away as this one comes into a game under way: their
    /// empires are the computer's.
    pub away: Vec<u8>,
    pub role: Role,
    /// The host's way back in for players who drop.
    pub door: Option<Box<Door>>,
    /// The room the game meets in, when it goes through a relay.
    pub room: Option<Room>,
}

/// A room on a relay (plan 9.66): the relay's address as typed, and the
/// room's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub relay: String,
    pub code: String,
}

impl Room {
    fn join(&self) -> Result<Connection, NetError> {
        relay::join(relay::parse_relay(&self.relay)?, &self.code)
    }
}

/// Where a host takes players.
pub enum HostAt {
    /// Its own port, for the local network or a known address.
    Port(std::net::TcpListener),
    /// A new room on the relay at this address.
    Relay(String),
}

impl From<std::net::TcpListener> for HostAt {
    fn from(l: std::net::TcpListener) -> HostAt {
        HostAt::Port(l)
    }
}

/// Where a player finds the host.
pub enum JoinAt {
    Address(String),
    Room(Room),
}

impl From<String> for JoinAt {
    fn from(a: String) -> JoinAt {
        JoinAt::Address(a)
    }
}

/// A [`HostAt`] in use: what players come in by.
enum Entrance {
    Port(std::net::TcpListener),
    Room(RelayRoom),
    /// Nobody can come in now: it is tried again at `next`, or not for now.
    Shut {
        at: Way,
        next: Option<Instant>,
    },
}

/// Where an [`Entrance`] is, to open it (again).
#[derive(Debug, Clone)]
enum Way {
    Port(SocketAddr),
    Room { relay: SocketAddr, code: String },
}

impl Way {
    fn open(&self) -> Result<Entrance, NetError> {
        match self {
            Way::Room { relay, code } => RelayRoom::open_as(*relay, code).map(Entrance::Room),
            Way::Port(at) => {
                let listener = std::net::TcpListener::bind(at)?;
                listener.set_nonblocking(true)?;
                Ok(Entrance::Port(listener))
            }
        }
    }

    /// Whether another machine takes players here, or for a port on one of
    /// `machines`. This machine's own entrance has to be shut. Nobody is
    /// seated by it.
    ///
    /// The host in a relay's room is waited for until `until`, [`KNOCK`] at
    /// least.
    fn knock(&self, machines: &[IpAddr], until: Instant) -> Knock {
        self.knock_for(machines, until, KNOCK)
    }

    /// [`knock`](Self::knock), waiting for `port` for the answer at a port.
    fn knock_for(&self, machines: &[IpAddr], until: Instant, port: Duration) -> Knock {
        match self.knock_once(machines, until, port) {
            Knock::Answered => self.still_there(machines, until),
            other => other,
        }
    }

    /// What an answer comes to. A host that is just leaving can still answer
    /// when its players have lost it already: so an answer counts only if
    /// there is one again after [`STILL_THERE`].
    ///
    /// The room of one that has left closes, so one that is only silent then
    /// is there and slow. And when the way to the relay is so slow that
    /// asking again fails, the answer is not forgotten: it is asked once
    /// more, and in the end the answer counts unless the room has closed.
    fn still_there(&self, machines: &[IpAddr], until: Instant) -> Knock {
        let sure = until.max(Instant::now() + LOOK_FOR_THEM);
        loop {
            thread::sleep(STILL_THERE);
            match (self, self.knock_once(machines, Instant::now(), KNOCK)) {
                (Way::Room { .. }, Knock::NoNetwork) if Instant::now() < sure => {}
                (Way::Room { .. }, Knock::NoNetwork) | (_, Knock::Silent | Knock::Taken) => {
                    return Knock::Answered
                }
                (_, other) => return other,
            }
        }
    }

    fn knock_once(&self, machines: &[IpAddr], until: Instant, port: Duration) -> Knock {
        let there: Vec<SocketAddr> = match self {
            Way::Port(at) => machines
                .iter()
                .map(|&m| SocketAddr::new(m, at.port()))
                .collect(),
            Way::Room { relay, .. } => vec![*relay],
        };
        if !there.is_empty() && !there.iter().any(has_route) {
            return Knock::NoNetwork;
        }
        let answers = match self {
            // All at once, so that one that is off costs the others no time.
            Way::Port(_) => thread::scope(|s| {
                let asked: Vec<_> = there
                    .iter()
                    .map(|a| s.spawn(move || ask_at_port(a, port)))
                    .collect();
                asked
                    .into_iter()
                    .filter_map(|a| a.join().ok())
                    .collect::<Vec<_>>()
            }),
            Way::Room { relay, code } => return ask_in_room(*relay, code, until),
        };
        let best = [Knock::Answered, Knock::Taken];
        let best = best.into_iter().find(|k| answers.contains(k));
        best.unwrap_or(Knock::Nobody)
    }
}

/// Whether a host answers at the port `at`.
///
/// The system there takes a connection whatever its game is doing, also when
/// the game stands still. A host's door has a thread of its own ([`Doorman`]),
/// which says at once that this is no way to say hello, unless its computer is
/// very busy.
fn ask_at_port(at: &SocketAddr, wait: Duration) -> Knock {
    let Ok(stream) = TcpStream::connect_timeout(at, KNOCK) else {
        return Knock::Nobody;
    };
    if moo3_net::conn::met_itself(&stream) {
        return Knock::Nobody;
    }
    let answer = Connection::from_stream(stream).and_then(|mut conn| {
        conn.set_timeout(Some(wait));
        conn.send(&Message::Heartbeat { seq: 0 })?;
        conn.recv()
    });
    match answer {
        Err(NetError::Io(e)) if e.kind() == std::io::ErrorKind::TimedOut => Knock::Taken,
        // Cut off, it is just leaving, or was: asking again tells.
        _ => Knock::Answered,
    }
}

/// Whether a host answers in the room `code`, until `until` and for [`KNOCK`]
/// at least from when this machine is in the room.
///
/// Letting it in is up to the relay, which can be slow as well. That says
/// nothing about the network, so only a question that fails does, not one
/// that is still on its way: each ends by itself ([`relay::join`]).
///
/// The relay closes the room of a host that has left, which ends this at
/// once. So while the room is open its host is there, or asleep, and however
/// busy its computer is, it is waited for.
///
/// The relay may keep the room of a host asleep: only a host's answer
/// counts, which is that this is no way to say hello. It comes by several
/// trips over the network and can take long, or get lost: so it is asked
/// again now and then, while the questions before still wait. A question
/// that is cut off says nothing either: the host may not have got through to
/// the relay in time.
fn ask_in_room(relay: SocketAddr, code: &str, until: Instant) -> Knock {
    enum Heard {
        /// A question is in the room.
        Inside,
        CutOff,
        Is(Knock),
    }
    let answer_by = move || until.max(Instant::now() + KNOCK);
    let (tell, answers) = channel::<Heard>();
    // Until when an answer is waited for, once a question is in the room.
    let mut inside: Option<Instant> = None;
    let mut ask = Instant::now();
    // Longer each time: a relay takes only so many who wait in a room.
    let mut pause = KNOCK;
    loop {
        let now = Instant::now();
        if inside.is_some_and(|t| now >= t) {
            // The questions still out end by themselves.
            return Knock::Silent;
        }
        if now >= ask {
            ask = now + pause;
            pause = (pause * 2).min(LOOK_FOR_THEM);
            let (tell, code) = (tell.clone(), code.to_owned());
            thread::spawn(move || {
                let _ = tell.send(match relay::join(relay, &code) {
                    Ok(mut conn) => {
                        let _ = tell.send(Heard::Inside);
                        let wait = answer_by().saturating_duration_since(Instant::now());
                        conn.set_timeout(Some(wait));
                        let answer = conn
                            .send(&Message::Heartbeat { seq: 0 })
                            .and_then(|()| conn.recv());
                        match answer {
                            Ok(Message::Refused { .. }) => Heard::Is(Knock::Answered),
                            _ => Heard::CutOff,
                        }
                    }
                    // There is no such room, or it has just closed.
                    Err(NetError::Refused(_)) => Heard::Is(Knock::Nobody),
                    // The way to the relay is not back yet.
                    Err(_) => Heard::Is(Knock::NoNetwork),
                });
            });
        }
        let next = inside.map_or(ask, |t| ask.min(t));
        match answers.recv_timeout(next.saturating_duration_since(now)) {
            Ok(Heard::Is(Knock::NoNetwork)) if inside.is_some() => {}
            Ok(Heard::Is(k)) => return k,
            Ok(Heard::Inside) if inside.is_none() => inside = Some(answer_by()),
            // If the room has closed, the relay says so now.
            Ok(Heard::CutOff) => ask = ask.min(Instant::now() + KNOCK_AGAIN),
            _ => {}
        }
    }
}

impl Knock {
    /// Whether a machine is there, if only its system answers.
    fn is_there(self) -> bool {
        matches!(self, Knock::Answered | Knock::Taken)
    }
}

/// What came of asking whether another machine hosts ([`Way::knock`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Knock {
    Answered,
    Nobody,
    /// A port took the call, but the game there has said nothing: it stands
    /// still, or its computer is very busy.
    Taken,
    /// The relay's room is open, but its host has not answered in time.
    Silent,
    /// This machine is on no network that leads there, or does not reach the
    /// relay.
    NoNetwork,
}

/// This machine's own address on the network that leads to `there`, if it
/// is on one. Nothing is sent.
fn own_address(there: &SocketAddr) -> Option<IpAddr> {
    let any: IpAddr = match there {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let s = UdpSocket::bind((any, 0)).ok()?;
    s.connect(there).ok()?;
    s.local_addr().ok().map(|a| a.ip())
}

/// Whether this machine has a network that leads to `there`.
fn has_route(there: &SocketAddr) -> bool {
    own_address(there).is_some()
}

/// Looking for a game that may go on without this machine. What it asks
/// with (`knock`) is told until when it may wait for an answer.
#[derive(Debug, Clone)]
struct Look {
    /// How long it waits from one knock to the next.
    pause: Duration,
    /// How long it looks once there is a network.
    look: Duration,
    /// When it gives up.
    until: Instant,
    /// When it gives up, network or not.
    longest: Instant,
    /// This machine's network has only just come back, or may have: that
    /// nobody answers does not say much yet.
    unsure: bool,
}

impl Look {
    fn new((pause, look, longest): (Duration, Duration, Duration)) -> Look {
        let now = Instant::now();
        Look {
            pause,
            look,
            until: now + look,
            longest: now + longest,
            unsure: true,
        }
    }

    /// There is no network yet that leads to the others: the time counts from
    /// now.
    fn not_yet(&mut self) {
        self.unsure = true;
        self.until = (Instant::now() + self.look).min(self.longest);
    }

    /// Knocks once, as soon as there is a network: whether somebody answers.
    fn once(&mut self, knock: &mut impl FnMut(Instant) -> Knock) -> bool {
        loop {
            // One who was there all the time does not wait long in the room of
            // a host that is silent: most likely that one has gone.
            let until = if self.unsure {
                self.longest
            } else {
                self.until
            };
            let mut answer = knock(until);
            if self.unsure && answer == Knock::Taken {
                // This machine was away, so the other one most likely was not:
                // that it is there is enough, if it still is a moment later.
                thread::sleep(STILL_THERE);
                answer = knock(until);
                if answer == Knock::Taken {
                    return true;
                }
            }
            match answer {
                Knock::Answered => return true,
                // And this one was not away: a host that has said nothing for
                // a minute, and says nothing now, is the one that is.
                Knock::Nobody | Knock::Silent | Knock::Taken => return false,
                Knock::NoNetwork => {
                    self.not_yet();
                    if Instant::now() >= self.longest {
                        return false;
                    }
                    thread::sleep(self.pause);
                }
            }
        }
    }

    /// Knocks, at least once, until somebody answers or it is time to give up.
    fn until_answered(&mut self, knock: &mut impl FnMut(Instant) -> Knock) -> bool {
        loop {
            if self.once(knock) {
                return true;
            }
            if Instant::now() >= self.until {
                return false;
            }
            thread::sleep(self.pause);
        }
    }
}

impl Entrance {
    fn is_open(&self) -> bool {
        !matches!(self, Entrance::Shut { .. })
    }

    /// Where it is; `None` for a port that cannot say.
    fn way(&self) -> Option<Way> {
        match self {
            Entrance::Port(l) => l.local_addr().ok().map(Way::Port),
            Entrance::Room(r) => Some(Way::Room {
                relay: r.relay(),
                code: r.code().to_owned(),
            }),
            Entrance::Shut { at, .. } => Some(at.clone()),
        }
    }

    /// Shuts it until `next`, or until told again; where it was, if it can say.
    fn shut(&mut self, next: Option<Instant>) -> Option<Way> {
        let at = self.way()?;
        *self = Entrance::Shut {
            at: at.clone(),
            next,
        };
        Some(at)
    }

    /// The next player's connection, if one is there. An error means that
    /// nobody can come in this way any more.
    fn next(&mut self) -> Result<Option<Connection>, NetError> {
        Ok(self.arrival()?.and_then(|a| a.connection().ok()))
    }

    /// The next player to come, if one is there, without waiting for them.
    fn arrival(&mut self) -> Result<Option<Arrival>, NetError> {
        match self {
            Entrance::Shut { .. } => Ok(None),
            Entrance::Room(room) => Ok(room.ticket()?.map(Arrival::Room)),
            Entrance::Port(listener) => match listener.accept() {
                Ok((stream, _)) => Ok(Some(Arrival::Port(stream))),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
                Err(e) => Err(e.into()),
            },
        }
    }
}

/// Somebody at an [`Entrance`].
enum Arrival {
    Port(TcpStream),
    Room(Ticket),
}

impl Arrival {
    fn connection(self) -> Result<Connection, NetError> {
        match self {
            Arrival::Port(stream) => {
                stream.set_nonblocking(false)?;
                Connection::from_stream(stream)
            }
            Arrival::Room(ticket) => ticket.take(),
        }
    }
}

/// Those at a lobby's [`Entrance`] who have not been let in yet. Each is heard
/// on a thread of its own: one may take [`moo3_net::conn::HELLO_TIMEOUT`] to say
/// nothing, and the others in the lobby must not wait for that.
struct Newcomers {
    told: Sender<Result<Caller, NetError>>,
    heard: Receiver<Result<Caller, NetError>>,
    /// Each one's thread holds one.
    there: Arc<()>,
    /// Whether the host has launched: who is still about to say hello when the
    /// lobby ends is told so.
    launched: Arc<AtomicBool>,
}

impl Newcomers {
    fn new() -> Newcomers {
        let (told, heard) = channel();
        Newcomers {
            told,
            heard,
            there: Arc::new(()),
            launched: Arc::default(),
        }
    }

    /// The next who has said hello, or an error if that went wrong. The outer
    /// error means that nobody can come in any more.
    fn next(&self, entrance: &mut Entrance) -> Result<Option<Result<Caller, NetError>>, NetError> {
        if Arc::strong_count(&self.there) <= AT_THE_DOOR {
            if let Some(a) = entrance.arrival()? {
                let (told, there) = (self.told.clone(), self.there.clone());
                let launched = self.launched.clone();
                thread::spawn(move || {
                    let said = told.send(a.connection().and_then(Caller::hear));
                    if let (Err(SendError(Ok(c))), true) = (said, launched.load(Ordering::SeqCst)) {
                        c.refuse(net_words::LAUNCHED);
                    }
                    drop(there);
                });
            }
        }
        Ok(self.heard.try_recv().ok())
    }

    fn launched(&self) {
        self.launched.store(true, Ordering::SeqCst);
    }
}

impl Drop for Newcomers {
    fn drop(&mut self) {
        if self.launched.load(Ordering::SeqCst) {
            for c in self.heard.try_iter().flatten() {
                c.refuse(net_words::LAUNCHED);
            }
        }
    }
}

/// An [`Entrance`] looked after by a thread of its own, whatever the game is
/// doing: a turn can take minutes, and a host that woke must hear meanwhile
/// that somebody hosts here ([`Way::knock`]). Who says hello is welcomed at
/// once, or told why not, and then waits for the game to seat them: so they
/// know that there is a game and that it is busy ([`BUSY_GAME`]). Who looks for
/// a new host is told at once that there is none ([`turn_away`]). It shuts when
/// this is dropped.
struct Doorman {
    entrance: Arc<Mutex<Entrance>>,
    callers: Receiver<Guest>,
}

/// Somebody let in: their connection, number and name.
type Guest = (Connection, u8, String);

/// How often a [`Doorman`] looks.
const LOOK_OUT: Duration = Duration::from_millis(20);
/// How many may be about to say hello at once.
const AT_THE_DOOR: usize = 32;

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Doorman {
    /// For the game of `start`'s people.
    fn new(entrance: Entrance, host: Host, start: &StartGame) -> Doorman {
        let people = (0..start.people.len()).map(|k| saved_empire(start, k));
        let people: Arc<[String]> = people.map(|n| n.trim().to_lowercase()).collect();
        let entrance = Arc::new(Mutex::new(entrance));
        let host = Arc::new(Mutex::new(host));
        let (caller, callers) = channel::<Guest>();
        let watched = Arc::downgrade(&entrance);
        // Each caller's thread holds one.
        let there = Arc::new(());
        thread::spawn(move || {
            while let Some(entrance) = watched.upgrade() {
                Doorman::reopen(&entrance);
                let arrival = hold(&entrance).arrival();
                drop(entrance);
                match arrival {
                    Ok(Some(a)) if Arc::strong_count(&there) <= AT_THE_DOOR => {
                        let (caller, there) = (caller.clone(), there.clone());
                        let (host, people) = (host.clone(), people.clone());
                        thread::spawn(move || {
                            let caller_there = a.connection().and_then(Caller::hear);
                            let guest = caller_there.and_then(|c| hold(&host).welcome(c));
                            if let Ok(g) = guest {
                                let name = g.2.trim().to_lowercase();
                                if name.starts_with(TAKES_OVER) && !people.contains(&name) {
                                    turn_away(g.0);
                                } else {
                                    let _ = caller.send(g);
                                }
                            }
                            drop(there);
                        });
                    }
                    _ => thread::sleep(LOOK_OUT),
                }
            }
        });
        Doorman { entrance, callers }
    }

    /// Tries a shut entrance again when it is time.
    fn reopen(entrance: &Mutex<Entrance>) {
        let at = match &*hold(entrance) {
            Entrance::Shut { at, next } if next.is_some_and(|n| Instant::now() >= n) => at.clone(),
            _ => return,
        };
        // This can take long, and the game may shut it for good meanwhile.
        let opened = at.open();
        let mut entrance = hold(entrance);
        if let Entrance::Shut { next: Some(n), .. } = &mut *entrance {
            match opened {
                Ok(open) => *entrance = open,
                Err(_) => *n = Instant::now() + OPEN_AGAIN,
            }
        }
    }

    fn is_open(&self) -> bool {
        hold(&self.entrance).is_open()
    }

    /// Shuts the entrance until `next`, or until told again; where it was,
    /// if it can say.
    fn shut(&self, next: Option<Instant>) -> Option<Way> {
        hold(&self.entrance).shut(next)
    }
}

impl Drop for Doorman {
    fn drop(&mut self) {
        self.shut(None);
    }
}

/// How a player who dropped gets back into a game (plan 4.7): the host
/// keeps listening, and the game so far, to send a returning player.
pub struct Door {
    doorman: Doorman,
    /// Whether the player was last told that others can come in.
    told_open: bool,
    /// Who waits for the seat of one who says nothing any more.
    waits: Option<Guest>,
    record: SaveGame,
    /// The state before the last turn played, for a returning player to go on
    /// from ([`SaveGame::store`]).
    before: Option<GameState>,
    /// How the local network finds the game, where it may.
    listing: Option<Listing>,
}

impl Door {
    /// Tells who searches the local network how many of the game's people
    /// play, so that one who dropped finds it. The `fallen` have no place in it.
    fn list(&mut self, seats: usize, fallen: usize) {
        if let Some(l) = self.listing.as_mut().filter(|_| self.doorman.is_open()) {
            l.update(seats + 1, self.record.start.people.len() - fallen, true);
        }
    }

    /// Whether anybody but this host (`me`) can still come back: the game at
    /// `state` has other people whose empires live.
    fn awaits(&self, me: u8, state: &GameState) -> bool {
        let mut people = self.record.start.people.iter();
        people.any(|p| p.1 != me && !fallen(state, p.1))
    }

    /// This host stood still and its players, last seen on `machines`, are
    /// gone: whether they play on without it. Nobody can come in here while
    /// it looks, nor after if they do; else the door opens again.
    fn went_on(&mut self, machines: &[IpAddr]) -> bool {
        let Some(at) = self.doorman.shut(None) else {
            return false;
        };
        self.told_open = false;
        if let Some(l) = &mut self.listing {
            l.close();
        }
        // The network may take a while to come back after a sleep, and one
        // who could not open the game before opens it now.
        let went_on = Look::new(LOOK).until_answered(&mut |until| at.knock(machines, until));
        if !went_on {
            self.doorman.shut(Some(Instant::now()));
        }
        went_on
    }

    /// Let a returning player in, if one is at the door: they take the
    /// person's living empire that nobody plays and [`theirs`] finds for their name,
    /// and get the game so far as a `Resync`, as a resumed game is sent, and
    /// how its turn (`state`) stands. Before it they hear who else is away since
    /// earlier turns, to know who goes on if this host is lost. The next turn
    /// gives them their empire back. Anyone else is told why not.
    fn admit(&mut self, seats: &mut Vec<moo3_net::turn::Seat>, me: u8, state: &GameState) {
        let waited = self.waits.take();
        let Some(guest) = waited.or_else(|| self.doorman.callers.try_recv().ok()) else {
            return;
        };
        // Their computer may have stopped without a word and be back before this
        // host gives it up: then the old connection goes, and the next look at
        // the players finds its seat free.
        let called = |e: u8| {
            let people = &self.record.start.people;
            let k = people.iter().position(|p| p.1 == e);
            k.map(|k| saved_empire(&self.record.start, k))
        };
        let same = |n: String| n.trim().to_lowercase() == guest.2.trim().to_lowercase();
        let old = seats
            .iter()
            .find(|s| s.is_quiet() && called(s.empire).is_some_and(same));
        if let Some(old) = old {
            old.conn.hang_up();
            self.waits = Some(guest);
            return;
        }
        let (mut conn, client, name) = guest;
        let address = address_of(Some(&conn));
        let start = &mut self.record.start;
        let free = |p: &(u8, u8, String)| p.1 != me && !seats.iter().any(|s| s.empire == p.1);
        let (gone, free): (Vec<_>, Vec<_>) = (0..start.people.len())
            .filter(|&k| free(&start.people[k]))
            .map(|k| (k, saved_empire(start, k)))
            .partition(|&(k, _)| fallen(state, start.people[k].1));
        let person = match theirs(&free, &gone, &name) {
            Ok(k) => &mut start.people[k],
            Err(reason) => {
                let _ = conn.send(&Message::Refused { reason });
                return;
            }
        };
        person.0 = client;
        person.2 = address;
        let empire = person.1;
        // Without it a long game takes them long to play again, while the
        // others play on.
        if let (None, Some(before)) = (&self.record.stored, &self.before) {
            self.record.store(before);
        }
        let away = self.record.start.people.iter().map(|p| p.1);
        let away = away.filter(|&e| {
            let there = e == me || e == empire || seats.iter().any(|s| s.empire == e);
            !there && !person_plays(state, e)
        });
        let word = away
            .map(|empire| Message::PlayerLeft { empire })
            .chain([Message::Resync(Box::new(self.record.clone()))])
            .chain(turn_so_far(state, seats, me, empire));
        if word.into_iter().all(|m| conn.send(&m).is_ok()) {
            // The others may have to find them if this host is lost.
            if let Ok(at) = conn.peer() {
                tell_where(seats, empire, at.ip());
            }
            seats.push(moo3_net::turn::Seat::new(conn, empire));
        }
    }
}

/// How the name begins that a player says who comes to a new host as it takes
/// over ([`Successor::join_again`]). The rest is the empire's number.
const TAKES_OVER: &str = "empire ";

/// What they are told where the game has gone on without them.
const HAS_GONE_ON: &str = "the game has gone on";

/// Tells a player who came to take over with a new host ([`TAKES_OVER`]) that the
/// game has gone on without them: it waits for nobody, and a turn with battles can
/// take minutes.
fn turn_away(mut conn: Connection) {
    conn.set_timeout(Some(moo3_net::conn::HELLO_TIMEOUT));
    // They say their empire and last turn first. Left unread, those would break the
    // connection off before the answer is read.
    if conn.recv().and_then(|_| conn.recv()).is_ok() {
        let reason = HAS_GONE_ON.into();
        let _ = conn.send(&Message::Refused { reason });
    }
}

/// Which of the `free` empires (each with its place in the start's list) a
/// player who comes as `name` gets: the one of that name, else the only one.
/// With more than one free, a name that is none of theirs is not given
/// somebody else's: the player is told whose are free. Nor is it where an
/// empire of the game's people has `fallen`, as it may be that one's player.
fn theirs(
    free: &[(usize, String)],
    fallen: &[(usize, String)],
    name: &str,
) -> Result<usize, String> {
    let name = name.trim();
    let called = |list: &[(usize, String)]| {
        let same = list.iter().position(|f| f.1.trim() == name);
        same.or_else(|| {
            let name = name.to_lowercase();
            list.iter().position(|f| f.1.trim().to_lowercase() == name)
        })
    };
    let same = called(free).map(|i| &free[i]);
    let one = if fallen.is_empty() { free } else { &[] };
    if same.is_none() && !name.starts_with(TAKES_OVER) {
        if let Some(i) = called(fallen).or((free.is_empty() && fallen.len() == 1).then_some(0)) {
            let gone = fallen[i].1.trim();
            return Err(format!(
                "The empire {gone} has fallen: the others play on without it"
            ));
        }
    }
    match (same, one) {
        (Some(f), _) => Ok(f.0),
        // Sent the game so far they would not know what to do with it.
        (None, _) if name.starts_with(TAKES_OVER) => Err(HAS_GONE_ON.into()),
        (None, [f]) => Ok(f.0),
        (None, _) if free.is_empty() => Err("the game is full".into()),
        (None, _) => {
            let names: Vec<&str> = free.iter().map(|f| f.1.trim()).collect();
            Err(format!(
                "Nobody called {name} has left this game. Type your empire's name as Your Name \
                 and join again: {}",
                names.join(" or ")
            ))
        }
    }
}

/// What a player who comes back to `empire` has missed of the turn `state`
/// is at: who left the table or came back to it since the turn began, and who
/// has ended the turn (their commits, held for it), as the others heard it.
fn turn_so_far(
    state: &GameState,
    seats: &[moo3_net::turn::Seat],
    me: u8,
    empire: u8,
) -> Vec<Message> {
    let left = moo3_net::turn::unseated(state, Some(me), seats);
    let left = left.into_iter().filter(|&e| e != empire);
    let back = moo3_net::turn::reseated(state, seats);
    let held = seats.iter().flat_map(|s| &s.held);
    left.map(|empire| Message::PlayerLeft { empire })
        .chain(
            back.into_iter()
                .map(|empire| Message::PlayerJoined { empire }),
        )
        .chain(
            held.filter(|m| matches!(m, Message::Commit { turn, .. } if *turn == state.turn))
                .cloned(),
        )
        .collect()
}

/// How many of the game's people have lost their empires.
fn fallen_people(start: &StartGame, state: &GameState) -> usize {
    let people = start.people.iter();
    people.filter(|p| fallen(state, p.1)).count()
}

/// Takes out of `save` the people whose empires have fallen, for the game to go
/// on without them. `play` plays it again, to find who they are. It is not slow
/// twice: the save keeps the state before its last turn then.
pub fn only_the_living(
    mut save: SaveGame,
    play: impl FnOnce(&SaveGame) -> Result<(GameState, Option<moo3_net::LastTurn>), String>,
) -> Result<SaveGame, String> {
    let (state, last) = play(&save)?;
    if let (None, Some(last)) = (&save.stored, last) {
        save.store(&last.before);
    }
    save.start.people.retain(|p| !fallen(&state, p.1));
    match save.start.people.is_empty() {
        true => Err("That game is over: the empires of all its players have fallen.".into()),
        false => Ok(save),
    }
}

/// For a game set up from the command line, whose console is the log. What a
/// window shows comes from [`net_words`].
fn net(e: NetError) -> String {
    e.to_string()
}

/// The host's side: wait on `host` for `guests` more players, seat
/// everyone in the order they came (the host first), and send them the
/// start. `seed` makes the galaxy. `told` hears each arrival, for a
/// message on screen or the console. `senate` is
/// [`Races::senate`](crate::choose_race::Races::senate).
pub fn host_game(
    host: &mut Host,
    settings: Settings,
    guests: usize,
    seed: u64,
    senate: &[(u8, StartPreference)],
    told: &mut dyn FnMut(&str),
) -> Result<Joined, String> {
    let seat = |i: usize| LobbyChoice {
        seat: Some(i as u8),
        race: i as u8,
        start: StartPreference::Either,
        ready: true,
        name: String::new(),
        banner: Default::default(),
        picks: None,
    };
    let mut lobby = Lobby::new(settings, guests + 1);
    lobby.choose(moo3_net::lobby::HOST, "Host", &seat(0))?;
    let mut conns = Vec::new();
    for i in 1..=guests {
        let (conn, client, name) = host.accept().map_err(net)?;
        lobby.choose(client, &name, &seat(i))?;
        told(&format!("{name} joined ({i} of {guests})"));
        conns.push((conn, client));
    }
    let mut start = lobby.start(seed, |c| {
        address_of(conns.iter().find(|g| g.1 == c).map(|g| &g.0))
    })?;
    moo3_sim::start::by_race(&mut start.empires, |r| senate_pick(senate, r));
    let mut seats = Vec::new();
    for (mut conn, client) in conns {
        conn.send(&Message::StartGame(start.clone())).map_err(net)?;
        let empire = empire_of(&start, client)?;
        seats.push(moo3_net::turn::Seat::new(conn, empire));
    }
    Ok(Joined {
        empire: empire_of(&start, moo3_net::lobby::HOST)?,
        start,
        build: host.versions().build,
        turns: Vec::new(),
        original: None,
        waiting: None,
        notes: Vec::new(),
        stored: None,
        away: Vec::new(),
        role: Role::Host(seats),
        door: None,
        room: None,
    })
}

/// Another player's side: say hello to the host at `conn`, then wait for
/// the start.
pub fn join_game(mut conn: Connection, versions: &Versions, name: &str) -> Result<Joined, String> {
    let client = conn.hello(versions, name).map_err(net)?;
    loop {
        match conn.recv().map_err(net)? {
            Message::StartGame(start) => {
                return Ok(Joined {
                    empire: empire_of(&start, client)?,
                    start,
                    build: versions.build,
                    turns: Vec::new(),
                    original: None,
                    waiting: None,
                    notes: Vec::new(),
                    stored: None,
                    away: Vec::new(),
                    role: Role::guest(conn),
                    door: None,
                    room: None,
                })
            }
            Message::LobbyState(_) | Message::Chat { .. } | Message::Heartbeat { .. } => {}
            other => return Err(format!("unexpected {other:?} before the start")),
        }
    }
}

/// What a lobby thread tells the window.
pub enum LobbyEvent {
    /// A status or chat line to show.
    Line(String),
    /// The host launched: choose a race (`ChooseRaceMP_Screen`) and send
    /// it with [`LobbyOrder::Race`].
    ChooseRace,
    /// The game starts.
    Started(Box<Joined>),
    /// The lobby ended, saying why.
    Failed(String),
    /// The hosted game's players, the host first, each with the saved
    /// empire picked for them when a saved game goes on.
    Seats(Vec<crate::setup::SeatShown>),
    /// The room the hosted game takes players in is open: its code.
    Room(String),
}

/// What the window tells a lobby thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyOrder {
    /// The host launches: everyone who has joined chooses a race. A
    /// saved game starts at once instead.
    Launch,
    /// This machine's player chose race `choice`, named the empire, and
    /// confirmed these race picks (RACE PICKS), if any.
    Race {
        choice: u8,
        name: String,
        banner: moo3_sim::empire::Banner,
        picks: Option<Vec<u32>>,
    },
    /// The host set up the game (START NEW GAME): it starts once every
    /// player has chosen a race. `computers` computer players take the
    /// open seats, on races drawn from `races` (the race list) by the
    /// game's seed ([`moo3_sim::start::computer_races`]). `senate` is
    /// [`Races::senate`](crate::choose_race::Races::senate).
    Start {
        settings: Settings,
        computers: u8,
        races: Vec<u8>,
        senate: SenatePicks,
    },
    /// A chat line from this machine's player.
    Say(String),
    /// The host gives the `player`-th player (the host first) the empire
    /// of the saved game's `person`-th person (the original's empire menu
    /// on each player's line, `PlyrEmpB`).
    Empire { player: usize, person: usize },
}

/// A lobby running on its own thread: hosting, or joined and waiting for
/// the host to start. Dropping it leaves the lobby.
pub struct LobbyTask {
    orders: Sender<LobbyOrder>,
    events: Receiver<LobbyEvent>,
}

impl LobbyTask {
    pub fn order(&self, o: LobbyOrder) {
        let _ = self.orders.send(o);
    }

    /// Everything the thread has said since last asked.
    pub fn poll(&self) -> Vec<LobbyEvent> {
        let mut out = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(e) => out.push(e),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    out.push(LobbyEvent::Failed(net_words::FAULT.into()));
                    break;
                }
            }
        }
        out
    }
}

/// How often the lobby threads look for news.
const LOBBY_TICK: std::time::Duration = std::time::Duration::from_millis(25);

fn seat(i: usize) -> LobbyChoice {
    LobbyChoice {
        seat: Some(i as u8),
        race: i as u8,
        start: StartPreference::Either,
        ready: true,
        name: String::new(),
        banner: Default::default(),
        picks: None,
    }
}

/// Reads the saved game to go on with; run on the lobby's thread, as a long game
/// takes a while to play again.
pub type Resume = Box<dyn FnOnce() -> Result<SaveGame, String> + Send>;

/// Host the game `game` as the player `name` at `at`, a listener or a relay: players are seated as they come (up to the
/// game's eight empires), chat lines are passed on to everyone, and
/// [`LobbyOrder::Launch`] starts the game. `listed_at`, when given, is where the
/// local network hears of it, through the game too ([`Door`]). With `resume`, the saved
/// game goes on instead: it needs all its players whose empires live
/// ([`only_the_living`]). Each player
/// who comes takes the first of its people's empires nobody has (the
/// host the first), as the original's ACCEPT does (`0x4f1520`); the host
/// can give a player another ([`LobbyOrder::Empire`]), and LAUNCH
/// waits while two players have the same one (`0x4a85b0`). Every machine
/// is sent the save to play again.
///
/// Nobody holds up the others' start. In a new game, who comes after LAUNCH is
/// refused: the original's lobby ends there too (`0x4a88d0`, state 6 of
/// `0x4a86d0`), and it never answers them. Who leaves, or says nothing for
/// [`moo3_net::LOBBY_SILENCE`], is not waited for.
pub fn host_lobby(
    at: impl Into<HostAt>,
    versions: Versions,
    settings: Settings,
    seed: u64,
    (name, game): (String, String),
    listed_at: Option<SocketAddr>,
    resume: Option<Resume>,
) -> LobbyTask {
    let (orders, inbox) = channel();
    let (outbox, events) = channel();
    let at = at.into();
    thread::spawn(move || {
        let out = outbox;
        let fail = |e: String| {
            let _ = out.send(LobbyEvent::Failed(e));
        };
        let mut room = None;
        let mut entrance = match at {
            HostAt::Port(listener) => match listener.set_nonblocking(true) {
                Ok(()) => Entrance::Port(listener),
                Err(e) => return fail(net_words::logged("cannot host", e, net_words::FAULT)),
            },
            HostAt::Relay(relay) => {
                let at = match relay::parse_relay(&relay) {
                    Ok(at) => at,
                    Err(e) => {
                        let words = net_words::no_such_address(&relay);
                        return fail(net_words::logged("the relay's address", e, words));
                    }
                };
                match RelayRoom::open(at) {
                    Ok(r) => {
                        let code = r.code().to_owned();
                        if out.send(LobbyEvent::Room(code.clone())).is_err() {
                            return;
                        }
                        room = Some(Room { relay, code });
                        Entrance::Room(r)
                    }
                    Err(e) => {
                        let words = net_words::relay_failed(&e, &relay, None);
                        return fail(net_words::logged("cannot open a room", e, words));
                    }
                }
            }
        };
        let resume = match resume {
            None => None,
            Some(read) => {
                let _ = out.send(LobbyEvent::Line("Reading the saved game ...".into()));
                let (done, save) = channel();
                thread::spawn(move || {
                    let _ = done.send(read());
                });
                let save = loop {
                    // The player may not wait for it.
                    if let Err(TryRecvError::Disconnected) = inbox.try_recv() {
                        return;
                    }
                    match save.recv_timeout(LOBBY_TICK) {
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        Ok(save) => break save,
                        // Reading it panicked.
                        Err(_) => break Err(net_words::SAVE_UNREADABLE.into()),
                    }
                };
                match save {
                    Ok(save) => Some(save),
                    Err(e) => return fail(e),
                }
            }
        };
        // How many people the game takes, and how many empires: a new one has
        // room for computer empires too.
        let (seats, empires) = match &resume {
            Some(r) => (r.start.people.len(), r.start.people.len()),
            None => (
                moo3_net::lobby::MAX_PEOPLE,
                moo3_sim::empire::MAX_EMPIRES - 1,
            ),
        };
        // Not before a saved game is read: nobody can come in until then, nor
        // is it known how many play it.
        let mut listing = listed_at.map(|at| {
            let port = match &entrance {
                Entrance::Port(l) => l.local_addr().map_or(0, |a| a.port()),
                _ => 0,
            };
            let info = GameInfo {
                protocol: versions.protocol,
                port,
                name: game.clone(),
                players: 1,
                seats: seats as u8,
                started: false,
            };
            let (listing, failed) = Listing::open(at, info);
            if let Some(e) = failed {
                let words = net_words::not_listed(&e, at.port());
                let line = net_words::logged("not listed", e, words);
                let _ = out.send(LobbyEvent::Line(line));
            }
            listing
        });
        let mut host = Host::unlistening(versions);
        let edition = resume
            .as_ref()
            .map_or(settings.edition, |r| r.start.settings.edition);
        let mut lobby = Lobby::new(settings, empires);
        if let Err(e) = lobby.choose(moo3_net::lobby::HOST, &name, &seat(0)) {
            return fail(net_words::logged("the host's seat", e, net_words::FAULT));
        }
        let mut guests: Vec<(Connection, u8, String)> = Vec::new();
        let newcomers = Newcomers::new();
        // How long each guest has said nothing, from their first "still here"
        // on: an older program says none before the game starts.
        let mut quiet: BTreeMap<u8, Quiet> = BTreeMap::new();
        // In a saved game, the person (of its people) each player plays:
        // the host's first (the one who saved it, where the save tells), then
        // the guests' in order.
        let people = resume.as_ref().map_or(0, |r| r.start.people.len());
        let own = resume.as_ref().and_then(|r| {
            let me = r.saved_by()?;
            r.start.people.iter().position(|p| u32::from(p.1) == me.0)
        });
        let empires: Vec<String> = resume
            .as_ref()
            .map(|r| (0..people).map(|k| saved_empire(&r.start, k)).collect())
            .unwrap_or_default();
        // In a 1.3 game by their names (original bug 230).
        let by_name = people > 0 && !edition.is_original();
        // How each player in `assigned` came by theirs.
        let mut claims = vec![Claim::Theirs];
        let mut assigned: Vec<usize> = if by_name {
            let (k, by) = hosts_empire(&name, own, &empires);
            claims = vec![by];
            vec![k]
        } else if people > 0 {
            vec![own.unwrap_or(0)]
        } else {
            Vec::new()
        };
        let shown = |guests: &[(Connection, u8, String)], assigned: &[usize]| {
            let names = std::iter::once(name.clone()).chain(guests.iter().map(|g| g.2.clone()));
            names
                .enumerate()
                .map(|(i, n)| crate::setup::SeatShown {
                    name: n,
                    empire: assigned.get(i).and_then(|&k| empires.get(k)).cloned(),
                    empires: empires.clone(),
                    person: assigned.get(i).copied().unwrap_or(0),
                })
                .collect::<Vec<_>>()
        };
        let mut seats_changed = true;
        // After LAUNCH: who has chosen a race, and the host's game once
        // set up.
        let mut choosing = false;
        let mut chosen: std::collections::BTreeSet<u8> = Default::default();
        let mut plan: Option<(Settings, u8, Vec<u8>, SenatePicks)> = None;
        let mut waiting_said = false;
        loop {
            if let Some(l) = &mut listing {
                l.update(guests.len() + 1, seats, false);
            }
            let mut lines = Vec::new();
            // First who has left: nothing below may wait for them.
            let mut left = Vec::new();
            for (i, (conn, client, who)) in guests.iter_mut().enumerate() {
                if !conn.ready(Duration::ZERO).unwrap_or(true) {
                    let silence = quiet.get_mut(client).map(|q| q.nothing(Instant::now()));
                    if silence.is_some_and(|s| s > moo3_net::LOBBY_SILENCE) {
                        eprintln!("network: no word from {who} for too long");
                        left.push(i);
                    }
                    continue;
                }
                let said = conn.recv();
                if let Some(q) = quiet.get_mut(client) {
                    q.heard(Instant::now());
                }
                match said {
                    Ok(Message::Chat { text, .. }) => lines.push(format!("{who}: {text}")),
                    Ok(Message::LobbyChoice(c)) if choosing => {
                        if lobby.choose_race(*client, &c) {
                            chosen.insert(*client);
                            lines.push(format!("{who} chose a race."));
                        }
                    }
                    Ok(Message::Heartbeat { .. }) => {
                        let now = Instant::now();
                        quiet.entry(*client).or_insert_with(|| Quiet::new(now));
                    }
                    Ok(_) => {}
                    Err(_) => left.push(i),
                }
            }
            for i in left.into_iter().rev() {
                let (_, client, who) = guests.remove(i);
                if i + 1 < assigned.len() {
                    assigned.remove(i + 1);
                    claims.remove(i + 1);
                }
                seats_changed = true;
                lobby.leave(client);
                lines.push(format!("{who} left."));
            }
            match inbox.try_recv() {
                Ok(LobbyOrder::Launch) if guests.is_empty() && people != 1 => {
                    lines.push("Nobody has joined yet.".to_owned());
                }
                Ok(LobbyOrder::Launch)
                    if resume
                        .as_ref()
                        .is_some_and(|r| r.start.people.len() != guests.len() + 1) =>
                {
                    let wanted = resume.as_ref().map_or(0, |r| r.start.people.len());
                    lines.push(format!(
                        "The saved game has {wanted} players: waiting for {} more.",
                        wanted - guests.len() - 1
                    ));
                }
                Ok(LobbyOrder::Launch) if resume.is_some() && !all_differ(&assigned) => {
                    lines.push(
                        "Two players have the same empire: give one of them another.".to_owned(),
                    );
                }
                Ok(LobbyOrder::Launch) if resume.is_some() => {
                    let clients: Vec<u8> = std::iter::once(moo3_net::lobby::HOST)
                        .chain(guests.iter().map(|g| g.1))
                        .collect();
                    let addresses: Vec<String> = std::iter::once(String::new())
                        .chain(guests.iter().map(|g| address_of(Some(&g.0))))
                        .collect();
                    newcomers.launched();
                    let save = resume
                        .as_ref()
                        .map(|r| reseat(r, (&clients, &addresses), &assigned));
                    let started = save.ok_or_else(String::new).and_then(|mut save| {
                        save.start.game.clone_from(&game);
                        // Each gets no orders but their own.
                        let seats = seat_guests(guests, &save.start, |empire| {
                            let theirs = save.for_empire(EmpireId(empire.into()));
                            Message::Resync(Box::new(theirs))
                        })?;
                        let empire = empire_of(&save.start, moo3_net::lobby::HOST)?;
                        let save = save.for_empire(EmpireId(empire.into()));
                        Ok(Joined {
                            empire,
                            start: save.start,
                            build: save.build,
                            turns: save.turns,
                            original: save.original,
                            waiting: save.waiting,
                            notes: save.notes,
                            stored: save.stored,
                            away: Vec::new(),
                            role: Role::Host(seats),
                            door: None,
                            room: room.clone(),
                        })
                    });
                    let _ = out.send(match started {
                        Ok(j) => LobbyEvent::Started(Box::new(with_door(
                            j,
                            (entrance, listing),
                            host,
                            versions.data,
                        ))),
                        Err(e) => LobbyEvent::Failed(e),
                    });
                    return;
                }
                Ok(LobbyOrder::Launch) if !choosing => {
                    // Everyone chooses a race, as the original's players
                    // do after LAUNCH.
                    choosing = true;
                    newcomers.launched();
                    for (conn, _, _) in &mut guests {
                        let _ = conn.send(&Message::ChooseRace);
                    }
                    if out.send(LobbyEvent::ChooseRace).is_err() {
                        return;
                    }
                }
                Ok(LobbyOrder::Launch) => {}
                Ok(LobbyOrder::Race {
                    choice,
                    name: empire,
                    banner,
                    picks,
                }) => {
                    let c = LobbyChoice {
                        race: choice,
                        name: empire,
                        banner,
                        picks,
                        ..seat(0)
                    };
                    lobby.choose_race(moo3_net::lobby::HOST, &c);
                    chosen.insert(moo3_net::lobby::HOST);
                }
                Ok(LobbyOrder::Start {
                    settings,
                    computers,
                    races,
                    senate,
                }) => plan = Some((settings, computers, races, senate)),
                Ok(LobbyOrder::Say(text)) => lines.push(format!("{name}: {text}")),
                Ok(LobbyOrder::Empire { player, person }) => {
                    if let Some(k) = assigned.get_mut(player).filter(|_| person < people) {
                        *k = person;
                        claims[player] = Claim::Theirs;
                        seats_changed = true;
                    }
                }
                Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => {}
            }
            let all_chosen = std::iter::once(moo3_net::lobby::HOST)
                .chain(guests.iter().map(|g| g.1))
                .all(|c| chosen.contains(&c));
            if plan.is_some() && !all_chosen && !waiting_said {
                waiting_said = true;
                lines.push("Waiting for the other players to choose their races.".into());
            }
            // What there is to say is said first.
            let ready = if all_chosen && lines.is_empty() {
                plan.take()
            } else {
                None
            };
            if let Some((settings, computers, races, senate)) = ready {
                lobby.state.settings = settings;
                // The players' races count as taken.
                let people = lobby.state.slots.iter();
                let people: Vec<u8> = people
                    .filter(|s| matches!(s.seat, moo3_net::Seat::Person { .. }))
                    .map(|s| s.race)
                    .collect();
                let n = usize::from(computers);
                let drawn = moo3_sim::start::computer_races(seed, &people, n, &races);
                lobby.seat_computers(n, |k| drawn[k]);
                let started = lobby
                    .start(seed, |c| {
                        address_of(guests.iter().find(|g| g.1 == c).map(|g| &g.0))
                    })
                    .map_err(|e| net_words::logged("the start", e, net_words::FAULT))
                    .and_then(|mut start| {
                        let own = |race| senate_pick(&senate, race);
                        moo3_sim::start::by_race(&mut start.empires, own);
                        start.game.clone_from(&game);
                        let word = |_| Message::StartGame(start.clone());
                        let seats = seat_guests(guests, &start, word)?;
                        Ok(Joined {
                            empire: empire_of(&start, moo3_net::lobby::HOST)?,
                            start,
                            build: versions.build,
                            turns: Vec::new(),
                            original: None,
                            waiting: None,
                            notes: Vec::new(),
                            stored: None,
                            away: Vec::new(),
                            role: Role::Host(seats),
                            door: None,
                            room: room.clone(),
                        })
                    });
                let _ = out.send(match started {
                    Ok(j) => LobbyEvent::Started(Box::new(with_door(
                        j,
                        (entrance, listing),
                        host,
                        versions.data,
                    ))),
                    Err(e) => LobbyEvent::Failed(e),
                });
                return;
            }
            match newcomers.next(&mut entrance) {
                Ok(Some(caller)) => match caller.and_then(|c| host.welcome(c)) {
                    Ok((mut conn, _, who)) if choosing => {
                        let _ = conn.send(&Message::Refused {
                            reason: net_words::LAUNCHED.into(),
                        });
                        lines.push(net_words::too_late(&who));
                    }
                    Ok((mut conn, client, who)) => {
                        let slots = &lobby.state.slots;
                        let free = slots
                            .iter()
                            .position(|s| s.seat == moo3_net::Seat::Open)
                            .filter(|_| guests.len() + 1 < seats);
                        match free.map(|i| lobby.choose(client, &who, &seat(i))) {
                            Some(Ok(())) => {
                                let typed = who.clone();
                                let who = lobby.name_of(client).map_or(who, str::to_owned);
                                lines.push(format!("{who} joined."));
                                if let Some(line) = net_words::edition_played(edition) {
                                    lines.push(line);
                                }
                                conn.stay_heard();
                                // One lost in the middle of a message.
                                conn.set_timeout(Some(moo3_net::LOBBY_SILENCE));
                                guests.push((conn, client, who.clone()));
                                if by_name {
                                    let (k, moved) =
                                        claim(&mut assigned, &mut claims, &empires, [&who, &typed]);
                                    if claims.last() == Some(&Claim::Lent) {
                                        let empire = &empires[k];
                                        lines.push(net_words::no_empire_called(&who, empire));
                                    }
                                    if let Some(m) = moved {
                                        let guest = m.checked_sub(1).map(|i| &guests[i].2);
                                        let who = guest.unwrap_or(&name);
                                        let empire = &empires[assigned[m]];
                                        lines.push(net_words::empire_changed(who, empire));
                                    }
                                } else if people > 0 {
                                    assigned.push(first_free(&assigned, people));
                                    claims.push(Claim::Lent);
                                }
                                seats_changed = true;
                            }
                            _ => {
                                let _ = conn.send(&Message::Refused {
                                    reason: "the game is full".into(),
                                });
                                lines.push(net_words::no_room(&who));
                            }
                        }
                    }
                    Err(e) => {
                        let words = net_words::turned_away(&e);
                        lines.push(net_words::logged("a player could not join", e, words));
                    }
                },
                Ok(None) => {}
                Err(e) => {
                    let words = net_words::entrance_lost(room.is_some());
                    return fail(net_words::logged("nobody can come in", e, words));
                }
            }
            if std::mem::take(&mut seats_changed)
                && out
                    .send(LobbyEvent::Seats(shown(&guests, &assigned)))
                    .is_err()
            {
                return;
            }
            for line in lines {
                for (conn, _, _) in &mut guests {
                    let _ = conn.send(&Message::Chat {
                        to: moo3_net::Recipients::All,
                        text: line.clone(),
                    });
                }
                if out.send(LobbyEvent::Line(line)).is_err() {
                    return;
                }
            }
            thread::sleep(LOBBY_TICK);
        }
    });
    LobbyTask { orders, events }
}

/// Join the game at `to`, an address or a room, as `name`, and wait in its lobby for the host to
/// start it, passing chat both ways. A host that says nothing for
/// [`moo3_net::HOST_SILENCE`] is lost, as in the game.
pub fn join_lobby(to: impl Into<JoinAt>, versions: Versions, name: String) -> LobbyTask {
    join_lobby_within(to, versions, name, moo3_net::HOST_SILENCE)
}

/// How long a player who was let in hears nothing before they are told why: a
/// lobby speaks at once.
const BUSY_AFTER: Duration = Duration::from_secs(3);
/// What they are told.
const BUSY_GAME: &str = "The others are in the middle of a turn. You come in when its battles \
                         are over, which can take some minutes.";

/// [`join_lobby`] with a host that may say nothing for `silence`.
fn join_lobby_within(
    to: impl Into<JoinAt>,
    versions: Versions,
    name: String,
    silence: Duration,
) -> LobbyTask {
    let to = to.into();
    let (orders, inbox) = channel();
    let (out, events) = channel();
    thread::spawn(move || {
        let fail = |what: &str, e: &dyn std::fmt::Display, words: String| {
            let _ = out.send(LobbyEvent::Failed(net_words::logged(what, e, words)));
        };
        let (to, room, reached) = match to {
            JoinAt::Address(a) => match moo3_net::parse_address(&a) {
                Ok(at) => {
                    let conn = Connection::connect(at);
                    let conn = conn.map_err(|e| (net_words::host_unreached(&e, &a), e));
                    (a, None, conn)
                }
                Err(e) => return fail("the address", &e, net_words::no_such_address(&a)),
            },
            JoinAt::Room(r) => match relay::parse_relay(&r.relay) {
                Ok(at) => {
                    let conn = relay::join(at, &r.code);
                    let conn =
                        conn.map_err(|e| (net_words::relay_failed(&e, &r.relay, Some(&r.code)), e));
                    (format!("room {}", r.code), Some(r), conn)
                }
                Err(e) => {
                    return fail(
                        "the relay's address",
                        &e,
                        net_words::no_such_address(&r.relay),
                    )
                }
            },
        };
        let mut conn = match reached {
            Ok(c) => c,
            Err((words, e)) => return fail("cannot reach the host", &e, words),
        };
        let client = match conn.hello(&versions, &name) {
            Ok(c) => c,
            Err(e) => return fail("not let in", &e, net_words::not_let_in(&e, &to)),
        };
        // Said once the host speaks as one in a lobby does, which it does at
        // once: a game under way lets in or refuses, and then it is not true.
        let mut joined = Some(format!("Joined {to}. Waiting for the host to launch."));
        // Let in, and nothing more: a game under way, in the middle of a turn.
        let mut busy = Some(Instant::now() + BUSY_AFTER);
        let mut away = Vec::new();
        // How long the host has said nothing, from its first "still here" on: an
        // older program says none before the game starts.
        let mut quiet: Option<Quiet> = None;
        loop {
            match inbox.try_recv() {
                Ok(LobbyOrder::Say(text)) => {
                    let said = conn.send(&Message::Chat {
                        to: moo3_net::Recipients::All,
                        text,
                    });
                    if let Err(e) = said {
                        return fail("the host is lost", &e, net_words::lost_host(&e));
                    }
                }
                Ok(LobbyOrder::Race {
                    choice,
                    name,
                    banner,
                    picks,
                }) => {
                    let sent = conn.send(&Message::LobbyChoice(LobbyChoice {
                        seat: None,
                        race: choice,
                        start: StartPreference::Either,
                        ready: true,
                        name,
                        banner,
                        picks,
                    }));
                    if let Err(e) = sent {
                        return fail("the host is lost", &e, net_words::lost_host(&e));
                    }
                }
                Ok(LobbyOrder::Launch | LobbyOrder::Start { .. } | LobbyOrder::Empire { .. })
                | Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => return,
            }
            if !conn.ready(LOBBY_TICK).unwrap_or(true) {
                if busy.is_some_and(|b| Instant::now() >= b) {
                    busy = None;
                    if out.send(LobbyEvent::Line(BUSY_GAME.into())).is_err() {
                        return;
                    }
                }
                let silent = quiet.as_mut().map(|q| q.nothing(Instant::now()));
                if silent.is_some_and(|s| s > silence) {
                    let e = NetError::Io(std::io::ErrorKind::TimedOut.into());
                    return fail("no word from the host", &e, net_words::lost_host(&e));
                }
                continue;
            }
            busy = None;
            let said = conn.recv();
            if let Some(q) = &mut quiet {
                q.heard(Instant::now());
            }
            let event = match said {
                Ok(Message::Heartbeat { .. }) => {
                    quiet.get_or_insert_with(|| Quiet::new(Instant::now()));
                    continue;
                }
                Ok(Message::StartGame(start)) => match empire_of(&start, client) {
                    Ok(empire) => LobbyEvent::Started(Box::new(Joined {
                        empire,
                        start,
                        build: versions.build,
                        turns: Vec::new(),
                        original: None,
                        waiting: None,
                        notes: Vec::new(),
                        stored: None,
                        away,
                        role: Role::guest(conn),
                        door: None,
                        room,
                    })),
                    Err(e) => LobbyEvent::Failed(e),
                },
                Ok(Message::Resync(save)) => match empire_of(&save.start, client) {
                    Ok(empire) => LobbyEvent::Started(Box::new(Joined {
                        empire,
                        start: save.start,
                        build: save.build,
                        turns: save.turns,
                        original: save.original,
                        waiting: save.waiting,
                        notes: save.notes,
                        stored: save.stored,
                        away,
                        role: Role::guest(conn),
                        door: None,
                        room,
                    })),
                    Err(e) => LobbyEvent::Failed(e),
                },
                Ok(Message::Chat { text, .. }) => {
                    // This is a lobby, and it has let this player in. Before, it
                    // could be about to refuse, and a word too many could lose that.
                    conn.stay_heard();
                    for l in joined.take().into_iter().chain([text]) {
                        if out.send(LobbyEvent::Line(l)).is_err() {
                            return;
                        }
                    }
                    continue;
                }
                // Of a game under way, before it comes itself.
                Ok(Message::PlayerLeft { empire }) => {
                    away.push(empire);
                    continue;
                }
                Ok(Message::ChooseRace) => {
                    if out.send(LobbyEvent::ChooseRace).is_err() {
                        return;
                    }
                    continue;
                }
                Ok(Message::Refused { reason }) => {
                    return fail("turned away", &reason, net_words::refusal(&reason))
                }
                Ok(_) => continue,
                Err(e) => return fail("the host is lost", &e, net_words::lost_host(&e)),
            };
            let _ = out.send(event);
            return;
        }
    });
    LobbyTask { orders, events }
}

/// The host's game, with the door for players who drop to come back by.
fn with_door(
    mut joined: Joined,
    (entrance, listing): (Entrance, Option<Listing>),
    host: Host,
    data: moo3_net::Digest,
) -> Joined {
    let mut door = Door {
        told_open: entrance.is_open(),
        doorman: Doorman::new(entrance, host, &joined.start),
        waits: None,
        record: SaveGame {
            build: joined.build,
            data,
            start: joined.start.clone(),
            original: joined.original.clone(),
            notes: Vec::new(),
            turns: joined.turns.clone(),
            waiting: None,
            stored: joined.stored.clone(),
        },
        before: None,
        listing,
    };
    if let Role::Host(seats) = &joined.role {
        // A saved game goes on with the living alone.
        door.list(seats.len(), 0);
    }
    joined.door = Some(Box::new(door));
    joined
}

/// A saved game's start with its people's empires given to `clients`, in
/// order: the save's first person's empire to the first client, and so
/// on.
fn reseat(
    save: &SaveGame,
    (clients, addresses): (&[u8], &[String]),
    assigned: &[usize],
) -> SaveGame {
    let mut save = save.clone();
    for ((&c, a), &k) in clients.iter().zip(addresses).zip(assigned) {
        if let Some(p) = save.start.people.get_mut(k) {
            p.0 = c;
            p.2 = a.clone();
        }
    }
    save
}

/// Where a player can be reached, for the others to find them if they
/// take over hosting: the address the host sees them at, without the
/// port (a new host listens on the game's port). Empty for the host.
fn address_of(conn: Option<&Connection>) -> String {
    conn.and_then(|c| c.peer().ok())
        .map_or_else(String::new, |a| a.ip().to_string())
}

/// The first of a saved game's `people` that no player has yet (the
/// first when all are taken).
fn first_free(assigned: &[usize], people: usize) -> usize {
    (0..people).find(|k| !assigned.contains(k)).unwrap_or(0)
}

/// How a player of a resumed game came by their empire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
    /// By its name, or the host gave it to them.
    Theirs,
    /// It was free: its own player gets it when they come.
    Lent,
}

/// The one of `empires` called `name`, capitals or not where none is exactly.
fn called(empires: &[String], name: &str) -> Option<usize> {
    let name = name.trim();
    let same = empires.iter().position(|e| e.trim() == name);
    same.or_else(|| {
        let name = name.to_lowercase();
        empires.iter().position(|e| e.trim().to_lowercase() == name)
    })
}

/// The empire of the host `name` in a resumed game of 1.3: `own`, whose player
/// saved it, unless another is called as the host is. One not called so is only
/// lent: the save may be a copy of another player's. Who shared a name was
/// numbered (`Lobby::name_for`): "Ann", who hosts Ann 2's own save, was that one.
fn hosts_empire(name: &str, own: Option<usize>, empires: &[String]) -> (usize, Claim) {
    let numbered = |k: usize| {
        let rest = empires[k].trim().strip_prefix(name.trim());
        rest.and_then(|r| r.strip_prefix(' '))
            .is_some_and(|n| n.parse::<u8>().is_ok())
    };
    let own = own.filter(|&k| k < empires.len());
    match own {
        Some(k) if numbered(k) => (k, Claim::Theirs),
        _ => match called(empires, name) {
            Some(k) => (k, Claim::Theirs),
            None => (own.unwrap_or(0), Claim::Lent),
        },
    }
}

/// Gives a player who joins a resumed game of 1.3 the empire of one of their
/// `names` (the one they go by, and the one they typed), also where it was lent
/// to somebody, who then gets a free one; else the first free one, lent. Theirs,
/// and the player who had to change.
fn claim(
    assigned: &mut Vec<usize>,
    claims: &mut Vec<Claim>,
    empires: &[String],
    names: [&str; 2],
) -> (usize, Option<usize>) {
    let holder = |k: usize| assigned.iter().position(|&a| a == k);
    let open = |k: &usize| holder(*k).is_none_or(|h| claims[h] == Claim::Lent);
    let own = names.iter().find_map(|n| called(empires, n).filter(open));
    let moved = own.and_then(holder);
    let k = own.unwrap_or_else(|| first_free(assigned, empires.len()));
    assigned.push(k);
    claims.push(own.map_or(Claim::Lent, |_| Claim::Theirs));
    if let Some(m) = moved {
        assigned[m] = first_free(assigned, empires.len());
    }
    (k, moved)
}

/// Whether no two players have the same empire.
fn all_differ(assigned: &[usize]) -> bool {
    assigned
        .iter()
        .enumerate()
        .all(|(i, k)| !assigned[..i].contains(k))
}

/// The name of the `k`-th person's empire in a saved game.
fn saved_empire(start: &StartGame, k: usize) -> String {
    start
        .people
        .get(k)
        // Empire slots count from 1 (0 is the New Orions).
        .and_then(|p| usize::from(p.1).checked_sub(1))
        .and_then(|i| start.empires.get(i))
        .map_or_else(|| format!("Empire {}", k + 1), |e| e.name.clone())
}

/// The empire a client plays in the start message.
fn empire_of(start: &StartGame, client: u8) -> Result<u8, String> {
    start
        .people
        .iter()
        .find(|p| p.0 == client)
        .map(|p| p.1)
        .ok_or_else(|| {
            let e = format!("client {client} has no empire");
            net_words::logged("the start", e, net_words::FAULT)
        })
}

/// Sends the `guests` the game that starts, which `word` makes for each one's
/// empire, and seats them. Who is lost at this very moment gets a seat too, as
/// one who is lost right after: the game finds them gone, plays on, and lets
/// them in again. Some may have the game already, so it has to start.
fn seat_guests(
    guests: Vec<(Connection, u8, String)>,
    start: &StartGame,
    word: impl Fn(u8) -> Message,
) -> Result<Vec<moo3_net::turn::Seat>, String> {
    let mut seats = Vec::new();
    for (mut conn, client, who) in guests {
        let empire = empire_of(start, client)?;
        match conn.send(&word(empire)) {
            Ok(()) => {}
            Err(NetError::Io(e)) => eprintln!("network: {who} is lost as the game starts: {e}"),
            Err(e) => return Err(not_sent(e, &who)),
        }
        conn.set_timeout(None);
        seats.push(moo3_net::turn::Seat::new(conn, empire));
    }
    Ok(seats)
}

/// The player `who` could not be sent the start.
fn not_sent(e: NetError, who: &str) -> String {
    let words = net_words::not_sent(&e, who);
    net_words::logged("cannot send the start", e, words)
}

/// What the turn thread is given: the state to run and this machine's
/// orders.
type Job = (GameState, CommandBuffer);
/// What it gives back: the state after the turn and its report, or why
/// the turn failed.
pub type Turned = Result<(GameState, TurnReport, Vec<CommandBuffer>), String>;

/// What the turn thread is asked to do.
enum Work {
    Turn(Box<Job>, Watched),
    /// This machine's player says something.
    Say(Recipients, String),
    /// The player's orders in the turn's battles (plan 4.8).
    Battle(Vec<Command>),
    /// The player's next step through them.
    Step(BattleStep),
}

/// Whether a turn's battles have a player before them, or nobody (a run
/// without a window), who cedes them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Watched {
    Yes,
    No,
}

/// What the window hears of a turn's battles, in the order it happens.
#[derive(Debug)]
pub enum BattleEvent {
    /// They start, or start again with a new host.
    Begin,
    /// The turn as it now comes out.
    Shown(Fought),
    News(BattleNews),
}

/// The turn as it now comes out while its battles are fought: the state
/// before it, after it, and its report.
pub type Fought = Box<(GameState, GameState, TurnReport)>;

/// The player, to the turn thread, while a turn's battles are fought: each
/// new outcome goes to the window, and the window's orders come back.
struct Watcher<'a> {
    inbox: &'a Receiver<Work>,
    shown: &'a Sender<BattleEvent>,
    watched: Watched,
    /// The player's moves in the battles, read while looking for talk.
    moves: VecDeque<BattleMove>,
    /// Lines said meanwhile, to send with the next.
    said: Vec<(Recipients, String)>,
    told: &'a Sender<News>,
    /// Who left and who came back meanwhile.
    moved: Vec<News>,
    /// Whom the window has been told are gone ([`tell_seats`]).
    away: &'a mut Vec<u8>,
    awake: &'a Awake,
    /// A host's players.
    players: &'a mut Players,
    /// Whom everyone has been told are at a host's table ([`tell_seats`]).
    known: &'a mut Vec<u8>,
    /// A host's way in for who comes back.
    door: &'a mut Option<Box<Door>>,
    /// Whether the others play on without this host, once it asked in the battles.
    gone_on: Option<bool>,
    leaves: &'a Leaving,
    /// This machine's empire.
    me: u8,
    host: HostWord<'a>,
}

/// Tells a guest's window when the host falls silent and when it is heard
/// again.
struct HostWord<'a> {
    /// The host's empire, where it is known.
    empire: Option<u8>,
    /// Whether the window was told that it is silent.
    silent: &'a mut bool,
    told: &'a Sender<News>,
}

impl HostWord<'_> {
    fn quiet(&mut self, silence: Duration) {
        if let (Some(empire), true) = (self.empire, silence >= moo3_net::HOST_QUIET) {
            if !std::mem::replace(self.silent, true) {
                let _ = self.told.send(News::Silent { empire, host: true });
            }
        }
    }

    fn heard(&mut self) {
        if let (true, Some(empire)) = (std::mem::take(self.silent), self.empire) {
            let _ = self.told.send(News::Answers { empire });
        }
    }
}

impl Watcher<'_> {
    /// Sets work that comes during a turn where it belongs.
    fn take(&mut self, w: Work) {
        match w {
            Work::Battle(orders) => self.moves.push_back(BattleMove::Orders(orders)),
            Work::Step(step) => self.moves.push_back(BattleMove::Step(step)),
            Work::Say(to, text) => self.said.push((to, text)),
            // A turn is never handed over while one is out.
            Work::Turn(..) => {}
        }
    }
}

/// Whether the players of a host that stood still play on without it. Who is
/// `leaving` looks for nobody.
fn went_on(leaving: &Leaving, door: &mut Option<Box<Door>>, players: &Players) -> bool {
    let at = players.machines();
    leaving.gone() || door.as_mut().is_some_and(|d| d.went_on(&at))
}

impl BattleSide for Watcher<'_> {
    fn begin(&mut self) {
        // What was meant for battles started again counts no more.
        self.moves.clear();
        let _ = self.shown.send(BattleEvent::Begin);
    }

    fn shown(&mut self, before: &GameState, state: &GameState, report: &TurnReport) {
        let fought = (before.clone(), state.clone(), report.clone());
        let _ = self.shown.send(BattleEvent::Shown(Box::new(fought)));
    }

    fn told(&mut self, news: &BattleNews) {
        let _ = self.shown.send(BattleEvent::News(news.clone()));
    }

    fn news(&mut self, news: News) {
        if matches!(
            news,
            News::Left { .. } | News::Back { .. } | News::At { .. }
        ) {
            self.moved.push(news);
        }
        note_away(self.away, news);
        let _ = self.told.send(news);
    }

    fn host_quiet(&mut self, silence: Duration) {
        self.host.quiet(silence);
    }

    fn host_heard(&mut self) {
        self.host.heard();
    }

    fn alone(&mut self) -> bool {
        self.awake.just_back() && !self.players.all_left()
    }

    fn given_up(&mut self) -> bool {
        if !self.alone() {
            return false;
        }
        let gone_on = went_on(self.leaves, self.door, self.players);
        self.gone_on = Some(gone_on);
        gone_on
    }

    fn let_in(&mut self, seats: &mut Vec<moo3_net::turn::Seat>, state: &GameState) {
        let Some(d) = self.door.as_mut() else {
            return;
        };
        let before = seats.len();
        d.admit(seats, self.me, state);
        d.list(seats.len(), fallen_people(&d.record.start, state));
        if seats.len() == before {
            return;
        }
        for s in &seats[before..] {
            // The turn says that they are back.
            if !self.known.contains(&s.empire) {
                self.known.push(s.empire);
            }
        }
        self.players.seated(seats, self.awake.just_back());
        self.leaves.seated(seats, self.me);
    }

    fn said(&mut self) -> Vec<(Recipients, String)> {
        while let Ok(w) = self.inbox.try_recv() {
            self.take(w);
        }
        std::mem::take(&mut self.said)
    }

    fn next(&mut self, wait: Duration) -> Option<BattleMove> {
        let done = Some(BattleMove::Step(BattleStep::Done));
        if self.watched == Watched::No {
            return done;
        }
        if self.moves.is_empty() {
            match self.inbox.recv_timeout(wait) {
                Ok(w) => self.take(w),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return done,
            }
        }
        self.moves.pop_front()
    }
}

/// How long the turn thread waits for work before it reads the chat.
const LISTEN: Duration = Duration::from_millis(30);

/// How long a new host waits for the other players to come, and they try
/// to reach it.
const TAKE_OVER: Duration = Duration::from_secs(15);
/// How long a player left alone tries to open the game for the others to
/// come back to.
const ALONE: Duration = Duration::from_secs(3);

/// How long a door that is shut waits at least before it is tried again.
const OPEN_AGAIN: Duration = Duration::from_secs(1);

/// How long a machine that was away looks for the others' game, once it has
/// a network. Only a player whose friends are really gone waits so long.
const LOOK_FOR_THEM: Duration = Duration::from_secs(15);
/// How long it looks at most, when the network is slow to come back.
const NETWORK_BACK: Duration = Duration::from_secs(60);
/// How long it waits from one knock to the next.
const KNOCK_AGAIN: Duration = Duration::from_millis(500);

/// How a machine that was away looks for the others' game ([`Look::new`]).
const LOOK: (Duration, Duration, Duration) = (KNOCK_AGAIN, LOOK_FOR_THEM, NETWORK_BACK);

/// How long a player who was away knocks at a machine's port, which is one
/// trip there and back, and waits before asking again in a relay's room.
const KNOCK: Duration = Duration::from_secs(3);

/// How long the last player left, whose computer was there all the time, waits
/// for an answer at the lost host's port before it hosts the game itself: as
/// long as a relay has. The host's computer may be very busy.
const BUSY_HOST: Duration = relay::GREETING_TIMEOUT;

/// How long after a first answer a host has to answer again ([`Way::knock`]).
const STILL_THERE: Duration = Duration::from_secs(1);

/// What stopped the network game of a player the others gave up.
pub const GIVEN_UP: &str = "the others went on without this computer";
/// The same for a player whose computer is not why ([`Connection::did_not_answer`]):
/// the network between the two was away, or the host stood still and is back.
pub const CUT_OFF: &str = "this computer lost touch with the host";

/// What a player needs to go on when the host is lost (plan 4.7): who
/// is in the game and where, the game's port, and the versions to greet
/// a new host with.
pub struct Successor {
    pub roster: moo3_net::Roster,
    pub port: u16,
    /// Which of this machine's addresses it hosts at: every one.
    open_at: IpAddr,
    pub versions: Versions,
    /// The relay room the game meets in, which the new host opens again
    /// with the same code; without one, players meet at the new host's
    /// address.
    pub room: Option<Room>,
    /// How long this machine waits for the lost host's answer at its port
    /// before it hosts alone ([`BUSY_HOST`]).
    host_answers: Duration,
    /// Where a new host answers searches of the local network, for a game
    /// whose host was on it.
    pub listed_at: Option<SocketAddr>,
    /// The empires of hosts lost since the last turn, whom `state` still
    /// counts as playing; one who comes back is taken off.
    gone: Vec<u8>,
    /// Who has left the table and not come back, however long ago. One of the
    /// game's people whose empire is the computer's in `state` and who is not
    /// among them is there: just back, or of a saved game that has just gone on.
    /// The next turn gives them their empire.
    away: Vec<u8>,
    /// The game so far: a new host sends it to players who come back, and
    /// its last turn's orders to one the old host left a turn behind.
    pub record: SaveGame,
    /// The state before its last turn, as the [`Door`] keeps it.
    before: Option<GameState>,
}

/// How a game goes on after its host is lost.
struct TakenOver {
    role: Role,
    /// The new host's empire.
    by: u8,
    /// The lost host's.
    was: u8,
    /// This machine hosts now: the way back in for players who drop.
    door: Option<Box<Door>>,
    /// The orders of a turn the others have played and this machine has
    /// not: the old host went while it sent them out.
    missed: Option<Vec<CommandBuffer>>,
}

impl TakenOver {
    /// Tells the player: the old host has left, and who hosts now, or that
    /// nobody else is there. Nobody can come in where all others have fallen
    /// in `state`. No line is lost where the old host's empire fell: its player
    /// is out of the game, which goes on here.
    fn tell(&self, state: &GameState, told: &Sender<News>) {
        let _ = told.send(News::Left { empire: self.was });
        match &self.role {
            Role::Host(seats) if seats.is_empty() => {
                let door = self.door.as_ref();
                let open = door.is_some_and(|d| d.told_open && d.awaits(self.by, state));
                if !fallen(state, self.was) {
                    let _ = told.send(News::Alone { open });
                    return;
                }
                let _ = told.send(News::Hosts { empire: self.by });
                if open {
                    let _ = told.send(News::Open);
                }
            }
            _ => {
                let _ = told.send(News::Hosts { empire: self.by });
            }
        }
    }
}

/// The turn a game is at, and the orders that brought it there.
type LastTurn = (u32, Vec<CommandBuffer>);

/// The last turn as the message a new host and its players exchange.
fn last_turn((turn, orders): &LastTurn) -> Message {
    Message::TurnOrders {
        turn: *turn,
        orders: orders.iter().map(|b| (b.clone(), [0; 32])).collect(),
    }
}

/// The last turn the other machine has played.
fn hear_last(conn: &mut Connection, wait: Duration) -> Result<LastTurn, NetError> {
    conn.set_timeout(Some(wait));
    let m = conn.recv()?;
    conn.set_timeout(None);
    match m {
        // They are in the game already.
        Message::Heartbeat { .. } => hear_last(conn, wait),
        Message::TurnOrders { turn, orders } => {
            Ok((turn, orders.into_iter().map(|(b, _)| b).collect()))
        }
        other => Err(NetError::Unexpected(Box::new(other))),
    }
}

/// The orders this machine, at `mine`, has yet to play to be where `other`
/// is.
fn missed(mine: &LastTurn, other: LastTurn) -> Option<Vec<CommandBuffer>> {
    (other.0 == mine.0 + 1).then_some(other.1)
}

impl Successor {
    /// From the game's start message; a guest finds the port from its
    /// connection to the host.
    pub fn new(joined: &Joined, versions: Versions) -> Successor {
        let host = match &joined.role {
            Role::Guest(c) => c.peer().ok(),
            Role::Host(_) => None,
        };
        let near = host.is_some_and(|a| on_local_network(a.ip())) && joined.room.is_none();
        let mut roster = moo3_net::Roster::new(&joined.start);
        // A host does not know its own address, but its players do: they
        // may have to find it again once it has come back as one of them.
        let host_empire = roster.host;
        for p in &mut roster.people {
            if let Some(a) = host.filter(|_| p.empire == host_empire) {
                p.address = a.ip().to_string();
            }
        }
        Successor {
            roster,
            port: host.map_or(moo3_net::DEFAULT_PORT, |a| a.port()),
            open_at: Ipv4Addr::UNSPECIFIED.into(),
            versions,
            room: joined.room.clone(),
            host_answers: BUSY_HOST,
            listed_at: near.then_some(moo3_net::LISTED_AT),
            gone: Vec::new(),
            away: joined.away.clone(),
            record: SaveGame {
                build: joined.build,
                data: versions.data,
                start: joined.start.clone(),
                original: joined.original.clone(),
                turns: joined.turns.clone(),
                notes: Vec::new(),
                waiting: None,
                stored: joined.stored.clone(),
            },
            before: None,
        }
    }

    /// [`take_over`](Self::take_over) for the guest `role`, whose host is lost.
    fn go_on(
        &mut self,
        me: u8,
        state: &GameState,
        role: &Role,
        awake: &Awake,
    ) -> Result<TakenOver, String> {
        // That it was slow of late is reason enough to look for the others, but
        // not to say that it was why.
        let silent = matches!(role, Role::Guest(conn) if conn.did_not_answer());
        let left = matches!(role, Role::Guest(conn) if conn.goodbye().load(Ordering::Relaxed));
        let gone_on = self.take_over(me, state, role.look(awake), left);
        gone_on.map_err(|why| match why == GIVEN_UP && !silent {
            true => CUT_OFF.into(),
            false => why,
        })
    }

    /// Somebody left the table or came back to it, or is elsewhere now.
    fn note(&mut self, news: News) {
        note_away(&mut self.away, news);
        match news {
            News::Back { empire } => self.gone.retain(|e| *e != empire),
            News::At { empire, ip } => {
                let mut people = self.roster.people.iter_mut();
                if let Some(p) = people.find(|p| p.empire == empire) {
                    p.address = ip.to_string();
                }
            }
            _ => {}
        }
    }

    /// Whether `empire`'s player goes on with the game at `state` once the host
    /// is lost, on this machine (`me`) or another.
    fn goes_on(&self, state: &GameState, me: u8, empire: u8) -> bool {
        !self.gone.contains(&empire)
            && (empire == me || person_plays(state, empire) || !self.away.contains(&empire))
            && !fallen(state, empire)
    }

    /// The other players who go on with the game.
    fn others_playing(&self, state: &GameState, me: u8) -> Vec<u8> {
        let people = self.roster.people.iter().map(|p| p.empire);
        people
            .filter(|&e| e != me && self.goes_on(state, me, e))
            .collect()
    }

    /// The host is lost: the people still playing ([`goes_on`](Self::goes_on),
    /// which comes out alike on every machine) go on
    /// with the first of them, lowest empire first (`Roster::successors`).
    /// This machine (`me`) hosts if it comes first, waiting for the
    /// others; otherwise it joins the first it can reach. The two sides
    /// tell each other the last turn they played, so that one the old host
    /// left behind catches up.
    ///
    /// A machine that was away looks for the others first (`look`): if the
    /// old host is still there, or another has taken over and gone on, it was
    /// dropped itself, and does not host a second game. An old host that `left`
    /// on purpose said so, and is not looked for.
    fn take_over(
        &mut self,
        me: u8,
        state: &GameState,
        mut look: Option<Look>,
        left: bool,
    ) -> Result<TakenOver, String> {
        let was = self.roster.host;
        self.gone.push(was);
        note_away(&mut self.away, News::Left { empire: was });
        let others = self.others_playing(state, me);
        for p in &mut self.roster.people {
            p.connected = p.empire == me || others.contains(&p.empire);
        }
        let next: Vec<(u8, String)> = self
            .roster
            .successors()
            .iter()
            .map(|p| (p.empire, p.address.clone()))
            .collect();
        // Nobody is there who could play on without this machine.
        if left && next.iter().all(|p| p.0 == me) {
            look = None;
        }
        let before: Vec<IpAddr> = next
            .iter()
            .take_while(|p| p.0 != me)
            .filter_map(|p| p.1.parse().ok())
            .collect();
        // A new host may wait for this machine where the old one was: it is
        // joined, not knocked at. In a room nobody can tell them apart.
        if let (Some(l), None, false) = (&mut look, &self.room, left || before.is_empty()) {
            let old = self.machines(&[was]);
            if !old.iter().any(|a| before.contains(a))
                && l.once(&mut |until| self.knock(&old, until))
            {
                return Err(GIVEN_UP.into());
            }
        }
        let orders = self.record.turns.last().map(|t| t.orders.clone());
        let mine: LastTurn = (state.turn, orders.unwrap_or_default());
        for (i, (empire, address)) in next.iter().enumerate() {
            if *empire == me {
                let others: Vec<u8> = next[i + 1..].iter().map(|p| p.0).collect();
                // Any of the others may host by now.
                let all = next.iter().map(|p| p.0).filter(|e| *e != me);
                let all: Vec<u8> = all.chain((!left).then_some(was)).collect();
                let there = self.machines(&all);
                let look = look.map(|l| (l, there));
                let (seats, door, missed) = self.host_again(&others, &mine, (me, state), look)?;
                self.roster.host_changed(me);
                return Ok(TakenOver {
                    role: Role::Host(seats),
                    by: me,
                    was,
                    door,
                    missed,
                });
            }
            match self.join_again(address, me, &mine, look.is_some()) {
                Ok((mut conn, missed)) => {
                    conn.plays_with(*empire);
                    self.roster.host_changed(*empire);
                    return Ok(TakenOver {
                        role: Role::Guest(conn),
                        by: *empire,
                        was,
                        door: None,
                        missed,
                    });
                }
                Err(e) if look.is_some() && gone_on(&e) => return Err(GIVEN_UP.into()),
                Err(_) => {}
            }
        }
        Err(net_words::NOBODY_HOSTS.into())
    }

    /// Where the players of `empires` are, as far as it is known.
    fn machines(&self, empires: &[u8]) -> Vec<IpAddr> {
        let people = self.roster.people.iter();
        people
            .filter(|p| empires.contains(&p.empire))
            .filter_map(|p| p.address.parse().ok())
            .collect()
    }

    /// Whether another machine hosts the game: one of `machines`, or in its
    /// room. Nobody is seated by it.
    fn knock(&self, machines: &[IpAddr], until: Instant) -> Knock {
        match self.way() {
            Ok(way) => way.knock(machines, until),
            // The relay's name cannot be looked up, which it could before.
            Err(_) => Knock::NoNetwork,
        }
    }

    /// The game's room, or its port here, to open again. The old host's may
    /// take a moment to come free.
    fn way(&self) -> Result<Way, NetError> {
        Ok(match &self.room {
            Some(room) => Way::Room {
                relay: relay::parse_relay(&room.relay)?,
                code: room.code.clone(),
            },
            None => Way::Port((self.open_at, self.port).into()),
        })
    }

    /// Host on the game's port (or in its room) until `others` have come back (or
    /// [`TAKE_OVER`] has passed); each says which empire it plays and the
    /// last turn it played, and hears the last turn any of them did.
    /// Returns their seats, the door for those who come later, and the
    /// orders this machine missed.
    ///
    /// A machine that was away looks on `machines` whether another hosts
    /// (`look`). Alone it does so first; with others to come it opens at once,
    /// as they wait no longer than it would look, and looks while it waits.
    /// A room needs no look: only one machine can open it.
    #[allow(clippy::type_complexity)]
    fn host_again(
        &self,
        others: &[u8],
        mine: &LastTurn,
        (me, state): (u8, &GameState),
        look: Option<(Look, Vec<IpAddr>)>,
    ) -> Result<
        (
            Vec<moo3_net::turn::Seat>,
            Option<Box<Door>>,
            Option<Vec<CommandBuffer>>,
        ),
        String,
    > {
        let mut seats: Vec<moo3_net::turn::Seat> = Vec::new();
        let (mut look, there) = look.map_or((None, Vec::new()), |(l, m)| (Some(l), m));
        let mut knock = |until| self.knock(&there, until);
        if let (Some(l), None) = (&mut look, &self.room) {
            let answered = match others.is_empty() {
                // Nobody waits for this machine meanwhile.
                true if !l.unsure => l.once(&mut |until| match self.way() {
                    Ok(way) => way.knock_for(&there, until, self.host_answers),
                    Err(_) => Knock::NoNetwork,
                }),
                true => l.until_answered(&mut knock),
                false => l.once(&mut knock),
            };
            if answered {
                return Err(GIVEN_UP.into());
            }
        }
        let opened = self.open_again(others.is_empty(), &mut look, &mut knock, Instant::now)?;
        let Some((mut entrance, mut until)) = opened else {
            return Ok((seats, None, None));
        };
        let unsure = look.as_ref().is_some_and(|l| l.unsure);
        let away = match entrance.way().filter(|_| unsure && entrance.is_open()) {
            Some(way @ Way::Port(_)) => elsewhere(&there).map(|there| (way, there)),
            _ => None,
        };
        let (tell, answers) = channel::<Knock>();
        if let Some((way, there)) = away {
            if others.is_empty() {
                // The old host may have slept as well, and have opened its
                // door again just before this one.
                if way.knock(&there, Instant::now()).is_there() {
                    return Err(GIVEN_UP.into());
                }
            } else {
                until = until.max(Instant::now() + TAKE_OVER);
                thread::spawn(move || {
                    while tell.send(way.knock(&there, Instant::now())).is_ok() {
                        thread::sleep(KNOCK_AGAIN);
                    }
                });
            }
        }
        let mut host = Host::unlistening(self.versions);
        // Each one's number on this host's table and where they are.
        let mut came: Vec<(u8, u8, String)> = vec![(moo3_net::lobby::HOST, me, String::new())];
        let mut latest = mine.clone();
        while seats.len() < others.len() && std::time::Instant::now() < until {
            // Nobody comes, as they play on elsewhere.
            if seats.is_empty() && answers.try_iter().any(Knock::is_there) {
                return Err(GIVEN_UP.into());
            }
            let Ok(Some(conn)) = entrance.next() else {
                thread::sleep(Duration::from_millis(20));
                continue;
            };
            let back = host
                .admit(conn)
                .and_then(|(mut conn, client, _)| match conn.recv()? {
                    Message::PlayerJoined { empire } => {
                        let last = hear_last(&mut conn, moo3_net::conn::HELLO_TIMEOUT)?;
                        Ok((conn, client, empire, last))
                    }
                    other => Err(NetError::Unexpected(Box::new(other))),
                });
            if let Ok((conn, client, empire, last)) = back {
                if others.contains(&empire) && !seats.iter().any(|s| s.empire == empire) {
                    if last.0 > latest.0 {
                        latest = last;
                    }
                    came.push((client, empire, address_of(Some(&conn))));
                    seats.push(moo3_net::turn::Seat::new(conn, empire));
                }
            }
        }
        // Who comes in later learns from the record who hosts now and where
        // everyone is, to go on if this host is lost too.
        let mut record = self.record.clone();
        renumber(&mut record.start.people, &came);
        let word = last_turn(&latest);
        seats.retain_mut(|s| s.conn.send(&word).is_ok());
        for (_, empire, address) in &came {
            if let Ok(ip) = address.parse() {
                tell_where(&mut seats, *empire, ip);
            }
        }
        let name = state
            .empire(EmpireId(me.into()))
            .map_or_else(String::new, |e| format!("{}'s game", e.name));
        let info = GameInfo {
            protocol: self.versions.protocol,
            port: self.port,
            name,
            players: seats.len() as u8 + 1,
            seats: (self.record.start.people.len() - fallen_people(&self.record.start, state))
                as u8,
            started: true,
        };
        let listing = self.listed_at.map(|at| match entrance.is_open() {
            true => Listing::open(at, info).0,
            false => Listing::shut(at, info),
        });
        let door = Door {
            told_open: entrance.is_open(),
            doorman: Doorman::new(entrance, host, &record.start),
            waits: None,
            record,
            before: self.before.clone(),
            listing,
        };
        Ok((seats, Some(Box::new(door)), missed(mine, latest)))
    }

    /// Opens the game's port or room for [`host_again`](Self::host_again),
    /// trying as long as the others wait, or [`ALONE`]: the way in, and until
    /// when the others are waited for. `None` for one `alone` who has no way to
    /// try again. `now` is the clock.
    fn open_again(
        &self,
        alone: bool,
        look: &mut Option<Look>,
        knock: &mut impl FnMut(Instant) -> Knock,
        mut now: impl FnMut() -> Instant,
    ) -> Result<Option<(Entrance, Instant)>, String> {
        // Alone, there is nobody to wait for: only the door to open.
        let wait = if alone { ALONE } else { TAKE_OVER };
        let mut until = now() + wait;
        loop {
            let (way, opened) = match self.way() {
                Ok(way) => {
                    let opened = way.open();
                    (Some(way), opened)
                }
                Err(e) => (None, Err(e)),
            };
            // Another may have it open, or the relay is out of reach still.
            if let (Err(e), Some(l)) = (&opened, look.as_mut()) {
                if self.room.is_some() && matches!(e, NetError::Io(_)) {
                    l.not_yet();
                }
                if l.once(knock) {
                    return Err(GIVEN_UP.into());
                }
                until = until.max(l.until);
            }
            // Asked once for both cases: one alone never gets to the second.
            let late = now() >= until;
            match opened {
                Ok(e) => return Ok(Some((e, until))),
                // Alone it goes on all the same, and the door is tried again.
                Err(_) if alone && late => match way {
                    Some(at) => {
                        let next = Some(now() + OPEN_AGAIN);
                        return Ok(Some((Entrance::Shut { at, next }, until)));
                    }
                    None => return Ok(None),
                },
                Err(e) if late => {
                    return Err(match look {
                        // The host has it still, and stands still itself.
                        Some(l) if !l.unsure => net_words::HOST_SILENT.into(),
                        // The room is still held: the others may be in it.
                        Some(_) if self.room.is_some() => GIVEN_UP.into(),
                        _ => {
                            let port = self.room.is_none().then_some(self.port);
                            let words = net_words::not_taken_over(&e, port);
                            net_words::logged("cannot take over", e, words)
                        }
                    });
                }
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    /// Reach the new host at `address` on the game's port, or in the game's
    /// room (trying for up
    /// to [`TAKE_OVER`]) and say which empire this machine plays. A
    /// connection that breaks off is tried again too: the old host's port
    /// can still take one while its machine goes. For a machine that was
    /// `away`, a host whose game has [`gone_on`] ends it.
    #[allow(clippy::type_complexity)]
    fn join_again(
        &self,
        address: &str,
        me: u8,
        mine: &LastTurn,
        away: bool,
    ) -> Result<(Connection, Option<Vec<CommandBuffer>>), NetError> {
        let until = std::time::Instant::now() + TAKE_OVER;
        let join = || -> Result<(Connection, Option<Vec<CommandBuffer>>), NetError> {
            let mut conn = match &self.room {
                Some(room) => room.join()?,
                None => Connection::connect((address, self.port))?,
            };
            // Nobody may be there to answer, in a room whose host is asleep.
            conn.set_timeout(Some(TAKE_OVER));
            conn.hello(&self.versions, &format!("{TAKES_OVER}{me}"))?;
            conn.send(&Message::PlayerJoined { empire: me })?;
            conn.send(&last_turn(mine))?;
            // The new host answers once everyone is there.
            let latest = hear_last(&mut conn, TAKE_OVER * 2)?;
            conn.stay_heard();
            Ok((conn, missed(mine, latest)))
        };
        loop {
            match join() {
                Ok(conn) => return Ok(conn),
                Err(e) if away && gone_on(&e) => return Err(e),
                Err(e) if std::time::Instant::now() >= until => return Err(e),
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
        }
    }
}

/// Whether what came of joining a new host ([`Successor::join_again`]) says
/// that a game is there which has gone on: it does not wait for a player who
/// takes over with it, and answers as to one who comes back.
fn gone_on(e: &NetError) -> bool {
    matches!(e, NetError::Unexpected(_))
}

/// The `machines` that are not this one; `None` when there are none.
fn elsewhere(machines: &[IpAddr]) -> Option<Vec<IpAddr>> {
    let here = |m: &IpAddr| own_address(&SocketAddr::new(*m, 1)) == Some(*m);
    let there: Vec<IpAddr> = machines.iter().copied().filter(|m| !here(m)).collect();
    (!there.is_empty()).then_some(there)
}

/// Gives `people` (client, empire, address) the numbers and addresses that
/// a new host knows them by (`came`, itself first); the others get numbers
/// from 255 down, which nobody at its table has.
fn renumber(people: &mut [(u8, u8, String)], came: &[(u8, u8, String)]) {
    let mut unused = u8::MAX;
    for p in people {
        if let Some(c) = came.iter().find(|c| c.1 == p.1) {
            p.clone_from(c);
        } else {
            p.0 = unused;
            unused -= 1;
        }
    }
}

/// Whether `ip` is this machine or on a local network, not the internet.
fn on_local_network(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
    }
}

/// Whether a person, not the computer, plays `empire` in `state`.
fn person_plays(state: &GameState, empire: u8) -> bool {
    let empire = state.empire(EmpireId(empire.into()));
    empire.is_some_and(|e| e.controller == moo3_sim::Controller::Human)
}

/// The host tells the players at its table where `empire`'s is.
fn tell_where(seats: &mut [moo3_net::turn::Seat], empire: u8, ip: IpAddr) {
    for s in seats.iter_mut().filter(|s| s.empire != empire) {
        // Who is gone is found when next read.
        let _ = s.conn.send(&Message::PlayerAt { empire, ip });
    }
}

/// Keeps in `away` who has left and not come back, as this machine was told.
fn note_away(away: &mut Vec<u8>, news: News) {
    match news {
        News::Left { empire } if !away.contains(&empire) => away.push(empire),
        News::Back { empire } => away.retain(|e| *e != empire),
        _ => {}
    }
}

/// The host tells every player, and its own window, who has left the table
/// or come back to it since it last did (`known`). Who left while a turn
/// waited, or under the host before this one, is `away`: all have heard it.
fn tell_seats(
    seats: &mut [moo3_net::turn::Seat],
    known: &mut Vec<u8>,
    away: &mut Vec<u8>,
    told: &Sender<News>,
) {
    known.retain(|e| !away.contains(e));
    away.clear();
    let now: Vec<u8> = seats.iter().map(|s| s.empire).collect();
    let left = known.iter().filter(|e| !now.contains(e));
    let back = now.iter().filter(|e| !known.contains(e));
    let words: Vec<(News, Message)> = left
        .map(|&empire| (News::Left { empire }, Message::PlayerLeft { empire }))
        .chain(back.map(|&empire| (News::Back { empire }, Message::PlayerJoined { empire })))
        .collect();
    for (news, message) in words {
        for s in seats.iter_mut() {
            // Who is gone is found when next read.
            let _ = s.conn.send(&message);
        }
        let _ = told.send(news);
    }
    *known = now;
}

/// Whom a host has had at its table: where they are, and whether each has said
/// goodbye.
#[derive(Default)]
struct Players(BTreeMap<u8, (Option<IpAddr>, Arc<AtomicBool>)>);

impl Players {
    /// Who sits there now. Who was lost before, with no stop (`just_back`) for
    /// which they could have given this host up, is not to be looked for.
    fn seated(&mut self, seats: &[moo3_net::turn::Seat], just_back: bool) {
        for (e, (_, gone)) in &self.0 {
            if !just_back && !seats.iter().any(|s| s.empire == *e) {
                gone.store(true, Ordering::Relaxed);
            }
        }
        for s in seats {
            let p = self.0.entry(s.empire).or_default();
            p.1 = s.goodbye();
            if let Ok(a) = s.conn.peer() {
                p.0 = Some(a.ip());
            }
        }
    }

    /// Whether everyone who is gone left on purpose, once all are: then nobody
    /// plays on without this host.
    fn all_left(&self) -> bool {
        !self.0.is_empty() && self.0.values().all(|p| p.1.load(Ordering::Relaxed))
    }

    fn machines(&self) -> Vec<IpAddr> {
        self.0.values().filter_map(|p| p.0).collect()
    }
}

/// How a machine says goodbye when its player leaves the game, whatever the turn
/// thread is doing.
#[derive(Default)]
struct Leaving {
    /// The player has left.
    gone: AtomicBool,
    /// The connections to say it on: a guest's to its host, or a host's to its
    /// players.
    farewells: Mutex<Vec<moo3_net::conn::Farewell>>,
    /// A host's way in for others.
    entrance: Mutex<Weak<Mutex<Entrance>>>,
}

impl Leaving {
    /// The game goes on in `role`, with this `door`.
    fn plays(&self, role: &Role, me: u8, door: Option<&Door>) {
        *hold(&self.entrance) =
            door.map_or_else(Weak::new, |d| Arc::downgrade(&d.doorman.entrance));
        match role {
            Role::Guest(conn) => self.says_on(vec![conn.farewell(me)]),
            Role::Host(seats) => self.seated(seats, me),
        }
    }

    /// Who sits at a host's table now.
    fn seated(&self, seats: &[moo3_net::turn::Seat], me: u8) {
        self.says_on(seats.iter().map(|s| s.conn.farewell(me)).collect());
    }

    fn says_on(&self, farewells: Vec<moo3_net::conn::Farewell>) {
        *hold(&self.farewells) = farewells;
        if self.gone() {
            self.say();
        }
    }

    fn gone(&self) -> bool {
        self.gone.load(Ordering::SeqCst)
    }

    fn say(&self) {
        self.gone.store(true, Ordering::SeqCst);
        // The door shuts first: a player who hears it may look here at once,
        // or open the game's room again.
        let entrance = hold(&self.entrance).upgrade();
        if let Some(e) = entrance {
            hold(&e).shut(None);
        }
        let farewells = std::mem::take(&mut *hold(&self.farewells));
        moo3_net::conn::Farewell::say_all(&farewells);
    }
}

impl Drop for NetTurns {
    /// The player leaves the game, or ends the program, which waits for no
    /// thread: the host, or a host's players, are told here.
    fn drop(&mut self) {
        self.leaving.say();
    }
}

/// The turns of a networked game, run on their own thread, and the chat
/// beside them.
pub struct NetTurns {
    jobs: Sender<Work>,
    done: Receiver<Turned>,
    heard: Receiver<Heard>,
    fought: Receiver<BattleEvent>,
    news: Receiver<News>,
    leaving: Arc<Leaving>,
    /// A turn is out and its result not yet taken.
    pub busy: bool,
}

impl NetTurns {
    /// Start the turn thread for `empire`'s seat, in the game `state`
    /// (whose treaties say who is an ally until the first turn is played).
    /// With a `door`, the host lets players who dropped back in, between
    /// turns and while it waits for the others to end one.
    pub fn spawn(role: Role, empire: u8, state: &GameState, door: Option<Box<Door>>) -> NetTurns {
        NetTurns::spawn_with(role, empire, state, door, None)
    }

    /// [`NetTurns::spawn`], going on with a new host (`successor`) if the
    /// host is lost: a turn the host left in the middle of is played again
    /// from its start with the new host.
    pub fn spawn_with(
        role: Role,
        empire: u8,
        state: &GameState,
        door: Option<Box<Door>>,
        successor: Option<Successor>,
    ) -> NetTurns {
        NetTurns::spawn_awake(role, empire, state, door, successor, Awake::watch())
    }

    /// [`NetTurns::spawn_with`], with what tells whether this machine stood
    /// still.
    fn spawn_awake(
        role: Role,
        empire: u8,
        state: &GameState,
        door: Option<Box<Door>>,
        successor: Option<Successor>,
        awake: Awake,
    ) -> NetTurns {
        let (mut role, mut door) = (role, door);
        let mut successor = successor;
        let (jobs, inbox) = channel::<Work>();
        let (outbox, done) = channel::<Turned>();
        let (ears, heard) = channel::<Heard>();
        let (shown, fought) = channel::<BattleEvent>();
        let (told, news) = channel::<News>();
        let mut last = state.clone();
        let leaving = Arc::new(Leaving::default());
        if let (Role::Guest(conn), Some(s)) = (&mut role, &successor) {
            conn.plays_with(s.roster.host);
        }
        leaving.plays(&role, empire, door.as_deref());
        let leaves = leaving.clone();
        thread::spawn(move || {
            if let Role::Guest(conn) = &mut role {
                conn.stay_heard();
            }
            // Reading chat stops after a failure; the next turn reports it.
            let mut listening = true;
            // How long a guest has not heard the host.
            let mut host_quiet = Quiet::new(std::time::Instant::now());
            // Whether the window was told so.
            let mut host_silent = false;
            // Who a host has at its table, to tell everyone who comes and
            // goes.
            let mut known: Vec<u8> = match &role {
                Role::Host(seats) => seats.iter().map(|s| s.empire).collect(),
                Role::Guest(_) => Vec::new(),
            };
            let mut away: Vec<u8> = Vec::new();
            // A host's players, also once they are lost.
            let mut players = Players::default();
            loop {
                if let Role::Host(seats) = &role {
                    // Who comes in after a stop has not given this host up,
                    // and it has looked for those who were there before.
                    if seats.is_empty() {
                        awake.settled();
                    }
                    players.seated(seats, awake.just_back());
                    leaves.plays(&role, empire, door.as_deref());
                }
                let accompanied = matches!(&role, Role::Host(seats) if !seats.is_empty());
                let mut lines = Vec::new();
                match inbox.recv_timeout(LISTEN) {
                    Ok(Work::Turn(job, watched)) => {
                        let (start, mine) = *job;
                        let (mut state, mut result);
                        let mut watcher = Watcher {
                            inbox: &inbox,
                            shown: &shown,
                            watched,
                            moves: VecDeque::new(),
                            said: Vec::new(),
                            told: &told,
                            moved: Vec::new(),
                            away: &mut away,
                            awake: &awake,
                            players: &mut players,
                            known: &mut known,
                            door: &mut door,
                            gone_on: None,
                            leaves: &leaves,
                            me: empire,
                            host: HostWord {
                                empire: successor.as_ref().map(|s| s.roster.host),
                                silent: &mut host_silent,
                                told: &told,
                            },
                        };
                        let begun = Instant::now();
                        // This host stood still, and nobody plays on without it.
                        let mut woke = false;
                        let mut caught_up = false;
                        // Why nobody could take over from a lost host.
                        let mut stopped = None;
                        loop {
                            state = start.clone();
                            result = match &mut role {
                                Role::Host(seats) => host_turn_fought(
                                    &mut state,
                                    Some(empire),
                                    Some(mine.clone()),
                                    seats,
                                    &mut lines,
                                    &mut watcher,
                                ),
                                Role::Guest(conn) => client_turn_fought(
                                    &mut state,
                                    conn,
                                    empire,
                                    mine.clone(),
                                    &mut lines,
                                    &mut watcher,
                                ),
                            };
                            // It asked in the battles already.
                            if watcher.gone_on == Some(true) {
                                stopped = Some(GIVEN_UP.to_owned());
                                break;
                            }
                            woke |= watcher.gone_on.is_some();
                            // This host stood still, and its last player
                            // is lost: before the turn's orders are known,
                            // or since.
                            let alone = matches!(&role, Role::Host(s) if s.is_empty());
                            let asks = matches!(result, Err(TurnError::Alone));
                            if asks
                                || accompanied
                                    && alone
                                    && !woke
                                    && !watcher.players.all_left()
                                    && awake.stood_still_since(begun)
                            {
                                if went_on(&leaves, watcher.door, watcher.players) {
                                    stopped = Some(GIVEN_UP.to_owned());
                                    result = Err(TurnError::Alone);
                                    break;
                                }
                                woke = true;
                                if asks {
                                    continue;
                                }
                            }
                            // The host left before the turn's orders came:
                            // play it again with a new host.
                            let lost = matches!(role, Role::Guest(_))
                                && !leaves.gone()
                                && result.as_ref().is_err_and(moo3_net::dropped);
                            if let Some(s) = &mut successor {
                                for n in std::mem::take(&mut watcher.moved) {
                                    s.note(n);
                                }
                            }
                            match successor.as_mut().filter(|_| lost) {
                                Some(s) => match s.go_on(empire, &last, &role, &awake) {
                                    Ok(t) => {
                                        t.tell(&last, &told);
                                        watcher.host.empire = Some(t.by);
                                        *watcher.host.silent = false;
                                        role = t.role;
                                        if let Role::Host(_) = role {
                                            *watcher.door = t.door;
                                            *watcher.known = s.others_playing(&last, empire);
                                        }
                                        leaves.plays(&role, empire, watcher.door.as_deref());
                                        // The others have played it: so
                                        // does this machine, as they did.
                                        if let Some(orders) = t.missed {
                                            caught_up = true;
                                            state = start.clone();
                                            let report = state.advance(&orders);
                                            result = Ok(moo3_net::Played { report, orders });
                                            break;
                                        }
                                    }
                                    Err(why) => {
                                        stopped = Some(why);
                                        break;
                                    }
                                },
                                None => break,
                            }
                        }
                        for l in lines {
                            let _ = ears.send(l);
                        }
                        for (to, text) in std::mem::take(&mut watcher.said) {
                            let _ = match &mut role {
                                Role::Host(seats) => host_say(seats, &state, empire, to, &text),
                                Role::Guest(conn) => client_say(conn, to, &text),
                            };
                        }
                        let failed = result.is_err();
                        let hosting = matches!(role, Role::Host(_));
                        let result = result.map_err(|e| {
                            let name = |id: u8| {
                                let empire = last.empire(EmpireId(id.into()));
                                empire.map_or_else(|| "another player".into(), |e| e.name.clone())
                            };
                            let words = net_words::turn_stopped(&e, hosting, name);
                            let words = net_words::logged("the turn stopped", e, words);
                            stopped.unwrap_or(words)
                        });
                        if let Ok(p) = &result {
                            last = state.clone();
                            if let Some(d) = &mut door {
                                d.record.record(&p.orders, p.report.hash.full);
                                d.before = Some(start.clone());
                            }
                            if let Some(s) = &mut successor {
                                // The turn gave the empires of those gone to
                                // the computer, but for a turn of the old
                                // host's own.
                                if !caught_up {
                                    s.gone.clear();
                                }
                                s.record.record(&p.orders, p.report.hash.full);
                                s.before = Some(start);
                            }
                        }
                        host_quiet = Quiet::new(std::time::Instant::now());
                        if outbox
                            .send(result.map(|p| (state, p.report, p.orders)))
                            .is_err()
                            || failed
                        {
                            break;
                        }
                        if let Role::Host(seats) = &mut role {
                            tell_seats(seats, &mut known, &mut away, &told);
                        }
                        if woke {
                            let _ = told.send(News::Woke);
                        }
                        // Out of the game, whatever the window is at: the
                        // others play on, with a new host if this was theirs.
                        if fallen(&last, empire) && !leaves.gone() {
                            leaves.gone.store(true, Ordering::SeqCst);
                            let leaves = leaves.clone();
                            thread::spawn(move || leaves.say());
                        }
                    }
                    Ok(Work::Say(to, text)) => {
                        let said = match &mut role {
                            Role::Host(seats) => host_say(seats, &last, empire, to, &text),
                            Role::Guest(conn) => client_say(conn, to, &text),
                        };
                        listening &= said.is_ok();
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) if listening => {
                        let wait = Duration::from_millis(1);
                        let mut news = Vec::new();
                        let read = match &mut role {
                            Role::Host(seats) => {
                                host_listen_news(seats, &last, Some(empire), wait, &mut news)
                            }
                            Role::Guest(conn) => {
                                let before = host_quiet.so_far();
                                let read =
                                    client_listen_news(conn, wait, &mut news, &mut host_quiet);
                                let mut word = HostWord {
                                    empire: successor.as_ref().map(|s| s.roster.host),
                                    silent: &mut host_silent,
                                    told: &told,
                                };
                                if read.is_ok() && host_quiet.so_far() < before {
                                    word.heard();
                                }
                                word.quiet(host_quiet.so_far());
                                read
                            }
                        };
                        for n in news {
                            if let Some(s) = &mut successor {
                                s.note(n);
                            }
                            note_away(&mut away, n);
                            let _ = told.send(n);
                        }
                        match read {
                            Ok(read) => lines = read,
                            Err(e)
                                if matches!(role, Role::Guest(_))
                                    && !leaves.gone()
                                    && moo3_net::dropped(&e) =>
                            {
                                let next = successor.as_mut();
                                match next.map(|s| s.go_on(empire, &last, &role, &awake)) {
                                    // Between turns nobody is behind.
                                    Some(Ok(t)) if t.missed.is_none() => {
                                        t.tell(&last, &told);
                                        role = t.role;
                                        host_silent = false;
                                        host_quiet = Quiet::new(std::time::Instant::now());
                                        if let Role::Host(_) = role {
                                            door = t.door;
                                            let next = successor.as_ref();
                                            known = next.map_or_else(Vec::new, |s| {
                                                s.others_playing(&last, empire)
                                            });
                                        }
                                        leaves.plays(&role, empire, door.as_deref());
                                    }
                                    // The game stops here, and the player
                                    // is told now, not at their next turn.
                                    Some(Err(why)) => {
                                        let _ = outbox.send(Err(why));
                                        break;
                                    }
                                    _ => listening = false,
                                }
                            }
                            Err(_) => listening = false,
                        }
                        let alone = matches!(&role, Role::Host(s) if s.is_empty());
                        let woke = accompanied && alone && !players.all_left() && awake.just_back();
                        if woke && went_on(&leaves, &mut door, &players) {
                            let _ = outbox.send(Err(GIVEN_UP.into()));
                            break;
                        }
                        let mut opened = false;
                        if let (Role::Host(seats), Some(d)) = (&mut role, &mut door) {
                            // Who was just lost may be let in again here.
                            tell_seats(seats, &mut known, &mut away, &told);
                            d.admit(seats, empire, &last);
                            d.list(seats.len(), fallen_people(&d.record.start, &last));
                            opened = !d.told_open && d.doorman.is_open();
                            d.told_open |= opened;
                            // Nobody is told of a way in for the fallen.
                            opened &= d.awaits(empire, &last);
                        }
                        if let Role::Host(seats) = &mut role {
                            tell_seats(seats, &mut known, &mut away, &told);
                        }
                        if woke {
                            let _ = told.send(News::Woke);
                        }
                        if opened {
                            let _ = told.send(News::Open);
                        }
                        for l in lines {
                            let _ = ears.send(l);
                        }
                    }
                    // Battle orders come only while a turn's battles are
                    // fought.
                    Ok(Work::Battle(_) | Work::Step(_)) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            // The door shuts before the players lose this host: one who looks
            // for it then must not find it still there.
            drop(door);
            drop(role);
        });
        NetTurns {
            jobs,
            done,
            heard,
            fought,
            news,
            leaving,
            busy: false,
        }
    }

    /// Orders in the battles of the turn that is out.
    pub fn battle(&self, orders: Vec<Command>) {
        let _ = self.jobs.send(Work::Battle(orders));
    }

    /// The player's next step through those battles.
    pub fn battle_step(&self, step: BattleStep) {
        let _ = self.jobs.send(Work::Step(step));
    }

    /// What has happened in them since the last call. Of outcomes that
    /// follow each other at once only the last is given.
    pub fn battle_events(&self) -> Vec<BattleEvent> {
        let mut out: Vec<BattleEvent> = Vec::new();
        for e in self.fought.try_iter() {
            if let (Some(BattleEvent::Shown(last)), BattleEvent::Shown(_)) = (out.last_mut(), &e) {
                if let BattleEvent::Shown(new) = e {
                    *last = new;
                }
                continue;
            }
            out.push(e);
        }
        out
    }

    /// Say `text` to `to`.
    pub fn say(&self, to: Recipients, text: String) {
        let _ = self.jobs.send(Work::Say(to, text));
    }

    /// The chat lines heard since the last call.
    pub fn heard(&self) -> Vec<Heard> {
        self.heard.try_iter().collect()
    }

    /// What was learned of the other players since the last call: who has
    /// ended their turn, left or come back.
    pub fn news(&self) -> Vec<News> {
        self.news.try_iter().collect()
    }

    /// Hand a turn to the thread. Ignored while one is out.
    pub fn end_turn(&mut self, state: GameState, mine: CommandBuffer) {
        self.hand_over(state, mine, Watched::Yes);
    }

    /// [`NetTurns::end_turn`] with nobody before the turn's battles: they
    /// are ceded.
    pub fn end_turn_unwatched(&mut self, state: GameState, mine: CommandBuffer) {
        self.hand_over(state, mine, Watched::No);
    }

    fn hand_over(&mut self, state: GameState, mine: CommandBuffer, watched: Watched) {
        let job = Work::Turn(Box::new((state, mine)), watched);
        if !self.busy && self.jobs.send(job).is_ok() {
            self.busy = true;
        }
    }

    /// The turn's result, once everyone has played it; between turns, why
    /// the network game stopped, if it did.
    pub fn poll(&mut self) -> Option<Turned> {
        match self.done.try_recv() {
            Ok(r) => {
                self.busy = false;
                Some(r)
            }
            Err(TryRecvError::Disconnected) if !self.busy => None,
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.busy = false;
                Some(Err(net_words::STOPPED.into()))
            }
        }
    }

    /// Wait for the turn's result (for runs without a window).
    pub fn wait(&mut self) -> Option<Turned> {
        if !self.busy {
            return None;
        }
        self.busy = false;
        Some(
            self.done
                .recv()
                .unwrap_or_else(|_| Err(net_words::STOPPED.into())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::EmpireId;
    use moo3_sim::{Command, Controller, GalaxyConfig, Issuer};

    fn versions() -> Versions {
        Versions {
            protocol: moo3_net::PROTOCOL,
            build: moo3_net::build_id("client test"),
            data: moo3_net::data_id([("rules", &b"made up"[..])]),
        }
    }

    /// A port for a game, on this machine.
    ///
    /// Not one the system hands out for port 0: many tests shut a host's door
    /// and look who answers there, and such a port goes to the next test or
    /// program that asks, which then counts as the others' game.
    fn own_port() -> std::net::TcpListener {
        own_port_at(Ipv4Addr::LOCALHOST)
    }

    /// [`own_port`] at another of this machine's addresses for itself.
    fn own_port_at(ip: Ipv4Addr) -> std::net::TcpListener {
        use std::sync::atomic::AtomicU32;
        // Below what Windows, Linux and macOS hand out, and beside the game's own.
        const FROM: u32 = 26_000;
        const PORTS: u32 = 6_000;
        static NEXT: AtomicU32 = AtomicU32::new(0);
        // Two runs side by side begin at different ones.
        let first = std::process::id().wrapping_mul(97);
        for _ in 0..PORTS {
            let k = first.wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed));
            let port = (FROM + k % PORTS) as u16;
            // Windows lets a program that listens everywhere share its port.
            let everywhere = std::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
            if everywhere.map(drop).is_ok() {
                if let Ok(l) = std::net::TcpListener::bind((ip, port)) {
                    return l;
                }
            }
        }
        panic!("no free port");
    }

    fn build(start: &StartGame) -> GameState {
        let mut c = GalaxyConfig::default();
        c.star_count = start.settings.stars.unwrap_or(c.star_count);
        c.edition = start.settings.edition;
        GameState::with_empires(start.seed, &c, &start.empires)
    }

    fn wait_for(task: &LobbyTask, what: impl Fn(&LobbyEvent) -> bool) -> LobbyEvent {
        let start = std::time::Instant::now();
        loop {
            for e in task.poll() {
                if what(&e) {
                    return e;
                }
                if let LobbyEvent::Failed(f) = &e {
                    panic!("lobby failed: {f}");
                }
            }
            // Long enough for a machine busy with much else.
            assert!(start.elapsed().as_secs() < 120, "timed out");
            thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn line(e: &LobbyEvent) -> Option<&str> {
        match e {
            LobbyEvent::Line(l) => Some(l),
            _ => None,
        }
    }

    fn settings_of(stars: u32) -> Settings {
        Settings::new("", Some(stars), 2)
    }

    #[test]
    fn players_meet_in_the_lobby_chat_and_start() {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let settings = Settings {
            galaxy: String::new(),
            lanes: None,
            stars: Some(20),
            difficulty: 2,
            events: moo3_net::Settings::EVENTS,
            victories: moo3_net::Settings::VICTORIES,
            combat_timer: moo3_net::Settings::COMBAT_TIMER,
            specials: moo3_net::Settings::SPECIALS,
            turn_timer: moo3_net::Settings::TURN_TIMER,
            combats: moo3_net::Settings::COMBATS,
            scheduler: None,
            edition: moo3_sim::Edition::V1_3,
        };
        let seed = crate::seeds::Seeds::default().next_game();
        let host = host_lobby(
            listener,
            versions(),
            settings,
            seed,
            named("Ann"),
            None,
            None,
        );
        host.order(LobbyOrder::Launch);
        wait_for(&host, |e| line(e) == Some("Nobody has joined yet."));
        let guest = join_lobby(addr, versions(), "Bo".into());
        // Whoever joins is told the version, which is the host's. The two lines
        // may come at once, so they are waited for together.
        let joined = std::cell::Cell::new(false);
        wait_for(&guest, |e| {
            joined.set(joined.get() || line(e).is_some_and(|l| l.starts_with("Joined")));
            line(e) == Some("This game is played by version 1.3.")
        });
        assert!(joined.get());
        wait_for(&host, |e| line(e) == Some("Bo joined."));
        guest.order(LobbyOrder::Say("hello".into()));
        wait_for(&host, |e| line(e) == Some("Bo: hello"));
        host.order(LobbyOrder::Say("welcome".into()));
        wait_for(&guest, |e| line(e) == Some("Ann: welcome"));
        // LAUNCH sends everyone to choose a race; the host then sets the
        // game up, and it starts once all have chosen.
        host.order(LobbyOrder::Launch);
        wait_for(&host, |e| matches!(e, LobbyEvent::ChooseRace));
        wait_for(&guest, |e| matches!(e, LobbyEvent::ChooseRace));
        host.order(LobbyOrder::Race {
            choice: 9,
            name: "Ann's Empire".into(),
            banner: moo3_sim::empire::Banner {
                flag: Some(30),
                colour: None,
            },
            picks: None,
        });
        let mut later = settings_of(20);
        later.difficulty = 3;
        later.edition = moo3_sim::Edition::V1_3;
        host.order(LobbyOrder::Start {
            settings: later.clone(),
            computers: 2,
            races: vec![4, 5],
            senate: vec![(5, StartPreference::Outer), (2, StartPreference::Outer)],
        });
        wait_for(&host, |e| {
            line(e) == Some("Waiting for the other players to choose their races.")
        });
        // The guest customised its race.
        guest.order(LobbyOrder::Race {
            choice: 2,
            name: String::new(),
            banner: Default::default(),
            picks: Some(vec![1, 2, 3]),
        });
        let LobbyEvent::Started(me) = wait_for(&host, |e| matches!(e, LobbyEvent::Started(_)))
        else {
            unreachable!()
        };
        let LobbyEvent::Started(them) = wait_for(&guest, |e| matches!(e, LobbyEvent::Started(_)))
        else {
            unreachable!()
        };
        assert_eq!(me.start, them.start);
        // The guest builds the host's galaxy.
        assert_eq!(them.start.seed, seed);
        assert_eq!((me.empire, them.empire), (1, 2));
        assert_eq!((&me.start.settings, &them.start.settings), (&later, &later));
        assert_eq!(them.start.game, "Ann's game");
        let empires: Vec<_> = me
            .start
            .empires
            .iter()
            .map(|e| (e.name.as_str(), e.race))
            .collect();
        // The computers' races are drawn by the seed, the players' counted.
        let drawn = moo3_sim::start::computer_races(seed, &[9, 2], 2, &[4, 5]);
        let [a, b] = drawn[..] else { unreachable!() };
        assert!([[4, 5], [5, 4]].contains(&[a, b]));
        assert_eq!(empires, [("Ann's Empire", 9), ("Bo", 2), ("", a), ("", b)]);
        let picks: Vec<_> = me.start.empires.iter().map(|e| e.picks.clone()).collect();
        assert_eq!(picks, [None, Some(vec![1, 2, 3]), None, None]);
        // The game plays on the connections the lobby made.
        let mut states = [build(&me.start), build(&them.start)];
        assert!(states.iter().all(|s| s.edition == later.edition));
        let mut turns = [
            NetTurns::spawn(me.role, me.empire, &states[0], me.door),
            NetTurns::spawn(them.role, them.empire, &states[1], them.door),
        ];
        // Chat between turns, both ways.
        turns[1].say(Recipients::All, "hi".into());
        turns[0].say(Recipients::One(them.empire), "hello".into());
        let hear = |t: &NetTurns| {
            let start = std::time::Instant::now();
            loop {
                let h = t.heard();
                if !h.is_empty() {
                    return h;
                }
                assert!(start.elapsed().as_secs() < 20, "timed out");
                thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let to_host = hear(&turns[0]);
        assert_eq!(
            (to_host[0].from, to_host[0].text.as_str()),
            (them.empire, "hi")
        );
        let to_guest = hear(&turns[1]);
        assert_eq!(
            (to_guest[0].from, to_guest[0].text.as_str()),
            (me.empire, "hello")
        );
        for (i, (t, state)) in turns.iter_mut().zip(&states).enumerate() {
            let empire = [me.empire, them.empire][i];
            t.end_turn(
                state.clone(),
                CommandBuffer::new(Issuer::Empire(EmpireId(empire.into())), state.turn),
            );
        }
        for (t, state) in turns.iter_mut().zip(&mut states) {
            *state = t.wait().unwrap().unwrap().0;
        }
        assert_eq!(states[0].state_hash(), states[1].state_hash());
    }

    /// A free UDP port here, for a listing.
    fn free_udp() -> SocketAddr {
        let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        s.local_addr().unwrap()
    }

    /// The game listed at `at`, once it says `players` play it.
    fn wait_listed(at: SocketAddr, players: u8) -> moo3_net::Found {
        let until = std::time::Instant::now() + Duration::from_secs(120);
        while std::time::Instant::now() < until {
            let found = moo3_net::discovery::discover_at(&[at], Duration::from_millis(200));
            let mut found = found.unwrap_or_default().into_iter();
            if let Some(f) = found.find(|f| f.info.players == players) {
                return f;
            }
        }
        panic!("no game of {players} players listed at {at}");
    }

    /// A saved game is listed once it is read, and never with a wrong number
    /// of players; a new game has the seats the original takes people for.
    #[test]
    fn a_hosted_game_is_listed_with_its_seats_from_the_first() {
        let person = |k: u8| moo3_sim::EmpireSetup {
            name: format!("P{k}"),
            controller: Controller::Human,
            start: Default::default(),
            race: k,
            banner: Default::default(),
            picks: None,
        };
        let first_answer = |at: SocketAddr| {
            let until = std::time::Instant::now() + Duration::from_secs(60);
            while std::time::Instant::now() < until {
                let found = moo3_net::discovery::discover_at(&[at], Duration::from_millis(200));
                if let Some(f) = found.unwrap_or_default().into_iter().next() {
                    return f.info;
                }
            }
            panic!("no game listed at {at}");
        };
        for people in 0..=3u8 {
            let (read, reading) = channel::<()>();
            let resume = (people > 0).then(|| -> Resume {
                let start = StartGame {
                    game: String::new(),
                    settings: settings_of(20),
                    seed: 9,
                    empires: (0..people).map(person).collect(),
                    people: (0..people).map(|k| (k, k + 1, String::new())).collect(),
                };
                Box::new(move || {
                    let _ = reading.recv();
                    Ok(SaveGame::new([0; 32], [0; 32], start))
                })
            });
            let listener = own_port();
            let addr = listener.local_addr().unwrap();
            let at = free_udp();
            let host = host_lobby(
                listener,
                versions(),
                settings_of(20),
                5,
                named("Ann"),
                Some(at),
                resume,
            );
            if people > 0 {
                wait_for(&host, |e| line(e) == Some("Reading the saved game ..."));
                let found = moo3_net::discovery::discover_at(&[at], Duration::from_millis(500));
                assert_eq!(found.unwrap_or_default(), [], "{people}: not read yet");
                read.send(()).unwrap();
            }
            let seats = match people {
                0 => moo3_net::lobby::MAX_PEOPLE as u8,
                n => n,
            };
            let info = first_answer(at);
            assert_eq!((info.players, info.seats, info.started), (1, seats, false));
            assert_eq!((info.name.as_str(), info.port), ("Ann's game", addr.port()));
            let _guests: Vec<_> = (1..people)
                .map(|k| {
                    let guest = join_lobby(addr.to_string(), versions(), format!("G{k}"));
                    assert_eq!(wait_listed(at, k + 1).info.seats, seats);
                    guest
                })
                .collect();
        }
    }

    /// `people` in the lobby of a new game of Ann's: the host, the guests and
    /// the way in.
    fn full_lobby(
        people: u8,
        listed_at: Option<SocketAddr>,
    ) -> (LobbyTask, Vec<LobbyTask>, JoinAt) {
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        let host = host_lobby(
            listener,
            versions(),
            settings_of(20),
            5,
            named("Ann"),
            listed_at,
            None,
        );
        let guests = (1..people).map(|k| {
            let name = format!("G{k}");
            let guest = join_lobby(at.clone(), versions(), name.clone());
            let joined = format!("{name} joined.");
            wait_for(&host, |e| line(e) == Some(&joined));
            guest
        });
        let guests = guests.collect();
        (host, guests, JoinAt::Address(at))
    }

    /// A new game takes 16 people with the host, as the original's LAUNCH
    /// does (`0x4a88d0`). Whoever comes after them is told so and disturbs
    /// nobody, and a seat is free again once somebody leaves.
    #[test]
    fn a_new_game_is_full_with_sixteen_people() {
        let listed_at = free_udp();
        let (host, mut guests, at) = full_lobby(16, Some(listed_at));
        assert_eq!(turned_away(&at, "Zed"), "The game is full.");
        wait_for(&host, |e| {
            line(e) == Some("Zed could not join: the game is full.")
        });
        // Everybody is still there and hears the others.
        for (k, guest) in guests.iter().enumerate() {
            guest.order(LobbyOrder::Say(format!("still {k}")));
            let said = format!("G{}: still {k}", k + 1);
            wait_for(&host, |e| line(e) == Some(&said));
            wait_for(&guests[0], |e| line(e) == Some(&said));
        }
        assert_eq!(wait_listed(listed_at, 16).info.seats, 16);
        drop(guests.remove(4));
        wait_for(&host, |e| line(e) == Some("G5 left."));
        let JoinAt::Address(to) = &at else {
            unreachable!()
        };
        let _late = join_lobby(to.clone(), versions(), "Late".into());
        wait_for(&host, |e| line(e) == Some("Late joined."));
        assert_eq!(turned_away(&at, "Zed"), "The game is full.");
    }

    /// Starts a new game of `people` and the `computers` asked for, and plays
    /// a turn of it on every machine: the computer empires it has.
    fn full_game(people: u8, computers: u8) -> usize {
        let (host, guests, _) = full_lobby(people, None);
        host.order(LobbyOrder::Launch);
        let race = |choice| LobbyOrder::Race {
            choice,
            name: String::new(),
            banner: Default::default(),
            picks: None,
        };
        for (k, guest) in guests.iter().enumerate() {
            wait_for(guest, |e| matches!(e, LobbyEvent::ChooseRace));
            guest.order(race(k as u8 % 8 + 1));
        }
        host.order(race(0));
        host.order(LobbyOrder::Start {
            settings: settings_of(60),
            computers,
            races: Vec::new(),
            senate: Vec::new(),
        });
        let players: Vec<Joined> = std::iter::once(&host).chain(&guests).map(started).collect();
        let start = players[0].start.clone();
        assert_eq!(start.people.len(), usize::from(people));
        let mut mine: Vec<u8> = players.iter().map(|p| p.empire).collect();
        mine.sort_unstable();
        assert_eq!(mine, (1..=people).collect::<Vec<_>>(), "an empire for each");
        let state = build(&start);
        let colours: std::collections::BTreeSet<_> =
            state.empires.iter().map(|e| e.colour).collect();
        assert_eq!(colours.len(), state.empires.len(), "a colour for each");
        let mut turns: Vec<(u8, NetTurns)> = players
            .into_iter()
            .map(|j| {
                let awake = Awake::always();
                let t = NetTurns::spawn_awake(j.role, j.empire, &state, j.door, None, awake);
                (j.empire, t)
            })
            .collect();
        for (me, t) in &mut turns {
            t.end_turn(state.clone(), orders_of(*me, &state, false));
        }
        for (me, t) in &mut turns {
            let next = t.wait().unwrap().unwrap().0;
            assert_eq!(next.turn, state.turn + 1, "empire {me}");
        }
        let ai = start.empires.iter();
        ai.filter(|e| e.controller == Controller::Ai).count()
    }

    /// Computer empires have seats of their own.
    #[test]
    fn eight_people_play_with_four_computer_empires() {
        assert_eq!(full_game(8, 4), 4);
    }

    /// As many people as a game takes, with the most computer empires: the
    /// 31 empires a game has room for beside the New Orions, so 15 of the 16
    /// (the original gives the last person's slot to a computer too).
    #[test]
    fn sixteen_people_play_with_the_most_computer_empires() {
        assert_eq!(full_game(16, 16), 15);
    }

    /// A player who drops comes back (plan 4.7): the host plays on with
    /// their empire handed to the computer, lets them in again with the
    /// game so far, and gives them their empire back the next turn.
    #[test]
    fn a_player_who_drops_can_rejoin() {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let listed_at = free_udp();
        let host = host_lobby(
            listener,
            versions(),
            settings_of(20),
            5,
            named("Ann"),
            Some(listed_at),
            None,
        );
        let guest = join_lobby(addr.clone(), versions(), "Bo".into());
        wait_for(&host, |e| line(e) == Some("Bo joined."));
        assert!(!wait_listed(listed_at, 2).info.started);
        host.order(LobbyOrder::Launch);
        wait_for(&guest, |e| matches!(e, LobbyEvent::ChooseRace));
        guest.order(LobbyOrder::Race {
            choice: 2,
            name: String::new(),
            banner: Default::default(),
            picks: None,
        });
        host.order(LobbyOrder::Race {
            choice: 1,
            name: String::new(),
            banner: Default::default(),
            picks: None,
        });
        host.order(LobbyOrder::Start {
            settings: settings_of(20),
            computers: 0,
            races: Vec::new(),
            senate: Vec::new(),
        });
        let started = |t: &LobbyTask| match wait_for(t, |e| matches!(e, LobbyEvent::Started(_))) {
            LobbyEvent::Started(j) => *j,
            _ => unreachable!(),
        };
        let me = started(&host);
        let them = started(&guest);
        let (mine, theirs) = (me.empire, them.empire);
        let empire =
            |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
        let mut state = build(&me.start);
        let mut host_turns = NetTurns::spawn(me.role, mine, &state, me.door);
        let mut guest_state = build(&them.start);
        let mut guest_turns = NetTurns::spawn(them.role, theirs, &guest_state, them.door);
        // One turn together.
        host_turns.end_turn(state.clone(), empire(mine, &state));
        guest_turns.end_turn(guest_state.clone(), empire(theirs, &guest_state));
        state = host_turns.wait().unwrap().unwrap().0;
        guest_state = guest_turns.wait().unwrap().unwrap().0;
        assert_eq!(state.state_hash(), guest_state.state_hash());
        let found = wait_listed(listed_at, 2);
        assert!(found.info.started);
        assert_eq!(found.info.seats, 2);
        // The guest's machine goes; the host plays a turn alone.
        drop(guest_turns);
        thread::sleep(std::time::Duration::from_millis(200));
        host_turns.end_turn(state.clone(), empire(mine, &state));
        state = host_turns.wait().unwrap().unwrap().0;
        let control = |s: &GameState| s.empire(EmpireId(theirs.into())).unwrap().controller;
        assert_eq!(control(&state), Controller::Ai);
        // They find the game on the network, come back and get it so far.
        let found = wait_listed(listed_at, 1);
        assert_eq!(found.addr.to_string(), addr);
        let back = join_lobby(found.addr.to_string(), versions(), "Bo".into());
        let again = started(&back);
        assert_eq!((again.empire, again.turns.len()), (theirs, 2));
        // It comes with the state before the last turn: they play that one.
        let mut far = SaveGame::new([0; 32], [0; 32], again.start.clone());
        far.turns = again.turns.clone();
        far.stored = again.stored.clone();
        assert_eq!(far.stored.as_ref().map(|s| s.played), Some(1));
        let mut guest_state = far.replay(build).unwrap();
        assert_eq!(guest_state.state_hash(), state.state_hash());
        // A long game takes longer to play again than the host waits before it
        // calls a player silent; one who is still loading is not (4.14).
        thread::sleep(moo3_net::HOST_QUIET + Duration::from_secs(3));
        let came_and_went: Vec<News> = host_turns
            .news()
            .into_iter()
            .filter(|n| !matches!(n, News::Ended { .. }))
            .collect();
        let empire_left = News::Left { empire: theirs };
        assert_eq!(came_and_went, [empire_left, News::Back { empire: theirs }]);
        let mut guest_turns = NetTurns::spawn(again.role, theirs, &guest_state, again.door);
        host_turns.end_turn(state.clone(), empire(mine, &state));
        guest_turns.end_turn(guest_state.clone(), empire(theirs, &guest_state));
        state = host_turns.wait().unwrap().unwrap().0;
        guest_state = guest_turns.wait().unwrap().unwrap().0;
        assert_eq!(state.state_hash(), guest_state.state_hash());
        assert_eq!(
            control(&state),
            Controller::Human,
            "their empire is theirs again"
        );
    }

    /// What a player of a game at `port` here needs to go on.
    fn successor_at(port: u16) -> Successor {
        Successor {
            roster: moo3_net::Roster {
                people: Vec::new(),
                host: 1,
            },
            port,
            open_at: Ipv4Addr::UNSPECIFIED.into(),
            versions: versions(),
            room: None,
            host_answers: BUSY_HOST,
            listed_at: None,
            before: None,
            gone: Vec::new(),
            away: Vec::new(),
            record: SaveGame::new(
                [0; 32],
                [0; 32],
                StartGame {
                    game: String::new(),
                    settings: settings_of(20),
                    seed: 1,
                    empires: Vec::new(),
                    people: Vec::new(),
                },
            ),
        }
    }

    /// The old host's port can still take a connection as its machine goes,
    /// and then drop it. That is no reason to give up on the new host.
    #[test]
    fn a_dropped_connection_is_tried_again() {
        let listener = own_port();
        let successor = successor_at(listener.local_addr().unwrap().port());
        let host = thread::spawn(move || {
            drop(listener.accept().unwrap());
            let (stream, _) = listener.accept().unwrap();
            let conn = Connection::from_stream(stream).unwrap();
            let (mut conn, _, _) = Host::unlistening(versions()).admit(conn).unwrap();
            let said = conn.recv().unwrap();
            // This one has played a turn more.
            let theirs = hear_last(&mut conn, TAKE_OVER).unwrap();
            assert_eq!(theirs, (4, Vec::new()));
            let more = CommandBuffer::new(Issuer::System, 4);
            conn.send(&last_turn(&(5, vec![more]))).unwrap();
            said
        });
        let (_, missed) = successor
            .join_again("127.0.0.1", 2, &(4, Vec::new()), false)
            .unwrap();
        assert_eq!(missed, Some(vec![CommandBuffer::new(Issuer::System, 4)]));
        let said = host.join().unwrap();
        assert!(matches!(said, Message::PlayerJoined { empire: 2 }));
    }

    /// A game of two at a port here: who hosts it (its connection to the
    /// guest and its listener), and the guest's turns, whose computer was
    /// there all the time.
    fn two(state: &GameState) -> (std::net::TcpListener, Connection, NetTurns) {
        two_awake(state, Awake::always(), BUSY_HOST)
    }

    /// [`two_awake`], whose guest gets the host's answer also if it comes very
    /// late, as on a very busy computer it can.
    fn two_patient(
        state: &GameState,
        awake: Awake,
    ) -> (std::net::TcpListener, Connection, NetTurns) {
        two_awake(state, awake, Duration::from_secs(60))
    }

    /// [`two`], where `awake` tells whether the guest's computer was slow. It
    /// never was silent for so long that the host gave it up, which on a very
    /// busy computer it could be.
    fn two_awake(
        state: &GameState,
        awake: Awake,
        host_answers: Duration,
    ) -> (std::net::TcpListener, Connection, NetTurns) {
        let listener = own_port();
        let guest = Connection::connect(listener.local_addr().unwrap()).unwrap();
        guest.pretend(false);
        let host = Connection::from_stream(listener.accept().unwrap().0).unwrap();
        let start = StartGame {
            game: String::new(),
            settings: settings_of(20),
            seed: 1,
            empires: Vec::new(),
            people: vec![(0, 1, String::new()), (1, 2, String::new())],
        };
        let joined = Joined {
            away: Vec::new(),
            empire: 2,
            start,
            build: [0; 32],
            turns: Vec::new(),
            original: None,
            waiting: None,
            notes: Vec::new(),
            stored: None,
            role: Role::guest(guest),
            door: None,
            room: None,
        };
        let mut next = Successor::new(&joined, versions());
        next.listed_at = None;
        next.host_answers = host_answers;
        let turns = NetTurns::spawn_awake(joined.role, 2, state, None, Some(next), awake);
        (listener, host, turns)
    }

    fn two_people() -> GameState {
        let setups = ["Ann", "Bo"].map(|name| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        GameState::with_empires(1, &GalaxyConfig::default(), &setups)
    }

    const HOST_SAYS_NOTHING: News = News::Silent {
        empire: 1,
        host: true,
    };
    /// Long enough for a player to hear that the host is silent and to count as
    /// maybe given up, and too short for the host to count as gone.
    const LONG_SILENT: Duration = Duration::from_secs(15);

    /// The host closes its game: the last player hears that they are alone,
    /// at once and not at their next turn, and plays on as the host.
    #[test]
    fn a_player_left_alone_is_told() {
        left_alone(two_people());
    }

    /// So does one who has just come back, whose empire the computer plays
    /// until the next turn: it is theirs from then on.
    #[test]
    fn a_player_just_back_and_left_alone_plays_on() {
        let mut state = two_people();
        state
            .empires
            .iter_mut()
            .find(|e| e.id.0 == 2)
            .unwrap()
            .controller = Controller::Ai;
        left_alone(state);
    }

    fn left_alone(state: GameState) {
        let (listener, host, mut turns) = two(&state);
        drop((listener, host));
        let mut news = Vec::new();
        let begun = std::time::Instant::now();
        while news.len() < 2 {
            assert!(begun.elapsed().as_secs() < 60, "not told: {news:?}");
            news.extend(turns.news());
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(news, [News::Left { empire: 1 }, News::Alone { open: true }]);
        assert!(turns.poll().is_none());
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        turns.end_turn(state.clone(), mine);
        let after = turns.wait().unwrap().unwrap().0;
        let control = |e: u32| after.empire(EmpireId(e)).unwrap().controller;
        assert_eq!([1, 2].map(control), [Controller::Ai, Controller::Human]);
    }

    /// The host gives up a player it has heard nothing from, and nothing of
    /// it got through to them: they are told, between turns or in one, and do
    /// not host a second game.
    #[test]
    fn a_player_the_host_gave_up_is_told() {
        let state = two_people();
        let mut games = [0; 2].map(|_| two_patient(&state, Awake::always()));
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        games[1].2.end_turn(state.clone(), mine);
        thread::sleep(LONG_SILENT);
        for (listener, host, mut turns) in games {
            listener.set_nonblocking(true).unwrap();
            let door = door_at(Entrance::Port(listener));
            assert_eq!(hear_news(&turns, 1), [HOST_SAYS_NOTHING]);
            drop(host);
            // This computer was there all the time.
            assert_eq!(stopped(&mut turns).as_deref(), Some(CUT_OFF));
            drop(door);
        }
    }

    /// The way to the host is lost, and the player's computer was slow for a
    /// moment beside that: it looks for the others as one that slept does, but
    /// is not told that it did not answer.
    #[test]
    fn a_slow_player_who_was_cut_off_is_told_so() {
        let state = two_people();
        for in_a_turn in [false, true] {
            let (listener, host, mut turns) = two_patient(&state, Awake::after_a_stop());
            if in_a_turn {
                let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
                turns.end_turn(state.clone(), mine);
            }
            listener.set_nonblocking(true).unwrap();
            let _door = door_at(Entrance::Port(listener));
            drop(host);
            assert_eq!(stopped(&mut turns).as_deref(), Some(CUT_OFF));
        }
    }

    /// The same with a host so busy that its answer takes longer than a woken
    /// player waits at a port: it is there, so nobody hosts a second game.
    #[test]
    fn a_player_waits_for_the_answer_of_a_busy_host() {
        let state = two_people();
        let (listener, host, mut turns) = two_patient(&state, Awake::always());
        thread::sleep(LONG_SILENT);
        assert_eq!(hear_news(&turns, 1), [HOST_SAYS_NOTHING]);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                thread::spawn(move || {
                    thread::sleep(KNOCK + Duration::from_secs(2));
                    let conn = Connection::from_stream(stream).unwrap();
                    let _ = Host::unlistening(versions()).admit(conn);
                });
            }
        });
        drop(host);
        assert_eq!(stopped(&mut turns).as_deref(), Some(CUT_OFF));
    }

    /// The news of `turns` until there are `n`.
    fn hear_news(turns: &NetTurns, n: usize) -> Vec<News> {
        let begun = Instant::now();
        let mut news = Vec::new();
        while news.len() < n {
            assert!(begun.elapsed().as_secs() < 60, "not told: {news:?}");
            news.extend(turns.news());
            thread::sleep(Duration::from_millis(5));
        }
        news
    }

    /// The host's game stands still, and only its computer's system still
    /// takes connections: the player was there all the time, so nobody says
    /// that they were not, and they play on as if the host had left. They
    /// hear before that the host is silent.
    #[test]
    fn a_player_whose_host_stands_still_plays_on() {
        let state = two_people();
        let mut games = [two(&state), two(&state)];
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        games[1].2.end_turn(state.clone(), mine.clone());
        thread::sleep(LONG_SILENT);
        for (i, (listener, host, mut turns)) in games.into_iter().enumerate() {
            assert_eq!(hear_news(&turns, 1), [HOST_SAYS_NOTHING]);
            drop(host);
            // Whether the port can be had while the host has it depends on
            // the system.
            let told = hear_news(&turns, 2);
            assert_eq!(told[0], News::Left { empire: 1 });
            let News::Alone { open } = told[1] else {
                panic!("{told:?}");
            };
            if i == 0 {
                assert!(turns.poll().is_none());
                turns.end_turn(state.clone(), mine.clone());
            }
            let after = turns.wait().unwrap().unwrap().0;
            assert_eq!(after.turn, state.turn + 1);
            // Once the host lets go of it, others can come in.
            drop(listener);
            if !open {
                assert_eq!(hear_news(&turns, 1), [News::Open]);
            }
        }
    }

    /// A host that was silent for a while and is heard again: the player is
    /// told both, once, between turns and in one.
    #[test]
    fn a_player_hears_that_the_host_answers_again() {
        let state = two_people();
        let mut games = [two(&state), two(&state)];
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        games[1].2.end_turn(state.clone(), mine);
        thread::sleep(moo3_net::HOST_QUIET / 2);
        for g in &games {
            assert!(g.2.news().is_empty(), "too soon");
        }
        for (_listener, mut host, turns) in games {
            assert_eq!(hear_news(&turns, 1), [HOST_SAYS_NOTHING]);
            for seq in 0..2 {
                host.send(&Message::Heartbeat { seq }).unwrap();
            }
            assert_eq!(hear_news(&turns, 1), [News::Answers { empire: 1 }]);
            thread::sleep(Duration::from_millis(200));
            assert!(turns.news().is_empty());
        }
    }

    /// The same with a third player: the two who are left play on together,
    /// where each was told that the others played on without them.
    #[test]
    // Other systems have only the one address for themselves.
    #[cfg(any(windows, target_os = "linux"))]
    fn two_players_whose_host_stands_still_play_on_together() {
        let state = three_people();
        // The host is at the second address, the players at the first.
        let host = own_port_at(Ipv4Addr::new(127, 0, 0, 2));
        let at = host.local_addr().unwrap();
        let mut players = [2, 3].map(|me: u8| {
            let conn = Connection::connect(at).unwrap();
            let there = host.accept().unwrap().0;
            let start = StartGame {
                game: String::new(),
                settings: settings_of(20),
                seed: 1,
                empires: Vec::new(),
                people: [1, 2, 3]
                    .map(|e: u8| (e - 1, e, "127.0.0.1".to_owned()))
                    .to_vec(),
            };
            let joined = Joined {
                away: Vec::new(),
                empire: me,
                start,
                build: [0; 32],
                turns: Vec::new(),
                original: None,
                waiting: None,
                notes: Vec::new(),
                stored: None,
                role: Role::guest(conn),
                door: None,
                room: None,
            };
            let mut next = Successor::new(&joined, versions());
            next.listed_at = None;
            next.open_at = "127.0.0.1".parse().unwrap();
            // Both computers were there all the time.
            let awake = Awake::always();
            let mut turns = NetTurns::spawn_awake(joined.role, me, &state, None, Some(next), awake);
            let mine = CommandBuffer::new(Issuer::Empire(EmpireId(me.into())), state.turn);
            turns.end_turn(state.clone(), mine);
            (turns, there)
        });
        thread::sleep(LONG_SILENT);
        for (_, there) in &players {
            there.shutdown(std::net::Shutdown::Both).unwrap();
        }
        let after = players.each_mut().map(|(turns, _)| {
            let after = turns.wait().unwrap().expect("the game goes on").0;
            assert!(!turns.news().contains(&News::Alone { open: true }));
            after
        });
        assert_eq!(after[0].state_hash(), after[1].state_hash());
        let control = |e: u32| after[0].empire(EmpireId(e)).unwrap().controller;
        let people = [Controller::Ai, Controller::Human, Controller::Human];
        assert_eq!([1, 2, 3].map(control), people);
    }

    /// A host of a game of two that has just gone on after a long stop, with
    /// its door at a port here, and its player's connection.
    fn woken(state: &GameState) -> (NetTurns, Connection, SocketAddr) {
        let listener = own_port();
        let at = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let (role, guest) = host_of_two();
        let door = Some(Box::new(door_at(Entrance::Port(listener))));
        let awake = Awake::after_a_stop();
        let turns = NetTurns::spawn_awake(role, 1, state, door, None, awake);
        (turns, guest, at)
    }

    /// The host of a game of two, and its player's connection.
    fn host_of_two() -> (Role, Connection) {
        let listener = own_port();
        let guest = Connection::connect(listener.local_addr().unwrap()).unwrap();
        let conn = Connection::from_stream(listener.accept().unwrap().0).unwrap();
        let seat = moo3_net::turn::Seat::new(conn, 2);
        (Role::Host(vec![seat]), guest)
    }

    /// The door of a game of two people.
    fn door_at(entrance: Entrance) -> Door {
        let start = StartGame {
            game: String::new(),
            settings: settings_of(20),
            seed: 1,
            empires: Vec::new(),
            people: vec![(0, 1, String::new()), (1, 2, String::new())],
        };
        Door {
            told_open: entrance.is_open(),
            doorman: Doorman::new(entrance, Host::unlistening(versions()), &start),
            waits: None,
            record: SaveGame::new([0; 32], [0; 32], start),
            before: None,
            listing: None,
        }
    }

    /// A player's computer went off without a word, and they are back before the
    /// host gives the old one up: they get their seat at once. Somebody of
    /// another name does not.
    #[test]
    fn who_is_back_takes_the_seat_that_says_nothing() {
        let state = two_people();
        let (role, _silent) = host_of_two();
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        listener.set_nonblocking(true).unwrap();
        let door = Box::new(door_at(Entrance::Port(listener)));
        let turns = NetTurns::spawn_awake(role, 1, &state, Some(door), None, Awake::always());
        let silent = News::Silent {
            empire: 2,
            host: false,
        };
        assert_eq!(hear_news(&turns, 1), [silent]);
        let begun = Instant::now();
        let other = join_lobby(at.clone(), versions(), "Cy".into());
        let said = wait_for(&other, |e| matches!(e, LobbyEvent::Failed(_)));
        assert!(matches!(said, LobbyEvent::Failed(why) if why.contains("full")));
        assert!(turns.news().is_empty());
        let back = started(&join_lobby(at, versions(), "empire 2".into()));
        assert_eq!(back.empire, 2);
        let both = [News::Left { empire: 2 }, News::Back { empire: 2 }];
        assert_eq!(hear_news(&turns, 2), both);
        assert!(begun.elapsed() < Duration::from_secs(30), "waited for");
    }

    /// Who comes back in the middle of a turn is let in at once, and told why
    /// nothing happens; an older game's player is turned away at once too.
    #[test]
    fn who_waits_at_the_door_is_told_why() {
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        listener.set_nonblocking(true).unwrap();
        // Its game is busy: it seats nobody.
        let door = door_at(Entrance::Port(listener));
        let begun = Instant::now();
        let back = join_lobby(at.clone(), versions(), "Bo".into());
        wait_for(&back, |e| line(e) == Some(BUSY_GAME));
        assert!(begun.elapsed() >= BUSY_AFTER);
        let mut older = versions();
        older.protocol -= 1;
        let refused = join_lobby(at, older, "Bo".into());
        wait_for(&refused, |e| matches!(e, LobbyEvent::Failed(_)));
        drop(door);
    }

    /// A player who was dropped looks for the others where they take over from the
    /// host. Where that host plays on, they hear so at once, and not only when its
    /// battles are over. Somebody whose empire has such a name waits as all do.
    #[test]
    fn who_was_dropped_is_told_at_once_in_the_middle_of_a_turn() {
        let listener = own_port();
        let at = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        // Its game is busy: it seats nobody. Its people are "Empire 1" and "Empire 2".
        let _door = door_at(Entrance::Port(listener));
        let asks = |empire: u8| {
            let mut conn = Connection::connect(at).unwrap();
            let name = format!("{TAKES_OVER}{empire}");
            conn.hello(&versions(), &name).unwrap();
            conn.send(&Message::PlayerJoined { empire }).unwrap();
            conn.send(&last_turn(&(5, Vec::new()))).unwrap();
            hear_last(&mut conn, Duration::from_secs(5)).unwrap_err()
        };
        assert!(gone_on(&asks(3)));
        assert!(!gone_on(&asks(2)));
    }

    /// The host's computer slept, and its player took over meanwhile: the
    /// host is told, between turns or in one, and its game is not offered
    /// beside theirs any more.
    #[test]
    fn a_host_the_players_gave_up_is_told() {
        let state = two_people();
        let mut games = [woken(&state), woken(&state)];
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
        games[1].0.end_turn(state.clone(), mine);
        for (mut turns, guest, at) in games {
            drop(guest);
            let begun = Instant::now();
            // The player's game opens where the host's was, on one PC only
            // once the host lets go of it.
            let theirs = loop {
                if let Ok(l) = std::net::TcpListener::bind(at) {
                    break l;
                }
                assert!(begun.elapsed().as_secs() < 60, "still offered");
                thread::sleep(Duration::from_millis(5));
            };
            let why = loop {
                if let Some(r) = turns.poll() {
                    break r.err();
                }
                assert!(begun.elapsed().as_secs() < 60, "not told");
                thread::sleep(Duration::from_millis(5));
            };
            assert_eq!(why.as_deref(), Some(GIVEN_UP));
            assert!(turns.news().is_empty() && turns.heard().is_empty());
            drop(theirs);
        }
    }

    /// The host's computer slept, and its player has left: nobody plays on
    /// without it, so it keeps its game and takes players again.
    #[test]
    fn a_host_that_slept_and_was_not_replaced_plays_on() {
        let state = two_people();
        let (mut turns, guest, at) = woken(&state);
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
        turns.end_turn(state.clone(), mine);
        drop(guest);
        let after = turns.wait().unwrap().unwrap().0;
        assert_eq!(after.turn, state.turn + 1);
        let control = |e: u32| after.empire(EmpireId(e)).unwrap().controller;
        assert_eq!([1, 2].map(control), [Controller::Human, Controller::Ai]);
        let mut news = Vec::new();
        let begun = Instant::now();
        while news.len() < 3 {
            assert!(begun.elapsed().as_secs() < 60, "not told: {news:?}");
            news.extend(turns.news());
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(news, [News::Left { empire: 2 }, News::Woke, News::Open]);
        assert!(std::net::TcpStream::connect(at).is_ok());
    }

    /// A host that slept looks for its players once. One who comes in after
    /// that and leaves did not give it up: the host is told at once, and its
    /// door stays open.
    #[test]
    fn a_woken_host_looks_for_its_players_once() {
        let state = two_people();
        let (turns, guest, at) = woken(&state);
        let mut news = Vec::new();
        let mut hear = |n: usize| {
            let begun = Instant::now();
            while news.len() < n {
                if let Ok(Err(why)) = turns.done.try_recv() {
                    panic!("the game stopped: {why}, told: {news:?}");
                }
                assert!(begun.elapsed().as_secs() < 60, "not told: {news:?}");
                news.extend(turns.news());
                thread::sleep(Duration::from_millis(5));
            }
            std::mem::take(&mut news)
        };
        drop(guest);
        let left = News::Left { empire: 2 };
        assert_eq!(hear(3), [left, News::Woke, News::Open]);
        let come = || started(&join_lobby(at.to_string(), versions(), "Bo".into()));
        let back = News::Back { empire: 2 };
        let them = come();
        assert_eq!(hear(1), [back]);
        drop(them);
        assert_eq!(hear(1), [left]);
        let _them = come();
        assert_eq!(hear(1), [back]);
    }

    /// The host's computer stood still for a while, and a player who was still
    /// there after it leaves on purpose. They say so: the host does not look
    /// for them, is told at once, and not that its computer was why. They can
    /// come back in at once, too.
    #[test]
    fn a_player_who_leaves_after_a_stop_says_so() {
        let state = two_people();
        for in_a_turn in [false, true] {
            let (mut turns, guest, at) = woken(&state);
            let theirs = NetTurns::spawn(Role::guest(guest), 2, &state, None);
            if in_a_turn {
                let mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
                turns.end_turn(state.clone(), mine);
                thread::sleep(Duration::from_millis(200));
            }
            drop(theirs);
            let left = Instant::now();
            let mut news = Vec::new();
            while news.is_empty() {
                assert!(left.elapsed().as_secs() < 90, "not told, {in_a_turn}");
                news.extend(turns.news());
                thread::sleep(Duration::from_millis(5));
            }
            assert!(std::net::TcpStream::connect(at).is_ok(), "shut");
            if in_a_turn {
                let after = turns.wait().unwrap().unwrap().0;
                let them = after.empire(EmpireId(2)).unwrap();
                assert_eq!(them.controller, Controller::Ai);
            }
            thread::sleep(Duration::from_millis(500));
            news.extend(turns.news());
            // After a look it would say that it was away, and is open again.
            assert_eq!(news, [News::Left { empire: 2 }], "{in_a_turn}");
        }
    }

    /// A host that ends its turn before it has read the goodbye of a player
    /// who is gone reads it still: writing to them first could lose it.
    #[test]
    fn a_goodbye_is_read_before_the_turn_goes_out() {
        let mut state = two_people();
        let (role, guest) = host_of_two();
        let Role::Host(mut seats) = role else {
            unreachable!()
        };
        guest.farewell(2).say();
        drop(guest);
        thread::sleep(Duration::from_millis(100));
        let goodbye = seats[0].goodbye();
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
        moo3_net::host_turn(&mut state, Some(1), Some(mine), &mut seats).unwrap();
        assert!(goodbye.load(Ordering::Relaxed) && seats.is_empty());
    }

    /// A player who leaves in the middle of a turn says so, and does not take
    /// the game over as the host lets go of them.
    #[test]
    fn a_player_who_has_left_does_not_take_over() {
        let state = three_people();
        let (listener, host, mut theirs) =
            guest_of((&state, &[1, 2, 3]), 2, None, Awake::always(), |_| {});
        let at = listener.local_addr().unwrap();
        drop(listener);
        let mut seats = vec![moo3_net::turn::Seat::new(host, 2)];
        let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        theirs.end_turn(state.clone(), mine);
        let goodbye = seats[0].goodbye();
        drop(theirs);
        let begun = Instant::now();
        while !seats.is_empty() {
            assert!(begun.elapsed().as_secs() < 60, "still there");
            let wait = Duration::from_millis(5);
            host_listen_news(&mut seats, &state, Some(1), wait, &mut Vec::new()).unwrap();
        }
        assert!(goodbye.load(Ordering::Relaxed), "no goodbye");
        // It would open the game where the host's was, and wait for the third.
        let begun = Instant::now();
        while begun.elapsed().as_secs() < 4 {
            let open = std::net::TcpStream::connect_timeout(&at, Duration::from_millis(100));
            assert!(!open.is_ok_and(|c| !moo3_net::conn::met_itself(&c)));
        }
    }

    /// A guest of a game between `people` (empires, the host's first) that has
    /// just gone on after a long stop: its connection's other end, and its
    /// turns. `set` can change how it goes on without the host.
    fn woken_guest(
        (state, people): (&GameState, &[u8]),
        me: u8,
        room: Option<Room>,
        set: impl FnOnce(&mut Successor),
    ) -> (std::net::TcpListener, Connection, NetTurns) {
        guest_of((state, people), me, room, Awake::after_a_stop(), set)
    }

    /// [`woken_guest`], on a machine that stood still as `awake` says.
    fn guest_of(
        (state, people): (&GameState, &[u8]),
        me: u8,
        room: Option<Room>,
        awake: Awake,
        set: impl FnOnce(&mut Successor),
    ) -> (std::net::TcpListener, Connection, NetTurns) {
        let listener = own_port();
        let guest = Connection::connect(listener.local_addr().unwrap()).unwrap();
        guest.pretend(true);
        let host = Connection::from_stream(listener.accept().unwrap().0).unwrap();
        let person = |(i, e): (usize, &u8)| (i as u8, *e, "127.0.0.1".to_owned());
        let joined = Joined {
            away: Vec::new(),
            empire: me,
            start: StartGame {
                game: String::new(),
                settings: settings_of(20),
                seed: 1,
                empires: Vec::new(),
                people: people.iter().enumerate().map(person).collect(),
            },
            build: [0; 32],
            turns: Vec::new(),
            original: None,
            waiting: None,
            notes: Vec::new(),
            stored: None,
            role: Role::guest(guest),
            door: None,
            room,
        };
        let mut next = Successor::new(&joined, versions());
        next.listed_at = None;
        set(&mut next);
        let turns = NetTurns::spawn_awake(joined.role, me, state, None, Some(next), awake);
        (listener, host, turns)
    }

    /// Why the network game of `turns` stopped; nobody took it over.
    fn stopped(turns: &mut NetTurns) -> Option<String> {
        let begun = Instant::now();
        let why = loop {
            if let Some(r) = turns.poll() {
                break r.err();
            }
            let news = turns.news();
            let since = begun.elapsed();
            assert!(news.is_empty(), "it goes on after {since:.1?}: {news:?}");
            assert!(begun.elapsed().as_secs() < 90, "not told");
            thread::sleep(Duration::from_millis(5));
        };
        assert!(turns.news().is_empty() && turns.heard().is_empty());
        why
    }

    /// The player's computer slept, and its network comes back only after
    /// it has found the host lost: it does not host a second game.
    #[test]
    fn a_woken_player_finds_its_host_late() {
        let state = two_people();
        for in_a_turn in [false, true] {
            let (listener, host, mut turns) = woken_guest((&state, &[1, 2]), 2, None, |_| {});
            if in_a_turn {
                let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
                turns.end_turn(state.clone(), mine);
            }
            let at = listener.local_addr().unwrap();
            drop((listener, host));
            thread::sleep(Duration::from_secs(5));
            let _back = std::net::TcpListener::bind(at);
            assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
        }
    }

    /// A woken guest of a game in a relay's room, whose way to the relay leads
    /// nowhere for the time `after`, and then leaves the first `unheard` who
    /// come by it without a word: its turns, and the room for its host.
    fn woken_in_a_room(
        state: &GameState,
        after: Duration,
        unheard: usize,
    ) -> (NetTurns, RelayRoom) {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let relay = relay.local_addr().unwrap();
        let theirs = open_room(relay);
        let at = own_port().local_addr().unwrap();
        let room = Room {
            relay: at.to_string(),
            code: theirs.code().to_owned(),
        };
        let (_, host, turns) = woken_guest((state, &[1, 2]), 2, Some(room), |_| {});
        drop(host);
        thread::spawn(move || {
            thread::sleep(after);
            let way = std::net::TcpListener::bind(at).unwrap();
            let mut ways = way.incoming().flatten();
            let _unheard: Vec<TcpStream> = ways.by_ref().take(unheard).collect();
            for near in ways {
                pass_on(near, relay);
            }
        });
        (turns, theirs)
    }

    /// Joins the connection `near` to a new one to `relay`.
    fn pass_on(near: TcpStream, relay: SocketAddr) {
        let far = TcpStream::connect(relay).unwrap();
        let ends = [(&near, &far), (&far, &near)];
        for (from, to) in ends.map(|(a, b)| (a.try_clone(), b.try_clone())) {
            let (mut from, mut to) = (from.unwrap(), to.unwrap());
            thread::spawn(move || {
                let _ = std::io::copy(&mut from, &mut to);
                let _ = to.shutdown(std::net::Shutdown::Both);
            });
        }
    }

    /// A way to `relay` for each of whose connections in turn `late` says how
    /// long it takes to get through.
    fn slow_way(
        relay: SocketAddr,
        mut late: impl FnMut(usize) -> Duration + Send + 'static,
    ) -> SocketAddr {
        let way = own_port();
        let at = way.local_addr().unwrap();
        thread::spawn(move || {
            for (i, near) in way.incoming().flatten().enumerate() {
                let late = late(i);
                thread::spawn(move || {
                    thread::sleep(late);
                    pass_on(near, relay);
                });
            }
        });
        at
    }

    /// Knocks until the relay lets it in: on a very busy computer it may not
    /// within its own time. Before that time is over, no question can have
    /// failed, and none may count as failed.
    fn let_in(mut knock: impl FnMut() -> Knock) -> Knock {
        let begun = Instant::now();
        loop {
            let asked = Instant::now();
            match knock() {
                Knock::NoNetwork => {
                    let after = asked.elapsed();
                    assert!(after >= RELAY_PATIENCE, "given up after {after:.1?}");
                    assert!(begun.elapsed().as_secs() < 300, "never let in");
                    eprintln!("not let in after {after:.1?}");
                }
                other => return other,
            }
        }
    }

    /// How long a relay has to answer.
    const RELAY_PATIENCE: Duration = relay::GREETING_TIMEOUT;

    /// The relay takes connections before it answers any, as on a very busy
    /// computer.
    #[test]
    fn a_woken_player_waits_for_a_silent_relay() {
        let (mut turns, room) = woken_in_a_room(&two_people(), Duration::ZERO, 2);
        answer_late(room, KNOCK * 2);
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
    }

    /// A new room on `relay`, whose answer a busy computer can hold up.
    fn open_room(relay: SocketAddr) -> RelayRoom {
        let begun = Instant::now();
        loop {
            match RelayRoom::open(relay) {
                Ok(room) => return room,
                Err(e) if begun.elapsed().as_secs() >= 60 => panic!("no room: {e}"),
                Err(e) => eprintln!("{:.1?}: no room yet: {e}", begun.elapsed()),
            }
        }
    }

    /// The next one who comes to `room`, passing over those who have left
    /// again, as the game does; `None` once the room is closed.
    fn next_caller(room: &mut RelayRoom) -> Option<Connection> {
        loop {
            match room.ticket().ok()? {
                Some(t) => match t.take() {
                    Ok(conn) => return Some(conn),
                    Err(e) => eprintln!("somebody has left again: {e}"),
                },
                None => thread::sleep(LOOK_OUT),
            }
        }
    }

    /// Answers each one who comes to `room` only after the time `late`.
    fn answer_late(mut room: RelayRoom, late: Duration) {
        thread::spawn(move || {
            while let Some(conn) = next_caller(&mut room) {
                thread::spawn(move || {
                    thread::sleep(late);
                    let _ = Host::unlistening(versions()).admit(conn);
                });
            }
        });
    }

    /// The same through a relay that cannot be reached at first.
    #[test]
    fn a_woken_player_finds_its_room_late() {
        let (mut turns, room) = woken_in_a_room(&two_people(), Duration::from_secs(5), 0);
        let _door = door_at(Entrance::Room(room));
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
    }

    /// The host in the room takes its time to answer, and the relay is back
    /// only when a woken player has nearly looked long enough: the time counts
    /// from when the relay is there.
    #[test]
    fn a_woken_player_waits_for_a_slow_room() {
        let late = LOOK_FOR_THEM - Duration::from_secs(2);
        let (mut turns, room) = woken_in_a_room(&two_people(), late, 0);
        answer_late(room, KNOCK * 2);
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
    }

    /// The host in the room is on a computer so busy that its answer takes
    /// longer than a woken player looks for a game: the room is still open, so
    /// the host is waited for.
    #[test]
    fn a_woken_player_waits_while_the_room_is_open() {
        let (mut turns, room) = woken_in_a_room(&two_people(), Duration::ZERO, 0);
        answer_late(room, LOOK_FOR_THEM + Duration::from_secs(5));
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
    }

    /// One answer that gets lost does not make a woken player think that
    /// nobody is in the room.
    #[test]
    fn a_woken_player_asks_in_a_room_again() {
        let (mut turns, mut room) = woken_in_a_room(&two_people(), Duration::ZERO, 0);
        thread::spawn(move || {
            let _unheard = next_caller(&mut room);
            while let Some(conn) = next_caller(&mut room) {
                let _ = Host::unlistening(versions()).admit(conn);
            }
        });
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
    }

    /// Questions that are cut off, as when a busy host does not get through to
    /// the relay in time, do not mean that nobody is in the room.
    #[test]
    fn a_woken_player_asks_again_when_cut_off() {
        let (mut turns, mut room) = woken_in_a_room(&two_people(), Duration::ZERO, 0);
        thread::spawn(move || {
            let begun = Instant::now();
            while let Some(conn) = next_caller(&mut room) {
                if begun.elapsed() > LOOK_FOR_THEM + Duration::from_secs(2) {
                    let _ = Host::unlistening(versions()).admit(conn);
                }
            }
        });
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
    }

    fn three_people() -> GameState {
        let mut setups = ["Ann", "Bo", "Cy"].map(|name| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        setups[2].race = 1;
        GameState::with_empires(1, &GalaxyConfig::default(), &setups)
    }

    /// The host left while a player's computer slept, and the third player
    /// has taken over and gone on: the one who wakes does not host another
    /// game, whether first or later in the line of new hosts.
    #[test]
    fn a_woken_player_finds_the_new_host() {
        let state = three_people();
        // Also where the old host said that it leaves.
        for (was, new, me, says_so) in [
            (3, 2, 1, false),
            (1, 2, 3, false),
            (3, 2, 1, true),
            (1, 2, 3, true),
        ] {
            let people = [was, new, me];
            let (listener, host, mut turns) = woken_guest((&state, &people), me, None, |next| {
                // An address where nobody is.
                let old = next.roster.people.iter_mut().find(|p| p.empire == was);
                old.unwrap().address = "192.0.2.1".into();
            });
            listener.set_nonblocking(true).unwrap();
            let mut door = door_at(Entrance::Port(listener));
            let start = &mut door.record.start.people;
            *start = [(0, new), (254, me), (255, was)]
                .map(|(c, e)| (c, e, String::new()))
                .to_vec();
            let door = Some(Box::new(door));
            let _new = NetTurns::spawn(Role::Host(Vec::new()), new, &state, door);
            if says_so {
                host.farewell(was).say();
            }
            drop(host);
            let why = stopped(&mut turns);
            assert_eq!(why.as_deref(), Some(GIVEN_UP), "{me} {says_so}");
        }
    }

    /// The first in line of two players opens the game at once, for the other
    /// to find, and still learns that the host is there when the network is
    /// slow to come back.
    #[test]
    // Other systems have only the one address for themselves.
    #[cfg(any(windows, target_os = "linux"))]
    fn a_woken_player_first_in_line_finds_its_host_late() {
        let state = three_people();
        let (listener, host, mut turns) = woken_guest((&state, &[3, 2, 1]), 1, None, |next| {
            next.open_at = "127.0.0.1".parse().unwrap();
            let old = next.roster.people.iter_mut().find(|p| p.empire == 3);
            old.unwrap().address = "127.0.0.2".into();
        });
        let port = listener.local_addr().unwrap().port();
        drop((listener, host));
        let begun = Instant::now();
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(begun.elapsed().as_secs() < 60, "not opened");
        }
        assert!(turns.news().is_empty() && turns.poll().is_none());
        let _back = std::net::TcpListener::bind(("127.0.0.2", port)).unwrap();
        assert_eq!(stopped(&mut turns).as_deref(), Some(GIVEN_UP));
        // Its own game is not offered any more.
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    }

    /// The player's computer slept, and the host has really gone: the player
    /// goes on alone, about as soon as a woken host does.
    #[test]
    fn a_woken_player_without_a_host_plays_on() {
        let state = two_people();
        let (listener, host, turns) = woken_guest((&state, &[1, 2]), 2, None, |_| {});
        drop((listener, host));
        let begun = Instant::now();
        let mut news = Vec::new();
        while news.len() < 2 {
            assert!(begun.elapsed().as_secs() < 60, "not told: {news:?}");
            news.extend(turns.news());
            thread::sleep(Duration::from_millis(5));
        }
        // On a busy computer another program can have the port by now, which
        // the player hears too.
        assert_eq!(news[0], News::Left { empire: 1 });
        assert!(matches!(news[1], News::Alone { .. }), "{news:?}");
    }

    /// A player's computer stood still for a while, and the host, which was
    /// still there after it, leaves on purpose. It says so: the player goes on
    /// at once and does not look for it, also where the old host's program
    /// answers again at once, as its player went on to another game.
    #[test]
    fn a_host_that_leaves_after_a_players_stop_says_so() {
        let state = two_people();
        for in_a_turn in [false, true] {
            let (listener, host, mut turns) = woken_guest((&state, &[1, 2]), 2, None, |_| {});
            listener.set_nonblocking(true).unwrap();
            let _another_game = door_at(Entrance::Port(listener));
            let seats = vec![moo3_net::turn::Seat::new(host, 2)];
            let theirs = NetTurns::spawn(Role::Host(seats), 1, &state, None);
            let mine = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
            if in_a_turn {
                turns.end_turn(state.clone(), mine.clone());
                thread::sleep(Duration::from_millis(200));
            }
            drop(theirs);
            let mut news = hear_news(&turns, 1);
            while news.len() < 2 {
                if let Some(Err(why)) = turns.poll() {
                    panic!("it stopped, {in_a_turn}: {why}");
                }
                news.extend(turns.news());
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(news[0], News::Left { empire: 1 });
            assert!(matches!(news[1], News::Alone { .. }), "{news:?}");
            if !in_a_turn {
                turns.end_turn(state.clone(), mine);
            }
            let after = turns.wait().unwrap().unwrap().0;
            let control = |e: u32| after.empire(EmpireId(e)).unwrap().controller;
            assert_eq!([1, 2].map(control), [Controller::Ai, Controller::Human]);
        }
    }

    /// A host that leaves has shut its door when its players hear of it: they
    /// may look there, or open the game in its place. Also one that has just
    /// stood still itself, which looks for nobody then.
    #[test]
    fn a_leaving_host_shuts_its_door_first() {
        let state = two_people();
        let (turns, mut guest, at) = woken(&state);
        guest.plays_with(1);
        let leaves = thread::spawn(move || drop(turns));
        while guest.recv().is_ok() {}
        assert!(guest.goodbye().load(Ordering::Relaxed), "no goodbye");
        let shut = || !TcpStream::connect(at).is_ok_and(|c| !moo3_net::conn::met_itself(&c));
        assert!(shut());
        drop(guest);
        leaves.join().unwrap();
        assert!(shut());
    }

    /// The host leaves just as a player's computer has woken: that player and
    /// the third still find each other, whichever of them hosts next.
    #[test]
    fn a_woken_player_takes_over_with_the_others() {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let relay = relay.local_addr().unwrap().to_string();
        for (slept, by_relay) in [(1, false), (2, false), (1, true), (2, true)] {
            let (at, to) = if by_relay {
                (HostAt::Relay(relay.clone()), None)
            } else {
                let listener = own_port();
                let to = listener.local_addr().unwrap().to_string();
                (listener.into(), Some(to))
            };
            let (players, _) = three_start(at, |host| match to {
                Some(to) => to.into(),
                None => match wait_for(host, |e| matches!(e, LobbyEvent::Room(_))) {
                    LobbyEvent::Room(code) => JoinAt::Room(Room {
                        relay: relay.clone(),
                        code,
                    }),
                    _ => unreachable!(),
                },
            });
            let state = build(&players[0].start);
            let mut turns: Vec<(u8, NetTurns)> = players
                .into_iter()
                .enumerate()
                .map(|(i, j)| {
                    let mut next = Successor::new(&j, versions());
                    next.listed_at = None;
                    let awake = match i == slept {
                        true => Awake::after_a_stop(),
                        false => Awake::watch(),
                    };
                    let me = j.empire;
                    let next = Some(next);
                    let t = NetTurns::spawn_awake(j.role, me, &state, j.door, next, awake);
                    (me, t)
                })
                .collect();
            drop(turns.remove(0));
            for (me, t) in &mut turns {
                let mine = CommandBuffer::new(Issuer::Empire(EmpireId((*me).into())), state.turn);
                t.end_turn(state.clone(), mine);
            }
            let after: Vec<GameState> = turns
                .iter_mut()
                .map(|(_, t)| t.wait().unwrap().unwrap().0)
                .collect();
            assert_eq!(after[0].state_hash(), after[1].state_hash());
            for (me, _) in &turns {
                let e = after[0].empire(EmpireId((*me).into())).unwrap();
                assert_eq!(e.controller, Controller::Human, "{slept} {by_relay}");
            }
        }
    }

    /// A host that is just leaving still takes a connection when its players
    /// have lost it: the first in line, just woken, hosts all the same.
    #[test]
    fn a_woken_player_does_not_mistake_a_leaving_host() {
        let state = three_people();
        let (listener, host, mut turns) = woken_guest((&state, &[1, 2, 3]), 2, None, |_| {});
        let port = listener.local_addr().unwrap().port();
        drop(host);
        // The knock, and then the host is gone.
        drop(listener.accept().unwrap());
        drop(listener);
        let begun = Instant::now();
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(turns.poll().is_none(), "it gave up");
            assert!(begun.elapsed().as_secs() < 60, "not opened");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// A player left alone who cannot open the game while the old host's
    /// port is held opens it once it is free.
    #[test]
    fn a_player_left_alone_opens_the_game_later() {
        let state = two_people();
        let (listener, host, turns) = two(&state);
        let at = listener.local_addr().unwrap();
        // Everywhere, as the player opens it.
        drop(listener);
        let held = std::net::TcpListener::bind(("0.0.0.0", at.port())).unwrap();
        drop(host);
        let mut news = Vec::new();
        let mut held = Some(held);
        let begun = Instant::now();
        while news.len() < 3 {
            assert!(begun.elapsed().as_secs() < 60, "not told: {news:?}");
            news.extend(turns.news());
            if news.len() == 2 {
                held = None;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(held.is_none());
        let alone = News::Alone { open: false };
        assert_eq!(news, [News::Left { empire: 1 }, alone, News::Open]);
        assert!(std::net::TcpStream::connect(at).is_ok());
    }

    /// The time for opening the game can run out between any two looks at the
    /// clock: a player left alone plays on all the same.
    #[test]
    fn a_player_left_alone_plays_on_whenever_the_time_runs_out() {
        // Everywhere, as the player opens it.
        let held = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = held.local_addr().unwrap().port();
        let successor = successor_at(port);
        let begun = Instant::now();
        for in_time in 1..=6 {
            let mut asked = 0;
            let clock = || {
                asked += 1;
                match asked <= in_time {
                    true => begun,
                    false => begun + ALONE,
                }
            };
            let mut knock = |_| Knock::Nobody;
            let opened = successor.open_again(true, &mut None, &mut knock, clock);
            let shut = matches!(opened, Ok(Some((Entrance::Shut { .. }, _))));
            assert!(shut, "{in_time} looks in time: {:?}", opened.err());
        }
    }

    /// A relay keeps a room whose host is asleep: only a host that answers
    /// there counts, and it may take its time.
    #[test]
    fn a_room_counts_as_taken_when_its_host_answers() {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let room = open_room(relay.local_addr().unwrap());
        let way = Entrance::Room(open_room(relay.local_addr().unwrap()))
            .way()
            .unwrap();
        let gone = let_in(|| way.knock(&[], at_length()));
        assert_eq!(gone, Knock::Nobody, "no such room any more");
        let way = Way::Room {
            relay: room.relay(),
            code: room.code().to_owned(),
        };
        let silent = let_in(|| way.knock(&[], Instant::now() + KNOCK * 2));
        assert_eq!(silent, Knock::Silent, "nobody answers");
        answer_late(room, KNOCK + Duration::from_secs(1));
        let answered = let_in(|| way.knock(&[], at_length()));
        assert_eq!(answered, Knock::Answered);
    }

    /// A player who was there all the time, and only stopped hearing the
    /// host, does not wait a minute for it in a room the relay still keeps,
    /// also when the relay takes its time to let the player in.
    #[test]
    fn a_silent_host_is_not_waited_for_long() {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let relay = relay.local_addr().unwrap();
        let room = open_room(relay);
        // Less each time: a very busy computer is slow enough by itself.
        let slow = slow_way(relay, |i| (KNOCK + Duration::from_secs(1)) / (i as u32 + 1));
        for relay in [relay, slow] {
            let way = Way::Room {
                relay,
                code: room.code().to_owned(),
            };
            let mut took = Duration::ZERO;
            let came = let_in(|| {
                let begun = Instant::now();
                let mut look = Look {
                    until: begun + KNOCK,
                    unsure: false,
                    ..Look::new(LOOK)
                };
                let mut came = Knock::Nobody;
                let answered = look.once(&mut |until| {
                    came = way.knock(&[], until);
                    match came {
                        // It is asked again from the start.
                        Knock::NoNetwork => Knock::Nobody,
                        k => k,
                    }
                });
                assert!(!answered);
                took = begun.elapsed();
                came
            });
            assert_eq!(came, Knock::Silent);
            assert!(took < NETWORK_BACK / 2, "{took:.1?}");
        }
    }

    /// A host that has answered is not forgotten when the relay is then too
    /// slow for the question whether it is still there; but one that has
    /// left is found out once the relay answers again.
    #[test]
    fn an_answer_counts_when_the_relay_gets_slow() {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let relay = relay.local_addr().unwrap();
        let too_slow = RELAY_PATIENCE * 2;
        let room = open_room(relay);
        let way = Way::Room {
            relay: slow_way(relay, move |_| too_slow),
            code: room.code().to_owned(),
        };
        assert_eq!(way.still_there(&[], Instant::now()), Knock::Answered);
        let way = Way::Room {
            relay: {
                let begun = Instant::now();
                // Every question of the first time is lost.
                let slow = move || begun.elapsed() < RELAY_PATIENCE + STILL_THERE;
                slow_way(relay, move |_| match slow() {
                    true => too_slow,
                    false => Duration::ZERO,
                })
            },
            code: room.code().to_owned(),
        };
        drop(room);
        assert_eq!(way.still_there(&[], at_length()), Knock::Nobody);
    }

    /// For what ends when the answer is there.
    fn at_length() -> Instant {
        Instant::now() + Duration::from_secs(300)
    }

    /// A host waiting for another player's orders tells who knocks that it is
    /// there, by its port and through a relay, also while somebody else says
    /// nothing at the door.
    #[test]
    fn a_host_in_a_turn_answers_a_knock() {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let room = open_room(relay.local_addr().unwrap());
        let port = own_port();
        port.set_nonblocking(true).unwrap();
        for entrance in [Entrance::Port(port), Entrance::Room(room)] {
            let way = entrance.way().unwrap();
            let state = two_people();
            let (role, mut guest) = host_of_two();
            // Else the host gives it up while a slow computer knocks.
            guest.stay_heard();
            let door = Some(Box::new(door_at(entrance)));
            let mut turns = NetTurns::spawn_with(role, 1, &state, door, None);
            let mine = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
            turns.end_turn(state.clone(), mine);
            let come = || match &way {
                Way::Port(at) => Connection::connect(at).unwrap(),
                Way::Room { relay, code } => relay::join(*relay, code).unwrap(),
            };
            let _silent = come();
            let here = ["127.0.0.1".parse().unwrap()];
            // As long as it takes on a very busy computer.
            let long = Duration::from_secs(300);
            let answer = let_in(|| way.knock_for(&here, at_length(), long));
            assert_eq!(answer, Knock::Answered);
            // The port's knock proves only that the system is there.
            let mut asks = come();
            asks.send(&Message::Heartbeat { seq: 0 }).unwrap();
            assert!(matches!(asks.recv(), Ok(Message::Refused { .. })));
            assert!(turns.poll().is_none(), "the turn waits for the other");
        }
    }

    /// The time a woken host looks counts from when it has a network again,
    /// but not for ever.
    #[test]
    fn a_woken_host_waits_for_its_network() {
        let ms = Duration::from_millis;
        let mut knocks = 0;
        let answers = Look::new((ms(20), ms(50), ms(60_000))).until_answered(&mut |_| {
            knocks += 1;
            match knocks {
                ..=20 => Knock::NoNetwork,
                _ => Knock::Answered,
            }
        });
        assert!(answers && knocks == 21);
        let nobody = |_| Knock::Nobody;
        assert!(!Look::new((ms(1), ms(50), ms(60_000))).until_answered(&mut { nobody }));
        let begun = Instant::now();
        let never = |_| Knock::NoNetwork;
        assert!(!Look::new((ms(1), ms(50), ms(200))).until_answered(&mut { never }));
        assert!(begun.elapsed() >= ms(200));
    }

    /// The host's machine goes: the other two go on with the first of
    /// them hosting, and the computer plays the old host's empire.
    #[test]
    fn a_new_host_takes_over_when_the_host_leaves() {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        host_leaves(listener.into(), |_| JoinAt::Address(addr.clone()));
    }

    /// The same game through a relay (plan 9.66): players come in by the
    /// room's code, and the new host opens the room again.
    #[test]
    fn a_new_host_opens_the_room_again() {
        let relay = moo3_net::Relay::bind("127.0.0.1:0").unwrap().spawn();
        let at = relay.local_addr().unwrap().to_string();
        host_leaves(HostAt::Relay(at.clone()), |host| {
            let code = match wait_for(host, |e| matches!(e, LobbyEvent::Room(_))) {
                LobbyEvent::Room(code) => code,
                _ => unreachable!(),
            };
            JoinAt::Room(Room {
                relay: at.clone(),
                code,
            })
        });
    }

    #[test]
    fn a_relay_that_is_not_there_ends_the_lobby() {
        // A port nobody listens on any more.
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        drop(listener);
        let host = host_lobby(
            HostAt::Relay(at.clone()),
            versions(),
            settings_of(20),
            5,
            named("Ann"),
            None,
            None,
        );
        let room = Room {
            relay: at,
            code: "K7Q2MX".into(),
        };
        let guest = join_lobby(JoinAt::Room(room), versions(), "Bo".into());
        let start = std::time::Instant::now();
        for t in [&host, &guest] {
            let said = loop {
                match t.poll().into_iter().next() {
                    Some(LobbyEvent::Failed(why)) => break why,
                    Some(_) => panic!("not a failure"),
                    None => thread::sleep(Duration::from_millis(5)),
                }
                assert!(start.elapsed().as_secs() < 30, "timed out");
            };
            assert!(said.starts_with("No relay runs at 127.0.0.1:"), "{said}");
        }
    }

    /// The host `name` and the game they host.
    fn named(name: &str) -> (String, String) {
        (name.into(), format!("{name}'s game"))
    }

    fn started(t: &LobbyTask) -> Joined {
        match wait_for(t, |e| matches!(e, LobbyEvent::Started(_))) {
            LobbyEvent::Started(j) => *j,
            _ => unreachable!(),
        }
    }

    /// Ann hosts a game of three, and Bo and Cy come in: what each starts
    /// with, and the way in again.
    fn three_start(at: HostAt, way_in: impl FnOnce(&LobbyTask) -> JoinAt) -> (Vec<Joined>, JoinAt) {
        let copy = |to: &JoinAt| match to {
            JoinAt::Address(a) => JoinAt::Address(a.clone()),
            JoinAt::Room(r) => JoinAt::Room(r.clone()),
        };
        let host = host_lobby(at, versions(), settings_of(20), 5, named("Ann"), None, None);
        let to = way_in(&host);
        let (again, later) = (copy(&to), copy(&to));
        let bo = join_lobby(to, versions(), "Bo".into());
        wait_for(&host, |e| line(e) == Some("Bo joined."));
        let cy = join_lobby(again, versions(), "Cy".into());
        wait_for(&host, |e| line(e) == Some("Cy joined."));
        host.order(LobbyOrder::Launch);
        for (i, t) in [&host, &bo, &cy].into_iter().enumerate() {
            if i > 0 {
                wait_for(t, |e| matches!(e, LobbyEvent::ChooseRace));
            }
            t.order(LobbyOrder::Race {
                choice: i as u8 + 1,
                name: String::new(),
                banner: Default::default(),
                picks: None,
            });
        }
        host.order(LobbyOrder::Start {
            settings: settings_of(20),
            computers: 0,
            races: Vec::new(),
            senate: Vec::new(),
        });
        let players = [&host, &bo, &cy].into_iter().map(started).collect();
        (players, later)
    }

    fn host_leaves(at: HostAt, way_in: impl FnOnce(&LobbyTask) -> JoinAt) {
        let (players, later) = three_start(at, way_in);
        // Every guest knows where the others are.
        assert!(
            players[0]
                .start
                .people
                .iter()
                .filter(|p| p.2 == "127.0.0.1")
                .count()
                == 2
        );
        let empires: Vec<u8> = players.iter().map(|j| j.empire).collect();
        let mut states: Vec<GameState> = players.iter().map(|j| build(&j.start)).collect();
        let listed_at: Vec<SocketAddr> = players.iter().map(|_| free_udp()).collect();
        let mut turns: Vec<NetTurns> = players
            .into_iter()
            .zip(&states)
            .zip(&listed_at)
            .map(|((j, s), at)| {
                let mut next = Successor::new(&j, versions());
                // A guest of a host on the local network lists the game
                // there when it hosts; a room's players do not meet there.
                let guest = matches!(j.role, Role::Guest(_));
                assert_eq!(next.listed_at.is_some(), guest && j.room.is_none());
                next.listed_at = next.listed_at.map(|_| *at);
                NetTurns::spawn_with(j.role, j.empire, s, j.door, Some(next))
            })
            .collect();
        let empire =
            |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
        let play = |turns: &mut [NetTurns], states: &mut [GameState], at: usize| {
            for (k, t) in turns.iter_mut().enumerate() {
                t.end_turn(
                    states[at + k].clone(),
                    empire(empires[at + k], &states[at + k]),
                );
            }
            for (k, t) in turns.iter_mut().enumerate() {
                states[at + k] = t.wait().unwrap().unwrap().0;
            }
        };
        play(&mut turns, &mut states, 0);
        // Everyone heard that the others had ended the turn.
        for (t, me) in turns.iter().zip(&empires) {
            let news = t.news();
            for e in empires.iter().filter(|e| *e != me) {
                let ended = News::Ended {
                    turn: 0,
                    empire: *e,
                };
                assert!(news.contains(&ended), "{me} did not hear of {e}: {news:?}");
            }
        }
        // The host's machine goes.
        drop(turns.remove(0));
        play(&mut turns, &mut states, 1);
        play(&mut turns, &mut states, 1);
        assert_eq!(states[1].state_hash(), states[2].state_hash());
        assert_eq!(states[1].turn, 3);
        let control = |e: u8| states[1].empire(EmpireId(e.into())).unwrap().controller;
        assert_eq!(control(empires[0]), Controller::Ai);
        assert_eq!(control(empires[1]), Controller::Human);
        // Both hear who hosts now: the lower of the two empires.
        let first = empires[1].min(empires[2]);
        for t in &turns {
            let news = t.news();
            assert!(news.contains(&News::Hosts { empire: first }), "{news:?}");
            // Neither had left.
            let back = |n: &News| matches!(n, News::Back { .. });
            assert!(!news.iter().any(back), "{news:?}");
        }
        if matches!(later, JoinAt::Address(_)) {
            let k = if empires[1] == first { 1 } else { 2 };
            let found = wait_listed(listed_at[k], 2);
            let i = found.info;
            assert_eq!((i.seats, i.started), (3, true));
            assert_eq!(i.name, format!("{}'s game", ["Ann", "Bo", "Cy"][k]));
        }
        // The new host goes too, while the last player waits in a turn:
        // that player plays the turn again alone, hosting.
        let (gone, last) = if empires[1] == first { (0, 1) } else { (1, 0) };
        let mut alone = turns.remove(last);
        alone.end_turn(
            states[1 + last].clone(),
            empire(empires[1 + last], &states[1 + last]),
        );
        thread::sleep(std::time::Duration::from_millis(100));
        drop(turns.remove(gone));
        let after = alone.wait().unwrap().unwrap().0;
        assert_eq!(after.turn, 4);
        alone.end_turn(after.clone(), empire(empires[1 + last], &after));
        let after = alone.wait().unwrap().unwrap().0;
        let control = |e: u8| after.empire(EmpireId(e.into())).unwrap().controller;
        assert_eq!(control(first), Controller::Ai);
        assert_eq!(control(empires[1 + last]), Controller::Human);
        // A player comes in by the new host's door, with the game so far.
        let back = join_lobby(later, versions(), "Bo".into());
        let back = started(&back);
        assert_eq!(back.turns.len(), 5);
        // Ann's empire is free too, and comes first: Bo gets Bo's.
        assert_eq!((last, back.empire), (1, empires[1]));
        let mut game = SaveGame::new([0; 32], [0; 32], back.start.clone());
        game.turns = back.turns.clone();
        game.stored = back.stored.clone();
        assert_eq!(game.stored.as_ref().map(|s| s.played), Some(4));
        let mut theirs = game.replay(build).unwrap();
        assert_eq!(theirs.state_hash(), after.state_hash());
        let who = back.empire;
        let mut next = Successor::new(&back, versions());
        next.listed_at = None;
        let mut them = NetTurns::spawn_with(back.role, who, &theirs, None, Some(next));
        let begun = std::time::Instant::now();
        while !alone.news().contains(&News::Back { empire: who }) {
            assert!(begun.elapsed().as_secs() < 20, "nobody came back");
            thread::sleep(Duration::from_millis(5));
        }
        alone.end_turn(after.clone(), empire(empires[1 + last], &after));
        them.end_turn(theirs.clone(), empire(who, &theirs));
        let after = alone.wait().unwrap().unwrap().0;
        theirs = them.wait().unwrap().unwrap().0;
        assert_eq!(theirs.state_hash(), after.state_hash());
        let e = after.empire(EmpireId(who.into())).unwrap();
        assert_eq!(e.controller, Controller::Human);
        // That host goes as well: who came back knows it was the host, and
        // goes on.
        drop(alone);
        them.end_turn(theirs.clone(), empire(who, &theirs));
        theirs = them.wait().unwrap().unwrap().0;
        assert_eq!(theirs.turn, after.turn + 1);
        let control = |e: u8| theirs.empire(EmpireId(e.into())).unwrap().controller;
        assert_eq!(control(who), Controller::Human);
        assert_eq!(control(empires[1 + last]), Controller::Ai);
    }

    /// Who comes back hears how the turn stands: who has ended it, who has
    /// left and who came back before them. With two empires free, a name that
    /// is neither's gets none, and is told whose are free. Ann's computer is
    /// there all the time: one that stood still looks for its players first.
    #[test]
    fn who_comes_back_hears_how_the_turn_stands() {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let to = addr.clone();
        let (players, _) = three_start(listener.into(), |_| to.into());
        let empires: Vec<u8> = players.iter().map(|j| j.empire).collect();
        let state = build(&players[0].start);
        let mut turns: Vec<NetTurns> = players
            .into_iter()
            .map(|j| {
                let awake = Awake::always();
                NetTurns::spawn_awake(j.role, j.empire, &state, j.door, None, awake)
            })
            .collect();
        let (mut cy, bo) = (turns.remove(2), turns.remove(1));
        let mut ann = turns.remove(0);
        let hear = |t: &NetTurns, what: &[News]| {
            let begun = std::time::Instant::now();
            let mut all = Vec::new();
            while !what.iter().all(|n| all.contains(n)) {
                assert!(begun.elapsed().as_secs() < 20, "no {what:?} in {all:?}");
                all.extend(t.news());
                thread::sleep(Duration::from_millis(5));
            }
        };
        let join = |name: &str| {
            let j = started(&join_lobby(addr.clone(), versions(), name.into()));
            (j.empire, NetTurns::spawn(j.role, j.empire, &state, j.door))
        };
        let orders = |e: u8, s: &GameState| {
            let e = Issuer::Empire(EmpireId(e.into()));
            CommandBuffer::new(e, s.turn)
        };
        // Cy ends the turn; Bo goes, and comes back.
        let ended = News::Ended {
            turn: 0,
            empire: empires[2],
        };
        cy.end_turn(state.clone(), orders(empires[2], &state));
        hear(&ann, &[ended]);
        drop(bo);
        hear(&ann, &[News::Left { empire: empires[1] }]);
        let (who, bo) = join(" bo");
        assert_eq!(who, empires[1]);
        hear(&bo, &[ended]);
        // They play the turn, and both go: neither empire is given to
        // somebody else.
        let mut bo = bo;
        bo.end_turn(state.clone(), orders(empires[1], &state));
        ann.end_turn(state.clone(), orders(empires[0], &state));
        let next = ann.wait().unwrap().unwrap().0;
        for t in [&mut bo, &mut cy] {
            t.wait().unwrap().unwrap();
        }
        drop((bo, cy));
        hear(&ann, &[1, 2].map(|k| News::Left { empire: empires[k] }));
        let zed = join_lobby(addr.clone(), versions(), "Zed".into());
        let said = wait_for(&zed, |e| matches!(e, LobbyEvent::Failed(_)));
        let LobbyEvent::Failed(why) = said else {
            unreachable!()
        };
        assert!(why.contains("Zed") && why.contains("Bo or Cy"), "{why}");
        // Bo hears that Cy has gone, also before the turn says so.
        let (_, bo) = join("Bo");
        hear(&bo, &[News::Left { empire: empires[2] }]);
        drop(bo);
        hear(&ann, &[News::Left { empire: empires[1] }]);
        // The turn gives both to the computer; Cy hears that Bo is back.
        ann.end_turn(next.clone(), orders(empires[0], &next));
        ann.wait().unwrap().unwrap();
        let (_, _bo) = join("Bo");
        // One empire is free: whoever comes gets it.
        let (who, cy) = join("Zed");
        assert_eq!(who, empires[2]);
        hear(&cy, &[News::Back { empire: empires[1] }]);
    }

    /// The first host goes and comes back as a player, then the second one
    /// goes: the two left find each other and play on alike.
    #[test]
    fn an_old_host_who_came_back_goes_on_with_the_others() {
        for played in [true, false] {
            let listener = own_port();
            let addr = listener.local_addr().unwrap().to_string();
            let (players, later) = three_start(listener.into(), |_| JoinAt::Address(addr.clone()));
            let empires: Vec<u8> = players.iter().map(|j| j.empire).collect();
            let order = |e: u8, s: &GameState| {
                CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn)
            };
            let run = |j: Joined, s: &GameState| {
                let mut next = Successor::new(&j, versions());
                next.listed_at = None;
                NetTurns::spawn_with(j.role, j.empire, s, j.door, Some(next))
            };
            let mut game: Vec<(u8, GameState, NetTurns)> = players
                .into_iter()
                .map(|j| {
                    let s = build(&j.start);
                    (j.empire, s.clone(), run(j, &s))
                })
                .collect();
            let play = |game: &mut Vec<(u8, GameState, NetTurns)>| {
                for (e, s, t) in game.iter_mut() {
                    t.end_turn(s.clone(), order(*e, s));
                }
                for (_, s, t) in game.iter_mut() {
                    *s = t.wait().unwrap().unwrap().0;
                }
                let first = game[0].1.state_hash();
                assert!(game.iter().all(|g| g.1.state_hash() == first));
            };
            play(&mut game);
            drop(game.remove(0));
            // Ann comes back before or after the turn that gives her empire
            // to the computer.
            if played {
                play(&mut game);
            }
            for g in &game {
                let begun = std::time::Instant::now();
                let hosts = |n: &News| matches!(n, News::Hosts { .. });
                while !g.2.news().iter().any(hosts) {
                    assert!(begun.elapsed().as_secs() < 20, "nobody took over");
                    thread::sleep(Duration::from_millis(5));
                }
            }
            let ann = started(&join_lobby(later, versions(), "Ann".into()));
            assert_eq!(ann.empire, empires[0]);
            let mut save = SaveGame::new([0; 32], [0; 32], ann.start.clone());
            save.turns = ann.turns.clone();
            let state = save.replay(build).unwrap();
            game.push((ann.empire, state.clone(), run(ann, &state)));
            for g in &game[..2] {
                let back = News::Back { empire: empires[0] };
                let begun = std::time::Instant::now();
                while !g.2.news().contains(&back) {
                    assert!(begun.elapsed().as_secs() < 20, "nobody came back");
                    thread::sleep(Duration::from_millis(5));
                }
            }
            if played {
                play(&mut game);
            }
            // The second host is the lower empire of the two left.
            let second = usize::from(empires[2] < empires[1]);
            drop(game.remove(second));
            play(&mut game);
            play(&mut game);
            for (e, s, _) in &game {
                let c = s.empire(EmpireId((*e).into())).unwrap().controller;
                assert_eq!(c, Controller::Human);
            }
        }
    }

    /// Who plays at one machine: their empire, their state and their turns.
    type Player = (u8, GameState, NetTurns);

    fn at_the_table(j: Joined) -> Player {
        let mut save = SaveGame::new([0; 32], [0; 32], j.start.clone());
        save.turns = j.turns.clone();
        save.stored = j.stored.clone();
        let state = save.replay(build).unwrap();
        let mut next = Successor::new(&j, versions());
        next.listed_at = None;
        let turns = NetTurns::spawn_with(j.role, j.empire, &state, j.door, Some(next));
        (j.empire, state, turns)
    }

    fn ends_turn((e, s, t): &mut Player) {
        t.end_turn(s.clone(), orders_of(*e, s, false));
    }

    /// All of `game` play a turn, those of `waiting` having ended it already.
    fn all_play(game: &mut [Player], waiting: &[u8]) {
        for g in game.iter_mut().filter(|g| !waiting.contains(&g.0)) {
            ends_turn(g);
        }
        for (e, s, t) in game.iter_mut() {
            *s = match t.wait().unwrap() {
                Ok(t) => t.0,
                Err(why) => panic!("the game of empire {e} stopped: {why}"),
            };
        }
        let first = game[0].1.state_hash();
        assert!(game.iter().all(|g| g.1.state_hash() == first));
    }

    fn hears(t: &NetTurns, what: &[News]) -> Vec<News> {
        let begun = Instant::now();
        let mut all = Vec::new();
        while !what.iter().all(|n| all.contains(n)) {
            assert!(begun.elapsed().as_secs() < 60, "no {what:?} in {all:?}");
            thread::sleep(Duration::from_millis(5));
            all.extend(t.news());
        }
        all
    }

    fn who_plays(state: &GameState, empire: u8) -> Controller {
        state.empire(EmpireId(empire.into())).unwrap().controller
    }

    /// Players of a game of three (`leave`, by place) leave, a turn gives their
    /// empires to the computer, and they come back; then the host goes before the
    /// next turn is over. They go on with the new host, and have their empires back.
    fn just_back(leave: &[usize], in_a_turn: bool) {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let (players, _) = three_start(listener.into(), |_| JoinAt::Address(addr.clone()));
        let mut game: Vec<Player> = players.into_iter().map(at_the_table).collect();
        all_play(&mut game, &[]);
        let gone: Vec<u8> = leave.iter().map(|&i| game[i].0).collect();
        game.retain(|g| !gone.contains(&g.0));
        let left: Vec<News> = gone.iter().map(|&empire| News::Left { empire }).collect();
        hears(&game[0].2, &left);
        all_play(&mut game, &[]);
        for (&i, &empire) in leave.iter().zip(&gone) {
            assert_eq!(who_plays(&game[0].1, empire), Controller::Ai);
            let name = ["Ann", "Bo", "Cy"][i];
            let back = started(&join_lobby(addr.clone(), versions(), name.into()));
            assert_eq!(back.empire, empire);
            game.push(at_the_table(back));
            for g in &game {
                hears(&g.2, &[News::Back { empire }]);
            }
        }
        let was = game[0].0;
        let first = game[1..].iter().map(|g| g.0).min().unwrap();
        let mut waiting = Vec::new();
        if in_a_turn {
            // Those who stay have ended the turn, and wait for the host.
            for g in &mut game[1..] {
                ends_turn(g);
                waiting.push(g.0);
            }
            let turn = game[0].1.turn;
            let ended = |&empire: &u8| News::Ended { turn, empire };
            hears(&game[0].2, &waiting.iter().map(ended).collect::<Vec<_>>());
        }
        drop(game.remove(0));
        for g in &game {
            hears(&g.2, &[News::Hosts { empire: first }]);
        }
        all_play(&mut game, &waiting);
        all_play(&mut game, &[]);
        for g in &game {
            assert_eq!(who_plays(&game[0].1, g.0), Controller::Human);
            // Nobody left or came back since.
            let moved = |n: &News| matches!(n, News::Left { .. } | News::Back { .. });
            assert!(!g.2.news().iter().any(moved));
        }
        assert_eq!(who_plays(&game[0].1, was), Controller::Ai);
    }

    #[test]
    fn a_player_just_back_goes_on_with_the_new_host() {
        just_back(&[1], false);
        just_back(&[2], false);
    }

    #[test]
    fn a_player_just_back_in_a_turn_goes_on_with_the_new_host() {
        just_back(&[1], true);
        just_back(&[2], true);
    }

    #[test]
    fn two_players_just_back_go_on_in_one_game() {
        just_back(&[1, 2], false);
        just_back(&[1, 2], true);
    }

    /// Bo, the next to host, comes back from another address than the one the
    /// game started with, and the host goes. Cy still finds them.
    fn back_from_elsewhere(in_a_turn: bool) {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let (mut players, _) = three_start(listener.into(), |_| JoinAt::Address(addr.clone()));
        let bo = players[1].empire;
        assert!(bo < players[2].empire);
        // Where Bo was, as Cy was told: nobody is there now.
        let mut people = players[2].start.people.iter_mut();
        people.find(|p| p.1 == bo).unwrap().2 = "192.0.2.1".into();
        let mut game: Vec<Player> = players.into_iter().map(at_the_table).collect();
        all_play(&mut game, &[]);
        drop(game.remove(1));
        hears(&game[0].2, &[News::Left { empire: bo }]);
        all_play(&mut game, &[]);
        let back = started(&join_lobby(addr, versions(), "Bo".into()));
        assert_eq!(back.empire, bo);
        game.push(at_the_table(back));
        for g in &game {
            hears(&g.2, &[News::Back { empire: bo }]);
        }
        let mut waiting = Vec::new();
        if in_a_turn {
            for g in &mut game[1..] {
                ends_turn(g);
                waiting.push(g.0);
            }
            let turn = game[0].1.turn;
            let ended = |&empire: &u8| News::Ended { turn, empire };
            hears(&game[0].2, &waiting.iter().map(ended).collect::<Vec<_>>());
        }
        drop(game.remove(0));
        for g in &game {
            hears(&g.2, &[News::Hosts { empire: bo }]);
        }
        all_play(&mut game, &waiting);
        all_play(&mut game, &[]);
        for g in &game {
            assert_eq!(who_plays(&game[0].1, g.0), Controller::Human);
        }
    }

    /// When a player leaves who comes back while the host waits.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Goes {
        /// A turn ago: the computer has their empire.
        ATurnAgo,
        InTheTurn,
        /// In it too, having ended it.
        AfterEndingIt,
    }

    /// The host of a game of three has ended its turn and waits for Cy, when Bo
    /// comes back. They are let in at once, hear that the host has ended it, and
    /// play it with the others; or, if the host goes then (`host_goes`), with the
    /// new one.
    fn back_while_the_host_waits(goes: Goes, host_goes: bool) {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let (players, _) = three_start(listener.into(), |_| JoinAt::Address(addr.clone()));
        let mut game: Vec<Player> = players.into_iter().map(at_the_table).collect();
        all_play(&mut game, &[]);
        let [ann, bo, cy] = [0, 1, 2].map(|i| game[i].0);
        let left = News::Left { empire: bo };
        if goes == Goes::ATurnAgo {
            drop(game.remove(1));
            hears(&game[0].2, &[left]);
            all_play(&mut game, &[]);
            assert_eq!(who_plays(&game[0].1, bo), Controller::Ai);
        }
        let turn = game[0].1.turn;
        let ended = |empire: u8| News::Ended { turn, empire };
        ends_turn(&mut game[0]);
        hears(&game.last().unwrap().2, &[ended(ann)]);
        if goes == Goes::AfterEndingIt {
            ends_turn(&mut game[1]);
            hears(&game[0].2, &[ended(bo)]);
        }
        if goes != Goes::ATurnAgo {
            drop(game.remove(1));
            for g in &game {
                hears(&g.2, &[left]);
            }
        }
        let back = started(&join_lobby(addr, versions(), "Bo".into()));
        assert_eq!(back.empire, bo);
        game.push(at_the_table(back));
        assert_eq!(game[2].1.turn, turn);
        let is_back = News::Back { empire: bo };
        for g in &game[..2] {
            hears(&g.2, &[is_back]);
        }
        let heard = hears(&game[2].2, &[ended(ann), is_back]);
        assert!(!heard.contains(&ended(bo)) && !heard.contains(&ended(cy)));
        assert!(game[0].2.poll().is_none(), "the turn waits for the others");
        let mut waiting = vec![ann];
        if host_goes {
            drop(game.remove(0));
            for g in &game {
                hears(&g.2, &[News::Hosts { empire: bo.min(cy) }]);
            }
            waiting.clear();
        } else {
            ends_turn(&mut game[2]);
            hears(&game[0].2, &[ended(bo)]);
            assert!(game[0].2.poll().is_none(), "the turn waits for Cy");
            waiting.push(bo);
        }
        all_play(&mut game, &waiting);
        all_play(&mut game, &[]);
        for g in &game {
            assert_eq!(who_plays(&game[0].1, g.0), Controller::Human);
            // Each is told once.
            let moved = |n: &News| matches!(n, News::Left { .. } | News::Back { .. });
            assert!(!g.2.news().iter().any(moved));
        }
    }

    #[test]
    fn a_player_comes_back_while_the_host_waits() {
        back_while_the_host_waits(Goes::InTheTurn, false);
    }

    #[test]
    fn a_player_who_had_ended_the_turn_comes_back_while_the_host_waits() {
        back_while_the_host_waits(Goes::AfterEndingIt, false);
    }

    #[test]
    fn a_player_gone_a_turn_ago_comes_back_while_the_host_waits() {
        back_while_the_host_waits(Goes::ATurnAgo, false);
    }

    #[test]
    fn a_player_let_in_while_the_host_waited_goes_on_with_the_new_host() {
        for goes in [Goes::ATurnAgo, Goes::InTheTurn, Goes::AfterEndingIt] {
            back_while_the_host_waits(goes, true);
        }
    }

    /// A new host tells those who take over with it where the others are: one of
    /// them may have moved since the game began.
    #[test]
    fn a_new_host_tells_where_the_others_are() {
        let setups = ["Ann", "Bo", "Cy", "Di"].map(|name| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let state = GameState::with_empires(1, &GalaxyConfig::default(), &setups);
        let awake = Awake::always();
        let (listener, host, _bo) = guest_of((&state, &[1, 2, 3, 4]), 2, None, awake, |_| {});
        let port = listener.local_addr().unwrap().port();
        drop((listener, host));
        let turn = state.turn;
        let comes = |empire: u8| {
            thread::spawn(move || {
                let begun = Instant::now();
                let mut conn = loop {
                    match Connection::connect(("127.0.0.1", port)) {
                        Ok(c) => break c,
                        Err(e) => assert!(begun.elapsed().as_secs() < 60, "{e}"),
                    }
                    thread::sleep(Duration::from_millis(50));
                };
                conn.set_timeout(Some(Duration::from_secs(60)));
                let name = format!("{TAKES_OVER}{empire}");
                conn.hello(&versions(), &name).unwrap();
                conn.send(&Message::PlayerJoined { empire }).unwrap();
                conn.send(&last_turn(&(turn, Vec::new()))).unwrap();
                loop {
                    if let Message::PlayerAt { empire, ip } = conn.recv().unwrap() {
                        break (empire, ip);
                    }
                }
            })
        };
        let [cy, di] = [3, 4].map(comes);
        let here = IpAddr::from([127, 0, 0, 1]);
        assert_eq!(cy.join().unwrap(), (4, here));
        assert_eq!(di.join().unwrap(), (3, here));
    }

    #[test]
    fn a_player_back_from_another_address_is_found_as_the_new_host() {
        back_from_elsewhere(false);
        back_from_elsewhere(true);
    }

    /// Who comes back learns who else is away: they do not wait for them when the
    /// host goes.
    #[test]
    fn a_player_just_back_does_not_wait_for_who_is_away() {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let (players, _) = three_start(listener.into(), |_| JoinAt::Address(addr.clone()));
        let mut game: Vec<Player> = players.into_iter().map(at_the_table).collect();
        for (_, _, turns) in game.drain(1..) {
            drop(turns);
        }
        all_play(&mut game, &[]);
        let back = started(&join_lobby(addr, versions(), "Cy".into()));
        game.push(at_the_table(back));
        let empire = game[1].0;
        hears(&game[1].2, &[News::Back { empire }]);
        drop(game.remove(0));
        let begun = Instant::now();
        hears(&game[0].2, &[News::Alone { open: true }]);
        assert!(begun.elapsed() < TAKE_OVER, "{:?}", begun.elapsed());
        all_play(&mut game, &[]);
        assert_eq!(who_plays(&game[0].1, empire), Controller::Human);
    }

    /// A saved game in which the computer played a player's empire: all three
    /// sit down again, and the host goes before the first turn.
    #[test]
    fn a_saved_games_players_go_on_with_the_new_host() {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let (players, _) = three_start(listener.into(), |_| JoinAt::Address(addr));
        let start = players[0].start.clone();
        let away = start.people[2].1;
        drop(players);
        let mut save = SaveGame::new([0; 32], [0; 32], start.clone());
        let mut state = build(&start);
        let orders = [moo3_net::session::controller(
            away,
            Controller::Ai,
            state.turn,
        )];
        let report = state.advance(&orders);
        save.record(&orders, report.hash.full);
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let host = host_lobby(
            listener,
            versions(),
            settings_of(20),
            1,
            named("Ann"),
            None,
            Some(Box::new(move || Ok(save))),
        );
        let guests = ["Bo", "Cy"].map(|name| {
            let guest = join_lobby(addr.clone(), versions(), name.into());
            let joined = format!("{name} joined.");
            wait_for(&host, |e| line(e) == Some(&joined));
            guest
        });
        host.order(LobbyOrder::Launch);
        let mut game: Vec<Player> = [&host, &guests[0], &guests[1]]
            .map(|t| at_the_table(started(t)))
            .into();
        assert_ne!(game[0].0, away);
        assert_eq!(who_plays(&game[0].1, away), Controller::Ai);
        drop(game.remove(0));
        let first = game.iter().map(|g| g.0).min().unwrap();
        for g in &game {
            hears(&g.2, &[News::Hosts { empire: first }]);
        }
        all_play(&mut game, &[]);
        for g in &game {
            assert_eq!(who_plays(&game[0].1, g.0), Controller::Human);
        }
    }

    #[test]
    fn a_new_host_numbers_the_players_again() {
        let person = |c: u8, e: u8, a: &str| (c, e, a.to_owned());
        let mut people =
            [(0, 1, ""), (1, 4, "b"), (2, 6, "c"), (3, 7, "d")].map(|(c, e, a)| person(c, e, a));
        renumber(&mut people, &[person(0, 4, ""), person(1, 7, "x")]);
        let now = [(255, 1, ""), (0, 4, ""), (254, 6, "c"), (1, 7, "x")];
        assert_eq!(people, now.map(|(c, e, a)| person(c, e, a)));
    }

    /// A player goes while the host waits in a turn: the one still thinking
    /// hears of it then, not only when the turn is over.
    #[test]
    fn who_leaves_in_a_turn_is_told_at_once() {
        let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
        let addr = host.local_addr().unwrap();
        let joining = ["Bo", "Cy"].map(|name| {
            thread::spawn(move || {
                let conn = Connection::connect(addr).unwrap();
                join_game(conn, &versions(), name).unwrap()
            })
        });
        let me = host_game(&mut host, settings_of(20), 2, 5, &[], &mut |_| {}).unwrap();
        let [stays, goes] = joining.map(|j| j.join().unwrap());
        let (mine, gone) = (me.empire, goes.empire);
        let state = build(&me.start);
        let run = |j: Joined| NetTurns::spawn(j.role, j.empire, &state, j.door);
        let theirs = stays.empire;
        let (mut me, mut stays, goes) = (run(me), run(stays), run(goes));
        let orders =
            |e: u8, s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(e.into())), s.turn);
        me.end_turn(state.clone(), orders(mine, &state));
        drop(goes);
        let left = News::Left { empire: gone };
        let mut told = [0, 0];
        let count = |t: &NetTurns| t.news().iter().filter(|n| **n == left).count();
        for (t, told) in [&me, &stays].into_iter().zip(&mut told) {
            let begun = std::time::Instant::now();
            while *told == 0 {
                assert!(begun.elapsed().as_secs() < 20, "nobody said who left");
                thread::sleep(Duration::from_millis(5));
                *told += count(t);
            }
        }
        assert!(me.poll().is_none(), "the turn waits for the other");
        // Once is enough: they do not hear it again when the turn is over.
        // What was said after a turn is heard by the end of the next.
        stays.end_turn(state.clone(), orders(theirs, &state));
        let mut now = me.wait().unwrap().unwrap().0;
        stays.wait().unwrap().unwrap();
        me.end_turn(now.clone(), orders(mine, &now));
        stays.end_turn(now.clone(), orders(theirs, &now));
        now = me.wait().unwrap().unwrap().0;
        stays.wait().unwrap().unwrap();
        assert_eq!(now.turn, state.turn + 2);
        told[0] += count(&me);
        told[1] += count(&stays);
        assert_eq!(told, [1, 1]);
    }

    /// A guest hears that a player has left, and then the host goes too: as
    /// the new host it does not say again who had left.
    #[test]
    fn a_new_host_does_not_say_again_who_had_left() {
        for in_a_turn in [false, true] {
            let at = own_port().local_addr().unwrap();
            let mut host = Host::bind(at, versions()).unwrap();
            let addr = host.local_addr().unwrap();
            let joining = ["Bo", "Cy"].map(|name| {
                thread::spawn(move || {
                    let conn = Connection::connect(addr).unwrap();
                    join_game(conn, &versions(), name).unwrap()
                })
            });
            let ann = host_game(&mut host, settings_of(20), 2, 5, &[], &mut |_| {}).unwrap();
            let [bo, cy] = joining.map(|j| j.join().unwrap());
            drop(host);
            let (was, me, gone) = (ann.empire, bo.empire, cy.empire);
            let state = build(&ann.start);
            let mut next = Successor::new(&bo, versions());
            next.listed_at = None;
            let ann = NetTurns::spawn(ann.role, was, &state, ann.door);
            let mut bo = NetTurns::spawn_with(bo.role, me, &state, bo.door, Some(next));
            let cy = NetTurns::spawn(cy.role, gone, &state, cy.door);
            let orders =
                |s: &GameState| CommandBuffer::new(Issuer::Empire(EmpireId(me.into())), s.turn);
            if in_a_turn {
                bo.end_turn(state.clone(), orders(&state));
            }
            let mut heard = Vec::new();
            let mut hear = |bo: &NetTurns, n: News| {
                let begun = std::time::Instant::now();
                while !heard.contains(&n) {
                    assert!(begun.elapsed().as_secs() < 60, "no {n:?} in {heard:?}");
                    thread::sleep(Duration::from_millis(5));
                    heard.extend(bo.news());
                }
            };
            drop(cy);
            hear(&bo, News::Left { empire: gone });
            drop(ann);
            hear(&bo, News::Left { empire: was });
            if !in_a_turn {
                bo.end_turn(state.clone(), orders(&state));
            }
            let now = bo.wait().unwrap().unwrap().0;
            bo.end_turn(now.clone(), orders(&now));
            bo.wait().unwrap().unwrap();
            heard.extend(bo.news());
            let count = |e: u8| {
                let left = News::Left { empire: e };
                heard.iter().filter(|n| **n == left).count()
            };
            assert_eq!([gone, was].map(count), [1, 1], "{in_a_turn}: {heard:?}");
        }
    }

    #[test]
    fn two_players_play_turns_over_the_wire() {
        let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
        let addr = host.local_addr().unwrap();
        let guest = thread::spawn(move || {
            let conn = Connection::connect(addr).unwrap();
            join_game(conn, &versions(), "Guest").unwrap()
        });
        let settings = Settings {
            galaxy: String::new(),
            lanes: None,
            stars: Some(20),
            difficulty: 2,
            events: moo3_net::Settings::EVENTS,
            victories: moo3_net::Settings::VICTORIES,
            combat_timer: moo3_net::Settings::COMBAT_TIMER,
            specials: moo3_net::Settings::SPECIALS,
            turn_timer: moo3_net::Settings::TURN_TIMER,
            combats: moo3_net::Settings::COMBATS,
            scheduler: None,
            edition: moo3_sim::Edition::Original,
        };
        let mut heard = Vec::new();
        let me = host_game(&mut host, settings, 1, 77, &[], &mut |m| {
            heard.push(m.to_owned())
        })
        .unwrap();
        let them = guest.join().unwrap();
        assert_eq!(heard, ["Guest joined (1 of 1)"]);
        assert_eq!(me.start, them.start);
        // The New Orions are empire 0: the host plays 1, the guest 2.
        assert_eq!((me.empire, them.empire), (1, 2));
        let mut states = [build(&me.start), build(&them.start)];
        let mut record = SaveGame::new([0; 32], [0; 32], me.start.clone());
        let mut turns = [
            NetTurns::spawn(me.role, me.empire, &states[0], me.door),
            NetTurns::spawn(them.role, them.empire, &states[1], them.door),
        ];
        for t in 0..2 {
            for (i, (turns, state)) in turns.iter_mut().zip(&states).enumerate() {
                let empire = [me.empire, them.empire][i];
                let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(empire.into())), state.turn);
                b.push(Command::SetName {
                    name: format!("Turn {t} empire {empire}"),
                });
                turns.end_turn(state.clone(), b);
                assert!(turns.busy);
            }
            for (i, (turns, state)) in turns.iter_mut().zip(&mut states).enumerate() {
                let (after, report, orders) = turns.wait().unwrap().unwrap();
                assert_eq!(report.turn, t + 1);
                assert_eq!(orders.len(), 2);
                if i == 0 {
                    record.record(&orders, report.hash.full);
                }
                *state = after;
            }
        }
        assert_eq!(states[0].state_hash(), states[1].state_hash());
        assert_eq!(states[0].empires[2].name, "Turn 1 empire 2");
        assert!(turns[0].poll().is_none());
        // The turns' orders make a save that plays back to the same game.
        let again = record.replay(build).unwrap();
        assert_eq!(again.state_hash(), states[0].state_hash());
    }

    /// A saved game of `people`, who share their empires' names, saved by the
    /// `by`-th.
    fn saved_by(edition: moo3_sim::Edition, people: &[&str], by: usize) -> SaveGame {
        let empire = |(k, name): (usize, &&str)| moo3_sim::EmpireSetup {
            name: (*name).to_owned(),
            controller: Controller::Human,
            start: Default::default(),
            race: k as u8,
            banner: Default::default(),
            picks: None,
        };
        let start = StartGame {
            game: String::new(),
            settings: Settings {
                edition,
                ..settings_of(20)
            },
            seed: 9,
            empires: people.iter().enumerate().map(empire).collect(),
            people: (0..people.len() as u8)
                .map(|k| (k, k + 1, String::new()))
                .collect(),
        };
        let mut save = SaveGame::new([0; 32], [0; 32], start);
        let own = Issuer::Empire(EmpireId(by as u32 + 1));
        save.waiting = Some(CommandBuffer::new(own, 0));
        save
    }

    /// Hosts `save` as `host`, and lets `guests` in one after another: who has
    /// which empire after each, and the chat.
    fn resumed(save: SaveGame, host: &str, guests: &[&str]) -> (Vec<String>, Vec<String>) {
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        let task = host_lobby(
            listener,
            versions(),
            settings_of(20),
            1,
            named(host),
            None,
            Some(Box::new(move || Ok(save))),
        );
        let (mut seen, mut said, mut inside) = (Vec::new(), Vec::new(), Vec::new());
        for n in 0..=guests.len() {
            if n > 0 {
                let name = guests[n - 1].to_owned();
                inside.push(join_lobby(at.clone(), versions(), name));
            }
            let until = std::time::Instant::now() + Duration::from_secs(60);
            while seen.len() == n {
                assert!(std::time::Instant::now() < until, "{seen:?}");
                for e in task.poll() {
                    match e {
                        LobbyEvent::Seats(s) if s.len() == n + 1 => {
                            let had = |p: &crate::setup::SeatShown| {
                                format!("{}: {}", p.name, p.empire.clone().unwrap_or_default())
                            };
                            seen.push(s.iter().map(had).collect::<Vec<_>>().join(", "));
                        }
                        LobbyEvent::Line(l) => said.push(l),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
        // What the last one's coming made the host say comes after the list.
        thread::sleep(LOBBY_TICK * 3);
        said.extend(task.poll().into_iter().filter_map(|e| match e {
            LobbyEvent::Line(l) => Some(l),
            _ => None,
        }));
        (seen, said)
    }

    /// Original bug 230: the original seats them as they come.
    #[test]
    fn players_of_a_resumed_game_get_their_own_empires_in_1_3() {
        use moo3_sim::Edition::{Original, V1_3};
        let people = ["Ann", "Bo", "Cy"];
        let (seen, said) = resumed(saved_by(Original, &people, 0), "Ann", &["Cy", "Bo"]);
        assert_eq!(seen[2], "Ann: Ann, Cy: Bo, Bo: Cy");
        assert!(said.iter().all(|l| !l.contains("gets")), "{said:?}");
        let (seen, said) = resumed(saved_by(V1_3, &people, 0), "Ann", &["cy", "Bo"]);
        assert_eq!(seen[2], "Ann: Ann, cy: Cy, Bo: Bo");
        assert!(said.iter().all(|l| !l.contains("gets")), "{said:?}");
        // One with another name has a free empire until its player comes.
        let (seen, said) = resumed(saved_by(V1_3, &people, 0), "Ann", &["Zed", "Bo"]);
        assert_eq!(
            seen[1..],
            ["Ann: Ann, Zed: Bo", "Ann: Ann, Zed: Cy, Bo: Bo"]
        );
        let lent = net_words::no_empire_called("Zed", "Bo");
        assert!(said.contains(&lent), "{said:?}");
        assert!(said.contains(&net_words::empire_changed("Zed", "Cy")));
        // Another hosts: from their own save, and from a copy of Ann's.
        for by in [1, 0] {
            let (seen, _) = resumed(saved_by(V1_3, &people, by), "Bo", &["Cy", "Ann"]);
            assert_eq!(seen[2], "Bo: Bo, Cy: Cy, Ann: Ann");
        }
    }

    #[test]
    fn who_hosts_a_resumed_game_keeps_an_empire_of_another_name() {
        let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let empires = names(&["Ann", "Ann 2", "Klackons"]);
        let host = |name, own| hosts_empire(name, own, &empires);
        // Two Anns: the second hosts her own save.
        assert_eq!(host("Ann", Some(1)), (1, Claim::Theirs));
        assert_eq!(host("Ann", Some(0)), (0, Claim::Theirs));
        assert_eq!(host("Bo", Some(2)), (2, Claim::Lent));
        assert_eq!(host("Bo", None), (0, Claim::Lent));
        // The first Ann comes, and is Ann 2 in this lobby.
        let (mut has, mut by) = (vec![1], vec![Claim::Theirs]);
        let ann = claim(&mut has, &mut by, &empires, ["Ann 2", "Ann"]);
        assert_eq!(ann, (0, None));
        // A host lent Ann's empire gives it up to her.
        let (mut has, mut by) = (vec![0], vec![Claim::Lent]);
        let ann = claim(&mut has, &mut by, &empires, ["Ann", "Ann"]);
        assert_eq!((ann, has), ((0, Some(0)), vec![1, 0]));
        // What the host gave out stays.
        let (mut has, mut by) = (vec![2, 0], vec![Claim::Theirs; 2]);
        let ann = claim(&mut has, &mut by, &empires, ["Ann", "Ann"]);
        assert_eq!((ann, by[2]), ((1, None), Claim::Lent));
    }

    #[test]
    fn a_saved_game_resumes_over_the_network() {
        // A two-person game of two turns, saved.
        let start = StartGame {
            game: String::new(),
            settings: Settings {
                galaxy: String::new(),
                lanes: None,
                stars: Some(20),
                difficulty: 2,
                events: moo3_net::Settings::EVENTS,
                victories: moo3_net::Settings::VICTORIES,
                combat_timer: moo3_net::Settings::COMBAT_TIMER,
                specials: moo3_net::Settings::SPECIALS,
                turn_timer: moo3_net::Settings::TURN_TIMER,
                combats: moo3_net::Settings::COMBATS,
                scheduler: None,
                edition: moo3_sim::Edition::Original,
            },
            seed: 9,
            empires: (0..2)
                .map(|i| moo3_sim::EmpireSetup {
                    name: format!("P{i}"),
                    controller: moo3_sim::Controller::Human,
                    start: Default::default(),
                    race: i,
                    banner: Default::default(),
                    picks: None,
                })
                .collect(),
            people: vec![(0, 1, "Ann".into()), (3, 2, "Bo".into())],
        };
        let mut save = SaveGame::new([0; 32], [0; 32], start.clone());
        let mut state = build(&start);
        for t in 0..2 {
            let mut orders = Vec::new();
            for e in [1u32, 2] {
                let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(e)), state.turn);
                b.push(Command::SetName {
                    name: format!("Turn {t} empire {e}"),
                });
                orders.push(b);
            }
            let before = state.clone();
            let report = state.advance(&orders);
            save.record(&orders, report.hash.full);
            assert_eq!(save.store(&before), t == 1);
        }
        // The second person saved it, with an order waiting.
        let waiting = |e: u32| {
            let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(e)), state.turn);
            b.push(Command::SetOppression { level: 5 });
            Some(b)
        };
        save.waiting = waiting(2);
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let host = host_lobby(
            listener,
            versions(),
            start.settings.clone(),
            1,
            named("Cy"),
            None,
            Some({
                let save = save.clone();
                Box::new(move || Ok(save))
            }),
        );
        // The save had two people: one more must come.
        let guest = join_lobby(addr.clone(), versions(), "Di".into());
        // The players are listed with the saved empires they take: the
        // host the one it was saved by, the guest the next nobody has.
        let seats = |e: &LobbyEvent| match e {
            LobbyEvent::Seats(s) => Some(
                s.iter()
                    .map(|p| format!("{} {}", p.name, p.empire.clone().unwrap_or_default()))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        };
        wait_for(&host, |e| {
            seats(e) == Some(vec!["Cy P1".into(), "Di P0".into()])
        });
        // A third is turned away: the saved game had two seats.
        let third = join_lobby(addr, versions(), "Ed".into());
        assert!(matches!(
            wait_for(&third, |e| matches!(e, LobbyEvent::Failed(_))),
            LobbyEvent::Failed(_)
        ));
        // The host takes the first empire: two players have the
        // same one, and LAUNCH waits.
        host.order(LobbyOrder::Empire {
            player: 0,
            person: 0,
        });
        wait_for(&host, |e| {
            seats(e) == Some(vec!["Cy P0".into(), "Di P0".into()])
        });
        host.order(LobbyOrder::Launch);
        wait_for(&host, |e| {
            line(e) == Some("Two players have the same empire: give one of them another.")
        });
        host.order(LobbyOrder::Empire {
            player: 1,
            person: 1,
        });
        wait_for(&host, |e| {
            seats(e) == Some(vec!["Cy P0".into(), "Di P1".into()])
        });
        host.order(LobbyOrder::Launch);
        let LobbyEvent::Started(me) = wait_for(&host, |e| matches!(e, LobbyEvent::Started(_)))
        else {
            unreachable!()
        };
        let LobbyEvent::Started(them) = wait_for(&guest, |e| matches!(e, LobbyEvent::Started(_)))
        else {
            unreachable!()
        };
        // The host plays the save's first person's empire, the guest the
        // second's; both have the turns played. The waiting order is that
        // one's own, and the host has not kept it.
        assert_eq!((me.empire, them.empire), (1, 2));
        assert_eq!((me.waiting, them.waiting), (None, waiting(2)));
        assert_eq!(me.turns.len(), 2);
        assert_eq!(me.start, them.start);
        assert_eq!(them.start.game, "Cy's game", "both saves keep it");
        assert_eq!(me.turns, them.turns);
        assert!(me.stored.is_some());
        assert_eq!(me.stored, them.stored);
        let mut resumed = SaveGame::new([0; 32], [0; 32], them.start.clone());
        resumed.turns = them.turns.clone();
        resumed.stored = them.stored.clone();
        let again = resumed.replay(build).unwrap();
        assert_eq!(again.state_hash(), state.state_hash());
        assert_eq!(again.empires[2].name, "Turn 1 empire 2");
    }

    /// Two people's empires (made-up names) with made-up warships at the same
    /// star: two small ones of the first's against a big one of the second's.
    /// With no relation yet the two are hostile.
    fn battle_game() -> GameState {
        use moo3_core::{Fixed, ShipId, StarId};
        use moo3_sim::combat::{Armor, Defenses, Weapon};
        use moo3_sim::fleet::{CombatProfile, Design, HullKind, Ship};
        let setups = ["Ann", "Bo"].map(|name| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let mut s = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
        let gun = Weapon {
            max_accuracy: Fixed::ONE,
            accuracy_start: Fixed::from_int(10_000),
            accuracy_end: Fixed::from_int(20_000),
            near_damage: Fixed::from_int(10),
            far_damage: Fixed::from_int(10),
            damage_start: Fixed::from_int(10_000),
            damage_end: Fixed::from_int(20_000),
            damage_delta: None,
            shots: 1,
            fire_delay: Fixed::ONE,
            shield_penetration: Fixed::ONE,
            armor_piercing: Fixed::ONE,
            visual: 0,
        };
        let design = |guns: usize, hull: i64| Design {
            data: None,
            name: "W".into(),
            kind: HullKind::System,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: CombatProfile {
                speed: Fixed::from_int(1500),
                mounts: vec![gun; guns],
                racks: Vec::new(),
                bays: Vec::new(),
                defenses: Defenses {
                    shield: None,
                    armor: Armor {
                        points: Fixed::ZERO,
                        max: Fixed::ZERO,
                        threshold: Fixed::ZERO,
                    },
                    hull: Fixed::from_int(hull),
                    destroyed: false,
                },
                weapons: Vec::new(),
            }
            .into(),
        };
        let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
        s.empires[1].designs.push(design(1, 30));
        s.empires[2].designs.push(design(4, 100));
        let star = StarId(s.galaxy.stars.len() as u32 - 1);
        for &owner in &[ids[1], ids[1], ids[2]] {
            let e = s.empire(owner).unwrap();
            let d = (e.designs.len() - 1) as u16;
            let id = ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner,
                design: d,
                star,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
        assert!(s.diplomacy.hostile(ids[1], ids[2]));
        s
    }

    /// The two people's machines, each with the turn ended.
    fn battle_turns(start: &GameState) -> [NetTurns; 2] {
        battle_turns_with(start, [None, None])
    }

    /// [`battle_turns`], with an order from each.
    fn battle_turns_with(start: &GameState, orders: [Option<Command>; 2]) -> [NetTurns; 2] {
        let (a, b) = (start.empires[1].id, start.empires[2].id);
        let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
        let addr = host.local_addr().unwrap();
        let guest = thread::spawn(move || {
            let mut c = Connection::connect(addr).unwrap();
            c.hello(&versions(), "Bo").unwrap();
            c
        });
        let (conn, _, _) = host.accept().unwrap();
        let seats = vec![moo3_net::turn::Seat::new(conn, b.0 as u8)];
        let conn = guest.join().unwrap();
        let mut turns = [
            NetTurns::spawn(Role::Host(seats), a.0 as u8, start, None),
            NetTurns::spawn(Role::Guest(conn), b.0 as u8, start, None),
        ];
        for ((t, e), order) in turns.iter_mut().zip([a, b]).zip(orders) {
            let mut mine = CommandBuffer::new(Issuer::Empire(e), start.turn);
            mine.commands.extend(order);
            t.end_turn(start.clone(), mine);
        }
        turns
    }

    /// Waits for the news `what` accepts, and gives the turn as it was last
    /// shown before it.
    fn until(t: &NetTurns, last: &mut Option<Fought>, what: impl Fn(&BattleNews) -> bool) {
        let from = std::time::Instant::now();
        while from.elapsed() < Duration::from_secs(20) {
            let mut there = false;
            for e in t.battle_events() {
                match e {
                    BattleEvent::Shown(f) => *last = Some(f),
                    BattleEvent::News(n) => there |= what(&n),
                    BattleEvent::Begin => {}
                }
            }
            if there {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no such news");
    }

    fn first_shown(t: &NetTurns) -> Fought {
        loop {
            let mut all = t.battle_events().into_iter();
            if let Some(BattleEvent::Shown(f)) = all.find(|e| matches!(e, BattleEvent::Shown(_))) {
                return f;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_network_battle_takes_the_windows_orders() {
        use moo3_net::{Meeting, TakesPart};
        use moo3_sim::battle_orders::{Order, Party};
        let start = battle_game();
        let b = start.empires[2].id;
        let mut turns = battle_turns(&start);
        // The battle shows on both.
        let first = first_shown(&turns[0]);
        let mut on_guest = Some(first_shown(&turns[1]));
        assert_eq!(on_guest.as_ref().unwrap().2.hash, first.2.hash);
        let m = Meeting::of(&first.2.schedule[0]);
        // What the player says goes out while the battle waits for them.
        turns[1].say(Recipients::All, "a moment".into());
        turns[0].battle_step(BattleStep::Commit(m, TakesPart::Cede));
        turns[1].battle_step(BattleStep::Commit(m, TakesPart::Control));
        until(&turns[1], &mut on_guest, |n| {
            matches!(n, BattleNews::Started(..))
        });
        let begun = on_guest.as_ref().unwrap().2.hash.clone();
        let battle = &first.2.battles[0];
        let ship = battle
            .film
            .as_ref()
            .unwrap()
            .actors
            .iter()
            .map(|x| x.party)
            .find(|p| matches!(p, Party::Ship(id) if start.fleets.ships[id.0 as usize].owner == b));
        turns[1].battle(vec![Command::BattleOrder {
            star: battle.star,
            at: 1,
            who: ship.unwrap(),
            order: Order::Move([0, 20_000]),
        }]);
        turns[1].battle_step(BattleStep::Closed(m));
        // The order comes back from the host, and the battle goes otherwise.
        until(&turns[1], &mut on_guest, |n| *n == BattleNews::Settled(m));
        let again = on_guest.unwrap();
        assert_ne!(again.2.hash, begun);
        let mut none = None;
        for t in &turns {
            for _ in 0..moo3_net::PHASES {
                t.battle_step(BattleStep::Done);
                // Each phase ends once both are done with it.
                if std::ptr::eq(t, &turns[1]) {
                    until(t, &mut none, |n| *n == BattleNews::PhaseOver);
                }
            }
        }
        let results: Vec<_> = turns
            .iter_mut()
            .map(|t| t.wait().unwrap().unwrap())
            .collect();
        assert_eq!(results[0].0.state_hash(), results[1].0.state_hash());
        assert_eq!(results[0].1.hash, again.2.hash);
        assert_eq!(results[0].2, results[1].2);
        assert!(turns[0].heard().iter().any(|h| h.text == "a moment"));
    }

    /// A host that stood still, in a battle with its one player, whose connection
    /// then breaks off without a goodbye; and where its door is.
    fn woken_in_a_battle() -> (NetTurns, SocketAddr) {
        /// A player whose computer is gone as the battles show.
        struct Gone;
        impl BattleSide for Gone {
            fn shown(&mut self, _: &GameState, _: &GameState, _: &TurnReport) {}
            fn next(&mut self, _: Duration) -> Option<BattleMove> {
                std::panic::resume_unwind(Box::new(()))
            }
        }
        let start = battle_game();
        let [a, b] = [1, 2].map(|i| start.empires[i].id);
        let [host_orders, guest_orders] =
            [a, b].map(|e| CommandBuffer::new(Issuer::Empire(e), start.turn));
        let (role, mut guest) = host_of_two();
        let listener = own_port();
        let at = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let door = Some(Box::new(door_at(Entrance::Port(listener))));
        let awake = Awake::after_a_stop();
        let mut turns = NetTurns::spawn_awake(role, a.0 as u8, &start, door, None, awake);
        turns.end_turn(start.clone(), host_orders);
        let gone = thread::spawn(move || {
            let mut state = start;
            let _ = client_turn_fought(
                &mut state,
                &mut guest,
                b.0 as u8,
                guest_orders,
                &mut Vec::new(),
                &mut Gone,
            );
        });
        assert!(gone.join().is_err());
        first_shown(&turns);
        (turns, at)
    }

    /// The players went on without a host that stood still in a battle: it hears so
    /// at once, and does not fight to the end for nothing.
    #[test]
    fn a_host_given_up_in_a_battle_is_told_before_its_end() {
        let (mut turns, at) = woken_in_a_battle();
        let begun = Instant::now();
        let mut theirs = None;
        let why = loop {
            // Their game opens where the host's was, once it lets go of that.
            theirs = theirs.or_else(|| std::net::TcpListener::bind(at).ok());
            if let Some(r) = turns.poll() {
                break r.err();
            }
            assert!(begun.elapsed().as_secs() < 30, "not told");
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(why.as_deref(), Some(GIVEN_UP));
    }

    /// Where nobody went on without it, its battle does.
    #[test]
    fn a_host_that_was_not_given_up_fights_on() {
        let (mut turns, _) = woken_in_a_battle();
        for _ in 0..moo3_net::PHASES {
            turns.battle_step(BattleStep::Done);
        }
        let after = turns.wait().unwrap().unwrap().0;
        assert_eq!(after.turn, battle_game().turn + 1);
    }

    /// A player whose empire falls as the turn ends fights its battles first,
    /// with everyone else; then they leave, and the game goes on.
    #[test]
    fn a_player_who_falls_fights_the_turns_battles_first() {
        let start = battle_game();
        let [a, b] = [1, 2].map(|i| start.empires[i].id);
        // Whatever an empire falls by, the turn finds it at its end. One that
        // resigns needs no planets for it.
        let mut turns = battle_turns_with(&start, [None, Some(Command::Resign)]);
        for t in &turns {
            let shown = first_shown(t);
            // The turn as it now stands ends their game, and is not over.
            assert!(shown.1.victory.deaths.iter().any(|d| d.empire == b));
            assert!(!shown.2.schedule.is_empty());
        }
        for _ in 0..moo3_net::PHASES {
            for t in &turns {
                t.battle_step(BattleStep::Done);
            }
            for t in &turns {
                until(t, &mut None, |n| *n == BattleNews::PhaseOver);
            }
        }
        let [host, guest] = turns.each_mut().map(|t| t.wait().unwrap().unwrap());
        assert_eq!(host.0.state_hash(), guest.0.state_hash());
        let died = |s: &GameState| s.victory.deaths.iter().filter(|d| d.empire == b).count();
        assert_eq!([&host.0, &guest.0].map(died), [1, 1]);
        // They leave at once; the one left plays on.
        let [mut ann, bo] = turns;
        drop(bo);
        let mine = CommandBuffer::new(Issuer::Empire(a), host.0.turn);
        ann.end_turn(host.0.clone(), mine);
        let next = ann.wait().unwrap().unwrap().0;
        assert_eq!(next.turn, host.0.turn + 1);
        assert_eq!(died(&next), 1);
    }

    /// The orders of `empire` in `state`'s turn, giving up for good or not.
    fn orders_of(empire: u8, state: &GameState, resigns: bool) -> CommandBuffer {
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(empire.into())), state.turn);
        if resigns {
            b.push(Command::Resign);
        }
        b
    }

    /// Why the lobby of `t` ended.
    fn why_failed(t: &LobbyTask) -> String {
        match wait_for(t, |e| matches!(e, LobbyEvent::Failed(_))) {
            LobbyEvent::Failed(why) => why,
            _ => unreachable!(),
        }
    }

    /// The host quits while a guest chooses a race, or before: the guest reads
    /// the original's words and what happened, not what the system said.
    #[test]
    fn a_host_that_quits_the_lobby_is_told_in_plain_words() {
        for choosing in [false, true] {
            let listener = own_port();
            let at = listener.local_addr().unwrap().to_string();
            let host = host_lobby(
                listener,
                versions(),
                settings_of(20),
                5,
                named("Ann"),
                None,
                None,
            );
            let guest = join_lobby(at, versions(), "Bo".into());
            wait_for(&host, |e| matches!(e, LobbyEvent::Seats(s) if s.len() == 2));
            if choosing {
                host.order(LobbyOrder::Launch);
                wait_for(&guest, |e| matches!(e, LobbyEvent::ChooseRace));
            }
            drop(host);
            assert_eq!(
                why_failed(&guest),
                "Network connection lost. The host has left the game or cannot be reached."
            );
        }
    }

    /// Joins that fail, over real sockets.
    #[test]
    fn a_join_that_fails_says_what_to_do() {
        let join = |at: &str, v| why_failed(&join_lobby(at.to_owned(), v, "Bo".into()));
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        assert_eq!(join("", versions()), "Type an address first.");
        // Another program is there, which hangs up or talks of other things.
        let other = thread::spawn(move || {
            drop(listener.accept().unwrap());
            let (mut s, _) = listener.accept().unwrap();
            let _ = std::io::Write::write_all(&mut s, b"HTTP/1.1 400 Bad Request\r\n\r\n");
            // Until the caller has gone.
            let _ = std::io::copy(&mut s, &mut std::io::sink());
        });
        let said = join(&at, versions());
        assert!(said.contains("broke off the connection"), "{said}");
        let said = join(&at, versions());
        assert!(said.contains("is not this game"), "{said}");
        other.join().unwrap();
        // Nobody is there now.
        let said = join(&at, versions());
        assert!(
            said.starts_with(&format!("No game is open at {at}.")),
            "{said}"
        );
        // Another version, and other rules; the host hears of it too.
        let listener = own_port();
        let at = listener.local_addr().unwrap().to_string();
        let host = host_lobby(
            listener,
            versions(),
            settings_of(20),
            5,
            named("Ann"),
            None,
            None,
        );
        let mut older = versions();
        older.protocol -= 1;
        let mut modded = versions();
        modded.data = [0; 32];
        for (v, guest, hosts) in [
            (
                older,
                "Version Mismatch: the host has a newer",
                "is an older version",
            ),
            (
                modded,
                "The host plays with other rule files.",
                "other rule files than",
            ),
        ] {
            let said = join(&at, v);
            assert!(said.starts_with(guest), "{said}");
            wait_for(&host, |e| {
                matches!(e, LobbyEvent::Line(l)
                    if l.starts_with("A player could not join: ") && l.contains(hosts))
            });
        }
    }

    /// Why whoever asks at `at` as `name` is not let in. They are not told first
    /// that they have joined.
    fn turned_away(at: &JoinAt, name: &str) -> String {
        let at = match at {
            JoinAt::Address(a) => JoinAt::Address(a.clone()),
            JoinAt::Room(r) => JoinAt::Room(r.clone()),
        };
        let asks = join_lobby(at, versions(), name.into());
        match wait_for(&asks, |e| {
            assert_eq!(line(e), None);
            matches!(e, LobbyEvent::Failed(_) | LobbyEvent::Started(_))
        }) {
            LobbyEvent::Failed(why) => why,
            _ => panic!("{name} was let in"),
        }
    }

    /// A game of Ann, Bo and Cy, on whose first turn those of `falls` lose
    /// their empires. Nobody closes a window: what each plays with stays.
    fn three_with_fallen(falls: [bool; 3]) -> (Vec<u8>, Vec<NetTurns>, Vec<GameState>, JoinAt) {
        let listener = own_port();
        let addr = listener.local_addr().unwrap().to_string();
        let (players, later) = three_start(listener.into(), |_| JoinAt::Address(addr));
        let empires: Vec<u8> = players.iter().map(|j| j.empire).collect();
        let states: Vec<GameState> = players.iter().map(|j| build(&j.start)).collect();
        let mut turns: Vec<NetTurns> = players
            .into_iter()
            .zip(&states)
            .map(|(j, s)| {
                let mut next = Successor::new(&j, versions());
                next.listed_at = None;
                let guest = matches!(j.role, Role::Guest(_));
                NetTurns::spawn_with(j.role, j.empire, s, j.door, guest.then_some(next))
            })
            .collect();
        for (i, t) in turns.iter_mut().enumerate() {
            t.end_turn(
                states[i].clone(),
                orders_of(empires[i], &states[i], falls[i]),
            );
        }
        let states: Vec<GameState> = turns
            .iter_mut()
            .map(|t| t.wait().unwrap().unwrap().0)
            .collect();
        for (e, f) in empires.iter().zip(falls) {
            assert!(states.iter().all(|s| fallen(s, *e) == f));
        }
        (empires, turns, states, later)
    }

    /// The living play a turn, which waits for none of the fallen.
    fn the_living_play(
        falls: [bool; 3],
        empires: &[u8],
        turns: &mut [NetTurns],
        states: &mut [GameState],
    ) {
        let living: Vec<usize> = (0..3).filter(|&i| !falls[i]).collect();
        for &i in &living {
            turns[i].end_turn(states[i].clone(), orders_of(empires[i], &states[i], false));
        }
        for &i in &living {
            states[i] = turns[i].wait().unwrap().unwrap().0;
            assert_eq!(states[i].state_hash(), states[living[0]].state_hash());
            for (e, f) in empires.iter().zip(falls) {
                let theirs = states[i].empire(EmpireId((*e).into())).unwrap();
                let who = if f { Controller::Ai } else { Controller::Human };
                assert_eq!(theirs.controller, who, "empire {e}");
            }
        }
    }

    /// A guest's empire falls: the others do not wait for them, though their
    /// window still has the game, and they cannot come back to it.
    #[test]
    fn a_fallen_guest_holds_nobody_up() {
        let falls = [false, true, false];
        let (empires, mut turns, mut states, at) = three_with_fallen(falls);
        for _ in 0..2 {
            the_living_play(falls, &empires, &mut turns, &mut states);
        }
        let name = states[0].empires[usize::from(empires[1])].name.clone();
        let why = turned_away(&at, &name);
        assert!(
            why.contains(name.trim()) && why.contains("has fallen"),
            "{why}"
        );
        // Nor do they get another's place, who may come back to it.
        drop(turns.pop());
        states[0] = {
            thread::sleep(Duration::from_millis(200));
            turns[0].end_turn(states[0].clone(), orders_of(empires[0], &states[0], false));
            turns[0].wait().unwrap().unwrap().0
        };
        let theirs = states[0].empires[usize::from(empires[2])].name.clone();
        let why = turned_away(&at, "Somebody");
        assert!(why.contains(theirs.trim()), "{why}");
        assert!(turned_away(&at, &name).contains("has fallen"));
        let JoinAt::Address(at) = at else {
            unreachable!()
        };
        let back = started(&join_lobby(at, versions(), theirs));
        assert_eq!(back.empire, empires[2]);
    }

    /// The host's empire falls: another hosts at once, also where the next in
    /// line fell too, and turns both away.
    #[test]
    fn a_fallen_host_holds_nobody_up() {
        for falls in [[true, false, false], [true, true, false]] {
            let (empires, mut turns, mut states, at) = three_with_fallen(falls);
            let begun = Instant::now();
            for _ in 0..2 {
                the_living_play(falls, &empires, &mut turns, &mut states);
            }
            assert!(begun.elapsed() < TAKE_OVER, "{:?}", begun.elapsed());
            // No connection was lost, and nobody is left to join the one who
            // plays on alone.
            let news = turns[2].news();
            let next = empires[if falls[1] { 2 } else { 1 }];
            assert!(news.contains(&News::Hosts { empire: next }), "{news:?}");
            let lost = |n: &News| matches!(n, News::Alone { .. } | News::Open);
            assert!(!news.iter().any(lost), "{news:?}");
            for (i, _) in falls.iter().enumerate().filter(|f| *f.1) {
                let name = states[2].empires[usize::from(empires[i])].name.clone();
                let why = turned_away(&at, &name);
                assert!(why.contains("has fallen"), "{why}");
            }
        }
    }

    /// A game is listed with its living players alone.
    #[test]
    fn a_fallen_player_is_not_counted_in_the_list() {
        let mut state = two_people();
        let people = vec![(0, 1, String::new()), (1, 2, String::new())];
        let start = StartGame {
            game: String::new(),
            settings: settings_of(20),
            seed: 1,
            empires: Vec::new(),
            people,
        };
        assert_eq!(fallen_people(&start, &state), 0);
        state.advance(&[orders_of(2, &state, true)]);
        assert_eq!(fallen_people(&start, &state), 1);
        let joined = Joined {
            start,
            build: [0; 32],
            turns: Vec::new(),
            original: None,
            waiting: None,
            notes: Vec::new(),
            stored: None,
            empire: 1,
            away: Vec::new(),
            role: Role::Host(Vec::new()),
            door: None,
            room: None,
        };
        let next = Successor::new(&joined, versions());
        assert_eq!(next.others_playing(&state, 1), [0u8; 0]);
    }

    /// A saved game with a fallen player goes on with the others: here with
    /// one alone, who waits for nobody.
    #[test]
    fn a_saved_game_goes_on_without_the_fallen() {
        let settings = settings_of(20);
        let person = |name: &str, race| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: Controller::Human,
            start: Default::default(),
            race,
            banner: Default::default(),
            picks: None,
        };
        let start = StartGame {
            game: String::new(),
            settings: settings.clone(),
            seed: 9,
            empires: vec![person("P0", 0), person("P1", 1)],
            people: vec![(0, 1, String::new()), (1, 2, String::new())],
        };
        let mut save = SaveGame::new([0; 32], [0; 32], start.clone());
        let mut state = build(&start);
        for resigns in [false, true] {
            let orders = [orders_of(1, &state, resigns), orders_of(2, &state, false)];
            let report = state.advance(&orders);
            save.record(&orders, report.hash.full);
        }
        // The fallen player's own save.
        save.waiting = Some(orders_of(1, &state, false));
        let play = |s: &SaveGame| s.replay_to_last(build).map_err(|e| e.to_string());
        let read = save.clone();
        let listener = own_port();
        let at = JoinAt::Address(listener.local_addr().unwrap().to_string());
        let host = host_lobby(
            listener,
            versions(),
            settings,
            1,
            named("Di"),
            None,
            Some(Box::new(move || only_the_living(read, play))),
        );
        wait_for(&host, |e| matches!(e, LobbyEvent::Seats(s) if s.len() == 1));
        assert_eq!(turned_away(&at, "P0"), "The game is full.");
        host.order(LobbyOrder::Launch);
        let me = started(&host);
        assert_eq!((me.empire, me.start.people.len()), (2, 1));
        assert!(me.stored.is_some() && me.waiting.is_none());
        let mut turns = NetTurns::spawn(me.role, 2, &state, me.door);
        turns.end_turn(state.clone(), orders_of(2, &state, false));
        assert_eq!(turns.wait().unwrap().unwrap().0.turn, state.turn + 1);
        // With nobody left there is no game to go on with.
        save.start.people.pop();
        assert!(only_the_living(save, play).is_err());
    }

    /// A ground battle between two people: nobody hears how it ends before
    /// both have committed, and each side's orders count once.
    #[test]
    fn a_ground_battle_waits_for_both_players() {
        use moo3_net::Landing;
        use moo3_sim::ground::unit;
        use moo3_sim::ground::{place_force, GroundForce, Trooper, UnitRows};
        let Some(mut start) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (a, b) = (start.empires[1].id, start.empires[2].id);
        start.empires[1].controller = Controller::Human;
        start.empires[2].controller = Controller::Human;
        // A game of version 1.3, whose battles take the intensity ordered.
        start.edition = moo3_sim::Edition::V1_3;
        let star = start.empire(b).unwrap().home.unwrap();
        let system = start.galaxy.systems[star.0 as usize].as_mut().unwrap();
        let theirs = |p: &&mut moo3_sim::system::Planet| p.owner == Some(b);
        let planet = system.planets.iter_mut().find(theirs).unwrap();
        let orbit = planet.orbit;
        let soldier = Trooper {
            rows: UnitRows {
                level: 1,
                kind: unit::INFANTRY,
                race_trait: 3,
                species: 0,
            },
            experience: 0,
            wounds: 0,
            regroup: 0,
        };
        // As many on either side, so that the battle lasts all its rounds.
        for empire in [b, a] {
            let force = GroundForce {
                empire,
                units: vec![soldier; 20],
                breaking: false,
                kind: 0,
                formed: None,
                fought: false,
                name: String::new(),
            };
            place_force(planet, star, force, &mut start.ground);
        }
        let at = Landing { star, orbit };
        let mut turns = battle_turns(&start);
        let mut seen = turns.each_ref().map(|t| Some(first_shown(t)));
        let mut none = None;
        for _ in 1..moo3_net::PHASES {
            for t in &turns {
                t.battle_step(BattleStep::Done);
            }
            for t in &turns {
                until(t, &mut none, |n| *n == BattleNews::PhaseOver);
            }
        }
        // The defender leaves theirs to the computer; the attacker is still
        // at the settings.
        turns[1].battle_step(BattleStep::CommitGround(at));
        let theirs = BattleNews::GroundCommitted(at, b.0 as u8);
        until(&turns[1], &mut seen[1], |n| {
            assert_ne!(*n, BattleNews::GroundOver(at));
            *n == theirs
        });
        let record = |f: &Option<Fought>| {
            let ground = &f.as_ref().unwrap().2.ground;
            ground.iter().find(|g| Landing::of(g) == at).cloned()
        };
        let plan = |f: &Option<Fought>| record(f).unwrap().plans[0];
        // One that leaves the intensity open and that infantry can make, and
        // how the battle goes by it at either.
        let limits = &start.races.as_ref().unwrap().ground.plan_limits;
        let open = (2..=22).filter(|&p| {
            limits[p].intensity == moo3_data::rules::ground::Intensity::Either
                && !limits[p].vertical
        });
        let drawn = plan(&seen[0]);
        let other = open.into_iter().find(|&p| p != drawn).unwrap();
        let alone = |high| {
            let mut s = start.clone();
            let mut mine = CommandBuffer::new(Issuer::Empire(a), s.turn);
            mine.push(Command::GroundPlan {
                star,
                orbit,
                plan: other as u8,
            });
            mine.push(Command::GroundIntensity { star, orbit, high });
            let report = s.advance(&[mine]);
            report.ground.into_iter().find(|g| Landing::of(g) == at)
        };
        let [low, high] = [false, true].map(alone);
        assert!(low.is_some() && low != high);
        let order = |plan: usize| Command::GroundPlan {
            star,
            orbit,
            plan: plan as u8,
        };
        let intensity = |high| Command::GroundIntensity { star, orbit, high };
        turns[0].battle(vec![order(other), intensity(true)]);
        turns[0].battle_step(BattleStep::CommitGround(at));
        // Too late: they have committed.
        turns[0].battle(vec![order(drawn), intensity(false)]);
        for (t, last) in turns.iter().zip(&mut seen) {
            until(t, last, |n| *n == BattleNews::GroundOver(at));
            assert_eq!(plan(last), other);
            assert_eq!(record(last), high);
        }
        for t in &turns {
            t.battle_step(BattleStep::Done);
        }
        let results = turns.each_mut().map(|t| t.wait().unwrap().unwrap());
        assert_eq!(results[0].0.state_hash(), results[1].0.state_hash());
        let fought = results[0].1.ground.iter().find(|g| Landing::of(g) == at);
        assert_eq!(fought.unwrap().plans[0], other);
    }

    /// A player who leaves while the other waits for them to commit: the
    /// battle goes on without them.
    #[test]
    fn a_player_who_leaves_the_scheduler_holds_nobody_up() {
        use moo3_net::{Meeting, TakesPart};
        let start = battle_game();
        let [mut host, guest] = battle_turns(&start);
        let first = first_shown(&host);
        first_shown(&guest);
        let m = Meeting::of(&first.2.schedule[0]);
        host.battle_step(BattleStep::Commit(m, TakesPart::Watch));
        // Its thread ends with its window: nobody is there any more, and
        // it cedes.
        drop(guest);
        until(&host, &mut None, |n| matches!(n, BattleNews::Started(..)));
        for _ in 0..moo3_net::PHASES {
            host.battle_step(BattleStep::Done);
            until(&host, &mut None, |n| *n == BattleNews::PhaseOver);
        }
        assert!(host.wait().unwrap().is_ok());
    }

    /// After LAUNCH: who comes, goes or falls silent while races are chosen must
    /// not hold up the others' start.
    mod race_choice {
        use super::*;

        fn race(choice: u8) -> LobbyOrder {
            LobbyOrder::Race {
                choice,
                name: String::new(),
                banner: Default::default(),
                picks: None,
            }
        }

        fn start_game(host: &LobbyTask) {
            host.order(LobbyOrder::Start {
                settings: settings_of(20),
                computers: 1,
                races: Vec::new(),
                senate: Vec::new(),
            });
        }

        /// Ann has launched her new game, and the guests G1 and on choose.
        fn launched(people: u8) -> (LobbyTask, Vec<LobbyTask>, JoinAt) {
            let (host, guests, at) = full_lobby(people, None);
            host.order(LobbyOrder::Launch);
            for t in std::iter::once(&host).chain(&guests) {
                wait_for(t, |e| matches!(e, LobbyEvent::ChooseRace));
            }
            (host, guests, at)
        }

        fn address(at: &JoinAt) -> String {
            match at {
                JoinAt::Address(a) => a.clone(),
                JoinAt::Room(_) => unreachable!(),
            }
        }

        /// The game starts for `host` and `guests` and nobody else.
        fn starts(host: &LobbyTask, guests: &[LobbyTask]) -> Vec<Joined> {
            let players: Vec<Joined> = std::iter::once(host).chain(guests).map(started).collect();
            assert_eq!(players[0].start.people.len(), players.len());
            assert!(players.iter().all(|p| p.start == players[0].start));
            players
        }

        /// The host plays a turn, and the game goes on.
        fn plays_on(players: Vec<Joined>) {
            let state = build(&players[0].start);
            let mut turns: Vec<_> = players
                .into_iter()
                .map(|j| (j.empire, NetTurns::spawn(j.role, j.empire, &state, j.door)))
                .collect();
            for (me, t) in &mut turns {
                t.end_turn(state.clone(), orders_of(*me, &state, false));
            }
            for (_, t) in &mut turns {
                assert_eq!(t.wait().unwrap().unwrap().0.turn, state.turn + 1);
            }
        }

        const TOO_LATE: &str = "The host has already launched this game. Nobody new can join it.";

        /// The original's LAUNCH ends its lobby (`0x4a88d0`, state 6), and who
        /// comes later is not waited for. Here they are also told.
        #[test]
        fn who_comes_after_launch_is_refused_and_not_waited_for() {
            let (host, guests, at) = launched(2);
            assert_eq!(turned_away(&at, "Zed"), TOO_LATE);
            let said = "Zed could not join: the players are already choosing their races.";
            wait_for(&host, |e| line(e) == Some(said));
            wait_for(&guests[0], |e| line(e) == Some(said));
            guests[0].order(race(2));
            host.order(race(1));
            start_game(&host);
            plays_on(starts(&host, &guests));
        }

        /// Just coming in as the game starts.
        #[test]
        fn who_comes_in_as_the_game_starts_is_told() {
            let (host, guests, at) = launched(2);
            let mut zed = Connection::connect(address(&at)).unwrap();
            // The host hears them from here on.
            thread::sleep(LOBBY_TICK * 8);
            guests[0].order(race(2));
            host.order(race(1));
            start_game(&host);
            let players = starts(&host, &guests);
            match zed.hello(&versions(), "Zed") {
                Err(NetError::Refused(why)) => assert_eq!(net_words::refusal(&why), TOO_LATE),
                other => panic!("{other:?}"),
            }
            plays_on(players);
        }

        /// Leaving, by CANCEL or by closing the window, drops the lobby.
        #[test]
        fn who_leaves_while_choosing_is_not_waited_for() {
            for chosen in [false, true] {
                let (host, mut guests, _) = launched(3);
                guests[0].order(race(2));
                host.order(race(1));
                let leaves = guests.pop().unwrap();
                if chosen {
                    leaves.order(race(3));
                    wait_for(&host, |e| line(e) == Some("G2 chose a race."));
                    drop(leaves);
                    wait_for(&host, |e| line(e) == Some("G2 left."));
                    start_game(&host);
                } else {
                    start_game(&host);
                    wait_for(&host, |e| {
                        line(e) == Some("Waiting for the other players to choose their races.")
                    });
                    drop(leaves);
                }
                plays_on(starts(&host, &guests));
            }
        }

        /// Everybody left: the host plays with the computers.
        #[test]
        fn a_host_left_alone_while_choosing_starts() {
            let (host, guests, _) = launched(2);
            host.order(race(1));
            start_game(&host);
            drop(guests);
            plays_on(starts(&host, &[]));
        }

        /// A computer or a network that is gone says nothing any more, not
        /// even that it is.
        #[test]
        fn who_falls_silent_is_not_waited_for() {
            let (host, guests, at) = full_lobby(2, None);
            let mut silent = Connection::connect(address(&at)).unwrap();
            silent.hello(&versions(), "Sy").unwrap();
            wait_for(&host, |e| line(e) == Some("Sy joined."));
            silent.send(&Message::Heartbeat { seq: 1 }).unwrap();
            host.order(LobbyOrder::Launch);
            for t in [&host, &guests[0]] {
                wait_for(t, |e| matches!(e, LobbyEvent::ChooseRace));
            }
            host.order(race(1));
            start_game(&host);
            // Longer than a silent one is waited for: G1 is there and takes long.
            wait_for(&host, |e| line(e) == Some("Sy left."));
            thread::sleep(Duration::from_secs(3));
            guests[0].order(race(2));
            plays_on(starts(&host, &guests));
            drop(silent);
        }

        /// Somebody at the door who says nothing.
        #[test]
        fn a_silent_caller_holds_nobody_up() {
            let (host, guests, at) = launched(2);
            let callers: Vec<_> = (0..3)
                .map(|_| TcpStream::connect(address(&at)).unwrap())
                .collect();
            thread::sleep(LOBBY_TICK * 8);
            let asked = Instant::now();
            guests[0].order(race(2));
            host.order(race(1));
            start_game(&host);
            starts(&host, &guests);
            assert!(asked.elapsed() < moo3_net::conn::HELLO_TIMEOUT / 2);
            drop(callers);
        }

        /// Lost in the moment the start is sent: the others have it already.
        #[test]
        fn who_is_lost_as_the_start_is_sent_does_not_end_the_game() {
            let (host, mut guests, _) = launched(3);
            guests[0].order(race(2));
            guests[1].order(race(3));
            host.order(race(1));
            start_game(&host);
            let mut players = starts(&host, &guests);
            guests.clear();
            let start = players[0].start.clone();
            let listener = own_port();
            let pair = || {
                let there = Connection::connect(listener.local_addr().unwrap()).unwrap();
                let here = Connection::from_stream(listener.accept().unwrap().0).unwrap();
                (here, there)
            };
            let (mut lost, gone) = pair();
            // With something unread the connection breaks off at once.
            lost.send(&Message::ChooseRace).unwrap();
            thread::sleep(Duration::from_millis(200));
            drop(gone);
            thread::sleep(Duration::from_millis(200));
            assert!(lost.send(&Message::ChooseRace).is_err(), "it is lost");
            let (there, stays) = pair();
            let clients: Vec<u8> = start.people.iter().map(|p| p.0).collect();
            let seated = vec![
                (lost, clients[1], "G1".to_owned()),
                (there, clients[2], "G2".to_owned()),
            ];
            let seats = seat_guests(seated, &start, |_| Message::StartGame(start.clone()));
            let mut g2 = players.pop().unwrap();
            let g1 = players.pop().unwrap();
            let mut ann = players.pop().unwrap();
            drop(g1);
            ann.role = Role::Host(seats.unwrap());
            let mut stays = stays;
            assert!(matches!(stays.recv(), Ok(Message::StartGame(_))));
            g2.role = Role::guest(stays);
            plays_on(vec![ann, g2]);
        }

        /// Until `t`'s lobby ends: why.
        fn ends(t: &LobbyTask) -> String {
            let start = Instant::now();
            loop {
                let failed = t.poll().into_iter().find_map(|e| match e {
                    LobbyEvent::Failed(why) => Some(why),
                    _ => None,
                });
                if let Some(why) = failed {
                    return why;
                }
                assert!(start.elapsed().as_secs() < 60, "timed out");
                thread::sleep(LOBBY_TICK);
            }
        }

        /// The host's computer or network is gone without a word.
        #[test]
        fn a_guest_does_not_wait_for_a_silent_host() {
            let mut host = Host::bind("127.0.0.1:0", versions()).unwrap();
            let at = host.local_addr().unwrap().to_string();
            let silence = Duration::from_secs(3);
            let guest = join_lobby_within(at, versions(), "Bo".into(), silence);
            let (mut conn, _, _) = host.accept().unwrap();
            let text = "Bo joined.".to_owned();
            let to = Recipients::All;
            conn.send(&Message::Chat { to, text }).unwrap();
            conn.send(&Message::ChooseRace).unwrap();
            wait_for(&guest, |e| matches!(e, LobbyEvent::ChooseRace));
            // It is waited for as long as it says that it is there.
            for seq in 0..10 {
                conn.send(&Message::Heartbeat { seq }).unwrap();
                thread::sleep(silence / 6);
                assert!(guest.poll().is_empty());
            }
            let why = ends(&guest);
            assert!(why.contains("cannot be reached"), "{why}");
        }

        #[test]
        fn the_guests_hear_that_the_host_left() {
            let (host, guests, _) = launched(3);
            guests[0].order(race(2));
            drop(host);
            for g in &guests {
                let why = ends(g);
                assert!(why.contains("The host has left the game"), "{why}");
            }
        }
    }
}
