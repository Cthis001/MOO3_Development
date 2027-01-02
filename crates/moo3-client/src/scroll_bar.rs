//! Scroll bars that move their lists by pixels, as the original's do.
//!
//! An arrow (`TMADJBTN`, its value 5 or -5) moves the thumb five pixels
//! down or up its track, and the list follows by the part of its way the
//! thumb has gone (`0x706950`). A notch of the wheel (`0x706c10`) goes five
//! pixels times `MouseWheelSensitivity`, 4 as shipped.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::image::Placed;
use crate::screen::{Area, View, SCROLL_ARROW};
use moo3_data::layout::Layout;

/// How far an arrow moves a thumb.
pub const STEP: f32 = 5.0;
/// A bar's width, and the least a thumb is long.
pub const WIDE: f32 = 15.0;

/// How many presses of an arrow a turn of the wheel by `by` notches is, for
/// a bar that goes by pixels (`0x706c10`). A bar of whole lines goes a line
/// a notch whatever the setting (`0x7075a0`).
pub fn notch(by: isize, sensitivity: u8) -> isize {
    by * isize::from(sensitivity)
}

/// Page Down where a list takes so many presses of its bar's arrow or
/// lines; Page Up is minus this.
pub const PAGE: isize = 1 << 20;

/// `by` lines, or the `shown` ones for a page ([`PAGE`]).
pub fn lines(by: isize, shown: usize) -> isize {
    if by.abs() == PAGE {
        by.signum() * shown as isize
    } else {
        by
    }
}

/// How far down its track a bar's thumb is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bar(f32);

/// It is never a NaN.
impl Eq for Bar {}

/// A list `tall` high in a box `room` high: the rect round list and bar
/// (`SCRRHOOK`, `0x7046c0`), which may have an edge round them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub room: f32,
    pub tall: f32,
    /// How high its bar's track is. The layout says so, box by box.
    pub track: f32,
    /// Where on the 800 by 600 screen the box starts. Only the part of a
    /// pixel counts: LOAD GAME's is at 221.5.
    pub start: f32,
}

impl Fit {
    /// In a box on a whole pixel, whose track is all its arrows leave.
    pub fn new(room: f32, tall: f32) -> Fit {
        let track = (room - 2.0 * SCROLL_ARROW).max(WIDE);
        Fit {
            room,
            tall,
            track,
            start: 0.0,
        }
    }
    /// `n` rows `step` high each.
    pub fn even(n: usize, step: f32, room: f32) -> Fit {
        Fit::new(room, n as f32 * step)
    }
    /// A list `tall` high in the box `area`.
    pub fn within(area: &Area, tall: f32) -> Fit {
        let fit = Fit::new(area.size[1], tall);
        Fit {
            track: area.track.unwrap_or(fit.track),
            start: area.at[1],
            ..fit
        }
    }
    /// A list `tall` high in the box `name` of `layout`.
    pub fn in_layout(layout: &Layout, name: &str, tall: f32) -> Fit {
        let (room, track) = crate::screen::room_and_track(layout, name);
        let fit = Fit::new(room, tall);
        fit.on_track(track.unwrap_or(fit.track))
    }
    /// The same with a track so high.
    pub fn on_track(self, track: f32) -> Fit {
        Fit { track, ..self }
    }
    pub fn fits(self) -> bool {
        self.tall <= self.room
    }
    fn thumb(self) -> f32 {
        (self.track * self.room / self.tall.max(1.0)).clamp(WIDE, self.track.max(WIDE))
    }
    /// How far the thumb can go.
    fn way(self) -> f32 {
        if self.fits() {
            0.0
        } else {
            self.track - self.thumb()
        }
    }
    /// How far the thumb goes for the list to move by its box's height.
    fn page(self) -> f32 {
        self.way() * self.room / (self.tall - self.room).max(1.0)
    }
    /// How far down the bar the arrow under the track starts.
    fn foot(self) -> f32 {
        (SCROLL_ARROW + self.track).min(self.room - SCROLL_ARROW + 1.0)
    }
}

/// How many whole pixels a list `far` past its box shows as, in a box that
/// starts at `start`.
fn cut(far: f32, start: f32) -> f32 {
    let part = ((start * 8.0).round() / 8.0).rem_euclid(1.0);
    // Not for what is over by the arithmetic alone.
    (far - part - 0.01).ceil().max(0.0)
}

