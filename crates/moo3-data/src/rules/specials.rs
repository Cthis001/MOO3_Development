//! `Specials.txt`, table `Galactic Specials`: how many wormholes, nebulae,
//! black holes and neutron stars a galaxy gets. The original's count is
//! `stars / b + D12Mod[d12]` with `b` drawn between `MaxNumber` and
//! `MinNumber` (`0x6c8610`); see
//! `docs/reverse-engineering/galaxy-generation.md`.

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const FILE: &str = "Specials";
pub const TABLE: &str = "Galactic Specials";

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
    Ok(GalacticSpecials {
        wormholes: get("Wormholes")?,
        nebulae: get("Nebulae")?,
        black_holes: get("BlackHole")?,
        neutron_stars: get("NeutronStar")?,
    })
}
