//! A picture the space battle is drawn on: lines and lights, pictures and
//! planets.

use std::f32::consts::{PI, TAU};

use crate::image::Image;

/// An opaque picture drawn on in place. Colours go from 0 to 255.
pub struct Canvas {
    pub image: Image,
}

impl Canvas {
    pub fn new(size: [u32; 2]) -> Canvas {
        let mut image = Image::new(size[0].max(1), size[1].max(1));
        for p in image.rgba.chunks_exact_mut(4) {
            p[3] = 255;
        }
        Canvas { image }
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

    /// The same stars every time, slid by parts of the picture's size.
    pub fn stars(&mut self, slid: [f32; 2], dot: [f32; 2]) {
        let [w, h] = self.size();
        let mut seed = 0x2545_f491u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        for _ in 0..500 {
            let at = [
                (next() + slid[0]).fract() * w,
                (next() + slid[1]).fract() * h,
            ];
            let c = 50.0 + 160.0 * next().powi(3);
            self.fill(at, dot, [c, c, c + 10.0]);
        }
    }

    /// A line of light, `wide` pixels across.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], color: [f32; 3], wide: f32) {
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
            for o in (across - half).floor() as i32..=(across + half).floor() as i32 {
                let off = (o as f32 + 0.5 - across).abs();
                let k = (half + 0.5 - off).clamp(0.0, 1.0);
                let (x, y) = if long == 0 { (along, o) } else { (o, along) };
                self.add(x, y, color, k);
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
        for y in 0..size[1] as i32 {
            for x in 0..size[0] as i32 {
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

    /// A planet: a ball with its map wrapped round it, lit from the side
    /// and `turned` by a part of a circle.
    pub fn globe(&mut self, at: [f32; 2], radius: f32, map: Option<&Image>, turned: f32) {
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
                let dz = (1.0 - flat).sqrt();
                let color = match map {
                    Some(m) => {
                        let u = (dx.atan2(dz) / TAU + turned).rem_euclid(1.0);
                        let v = dy.asin() / PI + 0.5;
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
                let light = (dz * 0.64 - dx * 0.62 - dy * 0.45).max(0.0) + 0.08;
                let edge = ((1.0 - flat.sqrt()) * r).min(1.0);
                self.mix(x, y, color.map(|c| (c * light).min(255.0)), edge);
            }
        }
    }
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

    #[test]
    fn a_globe_is_lit_from_the_upper_left() {
        let mut c = Canvas::new([40, 40]);
        c.globe([20.0, 20.0], 15.0, None, 0.0);
        let at = |x: usize, y: usize| c.image.rgba[(y * 40 + x) * 4];
        assert!(at(14, 14) > at(26, 26));
        assert_eq!(at(1, 1), 0);
    }
}