impl Bar {
    /// At the far end, however long the list (`0x705b60` with 1).
    pub const END: Bar = Bar(f32::INFINITY);

    /// With `above` pixels of the list over its box.
    pub fn at(above: f32, fit: Fit) -> Bar {
        let hidden = (fit.tall - fit.room).max(1.0);
        Bar(fit.way() * above.clamp(0.0, hidden) / hidden)
    }

    /// How many pixels of the list are above its box. The original cuts a
    /// row's place on the screen to a whole pixel, so a list 90.1 up shows
    /// as 91, but as 90 in a box that starts on half a pixel.
    pub fn above(self, fit: Fit) -> f32 {
        cut(self.exactly_above(fit), fit.start)
    }

    /// The same, not yet on a whole pixel.
    pub fn exactly_above(self, fit: Fit) -> f32 {
        let way = fit.way();
        if way <= 0.0 {
            return 0.0;
        }
        self.0.min(way) / way * (fit.tall - fit.room)
    }

    /// The bar as its list is filled again: its thumb stays where it is
    /// (`0x517cd0` leaves it alone), or comes back to the end of its way if
    /// it is now past it (`0x706c10`). A list that fits leaves it too.
    pub fn refilled(self, fit: Fit) -> Bar {
        if fit.fits() {
            self
        } else {
            Bar(self.0.min(fit.way()))
        }
    }

    /// `n` presses of an arrow, or a [`PAGE`]. The wheel goes as so many
    /// ([`notch`]).
    pub fn step(self, n: isize, fit: Fit) -> Bar {
        if n.abs() == PAGE {
            return self.by(n.signum() as f32 * fit.page(), fit);
        }
        self.by(n as f32 * STEP, fit)
    }

    fn by(self, far: f32, fit: Fit) -> Bar {
        // Nothing moves the bar of a list that fits; its thumb is where it
        // was when the list grows again (seen on CURRENT DESIGNS).
        if fit.way() <= 0.0 {
            return self;
        }
        Bar((self.0.min(fit.way()) + far).clamp(0.0, fit.way()))
    }

    /// The bar after a press `y` down it: its arrows step, and its track
    /// moves the list by its box's height (`0x706b60`). A press on the
    /// thumb holds it, and it goes with the pointer ([`crate::thumb`]).
    pub fn press(self, y: f32, fit: Fit) -> Bar {
        if fit.way() <= 0.0 {
            return self;
        }
        if let Some([top, _]) = crate::thumb::dragged() {
            return Bar(top.min(fit.way()));
        }
        let at = self.0.min(fit.way());
        if y < SCROLL_ARROW {
            self.step(-1, fit)
        } else if y >= fit.foot() {
            self.step(1, fit)
        } else {
            match self.track(y, fit) {
                0 => {
                    crate::thumb::grab(at, fit.way());
                    self
                }
                way => self.by(way as f32 * fit.page(), fit),
            }
        }
    }

    /// Which way a press `y` down the bar moves the list by its box's
    /// height: -1 on the track over the thumb, 1 under it, 0 elsewhere.
    pub fn track(self, y: f32, fit: Fit) -> i8 {
        let (at, y) = (self.0.min(fit.way()), y - SCROLL_ARROW);
        if crate::thumb::dragged().is_some() || y < 0.0 || y >= fit.foot() - SCROLL_ARROW {
            0
        } else if y < at {
            -1
        } else {
            i8::from(y >= at + fit.thumb())
        }
    }

    /// Puts the bar of the box `name` of `layout` in `view`: its thumb, or
    /// greyed arrows with nothing to scroll.
    pub fn show(self, layout: &Layout, name: &str, fit: Fit, view: &mut View) {
        if let Some(thumb) = crate::screen::bar_name(layout, name) {
            self.show_thumb(&thumb, fit, view);
        }
    }

    /// The same for the bar whose thumb is called `thumb`, where the box has
    /// no name.
    pub fn show_thumb(self, thumb: &str, fit: Fit, view: &mut View) {
        if fit.fits() {
            view.still.push(thumb.to_owned());
        } else {
            view.thumbs.insert(thumb.to_owned(), self.thumb(fit));
        }
    }

