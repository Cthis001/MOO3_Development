//! The four spending sliders of the Finance screen's BUDGET tab
//! (docs/reverse-engineering/ui-layouts.md, "The budget sliders"). A thumb is
//! moved by whole pixels, and the share is read from where it then is.

use std::time::Duration;

/// The four shares, in thousandths, top row first.
pub type Shares = [u16; 4];

/// How long the track is, and how wide the thumb.
pub const WIDE: f32 = 243.0;
const THUMB: f32 = 15.0;
/// What a share is counted in (`0x8f2e68`): the 5 over 1000 and the 2 taken
/// off again (`0x422ab0`) let the thumb reach both ends.
const WHOLE: f32 = 1005.0;
const OFF: i32 = 2;
/// The thumb's leftmost place, and its rightmost.
const ENDS: [f32; 2] = [-7.0, 235.0];
/// How far a press on the track moves it (`0x705ed0`).
const STEP: f32 = 5.0;

/// Where a share puts the thumb's left edge, in parts of a pixel
/// (`0x705b60`: half its width is cut to 7).
fn place(share: u16) -> f32 {
    f32::from(share) / WHOLE * WIDE - 7.0
}

/// The share of a thumb at `x` (`0x707bc0`, `0x422ab0`), cut.
fn read(x: f32) -> u16 {
    let at = f64::from((x + THUMB / 2.0) / WIDE) * f64::from(WHOLE);
    (at as i32 - OFF).clamp(0, 1000) as u16
}

/// `shares` with `row` at `to`: what takes the four past 1000 comes off the
/// others, first to last (`0x422a30`).
fn set(mut shares: Shares, row: usize, to: u16) -> Shares {
    shares[row] = to;
    let mut over = shares.iter().sum::<u16>().saturating_sub(1000);
    for (i, s) in shares.iter_mut().enumerate() {
        if i != row {
            let cut = over.min(*s);
            *s -= cut;
            over -= cut;
        }
    }
    shares
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Arrow(bool),
    /// Where the thumb and the pointer were as it was taken.
    Thumb {
        from: f32,
        press: f32,
    },
    /// The track, and whether the pointer was left of the thumb.
    Track {
        left: bool,
    },
}

/// The sliders: where each thumb was left, and the one held.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sliders {
    left_at: [Option<f32>; 4],
    held: Option<(usize, Part)>,
    /// Whether the tab shows.
    open: bool,
}

impl Sliders {
    /// Where the left edge of `row`'s thumb is. A thumb keeps the part of a
    /// pixel it was left at, until its share is set some other way.
    pub fn thumb(&self, row: usize, shares: &Shares) -> f32 {
        let kept = self.left_at[row].filter(|x| read(*x) == shares[row]);
        kept.unwrap_or_else(|| place(shares[row]))
    }

    fn move_to(&mut self, row: usize, x: f32, shares: &Shares) -> Shares {
        let x = x.clamp(ENDS[0], ENDS[1]);
        self.left_at[row] = Some(x);
        set(*shares, row, read(x))
    }

    /// A press on `row` at `x` along its track, or on the arrow beside it.
    /// `None` when it is on neither.
    pub fn press(&mut self, row: usize, x: f32, shares: &Shares) -> Option<Shares> {
        let now = self.thumb(row, shares);
        // The arrows lie over the thumb where it reaches past the track.
        let part = if (-10.0..0.0).contains(&x) {
            Part::Arrow(false)
        } else if (WIDE..WIDE + 10.0).contains(&x) {
            Part::Arrow(true)
        } else if (now..now + THUMB).contains(&x) {
            Part::Thumb {
                from: now,
                press: x.floor(),
            }
        } else if (0.0..WIDE).contains(&x) {
            Part::Track { left: x < now }
        } else {
            return None;
        };
        self.held = Some((row, part));
        Some(self.step(x, shares))
    }

    /// Another step of the held arrow or track, the pointer at `x`: the
    /// track's thumb goes on until it is under the pointer.
    pub fn step(&mut self, x: f32, shares: &Shares) -> Shares {
        let Some((row, part)) = self.held else {
            return *shares;
        };
        let now = self.thumb(row, shares);
        match part {
            Part::Thumb { .. } => *shares,
            Part::Arrow(up) => self.move_to(row, now + if up { 1.0 } else { -1.0 }, shares),
            Part::Track { left } => {
                let there = (now..now + THUMB).contains(&x) || left != (x < now);
                let to = now + if left { -STEP } else { STEP };
                let on = (0.0..=WIDE).contains(&(to + THUMB / 2.0));
                if there || !on || !(0.0..WIDE).contains(&x) {
                    return *shares;
                }
                self.move_to(row, to, shares)
            }
        }
    }

