//! `Research.txt`: settings for the application projects (individual
//! technologies), read by `0x557d60`.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const FILE: &str = "Research";

/// `ResearchDefaults` and the overrun tables.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchTables {
    /// Share of the first required field level's cost that a project costs
    /// (`Primary Field Cost`, manager `+0x00`).
    pub primary_field_cost: Fixed,
    /// The same for every other required field level (`Secondary Field
    /// Cost`, `+0x08`).
    pub secondary_field_cost: Fixed,
    /// Lowest and highest share of its cost a project gains each turn at
    /// full funding (`Percentage Per Turn`, `+0x10` and `+0x18`).
    pub percent_per_turn: (Fixed, Fixed),
    /// `Oppressometer`: times the empire's slave oppression, added to the
    /// overrun (`TechOver`), discovery (`TechDisc`) and bonus (`TechPosO`)
    /// scores (`+0x20` to `+0x22`).
    pub oppressometer: [i64; 3],
    /// `Ability`: times 5, added to `TechOver` and `TechDisc` (the first)
    /// and `TechPosO` (the second) (`+0x23`, `+0x24`).
    pub ability: [i64; 2],
    /// `Discovery`: an overrun is a discovery when `d100 + TechDisc` is
    /// below it (`+0x25`).
    pub discovery: i64,
    /// `Number Overruns Mod`: taken off the next overrun roll for each
    /// overrun so far (`+0x26`).
    pub overruns_mod: i64,
    /// `Overrequired Primary` and `Secondary`: times how many levels (up to
    /// 2) a project's field is short, taken off `TechOver` (`+0x28`,
    /// `+0x29`).
    pub overrequired: [i64; 2],
    /// `Fundlevel` `Overrun`, by funding level: added to `TechOver`
    /// (`+0x50`).
    pub fund_overrun: Vec<i64>,
    /// `ProjectOverrun`: `(key, share of the cost)`; the first row whose key
    /// is above `TechOver` plus the project's overrun roll gives the progress
    /// past which an overrun happens (`+0x30`).
    pub project_overrun: Vec<(i64, Fixed)>,
    /// `OverrunAmount`: `(key, StartPercent, EndPercent)`; the first row
    /// whose key is above the project's progress in percent gives the range
    /// of the overrun, in percent of the cost (`+0x3c`).
    pub overrun_amount: Vec<(i64, i64, i64)>,
    /// `OverrunBonus`: `(key, Amount)`, the bonus share of the overrun total
    /// at completion (`+0x48`).
    pub overrun_bonus: Vec<(i64, Fixed)>,
}

pub fn load(set: &RuleSet) -> Result<ResearchTables> {
    let cx = Ctx::new(set, FILE, "ResearchDefaults")?;
    let value = |key: &str, column: &str| -> Result<Fixed> {
        let row = cx.table.row(key).ok_or_else(|| {
            DataError::rules(FILE, format!("table ResearchDefaults: no row {key:?}"))
        })?;
        let s = cx.str(row, column)?;
        Fixed::parse_decimal(s).ok_or_else(|| {
            DataError::rules(
                FILE,
                format!("table ResearchDefaults, row {key:?}, column {column}: expected a number, got {s:?}"),
            )
        })
    };
    let int = |key: &str, column: &str| -> Result<i64> { Ok(value(key, column)?.trunc()) };
    let keyed = |table: &str, columns: &[&str]| -> Result<Vec<(i64, Vec<Fixed>)>> {
        let cx = Ctx::new(set, FILE, table)?;
        cx.table
            .rows
            .iter()
            .map(|row| {
                let key = Fixed::parse_decimal(&row.key).ok_or_else(|| {
                    DataError::rules(FILE, format!("table {table}: bad row key {:?}", row.key))
                })?;
                let values = columns
                    .iter()
                    .map(|c| {
                        let s = cx.str(row, c)?;
                        Fixed::parse_decimal(s).ok_or_else(|| {
                            DataError::rules(
                                FILE,
                                format!("table {table}, row {:?}, column {c}: expected a number, got {s:?}", row.key),
                            )
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok((key.trunc(), values))
            })
            .collect()
    };
    let fund = Ctx::new(set, FILE, "Fundlevel")?;
    Ok(ResearchTables {
        oppressometer: [
            int("Oppressometer", "Default1")?,
            int("Oppressometer", "Default2")?,
            int("Oppressometer", "Default3")?,
        ],
        ability: [int("Ability", "Default1")?, int("Ability", "Default2")?],
        discovery: int("Discovery", "Default1")?,
        overruns_mod: int("Number Overruns Mod", "Default1")?,
        overrequired: [
            int("Overrequired Primary", "Default1")?,
            int("Overrequired Secondary", "Default1")?,
        ],
        fund_overrun: fund
            .table
            .rows
            .iter()
            .map(|r| fund.i64(r, "Overrun"))
            .collect::<Result<_>>()?,
        project_overrun: keyed("ProjectOverrun", &["Percentage"])?
            .into_iter()
            .map(|(k, v)| (k, v[0]))
            .collect(),
        overrun_amount: keyed("OverrunAmount", &["StartPercent", "EndPercent"])?
            .into_iter()
            .map(|(k, v)| (k, v[0].trunc(), v[1].trunc()))
            .collect(),
        overrun_bonus: keyed("OverrunBonus", &["Amount"])?
            .into_iter()
            .map(|(k, v)| (k, v[0]))
            .collect(),
        primary_field_cost: value("Primary Field Cost", "Default1")?,
        secondary_field_cost: value("Secondary Field Cost", "Default1")?,
        percent_per_turn: (
            value("Percentage Per Turn", "Default1")?,
            value("Percentage Per Turn", "Default2")?,
        ),
    })
}
