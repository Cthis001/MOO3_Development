//! Where a battle's fighters are, and the ways they fly, when somebody
//! watches or leads it (docs/reverse-engineering/combat-and-columns.md, "The
//! ways fighters fly"). In any other battle they fly straight.

// Original functions this module covers (see
// docs/parity/function-verdicts.tsv):
// - 0x552040: A wing's looks at what it is after.
// - 0x551650: The place it makes for at its target.
// - 0x54f0f0: When it plans its way anew.
// - 0x54ef70: From one place of its way to the next.

use std::collections::BTreeMap;

use moo3_core::{Fixed, GameRng};

use crate::battle_map::{
    bearing, jittered, length, on_map, toward, Map, Point, CIRCLE, EDGE, STEP,
};
use crate::battle_ways::turned;
pub(super) use crate::battle_ways::{closes, Field};
use crate::combat::FIGHTER_SPEED;

/// Between a wing's looks (`0x551550`, 1.5) and its plans (`0x551890`, 1.0).
const LOOK_EVERY: i64 = 150;
const PLAN_EVERY: i64 = 100;
/// It makes for a place so far ahead of its target (`0x90d8c4`).
const AHEAD: i64 = 300;
/// How near a place of its way counts as there: 100 squared, five times
/// (`0x90d8b4`).
const THERE: i64 = 224;
/// With nobody in sight a wing goes to a place rolled as one roll below this
/// less another, each way, and to the next from so near (`0x551a00`).
const WANDER: i64 = 22_666;
const WANDERED: i64 = 1_700;

/// The fighters that left a piece at one time.
pub(super) type Key = (usize, i64);

/// A wing's way to its goal.
#[derive(Debug, Clone, Default)]
struct Way {
    places: Vec<Point>,
    /// The one it makes for.
    next: usize,
    /// It has been told to go there.
    told: bool,
    plan_at: i64,
    plans: u32,
    /// What [`Field::way`] left in the second place of its list, once it has
    /// planned.
    second: Option<Point>,
}

/// Where the fighters that left a piece at one time are, all together.
#[derive(Debug, Clone)]
pub(super) struct Wing {
    pub at: [Fixed; 2],
    pub heading: i64,
    /// It turns as the original's do ([`turned`]). Until network protocol 79
    /// it turned in an arc from the start.
    today: bool,
    look_at: i64,
    goal: [Fixed; 2],
    /// Nobody is in sight, and it flies about.
    wanders: bool,
    way: Option<Way>,
    /// Where it is told to go, and whether that is the end of its way, where
    /// it slows down.
    to: Option<(Point, bool)>,
}

/// What a wing is after: where that is, how it faces and how fast it goes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mark {
    pub at: [Fixed; 2],
    pub heading: i64,
    pub speed: Fixed,
}

impl Wing {
    fn new(at: [Fixed; 2], heading: i64, today: bool, t: i64) -> Self {
        Self {
            at,
            heading,
            today,
            look_at: t,
            goal: at,
            wanders: false,
            way: None,
            to: None,
        }
    }

    /// Whether it looks at what it is after at `t`, and then when again.
    pub(super) fn looks(&mut self, t: i64, rng: &mut GameRng) -> bool {
        if self.look_at > t {
            return false;
        }
        self.look_at = t + jittered(LOOK_EVERY, rng);
        true
    }

    /// After `mark` from now on (`0x551650`): it makes for a place ahead of
    /// it, and further on for as long as it takes to get there.
    pub(super) fn chase(&mut self, mark: Mark) {
        self.wanders = false;
        let ahead = |by: Fixed| {
            let d = toward(mark.heading, by);
            [mark.at[0] + d[0], mark.at[1] + d[1]]
        };
        let hold = Fixed::from_int(AHEAD);
        let mut goal = ahead(hold);
        if mark.speed > Fixed::ZERO {
            for _ in 0..3 {
                let way = length([goal[0] - self.at[0], goal[1] - self.at[1]]);
                let takes = way.checked_div(FIGHTER_SPEED).unwrap_or(Fixed::ZERO);
                goal = ahead(hold + takes * mark.speed);
            }
        }
        let edge = Fixed::from_int(EDGE);
        let off = goal.iter().any(|&v| v > edge || v < Fixed::ZERO - edge);
        self.goal = if off { mark.at } else { goal };
        self.way.get_or_insert_with(Way::default);
    }

