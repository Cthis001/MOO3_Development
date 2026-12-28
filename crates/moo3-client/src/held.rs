//! Buttons that go on while they are held down.
//!
//! In the original a button's class says whether it does, and how fast:
//!
//! * `SPCBKI32` (`tSpinnerCallBackButtonInt32`, held `0x700a60`): the tax,
//!   turn, scale, clock and option arrows. Both waits are the last two
//!   fields of its hook in the layout.
//! * `TMADJBTN` (`tThumbAdjustButton`, held `0x6ffad0`): a scroll bar's
//!   arrows. Half a second, then a tenth.
//! * A scroll bar's track (`0x7061a0`): the same waits, while the pointer
//!   is on the track and on the side of the thumb it was pressed on.
//!
//! The other buttons' held slots do nothing (`0x7345a0`).
//!
//! The painter notes each one it draws ([`note`]), as it does what can be
//! clicked, so every screen has them. The window remembers the one a press
//! lands on ([`Button`]) and clicks it again when a step is due
//! ([`Clock`]). The sliders and counts that hold in their own way keep
//! their own steps and share the clock. See
//! `docs/reverse-engineering/ui-layouts.md`, "Buttons held down".

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use moo3_data::layout::{Node, Value};

/// How long a held button waits for its second step, and between the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waits {
    pub first: Duration,
    pub step: Duration,
}

/// The least between two steps, for a gap of 0 in the layout: the original
/// then makes one each time it draws, which today's machines do hundreds of
/// times a second.
const FRAME: Duration = Duration::from_millis(33);

/// The most steps a late pass makes at once.
const MOST: u32 = 10;

impl Waits {
    pub const fn new(first: Duration, step: Duration) -> Waits {
        Waits { first, step }
    }

    /// A scroll bar's arrows (`0x934d60`, `0x934d80`) and its track
    /// (`0x9361b0`, `0x9361b8`).
    pub const BAR: Waits = Waits::new(Duration::from_millis(500), Duration::from_millis(100));

    /// The waits of the button `hook` makes, if it goes on while held.
    pub fn of(hook: &Node) -> Option<Waits> {
        match hook.class.text().as_str() {
            "TMADJBTN" => Some(Waits::BAR),
            "SPCBKI32" => {
                let mut last = hook.values.iter().rev().map(|v| {
                    let s = v.as_f32().filter(|s| (0.0..60.0).contains(s));
                    // Whole milliseconds: an f32's 0.1 is a little more.
                    s.map(|s| Duration::from_millis((s * 1000.0).round() as u64))
                });
                let (step, first) = (last.next()??, last.next()??);
                Some(Waits::new(first, step.max(FRAME)))
            }
            _ => None,
        }
    }
}

/// Whether a track moves its list by pages. With `0x10` in the thumb's flags
/// a press puts the thumb under the pointer instead, and holding does no
/// more (`0x7061a0`).
pub fn pages(thumb: &Node) -> bool {
    let flags = thumb.values.iter().rev().find_map(|v| match v {
        Value::U8(b) => Some(*b),
        _ => None,
    });
    flags.is_none_or(|f| f & 0x10 == 0)
}

/// How many steps are due at `now`, when the next was due at `next` and they
/// are `step` apart, and when the one after them is.
///
/// The original makes one step a pass and counts on from that pass
/// (`0x700a60`, `0x7061a0`). It comes round so often that this gives ten
/// steps a second. Here a redraw can take longer than a step, so they
/// count from when they were due, and a late pass makes all it missed.
pub fn steps_due(next: Instant, now: Instant, step: Duration) -> (u32, Instant) {
    let (mut due, mut then) = (0, next);
    while now > then && !step.is_zero() {
        due += 1;
        then += step;
    }
    (due, then)
}

/// When what is held down makes its next step.
#[derive(Debug, Default)]
pub struct Clock(Option<Instant>);

impl Clock {
    /// Nothing is held.
    pub fn stop(&mut self) {
        self.0 = None;
    }

    /// The next step comes at `next`.
    pub fn set(&mut self, next: Instant) {
        self.0 = Some(next);
    }

    /// How many steps are due at `now` of what was pressed at `pressed`, and
    /// when the next one is.
    pub fn due(&mut self, pressed: Instant, waits: Waits, now: Instant) -> (u32, Instant) {
        let next = *self.0.get_or_insert(pressed + waits.first);
        let (due, next) = steps_due(next, now, waits.step);
        self.0 = Some(next);
        (due, next)
    }
}

