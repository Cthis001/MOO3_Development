//! The smaller sections of a save, read whole: everything but the galaxy,
//! the players and technology. Each reader follows the original's, named
//! by its address; `docs/reverse-engineering/save-files.md` has the
//! layouts. Fields whose meaning is not traced keep the name of where the
//! original puts them (`field_0c` is `+0xc` of the object).
//!
//! Fixed-point numbers are kept raw (`0x10000` is 1).

use super::{Reader, Save};
use crate::error::Result;

/// A modifier (`tModifierTag`, read by `0x4181b0`): a tag, a value and an
/// operator (`0x418100`), and a second 8-byte part.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifier {
    pub tag: u64,
    pub value: i64,
    pub op: u8,
    pub field_20: u64,
}

pub(crate) fn modifier(r: &mut Reader) -> Result<Modifier> {
    Ok(Modifier {
        tag: r.u64()?,
        value: r.fixed()?,
        op: r.u8()?,
        field_20: r.u64()?,
    })
}

/// A tag and value without the modifier's second part
/// (`tTagValueOperator`, `0x418100`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TagValue {
    pub tag: u64,
    pub value: i64,
    pub op: u8,
}

pub(crate) fn tag_value(r: &mut Reader) -> Result<TagValue> {
    Ok(TagValue {
        tag: r.u64()?,
        value: r.fixed()?,
        op: r.u8()?,
    })
}

fn modifiers(r: &mut Reader) -> Result<Vec<Modifier>> {
    r.list8(modifier)
}

/// The game state (`GAMMGRSV`, `0x602950`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameManager {
    pub field_08: u16,
    /// The turn.
    pub turn: u16,
    /// `+0xc` to `+0x20`; the last three are the game's random seeds.
    pub numbers: [i32; 6],
    pub field_28: i64,
    pub flags: [u8; 3],
}

fn game_manager(r: &mut Reader) -> Result<GameManager> {
    r.version()?;
    Ok(GameManager {
        field_08: r.u16()?,
        turn: r.u16()?,
        numbers: r.array(|r| r.i32())?,
        field_28: r.fixed()?,
        flags: r.array(|r| r.u8())?,
    })
}

/// One species (`SPECIESV`, `0x6cbbf0`; each read by `0x60ff60`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Species {
    pub id: i16,
    pub bytes: [u8; 11],
    pub fixed: [i64; 3],
    pub field_28: i32,
    pub field_30: i64,
    pub modifiers: Vec<Modifier>,
    pub field_48: u64,
    pub name: String,
    pub field_6c: Vec<u64>,
    pub field_78: Vec<u64>,
}

fn species(r: &mut Reader) -> Result<Vec<Species>> {
    let mut out = Vec::new();
    loop {
        let id = r.i16()?;
        if id == -1 {
            return Ok(out);
        }
        r.version()?;
        out.push(Species {
            id,
            bytes: r.array(|r| r.u8())?,
            fixed: r.array(|r| r.fixed())?,
            field_28: r.i32()?,
            field_30: r.fixed()?,
            modifiers: modifiers(r)?,
            field_48: r.u64()?,
            name: r.string()?,
            field_6c: r.list32(|r| r.u64())?,
            field_78: r.list32(|r| r.u64())?,
        });
    }
}

/// One turn's ratings in the power graph (`tPowerGraphEntry`, `0x60dde0`),
/// each by empire slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerEntry {
    pub field_08: [i64; 32],
    pub field_108: [u8; 32],
    pub field_128: [u8; 32],
    pub field_148: [u32; 32],
    pub field_1c8: [u8; 32],
    pub field_1e8: [i64; 32],
}

/// An empire as the power graph lists it (`0x60df20`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerEmpire {
    pub name: String,
    pub field_1c: u32,
    pub field_20: u8,
    pub field_21: u8,
    pub field_22: u16,
    pub field_24: u8,
    pub field_28: [u32; 4],
}

/// The power ratings (`POWERGSV`, `tPowerGraph` slot 1, `0x60e050`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerGraph {
    pub entries: Vec<PowerEntry>,
    pub empires: Vec<PowerEmpire>,
}

