//! The ground battle's radio report (`RadioShowTags.txt`): eight tables
//! of line tags, each tag naming a line of text (`wsRadioShow.txt`) and
//! a voice (`EnglishSound.mob`, `GroundCombat/<tag>.AIF`).
//!
//! The original reads them with the other ground combat files
//! (`0x58fbd0`, each table by `0x58f410`) and keeps every cell, by row
//! then column; a cell outside a table is `ErrorVal` (`0x58f3b0`). See
//! "The radio report" in `docs/reverse-engineering/ground-combat.md`.
//! The file is optional: without it a battle has no report.
//!
//! Some cells name the wrong line. [`load`] puts right those whose own line
//! and voice both shipped ([`SLIPS`]), and [`voice`] finds the voices filed
//! under another name; the original is silent or repeats itself there.

use super::RuleSet;

pub const RADIO_FILE: &str = "RadioShowTags";

/// The tag a cell outside its table gives.
pub const ERROR: &str = "ErrorVal";

/// One table: its column count and its rows' cells.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tags {
    pub columns: usize,
    pub rows: Vec<Vec<String>>,
    /// The rows' headings.
    pub keys: Vec<String>,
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

    /// The row whose heading starts with `name`: two tables end "Fighting
    /// Withdraw" in other ways.
    pub fn row(&self, name: &str) -> Option<i64> {
        let at = self.keys.iter().position(|k| k.starts_with(name))?;
        i64::try_from(at).ok()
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

/// Cells that repeat another line where their own has words and a voice:
/// table, row, column, the tag written and the tag meant.
const SLIPS: [(&str, &str, usize, &str, &str); 5] = [
    ("TextByUnitType", "Infantry", 2, "RSUINFW2", "RSUINFW3"),
    (PLANS, "Spread Defense", 0, "RSTFRW01", "RSTSDW01"),
    (PLANS, "Spread Defense", 1, "RSTFRW02", "RSTSDW02"),
    (PLANS, "Spread Defense", 2, "RSTFRL01", "RSTSDL01"),
    (PLANS, "Spread Defense", 3, "RSTFRL01", "RSTSDL02"),
];
const PLANS: &str = "TextByListenerBattlePlan";

/// The voice file of a line whose tag names no file; any other tag's is
/// its own.
pub fn voice(tag: &str) -> &str {
    match tag {
        "RSEDWO01" => "RSEDWW01",
        "RSEDWO02" => "RSEDWW02",
        "RSEDWO03" => "RSEDWW03",
        "ESUARMW3" => "RSUARMW3",
        _ => tag,
    }
}

/// The tag a line's words are under, for the lines whose words are filed
/// under another name: the battleoids', `RSUBAT` in the strings and `RSUBAR`
/// in the tables and the voices. Any other tag's are its own. The original
/// shows the tag itself there; a game of version 1.3 shows the words.
pub fn words(tag: &str) -> &str {
    match tag {
        "RSUBARW2" => "RSUBATW2",
        "RSUBARW3" => "RSUBATW3",
        "RSUBARL1" => "RSUBATL1",
        "RSUBARL2" => "RSUBATL2",
        "RSUBARL3" => "RSUBATL3",
        _ => tag,
    }
}

/// The tables; empty ones without the file or a table.
pub fn load(set: &RuleSet) -> RadioTables {
    let Some(sheet) = set.sheet(RADIO_FILE) else {
        return RadioTables::default();
    };
    let table = |name: &str| {
        sheet.table(name).map_or_else(Tags::default, |t| Tags {
            columns: t.columns.len(),
            keys: t.rows.iter().map(|r| r.key.trim().to_owned()).collect(),
            rows: t
                .rows
                .iter()
                .map(|r| {
                    let mut cells: Vec<String> =
                        r.cells.iter().map(|c| c.trim().to_owned()).collect();
                    for (table, row, col, wrong, right) in SLIPS {
                        if (table, row) == (name, r.key.as_str()) {
                            if let Some(c) = cells.get_mut(col).filter(|c| *c == wrong) {
                                *c = right.to_owned();
                            }
                        }
                    }
                    cells
                })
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

    #[test]
    fn puts_right_the_cells_that_name_another_line() {
        let text = "TableStart\tTextByListenerBattlePlan\n\
ColumnHeadingsStart\tWin1\tWin2\tLose1\tLose2\n\
RowHeadingsStart\n\
Fortify\tRSTFRW01\tRSTFRW02\tRSTFRL01\tRSTFRL01\n\
Spread Defense\tRSTFRW01\tRSTFRW02\tRSTFRL01\tRSTFRL01\n\
TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(RADIO_FILE, text).unwrap());
        let plans = load(&set).listener_plan;
        assert_eq!(plans.rows[0][0], "RSTFRW01");
        assert_eq!(plans.row("Spread Defense"), Some(1));
        assert_eq!(plans.row("Massed Force"), None);
        let own = ["RSTSDW01", "RSTSDW02", "RSTSDL01", "RSTSDL02"];
        assert_eq!(plans.rows[1], own);
        assert_eq!(voice("RSEDWO02"), "RSEDWW02");
        assert_eq!(voice("RSTSDW01"), "RSTSDW01");
        assert_eq!(words("RSUBARL3"), "RSUBATL3");
        assert_eq!(words("RSTSDW01"), "RSTSDW01");
    }
}
