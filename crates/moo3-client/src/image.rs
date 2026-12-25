//! Pictures as RGBA bytes: decoded from the original's PNG files, or
//! drawn from text with the original's fonts.

/// Straight (not premultiplied) RGBA, 8 bits a channel, rows top first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Image {
        Image {
            width,
            height,
            rgba: vec![0; width as usize * height as usize * 4],
        }
    }

    /// Decodes a PNG file of any colour type into RGBA.
    pub fn from_png(bytes: &[u8]) -> Result<Image, String> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let size = reader
            .output_buffer_size()
            .ok_or("the picture is too large")?;
        let mut buf = vec![0; size];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let (w, h) = (info.width, info.height);
        let pixels = w as usize * h as usize;
        let src = buf.get(..info.line_size * h as usize).unwrap_or(&buf);
        let mut rgba = Vec::with_capacity(pixels * 4);
        let row_of = |y: usize| src.get(y * info.line_size..(y + 1) * info.line_size);
        for y in 0..h as usize {
            let row = row_of(y).ok_or("short picture")?;
            match info.color_type {
                png::ColorType::Rgba => rgba.extend_from_slice(&row[..w as usize * 4]),
                png::ColorType::Rgb => {
                    for p in row.chunks_exact(3).take(w as usize) {
                        rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
                    }
                }
                png::ColorType::GrayscaleAlpha => {
                    for p in row.chunks_exact(2).take(w as usize) {
                        rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
                    }
                }
                png::ColorType::Grayscale => {
                    for &g in row.iter().take(w as usize) {
                        rgba.extend_from_slice(&[g, g, g, 255]);
                    }
                }
                png::ColorType::Indexed => return Err("palette left unexpanded".into()),
            }
        }
        Ok(Image {
            width: w,
            height: h,
            rgba,
        })
    }

    /// The picture as a PNG file.
    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&self.rgba)
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }

    /// The part of the picture from `x`, `y`, `w` by `h` pixels, clipped to
    /// the picture.
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Image {
        let w = w.min(self.width.saturating_sub(x));
        let h = h.min(self.height.saturating_sub(y));
        let mut out = Image::new(w, h);
        for row in 0..h {
            let from = (((y + row) * self.width + x) * 4) as usize;
            let to = (row * w * 4) as usize;
            let n = (w * 4) as usize;
            if let (Some(src), Some(dst)) =
                (self.rgba.get(from..from + n), out.rgba.get_mut(to..to + n))
            {
                dst.copy_from_slice(src);
            }
        }
        out
    }

    /// The picture upside down.
    pub fn flipped(&self) -> Image {
        let mut out = self.clone();
        let row = self.width as usize * 4;
        for (dst, src) in out
            .rgba
            .chunks_exact_mut(row)
            .zip(self.rgba.chunks_exact(row).rev())
        {
            dst.copy_from_slice(src);
        }
        out
    }

    /// The picture mirrored left to right.
    /// The picture turned a quarter round anticlockwise: what pointed up
    /// points left.
    pub fn turned_left(&self) -> Image {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut out = Image::new(self.height, self.width);
        for y in 0..h {
            for x in 0..w {
                // (x, y) goes to (y, w - 1 - x).
                let from = (y * w + x) * 4;
                let to = ((w - 1 - x) * h + y) * 4;
                out.rgba[to..to + 4].copy_from_slice(&self.rgba[from..from + 4]);
            }
        }
        out
    }

    /// `alpha` (0 to 1) as opaque as it was.
    pub fn fade(&mut self, alpha: f32) {
        let k = alpha.clamp(0.0, 1.0);
        for a in self.rgba.iter_mut().skip(3).step_by(4) {
            *a = (f32::from(*a) * k).round() as u8;
        }
    }

    /// The picture with its colours turned round, black for white. Its
    /// first column stays: in a button's strip it is the guide line.
    pub fn inverted(&self) -> Image {
        let mut out = self.clone();
        let w = self.width.max(1) as usize;
        for (i, p) in out.rgba.chunks_exact_mut(4).enumerate() {
            if i % w != 0 {
                p[..3].iter_mut().for_each(|c| *c = 255 - *c);
            }
        }
        out
    }

    pub fn mirrored(&self) -> Image {
        let mut out = self.clone();
        let w = self.width as usize;
        for (src, dst) in self
            .rgba
            .chunks_exact(w * 4)
            .zip(out.rgba.chunks_exact_mut(w * 4))
        {
            for x in 0..w {
                let from = (w - 1 - x) * 4;
                dst[x * 4..x * 4 + 4].copy_from_slice(&src[from..from + 4]);
            }
        }
        out
    }

    /// Text in one colour on a clear background, `px` pixels high, with
    /// the font's own spacing and kerning.
    pub fn from_text(font: &ab_glyph::FontVec, px: f32, text: &str, color: [u8; 3]) -> Image {
        Image::from_spaced_text(font, px, None, text, color)
    }

    /// The same with the letters set apart as `spacing` has them.
    pub fn from_spaced_text(
        font: &ab_glyph::FontVec,
        px: f32,
        spacing: Option<&Spacing>,
        text: &str,
        color: [u8; 3],
    ) -> Image {
        use ab_glyph::{Font, ScaleFont};
        let scaled = font.as_scaled(px);
        // Advances and kerning in window pixels.
        let step = |id, ch| match spacing {
            Some(s) => s.advance(font, id, ch) * px / s.height(font),
            None => scaled.h_advance(id),
        };
        let kern = |a, b| match spacing {
            Some(s) => s.kern(font, a, b) * px / s.height(font),
            None => scaled.kern(a, b),
        };
        let mut x = 0.0f32;
        let mut glyphs = Vec::new();
        let mut last = None;
        for ch in text.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(prev) = last {
                x += kern(prev, id);
            }
            glyphs.push(id.with_scale_and_position(px, ab_glyph::point(x, scaled.ascent())));
            x += step(id, ch);
            last = Some(id);
        }
        let width = x.ceil().max(1.0) as u32;
        let height = (scaled.ascent() - scaled.descent()).ceil().max(1.0) as u32;
        let mut img = Image::new(width, height);
        for g in glyphs {
            let Some(outline) = font.outline_glyph(g) else {
                continue;
            };
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let x = bounds.min.x as i64 + i64::from(gx);
                let y = bounds.min.y as i64 + i64::from(gy);
                if x < 0 || y < 0 || x >= i64::from(width) || y >= i64::from(height) {
                    return;
                }
                let at = (y as usize * width as usize + x as usize) * 4;
                if let Some(p) = img.rgba.get_mut(at..at + 4) {
                    let c = coverage.clamp(0.0, 1.0);
                    let a = (c * 255.0).round() as u8;
                    p.copy_from_slice(&[color[0], color[1], color[2], p[3].max(a)]);
                }
            });
        }
        img
    }
}