/// A corner and a size.
type Rect = [[f32; 2]; 2];

fn inside([at, size]: Rect, p: [f32; 2]) -> bool {
    (0..2).all(|i| p[i] >= at[i] && p[i] < at[i] + size[i])
}

/// A button that goes on while held, where it was drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// None for a panel, which hides what is under it.
    waits: Option<Waits>,
    rect: Rect,
    /// Where it was laid out, before [`transform`].
    local: Rect,
    /// A track's thumb.
    thumb: Option<Rect>,
}

impl Spot {
    fn new(waits: Option<Waits>, rect: Rect, thumb: Option<Rect>) -> Spot {
        Spot {
            waits,
            rect,
            local: rect,
            thumb,
        }
    }

    /// Whether the pointer at `p` is before the thumb of this track, or
    /// after it; None on the thumb, off the track and for an arrow.
    fn side(&self, p: [f32; 2]) -> Option<bool> {
        let [at, size] = self.thumb.filter(|_| inside(self.rect, p))?;
        // The way the thumb is shorter than its track.
        let i = usize::from(self.rect[1][1] > self.rect[1][0]);
        if p[i] < at[i] {
            Some(true)
        } else {
            (p[i] >= at[i] + size[i]).then_some(false)
        }
    }

    fn same(&self, other: &Spot) -> bool {
        self.local == other.local && self.waits == other.waits
    }
}

thread_local! {
    /// The spots drawn: those not placed on the window yet, and those that
    /// are.
    static SPOTS: RefCell<(Vec<Spot>, Vec<Spot>)> = const {
        RefCell::new((Vec::new(), Vec::new()))
    };
    /// The control the press being handled found: its corner and size, and
    /// whether it goes on while held.
    static HIT: Cell<Option<(Rect, bool)>> = const { Cell::new(None) };
}

/// The screen is being drawn again.
pub(crate) fn begin() {
    SPOTS.with(|s| {
        let mut s = s.borrow_mut();
        s.0.clear();
        s.1.clear();
    });
}

/// A button with these waits was drawn.
pub(crate) fn note(waits: Waits, at: [f32; 2], size: [f32; 2]) {
    let spot = Spot::new(Some(waits), [at, size], None);
    SPOTS.with(|s| s.borrow_mut().0.push(spot));
}

/// A scroll bar's track was drawn, with its thumb.
pub(crate) fn note_track(at: [f32; 2], size: [f32; 2], thumb: Rect) {
    let spot = Spot::new(Some(Waits::BAR), [at, size], Some(thumb));
    SPOTS.with(|s| s.borrow_mut().0.push(spot));
}

/// Something is drawn over everything before it, which takes no press now.
pub(crate) fn cover() {
    cover_rect([-1.0e5; 2], [2.0e5; 2]);
}

/// The same for what lies under a panel at `at`; round it the buttons stay.
pub(crate) fn cover_rect(at: [f32; 2], size: [f32; 2]) {
    let panel = Spot::new(None, [at, size], None);
    SPOTS.with(|s| s.borrow_mut().0.push(panel));
}

/// Puts the spots drawn since the last call on the window
/// ([`crate::screen::transform`]).
pub(crate) fn transform(scale: f32, origin: [f32; 2]) {
    let to = |[at, size]: Rect| {
        [
            [0, 1].map(|i| origin[i] + at[i] * scale),
            size.map(|v| v * scale),
        ]
    };
    SPOTS.with(|s| {
        let mut s = s.borrow_mut();
        let new = std::mem::take(&mut s.0);
        s.1.extend(new.into_iter().map(|spot| Spot {
            rect: to(spot.rect),
            thumb: spot.thumb.map(to),
            ..spot
        }));
    });
}

/// A press found the control at `at`, whose hook goes on while held or not.
pub(crate) fn hit(at: [f32; 2], size: [f32; 2], goes_on: bool) {
    HIT.with(|h| h.set(Some(([at, size], goes_on))));
}

/// The spot on top at `p` on the window.
fn under(p: [f32; 2]) -> Option<Spot> {
    SPOTS.with(|s| {
        let found = s
            .borrow()
            .1
            .iter()
            .rev()
            .find(|s| inside(s.rect, p))
            .copied();
        found.filter(|s| s.waits.is_some())
    })
}

/// Whether an arrow or a scroll bar's track is at `p` on the window.
pub fn is_at(p: [f32; 2]) -> bool {
    under(p).is_some()
}

