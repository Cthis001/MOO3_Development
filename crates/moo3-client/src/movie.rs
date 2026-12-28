//! The original's full-screen movies (plan 6.7): which one plays when,
//! and playing one from the player's install (decoded by
//! [`moo3_data::bink`], plan 9.54).

use crate::mixer::Sound;
use moo3_data::bink::{self, Header};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use winit::keyboard::{Key, NamedKey};

/// The movies at start-up, in the order they play. `0x4c52e2` queues
/// them from the start-up state, unless the movie switch (`0x97a061`) is
/// off or the game was started with arguments.
pub const OPENING: [&str; 3] = [
    "Infogrames bumper.bik",
    "qsilogo800600.bik",
    "intro_w_sound_1k.bik",
];

/// The winner's movie by how the game was won (table `0x902700`,
/// indexed by the kind kept at `0x9c04a8`; see `moo3_sim::victory::kind`).
pub const WIN: [&str; 3] = ["spaceending.bik", "fifth_x_win.bik", "Senatewin.bik"];

/// Everyone else's (table `0x90270c`, by the reason at `0x9c04ac`: the
/// same movie for each).
pub const DEFEAT: &str = "defeat.bik";

/// The movie for the end of the game as the local player sees it.
pub fn ending(kind: u8, won: bool) -> &'static str {
    match (won, WIN.get(usize::from(kind))) {
        (true, Some(m)) => m,
        _ => DEFEAT,
    }
}

/// The frame showing `seconds` after the start.
pub fn frame_at(seconds: f64, fps: f64) -> u32 {
    if seconds <= 0.0 || fps <= 0.0 {
        0
    } else {
        (seconds * fps) as u32
    }
}

