//! Dragging a panel over the map (`SMPLDRAG`, `0x709ee0`).
//!
//! A press on a panel where nothing on it takes the press picks the panel
//! up. While the button is down the panel stays, and a half see-through
//! copy of it goes with the pointer (`0x70a380`); letting go puts the panel
//! there, kept inside the map's area. See "Panels that can be dragged" in
//! `docs/reverse-engineering/ui-layouts.md`.

use crate::image::{Image, Placed};
use crate::system_screen::{AREA_AT, AREA_SIZE};

/// How opaque the copy is.
const COPY: f32 = 0.5;

/// The panels that can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// The map's fleets panel (`TFrcComR`).
    Fleets,
    /// The star system screen's FORCES panel (`SysTFrcR`).
    Forces,
    /// Its ECONOMICS panel (`SysEconR`).
    Economics,
}

/// How far a panel is from its layout's place, in the layout's pixels.
pub type Moved = [i32; 2];

/// `at` with the panel moved.
pub fn moved(at: [f32; 2], by: Moved) -> [f32; 2] {
    [at[0] + by[0] as f32, at[1] + by[1] as f32]
}

/// A panel held: where it was pressed, and how far the pointer has gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub panel: Panel,
    from: [f32; 2],
    by: Moved,
}

impl Held {
    pub fn new(panel: Panel, from: [f32; 2]) -> Held {
        let by = [0; 2];
        Held { panel, from, by }
    }

    /// The pointer is at `q`. Whether the copy goes with it.
    pub fn pull(&mut self, q: [f32; 2]) -> bool {
        let by = [0, 1].map(|i| (q[i] - self.from[i]).round() as i32);
        std::mem::replace(&mut self.by, by) != by
    }

    /// How far a panel `size` large at `at` goes when it is let go. One
    /// that does not fit where it is goes back inside even if the pointer
    /// has not moved, but with `stays`, as in a game of version 1.3: then it
    /// may also go back to where it was.
    pub fn lands(&self, at: [f32; 2], size: [f32; 2], stays: bool) -> Moved {
        [0, 1].map(|i| {
            let from = at[i] - AREA_AT[i];
            let most = AREA_SIZE[i] - size[i];
            let most = if stays { most.max(from) } else { most };
            let to = (from + self.by[i] as f32).max(0.0).min(most);
            (to - from).round() as i32
        })
    }

    /// The copy of the panel at `at`, drawn as `pieces`, where the pointer
    /// has it, `scale` window pixels to one of the layout. (The original
    /// copies the screen, with what shows through the panel.)
    pub fn copy(
        &self,
        pieces: &[Placed],
        at: [f32; 2],
        size: [f32; 2],
        scale: f32,
    ) -> Option<Placed> {
        let mut image = flat(pieces, at, size, scale);
        image.fade(COPY);
        let at = moved(at, self.by);
        let end = [0, 1].map(|i| AREA_AT[i] + AREA_SIZE[i]);
        crate::image::clipped(Placed { image, at, size }, AREA_AT, end)
    }
}

/// What `pieces` show in the box at `at`, as one picture.
fn flat(pieces: &[Placed], at: [f32; 2], size: [f32; 2], scale: f32) -> Image {
    let [w, h] = size.map(|s| (s * scale).round().max(1.0) as u32);
    let mut out = Image::new(w, h);
    for p in pieces.iter().filter(|p| p.size[0] > 0.0 && p.size[1] > 0.0) {
        let lo = [0, 1].map(|i| (p.at[i] - at[i]) * scale);
        let long = p.size.map(|s| s * scale);
        // The pixels whose middles are on the piece.
        let span = |i: usize, most: u32| {
            let first = (lo[i] - 0.5).ceil().max(0.0) as u32;
            let last = (lo[i] + long[i] - 0.5).ceil().max(0.0) as u32;
            first..last.min(most)
        };
        for y in span(1, h) {
            let v = (y as f32 + 0.5 - lo[1]) / long[1];
            for x in span(0, w) {
                let u = (x as f32 + 0.5 - lo[0]) / long[0];
                let to = ((y * w + x) * 4) as usize;
                if let Some(under) = out.rgba.get_mut(to..to + 4) {
                    lay(under, sample(&p.image, u, v));
                }
            }
        }
    }
    out
}

/// The picture at `u`, `v` (0 to 1), between its pixels: its colour times
/// its opacity, and its opacity, from 0 to 1.
fn sample(image: &Image, u: f32, v: f32) -> [f32; 4] {
    let along = |t: f32, n: u32| {
        let x = (t * n as f32 - 0.5).clamp(0.0, n.saturating_sub(1) as f32);
        let low = x.floor();
        (
            low as u32,
            (low as u32 + 1).min(n.saturating_sub(1)),
            x - low,
        )
    };
    let (x0, x1, fx) = along(u, image.width);
    let (y0, y1, fy) = along(v, image.height);
    let mut out = [0.0; 4];
    for (x, y, k) in [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        let i = ((y * image.width + x) * 4) as usize;
        let Some(p) = image.rgba.get(i..i + 4) else {
            continue;
        };
        let a = f32::from(p[3]) / 255.0 * k;
        for c in 0..3 {
            out[c] += f32::from(p[c]) / 255.0 * a;
        }
        out[3] += a;
    }
    out
}

