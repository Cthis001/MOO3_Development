//! Leaders (`LeaderPersonality.txt`): the entourage leaders an empire can
//! hire, the chance of hiring one each turn, and the weights a ruler's
//! personality is rolled from.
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
    /// Its description's string id (column 1, such as `LEADDE52`), which
    /// a saved leader keeps (`+0x38`).
    pub description: String,
    /// Its portrait (column 2, such as `HumLeader01_`): `LRG` or `SML`
    /// follows.
    pub picture: String,
    /// Up to three signs of what it does (columns 4 to 9): each a picture
    /// (`leader_economic_`, `lg` or `sm` follows) and its words' id.
    pub signs: Vec<(String, String)>,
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

/// Weights per column of a personality table set, as `0x6913b0` lays them
/// out: 20 species (`…Base`), 11 governments (`…ModGov`), 7 social states
/// (`…ModSocState`) and 11 oppression levels (`…ModOppressLeader`), read by
/// column position.
pub const TRAIT_COLUMNS: usize = 20 + 11 + 7 + 11;

/// Weights of an ability or clout set (`0x691150`): one base weight, 11
/// governments for each of four job kinds (`…ModGovAdmin`,
/// `…HallsofPower`, `…Diplomatic`, `…Military`), 7 social states and 11
/// oppression levels.
pub const ABILITY_COLUMNS: usize = 1 + 4 * 11 + 7 + 11;

/// One option of a personality trait and its weights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitRow<const N: usize> {
    /// The row heading, such as `Evil`.
    pub name: String,
    pub weights: [i8; N],
}

/// The entourage tables and the ruler's personality weights.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeaderRules {
    /// `EntourageLeaderProbabilities`: the chance of hiring a leader in a
    /// turn, by how many of the four entourage places are taken.
    pub hire_chance: [f64; 4],
    pub entourage: Vec<EntourageLeader>,
    /// `PersType…`, 9 options.
    pub kind: Vec<TraitRow<TRAIT_COLUMNS>>,
    /// `PersNature…`, 8 options.
    pub nature: Vec<TraitRow<TRAIT_COLUMNS>>,
    /// `PersPriority…`, 11 options.
    pub priority: Vec<TraitRow<TRAIT_COLUMNS>>,
    /// `Style…`, 7 options.
    pub style: Vec<TraitRow<TRAIT_COLUMNS>>,
    /// `Ability…`, levels 0 to 10.
    pub ability: Vec<TraitRow<ABILITY_COLUMNS>>,
    /// `Clout…`, levels 0 to 10.
    pub clout: Vec<TraitRow<ABILITY_COLUMNS>>,
}

/// Read `rows` options of a table set: each part's columns by position,
/// 0 for a missing table or cell (`0x6915d0`). Row names come from the
/// first part.
fn read_rows<const N: usize>(
    sheet: &crate::sheet::Spreadsheet,
    parts: &[(String, usize)],
    rows: usize,
) -> Vec<TraitRow<N>> {
    let mut out: Vec<TraitRow<N>> = (0..rows)
        .map(|_| TraitRow {
            name: String::new(),
            weights: [0; N],
        })
        .collect();
    let mut at = 0;
    for (i, (name, cols)) in parts.iter().enumerate() {
        if let Some(t) = sheet.table(name) {
            for (r, row) in t.rows.iter().take(rows).enumerate() {
                if i == 0 {
                    out[r].name = row.key.clone();
                }
                for c in 0..*cols {
                    if let Some(v) = row.cell(c).and_then(|v| v.as_i64()) {
                        out[r].weights[at + c] = v as i8;
                    }
                }
            }
        }
        at += cols;
    }
    out
}

fn traits(
    sheet: &crate::sheet::Spreadsheet,
    prefix: &str,
    rows: usize,
) -> Vec<TraitRow<TRAIT_COLUMNS>> {
    let parts = [
        (format!("{prefix}Base"), 20),
        (format!("{prefix}ModGov"), 11),
        (format!("{prefix}ModSocState"), 7),
        (format!("{prefix}ModOppressLeader"), 11),
    ];
    read_rows(sheet, &parts, rows)
}

fn abilities(sheet: &crate::sheet::Spreadsheet, prefix: &str) -> Vec<TraitRow<ABILITY_COLUMNS>> {
    let parts = [
        (format!("{prefix}Base"), 1),
        (format!("{prefix}ModGovAdmin"), 11),
        (format!("{prefix}ModGovHallsofPower"), 11),
        (format!("{prefix}ModGovDiplomatic"), 11),
        (format!("{prefix}ModGovMilitary"), 11),
        (format!("{prefix}ModSocState"), 7),
        (format!("{prefix}ModOppressLeader"), 11),
    ];
    read_rows(sheet, &parts, 11)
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
    out.kind = traits(sheet, "PersType", 9);
    out.nature = traits(sheet, "PersNature", 8);
    out.priority = traits(sheet, "PersPriority", 11);
    out.style = traits(sheet, "Style", 7);
    out.ability = abilities(sheet, "Ability");
    out.clout = abilities(sheet, "Clout");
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
                description: text(1).to_owned(),
                picture: text(2).to_owned(),
                signs: [4, 6, 8]
                    .map(|c| (text(c).to_owned(), text(c + 1).to_owned()))
                    .to_vec(),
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
