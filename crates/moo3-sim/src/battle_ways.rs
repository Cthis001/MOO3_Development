//! The ways task forces and fighters take in a space battle
//! (docs/reverse-engineering/combat-and-columns.md, "The ways task forces
//! fly").

// Original functions this module covers (see
// docs/parity/function-verdicts.tsv):
// - 0x532a90: How far there is to turn.
// - 0x54fd40: Where a task force makes for at its target.
// - 0x54fe50: The place it was given there.
// - 0x5500c0: The place beside its target.
// - 0x54f0f0: When it plans its way anew.
// - 0x54ef70: From one place of its way to the next.
// - 0x5afe00: The cells a way is looked for on.
// - 0x5b0150: The same cells used again.
// - 0x5b0680: What closes cells and makes them dearer.
// - 0x5b1100: Whether anything stands in a straight line.
// - 0x5adf20: The search for a way round.
// - 0x5ae890: Only the places needed to see from one to the next.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use moo3_core::{Fixed, GameRng};

use crate::battle_map::{
    bearing, jittered, length, on_map, snap, toward, Point, CELL, CIRCLE, PATH_PAD, STEP,
};

/// How far from its middle a task force closes the way for another, and how
/// far it is in the way of a straight line (`0x5af5b0`).
const FORCE_CLOSES: i64 = 1_200;
const FORCE_BLOCKS: i64 = 1_800;
/// How much further out than it closes a planet is in the way (`0x5af4d0`).
const RING: i64 = 1_000;
/// What a cell that near a task force and a planet costs more.
const NEAR_FORCE: i64 = 90;
const NEAR_BODY: i64 = 100;
/// One that flies along, facing within so much of the way it does itself, is
/// nothing to go round (`0x3df`).
const ALONG: i64 = 991;
/// Between a task force's plans, and between its looks at its target
/// (`0x54ea10`, `0x54fb20`: 2.5), and either in a battle nobody plays (5.0).
pub(crate) const EVERY_PLAYED: i64 = 250;
pub(crate) const EVERY_UNPLAYED: i64 = 500;
/// How near a place of its way counts as there.
const THERE: i64 = 100;
/// It keeps its place at a target that moves until it is so near to it
/// (`0x90d8b8`).
const NEAR_GOAL: i64 = 1_700;
/// The box a way is looked for in grows up to so many times.
const TRIES: i64 = 4;

/// The heading a battle starts with. It is a whole circle and more too far
/// round, and [`turned`] finds less than nothing to turn from there: whoever
/// moves first faces its goal at once.
pub(crate) const START: i64 = 31_937;

/// How far round its middle a body of `size` closes the way (`0x5af4d0`: 5
/// for each point across, 17 a size).
pub(crate) fn closes(size: u8) -> i64 {
    1_000 + 5 * 17 * i64::from(size)
}

/// How far it is from heading `from` to `to`, and which way round, by the
/// original's sums (`0x532a90`). Headings to go to run from -2048 to 6143,
/// and those had are not brought back into the circle, so this can be less
/// than nothing.
fn to_turn(from: i64, to: i64) -> (i64, i64) {
    let (straight, way) = if from < to {
        (to - from, 1)
    } else {
        (from - to, -1)
    };
    let round = CIRCLE - straight;
    // Going down wins only when it is shorter.
    if round < straight || (way < 0 && round == straight) {
        (round, -way)
    } else {
        (straight, way)
    }
}

/// The heading of one that faced `from` and turns toward `to` by at most
/// `most` (`0x532bc0`).
pub(crate) fn turned(from: i64, to: i64, most: i64) -> i64 {
    let to = (to + CIRCLE / 4).rem_euclid(CIRCLE) - CIRCLE / 4;
    let (left, way) = to_turn(from, to);
    if left < 0x40 {
        to
    } else {
        from + way * left.min(most)
    }
}

/// Another task force, as one that plans its way finds it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Other {
    pub at: Point,
    /// As it is kept, not brought back into the circle.
    pub heading: i64,
    pub speed: Fixed,
    pub moves: bool,
}

/// What stands in the way: planets with how far round they close it, and
/// task forces.
pub(crate) struct Field<'a> {
    pub bodies: &'a [(Point, i64)],
    pub forces: &'a [Point],
    /// A way of one cell starts with what its list held second before
    /// ([`Self::over`]). Otherwise it is that cell twice, as until network
    /// protocol 84. For task forces it stays so: none was ever seen to have
    /// such a way.
    pub leftovers: bool,
}