fn power_graph(r: &mut Reader) -> Result<PowerGraph> {
    r.version()?;
    let entries = r.list32(|r| {
        r.version()?;
        Ok(PowerEntry {
            field_08: r.array(|r| r.fixed())?,
            field_108: r.array(|r| r.u8())?,
            field_128: r.array(|r| r.u8())?,
            field_148: r.array(|r| r.u32())?,
            field_1c8: r.array(|r| r.u8())?,
            field_1e8: r.array(|r| r.fixed())?,
        })
    })?;
    let empires = r.list32(|r| {
        r.version()?;
        Ok(PowerEmpire {
            name: r.string()?,
            field_1c: r.u32()?,
            field_20: r.u8()?,
            field_21: r.u8()?,
            field_22: r.u16()?,
            field_24: r.u8()?,
            field_28: r.array(|r| r.u32())?,
        })
    })?;
    Ok(PowerGraph { entries, empires })
}

/// What a leader record has in common (`0x606dc0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaderBase {
    pub field_04: u8,
    pub field_06: u16,
    pub field_08: u32,
    pub field_0c: u8,
}

/// A leader record (`0x68e5b0`): a class letter, then its reader (slot
/// 34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leader {
    /// `F`, `tLeaderFB` (`0x607290`).
    Fb(LeaderBase),
    /// `L`, `tLeaderMain` (`0x6070c0`).
    Main {
        base: LeaderBase,
        names: [String; 5],
        numbers: [u32; 4],
        bytes: [u8; 3],
        values: Vec<TagValue>,
    },
    /// `E`, `tLeaderEntourage` (`0x606e50`).
    Entourage {
        base: LeaderBase,
        field_18: u64,
        name: String,
        field_38: u64,
        field_40: [u64; 3],
        texts: [String; 4],
        field_68: [u8; 2],
        modifiers: Vec<Modifier>,
    },
}

fn leader_base(r: &mut Reader) -> Result<LeaderBase> {
    r.version()?;
    Ok(LeaderBase {
        field_04: r.u8()?,
        field_06: r.u16()?,
        field_08: r.u32()?,
        field_0c: r.u8()?,
    })
}

/// A leader, or none: any other letter is a byte for none.
pub(crate) fn leader(r: &mut Reader) -> Result<Option<Leader>> {
    Ok(match r.u8()? {
        b'F' => {
            r.version()?;
            Some(Leader::Fb(leader_base(r)?))
        }
        b'L' => {
            r.version()?;
            let base = leader_base(r)?;
            let names = [
                r.string()?,
                r.string()?,
                r.string()?,
                r.string()?,
                r.string()?,
            ];
            Some(Leader::Main {
                base,
                names,
                numbers: r.array(|r| r.u32())?,
                bytes: r.array(|r| r.u8())?,
                values: r.list8(tag_value)?,
            })
        }
        b'E' => {
            r.version()?;
            let base = leader_base(r)?;
            let field_18 = r.u64()?;
            let name = r.string()?;
            let field_38 = r.u64()?;
            let field_40 = r.array(|r| r.u64())?;
            let texts = [r.ascii()?, r.ascii()?, r.ascii()?, r.ascii()?];
            Some(Leader::Entourage {
                base,
                field_18,
                name,
                field_38,
                field_40,
                texts,
                field_68: r.array(|r| r.u8())?,
                modifiers: modifiers(r)?,
            })
        }
        _ => None,
    })
}

/// Something one side of a diplomatic deal gives (`0x5b92a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeItem {
    /// 0 money, 2 a planet, 3 a technology, 4 a pronouncement, 5 one
    /// about a third party; 1 has no class and nothing more.
    pub kind: u32,
    /// `0x5f6380`'s three numbers.
    pub base: [u32; 3],
    /// The planet, pronouncement or third party; the technology's tag.
    pub value: u64,
    /// A third-party pronouncement's byte.
    pub field_14: u8,
}

