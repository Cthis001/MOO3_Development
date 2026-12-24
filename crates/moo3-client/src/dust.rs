//! The faint background dust of the galaxy map, as the original makes it.
//!
//! The map's setup (`0x566fd0`) ends with `0x566900`, which scatters
//! "flotsam" points over the galaxy's own shape: the map's 15 settings
//! (`0x9572bc`, [`moo3_sim::galaxy::Galaxy::settings`]) drive the same
//! bulge, arms and sprinkle as the star generator (`0x40bdd0`), but with
//! the original's small random numbers ([`OriginalRng`]) seeded from the
//! first nebula's roll, as the nebulae's clouds are. Each point
//! (`0x565ab0`) has a place and one of three pictures,
//! `Graphics/Junk/FlotsamTest1` to `3` (8 by 8 white specks, loaded by
//! `0x565150` into the map's `+0x68`). With no nebula there is no dust.
//!
//! The map's drawing (`tUIMapDisplay_v13`, `0x5688c0`) draws each point
//! at its picture's own size, whatever the zoom, only while nebulae are
//! shown (`+0xd8`, the port's `N` key). On the Low graphic detail every
//! speck is at full brightness; above it the brightness comes from a
//! slowly turning cosine table, so the dust twinkles ([`brightness`]).

use crate::nebula::OriginalRng;

/// One speck of dust.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mote {
    /// Its place in the galaxy: across, along, up.
    pub at: [f32; 3],
    /// Its picture, 1 to 3 (`FlotsamTest<n>`).
    pub picture: u8,
}

/// How many dust pictures there are.
pub const PICTURES: usize = 3;

/// The original's turn tables, across (`0x9d95c4`, the sine) and along
/// (`0x9db5c4`, a quarter turn further on: the cosine), 8192 steps to a
/// turn. Checked against a capture of the original's first turn: every
/// speck of it lies on one of these.
fn trig(a: u32) -> (f32, f32) {
    let t = (a & 0x1fff) as f32 * std::f32::consts::TAU / 8192.0;
    (t.sin(), t.cos())
}

/// `0x566900`: the dust for a galaxy with these settings, seeded with
/// `roll` (the first nebula's), when `stars` stars are on the map.
pub fn motes(settings: &[u32; 15], roll: u16, stars: usize) -> Vec<Mote> {
    let mut rng = OriginalRng::from_roll(roll);
    let mut out = Vec::new();
    let s = |i: usize| settings[i] as i32;
    let total = s(0);
    // The bulge: two specks for each of its tries.
    let bulge_tries = total.wrapping_mul(s(2)) / 100;
    let bulge = settings[10];
    for _ in 0..bulge_tries.max(0) {
        for _ in 0..2 {
            let a = rng.range(0, 0x2000);
            let r = rng.range(0, bulge);
            let (c, sn) = trig(a);
            let left = bulge.wrapping_sub(r);
            let z = rng.range(0, left.wrapping_add(1)) as f32 - (left >> 1) as f32;
            let picture = rng.range(1, 4) as u8;
            out.push(Mote {
                at: [r as f32 * c, r as f32 * sn, z],
                picture,
            });
        }
    }
    // The arms: four specks for each star place along each segment.
    let (arms, segments) = (s(4), s(5));
    let wide = settings[12].wrapping_mul(2);
    let half = (wide >> 1) as f32;
    let mut start = 0i32;
    for _ in 0..arms.max(0) {
        let mut x = 0.0f32;
        let mut y = 0.0f32;
        start += 0x2000 / arms;
        let mut angle = start;
        let mut length = s(6);
        let mut rotation = s(7);
        for _ in 0..segments.max(0) {
            let (c, sn) = trig(angle as u32);
            x += length as f32 * c;
            y += length as f32 * sn;
            let per = total.wrapping_mul(s(1)) / 100 / (segments * arms);
            for _ in 0..per.max(0) {
                for _ in 0..4 {
                    let dx = rng.range(0, wide) as f32;
                    let dy = rng.range(0, wide) as f32;
                    let z = rng.range(0, 0xf) as f32 - 7.0;
                    let picture = rng.range(1, 4) as u8;
                    out.push(Mote {
                        at: [dx + x - half, dy + y - half, z],
                        picture,
                    });
                }
            }
            angle = angle.wrapping_add(rotation);
            rotation = rotation.wrapping_sub(s(9));
            length = length.wrapping_add(s(8));
        }
    }
    // The sprinkle, only in a galaxy with no arms, and only while the
    // map holds fewer stars than the galaxy aimed for (the map's star
    // count, `+0x88`, is filled before this runs).
    if arms == 0 {
        let sprinkle = settings[11];
        let tries = total.wrapping_mul(s(3)) / 100;
        let mut k = 0;
        while k < tries && (stars as u32) < settings[0] {
            // Two numbers drawn and thrown away.
            rng.range(0, 0x2000);
            rng.range(0, sprinkle);
            for _ in 0..2 {
                let a = rng.range(0, 0x2000);
                let r = rng.range(0, sprinkle);
                let (c, sn) = trig(a);
                let z = rng.range(0, 0x14) as f32 - 10.0;
                let picture = rng.range(1, 4) as u8;
                out.push(Mote {
                    at: [r as f32 * c, r as f32 * sn, z],
                    picture,
                });
            }
            k += 1;
        }
    }
    out
}

