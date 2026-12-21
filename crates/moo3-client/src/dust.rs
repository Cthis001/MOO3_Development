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
//! shown (`+0xd8`, the `N` key), with a brightness from a sine table:
//! 0.65 (`0x90f330`), and up to 1.15 where the table is above 0.75 (the
//! port draws no more than full brightness). On the
//! higher detail settings the table turns slowly so the dust twinkles;
//! the port draws the first moment of it.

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

/// The original's turn tables (`0x9d95c4` cosine, `0x9db5c4` sine), 8192
/// steps to a turn.
fn trig(a: u32) -> (f32, f32) {
    let t = (a & 0x1fff) as f32 * std::f32::consts::TAU / 8192.0;
    (t.cos(), t.sin())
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

/// How bright the `index`th speck is drawn, at the first moment of its
/// twinkle (`tUIMapDisplay_v13`): the sine table at `(index % 64)` 64ths
/// of a turn: 0.65 while the table is up to 0.75, then 0.65 plus twice
/// what it has above 0.75 (`0x90f2c0` 4 times `0x90f218` 0.5), so 1.15
/// at most.
pub fn brightness(index: usize) -> f32 {
    let (_, sn) = trig(((index % 64) as u32) * 0x2000 / 64);
    if sn <= 0.75 {
        0.65
    } else {
        (sn - 0.75) * 4.0 * 0.5 + 0.65
    }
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
        let b: Vec<f32> = (0..64).map(brightness).collect();
        assert!(b.iter().all(|&v| (0.65..=1.15).contains(&v)));
        assert!(b.iter().any(|&v| v > 1.1));
        assert_eq!(b[0], 0.65);
    }
}
