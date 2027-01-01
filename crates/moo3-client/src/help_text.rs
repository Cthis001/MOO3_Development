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
///
/// Each control waits for itself (`tSRTextMouseOver`, `+0x20` to `+0x28`):
/// its wait starts again only when the pointer, somewhere on it, is at both
/// another x and another y than it last noted there, and it goes on while
/// the pointer is off it. So a tick box shows its own help, but coming
/// straight down a list whose wait is over shows the list's at once.
#[derive(Debug, Default)]
pub struct Pointer {
    /// Each control met: where the pointer was noted on it, and when.
    waits: Vec<(Help, [f32; 2], Instant)>,
    /// The controls it is on, the one on top first.
    under: Vec<Help>,
    open: Option<Help>,
}

impl Pointer {
    /// The help to show, if a box is open.
    pub fn shown(&self) -> Option<&Help> {
        self.open.as_ref()
    }

    /// When the wait of `help` started.
    fn since(&self, help: &Help) -> Option<Instant> {
        let wait = self.waits.iter().find(|w| w.0 == *help);
        wait.map(|w| w.2)
    }

    /// When the box will open if the pointer stays, with this delay.
    pub fn opens(&self, delay: Option<Duration>) -> Option<Instant> {
        let delay = delay.filter(|_| self.open.is_none())?;
        let since = self.under.iter().filter_map(|h| self.since(h)).min()?;
        Some(since + delay)
    }

    /// The pointer is at `p`, on the controls `under`, the one on top first;
    /// `there` says whether a control is still on the screen. Returns whether
    /// a box opened or closed. Leaving the control closes its box. Of the
    /// controls whose wait is over the one on top opens (`0x6ed770` asks
    /// what is drawn last first), and none waits while a box is open.
    pub fn at(
        &mut self,
        p: [f32; 2],
        under: Vec<Help>,
        there: impl Fn(&Help) -> bool,
        delay: Option<Duration>,
        now: Instant,
    ) -> bool {
        let was = self.open.take();
        self.open = was.clone().filter(|h| under.contains(h));
        self.under = under;
        self.waits.retain(|w| there(&w.0));
        if self.open.is_none() {
            for h in &self.under {
                match self.waits.iter_mut().find(|w| w.0 == *h) {
                    Some((_, from, since)) => {
                        if from[0] != p[0] && from[1] != p[1] {
                            (*from, *since) = (p, now);
                        }
                    }
                    None => self.waits.push((h.clone(), p, now)),
                }
            }
            let over = |h: &&Help| {
                let since = self.since(h);
                since.zip(delay).is_some_and(|(s, d)| s + d <= now)
            };
            self.open = self.under.iter().find(over).cloned();
        }
        was != self.open
    }

    /// The right button came up: the control's box opens at once, even
    /// with the option off (`0x9eba3d` bit 4). Returns whether it did.
    pub fn ask(&mut self) -> bool {
        if self.open.is_none() {
            self.open = self.under.first().cloned();
            return self.open.is_some();
        }
        false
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
            within: crate::screen::UNCUT,
        }
    }

    /// The pointer at `p` on `under`, every control met still there.
    fn at(
        p: &mut Pointer,
        to: [f32; 2],
        under: &[Help],
        delay: Option<Duration>,
        now: Instant,
    ) -> bool {
        p.at(to, under.to_vec(), |_| true, delay, now)
    }

    /// As the original does on HISTORY's list: coming from outside a tick box
    /// shows its own help; coming straight down the list, whose wait is over,
    /// the list's opens at once.
    #[test]
    fn each_control_waits_for_itself() {
        let (mut p, t) = (Pointer::default(), Instant::now());
        let s = Duration::from_secs;
        let normal = delay(1);
        let (list, first, second) = (help(0.0), help(1.0), help(2.0));
        let on = |tick: &Help| [tick.clone(), list.clone()];
        assert!(!at(&mut p, [45.0, 20.0], &on(&first), normal, t));
        assert!(at(&mut p, [45.0, 20.0], &on(&first), normal, t + s(3)));
        assert_eq!(p.shown(), Some(&first));
        assert!(at(&mut p, [45.0, 49.0], &on(&second), normal, t + s(4)));
        assert_eq!(p.shown(), Some(&list));
        // Off it, and back at another x and y: both wait anew.
        assert!(at(&mut p, [90.0, 90.0], &[], normal, t + s(5)));
        assert!(!at(&mut p, [46.0, 50.0], &on(&second), normal, t + s(6)));
        assert!(at(&mut p, [46.0, 50.0], &on(&second), normal, t + s(9)));
        assert_eq!(p.shown(), Some(&second));
    }

    /// A control made anew, as its tab is opened again, knows no earlier wait.
    #[test]
    fn a_control_gone_from_the_screen_forgets_its_wait() {
        let (mut p, t) = (Pointer::default(), Instant::now());
        let s = Duration::from_secs;
        at(&mut p, [1.0, 1.0], &[help(0.0)], delay(1), t);
        p.at([1.0, 1.0], Vec::new(), |_| false, delay(1), t + s(1));
        assert!(!at(&mut p, [1.0, 1.0], &[help(0.0)], delay(1), t + s(9)));
        assert_eq!(p.opens(delay(1)), Some(t + s(12)));
    }

    #[test]
    fn a_box_opens_once_the_pointer_rests_and_closes_when_it_leaves() {
        let (mut p, t) = (Pointer::default(), Instant::now());
        let s = Duration::from_secs;
        let normal = delay(1);
        assert!(!at(&mut p, [1.0, 1.0], &[help(0.0)], normal, t));
        assert!(!at(&mut p, [2.0, 2.0], &[help(0.0)], normal, t + s(2)));
        // It moved after two seconds, so it waits three from there.
        assert!(!at(&mut p, [2.0, 2.0], &[help(0.0)], normal, t + s(4)));
        assert_eq!(p.opens(normal), Some(t + s(5)));
        assert!(at(&mut p, [2.0, 2.0], &[help(0.0)], normal, t + s(5)));
        assert!(p.shown().is_some());
        // Moving on the control keeps it; another control closes it.
        assert!(!at(&mut p, [3.0, 3.0], &[help(0.0)], normal, t + s(6)));
        assert!(at(&mut p, [60.0, 3.0], &[help(55.0)], normal, t + s(7)));
        assert!(p.shown().is_none());
    }

    #[test]
    fn with_the_option_off_only_a_right_click_opens_one() {
        let (mut p, t) = (Pointer::default(), Instant::now());
        assert!(!p.ask(), "on nothing");
        at(&mut p, [1.0, 1.0], &[help(0.0)], delay(0), t);
        assert!(!at(
            &mut p,
            [1.0, 1.0],
            &[help(0.0)],
            delay(0),
            t + Duration::from_secs(99)
        ));
        assert!(p.ask() && p.shown().is_some());
        assert!(at(&mut p, [1.0, 90.0], &[], delay(0), t));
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
