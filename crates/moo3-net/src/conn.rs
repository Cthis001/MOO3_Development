//! TCP connections and the handshake. Star topology: clients talk only to
//! the host. Every socket has `TCP_NODELAY` set, since turns are made of
//! many small messages.

use crate::frame;
use crate::message::{Digest, Message};
use crate::session::{DROP_AFTER, HEARTBEAT_EVERY};
use crate::turn::HOST_QUIET;
use crate::wait::{readable, writable, Timed};
use crate::wire::WireError;
use std::fmt;
use std::io::{self, Read};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError, Weak};
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug)]
pub enum NetError {
    Io(io::Error),
    Wire(WireError),
    /// A frame that is not a frame (length below the type's two bytes).
    Malformed(String),
    TooLarge {
        kind: u16,
        len: usize,
    },
    /// The other side refused the handshake, or we refused it.
    Refused(String),
    /// A message that does not belong at this point.
    Unexpected(Box<Message>),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Io(e) => write!(f, "connection: {e}"),
            NetError::Wire(e) => write!(f, "bad message: {e}"),
            NetError::Malformed(m) => write!(f, "bad frame: {m}"),
            NetError::TooLarge { kind, len } => {
                write!(f, "message type {kind} of {len} bytes is too large")
            }
            NetError::Refused(r) => write!(f, "refused: {r}"),
            NetError::Unexpected(m) => write!(f, "unexpected message {m:?}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<io::Error> for NetError {
    fn from(e: io::Error) -> Self {
        NetError::Io(e)
    }
}

impl From<WireError> for NetError {
    fn from(e: WireError) -> Self {
        NetError::Wire(e)
    }
}

/// What both ends must share to play together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versions {
    /// Wire format, [`crate::PROTOCOL`].
    pub protocol: u16,
    /// [`crate::build_id`] of this build.
    pub build: Digest,
    /// [`crate::data_id`] of the rule files read from the install.
    pub data: Digest,
}

impl Versions {
    /// Why `other` cannot play with us, if it cannot.
    pub fn mismatch(&self, other: &Versions) -> Option<String> {
        if self.protocol != other.protocol {
            Some(format!(
                "protocol {} here, {} there",
                self.protocol, other.protocol
            ))
        } else if self.build != other.build {
            Some("the game builds differ".into())
        } else if self.data != other.data {
            Some("the game's rule files differ".into())
        } else {
            None
        }
    }
}

/// One TCP connection carrying framed messages.
#[derive(Debug)]
pub struct Connection {
    line: Arc<Line>,
    /// How long `recv` waits.
    timeout: Option<Duration>,
    /// Ends the thread of [`stay_heard`](Self::stay_heard) when it goes.
    heard: Option<Sender<()>>,
    /// The empire whose player is at the other end, once the game is on.
    them: Option<u8>,
    /// Whether they have said goodbye ([`Farewell`]).
    left: Arc<AtomicBool>,
}

/// The socket, shared with the thread that says this machine is there.
#[derive(Debug)]
struct Line {
    stream: TcpStream,
    /// Held while a message is written, so that none lands inside another.
    writing: Mutex<()>,
    /// When the game last did something with the connection.
    used: Mutex<Instant>,
    away: Mutex<Away>,
    /// This machine's player says goodbye here, and closes it after.
    leaving: AtomicBool,
    /// This side has closed it ([`Connection::hang_up`]).
    hung_up: AtomicBool,
}

/// A machine that stood still (or heard nothing) this long and then finds the
/// connection lost may have been given up by the other side. Far less than
/// [`DROP_AFTER`]: a sleep can break a connection long before that, and all
/// that follows is a look for the others.
const GIVEN_UP: Duration = Duration::from_secs(11);
/// The other side still talks this long after a stop for which it gives this
/// machine up, at most: what it had said before, and a moment of its own.
const LAST_WORDS: Duration = Duration::from_secs(15);
/// How long after it went on again a machine finds out.
const FOUND_OUT: Duration = Duration::from_secs(60);