    /// Where the view puts the thumb (`View::thumbs`).
    pub fn thumb(self, fit: Fit) -> [f32; 2] {
        let track = fit.track;
        [self.0.min(fit.way()) / track, fit.thumb() / track]
    }
}

/// The bar along the foot of a picture wider than its box (`SCRLTHMB` with
/// flag 1). Its thumb goes as an upright one's does, but after an arrow the
/// original takes the picture's place from the thumb's part of the whole
/// track, not of the way it can go (`0x706950`). So the arrows never show
/// the picture's far end, and the first press there jumps back (kept:
/// `docs/original-bugs.md`; 1.3 goes by [`Across::even`]). [`Fit`]'s `room` and `tall` are widths here.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Across {
    thumb: Bar,
    /// An arrow moved it last.
    stepped: bool,
}

impl Across {
    /// At the far end.
    pub const END: Across = Across {
        thumb: Bar::END,
        stepped: false,
    };

    /// With `past` pixels of the picture left of its box.
    pub fn at(past: f32, fit: Fit) -> Across {
        Across {
            thumb: Bar::at(past, fit),
            stepped: false,
        }
    }

    /// How many pixels of the picture are left of its box.
    pub fn past(self, fit: Fit) -> f32 {
        if !self.stepped || fit.way() <= 0.0 {
            return self.thumb.above(fit);
        }
        cut(
            self.thumb.0.min(fit.way()) / fit.track * (fit.tall - fit.room),
            fit.start,
        )
    }

    /// `n` presses of the right arrow.
    pub fn step(self, n: isize, fit: Fit) -> Across {
        Across {
            thumb: self.thumb.step(n, fit),
            stepped: true,
        }
    }

    /// The same bar with the picture where its thumb says, also after an
    /// arrow: 1.3's.
    pub fn even(self) -> Across {
        Across {
            stepped: false,
            ..self
        }
    }

    /// Where the view puts the thumb (`View::thumbs`).
    pub fn thumb(self, fit: Fit) -> [f32; 2] {
        self.thumb.thumb(fit)
    }

    /// The bar after a press `x` along it, as [`Bar::press`]. The track
    /// moves the picture from where it is, and the thumb after it.
    pub fn press(self, x: f32, fit: Fit) -> Across {
        let on = |thumb| Across {
            thumb,
            stepped: false,
        };
        if let Some([left, _]) = crate::thumb::dragged() {
            return on(Bar(left.min(fit.way())));
        }
        if x < SCROLL_ARROW {
            return self.step(-1, fit);
        }
        if x >= fit.room - SCROLL_ARROW {
            return self.step(1, fit);
        }
        if fit.way() <= 0.0 {
            return self;
        }
        let at = self.thumb.0.min(fit.way());
        let by = if x - SCROLL_ARROW < at {
            -fit.page()
        } else if x - SCROLL_ARROW >= at + fit.thumb() {
            fit.page()
        } else {
            crate::thumb::grab_across(at, fit.way());
            return on(Bar(at));
        };
        let shown = self.past(fit) / (fit.tall - fit.room) * fit.way();
        on(Bar(shown).by(by, fit))
    }

    /// Puts the bar whose thumb is called `thumb` in `view`.
    pub fn show_thumb(self, thumb: &str, fit: Fit, view: &mut View) {
        self.thumb.show_thumb(thumb, fit, view);
    }
}

/// The bar of a list that moves by whole lines (the original's
/// `SDYNHOOK`): the first line that shows, and where a drag left its thumb,
/// which need not be a line's own place.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lines {
    first: usize,
    left: Option<f32>,
}

/// A list of `total` lines, `shown` of them at a time (the layout says how
/// many), with a bar `room` high.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineFit {
    pub room: f32,
    pub total: usize,
    pub shown: usize,
}

impl LineFit {
    fn last(self) -> usize {
        self.total.saturating_sub(self.shown)
    }
    fn track(self) -> f32 {
        (self.room - 2.0 * SCROLL_ARROW).max(WIDE)
    }
    fn thumb(self) -> f32 {
        let long = self.track() * self.shown as f32 / self.total.max(1) as f32;
        long.clamp(WIDE, self.track())
    }
    fn way(self) -> f32 {
        (self.track() - 1.0 - self.thumb()).max(0.0)
    }
}

