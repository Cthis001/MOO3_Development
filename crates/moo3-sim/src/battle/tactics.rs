//! How a battle's task forces, orbitals and planets choose what to fire at,
//! and when (`tSCAI_*`; docs/reverse-engineering/combat-and-columns.md, "How
//! the computer's fleets fight").
//!
//! Each has a shooter of its own at anything in range, and a task force
//! another at the enemy it was sent after. Every shot a shooter's time
//! comes, all the weapons of the task force that are ready go off at ships
//! of its one target.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x54e730: The moments a shooter fires, and at what.
// - 0x54a850: What to fire at when anything in range will do.
// - 0x54aa60: The nearest enemy, a task force before an orbital before a planet.
// - 0x54b7d0: The target kept while it can be fired at.
// - 0x54fa20: An orbital's way around its planet.
// - 0x552740: Whether a side sees an enemy, looked at anew every ten seconds.
// - 0x5523d0: The chance of seeing it.
// - 0x545550: Who is after whom, listed anew every five seconds.
// - 0x54dfd0: How many enemies are after whoever opens fire.

use moo3_core::{Fixed, GameRng};

use super::attack::Groups;
use super::wings::{self, Mark, Wing, Wings};
use super::{
    closing, pick, strike, CombatShip, Ground, Missile, Mount, Roll, Target, DEFENSE_RANGE,
    ESTIMATE_DISTANCE, LOOK_AGAIN,
};
use crate::battle_map::{
    circle, jittered, length, longest_range, Cover, Map, Point, CIRCLE, PLANET_SIZE, STEP,
};
use crate::battle_orders::{Party, Task};
use crate::combat::{
    damage_rate, flight_time, next_fire, Shot, BAY_RELAUNCH, FIGHTER_SPEED, STRIKE_RANGE,
};
use crate::film::{Actor, ActorKind, Film, Flight, Happening, Source, Tally};

/// What sets the moments a task force's weapons fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Firing {
    /// The original's: every [`SHOT_EVERY`] or so, whatever is ready.
    Ticks,
    /// Each weapon as soon as it has recharged, in a game of version 1.3
    /// (`GameState::firing`, docs/plans/fire-at-recharge-1.3.md).
    Recharge,
}

/// Hundredths of a second between a shooter's shots (`0x54de80`, 1.5).
pub const SHOT_EVERY: i64 = 150;
/// Between two choices of a target among anything in range: when somebody
/// plays the battle, and when nobody does (`0x54b9a0`, 1.0 and 5.0).
const LOOK_PLAYED: i64 = 100;
const LOOK_UNPLAYED: i64 = 500;
/// Between an orbital's looks at where it is (5.0), how near the next place
/// on its circle counts as there, and how many places that has.
const CIRCLE_EVERY: i64 = 500;
const THERE: i64 = 100;
const PLACES: i64 = 25;
/// Between a side's looks at whether it sees an enemy (`0x5522b0`, 10.0).
const DETECT_EVERY: i64 = 1000;
/// Between a side's lists of who is after whom (`0x545550`, 5.0).
const LIST_EVERY: i64 = 500;
/// How near fighters fly to what they are after (`0x90d8c0`'s goal, 300).
const FIGHTER_HOLD: i64 = 300;
/// The chance in a hundred of seeing it from [`DEFENSE_RANGE`], and what is
/// added for every 500 nearer (`0x90d8cc`).
const DETECT: i64 = 75;
const DETECT_NEARER: [i64; 16] = [1, 2, 3, 4, 7, 10, 13, 16, 19, 23, 27, 31, 35, 40, 45, 50];

/// The chance in ten thousand that something so far off is seen (`0x5523d0`).
/// `weight` is what the looker's sensors and the target's ECM or cloak make together,
/// and shares out [`DETECT`]. In the original it is always 1: a part's first modifier
/// is never counted (`0x520260`), and those have theirs first.
fn detection(far: Fixed, weight: Fixed) -> i64 {
    let near = Fixed::from_int(DEFENSE_RANGE);
    let certain = Fixed::from_int(10_000);
    let share = Fixed::from_int(DETECT * 100).checked_div(weight);
    let base = share.filter(|_| weight > Fixed::ZERO).unwrap_or(certain);
    let base = base.min(certain).trunc();
    if far < near {
        let step = (near - far).trunc() / 500;
        base + DETECT_NEARER[step.clamp(0, 15) as usize] * 100
    } else {
        base - (far - near).trunc() / 500 * 100
    }
}

/// What a piece of the map is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Force,
    Orbital,
    Planet,
}

/// Missiles that fly together: their side, launcher and time.
type Volley = (u8, (Option<u32>, usize), i64);

/// What a shooter fires at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Aim {
    /// The ships of a piece of the map.
    Piece(usize),
    Missiles(Volley),
    /// The fighters launched from a piece at a time.
    Fighters(usize, i64),
}

#[derive(Debug, Clone, Copy)]
struct Shooter {
    aim: Option<Aim>,
    next: i64,
}

impl Shooter {
    const IDLE: Self = Self { aim: None, next: 0 };
}

/// An orbital's circle.
#[derive(Debug, Clone, Copy)]
struct Orbit {
    centre: Point,
    place: i64,
    next: i64,
}

#[derive(Debug, Clone)]
struct Post {
    kind: Kind,
    /// When it next looks for anything in range.
    look: i64,
    /// It has yet to take its first look since the battle began or its last
    /// order. That one finds nothing, and only starts its shooter
    /// (`0x54a850`, `0x54b710`).
    fresh: bool,
    /// When that shooter would next fire, while it has had no target.
    idles: Option<i64>,
    anything: Shooter,
    /// At the enemy it is after.
    attack: Shooter,
    /// Its orders leave it only missiles and fighters to fire at besides
    /// the enemy it is after (`+0x5c` or `+0x5a` 0: Move and Attack).
    holds_fire: bool,
    /// Its missiles and fighters go for anything at any distance (`+0x5a`):
    /// not those of the indirect fire and carrier missions, which have a
    /// target of their own.
    far: bool,
    orbit: Option<Orbit>,
    /// On its way out of the battle, and fires no more (`0x544c90` ends its
    /// shooting orders).
    leaves: bool,
    /// Whether it has ever had a ship or planet that fights: a moon has not.
    owned: bool,
    sight: Sight,
}

/// Whether the enemy sees something, and when it next looks.
#[derive(Debug, Clone, Copy)]
struct Sight {
    seen: bool,
    next: i64,
}

impl Sight {
    /// Of something nobody ever looks for.
    const PLAIN: Self = Self {
        seen: true,
        next: i64::MAX,
    };
}

/// Where a launched fighter came from, what it is to hit, and since when.
#[derive(Debug, Clone, Copy)]
struct Sortie {
    from: usize,
    to: usize,
    since: i64,
    /// Sent at these missiles or fighters, on their way to piece `to`.
    foe: Option<Aim>,
}

/// The fighters that left a piece at one time, and what they are after.
type FighterVolley = (usize, i64, Aim);

/// Who a side's task forces, planets and fighters are after, as it last
/// listed them.
#[derive(Debug, Clone, Default)]
struct After {
    /// When it lists them next.
    next: i64,
    /// Who is after what: a piece, or the fighters that left one at a time.
    list: Vec<(Aim, Aim)>,
}

impl After {
    /// A side's list as a battle begins. Its first comes at once, or never:
    /// the original draws the first wait's jitter from the wrong field
    /// (`0x544a91` reads `+0x4c`, another timer's, for `+0x68`), and where
    /// that one is a tenth or more below nothing the bound wraps round to
    /// some four thousand million, so half the time it waits for years.
    fn new(ai: &mut GameRng) -> Self {
        let down = ai.range_i64(0, 2) == 0;
        let wraps = ai.range_i64(0, 17) > 1 && down;
        let later = ai.range_i64(0, 2) != 0;
        Self {
            next: if wraps && later { i64::MAX } else { 0 },
            list: Vec::new(),
        }
    }
}

/// A battle fought as the original's computer does.
#[derive(Debug, Clone)]
pub struct Tactics {
    firing: Firing,
    look_every: i64,
    posts: Vec<Post>,
    /// Missiles and fighters are sent at incoming ones too, and not only at
    /// task forces, orbitals and planets as until network protocol 58.
    at_incoming: bool,
    /// As until network protocol 64 ([`Tactics::before_wings`]).
    before_wings: bool,
    /// As until network protocol 69 ([`Tactics::before_volleys`]).
    before_volleys: bool,
    /// As until network protocol 72 ([`Tactics::before_reaches`]).
    before_reaches: bool,
    /// As until network protocol 138 ([`Tactics::covers_before_looks`]).
    covers_before_looks: bool,
    /// As until network protocol 76 ([`Tactics::stops_when_decided`]).
    stops_when_decided: bool,
    /// As until network protocol 115 ([`Tactics::retreats_by_ships`]).
    retreats_by_ships: bool,
    /// As in a game of 1.3 ([`Tactics::weigh_rightly`]).
    weighs_rightly: bool,
    /// As until network protocol 85 ([`Tactics::takes_fighters_away`]).
    takes_fighters_away: bool,
    /// The side whose moons keep a lookout too ([`Tactics::moons_look`]).
    moons: Option<u8>,
    /// What the fighters that fire at this moment can hit: the piece they
    /// are from, when they were launched and what they are after.
    volley: (i64, Vec<(FighterVolley, Vec<Target>)>),
    /// The fighters that found nobody at this moment, and the piece they make for.
    blind: (i64, Vec<(FighterVolley, usize)>),
    /// By side, once the battle has begun.
    after: Option<[After; 2]>,
    /// As until network protocol 65 ([`Tactics::fires_at_first_look`]).
    at_first_look: bool,
    /// When the fighters that left a piece at a time next fire, those that
    /// are ready and near enough.
    ticks: std::collections::BTreeMap<(usize, i64), i64>,
    /// Where the fighters are, in a battle somebody plays or watches. In any
    /// other, and as until network protocol 71, they fly straight at what they
    /// are after ([`to_go`]).
    wings: Option<Wings>,
    /// How task forces share out their targets and the places around them.
    /// `None` as until network protocol 79: each keeps the first place it was
    /// given.
    pub(super) groups: Option<Groups>,
    /// By the fighter's place in the ships.
    sorties: std::collections::BTreeMap<usize, Sortie>,
    /// Enemies can be out of sight. Only in a battle somebody plays or
    /// watches: in any other the original sees everything (`0x552740`).
    detects: bool,
    /// Whether the missiles and fighters under way are seen.
    launched: std::collections::BTreeMap<Aim, Sight>,
}

/// An orbital in a battle: its place in the ships, its planet's, and how far
/// round that it starts.
pub type Station = (usize, Point, i64);

/// The most orbitals of a planet that fight (`0x523300`).
pub const MOST_ORBITALS: usize = 3;

/// Where a planet's `n`th orbital of `of` starts around it.
pub fn station(n: usize, of: usize) -> i64 {
    n as i64 * CIRCLE / of.clamp(1, MOST_ORBITALS) as i64
}

/// The orbit point nearest `at`, and the one after it, where it goes first
/// (`0x54f720`).
fn first_place(centre: Point, at: Point) -> i64 {
    let off = |i: i64| {
        let p = circle(centre, i * CIRCLE / PLACES);
        (p[0] - at[0]).pow(2) + (p[1] - at[1]).pow(2)
    };
    after((0..PLACES).min_by_key(|&i| off(i)).unwrap_or(0))
}

fn after(place: i64) -> i64 {
    if place + 1 >= PLACES {
        0
    } else {
        place + 1
    }
}

impl Tactics {
    /// For the `ships` as `map` has them. `played` when somebody watches or
    /// leads the battle.
    pub(super) fn new(
        ships: &[CombatShip],
        (map, of): (&mut Map, &[usize]),
        stations: &[Station],
        firing: Firing,
        played: bool,
    ) -> Self {
        let at = Shot::at(Fixed::from_int(ESTIMATE_DISTANCE));
        let mut posts = Vec::with_capacity(map.pieces.len());
        for p in 0..map.pieces.len() {
            let crew = || ships.iter().zip(of).filter(|(_, &q)| q == p).map(|x| x.0);
            let station = stations.iter().find(|s| of[s.0] == p);
            let piece = &mut map.pieces[p];
            let kind = match station {
                Some(_) => Kind::Orbital,
                None if piece.planet => Kind::Planet,
                None => Kind::Force,
            };
            let mission = crew().any(|s| s.cover);
            // One that could do no damage hides with those on indirect fire
            // and carrier missions (`0x5430d0`).
            let harmless = !crew()
                .flat_map(|s| &s.mounts)
                .any(|m| damage_rate(&m.weapon, &at) > Fixed::ZERO);
            if kind == Kind::Force && harmless {
                piece.cover = piece.cover.or(Some(Cover::default()));
            }
            piece.circles = kind == Kind::Orbital;
            posts.push(Post {
                kind,
                look: 0,
                fresh: true,
                idles: None,
                anything: Shooter::IDLE,
                attack: Shooter::IDLE,
                holds_fire: false,
                far: !mission,
                orbit: station.map(|&(_, centre, _)| Orbit {
                    centre,
                    place: first_place(centre, piece.place()),
                    next: 0,
                }),
                leaves: false,
                owned: crew().next().is_some(),
                sight: Sight::PLAIN,
            });
        }
        Self {
            firing,
            look_every: if played { LOOK_PLAYED } else { LOOK_UNPLAYED },
            posts,
            at_incoming: true,
            before_wings: false,
            before_volleys: false,
            before_reaches: false,
            covers_before_looks: false,
            stops_when_decided: false,
            retreats_by_ships: false,
            weighs_rightly: false,
            takes_fighters_away: false,
            moons: None,
            volley: (0, Vec::new()),
            blind: (0, Vec::new()),
            after: None,
            at_first_look: false,
            ticks: Default::default(),
            wings: None,
            groups: None,
            sorties: Default::default(),
            detects: false,
            launched: Default::default(),
        }
    }

    /// Enemies are seen or not from now on, with dice from `ai`.
    /// Each is looked at as soon as it is there: the first look is due ten
    /// seconds into the game's own clock, long past when a battle starts.
    pub(super) fn detect(&mut self, ai: &mut GameRng) {
        self.detects = true;
        for post in self.posts.iter_mut().filter(|p| p.kind != Kind::Planet) {
            post.sight.next = match self.before_reaches {
                true => jittered(DETECT_EVERY, ai),
                false => 0,
            };
        }
    }