/// How the original sets a text's letters apart (`0x75d610`): it draws
/// every text at four times its size and halves it down twice, each
/// letter's width a whole pixel of the large text. See "Text sizes" in
/// `docs/reverse-engineering/ui-layouts.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// The text's size on the 800 by 600 screen, in pixels an em.
    pub em: f32,
    /// How wide the font's space comes out, in font units, where that is
    /// not its own width.
    pub space: Option<f32>,
    /// Widths are rounded, as a TrueType font's are; else cut.
    pub rounds: bool,
}

/// How much larger the original draws a text than it shows it.
const DRAWN: f32 = 4.0;

impl Spacing {
    /// The font's height at this size, which `ab_glyph` scales by.
    pub fn height(&self, font: &ab_glyph::FontVec) -> f32 {
        use ab_glyph::Font;
        self.pixels(font, font.height_unscaled())
    }

    fn pixels(&self, font: &ab_glyph::FontVec, units: f32) -> f32 {
        use ab_glyph::Font;
        units * self.em / font.units_per_em().unwrap_or(1000.0)
    }

    fn advance(&self, font: &ab_glyph::FontVec, id: ab_glyph::GlyphId, ch: char) -> f32 {
        use ab_glyph::Font;
        let own = font.h_advance_unscaled(id);
        let units = self.space.filter(|_| ch == ' ').unwrap_or(own);
        let large = self.pixels(font, units) * DRAWN;
        let whole = if self.rounds {
            large.round()
        } else {
            large.floor()
        };
        whole / DRAWN
    }

    fn kern(&self, font: &ab_glyph::FontVec, a: ab_glyph::GlyphId, b: ab_glyph::GlyphId) -> f32 {
        use ab_glyph::Font;
        (self.pixels(font, font.kern_unscaled(a, b)) * DRAWN).floor() / DRAWN
    }
}

/// A picture placed on the screen: its top-left pixel and the size it is
/// drawn at (stretched if that differs from its own).
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub image: Image,
    pub at: [f32; 2],
    pub size: [f32; 2],
}

impl Placed {
    /// The picture `alpha` (0 to 1) as opaque as it was: for fades.
    pub fn fade(&mut self, alpha: f32) {
        self.image.fade(alpha);
    }

    /// The picture stretched over `at`/`size` the way the original's
    /// "smart stretch" tiles are: corners kept, edges stretched one way,
    /// the middle both ways. The stretched row and column are the
    /// picture's middle ones.
    pub fn nine_slice(image: &Image, at: [f32; 2], size: [f32; 2]) -> Vec<Placed> {
        let (w, h) = (image.width, image.height);
        let cx = w.saturating_sub(1) / 2;
        let cy = h.saturating_sub(1) / 2;
        let mid_w = w - 2 * cx;
        let mid_h = h - 2 * cy;
        // Corners shrink when the target is smaller than the picture.
        let kx = (cx as f32).min(size[0] / 2.0);
        let ky = (cy as f32).min(size[1] / 2.0);
        let cols = [
            (0, cx, at[0], kx),
            (cx, mid_w, at[0] + kx, size[0] - 2.0 * kx),
            (cx + mid_w, cx, at[0] + size[0] - kx, kx),
        ];
        let rows = [
            (0, cy, at[1], ky),
            (cy, mid_h, at[1] + ky, size[1] - 2.0 * ky),
            (cy + mid_h, cy, at[1] + size[1] - ky, ky),
        ];
        let mut out = Vec::new();
        for &(sy, sh, dy, dh) in &rows {
            for &(sx, sw, dx, dw) in &cols {
                if sw == 0 || sh == 0 || dw <= 0.0 || dh <= 0.0 {
                    continue;
                }
                out.push(Placed {
                    image: image.crop(sx, sy, sw, sh),
                    at: [dx, dy],
                    size: [dw, dh],
                });
            }
        }
        out
    }

