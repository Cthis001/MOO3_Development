//! The players section (`PLAYERSV`, `0x6b4150`): every empire with its
//! budget, offices, leaders, spies, ship designs and AI memory, and under
//! it its sectors, their systems and planets, ships and task forces. See
//! `docs/reverse-engineering/save-files.md`.
//!
//! Fixed-point numbers are kept raw (`0x10000` is 1). Fields whose
//! meaning is not traced keep the name of where the original puts them.

use super::galaxy::{flu, unit, Flu, Slot, Unit};
use super::small::{leader, modifier, tag_value, Leader, Modifier, TagValue};
use super::{Reader, Save};
use crate::error::Result;

/// A list the original fills by index: a capacity, then each entry's
/// index and the entry, until an index of -1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexed<T> {
    pub capacity: u32,
    pub items: Vec<(i32, T)>,
}

fn indexed<T>(r: &mut Reader, mut f: impl FnMut(&mut Reader) -> Result<T>) -> Result<Indexed<T>> {
    let capacity = r.u32()?;
    let mut items = Vec::new();
    loop {
        let i = r.i32()?;
        if i < 0 {
            return Ok(Indexed { capacity, items });
        }
        items.push((i, f(r)?));
    }
}

/// Entries by a byte index until the byte `0xff`, which is read too.
fn until_ff<T>(
    r: &mut Reader,
    mut f: impl FnMut(&mut Reader) -> Result<T>,
) -> Result<Vec<(u8, T)>> {
    let mut items = Vec::new();
    loop {
        let i = r.u8()?;
        if i == 0xff {
            return Ok(items);
        }
        items.push((i, f(r)?));
    }
}

/// A list by byte index: a capacity, then each entry's index byte and
/// the entry, until the byte `0xff`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteIndexed<T> {
    pub capacity: u8,
    pub items: Vec<(u8, T)>,
}

fn byte_indexed<T>(
    r: &mut Reader,
    f: impl FnMut(&mut Reader) -> Result<T>,
) -> Result<ByteIndexed<T>> {
    let capacity = r.u8()?;
    Ok(ByteIndexed {
        capacity,
        items: until_ff(r, f)?,
    })
}

fn pair(r: &mut Reader) -> Result<(u8, u8)> {
    Ok((r.u8()?, r.u8()?))
}

/// One of the AI's trade records (`0x5cf440`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub tags: [u64; 5],
    pub field_28: i32,
    /// Only when `field_28` is above 0: a 4-byte length and the bytes.
    pub data: Vec<u8>,
    pub field_30: u32,
    pub field_34: u8,
    pub field_38: [u32; 2],
    pub field_40: [i64; 2],
    pub field_50: [u8; 2],
}

fn trade(r: &mut Reader) -> Result<Trade> {
    r.version()?;
    let tags = r.array(|r| r.u64())?;
    let field_28 = r.i32()?;
    let data = if field_28 > 0 {
        let n = r.u32()? as usize;
        r.bytes(n)?.to_vec()
    } else {
        Vec::new()
    };
    Ok(Trade {
        tags,
        field_28,
        data,
        field_30: r.u32()?,
        field_34: r.u8()?,
        field_38: r.array(|r| r.u32())?,
        field_40: r.array(|r| r.fixed())?,
        field_50: r.array(|r| r.u8())?,
    })
}

/// `tAICommerce` (`0x5cd8e0`): what every unit's AI part reads.
fn commerce(r: &mut Reader) -> Result<Vec<Trade>> {
    r.version()?;
    r.list32(trade)
}

/// A target the AI's military keeps (`0x5ce530`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub field_04: [u8; 3],
    pub field_08: u32,
    pub field_0c: u8,
    pub field_10: u32,
    pub field_14: [u8; 3],
    pub field_18: u32,
}

/// A planet the empire wants a colony or an outpost on, which its military
/// keeps (`0x5ce630`, `0x5ce690`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// The planet: its star, its orbit and a third byte.
    pub planet: [u8; 3],
    /// For a colony, how much of the settlers wanted is there or on its
    /// way, in percent; below 100 more are sent. For an outpost, 0 while a
    /// ship is wanted and 1 once one goes.
    pub sent: u8,
}

fn mark(r: &mut Reader) -> Result<Mark> {
    r.version()?;
    Ok(Mark {
        planet: r.array(|r| r.u8())?,
        sent: r.u8()?,
    })
}

/// `tAIMilitary` (slot 17, `0x5ceb20`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiMilitary {
    pub commerce: Vec<Trade>,
    pub field_a: u32,
    pub tagged: Vec<(u64, u32)>,
    /// A list of numbers for each of the 32 empire slots.
    pub by_empire: Vec<Vec<u32>>,
    pub targets: Indexed<Target>,
    /// The colony targets (`+0x1dc`), then the outpost targets (`+0x1e8`).
    pub marks: [Vec<Mark>; 2],
    pub field_b: [u32; 32],
    pub tags: Vec<u64>,
    /// `+0x27c`: the slot of the empire the New Orions mean to punish, 0
    /// for none (and for every other empire).
    pub smackdown: u8,
}

