//! Where a space battle's task forces start, and how they move.
//!
//! The original works this out when it sets a battle up (`0x4762d0`, see
//! docs/reverse-engineering/combat-and-columns.md, "Where the sides
//! start"). The star is at the middle of a map that runs from -[`EDGE`] to
//! [`EDGE`] both ways.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5ae800: The way round what stands in the line.
// - 0x5aea00: The way round what stands in the line.

use moo3_core::trig::sin_cos;
use moo3_core::{Fixed, GameRng};

use crate::battle_ways::{turned, Around, Course, Mover, Other, Quarry};
use crate::combat::{damage_rate, Shot, Weapon};

/// How far the map runs from its middle.
pub const EDGE: i64 = 68_000;

/// Ranges are judged in this many bands...
const BANDS: i64 = 40;
/// ...each this deep.
const BAND: i64 = 1_700;
/// The sides start no nearer than this, and no further apart than that.
const NEAREST: i64 = 5_000;
const FARTHEST: i64 = 60_000;
/// Between two task forces of a side, and between its two rows.
const GAP: i64 = 3_600;
/// How many task forces stand in the first row.
const FIRST_ROW: i64 = 5;
/// The defenders' ring around the star.
const RING: i64 = 4_675;
/// An attacker that would start this near a planet...
const TOO_NEAR: i64 = 14_400;
/// ...starts this much further out.
const BACK_OFF: i64 = 3_400;

/// How far a halted task force runs on (`0x90c878`), and how far ahead one
/// that retreats makes for (`0x90c87c`).
const RUN_ON: i64 = 600;
pub(crate) const FLEE: i64 = 10_000;

/// A place on the map.
pub type Point = [i64; 2];

/// The eight directions a side can come from, clockwise from +y. The
/// diagonals are not shortened.
const COMPASS: [Point; 8] = [
    [0, 1],
    [1, 1],
    [1, 0],
    [1, -1],
    [0, -1],
    [-1, -1],
    [-1, 0],
    [-1, 1],
];

/// The furthest these weapons do any damage at all (`0x5a7ef0`): the far
/// end of the last band with a [`damage_rate`], 0 without one.
pub fn longest_range<'a>(weapons: impl Iterator<Item = &'a Weapon>) -> i64 {
    let reach = |w: &Weapon| {
        (1..=BANDS)
            .rev()
            .map(|band| band * BAND)
            .find(|&d| damage_rate(w, &Shot::at(Fixed::from_int(d))) > Fixed::ZERO)
            .unwrap_or(0)
    };
    weapons.map(reach).max().unwrap_or(0)
}

/// How far apart the sides start when the longest range on either side is
/// `range`: a quarter more, within limits.
pub fn start_distance(range: i64) -> i64 {
    (range * 5 / 4).clamp(NEAREST, FARTHEST)
}

/// Where the moons of a battle's planet stand around it (`0x46b480`): the
/// first at 7500 and each other at 4680 for its `orbit` and one more, every
/// one some way further round than the one before. The rules before protocol
/// 57 placed a system's planets around its star so.
pub fn orbits(orbit: &[u8], rng: &mut GameRng) -> Vec<Point> {
    let mut angle = rng.range_i64(0, CIRCLE);
    let mut out = Vec::with_capacity(orbit.len());
    for (i, &o) in orbit.iter().enumerate() {
        angle += rng.range_i64(0, 0x14c0) + 0x5a0;
        let far = if i == 0 {
            7_500
        } else {
            (i64::from(o) + 1) * 4_680
        };
        out.push(toward(angle, Fixed::from_int(far)).map(Fixed::floor));
    }
    out
}

/// How far from its planet an orbital circles (`0x523300`: 1000 and 17 for
/// each point of the planet's size, times 1.6; the port has one size of
/// planet, [`PLANET_SIZE`]).
const ORBIT: i64 = PLANET_SIZE * 8 / 5;

/// The place on an orbital's circle around `centre` in the direction
/// `angle`, in 8192nds of a circle from +x toward +y.
pub fn circle(centre: Point, angle: i64) -> Point {
    let (sin, cos) = sin_cos(angle.rem_euclid(CIRCLE) as u32);
    let at = |part: Fixed| (part * Fixed::from_int(ORBIT)).trunc();
    [centre[0] + at(cos), centre[1] + at(sin)]
}

/// Where each side's task forces start: `count` of them a side, `distance`
/// apart. `planets` are the places of the planets each side holds.
///
/// When one side alone holds planets, its task forces stand in a ring
/// around the star and the other side comes from a random direction.
/// Otherwise both come from a random direction, about opposite each other.
/// Which sides hold the planets comes from the battle's missions
/// ([`crate::battle_missions`]): with no planet in the battle, a side
/// that defends, or neither.
pub fn place(
    count: [usize; 2],
    planets: [&[Point]; 2],
    defending: [bool; 2],
    distance: i64,
    rng: &mut GameRng,
) -> [Vec<Point>; 2] {
    let way = rng.below(8) as usize;
    let holder = match defending {
        [true, false] => 0,
        [false, true] => 1,
        _ => {
            let across = match rng.below(3) {
                0 => 5,
                1 => 4,
                _ => 3,
            };
            let half = distance / 2;
            return [
                ranks(count[0], COMPASS[way], half),
                ranks(count[1], COMPASS[(way + across) % 8], half),
            ];
        }
    };
    let from = COMPASS[way];
    let spot = [from[0] * distance, from[1] * distance];
    let near = planets[holder].iter().any(|p| {
        let (x, y) = (p[0] - spot[0], p[1] - spot[1]);
        x * x + y * y < TOO_NEAR * TOO_NEAR
    });
    let out = if near { distance + BACK_OFF } else { distance };
    let mut places = [Vec::new(), Vec::new()];
    places[holder] = ring(count[holder]);
    places[1 - holder] = ranks(count[1 - holder], from, out);
    places
}

/// One of two sides at even odds (the tests' stand-in for the missions).
pub fn defender(rng: &mut GameRng) -> usize {
    usize::from(rng.below(100) < 50)
}

/// `count` places around the star, evenly spaced.
fn ring(count: usize) -> Vec<Point> {
    // To the nearest whole number, as the processor does it, and not the
    // way of `Fixed::round`.
    let half = Fixed::ONE.div_int(2);
    (0..count)
        .map(|i| {
            let (sin, cos) = sin_cos((i * 0x2000 / count) as u32);
            let at = |part: Fixed| (part * Fixed::from_int(RING) + half).floor();
            [at(cos), at(sin)]
        })
        .collect()
}

/// `count` places in rows across the direction `from`, `out` from the
/// star: the first on the line itself and the others right and left of it
/// in turn. The second row takes all from the sixth on, and stands half a
/// gap to the right.
fn ranks(count: usize, from: Point, out: i64) -> Vec<Point> {
    let right = [from[1], -from[0]];
    (0..count as i64)
        .map(|i| {
            let (n, back, aside) = if i < FIRST_ROW {
                (i, 0, 0)
            } else {
                (i - FIRST_ROW, GAP, GAP / 2)
            };
            // Counted from 1: the even ones go right, the odd ones left.
            let steps = (n + 1) / 2;
            let across = aside + if n % 2 == 1 { steps } else { -steps } * GAP;
            [0, 1].map(|axis| from[axis] * (out + back) + right[axis] * across)
        })
        .collect()
}

/// What a task force moves in a second for each point of its slowest
/// ship's speed (0.2171, `0x8fcf1c`).
const PACE: Fixed = Fixed::from_raw(14_228);
/// The circle has this many steps.
pub(crate) const CIRCLE: i64 = 8192;
/// How much time one step of the movement takes, in hundredths of a
/// second. The original moves its ships every frame.
pub(crate) const STEP: i64 = 10;
/// How much nearer a planet counts for shooting at it (`0x90d8b0`).
pub(crate) const PLANET_SIZE: i64 = 1_000;
/// Where a task force goes when no distance is any good.
const STAY_AWAY: i64 = 50_000;

/// The distance at which weapons that do `own` fare best against ones
/// that do `theirs`, both in damage a second at a distance (`0x5a8010`):
/// where the first is the most times the second, and the nearest of
/// equals. Where the enemy cannot answer is best of all.
pub fn best_range(own: impl Fn(Fixed) -> Fixed, theirs: impl Fn(Fixed) -> Fixed) -> i64 {
    let unanswered = Fixed::from_int(999_999);
    let mut best = (Fixed::ZERO, None);
    for band in 0..BANDS {
        let at = Fixed::from_int((band + 1) * BAND);
        let (us, them) = (own(at), theirs(at));
        let odds = if us == Fixed::ZERO {
            Fixed::ZERO
        } else {
            us.checked_div(them).unwrap_or(unanswered)
        };
        if odds > best.0 {
            best = (odds, Some(band));
        }
    }
    best.1.map_or(STAY_AWAY, |band| (band * BAND).max(BAND))
}

