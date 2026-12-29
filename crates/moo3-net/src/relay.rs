//! Internet play through a relay (plan 4.9).
//!
//! Home routers (NAT) stop strangers from connecting in, but let anyone
//! connect out. So everyone connects out to a relay that anyone can run
//! on a machine with a public address:
//!
//! 1. The host opens a room and gets a short code (`K7Q2MX`) to give its
//!    friends. Its connection stays open as the room's control line.
//! 2. A player joins with the code. The relay tells the host on the
//!    control line that a ticket is waiting.
//! 3. The host makes a new connection to the relay to take the ticket, and
//!    the relay joins the two connections end to end.
//!
//! From then on the relay only copies bytes; the two ends speak the
//! normal game protocol, so the handshake still checks the build and
//! rules, and commit-reveal keeps the relay from learning orders early.
//! A room closes when its host's control line does. When a new player takes
//! over hosting, it opens the same room again by asking for its code.

use crate::conn::{Connection, NetError};
use crate::wait::{readable, Timed};
use crate::wire::{Reader, Writer};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The relay's usual port, one above the game's.
pub const RELAY_PORT: u16 = crate::DEFAULT_PORT + 1;

const MAGIC: &[u8; 5] = b"MOO3R";
const OPEN: u8 = 1;
const JOIN: u8 = 2;
const TAKE: u8 = 3;
/// Characters of a room code: no 0/O or 1/I to misread.
const CODE_CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 6;
/// How often a host's control line says something, so that home routers do
/// not forget a line that is quiet for a whole turn.
const KEEP_OPEN: Duration = Duration::from_secs(45);
/// How long a new connection has to say what it wants, and how long the relay
/// has to answer.
pub const GREETING_TIMEOUT: Duration = Duration::from_secs(10);
/// Limits so one misbehaving user cannot fill the relay's memory.
const MAX_ROOMS: usize = 1000;
const MAX_WAITING: usize = 32;

fn refused(reason: impl Into<String>) -> NetError {
    NetError::Refused(reason.into())
}

/// Before the game protocol starts, the relay and its users swap short
/// blobs: a `u16` length, then the bytes.
fn send_blob(s: &mut TcpStream, body: &[u8]) -> io::Result<()> {
    let len = u16::try_from(body.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut out = len.to_le_bytes().to_vec();
    out.extend_from_slice(body);
    s.write_all(&out)
}

fn read_blob(s: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0; 2];
    s.read_exact(&mut len)?;
    let mut body = vec![0; usize::from(u16::from_le_bytes(len))];
    s.read_exact(&mut body)?;
    Ok(body)
}

/// [`read_blob`], failing after [`GREETING_TIMEOUT`] with nothing said.
fn read_greeting(stream: &TcpStream) -> io::Result<Vec<u8>> {
    read_blob(&mut Timed {
        stream,
        wait: Some(GREETING_TIMEOUT),
    })
}

fn greeting(op: u8, code: &str, ticket: u32) -> Vec<u8> {
    let mut w = Writer::default();
    w.raw(MAGIC);
    w.u8(op);
    w.string(code);
    w.u32(ticket);
    w.0
}

fn reply(result: Result<&str, &str>) -> Vec<u8> {
    let mut w = Writer::default();
    match result {
        Ok(text) => {
            w.u8(0);
            w.string(text);
        }
        Err(reason) => {
            w.u8(1);
            w.string(reason);
        }
    }
    w.0
}

/// Whether `code` could be a room's code.
fn is_code(code: &str) -> bool {
    code.len() == CODE_LEN && code.bytes().all(|c| CODE_CHARS.contains(&c))
}

/// A relay's address as typed: [`crate::parse_address`], with the relay's
/// usual port.
pub fn parse_relay(text: &str) -> io::Result<SocketAddr> {
    crate::discovery::address_with(text, RELAY_PORT)
}

/// Send a greeting and read the relay's answer.
fn ask(s: &mut TcpStream, op: u8, code: &str, ticket: u32) -> Result<String, NetError> {
    send_blob(s, &greeting(op, code, ticket))?;
    let body = read_greeting(s)?;
    let mut r = Reader::new(&body);
    let ok = r.u8()? == 0;
    let text = r.string()?;
    if ok {
        Ok(text)
    } else {
        Err(refused(format!("relay: {text}")))
    }
}

fn connect(relay: impl ToSocketAddrs) -> Result<TcpStream, NetError> {
    let mut last = io::Error::from(io::ErrorKind::AddrNotAvailable);
    for addr in relay.to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, GREETING_TIMEOUT) {
            Ok(s) => {
                s.set_nodelay(true)?;
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last.into())
}

/// Join a game through a relay with the host's room code. The connection
/// then works like a direct one: call [`Connection::hello`] next.
pub fn join(relay: impl ToSocketAddrs, code: &str) -> Result<Connection, NetError> {
    let mut s = connect(relay)?;
    ask(&mut s, JOIN, &code.trim().to_ascii_uppercase(), 0)?;
    Connection::from_stream(s)
}

/// A host's room on a relay.
#[derive(Debug)]
pub struct RelayRoom {
    relay: SocketAddr,
    code: String,
    control: TcpStream,
    /// When the control line last said something.
    spoke: Instant,
}