fn ai_military(r: &mut Reader) -> Result<AiMilitary> {
    r.version()?;
    let commerce = commerce(r)?;
    let field_a = r.u32()?;
    let tagged = r.list32(|r| Ok((r.u64()?, r.u32()?)))?;
    let by_empire = r.list(32, |r| r.list32(|r| r.u32()))?;
    let targets = indexed(r, |r| {
        r.version()?;
        Ok(Target {
            field_04: r.array(|r| r.u8())?,
            field_08: r.u32()?,
            field_0c: r.u8()?,
            field_10: r.u32()?,
            field_14: r.array(|r| r.u8())?,
            field_18: r.u32()?,
        })
    })?;
    let marks = [r.list32(mark)?, r.list32(mark)?];
    Ok(AiMilitary {
        commerce,
        field_a,
        tagged,
        by_empire,
        targets,
        marks,
        field_b: r.array(|r| r.u32())?,
        tags: r.list32(|r| r.u64())?,
        smackdown: r.u8()?,
    })
}

/// A unit's AI part. An empire's (`tAIEmpire`, slot 17, `0x5ce280`)
/// adds a byte and, if it is set, the military's; the others' (sectors',
/// systems' and planets') read only `tAICommerce`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ai {
    pub commerce: Vec<Trade>,
    pub military: Option<Box<AiMilitary>>,
}

/// What every political unit (empire, sector, system, planet) has
/// (`0x60d370`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoliticalUnit {
    /// Read only when a byte says there is one.
    pub ai: Option<Ai>,
    /// The unit's reference (`0x692190`).
    pub reference: u32,
    pub leader: Option<Leader>,
    pub field_24: i64,
    pub field_30: [u32; 5],
    pub field_44: i64,
}

fn political_unit(r: &mut Reader, empire: bool) -> Result<PoliticalUnit> {
    r.version()?;
    let ai = if r.u8()? != 0 {
        if empire {
            r.version()?;
            let commerce = commerce(r)?;
            let military = if r.u8()? != 0 {
                Some(Box::new(ai_military(r)?))
            } else {
                None
            };
            Some(Ai { commerce, military })
        } else {
            Some(Ai {
                commerce: commerce(r)?,
                military: None,
            })
        }
    } else {
        None
    };
    Ok(PoliticalUnit {
        ai,
        reference: r.u32()?,
        leader: leader(r)?,
        field_24: r.fixed()?,
        field_30: r.array(|r| r.u32())?,
        field_44: r.fixed()?,
    })
}

/// A path point (`0x5fecc0`): four fixed-point numbers.
pub type Point = [i64; 4];

fn point(r: &mut Reader) -> Result<Point> {
    r.version()?;
    r.array(|r| r.fixed())
}

/// Where a ship is (`0x401fe0`): a class letter, then the class's reader
/// (slot 10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Position {
    /// `S`, `tStarSystemPosition`: at a star.
    System { star: u16 },
    /// `W`, `tWarpLanePosition`: on a lane between two stars.
    Lane {
        ends: (u16, u16),
        field_08: u16,
        field_0c: [i64; 2],
        path: [Point; 3],
    },
    /// `D`, `tDeepSpacePosition`.
    Deep {
        at: [i64; 2],
        field_18: u16,
        path: [Point; 3],
    },
    /// `U`, `tUndiscoveredLanePosition`: deep space, then a lane's ends.
    Undiscovered {
        at: [i64; 2],
        field_18: u16,
        path: [Point; 3],
        ends: (u16, u16),
    },
}

fn deep(r: &mut Reader) -> Result<([i64; 2], u16, [Point; 3])> {
    r.version()?;
    let at = r.array(|r| r.fixed())?;
    let field_18 = r.u16()?;
    let path = [point(r)?, point(r)?, point(r)?];
    Ok((at, field_18, path))
}

fn position(r: &mut Reader) -> Result<Position> {
    Ok(match r.u8()? {
        b'S' => {
            r.version()?;
            Position::System { star: r.u16()? }
        }
        b'W' => {
            r.version()?;
            Position::Lane {
                ends: (r.u16()?, r.u16()?),
                field_08: r.u16()?,
                field_0c: r.array(|r| r.fixed())?,
                path: [point(r)?, point(r)?, point(r)?],
            }
        }
        b'D' => {
            let (at, field_18, path) = deep(r)?;
            Position::Deep { at, field_18, path }
        }
        b'U' => {
            r.version()?;
            let (at, field_18, path) = deep(r)?;
            Position::Undiscovered {
                at,
                field_18,
                path,
                ends: (r.u16()?, r.u16()?),
            }
        }
        c => return Err(r.bad(&format!("position class {c}"))),
    })
}

/// A slot in a group (`0x610c10`, the galaxy's [`Slot`]).
fn place(r: &mut Reader) -> Result<Slot> {
    r.version()?;
    Ok(Slot {
        field_04: r.u8()?,
        field_06: r.u16()?,
        field_08: r.array(|r| r.u8())?,
    })
}

/// A named group of ships or troops (`0x5fd5d0`): three lists of slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub places: [ByteIndexed<Slot>; 3],
    pub leader: Option<Leader>,
    pub field_a: [u32; 2],
    pub field_b: u8,
    pub field_c: [u32; 2],
    pub field_d: [u8; 2],
}

fn places(r: &mut Reader) -> Result<ByteIndexed<Slot>> {
    r.version()?;
    byte_indexed(r, place)
}