fn exchange_item(r: &mut Reader) -> Result<Option<ExchangeItem>> {
    if r.peek()? == 0xff {
        r.u8()?;
        return Ok(None);
    }
    let kind = r.u32()?;
    let mut item = ExchangeItem {
        kind,
        base: [0; 3],
        value: 0,
        field_14: 0,
    };
    if kind == 1 {
        return Ok(Some(item));
    }
    r.version()?;
    r.version()?;
    item.base = r.array(|r| r.u32())?;
    match kind {
        0 => {}
        2 | 4 => item.value = u64::from(r.u32()?),
        3 => item.value = r.u64()?,
        5 => {
            item.value = u64::from(r.u32()?);
            item.field_14 = r.u8()?;
        }
        k => return Err(r.bad(&format!("exchange item kind {k}"))),
    }
    Ok(Some(item))
}

fn three_items(r: &mut Reader) -> Result<[Option<ExchangeItem>; 3]> {
    Ok([exchange_item(r)?, exchange_item(r)?, exchange_item(r)?])
}

/// What every diplomatic message has (`0x5d6d00`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageBase {
    pub field_04: u32,
    pub field_08: u8,
    pub field_09: u8,
    pub field_0c: [u32; 3],
    pub modifiers: [Vec<Modifier>; 4],
    /// A counter-offer's three items (`tCounterOffer`, `0x5f63f0`).
    pub counter: Option<[Option<ExchangeItem>; 3]>,
}

/// The rest of a message, by its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageBody {
    /// Treaties, cease-fires and the like: nothing more.
    Plain,
    /// Attaboys, warnings, sanctions and embargoes (`0x5d7390`): a byte,
    /// and for threats and tribute a number.
    Note { field_4c: u8, field_50: Option<u32> },
    /// Trade and research agreements (`0x5d73d0`).
    Agreement { field_4c: u32, field_50: i64 },
    /// Gifts and deals (`0x5d7420`): what each side gives, and for a
    /// demanded gift a number.
    Deal(Box<Deal>),
    /// A surrender, with the tribute it carries once accepted (`+0x4c`, a
    /// `Pay Tribute` made by its slot 4).
    Surrender(Option<Box<Message>>),
    /// An alliance's call to arms.
    Obligation(u8),
}

/// What each side of a gift or deal gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deal {
    pub give: [Option<ExchangeItem>; 3],
    pub take: [Option<ExchangeItem>; 3],
    pub field_64: Option<u32>,
}

/// A diplomatic message (`0x5b5a10`): its kind (1 to 33), then its
/// class's reader (slot 25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub kind: u32,
    pub base: MessageBase,
    pub body: MessageBody,
}

fn message_base(r: &mut Reader) -> Result<MessageBase> {
    r.version()?;
    let field_04 = r.u32()?;
    let field_08 = r.u8()?;
    let field_09 = r.u8()?;
    let field_0c = r.array(|r| r.u32())?;
    let modifiers = [modifiers(r)?, modifiers(r)?, modifiers(r)?, modifiers(r)?];
    let counter = if r.u8()? != 0 {
        r.version()?;
        Some(three_items(r)?)
    } else {
        None
    };
    Ok(MessageBase {
        field_04,
        field_08,
        field_09,
        field_0c,
        modifiers,
        counter,
    })
}

