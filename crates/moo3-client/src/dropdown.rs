//! An open drop-down's list. The original's drop-downs (`DDMENUTX`,
//! `tDropDownMenuText`) open a list under their box, or above it where it
//! would reach the foot of the screen (`0x6feb60`); the planets screen's
//! open above wherever there is room. A click on a line
//! picks it and a click anywhere else closes the list.
//!
//! The list (`0x6fedc0`) is made of the box's own picture, whose seven rows
//! are the box four times, a line under the pointer, a line, and the thumb
//! of the scroll bar. Its words are set as the box's are. It shows ten
//! lines at most; a longer one has a scroll bar as wide as a line is high
//! down its right side, with no arrows. Every line starts out the same, the
//! one the box shows too.
//!
//! Only one list is open at a time, so how far it is scrolled is kept here,
//! for whichever screen it belongs to: [`Dropdown::open`] takes it up, and
//! [`press`], [`drag`] and [`wheel`] move it.

use std::cell::RefCell;

use crate::image::{Image, Placed};
use crate::screen::{self, Align, Area, Painter, TextStyle};
use crate::scroll_bar::STEP;

/// The sounds the pointer makes on a line (`DDWNROVR`), and the list when
/// it closes, whatever the click was on (`DDWNCLSE`).
pub const ROLLOVER: &str = "pulldwnroll";
pub const CLOSE: &str = "pulldwnclose";

/// The most lines a list shows at once (`0x6fedc0`).
pub const SHOWN: usize = 10;

/// How high the screen the lists open on is.
const SCREEN_HIGH: f32 = 600.0;

/// The rows of a box's picture a list is made of: a line under the pointer
/// (`0x6fdb30`), a line, and the scroll bar's thumb.
const LIT: u32 = 4;
const LINE: u32 = 5;
const THUMB: u32 = 6;

/// A line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub words: String,
    /// It shows but cannot be picked.
    pub greyed: bool,
}

impl From<String> for Item {
    fn from(words: String) -> Item {
        Item {
            words,
            greyed: false,
        }
    }
}

/// A list where it opens: its first line's corner and a line's size, the
/// scroll bar included. A line is as high as a row of the box's picture,
/// whatever the box's own height (`0x6fedc0` reads the picture's `+0x2c`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dropdown {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub items: Vec<Item>,
    /// The line the box shows.
    pub picked: usize,
    /// The first line shown, past 0 once a long list is scrolled.
    pub first: usize,
    /// The corner of the box it hangs from, and that box's size.
    pub of: [f32; 2],
    pub boxed: [f32; 2],
}

/// How a box was drawn, for its list to look the same.
#[derive(Clone)]
struct Look {
    at: [f32; 2],
    strip: Image,
    style: Option<TextStyle>,
}

/// The list on the screen: what its scroll bar needs to know.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Live {
    of: [f32; 2],
    boxed: [f32; 2],
    at: [f32; 2],
    size: [f32; 2],
    total: usize,
    first: usize,
    /// How far down the bar the thumb was left, which need not be a line's
    /// own place.
    left: Option<f32>,
    /// The pointer holds the thumb: how far down it.
    held: Option<f32>,
}

impl Live {
    fn last(&self) -> usize {
        self.total.saturating_sub(SHOWN)
    }

    fn tall(&self) -> f32 {
        self.size[1] * SHOWN.min(self.total) as f32
    }

    /// The thumb's top and height: its share of the bar, half a line high
    /// at least.
    fn thumb(&self) -> [f32; 2] {
        let long = (self.tall() * SHOWN as f32 / self.total.max(1) as f32).max(self.size[1] / 2.0);
        let part = self.first as f32 / self.last().max(1) as f32;
        let way = (self.tall() - long).max(0.0);
        let down = self.left.unwrap_or(way * part).min(way);
        [self.at[1] + down, long]
    }

