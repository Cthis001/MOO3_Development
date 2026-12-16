//! The original's asset archives (plan 6.3): where they are, and readers
//! for the simple formats among them.
//!
//! * `Graphics.mob`: PNG pictures (decoded by the client).
//! * `Fonts.mob`: TrueType and OpenType fonts and `fonts.txt` ([`FontTable`]).
//! * `Sound.mob` and `<language>Sound.mob`: AIFF sound ([`Aiff`]).
//! * `Objects.mob`: 3D models (`.vsx`, read by [`crate::model`]).
//! * `Movies.mob`: Bink video (not decoded).

use crate::error::{DataError, Result};

/// One line of `fonts.txt`'s second part: a code and a font's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontName {
    /// `OS`, `OP` or `OM` (meaning not traced).
    pub code: String,
    pub name: String,
}

/// `Fonts/fonts.txt`: the font files to load, then the names the game
/// asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontTable {
    /// File names under `Fonts/`, in order.
    pub files: Vec<String>,
    pub names: Vec<FontName>,
}

impl FontTable {
    /// The file list runs until the first blank line; after it, each
    /// non-blank line is a code, a tab and a name.
    pub fn parse(text: &str) -> FontTable {
        let mut t = FontTable::default();
        let mut in_files = true;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() {
                if !t.files.is_empty() {
                    in_files = false;
                }
                continue;
            }
            if in_files {
                t.files.push(line.trim().to_owned());
            } else if let Some((code, name)) = line.split_once('\t') {
                t.names.push(FontName {
                    code: code.trim().to_owned(),
                    name: name.trim().to_owned(),
                });
            }
        }
        t
    }
}

/// An AIFF sound: uncompressed big-endian PCM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aiff {
    pub channels: u16,
    /// Samples per second, rounded from the file's 80-bit float.
    pub sample_rate: u32,
    /// Bits per sample as stored (8 or 16 in the original's files).
    pub bits: u16,
    /// Interleaved samples, widened to 16 bits.
    pub samples: Vec<i16>,
}

fn be16(d: &[u8], at: usize) -> Option<u16> {
    d.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
}

