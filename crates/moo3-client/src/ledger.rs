//! The finance screen's ledger as the original draws it: a row a line
//! from the layout's own template, and the total set apart.

use moo3_data::layout::Layout;

use crate::image::Placed;
use crate::main_screen::Table;
use crate::screen::{self, Area, Painter, View};

/// The two boxes, and the row template (`budLedIE`) inside each.
pub const INCOME: &str = "budLIncR";
pub const EXPENSES: &str = "budLExpR";
const ROW: &str = "budLedIE";

/// The ledger rows of `t` in its box `area`; none for another table. The
/// last row of `t` is the total.
///
/// The original fills the box's template with the first line and copies it
/// one row height down for each line after it (`0x420ff0`, `0x421070`,
/// `0x5649c0`). The income's total goes to the foot of its box
/// (`0x420ed0`: a `tUINodeRectAutoPosition` lining both bottoms up), the
/// expenses' one empty row below the last line (`0x420f80`).
pub fn rows(
    layout: &Layout,
    area: &Area,
    t: &Table,
    paint: &mut dyn Painter,
) -> Option<Vec<Placed>> {
    if t.rect != INCOME && t.rect != EXPENSES {
        return None;
    }
    let row = screen::child_named(layout, t.rect, ROW)?;
    let (pos, size) = (row.position()?, row.size()?);
    // The template's two texts, the line's name and its figure, have no
    // names of their own in the layout.
    let cells: Vec<String> = layout
        .children(row)
        .iter()
        .filter_map(|c| c.position())
        .map(|p| format!("{ROW}/@{},{}", p[0], p[1]))
        .collect();
    let mut out = Vec::new();
    for (i, words) in t.rows.iter().enumerate() {
        let total = i + 1 == t.rows.len();
        let down = match (total, t.rect) {
            (false, _) => pos[1] + size[1] * i as f32,
            (true, INCOME) => area.size[1] - size[1],
            (true, _) => pos[1] + size[1] * (i + 1) as f32,
        };
        // The font is a little higher than the row's texts, which must not
        // make it smaller.
        let mut view = View {
            unwrapped: true,
            ..View::default()
        };
        view.texts
            .extend(cells.iter().cloned().zip(words.iter().cloned()));
        let at = [area.at[0] + pos[0], area.at[1] + down];
        out.extend(screen::lay_out_node_at(layout, row, at, &view, paint));
    }
    Some(out)
}

