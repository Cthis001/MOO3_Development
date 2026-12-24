//! The music in `GameData/Common/Music`: AIFF tracks in one folder per race
//! family (plus `UI` and `Credits`), named by mood.
//!
//! A track's file name is its mood (`Buildup`, `Conflict`, `Defeat`,
//! `Diplomatic`, `Victory`, ...), then digits, then `_` and a number. One
//! digit is the family's own number; two digits name one race, as
//! `musicInfo.txt` lists them (`00 = Human`, `61 = Tachidi`, ...).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6cb1d0: Which race's music plays.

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

/// `Music.txt` (spreadsheets), read by the original's `0x4f2120`: how
/// many tracks of each mood each species has, and each race's
/// diplomatic and map tracks.
pub const TABLE_FILE: &str = "Music";

/// What the original plays (`0x4ada50`'s second argument): the four
/// battle moods, a race's diplomatic theme and the map music.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Buildup,
    Conflict,
    Defeat,
    Victory,
    Diplomatic,
    Navigation,
}

/// The table's three parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicTable {
    /// `NumBattleMusicFiles`: each row's base name (`Buildup`, ...) and
    /// its track count by species (column `"3"`).
    pub battle: Vec<(String, Vec<(String, i64)>)>,
    /// `NumDiplomaticMusicFiles`: as above, by species and race (`"31"`).
    pub diplomatic: Vec<(String, Vec<(String, i64)>)>,
    /// `NumNavigationMusicFiles`: the map music's base name by species and
    /// race.
    pub navigation: Vec<(String, String)>,
}

/// The table, from the rule spreadsheets; empty without it.
pub fn table(set: &crate::rules::RuleSet) -> MusicTable {
    let Some(sheet) = set.sheet(TABLE_FILE) else {
        return MusicTable::default();
    };
    // A base name in the first cell, then a count per column.
    let counted = |name: &str| -> Vec<(String, Vec<(String, i64)>)> {
        let Some(t) = sheet.table(name) else {
            return Vec::new();
        };
        t.rows
            .iter()
            .filter_map(|r| {
                let base = r.cells.first()?.clone();
                let counts = t
                    .columns
                    .iter()
                    .zip(&r.cells)
                    .skip(1)
                    .map(|(c, v)| (c.clone(), v.trim().parse().unwrap_or(0)))
                    .collect();
                Some((base, counts))
            })
            .collect()
    };
    let navigation = sheet
        .table("NumNavigationMusicFiles")
        .and_then(|t| {
            let r = t.rows.first()?;
            Some(
                t.columns
                    .iter()
                    .cloned()
                    .zip(r.cells.iter().cloned())
                    .collect(),
            )
        })
        .unwrap_or_default();
    MusicTable {
        battle: counted("NumBattleMusicFiles"),
        diplomatic: counted("NumDiplomaticMusicFiles"),
        navigation,
    }
}

impl MusicTable {
    /// The file the original plays for `mood` and a race (its species
    /// family and race number), as `0x4f25b0` builds it: the base name,
    /// the species (and, for the diplomatic theme, the race), `_`, a track
    /// number from 1 to the count, and `.aif` (the map music has no
    /// number). `pick` chooses the number from the count (the original
    /// draws it from the game's random numbers). `None` when the race has
    /// no such track.
    pub fn track(
        &self,
        mood: Mood,
        species: i64,
        race: i64,
        pick: impl FnOnce(i64) -> i64,
    ) -> Option<String> {
        let (rows, row, key) = match mood {
            Mood::Navigation => {
                let key = format!("{species}{race}");
                let base = self.navigation.iter().find(|(k, _)| *k == key)?;
                return Some(format!("{}.aif", base.1));
            }
            Mood::Diplomatic => (&self.diplomatic, 0, format!("{species}{race}")),
            Mood::Buildup => (&self.battle, 0, species.to_string()),
            Mood::Conflict => (&self.battle, 1, species.to_string()),
            Mood::Defeat => (&self.battle, 2, species.to_string()),
            Mood::Victory => (&self.battle, 3, species.to_string()),
        };
        let (base, counts) = rows.get(row)?;
        let n = counts.iter().find(|(k, _)| *k == key)?.1;
        if n < 1 {
            return None;
        }
        let nth = pick(n).clamp(1, n);
        Some(format!("{base}{key}_{nth}.aif"))
    }
}

/// The file named `name` anywhere under the `Music` folder, its case
/// ignored (the original's names leave the race family's folder out, and
/// one file is spelt in lower case).
pub fn find(tracks: &[Track], name: &str) -> Option<PathBuf> {
    tracks
        .iter()
        .find(|t| {
            t.path
                .file_name()
                .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name))
        })
        .map(|t| t.path.clone())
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
    #[allow(clippy::unwrap_used)]
    fn music_table_names_the_tracks() {
        let text = "TableStart\tNumBattleMusicFiles\n\
            ColumnHeadingsStart\tFileBaseName\t0\t1\t19\nRowHeadingsStart\n\
            x\tCalm\t1\t2\t0\nx\tStorm\t1\t1\t0\nTableEnd\n\
            TableStart\tNumDiplomaticMusicFiles\n\
            ColumnHeadingsStart\tFileBaseName\t00\t11\nRowHeadingsStart\n\
            x\tTalk\t1\t3\nTableEnd\n\
            TableStart\tNumNavigationMusicFiles\n\
            ColumnHeadingsStart\t00\t11\nRowHeadingsStart\n\
            x\tMapTune\tOtherTune\nTableEnd\n";
        let mut set = crate::rules::RuleSet::default();
        set.insert(crate::sheet::Spreadsheet::parse_str(TABLE_FILE, text).unwrap());
        let t = table(&set);
        let first = |_| 1;
        assert_eq!(t.track(Mood::Buildup, 1, 1, first).unwrap(), "Calm1_1.aif");
        assert_eq!(t.track(Mood::Buildup, 1, 1, |n| n).unwrap(), "Calm1_2.aif");
        assert_eq!(
            t.track(Mood::Conflict, 0, 0, first).unwrap(),
            "Storm0_1.aif"
        );
        assert_eq!(
            t.track(Mood::Diplomatic, 1, 1, |_| 3).unwrap(),
            "Talk11_3.aif"
        );
        assert_eq!(
            t.track(Mood::Navigation, 1, 1, first).unwrap(),
            "OtherTune.aif"
        );
        // No tracks for the species, or no such mood row.
        assert_eq!(t.track(Mood::Buildup, 19, 0, first), None);
        assert_eq!(t.track(Mood::Victory, 0, 0, first), None);
        assert_eq!(t.track(Mood::Navigation, 19, 0, first), None);
        assert_eq!(
            table(&crate::rules::RuleSet::default()),
            MusicTable::default()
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
