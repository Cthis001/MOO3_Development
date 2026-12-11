//! `Research.txt`: settings for the application projects (individual
//! technologies), read by `0x557d60`.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const FILE: &str = "Research";

/// `ResearchDefaults`.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    Ok(ResearchTables {
        primary_field_cost: value("Primary Field Cost", "Default1")?,
        secondary_field_cost: value("Secondary Field Cost", "Default1")?,
        percent_per_turn: (
            value("Percentage Per Turn", "Default1")?,
            value("Percentage Per Turn", "Default2")?,
        ),
    })
}