fn group(r: &mut Reader) -> Result<Group> {
    r.version()?;
    Ok(Group {
        name: r.string()?,
        places: [places(r)?, places(r)?, places(r)?],
        leader: leader(r)?,
        field_a: r.array(|r| r.u32())?,
        field_b: r.u8()?,
        field_c: r.array(|r| r.u32())?,
        field_d: r.array(|r| r.u8())?,
    })
}

/// An Antaran expedition the empire has out (`0x5cf790`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldGroup {
    pub group: Group,
    /// Its phase (`+4`) and finds (`+8`).
    pub phase: u32,
    pub finds: u32,
    /// It has brought an artifact (`+0xc`).
    pub brought: u8,
    /// Turns until it arrives (`+0x10`).
    pub countdown: u32,
    /// The star it left from (`+0x14`).
    pub star: u32,
    /// Its empire's slot (`+0x18`).
    pub empire: u8,
}

fn held_group(r: &mut Reader) -> Result<HeldGroup> {
    r.version()?;
    Ok(HeldGroup {
        group: group(r)?,
        phase: r.u32()?,
        finds: r.u32()?,
        brought: r.u8()?,
        countdown: r.u32()?,
        star: r.u32()?,
        empire: r.u8()?,
    })
}

/// A ground unit (`0x606020`), in its empire's pool or in a ground force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roster {
    pub name: String,
    /// Its type, level and experience points (`+0x24` to `+0x28`).
    pub field_a: [u16; 3],
    /// Turns before it may join a force (`+0x2a`).
    pub field_b: u8,
    /// Its wounds (`+0x2c`).
    pub field_c: u32,
    /// Battle state: shaken, routed, out (`+0x30` to `+0x32`).
    pub field_d: [u8; 3],
    /// Its people's species and race (`+0x34`, `+0x38`).
    pub field_e: [u32; 2],
    pub field_f: u8,
    /// Its race's `GndCombt` (`+0x40`).
    pub field_g: u32,
}

fn roster(r: &mut Reader) -> Result<Roster> {
    r.version()?;
    Ok(Roster {
        name: r.string()?,
        field_a: r.array(|r| r.u16())?,
        field_b: r.u8()?,
        field_c: r.u32()?,
        field_d: r.array(|r| r.u8())?,
        field_e: r.array(|r| r.u32())?,
        field_f: r.u8()?,
        field_g: r.u32()?,
    })
}

/// A ship design item's common part (`0x5f7080`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemBase {
    pub tags: [u64; 2],
    pub field_18: i64,
    pub field_20: [u64; 2],
    pub field_30: u32,
}

fn item_base(r: &mut Reader) -> Result<ItemBase> {
    r.version()?;
    Ok(ItemBase {
        tags: r.array(|r| r.u64())?,
        field_18: r.fixed()?,
        field_20: r.array(|r| r.u64())?,
        field_30: r.u32()?,
    })
}

/// What `tShipDesignItemStandard` (`0x5fae60`) adds to the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStandard {
    pub field_38: i64,
    pub field_40: u32,
    pub values: Vec<TagValue>,
}

/// A component of a ship design (`0x49f790`): a kind tag, which picks
/// the class (`0x5fc120`), then that class's reader (slot 7). Each class
/// adds its own fields; they are kept by type, in the order read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    /// The kind tag, such as `ShWepSys`, or the inner part's class.
    pub kind: String,
    pub base: ItemBase,
    pub standard: Option<ItemStandard>,
    pub numbers: Vec<u32>,
    pub fixed: Vec<i64>,
    pub bytes: Vec<u8>,
    pub tags: Vec<u64>,
    pub values: Vec<TagValue>,
    /// A rack's chassis, or a chassis's warhead or weapon.
    pub inner: Option<Box<Component>>,
}

/// The classes the kind tags pick (`0x401d30` fills the table).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Weapon,
    Empty,
    Standard,
    HullSize,
    HullStyle,
    ArmorThickness,
    ArmorClass,
    Engine,
    Shield,
    ShieldSize,
    Warp,
    Mount,
    Modification,
    Warhead,
    ChassisModification,
    MissileChassis,
    Rack,
    FighterChassis,
}

fn item(kind: &str) -> Option<Item> {
    Some(match kind {
        "ShWepSys" => Item::Weapon,
        "tShipEmt" | "ShpMItem" => Item::Empty,
        "ShipItem" => Item::Standard,
        "ShipHull" => Item::HullSize,
        "ShHulOpt" => Item::HullStyle,
        "ArmorThk" => Item::ArmorThickness,
        "ArmorCls" => Item::ArmorClass,
        "ShEngine" => Item::Engine,
        "ShldTech" => Item::Shield,
        "ShdGenSz" => Item::ShieldSize,
        "ShipWarp" => Item::Warp,
        "WpnMntOp" => Item::Mount,
        "ShWepMod" | "WarhdMod" | "FtrWpMod" => Item::Modification,
        "Warheads" | "FtrWeapn" => Item::Warhead,
        "MslChOpt" | "FtrChOpt" => Item::ChassisModification,
        "MslChass" => Item::MissileChassis,
        "TAMISRAK" => Item::Rack,
        "FtrChass" => Item::FighterChassis,
        _ => return None,
    })
}

fn component(r: &mut Reader) -> Result<Component> {
    let kind = r.tag()?;
    let Some(c) = item(&kind) else {
        return Err(r.bad(&format!("ship component {kind}")));
    };
    component_of(r, kind, c)
}

