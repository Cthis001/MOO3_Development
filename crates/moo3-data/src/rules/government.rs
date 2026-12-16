//! Governments and taxes: `GovernModifiers.txt` (loaded by the original's
//! `0x687d40`), the race's government series from `racemodifiers.txt`
//! (`0x6c9410`) and `UnrestTaxAdjustment` from `unrest.txt` (`0x687550`).
//! See `docs/reverse-engineering/government-unrest-research.md`.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use crate::modifier::Modifier;
use crate::sheet::Row;

pub const FILE: &str = "GovernModifiers";
pub const RACES: &str = "racemodifiers";
pub const UNREST: &str = "unrest";

/// The eleven governments, in the column order of every government table
/// (the original's `eGovtType`): Unique, Despotism, Monarchy, Oligarchy,
/// Constitutional Monarchy, Corporate, Democracy, Parliamentary,
/// Republicanism, Hive, Unification.
pub const GOVERNMENTS: usize = 11;

#[derive(Debug, Clone, PartialEq)]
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
    /// `Oppressometer`, by species family (row position): the oppression
    /// each species expects under each government.
    pub oppression: Vec<[i64; GOVERNMENTS]>,
    /// `SlaveOppress`, laid out the same (empire `+0x204`; `-1` for none).
    pub slave_oppression: Vec<[i64; GOVERNMENTS]>,
    /// `UnrestMisc` `OppressometerGood`: unrest per `Entry1` steps that
    /// oppression differs from what the species expects (`Entry1`,
    /// `Amount`).
    pub oppression_step: Fixed,
    pub oppression_amount: Fixed,
    /// `HFOGDivisors` (`0x95c148`, `0x95c150`): the people to a planet and
    /// the planets past which the Heavy Foot of Government grows. 0 for
    /// one that is missing, which never applies.
    pub heavy_foot: [Fixed; 2],
    /// `UnrestTaxMod`: `(tax points over normal, unrest per point)`, by
    /// rising points.
    pub unrest_tax_mod: Vec<(i64, i64)>,
    /// `UnrestCheck`, by row: the unrest threshold, then the state change
    /// for each two-dice total (cell `total - 1`).
    pub unrest_check: Vec<Vec<i64>>,
    /// `UnrestBad` values, by row (the kinds `0x685c50` adds): Starvation,
    /// Societal Corruption, Piracy and so on.
    pub unrest_bad: Vec<Fixed>,
    /// `UnrestEffects`: what each unrest state adds to a region's
    /// modifiers. Content, Unrest1 to Unrest3, Revolt, Subjugated.
    pub unrest_effects: Vec<Vec<Modifier>>,
    /// `SpeciesGType`, by species family (data row position, after the
    /// `Unicode` row): what each government does to each species' empire
    /// each turn (`0x95a9e0`).
    pub species_government: Vec<Vec<Vec<Modifier>>>,
    /// `EconSettingMods` `Mods`, by war footing (empire `+0x14c`): Peace
    /// and Prosperity, Peace through Strength, Limited War, Total War,
    /// Holy War.
    pub economy_settings: Vec<Vec<Modifier>>,
    /// `AgentOppress` `Mods`, by the empire's oppression (`+0x200`), 0 to
    /// 10.
    pub agent_oppression: Vec<Vec<Modifier>>,
    /// `DifficultyModifiers` `Modifiers`, by difficulty: what computer
    /// empires get each turn. Easy, Medium, Hard, Impossible.
    pub difficulty: Vec<Vec<Modifier>>,
    /// `GovChange`, by row (`SameSeries`, `DiffSeries`), then by turn
    /// after a change of government (`FirstTurn` to `FifthTurn`), kept at
    /// `0x95c078`.
    pub government_change: Vec<Vec<Vec<Modifier>>>,
    /// `MoneyTransferInefficiency` `PercentHit`, by budget item (economic
    /// development, military, research, unrest), kept at `0x95c128`: the
    /// share of an item's money lost on the way. Empty when the table is
    /// missing.
    pub transfer_loss: Vec<Fixed>,
    /// `Governmod`, by row (`Centralizatoin`, `GovDEAUnrestReduction`,
    /// `MilDEAUnrestReduction`), then government (`0x686b30`, which reads
    /// row `column` for a government). Empty when the table is missing.
    pub governmod: Vec<[Fixed; GOVERNMENTS]>,
}

