//! Ground combat rules: unit stats and their modifier tables
//! (`GroundCombat.txt`) and formation sizes (`GCArmySize.txt`).
//!
//! Every table in `GroundCombat` has the same eighteen stat columns, in
//! the order the original names them (`0x58d600`): a unit's stats are
//! its experience level's row plus its type's, armor's, shield's and
//! weapon's rows and so on. Cells such as `+20` are additions. See
//! `docs/reverse-engineering/ground-combat.md`. Both files are optional.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x58d370: Names of the ground unit and tactics columns, and their readers.
// - 0x58d980: Names of the ground unit and tactics columns, and their readers.
// - 0x58e670: Names of the ground unit and tactics columns, and their readers.
// - 0x58e6c0: Names of the ground unit and tactics columns, and their readers.
// - 0x58ed70: Names of the ground unit and tactics columns, and their readers.
// - 0x58eea0: Names of the ground unit and tactics columns, and their readers.

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const GROUND_FILE: &str = "GroundCombat";
pub const ARMY_SIZE_FILE: &str = "GCArmySize";
pub const PLAN_FILE: &str = "BattlePlan";
pub const BONUS_FILE: &str = "bonustables";
pub const LIMITS_FILE: &str = "Restrictions";
pub const ADVANCE_FILE: &str = "AdvanceAfterCombat";
pub const RACE_FILE: &str = "gcRaceModifiers";

/// `gcRaceModifiers` columns by the original's index (`0x58e1b0`):
/// gravity 0 to 4, the preferred battleground 5, battlegrounds 6 to 9,
/// terrain 10 to 12, hostile life 13 to 20, `VerticalEnv` 21.
pub const RACE_COLUMNS: [&str; 22] = [
    "Zero-G",
    "Low-G",
    "Middle-G",
    "High-G",
    "Crushing-G",
    "BG_Pref",
    "Atmospheric",
    "Surface",
    "Underwater",
    "Underground",
    "Plain",
    "Broken",
    "Mountain",
    "Hostile_Reg_Elm_Micro",
    "Hostile_Reg_Elm_Insect",
    "Hostile_Reg_Elm_Sm_Animal",
    "Hostile_Reg_Elm_Lg_Animal",
    "Hostile_Reg_Elm_Huge_Animal",
    "Hostile_Reg_Elm_Flora",
    "Hostile_Reg_Elm_Mineral",
    "Hostile_Reg_Elm_Elemental",
    "VerticalEnv",
];

/// Battleground columns of [`RACE_COLUMNS`], which also name the tables
/// of the same name.
pub const BATTLEGROUNDS: [&str; 4] = ["Atmospheric", "Surface", "Underwater", "Underground"];
/// The first battleground column (`Atmospheric`).
pub const FIRST_BATTLEGROUND: usize = 6;

/// Rating words in `gcRaceModifiers` cells, by the value they stand for
/// (`0x58e280`), which is also the row of the battlefield tables.
const RATINGS: [&str; 6] = ["Green0", "Green1", "Yellow2", "Yellow3", "Red4", "Red5"];

/// Battle plans by the original's index (`0x58da30`): attacker plans
/// 0 to 22, defender plans 23 to 45.
pub const PLANS: [&str; 46] = [
    "A_MF", "A_S", "A_MAS", "A_VE", "A_PA", "A_SW", "A_PR", "A_HAR", "A_EC", "A_AT", "A_FL",
    "A_MAN", "A_LR", "A_FE", "A_RUS", "A_SUP", "A_TR", "A_DIV", "A_SL", "A_SD", "A_RET", "A_FW",
    "A_AM", "D_MF", "D_S", "D_MAS", "D_PA", "D_SW", "D_PR", "D_HAR", "D_EC", "D_AT", "D_FL",
    "D_MAN", "D_LR", "D_FE", "D_RUS", "D_SUP", "D_TR", "D_DIV", "D_SL", "D_SD", "D_FOR", "D_RET",
    "D_FW", "D_AM",
];

/// Attacker plans come first in [`PLANS`].
pub const ATTACK_PLANS: usize = 23;

/// `MiscParams` columns (`0x58dea0`).
pub const PLAN_PARAMS: [&str; 14] = [
    "AMB",
    "ACB",
    "AXB",
    "ASFD",
    "DMB",
    "DCB",
    "DXB",
    "DFB",
    "DSFD",
    "HOW",
    "Initiative",
    "Rounds",
    "AAC",
    "BG",
];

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
#[derive(Debug, Clone, PartialEq, Default)]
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

