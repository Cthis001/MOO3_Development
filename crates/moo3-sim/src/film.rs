//! A space battle as it went, kept so a player can watch it: where each
//! task force and planet was five times a second, and who fired at whom.
//! Keeping it changes nothing in the battle.

use crate::battle_map::{Map, Point};
use crate::battle_orders::Party;
use moo3_core::EmpireId;

/// Hundredths of a second between two of a film's frames.
pub const FRAME: i64 = 20;

/// What a shot's hits did, as the original's result bits: a shield took
/// some, armor blocked, the hull was hit, the target was destroyed.
pub mod struck {
    pub const SHIELD: u8 = 2;
    pub const ARMOR: u8 = 4;
    pub const HULL: u8 = 8;
    pub const DESTROYED: u8 = 0x10;

    /// The bits of one hit.
    pub fn of(r: &crate::combat::HitResult) -> u8 {
        let mut b = 0;
        if r.shielded.is_some() {
            b |= SHIELD;
        }
        if r.armored.is_some() {
            b |= ARMOR;
        }
        if r.hull > moo3_core::Fixed::ZERO {
            b |= HULL;
        }
        if r.destroyed {
            b |= DESTROYED;
        }
        b
    }
}

/// A ship, a planet or a launched fighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub side: u8,
    /// Which of the frame's places it is at.
    pub piece: usize,
    /// What it takes its orders with.
    pub party: Party,
    pub kind: ActorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    /// Of one of its owner's designs, in its task force's core (0),
    /// escorts (1) or pickets (2).
    Ship {
        owner: EmpireId,
        design: u16,
        ring: u8,
    },
    /// By its place in the system's list.
    Planet { owner: EmpireId, index: usize },
    /// Launched at this time from a ship or planet.
    Fighter { from: usize, at: i64 },
}

/// Where a task force or planet is in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub at: Point,
    /// In 8192nds of a circle: 0 is +y, turning toward -x.
    pub heading: i64,
    /// The hull points it has left, in thousandths of what it came with.
    pub health: u16,
}

/// Something that happened. The numbers are actors'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Happening {
    /// A weapon of `visual` look (its `Visual` number) fired, and what its
    /// hits did, as the original's result bits ([`struck`]).
    Shot {
        from: usize,
        to: usize,
        visual: u16,
        struck: u8,
    },
    /// A shot at missiles on their way.
    Intercept {
        from: usize,
    },
    /// A launch of missiles that land at `lands` unless shot down.
    Missiles {
        from: usize,
        to: usize,
        lands: i64,
    },
    Lost {
        who: usize,
    },
    /// Got away.
    Away {
        who: usize,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Film {
    pub actors: Vec<Actor>,
    /// By [`FRAME`], each piece of the map in order.
    pub frames: Vec<Vec<Spot>>,
    /// In the order they happened, with the time of each in hundredths of
    /// a second.
    pub events: Vec<(i64, Happening)>,
    /// When it was over.
    pub length: i64,
}

impl Film {
    pub(crate) fn note(&mut self, t: i64, what: Happening) {
        if self.events.last() != Some(&(t, what)) {
            self.events.push((t, what));
        }
    }

    /// Is it time for another frame by `t`? Then when.
    pub(crate) fn due(&self, t: i64) -> Option<i64> {
        let next = self.frames.len() as i64 * FRAME;
        (next <= t).then_some(next)
    }

    pub(crate) fn take(&mut self, map: &Map, health: &[u16]) {
        let spot = |(p, &health): (&crate::battle_map::Piece, &u16)| Spot {
            at: p.place(),
            heading: p.heading(),
            health,
        };
        self.frames
            .push(map.pieces.iter().zip(health).map(spot).collect());
    }
}