    /// With nobody in sight it flies about.
    pub(super) fn wander(&mut self, rng: &mut GameRng) {
        let off = length([self.goal[0] - self.at[0], self.goal[1] - self.at[1]]);
        if !self.wanders || off < Fixed::from_int(WANDERED) {
            let mut roll = || rng.range_i64(0, WANDER) - rng.range_i64(0, WANDER);
            self.goal = [roll(), roll()].map(Fixed::from_int);
            self.wanders = true;
        }
        self.way.get_or_insert_with(Way::default);
    }

    fn place(&self) -> Point {
        self.at.map(Fixed::floor)
    }

    /// Plan its way, or go on to the next place of it. `last` is as in
    /// [`Wings`].
    fn steer(&mut self, field: &Field, last: &mut Point, t: i64, rng: &mut GameRng) {
        let (here, goal) = (self.place(), on_map(self.goal).map(Fixed::floor));
        let Some(way) = &mut self.way else {
            return;
        };
        if way.plan_at <= t || way.places.is_empty() {
            way.plan_at = t + jittered(PLAN_EVERY, rng);
            // Every second plan starts it on the new way. The others leave it
            // making for where it was, and count from there.
            if way.plans % 2 == 0 {
                (way.next, way.told) = (0, false);
            }
            way.plans += 1;
            // A new list lies where an older one may have, and half the time
            // what that held is still there (26 of 58 at Tania).
            let second = way.second.get_or_insert_with(|| {
                if field.leftovers && rng.range_i64(0, 2) == 0 {
                    *last
                } else {
                    [0, 0]
                }
            });
            way.places = field.way(here, goal, second);
            if let Some(&p) = way.places.get(1) {
                *last = p;
            }
        }
        if let Some(&p) = way.places.get(way.next) {
            let off = (p[0] - here[0]).pow(2) + (p[1] - here[1]).pow(2);
            if off <= THERE * THERE || !way.told {
                way.next += usize::from(way.told);
                way.told = true;
                if let Some(&p) = way.places.get(way.next) {
                    self.to = Some((p, way.next + 1 == way.places.len()));
                }
            }
        }
        if way.next >= way.places.len() {
            self.way = None;
        }
    }

    /// A step on (`0x532bc0`). It turns twice as many steps of the circle in
    /// a second as it moves, and slows down as it gets to the end of its way.
    fn fly(&mut self) {
        let Some((to, end)) = self.to else {
            return;
        };
        let to = to.map(Fixed::from_int);
        let off = [to[0] - self.at[0], to[1] - self.at[1]];
        let far = length(off);
        let one = Fixed::from_int(1);
        if far <= one {
            self.at = to;
            return;
        }
        let speed = if end {
            far.min(FIGHTER_SPEED)
        } else {
            FIGHTER_SPEED
        };
        let stride = (speed * Fixed::from_int(STEP)).div_int(100);
        if stride >= far {
            self.at = to;
            return;
        }
        let turn = (bearing(off) - self.heading).rem_euclid(CIRCLE);
        let most = (stride * Fixed::from_int(2)).trunc().max(0x40);
        self.heading = if self.today {
            turned(self.heading, bearing(off), most)
        } else if turn.min(CIRCLE - turn) <= most {
            bearing(off)
        } else if turn <= CIRCLE / 2 {
            (self.heading + most).rem_euclid(CIRCLE)
        } else {
            (self.heading - most).rem_euclid(CIRCLE)
        };
        let ahead = toward(self.heading, stride);
        self.at = on_map([self.at[0] + ahead[0], self.at[1] + ahead[1]]);
    }

    /// A tenth of a second goes by.
    pub(super) fn step(&mut self, field: &Field, last: &mut Point, t: i64, rng: &mut GameRng) {
        self.steer(field, last, t, rng);
        self.fly();
    }
}

/// All the wings of a battle.
#[derive(Debug, Clone)]
pub(super) struct Wings {
    /// The planets and moons, and how far round they close the way.
    pub bodies: Vec<(Point, i64)>,
    /// As in [`Field`]; and task forces stand in the way where their
    /// [`Self::ships`] are.
    pub leftovers: bool,
    /// The second place of the last way planned that had one.
    pub last: Point,
    /// Where the ships of each piece are, taken together. They fly to their
    /// places by themselves (`0x528cb0`), so in a moving task force they are a
    /// second's way behind it, and what stands in a way is the middle of the
    /// ships (`0x5af6a0`, `0x532de0`), not the task force's own.
    pub ships: Vec<[Fixed; 2]>,
    /// Dice of their own, so that filming a battle changes nothing in it.
    pub rng: GameRng,
    pub all: BTreeMap<Key, Wing>,
}

