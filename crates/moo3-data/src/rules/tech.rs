//! `TechTables.txt`: research schools, fields and applications (the
//! individual technologies).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5553e0: Reads the schools, fields, classes and applications.
// - 0x555690: Reads the schools, fields, classes and applications.
// - 0x556160: Reads the schools, fields, classes and applications.
// - 0x556a00: Reads the schools, fields, classes and applications.

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use crate::modifier::Modifier;

pub const FILE: &str = "TechTables";

#[derive(Debug, Clone, PartialEq)]
pub struct TechTree {
    pub schools: Vec<TechSchool>,
    pub fields: Vec<TechField>,
    pub applications: Vec<TechApplication>,
    /// `ApplicationsClasses`: the kinds of technology.
    pub classes: Vec<ApplicationClass>,
}

/// `ApplicationsClasses`: a kind of technology, such as `ShipHull`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationClass {
    pub type_id: String,
    /// `Pick_Limit`: how many a ship design may carry. 0 exactly one, 1 at
    /// most one, 2 any number, 3 any number but no two the same.
    pub pick_limit: i64,
}

impl TechTree {
    pub fn application(&self, type_id: &str) -> Option<&TechApplication> {
        self.applications.iter().find(|a| a.type_id == type_id)
    }

    pub fn class(&self, type_id: &str) -> Option<&ApplicationClass> {
        self.classes.iter().find(|c| c.type_id == type_id)
    }

    pub fn field(&self, type_id: &str) -> Option<&TechField> {
        self.fields.iter().find(|f| f.type_id == type_id)
    }
}

/// `TechSchools`: the six schools, e.g. Energy (`EN`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechSchool {
    pub name: String,
    /// String-table key.
    pub string_key: String,
    /// Two-letter id, e.g. `EN`.
    pub type_id: String,
}

/// `TechFields`: a field of study within a school.
#[derive(Debug, Clone, PartialEq)]
pub struct TechField {
    pub name: String,
    pub string_key: String,
    pub description_key: String,
    /// Short id used in requirements, e.g. `Const`.
    pub type_id: String,
    /// Two-letter id of the school.
    pub school: String,
    pub research_cost_multiplier: f64,
    pub research_cost_exponent_base: f64,
    /// `Research_Cost_Multiplier` read the way the original reads it
    /// (field `+0x48`), for the level cost.
    pub cost_multiplier: Fixed,
    /// `Research_Cost_Exponent_Base` the same way (field `+0x50`).
    pub cost_base: Fixed,
    /// `IconName`: its picture in `Graphics/UI/Tech` (`TFConstr`).
    pub icon: String,
}

/// A requirement such as `Const_10`: field `Const` at level 10.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldLevel {
    pub field: String,
    pub level: u32,
}

/// `TechApplications`: one technology.
#[derive(Debug, Clone, PartialEq)]
pub struct TechApplication {
    pub name: String,
    /// `kUnicode`: its `TA…` code (`TAArmr01`), which designs name it by.
    pub string_key: String,
    /// `kUnicodD`: its `TB…` code.
    pub description_key: String,
    /// Unique 8-character id, e.g. `ArmTitan`.
    pub type_id: String,
    /// `Type_ID` of its row in `ApplicationsClasses`.
    pub class: String,
    pub sort_tags: Vec<String>,
    /// Field levels that unlock it.
    pub requires: Vec<FieldLevel>,
    /// Empire-wide effects once known.
    pub global_modifiers: Vec<Modifier>,
    /// The item's own values (cost, armour, damage ...) and requirements.
    pub values: Vec<Modifier>,
    /// `IconName`: its picture in `Graphics/UI/Tech` (`TFConstr`,
    /// `Mining`); `<name>_SM` is the small one.
    pub icon: String,
}

