//! Auto-resolved space battles, built on the ported weapon and hit rules
//! in [`crate::combat`].
//!
//! The original fights a real-time 3-D battle: ships maneuver, pick
//! targets through their AI and fire as their weapons come ready. This
//! fights it without a picture, by these rules:
//!
//! * the sides start apart and close in ([`crate::battle_map`]): each
//!   task force with guns goes after an enemy one and keeps to the
//!   distance it does best at ([`Ground`]);
//! * who fires at what, and when, is in [`tactics`]: a task force's ready
//!   weapons go off together about every 1.5 seconds, at the enemy it was
//!   sent after and at what comes near. Older games' battles, where every
//!   weapon fires as soon as it is ready, are still here for their saves;
//! * every missile flies at the original's speed until it is near enough
//!   and then hits a random ship of the task force it was sent at, or
//!   turns to another enemy when that is gone;
//! * every fighter bay launches at once and again every 90 seconds (the
//!   original's relaunch time). A fighter flies in like a missile and then
//!   fires as a ship does, and can be shot down from the start;
//! * the battle ends when at most one side has ships left or the time
//!   limit passes. A planet ([`crate::planet_combat`]) fights as a ship
//!   that cannot move;
//! * a side that is losing may break off ([`retreat_chance`]): its task
//!   forces run for fifteen seconds and are then away, out of the battle
//!   and unharmed from there on.
//!
//! The rolls, damage and what a hit does are the original's.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x469fd0: A battle order or event handed to the side or task force it names.
// - 0x46c390: A battle order or event handed to the side or task force it names.
// - 0x46cf20: A battle order or event handed to the side or task force it names.
// - 0x46d1f0: A battle order or event handed to the side or task force it names.
// - 0x4da610: A battle order or event handed to the side or task force it names.
// - 0x5326d0: A battle order or event handed to the side or task force it names.
// - 0x534900: A battle order or event handed to the side or task force it names.
// - 0x53db30: A battle order or event handed to the side or task force it names.
// - 0x53de30: A battle order or event handed to the side or task force it names.
// - 0x53ded0: A battle order or event handed to the side or task force it names.
// - 0x53df50: A battle order or event handed to the side or task force it names.
// - 0x53e150: A battle order or event handed to the side or task force it names.
// - 0x54df80: Missiles and fighters: launch, new target, lead on the target.
// - 0x550340: Missiles and fighters: launch, new target, lead on the target.
// - 0x550990: Missiles and fighters: launch, new target, lead on the target.
// - 0x5509f0: Missiles and fighters: launch, new target, lead on the target.
// - 0x550a50: Missiles and fighters: launch, new target, lead on the target.
// - 0x5517d0: Missiles and fighters: launch, new target, lead on the target.
// - 0x551830: Missiles and fighters: launch, new target, lead on the target.

mod attack;
pub mod tactics;
mod wings;

use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::ships;

use crate::battle_map::{
    best_range, longest_range, place, start_distance, Map, Piece, Point, FLEE,
};
use crate::battle_orders::{Given, Lead, Order, Party, Task};
use crate::combat::{
    damage_rate, fire, flight_time, next_fire, Bay, Defenses, Rack, Shot, Weapon, WeaponRow,
    BAY_RELAUNCH, FIGHTER_SPEED, MISSILE_SPEED, PLANET_STRIKE_RANGE, STRIKE_RANGE,
};
use crate::film::{
    struck, Actor, ActorKind, Film, Happening, Source, Struck, Taken, Tally, WingSpot,
};
use crate::fleet::CombatProfile;
use tactics::{Firing, Station, Tactics};

/// One weapon mount and when it can fire next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mount {
    pub weapon: Weapon,
    pub ready_at: i64,
}

/// A missile rack and when it can launch next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RackMount {
    pub rack: Rack,
    /// Launches left.
    pub ammo: u32,
    pub ready_at: i64,
}

/// A fighter bay and when it can launch next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BayMount {
    pub bay: Bay,
    pub ready_at: i64,
}

/// A ship in a battle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatShip {
    /// Ships on the same side never fire at each other.
    pub side: u8,
    pub mounts: Vec<Mount>,
    pub racks: Vec<RackMount>,
    pub bays: Vec<BayMount>,
    pub defenses: Defenses,
    /// A fighter launched in this battle, not one of the fleet's ships.
    pub fighter: bool,
    /// When a fighter was launched.
    pub launched_at: i64,
    /// A planet ([`crate::planet_combat`]).
    pub planet: bool,
    /// The task force it fights in, numbered within the battle. `None`
    /// for a planet and for a ship in no task force, which cannot
    /// retreat; a fighter has its carrier's, but stays when the carrier goes.
    pub group: Option<u32>,
    /// It got away from the battle: it neither fires nor is fired at.
    pub retreated: bool,
    /// Its task force is on a mission the computer keeps under cover
    /// ([`crate::battle_map::Cover`]): indirect fire, carriers, scouts,
    /// transports, colony and outpost ships (task force missions 2 to 7,
    /// `0x544340`).
    pub cover: bool,
}

impl CombatShip {
    /// A ship as its design builds it (see [`CombatProfile::from_data`]).
    pub fn from_design(side: u8, d: &ships::ShipDesign, table: &[WeaponRow]) -> Self {
        Self::from_profile(side, &CombatProfile::from_data(d, table))
    }

    /// A ship from its design's combat profile, everything ready at 0.
    pub fn from_profile(side: u8, p: &CombatProfile) -> Self {
        Self {
            side,
            mounts: p
                .mounts
                .iter()
                .map(|&weapon| Mount {
                    weapon,
                    ready_at: 0,
                })
                .collect(),
            racks: p
                .racks
                .iter()
                .map(|&rack| RackMount {
                    rack,
                    ammo: rack.ammo,
                    ready_at: 0,
                })
                .collect(),
            bays: p
                .bays
                .iter()
                .map(|&bay| BayMount { bay, ready_at: 0 })
                .collect(),
            defenses: p.defenses,
            fighter: false,
            launched_at: 0,
            planet: false,
            group: None,
            retreated: false,
            cover: false,
        }
    }

    /// A fighter leaving its bay at `t`, its one weapon ready `flight`
    /// later.
    fn launched(side: u8, group: Option<u32>, bay: &Bay, t: i64, flight: i64) -> Self {
        Self {
            side,
            group,
            retreated: false,
            cover: false,
            mounts: vec![Mount {
                weapon: bay.weapon,
                ready_at: t + flight,
            }],
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: bay.fighter,
            fighter: true,
            launched_at: t,
            planet: false,
        }
    }

    /// Each of its hits does all the damage it can, as until network
    /// protocol 64.
    fn hits_in_full(&mut self) {
        let mounts = self.mounts.iter_mut().map(|m| &mut m.weapon);
        let racks = self.racks.iter_mut().map(|r| &mut r.rack.warhead);
        let bays = self.bays.iter_mut().map(|b| &mut b.bay.weapon);
        for w in mounts.chain(racks).chain(bays) {
            w.damage_delta = None;
        }
    }

    pub fn alive(&self) -> bool {
        !self.defenses.destroyed
    }

    /// When each of its weapons that still can fire has recharged.
    fn ready(&self) -> impl Iterator<Item = i64> + '_ {
        let mounts = self.mounts.iter().map(|m| m.ready_at);
        let racks = self.racks.iter().filter(|r| r.ammo > 0);
        let bays = self.bays.iter().map(|b| b.ready_at);
        mounts.chain(racks.map(|r| r.ready_at)).chain(bays)
    }

    /// Whether bay `b`'s fighter is the first of those one item launches
    /// (`0x5238c0`). An item's bays are alike and follow each other here.
    fn launches_first(&self, b: usize) -> bool {
        b == 0 || self.bays[b - 1].bay != self.bays[b].bay
    }

    /// Whether it can break off: a ship of a task force, but not of the
    /// system ships' (`+0x1d`, `0x525970`).
    fn can_leave(&self) -> bool {
        self.group.is_some_and(|g| g & SYSTEM_SHIPS == 0)
    }

    /// Still in the fight: not destroyed and not away.
    pub fn present(&self) -> bool {
        self.alive() && !self.retreated
    }
}

/// A missile on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Missile {
    side: u8,
    /// The task force that launched it, or the ship or planet when it is
    /// in none. What one launches at an instant flies together.
    from: (Option<u32>, usize),
    /// The ship or planet itself, for the film.
    launcher: usize,
    launched_at: i64,
    arrive_at: i64,
    /// How far it had to go when it was launched.
    way: Fixed,
    /// The distance it goes off at.
    reach: Fixed,
    /// One of the enemies it was sent at, or its launcher when it was sent
    /// at missiles or fighters.
    aim: usize,
    /// The missiles or fighters it was sent at.
    foe: Option<tactics::Aim>,
    /// Its warhead, which hits once.
    warhead: Weapon,
    defenses: Defenses,
}

/// How near a missile or fighter must be for a ship to turn its guns on
/// it (`0x54b230` compares the square with 72,250,001).
const DEFENSE_RANGE: i64 = 8500;

/// How far something launched at `launched_at` still is, closing in from
/// `distance` until it is at `reach`.
fn closing(distance: Fixed, speed: Fixed, launched_at: i64, reach: Fixed, t: i64) -> Fixed {
    let flown = (speed * Fixed::from_int((t - launched_at).clamp(0, 100_000))).div_int(100);
    (distance - flown).max(reach.min(distance))
}

/// What a gun is aimed at.
#[derive(Debug, Clone, Copy)]
enum Target {
    /// By its place in the ships.
    Ship(usize),
    /// By its place among the missiles in flight.
    Missile(usize),
}

/// Where the ships of a battle are.
#[derive(Debug, Clone)]
pub enum Ground {
    /// All as far from each other, and in range.
    Flat(Fixed),
    /// On a map, in task forces that move.
    Map {
        map: Map,
        /// The piece each ship or planet is in.
        of: Vec<usize>,
        /// The distance each piece wants, once it has worked it out.
        holds: Vec<Option<i64>>,
        /// For the angles they come from.
        rng: GameRng,
        /// Who fires at what and when, as the original has it. `None` for
        /// the rules until network protocol 56: every gun when it is ready,
        /// at anything in range.
        tactics: Option<Box<Tactics>>,
    },
}

/// [`Ground::reach`]: whether ship `k` is in range of ship `i`'s guns.
enum Reach {
    Everywhere,
    Table {
        /// The piece of each ship, fighters launched since included.
        of: Vec<usize>,
        n: usize,
        table: Vec<bool>,
        /// [`Ground::between`] the pieces.
        apart: Vec<Fixed>,
    },
}

impl Reach {
    fn has(&self, i: usize, k: usize) -> bool {
        match self {
            Self::Everywhere => true,
            Self::Table { of, n, table, .. } => table[of[i] * n + of[k]],
        }
    }

    /// [`Ground::between`] ships `i` and `k`.
    fn between(&self, ground: &Ground, i: usize, k: usize) -> Fixed {
        match self {
            Self::Everywhere => ground.between(i, k),
            Self::Table { of, n, apart, .. } => apart[of[i] * n + of[k]],
        }
    }

    /// A fighter has left ship `i` ([`Ground::launched_from`]).
    fn launched_from(&mut self, i: usize) {
        if let Self::Table { of, .. } = self {
            of.push(of[i]);
        }
    }
}

/// How long a gun with nothing in range waits before it looks again, in
/// hundredths of a second.
const LOOK_AGAIN: i64 = 25;

impl Ground {
    /// Ship `i` is in piece `of[i]` of the map.
    pub fn map(map: Map, of: Vec<usize>, rng: GameRng) -> Self {
        let holds = vec![None; map.pieces.len()];
        Self::Map {
            map,
            of,
            holds,
            rng,
            tactics: None,
        }
    }

    /// The battle fought as the original's computer does ([`tactics`]).
    pub fn with_tactics(
        mut self,
        ships: &[CombatShip],
        stations: &[Station],
        firing: Firing,
        played: bool,
    ) -> Self {
        if let Self::Map {
            map, of, tactics, ..
        } = &mut self
        {
            let new = Tactics::new(ships, (map, of), stations, firing, played);
            *tactics = Some(Box::new(new));
        }
        self
    }

    /// As until network protocol 58 ([`Tactics::spare_incoming`]).
    fn spare_incoming(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.spare_incoming();
        }
    }

    /// How far fighter `i` is from what it is after
    /// ([`Tactics::fighter_off`]).
    fn tactics_off(&self, i: usize, t: i64) -> Option<Fixed> {
        match self {
            Self::Map {
                map,
                tactics: Some(x),
                ..
            } => x.fighter_off(map, i, t),
            _ => None,
        }
    }

    /// How fighter `i` fires at something `at` off
    /// ([`Tactics::fighters_shot`]).
    fn fighters_shot(
        &self,
        ships: &[CombatShip],
        i: usize,
        (at, to): (Fixed, Target),
        t: i64,
    ) -> Shot {
        match self {
            Self::Map {
                map,
                of,
                tactics: Some(x),
                ..
            } => x.fighters_shot((ships, map, of), i, (at, to), t),
            _ => Shot::at(at),
        }
    }

    /// As until network protocol 64 ([`Tactics::before_wings`]).
    fn before_wings(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.before_wings();
        }
    }

    /// As until network protocol 69 ([`Tactics::before_volleys`]).
    fn before_volleys(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.before_volleys();
        }
    }

    /// As until network protocol 72 ([`Tactics::before_reaches`]).
    fn before_reaches(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.before_reaches();
        }
    }

    /// As until network protocol 138 ([`Tactics::covers_before_looks`]).
    fn covers_before_looks(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.covers_before_looks();
        }
    }

    /// As until network protocol 115 ([`Tactics::retreats_by_ships`]).
    fn retreats_by_ships(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.retreats_by_ships();
        }
    }

    /// As in a game of 1.3 ([`Tactics::weigh_rightly`]).
    fn weigh_rightly(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.weigh_rightly();
        }
    }

    /// As until network protocol 76 ([`Tactics::stops_when_decided`]).
    fn stops_when_decided(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.stops_when_decided();
        }
    }

    /// As until network protocol 85 ([`Tactics::takes_fighters_away`]).
    fn takes_fighters_away(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.takes_fighters_away();
        }
    }

    /// Fighters fly round these planets and moons ([`Tactics::round`]).
    fn round(&mut self, bodies: Vec<(Point, i64)>, rng: GameRng) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.round(bodies, rng);
        }
    }

    /// The moons look out for `side` ([`Tactics::moons_look`]).
    fn moons_look(&mut self, side: u8) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.moons_look(side);
        }
    }

    /// Task forces on cover orders hide behind the planet and its moons as the
    /// original's do ([`Map::hide`]).
    fn hides_behind(&mut self, bodies: crate::battle_map::Bodies) {
        if let Self::Map { map, .. } = self {
            map.bodies = Some(bodies);
        }
    }

    /// As until network protocol 65 ([`Tactics::fires_at_first_look`]).
    fn fires_at_first_look(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.fires_at_first_look();
        }
    }

    /// Enemies can be out of sight ([`Tactics::detect`]).
    fn detect(&mut self, ai: &mut GameRng) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.detect(ai);
        }
    }

    /// Everyone starts facing the star, as until network protocol 62
    /// ([`Map::face_star`]).
    fn face_star(&mut self) {
        if let Self::Map { map, .. } = self {
            map.face_star();
        }
    }

    /// Planets face +y, as until network protocol 78
    /// ([`Map::planets_face_north`]).
    fn planets_face_north(&mut self) {
        if let Self::Map { map, .. } = self {
            map.planets_face_north();
        }
    }

    /// Task forces attack together, and find their ways around `bodies` and
    /// each other ([`Map::finds_ways`], [`attack::Groups`]).
    fn attack_together(&mut self, bodies: Vec<(Point, i64)>, played: bool, rng: GameRng) {
        if let Self::Map {
            map,
            tactics: Some(x),
            ..
        } = self
        {
            map.finds_ways(bodies, played, rng);
            x.groups = Some(attack::Groups::new(played));
        }
    }

    /// As until network protocol 86 ([`Map::cover_apart`]).
    fn covers_apart(&mut self) {
        if let Self::Map { map, .. } = self {
            map.cover_apart();
        }
    }

    /// Ways of one cell are that cell twice ([`wings::Wings::leftovers`]).
    fn ways_without_leftovers(&mut self) {
        if let Self::Map {
            tactics: Some(x), ..
        } = self
        {
            x.ways_without_leftovers();
        }
    }

    fn tactics(&self) -> Option<&Tactics> {
        match self {
            Self::Flat(_) => None,
            Self::Map { tactics, .. } => tactics.as_deref(),
        }
    }

    fn between(&self, i: usize, k: usize) -> Fixed {
        match self {
            Self::Flat(d) => *d,
            Self::Map { map, of, .. } => map.distance(of[i], of[k]),
        }
    }

    /// Which pieces are in range of which, while nothing moves: aiming
    /// asks it for every enemy at every gun's every look.
    fn reach(&self) -> Reach {
        match self {
            Self::Flat(_) => Reach::Everywhere,
            Self::Map { map, of, .. } => {
                let n = map.pieces.len();
                let pairs = (0..n * n).map(|x| (x / n, x % n));
                Reach::Table {
                    of: of.clone(),
                    n,
                    table: pairs.clone().map(|(a, b)| map.in_range(a, b)).collect(),
                    apart: pairs.map(|(a, b)| map.distance(a, b)).collect(),
                }
            }
        }
    }

    /// Is `k` in the task force that `i`'s is after?
    fn is_after(&self, i: usize, k: usize) -> bool {
        match self {
            Self::Flat(_) => false,
            Self::Map { map, of, .. } => {
                let piece = &map.pieces[of[i]];
                matches!(piece.after, Some((p, _, _)) if p == of[k])
                    || piece.cover.is_some_and(|c| c.aim == Some(of[k]))
            }
        }
    }

    /// The piece of the map ship `i` is in.
    fn piece(&self, i: usize) -> Option<usize> {
        match self {
            Self::Flat(_) => None,
            Self::Map { of, .. } => of.get(i).copied(),
        }
    }

    /// Does a person lead ship `i`?
    fn led(&self, i: usize) -> bool {
        match self {
            Self::Flat(_) => false,
            Self::Map { map, of, .. } => map.pieces[of[i]].led,
        }
    }

    /// A person controls `side` from now on ([`Map::hold`]).
    fn hold(&mut self, side: u8) {
        if let Self::Map { map, .. } = self {
            map.hold(side);
        }
    }

    /// Does ship `i` keep its missiles and fighters for enemies its guns
    /// reach? A task force on indirect fire or carrier orders does while
    /// a person controls it and has not sent it after anyone: its
    /// fire-at-anything order is made without the indirect flag (`0x5434e0`),
    /// and then only looks within range (`0x54aa60`).
    fn spares(&self, i: usize) -> bool {
        match self {
            Self::Flat(_) => false,
            Self::Map { map, of, .. } => {
                let p = &map.pieces[of[i]];
                p.held && p.cover.is_some() && p.after.is_none()
            }
        }
    }

    /// Is ship `i`'s task force on cover orders?
    fn covers(&self, i: usize) -> bool {
        match self {
            Self::Flat(_) => false,
            Self::Map { map, of, .. } => map.pieces[of[i]].cover.is_some(),
        }
    }

    /// The ships of the battle for its film.
    fn actors(
        &self,
        ships: &[CombatShip],
        party: impl Fn(usize) -> Party,
        kind: impl Fn(usize) -> ActorKind,
    ) -> Vec<Actor> {
        let piece = |i: usize| match self {
            Self::Flat(_) => 0,
            Self::Map { of, .. } => of[i],
        };
        let actor = |(i, s): (usize, &CombatShip)| Actor {
            side: s.side,
            piece: piece(i),
            party: party(i),
            kind: kind(i),
        };
        ships.iter().enumerate().map(actor).collect()
    }

    /// Film the battle up to time `t`.
    fn film(
        &mut self,
        (ships, flying): (&[CombatShip], &[Missile]),
        full: &[Fixed],
        t: i64,
        film: &mut Film,
    ) {
        let Self::Map {
            map, of, tactics, ..
        } = self
        else {
            return;
        };
        let mut health = None;
        while let Some(at) = film.due(t) {
            match tactics {
                Some(x) => x.fly((ships, flying), (map, of), at),
                None => map.advance(at),
            }
            let health = health.get_or_insert_with(|| {
                let mut sums = vec![(Fixed::ZERO, Fixed::ZERO); map.pieces.len()];
                for ((s, &p), &full) in ships.iter().zip(of.iter()).zip(full) {
                    sums[p].1 += full;
                    if s.alive() {
                        sums[p].0 += s.defenses.hull.max(Fixed::ZERO);
                    }
                }
                let share = |(left, full): (Fixed, Fixed)| {
                    let full = full.trunc().max(1);
                    (left.trunc() * 1000 / full).clamp(0, 1000) as u16
                };
                sums.into_iter().map(share).collect::<Vec<u16>>()
            });
            let rightly = tactics.as_ref().is_some_and(|x| x.weighs_rightly());
            let seen = |p: usize| tactics.as_ref().map_or(true, |x| x.sees_piece(p));
            film.take(map, health, seen);
            for (p, piece) in map.pieces.iter().enumerate() {
                let last = film.estimate_of(p, at);
                if piece.estimated_anew() && last.is_some_and(|e| e.at + ESTIMATE_AGAIN <= at) {
                    let its = ships.iter().zip(of.iter()).filter(|(_, &q)| q == p);
                    if its.clone().any(|(s, _)| s.present() && !s.fighter) {
                        film.estimate(at, p, its.map(|(s, _)| s), rightly);
                    }
                }
            }
            for ((piece, launched), at, heading, near) in tactics.iter().flat_map(|x| x.wings(map))
            {
                film.fly((piece, launched), WingSpot { at, heading, near });
            }
        }
    }

    /// A fighter has left ship `i`. It counts as being where that is.
    fn launched_from(&mut self, i: usize) {
        if let Self::Map { of, .. } = self {
            of.push(of[i]);
        }
    }

    /// Bring everything to time `t`, after its enemies as they are.
    fn advance(&mut self, (ships, flying): (&[CombatShip], &[Missile]), roll: &Roll, t: i64) {
        let Self::Map {
            map,
            of,
            holds,
            rng,
            tactics,
        } = self
        else {
            return;
        };
        match tactics {
            Some(x) => x.fly((ships, flying), (map, of), t),
            None => map.advance(t),
        }
        let mut alive = vec![false; map.pieces.len()];
        for &i in &roll.living {
            alive[of[i]] |= ships[i].present() && !ships[i].fighter;
        }
        // Those a person leads stay where they are when their target is
        // gone.
        let mut groups = tactics.as_mut().and_then(|x| x.groups.take());
        for p in 0..map.pieces.len() {
            let piece = &map.pieces[p];
            let Some((e, _, _)) = piece.after.filter(|&(e, _, _)| !alive[e]) else {
                continue;
            };
            if let Some(groups) = &mut groups {
                groups.gone(e);
                if !piece.led {
                    map.pieces[p].lost();
                    continue;
                }
            }
            if piece.led {
                map.pieces[p].stop();
                if let Some(x) = tactics {
                    x.told(p, None, t);
                }
            }
        }
        let seen = |p: usize| tactics.as_ref().map_or(true, |x| x.sees_piece(p));
        let (by_kind, turns) = (tactics.as_ref()).map_or((true, false), |x| x.covers());
        // The second side's wait until it is known what of the first's is in
        // sight ([`tactics::act`]).
        let sides = if turns { 0..1 } else { 0..2 };
        cover((map, &alive), sides, by_kind, seen, rng, t);
        // Those without guns hang back.
        let sent = |map: &Map, tactics: &Option<Box<Tactics>>, side: u8| -> Vec<usize> {
            (0..alive.len())
                .filter(|&p| {
                    let piece = &map.pieces[p];
                    let ours = piece.side == side && alive[p] && !piece.led;
                    let free =
                        piece.cover.is_none() && tactics.as_ref().map_or(true, |x| x.is_force(p));
                    ours && free && !piece.planet && piece.range > 0
                })
                .collect()
        };
        if let (Some(mut groups), Some(x)) = (groups, tactics.as_ref()) {
            groups.follow((ships, of, holds), map, t, rng);
            for side in 0..2u8 {
                let who = sent(map, tactics, side);
                let targets = |map: &Map| x.targets(map, &alive, side);
                groups.attack((side, &who), targets, (ships, of, holds), map, t, rng);
            }
            if let Some(x) = tactics {
                x.groups = Some(groups);
            }
            return;
        }
        for side in 0..2u8 {
            let busy = |&p: &usize| map.pieces[p].after.is_some_and(|(e, _, _)| alive[e]);
            let mut idle = sent(map, tactics, side);
            idle.retain(|p| !busy(p));
            if idle.is_empty() {
                continue;
            }
            let of_kind = |planet: bool| -> Vec<usize> {
                (0..alive.len())
                    .filter(|&p| {
                        let piece = &map.pieces[p];
                        piece.side != side && alive[p] && piece.planet == planet
                    })
                    .collect()
            };
            let mut targets = of_kind(false);
            if targets.is_empty() {
                targets = of_kind(true);
            }
            if let Some(x) = tactics {
                targets = x.targets(map, &alive, side);
            }
            for (n, p) in idle.into_iter().enumerate() {
                let Some(&e) = targets.get(n % targets.len().max(1)) else {
                    map.pieces[p].after = None;
                    continue;
                };
                chase(ships, (map, of), holds, rng, [p, e], tactics.is_some());
            }
        }
    }

    /// Tell piece `p` what a person wants of it.
    fn tell(&mut self, ships: &[CombatShip], p: usize, task: Task, t: i64) {
        let Self::Map {
            map,
            of,
            holds,
            rng,
            tactics,
        } = self
        else {
            return;
        };
        let side = map.pieces.get(p).map(|q| q.side);
        let foes: Vec<_> = map
            .pieces
            .iter()
            .filter(|q| Some(q.side) != side)
            .map(|q| q.place())
            .collect();
        let Some(piece) = map.pieces.get_mut(p) else {
            return;
        };
        piece.led = true;
        if let Some(x) = tactics {
            x.told(p, Some(task), t);
        }
        match task {
            Task::Attack(e) => {
                piece.stop();
                if piece.planet || piece.range == 0 {
                    // It sends what it has from where it is.
                    piece.after = Some((e, i64::from(u32::MAX), 0));
                } else {
                    // The best range against this enemy, not the last.
                    holds[p] = None;
                    match tactics.as_mut().and_then(|x| x.groups.as_mut()) {
                        Some(x) => x.send([p, e], (ships, of, holds), map, t, rng),
                        None => chase(ships, (map, of), holds, rng, [p, e], tactics.is_some()),
                    }
                }
            }
            _ if piece.planet => {}
            Task::Move(to) => piece.go(to, false),
            Task::Patrol(to) => piece.go(to, true),
            Task::Halt => piece.halt(),
            Task::Retreat => piece.flee(&foes, FLEE),
        }
    }

    /// The computer takes `side`'s task forces out: each drops what it was
    /// doing, its firing too, and runs straight ahead (`0x5423f0`,
    /// `0x546290`). Only with tactics: until network protocol 56 they
    /// fought on where they were until they were away.
    fn retreat(&mut self, ships: &[CombatShip], side: u8) {
        let Self::Map {
            map,
            of,
            tactics: Some(tactics),
            ..
        } = self
        else {
            return;
        };
        for p in 0..map.pieces.len() {
            let mut crew = ships.iter().zip(of.iter()).filter(|(_, &q)| q == p);
            if !crew.any(|(s, _)| s.side == side && s.present() && s.can_leave()) {
                continue;
            }
            tactics.leaves(p);
            let piece = &mut map.pieces[p];
            piece.led = true;
            piece.run_on(FLEE);
        }
    }
}

/// The task forces on cover orders that are due look again
/// (`0x54dd10`): each takes the nearest enemy that it sees as its aim
/// (`0x54dbe0`), be that a task force, an orbital or a planet, and goes where
/// it is hidden ([`Map::hide`]). A person who leads one takes it off these
/// orders. With `by_kind` planets come last, as until network protocol 138.
fn cover(
    (map, alive): (&mut Map, &[bool]),
    sides: std::ops::Range<u8>,
    by_kind: bool,
    seen: impl Fn(usize) -> bool,
    rng: &mut GameRng,
    t: i64,
) {
    for p in 0..map.pieces.len() {
        let piece = &map.pieces[p];
        let Some(c) = piece.cover else {
            continue;
        };
        if piece.led || !alive[p] || t < c.next || !sides.contains(&piece.side) {
            continue;
        }
        let side = piece.side;
        let aim = (0..map.pieces.len())
            .filter(|&q| map.pieces[q].side != side && alive[q] && seen(q))
            .min_by_key(|&q| (by_kind && map.pieces[q].planet, map.distance(p, q)));
        map.hide(p, alive, rng);
        let jitter = rng.range_i64(0, 18) * 10;
        let next = if rng.range_i64(0, 2) == 0 {
            t + crate::battle_map::COVER_EVERY - jitter
        } else {
            t + crate::battle_map::COVER_EVERY + jitter
        };
        map.pieces[p].cover = Some(crate::battle_map::Cover { aim, next });
    }
}

/// The distance at which piece `p` does best against piece `e`.
fn best_hold(ships: &[CombatShip], of: &[usize], [p, e]: [usize; 2]) -> i64 {
    let rate = |piece: usize| {
        let guns: Vec<Weapon> = ships
            .iter()
            .zip(of.iter())
            .filter(|(s, &q)| q == piece && s.present() && !s.fighter)
            .flat_map(|(s, _)| s.mounts.iter().map(|m| m.weapon))
            .collect();
        move |at: Fixed| {
            guns.iter()
                .fold(Fixed::ZERO, |sum, w| sum + damage_rate(w, &Shot::at(at)))
        }
    };
    best_range(rate(p), rate(e))
}