impl Wings {
    pub(super) fn new(bodies: Vec<(Point, i64)>, rng: GameRng) -> Self {
        Self {
            bodies,
            leftovers: true,
            last: [0, 0],
            ships: Vec::new(),
            rng,
            all: BTreeMap::new(),
        }
    }

    /// A tenth of a second goes by for the ships.
    pub(super) fn trail(&mut self, map: &Map) {
        let places = map.pieces.iter().map(|p| p.place().map(Fixed::from_int));
        if self.ships.len() != map.pieces.len() {
            self.ships = places.collect();
            return;
        }
        for (ship, place) in self.ships.iter_mut().zip(places) {
            for k in 0..2 {
                ship[k] += ((place[k] - ship[k]) * Fixed::from_int(STEP)).div_int(100);
            }
        }
    }

    /// Fighters leave piece `from` at `t`.
    pub(super) fn launch(&mut self, map: &Map, from: usize, t: i64) {
        let p = &map.pieces[from];
        self.all
            .entry((from, t))
            .or_insert_with(|| Wing::new(p.exactly(), p.raw_heading(), map.has_ways(), t));
    }
}

/// How far a place is from a piece's middle.
pub(super) fn off(map: &Map, at: [Fixed; 2], p: usize) -> Fixed {
    let q = map.pieces[p].exactly();
    length([q[0] - at[0], q[1] - at[1]])
}

/// What a wing after `aim` has to know of a piece.
pub(super) fn mark(map: &Map, p: usize) -> Mark {
    let q = &map.pieces[p];
    Mark {
        at: q.exactly(),
        heading: q.heading(),
        speed: q.speed(),
    }
}

