//! The tables behind population limits and growth, from `habitability.txt`
//! (loaded by the original's `0x6c9c00`) and `Population.txt`
//! (`0x6b8840`). See `docs/reverse-engineering/population.md`.
//!
//! Each list is stored the way the original indexes it, including its
//! off-by-one in `SubterraneanMods`.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use crate::sheet::Row;

pub const HABITABILITY: &str = "habitability";

/// Climate classes, best first: Paradise, Sweet Spot, G1, G2, Y1, Y2, R1,
/// R2.
pub const CLASSES: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopulationTables {
    /// `PlanetRings`: a planet is in class `i + 1` when its climate
    /// distance is over `ring_limits[i]` (`int(diameter² × 25)`); only the
    /// first seven are used.
    pub ring_limits: [i64; CLASSES],
    /// `PopCapRing`, by class.
    pub cap_by_class: [Fixed; CLASSES],
    /// `PopCapSize`, by planet size (index 0 is 0).
    pub cap_by_size: [Fixed; 13],
    /// `SubterraneanMods`, as the original stores it: index `s` holds the
    /// row for size `s + 1`, and index 12 stays 0.
    pub subterranean: [Fixed; 13],
    /// `FlyMods`, by `round(atmosphere / 10) - 1`.
    pub fly: [Fixed; 12],
    /// `AquaticMods`, by `round(temperature index / 10) - 1`.
    pub aquatic: [Fixed; 10],
    /// `EcosystemMods`: no ecosystem, then very sparse (-2) to very dense
    /// (2).
    pub ecosystem: [Fixed; 6],
    /// `FertilityLevel`: `[density + 2][class]`, 1 to 9.
    pub fertility: [[u8; CLASSES]; 5],
    /// `MaxGrowthRate` by fertility (index 0 is -1 in the original).
    pub growth_rate: [Fixed; 10],
    /// By species: the gravity class (0 zero to 4 crushing) with the
    /// highest `PlanetaryGravityModifier`, the first on a tie (`0x6c9c00`
    /// keeps this; `0x6ca930` reads it).
    pub preferred_gravity: Vec<u8>,
    /// `TerraformCost`.
    pub terraform: TerraformCost,
}

/// `TerraformCost` (`0x6c9c00` keeps it at `+0x3f8`): what moving a
/// planet's climate costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerraformCost {
    /// `RingEquivDist`, first column: the climate distance of one price
    /// step (8).
    pub step: Fixed,
    /// `RingEquivDist`, second column over 100: the share of what has been
    /// done that upkeep costs each turn (0.05).
    pub upkeep: Fixed,
    /// By `TFormRin` level (rows 0 to 8): the price multiplier from one
    /// step to the next, and the price of the first step.
    pub levels: [(Fixed, Fixed); 9],
}

fn terraform_cost(set: &RuleSet) -> Result<TerraformCost> {
    let cx = Ctx::new(set, HABITABILITY, "TerraformCost")?;
    let rows = &cx.table.rows;
    let first = rows
        .first()
        .ok_or_else(|| DataError::rules(cx.file, "TerraformCost has no rows"))?;
    let mut levels = [(Fixed::ZERO, Fixed::ZERO); 9];
    for (row, slot) in rows.iter().skip(1).zip(levels.iter_mut()) {
        *slot = (cell(&cx, row, 0)?, cell(&cx, row, 1)?);
    }
    Ok(TerraformCost {
        step: cell(&cx, first, 0)?,
        upkeep: cell(&cx, first, 1)?.div_int(100),
        levels,
    })
}

fn bad(cx: &Ctx<'_>, row: &Row, got: &str) -> DataError {
    DataError::rules(
        cx.file,
        format!(
            "table {}, row {:?} (line {}): expected a number, got {got:?}",
            cx.table.name, row.key, row.line
        ),
    )
}

fn cell(cx: &Ctx<'_>, row: &Row, col: usize) -> Result<Fixed> {
    let s = row.cell(col).map_or("", |c| c.0);
    Fixed::parse_decimal(s).ok_or_else(|| bad(cx, row, s))
}

/// The first column of each row, in row order, into `out[offset..]`.
fn column<const N: usize>(set: &RuleSet, table: &str, offset: usize) -> Result<[Fixed; N]> {
    let cx = Ctx::new(set, HABITABILITY, table)?;
    let mut out = [Fixed::ZERO; N];
    for (row, slot) in cx.table.rows.iter().zip(out.iter_mut().skip(offset)) {
        *slot = cell(&cx, row, 0)?;
    }
    Ok(out)
}

pub fn load(set: &RuleSet) -> Result<PopulationTables> {
    let rings: [Fixed; CLASSES] = column(set, "PlanetRings", 0)?;
    let ring_limits = rings.map(|d| (d * d * Fixed::from_int(25)).trunc());
    // SubterraneanMods: the original reads rows 1..=12 into slots 1..=12,
    // so slot s gets the row for size s + 1.
    let sub_rows: [Fixed; 13] = column(set, "SubterraneanMods", 0)?;
    let mut subterranean = [Fixed::ZERO; 13];
    subterranean[1..12].copy_from_slice(&sub_rows[1..12]);

    let cx = Ctx::new(set, HABITABILITY, "FertilityLevel")?;
    let mut fertility = [[1u8; CLASSES]; 5];
    for (r, row) in cx.table.rows.iter().take(5).enumerate() {
        // Rows run from very dense (2) down to very sparse (-2).
        for (c, slot) in fertility[4 - r].iter_mut().enumerate() {
            let s = row.cell(c).map_or("", |c| c.0);
            *slot = s.trim().parse().map_err(|_| bad(&cx, row, s))?;
        }
    }
    let cx = Ctx::new(set, HABITABILITY, "PlanetaryGravityModifier")?;
    let mut preferred_gravity = Vec::new();
    for row in &cx.table.rows {
        let mut best = 0u8;
        let mut best_v = cell(&cx, row, 0)?;
        for c in 1..5 {
            let v = cell(&cx, row, c)?;
            if v > best_v {
                best = c as u8;
                best_v = v;
            }
        }
        preferred_gravity.push(best);
    }
    let mut growth_rate: [Fixed; 10] = column(set, "MaxGrowthRate", 1)?;
    growth_rate[0] = Fixed::from_int(-1);
    Ok(PopulationTables {
        ring_limits,
        cap_by_class: column(set, "PopCapRing", 0)?,
        cap_by_size: column(set, "PopCapSize", 1)?,
        subterranean,
        fly: column(set, "FlyMods", 0)?,
        aquatic: column(set, "AquaticMods", 0)?,
        ecosystem: column(set, "EcosystemMods", 0)?,
        fertility,
        growth_rate,
        preferred_gravity,
        terraform: terraform_cost(set)?,
    })
}