/// What the pointer does on a held button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Now {
    /// The button is gone, or something covers it.
    Gone,
    /// It takes its steps when they are due, by a click here.
    Goes([f32; 2]),
    /// The pointer just left it: a step at once, and the first wait anew.
    Left([f32; 2]),
    /// It stands still, and goes on once the pointer is back.
    Rests,
}

/// A button held down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Button {
    spot: Spot,
    from: [f32; 2],
    before: Option<bool>,
    left: bool,
}

/// Handles a press of the left button at `p` with `click`, and gives the
/// button to hold if it was on one that goes on.
pub fn press<R>(p: [f32; 2], click: impl FnOnce() -> R) -> (R, Option<Button>) {
    let spot = under(p);
    HIT.with(|h| h.set(None));
    let done = click();
    let hit = HIT.with(Cell::get);
    let button = spot.and_then(|spot| {
        // Another control took the press, though not one the spot lies in
        // (a list, for its bar).
        if hit.is_some_and(|(rect, goes_on)| !goes_on && !holds(rect, spot.local)) {
            return None;
        }
        let before = spot.side(p);
        (spot.thumb.is_none() || before.is_some()).then_some(Button {
            spot,
            from: p,
            before,
            left: false,
        })
    });
    (done, button)
}

/// Whether `inner` lies in `outer`, and is not all of it.
fn holds(outer: Rect, inner: Rect) -> bool {
    let within = (0..2).all(|i| {
        outer[0][i] <= inner[0][i] && inner[0][i] + inner[1][i] <= outer[0][i] + outer[1][i]
    });
    within && outer != inner
}

impl Button {
    pub fn waits(&self) -> Waits {
        self.spot.waits.unwrap_or(Waits::BAR)
    }

    /// Whether it is a track, whose thumb each step moves: a late pass makes
    /// one step, not all it missed.
    pub fn is_track(&self) -> bool {
        self.spot.thumb.is_some()
    }

    /// The most steps to make at once of `due`.
    pub fn at_once(&self, due: u32) -> u32 {
        due.min(if self.is_track() { 1 } else { MOST })
    }

