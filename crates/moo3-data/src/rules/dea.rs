//! `DEATables.txt`: the numbers behind planet economy areas (DEAs),
//! loaded the way the original's `0x667f90` reads them. See
//! `docs/reverse-engineering/economy-tables.md`.
//!
//! The original reads each table with fixed loop bounds, so some tables are
//! read only in part (a column or row it never asks for) and cells it asks
//! for but the file lacks stay 0. Both are kept. Grids are indexed the way
//! the original stores them; each field says which way round.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const FILE: &str = "DEATables";

/// The eight economy area types, in the column order of `BaseCapacity`,
/// `BaseCost` and `PopulationReq`.
pub const AREA_NAMES: [&str; 8] = [
    "Bioharvest",
    "Mine",
    "Industry",
    "Research",
    "Government",
    "Military",
    "Recreation",
    "Spaceport",
];

/// Area types the loader reads from the per-type tables: all but
/// Spaceport.
pub const READ_AREAS: usize = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeaTables {
    /// `MineralTerrainMod`: `[species][terrain]`, 21 rows read (the file
    /// has 20), terrain 0 plain, 1 broken, 2 mountain. Integers.
    pub mineral_terrain: [[i64; 3]; 21],
    /// `MineEfficiency`, Very Poor to Ultra Rich. Integers.
    pub mine_efficiency: [i64; 6],
    /// `EcoSystemMod`: `[row][RareHarvestVal, PollutionAbsorbed]`.
    pub ecosystem: [[Fixed; 2]; 5],
    /// `BioDiversityMod`: `RareHarvestVal` by row.
    pub biodiversity: [Fixed; 5],
    /// `FertilityTerrainMod`: `[species][terrain]`, 21 rows read (the file
    /// has 19). Integers.
    pub fertility_terrain: [[i64; 3]; 21],
    /// `FertilityEfficiency`, Toxic to Lush.
    pub fertility_efficiency: [Fixed; 9],
    /// `PopulationReq`: `[area][row]`, Spaceport not read.
    pub population_req: [[Fixed; 2]; READ_AREAS],
    /// `FactoryConversionRate`: `[level][Minerals, BioHarvest]`, levels
    /// Base and +1 to +6.
    pub factory_conversion: [[Fixed; 2]; 7],
    /// `BaseCapacity`: `[area][row]`, Spaceport not read. Integers.
    pub base_capacity: [[i64; 2]; READ_AREAS],
    /// `BaseValues`: named constants, in row order.
    pub base_values: Vec<(String, Fixed)>,
    /// `BaseCost` by area, Spaceport not read. Integers.
    pub base_cost: [i64; READ_AREAS],
    /// `GovDimRet`: by number of government areas (column `Ignore`, then 1
    /// to 10+).
    pub gov_dim_ret: [Fixed; 11],
    /// `RecDimRet`: `[areas][row]`.
    pub rec_dim_ret: [[Fixed; 4]; 11],
    /// `MilDimRet`: `[areas][row]`.
    pub mil_dim_ret: [[Fixed; 4]; 11],
    /// `GovInfrastructure`: `[Base, System, Sector, Empire][row]`.
    pub gov_infrastructure: [[Fixed; 5]; 4],
    /// `GovTaxMoney`: `[Base, System, Sector, Empire][row]`.
    pub gov_tax_money: [[Fixed; 5]; 4],
    /// `GovUnrestReduce`: `[Base, System, Sector, Empire][row]`.
    pub gov_unrest_reduce: [[Fixed; 5]; 4],
    /// `MilDEA`: `[ExtraRgn, DraftPool, UnrestRed][row]`; `Outreach` is not
    /// read.
    pub mil_dea: [[Fixed; 5]; 3],
    /// `RecDEA`: `[UnrestRed, Tourism][row]`; `Outreach` is not read.
    pub rec_dea: [[Fixed; 4]; 2],
    /// `GravityEffects`: `[planet gravity][preferred gravity]`, each a
    /// column of `GravityPenalties`. Integers.
    pub gravity_effects: [[u8; 5]; 5],
    /// `GravityPenalties`: `[None, Med, High][Efficiency, Maintenance]`.
    pub gravity_penalties: [[Fixed; 2]; 3],
    /// `UnrestPenalties`, Content to Subjugated.
    pub unrest_penalties: [Fixed; 6],
    /// `PortDistanceDiminish`: `[jumps - 1][row]`.
    pub port_distance: [[Fixed; 12]; 4],
    /// `PollutionMess`: `[row][EfficiencyMultiplier, MessLevel, Tolerant,
    /// SaurianAdaptibility]`; `SaurianAndTolerant` is not read.
    pub pollution: [[Fixed; 4]; 20],
    /// `OverDriveProd`: `[ratio 1:1 to 8:1]`, each column's rows.
    pub overdrive_production: Vec<Vec<Fixed>>,
    /// `OverDriveRsch`: as `overdrive_production`.
    pub overdrive_research: Vec<Vec<Fixed>>,
}

impl DeaTables {
    /// A `BaseValues` constant by its row name.
    pub fn base_value(&self, name: &str) -> Option<Fixed> {
        self.base_values
            .iter()
            .find(|(n, _)| n == name)
            .map(|&(_, v)| v)
    }
}

fn bad(cx: &Ctx<'_>, col: usize, row: usize, got: &str) -> DataError {
    DataError::rules(
        cx.file,
        format!(
            "table {}, column {col}, row {row}: expected a number, got {got:?}",
            cx.table.name
        ),
    )
}

