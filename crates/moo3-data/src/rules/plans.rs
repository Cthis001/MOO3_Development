//! `DevelopmentPlans.txt` (loaded by `0x6707d0`): the development plans a
//! player can give each planet classification, and the weight of each of
//! a classification's three plan slots.
//!
//! The file's third table, `EmphasisLevel`, is loaded too but nothing in
//! the turn reads it, so it is not typed here.

use moo3_core::Fixed;

use super::RuleSet;

pub const FILE: &str = "DevelopmentPlans";

/// One plan (`DevelopmentPlans`, keyed by `Type_ID` such as `PlanMine`):
/// the goals it adds to, and by how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevelopmentPlan {
    pub id: String,
    /// `kUnicode`: the key of the plan's name in the display strings
    /// (`TADPMine`).
    pub name: String,
    /// `Modifiers_Affected`: each goal's tag and value, in the file's
    /// order. The operator is not read: every value is added.
    pub goals: Vec<(String, Fixed)>,
}

/// The plans and the weights of the three slots.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DevelopmentPlans {
    pub plans: Vec<DevelopmentPlan>,
    /// `PlanGravities`: primary, secondary and tertiary (1, 0.7, 0.3).
    pub weights: [Fixed; 3],
}

impl DevelopmentPlans {
    /// The plan with this `Type_ID`.
    pub fn plan(&self, id: &str) -> Option<&DevelopmentPlan> {
        self.plans.iter().find(|p| p.id == id)
    }
}

/// The plans, or none when the rules have no such file.
pub fn load(set: &RuleSet) -> DevelopmentPlans {
    let Some(sheet) = set.sheet(FILE) else {
        return DevelopmentPlans::default();
    };
    let mut out = DevelopmentPlans::default();
    if let Some(t) = sheet.table("DevelopmentPlans") {
        let (id, mods) = (t.column("Type_ID"), t.column("Modifiers_Affected"));
        let name = t.column("kUnicode");
        for row in &t.rows {
            let cell = |c: Option<usize>| {
                c.and_then(|i| row.cell(i))
                    .map_or(String::new(), |c| c.as_str().to_owned())
            };
            let id = cell(id);
            if id.is_empty() {
                continue;
            }
            let goals = cell(mods)
                .split(',')
                .filter_map(|item| {
                    let item = item.trim();
                    let at = item.find(|c: char| "+-*/=<>!".contains(c))?;
                    let tag = item[..at].trim();
                    let value = item[at..].trim_start_matches(|c: char| "+-*/=<>!".contains(c));
                    let value = Fixed::parse_decimal(value.trim())?;
                    (!tag.is_empty()).then(|| (tag.to_owned(), value))
                })
                .collect();
            let name = cell(name);
            out.plans.push(DevelopmentPlan { id, name, goals });
        }
    }
    if let Some(row) = sheet.table("PlanGravities").and_then(|t| t.rows.first()) {
        for (i, w) in out.weights.iter_mut().enumerate() {
            *w = row
                .cells
                .get(i)
                .and_then(|c| Fixed::parse_decimal(c.trim()))
                .unwrap_or(Fixed::ZERO);
        }
    }
    out
}
