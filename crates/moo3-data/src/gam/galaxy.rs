//! The galaxy section (`GALAXYSV`, `0x403be0`): the map's settings, every
//! star with its lanes and planets, and the planets' regions, economies,
//! specials and colonies. See `docs/reverse-engineering/save-files.md`.
//!
//! Fixed-point numbers are kept raw (`0x10000` is 1). Fields whose
//! meaning is not traced keep the name of where the original puts them.

use super::small::{tag_value, TagValue};
use super::{Reader, Save};
use crate::error::Result;

/// A special on a planet or region (`0x6c8b70`): a class tag from the
/// table at `0x92d680`, then the class's reader (slot 15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Special {
    /// The class tag, such as `SpGenerc` or `SpTerfrm`.
    pub class: String,
    /// `tSpecialImp` (`0x613e60`): two tags, two bytes, three numbers.
    pub tags: [u64; 2],
    pub field_18: [u8; 2],
    pub field_1c: [u32; 3],
    pub field_2c: Vec<TagValue>,
    pub field_38: Vec<TagValue>,
    pub more: SpecialMore,
}

/// What a special's class adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecialMore {
    /// Generic specials, caches and abandoned colonies.
    None,
    /// Terraforming, depletion, ruins and FLU generators: numbers.
    Numbers(Vec<u32>),
    /// An event's special: a tag and two numbers.
    Event { tag: u64, field_48: [u32; 2] },
    /// A splinter colony: a fixed-point number and a number.
    Splinter { field_40: i64, field_48: u32 },
    /// The Antarans' X: a byte.
    AntaranX(u8),
    /// A guardian: a byte and its name.
    Guardian { field_40: u8, name: String },
}

fn special(r: &mut Reader) -> Result<Special> {
    let class = r.tag()?;
    // Every class but the generic one wraps tSpecialImp in a version
    // byte of its own.
    if class != "SpGenerc" {
        r.version()?;
    }
    r.version()?;
    let tags = [r.u64()?, r.u64()?];
    let field_18 = r.array(|r| r.u8())?;
    let field_1c = r.array(|r| r.u32())?;
    let field_2c = r.list8(tag_value)?;
    let field_38 = r.list8(tag_value)?;
    let more = match class.trim() {
        "SpGenerc" | "SpCache" | "SpAbnCol" => SpecialMore::None,
        "SpPrtDep" | "SpDeplet" => SpecialMore::Numbers(r.list(1, |r| r.u32())?),
        "SpTerfrm" | "SpRuins" => SpecialMore::Numbers(r.list(2, |r| r.u32())?),
        "SpFLUGen" => SpecialMore::Numbers(r.list(3, |r| r.u32())?),
        "SpEvent" => SpecialMore::Event {
            tag: r.u64()?,
            field_48: r.array(|r| r.u32())?,
        },
        "SpSplCol" => SpecialMore::Splinter {
            field_40: r.fixed()?,
            field_48: r.u32()?,
        },
        "SpAntarX" => SpecialMore::AntaranX(r.u8()?),
        "SpGuardn" => SpecialMore::Guardian {
            field_40: r.u8()?,
            name: r.ascii()?,
        },
        c => return Err(r.bad(&format!("special {c}"))),
    };
    Ok(Special {
        class,
        tags,
        field_18,
        field_1c,
        field_2c,
        field_38,
        more,
    })
}

/// Population on a planet or in an economy (`0x6834e0`): `O` organic
/// (`tOrganicFLU`), `R` robotic (`tRoboticFLU`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flu {
    Organic { field_04: u32, field_08: [u8; 2] },
    Robotic { field_04: u32 },
}

pub(crate) fn flu(r: &mut Reader) -> Result<Option<Flu>> {
    Ok(match r.u8()? {
        b'O' => {
            r.version()?;
            Some(Flu::Organic {
                field_04: r.u32()?,
                field_08: r.array(|r| r.u8())?,
            })
        }
        b'R' => {
            r.version()?;
            Some(Flu::Robotic { field_04: r.u32()? })
        }
        _ => None,
    })
}

/// A building or similar unit (`0x5cfe30`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub tag: u64,
    pub values: Vec<TagValue>,
    pub field_1c: [u8; 3],
    pub field_20: u32,
}

pub(crate) fn unit(r: &mut Reader) -> Result<Unit> {
    r.version()?;
    Ok(Unit {
        tag: r.u64()?,
        values: r.list8(tag_value)?,
        field_1c: r.array(|r| r.u8())?,
        field_20: r.u32()?,
    })
}