pub(crate) fn message(r: &mut Reader) -> Result<Message> {
    let kind = r.u32()?;
    r.version()?;
    // Kinds 7, 26 and 30 are kinds 8, 25 and 29 with a version byte more.
    if matches!(kind, 7 | 26 | 30) {
        r.version()?;
    }
    let note = |r: &mut Reader, more: bool| -> Result<(MessageBase, MessageBody)> {
        r.version()?;
        let base = message_base(r)?;
        let field_4c = r.u8()?;
        let field_50 = if more { Some(r.u32()?) } else { None };
        Ok((base, MessageBody::Note { field_4c, field_50 }))
    };
    let (base, body) = match kind {
        1..=2 | 4..=14 => note(r, false)?,
        3 | 15 => note(r, true)?,
        16..=18 | 21..=23 => (message_base(r)?, MessageBody::Plain),
        19 | 20 => {
            let base = message_base(r)?;
            let answers = if r.u8()? != 0 {
                Some(Box::new(message(r)?))
            } else {
                None
            };
            (base, MessageBody::Surrender(answers))
        }
        24 => (message_base(r)?, MessageBody::Obligation(r.u8()?)),
        25..=30 => {
            r.version()?;
            let base = message_base(r)?;
            let field_4c = r.u32()?;
            let field_50 = r.fixed()?;
            (base, MessageBody::Agreement { field_4c, field_50 })
        }
        31..=33 => {
            r.version()?;
            let base = message_base(r)?;
            let give = three_items(r)?;
            let take = three_items(r)?;
            let field_64 = if kind == 32 { Some(r.u32()?) } else { None };
            (
                base,
                MessageBody::Deal(Box::new(Deal {
                    give,
                    take,
                    field_64,
                })),
            )
        }
        k => return Err(r.bad(&format!("diplomatic message kind {k}"))),
    };
    Ok(Message { kind, base, body })
}

fn maybe_message(r: &mut Reader) -> Result<Option<Message>> {
    if r.u8()? != 0 {
        message(r).map(Some)
    } else {
        Ok(None)
    }
}

/// One side's view of a relation (`0x5d0ca0`, through `0x5b54e0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stance {
    pub field_00: [u16; 16],
    pub field_20: u8,
    pub field_24: [u32; 2],
    pub field_2c: [u16; 2],
    pub field_30: u32,
    pub field_38: [i64; 2],
    pub leader: Option<Leader>,
    pub field_50: Vec<Message>,
    pub field_5c: Vec<Message>,
    pub field_64: u32,
    pub modifiers: Vec<Modifier>,
    pub field_74: [u32; 2],
    pub field_7c: i64,
    pub field_88: [u32; 2],
}

fn stance(r: &mut Reader) -> Result<Stance> {
    r.version()?;
    Ok(Stance {
        field_00: r.array(|r| r.u16())?,
        field_20: r.u8()?,
        field_24: r.array(|r| r.u32())?,
        field_2c: r.array(|r| r.u16())?,
        field_30: r.u32()?,
        field_38: r.array(|r| r.fixed())?,
        // A new relation has this part, so its leader is read.
        leader: leader(r)?,
        field_50: r.list8(message)?,
        field_5c: r.list8(message)?,
        field_64: r.u32()?,
        modifiers: modifiers(r)?,
        field_74: r.array(|r| r.u32())?,
        field_7c: r.fixed()?,
        field_88: r.array(|r| r.u32())?,
    })
}

/// The relation between two empires (`0x5d1150`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    /// The two empires' slots.
    pub between: (u8, u8),
    pub field_08: [u32; 2],
    pub field_10: [u16; 5],
    pub field_1c: Option<Message>,
    pub field_24: Vec<Message>,
    pub field_2c: Option<Message>,
    pub field_30: Option<Message>,
    pub field_38: Vec<Message>,
    pub stances: [Stance; 2],
    pub modifiers: Vec<Modifier>,
    pub field_170: i64,
}

fn relations(r: &mut Reader) -> Result<Vec<Relation>> {
    r.list8(|r| {
        let key = r.u16()?;
        r.version()?;
        let field_08 = r.array(|r| r.u32())?;
        let field_10 = r.array(|r| r.u16())?;
        let field_1c = maybe_message(r)?;
        let field_24 = r.list8(message)?;
        let field_2c = maybe_message(r)?;
        let field_30 = maybe_message(r)?;
        let field_38 = r.list8(message)?;
        let stances = [stance(r)?, stance(r)?];
        Ok(Relation {
            between: ((key >> 8) as u8, key as u8),
            field_08,
            field_10,
            field_1c,
            field_24,
            field_2c,
            field_30,
            field_38,
            stances,
            modifiers: modifiers(r)?,
            field_170: r.fixed()?,
        })
    })
}

