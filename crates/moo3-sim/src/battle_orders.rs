//! What a person tells their task forces to do in a space battle.
//!
//! The original runs a battle live and takes the orders as they come. Here
//! a battle is worked out in one go, so each order carries the moment of
//! the battle it is given at, and goes in with the turn's other commands.
//! Working the battle out again with one more order changes nothing
//! before that order's moment. See "Orders in a battle" in
//! docs/reverse-engineering/combat-and-columns.md.

use moo3_core::{EmpireId, ShipId, StableHash, StarId, StateHasher, TaskForceId};

use crate::battle_map::Point;

/// What moves or is fired at as one in a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Party {
    TaskForce(TaskForceId),
    /// A ship in no task force.
    Ship(ShipId),
    /// By its place in the system's list.
    Planet(u8),
}

/// The command panel's orders (`0x4d7960`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given {
    pub by: EmpireId,
    pub star: StarId,
    /// In hundredths of a second from the battle's start.
    pub at: i64,
    pub who: Party,
    pub order: Order,
}

/// The orders people gave in the turn's battles. A battle is the
/// computer's to fight until someone gives an order in it, and a task force
/// with no order goes on as the computer has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattleOrders {
    pub given: Vec<Given>,
    /// The missions people chose in the combat scheduler.
    pub missions: Vec<Chosen>,
}

/// A person's mission for their side of the battle at `star` against
/// `against` (the combat scheduler's action, `tCombatSchedulerActions`
/// kind 3). See [`crate::battle_missions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    pub by: EmpireId,
    pub star: StarId,
    pub against: EmpireId,
    pub mission: u8,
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
}
