//! A picture the space battle is drawn on: lines and lights, pictures and
//! planets.

use std::f32::consts::{PI, TAU};

use crate::image::Image;
use crate::model::Solid;

/// An opaque picture drawn on in place. Colours go from 0 to 255.
pub struct Canvas {
    pub image: Image,
    /// How near what stands at each pixel is, the larger the nearer, in the
    /// original's steps (`0x74ad60`): quarters of one of its pixels, 16 bits.
    /// Empty until something stands there; 0 where nothing does.
    near: Vec<u16>,
}

/// A depth in the original's pixels as it is kept. Below 0 it comes round
/// to the nearest, as the original's does.
fn step(depth: f32) -> u16 {
    (depth * 4.0).floor() as i32 as u16
}

impl Canvas {
    pub fn new(size: [u32; 2]) -> Canvas {
        let mut image = Image::new(size[0].max(1), size[1].max(1));
        for p in image.rgba.chunks_exact_mut(4) {
            p[3] = 255;
        }
        Canvas {
            image,
            near: Vec::new(),
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (w, h) = (self.image.width as i32, self.image.height as i32);
        let inside = x >= 0 && y >= 0 && x < w && y < h;
        inside.then(|| y as usize * w as usize + x as usize)
    }

    /// Does something nearer than `near` stand at a pixel?
    fn hidden(&self, x: i32, y: i32, near: u16) -> bool {
        let i = self.index(x, y);
        i.and_then(|i| self.near.get(i)).is_some_and(|n| *n > near)
    }

    /// Something as near as `near` stands at a pixel now.
    fn cover(&mut self, x: i32, y: i32, near: u16) {
        if self.near.is_empty() {
            let size = self.image.width as usize * self.image.height as usize;
            self.near = vec![0; size];
        }
        if let Some(n) = self.index(x, y).and_then(|i| self.near.get_mut(i)) {
            *n = near;
        }
    }

    fn size(&self) -> [f32; 2] {
        [self.image.width as f32, self.image.height as f32]
    }

    /// Does anything within `reach` of `at` show?
    pub fn shows(&self, at: [f32; 2], reach: f32) -> bool {
        let size = self.size();
        (0..2).all(|i| at[i] + reach >= 0.0 && at[i] - reach <= size[i])
    }

    fn pixel(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        let (w, h) = (self.image.width as i32, self.image.height as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return None;
        }
        let i = (y as usize * w as usize + x as usize) * 4;
        self.image.rgba.get_mut(i..i + 3)
    }

    /// Light on top of what is there.
    fn add(&mut self, x: i32, y: i32, color: [f32; 3], k: f32) {
        if let Some(p) = self.pixel(x, y) {
            for (p, c) in p.iter_mut().zip(color) {
                *p = (f32::from(*p) + c * k).min(255.0) as u8;
            }
        }
    }

    fn mix(&mut self, x: i32, y: i32, color: [f32; 3], k: f32) {
        if let Some(p) = self.pixel(x, y) {
            for (p, c) in p.iter_mut().zip(color) {
                *p = (f32::from(*p) * (1.0 - k) + c * k) as u8;
            }
        }
    }

    pub fn fill(&mut self, at: [f32; 2], size: [f32; 2], color: [f32; 3]) {
        let (left, top) = (at[0].round() as i32, at[1].round() as i32);
        let (w, h) = (size[0].round() as i32, size[1].round().max(1.0) as i32);
        for y in top..top + h {
            for x in left..left + w {
                self.mix(x, y, color, 1.0);
            }
        }
    }

    /// A line of light, `wide` pixels across.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], color: [f32; 3], wide: f32) {
        self.stroke(a, b, color, wide, false);
    }

    /// A [`line`](Canvas::line) of light as deep as `depths` at its ends,
    /// behind what stands nearer; `covers` when it hides what is behind it.
    pub fn line_at(
        &mut self,
        [a, b]: [[f32; 2]; 2],
        color: [f32; 3],
        wide: f32,
        depths: [f32; 2],
        covers: bool,
    ) {
        self.strokes(a, b, color, wide, false, Some((depths, covers)));
    }

    /// A line `wide` pixels across, of light or, `solid`, over what is there.
    pub fn stroke(&mut self, a: [f32; 2], b: [f32; 2], color: [f32; 3], wide: f32, solid: bool) {
        self.strokes(a, b, color, wide, solid, None);
    }