impl Lines {
    /// The first line that shows.
    pub fn first(self, fit: LineFit) -> usize {
        self.first.min(fit.last())
    }

    /// Where the bar was, as its lines changed (`0x4c8760`: the thumb gives
    /// its line back, `0x707380`), or as little further as shows line
    /// `picked` (`0x705260`).
    pub fn kept(self, picked: Option<usize>, fit: LineFit) -> Lines {
        let was = self.first(fit);
        let first = picked.map_or(was, |i| was.min(i).max((i + 1).saturating_sub(fit.shown)));
        Lines { first, left: None }
    }

    /// `n` lines down: one for an arrow or a notch of the wheel
    /// (`0x7074f0`, `0x7075a0`), or a [`PAGE`].
    pub fn step(self, n: isize, fit: LineFit) -> Lines {
        let n = lines(n, fit.shown);
        let first = self.first(fit).saturating_add_signed(n).min(fit.last());
        Lines { first, left: None }
    }

    fn top(self, fit: LineFit) -> f32 {
        let own = self.first(fit) as f32 / fit.last().max(1) as f32 * fit.way();
        self.left.unwrap_or(own).min(fit.way())
    }

    /// The bar after a press `y` down it: a line by the arrows, a page by
    /// the track (`0x707450`), and a dragged thumb's line rounded down
    /// (`0x707380`).
    pub fn press(self, y: f32, fit: LineFit) -> Lines {
        if let Some([top, way]) = crate::thumb::dragged() {
            let first = (fit.last() as f32 * top / way.max(1.0)) as usize;
            let left = Some(top);
            return Lines { first, left };
        }
        let page = fit.shown as isize;
        let on = y - SCROLL_ARROW;
        if on < 0.0 {
            self.step(-1, fit)
        } else if y >= fit.room - SCROLL_ARROW {
            self.step(1, fit)
        } else if on < self.top(fit) {
            self.step(-page, fit)
        } else if on >= self.top(fit) + fit.thumb() {
            self.step(page, fit)
        } else {
            crate::thumb::grab(self.top(fit), fit.way());
            self
        }
    }

    /// Puts the bar in the box `name` of `layout`, which holds the list and
    /// its bar, in `view`.
    pub fn show(self, layout: &Layout, name: &str, fit: LineFit, view: &mut View) {
        let Some(thumb) = crate::screen::line_bar_name(layout, name) else {
            return;
        };
        if fit.last() == 0 {
            view.still.push(thumb);
        } else {
            let at = [self.top(fit), fit.thumb()].map(|p| p / fit.track());
            view.thumbs.insert(thumb, at);
        }
    }
}

