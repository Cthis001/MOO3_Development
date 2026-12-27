//! Draws the original's 3D models (`moo3_data::model`) into pictures, as
//! its interface does for the turning ships (`tVoxelDisplay`,
//! `0x716340`): each voxel is turned, lit by the direction it faces and
//! drawn as a small square, the nearest winning. The notes are in
//! `docs/reverse-engineering/3d-models.md`.

use moo3_data::layout::{Node, Value};
use moo3_data::model::{Frame, ModelFile};

use crate::image::Image;

/// How a layout shows a model (a rect's `VOXLDISP` hook).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    /// Degrees a second about each axis, and the angles at the start. The
    /// axes: the first tilts toward the viewer, the second rolls in the
    /// picture's plane, the third turns about the upright.
    pub spin: [f32; 3],
    pub angles: [f32; 3],
    /// Pixels a voxel, used when the model is not fitted to its rect.
    pub scale: f32,
    /// How much of the rect the model takes when fitted: its box's
    /// diagonal against the rect's shorter side.
    pub fit: Option<f32>,
    /// Toward the light.
    pub light: [f32; 3],
}

/// Direct and everywhere light, the same for every display.
const DIRECT: f32 = 0.6;
const AMBIENT: f32 = 0.6;

/// A light level of 32 shows the palette's colour as it is and 63 shows
/// white.
const FULL_LIGHT: f32 = 32.0;
const MOST_LIGHT: f32 = 63.0;
const LIGHT_STEPS: f32 = 31.0;

/// The finest level whose voxels are no larger than this many pixels is
/// drawn.
const FINE_ENOUGH: f32 = 0.707;

/// Each pixel is drawn this many times finer each way, then averaged.
const FINER: u32 = 2;

impl Display {
    /// Reads a `VOXLDISP` hook.
    pub fn of(hook: &Node) -> Option<Display> {
        if hook.class.text() != "VOXLDISP" {
            return None;
        }
        let f = |i: usize| hook.values.get(i).and_then(Value::as_f32);
        let three = |i: usize| Some([f(i)?, f(i + 1)?, f(i + 2)?]);
        let Some(Value::U8(flags)) = hook.values.get(16) else {
            return None;
        };
        Some(Display {
            spin: three(5)?,
            angles: three(8)?,
            scale: f(11)?,
            fit: (flags & 2 != 0).then_some(f(12)?),
            light: three(13)?,
        })
    }
}

/// A model's picture and how near each of its points is, in quarters of a
/// pixel toward the viewer from the middle the model turns about.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub image: Image,
    pub near: Vec<i16>,
}

type Matrix = [[f32; 3]; 3];

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 3]; 3];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

