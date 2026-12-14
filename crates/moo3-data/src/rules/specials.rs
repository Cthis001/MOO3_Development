//! `Specials.txt`, table `Galactic Specials`: how many wormholes, nebulae,
//! black holes and neutron stars a galaxy gets. The original's count is
//! `stars / b + D12Mod[d12]` with `b` drawn between `MaxNumber` and
//! `MinNumber` (`0x6c8610`); see
//! `docs/reverse-engineering/galaxy-generation.md`.
//!
//! The game's specials setting (START NEW GAME: Fewer, Average, More;
//! `0x9c7119`) scales `MinNumber` and `MaxNumber` by the `FewerMod` or
//! `MoreMod` row's first value in `Galactic Specials Modifier`, truncated
//! (`0x6c7060`): more stars per special means fewer specials.

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use moo3_core::Fixed;

pub const FILE: &str = "Specials";
pub const TABLE: &str = "Galactic Specials";
pub const MODIFIERS: &str = "Galactic Specials Modifier";

/// The specials setting's items, as `NGSPE` lists them.
pub const FEWER: u8 = 0;
pub const AVERAGE: u8 = 1;
pub const MORE: u8 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalacticSpecial {
    /// Stars per special, upper end of the draw.
    pub min_number: i64,
    /// Stars per special, lower end of the draw.
    pub max_number: i64,
    /// Added to the count, indexed by a roll in `0..12`.
    pub d12: [i64; 12],
    /// `%Chance`: for wormholes, the chance one is one-way; `None` where
    /// the data says `N/A`.
    pub chance: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalacticSpecials {
    pub wormholes: GalacticSpecial,
    pub nebulae: GalacticSpecial,
    pub black_holes: GalacticSpecial,
    pub neutron_stars: GalacticSpecial,
    /// The stars per special times this for Fewer and for More (1 when
    /// the table is missing).
    pub fewer: Fixed,
    pub more: Fixed,
}

impl GalacticSpecial {
    /// The stars per special times `k`, truncated as the original's
    /// whole-number-times-fixed then to-integer (`0x6f47f0`, `0x6f3b30`).
    fn scaled(&self, k: Fixed) -> GalacticSpecial {
        let by = |n: i64| Fixed::from_raw(k.raw().saturating_mul(n)).trunc();
        GalacticSpecial {
            min_number: by(self.min_number),
            max_number: by(self.max_number),
            ..self.clone()
        }
    }
}

impl GalacticSpecials {
    /// The counts for the game's specials setting ([`FEWER`],
    /// [`AVERAGE`] or [`MORE`]; anything else is Average).
    pub fn for_setting(&self, setting: u8) -> GalacticSpecials {
        let k = match setting {
            FEWER => self.fewer,
            MORE => self.more,
            _ => return self.clone(),
        };
        GalacticSpecials {
            wormholes: self.wormholes.scaled(k),
            nebulae: self.nebulae.scaled(k),
            black_holes: self.black_holes.scaled(k),
            neutron_stars: self.neutron_stars.scaled(k),
            ..self.clone()
        }
    }
}

pub fn load(set: &RuleSet) -> Result<GalacticSpecials> {
    let cx = Ctx::new(set, FILE, TABLE)?;
    let get = |key: &str| -> Result<GalacticSpecial> {
        let row = cx
            .table
            .row(key)
            .ok_or_else(|| DataError::rules(FILE, format!("table {TABLE}: no row {key:?}")))?;
        let mut d12 = [0; 12];
        for (i, v) in d12.iter_mut().enumerate() {
            *v = cx.i64(row, &format!("D12Mod_{}", i + 1))?;
        }
        Ok(GalacticSpecial {
            min_number: cx.i64(row, "MinNumber")?,
            max_number: cx.i64(row, "MaxNumber")?,
            d12,
            chance: cx.str_or_empty(row, "%Chance").parse().ok(),
        })
    };
    // The modifier is each row's first value (`0x6c7060` reads both
    // columns but uses the first).
    let modifier = |key: &str| {
        Ctx::new(set, FILE, MODIFIERS)
            .ok()
            .and_then(|m| {
                let row = m.table.row(key)?;
                Fixed::parse_decimal(row.cell(0)?.as_str())
            })
            .unwrap_or(Fixed::ONE)
    };
    Ok(GalacticSpecials {
        wormholes: get("Wormholes")?,
        nebulae: get("Nebulae")?,
        black_holes: get("BlackHole")?,
        neutron_stars: get("NeutronStar")?,
        fewer: modifier("FewerMod"),
        more: modifier("MoreMod"),
    })
}

/// `Specials.txt`'s regional and planetary specials (`0x6c7060` reads
/// them; `0x6c8240` places them as the galaxy is made). See
/// `docs/reverse-engineering/planet-specials.md`.
pub mod planet {
    use super::{FEWER, FILE, MORE};
    use crate::error::Result;
    use crate::rules::{Ctx, RuleSet};
    use moo3_core::Fixed;

    pub const REGION_CHANCE: &str = "Region Specials Chance";
    pub const REGIONAL_MODIFIERS: &str = "Regional Specials Modifiers";
    pub const REGIONAL: &str = "Regional Specials";
    pub const PLANETARY_MODIFIERS: &str = "Planetary Specials Modifiers";
    pub const PLANETARY: &str = "Planetary Specials";
    pub const EFFECTS: &str = "EffectTable";
    pub const GUARDIANS: &str = "GuardianSpecials";

    /// A modifier's value as `0x418560` reads it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RollValue {
        Number(Fixed),
        /// `(low:high)`: both ends times `scale` (10 to the most decimals
        /// either end is written with), truncated; the roll is
        /// `[low, high)` divided by `scale`.
        Range {
            low: i64,
            high: i64,
            scale: i64,
        },
    }

    /// One `TAG op= value` item of a cell, as `0x418880` splits it: quotes
    /// and spaces taken out, items split at commas, the operator the
    /// character before `=` if it is one of `* + - / < >`, else `=`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Rollable {
        pub tag: String,
        /// The operator's character (`b'='`, `b'*'`, ...), as the original
        /// keeps it.
        pub op: u8,
        pub value: RollValue,
    }

    /// The items of a modifier cell; an item without `=` or a value is
    /// left out, as the original does.
    pub fn rollables(cell: &str) -> Vec<Rollable> {
        let text: String = cell.chars().filter(|&c| c != '"' && c != ' ').collect();
        let mut out = Vec::new();
        for item in text.split(',') {
            let Some((left, value)) = item.split_once('=') else {
                continue;
            };
            if left.is_empty() || value.is_empty() {
                continue;
            }
            let (tag, op) = match left.as_bytes()[left.len() - 1] {
                c @ (b'*' | b'+' | b'-' | b'/' | b'<' | b'>') => (&left[..left.len() - 1], c),
                _ => (left, b'='),
            };
            let value = if let Some(v) = Fixed::parse_decimal(value) {
                RollValue::Number(v)
            } else {
                let inner: String = value.chars().filter(|&c| c != '(' && c != ')').collect();
                let Some((lo, hi)) = inner.split_once(':') else {
                    continue;
                };
                let decimals = |t: &str| t.split_once('.').map_or(0, |(_, f)| f.len());
                let digits = decimals(lo).max(decimals(hi)).min(9) as u32;
                let scale = 10i64.pow(digits);
                let (Some(l), Some(h)) = (Fixed::parse_decimal(lo), Fixed::parse_decimal(hi))
                else {
                    continue;
                };
                let k = Fixed::from_int(scale);
                RollValue::Range {
                    low: (l * k).trunc(),
                    high: (h * k).trunc(),
                    scale,
                }
            };
            out.push(Rollable {
                tag: tag.to_owned(),
                op,
                value,
            });
        }
        out
    }

    /// One row of a specials table, or of a table a row jumps to.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SpecialRow {
        /// The row heading (a number in the jump tables).
        pub name: String,
        /// `Unicode` and `UnicodeD`: its name and description in the
        /// string tables.
        pub unicode: String,
        pub unicode_d: String,
        /// `ID`: its class (`SpGenerc`, `SpTerfrm`, `SpJumpTb` ...).
        pub class: String,
        /// `SpecChnc`: balls in the draw (0 or less: never drawn).
        pub chance: i64,
        /// `Guard` and `Durable`, where the table has them.
        pub guard: Option<i64>,
        pub durable: Option<i64>,
        /// `JmpTable` and `JmpTblMods` (`NumDice`, `DieSize`, `JumpMod`).
        pub jump_table: String,
        pub jump_mods: Vec<Rollable>,
        pub discover: Vec<Rollable>,
        pub effect: Vec<Rollable>,
        pub params: Vec<Rollable>,
        /// `Outreach`, where the table has it: `Planet`, `Region`,
        /// `System`, `Empire`, or anything else.
        pub outreach: Option<String>,
    }

    /// A table of [`SpecialRow`]s by name.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct SpecialTable {
        pub name: String,
        pub rows: Vec<SpecialRow>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct PlanetSpecials {
        /// `Region Specials Chance` by climate row (`Green0` to `Black`):
        /// the chances of two specials, of one, and of none, as read.
        pub region_chance: Vec<[Fixed; 3]>,
        /// `Regional Specials Modifiers`' first values (1 when missing).
        pub regional_fewer: Fixed,
        pub regional_more: Fixed,
        /// `Planetary Specials Modifiers`' first values (0 when missing).
        pub planetary_fewer: i64,
        pub planetary_more: i64,
        pub regional: SpecialTable,
        pub planetary: SpecialTable,
        /// The tables rows jump to (`CacheTable`, `RuinsTable` ...).
        pub jumps: Vec<SpecialTable>,
        /// `EffectTable`: what an event special starts when it is found,
        /// by `effIdx` (`0x9e3734`, 12 bytes a row).
        pub effects: Vec<EffectRow>,
        /// `GuardianSpecials`: one row for each Antaran X system, in
        /// order (`0x6c7060` reads the first five).
        pub guardians: Vec<GuardianRow>,
    }

    /// A `GuardianSpecials` row, as written: the special's name and
    /// description string ids (`Unicode`, `UnicodeD`), the name the system
    /// takes (`StarName`), the report (`Sitrep`) and a species number
    /// (`Species`).
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct GuardianRow {
        pub name: String,
        pub description: String,
        pub star_name: String,
        pub sitrep: String,
        pub species: i64,
    }

    /// An `EffectTable` row: an event effect class (`EvResApp` ...), the
    /// report it posts and its parameters, as written.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct EffectRow {
        pub class: String,
        pub sitrep: String,
        pub params: String,
    }

    impl PlanetSpecials {
        /// The region chances for the specials setting, each multiplied
        /// by the setting's modifier and rounded (`0x6c7060`).
        pub fn region_chance_for(&self, setting: u8) -> Vec<[i64; 3]> {
            let k = match setting {
                FEWER => self.regional_fewer,
                MORE => self.regional_more,
                _ => Fixed::ONE,
            };
            self.region_chance
                .iter()
                .map(|r| r.map(|c| (c * k).round()))
                .collect()
        }

        /// The planetary modifier for the setting (0 for Average).
        pub fn planetary_for(&self, setting: u8) -> i64 {
            match setting {
                FEWER => self.planetary_fewer,
                MORE => self.planetary_more,
                _ => 0,
            }
        }

        pub fn jump(&self, name: &str) -> Option<&SpecialTable> {
            self.jumps.iter().find(|t| t.name == name)
        }
    }

    fn table(set: &RuleSet, name: &str) -> SpecialTable {
        let Ok(cx) = Ctx::new(set, FILE, name) else {
            return SpecialTable::default();
        };
        let has = |c: &str| cx.table.column(c).is_some();
        let int = |row, c: &str| crate::sheet::Cell(cx.str_or_empty(row, c)).as_i64();
        let text = |row, c: &str| cx.str_or_empty(row, c).to_owned();
        let rows = cx
            .table
            .rows
            .iter()
            .map(|row| SpecialRow {
                name: row.key.clone(),
                unicode: text(row, "Unicode"),
                unicode_d: text(row, "UnicodeD"),
                class: text(row, "ID"),
                chance: int(row, "SpecChnc").unwrap_or(0),
                // An empty cell reads as 0 (`0x6e6230`).
                guard: has("Guard").then(|| int(row, "Guard").unwrap_or(0)),
                durable: has("Durable").then(|| int(row, "Durable").unwrap_or(0)),
                jump_table: text(row, "JmpTable"),
                jump_mods: rollables(cx.str_or_empty(row, "JmpTblMods")),
                discover: rollables(cx.str_or_empty(row, "DiscoverEffect")),
                effect: rollables(cx.str_or_empty(row, "Effect")),
                params: rollables(cx.str_or_empty(row, "Params")),
                outreach: has("Outreach").then(|| text(row, "Outreach")),
            })
            .collect();
        SpecialTable {
            name: name.to_owned(),
            rows,
        }
    }

    /// The tables; any that is missing is empty.
    pub fn load(set: &RuleSet) -> Result<PlanetSpecials> {
        let mut out = PlanetSpecials {
            regional_fewer: Fixed::ONE,
            regional_more: Fixed::ONE,
            ..PlanetSpecials::default()
        };
        if let Ok(cx) = Ctx::new(set, FILE, REGION_CHANCE) {
            for row in &cx.table.rows {
                let mut r = [Fixed::ZERO; 3];
                for (i, v) in r.iter_mut().enumerate() {
                    *v = row
                        .cell(i)
                        .and_then(|c| Fixed::parse_decimal(c.as_str()))
                        .unwrap_or(Fixed::ZERO);
                }
                out.region_chance.push(r);
            }
        }
        if let Ok(cx) = Ctx::new(set, FILE, REGIONAL_MODIFIERS) {
            let first = |key: &str| {
                cx.table
                    .row(key)
                    .and_then(|r| r.cell(0))
                    .and_then(|c| Fixed::parse_decimal(c.as_str()))
            };
            out.regional_fewer = first("FewerMod").unwrap_or(Fixed::ONE);
            out.regional_more = first("MoreMod").unwrap_or(Fixed::ONE);
        }
        if let Ok(cx) = Ctx::new(set, FILE, PLANETARY_MODIFIERS) {
            let first = |key: &str| {
                cx.table
                    .row(key)
                    .and_then(|r| r.cell(0))
                    .and_then(|c| c.as_i64())
            };
            out.planetary_fewer = first("FewerMod").unwrap_or(0);
            out.planetary_more = first("MoreMod").unwrap_or(0);
        }
        out.regional = table(set, REGIONAL);
        out.planetary = table(set, PLANETARY);
        let mut names: Vec<String> = Vec::new();
        for r in out.regional.rows.iter().chain(&out.planetary.rows) {
            if !r.jump_table.is_empty() && !names.contains(&r.jump_table) {
                names.push(r.jump_table.clone());
            }
        }
        for n in names {
            let t = table(set, &n);
            out.jumps.push(t);
        }
        if let Ok(cx) = Ctx::new(set, FILE, EFFECTS) {
            out.effects = cx
                .table
                .rows
                .iter()
                .map(|row| EffectRow {
                    class: cx.str_or_empty(row, "Class").to_owned(),
                    sitrep: cx.str_or_empty(row, "Sitrep").to_owned(),
                    params: cx.str_or_empty(row, "Params").to_owned(),
                })
                .collect();
        }
        if let Ok(cx) = Ctx::new(set, FILE, GUARDIANS) {
            out.guardians = cx
                .table
                .rows
                .iter()
                .take(5)
                .map(|row| GuardianRow {
                    name: cx.str_or_empty(row, "Unicode").to_owned(),
                    description: cx.str_or_empty(row, "UnicodeD").to_owned(),
                    star_name: cx.str_or_empty(row, "StarName").to_owned(),
                    sitrep: cx.str_or_empty(row, "Sitrep").to_owned(),
                    species: cx.i64(row, "Species").unwrap_or(0),
                })
                .collect();
        }
        Ok(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cells_split_as_the_original_does() {
            let r = rollables("\"TFormCst *= (0.10:0.85), Fortify += 2, Bad, mPop=\"");
            assert_eq!(r.len(), 2);
            assert_eq!((r[0].tag.as_str(), r[0].op), ("TFormCst", b'*'));
            // Two decimals: hundredths, each end truncated after scaling.
            assert_eq!(
                r[0].value,
                RollValue::Range {
                    low: 9,
                    high: 84,
                    scale: 100
                }
            );
            assert_eq!(r[1].value, RollValue::Number(Fixed::from_int(2)));
            let d = rollables("Deplete=-1");
            assert_eq!(
                (d[0].op, d[0].value),
                (b'=', RollValue::Number(-Fixed::ONE))
            );
            let w = rollables("Deplete=(10:75)");
            assert_eq!(
                w[0].value,
                RollValue::Range {
                    low: 10,
                    high: 75,
                    scale: 1
                }
            );
        }
    }
}
