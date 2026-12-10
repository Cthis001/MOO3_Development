//! `habitability.txt`, table `PlanetHabitability`: each species family's
//! preferred atmosphere and temperature.
//!
//! The file has eleven more tables (fertility, terraforming, growth,
//! population caps ...). They are readable through the generic
//! [`Spreadsheet`](crate::Spreadsheet) API until the simulation needs them
//! typed.

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const FILE: &str = "habitability";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeciesHabitability {
    /// Species family index (row key). Matches `Species` in `racemodifiers`.
    pub species: i64,
    pub name: String,
    pub atmosphere_factor: i64,
    pub temperature_factor: i64,
}

pub fn load(set: &RuleSet) -> Result<Vec<SpeciesHabitability>> {
    let cx = Ctx::new(set, FILE, "PlanetHabitability")?;
    cx.table
        .rows
        .iter()
        .map(|row| {
            Ok(SpeciesHabitability {
                species: cx.key_i64(row)?,
                name: cx.str(row, "Race_Name")?.to_owned(),
                atmosphere_factor: cx.i64(row, "Atmosphere_factor")?,
                temperature_factor: cx.i64(row, "Temp_factor")?,
            })
        })
        .collect()
}