    fn strokes(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        color: [f32; 3],
        wide: f32,
        solid: bool,
        depths: Option<([f32; 2], bool)>,
    ) {
        // Only the part in the picture.
        let size = self.size();
        let d = [b[0] - a[0], b[1] - a[1]];
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for i in 0..2 {
            let ends = [-wide - a[i], size[i] + wide - a[i]];
            if d[i].abs() < 1e-6 {
                if ends[0] > 0.0 || ends[1] < 0.0 {
                    return;
                }
                continue;
            }
            let t = ends.map(|e| e / d[i]);
            from = from.max(t[0].min(t[1]));
            to = to.min(t[0].max(t[1]));
        }
        if from >= to {
            return;
        }
        // Along its longer way, a few pixels across the other.
        let long = usize::from(d[1].abs() > d[0].abs());
        let steps = ((to - from) * d[long].abs()).ceil().max(1.0) as i32;
        let half = wide / 2.0;
        for i in 0..steps {
            let t = from + (to - from) * i as f32 / steps as f32;
            let along = (a[long] + d[long] * t).floor() as i32;
            let across = a[1 - long] + d[1 - long] * t;
            let near = depths.map(|([a, b], covers)| (step(a + (b - a) * t), covers));
            for o in (across - half).floor() as i32..=(across + half).floor() as i32 {
                let off = (o as f32 + 0.5 - across).abs();
                let k = (half + 0.5 - off).clamp(0.0, 1.0);
                let (x, y) = if long == 0 { (along, o) } else { (o, along) };
                if let Some((near, covers)) = near {
                    if self.hidden(x, y, near) {
                        continue;
                    }
                    if covers && k >= 0.5 {
                        self.cover(x, y, near);
                    }
                }
                match solid {
                    true => self.mix(x, y, color, k),
                    false => self.add(x, y, color, k),
                }
            }
        }
    }

    /// A soft round light.
    pub fn glow(&mut self, at: [f32; 2], radius: f32, color: [f32; 3], k: f32) {
        if !self.shows(at, radius) {
            return;
        }
        let r = radius.ceil() as i32;
        let (cx, cy) = (at[0] as i32, at[1] as i32);
        for y in -r..=r {
            for x in -r..=r {
                let off = (x as f32).hypot(y as f32) / radius.max(0.5);
                if off < 1.0 {
                    self.add(cx + x, cy + y, color, (1.0 - off) * k);
                }
            }
        }
    }

    /// A picture with its middle at `at`, drawn `large` times its size; as
    /// light when it `shines`.
    pub fn picture(&mut self, p: &Image, at: [f32; 2], large: f32, alpha: f32, shines: bool) {
        let size = [p.width as f32 * large, p.height as f32 * large];
        if !self.shows(at, size[0].max(size[1]) / 2.0) {
            return;
        }
        let corner = [0, 1].map(|i| (at[i] - size[i] / 2.0).round() as i32);
        // Only the part that shows.
        let whole = self.size();
        let shown = |i: usize| {
            let last = (size[i] as i32).min(whole[i] as i32 - corner[i]);
            (-corner[i]).max(0)..last
        };
        for y in shown(1) {
            for x in shown(0) {
                let sx = ((x as f32 / large) as u32).min(p.width - 1);
                let sy = ((y as f32 / large) as u32).min(p.height - 1);
                let i = (sy * p.width + sx) as usize * 4;
                let Some(&[r, g, b, a]) = p.rgba.get(i..i + 4) else {
                    continue;
                };
                if a == 0 {
                    continue;
                }
                let color = [r, g, b].map(f32::from);
                let k = f32::from(a) / 255.0 * alpha;
                if shines {
                    self.add(corner[0] + x, corner[1] + y, color, k);
                } else {
                    self.mix(corner[0] + x, corner[1] + y, color, k);
                }
            }
        }
    }

