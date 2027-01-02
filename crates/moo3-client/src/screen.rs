//! Lays a screen layout from the original out as pictures and text.

use moo3_data::layout::{Layout, Node, Value};

use crate::image::{Image, Placed};
use crate::scroll_bar::{self, Bar, Fit};
use crate::setup::{CARET, MARK_FROM, MARK_TO};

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

/// Whether a button is smart-stretched over its rect (`0x734460`,
/// `0x733b80`, which draws them all): bits 4 and 8 of its kind, its first
/// byte. Its ends keep their size and only the middle stretches, as the
/// top bar's treasury piece and the NEW DESIGN tab's slants show. Nearly
/// every plain button and tab has one; of the value buttons (`SMVALBTN`)
/// only kinds 5 (the senate election's ABSTAIN) and 9 (the planets
/// screen's order buttons) do.
fn fills_rect(hook: &Node) -> bool {
    let kind = hook.values.iter().find_map(|v| match v {
        Value::U8(k) => Some(*k),
        _ => None,
    });
    kind.is_some_and(|k| k & 0xc != 0)
}

/// How opaque a stretched tile is drawn: the last field of an `SMSTTILE`
/// or `TRISTILE` (`iiisiii`: ids, picture, mode, scale, opacity). The
/// SitRep's report backing and header tab (`ReprtBkg`, `Tab`) are 0.25,
/// which is why the original's SitRep shows the map through a dark blue;
/// seven `c4…` backings are 0.5. Nearly all are 1; 0 (scroll thumbs and
/// tracks, which the original draws) reads as unset, so as opaque.
fn tile_opacity(class: &str, hook: &Node) -> Option<f32> {
    if class != "SMSTTILE" && class != "TRISTILE" {
        return None;
    }
    let a = hook.values.last()?.as_f32()?;
    (a > 0.0 && a < 1.0).then_some(a)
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
/// alignment), font number, scale, and the offsets across and down.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub words: String,
    /// Key into the screen's string table, when the text has one.
    pub key: Option<String>,
    pub size: f32,
    /// 1-based index into `fonts.txt`'s font names.
    pub font: u8,
    pub align: Align,
    /// Up and down in the rect: flag `0x80` top, `0x100` bottom, else the
    /// middle. Only used where two texts share a rect, to sit one above the
    /// other; a rect's only text is centred, which matches the screens.
    pub valign: Align,
    /// Flags `0x200` and `0x10`: lines longer than the rect break between words, when
    /// the rect has room for two lines and its text to itself.
    pub wrap: bool,
    /// Flag `0x200`, the original's own: break whatever the rect's height,
    /// and draw every line, past the bottom if need be.
    pub breaks: bool,
    /// Flag `0x400`: one line, its "/p" dropped (the original's
    /// FOREIGN OFFICE title, whose words carry a "/p", shows on one line).
    pub one_line: bool,
    /// Field 10, a signed byte the original (`0x72d240`) adds to the
    /// text's x whatever its alignment: the main menu's centred labels
    /// use it to clear their arrows.
    pub inset: f32,
    /// Field 11, the same down the rect (`+0x99`).
    pub drop: f32,
    /// The colour, where it is not the screens' light text: the dark
    /// words typed into a white text box.
    pub colour: Option<[u8; 3]>,
}

/// A 15-bit RGB colour (five bits a channel, red highest) as 8 bits a
/// channel.
pub fn colour_15(c: u16) -> [u8; 3] {
    let five = |shift: u16| {
        let v = (c >> shift) & 31;
        ((u32::from(v) * 255 + 15) / 31) as u8
    };
    [five(10), five(5), five(0)]
}

/// The colour of words typed into a text box (`SRTXTEDT`): the boxes are
/// white, and their colour field is 0.
pub const TYPED_TEXT: [u8; 3] = [12, 14, 24];

/// The heading of a star's panel. Its rect is half as high as its
/// picture, and the original shows the picture's black top half there.
const STAR_HEADING: &str = "b14i_50trans_1pb";

/// The colour of a rule the player breaks.
pub const BROKEN_RULE: [u8; 3] = [255, 0, 0];

/// A hook's key into the string tables, when it holds one.
fn string_key(v: &Value) -> Option<String> {
    let Value::Tag(t) = v else { return None };
    let plain = |b: &u8| b.is_ascii_graphic() || *b == b' ' || *b == 0;
    (t.0.iter().all(plain))
        .then(|| t.text())
        .filter(|k| !k.is_empty())
}

impl TextStyle {
    pub fn of(hook: &Node) -> Option<TextStyle> {
        let v = &hook.values;
        let words = v.get(3)?.as_str()?.to_owned();
        let key = string_key(v.get(4)?);
        let size = v.get(5)?.as_f32()?;
        // Field 6 is the text's colour, 15-bit RGB (`0x7fff` white, 0
        // black). The original draws the words in it: on the Technology
        // screen every word it shows black (UPCOMING POSSIBILITIES, the
        // school names, the TECHNOLOGY title) has 0 and every white one
        // (SCHOOL, CURRENT RESEARCH) `0x7fff` (plan 7.14, A2).
        let colour = match v.get(6) {
            Some(Value::U16(c)) => Some(colour_15(*c)),
            _ => None,
        };
        let flags = match v.get(7)? {
            Value::U16(f) => *f,
            _ => 0,
        };
        let font = match v.get(8)? {
            Value::U8(f) => *f,
            _ => 1,
        };
        let signed = |i: usize| match v.get(i) {
            Some(Value::U8(b)) => f32::from(i8::from_le_bytes([*b])),
            _ => 0.0,
        };
        let inset = signed(10);
        let drop = signed(11);
        // Tested in the order 4, 1, 2 by `0x72d240`; with none (the edit
        // boxes, `SRTXTEDT`, such as the empire name), the left.
        let align = if flags & 4 != 0 {
            Align::Left
        } else if flags & 1 != 0 {
            Align::Right
        } else if flags & 2 != 0 {
            Align::Centre
        } else {
            Align::Left
        };
        // Tested in this order by `0x72d240`; with none, the top.
        let valign = if flags & 0x80 != 0 {
            Align::Left
        } else if flags & 0x40 != 0 {
            Align::Centre
        } else if flags & 0x100 != 0 {
            Align::Right
        } else {
            Align::Left
        };
        Some(TextStyle {
            words,
            key,
            size,
            font,
            align,
            valign,
            // The original breaks lines on `0x200` (`0x72d240`); `0x10`
            // marks most longer sentences, and the port breaks those too.
            wrap: flags & 0x210 != 0,
            breaks: flags & 0x200 != 0,
            one_line: flags & 0x400 != 0,
            inset,
            drop,
            colour,
        })
    }
}

/// A text hook's opacity, field 9 (`+0x94`): the original draws the
/// words with it (`0x72db40`), and flag `0x1000` makes it pulse. Nearly
/// every text has 1; "Resolving Remaining Space Combats" (the combat
/// scheduler's `waiting` panel) has 0.65, where its pulse begins.
pub fn text_opacity(hook: &Node) -> f32 {
    hook.values
        .get(9)
        .and_then(Value::as_f32)
        .filter(|a| (0.0..1.0).contains(a) && *a > 0.0)
        .unwrap_or(1.0)
}

/// The most a pulsing text shows: all of it where the hook has the pulse's
/// flag, as its opacity is then only where the pulse begins.
fn pulse_opacity(hook: &Node) -> f32 {
    match hook.values.get(7) {
        Some(Value::U16(flags)) if flags & 0x1000 != 0 => 1.0,
        _ => text_opacity(hook),
    }
}

/// Whether the original draws a text's words twice, first a dark copy behind
/// them (flag `0x800`, `0x72dc40`): the bottom tabs, the top bar and the main
/// menu.
fn has_shadow(hook: &Node) -> bool {
    matches!(hook.values.get(7), Some(Value::U16(flags)) if flags & 0x800 != 0)
}

/// The dark copy of a line of words: black, half as solid (`0x93a6c8`), a
/// pixel right and down.
fn shadow(words: &Placed) -> Placed {
    let mut dark = words.clone();
    for pixel in dark.image.rgba.chunks_exact_mut(4) {
        pixel[..3].fill(0);
    }
    dark.fade(0.5);
    dark.at = dark.at.map(|v| v + 1.0);
    dark
}

/// Where to get pictures, text images and translated words from.
pub trait Painter {
    fn picture(&mut self, name: &str) -> Option<Image>;
    /// One line of text in the style's font and size.
    fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image>;
    /// How wide the original takes a line to be when it breaks a text, in
    /// layout pixels, whatever the window's size.
    fn measure(&mut self, line: &str, style: &TextStyle) -> Option<f32> {
        let k = self.scale();
        self.text(line, style).map(|i| i.width as f32 / k)
    }
    /// How much lower than its picture's own top the original sets a line,
    /// in layout pixels: the letters stand a point size under the line's
    /// top (`0x72d240`), whatever the font. GAME OPTIONS' value boxes put
    /// "Off" 3 pixels lower than the port did.
    fn sink(&mut self, _style: &TextStyle) -> f32 {
        0.0
    }
    /// How far apart the original sets a text's lines, in layout pixels,
    /// where that is not the drawn line's own height.
    fn line_step(&mut self, _style: &TextStyle) -> Option<f32> {
        None
    }
    /// How high a line of text is in layout pixels, whatever its letters:
    /// its picture may be a row higher for a tail. `None` where the picture
    /// is as high as the line.
    fn line_high(&mut self, _style: &TextStyle) -> Option<f32> {
        None
    }
    /// How many window pixels one layout pixel takes: text is drawn that
    /// much larger so it stays sharp once the screen is scaled.
    fn scale(&self) -> f32 {
        1.0
    }
    /// A 3D model (a `.vsx` file and an object in it) as the hook shows
    /// it, in a rect of `size` layout pixels.
    fn model(
        &mut self,
        _file: &str,
        _object: &str,
        _display: &crate::model::Display,
        _size: [f32; 2],
    ) -> Option<Image> {
        None
    }
    /// An orbital station (a `.QSM` file), in a rect of `size` layout
    /// pixels.
    fn station(&mut self, _file: &str, _size: [f32; 2]) -> Option<Image> {
        None
    }
    /// Fades words of `opacity` that pulse, `lit` (0 to 1) for now.
    fn pulse(&mut self, words: &mut Image, opacity: f32, lit: f32) {
        words.fade(opacity * lit);
    }
    /// The words for a string-table key.
    fn words(&mut self, _key: &str) -> Option<String> {
        None
    }
}

/// The end of an orbital station's model file.
const STATION: &str = ".QSM";

/// What to change when laying a layout out: rects to leave out (with
/// everything inside them; `name#n` for the n-th of several alike, or
/// `name@x,y` for the one of that name at that place in its parent), texts
/// to put in rects (by rect name, `name@x,y` or `parent/name@x,y`; a
/// rect's second text hook
/// goes by `name#2`, and so on), numbers for texts
/// with a `%value%` in them (by the whole text), rects to move (by
/// name or `name@x,y`, with everything inside them), as a slider's thumb
/// moves, the
/// picture a rect's `BINFODSP` shows when the game sets it at run time,
/// and the chosen button of a radio group (by the group rect's name or
/// `name@x,y`, counting its buttons from 0 in name order), and rects whose only text
/// goes at the top.
#[derive(Debug, Clone, Default)]
pub struct View {
    pub hide: Vec<String>,
    /// Rects of [`View::hide`] whose picture the screen draws itself: they
    /// keep their help.
    pub drawn: Vec<String>,
    /// Rects the game has a still picture of in place: nothing in them has
    /// help.
    pub stills: Vec<String>,
    pub texts: std::collections::BTreeMap<String, String>,
    pub values: std::collections::BTreeMap<String, String>,
    pub shift: std::collections::BTreeMap<String, [f32; 2]>,
    pub pictures: std::collections::BTreeMap<String, String>,
    /// Rects (by name) whose stretched tile (`SMSTTILE`) the game changes
    /// at run time.
    pub tiles: std::collections::BTreeMap<String, String>,
    pub radio: std::collections::BTreeMap<String, usize>,
    /// Rects (by name, or `name@x,y`) whose only text sits at the top,
    /// where the game draws a title over a panel.
    pub top: Vec<String>,
    /// Rects (by name) whose words are dark: titles on white bars.
    pub dark: Vec<String>,
    /// Texts, by their rect's name (`name#2` for its second), whose words
    /// are red: rules the player breaks.
    pub red: Vec<String>,
    /// Rects (by name) whose words the game colours at run time: the
    /// main menu's buttons, dim until the pointer is on them.
    pub colours: std::collections::BTreeMap<String, [u8; 3]>,
    /// Rects (by name) drawn at another size: lists the game lengthens
    /// at run time.
    pub sizes: std::collections::BTreeMap<String, [f32; 2]>,
    /// Buttons (by name) drawn with their picture: which of its four
    /// stacked frames (up, lit, down, greyed). A picture named with `-m`
    /// is the picture without it, mirrored.
    pub buttons: std::collections::BTreeMap<String, u8>,
    /// Check boxes (`SMVALBTN` rects outside a radio group, by name or as
    /// `parent/name`): whether each is ticked.
    pub checks: std::collections::BTreeMap<String, bool>,
    /// The 3D model a `VOXLDISP` rect shows, by its name or its parent's:
    /// the `.vsx` file and the object. The layouts name stand-ins, so a
    /// rect without one here shows nothing.
    pub models: std::collections::BTreeMap<String, (String, String)>,
    /// How the game sets a `VOXLDISP` rect, by its name, to show its model:
    /// its spin, its angles and its scale. The rest is the layout's.
    pub poses: std::collections::BTreeMap<String, ([f32; 3], [f32; 3], f32)>,
    /// Scrolling lists, by the name their box's `SCRRHOOK` gives
    /// (`RDescLst`): where the box's scroll bar is. The list, a text or a
    /// stack of rows (`AUTOSTCK`), is cut at the box's edges
    /// ([`scrolled`]). A bar with nothing to scroll greys or goes by its
    /// layout.
    pub scroll: std::collections::BTreeMap<String, Bar>,
    /// Scroll bar thumbs, by the name their `SCRLTHMB` gives
    /// (`PFlagShk`), or `box/name` for one of several: where they start and
    /// how long they are, as parts of their track.
    pub thumbs: std::collections::BTreeMap<String, [f32; 2]>,
    /// Scroll bars, by the same names, with nothing to scroll: they show
    /// no thumb and their arrows are greyed.
    pub still: Vec<String>,
    /// Rects (by name) whose tiles stored at opacity 0 stay unseen: the
    /// game shows them at run time (the technology matrix's lit and
    /// ghosted boxes, `TechApp%d`, `GhostedR`). One tile of several goes by
    /// its own name too (`TechApp0/highlite`).
    pub unlit: Vec<String>,
    /// Rects, by name, whose words are cut at their right edge.
    pub clip: Vec<String>,
    /// Rects, by name, whose words may run past them up to the right edge
    /// of the rect around them: the original cuts no words (`0x778a80`),
    /// and the next column covers what runs into it.
    pub column: Vec<String>,
    /// Rects, by `name@x,y`, whose words are drawn smaller where they would run
    /// past the rect's foot, though the original breaks them and lets them.
    pub fitted: Vec<String>,
    /// Rects, by name, whose words the original draws at another size than
    /// the layout's points give here.
    pub points: std::collections::BTreeMap<String, f32>,
    /// Texts, by their rect's name (`name#2` for its second), drawn off
    /// their place by so much, where the original was measured to.
    pub nudge: std::collections::BTreeMap<String, [f32; 2]>,
    /// Rects, by name, whose words are drawn this opaque besides what the
    /// layout says ([`text_opacity`]): the treasury, pulsing in debt.
    pub dim: std::collections::BTreeMap<String, f32>,
    /// Colours the game gives a picture at run time (`+0x4c` of its hook),
    /// which leave only how bright it is
    /// ([`coloured`](crate::system_screen::coloured)): a rect's `BINFODSP`
    /// by the rect's name, `name@x,y` or `name#n` (the n-th rect of that
    /// name); that or a tile by `name/picture`.
    pub tints: std::collections::BTreeMap<String, [u8; 3]>,
    /// Buttons (by name) the game switches off without greying them: they
    /// look as they are, light under no pointer and take no press.
    pub idle: Vec<String>,
    /// The panel open from a tab (`SMRTAPTR`'s target): its tab is drawn
    /// pressed.
    pub open: Option<String>,
    /// Rects (by name) drawn after their sibling rects, over them, in this
    /// order: the original draws Start New Game's Chosen Race box over the options
    /// panel listed after it (plan 7.14, B4).
    pub raise: Vec<String>,
    /// How full the bars (`UISLDRBR`) of these rects are, and their
    /// colour.
    pub bars: std::collections::BTreeMap<String, (f32, [u8; 3])>,
    /// Rects (by name) whose run-time picture keeps its shape: its top
    /// rows (the value) left off, then scaled to fill the rect's height or
    /// width, whichever leaves none of the rect bare, and its middle cut
    /// out (Start New Game's race portrait, which the original shows
    /// zoomed in and without the 35-row grey name bar Race Picks writes
    /// the race's name on, plan 7.14, B4).
    pub cover: std::collections::BTreeMap<String, u32>,
    /// Words given at run time stay on one line at the layout's own size,
    /// as a ledger row's do, instead of wrapping and shrinking to fit.
    pub unwrapped: bool,
    /// The help the game gives a rect at run time (`SRMOVRTX`, its key at
    /// `+0x50`), by `name@x,y` or its name: a key of `wsHelpText.txt`.
    /// An empty one takes the layout's help off; a rect without the hook
    /// gets one.
    pub helps: std::collections::BTreeMap<String, String>,
    /// The same with words of their own (`+0x34`) in place of a key.
    pub help_words: std::collections::BTreeMap<String, String>,
    /// How opaque the game makes a rect's pictures (`BINFODSP`, `+0x40`)
    /// at run time, by its name or as `parent/name`: the highlight of a
    /// list's row, 0 unless it is picked.
    /// Or a tile changed at run time ([`View::tiles`]).
    pub fades: std::collections::BTreeMap<String, f32>,
    /// Scrolling stacks whose rows the game makes as tall as their words,
    /// (`0x426650`): each row is its first text's
    /// rect and what the others ask for ([`asked_height`]).
    pub flowed: Vec<String>,
}

/// A `BINFODSP`'s placement byte, its last (`+0x44`, read by
/// `0x7151c0`).
fn placement(hook: &Node) -> u8 {
    hook.values
        .iter()
        .rev()
        .find_map(|v| match v {
            Value::U8(b) => Some(*b),
            _ => None,
        })
        .unwrap_or(1)
}

/// A `BINFODSP` picture in its rect by its placement byte: 0 stretches it
/// over the rect; otherwise it keeps its own size, at the top left unless
/// bit 2 centres it, bit 4 puts it on the right edge or bit 8 on the
/// bottom.
fn icon(image: Image, at: [f32; 2], size: [f32; 2], mode: u8) -> Placed {
    if mode == 0 {
        return Placed { image, at, size };
    }
    let own = [image.width as f32, image.height as f32];
    let mut p = at;
    for i in 0..2 {
        let edge = if i == 0 { 4 } else { 8 };
        if mode & 2 != 0 {
            p[i] += (size[i] - own[i]) / 2.0;
        } else if mode & edge != 0 {
            p[i] += size[i] - own[i];
        }
    }
    Placed::at(image, p)
}

/// One of a button picture's four stacked frames, without its guide line.
pub(crate) fn frame(strip: &Image, i: u32) -> Image {
    let (x, h) = (guide(strip), strip.height / 4);
    strip.crop(x, i.min(3) * h, strip.width.saturating_sub(x), h)
}

/// 1 when a button picture's first column is the editor's guide line
/// (solid orange where each frame starts, solid near-black between), which
/// the original does not draw; else 0. Every button strip in the install
/// has one. The orange is not always the same: `but_action03_1pb` (REFRESH
/// SERVERS, the host's CREATE GAME) has 247,148,29 and the planet
/// screen's side buttons 255,153,102 where most have 255,102,51 or
/// 255,102,0.
pub(crate) fn guide(strip: &Image) -> u32 {
    let w = strip.width as usize;
    let guide = w > 1 && strip.rgba.chunks_exact(4).step_by(w).all(is_guide);
    u32::from(guide)
}

/// How tall a button picture's frames are: a quarter of it, or a fifth
/// where its guide line marks the first so (`but_acdn-lg2_2pb`, which has
/// a second pressed frame at its foot).
fn frame_height(strip: &Image) -> u32 {
    let fifth = strip.height / 5;
    let w = strip.width as usize;
    let first = strip.rgba.chunks_exact(4).step_by(w.max(1));
    let marked = first.take_while(|p| p[0] >= 240 && is_guide(p)).count();
    if guide(strip) == 1 && strip.height.is_multiple_of(5) && marked == fifth as usize {
        fifth
    } else {
        strip.height / 4
    }
}

/// Whether a pixel is of a guide line: opaque, and near-black or orange.
fn is_guide(p: &[u8]) -> bool {
    let dark = p[..3].iter().all(|&c| c < 40);
    let orange = p[0] >= 240 && p[1] < p[0] && p[2] <= 102;
    p[3] == 255 && (dark || orange)
}

/// A radio group's buttons (`SMVALBTN` rects) in name order.
pub fn radio_buttons<'a>(layout: &'a Layout, group: &Node) -> Vec<&'a Node> {
    let mut buttons: Vec<&Node> = layout
        .children(group)
        .into_iter()
        .filter(|c| layout.hooks(c).iter().any(|h| h.class.text() == "SMVALBTN"))
        .collect();
    buttons.sort_by_key(|b| b.name.text());
    buttons
}

/// A greyed button's words.
pub const GREYED_WORDS: [u8; 3] = [156, 154, 156];

/// Where a rect goes: its place in its parent, moved by the view.
fn place_of(rect: &Node, name: &str, origin: [f32; 2], view: &View) -> [f32; 2] {
    let pos = rect.position().unwrap_or_default();
    let d = view
        .shift
        .get(&format!("{name}@{},{}", pos[0], pos[1]))
        .or_else(|| view.shift.get(name))
        .copied()
        .unwrap_or_default();
    [origin[0] + pos[0] + d[0], origin[1] + pos[1] + d[1]]
}

/// Texts the layouts carry where the game puts its own words at run time.
const PLACEHOLDERS: &[&str] = &["#~ERROR~#", "No text set"];