/// Send piece `p` after piece `e`, to the range that is best for it and
/// from an angle by chance: with `clear`, one from where no planet stands
/// between them, if a few tries find it (`0x548d00`, `0x548e50`).
fn chase(
    ships: &[CombatShip],
    (map, of): (&mut Map, &[usize]),
    holds: &mut [Option<i64>],
    rng: &mut GameRng,
    [p, e]: [usize; 2],
    clear: bool,
) {
    let hold = *holds[p].get_or_insert_with(|| best_hold(ships, of, [p, e]));
    let others = map
        .pieces
        .iter()
        .filter(|q| q.after.is_some_and(|(x, _, _)| x == e))
        .count();
    let (from, to) = if others % 2 == 0 {
        (3072, 5121)
    } else {
        (2754, 5463)
    };
    let mut angle = rng.range_i64(from, to);
    for quarter in 1..5 {
        if !clear || map.clear_from(map.beside(e, hold, angle), e, None) {
            break;
        }
        angle = rng.range_i64(from, to) + quarter * 2049;
    }
    map.pieces[p].after = Some((e, hold, angle));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleConfig {
    /// Distance every shot is fired at.
    pub distance: Fixed,
    /// Combat clock (hundredths of a second) at which the battle stops.
    pub time_limit: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleReport {
    /// The ships as the battle left them, in the order given.
    pub ships: Vec<CombatShip>,
    /// The only side with ships left, if exactly one has.
    pub winner: Option<u8>,
    /// Clock of the last shot.
    pub ended_at: i64,
    /// Volleys fired.
    pub volleys: u32,
}

/// Who is still in the fight, so that nothing looks through the hundreds
/// of fighters a big battle has lost. All lists are in ship order and can
/// hold ships that have gone since [`Roll::refresh`].
struct Roll {
    living: Vec<usize>,
    /// Each side's enemies: ships and planets, then fighters.
    foes: [[Vec<usize>; 2]; 2],
}

impl Roll {
    fn new(ships: &[CombatShip]) -> Self {
        let mut roll = Self {
            living: Vec::with_capacity(ships.len()),
            foes: Default::default(),
        };
        (0..ships.len()).for_each(|i| roll.add(ships, i));
        roll
    }

    /// Ship `i`, the last of `ships`, has joined.
    fn add(&mut self, ships: &[CombatShip], i: usize) {
        self.living.push(i);
        for (side, foes) in self.foes.iter_mut().enumerate() {
            if usize::from(ships[i].side) != side {
                foes[usize::from(ships[i].fighter)].push(i);
            }
        }
    }

    /// Drop those that have gone.
    fn refresh(&mut self, ships: &[CombatShip]) {
        let lists = self.foes.iter_mut().flatten();
        for list in lists.chain([&mut self.living]) {
            list.retain(|&i| ships[i].present());
        }
    }
}

/// How many sides have anyone left, and the last of them.
fn sides_left(ships: &[CombatShip], roll: &Roll) -> (usize, Option<u8>) {
    let here = |side: u8| {
        let mut living = roll.living.iter();
        living.any(|&i| ships[i].side == side && ships[i].present())
    };
    let left = (0..2u8).filter(|&side| here(side));
    left.fold((0, None), |(n, _), side| (n + 1, Some(side)))
}

/// When a ship next fires, launches or looks for something to fire at;
/// never without weapons.
fn due(s: &CombatShip) -> i64 {
    s.ready().min().unwrap_or(i64::MAX)
}

/// How a side's empire stands with its enemy's, which its retreat is
/// decided with (`tSCAI_ActionGoalBase` slot 7, `0x5423f0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetreatRule {
    /// Its casus belli against the enemy (`0x5c0640`; 0 with no record).
    pub casus_belli: i32,
    /// Its border policy toward the enemy (`0x5be080`): 0 a quiet front,
    /// 1 a defensive front, 2 total war, 4 with no record.
    pub border_policy: u8,
}

/// What a side sees when it decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Odds {
    /// The damage a second its task forces, fighters in flight and planets
    /// are estimated to do, and the enemy's.
    pub own_damage: Fixed,
    pub enemy_damage: Fixed,
    /// Its ships still fighting, and the enemy's.
    pub own_ships: u32,
    pub enemy_ships: u32,
    /// Its ships when the battle began.
    pub started_with: u32,
}

/// Distance the damage estimate is taken at (`0x6a4`), whatever the
/// distance the battle is fought at.
pub const ESTIMATE_DISTANCE: i64 = 1700;
/// Hundredths of a second between two estimates of a task force that are
/// only for its box on the screen (`0x5529a0`, 20.0; the original draws up to
/// a part of that more or less).
const ESTIMATE_AGAIN: i64 = 2000;
/// Hundredths of a second between a side's decisions (the goal's period,
/// 5.0), before the jitter.
pub const RETREAT_CHECK: i64 = 500;
/// Hundredths of a second a task force still fights after the order to
/// retreat (`tSCAI_GroupRetreat` `+0x5c`, 15.0).
pub const RETREAT_DELAY: i64 = 1500;

/// The chance a side breaks off at one decision (`0x5423f0`), `None`
/// when it stays for certain.
///
/// `R` is its estimated damage over the enemy's (its own as it is when
/// the enemy's is nothing). At a half or more it stays. From a quarter
/// to a half it stays while it still has the numbers: with `T` = casus
/// belli x 0.0005 + 0.5, when the part of its ships it has left is
/// above `T` it stays if its ships for each enemy ship are above `T`
/// too, and otherwise only if it has two ships or more for each enemy
/// ship. Failing that, and always below a quarter, the chance is
/// `(1 - R) / 2` plus 0.25 on a quiet front (or with no record), 0.10
/// on a defensive front, 0.05 in total war.
pub fn retreat_chance(rule: &RetreatRule, o: &Odds) -> Option<Fixed> {
    let part = |n: i64, d: i64| Fixed::from_ratio(n, d).unwrap_or(Fixed::ZERO);
    let half = part(1, 2);
    let quarter = part(1, 4);
    let r = o
        .own_damage
        .checked_div(o.enemy_damage)
        .unwrap_or(o.own_damage);
    if r >= half {
        return None;
    }
    if r >= quarter {
        let t = part(i64::from(rule.casus_belli), 2000) + half;
        let left = part(i64::from(o.own_ships), i64::from(o.started_with));
        let each = Fixed::from_ratio(i64::from(o.own_ships), i64::from(o.enemy_ships))
            .unwrap_or(Fixed::from_int(i64::from(o.own_ships)));
        let stays = if left > t {
            each > t
        } else {
            each >= Fixed::from_int(2)
        };
        if stays {
            return None;
        }
    }
    let base = match rule.border_policy {
        1 => part(10, 100),
        2 => part(5, 100),
        3 => Fixed::ZERO,
        _ => quarter,
    };
    Some((Fixed::ONE - r) * half + base)
}

/// What a ship, planet or fighter is estimated to do a second at `t`
/// (`tQuery_EstimatedDamage`, `0x5a7e30`): what its guns do at [`ESTIMATE_DISTANCE`]. The
/// original's missile racks and fighter bays do not answer the query (bug 34). Where the
/// estimates are right (`rightly`, a game of 1.3) a rack counts as a gun while it has launches
/// left, and a bay as the fighter it has aboard: once launched that counts for itself.
///
/// The battle ([`Watch`]) and the box a film shows ([`Film::estimates`]) both ask here.
pub(crate) fn damage_of(s: &CombatShip, t: i64, rightly: bool) -> Fixed {
    // Every modifier is 1, as in the original. Sensors, ECM and cloaks would change this
    // `Shot` (plan row 10.8), if the computer is to weigh them as well.
    let at = Shot::at(Fixed::from_int(ESTIMATE_DISTANCE));
    let guns = s.mounts.iter().map(|m| &m.weapon);
    let racks = s.racks.iter().filter(|r| r.ammo > 0);
    // A bay with nobody to launch at looks again in a moment.
    let bays = s.bays.iter().filter(|b| b.ready_at <= t + LOOK_AGAIN);
    let launched = racks.map(|r| &r.rack.warhead);
    let launched = launched.chain(bays.map(|b| &b.bay.weapon));
    guns.chain(launched.filter(|_| rightly))
        .fold(Fixed::ZERO, |sum, w| sum + damage_rate(w, &at))
}

/// What decides whether the side of the empires `us` breaks off from `them`; `None` when it
/// stays, having a capital at the star. The original compares only its first empire with
/// the enemy's (bug 32), a game of 1.3 all of them.
fn retreat_rule(
    state: &crate::GameState,
    star: StarId,
    us: &[EmpireId],
    them: &[EmpireId],
) -> Option<RetreatRule> {
    let at_capital = us.iter().any(|&e| {
        state
            .empire(e)
            .is_some_and(|e| e.capital.is_some() && e.home == Some(star))
    });
    let first = [us.iter().copied().min()?];
    let asked = if state.weighs_battles() { us } else { &first };
    let views = asked.iter().flat_map(|&me| {
        them.iter()
            .map(move |&o| state.diplomacy.relation(me, o).and_then(|r| r.side(me)))
    });
    let casus_belli = views.clone().map(|s| s.map_or(0, |s| s.casus_belli)).min();
    let border_policy = views
        .map(|s| s.map_or(crate::diplomacy::NO_POLICY, |s| s.border_policy))
        .max();
    (!at_capital).then_some(RetreatRule {
        casus_belli: casus_belli.unwrap_or(0),
        border_policy: border_policy.unwrap_or(crate::diplomacy::NO_POLICY),
    })
}

/// The two sides' retreat decisions through a battle.
struct Watch {
    rules: [Option<RetreatRule>; 2],
    /// Each side's ships at the start (the goal's `+0xb0`).
    started: [u32; 2],
    /// When each side next decides.
    check_at: [Option<i64>; 2],
    /// When each side's task forces are away, once it has decided to go.
    away_at: [Option<i64>; 2],
    /// The task forces a person has told to go, and when they are away.
    told: Vec<(u8, u32, i64)>,
    /// Which entry each starting ship counts in: its task force's first
    /// ship, or itself.
    entry: Vec<usize>,
    /// Each entry's estimate, kept from the last time it was above
    /// nothing (`0x552b00` stores `+0xc8` only then).
    estimate: Vec<Fixed>,
    /// What the fighters each side has in flight are estimated to do: they
    /// are task forces of their own (kind 3), and the sums (`0x5423f0`) take
    /// every kind.
    flying: [Fixed; 2],
    /// Whether [`Self::flying`] counts and a side first decides as the
    /// battle starts ([`Tactics::retreats_by_all`]).
    by_all: bool,
    /// Whether the estimates are right ([`Tactics::weighs_rightly`]).
    rightly: bool,
}

impl Watch {
    fn new(ships: &[CombatShip], rules: [Option<RetreatRule>; 2]) -> Self {
        let entry: Vec<usize> = (0..ships.len())
            .map(|i| match ships[i].group {
                Some(g) => (0..i)
                    .find(|&j| ships[j].side == ships[i].side && ships[j].group == Some(g))
                    .unwrap_or(i),
                None => i,
            })
            .collect();
        let mut w = Self {
            rules,
            started: [0; 2],
            check_at: [None; 2],
            away_at: [None; 2],
            told: Vec::new(),
            estimate: vec![Fixed::ZERO; ships.len()],
            entry,
            flying: [Fixed::ZERO; 2],
            by_all: false,
            rightly: false,
        };
        for side in 0..2u8 {
            let s = usize::from(side);
            w.started[s] = w.count(ships, side);
            // A side with no task force has nothing that could go.
            let can_go = ships.iter().any(|x| x.side == side && x.can_leave());
            w.check_at[s] = (rules[s].is_some() && can_go).then_some(RETREAT_CHECK);
        }
        w
    }

    /// The original's way ([`Tactics::retreats_by_all`]). The goal's next
    /// decision is due five seconds after 0 by the battle's clock, which is
    /// past that when a battle starts (`0x543320`, `0x5445d0`): the first
    /// comes at once.
    fn by_all(&mut self) {
        self.by_all = true;
        for at in self.check_at.iter_mut().flatten() {
            *at = 0;
        }
    }

    /// A ship whose task force has been told to go is out of the counts
    /// and the estimates (`+0x1f`).
    fn going(&self, s: &CombatShip) -> bool {
        let all = self.away_at.get(usize::from(s.side));
        let told = |&(side, group, _): &(u8, u32, i64)| side == s.side && Some(group) == s.group;
        s.can_leave() && (all.is_some_and(Option::is_some) || self.told.iter().any(told))
    }

    /// A side's ships still fighting (`0x5a8490`): not its planets nor
    /// its fighters.
    fn count(&self, ships: &[CombatShip], side: u8) -> u32 {
        ships
            .iter()
            .filter(|s| s.side == side && s.present() && !s.planet && !s.fighter && !self.going(s))
            .count() as u32
    }

    /// Estimate every entry again at `t` ([`damage_of`]). One that comes to nothing keeps
    /// the figure it had, as the original stores only one above nothing (bug 33), unless
    /// the estimates are right.
    fn estimate(&mut self, ships: &[CombatShip], t: i64) {
        let mut fresh = vec![Fixed::ZERO; self.estimate.len()];
        for (i, &e) in self.entry.iter().enumerate() {
            if ships[i].present() {
                fresh[e] += damage_of(&ships[i], t, self.rightly);
            }
        }
        for (kept, new) in self.estimate.iter_mut().zip(fresh) {
            if self.rightly || new > Fixed::ZERO {
                *kept = new;
            }
        }
        self.flying = [Fixed::ZERO; 2];
        let wings = ships.iter().filter(|s| self.by_all && s.fighter);
        for s in wings.filter(|s| s.present()) {
            self.flying[usize::from(s.side)] += damage_of(s, t, self.rightly);
        }
    }

    /// A side's estimates summed over its entries still fighting and its
    /// fighters in flight, which nobody tells to go.
    fn damage(&self, ships: &[CombatShip], side: u8) -> Fixed {
        let mut sum = self.flying[usize::from(side)];
        for e in 0..self.estimate.len() {
            let fights = self.entry.iter().enumerate().any(|(i, &x)| {
                x == e && ships[i].side == side && ships[i].present() && !self.going(&ships[i])
            });
            if fights {
                sum += self.estimate[e];
            }
        }
        sum
    }

    /// One side's decision at `t`. The goal first draws when it decides
    /// next: the period, a third of it either way in tenths of a second.
    fn decide(&mut self, ships: &[CombatShip], side: u8, t: i64, ai: &mut GameRng) {
        let s = usize::from(side);
        let Some(rule) = self.rules[s] else {
            return;
        };
        let down = ai.range_i64(0, 2) == 0;
        let tenths = ai.range_i64(0, 18);
        let jitter = if down { -tenths } else { tenths } * 10;
        self.check_at[s] = Some(t + RETREAT_CHECK + jitter);
        self.estimate(ships, t);
        let can_go = ships
            .iter()
            .any(|x| x.side == side && x.can_leave() && x.present());
        if !can_go {
            self.check_at[s] = None;
            return;
        }
        let other = 1 - side;
        let odds = Odds {
            own_damage: self.damage(ships, side),
            enemy_damage: self.damage(ships, other),
            own_ships: self.count(ships, side),
            enemy_ships: self.count(ships, other),
            started_with: self.started[s],
        };
        let Some(chance) = retreat_chance(&rule, &odds) else {
            return;
        };
        let roll = Fixed::from_ratio(ai.range_i64(0, 10_000), 10_000).unwrap_or(Fixed::ZERO);
        if roll <= chance {
            self.away_at[s] = Some(t + RETREAT_DELAY);
            self.check_at[s] = None;
        }
    }
}

/// [`lay_out_with`] as it was before the missions (pass 209): the sides
/// with planets defend, and one of two without any.
#[cfg(test)]
fn lay_out(ships: &[CombatShip], speeds: &[Fixed], places: &[Point], mut rng: GameRng) -> Ground {
    let held = |side: u8| {
        ships
            .iter()
            .skip(speeds.len())
            .take(places.len())
            .any(|s| s.side == side)
    };
    let mut defending = [held(0), held(1)];
    if defending == [false; 2] {
        defending[crate::battle_map::defender(&mut rng)] = true;
    }
    lay_out_with(ships, speeds, (places, &[]), &[], defending, rng)
}

/// Put the sides of a battle in their starting places. `ships` are the
/// ships with their `speeds`, in order, and then the planets with their
/// `places`, and `moons` are those of the one planet; `stations` the
/// orbitals among the ships that are at a planet; `defending` the sides marked as holding the planets.
fn lay_out_with(
    ships: &[CombatShip],
    speeds: &[Fixed],
    (places, moons): (&[Point], &[Point]),
    stations: &[Station],
    defending: [bool; 2],
    mut rng: GameRng,
) -> Ground {
    // The ships' pieces: task forces, and ships in none.
    let mut first: Vec<usize> = Vec::new();
    let mut of = Vec::with_capacity(ships.len());
    for (i, s) in ships.iter().enumerate() {
        let with = first.iter().position(|&j| {
            s.group.is_some() && ships[j].side == s.side && ships[j].group == s.group
        });
        of.push(with.unwrap_or(first.len()));
        if with.is_none() {
            first.push(i);
        }
    }
    let range = |piece: usize| {
        let its = ships.iter().zip(&of).filter(|(_, &p)| p == piece);
        longest_range(its.flat_map(|(s, _)| s.mounts.iter().map(|m| &m.weapon)))
    };
    let ranges: Vec<i64> = (0..first.len()).map(range).collect();
    let distance = start_distance(ranges.iter().copied().max().unwrap_or(0));
    let stationed = |i: usize| stations.iter().find(|s| s.0 == i);
    let mine = |side: u8| {
        first
            .iter()
            .filter(|&&i| !ships[i].planet && ships[i].side == side && stationed(i).is_none())
            .count()
    };
    let held = |side: u8| -> Vec<Point> {
        let planets = ships.iter().skip(speeds.len()).zip(places);
        planets
            .filter(|(s, _)| s.side == side)
            .map(|(_, &at)| at)
            .chain(
                moons
                    .iter()
                    .copied()
                    .filter(|_| defending[usize::from(side)]),
            )
            .collect()
    };
    let held = [held(0), held(1)];
    let spots = place(
        [mine(0), mine(1)],
        [&held[0], &held[1]],
        defending,
        distance,
        &mut rng,
    );
    let mut spots = spots.map(Vec::into_iter);
    let mut pieces = Vec::with_capacity(first.len());
    for (p, &i) in first.iter().enumerate() {
        let side = ships[i].side;
        pieces.push(if ships[i].planet {
            let at = places.get(i - speeds.len()).copied().unwrap_or([0, 0]);
            Piece::planet(side, at, ranges[p])
        } else {
            let slowest = (0..speeds.len()).filter(|&j| of[j] == p);
            let speed = slowest.map(|j| speeds[j]).min().unwrap_or(Fixed::ZERO);
            let at = match stationed(i) {
                Some(&(_, centre, angle)) => crate::battle_map::circle(centre, angle),
                None => spots[usize::from(side)].next().unwrap_or([0, 0]),
            };
            let mut piece = Piece::new(side, at, speed, ranges[p]);
            if ships[i].cover {
                piece.cover = Some(crate::battle_map::Cover::default());
            }
            piece.system = ships[i].group.is_some_and(|g| g & SYSTEM_SHIPS != 0);
            piece
        });
    }
    // The moons only stand in the way.
    pieces.extend(moons.iter().map(|&at| Piece::planet(0, at, 0)));
    Ground::map(Map::new(pieces), of, rng)
}

/// Fight it out, neither side breaking off.
pub fn resolve(ships: Vec<CombatShip>, cfg: BattleConfig, rng: &mut GameRng) -> BattleReport {
    // With no rule the other generator is never drawn from.
    let mut unused = GameRng::new(0);
    resolve_with_retreats(ships, cfg, [None; 2], &mut unused, rng)
}

/// Fight it out. A side with a rule decides every five seconds or so
/// whether to break off ([`retreat_chance`]), with rolls from `ai` (the
/// original's global generator, not the combat's); a side with none
/// never does (one a player commands, or one at its own capital).
pub fn resolve_with_retreats(
    ships: Vec<CombatShip>,
    cfg: BattleConfig,
    rules: [Option<RetreatRule>; 2],
    ai: &mut GameRng,
    rng: &mut GameRng,
) -> BattleReport {
    let ground = Ground::Flat(cfg.distance);
    let lead = Lead::default();
    resolve_on(
        ships,
        ground,
        cfg.time_limit,
        (rules, &lead),
        [ai, rng],
        None,
    )
}

/// [`resolve_with_retreats`] with the ships where `ground` has them.
/// A person gives the orders in `lead`; the sides' rules are for the
/// rest. `rngs` are for the retreat decisions and for everything else. With a
/// `film` whose actors are the ships, what happens is kept in it.
pub fn resolve_on(
    mut ships: Vec<CombatShip>,
    mut ground: Ground,
    time_limit: i64,
    (rules, lead): ([Option<RetreatRule>; 2], &Lead),
    rngs: [&mut GameRng; 2],
    mut film: Option<&mut Film>,
) -> BattleReport {
    let [ai, rng] = rngs;
    // A battle someone watches finds its ways around the planets.
    if let (Some(_), Ground::Map { map, .. }) = (&film, &mut ground) {
        map.played = true;
    }
    let rightly = ground.tactics().is_some_and(Tactics::weighs_rightly);
    if let Some(film) = film.as_deref_mut() {
        let pieces: std::collections::BTreeSet<usize> =
            film.actors.iter().map(|a| a.piece).collect();
        for &p in &pieces {
            let its = film.actors.iter().zip(&ships).filter(|(a, _)| a.piece == p);
            let its: Vec<_> = its.map(|(_, s)| s).collect();
            film.estimate(0, p, its.into_iter(), rightly);
        }
        film.racks(0, pieces, &ships);
    }
    let full: Vec<Fixed> = ships.iter().map(|s| s.defenses.hull).collect();
    let mut gone = vec![false; ships.len()];
    let mut watch = Watch::new(&ships, rules);
    if ground.tactics().is_some_and(Tactics::retreats_by_all) {
        watch.by_all();
    }
    watch.rightly = rightly;
    let mut ended_at = 0;
    let mut quiet_from = 0;
    let mut volleys = 0;
    let mut flying: Vec<Missile> = Vec::new();
    let mut tasks = lead.tasks.iter().copied().peekable();
    // Each side's look at who is left (`0x544d10`), first drawn as its
    // goal is made (`0x5449ba`).
    let mut end_at = [0, 1].map(|_| next_look(0, ai));
    let mut decided: Option<u8> = None;
    // The sides people control, which do not retreat of themselves
    // (`0x544340` does nothing for them).
    let mut held = lead.held;
    for side in 0..2u8 {
        let s = usize::from(side);
        if held[s].is_some_and(|at| at <= 0) {
            held[s] = None;
            ground.hold(side);
            watch.check_at[s] = None;
        }
    }
    let mut roll = Roll::new(&ships);
    // With tactics the shooters fire the ships' weapons; only launched
    // fighters fire by themselves.
    let shooters = ground.tactics().is_some();
    let due_of = |s: &CombatShip| {
        if shooters && !s.fighter {
            i64::MAX
        } else {
            due(s)
        }
    };
    let mut due_at: Vec<i64> = ships.iter().map(due_of).collect();
    // A side whose last ship or planet is gone has lost once somebody
    // looks, not at once.
    let by_looks = ground.tactics().is_some_and(Tactics::ends_by_looks);
    // Once decided, or out of time, it goes on for a while.
    let goes_on = ground.tactics().is_some_and(Tactics::goes_on);
    let mut over: Option<i64> = None;
    let fighters_leave = ground.tactics().map_or(true, Tactics::fighters_leave);
    let mut timed_out = false;
    let mut harmless = false;
    loop {
        roll.refresh(&ships);
        if !by_looks && sides_left(&ships, &roll).0 < 2 {
            break;
        }
        // The next instant something happens: a mount or rack on a living
        // ship comes ready, or a missile arrives.
        let ready = roll.living.iter().map(|&i| due_at[i]);
        // With nothing left to fire the battle goes on until its time runs
        // out, though not for the whole hour of one with no timer.
        let (look_at, shot_at) = ground.tactics().map_or((i64::MAX, i64::MAX), Tactics::next);
        let fire_at = ready
            .chain(flying.iter().map(|m| m.arrive_at))
            .chain([shot_at])
            .min()
            .unwrap_or(i64::MAX);
        if fire_at < i64::MAX {
            quiet_from = fire_at;
        }
        // A side's decision, or its getting away, may come first.
        let t = watch
            .check_at
            .iter()
            .chain(&watch.away_at)
            .flatten()
            .copied()
            .chain(watch.told.iter().map(|w| w.2))
            .chain(tasks.peek().map(|w| w.0))
            .chain(held.into_iter().flatten())
            .chain(end_at)
            .chain([look_at])
            .chain(over.map(|at| at + CLOSING))
            .fold(fire_at, i64::min);
        // Time that runs out takes the win from a battle still closing too
        // (`0x46caa0`).
        if goes_on && !timed_out && t > time_limit {
            timed_out = true;
            decided = None;
            over.get_or_insert(time_limit);
            end_at = [i64::MAX; 2];
            continue;
        }
        if over.is_some_and(|at| t >= at + CLOSING) {
            ended_at = t;
            break;
        }
        if (t > time_limit && !timed_out) || t > quiet_from + QUIET_END {
            break;
        }
        if let Some(film) = film.as_deref_mut() {
            ground.film((&ships, &flying), &full, t, film);
        }
        // Task forces that have had their fifteen seconds are away
        // (`tSCD_TaskForceRetreat`). The fighters they have out are task
        // forces of their own (kind 3), which nobody tells to go: they fight
        // on, and can still win it.
        let goes = |s: &CombatShip| fighters_leave || !s.fighter;
        for side in 0..2u8 {
            if watch.away_at[usize::from(side)] != Some(t) {
                continue;
            }
            watch.away_at[usize::from(side)] = None;
            for (i, s) in ships.iter_mut().enumerate() {
                if s.side == side && s.can_leave() && s.alive() && goes(s) {
                    s.retreated = true;
                    if let Some(film) = film.as_deref_mut() {
                        film.note(t, Happening::Away { who: i });
                    }
                }
            }
        }
        while let Some(i) = watch.told.iter().position(|w| w.2 == t) {
            let (side, group, _) = watch.told.remove(i);
            for (i, s) in ships.iter_mut().enumerate() {
                if s.side == side && s.group == Some(group) && s.alive() && goes(s) {
                    s.retreated = true;
                    if let Some(film) = film.as_deref_mut() {
                        film.note(t, Happening::Away { who: i });
                    }
                }
            }
        }
        if !by_looks && sides_left(&ships, &roll).0 < 2 {
            ended_at = t;
            break;
        }
        // The computer sees that nobody can harm anybody (`0x542a40`).
        let looks = (0..2).any(|s| end_at[s] == t || watch.check_at[s] == Some(t));
        let computer = lead.held.iter().any(Option::is_none);
        let on = over.is_none();
        if on && shooters && looks && computer && tactics::harmless(&ships, &flying) {
            harmless = true;
            ended_at = t;
            break;
        }
        // A side looks at who is left (`0x544d10`): when none of the
        // enemy's task forces, fighters or missiles is still in the fight
        // it has won, and when none of its own is it has lost. Planets are
        // made gone (`+0x1e`, `0x46b480`); only one with a weapon base is
        // not (`0x520e80`), and keeps a battle on.
        for side in 0..2u8 {
            if end_at[usize::from(side)] != t || decided.is_some() {
                continue;
            }
            end_at[usize::from(side)] = next_look(t, ai);
            if !standing(&ships, &roll, &flying, 1 - side, shooters) {
                decided = Some(side);
            } else if !standing(&ships, &roll, &flying, side, shooters) {
                decided = Some(1 - side);
            }
        }
        if decided.is_some() && over.is_none() {
            if !goes_on {
                ended_at = t;
                break;
            }
            over = Some(t);
            end_at = [i64::MAX; 2];
        }
        ground.advance((&ships, &flying), &roll, t);
        for side in 0..2u8 {
            let s = usize::from(side);
            if held[s] == Some(t) {
                held[s] = None;
                ground.hold(side);
                watch.check_at[s] = None;
            }
        }
        while let Some(&(_, p, task)) = tasks.peek().filter(|w| w.0 <= t) {
            tasks.next();
            // One with nothing left, or on its way out, hears nothing.
            let here = ships.iter().enumerate();
            let mut here = here.filter(|&(i, s)| ground.piece(i) == Some(p) && s.present());
            let Some((_, first)) = here.find(|(_, s)| !s.fighter) else {
                continue;
            };
            if watch.going(first) {
                continue;
            }
            match (task, first.group.filter(|_| first.can_leave())) {
                (Task::Retreat, None) => continue,
                (Task::Retreat, Some(g)) => watch.told.push((first.side, g, t + RETREAT_DELAY)),
                _ => {}
            }
            ground.tell(&ships, p, task, t);
        }
        for side in 0..2u8 {
            if watch.check_at[usize::from(side)] == Some(t) {
                watch.decide(&ships, side, t, ai);
                if watch.away_at[usize::from(side)] == Some(t + RETREAT_DELAY) {
                    ground.retreat(&ships, side);
                }
            }
        }
        if shooters {
            roll.refresh(&ships);
            volleys += tactics::act(
                &mut ships,
                &mut flying,
                &mut ground,
                &mut roll,
                t,
                [&mut *ai, &mut *rng],
                film.as_deref_mut(),
            );
            due_at.extend(ships[due_at.len()..].iter().map(due_of));
            gone.resize(ships.len(), false);
        }
        // Everything due at that instant acts, even on a ship destroyed
        // during it: ship fire and launches first, in ship order, then
        // arriving missiles in launch order.
        roll.refresh(&ships);
        let acting: Vec<usize> = roll
            .living
            .iter()
            .copied()
            .filter(|&i| due_at[i] == t)
            .collect();
        // Nothing moves while the instant's guns fire.
        let mut reach = ground.reach();
        // The sides and pieces whose guns found nothing to aim at since
        // the last shot or launch: the others there would find nothing
        // either, and looking draws nothing ([`aim`] depends only on the
        // side and the piece).
        let mut blind: Vec<(u8, Option<usize>)> = Vec::new();
        let mut tally = Tally::default();
        for &i in &acting {
            let source = if ships[i].fighter {
                Source::Launched(false, ships[i].launched_at)
            } else {
                Source::Guns
            };
            for m in 0..ships[i].mounts.len() {
                if ships[i].mounts[m].ready_at != t {
                    continue;
                }
                let weapon = ships[i].mounts[m].weapon;
                if shooters {
                    let next = match tactics::quarry(
                        &ships,
                        &flying,
                        &mut ground,
                        i,
                        t,
                        ai,
                        film.as_deref_mut(),
                    ) {
                        Err(flight) => t + flight,
                        Ok(list) => {
                            if let Some(to) = pick(&list, rng) {
                                let near = Fixed::from_int(STRIKE_RANGE);
                                let at = match (ground.tactics_off(i, t), to) {
                                    (Some(off), _) => off,
                                    (None, Target::Ship(k)) => near.min(ground.between(i, k)),
                                    (None, Target::Missile(_)) => near,
                                };
                                let shot = ground.fighters_shot(&ships, i, (at, to), t);
                                let hit =
                                    strike(&mut ships, &mut flying, to, &weapon, shot, t, rng);
                                volleys += 1;
                                if let Ground::Map {
                                    tactics: Some(x), ..
                                } = &mut ground
                                {
                                    x.fired();
                                }
                                if let Some(film) = film.as_deref_mut() {
                                    note_shot(
                                        film,
                                        &mut tally,
                                        t,
                                        (i, source),
                                        (&ships, to),
                                        &weapon,
                                        &hit,
                                    );
                                }
                            }
                            next_fire(t, &weapon)
                        }
                    };
                    ships[i].mounts[m].ready_at = next.max(t + 1);
                    continue;
                }
                // A weapon with no delay would fire forever at one instant.
                let key = (ships[i].side, ground.piece(i));
                let fighter = ships[i].fighter;
                let fired = if !fighter && blind.contains(&key) {
                    None
                } else {
                    shoot(
                        &mut ships,
                        &mut flying,
                        i,
                        &weapon,
                        (&ground, &reach, &roll),
                        t,
                        rng,
                    )
                };
                match fired {
                    Some(_) => blind.clear(),
                    None if !fighter && !blind.contains(&key) => blind.push(key),
                    None => {}
                }
                ships[i].mounts[m].ready_at = match fired {
                    None => t + LOOK_AGAIN,
                    Some(_) => next_fire(t, &weapon).max(t + 1),
                };
                volleys += u32::from(fired.is_some());
                if let (Some(film), Some((target, hit))) = (film.as_deref_mut(), fired) {
                    note_shot(
                        film,
                        &mut tally,
                        t,
                        (i, source),
                        (&ships, target),
                        &weapon,
                        &hit,
                    );
                }
            }
            for r in 0..ships[i].racks.len() {
                let rm = ships[i].racks[r];
                if rm.ready_at != t || rm.ammo == 0 {
                    continue;
                }
                if ground.spares(i) && !sees(&ships, &roll, &reach, i) {
                    ships[i].racks[r].ready_at = t + LOOK_AGAIN;
                    continue;
                }
                ships[i].racks[r].ammo -= 1;
                ships[i].racks[r].ready_at = next_fire(t, &rm.rack.warhead).max(t + 1);
                let sent = launch(
                    &ships,
                    &mut flying,
                    i,
                    &rm.rack,
                    (&ground, &reach, &roll),
                    t,
                    rng,
                );
                blind.clear();
                if let Some(film) = film.as_deref_mut() {
                    film.racks(t, film.actors.get(i).map(|a| a.piece), &ships);
                    if let Some((to, lands)) = sent {
                        film.note(t, Happening::Missiles { from: i, to, lands });
                    }
                }
            }
        }
        let mut way_to: Vec<((u8, Option<usize>), Fixed)> = Vec::new();
        for &i in &acting {
            for b in 0..ships[i].bays.len() {
                let bm = ships[i].bays[b];
                if bm.ready_at != t {
                    continue;
                }
                if ground.spares(i) && !sees(&ships, &roll, &reach, i) {
                    ships[i].bays[b].ready_at = t + LOOK_AGAIN;
                    continue;
                }
                ships[i].bays[b].ready_at = t + BAY_RELAUNCH;
                // The same from everywhere in a piece, unless there are
                // only fighters to go for, as more of them come.
                let key = (ships[i].side, ground.piece(i));
                let nearest = match way_to.iter().find(|w| w.0 == key) {
                    Some(&(_, nearest)) => nearest,
                    None => {
                        let targets = prey(&ships, &roll, ships[i].side);
                        let to = targets.iter().map(|&k| ground.between(i, k));
                        let nearest = to.min().unwrap_or(Fixed::ZERO);
                        if targets.first().is_some_and(|&k| !ships[k].fighter) {
                            way_to.push((key, nearest));
                        }
                        nearest
                    }
                };
                let way = (nearest - Fixed::from_int(STRIKE_RANGE)).max(Fixed::ZERO);
                let flight = flight_time(way, FIGHTER_SPEED);
                let (side, group) = (ships[i].side, ships[i].group);
                let first = ships[i].launches_first(b);
                ships.push(CombatShip::launched(side, group, &bm.bay, t, flight));
                roll.add(&ships, ships.len() - 1);
                due_at.push(due(&ships[ships.len() - 1]));
                ground.launched_from(i);
                reach.launched_from(i);
                gone.push(false);
                if let Some(film) = film.as_deref_mut() {
                    film.actors.push(Actor {
                        side,
                        piece: film.actors.get(i).map_or(0, |a| a.piece),
                        party: film.actors.get(i).map_or(Party::Planet(0), |a| a.party),
                        kind: ActorKind::Fighter {
                            from: i,
                            at: t,
                            first,
                        },
                    });
                }
            }
        }
        for &i in &acting {
            due_at[i] = due_of(&ships[i]);
        }
        flying.retain(|m| !m.defenses.destroyed);
        // At most instants none arrives, and there may be hundreds.
        let mut now = Vec::new();
        if flying.iter().any(|m| m.arrive_at == t) {
            (now, flying) = flying.into_iter().partition(|m| m.arrive_at == t);
        }
        // The missiles that fly together pick what they hit before any goes
        // off, so some are spent on ships already lost.
        let at_once = ground.tactics().is_some_and(Tactics::picks_at_once);
        let mut picked: Vec<(MissileVolley, Marks)> = Vec::new();
        for m in now {
            let who = m.volley(&ships);
            let known = picked.iter().position(|p| at_once && p.0 == who);
            let known = known.unwrap_or_else(|| {
                picked.push((who, Marks::of(&ships, &flying, &roll, &m, &ground)));
                picked.len() - 1
            });
            let marks = &picked[known].1;
            match explode(&mut ships, &mut flying, (&roll, marks), &m, &ground, t, rng) {
                Burst::Hit(k, struck, taken) => {
                    volleys += 1;
                    if let Some(film) = film.as_deref_mut() {
                        let from = m.launcher;
                        film.note(
                            t,
                            Happening::Burst {
                                from,
                                to: k,
                                struck,
                            },
                        );
                        let source = Source::Launched(true, m.launched_at);
                        tally.add(film, (from, source), k, taken);
                    }
                }
                Burst::Met => {
                    volleys += 1;
                    if let Some(film) = film.as_deref_mut() {
                        film.note(t, Happening::Intercept { from: m.launcher });
                    }
                }
                Burst::After(next) => {
                    // The film has not seen it off to there yet.
                    if let Some(film) = film.as_deref_mut().filter(|_| m.foe.is_some()) {
                        let (from, to, lands) = (next.launcher, next.aim, next.arrive_at);
                        film.note(t, Happening::Missiles { from, to, lands });
                    }
                    flying.push(*next);
                }
                Burst::Lost => {}
            }
        }
        if let Some(film) = film.as_deref_mut() {
            tally.show(film, t);
            for (who, (s, gone)) in ships.iter().zip(&mut gone).enumerate() {
                if !s.alive() && !*gone {
                    *gone = true;
                    film.note(t, Happening::Lost { who });
                }
            }
        }
        ended_at = t;
    }
    if let Some(film) = film {
        ground.film((&ships, &flying), &full, ended_at, film);
        film.decided = (!harmless).then_some(over.unwrap_or(ended_at));
        film.length = ended_at;
    }
    let left = sides_left(&ships, &roll);
    BattleReport {
        winner: decided.or(left.1.filter(|_| left.0 == 1 && !goes_on)),
        ships,
        ended_at,
        volleys,
    }
}