/// The unit types by the original's index (`0x58d7d0`), as the
/// `TroopRatios` columns name them.
pub const TROOP_COLUMNS: [&str; 11] = [
    "Infantry",
    "Marine",
    "MobileInf",
    "Armor",
    "Battleoid",
    "Militia",
    "Psyops",
    "Commando",
    "Hacker",
    "CommandCtr",
    "Magazine",
];

/// How hard a battle plan is fought (`Restrictions` `Intensity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Intensity {
    #[default]
    Low,
    High,
    /// As the side chooses.
    Either,
}

/// What a battle plan asks for (`Restrictions.txt`
/// `Selection_Restrictions`, read by `0x58e8f0`). Its `Min_Leader` and
/// `Succeed` columns are loaded by the original but change nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlanLimits {
    /// Only for a side with a unit that has `VerticalEnv`.
    pub vertical: bool,
    pub intensity: Intensity,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroundRules {
    pub tables: Vec<GroundTable>,
    pub formations: Vec<FormationSize>,
    /// `MilitaryAI.txt` `TroopRatios`: how much of each unit type an AI
    /// empire wants, by [`TROOP_COLUMNS`] (`0x686890`). Zero when the
    /// file or table is missing.
    pub troop_ratios: [f64; 11],
    /// `BattlePlan.txt` `BattlePlanMatrix`, by attacker plan then
    /// defender plan (0 to 22 each): read by `0x58ebc0`, 100 where a cell
    /// is missing or empty.
    pub plan_matrix: Vec<[i64; ATTACK_PLANS]>,
    /// `bonustables.txt` `MiscParams` by plan ([`PLANS`]) and column
    /// ([`PLAN_PARAMS`]); 0 where a row or cell is missing (`0x58df70`).
    pub plan_params: Vec<[i64; 14]>,
    /// The string that names each plan (`MiscParams` `Unicode`,
    /// `0x58de70`); empty where the row or cell is missing.
    pub plan_tags: Vec<String>,
    /// `Restrictions.txt` by plan; a missing row is not vertical and of
    /// low intensity, and so is every plan without the file.
    pub plan_limits: Vec<PlanLimits>,
    /// `AdvanceAfterCombat.txt`: (heading, cell) pairs of the one-row
    /// tables `AdvanceAfterCombat` (row `AttackerGains`), `CasualtyRatio`
    /// and `StrengthRatio` (row `Ratio`), as `0x58f000` / `0x58f1d0` read
    /// them. A missing table, or one without exactly one such row, is a
    /// single `(0, 0)`.
    pub advance: Vec<(i64, i64)>,
    pub casualty_ratio: Vec<(i64, i64)>,
    pub strength_ratio: Vec<(i64, i64)>,
    /// `gcRaceModifiers.txt` tables `RaceModifiers0` to `RaceModifiers2`
    /// (picked by a unit type's `RaceTable`), one row per species in file
    /// order, a value per [`RACE_COLUMNS`] (`0x58e2c0`): ratings as 0 to
    /// 5, `BG_Pref` as its battleground column (`Surface` when not
    /// named), `VerticalEnv` 1 for `Yes`; anything else 0.
    pub race_modifiers: [Vec<[i64; 22]>; 3],
}

fn race_table(set: &RuleSet, name: &str) -> Vec<[i64; 22]> {
    let Some(t) = set.sheet(RACE_FILE).and_then(|s| s.table(name)) else {
        return Vec::new();
    };
    let cols: Vec<Option<usize>> = RACE_COLUMNS.iter().map(|c| t.column(c)).collect();
    t.rows
        .iter()
        .map(|r| {
            let mut out = [0; 22];
            for (i, (v, col)) in out.iter_mut().zip(&cols).enumerate() {
                let Some(text) = col.and_then(|c| r.cell(c)).map(|c| c.as_str().trim()) else {
                    continue;
                };
                *v = match i {
                    5 => BATTLEGROUNDS
                        .iter()
                        .position(|&b| b == text)
                        .map_or(7, |p| (FIRST_BATTLEGROUND + p) as i64),
                    21 => i64::from(text == "Yes"),
                    _ => RATINGS.iter().position(|&w| w == text).unwrap_or(0) as i64,
                };
            }
            out
        })
        .collect()
}

