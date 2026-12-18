//! Nebulae on the galaxy map, as the original draws them.
//!
//! The map's setup (`0x566fd0`) makes each nebula into four cloud
//! "puffs" around its star (`0x565b20`). A puff is a cube whose six faces
//! each show one of the twelve `Graphics/Junk/TestNebula<n>.png` pictures
//! (loaded by `0x565150`), turned by three angles. Everything is drawn
//! from the nebula's 16-bit roll through the original's own random
//! numbers (`0x6f64b0`, `0x6f67b0`), so a nebula always looks the same.
//! The map's drawing (`tUIMapDisplay_v13`, `0x5688c0`) lights each face
//! by how much of it faces the viewer and, on the higher graphic detail
//! settings, turns the puffs slowly. The `N` key shows and hides them
//! (the map's `+0xd8`, on by default). The game rules never read a
//! nebula ([`moo3_sim`]'s galaxy notes).
//!
//! The port's map is flat and seen from above, so the cubes are
//! projected straight down onto the galactic plane. The faces add their
//! light to what is behind them (the pictures are black where the cloud
//! is thin), in the pictures' own (not linear) colour values, as the
//! original's 16-bit software renderer does; it draws them with mode
//! `0x84`, which was not traced further.

use moo3_sim::GameState;

/// How many puffs one nebula has (`0x905250`).
pub const PUFFS: usize = 4;
/// A puff's size (`0x905254`).
pub const SIZE: f32 = 8.0;
/// How many nebula pictures there are (`TestNebula1` to `TestNebula12`).
pub const PICTURES: usize = 12;

/// The original's random numbers (`0x6f6460`): three small
/// multiplicative generators summed, Wichmann and Hill's way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginalRng {
    s: [u32; 3],
}

impl OriginalRng {
    /// `0x6f64b0`: a 0 is taken as 1.
    pub fn seeded(a: u8, b: u8, c: u8) -> OriginalRng {
        let one = |x: u8| u32::from(x.max(1));
        OriginalRng {
            s: [one(a), one(b), one(c)],
        }
    }

    /// The seed `0x565b20` and `0x566900` make from a nebula's roll.
    pub fn from_roll(roll: u16) -> OriginalRng {
        let a = (roll >> 8) as u8;
        let b = ((roll & 0xff0) >> 4) as u8;
        let c = ((roll & 0xff) >> 4) as u8;
        OriginalRng::seeded(a, b, c)
    }

    /// `0x6f67b0`: a number in `lo..hi`; `lo` when the range is empty.
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        self.s[0] = self.s[0] * 0xab % 0x763d;
        self.s[1] = self.s[1] * 0xac % 0x7663;
        self.s[2] = self.s[2] * 0xaa % 0x7673;
        let n = u64::from(hi - lo);
        let sum = u64::from(self.s[1]) * n / 0x7663
            + u64::from(self.s[0]) * n / 0x763d
            + u64::from(self.s[2]) * n / 0x7673;
        (sum % n) as u32 + lo
    }
}

/// One cloud cube of a nebula (`0x565b20`'s `0x128`-byte record).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Puff {
    /// Its centre: the star's place plus the puff's offset.
    pub centre: [f32; 3],
    /// Its three turns, 8192 to a full turn (`+0x34`, `+0x36`, `+0x38`).
    pub angles: [i16; 3],
    /// How fast each turn goes, in 8192ths of a turn a second
    /// (`+0x100` to `+0x108`, 0 to 124).
    pub spin: [f32; 3],
    /// The picture on each face, 1 to 12 (the list at `+0x11c`).
    pub faces: [u8; 6],
}

/// `0x565b20`: the puffs of a nebula whose star is at `star` and whose
/// roll is `roll`.
pub fn puffs(star: [f32; 3], roll: u16) -> Vec<Puff> {
    let mut rng = OriginalRng::from_roll(roll);
    // 3.5 (`0x90f200`) times the size, rounded, and half of it.
    let spread = (SIZE * 3.5).round() as u32;
    let half = SIZE * 3.5 * 0.5;
    (0..PUFFS)
        .map(|_| {
            let x = rng.range(0, spread) as f32 - half;
            let y = rng.range(0, spread) as f32 - half;
            let z = rng.range(0, SIZE.round() as u32) as f32 - SIZE * 0.5;
            let angles = [0; 3].map(|_: i16| rng.range(0, 0x2000) as i16);
            let spin = [0; 3].map(|_: i32| rng.range(0, 0x7d) as f32);
            let faces = [0; 6].map(|_: u8| rng.range(1, 0xd) as u8);
            Puff {
                centre: [star[0] + x, star[1] + y, star[2] + z],
                angles,
                spin,
                faces,
            }
        })
        .collect()
}