/// The wing another one is after.
pub(super) fn mark_of(wing: &Wing) -> Mark {
    Mark {
        at: wing.at,
        heading: wing.heading,
        speed: FIGHTER_SPEED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_map::Piece;

    fn long(from: Point, way: &[Point]) -> f64 {
        let all: Vec<Point> = std::iter::once(from).chain(way.iter().copied()).collect();
        let far = |p: &[Point]| ((p[0][0] - p[1][0]) as f64).hypot((p[0][1] - p[1][1]) as f64);
        all.windows(2).map(far).sum()
    }

    /// Ways read out of the running original at Tania.
    #[test]
    fn the_ways_are_the_originals() {
        let bodies = [([0, 0], closes(6))];
        let field = |forces| Field {
            bodies: &bodies,
            forces,
            leftovers: true,
        };
        // To a fleet beside the planet, seen from this side: straight at it,
        // to the cell nearest the place ahead of it.
        let fleet = [[4_675, 0]];
        let way = field(&fleet).way([21_741, -19_228], [4_854, 241], &mut [0, 0]);
        assert_eq!(way, [[4_800, 0]]);
        // To the planet itself: round to an open cell near it.
        let from = [28_607, -25_600];
        let way = field(&fleet).way(from, [179, 241], &mut [0, 0]);
        let end = way[way.len() - 1];
        assert!(end == [1_200, 1_200] || end == [1_800, 600], "{way:?}");
        // To a fleet behind the planet.
        let from = [-31_875, 0];
        let way = field(&[]).way(from, [4_854, 241], &mut [0, 0]);
        assert!(way.len() > 2, "{way:?}");
        // It may end a cell short, so against straight ahead to that.
        let more = long(from, &way) - long(from, &way[way.len() - 1..]);
        assert!((300.0..4_000.0).contains(&more), "{more} {way:?}");
        for p in &way {
            assert!(p[0] * p[0] + p[1] * p[1] >= closes(6).pow(2), "{way:?}");
        }
    }

    /// Three ways to a fleet that flies off, read out of the running original
    /// at Tania. The end is a cell off, and what stood second in the list
    /// before comes first: nothing yet, so the middle of the map, or a place of
    /// the way before.
    #[test]
    fn a_way_of_one_cell_starts_with_a_leftover() {
        let bodies = [([0, 0], closes(6))];
        let ways = [
            (
                [10_972, 5_570],
                [11_024, 6_180],
                [10_550, 5_472],
                [0, 0],
                [10_800, 5_400],
            ),
            (
                [-1_957, -6_201],
                [-1_798, -6_350],
                [-1_687, -6_260],
                [0, 0],
                [-1_800, -6_000],
            ),
            (
                [960, 3_101],
                [939, 3_418],
                [913, 3_449],
                [600, 3_000],
                [1_200, 3_000],
            ),
        ];
        for (from, goal, fleet, before, cell) in ways {
            let way = |leftovers| {
                let field = Field {
                    bodies: &bodies,
                    forces: &[fleet],
                    leftovers,
                };
                let mut second = before;
                let way = field.way(from, goal, &mut second);
                assert_eq!(second, cell);
                way
            };
            assert_eq!(way(true), [before, cell]);
            assert_eq!(way(false), [cell, cell]);
        }
    }

    /// The ships of a task force under way are a second behind it, and catch
    /// up when it stands.
    #[test]
    fn ships_trail_their_force_by_a_second() {
        let piece = |x| Piece::new(0, [x, 0], Fixed::from_int(5), 0);
        let mut map = Map::new(vec![piece(0)]);
        let mut wings = Wings::new(Vec::new(), GameRng::new(1));
        wings.trail(&map);
        assert_eq!(wings.ships, [[Fixed::ZERO; 2]]);
        for k in 1..=100 {
            map.pieces[0] = piece(k * 40);
            wings.trail(&map);
        }
        // 400 a second.
        let behind = 4_000 - wings.ships[0][0].floor();
        assert!((355..=365).contains(&behind), "{behind}");
        for _ in 0..100 {
            wings.trail(&map);
        }
        assert!(4_000 - wings.ships[0][0].floor() <= 1);
    }

    fn mark_at(at: Point, speed: i64) -> Mark {
        Mark {
            at: at.map(Fixed::from_int),
            heading: crate::battle_map::START_HEADING,
            speed: Fixed::from_int(speed),
        }
    }

    /// When a wing from `from` is within 2180 of a fleet at `to`.
    fn arrives(from: Point, to: Point, bodies: &[(Point, i64)]) -> i64 {
        let mut rng = GameRng::new(7);
        let mut wing = Wing::new(from.map(Fixed::from_int), 0, true, 0);
        for t in (0..6_000).step_by(STEP as usize) {
            if wing.looks(t, &mut rng) {
                wing.chase(mark_at(to, 0));
            }
            let forces = [to];
            let field = Field {
                bodies,
                forces: &forces,
                leftovers: true,
            };
            wing.step(&field, &mut [0, 0], t, &mut rng);
            let at = wing.place();
            for &(c, r) in bodies {
                let off = (at[0] - c[0]).pow(2) + (at[1] - c[1]).pow(2);
                assert!(off > (r * 7 / 10).pow(2), "{at:?} is in a planet");
            }
            if (at[0] - to[0]).pow(2) + (at[1] - to[1]).pow(2) <= 2_180 * 2_180 {
                return t;
            }
        }
        panic!("it never got there");
    }

    #[test]
    fn a_planet_in_the_way_makes_a_wing_late() {
        let (from, to) = ([-31_875, 0], [4_675, 0]);
        let straight = (36_550 - 2_180) * 100 / 2_171;
        let clear = arrives(from, to, &[]);
        assert!((0..150).contains(&(clear - straight)), "{clear} {straight}");
        let round = arrives(from, to, &[([0, 0], closes(6))]);
        assert!(round > clear + 20, "{round} {clear}");
    }

    #[test]
    fn it_slows_down_at_the_end_of_its_way() {
        let mut rng = GameRng::new(7);
        let mut wing = Wing::new([Fixed::ZERO; 2], 0, true, 0);
        wing.chase(mark_at([0, 6_000], 0));
        let field = Field {
            bodies: &[],
            forces: &[],
            leftovers: true,
        };
        let mut far = Vec::new();
        for t in (0..800).step_by(STEP as usize) {
            wing.step(&field, &mut [0, 0], t, &mut rng);
            let p = wing.place();
            far.push((p[0] as f64).hypot(p[1] as f64 - 6_000.0));
        }
        assert!(far[30] > 200.0 && far[79] < 200.0, "{far:?}");
    }
}