    /// The moons look out for `side`, which has their planet, and what a side
    /// has launched looks for the enemy's missiles and fighters too
    /// (`0x5523d0` asks everything on the side's list, on which `0x46b480`
    /// puts the moons).
    pub(super) fn moons_look(&mut self, side: u8) {
        self.moons = Some(side);
    }

    /// Fighters fly round these planets and moons from now on, and the
    /// computer's turn to whoever is nearest.
    pub(super) fn round(&mut self, bodies: Vec<(Point, i64)>, rng: GameRng) {
        self.wings = Some(Wings::new(bodies, rng));
    }

    /// Ways of one cell are that cell twice, and forces block where they are
    /// themselves ([`Wings::leftovers`]).
    pub(super) fn ways_without_leftovers(&mut self) {
        if let Some(wings) = &mut self.wings {
            wings.leftovers = false;
        }
    }

    /// Bring `map` to `t`, and the fighters with it.
    pub(super) fn fly(
        &mut self,
        (ships, flying): (&[CombatShip], &[Missile]),
        (map, of): (&mut Map, &[usize]),
        t: i64,
    ) {
        if map.has_ways() {
            map.still_here(&alive(ships, of, map.pieces.len()));
        }
        let Some(mut wings) = self.wings.take() else {
            map.advance(t);
            return;
        };
        let live = |(&k, s): (&usize, &Sortie)| ships[k].present().then_some((s.from, s.since));
        let about: std::collections::BTreeSet<_> = self.sorties.iter().filter_map(live).collect();
        wings.all.retain(|key, _| about.contains(key));
        let alive = alive(ships, of, map.pieces.len());
        while map.now() + STEP <= t {
            let now = map.now() + STEP;
            map.advance(now);
            wings.trail(map);
            if about.is_empty() {
                continue;
            }
            let forces: Vec<Point> = (map.pieces.iter().zip(&alive).zip(&wings.ships))
                .filter(|((p, &here), _)| here && !p.planet)
                .map(|((p, _), ships)| match wings.leftovers {
                    true => ships.map(Fixed::floor),
                    false => p.place(),
                })
                .collect();
            for key in &about {
                let Some(mut wing) = wings.all.remove(key) else {
                    continue;
                };
                if wing.looks(now, &mut wings.rng) {
                    match self.look(&wing, *key, (ships, flying), (map, of, &alive), &wings) {
                        Some(mark) => wing.chase(mark),
                        None => wing.wander(&mut wings.rng),
                    }
                }
                let field = wings::Field {
                    bodies: &wings.bodies,
                    forces: &forces,
                    leftovers: wings.leftovers,
                };
                wing.step(&field, &mut wings.last, now, &mut wings.rng);
                wings.all.insert(*key, wing);
            }
        }
        self.wings = Some(wings);
    }

    /// What a wing is after from now on (`0x552040`), or nothing when nobody
    /// is in sight. The computer's turns to the nearest piece it sees
    /// (`0x551a00`); a person's does when what it was after is gone or out of
    /// sight. Only with no piece in sight does either go for missiles or
    /// fighters.
    fn look(
        &mut self,
        wing: &Wing,
        key: wings::Key,
        (ships, flying): (&[CombatShip], &[Missile]),
        (map, of, alive): (&Map, &[usize], &[bool]),
        wings: &Wings,
    ) -> Option<Mark> {
        let its = |s: &&mut Sortie| (s.from, s.since) == key;
        let now = *self.sorties.values_mut().find(its)?;
        let home = &map.pieces[key.0];
        let after = Aim::Piece(now.to);
        let keeps = home.held && now.foe.is_none() && alive[now.to] && self.sees(after);
        let pieces = (0..alive.len())
            .filter(|&q| alive[q] && map.pieces[q].side != home.side && self.sees_piece(q));
        let nearest = pieces.min_by_key(|&q| (wings::off(map, wing.at, q), q));
        let (to, foe) = match nearest {
            _ if keeps => (now.to, None),
            Some(q) => (q, None),
            None => {
                let missiles = flying.iter().filter(|m| m.side != home.side);
                let missiles = missiles.filter(|m| !m.defenses.destroyed).map(|m| {
                    let to = of[m.aim];
                    let left = closing(
                        m.way,
                        crate::combat::MISSILE_SPEED,
                        m.launched_at,
                        m.reach,
                        map.now(),
                    );
                    let far = left + wings::off(map, wing.at, to);
                    (far, Aim::Missiles(volley(m)), to)
                });
                let theirs = self
                    .sorties
                    .iter()
                    .filter(|&(&k, s)| ships[k].present() && map.pieces[s.from].side != home.side);
                let theirs = theirs.filter_map(|(_, s)| {
                    let w = wings.all.get(&(s.from, s.since))?;
                    let far = length([w.at[0] - wing.at[0], w.at[1] - wing.at[1]]);
                    Some((far, Aim::Fighters(s.from, s.since), s.to))
                });
                let seen = missiles.chain(theirs).filter(|x| self.sees(x.1));
                let (_, aim, to) = seen.min()?;
                (to, Some(aim))
            }
        };
        for s in self.sorties.values_mut().filter(its) {
            (s.to, s.foe) = (to, foe);
        }
        Some(match foe {
            Some(Aim::Fighters(from, at)) => match wings.all.get(&(from, at)) {
                Some(w) => wings::mark_of(w),
                None => wings::mark(map, to),
            },
            _ => wings::mark(map, to),
        })
    }

    /// Where the wing of sortie `s` is, when they have places.
    fn place(&self, s: &Sortie) -> Option<[Fixed; 2]> {
        Some(self.wings.as_ref()?.all.get(&(s.from, s.since))?.at)
    }

    /// How far the fighters of sortie `s` are from the middle of piece `p`.
    fn off_piece(&self, map: &Map, s: &Sortie, p: usize, t: i64) -> Fixed {
        match self.place(s) {
            Some(at) => wings::off(map, at, p),
            None => to_go(map, s, t, self.hold()) + map.distance(p, s.to),
        }
    }

    /// Where the fighters that left a piece at a time are and the way they
    /// face, and whether they are near what they are after.
    pub(super) fn wings<'a>(
        &'a self,
        map: &'a Map,
    ) -> impl Iterator<Item = (wings::Key, Point, i64, bool)> + 'a {
        let all = self.wings.iter().flat_map(|w| &w.all);
        all.map(|(&key, w)| {
            let to = self.sorties.values().find(|s| (s.from, s.since) == key);
            let near = to.is_some_and(|s| wings::off(map, w.at, s.to) <= FIGHTER_SPEED);
            (
                key,
                w.at.map(Fixed::floor),
                w.heading.rem_euclid(CIRCLE),
                near,
            )
        })
    }

    /// Whether the enemy of piece `p` sees it.
    pub(super) fn sees_piece(&self, p: usize) -> bool {
        self.posts[p].sight.seen
    }

    /// Whether `aim`'s enemy sees it.
    fn sees(&self, aim: Aim) -> bool {
        match aim {
            Aim::Piece(q) => self.sees_piece(q),
            _ => self.launched.get(&aim).map_or(true, |s| s.seen),
        }
    }

    /// As until network protocol 58, when missiles and fighters were never
    /// sent at incoming ones.
    pub(super) fn spare_incoming(&mut self) {
        self.at_incoming = false;
    }

    /// As until network protocol 64: fighters fought the missiles or
    /// fighters they were sent at before they went for anything else, each
    /// fired from [`STRIKE_RANGE`] as soon as it had recharged, and the battle
    /// ended with a side's last ship or planet.
    pub(super) fn before_wings(&mut self) {
        self.before_wings = true;
    }

    /// As until network protocol 69: every shot, missile and fighter picks
    /// among what the ones before it in the same volley have left, and how
    /// many are after whoever fires makes no difference.
    pub(super) fn before_volleys(&mut self) {
        self.before_volleys = true;
    }

    /// As until network protocol 72: every gun of a task force fired as soon as
    /// its longest one reached, nobody turned to missiles or fighters further
    /// off than [`DEFENSE_RANGE`], and enemies stayed in sight for the first
    /// ten seconds or so.
    pub(super) fn before_reaches(&mut self) {
        self.before_reaches = true;
    }

    /// As until network protocol 138: both sides' task forces on cover orders
    /// chose what to aim at before anybody had looked who is in sight, and
    /// took task forces before planets.
    pub(super) fn covers_before_looks(&mut self) {
        self.covers_before_looks = true;
    }

    /// How those on cover orders choose: whether planets come last, and
    /// whether the sides take turns ([`act`]).
    pub(super) fn covers(&self) -> (bool, bool) {
        let before = self.covers_before_looks;
        (before, self.detects && !before)
    }

    /// As until network protocol 76: a battle was over the moment it was
    /// decided or its time was up.
    pub(super) fn stops_when_decided(&mut self) {
        self.stops_when_decided = true;
    }

    /// As until network protocol 115: a side first decided whether to break
    /// off five seconds in, and did not count the fighters in flight.
    pub(super) fn retreats_by_ships(&mut self) {
        self.retreats_by_ships = true;
    }

    /// Whether a side decides about breaking off from the start on, and
    /// counts the fighters in flight.
    pub(super) fn retreats_by_all(&self) -> bool {
        !self.retreats_by_ships
    }

    /// As in a game of 1.3: the damage a fleet is estimated to do has its missile racks and
    /// fighter bays in it ([`super::damage_of`]), and falls to nothing with its last weapon.
    pub(super) fn weigh_rightly(&mut self) {
        self.weighs_rightly = true;
    }

    pub(super) fn weighs_rightly(&self) -> bool {
        self.weighs_rightly
    }

    /// Whether a battle goes on for [`super::CLOSING`] once it is decided.
    pub(super) fn goes_on(&self) -> bool {
        self.ends_by_looks() && !self.stops_when_decided
    }

    /// As until network protocol 85: the fighters a task force had out left the
    /// battle with it.
    pub(super) fn takes_fighters_away(&mut self) {
        self.takes_fighters_away = true;
    }

    /// Whether the fighters a task force has out leave with it. In the original
    /// only the task force is marked away (`0x53e660`).
    pub(super) fn fighters_leave(&self) -> bool {
        self.takes_fighters_away
    }

    /// Whether a volley's targets are all picked before any of it lands
    /// (`0x46f660`, then `0x470a30`).
    pub(super) fn picks_at_once(&self) -> bool {
        !self.before_volleys
    }

    /// Both sides list who is after whom, when it is time to (`0x545550`):
    /// a task force is after the enemy it was sent at, or failing that the
    /// one it picked.
    fn list_after(
        &mut self,
        ships: &[CombatShip],
        (map, of): (&Map, &[usize]),
        t: i64,
        ai: &mut GameRng,
    ) {
        if self.before_volleys {
            return;
        }
        let mut after = match self.after.take() {
            Some(x) => x,
            None => [After::new(ai), After::new(ai)],
        };
        for (side, x) in after.iter_mut().enumerate() {
            if x.next > t {
                continue;
            }
            x.next = t + jittered(LIST_EVERY, ai);
            let posts = self.posts.iter().enumerate();
            let posts = posts.filter(|(p, _)| usize::from(map.pieces[*p].side) == side);
            x.list = posts
                .filter_map(|(p, post)| {
                    Some((Aim::Piece(p), post.attack.aim.or(post.anything.aim)?))
                })
                .collect();
            for (&k, s) in &self.sorties {
                let who = Aim::Fighters(of[k], ships[k].launched_at);
                let listed = x.list.iter().any(|l| l.0 == who);
                if usize::from(ships[k].side) == side && ships[k].present() && !listed {
                    x.list.push((who, s.foe.unwrap_or(Aim::Piece(s.to))));
                }
            }
        }
        self.after = Some(after);
    }

    /// How many enemies are after `who` of `side`, by their last list: those
    /// in range of it, or with `launches` all of them (`0x54dfd0`). The
    /// range is let off a planet's size when what `who` fires at is a planet,
    /// not when `who` is one, as in the original.
    fn pursuers(
        &self,
        (ships, map, of): (&[CombatShip], &Map, &[usize]),
        (side, who): (u8, Aim),
        (at_planet, launches): (bool, bool),
        t: i64,
    ) -> i64 {
        let Some(after) = &self.after else {
            // As if by one, which changes nothing.
            return 1;
        };
        // The piece it is or is making for, how far off that it still is,
        // and how far it fires.
        let place = |a: Aim| match a {
            Aim::Piece(p) => Some((p, Fixed::ZERO, Fixed::from_int(map.pieces[p].range))),
            Aim::Fighters(from, at) => {
                let mut all = self.sorties.iter();
                let (&k, s) = all.find(|(&k, _)| of[k] == from && ships[k].launched_at == at)?;
                let left = to_go(map, s, t, self.hold());
                Some((s.to, left, self.fires_from(ships, k)))
            }
            Aim::Missiles(_) => None,
        };
        let let_off = Fixed::from_int(if at_planet { PLANET_SIZE } else { 0 });
        // Where they are, for those that fly round things.
        let spot = |a: Aim| match a {
            Aim::Piece(p) => Some(map.pieces[p].exactly()),
            Aim::Fighters(from, at) => Some(self.wings.as_ref()?.all.get(&(from, at))?.at),
            Aim::Missiles(_) => None,
        };
        let near = |foe: Aim| {
            let (Some((p, a, _)), Some((q, b, range))) = (place(who), place(foe)) else {
                return false;
            };
            if self.wings.is_some() {
                let (Some(x), Some(y)) = (spot(who), spot(foe)) else {
                    return false;
                };
                return length([x[0] - y[0], x[1] - y[1]]) <= range + let_off;
            }
            // What flies at `who` is only as far off as it has left to go.
            let far = match (foe, who) {
                (Aim::Fighters(..), Aim::Piece(_)) => map.apart(p, q) + b,
                (Aim::Piece(_), Aim::Fighters(..)) => map.apart(p, q) + a,
                _ => map.apart(p, q) + a.max(b),
            };
            far <= range + let_off
        };
        let list = &after[usize::from(1 - side)].list;
        let on_it = list.iter().filter(|x| x.1 == who);
        on_it.filter(|x| launches || near(x.0)).count() as i64
    }

    /// How a fighter fires at something `at` off: as [`Tactics::pursuers`]
    /// of those it was launched with have it.
    pub(super) fn fighters_shot(
        &self,
        (ships, map, of): (&[CombatShip], &Map, &[usize]),
        i: usize,
        (at, to): (Fixed, Target),
        t: i64,
    ) -> Shot {
        let who = Aim::Fighters(of[i], ships[i].launched_at);
        let at_planet = matches!(to, Target::Ship(k) if ships[k].planet);
        let after = self.pursuers(
            (ships, map, of),
            (ships[i].side, who),
            (at_planet, false),
            t,
        );
        Shot {
            mode: Fixed::from_int(after),
            ..Shot::at(at)
        }
    }

    /// What the first of `who` to fire at `t` could fire at, which is what they all can. None
    /// when this is the first.
    fn fired_at(&self, who: FighterVolley, t: i64) -> Option<Vec<Target>> {
        if self.before_volleys || self.volley.0 != t {
            return None;
        }
        let mut all = self.volley.1.iter();
        all.find(|v| v.0 == who).map(|v| v.1.clone())
    }

    /// The first of `who` to fire at `t` can fire at `now` ([`Tactics::fired_at`]).
    fn volley(&mut self, who: FighterVolley, t: i64, now: Vec<Target>) -> Vec<Target> {
        if !self.before_volleys {
            if self.volley.0 != t {
                self.volley = (t, Vec::new());
            }
            self.volley.1.push((who, now.clone()));
        }
        now
    }

    /// Fighter `who` making for piece `to` finds nobody at `t`. What it saw stays so for the
    /// others of its wing until somebody fires.
    fn finds_nobody(&mut self, who: FighterVolley, to: usize, t: i64) {
        if self.blind.0 != t {
            self.blind = (t, Vec::new());
        }
        self.blind.1.push((who, to));
    }

    /// Somebody has fired, so those who found nobody look again.
    pub(super) fn fired(&mut self) {
        self.blind.1.clear();
    }

    /// As until network protocol 65, when everyone picked something to fire
    /// at and fired from the first moment, and at once after an order.
    pub(super) fn fires_at_first_look(&mut self) {
        self.at_first_look = true;
    }

    /// Whether a battle goes on until a side looks at who is left.
    pub(super) fn ends_by_looks(&self) -> bool {
        !self.before_wings
    }

    /// How near fighters fly to their target.
    fn hold(&self) -> Fixed {
        Fixed::from_int(match self.before_wings {
            true => STRIKE_RANGE,
            false => FIGHTER_HOLD,
        })
    }

    /// From how far a fighter fires: as far as its gun does any damage
    /// (`0x551890`).
    fn fires_from(&self, ships: &[CombatShip], i: usize) -> Fixed {
        Fixed::from_int(match self.before_wings {
            true => STRIKE_RANGE,
            false => longest_range(ships[i].mounts.iter().map(|m| &m.weapon)),
        })
    }

    /// How far fighter `i` is at `t` from the piece it is after.
    pub(super) fn fighter_off(&self, map: &Map, i: usize, t: i64) -> Option<Fixed> {
        let s = self.sorties.get(&i).filter(|_| !self.before_wings)?;
        let Some(at) = self.place(s) else {
            return Some(to_go(map, s, t, self.hold()));
        };
        let other = match s.foe {
            Some(Aim::Fighters(from, at)) => self.wings.as_ref()?.all.get(&(from, at)),
            _ => None,
        };
        let far = match other {
            Some(w) => length([w.at[0] - at[0], w.at[1] - at[1]]),
            None if map.pieces[s.to].planet => {
                wings::off(map, at, s.to) - Fixed::from_int(PLANET_SIZE)
            }
            None => wings::off(map, at, s.to),
        };
        Some(far.max(self.hold()))
    }

    /// The enemy piece `side` sees nearest to piece `from` (`0x551a00`,
    /// `0x550ad0`).
    fn nearest(&self, map: &Map, alive: &[bool], side: u8, from: usize) -> Option<usize> {
        (0..alive.len())
            .filter(|&q| alive[q] && map.pieces[q].side != side && self.sees_piece(q))
            .min_by_key(|&q| (map.distance(from, q), q))
    }

    /// What is left of the missiles or fighters `aim` stands for, or of a
    /// piece.
    pub(super) fn marks(
        &self,
        ships: &[CombatShip],
        flying: &[Missile],
        of: &[usize],
        aim: Aim,
    ) -> Vec<Target> {
        match aim {
            Aim::Piece(q) => (0..ships.len())
                .filter(|&k| of[k] == q && ships[k].present() && !ships[k].fighter)
                .map(Target::Ship)
                .collect(),
            Aim::Missiles(key) => (0..flying.len())
                .filter(|&k| {
                    let m = &flying[k];
                    (m.side, m.from, m.launched_at) == key && !m.defenses.destroyed
                })
                .map(Target::Missile)
                .collect(),
            Aim::Fighters(from, at) => (self.sorties.keys().copied())
                .filter(|&k| of[k] == from && ships[k].launched_at == at && ships[k].present())
                .map(Target::Ship)
                .collect(),
        }
    }

    pub(super) fn is_force(&self, p: usize) -> bool {
        self.posts[p].kind == Kind::Force
    }

    /// The enemies a task force can be sent after, in order: the task
    /// forces, then the orbitals and the armed planets too; with no task
    /// force, only the orbitals while there are any (`0x5438c0`).
    pub(super) fn targets(&self, map: &Map, alive: &[bool], side: u8) -> Vec<usize> {
        let of = |kind: Kind| {
            (0..alive.len()).filter(move |&p| {
                alive[p] && map.pieces[p].side != side && self.posts[p].kind == kind
            })
        };
        let mut out: Vec<usize> = of(Kind::Force).collect();
        let forces = !out.is_empty();
        out.extend(of(Kind::Orbital));
        if forces || out.is_empty() {
            out.extend(of(Kind::Planet));
        }
        out
    }

    /// Piece `p` has an order from a person, or has lost what it was after
    /// (`None`) and fires at anything again.
    pub(super) fn told(&mut self, p: usize, task: Option<Task>, now: i64) {
        let post = &mut self.posts[p];
        post.holds_fire = match task {
            Some(Task::Move(_)) => post.kind != Kind::Planet,
            Some(Task::Attack(_)) => post.kind == Kind::Force && post.far,
            _ => false,
        };
        post.anything.aim = None;
        post.look = now;
        post.fresh = true;
        post.idles = None;
        if task == Some(Task::Retreat) {
            self.leaves(p);
        }
    }

    /// Piece `p` gets out of the battle.
    pub(super) fn leaves(&mut self, p: usize) {
        self.posts[p].leaves = true;
    }

    /// When something next chooses a target or moves on, and when a shooter
    /// with a target next fires.
    pub(super) fn next(&self) -> (i64, i64) {
        let looks = self.posts.iter().map(|p| p.look);
        let circles = self.posts.iter().filter_map(|p| p.orbit).map(|o| o.next);
        let sights = self.posts.iter().map(|p| p.sight);
        let sights = sights.chain(self.launched.values().copied());
        let circles = circles.chain(sights.map(|s| s.next));
        let shooters = self.posts.iter().flat_map(|p| [p.anything, p.attack]);
        let shots = shooters.filter(|s| s.aim.is_some()).map(|s| s.next);
        (
            looks.chain(circles).min().unwrap_or(i64::MAX),
            shots.min().unwrap_or(i64::MAX),
        )
    }
}

