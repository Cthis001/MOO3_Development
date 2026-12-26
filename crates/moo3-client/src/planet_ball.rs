//! The small picture of a planet the lists show (`0x48e3b0`): its map
//! wrapped round a ball with its clouds over it (`0x4f3b70`, `0x4f4350`,
//! `0x4f3e40`). It is lit from the left: seven tenths of the way across
//! is in full light, and the rest falls to no less than 20 parts of 32.
//! The turning planets of ORBITAL ATTACK and GROUND COMBAT: PHASE 2
//! ([`crate::siege_globe`]) are drawn so too, darker on the dark side. The
//! battles' and the planet screen's are drawn by others
//! (`battle_canvas::Canvas::globe`).

use std::f32::consts::PI;

use crate::image::Image;

/// Light is counted to 31 (full).
const FULL: u32 = 31;
/// The least the ground and the clouds get, of 32.
const LEAST: [u32; 2] = [20, 24];

/// One column of a row of the ball: where its part of the map starts,
/// how many of the map's columns it covers, and its light.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Column {
    from: u32,
    wide: u32,
    light: u32,
}

/// The light `angle` of the half circle across (`0x4f3930`).
fn light(angle: f32) -> u32 {
    if angle <= 0.7 * PI {
        return FULL;
    }
    let left = ((0.9 * PI - angle) / (0.2 * PI)).max(0.0);
    (FULL as f32 * left) as u32
}

/// The columns of a row `wide` across, each covering its share of `map`
/// columns by how far it is from the middle (`0x4f3930`). The original
/// raises a share below 2 to 2 and moves on by that too, so a row shows
/// more of the map than `map`; one above 4 only covers less.
fn columns(wide: u32, map: u32) -> Vec<Column> {
    let angle = |i: u32| PI * i as f32 / wide as f32;
    let weight = |i: u32| 1.2 - angle(i).sin();
    let whole: f32 = (0..wide).map(weight).sum();
    let mut at = 0.0;
    (0..wide)
        .map(|i| {
            let step = (weight(i) / whole * map as f32).max(2.0);
            let covers = step.min(4.0);
            // Cut off, not rounded; a start before the map is cut away.
            let from = (at - covers / 2.0) as i32;
            let end = from + covers as i32;
            at += step;
            let from = from.max(0);
            Column {
                from: from as u32,
                wide: (end - from).max(1) as u32,
                light: light(angle(i)),
            }
        })
        .collect()
}

/// Darkens a row's ends for a soft edge. The last pixel is made from the
/// one before it, already darkened. `third` is the clouds' pass, which
/// also changes the third pixel at each end.
fn soften(row: &mut [[f32; 3]], third: bool) {
    let n = row.len();
    if n < 6 {
        return;
    }
    let part = |c: [f32; 3], k: f32| c.map(|v| v * k);
    if third {
        for (to, from) in [(2, 0), (n - 3, n - 2)] {
            let more = part(row[from], 0.25);
            row[to] = [0, 1, 2].map(|i| row[to][i] / 2.0 + more[i]);
        }
    }
    row[1] = part(row[1], 0.5);
    row[n - 2] = part(row[n - 2], 0.5);
    row[0] = part(row[0], 0.25);
    row[n - 1] = part(row[n - 2], 0.25);
}

/// A colour of `map`'s row `y` from column `from`, `wide` columns averaged
/// as the original does, each new one with all before it.
fn sample(map: &Image, y: u32, from: u32, wide: u32) -> [f32; 3] {
    let at = |x: u32| {
        let i = ((y * map.width + x % map.width) * 4) as usize;
        let c = map.rgba.get(i..i + 3).and_then(|c| c.first_chunk::<3>());
        c.map_or([0.0; 3], |c| c.map(f32::from))
    };
    (from + 1..from + wide).fold(at(from), |sum, x| {
        let next = at(x);
        [0, 1, 2].map(|i| (sum[i] + next[i]) / 2.0)
    })
}

