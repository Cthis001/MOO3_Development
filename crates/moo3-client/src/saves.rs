//! Saved games on disk, and the original's SAVE GAME and LOAD GAME panels
//! (plan 7.1, `LoadSave.dat`).
//!
//! A save is a [`moo3_net::SaveGame`]: the start of the game and every
//! turn's orders, with the state hash after each turn. Loading plays the
//! turns again, which rebuilds the exact state and stops at the first turn
//! that comes out different (another build or other rules). A long game's
//! save also holds the state before its last turn, so that loading plays that
//! turn alone; it is put in just after ([`store_later`]). The files go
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

use crate::image::{clipped, Placed};
use crate::screen::{place_text, Align, Painter, TextStyle, View};
use crate::scroll_bar::{self as bar, Bar, Fit};
use crate::setup::{Key, TextField};
use moo3_core::EmpireId;
use moo3_net::SaveGame;
use moo3_sim::GameState;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;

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
/// The list's scroll bar thumb.
const LIST_THUMB: &str = "GListShk";
/// A row's layout (`LoadSave_SaveGameEntry`, the plans' `Empire_SavePlanEntry`):
/// 572 by 30, so five whole rows show and most of a sixth. The scroll bar
/// is right of the rows.
const ENTRY: &str = "LoadSave_SaveGameEntry";
const PLAN_ENTRY: &str = "Empire_SavePlanEntry";
const ENTRY_ROOT: &str = "GListTmp";
const ENTRY_PARTS: [&str; 3] = ["NameRect", "TurnRect", "RaceRect"];
const ROW: f32 = 30.0;
const ROW_WIDTH: f32 = 572.0;
/// What lights the picked row.
const PICKED: &str = "c4white_semi";
pub const NAME_BOX: &str = "SavNameR";
pub const NAME_TEXT: &str = "SavNameR/@3,4";
pub const HEADER: &str = "Header";
pub const CONFIRM: &str = "CnfrmBtR";
pub const CANCEL: &str = "CncelBtR";
pub const DELETE: &str = "DelFileR";
pub const DELETE_PLANS: &str = "DelSaveR";
/// The most characters in a save's name (its `SRTXTEDT`).
pub const NAME_MAX: usize = 50;
/// What cannot be typed in it (`0x44a620`): nothing happens.
const REFUSED: &str = ".\\/:*?\"<>|";

/// The name box with `text` in it.
fn name_box(text: &str) -> TextField {
    let mut name = TextField::holding(text, NAME_MAX);
    name.refuses = REFUSED;
    name
}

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

