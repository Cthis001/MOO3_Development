//! Multiplayer soak (plan 4.10): a host and several clients on this
//! machine play a game over real sockets, every machine checking the
//! others' orders and state each turn. Any desync stops it.

use crate::conn::{Connection, Host, NetError, Versions};
use crate::turn::{client_turn, host_turn, Seat, TurnError};
use moo3_core::{EmpireId, StarId};
use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer};
use std::thread;

/// What to play.
#[derive(Debug, Clone)]
pub struct Soak {
    pub seed: u64,
    pub config: GalaxyConfig,
    pub empires: Vec<EmpireSetup>,
    /// People, each on its own machine: the first `people` setups, which
    /// are empires `1..=people` (0 is the New Orions; the host is empire
    /// 1). Their empires are made human; the rest stay as given.
    pub people: u8,
    pub turns: u32,
    /// For testing the check itself: the client playing this empire
    /// changes its own state after this turn.
    pub tamper: Option<(u8, u32)>,
}

/// Build and protocol ids for machines that are all this build.
fn versions() -> Versions {
    Versions {
        protocol: crate::PROTOCOL,
        build: crate::build_id(env!("CARGO_PKG_VERSION")),
        data: crate::data_id([("soak", &b""[..])]),
    }
}

impl Soak {
    fn start(&self) -> GameState {
        let mut empires = self.empires.clone();
        for e in empires.iter_mut().take(usize::from(self.people)) {
            e.controller = Controller::Human;
        }
        GameState::with_empires(self.seed, &self.config, &empires)
    }

    /// Play it. Returns the final full state hash, the same on every
    /// machine.
    pub fn run(&self) -> Result<u64, TurnError> {
        let mut host = Host::bind("127.0.0.1:0", versions())?;
        let addr = host.local_addr()?;
        let clients: Vec<_> = (1..self.people.max(1))
            .map(|_| {
                let soak = self.clone();
                thread::spawn(move || -> Result<u64, TurnError> {
                    let mut c = Connection::connect(addr)?;
                    // Clients connect in any order; each plays the empire
                    // after the client id the host gave it (the host,
                    // client 0, plays empire 1).
                    let empire = c.hello(&versions(), "soak")? + 1;
                    let mut state = soak.start();
                    let mut seed = 0x9e37_79b9_7f4a_7c15 ^ u64::from(empire);
                    for _ in 0..soak.turns {
                        let mine = orders(&state, empire, &mut seed);
                        client_turn(&mut state, &mut c, empire, mine)?;
                        if soak.tamper == Some((empire, state.turn)) {
                            state.empires[0].name.push('!');
                        }
                    }
                    Ok(state.state_hash().full)
                })
            })
            .collect();
        let mut seats = Vec::new();
        for _ in 1..self.people.max(1) {
            let (conn, client, _) = host.accept()?;
            seats.push(Seat {
                conn,
                empire: client + 1,
            });
        }
        seats.sort_by_key(|s| s.empire);
        let mut state = self.start();
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        let mut result = Ok(());
        for _ in 0..self.turns {
            let mine = orders(&state, 1, &mut seed);
            if let Err(e) = host_turn(&mut state, Some(1), Some(mine), &mut seats) {
                result = Err(e);
                break;
            }
        }
        drop(seats);
        let theirs: Vec<_> = clients
            .into_iter()
            .map(|c| {
                c.join().unwrap_or_else(|_| {
                    Err(TurnError::Net(NetError::Malformed(
                        "a client panicked".into(),
                    )))
                })
            })
            .collect();
        result?;
        let mine = state.state_hash().full;
        for t in theirs {
            let t = t?;
            if t != mine {
                return Err(TurnError::HostSaysDesync);
            }
        }
        Ok(mine)
    }
}

/// A player's orders, made up from a small generator of its own: each
/// machine's choices are its own business, only the orders must agree.
pub fn orders(state: &GameState, empire: u8, seed: &mut u64) -> CommandBuffer {
    let mut roll = |n: u64| {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed % n.max(1)
    };
    let id = EmpireId(u32::from(empire));
    let mut b = CommandBuffer::new(Issuer::Empire(id), state.turn);
    if roll(10) == 0 {
        b.push(Command::SetName {
            name: format!("Empire {empire} turn {}", state.turn),
        });
    }
    let mine: Vec<_> = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == id)
        .map(|t| t.id)
        .collect();
    if !mine.is_empty() && roll(3) == 0 {
        let task_force = mine[roll(mine.len() as u64) as usize];
        let star = StarId(roll(state.galaxy.stars.len() as u64) as u32);
        b.push(Command::AddWaypoint {
            task_force,
            star: Some(star),
        });
    }
    if roll(20) == 0 {
        // Rejected every time; rejections must agree too.
        b.push(Command::SetResearchFunding {
            technology: "no such technology".into(),
            level: 3,
        });
    }
    b
}