    /// The thumb goes `down` from the bar's top, and the lines with it.
    fn slide(&mut self, down: f32) {
        let way = (self.tall() - self.thumb()[1]).max(1.0);
        let down = down.clamp(0.0, way);
        self.first = (down / way * self.last() as f32).round() as usize;
        self.left = Some(down);
    }

    fn on_bar(&self, p: [f32; 2]) -> bool {
        let right = self.at[0] + self.size[0];
        self.total > SHOWN
            && (right - self.size[1]..right).contains(&p[0])
            && (self.at[1]..self.at[1] + self.tall()).contains(&p[1])
    }
}

thread_local! {
    /// The boxes drawn since the last [`begin`].
    static LOOKS: RefCell<Vec<Look>> = const { RefCell::new(Vec::new()) };
    /// The list drawn last.
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
    /// Whether it was drawn since the last [`begin`].
    static DRAWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The screen is being drawn again: a list that was not on it last time
/// has closed, and opens at its top the next time.
pub fn begin() {
    LOOKS.with(|l| l.borrow_mut().clear());
    if !DRAWN.with(|d| d.replace(false)) {
        LIVE.with(|l| *l.borrow_mut() = None);
    }
}

/// A box at `at` was drawn from the picture `strip`, its words in `style`.
pub fn drew_box(at: [f32; 2], strip: &Image, style: Option<TextStyle>) {
    let strip = strip.clone();
    LOOKS.with(|l| l.borrow_mut().push(Look { at, strip, style }));
}

/// Whether a list is on the screen as it was last drawn.
pub fn up() -> bool {
    DRAWN.with(std::cell::Cell::get)
}

fn same(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5
}

/// The box last drawn at `at`.
fn look(at: [f32; 2]) -> Option<Look> {
    LOOKS.with(|l| l.borrow().iter().rev().find(|b| same(b.at, at)).cloned())
}

/// A press at `p`, in the layout's pixels, on the open list's scroll bar:
/// its thumb is held, or the list moves a page towards `p`. Whether it was
/// on the bar, and so must not close the list.
pub fn press(p: [f32; 2]) -> bool {
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let Some(live) = l.as_mut().filter(|l| up() && l.on_bar(p)) else {
            return false;
        };
        let [top, long] = live.thumb();
        if p[1] < top {
            live.first = live.first.saturating_sub(SHOWN);
            live.left = None;
        } else if p[1] >= top + long {
            live.first = (live.first + SHOWN).min(live.last());
            live.left = None;
        } else {
            live.held = Some(p[1] - top);
        }
        true
    })
}

/// Whether `p` is on the open list or its box, where a right press does
/// nothing (`0x6fde90`: it closes the list only from off both).
pub fn holds(p: [f32; 2]) -> bool {
    let within =
        |at: [f32; 2], size: [f32; 2]| (0..2).all(|i| (at[i]..at[i] + size[i]).contains(&p[i]));
    LIVE.with(|l| {
        let live = l.borrow().filter(|_| up());
        live.is_some_and(|l| within(l.of, l.boxed) || within(l.at, [l.size[0], l.tall()]))
    })
}

/// The pointer moved to `p` with the button down: a held thumb follows it.
/// Whether one is held.
pub fn drag(p: [f32; 2]) -> bool {
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let Some((live, held)) = l.as_mut().and_then(|l| l.held.map(|h| (l, h))) else {
            return false;
        };
        live.slide(p[1] - held - live.at[1]);
        true
    })
}

/// The button was let go: the thumb is too.
pub fn release() {
    LIVE.with(|l| {
        if let Some(live) = l.borrow_mut().as_mut() {
            live.held = None;
        }
    });
}

/// The wheel turned with a list open, as far as `by` presses of an arrow
/// would go: its bar has none, but is the lists' that go by pixels
/// (`0x706750`), so its thumb goes [`STEP`] times that. Whether one is
/// open: it keeps the wheel from the screen under it.
pub fn wheel(by: isize) -> bool {
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let Some(live) = l.as_mut().filter(|_| up()) else {
            return false;
        };
        if live.last() > 0 {
            let [top, long] = live.thumb();
            let far = match by.abs() {
                crate::scroll_bar::PAGE => by.signum() as f32 * long,
                _ => by as f32 * STEP,
            };
            live.slide(top - live.at[1] + far);
        }
        true
    })
}

