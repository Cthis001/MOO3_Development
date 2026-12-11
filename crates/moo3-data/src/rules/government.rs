//! Governments and taxes: `GovernModifiers.txt` (loaded by the original's
//! `0x687d40`), the race's government series from `racemodifiers.txt`
//! (`0x6c9410`) and `UnrestTaxAdjustment` from `unrest.txt` (`0x687550`).
//! See `docs/reverse-engineering/government-unrest-research.md`.

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use crate::sheet::Row;

pub const FILE: &str = "GovernModifiers";
pub const RACES: &str = "racemodifiers";
pub const UNREST: &str = "unrest";

/// The eleven governments, in the column order of every government table
/// (the original's `eGovtType`): Unique, Despotism, Monarchy, Oligarchy,
/// Constitutional Monarchy, Corporate, Democracy, Parliamentary,
/// Republicanism, Hive, Unification.
pub const GOVERNMENTS: usize = 11;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GovernmentTables {
    /// `SpecGovernment`, by species family (row position): how much each
    /// species likes each government. The starting government is drawn
    /// with these as weights.
    pub preference: Vec<[i64; GOVERNMENTS]>,
    /// `GovtTaxPercents`: the normal total tax, in percent.
    pub total_tax: [i64; GOVERNMENTS],
    /// `GovtTaxPercents`: the empire's part of the total, in percent of it.
    pub empire_tax: [i64; GOVERNMENTS],
    /// `GovtTaxPercents`: the system's part of the total, in percent of it.
    pub system_tax: [i64; GOVERNMENTS],
    /// The government series each race starts in, by `Racemod` row: 0
    /// Unique, 1 Absolutist, 2 Representative, 3 Collectivist (the
    /// `_GSeries` modifier of the race's default pick in
    /// `RaceGovernmentSeries`). `None` when the race has no default pick.
    pub race_series: Vec<Option<u8>>,
    /// `UnrestTaxAdjustment`: `(unrest, tax points)`, by rising unrest. The
    /// first row whose unrest is at least the planet's gives the change; the
    /// last row covers everything above.
    pub unrest_tax_adjustment: Vec<(i64, i64)>,
}

impl GovernmentTables {
    /// Tax points the viceroy allows over the normal rate at `unrest`
    /// (`0x685020`). The original compares unsigned, so negative unrest
    /// falls through to the last row.
    pub fn tax_adjustment(&self, unrest: i64) -> i64 {
        let unrest = unrest as u32;
        self.unrest_tax_adjustment
            .iter()
            .find(|&&(k, _)| unrest <= k as u32)
            .or(self.unrest_tax_adjustment.last())
            .map_or(0, |&(_, v)| v)
    }
}

/// An integer cell read like `atoi` (the leading digits, 0 if none), as the
/// original reads these tables.
fn atoi(s: &str) -> i64 {
    let t = s.trim();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let mut v: i64 = 0;
    for c in digits.chars().take_while(char::is_ascii_digit) {
        v = v
            .saturating_mul(10)
            .saturating_add(i64::from(c as u8 - b'0'));
    }
    if neg {
        -v
    } else {
        v
    }
}

fn cell(row: &Row, col: usize) -> &str {
    row.cell(col).map_or("", |c| c.as_str())
}

fn govs(row: &Row) -> [i64; GOVERNMENTS] {
    std::array::from_fn(|g| atoi(cell(row, g)))
}

fn row<'a>(cx: &Ctx<'a>, i: usize) -> Result<&'a Row> {
    cx.table.rows.get(i).ok_or_else(|| {
        DataError::rules(
            cx.file,
            format!("table {}: expected at least {} rows", cx.table.name, i + 1),
        )
    })
}

/// The `_GSeries` value of the race's default pick: the last column whose
/// cell is `0` or `R` (`0x6c9410` applies each in turn). Pick rows follow
/// the four heading rows in `Racemod` order.
fn series(cx: &Ctx<'_>, race_row: usize) -> Option<u8> {
    let picks = cx.table.rows.get(race_row + 4)?;
    let modifiers = cx.table.rows.get(2)?;
    let mut out = None;
    // Columns 0 and 1 are Species and Race.
    for col in 2..cx.table.columns.len() {
        if matches!(cell(picks, col), "0" | "R") {
            let m = cell(modifiers, col);
            if let Some(v) = m.split_once('=').map(|(_, v)| atoi(v)) {
                out = u8::try_from(v).ok();
            }
        }
    }
    out
}

pub fn load(set: &RuleSet) -> Result<GovernmentTables> {
    let spec = Ctx::new(set, FILE, "SpecGovernment")?;
    let tax = Ctx::new(set, FILE, "GovtTaxPercents")?;
    let picks = Ctx::new(set, RACES, "RaceGovernmentSeries")?;
    let races = Ctx::new(set, RACES, "Racemod")?;
    let unrest = Ctx::new(set, UNREST, "UnrestTaxAdjustment")?;
    Ok(GovernmentTables {
        preference: spec.table.rows.iter().map(govs).collect(),
        total_tax: govs(row(&tax, 0)?),
        empire_tax: govs(row(&tax, 1)?),
        system_tax: govs(row(&tax, 2)?),
        race_series: (0..races.table.rows.len())
            .map(|i| series(&picks, i))
            .collect(),
        unrest_tax_adjustment: unrest
            .table
            .rows
            .iter()
            .map(|r| (atoi(&r.key), atoi(cell(r, 0))))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atoi_reads_leading_digits() {
        assert_eq!(atoi("35"), 35);
        assert_eq!(atoi("-4"), -4);
        assert_eq!(atoi("X"), 0);
        assert_eq!(atoi(" 12abc"), 12);
    }

    #[test]
    fn tax_adjustment_by_unrest() {
        let t = GovernmentTables {
            preference: Vec::new(),
            total_tax: [0; GOVERNMENTS],
            empire_tax: [0; GOVERNMENTS],
            system_tax: [0; GOVERNMENTS],
            race_series: Vec::new(),
            unrest_tax_adjustment: vec![(0, 3), (10, 1), (30, -2)],
        };
        assert_eq!(t.tax_adjustment(0), 3);
        assert_eq!(t.tax_adjustment(5), 1);
        assert_eq!(t.tax_adjustment(30), -2);
        assert_eq!(t.tax_adjustment(99), -2);
        assert_eq!(t.tax_adjustment(-1), -2);
    }
}
