//! Starting ships (`StartShips.txt`) and how task forces are put together
//! (`TaskForceRules.txt`), and what colony and outpost ships land with
//! (`MilitaryAI.txt`).
//!
//! `StartingShipDesigns` is read by the empire's set-up (`0x672d40`),
//! `StartingTaskForces` by `0x6383b0`, and the three `TaskForceRules`
//! tables by `0x5a0c80`. Both files are optional: without them an empire
//! starts with no ships.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5a0470: Reads ShipNumbers.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const START_FILE: &str = "StartShips";
pub const TASK_FORCE_FILE: &str = "TaskForceRules";

/// One row of `StartingShipDesigns`: give each empire `count` ships of the
/// design in `file`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartDesign {
    /// The design's file name, such as `Scout Ship.shp`.
    pub file: String,
    pub count: i64,
    /// Species family the row is for; -1 for every empire.
    pub species: i64,
    /// Race within the family; -1 for every empire.
    pub race: i64,
}

/// One row of `StartingTaskForces`: make `count` task forces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartTaskForce {
    /// The task force's name, such as `Scout Task Force`.
    pub name: String,
    /// A row of [`TaskForceRules::missions`].
    pub mission: u8,
    /// A row of [`TaskForceRules::sizes`].
    pub size: u8,
    pub stealth: u8,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StartingShips {
    pub designs: Vec<StartDesign>,
    pub task_forces: Vec<StartTaskForce>,
}

/// A row of `ShipNumbers`: how many ships a task force of this size has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskForceSize {
    pub name: String,
    pub min: u8,
    pub max: u8,
    pub pickets: u8,
    pub escorts: u8,
    /// Ships that must fit the mission.
    pub mission: u8,
}

/// A row of `MissionShips`: which ship missions a task force mission takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskForceMission {
    pub name: String,
    /// Whether the size's escorts are required (`EscortRulesApply`).
    pub escort_rules: bool,
    /// By ship mission (a row of [`TaskForceRules::ships`]): 1 if a ship of
    /// that mission is one of the task force's mission ships. The table
    /// also has 3 (flotsam defense in long and short range forces), which
    /// the task-force builder does not count.
    pub ships: Vec<u8>,
}

/// A row of `MissionShipRules`: the rings a ship of this mission may fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipMission {
    pub name: String,
    pub core: u8,
    pub escort: u8,
    pub picket: u8,
    /// The tag a design of this mission must carry: `InfoWeap`,
    /// `InfoMisl` or `InfoFWpn` for armed ships, otherwise the tag of a
    /// special part's modifier, such as `Colony`.
    pub mandatory: String,
    pub recommended: String,
    /// The value the designer makes as large as it can, such as
    /// `NearDamg`.
    pub maximize: String,
    /// 0 none to 3 heavy.
    pub defense: i64,
    /// Percent of top speed the AI flies these ships at.
    pub speed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskForceRules {
    pub sizes: Vec<TaskForceSize>,
    pub missions: Vec<TaskForceMission>,
    /// The original keeps this table only when it has exactly 10 rows
    /// (`0x5a09d0`); otherwise it is empty.
    pub ships: Vec<ShipMission>,
}

fn byte(cx: &Ctx<'_>, row: &crate::sheet::Row, column: &str) -> Result<u8> {
    let v = cx.i64(row, column)?;
    u8::try_from(v).map_err(|_| {
        DataError::rules(
            cx.file,
            format!(
                "table {}, row {:?}, column {column}: {v} is not 0 to 255",
                cx.table.name, row.key
            ),
        )
    })
}