/// How near the top or the foot of a long list the pointer moves it
/// (`0x934d58`).
const EDGE: f32 = 9.0;

/// Which way the pointer at `p` moves the open list by being near its top or
/// its foot (`0x6fde90`): none for a short list, at its end, or while its
/// thumb is held.
pub fn edge(p: [f32; 2]) -> Option<f32> {
    let live = LIVE.with(|l| l.borrow().filter(|_| up()))?;
    let foot = live.at[1] + live.tall();
    let across = (live.at[0]..live.at[0] + live.size[0]).contains(&p[0]);
    if live.last() == 0 || live.held.is_some() || !across {
        return None;
    }
    let [top, long] = live.thumb();
    let down = top - live.at[1];
    if (foot - EDGE..foot).contains(&p[1]) {
        (down < live.tall() - long).then_some(1.0)
    } else if (live.at[1]..live.at[1] + EDGE).contains(&p[1]) {
        (down > 0.0).then_some(-1.0)
    } else {
        None
    }
}

/// The open list's thumb goes `by` pixels, for [`edge`].
pub fn creep(by: f32) {
    LIVE.with(|l| {
        if let Some(live) = l.borrow_mut().as_mut() {
            live.slide(live.thumb()[0] - live.at[1] + by);
        }
    });
}

impl Dropdown {
    /// The list of the box at `at` of `size`.
    pub fn open(at: [f32; 2], size: [f32; 2], items: Vec<Item>, picked: usize) -> Dropdown {
        Dropdown::place(at, size, items, picked, false)
    }

    /// [`Dropdown::open`] for a box with the original's flag to open its
    /// list above it (`+0xbc`). Only the planets screen's four have it
    /// (`0x4cd1e0` to `0x4cd2d0`).
    pub fn open_above(at: [f32; 2], size: [f32; 2], items: Vec<Item>, picked: usize) -> Dropdown {
        Dropdown::place(at, size, items, picked, true)
    }

    /// Where a box's list goes (`0x6feb60`): `above` is its flag. A list
    /// that touches the screen's foot counts as over it, and one as high
    /// as the room above the box as too high for it.
    fn place(
        at: [f32; 2],
        size: [f32; 2],
        items: Vec<Item>,
        picked: usize,
        above: bool,
    ) -> Dropdown {
        let below = at[1] + size[1];
        let row = look(at).map_or(0, |l| l.strip.height / 7);
        let line = [size[0], if row > 0 { row as f32 } else { size[1] }];
        let tall = line[1] * items.len().min(SHOWN) as f32;
        // One with a scroll bar is two pixels higher (`0x6fedc0`).
        let frame = if items.len() > SHOWN { 2.0 } else { 0.0 };
        let over = below + tall + frame >= SCREEN_HIGH;
        let fits = tall + frame < at[1];
        let up = if above { fits || over } else { fits && over };
        let y = if up { at[1] - tall } else { below };
        let first = LIVE
            .with(|l| *l.borrow())
            .filter(|l| same(l.of, at) && l.total == items.len())
            .map_or(0, |l| l.first);
        Dropdown {
            at: [at[0], y],
            size: line,
            items,
            picked,
            first,
            of: at,
            boxed: size,
        }
    }

    /// Whether it has more lines than it shows, and so a scroll bar.
    pub fn scrolls(&self) -> bool {
        self.items.len() > SHOWN
    }

    /// How wide its lines are: the scroll bar takes a line's height.
    fn line_wide(&self) -> f32 {
        let bar = if self.scrolls() { self.size[1] } else { 0.0 };
        self.size[0] - bar
    }

    /// The lines that show, by their places in the whole list.
    fn shown(&self) -> std::ops::Range<usize> {
        let first = self.first.min(self.items.len().saturating_sub(SHOWN));
        first..(first + SHOWN).min(self.items.len())
    }