    /// How it stands with the pointer at `p`, as the screen was last drawn.
    ///
    /// An arrow goes on with the pointer off it, until the button is let go
    /// (seen; its class only starts anew as the pointer leaves, `0x700a40`,
    /// `0x6ffac0`). A track needs the pointer on it.
    pub fn now(&mut self, p: [f32; 2]) -> Now {
        let Some(spot) = under(self.from).filter(|s| s.same(&self.spot)) else {
            return Now::Gone;
        };
        if self.is_track() {
            return match spot.side(p) {
                side if side.is_some() && side == self.before => Now::Goes(p),
                _ => Now::Rests,
            };
        }
        let was = std::mem::replace(&mut self.left, !inside(spot.rect, p));
        if self.left && !was {
            Now::Left(self.from)
        } else {
            Now::Goes(self.from)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARROW: Waits = Waits::new(Duration::from_secs(1), Duration::from_millis(100));

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// An arrow at 10, 10 and a track at 40, 0, 100 long, its thumb from 30
    /// to 50, on a window at twice the size.
    fn drawn() {
        begin();
        note(ARROW, [10.0, 10.0], [15.0, 15.0]);
        note_track([40.0, 0.0], [15.0, 100.0], [[40.0, 30.0], [15.0, 20.0]]);
        transform(2.0, [0.0, 0.0]);
    }

    #[test]
    fn the_layouts_say_which_buttons_go_on_and_how_fast() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let files = moo3_data::layout::from_mob_file(install.layouts_mob()).unwrap();
        let all: Vec<_> = files.into_iter().flat_map(|(_, f)| f.layouts).collect();
        let waits = |screen: &str, rect: &str| {
            let l = all.iter().find(|l| l.name == screen).unwrap();
            let node = l.nodes.iter().find(|n| n.name.text() == rect).unwrap();
            l.hooks(node).into_iter().find_map(Waits::of)
        };
        let some = |first, step| Some(Waits::new(ms(first), ms(step)));
        let graph = "Victory_Powergraph_Panel";
        assert_eq!(waits(graph, "2PrvTrnR"), some(1000, 100));
        assert_eq!(waits(graph, "IncYAxsR"), some(1000, 100));
        // A gap of 0 is a step each drawing.
        assert_eq!(waits("Planet_information", "AdjTaxUp"), some(1000, 33));
        assert_eq!(waits("Planet_economics_2", "AdjTaxUp"), some(1000, 100));
        // No other class does.
        let mut classes = std::collections::BTreeSet::new();
        for l in &all {
            let goes = l.nodes.iter().filter(|n| Waits::of(n).is_some());
            classes.extend(goes.map(|n| n.class.text()));
        }
        assert!(classes.iter().eq(["SPCBKI32", "TMADJBTN"]));
    }

    #[test]
    fn three_seconds_on_an_arrow_make_twenty_one_steps() {
        let start = Instant::now();
        let mut clock = Clock::default();
        let mut steps = 1;
        // Passes come 7 ms apart, but for one slow redraw.
        for at in (0..1500).step_by(7).chain((1900..=2950).step_by(7)) {
            steps += clock.due(start, ARROW, start + ms(at)).0;
        }
        assert_eq!(steps, 1 + 20);
        clock.stop();
        assert_eq!(clock.due(start, ARROW, start + ms(900)).0, 0);
        assert_eq!(clock.due(start, ARROW, start + ms(1001)).0, 1);
    }

    #[test]
    fn a_press_holds_only_a_button_that_goes_on() {
        drawn();
        assert!(press([30.0, 30.0], || ()).1.is_some());
        assert!(press([5.0, 5.0], || ()).1.is_none(), "beside it");
        // The track either side of its thumb, not the thumb.
        assert!(press([90.0, 20.0], || ()).1.is_some());
        assert!(press([90.0, 150.0], || ()).1.is_some());
        assert!(press([90.0, 80.0], || ()).1.is_none());
        // Another button took the press; the arrow itself, or the list its
        // bar is in, did.
        let on = |at, size, goes| press([30.0, 30.0], || hit(at, size, goes)).1.is_some();
        assert!(!on([12.0, 12.0], [5.0, 5.0], false));
        assert!(!on([10.0, 10.0], [15.0, 15.0], false));
        assert!(on([10.0, 10.0], [15.0, 15.0], true));
        assert!(on([0.0, 0.0], [90.0, 90.0], false));
        // A panel beside it, and one over it.
        crate::screen::cover_rect([30.0, 0.0], [10.0, 40.0]);
        transform(2.0, [0.0, 0.0]);
        assert!(press([30.0, 30.0], || ()).1.is_some());
        cover();
        transform(2.0, [0.0, 0.0]);
        assert!(press([30.0, 30.0], || ()).1.is_none());
    }

    #[test]
    fn an_arrow_goes_on_off_it_until_it_is_gone() {
        drawn();
        let p = [30.0, 30.0];
        let mut b = press(p, || ()).1.unwrap();
        assert_eq!(b.now(p), Now::Goes(p));
        assert_eq!(b.now([300.0, 30.0]), Now::Left(p));
        assert_eq!(b.now([310.0, 30.0]), Now::Goes(p));
        assert_eq!(b.now(p), Now::Goes(p));
        assert_eq!(b.now([300.0, 30.0]), Now::Left(p));
        // Drawn again it is the same; covered, moved or not drawn, gone.
        drawn();
        assert_eq!(b.now(p), Now::Goes(p));
        cover();
        transform(2.0, [0.0, 0.0]);
        assert_eq!(b.now(p), Now::Gone);
        begin();
        note(ARROW, [11.0, 10.0], [15.0, 15.0]);
        transform(2.0, [0.0, 0.0]);
        assert_eq!(b.now(p), Now::Gone);
        begin();
        assert_eq!(b.now(p), Now::Gone);
    }

    #[test]
    fn a_track_goes_on_until_its_thumb_is_under_the_pointer() {
        drawn();
        let p = [90.0, 190.0];
        let mut b = press(p, || ()).1.unwrap();
        assert_eq!((b.is_track(), b.at_once(5)), (true, 1));
        assert_eq!(b.now(p), Now::Goes(p));
        let q = [95.0, 180.0];
        assert_eq!(b.now(q), Now::Goes(q), "where the pointer is now");
        assert_eq!(b.now([95.0, 80.0]), Now::Rests, "on the thumb");
        assert_eq!(b.now([95.0, 10.0]), Now::Rests, "past it");
        assert_eq!(b.now([300.0, 190.0]), Now::Rests, "off the track");
        assert_eq!(b.now(p), Now::Goes(p));
        begin();
        note_track([40.0, 0.0], [15.0, 100.0], [[40.0, 80.0], [15.0, 20.0]]);
        transform(2.0, [0.0, 0.0]);
        assert_eq!(b.now(p), Now::Rests);
    }
}
