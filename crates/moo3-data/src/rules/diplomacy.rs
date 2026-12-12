//! `BaseRelations.txt`: how empires feel about each other before anything
//! happens between them, and the constants that move those feelings each
//! turn. The original loads it in `0x5bf110`; see
//! `docs/reverse-engineering/diplomacy.md`.
//!
//! The original reads these tables by position (column, then row), not by
//! heading, and turns each cell into a number with a C `atoi`: a cell that
//! does not start with a digit or a sign counts as 0. Several cells of
//! `GovBaseRel` start with an en dash instead of a minus sign and so count
//! as 0; [`atoi`] keeps that.

use super::RuleSet;
use crate::error::Result;

pub const FILE: &str = "BaseRelations";

/// Species families in `SpeciesBaseRel` (the original reads 21 by 21; the
/// sheet has 20, the rest read as 0).
pub const SPECIES: usize = 21;
/// Governments in `GovBaseRel`.
pub const GOVERNMENTS: usize = 11;
/// Bands of the relation bar and of casus belli, `Feud` to `Solidarity`.
pub const BANDS: usize = 17;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiplomacyRules {
    /// `SpeciesBaseRel`, `[column][row]`: the relation an empire of the
    /// column's species family starts with towards one of the row's.
    pub species: Vec<[i64; SPECIES]>,
    /// `GovBaseRel`, `[column][row]` by government.
    pub government: [[i64; GOVERNMENTS]; GOVERNMENTS],
    /// `RelationBar`: lowest relation of each band.
    pub relation_bar: [i64; BANDS],
    /// `CasusBelli`: lowest casus belli of each band.
    pub casus_belli: [i64; BANDS],
    /// `RelationsGravitation`: how far a value drifts, by a roll of 1 to 10.
    pub gravitation: [i64; 10],
    /// `LapseParams` `PreLapse`: turns of war before it can lapse.
    pub pre_lapse: i64,
    /// `LapseParams` `PostLapse`: the war counter after a lapse.
    pub post_lapse: i64,
}

impl Default for DiplomacyRules {
    fn default() -> Self {
        Self {
            species: vec![[0; SPECIES]; SPECIES],
            government: [[0; GOVERNMENTS]; GOVERNMENTS],
            relation_bar: [0; BANDS],
            casus_belli: [0; BANDS],
            gravitation: [0; 10],
            pre_lapse: 0,
            post_lapse: 0,
        }
    }
}

/// C `atoi`: leading blanks, an optional sign, then digits; anything else
/// stops the number, and no digits at all is 0.
pub fn atoi(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut v: i64 = 0;
    for b in rest.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        v = v.saturating_mul(10).saturating_add(i64::from(b - b'0'));
    }
    if neg {
        -v
    } else {
        v
    }
}

/// Cell at `column`, `row` by position, read with [`atoi`].
fn cell(table: &crate::sheet::Table, column: usize, row: usize) -> i64 {
    table
        .rows
        .get(row)
        .and_then(|r| r.cells.get(column))
        .map_or(0, |c| atoi(c))
}

/// The file is optional: without it every value is 0.
pub fn load(set: &RuleSet) -> Result<DiplomacyRules> {
    let mut d = DiplomacyRules::default();
    let Some(sheet) = set.sheet(FILE) else {
        return Ok(d);
    };
    if let Some(t) = sheet.table("SpeciesBaseRel") {
        for (c, col) in d.species.iter_mut().enumerate() {
            for (r, v) in col.iter_mut().enumerate() {
                *v = cell(t, c, r);
            }
        }
    }
    if let Some(t) = sheet.table("GovBaseRel") {
        for (c, col) in d.government.iter_mut().enumerate() {
            for (r, v) in col.iter_mut().enumerate() {
                *v = cell(t, c, r);
            }
        }
    }
    if let Some(t) = sheet.table("RelationBar") {
        for (r, v) in d.relation_bar.iter_mut().enumerate() {
            *v = cell(t, 0, r);
        }
    }
    if let Some(t) = sheet.table("CasusBelli") {
        for (r, v) in d.casus_belli.iter_mut().enumerate() {
            *v = cell(t, 0, r);
        }
    }
    if let Some(t) = sheet.table("RelationsGravitation") {
        for (r, v) in d.gravitation.iter_mut().enumerate() {
            *v = cell(t, 0, r);
        }
    }
    if let Some(t) = sheet.table("LapseParams") {
        d.pre_lapse = cell(t, 0, 0);
        d.post_lapse = cell(t, 0, 1);
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn atoi_reads_like_c() {
        assert_eq!(atoi("+4"), 4);
        assert_eq!(atoi("-12"), -12);
        assert_eq!(atoi(" 7x"), 7);
        assert_eq!(atoi("\u{2013}5"), 0);
        assert_eq!(atoi(""), 0);
    }

    #[test]
    fn tables_read_by_position() {
        let text = "TableStart\tSpeciesBaseRel\n\
                    ColumnHeadingsStart\tA\tB\n\
                    RowHeadingsStart\n\
                    A\t1\t2\n\
                    B\t3\t4\n\
                    TableEnd\n\
                    TableStart\tLapseParams\n\
                    ColumnHeadingsStart\tValue\n\
                    RowHeadingsStart\n\
                    PreLapse\t4\n\
                    PostLapse\t5\n\
                    TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let d = load(&set).unwrap();
        // Column A, row B.
        assert_eq!(d.species[0][1], 3);
        assert_eq!(d.species[1][0], 2);
        assert_eq!(d.species[20][20], 0);
        assert_eq!((d.pre_lapse, d.post_lapse), (4, 5));
    }
}