fn apply(m: &Matrix, v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// Turns by `degrees` about x, minus z and minus y, right-handed.
fn about(axis: usize, degrees: f32) -> Matrix {
    let a = degrees.to_radians();
    match axis {
        0 => {
            let (s, c) = a.sin_cos();
            [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
        }
        1 => {
            let (s, c) = (-a).sin_cos();
            [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
        }
        _ => {
            let (s, c) = (-a).sin_cos();
            [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
        }
    }
}

/// The original's 256 surface directions (`0x75e330`): sixteen around,
/// sixteen from bottom to top.
fn direction(i: u8) -> [f32; 3] {
    use std::f32::consts::PI;
    let around = (f32::from(i & 15) + 0.5) * PI / 8.0;
    let up = (f32::from(i >> 4) + 0.5) * PI / 16.0 - PI / 2.0;
    [around.cos() * up.cos(), around.sin() * up.cos(), up.sin()]
}

/// A colour at a light level (`0x7625ac` on): darkened below 32, and
/// taken toward white above it.
fn lit(color: [u8; 3], level: f32) -> [f32; 3] {
    color.map(|c| {
        let c = f32::from(c);
        if level <= FULL_LIGHT {
            c * level / FULL_LIGHT
        } else {
            255.0 - (255.0 - c) * (MOST_LIGHT - level) / FULL_LIGHT
        }
    })
}

/// How far `seconds` of turning took each angle.
fn turned(d: &Display, seconds: f32) -> [f32; 3] {
    let mut out = d.angles;
    for (a, spin) in out.iter_mut().zip(d.spin) {
        *a = (*a + spin * seconds).rem_euclid(360.0);
    }
    out
}

/// The angles `d` is drawn with after `seconds`. A display's axes
/// (`0x7b4960` with 4, 0, 5) are a left-handed three, for which `0x7b4bd0`
/// turns every angle round.
fn shown(d: &Display, seconds: f32) -> [f32; 3] {
    turned(d, seconds).map(|a| -a)
}

/// The object called `name` as `display` shows it after `seconds`, in a
/// rect of `size` layout pixels drawn `zoom` window pixels each. `None`
/// when the file has no such object or is damaged.
pub fn draw(
    file: &ModelFile,
    name: &str,
    display: &Display,
    seconds: f32,
    size: [f32; 2],
    zoom: f32,
) -> Option<Image> {
    let object = file.object(name)?;
    let frame = |level: u32| -> Option<Frame> {
        let s = file.sequence(object, level).ok()?;
        file.frame(s.first_frame).ok()
    };
    let finest = frame(0)?;
    let scale = match display.fit {
        Some(fit) => {
            let diagonal: f32 = (0..3)
                .map(|i| (finest.max[i] - finest.min[i]) as f32)
                .map(|d| d * d)
                .sum();
            fit * size[0].min(size[1]) / diagonal.sqrt().max(1.0)
        }
        None => display.scale,
    };
    let angles = shown(display, seconds);
    let [tilt, roll, turn] = [0, 1, 2].map(|i| about(i, angles[i]));
    let m = times(&times(&turn, &tilt), &roll);
    // The original turns the light back in the wrong order, so it wanders
    // a little as a tilted model turns (docs/original-bugs.md).
    let [tilt, roll, turn] = [0, 1, 2].map(|i| about(i, -angles[i]));
    let light = apply(&times(&times(&turn, &tilt), &roll), display.light);
    let size = [0, 1].map(|i| (size[i] * zoom).round().max(1.0) as u32);
    paint(file, object, &m, (light, 1.0), scale * zoom, size).map(|s| s.image)
}

/// An object standing on the ground of a scene seen from `above` degrees
/// over it, turned by `turn` degrees, at `scale` pixels a voxel, in the
/// middle of a picture just large enough for any turn.
pub fn stand(file: &ModelFile, name: &str, turn: f32, above: f32, scale: f32) -> Option<Solid> {
    tumbling(file, name, [above, 0.0, turn], scale, 1.0)
}

/// [`stand`] for an object turned about all three axes: `angles` are the
/// view's height with the object's own tilt, its roll and its turn. It is
/// lit `bright` times as much.
pub fn tumbling(
    file: &ModelFile,
    name: &str,
    [above, roll, turn]: [f32; 3],
    scale: f32,
    bright: f32,
) -> Option<Solid> {
    let object = file.object(name)?;
    let s = file.sequence(object, 0).ok()?;
    let frame = file.frame(s.first_frame).ok()?;
    let reach: f32 = (0..3)
        .map(|i| {
            let (low, high) = (frame.min[i], frame.max[i]);
            let pivot = frame.pivot[i];
            ((low - pivot).abs().max((high - pivot).abs()) as f32).powi(2)
        })
        .sum();
    let side = (reach.sqrt() * scale * 2.0).ceil() as u32 + 3;
    let m = times(&times(&about(0, -above), &about(1, roll)), &about(2, turn));
    // From over the viewer's left shoulder.
    let toward = [-0.45, -0.7, 0.55];
    let light = [0, 1, 2].map(|c| (0..3).map(|r| m[r][c] * toward[r]).sum());
    paint(file, object, &m, (light, bright), scale, [side; 2])
}

/// Draws an object turned by `m`, lit from `light` (in its own axes) so
/// many times as brightly, at `scale` pixels a voxel, into a picture of
/// `size` pixels.
fn paint(
    file: &ModelFile,
    object: u32,
    m: &Matrix,
    (light, bright): ([f32; 3], f32),
    scale: f32,
    size: [u32; 2],
) -> Option<Solid> {
    let frame = |level: u32| -> Option<Frame> {
        let s = file.sequence(object, level).ok()?;
        file.frame(s.first_frame).ok()
    };
    // The coarsest level that is fine enough (`0x75f3a0`).
    let mut level = file.levels.saturating_sub(1);
    let mut pixels = scale * FINER as f32 * (1u32 << level.min(8)) as f32;
    while level > 0 && pixels > FINE_ENOUGH {
        level -= 1;
        pixels /= 2.0;
    }
    let shown = frame(level)?;

    let length = light.iter().map(|v| v * v).sum::<f32>().sqrt();
    let light = light.map(|v| if length > 0.0 { v / length } else { 0.0 });
    let levels: Vec<f32> = (0..=255u8)
        .map(|i| {
            let n = direction(i);
            let facing: f32 = n.iter().zip(light).map(|(a, b)| a * b).sum();
            ((facing.max(0.0) * DIRECT + AMBIENT) * bright * LIGHT_STEPS).min(MOST_LIGHT)
        })
        .collect();

    let [w, h] = size;
    let (fine_w, fine_h) = (w * FINER, h * FINER);
    let mut canvas: Vec<Option<(f32, [f32; 3])>> = vec![None; (fine_w * fine_h) as usize];
    // The original centres the model by the rect's width both ways.
    let middle = (w * FINER) as f32 / 2.0;
    // Wide enough to leave no gaps between neighbours.
    let dot = (pixels / 0.7).ceil().max(1.0) as i32;
    for v in &shown.voxels {
        let from_pivot = [0, 1, 2].map(|i| (i32::from(v.at[i]) - shown.pivot[i]) as f32);
        let p = apply(m, from_pivot).map(|c| c * pixels);
        let (x, y) = (
            (middle + p[0]).floor() as i32,
            (middle + p[1]).floor() as i32,
        );
        let Some(&color) = file.palette.get(usize::from(v.color)) else {
            continue;
        };
        let color = lit(color, levels[usize::from(v.normal)]);
        for y in y.max(0)..(y + dot).min(fine_h as i32) {
            for x in x.max(0)..(x + dot).min(fine_w as i32) {
                let Some(spot) = canvas.get_mut((y as u32 * fine_w + x as u32) as usize) else {
                    continue;
                };
                // The larger depth is the nearer.
                if spot.is_none_or(|(z, _)| p[2] > z) {
                    *spot = Some((p[2], color));
                }
            }
        }
    }

    let mut out = Image::new(w, h);
    let mut near = vec![0; (w * h) as usize];
    for (i, pixel) in out.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % w * FINER, i as u32 / w * FINER);
        let mut sum = [0.0; 3];
        let mut hits = 0u32;
        let mut nearest = f32::MIN;
        for at in (0..FINER * FINER).map(|k| (y + k / FINER) * fine_w + x + k % FINER) {
            if let Some(Some((z, color))) = canvas.get(at as usize) {
                hits += 1;
                nearest = nearest.max(*z);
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
            near[i] = (nearest * 4.0 / FINER as f32) as i16;
        }
    }
    Some(Solid { image: out, near })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) {
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-5, "{a:?} {b:?}");
        }
    }

    #[test]
    fn the_axes_turn_as_the_originals() {
        close(apply(&about(0, 90.0), [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
        close(apply(&about(1, 90.0), [1.0, 0.0, 0.0]), [0.0, -1.0, 0.0]);
        close(apply(&about(2, 90.0), [0.0, 0.0, 1.0]), [-1.0, 0.0, 0.0]);
        let both = times(&about(2, 30.0), &about(2, -30.0));
        close(apply(&both, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn light_darkens_then_whitens() {
        assert_eq!(lit([200, 100, 0], 0.0), [0.0; 3]);
        assert_eq!(lit([200, 100, 0], 16.0), [100.0, 50.0, 0.0]);
        assert_eq!(lit([200, 100, 0], 32.0), [200.0, 100.0, 0.0]);
        assert_eq!(lit([200, 100, 0], 63.0), [255.0; 3]);
    }

    #[test]
    fn directions_cover_the_sphere() {
        for i in 0..=255 {
            let d = direction(i);
            let length: f32 = d.iter().map(|v| v * v).sum();
            assert!((length - 1.0).abs() < 1e-5);
        }
        assert!(direction(0)[2] < -0.99 && direction(255)[2] > 0.99);
    }

    #[test]
    fn every_ship_turns_in_its_rect() {
        use moo3_data::layout::Kind;
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let install = install.unwrap();
        let mut assets = crate::assets::Assets::open(&install).unwrap();
        let layouts = crate::assets::Assets::layouts(&install).unwrap();
        let hooks: Vec<_> = layouts
            .iter()
            .flat_map(|(_, f)| &f.layouts)
            .flat_map(|l| &l.nodes)
            .filter(|n| n.kind == Kind::Hook && n.class.text() == "VOXLDISP")
            .collect();
        assert!(!hooks.is_empty());
        let displays: Vec<Display> = hooks.iter().map(|h| Display::of(h).unwrap()).collect();
        let turning = displays.iter().find(|d| d.spin[2] != 0.0).unwrap();
        for species in 0..8 {
            let file = moo3_data::model::ships_file(species, true);
            for hull in [0, 6, 13] {
                let object = moo3_data::model::ship_object(hull);
                assets.model_time = 0.0;
                let at_first = assets.model(&file, &object, turning, [121.0, 95.0], 1.0);
                let at_first = at_first.unwrap();
                assert_eq!((at_first.width, at_first.height), (121, 95));
                let covered = at_first.rgba.chunks(4).filter(|p| p[3] > 0).count();
                assert!(covered > 300, "{file} {object}: {covered}");
                assets.model_time = 9.0;
                let later = assets.model(&file, &object, turning, [121.0, 95.0], 1.0);
                assert_ne!(later, Some(at_first));
            }
        }
        assert!(!assets.turning.is_empty());
        assert!(assets
            .model("no_such.vsx", "shp01", turning, [9.0, 9.0], 1.0)
            .is_none());
    }

    /// The shipyards' pose: the ship is seen from above, and goes round the
    /// way the original's does.
    #[test]
    fn a_display_turns_every_angle_round() {
        let d = Display {
            spin: [0.0, 0.0, 40.0],
            angles: [340.0, 0.0, 180.0],
            scale: 1.0,
            fit: None,
            light: [0.0, -1.0, 0.0],
        };
        assert_eq!(shown(&d, 0.0), [-340.0, 0.0, -180.0]);
        assert_eq!(shown(&d, 3.0), [-340.0, 0.0, -300.0]);
    }

    #[test]
    fn spinning_wraps() {
        let d = Display {
            spin: [0.0, 0.0, 10.0],
            angles: [340.0, 0.0, 350.0],
            scale: 1.0,
            fit: None,
            light: [0.0, -1.0, 0.0],
        };
        assert_eq!(turned(&d, 0.0), [340.0, 0.0, 350.0]);
        assert_eq!(turned(&d, 3.0), [340.0, 0.0, 20.0]);
    }
}
