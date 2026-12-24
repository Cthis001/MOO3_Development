//! `StarLane.txt`: star-lane levels and travel speed multipliers.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6dd240: Reads StarLaneInfo.

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const FILE: &str = "StarLane";

#[derive(Debug, Clone, PartialEq)]
pub struct StarLaneRules {
    /// One entry per lane level, lowest first (the shipped data runs -4..=4).
    pub levels: Vec<StarLaneLevel>,
    pub speed: WarpSpeedMultipliers,
}

/// `StarLaneInfo`: what it costs to move a lane to this level, and the
/// cost for ships to travel along a lane at this level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarLaneLevel {
    pub level: i64,
    pub improve_to_cost: i64,
    pub degrade_to_cost: i64,
    /// `None` where the data has -1 (the lane is impassable).
    pub travel_cost: Option<i64>,
}

/// `WarpSpeedMultipliers`: travel time is distance times the multiplier for
/// the kind of route, times the fudge factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSpeedMultipliers {
    pub offroad: f64,
    pub warp_lane: f64,
    pub wormhole: f64,
    pub fudge_factor: f64,
}

pub fn load(set: &RuleSet) -> Result<StarLaneRules> {
    let cx = Ctx::new(set, FILE, "StarLaneInfo")?;
    let mut levels = cx
        .table
        .rows
        .iter()
        .map(|row| {
            let level = Ctx::key_i64(&cx, row)?;
            Ok(StarLaneLevel {
                level,
                improve_to_cost: cx.i64(row, "ImproveToCost")?,
                degrade_to_cost: cx.i64(row, "DegradeToCost")?,
                travel_cost: super::opt(cx.i64(row, "TravelCost")?),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    levels.sort_by_key(|l| l.level);

    let cx = Ctx::new(set, FILE, "WarpSpeedMultipliers")?;
    let get = |key: &str| -> Result<f64> {
        let row = cx.table.row(key).ok_or_else(|| {
            DataError::rules(FILE, format!("table WarpSpeedMultipliers: no row {key:?}"))
        })?;
        cx.f64(row, "Multiplier")
    };
    Ok(StarLaneRules {
        levels,
        speed: WarpSpeedMultipliers {
            offroad: get("Offroad")?,
            warp_lane: get("WarpLane")?,
            wormhole: get("Wormhole")?,
            fudge_factor: get("FudgeFactor")?,
        },
    })
}
