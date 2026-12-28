//! Finding games (plan 4.4): LAN discovery by UDP broadcast on the game's
//! port, and parsing an address typed for a direct join.
//!
//! A client broadcasts a probe; every host on the network answers with
//! its game's name, seats and TCP port. The answer is only a hint: the
//! TCP handshake still checks the build and rule files.

use crate::wait::readable;
use crate::wire::{Reader, WireError, Writer};
use crate::{DEFAULT_PORT, PROTOCOL};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const PROBE: &[u8; 5] = b"MOO3?";
const ANSWER: &[u8; 5] = b"MOO3!";

/// What a host says about its game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInfo {
    /// Wire protocol the host speaks.
    pub protocol: u16,
    /// The TCP port to join on.
    pub port: u16,
    pub name: String,
    /// Seats taken and seats in all.
    pub players: u8,
    pub seats: u8,
    /// A game already under way can only be rejoined (4.7).
    pub started: bool,
}

/// A host that answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Where to connect: the answer's sender with the game's TCP port.
    pub addr: SocketAddr,
    pub info: GameInfo,
}

fn probe() -> Vec<u8> {
    let mut w = Writer::default();
    w.raw(PROBE);
    w.u16(PROTOCOL);
    w.0
}

fn is_probe(b: &[u8]) -> bool {
    b.len() == 7 && &b[..5] == PROBE
}

fn answer(info: &GameInfo) -> Vec<u8> {
    let mut w = Writer::default();
    w.raw(ANSWER);
    w.u16(info.protocol);
    w.u16(info.port);
    w.string(&info.name);
    w.u8(info.players);
    w.u8(info.seats);
    w.u8(u8::from(info.started));
    w.0
}

fn read_answer(b: &[u8]) -> Result<GameInfo, WireError> {
    let mut r = Reader::new(b);
    if r.take(5)? != ANSWER {
        return Err(r.err("not an answer"));
    }
    let info = GameInfo {
        protocol: r.u16()?,
        port: r.u16()?,
        name: r.string()?,
        players: r.u8()?,
        seats: r.u8()?,
        started: r.u8()? != 0,
    };
    r.end()?;
    Ok(info)
}

/// Errors that only mean nothing useful arrived: a timeout, or (on
/// Windows) a reset reported for an earlier answer sent to a socket that
/// has since closed. Neither should stop a beacon or a search.
fn quiet(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock
            | io::ErrorKind::TimedOut
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
    )
}

/// The host's side: a UDP socket that answers probes.
#[derive(Debug)]
pub struct Beacon {
    socket: UdpSocket,
}

impl Beacon {
    /// Listen for probes on `addr`, normally `0.0.0.0` and
    /// [`DEFAULT_PORT`].
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        Ok(Self {
            socket: UdpSocket::bind(addr)?,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Wait up to `wait` for one probe and answer it with `info`. Returns
    /// whether a probe was answered. Anything else that arrives is
    /// ignored.
    pub fn poll(&self, info: &GameInfo, wait: Duration) -> io::Result<bool> {
        self.poll_with(wait, || Some(info.clone()))
    }

    /// Like [`poll`](Self::poll), reading the info only once a probe has
    /// come, so the answer is current. `None` sends no answer.
    fn poll_with(&self, wait: Duration, info: impl Fn() -> Option<GameInfo>) -> io::Result<bool> {
        if !readable(&self.socket, wait.max(Duration::from_millis(1)))? {
            return Ok(false);
        }
        let mut buf = [0; 64];
        match self.socket.recv_from(&mut buf) {
            Ok((n, from)) if is_probe(&buf[..n]) => match info() {
                Some(i) => {
                    self.socket.send_to(&answer(&i), from)?;
                    Ok(true)
                }
                None => Ok(false),
            },
            Ok(_) => Ok(false),
            Err(e) if quiet(&e) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Answer probes on a thread until the handle is dropped. The host
    /// updates `info` as players join.
    pub fn spawn(self, info: Arc<Mutex<GameInfo>>) -> BeaconHandle {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                let current = || info.lock().ok().map(|i| i.clone());
                if self.poll_with(Duration::from_millis(100), current).is_err() {
                    return;
                }
            }
        });
        BeaconHandle {
            stop,
            thread: Some(thread),
        }
    }
}

/// Stops the beacon thread when dropped.
#[derive(Debug)]
pub struct BeaconHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for BeaconHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// How often a [`Listing`] without its port tries for it again.
const LIST_AGAIN: Duration = Duration::from_secs(1);

/// A hosted game as the local network sees it, from the lobby to the game's
/// end: a [`Beacon`], and what it answers with. Its port may still be held
/// (by a host this one takes over from), so it is tried for again.
#[derive(Debug)]
pub struct Listing {
    at: SocketAddr,
    info: Arc<Mutex<GameInfo>>,
    beacon: Option<BeaconHandle>,
    tried: Instant,
}

impl Listing {
    /// List the game `info` to who asks at `at`, normally [`LISTED_AT`].
    /// Also why it cannot be yet, if so.
    pub fn open(at: SocketAddr, info: GameInfo) -> (Listing, Option<io::Error>) {
        let mut l = Listing::shut(at, info);
        let failed = l.bind().err();
        (l, failed)
    }

