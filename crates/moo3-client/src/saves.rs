//! Saved games on disk, and the original's SAVE GAME and LOAD GAME panels
//! (plan 7.1, `LoadSave.dat`).
//!
//! A save is a [`moo3_net::SaveGame`]: the start of the game and every
//! turn's orders, with the state hash after each turn. Loading plays the
//! turns again, which rebuilds the exact state and stops at the first turn
//! that comes out different (another build or other rules). The files go
//! in one folder, named after the save, with [`EXTENSION`].
//!
//! Each turn is saved by itself too, in [`AUTO_DIR`] in that folder
//! ([`autosave`]), and LOAD GAME lists those after the player's own.
//!
//! LOAD GAME also lists the original game's own saves (`.gam`, plan 7.5)
//! from its install, after the port's: loading one goes on from it.
//!
//! The empire screen's development plans load and save through the same
//! panel over their own layouts, as the original's do (`0x44a480` and
//! `0x44a620` open both): [`Panel::plans`].

use crate::main_screen::{ScreenContent, Table};
use crate::screen::View;
use crate::setup::{Key, TextField};
use moo3_net::SaveGame;
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "moo3save";
/// The panels, and the questions they ask before overwriting or deleting.
pub const SAVE_PANEL: &str = "LoadSave_SaveGame_Panel";
pub const LOAD_PANEL: &str = "LoadSave_LoadGame_Panel";
pub const OVERWRITE_PANEL: &str = "LoadSave_OverwriteSave";
pub const DELETE_PANEL: &str = "LoadSave_DeleteSaveGame";
/// The development plans' panels, and their files' ending.
pub const SAVE_PLANS_PANEL: &str = "Empire_SaveDevPlan_Panel";
pub const LOAD_PLANS_PANEL: &str = "Empire_LoadDevPlan_Panel";
pub const PLANS_EXTENSION: &str = "dat";
/// The panels' parts.
pub const LIST: &str = "GListRct";
pub const NAME_BOX: &str = "SavNameR";
pub const NAME_TEXT: &str = "SavNameR/@3,4";
pub const HEADER: &str = "Header";
pub const CONFIRM: &str = "CnfrmBtR";
pub const CANCEL: &str = "CncelBtR";
pub const DELETE: &str = "DelFileR";
pub const DELETE_PLANS: &str = "DelSaveR";
/// The most characters in a save's name.
pub const NAME_MAX: usize = 40;

/// The folder saves go in: `MOO3_SAVE_DIR` if set, else `MOO3/Saves` in
/// the user's application data (`%APPDATA%` on Windows,
/// `$XDG_DATA_HOME` or `~/.local/share` elsewhere).
pub fn dir() -> PathBuf {
    match std::env::var_os("MOO3_SAVE_DIR") {
        Some(d) => PathBuf::from(d),
        None => app_dir().join("Saves"),
    }
}

/// The folder development plans go in (the original's `DevPlans`).
pub fn plans_dir() -> PathBuf {
    app_dir().join("DevPlans")
}

/// The port's folder in the user's application data, which holds the
/// saves and the settings.
pub fn app_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("MOO3")
}

/// A save's file: its name with the characters file names cannot hold
/// changed to `_`.
pub fn path_for(dir: &Path, name: &str) -> PathBuf {
    file_for(dir, name, EXTENSION)
}

fn file_for(dir: &Path, name: &str, extension: &str) -> PathBuf {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let clean = clean.trim_matches('.');
    let clean = if clean.is_empty() {
        "Saved game"
    } else {
        clean
    };
    dir.join(format!("{clean}.{extension}"))
}

