//! Forced labour (`ForcedLabor.txt`, loaded by the original's `0x682ef0`).
//! Only the values the shipped game reads for organic labourers are kept:
//! the robot columns, the lottery values, the society and ethos tables and
//! `FLUModifiers` are loaded by the original but read only for robots,
//! which the shipped data never makes, or not at all. See
//! `docs/reverse-engineering/forced-labour.md`.

use moo3_core::Fixed;

use super::diplomacy::atoi;
use super::RuleSet;

pub const FILE: &str = "ForcedLabor";

/// What the organic labourer code reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LabourRules {
    /// `FLUbasevals` `ExpireChance`, `Organic` (`0x9c7148`): the base
    /// chance in percent that a labourer is lost in a turn.
    pub expire_chance: Fixed,
    /// `FLUbasevals` `OppressFactor`, `Organic` (`0x9c7158`): added to the
    /// chance for each level of the empire's slave oppression.
    pub oppress_factor: Fixed,
    /// `FLUSource1`, first row (`accepted`), `Domestic Special`
    /// (`0x9c7238`): labourers a special site makes.
    pub domestic_special: Fixed,
    /// `FLUSource1`, first row, `Domestic Aliens` (`0x9c7248`): the bound
    /// of the roll for a planet's new labourers.
    pub domestic_aliens: Fixed,
    /// `PopulationPerEmancipatedFlu`, `Organic` (`0x9c7210`): 0 for the
    /// shipped `0.1`, as in the original, which asks for the table by a name
    /// spelled differently and never finds it.
    pub emancipated_population: i64,
}

/// A table cell by column and row, `None` when the table, row or cell is
/// missing.
fn cell<'a>(set: &'a RuleSet, table: &str, col: usize, row: usize) -> Option<&'a str> {
    set.sheet(FILE)?
        .table(table)?
        .rows
        .get(row)?
        .cells
        .get(col)
        .map(String::as_str)
}

fn fixed(set: &RuleSet, table: &str, col: usize, row: usize) -> Fixed {
    cell(set, table, col, row)
        .and_then(Fixed::parse_decimal)
        .unwrap_or(Fixed::ZERO)
}

pub fn load(set: &RuleSet) -> LabourRules {
    LabourRules {
        expire_chance: fixed(set, "FLUbasevals", 0, 0),
        oppress_factor: fixed(set, "FLUbasevals", 0, 1),
        domestic_special: fixed(set, "FLUSource1", 0, 0),
        domestic_aliens: fixed(set, "FLUSource1", 2, 0),
        emancipated_population: cell(set, "PopulationPerEmancipatedFlu", 0, 0).map_or(0, atoi),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn organic_columns_and_the_first_source_row() {
        let text = "TableStart\tFLUbasevals\n\
            ColumnHeadingsStart\tOrganic\tRobots\nRowHeadingsStart\n\
            ExpireChance\t3.5\t3\nOppressFactor\t0.5\t0\nTableEnd\n\
            TableStart\tFLUSource1\n\
            ColumnHeadingsStart\tA\tB\tC\nRowHeadingsStart\n\
            accepted\t7\t5\t2\nother\t1\t1\t1\nTableEnd\n\
            TableStart\tPopulationPerEmancipatedFlu\n\
            ColumnHeadingsStart\tOrganic\tRobotic\nRowHeadingsStart\n\
            population per flu\t2.75\t0.1\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let r = load(&set);
        assert_eq!(r.expire_chance, Fixed::parse_decimal("3.5").unwrap());
        assert_eq!(r.oppress_factor, Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(r.domestic_special, Fixed::from_int(7));
        assert_eq!(r.domestic_aliens, Fixed::from_int(2));
        assert_eq!(r.emancipated_population, 2);
        assert_eq!(load(&RuleSet::default()), LabourRules::default());
    }
}
