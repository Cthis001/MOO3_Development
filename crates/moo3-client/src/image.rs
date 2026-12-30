//! Pictures as RGBA bytes: decoded from the original's PNG files, or
//! drawn from text with the original's fonts.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

/// Straight (not premultiplied) RGBA, 8 bits a channel, rows top first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// For words, how large they are drawn, in hundredths of their size on
    /// the original's screen, by which [`as_drawn`] makes them as heavy as
    /// the original's; 0 for any other picture.
    pub words: u16,
    /// For words in a larger window, how far below its place the picture
    /// goes, in 256ths of a window pixel (up is negative): what is left
    /// once the row its letters start in is a whole one.
    pub lift: i16,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Image {
        Image {
            width,
            height,
            rgba: vec![0; width as usize * height as usize * 4],
            words: 0,
            lift: 0,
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
            words: 0,
            lift: 0,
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
        out.words = self.words;
        out.lift = self.lift;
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
    pub fn from_text(font: &Face, px: f32, text: &str, color: [u8; 3]) -> Image {
        Image::from_spaced_text(font, px, None, text, color)
    }

    /// The same with the letters set apart as `spacing` has them. Drawn as
    /// the original draws its texts (`0x75d610`, `0x749b80`): the letters
    /// four times as large in pixels that are on or off, each shown pixel
    /// as solid as the share of its 16 that is on. The squares of 16 are
    /// counted from the ink's own left and top edge, so a text's first
    /// stem and the tops of its capitals are sharp.
    pub fn from_spaced_text(
        font: &Face,
        px: f32,
        spacing: Option<&Spacing>,
        text: &str,
        color: [u8; 3],
    ) -> Image {
        use ab_glyph::{Font, ScaleFont};
        const N: i32 = DRAWN as i32;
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
        let mut letters = Vec::new();
        let mut last = None;
        // The letters' left and top edge, in large pixels from the pen's start
        // and the base line. A blank has its place on the line.
        let mut edge: Option<[i32; 2]> = None;
        for ch in text.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(prev) = last {
                x += kern(prev, id);
            }
            let pen = (x * DRAWN).round() as i32;
            let letter = font.letter(id, px * DRAWN);
            if letter.width > 0 || ch == ' ' {
                let [l, t] = [pen + letter.left, letter.top];
                edge = Some(edge.map_or([l, t], |e| [e[0].min(l), e[1].min(t)]));
            }
            // A letter the font has not leaves its room empty (`0x75d470`
            // draws none for glyph 0), as before a name typed with one.
            if id.0 != 0 {
                letters.push((pen, letter));
            }
            x += step(id, ch);
            last = Some(id);
        }
        let width = x.ceil().max(1.0) as u32;
        let [left, top] = edge.unwrap_or_default();
        let scale = spacing.map_or(1.0, |s| px / s.height(font));
        // The row the ink starts in: a part of a pixel over the base line
        // is dropped, not rounded (`0x75e0a0`). A pixel of the original's
        // screen, whatever the window's: in a larger one the words stand
        // where the original's do, not where that window's pixels put them.
        let own = if (scale - 1.0).abs() < 0.001 {
            top
        } else {
            let tops = text.chars().filter_map(|ch| {
                let letter = font.letter(scaled.glyph_id(ch), px / scale * DRAWN);
                (letter.width > 0 || ch == ' ').then_some(letter.top)
            });
            tops.min().unwrap_or(0)
        };
        let over = (own / N) as f32 * scale;
        let from = base_row(font, px) + over.round() as i32;
        // As high as a line, and a row more where a tail goes under it.
        let feet = letters.iter().filter_map(|(_, l)| {
            let foot = l.on.iter().rposition(|on| *on)? / l.width;
            Some(from + (l.top + foot as i32 - top) / N + 1)
        });
        let height = line_rows(font, px).max(feet.max().unwrap_or(0) as u32);
        let mut img = Image::new(width, height);
        img.lift = ((over - over.round()) * 256.0) as i16;
        img.words = (scale * 100.0).round().clamp(1.0, 10_000.0) as u16;
        let mut on = vec![0u8; width as usize * height as usize];
        for (pen, letter) in letters {
            for (i, _) in letter.on.iter().enumerate().filter(|(_, on)| **on) {
                let (lx, ly) = ((i % letter.width) as i32, (i / letter.width) as i32);
                let x = (pen + letter.left + lx - left) / N;
                let y = from + (letter.top + ly - top) / N;
                if (0..width as i32).contains(&x) && (0..height as i32).contains(&y) {
                    on[y as usize * width as usize + x as usize] += 1;
                }
            }
        }
        for (p, on) in img.rgba.chunks_exact_mut(4).zip(on) {
            // Two letters may share a large pixel.
            let a = f32::from(on.min(16)) / 16.0 * 255.0;
            if on > 0 {
                p.copy_from_slice(&[color[0], color[1], color[2], a.round() as u8]);
            }
        }
        img
    }
}

