//! How fighters fly about once they have got to an enemy (`0x5297a0`,
//! `0x532a10`, `0x532a90`). Each has a spot of its own on a square round
//! their middle, which jumps at random five times a second, and flies at it
//! by as much as it is off a second, turning as fast as it can. The notes
//! are in `docs/reverse-engineering/combat-and-columns.md` ("Fighters over
//! their target").

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use moo3_core::GameRng;

/// How far from its middle the square reaches, and the farthest a spot
/// jumps along each side of it.
const REACH: f32 = 2000.0;
/// Seconds between two jumps (`0x90c6c8`).
const JUMP: f32 = 0.2;
/// How fast a fighter turns: 6400 of 8192 a second (`0x90c6c0`).
const TURN: f32 = TAU * 6400.0 / 8192.0;

/// The ways flown, which many fighters share, each from another moment on:
/// how many, how long one is and the seconds between two of its places.
const WAYS: usize = 64;
const PLACES: usize = 1200;
const EVERY: f32 = 0.1;

/// A place from the middle, and the heading there.
type Place = ([f32; 2], f32);

fn way(n: u64) -> Vec<Place> {
    let mut dice = GameRng::new(n ^ 0x5297_a000);
    let mut jump = || dice.below(2 * REACH as u64) as f32 - REACH;
    let mut spot = [0.0f32; 2];
    let (mut at, mut heading) = ([0.0f32; 2], 0.0f32);
    let steps = (JUMP / EVERY).round() as usize;
    (0..PLACES)
        .map(|i| {
            if i % steps == 0 {
                spot = spot.map(|s| (s + jump()).clamp(-REACH, REACH));
            }
            let off = [spot[0] - at[0], spot[1] - at[1]];
            let turn = ((-off[0]).atan2(off[1]) - heading + PI).rem_euclid(TAU) - PI;
            heading += turn.clamp(-TURN * EVERY, TURN * EVERY);
            let far = off[0].hypot(off[1]) * EVERY;
            let (s, c) = heading.sin_cos();
            at = [at[0] - s * far, at[1] + c * far];
            (at, heading)
        })
        .collect()
}

/// Where fighter `i` is `time` seconds into the battle, from the middle of
/// those it flies with, and its heading.
pub fn about(i: usize, time: f32) -> Place {
    static ALL: OnceLock<Vec<Vec<Place>>> = OnceLock::new();
    let all = ALL.get_or_init(|| (0..WAYS as u64).map(way).collect());
    let way = &all[i % WAYS];
    // Those that share a way are far apart on it.
    let along = time.max(0.0) / EVERY + (i / WAYS * 97) as f32;
    let (n, part) = (along as usize, along.fract());
    let (a, b) = (way[n % PLACES], way[(n + 1) % PLACES]);
    let at = [0, 1].map(|k| a.0[k] + (b.0[k] - a.0[k]) * part);
    (at, a.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fighters_criss_cross_their_target() {
        let all: Vec<Place> = (0..200).map(|i| about(i, 12.3)).collect();
        let far = |p: &Place| p.0[0].abs().max(p.0[1].abs());
        // They fill the square, on every side of its middle.
        assert!(all.iter().all(|p| far(p) < REACH * 1.5));
        let wide = all.iter().filter(|p| far(p) > REACH * 0.4).count();
        assert!((60..190).contains(&wide), "{wide}");
        for k in 0..2 {
            let one_side = all.iter().filter(|p| p.0[k] > 0.0).count();
            assert!((60..140).contains(&one_side), "{one_side}");
        }
        // None stands still, and none jumps.
        for i in 0..200 {
            let (a, b) = (about(i, 12.3).0, about(i, 12.35).0);
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 300.0);
            let (a, b) = (about(i, 12.3).0, about(i, 14.3).0);
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 1.0);
        }
    }
}
