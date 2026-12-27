//! The mouse cursors (plan 9.28): the original's own 18 `.cur` and `.ani`
//! files, which one shows when, and the map scrolling at the window's edge
//! that some of them go with. See "The mouse cursors" in
//! `docs/reverse-engineering/ui-layouts.md`.

use crate::Image;
use std::path::Path;
use std::time::Duration;

/// The game's cursors, in the original's numbering from 1 (`0x41efd0`
/// loads them in this order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Arrow,
    Friend,
    Enemy,
    Waiting,
    Move,
    Patrol,
    Invalid,
    Attack,
    Attacking,
    TopRight,
    TopLeft,
    Top,
    Left,
    BottomRight,
    BottomLeft,
    Right,
    Bottom,
    Direction,
}

/// Every cursor and its file in `GameAssets/Common/Cursors`.
pub const FILES: [(Kind, &str); 18] = [
    (Kind::Arrow, "Nav_Arr.cur"),
    (Kind::Friend, "Nav_Friend.ani"),
    (Kind::Enemy, "Nav_Enemy.ani"),
    (Kind::Waiting, "waiting.ani"),
    (Kind::Move, "move.cur"),
    (Kind::Patrol, "patrol.cur"),
    (Kind::Invalid, "invalidTarget.cur"),
    (Kind::Attack, "staticAttack.cur"),
    (Kind::Attacking, "animatedAttack.ani"),
    (Kind::TopRight, "topright.cur"),
    (Kind::TopLeft, "topleft.cur"),
    (Kind::Top, "top.cur"),
    (Kind::Left, "Left.cur"),
    (Kind::BottomRight, "BottomRight.cur"),
    (Kind::BottomLeft, "BottomLeft.cur"),
    (Kind::Right, "Right.cur"),
    (Kind::Bottom, "Bottom.cur"),
    (Kind::Direction, "direction.cur"),
];

/// The size Windows gives a cursor it loads from a file, as the original
/// has it do: the edge arrows are 64 pixels in their files.
const SIZE: u32 = 32;

/// What the pointer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    /// None: a movie plays (`0x4c3cb0`).
    Hidden,
    /// The system's text cursor, over a text box (`0x72f940`), whatever the
    /// CURSOR option.
    Text,
    /// One of the game's, or with the option at System the system's own
    /// that stands for it.
    Game(Kind),
}

/// What the choice of a cursor goes by.
#[derive(Debug, Clone, Copy, Default)]
pub struct Now {
    pub movie: bool,
    /// The game works and takes no clicks (`0x4c41a0`, `0x4883d0`).
    pub waiting: bool,
    /// The map follows the mouse (`0x567c00`).
    pub dragging: bool,
    pub over_text: bool,
    /// The window's edge the pointer is at, with the map free to scroll
    /// ([`edge`]).
    pub edge: Option<[i8; 2]>,
    /// What the field of a battle on the screen gives the pointer
    /// ([`crate::battle_view::View::cursor`]).
    pub battle: Option<Kind>,
}

pub fn pick(now: Now) -> Pointer {
    if now.movie {
        Pointer::Hidden
    } else if now.waiting {
        Pointer::Game(Kind::Waiting)
    } else if now.dragging {
        Pointer::Game(Kind::Direction)
    } else if let Some(way) = now.edge {
        Pointer::Game(arrow(way))
    } else if let Some(kind) = now.battle {
        Pointer::Game(kind)
    } else if now.over_text {
        Pointer::Text
    } else {
        Pointer::Game(Kind::Arrow)
    }
}

/// How far in from the 800 by 600 screen's edge the map scrolls
/// (`MainUI_Screen`, `ScrollTL` to `ScrollLf`).
const EDGE: f32 = 2.0;

/// The way the map scrolls with the pointer at `p` in a window of `size`
/// pixels, drawn at `scale`: -1 for left and up, 1 for right and down. A
/// pointer outside the window is at no edge of it.
pub fn edge(p: [f32; 2], size: [f32; 2], scale: f32) -> Option<[i8; 2]> {
    if (0..2).any(|i| p[i] < 0.0 || p[i] >= size[i]) {
        return None;
    }
    // The last pixel is always in, however small the window.
    let near = (EDGE * scale).max(1.0);
    let way = [0, 1].map(|i| {
        if p[i] < near {
            -1
        } else if p[i] >= size[i] - near {
            1
        } else {
            0
        }
    });
    (way != [0, 0]).then_some(way)
}

