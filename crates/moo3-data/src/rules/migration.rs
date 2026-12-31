//! People moving between regions and planets (`Population.txt`, loaded
//! by the original's `0x6b8840`). See
//! `docs/reverse-engineering/migration.md`.

use moo3_core::Fixed;

use super::diplomacy::{all_digits, atoi};
use super::RuleSet;

pub const FILE: &str = "Population";

/// Species the stay table has room for.
pub const SPECIES: usize = 21;

/// The tables the migration code reads, laid out as the original keeps
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationTables {
    /// `StayPercentage`, by species: the roll a region's growth must
    /// beat to leave for an empty region.
    pub stay: [i16; SPECIES],
    /// `PopulationGrowthPlanet`, by climate class: the `NaturalLimit`,
    /// `Overcrowding` and `MaxPop` rows. They weigh the room in a region
    /// that growth could move to.
    pub room: [[i16; 3]; 8],
    /// `PopulationMoving`: how full a region is (`PctFull`) and the
    /// share of its people who may then move (`Eligible`).
    pub moving: [(Fixed, Fixed); 7],
    /// `PopGrowth`, by level 0 to 10: the jobs multiplier and the
    /// fertility multiplier. The original reads them as whole numbers
    /// with every digit there is ([`all_digits`]), so the shipped `1.41`
    /// is 141 and the `2` after it is 2.
    pub pull: [[i64; 2]; 11],
    /// The same with the fractions cut, as earlier builds read them.
    pub pull_cut: [[i64; 2]; 11],
    /// `PopMisc`: five rows of two entries. Row 3 (`PopDensity`) is the
    /// natural limit and the overcrowding limit as shares of a region's
    /// limit; row 4 (`Immigration cap`) is the least a planet takes in a
    /// turn and the multiple of its growth it takes.
    pub misc: [[Fixed; 2]; 5],
    /// `PushFactor`: five amounts.
    pub push: [i16; 5],
    /// `PushPullPlanet`: twelve amounts.
    pub planet_pull: [i16; 12],
    /// `PushPullRegion`: thirteen amounts.
    pub region_pull: [i16; 13],
}

impl MigrationTables {
    /// The natural limit as a share of a region's limit (`PopDensity`,
    /// first entry).
    pub fn natural(&self) -> Fixed {
        self.misc[3][0]
    }

    /// The overcrowding limit as a share of a region's limit
    /// (`PopDensity`, second entry).
    pub fn overcrowded(&self) -> Fixed {
        self.misc[3][1]
    }
}

/// A table cell by column and row, `None` when the table, row or cell is
/// missing or empty.
fn cell<'a>(set: &'a RuleSet, table: &str, col: usize, row: usize) -> Option<&'a str> {
    set.sheet(FILE)?
        .table(table)?
        .rows
        .get(row)?
        .cells
        .get(col)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
}

fn short(set: &RuleSet, table: &str, col: usize, row: usize) -> i16 {
    cell(set, table, col, row).map_or(0, |s| atoi(s) as i16)
}

fn fixed(set: &RuleSet, table: &str, col: usize, row: usize) -> Fixed {
    cell(set, table, col, row)
        .and_then(Fixed::parse_decimal)
        .unwrap_or(Fixed::ZERO)
}

