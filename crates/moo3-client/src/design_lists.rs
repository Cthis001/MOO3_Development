//! SHIP DESIGN's two lists: CURRENT DESIGNS' designs and the design's parts.
//!
//! The original fills each with a row template of its own, one under the
//! other (`AUTOSTCK`, no gap), in a box that cuts them at its edges
//! (`SCRRHOOK`) and scrolls by pixels ([`crate::scroll_bar::Bar`]):
//! `0x517cd0` the designs, `0x516b40` the parts. The picked row's tile is
//! set to `c4white_semi` (`0x517c10`, `0x516630`).

use crate::image::Placed;
use crate::screen::{lay_out_node_at, row_shown, Area, Painter, View};
use crate::scroll_bar::{self, Bar, Fit, Reach};
use moo3_data::layout::Layout;

/// The picked row's tile.
const PICKED: &str = "c4white_semi";

/// One of the two lists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct List {
    /// The rect the rows are stacked in.
    pub rect: &'static str,
    /// The layout each row is made from.
    pub row: &'static str,
    /// How high a row is, and so how far apart rows are.
    pub step: f32,
    /// How much of the list its box shows.
    pub room: f32,
    /// How much higher than that the rect round list and bar is
    /// (`SCRRHOOK`): the height the list scrolls by.
    pub margin: f32,
    /// Its scroll bar's thumb.
    pub thumb: &'static str,
}

/// The designs on CURRENT DESIGNS (in `Tab10006`): five rows and the top of
/// a sixth.
pub const DESIGNS: List = List {
    rect: crate::main_screen::CURRENT_DESIGN_LIST,
    row: "CurrentDesignEntry",
    step: 17.0,
    room: 89.0,
    margin: 2.0,
    thumb: "SH000000",
};

/// The design's parts, on both tabs. The rect is 194 high in a box of 192.
/// By the layout its margin is 2 as well; the original was not seen
/// scrolling it.
pub const PARTS: List = List {
    rect: "SDBucket",
    row: "BucketItem",
    step: 15.0,
    room: 192.0,
    margin: 0.0,
    thumb: "SH000007",
};

impl List {
    /// How `rows` rows fit the box.
    pub fn fit(&self, rows: usize) -> Reach {
        Reach {
            fit: Fit {
                room: self.room + self.margin,
                tall: rows as f32 * self.step,
            },
            margin: self.margin,
        }
    }

    /// How many pixels of the list's `rows` rows are above its box. The
    /// original cuts a row's place on the screen to a whole pixel, so a
    /// list 90.1 up shows as 91.
    pub fn above(&self, rows: usize, bar: Bar) -> f32 {
        // Not for what is over by the arithmetic alone.
        (bar.exactly_above(self.fit(rows)) - 0.01).ceil().max(0.0)
    }

    /// The part of the list's rect `area` that its box shows.
    fn shown(&self, area: &Area) -> Area {
        let mut shown = area.clone();
        shown.size[1] = self.room;
        shown
    }

    /// The row of `rows` at `q`, with the list's sound.
    pub fn row_at(&self, area: &Area, q: [f32; 2], rows: usize, bar: Bar) -> Option<usize> {
        if !self.shown(area).contains(q) {
            return None;
        }
        let down = q[1] - area.at[1] + self.above(rows, bar);
        let row = (down / self.step) as usize;
        if row >= rows {
            return None;
        }
        crate::screen::set_pressed(crate::screen::LIST_PICK);
        Some(row)
    }

    /// How far down the scroll bar, right of the list, `q` is.
    pub fn bar_at(&self, area: &Area, q: [f32; 2]) -> Option<f32> {
        let [x, y] = [q[0] - area.at[0] - area.size[0], q[1] - area.at[1]];
        ((0.0..scroll_bar::WIDE).contains(&x) && (0.0..self.room).contains(&y)).then_some(y)
    }

    /// Whether `q` is on the list or its bar.
    pub fn over(&self, area: &Area, q: [f32; 2]) -> bool {
        self.shown(area).contains(q) || self.bar_at(area, q).is_some()
    }

    /// The rows, each from the template `row`, cut at the box's edges.
    pub fn drawn<'a>(
        &self,
        row: &Layout,
        area: &Area,
        words: impl ExactSizeIterator<Item = &'a str>,
        picked: Option<usize>,
        bar: Bar,
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let Some(root) = row.roots().next() else {
            return Vec::new();
        };
        let above = self.above(words.len(), bar);
        let mut out = Vec::new();
        for (i, words) in words.enumerate() {
            let y = i as f32 * self.step - above;
            if y + self.step <= 0.0 || y >= self.room {
                continue;
            }
            // The template is one rect with no name.
            let mut view = View {
                unwrapped: true,
                ..View::default()
            };
            view.texts.insert(String::new(), words.to_owned());
            if picked == Some(i) {
                view.tiles.insert(String::new(), PICKED.into());
            }
            let at = [area.at[0], area.at[1] + y];
            out.extend(lay_out_node_at(row, root, at, &view, paint));
            let size = [area.size[0], self.step];
            row_shown(self.rect, at, size, &self.shown(area));
        }
        scroll_bar::within(out, &self.shown(area))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(list: &List, size: [f32; 2]) -> Area {
        Area {
            name: list.rect.into(),
            at: [40.0, 100.0],
            size,
            opens: None,
            clickable: false,
            label: String::new(),
            press: "",
            rollover: None,
            local: [0.0, 0.0],
            lights: false,
            repeats: false,
            waits: false,
        }
    }