/// One of a region's economic activities (`0x669820`; the base is
/// `0x5d5eb0`, each class's reader slot 39).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    /// 1 farming, 2 mining, 3 industry, 4 research, 5 government, 6
    /// military, 7 recreation, 8 a last kind.
    pub kind: u32,
    pub field_0c: [u8; 2],
    pub units: Vec<Unit>,
    pub population: Vec<Option<Flu>>,
    pub field_28: i64,
    pub field_30: u8,
    /// The class's own fixed-point numbers (six for industry, two for
    /// recreation, five for the last kind, else one).
    pub figures: Vec<i64>,
}

fn activity(r: &mut Reader) -> Result<Activity> {
    let kind = r.u32()?;
    let figures = match kind {
        1 | 2 | 4 | 5 | 6 => 1,
        3 => 6,
        7 => 2,
        8 => 5,
        k => return Err(r.bad(&format!("economic activity {k}"))),
    };
    r.version()?;
    r.version()?;
    Ok(Activity {
        kind,
        field_0c: r.array(|r| r.u8())?,
        units: r.list8(unit)?,
        population: r.list8(flu)?,
        field_28: r.fixed()?,
        field_30: r.u8()?,
        figures: r.list(figures, |r| r.fixed())?,
    })
}

/// A region of a planet (`0x6bc330`, base `0x6104b0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// The slot of the empire the region answers to; 255 for none (as
    /// for natives on a planet nobody owns).
    pub field_08: u8,
    /// The number of people, in fixed point.
    pub field_10: i64,
    /// The people's species (`+0x18`) and race (`+0x19`), both 255 with
    /// nobody, then a byte at `+0x1c`.
    pub field_18: [u8; 3],
    pub field_20: i64,
    pub field_28: u8,
    pub field_2c: [u32; 2],
    pub field_38: [i64; 3],
    pub specials: Vec<Special>,
    pub units: Vec<Unit>,
    /// Up to three activities, each in its own slot (0 to 2).
    pub activities: [Option<Activity>; 3],
    /// The byte that ends the region (255 in the samples).
    pub end: u8,
}

fn region(r: &mut Reader) -> Result<Region> {
    r.version()?;
    let field_08 = r.u8()?;
    let field_10 = r.fixed()?;
    let field_18 = r.array(|r| r.u8())?;
    let field_20 = r.fixed()?;
    let field_28 = r.u8()?;
    let field_2c = r.array(|r| r.u32())?;
    let field_38 = r.array(|r| r.fixed())?;
    let specials = r.list8(special)?;
    let units = r.list8(unit)?;
    let mut activities = [None, None, None];
    for (i, slot) in activities.iter_mut().enumerate() {
        // Each slot that has an activity starts with its number.
        if usize::from(r.peek()?) == i {
            r.u8()?;
            *slot = Some(activity(r)?);
        }
    }
    Ok(Region {
        field_08,
        field_10,
        field_18,
        field_20,
        field_28,
        field_2c,
        field_38,
        specials,
        units,
        activities,
        end: r.u8()?,
    })
}

/// What planets and moons share (`0x609340`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    /// The pictures it is drawn with, such as `PISNSSGree9`.
    pub pictures: [String; 2],
    pub field_0c: [u8; 2],
    pub field_10: i64,
    pub field_18: [u8; 3],
    pub field_20: [i64; 2],
    pub field_30: [u8; 3],
    pub field_3c: u16,
}

fn read_body(r: &mut Reader) -> Result<Body> {
    r.version()?;
    Ok(Body {
        pictures: [r.ascii()?, r.ascii()?],
        field_0c: r.array(|r| r.u8())?,
        field_10: r.fixed()?,
        field_18: r.array(|r| r.u8())?,
        field_20: r.array(|r| r.fixed())?,
        field_30: r.array(|r| r.u8())?,
        field_3c: r.u16()?,
    })
}

/// What one empire knows of a planet (`0x6b2390`): a level, then the
/// class's reader (slot 26).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// 0 nothing, 3 and 4 the scan levels, 5 perfect.
    pub level: u8,
    pub field_04: u32,
    /// What it knows of each region (6 perfect, 7 level 3).
    pub regions: Vec<Option<(u8, u32)>>,
}

fn scan(r: &mut Reader) -> Result<Scan> {
    let level = r.u8()?;
    r.version()?;
    let field_04 = r.u32()?;
    let regions = if matches!(level, 3..=5) {
        r.list8(|r| {
            let l = r.u8()?;
            if matches!(l, 6 | 7) {
                r.version()?;
                Ok(Some((l, r.u32()?)))
            } else {
                Ok(None)
            }
        })?
    } else {
        Vec::new()
    };
    Ok(Scan {
        level,
        field_04,
        regions,
    })
}