thread_local! {
    /// How tall each list's rows were last drawn, by its box: only the
    /// painter knows how words wrap, and a click has none.
    static DRAWN: RefCell<BTreeMap<&'static str, Vec<f32>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Keeps how tall the rows of box `name` are.
pub fn keep(name: &'static str, rows: Vec<f32>) {
    DRAWN.with(|d| d.borrow_mut().insert(name, rows));
}

/// How tall the rows of box `name` were last drawn.
pub fn kept(name: &str) -> Vec<f32> {
    DRAWN.with(|d| d.borrow().get(name).cloned().unwrap_or_default())
}

/// How the list of the box `area` fits it.
pub fn fit(area: &Area, rows: &[f32]) -> Fit {
    Fit::within(area, rows.iter().sum())
}

/// The row under `y` down the list.
pub fn row_at(rows: &[f32], y: f32) -> Option<usize> {
    let mut top = 0.0;
    rows.iter().position(|h| {
        let inside = y >= top && y < top + h;
        top += h;
        inside
    })
}

/// Whether `q` is on the bar down the right edge of the box `area`.
pub fn over(area: &Area, q: [f32; 2]) -> bool {
    area.contains(q) && q[0] >= area.at[0] + area.size[0] - WIDE
}

/// What of `drawn` shows between the top and the foot of the box `area`.
pub fn within(drawn: Vec<Placed>, area: &Area) -> Vec<Placed> {
    let lo = [f32::MIN, area.at[1]];
    let hi = [f32::MAX, area.at[1] + area.size[1]];
    let cut = |p| crate::image::clipped(p, lo, hi);
    drawn.into_iter().filter_map(cut).collect()
}

/// The rows of a list with `above` pixels of it over its box, `room` high,
/// that show in it, whole or cut, and how far down the box each starts.
pub fn showing(rows: &[f32], above: f32, room: f32) -> Vec<(usize, f32)> {
    let mut y = -above;
    let mut out = Vec::new();
    for (i, h) in rows.iter().enumerate() {
        if y >= room {
            break;
        }
        if y + h > 0.0 {
            out.push((i, y));
        }
        y += h;
    }
    out
}

/// Cuts a picture to what is between two corners; `None` when nothing is
/// left of it.
pub fn clip(mut p: Placed, [from, to]: [[f32; 2]; 2]) -> Option<Placed> {
    let own = [p.image.width as f32, p.image.height as f32];
    let (mut start, mut left) = ([0u32; 2], [p.image.width, p.image.height]);
    let (mut at, mut size) = (p.at, p.size);
    for i in 0..2 {
        if p.at[i] >= from[i] && p.at[i] + p.size[i] <= to[i] {
            continue;
        }
        let k = own[i] / p.size[i].max(f32::MIN_POSITIVE);
        let first = ((from[i] - p.at[i]).max(0.0) * k).ceil();
        let last = ((to[i] - p.at[i]) * k).min(own[i]).floor();
        if last - first < 1.0 {
            // A stretched pixel (a flat ground) is cut by its size alone.
            let (a, b) = (p.at[i].max(from[i]), (p.at[i] + p.size[i]).min(to[i]));
            if k >= 1.0 || b <= a {
                return None;
            }
            (at[i], size[i]) = (a, b - a);
            continue;
        }
        (start[i], left[i]) = (first as u32, (last - first) as u32);
        at[i] = p.at[i] + first / k;
        size[i] = (last - first) / k;
    }
    if start != [0; 2] || left != [p.image.width, p.image.height] {
        p.image = p.image.crop(start[0], start[1], left[0], left[1]);
    }
    (p.at, p.size) = (at, size);
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;

    #[test]
    fn a_bar_goes_five_pixels_a_press_to_the_very_end() {
        // Nine rows of 20 in the propose panel's 112.
        let fit = Fit::new(112.0, 180.0);
        let one = Bar::default().step(1, fit);
        assert_eq!(one.0, 5.0);
        // Of a way of 82 - 82 * 112 / 180 the list goes 68.
        assert_eq!(one.above(fit), (5.0 / fit.way() * 68.0_f32).ceil());
        let end = one.step(50, fit);
        assert_eq!(end.above(fit), 68.0);
        assert_eq!(end.press(105.0, fit), end);
        assert_eq!(end.press(2.0, fit).0, fit.way() - 5.0);
        assert_eq!(end.step(-50, fit), Bar::default());
        // On the thumb nothing, past it a thumb's length.
        assert_eq!(one.press(25.0, fit), one);
        assert_eq!(one.press(95.0, fit).above(fit), 68.0);
    }

    /// Read from the original's memory and its screen after presses of the
    /// down arrow: how far its lists have gone, and how far they show.
    #[test]
    fn lists_show_on_the_pixel_the_original_s_do() {
        let fit = |room, tall, track| Fit::new(room, tall).on_track(track);
        let half = Fit {
            start: 221.5,
            ..fit(176.0, 330.0, 147.0)
        };
        let saves = |n: f32| Fit {
            tall: n * 30.0,
            ..half
        };
        for (what, fit, n, far, shows) in [
            (
                "a Master's note",
                fit(168.0, 364.0, 138.0),
                1,
                13.1884,
                14.0,
            ),
            (
                "a Master's note",
                fit(168.0, 364.0, 138.0),
                3,
                39.5652,
                40.0,
            ),
            ("a technology", fit(163.0, 392.0, 134.0), 1, 14.6269, 15.0),
            ("a technology", fit(163.0, 392.0, 134.0), 2, 29.2537, 30.0),
            ("HISTORY", fit(150.0, 200.0, 121.0), 1, 8.2645, 9.0),
            ("HISTORY", fit(150.0, 200.0, 121.0), 3, 24.7934, 25.0),
            ("the SitRep", fit(401.0, 2525.0, 372.0), 1, 33.9382, 34.0),
            ("the SitRep", fit(401.0, 2525.0, 372.0), 3, 101.8145, 102.0),
            ("topics", fit(395.0, 3801.0, 363.0), 1, 52.3554, 53.0),
            ("topics", fit(395.0, 3801.0, 363.0), 3, 157.0661, 158.0),
            ("LOAD GAME", half, 1, 11.2245, 11.0),
            ("LOAD GAME", half, 2, 22.4490, 22.0),
            ("LOAD GAME", half, 3, 33.6735, 34.0),
            // How far a press goes hangs on how many saves there are.
            ("29 saves", saves(29.0), 1, 29.5918, 30.0),
            ("29 saves", saves(29.0), 2, 59.1837, 59.0),
            ("29 saves", saves(29.0), 3, 88.7755, 89.0),
            ("61 saves", saves(61.0), 1, 62.6515, 63.0),
            ("61 saves", saves(61.0), 2, 125.303, 125.0),
            ("61 saves", saves(61.0), 3, 187.9545, 188.0),
        ] {
            let bar = Bar::default().step(n, fit);
            let off = (bar.exactly_above(fit) - far).abs();
            assert!(off < 0.001, "{what} after {n}: {off} off");
            assert_eq!(bar.above(fit), shows, "{what} after {n}");
        }
    }

    /// The heights the code gives boxes and tracks are the layouts' own.
    #[test]
    fn the_tracks_are_the_layouts_own() {
        use crate::{main_screen as ms, setup};
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let files = crate::assets::Assets::layouts(&install).unwrap();
        let layouts: Vec<_> = files.into_iter().flat_map(|(_, f)| f.layouts).collect();
        let all = |name: &str| {
            let of = |l| crate::screen::room_and_track(l, name);
            let found: Vec<(f32, f32)> = layouts
                .iter()
                .filter_map(|l| Some((of(l).0, of(l).1?)))
                .collect();
            assert!(!found.is_empty(), "{name}");
            found
        };
        let [_, graph] = ms::graph_fits([1000.0; 2], [518.0, 362.0]);
        for (name, fit) in [
            (ms::MATRIX_LIST, ms::matrix_fit(9)),
            (ms::HISTORY_LIST, ms::history_fit(9)),
            (setup::GAMES, setup::games_fit(9)),
        ] {
            for found in all(name) {
                assert_eq!(found, (fit.room, fit.track), "{name}");
            }
        }
        // The graph's bar is beside its box, not in it.
        let graphs = layouts
            .iter()
            .find(|l| l.name == "Victory_Powergraph_Panel");
        let mut sizes = graphs.unwrap().nodes.iter().filter_map(|n| n.size());
        assert!(sizes.any(|s| s == [15.0, graph.track]), "{graph:?}");
        // Saves, research items, battle reports and forces: 29 less.
        for name in ["GListRct", ms::RESEARCH_ITEMS, "BtRepRct", "TFrcsRct"] {
            for (room, track) in all(name) {
                assert_eq!(room - track, 29.0, "{name}");
            }
        }
        assert!(all("ListRect").contains(&(395.0, 363.0)), "the topics");
        assert!(all("FormsRct").contains(&(215.0, 186.0)), "a force's units");
    }

    /// The HISTORY graph at turn 200: 1000 wide in a box of 518.
    #[test]
    fn a_bar_across_steps_by_the_whole_track() {
        let fit = Fit::new(518.0, 1000.0);
        let (track, way) = (488.0_f32, 488.0 - 488.0 * 0.518);
        assert_eq!(Across::END.past(fit), 482.0);
        assert_eq!(Across::default().past(fit), 0.0);
        // The right arrow at the end jumps back, and never gets there.
        let end = Across::END.press(510.0, fit);
        assert_eq!(end.past(fit), (way / track * 482.0).ceil());
        assert_eq!(end.step(9, fit).past(fit), end.past(fit));
        assert_eq!(
            end.press(5.0, fit).past(fit),
            ((way - 5.0) / track * 482.0).ceil()
        );
        // The track moves by the box's width, to the very end.
        assert_eq!(end.press(20.0, fit).past(fit), 0.0);
        assert_eq!(Across::default().press(500.0, fit).past(fit), 482.0);
        // A held thumb goes to the end too, and holding it alone puts the
        // picture where the thumb says.
        let held = crate::thumb::press([0.0; 2], || end.press(450.0, fit));
        assert_eq!(held.past(fit), 482.0);
        let mut to = held;
        crate::thumb::moved([-way / 2.0, 70.0], || to = held.press(450.0, fit));
        assert_eq!(to.past(fit), 241.0);
        crate::thumb::release();
        // With nothing to scroll it stays.
        let fits = Fit::new(518.0, 518.0);
        for x in [5.0, 200.0, 510.0] {
            assert_eq!(Across::END.press(x, fits).past(fits), 0.0);
        }
    }

    #[test]
    fn a_held_thumb_follows_the_pointer() {
        let fit = Fit::new(112.0, 180.0);
        let one = Bar::default().step(1, fit);
        let bar = crate::thumb::press([300.0, 25.0], || one.press(25.0, fit));
        assert_eq!(bar, one);
        let mut to = bar;
        crate::thumb::again(4.0, || to = bar.press(25.0, fit));
        assert_eq!(to.0, 9.0);
        // From where it was taken, not from where it is.
        crate::thumb::again(6.0, || to = to.press(25.0, fit));
        assert_eq!(to.0, 11.0);
        crate::thumb::again(500.0, || to = to.press(25.0, fit));
        assert_eq!(to.above(fit), 68.0);
        crate::thumb::again(-500.0, || to = to.press(25.0, fit));
        assert_eq!(to, Bar::default());
        crate::thumb::release();
    }

    #[test]
    fn a_list_of_lines_moves_by_whole_lines() {
        // The Planets list: four lines in 310.
        let fit = LineFit {
            room: 310.0,
            total: 14,
            shown: 4,
        };
        let top = Lines::default();
        assert_eq!(top.press(300.0, fit).first(fit), 1);
        assert_eq!(top.press(250.0, fit).first(fit), 4);
        assert_eq!(top.step(50, fit).first(fit), 10);
        assert_eq!(top.step(50, fit).press(5.0, fit).first(fit), 9);
        // A drag rounds down, and the thumb stays where it was left.
        let mut to = crate::thumb::press([0.0, 20.0], || top.press(20.0, fit));
        assert_eq!(to, top);
        let line = fit.way() / 10.0;
        crate::thumb::again(line * 2.9, || to = to.press(20.0, fit));
        assert_eq!((to.first(fit), to.top(fit)), (2, line * 2.9));
        crate::thumb::again(500.0, || to = to.press(20.0, fit));
        assert_eq!(to.first(fit), 10);
        crate::thumb::release();
        // A picked line is brought just into view.
        assert_eq!(top.kept(Some(3), fit), top);
        assert_eq!(top.kept(Some(9), fit).first(fit), 6);
        let at = top.step(5, fit);
        assert_eq!(at.kept(None, fit), at);
        assert_eq!(at.kept(Some(7), fit), at);
        assert_eq!(at.kept(Some(2), fit).first(fit), 2);
        assert_eq!(at.kept(None, LineFit { total: 6, ..fit }).first, 2);
    }

    #[test]
    fn a_list_that_fits_does_not_move() {
        let fit = Fit::new(60.0, 60.0);
        assert!(fit.fits());
        assert_eq!(Bar(30.0).above(fit), 0.0);
        assert_eq!(Bar(30.0).step(3, fit), Bar(30.0));
        assert_eq!(Bar(30.0).press(5.0, fit), Bar(30.0));
    }

    #[test]
    fn a_picture_is_cut_on_every_side() {
        let p = Placed {
            image: Image::new(20, 10),
            at: [0.0, 0.0],
            size: [20.0, 10.0],
        };
        let c = clip(p.clone(), [[5.0, 2.0], [15.0, 8.0]]).unwrap();
        assert_eq!((c.at, c.size), ([5.0, 2.0], [10.0, 6.0]));
        assert_eq!((c.image.width, c.image.height), (10, 6));
        assert!(clip(p, [[20.0, 0.0], [30.0, 10.0]]).is_none());
        let flat = Placed {
            image: Image::new(1, 1),
            at: [0.0, 0.0],
            size: [100.0, 100.0],
        };
        let c = clip(flat, [[10.0, 0.0], [60.0, 200.0]]).unwrap();
        assert_eq!((c.at, c.size), ([10.0, 0.0], [50.0, 100.0]));
    }
}