/// What a text hook shows: every `%name%` filled from the view (a dash
/// when the view has no number for that text), placeholders (and
/// `[bracketed]` ones) left out.
pub fn fill(words: &str, view: &View) -> String {
    let w = words.trim();
    let bracketed =
        (w.starts_with('[') && w.ends_with(']')) || (w.starts_with("<<") && w.ends_with(">>"));
    if PLACEHOLDERS.contains(&w) || bracketed {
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

/// `text` in lines that `fits` takes, as the original breaks them
/// (`0x72c0f0`): after a space, which counts as part of the line, or a
/// hyphen, and inside a word only when the word alone is too long. Rects
/// without the original's own flag (`exact` off) break at spaces alone.
fn broken(text: &str, exact: bool, fits: &mut dyn FnMut(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    // A link's name (between two marks) is never broken.
    let mut link = false;
    let ends = |c: char| {
        link ^= c == LINK_END;
        c == ' ' || (exact && c == '-' && !link)
    };
    for piece in text.split_inclusive(ends) {
        let longer = format!("{line}{piece}");
        if fits(&longer) {
            line = longer;
            continue;
        }
        if !line.is_empty() {
            out.push(line.trim_end().to_owned());
        }
        line = piece.to_owned();
        while exact && !line.contains(LINK_END) && !fits(&line) {
            // As many letters as fit, one at least.
            let cuts: Vec<usize> = line.char_indices().map(|(i, _)| i).skip(1).collect();
            let word = line.trim_end();
            if fits(word) {
                break;
            }
            let Some(&first) = cuts.first() else {
                break;
            };
            let at = cuts.iter().rev().find(|&&i| fits(&line[..i]));
            let rest = line.split_off(*at.unwrap_or(&first));
            out.push(std::mem::replace(&mut line, rest));
        }
    }
    if !line.trim_end().is_empty() {
        out.push(line.trim_end().to_owned());
    }
    out
}

/// A text's lines, each drawn: broken at "/p", and between words where
/// the style wraps and the rect has room for two lines.
fn text_lines(
    size: [f32; 2],
    words: &str,
    style: &TextStyle,
    paint: &mut dyn Painter,
) -> Vec<Image> {
    let lines = broken_lines(size, words, style, paint);
    lines.into_iter().map(|(image, _)| image).collect()
}

/// The words of a text's lines in a rect of `size`.
pub fn lines_of(
    size: [f32; 2],
    words: &str,
    style: &TextStyle,
    paint: &mut dyn Painter,
) -> Vec<String> {
    let lines = broken_lines(size, words, style, paint);
    lines.into_iter().map(|(_, words)| words).collect()
}

/// What stands at both ends of a link's name in a text ([`linked`]), and
/// the blank inside one, where no line breaks. Neither is drawn.
const LINK_END: char = '\u{2060}';
const LINK_BLANK: char = '\u{a0}';

/// A link's name (`<H>#<Kind>id#Name<H>`), marked so that a text with it
/// is drawn as the original's text renderer (`0x72c0f0`) does: never
/// broken over two lines, and underlined.
pub fn linked(name: &str) -> String {
    let name = name.replace(' ', &LINK_BLANK.to_string());
    format!("{LINK_END}{name}{LINK_END}")
}

/// A line of a text drawn, without its links' marks.
fn draw_line(line: &str, style: &TextStyle, paint: &mut dyn Painter) -> Option<Image> {
    paint.text(&unmarked(line), style)
}

/// A line without its links' marks.
fn unmarked(line: &str) -> std::borrow::Cow<'_, str> {
    if line.contains([LINK_END, LINK_BLANK]) {
        line.replace(LINK_END, "").replace(LINK_BLANK, " ").into()
    } else {
        line.into()
    }
}

/// [`text_lines`], each with its words.
fn broken_lines(
    size: [f32; 2],
    words: &str,
    style: &TextStyle,
    paint: &mut dyn Painter,
) -> Vec<(Image, String)> {
    // "/p" breaks a line.
    let k = paint.scale();
    // Measured as on the original's own screen, so that a text breaks at the
    // same words in a window of any size.
    let room = (size[0] - style.inset).round();
    let fits = |t: &str, paint: &mut dyn Painter| {
        let wide = paint.measure(&unmarked(t), style);
        wide.is_some_and(|w| w < room)
    };
    let mut lines: Vec<(Image, String)> = Vec::new();
    let joined;
    let words = if style.one_line {
        // It is dropped, not made a blank: `FOREIGN /pOFFICE` has its own.
        joined = words.replace("/p", "");
        joined.as_str()
    } else {
        words
    };
    // The original keeps the blanks a line starts with: a technology's
    // figures stand two in from its description.
    let kept = style.breaks && style.align == Align::Left;
    let ends = |l| if kept { str::trim_end(l) } else { str::trim(l) };
    // The strings' own line ends, where their files wrap, are no more than
    // the blank between two words.
    let unwrapped;
    let words = if words.contains(['\n', '\r']) {
        let parts = words.split(['\n', '\r']).map(ends);
        unwrapped = parts
            .filter(|p| !p.trim().is_empty())
            .fold(String::new(), |mut all, p| {
                if !all.is_empty() && !all.ends_with("/p") && !p.starts_with(' ') {
                    all.push(' ');
                }
                all + p
            });
        unwrapped.as_str()
    } else {
        words
    };
    for l in words.split("/p").map(ends) {
        let Some(whole) = draw_line(l, style, paint) else {
            continue;
        };
        let two_lines = size[1] * k >= 2.0 * whole.height as f32;
        if !style.wrap || !(two_lines || style.breaks) || fits(l, paint) {
            lines.push((whole, l.to_owned()));
            continue;
        }
        // Break between words: the longest run of words that fits.
        for line in broken(l, style.breaks, &mut |t| fits(t, paint)) {
            lines.extend(draw_line(&line, style, paint).map(|i| (i, line)));
        }
    }
    lines
}

pub(crate) fn place_text(
    at: [f32; 2],
    size: [f32; 2],
    words: &str,
    style: &TextStyle,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let k = paint.scale();
    let mut lines = broken_lines(size, words, style, paint);
    let mut drawn = style.clone();
    if style.wrap && !style.breaks {
        // Wrapped words that run past the rect's bottom are drawn smaller
        // first, down to
        // two thirds of their size; what still does not fit is cut.
        let mut smaller = style.clone();
        let tall = |lines: &[(Image, String)], own: Option<f32>| {
            let high = lines
                .iter()
                .map(|(i, _)| own.unwrap_or(i.height as f32 / k));
            high.sum::<f32>()
        };
        while lines.len() > 1
            && tall(&lines, paint.line_high(&smaller)) > size[1]
            && smaller.size > style.size * 0.7
        {
            smaller.size *= 0.9;
            lines = broken_lines(size, words, &smaller, paint);
        }
        drawn = smaller;
        let own = paint.line_high(&drawn);
        let mut room = size[1];
        let keep = lines
            .iter()
            .take_while(|(i, _)| {
                room -= own.unwrap_or(i.height as f32 / k);
                room >= 0.0
            })
            .count()
            .max(1);
        lines.truncate(keep);
    }
    // The original's own breaking draws every line, past the rect's bottom
    // too (`0x72db40` asks for no height): the bases of MILITARY INFO run
    // over each other.
    let (images, words): (Vec<Image>, Vec<String>) = lines.into_iter().unzip();
    // Right of or about the middle a line stands by the width the original
    // takes it to have, which can be a pixel more than is drawn.
    let mut lines = Vec::new();
    for (image, words) in images.into_iter().zip(&words) {
        let wide = (style.align != Align::Left)
            .then(|| paint.measure(&unmarked(words), &drawn))
            .flatten();
        lines.push((image, wide));
    }
    let from = out.len();
    draw_lines(at, size, lines, style, paint, out);
    if words.iter().any(|w| w.contains(LINK_END)) {
        let places: Vec<_> = out[from..].iter().map(|p| (p.at, p.size[1])).collect();
        underline(&words, &places, &drawn, paint, out);
    }
}

/// The blank rows between a link's capitals and its underline, as in
/// cthis's screenshot of the original's SitRep (`0x703020` puts a line one
/// high along the foot of the link's rect, 3 lower).
const UNDERLINE_GAP: f32 = 2.0;

/// The name of a link's rect (`tHyperlinkHandler`).
const LINK_RECT: &str = "HYPRLINK";

/// Underlines the links of a text's drawn `lines` (each at its place, as
/// high as said), each through the one character after its name as the
/// original's are ("Tania III!", the space after "Diplomacy"), in the words' colour, or in black under the pointer
/// (`0x702ef0`); and keeps where they are ([`links_shown`]).
fn underline(
    lines: &[String],
    places: &[([f32; 2], f32)],
    style: &TextStyle,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let k = paint.scale();
    // The foot of the capitals.
    let foot = paint.text("H", style).map_or(0.0, |i| {
        let row = 4 * i.width.max(1) as usize;
        let inked = |r: &[u8]| r.chunks_exact(4).any(|p| p[3] > 127);
        let last = i.rgba.chunks_exact(row).rposition(inked);
        last.map_or(i.height, |y| y as u32 + 1) as f32 / k
    });
    let mut wide = |words: &str| {
        let image = draw_line(words, style, paint).filter(|_| !words.is_empty());
        image.map_or(0.0, |i| i.width as f32 / k)
    };
    for (line, &(at, high)) in lines.iter().zip(places) {
        // The pieces between the marks: every other one is a link.
        let mut before = String::new();
        let mut pieces = line.split(LINK_END).enumerate().peekable();
        while let Some((i, piece)) = pieces.next() {
            if i % 2 == 1 {
                let next = pieces.peek().and_then(|(_, p)| p.chars().next());
                let name: String = piece.chars().chain(next).collect();
                let at = [at[0] + wide(&before), at[1]];
                let size = [wide(&name), high];
                let lit = is_lit(LINK_RECT, at);
                let [r, g, b] = if lit {
                    [0, 0, 0]
                } else {
                    style.colour.unwrap_or([235, 235, 220])
                };
                let mut image = Image::new(1, 1);
                image.rgba.copy_from_slice(&[r, g, b, 255]);
                out.push(Placed {
                    image,
                    at: [at[0], (at[1] + foot + UNDERLINE_GAP).round()],
                    size: [size[0], 1.0],
                });
                let area = Area {
                    name: LINK_RECT.to_owned(),
                    at,
                    size,
                    opens: None,
                    clickable: true,
                    label: piece.replace(LINK_BLANK, " "),
                    press: "",
                    rollover: None,
                    local: at,
                    lights: true,
                    repeats: false,
                    track: None,
                    waits: true,
                };
                LINKS.with(|l| l.borrow_mut().push(area.clone()));
                shown([area]);
            }
            before.push_str(piece);
        }
    }
}

thread_local! {
    /// The links drawn since they were last asked for.
    static LINKS: std::cell::RefCell<Vec<Area>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The links of the texts laid out since this was last asked, in their
/// order: where each is.
pub fn links_shown() -> Vec<Area> {
    LINKS.with(std::cell::RefCell::take)
}

/// Lines of text laid out in a rect as `style` asks, each with its width
/// where that is not its picture's.
fn draw_lines(
    at: [f32; 2],
    size: [f32; 2],
    lines: Vec<(Image, Option<f32>)>,
    style: &TextStyle,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let k = paint.scale();
    // A line wider than its rect is drawn whole, past the rect's edge, as
    // the original's are (START NEW GAME's "Random Event Generator:").
    let step = paint.line_step(style);
    // Without one a line is as high as itself, less a tail's own row; words
    // drawn smaller to fit are lower than `style` says.
    let own = paint.line_high(style);
    let high = move |i: &Image| {
        let h = i.height as f32 / k;
        step.unwrap_or(own.map_or(h, |own| own.min(h)))
    };
    // To place them in the middle or at the bottom each line counts as high
    // as its point size (`0x72d700`, `0x72d807`, `0x72d837`), whatever the
    // font: Immigration on the population changes panel. The room over them is
    // a whole number of pixels, what is over cut off: 18 over an 8 point tab
    // name in a rect of 45, not 18.5.
    let laid: f32 = lines.iter().map(|(i, _)| high(i).min(style.size)).sum();
    let down = paint.sink(style);
    let mut y = match style.valign {
        Align::Left => at[1],
        Align::Right => at[1] + (size[1] - laid).trunc(),
        Align::Centre => at[1] + ((size[1] - laid) / 2.0).trunc(),
    } + style.drop
        + down;
    for (image, wide) in lines {
        let w = image.width as f32 / k;
        let wide = wide.unwrap_or(w);
        let h = image.height as f32 / k;
        let down = high(&image);
        let x = match style.align {
            Align::Left => at[0],
            Align::Right => at[0] + size[0] - wide,
            // Past both edges alike (AGENTS IN THE FIELD).
            Align::Centre => at[0] + (size[0] - wide) / 2.0,
        } + style.inset;
        // A whole pixel of the original's screen in any window, cut and not
        // rounded (`0x75e161`).
        out.push(Placed {
            image,
            at: [x.trunc(), y],
            size: [w, h],
        });
        y += down;
    }
}

/// Whether the view leaves a rect out: by its name, or as `name#n` for
/// the n-th rect of that name in the layout (counting from 1), for
/// layouts that name several rects alike.
fn hidden(layout: &Layout, rect: &Node, name: &str, view: &View) -> bool {
    if view.hide.is_empty() {
        return false;
    }
    if name.is_empty() {
        // An unnamed rect goes by its place alone.
        let [x, y] = rect.position().unwrap_or_default();
        return view.hide.contains(&format!("@{x},{y}"));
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

/// The colour the view gives a rect's picture `picture`, if any. One given
/// by the rect alone is its `BINFODSP`'s, not a `tile`'s.
fn tint_of(
    layout: &Layout,
    rect: &Node,
    name: &str,
    picture: Option<&str>,
    tile: bool,
    view: &View,
) -> Option<[u8; 3]> {
    if view.tints.is_empty() || name.is_empty() {
        return None;
    }
    if let Some(c) = picture.and_then(|p| view.tints.get(&format!("{name}/{p}"))) {
        return Some(*c);
    }
    if tile {
        return None;
    }
    if let Some(c) = view.tints.get(name) {
        return Some(*c);
    }
    let [x, y] = rect.position().unwrap_or_default();
    if let Some(c) = view.tints.get(&format!("{name}@{x},{y}")) {
        return Some(*c);
    }
    let n = layout
        .nodes
        .iter()
        .filter(|x| x.kind == moo3_data::layout::Kind::Rect && x.name == rect.name)
        .position(|x| x.id == rect.id)
        .map_or(0, |i| i + 1);
    view.tints.get(&format!("{name}#{n}")).copied()
}

/// Whether a check box shows ticked, if the view says: by its parent's
/// name and its own (`parent/name`), by both placed where several share
/// names (`parent@x,y/name@x,y`), or by its own alone.
fn check<'a>(view: &'a View, parent: &str, name: &str, pos: [f32; 2]) -> Option<&'a bool> {
    let bare = parent.split('@').next().unwrap_or(parent);
    view.checks
        .get(&format!("{parent}/{name}@{},{}", pos[0], pos[1]))
        .or_else(|| {
            let key = format!("{bare}/{name}@{},{}", pos[0], pos[1]);
            view.checks.get(&key)
        })
        .or_else(|| view.checks.get(&format!("{bare}/{name}")))
        .or_else(|| view.checks.get(name))
}

fn place(
    layout: &Layout,
    (rect, path): (&Node, &str),
    origin: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    // `path` is every rect above this one, `name@x,y` joined by `/`.
    let parent = path.rsplit('/').next().unwrap_or(path);
    let name = rect.name.text();
    if hidden(layout, rect, &name, view) {
        return;
    }
    let pos = rect.position().unwrap_or_default();
    let mut at = place_of(rect, &name, origin, view);
    let mut size = view
        .sizes
        .get(&format!("{name}@{},{}", pos[0], pos[1]))
        .or_else(|| view.sizes.get(&name))
        .copied()
        .unwrap_or_else(|| rect.size().unwrap_or_default());
    // A scroll bar's thumb sits where the view says along its track.
    // It goes by its hook's own name where the view uses that: the HISTORY
    // graph's two bars carry the same tag.
    let own = layout
        .hooks(rect)
        .into_iter()
        .find(|h| h.class.text() == "SCRLTHMB")
        .map(|h| h.name.text())
        .filter(|n| view.still.contains(n) || view.thumbs.contains_key(n));
    let thumb = own
        .or_else(|| hook_tag(layout, rect, "SCRLTHMB"))
        .or_else(|| hook_tag(layout, rect, "SDYNTHMB"));
    if thumb.as_ref().is_some_and(|t| view.still.contains(t)) {
        return;
    }
    // By a box it is in first (`box/thumb`), where two bars share a name.
    let bar = thumb.as_ref().and_then(|t| {
        path.split('/')
            .filter_map(|a| a.split('@').next())
            .find_map(|a| view.thumbs.get(&format!("{a}/{t}")))
            .or_else(|| view.thumbs.get(t))
    });
    if thumb.is_some() && bar.is_none() && size.contains(&0.0) {
        // A bar the layout leaves with no thumb (the spy circles' words):
        // the tile's corners alone made a stray square.
        return;
    }
    if let Some(&[start, length]) = bar {
        let track = TRACK.with(std::cell::Cell::get);
        let along = usize::from(track[1] > track[0]);
        let across = 1 - along;
        let long = (length.clamp(0.0, 1.0) * track[along])
            .max(track[across])
            .min(track[along]);
        let from = (start.max(0.0) * track[along]).min(track[along] - long);
        size[along] = long;
        size[across] = track[across];
        at = [origin[0], origin[1]];
        at[along] += from;
        let hooks = layout.hooks(rect);
        let mut own = hooks.iter().filter(|h| {
            let class = h.class.text();
            matches!(class.as_str(), "SCRLTHMB" | "SDYNTHMB")
        });
        if own.any(|h| crate::held::pages(h)) {
            crate::held::note_track(origin, track, [at, size]);
        }
    }
    let mut texts = 0;
    // A tab's words may sit in a rect inside it (the Finance screen's
    // LEDGER): they take the tab's colour too.
    let mut tab_words: Option<[u8; 3]> = TAB_WORDS.with(std::cell::Cell::get);
    // How far right and down a greyed button's words and the rects on it go.
    let mut sunk = 0.0;
    let shared = layout
        .hooks(rect)
        .iter()
        .filter(|h| TEXT_HOOKS.contains(&h.class.text().as_str()))
        .count()
        > 1;
    // A rect's tiled background goes under its other pictures, whatever
    // the hooks' order: the forced labour panel's radio group lists its
    // buttons before its tile. A tile listed after a picture is a frame
    // round it and goes over it (`c4white3_1pb` round the ships' pictures
    // in the lists of forces).
    let mut hooks = layout.hooks(rect);
    let pictured = hooks.iter().position(|h| h.class.text() == "BINFODSP");
    let frames: Vec<u32> = hooks
        .iter()
        .skip(pictured.unwrap_or(hooks.len()))
        .map(|h| h.id)
        .collect();
    hooks.sort_by_key(|h| {
        !matches!(h.class.text().as_str(), "SMSTTILE" | "TRISTILE") || frames.contains(&h.id)
    });
    for hook in hooks {
        let class = hook.class.text();
        let class = class.as_str();
        if class == "SMRBHOOK" {
            // A radio group: its picture holds four frames, off, on and
            // their greyed ones (the view's button 3, by the group);
            // each button gets one at its corner. A button that names a
            // picture of its own has that (the senate election's ABSTAIN).
            let chosen = view
                .radio
                .get(&format!("{name}@{},{}", pos[0], pos[1]))
                .or_else(|| view.radio.get(&name))
                .copied();
            let grey = view
                .buttons
                .get(&format!("{name}@{},{}", pos[0], pos[1]))
                .or_else(|| view.buttons.get(&name))
                == Some(&3);
            for (i, b) in radio_buttons(layout, rect).into_iter().enumerate() {
                // A hidden button shows no frame either.
                if hidden(layout, b, &b.name.text(), view) {
                    continue;
                }
                // Greyed (or the view's button 3, by `group/name`): the
                // last two frames.
                let grey =
                    grey || view.buttons.get(&format!("{name}/{}", b.name.text())) == Some(&3);
                let own = layout
                    .hooks(b)
                    .into_iter()
                    .find(|h| h.class.text() == "SMVALBTN");
                let Some(strip) = own
                    .and_then(picture_name)
                    .or_else(|| picture_name(hook))
                    .and_then(|n| paint.picture(n))
                else {
                    continue;
                };
                let on = u32::from(chosen == Some(i)) + if grey { 2 } else { 0 };
                let p = b.position().unwrap_or_default();
                let p = [at[0] + p[0], at[1] + p[1]];
                let image = frame(&strip, on);
                match b.size() {
                    Some(size) if own.is_some_and(fills_rect) => {
                        out.extend(Placed::nine_slice(&image, p, size));
                    }
                    _ => out.push(Placed::at(image, p)),
                }
            }
        } else if matches!(class, "CALBKI32" | "CALBKATO" | "SMRTAPTR") {
            // Every button shows its picture: the first frame unless the
            // view lights, presses or greys it, or the pointer is on it
            // (the original's buttons draw their second frame then).
            // By `name@x,y` first, where buttons share a name.
            let mut frame = u32::from(
                view.buttons
                    .get(&format!("{name}@{},{}", pos[0], pos[1]))
                    .or_else(|| view.buttons.get(&name))
                    .copied()
                    .unwrap_or(0)
                    .min(3),
            );
            // A tab whose panel is open shows its pressed frame (the
            // bottom bar's TECHNOLOGY turns cream, a screen's RESEARCH tab
            // blue); the original's tab pictures stack up, lit and pressed.
            if class == "SMRTAPTR"
                && frame == 0
                && matches!(hook.values.get(6), Some(Value::Str(t))
                    if view.open.as_deref() == Some(t.as_str()) || is_open_tab(t))
            {
                frame = 2;
            }
            // One that is chosen or open does not change while held.
            let held = frame == 0 && is_held(&name, at);
            if frame == 0 {
                frame = look(&name, at);
            }
            let Some(wanted) = picture_name(hook) else {
                continue;
            };
            let (file, mirror) = match wanted.strip_suffix("-m") {
                Some(f) => (f, true),
                None => (wanted, false),
            };
            // `-f` asks for the picture upside down.
            let (file, flip) = match file.strip_suffix("-f") {
                Some(f) => (f, true),
                None => (file, false),
            };
            let Some(strip) = paint.picture(file) else {
                continue;
            };
            let h = frame_height(&strip);
            // A panel heading as a plain button (the planet screen's
            // `ActivBtn`): cut and stretched as `LSACRBTN` is below.
            let heading = file.starts_with("but_vacdn");
            let x = guide(&strip).max(u32::from(heading && strip.width % 2 == 1));
            let mut image = strip.crop(x, frame * h, strip.width.saturating_sub(x), h);
            if mirror {
                image = image.mirrored();
            }
            if flip {
                image = image.flipped();
            }
            // A pressed or chosen button has white words, whatever its
            // layout's colour (the chosen species on CHOOSE PLAYER RACE).
            // One held down keeps its words' own.
            if frame == 2 && !held {
                tab_words = Some([255, 255, 255]);
            }
            // A screen's tab (`but_lefttab`, `but_toptab3_i`...) has white
            // words when open and black ones when not, whatever its
            // layout copy says (the original's MATRIX and LEDGER tabs).
            if class == "SMRTAPTR" && file.contains("tab") {
                tab_words = Some(if frame == 2 && !held {
                    [255, 255, 255]
                } else {
                    [0, 0, 0]
                });
            }
            // A greyed button's words are grey (156, 154, 156 in cthis's
            // screenshot of the original's RECALL AGENTS), a greyed tab's
            // too: one routine greys them all (`0x734790`).
            if frame == 3 {
                tab_words = Some(GREYED_WORDS);
            }
            if (frame == 3 || held) && sinks(hook) {
                sunk = 1.0;
            }
            // One the size of its rect is left whole: cut up, its parts can
            // part by a pixel when the window is scaled.
            let own = size == [image.width as f32, image.height as f32];
            if fills_rect(hook) && !own || heading && (image.width as f32) < size[0] {
                out.extend(Placed::nine_slice(&image, at, size));
            } else {
                out.push(Placed { image, at, size });
            }
        } else if let (true, Some(&on)) = (class == "SMVALBTN", check(view, parent, &name, pos)) {
            // A check box: its picture stacks off, on and their greyed
            // frames, four as a rule; the research locks (`but_lock`, 18
            // high) stack six, as tall as their rect. One the layout gives
            // no picture has the view's.
            let set = view.pictures.get(&name).map(String::as_str);
            let Some(strip) = picture_name(hook).or(set).and_then(|n| paint.picture(n)) else {
                continue;
            };
            let tall = size[1].round() as u32;
            let h = if tall > 0 && strip.height > 4 * tall && strip.height % tall == 0 {
                tall
            } else {
                strip.height / 4
            };
            // Greyed (the view's button 3, by `parent/name` or its name
            // alone): the greyed frames, and grey words as a greyed button's.
            let bare = parent.split('@').next().unwrap_or(parent);
            // By `parent/name@x,y` where buttons share a name.
            let key = format!("{bare}/{name}");
            let grey = view
                .buttons
                .get(&format!("{key}@{},{}", pos[0], pos[1]))
                .or_else(|| view.buttons.get(&key))
                .or_else(|| view.buttons.get(&name))
                == Some(&3);
            let frame = u32::from(on) + if grey && strip.height >= 4 * h { 2 } else { 0 };
            if grey {
                tab_words = Some(GREYED_WORDS);
            }
            let x = guide(&strip);
            let image = strip.crop(x, frame * h, strip.width - x, h);
            // The planets screen's Send Colony Ship (kind 9).
            if fills_rect(hook) {
                out.extend(Placed::nine_slice(&image, at, size));
            } else {
                out.push(Placed::at(image, at));
            }
        } else if class == "SRFRECT" || class == "CNSRRECT" {
            // A plain rect in a 15-bit colour: filled (`SRFRECT`, the new
            // game screen's white number boxes) or outlined, its first
            // byte the line's width (`CNSRRECT`, the boxes' black frame).
            let Some(Value::U16(c)) = hook.values.iter().find(|v| matches!(v, Value::U16(_)))
            else {
                continue;
            };
            let [r, g, b] = colour_15(*c);
            let mut dot = Image::new(1, 1);
            dot.rgba.copy_from_slice(&[r, g, b, 255]);
            if size[0] <= 0.0 || size[1] <= 0.0 {
                continue;
            }
            if class == "SRFRECT" {
                out.push(Placed {
                    image: dot,
                    at,
                    size,
                });
            } else {
                let w = hook
                    .values
                    .iter()
                    .find_map(|v| match v {
                        Value::U8(b) => Some(f32::from(*b)),
                        _ => None,
                    })
                    .unwrap_or(1.0)
                    .clamp(1.0, size[0].min(size[1]) / 2.0);
                for (p, sz) in [
                    (at, [size[0], w]),
                    ([at[0], at[1] + size[1] - w], [size[0], w]),
                    (at, [w, size[1]]),
                    ([at[0] + size[0] - w, at[1]], [w, size[1]]),
                ] {
                    out.push(Placed {
                        image: dot.clone(),
                        at: p,
                        size: sz,
                    });
                }
            }
        } else if class == "CNSRLINE" {
            // One line along a side of the rect (`tContentSRLine`, draw at
            // 0x715cc0): its bytes are the side (0 top, 1 bottom, 2 left,
            // 3 right, 4 down the middle, 5 across the middle) and the
            // width; Race Picks' divider above the total is one. Between
            // the two bytes stand how far right and down it is moved and
            // its length, 0 for the whole side.
            let Some(Value::U16(c)) = hook.values.iter().find(|v| matches!(v, Value::U16(_)))
            else {
                continue;
            };
            let bytes: Vec<f32> = hook
                .values
                .iter()
                .filter_map(|v| match v {
                    Value::U8(b) => Some(f32::from(*b)),
                    _ => None,
                })
                .collect();
            let side = bytes.first().copied().unwrap_or(0.0) as u8;
            let w = bytes.get(1).copied().unwrap_or(1.0).max(1.0);
            let [r, g, b] = colour_15(*c);
            let mut dot = Image::new(1, 1);
            dot.rgba.copy_from_slice(&[r, g, b, 255]);
            let moved: Vec<f32> = hook
                .values
                .iter()
                .skip_while(|v| !matches!(v, Value::U8(_)))
                .filter_map(|v| match v {
                    Value::U32(n) => Some(*n as i32 as f32),
                    _ => None,
                })
                .collect();
            let moved = |i: usize| moved.get(i).copied().unwrap_or(0.0);
            let (mut p, mut sz) = match side {
                1 => ([at[0], at[1] + size[1] - w], [size[0], w]),
                2 => (at, [w, size[1]]),
                3 => ([at[0] + size[0] - w, at[1]], [w, size[1]]),
                4 => ([at[0] + (size[0] / 2.0).floor(), at[1]], [w, size[1]]),
                5 => ([at[0], at[1] + (size[1] / 2.0).floor()], [size[0], w]),
                _ => (at, [size[0], w]),
            };
            p = [p[0] + moved(0), p[1] + moved(1)];
            if moved(2) > 0.0 {
                sz[usize::from(matches!(side, 2..=4))] = moved(2);
            }
            out.push(Placed {
                image: dot,
                at: p,
                size: sz,
            });
        } else if class == "UISLDRBR" {
            // How full a bar is, under the outline listed after it.
            let Some(&(part, [r, g, b])) = view.bars.get(&name) else {
                continue;
            };
            let long = (size[0] * part.clamp(0.0, 1.0)).round();
            if long > 0.0 {
                let mut dot = Image::new(1, 1);
                dot.rgba.copy_from_slice(&[r, g, b, 255]);
                out.push(Placed {
                    image: dot,
                    at,
                    size: [long, size[1]],
                });
            }
        } else if class == "DDMENUTX" {
            // A drop-down's box: its picture stacks seven rows, the box
            // (a fill and a down arrow at the right) up, lit, pressed and
            // greyed, then three list rows. The fill stretches over the
            // rect and the arrow, as wide as a row is high, sits at its
            // right end (plan 7.14, A3).
            let Some(strip) = picture_name(hook).and_then(|n| paint.picture(n)) else {
                continue;
            };
            let h = strip.height / 7;
            let x = guide(&strip);
            let w = strip.width.saturating_sub(x);
            if h == 0 || w <= h || size[0] <= 0.0 || size[1] <= 0.0 {
                continue;
            }
            // By `name@x,y` first, where boxes share a name.
            let frame = view
                .buttons
                .get(&format!("{name}@{},{}", pos[0], pos[1]))
                .or_else(|| view.buttons.get(&name));
            // It opens its list at the press, so it is never seen pressed.
            let frame = match u32::from(frame.copied().unwrap_or(0).min(3)) {
                0 => u32::from(is_lit(&name, at)),
                set => set,
            };
            if frame == 3 {
                tab_words = Some(GREYED_WORDS);
            }
            // Its open list looks as it does.
            let texts = |h: &&Node| TEXT_HOOKS.contains(&h.class.text().as_str());
            let words = layout.hooks(rect).into_iter().find(texts);
            crate::dropdown::drew_box(at, &strip, words.and_then(TextStyle::of));
            let arrow_w = (h as f32 * size[1] / h as f32).min(size[0]);
            // The box's left edge stays one pixel; a column from the
            // middle of the fill stretches over the rest.
            let edge = strip.crop(x, frame * h, 1, h);
            let fill = strip.crop(x + (w - h) / 2, frame * h, 1, h);
            let arrow = strip.crop(x + w - h, frame * h, h, h);
            out.push(Placed {
                image: edge,
                at,
                size: [1.0, size[1]],
            });
            out.push(Placed {
                image: fill,
                at: [at[0] + 1.0, at[1]],
                size: [size[0] - arrow_w - 1.0, size[1]],
            });
            out.push(Placed {
                image: arrow,
                at: [at[0] + size[0] - arrow_w, at[1]],
                size: [arrow_w, size[1]],
            });
        } else if class == "LSACRBTN" {
            // A panel's heading bar (`but_vacdnup_1pb`: four frames, the
            // bar and its ^^ mark), smart-stretched over the rect so the
            // mark keeps its size at the right, as the original's
            // ECONOMICS and ENVIRONMENT headings (cthis's screenshot).
            let Some(strip) = picture_name(hook).and_then(|n| paint.picture(n)) else {
                continue;
            };
            let h = strip.height / 4;
            // Its guide column (97 wide for a 96-wide bar) marks only the
            // frames' tops, so it goes whatever `guide` finds.
            let x = guide(&strip).max(u32::from(strip.width % 2 == 1));
            let frame = match view.buttons.get(&name) {
                Some(f) if *f > 0 => u32::from(*f).min(3),
                _ => look(&name, at),
            };
            if frame == 3 {
                tab_words = Some(GREYED_WORDS);
            }
            if frame == 2 && is_held(&name, at) && sinks(hook) {
                sunk = 1.0;
            }
            let image = strip.crop(x, frame * h, strip.width.saturating_sub(x), h);
            out.extend(Placed::nine_slice(&image, at, size));
        } else if matches!(class, "TMADJBTN" | "VLSPNBTN") {
            // A scroll bar's arrow, or a number box's: its picture stacks four frames (up,
            // lit, down, greyed), as a button's do.
            let Some(strip) = picture_name(hook).and_then(|n| paint.picture(n)) else {
                continue;
            };
            let h = strip.height / 4;
            let x = guide(&strip);
            let still = is_still(layout, hook, view);
            if let Some(waits) = crate::held::Waits::of(hook).filter(|_| !still) {
                crate::held::note(waits, at, size);
            }
            let frame = if still { 3 } else { look(&name, at) };
            let image = strip.crop(x, frame * h, strip.width.saturating_sub(x), h);
            out.push(Placed { image, at, size });
        } else if class == "SPCBKI32" {
            // A spinner's step button: four frames (normal, lit, pressed,
            // greyed) stacked.
            if let Some(waits) = crate::held::Waits::of(hook) {
                crate::held::note(waits, at, size);
            }
            let Some(strip) = picture_name(hook).and_then(|n| paint.picture(n)) else {
                continue;
            };
            out.push(Placed::at(frame(&strip, look(&name, at)), at));
        } else if (class == "SMSTTILE" || class == "TRISTILE")
            && (((view.unlit.contains(&name)
                || view.unlit.contains(&format!("{name}/{}", hook.name.text())))
                && hook.values.last().and_then(Value::as_f32) == Some(0.0))
                || view
                    .unlit
                    .contains(&format!("{name}@{},{}", pos[0], pos[1])))
        {
            // A highlight the game shows only at run time, or a tile the
            // view leaves off by the rect's name and place (the FLEETS
            // rows' grey `c4disabled_1pb`, which the original's rows do
            // not show).
            continue;
        } else if STRETCHED.contains(&class) || ICONS.contains(&class) {
            // The game sets the picture of a rect's last `BINFODSP`; one
            // before it (the volume bars' black backing) keeps its own.
            let last = layout
                .hooks(rect)
                .iter()
                .rposition(|h| h.class.text() == "BINFODSP");
            let set = (ICONS.contains(&class)
                && layout
                    .hooks(rect)
                    .get(last.unwrap_or(usize::MAX))
                    .map(|h| h.id)
                    == Some(hook.id))
            .then(|| {
                // By the parent too, where rects share a name
                // (`QckGameR/MnuBlltR`).
                let bare = parent.split('@').next().unwrap_or(parent);
                view.pictures
                    .get(&format!("{bare}/{name}"))
                    .or_else(|| view.pictures.get(&name))
                    // Or by its place, like the ballot's two portraits.
                    .or_else(|| view.pictures.get(&format!("{name}@{},{}", pos[0], pos[1])))
            })
            .flatten();
            let tile = view.tiles.get(&name).filter(|_| class == "SMSTTILE");
            // One of a rect's several pictures, by its own name too
            // (`TFrcIcnR/TFrcFrmG`), goes where the layout puts it.
            let named = || {
                let key = format!("{name}/{}", hook.name.text());
                view.pictures.get(&key).filter(|_| ICONS.contains(&class))
            };
            let Some(image) = set
                .or(tile)
                .or_else(named)
                .map(String::as_str)
                .or_else(|| picture_name(hook))
                .and_then(|n| paint.picture(n))
            else {
                continue;
            };
            // A tile changed at run time can come with its own opacity.
            let see_through = tile.and_then(|_| view.fades.get(&name)).copied();
            let tile = !ICONS.contains(&class);
            let mut image = match tint_of(layout, rect, &name, picture_name(hook), tile, view) {
                Some(c) => crate::system_screen::coloured(image, c),
                None => image,
            };
            if let Some(a) = see_through {
                image.fade(a);
            }
            if ICONS.contains(&class) && !view.fades.is_empty() {
                let bare = parent.split('@').next().unwrap_or(parent);
                let fade = view
                    .fades
                    .get(&format!("{bare}/{name}"))
                    .or_else(|| view.fades.get(&name));
                match fade {
                    Some(&a) if a <= 0.0 => continue,
                    Some(&a) => image.fade(a),
                    None => {}
                }
            }
            // One the game sets at run time goes by the placement byte too.
            if ICONS.contains(&class) && size[0] > 0.0 && size[1] > 0.0 {
                out.push(icon(image, at, size, placement(hook)));
            } else if size[0] <= 0.0 || size[1] <= 0.0 || ICONS.contains(&class) {
                out.push(Placed::at(image, at));
            } else if class == "SMSTTILE" || class == "TRISTILE" {
                // A panel's black heading keeps its height: only its picture's
                // foot is drawn on, so a lower rect cuts its empty top. The
                // senate's blue CAST YOUR VOTE and LAW tabs (`c1ix_2pb`) are
                // no such headings: they would stick out of their panel.
                if picture_name(hook) == Some(STAR_HEADING) {
                    image = image.crop(0, 0, image.width, size[1] as u32);
                }
                let over = (image.height as f32 - size[1]).max(0.0);
                let of = picture_name(hook).unwrap_or_default();
                let heading = (name == "Tab" && of != "c1ix_2pb") || of.starts_with("b13iii_2pb");
                let over = if heading { over } else { 0.0 };
                // One turned upside down (`-f`, SPY TRAINING's) has its
                // empty half at the foot.
                let turned = of
                    .rsplit_once('-')
                    .is_some_and(|(_, how)| how.contains('f'));
                let up = if turned { 0.0 } else { over };
                let (at, size) = ([at[0], at[1] - up], [size[0], size[1] + over]);
                let mut parts = Placed::nine_slice(&image, at, size);
                if let Some(a) = tile_opacity(class, hook) {
                    parts.iter_mut().for_each(|p| p.fade(a));
                }
                out.extend(parts);
            } else {
                let mut p = Placed { image, at, size };
                if let Some(a) = tile_opacity(class, hook) {
                    p.fade(a);
                }
                out.push(p);
            }
        } else if let Some(mut display) = crate::model::Display::of(hook) {
            if let Some(&(spin, angles, scale)) = view.poses.get(&name) {
                (display.spin, display.angles, display.scale) = (spin, angles, scale);
            }
            let above = parent.split('@').next().unwrap_or(parent);
            let shown = view.models.get(&name).or_else(|| view.models.get(above));
            let shown = shown.filter(|(f, _)| !f.ends_with(STATION));
            let image = shown.and_then(|(f, o)| paint.model(f, o, &display, size));
            if let Some(image) = image {
                out.push(Placed { image, at, size });
            }
        } else if class == "QSMDISPL" {
            let above = parent.split('@').next().unwrap_or(parent);
            let shown = view.models.get(&name).or_else(|| view.models.get(above));
            let shown = shown.filter(|(f, _)| f.ends_with(STATION));
            if let Some(image) = shown.and_then(|(f, _)| paint.station(f, size)) {
                out.push(Placed { image, at, size });
            }
        } else if TEXT_HOOKS.contains(&class) {
            let Some(mut style) = TextStyle::of(hook) else {
                continue;
            };
            let in_parent = format!("{parent}/{name}@{},{}", pos[0], pos[1]);
            let dark = view.dark.contains(&name) || view.dark.contains(&in_parent);
            if class == "SRTXTEDT" || dark {
                style.colour = Some(TYPED_TEXT);
            }
            // Words the screen says are dark stay so on a pressed button
            // (the chosen race's name, on its card's white bar).
            if let Some(c) = tab_words.filter(|c| !dark || *c == GREYED_WORDS) {
                style.colour = Some(c);
            }
            if let Some(&points) = view.points.get(&name) {
                style.size = points;
            }
            let bare_parent = parent.split('@').next().unwrap_or(parent);
            let by_place = format!("{bare_parent}/{name}@{},{}", pos[0], pos[1]);
            let coloured = view
                .colours
                .get(&name)
                .or_else(|| view.colours.get(&in_parent))
                .or_else(|| view.colours.get(&by_place));
            if let Some(&c) = coloured {
                style.colour = Some(c);
            }
            if shared && !style.breaks {
                // Several texts in one rect stack by their flags, a line
                // each; one the original breaks (`0x200`, such as an
                // Antaran X's description under its name) still breaks.
                style.wrap = false;
            } else if view.top.contains(&name)
                || view.top.contains(&format!("{name}@{},{}", pos[0], pos[1]))
            {
                style.valign = Align::Left;
                style.drop = 0.0;
            }
            texts += 1;
            let suffix = if texts == 1 {
                String::new()
            } else {
                format!("#{texts}")
            };
            // One of several words in a rect: `name#n`.
            if texts > 1 {
                if let Some(&c) = view.colours.get(&format!("{name}{suffix}")) {
                    style.colour = Some(c);
                }
            }
            if view.red.contains(&format!("{name}{suffix}")) {
                style.colour = Some(BROKEN_RULE);
            }
            if let Some(&[x, y]) = view.nudge.get(&format!("{name}{suffix}")) {
                style.inset += x;
                style.drop += y;
            }
            style.inset += sunk;
            style.drop += sunk;
            // A rect named like others is told apart by its place.
            let placed = format!("{name}@{},{}{suffix}", pos[0], pos[1]);
            if view.fitted.contains(&placed) {
                style.breaks = false;
            }
            // Unnamed rects can also go by their parent: `parent/@x,y`,
            // or `parent@x,y/@x,y` where parents share a name.
            let bare = parent.split('@').next().unwrap_or(parent);
            // Or by any rect above them: `ancestor//name@x,y`.
            let above = || {
                path.split('/').find_map(|a| {
                    let a = a.split('@').next().unwrap_or(a);
                    view.texts.get(&format!("{a}//{placed}"))
                })
            };
            let text = view
                .texts
                .get(&format!("{parent}/{placed}"))
                .or_else(|| view.texts.get(&format!("{bare}/{placed}")))
                .or_else(above)
                .or_else(|| view.texts.get(&placed))
                .or_else(|| view.texts.get(&format!("{name}{suffix}")));
            let words = match text {
                Some(w) => {
                    // The game's own words, given at run time, wrap.
                    style.wrap |= !shared && !view.unwrapped;
                    w.clone()
                }
                None => fill(
                    &style
                        .key
                        .as_deref()
                        .and_then(|k| paint.words(k))
                        .unwrap_or_else(|| style.words.clone()),
                    view,
                ),
            };
            let (words, before, marked) = without_marks(words);
            // A text box keeps its words on one line and scrolls them.
            let edits = class == "SRTXTEDT";
            let mut scrolled = 0.0;
            if edits {
                (style.wrap, style.breaks) = (false, false);
                let cursor = before.as_deref().map(|b| words_wide(b, &style, paint));
                let long = words_wide(&words, &style, paint);
                scrolled = scroll_words((at, size), (cursor, long), &style);
            }
            let cuts = edits && rect.clips();
            let start = out.len();
            if !words.is_empty() {
                place_text(at, size, &words, &style, paint, out);
                if has_shadow(hook) {
                    let shadows: Vec<_> = out[start..].iter().map(shadow).collect();
                    out.splice(start..start, shadows);
                }
                let alpha = text_opacity(hook);
                let lit = view.dim.get(&name);
                // A rect without a name goes by its place, as its words do.
                let lit = lit.or_else(|| view.dim.get(&format!("{bare}/{placed}")));
                if let Some(lit) = lit {
                    for p in &mut out[start..] {
                        paint.pulse(&mut p.image, pulse_opacity(hook), *lit);
                    }
                } else if alpha < 1.0 {
                    for p in &mut out[start..] {
                        p.fade(alpha);
                    }
                }
                // Words the view clips stop at the rect's right edge, or at
                // their column's (the FLEETS rows' cells).
                for p in &mut out[start..] {
                    p.at[0] -= scrolled;
                }
                if cuts {
                    let k = paint.scale();
                    for p in &mut out[start..] {
                        let under = at[0] - p.at[0];
                        if under > 0.0 {
                            let gone = ((under * k).ceil() as u32).min(p.image.width);
                            let keep = p.image.width - gone;
                            p.image = p.image.crop(gone, 0, keep, p.image.height);
                            p.at[0] += gone as f32 / k;
                            p.size[0] = keep as f32 / k;
                        }
                    }
                }
                let edge = if cuts || view.clip.contains(&name) {
                    Some(at[0] + size[0])
                } else if view.column.contains(&name) {
                    Some(at[0] - pos[0] + TRACK.with(std::cell::Cell::get)[0])
                } else {
                    None
                };
                if let Some(right) = edge {
                    let k = paint.scale();
                    for p in &mut out[start..] {
                        let over = p.at[0] + p.size[0] - right;
                        if over > 0.0 && p.size[0] > 0.0 {
                            let keep = ((p.size[0] - over).max(0.0) / p.size[0]
                                * p.image.width as f32)
                                .floor() as u32;
                            p.image = p.image.crop(0, 0, keep, p.image.height);
                            p.size[0] = keep as f32 / k;
                        }
                    }
                }
            }
            if before.is_some() || marked.is_some() {
                // Where the first letter is, seen or not.
                let from = match out.get(start) {
                    Some(p) if !edits || style.align != Align::Left => p.at[0],
                    _ => text_starts(at, size, &style) - scrolled,
                };
                if before.is_some() {
                    note_box((at, size), from, &words, &style);
                }
                // Marked letters have a green ground, and no cursor shows.
                if let Some(ends) = marked {
                    let [a, b] = ends.map(|w| from + words_wide(&w, &style, paint));
                    let right = b.min(at[0] + size[0]);
                    let a = if cuts { a.max(at[0]) } else { a };
                    out.insert(start, mark(at, size, a, right));
                } else if let Some(before) = before {
                    out.extend(caret((at, size), from, &before, &style, paint));
                }
            }
        }
    }
    let here = format!("{name}@{},{}", pos[0], pos[1]);
    let full = if path.is_empty() {
        here
    } else {
        format!("{path}/{here}")
    };
    let track = TRACK.with(|t| t.replace(size));
    let words = TAB_WORDS.with(|t| t.replace(tab_words));
    let boxed = scroll_box(layout, (rect, &full), at, size, view, paint, out);
    let view = boxed.as_ref().unwrap_or(view);
    let children = layout.children(rect);
    let at = at.map(|v| v + sunk);
    let raised = |c: &&Node| view.raise.iter().any(|r| *r == c.name.text());
    for child in children.iter().filter(|c| !raised(c)) {
        place(layout, (child, &full), at, view, paint, out);
    }
    for name in &view.raise {
        for child in children.iter().filter(|c| c.name.text() == *name) {
            place(layout, (child, &full), at, view, paint, out);
        }
    }
    TRACK.with(|t| t.set(track));
    TAB_WORDS.with(|t| t.set(words));
}

thread_local! {
    /// The words' colour a tab sets for the rects inside it.
    static TAB_WORDS: std::cell::Cell<Option<[u8; 3]>> = const { std::cell::Cell::new(None) };
}

/// Whether what lies on a button goes a pixel right and down with it while
/// it is greyed (or held down): bit `0x10` of its flags (`0x734790`,
/// `0x734620`; how far is the button's `+0x38`, always 1). The tabs have it
/// not.
fn sinks(button: &Node) -> bool {
    matches!(button.values.get(3), Some(Value::U8(flags)) if flags & 0x10 != 0)
}

/// Whether a scroll bar's arrow (`TMADJBTN`) is of a bar with nothing to
/// scroll: it names the thumb's hook, which names the bar.
fn is_still(layout: &Layout, arrow: &Node, view: &View) -> bool {
    let tag = |hook: &Node| {
        hook.values.iter().find_map(|v| match v {
            Value::Tag(t) => Some(t.text()),
            _ => None,
        })
    };
    let Some(name) = tag(arrow).filter(|_| !view.still.is_empty()) else {
        return false;
    };
    if view.still.contains(&name) {
        return true;
    }
    let mut hooks = layout.nodes.iter();
    let thumb = |n: &Node| matches!(n.class.text().as_str(), "SCRLTHMB" | "SDYNTHMB");
    hooks
        .find(|n| thumb(n) && n.name.text() == name)
        .and_then(tag)
        .is_some_and(|bar| view.still.contains(&bar))
}

/// The name a rect's hook of `class` carries (a scrolling box's list, a
/// thumb's own).
fn hook_tag(layout: &Layout, rect: &Node, class: &str) -> Option<String> {
    let hooks = layout.hooks(rect);
    let hook = hooks.iter().find(|h| h.class.text() == class)?;
    hook.values.iter().find_map(|v| match v {
        Value::Tag(t) => Some(t.text()).filter(|t| !t.is_empty()),
        _ => None,
    })
}

/// The first `SCRLTHMB` name inside `rect`.
fn thumb_in(layout: &Layout, rect: &Node) -> Option<String> {
    layout
        .children(rect)
        .into_iter()
        .find_map(|c| hook_tag(layout, c, "SCRLTHMB").or_else(|| thumb_in(layout, c)))
}

/// How high the track of the bar inside `rect` is: its thumb's parent.
fn track_in(layout: &Layout, rect: &Node) -> Option<f32> {
    let inside = layout.children(rect);
    if inside
        .iter()
        .any(|c| hook_tag(layout, c, "SCRLTHMB").is_some())
    {
        return rect.size().map(|s| s[1]);
    }
    inside.into_iter().find_map(|c| track_in(layout, c))
}

/// How high the box `name` of `layout` is, and its bar's track. Another rect
/// can have the name too; the box is the one with the list (`SCRRHOOK`).
pub fn room_and_track(layout: &Layout, name: &str) -> (f32, Option<f32>) {
    let named: Vec<&Node> = layout
        .nodes
        .iter()
        .filter(|n| n.kind == moo3_data::layout::Kind::Rect && n.name.text() == name)
        .collect();
    let boxed = named
        .iter()
        .find(|n| hook_tag(layout, n, "SCRRHOOK").is_some());
    let rect = boxed.or(named.first()).copied();
    let room = rect.and_then(|n| n.size()).map_or(0.0, |s| s[1]);
    (room, rect.and_then(|n| track_in(layout, n)))
}

/// The first `SDYNTHMB` name inside `rect`: the thumb of a list that moves
/// by whole lines.
fn line_thumb_in(layout: &Layout, rect: &Node) -> Option<String> {
    layout
        .children(rect)
        .into_iter()
        .find_map(|c| hook_tag(layout, c, "SDYNTHMB").or_else(|| line_thumb_in(layout, c)))
}

/// As [`bar_name`], for a list that moves by whole lines in the box `name`,
/// which holds the list and the bar beside it.
pub fn line_bar_name(layout: &Layout, name: &str) -> Option<String> {
    let rect = layout
        .nodes
        .iter()
        .find(|n| n.kind == moo3_data::layout::Kind::Rect && n.name.text() == name)?;
    line_thumb_in(layout, rect).or_else(|| thumb_in(layout, rect))
}

/// The name of the scroll bar thumb in the box `name`, by which
/// [`View::thumbs`] and [`View::still`] place it, for a list whose rows
/// are laid out elsewhere.
pub fn bar_name(layout: &Layout, name: &str) -> Option<String> {
    let mut rects = layout
        .nodes
        .iter()
        .filter(|n| n.kind == moo3_data::layout::Kind::Rect);
    thumb_in(layout, rects.find(|n| n.name.text() == name)?)
}

thread_local! {
    /// The size of the rect being drawn's parent: a thumb's track.
    static TRACK: std::cell::Cell<[f32; 2]> = const { std::cell::Cell::new([0.0, 0.0]) };
    /// How the scrolling lists last drawn fit their boxes, by name.
    static SCROLLED: std::cell::RefCell<std::collections::BTreeMap<String, Fit>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// How the list `name` fitted its box when last drawn.
pub fn scrolled(name: &str) -> Option<Fit> {
    SCROLLED.with(|s| s.borrow().get(name).copied())
}

/// List `name` fits its box so: for one whose rows are laid out elsewhere,
/// and for tests with no painter.
pub fn drew_list(name: &str, fit: Fit) {
    SCROLLED.with(|s| s.borrow_mut().insert(name.to_owned(), fit));
}

/// List `name`'s bar after `by` presses of its arrow.
pub fn scroll_step(name: &str, bar: Bar, by: isize) -> Bar {
    scrolled(name).map_or(bar, |fit| bar.step(by, fit))
}

/// A scroll bar's arrows' size.
pub const SCROLL_ARROW: f32 = 15.0;

/// List `name`'s bar after a press `y` down it.
pub fn bar_pressed(y: f32, name: &str, bar: Bar) -> Bar {
    scrolled(name).map_or(bar, |fit| bar.press(y, fit))
}

/// How far a click at `y` down a vertical scroll bar `height` tall moves
/// a list of `total` lines or rows that shows `shown` from its `first`:
/// one by the arrows, a page by the track either side of the thumb,
/// nothing on the thumb, which is then held; while it is dragged
/// ([`crate::thumb`]), to where it is now. A step can go past either end.
pub fn bar_step(y: f32, height: f32, first: usize, total: usize, shown: usize) -> isize {
    if let Some([top, way]) = crate::thumb::dragged() {
        // At the track's foot the list is at its end, however few of its
        // last rows fit.
        let to = if top >= way {
            total as f32
        } else {
            (top / way * total.saturating_sub(shown) as f32).round()
        };
        return to as isize - first as isize;
    }
    if y < SCROLL_ARROW {
        return -1;
    }
    if y >= height - SCROLL_ARROW {
        return 1;
    }
    if total == 0 {
        return 0;
    }
    let page = shown.max(1) as isize;
    let track = (height - 2.0 * SCROLL_ARROW).max(1.0);
    // As the thumb is drawn: never shorter than it is wide.
    let long = (track * shown as f32 / total as f32)
        .max(SCROLL_ARROW)
        .min(track);
    let way = track - long;
    let top = (track * first as f32 / total as f32).min(way);
    let on = y - SCROLL_ARROW;
    if on < top {
        -page
    } else if on >= top + long {
        page
    } else {
        crate::thumb::grab(top, way);
        0
    }
}

/// The rect called `name` inside `rect`, and where it sits in `rect`.
fn find_inside<'a>(layout: &'a Layout, rect: &Node, name: &str) -> Option<(&'a Node, [f32; 2])> {
    let children = layout.children(rect);
    if let Some(c) = children.iter().find(|c| c.name.text() == name) {
        return Some((c, c.position().unwrap_or_default()));
    }
    children.into_iter().find_map(|c| {
        let (n, p) = find_inside(layout, c, name)?;
        let at = c.position().unwrap_or_default();
        Some((n, [at[0] + p[0], at[1] + p[1]]))
    })
}

/// Whether the scroll bar whose thumb is called `thumb` goes, arrows and
/// all, while everything fits: `0x40` in the thumb's flags (`0x706c10`).
pub fn bar_goes(layout: &Layout, thumb: &str) -> bool {
    layout.nodes.iter().any(|n| goes(n, thumb))
}

fn goes(hook: &Node, thumb: &str) -> bool {
    hook.class.text() == "SCRLTHMB"
        && hook
            .values
            .iter()
            .any(|v| matches!(v, Value::Tag(t) if t.text() == thumb))
        && hook
            .values
            .iter()
            .any(|v| matches!(v, Value::U8(flags) if flags & 0x40 != 0))
}

/// As [`bar_goes`], for the bar inside `rect`: the fleet panel's two boxes
/// call their thumbs the same.
fn bar_goes_in(layout: &Layout, rect: &Node, thumb: &str) -> bool {
    layout.hooks(rect).into_iter().any(|h| goes(h, thumb))
        || layout
            .children(rect)
            .into_iter()
            .any(|c| bar_goes_in(layout, c, thumb))
}

thread_local! {
    /// Whether a text box's cursor was laid out since [`caret_seen`] asked,
    /// and whether it is in the lit half of its blinking.
    static CARET_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CARET_LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Whether a text box with the focus was laid out since the last call.
pub fn caret_seen() -> bool {
    CARET_SEEN.with(|c| c.replace(false))
}

/// Shows or hides the cursor from the next laying out on: it blinks.
pub fn light_caret(lit: bool) {
    CARET_LIT.with(|c| c.set(lit));
}

/// A text box with the focus as it was last laid out: its place and size,
/// where its words start, the words, and their look.
#[derive(Debug, Clone)]
pub struct EditBox {
    at: [f32; 2],
    size: [f32; 2],
    pub from: f32,
    pub words: String,
    pub style: TextStyle,
}

impl EditBox {
    /// Whether `other` is this box, laid out at another time.
    pub fn same_place(&self, other: &EditBox) -> bool {
        (self.at, self.size) == (other.at, other.size)
    }

    pub fn contains(&self, q: [f32; 2]) -> bool {
        (0..2).all(|i| (self.at[i]..self.at[i] + self.size[i]).contains(&q[i]))
    }
}

thread_local! {
    static BOXES: std::cell::RefCell<Vec<EditBox>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The text boxes with the focus laid out since the last call. How far the
/// boxes not laid out since then were scrolled is forgotten.
pub fn take_boxes() -> Vec<EditBox> {
    WORDS_AT.with(|s| {
        s.borrow_mut().retain(|_, (_, seen)| std::mem::take(seen));
    });
    BOXES.with(|b| b.take())
}

thread_local! {
    /// How far each text box's words are scrolled, by the box's place, and
    /// whether it was laid out since [`take_boxes`].
    static WORDS_AT: std::cell::RefCell<std::collections::BTreeMap<[i32; 3], (f32, bool)>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// What [`WORDS_AT`] knows the text box `at`, `wide` by.
fn box_key(at: [f32; 2], wide: f32) -> [i32; 3] {
    [at[0], at[1], wide].map(|v| v.round() as i32)
}

/// How far to the left the words of a text box are drawn (`0x72fcf0`): no
/// farther than the cursor needs to show, and none for words that fit.
/// `cursor` is how wide the words before it are, `None` without the focus,
/// `long` how wide all are. The box keeps its place while the cursor moves
/// in what shows. Only words that start at the left scroll here: all the
/// game's boxes are so.
fn scroll_words(
    (at, size): ([f32; 2], [f32; 2]),
    (cursor, long): (Option<f32>, f32),
    style: &TextStyle,
) -> f32 {
    if style.align != Align::Left {
        return 0.0;
    }
    let key = box_key(at, size[0]);
    let was = WORDS_AT.with(|s| s.borrow().get(&key).map_or(0.0, |v| v.0));
    let room = size[0] - 2.0;
    let cursor = cursor.map(|c| c + style.inset);
    let long = long + style.inset;
    let step = |was: f32| {
        let by = match cursor {
            Some(c) if c < was => c,
            Some(c) if c > was + room => c - room,
            _ if long < was + room => long - room,
            _ => was,
        };
        by.max(0.0)
    };
    // The game does one step a frame: words cut short while scrolled go
    // to the cursor first and then back into view.
    let by = step(step(was));
    WORDS_AT.with(|s| s.borrow_mut().insert(key, (by, true)));
    by
}

fn note_box((at, size): ([f32; 2], [f32; 2]), from: f32, words: &str, style: &TextStyle) {
    let (words, style) = (words.to_owned(), style.clone());
    BOXES.with(|b| {
        b.borrow_mut().push(EditBox {
            at,
            size,
            from,
            words,
            style,
        });
    });
}

/// The ground of marked letters, from `left` to `right`, in the colour of
/// the boxes' hooks (`0x3e0`) and two down from the box's top (`0x72fcf0`).
fn mark(at: [f32; 2], size: [f32; 2], left: f32, right: f32) -> Placed {
    let [r, g, b] = colour_15(0x3e0);
    let mut image = Image::new(1, 1);
    image.rgba = vec![r, g, b, 255];
    Placed {
        image,
        at: [left, at[1] + 2.0],
        size: [(right - left).max(0.0), size[1] - 2.0],
    }
}

/// `words` without the marks a text box puts in them ([`CARET`],
/// [`MARK_FROM`], [`MARK_TO`]), those before the cursor, and those before
/// the marked letters and up to their end.
fn without_marks(words: String) -> (String, Option<String>, Option<[String; 2]>) {
    let marks = [CARET, MARK_FROM, MARK_TO];
    if !words.contains(marks) {
        return (words, None, None);
    }
    let before = |m: char| words.split_once(m).map(|(b, _)| b.replace(marks, ""));
    let ends = before(MARK_FROM).zip(before(MARK_TO));
    (
        words.replace(marks, ""),
        before(CARET),
        ends.map(|(a, b)| [a, b]),
    )
}

/// Where the words of a box start that has none.
fn text_starts(at: [f32; 2], size: [f32; 2], style: &TextStyle) -> f32 {
    match style.align {
        Align::Left => at[0] + style.inset,
        Align::Centre => at[0] + size[0] / 2.0,
        Align::Right => at[0] + size[0],
    }
}

/// The cursor of a text box as the original draws it (`0x72ea40`): a black
/// line as high as the text's rect `at`, `size` big, after the words
/// `before` it, or one in from the left with none, and never past the
/// rect's right edge. The box's words start at `from`.
fn caret(
    (at, size): ([f32; 2], [f32; 2]),
    from: f32,
    before: &str,
    style: &TextStyle,
    paint: &mut dyn Painter,
) -> Option<Placed> {
    CARET_SEEN.with(|c| c.set(true));
    if !CARET_LIT.with(std::cell::Cell::get) {
        return None;
    }
    let x = from + words_wide(before, style, paint).max(1.0);
    let mut image = Image::new(1, 1);
    image.rgba = vec![0, 0, 0, 255];
    Some(Placed {
        image,
        at: [x.min(at[0] + size[0] - 1.0), at[1]],
        size: [1.0, size[1]],
    })
}

/// How wide `words` are drawn, in the layout's own units.
fn words_wide(words: &str, style: &TextStyle, paint: &mut dyn Painter) -> f32 {
    let image = paint.text(words, style).filter(|_| !words.is_empty());
    image.map_or(0.0, |i| i.width as f32 / paint.scale())
}

/// The text box (`SRTXTEDT`) of `layout`, laid out at `origin`, under `p`:
/// how far `p` is into its text, and the text's style.
pub fn edit_at(layout: &Layout, origin: [f32; 2], p: [f32; 2]) -> Option<(f32, TextStyle)> {
    fn inside(l: &Layout, n: &Node, at: [f32; 2], p: [f32; 2]) -> Option<(f32, TextStyle)> {
        let pos = n.position().unwrap_or_default();
        let at = [at[0] + pos[0], at[1] + pos[1]];
        let size = n.size().unwrap_or_default();
        let on = (0..2).all(|k| (at[k]..at[k] + size[k]).contains(&p[k]));
        let hooks = l.hooks(n);
        let edit = hooks.iter().find(|h| h.class.text() == "SRTXTEDT");
        if let (true, Some(style)) = (on, edit.and_then(|h| TextStyle::of(h))) {
            let key = box_key(at, size[0]);
            let by = WORDS_AT.with(|s| s.borrow().get(&key).map_or(0.0, |v| v.0));
            return Some((p[0] - at[0] - style.inset + by, style));
        }
        let children = l.children(n);
        children.iter().find_map(|c| inside(l, c, at, p))
    }
    layout.roots().find_map(|r| inside(layout, r, origin, p))
}

/// How many letters of `words` lie left of `x` in a text box, to the
/// nearest gap between two (`0x72f0a0`).
pub fn letters_before(words: &str, x: f32, style: &TextStyle, paint: &mut dyn Painter) -> usize {
    let mut before = 0.0;
    for (i, (at, c)) in words.char_indices().enumerate() {
        let wide = words_wide(&words[..at + c.len_utf8()], style, paint);
        if x < (before + wide) / 2.0 {
            return i;
        }
        before = wide;
    }
    words.chars().count()
}

/// A box with a scrolling list (`SCRRHOOK`) the view scrolls: draws the
/// list's lines or rows that fit, from the first the view asks for, and
/// gives back the view for the box's insides, the list left out and its
/// thumb placed. A box the view says nothing about has nothing in it
/// ([`empty_box`]).
fn scroll_box(
    layout: &Layout,
    (rect, path): (&Node, &str),
    at: [f32; 2],
    size: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) -> Option<View> {
    let name = hook_tag(layout, rect, "SCRRHOOK")?;
    let Some(&bar) = view.scroll.get(&name) else {
        return empty_box(layout, rect, view);
    };
    // The list is a child of the box, or deeper inside a plain rect
    // (Start New Game's race blurb, in a rect of its own inside the box).
    let (list, lpos) = find_inside(layout, rect, &name)?;
    let lat = [at[0] + lpos[0], at[1] + lpos[1]];
    let room = size[1];
    // A box made higher has a track as much higher (`AUTOSIZE`).
    let grown = room - rect.size().map_or(room, |s| s[1]);
    let track = track_in(layout, rect).map(|t| t + grown);
    let fits = |tall| {
        let fit = Fit::new(room, tall);
        Fit {
            track: track.unwrap_or(fit.track).max(scroll_bar::WIDE),
            start: at[1],
            ..fit
        }
    };
    let from = out.len();
    let mut v = view.clone();
    v.hide.push(name.clone());
    let stacked = layout
        .hooks(list)
        .iter()
        .any(|h| h.class.text() == "AUTOSTCK");
    let tall = if stacked {
        let list_path = format!("{path}/{name}@{},{}", lpos[0], lpos[1]);
        stack_rows(
            layout,
            (list, &list_path),
            lat,
            (room, bar, &fits),
            view,
            paint,
            out,
        )
    } else {
        let lsize = view
            .sizes
            .get(&name)
            .copied()
            .unwrap_or_else(|| list.size().unwrap_or_default());
        text_rows(
            layout,
            list,
            &name,
            (lat, lsize),
            (room, bar, &fits),
            view,
            paint,
            out,
        )
    };
    // Cut at the box's own edges, wherever in it the list starts.
    let drawn = out.split_off(from);
    out.extend(cut_to(drawn, at[1], room));
    let fit = fits(tall);
    if let Some(thumb) = thumb_in(layout, rect) {
        match placed_thumb(view, rect, &thumb) {
            Some(own) => {
                v.thumbs.insert(thumb, own);
            }
            None if fit.fits() => still_bar(layout, rect, thumb, &mut v),
            None => {
                v.thumbs.insert(thumb, bar.thumb(fit));
            }
        }
    }
    SCROLLED.with(|s| s.borrow_mut().insert(name, fit));
    Some(v)
}

/// Where `view` puts the thumb `thumb` of the box `rect`: by its box first
/// (`box/thumb`), where two share a name.
fn placed_thumb(view: &View, rect: &Node, thumb: &str) -> Option<[f32; 2]> {
    let own = format!("{}/{thumb}", rect.name.text());
    let at = view.thumbs.get(&own).or_else(|| view.thumbs.get(thumb));
    at.copied()
}

/// The view of a box whose bar `thumb` has nothing to scroll, be its list
/// empty or short: no thumb and greyed arrows, or no bar at all where its
/// thumb's flags have `0x40` (`0x706c10`).
fn still_bar(layout: &Layout, rect: &Node, thumb: String, view: &mut View) {
    if bar_goes_in(layout, rect, &thumb) {
        // The bar's parts are the box's children but the list.
        let parts = layout
            .children(rect)
            .into_iter()
            .filter(|c| c.name.text().is_empty());
        view.hide.extend(parts.map(|c| {
            let p = c.position().unwrap_or_default();
            format!("@{},{}", p[0], p[1])
        }));
    }
    view.still.push(thumb);
}

/// The view of a scrolling box that `view` gives no list: unless its thumb
/// is placed by itself, the box is empty ([`still_bar`]).
fn empty_box(layout: &Layout, rect: &Node, view: &View) -> Option<View> {
    let thumb = thumb_in(layout, rect)?;
    if placed_thumb(view, rect, &thumb).is_some() {
        return None;
    }
    let mut v = view.clone();
    still_bar(layout, rect, thumb, &mut v);
    Some(v)
}

/// A scrolling text where `bar` has it, cut to its box, `room` high; and how
/// tall the text says it is (`0x72bb00`), which can be a line more than its
/// words.
#[allow(clippy::too_many_arguments)]
fn text_rows(
    layout: &Layout,
    list: &Node,
    name: &str,
    (at, size): ([f32; 2], [f32; 2]),
    (room, bar, fits): (f32, Bar, &dyn Fn(f32) -> Fit),
    view: &View,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) -> f32 {
    let hooks = layout.hooks(list);
    let style = hooks
        .iter()
        .find(|h| TEXT_HOOKS.contains(&h.class.text().as_str()))
        .and_then(|h| TextStyle::of(h));
    let (Some(mut style), Some(words)) = (style, view.texts.get(name)) else {
        return 0.0;
    };
    if view.dark.iter().any(|d| d == name) {
        style.colour = Some(TYPED_TEXT);
    }
    style.wrap = true;
    style.valign = Align::Left;
    let lines = text_lines(size, words, &style, paint);
    let tall = asked(lines.len(), &style);
    let up = bar.above(fits(tall));
    let mut drawn = Vec::new();
    let from = [at[0], at[1] - up];
    let lines = lines.into_iter().map(|i| (i, None)).collect();
    draw_lines(from, [size[0], room], lines, &style, paint, &mut drawn);
    out.extend(cut_to(drawn, at[1], room));
    tall
}

/// What of `drawn` shows in the `room` below `top`.
fn cut_to(drawn: Vec<Placed>, top: f32, room: f32) -> impl Iterator<Item = Placed> {
    let (lo, hi) = ([f32::MIN, top], [f32::MAX, top + room]);
    let cut = move |p| crate::image::clipped(p, lo, hi);
    drawn.into_iter().filter_map(cut)
}

/// How tall the rect `name`'s text says it is with `words` in it: a line is
/// as high as the font's points (`0x72d240`), and more than one line asks
/// for a line more (`0x72bb00`). The original sizes rows, lists and the
/// Master's notes box (`0x4ee2f0`) by it.
pub fn asked_height(layout: &Layout, name: &str, words: &str, paint: &mut dyn Painter) -> f32 {
    if words.trim().is_empty() {
        return 0.0;
    }
    let mut rects = layout
        .nodes
        .iter()
        .filter(|n| n.kind == moo3_data::layout::Kind::Rect);
    let Some(rect) = rects.find(|n| n.name.text() == name) else {
        return 0.0;
    };
    let hooks = layout.hooks(rect);
    let mut texts = hooks
        .iter()
        .filter(|h| TEXT_HOOKS.contains(&h.class.text().as_str()));
    let Some(style) = texts.find_map(|h| TextStyle::of(h)) else {
        return 0.0;
    };
    let width = rect.size().unwrap_or_default()[0];
    asked(
        text_lines([width, f32::MAX], words, &style, paint).len(),
        &style,
    )
}

/// What `lines` lines ask for ([`asked_height`]).
fn asked(lines: usize, style: &TextStyle) -> f32 {
    let lines = match lines {
        0 | 1 => 1,
        n => n + 1,
    };
    lines as f32 * style.size
}

/// How the text of the unnamed rect at `place` in its parent is written.
pub fn text_style(layout: &Layout, place: [f32; 2]) -> Option<TextStyle> {
    let mut rects = layout.nodes.iter().filter(|n| {
        n.kind == moo3_data::layout::Kind::Rect
            && n.name.text().is_empty()
            && n.position() == Some(place)
    });
    rects.find_map(|n| {
        let hooks = layout.hooks(n);
        hooks.iter().find_map(|h| TextStyle::of(h))
    })
}

/// A scrolling stack of rows (`AUTOSTCK`), each as tall as its texts need:
/// where `bar` has them, cut to their box, `room` high; and how tall they
/// are together.
#[allow(clippy::too_many_arguments)]
fn stack_rows(
    layout: &Layout,
    (list, path): (&Node, &str),
    at: [f32; 2],
    (room, bar, fits): (f32, Bar, &dyn Fn(f32) -> Fit),
    view: &View,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) -> f32 {
    let flowed = view.flowed.contains(&list.name.text());
    let k = paint.scale();
    let rows: Vec<&Node> = layout
        .children(list)
        .into_iter()
        .filter(|r| !hidden(layout, r, &r.name.text(), view))
        .collect();
    // Each row's height, and the heights its texts take.
    let mut heights = Vec::new();
    let mut grown = Vec::new();
    for row in &rows {
        let rname = row.name.text();
        let mut h = row.size().unwrap_or_default()[1];
        let mut sizes = Vec::new();
        let rpos = row.position().unwrap_or_default();
        let hooks = layout.hooks(row);
        let style = hooks
            .iter()
            .find(|h| TEXT_HOOKS.contains(&h.class.text().as_str()))
            .and_then(|h| TextStyle::of(h));
        if let (Some(words), Some(mut style)) = (view.texts.get(&rname), style) {
            style.wrap = true;
            let wide = row.size().unwrap_or_default()[0];
            // As tall as its words ask, whatever the layout gave it: a
            // technology's description (`0x458680`).
            h = asked(text_lines([wide, h], words, &style, paint).len(), &style);
            sizes.push((format!("{rname}@{},{}", rpos[0], rpos[1]), [wide, h]));
        }
        if flowed {
            h = 0.0;
        }
        for (i, c) in layout.children(row).into_iter().enumerate() {
            let cname = c.name.text();
            let cpos = c.position().unwrap_or_default();
            let csize = c.size().unwrap_or_default();
            let placed = format!("{cname}@{},{}", cpos[0], cpos[1]);
            let words = view
                .texts
                .get(&format!("{rname}//{placed}"))
                .or_else(|| view.texts.get(&format!("{rname}/{placed}")));
            let hooks = layout.hooks(c);
            let style = hooks
                .iter()
                .find(|h| TEXT_HOOKS.contains(&h.class.text().as_str()))
                .and_then(|h| TextStyle::of(h));
            let (Some(words), Some(mut style)) = (words, style) else {
                continue;
            };
            style.wrap = true;
            let lines = text_lines(csize, words, &style, paint);
            let step = paint.line_step(&style).or_else(|| paint.line_high(&style));
            let down = paint.sink(&style);
            let tall: f32 = lines
                .iter()
                .map(|i| step.unwrap_or(i.height as f32 / k))
                .sum();
            let tall = (tall + down.max(0.0)).max(csize[1]);
            h = match (flowed, i) {
                (false, _) => h.max(cpos[1] + tall),
                (true, 0) => csize[1],
                (true, _) => h + asked(lines.len(), &style),
            };
            sizes.push((placed, [csize[0], tall]));
        }
        heights.push(h);
        grown.push(sizes);
    }
    let tall = heights.iter().sum();
    let mut y = -bar.above(fits(tall));
    let mut drawn = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if y < room && y + heights[i] > 0.0 {
            let pos = row.position().unwrap_or_default();
            let mut v = view.clone();
            let name = format!("{}@{},{}", row.name.text(), pos[0], pos[1]);
            v.shift.insert(name, [0.0, y - pos[1]]);
            for (placed, s) in &grown[i] {
                v.sizes.insert(placed.clone(), *s);
            }
            place(layout, (row, path), at, &v, paint, &mut drawn);
        }
        y += heights[i];
    }
    out.extend(cut_to(drawn, at[1], room));
    tall
}

thread_local! {
    /// The panels the screens show from their tabs (`SMRTAPTR` targets),
    /// set by the game each frame ([`set_open_tabs`]).
    static OPEN_TABS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Says which tab panels are open (by layout name), so their tabs draw
/// pressed wherever they are laid out.
pub fn set_open_tabs(tabs: Vec<String>) {
    OPEN_TABS.with(|t| *t.borrow_mut() = tabs);
}

fn is_open_tab(target: &str) -> bool {
    OPEN_TABS.with(|t| t.borrow().iter().any(|o| o.eq_ignore_ascii_case(target)))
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
    /// The interface sound a press on it makes (see [`press_sound`]).
    pub press: &'static str,
    /// The sound the pointer makes moving onto it, if any (see
    /// [`rollover_sound`]).
    pub rollover: Option<&'static str>,
    /// Where it was laid out, before [`transform`] moved it onto the
    /// window: with its name, how [`set_lit`] picks it.
    pub local: [f32; 2],
    /// Whether it is a button whose picture lights under the pointer, and
    /// looks pressed while held ([`LIGHTS`]).
    pub lights: bool,
    /// Whether it goes on while held down ([`crate::held`]).
    pub repeats: bool,
    /// How high the track of its scroll bar is, for the box round a list
    /// and its bar (`SCRRHOOK`).
    pub track: Option<f32>,
    /// Whether it does its work when it is let go, not when it is pressed
    /// ([`WAITS`]).
    pub waits: bool,
}

impl Area {
    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.at[0]
            && p[1] >= self.at[1]
            && p[0] < self.at[0] + self.size[0]
            && p[1] < self.at[1] + self.size[1]
    }

    /// A row of a list ([`row`]), not a button.
    pub fn is_row(&self) -> bool {
        self.waits && self.press.is_empty()
    }
}

/// The sound a press makes on a control with the hook `class`: each
/// control class names its sounds by event (vtable slot 44: event 0
/// rollover, 2 press, 6 open, 7 close), as codes `Moo3Sounds.txt` turns
/// into files. Buttons (`0x734ad0`) press with `BTTNDOWN`, the panel
/// tabs (`tSmartApertureButtonAuto`, `0x736c80`) with `APRTDOWN`, the
/// lesser accordion's buttons (`0x729340`) with `ACRDDOWN`, the radio
/// buttons (`0x700d50`) with `RBTNDOWN` and the drop-down menus
/// (`0x6fed60`, `0x725820`) open with `DDWNOPEN`. See
/// `docs/reverse-engineering/ui-layouts.md`, interface sounds.
pub fn press_sound(class: &str) -> &'static str {
    match class {
        "SMRTAPTR" => "aperbutmsedwnA",
        "SMVALBTN" => "radbutselectC",
        "LSACRBTN" => "accordmsedwn",
        "DDMENUTX" => "pulldwnact",
        _ => "butmsedwn",
    }
}

/// The sound the pointer makes moving onto a control with the hook
/// `class` (event 0): `BTTNROVR` for the callback and thumb buttons,
/// `APRTROVR` for the panel tabs. The drop-down menus, the lesser
/// accordion and the radio buttons make none.
pub fn rollover_sound(class: &str) -> Option<&'static str> {
    match class {
        "SMRTAPTR" => Some("aperbutroll"),
        "CALBKATO" | "CALBKI32" | "SPCBKI32" | "TMADJBTN" => Some("butroll"),
        _ => None,
    }
}

thread_local! {
    /// The clickable rects of the layouts drawn since the last
    /// [`begin_shown`]: those laid out but not yet moved onto the window,
    /// and those that have been (by [`transform`]).
    static SHOWN: std::cell::RefCell<(Vec<Area>, Vec<Area>)> = const {
        std::cell::RefCell::new((Vec::new(), Vec::new()))
    };
}

/// A control's help text (`SRMOVRTX`): its place, and the words or their
/// key in the string tables (`wsHelpText.txt`), which wins.
#[derive(Debug, Clone, PartialEq)]
pub struct Help {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub words: String,
    pub key: Option<String>,
    /// Not help, but a box to type in (`SRTXTEDT`).
    pub types: bool,
    /// The part of the window it can be met in, its first and last corner:
    /// a list's box for what is in its rows ([`clip_helps`]).
    pub within: [[f32; 2]; 2],
}

/// [`Help::within`] of a control nothing cuts.
pub const UNCUT: [[f32; 2]; 2] = [[f32::NEG_INFINITY; 2], [f32::INFINITY; 2]];

thread_local! {
    /// The controls with help drawn since the last [`begin_shown`], kept as
    /// `SHOWN` keeps the clickable ones. One with no words is a panel's
    /// cover ([`cover`]).
    static HELPS: std::cell::RefCell<(Vec<Help>, Vec<Help>)> = const {
        std::cell::RefCell::new((Vec::new(), Vec::new()))
    };
}

/// The help of the control on top at `p` (in the window), if any.
pub fn help_under(p: [f32; 2]) -> Option<Help> {
    helps_under(p).into_iter().next()
}

/// The help of every control at `p` (in the window), the one on top first:
/// a tick box, then the list it is in. Nothing under a panel's cover.
pub fn helps_under(p: [f32; 2]) -> Vec<Help> {
    HELPS.with(|s| {
        s.borrow()
            .1
            .iter()
            .rev()
            .filter(|h| !h.types && h.contains(p))
            .take_while(|h| !h.covers())
            .cloned()
            .collect()
    })
}

/// Whether the control with this help is still on the screen.
pub fn help_shown(help: &Help) -> bool {
    HELPS.with(|s| s.borrow().1.contains(help))
}

/// How many controls with help were laid out since the last
/// [`transform`], for [`clip_helps`].
pub fn helps_laid() -> usize {
    HELPS.with(|s| s.borrow().0.len())
}

/// The help laid out after the first `from` is in a list's rows: the
/// pointer meets it only between the corners `lo` and `hi`, where the rows
/// show.
pub fn clip_helps(from: usize, lo: [f32; 2], hi: [f32; 2]) {
    HELPS.with(|s| {
        for h in s.borrow_mut().0.iter_mut().skip(from) {
            for i in 0..2 {
                h.within[0][i] = h.within[0][i].max(lo[i]);
                h.within[1][i] = h.within[1][i].min(hi[i]);
            }
        }
    });
}

impl Help {
    fn contains(&self, p: [f32; 2]) -> bool {
        let [lo, hi] = self.within;
        (0..2).all(|i| {
            let (from, to) = (
                self.at[i].max(lo[i]),
                (self.at[i] + self.size[i]).min(hi[i]),
            );
            p[i] >= from && p[i] < to
        })
    }

    /// Whether it hides what is under it ([`cover`]).
    fn covers(&self) -> bool {
        !self.types && self.key.is_none() && self.words.is_empty()
    }
}

/// Whether a box to type in is at `p` (in the window), with no panel over
/// it.
pub fn types_under(p: [f32; 2]) -> bool {
    HELPS.with(|s| {
        s.borrow()
            .1
            .iter()
            .rev()
            .find(|h| (h.types || h.covers()) && h.contains(p))
            .is_some_and(|h| h.types)
    })
}

/// Notes the help of `rect` and everything inside it.
fn note_help(layout: &Layout, rect: &Node, origin: [f32; 2], view: &View) {
    let name = rect.name.text();
    let gone = hidden(layout, rect, &name, view) && !view.drawn.contains(&name);
    if gone || view.stills.contains(&name) {
        return;
    }
    let at = place_of(rect, &name, origin, view);
    let pos = rect.position().unwrap_or_default();
    let spot = format!("{name}@{},{}", pos[0], pos[1]);
    let set = view.helps.get(&spot).or_else(|| view.helps.get(&name));
    let own = view.help_words.get(&spot);
    let own = own.or_else(|| view.help_words.get(&name));
    if set.is_some() || own.is_some() {
        let help = Help {
            at,
            size: rect.size().unwrap_or_default(),
            words: own.cloned().unwrap_or_default(),
            key: set.filter(|k| !k.is_empty()).cloned(),
            types: false,
            within: UNCUT,
        };
        if !help.covers() {
            HELPS.with(|s| s.borrow_mut().0.push(help));
        }
    }
    for hook in layout.hooks(rect) {
        let types = hook.class.text() == "SRTXTEDT";
        if types {
            HELPS.with(|s| {
                s.borrow_mut().0.push(Help {
                    at,
                    size: rect.size().unwrap_or_default(),
                    words: String::new(),
                    key: None,
                    types,
                    within: UNCUT,
                });
            });
        }
        if hook.class.text() != "SRMOVRTX" || set.is_some() || own.is_some() {
            continue;
        }
        let words = hook.values.get(3).and_then(Value::as_str);
        let help = Help {
            at,
            size: rect.size().unwrap_or_default(),
            words: words.unwrap_or_default().to_owned(),
            key: hook.values.get(4).and_then(string_key),
            types: false,
            within: UNCUT,
        };
        if help.key.is_some() || !help.words.is_empty() {
            HELPS.with(|s| s.borrow_mut().0.push(help));
        }
    }
    for child in layout.children(rect) {
        note_help(layout, child, at, view);
    }
}

/// How much room a help box makes for so many lines of `points` high: one
/// line more than they are. Measured on the original's boxes of 3, 4 and 5
/// lines: 44, 55 and 66 pixels at 11 points.
fn help_tall(lines: usize, points: f32) -> f32 {
    (lines + 1) as f32 * points
}

/// How much wider than it is drawn a help box's text is taken to be when its
/// height is asked for, so some boxes have no room for a line more. Measured:
/// any 3 to 7 pixels give the heights of 26 boxes of the original, 0 is a line
/// too tall for 3 of them. Why it is so was not found in the code.
const HELP_WIDER: f32 = 5.0;

/// The help box of `layout` ([`crate::help_text::LAYOUT`]) with `words` in
/// it (`0x41aed0`): as tall as they need, and twice as wide for its text
/// when they would be over twice its height. `place` says where a box of a
/// size goes, and whether its picture is turned left to right and upside
/// down.
pub fn help_box(
    layout: &Layout,
    words: &str,
    place: impl Fn([f32; 2]) -> ([f32; 2], [bool; 2]),
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    let parts = areas(layout, [0.0, 0.0], &View::default());
    let (Some(whole), Some(text)) = (
        parts.first(),
        parts.iter().find(|a| a.name == "TextRect").cloned(),
    ) else {
        return out;
    };
    let rects = || {
        let rect = |n: &&Node| n.kind == moo3_data::layout::Kind::Rect;
        layout.nodes.iter().filter(rect)
    };
    let style = rects()
        .find(|n| n.name.text() == "TextRect")
        .and_then(|n| layout.hooks(n).into_iter().find_map(TextStyle::of));
    let Some(mut style) = style else {
        return out;
    };
    style.wrap = true;
    let mut lines = |width: f32| {
        let lines = text_lines([width, f32::MAX], words, &style, paint);
        let asked = broken_lines([width + HELP_WIDER, f32::MAX], words, &style, paint);
        (lines, help_tall(asked.len(), style.size))
    };
    let [mut w, mut h] = text.size;
    let (mut shown, mut tall) = lines(w);
    if tall > h {
        if tall > 2.0 * h {
            w *= 2.0;
            (shown, tall) = lines(w);
        }
        h = tall;
    }
    let more = [w - text.size[0], h - text.size[1]];
    let size = [whole.size[0] + more[0], whole.size[1] + more[1]];
    let (at, [across, down]) = place(size);
    for part in &parts {
        let tile = rects().find(|n| n.name.text() == part.name).and_then(|n| {
            let hooks = layout.hooks(n);
            hooks
                .into_iter()
                .find(|h| h.class.text() == "SMSTTILE")
                .map(|h| (picture_name(h), h.name.text() == "HelpTxtG"))
        });
        let Some((Some(name), turns)) = tile else {
            continue;
        };
        let Some(mut picture) = paint.picture(name) else {
            continue;
        };
        if turns && across {
            picture = picture.mirrored();
        }
        if turns && down {
            picture = picture.flipped();
        }
        let d = [part.at[0] - whole.at[0], part.at[1] - whole.at[1]];
        let to = [at[0] + d[0], at[1] + d[1]];
        out.extend(Placed::nine_slice(&picture, to, size));
    }
    let to = [
        at[0] + text.at[0] - whole.at[0],
        at[1] + text.at[1] - whole.at[1],
    ];
    let shown = shown.into_iter().map(|i| (i, None)).collect();
    draw_lines(to, [w, h], shown, &style, paint, &mut out);
    out
}

/// Forget the rects drawn before: the screen is being drawn again.
pub fn begin_shown() {
    crate::dropdown::begin();
    crate::held::begin();
    HELPS.with(|s| {
        let mut s = s.borrow_mut();
        s.0.clear();
        s.1.clear();
    });
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        s.0.clear();
        s.1.clear();
    });
}

/// The clickable rect on top at `p` (in the window) of those last drawn.
/// A panel drawn over others ([`cover`]) hides what is under it.
///
/// A row of a list ([`row`]) gives way to a button at the same place, in
/// whatever order they were drawn.
pub fn shown_under(p: [f32; 2]) -> Option<Area> {
    SHOWN.with(|s| {
        let s = s.borrow();
        let mut row = None;
        for a in s.1.iter().rev().filter(|a| a.contains(p)) {
            match (a.clickable, a.is_row()) {
                (false, _) => break,
                (true, true) => row = row.or(Some(a)),
                (true, false) => return Some(a.clone()),
            }
        }
        row.cloned()
    })
}

/// A row of a list at `at`, for [`shown_in`]. The original's rows are picked
/// as the button is let go on the one it went down on, and most look no
/// different till then. The pick makes the sound, not the press.
pub fn row(name: &str, at: [f32; 2], size: [f32; 2]) -> Area {
    Area {
        name: name.to_owned(),
        at,
        size,
        opens: None,
        clickable: true,
        label: String::new(),
        press: "",
        rollover: None,
        local: at,
        lights: false,
        repeats: false,
        track: None,
        waits: true,
    }
}

/// Notes the row `name` of the list in `area`, as [`shown_in`] does.
pub fn row_shown(name: &str, at: [f32; 2], size: [f32; 2], area: &Area) {
    shown_in(area.at, area.size, [row(name, at, size)]);
}

/// The light on the row `name` at `at` with the pointer on it.
pub fn row_light(
    name: &str,
    at: [f32; 2],
    size: [f32; 2],
    paint: &mut dyn Painter,
) -> Option<Placed> {
    let image = paint.picture("c4white_semi").filter(|_| is_lit(name, at))?;
    Some(Placed { image, at, size })
}

/// Something in a row that works at the press: a slider.
pub fn at_once(name: &str, at: [f32; 2], size: [f32; 2]) -> Area {
    Area {
        press: "butmsedwn",
        waits: false,
        ..row(name, at, size)
    }
}

/// Notes `areas`, a list's rows and what is in them, for the pointer to
/// find as far as the list's box shows them, `size` large at `at`.
pub fn shown_in(at: [f32; 2], size: [f32; 2], areas: impl IntoIterator<Item = Area>) {
    shown(areas.into_iter().filter_map(|mut a| {
        for i in 0..2 {
            let end = (a.at[i] + a.size[i]).min(at[i] + size[i]);
            a.at[i] = a.at[i].max(at[i]);
            a.size[i] = end - a.at[i];
        }
        (a.size[0] > 0.0 && a.size[1] > 0.0).then_some(a)
    }));
}

/// What was drawn shows no help boxes.
pub fn forget_help() {
    HELPS.with(|h| *h.borrow_mut() = Default::default());
}

/// Rects drawn by hand, not by [`lay_out`]: the pointer finds the
/// clickable ones among them.
pub fn shown(areas: impl IntoIterator<Item = Area>) {
    let clickable = areas.into_iter().filter(|a| a.clickable);
    SHOWN.with(|s| s.borrow_mut().0.extend(clickable));
}

/// A modal panel (LOAD GAME, GAME OPTIONS) is about to be drawn over
/// what was drawn before: the pointer finds nothing of that any more, so
/// no button behind the panel lights, as in the original, where the
/// screen under a popup takes no input.
pub fn cover() {
    cover_rect([-1.0e5, -1.0e5], [2.0e5, 2.0e5]);
}

/// A panel is about to be drawn at `at` over a screen that stays in use
/// round it: under the panel the pointer finds neither the screen's buttons
/// nor their help.
pub fn cover_rect(at: [f32; 2], size: [f32; 2]) {
    let all = Area {
        name: String::new(),
        at,
        size,
        opens: None,
        clickable: false,
        label: String::new(),
        press: "butmsedwn",
        rollover: None,
        local: at,
        lights: false,
        repeats: false,
        track: None,
        waits: false,
    };
    crate::held::cover_rect(at, size);
    HELPS.with(|s| {
        s.borrow_mut().0.push(Help {
            at: all.at,
            size: all.size,
            words: String::new(),
            key: None,
            types: false,
            within: UNCUT,
        });
    });
    SHOWN.with(|s| s.borrow_mut().0.push(all));
}

thread_local! {
    /// The button under the pointer: its name and where it was laid out.
    static LIT: std::cell::RefCell<Option<(String, [f32; 2])>> = const {
        std::cell::RefCell::new(None)
    };
}

/// Light the button `area` (or none) when screens are next drawn; whether
/// that changes what is lit.
pub fn set_lit(area: Option<&Area>) -> bool {
    let lit = area.filter(|a| a.lights).map(|a| (a.name.clone(), a.local));
    LIT.with(|l| {
        let mut l = l.borrow_mut();
        let changed = *l != lit;
        *l = lit;
        changed
    })
}

/// The name of the button under the pointer, if one is lit.
pub fn lit_name() -> Option<String> {
    LIT.with(|l| l.borrow().as_ref().map(|(n, _)| n.clone()))
}

pub fn is_lit(name: &str, at: [f32; 2]) -> bool {
    LIT.with(|l| {
        l.borrow().as_ref().is_some_and(|(n, a)| {
            n == name && (a[0] - at[0]).abs() < 0.5 && (a[1] - at[1]).abs() < 0.5
        })
    })
}

thread_local! {
    /// The button held down with the pointer on it, as [`LIT`].
    static HELD: std::cell::RefCell<Option<(String, [f32; 2])>> = const {
        std::cell::RefCell::new(None)
    };
}

/// The left button is down on `area` (or on none): it looks pressed when
/// screens are next drawn. Whether that changes how any looks.
pub fn set_held(area: Option<&Area>) -> bool {
    let held = area.filter(|a| a.lights).map(|a| (a.name.clone(), a.local));
    HELD.with(|h| {
        let mut h = h.borrow_mut();
        let changed = *h != held;
        *h = held;
        changed
    })
}

/// A button by its name and where it was laid out.
type Spot = (String, [f32; 2]);

/// The buttons that are lit and held down, for pictures that are kept.
pub fn lit_and_held() -> [Option<Spot>; 2] {
    [
        LIT.with(|l| l.borrow().clone()),
        HELD.with(|h| h.borrow().clone()),
    ]
}

fn is_held(name: &str, at: [f32; 2]) -> bool {
    HELD.with(|h| {
        h.borrow().as_ref().is_some_and(|(n, a)| {
            n == name && (a[0] - at[0]).abs() < 0.5 && (a[1] - at[1]).abs() < 0.5
        })
    })
}

/// The frame a button at rest shows: up, lit under the pointer, or pressed
/// while it is held down (`0x7344f0`, `0x734550`).
fn look(name: &str, at: [f32; 2]) -> u32 {
    match (is_held(name, at), is_lit(name, at)) {
        (true, _) => 2,
        (_, lit) => u32::from(lit),
    }
}

/// The sounds a panel tab makes as its panel opens and closes (events 6
/// and 7: `APRTOPEN`, `APRTCLSE`).
pub const PANEL_OPENS: &str = "aperopen";
pub const PANEL_CLOSES: &str = "aperclose";
/// The sounds of a folding heading's panel as it begins to unfold or to
/// fold (`ACRDOPEN`, `ACRDCLSE`).
pub const HEADING_OPENS: &str = "accordrollA";
pub const HEADING_CLOSES: &str = "accordrollB";

thread_local! {
    /// The press sound of the last control [`hit`] found, for the window
    /// to play once the click is handled.
    static PRESSED: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// The sound a pick in a list makes (`QLSTSLCT`, which the original's
/// screens play when an item of one of their lists is picked).
pub const LIST_PICK: &str = "quelistselect";

/// A click picked something other than a control (a list's row): it
/// sounds `sound` instead.
pub fn set_pressed(sound: &'static str) {
    PRESSED.with(|p| p.set(Some(sound)));
}

/// The press sound of the control the last [`hit`] found, emptied.
pub fn take_pressed() -> Option<&'static str> {
    PRESSED.with(|p| p.take())
}

/// Hooks that make a rect react to clicks.
const CLICKABLE: &[&str] = &[
    "SMRTAPTR", "CALBKATO", "CALBKI32", "SMVALBTN", "TMADJBTN", "VLSPNBTN", "SPCBKI32", "DDMENUTX",
    "LSACRBTN",
];

/// Those whose picture lights under the pointer and looks pressed while the
/// button is down on them. Check boxes and radio buttons (`SMVALBTN`) have
/// no such frames.
const LIGHTS: &[&str] = &[
    "SMRTAPTR", "CALBKATO", "CALBKI32", "TMADJBTN", "VLSPNBTN", "SPCBKI32", "DDMENUTX", "LSACRBTN",
];

/// Those that do their work when the button is let go on them (slot 22,
/// from `0x7336d0`; the check boxes' `0x700c80`). The arrows and the
/// drop-downs do it at the press.
const WAITS: &[&str] = &["SMRTAPTR", "CALBKATO", "CALBKI32", "LSACRBTN", "SMVALBTN"];

fn collect(layout: &Layout, rect: &Node, origin: [f32; 2], view: &View, out: &mut Vec<Area>) {
    let name = rect.name.text();
    if hidden(layout, rect, &name, view) {
        return;
    }
    let at = place_of(rect, &name, origin, view);
    let mut area = Area {
        name,
        at,
        size: rect.size().unwrap_or_default(),
        opens: None,
        clickable: false,
        label: label(layout, rect),
        press: "butmsedwn",
        rollover: None,
        local: at,
        lights: false,
        repeats: false,
        track: None,
        waits: false,
    };
    for hook in layout.hooks(rect) {
        let class = hook.class.text();
        if class == "SMRTAPTR" {
            // Its button picture, then the layout it opens (field 6) and
            // the rect that layout goes into.
            area.opens = match hook.values.get(6) {
                Some(Value::Str(t)) if !t.is_empty() => Some(t.clone()),
                _ => None,
            };
        }
        if CLICKABLE.contains(&class.as_str()) {
            area.clickable = true;
            area.press = press_sound(&class);
            area.rollover = rollover_sound(&class);
            area.repeats = crate::held::Waits::of(hook).is_some();
        }
        // A tab lights too while its panel is shut (`0x7371e0`).
        area.lights |= LIGHTS.contains(&class.as_str());
        area.waits |= WAITS.contains(&class.as_str());
        if class == "SCRRHOOK" {
            area.track = track_in(layout, rect);
        }
    }
    if view.idle.contains(&area.name) {
        (area.clickable, area.lights, area.rollover) = (false, false, None);
    }
    // A greyed button takes no press at all, so none waits.
    let pos = rect.position().unwrap_or_default();
    let set = view
        .buttons
        .get(&format!("{}@{},{}", area.name, pos[0], pos[1]))
        .or_else(|| view.buttons.get(&area.name));
    area.waits &= area.clickable && set != Some(&3);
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

/// `rect` and every rect inside it, as [`lay_out_node_at`] places them.
pub fn node_areas(layout: &Layout, rect: &Node, at: [f32; 2], view: &View) -> Vec<Area> {
    let mut out = Vec::new();
    let pos = rect.position().unwrap_or_default();
    collect(
        layout,
        rect,
        [at[0] - pos[0], at[1] - pos[1]],
        view,
        &mut out,
    );
    out
}

/// The clickable rect on top at `p`.
pub fn hit(areas: &[Area], p: [f32; 2]) -> Option<&Area> {
    let found = areas.iter().rev().find(|a| a.clickable && a.contains(p));
    if let Some(a) = found {
        PRESSED.with(|s| s.set(Some(a.press)));
        crate::held::hit(a.at, a.size, a.repeats);
    }
    found
}

/// Moves and scales laid-out pictures: `scale` times bigger, from `origin`.
/// The clickable rects laid out since the last call go the same way.
pub fn transform(placed: &mut [Placed], scale: f32, origin: [f32; 2]) {
    for p in placed {
        p.at = [origin[0] + p.at[0] * scale, origin[1] + p.at[1] * scale];
        p.size = [p.size[0] * scale, p.size[1] * scale];
    }
    crate::held::transform(scale, origin);
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let moved: Vec<Area> =
            s.0.drain(..)
                .map(|mut a| {
                    a.at = [origin[0] + a.at[0] * scale, origin[1] + a.at[1] * scale];
                    a.size = [a.size[0] * scale, a.size[1] * scale];
                    a
                })
                .collect();
        s.1.extend(moved);
    });
    HELPS.with(|s| {
        let mut s = s.borrow_mut();
        let mut moved = std::mem::take(&mut s.0);
        for h in &mut moved {
            h.at = [origin[0] + h.at[0] * scale, origin[1] + h.at[1] * scale];
            h.size = [h.size[0] * scale, h.size[1] * scale];
            h.within = h.within.map(|c| [0, 1].map(|i| origin[i] + c[i] * scale));
        }
        s.1.append(&mut moved);
    });
}

