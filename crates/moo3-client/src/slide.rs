//! Panels sliding open and shut, as the original's "aperture" tabs do it
//! (`tSmartApertureButtonAuto`, `0x735830` and `0x735ea0`), and the folding
//! headings of the planet screen (`tLesserAccordionPanelButton`,
//! `0x728c60`).
//!
//! A panel behind a tab starts as a slit two pixels wide at the edge of its
//! place nearest the tab, as long as the strut that joins them. It grows
//! away from that edge, then along it, and only then shows what is in it.
//! Shutting runs the same way back, the contents gone first. Each part
//! takes one over the UI animation speed seconds (`0x41f947`). Tabs marked
//! "instant" in the layouts never slide.

use std::time::{Duration, Instant};

/// How many parts a panel behind a tab takes: away from the edge, then
/// along it.
pub const OPEN: f32 = 2.0;
/// How wide the slit is.
const SLIT: f32 = 2.0;
/// A department's strut, as wide as this.
pub const STRUT: [f32; 2] = [22.0, 22.0];
/// The speed of the panels that move in from an edge, whatever the option
/// says (`0x70aec0`, called with 15), but at once with the option on Off.
const EDGE: f32 = 15.0;
/// Animations off.
pub const OFF: f32 = 500.0;

/// A corner and a size.
pub type Place = ([f32; 2], [f32; 2]);

/// The speed for each choice of the UI ANIMATION SPEED option: Off,
/// Normal, Fast, Faster and Lightning. Off is over at once.
pub fn speed(choice: u8) -> f32 {
    match choice {
        0 => OFF,
        1 => 9.0,
        2 => 12.0,
        3 => 15.0,
        _ => 20.0,
    }
}

/// The speed of a panel that moves in from an edge, when the option's is
/// `speed`.
pub fn edge(speed: f32) -> f32 {
    if speed >= OFF {
        speed
    } else {
        EDGE
    }
}

/// The longest a slide goes on from one picture to the next, in seconds.
const STRIDE: f32 = 1.0 / 30.0;

/// The time slides go by. A big window can take longer to draw than a
/// slide lasts, which would be over by the second picture; the original
/// draws several on the way. So the clock moves no more than [`STRIDE`]
/// from one picture to the next: on a slow drawing a slide takes longer,
/// but it is seen.
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    /// When the last picture was laid out, and what the clock said then.
    last: Option<(Instant, Instant)>,
}

impl Clock {
    /// The slides' time for a picture laid out at `now`.
    pub fn tick(&mut self, now: Instant) -> Instant {
        let at = self.last.map_or(now, |(real, at)| {
            let passed = now.saturating_duration_since(real);
            at + passed.min(Duration::from_secs_f32(STRIDE))
        });
        self.last = Some((now, at));
        at
    }
}

/// A panel on its way: which, how far, and how far it goes.
#[derive(Debug, Clone, PartialEq)]
struct Moving<K> {
    panel: K,
    way: f32,
    parts: f32,
}

/// Which of the panels that share a place is there, and how far open.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawer<K> {
    now: Option<Moving<K>>,
    /// When it last moved, while it moves.
    last: Option<Instant>,
}

/// What a step of a [`Drawer`] did: whether a panel began to move and
/// whether one came to rest, each with whether it opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Turn {
    pub began: Option<bool>,
    pub done: Option<bool>,
}

/// The department frames.
pub type Slides = Drawer<String>;

impl<K> Default for Drawer<K> {
    fn default() -> Drawer<K> {
        Drawer {
            now: None,
            last: None,
        }
    }
}