    /// At its own size.
    pub fn at(image: Image, at: [f32; 2]) -> Placed {
        let size = [image.width as f32, image.height as f32];
        Placed { image, at, size }
    }
}

/// A picture cut to the box `lo`..`hi`; `None` when
/// none of it is inside.
pub fn clipped(p: Placed, lo: [f32; 2], hi: [f32; 2]) -> Option<Placed> {
    let (x0, y0) = (p.at[0].max(lo[0]), p.at[1].max(lo[1]));
    let (x1, y1) = (
        (p.at[0] + p.size[0]).min(hi[0]),
        (p.at[1] + p.size[1]).min(hi[1]),
    );
    if x1 <= x0 || y1 <= y0 || p.size[0] <= 0.0 || p.size[1] <= 0.0 {
        return None;
    }
    if x0 == p.at[0] && y0 == p.at[1] && x1 == p.at[0] + p.size[0] && y1 == p.at[1] + p.size[1] {
        return Some(p);
    }
    let kx = p.image.width as f32 / p.size[0];
    let ky = p.image.height as f32 / p.size[1];
    let cx = ((x0 - p.at[0]) * kx).floor() as u32;
    let cy = ((y0 - p.at[1]) * ky).floor() as u32;
    let cw = (((x1 - x0) * kx).ceil() as u32).clamp(1, p.image.width.saturating_sub(cx).max(1));
    let ch = (((y1 - y0) * ky).ceil() as u32).clamp(1, p.image.height.saturating_sub(cy).max(1));
    Some(Placed {
        image: p.image.crop(cx, cy, cw, ch),
        at: [x0, y0],
        // A stretched row or column has no part to cut at.
        size: [
            if kx < 1.0 { x1 - x0 } else { cw as f32 / kx },
            if ky < 1.0 { y1 - y0 } else { ch as f32 / ky },
        ],
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_turned_picture_points_left() {
        // A 2 by 3 picture with its top-left pixel lit ends 3 by 2 with
        // that pixel at the bottom-left.
        let mut p = Image::new(2, 3);
        p.rgba[3] = 255;
        let t = p.turned_left();
        assert_eq!((t.width, t.height), (3, 2));
        assert_eq!(t.rgba[3 * 4 + 3], 255);
        assert_eq!(
            t.rgba
                .iter()
                .skip(3)
                .step_by(4)
                .filter(|a| **a == 255)
                .count(),
            1
        );
    }
    use super::*;

    /// A 2x1 PNG: one opaque red pixel and one half-clear blue one.
    fn tiny_png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 2, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap_or_else(|e| panic!("{e}"));
            w.write_image_data(&[255, 0, 0, 255, 0, 0, 255, 128])
                .unwrap_or_else(|e| panic!("{e}"));
        }
        out
    }

    #[test]
    fn a_picture_survives_its_png() {
        let i = Image {
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 255, 4, 5, 6, 255],
        };
        assert_eq!(Image::from_png(&i.to_png().unwrap()).unwrap(), i);
    }

    #[test]
    fn flipped_turns_rows_over() {
        let i = Image {
            width: 1,
            height: 2,
            rgba: vec![1, 1, 1, 1, 2, 2, 2, 2],
        };
        assert_eq!(i.flipped().rgba, vec![2, 2, 2, 2, 1, 1, 1, 1]);
    }

    #[test]
    fn nine_slice_keeps_corners() {
        let mut img = Image::new(5, 5);
        for (k, p) in img.rgba.chunks_exact_mut(4).enumerate() {
            p[0] = k as u8;
        }
        let parts = Placed::nine_slice(&img, [10.0, 20.0], [50.0, 30.0]);
        assert_eq!(parts.len(), 9);
        // Top-left corner: 2x2 at its own size.
        assert_eq!((parts[0].at, parts[0].size), ([10.0, 20.0], [2.0, 2.0]));
        assert_eq!(parts[0].image.width, 2);
        // The middle is the picture's centre pixel, stretched.
        assert_eq!((parts[4].at, parts[4].size), ([12.0, 22.0], [46.0, 26.0]));
        assert_eq!(parts[4].image.rgba[0], 12);
        // Bottom-right corner.
        assert_eq!(parts[8].at, [58.0, 48.0]);
        assert_eq!(parts[8].image.rgba[0], 18);
    }

    #[test]
    fn decodes_png() {
        let img = Image::from_png(&tiny_png()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.rgba, [255, 0, 0, 255, 0, 0, 255, 128]);
        assert!(Image::from_png(b"not a picture").is_err());
    }
}