pub fn load_start(set: &RuleSet) -> Result<StartingShips> {
    if set.sheet(START_FILE).is_none() {
        return Ok(StartingShips::default());
    }
    let cx = Ctx::new(set, START_FILE, "StartingShipDesigns")?;
    let designs = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(StartDesign {
                file: row.key.trim().to_owned(),
                count: cx.i64(row, "Count")?,
                species: cx.i64(row, "Species")?,
                race: cx.i64(row, "Race")?,
            })
        })
        .collect::<Result<_>>()?;
    let cx = Ctx::new(set, START_FILE, "StartingTaskForces")?;
    let task_forces = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(StartTaskForce {
                name: row.key.trim().to_owned(),
                mission: byte(&cx, row, "TFMission")?,
                size: byte(&cx, row, "TFSize")?,
                stealth: byte(&cx, row, "Stealth")?,
                count: cx.i64(row, "Count")?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(StartingShips {
        designs,
        task_forces,
    })
}

pub fn load_task_forces(set: &RuleSet) -> Result<TaskForceRules> {
    if set.sheet(TASK_FORCE_FILE).is_none() {
        return Ok(TaskForceRules::default());
    }
    let cx = Ctx::new(set, TASK_FORCE_FILE, "ShipNumbers")?;
    let sizes = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(TaskForceSize {
                name: row.key.trim().to_owned(),
                min: byte(&cx, row, "MinShip")?,
                max: byte(&cx, row, "MaxShip")?,
                pickets: byte(&cx, row, "Pickets")?,
                escorts: byte(&cx, row, "Escorts")?,
                mission: byte(&cx, row, "Mission")?,
            })
        })
        .collect::<Result<_>>()?;
    let cx = Ctx::new(set, TASK_FORCE_FILE, "MissionShipRules")?;
    let mut ships: Vec<ShipMission> = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(ShipMission {
                name: row.key.trim().to_owned(),
                core: byte(&cx, row, "Core")?,
                escort: byte(&cx, row, "Escort")?,
                picket: byte(&cx, row, "Picket")?,
                mandatory: cx.str_or_empty(row, "Mandatory").trim().to_owned(),
                recommended: cx.str_or_empty(row, "Recommended").trim().to_owned(),
                maximize: cx.str_or_empty(row, "Maximize").trim().to_owned(),
                defense: cx.i64(row, "Defense").unwrap_or(0),
                speed: cx.i64(row, "Speed").unwrap_or(100),
            })
        })
        .collect::<Result<_>>()?;
    if ships.len() != 10 {
        ships.clear();
    }
    let cx = Ctx::new(set, TASK_FORCE_FILE, "MissionShips")?;
    let missions = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(TaskForceMission {
                name: row.key.trim().to_owned(),
                escort_rules: cx.i64(row, "EscortRulesApply")? != 0,
                ships: ships
                    .iter()
                    .map(|s| byte(&cx, row, &s.name))
                    .collect::<Result<_>>()?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(TaskForceRules {
        sizes,
        missions,
        ships,
    })
}

pub const MILITARY_AI_FILE: &str = "MilitaryAI";

/// `MilitaryAI.txt` `StartingPopulation` (read by `0x686be0`): the
/// population a colony ship's pod and an outpost ship land with, by the
/// planet's climate class for the race (Paradise first). Rows are read by
/// position; a missing cell leaves 0.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Colonists {
    /// The `ColonyShip` column, per pod.
    pub colony: [f64; 8],
    /// The `OutpostShip` column.
    pub outpost: [f64; 8],
}

pub fn load_colonists(set: &RuleSet) -> Result<Colonists> {
    let mut out = Colonists::default();
    let Some(table) = set
        .sheet(MILITARY_AI_FILE)
        .and_then(|s| s.table("StartingPopulation"))
    else {
        return Ok(out);
    };
    for (i, row) in table.rows.iter().take(8).enumerate() {
        let num = |col: usize| row.cell(col).and_then(|c| c.as_f64());
        if let Some(v) = num(0) {
            out.colony[i] = v;
        }
        if let Some(v) = num(1) {
            out.outpost[i] = v;
        }
    }
    Ok(out)
}