/// Keep a weapon's shots from ship `i` in the film, and what they took in
/// the tally.
fn note_shot(
    film: &mut Film,
    tally: &mut Tally,
    t: i64,
    (i, source): (usize, Source),
    (ships, target): (&[CombatShip], Target),
    weapon: &Weapon,
    hit: &Struck,
) {
    let Target::Ship(to) = target else {
        film.note(t, Happening::Intercept { from: i });
        return;
    };
    // The original marks the end of the last ship of a stack (`0x470a30`),
    // but no planet's. In a battle each ship and fighter is a stack.
    let last = !ships[to].planet;
    for (bits, count) in hit.kinds() {
        let ended = last && bits & struck::DESTROYED != 0;
        let shot = Happening::Shot {
            from: i,
            to,
            visual: weapon.visual,
            struck: bits | if ended { struck::LAST } else { 0 },
            by: hit.by,
            count,
        };
        film.note(t, shot);
    }
    tally.add(film, (i, source), to, hit.taken);
}

/// Hundredths of a second between a side's looks at who is left (the
/// goal's `+0x3c`, 5.0), before the jitter.
pub const END_CHECK: i64 = 500;

/// How long a battle goes on once it is decided or its time is up (the goal's
/// `+0x40`, 10.0, in `0x544d10`): whoever is left flies and fires on.
pub const CLOSING: i64 = 1000;

/// When a side looks next at who is left: [`END_CHECK`] on, give or take
/// a third of it in tenths of a second (a coin flip, then a roll below
/// 18), as its other timers are drawn.
fn next_look(t: i64, ai: &mut GameRng) -> i64 {
    let down = ai.range_i64(0, 2) == 0;
    let tenths = ai.range_i64(0, 18);
    t + END_CHECK + if down { -tenths } else { tenths } * 10
}

/// Whether a side still has something in the fight that keeps a battle
/// on: a ship of a task force, a system ship, a fighter or a missile in
/// flight, and with `planets` a planet that is.
fn standing(
    ships: &[CombatShip],
    roll: &Roll,
    flying: &[Missile],
    side: u8,
    planets: bool,
) -> bool {
    roll.living
        .iter()
        .map(|&i| &ships[i])
        .any(|s| s.side == side && s.present() && (planets || !s.planet))
        || flying
            .iter()
            .any(|m| m.side == side && !m.defenses.destroyed)
}

/// One of `list` by chance.
fn pick<T: Copy>(list: &[T], rng: &mut GameRng) -> Option<T> {
    let n = i64::try_from(list.len()).ok().filter(|&n| n > 0)?;
    list.get(rng.range_i64(0, n) as usize).copied()
}

/// The enemies a missile or a fighter goes for: ships and planets, and
/// fighters only when there is nothing else (`0x550ad0`, `0x551a00`).
fn prey(ships: &[CombatShip], roll: &Roll, side: u8) -> Vec<usize> {
    let left = |list: &[usize]| -> Vec<usize> {
        let list = list.iter().copied();
        list.filter(|&i| ships[i].present()).collect()
    };
    let [big, fighters] = &roll.foes[usize::from(side)];
    let big = left(big);
    if big.is_empty() {
        left(fighters)
    } else {
        big
    }
}

/// What a ship or planet aims at (`0x54b230`): the enemy missiles in
/// flight that were launched first, then the fighters that were, when
/// they are within [`DEFENSE_RANGE`]; otherwise a ship or planet in range,
/// of the task force it is after before any other. Within what it picks,
/// each is as likely.
fn aim(
    ships: &[CombatShip],
    flying: &[Missile],
    i: usize,
    (ground, guns, roll): (&Ground, &Reach, &Roll),
    t: i64,
    rng: &mut GameRng,
) -> Option<Target> {
    let side = ships[i].side;
    let near = Fixed::from_int(DEFENSE_RANGE);
    let seen = |m: &Missile| {
        m.side != side
            && !m.defenses.destroyed
            && m.launched_at < t
            && closing(m.way, MISSILE_SPEED, m.launched_at, m.reach, t) <= near
    };
    if let Some(first) = flying.iter().find(|m| seen(m)) {
        let key = (first.side, first.from, first.launched_at);
        let group: Vec<usize> = (0..flying.len())
            .filter(|&i| {
                let m = &flying[i];
                (m.side, m.from, m.launched_at) == key && !m.defenses.destroyed
            })
            .collect();
        return pick(&group, rng).map(Target::Missile);
    }
    let reach = Fixed::from_int(STRIKE_RANGE);
    let [ships_of, fighters_of] = &roll.foes[usize::from(side)];
    let foe = |k: &usize| ships[*k].present();
    let fighters: Vec<usize> = fighters_of
        .iter()
        .copied()
        .filter(foe)
        .filter(|&k| {
            let s = &ships[k];
            s.launched_at < t
                && closing(
                    guns.between(ground, i, k),
                    FIGHTER_SPEED,
                    s.launched_at,
                    reach,
                    t,
                ) <= near
        })
        .collect();
    if let Some(&first) = fighters.first() {
        let key = (ships[first].group, ships[first].launched_at);
        let group: Vec<usize> = fighters
            .into_iter()
            .filter(|&i| (ships[i].group, ships[i].launched_at) == key)
            .collect();
        return pick(&group, rng).map(Target::Ship);
    }
    // As `prey`: fighters only when there is nothing else.
    let list = if ships_of.iter().any(foe) {
        ships_of
    } else {
        fighters_of
    };
    let mut here: Vec<usize> = list
        .iter()
        .copied()
        .filter(foe)
        .filter(|&k| guns.has(i, k))
        .collect();
    if here.iter().any(|&k| ground.is_after(i, k)) {
        here.retain(|&k| ground.is_after(i, k));
    }
    pick(&here, rng).map(Target::Ship)
}

/// One firing of a mount of ship `i`, and what at, if there is anything.
fn shoot(
    ships: &mut [CombatShip],
    flying: &mut [Missile],
    i: usize,
    weapon: &Weapon,
    (ground, guns, roll): (&Ground, &Reach, &Roll),
    t: i64,
    rng: &mut GameRng,
) -> Option<(Target, Struck)> {
    let side = ships[i].side;
    let reach = Fixed::from_int(STRIKE_RANGE);
    let aimed = if ships[i].fighter {
        pick(&prey(ships, roll, side), rng).map(Target::Ship)
    } else {
        aim(ships, flying, i, (ground, guns, roll), t, rng)
    }?;
    let at = match aimed {
        Target::Missile(k) => {
            let m = &flying[k];
            closing(m.way, MISSILE_SPEED, m.launched_at, m.reach, t)
        }
        Target::Ship(k) => {
            let distance = ground.between(i, k);
            if ships[i].fighter {
                reach.min(distance)
            } else if ships[k].fighter {
                closing(distance, FIGHTER_SPEED, ships[k].launched_at, reach, t)
            } else {
                distance
            }
        }
    };
    let hit = strike(ships, flying, aimed, weapon, Shot::at(at), t, rng);
    Some((aimed, hit))
}

/// A volley of `weapon` at `target`, fired as `shot` says: its hits by their
/// result bits and what they took.
fn strike(
    ships: &mut [CombatShip],
    flying: &mut [Missile],
    target: Target,
    weapon: &Weapon,
    shot: Shot,
    t: i64,
    rng: &mut GameRng,
) -> Struck {
    let target = match target {
        Target::Ship(k) => &mut ships[k].defenses,
        Target::Missile(k) => &mut flying[k].defenses,
    };
    let volley = fire(weapon, &shot, rng);
    let by = u32::try_from(volley.damage.trunc() + 1).unwrap_or(0);
    let mut hit = Struck::new(by, volley.misses);
    let mut ended = false;
    for _ in 0..volley.hits {
        let damage = weapon.roll(volley.damage, rng);
        let r = target.take(weapon.hit(damage, t), rng);
        // Nothing is counted past the one that ends it (`0x470a30`).
        if !ended {
            hit.add(&r);
        }
        ended |= r.destroyed;
    }
    hit
}

/// Whether any enemy ship or planet is within ship `i`'s guns' reach.
fn sees(ships: &[CombatShip], roll: &Roll, guns: &Reach, i: usize) -> bool {
    let prey = prey(ships, roll, ships[i].side);
    prey.into_iter().any(|k| guns.has(i, k))
}

/// A rack of ship `i` launches: as many missiles as its warhead has
/// shots, all sent at one enemy's task force. Which, and when they land.
fn launch(
    ships: &[CombatShip],
    flying: &mut Vec<Missile>,
    i: usize,
    rack: &Rack,
    (ground, guns, roll): (&Ground, &Reach, &Roll),
    t: i64,
    rng: &mut GameRng,
) -> Option<(usize, i64)> {
    let mut targets = prey(ships, roll, ships[i].side);
    // A person's choice goes first, and so does the aim of a task force
    // under cover.
    if (ground.led(i) || ground.covers(i)) && targets.iter().any(|&k| ground.is_after(i, k)) {
        targets.retain(|&k| ground.is_after(i, k));
    }
    if ground.spares(i) {
        targets.retain(|&k| guns.has(i, k));
    }
    let aim = pick(&targets, rng)?;
    let distance = ground.between(i, aim);
    Some((aim, send(ships, flying, i, rack, distance, (aim, None), t)))
}

/// A rack of ship `i` launches at ship `aim`'s task force, `distance` off.
/// When the missiles land.
fn send(
    ships: &[CombatShip],
    flying: &mut Vec<Missile>,
    i: usize,
    rack: &Rack,
    distance: Fixed,
    (aim, foe): (usize, Option<tactics::Aim>),
    t: i64,
) -> i64 {
    let reach = Fixed::from_int(if ships[aim].planet {
        PLANET_STRIKE_RANGE
    } else {
        STRIKE_RANGE
    });
    let way = (distance - reach).max(Fixed::ZERO);
    let missile = Missile {
        side: ships[i].side,
        from: match ships[i].group {
            Some(g) => (Some(g), 0),
            None => (None, i),
        },
        launcher: i,
        launched_at: t,
        arrive_at: t + flight_time(way, MISSILE_SPEED),
        way: distance,
        reach,
        aim,
        foe,
        warhead: Weapon {
            shots: 1,
            ..rack.warhead
        },
        defenses: rack.missile,
    };
    flying.extend((0..rack.warhead.shots).map(|_| missile));
    missile.arrive_at
}

/// What becomes of a missile that got through.
enum Burst {
    /// It went off at this one, the hits' result bits and what they took.
    Hit(usize, u8, Taken),
    /// It went off at one of the missiles or fighters it was sent at.
    Met,
    /// What it was sent at is gone: it flies on at the nearest enemy.
    After(Box<Missile>),
    /// Nothing is left to go after.
    Lost,
}

/// The missiles that fly together: their side, where they are from, when
/// they left and what they are after (a task force, or one by itself).
type MissileVolley = (
    u8,
    (Option<u32>, usize),
    i64,
    Result<u32, usize>,
    Option<tactics::Aim>,
);

impl Missile {
    fn volley(&self, ships: &[CombatShip]) -> MissileVolley {
        let at = ships[self.aim].group.ok_or(self.aim);
        (self.side, self.from, self.launched_at, at, self.foe)
    }
}

/// What a missile that got through can hit.
struct Marks {
    /// What is left of the missiles or fighters it was sent at.
    foes: Vec<Target>,
    /// What is left of the task force it was sent at.
    own: Vec<usize>,
}

impl Marks {
    fn of(
        ships: &[CombatShip],
        flying: &[Missile],
        roll: &Roll,
        m: &Missile,
        ground: &Ground,
    ) -> Self {
        let foes = match (m.foe, ground) {
            (
                Some(foe),
                Ground::Map {
                    of,
                    tactics: Some(x),
                    ..
                },
            ) => x.marks(ships, flying, of, foe),
            _ => Vec::new(),
        };
        let sent_at = &ships[m.aim];
        let own = prey(ships, roll, m.side).into_iter().filter(|&i| {
            i == m.aim
                || (sent_at.group.is_some()
                    && ships[i].group == sent_at.group
                    && ships[i].fighter == sent_at.fighter)
        });
        Self {
            foes,
            own: own.collect(),
        }
    }
}

/// A missile that got through goes off at a random ship of the task force
/// it was sent at. When none of that is left, it turns on the nearest
/// ship, orbital or planet from where its target was, or a fighter only
/// when there is none of those (`0x550ad0`, `0x551a00`), and flies on to
/// it.
fn explode(
    ships: &mut [CombatShip],
    flying: &mut [Missile],
    (roll, marks): (&Roll, &Marks),
    m: &Missile,
    ground: &Ground,
    t: i64,
    rng: &mut GameRng,
) -> Burst {
    if let Some(target) = pick(&marks.foes, rng) {
        let at = m.reach.min(m.way);
        strike(ships, flying, target, &m.warhead, Shot::at(at), t, rng);
        return Burst::Met;
    }
    if marks.own.is_empty() {
        let targets = prey(ships, roll, m.side);
        let Some(&aim) = targets
            .iter()
            .min_by_key(|&&k| (ground.between(m.aim, k), k))
        else {
            return Burst::Lost;
        };
        let reach = Fixed::from_int(if ships[aim].planet {
            PLANET_STRIKE_RANGE
        } else {
            STRIKE_RANGE
        });
        let distance = ground.between(m.aim, aim);
        let way = (distance - reach).max(Fixed::ZERO);
        return Burst::After(Box::new(Missile {
            launched_at: t,
            arrive_at: (t + flight_time(way, MISSILE_SPEED)).max(t + 1),
            way: distance,
            reach,
            aim,
            foe: None,
            ..*m
        }));
    }
    let Some(k) = pick(&marks.own, rng) else {
        return Burst::Lost;
    };
    let volley = fire(&m.warhead, &Shot::at(m.reach.min(m.way)), rng);
    let (mut struck, mut taken) = (0, Taken::default());
    for _ in 0..volley.hits {
        let hit = m.warhead.hit(m.warhead.roll(volley.damage, rng), t);
        let r = ships[k].defenses.take(hit, rng);
        struck |= crate::film::struck::of(&r);
        taken.add(&r);
    }
    Burst::Hit(k, struck, taken)
}

/// Two empires that fight at a star this turn.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Conflict {
    pub star: StarId,
    /// The lower empire id first.
    pub empires: (EmpireId, EmpireId),
    /// The empires that join each of the two, in id order.
    pub allies: [Vec<EmpireId>; 2],
}

impl Conflict {
    /// Every empire of each side, the main one first.
    pub fn sides(&self) -> [Vec<EmpireId>; 2] {
        let main = [self.empires.0, self.empires.1];
        [0, 1].map(|i| {
            std::iter::once(main[i])
                .chain(self.allies[i].iter().copied())
                .collect()
        })
    }
}

/// What a battle's missions do with it (pass 209).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Fight,
    /// The missions call it off.
    NoFight,
    /// This side wins without a fight.
    Won(usize),
}

/// A battle's missions, the planet it is fought at and what comes of it.
struct Plan {
    missions: [u8; 2],
    at: Option<usize>,
    outcome: Outcome,
    /// How it was set up; the combat scheduler shows those with a person.
    scheduled: crate::battle_missions::Scheduled,
}

/// The defence bases that keep a planet from being taken without a
/// fight: `PlnShd01`, `MisBase1`, `BeamBase` and `SpaceBas`.
const BASES: [&str; 4] = ["PlnShd01", "MisBase1", "BeamBase", "SpaceBas"];

/// A battle as the turn finds it (`0x4d0a50`), before any is fought.
struct Found {
    /// The task forces each side brings.
    forces: [Vec<u32>; 2],
    /// How many ships each side has there.
    ships: [usize; 2],
    open: [crate::battle_missions::Open; 2],
    /// The computer's mission for each side, and the planet it is for.
    missions: [u8; 2],
    targets: [Option<usize>; 2],
    strength: [Vec<usize>; 2],
}

/// The task forces `ships` are in, each once, in the ships' order.
fn forces_of(state: &crate::GameState, ships: &[usize]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for &s in ships {
        if let Some(t) = state.fleets.ships[s].task_force {
            if !out.contains(&(t.0 as usize)) {
                out.push(t.0 as usize);
            }
        }
    }
    out
}

/// What finding a battle settles: who is in it, the missions each side may
/// take, the computer's choice for every side (`0x634c50`, a person's too
/// until the combat scheduler lets them change it), drawn from one generator
/// for the star and the empires, and the strengths the scheduler shows
/// (`0x474fe0`).
fn found(
    state: &crate::GameState,
    star: StarId,
    owners: &[Vec<EmpireId>; 2],
    sides: &[Vec<usize>; 2],
    planets: &[Vec<(EmpireId, usize)>; 2],
) -> Found {
    use crate::battle_missions as bm;
    let task_forces = |i: usize| forces_of(state, &sides[i]);
    let side = |i: usize| bm::Side {
        empires: owners[i].clone(),
        task_forces: task_forces(i),
        planets: planets[i].iter().map(|&(_, p)| p).collect(),
    };
    let views = [side(0), side(1)];
    // Orbital ships are no fleet: they stay with their planet.
    let fleet = |i: usize| {
        let mut ships = sides[i].iter().map(|&s| &state.fleets.ships[s]);
        ships.any(|s| state.past.older_scheduler_rows || !is_orbital(state, s))
    };
    let open = bm::open(
        [!planets[0].is_empty(), !planets[1].is_empty()],
        [fleet(0), fleet(1)],
    );
    // Seeded with the star and the sum of the empires' slots (bytes).
    let sum = owners
        .iter()
        .flatten()
        .fold(0u8, |a, e| a.wrapping_add(e.0 as u8));
    let key = (3 << 32) | (u64::from(star.0) << 8) | u64::from(sum);
    let slots = owners.iter().flatten().fold(0u8, |a, &e| {
        a.wrapping_add(state.empire(e).map_or(e.0 as u8, |e| e.slot))
    });
    let mut missions = [bm::NONE; 2];
    let mut targets = [None; 2];
    for i in 0..2 {
        // Both sides start the same dice.
        let mut dice = if state.past.older_landings {
            bm::Dice::Game(state.rng(crate::state::streams::COMBAT, key))
        } else {
            bm::Dice::of_battle(state.turn, star, slots)
        };
        let (code, planet) =
            bm::choose(state, star, (&views[i], &views[1 - i]), &open[i], &mut dice);
        let (m, t) = bm::settle(code, planet, &open[i]);
        missions[i] = m;
        targets[i] = t;
    }
    Found {
        forces: [0, 1].map(|i| task_forces(i).iter().map(|&t| t as u32).collect()),
        ships: [sides[0].len(), sides[1].len()],
        open,
        missions,
        targets,
        strength: strengths(state, star, owners, sides, planets, missions, targets),
    }
}

/// Each side's mission and what they make of the battle (pass 209, see
/// [`crate::battle_missions`]), as it starts: the computer's choices with a
/// person's in their place. In a battle with a person in it the missions are
/// paired: the fight may be called off, or, at a planet with no defence base
/// whose side has no ships here (in version 1.3 none that [`can_defend`]), won by the
/// other side at once. So are they
/// in a battle of the game's own player's empire while the computer has it
/// (`GameState::pairs_missions`). Then the battle is set up from them (`0x46b480`). `sides` are the ships still there.
fn plan(
    state: &crate::GameState,
    star: StarId,
    owners: &[Vec<EmpireId>; 2],
    sides: &[Vec<usize>; 2],
    planets: &[Vec<(EmpireId, usize)>; 2],
    found: &Found,
    (chosen, aims): (
        &[crate::battle_orders::Chosen],
        &[crate::battle_orders::Aim],
    ),
) -> Plan {
    use crate::battle_missions as bm;
    let open = found.open;
    let mut missions = found.missions;
    let mut targets = found.targets;
    // A person's choice, where it is open to their side.
    for i in 0..2 {
        let mine = chosen.iter().rev().find(|m| {
            m.star == star && owners[i].contains(&m.by) && owners[1 - i].contains(&m.against)
        });
        if let Some(m) = mine {
            if open[i]
                .get(usize::from(m.mission))
                .copied()
                .unwrap_or(false)
            {
                if m.mission != missions[i] {
                    targets[i] = None;
                }
                missions[i] = m.mission;
            }
        }
    }
    // The coins are seeded with the star.
    let coin = || {
        state
            .rng(crate::state::streams::COMBAT, (4 << 32) | u64::from(star.0))
            .range_i64(0, 100)
    };
    let person = owners.iter().flatten().any(|&o| {
        state
            .empire(o)
            .is_some_and(|e| e.controller == crate::Controller::Human)
    });
    // And the planet they chose, one of the other side's.
    for i in 0..2 {
        let aim = aims.iter().rev().find(|a| {
            a.star == star && owners[i].contains(&a.by) && owners[1 - i].contains(&a.against)
        });
        let system = state.galaxy.systems.get(star.0 as usize);
        let system = system.and_then(|s| s.as_ref());
        let at = aim.zip(system).and_then(|(a, s)| {
            let mut theirs = planets[1 - i].iter().map(|&(_, p)| p);
            theirs.find(|&p| s.planets.get(p).is_some_and(|q| q.orbit == a.orbit))
        });
        if at.is_some() && missions[i] == bm::ASSAULT {
            targets[i] = at;
        }
    }
    let went = missions;
    let aimed = targets;
    let scheduled = |came| bm::Scheduled {
        star,
        empires: [owners[0][0], owners[1][0]],
        sides: owners.clone(),
        ships: found.ships,
        strength: found.strength.clone(),
        left: Default::default(),
        recount: Default::default(),
        open,
        computer: found.missions,
        missions: went,
        targets: aimed,
        came,
        person,
        waits: Vec::new(),
        forces: found.forces.clone(),
    };
    if state.pairs_missions(owners) {
        let mut order: Vec<(usize, usize)> = (0..2)
            .flat_map(|i| planets[i].iter().map(move |&(_, p)| (p, i)))
            .collect();
        order.sort_unstable();
        let (pairing, at) = bm::pair(&mut missions, &mut targets, &order, coin);
        if pairing == bm::Pairing::NoFight {
            return Plan {
                missions,
                at: None,
                outcome: Outcome::NoFight,
                scheduled: scheduled(bm::Came::CalledOff),
            };
        }
        if let Some(p) = at {
            let held_by = (0..2).find(|&i| planets[i].iter().any(|&(_, q)| q == p));
            let bases = state
                .galaxy
                .systems
                .get(star.0 as usize)
                .and_then(|s| s.as_ref())
                .and_then(|s| s.planets.get(p))
                .is_some_and(|planet| {
                    BASES
                        .iter()
                        .any(|b| planet.buildings.contains(&crate::modifiers::Tag::new(b)))
                });
            if let Some(h) = held_by {
                // A task force counts here though an earlier battle took it
                // (the side's list, `0x467680`).
                // Nor is it asked whether the other side has a ship left (bug
                // 220).
                let fought = state.only_battles_fought_count();
                let forces =
                    !found.forces[h].is_empty() && !state.past.later_battles_anew && !fought;
                let taken = !fought || !sides[1 - h].is_empty();
                // Ships that cannot fight defend nothing in version 1.3
                // (bug 179).
                let held = match state.landings_are_fair() {
                    true => sides[h].iter().any(|&s| can_defend(state, s)),
                    false => !sides[h].is_empty(),
                };
                if !bases && !held && !forces && taken {
                    return Plan {
                        missions,
                        at: Some(p),
                        outcome: Outcome::Won(1 - h),
                        scheduled: scheduled(bm::Came::Won(1 - h, p)),
                    };
                }
            }
        }
        let at = bm::setup(&mut missions, targets, coin);
        return Plan {
            missions,
            at,
            outcome: Outcome::Fight,
            scheduled: scheduled(bm::Came::Fought(at)),
        };
    }
    let at = bm::setup(&mut missions, targets, coin);
    Plan {
        missions,
        at,
        outcome: Outcome::Fight,
        scheduled: scheduled(bm::Came::Fought(at)),
    }
}

