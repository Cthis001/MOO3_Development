//! What a person tells their task forces to do in a space battle.
//!
//! The original runs a battle live and takes the orders as they come. Here
//! a battle is worked out in one go, so each order carries the moment of
//! the battle it is given at, and goes in with the turn's other commands.
//! Working the battle out again with one more order changes nothing
//! before that order's moment. See "Orders in a battle" in
//! docs/reverse-engineering/combat-and-columns.md.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x49a520: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x542090: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x544c90: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x545b00: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x546150: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x546d60: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x54a7d0: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.
// - 0x54c1f0: A task force's order given to its ships: move, retreat, fire, or cleared for a new
//   one.

use moo3_core::{EmpireId, ShipId, StableHash, StarId, StateHasher, TaskForceId};

use crate::battle_map::Point;

/// What moves or is fired at as one in a battle.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Party {
    TaskForce(TaskForceId),
    /// A ship in no task force.
    Ship(ShipId),
    /// By its place in the system's list.
    Planet(u8),
}

/// The command panel's orders (`0x4d7960`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    /// Go there (`0x535820`).
    Move(Point),
    /// Go between there and here until told otherwise.
    Patrol(Point),
    /// Go after that enemy (`0x534b50`).
    Attack(Party),
    /// Stop (`0x5360f0`).
    Halt,
    /// Get away (`0x5364e0`). Only a task force can, and it cannot be
    /// called back.
    Retreat,
}

/// An order given in the battle at `star`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Given {
    pub by: EmpireId,
    pub star: StarId,
    /// Whom the battle is against ([`Part::against`]): a star can have more
    /// than one in a turn, and the original's orders go to the battle that is
    /// open. Every one of theirs there when not known.
    pub against: Option<EmpireId>,
    /// In hundredths of a second from the battle's start.
    pub at: i64,
    pub who: Party,
    pub order: Order,
}

/// The orders people gave in the turn's battles. A side nobody controls
/// ([`Part`]) is the computer's to fight, and there a task force with no
/// order goes on as the computer has it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BattleOrders {
    pub given: Vec<Given>,
    /// The missions people chose in the combat scheduler.
    pub missions: Vec<Chosen>,
    /// The planets they chose to assault.
    pub aims: Vec<Aim>,
    /// How people take part in the battles they did not cede.
    pub parts: Vec<Part>,
}

/// A person watches or controls the battle at `star` against `against`
/// (the scheduler's participation, `tCombatSchedulerActions` kind 2). Either
/// way it runs to the whole combat timer (`0x467cf9`). A side a person
/// controls holds where it is until it is told otherwise, and does not
/// retreat of itself (`0x5434e0`, `0x544340`). A battle ceded has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Part {
    pub by: EmpireId,
    pub star: StarId,
    pub against: EmpireId,
    pub control: bool,
    /// From when, in hundredths of a second: 0 from the start.
    pub at: i64,
}

/// A person's mission for their side of the battle at `star` against
/// `against` (the combat scheduler's action, `tCombatSchedulerActions`
/// kind 3). See [`crate::battle_missions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chosen {
    pub by: EmpireId,
    pub star: StarId,
    pub against: EmpireId,
    pub mission: u8,
}

/// The planet at `orbit` is what `by`'s side goes for in the battle at `star`
/// against `against`, when its mission is Assault Planet and the planet is the
/// other side's (`tCombatSchedulerActions` kind 4, sent by `0x48fb00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Aim {
    pub by: EmpireId,
    pub star: StarId,
    pub against: EmpireId,
    pub orbit: u8,
}

impl StableHash for BattleOrders {
    /// Nothing while there are none, which is whenever no turn is running.
    fn stable_hash(&self, h: &mut StateHasher) {
        for g in &self.given {
            h.u32(g.by.0);
            h.u32(g.star.0);
            h.i64(g.at);
            h.bytes(format!("{:?}{:?}", g.who, g.order).as_bytes());
        }
        for m in &self.missions {
            h.u32(m.by.0);
            h.u32(m.star.0);
            h.u32(m.against.0);
            h.u8(m.mission);
        }
        for a in &self.aims {
            h.u32(a.by.0);
            h.u32(a.star.0);
            h.u32(a.against.0);
            h.u8(a.orbit);
        }
        for p in &self.parts {
            h.u32(p.by.0);
            h.u32(p.star.0);
            h.u32(p.against.0);
            h.u8(u8::from(p.control));
            h.i64(p.at);
        }
    }
}

/// An order for a piece of the battle's map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Move(Point),
    Patrol(Point),
    Attack(usize),
    Halt,
    Retreat,
}

/// The pieces of a battle that a person tells what to do, and what.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lead {
    /// By piece of the map.
    pub pieces: Vec<usize>,
    /// When, to which piece, and what, the earliest first.
    pub tasks: Vec<(i64, usize, Task)>,
    /// From when each side is a person's to lead ([`Part`]).
    pub held: [Option<i64>; 2],
}
