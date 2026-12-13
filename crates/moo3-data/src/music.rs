//! The music in `GameData/Common/Music`: AIFF tracks in one folder per race
//! family (plus `UI` and `Credits`), named by mood.
//!
//! A track's file name is its mood (`Buildup`, `Conflict`, `Defeat`,
//! `Diplomatic`, `Victory`, ...), then digits, then `_` and a number. One
//! digit is the family's own number; two digits name one race, as
//! `musicInfo.txt` lists them (`00 = Human`, `61 = Tachidi`, ...).

use std::path::{Path, PathBuf};

use crate::error::{DataError, Result};

/// One music file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// The folder: a race family, `UI` or `Credits`.
    pub group: String,
    /// The part of the name before its digits (`Diplomatic`); the whole
    /// name for files without digits.
    pub mood: String,
    /// The race's two-digit code, for race-specific tracks.
    pub race: Option<String>,
    pub path: PathBuf,
}

/// `musicInfo.txt`: race codes and names.
pub fn race_codes(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (code, name) = line.split_once('=')?;
            let code = code.trim();
            let name = name.trim();
            let digits = code.len() == 2 && code.bytes().all(|b| b.is_ascii_digit());
            (digits && !name.is_empty()).then(|| (code.to_owned(), name.to_owned()))
        })
        .collect()
}

/// Splits a track's file stem (`Diplomatic01_1`) into mood and race code.
pub fn parse_name(stem: &str) -> (String, Option<String>) {
    let head = stem.split('_').next().unwrap_or(stem);
    let digits_at = head
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(head.len());
    let (mood, digits) = head.split_at(digits_at);
    let race = (digits.len() == 2).then(|| digits.to_owned());
    (mood.to_owned(), race)
}

/// Every track under `dir` (the `Music` folder), sorted by path.
pub fn tracks(dir: &Path) -> Result<Vec<Track>> {
    let io = |e| DataError::io(dir, e);
    let mut out = Vec::new();
    for group in std::fs::read_dir(dir).map_err(io)? {
        let group = group.map_err(io)?;
        if !group.file_type().map_err(io)?.is_dir() {
            continue;
        }
        let gname = group.file_name().to_string_lossy().into_owned();
        for file in std::fs::read_dir(group.path()).map_err(io)? {
            let path = file.map_err(io)?.path();
            let is_aiff = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("aif") || e.eq_ignore_ascii_case("aiff"));
            let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
                continue;
            };
            if !is_aiff {
                continue;
            }
            let (mood, race) = parse_name(&stem);
            out.push(Track {
                group: gname.clone(),
                mood,
                race,
                path,
            });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// An `.ifl` animation: its frames' file names, in order.
pub fn ifl_frames(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(
            parse_name("Diplomatic01_1"),
            ("Diplomatic".into(), Some("01".into()))
        );
        assert_eq!(parse_name("Buildup0_1"), ("Buildup".into(), None));
        assert_eq!(parse_name("UINavigation"), ("UINavigation".into(), None));
        assert_eq!(
            parse_name("Unified Field Modulation"),
            ("Unified Field Modulation".into(), None)
        );
    }

    #[test]
    fn codes() {
        let t = "00 = Alpha\r\n61 = Beta\r\n\r\nThe above are notes = not codes\r\n";
        assert_eq!(
            race_codes(t),
            [("00".into(), "Alpha".into()), ("61".into(), "Beta".into())]
        );
    }

    #[test]
    fn animation_frames() {
        assert_eq!(
            ifl_frames("a0001.png\r\na0002.png\r\n\r\n"),
            ["a0001.png", "a0002.png"]
        );
    }
}