/// What an AI empire weighs when it orders ships and troops: tables of
/// `MilitaryAI.txt` read by `0x686be0`, and the reserve sizes of
/// `unrest.txt` (see `docs/reverse-engineering/ai.md`, "Ordering ships
/// and troops"). A missing table or cell leaves 0.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MilitaryBuild {
    /// `UrgencyToFillReserves` `NumberOfBalls`, for reserves below 10%,
    /// 20%, ... 100%, 120%, 150% of the wanted size, then more
    /// (`0x95c168`, read by `0x686660`).
    pub urgency: [i64; 13],
    /// `ShipRatios` `preference` by ship mission (`LRSS` to `Transport`).
    pub ship_ratios: [i64; 8],
    /// `BuildItemBalance` `multiplier`: military ships, colony ships,
    /// transports, grunts (`0x95c388` to `0x95c3a0`).
    pub balance: [Fixed; 4],
    /// `unrest.txt` `EconUnrest` row `ReserveSize`, by war footing (peace
    /// and prosperity to holy war): the reserve wanted, in percent of the
    /// deployed ships (`0x95d3a8`, read by `0x686630`).
    pub reserve_size: [Fixed; 5],
    /// `EconUnrest` rows `MilSpendingCap` and `MilSpendingFloor`, by war
    /// footing: the most and least of its budget, in percent, a computer
    /// planet spends on its military queue (`0x95d240` and `0x95d290`,
    /// read by `0x6865f0`).
    pub mil_spending_cap: [Fixed; 5],
    pub mil_spending_floor: [Fixed; 5],
    /// `DefaultBorderPolicy` `Policy` by stance (enforced peace, treaty,
    /// no treaty, war): 0 quiet front, 1 defensive front, 2 total war
    /// (`0x95c1c0`, read by `0x686850`).
    pub border_policy: [i64; 4],
    /// `BorderPolicyModificationPref` `preference`: keep, raise, lower
    /// the border policy (`0x95c284`, read by `0x6868a0`).
    pub border_shift: [i64; 3],
    /// `TaskForceRatios` `preference`: how often the military forms long
    /// range, short range, indirect fire, carrier, recon and transport
    /// task forces (`0x95c240`, read by `0x686880`).
    pub task_force_ratios: [i64; 6],
    /// `LocalDefensePriority` `percent`: base, border, threatened, home
    /// system and min systems (`0x95c328`, read by `0x686970`).
    pub local_defense: [i64; 5],
    /// `PlanetaryDefensePriority` rows only planet, best planet and other
    /// (`0x95c33c`, `0x95c348`, `0x95c360`, read by `0x6869b0`).
    pub planetary_defense: [DefenseRow; 3],
    /// `DeploymentCenterPriority` `percent` (`0x95c36c` to `0x95c380`,
    /// read by `0x686a00`). The original looks for the four in one column,
    /// where the file has them in one row, so it finds only the first and
    /// takes its own 10, 2.0 and 10 for the rest.
    pub deployment_center: DeploymentRow,
    /// The same as the file has them, as earlier builds read it.
    pub deployment_by_file: DeploymentRow,
    /// `SystemColonyShipPriority` `percent` (`0x95c384`, read by
    /// `0x686a40`).
    pub system_colony_ship: i64,
    /// `AdvantageNeeded`, by border policy (quiet front to none): the
    /// strength over the enemy's a side wants before it attacks, when it
    /// has no planets in the system (column 0, 1.5 when a cell is
    /// missing) and when it has (column 1, 0.9) (`0x95c1d0`, `0x95c1f8`,
    /// read by `0x6868b0`).
    pub advantage_needed: [[Fixed; 5]; 2],
    /// `MaxOrionReserves` `NumShips` by difficulty, easy to impossible: the
    /// most ships the New Orions keep in reserve, 0 for no limit
    /// (`0x95c290`, read by `0x686ad0`).
    pub orion_reserves: [i64; 4],
}

/// A `PlanetaryDefensePriority` row: the chance in percent is `base +
/// round(multiplier × ships)`, at most `cap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DefenseRow {
    pub base: i64,
    pub multiplier: Fixed,
    pub cap: i64,
}