/// A law or bill before the senate (`0x5c4770`: a class letter, then its
/// reader, slot 9, around `0x6086c0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SenateItem {
    /// `L` law, `M` membership, `C` commendation, `c` condemnation, `P`
    /// punishment, `E` sanctions, `e` embargo, `R` reduced membership,
    /// `I` isolation, `X` expulsion, `w` limited war, `W` total war, `p`
    /// ending a punishment, `S` the president.
    pub kind: char,
    /// `+0x04`: 1 for a proposal, 0 for a law.
    pub field_04: u32,
    /// `+0x08` the title's string id and `+0x10` the bill's id (a law's
    /// `Orion Senate Laws` row id, such as `SenLaw21`), each 8 bytes
    /// written back to front: see [`SenateItem::id`].
    pub field_08: [u64; 2],
    /// `+0x18` the proposer's and `+0x19` the seconder's slot (`0xff`
    /// none).
    pub field_18: [u8; 2],
    /// `+0x1c`: the stage (0 proposed, 1 waiting for a second, 2 and on
    /// voted).
    pub field_1c: u32,
    /// Each slot's vote (2 against, 3 for).
    pub votes: [u32; 32],
    /// `+0xa0`, `+0xa2` the votes for and against when counted, `+0xa4`
    /// a law's turns.
    pub field_a0: [u16; 3],
    pub field_a8: [u32; 2],
    /// `+0xb0`: the slot a proposal is about (`0xff` none).
    pub field_b0: u64,
    /// A membership's or an ended punishment's empire.
    pub field_b8: Option<u32>,
}

impl SenateItem {
    /// The bill's id (`+0x10`), such as `SenLaw21`.
    pub fn id(&self) -> String {
        tag_text(self.field_08[1])
    }

    /// The title's string id (`+0x08`), such as `LW21TITL`.
    pub fn title(&self) -> String {
        tag_text(self.field_08[0])
    }
}

/// An 8-byte id as the original writes it: its characters last to first.
pub fn tag_text(v: u64) -> String {
    v.to_le_bytes()
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .collect()
}

fn senate_item(r: &mut Reader) -> Result<SenateItem> {
    let kind = char::from(r.u8()?);
    r.version()?;
    r.version()?;
    Ok(SenateItem {
        kind,
        field_04: r.u32()?,
        field_08: r.array(|r| r.u64())?,
        field_18: r.array(|r| r.u8())?,
        field_1c: r.u32()?,
        votes: r.array(|r| r.u32())?,
        field_a0: r.array(|r| r.u16())?,
        field_a8: r.array(|r| r.u32())?,
        field_b0: r.u64()?,
        field_b8: if matches!(kind, 'M' | 'p') {
            Some(r.u32()?)
        } else {
            None
        },
    })
}

/// The Orion Senate (`ORNSENSV`, `0x5c1a50` then `0x608cc0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Senate {
    pub field_00: u8,
    /// Each member's two numbers (`0x608c70`).
    pub members: Vec<(u32, u32)>,
    pub field_10: u8,
    /// The bills before the senate (`+0x18`), a law the senate put
    /// forward among them.
    pub bills: Vec<Option<SenateItem>>,
    /// The laws in force (`+0x24`).
    pub laws: Vec<Option<SenateItem>>,
    pub field_2c: u16,
    pub field_2e: u8,
    pub field_34: Vec<u32>,
    pub field_3c: u32,
    pub field_40: u8,
    pub field_48: Vec<u32>,
    pub field_50: u32,
    pub field_54: u32,
}

fn senate(r: &mut Reader) -> Result<Senate> {
    r.version()?;
    r.version()?;
    let field_00 = r.u8()?;
    let members = r.list8(|r| {
        r.version()?;
        Ok((r.u32()?, r.u32()?))
    })?;
    let field_10 = r.u8()?;
    let item = |r: &mut Reader| -> Result<Option<SenateItem>> {
        if r.u8()? != 0 {
            senate_item(r).map(Some)
        } else {
            Ok(None)
        }
    };
    // `+0x18` the bills before the senate, then `+0x24` the laws in
    // force.
    let bills = r.list8(item)?;
    let laws = r.list8(item)?;
    Ok(Senate {
        field_00,
        members,
        field_10,
        bills,
        laws,
        field_2c: r.u16()?,
        field_2e: r.u8()?,
        field_34: r.list8(|r| r.u32())?,
        field_3c: r.u32()?,
        field_40: r.u8()?,
        field_48: r.list8(|r| r.u32())?,
        field_50: r.u32()?,
        field_54: r.u32()?,
    })
}

