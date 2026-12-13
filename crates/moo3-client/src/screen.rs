//! Lays a screen layout from the original out as pictures and text.

use moo3_data::layout::{Layout, Node, Value};

use crate::image::{Image, Placed};

/// Hooks that draw a picture: stretched over the rect.
const STRETCHED: &[&str] = &["SMSTTILE", "BKNDTILE", "BMPDISP", "TRISTILE", "ANIMBMP"];
/// Hooks that draw a picture at its own size, at the rect's corner.
const ICONS: &[&str] = &["BINFODSP"];
/// Hooks that draw text.
const TEXT_HOOKS: &[&str] = &["SRTEXT", "SRTXTEDT"];

fn picture_name(hook: &Node) -> Option<&str> {
    hook.values.iter().find_map(|v| match v {
        Value::Str(s) if !s.is_empty() => Some(s.as_str()),
        Value::Strs(list) => list.first().map(String::as_str),
        _ => None,
    })
}

/// Horizontal placement of a text in its rect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// How a text hook asks to be drawn (`SRTEXT` fields 3 to 11: words,
/// string-table key, point size, two `u16` (the second's low bits are the
/// alignment), font number, scale, left and right inset).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub words: String,
    /// Key into the screen's string table, when the text has one.
    pub key: Option<String>,
    pub size: f32,
    /// 1-based index into `fonts.txt`'s font names.
    pub font: u8,
    pub align: Align,
    pub inset: f32,
}

impl TextStyle {
    pub fn of(hook: &Node) -> Option<TextStyle> {
        let v = &hook.values;
        let words = v.get(3)?.as_str()?.to_owned();
        let key = match v.get(4)? {
            Value::Tag(t)
                if t.0
                    .iter()
                    .all(|b| b.is_ascii_graphic() || *b == b' ' || *b == 0) =>
            {
                Some(t.text()).filter(|k| !k.is_empty())
            }
            _ => None,
        };
        let size = v.get(5)?.as_f32()?;
        let flags = match v.get(7)? {
            Value::U16(f) => *f,
            _ => 0,
        };
        let font = match v.get(8)? {
            Value::U8(f) => *f,
            _ => 1,
        };
        let inset = match v.get(10) {
            Some(Value::U8(i)) => f32::from(*i),
            _ => 0.0,
        };
        let align = match flags & 7 {
            4 => Align::Left,
            1 => Align::Right,
            _ => Align::Centre,
        };
        Some(TextStyle {
            words,
            key,
            size,
            font,
            align,
            inset,
        })
    }
}

/// Where to get pictures, text images and translated words from.
pub trait Painter {
    fn picture(&mut self, name: &str) -> Option<Image>;
    /// One line of text in the style's font and size.
    fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image>;
    /// How many window pixels one layout pixel takes: text is drawn that
    /// much larger so it stays sharp once the screen is scaled.
    fn scale(&self) -> f32 {
        1.0
    }
    /// The words for a string-table key.
    fn words(&mut self, _key: &str) -> Option<String> {
        None
    }
}

/// What to change when laying a layout out: rects to leave out (with
/// everything inside them; `name#n` for the n-th of several alike, or
/// `name@x,y` for the one of that name at that place in its parent), texts
/// to put in rects (by rect name, or `name@x,y`; a rect's second text hook
/// goes by `name#2`, and so on), and numbers for texts
/// with a `%value%` in them (by the whole text).
#[derive(Debug, Clone, Default)]
pub struct View {
    pub hide: Vec<String>,
    pub texts: std::collections::BTreeMap<String, String>,
    pub values: std::collections::BTreeMap<String, String>,
}

/// Texts the layouts carry where the game puts its own words at run time.
const PLACEHOLDERS: &[&str] = &["#~ERROR~#", "No text set"];

