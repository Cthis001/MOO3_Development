//! The AI's placement weights (`AITables.txt`, table
//! `AIPlanetPlacementLotteryWeights`, read by `0x61b910`) and the planet
//! governor's values (`AIPlanet.txt`, table `PlanetAIValues`). See
//! `docs/reverse-engineering/ai.md` and `planet-governor.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x61b7e0: Reads AITables.
// - 0x6524e0: Reads AIPlanet.txt.

use moo3_core::Fixed;

use super::diplomacy::atoi;
use super::RuleSet;

pub const AI_TABLES: &str = "AITables";
pub const AI_PLANET: &str = "AIPlanet";

/// `PlanetAIValues`: each row's tag (column `iIDValue`) and value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlanetAiValues {
    pub values: Vec<(String, Fixed)>,
}

impl PlanetAiValues {
    /// The value under `tag` (`0x642760`): 1 when the table has none.
    pub fn get(&self, tag: &str) -> Fixed {
        self.values
            .iter()
            .find(|(t, _)| t == tag)
            .map_or(Fixed::ONE, |&(_, v)| v)
    }
}

/// Every row with a tag; a value that does not parse counts 0.
pub fn load_planet_values(set: &RuleSet) -> PlanetAiValues {
    let Some(t) = set.sheet(AI_PLANET).and_then(|s| s.table("PlanetAIValues")) else {
        return PlanetAiValues::default();
    };
    let values = t
        .rows
        .iter()
        .filter_map(|r| {
            let tag = r.cells.first()?.trim();
            if tag.is_empty() {
                return None;
            }
            let v = r
                .cells
                .get(1)
                .and_then(|c| Fixed::parse_decimal(c.trim()))
                .unwrap_or(Fixed::ZERO);
            Some((tag.to_owned(), v))
        })
        .collect();
    PlanetAiValues { values }
}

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

    #[test]
    fn reads_planet_values() {
        let text = "TableStart\tPlanetAIValues\n\
            ColumnHeadingsStart\tiIDValue\tValue\nRowHeadingsStart\n\
            kA \tUnemPri\t3\nkB\tUnrGovD\t0.5\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(AI_PLANET, text).unwrap());
        let v = load_planet_values(&set);
        assert_eq!(v.get("UnemPri"), Fixed::from_int(3));
        assert_eq!(v.get("UnrGovD"), Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(v.get("Missing"), Fixed::ONE);
    }
}
