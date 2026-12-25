//! `Sitrep.txt`, table `ReportType`: the situation reports, each with its
//! priority, the filter class it belongs to, its icon and three texts
//! (`wStrings` ids) with `%Value1%`, `%Value2%`, `%subject%`, `%race1%`
//! and `%race2%` to fill in.
//!
//! The original's sitrep reporter (`tSitrepReporter`, a statement
//! generator over this file, `0x588090`) looks a report's row up when it
//! is posted (`0x587d50`): its `Type` (`New`, `Continuing`, `Ending`) and
//! `Priority` (`Green`, `Yellow`, `Red`, `Event`) become the urgency
//! (`SitrepFilters.txt`, `SitrepUrgencyValues`) and its `Class` the filter
//! group. The text is picked with C `rand()`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5cc360: Picks a report's or a message's row and column: text, priority, class.
// - 0x5cd470: Picks a report's or a message's row and column: text, priority, class.

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const FILE: &str = "Sitrep";
pub const TABLE: &str = "ReportType";

/// A report's colour (`Priority`, `0x587d50`: 0 green, 1 yellow, 3 red,
/// 2 an event).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Green,
    Yellow,
    Event,
    Red,
}

impl Priority {
    pub fn from_name(s: &str) -> Option<Self> {
        match s.to_ascii_uppercase().as_str() {
            "GREEN" => Some(Self::Green),
            "YELLOW" => Some(Self::Yellow),
            "RED" => Some(Self::Red),
            "EVENT" => Some(Self::Event),
            _ => None,
        }
    }
}

/// A `ReportType` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportType {
    /// The row key, the name the code posts it by (`SpecialDiscovered`).
    pub key: String,
    /// `Type`: `New`, `Continuing` or `Ending`.
    pub kind: String,
    pub priority: Option<Priority>,
    /// `Class`: the filter group (`Reg`, `Tech_Brkthru`, `TF_BUILT` ...).
    pub class: String,
    pub icon: String,
    /// `TextTag`, `TextTag2`, `TextTag3`: string ids, empty when missing.
    pub texts: [String; 3],
}

pub fn load(set: &RuleSet) -> Result<Vec<ReportType>> {
    let cx = Ctx::new(set, FILE, TABLE)?;
    Ok(cx
        .table
        .rows
        .iter()
        .map(|row| {
            let text = |c: &str| cx.str_or_empty(row, c).to_owned();
            ReportType {
                key: row.key.clone(),
                kind: text("Type"),
                priority: Priority::from_name(cx.str_or_empty(row, "Priority")),
                class: text("Class"),
                icon: text("Icon"),
                texts: [text("TextTag"), text("TextTag2"), text("TextTag3")],
            }
        })
        .collect())
}

/// The row for `key`.
pub fn find<'a>(types: &'a [ReportType], key: &str) -> Option<&'a ReportType> {
    types.iter().find(|t| t.key == key)
}