    /// A model's picture with its middle at `at` and as deep there as
    /// `depth`, behind what stands nearer at each point and hiding what is
    /// farther away. `scale` is the window's pixels for one of the original's.
    pub fn solid(&mut self, p: &Solid, at: [f32; 2], depth: f32, scale: f32, alpha: f32) {
        let (w, h) = (p.image.width as i32, p.image.height as i32);
        if !self.shows(at, w.max(h) as f32 / 2.0) {
            return;
        }
        let corner = [at[0] - w as f32 / 2.0, at[1] - h as f32 / 2.0].map(|v| v.round() as i32);
        let whole = [self.image.width as i32, self.image.height as i32];
        let shown = |i: usize, last: i32| (-corner[i]).max(0)..last.min(whole[i] - corner[i]);
        for y in shown(1, h) {
            for x in shown(0, w) {
                let i = y as usize * w as usize + x as usize;
                let (Some(&[r, g, b, a]), Some(near)) =
                    (p.image.rgba.get(i * 4..i * 4 + 4), p.near.get(i))
                else {
                    continue;
                };
                if a == 0 {
                    continue;
                }
                let near = (depth + f32::from(*near) / 4.0 / scale).max(0.0);
                let (x, y, near) = (corner[0] + x, corner[1] + y, step(near));
                if self.hidden(x, y, near) {
                    continue;
                }
                let k = f32::from(a) / 255.0 * alpha;
                if k >= 0.5 {
                    self.cover(x, y, near);
                }
                self.mix(x, y, [r, g, b].map(f32::from), k);
            }
        }
    }

    /// A picture as light with its middle at `at`, `large` times its size,
    /// turned by `angle` (radians, clockwise on the screen), as bright as
    /// `light`. With a `depth` it is behind what stands nearer.
    pub fn turned(
        &mut self,
        p: &Image,
        at: [f32; 2],
        large: f32,
        angle: f32,
        light: f32,
        depth: Option<f32>,
    ) {
        let half = [p.width as f32 * large / 2.0, p.height as f32 * large / 2.0];
        let reach = half[0].hypot(half[1]);
        if large <= 0.0 || p.width == 0 || p.height == 0 || !self.shows(at, reach) {
            return;
        }
        let (s, c) = angle.sin_cos();
        let near = depth.map(step);
        let r = reach.ceil() as i32;
        // Only the part that shows.
        let whole = self.size();
        let shown = |i: usize| {
            let (low, high) = (-at[i] - 1.0, whole[i] - at[i] + 1.0);
            (-r).max(low as i32)..=r.min(high as i32)
        };
        for y in shown(1) {
            for x in shown(0) {
                let (fx, fy) = (x as f32, y as f32);
                // Back into the picture: turned the other way.
                let u = (fx * c + fy * s + half[0]) / large;
                let v = (-fx * s + fy * c + half[1]) / large;
                if u < 0.0 || v < 0.0 || u >= p.width as f32 || v >= p.height as f32 {
                    continue;
                }
                let i = (v as u32 * p.width + u as u32) as usize * 4;
                let Some(&[r, g, b, a]) = p.rgba.get(i..i + 4) else {
                    continue;
                };
                if a > 0 {
                    let spot = [at[0] + fx, at[1] + fy].map(|v| v.round() as i32);
                    if near.is_some_and(|n| self.hidden(spot[0], spot[1], n)) {
                        continue;
                    }
                    self.add(
                        spot[0],
                        spot[1],
                        [r, g, b].map(f32::from),
                        f32::from(a) / 255.0 * light,
                    );
                }
            }
        }
    }

    /// A quarter picture mirrored into a whole one lying on the ground,
    /// its lower right corner at the middle `at`; `half` is how far on the
    /// screen it reaches along each of the ground's two ways. As opaque as
    /// `alpha` lets it be.
    pub fn laid(&mut self, p: &Image, at: [f32; 2], half: [[f32; 2]; 2], alpha: f32) {
        let [a, b] = half;
        let reach = [0, 1].map(|i| a[i].abs() + b[i].abs());
        let turn = a[0] * b[1] - a[1] * b[0];
        if turn.abs() < 1e-3 || p.width == 0 || p.height == 0 {
            return;
        }
        let whole = self.size();
        let shown = |i: usize| {
            let end = |v: f32| v.clamp(-1.0, whole[i] + 1.0) as i32;
            end(at[i] - reach[i])..=end(at[i] + reach[i])
        };
        for y in shown(1) {
            for x in shown(0) {
                let (dx, dy) = (x as f32 - at[0], y as f32 - at[1]);
                let u = ((dx * b[1] - dy * b[0]) / turn).abs();
                let v = ((dy * a[0] - dx * a[1]) / turn).abs();
                if u >= 1.0 || v >= 1.0 {
                    continue;
                }
                let sx = (((1.0 - u) * p.width as f32) as u32).min(p.width - 1);
                let sy = (((1.0 - v) * p.height as f32) as u32).min(p.height - 1);
                let i = (sy * p.width + sx) as usize * 4;
                if let Some(&[r, g, bl, al]) = p.rgba.get(i..i + 4) {
                    let k = f32::from(al) / 255.0 * alpha;
                    self.mix(x, y, [r, g, bl].map(f32::from), k);
                }
            }
        }
    }

