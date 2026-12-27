//! Draws the orbital stations' models (`moo3_data::qsm`) into pictures, as
//! the original's interface does for the turning ones (`tQSMDisplay`,
//! `0x4f6670`). The notes are in `docs/reverse-engineering/3d-models.md`.

use moo3_data::qsm::{Corner, Mesh};

use crate::image::Image;

/// How the shipyards and the planet's space forces show every station
/// (`0x5118f0`): tilted this far, turning about its own upright this far a
/// second (in radians), with this many pixels to a model's unit.
const TILT: f32 = 10.8;
const SPIN: f32 = 0.5;
const SCALE: f32 = 0.009;

/// What light there is on a surface square to it. It comes from the right.
const DIRECT: f32 = 0.99;

/// Each pixel is drawn this many times finer each way, then averaged.
const FINER: u32 = 2;

/// The least light on a race family's stations (`0x5118f0`).
fn least(file: &str) -> f32 {
    match file.get(3..6) {
        Some("Ich") => 0.7,
        Some("Eth" | "Har" | "Sau") => 0.8,
        _ => 0.55,
    }
}

/// A corner turned: across, down, and how near it is.
fn turned(v: [f32; 3], [tilt, turn]: [f32; 2]) -> [f32; 3] {
    let (s, c) = turn.sin_cos();
    let [x, y] = [c * v[0] - s * v[1], s * v[0] + c * v[1]];
    let (s, c) = tilt.sin_cos();
    [x, c * y - s * v[2], s * y + c * v[2]]
}

/// The station called `file` after `seconds`, in a rect of `size` layout
/// pixels drawn `zoom` window pixels each. `textures` are the model's; one
/// that is missing shows plain grey.
pub fn draw(
    file: &str,
    mesh: &Mesh,
    textures: &[Option<Image>],
    seconds: f32,
    size: [f32; 2],
    zoom: f32,
) -> Image {
    let [w, h] = size.map(|s| (s * zoom).round().max(1.0) as u32);
    let (fine_w, fine_h) = (w * FINER, h * FINER);
    let mut canvas: Vec<Option<(f32, [f32; 3])>> = vec![None; (fine_w * fine_h) as usize];
    let scale = SCALE * zoom * FINER as f32;
    let middle = [fine_w as f32 / 2.0, fine_h as f32 / 2.0];
    let turn = (SPIN * seconds).rem_euclid(std::f32::consts::TAU);
    let least = least(file);
    let placed: Vec<([f32; 3], f32, [f32; 2])> = mesh
        .corners
        .iter()
        .map(|c: &Corner| {
            let [x, y, z] = turned(c.at, [TILT, turn]);
            let light = (turned(c.normal, [TILT, turn])[0].max(0.0) * DIRECT).max(least);
            let at = [middle[0] + x * scale, middle[1] + y * scale, z];
            (at, light.min(1.0), c.texture)
        })
        .collect();
    for t in &mesh.triangles {
        let [Some(a), Some(b), Some(c)] = t.corners.map(|i| placed.get(usize::from(i))) else {
            continue;
        };
        let texture = t
            .texture
            .and_then(|i| textures.get(usize::from(i))?.as_ref());
        fill(&mut canvas, [fine_w, fine_h], [a, b, c], texture);
    }
    shrink(&canvas, [w, h])
}

/// A corner as it is drawn: its place, how lit it is, and its place on the
/// texture.
type Placed = ([f32; 3], f32, [f32; 2]);

/// Draws one triangle where it is the nearest.
fn fill(
    canvas: &mut [Option<(f32, [f32; 3])>],
    [w, h]: [u32; 2],
    [a, b, c]: [&Placed; 3],
    texture: Option<&Image>,
) {
    let area = (b.0[0] - a.0[0]) * (c.0[1] - a.0[1]) - (b.0[1] - a.0[1]) * (c.0[0] - a.0[0]);
    if area.abs() < 1e-6 {
        return;
    }
    let span = |axis: usize, end: u32| {
        let of = [a, b, c].map(|p| p.0[axis]);
        let low = of.iter().fold(f32::MAX, |m, v| m.min(*v)).floor().max(0.0);
        let high = of.iter().fold(f32::MIN, |m, v| m.max(*v)).ceil();
        (low as u32).min(end)..(high.max(0.0) as u32).min(end)
    };
    for y in span(1, h) {
        for x in span(0, w) {
            let at = [x as f32 + 0.5, y as f32 + 0.5];
            let part = |p: &[f32; 3], q: &[f32; 3]| {
                ((q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0])) / area
            };
            let share = [part(&b.0, &c.0), part(&c.0, &a.0), part(&a.0, &b.0)];
            if share.iter().any(|s| *s < 0.0) {
                continue;
            }
            let mix =
                |f: &dyn Fn(&Placed) -> f32| share[0] * f(a) + share[1] * f(b) + share[2] * f(c);
            let near = mix(&|p| p.0[2]);
            let Some(spot) = canvas.get_mut((y * w + x) as usize) else {
                continue;
            };
            if spot.is_some_and(|(z, _)| z >= near) {
                continue;
            }
            let color = texture.map_or([128.0; 3], |t| {
                texel(t, [mix(&|p| p.2[0]), mix(&|p| p.2[1])])
            });
            let light = mix(&|p| p.1);
            *spot = Some((near, color.map(|v| v * light)));
        }
    }
}

