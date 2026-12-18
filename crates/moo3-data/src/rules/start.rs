//! `SystemEvalModifiers.txt`, table `HomeworldSelection`: how the original
//! picks empires' starting stars (`0x404230` loads it, `0x405260` uses it);
//! see `docs/reverse-engineering/galaxy-generation.md` ("Starting
//! positions").

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};

pub const FILE: &str = "SystemEvalModifiers";
pub const TABLE: &str = "HomeworldSelection";
pub const IDEAL_TABLE: &str = "IdealValues";
/// The data column `0x404230` reads the homeworld threshold from.
const IDEAL_COLUMN: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeworldSelection {
    /// Smallest planet size (1 to 12) a homeworld may have.
    pub min_homeworld_size: i64,
    /// Starting stars must be at least this many lane jumps apart; the
    /// original lowers it, up to three times, when stars run short.
    pub min_separation: i64,
    /// A starting star needs at least this many lanes.
    pub min_star_lanes: i64,
    /// This many of the outermost candidates are left unused when there
    /// are enough to spare.
    pub cluster_mod: i64,
    /// Table `IdealValues`, its fifth data column (the second
    /// `MinIdealPlanetVal`), rows by file position (`0x9577c8`): a planet
    /// must be worth more than this to be a homeworld site for the species
    /// at that position (`0x405ff0`). 0 where the table has no value.
    pub ideal_planet: [i64; 8],
}

impl Default for HomeworldSelection {
    /// The original's values when the table is missing or unset.
    fn default() -> Self {
        Self {
            min_homeworld_size: 5,
            min_separation: 0,
            min_star_lanes: 1,
            cluster_mod: 0,
            ideal_planet: [0; 8],
        }
    }
}

pub fn load(set: &RuleSet) -> Result<HomeworldSelection> {
    let cx = Ctx::new(set, FILE, TABLE)?;
    let get = |key: &str| -> Result<i64> {
        let row = cx
            .table
            .row(key)
            .ok_or_else(|| DataError::rules(FILE, format!("table {TABLE}: no row {key:?}")))?;
        cx.i64(row, "Value")
    };
    let mut s = HomeworldSelection {
        min_homeworld_size: get("MinHomeworldSize")?,
        min_separation: get("MinHomeworldSeparation")?,
        min_star_lanes: get("MinStarLanes")?,
        cluster_mod: get("ClusterMod")?,
        ideal_planet: [0; 8],
    };
    // `IdealValues`, by position, column 4; a missing cell leaves the
    // value as it was.
    if let Some(t) = set.require(FILE)?.table(IDEAL_TABLE) {
        for (slot, row) in s.ideal_planet.iter_mut().zip(&t.rows) {
            if let Some(v) = row.cell(IDEAL_COLUMN).and_then(|c| c.as_i64()) {
                *slot = v;
            }
        }
    }
    // The original's own fixes for bad values.
    if s.min_homeworld_size < 2 {
        s.min_homeworld_size = 5;
    }
    if s.min_star_lanes < 1 {
        s.min_star_lanes = 1;
    }
    Ok(s)
}
