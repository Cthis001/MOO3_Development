//! The messages of `docs/design/multiplayer-protocol.md` and their bodies.
//!
//! Message types are fixed numbers. The played-battle (4.8) messages have
//! their numbers kept here but no body yet; decoding one is refused until
//! that item defines it.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x417070: Start-up: registers each event class with its tag, size and routing flag. The port's
//   message numbers stand in for the tags.
// - 0x6004b0: Builds an event object from its 8-character tag when reading a buffer or socket. The
//   port has its own numbered messages; it is not wire compatible with the original on purpose
//   (turn-and-multiplayer.md).

use crate::battles::{BattleNews, BattleStep};
use crate::lobby::{self, LobbyChoice, LobbyState, StartGame};
use crate::save::SaveGame;
use crate::wire::{Reader, WireError, Writer};
use moo3_sim::{CommandBuffer, StateHash};
use std::net::IpAddr;

/// A commit hash, salt or build or data id.
pub type Digest = [u8; 32];

/// Who a chat line is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipients {
    All,
    Allies,
    Enemies,
    One(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The first message on a connection, from the client.
    Hello {
        protocol: u16,
        build: Digest,
        data: Digest,
        name: String,
    },
    /// The host accepts; `client` is the id it gave the connection.
    Welcome {
        client: u8,
    },
    /// The host refuses, saying why.
    Refused {
        reason: String,
    },
    LobbyState(LobbyState),
    LobbyChoice(LobbyChoice),
    /// The host launched: each player chooses a race (the original's
    /// `ChooseRaceMP_Screen`) and sends it as a [`LobbyChoice`].
    ChooseRace,
    StartGame(StartGame),
    /// The whole game so far, as a replay: for resuming a saved game and
    /// for repairing a machine that desynced.
    Resync(Box<SaveGame>),
    Commit {
        turn: u32,
        empire: u8,
        hash: Digest,
    },
    RevealRequest {
        turn: u32,
    },
    Reveal {
        turn: u32,
        empire: u8,
        buffer: CommandBuffer,
        salt: Digest,
    },
    /// Every revealed buffer and its salt, for every machine to check and
    /// run.
    TurnOrders {
        turn: u32,
        orders: Vec<(CommandBuffer, Digest)>,
    },
    StateHash {
        turn: u32,
        hash: StateHash,
    },
    TurnOk {
        turn: u32,
    },
    PlayerLeft {
        empire: u8,
    },
    PlayerJoined {
        empire: u8,
    },
    /// From the host: it has heard nothing from `empire`'s player for a while
    /// ([`HOST_QUIET`](crate::HOST_QUIET)), or hears them again.
    PlayerQuiet {
        empire: u8,
        quiet: bool,
    },
    /// Where `empire`'s player is now, as the host sees them: they may have
    /// come back from another address than the one the game started with. A
    /// loopback address means the host's own machine.
    PlayerAt {
        empire: u8,
        ip: IpAddr,
    },
    Chat {
        to: Recipients,
        text: String,
    },
    Heartbeat {
        seq: u32,
    },
    /// The new host's empire slot.
    HostChange {
        empire: u8,
    },
    /// After turn `turn` the machine playing `empire` came out different
    /// from the host; a `Resync` follows.
    Desync {
        turn: u32,
        empire: u8,
    },
    /// A person's orders in turn `turn`'s battles, or a step of theirs in
    /// the combat scheduler (plan 4.8, [`crate::battles`]).
    BattleInput {
        turn: u32,
        orders: CommandBuffer,
        step: Option<BattleStep>,
    },
    /// The host to every machine: an empire's battle orders for turn
    /// `turn`, stamped with when they happen, to add to its orders; or news
    /// of the battles.
    BattleTick {
        turn: u32,
        orders: CommandBuffer,
        news: Option<BattleNews>,
    },
}

/// Message type numbers on the wire.
pub mod kind {
    pub const HELLO: u16 = 1;
    pub const WELCOME: u16 = 2;
    pub const REFUSED: u16 = 3;
    pub const LOBBY_STATE: u16 = 4;
    pub const LOBBY_CHOICE: u16 = 5;
    pub const START_GAME: u16 = 6;
    pub const COMMIT: u16 = 7;
    pub const REVEAL_REQUEST: u16 = 8;
    pub const REVEAL: u16 = 9;
    pub const TURN_ORDERS: u16 = 10;
    pub const STATE_HASH: u16 = 11;
    pub const TURN_OK: u16 = 12;
    pub const RESYNC: u16 = 13;
    pub const PLAYER_LEFT: u16 = 14;
    pub const PLAYER_JOINED: u16 = 15;
    pub const CHAT: u16 = 16;
    pub const HEARTBEAT: u16 = 17;
    pub const BATTLE_INPUT: u16 = 18;
    pub const BATTLE_TICK: u16 = 19;
    pub const HOST_CHANGE: u16 = 20;
    pub const DESYNC: u16 = 21;
    pub const CHOOSE_RACE: u16 = 22;
    pub const PLAYER_AT: u16 = 23;
    pub const PLAYER_QUIET: u16 = 24;
}

