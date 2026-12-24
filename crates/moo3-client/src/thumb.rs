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

/// The thumb held: where it was taken, in pixels down its track, and the
/// furthest down it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    top: f32,
    way: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// No press is being handled: a bar asked now is not being pressed.
    Idle,
    /// The left button went down, and the screens are finding on what.
    Pressing,
    /// The held thumb's press is handled again, the pointer this far down
    /// from where it was; and no bar has asked yet.
    Again(f32),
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
    if STATE.with(Cell::get) == State::Pressing && way > 0.0 && held().is_none() {
        let held = Held { top, way };
        HELD.with(|h| h.set(Some((AT.with(Cell::get), held))));
    }
}

/// Where the thumb being dragged was pressed, while one is held.
pub fn held() -> Option<[f32; 2]> {
    HELD.with(Cell::get).map(|(p, _)| p)
}

/// Handles the held thumb's press again with `click`, the pointer now `down`
/// pixels (of the layout) under where it was then. If no bar takes it, the
/// thumb's screen has gone, and the thumb is let go.
pub fn again(down: f32, click: impl FnOnce()) {
    if held().is_none() {
        return;
    }
    STATE.with(|s| s.set(State::Again(down)));
    click();
    if STATE.with(|s| s.replace(State::Idle)) != State::Idle {
        release();
    }
}

/// For a bar pressed again while its thumb is held: how far down its track
/// the thumb is now, and the furthest it goes.
pub fn dragged() -> Option<[f32; 2]> {
    let State::Again(down) = STATE.with(Cell::get) else {
        return None;
    };
    let (_, held) = HELD.with(Cell::get)?;
    STATE.with(|s| s.set(State::Idle));
    Some([(held.top + down).clamp(0.0, held.way), held.way])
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