fn component_of(r: &mut Reader, kind: String, c: Item) -> Result<Component> {
    // Every class but the standard one has a version byte of its own.
    if c != Item::Standard {
        r.version()?;
    }
    let standard = matches!(
        c,
        Item::Weapon
            | Item::Empty
            | Item::Standard
            | Item::Engine
            | Item::Shield
            | Item::ShieldSize
            | Item::Warp
            | Item::Rack
            | Item::FighterChassis
    );
    let base;
    let mut item = None;
    if standard {
        r.version()?;
        base = item_base(r)?;
        item = Some(ItemStandard {
            field_38: r.fixed()?,
            field_40: r.u32()?,
            values: r.list8(tag_value)?,
        });
    } else {
        base = item_base(r)?;
    }
    let mut k = Component {
        kind,
        base,
        standard: item,
        numbers: Vec::new(),
        fixed: Vec::new(),
        bytes: Vec::new(),
        tags: Vec::new(),
        values: Vec::new(),
        inner: None,
    };
    let fixed = |r: &mut Reader, k: &mut Component, n: usize| -> Result<()> {
        for _ in 0..n {
            k.fixed.push(r.fixed()?);
        }
        Ok(())
    };
    match c {
        Item::Empty | Item::Standard => {}
        Item::Weapon => {
            k.numbers.push(r.u32()?);
            fixed(r, &mut k, 10)?;
            k.bytes.push(r.u8()?);
            fixed(r, &mut k, 1)?;
            k.tags.push(r.u64()?);
            k.tags.push(r.u64()?);
            k.tags.extend(r.list32(|r| r.u64())?);
        }
        Item::HullSize => {
            fixed(r, &mut k, 1)?;
            k.numbers.push(r.u32()?);
        }
        Item::HullStyle => {
            fixed(r, &mut k, 1)?;
            k.bytes.push(r.u8()?);
        }
        Item::ArmorThickness | Item::Engine => fixed(r, &mut k, 3)?,
        Item::ArmorClass | Item::ShieldSize => fixed(r, &mut k, 2)?,
        Item::Warp => fixed(r, &mut k, 1)?,
        Item::Shield => {
            fixed(r, &mut k, 3)?;
            k.tags.push(r.u64()?);
            fixed(r, &mut k, 1)?;
        }
        Item::Mount => fixed(r, &mut k, 10)?,
        Item::Modification => {
            fixed(r, &mut k, 1)?;
            k.numbers.push(r.u32()?);
            fixed(r, &mut k, 13)?;
        }
        Item::Warhead => {
            k.numbers.push(r.u32()?);
            fixed(r, &mut k, 14)?;
            k.tags.extend(r.list32(|r| r.u64())?);
        }
        Item::ChassisModification => {
            fixed(r, &mut k, 1)?;
            k.values = r.list8(tag_value)?;
        }
        Item::MissileChassis | Item::FighterChassis => {
            fixed(r, &mut k, if c == Item::MissileChassis { 4 } else { 3 })?;
            k.numbers.push(r.u32()?);
            k.inner = Some(Box::new(component_of(
                r,
                "Warheads".to_owned(),
                Item::Warhead,
            )?));
            fixed(r, &mut k, 6)?;
            k.tags.extend(r.list32(|r| r.u64())?);
        }
        Item::Rack => {
            k.numbers.push(r.u32()?);
            k.inner = Some(Box::new(component_of(
                r,
                "MslChass".to_owned(),
                Item::MissileChassis,
            )?));
        }
    }
    Ok(k)
}

/// A ship design (`0x49f030`, `0x5f7130`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Design {
    pub name: String,
    pub tags: [u64; 5],
    pub field_a: u32,
    pub field_b: u8,
    pub components: Vec<Component>,
    pub more_components: Vec<Component>,
    pub field_c: [u8; 2],
    pub field_d: u16,
    pub field_e: u32,
    pub figures: [i64; 9],
    pub field_f: [u8; 3],
    /// The record as stored: the same layout as a `.shp` file, so
    /// [`Design::ship_design`] reads it with the designs' own reader.
    pub raw: Vec<u8>,
}

impl Design {
    /// The design as the install's designs are read
    /// ([`crate::ShipDesign`]).
    pub fn ship_design(&self) -> Result<crate::ShipDesign> {
        crate::ShipDesign::parse(&self.name, &self.raw)
    }
}

fn design(r: &mut Reader) -> Result<Design> {
    let start = r.at();
    r.version()?;
    let mut d = Design {
        name: r.string()?,
        tags: r.array(|r| r.u64())?,
        field_a: r.u32()?,
        field_b: r.u8()?,
        components: r.list8(component)?,
        more_components: r.list8(component)?,
        field_c: r.array(|r| r.u8())?,
        field_d: r.u16()?,
        field_e: r.u32()?,
        figures: r.array(|r| r.fixed())?,
        field_f: r.array(|r| r.u8())?,
        raw: Vec::new(),
    };
    d.raw = r.since(start).to_vec();
    Ok(d)
}

/// A spy (`0x614ad0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub field_a: [u32; 2],
    pub field_b: u8,
    pub field_c: [u32; 5],
    pub field_d: u8,
    pub field_e: [u32; 3],
    pub name: String,
    pub field_f: [u32; 4],
    pub field_g: [u8; 2],
    pub field_h: u32,
    pub field_i: [u8; 2],
    pub field_j: u32,
    pub field_k: u64,
    pub field_l: u32,
    pub field_m: u64,
}