/// Whether this machine itself was away: asleep, or its game stopped.
#[derive(Debug, Clone, Copy)]
struct Away {
    /// When the thread that says this machine is there last went round, by
    /// both clocks: on some systems one stands still in a sleep. `None`
    /// before it starts.
    round: Option<(Instant, SystemTime)>,
    /// When the last long stop was over.
    back: Option<Instant>,
    /// When something last came from the other side.
    heard: Instant,
    /// How long the game had listened for the other side in vain when the
    /// thread last went round.
    in_vain: Duration,
    /// When the last stop was over for which the other side gives this
    /// machine up, if it was still heard before it.
    unanswered: Option<Instant>,
    /// What [`did_not_answer`](Self::did_not_answer) says, for tests.
    pretend: Option<bool>,
}

impl Away {
    fn new(now: Instant) -> Away {
        Away {
            round: None,
            back: None,
            heard: now,
            in_vain: Duration::ZERO,
            unanswered: None,
            pretend: None,
        }
    }

    /// The thread goes round at `now`, when the game has listened for the
    /// other side `in_vain` for that long.
    fn round(&mut self, now: Instant, clock: SystemTime, in_vain: Duration) {
        if let Some((then, at)) = self.round {
            let stood = now.saturating_duration_since(then);
            let slept = clock.duration_since(at).unwrap_or_default();
            let stop = stood.max(slept);
            if stop >= GIVEN_UP {
                self.back = Some(now);
            }
            if stop >= DROP_AFTER && self.in_vain < HOST_QUIET {
                self.unanswered = Some(now);
            }
        }
        self.round = Some((now, clock));
        self.in_vain = in_vain;
    }

    /// The thread may not have woken yet from a stop that is just over.
    fn woken(mut self, now: Instant, clock: SystemTime) -> Away {
        if self.round.is_some() {
            self.round(now, clock, self.in_vain);
        }
        self
    }

    /// When the last long stop was over, if there was one.
    fn back(self, now: Instant, clock: SystemTime) -> Option<Instant> {
        self.woken(now, clock).back
    }

    /// Whether the other side is lost because this machine did not answer
    /// it. Not for a stop shorter than the other side waits, nor for one that
    /// began when the other side was silent already, nor for one after which
    /// it went on talking.
    fn did_not_answer(self, now: Instant, clock: SystemTime) -> bool {
        self.pretend.unwrap_or_else(|| {
            self.woken(now, clock)
                .unanswered
                .is_some_and(|b| self.heard < b + LAST_WORDS)
        })
    }

    fn given_up(self, now: Instant, clock: SystemTime) -> bool {
        now.saturating_duration_since(self.heard) >= GIVEN_UP
            || self
                .back(now, clock)
                .is_some_and(|b| now.saturating_duration_since(b) < FOUND_OUT)
    }
}

/// Watches whether this machine stands still (asleep, or its game stopped)
/// for as long as others wait for a silent one, on a thread of its own until
/// it is dropped. A host asks it, whose connections go with its players.
#[derive(Debug)]
pub struct Awake {
    away: Arc<Mutex<Away>>,
    /// Ends the thread when it goes.
    _stop: Sender<()>,
}

impl Awake {
    pub fn watch() -> Awake {
        let mut away = Away::new(Instant::now());
        away.round(Instant::now(), SystemTime::now(), Duration::ZERO);
        let away = Arc::new(Mutex::new(away));
        let (stop, stopped) = channel::<()>();
        let watched = away.clone();
        let run = move || {
            while stopped.recv_timeout(HEARTBEAT_EVERY) == Err(RecvTimeoutError::Timeout) {
                hold(&watched).round(Instant::now(), SystemTime::now(), Duration::ZERO);
            }
        };
        let thread = std::thread::Builder::new().name("awake".into());
        if let Err(e) = thread.spawn(run) {
            eprintln!("network: cannot watch for a sleep: {e}");
            // Without the thread every look would seem a long stop.
            hold(&away).round = None;
        }
        Awake { away, _stop: stop }
    }

    /// A machine that never stands still, however busy it is, for tests.
    pub fn always() -> Awake {
        Awake {
            away: Arc::new(Mutex::new(Away::new(Instant::now()))),
            _stop: channel().0,
        }
    }

    /// A machine that has just gone on again, for tests.
    pub fn after_a_stop() -> Awake {
        let awake = Awake::always();
        hold(&awake.away).back = Some(Instant::now());
        awake
    }

