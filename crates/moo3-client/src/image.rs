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

    /// Text in one colour on a clear background, `px` pixels high, with
    /// the font's own spacing and kerning.
    pub fn from_text(font: &ab_glyph::FontVec, px: f32, text: &str, color: [u8; 3]) -> Image {
        use ab_glyph::{Font, ScaleFont};
        let scaled = font.as_scaled(px);
        let mut x = 0.0f32;
        let mut glyphs = Vec::new();
        let mut last = None;
        for ch in text.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(prev) = last {
                x += scaled.kern(prev, id);
            }
            glyphs.push(id.with_scale_and_position(px, ab_glyph::point(x, scaled.ascent())));
            x += scaled.h_advance(id);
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
                    let a = (coverage.clamp(0.0, 1.0) * 255.0).round() as u8;
                    p.copy_from_slice(&[color[0], color[1], color[2], p[3].max(a)]);
                }
            });
        }
        img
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
    /// At its own size.
    pub fn at(image: Image, at: [f32; 2]) -> Placed {
        let size = [image.width as f32, image.height as f32];
        Placed { image, at, size }
    }
}

#[cfg(test)]
mod tests {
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
    fn decodes_png() {
        let img = Image::from_png(&tiny_png()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.rgba, [255, 0, 0, 255, 0, 0, 255, 128]);
        assert!(Image::from_png(b"not a picture").is_err());
    }
}