fn pair_table(set: &RuleSet, table: &str, row: &str) -> Vec<(i64, i64)> {
    let pairs = set
        .sheet(ADVANCE_FILE)
        .and_then(|s| s.table(table))
        .and_then(|t| {
            if t.rows.len() != 1 {
                return None;
            }
            let r = t.row(row)?;
            Some(
                t.columns
                    .iter()
                    .enumerate()
                    .map(|(c, h)| {
                        let head = h.trim().parse::<i64>().unwrap_or(0);
                        (head, r.cell(c).and_then(|v| v.as_i64()).unwrap_or(0))
                    })
                    .collect::<Vec<_>>(),
            )
        });
    match pairs {
        Some(p) if !p.is_empty() => p,
        _ => vec![(0, 0)],
    }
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
    let mut troop_ratios = [0.0; 11];
    if let Some(t) = set
        .sheet(super::fleet::MILITARY_AI_FILE)
        .and_then(|s| s.table("TroopRatios"))
    {
        let cx = Ctx {
            file: super::fleet::MILITARY_AI_FILE,
            table: t,
        };
        if let Some(row) = t.rows.first() {
            for (v, col) in troop_ratios.iter_mut().zip(TROOP_COLUMNS) {
                *v = cx.f64(row, col)?;
            }
        }
    }
    let mut plan_matrix = vec![[100; ATTACK_PLANS]; ATTACK_PLANS];
    if let Some(t) = set
        .sheet(PLAN_FILE)
        .and_then(|s| s.table("BattlePlanMatrix"))
    {
        for (a, row) in plan_matrix.iter_mut().enumerate() {
            let Some(col) = t.column(PLANS[a]) else {
                continue;
            };
            for (d, v) in row.iter_mut().enumerate() {
                if let Some(c) = t
                    .row(PLANS[ATTACK_PLANS + d])
                    .and_then(|r| r.cell(col))
                    .and_then(|c| c.as_i64())
                {
                    *v = c;
                }
            }
        }
    }
    let mut plan_params = vec![[0; 14]; PLANS.len()];
    let mut plan_tags = vec![String::new(); PLANS.len()];
    if let Some(t) = set.sheet(BONUS_FILE).and_then(|s| s.table("MiscParams")) {
        for (p, row) in plan_params.iter_mut().enumerate() {
            let Some(r) = t.row(PLANS[p]) else {
                continue;
            };
            if let Some(tag) = t.column("Unicode").and_then(|c| r.cell(c)) {
                plan_tags[p] = tag.as_str().trim().to_owned();
            }
            for (v, name) in row.iter_mut().zip(PLAN_PARAMS) {
                *v = t
                    .column(name)
                    .and_then(|c| r.cell(c))
                    .and_then(|c| c.as_i64())
                    .unwrap_or(0);
            }
        }
    }
    let mut plan_limits = vec![PlanLimits::default(); PLANS.len()];
    if let Some(t) = set
        .sheet(LIMITS_FILE)
        .and_then(|s| s.table("Selection_Restrictions"))
    {
        for (p, limits) in plan_limits.iter_mut().enumerate() {
            let Some(r) = t.row(PLANS[p]) else {
                continue;
            };
            let text = |name: &str| {
                t.column(name)
                    .and_then(|c| r.cell(c))
                    .map(|c| c.as_str().trim())
            };
            limits.vertical = text("Vertical").is_some_and(|v| v.eq_ignore_ascii_case("Y"));
            limits.intensity = match text("Intensity") {
                Some(v) if v.eq_ignore_ascii_case("High") => Intensity::High,
                Some(v) if v.eq_ignore_ascii_case("Either") => Intensity::Either,
                _ => Intensity::Low,
            };
        }
    }
    Ok(GroundRules {
        tables,
        formations,
        troop_ratios,
        plan_matrix,
        plan_params,
        plan_tags,
        plan_limits,
        advance: pair_table(set, "AdvanceAfterCombat", "AttackerGains"),
        casualty_ratio: pair_table(set, "CasualtyRatio", "Ratio"),
        strength_ratio: pair_table(set, "StrengthRatio", "Ratio"),
        race_modifiers: [
            race_table(set, "RaceModifiers0"),
            race_table(set, "RaceModifiers1"),
            race_table(set, "RaceModifiers2"),
        ],
    })
}
