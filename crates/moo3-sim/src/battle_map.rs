//! Where a space battle's task forces start, and how they move.
//!
//! The original works this out when it sets a battle up (`0x4762d0`, see
//! docs/reverse-engineering/combat-and-columns.md, "Where the sides
//! start"). The star is at the middle of a map that runs from -[`EDGE`] to
//! [`EDGE`] both ways.

use moo3_core::trig::sin_cos;
use moo3_core::{Fixed, GameRng};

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

/// Where a system's planets stand in a battle (`0x46b480`): the first at
/// 7500 from the star and each other at 4680 for its `orbit` and one
/// more, every one some way further round than the one before.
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
const CIRCLE: i64 = 8192;
/// How much time one step of the movement takes, in hundredths of a
/// second. The original moves its ships every frame.
const STEP: i64 = 10;
/// How much nearer a planet counts for shooting at it (`0x90d8b0`).
const PLANET_SIZE: i64 = 1_000;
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub side: u8,
    /// Planets do not move, and count as nearer than they are.
    pub planet: bool,
    /// Its place, in 1/65536.
    at: [Fixed; 2],
    /// Where it faces: 0 is +y, turning toward -x.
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
    /// The other end of its patrol.
    patrol: Option<[Fixed; 2]>,
}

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
            patrol: None,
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

    /// In 8192nds of a circle: 0 is +y, turning toward -x.
    pub fn heading(&self) -> i64 {
        self.heading
    }

    /// Drop everything it was doing.
    pub(crate) fn stop(&mut self) {
        self.after = None;
        self.goal = None;
        self.patrol = None;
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
        let moving = self.goal.is_some();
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
    /// steps of the circle in a second as it moves.
    fn advance(&mut self) {
        let Some(goal) = self.goal else {
            return;
        };
        let off = [goal[0] - self.at[0], goal[1] - self.at[1]];
        let way = length(off);
        let stride = (self.pace * Fixed::from_int(STEP)).div_int(100);
        if way <= stride {
            self.at = goal;
            self.goal = self.patrol;
            self.patrol = self.patrol.map(|_| goal);
            return;
        }
        let turn = (bearing(off) - self.heading).rem_euclid(CIRCLE);
        let most = (stride * Fixed::from_int(2)).trunc().max(1);
        self.heading = if turn.min(CIRCLE - turn) <= most.max(0x40) {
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

/// A place, kept on the map.
fn on_map(at: [Fixed; 2]) -> [Fixed; 2] {
    let edge = Fixed::from_int(EDGE);
    at.map(|v| v.max(Fixed::ZERO - edge).min(edge))
}

/// The step `by` long that a heading leads to.
fn toward(heading: i64, by: Fixed) -> [Fixed; 2] {
    let (sin, cos) = sin_cos(heading.rem_euclid(CIRCLE) as u32);
    [Fixed::ZERO - sin * by, cos * by]
}

fn length(v: [Fixed; 2]) -> Fixed {
    let square = |f: Fixed| i128::from(f.raw()) * i128::from(f.raw());
    let n = square(v[0]) + square(v[1]);
    if n == 0 {
        return Fixed::ZERO;
    }
    // Newton's steps from above end at the root, rounded down.
    let mut x = 1i128 << ((128 - n.leading_zeros()) / 2 + 1);
    loop {
        let next = (x + n / x) / 2;
        if next >= x {
            return Fixed::from_raw(i64::try_from(x).unwrap_or(i64::MAX));
        }
        x = next;
    }
}

/// The heading that leads along `v`.
fn bearing(v: [Fixed; 2]) -> i64 {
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Map {
    pub pieces: Vec<Piece>,
    /// The combat clock it stands at.
    now: i64,
}

impl Map {
    /// Face every piece that moves toward the star, as they start.
    pub fn new(pieces: Vec<Piece>) -> Self {
        let mut pieces = pieces;
        for p in pieces.iter_mut().filter(|p| !p.planet) {
            p.heading = bearing([Fixed::ZERO - p.at[0], Fixed::ZERO - p.at[1]]);
        }
        Self { pieces, now: 0 }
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
        self.distance(a, b) <= Fixed::from_int(self.pieces[a].range)
    }

    /// Move everything on to `t`. Each piece after an enemy makes for its
    /// place at the enemy, and again whenever the enemy is further off
    /// than it wants (`0x54fd40`).
    pub fn advance(&mut self, t: i64) {
        while self.now + STEP <= t {
            self.now += STEP;
            for i in 0..self.pieces.len() {
                let Some((enemy, hold, angle)) = self.pieces[i].after else {
                    if self.pieces[i].led {
                        self.pieces[i].advance();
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
                self.pieces[i].advance();
            }
        }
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

    #[test]
    fn an_attacker_closes_in_and_stays() {
        let f = Fixed::from_int;
        let mut ship = Piece::new(0, [0, 20_000], f(1500), 6_000);
        ship.after = Some((1, 4_000, 4096));
        let planet = Piece::planet(1, [0, 0], 6_000);
        let mut map = Map::new(vec![ship, planet]);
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
    fn a_led_task_force_goes_where_it_is_told() {
        let f = Fixed::from_int;
        // 325.65 a second.
        let mut ship = Piece::new(0, [0, 0], f(1500), 6_000);
        ship.led = true;
        let mut map = Map::new(vec![ship]);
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
