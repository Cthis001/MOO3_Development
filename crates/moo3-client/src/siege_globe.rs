//! The turning planet of ORBITAL ATTACK and GROUND COMBAT: PHASE 2, and
//! the explosions on it (`0x4f4960` and on, plan 9.16).
//!
//! The explosions are drawn on a layer as big as the planet's map, laid
//! over it like clouds but never in shadow. Nothing wipes the layer: each
//! frame of an explosion covers the last where it is not black.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use moo3_core::rng::GameRng;

use crate::image::Image;

/// The explosions' pictures (`Name_01` and on), how many frames each has,
/// and how long the frames are (`0x4f4dc0`).
pub const BOMBS: [(&str, usize); 3] = [("SmallBombA", 12), ("LargeBombA", 12), ("Nuke", 16)];
/// The surface of a planet being destroyed, in its last second.
pub const BURNT: &str = "PIANSSFire3";
/// How many times a second the picture moves on.
const TICKS: f32 = 12.0;
/// The planet turns by a pixel of its map on every so many of them: it does
/// once a tenth of a second has gone by, and is asked at every tick.
const TURN_EVERY: u32 = 2;
/// The least light on the surface (10 of 32, its second shading).
const LEAST_LIGHT: f32 = 10.0 / 32.0;
/// Destroying: explosions a second, for how long.
const DESTROYED: (u32, f32) = (50, 4.0);
/// A ground battle's explosions a second, for how long (`0x441dfc`).
pub const BATTLE: Fire = Fire::Bombs(3, 20.0);

/// How many explosions a second a bombardment of `strength` makes at
/// `level`, and for how long (`0x43e2e0`).
pub fn bombs(strength: u32, level: usize) -> Fire {
    let rate = (f64::from(strength).sqrt() * 0.5 + 1.0) as u32;
    if level > 2 {
        Fire::Bombs(rate + 1, 3.0)
    } else {
        Fire::Bombs(rate, 2.0)
    }
}

/// What is about to happen to the planet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fire {
    /// So many explosions a second, for so many seconds.
    Bombs(u32, f32),
    Destroy,
}

/// An explosion under way.
#[derive(Debug, Clone, Copy)]
struct Bomb {
    kind: usize,
    at: [usize; 2],
    frame: usize,
}

/// The planet and what burns on it.
pub struct Globe {
    surface: Image,
    burnt: Option<Image>,
    frames: [Vec<Image>; 3],
    /// The explosions' layer.
    layer: Image,
    live: Vec<Bomb>,
    /// Explosions a second, and the seconds left of them.
    rate: u32,
    left: f32,
    /// Seconds not yet paid with an explosion.
    owed: f32,
    destroying: bool,
    /// Pixels of the map the planet has turned.
    turned: u32,
    ticks: u32,
    /// Seconds since the last tick.
    since: f32,
    rng: GameRng,
}

impl Globe {
    /// A planet with `surface` for its map; `picture` finds the others.
    pub fn new(surface: Image, mut picture: impl FnMut(&str) -> Option<Image>) -> Globe {
        let frames = BOMBS.map(|(name, n)| {
            let all = (1..=n).map(|i| picture(&format!("{name}_{i:02}")));
            all.collect::<Option<Vec<_>>>().unwrap_or_default()
        });
        Globe {
            burnt: picture(BURNT),
            frames,
            layer: Image::new(surface.width, surface.height),
            surface,
            live: Vec::new(),
            rate: 0,
            left: 0.0,
            owed: 0.0,
            destroying: false,
            turned: 0,
            ticks: 0,
            since: 0.0,
            rng: GameRng::new(0x4f34),
        }
    }

    pub fn hit(&mut self, fire: Fire) {
        (self.rate, self.left) = match fire {
            Fire::Bombs(rate, seconds) => (rate, seconds),
            Fire::Destroy => DESTROYED,
        };
        self.destroying |= fire == Fire::Destroy;
    }