/// The strength the combat scheduler shows for each empire of each side
/// (`0x471710`, as find battles ends, and again when the battle is over): the
/// ships in its task forces and its system ships.
/// When the computer's mission for a side (side 0 first) is to assault a
/// planet, the planet's owner gets one more for the planet and one for
/// each of its orbital ships (planet slots `0x27c` and `0x280`), which
/// count nowhere else.
fn strengths(
    state: &crate::GameState,
    star: StarId,
    owners: &[Vec<EmpireId>; 2],
    sides: &[Vec<usize>; 2],
    planets: &[Vec<(EmpireId, usize)>; 2],
    missions: [u8; 2],
    targets: [Option<usize>; 2],
) -> [Vec<usize>; 2] {
    let orbital = |s: &crate::fleet::Ship| is_orbital(state, s);
    let ships = &state.fleets.ships;
    let mut out = [0, 1].map(|i| {
        let count = |&e: &EmpireId| {
            let own = sides[i].iter().map(|&s| &ships[s]);
            own.filter(|s| s.owner == e && !orbital(s)).count()
        };
        owners[i].iter().map(count).collect::<Vec<_>>()
    });
    let target = (0..2)
        .find(|&i| missions[i] == crate::battle_missions::ASSAULT)
        .and_then(|i| targets[i]);
    let held = target.and_then(|t| {
        (0..2).find_map(|i| {
            let &(owner, _) = planets[i].iter().find(|&&(_, p)| p == t)?;
            Some((i, owner))
        })
    });
    let at = held.and_then(|(i, o)| Some((i, owners[i].iter().position(|&e| e == o)?, o)));
    let system = state.galaxy.systems.get(star.0 as usize);
    let system = system.and_then(|s| s.as_ref());
    let orbit = target.and_then(|t| system?.planets.get(t)).map(|p| p.orbit);
    if let Some((side, n, owner)) = at {
        let there = |s: &crate::fleet::Ship| match orbit {
            Some(o) => s.guards(star, o),
            None => s.star == star,
        };
        out[side][n] += 1 + ships
            .iter()
            .filter(|s| !s.gone && there(s) && s.owner == owner && orbital(s))
            .count();
    }
    out
}

/// The record of a battle that did not come to a fight: what each side
/// had, nothing lost. One side won it, or the missions called it off.
fn unfought(
    c: &Conflict,
    sides: &[Vec<usize>; 2],
    planets: &[Vec<(EmpireId, usize)>; 2],
    winner: Option<usize>,
) -> BattleRecord {
    let (a, b) = c.empires;
    BattleRecord {
        star: c.star,
        empires: [a, b],
        ships: [sides[0].len() as u32, sides[1].len() as u32],
        planets: [planets[0].len() as u32, planets[1].len() as u32],
        hull: [0; 2],
        lost: [0; 2],
        retreated: [0; 2],
        winner: winner.map(|side| [a, b][side]),
        called_off: winner.is_none(),
        allies: [0, 1].map(|i| {
            c.allies[i]
                .iter()
                .map(|&empire| Ally {
                    empire,
                    ships: 0,
                    planets: planets[i].iter().filter(|p| p.0 == empire).count() as u32,
                    lost: 0,
                    retreated: 0,
                })
                .collect()
        }),
        casualties: Vec::new(),
        film: None,
        fought: Default::default(),
    }
}

/// How much of `had` is `lost`, in percent as the battle reports give it
/// (`0x468970`): the share is cut to 1/65536 before it is multiplied by 100
/// and rounded, so a share of just half a percent can come out lower.
fn percent(lost: Fixed, had: Fixed) -> i64 {
    let share = lost.checked_div(had).unwrap_or(Fixed::ZERO);
    Fixed::from_raw(share.raw() * 100).round().clamp(0, 100)
}

/// Who at a star joins each side of a battle between `a` and `b`
/// (`0x4d0a50`). An ally of `a` (a defensive or full alliance, `0x5be220`)
/// that is hostile to `b` joins `a`, and one that is not looks on. Of the
/// rest, allies of `b` are asked the same. Then those who would meet
/// someone awkward stay out: two on one side who are hostile to each
/// other, or two on opposite sides who are not.
fn joiners(
    diplomacy: &crate::diplomacy::Diplomacy,
    present: &[EmpireId],
    (a, b): (EmpireId, EmpireId),
) -> [Vec<EmpireId>; 2] {
    let mut sides = [Vec::new(), Vec::new()];
    for &c in present.iter().filter(|&&c| c != a && c != b) {
        let (side, foe) = if diplomacy.allied(a, c) {
            (0, b)
        } else if diplomacy.allied(b, c) {
            (1, a)
        } else {
            continue;
        };
        if diplomacy.hostile(foe, c) {
            sides[side].push(c);
        }
    }
    let fits = |side: usize, c: EmpireId| {
        sides[side]
            .iter()
            .all(|&o| o == c || !diplomacy.hostile(c, o))
            && sides[1 - side].iter().all(|&o| diplomacy.hostile(c, o))
    };
    [0, 1].map(|i| sides[i].iter().copied().filter(|&c| fits(i, c)).collect())
}

/// `0x4d0a50` (find battles): at each star, the empires with a task force or
/// system ships there (not passing through on a lane, nor waiting in reserve:
/// [`in_reserve`]) in id order, then those with only planets, and one conflict
/// for each hostile pair in that order, with the allies that join it
/// ([`joiners`]). One of the two has ships: planets alone fight nobody, nor do
/// their orbital ships. Battles whose sides are allies of each other are then one
/// ([`merge`]): two allies at a star with an enemy fight it together, once.
/// Stars in id order.
pub fn find_battles(state: &crate::GameState) -> Vec<Conflict> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut present: BTreeMap<StarId, BTreeSet<EmpireId>> = BTreeMap::new();
    let mut shipped: BTreeSet<(StarId, EmpireId)> = BTreeSet::new();
    let past = state.past.older_scheduler_rows;
    let fleets = &state.fleets;
    for ship in fleets.ships.iter() {
        if ship.gone || in_reserve(state, ship) || !past && is_orbital(state, ship) {
            continue;
        }
        let moving = ship
            .task_force
            .and_then(|t| fleets.task_forces.get(t.0 as usize))
            .is_some_and(|t| t.travel.is_some() || t.expedition);
        if !moving {
            present.entry(ship.star).or_default().insert(ship.owner);
            shipped.insert((ship.star, ship.owner));
        }
    }
    for (i, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        for owner in system.planets.iter().filter_map(|p| p.owner) {
            present.entry(StarId(i as u32)).or_default().insert(owner);
        }
    }
    let mut out = Vec::new();
    for (star, empires) in present {
        let mut empires: Vec<EmpireId> = empires.into_iter().collect();
        let first = out.len();
        let mut fleets = empires.len();
        if !past {
            empires.sort_by_key(|&e| !shipped.contains(&(star, e)));
            fleets = empires.partition_point(|&e| shipped.contains(&(star, e)));
        }
        for (n, &a) in empires.iter().enumerate().take(fleets) {
            for &b in &empires[n + 1..] {
                if state.diplomacy.hostile(a, b) {
                    out.push(Conflict {
                        star,
                        empires: (a, b),
                        allies: joiners(&state.diplomacy, &empires, (a, b)),
                    });
                }
            }
        }
        if !state.past.allies_battle_apart {
            let here = out.split_off(first);
            out.extend(merge(&state.diplomacy, here));
        }
    }
    out
}

/// `0x473010`: of a star's battles, two are one when the first sides are
/// friends (one empire or allies, `0x5be220`), the second sides too, and
/// everyone on one side is hostile to everyone on the other (`0x5be180`); or,
/// when neither pair of sides are friends, when each side is friends with
/// the other battle's opposite one. The later battle's empires join the
/// earlier, and the search starts again.
fn merge(diplomacy: &crate::diplomacy::Diplomacy, mut battles: Vec<Conflict>) -> Vec<Conflict> {
    let friends = |a: &[EmpireId], b: &[EmpireId]| {
        a.iter()
            .all(|&x| b.iter().all(|&y| x == y || diplomacy.allied(x, y)))
    };
    let foes = |a: &[EmpireId], b: &[EmpireId]| {
        a.iter()
            .all(|&x| b.iter().all(|&y| x == y || diplomacy.hostile(x, y)))
    };
    // Whether the two are one, and if so whether the sides are crossed.
    let one = |x: &Conflict, y: &Conflict| {
        let (x, y) = (x.sides(), y.sides());
        match (friends(&x[0], &y[0]), friends(&x[1], &y[1])) {
            (true, true) => (foes(&x[0], &y[1]) && foes(&x[1], &y[0])).then_some(false),
            (false, false) => (friends(&x[0], &y[1]) && friends(&x[1], &y[0])).then_some(true),
            _ => None,
        }
    };
    loop {
        let found = (0..battles.len()).find_map(|i| {
            (i + 1..battles.len()).find_map(|j| Some((i, j, one(&battles[i], &battles[j])?)))
        });
        let Some((i, j, crossed)) = found else {
            return battles;
        };
        let theirs = battles.remove(j).sides();
        for (side, joining) in theirs.into_iter().enumerate() {
            let side = side ^ usize::from(crossed);
            for e in joining {
                if !battles[i].sides().iter().flatten().any(|&o| o == e) {
                    battles[i].allies[side].push(e);
                }
            }
        }
    }
}

/// Which earlier battles each battle waits for (`0x472820`): those that share
/// a task force with it, on either side. The original lets the computer's own
/// battles run as soon as they can, so through one of those a battle waits
/// for what that one waits for. System ships and planets hold nothing up.
/// `forces` are each battle's task forces, and whether a person is in it.
fn waits(forces: &[(Vec<usize>, bool)]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (n, (mine, _)) in forces.iter().enumerate() {
        let mut on = std::collections::BTreeSet::new();
        for (m, (theirs, person)) in forces[..n].iter().enumerate() {
            if !mine.iter().any(|t| theirs.contains(t)) {
                continue;
            }
            if *person {
                on.insert(m);
            } else {
                on.extend(out[m].iter().copied());
            }
        }
        out.push(on.into_iter().collect());
    }
    out
}

/// Combat clock at which a battle no one plays stops (`0x46caa0`, the
/// combat's `+0x2b` unset): half the game's combat timer, never under two
/// minutes. With no timer (-1 seconds in the original) half of it is below
/// two minutes too, so such a battle also stops at two minutes.
pub fn time_limit(timer: Option<u32>) -> i64 {
    let seconds = timer.map_or(-1, |m| i64::from(m) * 60);
    // The original halves a float: -0.5 for no timer.
    if seconds < 240 {
        12_000
    } else {
        seconds * 100 / 2
    }
}

/// Combat clock at which a battle that someone leads stops (the combat's
/// `+0x2b` set): the whole combat timer. With none the original goes on
/// for ever; here it stops after an hour.
pub fn led_time_limit(timer: Option<u32>) -> i64 {
    timer.map_or(360_000, |m| i64::from(m) * 6_000)
}

/// How long a battle goes on after the last thing in it that could fire
/// (five minutes; the port's own).
const QUIET_END: i64 = 30_000;

/// The most task forces a side brings to a battle (`0x9055d0`). Its system
/// ships count as one.
pub const MOST_TASK_FORCES: usize = 10;
/// The most of an empire's system ships that fight (`0x46bd90`).
pub const MOST_SYSTEM_SHIPS: usize = 18;

/// Whether a ship is one of a planet's orbital ships.
fn is_orbital(state: &crate::GameState, ship: &crate::fleet::Ship) -> bool {
    state
        .design(ship.owner, ship.design)
        .is_some_and(|d| d.kind == crate::fleet::HullKind::Orbital)
}

/// Whether a ship keeps a planet without bases from falling without a fight, in
/// version 1.3: one with a gun, a missile rack or a fighter bay, or one of a planet's
/// orbital ships.
fn can_defend(state: &crate::GameState, ship: usize) -> bool {
    let ship = &state.fleets.ships[ship];
    let design = state.design(ship.owner, ship.design);
    design.is_some_and(|d| {
        let arms = &d.combat;
        let armed = !(arms.mounts.is_empty() && arms.racks.is_empty() && arms.bays.is_empty());
        armed || d.kind == crate::fleet::HullKind::Orbital
    })
}

/// The task forces of `ships`, a side's of a battle won without a fight, get away as
/// from one that was fought. System ships have nowhere to go.
fn get_away(
    state: &mut crate::GameState,
    ships: &[usize],
    (record, side): (&mut BattleRecord, usize),
) {
    for &i in ships {
        let ship = &state.fleets.ships[i];
        if ship.task_force.is_some() {
            record.retreated[side] += 1;
            if let Some(ally) = record.ally_mut(side, ship.owner) {
                ally.retreated += 1;
            }
        }
    }
    for t in forces_of(state, ships) {
        turn_back(state, t);
    }
}

/// Whether a ship is one of its empire's system ships at a star.
fn is_system(state: &crate::GameState, ship: &crate::fleet::Ship) -> bool {
    ship.task_force.is_none()
        && state
            .design(ship.owner, ship.design)
            .is_some_and(|d| d.kind == crate::fleet::HullKind::System)
}

/// Whether a ship waits for a task force. The original keeps such ships on
/// the empire's own list (`+0x29c`), at no star, so they neither fight nor
/// are fought. The Guardian's ships stand with the system's.
pub fn in_reserve(state: &crate::GameState, ship: &crate::fleet::Ship) -> bool {
    ship.task_force.is_none()
        && ship.owner != crate::guardian::GUARDIAN
        && state
            .design(ship.owner, ship.design)
            .is_some_and(|d| d.kind == crate::fleet::HullKind::Star)
}

/// The ships a side (its empires, `owners`) fights with at a star, in id
/// order: those of its task forces not on a lane, and its system ships and
/// orbitals. Each empire's system ships are one more task force, "System
/// Defense Ships", with at most [`MOST_SYSTEM_SHIPS`] of them. Those count
/// first, then the task forces in id order, up to [`MOST_TASK_FORCES`] for
/// the side (`0x4d0a50`); the rest sit the battle out.
fn ships_at(state: &crate::GameState, star: StarId, owners: &[EmpireId]) -> Vec<usize> {
    let here = all_ships_at(state, star, owners);
    let fleets = &state.fleets;
    let is_system = |i: usize| is_system(state, &fleets.ships[i]);
    // How many system ships each empire has placed so far.
    let mut placed: std::collections::BTreeMap<EmpireId, usize> = here
        .iter()
        .filter(|&&i| is_system(i))
        .map(|&i| (fleets.ships[i].owner, 0))
        .collect();
    let forces: std::collections::BTreeSet<u32> = here
        .iter()
        .filter_map(|&i| fleets.ships[i].task_force.map(|t| t.0))
        .collect();
    let room = MOST_TASK_FORCES.saturating_sub(placed.len());
    let fights: Vec<u32> = forces.into_iter().take(room).collect();
    here.into_iter()
        .filter(|&i| match fleets.ships[i].task_force {
            Some(t) => fights.contains(&t.0),
            None if is_system(i) => {
                let n = placed.entry(fleets.ships[i].owner).or_default();
                *n += 1;
                *n <= MOST_SYSTEM_SHIPS
            }
            None => true,
        })
        .collect()
}

/// The ships of a side that are still there when its battle starts or ends:
/// those of the task forces it was found with (`forces`), but none that got
/// away from an earlier battle (`0x5256d0` and `0x471710` pass over `+0x2c`),
/// and what system ships there are now, at most [`MOST_SYSTEM_SHIPS`] of an
/// empire's.
fn still_at(
    state: &crate::GameState,
    star: StarId,
    owners: &[EmpireId],
    forces: &[u32],
) -> Vec<usize> {
    let fleets = &state.fleets;
    let mut placed: std::collections::BTreeMap<EmpireId, usize> = Default::default();
    let mut here = all_ships_at(state, star, owners);
    here.retain(|&i| {
        let s = &fleets.ships[i];
        if let Some(t) = s.task_force {
            let away = fleets.task_forces.get(t.0 as usize);
            return forces.contains(&t.0) && !away.is_some_and(|t| t.blocked);
        }
        let design = state.design(s.owner, s.design);
        if !design.is_some_and(|d| d.kind == crate::fleet::HullKind::System) {
            return true;
        }
        let n = placed.entry(s.owner).or_default();
        *n += 1;
        *n <= MOST_SYSTEM_SHIPS
    });
    here
}

/// Whether an empire has ships at a star that did not get away from a battle
/// there; a planet's orbital ships are none.
pub(crate) fn has_ships_left(state: &crate::GameState, star: StarId, empire: EmpireId) -> bool {
    let fleets = &state.fleets;
    let mut here = all_ships_at(state, star, &[empire]).into_iter();
    here.any(|i| {
        let s = &fleets.ships[i];
        let force = s
            .task_force
            .and_then(|t| fleets.task_forces.get(t.0 as usize));
        !force.is_some_and(|t| t.blocked) && !is_orbital(state, s)
    })
}

/// Put a side's ships in the order the original makes its task forces in
/// (`0x46bf70`): the task forces by id, and after them each empire's system
/// ships (`0x46bd90`). The first stands opposite the enemy and the rest
/// farther out on each side in turn, so the system ships are far off.
fn line_up(state: &crate::GameState, ships: &mut [usize]) {
    ships.sort_by_key(|&i| {
        let s = &state.fleets.ships[i];
        s.task_force.map_or((1, s.owner.0), |t| (0, t.0))
    });
}

/// The ships some empires have at a star, not on a lane nor in reserve, in
/// id order.
fn all_ships_at(state: &crate::GameState, star: StarId, owners: &[EmpireId]) -> Vec<usize> {
    let fleets = &state.fleets;
    (0..fleets.ships.len())
        .filter(|&i| {
            let s = &fleets.ships[i];
            !s.gone
                && owners.contains(&s.owner)
                && s.star == star
                && !in_reserve(state, s)
                && !s
                    .task_force
                    .and_then(|t| fleets.task_forces.get(t.0 as usize))
                    .is_some_and(|t| {
                        let away = t.expedition && !state.past.older_scheduler_rows;
                        t.travel.is_some() || away
                    })
        })
        .collect()
}

/// The planets each empire of a side owns at a star, with their owners.
fn planets_of(
    state: &crate::GameState,
    star: StarId,
    owners: &[EmpireId],
) -> Vec<(EmpireId, usize)> {
    let of = |&o: &EmpireId| planets_at(state, star, o).into_iter().map(move |p| (o, p));
    owners.iter().flat_map(of).collect()
}

/// The planets one empire owns at a star, in orbit order.
fn planets_at(state: &crate::GameState, star: StarId, owner: EmpireId) -> Vec<usize> {
    state
        .galaxy
        .systems
        .get(star.0 as usize)
        .and_then(|s| s.as_ref())
        .map(|s| {
            (0..s.planets.len())
                .filter(|&i| s.planets[i].owner == Some(owner))
                .collect()
        })
        .unwrap_or_default()
}

/// The parts an empire's planets fight with (none without the designer's
/// rules).
fn arsenal(state: &crate::GameState, empire: EmpireId) -> crate::planet_combat::Arsenal {
    let (Some(fleet), Some(races), Some(e)) = (
        state.fleet_rules.as_ref(),
        state.races.as_ref(),
        state.empire(empire),
    ) else {
        return Default::default();
    };
    let Some(design) = fleet.design.as_ref() else {
        return Default::default();
    };
    crate::planet_combat::Arsenal::of_empire(design, &races.research, &e.tech, &fleet.weapons)
}

/// The shield `planet` would fight behind: how much it stops of what gets
/// through, and its strength; `None` without its generator.
pub fn planet_shield(
    state: &crate::GameState,
    planet: &crate::system::Planet,
) -> Option<[Fixed; 2]> {
    let races = state.races.as_ref()?;
    let parts = arsenal(state, planet.owner?);
    let generator = crate::modifiers::Tag::new("PlnShd01");
    let built = planet.buildings.contains(&generator).then_some(generator)?;
    let ship = crate::planet_combat::combatant(0, &parts, &races.research, &[built]);
    ship.defenses.shield.map(|s| [s.block, s.strength])
}

/// What the planet screen says of `planet`'s shield (`0x57c750`): how much
/// it stops, the generator's own ` StpPow` or all, and the `PlanShld` on
/// the planet's list (slot `0xe4`, `0x6a8fe0`). Neither is what it fights
/// with ([`planet_shield`]): the generator keeps its figures under other
/// tags (`docs/original-bugs.md`). `None` without its generator.
pub fn shield_shown(
    state: &crate::GameState,
    planet: &crate::system::Planet,
) -> Option<[Fixed; 2]> {
    use crate::modifiers::{Modifiers, Tag};
    let races = state.races.as_ref()?;
    let generator = Tag::new("PlnShd01");
    planet.buildings.contains(&generator).then_some(())?;
    let own = Modifiers(crate::planet_buildings::values(&races.research, generator).to_vec());
    let stops = own.apply(Tag::new("StpPow"), Fixed::ONE);
    let strength = crate::homeworld::own_modifiers(state, planet).add(Tag::new("PlanShld"));
    Some([stops, strength])
}

/// Space combat: each conflict, in order, fought out with
/// [`resolve_with_retreats`] between the two empires' ships at the star
/// and their planets there ([`crate::planet_combat`], after the ships).
/// A conflict needs ships on at least one side and ships or a planet on the
/// other. With no weapon on either it lasts until its time runs out or a
/// side gets away. Destroyed ships are gone and leave
/// their task forces; a planet keeps nothing of the battle. A task force
/// that got away is turned back ([`turn_back`]).
///
/// The computer decides the retreat of every side no person controls
/// (`0x46b050`), a person's task forces included. A side at its
/// own capital never retreats.
pub fn fight_battles(state: &mut crate::GameState, conflicts: &[Conflict]) -> Vec<BattleRecord> {
    fight_scheduled_battles(state, conflicts).0
}