    /// A beam from `a` to `b` as light: `wide` pixels across at `a` and
    /// `narrow` of that at `b`. The picture's height runs along it, its top
    /// toward `b`, `laid` times over the whole and slid on toward `b` by
    /// `slid` of its height; `lights` is how bright each end is and `depths`
    /// how deep, and it is behind what stands nearer.
    pub fn beam(
        &mut self,
        [a, b]: [[f32; 2]; 2],
        p: &Image,
        [wide, narrow]: [f32; 2],
        (laid, slid): (f32, f32),
        lights: [f32; 2],
        depths: [f32; 2],
    ) {
        let along = [b[0] - a[0], b[1] - a[1]];
        let long = along[0].hypot(along[1]);
        if long < 1.0 || wide <= 0.0 || p.width == 0 || p.height == 0 {
            return;
        }
        let dir = [along[0] / long, along[1] / long];
        let wide = wide.max(1.0);
        // Along its longer way a pixel at a time, only the part in the
        // picture, and across the other.
        let size = self.size();
        let main = usize::from(dir[1].abs() > dir[0].abs());
        let other = 1 - main;
        let reach = wide / 2.0 / dir[main].abs() + 1.0;
        let end = |i: usize, v: f32| v.clamp(-1.0, size[i] + 1.0) as i32;
        let from = end(main, a[main].min(b[main]) - reach);
        let to = end(main, a[main].max(b[main]) + reach);
        let (w, h) = (p.width as f32, p.height as f32);
        for m in from..=to {
            let k = (m as f32 - a[main]) / along[main];
            let middle = a[other] + along[other] * k;
            for o in end(other, middle - reach)..=end(other, middle + reach) {
                let mut at = [0.0; 2];
                (at[main], at[other]) = (m as f32 - a[main], o as f32 - a[other]);
                let k = (at[0] * dir[0] + at[1] * dir[1]) / long;
                let off = at[1] * dir[0] - at[0] * dir[1];
                let across = off / (wide * (1.0 + (narrow - 1.0) * k)) + 0.5;
                if !(0.0..=1.0).contains(&k) || !(0.0..1.0).contains(&across) {
                    continue;
                }
                let (x, y) = if main == 0 { (m, o) } else { (o, m) };
                if self.hidden(x, y, step(depths[0] + (depths[1] - depths[0]) * k)) {
                    continue;
                }
                let sx = ((across * w) as u32).min(p.width - 1);
                let turn = (slid + laid * (1.0 - k)).rem_euclid(1.0);
                let sy = ((turn * h) as u32).min(p.height - 1);
                let i = (sy * p.width + sx) as usize * 4;
                if let Some(&[r, g, bl, al]) = p.rgba.get(i..i + 4) {
                    let light = lights[0] + (lights[1] - lights[0]) * k;
                    let color = [r, g, bl].map(f32::from);
                    self.add(x, y, color, f32::from(al) / 255.0 * light);
                }
            }
        }
    }

    /// A planet: a ball with its map wrapped round it, lit from the side
    /// and `turned` by a part of a circle.
    pub fn globe(&mut self, at: [f32; 2], radius: f32, map: Option<&Image>, turned: f32) {
        self.ball(at, radius, map, None, |[dx, dy]| {
            let dz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
            let u = (dx.atan2(dz) / TAU + turned).rem_euclid(1.0);
            ([u, dy.asin() / PI + 0.5], light([dx, dy], dz))
        });
    }

    /// A planet of a space battle, seen by a camera turned and as high as
    /// `seen` ([`planet_at`]). The whole ball is as deep as `depth`.
    pub fn planet(
        &mut self,
        at: [f32; 2],
        radius: f32,
        map: Option<&Image>,
        turned: f32,
        seen: [f32; 2],
        depth: f32,
    ) {
        self.ball(at, radius, map, Some(step(depth)), |d| {
            planet_at(d, turned, seen)
        });
    }