/// The cells a way is looked for on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Cells {
    from: Point,
    wide: i64,
    high: i64,
    /// What each costs, 0 for those closed.
    cost: Vec<i64>,
}

impl Cells {
    /// A box around two places, `pad` wider all round.
    fn around(a: Point, b: Point, pad: i64) -> Self {
        let axis = |i: usize| {
            let lo = a[i].min(b[i]) - pad;
            let hi = a[i].max(b[i]) + pad;
            (snap(lo), (hi - lo + CELL - 1) / CELL)
        };
        let ((x, wide), (y, high)) = (axis(0), axis(1));
        Self {
            from: [x, y],
            wide,
            high,
            cost: vec![1; (wide * high) as usize],
        }
    }

    fn at(&self, k: i64) -> Point {
        [
            self.from[0] + k % self.wide * CELL,
            self.from[1] + k / self.wide * CELL,
        ]
    }

    /// Close the cells within `closed` of `mid`, and make those within `near`
    /// dearer by `more`.
    fn mark(&mut self, mid: Point, (closed, near, more): (i64, i64, i64)) {
        let span = |i: usize, n: i64| {
            let cell = |v: i64| (v - self.from[i]).div_euclid(CELL);
            cell(mid[i] - near).max(0)..=cell(mid[i] + near).min(n - 1)
        };
        let (xs, ys) = (span(0, self.wide), span(1, self.high));
        for y in ys {
            for x in xs.clone() {
                let k = y * self.wide + x;
                let p = self.at(k);
                let off = (p[0] - mid[0]).pow(2) + (p[1] - mid[1]).pow(2);
                let cost = &mut self.cost[k as usize];
                if off < closed * closed {
                    *cost = 0;
                } else if off < near * near && *cost > 0 {
                    *cost += more;
                }
            }
        }
    }

    /// The open cell nearest a place (`0x5b0dc0`).
    fn nearest(&self, p: Point) -> Option<i64> {
        let off = |&k: &i64| {
            let c = self.at(k);
            (c[0] - p[0]).pow(2) + (c[1] - p[1]).pow(2)
        };
        (0..self.wide * self.high)
            .filter(|&k| self.cost[k as usize] > 0)
            .min_by_key(off)
    }

    /// Whether a place is among them.
    fn has(&self, p: Point) -> bool {
        let within = |i: usize, n: i64| (0..n * CELL).contains(&(snap(p[i]) - self.from[i]));
        within(0, self.wide) && within(1, self.high)
    }

    /// The cells from `start` to `end`: a step costs its cell, and half as
    /// much again when it turns, and the guess is the cells left across and
    /// up. The search runs from the end to the start.
    fn search(&self, start: i64, end: i64) -> Option<Vec<i64>> {
        let w = self.wide;
        // In halves of a cell.
        let guess = |k: i64| 2 * ((k % w - start % w).abs() + (k / w - start / w).abs());
        let mut best = vec![(i64::MAX, None::<(i64, usize)>); self.cost.len()];
        let mut done = vec![false; self.cost.len()];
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
                if !(0..w).contains(&x) || !(0..self.high).contains(&y) {
                    continue;
                }
                let m = y * w + x;
                let cell = self.cost[m as usize];
                if cell == 0 || done[m as usize] {
                    continue;
                }
                let turns = came.is_some_and(|(_, was)| was != d);
                let cost = so_far + cell * if turns { 3 } else { 2 };
                if cost <= best[m as usize].0 {
                    best[m as usize] = (cost, Some((k, d)));
                    order += 1;
                    queue.push(Reverse((cost + guess(m), order, m)));
                }
            }
        }
        best[start as usize].1?;
        let cells = std::iter::successors(Some(start), |&k| Some(best[k as usize].1?.0));
        Some(cells.collect())
    }
}

