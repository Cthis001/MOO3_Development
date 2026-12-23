//! The help boxes that open beside a control the pointer rests on
//! (`tSRTextMouseOver`, `0x7085a0`): which control, when, and where.
//!
//! See `docs/reverse-engineering/ui-layouts.md`, help text.

use std::time::{Duration, Instant};

use crate::image::Placed;
use crate::screen::{help_box, Help, Painter};
use moo3_data::layout::Layout;

/// The box's layout.
pub const LAYOUT: &str = "Rollover_HelpText_Template";

/// How long the pointer rests before the box opens, by the GAME OPTIONS
/// item (`helpTextDelay`, `0x41f8ee`); `None` for Off.
pub fn delay(item: u8) -> Option<Duration> {
    match item {
        1 => Some(Duration::from_secs(3)),
        2 => Some(Duration::from_secs(2)),
        3 => Some(Duration::from_secs(1)),
        4 => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// The pointer over the controls that have help.
#[derive(Debug, Default)]
pub struct Pointer {
    /// The control it is on, where it last moved, and when.
    on: Option<(Help, [f32; 2], Instant)>,
    open: bool,
}

impl Pointer {
    /// The help to show, if a box is open.
    pub fn shown(&self) -> Option<&Help> {
        self.on.as_ref().filter(|_| self.open).map(|(h, _, _)| h)
    }

    /// When the box will open if the pointer stays, with this delay.
    pub fn opens(&self, delay: Option<Duration>) -> Option<Instant> {
        let (_, _, since) = self.on.as_ref().filter(|_| !self.open)?;
        Some(*since + delay?)
    }

    /// The pointer is at `p`, on the control `under`. Returns whether a box
    /// opened or closed. Leaving the control closes its box; the wait
    /// starts again when the pointer moves both across and down, as the
    /// original's does.
    pub fn at(
        &mut self,
        p: [f32; 2],
        under: Option<Help>,
        delay: Option<Duration>,
        now: Instant,
    ) -> bool {
        let was = self.open;
        match (&mut self.on, under) {
            (Some((on, from, since)), Some(h)) if *on == h => {
                if !self.open && from[0] != p[0] && from[1] != p[1] {
                    (*from, *since) = (p, now);
                }
            }
            (_, under) => {
                self.open = false;
                self.on = under.map(|h| (h, p, now));
            }
        }
        self.open |= self.opens(delay).is_some_and(|t| t <= now);
        was != self.open
    }

    /// The right button came up: the control's box opens at once, even
    /// with the option off (`0x9eba3d` bit 4). Returns whether it did.
    pub fn ask(&mut self) -> bool {
        let opens = self.on.is_some() && !self.open;
        self.open |= opens;
        opens
    }
}

/// The screen's size in layout pixels, and how far the box laps over its
/// control (`0x8f23c0`).
const SCREEN: [f32; 2] = [800.0, 600.0];
const LAP: f32 = 10.0;

/// Where a box of `size` goes for a control at `at` (`0x41aed0`): past its
/// far corner from the screen's edges, kept on the screen. Also whether its
/// picture, whose cut corner is at the top left, is turned left to right
/// and upside down so that the corner points at the control.
pub fn place(at: [f32; 2], control: [f32; 2], size: [f32; 2]) -> ([f32; 2], [bool; 2]) {
    let turned = [0, 1].map(|i| at[i] >= SCREEN[i] / 2.0);
    let to = [0, 1].map(|i| {
        let to = if turned[i] {
            at[i] - size[i] + LAP
        } else {
            at[i] + control[i] - LAP
        };
        to.min(SCREEN[i] - size[i])
    });
    (to, turned)
}

/// The open box, in layout pixels, with `help`'s own words.
pub fn draw(layout: &Layout, help: &Help, paint: &mut dyn Painter) -> Vec<Placed> {
    if help.words.is_empty() {
        return Vec::new();
    }
    let at = |size| place(help.at, help.size, size);
    help_box(layout, &help.words, at, paint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn help(x: f32) -> Help {
        Help {
            types: false,
            at: [x, 0.0],
            size: [50.0, 20.0],
            words: "Help".into(),
            key: None,
        }
    }

    #[test]
    fn a_box_opens_once_the_pointer_rests_and_closes_when_it_leaves() {
        let (mut p, t) = (Pointer::default(), Instant::now());
        let s = Duration::from_secs;
        let normal = delay(1);
        assert!(!p.at([1.0, 1.0], Some(help(0.0)), normal, t));
        assert!(!p.at([2.0, 2.0], Some(help(0.0)), normal, t + s(2)));
        // It moved after two seconds, so it waits three from there.
        assert!(!p.at([2.0, 2.0], Some(help(0.0)), normal, t + s(4)));
        assert_eq!(p.opens(normal), Some(t + s(5)));
        assert!(p.at([2.0, 2.0], Some(help(0.0)), normal, t + s(5)));
        assert!(p.shown().is_some());
        // Moving on the control keeps it; another control closes it.
        assert!(!p.at([3.0, 3.0], Some(help(0.0)), normal, t + s(6)));
        assert!(p.at([60.0, 3.0], Some(help(55.0)), normal, t + s(7)));
        assert!(p.shown().is_none());
    }

    #[test]
    fn with_the_option_off_only_a_right_click_opens_one() {
        let (mut p, t) = (Pointer::default(), Instant::now());
        assert!(!p.ask(), "on nothing");
        p.at([1.0, 1.0], Some(help(0.0)), delay(0), t);
        assert!(!p.at(
            [1.0, 1.0],
            Some(help(0.0)),
            delay(0),
            t + Duration::from_secs(99)
        ));
        assert!(p.ask() && p.shown().is_some());
        assert!(p.at([1.0, 90.0], None, delay(0), t));
    }

    #[test]
    fn the_box_opens_towards_the_middle_and_stays_on_the_screen() {
        let size = [164.0, 51.0];
        let near = place([100.0, 0.0], [80.0, 24.0], size);
        assert_eq!(near, ([170.0, 14.0], [false, false]));
        let far = place([600.0, 570.0], [80.0, 24.0], size);
        assert_eq!(far, ([446.0, 529.0], [true, true]));
        // A wide control on the left would push it off the right edge.
        assert_eq!(place([10.0, 0.0], [780.0, 24.0], size).0, [636.0, 14.0]);
    }
}