    /// The line under `p`, greyed ones too: its place in the whole list,
    /// however far that is scrolled. The scroll bar is no line.
    pub fn line_at(&self, p: [f32; 2]) -> Option<usize> {
        let across = (self.at[0]..self.at[0] + self.line_wide()).contains(&p[0]);
        let line = ((p[1] - self.at[1]) / self.size[1]).floor();
        let shown = self.shown();
        (across && line >= 0.0 && (line as usize) < shown.len())
            .then_some(shown.start + line as usize)
    }

    /// A line that shows, for the pointer to find.
    fn area(&self, i: usize) -> Area {
        let row = i.saturating_sub(self.shown().start);
        let at = [self.at[0], self.at[1] + self.size[1] * row as f32];
        Area {
            name: format!("dropDownLine{i}"),
            at,
            size: [self.line_wide(), self.size[1]],
            opens: None,
            clickable: true,
            label: String::new(),
            press: "",
            rollover: Some(ROLLOVER),
            local: at,
            lights: true,
            repeats: false,
            track: None,
            waits: false,
        }
    }

    /// The list as the original draws it, from its box's own picture and
    /// type (a plain blue and dark words for a box that was not drawn).
    pub fn pictures(&self, paint: &mut dyn Painter) -> Vec<Placed> {
        let shown = self.shown();
        screen::shown(shown.clone().map(|i| self.area(i)));
        let live = LIVE.with(|l| {
            let mut l = l.borrow_mut();
            let was = l.filter(|l| same(l.of, self.of));
            let held = was.and_then(|l| l.held);
            let still = was.filter(|l| l.first == shown.start && l.total == self.items.len());
            *l.insert(Live {
                of: self.of,
                boxed: self.boxed,
                at: self.at,
                size: self.size,
                total: self.items.len(),
                first: shown.start,
                left: still.and_then(|l| l.left),
                held,
            })
        });
        DRAWN.with(|d| d.set(true));
        // An open list takes every press; its bar goes on while held, as any
        // scroll bar's track (`0x6fedc0` makes the same thumb).
        crate::held::cover();
        if self.scrolls() {
            let wide = self.size[1];
            let left = self.at[0] + self.size[0] - wide;
            let [top, long] = live.thumb();
            let track = [wide, live.tall()];
            crate::held::note_track([left, self.at[1]], track, [[left, top], [wide, long]]);
        }
        let look = look(self.of);
        let strip = look.as_ref().map(|l| &l.strip);
        let mut out = Vec::new();
        let mut style = look
            .as_ref()
            .and_then(|l| l.style.clone())
            .unwrap_or_else(plain_words);
        (style.wrap, style.breaks, style.one_line) = (false, false, true);
        for i in shown {
            let Area { name, at, size, .. } = self.area(i);
            let row = if screen::is_lit(&name, at) { LIT } else { LINE };
            out.extend(row_of(strip, row, at, size));
            let item = &self.items[i];
            let mut style = style.clone();
            if item.greyed {
                style.colour = Some([110, 110, 110]);
            }
            let start = out.len();
            screen::place_text(at, size, &item.words, &style, paint, &mut out);
            cut(&mut out[start..], at[0] + size[0], paint.scale());
        }
        if self.scrolls() {
            let wide = self.size[1];
            let x = self.at[0] + self.line_wide();
            out.extend(row_of(strip, LINE, [x, self.at[1]], [wide, live.tall()]));
            let [y, long] = live.thumb();
            out.extend(row_of(strip, THUMB, [x, y], [wide - 1.0, long]));
        }
        out
    }
}

/// The type of a list whose box was not drawn.
fn plain_words() -> TextStyle {
    TextStyle {
        words: String::new(),
        key: None,
        size: 11.0,
        font: 4,
        align: Align::Left,
        valign: Align::Centre,
        wrap: false,
        breaks: false,
        one_line: true,
        inset: 4.0,
        drop: 0.0,
        colour: Some([0, 0, 0]),
    }
}