/// A task force, a ship in none, or a planet on the map.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Piece {
    pub side: u8,
    /// Planets do not move, and count as nearer than they are.
    pub planet: bool,
    /// Its place, in 1/65536.
    at: [Fixed; 2],
    /// Where it faces: 0 is +y, turning toward -x. Kept as the original
    /// keeps it, which with [`Map::ways`] can be more than a circle.
    heading: i64,
    /// How far it moves in a second.
    pace: Fixed,
    /// How far it shoots.
    pub range: i64,
    /// The enemy it is after, the distance it wants from it and the angle
    /// from the enemy's heading it comes from.
    pub after: Option<(usize, i64, i64)>,
    /// Where it is going.
    goal: Option<[Fixed; 2]>,
    /// A person tells it what to do; until then it stays where it is.
    pub led: bool,
    /// Its side is a person's from the scheduler on ([`Map::hold`]), and
    /// not only since an order.
    pub held: bool,
    /// The other end of its patrol.
    patrol: Option<[Fixed; 2]>,
    /// On indirect fire or carrier orders ([`Cover`]).
    pub cover: Option<Cover>,
    /// The way around the planets to its goal, when a planet is in the
    /// way ([`Map::way`]), and the goal it was found for.
    path: Vec<[Fixed; 2]>,
    path_for: Option<[Fixed; 2]>,
    /// An orbital, which circles its planet ([`circle`]).
    pub circles: bool,
    /// An empire's system ships, which come after everything else on the
    /// original's lists.
    pub system: bool,
    /// Its way after an enemy or to where it hides, with [`Map::ways`].
    course: Option<Course>,
}

impl Piece {
    /// Whether what it would do is worked out again during the battle: for
    /// orbitals and planets, for what the computer leads (`0x5438c0`) and
    /// for a person's task force sent to attack (`0x549420`), but not for
    /// one that only holds its place (`0x5434e0`).
    pub(crate) fn estimated_anew(&self) -> bool {
        let person = self.held || self.led;
        self.planet || self.circles || !person || self.after.is_some()
    }
}

/// A task force on indirect fire or carrier orders
/// (`tSCAI_IndirectFireAndCarrierAttack`, `0x54bb20`): it does not close
/// in, but keeps behind its side's ships and planets, away from the
/// enemy's guns, and shoots at the nearest enemy from there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cover {
    /// The enemy it shoots at.
    pub aim: Option<usize>,
    /// When it looks again, in hundredths of a second.
    pub next: i64,
}

/// How often a task force on cover orders looks again, in hundredths of a
/// second (`+0x38`, 5.0); a roll moves each time by up to 1.7 seconds
/// either way, as the shooting's jitter does.
pub const COVER_EVERY: i64 = 500;
/// The cells of the cover map (`0x90d890`).
pub(crate) const CELL: i64 = 600;
/// How far the cover map runs past everything on it (`0x90d878`).
const MARGIN: i64 = 3_400;
/// The cover map is kept within this (`0x90d880`, `0x90d888`)...
const CORNER: i64 = 60_000;
/// How wide a shadow a ship casts (`0x54d020`).
const SHIP_SHADE: i64 = 1_200;
/// Where planets and moons come in [`Piece::listed`].
const LISTED_PLANET: u8 = 1;
/// How much a ship's and a planet's shadow count (`0x54cdc0`).
const SHIP_WEIGHT: u8 = 1;
const PLANET_WEIGHT: u8 = 10;
/// With nothing to hide behind it goes to a place rolled as two rolls
/// below this less two more, each way (`0x54be60`, `0xb115`).
const WANDER: i64 = 45_333;

impl Piece {
    /// `speed` is the slowest ship's.
    pub fn new(side: u8, at: Point, speed: Fixed, range: i64) -> Self {
        Self {
            side,
            planet: false,
            at: at.map(Fixed::from_int),
            heading: 0,
            pace: speed * PACE,
            range,
            after: None,
            goal: None,
            led: false,
            held: false,
            patrol: None,
            cover: None,
            path: Vec::new(),
            path_for: None,
            circles: false,
            system: false,
            course: None,
        }
    }

    pub fn planet(side: u8, at: Point, range: i64) -> Self {
        Self {
            planet: true,
            ..Self::new(side, at, Fixed::ZERO, range)
        }
    }

    pub fn place(&self) -> Point {
        self.at.map(Fixed::floor)
    }

    /// Where it comes on the original's lists, which go by kind: task forces,
    /// planets, orbitals, system ships.
    fn listed(&self) -> u8 {
        match (self.planet, self.circles, self.system) {
            (true, ..) => LISTED_PLANET,
            (_, true, _) => 2,
            (.., true) => 3,
            _ => 0,
        }
    }

    /// In 8192nds of a circle: 0 is +y, turning toward -x.
    pub fn heading(&self) -> i64 {
        self.heading.rem_euclid(CIRCLE)
    }

    /// The same as it is kept ([`Map::ways`]).
    pub(crate) fn raw_heading(&self) -> i64 {
        self.heading
    }

    /// Where it is, to the last bit.
    pub(crate) fn exactly(&self) -> [Fixed; 2] {
        self.at
    }

    /// How fast it is on its way to somewhere.
    pub(crate) fn speed(&self) -> Fixed {
        if self.moves() {
            self.pace
        } else {
            Fixed::ZERO
        }
    }

    fn moves(&self) -> bool {
        self.goal.is_some() || self.course.as_ref().is_some_and(|c| c.moves(self.at))
    }

    /// The enemy it was after is gone.
    pub(crate) fn lost(&mut self) {
        self.after = None;
        if let Some(course) = &mut self.course {
            course.lost();
        }
    }

    fn mover(&self) -> Mover {
        Mover {
            at: self.at,
            heading: self.heading,
            speed: self.pace,
        }
    }

    /// Drop everything it was doing.
    pub(crate) fn stop(&mut self) {
        self.after = None;
        self.goal = None;
        self.patrol = None;
        self.path.clear();
        self.path_for = None;
        self.course = None;
    }

    /// Go to a place, and back and forth between it and here when it is
    /// to `patrol`.
    pub(crate) fn go(&mut self, to: Point, patrol: bool) {
        self.stop();
        self.goal = Some(on_map(to.map(Fixed::from_int)));
        self.patrol = patrol.then_some(self.at);
    }

    /// Stop; one that is on its way runs on a little (`0x5360f0`).
    pub(crate) fn halt(&mut self) {
        let moving = self.moves();
        self.stop();
        if moving {
            self.run_on(RUN_ON);
        }
    }

    /// Make for a place `by` away from the middle of `foes` (`0x546080`
    /// with a point 10000 off). The original's point is straight ahead,
    /// which for a task force facing the enemy is through them; the port
    /// turns away from them.
    pub(crate) fn flee(&mut self, foes: &[Point], by: i64) {
        let at = self.place();
        let n = foes.len().max(1) as i64;
        let middle = [0, 1].map(|i| foes.iter().map(|f| f[i]).sum::<i64>() / n);
        let off = [at[0] - middle[0], at[1] - middle[1]];
        let far = Fixed::from_int(off[0] * off[0] + off[1] * off[1])
            .sqrt()
            .trunc();
        if foes.is_empty() || far == 0 {
            self.run_on(by);
            return;
        }
        let to = [0, 1].map(|i| at[i] + off[i] * by / far);
        self.go(to, false);
    }

    /// Go straight ahead.
    pub(crate) fn run_on(&mut self, by: i64) {
        let ahead = toward(self.heading, Fixed::from_int(by));
        self.stop();
        self.goal = Some(on_map([self.at[0] + ahead[0], self.at[1] + ahead[1]]));
    }

    /// Turn toward its goal and move (`0x532bc0`). It turns twice as many
    /// steps of the circle in a second as it moves. `today` it turns as with
    /// [`Map::ways`].
    fn advance(&mut self, today: bool) {
        let Some(goal) = self.goal else {
            return;
        };
        let next = self.path.first().copied().unwrap_or(goal);
        let off = [next[0] - self.at[0], next[1] - self.at[1]];
        let way = length(off);
        let stride = (self.pace * Fixed::from_int(STEP)).div_int(100);
        if way <= stride && !self.path.is_empty() {
            self.at = next;
            self.path.remove(0);
            return;
        }
        if way <= stride {
            self.at = goal;
            self.goal = self.patrol;
            self.patrol = self.patrol.map(|_| goal);
            return;
        }
        let turn = (bearing(off) - self.heading).rem_euclid(CIRCLE);
        let most = (stride * Fixed::from_int(2)).trunc().max(1);
        self.heading = if today {
            turned(self.heading, bearing(off), most)
        } else if turn.min(CIRCLE - turn) <= most.max(0x40) {
            bearing(off)
        } else if turn <= CIRCLE / 2 {
            (self.heading + most).rem_euclid(CIRCLE)
        } else {
            (self.heading - most).rem_euclid(CIRCLE)
        };
        let ahead = toward(self.heading, stride);
        self.at = [self.at[0] + ahead[0], self.at[1] + ahead[1]];
    }
}

/// The planet a battle is at and its moons, to hide behind ([`Map::hide`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bodies {
    /// Their middles, and how far round them they shade.
    pub all: Vec<(Point, i64)>,
    /// The side that has the planet, if one in the battle does. The moons
    /// go with it (`0x46b480`).
    pub side: Option<u8>,
}

/// `v` kept within the hiding map.
fn fit(v: i64) -> i64 {
    if v < -EDGE {
        -CORNER
    } else if v > EDGE {
        CORNER
    } else {
        v
    }
}

/// The map a task force looks for cover on: cells of 600, and how much
/// shade each is in (`0x54c5f0`). Everything here cuts off toward 0, as the
/// original does.
struct Shade {
    origin: Point,
    wide: i64,
    high: i64,
    /// Its diagonal, which is how far a shadow runs.
    far: i64,
    cells: Vec<u8>,
    /// The most shade so far, and the first cell that had it.
    best: (u8, i64),
    /// The order in which a shadow's corners are looked through for the lowest.
    corners: [usize; 4],
}

/// Of a shadow's far corners the original looks at the one on the right first
/// (`0x54d910`). It matters when both are cut off at the edge of the map.
const CORNERS: [usize; 4] = [0, 1, 3, 2];
/// As until network protocol 86.
const CORNERS_BEFORE: [usize; 4] = [0, 1, 2, 3];