fn arrow(way: [i8; 2]) -> Kind {
    match way {
        [-1, -1] => Kind::TopLeft,
        [0, -1] => Kind::Top,
        [1, -1] => Kind::TopRight,
        [1, 0] => Kind::Right,
        [1, 1] => Kind::BottomRight,
        [0, 1] => Kind::Bottom,
        [-1, 1] => Kind::BottomLeft,
        [-1, 0] => Kind::Left,
        _ => Kind::Arrow,
    }
}

/// How many parsecs a second the map scrolls (`0x5676f0`): the speed
/// setting times the fourth root of the zoom, which is in pixels a parsec
/// of the 800 by 600 screen and goes from 1 to 6 in the original.
pub fn scroll_speed(setting: u32, zoom: f32) -> f32 {
    setting as f32 * zoom.clamp(1.0, 6.0).sqrt().sqrt()
}

/// A cursor's pictures, each shown for its time, and its point.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub frames: Vec<Image>,
    pub steps: Vec<(usize, Duration)>,
    pub point: [u32; 2],
}

impl Shape {
    /// The cursor `kind` from the folder `dir`, `times` as large.
    pub fn load(dir: &Path, kind: Kind, times: u32) -> Result<Shape, String> {
        let name = FILES
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or("", |(_, n)| n);
        let path = dir.join(name);
        let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let shape =
            Shape::parse(&data).ok_or_else(|| format!("{}: not a cursor", path.display()))?;
        Ok(shape.sized(times.max(1)))
    }

    /// Reads a `.cur` or `.ani` file.
    pub fn parse(data: &[u8]) -> Option<Shape> {
        if data.get(..4)? != b"RIFF" {
            let (image, point) = cursor(data)?;
            return Some(Shape {
                frames: vec![image],
                steps: vec![(0, Duration::ZERO)],
                point,
            });
        }
        let mut shape = Shape {
            frames: Vec::new(),
            steps: Vec::new(),
            point: [0, 0],
        };
        let (mut rate, mut rates, mut order) = (0, Vec::new(), Vec::new());
        let numbers = |b: &[u8]| -> Vec<u32> {
            b.chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        };
        for (id, body) in chunks(data.get(12..)?) {
            match &id {
                b"anih" => rate = *numbers(body).get(7)?,
                b"rate" => rates = numbers(body),
                b"seq " => order = numbers(body),
                b"LIST" if body.starts_with(b"fram") => {
                    for (_, icon) in chunks(&body[4..]) {
                        let (image, point) = cursor(icon)?;
                        shape.frames.push(image);
                        shape.point = point;
                    }
                }
                _ => {}
            }
        }
        if order.is_empty() {
            order = (0..shape.frames.len() as u32).collect();
        }
        for (i, frame) in order.into_iter().enumerate() {
            let sixtieths = rates.get(i).copied().unwrap_or(rate).max(1);
            let frame = usize::try_from(frame).ok()?;
            shape.frames.get(frame)?;
            let time = Duration::from_secs_f64(f64::from(sixtieths) / 60.0);
            shape.steps.push((frame, time));
        }
        (!shape.steps.is_empty()).then_some(shape)
    }

    /// `times` the size Windows would show it at.
    fn sized(mut self, times: u32) -> Shape {
        let from = self.frames.first().map_or(SIZE, |f| f.width.max(1));
        for image in &mut self.frames {
            *image = resized(image, SIZE * times);
        }
        self.point = self
            .point
            .map(|v| (v * SIZE * times / from).min(SIZE * times - 1));
        self
    }

    /// The picture to show `at` this long after the cursor came up, and
    /// how long until the next, if it moves.
    pub fn at(&self, at: Duration) -> (usize, Option<Duration>) {
        let whole: Duration = self.steps.iter().map(|s| s.1).sum();
        if self.steps.len() < 2 || whole.is_zero() {
            return (self.steps.first().map_or(0, |s| s.0), None);
        }
        let mut left = Duration::from_nanos((at.as_nanos() % whole.as_nanos()) as u64);
        for &(frame, time) in &self.steps {
            if left < time {
                return (frame, Some(time - left));
            }
            left -= time;
        }
        (self.steps[0].0, Some(self.steps[0].1))
    }
}