pub fn load(set: &RuleSet) -> Result<TechTree> {
    let cx = Ctx::new(set, FILE, "TechSchools")?;
    let schools = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(TechSchool {
                name: row.key.clone(),
                string_key: cx.str(row, "kUnicode")?.to_owned(),
                type_id: cx.str(row, "Type_ID")?.to_owned(),
            })
        })
        .collect::<Result<_>>()?;

    let cx = Ctx::new(set, FILE, "TechFields")?;
    let fields = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(TechField {
                name: row.key.clone(),
                string_key: cx.str(row, "kUnicode")?.to_owned(),
                description_key: cx.str(row, "kUnicodD")?.to_owned(),
                type_id: cx.str(row, "Type_ID")?.to_owned(),
                school: cx.str(row, "School_Catagories")?.to_owned(),
                research_cost_multiplier: cx.f64(row, "Research_Cost_Multiplier")?,
                research_cost_exponent_base: cx.f64(row, "Research_Cost_Exponent_Base")?,
                cost_multiplier: fixed(&cx, row, "Research_Cost_Multiplier")?,
                cost_base: fixed(&cx, row, "Research_Cost_Exponent_Base")?,
                icon: cx.str_or_empty(row, "IconName").to_owned(),
            })
        })
        .collect::<Result<_>>()?;

    let cx = Ctx::new(set, FILE, "TechApplications")?;
    let mut applications: Vec<TechApplication> = Vec::with_capacity(cx.table.rows.len());
    for row in &cx.table.rows {
        let type_id = cx.str(row, "Type_ID")?.to_owned();
        // The original refused duplicate Type_IDs; so do we.
        if applications.iter().any(|a| a.type_id == type_id) {
            return Err(DataError::rules(
                FILE,
                format!(
                    "TechApplications line {}: duplicate Type_ID {type_id:?}",
                    row.line
                ),
            ));
        }
        let requires = crate::sheet::Cell(cx.str_or_empty(row, "Field_Dependencies"))
            .as_words()
            .into_iter()
            .map(|w| {
                w.rsplit_once('_')
                    .and_then(|(f, l)| {
                        Some(FieldLevel {
                            field: f.to_owned(),
                            level: l.parse().ok()?,
                        })
                    })
                    .ok_or_else(|| {
                        DataError::rules(
                            FILE,
                            format!("TechApplications line {}: bad field level {w:?}", row.line),
                        )
                    })
            })
            .collect::<Result<_>>()?;
        applications.push(TechApplication {
            name: row.key.clone(),
            string_key: cx.str_or_empty(row, "kUnicode").to_owned(),
            description_key: cx.str_or_empty(row, "kUnicodD").to_owned(),
            class: cx.str_or_empty(row, "Application_Class").to_owned(),
            sort_tags: crate::sheet::Cell(cx.str_or_empty(row, "Sort_Tag"))
                .as_words()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            requires,
            global_modifiers: cx.modifiers(row, "Global_Tags")?,
            values: cx.modifiers(row, "Tag_Values")?,
            icon: cx.str_or_empty(row, "IconName").to_owned(),
            type_id,
        });
    }

    let cx = Ctx::new(set, FILE, "ApplicationsClasses")?;
    let classes = cx
        .table
        .rows
        .iter()
        .map(|row| {
            Ok(ApplicationClass {
                type_id: cx.str(row, "Type_ID")?.to_owned(),
                pick_limit: cx.i64(row, "Pick_Limit")?,
            })
        })
        .collect::<Result<_>>()?;

    Ok(TechTree {
        schools,
        fields,
        applications,
        classes,
    })
}

/// A decimal cell read like the original's parser (`0x6f3da0`).
fn fixed(cx: &Ctx<'_>, row: &crate::sheet::Row, column: &str) -> Result<Fixed> {
    let s = cx.str(row, column)?;
    Fixed::parse_decimal(s).ok_or_else(|| {
        DataError::rules(
            FILE,
            format!(
                "table {}, row {:?} (line {}), column {column}: expected a number, got {s:?}",
                cx.table.name, row.key, row.line
            ),
        )
    })
}