fn agent(r: &mut Reader) -> Result<Agent> {
    r.version()?;
    Ok(Agent {
        field_a: r.array(|r| r.u32())?,
        field_b: r.u8()?,
        field_c: r.array(|r| r.u32())?,
        field_d: r.u8()?,
        field_e: r.array(|r| r.u32())?,
        name: r.string()?,
        field_f: r.array(|r| r.u32())?,
        field_g: r.array(|r| r.u8())?,
        field_h: r.u32()?,
        field_i: r.array(|r| r.u8())?,
        field_j: r.u32()?,
        field_k: r.u64()?,
        field_l: r.u32()?,
        field_m: r.u64()?,
    })
}

/// A spy operation (`0x614e50`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    pub field_a: [u32; 5],
    pub field_b: [u8; 4],
}

/// The intelligence offices (`0x606390`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intelligence {
    pub leaders: Vec<Option<Leader>>,
    pub field_a: [u32; 32],
    pub agents: Indexed<Agent>,
    /// `0x614f60`: a slot for each operation, empty or not.
    pub operations: Vec<Option<Operation>>,
    pub field_b: [u8; 2],
    pub field_c: u8,
    pub field_d: [u8; 2],
    pub field_e: [u32; 32],
}

fn intelligence(r: &mut Reader) -> Result<Intelligence> {
    r.version()?;
    let leaders = r.list(7, leader)?;
    let field_a = r.array(|r| r.u32())?;
    let agents = indexed(r, agent)?;
    r.version()?;
    r.version()?;
    let operations = r.list32(|r| {
        if r.u8()? == 0 {
            return Ok(None);
        }
        r.version()?;
        Ok(Some(Operation {
            field_a: r.array(|r| r.u32())?,
            field_b: r.array(|r| r.u8())?,
        }))
    })?;
    Ok(Intelligence {
        leaders,
        field_a,
        agents,
        operations,
        field_b: r.array(|r| r.u8())?,
        field_c: r.u8()?,
        field_d: r.array(|r| r.u8())?,
        field_e: r.array(|r| r.u32())?,
    })
}

/// A task force on the map (`tFlotilla`, `0x5fd730`); its ships are in
/// its group's three rings, its name, mission (`+0x60`) and size
/// (`+0x64`) in the group too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ship {
    /// `+0x09` set to disband it at the end of the turn, then `+0x0a`.
    pub field_a: [u8; 2],
    pub position: Position,
    /// The rest of its route (`+0x14`).
    pub field_b: Vec<u8>,
    /// Its owner as a bit (`1 << slot`), then the order kind (`+0x20`):
    /// 0 none, 1 settle, 2 to 5 the AI's duties, `u32::MAX` for a person's.
    pub field_c: [u32; 2],
    /// The order's star, orbit, moon flag and empire (`+0x24`).
    pub field_d: [u8; 4],
    /// `+0x28`, then the star it last left (`+0x2a`, 65535 before it has
    /// moved).
    pub field_e: [u16; 2],
    /// `+0x2c`: it got away from a space battle this turn and takes no
    /// orders until it has moved.
    pub field_f: u8,
    pub name: String,
    pub group: Group,
}

fn ship(r: &mut Reader) -> Result<Ship> {
    r.version()?;
    Ok(Ship {
        field_a: r.array(|r| r.u8())?,
        position: position(r)?,
        field_b: r.list8(|r| r.u8())?,
        field_c: r.array(|r| r.u32())?,
        field_d: r.array(|r| r.u8())?,
        field_e: r.array(|r| r.u16())?,
        field_f: r.u8()?,
        name: r.string()?,
        group: group(r)?,
    })
}

/// A ground force (`tGroundForce`, `0x605c40`) and its units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskForce {
    pub members: ByteIndexed<Roster>,
    pub field_a: [u8; 4],
    pub name: String,
    pub field_b: u32,
    pub field_c: u8,
    pub field_d: u32,
    pub field_e: [u8; 2],
    pub field_f: u32,
}

fn task_force(r: &mut Reader) -> Result<TaskForce> {
    r.version()?;
    Ok(TaskForce {
        members: byte_indexed(r, roster)?,
        field_a: r.array(|r| r.u8())?,
        name: r.string()?,
        field_b: r.u32()?,
        field_c: r.u8()?,
        field_d: r.u32()?,
        field_e: r.array(|r| r.u8())?,
        field_f: r.u32()?,
    })
}

/// A star system an empire holds (`tSystemImp`, slot 73 `0x6da1a0`,
/// over `0x6163b0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System {
    pub unit: PoliticalUnit,
    pub field_68: [u8; 2],
    /// References by index (`0x6c19f0`).
    pub references: ByteIndexed<u32>,
    pub units: Vec<Unit>,
    pub field_84: [u32; 2],
    pub field_8c: u8,
    pub places: Indexed<Slot>,
    pub field_a0: Vec<u8>,
    pub figures: [i64; 4],
    pub field_c8: [u32; 9],
    pub field_ec: u8,
    /// Each planet by its orbit (the galaxy's body `+0x0d`), with its
    /// political unit (`tPlanet` slot 73 is `0x60d370` itself).
    pub planets: Vec<(u8, PoliticalUnit)>,
}