/// [`fight_battles`], with how each battle was set up. The combat
/// scheduler shows those with a person in them.
pub fn fight_scheduled_battles(
    state: &mut crate::GameState,
    conflicts: &[Conflict],
) -> (Vec<BattleRecord>, Vec<crate::battle_missions::Scheduled>) {
    let orders = std::mem::take(&mut state.fleets.battle_orders);
    let mut records = Vec::new();
    let mut schedule: Vec<crate::battle_missions::Scheduled> = Vec::new();
    // Before any is fought: what each side means to do, how strong it is and
    // what each battle holds up are settled when they are found.
    let look = |state: &crate::GameState, c: &Conflict| {
        let owners = c.sides();
        let sides = [0, 1].map(|i| ships_at(state, c.star, &owners[i]));
        let planets = [0, 1].map(|i| planets_of(state, c.star, &owners[i]));
        found(state, c.star, &owners, &sides, &planets)
    };
    // By the rule until network protocol 98 each battle is looked at as it
    // starts, and only then: the oldest rules choose missions with the game's
    // own dice, and the state's hash counts every number those draw.
    let anew = state.past.later_battles_anew;
    let ahead = conflicts.iter().filter(|_| !anew);
    let all: Vec<Found> = ahead.map(|c| look(state, c)).collect();
    let forces: Vec<(Vec<usize>, bool)> = conflicts
        .iter()
        .map(|c| {
            let there = c.sides().map(|s| ships_at(state, c.star, &s));
            let person = c.sides().iter().flatten().any(|&o| {
                state
                    .empire(o)
                    .is_some_and(|e| e.controller == crate::Controller::Human)
            });
            (there.map(|s| forces_of(state, &s)).concat(), person)
        })
        .collect();
    let waits = waits(&forces);
    let mut arsenals: std::collections::BTreeMap<EmpireId, crate::planet_combat::Arsenal> =
        std::collections::BTreeMap::new();
    for (n, c) in conflicts.iter().enumerate() {
        let (a, b) = c.empires;
        let owners = c.sides();
        let again = anew.then(|| look(state, c));
        let Some(found) = again.as_ref().or(all.get(n)) else {
            continue;
        };
        let now = |state: &crate::GameState| {
            [0, 1].map(|i| still_at(state, c.star, &owners[i], &found.forces[i]))
        };
        let sides = match anew {
            true => [0, 1].map(|i| ships_at(state, c.star, &owners[i])),
            false => now(state),
        };
        let system: Vec<moo3_core::ShipId> = sides
            .iter()
            .flatten()
            .map(|&i| &state.fleets.ships[i])
            .filter(|s| is_system(state, s))
            .map(|s| s.id)
            .collect();
        state.fleets.defended.extend(system);
        let mut planets = [0, 1].map(|i| planets_of(state, c.star, &owners[i]));
        let held = planets.clone();
        let plan = plan(
            state,
            c.star,
            &owners,
            &sides,
            &planets,
            found,
            (&orders.missions, &orders.aims),
        );
        // Counted by the missions the battle was set up with.
        let left = |state: &crate::GameState| {
            let there = now(state);
            let at = [plan.at; 2];
            strengths(state, c.star, &owners, &there, &held, plan.missions, at)
        };
        // The original counts a later battle's ships before the first is fought,
        // those it costs too (bug 220).
        let (ships, strength) = if state.only_battles_fought_count() {
            let (m, t) = (found.missions, found.targets);
            let strength = strengths(state, c.star, &owners, &sides, &planets, m, t);
            ([sides[0].len(), sides[1].len()], strength)
        } else {
            (found.ships, found.strength.clone())
        };
        // By the missions as the players left them, before they are paired.
        let (m, t) = (plan.scheduled.missions, plan.scheduled.targets);
        // A game of version 1.3 counts by the planet the battle is at, as `left`
        // does: nobody need have picked one.
        let recount = if state.edition.is_original() {
            strengths(state, c.star, &owners, &now(state), &held, m, t)
        } else {
            left(state)
        };
        schedule.push(crate::battle_missions::Scheduled {
            ships,
            strength,
            waits: waits[n]
                .iter()
                .map(|&m| [conflicts[m].empires.0, conflicts[m].empires.1])
                .collect(),
            left: left(state),
            recount,
            ..plan.scheduled.clone()
        });
        // A battle is at one planet, which is all of the system there is on
        // the map (`0x46b480`).
        let today = !state.past.guns_fire_when_ready;
        if today && plan.outcome == Outcome::Fight {
            for list in &mut planets {
                list.retain(|&(_, p)| Some(p) == plan.at);
            }
        }
        let defending = [0, 1].map(|i| {
            plan.missions[i] == crate::battle_missions::DEFEND
                || (plan.at.is_some() && !planets[i].is_empty())
        });
        match plan.outcome {
            Outcome::NoFight => {
                records.push(unfought(c, &sides, &planets, None));
                continue;
            }
            Outcome::Won(side) => {
                let mut record = unfought(c, &sides, &planets, Some(side));
                // Only in version 1.3 are there ships on the other side: unarmed
                // ones, which get away.
                get_away(state, &sides[1 - side], (&mut record, 1 - side));
                if let Some(s) = schedule.last_mut() {
                    s.left = left(state);
                }
                records.push(record);
                continue;
            }
            Outcome::Fight => {}
        }
        // Planets fight only in a battle at a planet. A side left with
        // nothing to fight with has lost at the first look (`0x544d10`).
        let fights =
            |i: usize| !sides[i].is_empty() || (plan.at.is_some() && !planets[i].is_empty());
        match (fights(0), fights(1)) {
            (true, true) => {}
            (false, false) if anew => continue,
            // In 1.3 nobody has: there was no battle (bug 220).
            (false, false) if state.only_battles_fought_count() => {
                records.push(unfought(c, &sides, &planets, None));
                continue;
            }
            // Both are gone from the battles before. Each side looks at the
            // enemy first, so whichever looks first has won (`0x544d10`).
            (false, false) => {
                let key = (5 << 32) | n as u64;
                let mut coin = state.rng(crate::state::streams::COMBAT, key);
                let winner = coin.range_i64(0, 2) as usize;
                records.push(unfought(c, &sides, &planets, Some(winner)));
                continue;
            }
            (first, _) => {
                let winner = usize::from(!first);
                records.push(unfought(c, &sides, &planets, Some(winner)));
                continue;
            }
        }
        if plan.at.is_none() {
            planets = [Vec::new(), Vec::new()];
        }
        let bodies = match plan.at.filter(|_| today) {
            Some(p) => 1 + moons_of(state, c.star, p),
            None => 0,
        };
        let mut ids = Vec::new();
        let mut ships = Vec::new();
        // The orbitals of the battle's planet, by their place in `ships`.
        let mut orbitals: Vec<usize> = Vec::new();
        let mut lines = sides.clone();
        if today && !state.past.system_ships_first {
            lines.iter_mut().for_each(|l| line_up(state, l));
        }
        for (side, list) in lines.iter().enumerate() {
            for &i in list {
                let ship = &state.fleets.ships[i];
                let Some(design) = state.design(ship.owner, ship.design) else {
                    continue;
                };
                if today && design.kind == crate::fleet::HullKind::Orbital {
                    // Only the planet's own, three around it and each moon.
                    let its = planets[side]
                        .iter()
                        .any(|&(o, p)| o == ship.owner && guards(state, ship, p));
                    if !its || orbitals.len() >= bodies * tactics::MOST_ORBITALS {
                        continue;
                    }
                    orbitals.push(ids.len());
                }
                ids.push(i);
                let rules = state.fleet_rules.as_ref();
                let side = side as u8;
                let mut combatant = match rules.filter(|_| state.past.before_reaches) {
                    Some(rules) => {
                        CombatShip::from_profile(side, &design.guns_by_the_table(&rules.weapons))
                    }
                    None => CombatShip::from_profile(side, &design.combat),
                };
                if let Some(rules) = rules.and_then(|f| f.design.as_ref()) {
                    let looks = design.bay_looks(rules);
                    for (b, look) in combatant.bays.iter_mut().zip(looks) {
                        b.bay.weapon.visual = look;
                    }
                }
                combatant.group = ship.task_force.map(|t| t.0);
                if today && design.kind == crate::fleet::HullKind::System {
                    // An empire's system ships are one task force.
                    combatant.group = combatant.group.or(Some(SYSTEM_SHIPS | ship.owner.0));
                }
                combatant.cover = ship
                    .task_force
                    .and_then(|t| state.fleets.task_forces.get(t.0 as usize))
                    .is_some_and(|t| match state.past.scouts_attack {
                        true => matches!(t.mission, 2 | 3),
                        false => matches!(t.mission, 2..=7),
                    });
                ships.push(combatant);
            }
        }
        // The planets that fight, as they stand in `ships` after `ids`.
        let mut fighting: Vec<(usize, EmpireId, usize)> = Vec::new();
        for (side, owner, p) in (0..2).flat_map(|i| planets[i].iter().map(move |&(o, p)| (i, o, p)))
        {
            arsenals
                .entry(owner)
                .or_insert_with(|| arsenal(state, owner));
            let (Some(x), Some(races), Some(system)) = (
                arsenals.get(&owner),
                state.races.as_ref(),
                state
                    .galaxy
                    .systems
                    .get(c.star.0 as usize)
                    .and_then(|s| s.as_ref()),
            ) else {
                continue;
            };
            let mut planet = crate::planet_combat::combatant(
                side as u8,
                x,
                &races.research,
                &system.planets[p].buildings,
            );
            if today {
                crate::planet_combat::full_wings(&mut planet, &races.research);
            }
            // One without a weapon is out of it from the start (`0x46b480`).
            planet.retreated = today
                && planet.mounts.is_empty()
                && planet.racks.is_empty()
                && planet.bays.is_empty();
            ships.push(planet);
            fighting.push((side, owner, p));
        }
        if state.past.before_wings {
            ships.iter_mut().for_each(CombatShip::hits_in_full);
        }
        let mut rng = state.rng(crate::state::streams::COMBAT, n as u64);
        // The retreat rolls have a generator of their own, as in the
        // original.
        let mut ai = state.rng(crate::state::streams::COMBAT, (1 << 32) | n as u64);
        let rules = [0, 1].map(|i| retreat_rule(state, c.star, &owners[i], &owners[1 - i]));
        // How the people in it take part. Someone also leads it once they
        // give an order in it, as in games saved before they said how.
        let mut held = [None; 2];
        let mut played = false;
        let mut part_of = std::collections::BTreeMap::<EmpireId, bool>::new();
        for p in orders.parts.iter().filter(|p| p.star == c.star) {
            let side = (0..2).find(|&i| owners[i].contains(&p.by));
            let Some(i) = side.filter(|&i| owners[1 - i].contains(&p.against)) else {
                continue;
            };
            played = true;
            part_of.insert(p.by, p.control);
            if p.control {
                held[i] = Some(held[i].map_or(p.at, |h: i64| h.min(p.at)));
            }
        }
        // An order counts in the battle it was given in.
        let here = |g: &&Given| {
            let Some(i) = (0..2).find(|&i| owners[i].contains(&g.by)) else {
                return false;
            };
            let against = |e| owners[1 - i].contains(&e) || state.past.orders_in_every_battle;
            g.star == c.star && g.against.map_or(true, against)
        };
        let given: Vec<Given> = orders.given.iter().filter(here).copied().collect();
        let led = !given.is_empty();
        let mut map_rng = state.rng(crate::state::streams::COMBAT, (2 << 32) | n as u64);
        let orbits = state
            .galaxy
            .systems
            .get(c.star.0 as usize)
            .and_then(|s| s.as_ref())
            .map_or_else(Vec::new, |s| {
                if today {
                    // The moons, as the planets were placed before.
                    let slots = match state.past.moons_keep_no_lookout {
                        true => None,
                        false => plan.at.and_then(|p| s.planets.get(p)),
                    };
                    let moons: Vec<u8> = (1..bodies)
                        .map(|n| match slots {
                            Some(p) => p.moon_slots.get(n - 1).copied().unwrap_or(n as u8),
                            None => (n - 1) as u8,
                        })
                        .collect();
                    return crate::battle_map::orbits(&moons, &mut map_rng);
                }
                let orbits: Vec<u8> = s.planets.iter().map(|p| p.orbit).collect();
                crate::battle_map::orbits(&orbits, &mut map_rng)
            });
        // The planet in the middle, and its moons around it.
        let places: Vec<Point> = [[0, 0]].into_iter().chain(orbits.iter().copied()).collect();
        let planets_of: Vec<Point> = fighting
            .iter()
            .map(|&(_, _, p)| match today {
                true => places[0],
                false => orbits.get(p).copied().unwrap_or([0, 0]),
            })
            .collect();
        let speeds: Vec<Fixed> = ids
            .iter()
            .map(|&i| {
                let s = &state.fleets.ships[i];
                state
                    .design(s.owner, s.design)
                    .map_or(Fixed::ZERO, |d| d.combat.speed)
            })
            .collect();
        let three = orbitals.chunks(tactics::MOST_ORBITALS).zip(&places);
        let stations: Vec<Station> = three
            .flat_map(|(list, &centre)| {
                let at =
                    move |(n, &i): (usize, &usize)| (i, centre, tactics::station(n, list.len()));
                list.iter().enumerate().map(at)
            })
            .collect();
        let moons: &[Point] = if today { &places[1..] } else { &[] };
        let mut ground = lay_out_with(
            &ships,
            &speeds,
            (&planets_of, moons),
            &stations,
            defending,
            map_rng,
        );
        if state.past.planets_face_north {
            ground.planets_face_north();
        }
        if today {
            ground = ground.with_tactics(&ships, &stations, state.firing(), led || played);
            if state.past.launches_spare_incoming {
                ground.spare_incoming();
            }
            if state.past.before_wings {
                ground.before_wings();
            }
            if state.past.fires_at_first_look {
                ground.fires_at_first_look();
            }
            if state.past.before_volleys {
                ground.before_volleys();
            }
            if state.past.before_reaches {
                ground.before_reaches();
            }
            if state.past.covers_before_looks {
                ground.covers_before_looks();
            }
            if state.past.retreats_by_ships {
                ground.retreats_by_ships();
            }
            if state.weighs_battles() {
                ground.weigh_rightly();
            }
            if state.past.battles_stop_when_decided {
                ground.stops_when_decided();
            }
            if state.past.retreats_take_all {
                ground.takes_fighters_away();
            }
            if (led || played) && !state.past.fighters_fly_straight {
                let sizes = sizes_of(state, c.star, plan.at);
                let sizes = sizes.into_iter().map(wings::closes);
                ground.round(places.iter().copied().zip(sizes).collect(), ai.branch());
            }
            if !state.past.forces_keep_places {
                let sizes = sizes_of(state, c.star, plan.at);
                let sizes = sizes.into_iter().map(wings::closes);
                let bodies = places.iter().copied().zip(sizes).collect();
                ground.attack_together(bodies, led || played, ai.branch().branch());
            }
            if state.past.ways_without_leftovers {
                ground.ways_without_leftovers();
            }
            if state.past.covers_apart {
                ground.covers_apart();
            }
        }
        let its = |x: &&(usize, EmpireId, usize)| Some(x.2) == plan.at;
        let holder = fighting.iter().find(its).map(|x| x.0 as u8);
        if let Some(side) = holder.filter(|_| today && !state.past.moons_keep_no_lookout) {
            ground.moons_look(side);
        }
        if today && !state.past.hides_behind_any_planet {
            let sizes = sizes_of(state, c.star, plan.at);
            let sizes = sizes.into_iter().map(wings::closes);
            ground.hides_behind(crate::battle_map::Bodies {
                all: places.iter().copied().zip(sizes).collect(),
                side: holder,
            });
        }
        if state.past.scouts_attack {
            ground.face_star();
        } else if led || played {
            ground.detect(&mut ai);
        }
        let hulls: Vec<Fixed> = ships.iter().map(|s| s.defenses.hull).collect();
        let mut record = BattleRecord {
            star: c.star,
            empires: [a, b],
            ships: [0; 2],
            planets: [planets[0].len() as u32, planets[1].len() as u32],
            hull: [0; 2],
            lost: [0; 2],
            retreated: [0; 2],
            winner: None,
            called_off: false,
            allies: [0, 1].map(|i| {
                let ally = |&empire: &EmpireId| Ally {
                    empire,
                    ships: 0,
                    planets: planets[i].iter().filter(|p| p.0 == empire).count() as u32,
                    lost: 0,
                    retreated: 0,
                };
                c.allies[i].iter().map(ally).collect()
            }),
            casualties: Vec::new(),
            film: None,
            fought: Default::default(),
        };
        let sided: Vec<usize> = ships.iter().map(|s| usize::from(s.side)).collect();
        for (ship, hull) in ships.iter().zip(&hulls) {
            let side = usize::from(ship.side);
            record.hull[side] += hull.round();
        }
        for (&i, &side) in ids.iter().zip(&sided) {
            record.ships[side] += 1;
            if let Some(ally) = record.ally_mut(side, state.fleets.ships[i].owner) {
                ally.ships += 1;
            }
        }
        let timer = state.fleets.combat_timer;
        let limit = if led || played {
            led_time_limit(timer)
        } else {
            time_limit(timer)
        };
        let party = |i: usize| match ids.get(i) {
            Some(&s) => {
                let s = &state.fleets.ships[s];
                let party = s.task_force.map(Party::TaskForce);
                (s.owner, party.unwrap_or(Party::Ship(s.id)))
            }
            None => {
                let (_, owner, p) = fighting[i - ids.len()];
                (owner, Party::Planet(p as u8))
            }
        };
        let parties: Vec<(EmpireId, Party)> = (0..ships.len()).map(party).collect();
        let launches = ships
            .iter()
            .any(|s| !s.racks.is_empty() || !s.bays.is_empty());
        // Orders go by side: whoever leads one has its allies' ships to tell
        // as well (`0x5300a0`). Someone who only watches, and calls the
        // general retreat, has them unless another person leads the side.
        let counts = |by: EmpireId, owner: EmpireId| {
            let side = |e| (0..2).find(|&i| owners[i].contains(&e));
            let leads = |e: &EmpireId| part_of.get(e) == Some(&true);
            by == owner
                || !state.past.allies_take_no_orders
                    && side(by).is_some_and(|i| {
                        owners[i].contains(&owner)
                            && (part_of.get(&by) != Some(&false) || !owners[i].iter().any(leads))
                    })
        };
        let lead = Lead {
            held,
            ..lead(&ships, &ground, &parties, &given, counts)
        };
        // Only for someone to watch.
        let watched = owners.iter().flatten().any(|&o| {
            state
                .empire(o)
                .is_some_and(|e| e.controller == crate::Controller::Human)
        });
        let mut film = watched.then(|| Film {
            actors: ground.actors(
                &ships,
                |i| parties[i].1,
                |i| match ids.get(i) {
                    Some(&s) => {
                        let s = &state.fleets.ships[s];
                        let rings = s
                            .task_force
                            .and_then(|t| state.fleets.task_forces.get(t.0 as usize))
                            .map(|t| &t.rings);
                        ActorKind::Ship {
                            owner: s.owner,
                            design: s.design,
                            ring: match rings {
                                Some(r) if r.escorts.contains(&s.id) => 1,
                                Some(r) if r.pickets.contains(&s.id) => 2,
                                _ => 0,
                            },
                        }
                    }
                    None => {
                        let (_, owner, index) = fighting[i - ids.len()];
                        ActorKind::Planet { owner, index }
                    }
                },
            ),
            // A planet without a weapon is no target from the start.
            events: (0..ships.len())
                .filter(|&i| ships[i].retreated)
                .map(|who| (0, Happening::Away { who }))
                .collect(),
            globes: match plan.at.filter(|_| today) {
                Some(p) => {
                    let system = state.galaxy.systems.get(c.star.0 as usize);
                    let planet = system.and_then(|s| s.as_ref()?.planets.get(p));
                    let globe = |(n, &at): (usize, &Point)| crate::film::Globe {
                        at,
                        owner: planet.and_then(|x| x.owner),
                        planet: p,
                        moon: n.checked_sub(1),
                    };
                    places.iter().enumerate().map(globe).collect()
                }
                None => Vec::new(),
            },
            bases: match state.races.as_deref() {
                Some(races) => fighting
                    .iter()
                    .filter_map(|&(_, _, p)| {
                        let system = state.galaxy.systems.get(c.star.0 as usize)?;
                        let planet = system.as_ref()?.planets.get(p)?;
                        Some((p, crate::planet_value::bases(&races.research, planet)))
                    })
                    .collect(),
                None => Vec::new(),
            },
            ..Film::default()
        });
        let report = resolve_on(
            ships,
            ground,
            limit,
            (rules, &lead),
            [&mut ai, &mut rng],
            film.as_mut(),
        );
        record.film = film;
        record.winner = report.winner.map(|w| record.empires[usize::from(w)]);
        record.fought = Fought {
            length: report.ended_at,
            limit,
            volleys: report.volleys,
            defends: defending,
            launches,
            ..Fought::default()
        };
        // Fighters were added after the fleet's ships.
        let mut hit = Vec::new();
        let mut away = Vec::new();
        let mut lost: std::collections::BTreeMap<(usize, EmpireId), Fixed> = Default::default();
        let mut had: std::collections::BTreeMap<EmpireId, Fixed> = Default::default();
        for ((ship, &i), hull) in report.ships.iter().zip(&ids).zip(&hulls) {
            let side = usize::from(ship.side);
            let owner = state.fleets.ships[i].owner;
            *had.entry(owner).or_insert(Fixed::ZERO) += *hull;
            if ship.alive() {
                let (id, design) = (state.fleets.ships[i].id, state.fleets.ships[i].design);
                let empire = state.empires.iter().find(|e| e.id == owner);
                let design = empire.and_then(|e| e.designs.get(usize::from(design)));
                let ammo: Vec<u32> = ship.racks.iter().map(|r| r.ammo).collect();
                let empty = design.map_or(Fixed::ZERO, |d| d.emptied(&ammo));
                state.fleets.emptied.remove(&id);
                if empty > Fixed::ZERO && !state.past.empty_racks_bombard {
                    state.fleets.emptied.insert(id, empty);
                }
                if ship.retreated {
                    record.retreated[side] += 1;
                    if let Some(ally) = record.ally_mut(side, owner) {
                        ally.retreated += 1;
                    }
                    away.extend(state.fleets.ships[i].task_force.map(|t| t.0 as usize));
                }
                continue;
            }
            *lost.entry((side, owner)).or_insert(Fixed::ZERO) += *hull;
            record.lost[side] += 1;
            if let Some(ally) = record.ally_mut(side, owner) {
                ally.lost += 1;
            }
            let id = state.fleets.ships[i].id;
            state.fleets.ships[i].gone = true;
            if let Some(t) = state.fleets.ships[i].task_force.take() {
                if let Some(tf) = state.fleets.task_forces.get_mut(t.0 as usize) {
                    let ring = [&tf.rings.core, &tf.rings.escorts, &tf.rings.pickets]
                        .iter()
                        .position(|r| r.contains(&id));
                    if let Some(ring) = ring {
                        let design = state.fleets.ships[i].design;
                        state.fleets.fallen.push((t, ring as u8, design));
                    }
                    tf.rings.core.retain(|&s| s != id);
                    tf.rings.escorts.retain(|&s| s != id);
                    tf.rings.pickets.retain(|&s| s != id);
                    hit.push(t.0 as usize);
                }
            }
        }
        // The troops aboard lost ships are still there for the landings and go
        // as the turn ends (`GameState::clear_lost_task_forces`).
        hit.sort_unstable();
        hit.dedup();
        // In version 1.3 they are lost with their ships, and a force with nobody
        // left is none.
        let fair = state.landings_are_fair();
        let at_once = state.past.troops_die_with_ships || fair;
        for t in hit.into_iter().filter(|_| at_once) {
            let owner = state.fleets.task_forces[t].owner;
            if let Some(e) = state.empires.iter().find(|e| e.id == owner) {
                state.fleets.cap_troops(t, &e.designs);
                if fair {
                    let troops = &mut state.fleets.task_forces[t].troops;
                    troops.retain(|f| !f.units.is_empty());
                }
            }
        }
        // War losses (`0x468970`): each empire's lost hull points / 100,
        // rounded, at least 1, against every empire of the other side.
        for ((side, victim), hull) in lost {
            if hull > Fixed::ZERO {
                record
                    .casualties
                    .push((victim, percent(hull, had[&victim])));
                let n = hull.div_int(100).round().max(1) as i32;
                for &by in &owners[1 - side] {
                    state.diplomacy.record_loss(victim, by, |l| l.troops += n);
                }
            }
        }
        // So do the bases a beaten planet loses, one by one.
        for (ship, &(side, victim, p)) in report.ships.iter().skip(ids.len()).zip(&fighting) {
            if ship.alive() {
                continue;
            }
            let planet = state
                .galaxy
                .systems
                .get_mut(c.star.0 as usize)
                .and_then(|s| s.as_mut())
                .and_then(|s| s.planets.get_mut(p));
            let n = planet.map_or(0, |p| crate::planet_combat::lose_bases(&mut p.buildings));
            record.fought.beaten[side] += 1;
            record.fought.bases[side] += n;
            if n > 0 {
                for &by in &owners[1 - side] {
                    state
                        .diplomacy
                        .record_loss(victim, by, |l| l.hulls = l.hulls.saturating_add(n as i32));
                }
            }
        }
        away.sort_unstable();
        away.dedup();
        for t in away {
            turn_back(state, t);
        }
        if let Some(s) = schedule.last_mut() {
            s.left = left(state);
        }
        records.push(record);
    }
    (records, schedule)
}

/// The bit that tells an empire's system ships' task force in a battle from
/// those that have a number of their own.
const SYSTEM_SHIPS: u32 = 1 << 31;

/// Whether orbital `ship` is at the planet at `p` in its system's list.
fn guards(state: &crate::GameState, ship: &crate::fleet::Ship, p: usize) -> bool {
    let system = state.galaxy.systems.get(ship.star.0 as usize);
    let planet = system.and_then(|s| s.as_ref()?.planets.get(p));
    planet.is_some_and(|planet| ship.guards(ship.star, planet.orbit))
}

/// How many moons the planet at `p` in `star`'s list has.
fn moons_of(state: &crate::GameState, star: StarId, p: usize) -> usize {
    let system = state.galaxy.systems.get(star.0 as usize);
    system
        .and_then(|s| s.as_ref()?.planets.get(p))
        .map_or(0, |planet| planet.moons.len())
}

/// The sizes of the planet at `at` in `star`'s list and of its moons.
fn sizes_of(state: &crate::GameState, star: StarId, at: Option<usize>) -> Vec<u8> {
    let system = state.galaxy.systems.get(star.0 as usize);
    let planet = at.and_then(|p| system?.as_ref()?.planets.get(p));
    planet.map_or_else(Vec::new, |p| {
        let moons = p.moons.iter().map(|m| m.size);
        std::iter::once(p.body.size).chain(moons).collect()
    })
}

/// The pieces of a battle that people lead, and their orders that make
/// sense: to those whose owner `counts` by who gives it, about places and
/// enemies that are there.
fn lead(
    ships: &[CombatShip],
    ground: &Ground,
    parties: &[(EmpireId, Party)],
    given: &[Given],
    counts: impl Fn(EmpireId, EmpireId) -> bool,
) -> Lead {
    let mut lead = Lead::default();
    for g in given {
        let its = |&(owner, who): &(EmpireId, Party)| who == g.who && counts(g.by, owner);
        let Some(i) = parties.iter().position(its) else {
            continue;
        };
        let Some(p) = ground.piece(i) else {
            continue;
        };
        if !lead.pieces.contains(&p) {
            lead.pieces.push(p);
        }
        let task = match g.order {
            Order::Move(to) => Task::Move(to),
            Order::Patrol(to) => Task::Patrol(to),
            Order::Halt => Task::Halt,
            Order::Retreat => Task::Retreat,
            Order::Attack(at) => {
                let enemy = |&k: &usize| parties[k].1 == at && ships[k].side != ships[i].side;
                let Some(e) = (0..parties.len()).find(enemy) else {
                    continue;
                };
                let Some(e) = ground.piece(e) else {
                    continue;
                };
                Task::Attack(e)
            }
        };
        lead.tasks.push((g.at.max(1), p, task));
    }
    lead.tasks.sort_by_key(|t| t.0);
    lead
}

/// What becomes of a task force that got away from a battle (the combat
/// results' case 1, `0x639770`): it drops its duty and what it was to
/// settle, its route becomes the star it last left, and it is blocked
/// ([`crate::fleet::TaskForce::blocked`]) until it has moved. One that
/// never moved goes to a star one lane away instead, each as likely. A
/// person whose colony task force it was is told `ColonyShipBlocked`,
/// unless the Colonization policy has the AI settling for them.
pub fn turn_back(state: &mut crate::GameState, task_force: usize) {
    let Some(tf) = state.fleets.task_forces.get(task_force) else {
        return;
    };
    let (owner, star) = (tf.owner, tf.star);
    let told = tf.colonize.is_some()
        && state
            .empire(owner)
            .is_some_and(|e| e.controller == crate::empire::Controller::Human && !e.auto_colonize);
    let known = |s: &StarId| (s.0 as usize) < state.galaxy.stars.len();
    let back = tf.last_star.filter(known).or_else(|| {
        let near: Vec<StarId> = state
            .galaxy
            .lanes
            .iter()
            .filter_map(|l| match (l.from == star, l.to == star) {
                (true, _) => Some(l.to),
                (_, true) => Some(l.from),
                _ => None,
            })
            .collect();
        let mut rng = state.rng(crate::state::streams::COMBAT, (2 << 32) | task_force as u64);
        (!near.is_empty()).then(|| near[rng.range_i64(0, near.len() as i64) as usize])
    });
    if told {
        state.reports.push(crate::reports::Report::new(
            owner,
            crate::reports::kind::COLONY_SHIP_BLOCKED,
        ));
    }
    state.end_settling(task_force);
    let tf = &mut state.fleets.task_forces[task_force];
    tf.duty = None;
    tf.colonize = None;
    tf.route.clear();
    tf.route.extend(back);
    tf.blocked = true;
}

/// What a space battle came to, for the turn report: the two sides
/// (the lower empire id first) and, for each, its ships (task force ships
/// only, not fighters), planets, hull points at the start, ships lost,
/// and ships that got away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleRecord {
    pub star: StarId,
    pub empires: [EmpireId; 2],
    pub ships: [u32; 2],
    pub planets: [u32; 2],
    pub hull: [i64; 2],
    pub lost: [u32; 2],
    pub retreated: [u32; 2],
    /// The main empire of the only side with ships left, if exactly one
    /// has.
    pub winner: Option<EmpireId>,
    /// The two sides' missions called it off, so nothing fought (combat
    /// record `+0x182`). Without a winner otherwise, time ran out.
    pub called_off: bool,
    /// The empires that joined each side. The counts above are the whole
    /// side's, theirs included.
    pub allies: [Vec<Ally>; 2],
    /// What each empire with losses lost, in percent of its ships' hull
    /// points (`0x468970`; design `+0x80`), 0 to 100.
    pub casualties: Vec<(EmpireId, i64)>,
    /// How it went, when a person's empire was in it.
    pub film: Option<Film>,
    /// For measuring only: no rule goes by it, and no screen shows it.
    pub fought: Fought,
}

/// What a battle came to besides its [`BattleRecord`], for measuring. Nothing of one
/// called off or won without a fight.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fought {
    /// When it ended, in hundredths of a second, and when its time ran out.
    pub length: i64,
    pub limit: i64,
    pub volleys: u32,
    /// Which sides held their place as it began: on a defending mission, or with the
    /// planet fought over.
    pub defends: [bool; 2],
    /// Whether anyone in it had missile racks or fighter bays.
    pub launches: bool,
    /// Planets beaten and bases they lost, by side.
    pub beaten: [u32; 2],
    pub bases: [u32; 2],
}

/// An empire that joined an ally's battle, and what it brought and lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ally {
    pub empire: EmpireId,
    pub ships: u32,
    pub planets: u32,
    pub lost: u32,
    pub retreated: u32,
}

impl BattleRecord {
    fn ally_mut(&mut self, side: usize, empire: EmpireId) -> Option<&mut Ally> {
        self.allies[side].iter_mut().find(|a| a.empire == empire)
    }

    /// The side an empire fought on.
    pub fn side_of(&self, empire: EmpireId) -> Option<usize> {
        (0..2).find(|&i| {
            self.empires[i] == empire || self.allies[i].iter().any(|a| a.empire == empire)
        })
    }

