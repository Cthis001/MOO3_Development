//! Starting ships (`StartShips.txt`) and how task forces are put together
//! (`TaskForceRules.txt`), and what colony and outpost ships land with
//! (`MilitaryAI.txt`).
//!
//! `StartingShipDesigns` is read by the empire's set-up (`0x672d40`),
//! `StartingTaskForces` by `0x6383b0`, and the three `TaskForceRules`
//! tables by `0x5a0c80`. Both files are optional: without them an empire
//! starts with no ships.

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