    /// Time goes by; whether the picture changed.
    pub fn advance(&mut self, seconds: f32) -> bool {
        self.since += seconds;
        let mut moved = false;
        while self.since * TICKS >= 1.0 {
            self.since -= 1.0 / TICKS;
            self.tick();
            moved = true;
        }
        moved
    }

    /// `0x4f3420`.
    fn tick(&mut self) {
        self.ticks += 1;
        if self.ticks.is_multiple_of(TURN_EVERY) {
            self.turned = (self.turned + self.surface.width - 1) % self.surface.width.max(1);
        }
        if self.left > 0.0 {
            self.left = (self.left - 1.0 / TICKS).max(0.0);
            self.owed += 1.0 / TICKS;
            // A hair more, for the tick's own rounding.
            let due = (self.rate as f32 * self.owed + 1e-3) as u32;
            self.owed -= due as f32 / self.rate.max(1) as f32;
            for _ in 0..due.min(100) {
                self.drop_bomb();
            }
        }
        let burning = self.destroying;
        if burning {
            let red = if self.left <= 1.0 {
                (25.0 * self.left).trunc()
            } else {
                25.0 - ((self.left - 1.0) / 3.0 * 25.0).trunc()
            };
            let red = (red * 255.0 / 31.0) as u8;
            for p in self.layer.rgba.chunks_exact_mut(4) {
                p.copy_from_slice(&[red, 0, 0, 255]);
            }
            if self.left <= 1.0 {
                if let Some(burnt) = self.burnt.take() {
                    self.surface = burnt;
                }
                self.destroying = self.left > 0.0;
            }
        }
        for mut b in std::mem::take(&mut self.live) {
            let Some(frame) = self.frames[b.kind].get(b.frame) else {
                continue;
            };
            paint(&mut self.layer, frame, b.at, burning);
            b.frame += 1;
            self.live.push(b);
        }
    }

    /// Another explosion, on the side of the planet that shows; when it
    /// misses that twice, none.
    fn drop_bomb(&mut self) {
        let kind = self.kind();
        let Some(size) = self.frames[kind].first().map(|f| [f.width, f.height]) else {
            return;
        };
        let [w, h] = [self.layer.width, self.layer.height].map(i64::from);
        let middle = (h + i64::from(self.turned) + 40) % w.max(1);
        let high = h - i64::from(size[1]) - 10;
        if w <= 0 || high <= 0 {
            return;
        }
        for _ in 0..2 {
            let x = self.rng.below(w as u64) as i64;
            let y = self.rng.below(high as u64) as i64 + 5;
            let off = (x + i64::from(size[0] / 2) - middle).abs();
            if off.min(w - off) < h + 20 {
                self.live.push(Bomb {
                    kind,
                    at: [x, y].map(|v| v as usize),
                    frame: 0,
                });
                return;
            }
        }
    }

    /// Which explosion: the more a second, the bigger.
    fn kind(&mut self) -> usize {
        let (big, nuke) = match self.rate {
            0..=3 => return 0,
            4..=7 => (20, 0),
            8..=9 => (40, 30),
            _ => (50, 50),
        };
        if self.rng.below(100) >= big {
            0
        } else if self.rng.below(100) < nuke {
            2
        } else {
            1
        }
    }

    /// The planet, `px` across, on nothing.
    pub fn picture(&self, px: u32) -> Image {
        let mut out = Image::new(px, px);
        let half = px as f32 / 2.0;
        let w = self.surface.width.max(1);
        let turned = (self.turned + self.surface.height) as f32 / w as f32;
        for (i, p) in out.rgba.chunks_exact_mut(4).enumerate() {
            let at = [i as u32 % px, i as u32 / px].map(|v| (v as f32 + 0.5 - half) / half);
            let flat = at[0] * at[0] + at[1] * at[1];
            if flat >= 1.0 {
                continue;
            }
            let deep = (1.0 - flat).sqrt();
            let u = (at[0].atan2(deep) / TAU + turned).rem_euclid(1.0);
            let v = (at[1].asin() + FRAC_PI_2) / PI;
            let light = crate::battle_canvas::light(at, deep).max(LEAST_LIGHT);
            let under = pixel(&self.surface, u, v).map(|c| (f32::from(c) * light).min(255.0));
            let over = pixel(&self.layer, u, v);
            // As solid as the stronger of its red and blue (`0x4f3e40`).
            let solid = f32::from(over[0].max(over[2])) / 255.0;
            for ((c, under), over) in p.iter_mut().zip(under).zip(over) {
                *c = (f32::from(over) * solid + under * (1.0 - solid)) as u8;
            }
            let edge = (1.0 - flat.sqrt()) * half;
            p[3] = (edge.min(1.0) * 255.0) as u8;
        }
        out
    }
}

