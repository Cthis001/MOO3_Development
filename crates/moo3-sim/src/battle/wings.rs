//! Where a battle's fighters are, and the ways they fly, when somebody
//! watches or leads it (docs/reverse-engineering/combat-and-columns.md, "The
//! ways fighters fly"). In any other battle they fly straight.

// Original functions this module covers (see
// docs/parity/function-verdicts.tsv):
// - 0x552040: A wing's looks at what it is after.
// - 0x551650: The place it makes for at its target.
// - 0x54f0f0: When it plans its way anew.
// - 0x54ef70: From one place of its way to the next.
// - 0x5adf20: The search for a way round the planets.
// - 0x5ae890: Only the places needed to see from one to the next.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use moo3_core::{Fixed, GameRng};

use super::tactics::jittered;
use crate::battle_map::{
    bearing, length, on_map, snap, toward, Map, Point, CELL, CIRCLE, EDGE, PATH_PAD, STEP,
};
use crate::combat::FIGHTER_SPEED;

/// Between a wing's looks (`0x551550`, 1.5) and its plans (`0x551890`, 1.0).
const LOOK_EVERY: i64 = 150;
const PLAN_EVERY: i64 = 100;
/// It makes for a place so far ahead of its target (`0x90d8c4`).
const AHEAD: i64 = 300;
/// How near a place of its way counts as there: 100 squared, five times
/// (`0x90d8b4`).
const THERE: i64 = 224;
/// How far from its middle a task force and a planet are in the way of a
/// straight line (`0x5af5b0`, `0x5af4d0`), and how far less a planet closes.
const FORCE_BLOCKS: i64 = 1_800;
const RING: i64 = 1_000;
/// With nobody in sight a wing goes to a place rolled as one roll below this
/// less another, each way, and to the next from so near (`0x551a00`).
const WANDER: i64 = 22_666;
const WANDERED: i64 = 1_700;

/// The fighters that left a piece at one time.
pub(super) type Key = (usize, i64);

/// How far round its middle a body of `size` closes the way (`0x5af4d0`: 5
/// for each point across, 17 a size).
pub(super) fn closes(size: u8) -> i64 {
    1_000 + 5 * 17 * i64::from(size)
}

/// What stands in the way: planets with how far round they close it, and
/// task forces.
pub(super) struct Field<'a> {
    pub bodies: &'a [(Point, i64)],
    pub forces: &'a [Point],
}

impl Field<'_> {
    /// Whether anything stands between two places. What is nearest to one of
    /// the ends does not count (`0x5aef10`).
    fn blocks(&self, a: Point, b: Point) -> bool {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = i128::from(d[0] * d[0] + d[1] * d[1]);
        if long == 0 {
            return false;
        }
        let bodies = self.bodies.iter().map(|&(c, r)| (c, r + RING));
        let forces = self.forces.iter().map(|&c| (c, FORCE_BLOCKS));
        bodies.chain(forces).any(|(c, r)| {
            let f = [c[0] - a[0], c[1] - a[1]];
            let along = i128::from(f[0] * d[0] + f[1] * d[1]);
            // The distance from the line, squared, times its length squared.
            let off = i128::from(f[0] * d[1] - f[1] * d[0]);
            (0..=long).contains(&along) && off * off <= i128::from(r * r) * long
        })
    }

    /// The way from `from` to `to`: cells of 600, from the one nearest to
    /// where it starts. Only planets close cells to fighters, and all the
    /// others cost the same; a turn costs half a cell. The search runs from
    /// the end to the start, and with every second cell kept from the start
    /// it may end a cell short, as the original's does.
    pub(super) fn way(&self, from: Point, to: Point) -> Vec<Point> {
        let axis = |i: usize| {
            let lo = from[i].min(to[i]) - PATH_PAD;
            let hi = from[i].max(to[i]) + PATH_PAD;
            (snap(lo), (hi - lo + CELL - 1) / CELL)
        };
        let ((x0, w), (y0, h)) = (axis(0), axis(1));
        let at = |k: i64| [x0 + k % w * CELL, y0 + k / w * CELL];
        let mut open = vec![true; (w * h) as usize];
        for &(c, r) in self.bodies {
            let span = |mid: i64, zero: i64, n: i64| {
                let near = |v: i64| ((v - zero) / CELL).clamp(0, n - 1);
                near(mid - r)..=near(mid + r)
            };
            for y in span(c[1], y0, h) {
                for x in span(c[0], x0, w) {
                    let p = at(y * w + x);
                    let off = [p[0] - c[0], p[1] - c[1]];
                    if off[0] * off[0] + off[1] * off[1] < r * r {
                        open[(y * w + x) as usize] = false;
                    }
                }
            }
        }
        let nearest = |p: Point| {
            let off = |&k: &i64| {
                let c = at(k);
                (c[0] - p[0]).pow(2) + (c[1] - p[1]).pow(2)
            };
            (0..w * h).filter(|&k| open[k as usize]).min_by_key(off)
        };
        let (Some(start), Some(end)) = (nearest(from), nearest(to)) else {
            return vec![to];
        };
        if !self.blocks(at(start), at(end)) {
            return vec![at(end)];
        }
        // In halves of a cell.
        let guess = |k: i64| 2 * ((k % w - start % w).abs() + (k / w - start / w).abs());
        let mut best = vec![(i64::MAX, None::<(i64, usize)>); open.len()];
        let mut done = vec![false; open.len()];
        let mut queue = BinaryHeap::from([Reverse((guess(end), 0, end))]);
        let mut order = 0;
        best[end as usize].0 = 0;
        const STEPS: [Point; 8] = [
            [-1, -1],
            [0, -1],
            [1, -1],
            [-1, 0],
            [1, 0],
            [-1, 1],
            [0, 1],
            [1, 1],
        ];
        while let Some(Reverse((_, _, k))) = queue.pop() {
            if k == start {
                break;
            }
            if std::mem::replace(&mut done[k as usize], true) {
                continue;
            }
            let (so_far, came) = best[k as usize];
            for (d, step) in STEPS.iter().enumerate() {
                let (x, y) = (k % w + step[0], k / w + step[1]);
                if !(0..w).contains(&x) || !(0..h).contains(&y) {
                    continue;
                }
                let m = y * w + x;
                if !open[m as usize] || done[m as usize] {
                    continue;
                }
                let turns = came.is_some_and(|(_, was)| was != d);
                let cost = so_far + if turns { 3 } else { 2 };
                if cost <= best[m as usize].0 {
                    best[m as usize] = (cost, Some((k, d)));
                    order += 1;
                    queue.push(Reverse((cost + guess(m), order, m)));
                }
            }
        }
        if best[start as usize].1.is_none() {
            return vec![at(end)];
        }
        let cells = std::iter::successors(Some(start), |&k| Some(best[k as usize].1?.0));
        let points: Vec<Point> = cells.step_by(2).map(at).collect();
        // It starts with the second of them (`0x5ae890` reads `+0xc`), some
        // 1200 ahead, so that planning anew never turns a wing back.
        let ahead = points.get(1).or(points.first());
        let mut last = ahead.copied().unwrap_or(to);
        let mut kept = vec![last];
        for pair in points.windows(2) {
            if self.blocks(last, pair[1]) {
                last = pair[0];
                kept.push(last);
            }
        }
        kept.extend(points.last());
        kept
    }
}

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
}