/// Where a picture of the screen taken at `when` goes. The name is the
/// original's (`0x93f853`), which has no folder and so lands beside the
/// game; the port's has one of its own beside the saves.
pub fn picture_path(when: &jiff::Zoned) -> PathBuf {
    let name = when.strftime("%d%b%Y %H_%M_%S.png").to_string();
    app_dir().join("Screenshots").join(name)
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

/// Held while the saves' files change: the window writes them, and the thread
/// of [`store_later`].
static FILES: Mutex<()> = Mutex::new(());

fn files() -> std::sync::MutexGuard<'static, ()> {
    FILES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Writes a save, through a temporary file so a failed write leaves the
/// old one whole.
pub fn write(path: &Path, save: &SaveGame) -> Result<(), String> {
    let _held = files();
    replace(path, save)
}

fn replace(path: &Path, save: &SaveGame) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
    std::fs::write(&tmp, save.encode()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A save just written, to have the state before its last turn put in.
struct Later {
    path: PathBuf,
    save: SaveGame,
    before: GameState,
    /// An autosave. While the turns come faster than their states are
    /// stored, only the newest one gets its own.
    auto: bool,
}

/// The thread that stores states, once there was one to store.
static STORING: Mutex<Option<(Sender<Later>, JoinHandle<()>)>> = Mutex::new(None);

/// Puts `before`, the state before the last turn, into `save`, just written at
/// `path`, on a thread of its own ([`SaveGame::store`]): it takes some tenths of
/// a second late in a game. The save is whole without it and only loads
/// slower, so nothing is said when it fails.
pub fn store_later(path: &Path, save: SaveGame, before: GameState, auto: bool) {
    let mut storing = STORING.lock().unwrap_or_else(|e| e.into_inner());
    if storing.is_none() {
        let (jobs, inbox) = channel::<Later>();
        let run = move || {
            while let Ok(first) = inbox.recv() {
                let mut jobs: Vec<Later> = std::iter::once(first).chain(inbox.try_iter()).collect();
                let newest = jobs.iter().rposition(|j| j.auto);
                let mut at = 0..;
                jobs.retain(|j| at.next() == newest || !j.auto);
                jobs.into_iter().for_each(store_now);
            }
        };
        let thread = std::thread::Builder::new().name("save".into()).spawn(run);
        *storing = thread.ok().map(|t| (jobs, t));
    }
    if let Some((jobs, _)) = &*storing {
        let _ = jobs.send(Later {
            path: path.to_path_buf(),
            save,
            before,
            auto,
        });
    }
}

fn store_now(job: Later) {
    let Later {
        path,
        mut save,
        before,
        ..
    } = job;
    let written = save.encode();
    if !save.store(&before) {
        return;
    }
    let _held = files();
    // Another save may have taken its place, or it is deleted.
    if std::fs::read(&path).is_ok_and(|now| now == written) {
        let _ = replace(&path, &save);
    }
}

/// Waits until every state given to [`store_later`] is in its save.
pub fn finish_storing() {
    let storing = STORING.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((jobs, thread)) = storing {
        drop(jobs);
        let _ = thread.join();
    }
}

pub fn read(path: &Path) -> Result<SaveGame, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    SaveGame::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether `path` is one of the original game's saves.
pub fn is_original(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("gam"))
}

/// What RESUME GAME takes from the save at `path` (`0x4b0ae0`): the network
/// game's name, empty if it was none, and the first empire's, which is a
/// person's whoever saved it. In a 1.3 game that is empty: there the player
/// keeps their own name (original bug 216).
pub fn network_names(path: &Path) -> Result<(String, String), String> {
    if is_original(path) {
        let file = path.display().to_string();
        let data = std::fs::read(path).map_err(|e| format!("{file}: {e}"))?;
        let header = moo3_data::gam::Save::parse(&file, &data).and_then(|s| s.header(&file));
        let header = header.map_err(|e| e.to_string())?;
        let first = header.players.into_iter().next();
        return Ok((header.note, first.map_or_else(String::new, |p| p.empire)));
    }
    let start = read(path)?.start;
    if !start.settings.edition.is_original() {
        return Ok((start.game, String::new()));
    }
    let first = start.people.iter().map(|p| usize::from(p.1)).min();
    let first = first
        .and_then(|slot| slot.checked_sub(1))
        .and_then(|i| start.empires.get(i));
    let name = first.map_or_else(String::new, |e| e.name.clone());
    Ok((start.game, name))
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

/// The autosave of `turn` in the saves folder `dir`.
pub fn auto_path(dir: &Path, turn: u32) -> PathBuf {
    path_for(&dir.join(AUTO_DIR), &format!("AutoSave_{turn:05}"))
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
    write(&auto_path(dir, turn), save)?;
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
        s.auto = true;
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
    /// Turns played, with those before the original's save it began from.
    pub turns: u32,
    /// The player's race, if a person plays.
    pub race: Option<Race>,
    /// One of the original game's saves, which the panel never deletes.
    pub original: bool,
    /// An autosave: the panels list these after the player's own.
    pub auto: bool,
    /// A newer build's file, which this one cannot read: its name is all that
    /// is known.
    pub newer: bool,
}

/// A save's race: its place in the race list, or in the original's saves
/// its name, which their header holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Race {
    Place(u8),
    Named(String),
}

/// The turns played when one of the original's saves (its bytes `data`)
/// was made: the original counts from 1.
fn original_turns(file: &str, data: &[u8]) -> Option<u32> {
    let save = moo3_data::gam::Save::parse(file, data).ok()?;
    Some(u32::from(save.turn(file).ok()?.max(1)) - 1)
}

/// The player's empire slot in a saved game, if a person plays: the one who
/// saved it, or the start's first where the save does not tell.
pub fn player_slot(save: &SaveGame) -> Option<u8> {
    let people = &save.start.people;
    let own = save.saved_by();
    let own = own.and_then(|me| people.iter().find(|p| u32::from(p.1) == me.0));
    own.or(people.first()).map(|p| p.1)
}

/// Where the Master's notes seen in network games are kept, in the saves
/// folder.
const NOTES_DIR: &str = "Notes";

/// The file in `dir` that keeps the Master's notes the player of `me` has seen
/// in the network game `game`. A game is known by its seed, its empires and
/// the original's save it began from, not by its settings: a player's GAME
/// OPTIONS change some.
fn notes_path(dir: &Path, game: &SaveGame, me: EmpireId) -> PathBuf {
    let mut told = game.start.seed.to_le_bytes().to_vec();
    for e in &game.start.empires {
        told.push(e.race);
        told.extend(e.name.as_bytes());
        told.push(0);
    }
    let original = game.original.as_deref().unwrap_or_default();
    let id = moo3_net::data_id([("start", &told[..]), ("original", original)]);
    let name: String = id[..8].iter().map(|b| format!("{b:02x}")).collect();
    dir.join(NOTES_DIR).join(format!("{name}-{}.txt", me.0))
}

/// Keeps the Master's `notes` that the player of `me` has seen in the network
/// game `game`, as they are read: an autosave is from before the notes of its
/// turn, and a player who drops may have saved nothing.
pub fn keep_notes(
    dir: &Path,
    game: &SaveGame,
    me: EmpireId,
    notes: &[(u32, bool)],
) -> std::io::Result<()> {
    let seen: Vec<String> = notes
        .iter()
        .filter(|n| n.1)
        .map(|n| n.0.to_string())
        .collect();
    let path = notes_path(dir, game, me);
    std::fs::create_dir_all(dir.join(NOTES_DIR))?;
    std::fs::write(path, seen.join(" "))
}

/// The Master's notes the player of `me` has seen in the network game `game`:
/// those kept as they were read ([`keep_notes`]) and those of their own saves
/// of it in `dir`. `None` without either: the game sent by its host tells the
/// host's at most.
pub fn notes_seen(dir: &Path, game: &SaveGame, me: EmpireId) -> Option<Vec<(u32, bool)>> {
    let kept = std::fs::read_to_string(notes_path(dir, game, me)).ok();
    let own = |s: &SaveGame| {
        let (a, b) = (&s.start, &game.start);
        (a.seed, &a.empires) == (b.seed, &b.empires)
            && s.original == game.original
            && s.saved_by().is_none_or(|by| by == me)
    };
    let mut found = list(&dir.join(AUTO_DIR));
    found.extend(list(dir));
    let saved = found
        .iter()
        .filter_map(|s| read(&s.path).ok())
        .filter(|s| own(s) && !s.notes.is_empty())
        .map(|s| s.notes);
    let mut all: Option<std::collections::BTreeMap<u32, bool>> = kept.map(|text| {
        let numbers = text.split_whitespace().filter_map(|n| n.parse().ok());
        numbers.map(|n| (n, true)).collect()
    });
    for (number, seen) in saved.flatten() {
        *all.get_or_insert_default().entry(number).or_default() |= seen;
    }
    all.map(|a| a.into_iter().collect())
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
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let when = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            let save = match read(&path) {
                Ok(save) => save,
                // Listed, for LOAD to tell that it needs a newer build.
                Err(why) if why.contains(moo3_net::NEWER) => {
                    let saved = Saved {
                        name,
                        path,
                        turns: 0,
                        race: None,
                        original: false,
                        auto: false,
                        newer: true,
                    };
                    return Some((when, saved));
                }
                Err(_) => return None,
            };
            let race = player_slot(&save)
                .and_then(|slot| save.start.empires.get(usize::from(slot).checked_sub(1)?))
                .map(|e| Race::Place(e.race));
            // A game that began from one of the original's saves goes on
            // from its turn.
            let before = save
                .original
                .as_deref()
                .and_then(|data| original_turns(&name, data))
                .unwrap_or(0);
            Some((
                when,
                Saved {
                    name,
                    path,
                    turns: before + save.turns.len() as u32,
                    race,
                    original: false,
                    auto: false,
                    newer: false,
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
            } else if is_original(&p) {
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
            let turn = save.turn(&file).ok()?;
            // The header lists the player first.
            let race = save.header(&file).ok().and_then(|h| {
                let name = h.players.into_iter().next()?.race_name;
                Some(Race::Named(name.trim().to_owned()))
            });
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            let folder = path
                .parent()
                .filter(|p| *p != dir)
                .and_then(|p| p.file_name());
            let auto = folder.is_some_and(|f| f.eq_ignore_ascii_case(AUTO_DIR));
            let name = match folder {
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
                    race,
                    original: true,
                    auto,
                    newer: false,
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
                auto: false,
                newer: false,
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
    /// How far the list is scrolled.
    bar: Bar,
    /// The name to save as, and whether it was typed in: SAVE greys once
    /// its name is rubbed out.
    pub name: TextField,
    /// Whether the name box has the focus: as the panel opens
    /// (`0x44a620`), until a click anywhere else, and from a click in it.
    /// The cursor stands at the name's end with nothing marked: the call
    /// that is to mark it all sets both ends there (`0x72f850`).
    pub typing: bool,
    typed: bool,
    pub ask: Option<Ask>,
    /// A line in place of the heading, after something went wrong.
    pub problem: Option<String>,
    /// What helps with it, under the list: the heading has room for a few words.
    pub advice: Option<&'static str>,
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
            bar: Bar::default(),
            name: name_box(suggested),
            typing: mode == Mode::Save,
            typed: false,
            ask: None,
            problem: None,
            advice: None,
            originals: None,
        };
        p.refresh();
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
            bar: Bar::default(),
            name: name_box(""),
            typing: mode == Mode::Save,
            typed: false,
            ask: None,
            problem: None,
            advice: None,
            originals: None,
        }
    }

    /// SAVE GAME in 1.3: the suggested name is marked whole, so that typing
    /// replaces it (original bug 200).
    pub fn marked(mut self) -> Panel {
        if self.mode == Mode::Save {
            self.name = self.name.whole();
        }
        self
    }

    /// Lists the original game's saves in `dir` too, when loading.
    pub fn with_originals(mut self, dir: Option<PathBuf>) -> Panel {
        self.originals = dir.filter(|_| self.mode == Mode::Load);
        self.refresh();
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

    /// A click on a row lights it; its name stays out of the name box
    /// (`0x449df0`).
    pub fn pick(&mut self, row: usize) {
        if row < self.saves.len() {
            self.picked = Some(row);
            // It was about the save picked before.
            self.advice = None;
        }
    }

    /// A double click on a row loads it, or puts its name in the name box.
    fn take(&mut self, row: usize) -> Option<Act> {
        self.pick(row);
        if self.mode == Mode::Load {
            return self.confirm();
        }
        self.name = name_box(&self.saves.get(row)?.name);
        None
    }

    /// Reads the folder again, after a save or delete: nothing is picked.
    /// The player's own saves come first, by name, capitals before small
    /// letters (`0x4b1b30`), then the autosaves.
    pub fn refresh(&mut self) {
        self.picked = None;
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
            // Not its LAN games' folder (`0x4b0ba0`).
            let own = |s: &Saved| s.auto || !s.name.contains('/');
            self.saves.extend(list_originals(d).into_iter().filter(own));
        }
        // Without the autosaves' folder, as the original names them.
        for s in &mut self.saves {
            if let Some((_, own)) = s.name.rsplit_once([':', '/']) {
                s.name = own.to_owned();
            }
        }
        self.saves
            .sort_by_cached_key(|s| (s.auto, s.name.clone(), s.original));
    }

    /// A save's name as the list shows it. The port's folder and the
    /// original's can both have one of a name, most often an autosave.
    fn listed(&self, i: usize) -> String {
        let s = &self.saves[i];
        let twin = |o: &Saved| !o.original && o.name.eq_ignore_ascii_case(&s.name);
        if s.original && self.saves.iter().any(twin) {
            format!("{} (original)", s.name)
        } else {
            s.name.clone()
        }
    }

    /// How the rows fit a list box `room` high.
    fn fit(&self, room: f32) -> Fit {
        let tall = self.saves.len() as f32 * ROW;
        // LOAD's panel stands on half a pixel.
        let start = if self.mode == Mode::Load { 0.5 } else { 0.0 };
        Fit {
            start,
            ..Fit::new(room, tall).on_track(room - 29.0)
        }
    }

    /// Scrolls the list by `by` presses of its arrow, in its box `room`
    /// high.
    pub fn scroll(&mut self, by: isize, room: f32) {
        self.bar = self.bar.step(by, self.fit(room));
    }

    /// A click `at` in the list box, `size` big: its bar scrolls it, and a
    /// row is picked, or taken with a double click.
    pub fn list_click(&mut self, at: [f32; 2], size: [f32; 2], double: bool) -> Option<Act> {
        let fit = self.fit(size[1]);
        if at[0] >= ROW_WIDTH {
            self.bar = self.bar.press(at[1], fit);
            return None;
        }
        let row = ((at[1].max(0.0) + self.bar.above(fit)) / ROW) as usize;
        if row < self.saves.len() {
            crate::screen::set_pressed(crate::screen::LIST_PICK);
            if double && self.picked == Some(row) {
                return self.take(row);
            }
            self.pick(row);
        }
        None
    }

    fn target(&self) -> PathBuf {
        let extension = if self.plans {
            PLANS_EXTENSION
        } else {
            EXTENSION
        };
        file_for(&self.dir, &self.name.text, extension)
    }

    /// A click gave the name box the focus, `letters` into the name, or
    /// (`None`) was somewhere else.
    pub fn focus(&mut self, letters: Option<usize>) {
        self.typing = letters.is_some();
        self.name.put_cursor(letters.unwrap_or(self.name.cursor));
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
                CANCEL => self.give_up(),
                _ => None,
            };
        }
        match name {
            CANCEL => Some(Act::Close),
            CONFIRM => self.confirm(),
            DELETE | DELETE_PLANS if self.deletes() => {
                self.ask = Some(Ask::Delete);
                None
            }
            _ => None,
        }
    }

    /// CANCEL or Escape on a question. The one about saving over a save
    /// takes the panel with it (`0x4497d0`); the one about deleting closes
    /// alone (`0x44b3b0`).
    fn give_up(&mut self) -> Option<Act> {
        let ask = self.ask.take();
        (ask == Some(Ask::Overwrite)).then_some(Act::Close)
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

    /// A key: typing goes into the name while its box has the focus, Enter confirms, Escape cancels
    /// (the question, then the panel). LOAD GAME knows only Escape.
    pub fn key(&mut self, key: Option<&Key>) -> Option<Act> {
        match key {
            None if self.ask.is_some() => self.give_up(),
            None => Some(Act::Close),
            Some(_) if self.mode == Mode::Load => None,
            Some(Key::Enter) if self.ask.is_some() => self.click(CONFIRM),
            Some(Key::Enter) => self.confirm(),
            Some(k) if self.typing && self.ask.is_none() => {
                self.name.key(k);
                self.typed = true;
                None
            }
            Some(_) => None,
        }
    }

    /// Whether DELETE works: something is picked, and it is not one of the
    /// original's own saves.
    fn deletes(&self) -> bool {
        let picked = self.picked.and_then(|i| self.saves.get(i));
        picked.is_some_and(|s| !s.original)
    }

    /// Whether the panel's button on the right works.
    fn confirms(&self) -> bool {
        match self.mode {
            Mode::Load => self.picked.is_some(),
            Mode::Save => !self.typed || !self.name.text.trim().is_empty(),
        }
    }

    /// What the panel shows, its list box `room` high, but for the list's
    /// rows ([`Self::rows_drawn`]).
    pub fn content(&self, room: f32) -> View {
        let mut view = View::default();
        if let Some(p) = &self.problem {
            view.texts.insert(HEADER.into(), p.clone());
        }
        if self.mode == Mode::Save {
            view.texts.insert(
                NAME_TEXT.into(),
                self.name.shown(self.typing && self.ask.is_none()),
            );
        }
        let fit = self.fit(room);
        if fit.fits() {
            view.still.push(LIST_THUMB.into());
        } else {
            view.thumbs.insert(LIST_THUMB.into(), self.bar.thumb(fit));
        }
        if !self.deletes() {
            let button = if self.plans { DELETE_PLANS } else { DELETE };
            view.buttons.insert(button.into(), 3);
        }
        if !self.confirms() {
            view.buttons.insert(CONFIRM.into(), 3);
        }
        view
    }

    /// The words of the rows that show in the list box, `room` high, those
    /// cut at its edges too: how far down each starts, its name, turn and
    /// race (`race` names one by its place in the race list), and whether it
    /// is picked.
    #[allow(clippy::type_complexity)]
    pub fn rows(&self, room: f32, race: &dyn Fn(u8) -> String) -> Vec<(f32, [String; 3], bool)> {
        let heights = vec![ROW; self.saves.len()];
        let above = self.bar.above(self.fit(room));
        let words = |i: usize| {
            let s = &self.saves[i];
            if self.plans {
                return [s.name.clone(), String::new(), String::new()];
            }
            let race = match &s.race {
                Some(Race::Place(r)) => race(*r),
                Some(Race::Named(name)) => name.clone(),
                None => String::new(),
            };
            // Counted from 1, as the original's list does.
            let turn = (!s.newer).then(|| (s.turns + 1).to_string());
            [self.listed(i), turn.unwrap_or_default(), race]
        };
        bar::showing(&heights, above, room)
            .into_iter()
            .map(|(i, y)| (y, words(i), Some(i) == self.picked))
            .collect()
    }

    /// The save picked did not load, because of `why`.
    pub fn not_loaded(&mut self, why: &str) {
        self.problem = Some("COULD NOT LOAD THAT GAME".to_owned());
        let newer = why.contains(moo3_net::NEWER);
        self.advice = newer.then_some(crate::net_words::SAVE_NEWER);
    }

    /// The advice, in the room between the list box at `at`, `size` big, and the
    /// buttons.
    pub fn advice_drawn(
        &self,
        (at, size): ([f32; 2], [f32; 2]),
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        if let Some(words) = self.advice {
            let style = TextStyle {
                words: String::new(),
                key: None,
                size: 14.0,
                font: 1,
                align: Align::Left,
                valign: Align::Centre,
                wrap: true,
                breaks: false,
                one_line: false,
                inset: 0.0,
                drop: 0.0,
                colour: None,
            };
            let under = [at[0], at[1] + size[1] + 2.0];
            place_text(under, [size[0], 34.0], words, &style, paint, &mut out);
        }
        out
    }

    /// A row's layout name.
    pub fn entry(&self) -> &'static str {
        if self.plans {
            PLAN_ENTRY
        } else {
            ENTRY
        }
    }

    /// The rows that show, each laid out as `entry`, in the list box at
    /// `at`, `size` big.
    pub fn rows_drawn(
        &self,
        entry: &moo3_data::layout::Layout,
        (at, size): ([f32; 2], [f32; 2]),
        race: &dyn Fn(u8) -> String,
        paint: &mut dyn Painter,
    ) -> Vec<Placed> {
        let areas = crate::screen::areas(entry, [0.0, 0.0], &View::default());
        let root = areas.iter().find(|a| a.name == ENTRY_ROOT);
        let root = root.map_or([0.0, 0.0], |a| a.at);
        let end = [at[0] + ROW_WIDTH, at[1] + size[1]];
        let mut out = Vec::new();
        for (y, words, picked) in self.rows(size[1], race) {
            let mut view = View::default();
            for (part, words) in ENTRY_PARTS.into_iter().zip(words) {
                view.texts.insert(part.into(), words);
                view.dark.push(part.into());
            }
            let lit = if picked { PICKED } else { "" };
            view.pictures.insert(ENTRY_ROOT.into(), lit.into());
            let origin = [at[0] - root[0], at[1] + y - root[1]];
            let row = crate::screen::lay_out(entry, origin, &view, paint);
            out.extend(row.into_iter().filter_map(|p| clipped(p, at, end)));
            let wide = [ROW_WIDTH, size[1]];
            let row = crate::screen::row(ENTRY_ROOT, [at[0], at[1] + y], [ROW_WIDTH, ROW]);
            crate::screen::shown_in(at, wide, [row]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// QA typed this in the original.
    #[test]
    fn a_saves_name_refuses_what_no_file_name_has() {
        let mut p = Panel::open_plans(Mode::Save, PathBuf::new());
        p.key(Some(&Key::Text("a/b\\c:d*e?f\"g<h>i|j.".into())));
        assert_eq!(p.name.text, "abcdefghij");
        p.name.mark_all();
        p.key(Some(&Key::Text("?".into())));
        assert_eq!(p.name.text, "abcdefghij", "the marked letters stay");
        p.key(Some(&Key::Text("x".repeat(60))));
        assert_eq!(p.name.text.len(), NAME_MAX);
    }
    use moo3_net::{Settings, StartGame};
    use moo3_sim::{Controller, EmpireSetup, StartPreference};

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("moo3-saves-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn save(turns: usize) -> SaveGame {
        let start = StartGame {
            game: String::new(),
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
                scheduler: None,
                edition: moo3_sim::Edition::Original,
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
    fn a_saves_network_names_are_the_games_and_its_first_empires() {
        let d = scratch("names");
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("ours.moo3save");
        let mut s = save(1);
        s.start.game = "GAME1516".into();
        // The second empire's player saved it, the first's is a person too.
        s.start.people = vec![(0, 2, "me".into()), (1, 1, "you".into())];
        write(&path, &s).unwrap();
        let names = network_names(&path).unwrap();
        assert_eq!(names, ("GAME1516".into(), "E0".into()));
        // A 1.3 game leaves the player their own.
        s.start.settings.edition = moo3_sim::Edition::V1_3;
        write(&path, &s).unwrap();
        let names = network_names(&path).unwrap();
        assert_eq!(names, ("GAME1516".into(), String::new()));
        assert!(network_names(&d.join("none.moo3save")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Original bug 200.
    #[test]
    fn in_1_3_typing_replaces_the_suggested_name() {
        let d = scratch("whole");
        let open = || Panel::open(Mode::Save, d.clone(), "KLACKON Turn 0200");
        let typed = |mut p: Panel, keys: &[Key]| {
            for k in keys {
                assert_eq!(p.key(Some(k)), None);
            }
            p.name.text
        };
        let zz = [Key::Text("z".into()), Key::Text("z".into())];
        assert_eq!(typed(open(), &zz), "KLACKON Turn 0200zz");
        assert_eq!(typed(open().marked(), &zz), "zz");
        // A key that only moves lets the name be added to.
        let end = [Key::End, Key::Text("z".into())];
        assert_eq!(typed(open().marked(), &end), "KLACKON Turn 0200z");
        assert!(open().marked().confirms(), "it can be saved as it is");
        assert_eq!(Panel::open(Mode::Load, d, "").marked().name.marked(), None);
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
            auto: false,
            newer: false,
        });
        p.pick(0);
        assert_eq!(p.click(DELETE), None);
        assert_eq!(p.ask, None);
        assert_eq!(p.click(CONFIRM), Some(Act::Load(d.join("Turn 0010.gam"))));
        // A folder with no saves of the original's lists none.
        let p = Panel::open(Mode::Load, d.clone(), "").with_originals(Some(d.clone()));
        assert!(p.saves.is_empty());
    }

    /// Twelve saves in a list that shows five whole rows: its arrows, track,
    /// thumb and wheel reach the last one, and a click picks what is there.
    #[test]
    fn a_long_list_scrolls_to_its_last_save() {
        let mut p = Panel::open(Mode::Load, scratch("long"), "");
        p.saves = (0..12)
            .map(|i| Saved {
                name: format!("s{i:02}"),
                path: format!("s{i:02}.moo3save").into(),
                turns: i,
                race: None,
                original: false,
                auto: false,
                newer: false,
            })
            .collect();
        let size = [587.0, 176.0];
        let top = |p: &Panel| p.rows(size[1], &|_| String::new())[0].clone();
        assert!(p.content(size[1]).thumbs.contains_key(LIST_THUMB));
        // The down arrow moves the thumb five pixels of the 75 it can go,
        // and the list as much of its 184.
        p.list_click([580.0, 170.0], size, false);
        assert_eq!((top(&p).0, top(&p).1[0].as_str()), (-12.0, "s00"));
        // The wheel moves it as far, to the last row's foot and no further.
        p.scroll(1, size[1]);
        assert_eq!(top(&p).0, -24.0);
        p.scroll(50, size[1]);
        assert_eq!((top(&p).0, top(&p).1[0].as_str()), (-4.0, "s06"));
        assert_eq!(p.picked, None, "the bar picks nothing");
        p.list_click([20.0, 170.0], size, false);
        assert_eq!(p.click(CONFIRM), Some(Act::Load("s11.moo3save".into())));
        // The thumb dragged to the top.
        crate::thumb::press([580.0, 150.0], || {
            p.list_click([580.0, 150.0], size, false);
        });
        crate::thumb::again(-500.0, || {
            p.list_click([580.0, 150.0], size, false);
        });
        crate::thumb::release();
        assert_eq!((top(&p).0, top(&p).1[0].as_str()), (0.0, "s00"));
        // A list that fits has nothing to scroll.
        p.saves.truncate(5);
        p.scroll(1, size[1]);
        assert_eq!(top(&p).0, 0.0);
        assert_eq!(p.content(size[1]).still, [LIST_THUMB]);
    }

    /// Nothing is picked as a panel opens, and what needs a pick or a name
    /// is grey, as on the original's (QA's pictures).
    #[test]
    fn a_panel_opens_with_nothing_picked() {
        let d = scratch("opens");
        write(&path_for(&d, "KLACKON  Turn 0200"), &save(1)).unwrap();
        let grey = |p: &Panel, name: &str| p.content(176.0).buttons.get(name) == Some(&3);
        let mut p = Panel::open(Mode::Load, d.clone(), "");
        assert_eq!(p.picked, None);
        assert!(grey(&p, CONFIRM) && grey(&p, DELETE));
        assert_eq!(p.click(CONFIRM), None);
        p.pick(0);
        assert!(!grey(&p, CONFIRM) && !grey(&p, DELETE));
        // Not even the save that has the name suggested.
        let mut p = Panel::open(Mode::Save, d.clone(), "K");
        assert_eq!(p.picked, None);
        assert!(grey(&p, DELETE) && !grey(&p, CONFIRM));
        // The name box has the keys at once and adds to the name's end; a
        // click elsewhere takes them and the cursor away.
        p.key(Some(&Key::Text("zz".into())));
        assert_eq!(p.name.text, "Kzz");
        p.key(Some(&Key::Backspace));
        p.key(Some(&Key::Backspace));
        p.focus(None);
        p.key(Some(&Key::Backspace));
        assert_eq!(p.content(176.0).texts[NAME_TEXT], "K");
        p.focus(Some(1));
        assert!(p.content(176.0).texts[NAME_TEXT].ends_with(crate::setup::CARET));
        p.key(Some(&Key::Backspace));
        assert!(grey(&p, CONFIRM));
        // SAVE DEV PLAN opens with no name and SAVE lit.
        let p = Panel::open_plans(Mode::Save, d.clone());
        assert!(grey(&p, DELETE_PLANS) && !grey(&p, CONFIRM));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn saves_are_listed_by_name_and_the_autosaves_last() {
        let mut p = Panel::open(Mode::Load, scratch("order"), "");
        let one = |name: &str, original, auto| Saved {
            name: name.into(),
            path: name.into(),
            turns: 0,
            race: Some(Race::Named("Klackon".into())),
            original,
            auto,
            newer: false,
        };
        p.saves = vec![
            one("AutoSave_00003", false, true),
            one("AutoSave_00003", true, true),
        ];
        let rows = p.rows(176.0, &|_| String::new());
        let names: Vec<_> = rows.iter().map(|r| r.1[0].as_str()).collect();
        assert_eq!(names, ["AutoSave_00003", "AutoSave_00003 (original)"]);
        assert_eq!(rows[0].1[2], "Klackon");
        let d = scratch("order-files");
        for name in ["QA T3", "newgame", "KLACKON"] {
            write(&path_for(&d, name), &save(1)).unwrap();
        }
        autosave(&d, 3, &save(2)).unwrap();
        let p = Panel::open(Mode::Load, d.clone(), "");
        let names: Vec<_> = p.saves.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["KLACKON", "QA T3", "newgame", "AutoSave_00003"]);
        let _ = std::fs::remove_dir_all(&d);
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
        names.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            names,
            vec![
                ("first".into(), 3, Some(Race::Place(5))),
                ("second".into(), 7, Some(Race::Place(5)))
            ]
        );
        assert!(!d.join("first.moo3save.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A game that began from one of the original's saves goes on from its
    /// turn: one of turn 200 (as the original counts), three turns later.
    #[test]
    fn a_game_from_an_originals_save_lists_its_own_turn() {
        fn section(tag: &str, body: &[u8]) -> Vec<u8> {
            // Tags are stored back to front.
            let mut b: Vec<u8> = tag.bytes().rev().collect();
            b.extend((body.len() as u32).to_be_bytes());
            b.extend(body);
            b
        }
        let mut game = vec![0xc1, 0, 0];
        game.extend(200u16.to_be_bytes());
        game.resize(game.len() + 6 * 4 + 8 + 3, 0);
        let mut original = section("HEADR3SV", &[]);
        original.extend(section("GAMMGRSV", &game));
        let d = scratch("from-original");
        for (name, turns) in [("at once", 0), ("later", 3)] {
            let mut s = save(turns);
            s.original = Some(original.clone());
            write(&path_for(&d, name), &s).unwrap();
        }
        let p = Panel::open(Mode::Save, d.clone(), "");
        let rows = p.rows(176.0, &|_| String::new());
        let turn = |name: &str| {
            rows.iter()
                .find(|r| r.1[0] == name)
                .map(|r| r.1[1].as_str())
        };
        assert_eq!(turn("at once"), Some("200"));
        assert_eq!(turn("later"), Some("203"));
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
        assert_eq!(p.rows(176.0, &|_| String::new())[0].1, ["Mines", "", ""]);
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
    fn a_player_who_is_back_has_seen_what_their_own_saves_say() {
        let d = scratch("notes");
        let game = save(3);
        let me = EmpireId(1);
        assert_eq!(notes_seen(&d, &game, me), None);
        let mut own = save(1);
        own.notes = vec![(1, true), (2, false)];
        autosave(&d, 2, &own).unwrap();
        own = save(2);
        own.notes = vec![(1, true), (2, true)];
        autosave(&d, 3, &own).unwrap();
        // Another game's says nothing of this one.
        let mut other = save(9);
        other.start.seed += 1;
        other.notes = vec![(1, false)];
        write(&path_for(&d, "Other"), &other).unwrap();
        // The host sees the players at new addresses.
        let mut game = game;
        for p in &mut game.start.people {
            p.2 = "10.0.0.9".into();
        }
        // Nor do GAME OPTIONS changed since make it another game.
        game.start.settings.scheduler = Some(77);
        assert_eq!(notes_seen(&d, &game, me), Some(own.notes));
        // Notes read after the last autosave are kept too, for this player.
        keep_notes(&d, &game, me, &[(3, true), (4, false)]).unwrap();
        let all = vec![(1, true), (2, true), (3, true)];
        assert_eq!(notes_seen(&d, &game, me), Some(all));
        assert_eq!(notes_seen(&d, &other, me), Some(vec![(1, false)]));
        // Another player's own saves, in the same folder, are not this one's.
        let mut theirs = save(3);
        theirs.waiting = Some(moo3_sim::CommandBuffer::new(
            moo3_sim::Issuer::Empire(EmpireId(2)),
            3,
        ));
        theirs.notes = vec![(5, true)];
        write(&path_for(&d, "Theirs"), &theirs).unwrap();
        assert!(!notes_seen(&d, &game, me).unwrap().contains(&(5, true)));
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
        assert_eq!(names(&p), ["mine", "AutoSave_00003"]);
        p.pick(1);
        let path = d.join(AUTO_DIR).join("AutoSave_00003.moo3save");
        assert_eq!(p.click(CONFIRM), Some(Act::Load(path.clone())));
        assert_eq!(names(&Panel::open(Mode::Save, d.clone(), "")), ["mine"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn saving_over_a_save_asks_first() {
        let d = scratch("over");
        write(&path_for(&d, "mine"), &save(1)).unwrap();
        let mut p = Panel::open(Mode::Save, d.clone(), "new one");
        assert_eq!(p.click(CONFIRM), Some(Act::Save(path_for(&d, "new one"))));
        p.list_click([5.0, 5.0], [400.0, 176.0], false);
        p.list_click([5.0, 5.0], [400.0, 176.0], true);
        assert_eq!(p.name.text, "mine");
        assert_eq!(p.click(CONFIRM), None);
        assert_eq!(p.question(), Some(OVERWRITE_PANEL));
        assert_eq!(p.click(CANCEL), Some(Act::Close));
        assert_eq!(p.ask, None);
        assert_eq!(p.key(Some(&Key::Enter)), None);
        assert_eq!(p.key(None), Some(Act::Close));
        assert_eq!(p.key(Some(&Key::Enter)), None);
        assert_eq!(
            p.key(Some(&Key::Enter)),
            Some(Act::Save(path_for(&d, "mine")))
        );
        assert_eq!(p.key(None), Some(Act::Close));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn loading_and_deleting_take_the_picked_save() {
        let d = scratch("load");
        write(&path_for(&d, "only"), &save(2)).unwrap();
        let mut p = Panel::open(Mode::Load, d.clone(), "");
        p.pick(0);
        // Typing does nothing on the load panel.
        p.key(Some(&Key::Text("x".into())));
        assert_eq!(p.name.text, "");
        // Nor does Enter: it has no key of its own.
        assert_eq!(p.key(Some(&Key::Enter)), None);
        assert_eq!(p.click(CONFIRM), Some(Act::Load(path_for(&d, "only"))));
        assert_eq!(p.click(DELETE), None);
        assert_eq!(p.question(), Some(DELETE_PANEL));
        assert_eq!(p.click(CONFIRM), Some(Act::Delete(path_for(&d, "only"))));
        // Two turns played: the list shows the turn it is on, 3.
        let rows = p.rows(176.0, &|r| format!("race {r}"));
        assert_eq!(
            rows,
            [(0.0, ["only", "3", "race 5"].map(String::from), true)]
        );
        // A double click loads it, or names it in the SAVE panel.
        let (row, size) = ([5.0, 5.0], [400.0, 176.0]);
        let mut p = Panel::open(Mode::Load, d.clone(), "");
        assert_eq!(p.list_click(row, size, false), None);
        let taken = p.list_click(row, size, true);
        assert_eq!(taken, Some(Act::Load(path_for(&d, "only"))));
        let mut p = Panel::open(Mode::Save, d.clone(), "mine");
        p.list_click(row, size, false);
        assert_eq!(p.name.text, "mine");
        p.list_click(row, size, true);
        assert_eq!(p.name.text, "only");
        let empty = Panel::open(Mode::Load, scratch("none"), "");
        assert_eq!(empty.picked, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_picture_is_named_by_the_time_as_the_originals_is() {
        let when = jiff::civil::date(2026, 12, 5).at(14, 3, 22, 0);
        let path = picture_path(&when.in_tz("UTC").unwrap());
        assert_eq!(path.file_name().unwrap(), "05Dec2026 14_03_22.png");
        assert_eq!(path.parent().unwrap(), app_dir().join("Screenshots"));
    }
}
