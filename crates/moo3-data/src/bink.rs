//! Bink movies (plan 6.7, 9.54): the original's full-screen movies in
//! `GameAssets/Common/FSMovies`, and the ambassadors' clips and suns in
//! `Movies.mob`. All are revision `i`. [`Movie`] cuts a file into its
//! packets; [`Video`] and [`Audio`] decode them. How the format works is
//! in `docs/reverse-engineering/movies.md`.

mod audio;
mod bits;
mod video;

pub use audio::Audio;
pub use video::Video;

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
    /// Whether each picture has an alpha plane (the suns do).
    pub alpha: bool,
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
            alpha: le32(d, 36) & 0x10_0000 != 0,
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

/// A movie's file, cut into packets.
pub struct Movie {
    pub header: Header,
    /// The first sound track's rate and channels.
    pub sound: Option<(u32, u16)>,
    data: Vec<u8>,
    /// Where each picture's packet starts, and the last one's end.
    starts: Vec<usize>,
}

impl Movie {
    /// Read the movie in the file named `file` (for errors).
    pub fn parse(file: &str, data: Vec<u8>) -> Result<Movie> {
        let header = Header::parse(file, &data)?;
        let bad = |offset: usize, message: &str| DataError::Binary {
            file: file.to_owned(),
            offset,
            message: message.to_owned(),
        };
        if header.revision != b'i' {
            return Err(bad(3, "not a Bink movie of revision i"));
        }
        // The largest the format allows; the original's are 800 across.
        if !(1..=7680).contains(&header.width) || !(1..=4800).contains(&header.height) {
            return Err(bad(20, "a Bink picture's size is out of range"));
        }
        // Each track has a largest size, a rate with its flags, and a
        // number, in three lists; then come the packets' places.
        let tracks = header.audio_tracks as usize;
        let index = tracks
            .checked_mul(12)
            .and_then(|n| n.checked_add(SIZE))
            .ok_or_else(|| bad(40, "too many sound tracks"))?;
        let places = (header.frames as usize)
            .checked_add(1)
            .and_then(|n| n.checked_mul(4))
            .and_then(|n| data.get(index..index.checked_add(n)?))
            .ok_or_else(|| bad(index, "the list of pictures is cut off"))?;
        // The lowest bit marks a picture that stands by itself.
        let starts: Vec<usize> = places
            .chunks_exact(4)
            .map(|p| (le32(p, 0) & !1) as usize)
            .collect();
        if starts.windows(2).any(|w| w[0] > w[1]) || starts.last().is_some_and(|&e| e > data.len())
        {
            return Err(bad(index, "a picture lies outside the file"));
        }
        let mut sound = None;
        if tracks > 0 {
            let track = le32(&data, SIZE + 4 * tracks);
            let (rate, flags) = (track & 0xffff, track >> 16);
            if flags & 0x1000 == 0 {
                return Err(bad(SIZE + 4 * tracks, "an unknown kind of Bink sound"));
            }
            sound = Some((rate, if flags & 0x2000 != 0 { 2 } else { 1 }));
        }
        Ok(Movie {
            header,
            sound,
            data,
            starts,
        })
    }

    /// Picture `i`'s packets: the first track's sound, when some comes
    /// with it, and the picture.
    pub fn packets(&self, i: usize) -> Option<(Option<&[u8]>, &[u8])> {
        let mut rest = self
            .data
            .get(*self.starts.get(i)?..*self.starts.get(i + 1)?)?;
        let mut sound = None;
        for track in 0..self.header.audio_tracks {
            let size = le32(rest.get(..4)?, 0) as usize;
            let packet = rest.get(4..size.checked_add(4)?)?;
            if track == 0 && size > 4 {
                sound = Some(packet);
            }
            rest = &rest[4 + size..];
        }
        Some((sound, rest))
    }

    /// A decoder for the pictures, to be given them in order.
    pub fn video(&self) -> Video {
        Video::new(self.header.width, self.header.height, self.header.alpha)
    }

