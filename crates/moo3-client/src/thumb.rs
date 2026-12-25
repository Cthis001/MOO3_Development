//! Dragging a scroll bar's thumb.
//!
//! The original moves a held thumb by as far as the pointer has gone since
//! it was taken, kept inside its track; being off the bar's side does not
//! matter, and it lets go with the button (`0x7061a0`).
//!
//! Every screen keeps its own place in its lists, and finds its bars from a
//! press. So a press that lands on a thumb is remembered here ([`grab`],
//! called where a bar works out what a press does), and while the button is
//! down the window presses the same point again ([`again`]): the bar then
//! asks how far down its track the thumb is now ([`dragged`]).

use std::cell::Cell;

/// The thumb held: where it was taken, in pixels along its track, the
/// furthest it goes, and which way its bar lies (0 across, 1 down).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    top: f32,
    way: f32,
    axis: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// No press is being handled: a bar asked now is not being pressed.
    Idle,
    /// The left button went down, and the screens are finding on what.
    Pressing,
    /// The held thumb's press is handled again, the pointer this far across
    /// and down from where it was; and no bar has asked yet.
    Again([f32; 2]),
}

thread_local! {
    static HELD: Cell<Option<([f32; 2], Held)>> = const { Cell::new(None) };
    static AT: Cell<[f32; 2]> = const { Cell::new([0.0; 2]) };
    static STATE: Cell<State> = const { Cell::new(State::Idle) };
}

/// Handles a press of the left button at `p` with `click`; a thumb it lands
/// on is held from now on.
pub fn press<R>(p: [f32; 2], click: impl FnOnce() -> R) -> R {
    release();
    AT.with(|a| a.set(p));
    STATE.with(|s| s.set(State::Pressing));
    let done = click();
    STATE.with(|s| s.set(State::Idle));
    done
}

/// A press landed on a thumb `top` pixels down its track, of the `way` it
/// can go.
pub fn grab(top: f32, way: f32) {
    grab_along(top, way, 1);
}

/// As [`grab`], for a bar that lies across.
pub fn grab_across(left: f32, way: f32) {
    grab_along(left, way, 0);
}

fn grab_along(top: f32, way: f32, axis: usize) {
    if STATE.with(Cell::get) == State::Pressing && way > 0.0 && held().is_none() {
        let held = Held { top, way, axis };
        HELD.with(|h| h.set(Some((AT.with(Cell::get), held))));
    }
}

/// Where the thumb being dragged was pressed, while one is held.
pub fn held() -> Option<[f32; 2]> {
    HELD.with(Cell::get).map(|(p, _)| p)
}

/// As [`moved`], the pointer now `down` pixels under where it was.
pub fn again(down: f32, click: impl FnOnce()) {
    moved([0.0, down], click);
}

/// Handles the held thumb's press again with `click`, the pointer now `by`
/// pixels (of the layout) across and down from where it was then. If no bar
/// takes it, the thumb's screen has gone, and the thumb is let go.
pub fn moved(by: [f32; 2], click: impl FnOnce()) {
    if held().is_none() {
        return;
    }
    STATE.with(|s| s.set(State::Again(by)));
    click();
    if STATE.with(|s| s.replace(State::Idle)) != State::Idle {
        release();
    }
}

/// For a bar pressed again while its thumb is held: how far along its track
/// the thumb is now, and the furthest it goes.
pub fn dragged() -> Option<[f32; 2]> {
    let State::Again(by) = STATE.with(Cell::get) else {
        return None;
    };
    let (_, held) = HELD.with(Cell::get)?;
    STATE.with(|s| s.set(State::Idle));
    Some([(held.top + by[held.axis]).clamp(0.0, held.way), held.way])
}

/// The button was let go, or what the thumb scrolls may have gone.
pub fn release() {
    HELD.with(|h| h.set(None));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumb_is_held_only_from_a_press_on_it() {
        release();
        grab(3.0, 10.0);
        assert_eq!(held(), None, "nothing was pressed");
        press([5.0, 6.0], || ());
        assert_eq!(held(), None, "the press found no thumb");
        press([5.0, 6.0], || grab(3.0, 0.0));
        assert_eq!(held(), None, "a thumb that cannot move");
        press([5.0, 6.0], || grab(3.0, 10.0));
        assert_eq!(held(), Some([5.0, 6.0]));
        release();
        assert_eq!(held(), None);
    }

    #[test]
    fn a_thumb_of_a_bar_across_goes_with_the_pointer_across() {
        press([5.0, 6.0], || grab_across(3.0, 10.0));
        moved([4.0, 90.0], || assert_eq!(dragged(), Some([7.0, 10.0])));
        press([5.0, 6.0], || grab(3.0, 10.0));
        moved([90.0, 4.0], || assert_eq!(dragged(), Some([7.0, 10.0])));
        release();
    }

    #[test]
    fn a_held_thumb_goes_as_far_as_the_pointer_and_stays_on_its_track() {
        press([5.0, 6.0], || grab(3.0, 10.0));
        assert_eq!(dragged(), None, "no drag yet");
        for (down, to) in [(4.0, 7.0), (-1.0, 2.0), (50.0, 10.0), (-50.0, 0.0)] {
            again(down, || {
                assert_eq!(dragged(), Some([to, 10.0]));
                assert_eq!(dragged(), None, "one bar takes it");
            });
        }
        assert!(held().is_some());
        again(1.0, || ());
        assert_eq!(held(), None, "its bar has gone");
    }
}