/// How far a fighter still is from what it was sent at.
fn to_go(map: &Map, s: &Sortie, t: i64, hold: Fixed) -> Fixed {
    let way = map.distance(s.from, s.to);
    closing(way, FIGHTER_SPEED, s.since, hold, t)
}

/// The battle as the shooters see it at one moment.
struct Field<'a> {
    ships: &'a [CombatShip],
    flying: &'a [Missile],
    map: &'a Map,
    of: &'a [usize],
    alive: &'a [bool],
    tactics: &'a Tactics,
    t: i64,
}

impl Field<'_> {
    /// How far a missile is from piece `p`, at most.
    fn missile(&self, p: usize, m: &Missile) -> Fixed {
        let left = closing(
            m.way,
            crate::combat::MISSILE_SPEED,
            m.launched_at,
            m.reach,
            self.t,
        );
        left + self.map.distance(p, self.of[m.aim])
    }

    fn fighter(&self, p: usize, k: usize) -> Fixed {
        self.tactics
            .sorties
            .get(&k)
            .map_or(Fixed::from_int(i64::MAX >> 20), |s| {
                self.tactics.off_piece(self.map, s, p, self.t)
            })
    }

    /// The missiles or fighters that are too near for comfort, those launched
    /// first before others. Who has missiles or fighters to send turns to them
    /// however far off they are (`0x54b230`).
    fn incoming(&self, p: usize) -> Option<Aim> {
        let side = self.map.pieces[p].side;
        let near = match self.sends(p) && !self.tactics.before_reaches {
            true => Fixed::from_int(i64::MAX >> 20),
            false => Fixed::from_int(DEFENSE_RANGE),
        };
        let missile = self.flying.iter().find(|m| {
            m.side != side
                && !m.defenses.destroyed
                && m.launched_at < self.t
                && self.tactics.sees(Aim::Missiles(volley(m)))
                && self.missile(p, m) <= near
        });
        if let Some(m) = missile {
            return Some(Aim::Missiles(volley(m)));
        }
        self.tactics
            .sorties
            .keys()
            .find(|&&k| {
                let s = &self.ships[k];
                s.side != side
                    && s.present()
                    && s.launched_at < self.t
                    && (self.tactics).sees(Aim::Fighters(self.of[k], s.launched_at))
                    && self.fighter(p, k) <= near
            })
            .map(|&k| Aim::Fighters(self.of[k], self.ships[k].launched_at))
    }

    /// The enemy missiles or fighters `side` sees nearest to piece `p`, the
    /// piece they are making for and how far off they are.
    fn nearest_launched(&self, p: usize, side: u8) -> Option<(usize, Aim, Fixed)> {
        let missiles = self.flying.iter().filter(|m| m.side != side);
        let missiles = missiles
            .filter(|m| !m.defenses.destroyed && self.tactics.sees(Aim::Missiles(volley(m))))
            .map(|m| (self.of[m.aim], Aim::Missiles(volley(m)), self.missile(p, m)));
        let fighters = self.tactics.sorties.iter().filter(|&(&k, _)| {
            let s = &self.ships[k];
            let aim = Aim::Fighters(self.of[k], s.launched_at);
            s.side != side && s.present() && self.tactics.sees(aim)
        });
        let fighters = fighters.map(|(&k, s)| {
            let aim = Aim::Fighters(self.of[k], self.ships[k].launched_at);
            (s.to, aim, self.fighter(p, k))
        });
        missiles
            .chain(fighters)
            .min_by_key(|&(_, aim, far)| (far, aim))
    }

    /// Whether piece `p` can fire at piece `q` when anything will do. Here
    /// a planet is as far as its middle (`0x54b890`).
    fn open(&self, p: usize, q: usize) -> bool {
        let range = Fixed::from_int(self.map.pieces[p].range);
        self.map.apart(p, q) <= range && self.map.clear(p, q)
    }

    /// Whether piece `p` has missiles or fighters to send.
    fn loaded(&self, p: usize) -> bool {
        self.ships.iter().zip(self.of).any(|(s, &q)| {
            q == p
                && s.present()
                && !s.fighter
                && (s.racks.iter().any(|r| r.ammo > 0)
                    || s.bays.iter().any(|b| b.ready_at <= self.t))
        })
    }

    /// Whether piece `p` sends them at anything, at any distance.
    fn sends(&self, p: usize) -> bool {
        self.tactics.posts[p].far && self.loaded(p)
    }

    /// Whether the guns of piece `p` still reach the missiles or fighters it
    /// fired at last. It stays with them then (`0x54b7d0`).
    fn holds_on(&self, p: usize, aim: Aim) -> bool {
        let far = match aim {
            Aim::Piece(_) => return false,
            Aim::Missiles(key) => {
                let mut all = self.flying.iter();
                let m = all.find(|m| volley(m) == key && !m.defenses.destroyed);
                m.map(|m| self.missile(p, m))
            }
            Aim::Fighters(from, at) => {
                let mut all = self.tactics.sorties.keys().copied();
                let k = all.find(|&k| self.is_of(k, from, at));
                k.map(|k| self.fighter(p, k))
            }
        };
        far.is_some_and(|far| far <= Fixed::from_int(self.map.pieces[p].range))
    }

    /// What piece `p` fires at when anything will do.
    fn choose(&self, p: usize) -> Option<Aim> {
        let post = &self.tactics.posts[p];
        let before = self.tactics.before_reaches;
        if self.map.pieces[p].range > 0 || (!before && self.sends(p)) {
            if let Some(aim) = self.incoming(p) {
                return Some(aim);
            }
        }
        if let Some(aim) = post.anything.aim.filter(|_| !before) {
            if self.holds_on(p, aim) {
                return Some(aim);
            }
        }
        if post.holds_fire {
            return None;
        }
        if let Some(Aim::Piece(q)) = post.anything.aim {
            if self.alive[q] && self.open(p, q) {
                return Some(Aim::Piece(q));
            }
        }
        let far = self.sends(p);
        [Kind::Force, Kind::Orbital, Kind::Planet]
            .into_iter()
            .find_map(|kind| {
                (0..self.alive.len())
                    .filter(|&q| {
                        self.alive[q]
                            && self.map.pieces[q].side != self.map.pieces[p].side
                            && self.tactics.posts[q].kind == kind
                            && self.tactics.sees_piece(q)
                            && (far || self.open(p, q))
                    })
                    .min_by_key(|&q| (self.map.apart(p, q), q))
            })
            .map(Aim::Piece)
    }

    /// Whether the enemy of `aim` sees it now (`0x5523d0`): each of the
    /// enemy's pieces has a try, gone or not, its planet's moons too, and so
    /// has each of its missiles and fighters under way. A task force looks with its
    /// best sensor and is seen by its best ECM or cloak, of the ships still there.
    fn detected(&self, aim: Aim, ai: &mut GameRng) -> bool {
        let far = |p: usize| match aim {
            Aim::Piece(q) => Some(self.map.apart(p, q)),
            Aim::Missiles(key) => {
                let mut all = self.flying.iter();
                let m = all.find(|m| volley(m) == key && !m.defenses.destroyed);
                m.map(|m| self.missile(p, m))
            }
            Aim::Fighters(from, at) => {
                let mut all = self.tactics.sorties.keys().copied();
                let k = all.find(|&k| self.is_of(k, from, at));
                k.map(|k| self.fighter(p, k))
            }
        };
        let side = match aim {
            Aim::Piece(q) => self.map.pieces[q].side,
            Aim::Missiles(key) => key.0,
            Aim::Fighters(from, _) => self.map.pieces[from].side,
        };
        let posts = self.tactics.posts.iter().enumerate();
        let pieces = posts.filter(|(p, x)| match x.owned {
            true => self.map.pieces[*p].side != side,
            false => self.tactics.moons.is_some_and(|its| its != side),
        });
        let crew = |p: usize| {
            let its = self.ships.iter().zip(self.of).filter(move |x| *x.1 == p);
            its.map(|x| x.0).filter(|s| s.present())
        };
        let looks = |p: usize| crew(p).fold(Fixed::ONE, |best, s| best.min(s.looks));
        let hides = match aim {
            Aim::Piece(q) => crew(q).fold(Fixed::ONE, |best, s| best.max(s.hides)),
            _ => Fixed::ONE,
        };
        // How far off each looker is, and what it looks with.
        let mut offs: Vec<(Fixed, Fixed)> = pieces
            .filter_map(|(p, _)| Some((far(p)?, looks(p))))
            .collect();
        let plain = |far| (far, Fixed::ONE);
        if let Aim::Piece(q) = aim {
            let missiles = self.flying.iter().filter(|m| m.side != side);
            let missiles = missiles.filter(|m| !m.defenses.destroyed);
            offs.extend(missiles.map(|m| plain(self.missile(q, m))));
            let fighters = self.tactics.sorties.keys().copied();
            let fighters =
                fighters.filter(|&k| self.ships[k].side != side && self.ships[k].present());
            offs.extend(fighters.map(|k| plain(self.fighter(q, k))));
        } else if self.tactics.moons.is_some() {
            offs.extend(self.launched_off(aim, side).into_iter().map(plain));
        }
        offs.into_iter()
            .any(|(d, looks)| ai.range_i64(0, 10_000) <= detection(d, looks * hides))
    }

    /// How far the missiles and fighters `aim` stands for, launched by `side`,
    /// are from each group of the enemy's. A missile has no place of its own,
    /// so it is as far off as what is left of its way and on from there.
    fn launched_off(&self, aim: Aim, side: u8) -> Vec<Fixed> {
        // Where it is, and how far off that it still may be.
        type Spot = ([Fixed; 2], Fixed);
        let missile = |m: &Missile| -> Spot {
            let to = self.of[m.aim];
            (self.map.pieces[to].exactly(), self.missile(to, m))
        };
        let wing = |k: usize| -> Option<Spot> {
            let s = self.tactics.sorties.get(&k)?;
            Some(match self.tactics.place(s) {
                Some(at) => (at, Fixed::ZERO),
                None => (self.map.pieces[s.to].exactly(), self.fighter(s.to, k)),
            })
        };
        let mut groups: std::collections::BTreeMap<Aim, (u8, Spot)> = Default::default();
        for m in self.flying.iter().filter(|m| !m.defenses.destroyed) {
            let key = Aim::Missiles(volley(m));
            groups.entry(key).or_insert_with(|| (m.side, missile(m)));
        }
        for &k in self.tactics.sorties.keys() {
            let s = &self.ships[k];
            if let Some(spot) = wing(k).filter(|_| s.present()) {
                let key = Aim::Fighters(self.of[k], s.launched_at);
                groups.entry(key).or_insert((s.side, spot));
            }
        }
        let Some(&(_, (at, left))) = groups.get(&aim) else {
            return Vec::new();
        };
        let others = groups.values().filter(|x| x.0 != side).map(|x| x.1);
        others
            .map(|(p, more)| length([p[0] - at[0], p[1] - at[1]]) + left + more)
            .collect()
    }

    /// Whether ship `k` is a fighter still about that left piece `from` at
    /// `at`.
    fn is_of(&self, k: usize, from: usize, at: i64) -> bool {
        let s = &self.ships[k];
        self.of[k] == from && s.launched_at == at && s.present()
    }
}