/// Every nebula's puffs, in the order of the galaxy's nebulae. The
/// original draws them all, explored or not.
pub fn all(state: &GameState) -> Vec<Puff> {
    let galaxy = &state.galaxy;
    galaxy
        .nebulae
        .iter()
        .filter_map(|n| {
            let s = galaxy.stars.get(n.star.0 as usize)?;
            let at = [
                s.position.x.to_f64() as f32,
                s.position.y.to_f64() as f32,
                s.height.to_f64() as f32,
            ];
            Some(puffs(at, n.shape))
        })
        .flatten()
        .collect()
}

/// One corner of a face as the map draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// Galaxy point.
    pub at: [f32; 2],
    /// Where in the picture, 0 to 1.
    pub uv: [f32; 2],
    /// How much light it adds, 0 to 0.95.
    pub alpha: f32,
    /// The picture, 0 to 11.
    pub picture: u32,
}

/// The original's turn tables (`0x9d95c4` and `0x9db5c4`, 8192 steps):
/// `cos` and `sin`.
fn trig(a: i16) -> (f32, f32) {
    let t = f32::from(a) * std::f32::consts::TAU / 8192.0;
    (t.cos(), t.sin())
}

/// The puff's turning, as `0x6eb780` builds it: the three turns applied
/// in order to the identity, one pair of columns each.
fn turning(angles: [i16; 3]) -> [[f32; 3]; 3] {
    let mut m = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    // `0x4f7570` reads `0x9db5c4`, `0x4f7550` reads `0x9d95c4`.
    let (q, p) = trig(angles[0]);
    for r in &mut m {
        let (m1, m2) = (r[1], r[2]);
        r[2] = m2 * p - m1 * q;
        r[1] = m1 * p + m2 * q;
    }
    let (q, p) = trig(angles[1]);
    for r in &mut m {
        let (m0, m2) = (r[0], r[2]);
        r[2] = m0 * q + m2 * p;
        r[0] = m0 * p - m2 * q;
    }
    let (q, p) = trig(angles[2]);
    for r in &mut m {
        let (m0, m1) = (r[0], r[1]);
        r[0] = m0 * p + m1 * q;
        r[1] = m1 * p - m0 * q;
    }
    m
}

/// The puff's turns after `seconds` of spinning (`tUIMapDisplay_v13`
/// adds rate times the frame's time each frame).
pub fn angles_at(p: &Puff, seconds: f32) -> [i16; 3] {
    let mut out = p.angles;
    for (a, s) in out.iter_mut().zip(p.spin) {
        let turned = f64::from(*a) + f64::from(s) * f64::from(seconds);
        *a = turned.rem_euclid(65536.0) as u32 as u16 as i16;
    }
    out
}

/// A face's first triangle seen square on, in square galaxy units: the
/// face is 0.75 (`0x90f2d8`) of the size from the centre each way.
const FULL: f32 = (SIZE * 0.75 * 2.0) * (SIZE * 0.75 * 2.0) * 0.5;

/// The triangles of every face of `puffs`, two to a face, turned on by
/// `seconds`. Each face's light is how much of it shows from above: the
/// projected area of its first triangle, capped at 0.95 (`0x90f350`).
/// The original divides the triangle's area on screen by the view's
/// scale squared (the projection's `+0x14`) and by the size squared
/// times 6 (`0.5 x 4 x 3`); the scale was not traced to a number, so the
/// port takes the share of the face's own area, which gives the
/// brightness of the original's screenshots (a face seen square on is
/// at the cap). The original's light also fades a puff near the camera
/// (between 0.7 and 1, `0x568840`); the port's view is always far off,
/// so that is 1.
pub fn triangles(puffs: &[Puff], seconds: f32) -> Vec<Corner> {
    let s = SIZE * 0.75;
    let axes = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut out = Vec::with_capacity(puffs.len() * 36);
    for p in puffs {
        let m = turning(angles_at(p, seconds));
        let place = |v: [f32; 3]| -> [f32; 2] {
            let x = m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2] + p.centre[0];
            let y = m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2] + p.centre[1];
            [x, y]
        };
        for (k, &picture) in p.faces.iter().enumerate() {
            // Faces +x, -x, +y, -y, +z, -z; the other two axes run
            // across the face.
            let axis = k / 2;
            let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
            let n = axes[axis].map(|c| c * s * sign);
            let u = axes[(axis + 1) % 3].map(|c| c * s);
            let v = axes[(axis + 2) % 3].map(|c| c * s);
            let corner = |a: f32, b: f32| {
                place([
                    n[0] + a * u[0] + b * v[0],
                    n[1] + a * u[1] + b * v[1],
                    n[2] + a * u[2] + b * v[2],
                ])
            };
            let c1 = corner(1.0, 1.0);
            let c2 = corner(1.0, -1.0);
            let c3 = corner(-1.0, 1.0);
            let c4 = corner(-1.0, -1.0);
            let twice = (c3[0] * c1[1] + c1[0] * c2[1] + c2[0] * c3[1])
                - (c3[1] * c1[0] + c1[1] * c2[0] + c2[1] * c3[0]);
            let alpha = (twice.abs() * 0.5 / FULL).clamp(0.0, 0.95);
            let picture = u32::from(picture.clamp(1, PICTURES as u8) - 1);
            let at = |at: [f32; 2], uv: [f32; 2]| Corner {
                at,
                uv,
                alpha,
                picture,
            };
            out.extend([
                at(c1, [1.0, 1.0]),
                at(c2, [0.0, 1.0]),
                at(c3, [1.0, 0.0]),
                at(c2, [0.0, 1.0]),
                at(c3, [1.0, 0.0]),
                at(c4, [0.0, 0.0]),
            ]);
        }
    }
    out
}