/// Moves the top bar's estimate to follow its treasury, however wide that
/// is: the two sit in a row (`BudgDspR`, an `AUTOSTCK`), and `0x450220`
/// gives the treasury's rect the width of its words.
pub fn follow_treasury(layout: &Layout, view: &mut View, paint: &mut dyn Painter) {
    /// The row's gap between two rects (`AUTOSTCK`'s last field).
    const GAP: f32 = 4.0;
    let rect = |name: &str| {
        let named = |n: &&moo3_data::layout::Node| {
            n.kind == moo3_data::layout::Kind::Rect && n.name.text() == name
        };
        layout.nodes.iter().find(named)
    };
    let (Some(treasury), Some(estimate)) = (rect("EmpBudgR"), rect("EmpCEstR")) else {
        return;
    };
    let hooks = layout.hooks(treasury);
    let style = hooks.iter().find_map(|h| screen::TextStyle::of(h));
    let (Some(words), Some(style)) = (view.texts.get("EmpBudgR"), style) else {
        return;
    };
    let Some(image) = paint.text(words, &style) else {
        return;
    };
    let k = paint.scale();
    let wide = (image.width as f32 / k).round();
    // The space before a lone digit counts in the width but is trimmed off
    // when drawn: the digit moves over by it.
    let digit = paint.text(words.trim_start(), &style);
    let space = digit.map_or(0.0, |d| wide - (d.width as f32 / k).round());
    let (Some(from), Some(to)) = (treasury.position(), estimate.position()) else {
        return;
    };
    view.shift.insert("EmpBudgR".into(), [space, 0.0]);
    view.shift
        .insert("EmpCEstR".into(), [from[0] + wide + GAP - to[0], 0.0]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;
    use crate::screen::TextStyle;
    use moo3_data::layout::{Kind, Node, Tag, Value};

    fn tag(s: &str) -> Tag {
        let mut b = [b' '; 8];
        b[8 - s.len()..].copy_from_slice(s.as_bytes());
        Tag(b)
    }

    /// A rect: its first child, parent, next sibling and first hook.
    fn rect(id: u32, name: &str, links: [u32; 4], pos: [f32; 2], size: [f32; 2]) -> Node {
        let [child, parent, next, hook] = links;
        let mut values = [child, parent, 0, next, hook].map(Value::U32).to_vec();
        let float = |v: f32| Value::U32(v.to_bits());
        values.extend([1.0, 1.0, 1.0, pos[0], pos[1], 0.0].map(float));
        values.extend([Value::U16(0), Value::U16(0), Value::U16(0)]);
        values.extend([0.0, 0.0, 0.0, size[0], size[1], 0.0].map(float));
        Node {
            id,
            class: tag("EUINRECT"),
            name: tag(name),
            kind: Kind::Rect,
            values,
        }
    }

    fn text_hook(id: u32, owner: u32, flags: u16) -> Node {
        Node {
            id,
            class: tag("SRTEXT"),
            name: tag(""),
            kind: Kind::Hook,
            values: vec![
                Value::U32(owner),
                Value::U32(0),
                Value::U32(0),
                Value::WStr("#~ERROR~#".into()),
                Value::Tag(tag("~ERROR~")),
                Value::U32(f32::to_bits(14.0)),
                Value::U16(0),
                Value::U16(flags),
                Value::U8(1),
                Value::U32(f32::to_bits(1.0)),
                Value::U8(0),
                Value::U8(0),
            ],
        }
    }

    /// A box of `size` with the template at `at`, as `BudgetScreen` has it.
    fn boxed(name: &str, size: [f32; 2], at: [f32; 2], row: [f32; 2], figure: f32) -> Layout {
        Layout {
            name: "Ledger".into(),
            flags: 0,
            nodes: vec![
                rect(1, name, [2, 0, 0, 0], [100.0, 50.0], size),
                rect(2, ROW, [3, 1, 0, 0], at, row),
                rect(3, "", [0, 2, 4, 30], [5.0, 1.0], [222.0, 16.0]),
                rect(4, "", [0, 2, 0, 40], [figure, 1.0], [73.0, 16.0]),
                text_hook(30, 3, 0xa4),
                text_hook(40, 4, 0xa1),
            ],
        }
    }

    /// Text five pixels a letter and as high as the real font 1 (16.8 at 14
    /// points, more than the cells' 16), keeping what was written.
    struct Fake(Vec<String>);

    impl Painter for Fake {
        fn picture(&mut self, _: &str) -> Option<Image> {
            None
        }
        fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image> {
            assert_eq!(style.size, 14.0, "the template's own size");
            assert_eq!(style.colour, Some([0, 0, 0]), "and its black");
            self.0.push(line.to_owned());
            Some(Image::new(line.len() as u32 * 5, 17))
        }
        /// Measured without being written.
        fn measure(&mut self, line: &str, _: &TextStyle) -> Option<f32> {
            Some(line.len() as f32 * 5.0)
        }
    }

    fn drawn(l: &Layout, rect: &'static str, lines: usize) -> (Vec<Placed>, Vec<String>) {
        let mut t = Table::new(rect, &[40, 720], &["", ""]);
        for i in 0..lines {
            t.rows.push(vec![format!("Line{i}"), format!("{i} AU")]);
        }
        t.rows.push(vec!["Total".into(), "1,234 AU".into()]);
        let areas = screen::areas(l, [0.0, 0.0], &View::default());
        let area = areas.iter().find(|a| a.name == rect).unwrap();
        let mut fake = Fake(Vec::new());
        let placed = rows(l, area, &t, &mut fake).unwrap();
        (placed, fake.0)
    }

    #[test]
    fn income_rows_are_the_templates_height_apart_and_the_total_at_the_foot() {
        let l = boxed(INCOME, [344.0, 318.0], [14.0, 33.0], [324.0, 30.0], 237.0);
        let (placed, words) = drawn(&l, INCOME, 7);
        assert_eq!(words.len(), 16);
        assert_eq!(words[14..], ["Total", "1,234 AU"]);
        // The box is at 100, 50 and the template at 14, 33 in it.
        for (i, line) in placed.chunks(2).take(7).enumerate() {
            let y = 50.0 + 33.0 + 1.0 + 30.0 * i as f32;
            assert_eq!(line[0].at, [119.0, y], "line {i}");
            let right = line[1].at[0] + line[1].size[0];
            assert_eq!((right, line[1].at[1]), (100.0 + 14.0 + 237.0 + 73.0, y));
        }
        // The total's row ends where the box does.
        assert_eq!(placed[14].at[1], 50.0 + 318.0 - 30.0 + 1.0);
        // It stays there when a line is left out.
        let (placed, _) = drawn(&l, INCOME, 5);
        assert_eq!(placed[10].at[1], 50.0 + 318.0 - 30.0 + 1.0);
    }

    #[test]
    fn the_expenses_total_is_a_row_below_the_last_line() {
        let l = boxed(EXPENSES, [343.0, 295.0], [12.0, 33.0], [323.0, 23.0], 239.0);
        let (placed, _) = drawn(&l, EXPENSES, 9);
        assert_eq!(placed[2].at[1] - placed[0].at[1], 23.0);
        assert_eq!(placed[18].at[1], 50.0 + 33.0 + 23.0 * 10.0 + 1.0);
        let (placed, _) = drawn(&l, EXPENSES, 8);
        assert_eq!(placed[16].at[1], 50.0 + 33.0 + 23.0 * 9.0 + 1.0);
    }

    #[test]
    fn other_tables_are_not_the_ledgers() {
        let l = boxed("Other", [344.0, 318.0], [14.0, 33.0], [324.0, 30.0], 237.0);
        let areas = screen::areas(&l, [0.0, 0.0], &View::default());
        let t = Table::new("Other", &[0], &[""]);
        assert!(rows(&l, &areas[0], &t, &mut Fake(Vec::new())).is_none());
    }

    #[test]
    fn the_estimate_stands_four_pixels_after_the_treasury() {
        let layout = Layout {
            name: "Bar".into(),
            flags: 0,
            nodes: vec![
                rect(1, "BudgDspR", [2, 0, 0, 0], [22.0, 0.0], [188.0, 16.0]),
                rect(2, "EmpBudgR", [0, 1, 3, 20], [28.0, 0.0], [15.0, 16.0]),
                rect(3, "EmpCEstR", [0, 1, 0, 30], [47.0, 0.0], [15.0, 16.0]),
                text_hook(20, 2, 0xa4),
                text_hook(30, 3, 0xa4),
            ],
        };
        let mut view = View::default();
        // The space before a lone digit is not drawn, so the digit itself
        // moves over by it.
        for (words, own, x) in [
            ("1.9M", 28.0, 52.0),
            (" 7", 33.0, 42.0),
            ("-1000.0k", 28.0, 72.0),
        ] {
            view.texts.insert("EmpBudgR".into(), words.into());
            follow_treasury(&layout, &mut view, &mut Fake(Vec::new()));
            let moved = view.shift.get("EmpBudgR").map_or(0.0, |s| s[0]);
            assert_eq!(28.0 + moved, own, "{words}");
            assert_eq!(47.0 + view.shift["EmpCEstR"][0], x, "{words}");
        }
    }

    #[test]
    fn the_top_bar_writes_its_figures_short() {
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};
        let setup = EmpireSetup {
            name: "E".into(),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let mut state = GameState::with_empires(9, &GalaxyConfig::default(), &[setup]);
        let me = state.empires[0].id;
        state.empires[0].treasury = 1_924_463;
        state.empires[0].trade_income = 9587;
        state.empires[0].research = 12_345;
        let bar = |s: &GameState| crate::main_screen::view(s, Some(me), &[]);
        let v = bar(&state);
        assert_eq!(v.texts["EmpBudgR"], "1.9M");
        assert_eq!(v.texts["EmpCEstR"], "(+9.6k)");
        assert_eq!(v.texts["RschPrdR"], "12.3k ( 0)");
        assert_eq!(v.colours["EmpBudgR"], [0, 251, 0]);
        state.empires[0].treasury = -999_999;
        state.empires[0].trade_income = -2500;
        let v = bar(&state);
        assert_eq!(v.texts["EmpBudgR"], "-1000.0k");
        assert_eq!(v.texts["EmpCEstR"], "(-2.5k)");
        assert_eq!(v.colours["EmpBudgR"], [255, 0, 0]);
        // Nothing in the treasury is white, and a lone digit has a space
        // before it, as the original's `%2lld` writes it.
        state.empires[0].treasury = 0;
        state.empires[0].trade_income = 0;
        let v = bar(&state);
        assert_eq!(v.texts["EmpBudgR"], " 0");
        assert_eq!(v.texts["EmpCEstR"], "(+ 0)");
        assert_eq!(v.colours["EmpBudgR"], [255, 255, 255]);
    }
}