/// The dust of a game's galaxy: none without a nebula.
pub fn all(state: &moo3_sim::GameState) -> Vec<Mote> {
    let g = &state.galaxy;
    match g.nebulae.first() {
        Some(n) => motes(&g.settings, n.shape, g.stars.len()),
        None => Vec::new(),
    }
}

/// How bright the `index`th speck is drawn (`tUIMapDisplay_v13`), its
/// place `height` up, `seconds` into the twinkle; `None` on the Low
/// graphic detail, where every speck is at 1. The cosine table is read at
/// `(index % 64)` 64ths of a turn, moved on by 0.22 (`0x90f320`) times
/// `(index % 8) + 1` eighths of a turn a second: 0.65 while the table is
/// up to 0.75, then 0.65 plus twice what it has above 0.75 (`0x90f2c0` 4
/// times `0x90f218` 0.5), so 1.15 at most. A speck below the plane loses
/// 0.005 a parsec, down to 0.6.
pub fn brightness(index: usize, height: f32, seconds: Option<f32>) -> f32 {
    let light = seconds.map_or(1.0, |s| {
        let on = ((index % 8) + 1) as f32 * 0.125 * s * 0.22;
        let turns = (index % 64) as f32 / 64.0 + on;
        let wave = (turns.fract() * std::f32::consts::TAU).cos();
        if wave <= 0.75 {
            0.65
        } else {
            (wave - 0.75) * 4.0 * 0.5 + 0.65
        }
    });
    if height < 0.0 {
        (light + height * 0.005).max(0.6)
    } else {
        light
    }
}

/// The dust pictures, set once from the install.
static PICTURES_SET: std::sync::OnceLock<Vec<crate::image::Image>> = std::sync::OnceLock::new();

/// Sets the dust pictures (`FlotsamTest1` to `3`, in order). Only the
/// first call counts.
pub fn set_pictures(pictures: Vec<crate::image::Image>) {
    let _ = PICTURES_SET.set(pictures);
}

/// The dust pictures, if the install's were set.
pub fn pictures() -> Option<&'static [crate::image::Image]> {
    PICTURES_SET
        .get()
        .map(Vec::as_slice)
        .filter(|p| p.len() == PICTURES)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The "2 Arm Galaxy" shape's numbers, roughly.
    fn arms() -> [u32; 15] {
        [200, 60, 20, 20, 2, 6, 30, 600, 5, 50, 60, 300, 15, 0, 10]
    }

    #[test]
    fn dust_follows_the_galaxy_shape() {
        let m = motes(&arms(), 0x1234, 200);
        // Bulge: 200 x 20% tries, two each; arms: 200 x 60% / 12 per
        // segment, four each, over 12 segments; no sprinkle with arms.
        assert_eq!(m.len(), 40 * 2 + 10 * 4 * 12);
        assert!(m.iter().all(|d| (1..=3).contains(&d.picture)));
        // The bulge's specks lie within its radius.
        for d in &m[..80] {
            assert!(d.at[0].hypot(d.at[1]) <= 60.0);
        }
        // The same roll gives the same dust.
        assert_eq!(m, motes(&arms(), 0x1234, 200));
        assert_ne!(m, motes(&arms(), 0x4321, 200));
    }

    /// Specks of the original's first turn, read off a capture of it: the
    /// home star is at (398, 306) there, six pixels to a parsec.
    #[test]
    fn dust_lies_where_the_original_draws_it() {
        let settings = [150, 45, 25, 30, 2, 14, 25, 375, 2, 0, 120, 200, 35, 4, 10];
        let m = motes(&settings, 27805, 150);
        assert_eq!(m.len(), 298);
        let seen = [
            [58.0, 26.7],
            [17.0, 38.9],
            [-1.3, 43.9],
            [50.8, 49.2],
            [14.2, 54.2],
            [14.0, 65.4],
            [4.3, 75.2],
        ];
        for at in seen {
            let near = |d: &Mote| (d.at[0] - at[0]).hypot(d.at[1] - at[1]) < 0.5;
            assert!(m.iter().any(near), "{at:?}");
        }
    }

    #[test]
    fn sprinkle_only_when_the_map_is_short_of_stars() {
        let mut s = arms();
        s[4] = 0;
        let full = motes(&s, 7, 200);
        let short = motes(&s, 7, 150);
        assert_eq!(full.len(), 80);
        assert_eq!(short.len(), 80 + 40 * 2);
    }

    #[test]
    fn brightness_twinkles_between_the_original_bounds() {
        let b: Vec<f32> = (0..64).map(|i| brightness(i, 0.0, Some(0.0))).collect();
        assert!(b.iter().all(|&v| (0.65..=1.15).contains(&v)));
        assert!(b.iter().any(|&v| v > 1.1));
        assert!((b[0] - 1.15).abs() < 1e-6);
        assert_eq!(b[16], 0.65);
        // Speck 7 goes a whole eight eighths, 0.22 turns a second: from
        // 7/64 of a turn it is at its brightest a whole turn on.
        let top = (1.0 - 7.0 / 64.0) / 0.22;
        assert!((brightness(7, 0.0, Some(top)) - 1.15).abs() < 1e-3);
        // On Low none twinkles; those below the plane are dimmer.
        assert_eq!(brightness(16, 5.0, None), 1.0);
        assert!((brightness(16, -10.0, None) - 0.95).abs() < 1e-6);
        assert!((brightness(16, -20.0, Some(0.0)) - 0.6).abs() < 1e-6);
    }
}