/// The twelve nebula pictures, set once from the install.
static PICTURES_SET: std::sync::OnceLock<Vec<crate::image::Image>> = std::sync::OnceLock::new();

/// Sets the nebula pictures (`TestNebula1` to `TestNebula12`, in order).
/// Only the first call counts.
pub fn set_pictures(pictures: Vec<crate::image::Image>) {
    let _ = PICTURES_SET.set(pictures);
}

/// The nebula pictures, if the install's were set.
pub fn pictures() -> Option<&'static [crate::image::Image]> {
    PICTURES_SET
        .get()
        .map(Vec::as_slice)
        .filter(|p| p.len() == PICTURES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_generator_steps_as_0x6f67b0() {
        let mut r = OriginalRng::seeded(1, 1, 1);
        // s = 171, 172, 170 after one step; n = 100:
        // 172*100/30307 + 171*100/30269 + 170*100/30323 = 0 + 0 + 0.
        assert_eq!(r.range(0, 100), 0);
        // A zero seed counts as one; an empty range gives its start.
        assert_eq!(OriginalRng::seeded(0, 0, 0), OriginalRng::seeded(1, 1, 1));
        assert_eq!(r.range(5, 5), 5);
        let a: Vec<u32> = {
            let mut r = OriginalRng::seeded(7, 3, 9);
            (0..50).map(|_| r.range(0, 1000)).collect()
        };
        assert!(a.iter().all(|&x| x < 1000));
        assert!(a.iter().collect::<std::collections::BTreeSet<_>>().len() > 30);
    }

    #[test]
    fn a_nebula_is_four_puffs_round_its_star_always_the_same() {
        let p = puffs([100.0, -50.0, 2.0], 0xbeef);
        assert_eq!(p.len(), PUFFS);
        assert_eq!(p, puffs([100.0, -50.0, 2.0], 0xbeef));
        // The roll's lowest four bits are never used (`0x565b20`).
        assert_eq!(p, puffs([100.0, -50.0, 2.0], 0xbeee));
        assert_ne!(p, puffs([100.0, -50.0, 2.0], 0xbedf));
        for q in &p {
            assert!((86.0..114.0).contains(&q.centre[0]), "{q:?}");
            assert!((-64.0..-36.0).contains(&q.centre[1]), "{q:?}");
            assert!((-2.0..6.0).contains(&q.centre[2]), "{q:?}");
            assert!(q.faces.iter().all(|f| (1..=12).contains(f)));
            assert!(q.spin.iter().all(|s| (0.0..125.0).contains(s)));
            assert!(q.angles.iter().all(|a| (0..0x2000).contains(a)));
        }
    }

    #[test]
    fn faces_seen_square_on_light_most() {
        let flat = Puff {
            centre: [0.0; 3],
            angles: [0; 3],
            spin: [0.0; 3],
            faces: [1, 2, 3, 4, 5, 6],
        };
        // With no turn the cube sits square (the tables give the first
        // turn a quarter turn at 0, which only swaps two axes): two faces
        // face the viewer and four are edge on.
        let t = triangles(&[flat], 0.0);
        assert_eq!(t.len(), 36);
        let lights: Vec<f32> = t.chunks(6).map(|f| f[0].alpha).collect();
        let lit = lights.iter().filter(|&&a| a > 0.1).count();
        let dark = lights.iter().filter(|&&a| a < 0.001).count();
        assert_eq!((lit, dark), (2, 4), "{lights:?}");
        // A face seen square on is at the cap.
        assert!(lights.iter().any(|&a| (a - 0.95).abs() < 1e-4));
        // Spinning moves the corners but keeps every light in range.
        let mut spun = flat;
        spun.spin = [100.0, 50.0, 25.0];
        let moved = triangles(&[spun], 3.0);
        assert_ne!(moved[0].at, t[0].at);
        assert!(moved.iter().all(|c| (0.0..=0.95).contains(&c.alpha)));
    }
}
