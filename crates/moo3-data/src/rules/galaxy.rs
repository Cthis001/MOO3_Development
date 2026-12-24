//! `GalaxyConfigurations.txt`: the galaxy shapes and star-lane densities
//! offered on the new-game screen.
//!
//! One table, `GalaxyConfigurations`, holds two kinds of row, told apart by
//! `UI_Menu`: galaxy shapes (menu 0, e.g. "2 Arm Galaxy, Large") and
//! star-lane settings (menu 1, e.g. "Short Star Lanes, Few"). A game combines
//! one of each; the fields a row does not set are `-1` in the data and
//! `None` here. Field meanings come from the designers' notes at the top of
//! the file.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x40a490: Reads the custom galaxy settings.

use super::{opt, Ctx, RuleSet};
use crate::error::Result;

pub const FILE: &str = "GalaxyConfigurations";
pub const TABLE: &str = "GalaxyConfigurations";

#[derive(Debug, Clone, PartialEq)]
pub struct GalaxyConfiguration {
    /// Display name, e.g. `2 Arm Galaxy, Large`.
    pub name: String,
    /// Single-letter key used in saved games.
    pub key: String,
    /// Which new-game menu lists it.
    pub menu: GalaxyMenu,
    pub stars: Option<StarCounts>,
    pub arms: Option<ArmLayout>,
    pub lanes: Option<LaneLimits>,
    pub lane_chance: Option<LaneChance>,
    pub distances: Distances,
    /// `Specials` column. Two numbers, not described in the file.
    pub specials: Vec<i64>,
    /// Initial map zoom; `None` when the data says -1.
    pub initial_zoom: Option<f64>,
    /// String-table key for the display name, e.g. `NGDD01bA`.
    pub string_tag: String,
    pub offroad: Option<OffroadLanes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalaxyMenu {
    /// Galaxy shape and size (`UI_Menu` 0).
    Shape,
    /// Star-lane length and density (`UI_Menu` 1).
    StarLanes,
    Other(i64),
}

/// `Num_Stars`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarCounts {
    /// Total number of stars to aim for.
    pub total: i64,
    /// Approximate percentage placed along the arms.
    pub arm_percent: i64,
    /// Approximate percentage inside the central bulge. The rest is
    /// sprinkled at random.
    pub bulge_percent: i64,
}

/// `Arm_Descript`. Rotations are in 1/65536ths of a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmLayout {
    pub arms: i64,
    pub segments: i64,
    pub segment_length: i64,
    pub segment_rotation: i64,
    pub segment_length_increment: i64,
    pub segment_rotation_decrement: i64,
}

/// `Starlane_Descript`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneLimits {
    pub max_lanes_per_star: i64,
    pub max_distance: i64,
}

/// `Chance_Descript`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneChance {
    pub die_size: i64,
    pub base_chance: i64,
    /// Chance removed for each lane the star already has.
    pub deduction_per_lane: i64,
    /// Lanes are considered to this many nearest stars.
    pub nearest_stars: i64,
}

/// `Distances`. Each is `None` where the data has -1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Distances {
    pub max_from_arm: Option<i64>,
    pub bulge_radius: Option<i64>,
    pub sprinkle_radius: Option<i64>,
    pub min_star_separation: Option<i64>,
    pub min_lane_separation: Option<i64>,
}

/// `OffRoad_Lanes`: off-lane travel links by range. Counts add to the
/// star's normal lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffroadLanes {
    pub short_distance: i64,
    pub medium_distance: i64,
    pub long_distance: i64,
    pub short_max_per_star: i64,
    pub medium_max_per_star: i64,
    pub long_max_per_star: i64,
}

/// `Some` unless every value is -1.
fn unless_unset<const N: usize, T>(v: [i64; N], f: impl FnOnce([i64; N]) -> T) -> Option<T> {
    v.iter().any(|&x| x != -1).then(|| f(v))
}

pub fn load(set: &RuleSet) -> Result<Vec<GalaxyConfiguration>> {
    let cx = Ctx::new(set, FILE, TABLE)?;
    cx.table
        .rows
        .iter()
        .map(|row| {
            let stars = unless_unset(cx.ints::<3>(row, "Num_Stars")?, |[t, a, b]| StarCounts {
                total: t,
                arm_percent: a,
                bulge_percent: b,
            });
            let arms = unless_unset(cx.ints::<6>(row, "Arm_Descript")?, |v| ArmLayout {
                arms: v[0],
                segments: v[1],
                segment_length: v[2],
                segment_rotation: v[3],
                segment_length_increment: v[4],
                segment_rotation_decrement: v[5],
            });
            let lanes = unless_unset(cx.ints::<2>(row, "Starlane_Descript")?, |[m, d]| {
                LaneLimits {
                    max_lanes_per_star: m,
                    max_distance: d,
                }
            });
            let lane_chance = unless_unset(cx.ints::<4>(row, "Chance_Descript")?, |v| LaneChance {
                die_size: v[0],
                base_chance: v[1],
                deduction_per_lane: v[2],
                nearest_stars: v[3],
            });
            let d = cx.ints::<5>(row, "Distances")?;
            let distances = Distances {
                max_from_arm: opt(d[0]),
                bulge_radius: opt(d[1]),
                sprinkle_radius: opt(d[2]),
                min_star_separation: opt(d[3]),
                min_lane_separation: opt(d[4]),
            };
            let offroad = unless_unset(cx.ints::<6>(row, "OffRoad_Lanes")?, |v| OffroadLanes {
                short_distance: v[0],
                medium_distance: v[1],
                long_distance: v[2],
                short_max_per_star: v[3],
                medium_max_per_star: v[4],
                long_max_per_star: v[5],
            });
            let specials = cx
                .table
                .require_cell(FILE, row, "Specials")?
                .as_i64_list()
                .unwrap_or_default();
            let zoom = cx.f64(row, "Init_Zoom")?;
            Ok(GalaxyConfiguration {
                name: row.key.clone(),
                key: cx.str(row, "Key")?.to_owned(),
                menu: match cx.i64(row, "UI_Menu")? {
                    0 => GalaxyMenu::Shape,
                    1 => GalaxyMenu::StarLanes,
                    n => GalaxyMenu::Other(n),
                },
                stars,
                arms,
                lanes,
                lane_chance,
                distances,
                specials,
                initial_zoom: (zoom >= 0.0).then_some(zoom),
                string_tag: cx.str(row, "String_Tag")?.to_owned(),
                offroad,
            })
        })
        .collect()
}