/// What a text hook shows: every `%name%` filled from the view (a dash
/// when the view has no number for that text), placeholders (and
/// `[bracketed]` ones) left out.
pub fn fill(words: &str, view: &View) -> String {
    let w = words.trim();
    if PLACEHOLDERS.contains(&w) || (w.starts_with('[') && w.ends_with(']')) {
        return String::new();
    }
    let value = view.values.get(words).map_or("-", String::as_str);
    let mut out = String::new();
    let mut rest = words;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 && after[..end].chars().all(|c| c.is_ascii_alphanumeric()) => {
                out.push_str(&rest[..start]);
                out.push_str(value);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn place_text(
    at: [f32; 2],
    size: [f32; 2],
    words: &str,
    style: &TextStyle,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    // "/p" breaks a line.
    let k = paint.scale();
    let lines: Vec<Image> = words
        .split("/p")
        .filter_map(|l| paint.text(l.trim(), style))
        .collect();
    let total: f32 = lines.iter().map(|i| i.height as f32 / k).sum();
    let mut y = at[1] + ((size[1] - total) / 2.0).max(0.0);
    for image in lines {
        let w = image.width as f32 / k;
        let h = image.height as f32 / k;
        let x = match style.align {
            Align::Left => at[0] + style.inset,
            Align::Right => at[0] + size[0] - w - style.inset,
            Align::Centre => at[0] + ((size[0] - w) / 2.0).max(0.0),
        };
        out.push(Placed {
            image,
            at: [x, y],
            size: [w, h],
        });
        y += h;
    }
}

/// Whether the view leaves a rect out: by its name, or as `name#n` for
/// the n-th rect of that name in the layout (counting from 1), for
/// layouts that name several rects alike.
fn hidden(layout: &Layout, rect: &Node, name: &str, view: &View) -> bool {
    if name.is_empty() || view.hide.is_empty() {
        return false;
    }
    if view.hide.iter().any(|h| h == name) {
        return true;
    }
    if let Some([x, y]) = rect.position() {
        if view.hide.contains(&format!("{name}@{x},{y}")) {
            return true;
        }
    }
    let prefix = format!("{name}#");
    if !view.hide.iter().any(|h| h.starts_with(&prefix)) {
        return false;
    }
    let n = layout
        .nodes
        .iter()
        .filter(|x| x.kind == moo3_data::layout::Kind::Rect && x.name == rect.name)
        .position(|x| x.id == rect.id)
        .map_or(0, |i| i + 1);
    view.hide.contains(&format!("{prefix}{n}"))
}

fn place(
    layout: &Layout,
    rect: &Node,
    origin: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let name = rect.name.text();
    if hidden(layout, rect, &name, view) {
        return;
    }
    let pos = rect.position().unwrap_or_default();
    let at = [origin[0] + pos[0], origin[1] + pos[1]];
    let size = rect.size().unwrap_or_default();
    let mut texts = 0;
    for hook in layout.hooks(rect) {
        let class = hook.class.text();
        let class = class.as_str();
        if STRETCHED.contains(&class) || ICONS.contains(&class) {
            let Some(image) = picture_name(hook).and_then(|n| paint.picture(n)) else {
                continue;
            };
            if size[0] <= 0.0 || size[1] <= 0.0 || ICONS.contains(&class) {
                out.push(Placed::at(image, at));
            } else if class == "SMSTTILE" {
                out.extend(Placed::nine_slice(&image, at, size));
            } else {
                out.push(Placed { image, at, size });
            }
        } else if TEXT_HOOKS.contains(&class) {
            let Some(style) = TextStyle::of(hook) else {
                continue;
            };
            texts += 1;
            let suffix = if texts == 1 {
                String::new()
            } else {
                format!("#{texts}")
            };
            // A rect named like others is told apart by its place.
            let placed = format!("{name}@{},{}{suffix}", pos[0], pos[1]);
            let text = view
                .texts
                .get(&placed)
                .or_else(|| view.texts.get(&format!("{name}{suffix}")));
            let words = match text {
                Some(w) => w.clone(),
                None => fill(
                    &style
                        .key
                        .as_deref()
                        .and_then(|k| paint.words(k))
                        .unwrap_or_else(|| style.words.clone()),
                    view,
                ),
            };
            if !words.is_empty() {
                place_text(at, size, &words, &style, paint, out);
            }
        }
    }
    for child in layout.children(rect) {
        place(layout, child, at, view, paint, out);
    }
}

/// A rect of a laid-out layout, where it ended up.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub name: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    /// The layout a click opens (`SMRTAPTR`).
    pub opens: Option<String>,
    /// Whether a click does something (a callback, button or link hook).
    pub clickable: bool,
    /// The words on it: its own first text, or else its first child's.
    pub label: String,
}

impl Area {
    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.at[0]
            && p[1] >= self.at[1]
            && p[0] < self.at[0] + self.size[0]
            && p[1] < self.at[1] + self.size[1]
    }
}

/// Hooks that make a rect react to clicks.
const CLICKABLE: &[&str] = &["SMRTAPTR", "CALBKATO", "CALBKI32", "SMVALBTN", "TMADJBTN"];

