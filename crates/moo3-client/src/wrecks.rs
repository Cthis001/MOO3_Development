//! How a ship goes in a space battle (`0x539570`, `0x52cbc0`, `0x5abac0`):
//! it tumbles on the way it was going for a second or two, explosions run
//! over it, a large one may send out a shock wave, and its pieces fly
//! apart. The notes are in
//! `docs/reverse-engineering/combat-and-columns.md` ("How a ship goes").

use std::f32::consts::{PI, TAU};

use moo3_core::GameRng;

/// Seconds a fighter takes to go (`0x3e19999a`); a ship takes
/// 1 to 1.74.
const FIGHTER_LIFE: f32 = 0.15;
/// How far into it the explosions on a dying ship begin (`0x90c7dc`), and
/// how many there are: one a frame.
const BURSTS_FROM: f32 = 0.7;
const BURSTS: usize = 4;
const BURST_STEP: f32 = 1.0 / 60.0;
/// Its three turns, in radians a second.
const TUMBLE: f32 = PI / 2.0;
/// The shock wave runs from here to the end (`0x90c68c`), out to this far
/// from the ship for each step of its class, at this much light at first.
const WAVE_FROM: f32 = 0.75;
const WAVE_REACH: f32 = 500.0;
const WAVE_LIGHT: f32 = 0.5;
/// The size of a piece by the ship's class, from 5 (`0x90c7b4`).
const PIECE_SIZE: [f32; 7] = [0.042, 0.091, 0.139, 0.186, 0.236, 0.285, 0.333];
/// A piece's light goes over this last part of its life (`0x915ec8`).
const FADE_FROM: f32 = 0.8;

/// The class of the smallest ship; fighters and missiles are below it.
pub const SHIP: u8 = 5;
/// The Guardian's class here.
pub const GUARDIAN: u8 = 12;

/// One of the pieces a ship breaks into.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// `debris0` to `debris3`.
    pub object: u8,
    /// Units a second: along the ground's two ways, and up.
    way: [f32; 3],
    /// Turns, where all three begin and how many a second.
    from: f32,
    spin: [f32; 3],
    life: f32,
    pub size: f32,
}

/// Where a piece is at some moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flown {
    /// From where the ship ended.
    pub at: [f32; 3],
    /// Radians about its three axes.
    pub angles: [f32; 3],
    pub light: f32,
}

impl Piece {
    pub fn flown(&self, age: f32) -> Option<Flown> {
        let k = age / self.life;
        if !(0.0..1.0).contains(&k) {
            return None;
        }
        let light = if k <= FADE_FROM {
            1.0
        } else {
            1.0 - (k - FADE_FROM) / (1.0 - FADE_FROM)
        };
        Some(Flown {
            at: self.way.map(|v| v * age),
            angles: self.spin.map(|v| (self.from + v * age) * TAU),
            light,
        })
    }
}

/// A ship's end.
#[derive(Debug, Clone, PartialEq)]
pub struct Wreck {
    /// When it was lost, in seconds into the battle.
    pub since: f32,
    pub life: f32,
    pub class: u8,
    wave: bool,
    pub pieces: Vec<Piece>,
}

impl Wreck {
    /// The end of a ship of `class`, lost at `since`. `by` makes each
    /// one's dice its own; `detail` is the options' space combat detail, 0
    /// to 2.
    pub fn new(class: u8, since: f32, by: u64, detail: u8) -> Wreck {
        let mut rng = GameRng::new(by ^ 0x5395_7000);
        let mut roll = |n: u64| rng.below(n) as f32;
        let life = match class {
            0..SHIP => FIGHTER_LIFE,
            _ => 1.0 + roll(75) * 0.01,
        };
        let wave = match class {
            0..8 | GUARDIAN.. => false,
            8..10 => roll(100) < 20.0,
            _ => roll(100) < 50.0,
        };
        let wave = wave && detail > 0;
        let count = match class {
            0..SHIP => 0,
            GUARDIAN.. => (u32::from(detail.min(2)) + 1) * 100 + 1,
            _ => roll(5) as u32 + u32::from(class) + 2,
        };
        let size = match class {
            GUARDIAN.. => PIECE_SIZE[1],
            _ => PIECE_SIZE[usize::from(class.saturating_sub(SHIP)).min(6)],
        };
        let pieces = (0..count)
            .map(|_| {
                let mut unit = || {
                    let v = [0; 3].map(|_| roll(2_001) / 1_000.0 - 1.0);
                    let long = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                    v.map(|x| x / long.max(0.001))
                };
                let (way, mut spin) = (unit(), unit());
                let speed = 850.0 + roll(100_000) * 0.01;
                let turns = 0.05 + roll(2_000) * 0.001;
                // Never about all three.
                let still = if roll(3) < 1.0 {
                    0
                } else {
                    2 - roll(2) as usize
                };
                spin[still] = 0.0;
                Piece {
                    object: roll(4) as u8,
                    way: way.map(|v| v * speed),
                    from: roll(100) * 0.01,
                    spin: spin.map(|v| v * turns),
                    life: 3.0 + roll(4),
                    size,
                }
            })
            .collect();
        Wreck {
            since,
            life,
            class,
            wave,
            pieces,
        }
    }

