//! Draws the orbital bases' models (`moo3_data::mesh`) into pictures, as
//! the original's `tQSMDisplay` does (`0x4f6670`, `0x4f8440`): the
//! triangles turned, lit at each corner and textured, the nearest
//! winning. The notes are in `docs/reverse-engineering/3d-models.md`.

use moo3_data::mesh::Mesh;

use crate::image::Image;

/// What the shipyards set for their base (`0x5118f0`): how far it is
/// tipped, how fast it turns (radians, and radians a second) and how many
/// pixels a unit takes.
const TIP: f32 = 10.8;
const SPIN: f32 = 0.5;
const SCALE: f32 = 0.009;
/// The light comes from the picture's right. Its strongest, and the least
/// that the turned-away side gets, which goes by the family.
const DIRECT: f32 = 0.99;

/// Each pixel is drawn this many times finer each way, then averaged.
const FINER: u32 = 2;

/// The light a base's turned-away side gets, by its owner's family.
pub fn least_light(species: i64) -> f32 {
    match species {
        4 => 0.7,
        1 | 5 | 7 => 0.8,
        _ => 0.55,
    }
}

/// A corner as drawn: its place in the fine picture, its nearness, its
/// place in the texture and its light.
type Corner = ([f32; 3], [f32; 2], f32);

/// The base after `seconds` of turning, in a rect of `size` layout pixels
/// drawn `zoom` window pixels each. `textures` go with the mesh's own;
/// a face with none of its own is left out.
pub fn draw(
    mesh: &Mesh,
    textures: &[Option<Image>],
    least: f32,
    seconds: f32,
    size: [f32; 2],
    zoom: f32,
) -> Image {
    let [w, h] = size.map(|s| (s * zoom).round().max(1.0) as u32);
    let fine = [w * FINER, h * FINER];
    let scale = SCALE * zoom * FINER as f32;
    let turn = (SPIN * seconds).rem_euclid(std::f32::consts::TAU);
    // About its own upright, then tipped toward the viewer.
    let turned = |v: [f32; 3]| {
        let (s, c) = turn.sin_cos();
        let v = [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]];
        let (s, c) = TIP.sin_cos();
        [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]
    };
    let corners: Vec<Corner> = mesh
        .vertices
        .iter()
        .map(|v| {
            let p = turned(v.at).map(|c| c * scale);
            let at = [
                fine[0] as f32 / 2.0 + p[0],
                fine[1] as f32 / 2.0 + p[1],
                p[2],
            ];
            // `max` drops a direction that is not a number.
            let light = (turned(v.normal)[0] * DIRECT).max(least);
            (at, v.uv, light)
        })
        .collect();
    let mut canvas: Vec<Option<(f32, [f32; 3])>> = vec![None; (fine[0] * fine[1]) as usize];
    for f in &mesh.faces {
        let place = usize::from(f.texture).checked_sub(1);
        let texture = place.and_then(|i| textures.get(i)).and_then(Option::as_ref);
        let three = f.corners.map(|c| corners.get(usize::from(c)).copied());
        if let (Some(texture), [Some(a), Some(b), Some(c)]) = (texture, three) {
            fill([a, b, c], texture, fine, &mut canvas);
        }
    }
    let mut out = Image::new(w, h);
    for (i, pixel) in out.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % w * FINER, i as u32 / w * FINER);
        let mut sum = [0.0; 3];
        let mut hits = 0u32;
        for k in 0..FINER * FINER {
            let at = (y + k / FINER) * fine[0] + x + k % FINER;
            if let Some(Some((_, color))) = canvas.get(at as usize) {
                hits += 1;
                for (s, c) in sum.iter_mut().zip(color) {
                    *s += c;
                }
            }
        }
        if hits > 0 {
            for (p, s) in pixel.iter_mut().zip(sum) {
                *p = (s / hits as f32).round().min(255.0) as u8;
            }
            pixel[3] = (hits * 255 / (FINER * FINER)) as u8;
        }
    }
    out
}