fn collect(layout: &Layout, rect: &Node, origin: [f32; 2], view: &View, out: &mut Vec<Area>) {
    let name = rect.name.text();
    if hidden(layout, rect, &name, view) {
        return;
    }
    let pos = rect.position().unwrap_or_default();
    let at = [origin[0] + pos[0], origin[1] + pos[1]];
    let mut area = Area {
        name,
        at,
        size: rect.size().unwrap_or_default(),
        opens: None,
        clickable: false,
        label: label(layout, rect),
    };
    for hook in layout.hooks(rect) {
        let class = hook.class.text();
        if class == "SMRTAPTR" {
            area.opens = picture_name(hook).map(str::to_owned);
        }
        area.clickable |= CLICKABLE.contains(&class.as_str());
    }
    out.push(area);
    for child in layout.children(rect) {
        collect(layout, child, at, view, out);
    }
}

fn first_text(layout: &Layout, rect: &Node) -> Option<String> {
    layout
        .hooks(rect)
        .iter()
        .filter(|h| TEXT_HOOKS.contains(&h.class.text().as_str()))
        .find_map(|h| TextStyle::of(h).map(|s| s.words))
        .filter(|w| !w.is_empty())
}

fn label(layout: &Layout, rect: &Node) -> String {
    first_text(layout, rect)
        .or_else(|| {
            layout
                .children(rect)
                .iter()
                .find_map(|c| first_text(layout, c))
        })
        .unwrap_or_default()
}

/// Every rect of a layout, in drawing order, with its top-left rect at
/// `origin`.
pub fn areas(layout: &Layout, origin: [f32; 2], view: &View) -> Vec<Area> {
    let mut out = Vec::new();
    for root in layout.roots() {
        collect(layout, root, origin, view, &mut out);
    }
    out
}

/// The clickable rect on top at `p`.
pub fn hit(areas: &[Area], p: [f32; 2]) -> Option<&Area> {
    areas.iter().rev().find(|a| a.clickable && a.contains(p))
}

/// Moves and scales laid-out pictures: `scale` times bigger, from `origin`.
pub fn transform(placed: &mut [Placed], scale: f32, origin: [f32; 2]) {
    for p in placed {
        p.at = [origin[0] + p.at[0] * scale, origin[1] + p.at[1] * scale];
        p.size = [p.size[0] * scale, p.size[1] * scale];
    }
}

