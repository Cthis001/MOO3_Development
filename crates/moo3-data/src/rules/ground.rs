//! Ground combat rules: unit stats and their modifier tables
//! (`GroundCombat.txt`) and formation sizes (`GCArmySize.txt`).
//!
//! Every table in `GroundCombat` has the same eighteen stat columns, in
//! the order the original names them (`0x58d600`): a unit's stats are
//! its experience level's row plus its type's, armor's, shield's and
//! weapon's rows and so on. Cells such as `+20` are additions. See
//! `docs/reverse-engineering/ground-combat.md`. Both files are optional.

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const GROUND_FILE: &str = "GroundCombat";
pub const ARMY_SIZE_FILE: &str = "GCArmySize";

/// The stat columns, in the original's order.
pub const STATS: [&str; 18] = [
    "Initiative",
    "TargetPriority",
    "NumberOfAttacks",
    "Accuracy",
    "Evade",
    "AttackStrength",
    "Armor",
    "Hits",
    "Morale",
    "Routs",
    "Rally",
    "VerticalEnv",
    "NegNBCEnv",
    "Strength",
    "Mobility",
    "RaceTable",
    "Class",
    "Fortification",
];

/// Indexes into [`GroundRow::stats`].
pub mod stat {
    pub const INITIATIVE: usize = 0;
    pub const TARGET_PRIORITY: usize = 1;
    pub const ATTACKS: usize = 2;
    pub const ACCURACY: usize = 3;
    pub const EVADE: usize = 4;
    pub const ATTACK_STRENGTH: usize = 5;
    pub const ARMOR: usize = 6;
    pub const HITS: usize = 7;
    pub const MORALE: usize = 8;
    pub const ROUTS: usize = 9;
    pub const RALLY: usize = 10;
    pub const VERTICAL_ENV: usize = 11;
    pub const NEG_NBC_ENV: usize = 12;
    pub const STRENGTH: usize = 13;
    pub const MOBILITY: usize = 14;
    pub const RACE_TABLE: usize = 15;
    pub const CLASS: usize = 16;
    pub const FORTIFICATION: usize = 17;
}

/// One row of a ground combat table.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundRow {
    pub name: String,
    /// The `Unicode` string tag, such as `GCUTInfn`.
    pub tag: String,
    pub stats: [f64; 18],
    /// `Special Abilities`, free text.
    pub special: String,
}

/// A named table of rows (`UnitLevels`, `UnitTypes`, `Armor Level` ...).
#[derive(Debug, Clone, PartialEq)]
pub struct GroundTable {
    pub name: String,
    pub rows: Vec<GroundRow>,
}

impl GroundTable {
    pub fn row(&self, name: &str) -> Option<&GroundRow> {
        self.rows.iter().find(|r| r.name == name)
    }
}

/// Units in a division, corps and army at one experience level.
#[derive(Debug, Clone, PartialEq)]
pub struct FormationSize {
    pub level: String,
    pub division: i64,
    pub corps: i64,
    pub army: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroundRules {
    pub tables: Vec<GroundTable>,
    pub formations: Vec<FormationSize>,
}

impl GroundRules {
    pub fn table(&self, name: &str) -> Option<&GroundTable> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// Experience levels, Recruit to Elite.
    pub fn levels(&self) -> &[GroundRow] {
        self.table("UnitLevels").map_or(&[], |t| &t.rows)
    }

    /// Unit types: infantry, marines, armor ...
    pub fn unit_types(&self) -> &[GroundRow] {
        self.table("UnitTypes").map_or(&[], |t| &t.rows)
    }
}

fn table(t: &crate::sheet::Table) -> Result<GroundTable> {
    let cx = Ctx {
        file: GROUND_FILE,
        table: t,
    };
    let rows = t
        .rows
        .iter()
        .map(|row| {
            let mut stats = [0.0; 18];
            for (v, col) in stats.iter_mut().zip(STATS) {
                // A blank cell adds nothing.
                if !cx.str_or_empty(row, col).trim().is_empty() {
                    *v = cx.f64(row, col)?;
                }
            }
            Ok(GroundRow {
                name: row.key.trim().to_owned(),
                tag: cx.str_or_empty(row, "Unicode").trim().to_owned(),
                stats,
                special: cx
                    .str_or_empty(row, "Special Abilities")
                    .trim()
                    .trim_matches('"')
                    .to_owned(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(GroundTable {
        name: t.name.trim().to_owned(),
        rows,
    })
}

pub fn load(set: &RuleSet) -> Result<GroundRules> {
    let tables = match set.sheet(GROUND_FILE) {
        None => Vec::new(),
        Some(sheet) => sheet
            .tables
            .iter()
            // `UnitIcon` holds icon tags, not stats.
            .filter(|t| t.column("Initiative").is_some())
            .map(table)
            .collect::<Result<_>>()?,
    };
    let formations = if set.sheet(ARMY_SIZE_FILE).is_none() {
        Vec::new()
    } else {
        let cx = Ctx::new(set, ARMY_SIZE_FILE, "FormationSize")?;
        cx.table
            .rows
            .iter()
            .map(|row| {
                Ok(FormationSize {
                    level: row.key.trim().to_owned(),
                    division: cx.i64(row, "GCSzDvsn")?,
                    corps: cx.i64(row, "GCSzCorp")?,
                    army: cx.i64(row, "GCSzArmy")?,
                })
            })
            .collect::<Result<_>>()?
    };
    Ok(GroundRules { tables, formations })
}