/// Where the fighters that left a piece at one time are, all together.
#[derive(Debug, Clone)]
pub(super) struct Wing {
    pub at: [Fixed; 2],
    pub heading: i64,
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
    fn new(at: [Fixed; 2], heading: i64, t: i64) -> Self {
        Self {
            at,
            heading,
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

    /// Plan its way, or go on to the next place of it.
    fn steer(&mut self, field: &Field, t: i64, rng: &mut GameRng) {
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
            way.places = field.way(here, goal);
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
        self.heading = if turn.min(CIRCLE - turn) <= most {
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
    pub(super) fn step(&mut self, field: &Field, t: i64, rng: &mut GameRng) {
        self.steer(field, t, rng);
        self.fly();
    }
}

/// All the wings of a battle.
#[derive(Debug, Clone)]
pub(super) struct Wings {
    /// The planets and moons, and how far round they close the way.
    pub bodies: Vec<(Point, i64)>,
    /// Dice of their own, so that filming a battle changes nothing in it.
    pub rng: GameRng,
    pub all: BTreeMap<Key, Wing>,
}

impl Wings {
    pub(super) fn new(bodies: Vec<(Point, i64)>, rng: GameRng) -> Self {
        Self {
            bodies,
            rng,
            all: BTreeMap::new(),
        }
    }

    /// Fighters leave piece `from` at `t`.
    pub(super) fn launch(&mut self, map: &Map, from: usize, t: i64) {
        let p = &map.pieces[from];
        self.all
            .entry((from, t))
            .or_insert_with(|| Wing::new(p.exactly(), p.heading(), t));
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
        };
        // To a fleet beside the planet, seen from this side: straight at it,
        // to the cell nearest the place ahead of it.
        let fleet = [[4_675, 0]];
        let way = field(&fleet).way([21_741, -19_228], [4_854, 241]);
        assert_eq!(way, [[4_800, 0]]);
        // To the planet itself: round to an open cell near it.
        let from = [28_607, -25_600];
        let way = field(&fleet).way(from, [179, 241]);
        let end = way[way.len() - 1];
        assert!(end == [1_200, 1_200] || end == [1_800, 600], "{way:?}");
        // To a fleet behind the planet.
        let from = [-31_875, 0];
        let way = field(&[]).way(from, [4_854, 241]);
        assert!(way.len() > 2, "{way:?}");
        // It may end a cell short, so against straight ahead to that.
        let more = long(from, &way) - long(from, &way[way.len() - 1..]);
        assert!((300.0..4_000.0).contains(&more), "{more} {way:?}");
        for p in &way {
            assert!(p[0] * p[0] + p[1] * p[1] >= closes(6).pow(2), "{way:?}");
        }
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
        let mut wing = Wing::new(from.map(Fixed::from_int), 0, 0);
        for t in (0..6_000).step_by(STEP as usize) {
            if wing.looks(t, &mut rng) {
                wing.chase(mark_at(to, 0));
            }
            let forces = [to];
            let field = Field {
                bodies,
                forces: &forces,
            };
            wing.step(&field, t, &mut rng);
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
        let mut wing = Wing::new([Fixed::ZERO; 2], 0, 0);
        wing.chase(mark_at([0, 6_000], 0));
        let field = Field {
            bodies: &[],
            forces: &[],
        };
        let mut far = Vec::new();
        for t in (0..800).step_by(STEP as usize) {
            wing.step(&field, t, &mut rng);
            let p = wing.place();
            far.push((p[0] as f64).hypot(p[1] as f64 - 6_000.0));
        }
        assert!(far[30] > 200.0 && far[79] < 200.0, "{far:?}");
    }
}