/// The cell the original's `0x6f63b0(table, col, row)` returns; `None`
/// past the end.
fn raw<'a>(cx: &Ctx<'a>, col: usize, row: usize) -> Option<&'a str> {
    cx.table.rows.get(row)?.cell(col).map(|c| c.0)
}

/// A decimal cell (`0x6f3da0`, fraction truncated); 0 when missing.
fn dec(cx: &Ctx<'_>, col: usize, row: usize) -> Result<Fixed> {
    match raw(cx, col, row) {
        None => Ok(Fixed::ZERO),
        Some(s) => Fixed::parse_decimal(s).ok_or_else(|| bad(cx, col, row, s)),
    }
}

/// An integer cell (`0x6e6230`, read like `atoi`: the leading digits); 0
/// when missing.
fn int(cx: &Ctx<'_>, col: usize, row: usize) -> Result<i64> {
    let Some(s) = raw(cx, col, row) else {
        return Ok(0);
    };
    let t = s.trim();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if end == 0 {
        return if t.is_empty() {
            Ok(0)
        } else {
            Err(bad(cx, col, row, s))
        };
    }
    let v: i64 = digits[..end].parse().map_err(|_| bad(cx, col, row, s))?;
    Ok(if neg { -v } else { v })
}

/// `out[a][b]` from cell `(col, row)` = `at(a, b)`.
fn grid<T: Copy + Default, const A: usize, const B: usize>(
    cx: &Ctx<'_>,
    read: impl Fn(&Ctx<'_>, usize, usize) -> Result<T>,
    at: impl Fn(usize, usize) -> (usize, usize),
) -> Result<[[T; B]; A]> {
    let mut out = [[T::default(); B]; A];
    for (a, line) in out.iter_mut().enumerate() {
        for (b, slot) in line.iter_mut().enumerate() {
            let (col, row) = at(a, b);
            *slot = read(cx, col, row)?;
        }
    }
    Ok(out)
}

/// `out[a]` from cell `at(a)`.
fn list<T: Copy + Default, const A: usize>(
    cx: &Ctx<'_>,
    read: impl Fn(&Ctx<'_>, usize, usize) -> Result<T>,
    at: impl Fn(usize) -> (usize, usize),
) -> Result<[T; A]> {
    let mut out = [T::default(); A];
    for (a, slot) in out.iter_mut().enumerate() {
        let (col, row) = at(a);
        *slot = read(cx, col, row)?;
    }
    Ok(out)
}

pub fn load(set: &RuleSet) -> Result<DeaTables> {
    let t = |name: &str| Ctx::new(set, FILE, name);
    // [row][col]
    let by_row = |a, b| (b, a);
    // [col][row]
    let by_col = |a, b| (a, b);
    let first_row = |a| (a, 0);
    let first_col = |a| (0, a);

    let cx = t("BaseValues")?;
    let base_values = (0..24)
        .map(|row| {
            let name = cx
                .table
                .rows
                .get(row)
                .map_or(String::new(), |r| r.key.clone());
            Ok((name, dec(&cx, 0, row)?))
        })
        .collect::<Result<_>>()?;

    let overdrive = |name: &str| -> Result<Vec<Vec<Fixed>>> {
        let cx = t(name)?;
        let rows = cx.table.rows.len();
        (0..8)
            .map(|col| (0..rows).map(|row| dec(&cx, col, row)).collect())
            .collect()
    };

    let ge: [[i64; 5]; 5] = grid(&t("GravityEffects")?, int, by_col)?;
    Ok(DeaTables {
        mineral_terrain: grid(&t("MineralTerrainMod")?, int, by_row)?,
        mine_efficiency: list(&t("MineEfficiency")?, int, first_row)?,
        ecosystem: grid(&t("EcoSystemMod")?, dec, by_row)?,
        biodiversity: list(&t("BioDiversityMod")?, dec, first_col)?,
        fertility_terrain: grid(&t("FertilityTerrainMod")?, int, by_row)?,
        fertility_efficiency: list(&t("FertilityEfficiency")?, dec, first_row)?,
        population_req: grid(&t("PopulationReq")?, dec, by_col)?,
        factory_conversion: grid(&t("FactoryConversionRate")?, dec, by_col)?,
        base_capacity: grid(&t("BaseCapacity")?, int, by_col)?,
        base_values,
        base_cost: list(&t("BaseCost")?, int, first_row)?,
        gov_dim_ret: list(&t("GovDimRet")?, dec, first_row)?,
        rec_dim_ret: grid(&t("RecDimRet")?, dec, by_col)?,
        mil_dim_ret: grid(&t("MilDimRet")?, dec, by_col)?,
        gov_infrastructure: grid(&t("GovInfrastructure")?, dec, by_col)?,
        gov_tax_money: grid(&t("GovTaxMoney")?, dec, by_col)?,
        gov_unrest_reduce: grid(&t("GovUnrestReduce")?, dec, by_col)?,
        mil_dea: grid(&t("MilDEA")?, dec, by_col)?,
        rec_dea: grid(&t("RecDEA")?, dec, by_col)?,
        gravity_effects: ge.map(|r| r.map(|v| v.clamp(0, 2) as u8)),
        gravity_penalties: grid(&t("GravityPenalties")?, dec, by_col)?,
        unrest_penalties: list(&t("UnrestPenalties")?, dec, first_row)?,
        port_distance: grid(&t("PortDistanceDiminish")?, dec, by_col)?,
        pollution: grid(&t("PollutionMess")?, dec, by_row)?,
        overdrive_production: overdrive("OverDriveProd")?,
        overdrive_research: overdrive("OverDriveRsch")?,
    })
}
