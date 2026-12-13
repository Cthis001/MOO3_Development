//! Lays a screen layout from the original out as pictures and text.

use moo3_data::layout::{Layout, Node, Value};

use crate::image::{Image, Placed};

/// Hooks that draw a picture over their whole rect.
const PICTURE_HOOKS: &[&str] = &[
    "SMSTTILE", "BKNDTILE", "BINFODSP", "BMPDISP", "TRISTILE", "ANIMBMP",
];
/// Hooks that draw a line of text.
const TEXT_HOOKS: &[&str] = &["SRTEXT", "SRTXTEDT"];

fn picture_name(hook: &Node) -> Option<&str> {
    hook.values.iter().find_map(|v| match v {
        Value::Str(s) if !s.is_empty() => Some(s.as_str()),
        Value::Strs(list) => list.first().map(String::as_str),
        _ => None,
    })
}

fn text(hook: &Node) -> Option<&str> {
    hook.values.iter().find_map(|v| match v {
        Value::WStr(s) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    })
}

/// Where to get pictures and text images from.
pub trait Painter {
    fn picture(&mut self, name: &str) -> Option<Image>;
    /// A line of text no taller than `height` pixels.
    fn text(&mut self, words: &str, height: f32) -> Option<Image>;
}

fn place(
    layout: &Layout,
    rect: &Node,
    origin: [f32; 2],
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let pos = rect.position().unwrap_or_default();
    let at = [origin[0] + pos[0], origin[1] + pos[1]];
    let size = rect.size().unwrap_or_default();
    for hook in layout.hooks(rect) {
        let class = hook.class.text();
        if PICTURE_HOOKS.contains(&class.as_str()) {
            let pic = picture_name(hook).and_then(|n| paint.picture(n));
            if let Some(image) = pic {
                let size = if size[0] > 0.0 && size[1] > 0.0 {
                    size
                } else {
                    [image.width as f32, image.height as f32]
                };
                out.push(Placed { image, at, size });
            }
        } else if TEXT_HOOKS.contains(&class.as_str()) {
            let height = size[1].clamp(8.0, 18.0);
            if let Some(image) = text(hook).and_then(|t| paint.text(t, height)) {
                // Centred in its rect, as the original's buttons are.
                let x = at[0] + ((size[0] - image.width as f32) / 2.0).max(0.0);
                let y = at[1] + ((size[1] - image.height as f32) / 2.0).max(0.0);
                out.push(Placed::at(image, [x, y]));
            }
        }
    }
    for child in layout.children(rect) {
        place(layout, child, at, paint, out);
    }
}

/// Every picture and text of a layout, in drawing order, with its top-left
/// rect at `origin`.
pub fn lay_out(layout: &Layout, origin: [f32; 2], paint: &mut dyn Painter) -> Vec<Placed> {
    let mut out = Vec::new();
    for root in layout.roots() {
        place(layout, root, origin, paint, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_data::layout::{Kind, Tag};

    fn tag(s: &str) -> Tag {
        let mut b = [b' '; 8];
        b[8 - s.len()..].copy_from_slice(s.as_bytes());
        Tag(b)
    }

    fn rect(id: u32, links: [u32; 5], pos: [f32; 2], size: [f32; 2]) -> Node {
        let mut values: Vec<Value> = links.iter().map(|&l| Value::U32(l)).collect();
        for v in [1.0, 1.0, 1.0, pos[0], pos[1], 0.0] {
            values.push(Value::U32(f32::to_bits(v)));
        }
        values.extend([Value::U16(0), Value::U16(0), Value::U16(0)]);
        for v in [0.0, 0.0, 0.0, size[0], size[1], 0.0] {
            values.push(Value::U32(f32::to_bits(v)));
        }
        Node {
            id,
            class: tag("EUINRECT"),
            name: tag(""),
            kind: Kind::Rect,
            values,
        }
    }

    fn hook(id: u32, owner: u32, next: u32, class: &str, v: Value) -> Node {
        Node {
            id,
            class: tag(class),
            name: tag(""),
            kind: Kind::Hook,
            values: vec![Value::U32(owner), Value::U32(0), Value::U32(next), v],
        }
    }

    struct Fake;

    impl Painter for Fake {
        fn picture(&mut self, name: &str) -> Option<Image> {
            (name == "frame").then(|| Image::new(4, 4))
        }

        fn text(&mut self, words: &str, height: f32) -> Option<Image> {
            Some(Image::new(words.len() as u32 * 5, height as u32))
        }
    }

    #[test]
    fn places_pictures_and_text_relative_to_parents() {
        let layout = Layout {
            name: "Panel".into(),
            flags: 0,
            nodes: vec![
                rect(1, [2, 0, 0, 0, 10], [100.0, 50.0], [200.0, 80.0]),
                hook(10, 1, 0, "SMSTTILE", Value::Str("frame".into())),
                rect(2, [0, 1, 0, 0, 20], [20.0, 30.0], [60.0, 16.0]),
                hook(20, 2, 0, "SRTEXT", Value::WStr("OK".into())),
            ],
        };
        let placed = lay_out(&layout, [0.0, 0.0], &mut Fake);
        assert_eq!(placed.len(), 2);
        // The frame is stretched over its rect.
        assert_eq!(
            (placed[0].at, placed[0].size),
            ([100.0, 50.0], [200.0, 80.0])
        );
        // The text is centred in the child rect, which sits inside its parent.
        assert_eq!(placed[1].size, [10.0, 16.0]);
        assert_eq!(placed[1].at, [120.0 + 25.0, 80.0]);
    }
}