/// The missiles `m` flies with.
fn volley(m: &Missile) -> Volley {
    (m.side, m.from, m.launched_at)
}

/// The looks at whether something of `sides` is seen by its enemy that are due
/// at `t` (`0x552740`).
fn look_out(
    sides: std::ops::Range<u8>,
    (ships, flying): (&[CombatShip], &[Missile]),
    (map, of): (&Map, &[usize]),
    (tactics, alive): (&mut Tactics, &[bool]),
    t: i64,
    ai: &mut GameRng,
    mut film: Option<&mut Film>,
) {
    if !tactics.detects {
        return;
    }
    // What has been launched since the last time, and what is gone.
    let mut about: Vec<Aim> = (flying.iter().filter(|m| !m.defenses.destroyed))
        .map(|m| Aim::Missiles(volley(m)))
        .collect();
    let fighters = tactics.sorties.keys().filter(|&&k| ships[k].present());
    about.extend(fighters.map(|&k| Aim::Fighters(of[k], ships[k].launched_at)));
    // Those of a volley or wing mostly stand together, which leaves little to sort.
    about.dedup();
    about.sort_unstable();
    about.dedup();
    tactics
        .launched
        .retain(|aim, _| about.binary_search(aim).is_ok());
    let its = |aim: &Aim| {
        sides.contains(&match *aim {
            Aim::Piece(p) | Aim::Fighters(p, _) => map.pieces[p].side,
            Aim::Missiles(key) => key.0,
        })
    };
    about.retain(its);
    for &aim in &about {
        tactics.launched.entry(aim).or_insert_with(|| Sight {
            seen: true,
            next: match tactics.before_reaches {
                true => jittered(DETECT_EVERY, ai).max(t),
                false => t,
            },
        });
    }
    let pieces = (0..alive.len()).map(Aim::Piece).filter(its);
    for aim in pieces.chain(about) {
        if let Aim::Piece(p) = aim {
            if !alive[p] {
                tactics.posts[p].sight.next = i64::MAX;
                continue;
            }
        }
        let sight = match aim {
            Aim::Piece(p) => tactics.posts[p].sight,
            _ => tactics.launched[&aim],
        };
        if sight.next > t {
            continue;
        }
        let next = t + jittered(DETECT_EVERY, ai);
        let field = Field {
            ships,
            flying,
            map,
            of,
            alive,
            tactics,
            t,
        };
        let seen = field.detected(aim, ai);
        let from = match aim {
            Aim::Piece(_) => None,
            Aim::Missiles(key) => {
                let m = flying.iter().find(|m| volley(m) == key);
                m.map(|m| (true, of[m.launcher], key.2))
            }
            Aim::Fighters(from, at) => Some((false, from, at)),
        };
        if let (Some(film), Some(from), true) = (film.as_deref_mut(), from, seen != sight.seen) {
            film.sight(from, t, seen);
        }
        let now = Sight { seen, next };
        match aim {
            Aim::Piece(p) => tactics.posts[p].sight = now,
            _ => {
                tactics.launched.insert(aim, now);
            }
        }
    }
}

/// Which pieces still have a ship or planet in the fight.
fn alive(ships: &[CombatShip], of: &[usize], n: usize) -> Vec<bool> {
    let mut out = vec![false; n];
    for (s, &p) in ships.iter().zip(of) {
        out[p] |= s.present() && !s.fighter;
    }
    out
}