/// Every picture and text of a layout, in drawing order, with its top-left
/// rect at `origin`.
pub fn lay_out(
    layout: &Layout,
    origin: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    shown(areas(layout, origin, view));
    lay_out_pictures(layout, origin, view, paint)
}

/// The same for a line of a list whose box goes from `top` to `foot`: the
/// pointer finds only what of it shows there. The pictures are not cut.
pub fn lay_out_line(
    layout: &Layout,
    origin: [f32; 2],
    view: &View,
    [top, foot]: [f32; 2],
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let wide = 1.0e5;
    let (at, size) = ([-wide, top], [2.0 * wide, foot - top]);
    shown_in(at, size, areas(layout, origin, view));
    lay_out_pictures(layout, origin, view, paint)
}

fn lay_out_pictures(
    layout: &Layout,
    origin: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    for root in layout.roots() {
        place(layout, (root, ""), origin, view, paint, &mut out);
        note_help(layout, root, origin, view);
    }
    out
}

/// The rect called `name` (the first of that name) and everything inside
/// it, laid out where it sits in the whole layout at `origin`: for drawing
/// one part again on top of something else.
pub fn lay_out_rect(
    layout: &Layout,
    name: &str,
    origin: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    let Some(at) = areas(layout, origin, view)
        .into_iter()
        .find(|a| a.name == name)
        .map(|a| a.at)
    else {
        return out;
    };
    let Some(rect) = layout
        .nodes
        .iter()
        .find(|n| n.kind == moo3_data::layout::Kind::Rect && n.name.text() == name)
    else {
        return out;
    };
    let pos = rect.position().unwrap_or_default();
    let d = view.shift.get(name).copied().unwrap_or_default();
    let parent = [at[0] - pos[0] - d[0], at[1] - pos[1] - d[1]];
    place(layout, (rect, ""), parent, view, paint, &mut out);
    let mut parts = Vec::new();
    collect(layout, rect, parent, view, &mut parts);
    shown(parts);
    note_help(layout, rect, parent, view);
    out
}

