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
    /// Modifiers of the race's default pick in `RaceCreativity` (the
    /// columns marked `0` or `R`, all applied), e.g. `TechKnow += 8`.
    pub creativity: Vec<Modifier>,
    /// Modifiers of the race's default picks in every table `RacePicks`
    /// names (mining, manufacturing, research and so on, creativity
    /// included): `0x6c9410` applies them all to a premade race.
    pub picks: Vec<Modifier>,
}

pub fn load(set: &RuleSet) -> Result<Vec<Race>> {
    let cx = Ctx::new(set, FILE, "Racemod")?;
    let num = |row, col| cx.str_or_empty(row, col);
    let sheet = set.require(FILE)?;
    let creativity = sheet.table("RaceCreativity");
    let pick_tables = pick_tables(sheet);
    cx.table
        .rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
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
                creativity: match creativity {
                    Some(t) => default_picks(t, i)?,
                    None => Vec::new(),
                },
                picks: {
                    let mut all = Vec::new();
                    for t in &pick_tables {
                        all.extend(default_picks(t, i)?);
                    }
                    all
                },
            })
        })
        .collect()
}

/// The race-attribute tables `RacePicks` names (its `TableSelect` column),
/// in order.
fn pick_tables(sheet: &crate::sheet::Spreadsheet) -> Vec<&crate::sheet::Table> {
    let Some(picks) = sheet.table("RacePicks") else {
        return Vec::new();
    };
    let Some(select) = picks.column("TableSelect") else {
        return Vec::new();
    };
    picks
        .rows
        .iter()
        .filter_map(|r| r.cell(select).and_then(|c| sheet.table(c.as_str().trim())))
        .collect()
}

/// The modifiers of a race's default picks in a race-attribute table: the
/// pick rows follow four heading rows (`kUnicode`, `kUnicodD`, `Modifiers`,
/// `Custom`) in `Racemod` order, and every column marked `0` or `R` is
/// applied (`0x6c9410`). Columns 0 and 1 are Species and Race.
fn default_picks(table: &crate::sheet::Table, race_row: usize) -> Result<Vec<Modifier>> {
    let (Some(picks), Some(mods)) = (table.rows.get(race_row + 4), table.rows.get(2)) else {
        return Ok(Vec::new());
    };
    fn text(row: &crate::sheet::Row, col: usize) -> &str {
        row.cell(col).map_or("", |c| c.as_str().trim())
    }
    let mut out = Vec::new();
    for col in 2..table.columns.len() {
        if matches!(text(picks, col), "0" | "R") {
            let m = text(mods, col);
            if !m.is_empty() && m != "None" {
                out.extend(crate::modifier::parse_list(m).map_err(|e| {
                    crate::error::DataError::rules(
                        FILE,
                        format!("table {}: bad modifier {:?}", table.name, e.item),
                    )
                })?);
            }
        }
    }
    Ok(out)
}

/// One of a race's marked traits, as CHOOSE PLAYER RACE lists them under
/// the race (`0x423420`): the attribute and the level the race has, both
/// as keys of the display strings (`Diplomac` and `Superior`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trait {
    pub attribute: String,
    pub level: String,
}

/// A race's species and race numbers, with its marked traits.
pub type RaceTraits = ((i64, i64), Vec<Trait>);

/// Every race's marked traits, keyed by species and race (the `Species`
/// and `Race` columns). The `RacePicks` table names the attribute tables
/// in order, each with its label (`kUnicode`); in each of those tables a
/// race's row marks its trait with `R`, and the column's `kUnicode` row
/// names the level. Columns marked `0` are the race's other default picks,
/// which the screen does not list.
pub fn traits(set: &RuleSet) -> Result<Vec<RaceTraits>> {
    let sheet = set.require(FILE)?;
    let mut out: Vec<RaceTraits> = Vec::new();
    let Some(picks) = sheet.table("RacePicks") else {
        return Ok(out);
    };
    let (Some(select), Some(label)) = (picks.column("TableSelect"), picks.column("kUnicode"))
    else {
        return Ok(out);
    };
    fn text(row: &crate::sheet::Row, col: usize) -> &str {
        row.cell(col).map_or("", |c| c.as_str().trim())
    }
    for pick in &picks.rows {
        let Some(table) = sheet.table(text(pick, select)) else {
            continue;
        };
        let (Some(levels), Some(species), Some(race)) = (
            table.row("kUnicode"),
            table.column("Species"),
            table.column("Race"),
        ) else {
            continue;
        };
        for row in &table.rows {
            let key = (
                crate::sheet::Cell(text(row, species)).as_i64(),
                crate::sheet::Cell(text(row, race)).as_i64(),
            );
            let (Some(s), Some(r)) = key else {
                continue;
            };
            for col in 0..table.columns.len() {
                if text(row, col) != "R" {
                    continue;
                }
                let t = Trait {
                    attribute: text(pick, label).to_owned(),
                    level: text(levels, col).to_owned(),
                };
                match out.iter_mut().find(|(k, _)| *k == (s, r)) {
                    Some((_, list)) => list.push(t),
                    None => out.push(((s, r), vec![t])),
                }
            }
        }
    }
    Ok(out)
}