/// The leader history (`LDRHSTSV`, `0x691fc0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderHistory {
    pub leaders: Vec<u32>,
    /// Three numbers for `0x6f65f0` (a random draw's state).
    pub field_tail: [u32; 3],
}

fn leader_history(r: &mut Reader) -> Result<LeaderHistory> {
    Ok(LeaderHistory {
        leaders: r.list32(|r| r.u32())?,
        field_tail: r.array(|r| r.u32())?,
    })
}

/// One Antaran artifact (`0x5cfa00`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// Someone has taken it (`+0`).
    pub taken: u32,
    /// Its technology (`+0x08`), `AntarX01` to `AntarX05`.
    pub technology: u64,
    /// The empire slots that have it (`+0x14`), 255 for a Guardian's.
    pub holders: Vec<u8>,
}

/// The Antarans (`ANTARXSV`, `0x5cfad0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antarans {
    pub artifacts: Vec<Artifact>,
    pub field_last: u8,
}

fn antarans(r: &mut Reader) -> Result<Antarans> {
    r.version()?;
    let artifacts = r.list8(|r| {
        r.version()?;
        Ok(Artifact {
            taken: r.u32()?,
            technology: r.u64()?,
            holders: r.list32(|r| r.u8())?,
        })
    })?;
    Ok(Antarans {
        artifacts,
        field_last: r.u8()?,
    })
}

/// What a random event does (`0x67ea40`: a class tag from the table at
/// `0x9274d8`, then its reader, slot 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    /// The class tag, such as `EvEmpMod`.
    pub tag: String,
    /// The event's name (`tEventSpyEffect`, `0x5f4830`).
    pub name: String,
    pub body: EffectBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectBody {
    /// Modifiers on an empire, sector, system or planet.
    Modifiers {
        target: u32,
        modifiers: Vec<Modifier>,
    },
    /// Modifiers on a leader.
    Leader {
        field_08: [u8; 2],
        modifiers: Vec<Modifier>,
    },
    /// Research, buildings, ships and troops: a byte and a number.
    Unit { field_08: u8, field_0c: u32 },
    /// Collateral damage.
    Collateral { field_08: u8, field_0c: [u32; 2] },
    /// A stolen technology.
    Steal([u8; 2]),
    /// An entourage leader.
    Entourage(u8),
}

fn effect(r: &mut Reader) -> Result<Effect> {
    let tag = r.tag()?;
    r.version()?;
    let wrapped = matches!(
        tag.as_str(),
        "EvEmpMod"
            | "EvSctMod"
            | "EvSysMod"
            | "EvPltMod"
            | "EvShADly"
            | "EvShRDly"
            | "EvShADes"
            | "EvShRDes"
            | "EvGrADly"
            | "EvGrRDly"
            | "EvGrADes"
            | "EvGrRDes"
    );
    if wrapped {
        r.version()?;
    }
    r.version()?;
    let name = r.ascii()?;
    let body = match tag.as_str() {
        "EvEmpMod" | "EvSctMod" | "EvSysMod" | "EvPltMod" => EffectBody::Modifiers {
            target: r.u32()?,
            modifiers: modifiers(r)?,
        },
        "EvLdrMod" => EffectBody::Leader {
            field_08: r.array(|r| r.u8())?,
            modifiers: modifiers(r)?,
        },
        "EvCollat" => EffectBody::Collateral {
            field_08: r.u8()?,
            field_0c: r.array(|r| r.u32())?,
        },
        "EvTechXf" => EffectBody::Steal(r.array(|r| r.u8())?),
        "EvLdrEnt" => EffectBody::Entourage(r.u8()?),
        "EvResApp" | "EvResFld" | "EvResSab" | "EvBldDes" => EffectBody::Unit {
            field_08: r.u8()?,
            field_0c: r.u32()?,
        },
        _ if wrapped => EffectBody::Unit {
            field_08: r.u8()?,
            field_0c: r.u32()?,
        },
        t => return Err(r.bad(&format!("event effect {t}"))),
    };
    Ok(Effect { tag, name, body })
}