    /// A game nobody can join yet: not listed before [`update`](Self::update).
    pub fn shut(at: SocketAddr, info: GameInfo) -> Listing {
        Listing {
            at,
            info: Arc::new(Mutex::new(info)),
            beacon: None,
            tried: Instant::now(),
        }
    }

    /// Off the list, until the next [`update`](Self::update).
    pub fn close(&mut self) {
        self.beacon = None;
        self.tried = Instant::now();
    }

    fn bind(&mut self) -> io::Result<()> {
        self.tried = Instant::now();
        self.beacon = Some(Beacon::bind(self.at)?.spawn(self.info.clone()));
        Ok(())
    }

    /// Says the game as it now is, `players` of its `seats` taken; tries for
    /// the port again if it was not free. To be called now and then.
    pub fn update(&mut self, players: usize, seats: usize, started: bool) {
        if let Ok(mut i) = self.info.lock() {
            i.players = players.min(255) as u8;
            i.seats = seats.min(255) as u8;
            i.started = started;
        }
        if self.beacon.is_none() && self.tried.elapsed() >= LIST_AGAIN {
            let _ = self.bind();
        }
    }
}

/// Where a hosted game answers searches: the game's port, on every network.
pub const LISTED_AT: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED), DEFAULT_PORT);

/// Broadcast a probe on the local network to `port` and gather the answers
/// that arrive within `wait`.
///
/// The probe goes to the broadcast address and to that of this machine's
/// own network: with several adapters the first may leave by the wrong one
/// (the two-PC test's Linux guest was never heard, plan 4.12).
pub fn discover(port: u16, wait: Duration) -> io::Result<Vec<Found>> {
    let mut to = vec![SocketAddr::from((Ipv4Addr::BROADCAST, port))];
    if let Some(own) = own_address() {
        to.push(SocketAddr::from((network_broadcast(own), port)));
    }
    discover_at(&to, wait)
}

/// This machine's address on its main network: the one a packet to
/// elsewhere would leave from. Nothing is sent.
fn own_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // An address kept for examples, never a real machine's.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(a) if !a.is_loopback() && !a.is_unspecified() => Some(a),
        _ => None,
    }
}

/// The broadcast address of a home network that `own` is on (the last
/// number is the machine's).
fn network_broadcast(own: Ipv4Addr) -> Ipv4Addr {
    let [a, b, c, _] = own.octets();
    Ipv4Addr::new(a, b, c, 255)
}

/// How often a search asks again while it waits (the menu waits 400 ms): one datagram can be lost,
/// and Windows drops one that comes just as the beacon's wait runs out
/// (9 of 400 in a test on one machine).
const ASK_AGAIN: Duration = Duration::from_millis(120);

/// Send probes to each of `targets` (broadcast or single addresses) and
/// gather the answers that arrive within `wait`, one per host and port.
/// Answers from another protocol are kept, so the client can say why it
/// cannot join.
pub fn discover_at(targets: &[SocketAddr], wait: Duration) -> io::Result<Vec<Found>> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.set_broadcast(true)?;
    let ask = || -> Vec<io::Result<usize>> {
        let all = targets.iter().map(|t| socket.send_to(&probe(), t));
        all.collect()
    };
    // One target out of reach does not spoil the others.
    let sent = ask();
    if sent.iter().all(Result::is_err) {
        if let Some(Err(e)) = sent.into_iter().next() {
            return Err(e);
        }
    }
    let deadline = Instant::now() + wait;
    let mut again = Instant::now() + ASK_AGAIN;
    let mut found: Vec<Found> = Vec::new();
    let mut buf = [0; 1024];
    loop {
        let now = Instant::now();
        let left = deadline.saturating_duration_since(now);
        if left.is_zero() {
            break;
        }
        if now >= again {
            ask();
            again = now + ASK_AGAIN;
        }
        let quiet_for = left.min(again.saturating_duration_since(now));
        if !readable(&socket, quiet_for.max(Duration::from_millis(1)))? {
            // Time to ask again.
            continue;
        }
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                if let Ok(info) = read_answer(&buf[..n]) {
                    let addr = SocketAddr::new(from.ip(), info.port);
                    if !found.iter().any(|f| f.addr == addr) {
                        found.push(Found { addr, info });
                    }
                }
            }
            // A reset about an earlier datagram: keep listening until the
            // deadline.
            Err(e) if quiet(&e) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(found)
}