impl Shade {
    /// Over `places` and the middle.
    fn new(places: &[Point], corners: [usize; 4]) -> Self {
        let [x, y] = [0, 1].map(|i| {
            let all = places.iter().map(|p| p[i]);
            let lo = all.clone().fold(0, i64::min) - MARGIN;
            let hi = all.fold(0, i64::max) + MARGIN;
            (fit(lo), fit(hi))
        });
        let cells = |(lo, hi): (i64, i64)| (hi - lo + CELL / 2) / CELL;
        let (wide, high) = (cells(x), cells(y));
        Self {
            origin: [x.0 / CELL * CELL, y.0 / CELL * CELL],
            wide,
            high,
            far: length([x.1 - x.0, y.1 - y.0].map(Fixed::from_int)).trunc(),
            cells: vec![0; (wide * high) as usize],
            best: (0, 0),
            corners,
        }
    }

    /// Shade every one of `walls` (its middle, how far round it shades and
    /// what that is worth) from each of `threats`, and the place in the most
    /// of it.
    fn cast(mut self, threats: &[Point], walls: &[(Point, i64, u8)]) -> Point {
        for &threat in threats {
            for &(wall, round, weight) in walls {
                self.fill(self.strip(threat, wall, round), weight);
            }
        }
        let at = self.best.1;
        [
            self.origin[0] + at % self.wide * CELL,
            self.origin[1] + at / self.wide * CELL,
        ]
    }

    /// The strip behind `wall` as seen from `threat` (`0x54d020`, then the
    /// first half of `0x54d2d0`), its corners in order round it.
    fn strip(&self, threat: Point, wall: Point, round: i64) -> [Point; 4] {
        const ONE: i64 = 1 << 24;
        let cut = |v: i64| v / ONE / CELL * CELL;
        let dir = along(threat, wall, ONE);
        let near = [round, -round].map(|r| {
            let past = [0, 1].map(|i| wall[i] * ONE + dir[i] * (round + CELL));
            [cut(past[0] - dir[1] * r), cut(past[1] + dir[0] * r)]
        });
        let out = |p: Point| {
            let dir = along(threat, p, ONE);
            [0, 1].map(|i| fit(cut(p[i] * ONE + dir[i] * self.far)))
        };
        [near[0], near[1], out(near[1]), out(near[0])]
    }

    /// Add `weight` to the cells of `strip`, row by row from its lowest
    /// corner (the rest of `0x54d2d0`, `0x54d910`). When that corner is below
    /// the map the original starts its two edges there all the same, but
    /// counts the rows from the map's first, so such a shadow falls in
    /// the wrong place. Kept.
    fn fill(&mut self, strip: [Point; 4], weight: u8) {
        let mut low = self.corners[0];
        for n in self.corners {
            if strip[n][1] < strip[low][1] {
                low = n;
            }
        }
        // The corners from the lowest: the right one, the top, the left one.
        let [low, right, top, left] = [0, 1, 2, 3].map(|n| strip[(low + n) % 4]);
        let row = |p: Point| (p[1] - self.origin[1]) / CELL;
        let last = row(top).min(self.high);
        let turns = (row(left).max(0), row(right).min(self.high));
        let mut edges = [Edge::new(low, left), Edge::new(low, right)];
        for y in row(low).max(0)..last {
            if y == turns.0 {
                edges[0] = Edge::new(left, top);
            }
            if y == turns.1 {
                edges[1] = Edge::new(right, top);
            }
            let [from, to] = [0, 1].map(|n| edges[n].next(self.origin[0]));
            for x in from.max(0)..=to.min(self.wide - 1) {
                let at = y * self.wide + x;
                let cell = &mut self.cells[at as usize];
                *cell = cell.wrapping_add(weight);
                if *cell > self.best.0 {
                    self.best = (*cell, at);
                }
            }
        }
    }
}

/// One side of a shadow, a row of cells at a time.
struct Edge {
    from: Point,
    to: Point,
    rows: i64,
}

impl Edge {
    fn new(from: Point, to: Point) -> Self {
        Self { from, to, rows: 0 }
    }

    /// The cell it is in at the end of the next row, counted from `origin`.
    fn next(&mut self, origin: i64) -> i64 {
        self.rows += 1;
        let (wide, high) = (self.to[0] - self.from[0], self.to[1] - self.from[1]);
        let on = self.from[0] - origin;
        if high == 0 {
            on / CELL
        } else {
            // `(on + wide x (600 x rows) / high) / 600` in one go.
            (on * high + wide * CELL * self.rows) / (high * CELL)
        }
    }
}

/// `v` to the nearest cell's corner, ties away from 0.
pub(crate) fn snap(v: i64) -> i64 {
    let half = if v < 0 { -CELL / 2 } else { CELL / 2 };
    (v + half) / CELL * CELL
}

/// `by` along the way from `from` to `to`; nothing when they are at one
/// place.
fn along(from: Point, to: Point, by: i64) -> Point {
    let d = [to[0] - from[0], to[1] - from[1]];
    let len = length(d.map(Fixed::from_int)).trunc();
    if len == 0 {
        return [0, 0];
    }
    d.map(|v| v * by / len)
}

/// The shadow `blocker` casts away from `threat` (`0x54d020`, then
/// `0x54d2d0`): a strip as wide as the blocker, from just behind it out
/// to `far` further, its corners on the cells.
fn shadow(threat: Point, blocker: Point, radius: i64, far: i64) -> [Point; 4] {
    let dir = along(threat, blocker, 1 << 16);
    let at = |by: i64| [0, 1].map(|i| blocker[i] + dir[i] * by / (1 << 16));
    let base = at(radius + CELL);
    let side = [-dir[1], dir[0]].map(|v| v * radius / (1 << 16));
    let near = [
        [snap(base[0] + side[0]), snap(base[1] + side[1])],
        [snap(base[0] - side[0]), snap(base[1] - side[1])],
    ];
    let out = |p: Point| {
        let e = along(threat, p, far);
        [0, 1].map(|i| snap(p[i] + e[i]).clamp(-CORNER, CORNER))
    };
    [near[0], near[1], out(near[1]), out(near[0])]
}

/// [`Map::way`] in a box `pad` wider than its ends.
fn way_in(planets: &[Point], from: Point, to: Point, pad: i64) -> Option<Vec<Point>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let axis = |i: usize| {
        let lo = (from[i].min(to[i]) - pad).max(-EDGE);
        let hi = (from[i].max(to[i]) + pad).min(EDGE);
        (snap(lo), hi)
    };
    let (x, y) = (axis(0), axis(1));
    let w = ((x.1 - x.0 + CELL - 1) / CELL + 1).max(1);
    let h = ((y.1 - y.0 + CELL - 1) / CELL + 1).max(1);
    let n = (w * h) as usize;
    let corner = |k: usize| {
        let k = k as i64;
        [x.0 + k % w * CELL, y.0 + k / w * CELL]
    };
    // Each cell's cost, 0 when closed.
    let cost: Vec<i64> = (0..n)
        .map(|k| {
            let at = corner(k);
            let mut c = 1;
            for p in planets {
                let (dx, dy) = (at[0] - p[0], at[1] - p[1]);
                let d2 = dx * dx + dy * dy;
                if d2 < BLOCKS * BLOCKS {
                    return 0;
                }
                if d2 < (BLOCKS + NEAR) * (BLOCKS + NEAR) {
                    c += NEAR_COST;
                }
            }
            c
        })
        .collect();
    // The open cell nearest a place (`0x5b0dc0`).
    let nearest = |at: Point| {
        (0..n).filter(|&k| cost[k] > 0).min_by_key(|&k| {
            let c = corner(k);
            let (dx, dy) = (c[0] - at[0], c[1] - at[1]);
            dx * dx + dy * dy
        })
    };
    let (start, goal) = (nearest(from)?, nearest(to)?);
    let guess = |k: usize| {
        let (a, b) = (corner(k), corner(goal));
        ((a[0] - b[0]).abs() + (a[1] - b[1]).abs()) / CELL
    };
    // In halves, so a turn's half again stays whole.
    let mut best = vec![i64::MAX; n];
    let mut came: Vec<Option<(usize, u8)>> = vec![None; n];
    let mut open = BinaryHeap::new();
    best[start] = 0;
    open.push(Reverse((2 * guess(start), 0usize, start)));
    let mut order = 0usize;
    const STEPS: [(i64, i64); 8] = [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    while let Some(Reverse((_, _, k))) = open.pop() {
        if k == goal {
            break;
        }
        let (c, r) = ((k as i64) % w, (k as i64) / w);
        let dir = came[k].map(|(_, d)| d);
        for (d, (dc, dr)) in STEPS.iter().enumerate() {
            let (nc, nr) = (c + dc, r + dr);
            if nc < 0 || nr < 0 || nc >= w || nr >= h {
                continue;
            }
            let m = (nr * w + nc) as usize;
            if cost[m] == 0 {
                continue;
            }
            let turn = dir.is_some_and(|x| x != d as u8);
            let step = if turn { 3 * cost[m] } else { 2 * cost[m] };
            let g = best[k] + step;
            if g < best[m] {
                best[m] = g;
                came[m] = Some((k, d as u8));
                order += 1;
                open.push(Reverse((g + 2 * guess(m), order, m)));
            }
        }
    }
    if best[goal] == i64::MAX {
        return None;
    }
    // From the goal back, every second cell kept.
    let mut cells = vec![goal];
    let mut k = goal;
    while let Some((prev, _)) = came[k] {
        cells.push(prev);
        k = prev;
    }
    cells.reverse();
    let mut points: Vec<Point> = cells
        .iter()
        .enumerate()
        .filter(|(i, _)| i % PATH_EVERY == 0)
        .map(|(_, &k)| corner(k))
        .collect();
    points.push(to);
    // Only the places needed to see the next.
    let mut kept: Vec<Point> = Vec::new();
    let mut last = from;
    for i in 1..points.len() {
        if Map::blocked(planets, last, points[i]) {
            last = points[i - 1];
            kept.push(last);
        }
    }
    kept.push(to);
    Some(kept)
}