/// Row `row` of a box's picture stretched over `at` and `size`. In the
/// last three rows it is as wide as it is high, after the guide column.
fn row_of(strip: Option<&Image>, row: u32, at: [f32; 2], size: [f32; 2]) -> Vec<Placed> {
    let high = strip.map_or(0, |s| s.height / 7);
    if let Some(strip) = strip.filter(|_| high > 0) {
        let x = screen::guide(strip);
        return Placed::nine_slice(&strip.crop(x, row * high, high, high), at, size);
    }
    let ground = match row {
        LIT => [126, 173, 204, 255],
        LINE => [70, 138, 182, 255],
        _ => [118, 215, 255, 255],
    };
    vec![
        fill([0, 0, 0, 255], at, size),
        fill(
            ground,
            [at[0] + 1.0, at[1] + 1.0],
            [size[0] - 2.0, size[1] - 2.0],
        ),
    ]
}

/// Cuts words off at `right`.
fn cut(words: &mut [Placed], right: f32, scale: f32) {
    for p in words {
        let over = p.at[0] + p.size[0] - right;
        if over > 0.0 {
            let keep = ((p.size[0] - over).max(0.0) * scale).floor() as u32;
            p.image = p.image.crop(0, 0, keep, p.image.height);
            p.size[0] = keep as f32 / scale;
        }
    }
}

