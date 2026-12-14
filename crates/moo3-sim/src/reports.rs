//! Situation reports (sitreps): what the turn tells each empire.
//!
//! The original posts a report (`0x587b30`, with the args built by
//! `0x587170` for a planet and `0x587410` for a technology) only when the
//! empire is the local player; the port raises it for every empire, so
//! each client keeps its own. A report names its `ReportType` row
//! (`moo3_data::rules::sitrep`) and fills the text's `%Value1%`,
//! `%Value2%`, `%subject%`, `%race1%` and `%race2%`; the frontend turns
//! the values into names and picks one of the row's three texts.
//!
//! Reports are not part of the game's state hash: they are what the turn
//! said, handed out in [`crate::TurnReport::reports`].

use crate::modifiers::Tag;
use moo3_core::{EmpireId, StarId};

/// A value a report's text shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A planet, by its star and orbit (`0x587170`: a link to it).
    Planet { star: StarId, orbit: u8 },
    /// A star system.
    Star(StarId),
    /// An empire, by name.
    Empire(EmpireId),
    /// A string id from the string tables, such as a special's name.
    String(Tag),
    /// A technology, by its application id (`0x587410`: a link to it).
    Tech(String),
    /// A species, by its family number (its race name).
    Species(i64),
    /// A number.
    Number(i64),
}

/// One report for one empire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Who is told.
    pub empire: EmpireId,
    /// The `ReportType` row, such as `SpecialDiscovered`.
    pub kind: String,
    pub value1: Option<Value>,
    pub value2: Option<Value>,
    pub subject: Option<Value>,
    pub race1: Option<EmpireId>,
    pub race2: Option<EmpireId>,
}

impl Report {
    pub fn new(empire: EmpireId, kind: impl Into<String>) -> Self {
        Self {
            empire,
            kind: kind.into(),
            value1: None,
            value2: None,
            subject: None,
            race1: None,
            race2: None,
        }
    }

    pub fn value1(mut self, v: Value) -> Self {
        self.value1 = Some(v);
        self
    }

    pub fn value2(mut self, v: Value) -> Self {
        self.value2 = Some(v);
        self
    }

    pub fn subject(mut self, v: Value) -> Self {
        self.subject = Some(v);
        self
    }

    pub fn races(mut self, race1: EmpireId, race2: EmpireId) -> Self {
        self.race1 = Some(race1);
        self.race2 = Some(race2);
        self
    }
}

/// The report kinds the port raises so far.
pub mod kind {
    /// A special found (`tSpecialImp` slots 2 and 3): value 1 the planet,
    /// value 2 the special's name.
    pub const SPECIAL_DISCOVERED: &str = "SpecialDiscovered";
    /// Natives found in a splinter colony (`0x6c57e0`): value 1 their
    /// species, value 2 the planet.
    pub const SPLINTER_COLONY: &str = "SPLINCOL";
    /// A planet lost for want of people (`0x69c8b0`): value 1 the planet.
    pub const LOST_PLANET_POP_DOWN: &str = "LostPlanetPopDown";
    /// A planet the empire's people settled became its colony
    /// (`0x69c8b0`): value 1 the planet.
    pub const NEW_COLONY: &str = "NewColony";
}