fn pixel(map: &Image, u: f32, v: f32) -> [u8; 3] {
    let at = |part: f32, n: u32| ((part * n as f32) as u32).min(n.saturating_sub(1));
    let i = (at(v, map.height) * map.width + at(u, map.width)) as usize * 4;
    let found = map.rgba.get(i..i + 3).and_then(|c| c.first_chunk());
    found.copied().unwrap_or_default()
}

/// `0x4f2eb0`: a frame's pixels that are not black, over the layer's or,
/// when it is `burning`, together with them.
fn paint(layer: &mut Image, frame: &Image, at: [usize; 2], burning: bool) {
    let wide = layer.width as usize;
    let rows = frame.rgba.chunks_exact(frame.width.max(1) as usize * 4);
    for (y, row) in rows.enumerate() {
        for (x, c) in row.chunks_exact(4).enumerate() {
            // Black in the original's 15 bits.
            if c[..3].iter().all(|v| *v < 8) {
                continue;
            }
            // Past the edge it goes on a row down, as in the original.
            let i = ((at[1] + y) * wide + at[0] + x) * 4;
            let Some(p) = layer.rgba.get_mut(i..i + 4) else {
                continue;
            };
            for (p, c) in p.iter_mut().zip(c) {
                *p = if burning { *p | c } else { *c };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn plain(w: u32, h: u32, c: [u8; 3]) -> Image {
        let mut i = Image::new(w, h);
        for p in i.rgba.chunks_exact_mut(4) {
            p.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
        i
    }

    fn globe() -> Globe {
        Globe::new(plain(720, 180, [0, 0, 200]), |name| {
            Some(match name {
                BURNT => plain(720, 180, [90, 0, 0]),
                // The last frame is dark, but not black.
                _ if name.ends_with("_12") => plain(64, 32, [8, 8, 8]),
                _ => plain(64, 32, [255, 250, 240]),
            })
        })
    }

    #[test]
    fn stronger_bombardments_make_more_explosions() {
        assert_eq!(bombs(0, 1), Fire::Bombs(1, 2.0));
        assert_eq!(bombs(100, 1), Fire::Bombs(6, 2.0));
        // Four at once.
        assert_eq!(bombs(400, 4), Fire::Bombs(12, 3.0));
    }

    #[test]
    fn explosions_light_the_planet_and_go_out() {
        let mut g = globe();
        let lit = |g: &Globe| {
            let p = g.picture(60);
            p.rgba.chunks(4).filter(|p| p[0] > 200).count()
        };
        assert_eq!(lit(&g), 0);
        g.hit(Fire::Bombs(6, 2.0));
        assert!(!g.advance(0.01));
        let mut most = 0;
        for _ in 0..24 {
            assert!(g.advance(1.0 / 12.0));
            most = most.max(lit(&g));
        }
        assert!(most > 0 && !g.live.is_empty());
        // The planet turned a pixel every other tick.
        assert_eq!(g.turned, 720 - 12);
        g.advance(2.0);
        assert!(g.live.is_empty());
        assert_eq!(lit(&g), 0);
    }

    #[test]
    fn a_destroyed_planet_ends_burnt() {
        let mut g = globe();
        g.hit(Fire::Destroy);
        g.advance(2.5);
        assert_eq!(g.surface.rgba[2], 200);
        g.advance(3.0);
        assert_eq!(g.surface.rgba[..3], [90, 0, 0]);
        assert!(!g.destroying);
    }
}