    /// Whether this machine stood still and has gone on again only lately:
    /// a player lost now may have given it up.
    pub fn just_back(&self) -> bool {
        self.back()
            .is_some_and(|b| Instant::now().saturating_duration_since(b) < FOUND_OUT)
    }

    /// Whether a long stop ended after `then`.
    pub fn stood_still_since(&self, then: Instant) -> bool {
        self.back().is_some_and(|b| b >= then)
    }

    /// Any stop until now is dealt with, or nobody was there to notice it: it
    /// counts no more, also if the thread has yet to wake from it.
    pub fn settled(&self) {
        let mut away = hold(&self.away);
        away.back = None;
        if let Some(round) = &mut away.round {
            *round = (Instant::now(), SystemTime::now());
        }
    }

    fn back(&self) -> Option<Instant> {
        hold(&self.away).back(Instant::now(), SystemTime::now())
    }
}

/// A game that has not touched its connection for this long is stuck, not
/// busy: it no longer says it is there, and the others go on without it.
/// Playing a very long game again on loading takes a minute or two.
pub const STUCK_AFTER: Duration = Duration::from_secs(600);

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Line {
    fn touch(&self) {
        *hold(&self.used) = Instant::now();
    }

    /// The thread that says this machine is there goes round.
    fn round(&self) {
        let used = *hold(&self.used);
        let mut away = hold(&self.away);
        let in_vain = used.saturating_duration_since(away.heard);
        away.round(Instant::now(), SystemTime::now(), in_vain);
    }

    /// Say this machine is there. A message on its way says so too, so this
    /// never waits for one. `false` when the connection is gone.
    fn beat(&self, seq: u32) -> bool {
        let _writing = match self.writing.try_lock() {
            Ok(w) => w,
            Err(TryLockError::Poisoned(w)) => w.into_inner(),
            Err(TryLockError::WouldBlock) => return true,
        };
        // Writing to a machine that has closed can lose the goodbye it sent.
        if self.goodbye_waits().is_some() {
            return true;
        }
        frame::write(&mut &self.stream, &Message::Heartbeat { seq }).is_ok()
    }

    /// Who says goodbye ([`Farewell`]) in the last of what the game has yet to
    /// read, if that is one. Nothing is read by it.
    fn goodbye_waits(&self) -> Option<u8> {
        // Heartbeats of about half an hour.
        let mut waiting = [0; 1 << 14];
        if !readable(&self.stream, Duration::ZERO).unwrap_or(false) {
            return None;
        }
        let n = self.stream.peek(&mut waiting).unwrap_or(0);
        let mut bye = Vec::new();
        let said = frame::write(&mut bye, &Message::PlayerLeft { empire: 0 });
        bye.pop();
        let (empire, last) = waiting[..n].split_last()?;
        (said.is_ok() && last.ends_with(&bye)).then_some(*empire)
    }
}

/// How long a player who leaves waits at most to say goodbye, and for the other
/// side to have heard it.
const GOODBYE: Duration = Duration::from_secs(2);

/// Says goodbye on a player's connection from another thread than the game's
/// ([`Connection::farewell`]).
#[derive(Debug)]
pub struct Farewell {
    line: Weak<Line>,
    empire: u8,
}

impl Farewell {
    /// Tells the other side that this player leaves on purpose, and says
    /// nothing more. Returns once it has closed the connection, or after
    /// a few seconds: it may stand still. Said once, however often it is
    /// called.
    pub fn say(&self) {
        if let Some(line) = self.leaves() {
            self.say_on(&line);
        }
    }

    /// [`say`](Self::say) to several, all at once: one of them may stand still.
    /// All count as told before the first hears it, who may close at once: the
    /// others must not hear then that this one has gone ([`Connection::send`]).
    pub fn say_all(farewells: &[Farewell]) {
        let lines: Vec<_> = farewells
            .iter()
            .filter_map(|f| Some((f, f.leaves()?)))
            .collect();
        std::thread::scope(|s| {
            for (f, line) in lines {
                s.spawn(move || f.say_on(&line));
            }
        });
    }

    /// The connection to say it on, the first time.
    fn leaves(&self) -> Option<Arc<Line>> {
        let line = self.line.upgrade()?;
        (!line.leaving.swap(true, Ordering::SeqCst)).then_some(line)
    }