/// Every picture and text of a layout, in drawing order, with its top-left
/// rect at `origin`.
pub fn lay_out(
    layout: &Layout,
    origin: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    for root in layout.roots() {
        place(layout, root, origin, view, paint, &mut out);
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

    fn text_hook(id: u32, owner: u32, words: &str, flags: u16, inset: u8) -> Node {
        Node {
            id,
            class: tag("SRTEXT"),
            name: tag(""),
            kind: Kind::Hook,
            values: vec![
                Value::U32(owner),
                Value::U32(0),
                Value::U32(0),
                Value::WStr(words.into()),
                Value::Tag(Tag([0xff; 8])),
                Value::U32(f32::to_bits(16.0)),
                Value::U16(0),
                Value::U16(flags),
                Value::U8(2),
                Value::U32(f32::to_bits(1.0)),
                Value::U8(inset),
                Value::U8(0),
            ],
        }
    }

    struct Fake;

    impl Painter for Fake {
        fn picture(&mut self, name: &str) -> Option<Image> {
            (name == "frame").then(|| Image::new(4, 4))
        }

        fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image> {
            Some(Image::new(line.len() as u32 * 5, style.size as u32))
        }
    }

    fn panel(words: &str, flags: u16) -> Layout {
        let mut child = rect(2, [0, 1, 0, 0, 20], [20.0, 30.0], [60.0, 40.0]);
        child.name = tag("Label");
        Layout {
            name: "Panel".into(),
            flags: 0,
            nodes: vec![
                rect(1, [2, 0, 0, 0, 10], [100.0, 50.0], [200.0, 80.0]),
                hook(10, 1, 0, "BINFODSP", Value::Str("frame".into())),
                child,
                text_hook(20, 2, words, flags, 3),
            ],
        }
    }

    #[test]
    fn places_pictures_and_text_relative_to_parents() {
        let placed = lay_out(&panel("OK", 0xa2), [0.0, 0.0], &View::default(), &mut Fake);
        assert_eq!(placed.len(), 2);
        // An icon picture keeps its own size at the rect's corner.
        assert_eq!((placed[0].at, placed[0].size), ([100.0, 50.0], [4.0, 4.0]));
        // Centred text in the child rect, which sits inside its parent.
        assert_eq!(placed[1].size, [10.0, 16.0]);
        assert_eq!(placed[1].at, [120.0 + 25.0, 80.0 + 12.0]);
    }

    #[test]
    fn left_text_breaks_lines_and_takes_its_inset() {
        let placed = lay_out(
            &panel("AB/pCDE", 0xa4),
            [0.0, 0.0],
            &View::default(),
            &mut Fake,
        );
        assert_eq!(placed.len(), 3);
        assert_eq!(placed[1].at, [123.0, 84.0]);
        assert_eq!(placed[2].at, [123.0, 100.0]);
        assert_eq!(placed[2].size, [15.0, 16.0]);
    }

    #[test]
    fn areas_know_where_they_are_and_what_they_open() {
        let mut layout = panel("OK", 0xa2);
        layout.nodes.push(Node {
            id: 30,
            class: tag("SMRTAPTR"),
            name: tag(""),
            kind: Kind::Hook,
            values: vec![
                Value::U32(2),
                Value::U32(20),
                Value::U32(0),
                Value::Str("Other".into()),
            ],
        });
        layout.nodes[3].values[2] = Value::U32(30);
        let areas = areas(&layout, [0.0, 0.0], &View::default());
        assert_eq!(areas.len(), 2);
        assert_eq!((areas[1].at, areas[1].size), ([120.0, 80.0], [60.0, 40.0]));
        assert_eq!(areas[1].opens.as_deref(), Some("Other"));
        // The child's text labels it, and its parent through it.
        assert_eq!(areas[1].label, "OK");
        assert_eq!(areas[0].label, "OK");
        assert_eq!(
            hit(&areas, [130.0, 90.0]).map(|a| a.name.as_str()),
            Some("Label")
        );
        assert!(hit(&areas, [110.0, 60.0]).is_none());
    }

    #[test]
    fn values_fill_templates_and_placeholders_go() {
        let mut view = View::default();
        assert_eq!(fill("#~ERROR~#", &view), "");
        assert_eq!(fill("TOTAL: %value% AU", &view), "TOTAL: - AU");
        view.values.insert("TOTAL: %value% AU".into(), "12".into());
        assert_eq!(fill("TOTAL: %value% AU", &view), "TOTAL: 12 AU");
        assert_eq!(fill("CLOSE", &view), "CLOSE");
        assert_eq!(fill(" [number] ", &view), "");
        assert_eq!(fill("Ours: %numShips% of 5%", &view), "Ours: - of 5%");
        assert_eq!(fill("100% sure", &view), "100% sure");
    }

    #[test]
    fn a_rects_second_text_goes_by_its_number() {
        let mut layout = panel("first", 0xa2);
        let mut second = text_hook(21, 2, "second", 0xa2, 3);
        second.values[2] = Value::U32(0);
        if let Some(Value::U32(next)) = layout.nodes[3].values.get_mut(2) {
            *next = 21;
        }
        layout.nodes.push(second);
        let widths = |view: &View| {
            lay_out(&layout, [0.0, 0.0], view, &mut Fake)
                .iter()
                .skip(1)
                .map(|p| p.size[0])
                .collect::<Vec<_>>()
        };
        let mut view = View::default();
        assert_eq!(widths(&view), [25.0, 30.0]);
        // A text keyed by the rect's place wins over its name.
        view.texts.insert("Label@20,30".into(), "abc".into());
        view.texts.insert("Label".into(), "abcdefgh".into());
        assert_eq!(widths(&view), [15.0, 30.0]);
        view.texts.clear();
        view.texts.insert("Label#2".into(), String::new());
        assert_eq!(widths(&view), [25.0]);
        view.texts.insert("Label".into(), "ab".into());
        assert_eq!(widths(&view), [10.0]);
    }

    #[test]
    fn a_view_hides_one_of_several_rects_alike() {
        let mut layout = panel("OK", 0xa2);
        let mut twin = rect(3, [0, 1, 0, 0, 0], [0.0, 0.0], [10.0, 10.0]);
        twin.name = tag("Label");
        // The twin follows the first Label among the panel's children.
        layout.nodes[2].values[3] = Value::U32(3);
        layout.nodes.push(twin);
        let rects = |view: &View| areas(&layout, [0.0, 0.0], view).len();
        let mut view = View::default();
        assert_eq!(rects(&view), 3);
        view.hide.push("Label#2".into());
        assert_eq!(rects(&view), 2);
        view.hide.push("Label#1".into());
        assert_eq!(rects(&view), 1);
        let mut view = View::default();
        view.hide.push("Label@0,0".into());
        assert_eq!(rects(&view), 2);
    }

    #[test]
    fn a_view_hides_rects_and_fills_texts() {
        let mut view = View::default();
        view.texts.insert("Label".into(), "1234".into());
        let placed = lay_out(&panel("OK", 0xa2), [0.0, 0.0], &view, &mut Fake);
        assert_eq!(placed[1].size, [20.0, 16.0]);
        view.hide.push("Label".into());
        assert_eq!(
            lay_out(&panel("OK", 0xa2), [0.0, 0.0], &view, &mut Fake).len(),
            1
        );
    }
}
