//! Who is still here (plan 4.7): heartbeats and drop detection, handing a
//! dropped empire to the AI and back on rejoin, and choosing the next host
//! when the host is lost.
//!
//! Everything here is decided from facts every machine shares (the start
//! message's list of people and the `PlayerLeft`/`PlayerJoined`/
//! `HostChange` messages), so every machine reaches the same answer
//! without asking anyone.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4c6ac0: A player who disconnects is handed to the AI (MLTPLRDC, "has disconnected, reverting
//   to AI").

use crate::lobby::{StartGame, HOST};
use moo3_core::EmpireId;
use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Every machine sends a heartbeat this often when it has nothing else to
/// send.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(2);
/// A machine not heard from for this long has dropped out of the game. The
/// original waits without end (`0x76ac10` ends a player only with their
/// connection); a minute lets a computer that stalls come back.
pub const DROP_AFTER: Duration = Duration::from_secs(60);
/// The same before the game starts, where a player has nothing to lose and
/// joins again in a moment, while all the others wait.
pub const LOBBY_SILENCE: Duration = Duration::from_secs(15);

/// The most that one look for messages adds to a silence ([`Quiet`]).
const LOOK_COUNTS: Duration = Duration::from_secs(1);

/// How long another machine has said nothing while this one listened. The
/// time this one was asleep or held up is not the other's silence: what was
/// said meanwhile may still be on its way.
#[derive(Debug, Clone, Copy)]
pub struct Quiet {
    looked: Instant,
    quiet: Duration,
}

impl Quiet {
    pub fn new(now: Instant) -> Quiet {
        Quiet {
            looked: now,
            quiet: Duration::ZERO,
        }
    }

    /// Something came.
    pub fn heard(&mut self, now: Instant) {
        *self = Quiet::new(now);
    }

    /// Nothing was there at `now`: how long that has been so.
    pub fn nothing(&mut self, now: Instant) -> Duration {
        self.quiet += now.saturating_duration_since(self.looked).min(LOOK_COUNTS);
        self.looked = now;
        self.quiet
    }

    /// How long it has been so, as of the last look.
    pub fn so_far(&self) -> Duration {
        self.quiet
    }
}

/// When each connection was last heard from. The caller passes the time,
/// so tests need no clock.
#[derive(Debug, Clone, Default)]
pub struct Liveness {
    heard: BTreeMap<u8, Instant>,
}

impl Liveness {
    /// Anything received from `client` counts.
    pub fn heard(&mut self, client: u8, now: Instant) {
        self.heard.insert(client, now);
    }

    pub fn forget(&mut self, client: u8) {
        self.heard.remove(&client);
    }

    /// Clients silent for [`DROP_AFTER`] or more, lowest first. They are
    /// forgotten, so each is reported once.
    pub fn dropped(&mut self, now: Instant) -> Vec<u8> {
        let gone: Vec<u8> = self
            .heard
            .iter()
            .filter(|(_, &t)| now.saturating_duration_since(t) >= DROP_AFTER)
            .map(|(&c, _)| c)
            .collect();
        for c in &gone {
            self.heard.remove(c);
        }
        gone
    }
}

/// A person in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub client: u8,
    pub empire: u8,
    /// Where they can be reached, as the host saw it; used to connect to
    /// them if they become host.
    pub address: String,
    pub connected: bool,
}

/// The people in a game and who is hosting. Every machine keeps one and
/// applies the same messages to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roster {
    pub people: Vec<Person>,
    /// The hosting person's empire.
    pub host: u8,
}

impl Roster {
    /// From the start message. The host is client 0.
    pub fn new(start: &StartGame) -> Self {
        let mut people: Vec<Person> = start
            .people
            .iter()
            .map(|(client, empire, address)| Person {
                client: *client,
                empire: *empire,
                address: address.clone(),
                connected: true,
            })
            .collect();
        people.sort_by_key(|p| p.empire);
        let host = people
            .iter()
            .find(|p| p.client == HOST)
            .or(people.first())
            .map_or(0, |p| p.empire);
        Self { people, host }
    }

    pub fn by_client(&self, client: u8) -> Option<&Person> {
        self.people.iter().find(|p| p.client == client)
    }