/// Largest body: saves in `Resync` may be large, anything else is small.
pub fn max_body(kind: u16) -> usize {
    if kind == kind::RESYNC {
        64 << 20
    } else {
        1 << 20
    }
}

fn buffer(w: &mut Writer, b: &CommandBuffer) {
    w.bytes(&b.encode());
}

fn read_buffer(r: &mut Reader) -> Result<CommandBuffer, WireError> {
    let bytes = r.bytes()?;
    CommandBuffer::decode(bytes).map_err(|e| r.err(format!("orders: {e}")))
}

impl Message {
    pub fn kind(&self) -> u16 {
        match self {
            Message::Hello { .. } => kind::HELLO,
            Message::Welcome { .. } => kind::WELCOME,
            Message::Refused { .. } => kind::REFUSED,
            Message::LobbyState(_) => kind::LOBBY_STATE,
            Message::LobbyChoice(_) => kind::LOBBY_CHOICE,
            Message::ChooseRace => kind::CHOOSE_RACE,
            Message::StartGame(_) => kind::START_GAME,
            Message::Resync(_) => kind::RESYNC,
            Message::Commit { .. } => kind::COMMIT,
            Message::RevealRequest { .. } => kind::REVEAL_REQUEST,
            Message::Reveal { .. } => kind::REVEAL,
            Message::TurnOrders { .. } => kind::TURN_ORDERS,
            Message::StateHash { .. } => kind::STATE_HASH,
            Message::TurnOk { .. } => kind::TURN_OK,
            Message::Desync { .. } => kind::DESYNC,
            Message::PlayerLeft { .. } => kind::PLAYER_LEFT,
            Message::PlayerJoined { .. } => kind::PLAYER_JOINED,
            Message::PlayerAt { .. } => kind::PLAYER_AT,
            Message::PlayerQuiet { .. } => kind::PLAYER_QUIET,
            Message::Chat { .. } => kind::CHAT,
            Message::Heartbeat { .. } => kind::HEARTBEAT,
            Message::HostChange { .. } => kind::HOST_CHANGE,
            Message::BattleInput { .. } => kind::BATTLE_INPUT,
            Message::BattleTick { .. } => kind::BATTLE_TICK,
        }
    }

