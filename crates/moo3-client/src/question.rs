//! The original's yes or no box (`0x7294d0` with 6): `pic_errorwindow` in
//! the middle of the screen, the question on it and its two buttons, all
//! placed by the program rather than a layout.

use crate::image::Placed;
use crate::screen::{Align, Painter, TextStyle};

/// The box on the 800 by 600 screen, and in it the question's rect and the
/// two buttons, YES first.
const BOX: ([f32; 2], [f32; 2]) = ([200.0, 200.0], [400.0, 200.0]);
const WORDS: ([f32; 2], [f32; 2]) = ([166.0, 14.0], [218.0, 134.0]);
const BUTTONS: [([f32; 2], &str); 2] = [
    ([184.0, 153.0], "but_cancel_2pb"),
    ([284.0, 153.0], "but_confirm_2pb"),
];
const BUTTON: [f32; 2] = [83.0, 28.0];

fn on_box(at: [f32; 2]) -> [f32; 2] {
    [BOX.0[0] + at[0], BOX.0[1] + at[1]]
}

/// What a click on the box answers.
pub fn answer(q: [f32; 2]) -> Option<bool> {
    let hit = BUTTONS.iter().position(|(at, _)| {
        let at = on_box(*at);
        (0..2).all(|i| (at[i]..at[i] + BUTTON[i]).contains(&q[i]))
    })?;
    Some(hit == 0)
}

fn style(size: f32, colour: Option<[u8; 3]>, wrap: bool) -> TextStyle {
    TextStyle {
        words: String::new(),
        key: None,
        size,
        font: 1,
        align: Align::Centre,
        valign: Align::Centre,
        wrap,
        breaks: wrap,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        colour,
    }
}

/// The box with its question and the words on its buttons (`CMNYES`,
/// `CMNNO`).
pub fn pictures(words: &str, buttons: [&str; 2], paint: &mut dyn Painter) -> Vec<Placed> {
    let mut out = Vec::new();
    if let Some(p) = paint.picture("pic_errorwindow") {
        out.push(Placed {
            image: p,
            at: BOX.0,
            size: BOX.1,
        });
    }
    let text = style(16.0, None, true);
    crate::screen::place_text(on_box(WORDS.0), WORDS.1, words, &text, paint, &mut out);
    for ((at, picture), label) in BUTTONS.into_iter().zip(buttons) {
        let at = on_box(at);
        if let Some(image) = paint.picture(picture).map(|p| crate::screen::frame(&p, 0)) {
            out.push(Placed {
                image,
                at,
                size: BUTTON,
            });
        }
        let text = style(10.0, Some([0, 0, 0]), false);
        crate::screen::place_text(at, BUTTON, label, &text, paint, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_answers_yes_or_no() {
        assert_eq!(answer([400.0, 360.0]), Some(true));
        assert_eq!(answer([500.0, 360.0]), Some(false));
        assert_eq!(answer([475.0, 360.0]), None);
        assert_eq!(answer([400.0, 300.0]), None);
    }
}