impl Field<'_> {
    /// Whether anything stands between two places. What is nearest to one of
    /// the ends does not count (`0x5aef10`).
    fn blocks(&self, a: Point, b: Point) -> bool {
        let bodies = self.bodies.iter().map(|&(c, r)| (c, r + RING));
        let forces = self.forces.iter().map(|&c| (c, FORCE_BLOCKS));
        bodies.chain(forces).any(|(c, r)| crosses(a, b, c, r))
    }

    /// The way from `from` to `to` for fighters: cells of 600, from the one
    /// nearest to where it starts. Only planets close cells to them, and all
    /// the others cost the same. With every second cell kept from the start
    /// it may end a cell short, as the original's does. `second` is as in
    /// [`Self::over`].
    pub(crate) fn way(&self, from: Point, to: Point, second: &mut Point) -> Vec<Point> {
        let mut cells = Cells::around(from, to, PATH_PAD);
        for &(c, r) in self.bodies {
            cells.mark(c, (r, r, 0));
        }
        let (Some(start), Some(end)) = (cells.nearest(from), cells.nearest(to)) else {
            return vec![to];
        };
        self.over(&cells, (start, end), second)
            .unwrap_or_else(|| vec![cells.at(end)])
    }

    /// The way over `cells`, straight when nothing stands in it. `second` is
    /// what the list the way is kept in held last in its second place:
    /// nothing clears it.
    fn over(
        &self,
        cells: &Cells,
        (start, end): (i64, i64),
        second: &mut Point,
    ) -> Option<Vec<Point>> {
        if !self.blocks(cells.at(start), cells.at(end)) {
            return Some(vec![cells.at(end)]);
        }
        let found = cells.search(start, end)?;
        let points: Vec<Point> = found.into_iter().step_by(2).map(|k| cells.at(k)).collect();
        // It starts with the second of them (`0x5ae890` reads `+0xc`), some
        // 1200 ahead, so that planning anew never turns it back. When the end
        // is no more than a cell off there is only the first, and the original
        // reads past the end of its list.
        let ahead = match points.get(1) {
            None if self.leftovers => Some(&*second),
            None => points.first(),
            ahead => ahead,
        };
        let mut last = *ahead?;
        let mut kept = vec![last];
        for pair in points.windows(2) {
            if self.blocks(last, pair[1]) {
                last = pair[0];
                kept.push(last);
            }
        }
        kept.extend(points.last());
        *second = kept[1];
        Some(kept)
    }

    /// The way of a task force that faces `heading` and does `speed`, among
    /// `others`. Task forces close cells too, but for those that fly along
    /// with it. `was` are the cells of the plan before: those closed then stay
    /// closed, and are closed still for the next.
    fn way_among(
        &self,
        [from, to]: [Point; 2],
        (heading, speed): (i64, Fixed),
        others: &[Other],
        was: &mut Option<Cells>,
    ) -> Vec<Point> {
        let along = |o: &&Other| {
            let apart = (heading - o.heading).abs();
            apart.min(CIRCLE - apart) < ALONG && o.speed == speed && o.moves
        };
        let mark = |cells: &mut Cells| {
            for &(c, r) in self.bodies {
                cells.mark(c, (r, r + RING, NEAR_BODY));
            }
            for o in others.iter().filter(|o| !along(o)) {
                cells.mark(o.at, (FORCE_CLOSES, FORCE_BLOCKS, NEAR_FORCE));
            }
        };
        let old = was.take().filter(|c| c.has(from) && c.has(to));
        let again = old.map(|mut c| {
            for cost in &mut c.cost {
                *cost = (*cost).min(1);
            }
            c
        });
        let mut straight = to;
        let boxes = (1..=TRIES).map(|n| Cells::around(from, to, PATH_PAD * n));
        for mut cells in again.into_iter().chain(boxes) {
            mark(&mut cells);
            let ends = (cells.nearest(from), cells.nearest(to));
            if let (Some(start), Some(end)) = ends {
                straight = cells.at(end);
                if let Some(way) = self.over(&cells, (start, end), &mut [0, 0]) {
                    *was = Some(cells);
                    return way;
                }
            }
        }
        vec![straight]
    }
}

/// Whether the line from `a` to `b` comes within `r` of `c` between its ends
/// (`0x5aef10`).
pub(crate) fn crosses(a: Point, b: Point, c: Point, r: i64) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    let long = i128::from(d[0] * d[0] + d[1] * d[1]);
    if long == 0 {
        return false;
    }
    let f = [c[0] - a[0], c[1] - a[1]];
    let along = i128::from(f[0] * d[0] + f[1] * d[1]);
    // The distance from the line, squared, times its length squared.
    let off = i128::from(f[0] * d[1] - f[1] * d[0]);
    (0..=long).contains(&along) && off * off <= i128::from(r * r) * long
}

