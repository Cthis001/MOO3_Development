//! A space battle as it went, kept so a player can watch it: where each
//! task force and planet was five times a second, and who fired at whom.
//! Keeping it changes nothing in the battle.

use crate::battle_map::{Map, Point};
use crate::battle_orders::Party;
use moo3_core::{EmpireId, Fixed};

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
    /// Whether the enemy has it detected.
    pub seen: bool,
}

/// Missiles or fighters the enemy does not see for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unseen {
    /// Missiles, or else fighters.
    pub missiles: bool,
    /// The piece they were launched from, and when.
    pub piece: usize,
    pub launched: i64,
    pub from: i64,
    /// `i64::MAX` when they are never seen again.
    pub until: i64,
}

/// The part of a ship a number is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Shield,
    Armor,
    Hull,
}

/// A volley's damage, by the part that took it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Taken {
    shield: Fixed,
    armor: Fixed,
    hull: Fixed,
}

impl Taken {
    pub(crate) fn add(&mut self, r: &crate::combat::HitResult) {
        self.shield += r.shielded.unwrap_or(Fixed::ZERO);
        self.armor += r.armored.unwrap_or(Fixed::ZERO);
        self.hull += r.hull;
    }

    /// The number shown: only one, and only above a point.
    pub(crate) fn hurt(&self, who: usize) -> Option<Happening> {
        let parts = [
            (Part::Hull, self.hull),
            (Part::Armor, self.armor),
            (Part::Shield, self.shield),
        ];
        let one = Fixed::from_int(1);
        let (from, by) = parts.into_iter().find(|p| p.1 > one)?;
        let by = u32::try_from(by.round()).unwrap_or(u32::MAX);
        Some(Happening::Hurt { who, from, by })
    }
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
    /// A missile launched by `from` went off at `to`, and what its hits
    /// did ([`struck`]).
    Burst {
        from: usize,
        to: usize,
        struck: u8,
    },
    /// What a volley's hits took from a ship or planet, in points: from
    /// its hull if it reached that, else its armor, else its shield, as
    /// the original's numbers over a battle have it (`0x470a30`).
    Hurt {
        who: usize,
        from: Part,
        by: u32,
    },
    Lost {
        who: usize,
    },
    /// Got away.
    Away {
        who: usize,
    },
}

/// A planet or moon the battle is at. It stays where it is and may have no
/// part in the fighting (`0x46b480`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Globe {
    pub at: Point,
    /// The planet's holder, for its moons too.
    pub owner: Option<EmpireId>,
    /// By its place in the system's list.
    pub planet: usize,
    /// By its place in the planet's list, for a moon.
    pub moon: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Film {
    pub actors: Vec<Actor>,
    /// The planet it is at, first, and that one's moons.
    pub globes: Vec<Globe>,
    /// By [`FRAME`], each piece of the map in order.
    pub frames: Vec<Vec<Spot>>,
    /// In the order they happened, with the time of each in hundredths of
    /// a second.
    pub events: Vec<(i64, Happening)>,
    /// What was launched and is not seen, and when.
    pub unseen: Vec<Unseen>,
    /// When it was over.
    pub length: i64,
}

impl Film {
    pub(crate) fn note(&mut self, t: i64, what: Happening) {
        if self.events.last() != Some(&(t, what)) {
            self.events.push((t, what));
        }
    }

    /// Note a number: two alike at one moment are two numbers.
    pub(crate) fn hurt(&mut self, t: i64, what: Option<Happening>) {
        self.events.extend(what.map(|w| (t, w)));
    }

    /// Is it time for another frame by `t`? Then when.
    pub(crate) fn due(&self, t: i64) -> Option<i64> {
        let next = self.frames.len() as i64 * FRAME;
        (next <= t).then_some(next)
    }

    /// Another frame; `seen` is whether a piece's enemy sees it.
    pub(crate) fn take(&mut self, map: &Map, health: &[u16], seen: impl Fn(usize) -> bool) {
        let spot = |(i, (p, &health)): (usize, (&crate::battle_map::Piece, &u16))| Spot {
            at: p.place(),
            heading: p.heading(),
            health,
            seen: seen(i),
        };
        let pieces = map.pieces.iter().zip(health).enumerate();
        self.frames.push(pieces.map(spot).collect());
    }

    /// Missiles or fighters launched from a piece are lost to the enemy's
    /// sight at `t`, or found again.
    pub(crate) fn sight(
        &mut self,
        (missiles, piece, launched): (bool, usize, i64),
        t: i64,
        seen: bool,
    ) {
        if !seen {
            self.unseen.push(Unseen {
                missiles,
                piece,
                launched,
                from: t,
                until: i64::MAX,
            });
            return;
        }
        let key = (missiles, piece, launched);
        let mut last = self.unseen.iter_mut().rev();
        if let Some(u) = last.find(|u| (u.missiles, u.piece, u.launched) == key) {
            u.until = t;
        }
    }
}
