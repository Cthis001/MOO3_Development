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

/// The one button of a message (`0x7294d0` with 1).
const OK: ([f32; 2], [f32; 2], &str) = ([241.0, 150.0], [76.0, 25.0], "but_action01_1pb");

/// A button's words: this far under its top, in a rect this high.
const LABEL: [f32; 2] = [5.0, 10.0];
/// The bold extended face, for the question and the buttons alike.
const FONT: u8 = 2;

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

/// Whether a click on a message's box closes it: one on its OK.
pub fn closed(q: [f32; 2]) -> bool {
    let at = on_box(OK.0);
    (0..2).all(|i| (at[i]..at[i] + OK.1[i]).contains(&q[i]))
}

fn style(size: f32, colour: [u8; 3], wrap: bool) -> TextStyle {
    TextStyle {
        words: String::new(),
        key: None,
        size,
        font: FONT,
        align: Align::Centre,
        valign: Align::Centre,
        wrap,
        breaks: wrap,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        colour: Some(colour),
    }
}

/// The box with its question and the words on its buttons (`CMNYES`,
/// `CMNNO`).
pub fn pictures(words: &str, buttons: [&str; 2], paint: &mut dyn Painter) -> Vec<Placed> {
    let mut out = plain(words, paint);
    for ((at, picture), label) in BUTTONS.into_iter().zip(buttons) {
        button(at, BUTTON, picture, label, paint, &mut out);
    }
    out
}

/// The box with a message and one button (`CMNOK`).
pub fn message(words: &str, ok: &str, paint: &mut dyn Painter) -> Vec<Placed> {
    let mut out = plain(words, paint);
    button(OK.0, OK.1, OK.2, ok, paint, &mut out);
    out
}

fn button(
    at: [f32; 2],
    size: [f32; 2],
    picture: &str,
    label: &str,
    paint: &mut dyn Painter,
    out: &mut Vec<Placed>,
) {
    let at = on_box(at);
    if let Some(image) = paint.picture(picture).map(|p| crate::screen::frame(&p, 0)) {
        out.push(Placed { image, at, size });
    }
    let text = style(10.0, [0, 0, 0], false);
    let (at, size) = ([at[0], at[1] + LABEL[0]], [size[0], LABEL[1]]);
    crate::screen::place_text(at, size, label, &text, paint, out);
}

/// The box and its words.
fn plain(words: &str, paint: &mut dyn Painter) -> Vec<Placed> {
    let mut out = Vec::new();
    if let Some(p) = paint.picture("pic_errorwindow") {
        out.push(Placed {
            image: p,
            at: BOX.0,
            size: BOX.1,
        });
    }
    let text = style(16.0, [255, 255, 255], true);
    crate::screen::place_text(on_box(WORDS.0), WORDS.1, words, &text, paint, &mut out);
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
        assert!(closed([450.0, 360.0]) && !closed([400.0, 300.0]));
    }
}