fn fill(rgba: [u8; 4], at: [f32; 2], size: [f32; 2]) -> Placed {
    let image = Image {
        words: 0,
        lift: 0,
        width: 1,
        height: 1,
        rgba: rgba.to_vec(),
    };
    Placed { image, at, size }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The open list scrolls to line `first`.
    pub fn scroll_to(first: usize) {
        LIVE.with(|l| {
            let mut l = l.borrow_mut();
            let live = l.as_mut().unwrap();
            (live.first, live.left) = (first.min(live.last()), None);
        });
    }

    /// A painter whose words are ten pixels wide and white, however long.
    pub(crate) struct Fake;

    impl Painter for Fake {
        fn picture(&mut self, _: &str) -> Option<Image> {
            None
        }
        fn text(&mut self, _: &str, _: &TextStyle) -> Option<Image> {
            Some(Image {
                words: 0,
                lift: 0,
                width: 10,
                height: 8,
                rgba: vec![255; 320],
            })
        }
    }

    fn list_of(y: f32, n: usize, picked: usize) -> Dropdown {
        let items = (0..n).map(|i| Item::from(i.to_string())).collect();
        Dropdown::open([10.0, y], [50.0, 20.0], items, picked)
    }

    fn list(y: f32) -> Dropdown {
        list_of(y, 3, 0)
    }

    #[test]
    fn a_list_opens_under_its_box_or_above_it_at_the_foot() {
        let under = list(100.0);
        assert_eq!(under.at, [10.0, 120.0]);
        assert_eq!(under.line_at([15.0, 125.0]), Some(0));
        assert_eq!(under.line_at([15.0, 179.0]), Some(2));
        assert_eq!(under.line_at([15.0, 181.0]), None);
        assert_eq!(under.line_at([15.0, 110.0]), None);
        assert_eq!(under.line_at([65.0, 125.0]), None);
        assert_eq!(list(540.0).at, [10.0, 480.0]);
        let line = under.area(2);
        assert_eq!((line.at, line.rollover), ([10.0, 160.0], Some(ROLLOVER)));
    }

    #[test]
    fn a_box_with_the_flag_opens_its_list_above_wherever_it_fits() {
        let top = |y: f32, n: usize, above: bool| {
            let items = (0..n).map(|i| Item::from(i.to_string())).collect();
            let (at, size) = ([10.0, y], [50.0, 20.0]);
            let list = if above {
                Dropdown::open_above(at, size, items, 0)
            } else {
                Dropdown::open(at, size, items, 0)
            };
            list.at[1]
        };
        // Room both ways: the flag decides.
        assert_eq!((top(300.0, 5, false), top(300.0, 5, true)), (320.0, 200.0));
        // Too little above: both open below; exactly enough is too little.
        assert_eq!((top(100.0, 5, false), top(100.0, 5, true)), (120.0, 120.0));
        assert_eq!(top(101.0, 5, true), 1.0);
        // Below, a list that touches the foot is over it.
        assert_eq!((top(479.0, 5, false), top(480.0, 5, false)), (499.0, 380.0));
        // Ten lines and a scroll bar are two pixels higher than ten lines.
        assert_eq!((top(201.0, 10, true), top(201.0, 11, true)), (1.0, 221.0));
        assert_eq!(top(203.0, 11, true), 3.0);
        assert_eq!(
            (top(379.0, 10, false), top(379.0, 11, false)),
            (399.0, 179.0)
        );
        // Room neither way (never so on the game's screens): only the flag's
        // box still opens above.
        let tall = |above| {
            let items = (0..4).map(|i| Item::from(i.to_string())).collect();
            Dropdown::place([0.0, 200.0], [50.0, 100.0], items, 0, above).at[1]
        };
        assert_eq!((tall(false), tall(true)), (300.0, -200.0));
    }

    #[test]
    fn a_long_list_shows_ten_lines_beside_a_scroll_bar() {
        // Ten lines fit without a bar.
        assert!(!list_of(100.0, 10, 0).scrolls());
        assert_eq!(
            list_of(100.0, 10, 0).line_at([55.0, 125.0]),
            Some(0),
            "ten lines take the whole width"
        );
        let long = list_of(100.0, 35, 30);
        assert_eq!(long.first, 0, "it opens at its top, whatever is picked");
        assert_eq!(long.line_at([15.0, 319.0]), Some(9));
        assert_eq!(long.line_at([15.0, 321.0]), None);
        assert_eq!(long.line_at([45.0, 125.0]), None, "the bar is no line");
        // Ten lines are what must fit above the box too.
        assert_eq!(list_of(500.0, 35, 0).at, [10.0, 300.0]);
    }

    #[test]
    fn the_wheel_the_track_and_the_thumb_scroll() {
        begin();
        assert!(!wheel(1), "no list is open");
        list_of(100.0, 35, 0).pictures(&mut Fake);
        let first = || list_of(100.0, 35, 0).first;
        // A notch as shipped, four presses of an arrow: 20 of the 143
        // pixels its thumb can go, and two are seven of the 25 lines.
        assert!(wheel(4));
        assert!((3..=4).contains(&first()));
        assert!(wheel(4));
        assert_eq!(first(), 7);
        assert!(wheel(-3));
        assert_eq!(first(), 4);
        // Lines are counted in the whole list.
        assert_eq!(list_of(100.0, 35, 0).line_at([15.0, 125.0]), Some(4));
        assert!(wheel(-9));
        assert_eq!(first(), 0);
        assert!(!press([15.0, 125.0]), "a line is not the bar");
        assert!(press([50.0, 315.0]), "the track under the thumb");
        assert_eq!(first(), 10);
        assert!(press([50.0, 121.0]));
        assert_eq!(first(), 0);
        // The thumb is held where it was pressed and follows to the end.
        assert!(!drag([50.0, 200.0]));
        assert!(press([50.0, 125.0]));
        assert_eq!(first(), 0);
        assert!(drag([50.0, 900.0]));
        assert_eq!(first(), 25);
        release();
        assert!(!drag([50.0, 0.0]));
        assert_eq!(first(), 25);
        // The pointer within nine pixels of the top or the foot moves it.
        assert_eq!(edge([15.0, 295.0]), None, "it is at its end");
        assert_eq!(edge([15.0, 129.0]), None);
        assert_eq!(edge([15.0, 128.0]), Some(-1.0));
        creep(-143.0);
        assert_eq!(first(), 0);
        assert_eq!(edge([15.0, 128.0]), None);
        assert_eq!(edge([15.0, 310.0]), None);
        assert_eq!(edge([5.0, 315.0]), None);
        assert_eq!(edge([15.0, 315.0]), Some(1.0));
        (0..6).for_each(|_| creep(1.0));
        assert_eq!(first(), 1);
        creep(143.0);
        // Another box's list has its own top, and so has this one once it
        // has closed.
        assert_eq!(list_of(140.0, 35, 0).first, 0);
        begin();
        assert_eq!(first(), 25, "it is still open");
        // Drawn without it: its bar takes no more presses.
        assert!(!press([50.0, 125.0]) && !wheel(1));
        begin();
        assert_eq!(first(), 0);
    }

    #[test]
    fn a_line_is_as_high_as_a_row_of_the_boxs_picture() {
        begin();
        // START NEW GAME's boxes are 16 high, their picture's rows 17.
        drew_box([10.0, 100.0], &Image::new(35, 119), None);
        let items = (0..7).map(|i| Item::from(i.to_string())).collect();
        let list = Dropdown::open([10.0, 100.0], [140.0, 16.0], items, 0);
        assert_eq!((list.at, list.size), ([10.0, 116.0], [140.0, 17.0]));
        assert_eq!(list.line_at([15.0, 116.0 + 6.0 * 17.0]), Some(6));
        list.pictures(&mut Fake);
        assert!(holds([15.0, 115.0]) && holds([15.0, 234.0]));
        assert!(!holds([15.0, 235.5]) && !holds([15.0, 99.0]));
        begin();
        begin();
    }

    #[test]
    fn an_open_list_and_its_box_hold_the_right_button() {
        begin();
        begin();
        assert!(!holds([15.0, 125.0]), "no list is open");
        list(100.0).pictures(&mut Fake);
        for on in [[15.0, 105.0], [15.0, 125.0], [59.0, 179.0]] {
            assert!(holds(on), "{on:?}");
        }
        for off in [[15.0, 99.0], [15.0, 181.0], [61.0, 125.0], [9.0, 125.0]] {
            assert!(!holds(off), "{off:?}");
        }
        begin();
        assert!(!holds([15.0, 125.0]), "drawn without it");
        begin();
    }

    #[test]
    fn lines_look_like_their_box_and_the_picked_one_is_not_lit() {
        begin();
        // A picture of seven rows, each its number, after a guide column.
        let mut strip = Image::new(9, 140);
        for (i, p) in strip.rgba.chunks_exact_mut(4).enumerate() {
            let (x, row) = (i % 9, (i / 180) as u8);
            p.copy_from_slice(&if x == 0 {
                [0, 0, 0, 255]
            } else {
                [100, 100, row, 255]
            });
        }
        let mut style = plain_words();
        style.inset = 6.0;
        drew_box([10.0, 100.0], &strip, Some(style));
        let rows = |l: &Dropdown| {
            let mut rows: Vec<u8> = l
                .pictures(&mut Fake)
                .iter()
                .map(|p| p.image.rgba[2])
                .collect();
            rows.dedup();
            rows
        };
        // Plain lines and their words, the picked one like the rest.
        assert_eq!(rows(&list_of(100.0, 2, 1)), [5, 255, 5, 255]);
        let words = list_of(100.0, 2, 1).pictures(&mut Fake);
        let words = words.iter().find(|p| p.image.rgba[2] == 255).unwrap();
        assert_eq!(words.at, [16.0, 126.0], "where the box has its own");
        // The one under the pointer is lit.
        let area = list_of(100.0, 2, 1).area(1);
        assert!(screen::set_lit(Some(&area)));
        assert_eq!(rows(&list_of(100.0, 2, 1)), [5, 255, 4, 255]);
        screen::set_lit(None);
        // A long list ends in its bar and thumb.
        let long = rows(&list_of(100.0, 12, 0));
        assert_eq!(long[long.len() - 2..], [5, 6]);
    }
}