    /// The body, without the frame header.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        match self {
            Message::Hello {
                protocol,
                build,
                data,
                name,
            } => {
                w.u16(*protocol);
                w.raw(build);
                w.raw(data);
                w.string(name);
            }
            Message::Welcome { client } => w.u8(*client),
            Message::Refused { reason } => w.string(reason),
            Message::LobbyState(l) => lobby::put_state(&mut w, l),
            Message::LobbyChoice(c) => lobby::put_choice(&mut w, c),
            Message::ChooseRace => {}
            Message::StartGame(g) => lobby::put_start_game(&mut w, g),
            Message::Resync(save) => w.bytes(&save.encode()),
            Message::Commit { turn, empire, hash } => {
                w.u32(*turn);
                w.u8(*empire);
                w.raw(hash);
            }
            Message::RevealRequest { turn } | Message::TurnOk { turn } => w.u32(*turn),
            Message::Desync { turn, empire } => {
                w.u32(*turn);
                w.u8(*empire);
            }
            Message::Reveal {
                turn,
                empire,
                buffer: b,
                salt,
            } => {
                w.u32(*turn);
                w.u8(*empire);
                buffer(&mut w, b);
                w.raw(salt);
            }
            Message::BattleInput { turn, orders, step } => {
                w.u32(*turn);
                buffer(&mut w, orders);
                crate::battles::put_step(&mut w, step.as_ref());
            }
            Message::BattleTick { turn, orders, news } => {
                w.u32(*turn);
                buffer(&mut w, orders);
                crate::battles::put_news(&mut w, news.as_ref());
            }
            Message::TurnOrders { turn, orders } => {
                w.u32(*turn);
                w.u32(orders.len() as u32);
                for (b, salt) in orders {
                    buffer(&mut w, b);
                    w.raw(salt);
                }
            }
            Message::StateHash { turn, hash } => {
                w.u32(*turn);
                w.u64(hash.full);
                w.u64(hash.draws);
                w.u32(hash.parts.len() as u32);
                for (name, v) in &hash.parts {
                    w.string(name);
                    w.u64(*v);
                }
                w.u32(hash.empires.len() as u32);
                for v in &hash.empires {
                    w.u64(*v);
                }
            }
            Message::PlayerLeft { empire }
            | Message::PlayerJoined { empire }
            | Message::HostChange { empire } => w.u8(*empire),
            Message::PlayerQuiet { empire, quiet } => {
                w.u8(*empire);
                w.u8(u8::from(*quiet));
            }
            Message::PlayerAt { empire, ip } => {
                w.u8(*empire);
                w.string(&ip.to_string());
            }
            Message::Chat { to, text } => {
                match to {
                    Recipients::All => w.u8(0),
                    Recipients::Allies => w.u8(1),
                    Recipients::Enemies => w.u8(2),
                    Recipients::One(e) => {
                        w.u8(3);
                        w.u8(*e);
                    }
                }
                w.string(text);
            }
            Message::Heartbeat { seq } => w.u32(*seq),
        }
        w.0
    }

    /// Decode a body of message type `kind`. Rejects trailing bytes.
    pub fn decode_body(kind: u16, body: &[u8]) -> Result<Self, WireError> {
        let mut r = Reader::new(body);
        let m = match kind {
            kind::HELLO => Message::Hello {
                protocol: r.u16()?,
                build: r.array32()?,
                data: r.array32()?,
                name: r.string()?,
            },
            kind::WELCOME => Message::Welcome { client: r.u8()? },
            kind::REFUSED => Message::Refused {
                reason: r.string()?,
            },
            kind::LOBBY_STATE => Message::LobbyState(lobby::get_state(&mut r)?),
            kind::LOBBY_CHOICE => Message::LobbyChoice(lobby::get_choice(&mut r)?),
            kind::CHOOSE_RACE => Message::ChooseRace,
            kind::START_GAME => Message::StartGame(lobby::get_start_game(&mut r)?),
            kind::RESYNC => Message::Resync(Box::new(SaveGame::decode(r.bytes()?)?)),
            kind::COMMIT => Message::Commit {
                turn: r.u32()?,
                empire: r.u8()?,
                hash: r.array32()?,
            },
            kind::REVEAL_REQUEST => Message::RevealRequest { turn: r.u32()? },
            kind::REVEAL => Message::Reveal {
                turn: r.u32()?,
                empire: r.u8()?,
                buffer: read_buffer(&mut r)?,
                salt: r.array32()?,
            },
            kind::TURN_ORDERS => {
                let turn = r.u32()?;
                // A buffer takes at least its length; a salt is 32 bytes.
                let n = r.count(4 + 32)?;
                let mut orders = Vec::with_capacity(n);
                for _ in 0..n {
                    let b = read_buffer(&mut r)?;
                    orders.push((b, r.array32()?));
                }
                Message::TurnOrders { turn, orders }
            }
            kind::STATE_HASH => {
                let turn = r.u32()?;
                let full = r.u64()?;
                let draws = r.u64()?;
                let n = r.count(4 + 8)?;
                let mut parts = Vec::with_capacity(n);
                for _ in 0..n {
                    let name = r.string()?;
                    let known = moo3_sim::state::HASH_PARTS
                        .iter()
                        .find(|p| **p == name)
                        .ok_or_else(|| r.err(format!("unknown hash part {name:?}")))?;
                    parts.push((*known, r.u64()?));
                }
                let n = r.count(8)?;
                let mut empires = Vec::with_capacity(n);
                for _ in 0..n {
                    empires.push(r.u64()?);
                }
                Message::StateHash {
                    turn,
                    hash: StateHash {
                        full,
                        parts,
                        empires,
                        draws,
                    },
                }
            }
            kind::TURN_OK => Message::TurnOk { turn: r.u32()? },
            kind::DESYNC => Message::Desync {
                turn: r.u32()?,
                empire: r.u8()?,
            },
            kind::PLAYER_LEFT => Message::PlayerLeft { empire: r.u8()? },
            kind::PLAYER_JOINED => Message::PlayerJoined { empire: r.u8()? },
            kind::PLAYER_QUIET => Message::PlayerQuiet {
                empire: r.u8()?,
                quiet: r.u8()? != 0,
            },
            kind::PLAYER_AT => {
                let empire = r.u8()?;
                let ip = r.string()?;
                let ip = ip
                    .parse()
                    .map_err(|_| r.err(format!("not an address: {ip:?}")))?;
                Message::PlayerAt { empire, ip }
            }
            kind::CHAT => {
                let to = match r.u8()? {
                    0 => Recipients::All,
                    1 => Recipients::Allies,
                    2 => Recipients::Enemies,
                    3 => Recipients::One(r.u8()?),
                    k => return Err(r.err(format!("unknown recipients {k}"))),
                };
                Message::Chat {
                    to,
                    text: r.string()?,
                }
            }
            kind::HEARTBEAT => Message::Heartbeat { seq: r.u32()? },
            kind::HOST_CHANGE => Message::HostChange { empire: r.u8()? },
            kind::BATTLE_INPUT | kind::BATTLE_TICK => {
                let turn = r.u32()?;
                let orders = read_buffer(&mut r)?;
                if kind == kind::BATTLE_INPUT {
                    let step = crate::battles::get_step(&mut r)?;
                    Message::BattleInput { turn, orders, step }
                } else {
                    let news = crate::battles::get_news(&mut r)?;
                    Message::BattleTick { turn, orders, news }
                }
            }
            k => return Err(r.err(format!("unknown message type {k}"))),
        };
        r.end()?;
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battles::{Meeting, TakesPart};
    use moo3_core::{EmpireId, StarId};
    use moo3_sim::{Command, Issuer};

    fn meeting() -> Meeting {
        Meeting {
            star: StarId(4),
            empires: [EmpireId(2), EmpireId(5)],
        }
    }

    fn orders() -> CommandBuffer {
        CommandBuffer {
            issuer: Issuer::Empire(EmpireId(2)),
            turn: 9,
            commands: vec![Command::SetName { name: "Ny".into() }, Command::Resign],
        }
    }

    fn landing() -> crate::battles::Landing {
        crate::battles::Landing {
            star: moo3_core::StarId(7),
            orbit: 3,
        }
    }

    fn all() -> Vec<Message> {
        vec![
            Message::Hello {
                protocol: 1,
                build: [1; 32],
                data: [2; 32],
                name: "cthis's PC".into(),
            },
            Message::Welcome { client: 3 },
            Message::LobbyState(crate::lobby::LobbyState {
                settings: crate::lobby::Settings {
                    galaxy: "D".into(),
                    lanes: Some("L".into()),
                    stars: None,
                    difficulty: 1,
                    events: crate::Settings::EVENTS,
                    victories: crate::Settings::VICTORIES,
                    combat_timer: crate::Settings::COMBAT_TIMER,
                    specials: 2,
                    turn_timer: Some(12),
                    combats: Some(3),
                    scheduler: Some(120),
                    edition: moo3_sim::Edition::V1_3,
                },
                slots: vec![
                    crate::lobby::Slot {
                        seat: crate::lobby::Seat::Person {
                            client: 2,
                            name: "Ann".into(),
                        },
                        race: 4,
                        start: moo3_sim::StartPreference::Inner,
                        ready: true,
                        banner: Default::default(),
                        picks: Some(vec![3, 1]),
                    },
                    crate::lobby::Slot {
                        seat: crate::lobby::Seat::Ai,
                        race: 1,
                        start: moo3_sim::StartPreference::Either,
                        ready: false,
                        banner: Default::default(),
                        picks: None,
                    },
                ],
            }),
            Message::LobbyChoice(crate::lobby::LobbyChoice {
                seat: Some(1),
                race: 2,
                start: moo3_sim::StartPreference::Outer,
                ready: true,
                name: "Testers".into(),
                banner: Default::default(),
                picks: Some(vec![0, 4]),
            }),
            Message::ChooseRace,
            Message::StartGame(crate::lobby::StartGame {
                game: "GAME1516".into(),
                settings: crate::lobby::Settings {
                    galaxy: String::new(),
                    lanes: None,
                    stars: Some(30),
                    difficulty: 4,
                    events: crate::Settings::EVENTS,
                    victories: crate::Settings::VICTORIES,
                    combat_timer: crate::Settings::COMBAT_TIMER,
                    specials: crate::Settings::SPECIALS,
                    turn_timer: crate::Settings::TURN_TIMER,
                    combats: crate::Settings::COMBATS,
                    scheduler: None,
                    edition: moo3_sim::Edition::Original,
                },
                seed: 77,
                empires: vec![moo3_sim::EmpireSetup {
                    name: "Ann".into(),
                    controller: moo3_sim::Controller::Human,
                    start: moo3_sim::StartPreference::Inner,
                    race: 4,
                    banner: Default::default(),
                    picks: Some(vec![2, 0, 5]),
                }],
                people: vec![(2, 0, "10.0.0.2:5000".into())],
            }),
            Message::Refused {
                reason: "build differs".into(),
            },
            Message::Commit {
                turn: 9,
                empire: 2,
                hash: [7; 32],
            },
            Message::RevealRequest { turn: 9 },
            Message::Reveal {
                turn: 9,
                empire: 2,
                buffer: orders(),
                salt: [5; 32],
            },
            Message::TurnOrders {
                turn: 9,
                orders: vec![
                    (orders(), [5; 32]),
                    (CommandBuffer::new(Issuer::System, 9), [0; 32]),
                ],
            },
            Message::StateHash {
                turn: 10,
                hash: StateHash {
                    full: 1,
                    parts: vec![("header", 2), ("fog", 3)],
                    empires: vec![4, 5],
                    draws: 6,
                },
            },
            Message::TurnOk { turn: 10 },
            Message::Desync {
                turn: 10,
                empire: 2,
            },
            Message::PlayerLeft { empire: 1 },
            Message::PlayerJoined { empire: 1 },
            Message::PlayerQuiet {
                empire: 2,
                quiet: true,
            },
            Message::PlayerQuiet {
                empire: 2,
                quiet: false,
            },
            Message::PlayerAt {
                empire: 1,
                ip: [10, 0, 0, 5].into(),
            },
            Message::Chat {
                to: Recipients::One(4),
                text: "hi".into(),
            },
            Message::Chat {
                to: Recipients::Allies,
                text: String::new(),
            },
            Message::Heartbeat { seq: 77 },
            Message::HostChange { empire: 3 },
            Message::BattleInput {
                turn: 9,
                orders: orders(),
                step: None,
            },
            Message::BattleInput {
                turn: 9,
                orders: orders(),
                step: Some(BattleStep::Commit(meeting(), TakesPart::Control)),
            },
            Message::BattleInput {
                turn: 9,
                orders: orders(),
                step: Some(BattleStep::Closed(meeting())),
            },
            Message::BattleInput {
                turn: 9,
                orders: orders(),
                step: Some(BattleStep::CommitGround(landing())),
            },
            Message::BattleTick {
                turn: 9,
                orders: orders(),
                news: Some(BattleNews::GroundCommitted(landing(), 2)),
            },
            Message::BattleTick {
                turn: 9,
                orders: orders(),
                news: Some(BattleNews::GroundOver(landing())),
            },
            Message::BattleTick {
                turn: 9,
                orders: orders(),
                news: Some(BattleNews::Committed(meeting(), 2)),
            },
            Message::BattleTick {
                turn: 9,
                orders: orders(),
                news: Some(BattleNews::Started(meeting(), vec![2, 3])),
            },
            Message::BattleTick {
                turn: 9,
                orders: orders(),
                news: Some(BattleNews::Settled(meeting())),
            },
            Message::BattleTick {
                turn: 9,
                orders: CommandBuffer::new(Issuer::System, 9),
                news: Some(BattleNews::PhaseOver),
            },
        ]
    }

    #[test]
    fn every_message_survives_the_wire() {
        for m in all() {
            let body = m.encode_body();
            assert_eq!(Message::decode_body(m.kind(), &body), Ok(m.clone()));
            // No prefix of a body decodes, and no body with an extra byte.
            for cut in 0..body.len() {
                assert!(
                    Message::decode_body(m.kind(), &body[..cut]).is_err(),
                    "{m:?} cut {cut}"
                );
            }
            let mut longer = body.clone();
            longer.push(0);
            assert!(Message::decode_body(m.kind(), &longer).is_err());
        }
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        assert!(Message::decode_body(99, &[]).is_err());
        assert!(Message::decode_body(kind::RESYNC, &[]).is_err());
        let mut w = Writer::default();
        w.u32(1);
        w.u64(0);
        w.u64(0);
        w.u32(1);
        w.string("nonsense");
        w.u64(0);
        w.u32(0);
        assert!(Message::decode_body(kind::STATE_HASH, &w.0).is_err());
        // A huge count with nothing behind it is refused before allocating.
        let mut w = Writer::default();
        w.u32(1);
        w.u32(u32::MAX);
        assert!(Message::decode_body(kind::TURN_ORDERS, &w.0).is_err());
    }
}