/// How many rows a line of text `px` high has, whatever its letters. Its
/// picture may have one more for a tail ("g").
pub fn line_rows(font: &Face, px: f32) -> u32 {
    use ab_glyph::{Font, ScaleFont};
    let scaled = font.as_scaled(px);
    (scaled.ascent() - scaled.descent()).ceil().max(1.0) as u32
}

/// The row of a text's picture its letters stand on, in a text `px` high.
pub fn base_row(font: &Face, px: f32) -> i32 {
    use ab_glyph::{Font, ScaleFont};
    font.as_scaled(px).ascent().round() as i32
}

/// A font and the letters drawn from it so far.
pub struct Face {
    font: ab_glyph::FontVec,
    letters: std::cell::RefCell<HashMap<(ab_glyph::GlyphId, u32), Rc<Letter>>>,
}

/// A letter in pixels that are on or off, in the box its outline touches,
/// placed from the pen on the base line (down is positive).
struct Letter {
    left: i32,
    top: i32,
    width: usize,
    on: Vec<bool>,
}

impl std::ops::Deref for Face {
    type Target = ab_glyph::FontVec;
    fn deref(&self) -> &Self::Target {
        &self.font
    }
}

impl From<ab_glyph::FontVec> for Face {
    fn from(font: ab_glyph::FontVec) -> Face {
        Face {
            font,
            letters: Default::default(),
        }
    }
}

impl Face {
    /// A letter `px` high.
    fn letter(&self, id: ab_glyph::GlyphId, px: f32) -> Rc<Letter> {
        // Letters kept at most: some hundred sizes of a font.
        const KEPT: usize = 10_000;
        let key = (id, px.to_bits());
        if let Some(l) = self.letters.borrow().get(&key) {
            return l.clone();
        }
        let letter = Rc::new(self.draw(id, px));
        let mut kept = self.letters.borrow_mut();
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(key, letter.clone());
        letter
    }

    fn draw(&self, id: ab_glyph::GlyphId, px: f32) -> Letter {
        use ab_glyph::Font;
        let mut letter = Letter {
            left: 0,
            top: 0,
            width: 0,
            on: Vec::new(),
        };
        let placed = id.with_scale_and_position(px, ab_glyph::point(0.0, 0.0));
        let Some(outline) = self.font.outline_glyph(placed) else {
            return letter;
        };
        let bounds = outline.px_bounds();
        let (w, h) = (bounds.width() as usize, bounds.height() as usize);
        let mut on = vec![false; w * h];
        outline.draw(|x, y, coverage| {
            if let Some(p) = on.get_mut(y as usize * w + x as usize) {
                *p = coverage >= 0.5;
            }
        });
        // The whole pixels its outline touches, inked or not, as FreeType
        // measures a letter (`0x75d470`): a round capital of 35.1 counts as
        // 36 high, though its top row has no pixel on.
        letter.left = bounds.min.x as i32;
        letter.top = bounds.min.y as i32;
        letter.width = w;
        letter.on = on;
        letter
    }
}