/// The cells `from..=to` of a row that are inside `quad`, as up to two
/// runs in order (the second is empty when `a > b`): those with every
/// edge on one side, or on it. `row` is where cell 0 is.
fn inside_row(quad: &[Point; 4], row: Point, (from, to): (i64, i64)) -> [(i64, i64); 2] {
    const NONE: (i64, i64) = (1, 0);
    // The cells where no edge is on its right, and on its left.
    let mut runs = [(from, to); 2];
    for k in 0..4 {
        let (a, b) = (quad[k], quad[(k + 1) % 4]);
        // How far to the left of the edge cell `c` is: `base + step * c`.
        let base = (b[0] - a[0]) * (row[1] - a[1]) - (b[1] - a[1]) * (row[0] - a[0]);
        let step = -(b[1] - a[1]) * CELL;
        for (run, (base, step)) in runs.iter_mut().zip([(base, step), (-base, -step)]) {
            if step > 0 {
                run.0 = run.0.max(-base.div_euclid(step));
            } else if step < 0 {
                run.1 = run.1.min(base.div_euclid(-step));
            } else if base < 0 {
                *run = NONE;
            }
        }
    }
    let [one, two] = runs.map(|r| if r.0 > r.1 { NONE } else { r });
    if one == NONE || two == NONE {
        return if one == NONE {
            [two, NONE]
        } else {
            [one, NONE]
        };
    }
    if one.0 <= two.1 && two.0 <= one.1 {
        return [(one.0.min(two.0), one.1.max(two.1)), NONE];
    }
    if one.0 < two.0 {
        [one, two]
    } else {
        [two, one]
    }
}

/// A place, kept on the map.
pub(crate) fn on_map(at: [Fixed; 2]) -> [Fixed; 2] {
    let edge = Fixed::from_int(EDGE);
    at.map(|v| v.max(Fixed::ZERO - edge).min(edge))
}

/// The step `by` long that a heading leads to.
pub(crate) fn toward(heading: i64, by: Fixed) -> [Fixed; 2] {
    let (sin, cos) = sin_cos(heading.rem_euclid(CIRCLE) as u32);
    [Fixed::ZERO - sin * by, cos * by]
}

pub(crate) fn length(v: [Fixed; 2]) -> Fixed {
    let x = floor_sqrt(squared(v));
    Fixed::from_raw(i64::try_from(x).unwrap_or(i64::MAX))
}

/// The square of `v`'s length, in raw units squared.
fn squared(v: [Fixed; 2]) -> u128 {
    let square = |f: Fixed| {
        let r = f.raw().unsigned_abs();
        u128::from(r) * u128::from(r)
    };
    square(v[0]) + square(v[1])
}

/// The square root of `n`, rounded down. The float's root is only a
/// first guess: whole-number steps make it exact, so it is the same on
/// every machine. (Battles ask this many thousand times a second; Newton's
/// steps on 128-bit numbers made a turn with a 130-ship battle take
/// 40 seconds, plan row 8.2.)
fn floor_sqrt(n: u128) -> u128 {
    if n == 0 {
        return 0;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let mut x = (n as f64).sqrt() as u128;
    while !matches!(x.checked_mul(x), Some(sq) if sq <= n) {
        x -= 1;
    }
    while (x + 1).checked_mul(x + 1).is_some_and(|sq| sq <= n) {
        x += 1;
    }
    x
}

/// The heading that leads along `v`.
pub(crate) fn bearing(v: [Fixed; 2]) -> i64 {
    // How far left of a heading `v` points.
    let left = |heading: i64| {
        let d = toward(heading, Fixed::ONE).map(|f| i128::from(f.raw()));
        d[0] * i128::from(v[1].raw()) - d[1] * i128::from(v[0].raw())
    };
    let half = if left(0) > 0 || (left(0) == 0 && v[1] >= Fixed::ZERO) {
        0
    } else {
        CIRCLE / 2
    };
    let end = half + CIRCLE / 2;
    // Pieces turn many thousand times in a big battle, so a float guesses
    // first; only a guess the whole numbers confirm counts.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let guess = {
        let turns = (-(v[0].raw() as f64)).atan2(v[1].raw() as f64) / std::f64::consts::TAU;
        ((turns * CIRCLE as f64).floor() as i64).rem_euclid(CIRCLE)
    };
    let fits = |&h: &i64| {
        (half..end).contains(&h) && (h == half || left(h) >= 0) && (h + 1 == end || left(h + 1) < 0)
    };
    if let Some(h) = [guess, guess - 1, guess + 1].into_iter().find(fits) {
        return h;
    }
    search_bearing(left, half)
}

/// [`bearing`] in the half circle from `half` on.
fn search_bearing(left: impl Fn(i64) -> i128, half: i64) -> i64 {
    let (mut lo, mut hi) = (half, half + CIRCLE / 2);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if left(mid) >= 0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The pieces of a battle and where they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Map {
    pub pieces: Vec<Piece>,
    /// The combat clock it stands at.
    now: i64,
    /// Someone watches the battle: task forces find their way around the
    /// planets (`0x54f0f0`; in a battle nobody plays they go straight).
    pub played: bool,
    /// What a task force on cover orders can hide behind besides its own
    /// side's ships. `None` as until network protocol 72.
    pub bodies: Option<Bodies>,
    /// How task forces after an enemy find their ways. `None` as until network
    /// protocol 79: they turn in an arc as the battle starts, make for one
    /// place all the time and go round nothing but planets.
    ways: Option<Box<Ways>>,
}

/// What [`Map::advance`] needs to send task forces after their enemies as the
/// original does ([`Course`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Ways {
    /// The planet and its moons, and how far round they close the way.
    bodies: Vec<(Point, i64)>,
    /// Somebody plays or watches the battle.
    played: bool,
    /// Dice of their own, for when each plans anew.
    rng: GameRng,
    /// The pieces still in the battle.
    here: Vec<bool>,
    /// Where the ships of each piece are, taken together: they fly to their
    /// places in it by themselves, by a tenth of the way each tenth of a second.
    /// What stands in the way is they (`0x5af6a0`, `0x532de0`). Nobody has
    /// worked out where they are when the first ways are planned: all count as
    /// at [0, 0] then, and so nobody goes round another.
    ships: Vec<[Fixed; 2]>,
    /// Those on cover orders go straight to where they hide, round nothing but
    /// planets, and task forces are in the way where they are themselves, as
    /// until network protocol 86.
    covers_apart: bool,
}

impl Ways {
    /// A tenth of a second goes by for the ships of `pieces`.
    fn trail(&mut self, pieces: &[Piece]) {
        if self.ships.len() != pieces.len() {
            self.ships = pieces.iter().map(|p| p.at).collect();
            return;
        }
        for (ships, p) in self.ships.iter_mut().zip(pieces) {
            for k in 0..2 {
                ships[k] += ((p.at[k] - ships[k]) * Fixed::from_int(STEP)).div_int(100);
            }
        }
    }
}

/// A period, give or take up to a third of it in tenths of a second: a coin
/// flip, then a roll below a third and one more.
pub(crate) fn jittered(period: i64, ai: &mut GameRng) -> i64 {
    let down = ai.range_i64(0, 2) == 0;
    // To the nearest tenth, as the processor rounds it.
    let tenths = ai.range_i64(0, (period * 10 / 3 + 150) / 100);
    period + if down { -tenths } else { tenths } * 10
}

/// A planet blocks the way within this of its middle (`0x5af4d0`: 1000
/// and 5 for each point of its size; the port's planets have one size)...
const BLOCKS: i64 = PLANET_SIZE;
/// ...and makes each cell this much dearer up to this much further out.
const NEAR: i64 = 1_000;
const NEAR_COST: i64 = 100;
/// The way is looked for in a box this much wider than its two ends
/// (`0x5afd80`, 3400), and again up to four times as wide.
pub(crate) const PATH_PAD: i64 = 3_400;
const PATH_TRIES: i64 = 4;
/// Every second cell of the way is a place to make for (`0x5ade60`).
const PATH_EVERY: usize = 2;

/// Whether the line from `a` to `b` comes within `r` of `c`.
fn crosses(a: Point, b: Point, c: Point, r: i64) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    let f = [c[0] - a[0], c[1] - a[1]];
    let len2 = i128::from(d[0]) * i128::from(d[0]) + i128::from(d[1]) * i128::from(d[1]);
    let dot = i128::from(f[0]) * i128::from(d[0]) + i128::from(f[1]) * i128::from(d[1]);
    let near = if len2 == 0 || dot <= 0 {
        a
    } else if dot >= len2 {
        b
    } else {
        [0, 1].map(|i| a[i] + (i128::from(d[i]) * dot / len2) as i64)
    };
    let (x, y) = (i128::from(c[0] - near[0]), i128::from(c[1] - near[1]));
    x * x + y * y < i128::from(r) * i128::from(r)
}

/// The way every task force faces as a battle starts. The original means
/// half a circle, 4096, but gives it to a function that takes radians
/// (`0x46c410`, `0x531250`), and this is what comes out.
pub const START_HEADING: i64 = 7361;