impl GovernmentTables {
    /// Unrest from taxes `points` over (or under) normal (`0x685070`): each
    /// band between two keys costs the value of its outer key per point,
    /// like income tax brackets; the outermost value covers everything
    /// beyond.
    pub fn tax_unrest(&self, points: i64) -> i64 {
        let t = &self.unrest_tax_mod;
        let (Some(&(_, first)), Some(&(_, last))) = (t.first(), t.last()) else {
            return 0;
        };
        let mut left = points;
        let mut total = 0;
        if points > 0 {
            let mut rate = last;
            for &(key, value) in t.iter().rev() {
                if left <= 0 {
                    break;
                }
                let over = left - key;
                if over > 0 {
                    total += over * rate;
                    left -= over;
                }
                rate = value;
            }
        } else if points < 0 {
            let mut rate = first;
            for &(key, value) in t {
                if left >= 0 {
                    break;
                }
                let under = key - left;
                if under > 0 {
                    total += under * rate;
                    left += under;
                }
                rate = value;
            }
        }
        total
    }

    /// The unrest state change for an unrest score and a two-dice total
    /// (`0x6864d0`): the first row whose threshold is at least the score;
    /// 4 if none.
    pub fn unrest_change(&self, unrest: i64, dice: u8) -> i64 {
        self.unrest_check
            .iter()
            .find(|r| r.first().is_some_and(|&t| unrest <= t))
            .map_or(4, |r| {
                r.get(usize::from(dice.saturating_sub(1)))
                    .copied()
                    .unwrap_or(0)
            })
    }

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

/// A decimal cell, 0 when empty.
fn decimal(cx: &Ctx<'_>, row: &Row, col: usize) -> Result<Fixed> {
    let s = cell(row, col).trim();
    if s.is_empty() {
        return Ok(Fixed::ZERO);
    }
    Fixed::parse_decimal(s).ok_or_else(|| {
        DataError::rules(
            cx.file,
            format!(
                "table {}, row {:?} (line {}): expected a number, got {s:?}",
                cx.table.name, row.key, row.line
            ),
        )
    })
}

pub fn load(set: &RuleSet) -> Result<GovernmentTables> {
    let spec = Ctx::new(set, FILE, "SpecGovernment")?;
    let tax = Ctx::new(set, FILE, "GovtTaxPercents")?;
    let picks = Ctx::new(set, RACES, "RaceGovernmentSeries")?;
    let races = Ctx::new(set, RACES, "Racemod")?;
    let unrest = Ctx::new(set, UNREST, "UnrestTaxAdjustment")?;
    let opp = Ctx::new(set, FILE, "Oppressometer")?;
    let misc = Ctx::new(set, UNREST, "UnrestMisc")?;
    let tax_mod = Ctx::new(set, UNREST, "UnrestTaxMod")?;
    let check = Ctx::new(set, UNREST, "UnrestCheck")?;
    let effects = Ctx::new(set, UNREST, "UnrestEffects")?;
    let bad = Ctx::new(set, UNREST, "UnrestBad")?;
    let opp_row = misc
        .table
        .rows
        .iter()
        .find(|r| r.key == "OppressometerGood")
        .ok_or_else(|| DataError::rules(UNREST, "table UnrestMisc: no OppressometerGood row"))?;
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
        oppression: opp.table.rows.iter().map(govs).collect(),
        slave_oppression: set
            .require(FILE)?
            .table("SlaveOppress")
            .map_or_else(Vec::new, |t| t.rows.iter().map(govs).collect()),
        // Columns: Unicode, Entry1, Entry2, Amount.
        oppression_step: decimal(&misc, opp_row, 1)?,
        oppression_amount: decimal(&misc, opp_row, 3)?,
        unrest_tax_mod: tax_mod
            .table
            .rows
            .iter()
            .map(|r| (atoi(&r.key), atoi(cell(r, 0))))
            .collect(),
        unrest_check: check
            .table
            .rows
            .iter()
            .map(|r| (0..30).map(|c| atoi(cell(r, c))).collect())
            .collect(),
        // Columns: Unicode, Value, Notes.
        unrest_bad: bad
            .table
            .rows
            .iter()
            .map(|r| decimal(&bad, r, 1))
            .collect::<Result<_>>()?,
        unrest_effects: effects
            .table
            .rows
            .iter()
            .map(|r| effects.modifiers(r, "Modifiers"))
            .collect::<Result<_>>()?,
        species_government: set
            .sheet(FILE)
            .and_then(|s| s.table("SpeciesGType"))
            .map_or_else(Vec::new, |t| {
                t.rows
                    .iter()
                    .filter(|r| r.key != "Unicode")
                    .map(|r| (0..GOVERNMENTS).map(|g| lists(cell(r, g))).collect())
                    .collect()
            }),
        economy_settings: list_column(set, "EconSettingMods", "Mods"),
        agent_oppression: list_column(set, "AgentOppress", "Mods"),
        difficulty: list_column(set, "DifficultyModifiers", "Modifiers"),
        heavy_foot: set
            .sheet(FILE)
            .and_then(|s| s.table("HFOGDivisors"))
            .map_or([Fixed::ZERO; 2], |t| {
                let cell = |i: usize| t.rows.get(i).map_or("", |r| cell(r, 0));
                [0, 1].map(|i| Fixed::parse_decimal(cell(i)).unwrap_or(Fixed::ZERO))
            }),
        transfer_loss: set
            .sheet(FILE)
            .and_then(|s| s.table("MoneyTransferInefficiency"))
            .map_or_else(Vec::new, |t| {
                t.rows
                    .iter()
                    .map(|r| Fixed::parse_decimal(cell(r, 0)).unwrap_or(Fixed::ZERO))
                    .collect()
            }),
        // Columns: Unicode, then the governments.
        governmod: set
            .sheet(FILE)
            .and_then(|s| s.table("Governmod"))
            .map_or_else(Vec::new, |t| {
                t.rows
                    .iter()
                    .map(|r| {
                        std::array::from_fn(|g| {
                            Fixed::parse_decimal(cell(r, g + 1)).unwrap_or(Fixed::ZERO)
                        })
                    })
                    .collect()
            }),
        government_change: set
            .sheet(FILE)
            .and_then(|s| s.table("GovChange"))
            .map_or_else(Vec::new, |t| {
                let columns: Vec<Option<usize>> = [
                    "FirstTurn",
                    "SecondTurn",
                    "ThirdTurn",
                    "FourthTurn",
                    "FifthTurn",
                ]
                .iter()
                .map(|c| t.column(c))
                .collect();
                t.rows
                    .iter()
                    .map(|r| {
                        columns
                            .iter()
                            .map(|c| c.map_or_else(Vec::new, |c| lists(cell(r, c))))
                            .collect()
                    })
                    .collect()
            }),
    })
}

