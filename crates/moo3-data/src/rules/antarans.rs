//! Antaran expeditions' lottery (`Antaran.txt`, loaded by `0x464530`). See
//! `docs/reverse-engineering/antarans.md`.

use super::diplomacy::atoi;
use super::RuleSet;

pub const ANTARAN: &str = "Antaran";

/// The `LotteryBalls` table: for each phase of an expedition (destination,
/// archeology, inbound), the balls that say it is still searching, the
/// balls that cost it a ship, and what its success score is multiplied by.
/// A missing cell counts 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AntaranRules {
    /// By phase (the table's columns), then `[StillSearching, Attrition,
    /// Success Ball multiplier]` (its rows, in order).
    pub phases: [[i64; 3]; 3],
}

impl AntaranRules {
    pub fn searching(&self, phase: usize) -> i64 {
        self.phases.get(phase).map_or(0, |p| p[0])
    }

    pub fn attrition(&self, phase: usize) -> i64 {
        self.phases.get(phase).map_or(0, |p| p[1])
    }

    pub fn success(&self, phase: usize) -> i64 {
        self.phases.get(phase).map_or(0, |p| p[2])
    }
}

/// Every cell is read with `atoi`, column by column.
pub fn load(set: &RuleSet) -> AntaranRules {
    let mut rules = AntaranRules::default();
    let Some(t) = set.sheet(ANTARAN).and_then(|s| s.table("LotteryBalls")) else {
        return rules;
    };
    for (c, phase) in rules.phases.iter_mut().enumerate() {
        for (r, v) in phase.iter_mut().enumerate() {
            *v = t
                .rows
                .get(r)
                .and_then(|row| row.cells.get(c))
                .map_or(0, |s| atoi(s));
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn columns_are_phases() {
        let text = "TableStart\tLotteryBalls\n\
            ColumnHeadingsStart\tA\tB\tC\nRowHeadingsStart\n\
            Still\t90\t40\t20\nLoss\t7\t8\t3\nMult\t2\t1\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(ANTARAN, text).unwrap());
        let r = load(&set);
        assert_eq!(r.phases[0], [90, 7, 2]);
        assert_eq!(r.phases[1], [40, 8, 1]);
        assert_eq!(r.phases[2], [20, 3, 0]);
        assert_eq!(load(&RuleSet::default()), AntaranRules::default());
    }
}
