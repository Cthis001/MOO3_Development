//! Where a space battle's task forces start.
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

/// Where each side's task forces start: `count` of them a side, `distance`
/// apart. `planets` are the places of the planets each side holds.
///
/// When one side alone holds planets, its task forces stand in a ring
/// around the star and the other side comes from a random direction.
/// Otherwise both come from a random direction, about opposite each other.
/// (The original picks one side to defend when neither holds a planet,
/// which the caller does by the same rule: see [`defender`].)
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

/// Which side defends when neither holds a planet: even odds.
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

#[cfg(test)]
mod tests {
    use super::*;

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