impl Map {
    /// A person controls `side` from now on: its pieces stop where they
    /// are and wait for orders (`0x5434e0` gives them no movement). One
    /// that already has an order keeps it.
    pub fn hold(&mut self, side: u8) {
        for p in self.pieces.iter_mut().filter(|p| p.side == side) {
            p.held = true;
            if !p.led {
                p.led = true;
                p.stop();
            }
        }
    }

    /// Everyone starts out facing the same way, planets too
    /// ([`START_HEADING`]).
    pub fn new(pieces: Vec<Piece>) -> Self {
        let mut pieces = pieces;
        for p in &mut pieces {
            p.heading = START_HEADING;
        }
        Self {
            pieces,
            now: 0,
            played: false,
            bodies: None,
            ways: None,
        }
    }

    /// Task forces go after their enemies as the original's do from now on
    /// ([`Course`]), around `bodies` and each other when somebody has `played`
    /// or watches the battle.
    pub(crate) fn finds_ways(&mut self, bodies: Vec<(Point, i64)>, played: bool, rng: GameRng) {
        for p in &mut self.pieces {
            if p.heading == START_HEADING {
                p.heading = crate::battle_ways::START;
            }
        }
        self.ways = Some(Box::new(Ways {
            bodies,
            played,
            rng,
            here: vec![true; self.pieces.len()],
            ships: Vec::new(),
            covers_apart: false,
        }));
    }

    /// Those on cover orders, and what is in the way, are as until network protocol 86
    /// ([`Ways::covers_apart`]).
    fn covers_apart(&self) -> bool {
        self.ways.as_ref().map_or(true, |w| w.covers_apart)
    }

    /// They are so.
    pub(crate) fn cover_apart(&mut self) {
        if let Some(ways) = &mut self.ways {
            ways.covers_apart = true;
        }
    }

    /// Whether they do.
    pub(crate) fn has_ways(&self) -> bool {
        self.ways.is_some()
    }

    /// Which pieces are still in the battle: the others are in nobody's way.
    pub(crate) fn still_here(&mut self, here: &[bool]) {
        if let Some(ways) = &mut self.ways {
            ways.here.clear();
            ways.here.extend_from_slice(here);
        }
    }

    /// Whether no planet or moon but one that stands at piece `e` is between
    /// that and a place `off` from it (`0x548e50`).
    pub(crate) fn open_to(&self, e: usize, off: Point) -> bool {
        let at = self.pieces[e].place();
        let from = [at[0] + off[0], at[1] + off[1]];
        let mut bodies = self.ways.iter().flat_map(|w| &w.bodies);
        !bodies.any(|&(c, r)| c != at && crate::battle_ways::crosses(from, at, c, r))
    }

    /// Piece `i`, after an enemy or on its way since that was gone, goes on for
    /// a step.
    fn chase(&mut self, i: usize, ways: &mut Ways) {
        let quarry = self.pieces[i].after.map(|(e, hold, angle)| {
            let q = &self.pieces[e];
            Quarry {
                at: q.at,
                heading: q.heading,
                moves: q.moves(),
                hold,
                angle,
            }
        });
        let others: Vec<Other> = (self.pieces.iter().enumerate())
            .filter(|&(n, q)| n != i && !q.planet && ways.here.get(n) == Some(&true))
            .map(|(n, q)| Other {
                at: match ways.ships.get(n) {
                    _ if ways.covers_apart => q.place(),
                    Some(at) => at.map(Fixed::floor),
                    None => [0, 0],
                },
                heading: q.heading,
                speed: q.pace,
                moves: q.moves(),
            })
            .collect();
        let around = Around {
            bodies: &ways.bodies,
            others: &others,
            played: ways.played,
        };
        let p = &mut self.pieces[i];
        let me = p.mover();
        // What a person had told it before is over.
        (p.goal, p.patrol) = (None, None);
        let course = p.course.get_or_insert_with(Course::default);
        let (at, heading) = course.step(&me, quarry.as_ref(), &around, self.now, &mut ways.rng);
        (p.at, p.heading) = (at, heading);
    }

    /// The planets face +y instead, as until network protocol 78.
    pub fn planets_face_north(&mut self) {
        for p in self.pieces.iter_mut().filter(|p| p.planet) {
            p.heading = 0;
        }
    }

    /// Every piece that moves faces the star instead, as they started until
    /// network protocol 62.
    pub fn face_star(&mut self) {
        for p in self.pieces.iter_mut().filter(|p| !p.planet) {
            p.heading = bearing([Fixed::ZERO - p.at[0], Fixed::ZERO - p.at[1]]);
        }
    }

    /// The time it is brought to.
    pub(crate) fn now(&self) -> i64 {
        self.now
    }

    /// How far piece `a` is from piece `b` for shooting.
    pub fn distance(&self, a: usize, b: usize) -> Fixed {
        let (p, q) = (&self.pieces[a], &self.pieces[b]);
        let d = length([p.at[0] - q.at[0], p.at[1] - q.at[1]]);
        if q.planet {
            (d - Fixed::from_int(PLANET_SIZE)).max(Fixed::ZERO)
        } else {
            d
        }
    }

    pub fn in_range(&self, a: usize, b: usize) -> bool {
        // As `distance(a, b) <= range`, with no square root: the length
        // rounded down is at most `limit` when its square is below
        // `(limit + 1)` squared.
        let (p, q) = (&self.pieces[a], &self.pieces[b]);
        let range = Fixed::from_int(p.range);
        if range < Fixed::ZERO {
            return false;
        }
        let limit = if q.planet {
            range + Fixed::from_int(PLANET_SIZE)
        } else {
            range
        };
        let next = u128::from(limit.raw().unsigned_abs()) + 1;
        squared([p.at[0] - q.at[0], p.at[1] - q.at[1]]) < next * next
    }

    /// How far apart two pieces are, planets counted from their middles.
    pub fn apart(&self, a: usize, b: usize) -> Fixed {
        let (p, q) = (&self.pieces[a], &self.pieces[b]);
        length([p.at[0] - q.at[0], p.at[1] - q.at[1]])
    }

    /// Whether piece `a` has a clear line of fire to piece `b` (`0x54e3e0`):
    /// no planet but the two themselves stands on it.
    pub fn clear(&self, a: usize, b: usize) -> bool {
        self.clear_from(self.pieces[a].place(), b, Some(a))
    }

    /// [`Map::clear`] from a place, as the piece `but` will be there.
    pub fn clear_from(&self, from: Point, b: usize, but: Option<usize>) -> bool {
        let to = self.pieces[b].place();
        !self.pieces.iter().enumerate().any(|(i, c)| {
            c.planet && i != b && Some(i) != but && crosses(from, to, c.place(), BLOCKS)
        })
    }

    /// The place `hold` from piece `e`, at `angle` from where it faces.
    pub fn beside(&self, e: usize, hold: i64, angle: i64) -> Point {
        let q = &self.pieces[e];
        let there = toward(q.heading + angle, Fixed::from_int(hold));
        on_map([q.at[0] + there[0], q.at[1] + there[1]]).map(Fixed::floor)
    }

    /// The planets' middles.
    fn planets(&self) -> Vec<Point> {
        self.pieces
            .iter()
            .filter(|q| q.planet)
            .map(Piece::place)
            .collect()
    }

    /// Whether a planet stands on the line from `a` to `b`.
    fn blocked(planets: &[Point], a: Point, b: Point) -> bool {
        planets.iter().any(|&c| crosses(a, b, c, BLOCKS))
    }

    /// The way from `from` to `to` around the planets (`0x5afe00`,
    /// `0x5adf20`): a search over cells of 600 in a box around both ends,
    /// 3400 wider all round, then up to four times that when there is
    /// none. A cell within a planet is closed and one near it dearer; a
    /// step costs its cell, half as much again when it turns, and the
    /// guess is the cells left across and up. Every second cell is kept,
    /// then only those needed to see from one to the next (`0x5ae890`),
    /// and the way ends at `to`. `None` when there is no way.
    pub fn way(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        let planets = self.planets();
        (1..=PATH_TRIES).find_map(|n| way_in(&planets, from, to, PATH_PAD * n))
    }

    /// Plan piece `i`'s way to its goal when a planet stands in the way,
    /// in a battle someone plays.
    fn steer(&mut self, i: usize, planets: &[Point]) {
        let p = &self.pieces[i];
        let Some(goal) = p.goal else {
            return;
        };
        if !self.played || p.planet || planets.is_empty() {
            return;
        }
        let at = p.place();
        let to = goal.map(Fixed::floor);
        if !Map::blocked(planets, at, to) {
            self.pieces[i].path.clear();
            self.pieces[i].path_for = None;
            return;
        }
        let near = p.path_for.is_some_and(|f| {
            let d = length([f[0] - goal[0], f[1] - goal[1]]);
            d <= Fixed::from_int(CELL)
        });
        if near && !p.path.is_empty() {
            return;
        }
        let way = self.way(at, to).unwrap_or_default();
        let p = &mut self.pieces[i];
        p.path = way.into_iter().map(|w| w.map(Fixed::from_int)).collect();
        // The last is the goal itself.
        p.path.pop();
        p.path_for = Some(goal);
    }