/// Everything that is due at `t`: orbitals move on, targets are chosen and
/// shooters fire. How many volleys there were. Fighters launched are added
/// to `ships` and `roll`.
pub(super) fn act(
    ships: &mut Vec<CombatShip>,
    flying: &mut Vec<Missile>,
    ground: &mut Ground,
    roll: &mut Roll,
    t: i64,
    [ai, rng]: [&mut GameRng; 2],
    mut film: Option<&mut Film>,
) -> u32 {
    let Ground::Map {
        map,
        of,
        tactics: Some(tactics),
        rng: ways,
        ..
    } = ground
    else {
        return 0;
    };
    tactics.fired();
    let alive = alive(ships, of, map.pieces.len());
    // The sides take turns (`0x46caa0`): one gives its orders, then it is
    // looked at which of its own are in sight, then it fires (`0x545710`). So
    // the first side chooses and fires by what of the second's was in sight
    // before, and the second by what of the first's is now.
    let (by_kind, turns) = tactics.covers();
    look_out(
        if turns { 0..1 } else { 0..2 },
        (ships, flying),
        (map, of),
        (tactics, &alive),
        t,
        ai,
        film.as_deref_mut(),
    );
    if turns {
        let seen = |q: usize| tactics.sees_piece(q);
        super::cover((&mut *map, &alive), 1..2, by_kind, seen, ways, t);
    }
    for (p, &here) in alive.iter().enumerate() {
        if !here || tactics.posts[p].leaves {
            let post = &mut tactics.posts[p];
            post.look = i64::MAX;
            post.anything.aim = None;
            post.attack.aim = None;
            post.orbit = None;
            continue;
        }
        if let Some(o) = tactics.posts[p].orbit.as_mut().filter(|o| o.next <= t) {
            let spot = |o: &Orbit| circle(o.centre, o.place * CIRCLE / PLACES);
            let (at, to) = (map.pieces[p].place(), spot(o));
            if (at[0] - to[0]).pow(2) + (at[1] - to[1]).pow(2) <= THERE * THERE {
                o.place = after(o.place);
            }
            o.next = t + jittered(CIRCLE_EVERY, ai);
            map.pieces[p].go(spot(o), false);
        }
        // Its shooter at the enemy it is after starts at once.
        let piece = &map.pieces[p];
        let enemy = piece.after.map(|a| a.0);
        let enemy = enemy.or(piece.cover.and_then(|c| c.aim).filter(|_| !piece.led));
        let aim = enemy.filter(|&e| alive[e]).map(Aim::Piece);
        let post = &mut tactics.posts[p];
        if post.attack.aim != aim {
            post.attack = Shooter { aim, next: t };
        }
        if post.look <= t && post.fresh && !tactics.at_first_look {
            post.fresh = false;
            post.look = t + jittered(tactics.look_every, ai);
            // At recharge the first target is fired at as soon as it is found.
            post.idles = match tactics.firing {
                Firing::Ticks => Some(t + jittered(SHOT_EVERY, ai)),
                Firing::Recharge => None,
            };
        } else if post.look <= t {
            let field = Field {
                ships,
                flying,
                map,
                of,
                alive: &alive,
                tactics,
                t,
            };
            let aim = field.choose(p);
            let every = jittered(tactics.look_every, ai);
            let post = &mut tactics.posts[p];
            post.look = t + every;
            // A new shooter fires at once; one with a new target keeps its
            // time, and so does the first one, which had none.
            if post.anything.aim.is_none() {
                post.anything.next = t;
            }
            if let Some(mut next) = post.idles.filter(|_| aim.is_some()) {
                while next < t {
                    next += jittered(SHOT_EVERY, ai);
                }
                post.anything.next = next;
                post.idles = None;
            }
            post.anything.aim = aim;
        }
    }
    tactics.list_after(ships, (map, of), t, ai);
    // All who fire now do, even those lost to another's fire meanwhile.
    let mut due: Vec<(usize, bool, Aim, Vec<usize>)> = Vec::new();
    for (p, post) in tactics.posts.iter().enumerate() {
        for (attack, s) in [(true, post.attack), (false, post.anything)] {
            if let Some(aim) = s.aim.filter(|_| s.next <= t) {
                let crew = roll.living.iter().copied();
                let crew = crew.filter(|&i| of[i] == p && !ships[i].fighter && ships[i].present());
                due.push((p, attack, aim, crew.collect()));
            }
        }
    }
    let mut volleys = 0;
    for (p, attack, aim, crew) in due {
        // Who can be hit, how far off, and whether guns reach.
        let (mut marks, far, open) = {
            let field = Field {
                ships,
                flying,
                map,
                of,
                alive: &alive,
                tactics,
                t,
            };
            let range = Fixed::from_int(map.pieces[p].range);
            let marks = tactics.marks(ships, flying, of, aim);
            let (far, open) = match (aim, marks.first()) {
                (Aim::Piece(q), _) => {
                    let open = map.in_range(p, q) && map.clear(p, q);
                    (map.distance(p, q), open)
                }
                (_, Some(&Target::Missile(k))) => {
                    let far = field.missile(p, &flying[k]);
                    (far, far <= range)
                }
                (_, Some(&Target::Ship(k))) => {
                    let far = field.fighter(p, k);
                    (far, far <= range)
                }
                (_, None) => (Fixed::ZERO, true),
            };
            (marks, far, open)
        };
        let gone = marks.is_empty();
        // Nobody fires at what they do not see, though their time goes on
        // (`0x54e8f5`).
        if !tactics.sees(aim) {
            marks.clear();
        }
        // What a task force picks for itself is fired at as if nobody were
        // after it, however many are (`0x54e6e1`).
        let own_pick = !attack && tactics.posts[p].kind == Kind::Force;
        let at_planet = matches!(aim, Aim::Piece(q) if map.pieces[q].planet);
        let who = (map.pieces[p].side, Aim::Piece(p));
        let [on_guns, on_launches] = [false, true].map(|launches| {
            let idle = !launches && !open;
            if idle || (own_pick && !tactics.before_volleys) {
                return Fixed::ZERO;
            }
            let field = (&ships[..], &*map, &of[..]);
            Fixed::from_int(tactics.pursuers(field, who, (at_planet, launches), t))
        });
        let shot = Shot {
            mode: on_guns,
            ..Shot::at(far)
        };
        let mut tally = Tally::default();
        if open {
            'guns: for &i in &crew {
                // The hull's own answer for a shot, which the original never asks
                // for (`0x53f7f9`): see docs/plans/sensors-cloaks-1.3.md.
                let shot = Shot {
                    distance: far * ships[i].looks,
                    ..shot
                };
                for m in 0..ships[i].mounts.len() {
                    let Mount { weapon, ready_at } = ships[i].mounts[m];
                    // One that cannot hit so far off is not ready, whatever its
                    // task force's longest reaches (`0x53f8c2`, which does not
                    // double the range where a hit would).
                    let reaches = Fixed::from_int(far.trunc()) <= weapon.accuracy_end;
                    if ready_at > t || !(reaches || tactics.before_reaches) {
                        continue;
                    }
                    let n = marks.len() as i64;
                    if n == 0 {
                        break 'guns;
                    }
                    let k = rng.range_i64(0, n) as usize;
                    let target = marks[k];
                    let hit = strike(ships, flying, target, &weapon, shot, t, rng);
                    ships[i].mounts[m].ready_at = next_fire(t, &weapon).max(t + 1);
                    volleys += 1;
                    let lost = match target {
                        Target::Ship(k) => !ships[k].alive(),
                        Target::Missile(k) => flying[k].defenses.destroyed,
                    };
                    if lost && tactics.before_volleys {
                        marks.remove(k);
                    }
                    if let Some(film) = film.as_deref_mut() {
                        let by = (i, Source::Guns);
                        super::note_shot(film, &mut tally, t, by, (ships, target), &weapon, &hit);
                    }
                }
            }
        }
        if let Some(film) = film.as_deref_mut() {
            tally.show(film, t);
        }
        // Missiles and fighters go however far it is, and at missiles and
        // fighters too (`0x54e730`).
        let foe = match aim {
            Aim::Piece(_) => None,
            _ => Some(aim),
        };
        if foe.is_none() || tactics.at_incoming {
            let to_piece = match aim {
                Aim::Piece(q) => q,
                // They meet near by.
                _ => p,
            };
            // Fighters turn from incoming ones to the nearest piece at once
            // (`0x552040`), and so do the missiles of a side the computer
            // leads (`0x551380`).
            let turns = foe.is_some() && !tactics.before_wings;
            let turned = turns
                .then(|| tactics.nearest(map, &alive, map.pieces[p].side, p))
                .flatten();
            let sent_on = turned.filter(|_| !map.pieces[p].held).and_then(|q| {
                let mut there = (0..ships.len()).filter(|&k| of[k] == q);
                let k = there.find(|&k| ships[k].present() && !ships[k].fighter);
                k.map(|k| (k, map.distance(p, q)))
            });
            for &i in &crew {
                let there: Vec<usize> = marks
                    .iter()
                    .filter_map(|m| match *m {
                        Target::Ship(k) => ships[k].present().then_some(k),
                        Target::Missile(k) => (!flying[k].defenses.destroyed).then_some(i),
                    })
                    .collect();
                if there.is_empty() {
                    break;
                }
                for r in 0..ships[i].racks.len() {
                    let rm = ships[i].racks[r];
                    if rm.ready_at > t || rm.ammo == 0 {
                        continue;
                    }
                    let Some(to) = pick(&there, rng) else {
                        continue;
                    };
                    let (at, foe, far) = match sent_on {
                        Some((k, far)) => (k, None, far),
                        None if foe.is_some() => (i, foe, far),
                        None => (to, None, far),
                    };
                    ships[i].racks[r].ammo -= 1;
                    ships[i].racks[r].ready_at = next_fire(t, &rm.rack.warhead).max(t + 1);
                    if let Some(film) = film.as_deref_mut() {
                        film.racks(t, [p], ships);
                    }
                    // Every missile flies, and is shot down, by itself
                    // (`0x5404a0` case 8).
                    let mut one = rm.rack;
                    let missiles = std::mem::replace(&mut one.warhead.shots, 1);
                    one.warhead = one.warhead.launched(on_launches);
                    let mut lands = t;
                    for _ in 0..missiles {
                        lands = super::send(ships, flying, i, &one, far, (at, foe), t);
                    }
                    // Those sent at missiles have nothing in the film to
                    // fly to.
                    let to = if sent_on.is_some() { at } else { to };
                    if let Some(film) = film.as_deref_mut().filter(|_| to != i) {
                        film.note(t, Happening::Missiles { from: i, to, lands });
                    }
                }
                for b in 0..ships[i].bays.len() {
                    let bm = ships[i].bays[b];
                    if bm.ready_at > t {
                        continue;
                    }
                    ships[i].bays[b].ready_at = t + BAY_RELAUNCH;
                    let (to, foe, far) = match turned {
                        Some(q) => (q, None, map.distance(p, q)),
                        None => (to_piece, foe, far),
                    };
                    let (side, group) = (ships[i].side, ships[i].group);
                    let first = ships[i].launches_first(b);
                    ships.push(CombatShip::launched(side, group, &bm.bay, t, 0));
                    let new = ships.len() - 1;
                    let way = far - tactics.fires_from(ships, new);
                    let flight = match &mut tactics.wings {
                        // They fire once they are near enough ([`quarry`]).
                        Some(wings) => {
                            wings.launch(map, p, t);
                            1
                        }
                        None => flight_time(way.max(Fixed::ZERO), FIGHTER_SPEED),
                    };
                    for m in &mut ships[new].mounts {
                        m.ready_at = t + flight;
                    }
                    roll.add(ships, new);
                    of.push(p);
                    let sortie = Sortie {
                        from: p,
                        to,
                        since: t,
                        foe,
                    };
                    tactics.sorties.insert(new, sortie);
                    if let Some(film) = film.as_deref_mut() {
                        film.flights.push(Flight {
                            who: new,
                            since: t,
                            to,
                        });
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
        }
        let next = match tactics.firing {
            Firing::Ticks => t + jittered(SHOT_EVERY, ai),
            Firing::Recharge => {
                let here = crew.iter().map(|&i| &ships[i]).filter(|s| s.present());
                let asks = here.flat_map(CombatShip::ready).map(|at| again(at, t));
                asks.min().unwrap_or(t + SHOT_EVERY)
            }
        };
        let post = &mut tactics.posts[p];
        let shooter = if attack {
            &mut post.attack
        } else {
            &mut post.anything
        };
        shooter.next = next;
        // With its target gone it waits for the next one to be chosen.
        if gone && !attack {
            shooter.aim = None;
        }
    }
    if turns {
        look_out(
            1..2,
            (ships, flying),
            (map, of),
            (tactics, &alive),
            t,
            ai,
            film,
        );
    }
    volleys
}

/// When a weapon ready at `at` is next asked at recharge: then, and where it was ready at
/// `t` already and could not fire, a little later.
fn again(at: i64, t: i64) -> i64 {
    if at > t {
        at
    } else {
        t + LOOK_AGAIN
    }
}

/// What fighter `i` can fire at now. When what it was sent at is gone or
/// out of sight it turns to the nearest enemy from there, a flight of so
/// long: a task force, orbital or planet, and only when it sees none of
/// those a missile or fighter (`0x551a00`). Those launched together fire
/// together, every [`SHOT_EVERY`] or so once they are near enough, or with
/// [`Firing::Recharge`] each as soon as its weapon has recharged.
pub(super) fn quarry(
    ships: &[CombatShip],
    flying: &[Missile],
    ground: &mut Ground,
    i: usize,
    t: i64,
    ai: &mut GameRng,
    film: Option<&mut Film>,
) -> Result<Vec<Target>, i64> {
    let Ground::Map {
        map,
        of,
        tactics: Some(tactics),
        ..
    } = ground
    else {
        return Err(LOOK_AGAIN);
    };
    let Some(&sortie) = tactics.sorties.get(&i) else {
        return Err(LOOK_AGAIN);
    };
    let aim = sortie.foe.unwrap_or(Aim::Piece(sortie.to));
    if !tactics.before_wings && tactics.firing == Firing::Ticks {
        let launched = ships[i].launched_at;
        let tick = tactics.ticks.entry((of[i], launched)).or_insert(launched);
        while *tick < t {
            *tick += jittered(SHOT_EVERY, ai);
        }
        if *tick > t {
            return Err(*tick - t);
        }
    }
    let who = (of[i], ships[i].launched_at, aim);
    // Another of its wing has found nobody at this very moment.
    if tactics.blind.0 == t && tactics.blind.1.contains(&(who, sortie.to)) {
        return Err(LOOK_AGAIN);
    }
    let here = match tactics.fired_at(who, t) {
        Some(first) => first,
        None => {
            let now = tactics.marks(ships, flying, of, aim);
            tactics.volley(who, t, now)
        }
    };
    let there = !here.is_empty() && tactics.sees(aim);
    if tactics.wings.is_some() {
        // What it is after changes as it looks ([`Tactics::look`]).
        let near = tactics.fighter_off(map, i, t);
        let near = near.is_some_and(|off| off <= tactics.fires_from(ships, i));
        // On the ticks it is not asked again before the next of them anyway.
        let wait = match tactics.firing {
            Firing::Ticks => 1,
            Firing::Recharge => LOOK_AGAIN,
        };
        return if there && near { Ok(here) } else { Err(wait) };
    }
    if there && (sortie.foe.is_none() || tactics.before_wings) {
        return Ok(here);
    }
    let alive = alive(ships, of, map.pieces.len());
    let (was, side) = (sortie.to, ships[i].side);
    let (to, foe, far) = match tactics.nearest(map, &alive, side, was) {
        Some(to) => (to, None, map.distance(was, to)),
        None if tactics.before_wings => return Err(LOOK_AGAIN),
        // It keeps to the missiles or fighters it is after.
        None if there => return Ok(here),
        None => {
            let field = Field {
                ships,
                flying,
                map,
                of,
                alive: &alive,
                tactics,
                t,
            };
            match field.nearest_launched(was, side) {
                Some((to, aim, far)) => (to, Some(aim), far),
                None => {
                    tactics.finds_nobody(who, was, t);
                    return Err(LOOK_AGAIN);
                }
            }
        }
    };
    let turned = Sortie {
        from: was,
        to,
        since: t,
        foe,
    };
    tactics.sorties.insert(i, turned);
    if let Some(film) = film {
        film.flights.push(Flight {
            who: i,
            since: t,
            to,
        });
    }
    let way = far - tactics.fires_from(ships, i);
    Err(flight_time(way.max(Fixed::ZERO), FIGHTER_SPEED))
}

/// Whether nobody left can do any harm (`0x542a40`): no guns that would do
/// damage near by, no missiles or fighters left, and none on their way.
pub(super) fn harmless(ships: &[CombatShip], flying: &[Missile]) -> bool {
    let at = Shot::at(Fixed::from_int(ESTIMATE_DISTANCE));
    let armed = |s: &CombatShip| {
        s.fighter
            || !s.bays.is_empty()
            || s.racks.iter().any(|r| r.ammo > 0)
            || (s.mounts.iter()).any(|m| damage_rate(&m.weapon, &at) > Fixed::ZERO)
    };
    flying.is_empty() && !ships.iter().any(|s| s.present() && armed(s))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{f, launcher, ship};
    use super::super::{lay_out_with, resolve_on, Lead, RetreatRule, RETREAT_DELAY};
    use super::*;
    use crate::battle_map::Piece;
    use crate::combat::Weapon;

    fn group(mut s: CombatShip, g: u32) -> CombatShip {
        s.group = Some(g);
        s
    }

    fn ground(
        ships: &[CombatShip],
        planets: usize,
        stations: &[Station],
        firing: Firing,
        played: bool,
    ) -> Ground {
        let speeds = vec![f(1000); ships.len() - planets];
        let places = vec![[0, 0]; planets];
        let rng = GameRng::new(3);
        lay_out_with(ships, &speeds, (&places, &[]), stations, [true, false], rng)
            .with_tactics(ships, stations, firing, played)
    }

    fn fight(
        ships: Vec<CombatShip>,
        ground: Ground,
        limit: i64,
        rules: [Option<RetreatRule>; 2],
        lead: &Lead,
    ) -> super::super::BattleReport {
        let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
        resolve_on(ships, ground, limit, (rules, lead), rngs, None)
    }

    #[test]
    fn shots_are_a_second_and_a_half_apart_give_or_take_five_tenths() {
        let mut rng = GameRng::new(4);
        let all: std::collections::BTreeSet<i64> =
            (0..1000).map(|_| jittered(SHOT_EVERY, &mut rng)).collect();
        assert_eq!(all, (10..=20).map(|x| x * 10).collect());
    }

    /// cthis's rule for 1.3 and 2.0.
    #[test]
    fn guns_can_fire_at_their_recharge_instead_of_the_ticks() {
        let shots = |firing| {
            let mut quick = ship(0, 1, 1_000_000);
            quick.mounts[0].weapon.fire_delay = Fixed::from_ratio(1, 5).unwrap();
            let ships = vec![group(quick, 1), group(ship(1, 0, 1_000_000), 2)];
            let mut field = ground(&ships, 0, &[], firing, false);
            // Side by side.
            if let Ground::Map { map, .. } = &mut field {
                let at = map.pieces[1].place();
                map.pieces[0] = Piece::new(0, at, f(1000), map.pieces[0].range);
            }
            fight(ships, field, 6000, [None; 2], &Lead::default()).volleys
        };
        // A shot every one to two seconds from each shooter, the one at
        // anything in range from its second look on, against five shots a
        // second.
        let (ticks, recharge) = (shots(Firing::Ticks), shots(Firing::Recharge));
        assert!((35..=120).contains(&ticks), "{ticks}");
        assert!(recharge > ticks * 2, "{recharge} against {ticks}");
    }

    #[test]
    fn task_forces_come_before_orbitals_and_planets_among_the_targets() {
        let mut planet = ship(1, 1, 1000);
        planet.planet = true;
        let ships = vec![
            group(ship(0, 1, 100), 1),
            ship(1, 1, 100),
            group(ship(1, 1, 100), 2),
            planet,
        ];
        let field = ground(&ships, 1, &[(1, [0, 0], 0)], Firing::Ticks, false);
        let Ground::Map {
            map,
            tactics: Some(x),
            ..
        } = &field
        else {
            panic!("no tactics");
        };
        assert_eq!(x.targets(map, &[true; 4], 0), [2, 1, 3]);
        // With no task force the orbitals alone, and then the planets.
        assert_eq!(x.targets(map, &[true, true, false, true], 0), [1]);
        assert_eq!(x.targets(map, &[true, false, false, true], 0), [3]);
    }

    #[test]
    fn a_battle_nobody_can_win_ends_at_the_first_look() {
        let ships = vec![group(ship(0, 0, 100), 1), group(ship(1, 0, 100), 2)];
        let field = ground(&ships, 0, &[], Firing::Ticks, false);
        let r = fight(ships, field, 60_000, [None; 2], &Lead::default());
        assert_eq!(r.winner, None);
        assert!(r.ended_at < 1000, "{}", r.ended_at);
    }

    #[test]
    fn an_armed_planet_keeps_a_battle_on() {
        let mut planet = ship(1, 1, 1_000_000);
        planet.planet = true;
        let ships = vec![group(ship(0, 1, 1_000_000), 1), planet];
        let field = ground(&ships, 1, &[], Firing::Ticks, false);
        let r = fight(ships, field, 6000, [None; 2], &Lead::default());
        assert_eq!(r.winner, None);
        assert!(r.ended_at > 5000, "{}", r.ended_at);
    }

    /// Once a battle is decided or its time is up it goes on for ten
    /// seconds; one that closes when its time runs out is nobody's win.
    #[test]
    fn a_battle_goes_on_for_ten_seconds_once_it_is_decided() {
        let ships = vec![group(ship(0, 1, 1_000_000), 1), group(ship(1, 0, 1), 2)];
        let run = |limit, past: bool| {
            let mut field = ground(&ships, 0, &[], Firing::Ticks, false);
            if past {
                field.stops_when_decided();
            }
            let mut film = Film::default();
            let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
            let lead = Lead::default();
            let rules = [None; 2];
            let r = resolve_on(
                ships.clone(),
                field,
                limit,
                (rules, &lead),
                rngs,
                Some(&mut film),
            );
            (r.winner, r.ended_at, film.decided, film.length)
        };
        let (winner, decided, at, length) = run(60_000, true);
        assert_eq!((winner, at, length), (Some(0), Some(decided), decided));
        let closed = decided + super::super::CLOSING;
        let now = run(60_000, false);
        assert_eq!(now, (Some(0), closed, Some(decided), closed));
        // The time runs out while it closes: a draw, and it closes as it would.
        let now = run(decided + 300, false);
        assert_eq!(now, (None, closed, Some(decided), closed));
        // It runs out before anybody looks.
        let limit = decided - 100;
        let late = limit + super::super::CLOSING;
        assert_eq!(run(limit, false), (None, late, Some(limit), late));
    }

    /// Ships still fire in the ten seconds after the time is up.
    #[test]
    fn shooting_goes_on_after_the_time_is_up() {
        let hits = |past: bool| {
            let ships = vec![
                group(ship(0, 1, 1_000_000), 1),
                group(ship(1, 1, 1_000_000), 2),
            ];
            let mut field = ground(&ships, 0, &[], Firing::Ticks, false);
            if past {
                field.stops_when_decided();
            }
            // Side by side.
            if let Ground::Map { map, .. } = &mut field {
                let at = map.pieces[1].place();
                map.pieces[0] = Piece::new(0, at, f(1000), map.pieces[0].range);
            }
            fight(ships, field, 6000, [None; 2], &Lead::default()).volleys
        };
        let (now, before) = (hits(false), hits(true));
        assert!(now > before + 6, "{now} against {before}");
    }

    /// Ships lost to one volley of 30 deadly shots at a task force of 18:
    /// guns, missiles or fighters.
    fn lost_to_thirty(arm: u8, before_volleys: bool, seed: u64) -> usize {
        let deadly = Weapon {
            near_damage: f(1_000),
            far_damage: f(1_000),
            // Once.
            fire_delay: f(9_000),
            ..launcher(0, 1, 1).racks[0].rack.warhead
        };
        let mut from = group(launcher(0, 1, 1_000_000), 1);
        from.racks[0].rack.warhead = Weapon {
            shots: 30,
            ..deadly
        };
        if arm != 0 {
            from.racks.clear();
        }
        let mount = Mount {
            weapon: deadly,
            ready_at: 0,
        };
        let wing = crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon: deadly,
                fighter: crate::combat::Defenses::of_craft(f(10), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        };
        match arm {
            0 => {}
            1 => from.mounts = vec![mount; 30],
            _ => from.bays = vec![wing; 30],
        }
        let foes = (0..18).map(|_| group(ship(1, 0, 100), 2));
        let ships: Vec<CombatShip> = std::iter::once(from).chain(foes).collect();
        let mut field = ground(&ships, 0, &[], Firing::Ticks, false);
        if let Ground::Map { map, tactics, .. } = &mut field {
            // Side by side.
            let at = map.pieces[1].place();
            map.pieces[0] = Piece::new(0, at, f(1000), map.pieces[0].range);
            if let Some(x) = tactics.as_mut().filter(|_| before_volleys) {
                x.before_volleys();
            }
        }
        let rngs = [&mut GameRng::new(seed), &mut GameRng::new(seed + 100)];
        let r = resolve_on(
            ships,
            field,
            6_000,
            ([None; 2], &Lead::default()),
            rngs,
            None,
        );
        r.ships.iter().filter(|s| s.side == 1 && !s.alive()).count()
    }

    /// A volley's targets are all picked before any of it lands, so some
    /// of it is spent on ships already lost (`0x46f660`, `0x470a30`). Of 18
    /// ships 30 shots find about 15.
    #[test]
    fn a_volley_picks_its_targets_before_it_lands() {
        for arm in 0..3 {
            let lost: usize = (0..40).map(|s| lost_to_thirty(arm, false, s)).sum();
            assert!((13 * 40..=16 * 40).contains(&lost), "{arm}: {lost}");
            // Until network protocol 69 each picked among those still there.
            assert_eq!(lost_to_thirty(arm, true, 1), 18, "{arm}");
        }
    }

    /// How many enemies are after someone goes by the lists the sides draw up
    /// every five seconds (`0x545550`, `0x54dfd0`).
    #[test]
    fn those_two_enemies_are_after_are_counted() {
        let mut planet = ship(1, 1, 1000);
        planet.planet = true;
        let mut ships: Vec<CombatShip> = (1..=3).map(|g| group(ship(0, 1, 100), g)).collect();
        ships.push(planet);
        let mut field = ground(&ships, 1, &[], Firing::Ticks, false);
        let Ground::Map {
            map,
            of,
            tactics: Some(x),
            ..
        } = &mut field
        else {
            panic!("no tactics");
        };
        let q = of[3];
        let count = |x: &Tactics, map: &Map, who: usize, launches: bool| {
            let side = map.pieces[who].side;
            x.pursuers(
                (&ships, map, of),
                (side, Aim::Piece(who)),
                (false, launches),
                0,
            )
        };
        assert_eq!(count(x, map, q, true), 1, "no lists yet");
        x.after = Some(Default::default());
        for p in [of[0], of[1]] {
            x.posts[p].attack.aim = Some(Aim::Piece(q));
        }
        // What it was sent at counts, not what it picked.
        x.posts[of[2]].attack.aim = Some(Aim::Piece(of[0]));
        x.posts[of[2]].anything.aim = Some(Aim::Piece(q));
        x.posts[q].anything.aim = Some(Aim::Piece(of[1]));
        let ai = &mut GameRng::new(1);
        x.list_after(&ships, (map, of), 0, ai);
        assert_eq!(count(x, map, q, true), 2);
        assert_eq!(count(x, map, of[1], true), 1);
        assert_eq!(count(x, map, of[0], true), 0, "its own side's do not count");
        // For its guns only those that reach it do.
        for p in [of[0], of[1]] {
            map.pieces[p].range = 0;
        }
        let at = map.pieces[q].place();
        map.pieces[of[0]] = Piece::new(0, at, f(1000), 500);
        assert_eq!(count(x, map, q, false), 1);
        // The lists stand until they are drawn up again.
        x.posts[of[0]].attack.aim = None;
        x.list_after(&ships, (map, of), 100, ai);
        assert_eq!(count(x, map, q, true), 2);
        x.list_after(&ships, (map, of), 1000, ai);
        assert_eq!(count(x, map, q, true), 1);
    }

    /// The original's slip: over a fifth of the time a side never lists
    /// anybody (`0x544a91`).
    #[test]
    fn some_sides_never_list_who_is_after_whom() {
        let ai = &mut GameRng::new(5);
        let never = (0..10_000).filter(|_| After::new(ai).next == i64::MAX);
        let never = never.count();
        assert!((2000..2400).contains(&never), "{never}");
    }

    #[test]
    fn every_missile_of_a_launch_flies_by_itself() {
        let mut from = group(launcher(0, 1, 1_000_000), 1);
        from.racks[0].rack.warhead.shots = 30;
        let ships = vec![from, group(ship(1, 0, 1_000_000), 2)];
        let field = ground(&ships, 0, &[], Firing::Ticks, false);
        let r = fight(ships, field, 60_000, [None; 2], &Lead::default());
        assert_eq!(r.volleys, 30);
    }

    /// Carriers and missile ships that hold their place out of range of a
    /// planet still launch at the fighters it sends, and what they launched
    /// goes on to the planet once those are gone (`0x54e730`, `0x551a00`).
    /// Missiles that reach the fighters are all spent on them together.
    #[test]
    fn launches_at_incoming_fighters_go_on_to_the_planet() {
        let bay = |hull| crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon: launcher(0, 1, 1).racks[0].rack.warhead,
                fighter: crate::combat::Defenses::of_craft(f(hull), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        };
        let mut carrier = ship(0, 1, 1_000_000);
        carrier.bays.push(bay(1_000_000));
        let mut missiles = launcher(0, 1_000, 1_000_000);
        missiles.mounts = carrier.mounts.clone();
        // One is enough for the fighter.
        missiles.racks[0].rack.warhead.shots = 5;
        for (mut from, spent) in [(carrier, false), (missiles, true)] {
            from.cover = true;
            let run = |spare: bool, before_volleys: bool| {
                let mut planet = ship(1, 0, 60);
                planet.planet = true;
                planet.bays.push(bay(20));
                let ships = vec![group(from.clone(), 1), planet];
                let mut field = ground(&ships, 1, &[], Firing::Ticks, true);
                if spare {
                    field.spare_incoming();
                }
                if before_volleys {
                    field.before_volleys();
                }
                let held = Lead {
                    held: [Some(0), None],
                    ..Lead::default()
                };
                fight(ships, field, 30_000, [None; 2], &held)
            };
            let r = run(false, spent);
            assert_eq!(r.winner, Some(0));
            assert!(r.ended_at < 9_000, "{}", r.ended_at);
            assert_eq!(run(false, false).winner, (!spent).then_some(0));
            assert_eq!(run(true, false).winner, None);
        }
    }

    /// When a planet's fighter leaves for a task force far off, with these
    /// dice.
    fn first_launch(firing: Firing, played: bool, before: bool, dice: u64) -> i64 {
        let mut planet = ship(1, 0, 1_000_000);
        planet.planet = true;
        planet.bays.push(crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon: launcher(0, 1, 1).racks[0].rack.warhead,
                fighter: crate::combat::Defenses::of_craft(f(20), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        });
        let ships = vec![group(ship(0, 1, 1_000_000), 1), planet];
        let mut field = ground(&ships, 1, &[], firing, played);
        if before {
            field.fires_at_first_look();
        }
        let mut film = Film::default();
        let rngs = [&mut GameRng::new(dice), &mut GameRng::new(dice + 100)];
        let lead = Lead::default();
        resolve_on(
            ships,
            field,
            2000,
            ([None; 2], &lead),
            rngs,
            Some(&mut film),
        );
        let mut launched = film.actors.iter().filter_map(|a| match a.kind {
            ActorKind::Fighter { at, .. } => Some(at),
            _ => None,
        });
        launched.next().unwrap()
    }

    /// The first look only starts a shooter without a target, and the second
    /// gives it one (`0x54a850`). Read out of the running original, Pinell's
    /// base sent its fighters 1.2 to 3 seconds into a battle.
    #[test]
    fn a_base_launches_at_its_shooters_next_moment_after_its_second_look() {
        let all_by = |firing, played| -> Vec<i64> {
            let launch = |d| first_launch(firing, played, false, d);
            (1..60).map(launch).collect()
        };
        let all = |played| all_by(Firing::Ticks, played);
        let watched = all(true);
        assert!(
            watched.iter().all(|t| (100..=330).contains(t)),
            "{watched:?}"
        );
        assert!(watched.iter().any(|&t| t < 130), "{watched:?}");
        assert!(watched.iter().any(|&t| t > 200), "{watched:?}");
        // With nobody there the second look is about 5 seconds in.
        let alone = all(false);
        assert!(alone.iter().all(|t| (330..=870).contains(t)), "{alone:?}");
        assert_eq!(first_launch(Firing::Ticks, true, true, 1), 0);
        // At recharge with that look itself.
        for (played, looks) in [(true, 60..=140), (false, 330..=670)] {
            let soon = all_by(Firing::Recharge, played);
            assert!(soon.iter().all(|t| looks.contains(t)), "{soon:?}");
        }
    }

    /// A carrier's two fighters against a planet, until its hull is gone:
    /// when they fired, and when the battle was over.
    fn wings(firing: Firing, before: bool) -> (Vec<i64>, i64) {
        let gun = ship(0, 1, 1).mounts[0].weapon;
        let weapon = crate::combat::Weapon {
            fire_delay: Fixed::from_ratio(5, 2).unwrap(),
            accuracy_start: f(3000),
            accuracy_end: f(4000),
            ..gun
        };
        let bay = crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon,
                fighter: crate::combat::Defenses::of_craft(f(1_000), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        };
        let mut carrier = ship(0, 0, 1_000_000);
        carrier.bays = vec![bay; 2];
        // Armed, but its fighter never leaves.
        let mut planet = ship(1, 0, 200);
        planet.planet = true;
        planet.bays.push(bay);
        planet.bays[0].ready_at = i64::MAX;
        let ships = vec![group(carrier, 1), planet];
        let mut field = ground(&ships, 1, &[], firing, false);
        if before {
            field.before_wings();
        }
        let mut film = Film::default();
        let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
        let lead = Lead::default();
        let rules = ([None; 2], &lead);
        let r = resolve_on(ships, field, 60_000, rules, rngs, Some(&mut film));
        assert_eq!(r.winner, Some(0));
        let shots = film.events.iter();
        let shots = shots.filter(|e| matches!(e.1, Happening::Shot { from, .. } if from > 1));
        let mut at: Vec<i64> = shots.map(|e| e.0).collect();
        at.dedup();
        (at, r.ended_at)
    }

    #[test]
    fn a_wing_fires_together_when_its_shooter_and_its_guns_are_ready() {
        let gaps = |at: &[i64]| -> Vec<i64> { at.windows(2).map(|w| w[1] - w[0]).collect() };
        let (at, ended) = wings(Firing::Ticks, false);
        assert!(at.len() > 2, "{at:?}");
        assert!(gaps(&at).iter().all(|g| (250..=450).contains(g)), "{at:?}");
        assert!(gaps(&at).iter().any(|&g| g > 250), "{at:?}");
        // The battle goes on to a side's next look.
        assert!(ended > *at.last().unwrap(), "{at:?} {ended}");
        let (at, ended) = wings(Firing::Ticks, true);
        assert!(gaps(&at).iter().all(|&g| g == 250), "{at:?}");
        assert_eq!(Some(&ended), at.last());
        let (at, _) = wings(Firing::Recharge, false);
        assert!(at.len() > 2, "{at:?}");
        assert!(gaps(&at).iter().all(|&g| g == 250), "{at:?}");
    }

    /// Fighters that fly round a planet, as in a battle somebody watches: each time they
    /// fire, and how many of them do.
    fn watched_wing(firing: Firing) -> Vec<(i64, usize)> {
        let weapon = Weapon {
            fire_delay: Fixed::from_ratio(5, 2).unwrap(),
            accuracy_start: f(2000),
            accuracy_end: f(2500),
            ..ship(0, 1, 1).mounts[0].weapon
        };
        let bay = crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon,
                fighter: crate::combat::Defenses::of_craft(f(1_000), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        };
        let mut carrier = ship(0, 0, 1_000_000);
        carrier.bays = vec![bay; 3];
        let mut planet = ship(1, 0, 1_000_000);
        planet.planet = true;
        planet.bays.push(bay);
        planet.bays[0].ready_at = i64::MAX;
        let ships = vec![group(carrier, 1), planet];
        let mut field = ground(&ships, 1, &[], firing, true);
        if let Ground::Map {
            tactics: Some(x), ..
        } = &mut field
        {
            x.round(vec![([0, 0], 500)], GameRng::new(7));
        }
        let mut film = Film::default();
        let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
        let lead = Lead::default();
        resolve_on(
            ships,
            field,
            6_000,
            ([None; 2], &lead),
            rngs,
            Some(&mut film),
        );
        let mut at = std::collections::BTreeMap::new();
        for e in &film.events {
            if matches!(e.1, Happening::Shot { from, .. } if from > 1) {
                *at.entry(e.0).or_insert(0) += 1;
            }
        }
        at.into_iter().collect()
    }

    /// At recharge they fire together, one delay after another, however near they come.
    #[test]
    fn a_watched_wing_at_recharge_fires_at_its_own_delay() {
        let at = watched_wing(Firing::Recharge);
        assert!(at.len() > 5, "{at:?}");
        assert!(at.iter().all(|x| x.1 == 3), "{at:?}");
        assert!(at.windows(2).all(|w| w[1].0 - w[0].0 == 250), "{at:?}");
        let ticks = watched_wing(Firing::Ticks);
        assert!(ticks.len() < at.len(), "{ticks:?} against {at:?}");
    }

    /// When a planet's guns with these delays fire at a task force at rest 5000 off. Those
    /// of `near` reach only 100.
    fn gun_shots(firing: Firing, delays: &[i64], near: &[i64]) -> Vec<i64> {
        let gun = ship(0, 1, 1).mounts[0].weapon;
        let mount = |&delay: &i64, reach| Mount {
            weapon: Weapon {
                fire_delay: Fixed::from_ratio(delay, 100).unwrap(),
                accuracy_start: f(reach),
                accuracy_end: f(reach),
                ..gun
            },
            ready_at: 0,
        };
        let mut planet = ship(1, 0, 1_000_000);
        planet.planet = true;
        let far = delays.iter().map(|d| mount(d, 9_000));
        planet.mounts = far.chain(near.iter().map(|d| mount(d, 100))).collect();
        let ships = vec![group(ship(0, 0, 1_000_000), 1), planet];
        let mut field = ground(&ships, 1, &[], firing, false);
        if let Ground::Map { map, .. } = &mut field {
            map.pieces[0] = Piece::new(0, [5_000, 0], Fixed::ZERO, 0);
        }
        let mut film = Film::default();
        let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
        let lead = Lead::default();
        resolve_on(
            ships,
            field,
            6_000,
            ([None; 2], &lead),
            rngs,
            Some(&mut film),
        );
        let shots = film.events.iter();
        let shots = shots.filter(|e| matches!(e.1, Happening::Shot { .. }));
        let mut at: Vec<i64> = shots.map(|e| e.0).collect();
        at.dedup();
        at
    }

    /// Each gun goes by its own delay, whatever the others do: a quick one, a slow one, and
    /// one that is ready but out of its reach.
    #[test]
    fn at_recharge_no_gun_waits_for_another() {
        let every =
            |at: &[i64], delay: i64| at.len() > 5 && at.windows(2).all(|w| w[1] - w[0] == delay);
        let quick = gun_shots(Firing::Recharge, &[50], &[]);
        assert!(every(&quick, 50), "{quick:?}");
        let slow = gun_shots(Firing::Recharge, &[250], &[]);
        assert!(every(&slow, 250), "{slow:?}");
        assert_eq!(gun_shots(Firing::Recharge, &[50], &[250]), quick);
        assert_eq!(gun_shots(Firing::Recharge, &[250], &[50, 130]), slow);
        let mut both = [&quick[..], &slow[..]].concat();
        both.sort_unstable();
        both.dedup();
        assert_eq!(gun_shots(Firing::Recharge, &[50, 250], &[]), both);
        // On the ticks the slow one is held back, and the quick one fires no more often.
        let ticks = gun_shots(Firing::Ticks, &[250], &[]);
        assert!(ticks.len() < slow.len(), "{ticks:?}");
        let ticks = gun_shots(Firing::Ticks, &[50], &[]);
        assert!(ticks.windows(2).all(|w| w[1] - w[0] >= 100), "{ticks:?}");
    }

    /// A side's wing on its way to a far enemy when a nearer one is there.
    fn turns_to(held: bool, hidden: bool) -> usize {
        let bay = crate::combat::Bay {
            weapon: ship(0, 1, 1).mounts[0].weapon,
            fighter: crate::combat::Defenses::of_craft(f(20), &[Fixed::ZERO; 5]),
        };
        let mut ships = vec![
            group(ship(0, 1, 1_000_000), 1),
            group(ship(1, 1, 1_000_000), 2),
            group(ship(1, 1, 1_000_000), 3),
        ];
        let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
        field.round(Vec::new(), GameRng::new(5));
        ships.push(CombatShip::launched(0, Some(1), &bay, 0, 0));
        let Ground::Map {
            map,
            of,
            tactics: Some(x),
            ..
        } = &mut field
        else {
            unreachable!()
        };
        of.push(of[0]);
        for (i, at) in [[0, 0], [30_000, 0], [8_000, 0]].into_iter().enumerate() {
            map.pieces[of[i]] = Piece::new(ships[i].side, at, Fixed::ZERO, 0);
        }
        map.pieces[of[0]].held = held;
        x.posts[of[2]].sight.seen = !hidden;
        let sortie = Sortie {
            from: of[0],
            to: of[1],
            since: 0,
            foe: None,
        };
        x.sorties.insert(3, sortie);
        x.wings.as_mut().unwrap().launch(map, of[0], 0);
        x.fly((&ships, &[]), (map, of), 100);
        // It is on its way, a second out, some of which it spent turning.
        let off = x.fighter_off(map, 3, 100).unwrap();
        let far = [0, 30_000, 8_000][x.sorties[&3].to];
        let gone = far - off.trunc();
        assert!((1_400..=2_180).contains(&gone), "{gone}");
        x.sorties[&3].to
    }

    /// `0x552040`, and seen at Tania: the enemy's wings made for the planet
    /// until they saw the fleet.
    #[test]
    fn a_computers_wing_turns_to_the_nearest_enemy_it_sees() {
        assert_eq!(turns_to(false, false), 2);
        assert_eq!(turns_to(false, true), 1);
        assert_eq!(turns_to(true, false), 1, "a person's keeps to its target");
    }

    /// Wings with places fight a battle out, and it goes the same whether
    /// it is filmed or not.
    #[test]
    fn wings_with_places_fight_and_filming_changes_nothing() {
        let bay = crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon: ship(0, 10, 1).mounts[0].weapon,
                fighter: crate::combat::Defenses::of_craft(f(1_000), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        };
        let mut carrier = ship(0, 0, 1_000_000);
        carrier.bays = vec![bay; 3];
        let ships = vec![group(carrier, 1), group(ship(1, 1, 300), 2)];
        let run = |film: Option<&mut Film>| {
            let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
            field.round(Vec::new(), GameRng::new(5));
            let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
            let lead = Lead::default();
            let r = resolve_on(ships.clone(), field, 60_000, ([None; 2], &lead), rngs, film);
            (r.winner, r.ended_at, r.volleys)
        };
        let mut film = Film::default();
        let filmed = run(Some(&mut film));
        assert_eq!(filmed.0, Some(0));
        assert_eq!(run(None), filmed);
        // The film has the way they flew, up to the enemy.
        let track = &film.tracks[0];
        assert!(!track.spots[0].near && track.spots.iter().any(|s| s.near));
        // From the first frame after they left.
        assert_eq!(track.first as i64, track.launched / 20 + 1);
    }

    /// A carrier that gets away leaves its fighters behind, which can still win
    /// the battle for it.
    #[test]
    fn fighters_fight_on_when_their_carrier_is_away() {
        let bay = crate::battle::BayMount {
            bay: crate::combat::Bay {
                weapon: ship(0, 10, 1).mounts[0].weapon,
                fighter: crate::combat::Defenses::of_craft(f(1_000), &[Fixed::ZERO; 5]),
            },
            ready_at: 0,
        };
        let mut carrier = ship(0, 0, 1_000_000);
        carrier.bays = vec![bay; 3];
        let ships = vec![group(carrier, 1), group(ship(1, 1, 3_000), 2)];
        let run = |past: bool| {
            let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
            field.round(Vec::new(), GameRng::new(5));
            if past {
                field.takes_fighters_away();
            }
            let lead = Lead {
                pieces: vec![0],
                tasks: vec![(500, 0, Task::Retreat)],
                ..Lead::default()
            };
            fight(ships.clone(), field, 60_000, [None; 2], &lead)
        };
        for past in [false, true] {
            let r = run(past);
            assert!(r.ships[0].alive() && r.ships[0].retreated);
            assert_eq!(r.ships[1].alive(), past);
            assert_eq!(r.winner, Some(u8::from(past)));
            let fighters = || r.ships.iter().filter(|s| s.fighter);
            assert!(fighters().count() > 0);
            assert_eq!(fighters().any(|s| s.retreated), past);
        }
    }

    #[test]
    fn a_side_that_breaks_off_fires_no_more() {
        let quiet = RetreatRule {
            casus_belli: 0,
            border_policy: crate::diplomacy::NO_POLICY,
        };
        // Its gun is no match for the enemy's, so it soon leaves; until then
        // each hit takes ten points.
        let run = |rule| {
            let ships = vec![
                group(ship(0, 1, 1_000_000), 1),
                group(ship(1, 20, 1_000_000), 2),
            ];
            let field = ground(&ships, 0, &[], Firing::Ticks, false);
            fight(ships, field, 60_000, [rule, None], &Lead::default())
        };
        let r = run(Some(quiet));
        assert!(r.ships[0].retreated);
        assert_eq!(r.winner, Some(1));
        let left_at = r.ended_at - RETREAT_DELAY;
        let hurt = (f(1_000_000) - r.ships[1].defenses.hull).trunc() / 10;
        assert!(hurt <= left_at / 100 + 1, "{hurt} hits in {left_at}");
    }

    /// `0x5523d0`: a certain look close by, three in four at 8500, and one
    /// in a hundred less for every 500 further.
    #[test]
    fn the_chance_of_seeing_an_enemy_falls_with_the_distance() {
        let all = [0, 1000, 5000, 8499, 8500, 8999, 9000, 18_500];
        let all = all.map(|d| detection(f(d), Fixed::ONE));
        assert_eq!(
            all,
            [12_500, 12_500, 9_100, 7_600, 7_500, 7_500, 7_400, 5_500]
        );
    }

    fn part(hundredths: i64) -> Fixed {
        Fixed::from_ratio(hundredths, 100).unwrap()
    }

    /// The three in four are shared by what the looker's sensors and the other's
    /// ECM or cloak make together, and are never more than certain.
    #[test]
    fn sensors_and_cloaks_weigh_the_chance_of_seeing() {
        let at = |weight| [2000, 8500, 15_000].map(|d| detection(f(d), weight));
        assert_eq!(at(part(220)), [3_409 + 4_000, 3_409, 3_409 - 1_300]);
        let ghost = Fixed::from_ratio(7_425, 1000).unwrap();
        assert_eq!(at(ghost), [1_010 + 4_000, 1_010, 1_010 - 1_300]);
        assert_eq!(at(part(25)), [14_000, 10_000, 8_700]);
        assert_eq!(at(Fixed::ZERO)[1], 10_000);
    }

    /// Two ships a side, 8500 apart, with these sensors on the one side and ECM or
    /// cloaks on the other: how often in 10,000 looks the other is seen.
    fn seen_with(looks: [Fixed; 2], hides: [Fixed; 2], gone: Option<usize>) -> usize {
        let mut ships: Vec<CombatShip> = [0, 0, 1, 1]
            .map(|side| group(ship(side, 1, 100), u32::from(side) + 1))
            .into();
        for i in 0..2 {
            (ships[i].looks, ships[2 + i].hides) = (looks[i], hides[i]);
        }
        let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
        if let Some(k) = gone {
            ships[k].retreated = true;
        }
        let Ground::Map {
            map,
            of,
            tactics: Some(x),
            ..
        } = &mut field
        else {
            panic!("no tactics");
        };
        map.pieces[0] = Piece::new(0, [0, 0], f(0), 20_000);
        map.pieces[1] = Piece::new(1, [8500, 0], f(0), 20_000);
        let field = Field {
            ships: &ships,
            flying: &[],
            map,
            of,
            alive: &[true; 2],
            tactics: x,
            t: 0,
        };
        let ai = &mut GameRng::new(8);
        (0..10_000)
            .filter(|_| field.detected(Aim::Piece(1), ai))
            .count()
    }

    /// `0x5523d0`: a task force looks with its best sensor and is seen by its best
    /// ECM or cloak, of the ships still there.
    #[test]
    fn a_task_force_looks_with_its_best_sensor_and_hides_by_its_best_cloak() {
        let one = Fixed::ONE;
        let near = |n: usize, hundredths: usize| n.abs_diff(hundredths * 100) < 150;
        let n = seen_with([one; 2], [one; 2], None);
        assert!(near(n, 75), "{n}");
        let n = seen_with([one; 2], [one, part(220)], None);
        assert!(near(n, 34), "{n}");
        let n = seen_with([part(85), part(50)], [one, part(300)], None);
        assert!(near(n, 50), "{n}");
        // The ship with the better one is away.
        let n = seen_with([part(85), part(50)], [one, part(300)], Some(1));
        assert!(near(n, 29), "{n}");
        let n = seen_with([part(85), part(50)], [one, part(300)], Some(3));
        assert_eq!(n, 10_000);
    }

    /// What a ship with this sensor takes off one with this ECM or cloak, 5000 off,
    /// with guns whose chance falls to nothing at 10,000.
    fn hurt_with(looks: Fixed, hides: Fixed) -> Fixed {
        let mut from = ship(0, 10, 1_000_000);
        for m in &mut from.mounts {
            (m.weapon.accuracy_start, m.weapon.accuracy_end) = (f(0), f(10_000));
        }
        from.looks = looks;
        let mut to = ship(1, 0, 1_000_000);
        to.hides = hides;
        let ships = vec![group(from, 1), group(to, 2)];
        let mut field = ground(&ships, 0, &[], Firing::Recharge, false);
        if let Ground::Map { map, .. } = &mut field {
            map.pieces[0] = Piece::new(0, [0, 0], f(0), 10_000);
            map.pieces[1] = Piece::new(1, [5000, 0], f(0), 10_000);
        }
        let r = fight(ships, field, 6_000, [None; 2], &Lead::default());
        assert!(r.volleys > 50, "{}", r.volleys);
        f(1_000_000) - r.ships[1].defenses.hull
    }

    #[test]
    fn a_cloak_stretches_a_shot_and_a_sensor_shortens_it() {
        let one = Fixed::ONE;
        let plain = hurt_with(one, one);
        assert!(plain > Fixed::ZERO);
        let hidden = hurt_with(one, part(160));
        assert!(hidden < plain.div_int(2), "{hidden:?} of {plain:?}");
        assert_eq!(hurt_with(one, part(200)), Fixed::ZERO, "out of its reach");
        assert!(hurt_with(part(25), one) > plain, "a shorter shot");
        // They cancel, to the last die.
        assert_eq!(hurt_with(part(25), part(400)), plain);
    }

    /// Two armed task forces side by side with everything in range, the
    /// second out of the first's sight.
    fn blinded() -> (Vec<CombatShip>, Ground) {
        let ships = vec![
            group(ship(0, 1, 1_000_000), 1),
            group(ship(1, 0, 1_000_000), 2),
        ];
        let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
        if let Ground::Map {
            map,
            tactics: Some(x),
            ..
        } = &mut field
        {
            let at = map.pieces[1].place();
            map.pieces[0] = Piece::new(0, at, f(1000), map.pieces[0].range);
            x.posts[1].sight = Sight {
                seen: false,
                next: i64::MAX,
            };
        }
        (ships, field)
    }

    #[test]
    fn nobody_fires_at_an_enemy_out_of_sight() {
        let (ships, field) = blinded();
        let lead = Lead::default();
        assert_eq!(fight(ships, field, 3000, [None; 2], &lead).volleys, 0);
        // A look finds one so near again.
        let (ships, mut field) = blinded();
        field.detect(&mut GameRng::new(5));
        assert!(fight(ships, field, 3000, [None; 2], &lead).volleys > 5);
    }

    /// A task force with a long gun and a short one, and an enemy so far off:
    /// how often each fires in ten seconds.
    fn long_and_short(apart: i64, before: bool) -> [bool; 2] {
        let mut from = ship(0, 1, 1_000_000);
        let mut short = from.mounts[0];
        from.mounts[0].weapon.accuracy_end = f(20_000);
        short.weapon.accuracy_end = f(5_000);
        short.weapon.visual = 7;
        from.mounts[0].weapon.visual = 3;
        from.mounts.push(short);
        let ships = vec![group(from, 1), group(ship(1, 0, 1_000_000), 2)];
        let mut field = ground(&ships, 0, &[], Firing::Ticks, false);
        if let Ground::Map { map, .. } = &mut field {
            map.pieces[0] = Piece::new(0, [0, 0], f(0), 20_000);
            map.pieces[1] = Piece::new(1, [apart, 0], f(0), 1_000);
        }
        if before {
            field.before_reaches();
        }
        let mut film = Film::default();
        let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
        let rules = ([None; 2], &Lead::default());
        resolve_on(ships, field, 1_000, rules, rngs, Some(&mut film));
        [3, 7].map(|look| {
            film.events
                .iter()
                .any(|e| matches!(e.1, Happening::Shot { visual, .. } if i64::from(visual) == look))
        })
    }

    #[test]
    fn a_gun_waits_until_the_enemy_is_within_its_own_reach() {
        assert_eq!(long_and_short(10_000, false), [true, false]);
        assert_eq!(long_and_short(4_000, false), [true, true]);
        assert_eq!(long_and_short(10_000, true), [true, true]);
    }

    /// Far off an enemy goes out of sight and comes back, from the first
    /// moment on, and the film has it; with nobody watching everything is
    /// always seen.
    #[test]
    fn a_far_enemy_goes_out_of_sight_and_comes_back() {
        let run = |detects: bool, before: bool| {
            let ships = vec![
                group(ship(0, 1, 1_000_000), 1),
                group(ship(1, 1, 1_000_000), 2),
            ];
            let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
            if before {
                field.before_reaches();
            }
            if let Ground::Map { map, .. } = &mut field {
                for (p, x) in [(0, -20_000), (1, 20_000)] {
                    map.pieces[p] = Piece::new(p as u8, [x, 0], f(0), 1000);
                }
            }
            if detects {
                field.detect(&mut GameRng::new(5));
            }
            let mut film = Film::default();
            let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
            let lead = Lead::default();
            resolve_on(
                ships,
                field,
                60_000,
                ([None; 2], &lead),
                rngs,
                Some(&mut film),
            );
            let seen: Vec<bool> = film.frames.iter().map(|f| f[1].seen).collect();
            let changes = seen.windows(2).filter(|w| w[0] != w[1]).count();
            (changes, seen.iter().take(8).all(|s| *s))
        };
        assert_eq!(run(false, false), (0, true));
        let (changes, seen_at_first) = run(true, false);
        assert!(changes >= 5 && !seen_at_first, "{changes}");
        let (changes, seen_at_first) = run(true, true);
        assert!(changes >= 5 && seen_at_first, "{changes}");
    }

    /// Carriers so far off that the fleet beside a planet is mostly out of
    /// sight launch at the planet at once then: they choose once that is
    /// known. Until network protocol 138 they chose the fleet first, and
    /// launched at nobody until they looked again.
    #[test]
    fn carriers_launch_at_once_at_what_they_see() {
        let first = |before: bool, seed: u64| {
            let gun = ship(0, 1, 1).mounts[0].weapon;
            let mut carrier = ship(1, 0, 1_000_000);
            carrier.cover = true;
            carrier.bays.push(crate::battle::BayMount {
                bay: crate::combat::Bay {
                    weapon: gun,
                    fighter: crate::combat::Defenses::of_craft(f(1_000), &[Fixed::ZERO; 5]),
                },
                ready_at: 0,
            });
            let mut planet = ship(0, 1, 1_000_000);
            planet.planet = true;
            let fleet = group(ship(0, 1, 1_000_000), 1);
            let ships = vec![fleet, group(carrier, 2), planet];
            let mut field = ground(&ships, 1, &[], Firing::Ticks, true);
            if let Ground::Map { map, .. } = &mut field {
                map.pieces[0] = Piece::new(0, [-4_675, 0], f(0), 1_000);
                let cover = map.pieces[1].cover;
                map.pieces[1] = Piece::new(1, [-28_000, -28_000], f(0), 1_000);
                map.pieces[1].cover = cover;
            }
            if before {
                field.covers_before_looks();
            }
            field.detect(&mut GameRng::new(seed));
            let mut film = Film::default();
            let rngs = [&mut GameRng::new(seed), &mut GameRng::new(2)];
            let rules = ([None; 2], &Lead::default());
            resolve_on(ships, field, 1_000, rules, rngs, Some(&mut film));
            film.flights.first().map(|x| (x.since, x.to))
        };
        let all = |before| (0..40).map(|n| first(before, n)).collect::<Vec<_>>();
        let now = all(false);
        // Fleet or planet, but never later.
        assert!(now.iter().all(|x| x.is_some_and(|x| x.0 == 0)), "{now:?}");
        for to in [0, 2] {
            assert!(now.iter().any(|x| x.is_some_and(|x| x.1 == to)), "{now:?}");
        }
        let late = |x: &Option<(i64, usize)>| x.map_or(true, |x| x.0 >= 330);
        let before = all(true);
        assert!(before.iter().filter(|x| late(x)).count() > 10, "{before:?}");
    }

    /// A planet's moons keep a lookout for whoever has it, and for nobody
    /// else.
    #[test]
    fn moons_keep_a_lookout_for_the_side_that_has_their_planet() {
        let unseen = |holder: Option<u8>| {
            let ships = vec![
                group(ship(0, 1, 1_000_000), 1),
                group(ship(1, 1, 1_000_000), 2),
            ];
            let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
            if let Ground::Map { map, tactics, .. } = &mut field {
                for (p, x) in [(0, -20_000), (1, 20_000)] {
                    map.pieces[p] = Piece::new(p as u8, [x, 0], f(0), 1000);
                }
                // Three moons, none far from either.
                let x = tactics.as_mut().unwrap();
                for _ in 0..3 {
                    map.pieces.push(Piece::planet(0, [0, 7_500], 0));
                    let post = Post {
                        owned: false,
                        ..x.posts[0].clone()
                    };
                    x.posts.push(post);
                }
            }
            field.detect(&mut GameRng::new(5));
            if let Some(side) = holder {
                field.moons_look(side);
            }
            let mut film = Film::default();
            let rngs = [&mut GameRng::new(1), &mut GameRng::new(2)];
            let rules = ([None; 2], &Lead::default());
            resolve_on(ships, field, 400_000, rules, rngs, Some(&mut film));
            // How often of a hundred each is out of the other's sight.
            [0, 1].map(|p| {
                let out = film.frames.iter().filter(|f| !f[p].seen).count();
                out * 100 / film.frames.len()
            })
        };
        let [a, b] = unseen(None);
        assert!(a > 60 && b > 60, "{a} {b}");
        let [a, b] = unseen(Some(0));
        assert!(a > 60 && b < 20, "{a} {b}");
        let [a, b] = unseen(Some(1));
        assert!(a < 20 && b > 60, "{a} {b}");
    }

    /// Fighters look out for the enemy's fighters, from where they are.
    #[test]
    fn what_is_launched_looks_for_the_enemys_launches() {
        let ships = vec![
            group(ship(0, 1, 1_000_000), 1),
            group(ship(1, 1, 1_000_000), 2),
            group(ship(0, 1, 100), 1),
            group(ship(0, 1, 100), 1),
            group(ship(1, 1, 100), 2),
        ];
        let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
        field.round(Vec::new(), GameRng::new(5));
        let Ground::Map {
            map, of, tactics, ..
        } = &mut field
        else {
            unreachable!()
        };
        let x = tactics.as_mut().unwrap();
        for (p, at) in [(0, -8_000), (1, 12_000)] {
            map.pieces[p] = Piece::new(p as u8, [at, 0], f(0), 1000);
        }
        for (k, from) in [(2, 0), (3, 0), (4, 1)] {
            let sortie = Sortie {
                from,
                to: 1 - from,
                since: 0,
                foe: None,
            };
            x.sorties.insert(k, sortie);
            x.wings.as_mut().unwrap().launch(map, from, 0);
        }
        let field = Field {
            ships: &ships,
            flying: &[],
            map,
            of,
            alive: &[true; 2],
            tactics: x,
            t: 0,
        };
        // One group of the enemy's for each side, however many are in it.
        for (from, side) in [(0, 0), (1, 1)] {
            let off = field.launched_off(Aim::Fighters(from, 0), side);
            assert_eq!(off.len(), 1, "{off:?}");
            assert!((f(16_000)..=f(20_000)).contains(&off[0]), "{off:?}");
        }
    }

    #[test]
    fn a_task_force_told_to_move_holds_its_fire() {
        let run = |task| {
            let ships = vec![
                group(ship(0, 1, 1_000_000), 1),
                group(ship(1, 0, 1_000_000), 2),
            ];
            let mut field = ground(&ships, 0, &[], Firing::Ticks, true);
            // Side by side.
            if let Ground::Map { map, .. } = &mut field {
                let at = map.pieces[1].place();
                map.pieces[0] = Piece::new(0, at, f(1000), map.pieces[0].range);
            }
            let lead = Lead {
                pieces: vec![0],
                tasks: vec![(1, 0, task)],
                held: [Some(0), Some(0)],
            };
            fight(ships, field, 3000, [None; 2], &lead).volleys
        };
        assert!(run(Task::Halt) > 10);
        // Only what it fired before it heard.
        assert!(run(Task::Move([0, 0])) <= 1);
    }

    #[test]
    fn an_orbital_goes_round_its_planet() {
        let mut planet = ship(0, 0, 1000);
        planet.planet = true;
        planet.retreated = true;
        let centre = [0, 0];
        let ships = vec![
            ship(0, 1, 1_000_000),
            group(ship(1, 0, 1_000_000), 2),
            planet,
        ];
        let stations = [(0, centre, station(0, 1))];
        let mut field = ground(&ships, 1, &stations, Firing::Ticks, false);
        let mut roll = Roll::new(&ships);
        roll.refresh(&ships);
        let mut ships = ships;
        let rngs = &mut [GameRng::new(1), GameRng::new(2)];
        let from = circle(centre, 0);
        let far = |p: Point| f(p[0] * p[0] + p[1] * p[1]).sqrt().trunc();
        let radius = far(from);
        let mut places = std::collections::BTreeSet::new();
        for t in (0..6000).step_by(10) {
            let [ai, rng] = rngs;
            field.advance((&ships, &[]), &roll, t);
            act(
                &mut ships,
                &mut Vec::new(),
                &mut field,
                &mut roll,
                t,
                [ai, rng],
                None,
            );
            if let Ground::Map { map, .. } = &field {
                let at = map.pieces[0].place();
                let off = far(at);
                // It has to turn first, as it starts facing another way.
                assert!((radius / 4..=radius * 2).contains(&off), "{off} at {t}");
                assert_eq!(map.pieces[0].after, None);
                places.insert(at);
            }
        }
        assert!(places.len() > 10);
    }
}
