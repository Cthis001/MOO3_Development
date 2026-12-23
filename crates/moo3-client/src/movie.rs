//! The original's full-screen movies (plan 6.7): which one plays when,
//! and playing one through FFmpeg, when the player has it.
//!
//! Bink is a closed format, and its only full decoder outside RAD's own
//! library is FFmpeg's. The rewrite does not carry a decoder: it runs the
//! `ffmpeg` program the player may have (on `PATH`, or named by
//! `MOO3_FFMPEG`) to turn a movie into raw pictures and sound. With no
//! FFmpeg the movies are skipped, as the original skips them when its
//! movie switch is off.

use moo3_data::bink::Header;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};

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

/// Where a `w` x `h` picture goes in a `screen`: as large as fits,
/// centred, its shape kept (black bars on the rest).
pub fn fit(w: u32, h: u32, screen: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let scale = (screen[0] / w).min(screen[1] / h);
    let size = [w * scale, h * scale];
    (
        [(screen[0] - size[0]) / 2.0, (screen[1] - size[1]) / 2.0],
        size,
    )
}

/// The FFmpeg program to use: `MOO3_FFMPEG`, else `ffmpeg` on `PATH`.
pub fn find_ffmpeg() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MOO3_FFMPEG") {
        return Some(PathBuf::from(p));
    }
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// The sound's rate and channels as FFmpeg is asked for them.
pub const SOUND_RATE: u32 = 44_100;
pub const SOUND_CHANNELS: u16 = 2;

/// A movie playing: pictures arrive from one FFmpeg, its sound from
/// another, both on their own threads.
pub struct Movie {
    pub header: Header,
    pictures: Receiver<Vec<u8>>,
    sound: Option<Receiver<Vec<i16>>>,
    children: Vec<Child>,
    /// The first picture, taken by `ready` before the clock starts.
    first: Option<Vec<u8>>,
    /// Frames taken so far.
    shown: u32,
    done: bool,
}

fn run(ffmpeg: &Path, file: &Path, out: &[&str]) -> std::io::Result<Child> {
    let mut c = Command::new(ffmpeg);
    c.args(["-v", "error", "-nostdin", "-i"])
        .arg(file)
        .args(out)
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window for the decoder.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.spawn()
}

impl Movie {
    /// Start decoding `file` with `ffmpeg`.
    pub fn open(ffmpeg: &Path, file: &Path) -> Result<Movie, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let header =
            Header::parse(&file.display().to_string(), &bytes).map_err(|e| e.to_string())?;
        let mut children = Vec::new();
        let mut video = run(ffmpeg, file, &["-an", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .map_err(|e| format!("{}: {e}", ffmpeg.display()))?;
        let frame = header.width as usize * header.height as usize * 4;
        let (send, pictures) = sync_channel(8);
        if let Some(mut out) = video.stdout.take() {
            std::thread::spawn(move || loop {
                let mut buf = vec![0; frame];
                if out.read_exact(&mut buf).is_err() || send.send(buf).is_err() {
                    break;
                }
            });
        }
        children.push(video);
        let rate = SOUND_RATE.to_string();
        let channels = SOUND_CHANNELS.to_string();
        let sound = if header.audio_tracks > 0 {
            let args = ["-vn", "-f", "s16le", "-ac", &channels, "-ar", &rate];
            match run(ffmpeg, file, &args) {
                Ok(mut audio) => {
                    let (send, sound) = sync_channel(1);
                    if let Some(mut out) = audio.stdout.take() {
                        std::thread::spawn(move || {
                            let mut raw = Vec::new();
                            let _ = out.read_to_end(&mut raw);
                            let samples = raw
                                .chunks_exact(2)
                                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                                .collect();
                            let _ = send.send(samples);
                        });
                    }
                    children.push(audio);
                    Some(sound)
                }
                Err(_) => None,
            }
        } else {
            None
        };
        Ok(Movie {
            header,
            pictures,
            sound,
            children,
            first: None,
            shown: 0,
            done: false,
        })
    }

    /// The whole sound track, once decoded (asked for once; `None` while
    /// it is still decoding, and after it was given).
    pub fn sound(&mut self) -> Option<Vec<i16>> {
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
    /// waits for it: a slow start of FFmpeg must not eat a short movie.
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

impl Drop for Movie {
    fn drop(&mut self) {
        for c in &mut self.children {
            let _ = c.kill();
            let _ = c.wait();
        }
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

    /// Real install and FFmpeg: a short movie decodes to its pictures and
    /// its sound.
    #[test]
    fn real_movie_plays_through_ffmpeg() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let Some(ffmpeg) = find_ffmpeg() else {
            eprintln!("skipped: no ffmpeg");
            return;
        };
        let file = install.unwrap().movies_dir().join("first_x_.bik");
        let mut m = Movie::open(&ffmpeg, &file).unwrap();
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
        assert!(sound.len() > SOUND_RATE as usize);
    }
}