fn system(r: &mut Reader) -> Result<System> {
    r.version()?;
    let own = political_unit(r, false)?;
    let field_68 = r.array(|r| r.u8())?;
    let references = byte_indexed(r, |r| r.u32())?;
    Ok(System {
        unit: own,
        field_68,
        references,
        units: r.list8(unit)?,
        field_84: r.array(|r| r.u32())?,
        field_8c: r.u8()?,
        places: indexed(r, place)?,
        field_a0: r.list32(|r| r.u8())?,
        figures: r.array(|r| r.fixed())?,
        field_c8: r.array(|r| r.u32())?,
        field_ec: r.u8()?,
        planets: r.list8(|r| Ok((r.u8()?, political_unit(r, false)?)))?,
    })
}

/// A sector of an empire (`tSector`, slot 73 `0x6c2e60`, over
/// `0x6108c0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sector {
    pub unit: PoliticalUnit,
    pub leaders: [Option<Leader>; 2],
    pub ships: Indexed<Ship>,
    pub task_forces: Indexed<TaskForce>,
    pub capacity: u8,
    /// Each system by its index, with its star's index in the galaxy.
    pub systems: Vec<(u8, u8, System)>,
}

fn sector(r: &mut Reader) -> Result<Sector> {
    r.version()?;
    let unit = political_unit(r, false)?;
    let leaders = [leader(r)?, leader(r)?];
    let ships = indexed(r, ship)?;
    let task_forces = indexed(r, task_force)?;
    let capacity = r.u8()?;
    let mut systems = Vec::new();
    loop {
        let i = r.u8()?;
        if i == 0xff {
            break;
        }
        let star = r.u8()?;
        systems.push((i, star, system(r)?));
    }
    Ok(Sector {
        unit,
        leaders,
        ships,
        task_forces,
        capacity,
        systems,
    })
}

/// `0x60d060`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub field_00: [u32; 5],
    pub figures: [i64; 4],
    pub entries: Vec<([u32; 3], i64)>,
}

/// `0x5fdc10`: the empire's accounts (`+0x5d8`), cleared at the start of
/// its turn and summed from its planets' (slot 267). `field_00[31]`
/// (`+0x7c`, empire `+0x654`) is what its own forced labourers made, the
/// ledger's "Economic FLU production" (slot 332).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accounts {
    pub field_00: [u32; 32],
    pub field_80: [i64; 3],
    pub field_98: u32,
    pub field_a0: [i64; 5],
    pub field_c8: [u32; 3],
}

/// An empire (`tEmpire`, slot 73 `0x677140`, over `0x5f2250`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Empire {
    pub unit: PoliticalUnit,
    pub name: String,
    pub field_80: [u8; 2],
    /// The capital (`+0x84`), as a reference (`0x692190`): the star in
    /// the second byte, the orbit in the third.
    pub capital: u32,
    pub field_88: u32,
    /// Set when its AI finds the treasury has run dry (`+0x8c`).
    pub bankrupt: u8,
    /// The government (`+0x90`) and the turns since it changed (`+0x94`).
    pub government: u32,
    pub government_turns: u32,
    /// Whether that change moved to another series (`+0x98`).
    pub other_series: u8,
    /// Money in hand, in AU (`+0x9c`).
    pub treasury: i32,
    /// The empire's, system's and planets' tax rates (`+0xa0`, `+0xa8`,
    /// `+0xb0`).
    pub taxes: [i64; 3],
    /// What each budget item costs a turn (`+0xb8`) and its share in
    /// thousandths (`+0xe0`).
    pub budget_items: [i32; 10],
    pub budget_shares: [u32; 10],
    /// `+0x108`; the third is the research points (`+0x110`).
    pub field_108: [u32; 5],
    pub field_11c: [u32; 8],
    /// `+0x13c`; the fifth is the war footing (`+0x14c`) and the sixth
    /// the spending policy (`+0x150`).
    pub field_13c: [u32; 6],
    pub field_154: [u8; 21],
    pub field_1a8: [u8; 21],
    /// `+0x1fc`; the second is the oppression (`+0x200`) and the third
    /// the slave oppression (`+0x204`).
    pub field_1fc: [i32; 5],
    /// `0x5d7510`.
    pub field_1d4: [u8; 2],
    /// `0x5d69f0`: numbered entries of three tagged numbers each.
    pub field_1d8: Vec<(u32, [(u64, u32); 3])>,
    pub field_1e4: u32,
    pub modifiers: Vec<Modifier>,
    pub leader_238: Option<Leader>,
    pub leaders: Vec<Option<Leader>>,
    pub leader_24c: Option<Leader>,
    pub leaders_254: Vec<Option<Leader>>,
    pub leaders_260: Vec<Option<Leader>>,
    /// `0x5fe210`.
    pub foreign_offices: ([Option<Leader>; 2], [u32; 2]),
    pub intelligence: Intelligence,
    pub groups: ByteIndexed<HeldGroup>,
    pub populations: [Vec<Option<Flu>>; 2],
    /// `+0x294`: for the New Orions the turns since their last
    /// punishment, for others how often they were punished.
    pub smackdowns: u32,
    pub places: Indexed<Slot>,
    pub field_2b4: Vec<u8>,
    pub rosters: Indexed<Roster>,
    pub field_2c8: [u32; 3],
    pub designs: Indexed<Design>,
    /// The best ground equipment (`+0x2d4`, `0x618b20`): its row of `Armor
    /// Level`, `Armor Material`, `Combat Shields` and `Weapons`. All 0 for an
    /// empire that broke away, until it learns better itself.
    pub equipment: [u32; 4],
    pub field_2e4: u32,
    pub field_2e8: Vec<(u8, u8)>,
    pub field_2f8: u8,
    pub references: Vec<u32>,
    pub field_308: [i64; 4],
    pub field_328: [u32; 9],
    pub field_34c: u8,
    pub field_350: u64,
    pub field_358: u32,
    pub field_35c: Vec<Vec<(u8, u8)>>,
    pub field_3bc: [u32; 6],
    pub field_3d4: [[u32; 11]; 4],
    pub field_484: [([u32; 2], i64); 4],
    pub field_4c8: [[u32; 10]; 4],
    pub field_568: u32,
    pub field_570: [i64; 2],
    pub plan: Plan,
    pub field_5c8: [u32; 3],
    pub accounts: Accounts,
    pub field_6b0: u8,
    pub field_6b4: u32,
    pub field_6b8: Vec<(u64, u8)>,
    /// A list of byte pairs for each of the 32 empire slots.
    pub by_empire: Vec<Vec<(u8, u8)>>,
    pub sectors: Vec<(u8, Sector)>,
}

