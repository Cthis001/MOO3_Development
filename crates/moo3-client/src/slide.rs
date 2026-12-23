//! The department frames sliding open and shut, as the original's
//! "aperture" buttons do it (`tSmartApertureButtonAuto`, `0x735830` and
//! `0x735ea0`).
//!
//! A frame starts as a slit two pixels high just above its tab, as wide
//! as the strut that joins them. It grows up to its full height, then
//! out to its full width, and only then shows its screen. Shutting runs
//! the same way back, the screen gone first. Each of the two parts takes
//! one over the UI animation speed seconds (`0x41f947`). Tabs inside a
//! screen are marked "instant" in the layouts and never slide.

use std::time::Instant;

/// The two parts of the way: up, then out.
const OPEN: f32 = 2.0;
/// A strut's width, and how high the slit is.
const STRUT: f32 = 22.0;
const SLIT: f32 = 2.0;

/// The speed for each choice of the UI ANIMATION SPEED option: Off,
/// Normal, Fast, Faster and Lightning. Off is over within a frame.
pub fn speed(choice: u8) -> f32 {
    match choice {
        0 => 500.0,
        1 => 9.0,
        2 => 12.0,
        3 => 15.0,
        _ => 20.0,
    }
}

/// A frame on its way: which, and how far of [`OPEN`].
#[derive(Debug, Clone, PartialEq)]
struct Moving {
    frame: String,
    way: f32,
}

/// The frame shown and where it is.
#[derive(Debug, Clone, Default)]
pub struct Slides {
    now: Option<Moving>,
    /// When it last moved, while it moves.
    last: Option<Instant>,
}

impl Slides {
    /// Moves on to `at`, towards showing `want` (the open frame, and
    /// whether it slides). A frame that is shown shuts before another
    /// opens.
    pub fn step(&mut self, want: Option<(&str, bool)>, at: Instant, speed: f32) {
        let passed = self
            .last
            .map_or(0.0, |l| at.duration_since(l).as_secs_f32());
        let part = passed * speed;
        let there = self.now.as_ref().map(|m| m.frame.as_str()) == want.map(|w| w.0);
        match (&mut self.now, want) {
            (Some(m), _) if there => m.way = (m.way + part).min(OPEN),
            (Some(m), _) if slides(&m.frame) && m.way > part => m.way -= part,
            (_, Some((frame, true))) => {
                self.now = Some(Moving {
                    frame: frame.to_owned(),
                    way: 0.0,
                });
            }
            (_, Some((frame, false))) => {
                self.now = Some(Moving {
                    frame: frame.to_owned(),
                    way: OPEN,
                });
            }
            (_, None) => self.now = None,
        }
        let there = self.now.as_ref().map(|m| m.frame.as_str()) == want.map(|w| w.0);
        let still = there && self.now.as_ref().is_none_or(|m| m.way >= OPEN);
        self.last = (!still).then_some(at);
    }

    /// Whether a frame is on its way.
    pub fn moving(&self) -> bool {
        self.last.is_some()
    }

    /// The frame on its way and where it is, when its full place is `at`
    /// and `size` in an area of `area`, whose foot is its tab's top and
    /// whose tab has its middle at `tab`.
    pub fn place(
        &self,
        tab: impl Fn(&str) -> f32,
        area: [f32; 2],
        (at, size): ([f32; 2], [f32; 2]),
    ) -> Option<(&str, [f32; 2], [f32; 2])> {
        let m = self.now.as_ref().filter(|_| self.moving())?;
        let (up, out) = (m.way.min(1.0), (m.way - 1.0).max(0.0));
        let part = |from: f32, to: f32, k: f32| from + (to - from) * k;
        Some((
            &m.frame,
            [
                part(tab(&m.frame) - STRUT / 2.0, at[0], out),
                part(area[1] - SLIT, at[1], up),
            ],
            [part(STRUT, size[0], out), part(SLIT, size[1], up)],
        ))
    }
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
    const FULL: ([f32; 2], [f32; 2]) = ([6.0, 4.0], [788.0, 524.0]);

    fn place(s: &Slides) -> Option<([f32; 2], [f32; 2])> {
        s.place(|_| 50.0, [796.0, 533.0], FULL)
            .map(|(_, at, size)| (at, size))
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
        s.step(Some((TECH, true)), at(1000), 10.0);
        assert_eq!(place(&s), Some(([39.0, 531.0], [22.0, 2.0])));
        // A tenth of a second later it is as high as it gets.
        s.step(Some((TECH, true)), at(1100), 10.0);
        let (p, size) = place(&s).unwrap();
        assert!((p[1] - 4.0).abs() < 0.01 && (size[1] - 524.0).abs() < 0.01);
        assert!((size[0] - 22.0).abs() < 0.01);
        // And another tenth opens it.
        s.step(Some((TECH, true)), at(1210), 10.0);
        assert!(!s.moving());
        assert_eq!(place(&s), None);
        // Another tab: this one shuts first.
        s.step(Some((EMPIRE, true)), at(5000), 10.0);
        assert!(s.moving());
        s.step(Some((EMPIRE, true)), at(5050), 10.0);
        assert_eq!(s.now.as_ref().unwrap().frame, TECH);
        s.step(Some((EMPIRE, true)), at(5250), 10.0);
        assert_eq!(s.now.as_ref().unwrap().frame, EMPIRE);
        // Going back to the map shuts it.
        s.step(None, at(5260), 10.0);
        s.step(None, at(5500), 10.0);
        assert!(!s.moving() && s.now.is_none());
    }

    #[test]
    fn off_is_over_at_once_and_other_screens_never_slide() {
        let start = Instant::now();
        let mut s = Slides::default();
        s.step(Some((TECH, true)), start, speed(0));
        s.step(
            Some((TECH, true)),
            start + Duration::from_millis(16),
            speed(0),
        );
        assert!(!s.moving());
        let mut s = Slides::default();
        s.step(Some(("Sitrep_Frame", false)), start, speed(1));
        assert!(!s.moving());
        s.step(None, start, speed(1));
        assert!(!s.moving());
        assert!(slides(TECH) && !slides("Sitrep_Frame"));
    }
}
