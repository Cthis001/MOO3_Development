//! The original's saved games (`.gam`, plan 7.5). See
//! `docs/reverse-engineering/save-files.md`.
//!
//! A save is a run of sections, each an 8-byte tag, a 4-byte size and
//! that many bytes. Inside, every object is written field by field by its
//! own code, numbers big-endian, strings as a 4-byte length and that many
//! UTF-16 (big-endian) characters. Each section has its reader: the
//! header here, the small ones in [`small`], then [`technology`],
//! [`galaxy`] and [`players`]. Each empire's main figures can also be
//! found by its name (see [`Save::empire`]) without reading the rest.

use crate::error::{DataError, Result};

pub mod galaxy;
pub mod players;
pub mod small;
pub mod technology;

/// One section: its tag as the game names it (`HEADR3SV`) and where its
/// bytes are in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub tag: String,
    pub start: usize,
    pub len: usize,
}

/// A save's sections, in file order.
#[derive(Debug, Clone)]
pub struct Save<'a> {
    pub data: &'a [u8],
    pub sections: Vec<Section>,
}

/// One player in the header (`0x602ce0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderPlayer {
    /// The byte after the record's version byte (1 for every player in
    /// the samples).
    pub kind: u8,
    /// The race's tag, such as `RACE0000` (Humans) or `RACE1001`.
    pub race: String,
    /// The race's name.
    pub race_name: String,
    /// The empire's name, as the players' section has it.
    pub empire: String,
}

/// The header section (`HEADR3SV`, read by `0x4b1860`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The two numbers that open it (1 and 1 in the samples).
    pub version: (i32, i32),
    /// The network game's name (`0x4b15c0` writes it from `0x9d9148+0x28`);
    /// empty in a single-player save.
    pub note: String,
    /// The six settings that follow (`0x602d50` fields `+0x20` to
    /// `+0x30`), copied to globals on load (`0x4b19b0`): `+0x20` to
    /// `0x97a030`, `+0x24` to `0x97a034`, `+0x28` to `0x9c7124`, the byte
    /// `+0x2c` to `0x9c7128`, the byte `+0x2d` to the game's difficulty
    /// (`0x9c7100`, so `settings[4]`) and `+0x30` to `0x97a038`.
    pub settings: [i32; 6],
    /// The ship set or map style, such as `Classic_01`.
    pub style: String,
    /// The language, such as `English`.
    pub language: String,
    pub players: Vec<HeaderPlayer>,
}

/// An empire's main figures, from its political-unit record (`0x60d370`
/// and `0x5f2250`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmpireFigures {
    pub name: String,
    /// Imperial tax revenue (empire `+0x30`).
    pub taxes: i32,
    /// Gross product (`+0x34`).
    pub gross: i32,
    /// The treasury (`+0x9c`).
    pub treasury: i32,
    /// What each of the ten budget items costs this turn (`+0xb8`).
    pub budget_items: [i32; 10],
    /// The ten budget shares, in thousandths (`+0xe0`).
    pub budget_shares: [i32; 10],
    /// The general budgetary policy (`+0x150`).
    pub budget_policy: i32,
}

