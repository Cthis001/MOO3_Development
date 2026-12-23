//! An open dropdown's list. The original's dropdowns (`DDMENUTX`,
//! `tDropDownMenuText`) open a list under their box, or above it where it
//! would run off the foot of the screen; a click on a line picks it and a
//! click anywhere else closes the list.

use crate::image::{Image, Placed};
use crate::screen::{self, Align, Area, Painter, TextStyle};

/// The sounds the pointer makes on a line (`DDWNROVR`), and the list when
/// it closes, whatever the click was on (`DDWNCLSE`).
pub const ROLLOVER: &str = "pulldwnroll";
pub const CLOSE: &str = "pulldwnclose";

/// How high the screen the lists open on is.
const SCREEN_HIGH: f32 = 600.0;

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

/// A list where it opens: its first line's corner and a line's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Dropdown {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub items: Vec<Item>,
    /// The line the box shows.
    pub picked: usize,
}

impl Dropdown {
    /// The list of the box at `at` of `size`.
    pub fn open(at: [f32; 2], size: [f32; 2], items: Vec<Item>, picked: usize) -> Dropdown {
        let tall = size[1] * items.len() as f32;
        let below = at[1] + size[1];
        let y = if below + tall <= SCREEN_HIGH {
            below
        } else {
            (at[1] - tall).max(0.0)
        };
        Dropdown {
            at: [at[0], y],
            size,
            items,
            picked,
        }
    }

    /// The line under `p`, greyed ones too.
    pub fn line_at(&self, p: [f32; 2]) -> Option<usize> {
        let across = (self.at[0]..self.at[0] + self.size[0]).contains(&p[0]);
        let line = ((p[1] - self.at[1]) / self.size[1]).floor();
        (across && line >= 0.0 && (line as usize) < self.items.len()).then_some(line as usize)
    }

    /// A line, for the pointer to find.
    fn area(&self, i: usize) -> Area {
        let at = [self.at[0], self.at[1] + self.size[1] * i as f32];
        Area {
            name: format!("dropDownLine{i}"),
            at,
            size: self.size,
            opens: None,
            clickable: true,
            label: String::new(),
            press: "",
            rollover: Some(ROLLOVER),
            local: at,
            lights: false,
        }
    }

    /// The list on a dark ground, the line the box shows lit.
    pub fn pictures(&self, paint: &mut dyn Painter) -> Vec<Placed> {
        screen::shown((0..self.items.len()).map(|i| self.area(i)));
        let (at, size) = (self.at, self.size);
        let tall = size[1] * self.items.len() as f32;
        let edge = [at[0] - 1.0, at[1] - 1.0];
        let mut out = vec![
            fill([150, 160, 190, 255], edge, [size[0] + 2.0, tall + 2.0]),
            fill([8, 12, 28, 255], at, [size[0], tall]),
        ];
        for (i, item) in self.items.iter().enumerate() {
            let at = [at[0], at[1] + size[1] * i as f32];
            if i == self.picked {
                out.push(fill([60, 80, 130, 255], at, size));
            }
            let style = TextStyle {
                words: String::new(),
                key: None,
                size: 11.0,
                font: 1,
                align: Align::Left,
                valign: Align::Centre,
                wrap: false,
                breaks: false,
                one_line: true,
                inset: 0.0,
                drop: 0.0,
                colour: item.greyed.then_some([110, 110, 110]),
            };
            let room = [size[0] - 6.0, size[1]];
            screen::place_text(
                [at[0] + 4.0, at[1]],
                room,
                &item.words,
                &style,
                paint,
                &mut out,
            );
        }
        out
    }
}

fn fill(rgba: [u8; 4], at: [f32; 2], size: [f32; 2]) -> Placed {
    let image = Image {
        width: 1,
        height: 1,
        rgba: rgba.to_vec(),
    };
    Placed { image, at, size }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(y: f32) -> Dropdown {
        let items = ["a", "b", "c"].map(|w| Item::from(w.to_owned()));
        Dropdown::open([10.0, y], [50.0, 20.0], items.to_vec(), 0)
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
}
