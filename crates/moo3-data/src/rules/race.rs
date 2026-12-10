//! `racemodifiers.txt`, table `Racemod`: the playable races and the
//! modifiers each one gets.

use super::{Ctx, RuleSet};
use crate::error::Result;
use crate::modifier::Modifier;

pub const FILE: &str = "racemodifiers";

#[derive(Debug, Clone, PartialEq)]
pub struct Race {
    /// Row heading, e.g. `HUMAN` or `Plant`.
    pub name: String,
    /// Index in the race-selection UI; `None` for species-only rows (-1).
    pub ui_species: Option<i64>,
    /// Species family; matches [`SpeciesHabitability::species`](super::SpeciesHabitability).
    pub species: i64,
    /// Race number within the species family.
    pub race: i64,
    pub modifiers: Vec<Modifier>,
    /// The remaining columns are optional in the data: the Human row leaves
    /// them blank (a known quirk of the shipped file).
    pub bio_food: Option<f64>,
    pub mineral_food: Option<f64>,
    pub pop_food: Option<f64>,
    pub food_value: Option<f64>,
    pub environment: Option<i64>,
    pub techs: Option<i64>,
}

pub fn load(set: &RuleSet) -> Result<Vec<Race>> {
    let cx = Ctx::new(set, FILE, "Racemod")?;
    let num = |row, col| cx.str_or_empty(row, col);
    cx.table
        .rows
        .iter()
        .map(|row| {
            Ok(Race {
                name: row.key.clone(),
                ui_species: super::opt(cx.i64(row, "UISpecies")?),
                species: cx.i64(row, "Species")?,
                race: cx.i64(row, "Race")?,
                modifiers: cx.modifiers(row, "Modifiers")?,
                bio_food: crate::sheet::parse_number(num(row, "BioFood")),
                mineral_food: crate::sheet::parse_number(num(row, "MinFood")),
                pop_food: crate::sheet::parse_number(num(row, "PopFood")),
                food_value: crate::sheet::parse_number(num(row, "FoodVal")),
                environment: crate::sheet::Cell(num(row, "Environ")).as_i64(),
                techs: crate::sheet::Cell(num(row, "Techs")).as_i64(),
            })
        })
        .collect()
}