/// Picture `i` of `pictures` as it goes on the screen, with words as heavy
/// as the original's. It draws each text twice over itself (`0x75e0a0`), so
/// a pixel half covered ends three quarters the words' colour. The second
/// time leaves alone what is already as high as the words' colour
/// (`0x749b80` compares the two as 15-bit colours): light words on dark are
/// drawn twice, dark ones on light once. `pictures` are in the order drawn;
/// under them all is black.
///
/// In a larger window the pixels are smaller, and so is what the second time
/// adds to a letter's edge. The edge is made as much more solid as brings
/// the weight back ([`edge_power`]).
pub fn as_drawn(pictures: &[Placed], i: usize) -> Cow<'_, Image> {
    let p = &pictures[i];
    if p.image.words == 0 {
        return Cow::Borrowed(&p.image);
    }
    let mut image = p.image.clone();
    let (at, size) = p.on_pixels();
    let far = [at[0] + size[0], at[1] + size[1]];
    let over = |u: &&Placed| (0..2).all(|i| u.at[i] < far[i] && u.at[i] + u.size[i] > at[i]);
    let under: Vec<&Placed> = pictures[..i].iter().filter(over).collect();
    let (w, h) = (image.width as usize, image.height as usize);
    let power = edge_power(f32::from(p.image.words) / 100.0);
    // How solid the words are inside, for those that fade.
    let whole = image.rgba.iter().skip(3).step_by(4).max().copied();
    let whole = f32::from(whole.unwrap_or(255)) / 255.0;
    for (n, px) in image.rgba.chunks_exact_mut(4).enumerate() {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        if a == 0 || a == 255 {
            continue;
        }
        let words = [r, g, b].map(f32::from);
        let q = [
            at[0] + ((n % w) as f32 + 0.5) * size[0] / w as f32,
            at[1] + ((n / w) as f32 + 0.5) * size[1] / h as f32,
        ];
        let share = f32::from(a) / 255.0;
        // Nothing is lower than black; white over white shows nothing.
        let light = match [r, g, b] {
            [0, 0, 0] => false,
            [255, 255, 255] => true,
            _ => {
                let ground = colour_at(&under, q);
                let once = [0, 1, 2].map(|i| ground[i] + (words[i] - ground[i]) * share);
                high(once) < high(words)
            }
        };
        if light {
            let share = whole * (1.0 - (1.0 - share / whole).powf(power / 2.0));
            let twice = 1.0 - (1.0 - share) * (1.0 - share);
            px[3] = (twice * 255.0).round() as u8;
        }
    }
    Cow::Owned(image)
}