fn pairs(r: &mut Reader) -> Result<Vec<(u8, u8)>> {
    r.list8(pair)
}

fn empire(r: &mut Reader) -> Result<Empire> {
    r.version()?;
    r.version()?;
    let unit = political_unit(r, true)?;
    let name = r.string()?;
    let field_80 = r.array(|r| r.u8())?;
    let capital = r.u32()?;
    let field_88 = r.u32()?;
    let bankrupt = r.u8()?;
    let government = r.u32()?;
    let government_turns = r.u32()?;
    let other_series = r.u8()?;
    let treasury = r.i32()?;
    let taxes = r.array(|r| r.fixed())?;
    let budget_items = r.array(|r| r.i32())?;
    let budget_shares = r.array(|r| r.u32())?;
    let field_108 = r.array(|r| r.u32())?;
    let field_11c = r.array(|r| r.u32())?;
    let field_13c = r.array(|r| r.u32())?;
    let field_154 = r.array(|r| r.u8())?;
    let field_1a8 = r.array(|r| r.u8())?;
    let field_1fc = r.array(|r| r.i32())?;
    r.version()?;
    let field_1d4 = r.array(|r| r.u8())?;
    r.version()?;
    let field_1d8 = r.list8(|r| {
        let k = r.u32()?;
        r.version()?;
        r.version()?;
        let mut e = [(0, 0); 3];
        for x in &mut e {
            r.version()?;
            *x = (r.u64()?, r.u32()?);
        }
        Ok((k, e))
    })?;
    let field_1e4 = r.u32()?;
    let modifiers = r.list32(modifier)?;
    let leader_238 = leader(r)?;
    let leaders = r.list32(leader)?;
    let leader_24c = leader(r)?;
    let leaders_254 = r.list(6, leader)?;
    let leaders_260 = r.list(3, leader)?;
    r.version()?;
    let foreign_offices = ([leader(r)?, leader(r)?], r.array(|r| r.u32())?);
    let intelligence = intelligence(r)?;
    let groups = byte_indexed(r, held_group)?;
    let populations = [r.list32(flu)?, r.list32(flu)?];
    let smackdowns = r.u32()?;
    let places = indexed(r, place)?;
    let field_2b4 = r.list32(|r| r.u8())?;
    let rosters = indexed(r, roster)?;
    let field_2c8 = r.array(|r| r.u32())?;
    let designs = indexed(r, design)?;
    r.version()?;
    let equipment = r.array(|r| r.u32())?;
    let field_2e4 = r.u32()?;
    let field_2e8 = pairs(r)?;
    let field_2f8 = r.u8()?;
    let references = r.list32(|r| r.u32())?;
    let field_308 = r.array(|r| r.fixed())?;
    let field_328 = r.array(|r| r.u32())?;
    let field_34c = r.u8()?;
    let field_350 = r.u64()?;
    let field_358 = r.u32()?;
    let field_35c = r.list(6, pairs)?;
    let field_3bc = r.array(|r| r.u32())?;
    let mut field_3d4 = [[0; 11]; 4];
    for x in &mut field_3d4 {
        *x = r.array(|r| r.u32())?;
    }
    let mut field_484 = [([0; 2], 0); 4];
    for x in &mut field_484 {
        *x = (r.array(|r| r.u32())?, r.fixed()?);
    }
    let mut field_4c8 = [[0; 10]; 4];
    for x in &mut field_4c8 {
        *x = r.array(|r| r.u32())?;
    }
    let field_568 = r.u32()?;
    let field_570 = r.array(|r| r.fixed())?;
    r.version()?;
    let plan = Plan {
        field_00: r.array(|r| r.u32())?,
        figures: r.array(|r| r.fixed())?,
        entries: r.list8(|r| {
            r.version()?;
            Ok((r.array(|r| r.u32())?, r.fixed()?))
        })?,
    };
    let field_5c8 = r.array(|r| r.u32())?;
    r.version()?;
    let accounts = Accounts {
        field_00: r.array(|r| r.u32())?,
        field_80: r.array(|r| r.fixed())?,
        field_98: r.u32()?,
        field_a0: r.array(|r| r.fixed())?,
        field_c8: r.array(|r| r.u32())?,
    };
    let field_6b0 = r.u8()?;
    let field_6b4 = r.u32()?;
    let field_6b8 = r.list8(|r| Ok((r.u64()?, r.u8()?)))?;
    let by_empire = r.list(32, pairs)?;
    let sectors = until_ff(r, sector)?;
    Ok(Empire {
        unit,
        name,
        field_80,
        capital,
        field_88,
        bankrupt,
        government,
        government_turns,
        other_series,
        treasury,
        taxes,
        budget_items,
        budget_shares,
        field_108,
        field_11c,
        field_13c,
        field_154,
        field_1a8,
        field_1fc,
        field_1d4,
        field_1d8,
        field_1e4,
        modifiers,
        leader_238,
        leaders,
        leader_24c,
        leaders_254,
        leaders_260,
        foreign_offices,
        intelligence,
        groups,
        populations,
        smackdowns,
        places,
        field_2b4,
        rosters,
        field_2c8,
        designs,
        equipment,
        field_2e4,
        field_2e8,
        field_2f8,
        references,
        field_308,
        field_328,
        field_34c,
        field_350,
        field_358,
        field_35c,
        field_3bc,
        field_3d4,
        field_484,
        field_4c8,
        field_568,
        field_570,
        plan,
        field_5c8,
        accounts,
        field_6b0,
        field_6b4,
        field_6b8,
        by_empire,
        sectors,
    })
}

