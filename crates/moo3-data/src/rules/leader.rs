//! Leaders (`LeaderPersonality.txt`): the entourage leaders an empire can
//! hire, and the chance of hiring one each turn.
//!
//! Read by `0x690d40` into the leader table (`0x6903d0`, kept at
//! `0x9e3748`). The file is optional: without it no leader is hired.

use super::RuleSet;
use crate::error::Result;
use crate::modifier::Modifier;

pub const FILE: &str = "LeaderPersonality";

/// One row of `EntourageLeaderListb`.
#[derive(Debug, Clone, PartialEq)]
pub struct EntourageLeader {
    /// The row heading, such as `Human 1`.
    pub name: String,
    /// What the leader does while in the entourage (column 3).
    pub modifiers: Vec<Modifier>,
    /// Columns 10 and 11; `-1` when empty (the original stores `0xff`).
    pub species: i64,
    pub race: i64,
    /// How many turns the leader stays: rolled in `min_luck..max_luck`
    /// when hired (columns 12 and 13; 50 and 50 more when empty).
    pub min_luck: i64,
    pub max_luck: i64,
}

/// The entourage tables.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeaderRules {
    /// `EntourageLeaderProbabilities`: the chance of hiring a leader in a
    /// turn, by how many of the four entourage places are taken.
    pub hire_chance: [f64; 4],
    pub entourage: Vec<EntourageLeader>,
}

pub fn load(set: &RuleSet) -> Result<LeaderRules> {
    let mut out = LeaderRules::default();
    let Some(sheet) = set.sheet(FILE) else {
        return Ok(out);
    };
    if let Some(t) = sheet.table("EntourageLeaderProbabilities") {
        for (i, row) in t.rows.iter().take(4).enumerate() {
            out.hire_chance[i] = row.cell(0).and_then(|c| c.as_f64()).unwrap_or(0.0);
        }
    }
    if let Some(t) = sheet.table("EntourageLeaderListb") {
        for row in &t.rows {
            let text = |col: usize| row.cell(col).map_or("", |c| c.as_str().trim());
            let int = |col: usize| row.cell(col).and_then(|c| c.as_i64());
            // The shipped list has one item with no operator
            // (`gTaxColl*.98` on `Cynoid 4`); such items are skipped. How
            // the original's parser (`0x418960`) reads it is not traced.
            let modifiers = text(3)
                .trim_matches('"')
                .split(',')
                .map(str::trim)
                .filter(|i| !i.is_empty())
                .filter_map(|i| crate::modifier::parse_one(i).ok())
                .collect();
            let min_luck = int(12).unwrap_or(50);
            out.entourage.push(EntourageLeader {
                name: row.key.clone(),
                modifiers,
                species: int(10).unwrap_or(-1),
                race: int(11).unwrap_or(-1),
                min_luck,
                max_luck: int(13).unwrap_or(min_luck + 50),
            });
        }
    }
    Ok(out)
}