/// One of a colony's three markets (`0x5d02d0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Market {
    pub field_04: u32,
    /// Its entries (`0x5d01b0`).
    pub entries: Vec<MarketEntry>,
    pub field_14: u32,
    pub field_18: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketEntry {
    pub tag: u64,
    pub numbers: [u32; 6],
    pub field_20: u64,
    pub field_28: u8,
}

fn market(r: &mut Reader) -> Result<Market> {
    r.version()?;
    Ok(Market {
        field_04: r.u32()?,
        entries: r.list8(|r| {
            r.version()?;
            Ok(MarketEntry {
                tag: r.u64()?,
                numbers: r.array(|r| r.u32())?,
                field_20: r.u64()?,
                field_28: r.u8()?,
            })
        })?,
        field_14: r.u32()?,
        field_18: r.u8()?,
    })
}

/// A colony's figures (`0x60d1c0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColonyFigures {
    pub field_08: [i64; 7],
    pub field_38: [u32; 8],
    pub field_58: u32,
    pub field_60: i64,
    pub field_68: u32,
    pub field_70: [i64; 14],
}

/// A colony on a planet (`0x60a0c0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colony {
    pub population: Vec<Option<Flu>>,
    pub field_0c: u8,
    pub field_10: [u32; 2],
    pub markets: [Market; 3],
    /// Entries of `0x60a020`: a byte, a byte, a number and two bytes.
    pub field_70: Vec<(u8, u8, u32, u8, u8)>,
    pub field_78: u16,
    pub field_7a: [u8; 2],
    pub field_80: i64,
    pub field_88: [u32; 2],
    pub field_90: [u16; 14],
    pub field_ac: u8,
    pub field_b0: u32,
    pub units: Vec<Unit>,
    pub field_c0: u8,
    pub field_c4: [u32; 2],
    pub figures: ColonyFigures,
    pub field_1b0: [u32; 9],
    pub field_1d8: [i64; 5],
    pub field_200: [u32; 4],
    /// Five lists of entries of `0x6132b0`: a fixed-point number and
    /// three bytes.
    pub field_214: Vec<Vec<(i64, [u8; 3])>>,
}

fn colony(r: &mut Reader) -> Result<Colony> {
    r.version()?;
    let population = r.list8(flu)?;
    let field_0c = r.u8()?;
    let field_10 = r.array(|r| r.u32())?;
    let markets = [market(r)?, market(r)?, market(r)?];
    let field_70 = r.list8(|r| {
        r.version()?;
        Ok((r.u8()?, r.u8()?, r.u32()?, r.u8()?, r.u8()?))
    })?;
    let field_78 = r.u16()?;
    let field_7a = r.array(|r| r.u8())?;
    let field_80 = r.fixed()?;
    let field_88 = r.array(|r| r.u32())?;
    let field_90 = r.array(|r| r.u16())?;
    let field_ac = r.u8()?;
    let field_b0 = r.u32()?;
    let units = r.list8(unit)?;
    let field_c0 = r.u8()?;
    let field_c4 = r.array(|r| r.u32())?;
    r.version()?;
    let figures = ColonyFigures {
        field_08: r.array(|r| r.fixed())?,
        field_38: r.array(|r| r.u32())?,
        field_58: r.u32()?,
        field_60: r.fixed()?,
        field_68: r.u32()?,
        field_70: r.array(|r| r.fixed())?,
    };
    let field_1b0 = r.array(|r| r.u32())?;
    let field_1d8 = r.array(|r| r.fixed())?;
    let field_200 = r.array(|r| r.u32())?;
    let mut field_214 = Vec::with_capacity(5);
    for _ in 0..5 {
        field_214.push(r.list32(|r| {
            r.version()?;
            Ok((r.fixed()?, r.array(|r| r.u8())?))
        })?);
    }
    Ok(Colony {
        population,
        field_0c,
        field_10,
        markets,
        field_70,
        field_78,
        field_7a,
        field_80,
        field_88,
        field_90,
        field_ac,
        field_b0,
        units,
        field_c0,
        field_c4,
        figures,
        field_1b0,
        field_1d8,
        field_200,
        field_214,
    })
}

/// A moon (`tMoon` slot 32): its body, then `0x607760`'s entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moon {
    pub body: Body,
    pub field_a4: Vec<(u8, u32)>,
}