    /// A click at the middle of each row that shows picks it, at the top of
    /// the list and scrolled to its end.
    fn middles_pick(list: &List, size: [f32; 2], rows: usize) {
        let a = area(list, size);
        let fit = list.fit(rows);
        for bar in [Bar::default(), Bar::default().step(1000, fit)] {
            let mut seen = 0;
            for r in 0..rows {
                let y = (r as f32 + 0.5) * list.step - list.above(rows, bar);
                let q = [a.at[0] + 20.0, a.at[1] + y];
                let shows = (0.0..list.room).contains(&y);
                assert_eq!(list.row_at(&a, q, rows, bar), shows.then_some(r));
                seen += usize::from(shows);
            }
            assert_eq!(seen, rows.min((list.room / list.step).round() as usize));
        }
        // Under the last row is no row.
        let under = [a.at[0] + 20.0, a.at[1] + list.step + 1.0];
        assert_eq!(list.row_at(&a, under, 1, Bar::default()), None);
    }

    #[test]
    fn a_click_on_the_middle_of_a_design_picks_it() {
        middles_pick(&DESIGNS, [115.0, 89.0], 5);
        middles_pick(&DESIGNS, [115.0, 89.0], 23);
        // The sixth row's top four pixels show, and take a click.
        let a = area(&DESIGNS, [115.0, 89.0]);
        let sixth = |y: f32| DESIGNS.row_at(&a, [50.0, 100.0 + y], 9, Bar::default());
        assert_eq!([sixth(84.9), sixth(85.0)], [Some(4), Some(5)]);
        assert_eq!([sixth(88.9), sixth(89.0)], [Some(5), None]);
    }

    /// Measured in the original with 52 designs: pixels of the list above
    /// its box after presses of the arrow, clicks on the track and notches
    /// of the wheel.
    #[test]
    fn the_designs_scroll_as_the_original_s_do() {
        let above = |bar| DESIGNS.above(52, bar);
        let fit = DESIGNS.fit(52);
        let top = Bar::default();
        let arrows = [91, 181, 271, 361, 451, 541, 631, 721, 793, 793];
        let mut bar = top;
        for (n, far) in arrows.into_iter().enumerate() {
            bar = bar.press(80.0, fit);
            assert_eq!(above(bar), far as f32, "{} presses", n + 1);
        }
        let mut bar = top;
        for far in [91.0, 182.0, 273.0] {
            bar = bar.press(73.0, fit);
            assert_eq!(above(bar), far);
        }
        let mut bar = top;
        for (by, far) in [(4, 361.0), (4, 721.0), (4, 793.0), (-4, 433.0)] {
            bar = bar.step(by, fit);
            assert_eq!(above(bar), far);
        }
    }

    /// Hide Obsolete and the filters leave the thumb where it is; a longer
    /// thumb pushes it back for good (seen in the original).
    #[test]
    fn a_list_filled_again_keeps_its_thumb() {
        let end = Bar::default().step(100, DESIGNS.fit(52));
        let two = end.refilled(DESIGNS.fit(2)).step(-4, DESIGNS.fit(2));
        assert_eq!(DESIGNS.above(2, two), 0.0);
        assert_eq!(two.refilled(DESIGNS.fit(52)), end);
        let eleven = end.refilled(DESIGNS.fit(11));
        assert_eq!(DESIGNS.above(11, eleven), 96.0);
        assert_eq!(DESIGNS.above(52, eleven.refilled(DESIGNS.fit(52))), 546.0);
    }

    #[test]
    fn a_click_on_the_middle_of_a_part_picks_it() {
        middles_pick(&PARTS, [284.0, 194.0], 8);
        middles_pick(&PARTS, [284.0, 194.0], crate::main_screen::BUCKET_LINES);
    }

    #[test]
    fn the_bar_is_right_of_the_list() {
        let a = area(&DESIGNS, [115.0, 89.0]);
        assert_eq!(DESIGNS.bar_at(&a, [154.0, 120.0]), None);
        assert_eq!(DESIGNS.bar_at(&a, [155.0, 120.0]), Some(20.0));
        assert_eq!(DESIGNS.bar_at(&a, [170.0, 120.0]), None);
        assert!(DESIGNS.over(&a, [50.0, 120.0]) && DESIGNS.over(&a, [160.0, 120.0]));
        assert!(!DESIGNS.over(&a, [50.0, 190.0]));
    }

    /// The rows' heights are the layouts' own.
    #[test]
    fn the_steps_are_the_templates_heights() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let files = crate::assets::Assets::layouts(&install).unwrap();
        let layouts: Vec<_> = files.into_iter().flat_map(|(_, f)| f.layouts).collect();
        for list in [DESIGNS, PARTS] {
            let row = layouts.iter().find(|l| l.name == list.row).unwrap();
            let size = row.roots().next().unwrap().size().unwrap();
            assert_eq!(size[1], list.step, "{}", list.row);
        }
    }
}