/// A modifier list cell; an item that does not parse is skipped
/// (`0x418960`).
fn lists(s: &str) -> Vec<Modifier> {
    super::diplomacy::modifiers(s)
}

/// One modifier list column of a `GovernModifiers` table, by row; empty
/// when the table is missing.
fn list_column(set: &RuleSet, table: &str, column: &str) -> Vec<Vec<Modifier>> {
    let Some(t) = set.sheet(FILE).and_then(|s| s.table(table)) else {
        return Vec::new();
    };
    let Some(c) = t.column(column) else {
        return Vec::new();
    };
    t.rows.iter().map(|r| lists(cell(r, c))).collect()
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
            oppression: Vec::new(),
            slave_oppression: Vec::new(),
            oppression_step: Fixed::ONE,
            oppression_amount: Fixed::ZERO,
            heavy_foot: [Fixed::ZERO; 2],
            unrest_tax_mod: vec![(-10, -8), (-5, -2), (0, 0), (5, 4), (10, 9)],
            unrest_check: vec![vec![0, 0, -1, 1], vec![50, 1, 2, 3]],
            unrest_bad: Vec::new(),
            unrest_effects: Vec::new(),
            species_government: Vec::new(),
            economy_settings: Vec::new(),
            agent_oppression: Vec::new(),
            difficulty: Vec::new(),
            government_change: Vec::new(),
            transfer_loss: Vec::new(),
            governmod: Vec::new(),
        };
        assert_eq!(t.tax_adjustment(0), 3);
        assert_eq!(t.tax_adjustment(5), 1);
        assert_eq!(t.tax_adjustment(30), -2);
        assert_eq!(t.tax_adjustment(99), -2);
        assert_eq!(t.tax_adjustment(-1), -2);
        // 0-5 at 4, 5-10 at 9, beyond 10 at 9.
        assert_eq!(t.tax_unrest(3), 12);
        assert_eq!(t.tax_unrest(7), 5 * 4 + 2 * 9);
        assert_eq!(t.tax_unrest(12), 20 + 45 + 2 * 9);
        // 0 to -5 at -2, -5 to -10 at -8, beyond at -8.
        assert_eq!(t.tax_unrest(-3), -6);
        assert_eq!(t.tax_unrest(-12), -10 - 40 - 16);
        assert_eq!(t.tax_unrest(0), 0);
        assert_eq!(t.unrest_change(0, 2), 0);
        assert_eq!(t.unrest_change(0, 3), -1);
        assert_eq!(t.unrest_change(30, 4), 3);
        assert_eq!(t.unrest_change(99, 4), 4);
    }
}