/// A random event under way (`tRandomEvent` slot 1, `0x7b9bd0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub field_04: u32,
    pub field_08: u32,
    pub field_0c: u8,
    pub effects: Vec<Effect>,
    pub field_1c: u8,
}

/// The events (`EVENTSSV`, `0x6bb230`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Events {
    pub field_global: u32,
    pub events: Vec<Event>,
}

fn events(r: &mut Reader) -> Result<Events> {
    let field_global = r.u32()?;
    let events = r.list8(|r| {
        r.version()?;
        Ok(Event {
            field_04: r.u32()?,
            field_08: r.u32()?,
            field_0c: r.u8()?,
            effects: r.list8(effect)?,
            field_1c: r.u8()?,
        })
    })?;
    Ok(Events {
        field_global,
        events,
    })
}

/// A note one empire keeps (`0x617e40`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub key: String,
    pub texts: [String; 3],
    pub field_4c: u32,
    pub field_50: u32,
    pub field_58: u64,
    pub field_60: u8,
}

/// The data kept outside the turn hash (`NOSYNCSV`, `0x4aca00`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSync {
    /// Each empire slot's notes, in groups by an 8-byte key (`0x55df50`).
    pub notes: Vec<Vec<(u64, Vec<Note>)>>,
    /// `0x4aed60`: a number and a byte for each player.
    pub field_02: u16,
    pub players: Vec<u8>,
    /// A last byte, present when 0 or 1: the Colonization policy (the
    /// game's `+0x48`, order 80), 1 for on.
    pub colonization: Option<u8>,
}

fn no_sync(r: &mut Reader) -> Result<NoSync> {
    let mut notes = Vec::with_capacity(32);
    for _ in 0..32 {
        notes.push(r.list32(|r| {
            let key = r.u64()?;
            let list = r.list32(|r| {
                r.version()?;
                Ok(Note {
                    key: r.ascii()?,
                    texts: [r.string()?, r.string()?, r.string()?],
                    field_4c: r.u32()?,
                    field_50: r.u32()?,
                    field_58: r.u64()?,
                    field_60: r.u8()?,
                })
            })?;
            Ok((key, list))
        })?);
    }
    let field_02 = r.u16()?;
    let players = r.list8(|r| r.u8())?;
    let colonization = match r.peek() {
        Ok(b @ (0 | 1)) => {
            r.u8()?;
            Some(b)
        }
        _ => None,
    };
    Ok(NoSync {
        notes,
        field_02,
        players,
        colonization,
    })
}

/// One line of the situation report (`0x588430`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitRepItem {
    pub kind: String,
    pub field_08: u64,
    pub field_10: u64,
    pub texts: [String; 4],
    pub field_last: u8,
}

/// The situation report (`SITREPSV`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitRep {
    pub field_global: u16,
    pub items: Vec<SitRepItem>,
}

fn sit_rep(r: &mut Reader) -> Result<SitRep> {
    let field_global = r.u16()?;
    let items = r.list32(|r| {
        Ok(SitRepItem {
            kind: r.ascii()?,
            field_08: r.u64()?,
            field_10: r.u64()?,
            texts: [r.string()?, r.string()?, r.string()?, r.string()?],
            field_last: r.u8()?,
        })
    })?;
    Ok(SitRep {
        field_global,
        items,
    })
}

/// Every small section of a save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmallSections {
    pub species: Vec<Species>,
    pub power: PowerGraph,
    pub game: GameManager,
    pub relations: Vec<Relation>,
    pub senate: Senate,
    pub leader_history: LeaderHistory,
    pub antarans: Antarans,
    pub events: Events,
    pub no_sync: NoSync,
    /// The Master's notes (`MASTERSV`, `0x4ed810`): each note's number
    /// (its row in `MastersNotes.txt`, from 1) and whether the player has
    /// seen it.
    pub master: Vec<(u32, bool)>,
    pub sit_rep: SitRep,
}