    /// Where piece `p`, on cover orders, hides (`0x54c5f0`, `0x54cdc0`).
    ///
    /// A map of 600 cells covers everything still in the battle, with a
    /// margin of 3400. Each enemy that shoots casts a shadow through each of the
    /// piece's side's other task forces, as wide as those are (1200), out to the
    /// map's far corner. The planet and its moons cast one too, as wide as
    /// they are: for their owner's side as a task force does, for an enemy of
    /// theirs none, and for both sides one worth 10 when nobody in the battle
    /// owns them ([`Bodies`]). Each shadow adds its worth to its cells (a byte,
    /// which wraps), and the piece goes to the first cell that comes out
    /// highest. With nothing to hide behind it goes to a place rolled at
    /// random (`0x54be60`).
    pub fn hide(&mut self, p: usize, alive: &[bool], rng: &mut GameRng) {
        let Some(bodies) = &self.bodies else {
            return self.hide_behind_any_planet(p, alive, rng);
        };
        let side = self.pieces[p].side;
        let here = (0..self.pieces.len())
            .filter(|&q| q != p && alive.get(q).copied().unwrap_or(false))
            .map(|q| &self.pieces[q])
            .filter(|q| !q.planet || q.side != side);
        // Whoever the computer leads has been weighed up before, and then
        // counts even when it can do no harm (`+0x83`).
        let mut threats: Vec<&Piece> = here
            .clone()
            .filter(|q| q.side != side)
            .filter(|q| q.range > 0 || !(q.planet || q.circles || q.held))
            .collect();
        let ours = here.clone().filter(|q| q.side == side);
        let mut walls: Vec<(u8, (Point, i64, u8))> = ours
            .map(|q| (q.listed(), (q.place(), SHIP_SHADE, SHIP_WEIGHT)))
            .collect();
        let weight = match bodies.side {
            None => Some(PLANET_WEIGHT),
            Some(owner) => (owner == side).then_some(SHIP_WEIGHT),
        };
        if let Some(weight) = weight {
            let all = bodies.all.iter();
            walls.extend(all.map(|&(at, wide)| (LISTED_PLANET, (at, wide, weight))));
        }
        if walls.is_empty() {
            self.wander(p, rng);
            return;
        }
        let places = here.map(Piece::place);
        let places: Vec<Point> = places.chain(bodies.all.iter().map(|b| b.0)).collect();
        // Of cells in as much shade the first to be so wins, so it matters
        // which shadows come first.
        let corners = if self.covers_apart() {
            CORNERS_BEFORE
        } else {
            threats.sort_by_key(|q| q.listed());
            walls.sort_by_key(|w| w.0);
            CORNERS
        };
        let threats: Vec<Point> = threats.into_iter().map(Piece::place).collect();
        let walls: Vec<_> = walls.into_iter().map(|w| w.1).collect();
        let to = Shade::new(&places, corners).cast(&threats, &walls);
        self.make_for(p, to);
    }

    /// Piece `p`, on cover orders, makes for `to`. One movement order is kept
    /// for all the places it hides at (`0x54c030`, `0x54c1f0`): it goes on as
    /// it was until it next plans its way.
    fn make_for(&mut self, p: usize, to: Point) {
        let apart = self.covers_apart();
        let p = &mut self.pieces[p];
        if !apart {
            (p.goal, p.patrol) = (None, None);
            p.course
                .get_or_insert_with(Course::default)
                .make_for(to.map(Fixed::from_int));
        } else {
            p.go(to, false);
        }
    }

    /// A place rolled at random (`0x54be60`).
    fn wander(&mut self, p: usize, rng: &mut GameRng) {
        let mut roll = || rng.range_i64(0, WANDER) - rng.range_i64(0, WANDER);
        let to = [roll(), roll()];
        self.make_for(p, to);
    }

    /// [`Map::hide`] as until network protocol 72: behind every armed planet,
    /// the enemy's too, which is worth 10 of a ship's shadow.
    fn hide_behind_any_planet(&mut self, p: usize, alive: &[bool], rng: &mut GameRng) {
        let side = self.pieces[p].side;
        let here: Vec<usize> = (0..self.pieces.len())
            .filter(|&q| q != p && alive.get(q).copied().unwrap_or(false))
            .collect();
        let threats: Vec<Point> = here
            .iter()
            .map(|&q| &self.pieces[q])
            .filter(|q| q.side != side && q.range > 0)
            .map(Piece::place)
            .collect();
        let blockers: Vec<(Point, i64, u8)> = here
            .iter()
            .map(|&q| &self.pieces[q])
            .filter(|q| q.planet || q.side == side)
            .map(|q| {
                if q.planet {
                    (q.place(), PLANET_SIZE, PLANET_WEIGHT)
                } else {
                    (q.place(), SHIP_SHADE, SHIP_WEIGHT)
                }
            })
            .collect();
        if blockers.is_empty() {
            self.wander(p, rng);
            return;
        }
        let axis = |i: usize| {
            let all = here.iter().map(|&q| self.pieces[q].place()[i]);
            let lo = all.clone().min().unwrap_or(0) - MARGIN;
            let hi = all.max().unwrap_or(0) + MARGIN;
            (fit(lo), fit(hi))
        };
        let (x, y) = (axis(0), axis(1));
        let cells = |(lo, hi): (i64, i64)| ((hi - lo + CELL - 1) / CELL).max(1);
        let (w, h) = (cells(x), cells(y));
        let far = length([x.1 - x.0, y.1 - y.0].map(Fixed::from_int)).trunc();
        let origin = [snap(x.0), snap(y.0)];
        let mut grid = vec![0u8; (w * h) as usize];
        let mut best = (0u8, 0i64);
        for &t in &threats {
            for &(b, radius, weight) in &blockers {
                let quad = shadow(t, b, radius, far);
                let span = |i: usize| {
                    let lo = quad.iter().map(|q| q[i]).min().unwrap_or(0);
                    let hi = quad.iter().map(|q| q[i]).max().unwrap_or(0);
                    ((lo - origin[i]) / CELL, (hi - origin[i]) / CELL)
                };
                let ((c0, c1), (r0, r1)) = (span(0), span(1));
                for r in r0.max(0)..=r1.min(h - 1) {
                    let row = [origin[0], origin[1] + r * CELL];
                    let runs = inside_row(&quad, row, (c0.max(0), c1.min(w - 1)));
                    for c in runs.into_iter().flat_map(|(a, b)| a..=b) {
                        let k = r * w + c;
                        let cell = &mut grid[k as usize];
                        *cell = cell.wrapping_add(weight);
                        if *cell > best.0 {
                            best = (*cell, k);
                        }
                    }
                }
            }
        }
        let to = [origin[0] + best.1 % w * CELL, origin[1] + best.1 / w * CELL];
        self.pieces[p].go(to, false);
    }

