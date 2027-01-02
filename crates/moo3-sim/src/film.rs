//! A space battle as it went, kept so a player can watch it: where each
//! task force and planet was five times a second, and who fired at whom.
//! Keeping it changes nothing in the battle.

use crate::battle_map::{Map, Point};
use crate::battle_orders::Party;
use moo3_core::{EmpireId, Fixed};

/// Hundredths of a second between two of a film's frames.
pub const FRAME: i64 = 20;

/// What a shot did, as the original's result bits: it missed, a shield took
/// some, armor blocked, the hull was hit, the target was destroyed and it
/// was a ship or fighter. A hit on what an earlier shot of the volley ended
/// has none of them.
pub mod struck {
    pub const MISS: u8 = 1;
    pub const SHIELD: u8 = 2;
    pub const ARMOR: u8 = 4;
    pub const HULL: u8 = 8;
    pub const DESTROYED: u8 = 0x10;
    pub const LAST: u8 = 0x20;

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
    /// Launched at this time from a ship or planet, as the first of its
    /// bay's or not: the original numbers those apart (`0x5238c0`).
    Fighter { from: usize, at: i64, first: bool },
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

/// A fighter makes for a piece of the map from a time on, until its next
/// flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flight {
    /// The actor that flies.
    pub who: usize,
    pub since: i64,
    pub to: usize,
}

/// Where the fighters that left a piece at one time are in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WingSpot {
    pub at: Point,
    /// As a [`Spot`]'s.
    pub heading: i64,
    /// Whether they are about a second from what they are after, where they
    /// open out.
    pub near: bool,
}

/// The way the fighters that left a piece at one time flew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub piece: usize,
    pub launched: i64,
    /// The first frame they are in.
    pub first: usize,
    pub spots: Vec<WingSpot>,
}

/// The part of a ship a number is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Shield,
    Armor,
    Hull,
}

/// What fires as one: the guns of a task force or planet, or else what it
/// launched at one time, missiles (`true`) or fighters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Guns,
    Launched(bool, i64),
}

/// What the volleys of one moment took, one sum for each that fires and
/// each task force or planet it hits: the original shows a number for the
/// whole of an attack and not one for every gun (`0x470a30`).
#[derive(Debug, Default)]
pub(crate) struct Tally(Vec<((usize, Source, usize), usize, Taken)>);

impl Tally {
    /// Actor `from`'s part of a volley took this from actor `to`. Nothing
    /// is shown for a fighter.
    pub(crate) fn add(
        &mut self,
        film: &Film,
        (from, source): (usize, Source),
        to: usize,
        by: Taken,
    ) {
        let (Some(a), Some(b)) = (film.actors.get(from), film.actors.get(to)) else {
            return;
        };
        if matches!(b.kind, ActorKind::Fighter { .. }) {
            return;
        }
        let key = (a.piece, source, b.piece);
        match self.0.iter_mut().find(|x| x.0 == key) {
            Some((_, _, sum)) => sum.join(&by),
            None => self.0.push((key, to, by)),
        }
    }

    /// Put the numbers in the film and start again.
    pub(crate) fn show(&mut self, film: &mut Film, t: i64) {
        for (_, who, taken) in self.0.drain(..) {
            film.events.extend(taken.hurt(who).map(|w| (t, w)));
        }
    }
}

/// What one weapon's shots of a moment did: how many missed, how many hits
/// did the same ([`struck`], halved), the most a hit could take and what
/// they took in all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Struck {
    pub by: u32,
    pub misses: u32,
    hits: [u32; 16],
    pub taken: Taken,
}

impl Struck {
    pub(crate) fn new(by: u32, misses: u32) -> Self {
        Struck {
            by,
            misses,
            ..Struck::default()
        }
    }

    pub(crate) fn add(&mut self, r: &crate::combat::HitResult) {
        self.hits[usize::from(struck::of(r) >> 1)] += 1;
        self.taken.add(r);
    }