    /// How far the ship has turned about each axis `age` seconds after it
    /// was lost; `None` once it is in pieces.
    pub fn tumbled(&self, age: f32) -> Option<f32> {
        (0.0..self.life).contains(&age).then_some(age * TUMBLE)
    }

    /// When its explosions begin, after it was lost.
    pub fn bursts(&self) -> impl Iterator<Item = f32> {
        let from = self.life * BURSTS_FROM;
        let last = (self.class >= SHIP).then_some(self.life);
        (0..BURSTS)
            .map(move |i| from + i as f32 * BURST_STEP)
            .chain(last)
    }

    /// The shock wave: how far from the ship it is, and its light.
    pub fn wave(&self, age: f32) -> Option<(f32, f32)> {
        let k = (age / self.life - WAVE_FROM) / (1.0 - WAVE_FROM);
        let on = self.wave && (0.0..1.0).contains(&k);
        on.then(|| {
            let far = WAVE_REACH * f32::from(self.class) * k;
            (far, (1.0 - k) * WAVE_LIGHT)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ship_tumbles_bursts_and_breaks_up() {
        for by in 0..200 {
            let w = Wreck::new(7, 3.0, by, 1);
            assert!((1.0..1.75).contains(&w.life));
            assert!((9..=13).contains(&w.pieces.len()));
            assert_eq!(w.bursts().count(), 5);
            assert!(w.bursts().all(|t| t >= w.life * 0.7 - 0.01));
            assert_eq!(w.tumbled(w.life), None);
            assert_eq!(w.wave(w.life * 0.9), None);
            for p in &w.pieces {
                assert!(p.spin.contains(&0.0));
                let Some(f) = p.flown(1.0) else {
                    panic!("still flying after a second")
                };
                let far = f.at.iter().map(|v| v * v).sum::<f32>().sqrt();
                assert!((849.0..1_851.0).contains(&far), "{far}");
                assert_eq!(f.light, 1.0);
                assert!(p.flown(p.life * 0.99).is_some_and(|f| f.light < 0.1));
                assert_eq!(p.flown(6.1), None);
            }
        }
    }

    #[test]
    fn only_large_ships_send_out_waves() {
        let waves = |class: u8| {
            let all = (0..1_000).map(|by| Wreck::new(class, 0.0, by, 1));
            all.filter(|w| w.wave(w.life * 0.8).is_some()).count()
        };
        assert_eq!(waves(7), 0);
        assert!((150..250).contains(&waves(9)));
        assert!((430..570).contains(&waves(11)));
        let mut wide = (0..50).map(|by| Wreck::new(10, 0.0, by, 1));
        let w = wide.find(|w| w.wave).unwrap_or_else(|| unreachable!());
        let (far, light) = w.wave(w.life * 0.875).unwrap_or_default();
        assert!((far - 2_500.0).abs() < 1.0 && (light - 0.25).abs() < 0.001);
    }

    #[test]
    fn a_fighter_is_gone_at_once() {
        let w = Wreck::new(1, 0.0, 1, 1);
        assert_eq!((w.life, w.pieces.len()), (0.15, 0));
        assert_eq!(w.bursts().count(), 4);
    }
}
