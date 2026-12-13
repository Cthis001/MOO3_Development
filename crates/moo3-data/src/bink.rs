//! Bink video headers (plan 6.7): the original's full-screen movies in
//! `GameAssets/Common/FSMovies`. Only the header is read here; the
//! pictures and sound are decoded by an outside program, when there is
//! one (see `moo3_client::movie`).

use crate::error::{DataError, Result};

/// What a `.bik` file says about itself in its first 44 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// The letter after `BIK` (`i` in every file the original ships).
    pub revision: u8,
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    /// Frames a second as a fraction.
    pub rate: (u32, u32),
    pub audio_tracks: u32,
}

const SIZE: usize = 44;

fn le32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

impl Header {
    /// Read the header of the file named `file` (for errors).
    pub fn parse(file: &str, d: &[u8]) -> Result<Header> {
        let bad = |offset: usize, message: &str| DataError::Binary {
            file: file.to_owned(),
            offset,
            message: message.to_owned(),
        };
        if d.len() < SIZE {
            return Err(bad(d.len(), "shorter than a Bink header"));
        }
        if &d[..3] != b"BIK" {
            return Err(bad(0, "not a Bink file"));
        }
        let header = Header {
            revision: d[3],
            frames: le32(d, 8),
            width: le32(d, 20),
            height: le32(d, 24),
            rate: (le32(d, 28), le32(d, 32)),
            audio_tracks: le32(d, 40),
        };
        if header.rate.0 == 0 || header.rate.1 == 0 {
            return Err(bad(28, "no frame rate"));
        }
        Ok(header)
    }

    /// Frames a second.
    pub fn fps(&self) -> f64 {
        f64::from(self.rate.0) / f64::from(self.rate.1)
    }

    /// How long the movie runs, in seconds.
    pub fn seconds(&self) -> f64 {
        f64::from(self.frames) / self.fps()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(frames: u32, w: u32, h: u32, rate: (u32, u32)) -> Vec<u8> {
        let mut d = b"BIKi".to_vec();
        for v in [0, frames, frames, 0, w, h, rate.0, rate.1, 0, 1] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d
    }

    #[test]
    fn a_header_gives_size_length_and_rate() {
        let h = Header::parse("x.bik", &header(300, 640, 360, (30000, 1001))).unwrap();
        assert_eq!(
            (h.revision, h.frames, h.width, h.height),
            (b'i', 300, 640, 360)
        );
        assert_eq!(h.audio_tracks, 1);
        assert!((h.fps() - 29.97).abs() < 0.01);
        assert!((h.seconds() - 10.01).abs() < 0.01);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(Header::parse("x", b"BIK").is_err());
        let mut d = header(1, 1, 1, (25, 1));
        d[0] = b'R';
        assert!(Header::parse("x", &d).is_err());
        assert!(Header::parse("x", &header(1, 1, 1, (25, 0))).is_err());
    }

    /// Real install: every movie the original plays is there, with a
    /// header that reads.
    #[test]
    fn real_movies_have_headers() {
        let Some(install) = crate::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let dir = install.unwrap().movies_dir();
        let mut n = 0;
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "bik") {
                let d = std::fs::read(&p).unwrap();
                let h = Header::parse(&p.display().to_string(), &d).unwrap();
                assert!(h.frames > 0 && h.width > 0 && h.height > 0 && h.fps() > 1.0);
                n += 1;
            }
        }
        assert!(n >= 10, "{n} movies");
    }
}