/// Reads one section's objects in order (the original's readers keep
/// the place in an `int *`).
pub(crate) struct Reader<'a> {
    file: &'a str,
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(file: &'a str, d: &'a [u8]) -> Reader<'a> {
        Reader { file, d, at: 0 }
    }

    /// An error unless every byte was read.
    pub(crate) fn end(&self, what: &str) -> Result<()> {
        if self.at == self.d.len() {
            Ok(())
        } else {
            Err(self.bad(&format!(
                "{what}: {} bytes left unread",
                self.d.len() - self.at
            )))
        }
    }

    /// The next byte, not read.
    pub(crate) fn peek(&self) -> Result<u8> {
        self.d
            .get(self.at)
            .copied()
            .ok_or_else(|| self.bad("ends early"))
    }

    /// A class's version byte (`0xc1` in most), skipped.
    /// Where the reader is.
    pub(crate) fn at(&self) -> usize {
        self.at
    }

    /// The bytes read since `start`.
    pub(crate) fn since(&self, start: usize) -> &'a [u8] {
        self.d.get(start..self.at).unwrap_or(&[])
    }

    pub(crate) fn version(&mut self) -> Result<()> {
        self.u8().map(|_| ())
    }

    pub(crate) fn u16(&mut self) -> Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub(crate) fn i16(&mut self) -> Result<i16> {
        let b = self.bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    pub(crate) fn u64(&mut self) -> Result<u64> {
        let b = self.bytes(8)?;
        let mut a = [0; 8];
        a.copy_from_slice(b);
        Ok(u64::from_be_bytes(a))
    }

    /// A fixed-point number (`0x6f4e00`): 8 bytes, `0x10000` is 1. Kept
    /// as the raw number.
    pub(crate) fn fixed(&mut self) -> Result<i64> {
        self.u64().map(|v| v as i64)
    }

    /// A one-byte string (`0x6e6150`): a 4-byte count, then the bytes.
    pub(crate) fn ascii(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        Ok(self.bytes(n)?.iter().map(|&c| char::from(c)).collect())
    }

    /// `n` things read by `f`.
    pub(crate) fn list<T>(
        &mut self,
        n: usize,
        mut f: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        // A count can be no more than the bytes left: each thing takes one.
        if n > self.d.len() - self.at {
            return Err(self.bad("count runs past the end"));
        }
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(f(self)?);
        }
        Ok(v)
    }

    /// A byte count, then that many things.
    pub(crate) fn list8<T>(&mut self, f: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let n = usize::from(self.u8()?);
        self.list(n, f)
    }

    /// A 4-byte count, then that many things.
    pub(crate) fn list32<T>(&mut self, f: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let n = self.u32()? as usize;
        self.list(n, f)
    }

    /// `N` things read by `f`.
    pub(crate) fn array<T: Default + Copy, const N: usize>(
        &mut self,
        mut f: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<[T; N]> {
        let mut a = [T::default(); N];
        for x in &mut a {
            *x = f(self)?;
        }
        Ok(a)
    }

    pub(crate) fn bad(&self, message: &str) -> DataError {
        DataError::Binary {
            file: self.file.to_owned(),
            offset: self.at,
            message: message.to_owned(),
        }
    }

    pub(crate) fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.d.len());
        let Some(end) = end else {
            return Err(self.bad("ends early"));
        };
        let s = &self.d[self.at..end];
        self.at = end;
        Ok(s)
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }

    pub(crate) fn i32(&mut self) -> Result<i32> {
        let b = self.bytes(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// An 8-byte tag, stored back to front.
    pub(crate) fn tag(&mut self) -> Result<String> {
        let b = self.bytes(8)?;
        Ok(b.iter().rev().map(|&c| char::from(c)).collect())
    }

    /// A string (`0x6e9510`): a 4-byte count of UTF-16 characters, then
    /// the characters, big-endian.
    pub(crate) fn string(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        let b = self.bytes(
            n.checked_mul(2)
                .ok_or_else(|| self.bad("string too long"))?,
        )?;
        let units: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16(&units).map_err(|_| self.bad("bad UTF-16"))
    }
}

/// Encode `s` as the game writes a string.
fn encoded(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut v = (units.len() as u32).to_be_bytes().to_vec();
    for u in units {
        v.extend(u.to_be_bytes());
    }
    v
}

impl<'a> Save<'a> {
    /// Split `data` (the file named `file`, for errors) into its sections.
    pub fn parse(file: &str, data: &'a [u8]) -> Result<Save<'a>> {
        let mut r = Reader {
            file,
            d: data,
            at: 0,
        };
        let mut sections = Vec::new();
        while r.at < data.len() {
            let tag = r.tag()?;
            let len = r.u32()? as usize;
            let start = r.at;
            r.bytes(len)?;
            sections.push(Section { tag, start, len });
        }
        if sections.first().map(|s| s.tag.as_str()) != Some("HEADR3SV") {
            return Err(DataError::Binary {
                file: file.to_owned(),
                offset: 0,
                message: "not a saved game (no HEADR3SV section first)".into(),
            });
        }
        Ok(Save { data, sections })
    }

    /// The bytes of the section tagged `tag`.
    pub fn section(&self, tag: &str) -> Option<&'a [u8]> {
        self.sections
            .iter()
            .find(|s| s.tag == tag)
            .map(|s| &self.data[s.start..s.start + s.len])
    }

    /// The header.
    pub fn header(&self, file: &str) -> Result<Header> {
        let d = self.section("HEADR3SV").unwrap_or_default();
        let mut r = Reader { file, d, at: 0 };
        r.u8()?; // version byte
        let version = (r.i32()?, r.i32()?);
        let note = r.string()?;
        let mut settings = [0; 6];
        for (k, s) in settings.iter_mut().enumerate() {
            *s = if k == 3 || k == 4 {
                i32::from(r.u8()?)
            } else {
                r.i32()?
            };
        }
        let style = r.string()?;
        let language = r.string()?;
        let count = r.u8()?;
        let mut players = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            r.u8()?; // version byte
            let kind = r.u8()?;
            let race = r.tag()?;
            let race_name = r.string()?;
            let empire = r.string()?;
            players.push(HeaderPlayer {
                kind,
                race,
                race_name,
                empire,
            });
        }
        if r.at != d.len() {
            return Err(r.bad("header longer than read"));
        }
        Ok(Header {
            version,
            note,
            settings,
            style,
            language,
            players,
        })
    }

    /// The figures of the empire named `name`. The empire's name follows
    /// its political-unit fields (`0x60d370`: a fixed-point number, five
    /// integers from `+0x30`, another fixed-point number) and comes before
    /// the rest of `0x5f2250`; the first place in the players' section
    /// where the name is so framed is taken.
    pub fn empire(&self, file: &str, name: &str) -> Result<Option<EmpireFigures>> {
        let d = self.section("PLAYERSV").unwrap_or_default();
        let pat = encoded(name);
        let mut from = 0;
        while let Some(k) = find(&d[from..], &pat) {
            let at = from + k;
            from = at + 1;
            if at < 28 {
                continue;
            }
            let mut r = Reader {
                file,
                d,
                at: at - 28,
            };
            let taxes = r.i32()?;
            let gross = r.i32()?;
            r.at = at + pat.len();
            r.bytes(2)?; // +0x80, +0x81
            r.i32()?; // colour (+0x84)
            r.i32()?; // +0x88
            r.u8()?; // +0x8c
            r.i32()?; // +0x90
            r.i32()?; // +0x94
            r.u8()?; // +0x98
            let treasury = r.i32()?;
            r.bytes(24)?; // three fixed-point numbers
            let mut budget_items = [0; 10];
            for v in &mut budget_items {
                *v = r.i32()?;
            }
            let mut budget_shares = [0; 10];
            for v in &mut budget_shares {
                *v = r.i32()?;
            }
            r.bytes(4 * 5 + 4 * 8 + 4 * 5)?; // +0x108 to +0x14c
            let budget_policy = r.i32()?;
            return Ok(Some(EmpireFigures {
                name: name.to_owned(),
                taxes,
                gross,
                treasury,
                budget_items,
                budget_shares,
                budget_policy,
            }));
        }
        Ok(None)
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(s: &str) -> Vec<u8> {
        encoded(s)
    }

    fn section(tag: &str, body: &[u8]) -> Vec<u8> {
        let mut v: Vec<u8> = tag.bytes().rev().collect();
        v.extend((body.len() as u32).to_be_bytes());
        v.extend(body);
        v
    }

    fn sample() -> Vec<u8> {
        let mut h = vec![0xc1];
        h.extend(1i32.to_be_bytes());
        h.extend(1i32.to_be_bytes());
        h.extend(string(""));
        h.extend(600i32.to_be_bytes());
        h.extend((-1i32).to_be_bytes());
        h.extend(20i32.to_be_bytes());
        h.extend([1, 0]);
        h.extend((-1i32).to_be_bytes());
        h.extend(string("Style_01"));
        h.extend(string("English"));
        h.push(1);
        h.extend([0xc1, 1]);
        h.extend(b"0000ECAR");
        h.extend(string("Folk"));
        h.extend(string("Testland"));
        let mut p = vec![0, 0xc1, 0xff];
        p.extend(0x10000i64.to_be_bytes());
        for v in [140i32, 1337, 0, 0, 0] {
            p.extend(v.to_be_bytes());
        }
        p.extend(0i64.to_be_bytes());
        p.extend(string("Testland"));
        p.extend([0, 5]);
        p.extend([0; 4]);
        p.extend(4i32.to_be_bytes());
        p.push(0);
        p.extend(7i32.to_be_bytes());
        p.extend(6i32.to_be_bytes());
        p.push(0);
        p.extend(165i32.to_be_bytes());
        p.extend([0; 24]);
        for k in 0..10i32 {
            p.extend(k.to_be_bytes());
        }
        for k in 0..10i32 {
            p.extend((100 * k).to_be_bytes());
        }
        p.extend([0; 72]);
        p.extend(1i32.to_be_bytes());
        let mut f = section("HEADR3SV", &h);
        f.extend(section("PLAYERSV", &p));
        f
    }

    #[test]
    fn reads_sections_header_and_figures() {
        let d = sample();
        let s = Save::parse("t", &d).unwrap();
        let tags: Vec<_> = s.sections.iter().map(|s| s.tag.as_str()).collect();
        assert_eq!(tags, ["HEADR3SV", "PLAYERSV"]);
        let h = s.header("t").unwrap();
        assert_eq!(h.settings, [600, -1, 20, 1, 0, -1]);
        assert_eq!(h.style, "Style_01");
        assert_eq!(
            h.players,
            [HeaderPlayer {
                kind: 1,
                race: "RACE0000".into(),
                race_name: "Folk".into(),
                empire: "Testland".into(),
            }]
        );
        let e = s.empire("t", "Testland").unwrap().unwrap();
        assert_eq!((e.taxes, e.gross, e.treasury), (140, 1337, 165));
        assert_eq!(e.budget_items[9], 9);
        assert_eq!(e.budget_shares[2], 200);
        assert_eq!(e.budget_policy, 1);
        assert!(s.empire("t", "Elsewhere").unwrap().is_none());
    }

    #[test]
    fn rejects_other_files() {
        assert!(Save::parse("t", &section("PLAYERSV", &[])).is_err());
        assert!(Save::parse("t", b"VS3RDAEH\0\0\0\x09").is_err());
    }
}