/// An address typed to join directly: `host`, `host:port`, `1.2.3.4`,
/// `[::1]:25711`. Without a port the game's port is used. Names are looked
/// up; the first address found is taken.
pub fn parse_address(text: &str) -> io::Result<SocketAddr> {
    address_with(text, DEFAULT_PORT)
}

/// [`parse_address`] for a program whose usual port is `port`.
pub(crate) fn address_with(text: &str, port: u16) -> io::Result<SocketAddr> {
    let t = text.trim();
    if t.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "no address given",
        ));
    }
    let with_port = if t.parse::<SocketAddr>().is_ok() {
        t.to_owned()
    } else if t.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{t}]:{port}")
    } else if t
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
    {
        t.to_owned()
    } else {
        format!("{t}:{port}")
    };
    with_port
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no address for {text:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> GameInfo {
        GameInfo {
            protocol: PROTOCOL,
            port: 4000,
            name: "Friday game".into(),
            players: 2,
            seats: 4,
            started: false,
        }
    }

    #[test]
    fn answers_round_trip() {
        assert_eq!(read_answer(&answer(&info())), Ok(info()));
        assert!(read_answer(&probe()).is_err());
        assert!(is_probe(&probe()));
        let mut long = answer(&info());
        long.push(1);
        assert!(read_answer(&long).is_err());
    }

    #[test]
    fn a_probe_finds_the_host() {
        let beacon = Beacon::bind("127.0.0.1:0").unwrap();
        let addr = beacon.local_addr().unwrap();
        let shared = Arc::new(Mutex::new(info()));
        let handle = beacon.spawn(shared.clone());
        let found = discover_at(&[addr], Duration::from_millis(1500)).unwrap();
        assert_eq!(
            found,
            [Found {
                addr: SocketAddr::from(([127, 0, 0, 1], 4000)),
                info: info()
            }]
        );
        shared.lock().unwrap().players = 3;
        let found = discover_at(&[addr], Duration::from_millis(1500)).unwrap();
        assert_eq!(found[0].info.players, 3);
        drop(handle);
    }

    /// A new host may find the port still held by the old one.
    #[test]
    fn a_listing_waits_for_its_port_and_tells_the_game_as_it_is() {
        let held = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = held.local_addr().unwrap();
        let (mut l, failed) = Listing::open(at, info());
        assert!(failed.is_some());
        drop(held);
        let until = Instant::now() + Duration::from_secs(20);
        while l.beacon.is_none() && Instant::now() < until {
            l.update(1, 2, true);
            std::thread::sleep(Duration::from_millis(50));
        }
        let found = discover_at(&[at], Duration::from_millis(1500)).unwrap();
        let i = &found[0].info;
        assert_eq!((i.players, i.seats, i.started), (1, 2, true));
    }

    /// A probe that goes missing is made up for by the next.
    #[test]
    fn a_search_asks_again() {
        let host = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = host.local_addr().unwrap();
        let thread = std::thread::spawn(move || {
            let mut buf = [0; 64];
            // The first is lost.
            assert!(readable(&host, Duration::from_secs(5)).unwrap());
            host.recv_from(&mut buf).unwrap();
            assert!(readable(&host, Duration::from_secs(5)).unwrap());
            let (n, from) = host.recv_from(&mut buf).unwrap();
            assert!(is_probe(&buf[..n]));
            host.send_to(&answer(&info()), from).unwrap();
        });
        let found = discover_at(&[addr], Duration::from_millis(1500)).unwrap();
        thread.join().unwrap();
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn typed_addresses() {
        let p = DEFAULT_PORT;
        assert_eq!(
            parse_address("10.0.0.5").unwrap(),
            SocketAddr::from(([10, 0, 0, 5], p))
        );
        assert_eq!(
            parse_address(" 10.0.0.5:9000 ").unwrap(),
            SocketAddr::from(([10, 0, 0, 5], 9000))
        );
        assert_eq!(parse_address("::1").unwrap().port(), p);
        assert_eq!(parse_address("[::1]:7").unwrap().port(), 7);
        assert_eq!(parse_address("localhost").unwrap().port(), p);
        assert!(parse_address("").is_err());
    }
}