/// A planet (`tPlanet` slot 356, `0x6985f0`; most of it `0x60a730`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planet {
    pub regions: Vec<Region>,
    pub body: Body,
    pub name: String,
    pub specials: Vec<Special>,
    pub field_138: [u64; 2],
    pub field_148: [u8; 2],
    /// What each empire knows of it.
    pub scans: Vec<Scan>,
    pub colony: Option<Colony>,
    pub field_160: u32,
    pub field_164: u16,
    /// Its value as its last turn worked it out (`0x6a79e0`).
    pub field_168: u32,
    pub field_170: i64,
    pub field_178: u8,
    pub field_17c: u32,
    pub field_184: Vec<i64>,
    pub field_18c: u32,
    /// The number of slots, and the ones in use (`0x610c10`).
    pub slots: u8,
    pub used_slots: Vec<(u8, Slot)>,
    pub field_1a0: Vec<u8>,
    pub field_1a8: u8,
    pub moons: Vec<Moon>,
}

/// A slot in a list of ships: in the players section, one ship, its
/// owner's slot (`+0x04`) and the index of its design (`+0x06`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub field_04: u8,
    pub field_06: u16,
    pub field_08: [u8; 4],
}

fn planet(r: &mut Reader) -> Result<Planet> {
    let regions = r.list8(region)?;
    let body = read_body(r)?;
    r.version()?;
    let name = r.string()?;
    let specials = r.list8(special)?;
    let field_138 = r.array(|r| r.u64())?;
    let field_148 = r.array(|r| r.u8())?;
    let scans = r.list8(scan)?;
    let colony = if r.u8()? != 0 { Some(colony(r)?) } else { None };
    let field_160 = r.u32()?;
    let field_164 = r.u16()?;
    let field_168 = r.u32()?;
    let field_170 = r.fixed()?;
    let field_178 = r.u8()?;
    let field_17c = r.u32()?;
    let field_184 = r.list8(|r| r.fixed())?;
    let field_18c = r.u32()?;
    let slots = r.u8()?;
    // Each slot in use is its number, then the slot; 255 ends the list.
    let mut used_slots = Vec::new();
    while r.peek()? != 0xff {
        let i = r.u8()?;
        r.version()?;
        used_slots.push((
            i,
            Slot {
                field_04: r.u8()?,
                field_06: r.u16()?,
                field_08: r.array(|r| r.u8())?,
            },
        ));
    }
    r.u8()?;
    let field_1a0 = r.list32(|r| r.u8())?;
    let field_1a8 = r.u8()?;
    let moons = r.list8(|r| {
        let body = read_body(r)?;
        r.version()?;
        Ok(Moon {
            body,
            field_a4: r.list8(|r| {
                r.version()?;
                Ok((r.u8()?, r.u32()?))
            })?,
        })
    })?;
    Ok(Planet {
        regions,
        body,
        name,
        specials,
        field_138,
        field_148,
        scans,
        colony,
        field_160,
        field_164,
        field_168,
        field_170,
        field_178,
        field_17c,
        field_184,
        field_18c,
        slots,
        used_slots,
        field_1a0,
        field_1a8,
        moons,
    })
}

/// A lane out of a star (`0x6dcb80`; `tStarLane` `0x615e10`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    /// `H` wormhole, `L` warp lane, `O` off-road.
    pub kind: char,
    /// The stars at its two ends.
    pub ends: (u16, u16),
    pub field_08: [u32; 4],
    pub field_18: i64,
    /// A wormhole's byte.
    pub field_28: Option<u8>,
}

fn lane(r: &mut Reader) -> Result<Option<Lane>> {
    let kind = char::from(r.u8()?);
    if !matches!(kind, 'H' | 'L' | 'O') {
        return Ok(None);
    }
    r.version()?;
    r.version()?;
    Ok(Some(Lane {
        kind,
        ends: (r.u16()?, r.u16()?),
        field_08: r.array(|r| r.u32())?,
        field_18: r.fixed()?,
        field_28: if kind == 'H' { Some(r.u8()?) } else { None },
    }))
}

/// A star (`0x615460`): `S` a star (`tStar`), `B` a black hole, `N` a
/// neutron star.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Star {
    pub kind: char,
    pub field_04: u8,
    pub name: String,
    pub field_20: u8,
    /// Where it is (`0x5fecc0`): four fixed-point numbers.
    pub position: [i64; 4],
    pub lanes: Vec<Option<Lane>>,
    pub field_54: [u8; 2],
    pub field_5c: Vec<u8>,
    pub field_64: [u8; 2],
    pub field_6c: Vec<i64>,
    /// Its colour, red, green and blue.
    pub colour: [u8; 3],
    /// Its luminosity class (`IV`) and spectral class (`F`).
    pub class: [String; 2],
    pub field_80: u32,
    pub field_88: [i64; 3],
    pub field_a0: u32,
    pub planets: Vec<Planet>,
}