/// Writes a save, through a temporary file so a failed write leaves the
/// old one whole.
pub fn write(path: &Path, save: &SaveGame) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
    std::fs::write(&tmp, save.encode()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn read(path: &Path) -> Result<SaveGame, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    SaveGame::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The autosaves' folder in the saves folder, and what LOAD GAME puts
/// before their names (the original's network load reads its autosaves by
/// `AutoSaveHistory:` too, `0x4a97b0`).
pub const AUTO_DIR: &str = "AutoSaveHistory";
/// What the autosaves' folder keeps besides them: the last turn saved, how
/// many turns apart they are, and how many are kept.
const HISTORY: &str = "history.dat";
/// What a new [`HISTORY`] says (`0x4b0140`): every turn, the last five.
const NEW_HISTORY: [i64; 3] = [0, 1, 5];

/// The turn an autosave is of, from its file's name.
fn auto_turn(path: &Path) -> Option<i64> {
    path.extension().filter(|x| *x == EXTENSION)?;
    let digits = path.file_stem()?.to_str()?.strip_prefix("AutoSave_")?;
    let all = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    all.then(|| digits.parse().ok()).flatten()
}

/// Saves `turn` (counted from 1) of the game by itself, as the original
/// does when a game is made and as each turn ends (`0x4b1390`): to
/// `AutoSaveHistory/AutoSave_<turn>` in the saves folder `dir`, when its
/// `history.dat` says so (`0x4b0410`: a file with fewer than three numbers
/// or an interval of 0 turns it off). Then those of later turns, another
/// game's or this one's before it was loaded, and those too old to keep
/// are deleted (`0x4b1190`). Returns whether it saved.
pub fn autosave(dir: &Path, turn: u32, save: &SaveGame) -> Result<bool, String> {
    let folder = dir.join(AUTO_DIR);
    let history = folder.join(HISTORY);
    let numbers = |[last, every, keep]: [i64; 3]| format!("{last}, {every}, {keep}");
    let failed = |e: std::io::Error| format!("{}: {e}", history.display());
    let [_, every, keep] = if history.exists() {
        let text = std::fs::read_to_string(&history).map_err(failed)?;
        let read: Vec<i64> = text
            .split(',')
            .map_while(|n| n.trim().parse().ok())
            .collect();
        match read[..] {
            [last, every, keep, ..] => [last, every, keep],
            _ => return Ok(false),
        }
    } else {
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        std::fs::write(&history, numbers(NEW_HISTORY)).map_err(failed)?;
        NEW_HISTORY
    };
    let last = i64::from(turn);
    if every == 0 || last % every != 0 {
        return Ok(false);
    }
    write(
        &folder.join(format!("AutoSave_{turn:05}.{EXTENSION}")),
        save,
    )?;
    // Through a temporary file: one cut short would turn autosaves off.
    let tmp = history.with_extension("dat.tmp");
    std::fs::write(&tmp, numbers([last, every, keep])).map_err(failed)?;
    std::fs::rename(&tmp, &history).map_err(failed)?;
    let oldest = last.saturating_sub(every.saturating_mul(keep));
    let files = std::fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    for path in files.flatten().map(|e| e.path()) {
        if auto_turn(&path).is_some_and(|n| n > last || n <= oldest) {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(true)
}

/// The autosaves in the saves folder `dir`, newest first, each named with
/// its folder.
pub fn list_autosaves(dir: &Path) -> Vec<Saved> {
    let mut found = list(&dir.join(AUTO_DIR));
    for s in &mut found {
        s.name = format!("{AUTO_DIR}:{}", s.name);
    }
    found
}

/// The file of the port's own save the lists call `name`: one of the
/// player's in `dir`, or an autosave ([`list_autosaves`]).
pub fn path_of(dir: &Path, name: &str) -> PathBuf {
    match name
        .strip_prefix(AUTO_DIR)
        .and_then(|n| n.strip_prefix(':'))
    {
        Some(auto) => path_for(&dir.join(AUTO_DIR), auto),
        None => path_for(dir, name),
    }
}

/// A save as the panels list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub path: PathBuf,
    /// Turns played.
    pub turns: u32,
    /// The player's race (its place in the race list), if a person plays.
    pub race: Option<u8>,
    /// One of the original game's saves, which the panel never deletes.
    pub original: bool,
}

/// The player's empire slot in a game's start, if a person plays.
pub fn player_slot(save: &SaveGame) -> Option<u8> {
    save.start.people.first().map(|p| p.1)
}

/// The saves in `dir`, newest first. Files that do not read are left out.
pub fn list(dir: &Path) -> Vec<Saved> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, Saved)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == EXTENSION))
        .filter_map(|path| {
            let save = read(&path).ok()?;
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let when = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            let race = player_slot(&save)
                .and_then(|slot| save.start.empires.get(usize::from(slot).checked_sub(1)?))
                .map(|e| e.race);
            Some((
                when,
                Saved {
                    name,
                    path,
                    turns: save.turns.len() as u32,
                    race,
                    original: false,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().map(|(_, s)| s).collect()
}

/// The original game's saves under `dir` (its `SaveGameFiles`, with the
/// autosaves' folder), newest first, named after their files with the
/// folder they are in. Files that do not read are left out.
pub fn list_originals(dir: &Path) -> Vec<Saved> {
    let mut paths = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for p in entries.flatten().map(|e| e.path()) {
            if p.is_dir() && d == dir {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gam")) {
                paths.push(p);
            }
        }
    }
    let mut found: Vec<(std::time::SystemTime, Saved)> = paths
        .into_iter()
        .filter_map(|path| {
            let data = std::fs::read(&path).ok()?;
            let file = path.display().to_string();
            let save = moo3_data::gam::Save::parse(&file, &data).ok()?;
            let turn = save.small_sections(&file).ok()?.game.turn;
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            let name = match path
                .parent()
                .filter(|p| *p != dir)
                .and_then(|p| p.file_name())
            {
                Some(folder) => format!("{}/{stem}", folder.to_string_lossy()),
                None => stem,
            };
            let when = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((
                when,
                Saved {
                    name,
                    path,
                    // The original counts turns from 1.
                    turns: u32::from(turn.max(1)) - 1,
                    race: None,
                    original: true,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().map(|(_, s)| s).collect()
}

/// The development plan files in `dir`, by name. Files that do not read
/// are left out.
pub fn list_plans(dir: &Path) -> Vec<Saved> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<Saved> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(PLANS_EXTENSION))
        })
        .filter_map(|path| {
            crate::dev_plans::decode(&std::fs::read(&path).ok()?)?;
            Some(Saved {
                name: path.file_stem()?.to_string_lossy().into_owned(),
                path,
                turns: 0,
                race: None,
                original: false,
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Which panel is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Save,
    Load,
}

/// A question over the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Overwrite,
    Delete,
}

/// What a click or key on the panels asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Save(PathBuf),
    Load(PathBuf),
    Delete(PathBuf),
    Close,
}

/// The SAVE GAME or LOAD GAME panel.
#[derive(Debug, Clone)]
pub struct Panel {
    pub mode: Mode,
    /// Whether it lists development plans, not games.
    pub plans: bool,
    pub dir: PathBuf,
    pub saves: Vec<Saved>,
    pub picked: Option<usize>,
    /// The name to save as.
    pub name: TextField,
    pub ask: Option<Ask>,
    /// A line in place of the heading, after something went wrong.
    pub problem: Option<String>,
    /// Where the original game's saves are, listed after the port's when
    /// loading.
    pub originals: Option<PathBuf>,
}

impl Panel {
    pub fn open(mode: Mode, dir: PathBuf, suggested: &str) -> Panel {
        let mut p = Panel {
            mode,
            plans: false,
            dir,
            saves: Vec::new(),
            picked: None,
            name: TextField::with(suggested, NAME_MAX),
            ask: None,
            problem: None,
            originals: None,
        };
        p.refresh();
        if mode == Mode::Load && !p.saves.is_empty() {
            p.pick(0);
        }
        p
    }

    /// The panel over development plans: nothing picked and no name yet.
    pub fn open_plans(mode: Mode, dir: PathBuf) -> Panel {
        Panel {
            mode,
            plans: true,
            saves: list_plans(&dir),
            dir,
            picked: None,
            name: TextField::with("", NAME_MAX),
            ask: None,
            problem: None,
            originals: None,
        }
    }

    /// Lists the original game's saves in `dir` too, when loading.
    pub fn with_originals(mut self, dir: Option<PathBuf>) -> Panel {
        self.originals = dir.filter(|_| self.mode == Mode::Load);
        self.refresh();
        if self.picked.is_none() && !self.saves.is_empty() {
            self.pick(0);
        }
        self
    }

    /// The panel's layout name.
    pub fn layout(&self) -> &'static str {
        match (self.mode, self.plans) {
            (Mode::Save, false) => SAVE_PANEL,
            (Mode::Load, false) => LOAD_PANEL,
            (Mode::Save, true) => SAVE_PLANS_PANEL,
            (Mode::Load, true) => LOAD_PLANS_PANEL,
        }
    }

    /// The question's layout name, while one is up.
    pub fn question(&self) -> Option<&'static str> {
        self.ask.map(|a| match a {
            Ask::Overwrite => OVERWRITE_PANEL,
            Ask::Delete => DELETE_PANEL,
        })
    }

    pub fn pick(&mut self, row: usize) {
        if let Some(s) = self.saves.get(row) {
            self.picked = Some(row);
            self.name = TextField::with(&s.name, NAME_MAX);
        }
    }

    /// Reads the folder again, after a save or delete.
    pub fn refresh(&mut self) {
        self.saves = if self.plans {
            list_plans(&self.dir)
        } else {
            list(&self.dir)
        };
        // The original's SAVE GAME lists its autosaves too, to be saved
        // over; here a save always goes to the player's own.
        if self.mode == Mode::Load && !self.plans {
            self.saves.extend(list_autosaves(&self.dir));
        }
        if let Some(d) = &self.originals {
            self.saves.extend(list_originals(d));
        }
        self.picked = self.saves.iter().position(|s| s.name == self.name.text);
    }

    fn target(&self) -> PathBuf {
        let extension = if self.plans {
            PLANS_EXTENSION
        } else {
            EXTENSION
        };
        file_for(&self.dir, &self.name.text, extension)
    }

    /// A click on the panel's part `name` (or a question's).
    pub fn click(&mut self, name: &str) -> Option<Act> {
        if let Some(ask) = self.ask {
            return match name {
                CONFIRM => {
                    self.ask = None;
                    match ask {
                        Ask::Overwrite => Some(Act::Save(self.target())),
                        Ask::Delete => {
                            let s = self.saves.get(self.picked?)?;
                            Some(Act::Delete(s.path.clone()))
                        }
                    }
                }
                CANCEL => {
                    self.ask = None;
                    None
                }
                _ => None,
            };
        }
        match name {
            CANCEL => Some(Act::Close),
            CONFIRM => self.confirm(),
            DELETE | DELETE_PLANS
                if self
                    .picked
                    .and_then(|i| self.saves.get(i))
                    .is_some_and(|s| !s.original) =>
            {
                self.ask = Some(Ask::Delete);
                None
            }
            _ => None,
        }
    }

    /// SAVE or LOAD: saving over a save asks first.
    fn confirm(&mut self) -> Option<Act> {
        match self.mode {
            Mode::Load => {
                let s = self.saves.get(self.picked?)?;
                Some(Act::Load(s.path.clone()))
            }
            Mode::Save => {
                if self.name.text.trim().is_empty() {
                    return None;
                }
                let path = self.target();
                if path.exists() {
                    self.ask = Some(Ask::Overwrite);
                    None
                } else {
                    Some(Act::Save(path))
                }
            }
        }
    }

    /// A key: typing goes into the name, Enter confirms, Escape cancels
    /// (the question, then the panel).
    pub fn key(&mut self, key: Option<&Key>) -> Option<Act> {
        match key {
            None if self.ask.is_some() => {
                self.ask = None;
                None
            }
            None => Some(Act::Close),
            Some(Key::Enter) if self.ask.is_some() => self.click(CONFIRM),
            Some(Key::Enter) => self.confirm(),
            Some(k) if self.mode == Mode::Save && self.ask.is_none() => {
                self.name.key(k);
                self.picked = self.saves.iter().position(|s| s.name == self.name.text);
                None
            }
            Some(_) => None,
        }
    }

    /// What the panel shows. `race` names a race by its place in the
    /// race list.
    pub fn content(&self, race: &dyn Fn(u8) -> String) -> ScreenContent {
        let mut view = View::default();
        if let Some(p) = &self.problem {
            view.texts.insert(HEADER.into(), p.clone());
        }
        if self.mode == Mode::Save {
            view.texts
                .insert(NAME_TEXT.into(), self.name.shown(self.ask.is_none()));
        }
        let rows = self
            .saves
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mark = if Some(i) == self.picked { "> " } else { "" };
                let name = format!("{mark}{}", s.name);
                if self.plans {
                    return vec![name];
                }
                vec![
                    name,
                    // Counted from 1, as the original's list does.
                    (s.turns + 1).to_string(),
                    s.race.map(race).unwrap_or_default(),
                ]
            })
            .collect();
        ScreenContent {
            view,
            tables: vec![Table {
                gap: 0,
                rect: LIST,
                // NAME, TURN and RACE start at 13, 376 and 463 of 587.
                columns: if self.plans {
                    vec![8]
                } else {
                    vec![8, 627, 776]
                },
                headings: Vec::new(),
                rows,
                clicks: Vec::new(),
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_net::{Settings, StartGame};
    use moo3_sim::{Controller, EmpireSetup, StartPreference};

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("moo3-saves-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn save(turns: usize) -> SaveGame {
        let start = StartGame {
            settings: Settings {
                galaxy: String::new(),
                lanes: None,
                stars: Some(12),
                difficulty: 2,
                events: moo3_net::Settings::EVENTS,
                victories: moo3_net::Settings::VICTORIES,
                combat_timer: moo3_net::Settings::COMBAT_TIMER,
                specials: moo3_net::Settings::SPECIALS,
                turn_timer: moo3_net::Settings::TURN_TIMER,
                combats: moo3_net::Settings::COMBATS,
            },
            seed: 3,
            empires: (0..2)
                .map(|i| EmpireSetup {
                    name: format!("E{i}"),
                    controller: Controller::Ai,
                    start: StartPreference::Either,
                    race: 4 + i,
                    banner: Default::default(),
                    picks: None,
                })
                .collect(),
            people: vec![(0, 2, "me".into())],
        };
        let mut s = SaveGame::new([0; 32], [0; 32], start);
        for t in 0..turns {
            s.record(&[], t as u64);
        }
        s
    }

    #[test]
    fn the_originals_saves_are_never_deleted() {
        let d = scratch("originals");
        let mut p = Panel::open(Mode::Load, d.clone(), "");
        p.saves.push(Saved {
            name: "Turn 0010".into(),
            path: d.join("Turn 0010.gam"),
            turns: 9,
            race: None,
            original: true,
        });
        p.pick(0);
        assert_eq!(p.click(DELETE), None);
        assert_eq!(p.ask, None);
        assert_eq!(p.click(CONFIRM), Some(Act::Load(d.join("Turn 0010.gam"))));
        // A folder with no saves of the original's lists none.
        let p = Panel::open(Mode::Load, d.clone(), "").with_originals(Some(d.clone()));
        assert!(p.saves.is_empty());
    }

    #[test]
    fn names_become_file_names() {
        let d = Path::new("saves");
        assert_eq!(
            path_for(d, " Turn 5: war? "),
            d.join("Turn 5_ war_.moo3save")
        );
        assert_eq!(path_for(d, ".."), d.join("Saved game.moo3save"));
        assert_eq!(path_for(d, "a/b\\c"), d.join("a_b_c.moo3save"));
    }

    #[test]
    fn saves_are_written_read_and_listed() {
        let d = scratch("list");
        write(&path_for(&d, "first"), &save(3)).unwrap();
        write(&path_for(&d, "second"), &save(7)).unwrap();
        std::fs::write(d.join("junk.moo3save"), b"nope").unwrap();
        std::fs::write(d.join("other.txt"), b"nope").unwrap();
        assert_eq!(read(&path_for(&d, "first")).unwrap(), save(3));
        let mut names: Vec<_> = list(&d)
            .into_iter()
            .map(|s| (s.name, s.turns, s.race))
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![("first".into(), 3, Some(5)), ("second".into(), 7, Some(5))]
        );
        assert!(!d.join("first.moo3save.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn development_plans_have_their_own_panels_and_files() {
        let dir = scratch("plans");
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Panel::open_plans(Mode::Save, dir.clone());
        assert_eq!(p.layout(), SAVE_PLANS_PANEL);
        assert_eq!(p.click(CONFIRM), None, "no name yet");
        p.key(Some(&Key::Text("Mines".into())));
        let path = dir.join("Mines.dat");
        assert_eq!(p.click(CONFIRM), Some(Act::Save(path.clone())));
        let mut plans = moo3_sim::classes::Plans::default();
        plans.set(3, 1, Some(moo3_sim::modifiers::Tag::new("PlanMine")));
        crate::dev_plans::write(&path, &plans).unwrap();
        std::fs::write(dir.join("Other.dat"), b"not plans").unwrap();
        // It is there now: asks before writing over it.
        assert_eq!(p.click(CONFIRM), None);
        assert_eq!(p.question(), Some(OVERWRITE_PANEL));
        let mut p = Panel::open_plans(Mode::Load, dir.clone());
        assert_eq!(p.layout(), LOAD_PLANS_PANEL);
        assert_eq!(p.click(CONFIRM), None, "nothing picked");
        assert_eq!(p.content(&|_| String::new()).tables[0].rows, [["Mines"]]);
        p.pick(0);
        assert_eq!(p.click(CONFIRM), Some(Act::Load(path.clone())));
        assert_eq!(p.click(DELETE_PLANS), None);
        assert_eq!(p.click(CONFIRM), Some(Act::Delete(path)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The autosaves' names in `dir`, in order.
    fn autos(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = list_autosaves(dir).into_iter().map(|s| s.name).collect();
        names.sort();
        names
    }

    #[test]
    fn autosaves_keep_the_last_five_turns() {
        let d = scratch("auto");
        for turn in 1..=12 {
            assert_eq!(autosave(&d, turn, &save(turn as usize - 1)), Ok(true));
        }
        let names: Vec<_> = (8..=12)
            .map(|t| format!("AutoSaveHistory:AutoSave_{t:05}"))
            .collect();
        assert_eq!(autos(&d), names);
        let history = d.join(AUTO_DIR).join(HISTORY);
        assert_eq!(std::fs::read_to_string(&history).unwrap(), "12, 1, 5");
        // A turn played again takes the place of its autosave.
        let mut again = save(11);
        again.turns[10].hash = 99;
        assert_eq!(autosave(&d, 12, &again), Ok(true));
        assert_eq!(autos(&d), names);
        assert_eq!(read(&path_of(&d, &names[4])).unwrap(), again);
        // What is not an autosave stays; a new game's first clears the
        // old game's.
        let other = d.join(AUTO_DIR).join("AutoSave_mine.moo3save");
        write(&other, &save(1)).unwrap();
        assert_eq!(autosave(&d, 1, &save(0)), Ok(true));
        assert_eq!(
            autos(&d),
            [
                "AutoSaveHistory:AutoSave_00001",
                "AutoSaveHistory:AutoSave_mine"
            ]
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn history_dat_says_how_often_to_autosave() {
        let d = scratch("history");
        let folder = d.join(AUTO_DIR);
        std::fs::create_dir_all(&folder).unwrap();
        let run = |text: &str, turns: std::ops::RangeInclusive<u32>| {
            std::fs::write(folder.join(HISTORY), text).unwrap();
            for t in turns {
                autosave(&d, t, &save(0)).unwrap();
            }
            let found = autos(&d);
            for p in std::fs::read_dir(&folder).unwrap().flatten() {
                std::fs::remove_file(p.path()).unwrap();
            }
            found
        };
        // Every third turn, the last two.
        assert_eq!(
            run("0, 3, 2", 1..=10),
            [
                "AutoSaveHistory:AutoSave_00006",
                "AutoSaveHistory:AutoSave_00009"
            ]
        );
        assert!(run("0, 0, 5", 1..=3).is_empty());
        assert!(run("0, 1", 1..=3).is_empty());
        assert!(run("off", 1..=3).is_empty());
        // One that cannot be written says so.
        let file = d.join("a file");
        std::fs::write(&file, b"").unwrap();
        assert!(autosave(&file, 1, &save(0)).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn load_game_lists_the_autosaves_after_the_players_own() {
        let d = scratch("autolist");
        write(&path_for(&d, "mine"), &save(1)).unwrap();
        autosave(&d, 3, &save(2)).unwrap();
        let names = |p: &Panel| p.saves.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        let mut p = Panel::open(Mode::Load, d.clone(), "");
        assert_eq!(names(&p), ["mine", "AutoSaveHistory:AutoSave_00003"]);
        p.pick(1);
        let path = d.join(AUTO_DIR).join("AutoSave_00003.moo3save");
        assert_eq!(p.click(CONFIRM), Some(Act::Load(path.clone())));
        assert_eq!(path_of(&d, &p.saves[1].name), path);
        assert_eq!(names(&Panel::open(Mode::Save, d.clone(), "")), ["mine"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn saving_over_a_save_asks_first() {
        let d = scratch("over");
        write(&path_for(&d, "mine"), &save(1)).unwrap();
        let mut p = Panel::open(Mode::Save, d.clone(), "new one");
        assert_eq!(p.click(CONFIRM), Some(Act::Save(path_for(&d, "new one"))));
        p.pick(0);
        assert_eq!(p.name.text, "mine");
        assert_eq!(p.click(CONFIRM), None);
        assert_eq!(p.question(), Some(OVERWRITE_PANEL));
        assert_eq!(p.click(CANCEL), None);
        assert_eq!(p.ask, None);
        assert_eq!(p.key(Some(&Key::Enter)), None);
        assert_eq!(
            p.key(Some(&Key::Enter)),
            Some(Act::Save(path_for(&d, "mine")))
        );
        // Typing a name picks the save it matches.
        p.name = TextField::new(NAME_MAX);
        for c in ["m", "i", "n", "e"] {
            p.key(Some(&Key::Text(c.into())));
        }
        assert_eq!(p.picked, Some(0));
        assert_eq!(p.key(None), Some(Act::Close));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn loading_and_deleting_take_the_picked_save() {
        let d = scratch("load");
        write(&path_for(&d, "only"), &save(2)).unwrap();
        let mut p = Panel::open(Mode::Load, d.clone(), "");
        assert_eq!(p.picked, Some(0));
        // Typing does nothing on the load panel.
        p.key(Some(&Key::Text("x".into())));
        assert_eq!(p.name.text, "only");
        assert_eq!(p.click(CONFIRM), Some(Act::Load(path_for(&d, "only"))));
        assert_eq!(p.click(DELETE), None);
        assert_eq!(p.question(), Some(DELETE_PANEL));
        assert_eq!(p.click(CONFIRM), Some(Act::Delete(path_for(&d, "only"))));
        // Two turns played: the list shows the turn it is on, 3.
        let c = p.content(&|r| format!("race {r}"));
        assert_eq!(c.tables[0].rows, vec![vec!["> only", "3", "race 5"]]);
        let empty = Panel::open(Mode::Load, scratch("none"), "");
        assert_eq!(empty.picked, None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