/// The rect called `name` directly inside a rect called `parent`: for
/// layouts that name several rects alike, such as list rows' templates.
pub fn child_named<'a>(layout: &'a Layout, parent: &str, name: &str) -> Option<&'a Node> {
    layout
        .nodes
        .iter()
        .filter(|n| n.kind == moo3_data::layout::Kind::Rect && n.name.text() == parent)
        .find_map(|p| {
            layout
                .children(p)
                .into_iter()
                .find(|c| c.name.text() == name)
        })
}

/// `rect` and everything inside it with its corner at `at`: a list row's
/// template drawn once per row.
pub fn lay_out_node_at(
    layout: &Layout,
    rect: &Node,
    at: [f32; 2],
    view: &View,
    paint: &mut dyn Painter,
) -> Vec<Placed> {
    let mut out = Vec::new();
    let pos = rect.position().unwrap_or_default();
    place(
        layout,
        (rect, ""),
        [at[0] - pos[0], at[1] - pos[1]],
        view,
        paint,
        &mut out,
    );
    note_help(layout, rect, [at[0] - pos[0], at[1] - pos[1]], view);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use moo3_data::layout::{Kind, Tag};

    #[test]
    fn controls_press_with_their_own_sounds() {
        assert_eq!(press_sound("CALBKI32"), "butmsedwn");
        assert_eq!(press_sound("SMRTAPTR"), "aperbutmsedwnA");
        assert_eq!(press_sound("LSACRBTN"), "accordmsedwn");
        assert_eq!(press_sound("DDMENUTX"), "pulldwnact");
        assert_eq!(press_sound("SMVALBTN"), "radbutselectC");
        let tab = Area {
            name: "Tab".into(),
            at: [0.0, 0.0],
            size: [10.0, 10.0],
            opens: Some("Panel".into()),
            clickable: true,
            label: String::new(),
            press: press_sound("SMRTAPTR"),
            rollover: rollover_sound("SMRTAPTR"),
            local: [0.0, 0.0],
            lights: false,
            repeats: false,
            track: None,
            waits: false,
        };
        take_pressed();
        assert!(hit(std::slice::from_ref(&tab), [20.0, 20.0]).is_none());
        assert_eq!(take_pressed(), None);
        assert!(hit(std::slice::from_ref(&tab), [5.0, 5.0]).is_some());
        assert_eq!(take_pressed(), Some("aperbutmsedwnA"));
        assert_eq!(take_pressed(), None);
    }

    pub(crate) fn tag(s: &str) -> Tag {
        let mut b = [b' '; 8];
        b[8 - s.len()..].copy_from_slice(s.as_bytes());
        Tag(b)
    }

    pub(crate) fn rect(id: u32, links: [u32; 5], pos: [f32; 2], size: [f32; 2]) -> Node {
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

    pub(crate) fn hook(id: u32, owner: u32, next: u32, class: &str, v: Value) -> Node {
        Node {
            id,
            class: tag(class),
            name: tag(""),
            kind: Kind::Hook,
            values: vec![Value::U32(owner), Value::U32(0), Value::U32(next), v],
        }
    }

    pub(crate) fn text_hook(id: u32, owner: u32, words: &str, flags: u16, inset: u8) -> Node {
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

    #[test]
    fn texts_take_their_opacity() {
        let mut h = text_hook(2, 1, "Resolving", 2, 0);
        assert_eq!(text_opacity(&h), 1.0);
        // The combat scheduler's waiting panel (`SCHWAIT0`).
        h.values[9] = Value::U32(1_059_481_191);
        assert!((text_opacity(&h) - 0.65).abs() < 1e-6);
        // Pulsing (`0x1000`), it goes up to whole from there.
        assert!(pulse_opacity(&h) < 1.0);
        h.values[7] = Value::U16(0x1000);
        assert_eq!(pulse_opacity(&h), 1.0);
        // None, or 0 (a pulsing text's start), draws whole.
        h.values[9] = Value::U32(0);
        assert_eq!(text_opacity(&h), 1.0);
        h.values.truncate(9);
        assert_eq!(text_opacity(&h), 1.0);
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

    /// The game gives a colour to one picture (`+0x4c` of its hook), so a
    /// flag's white frame stays as it is, and the flag gives only how bright
    /// it is (`0x747280`): cthis's picture of HISTORY has 31 of 31 in the
    /// frame and 30 in the flag. A tile takes one by its picture's name.
    #[test]
    fn a_colour_is_for_one_picture_of_a_rect() {
        struct White;
        impl Painter for White {
            fn picture(&mut self, _: &str) -> Option<Image> {
                let mut p = Image::new(8, 8);
                p.rgba.fill(255);
                Some(p)
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
                None
            }
        }
        let mut flag = rect(1, [0, 0, 0, 0, 10], [0.0, 0.0], [22.0, 22.0]);
        flag.name = tag("Flag");
        let l = Layout {
            name: "Row".into(),
            flags: 0,
            nodes: vec![
                flag,
                hook(10, 1, 11, "SMSTTILE", Value::Str("edge".into())),
                hook(11, 1, 0, "BINFODSP", Value::Str("pflag".into())),
            ],
        };
        let drawn = |key: &str| {
            let mut view = View::default();
            view.tints.insert(key.into(), [0, 0, 255]);
            let placed = lay_out(&l, [0.0, 0.0], &view, &mut White);
            let first = |p: &Placed| [p.image.rgba[0], p.image.rgba[1], p.image.rgba[2]];
            let ends = [placed.first().unwrap(), placed.last().unwrap()];
            ends.map(first)
        };
        let (white, blue) = ([255; 3], [0, 0, 246]);
        assert_eq!(drawn("Flag"), [white, blue]);
        assert_eq!(drawn("Flag/edge"), [blue, white]);
    }

    /// A tile listed after a rect's pictures frames them; one listed before
    /// them, or after a radio group, lies under. Each picture can be set by
    /// its own name.
    #[test]
    fn a_tile_after_a_picture_goes_over_it() {
        struct Named(Vec<String>);
        impl Painter for Named {
            fn picture(&mut self, name: &str) -> Option<Image> {
                self.0.push(name.to_owned());
                Some(Image::new(8, 8))
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
                None
            }
        }
        let order = |hooks: [(&str, &str); 3]| {
            let mut icon = rect(1, [0, 0, 0, 0, 10], [0.0, 0.0], [32.0, 32.0]);
            icon.name = tag("Icon");
            let mut nodes = vec![icon];
            for (i, (class, picture)) in (0u32..).zip(hooks) {
                let next = if i < 2 { 11 + i } else { 0 };
                let mut h = hook(10 + i, 1, next, class, Value::Str(picture.into()));
                h.name = tag(["One", "Two", "Three"][i as usize]);
                nodes.push(h);
            }
            let l = Layout {
                name: "Row".into(),
                flags: 0,
                nodes,
            };
            let mut view = View::default();
            view.pictures.insert("Icon/Two".into(), "ship".into());
            let mut names = Named(Vec::new());
            lay_out(&l, [0.0, 0.0], &view, &mut names);
            names.0
        };
        let (picture, tile) = ("BINFODSP", "SMSTTILE");
        assert_eq!(
            order([(picture, "black"), (picture, ""), (tile, "frame")]),
            ["black", "ship", "frame"]
        );
        assert_eq!(
            order([(tile, "ground"), (picture, ""), (picture, "mark")]),
            ["ground", "ship", "mark"]
        );
    }

    /// A box 100 by 40 scrolling the text `List` (90 wide, 16-high lines),
    /// with a scroll bar track 10 wide down its right side and its thumb.
    fn scroll_box_layout(words: &str) -> Layout {
        let mut list = rect(2, [0, 1, 3, 0, 20], [0.0, 0.0], [90.0, 10.0]);
        list.name = tag("List");
        Layout {
            name: "Box".into(),
            flags: 0,
            nodes: vec![
                rect(1, [3, 0, 0, 0, 10], [0.0, 0.0], [100.0, 60.0]),
                hook(10, 1, 0, "SCRRHOOK", Value::Tag(tag("List"))),
                rect(3, [5, 1, 0, 2, 0], [90.0, 0.0], [10.0, 30.0]),
                rect(5, [0, 3, 0, 0, 51], [0.0, 0.0], [10.0, 0.0]),
                hook(51, 5, 50, "BMPDISP", Value::Str("frame".into())),
                hook(50, 5, 0, "SCRLTHMB", Value::Tag(tag("Thumb"))),
                list,
                text_hook(20, 2, words, 0x2a4, 3),
            ],
        }
    }

    /// A text box's cursor (`0x72ea40`): a line as high as the box, after
    /// the words before it; the mark itself is never drawn.
    #[test]
    fn a_text_box_with_the_focus_shows_a_line_that_blinks() {
        let mut l = panel("", 4);
        let edit = l.nodes.iter_mut().find(|n| n.class == tag("SRTEXT"));
        edit.unwrap().class = tag("SRTXTEDT");
        let draw = |words: &str| {
            let mut view = View::default();
            view.texts.insert("Label".into(), words.into());
            let placed = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
            let line = placed.iter().find(|p| p.size == [1.0, 40.0]);
            // The words' width: five a letter, the mark not counted.
            let wide = placed.iter().find(|p| p.at[0] == 123.0).map(|p| p.size[0]);
            (line.map(|p| p.at), wide)
        };
        caret_seen();
        assert_eq!(draw("abcd"), (None, Some(20.0)));
        assert!(!caret_seen());
        let marked = format!("ab{CARET}cd");
        assert_eq!(draw(&marked), (Some([133.0, 80.0]), Some(20.0)));
        assert!(caret_seen() && !caret_seen());
        // One in from the left with nothing before it, and kept in the box.
        assert_eq!(draw(&CARET.to_string()).0, Some([124.0, 80.0]));
        let long = format!("{}{CARET}", "w".repeat(30));
        assert_eq!(draw(&long).0, Some([178.0, 80.0]));
        // Its dark half: gone, but still there to blink.
        light_caret(false);
        assert_eq!(draw(&marked), (None, Some(20.0)));
        assert!(caret_seen());
        light_caret(true);
        // Marked letters: a green ground under them, and no line.
        take_boxes();
        let mut view = View::default();
        let marked = format!("a{CARET}{MARK_FROM}bc{MARK_TO}d");
        view.texts.insert("Label".into(), marked);
        let placed = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
        let green = |p: &Placed| p.image.rgba == [0, 255, 0, 255];
        let ground = placed.iter().position(green).unwrap();
        assert_eq!(placed[ground].at, [128.0, 82.0]);
        assert_eq!(placed[ground].size, [10.0, 38.0]);
        assert_eq!(placed[ground + 1].at[0], 123.0, "the words over it");
        assert!(!placed.iter().any(|p| p.size == [1.0, 40.0]));
        let boxes = take_boxes();
        assert_eq!((boxes[0].from, boxes[0].words.as_str()), (123.0, "abcd"));
        assert!(boxes[0].contains([130.0, 90.0]) && !boxes[0].contains([110.0, 90.0]));
        // A click finds the box and the nearest gap between two letters.
        let (x, style) = edit_at(&l, [0.0, 0.0], [132.0, 90.0]).unwrap();
        assert_eq!(x, 9.0);
        assert_eq!(letters_before("abcd", x, &style, &mut Fake), 2);
        assert_eq!(letters_before("abcd", 13.0, &style, &mut Fake), 3);
        assert_eq!(letters_before("abcd", 50.0, &style, &mut Fake), 4);
        assert!(edit_at(&l, [0.0, 0.0], [110.0, 60.0]).is_none());
    }

    /// Words longer than their text box (`0x72fcf0`): they scroll so that
    /// the cursor shows, and are cut at the edges only where the box's rect
    /// clips.
    #[test]
    fn long_words_scroll_in_their_text_box() {
        let mut l = panel("", 4);
        let edit = l.nodes.iter_mut().find(|n| n.class == tag("SRTEXT"));
        edit.unwrap().class = tag("SRTXTEDT");
        // The box is 60 wide from 120, its words start 3 in, 5 a letter.
        let draw = |l: &Layout, words: &str| {
            let mut view = View::default();
            view.texts.insert("Label".into(), words.into());
            let placed = lay_out(l, [0.0, 0.0], &view, &mut Fake);
            let line = placed.iter().find(|p| p.size == [1.0, 40.0]);
            let line = line.map(|p| p.at[0]);
            let text = placed.iter().rev().find(|p| p.size != [1.0, 40.0]);
            let boxes = take_boxes();
            let from = boxes.first().map(|b| b.from);
            (text.map(|p| (p.at[0], p.size[0])), line, from)
        };
        take_boxes();
        let w = |n: usize| "w".repeat(n);
        // The cursor at the end: two in from the right edge, and the words
        // run out of the box to the left.
        let end = format!("{}{CARET}", w(30));
        let shown = draw(&l, &end);
        assert_eq!(shown, (Some((28.0, 150.0)), Some(178.0), Some(28.0)));
        // A step back within what shows moves the cursor alone.
        let back = format!("{}{CARET}{}", w(25), w(5));
        assert_eq!(draw(&l, &back).1, Some(153.0));
        assert_eq!(draw(&l, &back).2, Some(28.0));
        // Without the focus they stay where they were.
        assert_eq!(draw(&l, &w(30)).0, Some((28.0, 150.0)));
        // A click there finds the letter that shows.
        let (x, _) = edit_at(&l, [0.0, 0.0], [153.0, 90.0]).unwrap();
        assert_eq!(x, 125.0);
        // Before the first letter that shows: that far back, no farther.
        let start = format!("{}{CARET}{}", w(10), w(20));
        assert_eq!(draw(&l, &start).2, Some(70.0));
        // Fewer words than fit are not scrolled.
        assert_eq!(draw(&l, &format!("{}{CARET}", w(4))).2, Some(123.0));
        // A box that clips cuts them at both edges.
        let label = l.nodes.iter_mut().find(|n| n.name.text() == "Label");
        let values = &mut label.unwrap().values;
        values.resize(22, Value::U32(0));
        values[20] = Value::U16(0x10);
        assert_eq!(draw(&l, &end).0, Some((120.0, 58.0)));
        assert_eq!(draw(&l, &back).0, Some((120.0, 58.0)));
        assert_eq!(draw(&l, &start).0, Some((120.0, 60.0)));
        // Forgotten once the box is gone.
        take_boxes();
        assert_eq!(draw(&l, &w(30)).0, Some((123.0, 57.0)));
    }

    #[test]
    fn a_scrolling_text_shows_what_fits_and_its_thumb_follows() {
        // Ten 35-wide words, two to a line: five lines of 16, which ask for
        // six, 96 in a box of 60. Its track of 30 has a thumb of 18.75, so
        // an arrow's five pixels are 16 of the 36 that do not show.
        let words = ["wwwwwww"; 10].join(" ");
        let l = scroll_box_layout("");
        let mut view = View::default();
        view.texts.insert("List".into(), words);
        let lines = |placed: &[Placed]| -> Vec<f32> {
            placed
                .iter()
                .filter(|p| p.size[0] > 10.0)
                .map(|p| p.at[1])
                .collect()
        };
        let thumb = |placed: &[Placed]| -> ([f32; 2], [f32; 2]) {
            let t = placed.iter().find(|p| p.at[0] == 90.0).unwrap();
            (t.at, t.size)
        };
        let mut draw = |bar: Bar| {
            view.scroll.insert("List".into(), bar);
            lay_out(&l, [0.0, 0.0], &view, &mut Fake)
        };
        let placed = draw(Bar::default());
        assert_eq!(lines(&placed), [0.0, 16.0, 32.0, 48.0]);
        let foot = placed.iter().rfind(|p| p.size[0] > 10.0).unwrap();
        assert_eq!(foot.size[1], 12.0, "the last is cut at the box's foot");
        assert_eq!(thumb(&placed), ([90.0, 0.0], [10.0, 18.75]));
        let fit = Fit::new(60.0, 96.0);
        assert_eq!(scrolled("List"), Some(fit));
        // One arrow; then past the end, with the blank line it asks for.
        let one = scroll_step("List", Bar::default(), 1);
        assert_eq!(one, bar_pressed(55.0, "List", Bar::default()));
        let placed = draw(one);
        assert_eq!(lines(&placed), [0.0, 16.0, 32.0, 48.0]);
        assert_eq!(thumb(&placed), ([90.0, 5.0], [10.0, 18.75]));
        let placed = draw(scroll_step("List", one, 9));
        assert_eq!(lines(&placed), [0.0, 12.0, 28.0]);
        assert_eq!(thumb(&placed), ([90.0, 11.25], [10.0, 18.75]));
    }

    /// A list a little way into its box is cut at the box's foot, not as far
    /// below it: a leader's description showed the tops of a sixth line under
    /// its box.
    #[test]
    fn a_list_set_into_its_box_is_cut_at_the_boxs_foot() {
        let mut l = scroll_box_layout("");
        let list = l.nodes.iter_mut().find(|n| n.name == tag("List")).unwrap();
        *list = rect(2, [0, 1, 3, 0, 20], [0.0, 13.0], [90.0, 10.0]);
        list.name = tag("List");
        let mut view = View::default();
        view.texts.insert("List".into(), ["wwwwwww"; 10].join(" "));
        view.scroll.insert("List".into(), Bar::default());
        let placed = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
        let lines: Vec<_> = placed.iter().filter(|p| p.size[0] > 10.0).collect();
        assert_eq!(lines[0].at[1], 13.0);
        let foot = lines.last().unwrap();
        assert_eq!([foot.at[1], foot.size[1]], [45.0, 15.0]);
    }

    /// A bar 130 tall has a track of 100, so 20 rows showing 5 have a thumb
    /// of 25 that goes 75 for the 15 rows below.
    #[test]
    fn a_dragged_thumb_moves_the_list_by_its_part_of_the_way() {
        let step = |first| bar_step(20.0, 130.0, first, 20, 5);
        assert_eq!(crate::thumb::press([0.0, 20.0], || step(0)), 0);
        for (down, first) in [(5.0, 1), (37.5, 8), (36.0, 7), (75.0, 20), (-9.0, 0)] {
            for now in [0, 6] {
                let mut by = 0;
                crate::thumb::again(down, || by = step(now));
                assert_eq!(now as isize + by, first, "{down} down from row {now}");
            }
        }
        crate::thumb::release();
        // The track pages, and its press holds nothing.
        let page = crate::thumb::press([0.0, 60.0], || bar_step(60.0, 130.0, 0, 20, 5));
        assert_eq!((page, crate::thumb::held()), (5, None));
    }

    /// A bar whose thumb the layout marks (`0x40` in its flags, the
    /// technology MATRIX's description) shows only when there is more than
    /// fits; one without the mark (the matrix's rows) then has no thumb.
    #[test]
    fn a_marked_scroll_bar_goes_when_all_its_words_fit() {
        let bar = |flags: u8, words: &str| {
            let mut l = scroll_box_layout("");
            let thumb = l.nodes.iter_mut().find(|n| n.class == tag("SCRLTHMB"));
            thumb.unwrap().values.insert(3, Value::U8(flags));
            let mut view = View::default();
            view.texts.insert("List".into(), words.into());
            view.scroll.insert("List".into(), Bar::default());
            let placed = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
            placed.iter().filter(|p| p.at[0] == 90.0).count()
        };
        let long = ["wwwwwww"; 10].join(" ");
        assert_eq!((bar(2, "short"), bar(66, "short")), (0, 0));
        assert_eq!((bar(2, &long), bar(66, &long)), (1, 1));
    }

    /// A bar with nothing to scroll has no thumb and greyed arrows, or goes
    /// where its layout marks it, be its list short, empty or one the view
    /// says nothing of (`0x706c10`): Personnel's lists with no spy in them,
    /// Technology's overview with nothing picked.
    #[test]
    fn a_bar_with_nothing_to_scroll_greys_its_arrows_or_goes() {
        /// Its pictures are four frames, each of its own number.
        struct Frames;
        impl Painter for Frames {
            fn picture(&mut self, name: &str) -> Option<Image> {
                let mut p = Image::new(4, 16);
                for (i, v) in p.rgba.iter_mut().enumerate() {
                    *v = (i / 64) as u8;
                }
                (name == "arrow").then_some(p)
            }
            fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image> {
                Fake.text(line, style)
            }
        }
        // The arrow's frame, and whether the thumb was drawn.
        let bar = |flags: u8, set: &dyn Fn(&mut View)| {
            let mut l = scroll_box_layout("");
            let thumb = l.nodes.iter_mut().find(|n| n.class == tag("SCRLTHMB"));
            thumb.unwrap().values.insert(3, Value::U8(flags));
            // The arrow is above the track.
            let track = l.nodes.iter_mut().position(|n| n.id == 3).unwrap();
            l.nodes[track] = rect(3, [5, 1, 0, 4, 0], [90.0, 15.0], [10.0, 30.0]);
            let list = l.nodes.iter_mut().position(|n| n.id == 2).unwrap();
            let name = l.nodes[list].name;
            l.nodes[list] = rect(2, [0, 1, 4, 0, 20], [0.0, 0.0], [90.0, 10.0]);
            l.nodes[list].name = name;
            let mut arrow = hook(41, 4, 0, "TMADJBTN", Value::Str("arrow".into()));
            arrow.values.push(Value::Tag(tag("Thumb")));
            l.nodes
                .extend([rect(4, [0, 1, 3, 2, 41], [90.0, 0.0], [10.0, 15.0]), arrow]);
            let mut view = View::default();
            set(&mut view);
            let at = |y: f32| move |p: &&Placed| p.at == [90.0, y];
            let arrows = lay_out(&l, [0.0, 0.0], &view, &mut Frames);
            let frame = arrows.iter().find(at(0.0)).map(|p| p.image.rgba[0]);
            let thumbs = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
            (frame, thumbs.iter().any(|p| at(15.0)(&p)))
        };
        let list = |words: String| {
            move |v: &mut View| {
                v.texts.insert("List".into(), words.clone());
                v.scroll.insert("List".into(), Bar::default());
            }
        };
        let long = list(["wwwwwww"; 10].join(" "));
        assert_eq!([bar(2, &long), bar(66, &long)], [(Some(0), true); 2]);
        let (short, none) = (list("short".into()), list(String::new()));
        let still: [&dyn Fn(&mut View); 3] = [&short, &none, &|_| {}];
        for set in still {
            assert_eq!(bar(2, set), (Some(3), false));
            assert_eq!(bar(66, set), (None, false));
        }
        // A list drawn apart from its box gives its thumb a place itself.
        let apart = |v: &mut View| {
            v.thumbs.insert("Thumb".into(), [0.0, 0.5]);
        };
        assert_eq!(bar(2, &apart), (Some(0), true));
    }

    /// RACE PICKS' details (`0x426650`): a row is its name's rect and its
    /// words as tall as they ask to be, a line more when they wrap, so two
    /// that would fit to the eye can need the bar.
    #[test]
    fn rows_as_tall_as_their_words_scroll_by_pixels() {
        let mut l = scroll_box_layout("");
        let named = |mut n: Node, name: &str| {
            n.name = tag(name);
            n
        };
        for n in &mut l.nodes {
            if n.class == tag("SCRLTHMB") {
                n.values.insert(3, Value::U8(66));
            }
        }
        l.nodes.retain(|n| ![1, 2, 3, 20].contains(&n.id));
        l.nodes.extend([
            rect(1, [3, 0, 0, 0, 10], [0.0, 0.0], [100.0, 90.0]),
            rect(3, [5, 1, 0, 2, 0], [90.0, 0.0], [10.0, 60.0]),
            named(rect(2, [100, 1, 3, 0, 20], [0.0; 2], [90.0, 70.0]), "List"),
            hook(20, 2, 0, "AUTOSTCK", Value::U8(1)),
        ]);
        for (i, y) in [(0, 0.0), (1, 35.0)] {
            let id = 100 + i * 10;
            let (last, next) = [(0, 110), (100, 0)][i as usize];
            let part = |k: u32, links, y| rect(id + k, links, [0.0, y], [90.0, 18.0]);
            l.nodes.extend([
                named(
                    rect(id, [id + 1, 2, last, next, 0], [0.0, y], [90.0, 35.0]),
                    &format!("Row{i}"),
                ),
                named(part(1, [0, id, 0, id + 2, id + 3], 0.0), "Name"),
                named(part(2, [0, id, id + 1, 0, id + 4], 17.0), "Words"),
                text_hook(id + 3, id + 1, "", 0x2a4, 3),
                text_hook(id + 4, id + 2, "", 0x2a4, 3),
            ]);
        }
        let draw = |words: &str, bar: Bar| {
            let mut view = View::default();
            view.scroll.insert("List".into(), bar);
            view.flowed.push("List".into());
            for (row, words) in [("Row0", "short"), ("Row1", words)] {
                view.texts.insert(format!("{row}//Name@0,0"), "name".into());
                view.texts
                    .insert(format!("{row}//Words@0,17"), words.into());
            }
            let placed = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
            let bar = placed.iter().any(|p| p.at[0] == 90.0);
            let names = placed.iter().filter(|p| p.image.width == 20);
            (bar, names.map(|p| p.at[1]).collect::<Vec<f32>>())
        };
        // Two rows of 18 and a line of 16.
        let (bar, names) = draw("short", Bar::default());
        assert!(!bar);
        assert_eq!(names[1] - names[0], 34.0);
        // Two lines ask for three: 34 and 66, ten more than the box.
        let long = ["wwwwwww"; 4].join(" ");
        let (bar, still) = draw(&long, Bar::default());
        assert!(bar);
        assert_eq!(scrolled("List").map(|f| f.tall), Some(100.0));
        // Its thumb, 54 of a track of 60, has 6 to go: an arrow's five are
        // 8.3 of the ten pixels, which show as nine.
        let (_, moved) = draw(&long, scroll_step("List", Bar::default(), 1));
        assert_eq!(still[1] - moved[1], 9.0);
    }

    /// A technology's description (`0x458680`): the row is as tall as its own
    /// words ask, the blank lines at their end and the line more counted, and
    /// not as the layout has it.
    #[test]
    fn a_row_of_words_is_as_tall_as_they_ask() {
        let mut l = scroll_box_layout("");
        let named = |mut n: Node, name: &str| {
            n.name = tag(name);
            n
        };
        l.nodes.retain(|n| ![2, 20].contains(&n.id));
        l.nodes.extend([
            named(rect(2, [100, 1, 3, 0, 20], [0.0; 2], [90.0, 70.0]), "List"),
            hook(20, 2, 0, "AUTOSTCK", Value::U8(1)),
            named(
                rect(100, [0, 2, 0, 110, 0], [0.0; 2], [90.0, 30.0]),
                "Picture",
            ),
            named(
                rect(110, [0, 2, 100, 0, 111], [0.0, 30.0], [90.0, 29.0]),
                "Words",
            ),
            text_hook(111, 110, "", 0x2a4, 3),
        ]);
        let tall = |words: &str| {
            let mut view = View::default();
            view.scroll.insert("List".into(), Bar::default());
            view.texts.insert("Words".into(), words.into());
            lay_out(&l, [0.0, 0.0], &view, &mut Fake);
            scrolled("List").unwrap().tall
        };
        let long = ["wwwwwww"; 4].join(" ");
        // The size the text hook has, a line.
        assert_eq!(tall("short"), 30.0 + 16.0);
        assert_eq!(tall(&long), 30.0 + 3.0 * 16.0);
        assert_eq!(tall(&format!("{long}/p/p")), 30.0 + 5.0 * 16.0);
    }

    /// The two blanks before a technology's figures set them in, after the
    /// line ends of the strings' file; other line ends are a blank.
    #[test]
    fn blanks_before_a_line_set_it_in() {
        let words = "Two\r\nwords. /p/p\r\n\r\n  Cost is 5/p\r\n  Size";
        let lines = |flags: u16| -> Vec<String> {
            let style = TextStyle::of(&text_hook(20, 2, "", flags, 3)).unwrap();
            broken_lines([900.0, 900.0], words, &style, &mut Fake)
                .into_iter()
                .map(|(_, l)| l)
                .collect()
        };
        assert_eq!(lines(0x2a4), ["Two words.", "", "  Cost is 5", "  Size"]);
        // On the right or in the middle they would move the words off.
        assert_eq!(lines(0x2a2), ["Two words.", "", "Cost is 5", "Size"]);
    }

    /// Raised rects go over the others in the order given: the technology
    /// screen puts its panel, then the open tab, over the shut one.
    #[test]
    fn raised_rects_are_drawn_in_the_order_given() {
        let mut nodes = vec![rect(1, [2, 0, 0, 0, 0], [0.0; 2], [100.0; 2])];
        for (i, name) in ["Open", "Panel", "Shut"].into_iter().enumerate() {
            let (id, at) = (2 + i as u32, 10.0 * (i + 1) as f32);
            let (last, next) = ([0, 2, 3][i], [3, 4, 0][i]);
            let mut r = rect(id, [0, 1, last, next, 20 + id], [at, 0.0], [5.0, 5.0]);
            r.name = tag(name);
            nodes.push(r);
            nodes.push(hook(20 + id, id, 0, "BINFODSP", Value::Str("frame".into())));
        }
        let l = Layout {
            name: "Tabs".into(),
            flags: 0,
            nodes,
        };
        let order = |raise: &[&str]| -> Vec<f32> {
            let view = View {
                raise: raise.iter().map(|r| (*r).to_owned()).collect(),
                ..View::default()
            };
            let placed = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
            placed.iter().map(|p| p.at[0]).collect()
        };
        assert_eq!(order(&[]), [10.0, 20.0, 30.0]);
        assert_eq!(order(&["Panel", "Open"]), [30.0, 20.0, 10.0]);
    }

    #[test]
    fn a_thumb_of_no_length_is_not_drawn() {
        // The fixture's thumb is 10 by 0, as the spy circles' box has it.
        let l = scroll_box_layout("");
        let thumbs = |view: &View| {
            let placed = lay_out(&l, [0.0, 0.0], view, &mut Fake);
            placed.iter().filter(|p| p.at[0] == 90.0).count()
        };
        let mut view = View::default();
        assert_eq!(thumbs(&view), 0);
        view.thumbs.insert("Thumb".into(), [0.0, 0.5]);
        assert_eq!(thumbs(&view), 1);
    }

    #[test]
    fn shifted_rects_move_with_their_insides() {
        let mut view = View::default();
        view.shift.insert("Label".into(), [5.0, -2.0]);
        let placed = lay_out(&panel("OK", 0xa2), [0.0, 0.0], &view, &mut Fake);
        assert_eq!(placed[1].at, [120.0 + 25.0 + 3.0 + 5.0, 80.0 - 2.0]);
        let a = areas(&panel("OK", 0xa2), [0.0, 0.0], &view);
        assert_eq!(a[1].at, [125.0, 78.0]);
        let again = lay_out_rect(&panel("OK", 0xa2), "Label", [0.0, 0.0], &view, &mut Fake);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].at, placed[1].at);
    }

    /// The budget sliders' boxes in QA's pictures of the original.
    #[test]
    fn a_help_box_has_room_for_a_line_more_than_it_has() {
        assert_eq!([3, 4, 5].map(|n| help_tall(n, 11.0)), [44.0, 55.0, 66.0]);
    }

    /// A budget slider's bar: its layout has the hook with no help, the game
    /// sets the key, and its rows are laid out one by one.
    #[test]
    fn help_set_by_the_game_comes_with_a_part_laid_out_alone() {
        let mut l = panel("OK", 0xa2);
        let label = l.nodes.iter().position(|n| n.name.text() == "Label");
        let label = &mut l.nodes[label.unwrap()];
        let (id, hooked) = (label.id, label.values[4].clone());
        label.values[4] = Value::U32(900);
        let mut help = hook(900, id, 0, "SRMOVRTX", Value::WStr(String::new()));
        help.values[2] = hooked;
        help.values.push(Value::Tag(tag("")));
        l.nodes.push(help);
        let under = |view: &View| {
            begin_shown();
            let mut out = lay_out_rect(&l, "Label", [0.0, 50.0], view, &mut Fake);
            transform(&mut out, 1.0, [0.0, 0.0]);
            let all = areas(&l, [0.0, 50.0], view);
            let at = all.iter().find(|a| a.name == "Label").unwrap().at;
            help_under([at[0] + 1.0, at[1] + 1.0]).and_then(|h| h.key)
        };
        let mut view = View::default();
        assert_eq!(under(&view), None, "the layout's own is empty");
        view.helps.insert("Label".into(), "HTSLIRES".into());
        assert_eq!(under(&view).as_deref(), Some("HTSLIRES"));
    }

    #[test]
    fn two_texts_in_a_rect_stack_by_their_flags() {
        let mut l = panel("Top", 0x94);
        l.nodes[3].values[2] = Value::U32(21);
        l.nodes.push(text_hook(21, 2, "Bottom", 0x114, 0));
        let placed = lay_out(&l, [0.0, 0.0], &View::default(), &mut Fake);
        // The child rect runs from y 80 to 120; texts are 16 high.
        assert_eq!(placed[1].at[1], 80.0);
        assert_eq!(placed[2].at[1], 120.0 - 16.0);
        assert!(fill("<<Insert a description.>>", &View::default()).is_empty());
    }

    /// A font drawn 16 high at 12 point, set 3 lower than drawn.
    struct Tall;

    impl Painter for Tall {
        fn picture(&mut self, _: &str) -> Option<Image> {
            None
        }
        fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image> {
            let high = style.size * 16.0 / 12.0;
            Some(Image::new(line.len() as u32, high as u32))
        }
        fn sink(&mut self, _: &TextStyle) -> f32 {
            3.0
        }
    }

    #[test]
    fn a_line_counts_as_high_as_its_point_size() {
        let style = |valign| {
            let hook = text_hook(20, 2, "x", 0x84, 0);
            let mut s = TextStyle::of(&hook).unwrap();
            (s.size, s.valign, s.wrap) = (12.0, valign, true);
            s
        };
        let at = |valign| {
            let mut out = Vec::new();
            let rect = ([0.0, 100.0], [80.0, 28.0]);
            place_text(rect.0, rect.1, "x", &style(valign), &mut Tall, &mut out);
            out[0].at[1]
        };
        assert_eq!(at(Align::Left), 103.0);
        assert_eq!(at(Align::Centre), 100.0 + (28.0 - 12.0) / 2.0 + 3.0);
        assert_eq!(at(Align::Right), 100.0 + 28.0 - 12.0 + 3.0);
        // The room over a line in the middle is whole, a half cut off
        // (FINANCE's 18.5 and TECHNOLOGY's 19.5), towards none.
        for (high, over) in [(21.0, 4.0), (23.0, 5.0), (24.0, 6.0), (11.0, 0.0)] {
            let mut out = Vec::new();
            let mid = style(Align::Centre);
            place_text([0.0; 2], [80.0, high], "x", &mid, &mut Tall, &mut out);
            assert_eq!(out[0].at[1], over + 3.0, "{high}");
        }
        // One line taller than its rect keeps its size (the net change).
        let mut out = Vec::new();
        place_text(
            [0.0; 2],
            [32.0, 14.0],
            "x",
            &style(Align::Left),
            &mut Tall,
            &mut out,
        );
        assert_eq!(out[0].size[1], 16.0);
    }

    #[test]
    fn places_pictures_and_text_relative_to_parents() {
        let placed = lay_out(&panel("OK", 0xa2), [0.0, 0.0], &View::default(), &mut Fake);
        assert_eq!(placed.len(), 2);
        // An icon picture keeps its own size at the rect's corner.
        assert_eq!((placed[0].at, placed[0].size), ([100.0, 50.0], [4.0, 4.0]));
        // Centred text in the child rect, which sits inside its parent,
        // moved across by its offset (3); flag 0x80 puts it at the top.
        assert_eq!(placed[1].size, [10.0, 16.0]);
        assert_eq!(placed[1].at, [120.0 + 25.0 + 3.0, 80.0]);
        // 0x40 is the middle, and field 11 moves it down.
        let mut l = panel("OK", 0x62);
        l.nodes[3].values[11] = Value::U8(5);
        let placed = lay_out(&l, [0.0, 0.0], &View::default(), &mut Fake);
        assert_eq!(placed[1].at[1], 80.0 + 12.0 + 5.0);
    }

    #[test]
    fn a_texts_colour_is_its_fifteen_bit_field() {
        assert_eq!(colour_15(0x7fff), [255, 255, 255]);
        assert_eq!(colour_15(0), [0, 0, 0]);
        assert_eq!(colour_15(31 << 10), [255, 0, 0]);
        assert_eq!(colour_15(15855), [123, 123, 123]);
    }

    #[test]
    fn button_strips_lose_their_guide_column() {
        let px = |c: [u8; 4]| c.to_vec();
        // 2 wide, 2 high: orange then near-black down the first column.
        let strip = Image {
            words: 0,
            lift: 0,
            width: 2,
            height: 2,
            rgba: [
                px([255, 153, 0, 255]),
                px([9, 9, 9, 0]),
                px([5, 4, 6, 255]),
                px([9, 9, 9, 0]),
            ]
            .concat(),
        };
        assert_eq!(guide(&strip), 1);
        let plain = Image {
            words: 0,
            lift: 0,
            width: 2,
            height: 1,
            rgba: [px([200, 200, 210, 255]), px([220, 220, 220, 255])].concat(),
        };
        assert_eq!(guide(&plain), 0);
        // REFRESH SERVERS' picture marks its frames in a lighter orange.
        let refresh = Image {
            words: 0,
            lift: 0,
            width: 2,
            height: 2,
            rgba: [
                px([247, 148, 29, 255]),
                px([9, 9, 9, 0]),
                px([0, 0, 0, 255]),
                px([9, 9, 9, 0]),
            ]
            .concat(),
        };
        assert_eq!(guide(&refresh), 1);
    }

    #[test]
    fn the_button_under_the_pointer_lights_and_a_panel_on_top_hides_others() {
        let area = |name: &str, at: [f32; 2], clickable, lights| Area {
            name: name.into(),
            at,
            size: [10.0, 10.0],
            opens: None,
            clickable,
            label: String::new(),
            press: "butmsedwn",
            rollover: None,
            local: at,
            lights,
            repeats: false,
            track: None,
            waits: false,
        };
        let button = area("OkR", [5.0, 5.0], true, true);
        assert!(set_lit(Some(&button)));
        assert!(!set_lit(Some(&button)));
        assert!(is_lit("OkR", [5.0, 5.0]));
        // One of the same name elsewhere (another layout) stays dark.
        assert!(!is_lit("OkR", [50.0, 5.0]));
        // A rect that is no button lights nothing.
        assert!(set_lit(Some(&area("Tab", [0.0, 0.0], true, false))));
        assert!(!is_lit("OkR", [5.0, 5.0]));
        assert!(!set_lit(None));

        // A button, then a modal panel over everything: the pointer finds
        // nothing, on the panel or off it.
        begin_shown();
        SHOWN.with(|s| s.borrow_mut().0.push(button.clone()));
        cover();
        transform(&mut [], 1.0, [0.0, 0.0]);
        assert_eq!(shown_under([7.0, 7.0]), None);
        assert_eq!(shown_under([500.0, 7.0]), None);
        begin_shown();
        SHOWN.with(|s| s.borrow_mut().0.push(button.clone()));
        transform(&mut [], 1.0, [0.0, 0.0]);
        assert_eq!(shown_under([7.0, 7.0]).map(|a| a.name), Some("OkR".into()));
    }

    #[test]
    fn a_row_waits_gives_way_to_its_buttons_and_ends_at_its_list() {
        let list = Area {
            clickable: false,
            ..row("List", [0.0, 0.0], [100.0, 30.0])
        };
        let button = Area {
            press: "butmsedwn",
            ..row("Go", [80.0, 5.0], [10.0, 10.0])
        };
        let name = |p| shown_under(p).map(|a| a.name);
        begin_shown();
        // The button noted before its row, as a template's may be.
        shown([button]);
        shown([at_once("Slider", [40.0, 5.0], [20.0, 10.0])]);
        row_shown("Row", [0.0, 0.0], [100.0, 20.0], &list);
        row_shown("Row", [0.0, 20.0], [100.0, 20.0], &list);
        row_shown("Row", [0.0, 40.0], [100.0, 20.0], &list);
        transform(&mut [], 1.0, [0.0, 0.0]);
        let at = |p| shown_under(p).map(|a| (a.is_row(), a.waits, a.local));
        assert_eq!(at([5.0, 10.0]), Some((true, true, [0.0, 0.0])));
        assert_eq!(at([5.0, 25.0]), Some((true, true, [0.0, 20.0])));
        assert_eq!(name([85.0, 10.0]).as_deref(), Some("Go"));
        assert_eq!(name([45.0, 10.0]).as_deref(), Some("Slider"));
        assert!(shown_under([45.0, 10.0]).is_some_and(|a| !a.waits && !a.is_row()));
        // Cut at the list's foot, and gone under it.
        assert_eq!(at([5.0, 31.0]), None);
        assert_eq!(at([5.0, 45.0]), None);
        // So is a line that is a layout of its own.
        let mut line = rect(1, [0, 0, 0, 0, 10], [0.0, 20.0], [100.0, 20.0]);
        line.name = tag("Line");
        let l = Layout {
            name: "T".into(),
            flags: 0,
            nodes: vec![line, hook(10, 1, 0, "CALBKATO", Value::U8(5))],
        };
        begin_shown();
        lay_out_line(&l, [0.0; 2], &View::default(), [0.0, 30.0], &mut Button);
        transform(&mut [], 1.0, [0.0, 0.0]);
        assert_eq!(name([5.0, 25.0]).as_deref(), Some("Line"));
        assert_eq!(name([5.0, 31.0]), None);
        begin_shown();
    }

    #[test]
    fn a_pictures_placement_byte_stretches_centres_or_pins_it() {
        let dot = || Image {
            words: 0,
            lift: 0,
            width: 2,
            height: 2,
            rgba: vec![0; 16],
        };
        let p = icon(dot(), [10.0, 20.0], [100.0, 40.0], 0);
        assert_eq!((p.at, p.size), ([10.0, 20.0], [100.0, 40.0]));
        assert_eq!(icon(dot(), [10.0, 20.0], [100.0, 40.0], 1).at, [10.0, 20.0]);
        assert_eq!(icon(dot(), [10.0, 20.0], [100.0, 40.0], 3).at, [59.0, 39.0]);
        assert_eq!(icon(dot(), [10.0, 20.0], [100.0, 40.0], 9).at, [10.0, 58.0]);
        assert_eq!(
            icon(dot(), [10.0, 20.0], [100.0, 40.0], 13).at,
            [108.0, 58.0]
        );
    }

    #[test]
    fn a_texts_offset_is_signed_and_moves_any_alignment() {
        for (flags, x) in [(0xa4, 120.0), (0xa1, 170.0), (0xa2, 145.0)] {
            let mut l = panel("OK", flags);
            l.nodes[3].values[10] = Value::U8(0xfe);
            let placed = lay_out(&l, [0.0, 0.0], &View::default(), &mut Fake);
            assert_eq!(placed[1].at[0], x - 2.0);
        }
    }

    #[test]
    fn wrapped_text_too_tall_for_its_rect_is_drawn_smaller() {
        // Two 20-wide words a line in the 60 by 40 rect: three lines of 16
        // do not fit, three of 12 do.
        let words = "aaaa bbbb cccc dddd eeee ffff";
        let placed = lay_out(&panel(words, 0x94), [0.0, 0.0], &View::default(), &mut Fake);
        assert_eq!(placed.len(), 4);
        assert!(placed[1..].iter().all(|p| p.size[1] == 12.0));
    }

    #[test]
    fn a_line_too_wide_for_its_rect_is_drawn_whole() {
        // The fake font is 5 wide a letter: 14 letters run past the
        // 60-wide rect at their own size, as the original's do.
        let wide = lay_out(
            &panel("aaaaaaaaaaaaaa", 0xa2),
            [0.0; 2],
            &View::default(),
            &mut Fake,
        );
        assert_eq!(wide[1].size, [70.0, 16.0]);
        // Flag 0x200 breaks it between words instead.
        let broken = lay_out(
            &panel("aaaaaa aaaaaa", 0x2a2),
            [0.0; 2],
            &View::default(),
            &mut Fake,
        );
        assert_eq!(broken.len(), 3);
        let fits = lay_out(&panel("aaaa", 0xa2), [0.0; 2], &View::default(), &mut Fake);
        assert_eq!(fits[1].size[1], 16.0);
    }

    #[test]
    fn typed_words_are_dark() {
        let mut l = panel("", 0xa2);
        if let Some(h) = l
            .nodes
            .iter_mut()
            .find(|n| n.kind == Kind::Hook && n.id == 20)
        {
            h.class = tag("SRTXTEDT");
        }
        let mut view = View::default();
        view.texts.insert("Label".into(), "typed".into());
        struct Colours(Vec<Option<[u8; 3]>>);
        impl Painter for Colours {
            fn picture(&mut self, _: &str) -> Option<Image> {
                None
            }
            fn text(&mut self, _: &str, style: &TextStyle) -> Option<Image> {
                self.0.push(style.colour);
                Some(Image::new(5, 5))
            }
        }
        let mut c = Colours(Vec::new());
        lay_out(&l, [0.0; 2], &view, &mut c);
        assert!(!c.0.is_empty() && c.0.iter().all(|c| *c == Some(TYPED_TEXT)));
    }

    /// A link's name is underlined where it stands, in the words' colour
    /// and black under the pointer, never broken over two lines, and its
    /// marks are not drawn.
    #[test]
    fn a_link_is_underlined_whole_on_its_line() {
        struct Ink;
        impl Painter for Ink {
            fn picture(&mut self, _: &str) -> Option<Image> {
                None
            }
            fn text(&mut self, line: &str, _: &TextStyle) -> Option<Image> {
                assert!(line.is_ascii(), "{line:?}");
                // 5 wide a letter, 10 high, with ink down to row 7.
                let mut i = Image::new(line.len() as u32 * 5, 10);
                let row = i.width as usize * 4;
                i.rgba[..row * 8].fill(255);
                Some(i)
            }
        }
        let hook = text_hook(20, 2, "x", 0xa4, 3);
        let mut style = TextStyle::of(&hook).unwrap();
        (style.wrap, style.inset, style.drop) = (true, 0.0, 0.0);
        let words = format!("We took {} now.", linked("Tond III"));
        links_shown();
        let mut out = Vec::new();
        // Room for 13 letters: the name goes to the next line whole.
        place_text(
            [10.0, 20.0],
            [66.0, 40.0],
            &words,
            &style,
            &mut Ink,
            &mut out,
        );
        let sizes: Vec<_> = out.iter().map(|p| p.size).collect();
        // The line runs on under the space after the name.
        assert_eq!(sizes, [[35.0, 10.0], [65.0, 10.0], [45.0, 1.0]]);
        let line = out[1].at;
        assert_eq!(out[2].at, [line[0], line[1] + 10.0]);
        assert_eq!(
            out[2].image.rgba[..3],
            style.colour.unwrap_or([235, 235, 220])
        );
        let links = links_shown();
        assert_eq!(links.len(), 1);
        assert_eq!((links[0].at, links[0].size), (line, [45.0, 10.0]));
        assert_eq!(links[0].label, "Tond III");
        assert!(links_shown().is_empty());
        // Under the pointer.
        set_lit(Some(&links[0]));
        let mut out = Vec::new();
        place_text(
            [10.0, 20.0],
            [66.0, 40.0],
            &words,
            &style,
            &mut Ink,
            &mut out,
        );
        assert_eq!(out[2].image.rgba, [0, 0, 0, 255]);
        set_lit(None);
        links_shown();
        // Under a stop, but not the spaces after it; and to the text's end.
        for (after, wide) in [("!  Now", 45.0), ("", 40.0)] {
            let words = format!("{}{after}", linked("Tond III"));
            let mut out = Vec::new();
            place_text(
                [10.0, 20.0],
                [200.0, 40.0],
                &words,
                &style,
                &mut Ink,
                &mut out,
            );
            assert_eq!(out[1].size, [wide, 1.0], "{after:?}");
            links_shown();
        }
    }

    /// The original's own breaking (`0x200`) never cuts a line, however far
    /// past its rect it runs: MILITARY INFO's bases.
    #[test]
    fn broken_text_runs_on_past_its_rect() {
        let words = "AB CD ".repeat(12);
        let lines = |flags| {
            let l = panel(&words, flags);
            lay_out(&l, [0.0, 0.0], &View::default(), &mut Fake)
        };
        let all = lines(0x2a4);
        let last = all.last().unwrap();
        // The rect is 60 by 40 at (120, 80).
        assert!(last.at[1] >= 120.0, "{:?}", last.at);
        let shown = lines(0xb4);
        assert!(shown.last().unwrap().at[1] < 120.0);
        // Named as fitted, it stays in its rect too (MILITARY INFO in 1.3).
        let mut l = panel(&words, 0x2a4);
        let owner = l.nodes.iter_mut().rfind(|n| n.kind == Kind::Rect).unwrap();
        owner.name = tag("Bases");
        let [x, y] = owner.position().unwrap();
        let view = View {
            fitted: vec![format!("Bases@{x},{y}")],
            ..View::default()
        };
        let fitted = lay_out(&l, [0.0, 0.0], &view, &mut Fake);
        assert!(fitted.last().unwrap().at[1] < 120.0);
        assert!(fitted.len() > 1);
    }

    /// FOREIGN OFFICE's title is `FOREIGN /pOFFICE` on one line: the original
    /// holds it with one blank (QA 340).
    #[test]
    fn a_line_break_on_one_line_leaves_no_blank() {
        let one = |words: &str| {
            let view = View::default();
            lay_out(&panel(words, 0x4a4), [0.0, 0.0], &view, &mut Fake)
        };
        let title = one("AB /pCDE");
        assert_eq!(title.len(), 2);
        assert_eq!(title[1].size[0], "AB CDE".len() as f32 * 5.0);
    }

    /// A bottom tab's words have a dark copy a pixel right and down, under
    /// them; and words in the middle stand on a whole pixel, cut.
    #[test]
    fn a_tabs_words_have_a_dark_copy_behind_them() {
        // Three letters are 15 wide in a rect of 60 at 120, 3 in.
        let plain = lay_out(&panel("ABC", 0x22), [0.0, 0.0], &View::default(), &mut Fake);
        assert_eq!(plain.len(), 2);
        assert_eq!(plain[1].at[0], 145.0);
        let dark = lay_out(
            &panel("ABC", 0x822),
            [0.0, 0.0],
            &View::default(),
            &mut Fake,
        );
        assert_eq!(dark.len(), 3);
        assert_eq!(dark[2], plain[1]);
        assert_eq!(dark[1].at, plain[1].at.map(|v| v + 1.0));
    }

    /// A picture set at run time keeps its own size like the layout's: a
    /// leader's portrait leaves its frame, an emblem its black surround
    /// (QA 339).
    #[test]
    fn a_picture_set_at_run_time_goes_by_the_placement_byte() {
        let mut layout = panel("", 0xa4);
        layout.nodes[0].name = tag("Emblem");
        let mut view = View::default();
        view.pictures.insert("Emblem".into(), "frame".into());
        let mut at = |byte: u8| {
            let mut hook = hook(10, 1, 0, "BINFODSP", Value::Str(String::new()));
            hook.values.push(Value::U8(byte));
            layout.nodes[1] = hook;
            let placed = lay_out(&layout, [0.0, 0.0], &view, &mut Fake);
            (placed[0].at, placed[0].size)
        };
        assert_eq!(at(1), ([100.0, 50.0], [4.0, 4.0]));
        assert_eq!(at(3), ([198.0, 88.0], [4.0, 4.0]));
        assert_eq!(at(0), ([100.0, 50.0], [200.0, 80.0]));
    }

    /// A line hook is moved right and down by its own numbers and can have a
    /// length: the white edge right of the HISTORY graph stands 16 in.
    #[test]
    fn a_line_hook_is_moved_and_has_a_length() {
        let mut layout = panel("", 0xa4);
        let mut at = |side: u8, moved: [i32; 3]| {
            let mut hook = hook(10, 1, 0, "CNSRLINE", Value::U16(0x7fff));
            hook.values.push(Value::U8(side));
            hook.values
                .extend(moved.map(|v| Value::U32(v.cast_unsigned())));
            hook.values.extend([Value::U8(1), Value::U8(0)]);
            layout.nodes[1] = hook;
            let placed = lay_out(&layout, [0.0, 0.0], &View::default(), &mut Fake);
            (placed[0].at, placed[0].size)
        };
        assert_eq!(at(1, [0, -16, 0]), ([100.0, 113.0], [200.0, 1.0]));
        assert_eq!(at(3, [-16, 0, 0]), ([283.0, 50.0], [1.0, 80.0]));
        assert_eq!(at(2, [110, 1, 78]), ([210.0, 51.0], [1.0, 78.0]));
        assert_eq!(at(0, [1, 1, 199]), ([101.0, 51.0], [199.0, 1.0]));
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
        assert_eq!(placed[1].at, [123.0, 80.0]);
        assert_eq!(placed[2].at, [123.0, 96.0]);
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
                Value::U8(1),
                Value::Strs(vec!["but_other".into()]),
                Value::Tag(Tag(*b"\0\0\0\0\0\0\0\0")),
                Value::Str("Other".into()),
                Value::Str("Dest".into()),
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
        // Drawn and scaled onto the window, the tab is found under the
        // pointer, with its rollover sound.
        begin_shown();
        let mut placed = lay_out(&layout, [0.0, 0.0], &View::default(), &mut Fake);
        transform(&mut placed, 2.0, [10.0, 10.0]);
        let under = shown_under([10.0 + 130.0 * 2.0, 10.0 + 90.0 * 2.0]);
        assert_eq!(
            under.map(|a| (a.name, a.rollover)),
            Some(("Label".to_owned(), Some("aperbutroll")))
        );
        assert!(shown_under([130.0, 90.0]).is_none());
        begin_shown();
        assert!(shown_under([270.0, 190.0]).is_none());
        assert_eq!(rollover_sound("CALBKATO"), Some("butroll"));
        assert_eq!(rollover_sound("DDMENUTX"), None);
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

    /// The original's line breaks: a line's last space counts, a hyphen
    /// ends a piece, and only a word too long for a line is cut.
    #[test]
    fn lines_break_as_the_originals() {
        let mut ten = |t: &str| t.chars().count() < 10;
        let mut at = |t: &str, exact: bool| broken(t, exact, &mut ten);
        // "Humans cla" is ten with its space, one too many.
        assert_eq!(at("Humans cl to", true), ["Humans", "cl to"]);
        assert_eq!(at("Humans c to", true), ["Humans c", "to"]);
        assert_eq!(at("QX-214-ZEID", true), ["QX-214-", "ZEID"]);
        assert_eq!(at("QX-214-ZEID b", false), ["QX-214-ZEID", "b"]);
        assert_eq!(at("abcdefghijkl m", true), ["abcdefghi", "jkl m"]);
        assert_eq!(at("abcdefghijkl m", false), ["abcdefghijkl", "m"]);
    }

    #[test]
    fn radio_groups_light_the_chosen_button() {
        // A group with two buttons, named out of their order.
        let mut group = rect(1, [2, 0, 0, 0, 10], [10.0, 10.0], [100.0, 60.0]);
        group.name = tag("Group");
        let mut b = rect(2, [0, 1, 0, 3, 20], [5.0, 30.0], [80.0, 15.0]);
        b.name = tag("Btn2");
        let mut a = rect(3, [0, 1, 2, 0, 30], [5.0, 5.0], [80.0, 15.0]);
        a.name = tag("Btn1");
        let layout = Layout {
            name: "Radios".into(),
            flags: 0,
            nodes: vec![
                group,
                hook(10, 1, 0, "SMRBHOOK", Value::Strs(vec!["radio".into()])),
                b,
                hook(20, 2, 0, "SMVALBTN", Value::U32(0)),
                a,
                hook(30, 3, 0, "SMVALBTN", Value::U32(0)),
            ],
        };
        let names: Vec<String> = radio_buttons(&layout, &layout.nodes[0])
            .iter()
            .map(|n| n.name.text())
            .collect();
        assert_eq!(names, ["Btn1", "Btn2"]);
        struct Strip;
        impl Painter for Strip {
            fn picture(&mut self, name: &str) -> Option<Image> {
                // Four 2-high frames, each filled with its number.
                (name == "radio").then(|| Image {
                    words: 0,
                    lift: 0,
                    width: 1,
                    height: 8,
                    rgba: (0..8u8).flat_map(|y| [y / 2; 4]).collect(),
                })
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
                None
            }
        }
        let mut view = View::default();
        view.radio.insert("Group".into(), 1);
        let placed = lay_out(&layout, [0.0, 0.0], &view, &mut Strip);
        let frames: Vec<([f32; 2], u8)> = placed.iter().map(|p| (p.at, p.image.rgba[0])).collect();
        assert_eq!(frames, [([15.0, 15.0], 0), ([15.0, 40.0], 1)]);
    }

    #[test]
    fn a_radio_groups_button_can_have_its_own_picture() {
        // The senate election's ABSTAIN: its own picture, and kind 5, whose
        // bit 4 stretches it over the button's rect.
        let mut group = rect(1, [2, 0, 0, 0, 10], [10.0, 10.0], [100.0, 60.0]);
        group.name = tag("Group");
        let mut a = rect(2, [0, 1, 0, 3, 20], [5.0, 5.0], [29.0, 31.0]);
        a.name = tag("Btn1");
        let mut b = rect(3, [0, 1, 2, 0, 30], [5.0, 30.0], [40.0, 20.0]);
        b.name = tag("Btn2");
        let button = |id, of, kind, picture: &str| {
            let mut h = hook(id, of, 0, "SMVALBTN", Value::U8(kind));
            h.values.push(Value::Strs(vec![picture.into()]));
            h
        };
        let layout = Layout {
            name: "Radios".into(),
            flags: 0,
            nodes: vec![
                group,
                hook(10, 1, 0, "SMRBHOOK", Value::Str("box".into())),
                a,
                button(20, 2, 1, "box"),
                b,
                button(30, 3, 5, "pill"),
            ],
        };
        struct Strips;
        impl Painter for Strips {
            fn picture(&mut self, name: &str) -> Option<Image> {
                // Four 3-high frames, each filled with its number, and 100
                // more for the pill.
                let base = if name == "pill" { 100 } else { 0 };
                Some(Image {
                    words: 0,
                    lift: 0,
                    width: 3,
                    height: 12,
                    rgba: (0..12u8).flat_map(|y| [base + y / 3; 12]).collect(),
                })
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
                None
            }
        }
        let draw = |chosen, grey: bool| {
            let mut view = View::default();
            view.radio.insert("Group".into(), chosen);
            if grey {
                view.buttons.insert("Group".into(), 3);
            }
            lay_out(&layout, [0.0, 0.0], &view, &mut Strips)
        };
        for (chosen, grey, boxed, pill) in
            [(1, false, 0, 101), (0, false, 1, 100), (0, true, 3, 102)]
        {
            let placed = draw(chosen, grey);
            // The box at its own size, then the pill in nine pieces that
            // fill its rect.
            assert_eq!(placed.len(), 10);
            assert_eq!(placed[0].image.rgba[0], boxed);
            assert_eq!(placed[0].size, [3.0, 3.0]);
            assert!(placed[1..].iter().all(|p| p.image.rgba[0] == pill));
            assert_eq!(placed[1].at, [15.0, 40.0]);
            let last = &placed[9];
            assert_eq!(
                [last.at[0] + last.size[0], last.at[1] + last.size[1]],
                [55.0, 60.0]
            );
        }
    }

    /// A button strip: four frames 5 wide and 3 high, no guide line.
    struct Button;
    impl Painter for Button {
        fn picture(&mut self, _: &str) -> Option<Image> {
            Some(Image {
                words: 0,
                lift: 0,
                width: 5,
                height: 12,
                rgba: (0..60u8).flat_map(|i| [i, i, i, 200]).collect(),
            })
        }
        fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
            None
        }
    }

    #[test]
    fn a_button_keeps_its_ends_when_its_kind_says() {
        // Bits 4 and 8 of a button's kind: its corners keep their size and
        // only the middle stretches (the treasury's 48-wide `but_au` over
        // 239, the NEW DESIGN tab's 57 over 162).
        for class in ["CALBKATO", "CALBKI32", "SMRTAPTR"] {
            for (kind, whole) in [(5, false), (20, false), (9, false), (1, true)] {
                let mut h = hook(10, 1, 0, class, Value::U8(kind));
                h.values.push(Value::Strs(vec!["pill".into()]));
                let layout = Layout {
                    name: "B".into(),
                    flags: 0,
                    nodes: vec![rect(1, [0, 0, 0, 0, 10], [10.0, 10.0], [50.0, 3.0]), h],
                };
                let placed = lay_out(&layout, [0.0, 0.0], &View::default(), &mut Button);
                if whole {
                    assert_eq!(placed.len(), 1, "{class} {kind}");
                    continue;
                }
                let ends: Vec<_> = placed
                    .iter()
                    .filter(|p| p.at[0] == 10.0 || p.at[0] + p.size[0] == 60.0)
                    .collect();
                assert_eq!(ends.len(), 6, "{class} {kind}");
                assert!(ends.iter().all(|p| p.size[0] == 2.0));
                // The pointer on it lights it, a tab too.
                let under = areas(&layout, [0.0, 0.0], &View::default());
                assert!(under.iter().any(|a| a.lights), "{class}");
                // One the size of its picture is drawn in one piece.
                let mut own = layout.clone();
                own.nodes[0] = rect(1, [0, 0, 0, 0, 10], [10.0, 10.0], [5.0, 3.0]);
                let placed = lay_out(&own, [0.0, 0.0], &View::default(), &mut Button);
                assert_eq!(placed.len(), 1, "{class} {kind}");
            }
        }
    }

    /// A button held down shows its third frame and moves what lies on it
    /// as a greyed one does, but its words keep their colour (CLOSE in the
    /// original, and the shut tab HISTORY, blue with black words). One that
    /// is chosen, greyed or open stays as it is.
    #[test]
    fn a_held_button_looks_pressed_and_keeps_its_words_colour() {
        struct Words(Vec<Option<[u8; 3]>>);
        impl Painter for Words {
            fn picture(&mut self, _: &str) -> Option<Image> {
                let mut strip = Image::new(6, 12);
                for (i, p) in strip.rgba.chunks_exact_mut(4).enumerate() {
                    p.copy_from_slice(&[100 + (i / 18) as u8, 0, 0, 255]);
                }
                Some(strip)
            }
            fn text(&mut self, _: &str, style: &TextStyle) -> Option<Image> {
                self.0.push(style.colour);
                Some(Image::new(5, 5))
            }
        }
        let make = |class: &str, flags: u8| {
            let mut h = hook(10, 1, 20, class, Value::U8(flags));
            h.values.push(Value::Strs(vec!["but_action".into()]));
            let mut button = rect(1, [0, 0, 0, 0, 10], [10.0, 10.0], [50.0, 20.0]);
            button.name = tag("Btn");
            Layout {
                name: "T".into(),
                flags: 0,
                nodes: vec![button, h, text_hook(20, 1, "OWN", 0xa4, 0)],
            }
        };
        let draw = |l: &Layout, set: Option<u8>| {
            let mut view = View::default();
            view.buttons.extend(set.map(|f| ("Btn".to_owned(), f)));
            let mut paint = Words(Vec::new());
            let placed = lay_out(l, [0.0; 2], &view, &mut paint);
            let words = placed.last().unwrap().at;
            (placed[0].image.rgba[0] - 100, words, paint.0.pop().unwrap())
        };
        for (class, flags, by) in [("CALBKATO", 21, 1.0), ("CALBKI32", 5, 0.0)] {
            let l = make(class, flags);
            let area = areas(&l, [0.0; 2], &View::default()).remove(0);
            assert!(area.lights && area.waits, "{class}");
            let (frame, up, colour) = draw(&l, None);
            assert_eq!(frame, 0);
            assert!(set_lit(Some(&area)));
            assert_eq!(draw(&l, None), (1, up, colour));
            assert!(set_held(Some(&area)));
            assert!(!set_held(Some(&area)));
            assert_eq!(draw(&l, None), (2, up.map(|v| v + by), colour));
            for set in [2, 3] {
                let held = draw(&l, Some(set));
                set_held(None);
                assert_eq!(held, draw(&l, Some(set)), "{class} {set}");
                set_held(Some(&area));
            }
            // Dragged off, it is up again.
            assert!(set_held(None) && set_lit(None));
            assert_eq!(draw(&l, None), (0, up, colour));
        }
    }

    /// Which controls do their work when let go (`0x7336d0`), and which at
    /// the press; a greyed or idle one waits for nothing.
    #[test]
    fn buttons_wait_to_be_let_go_and_arrows_do_not() {
        let area = |class: &str, view: &View| {
            let mut button = rect(1, [0, 0, 0, 0, 10], [10.0, 10.0], [50.0, 20.0]);
            button.name = tag("Btn");
            let l = Layout {
                name: "T".into(),
                flags: 0,
                nodes: vec![button, hook(10, 1, 0, class, Value::U8(5))],
            };
            areas(&l, [0.0; 2], view).remove(0)
        };
        let plain = View::default();
        for (class, lights, waits) in [
            ("CALBKATO", true, true),
            ("CALBKI32", true, true),
            ("SMRTAPTR", true, true),
            ("LSACRBTN", true, true),
            ("SMVALBTN", false, true),
            ("SPCBKI32", true, false),
            ("TMADJBTN", true, false),
            ("VLSPNBTN", true, false),
            ("DDMENUTX", true, false),
            ("BINFODSP", false, false),
        ] {
            let a = area(class, &plain);
            assert_eq!((a.lights, a.waits), (lights, waits), "{class}");
        }
        for key in ["Btn", "Btn@10,10"] {
            let mut grey = View::default();
            grey.buttons.insert(key.into(), 3);
            assert!(!area("CALBKATO", &grey).waits);
        }
        let mut idle = View::default();
        idle.idle.push("Btn".into());
        assert!(!area("CALBKATO", &idle).waits);
    }

    /// What lies on a greyed button goes a pixel right and down where the
    /// button's flags have `0x10` (RECALL AGENTS), and not on a tab.
    #[test]
    fn a_greyed_buttons_words_go_a_pixel_right_and_down() {
        struct Words;
        impl Painter for Words {
            fn picture(&mut self, name: &str) -> Option<Image> {
                Button.picture(name)
            }
            fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
                Some(Image::new(5, 5))
            }
        }
        for (flags, by) in [(21, 1.0), (20, 1.0), (5, 0.0), (1, 0.0)] {
            let mut h = hook(10, 1, 20, "CALBKATO", Value::U8(flags));
            h.values.push(Value::Strs(vec!["but_action".into()]));
            let mut button = rect(1, [2, 0, 0, 0, 10], [10.0, 10.0], [50.0, 20.0]);
            button.name = tag("Btn");
            let layout = Layout {
                name: "T".into(),
                flags: 0,
                nodes: vec![
                    button,
                    h,
                    text_hook(20, 1, "OWN", 0xa4, 0),
                    rect(2, [0, 1, 0, 0, 30], [5.0, 4.0], [40.0, 12.0]),
                    text_hook(30, 2, "INSIDE", 0xa4, 0),
                ],
            };
            let words = |frame| {
                let mut view = View::default();
                view.buttons.insert("Btn".into(), frame);
                let placed = lay_out(&layout, [0.0; 2], &view, &mut Words);
                let n = placed.len();
                assert!(n > 2, "{flags}");
                [placed[n - 2].at, placed[n - 1].at]
            };
            let (up, grey) = (words(0), words(3));
            assert_ne!(up[0], up[1]);
            assert_eq!(grey, up.map(|p| p.map(|v| v + by)), "{flags}");
        }
    }

    /// A button greyed at run time has grey words, a tab as well: AGENT
    /// INSERTION with a spy picked who is away (`0x734790`). An open tab's
    /// are white and a shut one's black.
    #[test]
    fn a_greyed_tabs_words_are_grey() {
        struct Colours(Vec<Option<[u8; 3]>>);
        impl Painter for Colours {
            fn picture(&mut self, name: &str) -> Option<Image> {
                Button.picture(name)
            }
            fn text(&mut self, _: &str, style: &TextStyle) -> Option<Image> {
                self.0.push(style.colour);
                Some(Image::new(5, 5))
            }
        }
        for (picture, open, shut) in [
            ("but_toptab3_i", [255; 3], Some([0; 3])),
            ("but_action", [255; 3], None),
        ] {
            let mut h = hook(10, 1, 20, "SMRTAPTR", Value::U8(5));
            h.values.push(Value::Strs(vec![picture.into()]));
            let mut tab = rect(1, [0, 0, 0, 0, 10], [10.0, 10.0], [50.0, 20.0]);
            tab.name = tag("Tab");
            let layout = Layout {
                name: "T".into(),
                flags: 0,
                nodes: vec![tab, h, text_hook(20, 1, "WORDS", 0xa2, 3)],
            };
            for (frame, colour) in [(3, Some(GREYED_WORDS)), (2, Some(open)), (0, shut)] {
                let mut view = View::default();
                view.buttons.insert("Tab".into(), frame);
                let mut c = Colours(Vec::new());
                lay_out(&layout, [0.0; 2], &view, &mut c);
                assert!(!c.0.is_empty(), "{picture}");
                if colour.is_some() {
                    assert!(
                        c.0.iter().all(|c| *c == colour),
                        "{picture} {frame}: {:?}",
                        c.0
                    );
                }
            }
        }
    }
}