impl<K: PartialEq> Drawer<K> {
    /// Moves on to `at`, towards showing `want`: the open panel, and how
    /// many parts it opens in, none for one that is there at once. A panel
    /// that is shown shuts before another opens. Once a panel is as large as
    /// it gets, it shows so for one step more, still empty, and its contents
    /// come with the next (states 1 to 2 of `0x728c60`).
    pub fn step(&mut self, want: Option<(K, f32)>, at: Instant, speed: f32) -> Turn {
        let mut turn = Turn::default();
        let same = self.now.as_ref().map(|m| &m.panel) == want.as_ref().map(|w| &w.0);
        if speed >= OFF {
            let opens = want.as_ref().map_or(0.0, |w| w.1) > 0.0;
            let shuts = self.now.as_ref().is_some_and(|m| m.parts > 0.0);
            if !same && (opens || shuts) {
                turn.began = Some(opens);
                turn.done = Some(opens);
            }
            self.now = want.map(|(panel, parts)| Moving {
                panel,
                way: parts,
                parts,
            });
            self.last = None;
            return turn;
        }
        let passed = self
            .last
            .map_or(0.0, |l| at.duration_since(l).as_secs_f32());
        let part = passed * speed;
        let full = self.now.as_ref().is_none_or(|m| m.way >= m.parts);
        match &mut self.now {
            Some(m) if same => m.way = (m.way + part).min(m.parts),
            Some(m) if m.way > part => {
                if self.last.is_none() {
                    turn.began = Some(false);
                }
                m.way -= part;
            }
            _ => {
                if self.now.as_ref().is_some_and(|m| m.parts > 0.0) {
                    turn.done = Some(false);
                }
                self.now = want.map(|(panel, parts)| Moving {
                    panel,
                    way: 0.0,
                    parts,
                });
                let slides = self.now.as_ref().is_some_and(|m| m.parts > 0.0);
                self.last = slides.then_some(at);
                turn.began = slides.then_some(true);
                return turn;
            }
        }
        let still = same && full;
        if still && self.last.is_some() {
            turn.done = Some(true);
        }
        self.last = (!still).then_some(at);
        turn
    }

    /// Whether a panel is on its way.
    pub fn moving(&self) -> bool {
        self.last.is_some()
    }

    /// The panel on its way, and how far of its parts.
    pub fn way(&self) -> Option<(&K, f32)> {
        let m = self.now.as_ref().filter(|_| self.moving())?;
        Some((&m.panel, m.way))
    }

    /// The panel that is there, on its way or not.
    pub fn there(&self) -> Option<&K> {
        self.now.as_ref().map(|m| &m.panel)
    }
}

/// How a panel opens from the strut that joins it to its tab.
#[derive(Debug, Clone, Copy)]
pub struct Aperture {
    /// The rect the panel goes in, on whose edge it starts.
    pub room: Place,
    pub tab: Place,
    /// Where the panel is when it is open.
    pub panel: Place,
    /// The strut's size, with what the tab's flags add to it.
    pub strut: [f32; 2],
    /// Sideways first, whatever is nearer (flag 4).
    pub sideways: bool,
}

impl Aperture {
    /// Where the panel is `way` of [`OPEN`] along.
    pub fn at(&self, way: f32) -> Place {
        let (room, tab) = (self.room, self.tab);
        let middle = [0, 1].map(|i| tab.0[i] + tab.1[i] / 2.0);
        // How far the tab is from the room's near and far edges.
        let near = [0, 1].map(|i| (middle[i] - room.0[i]).abs());
        let far = [0, 1].map(|i| (middle[i] - room.0[i] - room.1[i]).abs());
        let away = [0, 1].map(|i| near[i].min(far[i]));
        let first = usize::from(!self.sideways && away[1] < away[0]);
        let mut from = (middle, self.strut);
        for i in [0, 1] {
            from.0[i] = (middle[i] - self.strut[i] / 2.0).round();
        }
        from.1[first] = SLIT;
        from.0[first] = room.0[first];
        if near[first] >= far[first] {
            from.0[first] += room.1[first] - SLIT;
        }
        let mut now = from;
        for (axis, k) in [
            (first, way.clamp(0.0, 1.0)),
            (1 - first, (way - 1.0).clamp(0.0, 1.0)),
        ] {
            now.0[axis] = between(from.0[axis], self.panel.0[axis], k);
            now.1[axis] = between(from.1[axis], self.panel.1[axis], k);
        }
        now
    }
}

/// `k` of the way from `from` to `to`.
fn between(from: f32, to: f32, k: f32) -> f32 {
    from + (to - from) * k
}

/// A folding heading's panel `way` along (`0x728c60`, `0x709800`): its
/// column, `tall` high at first, grows upward from its foot; then what is
/// behind it, if anything, spreads sideways out of it to `behind`.
pub fn unfold(column: Place, tall: f32, behind: Option<Place>, way: f32) -> (Place, Option<Place>) {
    let high = between(tall, column.1[1], way.clamp(0.0, 1.0));
    let up = (
        [column.0[0], column.0[1] + column.1[1] - high],
        [column.1[0], high],
    );
    let k = way - 1.0;
    let out = behind.filter(|_| k > 0.0).map(|b| {
        let part = |from: f32, to: f32| between(from, to, k.min(1.0));
        (
            [part(column.0[0], b.0[0]), b.0[1]],
            [part(column.1[0], b.1[0]), b.1[1]],
        )
    });
    (up, out)
}