    /// The pointer at `x` with a thumb held, which goes with it by whole
    /// pixels. `None` when none is.
    pub fn drag(&mut self, x: f32, shares: &Shares) -> Option<Shares> {
        let (row, Part::Thumb { from, press }) = self.held? else {
            return None;
        };
        Some(self.move_to(row, from + x.floor() - press, shares))
    }

    /// Lets go. Whether one was held.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some()
    }

    /// How long a held arrow or track waits before it moves the thumb
    /// again, `first` for the first time (`0x6ffad0`, `0x7061a0`).
    pub fn wait(&self, first: bool) -> Option<Duration> {
        let (_, part) = self.held?;
        let moves = !matches!(part, Part::Thumb { .. });
        moves.then(|| Duration::from_millis(if first { 500 } else { 100 }))
    }

    /// Notes whether the tab shows; whether that changed.
    pub fn shown(&mut self, open: bool) -> bool {
        if self.open == open {
            return false;
        }
        *self = Sliders {
            open,
            ..Default::default()
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_read_back_from_its_place() {
        for share in 0..=1000 {
            assert_eq!(read(place(share)), share);
        }
        assert_eq!(ENDS.map(read), [0, 1000]);
    }

    /// QA on the KLACKON save: five clicks take Grants to Planets from
    /// 9,855 to 49,277 AU, shares 5 and 25.
    #[test]
    fn an_arrow_moves_the_thumb_a_pixel() {
        let mut s = Sliders::default();
        let mut now = [50, 100, 50, 5];
        let mut seen = Vec::new();
        for _ in 0..5 {
            now = s.press(3, WIDE + 3.0, &now).unwrap();
            assert!(s.release());
            seen.push(now[3]);
        }
        assert_eq!(seen, [9, 13, 17, 21, 25]);
        assert_eq!(now[..3], [50, 100, 50]);
        // The part of a pixel left over adds up: 30 clicks are 124, not 120.
        for _ in 0..25 {
            now = s.press(3, WIDE + 3.0, &now).unwrap();
        }
        assert_eq!(now[3], 129);
        for _ in 0..40 {
            now = s.press(3, -3.0, &now).unwrap();
        }
        assert_eq!(now[3], 0);
    }

    #[test]
    fn the_others_give_way_first_to_last() {
        assert_eq!(set([400, 300, 200, 100], 1, 750), [0, 750, 150, 100]);
        assert_eq!(set([400, 300, 200, 100], 0, 1000), [1000, 0, 0, 0]);
        assert_eq!(set([0, 0, 0, 0], 2, 1000), [0, 0, 1000, 0]);
    }

    #[test]
    fn the_track_moves_the_thumb_five_pixels_until_it_is_there() {
        let mut s = Sliders::default();
        let mut now = s.press(0, 40.0, &[100, 0, 0, 0]).unwrap();
        assert_eq!(now[0], 120);
        for _ in 0..20 {
            now = s.step(40.0, &now);
        }
        let x = s.thumb(0, &now);
        assert!((x..x + THUMB).contains(&40.0), "{x}");
        assert_eq!(s.wait(true), Some(Duration::from_millis(500)));
    }

    #[test]
    fn a_thumb_goes_with_the_pointer() {
        let mut s = Sliders::default();
        let from = [100, 0, 0, 0];
        assert_eq!(s.press(0, 20.0, &from), Some(from), "only taken");
        assert_eq!(s.wait(true), None);
        assert_eq!(s.drag(30.0, &from).unwrap()[0], 141);
        assert_eq!(s.drag(900.0, &from).unwrap()[0], 1000);
        assert_eq!(s.drag(-900.0, &from).unwrap()[0], 0);
        // Back where it was taken, it is what it was.
        assert_eq!(s.drag(20.0, &from), Some(from));
        assert!(s.release());
        assert_eq!(s.drag(30.0, &from), None);
    }
}
