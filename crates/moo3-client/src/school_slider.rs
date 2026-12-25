//! The funding slider of a school's line on the Technology screen's RESEARCH
//! tab: its arrows, its thumb and the track beside it
//! (docs/reverse-engineering/research.md, "The RESEARCH tab's sliders").

use std::time::Duration;

/// How long the track is.
pub const WIDE: f32 = 74.0;
/// Half the thumb (`FndLvThm`, 14 wide): its middle is the share.
pub const HALF: f32 = 7.0;
/// How far a press beside the thumb moves it towards the pointer
/// (`0x705ed0`).
const STEP: f32 = 5.0;

/// The place of a share on the track, in parts of a pixel.
pub fn along(share: u8) -> f32 {
    f32::from(share.min(100)) / 100.0 * WIDE
}

/// The share of a thumb whose middle is at `x` (`0x458320`): cut, not
/// rounded, but for what the sum itself loses.
pub fn under(x: f32) -> u8 {
    (x.clamp(0.0, WIDE) / WIDE * 100.0 + 1e-3) as u8
}

/// What the left button is held down on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    /// An arrow, and whether it is the up one.
    Arrow(bool),
    /// The thumb: where its middle was and where the pointer was as it was
    /// taken, and where its middle is now.
    Thumb { from: f32, press: f32, now: f32 },
    /// The track, and whether the pointer was left of the thumb.
    Track { left: bool },
}

/// A slider held: the line it is on and where its track starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub row: usize,
    track: f32,
    part: Part,
}

impl Held {
    /// An arrow of line `row` pressed, and the share that gives.
    pub fn arrow(row: usize, up: bool, share: u8) -> (Held, u8) {
        let held = Held {
            row,
            track: 0.0,
            part: Part::Arrow(up),
        };
        (held, held.arrow_to(up, share))
    }

    fn arrow_to(&self, up: bool, share: u8) -> u8 {
        if up {
            share.saturating_add(1).min(100)
        } else {
            share.saturating_sub(1)
        }
    }

    /// Whether `x` is on the thumb of a slider at `share`, its track
    /// starting at `track`.
    pub fn on_thumb(track: f32, share: u8, x: f32) -> bool {
        let foot = track + along(share) - HALF;
        (foot..foot + 2.0 * HALF).contains(&x)
    }

    /// The thumb taken at `x`.
    pub fn thumb(row: usize, track: f32, share: u8, x: f32) -> Held {
        let from = along(share);
        Held {
            row,
            track,
            part: Part::Thumb {
                from,
                press: x.floor(),
                now: from,
            },
        }
    }

    /// The track pressed at `x`, beside the thumb, and the share that
    /// gives.
    pub fn track(row: usize, track: f32, share: u8, x: f32) -> (Held, u8) {
        let to = Self::towards(track, share, x);
        let left = x <= track + along(to) - HALF;
        let part = Part::Track { left };
        (Held { row, track, part }, to)
    }

    /// The share with the thumb moved towards `x`, unless that takes it off
    /// the track.
    fn towards(track: f32, share: u8, x: f32) -> u8 {
        let now = along(share);
        let to = now + if now < x.floor() - track { STEP } else { -STEP };
        if (0.0..=WIDE).contains(&to) {
            under(to)
        } else {
            share
        }
    }

    /// How long a held arrow or track waits before it moves the thumb
    /// again, `first` for the first time. The arrows' repeat gap is 0 in
    /// the layout: once a frame.
    pub fn wait(&self, first: bool) -> Option<Duration> {
        let ms = match (self.part, first) {
            (Part::Thumb { .. }, _) => return None,
            (Part::Arrow(_), true) => 1000,
            (Part::Arrow(_), false) => 33,
            (Part::Track { .. }, true) => 500,
            (Part::Track { .. }, false) => 100,
        };
        Some(Duration::from_millis(ms))
    }

    /// The share after another step with the pointer at `x`: the track's
    /// thumb goes on until it is under the pointer.
    pub fn again(&self, share: u8, x: f32) -> u8 {
        match self.part {
            Part::Thumb { .. } => share,
            Part::Arrow(up) => self.arrow_to(up, share),
            Part::Track { left } => {
                let foot = self.track + along(share) - HALF;
                let off = !(self.track..self.track + WIDE).contains(&x);
                if off || Self::on_thumb(self.track, share, x) || left != (x <= foot) {
                    share
                } else {
                    Self::towards(self.track, share, x)
                }
            }
        }
    }

    /// The pointer at `x`: a held thumb goes with it by whole pixels.
    /// Whether one is held.
    pub fn drag(&mut self, x: f32) -> bool {
        let Part::Thumb { from, press, now } = &mut self.part else {
            return false;
        };
        *now = (*from + x.floor() - *press).clamp(0.0, WIDE);
        true
    }

    /// Where the middle of a held thumb is.
    pub fn dragged(&self) -> Option<f32> {
        match self.part {
            Part::Thumb { now, .. } => Some(now),
            _ => None,
        }
    }

    /// The share a thumb let go gives, if it was moved.
    pub fn dropped(&self) -> Option<u8> {
        match self.part {
            Part::Thumb { from, now, .. } if from != now => Some(under(now)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumb_goes_with_the_pointer_and_gives_the_share_under_it() {
        // 17 per cent: the middle is 12.58 along the track at 120.
        assert!(Held::on_thumb(120.0, 17, 126.0) && Held::on_thumb(120.0, 17, 139.0));
        assert!(!Held::on_thumb(120.0, 17, 140.0));
        for share in 0..=100 {
            assert_eq!(under(along(share)), share);
        }
        let mut held = Held::thumb(2, 120.0, 17, 130.4);
        assert_eq!(held.dropped(), None, "not moved");
        assert!(held.drag(154.9));
        assert_eq!(held.dragged(), Some(along(17) + 24.0));
        assert_eq!(held.dropped(), Some(49));
        for (x, share) in [(900.0, 100), (-900.0, 0)] {
            held.drag(x);
            assert_eq!(held.dropped(), Some(share));
        }
        assert_eq!(held.wait(true), None);
    }

    #[test]
    fn the_track_moves_the_thumb_five_pixels_until_it_is_there() {
        let x = 170.0;
        let (held, mut share) = Held::track(0, 120.0, 17, x);
        assert_eq!(share, 23, "6.76 more, cut");
        for _ in 0..20 {
            share = held.again(share, x);
        }
        assert!(Held::on_thumb(120.0, share, x), "{share}");
        let (held, down) = Held::track(0, 120.0, 50, 121.0);
        assert_eq!(down, 43);
        assert_eq!(held.again(down, 170.0), down, "the pointer went past it");
        // It never leaves the track.
        assert_eq!(Held::track(0, 120.0, 93, 193.9).1, 99);
        assert_eq!(Held::track(0, 120.0, 94, 193.9).1, 94);
        assert_eq!(Held::track(0, 120.0, 7, 120.0).1, 0);
        assert_eq!(Held::track(0, 120.0, 6, 120.0).1, 6);
    }

    #[test]
    fn a_held_arrow_goes_on_a_point_at_a_time_and_stops_at_the_ends() {
        let (held, share) = Held::arrow(0, true, 98);
        assert_eq!([share, held.again(share, 0.0)], [99, 100]);
        assert_eq!(held.again(100, 0.0), 100);
        assert_eq!(Held::arrow(0, false, 0).1, 0);
    }
}