fn star(r: &mut Reader) -> Result<Star> {
    let kind = char::from(r.u8()?);
    if !matches!(kind, 'S' | 'B' | 'N') {
        return Err(r.bad(&format!("star kind {kind:?}")));
    }
    r.version()?;
    let field_04 = r.u8()?;
    let name = r.string()?;
    let field_20 = r.u8()?;
    r.version()?;
    let position = r.array(|r| r.fixed())?;
    let lanes = r.list8(lane)?;
    let field_54 = r.array(|r| r.u8())?;
    let field_5c = r.list8(|r| r.u8())?;
    let field_64 = r.array(|r| r.u8())?;
    let field_6c = r.list8(|r| r.fixed())?;
    let colour = r.array(|r| r.u8())?;
    let class = [r.ascii()?, r.ascii()?];
    let field_80 = r.u32()?;
    let field_88 = r.array(|r| r.fixed())?;
    let field_a0 = r.u32()?;
    let planets = if kind == 'S' {
        r.list8(planet)?
    } else {
        Vec::new()
    };
    Ok(Star {
        kind,
        field_04,
        name,
        field_20,
        position,
        lanes,
        field_54,
        field_5c,
        field_64,
        field_6c,
        colour,
        class,
        field_80,
        field_88,
        field_a0,
        planets,
    })
}

/// An entry of the galaxy's last list (`0x6078b0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalaxyEntry {
    pub field_00: [u8; 2],
    pub values: Vec<TagValue>,
    pub field_10: u16,
}

/// The galaxy section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Galaxy {
    /// The map's settings (`0x5feaa0`); the first is the number of stars.
    pub settings: [u32; 15],
    pub stars: Vec<Star>,
    pub entries: Vec<GalaxyEntry>,
}

fn galaxy(r: &mut Reader) -> Result<Galaxy> {
    r.version()?;
    let settings = r.array(|r| r.u32())?;
    let stars = r.list8(star)?;
    let entries = r.list8(|r| {
        r.version()?;
        Ok(GalaxyEntry {
            field_00: r.array(|r| r.u8())?,
            values: r.list8(tag_value)?,
            field_10: r.u16()?,
        })
    })?;
    Ok(Galaxy {
        settings,
        stars,
        entries,
    })
}

impl Save<'_> {
    /// Reads the galaxy section whole.
    pub fn galaxy(&self, file: &str) -> Result<Galaxy> {
        super::small::whole(self, file, "GALAXYSV", galaxy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lane_or_none() {
        let mut r = Reader::new("test", &[0xff]);
        assert_eq!(lane(&mut r).unwrap(), None);
        let mut b = vec![b'H', 0xc1, 0xc1, 0, 3, 0, 9];
        for v in [1u32, 2, 3, 4] {
            b.extend(v.to_be_bytes());
        }
        b.extend(0x20000i64.to_be_bytes());
        b.push(1);
        let mut r = Reader::new("test", &b);
        let l = lane(&mut r).unwrap().unwrap();
        r.end("test").unwrap();
        assert_eq!((l.kind, l.ends, l.field_28), ('H', (3, 9), Some(1)));
    }

    #[test]
    fn a_region_reads_only_the_activities_it_has() {
        let mut b = vec![0xc1, 1];
        b.extend([0; 8]);
        b.extend([2, 3, 4]);
        b.extend([0; 8]);
        b.push(5);
        b.extend([0; 8 + 24]);
        b.extend([0, 0]); // no specials, no units
                          // Slot 1 only: a farm with nothing in it.
        b.push(1);
        b.extend(1u32.to_be_bytes());
        b.extend([0xc1, 0xc1, 0, 0, 0, 0]);
        b.extend([0; 8]);
        b.push(0);
        b.extend(0x10000i64.to_be_bytes());
        b.push(0xff);
        let mut r = Reader::new("test", &b);
        let g = region(&mut r).unwrap();
        r.end("test").unwrap();
        assert!(g.activities[0].is_none() && g.activities[2].is_none());
        let farm = g.activities[1].as_ref().unwrap();
        assert_eq!((farm.kind, farm.figures.as_slice()), (1, &[0x10000][..]));
        assert_eq!(g.end, 0xff);
    }
}