/// The pictures at `changed` and the words drawn over them, which
/// [`as_drawn`] makes by what is under them, in the order drawn.
pub fn with_words_over(pictures: &[Placed], changed: &[usize]) -> Vec<usize> {
    let over = |p: &Placed, u: &Placed| {
        let (at, size) = p.on_pixels();
        (0..2).all(|i| u.at[i] < at[i] + size[i] && u.at[i] + u.size[i] > at[i])
    };
    let mut out: Vec<usize> = changed.to_vec();
    for (i, p) in pictures
        .iter()
        .enumerate()
        .filter(|(_, p)| p.image.words > 0)
    {
        let under = |c: &usize| *c < i && pictures.get(*c).is_some_and(|u| over(p, u));
        if changed.iter().any(under) {
            out.push(i);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// How many times words `scale` times their size on the original's screen
/// would have to be drawn over themselves to gain what the original's gain
/// from being drawn twice. A straight edge crosses its pixels anywhere, so
/// `n` times make them `n / (n + 1)` solid on average where once makes them
/// half: twice adds a sixth of a pixel, and `scale` sixths are wanted. Past
/// twice the size the edges would lose their shades, so it stops there.
fn edge_power(scale: f32) -> f32 {
    let solid = 0.5 + scale.clamp(1.0, 2.0) / 6.0;
    solid / (1.0 - solid)
}

/// A colour as the original's screen keeps it, five bits each of red, green
/// and blue in that order, to compare two by.
fn high(colour: [f32; 3]) -> u32 {
    colour
        .into_iter()
        .fold(0, |all, c| all << 5 | (c.clamp(0.0, 255.0) as u32) >> 3)
}

/// The colour `pictures`, the last on top, show at `q`.
fn colour_at(pictures: &[&Placed], q: [f32; 2]) -> [f32; 3] {
    let mut colour = [0.0; 3];
    let mut left = 1.0;
    for p in pictures.iter().rev() {
        let of = [p.image.width, p.image.height];
        let at = [0, 1].map(|i| ((q[i] - p.at[i]) / p.size[i] * of[i] as f32).floor());
        if (0..2).any(|i| at[i].is_nan() || at[i] < 0.0 || at[i] >= of[i] as f32) {
            continue;
        }
        let from = (at[1] as usize * of[0] as usize + at[0] as usize) * 4;
        let Some(c) = p.image.rgba.get(from..from + 4) else {
            continue;
        };
        let share = left * f32::from(c[3]) / 255.0;
        for i in 0..3 {
            colour[i] += share * f32::from(c[i]);
        }
        left -= share;
        if left < 0.01 {
            break;
        }
    }
    colour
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
    pub fn height(&self, font: &Face) -> f32 {
        use ab_glyph::Font;
        self.pixels(font, font.height_unscaled())
    }

    fn pixels(&self, font: &Face, units: f32) -> f32 {
        use ab_glyph::Font;
        units * self.em / font.units_per_em().unwrap_or(1000.0)
    }

    fn advance(&self, font: &Face, id: ab_glyph::GlyphId, ch: char) -> f32 {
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

    fn kern(&self, font: &Face, a: ab_glyph::GlyphId, b: ab_glyph::GlyphId) -> f32 {
        use ab_glyph::Font;
        (self.pixels(font, font.kern_unscaled(a, b)) * DRAWN).floor() / DRAWN
    }
}

/// How wide the original takes a text to be when it breaks lines, in pixels
/// of its 800 by 600 screen (`0x72be70`, `0x778bc0`, `0x75d610`): from the
/// first letter's left edge to the last one's right, in whole pixels, and one
/// more. A blank at the end counts as the difference between "x x" and "xx"
/// (`0x93aa58`), whose letters are a blank apart.
pub fn measured(font: &Face, spacing: &Spacing, text: &str) -> f32 {
    let wide = |t: &str| ink_width(font, spacing, t);
    let blank = if text.ends_with(' ') {
        wide("x x") - wide("xx")
    } else {
        0
    };
    (wide(text) + blank) as f32
}

fn ink_width(font: &Face, spacing: &Spacing, text: &str) -> i32 {
    use ab_glyph::Font;
    const N: i32 = DRAWN as i32;
    // A letter takes every large pixel its outline touches (`0x75d470`).
    let large = |units: f32| spacing.pixels(font, units) * DRAWN;
    let mut pen = 0.0f32;
    let mut last = None;
    let mut ink: Option<[i32; 2]> = None;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(prev) = last {
            pen += spacing.kern(font, prev, id);
        }
        let at = (pen * DRAWN).round() as i32;
        let [l, r] = match font.outline(id).filter(|_| ch != ' ') {
            Some(o) => [
                at + large(o.bounds.min.x).floor() as i32,
                at + large(o.bounds.max.x).ceil() as i32,
            ],
            None => [at, at],
        };
        ink = Some(ink.map_or([l, r], |i| [i[0].min(l), i[1].max(r)]));
        pen += spacing.advance(font, id, ch);
        last = Some(id);
    }
    ink.map_or(0, |[l, r]| (r - l + N - 1).div_euclid(N) + 1)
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
    /// Where the picture goes in the window, and how large. One drawn at
    /// its own size goes on whole pixels: at a fraction the linear sampler
    /// blurs it, which made small text grey and thin.
    pub fn on_pixels(&self) -> ([f32; 2], [f32; 2]) {
        let own = [self.image.width as f32, self.image.height as f32];
        if (0..2).all(|i| (self.size[i] - own[i]).abs() < 0.75) {
            let lift = f32::from(self.image.lift) / 256.0;
            ([self.at[0].round(), (self.at[1] + lift).round()], own)
        } else {
            (self.at, self.size)
        }
    }

    /// The picture `alpha` (0 to 1) as opaque as it was: for fades.
    pub fn fade(&mut self, alpha: f32) {
        self.image.fade(alpha);
    }

    /// The picture stretched over `at`/`size` the way the original's
    /// "smart stretch" tiles are: corners kept, edges stretched one way,
    /// the middle both ways. The stretched row and column are the
    /// picture's middle ones.
    ///
    /// A rect that starts on a whole pixel ends on one, what is over cut
    /// off, as the original's: else its corners, which go on whole pixels,
    /// part from its middle (the FLEETS list's headings, 15.5 high).
    pub fn nine_slice(image: &Image, at: [f32; 2], size: [f32; 2]) -> Vec<Placed> {
        let whole = |v: f32| (v - v.round()).abs() < 0.01;
        let size = [0, 1].map(|i| {
            if whole(at[i]) && !whole(size[i]) && size[i] > 1.0 {
                size[i].floor()
            } else {
                size[i]
            }
        });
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
    fn words_over_a_changed_picture_are_made_anew_with_it() {
        let at = |x: f32, words: u16| {
            let mut image = Image::new(4, 4);
            image.words = words;
            Placed::at(image, [x, 0.0])
        };
        // Words under it, words on it, a picture on it, words beside it.
        let all = [
            at(1.0, 100),
            at(0.0, 0),
            at(3.0, 100),
            at(2.0, 0),
            at(4.0, 100),
        ];
        assert_eq!(with_words_over(&all, &[1]), [1, 2]);
        assert_eq!(with_words_over(&all, &[3, 1]), [1, 2, 3, 4]);
        assert!(with_words_over(&all, &[]).is_empty());
    }

    #[test]
    fn a_picture_survives_its_png() {
        let i = Image {
            words: 0,
            lift: 0,
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 255, 4, 5, 6, 255],
        };
        assert_eq!(Image::from_png(&i.to_png().unwrap()).unwrap(), i);
    }

    #[test]
    fn flipped_turns_rows_over() {
        let i = Image {
            words: 0,
            lift: 0,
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
    fn a_tile_part_of_a_pixel_too_high_is_cut() {
        let foot = |at: f32, high: f32| {
            let parts = Placed::nine_slice(&Image::new(10, 10), [5.0, at], [81.0, high]);
            for col in 0..3 {
                let (mid, low) = (&parts[3 + col], &parts[6 + col]);
                assert_eq!(mid.at[1] + mid.size[1], low.at[1], "no gap");
            }
            parts[8].at[1] + parts[8].size[1]
        };
        assert_eq!(foot(172.0, 15.5), 187.0);
        assert_eq!(foot(172.0, 15.0), 187.0);
        assert_eq!(foot(171.5, 15.5), 187.0);
    }

    #[test]
    fn decodes_png() {
        let img = Image::from_png(&tiny_png()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.rgba, [255, 0, 0, 255, 0, 0, 255, 128]);
        assert!(Image::from_png(b"not a picture").is_err());
    }

    /// Light words gain from being drawn twice, dark ones do not, and a
    /// larger window's edges are made up for its smaller pixels.
    #[test]
    fn words_are_as_heavy_as_the_originals() {
        let placed = |rgba: [u8; 4], words| Placed {
            image: Image {
                width: 1,
                height: 1,
                rgba: rgba.to_vec(),
                words,
                lift: 0,
            },
            at: [3.0, 4.0],
            size: [1.0, 1.0],
        };
        let alpha = |ground: Option<[u8; 3]>, colour: [u8; 3], words| {
            let [r, g, b] = colour;
            let mut all = Vec::new();
            all.extend(ground.map(|[r, g, b]| placed([r, g, b, 255], 0)));
            // Another picture beside it counts for nothing.
            all.push(placed([255; 4], 0));
            all.last_mut().unwrap().at = [9.0, 4.0];
            // The words' inside, then a pixel half covered.
            let mut text = placed([r, g, b, 255], words);
            text.image.width = 2;
            text.image.rgba.extend([r, g, b, 128]);
            text.image.rgba.rotate_left(4);
            text.size = [2.0, 1.0];
            all.push(text);
            let drawn = as_drawn(&all, all.len() - 1);
            assert_eq!(drawn.rgba[7], 255);
            drawn.rgba[3]
        };
        let (white, black) = ([255; 3], [0; 3]);
        assert_eq!(alpha(Some(black), white, 100), 192);
        assert_eq!(alpha(None, white, 100), 192, "over the map");
        assert_eq!(alpha(Some(white), black, 100), 128);
        // Red counts before green and blue.
        assert_eq!(alpha(Some([80, 255, 255]), [160, 0, 0], 100), 192);
        assert_eq!(alpha(Some([160, 0, 0]), [80, 255, 255], 100), 128);
        // Twice as large: as if drawn five times.
        assert_eq!(alpha(Some(black), white, 200), 247);
        assert_eq!(alpha(Some(white), black, 200), 128);
        assert_eq!(alpha(Some(black), white, 0), 128, "not words");
    }

    /// A letter the font has not leaves a gap as wide as its box, with no box
    /// in it (`0x75d470`), as before QA's design "\u{1}QAFrig1".
    #[test]
    fn an_unknown_letter_is_a_gap() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = crate::assets::Assets::open(&install).unwrap();
        let font = assets.font("EurostileLTStd-Cn.otf").unwrap();
        let spacing = Spacing {
            em: 12.0,
            space: Some(204.0),
            rounds: false,
        };
        let px = spacing.height(&font);
        let starts = |words: &str| {
            let i = Image::from_spaced_text(&font, px, Some(&spacing), words, [0; 3]);
            let ink =
                |x: &u32| (0..i.height).any(|y| i.rgba[((y * i.width + x) * 4 + 3) as usize] > 0);
            (0..i.width).find(ink)
        };
        assert_eq!(starts("QAFrig1"), Some(0));
        assert_eq!(starts("\u{1}QAFrig1"), Some(6), "as the original's");
    }

    /// No part of a letter falls outside its text's picture, and the first
    /// stem and the capitals' tops are sharp, as the original's.
    #[test]
    fn letters_are_whole_and_start_on_a_pixel() {
        use ab_glyph::Font;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = crate::assets::Assets::open(&install).unwrap();
        for file in [
            "EUBC____.ttf",
            "EurostileLTStd-Cn.otf",
            "EurostileLTStd-BoldEx2.otf",
            "EurostileLTStd-Ex2.otf",
        ] {
            let font = assets.font(file).unwrap();
            for em in [10.0, 11.0, 12.0, 14.0, 18.0, 24.0] {
                for scale in [1.0, 1.35, 2.0] {
                    let spacing = Spacing {
                        em,
                        space: None,
                        rounds: false,
                    };
                    let px = spacing.height(&font) * scale;
                    let words = "Hoping, JUDGY (quay): j";
                    let i = Image::from_spaced_text(&font, px, Some(&spacing), words, [9; 3]);
                    let ink: f32 = i.rgba.chunks_exact(4).map(|p| f32::from(p[3])).sum();
                    let ink = ink / 255.0 * 16.0;
                    let of = |c| font.letter(font.glyph_id(c), px * DRAWN);
                    let whole = |c| of(c).on.iter().filter(|on| **on).count();
                    let whole = words.chars().map(whole).sum::<usize>() as f32;
                    assert!(ink > whole * 0.995, "{file} {em} {scale}: {ink} of {whole}");
                    // The H's stem starts with the first column.
                    let first = |y: u32| i.rgba[((y * i.width) * 4 + 3) as usize];
                    assert!((0..i.height).any(|y| first(y) > 128), "{file} {em} {scale}");
                }
            }
        }
    }
}