/// Reads section `tag` whole with `f`: an error if it is missing or `f`
/// leaves bytes unread.
pub(crate) fn whole<T>(
    save: &Save,
    file: &str,
    tag: &str,
    f: impl FnOnce(&mut Reader) -> Result<T>,
) -> Result<T> {
    let bytes = save
        .section(tag)
        .ok_or_else(|| Reader::new(file, &[]).bad(&format!("no {tag} section")))?;
    let mut r = Reader::new(file, bytes);
    let v = f(&mut r)?;
    r.end(tag)?;
    Ok(v)
}

impl Save<'_> {
    /// The turn it was saved on, counted from 1, without reading the other
    /// sections.
    pub fn turn(&self, file: &str) -> Result<u16> {
        Ok(whole(self, file, "GAMMGRSV", game_manager)?.turn)
    }

    /// Reads every section but the galaxy, the players and technology.
    pub fn small_sections(&self, file: &str) -> Result<SmallSections> {
        Ok(SmallSections {
            species: whole(self, file, "SPECIESV", species)?,
            power: whole(self, file, "POWERGSV", power_graph)?,
            game: whole(self, file, "GAMMGRSV", game_manager)?,
            relations: whole(self, file, "FRGNRLSV", relations)?,
            senate: whole(self, file, "ORNSENSV", senate)?,
            leader_history: whole(self, file, "LDRHSTSV", leader_history)?,
            antarans: whole(self, file, "ANTARXSV", antarans)?,
            events: whole(self, file, "EVENTSSV", events)?,
            no_sync: whole(self, file, "NOSYNCSV", no_sync)?,
            master: whole(self, file, "MASTERSV", |r| {
                r.list32(|r| Ok((r.u32()?, r.u8()? != 0)))
            })?,
            sit_rep: whole(self, file, "SITREPSV", sit_rep)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<T>(bytes: &[u8], f: impl FnOnce(&mut Reader) -> Result<T>) -> T {
        let mut r = Reader::new("test", bytes);
        let v = f(&mut r).unwrap();
        r.end("test").unwrap();
        v
    }

    #[test]
    fn a_game_manager_reads() {
        let mut b = vec![0xc1, 0, 11, 0, 6];
        for i in 0..6 {
            b.extend((i * 3i32).to_be_bytes());
        }
        b.extend((0x18000i64).to_be_bytes());
        b.extend([1, 0, 1]);
        let g = read(&b, game_manager);
        assert_eq!(g.turn, 6);
        assert_eq!(g.numbers[5], 15);
        assert_eq!(g.field_28, 0x18000);
        assert_eq!(g.flags, [1, 0, 1]);
    }

    #[test]
    fn a_leader_letter_picks_its_class_and_anything_else_is_none() {
        assert_eq!(read(&[0xff], leader), None);
        let b = [b'F', 0xc1, 0xc1, 4, 0, 6, 0, 0, 0, 9, 1];
        let l = read(&b, leader);
        assert_eq!(
            l,
            Some(Leader::Fb(LeaderBase {
                field_04: 4,
                field_06: 6,
                field_08: 9,
                field_0c: 1
            }))
        );
    }

    #[test]
    fn an_exchange_item_or_none() {
        assert_eq!(read(&[0xff], exchange_item), None);
        let mut b = 3u32.to_be_bytes().to_vec();
        b.extend([0xc1, 0xc1]);
        for v in [1u32, 2, 3] {
            b.extend(v.to_be_bytes());
        }
        b.extend(0x1234u64.to_be_bytes());
        let i = read(&b, exchange_item).unwrap();
        assert_eq!((i.kind, i.base, i.value), (3, [1, 2, 3], 0x1234));
    }

    #[test]
    fn a_message_of_an_unknown_kind_is_an_error() {
        let b = 99u32.to_be_bytes();
        let mut r = Reader::new("test", &b);
        assert!(message(&mut r).is_err());
    }
}
