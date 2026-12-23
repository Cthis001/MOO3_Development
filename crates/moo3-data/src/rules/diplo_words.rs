//! The nine `Diplo*.txt` files: what an ambassador says, as formats and
//! lists of string ids (`tDiploMatic`, `0x5cb1e0` loads them into one set
//! of tables, looked up by table name).
//!
//! The words are put together by the client (`ambassador.rs`); how a row is
//! chosen is in "The ambassador's words" in
//! `docs/reverse-engineering/diplomacy.md`. The files are optional: without
//! them a message shows its name.

use super::RuleSet;
use crate::sheet::Table;

/// In the order the original loads them; the first table of a name wins.
pub const FILES: [&str; 9] = [
    "Diplo",
    "DiploFormatLists",
    "DiploPEmphasisLists",
    "DiploREmphasisLists",
    "DiploLeadIns",
    "DiploTables",
    "DiploOffers",
    "DiploExcuses",
    "DiploSpeeches",
];

/// Every table of the nine files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiploWords {
    tables: Vec<Table>,
}

impl DiploWords {
    /// The table called `name`, in any case.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }
}

/// The tables; none for the files that are missing.
pub fn load(set: &RuleSet) -> DiploWords {
    DiploWords {
        tables: FILES
            .iter()
            .filter_map(|f| set.sheet(f))
            .flat_map(|s| s.tables.iter().cloned())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn finds_a_table_in_any_of_the_files() {
        let mut set = RuleSet::default();
        assert!(load(&set).is_empty());
        for (file, table, cell) in [
            ("Diplo.txt", "Definitions", "A1"),
            ("DiploOffers.txt", "Offers", "B1"),
        ] {
            let text = format!(
                "TableStart\t{table}\nColumnHeadingsStart\tTag\nRowHeadingsStart\n1\t{cell}\nTableEnd\n"
            );
            set.insert(Spreadsheet::parse_str(file, &text).unwrap());
        }
        let words = load(&set);
        let cell = |t: &str| words.table(t).unwrap().rows[0].cells[0].clone();
        assert_eq!(cell("definitions"), "A1");
        assert_eq!(cell("Offers"), "B1");
        assert!(words.table("Speeches").is_none());
    }
}
