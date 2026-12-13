//! The AI's placement weights (`AITables.txt`, table
//! `AIPlanetPlacementLotteryWeights`, read by `0x61b910`). See
//! `docs/reverse-engineering/ai.md`.

use super::diplomacy::atoi;
use super::RuleSet;

pub const AI_TABLES: &str = "AITables";

/// The integer rows of the table's `Region` column: what a region's score
/// for a new economy area starts at (`BaseValue`, `0x97acf8`) and the step
/// a spaceport's score moves by (`IncrementSize`, `0x97ad40`). The `DEA`
/// column and the decimal rows are read too but not used by the ported
/// code. A missing cell counts 0, as the original leaves its globals at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlacementWeights {
    pub base: i64,
    pub increment: i64,
}

pub fn load(set: &RuleSet) -> PlacementWeights {
    let Some(t) = set
        .sheet(AI_TABLES)
        .and_then(|s| s.table("AIPlanetPlacementLotteryWeights"))
    else {
        return PlacementWeights::default();
    };
    let cell = |row: usize| {
        t.rows
            .get(row)
            .and_then(|r| r.cells.first())
            .map_or(0, |s| atoi(s))
    };
    PlacementWeights {
        base: cell(0),
        increment: cell(5),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn reads_the_region_column() {
        let text = "TableStart\tAIPlanetPlacementLotteryWeights\n\
            ColumnHeadingsStart\tRegion\tDEA\nRowHeadingsStart\n\
            BaseValue\t70\t80\nMin\t0.5\t0.5\nMult\t1\t1\nA\t1\t1\nR\t1\t1\n\
            Step\t7\t9\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(AI_TABLES, text).unwrap());
        assert_eq!(
            load(&set),
            PlacementWeights {
                base: 70,
                increment: 7
            }
        );
        assert_eq!(load(&RuleSet::default()), PlacementWeights::default());
    }
}