    /// A ball with its `map` round it. `shown` tells which part of the map
    /// is at a place on it, in radii from its middle, and its light.
    fn ball(
        &mut self,
        at: [f32; 2],
        radius: f32,
        map: Option<&Image>,
        near: Option<u16>,
        shown: impl Fn([f32; 2]) -> ([f32; 2], f32),
    ) {
        let r = radius.max(2.0);
        if !self.shows(at, r) {
            return;
        }
        let size = self.size();
        let range = |i: usize| {
            let low = (at[i] - r).floor().max(0.0) as i32;
            low..(at[i] + r).ceil().min(size[i]) as i32
        };
        for y in range(1) {
            for x in range(0) {
                let dx = (x as f32 + 0.5 - at[0]) / r;
                let dy = (y as f32 + 0.5 - at[1]) / r;
                let flat = dx * dx + dy * dy;
                if flat >= 1.0 {
                    continue;
                }
                if near.is_some_and(|n| self.hidden(x, y, n)) {
                    continue;
                }
                let ([u, v], light) = shown([dx, dy]);
                let color = match map {
                    Some(m) => {
                        let mx = ((u * m.width as f32) as u32).min(m.width - 1);
                        let my = ((v * m.height as f32) as u32).min(m.height - 1);
                        let i = (my * m.width + mx) as usize * 4;
                        match m.rgba.get(i..i + 3) {
                            Some(&[r, g, b]) => [r, g, b].map(f32::from),
                            _ => [0.0; 3],
                        }
                    }
                    None => [120.0, 120.0, 130.0],
                };
                let edge = ((1.0 - flat.sqrt()) * r).min(1.0);
                self.mix(x, y, color.map(|c| (c * light).min(255.0)), edge);
                if let Some(n) = near.filter(|_| edge >= 0.5) {
                    self.cover(x, y, n);
                }
            }
        }
    }
}

/// Where on its map a planet of a space battle shows at `dx`, `dy` of its
/// ball (radii across and down from its middle), and its light (`0x74fb30`,
/// `0x750340`, `0x750120`). The camera is `turn`ed and looks from `above`
/// the ground (`0x5a8fa0`), the planet is `turned` by a part of a circle.
///
/// The original has the ball's up and down the wrong way round: the top of
/// the map is at the bottom of the screen, and it is seen from as far below
/// its middle as the camera is above the ground. The light stays where it
/// is on the field when the camera turns.
fn planet_at([dx, dy]: [f32; 2], turned: f32, [turn, above]: [f32; 2]) -> ([f32; 2], f32) {
    let dz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
    let ((s, c), (up, flat)) = (turn.sin_cos(), above.sin_cos());
    let near = dy * up + dz * flat;
    let at = [c * dx + s * near, s * dx - c * near, flat * dy - up * dz];
    let (ts, tc) = (turned * TAU).sin_cos();
    let (x, z) = (tc * at[0] + ts * at[1], tc * at[1] - ts * at[0]);
    let u = (x.atan2(z) / TAU + 0.25).rem_euclid(1.0);
    let v = 0.5 - at[2].clamp(-1.0, 1.0).asin() / PI;
    ([u, v], (at[0] * 32.0).round().max(6.0) / 32.0)
}

