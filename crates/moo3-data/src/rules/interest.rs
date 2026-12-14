//! `InterestRateAdjust.txt`, table `RateAdjustments` (loaded by the
//! original's `0x6b3c80`): in a timed game, how much the surplus and debt
//! interest rates move for the segment of the turn's time a player ended
//! the turn in ("the Time Value of Money Bar", ten segments). The values
//! are percentages; the original divides them by 100 (`0x6b4260`). See
//! `docs/reverse-engineering/economy-turn.md`, debt interest.

use moo3_core::Fixed;

use super::RuleSet;

pub const FILE: &str = "InterestRateAdjust";
pub const TABLE: &str = "RateAdjustments";
/// The bar's segments, the table's columns.
pub const SEGMENTS: usize = 10;

/// The two rows, by segment: the first row moves the surplus rate, the
/// second the debt rate, each in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RateAdjustments {
    pub surplus: [Fixed; SEGMENTS],
    pub debt: [Fixed; SEGMENTS],
}

/// The table, by position as the original reads it; a missing table or
/// cell is 0.
pub fn load(set: &RuleSet) -> RateAdjustments {
    let row = |n: usize| {
        let mut out = [Fixed::ZERO; SEGMENTS];
        let cells = set
            .sheet(FILE)
            .and_then(|s| s.table(TABLE))
            .and_then(|t| t.rows.get(n))
            .map(|r| r.cells.as_slice())
            .unwrap_or(&[]);
        for (o, c) in out.iter_mut().zip(cells) {
            *o = Fixed::parse_decimal(c).unwrap_or(Fixed::ZERO);
        }
        out
    };
    RateAdjustments {
        surplus: row(0),
        debt: row(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    #[allow(clippy::unwrap_used)]
    fn rows_by_segment() {
        let text = "Made-up adjustments\n\nTableStart\tRateAdjustments\n\
            ColumnHeadingsStart\tA\tB\tC\tD\tE\tF\tG\tH\tI\tJ\nRowHeadingsStart\n\
            Surplus\t2\t1.5\t1\t1\t0.5\t0.5\t0\t-0.5\t-1\t-2\n\
            Debt\t-4\t-3\t-2\t-2\t-1\t-1\t0\t1\t2\t4\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let r = load(&set);
        assert_eq!(r.surplus[0], Fixed::from_int(2));
        assert_eq!(r.surplus[1], Fixed::from_ratio(3, 2).unwrap());
        assert_eq!(r.debt[0], Fixed::from_int(-4));
        assert_eq!(r.debt[9], Fixed::from_int(4));
        // Without the table, nothing moves.
        assert_eq!(load(&RuleSet::default()), RateAdjustments::default());
    }
}