    /// The bits of the shots that did the same, and how many did.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = (u8, u32)> + '_ {
        let hits = (0..16u8).map(|k| (k << 1, self.hits[usize::from(k)]));
        let missed = std::iter::once((struck::MISS, self.misses));
        missed.chain(hits).filter(|k| k.1 > 0)
    }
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

    fn join(&mut self, other: &Taken) {
        self.shield += other.shield;
        self.armor += other.armor;
        self.hull += other.hull;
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
    /// Shots of a weapon of `visual` look (its `Visual` number) that did
    /// the same, as the original's result bits ([`struck`]): `count` of
    /// them, each for at most `by` points. A weapon's hits and misses at
    /// one moment are one of these for each thing they did.
    Shot {
        from: usize,
        to: usize,
        visual: u16,
        struck: u8,
        by: u32,
        count: u32,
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
    /// What all the hits of a volley took from a task force or planet, in
    /// points: from its hulls if any reached one, else the armor, else the
    /// shields, as the original's numbers over a battle have it
    /// (`0x470a30`). `who` is the first one hit.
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

impl Happening {
    /// Shots as if there were `n` of them, and how many there are.
    fn counted(mut self, n: u32) -> Option<(Happening, u32)> {
        let Happening::Shot { count, .. } = &mut self else {
            return None;
        };
        let was = std::mem::replace(count, n);
        Some((self, was))
    }

    /// Shots and `more` that did the same, as one.
    fn joined(self, more: Happening) -> Option<Happening> {
        let ((a, x), (b, y)) = (self.counted(0)?, more.counted(0)?);
        let all = self.counted(x.saturating_add(y))?.0;
        (a == b).then_some(all)
    }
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

/// What the guns of a piece's ships were thought to do from a time on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    pub at: i64,
    pub piece: usize,
    /// A second, at [`crate::battle::ESTIMATE_DISTANCE`].
    pub damage: i64,
    /// The furthest any does damage.
    pub range: i64,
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
    /// Where fighters went, each one's in order.
    pub flights: Vec<Flight>,
    /// The ways they flew there, in battles that keep them.
    pub tracks: Vec<Track>,
    /// The missile, beam and fighter bases each planet had as it began, by
    /// its place in the system's list: a beaten one has none afterwards.
    pub bases: Vec<(usize, [i64; 3])>,
    /// The most missile volleys any ship of a piece had left, as it began
    /// and after each of the piece's launches (`+0xdc`, `0x46fe40`): when,
    /// the piece and how many.
    pub volleys: Vec<(i64, usize, u32)>,
    /// What each piece was thought to do (`+0xc8`, `+0xd0`), as it began
    /// (`0x46c410`) and each time that was worked out anew (`0x552b00`).
    pub estimates: Vec<Estimate>,
    /// When a side was seen to be gone, or the time was up (`+0x1a4`). It goes
    /// on until [`Film::length`]. None if it stopped as nobody could do harm.
    pub decided: Option<i64>,
    /// When it was over.
    pub length: i64,
}

impl Film {
    pub(crate) fn note(&mut self, t: i64, what: Happening) {
        if let Some((at, last)) = self.events.last_mut() {
            if let Some(more) = last.joined(what).filter(|_| *at == t) {
                *last = more;
                return;
            }
        }
        if self.events.last() != Some(&(t, what)) {
            self.events.push((t, what));
        }
    }

    /// How many volleys the ships and planets of these pieces have left at
    /// `t`. Actors after `ships` are what was launched since.
    pub(crate) fn racks(
        &mut self,
        t: i64,
        pieces: impl IntoIterator<Item = usize>,
        ships: &[crate::battle::CombatShip],
    ) {
        for piece in pieces {
            let its = self.actors.iter().zip(ships);
            let its = its.filter(|(a, s)| a.piece == piece && s.alive());
            let left = its.flat_map(|(_, s)| s.racks.iter().map(|r| r.ammo)).max();
            self.volleys.push((t, piece, left.unwrap_or(0)));
        }
    }

    /// Work out at `t` what a piece's `ships` would do ([`crate::battle::damage_of`]). A
    /// piece that would do nothing keeps the damage it had (bug 33), unless it is weighed
    /// `rightly`, as in a game of 1.3. The enemy `hides` from its guns
    /// ([`crate::battle::hiding`]).
    pub(crate) fn estimate<'a>(
        &mut self,
        t: i64,
        piece: usize,
        ships: impl Iterator<Item = &'a crate::battle::CombatShip>,
        (hides, rightly): (Fixed, bool),
    ) {
        let ships: Vec<_> = ships.filter(|s| s.present() && !s.fighter).collect();
        let sum = ships.iter().fold(Fixed::ZERO, |sum, s| {
            sum + crate::battle::damage_of(s, hides, t, rightly)
        });
        let guns = ships.iter().flat_map(|s| s.mounts.iter());
        let damage = match self.estimate_of(piece, t) {
            Some(last) if sum <= Fixed::ZERO && !rightly => last.damage,
            _ => sum.round(),
        };
        self.estimates.push(Estimate {
            at: t,
            piece,
            damage,
            range: crate::battle_map::longest_range(guns.map(|g| &g.weapon)),
        });
    }

    /// The last estimate of a piece by `t`.
    pub fn estimate_of(&self, piece: usize, t: i64) -> Option<Estimate> {
        let mut last = self.estimates.iter().rev();
        last.find(|e| e.piece == piece && e.at <= t).copied()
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

    /// Where a wing is in the frame just taken.
    pub(crate) fn fly(&mut self, (piece, launched): (usize, i64), spot: WingSpot) {
        let its = |w: &&mut Track| (w.piece, w.launched) == (piece, launched);
        match self.tracks.iter_mut().find(its) {
            Some(track) => track.spots.push(spot),
            None => self.tracks.push(Track {
                piece,
                launched,
                first: self.frames.len().saturating_sub(1),
                spots: vec![spot],
            }),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shots_that_did_the_same_are_counted() {
        let mut hit = Struck::new(5, 2);
        let r = |hull: i64, destroyed| crate::combat::HitResult {
            shielded: None,
            armored: None,
            hull: Fixed::from_int(hull),
            destroyed,
        };
        for r in [r(3, false), r(4, false), r(1, true)] {
            hit.add(&r);
        }
        let ended = struck::HULL | struck::DESTROYED;
        let kinds: Vec<_> = hit.kinds().collect();
        assert_eq!(kinds, [(struck::MISS, 2), (struck::HULL, 2), (ended, 1)]);
        let shot = |to, count| Happening::Shot {
            from: 0,
            to,
            visual: 101,
            struck: struck::HULL,
            by: 5,
            count,
        };
        let mut film = Film::default();
        for (t, what) in [(10, shot(1, 2)), (10, shot(1, 3)), (10, shot(2, 1))] {
            film.note(t, what);
        }
        film.note(20, shot(2, 1));
        let want = [(10, shot(1, 5)), (10, shot(2, 1)), (20, shot(2, 1))];
        assert_eq!(film.events, want);
    }

    #[test]
    fn a_volley_shows_one_number() {
        let ship = |piece, ring| Actor {
            side: 0,
            piece,
            party: Party::Planet(0),
            kind: ActorKind::Ship {
                owner: EmpireId(0),
                design: 0,
                ring,
            },
        };
        // Two ships of one task force, two of another and one alone.
        let mut film = Film {
            actors: vec![ship(0, 0), ship(0, 1), ship(1, 0), ship(1, 1), ship(2, 0)],
            ..Film::default()
        };
        let took = |armor: i64, hull: i64| Taken {
            shield: Fixed::from_int(1),
            armor: Fixed::from_int(armor),
            hull: Fixed::from_int(hull),
        };
        let mut tally = Tally::default();
        let guns = Source::Guns;
        tally.add(&film, (0, guns), 2, took(15, 0));
        tally.add(&film, (1, guns), 3, took(2, 40));
        tally.add(&film, (0, guns), 3, took(0, 60));
        // Another target, what flies from the same ship and another's guns
        // are volleys of their own.
        tally.add(&film, (0, guns), 4, took(7, 0));
        tally.add(&film, (0, Source::Launched(true, 0)), 2, took(9, 0));
        tally.add(&film, (4, guns), 2, took(3, 1));
        tally.show(&mut film, 150);
        tally.show(&mut film, 300);
        let hurt = |who, from, by| (150, Happening::Hurt { who, from, by });
        let shown = [
            hurt(2, Part::Hull, 100),
            hurt(4, Part::Armor, 7),
            hurt(2, Part::Armor, 9),
            hurt(2, Part::Armor, 3),
        ];
        assert_eq!(film.events, shown);
    }
}
