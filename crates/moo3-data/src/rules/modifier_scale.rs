//! `Modifiers.txt`, table `Modifier Scale`: which way each modifier tag is
//! better. When an `=` modifier meets one of the same tag (a technology's
//! effect, `0x55ec90`), the better value is kept: the higher one, unless
//! the tag's `UpOrDown` is not `+` (`0x418f90`). The other columns are for
//! the AI.

use std::collections::BTreeSet;

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const FILE: &str = "Modifiers";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModifierScale {
    /// Tags whose `UpOrDown` is `-` (lower is better) or `!` (information
    /// only), which the original also treats as lower is better. A tag not
    /// in the table counts as higher is better.
    pub lower_better: BTreeSet<String>,
}

impl ModifierScale {
    pub fn higher_is_better(&self, tag: &str) -> bool {
        !self.lower_better.contains(tag.trim())
    }
}

pub fn load(set: &RuleSet) -> Result<ModifierScale> {
    if set.sheet(FILE).is_none() {
        return Ok(ModifierScale::default());
    }
    let cx = Ctx::new(set, FILE, "Modifier Scale")?;
    let mut lower_better = BTreeSet::new();
    for row in &cx.table.rows {
        if cx.str(row, "UpOrDown")?.trim() != "+" {
            lower_better.insert(row.key.trim().to_owned());
        }
    }
    Ok(ModifierScale { lower_better })
}