/// Take movies off `queue` until one opens. The ones that do not are
/// passed over, as the original does with a missing file (`0x4c3cb0`);
/// the ones behind it stay queued.
pub fn next_of<T>(
    queue: &mut VecDeque<&'static str>,
    mut open: impl FnMut(&'static str) -> Option<T>,
) -> Option<T> {
    while let Some(name) = queue.pop_front() {
        if let Some(movie) = open(name) {
            return Some(movie);
        }
    }
    None
}

/// Whether a press of `key` ends the movie playing: Escape and Space, as
/// in the original (`0x4c3c60`). The next one queued then starts.
pub fn skips(key: &Key) -> bool {
    match key {
        Key::Named(k) => matches!(k, NamedKey::Escape | NamedKey::Space),
        Key::Character(c) => c == " ",
        _ => false,
    }
}

/// The original's screen, which it draws a movie in the middle of at the
/// movie's own size (`0x466530`).
const SCREEN: [f32; 2] = [800.0, 600.0];

/// Where a `w` x `h` picture goes in a `screen`: as large as fits,
/// centred, its shape kept (black bars on the rest). One smaller than the
/// original's screen both ways keeps the border it had there.
pub fn fit(w: u32, h: u32, screen: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let within = if w < SCREEN[0] && h < SCREEN[1] {
        SCREEN
    } else {
        [w, h]
    };
    let scale = (screen[0] / within[0]).min(screen[1] / within[1]);
    let size = [w * scale, h * scale];
    (
        [(screen[0] - size[0]) / 2.0, (screen[1] - size[1]) / 2.0],
        size,
    )
}

/// A movie playing: its pictures and its sound are decoded on a thread
/// each.
pub struct Movie {
    pub header: Header,
    pictures: Receiver<Vec<u8>>,
    sound: Option<Receiver<Sound>>,
    /// The first picture, taken by `ready` before the clock starts.
    first: Option<Vec<u8>>,
    /// Frames taken so far.
    shown: u32,
    done: bool,
}

impl Movie {
    /// Start decoding `file`.
    pub fn open(file: &Path) -> Result<Movie, String> {
        let name = file.display().to_string();
        let data = std::fs::read(file).map_err(|e| format!("{name}: {e}"))?;
        Self::decode(&name, data)
    }

    /// Start decoding the movie file `data`, named `name` for errors.
    pub fn decode(name: &str, data: Vec<u8>) -> Result<Movie, String> {
        let movie = Arc::new(bink::Movie::parse(name, data).map_err(|e| e.to_string())?);
        let header = movie.header;
        // The threads end when this end of their channel is gone.
        let sound = movie.sound.map(|(rate, channels)| {
            let (send, sound) = sync_channel(1);
            let movie = Arc::clone(&movie);
            std::thread::spawn(move || {
                let samples = movie.samples().into();
                let _ = send.send(Sound {
                    channels,
                    rate,
                    samples,
                });
            });
            sound
        });
        let (send, pictures) = sync_channel(8);
        let name = name.to_owned();
        std::thread::spawn(move || {
            let mut video = movie.video();
            let mut told = false;
            for i in 0..header.frames as usize {
                let Some((_, packet)) = movie.packets(i) else {
                    break;
                };
                // A damaged picture shows as far as it could be read.
                if let Err(e) = video.decode(packet) {
                    if !told {
                        eprintln!("movie {name}, picture {i}: {e}");
                        told = true;
                    }
                }
                if send.send(video.rgba()).is_err() {
                    break;
                }
            }
        });
        Ok(Movie {
            header,
            pictures,
            sound,
            first: None,
            shown: 0,
            done: false,
        })
    }

    /// The whole sound track, once decoded (asked for once; `None` while
    /// it is still decoding, and after it was given).
    pub fn sound(&mut self) -> Option<Sound> {
        let r = self.sound.as_ref()?;
        match r.try_recv() {
            Ok(s) => {
                self.sound = None;
                Some(s)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.sound = None;
                None
            }
        }
    }

    /// Whether the sound is still decoding.
    pub fn sound_pending(&self) -> bool {
        self.sound.is_some()
    }

    /// Whether the first picture is here (or none will come). The clock
    /// waits for it: a slow start must not eat a short movie.
    pub fn ready(&mut self) -> bool {
        if self.first.is_none() && self.shown == 0 && !self.done {
            match self.pictures.try_recv() {
                Ok(rgba) => self.first = Some(rgba),
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => self.done = true,
            }
        }
        true
    }

    /// The picture to show `seconds` after the start, if a new one is
    /// due: frames that are late are dropped.
    pub fn picture(&mut self, seconds: f64) -> Option<crate::Image> {
        let due = frame_at(seconds, self.header.fps()).min(self.header.frames.saturating_sub(1));
        let mut latest = None;
        while self.shown <= due && !self.done {
            let next = match self.first.take() {
                Some(p) => Ok(p),
                None => self.pictures.try_recv(),
            };
            match next {
                Ok(rgba) => {
                    self.shown += 1;
                    latest = Some(rgba);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.done = true,
            }
        }
        if seconds >= self.header.seconds() {
            self.done = true;
        }
        latest.map(|rgba| crate::Image {
            words: 0,
            lift: 0,
            width: self.header.width,
            height: self.header.height,
            rgba,
        })
    }

    /// Whether the movie has played to its end.
    pub fn finished(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ending_follows_the_win() {
        use moo3_sim::victory::kind;
        assert_eq!(ending(kind::CONQUEST, true), "spaceending.bik");
        assert_eq!(ending(kind::ANTARAN, true), "fifth_x_win.bik");
        assert_eq!(ending(kind::DIPLOMATIC, true), "Senatewin.bik");
        assert_eq!(ending(kind::DIPLOMATIC, false), "defeat.bik");
        assert_eq!(ending(9, true), "defeat.bik");
    }

    #[test]
    fn frames_follow_the_clock() {
        assert_eq!(frame_at(0.0, 30.0), 0);
        assert_eq!(frame_at(-1.0, 30.0), 0);
        assert_eq!(frame_at(1.0, 30.0), 30);
        assert_eq!(frame_at(0.99, 30.0), 29);
    }

    #[test]
    fn a_wide_movie_is_letterboxed() {
        let (at, size) = fit(800, 450, [1600.0, 1200.0]);
        assert_eq!(size, [1600.0, 900.0]);
        assert_eq!(at, [0.0, 150.0]);
        let (at, size) = fit(800, 600, [1600.0, 900.0]);
        assert_eq!(size, [1200.0, 900.0]);
        assert_eq!(at, [200.0, 0.0]);
    }

    /// The endings have their text in the picture, so none of it may be off
    /// the window: every movie's size, in windows of many shapes.
    #[test]
    fn a_movie_is_whole_in_any_window() {
        let windows = [
            [640.0, 480.0],
            [800.0, 600.0],
            [1024.0, 768.0],
            [1280.0, 720.0],
            [1280.0, 800.0],
            [1920.0, 1080.0],
            [3440.0, 1440.0],
            [600.0, 1000.0],
        ];
        for (w, h) in [(800, 450), (800, 600), (640, 480)] {
            for screen in windows {
                let (at, size) = fit(w, h, screen);
                for i in 0..2 {
                    assert!(at[i] >= -0.01, "{w}x{h} in {screen:?}: {at:?}");
                    assert!(
                        at[i] + size[i] <= screen[i] + 0.01,
                        "{w}x{h} in {screen:?}: {at:?} {size:?}"
                    );
                }
                let shape = size[0] * h as f32 / (size[1] * w as f32);
                assert!((shape - 1.0).abs() < 0.001, "{w}x{h} in {screen:?}");
            }
        }
        // The window the game opens with: the full width is used.
        let (at, size) = fit(800, 450, [1280.0, 800.0]);
        assert_eq!((at, size), ([0.0, 40.0], [1280.0, 720.0]));
    }

    #[test]
    fn a_small_logo_keeps_its_border() {
        let (at, size) = fit(640, 480, [1600.0, 1200.0]);
        assert_eq!(size, [1280.0, 960.0]);
        assert_eq!(at, [160.0, 120.0]);
    }

    #[test]
    fn the_opening_plays_in_turn() {
        let mut queue = VecDeque::from(OPENING);
        for name in OPENING {
            assert_eq!(next_of(&mut queue, Some), Some(name));
        }
        assert_eq!(next_of(&mut queue, Some), None);
    }

    #[test]
    fn a_missing_movie_is_passed_over() {
        let open = |name| (name != OPENING[1]).then_some(name);
        let mut queue = VecDeque::from(OPENING);
        assert_eq!(next_of(&mut queue, open), Some(OPENING[0]));
        assert_eq!(next_of(&mut queue, open), Some(OPENING[2]));
        assert_eq!(next_of(&mut queue, open), None);
        let mut queue = VecDeque::from(OPENING);
        assert_eq!(next_of(&mut queue, |_| None::<()>), None);
        assert!(queue.is_empty());
    }

    #[test]
    fn escape_and_space_skip() {
        assert!(skips(&Key::Named(NamedKey::Escape)));
        assert!(skips(&Key::Named(NamedKey::Space)));
        assert!(skips(&Key::Character(" ".into())));
        assert!(!skips(&Key::Named(NamedKey::Enter)));
        assert!(!skips(&Key::Character("a".into())));
    }

    /// Real install: a short movie plays its pictures and its sound.
    #[test]
    fn real_movie_plays() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let file = install.unwrap().movies_dir().join("first_x_.bik");
        let mut m = Movie::open(&file).unwrap();
        let end = m.header.seconds() + 1.0;
        let opened = std::time::Instant::now();
        while !m.ready() {
            assert!(opened.elapsed().as_secs() < 60, "no picture");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let start = std::time::Instant::now();
        let mut pictures = 0;
        while !m.finished() && start.elapsed().as_secs() < 60 {
            let t = start.elapsed().as_secs_f64().min(end);
            if let Some(p) = m.picture(t) {
                assert_eq!(p.rgba.len(), (p.width * p.height * 4) as usize);
                pictures += 1;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(m.finished());
        assert!(pictures > 0);
        let start = std::time::Instant::now();
        let sound = loop {
            if let Some(s) = m.sound() {
                break s;
            }
            assert!(m.sound_pending() && start.elapsed().as_secs() < 30);
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert!(sound.samples.len() > sound.rate as usize);
    }
}