/// The chunks of a RIFF file's `data`, each at an even place.
fn chunks(mut data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    while let Some((head, rest)) = data.split_first_chunk::<8>() {
        let [a, b, c, d, len @ ..] = *head;
        let len = u32::from_le_bytes(len) as usize;
        let Some(body) = rest.get(..len) else { break };
        out.push(([a, b, c, d], body));
        data = rest.get(len + len % 2..).unwrap_or_default();
    }
    out
}

/// The first picture of a `.cur` file and its point. The game's have 24
/// bits a pixel and a mask, both from the bottom row up.
fn cursor(data: &[u8]) -> Option<(Image, [u32; 2])> {
    let short = |at: usize| Some(u16::from_le_bytes(*data.get(at..)?.first_chunk()?));
    let long = |at: usize| Some(u32::from_le_bytes(*data.get(at..)?.first_chunk()?));
    if short(2)? != 2 || short(4)? == 0 {
        return None;
    }
    let point = [short(10)?, short(12)?].map(u32::from);
    let at = long(18)? as usize;
    let (head, width) = (long(at)? as usize, long(at.checked_add(4)?)?);
    // Its height counts the colours and the mask.
    let height = long(at + 8)? / 2;
    let size = 1..=256;
    if short(at + 14)? != 24 || !size.contains(&width) || !size.contains(&height) {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    let (row, mask_row) = ((w * 3).div_ceil(4) * 4, w.div_ceil(32) * 4);
    let colours = data.get(at.checked_add(head)?..)?;
    let mask = colours.get(row * h..)?;
    let mut image = Image::new(width, height);
    for y in 0..h {
        for x in 0..w {
            let up = h - 1 - y;
            let c = colours.get(up * row + x * 3..)?.first_chunk::<3>()?;
            let clear = mask.get(up * mask_row + x / 8)? >> (7 - x % 8) & 1 == 1;
            let to = (y * w + x) * 4;
            let alpha = if clear { 0 } else { 255 };
            image.rgba[to..to + 4].copy_from_slice(&[c[2], c[1], c[0], alpha]);
        }
    }
    Some((image, point))
}

/// `image` as a square of `side` pixels: the mean of the pixels that fall
/// together, or each pixel repeated.
fn resized(image: &Image, side: u32) -> Image {
    if [image.width, image.height] == [side, side] {
        return image.clone();
    }
    let mut out = Image::new(side, side);
    let span = |i: u32, of: u32| {
        let from = i * of / side;
        from..((i + 1) * of / side).max(from + 1)
    };
    for y in 0..side {
        for x in 0..side {
            let (mut sum, mut alpha, mut count) = ([0; 3], 0, 0);
            for v in span(y, image.height) {
                for u in span(x, image.width) {
                    let at = ((v * image.width + u) * 4) as usize;
                    let p = &image.rgba[at..at + 4];
                    for (s, c) in sum.iter_mut().zip(p) {
                        *s += u32::from(*c) * u32::from(p[3]);
                    }
                    alpha += u32::from(p[3]);
                    count += 1;
                }
            }
            let to = ((y * side + x) * 4) as usize;
            for (i, s) in sum.iter().enumerate() {
                out.rgba[to + i] = (s / alpha.max(1)) as u8;
            }
            out.rgba[to + 3] = (alpha / count) as u8;
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A 2 by 2 cursor: red, green over blue and a clear pixel.
    fn small() -> Vec<u8> {
        let mut b = vec![0, 0, 2, 0, 1, 0, 2, 2, 0, 0, 1, 0, 0, 0];
        b.extend(64_u32.to_le_bytes());
        b.extend(22_u32.to_le_bytes());
        b.extend(40_u32.to_le_bytes());
        b.extend(2_u32.to_le_bytes());
        b.extend(4_u32.to_le_bytes());
        b.extend([1, 0, 24, 0]);
        b.extend([0; 24]);
        b.extend([255, 0, 0, 0, 0, 0, 0, 0]);
        b.extend([0, 0, 255, 0, 255, 0, 0, 0]);
        b.extend([0b0100_0000, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn a_cursor_reads_from_the_bottom_up() {
        let s = Shape::parse(&small()).unwrap();
        assert_eq!(s.point, [1, 0]);
        assert_eq!(
            s.frames[0].rgba,
            [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0]
        );
        assert_eq!(s.at(Duration::from_secs(9)), (0, None));
        assert!(Shape::parse(&small()[..60]).is_none());
        // Drawn larger, its point stays on its pixel.
        assert_eq!(s.sized(2).point, [32, 0]);
    }

    #[test]
    fn an_animation_goes_round() {
        let sixth = Duration::from_millis(100);
        let s = Shape {
            frames: vec![Image::new(1, 1); 2],
            steps: vec![(0, sixth), (1, 2 * sixth)],
            point: [0, 0],
        };
        assert_eq!(s.at(Duration::ZERO), (0, Some(sixth)));
        assert_eq!(s.at(2 * sixth), (1, Some(sixth)));
        assert_eq!(s.at(3 * sixth), (0, Some(sixth)));
    }

    #[test]
    fn the_edges_scroll_the_map() {
        let size = [1600.0, 1200.0];
        assert_eq!(edge([800.0, 600.0], size, 2.0), None);
        assert_eq!(edge([3.0, 600.0], size, 2.0), Some([-1, 0]));
        assert_eq!(edge([4.0, 600.0], size, 2.0), None);
        assert_eq!(edge([1599.0, 1199.0], size, 2.0), Some([1, 1]));
        assert_eq!(edge([199.0, 9.0], [200.0, 150.0], 0.25), Some([1, 0]));
        // Outside the window is not at its edge (QA: the map ran off after
        // the window shrank from under the pointer).
        assert_eq!(edge([900.0, 400.0], [700.0, 860.0], 0.875), None);
        assert_eq!(edge([900.0, 700.0], [1560.0, 560.0], 0.93), None);
        assert_eq!(edge([-1.0, 400.0], [700.0, 860.0], 0.875), None);
        assert!((scroll_speed(50, 1.0) - 50.0).abs() < 1e-3);
        assert!((scroll_speed(50, 100.0) - 78.25).abs() < 0.01);
    }

    #[test]
    fn each_place_has_its_cursor() {
        let now = Now {
            edge: Some([1, -1]),
            over_text: true,
            ..Now::default()
        };
        assert_eq!(pick(Now::default()), Pointer::Game(Kind::Arrow));
        assert_eq!(pick(now), Pointer::Game(Kind::TopRight));
        assert_eq!(pick(Now { edge: None, ..now }), Pointer::Text);
        let fights = Now {
            battle: Some(Kind::Attack),
            ..now
        };
        assert_eq!(pick(fights), Pointer::Game(Kind::TopRight));
        let inside = Now {
            edge: None,
            ..fights
        };
        assert_eq!(pick(inside), Pointer::Game(Kind::Attack));
        let waits = Now {
            waiting: true,
            ..now
        };
        assert_eq!(pick(waits), Pointer::Game(Kind::Waiting));
        assert_eq!(
            pick(Now {
                movie: true,
                ..waits
            }),
            Pointer::Hidden
        );
    }

    #[test]
    fn real_cursors_load() {
        let Some(dir) = std::env::var_os("MOO3_INSTALL_DIR") else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to run");
            return;
        };
        let dir = moo3_data::Install::open(Path::new(&dir)).unwrap().cursors();
        for (kind, name) in FILES {
            let s = Shape::load(&dir, kind, 1).unwrap();
            assert!(s.frames.iter().all(|f| f.width == 32), "{name}");
            assert!(s.point.iter().all(|&p| p < 32), "{name}");
            assert_eq!(s.at(Duration::ZERO).1.is_some(), name.ends_with(".ani"));
            // Something shows, and not a full square.
            let seen = s.frames[0].rgba.chunks(4).filter(|p| p[3] > 0).count();
            assert!((20..1024).contains(&seen), "{name}: {seen}");
        }
    }
}