impl RelayRoom {
    /// Open a room. Keep the room for as long as the game takes players.
    pub fn open(relay: impl ToSocketAddrs) -> Result<Self, NetError> {
        Self::open_as(relay, "")
    }

    /// Open the room `code` again, for a player who takes over hosting:
    /// refused while the old host still has it.
    pub fn open_as(relay: impl ToSocketAddrs, code: &str) -> Result<Self, NetError> {
        let mut control = connect(relay)?;
        let relay = control.peer_addr()?;
        let opened = ask(&mut control, OPEN, code, 0)?;
        if !code.is_empty() && opened != code {
            return Err(refused("the relay gave another room"));
        }
        Ok(Self {
            relay,
            code: opened,
            control,
            spoke: Instant::now(),
        })
    }

    /// The relay the room is on.
    pub fn relay(&self) -> SocketAddr {
        self.relay
    }

    /// The code players type to join.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Wait for the next player and return their connection, ready for
    /// [`crate::Host::admit`].
    pub fn next_player(&mut self) -> Result<Connection, NetError> {
        let body = read_blob(&mut self.control)?;
        let ticket = Ticket {
            relay: self.relay,
            code: self.code.clone(),
            number: Reader::new(&body).u32()?,
        };
        ticket.take()
    }

    /// The next player's connection if one is waiting, without waiting for
    /// one. A player who left again is passed over. An error means that the
    /// room is closed.
    pub fn poll(&mut self) -> Result<Option<Connection>, NetError> {
        Ok(self.ticket()?.and_then(|t| t.take().ok()))
    }

    /// [`poll`](Self::poll) in two steps: that a player waits is known at
    /// once, and their connection may take a while to come.
    pub fn ticket(&mut self) -> Result<Option<Ticket>, NetError> {
        if self.spoke.elapsed() >= KEEP_OPEN {
            self.control.write_all(&[0])?;
            self.spoke = Instant::now();
        }
        if !readable(&self.control, Duration::from_millis(1))? {
            return Ok(None);
        }
        if self.control.peek(&mut [0])? == 0 {
            return Err(refused("the relay closed the room"));
        }
        let body = read_greeting(&self.control)?;
        Ok(Some(Ticket {
            relay: self.relay,
            code: self.code.clone(),
            number: Reader::new(&body).u32()?,
        }))
    }
}

/// A player waiting in a host's room.
#[derive(Debug)]
pub struct Ticket {
    relay: SocketAddr,
    code: String,
    number: u32,
}

impl Ticket {
    /// The player's connection; an error if they have left again.
    pub fn take(&self) -> Result<Connection, NetError> {
        let mut s = connect(self.relay)?;
        ask(&mut s, TAKE, &self.code, self.number)?;
        Connection::from_stream(s)
    }
}

#[derive(Debug, Default)]
struct Room {
    control: Option<TcpStream>,
    waiting: HashMap<u32, TcpStream>,
    next_ticket: u32,
}

type Rooms = Arc<Mutex<HashMap<String, Room>>>;

/// The relay server.
#[derive(Debug)]
pub struct Relay {
    listener: TcpListener,
    rooms: Rooms,
}