    fn by_empire_mut(&mut self, empire: u8) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| p.empire == empire)
    }

    /// `PlayerLeft`: the empire's person is gone and the AI plays it from
    /// `turn`. Returns the order that does it, or `None` if it was already
    /// gone.
    pub fn left(&mut self, empire: u8, turn: u32) -> Option<CommandBuffer> {
        let p = self.by_empire_mut(empire).filter(|p| p.connected)?;
        p.connected = false;
        Some(controller(empire, Controller::Ai, turn))
    }

    /// `PlayerJoined`: the person is back (possibly as a new client) and
    /// plays their empire again from `turn`.
    pub fn joined(&mut self, empire: u8, client: u8, turn: u32) -> Option<CommandBuffer> {
        let p = self.by_empire_mut(empire).filter(|p| !p.connected)?;
        p.connected = true;
        p.client = client;
        Some(controller(empire, Controller::Human, turn))
    }

    /// Who should host next if the host is lost: the connected people other
    /// than the old host, lowest empire first. If the first cannot be
    /// reached (NAT), the next is tried.
    pub fn successors(&self) -> Vec<&Person> {
        self.people
            .iter()
            .filter(|p| p.connected && p.empire != self.host)
            .collect()
    }

    /// `HostChange`: `empire` hosts from now on; the old host is gone.
    pub fn host_changed(&mut self, empire: u8) {
        let old = self.host;
        if old != empire {
            if let Some(p) = self.by_empire_mut(old) {
                p.connected = false;
            }
        }
        self.host = empire;
    }
}

/// The system order handing an empire to a person or to the AI.
pub fn controller(empire: u8, to: Controller, turn: u32) -> CommandBuffer {
    let mut b = CommandBuffer::new(Issuer::System, turn);
    b.push(Command::SetController {
        empire: EmpireId(u32::from(empire)),
        controller: to,
    });
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby::Settings;

    #[test]
    fn silence_counts_only_while_listening() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut q = Quiet::new(t0);
        assert_eq!(q.nothing(at(400)), Duration::from_millis(400));
        assert_eq!(q.nothing(at(900)), Duration::from_millis(900));
        // This machine slept for an hour.
        assert_eq!(q.nothing(at(3_600_900)), Duration::from_millis(1900));
        q.heard(at(3_601_000));
        assert_eq!(q.nothing(at(3_601_500)), Duration::from_millis(500));
        // Someone who is gone is found all the same.
        let gone = (0..).map(|k| q.nothing(at(3_601_500 + 50 * k)));
        let looks = gone.take_while(|&d| d <= DROP_AFTER).count();
        assert_eq!(looks, 1191);
    }

    fn start() -> StartGame {
        StartGame {
            game: String::new(),
            settings: Settings {
                galaxy: String::new(),
                lanes: None,
                stars: None,
                difficulty: 2,
                events: Settings::EVENTS,
                victories: Settings::VICTORIES,
                combat_timer: Settings::COMBAT_TIMER,
                specials: Settings::SPECIALS,
                turn_timer: Settings::TURN_TIMER,
                combats: Settings::COMBATS,
                scheduler: None,
                edition: moo3_sim::Edition::Original,
            },
            seed: 1,
            empires: Vec::new(),
            // Out of order on purpose; empire 1 is an AI.
            people: vec![
                (2, 3, "c:3".into()),
                (0, 0, "h:0".into()),
                (1, 2, "b:2".into()),
            ],
        }
    }

    #[test]
    fn silence_drops_a_client_once() {
        let t0 = Instant::now();
        let mut l = Liveness::default();
        l.heard(1, t0);
        l.heard(2, t0);
        l.heard(2, t0 + Duration::from_secs(10));
        assert!(l.dropped(t0 + Duration::from_secs(59)).is_empty());
        assert_eq!(l.dropped(t0 + DROP_AFTER), [1]);
        assert!(l.dropped(t0 + DROP_AFTER).is_empty());
        assert_eq!(l.dropped(t0 + Duration::from_secs(70)), [2]);
    }

    #[test]
    fn drops_rejoins_and_hosts() {
        let mut r = Roster::new(&start());
        assert_eq!(r.host, 0);
        let order = r.left(2, 7).unwrap();
        assert_eq!(order.issuer, Issuer::System);
        assert_eq!(order.turn, 7);
        assert_eq!(
            order.commands,
            [Command::SetController {
                empire: EmpireId(2),
                controller: Controller::Ai
            }]
        );
        assert!(r.left(2, 7).is_none());
        assert_eq!(
            r.successors().iter().map(|p| p.empire).collect::<Vec<_>>(),
            [3]
        );
        r.joined(2, 9, 8).unwrap();
        assert_eq!(r.by_client(9).unwrap().empire, 2);
        assert!(r.joined(2, 9, 8).is_none());
        let next: Vec<u8> = r.successors().iter().map(|p| p.empire).collect();
        assert_eq!(next, [2, 3]);
        r.host_changed(2);
        assert_eq!(r.host, 2);
        assert!(!r.people[0].connected);
        assert_eq!(
            r.successors().iter().map(|p| p.empire).collect::<Vec<_>>(),
            [3]
        );
    }
}