fn be32(d: &[u8], at: usize) -> Option<u32> {
    d.get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// An 80-bit IEEE extended float as a whole number (AIFF sample rates).
fn extended(d: &[u8]) -> Option<u32> {
    let exp = i32::from(u16::from_be_bytes([*d.first()?, *d.get(1)?]) & 0x7fff);
    let mut mantissa = 0u64;
    for &b in d.get(2..10)? {
        mantissa = (mantissa << 8) | u64::from(b);
    }
    let shift = 16383 + 63 - exp;
    if !(0..64).contains(&shift) {
        return None;
    }
    // Round to the nearest whole number.
    let whole = if shift == 0 {
        mantissa
    } else {
        (mantissa >> shift) + ((mantissa >> (shift - 1)) & 1)
    };
    u32::try_from(whole).ok()
}

impl Aiff {
    pub fn parse(file: &str, d: &[u8]) -> Result<Aiff> {
        let bad = |offset: usize, message: &str| DataError::Binary {
            file: file.to_owned(),
            offset,
            message: message.to_owned(),
        };
        if d.get(0..4) != Some(b"FORM") || d.get(8..12) != Some(b"AIFF") {
            return Err(bad(0, "not an AIFF file"));
        }
        let mut at = 12;
        let mut format: Option<(u16, u32, u16)> = None;
        let mut data: Option<&[u8]> = None;
        while at + 8 <= d.len() {
            let id = &d[at..at + 4];
            let size = be32(d, at + 4).ok_or_else(|| bad(at, "short chunk"))? as usize;
            let body = d
                .get(at + 8..at + 8 + size)
                .ok_or_else(|| bad(at, "chunk runs past the end"))?;
            match id {
                b"COMM" => {
                    let channels = be16(body, 0).ok_or_else(|| bad(at, "short COMM"))?;
                    let bits = be16(body, 6).ok_or_else(|| bad(at, "short COMM"))?;
                    let rate = body
                        .get(8..18)
                        .and_then(extended)
                        .ok_or_else(|| bad(at, "bad sample rate"))?;
                    format = Some((channels, rate, bits));
                }
                b"SSND" => {
                    let offset = be32(body, 0).ok_or_else(|| bad(at, "short SSND"))? as usize;
                    data = body.get(8 + offset..);
                }
                _ => {}
            }
            at += 8 + size + (size & 1);
        }
        let (channels, sample_rate, bits) = format.ok_or_else(|| bad(0, "no COMM chunk"))?;
        let data = data.unwrap_or(&[]);
        let samples = match bits {
            1..=8 => data.iter().map(|&b| i16::from(b as i8) << 8).collect(),
            9..=16 => data
                .chunks_exact(2)
                .map(|b| i16::from_be_bytes([b[0], b[1]]))
                .collect(),
            _ => return Err(bad(0, "unsupported sample size")),
        };
        Ok(Aiff {
            channels,
            sample_rate,
            bits,
            samples,
        })
    }

    /// Length in sample frames.
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_table() {
        let t = FontTable::parse("A.otf\r\nB.ttf\r\n\r\n\r\nOS\tVerdana\r\nOP\tEuro Bold\r\n");
        assert_eq!(t.files, ["A.otf", "B.ttf"]);
        assert_eq!(
            t.names,
            [
                FontName {
                    code: "OS".into(),
                    name: "Verdana".into()
                },
                FontName {
                    code: "OP".into(),
                    name: "Euro Bold".into()
                }
            ]
        );
    }

    fn aiff(channels: u16, bits: u16, rate: [u8; 10], data: &[u8]) -> Vec<u8> {
        let mut comm = Vec::new();
        comm.extend_from_slice(&channels.to_be_bytes());
        let frames = data.len() as u32 / u32::from(channels) / u32::from(bits / 8);
        comm.extend_from_slice(&frames.to_be_bytes());
        comm.extend_from_slice(&bits.to_be_bytes());
        comm.extend_from_slice(&rate);
        let mut ssnd = vec![0; 8];
        ssnd.extend_from_slice(data);
        let mut body = b"AIFF".to_vec();
        for (id, c) in [(b"COMM", &comm), (b"SSND", &ssnd)] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(c.len() as u32).to_be_bytes());
            body.extend_from_slice(c);
            if c.len() % 2 == 1 {
                body.push(0);
            }
        }
        let mut f = b"FORM".to_vec();
        f.extend_from_slice(&(body.len() as u32).to_be_bytes());
        f.extend_from_slice(&body);
        f
    }

    // 22050 and 44100 as 80-bit floats.
    const R22050: [u8; 10] = [0x40, 0x0d, 0xac, 0x44, 0, 0, 0, 0, 0, 0];
    const R44100: [u8; 10] = [0x40, 0x0e, 0xac, 0x44, 0, 0, 0, 0, 0, 0];

    #[test]
    fn sixteen_bit_mono() {
        let f = aiff(1, 16, R22050, &[0xff, 0xb4, 0x00, 0x1a, 0x7f, 0xff]);
        let a = Aiff::parse("t.aif", &f).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((a.channels, a.sample_rate, a.bits), (1, 22050, 16));
        assert_eq!(a.samples, [-76, 26, 32767]);
        assert_eq!(a.frames(), 3);
    }

    #[test]
    fn eight_bit_stereo() {
        let f = aiff(2, 8, R44100, &[0x80, 0x7f, 0x00, 0x01]);
        let a = Aiff::parse("t.aif", &f).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(a.sample_rate, 44100);
        assert_eq!(a.samples, [-32768, 32512, 0, 256]);
        assert_eq!(a.frames(), 2);
    }

    #[test]
    fn rejects_other_files() {
        assert!(Aiff::parse("t.png", b"\x89PNG\r\n\x1a\n").is_err());
    }
}