impl Relay {
    /// Listen on `addr`, normally `0.0.0.0` and [`RELAY_PORT`].
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        Ok(Self {
            listener: TcpListener::bind(addr)?,
            rooms: Rooms::default(),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Rooms open now.
    pub fn rooms(&self) -> usize {
        self.rooms.lock().map_or(0, |r| r.len())
    }

    /// Serve forever, a thread per connection.
    pub fn run(&self) -> io::Result<()> {
        loop {
            let (stream, _) = self.listener.accept()?;
            let rooms = self.rooms.clone();
            std::thread::spawn(move || {
                let _ = serve(stream, &rooms);
            });
        }
    }

    /// Serve on a thread; for tests and for a host that runs its own relay.
    pub fn spawn(self) -> Arc<Self> {
        let me = Arc::new(self);
        let run = me.clone();
        std::thread::spawn(move || run.run());
        me
    }
}

fn new_code(rooms: &HashMap<String, Room>) -> String {
    loop {
        let salt = crate::new_salt();
        let code: String = salt[..CODE_LEN]
            .iter()
            .map(|b| char::from(CODE_CHARS[usize::from(*b) % CODE_CHARS.len()]))
            .collect();
        if !rooms.contains_key(&code) {
            return code;
        }
    }
}

fn serve(mut s: TcpStream, rooms: &Rooms) -> Result<(), NetError> {
    s.set_nodelay(true)?;
    let body = read_greeting(&s)?;
    let mut r = Reader::new(&body);
    if r.take(5)? != MAGIC {
        return Err(refused("not a relay greeting"));
    }
    let op = r.u8()?;
    let code = r.string()?;
    let ticket = r.u32()?;
    r.end()?;
    let lock = || rooms.lock().map_err(|_| refused("relay state poisoned"));
    match op {
        OPEN => {
            let code = {
                let mut rooms = lock()?;
                if rooms.len() >= MAX_ROOMS {
                    drop(rooms);
                    send_blob(&mut s, &reply(Err("the relay is full")))?;
                    return Ok(());
                }
                if rooms.contains_key(&code) {
                    drop(rooms);
                    send_blob(&mut s, &reply(Err("that room is open already")))?;
                    return Ok(());
                }
                let code = if is_code(&code) {
                    code
                } else {
                    new_code(&rooms)
                };
                rooms.insert(
                    code.clone(),
                    Room {
                        control: Some(s.try_clone()?),
                        ..Room::default()
                    },
                );
                code
            };
            send_blob(&mut s, &reply(Ok(&code)))?;
            // The room lasts as long as this line. Nothing more is
            // expected on it, so wait for it to close.
            let mut sink = [0; 64];
            while matches!(s.read(&mut sink), Ok(n) if n > 0) {}
            lock()?.remove(&code);
            Ok(())
        }
        JOIN => {
            let mut rooms = lock()?;
            let Some(room) = rooms.get_mut(&code) else {
                drop(rooms);
                send_blob(&mut s, &reply(Err("no room with that code")))?;
                return Ok(());
            };
            if room.waiting.len() >= MAX_WAITING {
                drop(rooms);
                send_blob(&mut s, &reply(Err("too many players waiting")))?;
                return Ok(());
            }
            room.next_ticket = room.next_ticket.wrapping_add(1);
            let ticket = room.next_ticket;
            let mut w = Writer::default();
            w.u32(ticket);
            let told = room
                .control
                .as_mut()
                .is_some_and(|c| send_blob(c, &w.0).is_ok());
            if !told {
                drop(rooms);
                send_blob(&mut s, &reply(Err("the host has gone")))?;
                return Ok(());
            }
            send_blob(&mut s, &reply(Ok("")))?;
            room.waiting.insert(ticket, s);
            Ok(())
        }
        TAKE => {
            let player = lock()?
                .get_mut(&code)
                .and_then(|room| room.waiting.remove(&ticket));
            let Some(player) = player else {
                send_blob(&mut s, &reply(Err("no such player waiting")))?;
                return Ok(());
            };
            send_blob(&mut s, &reply(Ok("")))?;
            splice(s, player)?;
            Ok(())
        }
        k => Err(refused(format!("unknown relay request {k}"))),
    }
}

/// Copy bytes both ways until either side closes.
fn splice(a: TcpStream, b: TcpStream) -> io::Result<()> {
    let (mut a_in, mut b_out) = (a.try_clone()?, b.try_clone()?);
    let other = std::thread::spawn(move || {
        let _ = io::copy(&mut a_in, &mut b_out);
        let _ = a_in.shutdown(Shutdown::Both);
        let _ = b_out.shutdown(Shutdown::Both);
    });
    let (mut b_in, mut a_out) = (b, a);
    let _ = io::copy(&mut b_in, &mut a_out);
    let _ = b_in.shutdown(Shutdown::Both);
    let _ = a_out.shutdown(Shutdown::Both);
    let _ = other.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_readable() {
        let code = new_code(&HashMap::new());
        assert!(is_code(&code), "{code}");
        assert!(!is_code("") && !is_code("K7Q2M0") && !is_code("K7Q2MXX"));
    }

    #[test]
    fn a_relay_address_has_the_relays_port() {
        let port = |t: &str| parse_relay(t).unwrap().port();
        assert_eq!(port("127.0.0.1"), RELAY_PORT);
        assert_eq!(port("127.0.0.1:80"), 80);
        assert!(parse_relay(" ").is_err());
    }

    #[test]
    fn a_room_opens_again_with_its_code_once_its_host_is_gone() {
        let relay = Relay::bind("127.0.0.1:0").unwrap().spawn();
        let addr = relay.local_addr().unwrap();
        let mut room = RelayRoom::open(addr).unwrap();
        assert!(room.poll().unwrap().is_none());
        let code = room.code().to_owned();
        assert!(matches!(
            RelayRoom::open_as(addr, &code),
            Err(NetError::Refused(_))
        ));
        drop(room);
        let until = Instant::now() + Duration::from_secs(5);
        let mut room = loop {
            match RelayRoom::open_as(addr, &code) {
                Ok(r) => break r,
                Err(e) => assert!(Instant::now() < until, "{e}"),
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(room.code(), code);
        // A player who comes is found without waiting for one.
        let _player = join(addr, &code.to_lowercase()).unwrap();
        while room.poll().unwrap().is_none() {
            assert!(Instant::now() < until, "nobody came");
        }
    }

    #[test]
    fn unknown_rooms_are_refused() {
        let relay = Relay::bind("127.0.0.1:0").unwrap().spawn();
        let addr = relay.local_addr().unwrap();
        match join(addr, "NOPE22") {
            Err(NetError::Refused(r)) => assert!(r.contains("no room"), "{r}"),
            other => panic!("{other:?}"),
        }
        let room = RelayRoom::open(addr).unwrap();
        assert_eq!(relay.rooms(), 1);
        drop(room);
        for _ in 0..100 {
            if relay.rooms() == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(relay.rooms(), 0);
    }
}
