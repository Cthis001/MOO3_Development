//! Finding data files inside a player's install of the original game.

use std::path::{Path, PathBuf};

use crate::error::{DataError, Result};
use crate::rules::RuleSet;
use crate::ships::ShipDesigns;
use crate::strings::Strings;

/// Environment variable naming the install folder. Tools and the real-data
/// tests read it; nothing requires it.
pub const INSTALL_DIR_ENV: &str = "MOO3_INSTALL_DIR";

/// The only data set the shipped game has.
pub const DEFAULT_DATA_SET: &str = "Classic_01";

/// A located install of the original game. Opening one only checks that the
/// folder looks right; files are read on demand and never written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    root: PathBuf,
    data_set: String,
}

impl Install {
    /// Use the install at `root`, e.g. `C:\GOG Games\Master of Orion 3`.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let install = Self {
            root: root.into(),
            data_set: DEFAULT_DATA_SET.to_owned(),
        };
        let data = install.data_set_dir();
        if !data.is_dir() {
            return Err(DataError::io(
                &data,
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "not a Master of Orion 3 install (data set folder missing)",
                ),
            ));
        }
        Ok(install)
    }

    /// The install named by `MOO3_INSTALL_DIR`, or `None` if it is unset or
    /// empty.
    pub fn from_env() -> Option<Result<Self>> {
        let dir = std::env::var_os(INSTALL_DIR_ENV).filter(|v| !v.is_empty())?;
        Some(Self::open(PathBuf::from(dir)))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn data_set(&self) -> &str {
        &self.data_set
    }

    /// `GameDataSets/<set>`.
    pub fn data_set_dir(&self) -> PathBuf {
        resolve(&self.root, &["GameDataSets", &self.data_set])
    }

    /// A path under `GameDataSets/<set>/`, matched case-insensitively per
    /// component, so a copy of the install on a case-sensitive file system
    /// still works.
    pub fn path(&self, parts: &[&str]) -> PathBuf {
        resolve(&self.data_set_dir(), parts)
    }

    /// `GameData/Common/Spreadsheets.mob`.
    pub fn spreadsheets_mob(&self) -> PathBuf {
        self.path(&["GameData", "Common", "Spreadsheets.mob"])
    }

    /// Load every rule table.
    pub fn rules(&self) -> Result<RuleSet> {
        RuleSet::from_mob_file(self.spreadsheets_mob())
    }

    /// `GameData/Common/Music`: one folder of AIFF tracks per race family.
    pub fn music_dir(&self) -> PathBuf {
        self.path(&["GameData", "Common", "Music"])
    }

    /// `GameData/Common/DataTags.mob`, the screen layouts.
    pub fn layouts_mob(&self) -> PathBuf {
        self.path(&["GameData", "Common", "DataTags.mob"])
    }

    /// `GameData/Common/Ships.mob`, the premade ship designs.
    pub fn ships_mob(&self) -> PathBuf {
        self.path(&["GameData", "Common", "Ships.mob"])
    }

    /// Load every premade ship design.
    pub fn ship_designs(&self) -> Result<ShipDesigns> {
        ShipDesigns::from_mob_file(self.ships_mob())
    }

    /// `GameData/<language>/wStrings.mob`. The GOG release only has
    /// `English`.
    pub fn strings_mob(&self, language: &str) -> PathBuf {
        self.path(&["GameData", language, "wStrings.mob"])
    }

    /// `GameAssets/Common/Graphics.mob`: the PNG pictures.
    pub fn graphics_mob(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "Graphics.mob"])
    }

    /// `GameAssets/Common/Fonts.mob`: the fonts and `fonts.txt`.
    pub fn fonts_mob(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "Fonts.mob"])
    }

    /// `GameAssets/Common/Sound.mob`: sound effects (AIFF).
    pub fn sound_mob(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "Sound.mob"])
    }

    /// `GameAssets/<language>/<language>Sound.mob`: voices (AIFF).
    pub fn voice_mob(&self, language: &str) -> PathBuf {
        self.path(&["GameAssets", language, &format!("{language}Sound.mob")])
    }

    /// `GameAssets/Common/Objects.mob`: 3D models (`.vsx`).
    pub fn objects_mob(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "Objects.mob"])
    }

    /// `GameAssets/Common/Movies.mob`: Bink video.
    pub fn movies_mob(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "Movies.mob"])
    }

    /// `GameAssets/Common/FSMovies`: the full-screen Bink movies (intro,
    /// endings, Senate), as loose files.
    pub fn movies_dir(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "FSMovies"])
    }

    /// `GameAssets/Common/Cursors`: the mouse cursors, as loose files.
    pub fn cursors(&self) -> PathBuf {
        self.path(&["GameAssets", "Common", "Cursors"])
    }

    /// `GameData/Common/MiscText.mob`: name lists and other text.
    pub fn misc_text_mob(&self) -> PathBuf {
        self.path(&["GameData", "Common", "MiscText.mob"])
    }

    /// `wsLeaderNames.txt`, the lists leader names are made from.
    pub fn leader_names(&self) -> Result<crate::strings::StringTable> {
        let mut mob = crate::MobArchive::open(self.misc_text_mob())?;
        let bytes = mob.read("MiscText/wsLeaderNames.txt")?;
        crate::strings::StringTable::parse("wsLeaderNames.txt", &bytes)
    }

    /// `credits.txt`, the pages of the CREDITS screen (the Windows
    /// version's; `mcredits.txt` is the Mac version's).
    pub fn credits(&self) -> Result<String> {
        let mut mob = crate::MobArchive::open(self.misc_text_mob())?;
        let bytes = mob.read("MiscText/credits.txt")?;
        crate::strings::decode_utf16("credits.txt", &bytes)
    }

    /// Load every display string of a language.
    pub fn strings(&self, language: &str) -> Result<Strings> {
        Strings::from_mob_file(self.strings_mob(language))
    }
}

/// Join `parts` onto `base`; where a part does not exist with that exact
/// spelling, use a directory entry that matches ignoring ASCII case.
fn resolve(base: &Path, parts: &[&str]) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in parts {
        let exact = path.join(part);
        if exact.exists() {
            path = exact;
            continue;
        }
        let found = std::fs::read_dir(&path).ok().and_then(|entries| {
            let mut names: Vec<_> = entries
                .filter_map(|e| e.ok().map(|e| e.file_name()))
                .filter(|n| n.to_string_lossy().eq_ignore_ascii_case(part))
                .collect();
            names.sort();
            names.into_iter().next()
        });
        path = match found {
            Some(name) => path.join(name),
            None => exact,
        };
    }
    path
}
