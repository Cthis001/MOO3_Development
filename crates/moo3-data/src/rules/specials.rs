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