/// How lit a ball is where it is `deep` towards the eye, `at` across and
/// down from its middle.
pub(crate) fn light(at: [f32; 2], deep: f32) -> f32 {
    (deep * 0.64 - at[0] * 0.62 - at[1] * 0.45).max(0.0) + 0.08
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(c: &Canvas) -> usize {
        let dark = |p: &&[u8]| p[..3] != [0, 0, 0];
        c.image.rgba.chunks(4).filter(dark).count()
    }

    #[test]
    fn lines_are_cut_to_the_picture() {
        let mut c = Canvas::new([40, 30]);
        c.line([-1e6, 10.5], [1e6, 10.5], [255.0; 3], 1.0);
        let row = lit(&c);
        assert!((40..=80).contains(&row), "{row}");
        let before = c.image.clone();
        c.line([-50.0, -50.0], [-10.0, 400.0], [255.0; 3], 3.0);
        c.glow([-90.0, 4.0], 8.0, [255.0; 3], 1.0);
        c.globe([300.0, 4.0], 20.0, None, 0.0);
        assert_eq!(c.image, before);
    }

    /// A picture lit on its left half only.
    fn half_lit() -> Image {
        let mut rgba = vec![0u8; 8 * 4 * 4];
        for y in 0..4 {
            for x in 0..4 {
                let i = (y * 8 + x) * 4;
                rgba[i..i + 4].copy_from_slice(&[200, 200, 200, 255]);
            }
        }
        Image {
            words: 0,
            lift: 0,
            width: 8,
            height: 4,
            rgba,
        }
    }

    #[test]
    fn a_turned_picture_turns() {
        let at = |c: &Canvas, x: usize, y: usize| c.image.rgba[(y * 40 + x) * 4];
        let mut c = Canvas::new([40, 40]);
        c.turned(&half_lit(), [20.0, 20.0], 2.0, 0.0, 1.0, None);
        assert!(at(&c, 14, 20) > 0 && at(&c, 26, 20) == 0);
        // Half a turn puts the lit half on the right.
        let mut c = Canvas::new([40, 40]);
        c.turned(&half_lit(), [20.0, 20.0], 2.0, PI, 1.0, None);
        assert!(at(&c, 14, 20) == 0 && at(&c, 26, 20) > 0);
    }

    /// A shot goes behind the part of a ship that is nearer than it, and
    /// over the part that is farther away.
    #[test]
    fn a_ship_hides_what_is_behind_it() {
        // Its left half is 10 pixels nearer than its middle, its right half
        // 10 farther.
        let mut image = Image::new(20, 20);
        image.rgba.chunks_mut(4).for_each(|p| p[3] = 255);
        let near = (0..400).map(|i| if i % 20 < 10 { 40 } else { -40 });
        let ship = Solid {
            image,
            near: near.collect(),
        };
        let mut lamp = Image::new(30, 4);
        lamp.rgba.fill(200);
        let drawn = |shot: &dyn Fn(&mut Canvas)| {
            let mut c = Canvas::new([40, 40]);
            c.solid(&ship, [20.0, 20.0], 1_000.0, 1.0, 1.0);
            shot(&mut c);
            // Left of the ship, on its near half, its far half and right of it.
            [7, 15, 25, 32].map(|x| c.image.rgba[(20 * 40 + x) * 4] > 0)
        };
        let ends = [[2.0, 20.0], [38.0, 20.0]];
        for (depth, seen) in [
            (1_000.0, [true, false, true, true]),
            (980.0, [true, false, false, true]),
            (1_020.0, [true; 4]),
        ] {
            let bolt = |c: &mut Canvas| c.turned(&lamp, [20.0; 2], 1.0, 0.0, 1.0, Some(depth));
            assert_eq!(drawn(&bolt), seen, "a bolt at {depth}");
            let beam = |c: &mut Canvas| {
                c.beam(ends, &lamp, [4.0, 1.0], (1.0, 0.0), [1.0; 2], [depth; 2]);
            };
            assert_eq!(drawn(&beam), seen, "a beam at {depth}");
            let line = |c: &mut Canvas| c.line_at(ends, [200.0; 3], 2.0, [depth; 2], false);
            assert_eq!(drawn(&line), seen, "a line at {depth}");
        }
        // A beam that starts before the ship and ends behind it.
        let beam = |c: &mut Canvas| {
            c.beam(
                ends,
                &lamp,
                [4.0, 1.0],
                (1.0, 0.0),
                [1.0; 2],
                [1_100.0, 900.0],
            );
        };
        assert_eq!(drawn(&beam), [true, true, false, true]);
        // A light with no depth is over everything.
        let light = |c: &mut Canvas| c.turned(&lamp, [20.0; 2], 1.0, 0.0, 1.0, None);
        assert_eq!(drawn(&light), [true; 4]);
    }

    /// Ships hide each other point by point, whichever is drawn first, and a
    /// planet's ball is as deep all over.
    #[test]
    fn the_nearer_is_in_front_whatever_the_order() {
        let plain = |shade: u8| {
            let mut image = Image::new(20, 20);
            image.rgba.fill(255);
            image.rgba.chunks_mut(4).for_each(|p| p[0] = shade);
            let near = vec![0; 400];
            Solid { image, near }
        };
        let (near, far) = (plain(200), plain(50));
        for nearer_first in [true, false] {
            let mut c = Canvas::new([40, 40]);
            let mut ships = [(&far, 900.0), (&near, 1_100.0)];
            if nearer_first {
                ships.reverse();
            }
            for (ship, depth) in ships {
                c.solid(ship, [20.0; 2], depth, 1.0, 1.0);
            }
            c.planet([20.0; 2], 18.0, None, 0.0, [0.0, 1.0], 1_000.0);
            let at = |x: usize, y: usize| c.image.rgba[(y * 40 + x) * 4];
            assert_eq!(at(20, 20), 200);
            assert!(at(20, 5) > 0 && at(20, 5) != 200);
        }
    }

    /// A trail on the viewer's side of the middle comes round to the nearest.
    #[test]
    fn a_depth_below_nothing_is_the_nearest() {
        assert_eq!(step(1_000.0), 4_000);
        assert!(step(-0.1) > step(8_000.0));
    }

    /// A ring's quarter goes all the way round, flat on the ground.
    #[test]
    fn a_quarter_ring_is_laid_whole() {
        let mut p = Image::new(4, 4);
        // The farthest corner from the middle, along both ways.
        for i in [0, 1] {
            p.rgba[i * 4..i * 4 + 4].copy_from_slice(&[255; 4]);
        }
        let mut c = Canvas::new([100, 100]);
        c.laid(&p, [50.0, 50.0], [[40.0, 0.0], [0.0, 10.0]], 1.0);
        let at = |x: usize, y: usize| c.image.rgba[(y * 100 + x) * 4];
        assert_eq!([at(15, 42), at(85, 42), at(15, 58), at(85, 58)], [255; 4]);
        assert_eq!([at(50, 50), at(15, 50), at(15, 30)], [0; 3]);
    }

    #[test]
    fn a_beam_runs_from_end_to_end() {
        let mut c = Canvas::new([40, 40]);
        let mut p = half_lit();
        p.rgba.iter_mut().for_each(|v| *v = 255);
        let ends = [[5.0, 20.0], [35.0, 20.0]];
        c.beam(ends, &p, [8.0, 0.5], (4.0, 0.0), [1.0, 0.5], [0.0; 2]);
        let at = |x: usize, y: usize| c.image.rgba[(y * 40 + x) * 4];
        assert!(at(5, 20) > 0 && at(20, 21) > 0 && at(35, 20) > 0);
        assert!(at(20, 25) == 0 && at(38, 20) == 0 && at(2, 20) == 0);
        // Narrower and dimmer at the target.
        assert!(at(6, 23) > 0 && at(34, 23) == 0);
        assert!(at(34, 20) < at(6, 20));
    }

    /// As in QA's picture of Pinell in the original: the top of the map at
    /// the bottom, cut short, and the light from the left.
    #[test]
    fn a_battles_planet_stands_on_its_head() {
        let seen = [PI - PI / 3.0, 0.075 * PI];
        let at = |dx: f32, dy: f32| planet_at([dx, dy], 0.0, seen);
        assert!(at(0.0, 0.95).0[1] < 0.2 && at(0.0, -0.95).0[1] > 0.8);
        // Seen from below its middle, that is nearer the map's bottom.
        assert!((at(0.0, 0.0).0[1] - 0.575).abs() < 0.001);
        assert!(at(-0.6, 0.0).1 > 0.9 && at(0.9, -0.3).1 == 6.0 / 32.0);
        // Straight down on it is the map's bottom.
        assert!(planet_at([0.0; 2], 0.0, [0.0, PI / 2.0]).0[1] > 0.99);
        // It turns the way the map runs.
        let (was, now) = (at(0.0, 0.0).0[0], planet_at([0.0; 2], 0.1, seen).0[0]);
        assert!(
            ((now - was).rem_euclid(1.0) - 0.1).abs() < 0.001,
            "{was} {now}"
        );
    }

    #[test]
    fn a_globe_is_lit_from_the_upper_left() {
        let mut c = Canvas::new([40, 40]);
        c.globe([20.0, 20.0], 15.0, None, 0.0);
        let at = |x: usize, y: usize| c.image.rgba[(y * 40 + x) * 4];
        assert!(at(14, 14) > at(26, 26));
        assert_eq!(at(1, 1), 0);
    }
}