/// Fills one triangle, whichever way it faces.
fn fill(
    corners: [Corner; 3],
    texture: &Image,
    size: [u32; 2],
    canvas: &mut [Option<(f32, [f32; 3])>],
) {
    let [a, b, c] = corners.map(|k| k.0);
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if !area.is_finite() || area.abs() < 1e-6 {
        return;
    }
    let range = |i: usize| {
        let low = a[i].min(b[i]).min(c[i]).floor().max(0.0) as u32;
        low..(a[i].max(b[i]).max(c[i]).ceil().max(0.0) as u32).min(size[i])
    };
    for y in range(1) {
        for x in range(0) {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            // How much of each corner the pixel has.
            let part = |m: [f32; 3], n: [f32; 3]| {
                ((n[0] - m[0]) * (p[1] - m[1]) - (n[1] - m[1]) * (p[0] - m[0])) / area
            };
            let parts = [part(b, c), part(c, a), part(a, b)];
            if parts.iter().any(|&k| k < 0.0) {
                continue;
            }
            let mix = |get: &dyn Fn(&Corner) -> f32| -> f32 {
                corners
                    .iter()
                    .zip(parts)
                    .map(|(k, part)| get(k) * part)
                    .sum()
            };
            let near = mix(&|k| k.0[2]);
            let Some(spot) = canvas.get_mut((y * size[0] + x) as usize) else {
                continue;
            };
            if spot.is_some_and(|(z, _)| z >= near) {
                continue;
            }
            // A texture repeats past its edges.
            let texel = |v: f32, long: u32| {
                ((v.rem_euclid(1.0) * long as f32) as u32).min(long.saturating_sub(1))
            };
            let tx = texel(mix(&|k| k.1[0]), texture.width);
            let ty = texel(mix(&|k| k.1[1]), texture.height);
            let i = (ty * texture.width + tx) as usize * 4;
            let light = mix(&|k| k.2);
            if let Some(&[r, g, b]) = texture.rgba.get(i..i + 3).and_then(|t| t.first_chunk()) {
                *spot = Some((near, [r, g, b].map(|c| f32::from(c) * light)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use moo3_data::mesh::{Face, Vertex};

    /// A square standing in the picture's plane, `half` a side, `y` away.
    fn square(y: f32, half: f32, texture: u8, first: u16) -> ([Vertex; 4], [Face; 2]) {
        let spot = |x: f32, z: f32| Vertex {
            at: [x * half, y, z * half],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5, 0.5],
        };
        let face = |corners: [u16; 3]| Face {
            corners: corners.map(|c| c + first),
            texture,
        };
        (
            [
                spot(-1.0, -1.0),
                spot(1.0, -1.0),
                spot(1.0, 1.0),
                spot(-1.0, 1.0),
            ],
            [face([0, 1, 2]), face([0, 2, 3])],
        )
    }

    fn plain(c: [u8; 3]) -> Option<Image> {
        let mut i = Image::new(1, 1);
        i.rgba.copy_from_slice(&[c[0], c[1], c[2], 255]);
        Some(i)
    }

    #[test]
    fn the_nearer_face_hides_the_other() {
        // Tipped by 10.8 radians, the model's lower `y` is the nearer.
        for swap in [false, true] {
            let (a, fa) = square(0.0, 2500.0, 1, 0);
            let (b, fb) = square(-900.0, 1000.0, 2, 4);
            let mut faces = [fa, fb];
            if swap {
                faces.reverse();
            }
            let mesh = Mesh {
                vertices: [a, b].concat(),
                faces: faces.concat(),
                textures: vec!["a".into(), "b".into()],
            };
            let skins = [plain([200, 0, 0]), plain([0, 200, 0])];
            let out = draw(&mesh, &skins, 0.55, 0.0, [60.0, 60.0], 1.0);
            let at = |x: u32, y: u32| &out.rgba[((y * 60 + x) * 4) as usize..][..4];
            assert_eq!(at(30, 30), [0, 110, 0, 255]);
            assert_eq!(at(30, 45), [110, 0, 0, 255]);
            assert_eq!(at(2, 2)[3], 0);
        }
    }

    #[test]
    fn light_comes_from_the_right() {
        let (mut v, f) = square(0.0, 2500.0, 1, 0);
        for (normal, light) in [
            ([1.0, 0.0, 0.0], 0.99),
            ([-1.0, 0.0, 0.0], 0.7),
            ([f32::NAN; 3], 0.7),
        ] {
            v.iter_mut().for_each(|v| v.normal = normal);
            let mesh = Mesh {
                vertices: v.to_vec(),
                faces: f.to_vec(),
                textures: vec!["a".into()],
            };
            let skins = [plain([200, 200, 200])];
            let out = draw(&mesh, &skins, 0.7, 0.0, [60.0, 60.0], 1.0);
            let want = (200.0f32 * light).round() as u8;
            assert_eq!(out.rgba[(30 * 60 + 30) * 4], want);
        }
    }

    #[test]
    fn a_face_without_a_texture_is_left_out() {
        let (v, f) = square(0.0, 2500.0, 0, 0);
        let mesh = Mesh {
            vertices: v.to_vec(),
            faces: f.to_vec(),
            textures: Vec::new(),
        };
        let out = draw(&mesh, &[], 0.55, 1.0, [20.0, 20.0], 1.0);
        assert!(out.rgba.iter().all(|&b| b == 0));
    }

    #[test]
    fn every_base_turns_in_its_rect() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = crate::assets::Assets::open(&install.unwrap()).unwrap();
        for species in [0, 1, 2, 3, 4, 5, 6, 7, 19] {
            for hull in [0, 5, 13] {
                let file = moo3_data::mesh::base_file(species, hull);
                assets.model_time = 0.0;
                let first = assets.base(file, 0.55, [121.0, 95.0], 1.0).unwrap();
                assert_eq!((first.width, first.height), (121, 95));
                let covered = first.rgba.chunks(4).filter(|p| p[3] > 0).count();
                assert!(covered > 500, "{file}: {covered}");
                assets.model_time = 2.0;
                assert_ne!(assets.base(file, 0.55, [121.0, 95.0], 1.0), Some(first));
            }
        }
        assert!(assets.turning);
        assert!(assets.base("none.QSM", 0.55, [9.0, 9.0], 1.0).is_none());
    }
}