/// One player's slot (`0x60c970`) and empire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// The empire's slot: 0 the New Orions, then the players, then the
    /// others (the Antarans' guardian last in the samples).
    pub slot: u8,
    pub field_04: u8,
    /// The colour (player `+0x1a`) and flag (`+0x1c`).
    pub colour: u16,
    pub flag: u8,
    pub empire: Empire,
}

fn players(r: &mut Reader) -> Result<Vec<Player>> {
    let mut v = Vec::new();
    loop {
        let slot = r.u8()?;
        if slot == 0xff {
            return Ok(v);
        }
        r.version()?;
        v.push(Player {
            slot,
            field_04: r.u8()?,
            colour: r.u16()?,
            flag: r.u8()?,
            empire: empire(r)?,
        });
    }
}

impl Save<'_> {
    /// The players section, read whole.
    pub fn players(&self, file: &str) -> Result<Vec<Player>> {
        super::small::whole(self, file, "PLAYERSV", players)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_indexed_list_ends_at_minus_one() {
        let mut b = 5u32.to_be_bytes().to_vec();
        b.extend(2i32.to_be_bytes());
        b.push(7);
        b.extend((-1i32).to_be_bytes());
        let mut r = Reader::new("test", &b);
        let l = indexed(&mut r, |r| r.u8()).unwrap();
        r.end("test").unwrap();
        assert_eq!((l.capacity, l.items), (5, vec![(2, 7)]));
    }

    #[test]
    fn a_position_at_a_star() {
        let mut r = Reader::new("test", &[b'S', 0xc1, 0, 42]);
        assert_eq!(position(&mut r).unwrap(), Position::System { star: 42 });
        r.end("test").unwrap();
        let mut r = Reader::new("test", b"X");
        assert!(position(&mut r).is_err());
    }

    #[test]
    fn a_standard_item_has_no_version_byte_of_its_own() {
        let mut b = b"metIpihS".to_vec();
        b.extend([0xc1, 0xc1]);
        b.extend([0; 8 * 5 + 4]);
        b.extend(0x10000i64.to_be_bytes());
        b.extend(3u32.to_be_bytes());
        b.push(0);
        let mut r = Reader::new("test", &b);
        let c = component(&mut r).unwrap();
        r.end("test").unwrap();
        assert_eq!(c.kind, "ShipItem");
        let s = c.standard.unwrap();
        assert_eq!((s.field_38, s.field_40), (0x10000, 3));
    }

    #[test]
    fn a_rack_holds_a_chassis_which_holds_a_warhead() {
        let base = |b: &mut Vec<u8>| {
            b.push(0xc1);
            b.extend([0; 8 * 5 + 4]);
        };
        let mut b = b"KARSIMAT".to_vec();
        b.extend([0xc1, 0xc1]);
        base(&mut b);
        b.extend([0; 8 + 4]);
        b.push(0);
        b.extend(1u32.to_be_bytes());
        // The chassis.
        b.push(0xc1);
        base(&mut b);
        b.extend([0; 8 * 4]);
        b.extend(2u32.to_be_bytes());
        // Its warhead.
        b.push(0xc1);
        base(&mut b);
        b.extend(3u32.to_be_bytes());
        b.extend([0; 8 * 14]);
        b.extend(0u32.to_be_bytes());
        b.extend([0; 8 * 6]);
        b.extend(0u32.to_be_bytes());
        let mut r = Reader::new("test", &b);
        let c = component(&mut r).unwrap();
        r.end("test").unwrap();
        assert_eq!(
            (c.kind.as_str(), c.numbers.as_slice()),
            ("TAMISRAK", &[1][..])
        );
        let chassis = c.inner.unwrap();
        assert_eq!(chassis.numbers, [2]);
        assert_eq!(chassis.inner.unwrap().numbers, [3]);
    }
}
