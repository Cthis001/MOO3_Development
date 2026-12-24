//! `Modifiers.txt`, table `Modifier Scale`: which way each modifier tag is
//! better. When an `=` modifier meets one of the same tag (a technology's
//! effect, `0x55ec90`), the better value is kept: the higher one, unless
//! the tag's `UpOrDown` is not `+` (`0x418f90`). `Scale Factor` tells the
//! planet governor how much one point of the modifier is worth
//! (`0x418ab0`). The last five columns are what the governor's goals start
//! at, by the empire's war footing (`0x643af0`). `Base Priority` is not read
//! by the port.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x419030: Reads the diplomacy modifier scale.

use std::collections::{BTreeMap, BTreeSet};

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const FILE: &str = "Modifiers";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModifierScale {
    /// Tags whose `UpOrDown` is `-` (lower is better) or `!` (information
    /// only), which the original also treats as lower is better. A tag not
    /// in the table counts as higher is better.
    pub lower_better: BTreeSet<String>,
    /// Each tag's `UpOrDown` sign (`+`, `-` or `!`) and `Scale Factor`.
    pub scales: BTreeMap<String, (char, Fixed)>,
    /// Each tag's priority by war footing, `Peace and Prosperity` to `Holy
    /// War`, for the tags whose sign is not `!`.
    pub priorities: BTreeMap<String, [i64; 5]>,
}

const FOOTINGS: [&str; 5] = [
    "Peace and Prosperity",
    "Peace Through Strength",
    "Limited War",
    "Total War",
    "Holy War",
];

impl ModifierScale {
    pub fn higher_is_better(&self, tag: &str) -> bool {
        !self.lower_better.contains(tag.trim())
    }

    /// The tag's sign and scale factor, if the table lists it.
    pub fn scale(&self, tag: &str) -> Option<(char, Fixed)> {
        self.scales.get(tag.trim()).copied()
    }
}

pub fn load(set: &RuleSet) -> Result<ModifierScale> {
    if set.sheet(FILE).is_none() {
        return Ok(ModifierScale::default());
    }
    let cx = Ctx::new(set, FILE, "Modifier Scale")?;
    let mut lower_better = BTreeSet::new();
    let mut scales = BTreeMap::new();
    let mut priorities = BTreeMap::new();
    for row in &cx.table.rows {
        let sign = cx.str(row, "UpOrDown")?.trim();
        if sign != "+" {
            lower_better.insert(row.key.trim().to_owned());
        }
        if !sign.starts_with('!') {
            let of = |c: &str| cx.str_or_empty(row, c).trim().parse().unwrap_or(0);
            priorities.insert(row.key.trim().to_owned(), FOOTINGS.map(of));
        }
        let factor = Fixed::parse_decimal(cx.str_or_empty(row, "Scale Factor").trim())
            .unwrap_or(Fixed::ZERO);
        scales.insert(
            row.key.trim().to_owned(),
            (sign.chars().next().unwrap_or('+'), factor),
        );
    }
    Ok(ModifierScale {
        lower_better,
        scales,
        priorities,
    })
}