/// Lays `over` on the pixel `under`.
fn lay(under: &mut [u8], over: [f32; 4]) {
    if over[3] <= 0.0 {
        return;
    }
    let below = f32::from(under[3]) / 255.0 * (1.0 - over[3]);
    let a = over[3] + below;
    for c in 0..3 {
        let mixed = (over[c] + f32::from(under[c]) / 255.0 * below) / a;
        under[c] = (mixed * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    under[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(rgba: [u8; 4], at: [f32; 2], size: [f32; 2]) -> Placed {
        let image = Image {
            words: 0,
            lift: 0,
            width: 1,
            height: 1,
            rgba: rgba.to_vec(),
        };
        Placed { image, at, size }
    }

    #[test]
    fn a_panel_lands_as_far_as_the_pointer_went_inside_the_map() {
        let (at, size) = ([17.0, 37.0], [203.0, 323.0]);
        let mut held = Held::new(Panel::Fleets, [100.0, 40.0]);
        assert_eq!(held.lands(at, size, false), [0, 0]);
        assert!(held.pull([150.4, 70.0]));
        assert!(!held.pull([150.0, 70.0]), "less than a pixel");
        assert_eq!(held.lands(at, size, false), [50, 30]);
        held.pull([-900.0, -900.0]);
        assert_eq!(held.lands(at, size, false), [-15, -15]);
        held.pull([1900.0, 1900.0]);
        assert_eq!(
            held.lands(at, size, false),
            [796 - 203 - 15, 533 - 323 - 15]
        );
    }

    /// The layout has ECONOMICS three pixels over the map's right edge.
    #[test]
    fn a_panel_over_the_edge_goes_inside_at_any_press() {
        let held = Held::new(Panel::Economics, [600.0, 50.0]);
        assert_eq!(held.lands([488.0, 40.0], [313.0, 313.0], false), [-3, 0]);
    }

    /// In 1.3 it stays where it is, and goes inside once it is moved away.
    #[test]
    fn in_1_3_a_press_leaves_a_panel_over_the_edge() {
        let (at, size) = ([488.0, 40.0], [313.0, 313.0]);
        let mut held = Held::new(Panel::Economics, [600.0, 50.0]);
        assert_eq!(held.lands(at, size, true), [0, 0]);
        held.pull([640.0, 60.0]);
        assert_eq!(held.lands(at, size, true), [0, 10]);
        held.pull([590.0, 50.0]);
        assert_eq!(held.lands(at, size, true), [-10, 0]);
        held.pull([700.0, 50.0]);
        assert_eq!(held.lands([478.0, 40.0], size, true), [7, 0]);
    }

    #[test]
    fn the_copy_is_half_see_through_and_cut_at_the_maps_edge() {
        let (at, size) = ([10.0, 30.0], [20.0, 10.0]);
        let pieces = [
            plain([200, 0, 0, 255], at, size),
            plain([0, 0, 200, 255], [20.0, 30.0], [10.0, 10.0]),
            plain([0, 200, 0, 255], [90.0, 90.0], [5.0, 5.0]),
        ];
        let mut held = Held::new(Panel::Fleets, [0.0; 2]);
        held.pull([30.0, 0.0]);
        let copy = held.copy(&pieces, at, size, 2.0).unwrap();
        assert_eq!((copy.at, copy.size), ([40.0, 30.0], size));
        assert_eq!((copy.image.width, copy.image.height), (40, 20));
        assert_eq!(copy.image.rgba[..4], [200, 0, 0, 128]);
        assert_eq!(copy.image.rgba[39 * 4..40 * 4], [0, 0, 200, 128]);
        held.pull([-18.0, 0.0]);
        let copy = held.copy(&pieces, at, size, 2.0).unwrap();
        assert_eq!((copy.at, copy.size), ([2.0, 30.0], [10.0, 10.0]));
        held.pull([-500.0, 0.0]);
        assert_eq!(held.copy(&pieces, at, size, 2.0), None);
    }

    #[test]
    fn see_through_pieces_mix() {
        let (at, size) = ([10.0, 30.0], [1.0, 1.0]);
        let pieces = [
            plain([200, 100, 0, 255], at, size),
            plain([0, 100, 200, 128], at, size),
        ];
        assert_eq!(flat(&pieces, at, size, 1.0).rgba, [100, 100, 100, 255]);
        let one = [plain([90, 60, 30, 128], at, size)];
        assert_eq!(flat(&one, at, size, 1.0).rgba, [90, 60, 30, 128]);
    }
}