/// The `DeploymentCenterPriority` row: `base + per_jump × jumps`, times
/// `border` on a border star, at most `cap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeploymentRow {
    pub base: i64,
    pub per_jump: i64,
    pub border: Fixed,
    pub cap: i64,
}

pub const UNREST_FILE: &str = "unrest";

/// `UnitValues.txt`, the file `0x563bc0` reads.
pub const UNIT_VALUES_FILE: &str = "UnitValues";

/// Rows of [`load_maintenance`]'s rates.
pub mod upkeep {
    pub const BUILDINGS: usize = 0;
    pub const SHIPS_IN_RESERVE: usize = 2;
    pub const SHIPS_IN_SERVICE: usize = 3;
    pub const ARMIES_IN_RESERVE: usize = 4;
    pub const DIVISIONS_IN_SERVICE: usize = 5;
    pub const CORPS_IN_SERVICE: usize = 6;
    pub const ARMIES_IN_SERVICE: usize = 7;
}

/// `UnitValues.txt` table `CostandValue`, column `Maint` (`0x9c6010`,
/// read by `0x563bc0`): what each kind of unit costs a turn, as a share
/// of its price. Rows: buildings, FLUs, ships in reserve, ships in
/// service, armies in reserve, divisions, corps and armies in service,
/// spies, leaders. Read as the original reads it, truncated to 16
/// fraction bits; 0 where a cell is missing.
pub fn load_maintenance(set: &RuleSet) -> [Fixed; 10] {
    let mut out = [Fixed::ZERO; 10];
    if let Some(t) = set
        .sheet(UNIT_VALUES_FILE)
        .and_then(|s| s.table("CostandValue"))
    {
        for (o, row) in out.iter_mut().zip(&t.rows) {
            *o = row
                .cell(0)
                .and_then(|c| Fixed::parse_decimal(c.as_str()))
                .unwrap_or(Fixed::ZERO);
        }
    }
    out
}

/// The same table's `ScrapVal` column (`0x9c5cd0`, read by `0x563cf0`):
/// the share of its price a scrapped unit pays back, by the same rows.
/// 0 where the column or a cell is missing.
pub fn load_scrap_values(set: &RuleSet) -> [Fixed; 10] {
    let mut out = [Fixed::ZERO; 10];
    if let Some(t) = set
        .sheet(UNIT_VALUES_FILE)
        .and_then(|s| s.table("CostandValue"))
    {
        let Some(col) = t.columns.iter().position(|c| c.trim() == "ScrapVal") else {
            return out;
        };
        for (o, row) in out.iter_mut().zip(&t.rows) {
            *o = row
                .cell(col)
                .and_then(|c| Fixed::parse_decimal(c.as_str()))
                .unwrap_or(Fixed::ZERO);
        }
    }
    out
}