/// The tables, or `None` when the rules have no `Population.txt`.
pub fn load(set: &RuleSet) -> Option<MigrationTables> {
    set.sheet(FILE)?;
    let column = |table: &str, n: usize| -> Vec<i16> {
        (0..n).map(|row| short(set, table, 0, row)).collect()
    };
    let mut t = MigrationTables {
        stay: [0; SPECIES],
        room: [[0; 3]; 8],
        moving: [(Fixed::ZERO, Fixed::ZERO); 7],
        pull: [[0; 2]; 11],
        pull_cut: [[0; 2]; 11],
        misc: [[Fixed::ZERO; 2]; 5],
        push: [0; 5],
        planet_pull: [0; 12],
        region_pull: [0; 13],
    };
    t.stay.copy_from_slice(&column("StayPercentage", SPECIES));
    for (class, slot) in t.room.iter_mut().enumerate() {
        for (row, v) in slot.iter_mut().enumerate() {
            *v = short(set, "PopulationGrowthPlanet", class, row);
        }
    }
    for (row, slot) in t.moving.iter_mut().enumerate() {
        *slot = (
            fixed(set, "PopulationMoving", 0, row),
            fixed(set, "PopulationMoving", 1, row),
        );
    }
    for level in 0..t.pull.len() {
        for row in 0..2 {
            let text = cell(set, "PopGrowth", level, row).unwrap_or_default();
            t.pull[level][row] = all_digits(text);
            t.pull_cut[level][row] = atoi(text);
        }
    }
    for (row, slot) in t.misc.iter_mut().enumerate() {
        for (col, v) in slot.iter_mut().enumerate() {
            *v = fixed(set, "PopMisc", col, row);
        }
    }
    t.push.copy_from_slice(&column("PushFactor", 5));
    t.planet_pull.copy_from_slice(&column("PushPullPlanet", 12));
    t.region_pull.copy_from_slice(&column("PushPullRegion", 13));
    Some(t)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn tables_by_row_and_column() {
        let text = "TableStart\tStayPercentage\n\
            ColumnHeadingsStart\tPercentage\nRowHeadingsStart\n\
            First\t61\nSecond\t72\tnote\nTableEnd\n\
            TableStart\tPopulationGrowthPlanet\n\
            ColumnHeadingsStart\tA\tB\nRowHeadingsStart\n\
            NaturalLimit\t21\t11\nOvercrowding\t13\t7\nMaxPop\t5\t3\nTableEnd\n\
            TableStart\tPopulationMoving\n\
            ColumnHeadingsStart\tPctFull\tEligible\nRowHeadingsStart\n\
            1\t0.25\t0.5\n2\t0.75\t0.125\nTableEnd\n\
            TableStart\tPopGrowth\n\
            ColumnHeadingsStart\t0\t1\t2\nRowHeadingsStart\n\
            Jobs Multiplier\t1\t1.9\t2.2\nFertility Multiplier\t1\t3\t4.7\nTableEnd\n\
            TableStart\tPopMisc\n\
            ColumnHeadingsStart\tEntry1\tEntry2\nRowHeadingsStart\n\
            a\t2\nb\t2\nc\t0.5\t4\nPopDensity\t0.5\t0.75\ncap\t0.25\t3\nTableEnd\n\
            TableStart\tPushFactor\n\
            ColumnHeadingsStart\tAmount\nRowHeadingsStart\n\
            a\t3\nb\t9\nTableEnd\n\
            TableStart\tPushPullPlanet\n\
            ColumnHeadingsStart\tMigrants\nRowHeadingsStart\n\
            a\t-4\nb\nc\t17\nTableEnd\n\
            TableStart\tPushPullRegion\n\
            ColumnHeadingsStart\tMigrants\nRowHeadingsStart\n\
            a\t-888\nTableEnd\n";
        let mut set = RuleSet::default();
        assert_eq!(load(&set), None);
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let t = load(&set).unwrap();
        assert_eq!(t.stay[..3], [61, 72, 0]);
        // By class, then the three rows.
        assert_eq!(t.room[0], [21, 13, 5]);
        assert_eq!(t.room[1], [11, 7, 3]);
        assert_eq!(t.room[2], [0, 0, 0]);
        let q = |n| Fixed::from_ratio(n, 8).unwrap();
        assert_eq!(t.moving[0], (q(2), q(4)));
        assert_eq!(t.moving[1], (q(6), q(1)));
        // Whole numbers of every digit: 1.9 is 19 and 4.7 is 47.
        assert_eq!(t.pull[..3], [[1, 1], [19, 3], [22, 47]]);
        assert_eq!(t.pull_cut[..3], [[1, 1], [1, 3], [2, 4]]);
        assert_eq!(t.misc[0], [Fixed::from_int(2), Fixed::ZERO]);
        assert_eq!((t.natural(), t.overcrowded()), (q(4), q(6)));
        assert_eq!(t.misc[4], [q(2), Fixed::from_int(3)]);
        assert_eq!(t.push, [3, 9, 0, 0, 0]);
        assert_eq!(t.planet_pull[..4], [-4, 0, 17, 0]);
        assert_eq!(t.region_pull[..2], [-888, 0]);
    }
}