/// A task force's way to its goal.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Way {
    places: Vec<Point>,
    /// The one it makes for.
    next: usize,
    /// It has been told to go there.
    told: bool,
    plan_at: i64,
    plans: u32,
    cells: Option<Cells>,
}

/// Where a task force after an enemy goes.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Course {
    look_at: i64,
    /// Its place at the enemy.
    goal: Option<[Fixed; 2]>,
    way: Option<Way>,
    /// Where it is told to go, and whether that is the end of its way, where
    /// it slows down.
    to: Option<([Fixed; 2], bool)>,
}

/// The enemy a task force is after, and the place it was given there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quarry {
    pub at: [Fixed; 2],
    pub heading: i64,
    pub moves: bool,
    pub hold: i64,
    pub angle: i64,
}

/// What a task force's way depends on besides where it is.
pub(crate) struct Around<'a> {
    pub bodies: &'a [(Point, i64)],
    pub others: &'a [Other],
    /// Somebody plays or watches the battle; in any other all go straight.
    pub played: bool,
}

/// Where a task force is, how it faces and how fast it goes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mover {
    pub at: [Fixed; 2],
    pub heading: i64,
    pub speed: Fixed,
}

fn off(a: [Fixed; 2], b: [Fixed; 2]) -> [Fixed; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

/// Where one at `at` makes for (`0x54fe50`, `0x5500c0`): the place it was
/// given, when that is on its side of the enemy and it is no nearer than it
/// wants to be. Otherwise the place as far from the enemy to one side, as it
/// sees it, or the one it was given, whichever is nearer. The original means
/// to look on the other side too, but takes a number less than nothing for a
/// very great one there.
fn place_at(at: [Fixed; 2], q: &Quarry) -> [Fixed; 2] {
    let there = toward(q.heading + q.angle, Fixed::from_int(q.hold));
    let given = [q.at[0] + there[0], q.at[1] + there[1]];
    let from = off(at, q.at);
    let far = length(from);
    let part = |v: Fixed, w: Fixed| i128::from(v.raw()) * i128::from(w.raw());
    let on_its_side = part(from[0], there[0]) + part(from[1], there[1]) > 0;
    if on_its_side && far >= Fixed::from_int(q.hold) {
        return given;
    }
    let by = |v: Fixed| {
        let hold = Fixed::from_int(q.hold);
        let scaled = i128::from(v.raw()) * i128::from(hold.raw()) / i128::from(far.raw().max(1));
        Fixed::from_raw(scaled as i64)
    };
    let beside = if far < Fixed::ONE.div_int(1000) {
        q.at
    } else {
        // `from` is the way to it from the enemy, so both signs turn.
        [q.at[0] + by(from[1]), q.at[1] - by(from[0])]
    };
    if length(off(at, beside)) < length(off(at, given)) {
        beside
    } else {
        given
    }
}

impl Course {
    /// Whether it is on its way somewhere.
    pub(crate) fn moves(&self, at: [Fixed; 2]) -> bool {
        self.to.is_some_and(|(to, _)| to != at)
    }

    /// The enemy it was after is gone. It flies on to where it was told to.
    pub(crate) fn lost(&mut self) {
        self.goal = None;
        self.way = None;
        self.look_at = 0;
    }

    #[cfg(test)]
    pub(crate) fn goal(&self) -> Option<[Fixed; 2]> {
        self.goal
    }

    /// Go to a place, with no enemy to look at. A way it is on it keeps until
    /// it plans anew.
    pub(crate) fn make_for(&mut self, goal: [Fixed; 2]) {
        self.goal = Some(goal);
        self.way.get_or_insert_with(Way::default);
    }

    /// Look at the enemy when it is time to (`0x5505d0`, `0x54fd40`).
    fn look(&mut self, me: &Mover, q: &Quarry, (t, every): (i64, i64), rng: &mut GameRng) {
        if self.look_at > t {
            return;
        }
        self.look_at = t + jittered(every, rng);
        if let Some(goal) = self.goal.filter(|_| q.moves) {
            let near = length(off(me.at, q.at)) <= Fixed::from_int(q.hold);
            if near && length(off(me.at, goal)) >= Fixed::from_int(NEAR_GOAL) {
                return;
            }
        }
        self.goal = Some(place_at(me.at, q));
        self.way.get_or_insert_with(Way::default);
    }

    /// Plan its way, or go on to the next place of it (`0x54f0f0`).
    fn steer(&mut self, me: &Mover, around: &Around, (t, every): (i64, i64), rng: &mut GameRng) {
        let (Some(goal), Some(way)) = (self.goal.map(on_map), &mut self.way) else {
            return;
        };
        if way.plan_at <= t || way.places.is_empty() {
            way.plan_at = t + jittered(every, rng);
            // Every second plan starts it on the new way, with cells of its
            // own. The others leave it making for where it was, and count from
            // there. In a battle nobody plays all of them start anew.
            if way.plans % 2 == 0 || !around.played {
                (way.next, way.told, way.cells) = (0, false, None);
            }
            way.plans += 1;
            if around.played {
                let ends = [me.at, goal].map(|p| p.map(Fixed::floor));
                let forces: Vec<Point> = around.others.iter().map(|o| o.at).collect();
                let field = Field {
                    bodies: around.bodies,
                    forces: &forces,
                    leftovers: false,
                };
                let has = (me.heading, me.speed);
                way.places = field.way_among(ends, has, around.others, &mut way.cells);
            }
        }
        let count = if around.played { way.places.len() } else { 1 };
        let place = |n: usize| match around.played {
            true => way.places.get(n).map(|p| p.map(Fixed::from_int)),
            false => (n == 0).then_some(goal),
        };
        if let Some(p) = place(way.next) {
            let there = length(off(me.at, p)) <= Fixed::from_int(THERE);
            if there || !way.told {
                way.next += usize::from(way.told);
                way.told = true;
                if let Some(p) = place(way.next) {
                    self.to = Some((p, way.next + 1 == count));
                }
            }
        }
        if way.next >= count {
            self.way = None;
        }
    }

    /// A step on (`0x532bc0`): where it is then, and how it faces.
    fn fly(&self, me: &Mover) -> ([Fixed; 2], i64) {
        let Some((to, end)) = self.to else {
            return (me.at, me.heading);
        };
        advance(me, to, end)
    }

    /// A tenth of a second goes by, `quarry` being what it is after.
    pub(crate) fn step(
        &mut self,
        me: &Mover,
        quarry: Option<&Quarry>,
        around: &Around,
        t: i64,
        rng: &mut GameRng,
    ) -> ([Fixed; 2], i64) {
        let every = if around.played {
            EVERY_PLAYED
        } else {
            EVERY_UNPLAYED
        };
        if let Some(q) = quarry {
            self.look(me, q, (t, every), rng);
        }
        self.steer(me, around, (t, every), rng);
        self.fly(me)
    }
}

/// A tenth of a second toward `to`, slowing down when that is the `end` of
/// the way. It turns twice as many steps of the circle in a second as it
/// moves.
fn advance(me: &Mover, to: [Fixed; 2], end: bool) -> ([Fixed; 2], i64) {
    let left = off(to, me.at);
    let far = length(left);
    if far <= Fixed::ONE {
        return (to, me.heading);
    }
    let speed = if end { far.min(me.speed) } else { me.speed };
    let tenth = |v: Fixed| (v * Fixed::from_int(STEP)).div_int(100);
    let most = tenth(me.speed * Fixed::from_int(2)).trunc();
    let heading = turned(me.heading, bearing(left), most);
    let stride = tenth(speed);
    if stride >= far {
        return (to, heading);
    }
    let ahead = toward(heading, stride);
    (on_map([me.at[0] + ahead[0], me.at[1] + ahead[1]]), heading)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: Point) -> [Fixed; 2] {
        p.map(Fixed::from_int)
    }

    /// As the original's program has it at 0x532bc0: headings are not brought
    /// back into the circle, and that a battle starts with is more than one.
    #[test]
    fn who_moves_first_faces_its_goal_at_once() {
        assert_eq!(turned(START, 4_096, 104), 4_096);
        assert_eq!(turned(START, 100, 104), 100);
        // From there on it turns by as much as it can, the short way round.
        assert_eq!(turned(4_096, 5_000, 104), 4_200);
        assert_eq!(turned(4_096, 3_000, 104), 3_992);
        assert_eq!(turned(4_096, 4_150, 104), 4_150);
        assert_eq!(turned(100, 6_000, 104), -4);
        assert_eq!(turned(-4, 6_000, 104), -108);
    }

    /// The enemy's first four forces at Tania, read out of the running
    /// original as they start from the south.
    const START_SOUTH: [(Point, i64); 4] = [
        ([3_600, 31_875], 521),
        ([0, 31_875], 521),
        ([7_200, 31_875], 456),
        ([-3_600, 31_875], 521),
    ];

    /// The second force's goals, ways and headings in that battle.
    #[test]
    fn a_force_goes_as_the_originals() {
        // The second moon stands in the straight line.
        let bodies = [
            ([0, 0], closes(6)),
            ([3_413, -6_678], closes(1)),
            ([6_826, 12_269], closes(1)),
        ];
        let others: Vec<Other> = START_SOUTH[1..]
            .iter()
            .map(|&(p, speed)| Other {
                at: p,
                heading: START,
                speed: Fixed::from_int(speed),
                moves: false,
            })
            .chain([Other {
                at: [4_675, 0],
                heading: START,
                speed: Fixed::from_int(365),
                moves: false,
            }])
            .collect();
        let me = Mover {
            at: at(START_SOUTH[0].0),
            heading: START,
            speed: Fixed::from_int(521),
        };
        let around = Around {
            bodies: &bodies,
            others: &others,
            played: true,
        };
        // 1700 from our fleet, to one side of it as the force sees it.
        let quarry = Quarry {
            at: at([4_675, 0]),
            heading: START,
            moves: false,
            hold: 1_700,
            angle: 4_000,
        };
        let mut rng = GameRng::new(3);
        let mut course = Course::default();
        let (_, heading) = course.step(&me, Some(&quarry), &around, 0, &mut rng);
        let goal = course.goal.map(|g| g.map(Fixed::floor));
        assert_eq!(goal, Some([6_374, 57]));
        let way = course.way.map(|w| w.places).unwrap_or_default();
        // The original's: [3600, 30600], [4800, 1800], [6000, 600].
        assert_eq!(way[0], [3_600, 30_600]);
        let end = way[way.len() - 1];
        assert!(
            (end[0] - 6_300).abs() <= 300 && (0..=600).contains(&end[1]),
            "{way:?}"
        );
        assert_eq!(heading, 4_096);
    }

    /// Nobody plays: straight at it, whatever stands between.
    #[test]
    fn in_a_battle_nobody_plays_all_go_straight() {
        let bodies = [([0, 0], closes(6))];
        let around = Around {
            bodies: &bodies,
            others: &[],
            played: false,
        };
        let me = Mover {
            at: at([-31_875, 0]),
            heading: START,
            speed: Fixed::from_int(521),
        };
        let quarry = Quarry {
            at: at([4_675, 0]),
            heading: START,
            moves: false,
            hold: 1_700,
            // The way it comes from.
            angle: 2_048 - START.rem_euclid(CIRCLE),
        };
        let mut course = Course::default();
        course.step(&me, Some(&quarry), &around, 0, &mut GameRng::new(3));
        let (to, end) = course.to.expect("it goes somewhere");
        assert!(end && (to[0] - Fixed::from_int(2_975)).abs() < Fixed::from_int(5));
    }

    /// Cells once closed stay closed for the next plan and no longer.
    #[test]
    fn a_plan_remembers_what_the_one_before_it_closed() {
        let field = Field {
            bodies: &[],
            forces: &[[0, 6_000]],
            leftovers: true,
        };
        let stood = Other {
            at: [0, 6_000],
            heading: 0,
            speed: Fixed::from_int(400),
            moves: false,
        };
        let me = (4_096, Fixed::from_int(521));
        let ends = [[0, 12_000], [0, 0]];
        let mut cells = None;
        field.way_among(ends, me, &[stood], &mut cells);
        let closed = |c: &Option<Cells>| {
            let cost = c.iter().flat_map(|c| &c.cost);
            cost.filter(|&&v| v == 0).count()
        };
        let first = closed(&cells);
        assert!(first > 0);
        let moved = Other {
            at: [1_800, 6_000],
            ..stood
        };
        field.way_among(ends, me, &[moved], &mut cells);
        assert!(closed(&cells) > first);
        cells = None;
        field.way_among(ends, me, &[moved], &mut cells);
        assert_eq!(closed(&cells), first);
    }
}