pub fn load_military_build(set: &RuleSet) -> MilitaryBuild {
    let mut out = MilitaryBuild::default();
    let table = |name: &str| set.sheet(MILITARY_AI_FILE).and_then(|s| s.table(name));
    let text = |row: &crate::sheet::Row, col: usize| row.cell(col).map(|c| c.as_str().to_owned());
    if let Some(t) = table("UrgencyToFillReserves") {
        for (i, row) in t.rows.iter().take(13).enumerate() {
            out.urgency[i] = text(row, 0).map_or(0, |s| super::diplomacy::atoi(&s));
        }
    }
    if let Some(row) = table("ShipRatios").and_then(|t| t.rows.first()) {
        for (i, v) in out.ship_ratios.iter_mut().enumerate() {
            *v = text(row, i).map_or(0, |s| super::diplomacy::atoi(&s));
        }
    }
    if let Some(t) = table("DefaultBorderPolicy") {
        for (i, row) in t.rows.iter().take(4).enumerate() {
            out.border_policy[i] = text(row, 0).map_or(0, |s| super::diplomacy::atoi(&s));
        }
    }
    if let Some(row) = table("BorderPolicyModificationPref").and_then(|t| t.rows.first()) {
        for (i, v) in out.border_shift.iter_mut().enumerate() {
            *v = text(row, i).map_or(0, |s| super::diplomacy::atoi(&s));
        }
    }
    if let Some(row) = table("TaskForceRatios").and_then(|t| t.rows.first()) {
        for (i, v) in out.task_force_ratios.iter_mut().enumerate() {
            *v = text(row, i).map_or(0, |s| super::diplomacy::atoi(&s));
        }
    }
    let int = |row: &crate::sheet::Row, col: usize| {
        text(row, col).map_or(0, |s| super::diplomacy::atoi(&s))
    };
    let dec = |row: &crate::sheet::Row, col: usize| {
        text(row, col)
            .and_then(|s| Fixed::parse_decimal(&s))
            .unwrap_or(Fixed::ZERO)
    };
    if let Some(row) = table("LocalDefensePriority").and_then(|t| t.rows.first()) {
        for (i, v) in out.local_defense.iter_mut().enumerate() {
            *v = int(row, i);
        }
    }
    if let Some(t) = table("PlanetaryDefensePriority") {
        for (o, row) in out.planetary_defense.iter_mut().zip(&t.rows) {
            *o = DefenseRow {
                base: int(row, 0),
                multiplier: dec(row, 1),
                cap: int(row, 2),
            };
        }
    }
    if let Some(row) = table("DeploymentCenterPriority").and_then(|t| t.rows.first()) {
        out.deployment_by_file = DeploymentRow {
            base: int(row, 0),
            per_jump: int(row, 1),
            border: dec(row, 2),
            cap: int(row, 3),
        };
    }
    if let Some(t) = table("DeploymentCenterPriority") {
        let first = |row: usize| t.rows.get(row).and_then(|r| text(r, 0));
        let whole =
            |row: usize, or: i64| first(row).map_or(or, |s| super::diplomacy::all_digits(&s));
        out.deployment_center = DeploymentRow {
            base: whole(0, 0),
            per_jump: whole(1, 10),
            border: first(2)
                .and_then(|s| Fixed::parse_decimal(&s))
                .unwrap_or(Fixed::from_int(2)),
            cap: whole(3, 10),
        };
    }
    if let Some(row) = table("SystemColonyShipPriority").and_then(|t| t.rows.first()) {
        out.system_colony_ship = int(row, 0);
    }
    if let Some(row) = table("MaxOrionReserves").and_then(|t| t.rows.first()) {
        for (i, v) in out.orion_reserves.iter_mut().enumerate() {
            *v = int(row, i);
        }
    }
    let missing = ["1.5", "0.9"].map(|s| Fixed::parse_decimal(s).unwrap_or(Fixed::ONE));
    out.advantage_needed = missing.map(|m| [m; 5]);
    if let Some(t) = table("AdvantageNeeded") {
        for (i, row) in t.rows.iter().take(5).enumerate() {
            for (col, need) in out.advantage_needed.iter_mut().enumerate() {
                if let Some(v) = text(row, col).and_then(|s| Fixed::parse_decimal(&s)) {
                    need[i] = v;
                }
            }
        }
    }
    if let Some(row) = table("BuildItemBalance").and_then(|t| t.rows.first()) {
        for (i, v) in out.balance.iter_mut().enumerate() {
            *v = text(row, i)
                .and_then(|s| Fixed::parse_decimal(&s))
                .unwrap_or(Fixed::ZERO);
        }
    }
    let econ = set.sheet(UNREST_FILE).and_then(|s| s.table("EconUnrest"));
    for (name, out) in [
        ("ReserveSize", &mut out.reserve_size),
        ("MilSpendingCap", &mut out.mil_spending_cap),
        ("MilSpendingFloor", &mut out.mil_spending_floor),
    ] {
        if let Some(row) = econ.and_then(|t| t.row(name)) {
            // Column 0 is the `Unicode` tag.
            for (i, v) in out.iter_mut().enumerate() {
                *v = text(row, i + 1)
                    .and_then(|s| Fixed::parse_decimal(&s))
                    .unwrap_or(Fixed::ZERO);
            }
        }
    }
    out
}