/// Whether `frame` slides: the frames the bottom bar's tabs open.
pub fn slides(frame: &str) -> bool {
    frame.starts_with("MainUI_") && frame.ends_with("Panel_Frame")
}

/// The layout of the strut that joins `frame` to its tab.
pub fn strut(frame: &str) -> Option<String> {
    let panel = frame.strip_suffix("_Frame").filter(|_| slides(frame))?;
    Some(format!("{panel}_Strut"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const TECH: &str = "MainUI_TechPanel_Frame";
    const EMPIRE: &str = "MainUI_EmpirePanel_Frame";
    /// The departments' frames, from a tab whose middle is at 50.
    const FRAME: Aperture = Aperture {
        room: ([0.0, 0.0], [796.0, 533.0]),
        tab: ([10.0, 533.0], [80.0, 30.0]),
        panel: ([6.0, 4.0], [788.0, 524.0]),
        strut: STRUT,
        sideways: false,
    };

    fn sliding(frame: &str) -> Option<(String, f32)> {
        Some((frame.to_owned(), OPEN))
    }

    fn place(s: &Slides) -> Option<Place> {
        s.way().map(|(_, way)| FRAME.at(way))
    }

    fn close(a: Place, b: Place) -> bool {
        let near = |a: [f32; 2], b: [f32; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < 0.01);
        near(a.0, b.0) && near(a.1, b.1)
    }

    #[test]
    fn a_department_has_a_strut() {
        assert_eq!(strut(TECH).as_deref(), Some("MainUI_TechPanel_Strut"));
        assert_eq!(strut("Sitrep_screen"), None);
    }

    #[test]
    fn a_frame_grows_up_then_out_and_shuts_before_the_next() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut s = Slides::default();
        s.step(None, at(0), 10.0);
        assert!(!s.moving());
        // A slit as wide as the strut, just above the tab.
        s.step(sliding(TECH), at(1000), 10.0);
        assert_eq!(place(&s), Some(([39.0, 531.0], [22.0, 2.0])));
        // A tenth of a second later it is as high as it gets.
        s.step(sliding(TECH), at(1100), 10.0);
        assert!(close(place(&s).unwrap(), ([39.0, 4.0], [22.0, 524.0])));
        // And another tenth opens it, empty for one picture.
        s.step(sliding(TECH), at(1210), 10.0);
        assert!(close(place(&s).unwrap(), FRAME.panel));
        s.step(sliding(TECH), at(1220), 10.0);
        assert!(!s.moving());
        assert_eq!(place(&s), None);
        // Another tab: this one shuts first.
        s.step(sliding(EMPIRE), at(5000), 10.0);
        assert!(s.moving());
        s.step(sliding(EMPIRE), at(5050), 10.0);
        assert_eq!(s.there().unwrap(), TECH);
        s.step(sliding(EMPIRE), at(5250), 10.0);
        assert_eq!(s.there().unwrap(), EMPIRE);
        // Going back to the map shuts it.
        s.step(None, at(5260), 10.0);
        s.step(None, at(5500), 10.0);
        assert!(!s.moving() && s.there().is_none());
    }

    #[test]
    fn off_is_over_at_once_and_other_screens_never_slide() {
        let start = Instant::now();
        let mut s = Slides::default();
        s.step(sliding(TECH), start, speed(0));
        assert!(!s.moving() && s.there().is_some());
        s.step(None, start, speed(0));
        assert!(!s.moving() && s.there().is_none());
        assert_eq!((edge(speed(0)), edge(speed(4))), (speed(0), EDGE));
        let mut s = Slides::default();
        s.step(Some(("Sitrep_Frame".into(), 0.0)), start, speed(1));
        assert!(!s.moving());
        s.step(None, start, speed(1));
        assert!(!s.moving());
        assert!(slides(TECH) && !slides("Sitrep_Frame"));
    }

    #[test]
    fn a_step_tells_what_began_and_what_came_to_rest() {
        let start = Instant::now();
        let mut s: Drawer<u8> = Drawer::default();
        let mut step = |want: Option<u8>, ms: u64, speed: f32| {
            let at = start + Duration::from_millis(ms);
            let t = s.step(want.map(|w| (w, OPEN)), at, speed);
            (t.began, t.done)
        };
        assert_eq!(step(Some(1), 0, 10.0), (Some(true), None));
        assert_eq!(step(Some(1), 100, 10.0), (None, None));
        assert_eq!(step(Some(1), 250, 10.0), (None, None));
        assert_eq!(step(Some(1), 260, 10.0), (None, Some(true)));
        assert_eq!(step(Some(1), 900, 10.0), (None, None));
        // Another: the first shuts, and the other opens after it.
        assert_eq!(step(Some(2), 1000, 10.0), (Some(false), None));
        assert_eq!(step(Some(2), 1250, 10.0), (Some(true), Some(false)));
        assert_eq!(step(Some(2), 1500, 10.0), (None, None));
        assert_eq!(step(Some(2), 1510, 10.0), (None, Some(true)));
        // With the animations off it is done as it begins.
        assert_eq!(step(None, 2000, OFF), (Some(false), Some(false)));
        assert_eq!(step(Some(2), 2100, OFF), (Some(true), Some(true)));
        assert_eq!(step(Some(2), 2200, OFF), (None, None));
    }

    /// Pictures that take longer than a slide lasts still show it.
    #[test]
    fn a_slow_window_shows_the_way_too() {
        let start = Instant::now();
        for (gap, least) in [(60, 1), (300, 1), (16, 3)] {
            let mut clock = Clock::default();
            let mut s: Drawer<()> = Drawer::default();
            let mut between = 0;
            for n in 0..20 {
                // It opens long after the picture before.
                let at = clock.tick(start + Duration::from_millis(n * gap + 5000 * n.min(1)));
                s.step((n > 0).then_some(((), 1.0)), at, EDGE);
                let part = |(_, way)| (0.05..0.95).contains(&way);
                between += u32::from(s.way().is_some_and(part));
            }
            assert!(between >= least, "{gap} ms a picture: {between}");
            assert!(!s.moving() && s.there().is_some());
        }
    }

    #[test]
    fn told_to_shut_halfway_it_goes_back_the_same_way() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut s: Drawer<()> = Drawer::default();
        s.step(Some(((), OPEN)), at(0), 10.0);
        s.step(Some(((), OPEN)), at(50), 10.0);
        s.step(None, at(70), 10.0);
        let way = s.way().unwrap().1;
        assert!((way - 0.3).abs() < 0.01, "{way}");
        s.step(None, at(110), 10.0);
        assert!(!s.moving() && s.there().is_none());
    }

    #[test]
    fn a_panel_opens_from_the_edge_nearest_its_tab() {
        // PLANETARY INFRASTRUCTURE, out from the right edge of its place.
        let a = Aperture {
            room: ([1.0, 5.0], [547.0, 492.0]),
            tab: ([556.0, 297.0], [236.0, 32.0]),
            panel: ([63.0, 129.0], [485.0, 392.0]),
            strut: [50.0, 85.0],
            sideways: false,
        };
        assert_eq!(a.at(0.0), ([546.0, 271.0], [2.0, 85.0]));
        assert_eq!(a.at(1.0), ([63.0, 271.0], [485.0, 85.0]));
        assert_eq!(a.at(OPEN), a.panel);
        // A tab over its place opens downward unless it must go sideways.
        let tab = ([300.0, 80.0], [20.0, 20.0]);
        let mut a = Aperture {
            room: ([200.0, 100.0], [400.0, 300.0]),
            panel: ([200.0, 100.0], [400.0, 300.0]),
            strut: [10.0, 10.0],
            sideways: false,
            tab,
        };
        assert_eq!(a.at(0.0), ([305.0, 100.0], [10.0, 2.0]));
        a.sideways = true;
        assert_eq!(a.at(0.0), ([200.0, 85.0], [2.0, 10.0]));
    }

    #[test]
    fn a_heading_unfolds_upward_and_then_spreads() {
        let column = ([384.0, 54.0], [217.0, 454.0]);
        let behind = ([206.0, 54.0], [563.0, 454.0]);
        let at = |way| unfold(column, 20.0, Some(behind), way);
        assert_eq!(at(0.0), (([384.0, 488.0], [217.0, 20.0]), None));
        assert_eq!(at(1.0), (column, None));
        let half = ([295.0, 54.0], [390.0, 454.0]);
        assert_eq!(at(1.5), (column, Some(half)));
        assert_eq!(at(2.0), (column, Some(behind)));
    }
}