    fn say_on(&self, line: &Arc<Line>) {
        if !self.said_on(line) {
            let _ = line.stream.shutdown(std::net::Shutdown::Both);
            return;
        }
        // A program that ends with something unread breaks the connection off,
        // and the other side may then lose the goodbye. The game's thread
        // reads, or this one does once the game has let go of it.
        let until = Instant::now() + GOODBYE;
        while Instant::now() < until {
            match readable(&line.stream, Duration::from_millis(10)) {
                Ok(false) => {}
                Ok(true) if Arc::strong_count(line) == 1 => {
                    if !(&line.stream).read(&mut [0; 1 << 12]).is_ok_and(|n| n > 0) {
                        return;
                    }
                }
                Ok(true) if line.stream.peek(&mut [0]).is_ok_and(|n| n > 0) => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => return,
            }
        }
    }

    /// Writes the goodbye, as the last there is to say. `false` when it cannot
    /// be written.
    fn said_on(&self, line: &Line) -> bool {
        let until = Instant::now() + GOODBYE;
        let writing = loop {
            match line.writing.try_lock() {
                Ok(w) => break w,
                Err(TryLockError::Poisoned(w)) => break w.into_inner(),
                Err(TryLockError::WouldBlock) if Instant::now() >= until => return false,
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        // A machine that stands still may have stopped taking anything.
        if !writable(&line.stream, GOODBYE).unwrap_or(false) {
            return false;
        }
        let bye = Message::PlayerLeft {
            empire: self.empire,
        };
        let said = frame::write(&mut &line.stream, &bye);
        let _ = line.stream.shutdown(std::net::Shutdown::Write);
        drop(writing);
        said.is_ok()
    }
}

/// Whether a new connection leads to itself. When this machine calls a port
/// of its own where nobody listens, the system can happen to call from that
/// very port, and the call then answers itself: about 1 in 7,000 did on a
/// busy Windows PC.
pub fn met_itself(stream: &TcpStream) -> bool {
    matches!((stream.local_addr(), stream.peer_addr()), (Ok(me), Ok(there)) if me == there)
}

impl Connection {
    pub fn connect(addr: impl ToSocketAddrs) -> Result<Self, NetError> {
        let stream = TcpStream::connect(addr)?;
        if met_itself(&stream) {
            return Err(io::Error::from(io::ErrorKind::ConnectionRefused).into());
        }
        Self::from_stream(stream)
    }

    pub fn from_stream(stream: TcpStream) -> Result<Self, NetError> {
        stream.set_nodelay(true)?;
        Ok(Self {
            line: Arc::new(Line {
                stream,
                writing: Mutex::new(()),
                used: Mutex::new(Instant::now()),
                away: Mutex::new(Away::new(Instant::now())),
                leaving: AtomicBool::new(false),
                hung_up: AtomicBool::new(false),
            }),
            timeout: None,
            heard: None,
            them: None,
            left: Arc::default(),
        })
    }

    /// From now on, tell the other side every [`HEARTBEAT_EVERY`] that this
    /// machine is there, whatever the game is doing: a load or a long turn
    /// can take longer than the others wait for a silent machine. Until the
    /// connection is dropped, or the game is stuck ([`STUCK_AFTER`]).
    ///
    /// Only once the game has started: before, the other side may expect one
    /// message and no other.
    pub fn stay_heard(&mut self) {
        self.stay_heard_every(HEARTBEAT_EVERY);
    }

    /// [`stay_heard`](Self::stay_heard) at another pace. The first call counts.
    pub fn stay_heard_every(&mut self, every: Duration) {
        self.stay_heard_until(every, STUCK_AFTER);
    }

    fn stay_heard_until(&mut self, every: Duration, stuck: Duration) {
        if self.heard.is_some() {
            return;
        }
        let (stop, stopped) = channel::<()>();
        self.line.round();
        let line = Arc::downgrade(&self.line);
        let run = move || {
            let mut seq = 0u32;
            while stopped.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
                let Some(line) = line.upgrade() else {
                    return;
                };
                line.round();
                if hold(&line.used).elapsed() > stuck {
                    continue;
                }
                seq = seq.wrapping_add(1);
                if !line.beat(seq) {
                    // From here on a late round is no stop.
                    hold(&line.away).round = None;
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("still here".into());
        match thread.spawn(run) {
            Ok(_) => self.heard = Some(stop),
            Err(e) => eprintln!("network: cannot say this machine is there: {e}"),
        }
    }

    /// What says goodbye for `empire`'s player on this connection.
    pub fn farewell(&self, empire: u8) -> Farewell {
        Farewell {
            line: Arc::downgrade(&self.line),
            empire,
        }
    }

    /// The game is on, and `empire`'s player is at the other end: their goodbye
    /// ([`Farewell`]) ends the connection.
    pub fn plays_with(&mut self, empire: u8) {
        self.them = Some(empire);
    }

    /// Says, also once this connection is gone, whether the player at the other
    /// end left on purpose and was not just lost.
    pub fn goodbye(&self) -> Arc<AtomicBool> {
        self.left.clone()
    }

    pub fn peer(&self) -> Result<SocketAddr, NetError> {
        Ok(self.line.stream.peer_addr()?)
    }

    /// Closes the connection: the next look for a message finds it gone.
    pub fn hang_up(&self) {
        self.line.hung_up.store(true, Ordering::SeqCst);
        let _ = self.line.stream.shutdown(std::net::Shutdown::Both);
    }

    /// How long `recv` waits before failing; `None` waits forever.
    pub fn set_timeout(&mut self, t: Option<Duration>) {
        self.timeout = t;
    }

    /// Whether something has arrived to `recv`, waiting up to `wait`
    /// (at least a millisecond). Nothing is read, so a message is never
    /// cut in two by a timeout. A closed connection counts as ready, for
    /// `recv` to report it.
    pub fn ready(&self, wait: Duration) -> Result<bool, NetError> {
        self.line.touch();
        // The system may not tell this side of its own closing.
        if self.line.hung_up.load(Ordering::SeqCst) {
            return Err(io::Error::from(io::ErrorKind::ConnectionAborted).into());
        }
        let wait = wait.max(Duration::from_millis(1));
        Ok(readable(&self.line.stream, wait)?)
    }

    /// Sends `m`. Nothing is sent to a player whose goodbye waits to be read,
    /// as that could lose it: reading finds that they are gone.
    pub fn send(&mut self, m: &Message) -> Result<(), NetError> {
        self.line.touch();
        let _writing = hold(&self.line.writing);
        if self.them.is_some() && self.line.goodbye_waits() == self.them {
            return Ok(());
        }
        // Whoever goes while this machine leaves goes because of that, and plays
        // on with the others.
        let leaving = self.line.leaving.load(Ordering::SeqCst);
        if leaving && matches!(m, Message::PlayerLeft { .. }) {
            return Ok(());
        }
        frame::write(&mut &self.line.stream, m)
    }

    pub fn recv(&mut self) -> Result<Message, NetError> {
        self.line.touch();
        let m = frame::read(&mut Timed {
            stream: &self.line.stream,
            wait: self.timeout,
        })?;
        hold(&self.line.away).heard = Instant::now();
        if matches!(m, Message::PlayerLeft { empire } if Some(empire) == self.them) {
            self.left.store(true, Ordering::Relaxed);
            // They wait for this.
            let _ = self.line.stream.shutdown(std::net::Shutdown::Both);
            return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "left the game").into());
        }
        Ok(m)
    }

    /// For a connection that is lost: whether the other side may be there
    /// still and have given this machine up, because it stood still or
    /// nothing got through for as long as a host waits.
    pub fn given_up(&self) -> bool {
        hold(&self.line.away).given_up(Instant::now(), SystemTime::now())
    }

    /// For a connection that is lost: whether that is because this machine
    /// stood still for longer than the other side waits. `false` when the way
    /// between them was lost, also if this machine was slow beside that.
    pub fn did_not_answer(&self) -> bool {
        hold(&self.line.away).did_not_answer(Instant::now(), SystemTime::now())
    }

    /// What [`did_not_answer`](Self::did_not_answer) says from now on,
    /// however busy this machine is, for tests.
    pub fn pretend(&self, did_not_answer: bool) {
        hold(&self.line.away).pretend = Some(did_not_answer);
    }

    /// Client side of the handshake: send `Hello`, and get the client id
    /// from `Welcome`, or the host's reason from `Refused`.
    pub fn hello(&mut self, versions: &Versions, name: &str) -> Result<u8, NetError> {
        self.send(&Message::Hello {
            protocol: versions.protocol,
            build: versions.build,
            data: versions.data,
            name: name.to_owned(),
        })?;
        match self.recv()? {
            Message::Welcome { client } => Ok(client),
            Message::Refused { reason } => Err(NetError::Refused(reason)),
            other => Err(NetError::Unexpected(Box::new(other))),
        }
    }
}

impl Drop for Connection {
    /// The socket closes now, also when the thread that says this machine is
    /// there is just writing to it.
    fn drop(&mut self) {
        // Whoever says goodbye on it closes it.
        if self.heard.take().is_some() && !self.line.leaving.load(Ordering::SeqCst) {
            let _ = self.line.stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// How long a new connection has to say `Hello`.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// A client that has said `Hello` and waits for the host's answer
/// ([`Host::welcome`]).
#[derive(Debug)]
pub struct Caller {
    conn: Connection,
    theirs: Versions,
    name: String,
}

impl Caller {
    /// Hear what a new connection says first. Anything but `Hello` is
    /// answered with a refusal, which tells who only asks that a host is
    /// here.
    pub fn hear(mut conn: Connection) -> Result<Caller, NetError> {
        conn.set_timeout(Some(HELLO_TIMEOUT));
        match conn.recv()? {
            Message::Hello {
                protocol,
                build,
                data,
                name,
            } => Ok(Caller {
                conn,
                theirs: Versions {
                    protocol,
                    build,
                    data,
                },
                name,
            }),
            other => {
                let _ = conn.send(&Message::Refused {
                    reason: "expected Hello".into(),
                });
                Err(NetError::Unexpected(Box::new(other)))
            }
        }
    }

    /// Turns them away, saying why.
    pub fn refuse(mut self, reason: &str) {
        let _ = self.conn.send(&Message::Refused {
            reason: reason.into(),
        });
    }
}

/// The host's listening socket.
#[derive(Debug)]
pub struct Host {
    /// `None` for a host reached only through a relay (4.9).
    listener: Option<TcpListener>,
    versions: Versions,
    next_client: u8,
}

impl Host {
    /// What it compares with those who come.
    pub fn versions(&self) -> &Versions {
        &self.versions
    }

    pub fn bind(addr: impl ToSocketAddrs, versions: Versions) -> Result<Self, NetError> {
        Ok(Self {
            listener: Some(TcpListener::bind(addr)?),
            versions,
            next_client: 1,
        })
    }

    /// A host with no listening socket, whose clients arrive through a
    /// relay and are passed to [`admit`](Self::admit).
    pub fn unlistening(versions: Versions) -> Self {
        Self {
            listener: None,
            versions,
            next_client: 1,
        }
    }

    pub fn local_addr(&self) -> Result<SocketAddr, NetError> {
        match &self.listener {
            Some(l) => Ok(l.local_addr()?),
            None => Err(NetError::Io(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "this host has no listening socket",
            ))),
        }
    }

    /// Wait for a client and run the host side of the handshake. A client
    /// with another protocol, build or rule files is told why and
    /// refused; the error carries the same reason. Returns the connection,
    /// the client id given and the name the client sent.
    pub fn accept(&mut self) -> Result<(Connection, u8, String), NetError> {
        let listener = self.listener.as_ref().ok_or_else(|| {
            NetError::Io(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "this host has no listening socket",
            ))
        })?;
        let (stream, _) = listener.accept()?;
        self.admit(Connection::from_stream(stream)?)
    }

    /// Run the host side of the handshake on a connection that arrived
    /// another way (through a relay).
    pub fn admit(&mut self, conn: Connection) -> Result<(Connection, u8, String), NetError> {
        self.welcome(Caller::hear(conn)?)
    }

    /// The rest of the handshake with a client that has said `Hello`.
    pub fn welcome(&mut self, caller: Caller) -> Result<(Connection, u8, String), NetError> {
        let Caller {
            mut conn,
            theirs,
            name,
        } = caller;
        if let Some(reason) = self.versions.mismatch(&theirs) {
            let _ = conn.send(&Message::Refused {
                reason: reason.clone(),
            });
            return Err(NetError::Refused(reason));
        }
        let client = self.next_client;
        self.next_client = self.next_client.wrapping_add(1).max(1);
        conn.send(&Message::Welcome { client })?;
        conn.set_timeout(None);
        Ok((conn, client, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Connection, Connection) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = Connection::connect(l.local_addr().unwrap()).unwrap();
        (a, Connection::from_stream(l.accept().unwrap().0).unwrap())
    }

    /// A goodbye that waits is still read when this side writes first, with the
    /// other machine's program gone: writing to it could lose it.
    #[test]
    fn a_goodbye_outlasts_what_is_sent_after_it() {
        let (mut a, b) = pair();
        a.plays_with(1);
        let bye = b.farewell(1);
        // The game lets go of it while the goodbye is on its way.
        let gone = std::thread::spawn(move || bye.say());
        assert!(a.ready(Duration::from_secs(60)).unwrap());
        drop(b);
        gone.join().unwrap();
        for seq in 0..3 {
            a.send(&Message::Heartbeat { seq }).unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(a.recv().is_err());
        assert!(a.goodbye().load(Ordering::Relaxed));
    }

    /// A host leaves, and one of its players closes before the other has heard the
    /// goodbye: the other does not hear that the first one has left the game.
    #[test]
    fn who_leaves_says_of_nobody_else_that_they_have_gone() {
        let (mut a, mut host) = pair();
        a.plays_with(1);
        let bye = host.farewell(1);
        let line = bye.leaves().unwrap();
        host.send(&Message::PlayerLeft { empire: 3 }).unwrap();
        let said = std::thread::spawn(move || bye.say_on(&line));
        assert!(a.recv().is_err());
        assert!(a.goodbye().load(Ordering::Relaxed));
        said.join().unwrap();
    }

    /// A game stuck for good is no longer spoken for, and is again once it
    /// goes on.
    #[test]
    fn a_stuck_game_goes_quiet() {
        let (mut a, mut b) = pair();
        let long = Duration::from_secs(60);
        a.stay_heard_until(Duration::from_millis(5), Duration::from_millis(200));
        // A game that goes on is heard, however late a busy machine lets the
        // thread speak.
        let goes_on = |a: &Connection, b: &Connection| {
            let begun = Instant::now();
            while !b.ready(Duration::from_millis(20)).unwrap() {
                assert!(begun.elapsed() < long, "nothing heard");
                a.ready(Duration::ZERO).unwrap();
            }
        };
        goes_on(&a, &b);
        // Nobody touches `a`: the words stop.
        let begun = Instant::now();
        while b.ready(Duration::from_secs(1)).unwrap() {
            assert!(matches!(b.recv().unwrap(), Message::Heartbeat { .. }));
            assert!(begun.elapsed() < long, "still heard");
        }
        goes_on(&a, &b);
    }

    #[test]
    fn a_machine_that_stood_still_knows_it_may_be_given_up() {
        let (now, clock) = (Instant::now(), SystemTime::now());
        let at = |s: u64| (now + Duration::from_secs(s), clock + Duration::from_secs(s));
        let mut away = Away::new(now);
        for s in [0, 2, 4] {
            away.round(at(s).0, at(s).1, Duration::ZERO);
        }
        away.heard = at(4).0;
        assert!(!away.given_up(at(6).0, at(6).1), "a host that goes at once");
        // Asleep to 40, and what the host had said before is read first.
        let mut woken = away;
        woken.heard = at(40).0;
        assert!(
            woken.given_up(at(40).0, at(40).1),
            "before the thread wakes"
        );
        woken.round(at(40).0, at(40).1, Duration::ZERO);
        woken.round(at(42).0, at(42).1, Duration::ZERO);
        woken.heard = at(42).0;
        assert!(woken.given_up(at(43).0, at(43).1));
        woken.round(
            at(101).0 - Duration::from_secs(50),
            at(51).1,
            Duration::ZERO,
        );
        woken.heard = at(101).0;
        let mut later = woken;
        later.round = Some(at(101));
        assert!(!later.given_up(at(101).0, at(101).1), "long ago");
        // One clock alone tells of a sleep too.
        let mut slept = away;
        slept.round(at(5).0, at(30).1, Duration::ZERO);
        assert!(slept.given_up(at(5).0, at(30).1));
        assert_eq!(slept.back(at(6).0, at(31).1), Some(at(5).0));
        assert_eq!(away.back(at(6).0, at(6).1), None);
        // Nothing came through, though this machine went on.
        for s in (6..=20).step_by(2) {
            away.round(at(s).0, at(s).1, Duration::ZERO);
        }
        assert!(away.given_up(at(20).0, at(20).1));
    }

    /// A stop that is settled counts no more, whether the thread has noticed
    /// it or not; the next one does.
    #[test]
    fn a_settled_stop_counts_no_more() {
        let stood = Duration::from_secs(40);
        let awake = Awake::always();
        let sleep = || {
            let then = (Instant::now() - stood, SystemTime::now() - stood);
            hold(&awake.away).round = Some(then);
        };
        assert!(!awake.just_back());
        sleep();
        assert!(awake.just_back());
        awake.settled();
        assert!(!awake.just_back());
        sleep();
        hold(&awake.away).back = Some(Instant::now());
        assert!(awake.just_back());
        awake.settled();
        assert!(!awake.just_back());
        sleep();
        assert!(awake.just_back());
    }

    /// Which stops are why the other side is lost, and which only came beside
    /// the loss of the way between the two.
    #[test]
    fn only_a_stop_the_other_side_noticed_is_blamed() {
        let (now, clock) = (Instant::now(), SystemTime::now());
        let at = |s: u64| (now + Duration::from_secs(s), clock + Duration::from_secs(s));
        // Heard until `heard`, with a stop from `from` to `to`.
        let stop = |heard: u64, from: u64, to: u64| {
            let mut away = Away::new(now);
            for s in (0..=from).chain(to..to + 3) {
                away.heard = at(heard.min(s)).0;
                let silent = Duration::from_secs(s.saturating_sub(heard));
                away.round(at(s).0, at(s).1, silent);
            }
            away
        };
        let blamed = |away: Away, s: u64| away.did_not_answer(at(s).0, at(s).1);
        let slept = stop(4, 5, 70);
        assert!(blamed(slept, 72) && blamed(slept, 73));
        // The host is found lost only after the longest wait for it.
        let mut later = slept;
        later.round = Some(at(135));
        assert!(blamed(later, 135));
        // Before the thread wakes.
        let mut asleep = Away::new(now);
        asleep.round(at(0).0, at(0).1, Duration::ZERO);
        assert!(blamed(asleep, 65) && !blamed(asleep, 59));
        // It said what it had said before the stop was noticed.
        later.heard = at(71).0;
        assert!(blamed(later, 135));
        // It went on for long after it: the stop is not why it is lost.
        later.heard = at(86).0;
        assert!(!blamed(later, 135));
        // Shorter than the other side waits, though it looks for a new host.
        let short = stop(4, 5, 18);
        assert!(short.given_up(at(20).0, at(20).1) && !blamed(short, 20));
        // Lost before the stop, and only then the computer was slow.
        assert!(!blamed(stop(4, 20, 85), 87));
        // Never away at all.
        assert!(!blamed(stop(4, 60, 61), 63));
    }

    /// Once the thread has found the connection gone it goes round no more,
    /// and a game that is busy for long after that did not stand still.
    #[test]
    fn a_closed_connection_is_no_stop() {
        let (mut a, b) = pair();
        a.stay_heard_every(Duration::from_millis(5));
        drop(b);
        let begun = Instant::now();
        while hold(&a.line.away).round.is_some() {
            assert!(
                begun.elapsed() < Duration::from_secs(60),
                "still spoken for"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let away = *hold(&a.line.away);
        let late = Duration::from_secs(40);
        let (now, clock) = (Instant::now() + late, SystemTime::now() + late);
        assert!(!away.did_not_answer(now, clock));
    }

    /// The thread that speaks for the game never keeps the connection open.
    #[test]
    fn a_dropped_connection_closes_though_it_was_spoken_for() {
        let (mut a, mut b) = pair();
        a.stay_heard();
        drop(a);
        b.set_timeout(Some(Duration::from_secs(60)));
        let end = b.recv();
        let Err(NetError::Io(e)) = end else {
            panic!("{end:?}");
        };
        assert_ne!(e.kind(), io::ErrorKind::TimedOut);
    }
}