    /// Move everything on to `t`. Each piece after an enemy makes for its
    /// place at the enemy, and again whenever the enemy is further off
    /// than it wants (`0x54fd40`).
    pub fn advance(&mut self, t: i64) {
        let planets = self.planets();
        let mut ways = self.ways.take();
        while self.now + STEP <= t {
            self.now += STEP;
            for i in 0..self.pieces.len() {
                let p = &self.pieces[i];
                let flies = !p.planet && (p.after.is_some() || p.course.is_some());
                if let Some(ways) = ways.as_mut().filter(|_| flies) {
                    self.chase(i, ways);
                    continue;
                }
                let Some((enemy, hold, angle)) = self.pieces[i].after else {
                    let p = &self.pieces[i];
                    if p.led || p.cover.is_some() || p.circles {
                        self.steer(i, &planets);
                        self.pieces[i].advance(ways.is_some());
                    }
                    continue;
                };
                let e = &self.pieces[enemy];
                let there = toward(e.heading + angle, Fixed::from_int(hold));
                let goal = [e.at[0] + there[0], e.at[1] + there[1]];
                let p = &self.pieces[i];
                let off = length([p.at[0] - e.at[0], p.at[1] - e.at[1]]);
                if off > Fixed::from_int(hold) || p.goal.is_some() {
                    self.pieces[i].goal = Some(on_map(goal));
                }
                self.steer(i, &planets);
                self.pieces[i].advance(ways.is_some());
            }
            if let Some(ways) = &mut ways {
                ways.trail(&self.pieces);
            }
        }
        self.ways = ways;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_and_lengths() {
        let f = Fixed::from_int;
        assert_eq!(length([f(3), f(-4)]), f(5));
        assert_eq!(length([f(60_000), f(0)]), f(60_000));
        assert_eq!(length([f(0), f(0)]), f(0));
        for h in [0, 1, 700, 2048, 3000, 4096, 5000, 6144, 8191] {
            let back = bearing(toward(h, f(10_000)));
            let off = (back - h).rem_euclid(CIRCLE);
            assert!(off <= 1 || off == CIRCLE - 1, "{h} {back}");
        }
    }

    #[test]
    fn the_best_range_is_out_of_the_enemys_reach() {
        let gun = |end: i64| {
            let w = weapon(end);
            move |d| damage_rate(&w, &Shot::at(d))
        };
        // The enemy reaches 3400 (band 1), we reach further: band 2.
        assert_eq!(best_range(gun(20_000), gun(5_000)), 3_400);
        // It reaches further than we do: where the odds are best.
        assert!(best_range(gun(5_000), gun(20_000)) <= 3_400);
        // Nothing to fear: as near as it goes.
        assert_eq!(best_range(gun(5_000), |_| Fixed::ZERO), 1_700);
        assert_eq!(best_range(|_| Fixed::ZERO, gun(5_000)), STAY_AWAY);
    }

    /// The square root the port used before plan row 8.2 (Newton's steps
    /// from above), for the faster one to be checked against.
    fn newton(n: u128) -> u128 {
        if n == 0 {
            return 0;
        }
        let n = n as i128;
        let mut x = 1i128 << ((128 - n.leading_zeros()) / 2 + 1);
        loop {
            let next = (x + n / x) / 2;
            if next >= x {
                return x as u128;
            }
            x = next;
        }
    }

    #[test]
    fn the_fast_square_root_is_the_old_one() {
        let mut rng = moo3_core::GameRng::new(82);
        let mut cases: Vec<u128> = (0..2_000).collect();
        for k in 1..62u32 {
            let r = 1u128 << k;
            cases.extend([r * r - 1, r * r, r * r + 1, r - 1, r, r + 1]);
        }
        for _ in 0..20_000 {
            let raw = |rng: &mut moo3_core::GameRng| {
                u128::from(rng.range_i64(0, i64::MAX).unsigned_abs() >> rng.range_i64(0, 40))
            };
            let (a, b) = (raw(&mut rng), raw(&mut rng));
            cases.push(a * a + b * b);
            cases.push(a * a);
        }
        for n in cases {
            assert_eq!(floor_sqrt(n), newton(n), "{n}");
        }
    }

    #[test]
    fn in_range_is_the_distance_within_the_range() {
        let mut rng = moo3_core::GameRng::new(8);
        for _ in 0..20_000 {
            let mut at = || {
                [
                    rng.range_i64(-40_000, 40_000),
                    rng.range_i64(-40_000, 40_000),
                ]
            };
            let (a, b) = (at(), at());
            let range = rng.range_i64(-10, 12_000);
            for planet in [false, true] {
                let other = if planet {
                    Piece::planet(1, b, 0)
                } else {
                    Piece::new(1, b, Fixed::ONE, 0)
                };
                let map = Map::new(vec![Piece::new(0, a, Fixed::ONE, range), other]);
                let old = map.distance(0, 1) <= Fixed::from_int(range);
                assert_eq!(map.in_range(0, 1), old, "{a:?} {b:?} {range} {planet}");
            }
        }
    }

    /// Whether a point is inside, cell by cell.
    fn inside(quad: &[Point; 4], p: Point) -> bool {
        let mut sign = 0i64;
        for k in 0..4 {
            let (a, b) = (quad[k], quad[(k + 1) % 4]);
            let cross = i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
                - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0]);
            let s = cross.signum() as i64;
            if s == 0 {
                continue;
            }
            if sign == 0 {
                sign = s;
            } else if s != sign {
                return false;
            }
        }
        true
    }

    #[test]
    fn a_rows_runs_are_the_cells_inside() {
        let mut rng = moo3_core::GameRng::new(12);
        for n in 0..20_000 {
            // Some of them small, crossed or flat.
            let size = [2, 5, 60][n % 3];
            let mut at = || {
                let mut roll = || rng.range_i64(-size, size + 1) * CELL;
                [roll(), roll()]
            };
            let quad = [at(), at(), at(), at()];
            let row = at();
            let runs = inside_row(&quad, row, (-3, 90));
            let got: Vec<i64> = runs.into_iter().flat_map(|(a, b)| a..=b).collect();
            let want: Vec<i64> = (-3..=90)
                .filter(|c| inside(&quad, [row[0] + c * CELL, row[1]]))
                .collect();
            assert_eq!(got, want, "{quad:?} {row:?}");
        }
    }

    #[test]
    fn the_guessed_bearing_is_the_searched_one() {
        let searched = |v: [Fixed; 2]| {
            let left = |heading: i64| {
                let d = toward(heading, Fixed::ONE).map(|f| i128::from(f.raw()));
                d[0] * i128::from(v[1].raw()) - d[1] * i128::from(v[0].raw())
            };
            let near = left(0) > 0 || (left(0) == 0 && v[1] >= Fixed::ZERO);
            search_bearing(left, if near { 0 } else { CIRCLE / 2 })
        };
        let mut rng = moo3_core::GameRng::new(13);
        for n in 0..60_000 {
            let size = [2, 300, 1 << 20, 1 << 33][n % 4];
            let v = [0, 1].map(|_| Fixed::from_raw(rng.range_i64(-size, size + 1)));
            assert_eq!(bearing(v), searched(v), "{v:?}");
        }
    }

    #[test]
    fn an_attacker_closes_in_and_stays() {
        let f = Fixed::from_int;
        let mut ship = Piece::new(0, [0, 20_000], f(1500), 6_000);
        ship.after = Some((1, 4_000, 4096 - START_HEADING));
        let planet = Piece::planet(1, [0, 0], 6_000);
        let mut map = Map::new(vec![ship, planet]);
        assert_eq!(map.pieces[0].heading, START_HEADING);
        map.face_star();
        assert!(!map.in_range(0, 1));
        // 325.65 a second.
        map.advance(1_000);
        let d = map.distance(0, 1);
        assert!(d > f(15_740) && d < f(15_747), "{d:?}");
        map.advance(15_000);
        assert!(map.in_range(0, 1));
        let there = map.distance(0, 1);
        assert!(there <= f(3_001), "{there:?}");
        map.advance(20_000);
        assert_eq!(map.distance(0, 1), there);
    }

    #[test]
    fn a_planet_faces_as_everyone_does_at_the_start() {
        let planet = Piece::planet(1, [0, 0], 6_000);
        let mut map = Map::new(vec![Piece::new(0, [0, 9_000], Fixed::ONE, 0), planet]);
        // The place 300 ahead of it that fighters make for, as read out of
        // the running original at Tania: [179, 241].
        let ahead = map.beside(1, 300, 0);
        assert!((178..=180).contains(&ahead[0]), "{ahead:?}");
        assert!((240..=242).contains(&ahead[1]), "{ahead:?}");
        map.planets_face_north();
        assert_eq!(map.beside(1, 300, 0), [0, 300]);
        assert_eq!(map.pieces[0].heading, START_HEADING);
    }

    #[test]
    fn a_line_crosses_a_circle_it_comes_near() {
        assert!(crosses([-5_000, 0], [5_000, 0], [0, 500], 1_000));
        assert!(!crosses([-5_000, 0], [5_000, 0], [0, 1_500], 1_000));
        // Past the line's end it does not.
        assert!(!crosses([-5_000, 0], [-2_000, 0], [0, 0], 1_000));
    }

    #[test]
    fn the_way_goes_round_a_planet() {
        let map = Map::new(vec![Piece::planet(1, [0, 0], 0)]);
        let (from, to) = ([-10_000, 0], [10_000, 0]);
        let way = map.way(from, to).unwrap();
        assert_eq!(way.last(), Some(&to));
        let planets = map.planets();
        let mut at = from;
        for &w in &way {
            assert!(!Map::blocked(&planets, at, w), "{at:?} {w:?} in {way:?}");
            at = w;
        }
        // Not far out of its way.
        assert!(way.iter().all(|w| w[1].abs() <= 3_000), "{way:?}");
    }

    #[test]
    fn in_a_played_battle_a_task_force_steers_round_a_planet() {
        let f = Fixed::from_int;
        let run = |played: bool| {
            let mut map = Map::new(vec![
                Piece::new(0, [-12_000, 0], f(1500), 1_000),
                Piece::planet(1, [0, 0], 0),
            ]);
            map.played = played;
            map.pieces[0].led = true;
            map.pieces[0].go([12_000, 0], false);
            let mut closest = i64::MAX;
            for t in (100..=20_000).step_by(100) {
                map.advance(t);
                let at = map.pieces[0].place();
                closest = closest.min((at[0] * at[0] + at[1] * at[1]) as i64);
            }
            (map.pieces[0].place(), closest)
        };
        let (end, closest) = run(true);
        assert_eq!(end, [12_000, 0]);
        assert!(closest >= BLOCKS * BLOCKS, "{closest}");
        // Nobody watching: straight through, as in the original.
        let (end, closest) = run(false);
        assert_eq!(end, [12_000, 0]);
        assert!(closest < BLOCKS * BLOCKS);
    }

    #[test]
    fn a_shadow_runs_away_from_the_threat() {
        // A threat to the south of a ship at the middle: the strip starts
        // just north of the ship and runs on north.
        let quad = shadow([0, -10_000], [0, 0], 1_200, 20_000);
        assert_eq!(quad[0], [-1_200, 1_800]);
        assert_eq!(quad[1], [1_200, 1_800]);
        assert!(quad[2][1] > 20_000 && quad[3][1] > 20_000, "{quad:?}");
        assert!(inside(&quad, [0, 6_000]));
        assert!(!inside(&quad, [0, -6_000]));
        assert!(!inside(&quad, [6_000, 3_000]));
    }

    #[test]
    fn a_task_force_on_cover_orders_hides_behind_its_side() {
        let f = Fixed::from_int;
        let mut rng = GameRng::new(3);
        let mut hider = Piece::new(0, [8_000, -4_000], f(1500), 1_000);
        hider.cover = Some(Cover::default());
        let wall = Piece::new(0, [0, 0], f(1500), 1_000);
        let enemy = Piece::new(1, [0, -12_000], f(1500), 5_000);
        let mut map = Map::new(vec![hider, wall, enemy]);
        map.hide(0, &[true; 3], &mut rng);
        // Behind the other task force, as seen from the enemy.
        let goal = map.pieces[0].goal.map(|g| g.map(Fixed::trunc)).unwrap();
        assert!(goal[1] >= 1_800, "{goal:?}");
        assert!(goal[0].abs() <= 1_200, "{goal:?}");
        // It moves there.
        map.advance(60_000);
        assert_eq!(map.pieces[0].place(), goal);
    }

    /// Where a task force at (8000, -4000) hides from an enemy in the south,
    /// with a planet at the middle that `owner` has and perhaps a friend at
    /// (9000, 0).
    fn hides_at(owner: Option<u8>, friend: bool) -> Point {
        let f = Fixed::from_int;
        let mut hider = Piece::new(0, [8_000, -4_000], f(1500), 1_000);
        hider.cover = Some(Cover::default());
        let mut enemy = Piece::new(1, [0, -12_000], f(1500), 5_000);
        enemy.led = true;
        let mut pieces = vec![hider, enemy];
        if friend {
            pieces.push(Piece::new(0, [9_000, 0], f(1500), 1_000));
        }
        let mut map = Map::new(pieces);
        map.bodies = Some(Bodies {
            all: vec![([0, 0], 1_200)],
            side: owner,
        });
        map.hide(0, &[true; 3], &mut GameRng::new(3));
        map.pieces[0].goal.map(|g| g.map(Fixed::trunc)).unwrap()
    }

    /// Whether that is behind the planet.
    fn behind_planet(at: Point) -> bool {
        at[0].abs() <= 1_800 && at[1] >= 1_200
    }

    #[test]
    fn nobody_hides_behind_the_enemys_planet() {
        // Behind the friend, whoever else is about.
        let friend = hides_at(Some(1), true);
        assert!(friend[0] > 6_000 && friend[1] > 0, "{friend:?}");
        // A place at random without one.
        let alone = hides_at(Some(1), false);
        assert!(alone.iter().all(|v| v.abs() < WANDER), "{alone:?}");
        assert!(!behind_planet(alone), "{alone:?}");
    }

    #[test]
    fn a_planet_nobody_in_the_battle_owns_is_the_best_cover() {
        let at = hides_at(None, true);
        assert!(behind_planet(at), "{at:?}");
        let own = hides_at(Some(0), false);
        assert!(behind_planet(own), "{own:?}");
    }

    /// The battle at Tania as a recording of the original starts, the enemy in
    /// the south: its ten task forces, the planet with its two moons, and our
    /// system ships.
    fn tania(apart: bool) -> Map {
        let f = Fixed::from_int;
        let x = [
            0, -3_600, 3_600, -7_200, 7_200, -1_800, -5_400, 1_800, -9_000, 5_400,
        ];
        let forces = x.iter().enumerate();
        let mut ships = Piece::new(1, [4_675, 0], f(1_500), 6_000);
        ships.system = true;
        let mut pieces = vec![ships];
        pieces.extend(forces.map(|(n, &x)| {
            let y = if n < 5 { -31_875 } else { -35_475 };
            Piece::new(0, [x, y], f(1_500), 6_000)
        }));
        pieces.push(Piece::planet(1, [0, 0], 6_000));
        let moons = [[-7_363, -1_429], [5_571, 12_887]];
        pieces.extend(moons.map(|at| Piece::planet(1, at, 0)));
        let mut map = Map::new(pieces);
        map.bodies = Some(Bodies {
            all: vec![([0, 0], 1_200), (moons[0], 600), (moons[1], 600)],
            side: Some(1),
        });
        map.finds_ways(Vec::new(), true, GameRng::new(3));
        if apart {
            map.cover_apart();
        }
        map
    }

    /// Where the original's carriers first make for in that battle. What they
    /// hide behind and from is the same for all, but for themselves.
    #[test]
    fn carriers_hide_where_the_originals_do() {
        let first = |n: usize, apart: bool| {
            let mut map = tania(apart);
            map.hide(n, &[true; 14], &mut GameRng::new(3));
            let p = &map.pieces[n];
            let goal = p.goal.or_else(|| p.course.as_ref().and_then(Course::goal));
            goal.map(|g| g.map(Fixed::trunc)).unwrap()
        };
        assert_eq!(first(1, false), [-12_000, -37_200]);
        for n in [3, 5, 10] {
            assert_eq!(first(n, false), [-10_800, -37_200], "force {n}");
        }
        assert_eq!(first(9, false), [-7_200, -37_200]);
        // Until network protocol 86 they made for somewhere else.
        assert_ne!(first(5, true), [-10_800, -37_200]);
    }

    /// Nobody goes round another task force on the first way that is planned,
    /// nor did those on cover orders at all until network protocol 86.
    #[test]
    fn those_who_hide_go_round_task_forces_from_their_second_way_on() {
        let nearest = |far: i64, apart: bool| {
            let f = Fixed::from_int;
            let mut hider = Piece::new(0, [-far, 10_000], f(1_500), 1_000);
            hider.cover = Some(Cover::default());
            let other = Piece::new(1, [0, 10_000], f(1_500), 1_000);
            let mut map = Map::new(vec![hider, other]);
            map.finds_ways(Vec::new(), true, GameRng::new(3));
            if apart {
                map.cover_apart();
            }
            map.make_for(0, [12_000, 10_000]);
            (1..=600)
                .map(|t| {
                    map.advance(t * STEP);
                    map.distance(0, 1)
                })
                .min()
                .unwrap()
        };
        let near = Fixed::from_int(700);
        assert!(nearest(12_000, false) > near);
        assert!(nearest(12_000, true) < near);
        // Past it before there is a second way.
        assert!(nearest(1_000, false) < near);
    }

    #[test]
    fn with_nothing_to_hide_behind_it_wanders() {
        let f = Fixed::from_int;
        let mut rng = GameRng::new(5);
        let mut hider = Piece::new(0, [8_000, -4_000], f(1500), 1_000);
        hider.cover = Some(Cover::default());
        let enemy = Piece::new(1, [0, -12_000], f(1500), 5_000);
        let mut map = Map::new(vec![hider, enemy]);
        map.hide(0, &[true; 2], &mut rng);
        let goal = map.pieces[0].goal.map(|g| g.map(Fixed::trunc)).unwrap();
        assert!(goal.iter().all(|v| v.abs() < WANDER), "{goal:?}");
    }

    #[test]
    fn a_led_task_force_goes_where_it_is_told() {
        let f = Fixed::from_int;
        // 325.65 a second.
        let mut ship = Piece::new(0, [0, 0], f(1500), 6_000);
        ship.led = true;
        let mut map = Map::new(vec![ship]);
        map.face_star();
        map.advance(1_000);
        assert_eq!(map.pieces[0].place(), [0, 0]);
        map.pieces[0].go([0, 3_000], false);
        map.advance(3_000);
        assert_eq!(map.pieces[0].place(), [0, 3_000]);
        // There and back again, for as long as it takes.
        map.pieces[0].go([0, -3_000], true);
        let mut seen = [false; 2];
        for t in (3_000..20_000).step_by(20) {
            map.advance(t);
            seen[0] |= map.pieces[0].place() == [0, -3_000];
            seen[1] |= seen[0] && map.pieces[0].place() == [0, 3_000];
        }
        assert_eq!(seen, [true; 2]);
        // Halted on its way, it runs on 600.
        let from = map.pieces[0].place();
        map.pieces[0].halt();
        map.advance(30_000);
        let d = map.pieces[0].place();
        let far = (d[0] - from[0]).pow(2) + (d[1] - from[1]).pow(2);
        assert!((598 * 598..=602 * 602).contains(&far), "{far}");
        // At rest, it stays.
        map.pieces[0].halt();
        map.advance(31_000);
        assert_eq!(map.pieces[0].place(), d);
    }

    fn weapon(end: i64) -> Weapon {
        let f = Fixed::from_int;
        Weapon {
            max_accuracy: Fixed::ONE,
            accuracy_start: f(1000),
            accuracy_end: f(end),
            near_damage: f(10),
            far_damage: f(5),
            damage_start: f(1000),
            damage_end: f(end),
            damage_delta: None,
            shots: 1,
            fire_delay: f(2),
            shield_penetration: Fixed::ONE,
            armor_piercing: Fixed::ONE,
            visual: 0,
        }
    }

    #[test]
    fn the_longest_range_sets_the_distance() {
        assert_eq!(longest_range([].iter()), 0);
        // Nothing at 5100 any more, so the band before it.
        assert_eq!(longest_range([weapon(5100)].iter()), 3400);
        assert_eq!(longest_range([weapon(5100), weapon(9000)].iter()), 8500);
        assert_eq!(longest_range([weapon(900_000)].iter()), EDGE);
        assert_eq!(start_distance(0), 5_000);
        assert_eq!(start_distance(8_500), 10_625);
        assert_eq!(start_distance(EDGE), 60_000);
    }

    #[test]
    fn a_side_stands_in_two_rows() {
        let at = ranks(8, [0, 1], 10_000);
        assert_eq!(
            at[..5],
            [
                [0, 10_000],
                [3600, 10_000],
                [-3600, 10_000],
                [7200, 10_000],
                [-7200, 10_000]
            ]
        );
        assert_eq!(at[5..], [[1800, 13_600], [5400, 13_600], [-1800, 13_600]]);
    }

    #[test]
    fn the_holder_stands_around_the_star() {
        assert_eq!(
            ring(4),
            [[RING, 0], [0, RING], [-RING, 0], [0, -RING]].to_vec()
        );
        for seed in 0..40 {
            let mut rng = GameRng::new(seed);
            let [them, us] = place([1, 3], [&[], &[[0, 0]]], [false, true], 20_000, &mut rng);
            assert_eq!(us, ring(3));
            let out = them[0].map(i64::abs);
            assert!(out == [20_000, 20_000] || out == [0, 20_000] || out == [20_000, 0]);
            // Too near the star: further out.
            let [them, _] = place([1, 0], [&[], &[[0, 0]]], [false, true], 6_000, &mut rng);
            assert_eq!(them[0].map(i64::abs).iter().max(), Some(&9_400));
        }
    }

    #[test]
    fn two_holders_face_each_other() {
        let mut straight = 0;
        for seed in 0..200 {
            let mut rng = GameRng::new(seed);
            let [a, b] = place([1, 1], [&[], &[]], [true, true], 20_000, &mut rng);
            let (a, b) = (a[0], b[0]);
            assert!(a[0] * b[0] + a[1] * b[1] < 0, "{a:?} {b:?}");
            straight += u32::from(a == [-b[0], -b[1]]);
        }
        assert!((30..110).contains(&straight), "{straight}");
    }
}
