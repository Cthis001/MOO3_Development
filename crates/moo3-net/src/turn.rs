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

use crate::commit::{commit_hash, new_salt, reveal_matches};
use crate::conn::{Connection, NetError};
use crate::message::{Digest, Message};
use moo3_sim::desync::{compare, Divergence};
use moo3_sim::{CommandBuffer, GameState, TurnReport};
use std::collections::BTreeMap;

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
        }
    }
}

impl std::error::Error for TurnError {}

impl From<NetError> for TurnError {
    fn from(e: NetError) -> Self {
        TurnError::Net(e)
    }
}

fn unexpected(m: Message) -> TurnError {
    TurnError::Net(NetError::Unexpected(Box::new(m)))
}

/// A client connection and the empire it plays.
#[derive(Debug)]
pub struct Seat {
    pub conn: Connection,
    pub empire: u8,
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
    seats: &mut [Seat],
) -> Result<TurnReport, TurnError> {
    host_turn_played(state, my_empire, mine, seats).map(|p| p.report)
}

/// [`host_turn`], keeping the turn's orders too.
pub fn host_turn_played(
    state: &mut GameState,
    my_empire: Option<u8>,
    mine: Option<CommandBuffer>,
    seats: &mut [Seat],
) -> Result<Played, TurnError> {
    let turn = state.turn;
    let mut commits: BTreeMap<u8, Digest> = BTreeMap::new();
    let mut revealed: BTreeMap<u8, (CommandBuffer, Digest)> = BTreeMap::new();
    if let (Some(e), Some(b)) = (my_empire, mine) {
        let salt = new_salt();
        commits.insert(e, commit_hash(&b, &salt));
        revealed.insert(e, (b, salt));
    }
    for s in seats.iter_mut() {
        match s.conn.recv()? {
            Message::Commit { turn: t, hash, .. } if t == turn => {
                commits.insert(s.empire, hash);
            }
            other => return Err(unexpected(other)),
        }
    }
    for s in seats.iter_mut() {
        for (&empire, &hash) in &commits {
            if empire != s.empire {
                s.conn.send(&Message::Commit { turn, empire, hash })?;
            }
        }
        s.conn.send(&Message::RevealRequest { turn })?;
    }
    for s in seats.iter_mut() {
        match s.conn.recv()? {
            Message::Reveal {
                turn: t,
                buffer,
                salt,
                ..
            } if t == turn => {
                if !reveal_matches(&commits[&s.empire], &buffer, &salt) {
                    return Err(TurnError::Cheat { empire: s.empire });
                }
                revealed.insert(s.empire, (buffer, salt));
            }
            other => return Err(unexpected(other)),
        }
    }
    let orders: Vec<(CommandBuffer, Digest)> = revealed.into_values().collect();
    for s in seats.iter_mut() {
        s.conn.send(&Message::TurnOrders {
            turn,
            orders: orders.clone(),
        })?;
    }
    let buffers: Vec<CommandBuffer> = orders.into_iter().map(|(b, _)| b).collect();
    let report = state.advance(&buffers);
    let mut bad = None;
    for s in seats.iter_mut() {
        match s.conn.recv()? {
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
            for s in seats.iter_mut() {
                s.conn.send(&Message::TurnOk { turn: report.turn })?;
            }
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
    let turn = state.turn;
    let salt = new_salt();
    conn.send(&Message::Commit {
        turn,
        empire,
        hash: commit_hash(&mine, &salt),
    })?;
    let mut commits: BTreeMap<u8, Digest> = BTreeMap::new();
    loop {
        match conn.recv()? {
            Message::Commit {
                turn: t,
                empire: e,
                hash,
            } if t == turn => {
                commits.insert(e, hash);
            }
            Message::RevealRequest { turn: t } if t == turn => break,
            Message::Chat { .. } | Message::Heartbeat { .. } => {}
            other => return Err(unexpected(other)),
        }
    }
    conn.send(&Message::Reveal {
        turn,
        empire,
        buffer: mine,
        salt,
    })?;
    let orders = match conn.recv()? {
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
    let report = state.advance(&buffers);
    conn.send(&Message::StateHash {
        turn: report.turn,
        hash: report.hash.clone(),
    })?;
    match conn.recv()? {
        Message::TurnOk { turn: t } if t == report.turn => Ok(Played {
            report,
            orders: buffers,
        }),
        Message::Desync { .. } => Err(TurnError::HostSaysDesync),
        other => Err(unexpected(other)),
    }
}