    /// The whole first sound track, its channels side by side.
    pub fn samples(&self) -> Vec<i16> {
        let mut out = Vec::new();
        if let Some((rate, channels)) = self.sound {
            let mut audio = Audio::new(rate, channels);
            for i in 0..self.header.frames as usize {
                if let Some((Some(packet), _)) = self.packets(i) {
                    audio.decode(packet, &mut out);
                }
            }
        }
        out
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

    #[test]
    fn a_movie_is_cut_into_packets() {
        let mut d = b"BIKi".to_vec();
        for v in [0, 2, 8, 0, 16, 16, 30, 1, 0, 1, 99, 0x3000_ac44, 0] {
            d.extend_from_slice(&u32::to_le_bytes(v));
        }
        // Two pictures: the first with six bytes of sound, the second
        // with none.
        for v in [68 | 1, 80, 88] {
            d.extend_from_slice(&u32::to_le_bytes(v));
        }
        d.extend_from_slice(&[6, 0, 0, 0, 1, 2, 3, 4, 5, 6, 77, 78]);
        d.extend_from_slice(&[0, 0, 0, 0, 79, 80, 81, 82]);
        let m = Movie::parse("x", d.clone()).unwrap();
        assert_eq!(m.sound, Some((44100, 2)));
        assert_eq!(m.packets(0), Some((Some(&d[72..78]), &d[78..80])));
        assert_eq!(m.packets(1), Some((None, &d[84..88])));
        assert_eq!(m.packets(2), None);
        // Cut short, or not the revision the original has.
        assert!(Movie::parse("x", d[..87].to_vec()).is_err());
        assert!(Movie::parse("x", d[..60].to_vec()).is_err());
        d[3] = b'k';
        assert!(Movie::parse("x", d).is_err());
    }

    /// Broken packets give an error or a wrong picture, never a crash.
    #[test]
    fn broken_packets_do_no_harm() {
        let mut rng = 1u64;
        let mut video = Video::new(50, 34, true);
        let mut audio = Audio::new(22050, 2);
        for n in 0..400 {
            let packet: Vec<u8> = (0..n * 3)
                .map(|_| {
                    rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                    (rng >> 56) as u8
                })
                .collect();
            let _ = video.decode(&packet);
            assert_eq!(video.rgba().len(), 50 * 34 * 4);
            audio.decode(&packet, &mut Vec::new());
        }
        assert!(video.decode(&[]).is_err());
    }

    /// A checksum of decoded bytes (FNV-1a).
    fn sum(h: u64, bytes: impl IntoIterator<Item = u8>) -> u64 {
        bytes
            .into_iter()
            .fold(h, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    }

    /// Real install: a short movie with sound, an ambassador and a sun
    /// decode to the pictures FFmpeg gives (the sums are of its output).
    #[test]
    fn real_movies_decode() {
        let Some(install) = crate::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let install = install.unwrap();
        let mut mob = crate::MobArchive::open(install.movies_mob()).unwrap();
        let mut clip = |name: &str| mob.read(name).unwrap();
        let file = std::fs::read(install.movies_dir().join("first_x_.bik")).unwrap();
        let movies = [
            (file, 172_800, 0xc973_eb95_1d63_312d),
            (
                clip("Movies/Diplomacy/POL Grendarl A 06.bik"),
                0,
                0x29dc_8cac_37ce_fb41,
            ),
            (
                clip("Movies/Suns/BlueWhiteSun.bik"),
                0,
                0x6bc9_b361_319c_13de,
            ),
        ];
        for (data, samples, expected) in movies {
            let m = Movie::parse("x", data).unwrap();
            let mut video = m.video();
            let mut h = 0xcbf2_9ce4_8422_2325;
            for i in 0..m.header.frames as usize {
                video.decode(m.packets(i).unwrap().1).unwrap();
                h = sum(h, video.shown());
            }
            assert_eq!(h, expected, "{h:#x}");
            let sound = m.samples();
            assert_eq!(sound.len(), samples);
            assert!(samples == 0 || sound.iter().any(|s| s.unsigned_abs() > 1000));
        }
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