    /// What each empire of a side brought and lost, the main one first.
    pub fn shares(&self, side: usize) -> Vec<Ally> {
        let mut own = Ally {
            empire: self.empires[side],
            ships: self.ships[side],
            planets: self.planets[side],
            lost: self.lost[side],
            retreated: self.retreated[side],
        };
        for a in &self.allies[side] {
            own.ships -= a.ships;
            own.planets -= a.planets;
            own.lost -= a.lost;
            own.retreated -= a.retreated;
        }
        std::iter::once(own)
            .chain(self.allies[side].iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Armor;

    pub(super) fn f(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    #[test]
    fn casualties_are_cut_before_they_are_rounded() {
        assert_eq!(percent(f(0), f(10)), 0);
        assert_eq!(percent(f(10), f(10)), 100);
        assert_eq!(percent(f(1), f(3)), 33);
        assert_eq!(percent(f(1), f(8)), 13);
        // 327/65536, not half a percent.
        assert_eq!(percent(f(1), f(200)), 0);
        assert_eq!(percent(f(1), f(0)), 0);
    }

    #[test]
    fn the_time_limit_is_half_the_combat_timer() {
        // Five minutes (the default): two and a half.
        assert_eq!(time_limit(Some(5)), 15_000);
        assert_eq!(time_limit(Some(20)), 60_000);
        // Never under two minutes, nor with no timer.
        assert_eq!(time_limit(Some(1)), 12_000);
        assert_eq!(time_limit(Some(4)), 12_000);
        assert_eq!(time_limit(None), 12_000);
    }

    /// Made-up numbers: always hits within 1000, 10 damage, one shot a
    /// second.
    pub(super) fn gun() -> Weapon {
        Weapon {
            max_accuracy: Fixed::ONE,
            accuracy_start: f(1000),
            accuracy_end: f(2000),
            near_damage: f(10),
            far_damage: f(10),
            damage_start: f(1000),
            damage_end: f(2000),
            damage_delta: None,
            shots: 1,
            fire_delay: Fixed::ONE,
            shield_penetration: Fixed::ONE,
            armor_piercing: Fixed::ONE,
            visual: 0,
        }
    }

    pub(super) fn ship(side: u8, guns: usize, hull: i64) -> CombatShip {
        CombatShip {
            side,
            racks: Vec::new(),
            bays: Vec::new(),
            fighter: false,
            launched_at: 0,
            planet: false,
            group: None,
            retreated: false,
            cover: false,
            mounts: vec![
                Mount {
                    weapon: gun(),
                    ready_at: 0,
                };
                guns
            ],
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: f(hull),
                destroyed: false,
            },
        }
    }

    fn cfg() -> BattleConfig {
        BattleConfig {
            distance: f(500),
            time_limit: 10_000,
        }
    }

    #[test]
    fn the_stronger_side_wins() {
        let ships = vec![ship(0, 1, 50), ship(1, 3, 50)];
        let r = resolve(ships, cfg(), &mut GameRng::new(1));
        assert_eq!(r.winner, Some(1));
        // Three guns take 50 hull in two rounds: shots at 0 and 100.
        assert_eq!(r.ended_at, 100);
        assert!(!r.ships[0].alive());
        assert_eq!(r.ships[1].defenses.hull, f(30));
    }

    /// How many are after a ship counts only where task forces choose their
    /// targets ([`tactics`]). In a battle with no map a lone ship under fire
    /// from two hits as hard as each of them.
    #[test]
    fn ganging_up_changes_nothing_off_the_map() {
        let ships = vec![ship(0, 1, 1000), ship(1, 1, 1000), ship(1, 1, 1000)];
        let r = resolve(ships, cfg(), &mut GameRng::new(1));
        let lost = |i: usize| f(1000) - r.ships[i].defenses.hull;
        let one = lost(1) + lost(2);
        assert!(one > Fixed::ZERO);
        assert_eq!(lost(0), one + one);
    }

    #[test]
    fn out_of_range_means_a_draw_at_the_limit() {
        let ships = vec![ship(0, 1, 50), ship(1, 1, 50)];
        let r = resolve(
            ships,
            BattleConfig {
                distance: f(5000),
                ..cfg()
            },
            &mut GameRng::new(1),
        );
        assert_eq!(r.winner, None);
        assert_eq!(r.ended_at, 10_000);
        assert!(r.ships.iter().all(CombatShip::alive));
    }

    #[test]
    fn same_seed_same_battle() {
        let fleet = || {
            vec![
                ship(0, 2, 40),
                ship(0, 1, 40),
                ship(1, 2, 40),
                ship(1, 1, 40),
                ship(1, 1, 40),
            ]
        };
        let a = resolve(fleet(), cfg(), &mut GameRng::new(7));
        let b = resolve(fleet(), cfg(), &mut GameRng::new(7));
        assert_eq!(a, b);
        assert!(a.winner.is_some());
    }

    #[test]
    fn fire_in_one_instant_is_simultaneous() {
        let r = resolve(
            vec![ship(0, 1, 10), ship(1, 1, 10)],
            cfg(),
            &mut GameRng::new(1),
        );
        assert_eq!((r.winner, r.volleys, r.ended_at), (None, 2, 0));
        assert!(r.ships.iter().all(|s| !s.alive()));
    }

    fn odds(own: i64, enemy: i64, ships: [u32; 3]) -> Odds {
        Odds {
            own_damage: f(own),
            enemy_damage: f(enemy),
            own_ships: ships[0],
            enemy_ships: ships[1],
            started_with: ships[2],
        }
    }

    fn rule(casus_belli: i32, border_policy: u8) -> RetreatRule {
        RetreatRule {
            casus_belli,
            border_policy,
        }
    }

    #[test]
    fn a_side_stays_while_it_does_half_the_enemys_damage() {
        let r = rule(0, 0);
        assert_eq!(retreat_chance(&r, &odds(50, 100, [1, 9, 9])), None);
        assert_eq!(retreat_chance(&r, &odds(300, 100, [1, 9, 9])), None);
        // Against an enemy that does none, its own figure stands alone.
        assert_eq!(retreat_chance(&r, &odds(1, 0, [1, 9, 9])), None);
        // Doing none itself, the chance is a half plus the front's part.
        let c = |n: i64| Fixed::from_ratio(n, 100);
        assert_eq!(retreat_chance(&r, &odds(0, 100, [1, 1, 1])), c(75));
        assert_eq!(retreat_chance(&r, &odds(0, 0, [1, 1, 1])), c(75));
        assert_eq!(retreat_chance(&rule(0, 1), &odds(0, 100, [1, 1, 1])), c(60));
        assert_eq!(retreat_chance(&rule(0, 2), &odds(0, 100, [1, 1, 1])), c(55));
        assert_eq!(retreat_chance(&rule(0, 3), &odds(0, 100, [1, 1, 1])), c(50));
        assert_eq!(retreat_chance(&rule(0, 4), &odds(0, 100, [1, 1, 1])), c(75));
        // A fifth of the enemy's damage: (1 - 0.2) / 2 + 0.25.
        assert_eq!(retreat_chance(&r, &odds(20, 100, [9, 1, 9])), c(65));
    }

    #[test]
    fn between_a_quarter_and_a_half_the_numbers_decide() {
        // R is 0.4, so a roll would be at (1 - 0.4) / 2 + 0.25 = 0.55,
        // give or take the last bit.
        let rolls = |c: Option<Fixed>| c.is_some_and(|c| (c - f(55).div_int(100)).raw().abs() < 4);
        let r = rule(0, 0);
        // T is 0.5. With more than half its ships left it stays while it
        // has more than half a ship for each of the enemy's.
        assert_eq!(retreat_chance(&r, &odds(40, 100, [6, 10, 10])), None);
        assert!(rolls(retreat_chance(&r, &odds(40, 100, [6, 12, 10]))));
        // With half or fewer left it needs two for one.
        assert_eq!(retreat_chance(&r, &odds(40, 100, [5, 2, 10])), None);
        assert!(rolls(retreat_chance(&r, &odds(40, 100, [5, 3, 10]))));
        // No enemy ships (a planet): its own count is the figure.
        assert_eq!(retreat_chance(&r, &odds(40, 100, [2, 0, 10])), None);
        assert!(rolls(retreat_chance(&r, &odds(40, 100, [1, 0, 10]))));
        // A casus belli of 400 lifts T to 0.7: six in ten left is no
        // longer above it.
        assert!(rolls(retreat_chance(
            &rule(400, 0),
            &odds(40, 100, [6, 10, 10])
        )));
        assert_eq!(
            retreat_chance(&rule(400, 0), &odds(40, 100, [6, 3, 10])),
            None
        );
    }

    /// A ship in task force `group`.
    #[test]
    fn cover_orders_aim_at_the_nearest_enemy_every_five_seconds() {
        use crate::battle_map::{Cover, Piece};
        let mut hider = Piece::new(0, [0, 0], f(1500), 1_000);
        hider.cover = Some(Cover::default());
        let mut map = Map::new(vec![
            hider,
            Piece::new(0, [0, 3_000], f(1500), 1_000),
            Piece::new(1, [0, -20_000], f(1500), 5_000),
            Piece::new(1, [9_000, 0], f(1500), 5_000),
            Piece::planet(1, [1_000, 0], 5_000),
        ]);
        let mut rng = GameRng::new(9);
        let alive = [true; 5];
        // Until network protocol 138 task forces came before planets.
        let mut before = map.clone();
        cover((&mut before, &alive), 0..2, true, |_| true, &mut rng, 0);
        assert_eq!(before.pieces[0].cover.unwrap().aim, Some(3));
        // Now it is the nearest it sees.
        let mut hidden = map.clone();
        cover((&mut hidden, &alive), 0..2, false, |q| q != 4, &mut rng, 0);
        assert_eq!(hidden.pieces[0].cover.unwrap().aim, Some(3));
        cover((&mut map, &alive), 0..2, false, |_| true, &mut rng, 0);
        let c = map.pieces[0].cover.unwrap();
        assert_eq!(c.aim, Some(4));
        assert!((330..=670).contains(&c.next), "{}", c.next);
        // Not due again yet.
        cover(
            (&mut map, &alive),
            0..2,
            false,
            |_| true,
            &mut rng,
            c.next - 1,
        );
        assert_eq!(map.pieces[0].cover, Some(c));
        // Nor when it is the other side's turn.
        cover((&mut map, &alive), 1..2, false, |_| true, &mut rng, c.next);
        assert_eq!(map.pieces[0].cover, Some(c));
        // With the planet gone, the nearest task force.
        let alive = [true, true, true, true, false];
        cover((&mut map, &alive), 0..1, false, |_| true, &mut rng, c.next);
        assert_eq!(map.pieces[0].cover.unwrap().aim, Some(3));
    }

    fn grouped(side: u8, guns: usize, hull: i64, group: u32) -> CombatShip {
        CombatShip {
            group: Some(group),
            ..ship(side, guns, hull)
        }
    }

    #[test]
    fn the_weaker_side_gets_away() {
        // Unarmed and tough against one gun: its chance is three in four
        // at each decision, and the gun cannot end it first.
        let fleet = || vec![grouped(0, 0, 100_000, 0), grouped(1, 1, 50, 1)];
        let rules = [Some(rule(0, 0)); 2];
        let r = resolve_with_retreats(
            fleet(),
            cfg(),
            rules,
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert_eq!(r.winner, Some(1));
        assert!(r.ships[0].alive() && r.ships[0].retreated);
        assert!(!r.ships[1].retreated);
        // The first decision is at five seconds, and it takes fifteen
        // more to be away.
        assert!(r.ended_at >= RETREAT_CHECK + RETREAT_DELAY);
        assert!(r.ended_at < cfg().time_limit);
        // It was fired at until then, and not after.
        assert!(r.ships[0].defenses.hull < f(100_000));
        assert_eq!(i64::from(r.volleys), (r.ended_at - 1) / 100 + 1);
        // With no rule it stays to the end.
        let stays = resolve_with_retreats(
            fleet(),
            cfg(),
            [None, Some(rule(0, 0))],
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert_eq!(stays.winner, None);
        assert_eq!(stays.ended_at, cfg().time_limit);
        assert!(!stays.ships[0].retreated);
        // A ship in no task force cannot go.
        let loose = resolve_with_retreats(
            vec![ship(0, 0, 100_000), grouped(1, 1, 50, 1)],
            cfg(),
            rules,
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert_eq!(loose.winner, None);
        assert!(!loose.ships[0].retreated);
    }

    #[test]
    fn evenly_matched_sides_fight_it_out() {
        let fleet = vec![grouped(0, 1, 400, 0), grouped(1, 1, 400, 1)];
        let r = resolve_with_retreats(
            fleet.clone(),
            cfg(),
            [Some(rule(0, 0)); 2],
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert!(r.ships.iter().all(|s| !s.retreated));
        // Nothing was drawn from the combat's generator for it: the
        // battle is the one fought with no rules.
        assert_eq!(r, resolve(fleet, cfg(), &mut GameRng::new(1)));
    }

    #[test]
    fn only_the_task_forces_go() {
        // Side 0: an unarmed task force and a ship in none.
        let ships = vec![
            grouped(0, 0, 100_000, 0),
            ship(0, 0, 100_000),
            grouped(1, 1, 50, 1),
        ];
        let r = resolve_with_retreats(
            ships,
            cfg(),
            [Some(rule(0, 0)); 2],
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert!(r.ships[0].retreated && !r.ships[1].retreated);
        // The battle goes on against what stayed.
        assert_eq!(r.winner, None);
        assert_eq!(r.ended_at, cfg().time_limit);
    }

    #[test]
    fn an_estimate_is_kept_until_a_new_one_is_above_nothing() {
        // One task force: a gun ship and an unarmed one. The made-up gun
        // does about 3 a second at the estimate's distance (accuracy 0.3).
        let one = damage_rate(&gun(), &Shot::at(f(ESTIMATE_DISTANCE)));
        assert_eq!(one.round(), 3);
        let mut ships = vec![
            grouped(0, 1, 50, 0),
            grouped(0, 0, 50, 0),
            grouped(1, 2, 50, 1),
        ];
        let mut w = Watch::new(&ships, [Some(rule(0, 0)); 2]);
        assert_eq!(w.started, [2, 1]);
        w.estimate(&ships, 0);
        assert_eq!((w.damage(&ships, 0), w.damage(&ships, 1)), (one, one + one));
        // The gun ship is lost: the task force keeps its old figure.
        ships[0].defenses.destroyed = true;
        w.estimate(&ships, 0);
        assert_eq!(w.damage(&ships, 0), one);
        assert_eq!(w.count(&ships, 0), 1);
        // Fighters in flight count in the damage and not among the ships;
        // by the rules before they did not count.
        let mut wing = grouped(0, 2, 5, 0);
        wing.fighter = true;
        wing.group = None;
        ships.push(wing);
        w.estimate(&ships, 0);
        assert_eq!((w.damage(&ships, 0), w.count(&ships, 0)), (one, 1));
        assert_eq!(w.check_at, [Some(RETREAT_CHECK); 2]);
        w.by_all();
        assert_eq!(w.check_at, [Some(0); 2]);
        w.estimate(&ships, 0);
        assert_eq!(w.damage(&ships, 0), one + one + one);
        assert_eq!(w.count(&ships, 0), 1);
        ships.pop();
        w.estimate(&ships, 0);
        // Told to go, it is out of both sums.
        w.away_at[0] = Some(1);
        assert_eq!((w.damage(&ships, 0), w.count(&ships, 0)), (Fixed::ZERO, 0));
    }

    /// Bugs 33 and 34: in a game of 1.3 a rack counts while it has launches left and a bay
    /// while it has a fighter aboard, and a task force whose weapons are gone counts for
    /// nothing. The original's goes by guns alone and keeps its last figure.
    #[test]
    fn weapons_of_every_kind_are_weighed_while_they_last() {
        let at = Shot::at(f(ESTIMATE_DISTANCE));
        let one = damage_rate(&gun(), &at);
        let mut both = launcher(0, 2, 50);
        both.group = Some(1);
        let missile = damage_rate(&both.racks[0].rack.warhead, &at);
        both.bays.push(BayMount {
            bay: Bay {
                weapon: gun(),
                fighter: both.racks[0].rack.missile,
            },
            ready_at: 0,
        });
        assert!(missile > Fixed::ZERO && one > Fixed::ZERO);
        let weigh = |ships: &[CombatShip], t, rightly| {
            // A battle starts with its ships alone, before anything is launched.
            let mut w = Watch::new(&ships[..3], [Some(rule(0, 0)); 2]);
            w.by_all();
            w.rightly = rightly;
            w.estimate(ships, t);
            w
        };
        let mut ships = vec![both, grouped(0, 0, 50, 1), grouped(1, 1, 50, 2)];
        let of = |w: &Watch, ships: &[CombatShip]| w.damage(ships, 0);
        assert_eq!(of(&weigh(&ships, 0, true), &ships), missile + one);
        assert_eq!(of(&weigh(&ships, 0, false), &ships), Fixed::ZERO);
        // The fighter is out: it counts for itself, and the bay not until the next.
        ships[0].bays[0].ready_at = BAY_RELAUNCH;
        let bay = ships[0].bays[0].bay;
        let wing = CombatShip::launched(0, Some(1), &bay, 0, 0);
        ships.push(wing);
        assert_eq!(of(&weigh(&ships, 0, true), &ships), missile + one);
        assert_eq!(of(&weigh(&ships, 0, false), &ships), one);
        let next = weigh(&ships, BAY_RELAUNCH, true);
        assert_eq!(of(&next, &ships), missile + one + one);
        ships.pop();
        // The last missile is away.
        ships[0].racks[0].ammo = 0;
        assert_eq!(of(&weigh(&ships, 0, true), &ships), Fixed::ZERO);
        // The armed ship is lost: what is left of its task force is harmless.
        ships[0].mounts = ship(0, 1, 50).mounts;
        for (rightly, left) in [(true, Fixed::ZERO), (false, one)] {
            let mut ships = ships.clone();
            let mut w = weigh(&ships, 0, rightly);
            assert_eq!(of(&w, &ships), one);
            ships[0].defenses.destroyed = true;
            w.estimate(&ships, 500);
            assert_eq!(of(&w, &ships), left);
            assert_eq!(w.count(&ships, 0), 1);
        }
    }

    /// A fleet with missiles alone does not run from a weaker one in a game of 1.3.
    #[test]
    fn a_missile_fleet_stands_when_weighed_rightly() {
        let retreats = |rightly: bool| {
            let mut missiles = launcher(0, 1_000, 1_000_000);
            missiles.group = Some(1);
            missiles.racks[0].rack.warhead.shots = 20;
            let ships = vec![missiles, grouped(1, 1, 1_000_000, 2)];
            let ground = lay_out(&ships, &[f(0); 2], &[], GameRng::new(5));
            let mut ground = ground.with_tactics(&ships, &[], tactics::Firing::Recharge, false);
            if rightly {
                ground.weigh_rightly();
            }
            let rules = [Some(rule(0, 2)); 2];
            let lead = Lead::default();
            let rngs = [&mut GameRng::new(3), &mut GameRng::new(4)];
            let r = resolve_on(ships, ground, 30_000, (rules, &lead), rngs, None);
            r.ships[0].retreated
        };
        assert!(retreats(false));
        assert!(!retreats(true));
    }

    /// Bug 32: with allies on a side, all of them decide its retreat in a game of 1.3; in the
    /// original's only the one of the lowest id.
    #[test]
    fn every_allys_relations_decide_a_retreat() {
        use crate::diplomacy::TOTAL_WAR_FRONT;
        let e = EmpireId;
        let mut s = met(false, 1, [30, 30], None);
        // Empire 1 and its ally 3 against 2. Each side of a relation is an empire's own view.
        let mut other = s.diplomacy.relations[0].clone();
        other.empires = (e(2), e(3));
        s.diplomacy.relations[0].sides[0].casus_belli = 40;
        other.sides[0].border_policy = 1;
        (other.sides[1].casus_belli, other.sides[1].border_policy) = (-60, TOTAL_WAR_FRONT);
        s.diplomacy.relations.push(other);
        let asked = |s: &crate::GameState, us: &[EmpireId]| {
            retreat_rule(s, StarId(5), us, &[e(2)]).unwrap()
        };
        let (ours, allys) = ([e(1)], [e(1), e(3)]);
        assert_eq!(asked(&s, &allys), rule(40, 1));
        s.edition = crate::Edition::V1_3;
        assert_eq!(asked(&s, &allys), rule(-60, TOTAL_WAR_FRONT));
        assert_eq!(asked(&s, &ours), rule(40, 1));
        s.past.battles_weighed_wrongly = true;
        assert_eq!(asked(&s, &allys), rule(40, 1));
    }

    #[test]
    fn battles_where_empires_meet() {
        use crate::fleet::{Rings, Ship, TaskForce};
        use crate::travel::Leg;
        use moo3_core::{ShipId, TaskForceId};
        let mut s = crate::GameState::new(1, &Default::default());
        // No colonies in this test: only ships.
        for sys in s.galaxy.systems.iter_mut().flatten() {
            for p in &mut sys.planets {
                p.owner = None;
            }
        }
        let mut add = |owner: u32, star: u32, task_force: Option<u32>| {
            let id = ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: EmpireId(owner),
                design: 0,
                star: StarId(star),
                task_force: task_force.map(TaskForceId),
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        };
        add(2, 5, None);
        add(0, 5, None);
        add(1, 5, None);
        add(0, 5, None);
        add(3, 6, None);
        // Empire 1 is only passing star 6.
        add(1, 6, Some(0));
        add(3, 7, None);
        s.fleets.task_forces.push(TaskForce {
            id: TaskForceId(0),
            owner: EmpireId(1),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(6),
            rings: Rings::default(),
            travel: Some(Leg {
                to: StarId(7),
                progress: Fixed::ZERO,
                total: Fixed::ONE,
            }),
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: true,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        });
        let c = |star: u32, a: u32, b: u32| Conflict {
            star: StarId(star),
            empires: (EmpireId(a), EmpireId(b)),
            allies: Default::default(),
        };
        assert_eq!(find_battles(&s), vec![c(5, 0, 1), c(5, 0, 2), c(5, 1, 2)]);
        // Landing at 6 brings it into a fight there.
        s.fleets.task_forces[0].travel = None;
        assert_eq!(find_battles(&s).last(), Some(&c(6, 1, 3)));
    }

    /// Empires 1 and 2 are at war; who of 3 to 5 joins depends on their
    /// treaties.
    #[test]
    fn allies_join_unless_it_is_awkward() {
        use crate::diplomacy::{
            Diplomacy, Message, Relation, Stance, DEFENSIVE_ALLIANCE, FULL_ALLIANCE,
            NON_AGGRESSION_PACT,
        };
        let e = EmpireId;
        let with = |treaties: &[(u32, u32, u8)]| Diplomacy {
            relations: treaties
                .iter()
                .map(|&(a, b, kind)| Relation {
                    empires: (e(a), e(b)),
                    stance: Stance::Treaty,
                    contact: 1,
                    relation: 0,
                    base: 0,
                    change: 0,
                    war_turns: 0,
                    peace_turns: 0,
                    sides: Default::default(),
                    war_declaration: None,
                    peace: None,
                    treaty: Some(Message::new(kind, e(a), e(b), 3, false)),
                    pronouncements: Vec::new(),
                    trade: Vec::new(),
                    trade_mult: Fixed::ONE,
                })
                .collect(),
            ..Default::default()
        };
        let here = [e(1), e(2), e(3), e(4)];
        let join = |treaties: &[(u32, u32, u8)]| joiners(&with(treaties), &here, (e(1), e(2)));
        let (full, half, pact) = (FULL_ALLIANCE, DEFENSIVE_ALLIANCE, NON_AGGRESSION_PACT);
        // Either alliance will do, a lesser treaty will not.
        assert_eq!(
            join(&[(1, 3, full), (2, 4, half)]),
            [vec![e(3)], vec![e(4)]]
        );
        assert_eq!(join(&[(1, 3, pact)]), [vec![], vec![]]);
        // An ally at peace with the enemy looks on.
        assert_eq!(join(&[(1, 3, full), (2, 3, pact)]), [vec![], vec![]]);
        // Two allies of one side hostile to each other both stay out.
        assert_eq!(join(&[(1, 3, full), (1, 4, full)]), [vec![], vec![]]);
        assert_eq!(
            join(&[(1, 3, full), (1, 4, full), (3, 4, pact)]),
            [vec![e(3), e(4)], vec![]]
        );
        // So do two on opposite sides who are not hostile.
        assert_eq!(
            join(&[(1, 3, full), (2, 4, full), (3, 4, pact)]),
            [vec![], vec![]]
        );
    }

    /// Two allies at a star with an enemy fight it once, whichever ids they
    /// have; an ally who stays out of a battle keeps their own.
    #[test]
    fn allies_fight_in_one_battle() {
        use crate::diplomacy::{
            Diplomacy, Message, Relation, Stance, FULL_ALLIANCE, NON_AGGRESSION_PACT,
        };
        let e = EmpireId;
        let found = |treaties: &[(u32, u32, u8)], here: &[u32]| {
            let diplomacy = Diplomacy {
                relations: treaties
                    .iter()
                    .map(|&(a, b, kind)| Relation {
                        empires: (e(a), e(b)),
                        stance: Stance::Treaty,
                        contact: 1,
                        relation: 0,
                        base: 0,
                        change: 0,
                        war_turns: 0,
                        peace_turns: 0,
                        sides: Default::default(),
                        war_declaration: None,
                        peace: None,
                        treaty: Some(Message::new(kind, e(a), e(b), 3, false)),
                        pronouncements: Vec::new(),
                        trade: Vec::new(),
                        trade_mult: Fixed::ONE,
                    })
                    .collect(),
                ..Default::default()
            };
            let present: Vec<EmpireId> = here.iter().map(|&i| e(i)).collect();
            let mut battles = Vec::new();
            for (n, &a) in present.iter().enumerate() {
                for &b in present[n + 1..]
                    .iter()
                    .filter(|&&b| diplomacy.hostile(a, b))
                {
                    battles.push(Conflict {
                        star: StarId(1),
                        empires: (a, b),
                        allies: joiners(&diplomacy, &present, (a, b)),
                    });
                }
            }
            merge(&diplomacy, battles)
                .iter()
                .map(|c| c.sides().map(|s| s.iter().map(|i| i.0).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        };
        let one = |a: &[u32], b: &[u32]| vec![[a.to_vec(), b.to_vec()]];
        // The sides the same way round, and the other way.
        let ally = |a, b| (a, b, FULL_ALLIANCE);
        assert_eq!(found(&[ally(2, 3)], &[1, 2, 3]), one(&[1], &[2, 3]));
        assert_eq!(found(&[ally(1, 3)], &[1, 2, 3]), one(&[1, 3], &[2]));
        // Two pairs of allies.
        assert_eq!(
            found(&[ally(1, 2), ally(3, 4)], &[1, 2, 3, 4]),
            one(&[1, 2], &[3, 4])
        );
        // No friends: a battle each.
        assert_eq!(found(&[], &[1, 2, 3]).len(), 3);
        // 3 is at peace with 2, so it looks on.
        assert_eq!(
            found(&[ally(1, 3), (2, 3, NON_AGGRESSION_PACT)], &[1, 2, 3]),
            one(&[1], &[2])
        );
    }

    #[test]
    fn a_battle_waits_for_those_its_task_forces_are_in() {
        let (person, computer) = (true, false);
        let list = |b: &[(&[usize], bool)]| {
            let forces: Vec<_> = b.iter().map(|(t, p)| (t.to_vec(), *p)).collect();
            waits(&forces)
        };
        // Only for earlier ones, and only over a shared task force.
        assert_eq!(
            list(&[(&[1, 2], person), (&[1, 3], person), (&[4], person)]),
            [vec![], vec![0], vec![]]
        );
        // For each of them.
        assert_eq!(
            list(&[(&[1, 2], person), (&[1, 3], person), (&[2, 3], person)]),
            [vec![], vec![0], vec![0, 1]]
        );
        // A computer's own is fought at once, or after what it waits for.
        assert_eq!(
            list(&[(&[1, 2], person), (&[2, 3], computer), (&[3, 4], person)]),
            [vec![], vec![0], vec![0]]
        );
        assert_eq!(
            list(&[(&[1, 2], computer), (&[2], person)]),
            [vec![], vec![]]
        );
        // Without a task force nothing is held up.
        assert_eq!(list(&[(&[], person), (&[], person)]), [vec![], vec![]]);
    }

    /// Empire 3 joins empire 1 against empire 2: both lose a ship to it,
    /// and each counts its own losses.
    #[test]
    fn an_ally_fights_and_loses_ships_of_its_own() {
        use crate::diplomacy::{Message, Relation, Stance, FULL_ALLIANCE};
        use crate::fleet::{CombatProfile, Design, HullKind, Ship};
        let e = EmpireId;
        // Reaches across the distance battles are fought at.
        let long_gun = Weapon {
            accuracy_start: f(10_000),
            accuracy_end: f(20_000),
            damage_start: f(10_000),
            damage_end: f(20_000),
            damage_delta: None,
            ..gun()
        };
        let mut s = crate::GameState::new(1, &Default::default());
        s.fleets = Default::default();
        for (id, guns, hull) in [(0, 0, 1), (1, 0, 30), (2, 4, 1000), (3, 1, 130)] {
            let ai = crate::empire::Controller::Ai;
            let mut empire = crate::empire::Empire::new(e(id), String::new(), ai, 0, None);
            empire.designs = vec![Design {
                data: None,
                name: String::new(),
                kind: HullKind::System,
                mission: 0,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 0,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: CombatProfile {
                    speed: f(1500),
                    mounts: vec![long_gun; guns],
                    defenses: ship(0, 0, hull).defenses,
                    ..Default::default()
                }
                .into(),
            }];
            s.empires.push(empire);
            if id > 0 {
                s.fleets.ships.push(Ship {
                    id: moo3_core::ShipId(id - 1),
                    owner: e(id),
                    design: 0,
                    star: StarId(5),
                    task_force: None,
                    gone: false,
                    regroup: 0,
                    settle: None,
                    people: None,
                    orbit: None,
                });
            }
        }
        let relation = |a: u32, b: u32, stance, treaty| Relation {
            empires: (e(a), e(b)),
            stance,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: Default::default(),
            war_declaration: None,
            peace: None,
            treaty,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        };
        let pact = Message::new(FULL_ALLIANCE, e(1), e(3), 3, false);
        s.diplomacy.relations = vec![
            relation(1, 2, Stance::War, None),
            relation(1, 3, Stance::Treaty, Some(pact)),
            relation(2, 3, Stance::War, None),
        ];
        // One battle for the two allies; as until protocol 96, one each.
        let both = [
            ((e(1), e(2)), [vec![e(3)], vec![]]),
            ((e(2), e(3)), [vec![], vec![e(1)]]),
        ];
        let sides = |s: &crate::GameState| -> Vec<_> {
            let found = find_battles(s).into_iter();
            found.map(|c| (c.empires, c.allies)).collect()
        };
        s.past.allies_battle_apart = true;
        assert_eq!(sides(&s), both);
        s.past.allies_battle_apart = false;
        assert_eq!(sides(&s), both[..1]);
        let found = find_battles(&s);
        let records = fight_battles(&mut s, &found);
        assert_eq!(records.len(), 1, "{records:?}");
        let r = &records[0];
        assert_eq!((r.ships, r.lost, r.winner), ([2, 1], [2, 0], Some(e(2))));
        assert!(
            r.casualties.iter().all(|c| c.1 == 100),
            "{:?}",
            r.casualties
        );
        assert!(!r.casualties.is_empty());
        assert_eq!(r.hull, [160, 1000]);
        let ally = Ally {
            empire: e(3),
            ships: 1,
            planets: 0,
            lost: 1,
            retreated: 0,
        };
        assert_eq!(r.allies, [vec![ally], vec![]]);
        assert_eq!((r.side_of(e(3)), r.side_of(e(0))), (Some(0), None));
        // 30 hull points count as 1, and 130 as 1.
        let troops = |victim: u32, by: u32| {
            let r = s.diplomacy.relation(e(victim), e(by)).unwrap();
            r.side(e(victim)).unwrap().losses.troops
        };
        assert_eq!((troops(1, 2), troops(3, 2), troops(2, 1)), (1, 1, 0));
    }

    /// Two empires at war with one armed ship each at a star with no
    /// planets: `person` plays empire 1, `policy` is both border policies
    /// and `hulls` their hull points.
    fn meeting(person: bool, policy: u8, hulls: [i64; 2]) -> Vec<BattleRecord> {
        meeting_with(person, policy, hulls, None).0
    }

    /// [`meeting`], with empire 1's chosen mission, and the scheduler's
    /// view of the battle.
    fn meeting_with(
        person: bool,
        policy: u8,
        hulls: [i64; 2],
        mission: Option<u8>,
    ) -> (Vec<BattleRecord>, Vec<crate::battle_missions::Scheduled>) {
        let mut s = met(person, policy, hulls, mission);
        let found = find_battles(&s);
        assert_eq!(found.len(), 1);
        fight_scheduled_battles(&mut s, &found)
    }

    /// The game [`meeting_with`] plays, before the battle.
    fn met(person: bool, policy: u8, hulls: [i64; 2], mission: Option<u8>) -> crate::GameState {
        use crate::diplomacy::{Relation, Stance};
        use crate::fleet::{CombatProfile, Design, HullKind, Ship};
        let e = EmpireId;
        let long_gun = Weapon {
            accuracy_start: f(10_000),
            accuracy_end: f(20_000),
            damage_start: f(10_000),
            damage_end: f(20_000),
            damage_delta: None,
            ..gun()
        };
        let mut s = crate::GameState::new(1, &Default::default());
        s.fleets = Default::default();
        // Empires are found by their place in the list.
        let ai = crate::empire::Controller::Ai;
        s.empires
            .push(crate::empire::Empire::new(e(0), String::new(), ai, 0, None));
        for (id, hull) in [(1u32, hulls[0]), (2, hulls[1])] {
            let who = if person && id == 1 {
                crate::empire::Controller::Human
            } else {
                crate::empire::Controller::Ai
            };
            let mut empire = crate::empire::Empire::new(e(id), String::new(), who, 0, None);
            empire.designs = vec![Design {
                data: None,
                name: String::new(),
                kind: HullKind::System,
                mission: 0,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 0,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: CombatProfile {
                    speed: f(1500),
                    mounts: vec![long_gun],
                    defenses: ship(0, 0, hull).defenses,
                    ..Default::default()
                }
                .into(),
            }];
            s.empires.push(empire);
            s.fleets.ships.push(Ship {
                id: moo3_core::ShipId(id - 1),
                owner: e(id),
                design: 0,
                star: StarId(5),
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
        let mut sides: [crate::diplomacy::Side; 2] = Default::default();
        for side in &mut sides {
            side.border_policy = policy;
        }
        s.diplomacy.relations = vec![Relation {
            empires: (e(1), e(2)),
            stance: Stance::War,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides,
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        }];
        if let Some(mission) = mission {
            s.fleets
                .battle_orders
                .missions
                .push(crate::battle_orders::Chosen {
                    by: e(1),
                    star: StarId(5),
                    against: e(2),
                    mission,
                });
        }
        s
    }

    /// A battle starts the count of a war's quiet turns again (`0x5bec80`),
    /// fought or called off, for every empire of one side against every one
    /// of the other, and touches nothing else of the relation. Without one
    /// the count goes on.
    #[test]
    fn a_battle_keeps_a_war_from_lapsing() {
        use crate::diplomacy::Stance;
        let e = EmpireId;
        let mut s = met(false, crate::diplomacy::DEFENSIVE_FRONT, [100, 100], None);
        let mut ally = s.diplomacy.relations[0].clone();
        ally.empires = (e(2), e(3));
        let mut apart = ally.clone();
        apart.empires = (e(1), e(3));
        s.diplomacy.relations.extend([ally, apart]);
        s.diplomacy.relations.sort_by_key(|r| r.empires);
        for r in &mut s.diplomacy.relations {
            r.war_turns = 7;
        }
        s.diplomacy.relations[0].stance = Stance::Neutral;
        let found = find_battles(&s);
        let mut fought = fight_battles(&mut s.clone(), &found);
        fought[0].allies[0].push(Ally {
            empire: e(3),
            ships: 0,
            planets: 0,
            lost: 0,
            retreated: 0,
        });
        let mut off = fought.clone();
        off[0].called_off = true;
        off[0].winner = None;
        for battles in [fought, off] {
            let mut after = s.diplomacy.clone();
            after.note_battles(&battles);
            let turns: Vec<_> = after.relations.iter().map(|r| r.war_turns).collect();
            // 1 and 3 fight side by side.
            assert_eq!(turns, [0, 7, 0]);
            for r in &mut after.relations {
                r.war_turns = 7;
            }
            assert_eq!(after, s.diplomacy);
        }
        let mut quiet = s.diplomacy.clone();
        quiet.note_battles(&[]);
        assert_eq!(quiet, s.diplomacy);
    }

    /// Put [`met`]'s two empires at a star with a planet of the second's.
    fn around_a_planet(s: &mut crate::GameState) {
        let planet = crate::system::Planet {
            orbit: 1,
            owner: Some(EmpireId(2)),
            ..crate::planet_buildings::tests::planet(Vec::new())
        };
        let system = crate::system::StarSystem {
            star: crate::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: Fixed::ONE,
                mass: Fixed::ONE,
                radius: Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: vec![planet],
            blockaded: Vec::new(),
            old_claims: Vec::new(),
        };
        let star = StarId(s.galaxy.systems.len() as u32);
        s.galaxy.systems.push(Some(system));
        s.fleets.ships.iter_mut().for_each(|x| x.star = star);
        s.fleets.battle_orders.missions[0].star = star;
    }

    /// The phase works on the battle's own list of task forces, which holds ten a
    /// side: of twelve that come, two sit the battle out and neither bombard nor
    /// land. Until network protocol 141 all of them did.
    #[test]
    fn only_the_task_forces_in_the_battle_bombard() {
        let e = EmpireId;
        // With system ships, which take one of the ten places.
        for (past, system, forces) in [(false, false, 10), (false, true, 9), (true, false, 12)] {
            let assault = Some(crate::battle_missions::ASSAULT);
            let mut s = met(true, crate::diplomacy::TOTAL_WAR_FRONT, [100, 1], assault);
            s.past.idle_fleets_bombard = past;
            let mut warship = s.empires[1].designs[0].clone();
            warship.kind = crate::fleet::HullKind::Star;
            warship.bombard = f(7);
            s.empires[1].designs.push(warship);
            s.fleets.ships[0].gone = !system;
            for _ in 0..12 {
                let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
                let mut ship = s.fleets.ships[1].clone();
                (ship.id, ship.owner, ship.design) = (id, e(1), 1);
                s.fleets.ships.push(ship);
                let rings = crate::fleet::Rings {
                    core: vec![id],
                    ..Default::default()
                };
                crate::fleet::push_task_force(&mut s.fleets, e(1), StarId(5), 0, 0, 0, None, rings);
            }
            around_a_planet(&mut s);
            for t in s.fleets.task_forces.iter_mut() {
                t.star = StarId(s.galaxy.systems.len() as u32 - 1);
            }
            let found = find_battles(&s);
            let (battles, schedule) = fight_scheduled_battles(&mut s, &found);
            assert_eq!(battles[0].winner, Some(e(1)));
            assert_eq!(schedule[0].forces[0].len(), forces.min(10));
            let attacks = crate::bombardment::phase(&mut s, &battles, &schedule);
            assert_eq!(attacks[0].before.ships, forces);
            assert_eq!(attacks[0].power, f(7 * forces as i64));
        }
    }

    /// An empire's system ships are a task force like any other in a battle, and
    /// bombard the planet with the rest after it: at Urna the six of the empire
    /// next door kill people on planet I every turn. The page counts only task
    /// forces' ships (`0x479bf0`). Until network protocol 108 they held fire.
    #[test]
    fn system_ships_bombard_the_planet_they_won() {
        let e = EmpireId;
        for (past, power) in [(false, 7), (true, 0)] {
            let assault = Some(crate::battle_missions::ASSAULT);
            let mut s = met(true, crate::diplomacy::TOTAL_WAR_FRONT, [100, 1], assault);
            s.past.system_ships_hold_fire = past;
            for (id, power) in [(1, 7), (2, 100)] {
                s.empires[id].designs[0].bombard = f(power);
            }
            around_a_planet(&mut s);
            let found = find_battles(&s);
            let (battles, schedule) = fight_scheduled_battles(&mut s, &found);
            assert_eq!(battles[0].winner, Some(e(1)));
            let attacks = crate::bombardment::phase(&mut s, &battles, &schedule);
            assert_eq!(attacks.len(), 1);
            assert_eq!((attacks[0].by, attacks[0].power), (e(1), f(power)));
            assert_eq!(attacks[0].before.ships, 0);
        }
    }

    /// Ships left at a planet given away meet its new owner there, unless a pact,
    /// an alliance or an enforced peace holds (`0x5be180`). With nothing signed the
    /// computer's mission for the giver (`0x634c50`) is to assault the planet when
    /// they have another one at the star and ships enough, and one that nothing
    /// defends is won and open to an attack from orbit the same turn. Without a planet
    /// of their own there, or with a trade agreement, nobody fights. Version 1.3 plays
    /// it as the original does.
    #[test]
    fn a_giver_without_a_pact_may_attack_the_planet_given() {
        use crate::battle_missions::{ASSAULT, BLOCKADE, DEFEND};
        use crate::diplomacy::{Stance, DEFENSIVE_FRONT, QUIET_FRONT};
        for edition in crate::Edition::ALL {
            for (stance, policy, settled, mission) in [
                (Stance::Neutral, DEFENSIVE_FRONT, true, Some(ASSAULT)),
                (Stance::Neutral, DEFENSIVE_FRONT, false, Some(BLOCKADE)),
                (Stance::Treaty, QUIET_FRONT, true, Some(DEFEND)),
                (Stance::EnforcedPeace, DEFENSIVE_FRONT, true, None),
            ] {
                let case = format!("{edition:?} {stance:?} {settled}");
                let mut s = met(true, policy, [100, 1], Some(ASSAULT));
                s.edition = edition;
                around_a_planet(&mut s);
                s.fleets.battle_orders.missions.clear();
                s.fleets.ships[1].gone = true;
                s.diplomacy.relations[0].stance = stance;
                if settled {
                    let system = s.galaxy.systems.iter_mut().last().unwrap();
                    let planets = &mut system.as_mut().unwrap().planets;
                    let mut own = planets[0].clone();
                    (own.orbit, own.owner) = (2, Some(EmpireId(1)));
                    planets.push(own);
                }
                let found = find_battles(&s);
                let (battles, schedule) = fight_scheduled_battles(&mut s, &found);
                let went = schedule.first().map(|b| b.missions[0]);
                assert_eq!(went, mission, "{case}");
                let attacks = crate::bombardment::phase(&mut s, &battles, &schedule);
                let orbits: Vec<u8> = attacks.iter().map(|a| a.orbit).collect();
                let hit = mission == Some(ASSAULT);
                assert_eq!(orbits, if hit { vec![1] } else { vec![] }, "{case}");
            }
        }
    }

    /// With no weapon on either side the time runs out: nobody wins or
    /// loses anything, and the missions did not call it off.
    #[test]
    fn a_battle_without_weapons_is_a_draw() {
        let mut s = met(false, crate::diplomacy::DEFENSIVE_FRONT, [100, 100], None);
        for e in &mut s.empires {
            for d in &mut e.designs {
                d.combat.mounts.clear();
            }
        }
        let found = find_battles(&s);
        let r = fight_battles(&mut s, &found);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].winner, r[0].called_off), (None, false));
        assert_eq!((r[0].ships, r[0].lost), ([1, 1], [0, 0]));
        assert_eq!(s.fleets.ships.iter().filter(|x| !x.gone).count(), 2);
    }

    /// Planets alone fight nobody, their orbital ships neither, and whoever
    /// has a fleet is the first side (KLACKON's turn 206 at Tarsin and Tania).
    #[test]
    fn a_battle_needs_a_fleet() {
        use crate::fleet::{HullKind, Rings, TaskForce};
        use moo3_core::{ShipId, TaskForceId};
        let e = EmpireId;
        let mut s = met(false, crate::diplomacy::TOTAL_WAR_FRONT, [30, 30], None);
        let star = StarId(5);
        let orbit = 3;
        let planets = [(1, 2), (2, orbit)].map(|(owner, orbit)| {
            let mut p = crate::specials::tests::planet(1);
            (p.owner, p.orbit) = (Some(e(owner)), orbit);
            p
        });
        let systems = (0..6).map(|n| {
            (n == star.0).then(|| crate::system::StarSystem {
                star: crate::system::StarInfo {
                    luminosity_class: "V".into(),
                    spectral: "G2".into(),
                    temperature: 5800,
                    luminosity: Fixed::ONE,
                    mass: Fixed::ONE,
                    radius: Fixed::ONE,
                    first_orbit: 1,
                    age: 1000,
                },
                planets: planets.to_vec(),
                blockaded: Vec::new(),
                old_claims: Vec::new(),
            })
        });
        s.galaxy.systems = systems.collect::<Vec<_>>().into();
        s.fleets.ships.iter_mut().for_each(|x| x.gone = true);
        assert!(find_battles(&s).is_empty());
        // An orbital ship of empire 2 is no fleet, but it is a defence of its
        // planet alone.
        let mut orbital = s.empires[2].designs[0].clone();
        orbital.kind = HullKind::Orbital;
        s.empires[2].designs.push(orbital);
        let ship = &mut s.fleets.ships[1];
        (ship.gone, ship.design, ship.star, ship.orbit) = (false, 1, star, Some(orbit));
        assert!(find_battles(&s).is_empty());
        let side = crate::battle_missions::Side {
            empires: vec![e(2)],
            ..Default::default()
        };
        let strength =
            |s: &_| crate::battle_missions::strength(s, star, (&side, &Default::default()), true);
        assert_eq!(strength(&s), Fixed::ZERO);
        let hulls = crate::military_ai::orbital_hulls(&s);
        assert_eq!(hulls.at(e(2), star, orbit), f(30).raw());
        assert_eq!(hulls.at(e(2), star, orbit + 1), 0);
        // A system ship is one, and the side that has it comes first.
        s.fleets.ships[1].design = 0;
        s.fleets.ships[1].orbit = None;
        assert_eq!(strength(&s), f(30));
        let found = find_battles(&s);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].empires, (e(2), e(1)));
        // As until protocol 106.
        s.fleets.ships[1].gone = true;
        s.past.older_scheduler_rows = true;
        assert_eq!(find_battles(&s)[0].empires, (e(1), e(2)));
        s.past = Default::default();
        // Ships away on an expedition fight nowhere.
        s.fleets.ships[1].gone = false;
        s.fleets.ships[1].task_force = Some(TaskForceId(0));
        s.fleets.task_forces.push(TaskForce {
            id: TaskForceId(0),
            owner: e(2),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star,
            rings: Rings {
                core: vec![ShipId(1)],
                ..Rings::default()
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: true,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        });
        assert_eq!(ships_at(&s, star, &[e(2)]), [1]);
        s.fleets.task_forces[0].expedition = true;
        assert!(ships_at(&s, star, &[e(2)]).is_empty());
    }

    /// The scheduler's strength is a ship count, with the assaulted planet
    /// and its orbital ships for the planet's owner only.
    #[test]
    fn an_assaulted_planet_adds_to_its_owners_strength() {
        use crate::battle_missions::{ASSAULT, BLOCKADE, DEFEND};
        use crate::fleet::{Design, HullKind, Ship};
        let mut s = crate::GameState::new(1, &Default::default());
        s.fleets = Default::default();
        let ai = crate::empire::Controller::Ai;
        for id in 0..3 {
            let mut e = crate::empire::Empire::new(EmpireId(id), String::new(), ai, 0, None);
            e.designs = [HullKind::System, HullKind::Orbital]
                .map(|kind| Design {
                    data: None,
                    name: String::new(),
                    kind,
                    mission: 0,
                    warp_speed: Fixed::ZERO,
                    colony_pods: 0,
                    outpost_pods: 0,
                    troop_capacity: 0,
                    hull_size: 0,
                    bombard: Fixed::ZERO,
                    cost: Fixed::ZERO,
                    deleted: false,
                    obsolete: false,
                    combat: Default::default(),
                })
                .to_vec();
            s.empires.push(e);
        }
        // Empire 1 has two ships there; empire 2 three and two orbitals.
        for (owner, design) in [(1, 0), (1, 0), (2, 0), (2, 0), (2, 0), (2, 1), (2, 1)] {
            let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: EmpireId(owner),
                design,
                star: StarId(5),
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
        let star = StarId(5);
        let sides = [1, 2].map(|e| ships_at(&s, star, &[EmpireId(e)]));
        let planets = [vec![], vec![(EmpireId(2), 0)]];
        let owners = [vec![EmpireId(1)], vec![EmpireId(2)]];
        let shown =
            |missions, targets| strengths(&s, star, &owners, &sides, &planets, missions, targets);
        assert_eq!(
            shown([ASSAULT, DEFEND], [Some(0), None]),
            [[2], [3 + 1 + 2]]
        );
        // No assault: neither the planet nor its orbital ships count.
        assert_eq!(shown([BLOCKADE, DEFEND], [None, None]), [[2], [3]]);
    }

    /// The second of two battles at a star has the fleet the first cost in its
    /// strength, but not on the field, whether it was lost or got away.
    #[test]
    fn a_later_battle_counts_a_fleet_that_is_gone_but_is_not_fought_by_it() {
        use crate::fleet::{Rings, TaskForce};
        use moo3_core::{ShipId, TaskForceId};
        let e = EmpireId;
        let policy = crate::diplomacy::TOTAL_WAR_FRONT;
        let mut s = met(false, policy, [30, 1000], None);
        // A third empire like the second, at war with both.
        let (mut third, mut its) = (s.empires[2].clone(), s.fleets.ships[1].clone());
        (third.id, its.id, its.owner) = (e(3), ShipId(2), e(3));
        s.empires.push(third);
        s.fleets.ships.push(its);
        for pair in [(e(1), e(3)), (e(2), e(3))] {
            let mut r = s.diplomacy.relations[0].clone();
            r.empires = pair;
            s.diplomacy.relations.push(r);
        }
        s.fleets.ships[0].task_force = Some(TaskForceId(0));
        s.fleets.task_forces.push(TaskForce {
            id: TaskForceId(0),
            owner: e(1),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(5),
            rings: Rings {
                core: vec![ShipId(0)],
                ..Default::default()
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: false,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        });
        let found = find_battles(&s);
        let pairs: Vec<_> = found.iter().map(|c| c.empires).collect();
        assert_eq!(pairs, [(e(1), e(2)), (e(1), e(3)), (e(2), e(3))]);
        // The first battle costs it, and the second goes on without it.
        let mut fought = s.clone();
        let (records, schedule) = fight_scheduled_battles(&mut fought, &found);
        assert_eq!((records[0].lost, records[0].retreated), ([1, 0], [0, 0]));
        assert_eq!(schedule[0].strength, [[1], [1]]);
        assert_eq!(schedule[0].left, [[0], [1]]);
        assert_eq!(schedule[1].strength, [[1], [1]]);
        assert_eq!(schedule[1].left, [[0], [1]]);
        let second = |r: &[BattleRecord], n: usize| (r[n].ships, r[n].winner);
        assert_eq!(second(&records, 1), ([0, 1], Some(e(3))));
        // One that got away from a battle before is not fought with either.
        let mut away = s.clone();
        turn_back(&mut away, 0);
        let mut past = away.clone();
        let (records, schedule) = fight_scheduled_battles(&mut away, &found[1..2]);
        assert_eq!(schedule[0].strength, [[1], [1]]);
        assert_eq!(schedule[0].left, [[0], [1]]);
        assert_eq!(second(&records, 0), ([0, 1], Some(e(3))));
        assert!(!away.fleets.ships[0].gone);
        // As until protocol 98: lost, it was not counted; away, it fought.
        past.past.later_battles_anew = true;
        let (records, _) = fight_scheduled_battles(&mut past, &found[1..2]);
        assert_eq!(records[0].ships, [1, 1]);
        s.past.later_battles_anew = true;
        let (_, schedule) = fight_scheduled_battles(&mut s, &found);
        assert_eq!(schedule[1].strength, [[0], [1]]);
    }

    /// A planet without bases is defended by whatever ship of its side is there,
    /// unarmed too (bug 179). In version 1.3 only one that can fight does: without
    /// it the planet falls at once, its owner hears that it could not defend itself,
    /// and the unarmed ships get away whole.
    #[test]
    fn in_1_3_an_unarmed_ship_defends_no_planet() {
        use crate::battle_missions::{Came, ASSAULT};
        use crate::fleet::{HullKind, Rings};
        use crate::reports::kind;
        let e = EmpireId;
        let mut s = met(
            true,
            crate::diplomacy::TOTAL_WAR_FRONT,
            [100, 100],
            Some(ASSAULT),
        );
        for id in [1, 2] {
            s.empires[id].designs[0].kind = HullKind::Star;
            let rings = Rings {
                core: vec![moo3_core::ShipId(id as u32 - 1)],
                ..Default::default()
            };
            let star = StarId(5);
            crate::fleet::push_task_force(&mut s.fleets, e(id as u32), star, 0, 0, 0, None, rings);
        }
        around_a_planet(&mut s);
        let star = StarId(s.galaxy.systems.len() as u32 - 1);
        s.fleets.task_forces.iter_mut().for_each(|t| t.star = star);
        let armed = s.clone();
        s.empires[2].designs[0].combat.mounts.clear();
        let fight = |s: &crate::GameState, edition, unfair| {
            let mut s = s.clone();
            (s.edition, s.past.landings_unfair) = (edition, unfair);
            let found = find_battles(&s);
            let (r, b) = fight_scheduled_battles(&mut s, &found);
            let told = crate::reports::battle(&r[0], s.assault(&r[0], &b));
            let kinds: Vec<String> = told.iter().map(|r| r.kind.to_string()).collect();
            (b[0].came, r[0].clone(), b[0].left.clone(), kinds, s)
        };
        let (old, new) = (crate::Edition::Original, crate::Edition::V1_3);
        let (won, fought) = (Came::Won(0, 0), Came::Fought(Some(0)));
        let (came, record, left, kinds, after) = fight(&s, new, false);
        assert_eq!((came, record.winner), (won, Some(e(1))));
        assert_eq!((record.lost, record.retreated), ([0, 0], [0, 1]));
        // The planet counts with its owner's strength, the ship no more.
        assert_eq!(left, [[1], [1]]);
        let bare = [kind::THEIR_PLANET_DEFENSELESS, kind::OUR_PLANET_DEFENSELESS];
        assert_eq!(kinds, bare);
        assert!(!after.fleets.ships[1].gone && after.fleets.task_forces[1].blocked);
        assert!(!after.fleets.task_forces[0].blocked);
        // The original's, and 1.3's until protocol 178.
        assert_eq!(fight(&s, old, false).0, fought);
        assert_eq!(fight(&s, new, true).0, fought);
        // With a gun it is a battle in both, and so it is beside an orbital ship.
        assert_eq!(fight(&armed, new, false).0, fought);
        let mut base = s.empires[2].designs[0].clone();
        base.kind = HullKind::Orbital;
        s.empires[2].designs.push(base);
        let mut orbital = s.fleets.ships[1].clone();
        orbital.id = moo3_core::ShipId(2);
        (orbital.design, orbital.task_force, orbital.orbit) = (1, None, Some(1));
        s.fleets.ships.push(orbital);
        assert_eq!(fight(&s, new, false).0, fought);
    }

    /// Version 1.3 leaves out of a star's later battle what is gone when it
    /// starts (bug 220): in the strengths shown, and in who takes a planet or
    /// wins. The original's games count it still.
    #[test]
    fn in_1_3_a_later_battle_leaves_out_what_is_gone() {
        use crate::battle_missions::{Came, ASSAULT};
        let e = EmpireId;
        let policy = crate::diplomacy::TOTAL_WAR_FRONT;
        // Empire 1 assaults the planet of empire 2, each with a task force.
        let mut s = met(true, policy, [100, 100], Some(ASSAULT));
        let mut warship = s.empires[1].designs[0].clone();
        warship.kind = crate::fleet::HullKind::Star;
        for id in [1, 2] {
            s.empires[id].designs = vec![warship.clone()];
            let rings = crate::fleet::Rings {
                core: vec![moo3_core::ShipId(id as u32 - 1)],
                ..Default::default()
            };
            let star = StarId(5);
            crate::fleet::push_task_force(&mut s.fleets, e(id as u32), star, 0, 0, 0, None, rings);
        }
        around_a_planet(&mut s);
        let star = StarId(s.galaxy.systems.len() as u32 - 1);
        s.fleets.task_forces.iter_mut().for_each(|t| t.star = star);
        let found = find_battles(&s);
        assert_eq!(found.len(), 1);
        // As if an earlier battle had cost a side its force: it got away.
        let fight = |edition, away: &[usize]| {
            let mut s = s.clone();
            s.edition = edition;
            for &t in away {
                s.fleets.task_forces[t].blocked = true;
            }
            let (r, b) = fight_scheduled_battles(&mut s, &found);
            (
                r[0].winner,
                r[0].called_off,
                b[0].strength.clone(),
                b[0].came,
            )
        };
        let (old, new) = (crate::Edition::Original, crate::Edition::V1_3);
        // The attacker's is gone: the planet stays its owner's.
        let came = Came::Fought(Some(0));
        assert_eq!(
            fight(new, &[0]),
            (Some(e(2)), false, [vec![0], vec![1]], came)
        );
        assert_eq!(fight(old, &[0]).2, [[1], [1]]);
        // The defender's is gone: with no base the planet is taken at once.
        let won = Came::Won(0, 0);
        assert_eq!(
            fight(new, &[1]),
            (Some(e(1)), false, [vec![1], vec![0]], won)
        );
        assert_eq!(fight(old, &[1]).3, came);
        // Both are: an attacker that is not there takes nothing.
        assert_eq!(
            fight(new, &[0, 1]),
            (Some(e(2)), false, [vec![0], vec![0]], came)
        );
        // The original's fleet that is gone wins a planet without a ship of its
        // own at once.
        let mut bare = s.clone();
        bare.fleets.ships[1].gone = true;
        let found = find_battles(&bare);
        for (edition, winner) in [(old, e(1)), (new, e(2))] {
            let mut bare = bare.clone();
            bare.edition = edition;
            bare.fleets.task_forces[0].blocked = true;
            let (r, _) = fight_scheduled_battles(&mut bare, &found);
            assert_eq!(r[0].winner, Some(winner));
        }
        // Away from any planet with both gone nobody wins.
        let mut open = met(true, policy, [100, 100], None);
        open.edition = new;
        let found = find_battles(&open);
        open.fleets.ships.iter_mut().for_each(|x| x.gone = true);
        let (r, b) = fight_scheduled_battles(&mut open, &found);
        assert_eq!((r[0].winner, r[0].called_off), (None, true));
        assert_eq!((&b[0].strength, b[0].ships), (&[vec![0], vec![0]], [0, 0]));
    }

    /// An order counts in the battle it was given in, not in another its
    /// empire has at that star in the turn.
    #[test]
    fn an_order_counts_in_its_own_battle_alone() {
        use crate::battle_orders::Part;
        use moo3_core::ShipId;
        let e = EmpireId;
        let policy = crate::diplomacy::TOTAL_WAR_FRONT;
        let mut s = met(true, policy, [30_000, 30_000], None);
        let (mut third, mut its) = (s.empires[2].clone(), s.fleets.ships[1].clone());
        (third.id, its.id, its.owner) = (e(3), ShipId(2), e(3));
        s.empires.push(third);
        s.fleets.ships.push(its);
        let mut r = s.diplomacy.relations[0].clone();
        r.empires = (e(1), e(3));
        s.diplomacy.relations.push(r);
        // Strangers to each other, the other two fight as well.
        let found = find_battles(&s);
        let found = &found[..2];
        let pairs: Vec<_> = found.iter().map(|c| c.empires).collect();
        assert_eq!(pairs, [(e(1), e(2)), (e(1), e(3))]);
        s.fleets.battle_orders.missions = [2, 3]
            .map(|against| crate::battle_orders::Chosen {
                by: e(1),
                star: StarId(5),
                against: e(against),
                mission: crate::battle_missions::INTERCEPT,
            })
            .to_vec();
        // The first is ceded, the second controlled.
        s.fleets.battle_orders.parts = vec![Part {
            by: e(1),
            star: StarId(5),
            against: e(3),
            control: true,
            at: 0,
        }];
        let films = |s: &crate::GameState, against: Option<EmpireId>, orders: usize| {
            let mut s = s.clone();
            s.fleets.battle_orders.given = vec![
                Given {
                    by: e(1),
                    star: StarId(5),
                    against,
                    at: 1,
                    who: Party::Ship(ShipId(0)),
                    order: Order::Move([0, 20_000]),
                };
                orders
            ];
            let (records, _) = fight_scheduled_battles(&mut s, found);
            [0, 1].map(|n| records[n].film.clone().map(|f| f.frames).unwrap())
        };
        let none = films(&s, None, 0);
        let told = films(&s, Some(e(3)), 1);
        assert!(told[0] == none[0] && told[1] != none[1]);
        // Not known, and as until protocol 108: in both.
        let both = films(&s, None, 1);
        assert!(both[0] != none[0] && both[1] == told[1]);
        s.past.orders_in_every_battle = true;
        assert!(films(&s, Some(e(3)), 1) == both);
        // It is given in the battle last taken part in at that star.
        let issuer = crate::Issuer::Empire(e(1));
        let part = |against| crate::Command::TakePart {
            star: StarId(5),
            against: e(against),
            control: true,
            at: 0,
        };
        let order = |star| crate::Command::BattleOrder {
            star: StarId(star),
            at: 1,
            who: Party::Ship(ShipId(0)),
            order: Order::Halt,
        };
        s.fleets.battle_orders = Default::default();
        for c in [part(2), order(5), order(6), part(3), order(5)] {
            s.apply(issuer, &c).unwrap();
        }
        let given = s.fleets.battle_orders.given.iter().map(|g| g.against);
        assert_eq!(given.collect::<Vec<_>>(), [Some(e(2)), None, Some(e(3))]);
    }

    /// A person's mission takes the place of the computer's when it is
    /// open to their side: an intercept fights where two holds do not, and
    /// a mission the side may not take is left aside.
    #[test]
    fn a_persons_mission_decides_their_side() {
        use crate::battle_missions::{Came, ASSAULT, HOLD, INTERCEPT};
        use crate::diplomacy::DEFENSIVE_FRONT;
        let off = |b: &[BattleRecord]| b.len() == 1 && b[0].called_off && b[0].winner.is_none();
        let (fought, schedule) = meeting_with(true, DEFENSIVE_FRONT, [100, 100], None);
        assert!(off(&fought));
        assert_eq!(schedule.len(), 1);
        let b = schedule[0].clone();
        assert_eq!((b.computer, b.missions), ([HOLD, HOLD], [HOLD, HOLD]));
        assert_eq!((b.came, b.ships), (Came::CalledOff, [1, 1]));
        assert_eq!(b.open[0], [false, true, false, false, true]);
        let (fought, schedule) = meeting_with(true, DEFENSIVE_FRONT, [100, 100], Some(INTERCEPT));
        assert!(fought.len() == 1 && !fought[0].called_off);
        assert_eq!(schedule[0].missions, [INTERCEPT, HOLD]);
        assert_eq!(schedule[0].came, Came::Fought(None));
        let (fought, schedule) = meeting_with(true, DEFENSIVE_FRONT, [100, 100], Some(ASSAULT));
        assert!(off(&fought));
        assert_eq!(schedule[0].missions, [HOLD, HOLD]);
        // Without a person it is set up too, but the scheduler shows none.
        let (fought, schedule) = meeting_with(false, DEFENSIVE_FRONT, [100, 100], None);
        assert_eq!((fought.len(), schedule.len()), (1, 1));
        assert!(!schedule[0].person && b.person);
    }

    /// Under auto-run the computer has the player's empire, but its battles are
    /// paired as a person's are, with no scheduler to show; until protocol 119
    /// they were fought like any two computers'.
    #[test]
    fn an_auto_run_empires_battle_may_be_called_off() {
        use crate::diplomacy::DEFENSIVE_FRONT;
        let mut s = met(false, DEFENSIVE_FRONT, [100, 100], None);
        s.empires[2].auto_run = true;
        let off = |s: &crate::GameState| {
            let mut s = s.clone();
            let found = find_battles(&s);
            let (fought, schedule) = fight_scheduled_battles(&mut s, &found);
            assert!(!schedule[0].person);
            fought[0].called_off
        };
        assert!(off(&s) && s.plays_as_person(&s.empires[2]));
        assert!(!s.plays_as_person(&s.empires[1]));
        s.past.auto_run_battles_unpaired = true;
        assert!(!off(&s) && !s.plays_as_person(&s.empires[2]));
    }

    /// With no planets each side may intercept or hold. On a defensive
    /// front the computer holds; two sides holding fight only when no
    /// person is in the battle, since only a person's battle is paired.
    #[test]
    fn two_sides_holding_fight_only_without_a_person() {
        use crate::diplomacy::{DEFENSIVE_FRONT, TOTAL_WAR_FRONT};
        assert!(!meeting(false, DEFENSIVE_FRONT, [100, 100])[0].called_off);
        assert!(meeting(true, DEFENSIVE_FRONT, [100, 100])[0].called_off);
        // On total war the stronger side intercepts (its strength above
        // the enemy's times the advantage it needs, 1 with no rules), and
        // a hold against an intercept is fought away from the planets.
        assert!(meeting(true, TOTAL_WAR_FRONT, [100, 100])[0].called_off);
        let r = meeting(true, TOTAL_WAR_FRONT, [300, 100]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].winner, Some(EmpireId(1)));
    }

    #[test]
    fn ten_task_forces_and_eighteen_system_ships_fight() {
        use crate::fleet::{Design, HullKind, Rings, Ship, TaskForce};
        use moo3_core::{ShipId, TaskForceId};
        let mut s = crate::GameState::new(1, &Default::default());
        let me = EmpireId(1);
        let hull = |kind| Design {
            data: None,
            name: String::new(),
            kind,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        for id in [EmpireId(0), me] {
            let ai = crate::empire::Controller::Ai;
            let mut e = crate::empire::Empire::new(id, String::new(), ai, 0, None);
            e.designs = vec![hull(HullKind::Star), hull(HullKind::System)];
            s.empires.push(e);
        }
        s.fleets = Default::default();
        let mut add = |design: u16, force: Option<u32>| {
            let id = ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: me,
                design,
                star: StarId(5),
                task_force: force.map(TaskForceId),
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        };
        // Twelve task forces of one ship, and one ship in reserve.
        for t in 0..12 {
            add(0, Some(t));
        }
        add(0, None);
        for t in 0..12 {
            s.fleets.task_forces.push(TaskForce {
                id: TaskForceId(t),
                owner: me,
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star: StarId(5),
                rings: Rings::default(),
                travel: None,
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                scrapping: false,
                expedition: false,
                duty: None,
                last_star: None,
                blocked: false,
                fresh: true,
                strike_orbit: None,
                landings: 0,
                troops: Vec::new(),
            });
        }
        let star = StarId(5);
        assert_eq!(ships_at(&s, star, &[me]), (0..10).collect::<Vec<_>>());
        // Twenty system ships take one of the ten places, and two of them
        // have no room.
        for _ in 0..20 {
            let id = ShipId(s.fleets.ships.len() as u32);
            let ship = Ship {
                id,
                design: 1,
                task_force: None,
                ..s.fleets.ships[0].clone()
            };
            s.fleets.ships.push(ship);
        }
        let fight: Vec<usize> = (0..9).chain(13..31).collect();
        assert_eq!(ships_at(&s, star, &[me]), fight);
        // The system ships line up behind the task forces, though they are
        // older ships than some of them.
        for i in 13..31 {
            s.fleets.ships.swap(i, i - 13);
        }
        let mut line = ships_at(&s, star, &[me]);
        assert!(s.fleets.ships[line[0]].task_force.is_none());
        line_up(&s, &mut line);
        let forces: Vec<_> = line.iter().map(|&i| s.fleets.ships[i].task_force).collect();
        let expected = (0..9).map(|t| Some(TaskForceId(t)));
        assert_eq!(forces, expected.chain([None; 18]).collect::<Vec<_>>());
        for i in (13..31).rev() {
            s.fleets.ships.swap(i, i - 13);
        }
        // A ship in reserve alone starts no battle.
        for ship in &mut s.fleets.ships {
            ship.gone = ship.id.0 != 12;
        }
        assert!(!in_reserve(&s, &s.fleets.ships[0]));
        assert!(in_reserve(&s, &s.fleets.ships[12]));
        assert!(find_battles(&s).iter().all(|c| c.star != star));
    }

    /// A gun that reaches anywhere.
    fn long_gun() -> Weapon {
        Weapon {
            accuracy_start: f(20_000),
            accuracy_end: f(30_000),
            damage_start: f(20_000),
            damage_end: f(30_000),
            damage_delta: None,
            ..gun()
        }
    }

    /// So far off that a missile takes two seconds to come within reach
    /// and a fighter three.
    fn far() -> BattleConfig {
        BattleConfig {
            distance: f(STRIKE_RANGE + 6513),
            ..cfg()
        }
    }

    /// Two armed sides start out of range, close in and fight.
    #[test]
    fn the_sides_close_in() {
        let far = |reach: i64| {
            let mut s = ship(0, 3, 400);
            for m in &mut s.mounts {
                m.weapon.accuracy_start = f(1_000);
                m.weapon.accuracy_end = f(reach);
            }
            s
        };
        let grouped = |side: u8, g: u32| CombatShip {
            side,
            group: Some(g),
            ..far(5_100 + 1_700 * i64::from(side))
        };
        let ships = vec![grouped(0, 0), grouped(0, 0), grouped(0, 1), grouped(1, 2)];
        let speeds = [f(1500), f(900), f(1500), f(1500)];
        let ground = lay_out(&ships, &speeds, &[], GameRng::new(5));
        let Ground::Map { map, of, .. } = &ground else {
            panic!("no map");
        };
        assert_eq!(of, &[0, 0, 1, 2]);
        assert!(map.distance(0, 2) > f(1_000) && !map.in_range(0, 2));
        let mut unused = GameRng::new(0);
        let fight = |ground: Ground, ships: Vec<CombatShip>| {
            let mut unused = unused.clone();
            resolve_on(
                ships,
                ground,
                60_000,
                ([None; 2], &Lead::default()),
                [&mut unused, &mut GameRng::new(9)],
                None,
            )
        };
        let r = fight(ground.clone(), ships.clone());
        assert!(r.volleys > 0 && r.winner.is_some(), "{r:?}");
        assert_eq!(r, fight(ground, ships.clone()));
        // Filming it changes nothing, and tells what happened.
        let ground = lay_out(&ships, &speeds, &[], GameRng::new(5));
        let mut film = Film {
            actors: ground.actors(
                &ships,
                |i| Party::Planet(i as u8),
                |i| ActorKind::Planet {
                    owner: EmpireId(0),
                    index: i,
                },
            ),
            ..Film::default()
        };
        let filmed = resolve_on(
            ships.clone(),
            ground,
            60_000,
            ([None; 2], &Lead::default()),
            [&mut unused.clone(), &mut GameRng::new(9)],
            Some(&mut film),
        );
        assert_eq!(r, filmed);
        assert_eq!(film.length, r.ended_at);
        assert_eq!(
            film.frames.len() as i64,
            r.ended_at / crate::film::FRAME + 1
        );
        let pieces: Vec<usize> = film.actors.iter().map(|a| a.piece).collect();
        assert_eq!(pieces, [0, 0, 1, 2]);
        let (first, last) = (&film.frames[0], &film.frames[film.frames.len() - 1]);
        assert!(first.len() == 3 && first[0].at != last[0].at);
        assert!(first.iter().all(|s| s.health == 1000));
        let count = |f: fn(&Happening) -> bool| film.events.iter().filter(|e| f(&e.1)).count();
        let lost = r.ships.iter().filter(|s| !s.alive()).count();
        assert_eq!(count(|e| matches!(e, Happening::Lost { .. })), lost);
        assert!(count(|e| matches!(e, Happening::Shot { .. })) > 0);
        assert!(count(|e| matches!(e, Happening::Hurt { by: 1.., .. })) > 0);
        // With engines that do not run they never meet.
        let ground = lay_out(&ships, &[Fixed::ZERO; 4], &[], GameRng::new(5));
        let r = resolve_on(
            ships,
            ground,
            6_000,
            ([None; 2], &Lead::default()),
            [&mut unused, &mut GameRng::new(9)],
            None,
        );
        assert_eq!((r.volleys, r.winner), (0, None));
    }

    /// A side a person controls holds where it is until it is told
    /// otherwise, fires at what comes in range and does not break off
    /// (`0x5434e0`, `0x544340`).
    #[test]
    fn a_controlled_side_holds_until_told() {
        let grouped = |side: u8, g: u32, hull: i64| {
            let mut s = ship(side, 3, hull);
            for m in &mut s.mounts {
                m.weapon.accuracy_start = f(1_000);
                m.weapon.accuracy_end = f(5_100);
            }
            s.group = Some(g);
            s
        };
        let fight = |hulls: [i64; 2], held: Option<i64>, speeds: [i64; 2], rule: bool| {
            let ships = vec![grouped(0, 0, hulls[0]), grouped(1, 1, hulls[1])];
            let ground = lay_out(&ships, &speeds.map(f), &[], GameRng::new(5));
            let mut film = Film {
                actors: ground.actors(
                    &ships,
                    |i| Party::Planet(i as u8),
                    |i| ActorKind::Planet {
                        owner: EmpireId(0),
                        index: i,
                    },
                ),
                ..Film::default()
            };
            let lead = Lead {
                held: [held, None],
                ..Lead::default()
            };
            let quiet = RetreatRule {
                casus_belli: 0,
                border_policy: 0,
            };
            let r = resolve_on(
                ships,
                ground,
                60_000,
                ([rule.then_some(quiet), None], &lead),
                [&mut GameRng::new(3), &mut GameRng::new(9)],
                Some(&mut film),
            );
            let moved = |p: usize, frames: &[Vec<crate::film::Spot>]| {
                frames.iter().any(|x| x[p].at != frames[0][p].at)
            };
            (moved(0, &film.frames), moved(1, &film.frames), film, r)
        };
        // The enemy cannot come: nobody meets, and nobody moves.
        let (us, them, _, r) = fight([400, 400], Some(0), [1500, 0], false);
        assert_eq!(
            (us, them, r.volleys, r.ended_at > 59_000),
            (false, false, 0, true)
        );
        // It comes: the side fires from where it stands.
        let (us, them, film, r) = fight([800, 400], Some(0), [1500, 1500], false);
        assert!(!us && them && r.winner.is_some(), "{r:?}");
        let ours = |e: &(i64, Happening)| matches!(e.1, Happening::Shot { from: 0, .. });
        assert!(film.events.iter().any(ours));
        // Taken over later, it moves until then and no longer.
        let (us, _, film, _) = fight([400, 400], Some(1_000), [1500, 0], false);
        assert!(us);
        let at = 1_000 / crate::film::FRAME as usize + 1;
        assert!(film.frames[at..].iter().all(|x| x[0] == film.frames[at][0]));
        // Hopelessly outgunned, the computer breaks off; a person's side
        // stays until it is told to go.
        let weak = |held| {
            let mut ships = vec![grouped(0, 0, 100_000)];
            ships.extend((1..9).map(|_| grouped(1, 1, 100_000)));
            let speeds = vec![f(1500); ships.len()];
            let ground = lay_out(&ships, &speeds, &[], GameRng::new(5));
            let lead = Lead {
                held: [held, None],
                ..Lead::default()
            };
            let rule = RetreatRule {
                casus_belli: 0,
                border_policy: 0,
            };
            resolve_on(
                ships,
                ground,
                30_000,
                ([Some(rule), None], &lead),
                [&mut GameRng::new(3), &mut GameRng::new(9)],
                None,
            )
            .ships[0]
                .retreated
        };
        assert_eq!((weak(None), weak(Some(0))), (true, false));
    }

    /// A controlled task force on indirect fire orders keeps its missiles
    /// for what its guns reach, until it is sent after someone.
    #[test]
    fn a_controlled_launcher_waits_for_a_target() {
        let fight = |held: Option<i64>, tasks: Vec<(i64, usize, Task)>| {
            let mut mine = launcher(0, 5, 4_000);
            mine.group = Some(0);
            mine.cover = true;
            let mut foe = ship(1, 0, 4_000);
            foe.group = Some(1);
            let ships = vec![mine, foe];
            let ground = lay_out(&ships, &[f(1500), Fixed::ZERO], &[], GameRng::new(5));
            let lead = Lead {
                held: [held, None],
                tasks,
                ..Lead::default()
            };
            let rngs = [&mut GameRng::new(3), &mut GameRng::new(9)];
            let r = resolve_on(ships, ground, 6_000, ([None; 2], &lead), rngs, None);
            r.ships[0].racks[0].ammo
        };
        assert!(fight(None, Vec::new()) < 5);
        assert_eq!(fight(Some(0), Vec::new()), 5);
        assert!(fight(Some(0), vec![(100, 0, Task::Attack(1))]) < 5);
    }

    /// Whoever leads a side leads its allies' ships as well (`0x5300a0`),
    /// a person's or a computer's.
    #[test]
    fn an_allys_ships_take_orders_too() {
        use crate::battle_orders::Part;
        use crate::diplomacy::{Message, Stance, FULL_ALLIANCE};
        use moo3_core::ShipId;
        let e = EmpireId;
        let policy = crate::diplomacy::TOTAL_WAR_FRONT;
        let mut s = met(true, policy, [30_000, 30_000], None);
        // A third empire at the first's side against the second.
        let (mut third, mut its) = (s.empires[1].clone(), s.fleets.ships[0].clone());
        (third.id, its.id, its.owner) = (e(3), ShipId(2), e(3));
        s.empires.push(third);
        s.fleets.ships.push(its);
        let mut war = s.diplomacy.relations[0].clone();
        war.empires = (e(2), e(3));
        let mut pact = war.clone();
        pact.empires = (e(1), e(3));
        pact.stance = Stance::Treaty;
        pact.treaty = Some(Message::new(FULL_ALLIANCE, e(1), e(3), 3, false));
        s.diplomacy.relations.extend([pact, war]);
        let found = find_battles(&s);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].allies, [vec![e(3)], vec![]]);
        s.fleets.battle_orders.missions = vec![crate::battle_orders::Chosen {
            by: e(1),
            star: StarId(5),
            against: e(2),
            mission: crate::battle_missions::INTERCEPT,
        }];
        // `parts` are who takes part and whether they lead; `told` is who
        // tells which ship to go.
        let frames = |s: &crate::GameState, parts: &[(u32, bool)], told: &[(u32, u32)]| {
            let mut s = s.clone();
            let part = |&(by, control): &(u32, bool)| Part {
                by: e(by),
                star: StarId(5),
                against: e(2),
                control,
                at: 0,
            };
            let order = |&(by, ship): &(u32, u32)| Given {
                by: e(by),
                star: StarId(5),
                against: Some(e(2)),
                at: 1,
                who: Party::Ship(ShipId(ship)),
                order: Order::Move([0, 20_000]),
            };
            s.fleets.battle_orders.parts = parts.iter().map(part).collect();
            s.fleets.battle_orders.given = told.iter().map(order).collect();
            let (records, _) = fight_scheduled_battles(&mut s, &found);
            records[0].film.clone().unwrap().frames
        };
        let none = |s: &_, parts: &[_]| (frames(s, parts, &[]), parts.to_vec());
        let moved = |s: &_, (still, parts): &(_, Vec<_>), told| frames(s, parts, &[told]) != *still;
        // One leads: both ships, but not an enemy's.
        let alone = none(&s, &[(1, true)]);
        assert!(moved(&s, &alone, (1, 0)) && moved(&s, &alone, (1, 2)));
        assert!(!moved(&s, &alone, (1, 1)));
        // Both lead: either tells either, and it comes to the same.
        let both = none(&s, &[(1, true), (3, true)]);
        let told = frames(&s, &both.1, &[(1, 2)]);
        assert!(told != both.0 && told == frames(&s, &both.1, &[(3, 2)]));
        assert!(moved(&s, &both, (3, 0)));
        // One who only watches tells their own while the other leads.
        let watched = none(&s, &[(1, false), (3, true)]);
        assert!(!moved(&s, &watched, (1, 2)) && moved(&s, &watched, (1, 0)));
        assert!(moved(&s, &watched, (3, 0)));
        // As until protocol 113: only its owner's orders count.
        s.past.allies_take_no_orders = true;
        assert!(moved(&s, &both, (3, 2)) && !moved(&s, &both, (1, 2)));
    }

    /// A led side does what it is told, when it is told, and no more.
    #[test]
    fn a_led_side_follows_its_orders() {
        let grouped = |side: u8, g: u32, reach: i64| {
            let mut s = ship(side, 3, 4_000);
            for m in &mut s.mounts {
                m.weapon.accuracy_start = f(1_000);
                m.weapon.accuracy_end = f(reach);
            }
            s.group = Some(g);
            s
        };
        // The enemy has engines that do not run, so only orders matter.
        let ships = vec![
            grouped(0, 0, 5_100),
            grouped(0, 1, 5_100),
            grouped(1, 2, 5_100),
        ];
        let speeds = [f(1500), f(1500), Fixed::ZERO];
        let fight = |tasks: &[(i64, usize, Task)]| {
            let ground = lay_out(&ships, &speeds, &[], GameRng::new(5));
            let party = |i: usize| Party::Planet(i as u8);
            let kind = |i: usize| ActorKind::Planet {
                owner: EmpireId(0),
                index: i,
            };
            let mut film = Film {
                actors: ground.actors(&ships, party, kind),
                ..Film::default()
            };
            let lead = Lead {
                pieces: vec![0, 1],
                tasks: tasks.to_vec(),
                ..Lead::default()
            };
            let r = resolve_on(
                ships.clone(),
                ground,
                12_000,
                ([None; 2], &lead),
                [&mut GameRng::new(0), &mut GameRng::new(9)],
                Some(&mut film),
            );
            (r, film)
        };
        // Without orders the computer fights it.
        let (r, free) = fight(&[]);
        assert!(r.volleys > 0, "{r:?}");
        // So does one only watched, where a task force told to go still
        // goes (`0x4d7550`), and the computer keeps the rest.
        let watched = |tasks: &[(i64, usize, Task)]| {
            let ground = lay_out(&ships, &speeds, &[], GameRng::new(5));
            let lead = Lead {
                pieces: tasks.iter().map(|t| t.1).collect(),
                tasks: tasks.to_vec(),
                ..Lead::default()
            };
            let rngs = [&mut GameRng::new(3), &mut GameRng::new(9)];
            resolve_on(
                ships.clone(),
                ground,
                12_000,
                ([None; 2], &lead),
                rngs,
                None,
            )
        };
        let go = |p| (1_000, p, Task::Retreat);
        let away = |r: &BattleReport| [0, 1, 2].map(|i| r.ships[i].retreated);
        let one = watched(&[go(1)]);
        assert_eq!(away(&one), [false, true, false]);
        assert!(one.volleys > 0, "{one:?}");
        let all = watched(&[go(0), go(1)]);
        assert_eq!(away(&all), [true, true, false]);
        assert_eq!(all.ended_at, 1_000 + RETREAT_DELAY);
        let ends = |film: &Film| {
            let (a, b) = (&film.frames[0], &film.frames[film.frames.len() - 1]);
            [0, 1, 2].map(|p| a[p].at != b[p].at)
        };
        // Halted at once, they stay out of it.
        let (r, held) = fight(&[(1, 0, Task::Halt), (1, 1, Task::Halt)]);
        assert_eq!((r.volleys, r.ended_at), (0, 12_000));
        let (a, b) = (&held.frames[1], &held.frames[held.frames.len() - 1]);
        assert_eq!([a[0].at, a[1].at], [b[0].at, b[1].at]);
        // One told to attack does; the other still stays. Nothing before
        // the order is any different from staying.
        let at = 3_005;
        let (r, film) = fight(&[
            (1, 0, Task::Halt),
            (1, 1, Task::Halt),
            (at, 0, Task::Attack(2)),
        ]);
        assert!(r.volleys > 0, "{r:?}");
        assert_eq!(ends(&film), [true, false, false]);
        let before = (at / crate::film::FRAME) as usize + 1;
        assert_eq!(film.frames[..before], held.frames[..before]);
        assert_ne!(film.frames, free.frames);
        // One told to go is away fifteen seconds later, alone, and hears
        // nothing more.
        let (r, _) = fight(&[
            (1, 0, Task::Halt),
            (1, 1, Task::Halt),
            (1_000, 1, Task::Retreat),
            (1_500, 1, Task::Attack(2)),
        ]);
        let away: Vec<bool> = r.ships.iter().map(|s| s.retreated).collect();
        assert_eq!((away, r.volleys), (vec![false, true, false], 0));
        // When all are away it is over.
        let (r, _) = fight(&[
            (1, 0, Task::Halt),
            (1, 1, Task::Halt),
            (1_000, 1, Task::Retreat),
            (2_000, 0, Task::Retreat),
        ]);
        assert_eq!(r.ended_at, 2_000 + RETREAT_DELAY);
    }

    pub(super) fn launcher(side: u8, ammo: u32, hull: i64) -> CombatShip {
        let mut s = ship(side, 0, hull);
        s.racks.push(RackMount {
            rack: Rack {
                // Reloads in 10 seconds, hits for 25.
                warhead: Weapon {
                    near_damage: f(25),
                    far_damage: f(25),
                    fire_delay: f(10),
                    ..long_gun()
                },
                ammo,
                missile: Defenses::of_craft(f(1), &[Fixed::ZERO; 5]),
            },
            ammo,
            ready_at: 0,
        });
        s
    }

    #[test]
    fn missiles_fly_then_hit() {
        // Launched at 0, the first lands two seconds later.
        let r = resolve(
            vec![launcher(0, 2, 1000), ship(1, 0, 40)],
            far(),
            &mut GameRng::new(1),
        );
        // The first does 25, the second (launched at 1000) finishes it.
        assert_eq!(r.winner, Some(0));
        assert_eq!(r.ended_at, 1200);
        assert_eq!(r.volleys, 2);
        assert_eq!(r.ships[0].racks[0].ammo, 0);
    }

    /// The film has the volleys a piece has left, by its launches alone.
    #[test]
    fn a_films_volleys_go_down_with_the_launches() {
        let ships = vec![launcher(0, 3, 1000), ship(1, 0, 60)];
        let ground = lay_out(&ships, &[f(0), f(0)], &[], GameRng::new(5));
        let mut film = Film {
            actors: ground.actors(
                &ships,
                |i| Party::Planet(i as u8),
                |index| ActorKind::Planet {
                    owner: EmpireId(0),
                    index,
                },
            ),
            ..Film::default()
        };
        let r = resolve_on(
            ships,
            Ground::Flat(f(STRIKE_RANGE + 5_000)),
            60_000,
            ([None; 2], &Lead::default()),
            [&mut GameRng::new(1), &mut GameRng::new(9)],
            Some(&mut film),
        );
        assert_eq!(r.ships[0].racks[0].ammo, 0);
        let of = |piece| film.volleys.iter().filter(move |v| v.1 == piece);
        assert_eq!(of(0).map(|v| v.2).collect::<Vec<_>>(), [3, 2, 1, 0]);
        assert_eq!(of(0).map(|v| v.0).collect::<Vec<_>>(), [0, 0, 1000, 2000]);
        assert_eq!(of(1).collect::<Vec<_>>(), [&(0, 1, 0)]);
    }

    /// What a task force's box says of its guns: as the battle began, and
    /// anew every twenty seconds for one the computer leads, without the
    /// ships it lost. One a person only holds keeps the first figures.
    #[test]
    fn a_film_estimates_again_what_the_computer_leads() {
        let of_side = |held: bool| {
            let mut ships = vec![ship(0, 1, 60), ship(0, 1, 60), ship(1, 0, 60)];
            for s in &mut ships[..2] {
                s.group = Some(7);
            }
            let mut ground = lay_out(&ships, &[f(0); 3], &[], GameRng::new(5));
            if held {
                ground.hold(0);
            }
            let kind = |index| ActorKind::Planet {
                owner: EmpireId(0),
                index,
            };
            let mut film = Film {
                actors: ground.actors(&ships, |i| Party::Planet(i as u8), kind),
                ..Film::default()
            };
            film.estimate(0, 0, ships[..2].iter(), false);
            ships[0].defenses.destroyed = true;
            let full = [f(60); 3];
            ground.film((&ships, &[]), &full, 4_100, &mut film);
            let its = film.estimates.iter().filter(|e| e.piece == 0);
            its.map(|e| (e.at, e.damage)).collect::<Vec<_>>()
        };
        // In a game of 1.3 a rack is in the figure, and it falls to nothing with the last
        // weapon.
        for rightly in [false, true] {
            let mut armed = launcher(0, 1, 60);
            armed.mounts = ship(0, 1, 60).mounts;
            let rack = damage_rate(
                &armed.racks[0].rack.warhead,
                &Shot::at(f(ESTIMATE_DISTANCE)),
            );
            let gun = damage_rate(&gun(), &Shot::at(f(ESTIMATE_DISTANCE)));
            let mut ships = [armed, ship(0, 0, 60)];
            let mut film = Film::default();
            film.estimate(0, 0, ships.iter(), rightly);
            ships[0].defenses.destroyed = true;
            film.estimate(100, 0, ships.iter(), rightly);
            let figures: Vec<_> = film.estimates.iter().map(|e| e.damage).collect();
            let expected = match rightly {
                true => [(gun + rack).round(), 0],
                false => [gun.round(); 2],
            };
            assert_eq!(figures, expected);
        }
        let one = damage_rate(&gun(), &Shot::at(f(ESTIMATE_DISTANCE))).round();
        assert!(one > 0);
        let both = of_side(true);
        assert_eq!(both.len(), 1);
        assert!(both[0].1 > one);
        let led = of_side(false);
        assert_eq!(led, [both[0], (2_000, one), (4_000, one)]);
    }

    /// The film has where each missile went off and what it hit.
    #[test]
    fn missiles_that_land_are_filmed() {
        let mut film = Film::default();
        let r = resolve_on(
            vec![launcher(0, 1, 1000), ship(1, 0, 40)],
            Ground::Flat(f(STRIKE_RANGE + 5_000)),
            60_000,
            ([None; 2], &Lead::default()),
            [&mut GameRng::new(1), &mut GameRng::new(9)],
            Some(&mut film),
        );
        let landed = |e: &&(i64, Happening)| matches!(e.1, Happening::Burst { .. });
        let burst = Happening::Burst {
            from: 0,
            to: 1,
            struck: crate::film::struck::HULL,
        };
        let landed: Vec<_> = film.events.iter().filter(landed).copied().collect();
        assert_eq!(landed.len(), 1);
        assert_eq!(landed[0].1, burst);
        assert!(landed[0].0 < r.ended_at);
    }

    #[test]
    fn a_rack_runs_out() {
        let r = resolve(
            vec![launcher(0, 1, 1000), ship(1, 0, 40)],
            far(),
            &mut GameRng::new(1),
        );
        // Its last missile lands at 200; then the time runs out.
        assert_eq!((r.winner, r.volleys), (None, 1));
        assert!(r.ended_at > 200);
        assert_eq!(r.ships[1].defenses.hull, f(15));
    }

    #[test]
    fn fighters_fly_in_and_fight() {
        let mut carrier = ship(0, 0, 1000);
        carrier.bays.push(BayMount {
            bay: Bay {
                weapon: long_gun(),
                fighter: Defenses::of_craft(f(15), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        });
        // The fighter is there after three seconds and fires each second
        // for 10: 35 hull takes four shots, at 300, 400, 500 and 600.
        let r = resolve(vec![carrier, ship(1, 0, 35)], far(), &mut GameRng::new(1));
        assert_eq!(r.winner, Some(0));
        assert_eq!(r.ended_at, 600);
        assert_eq!(r.ships.len(), 3);
        assert!(r.ships[2].fighter && r.ships[2].alive());
    }

    #[test]
    fn fighters_can_be_shot_down() {
        let mut carrier = ship(0, 0, 1000);
        carrier.bays.push(BayMount {
            bay: Bay {
                weapon: Weapon {
                    max_accuracy: Fixed::ZERO,
                    ..gun()
                },
                fighter: Defenses::of_craft(f(15), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        });
        let r = resolve(
            vec![carrier, ship(1, 1, 1000)],
            BattleConfig {
                time_limit: 1000,
                ..cfg()
            },
            &mut GameRng::new(1),
        );
        // The defender's first shot finds only the carrier. The next two,
        // a second apart, go at the fighter before the carrier, and then
        // it is the carrier's turn again.
        let lost = r.ships.iter().filter(|s| s.fighter && !s.alive()).count();
        assert_eq!(lost, 1, "{:?}", r.ships);
        assert_eq!(r.ships[0].defenses.hull, f(1000 - 9 * 10));
    }

    /// A ship turns its guns on missiles in flight before anything else,
    /// and its shots must get through a missile's own armor and shield.
    #[test]
    fn missiles_can_be_shot_down() {
        let mut defender = ship(1, 0, 40);
        defender.mounts.push(Mount {
            weapon: long_gun(),
            ready_at: 0,
        });
        let hulls = |r: &BattleReport| [0, 1].map(|i| r.ships[i].defenses.hull);
        let cfg = BattleConfig {
            time_limit: 250,
            ..far()
        };
        // Shots at 0, 100 and 200. The second brings the missile down.
        let pair = vec![launcher(0, 1, 1000), defender];
        let r = resolve(pair.clone(), cfg, &mut GameRng::new(1));
        assert_eq!(hulls(&r), [f(980), f(40)]);
        assert_eq!(r.volleys, 3);
        // Two missiles: the second shot and the third, just before it
        // goes off, bring down one each.
        let mut two = pair.clone();
        two[0].racks[0].rack.warhead.shots = 2;
        let r = resolve(two, cfg, &mut GameRng::new(1));
        assert_eq!(hulls(&r), [f(990), f(40)]);
        // Three: one gets through and hits for 25.
        let mut three = pair.clone();
        three[0].racks[0].rack.warhead.shots = 3;
        let r = resolve(three, cfg, &mut GameRng::new(1));
        assert_eq!(hulls(&r), [f(990), f(15)]);
        // One behind a shield that stops everything gets through.
        let mut tough = pair;
        tough[0].racks[0].rack.missile =
            Defenses::of_craft(f(1), &[f(0), f(0), Fixed::ONE, f(500), f(0)]);
        let r = resolve(tough, cfg, &mut GameRng::new(1));
        assert_eq!(hulls(&r), [f(990), f(15)]);
    }

    /// Missiles sent at a task force hit only its ships while it has any.
    #[test]
    fn missiles_keep_to_the_task_force_they_were_sent_at() {
        for seed in 0..20 {
            let grouped = |g: u32| CombatShip {
                group: Some(g),
                ..ship(1, 0, 1000)
            };
            let mut rack = launcher(0, 1, 1000);
            rack.racks[0].rack.warhead.shots = 8;
            let ships = vec![rack, grouped(0), grouped(0), grouped(1), grouped(1)];
            let r = resolve(ships, far(), &mut GameRng::new(seed));
            let hit = |i: usize| r.ships[i].defenses.hull < f(1000);
            assert_ne!(hit(1) || hit(2), hit(3) || hit(4));
        }
    }

    /// A missile whose target is gone flies on at the nearest enemy from
    /// there and goes off when it gets to it, not at once (5.11).
    #[test]
    fn a_missile_whose_target_is_gone_flies_on() {
        let mut gone = ship(1, 0, 1000);
        gone.group = Some(0);
        gone.defenses.destroyed = true;
        let mut ships = vec![launcher(0, 1, 1000), gone, ship(1, 0, 1000)];
        let ground = Ground::Flat(f(STRIKE_RANGE + 3257));
        let m = Missile {
            side: 0,
            from: (None, 0),
            launcher: 0,
            launched_at: 0,
            arrive_at: 400,
            way: f(5000),
            reach: f(STRIKE_RANGE),
            aim: 1,
            foe: None,
            warhead: ships[0].racks[0].rack.warhead,
            defenses: ships[0].racks[0].rack.missile,
        };
        let roll = Roll::new(&ships);
        let marks = Marks::of(&ships, &[], &roll, &m, &ground);
        let Burst::After(next) = explode(
            &mut ships,
            &mut [],
            (&roll, &marks),
            &m,
            &ground,
            400,
            &mut GameRng::new(1),
        ) else {
            panic!("the missile went off at once");
        };
        assert_eq!(next.aim, 2);
        assert_eq!(next.launched_at, 400);
        assert_eq!(next.arrive_at, 400 + flight_time(f(3257), MISSILE_SPEED));
        assert!(next.arrive_at > 400);
        assert_eq!(ships[2].defenses.hull, f(1000));
        // With nothing left to go after it is lost.
        ships[2].defenses.destroyed = true;
        assert!(matches!(
            explode(
                &mut ships,
                &mut [],
                (&roll, &marks),
                &m,
                &ground,
                400,
                &mut GameRng::new(1)
            ),
            Burst::Lost
        ));
    }

    /// Planets never keep a battle on (5.11): once a side has only
    /// planets left, the other side wins at its next look, about five
    /// seconds in, whatever the planets could still do.
    #[test]
    fn a_side_with_only_planets_loses_at_the_next_look() {
        let planet = CombatShip {
            planet: true,
            ..ship(1, 1, 1000)
        };
        for seed in 0..20 {
            let r = resolve_with_retreats(
                vec![ship(0, 1, 1000), planet.clone()],
                BattleConfig {
                    distance: f(5000),
                    ..cfg()
                },
                [None; 2],
                &mut GameRng::new(seed),
                &mut GameRng::new(1),
            );
            assert_eq!(r.winner, Some(0));
            assert!((320..=680).contains(&r.ended_at), "{}", r.ended_at);
            assert!(r.ships.iter().all(CombatShip::alive));
        }
        // Ships on both sides fight on to the limit.
        let r = resolve(
            vec![ship(0, 1, 50), ship(1, 1, 50)],
            BattleConfig {
                distance: f(5000),
                ..cfg()
            },
            &mut GameRng::new(1),
        );
        assert_eq!((r.winner, r.ended_at), (None, 10_000));
    }

    #[test]
    fn no_fighting_with_one_side() {
        let r = resolve(
            vec![ship(0, 1, 5), ship(0, 1, 5)],
            cfg(),
            &mut GameRng::new(1),
        );
        assert_eq!((r.winner, r.volleys), (Some(0), 0));
    }
}