/// The texture's colour at a place, repeating outside it.
fn texel(t: &Image, [u, v]: [f32; 2]) -> [f32; 3] {
    let at = |f: f32, n: u32| ((f.rem_euclid(1.0) * n as f32) as u32).min(n.saturating_sub(1));
    let i = (at(v, t.height) * t.width + at(u, t.width)) as usize * 4;
    let p = t.rgba.get(i..i + 3);
    p.map_or([128.0; 3], |p| [p[0], p[1], p[2]].map(f32::from))
}

/// The fine picture averaged down to `w` by `h` pixels.
fn shrink(canvas: &[Option<(f32, [f32; 3])>], [w, h]: [u32; 2]) -> Image {
    let mut out = Image::new(w, h);
    for (i, pixel) in out.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % w * FINER, i as u32 / w * FINER);
        let mut sum = [0.0; 3];
        let mut hits = 0u32;
        for k in 0..FINER * FINER {
            let at = (y + k / FINER) * (w * FINER) + x + k % FINER;
            if let Some(Some((_, color))) = canvas.get(at as usize) {
                hits += 1;
                for (s, c) in sum.iter_mut().zip(color) {
                    *s += c;
                }
            }
        }
        if hits > 0 {
            for (p, s) in pixel.iter_mut().zip(sum) {
                *p = (s / hits as f32).round() as u8;
            }
            pixel[3] = (hits * 255 / (FINER * FINER)) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use moo3_data::qsm::Triangle;

    #[test]
    fn a_station_stands_upright_and_turns() {
        // The model's own up is the screen's, seen a little from above.
        let up = turned([0.0, 0.0, -1.0], [TILT, 1.0]);
        assert!(up[0].abs() < 1e-6 && up[1] < -0.9, "{up:?}");
        assert!(up[2] > 0.0, "{up:?}");
        let quarter = std::f32::consts::FRAC_PI_2;
        let [x, y, z] = turned([1.0, 0.0, 0.0], [0.0, quarter]);
        assert!(x.abs() < 1e-6 && (y - 1.0).abs() < 1e-6 && z == 0.0);
    }

    /// Two triangles on top of each other; the nearer shows.
    #[test]
    fn the_nearer_hides_the_farther() {
        let corner = |x: f32, z: f32, near: f32| Corner {
            at: [x, near, z],
            normal: [1.0, 0.0, 0.0],
            texture: [0.5, 0.5],
        };
        let three = |near: f32| {
            [
                corner(-900.0, -900.0, near),
                corner(900.0, -900.0, near),
                corner(0.0, 900.0, near),
            ]
        };
        // Toward the viewer is minus y (`turned`).
        let corners = [three(0.0), three(-300.0)].concat();
        let triangle = |first: u16, texture: u8| Triangle {
            corners: [first, first + 1, first + 2],
            texture: Some(texture),
        };
        let plain = |c: u8| {
            let mut i = Image::new(1, 1);
            i.rgba = vec![c, c, c, 255];
            Some(i)
        };
        for order in [[0, 1], [1, 0]] {
            let mesh = Mesh {
                corners: corners.clone(),
                triangles: order.map(|k| triangle(k * 3, k as u8)).to_vec(),
                textures: Vec::new(),
            };
            let shown = draw(
                "ShpHumDoom.QSM",
                &mesh,
                &[plain(10), plain(200)],
                0.0,
                [30.0; 2],
                1.0,
            );
            let i = (15 * 30 + 15) * 4;
            assert_eq!(shown.rgba[i..i + 4], [198, 198, 198, 255], "{order:?}");
        }
    }

    #[test]
    fn every_station_fills_its_rect() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = crate::assets::Assets::open(&install.unwrap()).unwrap();
        for species in (0..8).chain([19]) {
            for hull in [0, 4, 13] {
                let file = moo3_data::qsm::orbital_file(species, hull);
                assets.model_time = 0.0;
                let first = assets.station(&file, [121.0, 95.0], 1.0).unwrap();
                assert_eq!((first.width, first.height), (121, 95));
                let covered = first.rgba.chunks(4).filter(|p| p[3] > 0).count();
                assert!(covered > 300, "{file}: {covered}");
                assets.model_time = 1.3;
                let later = assets.station(&file, [121.0, 95.0], 1.0).unwrap();
                assert_ne!(first, later, "{file}");
            }
        }
        assert!(!assets.turning.is_empty());
        assert!(assets.station("none.QSM", [9.0; 2], 1.0).is_none());
    }
}
