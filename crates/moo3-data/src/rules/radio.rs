//! The ground battle's radio report (`RadioShowTags.txt`): eight tables
//! of line tags, each tag naming a line of text (`wsRadioShow.txt`) and
//! a voice (`EnglishSound.mob`, `GroundCombat/<tag>.AIF`).
//!
//! The original reads them with the other ground combat files
//! (`0x58fbd0`, each table by `0x58f410`) and keeps every cell, by row
//! then column; a cell outside a table is `ErrorVal` (`0x58f3b0`). See
//! "The radio report" in `docs/reverse-engineering/ground-combat.md`.
//! The file is optional: without it a battle has no report.

use super::RuleSet;

pub const RADIO_FILE: &str = "RadioShowTags";

/// The tag a cell outside its table gives.
pub const ERROR: &str = "ErrorVal";

/// One table: its column count and its rows' cells.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tags {
    pub columns: usize,
    pub rows: Vec<Vec<String>>,
}

impl Tags {
    /// The tag at `row` and `col`: [`ERROR`] outside the table, empty
    /// for a cell the row leaves blank. A negative row is outside.
    pub fn get(&self, row: i64, col: i64) -> &str {
        let (Ok(r), Ok(c)) = (usize::try_from(row), usize::try_from(col)) else {
            return ERROR;
        };
        if c >= self.columns {
            return ERROR;
        }
        match self.rows.get(r) {
            Some(cells) => cells.get(c).map_or("", String::as_str),
            None => ERROR,
        }
    }
}

/// The eight tables, in the file's order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RadioTables {
    /// By a roll of six, a column for the attacker and one for the
    /// defender.
    pub intro: Tags,
    pub win_lose_draw: Tags,
    pub by_unit_type: Tags,
    pub by_species: Tags,
    /// By the listener's battle plan, and the opponent's.
    pub listener_plan: Tags,
    pub opponent_plan: Tags,
    /// What happened (`Cannot Hit` to `Battle Ground Advantage`), three
    /// columns for the listener and three for the opponent.
    pub events: Tags,
    /// How it ended (`Gained Territory` to the campaign's end).
    pub results: Tags,
}

/// The tables; empty ones without the file or a table.
pub fn load(set: &RuleSet) -> RadioTables {
    let Some(sheet) = set.sheet(RADIO_FILE) else {
        return RadioTables::default();
    };
    let table = |name: &str| {
        sheet.table(name).map_or_else(Tags::default, |t| Tags {
            columns: t.columns.len(),
            rows: t
                .rows
                .iter()
                .map(|r| r.cells.iter().map(|c| c.trim().to_owned()).collect())
                .collect(),
        })
    };
    RadioTables {
        intro: table("TextIntro"),
        win_lose_draw: table("TextWinLoseDraw"),
        by_unit_type: table("TextByUnitType"),
        by_species: table("TextBySpecies"),
        listener_plan: table("TextByListenerBattlePlan"),
        opponent_plan: table("TextByOpponentBattlePlan"),
        events: table("TextByEvents"),
        results: table("TextByResults"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    /// A made-up file with two of the tables, one row short of its
    /// columns.
    #[test]
    fn reads_the_tables_and_errs_outside_them() {
        let text = "TableStart\tTextIntro\t\t\n\
ColumnHeadingsStart\tAttacker\tDefender\t\n\
RowHeadingsStart\t\t\t\n\
1\tHELLO1\tHELLO2\t\n\
2\tHELLO3\t\t\n\
TableEnd\t\t\t\n\
\n\
TableStart\tTextByResults\n\
ColumnHeadingsStart\tL1\tL2\n\
RowHeadingsStart\n\
Won\tWONA\tWONB\n\
TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(RADIO_FILE, text).unwrap());
        let t = load(&set);
        assert_eq!(t.intro.columns, 2);
        assert_eq!(t.intro.get(0, 1), "HELLO2");
        assert_eq!(t.intro.get(1, 0), "HELLO3");
        assert_eq!(t.intro.get(1, 1), "");
        assert_eq!(t.intro.get(2, 0), ERROR);
        assert_eq!(t.intro.get(0, 2), ERROR);
        assert_eq!(t.intro.get(-1, 0), ERROR);
        assert_eq!(t.results.get(0, 1), "WONB");
        assert_eq!(t.events.get(0, 0), ERROR);
        assert_eq!(load(&RuleSet::default()), RadioTables::default());
    }
}