/// A planet as tall as its `map`, with `clouds` over it, turned so that
/// column `turn` of the map is at the left.
pub fn draw(map: &Image, clouds: Option<&Image>, turn: u32) -> Image {
    draw_lit(map, clouds, turn, LEAST)
}

/// [`draw`] with the `least` light, of 32, the ground and the clouds get.
/// Clouds given all 32 are never in shadow.
pub fn draw_lit(map: &Image, clouds: Option<&Image>, turn: u32, least: [u32; 2]) -> Image {
    let tall = map.height;
    let mut out = Image::new(tall, tall);
    if map.width == 0 || tall == 0 {
        return out;
    }
    let clouds = clouds.filter(|c| (c.width, c.height) != (0, 0));
    let half = tall as f32 / 2.0;
    for y in 0..tall {
        let dy = y as f32 + 0.5 - half;
        let gap = (half - (half * half - dy * dy).max(0.0).sqrt()).round() as u32;
        let wide = tall.saturating_sub(2 * gap);
        if wide == 0 {
            continue;
        }
        let across = columns(wide, 2 * tall);
        let lit = |colour: [f32; 3], light: u32, least: u32| match light {
            FULL => colour,
            l => colour.map(|v| v * l.max(least) as f32 / 32.0),
        };
        let mut row: Vec<[f32; 3]> = across
            .iter()
            .map(|c| {
                let ground = sample(map, y, c.from + gap + turn, c.wide.min(3));
                lit(ground, c.light, least[0])
            })
            .collect();
        soften(&mut row, false);
        if let Some(over) = clouds {
            let cy = y * over.height / tall;
            for (colour, c) in row.iter_mut().zip(&across) {
                let cloud = sample(over, cy, c.from + gap + turn, c.wide);
                let cloud = lit(cloud, c.light, least[1]);
                // The brighter a cloud, the less shows through.
                let thick = cloud[0].max(cloud[2]) / 255.0;
                *colour = [0, 1, 2].map(|i| cloud[i] * thick + colour[i] * (1.0 - thick));
            }
            soften(&mut row, true);
        }
        for (x, colour) in row.iter().enumerate() {
            let i = (y * tall + gap) as usize + x;
            if let Some(p) = out.rgba.get_mut(i * 4..i * 4 + 4) {
                let c = colour.map(|v| v.round().clamp(0.0, 255.0) as u8);
                p.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    out
}

/// `ball` made `px` across by averaging, or as it is when no larger: a
/// moon is a tenth of its map's height, too little for the window's own
/// smoothing.
pub fn shrunk(ball: Image, px: u32) -> Image {
    let (w, h) = (ball.width, ball.height);
    if px == 0 || px >= w || px >= h {
        return ball;
    }
    let mut out = Image::new(px, px);
    let span = |i: u32, whole: u32| i * whole / px..((i + 1) * whole).div_ceil(px);
    for y in 0..px {
        for x in 0..px {
            let (mut sum, mut solid, mut count) = ([0u32; 3], 0u32, 0u32);
            for sy in span(y, h) {
                for sx in span(x, w) {
                    let i = ((sy * w + sx) * 4) as usize;
                    let Some(&[r, g, b, a]) = ball.rgba.get(i..i + 4) else {
                        continue;
                    };
                    let a = u32::from(a);
                    sum = [
                        sum[0] + r as u32 * a,
                        sum[1] + g as u32 * a,
                        sum[2] + b as u32 * a,
                    ];
                    solid += a;
                    count += 1;
                }
            }
            let i = ((y * px + x) * 4) as usize;
            if let (Some(p), true) = (out.rgba.get_mut(i..i + 4), solid > 0) {
                let c = sum.map(|v| (v / solid) as u8);
                p.copy_from_slice(&[c[0], c[1], c[2], (solid / count) as u8]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn plain(c: u8) -> Image {
        let mut i = Image::new(360, 90);
        for p in i.rgba.chunks_exact_mut(4) {
            p.copy_from_slice(&[c, c, c, 255]);
        }
        i
    }

    fn at(i: &Image, x: u32, y: u32) -> &[u8] {
        &i.rgba[((y * i.width + x) * 4) as usize..][..4]
    }

    #[test]
    fn a_planet_is_evenly_lit_but_for_its_right() {
        let ball = draw(&plain(160), None, 40);
        assert_eq!((ball.width, ball.height), (90, 90));
        // Full light over the first seven tenths, then 20 parts of 32.
        for x in [3, 20, 45, 61] {
            assert_eq!(at(&ball, x, 45), [160, 160, 160, 255], "{x}");
        }
        for x in [74, 80, 87] {
            assert_eq!(at(&ball, x, 45), [100, 100, 100, 255], "{x}");
        }
        assert_eq!(at(&ball, 0, 0)[3], 0);
        // The ends are soft: a quarter and a half, the last pixel from the
        // one before it.
        let ends = |b: &Image| [0, 1, 2, 87, 88, 89].map(|x| at(b, x, 45)[0]);
        assert_eq!(ends(&ball), [40, 80, 160, 100, 50, 13]);
        // The clouds' pass (here clouds that hide nothing) does it again.
        let twice = draw(&plain(160), Some(&plain(0)), 40);
        assert_eq!(ends(&twice), [10, 40, 90, 63, 25, 6]);
    }

    #[test]
    fn a_planet_shows_its_map_as_the_original_steps_through_it() {
        let mut map = plain(0);
        for (i, p) in map.rgba.chunks_exact_mut(4).enumerate() {
            p[0] = (i % 360 / 2) as u8;
        }
        let ball = draw(&map, None, 0);
        let red = |x: u32| i32::from(at(&ball, x, 45)[0]);
        // A pixel moves on two columns at least, so the ball shows more
        // than half the map: the middle has column 112, not 90.
        assert!((red(45) - 56).abs() <= 1, "{}", red(45));
        assert!((red(60) - 71).abs() <= 1, "{}", red(60));
        // The middle of the ball moves slower through it than the edge.
        assert!(red(12) - red(4) > red(49) - red(41));
        let turned = draw(&map, None, 90);
        assert!((i32::from(at(&turned, 45, 45)[0]) - 101).abs() <= 1);
    }

    #[test]
    fn a_small_ball_keeps_its_colour_and_a_large_one_its_size() {
        let whole = draw(&plain(160), None, 0);
        assert_eq!(shrunk(whole.clone(), 120), whole);
        let small = shrunk(whole, 10);
        assert_eq!((small.width, small.height), (10, 10));
        assert_eq!(at(&small, 4, 5), [160, 160, 160, 255]);
        assert_eq!(at(&small, 8, 5), [100, 100, 100, 255]);
        assert!(at(&small, 0, 0)[3] < 128);
    }

    #[test]
    fn bright_clouds_hide_the_ground() {
        let ground = plain(100);
        let same = draw(&ground, None, 0);
        let clear = draw(&ground, Some(&plain(0)), 0);
        assert_eq!(at(&clear, 45, 45), at(&same, 45, 45));
        let hidden = draw(&ground, Some(&plain(255)), 0);
        assert_eq!(at(&hidden, 45, 45), [255, 255, 255, 255]);
        let some = draw(&ground, Some(&plain(51)), 0);
        assert_eq!(at(&some, 45, 45)[0], 90);
    }

    #[test]
    fn small_and_empty_maps_do_no_harm() {
        for [w, h] in [[0, 0], [1, 1], [4, 1], [8, 2], [12, 3], [0, 5]] {
            let map = Image::new(w, h);
            assert_eq!(draw(&map, Some(&map), 7).height, h);
        }
    }
}
