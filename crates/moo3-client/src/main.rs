//! The game's window.
//!
//! Usage: `moo3-client [--seed N] [--stars N] [--galaxy KEY] [--install DIR] [--play] [--battle space|invade|undefended [--battle-star N]] (with --load or --galaxy) [--turns N] [--layout NAME] [--open SCREEN] [--click X,Y[,right|,double]] [--hover X,Y] [--screenshot FILE [--size WxH] [--borders] [--turn TURN,TILT] [--battle-time SECONDS]]`
//!
//! Shows the galaxy map of a new game: stars, star lanes, the empires'
//! systems (a ring in their colour) and task forces. Drag to pan, scroll
//! to zoom, `[` and `]` to turn the map, `;` and `'` to tilt it, Enter to
//! set it straight, Shift+Enter (or the TURN button) to end the turn.
//! `--galaxy` takes one of the original's galaxy shapes and its rules,
//! from `--install` or `MOO3_INSTALL_DIR`. With `--play` you hold the
//! first empire (no screens to give orders yet); otherwise every empire
//! is the computer's and you watch. `--turns` plays that many turns
//! first. With the install there, the original's main game screen is
//! drawn over the map, scaled to the window; `--layout` draws another of
//! its screen layouts instead (by its name, as `moo3-data`'s `layout_ls`
//! example lists them), and `--layout none` none. A click on a bottom
//! button opens its screen (so far the planets screen fills in; the rest
//! show their frame), Escape closes it; `--open` opens one at the start,
//! by its frame's layout name (`MainUI_PlanetsPanel_Frame`). On the
//! map a click selects a star and a double click opens its system screen,
//! and the right button drags the map. On any control a right click shows
//! its help. `--click`
//! clicks at a window point before `--screenshot` (`,double` clicks twice), and `--hover X,Y`
//! rests the pointer there for it (lighting the button under it);
//! `--turn TURN,TILT` turns and tilts the map for it, in degrees;
//! `--screenshot` draws the galaxy map to a BMP file and exits
//! without opening a window. With neither `--install` nor
//! `MOO3_INSTALL_DIR`, the original is looked for where GOG recorded it,
//! beside the program, and in GOG's default folder. GAME MENU's Save Game and Load Game keep
//! games in [`moo3_client::saves::dir`]; `--load` opens one at the start,
//! by its name there or by its path.
//!
//! `--battle space` stages a space battle for QA (plan row 8.1), in a new
//! game on an install galaxy (`--galaxy KEY`) or a `--load`ed one, before
//! `--turns` (the test galaxy a new game gets without `--galaxy` has no
//! planets or ships, so it is refused): the player's empire (with
//! `--play` or `--load`; else the first empire) sends its first two
//! warship task forces to the nearest other empire's home star (or to
//! star `--battle-star N`), and the two go to war, so the next turn
//! fights there ([`moo3_sim::staging`]). `--battle invade` also puts
//! ground troops aboard the first task force, with an escort of the
//! player's best warships big enough to win the space battle at the
//! defender's home planet; the bombardment phase follows it if it is won
//! (row 8.2). `--battle undefended` is an invasion with the defender's
//! ships and bases taken away, so that an assault there is always won and
//! the bombardment phase opens. A staged game is not the
//! game its save would replay, so it cannot be saved; it cannot be
//! played over the network either.

mod audio;
mod open_list;
mod render;

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::Arc;

use moo3_client::budget_slider::{Shares as BudgetShares, Sliders as BudgetSliders};
use moo3_client::design_lists;
use moo3_client::fleet_box;
use moo3_client::held::{Now as Held, Waits};
use moo3_client::panel_drag::{self, Panel};
use moo3_client::screen::{lay_out, transform, TextStyle, View};
use moo3_client::scroll_bar::{self, Bar};
use moo3_client::{battle_panel, choose_race, design_panels, main_screen, personnel};
use moo3_client::{Assets, Camera, Image, Placed, Scene, Session, Spacing};
use moo3_core::EmpireId;
use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_sim::staging::Staging;
use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, GameState, TurnReport};
use open_list::ListBox;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const USAGE: &str =
    "usage: moo3-client [--seed N] [--stars N] [--galaxy KEY] [--install DIR] [--play] [--turns N] [--layout NAME] [--open SCREEN] [--click X,Y[,right|,double]] [--hover X,Y] [--screenshot FILE [--size WxH] [--borders] [--turn TURN,TILT] [--battle-time SECONDS]] [--host [ADDRESS:]PORT [--players N] | --join ADDRESS] [--name NAME] [--mute] [--no-movies] [--multiplayer] [--load SAVE [--slot N]] [--menu] [--battle space|invade|undefended [--battle-star N]] (--battle with --load SAVE or --galaxy KEY)";

struct Args {
    seed: u64,
    stars: Option<u32>,
    galaxy: Option<String>,
    install: Option<String>,
    play: bool,
    turns: u32,
    screenshot: Option<String>,
    layout: Option<String>,
    open: Option<String>,
    /// Clicks to make before the screenshot: window point, right button,
    /// and whether it is a double click.
    clicks: Vec<([f32; 2], bool, bool)>,
    /// Which of the clicks (from 1) drag what they press, and where to.
    drags: Vec<(usize, [f32; 2])>,
    /// Where the pointer rests for `--screenshot`.
    hover: Option<[f32; 2]>,
    /// Show the empires' borders in the screenshot (the map's `b` key).
    borders: bool,
    /// How far the map is turned and tilted in it, in degrees.
    turn: [f32; 2],
    /// How big the picture `--screenshot` takes is.
    size: [f32; 2],
    /// Host a network game on this port (or `address:port`), for this
    /// many players in all.
    host: Option<String>,
    players: usize,
    /// Join the network game at this address.
    join: Option<String>,
    name: String,
    /// No sound or music.
    mute: bool,
    /// Skip the original's movies.
    no_movies: bool,
    /// Open the MULTI-PLAYER SETUP screen.
    multiplayer: bool,
    /// A saved game to open, by name or path.
    load: Option<String>,
    /// `--slot`: which person's empire to play from one of the original's
    /// LAN saves, 1 for the first.
    slot: Option<u32>,
    /// Open on the main menu: with `--menu`, or when nothing says what
    /// to play.
    menu: bool,
    /// Whether `--seed` was given: every game then has that seed
    /// ([`moo3_client::seeds`]).
    seed_given: bool,
    /// `--battle`: what to stage.
    battle: Option<Staging>,
    /// `--battle-star`: where to stage it.
    battle_star: Option<u32>,
    /// `--battle-time`: how far into a battle a screenshot is, in seconds,
    /// or how long the ships on its screens have been turning.
    battle_time: f32,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        seed: 1,
        stars: None,
        galaxy: None,
        install: None,
        play: false,
        turns: 0,
        screenshot: None,
        layout: None,
        open: None,
        clicks: Vec::new(),
        drags: Vec::new(),
        hover: None,
        turn: [0.0; 2],
        borders: false,
        size: [1280.0, 800.0],
        host: None,
        players: 2,
        join: None,
        name: PLAYER_NAME.into(),
        mute: false,
        no_movies: false,
        multiplayer: false,
        load: None,
        slot: None,
        menu: false,
        seed_given: false,
        battle: None,
        battle_star: None,
        battle_time: 0.0,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match flag.as_str() {
            "--seed" => {
                args.seed = value("--seed")?
                    .parse()
                    .map_err(|e| format!("--seed: {e}"))?;
                args.seed_given = true;
            }
            "--stars" => {
                args.stars = Some(
                    value("--stars")?
                        .parse()
                        .map_err(|e| format!("--stars: {e}"))?,
                )
            }
            "--galaxy" => args.galaxy = Some(value("--galaxy")?),
            "--install" => args.install = Some(value("--install")?),
            "--play" => args.play = true,
            "--turns" => {
                args.turns = value("--turns")?
                    .parse()
                    .map_err(|e| format!("--turns: {e}"))?
            }
            "--screenshot" => args.screenshot = Some(value("--screenshot")?),
            "--host" => args.host = Some(value("--host")?),
            "--players" => {
                args.players = value("--players")?
                    .parse()
                    .map_err(|e| format!("--players: {e}"))?;
                if !(2..=8).contains(&args.players) {
                    return Err("--players takes 2 to 8".into());
                }
            }
            "--join" => args.join = Some(value("--join")?),
            "--name" => args.name = value("--name")?,
            "--mute" => args.mute = true,
            "--no-movies" => args.no_movies = true,
            "--multiplayer" => args.multiplayer = true,
            "--load" => args.load = Some(value("--load")?),
            "--slot" => {
                args.slot = Some(
                    value("--slot")?
                        .parse()
                        .map_err(|e| format!("--slot: {e}"))?,
                )
            }
            "--menu" => args.menu = true,
            "--borders" => args.borders = true,
            "--battle" => {
                args.battle = Some(match value("--battle")?.as_str() {
                    "space" => Staging::Space,
                    "invade" => Staging::Invade,
                    "undefended" => Staging::Undefended,
                    v => {
                        return Err(format!(
                            "--battle takes space, invade or undefended, not {v}"
                        ))
                    }
                })
            }
            "--battle-star" => {
                args.battle_star = Some(
                    value("--battle-star")?
                        .parse()
                        .map_err(|e| format!("--battle-star: {e}"))?,
                )
            }
            "--battle-time" => {
                args.battle_time = value("--battle-time")?
                    .parse()
                    .map_err(|_| "--battle-time needs a number of seconds".to_owned())?;
            }
            "--layout" => args.layout = Some(value("--layout")?),
            "--open" => args.open = Some(value("--open")?),
            "--click" => {
                let v = value("--click")?;
                let mut parts = v.split(',');
                let mut num = || -> Result<f32, String> {
                    parts
                        .next()
                        .and_then(|p| p.trim().parse().ok())
                        .ok_or_else(|| format!("--click takes X,Y[,right|,double], not {v}"))
                };
                let at = [num()?, num()?];
                let right = v.ends_with(",right");
                let double = v.ends_with(",double");
                args.clicks.push((at, right, double));
            }
            "--drag" => {
                let v = value("--drag")?;
                let at: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                let [x, y, to_x, to_y] = at[..] else {
                    return Err(format!("--drag takes X,Y,X,Y, not {v}"));
                };
                args.clicks.push(([x, y], false, false));
                args.drags.push((args.clicks.len(), [to_x, to_y]));
            }
            "--size" => {
                let v = value("--size")?;
                let by: Vec<f32> = v.split('x').filter_map(|p| p.trim().parse().ok()).collect();
                match by[..] {
                    [w, h] if w >= 1.0 && h >= 1.0 => args.size = [w, h],
                    _ => return Err(format!("--size takes WxH, not {v}")),
                }
            }
            "--hover" => {
                let v = value("--hover")?;
                let at: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                match at[..] {
                    [x, y] => args.hover = Some([x, y]),
                    _ => return Err(format!("--hover takes X,Y, not {v}")),
                }
            }
            "--turn" => {
                let v = value("--turn")?;
                let by: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                match by[..] {
                    [turn, tilt] => args.turn = [turn, tilt],
                    _ => return Err(format!("--turn takes TURN,TILT, not {v}")),
                }
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if args.host.is_some() && args.join.is_some() {
        return Err("--host and --join cannot go together".into());
    }
    if args.battle.is_some() && (args.host.is_some() || args.join.is_some() || args.multiplayer) {
        // Only this machine's game would be staged.
        return Err("--battle cannot go with a network game".into());
    }
    if args.battle_star.is_some() && args.battle.is_none() {
        return Err("--battle-star needs --battle".into());
    }
    if args.battle.is_some() && args.load.is_none() && args.galaxy.is_none() {
        // With no galaxy chosen a new game is the test galaxy: stars with
        // no planets and no ships.
        return Err("--battle needs --load SAVE or --galaxy KEY (such as --galaxy A)".into());
    }
    args.menu |= !args.play
        && args.battle.is_none()
        && args.load.is_none()
        && args.host.is_none()
        && args.join.is_none()
        && !args.multiplayer
        && args.layout.is_none()
        && args.open.is_none()
        && args.screenshot.is_none()
        && args.turns == 0;
    Ok(args)
}

/// The galaxy to build: one of the original's shapes when `galaxy` names
/// one (empty or `None` is the built-in test galaxy), with `stars` if
/// given.
/// What the handshake compares: the same program and the same rule
/// files, or the host refuses.
fn versions(install: Option<&moo3_data::Install>) -> moo3_net::Versions {
    let rules = install
        .and_then(|i| std::fs::read(i.spreadsheets_mob()).ok())
        .unwrap_or_default();
    moo3_net::Versions {
        protocol: moo3_net::PROTOCOL,
        build: moo3_net::build_id(concat!("moo3-client ", env!("CARGO_PKG_VERSION"))),
        data: moo3_net::data_id([("Spreadsheets.mob", &rules[..])]),
    }
}

/// A network game as it opens: the state, this machine's empire, the record to
/// go on from, and the state before the last turn, if one was played.
type NetLoaded = (GameState, EmpireId, moo3_net::SaveGame, Option<GameState>);

/// The game a network start describes, as every machine builds it (with
/// the turns of a resumed game played again and checked), this machine's
/// empire, and the record to save it from.
fn network_state(
    joined: &moo3_client::net::Joined,
    versions: &moo3_net::Versions,
    install: Option<&str>,
    told: &dyn Fn(usize, usize),
) -> Result<NetLoaded, String> {
    let mut record = moo3_net::SaveGame::new(versions.build, versions.data, joined.start.clone());
    record.turns = joined.turns.clone();
    record.original = joined.original.clone();
    record.waiting = joined.waiting.clone();
    record.notes = joined.notes.clone();
    record.stored.clone_from(&joined.stored);
    let start = |past| start_state_by(&joined.start, joined.original.as_deref(), install, past);
    let (state, last) = record
        .replay_started(start, told)
        .map_err(|e| format!("the saved game: {e}"))?;
    let me = EmpireId(u32::from(joined.empire));
    Ok((state, me, record, last.map(|l| l.before)))
}

/// The first state of the game a start describes: a new galaxy, or the
/// original's save it was loaded from.
fn start_state_from(
    start: &moo3_net::StartGame,
    original: Option<&[u8]>,
    install: Option<&str>,
) -> Result<GameState, String> {
    start_state_by(start, original, install, moo3_sim::PastRules::default())
}

/// [`start_state_from`] as a build with the rules `past` made it.
fn start_state_by(
    start: &moo3_net::StartGame,
    original: Option<&[u8]>,
    install: Option<&str>,
    past: moo3_sim::PastRules,
) -> Result<GameState, String> {
    let config = game_config(&start.settings, install)?;
    match original {
        // Opening it to play lists every task force again, as the original
        // does (bug 104).
        Some(data) => {
            let mut state =
                GameState::from_original_by(data, "the original's save", &config, past)?;
            state.fleets.relist();
            Ok(state)
        }
        None => Ok(GameState::with_empires_by(
            start.seed,
            &config,
            &start.empires,
            past,
        )),
    }
}

/// The original's combat timer (`0x97a030`, the first of a save's header
/// settings) in minutes: it is kept in seconds, made from the START NEW
/// GAME screen's minutes (`0x4538b0`), and -1 is no limit (`0x453a20`,
/// `0x46caa0`).
fn combat_minutes(seconds: i32) -> Option<u32> {
    u32::try_from(seconds).ok().map(|s| s / 60)
}

/// A game from one of the original's saves (`.gam`, plan 7.5), with its
/// record: the save's bytes are the start, so a save of it plays the
/// turns again from there. The rules are a galaxy shape's (any: the
/// map comes from the save) at the save's difficulty. The player plays
/// the empire a person played: the first, or the one in `slot` of a LAN
/// save. The save's turn timer is left out, as loading a game outside a
/// network game does (`0x4bdbd1`).
fn import_game(
    path: &std::path::Path,
    install: Option<&str>,
    slot: Option<u32>,
) -> Result<(GameState, Option<EmpireId>, moo3_net::SaveGame), String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut settings = moo3_net::Settings::new("A", None, DIFFICULTY);
    // The save's own combat timer and combats per turn (`0x4b19b0`).
    let header = moo3_data::gam::Save::parse("save", &data).and_then(|s| s.header("save"));
    if let Ok(h) = header {
        settings.combat_timer = combat_minutes(h.settings[0]);
        // -1 is no limit (`0x4b1a28`).
        settings.combats = u32::try_from(h.settings[5]).ok();
    }
    let mut start = moo3_net::StartGame {
        settings,
        seed: 0,
        empires: Vec::new(),
        people: Vec::new(),
    };
    let state = start_state_from(&start, Some(&data), install)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    start.seed = state.seed;
    start.empires = state
        .empires
        .iter()
        .skip(1)
        .map(|e| EmpireSetup {
            name: e.name.clone(),
            controller: e.controller,
            start: Default::default(),
            race: e.race,
            banner: moo3_sim::empire::Banner {
                flag: Some(e.flag),
                colour: Some(e.colour),
            },
            picks: None,
        })
        .collect();
    let player = state
        .empires
        .iter()
        .filter(|e| e.controller == Controller::Human)
        .find(|e| slot.is_none_or(|s| e.id.0 == s))
        .map(|e| e.id);
    if let (Some(s), None) = (slot, player) {
        return Err(format!("{}: no person plays slot {s}", path.display()));
    }
    if let Some(p) = player {
        start.people.push((0, p.0 as u8, String::new()));
    }
    let opened = match install {
        Some(dir) => moo3_data::Install::open(dir).ok(),
        None => moo3_data::Install::from_env().and_then(Result::ok),
    };
    let v = versions(opened.as_ref());
    let mut record = moo3_net::SaveGame::new(v.build, v.data, start);
    record.original = Some(data);
    Ok((state, player, record))
}

/// The saved game named `name` in RESUME GAME's list, to host again: the
/// port's, or one of the original's (in `originals`) with every person in
/// it.
fn hosted_save(
    name: &str,
    originals: Option<&std::path::Path>,
    install: Option<&str>,
) -> Result<moo3_net::SaveGame, String> {
    use moo3_client::saves;
    let path = saves::path_of(&saves::dir(), name);
    if path.exists() {
        return saves::read(&path);
    }
    let found = originals
        .into_iter()
        .flat_map(saves::list_originals)
        .find(|s| s.name == name);
    let Some(found) = found else {
        return saves::read(&path);
    };
    let (state, _, mut save) = import_game(&found.path, install, None)?;
    save.start.people = state
        .empires
        .iter()
        .filter(|e| e.alive && e.controller == Controller::Human)
        .zip(0u8..)
        .map(|(e, client)| (client, e.id.0 as u8, String::new()))
        .collect();
    Ok(save)
}

/// A loaded game: the state, the player's empire, the record to go on
/// from, and the last turn played, if one was.
type Loaded = (
    GameState,
    Option<EmpireId>,
    moo3_net::SaveGame,
    Option<moo3_net::LastTurn>,
);

/// Saves the turn the game is at by itself in `dir`
/// ([`moo3_client::saves::autosave`], [`save_of`]); a staged battle is not saved, as its save would not play it again. When it
/// fails the game goes on.
fn autosave(
    dir: Option<&std::path::Path>,
    session: &Session,
    notes: &moo3_sim::masters_notes::MastersNotes,
) {
    let (Some(dir), Some(record), false) = (dir, save_of(session, notes), session.staged) else {
        return;
    };
    // The original counts turns from 1.
    let turn = session.state.turn.saturating_add(1);
    match moo3_client::saves::autosave(dir, turn, &record) {
        Ok(true) => {
            let path = moo3_client::saves::auto_path(dir, turn);
            store_state(&path, record, session, true);
        }
        Ok(false) => {}
        Err(e) => eprintln!("error: autosaving: {e}"),
    }
}

/// Puts the state before the last turn into `save`, just written at `path`,
/// so that it loads quickly ([`moo3_client::saves::store_later`]).
fn store_state(path: &std::path::Path, save: moo3_net::SaveGame, session: &Session, auto: bool) {
    // One loaded a moment ago still holds its own.
    if save.turns.len() > 1 && save.stored.is_none() {
        if let Some(before) = session.before_last() {
            moo3_client::saves::store_later(path, save, before.clone(), auto);
        }
    }
}

/// Tells the console how far a load is that plays many turns again.
fn told_on_console(done: usize, of: usize) {
    if done > 0 && done.is_multiple_of(25) {
        eprintln!("loading: {done} of {of} turns played again");
    }
}

/// The game as it is now, to save ([`Session::save`]), with the Master's
/// `notes` seen.
fn save_of(
    session: &Session,
    notes: &moo3_sim::masters_notes::MastersNotes,
) -> Option<moo3_net::SaveGame> {
    let mut save = session.save()?;
    save.notes = notes.saved();
    Some(save)
}

/// Whether a run saves its turns by itself: every one with a window, and
/// one without (`--screenshot`) only from the menu or when told where
/// saves go, so scripted runs leave the player's autosaves alone.
fn autosaves(window: bool, menu: bool, told: bool) -> bool {
    window || menu || told
}

/// Whether `record` is a game just made, not one loaded.
fn new_game(record: &moo3_net::SaveGame) -> bool {
    record.turns.is_empty() && record.original.is_none()
}

/// A saved game, by its name in the saves folder or its path, played
/// again to where it was saved. `told` hears how far that is.
fn load_game(
    wanted: &str,
    install: Option<&str>,
    slot: Option<u32>,
    told: &dyn Fn(usize, usize),
) -> Result<Loaded, String> {
    use moo3_client::saves;
    let path = std::path::Path::new(wanted);
    let path = if path.exists() {
        path.to_path_buf()
    } else {
        saves::path_of(&saves::dir(), wanted)
    };
    if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("gam"))
    {
        let (state, player, save) = import_game(&path, install, slot)?;
        return Ok((state, player, save, None));
    }
    let mut save = saves::read(&path)?;
    // A single-player game loads without its turn timer, as the
    // original's does (`0x4bdbd1`: no limit unless the game is a network
    // one); see `docs/original-bugs.md`.
    if save.start.people.len() <= 1 {
        save.start.settings.turn_timer = None;
    }
    let start = |past| start_state_by(&save.start, save.original.as_deref(), install, past);
    let (state, last) = save
        .replay_started(start, told)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let player = saves::player_slot(&save).map(|slot| EmpireId(u32::from(slot)));
    Ok((state, player, save, last))
}

/// The galaxy a game from the main menu is made on, until the START NEW
/// GAME screen chooses one: the original's medium cluster.
/// The difficulty of a game started from the command line (Hard, as the
/// port has always played).
const DIFFICULTY: u8 = 2;

/// How long the "Resolving Remaining Space Combats" panel shows after a
/// turn with no battle for the player, or after NEXT PHASE once the
/// player's battles are done: the original's shows until every other
/// battle has resolved (`0x4b6483`), a moment on one machine.
const RESOLVING_SHOWN: std::time::Duration = std::time::Duration::from_millis(800);

/// The black over the game's screen, but for the bars at the top and the
/// bottom, behind a screen that covers it.
fn dimmed() -> Placed {
    let (top, foot) = main_screen::DIMMED;
    let mut dim = Image::new(1, 1);
    dim.rgba = vec![0, 0, 0, main_screen::DIM];
    Placed {
        image: dim,
        at: [0.0, top],
        size: [main_screen::WIDTH, foot - top],
    }
}

/// The black over the whole screen, its bars too, behind the panels that
/// save and load or ask to quit, the hot key list and the alarm clock's box
/// (`0x7092d0` with 12): what is behind shows at a quarter of its light.
fn shaded() -> Placed {
    veil(main_screen::SHADE)
}

/// Black this opaque over the whole screen.
fn veil(opaque: u8) -> Placed {
    let mut dim = dimmed();
    dim.image.rgba[3] = opaque;
    dim.at = [0.0; 2];
    dim.size = [main_screen::WIDTH, main_screen::HEIGHT];
    dim
}

/// The black over the whole screen behind a Master's note: the layout's
/// own white, drawn with no brightness (`0x747280`).
fn noted() -> Placed {
    veil(moo3_client::masters_box::VEIL)
}

/// Two clicks on a star closer together than this are a double click.
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

/// A new game's empires: the player's (if any) first, then `computers`
/// computer empires on `races`, in order. Without them, the n-th empire
/// plays race n.
fn new_game_empires(
    player: Option<(u8, &str, moo3_sim::empire::Banner)>,
    computers: u8,
    races: &[u8],
) -> Vec<EmpireSetup> {
    let people = usize::from(player.is_some());
    let race = |i: usize| races.get(i - people).copied().unwrap_or(i as u8);
    (0..=usize::from(computers))
        .map(|i| match player.filter(|_| i == 0) {
            Some((race, name, banner)) => EmpireSetup {
                name: name.to_owned(),
                controller: Controller::Human,
                start: Default::default(),
                race,
                banner,
                picks: None,
            },
            None => EmpireSetup {
                // The game names it as it starts.
                name: String::new(),
                controller: Controller::Ai,
                start: Default::default(),
                race: race(i),
                banner: Default::default(),
                picks: None,
            },
        })
        .collect()
}

/// The galaxy and rules a game's settings ask for.
fn game_config(s: &moo3_net::Settings, install: Option<&str>) -> Result<GalaxyConfig, String> {
    let mut config = match Some(s.galaxy.as_str()).filter(|g| !g.is_empty()) {
        None => GalaxyConfig::default(),
        Some(g) => original_galaxy(g, s.lanes.as_deref(), (s.difficulty, s.specials), install)?,
    };
    if let Some(stars) = s.stars {
        config.star_count = stars;
    }
    config.event_frequency = s.events;
    config.victories = s.victories;
    config.combat_timer = s.combat_timer;
    Ok(config)
}

/// Host or join a network game (`--host` or `--join`), wait for the
/// start, and build the game every machine builds from it. Returns the
/// game, this player's empire and the turns' thread.
fn network_game(
    args: &Args,
    install: Option<&moo3_data::Install>,
) -> Result<
    (
        GameState,
        moo3_core::EmpireId,
        moo3_client::net::NetTurns,
        moo3_net::SaveGame,
    ),
    String,
> {
    use moo3_client::net;
    let versions = versions(install);
    let joined = match (&args.host, &args.join) {
        (Some(at), _) => {
            // A bare port listens on every network.
            let at = match at.parse::<u16>() {
                Ok(port) => format!("0.0.0.0:{port}"),
                Err(_) => at.clone(),
            };
            let mut host = moo3_net::Host::bind(at.as_str(), versions)
                .map_err(|e| format!("cannot host on {at}: {e}"))?;
            println!(
                "hosting on {at}: waiting for {} more player(s)",
                args.players - 1
            );
            let mut settings = moo3_net::Settings::new(
                args.galaxy.as_deref().unwrap_or_default(),
                args.stars,
                DIFFICULTY,
            );
            // The host's option goes for everyone (`0x4eadb0`).
            let own = moo3_client::options::Options::load(&moo3_client::options::path());
            settings.scheduler = u32::try_from(own.scheduler).ok();
            let senate = install
                .and_then(moo3_client::choose_race::Races::load)
                .map_or_else(Vec::new, |r| r.senate);
            let guests = args.players - 1;
            net::host_game(&mut host, settings, guests, args.seed, &senate, &mut |m| {
                println!("{m}")
            })?
        }
        (None, Some(address)) => {
            let to = moo3_net::parse_address(address).map_err(|e| format!("{address}: {e}"))?;
            println!("joining {to}");
            let conn =
                moo3_net::Connection::connect(to).map_err(|e| format!("cannot reach {to}: {e}"))?;
            net::join_game(conn, &versions, &args.name)?
        }
        (None, None) => return Err("neither --host nor --join".into()),
    };
    let install = args.install.as_deref();
    let (state, me, record, _) = network_state(&joined, &versions, install, &told_on_console)?;
    println!(
        "the game starts: you play {}",
        state.empire(me).map_or("?", |e| e.name.as_str())
    );
    let successor = net::Successor::new(&joined, versions);
    let turns = net::NetTurns::spawn_with(
        joined.role,
        joined.empire,
        &state,
        joined.door,
        Some(successor),
    );
    Ok((state, me, turns, record))
}

/// A galaxy of one of the original's shapes, with its races and ships.
fn original_galaxy(
    wanted: &str,
    lanes: Option<&str>,
    (difficulty, specials_setting): (u8, u8),
    install: Option<&str>,
) -> Result<GalaxyConfig, String> {
    let install = match install {
        Some(dir) => moo3_data::Install::open(dir),
        None => moo3_data::Install::from_env().ok_or_else(|| {
            format!(
                "--galaxy needs the original game: pass --install DIR or set {}",
                moo3_data::install::INSTALL_DIR_ENV
            )
        })?,
    }
    .map_err(|e| e.to_string())?;
    let rules = install.rules().map_err(|e| e.to_string())?;
    let rows = moo3_data::rules::galaxy::load(&rules).map_err(|e| e.to_string())?;
    let shape = rows
        .iter()
        .filter(|g| g.menu == GalaxyMenu::Shape)
        .find(|g| g.key.eq_ignore_ascii_case(wanted) || g.name.eq_ignore_ascii_case(wanted))
        .ok_or_else(|| format!("no galaxy shape {wanted:?}"))?;
    let lane_row = match lanes {
        None => None,
        Some(w) => Some(
            rows.iter()
                .filter(|g| g.menu == GalaxyMenu::StarLanes)
                .find(|g| g.key.eq_ignore_ascii_case(w) || g.name.eq_ignore_ascii_case(w))
                .ok_or_else(|| format!("no star-lane preset {w:?}"))?,
        ),
    };
    // The game's specials setting scales the counts.
    let specials = moo3_data::rules::specials::load(&rules)
        .ok()
        .map(|s| s.for_setting(specials_setting));
    let sheet = moo3_data::rules::starsheet::load(&rules).ok().map(Arc::new);
    let game = rules.game_rules().ok();
    let designs = install.ship_designs().ok();
    let mut c = GalaxyConfig::from_original(shape, specials.as_ref())
        .ok_or_else(|| format!("galaxy shape {:?} has no star count", shape.name))?;
    if let Some(row) = lane_row {
        c = c.with_lanes(row);
    }
    let difficulty = usize::from(difficulty);
    Ok(GalaxyConfig {
        systems: sheet,
        start: moo3_data::rules::start::load(&rules).unwrap_or_default(),
        races: game.as_ref().map(|g| match install.leader_names() {
            Ok(n) => moo3_sim::RaceRules::with_names(g, difficulty, &n),
            Err(_) => moo3_sim::RaceRules::new(g, difficulty),
        }),
        fleet: game
            .as_ref()
            .zip(designs.as_ref())
            .map(|(g, d)| Arc::new(moo3_sim::FleetRules::new(g, d))),
        planet_specials: game
            .as_ref()
            .map(|g| moo3_sim::specials::SpecialRules::new(g, specials_setting)),
        ..c
    })
}

/// A new game from the front screens: the player's race and empire name,
/// and what START NEW GAME set. Returns the game, the player's empire and
/// its record.
fn menu_game(
    install_dir: Option<&str>,
    seed: u64,
    races: &moo3_client::choose_race::Races,
    (choice, name, banner): (u8, &str, moo3_sim::empire::Banner),
    picks: Option<Vec<u32>>,
    choices: &moo3_client::new_game::Choices,
) -> Result<(GameState, Option<moo3_core::EmpireId>, moo3_net::SaveGame), String> {
    let install = install_dir
        .map(moo3_data::Install::open)
        .and_then(Result::ok)
        .or_else(|| moo3_data::Install::from_env().and_then(Result::ok));
    // Without the original's rules, the built-in galaxy.
    let mut settings = choices.settings();
    if install.is_none() {
        settings.galaxy.clear();
        settings.lanes = None;
    }
    let config = game_config(&settings, install_dir)?;
    let others = match races.choices() {
        list if list.is_empty() => list,
        list => {
            let n = usize::from(choices.computers());
            moo3_sim::start::computer_races(seed, &[choice], n, &list)
        }
    };
    let mut empires = new_game_empires(Some((choice, name, banner)), choices.computers(), &others);
    // The player's own race picks (RACE PICKS), if any.
    if let Some(e) = empires.first_mut() {
        e.picks = picks;
    }
    let own = |race| moo3_client::choose_race::senate_pick(&races.senate, race);
    moo3_sim::start::by_race(&mut empires, own);
    let state = GameState::with_empires(seed, &config, &empires);
    // Slot 0 is the New Orions; the player's empire is slot 1.
    let player = state.empires.get(1).map(|e| e.id);
    let v = versions(install.as_ref());
    let start = moo3_net::StartGame {
        settings,
        seed,
        empires,
        people: vec![(0, 1, name.to_owned())],
    };
    Ok((
        state,
        player,
        moo3_net::SaveGame::new(v.build, v.data, start),
    ))
}

/// The screens before a game (plan 6.8), which cover everything.
#[derive(Clone)]
enum Front {
    Menu,
    Race(Box<moo3_client::choose_race::Screen>),
    NewGame(Box<moo3_client::new_game::Screen>),
    /// RACE PICKS, behind CUSTOMIZE.
    RacePicks(Box<moo3_client::race_picks::Screen>),
    /// CREDITS, opened at this moment.
    Credits(std::time::Instant),
    /// The end of the game, after its movie.
    End(Box<moo3_client::end_game::Screen>),
}

/// A panel over the game that another one lies over ([`Hud::under`]). The
/// original takes what is on the screen out of it and leaves its picture
/// (`0x708ec0`), and puts it back when the panel closes (`0x709030`).
enum Under {
    New,
    Quit,
    List,
    Alarm(String),
    Saves(Box<moo3_client::saves::Panel>),
    Options(Box<moo3_client::options::Screen>),
}

impl Under {
    fn panel(&self) -> Over<'_> {
        match self {
            Self::New => Over::New,
            Self::Quit => Over::Quit,
            Self::List => Over::List,
            Self::Alarm(words) => Over::Alarm(words),
            Self::Saves(panel) => Over::Saves(panel),
            Self::Options(screen) => Over::Options(screen),
        }
    }
}

/// A panel over the game, wherever it lies.
#[derive(Clone, Copy)]
enum Over<'a> {
    New,
    Quit,
    List,
    Alarm(&'a str),
    Saves(&'a moo3_client::saves::Panel),
    Options(&'a moo3_client::options::Screen),
}

impl Over<'_> {
    /// Its place among the panels Escape looks for (`0x452160`).
    fn rank(self) -> u8 {
        use moo3_client::saves::{Ask, Mode};
        match self {
            Self::Alarm(_) => 0,
            // The question about deleting. The development plans' panels
            // have a button of its name, `DelSaveR`.
            Self::Saves(p) if p.plans || p.ask == Some(Ask::Delete) => 1,
            Self::Saves(p) if p.mode == Mode::Load => 2,
            Self::Saves(_) => 3,
            Self::List => 4,
            Self::Options(_) => 5,
            Self::New => 6,
            Self::Quit => 7,
        }
    }
}

/// What Escape did ([`Hud::close_top`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Closed {
    /// It closed something.
    Yes,
    /// Something is up that it does not close.
    Dead,
    /// There was nothing to close.
    No,
}

/// What the left button is held down on that makes steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// A research or spending slider's arrow or track.
    Slider,
    /// A planet's funding slider's.
    Funds,
    /// An arrow of a WEAPONS count.
    Count,
    /// Any other arrow, or a scroll bar's track.
    Button,
}

/// Where a held button is ([`App::button_on`]).
#[derive(Debug, PartialEq)]
struct ButtonOn {
    screen: Option<String>,
    front: Option<std::mem::Discriminant<Front>>,
    setup: bool,
    note: Option<u32>,
    turn: u32,
    playing: bool,
}

/// What a click or key on the front screens asked the app for.
enum FrontAct {
    Menu(moo3_client::menu::Choice),
    Race(moo3_client::choose_race::Done),
    NewGame(moo3_client::new_game::Done),
    RacePicks(moo3_client::race_picks::Done),
    Credits(moo3_client::credits::Done),
    /// OK, QUIT on the end game screen.
    EndGame,
}

/// What is drawn over the map: the original's main screen (or another
/// layout) when the install is there, else a turn bar.
/// A star name as drawn: its words, colour, height and the scale's bits.
type LabelKey = (String, [u8; 3], u32, u32);

/// The galaxy map's fleet panel (`MainUI_Fleets_Panel`), opened by a
/// click on a ship picture: one empire's task forces at a star, or one
/// on a lane (plan 7.14, C5).
#[derive(Debug, Clone, PartialEq)]
struct FleetPanel {
    star: moo3_core::StarId,
    owner: EmpireId,
    /// Which of the empire's pictures there was clicked.
    place: FleetPlace,
    /// The task forces the picture stands for.
    forces: Vec<moo3_core::TaskForceId>,
    /// The picked lines, the player's own only: a click on a star sends
    /// them all.
    picked: Vec<moo3_core::TaskForceId>,
    /// Where the list's bar is, and the details'.
    bar: Bar,
    detail: Bar,
    /// Whether the map is after a star for them (`+0xdb`): from a pick
    /// until they are sent.
    aiming: bool,
    /// How far the player has dragged the panel.
    moved: panel_drag::Moved,
}

/// What came of a hot key ([`Hud::press_key`]).
#[derive(Debug, Clone, PartialEq)]
enum KeyDone {
    /// Nothing.
    Nothing,
    /// The turn is to end.
    EndTurn,
    /// What the window shows changed, and the order given with it.
    Shown(Option<Command>),
}

/// Where a ship picture on the galaxy map stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FleetPlace {
    /// Beside a star, in its owner's place there.
    Star,
    /// Beside a star, the player's own with orders to leave it.
    Leaving,
    /// On a lane, by the first task force it stands for.
    Lane(moo3_core::TaskForceId),
}

/// A ship picture on the galaxy map: where its middle is in the window,
/// and the task forces it stands for.
#[derive(Debug, Clone, PartialEq)]
struct FleetSpot {
    centre: [f32; 2],
    /// The point it belongs to, on the map.
    point: [f32; 3],
    /// How far that is from the point it belongs to.
    off: [f32; 2],
    star: moo3_core::StarId,
    owner: EmpireId,
    place: FleetPlace,
    forces: Vec<moo3_core::TaskForceId>,
    /// The last of five places at a star with more empires
    /// (`FleetIcon_Extended`).
    more: bool,
    /// How near it is ([`moo3_client::scene::depth_shade`]).
    shade: f32,
}

/// Where the empires' ship pictures stand round a star, in the empires'
/// order, across and down in the original's pixels, and where the
/// player's own that are to leave do (`0x570150`).
const FLEET_PLACES: [[f32; 2]; 5] = [
    [25.0, -25.0],
    [28.0, 0.0],
    [25.0, 25.0],
    [0.0, -28.0],
    [-25.0, 25.0],
];
const FLEET_LEAVES: [f32; 2] = [-25.0, -25.0];

/// How near the pointer must be to a star or a ship picture to be on it,
/// in the original's pixels (`0x567c00`).
const MAP_REACH: f32 = 16.0;

/// A star, the turn and the empires its panel lists.
type PanelCivs = (moo3_core::StarId, u32, Vec<main_screen::CivLine>);

/// The ship pictures `player` sees on the map, inside the window's
/// `lo`..`hi` (`0x566fd0`, `0x570150`): at a star one for each empire,
/// in the empires' order round it, the player's own with a route in
/// `queued` or already in a place of their own; and one for each empire's
/// task forces at one point of a lane, where they are. With more than five
/// empires at a star the fifth place stands for the rest. Task forces from
/// number `listed` up are not on the map yet ([`Hud::map_lists`]).
fn fleet_spots(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    listed: usize,
    camera: &Camera,
    (lo, hi): ([f32; 2], [f32; 2]),
) -> Vec<FleetSpot> {
    use moo3_client::scene;
    use std::collections::BTreeMap;
    type Forces = Vec<moo3_core::TaskForceId>;
    let leaving: std::collections::BTreeSet<_> = moo3_client::orders::planned_routes(state, queued)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut at_star: BTreeMap<(moo3_core::StarId, FleetPlace), BTreeMap<EmpireId, Forces>> =
        BTreeMap::new();
    // The point, the star left, the owner and its forces there.
    let mut on_lane: Vec<([f32; 3], moo3_core::StarId, EmpireId, Forces)> = Vec::new();
    let forces = scene::seen_task_forces(state, player).into_iter();
    for tf in forces.filter(|t| (t.id.0 as usize) < listed) {
        if let Some(at) = scene::on_lane(state, tf) {
            match on_lane
                .iter_mut()
                .find(|(p, _, o, _)| *p == at && *o == tf.owner)
            {
                Some((_, _, _, forces)) => forces.push(tf.id),
                None => on_lane.push((at, tf.star, tf.owner, vec![tf.id])),
            }
            continue;
        }
        let place = if player == Some(tf.owner) && leaving.contains(&tf.id) {
            FleetPlace::Leaving
        } else {
            FleetPlace::Star
        };
        let there = at_star.entry((tf.star, place)).or_default();
        there.entry(tf.owner).or_default().push(tf.id);
    }
    let (scale, _) = main_screen::fit(camera.viewport);
    let zoom = camera.zoom / scale.max(0.01);
    let mut out = Vec::new();
    let mut add = |at: [f32; 3], off: [f32; 2], star, owner, place, forces, more| {
        let (px, depth) = camera.project(at);
        if px[0] < lo[0] || px[1] < lo[1] || px[0] > hi[0] || px[1] > hi[1] {
            return;
        }
        let shade = scene::depth_shade(depth / scale.max(0.01), 300.0);
        let off = off.map(|v| v * shade * (zoom / 4.0).min(1.0) * scale);
        out.push(FleetSpot {
            centre: [px[0] + off[0], px[1] + off[1]],
            point: at,
            off,
            star,
            owner,
            place,
            forces,
            more,
            shade,
        });
    };
    for ((star, place), owners) in at_star {
        let Some(at) = scene::star_point(state, star) else {
            continue;
        };
        let crowd = owners.len() > FLEET_PLACES.len();
        for (i, (owner, forces)) in owners.into_iter().enumerate() {
            let off = match place {
                FleetPlace::Leaving => FLEET_LEAVES,
                _ => match FLEET_PLACES.get(i) {
                    Some(&off) => off,
                    None => break,
                },
            };
            let more = crowd && i + 1 == FLEET_PLACES.len();
            add(at, off, star, owner, place, forces, more);
        }
    }
    for (at, star, owner, forces) in on_lane {
        if let Some(&first) = forces.first() {
            let place = FleetPlace::Lane(first);
            add(at, [0.0; 2], star, owner, place, forces, false);
        }
    }
    out
}

/// The ship picture the window point `p` is on, the nearest, and how far
/// it is.
fn fleet_under(spots: Vec<FleetSpot>, p: [f32; 2], scale: f32) -> Option<(f32, FleetSpot)> {
    spots
        .into_iter()
        .map(|f| ((f.centre[0] - p[0]).hypot(f.centre[1] - p[1]), f))
        .filter(|(d, _)| *d <= MAP_REACH * scale)
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The task forces a fleet panel lists: those of the picture clicked that
/// are still there.
fn fleet_rows<'a>(state: &'a GameState, panel: &FleetPanel) -> Vec<&'a moo3_sim::fleet::TaskForce> {
    let lane = matches!(panel.place, FleetPlace::Lane(_));
    state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.active() && panel.forces.contains(&t.id))
        .filter(|t| lane || (t.star == panel.star && t.travel.is_none()))
        .collect()
}

/// The picked task forces among `rows`.
fn fleet_picked(
    rows: &[&moo3_sim::fleet::TaskForce],
    panel: &FleetPanel,
) -> Vec<moo3_core::TaskForceId> {
    let ids = rows.iter().map(|t| t.id);
    ids.filter(|id| panel.picked.contains(id)).collect()
}

/// How big the galaxy map draws a star picture, as a share of the
/// picture's own size on the 800 by 600 screen (`0x5688c0`): by the depth
/// of the star, `depth` window pixels towards the viewer
/// ([`scene::depth_shade`], range 300), and smaller still below 2 pixels a parsec. `zoom` is in
/// window pixels a parsec, in a window that scales that screen by
/// `screen`.
fn map_star_scale(depth: f32, zoom: f32, screen: f32) -> f32 {
    let screen = screen.max(0.01);
    let zoom = zoom / screen;
    let size = moo3_client::scene::depth_shade(depth / screen, 300.0);
    if zoom < 2.0 {
        size * zoom / 2.0
    } else {
        size
    }
}

/// How high the map writes a star's name (`0x90f2f4`), and how far its
/// foot is below the star with a picture `tall` pixels high drawn at
/// `size` of its own (`0x5688c0`).
const STAR_NAME: f32 = 12.0;
fn star_name_foot(tall: f32, size: f32) -> f32 {
    tall * (size - 0.4) * 0.5 + 15.0
}

/// How much of its own size a star picture gains under the pointer, at any
/// zoom (`0x90f2f0`), and how high its name is then (`0x90f224`). The name's
/// foot goes 15 below the larger picture's (`0x5688c0`).
const STAR_LIT: f32 = 0.4;
const STAR_LIT_NAME: f32 = 10.0;
fn star_lit_foot(tall: f32, size: f32) -> f32 {
    tall * size * 0.5 + 15.0
}

/// The fleet panel's layout and its parts.
const FLEET_PANEL: &str = "MainUI_Fleets_Panel";
const FLEET_ROW_TEMPLATE: &str = "MainUI_Fleet_Template";
const FLEET_LIST_BOX: &str = "TFrcsRct";
const FLEET_CLEAR: &str = "ClrTFAIR";
const FLEET_DISBAND: &str = "DsbndTFR";
/// Where the panel goes: its layout's own place on the map's rect
/// (`StarDspR`, at 2, 22), whichever ship picture was clicked
/// (`0x44cfc0`). The original's can then be dragged.
const FLEET_PANEL_AT: [f32; 2] = [2.0 + 15.0, 22.0 + 15.0];
/// A line of the task force list: the template's 32 high, with the
/// list's 5 between (`AUTOSTCK` spacing).
const FLEET_ROW: f32 = 37.0;
const FLEET_LINE: f32 = 32.0;
/// The list's box and its thumb, which the details' has the name of.
const FLEET_LIST_THUMB: &str = "TFrcsRct/TFrcsShk";

use moo3_client::planet_screen::Opener;
use moo3_client::sitrep::Link as SitrepLink;

struct Hud {
    /// The original game's saves folder, which LOAD GAME lists too.
    originals: Option<std::path::PathBuf>,
    assets: Option<Assets>,
    /// Fonts by file name, loaded when first used.
    fonts: HashMap<String, Option<moo3_client::image::Face>>,
    /// The map's star pictures by name, and the star names as drawn
    /// (by name, colour and scale), kept between frames.
    star_pictures: HashMap<String, Image>,
    star_labels: std::cell::RefCell<HashMap<LabelKey, Image>>,
    /// The department frame sliding open or shut, in the game's window
    /// (a screenshot shows screens open).
    slides: Option<moo3_client::slide::Slides>,
    movers: Movers,
    /// The map's stars, banners and ship pictures as last laid out, which
    /// go under its nebulae.
    stars: Vec<Placed>,
    /// The map's task force pictures by name (`HumNavIcon` ...), read
    /// once.
    nav_icons: std::cell::RefCell<HashMap<String, Option<Image>>>,
    /// The planets' balls on the star system screen and the planets list,
    /// by their map, its turn and their width.
    balls: std::cell::RefCell<HashMap<(Skin, usize, u32), Image>>,
    /// The game is played over a network.
    networked: bool,
    flag: Option<Image>,
    /// The flag and colour picked on CHOOSE PLAYER RACE.
    banner: moo3_sim::empire::Banner,
    /// The race picks confirmed on RACE PICKS, for that race choice.
    race_picks: Option<(u8, Vec<u32>)>,
    layout: Option<moo3_data::layout::Layout>,
    /// Whether the map shows the empires' borders.
    borders: bool,
    /// Whether `layout` is the main screen, filled with the game's numbers.
    main: bool,
    /// Every layout in the install, by lower-case name, for the screens
    /// the main screen opens.
    all: HashMap<String, moo3_data::layout::Layout>,
    /// The frame layout of the open screen.
    open: Option<String>,
    /// Where the layouts sit in the window: scale and top-left corner.
    fit: (f32, [f32; 2]),
    names: main_screen::Names,
    /// The star picked on the map.
    selected: Option<moo3_core::StarId>,
    /// The galaxy map's fleet panel, open on a ship picture.
    fleet_panel: Option<FleetPanel>,
    /// The panel being dragged.
    panel_held: Option<panel_drag::Held>,
    /// The ship picture under the pointer on the map, and the star under
    /// it while the fleet panel is open.
    map_fleet: Option<(moo3_core::StarId, EmpireId, FleetPlace)>,
    map_star: Option<moo3_core::StarId>,
    /// The star the map shows larger: the one last under the pointer.
    lit_star: Option<moo3_core::StarId>,
    /// Where the selected star's panel was last laid out (its origin), so
    /// that clicks find its parts.
    panel_at: std::cell::Cell<Option<[f32; 2]>>,
    /// The empires that panel lists, as they were when it opened: its star,
    /// the turn and the lines. The original writes them as it makes the panel
    /// (`0x56edc0`) and not again while it is up, so ships put in a task force
    /// meanwhile are not counted.
    panel_civs: std::cell::RefCell<Option<PanelCivs>>,
    /// Set when the TURN button was clicked; the app ends the turn.
    end_turn: bool,
    /// Interface sounds a click made besides its press (a panel opening).
    sounds: Vec<&'static str>,
    /// How the time display shows the time (`main_screen::TimeShown`).
    time_way: u8,
    /// In a timed game, the turn being timed and when it ends by itself.
    turn_clock: Option<(u32, std::time::Instant)>,
    /// A network turn is out: the waiting screen covers everything.
    waiting: bool,
    /// The empires whose players have ended this turn of a network game.
    ended: std::collections::BTreeSet<EmpireId>,
    /// The players the chat panel has already said are gone.
    left_said: std::collections::BTreeSet<EmpireId>,
    /// The players who came back, whose empires the next turn gives them.
    players_back: std::collections::BTreeSet<EmpireId>,
    /// Since when the chat panel's tab blinks, for a line that came while it
    /// was shut, and whether it is lit now.
    chat_blink: Option<std::time::Instant>,
    chat_lit: bool,
    /// The network game stopped: the box that says so is up.
    net_lost: bool,
    /// The player ended the game for the main menu: a network game is to
    /// be left, so that the computer takes the empire over.
    game_left: bool,
    /// With `waiting`: the turn is being played here, on its own thread
    /// (`Session::begin_turn`); the panel says the battles are resolving.
    playing: bool,
    /// Until when the combat scheduler's `waiting` panel shows "Resolving
    /// Remaining Space Combats" (`SCHWAIT0`): after a turn the player has no
    /// battle to schedule in (`0x47f840`), and after NEXT PHASE or CEDE ALL
    /// once the battles the player chose to see are done (`0x484c60`,
    /// `0x484d20`).
    resolving: Option<std::time::Instant>,
    /// A game is being opened ([`App::load`]): the turns of it played again,
    /// and how many there are to play.
    loading: Option<(usize, usize)>,
    /// The panel's words then: `SCHWAIT0`, `SCHWAIT1` after the
    /// bombardment phase or `SCHWAIT2` after the ground combat phase.
    resolving_what: (&'static str, &'static str),
    /// The main menu or CHOOSE PLAYER RACE, while up, and what a click on
    /// them asked for.
    front: Option<Front>,
    front_act: Option<FrontAct>,
    /// Every playable race, and the one QUICK GAME plays.
    race_list: moo3_client::choose_race::Races,
    /// The pages of CREDITS.
    credit_pages: Vec<moo3_client::credits::Page>,
    /// What START NEW GAME was last set to.
    game_choices: moo3_client::new_game::Choices,
    /// The MULTI-PLAYER SETUP screen, while it is up, and what its clicks
    /// asked for.
    setup: Option<moo3_client::setup::Setup>,
    setup_actions: Vec<moo3_client::setup::Action>,
    /// The SAVE GAME or LOAD GAME panel, while it is up, and what its
    /// clicks and keys asked for.
    saves: Option<moo3_client::saves::Panel>,
    save_acts: Vec<moo3_client::saves::Act>,
    /// The races' names, by their place in the race list.
    races: Vec<String>,
    /// The player's settings, the GAME OPTIONS screen while it is up, and
    /// how it was left.
    settings: moo3_client::options::Options,
    options: Option<moo3_client::options::Screen>,
    options_done: Option<moo3_client::options::Done>,
    /// The alarm clock or play time reminder's words while its box is
    /// up, the day of the year the alarm last rang, and when the play
    /// time reminder last came (or the game began).
    alarm_box: Option<String>,
    alarm_rung: Option<i32>,
    remind_from: Option<std::time::Instant>,
    /// When the combat scheduler came up and its time limit, if the
    /// options give it one.
    schedule_clock: Option<(std::time::Instant, moo3_client::scheduler::Clock)>,
    /// The space battles the player fought last turn, its side first, for
    /// the combat scheduler's finished rows.
    combat: Vec<moo3_sim::battle::BattleRecord>,
    /// The combat scheduler's rows for the turn's battles with the player
    /// in them, whether the screen is up, how far the player is on it, a
    /// new mission to play the turn again with, and the missions' names and
    /// the screen's other words.
    schedule: Vec<moo3_client::scheduler::Row>,
    /// How each weapon's shots look in a battle (`SCD_Effects`).
    shot_looks: Vec<moo3_data::rules::effects::WeaponEffect>,
    scheduling: bool,
    phase: moo3_client::scheduler::Phase,
    watch_only: bool,
    mission_out: Vec<Command>,
    /// The battles are a network turn's, which everyone goes through
    /// together: the player's steps to tell the host, and who has
    /// committed to what.
    shared: bool,
    steps_out: Vec<moo3_net::BattleStep>,
    committed: std::collections::BTreeSet<(moo3_net::Meeting, u8)>,
    /// The network game's own time limit for the scheduler, in seconds or
    /// -1: the host's option, until the player confirms their own
    /// (`0x4eadb0`, `0x455b70`).
    host_scheduler: Option<i32>,
    /// The bombardment phase, which follows once the scheduler is done.
    orbital: moo3_client::orbital::Orbital,
    /// The planet turning on ORBITAL ATTACK or in the ground battle's
    /// window, what is to be heard of it, and whether an attack there has
    /// stopped the music.
    siege: Option<(Siege, moo3_client::siege_globe::Globe)>,
    siege_cues: Vec<moo3_client::mixer::Cue>,
    siege_quiet: bool,
    /// The ground combat phase, which comes last.
    invasion: moo3_client::invasion::Invasion,
    mission_names: [String; 5],
    schedule_words: [String; 7],
    /// The battle being watched, over everything else, and which picture
    /// each planet has in one.
    battle: Option<moo3_client::battle_view::View>,
    /// The player may give orders in the battles shown: their turn was
    /// played here and can be played again.
    lead: bool,
    planet_pictures: Option<moo3_data::rules::PlanetPictures>,
    /// The ground battles' radio report lines (`RadioShowTags`).
    radio: moo3_data::rules::radio::RadioTables,
    /// The movie the last turn ended with for the player, not yet played
    /// ([`TurnReport::movie`]).
    turn_movie: Option<&'static str>,
    /// The ground battle window, while it is up, and the orders its READY
    /// gave (and other clicks that give more than one order).
    ground: Option<moo3_client::ground_window::Window>,
    ground_orders: Vec<Command>,
    /// Orders the last click took back.
    withdrawn: Vec<Command>,
    /// The ground force screen, while it is up.
    formation: Option<moo3_client::formation_window::Window>,
    /// The SHIP TASK FORCE screen, while it is up, and the size and mission
    /// last picked on it, which it opens on again.
    task_force: Option<moo3_client::task_force_window::Window>,
    task_force_last: (usize, usize),
    /// The GAME MENU's list is down.
    menu: bool,
    /// The Galactic Encyclopedia, while it is open, and its words (read
    /// from the display strings when it first opens).
    encyclopedia: Option<moo3_client::encyclopedia::Window>,
    /// Where its See Also links are, and the topic each opens.
    encyclopedia_links: std::cell::RefCell<Vec<(moo3_client::screen::Area, usize)>>,
    book: Option<moo3_client::encyclopedia::Book>,
    /// The last topic the encyclopedia showed, which it opens on again.
    encyclopedia_topic: Option<usize>,
    /// The pointer over the controls that have help text.
    help: moo3_client::help_text::Pointer,
    /// The hot key list is up, and the task force the `f` key showed last.
    hot_list: bool,
    hot_fleet: Option<moo3_core::TaskForceId>,
    /// How many task forces the map knows: those numbered from here up were
    /// put together since it last listed them ([`Hud::list_fleets`]).
    map_lists: usize,
    /// The turn whose new task forces the picks follow already.
    followed: Option<u32>,
    /// The panel asking whether to leave the game is up; `quit` is set
    /// when the player confirms it, for the window to close.
    confirm_exit: bool,
    /// GAME MENU's New Game... asks whether to end the current game
    /// (`0x44e400`, `MainUI_QuitCurrentGame_Panel`); CONFIRM goes back
    /// to the main menu.
    confirm_new: bool,
    /// RACE PICKS was opened from GAME MENU during a game: leaving it
    /// goes back to the game.
    picks_in_game: bool,
    /// The panels under the one that is up, the lowest first.
    under: Vec<Under>,
    /// How many panels the Master's note lies over.
    note_at: usize,
    /// The map's keys pressed while a panel hid it: seen when it shows
    /// again.
    unseen: Vec<moo3_client::hotkeys::HotKey>,
    /// `c` was pressed behind a panel, and does nothing any more until a
    /// planet screen opens or the turn ends (`0x9d9268`).
    colony_lost: bool,
    /// The `g` key closes panels until none is left (`0x9eb98b`).
    to_map: bool,
    /// The picks the player set the game in play up with, if CUSTOMIZE
    /// changed them.
    game_picks: Option<Vec<u32>>,
    /// The senate chamber's picture, 1 to 5: the original draws one at
    /// random when it sets up the foreign office (`0x43c425`, `rand() %
    /// 5 + 1`) and shows `pic_senateNN` in `OSenateR`.
    senate_picture: u8,
    /// The chat panel of a network game.
    chat: moo3_client::chat::Chat,
    /// Lines the player sent, for the network.
    chat_out: Vec<(moo3_net::Recipients, String)>,
    quit: bool,
    /// What changed in the last turn.
    sitrep: Vec<moo3_client::sitrep::Item>,
    /// The SitRep's filter boxes (`sitrep::FILTERS`), and how far its list
    /// is scrolled.
    sitrep_filters: u16,
    sitrep_bar: Bar,
    /// The links of the reports as last drawn, and where they lead.
    sitrep_links: std::cell::RefCell<Vec<(moo3_client::screen::Area, SitrepLink)>>,
    /// The empire screen's open policy panel, by index into
    /// `main_screen::POLICIES`, and the government shown in its box.
    policy: Option<usize>,
    government_pick: Option<u8>,
    /// The empire screen's tab (`dev_plans::TABS`), POLICIES until
    /// another is chosen, and the DEVELOPMENT PLANS tab's picks.
    empire_tab: usize,
    plan_picks: moo3_client::dev_plans::Picks,
    /// The finance screen's tab (`main_screen::FINANCE_TABS`), the ledger
    /// until another is chosen, and the budget tab's chosen policy.
    finance_tab: usize,
    budget_item: usize,
    /// The empire the victory overview analyses, once the player picks
    /// one.
    analysed: Option<EmpireId>,
    /// The shipyards' NEW DESIGN tab.
    new_design: main_screen::NewDesign,
    /// What was typed in the NAME box on CURRENT DESIGNS, with what was
    /// picked then: it changes no design, and goes with the next pick.
    current_name: Option<(main_screen::CurrentPicks, main_screen::NameBox)>,
    /// Whether the shipyards' design panel shows CURRENT DESIGNS rather
    /// than NEW DESIGN (as it opens, `0x90b084` set), and what CURRENT
    /// DESIGNS has picked.
    design_current: bool,
    current_picks: main_screen::CurrentPicks,
    /// How far CURRENT DESIGNS' list and the parts box are scrolled.
    designs_bar: Bar,
    parts_bar: Bar,
    /// SELECTED ITEM INFORMATION: the design and line it was scrolled at,
    /// and where its bar was; another pick starts at the top.
    item_info_bar: ((bool, usize, usize), Bar),
    /// The planets screen's primary and secondary sorts.
    planet_sort: [usize; 2],
    /// The planets screen's ticked filters, a bit each ([`main_screen::PLANET_FILTERS`]).
    planet_filters: u8,
    /// The planets screen's VIEW BY choice ([`main_screen::planet_view_words`]).
    planet_view: usize,
    /// How far the planets list is scrolled.
    planet_bar: scroll_bar::Lines,
    /// The planets list's picked line, for its buttons: star and orbit.
    planet_pick: Option<(usize, u8)>,
    /// The planets screen's LOCATION tab is open: a map of the galaxy
    /// over the lines (`Planets_Location`).
    planets_location: bool,
    /// The planets list's DETAILS choice ([`main_screen::PLANET_DETAILS`]).
    planet_details: usize,
    /// The planet whose build list is open (star, orbit), and the design
    /// picked in it.
    build_at: Option<(usize, u8)>,
    build_pick: Option<main_screen::BuildPick>,
    /// The build list's picked CURRENT BUILD ORDER entry.
    build_entry: Option<u8>,
    /// The technology screen shows its MATRIX tab, for this school.
    tech_matrix: bool,
    /// The planet the planet information screen shows.
    info_at: Option<(usize, u8)>,
    /// The planet whose figures a screen holds, and whether that is the star
    /// system's (see [`Hud::planet_loads`]).
    loaded: Option<((usize, u8), bool)>,
    /// The star system screen a double click on a star opens over the
    /// map (plan 7.12).
    system_view: Option<moo3_client::system_screen::SystemView>,
    /// How the planet information screen is set.
    planet: moo3_client::planet_screen::PlanetScreen,
    /// Whether the shipyards show their FLEETS tab, and what it picked.
    ship_fleets: bool,
    /// The victory screen's tab: 0 OVERVIEW, 1 HISTORY, 2 STATUS.
    victory_tab: usize,
    /// The drop-down box whose list is open, if one is.
    list_open: Option<open_list::OpenList>,
    /// The empire picked on its HISTORY tab, apart from the overview's:
    /// the player's own until one is.
    history_pick: Option<main_screen::Shown>,
    /// How the Victory screen's HISTORY tab is set.
    history: main_screen::HistoryView,
    /// Shift and Ctrl, which change what some arrows do.
    keys: winit::keyboard::ModifiersState,
    /// The size of Antaran expedition picked (`FLSZE`).
    expedition_size: usize,
    /// The scroll bar of the expeditions out.
    expedition_bar: Bar,
    fleet_picks: main_screen::FleetPicks,
    /// Whether the FLEETS tab was up when the screen was last drawn.
    fleets_up: bool,
    /// The foreign office shows its DIPLOMACY tab: this list, about this
    /// empire. The original keeps the tab between openings in a byte of
    /// its interface state (`+0x98` of `0x9d8d94`, field 8: 0 DIPLOMACY,
    /// 1 ORION SENATE, 2 FOREIGN MATRIX, read at `0x43bbc9`), which starts
    /// at 0 (`0x4b2d88`), so the screen first opens on DIPLOMACY.
    fo_diplomacy: bool,
    /// The DIPLOMACY tab: its in-box, a new exchange or their messages.
    fo_exchange: moo3_client::diplomacy_screen::Exchange,
    /// The click being handled is the second of a double click.
    double: bool,
    /// The empire whose messages VIEW INCOMING opened: its race's
    /// diplomatic theme plays until the foreign office closes
    /// (`0x434eb0`, `0x42fb30`).
    fo_theme: Option<EmpireId>,
    /// The foreign office shows its ORION SENATE tab, and what is open and
    /// scrolled there.
    fo_senate: bool,
    fo_bills: moo3_client::senate_screen::Tab,
    /// The FOREIGN MATRIX tab: the empire in its middle and what is open.
    fo_matrix: moo3_client::foreign_matrix::Matrix,
    /// The Personnel screen's tabs and picks.
    personnel: moo3_client::personnel::Picks,
    tech_school: usize,
    /// The RESEARCH tab's picked upcoming possibility and research item,
    /// by technology.
    tech_upcoming: Option<usize>,
    tech_item: Option<usize>,
    /// Where the bars of the RESEARCH tab's information pane, its RESEARCH
    /// ITEMS and the picked item's overview are.
    tech_info_bar: Bar,
    tech_items_bar: Bar,
    tech_overview_bar: Bar,
    /// The RESEARCH tab's own copy of the schools' shares, once an arrow
    /// has moved one: orders go out as the screen closes.
    tech_shares: Option<Vec<u8>>,
    /// The school line's slider the left button is held down on.
    tech_held: Option<moo3_client::school_slider::Held>,
    /// The budget tab's spending sliders.
    budget_sliders: BudgetSliders,
    /// Where its first slider row was drawn.
    budget_at: std::cell::Cell<Option<[f32; 2]>>,
    /// The empire whose technology the MATRIX shows (VIEW BY), the
    /// player's own at first.
    matrix_empire: Option<EmpireId>,
    /// Where the bar of the MATRIX's information is.
    matrix_info_bar: Bar,
    /// The technology picked in the MATRIX, and the matrix's first row
    /// shown when the player has scrolled it.
    matrix_pick: Option<usize>,
    matrix_scroll: Option<Bar>,
    /// The display strings, for the policies' descriptions.
    strings: Option<moo3_data::Strings>,
    /// The Master's notes (plan 5.10): every note in the install, the
    /// game's notes and what the player has seen, the screen last asked
    /// for its notes, the original's turn it was asked on, how far the
    /// box's text is scrolled, and whether the turn's sitrep waits for the
    /// box to close (manager `+8`). The box's shape as last drawn, for
    /// its clicks.
    note_list: Vec<moo3_data::rules::masters_notes::Note>,
    notes: moo3_sim::masters_notes::MastersNotes,
    notes_asked: Option<u8>,
    /// The screen that asked last (manager `+0x18`), for the `m` key, and
    /// the turn the galaxy map asked on: coming back to it asks nothing.
    notes_last: u8,
    notes_map: Option<i64>,
    notes_turn: i64,
    notes_bar: Bar,
    sitrep_waits: bool,
    /// Since when the SITREP button blinks, for a SitRep an election kept
    /// shut, and whether it was last drawn lit.
    sitrep_blink: Option<std::time::Instant>,
    sitrep_lit: bool,
    /// Since when the treasury is below 0 and flashes, and the step it was
    /// last drawn at.
    debt_since: Option<std::time::Instant>,
    debt_step: u128,
    notes_shape: std::cell::Cell<Option<moo3_client::masters_box::Shape>>,
}

/// The font file for a text style's font number: an index, from 0, into
/// the file list at the top of `fonts.txt` (condensed, bold condensed,
/// bold extended, extended, condensed). The names under it are not in the
/// same order: by them, number 4 would be a bold extended face, which
/// overflows every rect that asks for it; by the files it is the
/// condensed one, which fits. A number past the list takes the first.
fn font_file(table: &moo3_data::assets::FontTable, number: u8) -> String {
    table
        .files
        .get(usize::from(number))
        .or_else(|| table.files.first())
        .cloned()
        .unwrap_or_else(|| "EurostileLTStd-Cn.otf".to_owned())
}

/// How the original draws a text of `size` in `file`: a pixel of the em a
/// point (`0x75d470`), and an OpenType font's space at the font's default
/// width instead of its own, as its FreeType passes over the width of a
/// letter with nothing to draw (278 units in the condensed font, drawn as
/// 204).
fn spacing(file: &str, size: f32) -> Spacing {
    let file = file.to_ascii_lowercase();
    let space = [
        ("eurostileltstd-cn.otf", 204.0),
        ("eurostileltstd-boldex2.otf", 346.0),
        ("eurostileltstd-ex2.otf", 272.0),
    ];
    Spacing {
        em: size,
        space: space.iter().find(|(f, _)| *f == file).map(|(_, w)| *w),
        rounds: file.ends_with(".ttf"),
    }
}

/// Pictures from the install and text in its fonts.
struct InstallPainter<'a> {
    assets: &'a mut Assets,
    fonts: &'a mut HashMap<String, Option<moo3_client::image::Face>>,
    scale: f32,
}

impl InstallPainter<'_> {
    fn font(&mut self, file: &str) -> Option<&moo3_client::image::Face> {
        if !self.fonts.contains_key(file) {
            let f = self.assets.font(file).ok();
            self.fonts.insert(file.to_owned(), f);
        }
        self.fonts.get(file)?.as_ref()
    }
}

impl moo3_client::screen::Painter for InstallPainter<'_> {
    fn picture(&mut self, name: &str) -> Option<Image> {
        // `-mr` asks for the picture turned to point left (the planets
        // screen's habitability arrow, `pic_percentarrow-mr`).
        if let Some(base) = name.strip_suffix("-mr") {
            if let Some(p) = self.assets.picture_named(base) {
                return Some(p.turned_left());
            }
        }
        if let Some(p) = self.assets.picture_named(name) {
            return Some(p);
        }
        // `-m` mirrors a tile left to right, `-f` turns it upside down and
        // `-mf` does both (the technology screen's right-hand school box
        // `b3iii_2pb-m` and its CURRENT RESEARCH tab `b7iii_3_2pb-f`; the
        // port drew neither, so those panels showed dark).
        // `-l` and `-r` turn it a quarter left or right (the victory
        // screen's ANTARAN X'S box `b5v_1pb-l`, the Senate's bill box
        // `b5iii_1pb-l`, a scroll bar laid across, `pic_scrollbar_1pb-r`;
        // the port drew none of them, so the ANTARAN X'S box showed dark
        // where the original's is light blue, QA report v16).
        // `-i` turns its colours round (the build list's white lock,
        // `but_lock-i`).
        let (base, how) = name.rsplit_once('-')?;
        if how.is_empty()
            || !how
                .chars()
                .all(|c| matches!(c, 'm' | 'f' | 'l' | 'r' | 'i'))
        {
            return None;
        }
        let mut p = self.assets.picture_named(base)?;
        if how.contains('i') {
            p = p.inverted();
        }
        if how.contains('m') {
            p = p.mirrored();
        }
        if how.contains('f') {
            p = p.flipped();
        }
        if how.contains('l') {
            p = p.turned_left();
        }
        if how.contains('r') {
            p = p.turned_left().turned_left().turned_left();
        }
        Some(p)
    }

    fn text(&mut self, line: &str, style: &TextStyle) -> Option<Image> {
        let file = font_file(&self.assets.font_table, style.font);
        let spacing = spacing(&file, style.size);
        let scale = self.scale;
        let font = self.font(&file)?;
        let px = spacing.height(font) * scale;
        let colour = style.colour.unwrap_or([235, 235, 220]);
        Some(Image::from_spaced_text(
            font,
            px,
            Some(&spacing),
            line,
            colour,
        ))
    }

    fn measure(&mut self, line: &str, style: &TextStyle) -> Option<f32> {
        let file = font_file(&self.assets.font_table, style.font);
        let spacing = spacing(&file, style.size);
        let font = self.font(&file)?;
        Some(moo3_client::image::measured(font, &spacing, line))
    }

    fn sink(&mut self, style: &TextStyle) -> f32 {
        // A line stands a point size under its top (`0x72d240`).
        let file = font_file(&self.assets.font_table, style.font);
        let spacing = spacing(&file, style.size);
        let scale = self.scale;
        let Some(font) = self.font(&file) else {
            return 0.0;
        };
        let px = spacing.height(font) * scale;
        style.size - moo3_client::image::base_row(font, px) as f32 / scale
    }

    fn line_step(&mut self, style: &TextStyle) -> Option<f32> {
        // The bold condensed TrueType font's lines are a point apart in
        // the original: 14 at 14 point in GAME OPTIONS' "SITUATION REPORT
        // DISPLAYS / AT BEGINNING OF TURN:" and in Start New Game's race
        // blurb (rows 294 and 308; 422, 436 ... 534 in cthis's 800x600
        // screenshots, plan 7.14), where its drawn height gives 17.
        let file = font_file(&self.assets.font_table, style.font);
        file.to_ascii_lowercase()
            .ends_with(".ttf")
            .then_some(style.size)
    }

    fn scale(&self) -> f32 {
        self.scale
    }

    fn model(
        &mut self,
        file: &str,
        object: &str,
        display: &moo3_client::model::Display,
        size: [f32; 2],
    ) -> Option<Image> {
        self.assets.model(file, object, display, size, self.scale)
    }

    fn station(&mut self, file: &str, size: [f32; 2]) -> Option<Image> {
        self.assets.station(file, size, self.scale)
    }
}

/// Rows of text in columns across `area`, the first row as headings.
/// A screen's layout with its texts filled and its tables drawn.
fn content_pictures(
    layout: &moo3_data::layout::Layout,
    origin: [f32; 2],
    content: &main_screen::ScreenContent,
    painter: &mut InstallPainter<'_>,
) -> Vec<Placed> {
    let mut out = lay_out(layout, origin, &content.view, painter);
    let areas = moo3_client::screen::areas(layout, origin, &View::default());
    // The shipyards' parts have a row template and a scroll bar
    // ([`Hud::parts_lines`]).
    let shared = |t: &&main_screen::Table| t.rect != design_lists::PARTS.rect;
    for t in content.tables.iter().filter(shared) {
        if let Some(area) = areas.iter().find(|a| a.name == t.rect) {
            // The finance ledger has a row template of its own.
            let rows = moo3_client::ledger::rows(layout, area, t, painter);
            out.extend(rows.unwrap_or_else(|| table(painter, area, t)));
        }
    }
    out
}

/// What of `drawn` shows in `area`, from its top to its foot.
fn cut_to(drawn: Vec<Placed>, area: &moo3_client::screen::Area) -> impl Iterator<Item = Placed> {
    let lo = [f32::MIN, area.at[1]];
    let hi = [f32::MAX, area.at[1] + area.size[1]];
    drawn
        .into_iter()
        .filter_map(move |p| moo3_client::image::clipped(p, lo, hi))
}

/// The SAVE GAME or LOAD GAME panel's list box.
fn saves_list(panel: &moo3_data::layout::Layout) -> Option<moo3_client::screen::Area> {
    moo3_client::screen::areas(panel, [0.0, 0.0], &View::default())
        .into_iter()
        .find(|a| a.name == moo3_client::saves::LIST)
}

/// What a click on the Personnel screen hit ([`Hud::personnel_hit`]).
struct PersonnelHit {
    panel: String,
    name: String,
    opens: Option<String>,
    /// What was hit of the panel's lists.
    list: Option<personnel::Pressed>,
    /// Where the panel's rects are.
    parts: Vec<moo3_client::screen::Area>,
}

/// What a press on the Personnel screen does: its picks, and the orders
/// to give or take back. `None` when it is not the screen's.
fn personnel_press(
    office: &personnel::Office<'_>,
    p: &mut personnel::Picks,
    hit: &PersonnelHit,
    q: [f32; 2],
    double: bool,
    right: bool,
) -> Option<Vec<personnel::Act>> {
    use personnel::{List, Pressed};
    if p.menu {
        // A press anywhere closes the circles' list.
        if let Some(line) = office.menu(p, &hit.parts).and_then(|m| m.line_at(q)) {
            p.circle = line as u8 + 1;
        }
        p.menu = false;
        moo3_client::screen::set_pressed(moo3_client::dropdown::CLOSE);
        return Some(Vec::new());
    }
    match hit.list {
        Some(Pressed::Bar(list, bar)) => {
            p.put(list, bar);
            return Some(Vec::new());
        }
        Some(Pressed::Row(list, row)) => {
            office.pick(p, list, row);
            // A double click presses the list's button too.
            if !double {
                return Some(Vec::new());
            }
            return Some(match list {
                List::Council => office.dismiss(p),
                List::Training => office.delete(p),
                List::Agents => office.recall(p),
                List::Insert => {
                    p.inserting = false;
                    office.insert(p)
                }
                List::Spies => {
                    p.inserting = personnel::can_insert(office, p);
                    Vec::new()
                }
            });
        }
        None => {}
    }
    if hit.panel == personnel::SCREEN && p.press_about(&hit.parts, q) {
        return Some(Vec::new());
    }
    match (hit.name.as_str(), hit.opens.as_deref()) {
        (_, Some(personnel::LEADERS_TAB)) => p.open_leaders(),
        (_, Some(personnel::ESPIONAGE_TAB)) => p.open_espionage(),
        (_, Some(personnel::SPIES_TAB)) => personnel::open_spies(office.state, office.player, p),
        (_, Some(personnel::AGENTS_TAB)) => p.open_agents(),
        (_, Some(personnel::INSERTION)) => {
            p.inserting = !p.inserting && personnel::can_insert(office, p);
        }
        (personnel::INSERT, _) => {
            let acts = office.insert(p);
            // Greyed until an empire is picked.
            p.inserting = acts.is_empty();
            return Some(acts);
        }
        (personnel::CANCEL, _) => p.inserting = false,
        (personnel::DISMISS, _) => return Some(office.dismiss(p)),
        (personnel::RETIRE, _) => return Some(office.retire(p)),
        (personnel::CIRCLE_BOX, _) => p.menu = !right,
        (personnel::RECRUIT, _) => {
            p.checked = true;
            return Some(office.recruit(p));
        }
        (personnel::DELETE, _) => {
            p.checked = true;
            return Some(office.delete(p));
        }
        (personnel::RECALL, _) => return Some(office.recall(p)),
        // The panels over the screen take what falls on them.
        _ if [personnel::INSERTION, personnel::SPIES_TAB].contains(&hit.panel.as_str()) => {}
        _ => return None,
    }
    Some(Vec::new())
}

/// A rect's name on the Personnel screen: the original gives the leaders
/// tab's button none of its own.
fn hit_name(a: &moo3_client::screen::Area) -> String {
    if personnel::is_dismiss(a) {
        personnel::DISMISS.into()
    } else {
        a.name.clone()
    }
}

/// The fleet panel's list of `n` lines in its box. It scrolls by pixels
/// (`SCRRHOOK`), so a line half in the box shows cut.
fn fleet_fit(layout: &moo3_data::layout::Layout, n: usize) -> scroll_bar::Fit {
    let list = layout
        .nodes
        .iter()
        .find(|n| n.name.text() == FLEET_LIST_BOX);
    let tall = list.and_then(|n| n.size()).map_or(0.0, |s| s[1]);
    scroll_bar::Fit {
        room: tall,
        tall: (n as f32 * FLEET_ROW - (FLEET_ROW - FLEET_LINE)).max(0.0),
    }
}

/// The smaller panels on their way: AGENT INSERTION behind its tab, and
/// those that move in from an edge.
#[derive(Default)]
struct Movers {
    insertion: moo3_client::slide::Drawer<()>,
    menu: moo3_client::slide::Drawer<()>,
    chat: moo3_client::slide::Drawer<()>,
    trade: moo3_client::slide::Drawer<()>,
    /// The exchange as its trade pane last showed, for while that goes.
    traded: moo3_client::diplomacy_screen::Exchange,
}

impl Movers {
    /// How far in a panel from an edge is, while it moves.
    fn part(drawer: &moo3_client::slide::Drawer<()>) -> Option<f32> {
        drawer.way().map(|(_, way)| way)
    }
}

/// `pictures`, whose place at rest is `at` and `size`, moved by `by` and cut
/// to that place.
fn moved_in(
    pictures: Vec<Placed>,
    (at, size): moo3_client::slide::Place,
    by: [f32; 2],
) -> Vec<Placed> {
    let far = [at[0] + size[0], at[1] + size[1]];
    let cut = pictures.into_iter().filter_map(|mut p| {
        p.at = [p.at[0] + by[0], p.at[1] + by[1]];
        moo3_client::image::clipped(p, at, far)
    });
    cut.collect()
}

impl Hud {
    /// Moves every panel that slides on to `at`, and gives the sounds that
    /// makes. `speed` is the UI ANIMATION SPEED's.
    fn slide_on(
        &mut self,
        at: std::time::Instant,
        speed: f32,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Vec<&'static str> {
        use moo3_client::{planet_screen::tab_sound, slide};
        let mut sounds = Vec::new();
        self.fo_bills.step(at, speed);
        if self.open.as_deref() == Some(main_screen::PLANET_INFO) {
            sounds.extend(self.planet.step(at, speed));
        }
        // What is in a department waits until its frame is open.
        let framed = self.slides.as_ref().is_some_and(|s| s.moving());
        if self.new_design_open() && !framed {
            let done = design_panels::step(&mut self.new_design, at, speed);
            sounds.extend(done.map(tab_sound));
        }
        if self.spies_shown() && !framed {
            let want = self.personnel.inserting.then_some(((), slide::OPEN));
            let done = self.movers.insertion.step(want, at, speed).done;
            sounds.extend(done.map(tab_sound));
        } else {
            self.movers.insertion = Default::default();
        }
        let edge = slide::edge(speed);
        let menu = self.menu.then_some(((), 1.0));
        self.movers.menu.step(menu, at, edge);
        let chat = self.chat.open.then_some(((), 1.0));
        self.movers.chat.step(chat, at, edge);
        if self.fo_diplomacy && self.foreign_office_open() && !framed {
            let game = moo3_client::diplomacy_screen::Game {
                state,
                names: &self.names,
                player,
                queued,
            };
            let trades = self.fo_exchange.trades(&game);
            if trades {
                self.movers.traded = self.fo_exchange.clone();
            }
            let want = trades.then_some(((), 1.0));
            self.movers.trade.step(want, at, edge);
        } else {
            self.movers.trade = Default::default();
        }
        sounds
    }

    /// Puts every panel where it is going, for a picture.
    fn rest(&mut self, state: &GameState, player: Option<EmpireId>, queued: &[Command]) {
        let (now, off) = (std::time::Instant::now(), moo3_client::slide::speed(0));
        self.slide_on(now, off, state, player, queued);
        self.fo_bills.settle();
    }

    /// Whether anything that slides is on its way.
    fn sliding(&self) -> bool {
        let m = &self.movers;
        self.tabs_wait()
            || self.fo_bills.moving()
            || [&m.menu, &m.chat, &m.trade].iter().any(|d| d.moving())
    }

    /// Whether a panel is on its way out of its tab or back: no tab does
    /// anything until it is there (`0x736700`).
    fn tabs_wait(&self) -> bool {
        let planet = self.open.as_deref() == Some(main_screen::PLANET_INFO);
        self.slides.as_ref().is_some_and(|s| s.moving())
            || planet && self.planet.moving()
            || self.new_design_open() && self.new_design.slide.moving()
            || self.spies_shown() && self.movers.insertion.moving()
    }

    /// Whether the Personnel screen shows its LIST OF SPIES.
    fn spies_shown(&self) -> bool {
        self.open.as_deref() == Some("MainUI_LeadersPanel_Frame") && self.personnel.spy_list
    }

    /// The fleet panel while it shows: its layout, where it goes, its
    /// texts and button states, and its task forces.
    #[allow(clippy::type_complexity)]
    fn fleet_panel_parts<'a>(
        &'a self,
        state: &'a GameState,
        queued: &[Command],
    ) -> Option<(
        &'a moo3_data::layout::Layout,
        [f32; 2],
        View,
        Vec<&'a moo3_sim::fleet::TaskForce>,
    )> {
        let panel = self
            .fleet_panel
            .as_ref()
            .filter(|_| self.open.is_none() && self.system_view.is_none())?;
        let layout = self.all.get(&FLEET_PANEL.to_ascii_lowercase())?;
        let root = layout
            .roots()
            .next()
            .and_then(|r| r.position())
            .unwrap_or([0.0, 0.0]);
        let origin = [0, 1].map(|i| FLEET_PANEL_AT[i] - root[i]);
        let origin = panel_drag::moved(origin, panel.moved);
        let rows = fleet_rows(state, panel);
        let picked = fleet_picked(&rows, panel);
        let mut view = View::default();
        let owner = state
            .empire(panel.owner)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        view.texts.insert("CivNameR".into(), owner);
        // Details of one alone.
        let details = match picked[..] {
            [one] => fleet_box::details(state, &self.names, one, queued),
            _ => String::new(),
        };
        view.texts.insert("TFrcsLst".into(), details);
        // The details scroll in their box (the list above shares the
        // name, and has no lines of its own).
        view.scroll.insert("TFrcsLst".into(), panel.detail);
        let fit = fleet_fit(layout, rows.len());
        if !fit.fits() {
            panel.bar.show_thumb(FLEET_LIST_THUMB, fit, &mut view);
        }
        let can = fleet_box::buttons(state, &picked, queued);
        if can.marked {
            let words = self.names.strings.get("SYSREBND");
            let words = words.unwrap_or("CANCEL TASK FORCE DISBAND");
            view.texts.insert(FLEET_DISBAND.into(), words.into());
        }
        for (button, on) in [(FLEET_DISBAND, can.disband), (FLEET_CLEAR, can.clear)] {
            if !on {
                view.buttons.insert(button.into(), 3);
                view.colours
                    .insert(button.into(), moo3_client::system_screen::GREYED);
            }
        }
        Some((layout, origin, view, rows))
    }

    /// The fleet panel's pictures: the panel, then its task force lines
    /// (`MainUI_Fleet_Template`), the picked ones lit.
    fn fleet_panel_pictures(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let Some((layout, origin, view, rows)) = self.fleet_panel_parts(state, queued) else {
            return Vec::new();
        };
        let Some(panel) = self.fleet_panel.as_ref() else {
            return Vec::new();
        };
        let mut out = lay_out(layout, origin, &view, painter);
        let areas = moo3_client::screen::areas(layout, origin, &view);
        let template = self.all.get(&FLEET_ROW_TEMPLATE.to_ascii_lowercase());
        let (Some(list), Some(template)) =
            (areas.iter().find(|a| a.name == FLEET_LIST_BOX), template)
        else {
            return out;
        };
        let Some(root) = template.roots().next() else {
            return out;
        };
        let above = panel.bar.above(fleet_fit(layout, rows.len()));
        let heights = vec![FLEET_ROW; rows.len()];
        let mut lines = Vec::new();
        for (i, y) in scroll_bar::showing(&heights, above, list.size[1]) {
            let t = rows[i];
            let line = fleet_box::line(state, player, &self.names, t, queued);
            let icon = moo3_client::system_screen::MISSION_ICONS
                .get(usize::from(t.mission))
                .copied()
                .unwrap_or(moo3_client::system_screen::SYSTEM_SHIP_ICON);
            let mut view = View {
                unwrapped: true,
                ..View::default()
            };
            view.pictures.insert("TFrcIcnR".into(), icon.into());
            let lit = f32::from(u8::from(panel.picked.contains(&t.id)));
            view.fades.insert("TFrcInfo".into(), lit);
            for (rect, words) in [
                ("TFrcTxtR", line.name),
                ("TFrcTxtR#2", line.to),
                ("TFrcTxtR#3", line.turns),
            ] {
                view.texts.insert(rect.into(), words);
            }
            if let Some(c) = line.colour {
                view.colours.insert("TFrcTxtR".into(), c);
                for second in ["TFrcTxtR#2", "TFrcTxtR#3"] {
                    view.colours.insert(second.into(), [0; 3]);
                }
            }
            let at = [list.at[0], list.at[1] + y];
            lines.extend(moo3_client::screen::lay_out_node_at(
                template, root, at, &view, painter,
            ));
        }
        out.extend(scroll_bar::within(lines, list));
        out
    }

    /// A click on the fleet panel: a line picks its task force, the
    /// scroll arrows move the list, the buttons give their orders. Clicks
    /// elsewhere are not the panel's.
    fn fleet_panel_click(
        &mut self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(bool, Option<Command>)> {
        let (layout, origin, view, rows) = self.fleet_panel_parts(state, queued)?;
        let areas = moo3_client::screen::areas(layout, origin, &view);
        let inside = areas
            .iter()
            .find(|a| a.name == "TFrcComR")
            .is_some_and(|a| a.contains(q));
        if !inside {
            return None;
        }
        let ids: Vec<moo3_core::TaskForceId> = rows.iter().map(|t| t.id).collect();
        let fit = fleet_fit(layout, ids.len());
        let list = areas.iter().find(|a| a.name == FLEET_LIST_BOX).cloned();
        let hit = moo3_client::screen::hit(&areas, q).map(|a| a.name.clone());
        let picked = fleet_picked(&rows, self.fleet_panel.as_ref()?);
        let disabled = |b: &str| view.buttons.get(b) == Some(&3);
        let orders = match hit.as_deref() {
            Some(FLEET_DISBAND) if !disabled(FLEET_DISBAND) => {
                Some(fleet_box::disband(state, &picked, queued))
            }
            Some(FLEET_CLEAR) if !disabled(FLEET_CLEAR) => Some(fleet_box::clear(&picked)),
            _ => None,
        };
        if let Some(orders) = orders {
            self.ground_orders.extend(orders);
            if let Some(panel) = self.fleet_panel.as_mut() {
                panel.aiming = true;
            }
            return Some((true, None));
        }
        let info = areas.iter().find(|a| a.name == "TFrcInfo").cloned();
        if let (Some(info), Some(panel)) = (info, self.fleet_panel.as_mut()) {
            if info.contains(q) && q[0] >= info.at[0] + info.size[0] - 15.0 {
                let y = q[1] - info.at[1];
                panel.detail = moo3_client::screen::bar_pressed(y, "TFrcsLst", panel.detail);
                return Some((true, None));
            }
        }
        if let (Some(list), Some(panel)) = (list, self.fleet_panel.as_mut()) {
            if list.contains(q) {
                let x = q[0] - list.at[0];
                let y = q[1] - list.at[1];
                if x >= list.size[0] - 15.0 {
                    panel.bar = panel.bar.press(y, fit);
                } else if (y + panel.bar.above(fit)) % FLEET_ROW < FLEET_LINE {
                    let i = ((y + panel.bar.above(fit)) / FLEET_ROW) as usize;
                    // Only the player's own can be picked.
                    if let Some(&id) = ids.get(i).filter(|_| player == Some(panel.owner)) {
                        fleet_box::pick(&mut panel.picked, id, self.keys.control_key());
                        panel.aiming = !panel.picked.is_empty();
                        panel.detail = Bar::default();
                        moo3_client::screen::set_pressed(moo3_client::screen::LIST_PICK);
                    }
                }
            }
        }
        Some((true, None))
    }

    /// A click on star `to` while task forces are picked in the fleet
    /// panel (`0x44d290`): the orders that send them there along the lanes
    /// (Shift: on from where they were going). A click where they are drops
    /// their route, and one that has an order from the computer, is in
    /// retreat or is to be disbanded keeps them all where they are. `None`
    /// when none is picked, or they have been sent: the click then works as
    /// before.
    fn fleet_panel_send(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        to: moo3_core::StarId,
    ) -> Option<Vec<Command>> {
        let me = player?;
        let (_, _, _, rows) = self.fleet_panel_parts(state, queued)?;
        let panel = self.fleet_panel.as_ref()?;
        let chosen = fleet_picked(&rows, panel);
        if panel.owner != me || !panel.aiming || chosen.is_empty() {
            return None;
        }
        if chosen.iter().any(|id| fleet_box::held(state, *id, queued)) {
            return Some(Vec::new());
        }
        use moo3_client::orders::Way;
        let way = match (self.keys.control_key(), self.keys.shift_key()) {
            (true, _) => Way::Straight,
            (_, true) => Way::On,
            _ => Way::Lanes,
        };
        Some(moo3_client::orders::send_picked(
            state, me, &chosen, to, way, queued,
        ))
    }

    /// The picked task forces have been sent: the map is after no star for
    /// them until a line is picked again. Ones that are held never went.
    fn fleet_panel_sent(&mut self, state: &GameState, queued: &[Command]) {
        if let Some(panel) = self.fleet_panel.as_mut() {
            let held = |id: &moo3_core::TaskForceId| fleet_box::held(state, *id, queued);
            panel.aiming &= panel.picked.iter().any(held);
        }
    }

    /// The ship picture at window point `p`, unless a star is nearer.
    fn fleet_at(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        p: [f32; 2],
    ) -> Option<FleetSpot> {
        let (scale, _) = main_screen::fit(camera.viewport);
        let spots = fleet_spots(
            state,
            player,
            queued,
            self.map_lists,
            camera,
            main_screen::map_box(camera.viewport),
        );
        let (far, spot) = fleet_under(spots, p, scale)?;
        let star = moo3_client::scene::star_at(state, camera, p, MAP_REACH * scale)
            .and_then(|s| moo3_client::scene::star_point(state, s))
            .map(|at| camera.to_screen(at))
            .map(|at| (at[0] - p[0]).hypot(at[1] - p[1]));
        star.is_none_or(|d| far < d).then_some(spot)
    }

    /// The star a click at window point `p` picks: the nearest within
    /// reach, unless a ship picture is nearer.
    fn star_under(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        p: [f32; 2],
    ) -> Option<moo3_core::StarId> {
        if self.fleet_at(state, player, queued, camera, p).is_some() {
            return None;
        }
        let (scale, _) = main_screen::fit(camera.viewport);
        moo3_client::scene::star_at(state, camera, p, MAP_REACH * scale)
    }

    /// The pointer is at window point `p`, on the map itself if `free`: finds
    /// the ship picture or the star under it (`0x567c00`). Over a panel the
    /// star that was last lit stays so. Whether anything changed.
    fn point_map(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        p: [f32; 2],
        free: bool,
    ) -> bool {
        let (mut fleet, mut star, mut lit) = (None, None, self.lit_star);
        if free {
            fleet = self
                .fleet_at(state, player, queued, camera, p)
                .map(|f| (f.star, f.owner, f.place));
            lit = self.star_under(state, player, queued, camera, p);
            star = lit.filter(|_| self.fleet_panel.is_some());
        }
        let now = (fleet, star, lit);
        let changed = now != (self.map_fleet, self.map_star, self.lit_star);
        (self.map_fleet, self.map_star, self.lit_star) = now;
        changed
    }

    /// The turns the task forces picked in the open fleet panel need to the
    /// star under the pointer, for a click there: "ETA: 5 turn(s)", or
    /// "3 - 5" when they differ (`TFRCSETA`, `0x44d290`).
    fn arrival(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(moo3_core::StarId, String)> {
        let star = self.map_star?;
        let (_, _, _, rows) = self.fleet_panel_parts(state, queued)?;
        let sends = self.fleet_panel_send(state, player, queued, star)?;
        let chosen = fleet_picked(&rows, self.fleet_panel.as_ref()?);
        if chosen.iter().any(|id| fleet_box::held(state, *id, queued)) {
            return None;
        }
        let orders = [queued, &sends].concat();
        let (low, high) = moo3_client::orders::arrival(state, &chosen, &orders)?;
        let turns = if low == high {
            low.to_string()
        } else {
            format!("{low} - {high}")
        };
        let words = self.names.strings.get("TFRCSETA");
        let words = words.unwrap_or("ETA: %numTurns% turn(s)");
        Some((star, words.replace("%numTurns%", &turns)))
    }

    /// The routes the map draws: those of the player's task forces picked
    /// in the open fleet panel, or the way to the star under the pointer a
    /// click would send them (`0x44cd60`, `0x44d290`).
    fn routes(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
    ) -> Vec<moo3_client::scene::Route> {
        let Some((_, _, _, rows)) = self.fleet_panel_parts(state, queued) else {
            return Vec::new();
        };
        let Some(panel) = self
            .fleet_panel
            .as_ref()
            .filter(|p| player == Some(p.owner) && p.aiming)
        else {
            return Vec::new();
        };
        let mut orders = queued.to_vec();
        if let Some(star) = self.map_star {
            let send = self.fleet_panel_send(state, player, queued, star);
            orders.extend(send.into_iter().flatten());
        }
        let planned = moo3_client::orders::planned_routes(state, &orders);
        let picked = fleet_picked(&rows, panel);
        // Several show a way only when it is the same for all (`0x44c0a0`).
        let way = |id: &moo3_core::TaskForceId| planned.iter().find(|p| p.0 == *id).map(|p| &p.1);
        if picked.iter().any(|id| way(id) != way(&picked[0])) {
            return Vec::new();
        }
        let spots = fleet_spots(
            state,
            player,
            queued,
            self.map_lists,
            camera,
            ([f32::MIN; 2], [f32::MAX; 2]),
        );
        picked
            .into_iter()
            .filter_map(|id| {
                let spot = spots.iter().find(|s| s.forces.contains(&id));
                let off = spot.map_or([0.0; 2], |s| s.off);
                moo3_client::scene::Route::of(state, id, &planned, off)
            })
            .collect()
    }

    /// Opens the fleet panel for the ship picture at window point `p`,
    /// if there is one, all the player's own lines picked.
    fn open_fleet_panel(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        p: [f32; 2],
    ) -> bool {
        let spot = self.fleet_at(state, player, queued, camera, p);
        self.hot_fleet = None;
        let Some(spot) = spot else {
            return false;
        };
        // The press found no star, so the picked one is let go (`0x567c00`).
        self.pick_star(state, None);
        self.show_fleet(spot, player);
        true
    }

    /// Opens the fleet panel for the ship picture `spot`, which the keys
    /// go on from (`+0xd0`). The one that stands for several empires is
    /// none's.
    fn show_fleet(&mut self, spot: FleetSpot, player: Option<EmpireId>) {
        self.hot_fleet = spot.forces.first().copied().filter(|_| !spot.more);
        let mine = player == Some(spot.owner);
        // The open panel shows the other ships where it is (`0x44cfc0`).
        let moved = self.fleet_panel.as_ref().map_or([0; 2], |p| p.moved);
        self.fleet_panel = Some(FleetPanel {
            moved,
            star: spot.star,
            owner: spot.owner,
            place: spot.place,
            picked: if mine {
                spot.forces.clone()
            } else {
                Vec::new()
            },
            aiming: mine && !spot.forces.is_empty(),
            forces: spot.forces,
            bar: Bar::default(),
            detail: Bar::default(),
        });
    }

    /// `player`'s next ship picture on the map, or the one before
    /// (`0x570f60`, `0x571020`), from the one shown last, whoever's: those
    /// on lanes come first, then star by star the player's own that are to
    /// leave and the empires' in their order.
    fn next_fleet(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        back: bool,
    ) -> Option<FleetSpot> {
        use moo3_client::hotkeys::step;
        let all = ([f32::NEG_INFINITY; 2], [f32::INFINITY; 2]);
        let mut spots = fleet_spots(state, player, queued, self.map_lists, camera, all);
        spots.sort_by_key(|s| match s.place {
            FleetPlace::Lane(_) => None,
            place => Some((s.star, place != FleetPlace::Leaving, s.owner)),
        });
        let mut at = self
            .hot_fleet
            .and_then(|t| spots.iter().position(|s| s.forces.contains(&t)));
        for _ in 0..spots.len() {
            at = step(at, spots.len(), back);
            let spot = &spots[at?];
            if player == Some(spot.owner) && !spot.more {
                return Some(spot.clone());
            }
        }
        None
    }
}

/// The star system screen's ECONOMICS panel, dragged `by`.
fn system_economics<'a>(
    g: &moo3_client::planet_screen::Game<'a>,
    by: panel_drag::Moved,
) -> Option<moo3_client::planet_screen::SystemPanel<'a>> {
    use moo3_client::system_screen as sys;
    let at = panel_drag::moved(sys::AREA_AT, by);
    moo3_client::planet_screen::system_panel(g, sys::ECONOMICS, at)
}

/// Where the system panel's layout goes so that its root lands on
/// `SYSTEM_PANEL_AT`.
fn system_panel_origin(layout: &moo3_data::layout::Layout) -> [f32; 2] {
    let root = layout
        .roots()
        .next()
        .and_then(|r| r.position())
        .unwrap_or([0.0, 0.0]);
    let at = main_screen::SYSTEM_PANEL_AT;
    [at[0] - root[0], at[1] - root[1]]
}

/// The name of a player who gave none on the command line.
const PLAYER_NAME: &str = "Player";

/// `word` and a number from 0 to 9999, from the clock: what the original calls
/// a player with no `defaultNetworkName` (`Name`, `0x4f15e0`) and a new network
/// game (`GAME`, `0x4ef840`).
fn numbered(word: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let n = now.map_or(0, |d| d.subsec_micros() % 10_000);
    format!("{word}{n}")
}

/// MULTI-PLAYER SETUP for the player `name`, its address boxes filled
/// with the last address used (`lastIPAddress`, `0x4f19e0`) and its relay
/// box with the last relay. Without a name from the command line, the last
/// one used, or a made-up one: "Player", which the port once gave everyone, is
/// none. The machine's own names (account, computer) are never used, as the
/// other players would see them.
fn setup_screen(name: &str) -> moo3_client::setup::Setup {
    let kept = moo3_client::options::Options::load(&moo3_client::options::path());
    let name = match kept.network_name.as_str() {
        _ if name != PLAYER_NAME => name.to_owned(),
        "" | PLAYER_NAME => numbered("Name"),
        last => last.to_owned(),
    };
    moo3_client::setup::Setup::new(&name, &numbered("GAME"))
        .with_address(&kept.last_ip_address)
        .with_relay(&kept.relay)
}

/// Keeps the address in the setup screen's boxes as `lastIPAddress`, as
/// the original does on BACK (`0x4efdf0`) and REQUEST JOIN (`0x4f0350`),
/// the relay's, and the player's name.
fn keep_address(setup: &moo3_client::setup::Setup) {
    let (address, relay) = (setup.address_kept(), setup.relay.text.trim());
    let path = moo3_client::options::path();
    let mut kept = moo3_client::options::Options::load(&path);
    let name = if setup.hosting || setup.panel == Some(moo3_client::setup::Panel::Create) {
        setup.player_name.text.trim()
    } else {
        setup.your_name.text.trim()
    };
    if kept.last_ip_address != address || kept.relay != relay || kept.network_name != name {
        kept.network_name = name.to_owned();
        kept.last_ip_address = address;
        kept.relay = relay.to_owned();
        if let Err(e) = kept.save(&path) {
            eprintln!("moo3-client: {e}");
        }
    }
}

/// Whether a game opens on its home star ([`open_view`]): a new one does,
/// and the program's first. One loaded later keeps the map where it was last
/// (`0x4514c0` keeps the view, `0x450220` puts it back while `0x9eba0f` is
/// set, which only a new game clears: `0x4542f0`).
fn opens_on_home(new: bool, seen: bool) -> bool {
    new || !seen
}

/// The map's view when a game opens: the original centres it on the
/// player's home star at [`moo3_client::camera::OPENING_ZOOM`] pixels a
/// parsec of its 800 by 600 screen, which the window shows at
/// [`main_screen::fit`]'s scale. With no player or home star, the whole
/// galaxy.
fn open_view(camera: &mut Camera, scene: &Scene, state: &GameState, player: Option<EmpireId>) {
    let home = player
        .and_then(|id| state.empire(id))
        .and_then(|e| e.home)
        .and_then(|star| moo3_client::scene::star_point(state, star));
    match (home, scene.bounds) {
        (Some(home), _) => camera.open_on([home[0], home[1]]),
        (None, Some((lo, hi))) => camera.fit(lo, hi),
        (None, None) => {}
    }
}

/// A credits page's lines in their rect at `at` ([`credits::lay_out`]).
fn credit_lines(
    painter: &mut InstallPainter<'_>,
    at: [f32; 2],
    page: &moo3_client::credits::Page,
) -> Vec<Placed> {
    use moo3_client::credits::{lay_out, Kind};
    use moo3_client::screen::{Align, Painter};
    let style = |kind: Kind| TextStyle {
        words: String::new(),
        key: None,
        size: if kind == Kind::Dots { 12.0 } else { 14.0 },
        font: if kind == Kind::Dots { 0 } else { 1 },
        align: Align::Left,
        valign: Align::Left,
        wrap: false,
        breaks: false,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        colour: None,
    };
    let k = painter.scale();
    let mut measure = |words: &str, kind: Kind| {
        let st = style(kind);
        let step = painter.line_step(&st);
        let image = painter.text(if words.is_empty() { " " } else { words }, &st);
        let (w, h) = image.map_or((0.0, 0.0), |i| (i.width as f32 / k, i.height as f32 / k));
        [if words.is_empty() { 0.0 } else { w }, step.unwrap_or(h)]
    };
    let pieces = lay_out(page, &mut measure);
    let mut out = Vec::new();
    for p in pieces {
        let Some(mut image) = painter.text(&p.words, &style(p.kind)) else {
            continue;
        };
        if p.kind == Kind::Dots {
            let w = ((p.width * k) as u32).min(image.width);
            image = image.crop(0, 0, w, image.height);
        }
        let size = [image.width as f32 / k, image.height as f32 / k];
        out.push(Placed {
            image,
            at: [at[0] + p.at[0], at[1] + p.at[1]],
            size,
        });
    }
    out
}

/// How [`table`] writes the list at `rect`: headings in the buttons' font,
/// rows in the condensed one.
fn row_style(rect: &str, heading: bool) -> TextStyle {
    use moo3_client::screen::Align;
    TextStyle {
        words: String::new(),
        key: None,
        size: if heading { 8.0 } else { 11.0 },
        font: if heading { 2 } else { 1 },
        align: Align::Left,
        valign: Align::Centre,
        wrap: false,
        breaks: false,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        // The setup screen's lists sit on pale panels.
        colour: matches!(
            rect,
            moo3_client::setup::MESSAGES | main_screen::FLEET_SHIPS
        )
        .then_some(moo3_client::screen::TYPED_TEXT),
    }
}

/// `lines` broken between words to fit `room`, by how wide `width` says words
/// are.
fn wrapped(lines: &[String], room: f32, mut width: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        let mut now = String::new();
        for word in line.split_whitespace() {
            let longer = format!("{now} {word}");
            if now.is_empty() {
                word.clone_into(&mut now);
            } else if width(&longer) <= room {
                now = longer;
            } else {
                out.push(std::mem::replace(&mut now, word.to_owned()));
            }
        }
        out.push(now);
    }
    out
}

fn table(
    painter: &mut InstallPainter<'_>,
    area: &moo3_client::screen::Area,
    t: &main_screen::Table,
) -> Vec<Placed> {
    use main_screen::{LINE, TOP};
    use moo3_client::screen::Painter;
    // A table with no headings starts with its first row.
    let headings = (!t.headings.is_empty()).then_some(&t.headings);
    let rows = headings.into_iter().chain(&t.rows);
    let k = painter.scale();
    let mut out = Vec::new();
    for (i, row) in rows.enumerate() {
        let y = area.at[1] + f32::from(t.gap) + TOP + LINE * i as f32;
        // The chat panel's three rows end a pixel under its list.
        let over = f32::from(u8::from(t.rect == moo3_client::chat::MESSAGES));
        if y + LINE > area.at[1] + area.size[1] + over {
            break;
        }
        let style = row_style(t.rect, i == 0 && headings.is_some());
        let x_of = |col: u16| area.at[0] + 8.0 + f32::from(col) / 1000.0 * (area.size[0] - 16.0);
        for (c, (cell, col)) in row.iter().zip(&t.columns).enumerate() {
            if let Some(mut image) = painter.text(cell, &style) {
                // A cell's words stop short of the next column, when
                // that has words of its own.
                let x = x_of(*col);
                let next_used = row.get(c + 1).is_some_and(|w| !w.is_empty());
                if let (Some(&next), true) = (t.columns.get(c + 1), next_used) {
                    let room = ((x_of(next) - x - 2.0).max(0.0) * k) as u32;
                    if image.width > room {
                        image = image.crop(0, 0, room, image.height);
                    }
                }
                let size = [image.width as f32 / k, image.height as f32 / k];
                out.push(Placed {
                    image,
                    at: [x, y],
                    size,
                });
            }
        }
    }
    out
}

impl Hud {
    /// `layout` names a layout to draw; with none, the main screen is.
    /// The screens, with the player's `flag` (1 to 38) for the turn bar.
    fn load(install: Option<&moo3_data::Install>, flag: u8, layout: Option<&str>) -> Hud {
        let mut assets = install.and_then(|i| Assets::open(i).ok());
        let flag = assets.as_mut().and_then(|a| {
            a.picture(&format!("Graphics/Player Flags/pflag{flag:02}_cr.png"))
                .ok()
        });
        if let Some(rows) = install
            .and_then(|i| i.rules().ok())
            .map(|r| moo3_data::rules::player_colours(&r))
            .filter(|rows| !rows.is_empty())
        {
            moo3_client::scene::set_palette(&rows);
        }
        if let Some(a) = assets.as_mut() {
            let pictures: Vec<_> = (1..=moo3_client::nebula::PICTURES)
                .filter_map(|i| a.picture(&format!("Graphics/Junk/TestNebula{i}.png")).ok())
                .collect();
            moo3_client::nebula::set_pictures(pictures);
        }
        // The map's star pictures, by name (`scene::star_picture`).
        let mut star_pictures = HashMap::new();
        if let Some(a) = assets.as_mut() {
            for n in (1..=9).map(|i| format!("StarTest{i}")) {
                if let Ok(p) = a.picture(&format!("Graphics/Junk/{n}.png")) {
                    star_pictures.insert(n, p);
                }
            }
            if star_pictures.len() == 9 {
                moo3_client::scene::use_star_pictures();
            }
        }
        if let Some(a) = assets.as_mut() {
            let pictures: Vec<_> = (1..=moo3_client::dust::PICTURES)
                .filter_map(|i| a.picture(&format!("Graphics/Junk/FlotsamTest{i}.png")).ok())
                .collect();
            moo3_client::dust::set_pictures(pictures);
        }
        let name = layout.unwrap_or(main_screen::LAYOUT);
        let mut all = HashMap::new();
        if let Some(files) = install.and_then(|i| Assets::layouts(i).ok()) {
            for (_, file) in files {
                for l in file.layouts {
                    all.entry(l.name.to_ascii_lowercase()).or_insert(l);
                }
            }
        }
        let layout = if name.eq_ignore_ascii_case("none") {
            None
        } else {
            let l = all.get(&name.to_ascii_lowercase()).cloned();
            if l.is_none() && install.is_some() {
                eprintln!("no screen layout called {name}");
            }
            l
        };
        let strings = install.and_then(|i| i.strings("English").ok());
        let mut names = install
            .and_then(|i| i.rules().ok())
            .and_then(|r| moo3_data::rules::tech::load(&r).ok())
            .map(|t| main_screen::Names::from_tech(&t))
            .unwrap_or_default();
        if let Some(s) = &strings {
            names = names.with_strings(s);
            let types = install
                .and_then(|i| i.rules().ok())
                .and_then(|r| moo3_data::rules::sitrep::load(&r).ok())
                .unwrap_or_default();
            moo3_client::sitrep::load_names(&mut names, &types, s);
            names.diplo = install
                .and_then(|i| i.rules().ok())
                .map(|r| moo3_data::rules::diplo_words::load(&r))
                .unwrap_or_default();
        }
        let race_list = install
            .and_then(moo3_client::choose_race::Races::load)
            .unwrap_or_default();
        let credit_pages = install
            .and_then(|i| i.credits().ok())
            .map(|t| moo3_client::credits::pages(&t))
            .unwrap_or_default();
        let races = (0..=u8::MAX)
            .map(|c| race_list.title(c).unwrap_or_default())
            .collect();
        Hud {
            originals: install.map(|i| i.root().join("SaveGameFiles")),
            assets,
            fonts: HashMap::new(),
            star_pictures,
            star_labels: Default::default(),
            slides: None,
            movers: Movers::default(),
            stars: Vec::new(),
            nav_icons: Default::default(),
            balls: Default::default(),
            networked: false,
            flag,
            borders: false,
            main: layout
                .as_ref()
                .is_some_and(|l| l.name == main_screen::LAYOUT),
            layout,
            all,
            open: None,
            selected: None,
            fleet_panel: None,
            panel_held: None,
            map_fleet: None,
            map_star: None,
            lit_star: None,
            panel_at: Default::default(),
            panel_civs: Default::default(),
            end_turn: false,
            sounds: Vec::new(),
            time_way: 0,
            turn_clock: None,
            waiting: false,
            ended: Default::default(),
            left_said: Default::default(),
            players_back: Default::default(),
            chat_blink: None,
            chat_lit: false,
            net_lost: false,
            game_left: false,
            playing: false,
            resolving: None,
            loading: None,
            shared: false,
            steps_out: Vec::new(),
            committed: Default::default(),
            host_scheduler: None,
            resolving_what: main_screen::RESOLVING_SPACE,
            front: None,
            front_act: None,
            race_list,
            banner: Default::default(),
            race_picks: None,
            credit_pages,
            game_choices: moo3_client::new_game::Choices::load(&moo3_client::new_game::path()),
            setup: None,
            setup_actions: Vec::new(),
            saves: None,
            save_acts: Vec::new(),
            races,
            settings: moo3_client::options::Options::default(),
            options: None,
            options_done: None,
            alarm_box: None,
            alarm_rung: None,
            remind_from: None,
            schedule_clock: None,
            combat: Vec::new(),
            schedule: Vec::new(),
            shot_looks: install
                .and_then(|i| i.rules().ok())
                .and_then(|r| moo3_data::rules::effects::load(&r).ok())
                .unwrap_or_default(),
            scheduling: false,
            phase: Default::default(),
            watch_only: false,
            mission_out: Vec::new(),
            siege: None,
            siege_cues: Vec::new(),
            siege_quiet: false,
            orbital: Default::default(),
            invasion: Default::default(),
            schedule_words: moo3_client::scheduler::WORDS.map(|(tag, plain)| {
                let word = strings.as_ref().and_then(|s| s.get(tag));
                word.unwrap_or(plain).to_owned()
            }),
            mission_names: moo3_client::scheduler::MISSION_TAGS.map(|(tag, plain)| {
                strings
                    .as_ref()
                    .and_then(|s| s.get(tag))
                    .unwrap_or(plain)
                    .trim()
                    .to_owned()
            }),
            lead: false,
            battle: None,
            planet_pictures: install
                .and_then(|i| i.rules().ok())
                .and_then(|r| moo3_data::rules::PlanetPictures::load(&r)),
            radio: install
                .and_then(|i| i.rules().ok())
                .map(|r| moo3_data::rules::radio::load(&r))
                .unwrap_or_default(),
            turn_movie: None,
            ground: None,
            ground_orders: Vec::new(),
            withdrawn: Vec::new(),
            formation: None,
            task_force: None,
            task_force_last: (0, 0),
            menu: false,
            encyclopedia: None,
            encyclopedia_links: Default::default(),
            book: None,
            encyclopedia_topic: None,
            help: Default::default(),
            hot_list: false,
            hot_fleet: None,
            map_lists: usize::MAX,
            followed: None,
            confirm_exit: false,
            confirm_new: false,
            picks_in_game: false,
            under: Vec::new(),
            note_at: 0,
            unseen: Vec::new(),
            colony_lost: false,
            to_map: false,
            game_picks: None,
            senate_picture: (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos())
                % 5) as u8
                + 1,
            chat: Default::default(),
            chat_out: Vec::new(),
            quit: false,
            sitrep: Vec::new(),
            sitrep_filters: moo3_client::sitrep::ALL_FILTERS,
            sitrep_bar: Bar::default(),
            sitrep_links: Default::default(),
            policy: None,
            government_pick: None,
            empire_tab: 0,
            plan_picks: moo3_client::dev_plans::Picks::default(),
            finance_tab: 0,
            budget_item: 0,
            analysed: None,
            new_design: Default::default(),
            current_name: None,
            design_current: false,
            current_picks: main_screen::CurrentPicks::default(),
            designs_bar: Bar::default(),
            parts_bar: Bar::default(),
            item_info_bar: ((false, 0, 0), Bar::default()),
            planet_sort: [0, 0],
            planet_filters: 0,
            planet_view: 0,
            planet_bar: Default::default(),
            planet_pick: None,
            planets_location: false,
            planet_details: 0,
            build_at: None,
            build_pick: None,
            build_entry: None,
            tech_matrix: false,
            info_at: None,
            loaded: None,
            system_view: None,
            planet: Default::default(),
            ship_fleets: false,
            victory_tab: 0,
            list_open: None,
            history_pick: None,
            history: Default::default(),
            keys: Default::default(),
            expedition_size: 0,
            expedition_bar: Bar::default(),
            fleet_picks: main_screen::FleetPicks::default(),
            fleets_up: false,
            fo_diplomacy: true,
            fo_exchange: Default::default(),
            double: false,
            fo_theme: None,
            fo_senate: false,
            fo_matrix: Default::default(),
            personnel: moo3_client::personnel::Picks::first(),
            fo_bills: Default::default(),
            tech_school: 0,
            tech_upcoming: None,
            tech_info_bar: Bar::default(),
            tech_items_bar: Bar::default(),
            tech_overview_bar: Bar::default(),
            tech_shares: None,
            tech_held: None,
            budget_sliders: Default::default(),
            budget_at: Default::default(),
            matrix_empire: None,
            matrix_info_bar: Bar::default(),
            matrix_pick: None,
            matrix_scroll: None,
            tech_item: None,
            strings,
            note_list: install
                .and_then(|i| i.rules().ok())
                .map(|r| moo3_data::rules::masters_notes::load(&r))
                .unwrap_or_default(),
            notes: Default::default(),
            notes_asked: None,
            notes_last: 0,
            notes_map: None,
            notes_turn: 1,
            notes_bar: Bar::default(),
            sitrep_waits: false,
            sitrep_blink: None,
            sitrep_lit: false,
            debt_since: None,
            debt_step: 0,
            notes_shape: std::cell::Cell::new(None),
            fit: (1.0, [0.0, 0.0]),
            names,
        }
    }

    /// Opens CHOOSE PLAYER RACE on race `choice`, the empire named `name`.
    fn open_race_screen(&mut self, choice: u8, name: &str) {
        self.open_race_screen_for(choice, name, false);
    }

    /// The same, for a network game when `multiplayer`.
    fn open_race_screen_for(&mut self, choice: u8, name: &str, multiplayer: bool) {
        let races = self.race_list.clone();
        let screen = moo3_client::choose_race::Screen::new(races, choice, name, multiplayer)
            .with_banner(self.banner);
        self.front = Some(Front::Race(Box::new(screen)));
    }

    /// Opens RACE PICKS for race `choice` and the empire `name`, on the
    /// picks confirmed before for that race if any.
    fn open_race_picks(&mut self, choice: u8, name: &str) {
        let Some(card) = self.race_list.card(choice).cloned() else {
            return;
        };
        let picks = self.picks_for(choice);
        let book = self.race_list.book.clone();
        let screen = moo3_client::race_picks::Screen::new(card, book, picks, name);
        self.front = Some(Front::RacePicks(Box::new(screen)));
    }

    /// The picks confirmed for race `choice`, if any.
    /// QUICK GAME (`0x42e9b0`): with the last single-player game's
    /// setup kept (the original's `quickgame.dat`, read by `0x454f80`),
    /// its race and empire name to start again at once, with its flag,
    /// colour and picks set; with none, CHOOSE PLAYER RACE opens, as for
    /// NEW GAME.
    fn quick_game(&mut self) -> Option<(u8, String)> {
        let q = self
            .game_choices
            .quick
            .clone()
            .filter(|q| self.race_list.card(q.race).is_some());
        let Some(q) = q else {
            self.open_race_screen(0, "");
            return None;
        };
        self.banner = moo3_sim::empire::Banner {
            flag: q.flag,
            colour: q.colour,
        };
        self.race_picks = q.picks.clone().map(|p| (q.race, p));
        let name = if q.name.trim().is_empty() {
            self.race_list.title(q.race).unwrap_or_default()
        } else {
            q.name.clone()
        };
        Some((q.race, name))
    }

    /// Remembers the race the person plays (race choice `race`) for the
    /// main menu's picture, in the settings' `lastRacePlayed`, as the
    /// original does when a game starts (`0x454c40`) and as it is played
    /// (`tGameStatePlayingGame_v3`, `0x4d0140`).
    fn remember_race(&mut self, race: u8) {
        let Some(n) = self
            .race_list
            .card(race)
            .and_then(|c| moo3_client::menu::race_number(&c.picture))
        else {
            return;
        };
        self.settings.last_race_played = n;
        // From the file, so settings not loaded here are kept.
        let path = moo3_client::options::path();
        let mut kept = moo3_client::options::Options::load(&path);
        if kept.last_race_played != n {
            kept.last_race_played = n;
            if let Err(e) = kept.save(&path) {
                eprintln!("moo3-client: {e}");
            }
        }
    }

    fn picks_for(&self, choice: u8) -> Option<Vec<u32>> {
        self.race_picks
            .as_ref()
            .filter(|(c, _)| *c == choice)
            .map(|(_, p)| p.clone())
    }

    /// Opens START NEW GAME for race `choice` and the empire `name`.
    fn open_new_game(&mut self, choice: u8, name: &str) {
        let Some(card) = self.race_list.card(choice).cloned() else {
            return;
        };
        let strings = self.strings.as_ref();
        let lists = |k: &str| strings?.list(k).map(<[String]>::to_vec);
        let screen =
            moo3_client::new_game::Screen::new(self.game_choices.clone(), card, name, &lists);
        self.front = Some(Front::NewGame(Box::new(screen)));
    }

    /// The front screen's layout and view.
    fn front_view(&self) -> Option<(moo3_data::layout::Layout, View)> {
        let (name, view) = match self.front.as_ref()? {
            Front::Menu => {
                let lit = moo3_client::screen::lit_name();
                (
                    moo3_client::menu::LAYOUT,
                    moo3_client::menu::content(self.settings.last_race_played, lit.as_deref()),
                )
            }
            Front::Race(s) => (s.layout(), s.content()),
            Front::NewGame(s) => (moo3_client::new_game::LAYOUT, s.content()),
            Front::RacePicks(s) => (moo3_client::race_picks::LAYOUT, s.content()),
            // The page's picture is drawn with its lines, faded.
            Front::Credits(_) => (moo3_client::credits::LAYOUT, {
                let mut view = self.credits_content().0.view;
                view.pictures.remove(moo3_client::credits::PICTURE);
                view
            }),
            Front::End(s) => (moo3_client::end_game::LAYOUT, s.view(&self.names)),
        };
        let layout = self.all.get(&name.to_ascii_lowercase())?.clone();
        let mut view = view;
        if let Some(Front::RacePicks(s)) = self.front.as_ref() {
            // The pick lists' thumbs go where the lists are scrolled.
            let parts = moo3_client::screen::areas(&layout, [0.0, 0.0], &view);
            s.thumbs(&parts, &mut view);
        }
        Some((layout, view))
    }

    /// The end game screen, for how the game ended.
    fn open_end_game(
        &mut self,
        ending: moo3_client::end_game::Ending,
        before: &GameState,
        state: &GameState,
        me: EmpireId,
    ) {
        let s = moo3_client::end_game::Screen::new(ending, before, state, me, &self.names);
        self.front = Some(Front::End(Box::new(s)));
        self.history = main_screen::HistoryView {
            all: true,
            ..Default::default()
        };
        self.history_pick = None;
    }

    /// Out of the end game screen, to the main menu; the game is over.
    fn leave_end(&mut self) {
        self.front = Some(Front::Menu);
        self.game_left = true;
        self.history = Default::default();
        self.history_pick = None;
    }

    /// The end game screen's HISTORY box while it is open: the box, the
    /// power graph's panel in it, where that goes and what it shows.
    #[allow(clippy::type_complexity)]
    fn end_history(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<(
        &moo3_data::layout::Layout,
        &moo3_data::layout::Layout,
        [f32; 2],
        main_screen::ScreenContent,
    )> {
        use moo3_client::end_game;
        if !matches!(&self.front, Some(Front::End(s)) if s.history) {
            return None;
        }
        let find = |name: &str| self.all.get(&name.to_ascii_lowercase());
        let (outer, panel) = (
            find(end_game::HISTORY)?,
            find(main_screen::VICTORY_TABS[0])?,
        );
        let at = moo3_client::screen::areas(outer, [0.0, 0.0], &View::default())
            .into_iter()
            .find(|a| a.name == end_game::HISTORY_AT)?
            .at;
        let me = main_screen::shown_empire(state, player)?;
        let them = self.history_pick.unwrap_or(main_screen::Shown::Empire(me));
        let mut content = main_screen::victory_history(state, me, them, &self.names, &self.history);
        history_bars(&self.history, panel, at, state, me, &mut content.view);
        Some((outer, panel, at, content))
    }

    /// What the end game screen draws over its layout: the other empires'
    /// rows, and HISTORY's box.
    fn end_pieces(
        &self,
        s: &moo3_client::end_game::Screen,
        parts: &[moo3_client::screen::Area],
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::end_game;
        let mut out = Vec::new();
        let row = self.all.get(&end_game::ROW.to_ascii_lowercase());
        let list = parts.iter().find(|a| a.name == end_game::LIST);
        if let (Some(row), Some(list)) = (row, list) {
            for (v, down) in s.rows(&self.names) {
                let at = [list.at[0], list.at[1] + down];
                out.extend(lay_out(row, at, &v, painter));
            }
        }
        if let Some((outer, panel, at, content)) = self.end_history(state, player) {
            let view = &content.view;
            // The box takes every click.
            moo3_client::screen::cover();
            out.extend(lay_out(outer, [0.0, 0.0], &View::default(), painter));
            out.extend(content_pictures(panel, at, &content, painter));
            out.extend(self.history_graph(panel, at, view, state, player, painter));
            out.extend(self.history_rows(panel, at, view, state, player, painter));
        }
        out
    }

    /// RACE PICKS' option panel for the selected pick: its layout, view
    /// and corner, over `PckOptsR`.
    fn race_picks_panel(
        &self,
        s: &moo3_client::race_picks::Screen,
        areas: &[moo3_client::screen::Area],
    ) -> Option<(moo3_data::layout::Layout, View, [f32; 2])> {
        let (name, view) = s.panel();
        let layout = self.all.get(&name.to_ascii_lowercase())?.clone();
        let at = areas
            .iter()
            .find(|a| a.name == moo3_client::race_picks::OPTIONS)?
            .at;
        Some((layout, view, at))
    }

    /// What RACE PICKS draws over its layout: both lists' rows, from
    /// their templates, and the option panel.
    fn race_picks_pieces(
        &self,
        s: &moo3_client::race_picks::Screen,
        layout: &moo3_data::layout::Layout,
        view: &View,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::race_picks::ROW_TEMPLATE;
        use moo3_client::screen::{areas, child_named, lay_out_node_at};
        let parts = areas(layout, [0.0, 0.0], view);
        let mut out = Vec::new();
        let templates = [
            child_named(layout, "RPcksLst", ROW_TEMPLATE),
            child_named(layout, "PicksLst", ROW_TEMPLATE),
        ];
        for row in s.rows(&parts) {
            let Some(template) = templates[usize::from(row.current)] else {
                continue;
            };
            let mut v = View::default();
            v.texts.insert(ROW_TEMPLATE.into(), row.words.clone());
            v.texts
                .insert(format!("{ROW_TEMPLATE}#2"), row.cost.clone());
            // The pick list's template lights the pick shown across the
            // row; the other rows go without its picture (no such picture
            // draws none).
            let lit = if row.lit { "c4white_semi" } else { "" };
            v.pictures.insert(ROW_TEMPLATE.into(), lit.into());
            let (lo, hi) = ([f32::MIN, row.cut[0]], [f32::MAX, row.cut[1]]);
            let drawn = lay_out_node_at(layout, template, row.at, &v, painter);
            let cut = |p| moo3_client::image::clipped(p, lo, hi);
            out.extend(drawn.into_iter().filter_map(cut));
        }
        if let Some((panel, v, at)) = self.race_picks_panel(s, &parts) {
            out.extend(lay_out(&panel, at, &v, painter));
        }
        out
    }

    /// What CREDITS shows now, and how opaque the page is.
    fn credits_content(&self) -> (main_screen::ScreenContent, f32) {
        let seconds = match &self.front {
            Some(Front::Credits(opened)) => opened.elapsed().as_secs_f32(),
            _ => 0.0,
        };
        let shown = moo3_client::credits::shown_at(&self.credit_pages, seconds);
        let alpha = shown.map_or(0.0, |(_, a)| a);
        (moo3_client::credits::content(shown.map(|(p, _)| p)), alpha)
    }

    /// The battle being watched, filling the window, with its numbers, its
    /// countdown and the command panel.
    fn battle_pictures(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        window: [f32; 2],
    ) -> Vec<Placed> {
        let (scale, at) = main_screen::fit(window);
        let panel = self.battle_panel(player);
        let up = self.settings.control_shelf_up;
        let (Some(view), Some(assets)) = (&mut self.battle, &mut self.assets) else {
            return Vec::new();
        };
        // Past a size, drawn smaller and stretched: it is drawn by the
        // processor.
        let less = (window[0] / 1920.0).max(window[1] / 1200.0).max(1.0);
        let size = window.map(|v| (v / less).round().max(1.0) as u32);
        let mut out = vec![Placed {
            image: view.draw(assets, &self.shot_looks, size, scale / less),
            at: [0.0, 0.0],
            size: window,
        }];
        let mut painter = InstallPainter {
            assets,
            fonts: &mut self.fonts,
            scale,
        };
        if self.settings.damage_text {
            let size = moo3_client::battle_view::NUMBER_POINTS;
            for (words, at, colour, opaque) in view.numbers(window, scale) {
                if let Some(mut p) = line(&mut painter, &words, size, [0.0; 2], Some(colour)) {
                    p.size = p.size.map(|v| v * scale);
                    p.at = [at[0] - p.size[0] / 2.0, at[1]];
                    p.fade(opaque);
                    out.push(p);
                }
            }
        }
        let strings = self.strings.as_ref();
        let mut placed = battle_panel::clock(&self.all, view, strings, &mut painter);
        // The original has no pause; the port's says so.
        if view.paused {
            let middle = [main_screen::WIDTH / 2.0, 18.0];
            placed.extend(line(&mut painter, "PAUSED", 12.0, middle, None));
        }
        if panel {
            let shelf = battle_panel::pictures(&self.all, up, view, state, strings, &mut painter);
            placed.extend(shelf);
        }
        for mut p in placed {
            p.at = [p.at[0] * scale + at[0], p.at[1] * scale + at[1]];
            p.size = p.size.map(|v| v * scale);
            out.push(p);
        }
        out
    }

    /// The combat scheduler, over the whole window.
    fn schedule_pictures(&self, state: &GameState, painter: &mut InstallPainter) -> Vec<Placed> {
        use moo3_client::scheduler as sch;
        let mut out = Vec::new();
        let layout = |name: &str| self.all.get(&name.to_ascii_lowercase());
        let (Some(screen), Some(entry)) = (layout(sch::LAYOUT), layout(sch::ENTRY)) else {
            return out;
        };
        let time = self.clock_shown();
        let phase = &self.phase;
        let shown = sch::Screen {
            combats: phase.combats,
            time,
            rows: self.schedule.len(),
            first: phase.first,
            done: self.schedule.iter().all(|r| r.done),
        };
        // Nothing of the map shows round the screen.
        out.push(self.blackout());
        let content = sch::screen_content(shown, &self.schedule_words);
        out.extend(content_pictures(screen, [0.0, 0.0], &content, painter));
        let rows = self.schedule.iter().enumerate();
        for (place, (i, row)) in rows.skip(phase.first).take(sch::SHOWN).enumerate() {
            let (layout_of, (content, names)) = if row.done {
                let record = self.battle_of(row);
                (
                    layout(sch::RESULT),
                    sch::result_content(state, row, record, &self.schedule_words),
                )
            } else {
                let names = &self.mission_names;
                let content = if row.progress {
                    let (key, plain) = sch::IN_PROGRESS;
                    let words = self.names.strings.get(key).unwrap_or(plain);
                    sch::progress_content(state, row, names, words)
                } else {
                    sch::row_content(state, row, names)
                };
                (Some(entry), content)
            };
            let Some(entry) = layout_of else {
                continue;
            };
            let origin = sch::row_origin(place);
            out.extend(content_pictures(entry, origin, &content, painter));
            out.extend(self.name_pictures(entry, origin, names, painter));
            if let Some(l) = layout(sch::OUTLINE).filter(|_| i == phase.picked) {
                out.extend(lay_out(
                    l,
                    sch::outline_origin(place),
                    &View::default(),
                    painter,
                ));
            }
        }
        if phase.asking {
            out.extend(self.cede_question(painter));
        }
        out
    }

    /// Black over the whole window, in layout coordinates.
    fn blackout(&self) -> Placed {
        let (scale, at) = self.fit;
        let mut image = Image::new(1, 1);
        image.rgba = vec![0, 0, 0, 255];
        Placed {
            image,
            at: at.map(|v| -v / scale),
            size: [
                main_screen::WIDTH + 2.0 * at[0] / scale,
                main_screen::HEIGHT + 2.0 * at[1] / scale,
            ],
        }
    }

    /// The battle a scheduler's row is for, if one was fought.
    fn battle_of(
        &self,
        row: &moo3_client::scheduler::Row,
    ) -> Option<&moo3_sim::battle::BattleRecord> {
        let of = |b: &&moo3_sim::battle::BattleRecord| {
            b.star == row.battle.star && b.side_of(row.against).is_some()
        };
        self.combat.iter().find(of)
    }

    /// A click on the combat scheduler.
    fn schedule_click(&mut self, q: [f32; 2], state: &GameState) {
        use moo3_client::scheduler::{self as sch, Click};
        if self.phase.asking {
            if let Some(yes) = moo3_client::question::answer(q) {
                self.phase.asking = false;
                if yes {
                    self.cede_all();
                }
            }
            return;
        }
        let Some(click) = sch::click(q, &self.schedule, self.phase.first) else {
            return;
        };
        // Whatever is pressed on a row picks it (`0x484940`).
        if let Click::Mode(i, _) | Click::Mission(i, _) | Click::Commit(i) | Click::Row(i) = click {
            self.phase.picked = i;
        }
        match click {
            Click::Mode(i, mode) => {
                self.schedule[i].mode = mode;
                if self.schedule[i].committed {
                    self.commit_shared(i);
                }
            }
            Click::Mission(i, b) => {
                let row = &self.schedule[i];
                if let Some(&m) = row.missions.get(b).filter(|&&m| m != row.mission()) {
                    self.mission_out.push(Command::BattleMission {
                        star: row.battle.star,
                        against: row.against,
                        mission: m,
                    });
                }
            }
            Click::Commit(i) => self.commit_battle(i, state),
            Click::Row(_) => {}
            Click::Scroll(down) => self.scroll_schedule(if down { 1 } else { -1 }),
            Click::CedeAll => {
                if self.schedule.iter().any(|r| !r.done) {
                    self.cede_all();
                }
            }
            // NEXT PHASE (`0x484c60`) asks about battles still open.
            Click::NextPhase => {
                if self.schedule.iter().all(|r| r.done) {
                    self.end_phase();
                } else {
                    self.phase.asking = true;
                }
            }
        }
    }

    /// The scheduler's list, `by` rows on.
    fn scroll_schedule(&mut self, by: i64) {
        let most = self
            .schedule
            .len()
            .saturating_sub(moo3_client::scheduler::SHOWN);
        let first = self.phase.first as i64 + by;
        self.phase.first = first.clamp(0, most as i64) as usize;
    }

    /// A row's COMMIT (`0x483a40`): a ceded battle is finished at once; one
    /// to watch or control opens, and uses up one of the turn's combats.
    fn commit_battle(&mut self, i: usize, state: &GameState) {
        use moo3_client::scheduler::{self as sch, Mode};
        if self.shared {
            // The first to watch or control cedes those above it.
            let shown = self.schedule[i].mode != Mode::Cede;
            if shown && !self.phase.ceded {
                for above in 0..i {
                    let row = &mut self.schedule[above];
                    if !row.done && !row.committed {
                        row.mode = Mode::Cede;
                        self.commit_shared(above);
                    }
                }
            }
            if shown && !self.schedule[i].committed {
                self.phase.ceded |= i > 0;
                self.phase.combats = self.phase.combats.map(|n| n.saturating_sub(1));
            }
            return self.commit_shared(i);
        }
        if !sch::commit(&mut self.schedule, i, !self.phase.ceded) {
            return;
        }
        self.phase.ceded |= i > 0;
        self.phase.combats = self.phase.combats.map(|n| n.saturating_sub(1));
        self.open_battle(i, state);
        let row = &self.schedule[i];
        // The turn is played again with it: whoever controls the battle has
        // their side wait for orders, and either way it runs to the whole
        // combat timer. What opens here is the battle as it was until then.
        let part = Command::TakePart {
            star: row.battle.star,
            against: row.against,
            control: row.mode == Mode::Control,
            at: 0,
        };
        // Called off: there is nothing to see.
        if self.battle.is_none() {
            self.close_battle();
        } else {
            self.mission_out.push(part);
        }
    }

    /// Row `i`'s battle takes the screen, if there is one to see.
    fn open_battle(&mut self, i: usize, state: &GameState) {
        let row = &self.schedule[i];
        self.watch_only = row.mode == moo3_client::scheduler::Mode::Watch;
        self.battle = self.battle_of(row).and_then(|b| {
            moo3_client::battle_view::View::new(state, b, self.planet_pictures.as_ref())
                .map(|v| v.seen_by(self.phase.me, self.phase.timer))
                .map(|v| v.detailed(state, self.settings.lists[5]))
        });
        self.phase.showing = Some(i);
        self.scheduling = false;
    }

    /// Tells the host how the player takes part in row `i`'s battle. It
    /// starts once everyone in it has committed ([`Hud::battle_news`]).
    fn commit_shared(&mut self, i: usize) {
        use moo3_client::scheduler::Mode;
        use moo3_net::{BattleStep, Meeting, TakesPart};
        let row = &mut self.schedule[i];
        row.committed = true;
        let part = match row.mode {
            Mode::Cede => TakesPart::Cede,
            Mode::Watch => TakesPart::Watch,
            Mode::Control => TakesPart::Control,
        };
        let step = BattleStep::Commit(Meeting::of(&row.battle), part);
        self.steps_out.push(step);
    }

    /// What the host tells of a network turn's space battles.
    fn battle_news(&mut self, news: &moo3_net::BattleNews, state: &GameState) {
        use moo3_net::{BattleNews, Meeting};
        let at = |rows: &[moo3_client::scheduler::Row], m: &Meeting| {
            rows.iter().position(|r| Meeting::of(&r.battle) == *m)
        };
        match news {
            BattleNews::Committed(m, e) => {
                self.committed.insert((*m, *e));
                let Some(i) = at(&self.schedule, m) else {
                    return;
                };
                let row = &mut self.schedule[i];
                // In progress once every friend has committed (`0x4836c0`);
                // the computer's have from the start.
                let mut side = row.battle.sides[row.side].iter();
                row.progress = side.all(|&id| {
                    let person =
                        |e: &&moo3_sim::Empire| e.controller == moo3_sim::empire::Controller::Human;
                    let committed = |e: u8| self.committed.contains(&(*m, e));
                    state.empire(id).filter(person).is_none()
                        || u8::try_from(id.0).is_ok_and(committed)
                });
            }
            BattleNews::Started(m, who) => {
                let Some(i) = at(&self.schedule, m) else {
                    return;
                };
                self.schedule[i].progress = true;
                let me = self.phase.me.and_then(|e| u8::try_from(e.0).ok());
                if self.scheduling && me.is_some_and(|e| who.contains(&e)) {
                    self.phase.asking = false;
                    self.open_battle(i, state);
                    if self.battle.is_none() {
                        self.close_battle();
                    }
                }
            }
            BattleNews::Settled(m) => {
                if let Some(i) = at(&self.schedule, m) {
                    self.schedule[i].done = true;
                }
            }
            BattleNews::GroundCommitted(l, e) => {
                if let Some(row) = self.invasion.row_at(l.star, l.orbit) {
                    row.committed.push(EmpireId((*e).into()));
                }
            }
            BattleNews::GroundOver(l) => {
                if let Some(row) = self.invasion.row_at(l.star, l.orbit) {
                    row.done = true;
                }
                self.ground_fought(state);
            }
            BattleNews::PhaseOver => {}
        }
    }

    /// Tells the others the player has committed to the ground battle on a
    /// planet, in a network game.
    fn commit_ground(&mut self, battle: Option<moo3_net::Landing>) {
        if let Some(l) = battle.filter(|_| self.shared) {
            self.steps_out.push(moo3_net::BattleStep::CommitGround(l));
        }
    }

    /// The scheduler's time limit in seconds, or -1: a network game's, else
    /// the player's own option.
    fn scheduler_limit(&self) -> i32 {
        self.host_scheduler.unwrap_or(self.settings.scheduler)
    }

    /// The network turn's phase `phase` comes, for a player with something
    /// to do in it.
    fn enter_phase(&mut self, phase: u8) {
        self.waiting = false;
        self.resolving_what = match phase {
            0 => main_screen::RESOLVING_SPACE,
            1 => main_screen::RESOLVING_BOMBARDMENTS,
            _ => main_screen::RESOLVING_GROUND,
        };
        match phase {
            0 if !self.schedule.is_empty() => self.schedule_up(),
            1 => self.orbital.up = !self.orbital.rows.is_empty(),
            2 => self.ground_phase_up(),
            _ => {}
        }
    }

    /// Whether the player is still at something in the network turn's phase.
    fn at_phase(&self, phase: u8) -> bool {
        match phase {
            0 => self.scheduling || self.battle.is_some(),
            1 => self.orbital.up,
            2 => self.invasion.up || self.ground.is_some(),
            _ => false,
        }
    }

    /// Takes a network turn's battles off the screen.
    fn leave_battles(&mut self) {
        self.shared = false;
        self.scheduling = false;
        self.schedule.clear();
        self.steps_out.clear();
        self.mission_out.clear();
        self.committed.clear();
        self.combat.clear();
        self.battle = None;
        self.orbital = Default::default();
        self.invasion = Default::default();
        self.ground = None;
    }

    /// The last turn as it now turns out, without closing what is open: the
    /// battle watched goes on from where it was in the battle as it now goes.
    fn turn_again(&mut self, session: &Session, report: &TurnReport) {
        let (open, waits, news) = (self.open.clone(), self.sitrep_waits, self.sitrep_news());
        let blink = self.sitrep_blink;
        let (scheduling, phase) = (self.scheduling, self.phase.clone());
        let resolving = self.resolving;
        let orbital = std::mem::take(&mut self.orbital);
        let invasion = std::mem::take(&mut self.invasion);
        let ground = self.ground.take();
        self.turn_done(session, report);
        if let Some(me) = session.player {
            self.orbital = moo3_client::orbital::Orbital::new(&report.attacks, me, &orbital);
            self.invasion = moo3_client::invasion::Invasion::new(&report.ground, me, &invasion);
            self.ground = ground;
            self.ground_fought(&session.state);
        }
        // The SitRep is as it was left, unless its news came or went with
        // the battle.
        if news == self.sitrep_news() {
            self.open = open;
            self.sitrep_waits = waits;
            self.sitrep_blink = blink;
        }
        self.scheduling = scheduling;
        self.phase = phase;
        self.resolving = resolving;
        let Some(old) = self.battle.take() else {
            return;
        };
        let star = old.star();
        let record = self.combat.iter().find(|b| b.star == star);
        let pictures = self.planet_pictures.as_ref();
        let new =
            record.and_then(|b| moo3_client::battle_view::View::new(session.view(), b, pictures));
        let new = new.map(|v| v.detailed(session.view(), self.settings.lists[5]));
        if let Some(mut new) = new {
            new.carry(&old);
            self.battle = Some(new);
        }
    }

    /// CEDE CONTROL AND COMMIT ALL REMAINING BATTLES (`0x484d20`), pressed,
    /// answered to NEXT PHASE's question, or when the scheduler's time or
    /// the turn's combats run out.
    fn cede_all(&mut self) {
        self.end_phase();
    }

    /// The space phase is over: "Resolving Remaining Space Combats" shows
    /// while the others' battles resolve.
    fn end_phase(&mut self) {
        self.scheduling = false;
        self.schedule.clear();
        self.combat.clear();
        self.phase = Default::default();
        self.resolve(main_screen::RESOLVING_SPACE);
        // A network turn's next phase comes for everyone at once.
        if self.shared {
            return;
        }
        // The planets the player's assaults won come next.
        self.orbital.up = !self.orbital.rows.is_empty();
        if !self.orbital.up {
            self.ground_phase_up();
        }
    }

    /// The ground combat phase comes after the others, for a player with a
    /// battle in it.
    fn ground_phase_up(&mut self) {
        self.invasion.up = !self.invasion.rows.is_empty();
    }

    /// The battle whose window is up has been fought as the player ordered:
    /// its radio report plays there.
    fn ground_fought(&mut self, state: &GameState) {
        use moo3_client::ground_window::Report;
        let (Some(window), Some(battle)) = (&mut self.ground, self.invasion.target()) else {
            return self.ground = None;
        };
        // The window knows whose it is: the end of the space phase forgets
        // who the player is ([`Hud::phase`]).
        let me = window.viewer();
        let side = usize::from(battle.empires[0] != me);
        // In a network game it waits for the other player's orders too.
        let waits = !battle.ordered[side] || !self.invasion.fought();
        if window.report().is_some() || waits {
            return;
        }
        let none = moo3_data::Strings::default();
        let strings = self.strings.as_ref().unwrap_or(&none);
        let plan = |side: usize| {
            let plan = u8::try_from(battle.plans[side]).unwrap_or(0);
            moo3_client::ground_window::plan_words(state, plan, &self.names.strings)
        };
        let plans = [plan(0), plan(1)];
        let plans = [plans[0].as_str(), plans[1].as_str()];
        if let Some(report) = Report::new(battle, me, plans, &self.radio, strings) {
            window.fought(battle, report);
        }
    }

    /// Shows the scheduler's `waiting` panel for a moment; in a network
    /// game, until everyone is done with the phase ([`Hud::waiting`]).
    fn resolve(&mut self, what: (&'static str, &'static str)) {
        if self.shared {
            self.resolving_what = what;
            return;
        }
        self.resolving = Some(std::time::Instant::now() + RESOLVING_SHOWN);
        self.resolving_what = what;
    }

    /// Whether the pointer at window point `p` is on an open list or its box.
    fn list_holds(&self, p: [f32; 2]) -> bool {
        let (scale, at) = self.fit;
        moo3_client::dropdown::holds([0, 1].map(|i| (p[i] - at[i]) / scale))
    }

    /// The panel over the game that is up, on top of all others.
    fn top(&self) -> Option<Over<'_>> {
        if let Some(words) = &self.alarm_box {
            return Some(Over::Alarm(words));
        }
        if let Some(screen) = &self.options {
            return Some(Over::Options(screen));
        }
        if let Some(panel) = &self.saves {
            return Some(Over::Saves(panel));
        }
        let flags = [
            (self.hot_list, Over::List),
            (self.confirm_exit, Over::Quit),
            (self.confirm_new, Over::New),
        ];
        flags.into_iter().find(|f| f.0).map(|f| f.1)
    }

    /// Takes the panel on top down.
    fn take_top(&mut self) -> Option<Under> {
        if let Some(words) = self.alarm_box.take() {
            return Some(Under::Alarm(words));
        }
        if let Some(screen) = self.options.take() {
            return Some(Under::Options(Box::new(screen)));
        }
        if let Some(panel) = self.saves.take() {
            return Some(Under::Saves(Box::new(panel)));
        }
        if std::mem::take(&mut self.hot_list) {
            return Some(Under::List);
        }
        if std::mem::take(&mut self.confirm_exit) {
            return Some(Under::Quit);
        }
        std::mem::take(&mut self.confirm_new).then_some(Under::New)
    }

    /// Another panel opens: the one that is up goes under it.
    fn cover(&mut self) {
        let top = self.take_top();
        self.under.extend(top);
    }

    /// With no panel up any more the one under it is there again.
    fn settle(&mut self) {
        if self.top().is_none() {
            match self.under.pop() {
                None => {}
                Some(Under::New) => self.confirm_new = true,
                Some(Under::Quit) => self.confirm_exit = true,
                Some(Under::List) => self.hot_list = true,
                Some(Under::Alarm(words)) => self.alarm_box = Some(words),
                Some(Under::Saves(panel)) => self.saves = Some(*panel),
                Some(Under::Options(screen)) => self.options = Some(*screen),
            }
        }
        self.note_at = self.note_at.min(self.depth());
    }

    /// How many panels lie over the game, GAME MENU's Race Picks with them.
    fn depth(&self) -> usize {
        let lowest = usize::from(self.picks_in_game);
        lowest + self.under.len() + usize::from(self.top().is_some())
    }

    /// A Master's note is up, and no panel lies over it.
    fn note_on_top(&self) -> bool {
        self.notes.showing().is_some() && self.note_at >= self.depth()
    }

    /// The screens are made anew, for a turn or another game: no panel is
    /// left.
    fn drop_panels(&mut self) {
        while self.take_top().is_some() {}
        self.under.clear();
        self.note_at = 0;
        self.to_map = false;
        self.colony_lost = false;
        if std::mem::take(&mut self.picks_in_game) {
            self.front = None;
        }
    }

    /// Escape with a panel up, or `None` with none. It takes the first kind
    /// there is by [`Over::rank`], and of that the lowest (`0x452160`); what
    /// another panel lies over has no button to press any more, so with that
    /// one not on top it does nothing (`docs/original-bugs.md`).
    fn close_panel(&mut self) -> Option<Closed> {
        use moo3_client::saves::Ask;
        let rank = self.top()?.rank();
        if self.under.iter().any(|u| u.panel().rank() <= rank) {
            return Some(Closed::Dead);
        }
        if let (None, None, Some(panel)) = (&self.alarm_box, &self.options, &mut self.saves) {
            if panel.plans && panel.ask != Some(Ask::Delete) {
                return Some(Closed::Dead);
            }
            if panel.ask.take().is_some() {
                return Some(Closed::Yes);
            }
        }
        self.take_top();
        self.settle();
        Some(Closed::Yes)
    }

    /// Escape in the game: closes what is on top, with its open list; the
    /// original's never closes a list alone (`0x452160`). GAME MENU, the
    /// picked star's box and the fleet panel are none of its business. The
    /// battle phases do not know it (`0x4b6230`), and a Master's note does
    /// not let it through (`0x4ee240`).
    fn close_top(&mut self) -> Closed {
        self.close_list();
        self.settle();
        if self.in_phase() || self.ground.is_some() || self.notes.showing().is_some() {
            return Closed::Dead;
        }
        if let Some(done) = self.close_panel() {
            return done;
        }
        // Race Picks is none of the panels it knows: it goes on to the
        // department behind, but finds no button of the planet screen or
        // the star system screen there.
        let hidden = self.picks_in_game;
        let planet = self.open.as_deref() == Some(main_screen::PLANET_INFO);
        let closed = self.formation.take().is_some()
            || self.task_force.as_mut().is_some_and(|f| f.escape())
            || self.task_force.take().is_some()
            || (self.new_design_open() && self.new_design.asks.take().is_some())
            || self.encyclopedia.take().is_some()
            || (!(hidden && planet) && self.close_open())
            || (!hidden && self.system_view.take().is_some());
        if closed {
            Closed::Yes
        } else {
            Closed::No
        }
    }

    /// Escape, without the question. Whether there was anything to close.
    #[cfg(test)]
    fn escape(&mut self) -> bool {
        self.close_top() != Closed::No
    }

    /// The `g` key: Escape until nothing is left to close, with no question.
    /// Where Escape is dead it goes on once that has changed (`0x9eb98b`).
    fn go_to_map(&mut self) {
        loop {
            let closed = self.close_top();
            self.to_map = closed == Closed::Dead;
            if closed != Closed::Yes {
                break;
            }
        }
    }

    /// Closes the screen that is open, if one is: a planet opened from the
    /// SitRep goes back to it.
    fn close_open(&mut self) -> bool {
        let planet = self.open.as_deref() == Some(main_screen::PLANET_INFO);
        let back = planet && self.planet.opener == Opener::Sitrep;
        let was = self.open.take().is_some();
        if back {
            self.open = self.planet.opener.back().map(str::to_owned);
        }
        was
    }

    /// Escape. With nothing left to close it asks whether to end the game,
    /// as GAME MENU's New Game does (`0x452160` calls `0x44e400`); a second
    /// one cancels. Whether it did anything, or something is up that does
    /// not let it.
    fn escape_or_ask(&mut self) -> bool {
        if self.close_top() != Closed::No {
            return true;
        }
        self.confirm_new = self.main;
        self.main
    }

    /// CONFIRM on the question whether to end the game (`0x44e340`): on to
    /// the main menu.
    fn end_game(&mut self) {
        self.drop_panels();
        self.unseen.clear();
        // A note over the question goes too.
        self.new_game_notes(None);
        self.front = Some(Front::Menu);
        self.game_left = true;
    }

    /// The scheduler is up, in one of its three phases.
    fn in_phase(&self) -> bool {
        self.scheduling || self.orbital.up || self.invasion.up
    }

    /// One of those phases has the window: what is drawn and what takes the
    /// clicks go by this alike.
    fn phase_shown(&self) -> bool {
        let planets = self.orbital.up || self.invasion.up && self.ground.is_none();
        self.scheduling || planets && self.resolving.is_none() && !self.waiting
    }

    /// CEDE ALL in the bombardment phase (`0x486980`), or its time running
    /// out: the computer attacks, and the phase is over.
    fn cede_planets(&mut self) {
        self.mission_out.extend(self.orbital.cede_all());
        self.end_bombardment();
    }

    fn end_bombardment(&mut self) {
        self.orbital = Default::default();
        self.resolve(main_screen::RESOLVING_BOMBARDMENTS);
        if !self.shared {
            self.ground_phase_up();
        }
    }

    /// The ground combat phase is over, with the waiting panel's words
    /// `what`. The battles left were fought by the computer already.
    fn end_ground_phase(&mut self, what: (&'static str, &'static str)) {
        self.invasion = Default::default();
        self.ground = None;
        self.resolve(what);
    }

    /// CEDE ALL in the ground combat phase (`0x488320`), or its time
    /// running out. The panel then speaks of bombardments, not ground
    /// combats (original bug 134).
    fn cede_ground(&mut self) {
        self.end_ground_phase(main_screen::RESOLVING_BOMBARDMENTS);
    }

    /// A click on the ground combat phase's page.
    fn invasion_click(&mut self, q: [f32; 2], player: Option<EmpireId>) {
        use moo3_client::orbital::Click;
        // The panel between the phases is up.
        if self.resolving.is_some() {
            return;
        }
        if self.invasion.asking {
            if let Some(yes) = moo3_client::question::answer(q) {
                self.invasion.asking = false;
                if yes {
                    self.cede_ground();
                }
            }
            return;
        }
        match self.invasion.click(q) {
            Some(Click::Control(i, control)) => self.invasion.rows[i].control = control,
            Some(Click::Commit(i)) => {
                // Only the first counts (`0x59c6c0`).
                let row = self.invasion.rows.get(i);
                if row.is_some_and(|r| player.is_some_and(|me| r.committed.contains(&me))) {
                    return;
                }
                let ceded = row.filter(|r| !r.control);
                let ceded = ceded.map(|r| moo3_net::Landing::of(&r.battle));
                self.commit_ground(ceded);
                let battle = self.invasion.commit(i);
                let open = moo3_client::ground_window::Window::open;
                self.ground = battle.zip(player).map(|(b, me)| open(b, me));
            }
            Some(Click::Scroll(down)) => self.invasion.scroll(if down { 1 } else { -1 }),
            Some(Click::NextPhase) if self.invasion.all_done() => {
                self.end_ground_phase(main_screen::RESOLVING_GROUND);
            }
            Some(Click::NextPhase) => self.invasion.asking = true,
            // Greyed once every battle is over.
            Some(Click::CedeAll) if self.invasion.all_done() => {}
            Some(Click::CedeAll) => self.cede_ground(),
            None => {}
        }
    }

    /// The ground combat phase's page, over the whole window, or black
    /// behind a battle's own window.
    fn invasion_pictures(
        &self,
        state: &GameState,
        me: EmpireId,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        use moo3_client::{invasion, orbital, scheduler as sch};
        let layout = |name: &str| self.all.get(&name.to_ascii_lowercase());
        let mut out = vec![self.blackout()];
        let (Some(screen), Some(entry)) = (layout(sch::LAYOUT), layout(invasion::ENTRY)) else {
            return out;
        };
        if self.ground.is_some() {
            return out;
        }
        let strings = &self.names.strings;
        let p = &self.invasion;
        let content = orbital::page_content(
            orbital::GROUND_COMBAT,
            (p.rows.len(), p.first, p.all_done()),
            self.clock_shown(),
            &self.schedule_words,
            strings,
        );
        out.extend(content_pictures(screen, [0.0, 0.0], &content, painter));
        for (place, row) in p.rows.iter().skip(p.first).take(sch::SHOWN).enumerate() {
            let content = invasion::row_content(state, row, me, strings);
            let origin = orbital::row_origin(place);
            out.extend(content_pictures(entry, origin, &content, painter));
            let areas = moo3_client::screen::areas(entry, origin, &View::default());
            let area = areas.iter().find(|a| a.name == orbital::PICTURE);
            let at = (row.battle.star, row.battle.orbit);
            out.extend(
                area.and_then(|area| self.attacked_globe(state, at, area.at, area.size, painter)),
            );
        }
        if p.asking {
            out.extend(self.cede_question(painter));
        }
        out
    }

    /// A click in the bombardment phase, on its page or on ORBITAL ATTACK.
    fn orbital_click(&mut self, q: [f32; 2]) {
        use moo3_client::orbital::{self, Click, Press};
        // The panel between the phases is up.
        if self.resolving.is_some() {
            return;
        }
        if let Some(a) = self.orbital.target() {
            let Some(layout) = self.layout_named(orbital::SCREEN) else {
                return self.orbital.close();
            };
            let areas = moo3_client::screen::areas(layout, [0.0, 0.0], &View::default());
            if let Some(bar) = orbital::report_bar(&areas, q, self.orbital.report) {
                self.orbital.report = bar;
                return;
            }
            match orbital::press(a, &areas, q) {
                Some(Press::Order(order)) => {
                    if let Command::OrbitalAttack { act, .. } = order {
                        let (fire, cue) = orbital::effect(a, act);
                        if let (Some((_, globe)), Some(fire)) = (&mut self.siege, fire) {
                            globe.hit(fire);
                        }
                        self.siege_cues.extend(cue);
                        self.siege_quiet = true;
                    }
                    self.orbital.report = Bar::END;
                    self.mission_out.push(order);
                }
                Some(Press::Done) => self.orbital.close(),
                None => {}
            }
            return;
        }
        if self.orbital.asking {
            if let Some(yes) = moo3_client::question::answer(q) {
                self.orbital.asking = false;
                if yes {
                    self.cede_planets();
                }
            }
            return;
        }
        match self.orbital.click(q) {
            Some(Click::Control(i, control)) => self.orbital.rows[i].control = control,
            Some(Click::Commit(i)) => self.mission_out.extend(self.orbital.commit(i)),
            Some(Click::Scroll(down)) => self.orbital.scroll(if down { 1 } else { -1 }),
            Some(Click::NextPhase) if self.orbital.all_done() => self.end_bombardment(),
            Some(Click::NextPhase) => self.orbital.asking = true,
            Some(Click::CedeAll) => self.cede_planets(),
            None => {}
        }
    }

    /// The bombardment phase's page, over the whole window.
    fn orbital_pictures(&self, state: &GameState, painter: &mut InstallPainter) -> Vec<Placed> {
        use moo3_client::{orbital, scheduler as sch};
        let layout = |name: &str| self.all.get(&name.to_ascii_lowercase());
        let mut out = vec![self.blackout()];
        if let Some(a) = self.orbital.target() {
            if let Some(l) = layout(orbital::SCREEN) {
                out.extend(self.attack_pictures(l, state, a, painter));
            }
            return out;
        }
        let (Some(screen), Some(entry)) = (layout(sch::LAYOUT), layout(orbital::ENTRY)) else {
            return out;
        };
        let strings = &self.names.strings;
        let o = &self.orbital;
        let time = self.clock_shown();
        // CEDE ALL stays lit.
        let content = orbital::page_content(
            orbital::BOMBARDMENT,
            (o.rows.len(), o.first, false),
            time,
            &self.schedule_words,
            strings,
        );
        out.extend(content_pictures(screen, [0.0, 0.0], &content, painter));
        for (place, row) in o.rows.iter().skip(o.first).take(sch::SHOWN).enumerate() {
            let (content, names) = orbital::row_content(state, row, strings);
            let origin = orbital::row_origin(place);
            out.extend(content_pictures(entry, origin, &content, painter));
            out.extend(self.name_pictures(entry, origin, names, painter));
            let areas = moo3_client::screen::areas(entry, origin, &View::default());
            let area = areas.iter().find(|a| a.name == orbital::PICTURE);
            out.extend(area.and_then(|area| {
                let at = (row.attack.star, row.attack.orbit);
                self.attacked_globe(state, at, area.at, area.size, painter)
            }));
        }
        if o.asking {
            out.extend(self.cede_question(painter));
        }
        out
    }

    /// The planet whose siege is on the screen.
    fn besieged(&self) -> Option<Siege> {
        if let Some(w) = &self.ground {
            return Some((moo3_core::StarId(w.star as u32), w.orbit, true));
        }
        let a = self.orbital.target().filter(|_| self.orbital.up)?;
        Some((a.star, a.orbit, false))
    }

    /// Have the globe of the planet besieged on the screen ready, or put
    /// the last one away with its sounds.
    fn ready_siege(&mut self, state: &GameState) {
        let at = self.besieged();
        if self.siege.as_ref().map(|s| s.0) == at {
            return;
        }
        if self.siege.take().is_some() {
            self.siege_quiet = false;
            self.siege_cues.push(moo3_client::mixer::Cue::Fade(1.0));
        }
        let Some((star, orbit, _)) = at else {
            return;
        };
        let system = state.galaxy.systems.get(star.0 as usize);
        let planets = system.and_then(Option::as_ref).map(|s| &s.planets);
        let Some(p) = planets.and_then(|all| all.iter().find(|p| p.orbit == orbit)) else {
            return;
        };
        let [t, a] = moo3_sim::population::climate(&p.body);
        let climate = [t.round(), a.round()];
        // No clouds here.
        let skin = self.skin(climate, usize::from(p.variant), p.body.look.as_deref());
        let Some(assets) = &mut self.assets else {
            return;
        };
        let map = skin.and_then(|s| assets.picture_named(&s.0));
        self.siege = at.zip(map).map(|(at, map)| {
            let globe = moo3_client::siege_globe::Globe::new(map, |n| assets.picture_named(n));
            (at, globe)
        });
    }

    /// `seconds` go by at the planet besieged; whether anything moved.
    fn advance_siege(&mut self, seconds: f32) -> bool {
        let turned = self
            .siege
            .as_mut()
            .is_some_and(|(_, globe)| globe.advance(seconds));
        let o = &mut self.orbital;
        let a = o.open.and_then(|i| o.rows.get(i)).map(|r| &r.attack);
        turned | a.is_some_and(|a| o.count.advance(a, seconds))
    }

    /// The globe of [`Hud::ready_siege`] in `area`, a pixel of its map to
    /// one of the layout's.
    fn siege_globe(&self, area: &moo3_client::screen::Area) -> Option<Placed> {
        let (_, globe) = self.siege.as_ref()?;
        let at = area.at.map(|v| v + moo3_client::siege_globe::IN);
        Some(Placed::at(globe.picture(), at))
    }

    /// ORBITAL ATTACK: its words, its planet and its three bars.
    fn attack_pictures(
        &self,
        layout: &moo3_data::layout::Layout,
        state: &GameState,
        a: &moo3_sim::bombardment::Attack,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        use moo3_client::orbital;
        use moo3_client::screen::Painter;
        let mut content = orbital::screen_content(
            state,
            a,
            &self.orbital.count,
            self.orbital.report,
            &self.names,
        );
        let mut out = content_pictures(layout, [0.0, 0.0], &content, painter);
        // Only laid out is it known whether the report has more than fits.
        if let Some(bar) = orbital::still_bar(layout) {
            content.view.still.push(bar);
            out = content_pictures(layout, [0.0, 0.0], &content, painter);
        }
        let areas = moo3_client::screen::areas(layout, [0.0, 0.0], &View::default());
        let find = |name: &str| areas.iter().find(|a| a.name == name);
        for (bar, share) in orbital::BARS
            .into_iter()
            .zip(orbital::shares(a, self.orbital.count.shown))
        {
            if let Some(area) = find(bar).filter(|_| share > 0.0) {
                let mut image = Image::new(1, 1);
                image.rgba = orbital::BAR_COLOUR.to_vec();
                out.push(Placed {
                    image,
                    at: area.at,
                    size: [(area.size[0] * share.min(1.0) as f32).round(), area.size[1]],
                });
                out.extend(painter.picture(orbital::BAR_FRAME).map(|image| Placed {
                    image,
                    at: area.at,
                    size: area.size,
                }));
            }
        }
        let area = find(orbital::GLOBE);
        out.extend(area.and_then(|area| self.siege_globe(area)));
        out
    }

    /// A planet under attack, filling a square of the screen.
    fn attacked_globe(
        &self,
        state: &GameState,
        (star, orbit): (moo3_core::StarId, u8),
        at: [f32; 2],
        size: [f32; 2],
        painter: &mut InstallPainter,
    ) -> Option<Placed> {
        let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
        let planet = system.planets.iter().find(|p| p.orbit == orbit)?;
        if planet.body.destroyed {
            return None;
        }
        let map = self.planet_map(planet, painter);
        let px = (size[0] * painter.scale).round().max(3.0) as u32;
        Some(Placed {
            image: ball(px, map.as_ref()),
            at,
            size,
        })
    }

    /// The picture a planet's climate wraps round it.
    fn planet_map(
        &self,
        p: &moo3_sim::system::Planet,
        painter: &mut InstallPainter,
    ) -> Option<Image> {
        let [t, a] = moo3_sim::population::climate(&p.body);
        let climate = [t.round(), a.round()];
        let names = self.skin(climate, usize::from(p.variant), p.body.look.as_deref())?;
        skin_map(&names, painter)
    }

    /// The pictures of a planet's surface and clouds: its own, or what its
    /// climate and number pick.
    fn skin(
        &self,
        climate: [i64; 2],
        number: usize,
        look: Option<&moo3_sim::system::Look>,
    ) -> Option<Skin> {
        let pictures = self.planet_pictures.as_ref()?;
        let kept = |i: usize| look.map(|l| l.pictures[i].as_str());
        let surface = pictures.pick(climate, number, kept(0))?;
        let clouds = pictures.clouds(climate, number, kept(1));
        Some((surface.to_owned(), clouds.map(str::to_owned)))
    }

    /// The scheduler's time left, in seconds, when it has a limit.
    fn clock_shown(&self) -> Option<u64> {
        let (began, clock) = self.schedule_clock?;
        Some(clock.shown(began.elapsed().as_secs()))
    }

    /// The empires' names in a scheduler's row laid out at `origin`.
    fn name_pictures(
        &self,
        entry: &moo3_data::layout::Layout,
        origin: [f32; 2],
        names: Vec<moo3_client::scheduler::Name>,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let areas = moo3_client::screen::areas(entry, origin, &View::default());
        for n in names {
            let within = areas.iter().find(|a| a.name == n.within);
            let l = self.all.get(&n.layout.to_ascii_lowercase());
            let (Some(area), Some(l)) = (within, l) else {
                continue;
            };
            let root = l.roots().next().and_then(|r| r.position());
            let root = root.unwrap_or_default();
            let at = [
                area.at[0] - root[0],
                area.at[1] - root[1] + moo3_client::scheduler::NAME_HIGH * n.at as f32,
            ];
            out.extend(lay_out(l, at, &n.view, painter));
        }
        out
    }

    /// NEXT PHASE's question about what is still open (`CEDEALL`).
    fn cede_question(&self, painter: &mut InstallPainter) -> Vec<Placed> {
        let word = |tag: &str, plain: &str| {
            let word = self.names.strings.get(tag).unwrap_or(plain);
            word.trim().to_owned()
        };
        let (yes, no) = (word("CMNYES", "YES"), word("CMNNO", "NO"));
        let words = self.schedule_words[5].trim();
        moo3_client::question::pictures(words, [&yes, &no], painter)
    }

    /// The scheduler is up: with no combats left it cedes the rest itself
    /// (`0x47fb69`).
    fn schedule_up(&mut self) {
        self.scheduling = true;
        if self.phase.combats == Some(0) {
            self.cede_all();
        }
    }

    /// Close the battle shown: back to the scheduler, its row finished.
    fn close_battle(&mut self) {
        self.battle = None;
        if let Some(i) = self.phase.showing.take() {
            if let Some(row) = self.schedule.get_mut(i) {
                if self.shared {
                    // It is over when the host says so.
                    let m = moo3_net::Meeting::of(&row.battle);
                    self.steps_out.push(moo3_net::BattleStep::Closed(m));
                } else {
                    row.done = true;
                }
            }
            self.schedule_up();
        } else if !self.orbital.up {
            self.ground_phase_up();
        }
    }

    /// Whether the command panel shows: the player leads and is in the
    /// battle.
    fn battle_panel(&self, player: Option<EmpireId>) -> bool {
        let sides = self.battle.as_ref().map(|v| v.sides());
        let here = |me| sides.is_some_and(|s| s.iter().any(|s| s.contains(&me)));
        self.lead && !self.watch_only && player.is_some_and(here)
    }

    /// A click that picks something in the battle shown, or works the
    /// panel's bar or its picture; a button's key when it was one.
    fn battle_pick(&mut self, me: EmpireId, pixel: [f32; 2], window: [f32; 2]) -> Option<char> {
        let (scale, at) = main_screen::fit(window);
        let q = [(pixel[0] - at[0]) / scale, (pixel[1] - at[1]) / scale];
        let up = self.settings.control_shelf_up;
        let hit = battle_panel::hit(&self.all, up, q).filter(|_| self.battle_panel(Some(me)));
        let view = self.battle.as_mut()?;
        match hit {
            Some(battle_panel::Hit::Button(k)) => return Some(k),
            Some(battle_panel::Hit::Bar) => self.settings.control_shelf_up = !up,
            Some(battle_panel::Hit::Tile) => view.detail = view.selected,
            Some(battle_panel::Hit::Nothing) => {}
            None => {
                let own = |p: &usize| view.is_of(*p, me);
                if let Some(p) = view.piece_at(pixel, window, scale).filter(own) {
                    view.selected = Some(p);
                }
            }
        }
        None
    }

    /// The panel while a game is opened, alone on the dark: how many turns of
    /// it are played again, when that is more than the last one.
    fn loading_pictures(&mut self, window: [f32; 2]) -> Vec<Placed> {
        moo3_client::screen::begin_shown();
        let (scale, at) = main_screen::fit(window);
        self.fit = (scale, at);
        let text = match self.loading {
            Some((done, of)) if of > 1 => format!("Loading: Turn {} of {of}", done + 1),
            _ => "Loading Game".to_owned(),
        };
        let layout = self.layout_named(main_screen::WAITING).cloned();
        let (Some(layout), Some(mut assets)) = (layout, self.assets.take()) else {
            return Vec::new();
        };
        let mut fonts = std::mem::take(&mut self.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale,
        };
        let mut view = View::default();
        view.texts.insert(main_screen::WAITING_TEXT.into(), text);
        let mut out = lay_out(&layout, [0.0, 0.0], &view, &mut painter);
        transform(&mut out, scale, at);
        self.assets = Some(assets);
        self.fonts = fonts;
        out
    }

    fn front_pictures(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        window: [f32; 2],
    ) -> Vec<Placed> {
        let (scale, at) = Hud::setup_fit(window);
        self.fit = (scale, at);
        let Some((layout, view)) = self.front_view() else {
            return Vec::new();
        };
        let Some(mut assets) = self.assets.take() else {
            return Vec::new();
        };
        let mut fonts = std::mem::take(&mut self.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale,
        };
        // Nothing of the map shows around the screen.
        let mut out = vec![dark_backing(
            [-at[0] / scale, -at[1] / scale],
            [window[0] / scale, window[1] / scale],
        )];
        let mut screen = lay_out(&layout, [0.0, 0.0], &view, &mut painter);
        if let Some(Front::Race(s)) = &self.front {
            let areas = moo3_client::screen::areas(&layout, [0.0, 0.0], &view);
            let menu = self.all.get(&choose_race::COLOUR_MENU.to_ascii_lowercase());
            screen.extend(race_extras(&mut painter, &s.extras(&areas), menu));
        }
        if let Some(Front::RacePicks(s)) = &self.front {
            screen.extend(self.race_picks_pieces(s, &layout, &view, &mut painter));
        }
        if let Some(Front::End(s)) = &self.front {
            let parts = moo3_client::screen::areas(&layout, [0.0, 0.0], &view);
            screen.extend(self.end_pieces(s, &parts, state, player, &mut painter));
        }
        if matches!(self.front, Some(Front::Credits(_))) {
            let areas = moo3_client::screen::areas(&layout, [0.0, 0.0], &view);
            let (content, alpha) = self.credits_content();
            let mut page = moo3_client::screen::lay_out_rect(
                &layout,
                moo3_client::credits::PICTURE,
                [0.0, 0.0],
                &content.view,
                &mut painter,
            );
            let shown = moo3_client::credits::shown_at(&self.credit_pages, {
                match &self.front {
                    Some(Front::Credits(opened)) => opened.elapsed().as_secs_f32(),
                    _ => 0.0,
                }
            });
            let lines = areas.iter().find(|a| a.name == moo3_client::credits::LINES);
            if let (Some((shown, _)), Some(area)) = (shown, lines) {
                page.extend(credit_lines(&mut painter, area.at, shown));
            }
            for p in &mut page {
                p.fade(alpha);
            }
            screen.extend(page);
        }
        let list = match &self.front {
            Some(Front::NewGame(s)) => s.list(),
            _ => self.list(state, player, &[]),
        };
        screen.extend(list.iter().flat_map(|l| l.pictures(&mut painter)));
        // What runs past the screen's edge (the main menu's logo) is cut.
        clip(&mut screen, [main_screen::WIDTH, main_screen::HEIGHT]);
        out.extend(screen);
        out.extend(self.panels(&mut painter));
        transform(&mut out, scale, at);
        self.assets = Some(assets);
        self.fonts = fonts;
        out
    }

    /// The wheel turned `by` presses of an arrow at window point `p` on the front
    /// screens: whether one of their lists or texts took it.
    fn front_wheel(&mut self, p: [f32; 2], by: isize) -> bool {
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        let Some((layout, view)) = self.front_view() else {
            return false;
        };
        let parts = moo3_client::screen::areas(&layout, [0.0, 0.0], &view);
        match &mut self.front {
            Some(Front::Race(s)) => s.wheel(&parts, q, by),
            Some(Front::RacePicks(s)) => s.wheel(&parts, q, by),
            Some(Front::NewGame(s)) => s.wheel(&parts, q, by),
            _ => return false,
        }
        true
    }

    /// A key on the front screens (`None` for Escape), and what it asks
    /// for. Escape presses a screen's CANCEL (`0x4bd870`); the main menu has
    /// none.
    fn front_key(&mut self, key: Option<&moo3_client::setup::Key>) -> Option<FrontAct> {
        match (&mut self.front, key) {
            (Some(Front::Race(s)), k) => s.key(k).map(FrontAct::Race),
            (Some(Front::RacePicks(s)), k) => s.key(k).map(FrontAct::RacePicks),
            (Some(Front::NewGame(s)), k) => {
                let act = s.key(k).map(FrontAct::NewGame);
                self.game_choices = s.choices.clone();
                act
            }
            (Some(Front::Credits(_)), None) => {
                Some(FrontAct::Credits(moo3_client::credits::Done::MainMenu))
            }
            (Some(Front::End(_)), None) => Some(FrontAct::EndGame),
            _ => None,
        }
    }

    /// A click on the front screens: what it asks for waits in
    /// `front_act` for the app.
    fn front_click(
        &mut self,
        p: [f32; 2],
        right: bool,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        use moo3_client::screen::{areas, hit};
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        if self.panel_click(q) {
            return;
        }
        let Some((layout, view)) = self.front_view() else {
            return;
        };
        let parts = areas(&layout, [0.0, 0.0], &view);
        if let Some((_, panel, at, content)) = self.end_history(state, player) {
            let parts = areas(panel, at, &content.view);
            let done =
                hit(&parts, q).is_some_and(|a| a.name == moo3_client::end_game::HISTORY_DONE);
            if let (true, Some(Front::End(s))) = (done, &mut self.front) {
                s.history = false;
            } else if let (Some(a), false) = (graph_box(&parts, q), right) {
                self.open_list(ListBox::GraphBy, a);
            } else {
                let h = (&mut self.history, &mut self.history_pick);
                if !right {
                    history_press(h, self.keys, &parts, q, state, player);
                }
            }
            return;
        }
        if let Some(Front::End(s)) = &mut self.front {
            use moo3_client::end_game::Press;
            match s.press(&parts, q) {
                Some(Press::Quit) => self.front_act = Some(FrontAct::EndGame),
                Some(Press::History) => self.history.opens(),
                _ => {}
            }
            return;
        }
        let screen = (&layout, [0.0, 0.0]);
        if let Some(Front::Race(s)) = &mut self.front {
            let fonts = (&mut self.assets, &mut self.fonts);
            // The colour menu lies over the box.
            let open = s.menu.is_some();
            let letter = letter_clicked(fonts, screen, q, &s.name.text);
            s.focus(letter.filter(|_| !open));
            self.front_act = s.click_at(&parts, q).map(FrontAct::Race);
            return;
        }
        if let Some(Front::NewGame(s)) = &mut self.front {
            let fonts = (&mut self.assets, &mut self.fonts);
            // An open list lies over the box.
            let words = s.auto_run.as_ref().filter(|_| s.open.is_none());
            let letter = words.and_then(|f| letter_clicked(fonts, screen, q, &f.text));
            s.focus(letter);
            self.front_act = s.click(&parts, q, right).map(FrontAct::NewGame);
            self.game_choices = s.choices.clone();
            return;
        }
        if let Some(Front::RacePicks(s)) = &self.front {
            // The option panel's buttons are clicked where it is drawn.
            let mut parts = parts;
            parts.extend(
                self.race_picks_panel(s, &parts)
                    .map(|(l, v, o)| areas(&l, o, &v))
                    .unwrap_or_default(),
            );
            if let Some(Front::RacePicks(s)) = &mut self.front {
                let fonts = (&mut self.assets, &mut self.fonts);
                s.focus(letter_clicked(fonts, screen, q, &s.name.text));
                self.front_act = s.click_at(&parts, q).map(FrontAct::RacePicks);
            }
            return;
        }
        let Some(name) = hit(&parts, q).map(|a| a.name.clone()) else {
            return;
        };
        self.front_act = match &mut self.front {
            Some(Front::Menu) => moo3_client::menu::click(&name).map(FrontAct::Menu),
            Some(Front::Race(_)) => None,
            Some(Front::Credits(_)) => moo3_client::credits::click(&name).map(FrontAct::Credits),
            _ => None,
        };
    }

    /// The setup screen's scale and corner in the window (it is 800 x 600).
    fn setup_fit(window: [f32; 2]) -> (f32, [f32; 2]) {
        let s = (window[0] / 800.0).min(window[1] / 600.0).max(0.01);
        (
            s,
            [(window[0] - 800.0 * s) / 2.0, (window[1] - 600.0 * s) / 2.0],
        )
    }

    /// The setup screen's layouts: the screen and its top-right panel
    /// (none while it is empty), with where the panel goes.
    #[allow(clippy::type_complexity)]
    fn setup_layouts(
        &self,
    ) -> Option<(
        moo3_data::layout::Layout,
        Option<(moo3_data::layout::Layout, moo3_client::setup::Panel)>,
        [f32; 2],
    )> {
        use moo3_client::setup;
        let s = self.setup.as_ref()?;
        let mut screen = self.all.get(&setup::LAYOUT.to_ascii_lowercase())?.clone();
        if setup::ROOM_CODES {
            setup::add_room_boxes(&mut screen);
        }
        let panel = s.panel_content().and_then(|(name, _)| {
            let layout = self.all.get(&name.to_ascii_lowercase())?.clone();
            Some((layout, s.panel?))
        });
        let at = moo3_client::screen::areas(&screen, [0.0, 0.0], &View::default())
            .into_iter()
            .find(|a| a.name == setup::PANEL_AT)?
            .at;
        Some((screen, panel, at))
    }

    fn setup_pictures(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        window: [f32; 2],
    ) -> Vec<Placed> {
        let (scale, at) = Hud::setup_fit(window);
        self.fit = (scale, at);
        let (Some((screen, panel, panel_at)), Some(setup)) =
            (self.setup_layouts(), self.setup.clone())
        else {
            return Vec::new();
        };
        let Some(mut assets) = self.assets.take() else {
            return Vec::new();
        };
        let mut fonts = std::mem::take(&mut self.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale,
        };
        use moo3_client::setup;
        let mut content = setup.content();
        let boxes = moo3_client::screen::areas(&screen, [0.0, 0.0], &content.view);
        let messages = boxes.iter().find(|a| a.name == setup::MESSAGES);
        for t in content
            .tables
            .iter_mut()
            .filter(|t| t.rect == setup::MESSAGES)
        {
            use moo3_client::screen::Painter;
            let style = row_style(t.rect, false);
            // Clear of the box's edge and its scroll bar.
            let room = messages.map_or(0.0, |a| a.size[0]) - 8.0 - 18.0;
            let width = |words: &str| {
                let image = painter.text(words, &style);
                image.map_or(0.0, |i| i.width as f32 / scale)
            };
            let lines = wrapped(&t.rows.concat(), room, width);
            // The box's bar goes while everything fits (`0x40` in its
            // thumb's flags).
            if lines.len() <= setup::SHOWN_LINES {
                let bar = scroll_bar::Bar::default();
                content.view.scroll.insert(setup::MESSAGE_LIST.into(), bar);
            }
            let first = lines.len().saturating_sub(setup::SHOWN_LINES);
            t.rows = lines[first..].iter().map(|l| vec![l.clone()]).collect();
        }
        let mut out = content_pictures(&screen, [0.0, 0.0], &content, &mut painter);
        let boxed = moo3_client::screen::areas(&screen, [0.0, 0.0], &content.view);
        if let Some(list) = boxed.iter().find(|a| a.name == setup::GAMES) {
            let rows = setup.rows();
            let fit = setup::games_fit(rows.len());
            let end = [0, 1].map(|k| list.at[k] + list.size[k]);
            let tall = vec![setup::GAME_ROW; rows.len()];
            for (n, down) in scroll_bar::showing(&tall, setup.games_bar.above(fit), fit.room) {
                let (name, v) = &rows[n];
                let Some(l) = self.all.get(&name.to_ascii_lowercase()) else {
                    continue;
                };
                let Some(root) = l.roots().next() else {
                    continue;
                };
                let at = [list.at[0], list.at[1] + down];
                let row = moo3_client::screen::lay_out_node_at(l, root, at, v, &mut painter);
                out.extend(
                    row.into_iter()
                        .filter_map(|p| moo3_client::image::clipped(p, list.at, end)),
                );
            }
        }
        let panel = panel.zip(setup.panel_content());
        if let Some(((panel, _), (_, view))) = &panel {
            out.extend(lay_out(panel, panel_at, view, &mut painter));
        }
        // The panel's title goes above it, level with CONNECTION.
        let title = panel.as_ref().and_then(|((panel, _), _)| {
            let r = panel.roots().next()?;
            panel
                .hooks(r)
                .iter()
                .find(|h| h.class.text() == "SRTEXT")
                .and_then(|h| TextStyle::of(h))
        });
        if let Some(style) = title {
            use moo3_client::screen::Painter;
            let words = style
                .key
                .as_deref()
                .and_then(|k| painter.words(k))
                .unwrap_or_else(|| style.words.clone());
            if let Some(image) = painter.text(&words, &style) {
                let size = [image.width as f32 / scale, image.height as f32 / scale];
                out.push(Placed {
                    image,
                    at: [panel_at[0] + 4.0, panel_at[1] - size[1] - 4.0],
                    size,
                });
            }
        }
        if let Some(list) = self.list(state, player, queued) {
            out.extend(list.pictures(&mut painter));
        }
        transform(&mut out, scale, at);
        self.assets = Some(assets);
        self.fonts = fonts;
        out
    }

    /// A click on the setup screen: what it asks for waits in
    /// `setup_actions` for the app.
    fn setup_click(&mut self, p: [f32; 2], right: bool) {
        use moo3_client::screen::{areas, hit};
        use moo3_client::setup::Field;
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        if let Some((i, a)) = self.seat_box(q) {
            if !right {
                self.open_list(ListBox::Seat(i), &a);
            }
            return;
        }
        let Some((screen, panel, panel_at)) = self.setup_layouts() else {
            return;
        };
        let Some(setup) = self.setup.as_mut() else {
            return;
        };
        let (parts, which) = match (&panel, setup.panel_content()) {
            (Some((panel, which)), Some((_, view))) => {
                (areas(panel, panel_at, &view), Some(*which))
            }
            _ => (Vec::new(), None),
        };
        // A click takes the focus from the box that has it, and gives it to
        // the one it is in (`0x70bdb0`).
        setup.focus = None;
        let action = if let Some(a) = hit(&parts, q) {
            setup.click(&a.name, &a.label, which)
        } else if let Some(field) = parts
            .iter()
            .rev()
            .filter(|a| a.contains(q))
            .find_map(|a| setup.panel_field([a.at[0] - panel_at[0], a.at[1] - panel_at[1]]))
        {
            setup.focus_on(field);
            None
        } else {
            let content = setup.content();
            let parts = areas(&screen, [0.0, 0.0], &content.view);
            let boxes = [
                "0",
                "1",
                "2",
                "3",
                "ChatMsgR",
                moo3_client::setup::ROOM_BOX,
                moo3_client::setup::RELAY_BOX,
            ];
            if let Some(a) = hit(&parts, q) {
                setup.click(&a.name, &a.label, None)
            } else if let Some(a) = parts
                .iter()
                .rev()
                .find(|a| a.contains(q) && boxes.contains(&a.name.as_str()))
            {
                setup.click(&a.name, "", None)
            } else {
                let area = parts
                    .iter()
                    .find(|a| a.name == moo3_client::setup::GAMES && a.contains(q));
                let mut picked = None;
                if let Some(a) = area {
                    picked = setup.games_click([q[0] - a.at[0], q[1] - a.at[1]], a.size);
                }
                picked
            }
        };
        // The relay's box shows only the end of its words.
        if let Some(field) = setup.focus.filter(|f| *f != Field::Relay) {
            let words = setup.field(field).text.clone();
            let fonts = (&mut self.assets, &mut self.fonts);
            let boxes = [
                panel.as_ref().map(|(l, _)| (l, panel_at)),
                Some((&screen, [0.0, 0.0])),
            ];
            let letter = boxes
                .into_iter()
                .flatten()
                .find_map(|l| letter_clicked((&mut *fonts.0, &mut *fonts.1), l, q, &words));
            if let Some(letter) = letter {
                setup.field(field).put_cursor(letter);
            }
        }
        self.setup_actions.extend(action);
    }

    /// What the time display shows now: its way, the time of day in the
    /// system's time zone, and the time left in a timed turn.
    fn time_shown(&self) -> main_screen::TimeShown {
        let now = jiff::Zoned::now();
        let left = self.turn_clock.map(|(_, ends)| {
            ends.saturating_duration_since(std::time::Instant::now())
                .as_secs()
        });
        main_screen::TimeShown {
            way: self.time_way,
            clock: (now.hour() as u32, now.minute() as u32),
            left,
        }
    }

    /// Ends the session's turn and keeps what changed for the sitrep.
    fn end_turn(&mut self, session: &mut Session) {
        let mut orders = self.school_orders(session.view(), true);
        orders.extend(self.budget_orders(session.view(), session.player, session.queued(), true));
        for order in orders {
            session.queue(order);
        }
        let report = session.end_turn();
        self.turn_done(session, &report);
    }

    /// Picks `star` on the map, or lets the picked one go. Another star's
    /// panel is made anew; for the one picked already nothing happens.
    fn pick_star(&mut self, state: &GameState, star: Option<moo3_core::StarId>) {
        if self.selected != star {
            self.selected = star;
            *self.panel_civs.get_mut() = None;
            star.map(|s| self.star_civs(state, s));
        }
    }

    /// The empires the panel of `star`, the picked one, lists.
    fn star_civs(&self, state: &GameState, star: moo3_core::StarId) -> Vec<main_screen::CivLine> {
        let mut kept = self.panel_civs.borrow_mut();
        match &*kept {
            Some((s, turn, civs)) if (*s, *turn) == (star, state.turn) => civs.clone(),
            _ => {
                let civs = main_screen::system_civs(state, star.0 as usize);
                *kept = Some((star, state.turn, civs.clone()));
                civs
            }
        }
    }

    /// The map lists the task forces of `state` for its ship pictures. The
    /// original does so (`0x566fd0`) when the main screen is made, for a turn
    /// or a loaded game, and on the `b` key, not when a task force is put
    /// together: a new one has no picture, line in the fleet panel or stop of
    /// the `f` key before that, and so cannot be sent anywhere.
    fn list_fleets(&mut self, state: &GameState) {
        self.map_lists = state.fleets.task_forces.len();
    }

    /// Keeps what is picked on the same task forces after a turn: one made
    /// in it had another number on the screens until then
    /// ([`Session::made_as`]).
    fn follow_new_forces(&mut self, session: &Session) {
        // A turn played again has been followed.
        if self.followed == Some(session.state.turn) {
            return;
        }
        self.followed = Some(session.state.turn);
        if let Some(panel) = &mut self.fleet_panel {
            for list in [&mut panel.forces, &mut panel.picked] {
                *list = list.iter().filter_map(|&t| session.made_as(t)).collect();
            }
            if let FleetPlace::Lane(t) = &mut panel.place {
                *t = session.made_as(*t).unwrap_or(*t);
            }
        }
        self.hot_fleet = self.hot_fleet.and_then(|t| session.made_as(t));
        // A number no task force has picks nothing.
        const NONE: moo3_core::TaskForceId = moo3_core::TaskForceId(u32::MAX);
        let view = self.system_view.as_mut().and_then(|v| v.picked.as_mut());
        let line = self.fleet_picks.line.as_mut();
        let picks = [
            view.and_then(|f| match f {
                moo3_client::system_screen::Force::TaskForce(id) => Some(id),
                _ => None,
            }),
            line.and_then(|l| match l {
                main_screen::FleetLine::TaskForce(id) => Some(id),
                _ => None,
            }),
            self.planet.task_force(),
        ];
        for id in picks.into_iter().flatten() {
            *id = session.made_as(*id).unwrap_or(NONE);
        }
    }

    /// What the player hears after a turn.
    fn turn_done(&mut self, session: &Session, report: &TurnReport) {
        self.follow_new_forces(session);
        self.list_fleets(&session.state);
        // The map as a turn opens it has the chat panel shut (`0x44f210`).
        self.chat.open = false;
        moo3_client::thumb::release();
        self.sitrep_bar = Bar::default();
        self.sitrep = match session.player {
            Some(me) => moo3_client::sitrep::changes(session.view(), report, me, &self.names),
            None => Vec::new(),
        };
        self.ground = None;
        self.formation = None;
        self.task_force = None;
        self.turn_movie = session.player.and_then(|me| report.movie(me));
        self.combat = session
            .player
            .map(|me| main_screen::own_battles(&report.battles, me))
            .unwrap_or_default();
        // The scheduler comes up for a turn played here, which a new
        // mission can play again.
        self.schedule = session
            .player
            .map(|me| moo3_client::scheduler::rows(&report.schedule, me, &self.schedule))
            .unwrap_or_default();
        let settings = session.record.as_ref().map(|r| &r.start.settings);
        self.phase = moo3_client::scheduler::Phase {
            me: session.player,
            timer: session.state.fleets.combat_timer,
            combats: settings.map_or(moo3_net::Settings::COMBATS, |s| s.combats),
            ..Default::default()
        };
        self.orbital = session
            .player
            .map(|me| moo3_client::orbital::Orbital::new(&report.attacks, me, &Default::default()))
            .unwrap_or_default();
        self.invasion = session
            .player
            .map(|me| moo3_client::invasion::Invasion::new(&report.ground, me, &Default::default()))
            .unwrap_or_default();
        self.scheduling = false;
        if session.can_replay() && !self.schedule.is_empty() {
            self.schedule_up();
        } else if session.can_replay() && !session.auto_running() {
            self.ground_phase_up();
        }
        // The bills have moved on, so none is picked.
        self.fo_bills = Default::default();
        // An empire that lost its seat is shown DIPLOMACY in place of the
        // senate (`0x43bb50` sets the remembered tab back to 0).
        let me = main_screen::shown_empire(session.view(), session.player);
        if self.fo_senate && !me.is_some_and(|me| main_screen::senate_tab_open(session.view(), me))
        {
            self.open_diplomacy();
        }
        self.galaxy_opens(session.view(), session.player);
    }

    /// The galaxy map comes up, after a turn and on a load (`0x450220`).
    /// It asks for its Master's notes, and the SitRep opens when they are
    /// gone (manager `+8`), if it has anything to show and the option says
    /// so; but an election comes first.
    fn galaxy_opens(&mut self, state: &GameState, player: Option<EmpireId>) {
        self.notes_asked = None;
        // The map asks before the SitRep opens, and only now, so a screen
        // that closes later leaves its own notes for `m`.
        self.notes_last = 0;
        self.notes_map = Some(i64::from(state.turn) + 1);
        self.sitrep_waits = false;
        self.sitrep_blink = None;
        // With nothing to show the map stays clear.
        if !self.sitrep_news() && self.open.as_deref() == Some(main_screen::SITREP) {
            self.open = None;
        }
        if self.sitrep_due(player) && !main_screen::election_waits(state, player) {
            let turn = i64::from(state.turn) + 1;
            self.notes.off = !self.settings.masters_notes;
            if self.notes.open(0, turn).is_some() {
                self.notes_bar = Bar::default();
                self.note_at = self.depth();
                self.open = None;
                self.sitrep_waits = true;
            } else {
                self.encyclopedia = None;
                self.open = Some(main_screen::SITREP.to_owned());
            }
        }
        self.open_election(state, player);
    }

    /// Another game begins, a new one or a saved one: the map shows, with
    /// nothing of the last game's open or picked over it. Only the planet
    /// screen's way to show FUNDING LEVELS stays.
    fn leave_game(&mut self) {
        moo3_client::thumb::release();
        self.drop_panels();
        self.unseen.clear();
        self.front = None;
        self.open = None;
        self.list_open = None;
        self.selected = None;
        *self.panel_civs.get_mut() = None;
        self.system_view = None;
        self.fleet_panel = None;
        self.panel_held = None;
        self.info_at = None;
        self.loaded = None;
        self.show_planet(Default::default());
        self.planet_pick = None;
        self.planet_bar = Default::default();
        self.build_at = None;
        self.hot_fleet = None;
        self.followed = None;
        self.analysed = None;
        self.history_pick = None;
        self.matrix_empire = None;
        self.waiting = false;
        self.scheduling = false;
        self.schedule.clear();
        self.orbital = Default::default();
        self.invasion = Default::default();
        self.combat.clear();
        self.battle = None;
        self.ground = None;
        self.formation = None;
        self.task_force = None;
        self.fo_bills = Default::default();
        self.fo_exchange = Default::default();
        self.sitrep.clear();
        self.sitrep_bar = Bar::default();
    }

    /// Whether the turn's SitRep opens by itself.
    fn sitrep_due(&self, player: Option<EmpireId>) -> bool {
        self.settings.sitrep_every_turn && player.is_some() && self.sitrep_news()
    }

    /// The SITREP button or its key: the SitRep opens or closes, and the
    /// button blinks no more (`0x44dd80`).
    fn press_sitrep(&mut self) {
        let same = self.open.as_deref() == Some(main_screen::SITREP);
        self.open = (!same).then(|| main_screen::SITREP.to_owned());
        self.encyclopedia = None;
        self.sitrep_blink = None;
    }

    /// Whether the turn told the player anything the SitRep now shows.
    fn sitrep_news(&self) -> bool {
        moo3_client::sitrep::opens(&self.sitrep, self.sitrep_filters)
    }

    /// An election that waits for the player's vote opens the foreign
    /// office at the senate by itself as the galaxy map comes up, after a
    /// turn and on a load. The SitRep does not open then, whatever its
    /// setting; its button blinks if it would have (`0x450220`,
    /// `0x4516b0`).
    fn open_election(&mut self, state: &GameState, player: Option<EmpireId>) {
        if !main_screen::election_waits(state, player) {
            return;
        }
        self.open = Some(main_screen::FOREIGN_OFFICE_FRAME.to_owned());
        self.sitrep_waits = false;
        (self.fo_senate, self.fo_diplomacy) = (true, false);
        self.fo_bills.close();
        if self.sitrep_due(player) {
            self.sitrep_blink = Some(std::time::Instant::now());
        }
    }

    /// The open screen's layout, where it goes, and what it shows.
    fn open_content(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(
        &moo3_data::layout::Layout,
        [f32; 2],
        main_screen::ScreenContent,
    )> {
        let frame = self.open.as_ref()?;
        let mut screen = main_screen::SCREENS
            .iter()
            .find(|(f, _)| f.eq_ignore_ascii_case(frame))
            .and_then(|(_, s)| self.all.get(&s.to_ascii_lowercase()))?;
        // The finance screen shows its chosen tab's layout.
        if screen.name == "BudgetScreen" {
            let tab = main_screen::FINANCE_TABS.get(self.finance_tab);
            if let Some(l) = tab.and_then(|t| self.all.get(&t.1.to_ascii_lowercase())) {
                screen = l;
            }
        }
        // The empire screen shows its chosen tab's layout.
        if screen.name == main_screen::EMPIRE_SCREEN {
            let tab = moo3_client::dev_plans::TABS.get(self.empire_tab);
            if let Some(l) = tab.and_then(|t| self.all.get(&t.1.to_ascii_lowercase())) {
                screen = l;
            }
        }
        // The Personnel screen as the original lays it out with ESPIONAGE
        // open.
        if screen.name == personnel::SCREEN && self.personnel.espionage {
            if let Some(l) = self
                .all
                .get(&personnel::ESPIONAGE_SCREEN.to_ascii_lowercase())
            {
                screen = l;
            }
        }
        let mut content =
            main_screen::screen_content(&screen.name, state, player, &self.names, queued);
        if screen.name == main_screen::TECH_SCREEN {
            let picks = main_screen::ResearchPicks {
                school: self.tech_school,
                upcoming: self.tech_upcoming,
                info_bar: self.tech_info_bar,
                overview_bar: self.tech_overview_bar,
                item: self.tech_item,
            };
            main_screen::research_details(&mut content, state, player, &self.names, picks);
            // The school lines are drawn from their template
            // ([`Hud::school_lines`]); a plain table only without it.
            if moo3_client::screen::child_named(screen, "SchoolsR", main_screen::SCHOOL_LINE)
                .is_some()
            {
                content.tables.retain(|t| t.rect != "SchoolsR");
            }
            // The research items' bar.
            let me = main_screen::shown_empire(state, player).and_then(|id| state.empire(id));
            let total = me.map_or(0, |e| main_screen::research_item_apps(e).len());
            let tall = moo3_client::screen::areas(screen, [0.0, 0.0], &View::default())
                .into_iter()
                .find(|a| a.name == main_screen::RESEARCH_ITEMS)
                .map_or(0.0, |a| a.size[1]);
            let fit = Self::research_items_fit(total, tall);
            let bar = self.tech_items_bar;
            bar.show_thumb("RItmsShk", fit, &mut content.view);
        }
        if screen.name == personnel::SCREEN {
            let office = self.office(state, player, queued);
            content = personnel::leaders_content(&office, &self.personnel);
        }
        if screen.name == personnel::ESPIONAGE_SCREEN {
            let office = self.office(state, player, queued);
            content = personnel::espionage_content(&office, &self.personnel);
            office.bars(screen, &self.personnel, &mut content.view);
        }
        if screen.name == moo3_client::dev_plans::SCREEN {
            content.view = moo3_client::dev_plans::view(
                state,
                player,
                queued,
                self.strings.as_ref(),
                &self.plan_picks,
            );
        }
        if screen.name == main_screen::FINANCE_TABS[0].1 {
            let (view, _) = main_screen::budget_tab(
                self.budget_item,
                &self.budget_sliders,
                state,
                player,
                queued,
                self.strings.as_ref(),
            );
            content.view = view;
        }
        if let (true, Some(i)) = (
            screen.name == main_screen::EMPIRE_SCREEN,
            Some(self.policy.unwrap_or(0)),
        ) {
            let key = main_screen::policy_details(i, state, player, queued, self.government_pick);
            let words = key
                .and_then(|k| self.strings.as_ref()?.get(&k))
                .unwrap_or_default();
            content
                .view
                .texts
                .insert("PolDescR".into(), words.to_owned());
        }
        if let (true, Some(them)) = (screen.name == main_screen::VICTORY_SCREEN, self.analysed) {
            if let Some(view) = main_screen::victory_view(state, player, them, &self.names, queued)
            {
                content.view = view;
            }
        }
        if screen.name == main_screen::VICTORY_SCREEN && self.victory_tab > 0 {
            content
                .view
                .hide
                .push(main_screen::VICTORY_OVERVIEW_RECT.into());
        }
        if let (true, Some((star, orbit))) = (
            screen.name == main_screen::BUILD_QUEUE_SCREEN,
            self.build_at,
        ) {
            content = main_screen::build_queue_content(
                state,
                player,
                &self.names,
                star,
                orbit,
                self.build_pick,
                self.build_entry,
                queued,
            )
            .unwrap_or_default();
        }
        if screen.name == main_screen::FOREIGN_OFFICE && (self.fo_diplomacy || self.fo_senate) {
            content.view.hide.push(main_screen::FOREIGN_MATRIX.into());
            content.tables.clear();
        } else if screen.name == main_screen::FOREIGN_OFFICE {
            if let Some(game) = self.matrix_game(state, player) {
                content.view = View::default();
                self.fo_matrix.fill(&game, &mut content.view);
            }
        }
        if screen.name == main_screen::TECH_SCREEN {
            let tab = main_screen::TECH_TABS[usize::from(self.tech_matrix)];
            let over = [main_screen::TECH_BACK, tab].map(str::to_owned);
            content.view.raise.extend(over);
        }
        if screen.name == main_screen::TECH_SCREEN && self.tech_matrix {
            content
                .view
                .hide
                .push(main_screen::TECH_RESEARCH_PANEL.into());
            content.tables.clear();
        }
        if screen.name == main_screen::PLANETS_SCREEN {
            if let Some(id) = main_screen::shown_empire(state, player) {
                let (mut view, mut table, _) =
                    main_screen::planets_list(state, id, &self.names, self.planet_picks());
                let shown = main_screen::planet_detail_words(&self.names);
                view.texts.insert(
                    main_screen::PLANET_DETAILS_BOX.into(),
                    shown.get(self.planet_details).cloned().unwrap_or_default(),
                );
                // The lines are drawn from their templates
                // ([`Hud::planet_lines`]); a plain table only without them.
                let lines = table.rows.len();
                let list = moo3_client::screen::areas(screen, [0.0; 2], &View::default());
                if let Some(list) = list.iter().find(|a| a.name == main_screen::PLANET_LIST) {
                    let fit = main_screen::planet_fit(lines, list);
                    table.rows.drain(..self.planet_bar.first(fit));
                    self.planet_bar
                        .show(screen, main_screen::PLANET_SCROLL, fit, &mut view);
                }
                // The order buttons show (the original's
                // `but_radio02_2pb`), each greyed by its own test, and all
                // of them until a planet is picked (`0x4cd6c0`).
                for (b, rect) in main_screen::PLANET_ORDER_RECTS.iter().enumerate() {
                    let shows = self
                        .planet_pick
                        .and_then(|at| main_screen::planet_order_shows(state, id, b, at, queued));
                    view.checks.insert((*rect).into(), shows == Some(true));
                    if shows.is_none() {
                        view.buttons.insert((*rect).into(), 3);
                    }
                }
                content.view = view;
                content.tables = if self
                    .all
                    .contains_key(&main_screen::PLANET_LINE.to_ascii_lowercase())
                {
                    Vec::new()
                } else {
                    vec![table]
                };
            }
        }
        if screen.name == main_screen::SHIPYARDS && self.ship_fleets {
            content = main_screen::ScreenContent::default();
            content.view.hide.push(main_screen::DESIGN_TAB_PANEL.into());
        } else if screen.name == main_screen::SHIPYARDS && self.design_current {
            if let Some((mut view, bucket, ..)) =
                main_screen::current_design_view(state, player, &self.names, self.current_picks)
            {
                if let Some(name) = self.typed_current_name() {
                    view.texts
                        .insert(main_screen::DESIGN_NAME.into(), name.shown());
                }
                // CURRENT DESIGNS' own layout goes where NEW DESIGN's is.
                view.hide.push(main_screen::NEW_DESIGN_TAB.into());
                view.hide.push(main_screen::DESIGN_TAB_STRIPS[1].into());
                // The open tab's words are white, the other's grey, as
                // the original's (NEW DESIGN's layout copy has them the
                // other way round).
                for (words, colour) in main_screen::DESIGN_TAB_WORDS {
                    view.colours.insert(words.into(), colour);
                }
                self.item_info_thumb(state, player, &mut view);
                let fit = design_lists::PARTS.fit(bucket.rows.len());
                self.parts_bar
                    .show_thumb(design_lists::PARTS.thumb, fit, &mut view);
                content.view = view;
                content.tables = vec![bucket];
            }
        } else if screen.name == main_screen::SHIPYARDS {
            if let Some((mut view, parts)) =
                main_screen::new_design_view(state, player, &self.names, &self.new_design)
            {
                view.hide.push(main_screen::DESIGN_TAB_STRIPS[0].into());
                self.item_info_thumb(state, player, &mut view);
                let fit = design_lists::PARTS.fit(parts.rows.len());
                self.parts_bar
                    .show_thumb(design_lists::PARTS.thumb, fit, &mut view);
                content.view = view;
                content.tables = vec![parts];
            }
        }
        if screen.name == "Sitrep_screen" {
            use moo3_client::sitrep;
            let (cycle, turn) = sitrep::header(state, self.strings.as_ref());
            content.view.texts.insert("GalcCycR".into(), cycle);
            content.view.texts.insert("GameTrnR".into(), turn);
            for (name, bit) in sitrep::FILTERS {
                content
                    .view
                    .checks
                    .insert(name.into(), self.sitrep_filters & bit != 0);
            }
            let list = moo3_client::screen::areas(screen, [0.0; 2], &View::default());
            if let Some(list) = list.iter().find(|a| a.name == "ReprtRct") {
                let fit = scroll_bar::fit(list, &self.sitrep_heights());
                self.sitrep_bar
                    .show(screen, &list.name, fit, &mut content.view);
            }
            // The reports are drawn from their templates
            // ([`Hud::sitrep_items`]); a plain list only without them.
            if !self
                .all
                .contains_key(&sitrep::template(sitrep::Severity::Green).to_ascii_lowercase())
            {
                content.tables.push(sitrep::table(&self.shown_sitrep()));
            }
        }
        Some((screen, main_screen::screen_origin(screen), content))
    }

    /// The Personnel screen's part of the game.
    fn office<'a>(
        &'a self,
        state: &'a GameState,
        player: Option<EmpireId>,
        queued: &'a [Command],
    ) -> personnel::Office<'a> {
        personnel::Office {
            state,
            player,
            queued,
            strings: self.strings.as_ref(),
        }
    }

    /// The Personnel screen's panels laid over it: LIST OF SPIES, and
    /// AGENT INSERTION over that, while they are open.
    fn personnel_panels(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Vec<(
        &moo3_data::layout::Layout,
        [f32; 2],
        main_screen::ScreenContent,
    )> {
        let mut out = Vec::new();
        let p = &self.personnel;
        if screen.name != personnel::ESPIONAGE_SCREEN || !p.spy_list {
            return out;
        }
        let Some(list) = self.all.get(&personnel::SPIES_TAB.to_ascii_lowercase()) else {
            return out;
        };
        let Some(at) = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == personnel::RIGHT_AT)
            .map(|a| a.at)
        else {
            return out;
        };
        let office = self.office(state, player, queued);
        let mut content = personnel::spy_list_content(&office, p);
        office.bars(list, p, &mut content.view);
        let inside = moo3_client::screen::areas(list, at, &View::default())
            .into_iter()
            .find(|a| a.name == personnel::INSERTION_AT)
            .map(|a| a.at);
        out.push((list, at, content));
        if let (true, Some(at), Some(panel)) = (
            p.inserting && !self.movers.insertion.moving(),
            inside,
            self.all.get(&personnel::INSERTION.to_ascii_lowercase()),
        ) {
            let mut content = personnel::insertion_content(&office, p);
            office.bars(panel, p, &mut content.view);
            out.push((panel, at, content));
        }
        out
    }

    /// The strut that joins AGENT INSERTION, in its place at `at`, to its
    /// tab.
    fn insertion_strut(&self, at: [f32; 2], painter: &mut InstallPainter<'_>) -> Vec<Placed> {
        self.layout_named(personnel::INSERTION_STRUT)
            .map(|strut| lay_out(strut, at, &View::default(), painter))
            .unwrap_or_default()
    }

    /// AGENT INSERTION on its way: its ground and its strut.
    fn sliding_insertion(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let slab = || {
            let (_, way) = self.movers.insertion.way()?;
            let areas = |l, at| moo3_client::screen::areas(l, at, &View::default());
            let page = areas(screen, origin);
            let page = page.iter().find(|a| a.name == personnel::RIGHT_AT)?.at;
            let list = areas(self.layout_named(personnel::SPIES_TAB)?, page);
            let room = list.iter().find(|a| a.name == personnel::INSERTION_AT)?;
            let opens =
                |a: &&moo3_client::screen::Area| a.opens.as_deref() == Some(personnel::INSERTION);
            let tab = list.iter().find(opens)?;
            let size = |name: &str| self.layout_named(name)?.roots().next()?.size();
            let aperture = moo3_client::slide::Aperture {
                room: (room.at, room.size),
                tab: (tab.at, tab.size),
                panel: (room.at, size(personnel::INSERTION)?),
                strut: size(personnel::INSERTION_STRUT)?,
                sideways: false,
            };
            Some((room.at, aperture.at(way)))
        };
        let Some((room, (at, size))) = slab() else {
            return Vec::new();
        };
        let mut out = self.insertion_strut(room, painter);
        moo3_client::screen::cover_rect(at, size);
        if let Some(ground) = moo3_client::screen::Painter::picture(painter, "c1vii_2_2pb") {
            out.extend(Placed::nine_slice(&ground, at, size));
        }
        out
    }

    /// What a click on the Personnel screen hit: in a panel over it (the
    /// panel's name), or on the screen; the rect's name and target, and
    /// the row of the list under it with that list's rect.
    fn personnel_hit(
        &self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<PersonnelHit> {
        let (screen, origin, content) = self.open_content(state, player, queued)?;
        if screen.name != personnel::SCREEN && screen.name != personnel::ESPIONAGE_SCREEN {
            return None;
        }
        let panels = self.personnel_panels(screen, origin, state, player, queued);
        let all = std::iter::once((screen, origin, content)).chain(panels);
        let mut found: Option<PersonnelHit> = None;
        // The topmost panel takes the click.
        for (layout, at, content) in all {
            let parts = moo3_client::screen::areas(layout, at, &content.view);
            if layout.name != screen.name && !parts.first().is_some_and(|a| a.contains(q)) {
                continue;
            }
            let rect = moo3_client::screen::hit(&parts, q);
            let office = self.office(state, player, queued);
            let list = office.list_at(&self.personnel, &self.all, layout, &parts, q);
            // LIST OF SPIES' page lies over the tabs beside its place, which
            // still take the clicks it has no use for.
            let on_tab = found.as_ref().is_some_and(|h| {
                let opens = h.opens.as_deref();
                opens == Some(personnel::AGENTS_TAB) || opens == Some(personnel::SPIES_TAB)
            });
            if layout.name == personnel::SPIES_TAB && rect.is_none() && list.is_none() && on_tab {
                continue;
            }
            found = Some(PersonnelHit {
                panel: layout.name.clone(),
                name: rect.map(hit_name).unwrap_or_default(),
                opens: rect.and_then(|a| a.opens.clone()),
                list,
                parts,
            });
        }
        found
    }

    /// A click on the Personnel screen: its tabs, the espionage tab's
    /// buttons and lists, and the panels over it. `None` when the click is
    /// not the screen's.
    fn personnel_click(
        &mut self,
        q: [f32; 2],
        right: bool,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Option<Command>> {
        let hit = self.personnel_hit(q, state, player, queued)?;
        if hit.opens.is_some() && self.tabs_wait() {
            return Some(None);
        }
        let mut p = std::mem::take(&mut self.personnel);
        let office = self.office(state, player, queued);
        let double = self.double && !right;
        let acts = personnel_press(&office, &mut p, &hit, q, double, right);
        self.personnel = p;
        let mut orders = Vec::new();
        for act in acts? {
            match act {
                personnel::Act::Queue(c) => orders.push(c),
                personnel::Act::Withdraw(c) => self.withdrawn.push(c),
            }
        }
        self.ground_orders.extend(orders);
        Some(None)
    }

    /// The mouse wheel over a list of the Personnel screen at window point
    /// `p`: whether it was over one.
    fn personnel_wheel(
        &mut self,
        p: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        let Some(hit) = self.personnel_hit(q, state, player, queued) else {
            return false;
        };
        let mut picks = std::mem::take(&mut self.personnel);
        let list = match hit.list {
            Some(personnel::Pressed::Row(list, _) | personnel::Pressed::Bar(list, _)) => Some(list),
            None => None,
        };
        let layout = self.all.get(&hit.panel.to_ascii_lowercase());
        let over = match (list, layout) {
            (Some(list), Some(layout)) => {
                let office = self.office(state, player, queued);
                office.scroll(&mut picks, layout, list, by);
                true
            }
            _ if personnel::on_about(&hit.parts, q) => {
                picks.scroll_about(by);
                true
            }
            _ => false,
        };
        self.personnel = picks;
        over
    }

    /// The open policy panel: its layout, where it goes and its view.
    /// The technology screen's MATRIX panel, where it goes, and what it
    /// shows, while that tab is chosen.
    fn tech_panel(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(
        &moo3_data::layout::Layout,
        [f32; 2],
        main_screen::ScreenContent,
    )> {
        if screen.name != main_screen::TECH_SCREEN || !self.tech_matrix {
            return None;
        }
        let layout = self
            .all
            .get(&main_screen::TECH_MATRIX.to_ascii_lowercase())?;
        let at = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::TECH_PANEL)?
            .at;
        let _ = queued;
        let mut content = main_screen::matrix_content(
            state,
            self.matrix_viewed(state, player),
            &self.names,
            self.tech_school,
            self.matrix_pick,
            self.matrix_info_bar,
        );
        if let Some((rows, bar)) = self.matrix_rows(state, player) {
            let fit = main_screen::matrix_fit(rows.len());
            bar.show_thumb("MatrxShk", fit, &mut content.view);
        }
        Some((layout, at, content))
    }

    /// The empire whose technology the MATRIX shows.
    fn matrix_viewed(&self, state: &GameState, player: Option<EmpireId>) -> Option<EmpireId> {
        let me = main_screen::shown_empire(state, player)?;
        let listed = |e: &EmpireId| main_screen::matrix_empires(state, me).contains(e);
        Some(self.matrix_empire.filter(listed).unwrap_or(me))
    }

    /// The technology screen's tab as it opens: on the player's own
    /// technology and the first school (`0x45b4f0`, `0x458de7`), and so on
    /// that school's first possibility (`0x457a00`).
    fn tech_tab_opens(&mut self, state: &GameState) {
        if let Some(&first) = main_screen::school_order(state).first() {
            self.tech_school = first;
        }
        self.tech_upcoming = None;
        self.tech_info_bar = Bar::default();
        self.tech_items_bar = Bar::default();
        self.tech_overview_bar = Bar::default();
        self.matrix_empire = None;
        self.list_open = None;
        self.matrix_pick = None;
        self.matrix_scroll = None;
        self.matrix_info_bar = Bar::default();
    }

    /// Gives line `row` of the RESEARCH tab the share `to` works out of its
    /// own, in the tab's own copy.
    fn move_school(
        &mut self,
        row: usize,
        to: impl FnOnce(u8) -> u8,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) {
        let e = main_screen::shown_empire(state, player).and_then(|id| state.empire(id));
        let Some(e) = e else { return };
        let mut shares = self.school_shares(state, e, queued);
        let Some(now) = main_screen::school_share(state, &shares, row) else {
            return;
        };
        let to = to(now);
        if to != now {
            main_screen::set_school(state, e, &mut shares, row, to, queued);
            self.tech_shares = Some(shares);
        }
    }

    /// The schools' shares as the RESEARCH tab shows them.
    fn school_shares(
        &self,
        state: &GameState,
        e: &moo3_sim::Empire,
        queued: &[Command],
    ) -> Vec<u8> {
        let own = self.tech_shares.clone();
        own.unwrap_or_else(|| main_screen::school_shares(state, e, queued))
    }

    /// The held arrow or track of a school line moves its share again, with
    /// the pointer at `p` (in the window).
    fn school_again(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) {
        let x = (p[0] - self.fit.1[0]) / self.fit.0;
        if let Some(held) = self.tech_held {
            let to = |now| held.again(now, x);
            self.move_school(held.row, to, state, player, queued);
        }
    }

    /// The pointer at `p` (in the window) with the left button held: whether
    /// it drags a school's thumb.
    fn school_drag(&mut self, p: [f32; 2]) -> bool {
        let x = (p[0] - self.fit.1[0]) / self.fit.0;
        self.tech_held.as_mut().is_some_and(|h| h.drag(x))
    }

    /// The left button let go at `p` (in the window): whether it held a
    /// school's slider. A dragged thumb gives its share now (`0x458320`).
    fn school_drop(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        self.school_drag(p);
        let Some(held) = self.tech_held.take() else {
            return false;
        };
        if let Some(to) = held.dropped() {
            self.move_school(held.row, |_| to, state, player, queued);
        }
        true
    }

    /// Whether the Finance screen shows its budget tab.
    fn budget_open(&self) -> bool {
        self.open.as_deref() == Some("MainUI_FinancePanel_Frame") && self.finance_tab == 0
    }

    /// Where the budget tab's first slider track starts, while the tab
    /// shows.
    fn budget_track(&self) -> Option<[f32; 2]> {
        let at = self.budget_at.get().filter(|_| self.budget_open())?;
        Some([0, 1].map(|i| at[i] + main_screen::SLIDER_BAR[i]))
    }

    /// A press at `q` (in the layout) on a spending slider: the sliders
    /// after it and the orders that takes.
    fn budget_press(
        &self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(BudgetSliders, Vec<Command>)> {
        let at = self.budget_track()?;
        let row = (0..main_screen::SLIDER_ITEMS.len()).find(|row| {
            let y = at[1] + main_screen::SLIDER_ROW * *row as f32;
            (y..y + 15.0).contains(&q[1])
        })?;
        self.move_budget(state, player, queued, |s, now| {
            s.press(row, q[0] - at[0], now)
        })
    }

    /// The spending sliders with one moved by `how`, and the orders that
    /// takes.
    fn move_budget(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        how: impl FnOnce(&mut BudgetSliders, &BudgetShares) -> Option<BudgetShares>,
    ) -> Option<(BudgetSliders, Vec<Command>)> {
        let e = state.empire(main_screen::shown_empire(state, player)?)?;
        let now = main_screen::slider_shares(state, e, queued);
        let mut sliders = self.budget_sliders.clone();
        let to = how(&mut sliders, &now)?;
        Some((sliders, main_screen::slider_orders(state, e, &to, queued)))
    }

    /// How far along the tracks the pointer at `p` (in the window) is.
    fn budget_along(&self, p: [f32; 2]) -> Option<f32> {
        Some((p[0] - self.fit.1[0]) / self.fit.0 - self.budget_track()?[0])
    }

    /// The held arrow or track of a spending slider steps again, with the
    /// pointer at `p` (in the window).
    fn budget_again(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) {
        let Some(x) = self.budget_along(p) else {
            return;
        };
        let moved = self.move_budget(state, player, queued, |s, now| Some(s.step(x, now)));
        if let Some((sliders, orders)) = moved {
            self.budget_sliders = sliders;
            self.ground_orders.extend(orders);
        }
    }

    /// The pointer at `p` (in the window) with the left button held: whether
    /// it drags a spending slider's thumb.
    fn budget_drag(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let moved = self
            .budget_along(p)
            .and_then(|x| self.move_budget(state, player, queued, |s, now| s.drag(x, now)));
        let Some((sliders, orders)) = moved else {
            return false;
        };
        self.budget_sliders = sliders;
        self.ground_orders.extend(orders);
        true
    }

    /// The orders the budget tab gives as it opens, and again as it closes
    /// or the turn `ends` with it open: every slider's share as it stands,
    /// at what that costs now (`0x421ee0`, `0x4228b0`).
    fn budget_orders(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        ends: bool,
    ) -> Vec<Command> {
        let open = self.budget_open();
        let turned = self.budget_sliders.shown(open);
        let e = player.and_then(|id| state.empire(id));
        match e {
            Some(e) if turned || (ends && open) => {
                let shares = main_screen::slider_shares(state, e, queued);
                main_screen::slider_orders(state, e, &shares, queued)
            }
            _ => Vec::new(),
        }
    }

    /// The Technology screen's orders for the shares moved on it, once it
    /// has closed or as the turn `ends` with it open.
    fn school_orders(&mut self, state: &GameState, ends: bool) -> Vec<Command> {
        let open = self.open.as_deref() == Some("MainUI_TechPanel_Frame");
        if open && !ends {
            return Vec::new();
        }
        self.tech_held = None;
        let shares = self.tech_shares.take();
        shares.map_or_else(Vec::new, |s| main_screen::school_orders(state, &s))
    }

    /// The technology matrix's rows for the picked school and the first
    /// one shown.
    fn matrix_rows(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<(Vec<main_screen::MatrixRow>, Bar)> {
        let e = state.empire(self.matrix_viewed(state, player)?)?;
        let rows = main_screen::matrix_rows(state, e, &self.names, self.tech_school);
        let bar = self.matrix_scroll.unwrap_or_else(|| {
            let first = main_screen::matrix_first_row(state, e, &rows);
            Self::matrix_bar(&rows, first)
        });
        Some((rows, bar))
    }

    /// The matrix's bar with row `first` at the top of the box.
    fn matrix_bar(rows: &[main_screen::MatrixRow], first: usize) -> Bar {
        let above = first as f32 * main_screen::MATRIX_ROW_STEP;
        Bar::at(above, main_screen::matrix_fit(rows.len()))
    }

    /// The matrix's list box: where its rows start, and how big it is.
    fn matrix_box(panel: &moo3_data::layout::Layout, at: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
        let back = moo3_client::screen::areas(panel, at, &View::default())
            .into_iter()
            .find(|a| a.name == "MatrxBkg")?;
        Some((
            [back.at[0] + 1.0, back.at[1] + 1.0],
            [back.size[0] - 2.0, back.size[1] - 2.0],
        ))
    }

    /// The technology matrix's rows that show, from their template.
    fn matrix_pieces(
        &self,
        panel: &moo3_data::layout::Layout,
        at: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(template) = self
            .all
            .get(&main_screen::MATRIX_LEVEL.to_ascii_lowercase())
        else {
            return out;
        };
        let Some(root) = template.roots().next() else {
            return out;
        };
        let (Some((rows, bar)), Some((list, size))) =
            (self.matrix_rows(state, player), Self::matrix_box(panel, at))
        else {
            return out;
        };
        let above = bar.above(main_screen::matrix_fit(rows.len()));
        let heights = vec![main_screen::MATRIX_ROW_STEP; rows.len()];
        for (i, y) in scroll_bar::showing(&heights, above, size[1]) {
            let row = &rows[i];
            let mut v = row.view.clone();
            for (slot, app) in row.apps.iter().enumerate() {
                if self.matrix_pick == Some(*app) {
                    // The picked one is lit.
                    let tile = format!("TechApp{slot}/{}", main_screen::MATRIX_PICKED);
                    v.unlit.retain(|u| *u != tile);
                    v.colours
                        .insert(main_screen::matrix_name_rect(slot), [0; 3]);
                }
            }
            let to = [list[0], list[1] + y];
            out.extend(moo3_client::screen::lay_out_node_at(
                template, root, to, &v, painter,
            ));
        }
        // A row over the box's edge is cut there.
        let (lo, hi) = (list[1], list[1] + size[1]);
        out.into_iter()
            .filter_map(|p| moo3_client::image::clipped(p, [f32::MIN, lo], [f32::MAX, hi]))
            .collect()
    }

    /// The victory screen's HISTORY or STATUS tab, where it goes, and what
    /// it shows, while one is chosen.
    fn victory_panel(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<(
        &moo3_data::layout::Layout,
        [f32; 2],
        main_screen::ScreenContent,
    )> {
        if screen.name != main_screen::VICTORY_SCREEN || self.victory_tab == 0 {
            return None;
        }
        let name = main_screen::VICTORY_TABS.get(self.victory_tab - 1)?;
        let layout = self.all.get(&name.to_ascii_lowercase())?;
        let at = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::VICTORY_TAB_AT)?
            .at;
        let content = if self.victory_tab == 1 {
            let me = main_screen::shown_empire(state, player)?;
            let them = self.history_pick.unwrap_or(main_screen::Shown::Empire(me));
            let mut c = main_screen::victory_history(state, me, them, &self.names, &self.history);
            history_bars(&self.history, layout, at, state, me, &mut c.view);
            c
        } else {
            let mut c =
                main_screen::victory_status(state, player, &self.names, self.expedition_size);
            main_screen::scroll_expeditions(layout, self.expedition_bar, &mut c.view);
            c
        };
        Some((layout, at, content))
    }

    /// The victory screen as it opens (`0x461490`): the overview's first
    /// empire, HISTORY's own, the smallest expedition.
    fn victory_opens(&mut self) {
        self.analysed = None;
        self.history_pick = None;
        self.history.turn = None;
        self.history.opens();
        self.list_open = None;
        self.expedition_size = 0;
        self.expedition_bar = Bar::default();
    }

    /// Another of the victory screen's tabs.
    fn show_victory_tab(&mut self, tab: usize) {
        if tab == 1 && self.victory_tab != 1 {
            self.history.opens();
        }
        // STATUS is made anew too, its list at the top.
        if tab == 2 && self.victory_tab != 2 {
            self.expedition_bar = Bar::default();
        }
        self.victory_tab = tab;
    }

    /// The wheel turned `by` presses of an arrow at `q` over a HISTORY panel. The graph
    /// goes up or down, never sideways: the original asks the bar down its
    /// side first (`0x6ed770`, `0x706c10`). The list goes by its rows.
    fn history_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        let Some(me) = main_screen::shown_empire(state, player) else {
            return;
        };
        let parts = match self.end_history(state, player) {
            Some((_, panel, at, c)) => moo3_client::screen::areas(panel, at, &c.view),
            None => {
                let open = self.open_content(state, player, &[]);
                let panel = open.and_then(|(s, o, _)| self.victory_panel(s, o, state, player));
                let Some((panel, at, c)) = panel else {
                    return;
                };
                moo3_client::screen::areas(panel, at, &c.view)
            }
        };
        let over = |name: &str| parts.iter().find(|a| a.name == name && a.contains(q));
        if let Some(rect) = over(main_screen::GRAPH_RECT) {
            let size = main_screen::history_graph(state, me, &self.history, rect.size).size;
            let [_, down] = main_screen::graph_fits(size, rect.size);
            self.history.down = self.history.down.step(by, down);
        } else if over(main_screen::HISTORY_LIST).is_some() {
            let rows = main_screen::history_list(state, me, self.history.all).len();
            self.history.scroll(rows, by);
        }
    }

    /// The wheel turned `by` presses of an arrow at `q` over the STATUS tab's list.
    fn expedition_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        let open = self.open_content(state, player, &[]);
        let panel = open.and_then(|(s, o, _)| self.victory_panel(s, o, state, player));
        let Some((panel, at, c)) = panel else {
            return;
        };
        let parts = moo3_client::screen::areas(panel, at, &c.view);
        let mut lists = parts
            .iter()
            .filter(|a| a.name == main_screen::EXPEDITION_LIST);
        if lists.any(|a| a.contains(q)) {
            let fit = main_screen::expedition_fit(panel, &c.view);
            self.expedition_bar = self.expedition_bar.step(by, fit);
        }
    }

    /// The STATUS tab's lines on the expeditions, each laid out from its
    /// template in its phase's row.
    fn expedition_lines(
        &self,
        panel: &moo3_data::layout::Layout,
        at: [f32; 2],
        view: &View,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let (name, rect) = main_screen::EXPEDITION_LINE;
        let Some(me) = main_screen::shown_empire(state, player) else {
            return out;
        };
        let Some(template) = self.all.get(&name.to_ascii_lowercase()) else {
            return out;
        };
        let Some(node) = template.nodes.iter().find(|n| n.name.text() == rect) else {
            return out;
        };
        let parts = moo3_client::screen::areas(panel, at, view);
        let list = parts
            .iter()
            .find(|a| a.name == main_screen::EXPEDITION_LIST);
        let Some(list) = list else {
            return out;
        };
        for (row, lines) in main_screen::expedition_rows(state, &self.names, me) {
            let Some(row) = parts.iter().find(|a| a.name == row) else {
                continue;
            };
            for (i, words) in lines.into_iter().enumerate() {
                let to = [
                    row.at[0] + main_screen::EXPEDITION_WORDS,
                    row.at[1] + i as f32 * main_screen::EXPEDITION_STEP,
                ];
                let mut v = View::default();
                v.texts.insert(rect.into(), words);
                out.extend(moo3_client::screen::lay_out_node_at(
                    template, node, to, &v, painter,
                ));
            }
        }
        scroll_bar::within(out, list)
    }

    /// The FLEETS list: a row of `FleetList_ForceItem` for each line, its
    /// middle part from the line's kind, and the picked one lit
    /// (`FleetList_FleetHL`); then the open drop-down's list over all.
    #[allow(clippy::too_many_arguments)]
    fn fleet_items(
        &self,
        panel: &moo3_data::layout::Layout,
        at: [f32; 2],
        view: &View,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(me) = main_screen::shown_empire(state, player) else {
            return out;
        };
        let areas = moo3_client::screen::areas(panel, at, view);
        let Some(list) = areas.iter().find(|a| a.name == main_screen::FLEET_LIST) else {
            return out;
        };
        let root = |name: &str| {
            let l = self.all.get(&name.to_ascii_lowercase())?;
            let n = l
                .nodes
                .iter()
                .find(|n| n.kind == moo3_data::layout::Kind::Rect)?;
            Some((l, n))
        };
        let Some((item_layout, item_node)) = root(main_screen::FLEET_ITEM) else {
            return out;
        };
        let rows = main_screen::FLEET_LIST_SHOWN;
        let picks = self.fleet_picks_now(state, player);
        let lines = main_screen::fleet_lines(state, me, picks, &self.names);
        for (i, line) in lines
            .into_iter()
            .skip(picks.first[0])
            .take(rows)
            .enumerate()
        {
            let Some((item, var_name, var)) =
                main_screen::fleet_item(state, me, line, &self.names, queued)
            else {
                continue;
            };
            let to = [
                list.at[0],
                list.at[1] + i as f32 * main_screen::FLEET_ITEM_STEP,
            ];
            // The row's ground, paled when it is picked, then its cells.
            let ground = main_screen::fleet_ground(state, line, queued);
            if let Some(image) = moo3_client::screen::Painter::picture(painter, ground) {
                let size = item_node.size().unwrap_or_default();
                out.extend(Placed::nine_slice(&image, to, size));
            }
            if picks.line == Some(line) {
                if let Some((hl, hn)) = root("FleetList_FleetHL") {
                    out.extend(moo3_client::screen::lay_out_node_at(
                        hl,
                        hn,
                        to,
                        &View::default(),
                        painter,
                    ));
                }
            }
            out.extend(moo3_client::screen::lay_out_node_at(
                item_layout,
                item_node,
                to,
                &item,
                painter,
            ));
            // The middle part's root (`_vari`) says where in the row it goes.
            if let Some((vl, vn)) = root(var_name) {
                let slot = vn.position().unwrap_or_default();
                let to = [to[0] + slot[0], to[1] + slot[1]];
                out.extend(moo3_client::screen::lay_out_node_at(
                    vl, vn, to, &var, painter,
                ));
            }
        }
        out.extend(self.fleet_ship_items(&areas, picks, state, player, queued, painter));
        out
    }

    /// The FLEETS tab's picks with its line as the list shows it picked:
    /// the first line when none is (`0x515440`).
    fn fleet_picks_now(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> main_screen::FleetPicks {
        match main_screen::shown_empire(state, player) {
            Some(me) => main_screen::with_line(state, me, self.fleet_picks, &self.names),
            None => self.fleet_picks,
        }
    }

    /// The FLEETS tab sorts its list anew each time it comes up.
    fn note_fleets_tab(&mut self, state: &GameState, player: Option<EmpireId>) {
        let up = self.ship_fleets && self.open.as_deref() == Some(main_screen::SHIPYARDS_FRAME);
        if up && !self.fleets_up {
            self.sort_fleets_again(state, player);
        }
        self.fleets_up = up;
    }

    fn sort_fleets_again(&mut self, state: &GameState, player: Option<EmpireId>) {
        if let Some(me) = main_screen::shown_empire(state, player) {
            self.fleet_picks = main_screen::sort_fleets(state, me, self.fleet_picks, &self.names);
        }
    }

    /// How many rows each FLEETS list has and shows: the task forces', the
    /// ships'.
    fn fleet_list_sizes(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        picks: main_screen::FleetPicks,
    ) -> [(usize, usize); 2] {
        let lines = main_screen::shown_empire(state, player).map_or(0, |me| {
            main_screen::fleet_lines(state, me, picks, &self.names).len()
        });
        let ships = main_screen::fleet_ship_rows(state, player, picks, &self.names, &[]).len();
        [
            (lines, main_screen::FLEET_LIST_SHOWN),
            (ships, main_screen::SHIP_LIST_SHOWN),
        ]
    }

    /// Scroll the FLEETS list under `q` by `by` rows.
    fn fleets_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        let list = usize::from(q[0] >= main_screen::FLEET_SHIPS_SIDE);
        let mut picks = self.fleet_picks_now(state, player);
        let (total, shown) = self.fleet_list_sizes(state, player, picks)[list];
        let last = total.saturating_sub(shown);
        picks.first[list] = picks.first[list].saturating_add_signed(by).min(last);
        self.fleet_picks = picks;
    }

    /// The ship list's rows, each from its template (`0x514310`), the
    /// picked one lit under its words (`FleetList_ShipHL`).
    fn fleet_ship_items(
        &self,
        areas: &[moo3_client::screen::Area],
        picks: main_screen::FleetPicks,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(area) = areas.iter().find(|a| a.name == main_screen::FLEET_SHIPS) else {
            return out;
        };
        let template = |name: &str| {
            let l = self.all.get(&name.to_ascii_lowercase())?;
            Some((l, l.roots().next()?))
        };
        let Some((layout, root)) = template(main_screen::SHIP_ITEM) else {
            return out;
        };
        let rows = main_screen::fleet_ship_rows(state, player, picks, &self.names, queued);
        let fit = main_screen::SHIP_LIST_SHOWN;
        for (i, row) in rows.iter().skip(picks.first[1]).take(fit).enumerate() {
            let y = area.at[1] + i as f32 * main_screen::SHIP_ITEM_STEP;
            let at = [area.at[0], y];
            if i + picks.first[1] == picks.ship {
                if let Some((l, r)) = template(main_screen::SHIP_ITEM_LIT) {
                    out.extend(moo3_client::screen::lay_out_node_at(
                        l,
                        r,
                        at,
                        &View::default(),
                        painter,
                    ));
                }
            }
            let view = main_screen::ship_row_view(row, &self.names);
            out.extend(moo3_client::screen::lay_out_node_at(
                layout, root, at, &view, painter,
            ));
        }
        out
    }

    /// The shipyards' FLEETS tab, where it goes, and what it shows, while
    /// it is chosen; and its task force buttons, where they go, when a
    /// task force is picked, their words from its marks.
    #[allow(clippy::type_complexity)]
    fn fleets_panels(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(
        (
            &moo3_data::layout::Layout,
            [f32; 2],
            main_screen::ScreenContent,
        ),
        Option<(
            &moo3_data::layout::Layout,
            [f32; 2],
            main_screen::ScreenContent,
        )>,
    )> {
        if screen.name != main_screen::SHIPYARDS || !self.ship_fleets {
            return None;
        }
        let layout = self
            .all
            .get(&main_screen::FLEETS_TAB.to_ascii_lowercase())?;
        let at = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::FLEETS_TAB_AT)?
            .at;
        let picks = self.fleet_picks_now(state, player);
        let mut content = main_screen::fleets_content(state, player, picks, &self.names);
        // Each list's scroll bar: its thumb, or none when all of it shows.
        let sizes = self.fleet_list_sizes(state, player, picks);
        for (k, (total, shown)) in sizes.into_iter().enumerate() {
            let thumb = main_screen::FLEET_THUMBS[k].to_owned();
            if total <= shown {
                content.view.still.push(thumb);
            } else {
                let n = total as f32;
                let at = [picks.first[k] as f32 / n, shown as f32 / n];
                content.view.thumbs.insert(thumb, at);
            }
        }
        let buttons = match picks.line {
            Some(main_screen::FleetLine::TaskForce(id)) => {
                let panel = self
                    .all
                    .get(&main_screen::FLEET_BUTTONS.to_ascii_lowercase());
                let spot = moo3_client::screen::areas(layout, at, &content.view)
                    .into_iter()
                    .find(|a| a.name == main_screen::FLEET_BUTTONS_AT)
                    .map(|a| a.at);
                let (disband, scrap) = main_screen::fleet_marks(state, id, queued);
                panel.zip(spot).map(|(p, s)| {
                    let mut c = main_screen::ScreenContent::default();
                    for (k, on) in [disband, scrap && !disband].into_iter().enumerate() {
                        let (key, english) = main_screen::FLEET_BUTTON_WORDS[k][usize::from(on)];
                        let words = self.names.strings.get(key).unwrap_or(english);
                        c.view
                            .texts
                            .insert(main_screen::FLEET_BUTTON_KEYS[k].into(), words.to_owned());
                    }
                    (p, s, c)
                })
            }
            // The reserve's and a system's ship buttons (Scrap Ship, Scrap
            // Design, Scrap Obsolete, Cancel One, Cancel Design, Cancel
            // All), as the original shows them (`0x515a70`; none for the
            // Delay Box).
            Some(main_screen::FleetLine::Reserves | main_screen::FleetLine::System(_)) => {
                let panel = self
                    .all
                    .get(&main_screen::FLEET_SHIP_BUTTONS.to_ascii_lowercase());
                let spot = moo3_client::screen::areas(layout, at, &content.view)
                    .into_iter()
                    .find(|a| a.name == main_screen::FLEET_BUTTONS_AT)
                    .map(|a| a.at);
                panel
                    .zip(spot)
                    .map(|(p, s)| (p, s, main_screen::ScreenContent::default()))
            }
            _ => None,
        };
        Some(((layout, at, content), buttons))
    }

    /// A click on the FLEETS tab, but for its drop-down boxes
    /// ([`Hud::fleet_sort_box`]): a line of the task force list picks it; a
    /// Show box ticks; the task force buttons mark the picked one to be
    /// disbanded or scrapped or take the mark off (orders 79 and 77); the
    /// ship buttons mark the picked row's ships to be scrapped; CLOSE closes
    /// the screen. Returns the new picks, the order, and whether the screen
    /// closes, or nothing when the click is not on it.
    #[allow(clippy::type_complexity)]
    fn fleets_click(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(main_screen::FleetPicks, Option<Command>, bool)> {
        let ((layout, at, content), buttons) =
            self.fleets_panels(screen, origin, state, player, queued)?;
        let mut picks = self.fleet_picks_now(state, player);
        let parts = moo3_client::screen::areas(layout, at, &content.view);
        if let (
            Some((panel, spot, c)),
            Some(main_screen::FleetLine::Reserves | main_screen::FleetLine::System(_)),
        ) = (&buttons, picks.line)
        {
            let pressed = moo3_client::screen::areas(panel, *spot, &c.view)
                .iter()
                .filter(|a| a.contains(q))
                .find_map(|a| main_screen::SHIP_BUTTONS.iter().position(|w| a.label == *w));
            if let Some(k) = pressed {
                let rows = main_screen::fleet_ship_rows(state, player, picks, &self.names, queued);
                let order = main_screen::ship_button_order(&rows, picks.ship, k);
                return Some((picks, order, false));
            }
        }
        if let (Some((panel, spot, c)), Some(main_screen::FleetLine::TaskForce(id))) =
            (buttons, picks.line)
        {
            let pressed = moo3_client::screen::areas(panel, spot, &c.view)
                .iter()
                .filter(|a| a.contains(q))
                .find_map(|a| {
                    main_screen::FLEET_BUTTON_WORDS
                        .iter()
                        .position(|w| w.iter().any(|(_, e)| a.label == *e))
                });
            if let Some(k) = pressed {
                let order = main_screen::fleet_button_order(state, id, k, queued);
                return Some((picks, Some(order), false));
            }
        }
        if !parts.first().is_some_and(|a| a.contains(q)) {
            return None;
        }
        if let Some(k) = main_screen::FLEET_SHOW
            .iter()
            .position(|w| parts.iter().any(|a| a.contains(q) && a.label == *w))
        {
            picks.show ^= 1 << k;
            if let Some(me) = main_screen::shown_empire(state, player) {
                picks = main_screen::sort_fleets(state, me, picks, &self.names);
            }
            return Some((picks, None, false));
        }
        if parts.iter().any(|a| a.name == "_confirm" && a.contains(q)) {
            return Some((picks, None, true));
        }
        // The lists' scroll bars.
        let sizes = self.fleet_list_sizes(state, player, picks);
        for (k, name) in [main_screen::FLEET_LIST, main_screen::FLEET_SHIPS]
            .into_iter()
            .enumerate()
        {
            let Some(area) = parts.iter().find(|a| a.name == name) else {
                continue;
            };
            let [right, above, height] = main_screen::FLEET_BARS[k];
            let (x, y) = (q[0] - area.at[0] - right, q[1] - area.at[1] + above);
            if (0.0..15.0).contains(&x) && (0.0..height).contains(&y) {
                let (total, shown) = sizes[k];
                let by = moo3_client::screen::bar_step(y, height, picks.first[k], total, shown);
                let last = total.saturating_sub(shown);
                picks.first[k] = picks.first[k].saturating_add_signed(by).min(last);
                return Some((picks, None, false));
            }
        }
        let list = parts.iter().find(|a| a.name == main_screen::FLEET_LIST);
        if let (Some(list), Some(me)) = (list, main_screen::shown_empire(state, player)) {
            if list.contains(q) {
                let lines = main_screen::fleet_lines(state, me, picks, &self.names);
                let row = main_screen::list_row(
                    q[1] - list.at[1],
                    main_screen::FLEET_ITEM_STEP,
                    picks.first[0],
                    main_screen::FLEET_LIST_SHOWN,
                    lines.len(),
                );
                if let Some(line) = row.and_then(|r| lines.get(r)) {
                    moo3_client::screen::set_pressed(moo3_client::screen::LIST_PICK);
                    if picks.line != Some(*line) {
                        picks.ship = 0;
                        picks.first[1] = 0;
                    }
                    picks.line = Some(*line);
                }
            }
        }
        // A row of the ship list picks it.
        let ships = parts.iter().find(|a| a.name == main_screen::FLEET_SHIPS);
        if let Some(area) = ships.filter(|a| a.contains(q)) {
            let rows = main_screen::fleet_ship_rows(state, player, picks, &self.names, queued);
            let row = main_screen::list_row(
                q[1] - area.at[1],
                main_screen::SHIP_ITEM_STEP,
                picks.first[1],
                main_screen::SHIP_LIST_SHOWN,
                rows.len(),
            );
            if let Some(row) = row {
                moo3_client::screen::set_pressed(moo3_client::screen::LIST_PICK);
                picks.ship = row;
            }
        }
        Some((picks, None, false))
    }

    /// The HISTORY graph in its rect (`PwGrfRct`), as far as its two bars
    /// scroll it.
    fn history_graph(
        &self,
        panel: &moo3_data::layout::Layout,
        at: [f32; 2],
        view: &View,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(me) = main_screen::shown_empire(state, player) else {
            return out;
        };
        let Some(rect) = moo3_client::screen::areas(panel, at, view)
            .into_iter()
            .find(|a| a.name == main_screen::GRAPH_RECT)
        else {
            return out;
        };
        let size = rect.size;
        let g = main_screen::history_graph(state, me, &self.history, size);
        let off = self.history.scrolled(g.size, size);
        let k = painter.scale;
        let px = size.map(|v| (v * k).round().max(1.0) as u32);
        let mut canvas = moo3_client::battle_canvas::Canvas::new(px);
        let to = |p: [f32; 2]| [(p[0] - off[0]) * k, (p[1] - off[1]) * k];
        // The grid: grey lines at the numbers, black (unseen) when off.
        if self.history.grid {
            let grey = [99.0; 3];
            for (x, _) in &g.columns {
                canvas.fill(to([*x, off[1]]), [k, size[1] * k], grey);
            }
            for (y, _) in &g.rows {
                canvas.fill(to([off[0], *y]), [size[0] * k, k], grey);
            }
        }
        for (c, line) in &g.lines {
            let c = c.map(f32::from);
            for w in line.windows(2) {
                canvas.line(to(w[0]), to(w[1]), c, 1.5 * k);
            }
        }
        // The turn the data box shows.
        canvas.fill(to([g.turn_x, off[1]]), [k, size[1] * k], [255.0; 3]);
        out.push(Placed {
            image: canvas.image,
            at: rect.at,
            size,
        });
        let white = Some([255, 255, 255]);
        for (y, words) in &g.rows {
            let y = y - off[1] - 14.0;
            if (0.0..size[1] - 8.0).contains(&y) {
                out.extend(label(
                    painter,
                    words,
                    12.0,
                    [rect.at[0] + 2.0, rect.at[1] + y],
                    white,
                ));
            }
        }
        for (x, words) in &g.columns {
            let x = x - off[0] + 2.0;
            if (0.0..size[0] - 8.0).contains(&x) {
                out.extend(label(
                    painter,
                    words,
                    12.0,
                    [rect.at[0] + x, rect.at[1]],
                    white,
                ));
            }
        }
        out
    }

    /// The HISTORY tab's list of empires, each a row of its template.
    fn history_rows(
        &self,
        panel: &moo3_data::layout::Layout,
        at: [f32; 2],
        view: &View,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(me) = main_screen::shown_empire(state, player) else {
            return out;
        };
        let list = moo3_client::screen::areas(panel, at, view)
            .into_iter()
            .find(|a| a.name == main_screen::HISTORY_LIST);
        let node = panel
            .nodes
            .iter()
            .find(|n| n.name.text() == main_screen::HISTORY_ROW);
        let (Some(list), Some(node)) = (list, node) else {
            return out;
        };
        let them = self.history_pick.unwrap_or(main_screen::Shown::Empire(me));
        let empires = main_screen::history_list(state, me, self.history.all);
        let fit = main_screen::history_fit(empires.len());
        let tall = vec![main_screen::HISTORY_ROW_STEP; empires.len()];
        for (i, down) in scroll_bar::showing(&tall, self.history.list.above(fit), fit.room) {
            let row = main_screen::history_row(state, empires[i], empires[i] == them);
            let to = [list.at[0], list.at[1] + down];
            out.extend(moo3_client::screen::lay_out_node_at(
                panel, node, to, &row, painter,
            ));
        }
        scroll_bar::within(out, &list)
    }

    /// What the planet information screen reads, while it is open.
    fn planet_game<'a>(
        &'a self,
        state: &'a GameState,
        player: Option<EmpireId>,
        queued: &'a [Command],
    ) -> Option<moo3_client::planet_screen::Game<'a>> {
        if self.open.as_deref() != Some(main_screen::PLANET_INFO) {
            return None;
        }
        let (star, orbit) = self.info_at?;
        Some(moo3_client::planet_screen::Game {
            state,
            names: &self.names,
            player,
            star,
            orbit,
            queued,
            layouts: &self.all,
            pictures: self.planet_pictures.as_ref(),
            shift: self.keys.shift_key(),
        })
    }

    /// What the star system screen's ECONOMICS panel reads, with a planet
    /// picked.
    fn system_game<'a>(
        &'a self,
        view: &moo3_client::system_screen::SystemView,
        state: &'a GameState,
        player: Option<EmpireId>,
        queued: &'a [Command],
    ) -> Option<moo3_client::planet_screen::Game<'a>> {
        Some(moo3_client::planet_screen::Game {
            state,
            names: &self.names,
            player: Some(player?),
            star: view.star,
            orbit: view.planet?,
            queued,
            layouts: &self.all,
            pictures: self.planet_pictures.as_ref(),
            shift: self.keys.shift_key(),
        })
    }

    /// Opens the planet information screen from what was pressed.
    fn open_planet(&mut self, at: (usize, u8), opener: Opener) {
        self.info_at = Some(at);
        self.colony_lost = false;
        self.show_planet(moo3_client::planet_screen::PlanetScreen::open(opener));
        self.open = Some(main_screen::PLANET_INFO.to_owned());
    }

    /// The planet whose figures a screen has loaded since this was last
    /// asked, if one has (`0x572b30`): the planet screen opened, gone to
    /// another planet, or come back to after another screen, or a planet
    /// picked in the star system screen. That one keeps its planet while
    /// something covers it, and the planet screen opened from it goes on with
    /// the same.
    fn planet_loads(&mut self) -> Option<(usize, u8)> {
        let info = self.open.as_deref() == Some(main_screen::PLANET_INFO);
        let now = if info {
            let at = self.info_at;
            at.map(|at| (at, self.planet.opener.over_system()))
        } else {
            let view = self.system_view.as_ref();
            view.and_then(|v| Some(((v.star, v.planet?), true)))
        };
        let new = now != self.loaded;
        self.loaded = now;
        now.filter(|_| new).map(|(at, _)| at)
    }

    /// Puts a new planet information screen in place of the last, which
    /// leaves it the way it showed FUNDING LEVELS.
    fn show_planet(&mut self, screen: moo3_client::planet_screen::PlanetScreen) {
        self.planet = screen.viewed_as(&self.planet);
    }

    /// The layout the planets list shows its `details` in.
    fn planet_line_layout(&self, details: usize) -> Option<&moo3_data::layout::Layout> {
        let name = main_screen::PLANET_DETAIL_TEMPLATES.get(details)?;
        self.all.get(&name.to_ascii_lowercase())
    }

    /// The planet the arrows of the planet screen go to, and their keys
    /// (`0x572210`). Opened from the Planets list it is the next of the
    /// player's own in that list as it stands, sorted and filtered
    /// (`0x4c7c30`); opened by its key, the next as the empire lists them, or
    /// with Shift the last or first. From the star system screen or the
    /// SitRep there are no arrows, and the keys go through the player's own
    /// planets of that system (`0x4918c0`).
    fn next_planet(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        back: bool,
    ) -> Option<(usize, u8)> {
        let me = main_screen::shown_empire(state, player)?;
        let at = self.info_at?;
        let mut held = main_screen::held_planets(state, me);
        let mut end = false;
        match self.planet.opener {
            Opener::List => {
                let own = self.planet_spots(state, player)?.into_iter();
                held = own.filter(|p| held.contains(p)).collect();
            }
            Opener::Key => end = self.keys.shift_key(),
            Opener::System | Opener::Sitrep => {
                held.retain(|p| p.0 == at.0);
                held.sort_unstable();
            }
        }
        main_screen::step_planet(&held, at, back, end)
    }

    /// Does what the planet screen asked for, and gives its order.
    fn planet_done(
        &mut self,
        done: moo3_client::planet_screen::Done,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<Command> {
        use moo3_client::planet_screen::Done;
        match done {
            Done::Stay => {}
            Done::Order(order) => return Some(order),
            // Back to what opened it (`0x5717c7`).
            Done::Back => {
                self.open = self.planet.opener.back().map(str::to_owned);
                if self.planet.opener == Opener::List {
                    self.planets_again(state, player);
                }
            }
            Done::Instead(old, new) => {
                self.withdrawn.extend(old);
                self.ground_orders.extend(new);
            }
            Done::To(star, orbit) => self.info_at = Some((star, orbit)),
            Done::Next { back } => {
                self.info_at = self.next_planet(state, player, back).or(self.info_at);
                // The Planets list's pick goes along (`0x4c7c30`).
                if self.planet.opener == Opener::List {
                    self.planet_pick = self.info_at;
                }
            }
            Done::Form => {
                use moo3_client::formation_window::Goes;
                let me = main_screen::shown_empire(state, player);
                if let (Some((star, orbit)), Some(viewer)) = (self.info_at, me) {
                    self.form_force(state, viewer, &[], star, Goes::Planet(orbit));
                }
            }
        }
        None
    }

    /// A key while the planet screen's RENAME box is open: `None` for
    /// Escape. Gives the order to rename.
    fn planet_key(
        &mut self,
        key: Option<&moo3_client::setup::Key>,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Command> {
        let mut planet = self.planet.clone();
        let done = planet.key(&self.planet_game(state, player, queued)?, key);
        self.planet = planet;
        self.planet_done(done, state, player)
    }

    /// The wheel over the planet screen, as `by` presses of a down arrow.
    fn planet_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let (scale, at) = self.fit;
        let q = [(q[0] - at[0]) / scale, (q[1] - at[1]) / scale];
        let mut planet = self.planet.clone();
        let used = self
            .planet_game(state, player, queued)
            .is_some_and(|g| planet.wheel(&g, q, by));
        self.planet = planet;
        used
    }

    /// Where the foreign office's DIPLOMACY panels go, while that tab is
    /// chosen.
    fn diplomacy_at(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
    ) -> Option<[f32; 2]> {
        if screen.name != main_screen::FOREIGN_OFFICE || !self.fo_diplomacy {
            return None;
        }
        moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::FOREIGN_PANEL_AT)
            .map(|a| a.at)
    }

    /// The DIPLOMACY tab, its panels at `at`, after a click at `q`, and
    /// what that did.
    fn diplomacy_press(
        &self,
        at: [f32; 2],
        q: [f32; 2],
        right: bool,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(
        moo3_client::diplomacy_screen::Exchange,
        moo3_client::diplomacy_screen::Click,
    )> {
        let game = moo3_client::diplomacy_screen::Game {
            state,
            names: &self.names,
            player,
            queued,
        };
        let mut exchange = self.fo_exchange.clone();
        let done = exchange.click(&game, &self.all, at, q, self.double && !right, right)?;
        Some((exchange, done))
    }

    /// The mouse wheel over a list of the DIPLOMACY tab at window point
    /// `p`: whether it scrolled one.
    fn diplomacy_wheel(
        &mut self,
        p: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let spot = self
            .open_content(state, player, queued)
            .and_then(|(screen, origin, _)| self.diplomacy_at(screen, origin));
        let Some(spot) = spot else {
            return false;
        };
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        let game = moo3_client::diplomacy_screen::Game {
            state,
            names: &self.names,
            player,
            queued,
        };
        self.fo_exchange.wheel(&game, &self.all, spot, q, by)
    }

    /// The message of another empire being viewed, when its ambassador is
    /// to talk (GAME OPTIONS, diplomacy animations).
    fn viewed(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<moo3_client::clips::Viewed> {
        let shown = self.main && self.front.is_none() && self.battle.is_none();
        let office = self.fo_diplomacy && self.foreign_office_open();
        if !shown || !office || !self.settings.diplomacy_animations {
            return None;
        }
        let game = moo3_client::diplomacy_screen::Game {
            state,
            names: &self.names,
            player,
            queued,
        };
        self.fo_exchange.viewed(&game)
    }

    /// The foreign office's DIPLOMACY tab, as it is chosen or the office is
    /// opened at it: nobody picked (`0x435b10`).
    fn open_diplomacy(&mut self) {
        self.fo_senate = false;
        self.fo_diplomacy = true;
        self.fo_exchange.open();
        self.fo_theme = None;
    }

    /// A SitRep link, followed (`0x456740`): it presses the main screen's
    /// tab with what to show there set, and the SitRep closes.
    fn follow(
        &mut self,
        link: &SitrepLink,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) {
        use moo3_client::sitrep::Link;
        let me = main_screen::shown_empire(state, player);
        let star_id = |star: usize| moo3_core::StarId(u32::try_from(star).unwrap_or(u32::MAX));
        match *link {
            Link::Planet { star, orbit, shows } => {
                let system = state.galaxy.systems.get(star).and_then(|s| s.as_ref());
                let mut planets = system.into_iter().flat_map(|s| &s.planets);
                let owner = planets.find(|p| p.orbit == orbit).and_then(|p| p.owner);
                if me.is_some() && owner == me {
                    use moo3_client::planet_screen::PlanetScreen;
                    self.open_planet((star, orbit), Opener::Sitrep);
                    self.show_planet(PlanetScreen::open_at(Opener::Sitrep, shows));
                    self.sounds.push(moo3_client::screen::PANEL_OPENS);
                } else {
                    self.open_system(state, star_id(star), player);
                    if let Some(v) = &mut self.system_view {
                        v.planet = Some(orbit);
                    }
                }
                return;
            }
            Link::System(star) if self.keys.shift_key() => {
                self.open_system(state, star_id(star), player);
                return;
            }
            Link::System(star) => {
                self.pick_star(state, Some(star_id(star)));
                self.open = None;
                return;
            }
            Link::Research(ref app) if app.starts_with("AntarX") => {
                self.open = Some(main_screen::VICTORY_FRAME.to_owned());
                self.victory_tab = main_screen::VICTORY_TABS.len();
            }
            Link::Research(ref app) => {
                self.open = Some("MainUI_TechPanel_Frame".to_owned());
                self.tech_tab_opens(state);
                self.tech_matrix = true;
                let rules = state.races.as_ref().map(|r| &r.research);
                let found = rules.and_then(|r| {
                    let i = r.applications.iter().position(|a| a.id == *app)?;
                    let field = r.applications[i].requires.first()?.field?;
                    Some((i, r.fields.get(field)?.school))
                });
                self.matrix_pick = found.map(|(i, _)| i);
                if let Some(school) = found.and_then(|(_, school)| school) {
                    self.tech_school = school;
                }
                self.scroll_matrix_to_pick(state, player);
            }
            Link::Diplomacy => {
                self.open = Some(main_screen::FOREIGN_OFFICE_FRAME.to_owned());
                self.open_diplomacy();
            }
            Link::Senate | Link::Bill { .. } => {
                self.open = Some(main_screen::FOREIGN_OFFICE_FRAME.to_owned());
                // Without a seat the tab is greyed and DIPLOMACY shows
                // (`0x43bb50`).
                match me.filter(|me| main_screen::senate_tab_open(state, *me)) {
                    None => self.open_diplomacy(),
                    Some(me) => {
                        self.fo_senate = true;
                        self.fo_diplomacy = false;
                        if let Link::Bill { id, target } = *link {
                            let senate =
                                moo3_client::senate_screen::shown_senate(state, me, queued);
                            self.fo_bills.open_bill(&senate, id, target);
                        }
                    }
                }
            }
            Link::Leaders => {
                self.open = Some("MainUI_LeadersPanel_Frame".to_owned());
                self.personnel.open_leaders();
            }
            Link::Spy(spy) => {
                self.open = Some("MainUI_LeadersPanel_Frame".to_owned());
                // On AGENTS IN THE FIELD, as from its tab (`0x457061`).
                self.personnel.espionage = true;
                self.personnel.linked = Some(spy);
            }
        }
        self.sounds.push(moo3_client::screen::PANEL_OPENS);
    }

    /// Scrolls the technology matrix to the picked technology's row.
    fn scroll_matrix_to_pick(&mut self, state: &GameState, player: Option<EmpireId>) {
        let rows = self.matrix_pick.zip(self.matrix_rows(state, player));
        if let Some((pick, (rows, _))) = rows {
            self.matrix_scroll =
                main_screen::matrix_row_of(&rows, pick).map(|first| Self::matrix_bar(&rows, first));
        }
    }

    /// Whether the foreign office is the screen open.
    fn foreign_office_open(&self) -> bool {
        self.open
            .as_deref()
            .is_some_and(|o| o.eq_ignore_ascii_case(main_screen::FOREIGN_OFFICE_FRAME))
    }

    /// The game as the FOREIGN MATRIX tab shows it, while it is chosen.
    fn matrix_game<'a>(
        &'a self,
        state: &'a GameState,
        player: Option<EmpireId>,
    ) -> Option<moo3_client::foreign_matrix::Game<'a>> {
        if !self.foreign_office_open() || self.fo_senate || self.fo_diplomacy {
            return None;
        }
        Some(moo3_client::foreign_matrix::Game {
            state,
            names: &self.names,
            me: main_screen::shown_empire(state, player)?,
        })
    }

    /// Where the foreign office's ORION SENATE panel goes, while that tab
    /// is chosen.
    fn senate_at(&self, screen: &moo3_data::layout::Layout, origin: [f32; 2]) -> Option<[f32; 2]> {
        if screen.name != main_screen::FOREIGN_OFFICE || !self.fo_senate {
            return None;
        }
        moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::FOREIGN_PANEL_AT)
            .map(|a| a.at)
    }

    /// The mouse wheel over the FOREIGN MATRIX's list at window point `p`:
    /// whether it was over it.
    fn matrix_wheel(
        &mut self,
        p: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        let areas = self
            .open_content(state, player, queued)
            .map(|(screen, origin, _)| {
                moo3_client::screen::areas(screen, origin, &View::default())
            });
        areas.is_some_and(|a| self.fo_matrix.wheel(&a, q, by))
    }

    /// The mouse wheel over a list of the ORION SENATE tab at window point
    /// `p`: whether it scrolled one.
    fn senate_wheel(
        &mut self,
        p: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let spot = self
            .open_content(state, player, queued)
            .and_then(|(screen, origin, _)| self.senate_at(screen, origin));
        let Some(spot) = spot else {
            return false;
        };
        let (scale, at) = self.fit;
        let q = [(p[0] - at[0]) / scale, (p[1] - at[1]) / scale];
        let game = moo3_client::senate_screen::Game {
            state,
            strings: &self.names.strings,
            player,
            queued,
        };
        self.fo_bills.wheel(&game, &self.all, spot, q, by)
    }

    /// The presidential ballot over the ORION SENATE tab while an election
    /// runs, where the bill box is.
    fn senate_ballot(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(
        &moo3_data::layout::Layout,
        [f32; 2],
        main_screen::ScreenContent,
    )> {
        let panel = |name: &str| self.all.get(&name.to_ascii_lowercase());
        let at = self.senate_at(screen, origin)?;
        let parts =
            moo3_client::screen::areas(panel(main_screen::SENATE_TAB)?, at, &View::default());
        let place = parts.iter().find(|a| a.name == main_screen::ELECTION_AT)?;
        let content = main_screen::election_content(state, player, queued, &self.names.strings)?;
        Some((panel(main_screen::ELECTION_PANEL)?, place.at, content))
    }

    /// A click on the ballot: `None` off it, else the vote it gives.
    fn senate_ballot_click(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Option<Command>> {
        let (panel, at, content) = self.senate_ballot(screen, origin, state, player, queued)?;
        let parts = moo3_client::screen::areas(panel, at, &content.view);
        parts.first().filter(|a| a.contains(q))?;
        let button = moo3_client::screen::hit(&parts, q)
            .and_then(|a| a.name.strip_prefix("RBtnR"))
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|b| b.checked_sub(1));
        Some(button.and_then(|b| main_screen::ballot_order(state, player, queued, b)))
    }

    fn policy_panel(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(&moo3_data::layout::Layout, [f32; 2], View)> {
        if screen.name != main_screen::EMPIRE_SCREEN {
            return None;
        }
        let i = self.policy.unwrap_or(0);
        let layout = self
            .all
            .get(&main_screen::POLICIES.get(i)?.1.to_ascii_lowercase())?;
        let at = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::POLICY_RECT)?
            .at;
        let mut view = main_screen::policy_panel(
            i,
            state,
            player,
            queued,
            self.government_pick,
            self.strings.as_ref(),
        );
        // The colonization choices' words, which the layout leaves as
        // placeholders for the game to fill.
        if let (Some("Emp_Policies_Colonization_Panel"), Some(s)) =
            (main_screen::POLICIES.get(i).map(|p| p.1), &self.strings)
        {
            for (button, key) in [("RBtnR001", "EMPOL1ON"), ("RBtnR002", "EMPL1OFF")] {
                if let Some(text) = s.get(key) {
                    view.texts
                        .insert(format!("{button}/EUINRect@46,0"), text.to_owned());
                }
            }
        }
        Some((layout, at, view))
    }

    /// A game starts: its Master's notes are all unseen, or as its save
    /// kept them (the port's saves, or `MASTERSV` in one of the
    /// original's).
    fn new_game_notes(&mut self, record: Option<&moo3_net::SaveGame>) {
        self.notes = moo3_sim::masters_notes::MastersNotes::new(self.note_list.clone());
        if let Some(r) = record {
            if !r.notes.is_empty() {
                self.notes.load_saved(&r.notes);
            } else if let Some(bytes) = &r.original {
                let master = moo3_data::gam::Save::parse("save", bytes)
                    .and_then(|s| s.small_sections("save"))
                    .map(|s| s.master);
                if let Ok(master) = master {
                    self.notes.load_saved(&master);
                }
            }
        }
        self.notes_asked = None;
        self.notes_map = None;
        self.notes_bar = Bar::default();
        self.sitrep_waits = false;
    }

    /// A game's SitRep as it opens: of the last turn played, or the one an
    /// original save kept for its player (`SITREPSV`), with what the opening
    /// turn told; a new game has only that.
    fn saved_sitrep(
        &mut self,
        record: Option<&moo3_net::SaveGame>,
        last: Option<&moo3_net::LastTurn>,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        self.sitrep.clear();
        self.sitrep_bar = Bar::default();
        if let (Some(last), Some(me)) = (last, player) {
            self.sitrep = moo3_client::sitrep::changes(state, &last.report, me, &self.names);
            return;
        }
        let (Some(record), Some(me)) = (record.filter(|r| r.turns.is_empty()), player) else {
            return;
        };
        let saved = record.original.as_ref().and_then(|bytes| {
            moo3_data::gam::Save::parse("save", bytes)
                .and_then(|s| s.small_sections("save"))
                .ok()
        });
        let items = saved
            .map(|s| s.sit_rep)
            .filter(|s| u32::from(s.field_global) == me.0)
            .map_or_else(Vec::new, |s| s.items);
        self.sitrep = moo3_client::sitrep::from_save(state, &self.names, &items, me);
    }

    /// The Master's notes' screen number for what is up.
    fn notes_screen(&self) -> Option<u8> {
        use moo3_client::masters_box::{screen_of, Showing};
        screen_of(&Showing {
            open: self.open.as_deref(),
            system: self.system_view.as_ref().map(|v| v.forces),
            fleet: self.fleet_panel.is_some(),
            encyclopedia: self.encyclopedia.is_some(),
            tech_matrix: self.tech_matrix,
            finance_ledger: self.finance_tab == 1,
            development_plans: self.empire_tab == 1,
            planets_location: self.planets_location,
            espionage: self.personnel.espionage,
            senate: self.fo_senate,
            diplomacy: self.fo_diplomacy,
            ship_fleets: self.ship_fleets,
            victory_tab: self.victory_tab,
            battle: self.battle.is_some(),
            ground: self.ground.is_some(),
            army: self.formation.is_some(),
            task_force: self.task_force.is_some(),
            scheduler: self.scheduling,
            bombardment: self.orbital.up,
            orbital_attack: self.orbital.open.is_some(),
            ground_phase: self.invasion.up,
        })
    }

    /// A screen opens (`0x4ed8a0`): when what is up is another screen
    /// than last asked, show its due Master's note, if any. The galaxy map
    /// asks again at each turn's start.
    fn ask_notes(&mut self, state: &GameState, player: Option<EmpireId>) {
        if !self.main || self.front.is_some() || player.is_none() || self.waiting {
            return;
        }
        self.notes.off = !self.settings.masters_notes;
        self.notes_turn = i64::from(state.turn) + 1;
        let screen = self.notes_screen();
        if screen == self.notes_asked {
            return;
        }
        self.notes_asked = screen;
        if screen != Some(0) || self.notes_map != Some(self.notes_turn) {
            self.notes_last = screen.unwrap_or(self.notes_last);
        }
        if screen == Some(0) {
            self.notes_map = Some(self.notes_turn);
        }
        if self.notes.showing().is_some() {
            return;
        }
        if let Some(s) = screen {
            if self.notes.open(s, self.notes_turn).is_some() {
                self.notes_bar = Bar::default();
                self.note_at = self.depth();
            }
        }
    }

    /// A click while the Master's notes box is up: it takes every click.
    fn notes_click(&mut self, q: [f32; 2]) {
        use moo3_client::masters_box::{click, Click};
        let Some(shape) = self.notes_shape.get() else {
            return;
        };
        match click(&shape, q) {
            Click::Button => {
                self.notes_next();
            }
            Click::Check => {
                // DON'T SHOW MASTER'S NOTES, and the game options' setting
                // with it (`0x4ee220`).
                self.notes.tick(!self.notes.off);
                self.settings.masters_notes = !self.notes.off;
                let path = moo3_client::options::path();
                if let Err(e) = self.settings.save(&path) {
                    eprintln!("error: saving settings: {e}");
                }
            }
            Click::Scroll(y) => {
                let body = moo3_client::masters_box::BODY;
                self.notes_bar = moo3_client::screen::bar_pressed(y, body, self.notes_bar);
            }
            Click::Nothing => {}
        }
    }

    /// The Master's notes box, when a note is up, in layout coordinates.
    fn notes_box(&self, painter: &mut InstallPainter) -> Vec<Placed> {
        use moo3_client::masters_box as mb;
        let mut out = Vec::new();
        let (Some(note), Some(button)) = (self.notes.showing(), self.notes.button()) else {
            self.notes_shape.set(None);
            return out;
        };
        let Some(l) = self.all.get(&mb::LAYOUT.to_ascii_lowercase()) else {
            return out;
        };
        let get = |k: &str| {
            self.strings
                .as_ref()
                .and_then(|s| s.get(k))
                .map(str::to_owned)
        };
        let words = mb::words(note, button, get);
        let body = moo3_client::screen::asked_height(l, mb::BODY, &words.body, painter);
        let shape = mb::shape(note, body);
        self.notes_shape.set(Some(shape));
        let view = mb::view(&shape, &words, self.notes.off, self.notes_bar);
        // It takes every click while it is up.
        moo3_client::screen::cover();
        out.push(noted());
        out.extend(moo3_client::screen::lay_out_rect(
            l,
            mb::BOX,
            [0.0, 0.0],
            &view,
            painter,
        ));
        moo3_client::screen::shown(moo3_client::screen::areas(l, [0.0, 0.0], &view));
        out
    }

    /// The wheel at window point `p` with a Master's note up: whether it was
    /// on the note's text, which scrolls.
    fn notes_wheel(&mut self, p: [f32; 2], by: isize) -> bool {
        use moo3_client::masters_box::{on_text, BODY};
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let on = self.notes_shape.get().is_some_and(|s| on_text(&s, q));
        if on {
            self.notes_bar = moo3_client::screen::scroll_step(BODY, self.notes_bar, by);
        }
        on
    }

    /// The wheel at window point `p` over the network games, with no panel
    /// over them.
    fn setup_wheel(&mut self, p: [f32; 2], by: isize) {
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let Some((screen, None, _)) = self.setup_layouts() else {
            return;
        };
        if let Some(setup) = self.setup.as_mut() {
            let view = setup.content().view;
            let parts = moo3_client::screen::areas(&screen, [0.0, 0.0], &view);
            let on = |a: &moo3_client::screen::Area| {
                a.name == moo3_client::setup::GAMES && a.contains(q)
            };
            if parts.iter().any(on) {
                setup.games_wheel(by);
            }
        }
    }

    /// The wheel at window point `p` over the encyclopedia.
    fn encyclopedia_wheel(&mut self, p: [f32; 2], by: isize) {
        use moo3_client::encyclopedia as ency;
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let layout = self.all.get(&ency::LAYOUT.to_ascii_lowercase());
        if let (Some(w), Some(book), Some(layout)) =
            (self.encyclopedia.as_mut(), self.book.as_ref(), layout)
        {
            let parts = moo3_client::screen::areas(layout, ency::AT, &w.view(book));
            w.wheel(book, &parts, q, by);
        }
    }

    /// The wheel at window point `p` over the Technology screen: whether it
    /// was on a list or a text of the tab that shows.
    fn tech_wheel(
        &mut self,
        p: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        use moo3_client::screen::{areas, scroll_step};
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let Some((screen, origin, content)) = self.open_content(state, player, queued) else {
            return false;
        };
        let within =
            |at: [f32; 2], size: [f32; 2]| (0..2).all(|i| (at[i]..at[i] + size[i]).contains(&q[i]));
        if let Some((panel, at, matrix)) = self.tech_panel(screen, origin, state, player, queued) {
            let parts = areas(panel, at, &matrix.view);
            let info = parts
                .iter()
                .find(|a| a.name == main_screen::MATRIX_INFO_LIST);
            if info.is_some_and(|a| within(a.at, main_screen::MATRIX_INFO_BOX)) {
                let name = main_screen::MATRIX_INFO_LIST;
                self.matrix_info_bar = scroll_step(name, self.matrix_info_bar, by);
                return true;
            }
            let list = Self::matrix_box(panel, at).filter(|&(at, size)| within(at, size));
            if let (Some(_), Some((rows, bar))) = (list, self.matrix_rows(state, player)) {
                self.matrix_scroll = Some(bar.step(by, main_screen::matrix_fit(rows.len())));
                return true;
            }
            return false;
        }
        let parts = areas(screen, origin, &content.view);
        let over = |name: &str| parts.iter().find(|a| a.name == name && a.contains(q));
        if over("UpInfRct").is_some() {
            self.tech_info_bar = scroll_step(main_screen::INFO_LIST, self.tech_info_bar, by);
        } else if let Some(a) = over(main_screen::RESEARCH_ITEMS) {
            let me = main_screen::shown_empire(state, player).and_then(|id| state.empire(id));
            let n = me.map_or(0, |e| main_screen::research_item_apps(e).len());
            let fit = Self::research_items_fit(n, a.size[1]);
            self.tech_items_bar = self.tech_items_bar.step(by, fit);
        } else if over("OvervRct").is_some() {
            let name = main_screen::OVERVIEW_LIST;
            self.tech_overview_bar = scroll_step(name, self.tech_overview_bar, by);
        } else {
            return false;
        }
        true
    }

    /// The wheel at `q` over the galaxy map's fleet panel: whether it was on
    /// its task forces or the picked one's details.
    fn fleet_panel_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        queued: &[Command],
    ) -> bool {
        let Some((layout, origin, view, rows)) = self.fleet_panel_parts(state, queued) else {
            return false;
        };
        let fit = fleet_fit(layout, rows.len());
        let areas = moo3_client::screen::areas(layout, origin, &view);
        let on = |name: &str| areas.iter().any(|a| a.name == name && a.contains(q));
        let (details, list) = (on("TFrcInfo"), on(FLEET_LIST_BOX));
        let Some(panel) = self.fleet_panel.as_mut() else {
            return false;
        };
        if details {
            panel.detail = moo3_client::screen::scroll_step("TFrcsLst", panel.detail, by);
        } else if list {
            panel.bar = panel.bar.step(by, fit);
        }
        details || list
    }

    /// Turns the wheel `by` presses of an arrow over the SAVE GAME or LOAD GAME panel.
    fn saves_wheel(&mut self, by: isize) {
        if let Some(panel) = self.saves.as_mut().filter(|s| s.ask.is_none()) {
            let layout = self.all.get(&panel.layout().to_ascii_lowercase());
            if let Some(list) = layout.and_then(saves_list) {
                panel.scroll(by, list.size[1]);
            }
        }
    }

    /// A click (in layout coordinates) on the Master's note or the panel
    /// that is on top: whether one was up and took it.
    fn panel_click(&mut self, q: [f32; 2]) -> bool {
        let took = self.top_click(q);
        self.settle();
        took
    }

    fn top_click(&mut self, q: [f32; 2]) -> bool {
        if self.note_on_top() {
            self.notes_click(q);
            return true;
        }
        // The alarm clock's box takes every click while it is up; its OK
        // closes it.
        if self.alarm_box.is_some() {
            use moo3_client::options::{ALARM_LAYOUT, ALARM_OK};
            if let Some(l) = self.all.get(&ALARM_LAYOUT.to_ascii_lowercase()) {
                let parts = moo3_client::screen::areas(l, [0.0, 0.0], &View::default());
                if moo3_client::screen::hit(&parts, q).is_some_and(|a| a.name == ALARM_OK) {
                    self.alarm_box = None;
                }
            } else {
                self.alarm_box = None;
            }
            return true;
        }
        // The GAME OPTIONS screen covers everything while it is up.
        if let Some(screen) = &mut self.options {
            use moo3_client::options::{group_key, GROUPS, LAYOUT};
            if let Some(l) = self.all.get(&LAYOUT.to_ascii_lowercase()) {
                let parts = moo3_client::screen::areas(l, [0.0, 0.0], &View::default());
                let button = parts
                    .iter()
                    .find(|a| a.name.starts_with("RBtnR") && a.contains(q));
                let group = parts
                    .iter()
                    .find(|a| a.contains(q) && GROUPS.contains(&group_key(&a.name, a.at).as_str()));
                match (button, group) {
                    (Some(b), Some(g)) => screen.radio(&group_key(&g.name, g.at), &b.name),
                    _ => {
                        let name = moo3_client::screen::hit(&parts, q).map(|a| a.name.clone());
                        self.options_done = name.and_then(|n| screen.click(&n));
                    }
                }
            }
            return true;
        }
        // The SAVE GAME or LOAD GAME panel, and its questions.
        if let Some(panel) = &mut self.saves {
            let shown = panel.question().unwrap_or(panel.layout());
            if let Some(l) = self.all.get(&shown.to_ascii_lowercase()) {
                let parts = moo3_client::screen::areas(l, [0.0, 0.0], &View::default());
                let list = parts
                    .iter()
                    .find(|a| a.name == moo3_client::saves::LIST && a.contains(q));
                if panel.ask.is_none() {
                    let fonts = (&mut self.assets, &mut self.fonts);
                    panel.focus(letter_clicked(fonts, (l, [0.0, 0.0]), q, &panel.name.text));
                }
                match (list, panel.ask) {
                    (Some(a), None) => {
                        let at = [q[0] - a.at[0], q[1] - a.at[1]];
                        self.save_acts
                            .extend(panel.list_click(at, a.size, self.double));
                    }
                    _ => {
                        let name = moo3_client::screen::hit(&parts, q).map(|a| a.name.clone());
                        if let Some(act) = name.and_then(|n| panel.click(&n)) {
                            self.save_acts.push(act);
                        }
                    }
                }
            }
            return true;
        }
        // So does the hot key list.
        if self.hot_list {
            use moo3_client::hotkeys;
            if let Some(panel) = self.layout_named(hotkeys::LAYOUT) {
                let parts = moo3_client::screen::areas(panel, [0.0, 0.0], &View::default());
                let on = |a: &moo3_client::screen::Area| a.name == hotkeys::CLOSE && a.contains(q);
                if parts.iter().any(on) {
                    self.hot_list = false;
                    self.sounds.push(moo3_client::screen::PANEL_CLOSES);
                }
            }
            return true;
        }
        // The exit question takes every click while it is up.
        if self.confirm_exit {
            if let Some(panel) = self.all.get(&main_screen::EXIT_PANEL.to_ascii_lowercase()) {
                let parts = moo3_client::screen::areas(panel, [0.0, 0.0], &View::default());
                match moo3_client::screen::hit(&parts, q).map(|a| a.name.as_str()) {
                    Some(main_screen::EXIT_CONFIRM) => self.quit = true,
                    Some(main_screen::EXIT_CANCEL) => self.confirm_exit = false,
                    _ => {}
                }
            }
            return true;
        }
        // So does the question whether to end the game for a new one.
        if self.confirm_new {
            if let Some(panel) = self
                .all
                .get(&main_screen::QUIT_CURRENT_PANEL.to_ascii_lowercase())
            {
                let parts = moo3_client::screen::areas(panel, [0.0, 0.0], &View::default());
                match moo3_client::screen::hit(&parts, q).map(|a| a.name.as_str()) {
                    Some(main_screen::EXIT_CONFIRM) => self.end_game(),
                    Some(main_screen::EXIT_CANCEL) => self.confirm_new = false,
                    _ => {}
                }
            }
            return true;
        }
        false
    }

    /// The pointer at `q`, in the layout's pixels, with a scroll bar's thumb
    /// held: its press is handled again, for the bar to put the thumb where
    /// it is now. A bar gives no order and makes no sound.
    fn drag_thumb(
        &mut self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) {
        let Some(from) = moo3_client::thumb::held() else {
            return;
        };
        let (scale, at) = self.fit;
        let by = [0, 1].map(|i| q[i] - (from[i] - at[i]) / scale);
        self.double = false;
        moo3_client::thumb::moved(by, || {
            self.click(from, false, state, player, queued);
        });
        moo3_client::screen::take_pressed();
    }

    /// Handles a click at window point `p`: opens or closes a screen, or
    /// gives an order from the open one. Returns whether the click was on
    /// the screens (so the map should not take it) and any order.
    fn click(
        &mut self,
        p: [f32; 2],
        right: bool,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> (bool, Option<Command>) {
        if right {
            return self.right_click(p, state, player, queued);
        }
        // An open list takes every click, its scroll bar first.
        let q = [0, 1].map(|i| (p[i] - self.fit.1[i]) / self.fit.0);
        if moo3_client::dropdown::press(q) {
            return (true, None);
        }
        if let Some(order) = self.list_click(q, state, player, queued) {
            return (true, order);
        }
        if self.front.is_some() {
            self.front_click(p, right, state, player);
            return (true, None);
        }
        if self.setup.is_some() {
            self.setup_click(p, right);
            return (true, None);
        }
        let Some(layout) = self.layout.as_ref().filter(|_| self.main) else {
            return (false, None);
        };
        let layout = layout.clone();
        if self.net_lost {
            if let Some(panel) = self.layout_named(main_screen::NET_LOST) {
                let parts = moo3_client::screen::areas(panel, [0.0, 0.0], &View::default());
                let hit = moo3_client::screen::hit(&parts, q);
                if hit.is_some_and(|a| a.name == main_screen::NET_LOST_OK) {
                    self.net_lost = false;
                    self.sounds.push(moo3_client::screen::PANEL_CLOSES);
                }
            }
            return (true, None);
        }
        // Then the panels, over all that is open.
        if self.panel_click(q) {
            return (true, None);
        }
        if let Some(ask) = self.design_asks() {
            self.design_answer(ask, q, state, player);
            return (true, None);
        }
        // The NAME box loses the keys to a click anywhere else.
        self.new_design.name.typing = false;
        if let Some((_, name)) = &mut self.current_name {
            name.typing = false;
        }
        if self.chat_tab_at().is_some_and(|at| {
            let parts = moo3_client::screen::areas(&layout, at, &View::default());
            let mut parts = parts.iter();
            parts.any(|a| a.name == moo3_client::chat::TAB && a.contains(q))
        }) {
            self.press_chat();
            return (true, None);
        }
        // The chat panel works while waiting for the other players too.
        if let Some(at) = self.chat_at() {
            use moo3_client::chat;
            let parts = moo3_client::screen::areas(&layout, at, &View::default());
            if parts.iter().any(|a| a.name == chat::PANEL && a.contains(q)) {
                let mut names = vec![chat::SEND, chat::TO_EMPIRE, chat::ENTRY];
                names.extend(chat::SEND_TO_BUTTONS);
                let hit = parts
                    .iter()
                    .filter(|a| a.contains(q) && names.contains(&a.name.as_str()))
                    .min_by(|a, b| (a.size[0] * a.size[1]).total_cmp(&(b.size[0] * b.size[1])));
                if let Some(a) = hit {
                    let (me, others) = chat_people(state, player);
                    if let (Some(of), false) = (Self::chat_box(&others, a), right) {
                        self.open_list(of, a);
                        return (true, None);
                    }
                    let sent = self.chat.click(&a.name, &me, &others);
                    self.chat_out.extend(sent);
                }
                return (true, None);
            }
        }
        if self.waiting {
            return (true, None);
        }
        if self.scheduling {
            self.schedule_click(q, state);
            return (true, None);
        }
        if self.orbital.up {
            self.orbital_click(q);
            return (true, None);
        }
        if self.invasion.up && self.ground.is_none() {
            self.invasion_click(q, player);
            return (true, None);
        }
        if self.ground.is_some() {
            self.ground_click(q, right, state);
            return (true, None);
        }
        // The GAME MENU's list, while it is down: a click anywhere closes
        // it, and Quit Game asks whether to leave.
        if self.menu {
            self.menu = false;
            let parts = moo3_client::screen::areas(&layout, [0.0, 0.0], &View::default());
            let items = [
                main_screen::NEW_GAME,
                main_screen::RACE_PICKS,
                main_screen::QUIT_GAME,
                main_screen::SAVE_GAME,
                main_screen::LOAD_GAME,
                main_screen::OPTIONS,
            ];
            let item = parts
                .iter()
                .find(|a| a.contains(q) && items.contains(&a.name.as_str()))
                .map(|a| a.name.as_str());
            use moo3_client::saves::Mode;
            match item {
                Some(main_screen::NEW_GAME) => self.confirm_new = true,
                Some(main_screen::RACE_PICKS) => {
                    // The player's race and empire, with the picks it was
                    // set up with.
                    if let Some(e) = player.and_then(|p| state.empire(p)) {
                        let name = e.name.clone();
                        self.open_race_picks(e.race, &name);
                        if let Some(Front::RacePicks(s)) = &mut self.front {
                            s.show_only(self.game_picks.clone());
                            self.picks_in_game = true;
                        }
                    }
                }
                Some(main_screen::QUIT_GAME) => self.confirm_exit = true,
                Some(main_screen::SAVE_GAME) => self.open_saves(Mode::Save, state, player),
                Some(main_screen::LOAD_GAME) => self.open_saves(Mode::Load, state, player),
                Some(main_screen::OPTIONS) => {
                    self.options = Some(
                        moo3_client::options::Screen::new(&self.settings)
                            .with_names(self.strings.as_ref())
                            .in_game(self.strings.as_ref()),
                    );
                }
                _ => {}
            }
            return (true, None);
        }
        // The encyclopedia fills the screen between the bars, whose buttons
        // still work, as over a department.
        if let Some(window) = &mut self.encyclopedia {
            let [lo, hi] = main_screen::MAP_BOX;
            if (lo[1]..hi[1]).contains(&q[1]) {
                self.encyclopedia_click(q);
                if let Some(picked) = self.encyclopedia.as_ref().and_then(|w| w.picked) {
                    self.encyclopedia_topic = Some(picked);
                }
            } else {
                window.typing = false;
                self.bars_click(&layout, q, right, state);
            }
            return (true, None);
        }
        if self.assembling() {
            let order = self.assembly_click(&layout, q, right, state, player);
            return (true, order);
        }
        if let Some(order) = self.personnel_click(q, right, state, player, queued) {
            return (true, order);
        }
        // A department's screen is not there until its frame is open.
        let framed = self.slides.as_ref().is_some_and(|s| s.moving());
        let [lo, hi] = main_screen::MAP_BOX;
        if framed && self.open.is_some() && (lo[1]..hi[1]).contains(&q[1]) {
            return (true, None);
        }
        // The emphasis list of a diplomatic exchange hangs over the bottom
        // bar's tabs, and a click anywhere closes it.
        if self.fo_exchange.menu_open() && self.fo_diplomacy && self.foreign_office_open() {
            let done = self
                .open_content(state, player, queued)
                .and_then(|(screen, origin, _)| self.diplomacy_at(screen, origin))
                .and_then(|at| self.diplomacy_press(at, q, right, state, player, queued));
            if let Some((exchange, _)) = done {
                self.fo_exchange = exchange;
                return (true, None);
            }
        }
        if let Some(g) = self.planet_game(state, player, queued) {
            let mut planet = self.planet.clone();
            if let Some(done) = planet.press(&g, q, right, self.double) {
                self.planet = planet;
                return (true, self.planet_done(done, state, player));
            }
        }
        let pressed = self.matrix_game(state, player).and_then(|game| {
            let (screen, origin, _) = self.open_content(state, player, queued)?;
            let mut matrix = self.fo_matrix.clone();
            matrix
                .press(&game, &self.all, (screen, origin), q, right)
                .then_some(matrix)
        });
        if let Some(matrix) = pressed {
            self.fo_matrix = matrix;
            return (true, None);
        }
        if let Some((screen, origin, content)) = self.open_content(state, player, queued) {
            let tables = moo3_client::screen::areas(screen, origin, &View::default());
            if screen.name == main_screen::SHIPYARDS && !self.ship_fleets && !right {
                if let Some(x) = design_name_at(&tables, q) {
                    self.design_name_click(x, state, player);
                    return (true, None);
                }
            }
            // The shipyards' item panels, their lists and their buttons.
            if self.new_design_open() && screen.name == main_screen::SHIPYARDS {
                let mut nd = self.new_design.clone();
                let (all, names) = (&self.all, &self.names);
                let at = (screen, origin);
                if design_panels::click(q, right, all, at, state, player, names, &mut nd) {
                    self.new_design = nd;
                    return (true, None);
                }
            }
            // The screen's own CLOSE button.
            let close = moo3_client::screen::hit(&tables, q)
                .is_some_and(|a| a.label.eq_ignore_ascii_case("close"));
            if close {
                if !self.discard_asked(main_screen::DesignLeave::Close) {
                    self.open = None;
                }
                return (true, None);
            }
            // The SitRep's filters.
            if screen.name == "Sitrep_screen" {
                let hit = moo3_client::screen::hit(&tables, q).map(|a| a.name.as_str());
                let filter = moo3_client::sitrep::FILTERS
                    .iter()
                    .find(|(n, _)| Some(*n) == hit);
                if let Some((_, bit)) = filter {
                    self.sitrep_filters ^= bit;
                    self.sitrep_bar = Bar::default();
                    return (true, None);
                }
                // Its scroll bar, down the list's right edge.
                let list = tables.iter().find(|a| a.name == "ReprtRct");
                if let Some(list) = list.filter(|a| a.contains(q)) {
                    if scroll_bar::over(list, q) {
                        let fit = scroll_bar::fit(list, &self.sitrep_heights());
                        self.sitrep_bar = self.sitrep_bar.press(q[1] - list.at[1], fit);
                        return (true, None);
                    }
                    // Only the linked words take a click.
                    let links = self.sitrep_links.borrow();
                    let link = links.iter().find(|(a, _)| a.contains(q));
                    let link = link.filter(|_| !right).map(|(_, to)| to.clone());
                    drop(links);
                    if let Some(link) = link {
                        self.follow(&link, state, player, queued);
                    }
                    return (true, None);
                }
            }
            // The finance screen's tabs.
            let tab = moo3_client::screen::hit(&tables, q)
                .and_then(|a| a.opens.as_deref())
                .and_then(|o| main_screen::FINANCE_TABS.iter().position(|t| t.0 == o));
            if let Some(t) = tab {
                self.finance_tab = t;
                return (true, None);
            }
            // The empire screen's tabs, and the DEVELOPMENT PLANS tab.
            let tab = moo3_client::screen::hit(&tables, q)
                .and_then(|a| a.opens.as_deref())
                .and_then(|o| moo3_client::dev_plans::TABS.iter().position(|t| t.0 == o));
            if let Some(t) = tab {
                self.empire_tab = t;
                return (true, None);
            }
            if screen.name == moo3_client::dev_plans::SCREEN {
                use moo3_client::dev_plans as plans;
                let rects = [
                    plans::CLASS_BOX,
                    plans::PLAN_BOX,
                    plans::SLOT_BOX,
                    plans::ADD,
                    plans::CLEAR_SELECTED,
                    plans::CLEAR_ROW,
                    plans::CLEAR_ALL,
                    plans::LOAD,
                    plans::SAVE,
                ];
                let hit = tables.iter().rev().find(|a| {
                    (rects.contains(&a.name.as_str()) || plans::CELLS.contains(&a.name.as_str()))
                        && a.contains(q)
                });
                if let Some(a) = hit {
                    use moo3_client::saves::{plans_dir, Mode, Panel};
                    let mode = match a.name.as_str() {
                        plans::LOAD => Some(Mode::Load),
                        plans::SAVE => Some(Mode::Save),
                        _ => None,
                    };
                    if let Some(mode) = mode {
                        self.saves = Some(Panel::open_plans(mode, plans_dir()));
                        return (true, None);
                    }
                    let grid = tables.iter().find(|g| g.name == "GridsBox");
                    let cell = grid
                        .and_then(|g| plans::cell_at(&a.name, a.at[1], g.at[1], g.size[1] / 272.0));
                    let list = [plans::CLASS_BOX, plans::PLAN_BOX, plans::SLOT_BOX]
                        .into_iter()
                        .find(|b| *b == a.name);
                    if let Some(rect) = list {
                        if !right {
                            self.open_list(ListBox::Plan(rect), a);
                        }
                        return (true, None);
                    }
                    let orders =
                        plans::click(&a.name, cell, state, player, queued, &mut self.plan_picks);
                    self.ground_orders.extend(orders);
                    return (true, None);
                }
            }
            // The technology screen's tabs, and its MATRIX panel.
            let opens = moo3_client::screen::hit(&tables, q).and_then(|a| a.opens.clone());
            // The victory screen's tabs, and the STATUS tab's expedition.
            if screen.name == main_screen::VICTORY_SCREEN {
                if let Some(o) = opens.as_deref() {
                    if o == main_screen::VICTORY_OVERVIEW {
                        // It opens on the first empire each time.
                        self.victory_tab = 0;
                        self.analysed = None;
                        return (true, None);
                    }
                    if let Some(k) = main_screen::VICTORY_TABS.iter().position(|t| *t == o) {
                        self.show_victory_tab(k + 1);
                        return (true, None);
                    }
                }
                if let Some((panel, at, c)) = self.victory_panel(screen, origin, state, player) {
                    let parts = moo3_client::screen::areas(panel, at, &c.view);
                    let graph = graph_box(&parts, q).filter(|_| self.victory_tab == 1);
                    if let (Some(a), false) = (graph, right) {
                        self.open_list(ListBox::GraphBy, a);
                        return (true, None);
                    }
                    let (mut h, mut pick) = (self.history.clone(), self.history_pick);
                    if self.victory_tab == 1
                        && !right
                        && history_press((&mut h, &mut pick), self.keys, &parts, q, state, player)
                    {
                        (self.history, self.history_pick) = (h, pick);
                        return (true, None);
                    }
                    let list = parts
                        .iter()
                        .find(|a| a.name == main_screen::EXPEDITION_LIST && scroll_bar::over(a, q));
                    if let (Some(list), 2, false) = (list, self.victory_tab, right) {
                        let fit = main_screen::expedition_fit(panel, &c.view);
                        let y = q[1] - list.at[1];
                        moo3_client::screen::hit(&parts, q);
                        self.expedition_bar = self.expedition_bar.press(y, fit);
                        return (true, None);
                    }
                    let hit = moo3_client::screen::hit(&parts, q);
                    let me = main_screen::shown_empire(state, player);
                    match (hit.map(|a| a.name.as_str()), me) {
                        (Some(main_screen::EXPEDITION_BOX), Some(_)) => {
                            if let (Some(a), false) = (hit, right) {
                                self.open_list(ListBox::Expedition, a);
                            }
                            return (true, None);
                        }
                        (Some(main_screen::DEPLOY_EXPEDITION), Some(me)) => {
                            let size = u8::try_from(self.expedition_size).unwrap_or(0);
                            // The state shows those deployed already.
                            let order =
                                moo3_sim::military_ai::expedition_of_size(state, me, size, &[]);
                            return (true, order);
                        }
                        (Some("CnfrmBtR"), _) => {
                            self.open = None;
                            return (true, None);
                        }
                        _ => {}
                    }
                    if parts.first().is_some_and(|a| a.contains(q)) {
                        return (true, None);
                    }
                }
            }
            // The shipyards' tabs, and the FLEETS tab over the design panel.
            if screen.name == main_screen::SHIPYARDS {
                match opens.as_deref() {
                    Some(main_screen::FLEETS_TAB) => {
                        self.ship_fleets = true;
                        return (true, None);
                    }
                    Some(o) if o.eq_ignore_ascii_case("ShipDesign_Ship") => {
                        self.leave_fleets(state, player);
                        return (true, None);
                    }
                    // CURRENT DESIGNS picks its first design
                    // (`0x5182b0`); NEW DESIGN starts again
                    // from the empire's last design (`0x5179f0`,
                    // `0x517320`), and does nothing while it is open.
                    Some(main_screen::CURRENT_DESIGNS_TAB) if !self.ship_fleets => {
                        if !self.discard_asked(main_screen::DesignLeave::CurrentTab) {
                            self.open_current_designs(state, player);
                        }
                        return (true, None);
                    }
                    Some(main_screen::NEW_DESIGN_TAB) if !self.ship_fleets => {
                        if self.design_current {
                            self.design_current = false;
                            main_screen::seed_new_design(state, player, &mut self.new_design);
                        } else {
                            self.discard_asked(main_screen::DesignLeave::NewTab);
                        }
                        return (true, None);
                    }
                    _ => {}
                }
                let sort = self.fleet_sort_box(screen, origin, q, state, player, queued);
                if let Some((of, area)) = sort {
                    if !right {
                        self.open_list(of, &area);
                    }
                    return (true, None);
                }
                if let Some((picks, order, close)) =
                    self.fleets_click(screen, origin, q, state, player, queued)
                {
                    self.fleet_picks = picks;
                    if close {
                        self.open = None;
                    }
                    return (true, order);
                }
            }
            if screen.name == main_screen::TECH_SCREEN {
                match opens.as_deref() {
                    Some(main_screen::TECH_MATRIX) => {
                        self.tech_tab_opens(state);
                        self.tech_matrix = true;
                        return (true, None);
                    }
                    Some(main_screen::TECH_RESEARCH) => {
                        self.tech_tab_opens(state);
                        self.tech_matrix = false;
                        return (true, None);
                    }
                    _ => {}
                }
            }
            if let Some((panel, at, matrix)) =
                self.tech_panel(screen, origin, state, player, queued)
            {
                let parts = moo3_client::screen::areas(panel, at, &matrix.view);
                if let Some(a) = moo3_client::screen::hit(&parts, q) {
                    if a.label.eq_ignore_ascii_case("close") {
                        self.open = None;
                        return (true, None);
                    }
                    if a.name.starts_with("School") {
                        if let Some(s) = main_screen::matrix_school(&self.names, state, &a.label) {
                            self.tech_school = s;
                            self.matrix_pick = None;
                            self.matrix_scroll = None;
                            self.matrix_info_bar = Bar::default();
                        }
                        return (true, None);
                    }
                    if a.name == main_screen::MATRIX_EMPIRE_BOX {
                        if !right {
                            self.open_list(ListBox::Matrix, a);
                        }
                        return (true, None);
                    }
                }
                // The information's scroll bar.
                let list = parts
                    .iter()
                    .find(|a| a.name == main_screen::MATRIX_INFO_LIST);
                let [wide, tall] = main_screen::MATRIX_INFO_BOX;
                let on = list
                    .map(|a| [q[0] - a.at[0], q[1] - a.at[1]])
                    .filter(|p| p[0] < wide && (0.0..tall).contains(&p[1]))
                    .filter(|p| p[0] >= wide - moo3_client::screen::SCROLL_ARROW);
                if let Some(p) = on {
                    self.matrix_info_bar = moo3_client::screen::bar_pressed(
                        p[1],
                        main_screen::MATRIX_INFO_LIST,
                        self.matrix_info_bar,
                    );
                    return (true, None);
                }
                // A technology in the matrix: its information; the list's
                // scroll bar moves it a row or a page.
                if let (Some((list, size)), Some((rows, bar))) =
                    (Self::matrix_box(panel, at), self.matrix_rows(state, player))
                {
                    let (x, y) = (q[0] - list[0], q[1] - list[1]);
                    if x >= 0.0 && y >= 0.0 && x < size[0] && y < size[1] {
                        if x >= size[0] - moo3_client::screen::SCROLL_ARROW {
                            self.matrix_scroll =
                                Some(bar.press(y, main_screen::matrix_fit(rows.len())));
                            return (true, None);
                        }
                        let above = bar.above(main_screen::matrix_fit(rows.len()));
                        let r = ((y + above) / main_screen::MATRIX_ROW_STEP) as usize;
                        let slot = main_screen::MATRIX_APPS
                            .iter()
                            .position(|[from, to]| x >= *from && x < *to);
                        if let Some(&app) = slot.and_then(|k| rows.get(r)?.apps.get(k)) {
                            self.matrix_pick = Some(app);
                            self.matrix_info_bar = Bar::default();
                        }
                        return (true, None);
                    }
                }
                for t in &matrix.tables {
                    let Some(area) = parts.iter().find(|a| a.name == t.rect && a.contains(q))
                    else {
                        continue;
                    };
                    let row = t.row_at(area.at[1], q[1]).and_then(|r| t.clicks.get(r));
                    let order = row.map(|(l, r)| if right { r.clone() } else { l.clone() });
                    return (true, order);
                }
            }
            // The foreign office's tabs, and its DIPLOMACY in-box.
            if screen.name == main_screen::FOREIGN_OFFICE {
                match opens.as_deref() {
                    // Greyed, without a seat (`0x43bb50`): no click.
                    Some(main_screen::SENATE_TAB)
                        if !main_screen::shown_empire(state, player)
                            .is_some_and(|me| main_screen::senate_tab_open(state, me)) =>
                    {
                        return (true, None);
                    }
                    Some(main_screen::SENATE_TAB) => {
                        self.fo_senate = true;
                        self.fo_diplomacy = false;
                        return (true, None);
                    }
                    Some(main_screen::DIPLOMACY_TAB) => {
                        self.open_diplomacy();
                        return (true, None);
                    }
                    Some(main_screen::MATRIX_TAB) => {
                        self.fo_senate = false;
                        self.fo_diplomacy = false;
                        self.fo_matrix.chosen();
                        return (true, None);
                    }
                    _ => {}
                }
            }
            if let Some(order) = self.senate_ballot_click(screen, origin, q, state, player, queued)
            {
                return (true, order);
            }
            if let Some(at) = self.senate_at(screen, origin) {
                let game = moo3_client::senate_screen::Game {
                    state,
                    strings: &self.names.strings,
                    player,
                    queued,
                };
                if right && self.fo_bills.proposing {
                    // Off an open list it closes that.
                    self.fo_bills.close_menu();
                    return (true, None);
                }
                let mut bills = self.fo_bills.clone();
                if let Some(order) = bills.click(&game, &self.all, at, q) {
                    self.fo_bills = bills;
                    return (true, order);
                }
            }
            if let Some(at) = self.diplomacy_at(screen, origin) {
                let done = self.diplomacy_press(at, q, right, state, player, queued);
                if let Some((exchange, done)) = done {
                    self.fo_exchange = exchange;
                    self.fo_theme = done.theme.unwrap_or(self.fo_theme);
                    return (true, done.order);
                }
            }
            if screen.name == main_screen::FINANCE_TABS[0].1 {
                if let Some(moved) = self.budget_press(q, state, player, queued) {
                    if !right {
                        self.budget_sliders = moved.0;
                        self.ground_orders.extend(moved.1);
                    }
                    return (true, None);
                }
                if let Some((item, order)) =
                    self.budget_tab_click(screen, origin, q, state, player, queued)
                {
                    if let Some(i) = item {
                        self.budget_item = i;
                    }
                    return (true, order);
                }
            }
            if let Some((panel, at, view)) =
                self.policy_panel(screen, origin, state, player, queued)
            {
                let parts = moo3_client::screen::areas(panel, at, &view);
                let hit = parts.iter().rev().find(|a| {
                    (["HighrRct", "LowerRct", "GTypeDDM", "ChgGovtR"].contains(&a.name.as_str())
                        || main_screen::ZONING_BUTTONS.contains(&a.name.as_str()))
                        && a.contains(q)
                });
                if let (Some(a), Some(i)) = (hit, Some(self.policy.unwrap_or(0))) {
                    if a.name == "GTypeDDM" {
                        if !right {
                            self.open_list(ListBox::Government, a);
                        }
                        return (true, None);
                    }
                    let (order, pick) = main_screen::policy_click(
                        i,
                        &a.name,
                        state,
                        player,
                        queued,
                        self.government_pick,
                    );
                    self.government_pick = pick;
                    return (true, order);
                }
            }
            if let (true, Some((star, orbit))) = (
                screen.name == main_screen::BUILD_QUEUE_SCREEN,
                self.build_at,
            ) {
                let form = self.formation_button(origin).is_some_and(|a| a.contains(q));
                if let (true, Some(me)) = (form, player) {
                    use moo3_client::formation_window::Goes;
                    self.form_force(state, me, &[], star, Goes::Planet(orbit));
                    return (true, None);
                }
                let hit = moo3_client::screen::hit(&tables, q).map(|a| a.name.clone());
                match hit.as_deref() {
                    Some(main_screen::BUILD_ITEM) => {
                        // SCRAP ITEM with an entry picked.
                        if let Some(entry) = self.build_entry.take() {
                            let order =
                                main_screen::scrap_order(state, (star, orbit), entry, queued);
                            return (true, order);
                        }
                        return (true, main_screen::build_order(star, orbit, self.build_pick));
                    }
                    Some(main_screen::REPEAT_LOCK) => {
                        return (
                            true,
                            main_screen::repeat_order(state, (star, orbit), queued),
                        );
                    }
                    _ => {}
                }
                // The entries take drops and right clicks in the original
                // (`DRAGDROP`, `RTMBHDLR`), not plain buttons.
                let entry = tables.iter().find_map(|a| {
                    let k = main_screen::BUILD_ENTRIES
                        .iter()
                        .position(|e| *e == a.name)?;
                    a.contains(q).then_some(k as u8)
                });
                if let Some(k) = entry {
                    let (pick, order) =
                        main_screen::entry_click(state, (star, orbit), self.build_entry, k, queued);
                    self.build_entry = pick;
                    return (true, order);
                }
                let list = tables
                    .iter()
                    .find(|a| a.name == main_screen::BUILD_ITEMS && a.contains(q));
                let picks = main_screen::shown_empire(state, player)
                    .and_then(|id| state.empire(id))
                    .zip(main_screen::planet_at(state, star, orbit))
                    .map(|(e, p)| main_screen::build_picks(state, e, p))
                    .unwrap_or_default();
                if let (Some(list), Some(t)) = (list, content.tables.first()) {
                    if let Some(&d) = t.row_at(list.at[1], q[1]).and_then(|r| picks.get(r)) {
                        self.build_pick = Some(d);
                        self.build_entry = None;
                    }
                    return (true, None);
                }
            }
            if screen.name == main_screen::PLANETS_SCREEN {
                // The INFORMATION and LOCATION tabs.
                match opens.as_deref() {
                    Some(main_screen::PLANETS_LOCATION) => {
                        self.planets_location = true;
                        return (true, None);
                    }
                    Some(main_screen::PLANETS_INFORMATION) => {
                        self.planets_location = false;
                        return (true, None);
                    }
                    _ => {}
                }
                // The map covers the lines but for their pictures.
                if self.planets_location
                    && self.planets_map_box(origin).is_some_and(|(at, size)| {
                        q[0] >= at[0]
                            && q[1] >= at[1]
                            && q[0] < at[0] + size[0]
                            && q[1] < at[1] + size[1]
                    })
                {
                    return (true, None);
                }
                let hit = moo3_client::screen::hit(&tables, q);
                let list = hit.and_then(|a| {
                    let sorts = &main_screen::PLANET_SORT_BOXES;
                    let of = match a.name.as_str() {
                        main_screen::PLANET_VIEW_BOX => ListBox::PlanetView,
                        main_screen::PLANET_DETAILS_BOX => ListBox::PlanetDetails,
                        name => ListBox::PlanetSort(sorts.iter().position(|b| *b == name)?),
                    };
                    Some((of, a))
                });
                if let Some((of, a)) = list {
                    if !right {
                        self.open_list(of, a);
                    }
                    return (true, None);
                }
                let filter = main_screen::PLANET_FILTER_NAMES
                    .iter()
                    .position(|f| tables.iter().any(|a| a.contains(q) && a.label == *f));
                if let Some(k) = filter {
                    self.planet_filters ^= 1 << k;
                    self.planets_again(state, player);
                    return (true, None);
                }
                let button = main_screen::PLANET_ORDERS
                    .iter()
                    .position(|f| tables.iter().any(|a| a.contains(q) && a.label == *f));
                if let (Some(b), Some(at), Some(me)) = (button, self.planet_pick, player) {
                    let order = main_screen::planet_order_active(state, me, b, at)
                        .then(|| main_screen::planet_order(state, me, b, at, queued));
                    return (true, order.flatten());
                }
                // A planet's line opens its information screen.
                let list = tables.iter().find(|a| {
                    a.name == main_screen::PLANET_LIST
                        && (a.contains(q) || main_screen::on_planet_bar(a, q))
                });
                let id = main_screen::shown_empire(state, player);
                if let (Some(list), Some(id)) = (list, id) {
                    let (_, _, spots) =
                        main_screen::planets_list(state, id, &self.names, self.planet_picks());
                    let fit = main_screen::planet_fit(spots.len(), list);
                    let y = q[1] - list.at[1];
                    if main_screen::on_planet_bar(list, q) {
                        self.planet_bar = self.planet_bar.press(y, fit);
                        return (true, None);
                    }
                    let first = self.planet_bar.first(fit);
                    // The arrows of a line's details open the planet's
                    // screen on what they show (`0x4ca4e0`).
                    let jump = main_screen::planet_jump_under(
                        self.planet_line_layout(self.planet_details),
                        self.planet_details,
                        [q[0] - list.at[0], y],
                    );
                    // A line's Econ AI box switches the viceroy (order 72,
                    // `0x4cb1e0`).
                    let econ_ai = main_screen::planet_econ_ai_under(
                        self.planet_line_layout(self.planet_details),
                        self.planet_details,
                        [q[0] - list.at[0], y],
                    );
                    let step = main_screen::PLANET_LINE_STEP;
                    let spot = match content.tables.first() {
                        Some(t) => t.row_at(list.at[1], q[1]),
                        None => Some((y / step) as usize),
                    }
                    .filter(|r| *r < main_screen::PLANET_LINES)
                    .and_then(|r| spots.get(first + r));
                    if let Some(&(star, orbit)) = spot {
                        // A click picks the line, for the buttons, and no
                        // more, even on the line already picked. A double
                        // click on one of the empire's own planets opens its
                        // information screen.
                        let own = main_screen::planet_rows(state, id)
                            .iter()
                            .any(|r| (r.star, r.orbit) == (star, orbit));
                        if econ_ai && own {
                            let at = (star, orbit);
                            return (true, main_screen::viceroy_order(state, at, queued));
                        }
                        if let Some(to) = jump.filter(|_| own) {
                            self.planet_pick = Some((star, orbit));
                            self.open_planet((star, orbit), Opener::List);
                            self.planet.jump(to);
                            return (true, None);
                        }
                        self.planet_pick = Some((star, orbit));
                        if own && self.double {
                            self.open_planet((star, orbit), Opener::List);
                        }
                        return (true, None);
                    }
                }
            }
            if screen.name == main_screen::SHIPYARDS && !self.ship_fleets {
                // SELECTED ITEM INFORMATION's scroll bar.
                let list = tables
                    .iter()
                    .find(|a| a.name == main_screen::ITEM_INFO_LIST);
                let [wide, tall] = main_screen::ITEM_INFO_BOX;
                let on = list.map(|a| [q[0] - a.at[0], q[1] - a.at[1]]).filter(|p| {
                    (main_screen::ITEM_INFO_BAR..wide).contains(&p[0])
                        && (0.0..tall).contains(&p[1])
                });
                if let Some(p) = on {
                    let (_, fit, bar) = self.item_info(state, player);
                    self.item_info_bar = (self.item_info_key(), bar.press(p[1], fit));
                    return (true, None);
                }
            }
            // The parts box's scroll bar, and the part under the pointer.
            let mut part_row = None;
            if screen.name == main_screen::SHIPYARDS && !self.ship_fleets {
                let list = design_lists::PARTS;
                let rows = content.tables.iter().find(|t| t.rect == list.rect);
                let area = tables.iter().find(|a| a.name == list.rect);
                if let (Some(rows), Some(area)) = (rows.map(|t| t.rows.len()), area) {
                    if let Some(y) = list.bar_at(area, q) {
                        self.parts_bar = self.parts_bar.press(y, list.fit(rows));
                        return (true, None);
                    }
                    part_row = list.row_at(area, q, rows, self.parts_bar);
                }
            }
            if screen.name == main_screen::SHIPYARDS && !self.ship_fleets && self.design_current {
                // A line of CURRENT DESIGNS' list picks its design; the
                // line of the parts stays (`0x517c10`).
                if let Some((area, words)) = self.current_designs_list(state, player, origin) {
                    let (list, rows) = (design_lists::DESIGNS, words.rows.len());
                    if let Some(y) = list.bar_at(&area, q) {
                        self.designs_bar = self.designs_bar.press(y, list.fit(rows));
                        return (true, None);
                    }
                    if let Some(row) = list.row_at(&area, q, rows, self.designs_bar) {
                        self.current_picks.design = row;
                        self.current_name = None;
                        self.light_current(state, player);
                        return (true, None);
                    }
                }
                // The filter boxes, Hide Obsolete and MARK OBSOLETE.
                if let Some((tab, at)) = self.current_designs_at(screen, origin) {
                    let parts = moo3_client::screen::areas(tab, at, &View::default());
                    let filter = parts.iter().filter(|a| a.contains(q)).find_map(|a| {
                        let mut boxes = main_screen::DESIGN_FILTER_BOXES.iter();
                        Some((boxes.position(|key| main_screen::area_is(a, key, at))?, a))
                    });
                    if let Some((k, a)) = filter {
                        if !right {
                            self.open_list(ListBox::Filter(k), a);
                        }
                        return (true, None);
                    }
                    let on = |name: &str| parts.iter().any(|a| a.name == name && a.contains(q));
                    if on(main_screen::HIDE_OBSOLETE) {
                        main_screen::keep_shown(state, player, &mut self.current_picks);
                        self.current_picks.hide_obsolete = !self.current_picks.hide_obsolete;
                        self.designs_bar = Bar::default();
                        self.current_picks.design = 0;
                        self.light_current(state, player);
                        return (true, None);
                    }
                    if on(main_screen::MARK_OBSOLETE) {
                        let picks = self.current_picks;
                        let order = main_screen::mark_obsolete_order(state, player, picks);
                        let marks = matches!(
                            order,
                            Some(Command::SetDesignObsolete { obsolete: true, .. })
                        );
                        if marks && self.keys.shift_key() {
                            let clear = main_screen::clear_queued_order(state, player, picks, true);
                            self.ground_orders.extend(clear);
                        }
                        if order.is_some() {
                            self.current_picks =
                                main_screen::picks_after_mark(state, player, picks);
                            self.current_name = None;
                            self.light_current(state, player);
                        }
                        return (true, order);
                    }
                }
                let clear = |a: &moo3_client::screen::Area| a.name == main_screen::CLEAR_QUEUED;
                if tables.iter().any(|a| clear(a) && a.contains(q)) {
                    let started = self.keys.shift_key();
                    let picks = self.current_picks;
                    let order = main_screen::clear_queued_order(state, player, picks, started);
                    return (true, order);
                }
                // A line of the parts box picks that part (`0x516630`).
                if let Some(row) = part_row {
                    self.current_picks.part = row;
                    self.light_current(state, player);
                    return (true, None);
                }
            }
            if screen.name == main_screen::SHIPYARDS && !self.ship_fleets && !self.design_current {
                let hit = moo3_client::screen::hit(&tables, q);
                let target = hit.and_then(|a| {
                    main_screen::DESIGN_BOXES
                        .iter()
                        .position(|b| *b == a.name)
                        .or_else(|| (a.name == main_screen::AUTO_BUILD).then_some(3))
                        .or_else(|| {
                            a.label
                                .eq_ignore_ascii_case(main_screen::CONFIRM_DESIGN)
                                .then_some(4)
                        })
                });
                // The parts box: a line, the quantity buttons and REMOVE
                // ITEM.
                let button = tables
                    .iter()
                    .filter(|a| a.name == "EUINRect" && a.size == [21.0, 21.0] && a.contains(q))
                    .map(|a| a.at[0])
                    .next();
                let more_x = tables
                    .iter()
                    .filter(|a| a.name == "EUINRect" && a.size == [21.0, 21.0])
                    .map(|a| a.at[0])
                    .fold(f32::MAX, f32::min);
                let part = if let Some(x) = button {
                    Some(if x <= more_x {
                        main_screen::PartClick::More
                    } else {
                        main_screen::PartClick::Fewer
                    })
                } else if hit
                    .is_some_and(|a| a.label.eq_ignore_ascii_case(main_screen::REMOVE_ITEM))
                {
                    Some(main_screen::PartClick::Remove)
                } else {
                    part_row.map(main_screen::PartClick::Line)
                };
                let stealth = |a: &moo3_client::screen::Area| a.name == main_screen::STEALTH_BOX;
                if tables.iter().any(|a| stealth(a) && a.contains(q)) {
                    main_screen::press_stealth(state, player, &mut self.new_design);
                    return (true, None);
                }
                if let Some(click) = part {
                    main_screen::new_design_parts(click, state, player, &mut self.new_design);
                    return (true, None);
                }
                if let (Some(which @ 0..=2), Some(a)) = (target, hit) {
                    if !right {
                        self.open_list(ListBox::Design(which), a);
                    }
                    return (true, None);
                }
                if target == Some(3) && self.new_design.changed {
                    self.discard_asked(main_screen::DesignLeave::AutoBuild);
                    return (true, None);
                }
                if let Some(t) = target {
                    let order =
                        main_screen::new_design_click(t, state, player, &mut self.new_design);
                    return (true, order);
                }
            }
            if screen.name == main_screen::VICTORY_SCREEN {
                let on = |name| tables.iter().find(|a| a.name == name && a.contains(q));
                if let (Some(a), false) = (on(main_screen::ANALYSED_BOX), right) {
                    self.open_list(ListBox::Analysed, a);
                    return (true, None);
                }
                let me = main_screen::shown_empire(state, player);
                let other = me.is_some_and(|me| {
                    let first = || main_screen::analysed_empire(state, me);
                    self.analysed.unwrap_or_else(first) != me
                });
                let engagement = on(main_screen::ENGAGEMENT_BOX).filter(|_| other && !right);
                if let Some(a) = engagement {
                    self.open_list(ListBox::Engagement, a);
                    return (true, None);
                }
            }
            if screen.name == main_screen::EMPIRE_SCREEN {
                let category = main_screen::POLICIES
                    .iter()
                    .position(|p| tables.iter().any(|a| a.name == p.0 && a.contains(q)));
                if let Some(i) = category {
                    self.policy = Some(i);
                    self.government_pick = None;
                    return (true, None);
                }
            }
            if screen.name == main_screen::TECH_SCREEN && !self.tech_matrix {
                let me = main_screen::shown_empire(state, player).and_then(|id| state.empire(id));
                // An upcoming possibility: its information.
                let up = main_screen::UPCOMING
                    .iter()
                    .position(|r| tables.iter().any(|a| a.name == *r && a.contains(q)));
                if let (Some(k), Some(e)) = (up, me) {
                    let shown = main_screen::upcoming(state, e, self.tech_school);
                    if let Some(&i) = shown.get(k) {
                        self.tech_upcoming = Some(i);
                        self.tech_info_bar = Bar::default();
                    }
                    return (true, None);
                }
                // The information pane's scroll bar.
                let pane = tables
                    .iter()
                    .find(|a| a.name == "UpInfRct" && a.contains(q));
                if let Some(a) = pane.filter(|a| q[0] >= a.at[0] + a.size[0] - 15.0) {
                    self.tech_info_bar = moo3_client::screen::bar_pressed(
                        q[1] - a.at[1],
                        main_screen::INFO_LIST,
                        self.tech_info_bar,
                    );
                    return (true, None);
                }
                // The research items: a click picks one, the bar scrolls.
                let list = tables
                    .iter()
                    .find(|a| a.name == main_screen::RESEARCH_ITEMS && a.contains(q));
                if let (Some(a), Some(e)) = (list, me) {
                    let items = main_screen::research_item_apps(e);
                    let fit = Self::research_items_fit(items.len(), a.size[1]);
                    let y = q[1] - a.at[1];
                    if q[0] >= a.at[0] + a.size[0] - 15.0 {
                        self.tech_items_bar = self.tech_items_bar.press(y, fit);
                    } else {
                        let down = y + self.tech_items_bar.above(fit);
                        let row = (down / main_screen::RESEARCH_ITEM_STEP) as usize;
                        if let Some(&i) = items.get(row) {
                            self.tech_item = Some(i);
                            self.tech_overview_bar = Bar::default();
                        }
                    }
                    return (true, None);
                }
                // The item overview's.
                let pane = tables
                    .iter()
                    .find(|a| a.name == "OvervRct" && a.contains(q));
                if let Some(a) = pane.filter(|a| q[0] >= a.at[0] + a.size[0] - 15.0) {
                    self.tech_overview_bar = moo3_client::screen::bar_pressed(
                        q[1] - a.at[1],
                        main_screen::OVERVIEW_LIST,
                        self.tech_overview_bar,
                    );
                    return (true, None);
                }
                // A school line: its name picks it, its arrows move its
                // slider a step.
                let lines = tables
                    .iter()
                    .find(|a| a.name == "SchoolsR" && a.contains(q));
                let templated =
                    moo3_client::screen::child_named(screen, "SchoolsR", main_screen::SCHOOL_LINE)
                        .is_some();
                if let (Some(list), Some(e), true) = (lines, me, templated) {
                    let row = ((q[1] - list.at[1]) / main_screen::SCHOOL_LINE_STEP) as usize;
                    let x = q[0] - list.at[0];
                    if row < e.tech.schools.len() {
                        let within = |r: [f32; 2]| x >= r[0] && x < r[1];
                        // The lock and the slider, as the template has them.
                        let at = [
                            list.at[0],
                            list.at[1] + row as f32 * main_screen::SCHOOL_LINE_STEP,
                        ];
                        let parts = moo3_client::screen::child_named(
                            screen,
                            "SchoolsR",
                            main_screen::SCHOOL_LINE,
                        )
                        .map(|t| moo3_client::screen::node_areas(screen, t, at, &View::default()))
                        .unwrap_or_default();
                        let lock = parts.iter().find(|a| a.name == main_screen::SCHOOL_LOCK);
                        if lock.is_some_and(|a| a.contains(q)) {
                            // Off without research points, as the slider.
                            if right || e.research == 0 {
                                return (true, None);
                            }
                            return (true, main_screen::lock_school(state, e, row, queued));
                        }
                        if x < main_screen::SCHOOL_NAME_END {
                            self.tech_school = main_screen::school_order(state)
                                .get(row)
                                .copied()
                                .unwrap_or(row);
                            self.tech_upcoming = None;
                            // It presses the school's first possibility,
                            // whose information starts at its top.
                            self.tech_info_bar = Bar::default();
                            return (true, None);
                        }
                        let (down, up) = (
                            within(main_screen::SCHOOL_DOWN),
                            within(main_screen::SCHOOL_UP),
                        );
                        let share = main_screen::school_share(
                            state,
                            &self.school_shares(state, e, queued),
                            row,
                        );
                        let bar = parts.iter().find(|a| a.name == main_screen::SCHOOL_BAR);
                        // Without research points the slider is off.
                        let on = !right && e.research != 0;
                        if let (Some(share), Some(bar), true) = (share, bar, on) {
                            use moo3_client::school_slider::Held;
                            let left = bar.at[0] + main_screen::SCHOOL_TRACK_AT;
                            let wide = moo3_client::school_slider::WIDE;
                            let (held, to) = if Held::on_thumb(left, share, q[0]) {
                                (Held::thumb(row, left, share, q[0]), share)
                            } else if down || up {
                                Held::arrow(row, up, share)
                            } else if (left..left + wide).contains(&q[0]) {
                                Held::track(row, left, share, q[0])
                            } else {
                                return (true, None);
                            };
                            self.tech_held = Some(held);
                            self.move_school(row, |_| to, state, player, queued);
                            return (true, None);
                        }
                    }
                }
                // A school's or a research item's name picks it; the rest
                // of its line sets its funding.
                for t in &content.tables {
                    let Some(area) = tables.iter().find(|a| a.name == t.rect && a.contains(q))
                    else {
                        continue;
                    };
                    let names_end = area.at[0]
                        + 8.0
                        + t.columns.get(1).map_or(0.0, |c| *c as f32 / 1000.0)
                            * (area.size[0] - 16.0);
                    let Some(row) = t.row_at(area.at[1], q[1]) else {
                        continue;
                    };
                    if q[0] >= names_end {
                        continue;
                    }
                    if t.rect == "SchoolsR" {
                        self.tech_school = main_screen::school_order(state)
                            .get(row)
                            .copied()
                            .unwrap_or(row);
                        self.tech_upcoming = None;
                        self.tech_info_bar = Bar::default();
                        return (true, None);
                    }
                }
            }
            for t in &content.tables {
                let Some(area) = tables.iter().find(|a| a.name == t.rect) else {
                    continue;
                };
                if !area.contains(q) {
                    continue;
                }
                let row = t.row_at(area.at[1], q[1]).and_then(|r| t.clicks.get(r));
                if let Some((left, right_order)) = row {
                    let order = if right { right_order } else { left };
                    return (true, Some(order.clone()));
                }
            }
        }
        let view = View {
            hide: main_screen::view_hidden(),
            ..View::default()
        };
        let held = if right {
            None
        } else {
            self.panel_picked(q, (state, player, queued))
        };
        // The fleet panel takes clicks on it.
        if let Some(done) = self.fleet_panel_click(q, state, player, queued) {
            self.hold_panel(held, q);
            return done;
        }
        // The star system screen takes clicks on the map's area.
        if let Some(done) = self.system_click(q, state, player, queued) {
            self.hold_panel(held, q);
            return done;
        }
        let areas = moo3_client::screen::areas(&layout, [0.0, 0.0], &view);
        // The selected star's panel, which the bars at the top and the
        // bottom cover.
        let (top, foot) = main_screen::MAP_ROWS;
        if (top..foot).contains(&q[1]) && moo3_client::screen::hit(&areas, q).is_none() {
            if let Some(done) = self.star_panel_click(q, state, player, queued) {
                return done;
            }
        }
        // Clicks inside an open screen stay there.
        let used = self.bar_click(&areas, q, right, state)
            || (self.open.is_some() && q[1] > main_screen::FRAME_ORIGIN[1]);
        (used, None)
    }

    /// A click at `q` on the bars while a screen fills the space between.
    fn bars_click(
        &mut self,
        layout: &moo3_data::layout::Layout,
        q: [f32; 2],
        right: bool,
        state: &GameState,
    ) {
        let view = View {
            hide: main_screen::view_hidden(),
            ..View::default()
        };
        let areas = moo3_client::screen::areas(layout, [0.0, 0.0], &view);
        self.bar_click(&areas, q, right, state);
    }

    /// A click on the main screen's own buttons (`areas`): the top bar's
    /// and the tabs. Whether it was on one. The ASSEMBLY screens leave the
    /// bars in the open: a button that opens a screen closes them first.
    fn bar_click(
        &mut self,
        areas: &[moo3_client::screen::Area],
        q: [f32; 2],
        right: bool,
        state: &GameState,
    ) -> bool {
        let Some(area) = moo3_client::screen::hit(areas, q) else {
            return false;
        };
        if let Some(target) = area.opens.as_ref().filter(|_| !self.tabs_wait()) {
            self.close_assembly();
            self.press_department(target, state);
        }
        if area.name == main_screen::END_TURN && !right {
            self.end_turn = true;
        }
        if area.name == main_screen::TIME_DISPLAY && !right {
            let timed = self.turn_clock.is_some();
            self.time_way = main_screen::next_time_way(self.time_way, timed);
        }
        if area.name == main_screen::GAME_MENU {
            self.menu = true;
        }
        if area.name == moo3_client::encyclopedia::BUTTON && !right {
            self.close_assembly();
            self.open_encyclopedia();
        }
        if area.name == main_screen::SITREP {
            self.close_assembly();
            self.press_sitrep();
        }
        true
    }

    /// A right press at `p` in the window: whether it did anything, and its
    /// order. The original's buttons, sliders and lists read the left button
    /// alone (`0x7336d0`, `0x725d30`, `0x70fb60`); help apart, the right one
    /// closes an open list or menu it is off (`0x6fde90`, `0x44e820`), and
    /// has a use of its own on just a few controls (`RTMBHDLR`): a unit of
    /// GROUND FORCES (`0x4b3160`), a ship in a ring of SHIP TASK FORCE
    /// (`0x4de1c0`), and with Shift down an item of a planet's build queues
    /// (`0x575a80`, `0x574880`). It drags the galaxy map too, which is the
    /// window's to do.
    fn right_click(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> (bool, Option<Command>) {
        // Not on a line or on its box.
        if self.list_holds(p) {
            return (false, None);
        }
        let mut used = self.close_list();
        if used {
            moo3_client::screen::set_pressed(moo3_client::dropdown::CLOSE);
        }
        let q = [0, 1].map(|i| (p[i] - self.fit.1[i]) / self.fit.0);
        // CHOOSE RACE's colours close too (`0x425510`).
        if let Some(Front::Race(s)) = &mut self.front {
            use moo3_client::choose_race::COLOUR_MENU_SIZE;
            let off = |at: &[f32; 2]| {
                (0..2).any(|i| !(at[i]..at[i] + COLOUR_MENU_SIZE[i]).contains(&q[i]))
            };
            used |= s.menu.take_if(|at| off(at)).is_some();
        }
        if self.keys_wait()
            || self.encyclopedia.is_some()
            || self.hot_list
            || self.notes.showing().is_some()
            || self.alarm_box.is_some()
        {
            return (used, None);
        }
        if self.menu {
            let layout = self.layout.as_ref();
            let parts = layout.map(|l| moo3_client::screen::areas(l, [0.0; 2], &View::default()));
            let on = |a: &moo3_client::screen::Area| {
                [main_screen::GAME_MENU, main_screen::GAME_MENU_LIST].contains(&a.name.as_str())
                    && a.contains(q)
            };
            if parts.iter().flatten().any(on) {
                return (used, None);
            }
            self.menu = false;
            used = true;
        }
        let parts = |key: &str, at| {
            let l = self.all.get(&key.to_ascii_lowercase());
            l.map(|l| moo3_client::screen::areas(l, at, &View::default()))
        };
        if let Some(window) = &self.formation {
            use moo3_client::formation_window::{AT, LAYOUT};
            if parts(LAYOUT, AT).is_some_and(|a| window.takes_right(&a, q)) {
                return (true, self.formation_click(q, true, state, player));
            }
            return (used, None);
        }
        if let Some(window) = &self.task_force {
            use moo3_client::task_force_window::{AT, LAYOUT};
            if parts(LAYOUT, AT).is_some_and(|a| window.takes_right(&a, q)) {
                let act = TaskForceAct::Click(q, true);
                return (true, self.task_force_act(act, state, player));
            }
            return (used, None);
        }
        if let Some(g) = self.planet_game(state, player, queued) {
            let mut planet = self.planet.clone();
            if let Some(done) = planet.right_press(&g, q) {
                self.planet = planet;
                return (true, self.planet_done(done, state, player));
            }
        }
        (used, None)
    }

    /// GROUND FORCES or SHIP TASK FORCE is up.
    fn assembling(&self) -> bool {
        self.formation.is_some() || self.task_force.is_some()
    }

    /// Closes them as their CANCEL does, with what was picked: the original
    /// presses it for the button that opens another screen (`0x9d9254`).
    fn close_assembly(&mut self) {
        self.formation = None;
        self.task_force = None;
    }

    /// A click at `q` with one of them up. They fill the game's screen
    /// between the bars, whose buttons still work; but an open list, or the
    /// box saying why a ship cannot join, takes every click.
    fn assembly_click(
        &mut self,
        layout: &moo3_data::layout::Layout,
        q: [f32; 2],
        right: bool,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<Command> {
        let keeps = self.formation.as_ref().is_some_and(|f| f.list_down())
            || self.task_force.as_ref().is_some_and(|f| f.list_down());
        let [lo, hi] = main_screen::MAP_BOX;
        if !keeps && !(lo[1]..hi[1]).contains(&q[1]) {
            if let Some(window) = &mut self.formation {
                window.stop_typing();
            }
            if let Some(window) = &mut self.task_force {
                window.stop_typing();
            }
            self.bars_click(layout, q, right, state);
            return None;
        }
        if self.formation.is_some() {
            return self.formation_click(q, right, state, player);
        }
        let act = TaskForceAct::Click(q, right);
        self.task_force_act(act, state, player)
    }

    /// A hot key with one of them up. Those that stand for a button do as
    /// it does; the map's and those of the screen behind do nothing
    /// (`0x452620`, `0x95846c`). Whether the key goes on.
    fn key_over_assembly(&mut self, key: moo3_client::hotkeys::HotKey) -> bool {
        use moo3_client::hotkeys::HotKey;
        if !self.assembling() {
            return true;
        }
        match key {
            HotKey::Department(_) | HotKey::Encyclopedia | HotKey::SitRep | HotKey::Map => {
                self.close_assembly();
                true
            }
            HotKey::EndTurn | HotKey::List | HotKey::Note => true,
            _ => false,
        }
    }

    /// A hot key behind a panel (`0x452620`, `0x452c70`). What needs a
    /// button does nothing, for the panel took them all off the screen.
    /// Those that go to a star or a ship picture do, on a map that shows it
    /// only when the panel closes.
    fn key_behind_panel(&mut self, key: moo3_client::hotkeys::HotKey) -> KeyDone {
        use moo3_client::hotkeys::HotKey;
        let map = !self.covered() && self.system_view.is_none();
        match key {
            HotKey::EndTurn => return KeyDone::EndTurn,
            HotKey::List if self.hot_list => {
                self.hot_list = false;
                self.settle();
                self.sounds.push(moo3_client::screen::PANEL_CLOSES);
            }
            // There is one already (`0x44f540`).
            HotKey::List if self.under.iter().any(|u| matches!(u, Under::List)) => {
                return KeyDone::Nothing;
            }
            HotKey::List => {
                self.cover();
                self.hot_list = true;
                self.sounds.push(moo3_client::screen::PANEL_OPENS);
            }
            HotKey::Note => self.notes_again(),
            HotKey::Map => self.go_to_map(),
            HotKey::Home | HotKey::System { .. } | HotKey::Fleet { .. } if map => {
                self.unseen.push(key);
                return KeyDone::Nothing;
            }
            HotKey::Level if !self.covered() => {
                self.unseen.push(key);
                return KeyDone::Nothing;
            }
            // The planet screen it would open is lost
            // (`docs/original-bugs.md`).
            HotKey::Colony if map => {
                self.colony_lost = true;
                return KeyDone::Nothing;
            }
            _ => return KeyDone::Nothing,
        }
        KeyDone::Shown(None)
    }

    /// The star the `h` or `s` key goes to.
    fn key_star(
        &self,
        key: moo3_client::hotkeys::HotKey,
        state: &GameState,
        me: Option<EmpireId>,
    ) -> Option<moo3_core::StarId> {
        use moo3_client::hotkeys::{step, HotKey};
        let viewer = main_screen::shown_empire(state, me);
        let home = viewer.and_then(|e| state.empire(e)).and_then(|e| e.home);
        match (key, self.selected) {
            (HotKey::System { back }, Some(at)) => {
                let own = viewer.map(|e| main_screen::held_systems(state, e));
                let own = own.unwrap_or_default();
                let now = own.iter().position(|&s| s == at);
                step(now, own.len(), back).map(|i| own[i])
            }
            // It starts from the home system.
            _ => home,
        }
    }

    /// Before the window is drawn: what lay under a closed panel is up
    /// again, `g` goes on, and the map, if it shows, is where the keys
    /// pressed behind the panels took it. The fleet panel stays as it was
    /// (`0x44cfc0` does not find it there).
    fn catch_up(
        &mut self,
        state: &GameState,
        me: Option<EmpireId>,
        queued: &[Command],
        camera: &mut Camera,
    ) {
        use moo3_client::hotkeys::HotKey;
        use moo3_client::scene::star_point;
        self.settle();
        if self.to_map {
            self.go_to_map();
        }
        if self.depth() > 0 {
            return;
        }
        for key in std::mem::take(&mut self.unseen) {
            let point = match key {
                HotKey::Level => {
                    camera.level();
                    None
                }
                HotKey::Fleet { back } => {
                    self.next_fleet(state, me, queued, camera, back).map(|s| {
                        self.hot_fleet = s.forces.first().copied();
                        self.pick_star(state, None);
                        [s.point[0], s.point[1]]
                    })
                }
                _ => {
                    let star = self.key_star(key, state, me);
                    let star = star.filter(|&s| self.selected != Some(s));
                    star.and_then(|s| Some((s, star_point(state, s)?)))
                        .map(|(s, at)| {
                            self.pick_star(state, Some(s));
                            [at[0], at[1]]
                        })
                }
            };
            if let Some(at) = point {
                camera.look_at(at);
            }
        }
    }

    /// Does what a hot key asks for ([`moo3_client::hotkeys`]), but for the
    /// turn's end.
    fn press_key(
        &mut self,
        key: moo3_client::hotkeys::HotKey,
        state: &GameState,
        me: Option<EmpireId>,
        queued: &[Command],
        camera: &mut Camera,
    ) -> KeyDone {
        use moo3_client::hotkeys::HotKey;
        use moo3_client::saves::Mode;
        use moo3_client::scene::star_point;
        if !self.takes_keys() {
            return KeyDone::Nothing;
        }
        // Ctrl+S and Ctrl+O come before all else (`0x4d0020`).
        let panel = match key {
            HotKey::Save => Some(Mode::Save),
            HotKey::Load => Some(Mode::Load),
            _ => None,
        };
        if let Some(mode) = panel {
            self.close_list();
            self.open_saves(mode, state, me);
            // By the key the name box has the focus at once (`0x44a620`);
            // from the menu the click that opened it takes it away again.
            if let Some(p) = self.saves.as_mut().filter(|p| p.mode == Mode::Save) {
                p.focus(Some(p.name.text.chars().count()));
            }
            return KeyDone::Shown(None);
        }
        self.settle();
        let panels = self.depth() > 0;
        // A text box keeps the keys, though a panel lies over it
        // (`0x72f900`).
        let asks =
            self.design_asks().is_some() || self.task_force.as_ref().is_some_and(|f| f.asks());
        if panels && self.text_held() || !panels && asks {
            return KeyDone::Nothing;
        }
        self.close_list();
        // The table's gate (`0x4ee240`): a Master's note takes Space and
        // `m`, its button. `b` is not the table's but the map's own
        // (`0x567c00`), which goes on behind a note.
        if self.notes.showing().is_some() {
            match key {
                HotKey::SitRep | HotKey::Note if self.note_on_top() => {
                    self.notes_next();
                    return KeyDone::Shown(None);
                }
                HotKey::Borders if !panels => {}
                _ => return KeyDone::Nothing,
            }
        }
        if panels {
            return self.key_behind_panel(key);
        }
        if !self.key_over_assembly(key) {
            return KeyDone::Nothing;
        }
        let viewer = main_screen::shown_empire(state, me);
        // The map alone, and the planet screen over it.
        let map = !self.covered() && self.system_view.is_none();
        let planet = self.open.as_deref() == Some(main_screen::PLANET_INFO);
        let mut look = None;
        match key {
            HotKey::Department(k) => {
                let target = main_screen::SCREENS[k].0;
                self.press_department(target, state);
            }
            HotKey::Encyclopedia => self.open_encyclopedia(),
            HotKey::SitRep => self.press_sitrep(),
            HotKey::EndTurn => return KeyDone::EndTurn,
            HotKey::Tab { back } => self.step_tab(back, state, me),
            HotKey::Home | HotKey::System { .. } if map => {
                look = self.key_star(key, state, me);
            }
            HotKey::Fleet { back } if map => {
                let Some(spot) = self.next_fleet(state, me, queued, camera, back) else {
                    return KeyDone::Nothing;
                };
                self.pick_star(state, None);
                camera.look_at([spot.point[0], spot.point[1]]);
                self.show_fleet(spot, me);
            }
            HotKey::List => {
                self.hot_list = true;
                self.sounds.push(moo3_client::screen::PANEL_OPENS);
            }
            HotKey::Planet { back } if planet => {
                if let Some(next) = self.next_planet(state, me, back) {
                    self.planet.moved();
                    self.info_at = Some(next);
                }
            }
            HotKey::Planet { back } if !self.covered() => {
                return KeyDone::Shown(self.next_in_system(state, me, queued, back));
            }
            HotKey::Colony if planet && self.planet.opener == Opener::Key => self.open = None,
            HotKey::Colony if map && !self.colony_lost => {
                let capital = || {
                    let e = state.empire(viewer?)?;
                    Some((e.home?.0 as usize, e.capital?))
                };
                if let Some(at) = self.info_at.or_else(capital) {
                    self.open_planet(at, Opener::Key);
                }
            }
            HotKey::Back if planet => self.open = self.planet.opener.back().map(str::to_owned),
            HotKey::Back if !self.covered() => self.system_view = None,
            HotKey::Map => self.go_to_map(),
            HotKey::Level if !self.covered() => camera.level(),
            HotKey::Note => self.notes_again(),
            HotKey::Borders if map => {
                self.borders = !self.borders;
                self.list_fleets(state);
            }
            // A screen lies over the map they are for, or none that they are
            // for is open.
            _ => return KeyDone::Nothing,
        }
        // Nothing for the star that is picked already (`0x570a70`).
        let look = look.filter(|&s| self.selected != Some(s));
        if let Some((star, at)) = look.and_then(|s| Some((s, star_point(state, s)?))) {
            self.fleet_panel = None;
            self.pick_star(state, Some(star));
            camera.look_at([at[0], at[1]]);
        }
        KeyDone::Shown(None)
    }

    /// Picks the star system screen's next planet by orbit, or the one
    /// before, going round, whoever owns it, as a click on it does
    /// (`0x4918c0`). With none picked the first, or the last. Gives the
    /// order of a button that waited for a planet.
    fn next_in_system(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        back: bool,
    ) -> Option<Command> {
        use moo3_client::{hotkeys::step, system_screen as sys};
        let v = self.system_view.as_mut()?;
        let spots = sys::orbit_spots(state, v.star, player);
        let mut orbits: Vec<u8> = spots.iter().map(|s| s.orbit).collect();
        orbits.sort_unstable();
        let now = orbits.iter().position(|&o| Some(o) == v.planet);
        let orbit = orbits[step(now, orbits.len(), back)?];
        let order = v.answer(state, player, &self.names, queued, orbit);
        v.planet = Some(orbit);
        v.rename = None;
        order.flatten()
    }

    /// A department's button: its screen opens, or closes when it is open.
    fn press_department(&mut self, target: &str, state: &GameState) {
        if self.tabs_wait() {
            return;
        }
        let same = self.open.as_deref() == Some(target);
        self.open = (!same).then(|| target.to_owned());
        self.encyclopedia = None;
        self.victory_opens();
        // The tab's panel opens or closes with its sound.
        self.sounds.push(if same {
            moo3_client::screen::PANEL_CLOSES
        } else {
            moo3_client::screen::PANEL_OPENS
        });
        self.fo_matrix.open();
        if self.fo_diplomacy && self.foreign_office_open() {
            self.open_diplomacy();
        }
        // The empire screen opens on its first policy,
        // colonization, as the original's does.
        self.policy = None;
        self.government_pick = None;
        if !same && target == "MainUI_TechPanel_Frame" {
            self.tech_tab_opens(state);
        }
        // The shipyards' design panel opens on NEW DESIGN,
        // started again from the empire's last design
        // (`0x90b084` set, `0x517320`).
        if !same && target == main_screen::SHIPYARDS_FRAME {
            self.design_current = false;
            self.designs_bar = Bar::default();
            self.parts_bar = Bar::default();
            self.new_design = main_screen::NewDesign::default();
            self.current_name = None;
            self.current_picks.design = 0;
            self.current_picks.part = 0;
        }
    }

    /// Opens the panel to save the game or to load one.
    fn open_saves(
        &mut self,
        mode: moo3_client::saves::Mode,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        use moo3_client::saves::{dir, Mode, Panel};
        self.cover();
        self.saves = Some(match mode {
            Mode::Save => {
                // The player's race, as the original names a new empire
                // after it.
                let race = player
                    .and_then(|p| state.empire(p))
                    .and_then(|e| self.races.get(usize::from(e.race)))
                    .cloned()
                    .unwrap_or_else(|| "Empire".into());
                let name = main_screen::save_name(&race, main_screen::shown_turn(state));
                Panel::open(mode, dir(), &name)
            }
            Mode::Load => Panel::open(mode, dir(), "").with_originals(self.originals.clone()),
        });
    }

    /// Whether a screen covers the galaxy map (`0x95846c`). The star system
    /// screen does not count: it is the map, zoomed in.
    fn covered(&self) -> bool {
        self.open.is_some() || self.encyclopedia.is_some() || self.assembling()
    }

    /// Whether the game is what the player is in (`0x4d0020`), and not a
    /// screen before it or after, a battle phase or a turn being played,
    /// which know none of the hot keys.
    fn takes_keys(&self) -> bool {
        self.main
            && !self.net_lost
            && (self.front.is_none() || self.picks_in_game)
            && self.setup.is_none()
            && !self.waiting
            && !self.in_phase()
            && self.ground.is_none()
    }

    /// Whether something lies over the map and the screens: a question, a
    /// panel, a battle phase, a turn being played.
    fn keys_wait(&self) -> bool {
        !self.takes_keys()
            || self.task_force.as_ref().is_some_and(|f| f.asks())
            || self.design_asks().is_some()
            || self.depth() > 0
    }

    /// Whether a text box has the keys with a panel up: SAVE GAME's, or one
    /// of the screens under it.
    fn text_held(&self) -> bool {
        use moo3_client::saves::Mode;
        let mut all = self.under.iter().map(Under::panel).chain(self.top());
        all.any(|p| matches!(p, Over::Saves(p) if p.mode == Mode::Save)) || self.box_typing()
    }

    /// The chat panel says that the player of the empire `id` is gone, as
    /// the original's does (`0x4c6ac0`), once.
    fn player_left(&mut self, state: &GameState, id: EmpireId) {
        self.players_back.remove(&id);
        if self.left_said.insert(id) {
            let name = empire_name(state, id);
            let (key, plain) = main_screen::PLAYER_LEFT;
            let words = self.names.strings.get(key).unwrap_or(plain).trim();
            self.chat.note(&format!("{name} {words}"));
            self.chat_line();
        }
    }

    /// It says too that they are back, once; not of this machine's own
    /// player, whom the turn after a rejoin gives their empire.
    fn player_back(&mut self, state: &GameState, id: EmpireId, me: Option<EmpireId>) {
        self.left_said.remove(&id);
        if self.players_back.insert(id) && Some(id) != me {
            let name = empire_name(state, id);
            self.chat.note(&format!("{name} has rejoined the game."));
            self.chat_line();
        }
    }

    /// A line has come: with the chat panel shut its tab blinks, a second at
    /// rest and a second lit, until the panel is opened (`0x4516b0`,
    /// `0x734c60`). The original's panel never opens by itself.
    fn chat_line(&mut self) {
        if !self.chat.open && self.chat_blink.is_none() {
            self.chat_blink = Some(std::time::Instant::now());
        }
    }

    /// The chat panel's tab or its key: the panel opens or shuts, and the tab
    /// blinks no more (`0x44f0c0`).
    fn press_chat(&mut self) {
        self.chat.open = !self.chat.open;
        self.chat_blink = None;
        self.close_list();
    }

    /// Where the chat panel's tab is, when it is on show: under the open panel,
    /// or under the top bar. While the other players are waited for the panel
    /// is always up, and the tab does nothing.
    fn chat_tab_at(&self) -> Option<[f32; 2]> {
        // A battle phase covers it.
        if self.phase_shown() || self.waiting && !self.playing {
            None
        } else if self.chat.open {
            Some([0.0, 0.0])
        } else {
            self.networked.then_some(moo3_client::chat::SHUT)
        }
    }

    /// Where the chat panel is, when it is up: always while the other
    /// players are waited for, as that screen has it.
    fn chat_at(&self) -> Option<[f32; 2]> {
        if self.waiting && !self.playing && !self.shared {
            Some(main_screen::WAIT_CHAT)
        } else {
            let open = self.chat.open && !self.phase_shown();
            open.then_some([0.0, 0.0])
        }
    }

    /// The `m` key: the notes of the screen that asked last, once more.
    fn notes_again(&mut self) {
        if self.notes.again(self.notes_last).is_some() {
            self.notes_bar = Bar::default();
            self.note_at = self.depth();
        }
    }

    /// The Master's note's button: the next page, or the box closes.
    fn notes_next(&mut self) {
        use moo3_sim::masters_notes::Button;
        self.notes_bar = Bar::default();
        if self.notes.button() == Some(Button::Next) {
            self.notes.press_next();
        } else if self.notes.close(self.notes_turn).is_none() && self.sitrep_waits {
            // No note left: the sitrep that waited opens
            // (`0x4ee890` presses the sitrep button).
            self.sitrep_waits = false;
            self.encyclopedia = None;
            self.open = Some(main_screen::SITREP.to_owned());
        }
    }

    /// The open screen's next tab, or the one before.
    fn step_tab(&mut self, back: bool, state: &GameState, player: Option<EmpireId>) {
        use moo3_client::hotkeys::step;
        let turn = |now: usize, len: usize| step(Some(now), len, back).unwrap_or(0);
        let target = self.open.clone().unwrap_or_default();
        match target.as_str() {
            "MainUI_TechPanel_Frame" => self.tech_matrix = !self.tech_matrix,
            "MainUI_FinancePanel_Frame" => {
                self.finance_tab = turn(self.finance_tab, main_screen::FINANCE_TABS.len());
            }
            "MainUI_EmpirePanel_Frame" => {
                self.empire_tab = turn(self.empire_tab, moo3_client::dev_plans::TABS.len());
            }
            "MainUI_LeadersPanel_Frame" => {
                self.personnel.espionage = !self.personnel.espionage;
                self.personnel.checked = self.personnel.espionage;
            }
            "MainUI_ForeignOfficePanel_Frame" => {
                // Diplomacy, the senate when it is open, the matrix.
                let me = main_screen::shown_empire(state, player);
                let senate = me.is_some_and(|me| main_screen::senate_tab_open(state, me));
                let tabs = [(true, false), (false, true), (false, false)];
                let tabs: Vec<_> = tabs.into_iter().filter(|t| senate || !t.1).collect();
                let now = (self.fo_diplomacy, self.fo_senate);
                let now = tabs.iter().position(|&t| t == now).unwrap_or(0);
                (self.fo_diplomacy, self.fo_senate) = tabs[turn(now, tabs.len())];
            }
            main_screen::PLANETS_FRAME => self.planets_location = !self.planets_location,
            main_screen::SHIPYARDS_FRAME if self.ship_fleets => self.leave_fleets(state, player),
            main_screen::SHIPYARDS_FRAME => self.ship_fleets = true,
            "MainUI_VictoryPanel_Frame" => {
                self.show_victory_tab(turn(self.victory_tab, main_screen::VICTORY_TABS.len() + 1));
            }
            _ => {}
        }
    }

    /// Opens the Galactic Encyclopedia in place of the department that is
    /// open, or closes it when it is open (`0x44e180`).
    fn open_encyclopedia(&mut self) {
        if self.encyclopedia.take().is_some() {
            self.sounds.push(moo3_client::screen::PANEL_CLOSES);
            return;
        }
        if self.book.is_none() {
            self.book = self
                .strings
                .as_ref()
                .map(moo3_client::encyclopedia::Book::from_strings);
        }
        self.open = None;
        // It opens on the table of contents and the last topic read
        // (`0x4b7fa0`, game state `+0x30`), or its welcome before any.
        self.encyclopedia = Some(moo3_client::encyclopedia::Window::open(
            self.encyclopedia_topic,
        ));
        self.sounds.push(moo3_client::screen::PANEL_OPENS);
    }

    /// A click in the Galactic Encyclopedia: its radio buttons switch the
    /// list, a row opens its topic, the scroll bars move the list and the
    /// text, a See Also link opens its topic, the keyword box takes the
    /// keys, FIND IT searches, and CLOSE closes it.
    fn encyclopedia_click(&mut self, q: [f32; 2]) {
        use moo3_client::encyclopedia as ency;
        let (Some(w), Some(book), Some(layout)) = (
            self.encyclopedia.as_mut(),
            self.book.as_ref(),
            self.all.get(&ency::LAYOUT.to_ascii_lowercase()),
        ) else {
            self.encyclopedia = None;
            return;
        };
        let view = w.view(book);
        let parts = moo3_client::screen::areas(layout, ency::AT, &view);
        let find = |name: &str| parts.iter().find(|a| a.name == name && a.contains(q));
        if find(ency::CLOSE).is_some() {
            self.encyclopedia = None;
            self.sounds.push(moo3_client::screen::PANEL_CLOSES);
            return;
        }
        w.typing = find(ency::FIND_BOX).is_some();
        if w.typing {
            return;
        }
        if find(ency::FIND).is_some() {
            w.find(book);
            return;
        }
        if find(ency::CONTENTS_BUTTON).is_some() {
            w.list(ency::Listed::Contents, book);
            return;
        }
        if find(ency::INDEX_BUTTON).is_some() {
            w.list(ency::Listed::Index, book);
            return;
        }
        if let Some(a) = find(ency::LIST) {
            let inside = [
                a.at[0] + ency::LIST_INSIDE[0],
                a.at[1] + ency::LIST_INSIDE[1],
            ];
            if q[0] >= inside[0] + ency::LIST_WIDTH {
                w.press_bar(q[1] - a.at[1], book);
            } else {
                w.list_click(book, inside, q);
            }
            return;
        }
        if let Some(a) = find(ency::BODY_BOX) {
            if q[0] >= a.at[0] + a.size[0] - 16.0 {
                let y = q[1] - a.at[1];
                w.text_bar = moo3_client::screen::bar_pressed(y, ency::BODY, w.text_bar);
            }
            return;
        }
        let links = self.encyclopedia_links.borrow();
        if let Some(&(_, i)) = links.iter().find(|(a, _)| a.contains(q)) {
            w.pick(i);
        }
    }

    /// The Galactic Encyclopedia drawn, while it is open.
    fn encyclopedia_pieces(&self, painter: &mut InstallPainter<'_>) -> Vec<Placed> {
        use moo3_client::encyclopedia as ency;
        let (Some(w), Some(book), Some(layout)) = (
            self.encyclopedia.as_ref(),
            self.book.as_ref(),
            self.all.get(&ency::LAYOUT.to_ascii_lowercase()),
        ) else {
            return Vec::new();
        };
        let view = w.view(book);
        moo3_client::screen::links_shown();
        // The original's dims what it covers, as GROUND FORCES does.
        let mut out = vec![dimmed()];
        out.extend(lay_out(layout, ency::AT, &view, painter));
        let also = w.picked.and_then(|i| book.topics.get(i));
        let also = also.map_or(&[][..], |t| &t.also);
        let links = moo3_client::screen::links_shown().into_iter();
        *self.encyclopedia_links.borrow_mut() = links.zip(also.iter().copied()).collect();
        let list = moo3_client::screen::areas(layout, ency::AT, &view)
            .into_iter()
            .find(|a| a.name == ency::LIST);
        if let Some(a) = list {
            let inside = [
                a.at[0] + ency::LIST_INSIDE[0],
                a.at[1] + ency::LIST_INSIDE[1],
            ];
            out.extend(w.rows_drawn(book, inside, painter));
        }
        out
    }

    /// A click on the ground battle window: READY gives its orders.
    fn ground_click(&mut self, q: [f32; 2], right: bool, state: &GameState) {
        use moo3_client::ground_window::{
            group_at, FIGURES, LAYOUT, OVERVIEW_AT, OVERVIEW_LIST, PLAN, REPORT_BOX, UNIT_LIST,
        };
        let (Some(window), Some(l)) = (
            self.ground.as_mut(),
            self.all.get(&LAYOUT.to_ascii_lowercase()),
        ) else {
            self.ground = None;
            return self.invasion.close();
        };
        let parts = moo3_client::screen::areas(l, [0.0, 0.0], &View::default());
        // The lists: the picked unit's figures, the open tab's units, and
        // what tells of the battle.
        let panel = self.all.get(&window.panel().to_ascii_lowercase());
        let panel = panel
            .map(|l| moo3_client::screen::areas(l, OVERVIEW_AT, &View::default()))
            .unwrap_or_default();
        let mut lists = parts.iter().chain(&panel);
        let list = lists.find(|a| {
            let lists = [FIGURES, UNIT_LIST, OVERVIEW_LIST, REPORT_BOX];
            lists.contains(&a.name.as_str()) && a.contains(q)
        });
        if let Some(a) = list {
            let p = [q[0] - a.at[0], q[1] - a.at[1]];
            window.list_click(&a.name, p, a.size);
            return;
        }
        let Some(hit) = moo3_client::screen::hit(&parts, q) else {
            return;
        };
        if window.closes(&hit.name) {
            self.ground = None;
            return self.invasion.close();
        }
        if hit.name == PLAN {
            if !right && window.plan_list(state, &self.names.strings).is_some() {
                self.open_list(ListBox::BattlePlan, hit);
            }
            return;
        }
        let at = (group_at(&parts, q), hit.name.as_str());
        if let Some(orders) = window.click(at) {
            if let Some((_, globe)) = &mut self.siege {
                globe.hit(moo3_client::siege_globe::BATTLE);
            }
            let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
            self.siege_cues
                .push(window.noise(now.subsec_millis() as usize));
            self.mission_out.extend(orders);
            if self.shared {
                window.wait();
            }
            let battle = self.invasion.target().map(moo3_net::Landing::of);
            self.commit_ground(battle);
        }
    }

    /// The button beside a planet's build list (at `origin`) that opens the
    /// ground force screen.
    fn formation_button(&self, origin: [f32; 2]) -> Option<moo3_client::screen::Area> {
        use moo3_client::formation_window as fw;
        let l = self.all.get(&fw::OPEN_LAYOUT.to_ascii_lowercase())?;
        let at = [origin[0] + fw::OPEN_AT[0], origin[1] + fw::OPEN_AT[1]];
        let areas = moo3_client::screen::areas(l, at, &View::default());
        areas.into_iter().find(|a| a.name == fw::OPEN)
    }

    /// Opens the ground force screen for the player.
    fn form_force(
        &mut self,
        state: &GameState,
        viewer: EmpireId,
        queued: &[Command],
        star: usize,
        goes: moo3_client::formation_window::Goes,
    ) {
        use moo3_client::formation_window::{Game, Window};
        let game = Game {
            state,
            viewer,
            queued,
            strings: &self.names.strings,
        };
        self.formation = Some(Window::open(game, star, goes));
    }

    /// A click on the ground force screen: ACCEPT gives its order.
    fn formation_click(
        &mut self,
        q: [f32; 2],
        right: bool,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<Command> {
        use moo3_client::formation_window::{Answer, Game, AT, LAYOUT};
        let (Some(window), Some(viewer), Some(l)) = (
            self.formation.as_mut(),
            player,
            self.all.get(&LAYOUT.to_ascii_lowercase()),
        ) else {
            self.formation = None;
            return None;
        };
        let parts = moo3_client::screen::areas(l, AT, &View::default());
        let game = Game {
            state,
            viewer,
            queued: &[],
            strings: &self.names.strings,
        };
        let star = window.star;
        let answer = window.click(game, &parts, q, self.double, right);
        if answer == Answer::Stay {
            return None;
        }
        self.formation = None;
        match answer {
            Answer::Order(order) => Some(order),
            Answer::Board(army) => {
                self.open_task_force(state, viewer, star, Some(army));
                None
            }
            Answer::Stay | Answer::Close => None,
        }
    }

    /// Whether something over the galaxy map takes a press at `p` in the
    /// window: the bars at the top and the bottom, the fleet panel, the chat,
    /// or a button of the selected star's panel, whose other parts let it
    /// through.
    fn on_panel(&self, p: [f32; 2]) -> bool {
        let q = [0, 1].map(|i| (p[i] - self.fit.1[i]) / self.fit.0);
        let (top, foot) = main_screen::MAP_ROWS;
        let on = |key: &str, at: Option<[f32; 2]>, boxes: &[&str]| {
            let layout = self.all.get(&key.to_ascii_lowercase());
            layout.zip(at).is_some_and(|(l, at)| {
                let parts = moo3_client::screen::areas(l, at, &View::default());
                let mut parts = parts.iter().filter(|a| a.contains(q));
                parts.any(|a| boxes.contains(&a.name.as_str()))
            })
        };
        let on_chat = |name: &str, at: Option<[f32; 2]>| {
            self.layout.as_ref().zip(at).is_some_and(|(l, at)| {
                let parts = moo3_client::screen::areas(l, at, &View::default());
                parts.iter().any(|a| a.name == name && a.contains(q))
            })
        };
        let fleet = self.fleet_panel.as_ref().and_then(|_| {
            let layout = self.all.get(&FLEET_PANEL.to_ascii_lowercase())?;
            let root = layout.roots().next().and_then(|r| r.position());
            let root = root.unwrap_or_default();
            Some([0, 1].map(|i| FLEET_PANEL_AT[i] - root[i]))
        });
        !(top..foot).contains(&q[1])
            || on(FLEET_PANEL, fleet, &["TFrcComR"])
            || on(
                main_screen::SYSTEM_PANEL,
                self.panel_at.get(),
                &main_screen::PANEL_BUTTONS,
            )
            || on_chat(moo3_client::chat::PANEL, self.chat_at())
            || on_chat(moo3_client::chat::TAB, self.chat_tab_at())
    }

    /// A click on the selected star's panel (`SectorLevel_SystemInfo`),
    /// where one shows: its buttons, which do nothing while they are grey.
    /// Elsewhere on it the click is the map's.
    fn star_panel_click(
        &mut self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(bool, Option<Command>)> {
        use moo3_client::formation_window::Goes;
        let (Some(star), None, None, Some(me)) =
            (self.selected, &self.open, &self.system_view, player)
        else {
            return None;
        };
        // The bars at the top and the bottom cut the panel off.
        let [lo, hi] = main_screen::MAP_BOX;
        if q[1] < lo[1] || q[1] >= hi[1] {
            return None;
        }
        let star = star.0 as usize;
        // No panel, nothing on it to click (`0x56edc0`).
        if !main_screen::panel_opens(state, star, player) {
            return None;
        }
        let key = main_screen::SYSTEM_PANEL.to_ascii_lowercase();
        let panel = self.all.get(&key)?;
        let origin = self.panel_at.get()?;
        let parts = moo3_client::screen::areas(panel, origin, &View::default());
        let on = |name: &str| parts.iter().any(|a| a.name == name && a.contains(q));
        let (deploy, transport) = (on(main_screen::DEPLOY), on(main_screen::GROUND_TRANSPORT));
        if (deploy || transport) && main_screen::gathers(state, star, me) {
            moo3_client::screen::hit(&parts, q);
            if deploy {
                self.open_task_force(state, me, star, None);
            } else {
                self.form_force(state, me, queued, star, Goes::Transport);
            }
            return Some((true, None));
        }
        (deploy || transport).then_some((true, None))
    }

    /// Opens the SHIP TASK FORCE screen for the player, for an army to
    /// carry or none.
    fn open_task_force(
        &mut self,
        state: &GameState,
        viewer: EmpireId,
        star: usize,
        army: Option<moo3_sim::command::Army>,
    ) {
        use moo3_client::{formation_window::Game, task_force_window::Window};
        let game = Game {
            state,
            viewer,
            queued: &[],
            strings: &self.names.strings,
        };
        self.task_force = Some(Window::open(game, star, army, self.task_force_last));
    }

    /// A click on the SHIP TASK FORCE screen, or a key while its name is
    /// typed: ACCEPT gives its order.
    fn task_force_act(
        &mut self,
        act: TaskForceAct,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<Command> {
        use moo3_client::formation_window::{Game, Goes};
        use moo3_client::task_force_window::{Answer, Held, AT, LAYOUT};
        let (Some(window), Some(viewer), Some(l)) = (
            self.task_force.as_mut(),
            player,
            self.all.get(&LAYOUT.to_ascii_lowercase()),
        ) else {
            self.task_force = None;
            return None;
        };
        let game = Game {
            state,
            viewer,
            queued: &[],
            strings: &self.names.strings,
        };
        let held = Held {
            shift: self.keys.shift_key(),
        };
        let answer = match act {
            TaskForceAct::Click(q, right) => {
                let parts = moo3_client::screen::areas(l, AT, &View::default());
                window.click(game, &parts, q, self.double, right, held)
            }
            TaskForceAct::Key(key) => window.key(game, key.as_ref(), held),
            TaskForceAct::Drop(q) => {
                let parts = moo3_client::screen::areas(l, AT, &View::default());
                window.drop_at(game, &parts, q);
                Answer::Stay
            }
        };
        if let Some(last) = window.remembered() {
            self.task_force_last = last;
        }
        if let (true, Some(assets)) = (window.posed(), &mut self.assets) {
            assets.model_time = 0.0;
        }
        if answer == Answer::Stay {
            return None;
        }
        let window = self.task_force.take()?;
        match answer {
            Answer::Order(order) => Some(order),
            Answer::Again(order) => {
                // The next one starts without the ships this one takes.
                let queued = std::slice::from_ref(&order);
                if window.for_army() {
                    self.form_force(state, viewer, queued, window.star, Goes::Transport);
                } else {
                    let game = Game { queued, ..game };
                    self.task_force = Some(window.again(game));
                }
                Some(order)
            }
            Answer::Stay | Answer::Close => None,
        }
    }

    /// The pointer at `p` (in the window) with the left button held: on the
    /// SHIP TASK FORCE screen it drags a ship of the rings.
    fn ship_drag(&mut self, p: [f32; 2]) -> bool {
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let window = self.task_force.as_mut();
        window.is_some_and(|w| w.drag_to(q))
    }

    /// The left button let go at `p`: a ship dragged there drops.
    fn ship_drop(&mut self, p: [f32; 2], state: &GameState, player: Option<EmpireId>) -> bool {
        if !self.ship_drag(p) {
            return false;
        }
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        self.task_force_act(TaskForceAct::Drop(q), state, player);
        true
    }

    /// The pointer at `p` (in the window) with the left button held: on the
    /// planet screen it drags a spending bar or an entry of a build queue.
    fn planet_drag(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let mut planet = self.planet.clone();
        let game = self.planet_game(state, player, queued);
        let used = game.is_some_and(|g| planet.drag(&g, q));
        self.planet = planet;
        used
    }

    /// The left button let go at `p` (in the window): whether the planet
    /// screen had something dragged, and the order that gives.
    fn planet_drop(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> (bool, Option<Command>) {
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let mut planet = self.planet.clone();
        let game = self.planet_game(state, player, queued);
        let done = game.and_then(|g| planet.drop(&g, q));
        self.planet = planet;
        let used = done.is_some();
        let order = done.and_then(|d| self.planet_done(d, state, player));
        (used, order)
    }

    /// A funding slider's bar or arrow held down moves its thumb again,
    /// with the pointer at `p` (in the window).
    fn planet_again(
        &mut self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Command> {
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let mut planet = self.planet.clone();
        let done = planet.again(&self.planet_game(state, player, queued)?, q);
        self.planet = planet;
        self.planet_done(done, state, player)
    }

    /// The SHIP TASK FORCE screen, in layout coordinates.
    fn task_force_pictures(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        use moo3_client::formation_window::Game;
        use moo3_client::task_force_window::{AT, LAYOUT};
        let (Some(window), Some(viewer), Some(l)) = (
            &self.task_force,
            player,
            self.all.get(&LAYOUT.to_ascii_lowercase()),
        ) else {
            return Vec::new();
        };
        let game = Game {
            state,
            viewer,
            queued: &[],
            strings: &self.names.strings,
        };
        let parts = moo3_client::screen::areas(l, AT, &View::default());
        let pieces = window.pieces(game, &parts);
        let mut out = self.window_pictures(l, AT, &window.content(game), pieces, painter);
        if let Some(menu) = window.menu(game, &parts) {
            out.extend(menu.pictures(painter));
        }
        if let Some(error) = &window.error {
            let ok = self.names.strings.get("CMNOK").unwrap_or("OK").trim();
            out.extend(moo3_client::question::message(error, ok, painter));
        }
        out
    }

    /// A screen that covers the others: its layout at `at`, and the pieces
    /// that go on it.
    fn window_pictures(
        &self,
        l: &moo3_data::layout::Layout,
        at: [f32; 2],
        content: &main_screen::ScreenContent,
        pieces: Vec<moo3_client::formation_window::Piece>,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        // The game's screen shows through, dimmed but for the bars at the
        // top and the bottom.
        let mut out = vec![dimmed()];
        out.extend(content_pictures(l, at, content, painter));
        for piece in pieces {
            let Some(l) = self.layout_named(piece.layout) else {
                continue;
            };
            let [top, foot] = piece.cut.unwrap_or([f32::MIN, f32::MAX]);
            let cut = |p| moo3_client::image::clipped(p, [f32::MIN, top], [f32::MAX, foot]);
            let mut drawn = Vec::new();
            if let Some(size) = piece.lit {
                let lit = moo3_client::screen::Painter::picture(
                    painter,
                    moo3_client::formation_window::LIT,
                );
                drawn.extend(lit.map(|image| Placed {
                    image,
                    at: piece.at,
                    size,
                }));
            }
            let root = l.roots().next().and_then(|r| r.position());
            let root = root.unwrap_or_default();
            let at = [piece.at[0] - root[0], piece.at[1] - root[1]];
            drawn.extend(lay_out(l, at, &piece.view, painter));
            out.extend(drawn.into_iter().filter_map(cut));
        }
        out
    }

    /// The ground force screen, in layout coordinates.
    fn formation_pictures(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        use moo3_client::formation_window::{Game, AT, LAYOUT};
        let (Some(window), Some(viewer), Some(l)) = (
            &self.formation,
            player,
            self.all.get(&LAYOUT.to_ascii_lowercase()),
        ) else {
            return Vec::new();
        };
        let game = Game {
            state,
            viewer,
            queued: &[],
            strings: &self.names.strings,
        };
        let parts = moo3_client::screen::areas(l, AT, &View::default());
        let pieces = window.pieces(game, &parts);
        let mut out = self.window_pictures(l, AT, &window.content(game), pieces, painter);
        if let Some(menu) = window.menu(game, &parts) {
            out.extend(menu.pictures(painter));
        }
        out
    }

    /// The wheel over the SHIP TASK FORCE screen, as `by` presses of an arrow.
    fn task_force_wheel(&mut self, q: [f32; 2], by: isize) {
        use moo3_client::task_force_window::{AT, LAYOUT};
        let l = self.all.get(&LAYOUT.to_ascii_lowercase());
        if let (Some(window), Some(l)) = (self.task_force.as_mut(), l) {
            let parts = moo3_client::screen::areas(l, AT, &View::default());
            window.wheel(&parts, q, by);
        }
    }

    /// The wheel over the ground force screen, as `by` presses of an arrow.
    fn formation_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        use moo3_client::formation_window::{Game, AT, LAYOUT};
        let l = self.all.get(&LAYOUT.to_ascii_lowercase());
        if let (Some(window), Some(viewer), Some(l)) = (self.formation.as_mut(), player, l) {
            let parts = moo3_client::screen::areas(l, AT, &View::default());
            let game = Game {
                state,
                viewer,
                queued: &[],
                strings: &self.names.strings,
            };
            window.wheel(game, &parts, q, by);
        }
    }

    /// The ground battle window, in layout coordinates.
    fn ground_pictures(&self, state: &GameState, painter: &mut InstallPainter) -> Vec<Placed> {
        use moo3_client::ground_window as gw;
        let mut out = Vec::new();
        let (Some(window), Some(l)) =
            (&self.ground, self.all.get(&gw::LAYOUT.to_ascii_lowercase()))
        else {
            return out;
        };
        out.push(self.blackout());
        let strings = &self.names.strings;
        let [mut content, tab] = window.content(state, strings);
        let parts = moo3_client::screen::areas(l, [0.0, 0.0], &View::default());
        // What tells of the battle, over the window, and its scroll bar.
        let mut told = Vec::new();
        let list = parts.iter().find(|a| a.name == gw::REPORT_BOX);
        if let Some((list, (rows, bar))) = list.zip(window.information(state, strings)) {
            let mut placed = Vec::new();
            let mut tall = 0.0;
            for mut row in rows {
                let Some(l) = self.all.get(&row.layout.to_ascii_lowercase()) else {
                    continue;
                };
                let high = row.grow(l, painter);
                placed.push((l, tall, high, row));
                tall += high;
            }
            let fit = gw::told_fit(tall, list.size[1]);
            if let Some(thumb) = moo3_client::screen::bar_name(l, gw::REPORT_BOX) {
                content.view.thumbs.insert(thumb, bar.thumb(fit));
            }
            let up = bar.above(fit);
            for (l, y, high, row) in placed {
                if y + high > up && y < up + fit.room {
                    let at = [list.at[0], list.at[1] + y - up];
                    let row = content_pictures(l, at, &row.content, painter);
                    told.extend(cut_to(row, list));
                }
            }
        }
        out.extend(content_pictures(l, [0.0, 0.0], &content, painter));
        out.extend(told);
        let globe = parts.iter().find(|a| a.name == moo3_client::orbital::GLOBE);
        out.extend(globe.and_then(|area| self.siege_globe(area)));
        if let Some(map) = parts.iter().find(|a| a.name == gw::MAP) {
            // Each side's share of the planet in its colour, under the
            // picture, which shows them only along its lines.
            let share = window.attacker_share(state);
            let sides = window.sides().into_iter();
            for (e, (x, wide)) in sides.zip(gw::map_parts(map.size[0], share)) {
                let colour = moo3_client::scene::empire_color(state, e);
                let mut dot = Image::new(1, 1);
                dot.rgba
                    .copy_from_slice(&colour.map(|v| (v * 255.0).round() as u8));
                out.push(Placed {
                    image: dot,
                    at: [map.at[0] + x, map.at[1]],
                    size: [wide, map.size[1]],
                });
            }
            let picture = moo3_client::screen::Painter::picture(painter, gw::MAP_PICTURE);
            out.extend(picture.map(|image| Placed::at(image, map.at)));
        }
        if let Some(panel) = self.all.get(&window.panel().to_ascii_lowercase()) {
            out.extend(content_pictures(panel, gw::OVERVIEW_AT, &tab, painter));
            let areas = moo3_client::screen::areas(panel, gw::OVERVIEW_AT, &View::default());
            let list = areas.iter().find(|a| a.name == gw::OVERVIEW_LIST);
            for (name, [x, y], words) in window.overview(strings) {
                let layout = self.all.get(&name.to_ascii_lowercase());
                if let (Some(list), Some(l)) = (list, layout) {
                    let at = [list.at[0] + x, list.at[1] + y];
                    let line = content_pictures(l, at, &words, painter);
                    out.extend(cut_to(line, list));
                }
            }
        }
        out
    }

    /// The combat results, the GAME MENU's list and the exit question,
    /// over everything else,
    /// in layout coordinates. The list has no backing of its own in the
    /// layout, so it gets a dark one.
    fn menus(
        &self,
        layout: &moo3_data::layout::Layout,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        if self.phase_shown() {
            // A Master's note and the panels lie over a battle phase too,
            // and take its clicks (`0x47f94a`, `0x484e5a`, `0x486b0a`).
            out = if self.scheduling {
                self.schedule_pictures(state, painter)
            } else if self.orbital.up {
                self.orbital_pictures(state, painter)
            } else {
                player.map_or_else(Vec::new, |me| self.invasion_pictures(state, me, painter))
            };
            out.extend(self.over_all(painter));
            return out;
        }
        out.extend(self.encyclopedia_pieces(painter));
        let way = Movers::part(&self.movers.menu);
        if self.menu || way.is_some() {
            let view = View::default();
            let list = moo3_client::screen::areas(layout, [0.0, 0.0], &view)
                .into_iter()
                .find(|a| a.name == main_screen::GAME_MENU_LIST);
            let mut menu = Vec::new();
            if let Some(list) = &list {
                menu.push(dark_backing(list.at, list.size));
            }
            let words = moo3_client::screen::lay_out_rect(
                layout,
                main_screen::GAME_MENU_LIST,
                [0.0, 0.0],
                &view,
                painter,
            );
            menu.extend(words);
            // It comes down out of the bar and goes up into it.
            if let Some((way, list)) = way.zip(list) {
                let up = (way - 1.0) * list.size[1];
                menu = moved_in(menu, (list.at, list.size), [0.0, up]);
            }
            out.extend(menu);
        }
        if self.resolving.is_some() && !self.waiting {
            if let Some(screen) = self.all.get(&main_screen::WAITING.to_ascii_lowercase()) {
                let mut view = View::default();
                let (key, plain) = self.resolving_what;
                let text = self.names.strings.get(key).unwrap_or(plain);
                view.texts
                    .insert(main_screen::WAITING_TEXT.into(), text.trim().to_owned());
                out.extend(lay_out(screen, [0.0, 0.0], &view, painter));
            }
        }
        if self.waiting {
            let (name, view) = if self.playing || self.shared {
                // The original's turn shows the scheduler's panel while
                // the battles are fought (`SCHWAIT0`), and to a player
                // with nothing to do in a phase the others are in.
                let (key, plain) = if self.shared {
                    self.resolving_what
                } else {
                    main_screen::RESOLVING_SPACE
                };
                let text = self.names.strings.get(key).unwrap_or(plain).trim();
                let mut view = View::default();
                view.texts
                    .insert(main_screen::WAITING_TEXT.into(), text.to_owned());
                (main_screen::WAITING, view)
            } else {
                let words = |key: &str| self.names.strings.get(key).map(str::to_owned);
                let mut view = main_screen::wait_players(
                    state,
                    &self.ended,
                    [&self.players_back, &self.left_said],
                    &words,
                );
                // The chat panel is drawn in its place.
                view.hide.push("MpyChatR".into());
                (main_screen::WAIT_PLAYERS, view)
            };
            if let Some(screen) = self.layout_named(name) {
                out.extend(lay_out(screen, [0.0, 0.0], &view, painter));
            }
        }
        // On its way the panel still shows after it is told to shut.
        let way = Movers::part(&self.movers.chat);
        let resting = self.waiting && !self.playing && !self.shared;
        let way = way.filter(|_| !resting && !self.phase_shown());
        let sliding = way.map(|_| [0.0; 2]);
        if let Some(at) = self.chat_at().or(sliding) {
            use moo3_client::chat;
            let before = out.len();
            let (_, others) = chat_people(state, player);
            let content = self.chat.content(&others);
            out.extend(moo3_client::screen::lay_out_rect(
                layout,
                chat::PANEL,
                at,
                &content.view,
                painter,
            ));
            let areas = moo3_client::screen::areas(layout, at, &View::default());
            for t in &content.tables {
                if let Some(area) = areas.iter().find(|a| a.name == t.rect) {
                    out.extend(table(painter, area, t));
                }
            }
            let panel = areas.iter().find(|a| a.name == chat::PANEL);
            if let Some((way, panel)) = way.zip(panel) {
                let up = (1.0 - way) * chat::SHUT[1];
                let pictures = out.split_off(before);
                out.extend(moved_in(pictures, (panel.at, panel.size), [0.0, up]));
            }
        }
        // Shut, only the panel's tab shows.
        let shut = !self.chat.open && way.is_none();
        if let Some(at) = self.chat_tab_at().filter(|_| shut) {
            use moo3_client::chat;
            let mut view = View::default();
            if self.chat_lit {
                view.buttons.insert(chat::TAB.into(), 1);
            }
            let tab = moo3_client::screen::lay_out_rect(layout, chat::TAB, at, &view, painter);
            out.extend(tab);
        }
        out.extend(self.over_all(painter));
        out
    }

    /// What lies over every screen and battle phase: the panels, the
    /// Master's note, and the word that the network game is lost.
    fn over_all(&self, painter: &mut InstallPainter) -> Vec<Placed> {
        let mut out = self.panels(painter);
        if self.net_lost {
            if let Some(panel) = self.layout_named(main_screen::NET_LOST) {
                moo3_client::screen::cover();
                out.push(shaded());
                out.extend(lay_out(panel, [0.0, 0.0], &View::default(), painter));
            }
        }
        out
    }

    /// What the development plans' LOAD and SAVE panels asked for, and the
    /// orders loading gives.
    fn plan_acts(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Vec<Command> {
        use moo3_client::{dev_plans, saves::Act};
        let mut orders = Vec::new();
        if !self.saves.as_ref().is_some_and(|p| p.plans) {
            return orders;
        }
        let me = player.and_then(|p| state.empire(p));
        let now = me.map(|e| dev_plans::shown(&e.plans, queued));
        let now = now.unwrap_or_default();
        for act in std::mem::take(&mut self.save_acts) {
            let problem = match act {
                Act::Close => {
                    self.saves = None;
                    None
                }
                Act::Save(path) => match dev_plans::write(&path, &now) {
                    Ok(()) => {
                        self.saves = None;
                        None
                    }
                    Err(e) => {
                        eprintln!("error: saving {}: {e}", path.display());
                        Some("COULD NOT SAVE")
                    }
                },
                Act::Load(path) => {
                    let file = std::fs::read(&path).ok();
                    match file.and_then(|b| dev_plans::decode(&b)) {
                        Some(file) => {
                            orders.extend(dev_plans::load(state, &now, &file));
                            self.plan_picks.selected.clear();
                            self.saves = None;
                            None
                        }
                        None => Some("COULD NOT LOAD THAT PLAN"),
                    }
                }
                Act::Delete(path) => {
                    if let Err(e) = std::fs::remove_file(&path) {
                        eprintln!("error: deleting {}: {e}", path.display());
                    }
                    if let Some(p) = &mut self.saves {
                        p.refresh();
                    }
                    None
                }
            };
            if let (Some(p), Some(text)) = (&mut self.saves, problem) {
                p.problem = Some(text.to_owned());
            }
        }
        orders
    }

    /// The panels over the game and the Master's note among them, the lowest
    /// first, in layout coordinates.
    fn panels(&self, painter: &mut InstallPainter) -> Vec<Placed> {
        let mut out = Vec::new();
        let lowest = usize::from(self.picks_in_game);
        let mut noted = false;
        let all = self.under.iter().map(Under::panel).chain(self.top());
        for (i, panel) in all.enumerate() {
            if !noted && self.note_at <= lowest + i {
                out.extend(self.notes_box(painter));
                noted = true;
            }
            out.extend(self.panel_pictures(panel, painter));
        }
        if !noted {
            out.extend(self.notes_box(painter));
        }
        out
    }

    /// One of the panels over the game, and the shade it lays on the rest.
    fn panel_pictures(&self, panel: Over, painter: &mut InstallPainter) -> Vec<Placed> {
        let mut out = Vec::new();
        let plain = match panel {
            Over::New => Some(main_screen::QUIT_CURRENT_PANEL),
            Over::Quit => Some(main_screen::EXIT_PANEL),
            Over::List => Some(moo3_client::hotkeys::LAYOUT),
            _ => None,
        };
        if let Some(panel) = plain.and_then(|name| self.layout_named(name)) {
            moo3_client::screen::cover();
            out.push(shaded());
            out.extend(lay_out(panel, [0.0, 0.0], &View::default(), painter));
        }
        if let Over::Saves(saves) = panel {
            use moo3_client::system_screen::race_word;
            // As the strings write it (Klackon), not the race list's capitals.
            let race = |r: u8| {
                let card = self.race_list.card(r);
                let word = card.and_then(|c| race_word(&self.names.strings, c.species, c.race));
                word.or_else(|| self.races.get(usize::from(r)).cloned())
                    .unwrap_or_default()
            };
            if let Some(panel) = self.all.get(&saves.layout().to_ascii_lowercase()) {
                let room = saves_list(panel).map_or(0.0, |a| a.size[1]);
                let view = saves.content(room);
                out.push(shaded());
                moo3_client::screen::cover();
                out.extend(lay_out(panel, [0.0, 0.0], &view, painter));
                let entry = self.all.get(&saves.entry().to_ascii_lowercase());
                if let (Some(entry), Some(a)) = (entry, saves_list(panel)) {
                    out.extend(saves.rows_drawn(entry, (a.at, a.size), &race, painter));
                }
            }
            let ask = saves
                .question()
                .and_then(|q| self.all.get(&q.to_ascii_lowercase()));
            if let Some(ask) = ask {
                // The question about deleting darkens everything once more
                // (`0x449d22`), the one about saving over a save its panel.
                let mut dim = shaded();
                if saves.ask == Some(moo3_client::saves::Ask::Overwrite) {
                    let panel = self.all.get(&saves.layout().to_ascii_lowercase());
                    let parts = panel
                        .map(|p| moo3_client::screen::areas(p, [0.0; 2], &View::default()))
                        .unwrap_or_default();
                    if let Some(whole) = parts.first() {
                        (dim.at, dim.size) = (whole.at, whole.size);
                    }
                }
                out.push(dim);
                moo3_client::screen::cover();
                out.extend(lay_out(ask, [0.0, 0.0], &View::default(), painter));
            }
        }
        if let Over::Options(screen) = panel {
            let l = self
                .all
                .get(&moo3_client::options::LAYOUT.to_ascii_lowercase());
            if let Some(l) = l {
                let content = screen.content();
                moo3_client::screen::cover();
                out.extend(content_pictures(l, [0.0, 0.0], &content, painter));
            }
        }
        if let Over::Alarm(words) = panel {
            use moo3_client::options::{ALARM_LAYOUT, ALARM_TEXT};
            if let Some(l) = self.all.get(&ALARM_LAYOUT.to_ascii_lowercase()) {
                let mut view = View::default();
                view.texts.insert(ALARM_TEXT.into(), words.to_owned());
                out.push(shaded());
                out.extend(lay_out(l, [0.0, 0.0], &view, painter));
            }
        }
        out
    }

    /// The open screen's pictures, in layout coordinates.
    /// The panels each screen's tabs have open (their `SMRTAPTR`
    /// targets), so those tabs draw pressed.
    fn open_tabs(&self) -> Vec<String> {
        let tech = if self.tech_matrix {
            main_screen::TECH_MATRIX
        } else {
            main_screen::TECH_RESEARCH
        };
        let victory = match self.victory_tab {
            0 => main_screen::VICTORY_OVERVIEW,
            k => main_screen::VICTORY_TABS
                .get(k - 1)
                .copied()
                .unwrap_or_default(),
        };
        let foreign = if self.fo_senate {
            "FO_Orion_Senate_panel"
        } else if self.fo_diplomacy {
            "FO_Diplomacy_panel"
        } else {
            "FO_Foreign_Matrix_panel"
        };
        let p = &self.personnel;
        [
            tech,
            main_screen::FINANCE_TABS
                .get(self.finance_tab)
                .map_or("", |t| t.0),
            moo3_client::dev_plans::TABS
                .get(self.empire_tab)
                .map_or("", |t| t.0),
            if self.planets_location {
                "Planets_Location"
            } else {
                "Planets_Info2"
            },
            victory,
            foreign,
            if p.espionage {
                "Leaders_Espionage"
            } else {
                "Leaders_Leaders"
            },
            if p.spy_list {
                "Leaders_Esp_ListSpy"
            } else {
                "Leaders_Esp_Agents"
            },
            if self.ship_fleets {
                "ShipDesign_Forces"
            } else {
                "ShipDesign_Ship"
            },
            if self.design_current {
                main_screen::CURRENT_DESIGNS_TAB
            } else {
                main_screen::NEW_DESIGN_TAB
            },
        ]
        .into_iter()
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
    }

    /// The department frame on its way open or shut, without its screen.
    fn sliding_frame(&self, painter: &mut InstallPainter<'_>) -> Option<Vec<Placed>> {
        let slides = self.slides.as_ref()?;
        let frame = |name: &str| self.all.get(&name.to_ascii_lowercase());
        let origin = main_screen::FRAME_ORIGIN;
        let (name, way) = slides.way()?;
        // The bar's tab that opens it.
        let bar = moo3_client::screen::areas(self.layout.as_ref()?, [0.0; 2], &View::default());
        let tab = bar.iter().find(|a| a.opens.as_deref() == Some(name));
        let tab = tab.map_or(([10.0, 600.0], [80.0, 0.0]), |a| (a.at, a.size));
        let full = ([6.0, 4.0], [788.0, 524.0]);
        let (at, size) = moo3_client::slide::Aperture {
            room: ([0.0; 2], main_screen::FRAME_SIZE),
            tab: ([tab.0[0] - origin[0], tab.0[1] - origin[1]], tab.1),
            panel: full,
            strut: moo3_client::slide::STRUT,
            sideways: false,
        }
        .at(way);
        let root = frame(name)?.roots().next()?.name.text();
        let mut view = View::default();
        view.sizes.insert(root.clone(), size);
        view.shift
            .insert(root, [at[0] - full.0[0], at[1] - full.0[1]]);
        let mut out = Vec::new();
        if let Some(black) = painter.assets.picture_named("c4black_1pb") {
            out.push(Placed {
                image: black,
                at: [at[0] + origin[0], at[1] + origin[1]],
                size,
            });
        }
        out.extend(lay_out(frame(name)?, origin, &view, painter));
        out.extend(self.strut(name, painter));
        Some(out)
    }

    /// The strut that joins a department's frame to its tab.
    fn strut(&self, frame: &str, painter: &mut InstallPainter<'_>) -> Vec<Placed> {
        let origin = main_screen::FRAME_ORIGIN;
        moo3_client::slide::strut(frame)
            .and_then(|name| self.all.get(&name.to_ascii_lowercase()))
            .map(|l| lay_out(l, origin, &View::default(), painter))
            .unwrap_or_default()
    }

    fn open_screen(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        moo3_client::screen::set_open_tabs(self.open_tabs());
        if let Some(slit) = self.sliding_frame(painter) {
            return slit;
        }
        let Some(frame) = self.open.as_ref() else {
            return out;
        };
        // The map stops at the screen's edge, as in the original; the
        // SitRep lies over the map, which shows through its backing.
        // So does the planet screen, but for one opened from the star
        // system view (`0x571c00`): that view's own snapshot stays behind.
        let planet = frame.as_str() == main_screen::PLANET_INFO;
        let over_map =
            frame.as_str() == main_screen::SITREP || (planet && !self.planet.opener.over_system());
        // Under it the original freezes a snapshot of the star display, the
        // bar of empire figures included, at 8 of 32 of its light
        // (`0x44b160`, `tSnapshotUINodeRect`, `0x7770a0`).
        if over_map {
            if let Some(mut black) = painter.assets.picture_named("c4black_1pb") {
                black.fade(1.0 - 8.0 / 32.0);
                out.push(Placed {
                    image: black,
                    at: main_screen::STAR_DISPLAY.0,
                    size: main_screen::STAR_DISPLAY.1,
                });
            }
        }
        if let Some(black) = (!over_map)
            .then(|| painter.assets.picture_named("c4black_1pb"))
            .flatten()
        {
            out.push(Placed {
                image: black,
                at: main_screen::FRAME_ORIGIN,
                size: main_screen::FRAME_SIZE,
            });
        }
        if let Some(l) = self.all.get(&frame.to_ascii_lowercase()) {
            out.extend(lay_out(
                l,
                main_screen::FRAME_ORIGIN,
                &View::default(),
                painter,
            ));
            out.extend(self.strut(frame, painter));
        }
        let Some((screen, origin, content)) = self.open_content(state, player, queued) else {
            return out;
        };
        if let Some(g) = self.planet_game(state, player, queued) {
            out.extend(self.planet_backdrop(&g, painter));
            out.extend(self.planet.pieces(&g, painter));
            return out;
        }
        out.extend(content_pictures(screen, origin, &content, painter));
        if screen.name == "Sitrep_screen" {
            out.extend(self.sitrep_items(screen, origin, painter));
        }
        if screen.name == main_screen::SHIPYARDS && !self.ship_fleets && self.design_current {
            out.extend(self.current_designs_tab(screen, origin, state, player, painter));
        }
        if screen.name == main_screen::SHIPYARDS && !self.ship_fleets {
            out.extend(self.parts_lines(screen, origin, &content, state, player, painter));
            out.extend(self.item_info_lines(screen, origin, state, player, painter));
            if !self.design_current {
                let (names, nd) = (&self.names, &self.new_design);
                let at = (screen, origin);
                out.extend(design_panels::pieces(
                    &self.all, at, state, player, names, nd, painter,
                ));
                out.extend(self.design_over(screen, origin, painter));
            }
        }
        if screen.name == main_screen::PLANETS_SCREEN {
            out.extend(self.planet_lines(screen, origin, state, player, queued, painter));
            if self.planets_location {
                out.extend(self.planets_map(origin, state, player, painter));
            }
        }
        if screen.name == main_screen::TECH_SCREEN && !self.tech_matrix {
            out.extend(self.school_lines(screen, origin, state, player, queued, painter));
            out.extend(self.research_items(screen, origin, state, player, painter));
        }
        if let Some((panel, at, view)) = self.policy_panel(screen, origin, state, player, queued) {
            out.extend(lay_out(panel, at, &view, painter));
            // The chosen category stays on top of the panel's strut.
            if let Some(p) = main_screen::POLICIES.get(self.policy.unwrap_or(0)) {
                out.extend(moo3_client::screen::lay_out_rect(
                    screen,
                    p.0,
                    origin,
                    &content.view,
                    painter,
                ));
            }
        }
        if screen.name == main_screen::BUILD_QUEUE_SCREEN {
            use moo3_client::formation_window as fw;
            if let Some(l) = self.all.get(&fw::OPEN_LAYOUT.to_ascii_lowercase()) {
                let at = [origin[0] + fw::OPEN_AT[0], origin[1] + fw::OPEN_AT[1]];
                let view = View::default();
                out.extend(moo3_client::screen::lay_out_rect(
                    l,
                    fw::OPEN,
                    at,
                    &view,
                    painter,
                ));
            }
        }
        if screen.name == main_screen::FINANCE_TABS[0].1 {
            out.extend(self.budget_pieces(screen, origin, state, player, queued, painter));
        }
        if let Some((panel, at, content)) = self.tech_panel(screen, origin, state, player, queued) {
            out.extend(content_pictures(panel, at, &content, painter));
            out.extend(self.matrix_pieces(panel, at, state, player, painter));
        }
        if let Some((panel, at, mut content)) = self.victory_panel(screen, origin, state, player) {
            let view = content.view.clone();
            let mut rows = Vec::new();
            if self.victory_tab != 1 {
                (content.view, rows) = main_screen::expedition_pieces(panel, at, &view, painter);
            }
            out.extend(content_pictures(panel, at, &content, painter));
            out.extend(rows);
            if self.victory_tab == 1 {
                out.extend(self.history_graph(panel, at, &content.view, state, player, painter));
                out.extend(self.history_rows(panel, at, &content.view, state, player, painter));
            } else {
                out.extend(self.expedition_lines(panel, at, &view, state, player, painter));
            }
        }
        if let Some(((panel, at, content), buttons)) =
            self.fleets_panels(screen, origin, state, player, queued)
        {
            out.extend(content_pictures(panel, at, &content, painter));
            if let Some((panel, at, content)) = buttons {
                out.extend(content_pictures(panel, at, &content, painter));
            }
            // The rows over the rest.
            out.extend(self.fleet_items(panel, at, &content.view, state, player, queued, painter));
        }
        if let Some(game) = self.matrix_game(state, player) {
            let place = (screen, origin);
            out.extend(self.fo_matrix.pieces(&game, &self.all, place, painter));
        }
        if let Some(at) = self.diplomacy_at(screen, origin) {
            let game = moo3_client::diplomacy_screen::Game {
                state,
                names: &self.names,
                player,
                queued,
            };
            let way = Movers::part(&self.movers.trade);
            let x = &self.fo_exchange;
            out.extend(x.pieces(&game, &self.all, at, way.is_none(), painter));
            if let Some(way) = way {
                let pane = self.movers.traded.pane(&game, &self.all, at, painter);
                if let Some((place, pictures)) = pane {
                    let by = (way - 1.0) * place.1[0];
                    out.extend(moved_in(pictures, place, [by, 0.0]));
                }
            }
        }
        if let Some(at) = self.senate_at(screen, origin) {
            let game = moo3_client::senate_screen::Game {
                state,
                strings: &self.names.strings,
                player,
                queued,
            };
            let chamber = format!("pic_senate{:02}", self.senate_picture);
            let bills = &self.fo_bills;
            out.extend(bills.pieces(&game, &self.all, at, chamber, painter));
        }
        if let Some((panel, at, content)) =
            self.senate_ballot(screen, origin, state, player, queued)
        {
            out.extend(content_pictures(panel, at, &content, painter));
        }
        if [personnel::SCREEN, personnel::ESPIONAGE_SCREEN].contains(&screen.name.as_str()) {
            let (office, p) = (self.office(state, player, queued), &self.personnel);
            let place = (screen, origin);
            out.extend(office.pieces(p, &self.all, place, &content.view, painter));
            for (panel, at, content) in self.personnel_panels(screen, origin, state, player, queued)
            {
                if panel.name == personnel::INSERTION {
                    out.extend(self.insertion_strut(at, painter));
                }
                out.extend(content_pictures(panel, at, &content, painter));
                out.extend(office.pieces(p, &self.all, (panel, at), &content.view, painter));
            }
            out.extend(self.sliding_insertion(screen, origin, painter));
        }
        out
    }

    /// The reports that pass the SitRep's filters, in its order.
    fn shown_sitrep(&self) -> Vec<moo3_client::sitrep::Item> {
        self.sitrep
            .iter()
            .filter(|i| moo3_client::sitrep::passes(i, self.sitrep_filters))
            .cloned()
            .collect()
    }

    /// The SitRep's reports, each in its colour's template
    /// (`0x457190`), stacked down the report list and cut at its edges.
    /// The planets screen's lines, each drawn from the original's line
    /// template with its middle and details templates in it, the picked
    /// one highlighted.
    /// The RESEARCH tab's school lines, from their template (`SchlFndR`),
    /// the picked school lit.
    fn school_lines(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(template) =
            moo3_client::screen::child_named(screen, "SchoolsR", main_screen::SCHOOL_LINE)
        else {
            return out;
        };
        let Some(e) = main_screen::shown_empire(state, player).and_then(|id| state.empire(id))
        else {
            return out;
        };
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let Some(list) = areas.iter().find(|a| a.name == "SchoolsR") else {
            return out;
        };
        let shares = self.school_shares(state, e, queued);
        let lines = main_screen::school_lines(state, e, &self.names, &shares, queued);
        let held = self.tech_held.and_then(|h| Some((h.row, h.dragged()?)));
        let order = main_screen::school_order(state);
        for (k, mut v) in lines.into_iter().enumerate() {
            if let Some((_, along)) = held.filter(|h| h.0 == k) {
                main_screen::drag_school_line(&mut v, along);
            }
            if order.get(k) == Some(&self.tech_school) {
                // The picked school's line is white (cthis's screenshot
                // of the original: 255, 251, 255).
                v.pictures
                    .insert(main_screen::SCHOOL_LINE.into(), "c4white_1pb".into());
            }
            let at = [
                list.at[0],
                list.at[1] + k as f32 * main_screen::SCHOOL_LINE_STEP,
            ];
            out.extend(moo3_client::screen::lay_out_node_at(
                screen, template, at, &v, painter,
            ));
        }
        out
    }

    /// How `total` research items fit their box, `tall` high.
    fn research_items_fit(total: usize, tall: f32) -> scroll_bar::Fit {
        scroll_bar::Fit::even(total, main_screen::RESEARCH_ITEM_STEP, tall)
    }

    /// The RESEARCH tab's RESEARCH ITEMS, each laid out from its template.
    fn research_items(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let template =
            moo3_client::screen::child_named(screen, "RItmsLst", main_screen::RESEARCH_ITEM);
        let e = main_screen::shown_empire(state, player).and_then(|id| state.empire(id));
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let list = areas.iter().find(|a| a.name == main_screen::RESEARCH_ITEMS);
        let (Some(template), Some(e), Some(list)) = (template, e, list) else {
            return out;
        };
        let items = main_screen::research_items(state, e, &self.names, self.tech_item);
        let fit = Self::research_items_fit(items.len(), list.size[1]);
        let above = self.tech_items_bar.above(fit);
        let tall = vec![main_screen::RESEARCH_ITEM_STEP; items.len()];
        let end = [0, 1].map(|k| list.at[k] + list.size[k]);
        // The box is not quite three rows high: a row at its edge is cut.
        for (k, down) in scroll_bar::showing(&tall, above, fit.room) {
            let (v, at) = (&items[k], [list.at[0], list.at[1] + down]);
            let row = moo3_client::screen::lay_out_node_at(screen, template, at, v, painter);
            out.extend(
                row.into_iter()
                    .filter_map(|p| moo3_client::image::clipped(p, list.at, end)),
            );
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn planet_lines(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some(spots) = self.planet_spots(state, player) else {
            return out;
        };
        let Some(me) = main_screen::shown_empire(state, player) else {
            return out;
        };
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let Some(list) = areas.iter().find(|a| a.name == main_screen::PLANET_LIST) else {
            return out;
        };
        let template = |name: &str| {
            let l = self.all.get(&name.to_ascii_lowercase())?;
            Some((l, l.roots().next()?))
        };
        let Some((row, row_root)) = template(main_screen::PLANET_LINE) else {
            return out;
        };
        let first = self
            .planet_bar
            .first(main_screen::planet_fit(spots.len(), list));
        // The LOCATION tab's map takes the place of all but their first part.
        let map = self
            .planets_map_box(origin)
            .filter(|_| self.planets_location);
        let shown = spots.iter().skip(first).take(main_screen::PLANET_LINES);
        for (i, &spot) in shown.enumerate() {
            let y = list.at[1] + i as f32 * main_screen::PLANET_LINE_STEP;
            let shows = [self.planet_details, self.planet_view];
            let Some(mut line) = main_screen::planet_line(state, me, &self.names, spot, shows)
            else {
                continue;
            };
            let picked = main_screen::planet_picked_for(state, me, spot, queued);
            main_screen::mark_planet_line(&mut line, picked);
            main_screen::order_planet_line(&mut line, state, &self.names, queued);
            let at = [list.at[0], y];
            let shift = |d: [f32; 2]| [at[0] + d[0], at[1] + d[1]];
            // The picked line's mark lies under what the line shows.
            if self.planet_pick == Some(spot) {
                if let Some((l, r)) = template(main_screen::PLANET_PICKED) {
                    out.extend(moo3_client::screen::lay_out_node_at(
                        l,
                        r,
                        at,
                        &View::default(),
                        painter,
                    ));
                }
            }
            if let Some(g) = self.planet_globe(&line, painter) {
                out.push(Placed {
                    image: g,
                    at: shift(main_screen::PLANET_PICTURE_AT),
                    size: [50.0; 2],
                });
            }
            out.extend(moo3_client::screen::lay_out_node_at(
                row, row_root, at, &line.view, painter,
            ));
            if let Some((l, r)) = template(line.middle) {
                let to = shift(main_screen::PLANET_MIDDLE_AT);
                out.extend(moo3_client::screen::lay_out_node_at(
                    l,
                    r,
                    to,
                    &line.middle_view,
                    painter,
                ));
            }
            if let Some((l, r)) = template(line.details) {
                let to = shift(main_screen::PLANET_DETAILS_AT);
                out.extend(moo3_client::screen::lay_out_node_at(
                    l,
                    r,
                    to,
                    &line.details_view,
                    painter,
                ));
            }
        }
        if let Some((to, _)) = map {
            let (lo, hi) = ([f32::MIN; 2], [to[0], f32::MAX]);
            out = out
                .into_iter()
                .filter_map(|p| moo3_client::image::clipped(p, lo, hi))
                .collect();
        }
        out
    }

    /// Where the LOCATION tab's map goes: `Planets_Location`'s place
    /// (`PlanHold` in `Planets_Screen_Location`) and its black box.
    /// Where the shipyards' CURRENT DESIGNS tab goes (`Dest0006`, in the
    /// design panel) and its layout.
    fn current_designs_at(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
    ) -> Option<(&moo3_data::layout::Layout, [f32; 2])> {
        let tab = self
            .all
            .get(&main_screen::CURRENT_DESIGNS_TAB.to_ascii_lowercase())?;
        let at = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::DESIGN_TABS_AT)?
            .at;
        Some((tab, at))
    }

    /// The box up over NEW DESIGN, if one is.
    fn design_asks(&self) -> Option<main_screen::DesignAsk> {
        self.new_design.asks.filter(|_| self.new_design_open())
    }

    /// Asks DISCARD CHANGES? before `leave` when the new design's parts were
    /// changed. Whether it did.
    fn discard_asked(&mut self, leave: main_screen::DesignLeave) -> bool {
        let ask = self.new_design_open() && self.new_design.changed;
        if ask {
            self.new_design.asks = Some(main_screen::DesignAsk::Discard(leave));
        }
        ask
    }

    /// A click at `q` on the box `ask`, which takes every click.
    fn design_answer(
        &mut self,
        ask: main_screen::DesignAsk,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
    ) {
        use main_screen::{DesignAsk, DesignLeave};
        let leave = match ask {
            DesignAsk::Invalid => {
                if moo3_client::question::closed(q) {
                    self.new_design.asks = None;
                }
                return;
            }
            DesignAsk::Discard(leave) => leave,
        };
        let Some(yes) = moo3_client::question::answer(q) else {
            return;
        };
        self.new_design.asks = None;
        if !yes {
            return;
        }
        self.new_design.changed = false;
        match leave {
            DesignLeave::NewTab => {}
            DesignLeave::CurrentTab => self.open_current_designs(state, player),
            DesignLeave::AutoBuild => {
                main_screen::new_design_click(3, state, player, &mut self.new_design);
            }
            DesignLeave::Close => self.open = None,
        }
    }

    /// Opens CURRENT DESIGNS on its first design, with the line of the parts
    /// that was picked on NEW DESIGN (`0x5182b0`; both tabs share
    /// `0x958e84`).
    fn open_current_designs(&mut self, state: &GameState, player: Option<EmpireId>) {
        self.design_current = true;
        self.designs_bar = Bar::default();
        // The three filters go back to ALL; Hide Obsolete stays.
        self.current_picks = main_screen::CurrentPicks {
            hide_obsolete: self.current_picks.hide_obsolete,
            part: self.new_design.part_pick,
            ..main_screen::CurrentPicks::default()
        };
        self.current_name = None;
        self.light_current(state, player);
    }

    /// CURRENT DESIGNS shows its picked design: its picked part is told in
    /// SELECTED ITEM INFORMATION, if it has one on that line.
    fn light_current(&mut self, state: &GameState, player: Option<EmpireId>) {
        main_screen::light_current(state, player, self.current_picks, &mut self.new_design);
    }

    /// Whether the count arrow held down in WEAPONS has the pointer at `p`
    /// (in the window) on it.
    fn on_held_count(
        &self,
        p: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> bool {
        let (scale, at) = self.fit;
        let q = [0, 1].map(|i| (p[i] - at[i]) / scale);
        let open = self.open_content(state, player, queued);
        open.is_some_and(|(screen, origin, _)| {
            design_panels::on_held(q, &self.all, (screen, origin), &self.new_design)
        })
    }

    /// From FLEETS back to SHIP DESIGN. The design being made was left
    /// there without a question: NEW DESIGN starts again.
    fn leave_fleets(&mut self, state: &GameState, player: Option<EmpireId>) {
        if std::mem::take(&mut self.ship_fleets) && !self.design_current {
            main_screen::seed_new_design(state, player, &mut self.new_design);
        }
    }

    /// CURRENT DESIGNS' NAME box as typed in, while the same design shows.
    fn typed_current_name(&self) -> Option<&main_screen::NameBox> {
        let (picks, name) = self.current_name.as_ref()?;
        let now = main_screen::CurrentPicks {
            part: picks.part,
            ..self.current_picks
        };
        (*picks == now).then_some(name)
    }

    /// A click `x` from the left of the NAME box: it takes the keys, with
    /// the caret at the letter clicked (`0x72f0a0`).
    fn design_name_click(&mut self, x: f32, state: &GameState, player: Option<EmpireId>) {
        if self.design_current {
            if self.typed_current_name().is_none() {
                let picks = self.current_picks;
                let view = main_screen::current_design_view(state, player, &self.names, picks)
                    .map(|v| v.0);
                let words = view.and_then(|mut v| v.texts.remove(main_screen::DESIGN_NAME));
                let name = main_screen::NameBox::of(&words.unwrap_or_default());
                self.current_name = Some((picks, name));
            }
        } else if !self.new_design.started {
            main_screen::seed_new_design(state, player, &mut self.new_design);
        }
        if let Some(panel) = &mut self.new_design.panel {
            panel.typing = false;
        }
        let words = self.design_name().map(|n| n.field.text.clone());
        let at = words.map_or(0, |w| self.name_letter(&w, x));
        if let Some(name) = self.design_name() {
            name.typing = true;
            name.field.cursor = at;
        }
    }

    /// The NAME box of the design panel's open tab.
    fn design_name(&mut self) -> Option<&mut main_screen::NameBox> {
        if self.design_current {
            self.current_name.as_mut().map(|(_, name)| name)
        } else {
            Some(&mut self.new_design.name)
        }
    }

    /// How many letters of `words` lie left of `x` in the NAME box, to the
    /// nearest gap between two.
    fn name_letter(&mut self, words: &str, x: f32) -> usize {
        let letters = words.chars().count();
        let style = self
            .all
            .get(&main_screen::SHIPYARDS.to_ascii_lowercase())
            .and_then(|l| moo3_client::screen::text_style(l, main_screen::DESIGN_NAME_AT));
        let (Some(style), Some(assets)) = (style, self.assets.as_mut()) else {
            return letters;
        };
        let mut painter = InstallPainter {
            assets,
            fonts: &mut self.fonts,
            scale: 1.0,
        };
        moo3_client::screen::letters_before(words, x, &style, &mut painter)
    }

    /// Whether the design panel's NAME box takes the keys.
    fn design_typing(&self) -> bool {
        if self.open.as_deref() != Some(main_screen::SHIPYARDS_FRAME) || self.ship_fleets {
            return false;
        }
        if self.design_current {
            self.typed_current_name().is_some_and(|n| n.typing)
        } else {
            self.new_design.name.typing && self.new_design.asks.is_none()
        }
    }

    /// The game's string `key`, or `plain` without it.
    fn words(&self, key: &str, plain: &str) -> String {
        let words = self.names.strings.get(key).unwrap_or(plain);
        words.trim().to_owned()
    }

    /// The DESIGN CONFIRMED strip over the details (`0x5185f0`), and the box
    /// over the screen.
    fn design_over(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use main_screen::DesignAsk;
        let mut out = Vec::new();
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let details = areas.iter().find(|a| a.name == "DetlRect");
        let strip = self.layout_named(main_screen::CONFIRMED_STRIP);
        if let (true, Some(a), Some(strip)) = (self.new_design.confirmed, details, strip) {
            out.extend(lay_out(strip, a.at, &View::default(), painter));
        }
        let word = |key: &str, plain: &str| self.words(key, plain);
        match self.new_design.asks {
            Some(DesignAsk::Invalid) => {
                let words = word("SDSTXT21", "THIS DESIGN IS INVALID");
                let ok = word("CMNOK", "OK");
                out.extend(moo3_client::question::message(&words, &ok, painter));
            }
            Some(DesignAsk::Discard(_)) => {
                let words = word("SDSTXT20", "DISCARD CHANGES?");
                let (yes, no) = (word("CMNYES", "YES"), word("CMNNO", "NO"));
                out.extend(moo3_client::question::pictures(
                    &words,
                    [&yes, &no],
                    painter,
                ));
            }
            None => {}
        }
        out
    }

    /// Whether the shipyards show NEW DESIGN.
    fn new_design_open(&self) -> bool {
        self.open.as_deref() == Some(main_screen::SHIPYARDS_FRAME)
            && !self.ship_fleets
            && !self.design_current
    }

    /// SELECTED ITEM INFORMATION's lines, how they fit their box, and where
    /// its bar is.
    fn item_info(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> (Vec<(String, String)>, scroll_bar::Fit, Bar) {
        let lines = if self.design_current {
            main_screen::pane_info(&self.names, &self.new_design).unwrap_or_else(|| {
                main_screen::current_design_info(state, player, &self.names, self.current_picks)
            })
        } else {
            main_screen::new_design_info(state, player, &self.names, &self.new_design)
        };
        let room = main_screen::ITEM_INFO_BOX[1];
        let fit = scroll_bar::Fit::even(lines.len(), main_screen::ITEM_INFO_STEP, room);
        let (of, bar) = self.item_info_bar;
        let bar = if of == self.item_info_key() {
            bar
        } else {
            Bar::default()
        };
        (lines, fit, bar)
    }

    /// Which line the item information is of.
    fn item_info_key(&self) -> (bool, usize, usize) {
        if self.design_current {
            (true, self.current_picks.design, self.current_picks.part)
        } else {
            (false, 0, self.new_design.part_pick)
        }
    }

    /// The wheel turned `by` presses of an arrow over the item information.
    fn item_info_wheel(&mut self, state: &GameState, player: Option<EmpireId>, by: isize) {
        let (_, fit, bar) = self.item_info(state, player);
        self.item_info_bar = (self.item_info_key(), bar.step(by, fit));
    }

    /// The item information's scroll bar in `view`.
    fn item_info_thumb(&self, state: &GameState, player: Option<EmpireId>, view: &mut View) {
        let (_, fit, bar) = self.item_info(state, player);
        bar.show_thumb(main_screen::ITEM_INFO_THUMB, fit, view);
        // Flag `0x40` of its thumb: no bar at all with nothing to scroll.
        if fit.fits() {
            let parts = main_screen::ITEM_INFO_BAR_PARTS;
            view.hide.extend(parts.map(str::to_owned));
        }
    }

    /// The item information's lines, each from its template.
    fn item_info_lines(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let line = self
            .all
            .get(&main_screen::ITEM_INFO_LINE.to_ascii_lowercase())
            .and_then(|l| Some((l, l.roots().next()?)));
        let area = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::ITEM_INFO_LIST);
        let (Some((layout, root)), Some(area)) = (line, area) else {
            return out;
        };
        let (lines, fit, bar) = self.item_info(state, player);
        let tall = vec![main_screen::ITEM_INFO_STEP; lines.len()];
        for (i, down) in scroll_bar::showing(&tall, bar.above(fit), fit.room) {
            let (title, detail) = &lines[i];
            let mut view = View::default();
            view.texts.insert("SDItInfo".into(), title.clone());
            view.texts.insert("SDItInfo#2".into(), detail.clone());
            let at = [area.at[0], area.at[1] + down];
            out.extend(moo3_client::screen::lay_out_node_at(
                layout, root, at, &view, painter,
            ));
        }
        let mut cut = area;
        cut.size = main_screen::ITEM_INFO_BOX;
        scroll_bar::within(out, &cut)
    }

    /// The parts box's lines, the picked one lit (`0x516630`): CURRENT
    /// DESIGNS' picked part, or NEW DESIGN's.
    fn parts_lines(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        content: &main_screen::ScreenContent,
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let picked = if self.design_current {
            main_screen::current_design_view(state, player, &self.names, self.current_picks)
                .and_then(|v| v.5)
        } else if self.new_design.started {
            let draft = self.new_design.draft.as_ref();
            draft.map(|_| self.new_design.part_pick)
        } else {
            Some(0)
        };
        let list = design_lists::PARTS;
        let table = content.tables.iter().find(|t| t.rect == list.rect);
        let area = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == list.rect);
        let (Some(t), Some(area), Some(row)) = (table, area, self.layout_named(list.row)) else {
            return Vec::new();
        };
        let words = t.rows.iter().map(|r| r[0].as_str());
        list.drawn(row, &area, words, picked, self.parts_bar, painter)
    }

    /// Turns the wheel `by` presses of an arrow over SHIP DESIGN at `q`. Each list looks
    /// only at whether the pointer is in its box, not at what covers it, and
    /// the first one asked takes the wheel, scrolling or not (`0x706c10`):
    /// SELECTED ITEM INFORMATION, then an open item panel's, then the designs
    /// and the parts (`original-bugs.md`).
    fn design_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) {
        let Some((screen, origin, content)) = self.open_content(state, player, queued) else {
            return;
        };
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let find = |name: &str| areas.iter().find(|a| a.name == name);
        let info = find(main_screen::ITEM_INFO_LIST).is_some_and(|a| {
            let mut a = a.clone();
            a.size = main_screen::ITEM_INFO_BOX;
            a.contains(q)
        });
        if info {
            self.item_info_wheel(state, player, by);
            return;
        }
        if self.new_design_open() {
            let mut nd = self.new_design.clone();
            if design_panels::wheel(q, by, (screen, origin), state, player, &mut nd) {
                self.new_design = nd;
                return;
            }
        }
        let parts = design_lists::PARTS;
        let table = content.tables.iter().find(|t| t.rect == parts.rect);
        if let (Some(t), Some(area)) = (table, find(parts.rect)) {
            if parts.over(area, q) {
                self.parts_bar = self.parts_bar.step(by, parts.fit(t.rows.len()));
                return;
            }
        }
        let designs = design_lists::DESIGNS;
        let list = self
            .design_current
            .then(|| self.current_designs_list(state, player, origin))
            .flatten();
        if let Some((_, t)) = list.filter(|(a, _)| designs.over(a, q)) {
            self.designs_bar = self.designs_bar.step(by, designs.fit(t.rows.len()));
        }
    }

    /// CURRENT DESIGNS' list: its box and its table.
    fn current_designs_list(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        origin: [f32; 2],
    ) -> Option<(moo3_client::screen::Area, main_screen::Table)> {
        let screen = self.all.get(&main_screen::SHIPYARDS.to_ascii_lowercase())?;
        let (tab, at) = self.current_designs_at(screen, origin)?;
        let (.., list, _, _) =
            main_screen::current_design_view(state, player, &self.names, self.current_picks)?;
        let area = moo3_client::screen::areas(tab, at, &View::default())
            .into_iter()
            .find(|a| a.name == main_screen::CURRENT_DESIGN_LIST)?;
        Some((area, list))
    }

    /// The shipyards' CURRENT DESIGNS tab (`Tab10006`) in `Dest0006`:
    /// its boxes, Hide Obsolete, and the list of designs with the picked
    /// one lit, as `CurrentDesignEntry` lines.
    fn current_designs_tab(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let Some((tab, at)) = self.current_designs_at(screen, origin) else {
            return out;
        };
        let Some((.., mut view, words, line, _)) =
            main_screen::current_design_view(state, player, &self.names, self.current_picks)
        else {
            return out;
        };
        let list = design_lists::DESIGNS;
        let fit = list.fit(words.rows.len());
        self.designs_bar.show_thumb(list.thumb, fit, &mut view);
        out.extend(lay_out(tab, at, &view, painter));
        let area = moo3_client::screen::areas(tab, at, &View::default())
            .into_iter()
            .find(|a| a.name == list.rect);
        if let (Some(area), Some(row)) = (area, self.layout_named(list.row)) {
            let words = words.rows.iter().map(|r| r[0].as_str());
            out.extend(list.drawn(row, &area, words, line, self.designs_bar, painter));
        }
        out
    }

    /// The LOCATION map's box and the middle of its galaxy.
    fn planets_map_place(&self, origin: [f32; 2]) -> Option<([[f32; 2]; 2], [f32; 2])> {
        let whole = self
            .all
            .get(&main_screen::PLANETS_LOCATION_SCREEN.to_ascii_lowercase())?;
        let panel = self
            .all
            .get(&main_screen::PLANETS_LOCATION.to_ascii_lowercase())?;
        let hold = moo3_client::screen::areas(whole, origin, &View::default())
            .into_iter()
            .find(|a| a.name == "PlanHold")?;
        let parts = moo3_client::screen::areas(panel, hold.at, &View::default());
        let find = |name: &str| parts.iter().find(|a| a.name == name);
        let map = find(main_screen::PLANETS_MAP)?;
        let middle = find(main_screen::PLANETS_MAP_MIDDLE)?;
        Some(([map.at, map.size], middle.at))
    }

    fn planets_map_box(&self, origin: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
        self.planets_map_place(origin)
            .map(|([at, size], _)| (at, size))
    }

    /// The LOCATION tab (`0x4cc5e9`): the original puts a small galaxy
    /// map (`tUIMapDisplay`, at 0.65 of its size) in `Planets_Location`.
    /// Here each star is drawn with its map picture where it lies in the
    /// galaxy, seen from above, and the picked planet's star has the map's
    /// selection marker.
    fn planets_map(
        &self,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::scene;
        let mut out = Vec::new();
        let whole = self
            .all
            .get(&main_screen::PLANETS_LOCATION_SCREEN.to_ascii_lowercase());
        let panel = self
            .all
            .get(&main_screen::PLANETS_LOCATION.to_ascii_lowercase());
        let (Some(whole), Some(panel)) = (whole, panel) else {
            return out;
        };
        let Some(hold) = moo3_client::screen::areas(whole, origin, &View::default())
            .into_iter()
            .find(|a| a.name == "PlanHold")
        else {
            return out;
        };
        out.extend(lay_out(panel, hold.at, &View::default(), painter));
        let Some(([at, size], centre)) = self.planets_map_place(origin) else {
            return out;
        };
        let points: Vec<_> = state
            .galaxy
            .stars
            .iter()
            .filter_map(|s| Some((s, scene::star_point(state, s.id)?)))
            .collect();
        // The galaxy map at 0.65 of its size (`0x4cc5e9`), its middle at
        // `plsLocRR`: `0x4cd640` only marks the picked planet's star. The map
        // display is made in mode 2, in which its update (`tUIMapDisplay_v12`,
        // `0x567c00`) returns before reading the keys, the wheel, a drag or
        // the star under the mouse: it cannot be panned or zoomed.
        let picked = self.planet_pick.map(|(star, _)| star);
        let fit = main_screen::PLANETS_MAP_ZOOM;
        let star_scale = main_screen::PLANETS_MAP_STAR;
        let k = painter.scale;
        let px = size.map(|v| (v * k).round().max(1.0) as u32);
        let mut canvas = moo3_client::battle_canvas::Canvas::new(px);
        let to_box = |p: [f32; 2]| {
            [
                (centre[0] - at[0] + p[0] * fit) * k,
                (centre[1] - at[1] + p[1] * fit) * k,
            ]
        };
        // The faint dust under everything (`0x566900`): each speck at its
        // picture's own size. The planets map is its own display, with
        // nebulae (and so dust) shown, whatever the main map's `N` key.
        // It stays at the twinkle's first moment here.
        let map = scene::Scene::build_for(state, player);
        let twinkle = (self.settings.lists[4] > 0).then_some(0.0);
        if let Some(pictures) = moo3_client::dust::pictures() {
            for (i, m) in map.dust.iter().enumerate() {
                let Some(pic) = pictures.get(usize::from(m.picture) - 1) else {
                    continue;
                };
                canvas.picture(
                    pic,
                    to_box([m.at[0], m.at[1]]),
                    k,
                    moo3_client::dust::brightness(i, m.at[2], twinkle).min(1.0),
                    false,
                );
            }
        }
        // The lanes and wormholes the player knows, as the galaxy map
        // draws them (the same `tUIMapDisplay`), cut at the box.
        for lane in &map.lanes {
            let [line, sides] = lane.colors(None, 0.0);
            for (width, color) in [(3.0, sides), (1.0, line)] {
                let c = [color[0], color[1], color[2]].map(|v| v * 255.0);
                let [from, to] = [lane.from, lane.to].map(|p| to_box([p[0], p[1]]));
                canvas.line(from, to, c, width * k);
            }
        }
        out.push(Placed {
            image: canvas.image,
            at,
            size,
        });
        let mut marker = None;
        for (star, p) in points {
            let spot = [centre[0] + p[0] * fit, centre[1] + p[1] * fit];
            let spectral = state
                .galaxy
                .systems
                .get(star.id.0 as usize)
                .and_then(|s| s.as_ref())
                .map_or("", |s| s.star.spectral.as_str());
            let name = scene::star_picture(star.kind, spectral);
            if let Some(pic) = self.star_pictures.get(name) {
                let s = [
                    pic.width as f32 * star_scale,
                    pic.height as f32 * star_scale,
                ];
                let star = Placed {
                    image: pic.clone(),
                    at: [spot[0] - s[0] / 2.0, spot[1] - s[1] / 2.0],
                    size: s,
                };
                let hi = [at[0] + size[0], at[1] + size[1]];
                out.extend(moo3_client::image::clipped(star, at, hi));
            }
            if picked == Some(star.id.0 as usize) {
                marker = Some((star.id, spot));
            }
        }
        // The picked planet's star gets the map's selection marker
        // (`0x4cd640` -> `0x56edc0` with its last flag set, so
        // `GalaxyLevel_SystemInfo` and never the sector panel): the
        // target and the star's name in `StarNmeT`, as on the main map,
        // cut at the box.
        if let Some((star, spot)) = marker {
            let (lo, hi) = (at, [at[0] + size[0], at[1] + size[1]]);
            out.extend(
                self.selection_at(state, star, player, painter)
                    .into_iter()
                    .filter_map(|mut p| {
                        p.at = [p.at[0] + spot[0], p.at[1] + spot[1]];
                        moo3_client::image::clipped(p, lo, hi)
                    }),
            );
        }
        out
    }

    /// What the planets screen's boxes have picked for its list.
    fn planet_picks(&self) -> main_screen::PlanetPicks {
        main_screen::PlanetPicks {
            sort: self.planet_sort,
            view: self.planet_view,
            filters: self.planet_filters,
        }
    }

    /// The planets the planets screen lists, in its order, by star and
    /// orbit.
    fn planet_spots(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> Option<Vec<(usize, u8)>> {
        let id = main_screen::shown_empire(state, player)?;
        let (_, _, spots) = main_screen::planets_list(state, id, &self.names, self.planet_picks());
        Some(spots)
    }

    /// A planet's picture for its line, 50 by 50.
    fn planet_globe(
        &self,
        line: &main_screen::PlanetLine,
        painter: &mut InstallPainter<'_>,
    ) -> Option<Image> {
        let (climate, number, look) = line.climate.as_ref()?;
        self.soft_ball(*climate, *number, look.as_deref(), 50.0, painter)
    }

    /// What the planet screen shows under its boxes (`0x493c50`): the
    /// star's lower right quarter in the corner, the system's planets in
    /// a row, a ring for what the planet is worth, and the planet, which
    /// turns slowly in it.
    fn planet_backdrop(
        &self,
        g: &moo3_client::planet_screen::Game,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::planet_screen as ps;
        use moo3_client::screen::Painter;
        let state = g.state;
        let mut out = Vec::new();
        let Some(system) = state.galaxy.systems.get(g.star).and_then(Option::as_ref) else {
            return out;
        };
        // The system view behind it shows its star and planets.
        let over_system = self.planet.opener.over_system();
        let star = state.galaxy.stars.get(g.star).filter(|_| over_system);
        if let Some(star) = star {
            let name = moo3_client::scene::star_picture(star.kind, &system.star.spectral);
            if let Some(p) = self.star_pictures.get(name) {
                let (w, h) = (p.width / 2, p.height / 2);
                out.push(Placed {
                    image: p.crop(w, h, w, h),
                    at: ps::STAR_AT,
                    size: [ps::STAR_SIZE; 2],
                });
            }
        }
        let k = painter.scale;
        let row = if over_system {
            ps::row_spots(g)
        } else {
            Vec::new()
        };
        for s in row {
            let Some(p) = system.planets.iter().find(|p| p.orbit == s.orbit) else {
                continue;
            };
            let map = self.planet_map(p, painter);
            let px = (s.size * k).round().max(3.0) as u32;
            let image = ball(px, map.as_ref());
            let middle = s.at.map(|v| v + s.size / 2.0);
            if let Some(owner) = s.mark {
                if let Some(mark) = painter.picture("pic_planetpossess") {
                    let colour = moo3_client::scene::empire_color(state, owner);
                    out.push(Placed {
                        image: moo3_client::system_screen::in_colour(mark, colour),
                        at: s.at.map(|v| v - 5.0),
                        size: [s.size + 10.0; 2],
                    });
                }
            }
            out.push(Placed {
                image,
                at: s.at,
                size: [s.size; 2],
            });
            if s.current {
                let name = if p.body.size < 8 {
                    "target_sysSML0001"
                } else {
                    "target_sysMED0001"
                };
                if let Some(mark) = painter.picture(name) {
                    let half = [mark.width as f32 / 2.0, mark.height as f32 / 2.0];
                    let at = [middle[0] - half[0], middle[1] - half[1]];
                    out.push(Placed::at(mark, at));
                }
            }
        }
        let layout = self.layout_named(main_screen::PLANET_INFO_SCREEN);
        let Some(area) = layout.and_then(|l| {
            let all = moo3_client::screen::areas(l, ps::ORIGIN, &View::default());
            all.into_iter().find(|a| a.name == "PlntImgR")
        }) else {
            return out;
        };
        let Some(p) = system
            .planets
            .iter()
            .find(|p| p.orbit == g.orbit && !p.body.destroyed)
        else {
            return out;
        };
        let worth = moo3_sim::planet_value::planet_value(state, g.star, p).total();
        if let Some(ring) = painter.picture(&format!("ring_{:02}", worth.min(1000) / 50)) {
            let at = [area.at[0] + 1.0, area.at[1]];
            out.push(Placed::at(ring, at));
        }
        let map = self.planet_map(p, painter);
        let px = (area.size[0].min(area.size[1]) * 0.87 * k).round().max(8.0) as u32;
        let half = px as f32 / 2.0;
        let turned = painter.assets.model_time / 60.0;
        painter.assets.turning = true;
        let mut c = moo3_client::battle_canvas::Canvas::new([px, px]);
        c.globe([half, half], half - 1.0, map.as_ref(), turned);
        see_past(&mut c.image);
        let size = px as f32 / k;
        out.push(Placed {
            image: c.image,
            at: [
                area.at[0] + (area.size[0] - size) / 2.0,
                area.at[1] + (area.size[1] - size) / 2.0,
            ],
            size: [size, size],
        });
        out
    }

    fn sitrep_items(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::sitrep;
        let mut out = Vec::new();
        self.sitrep_links.borrow_mut().clear();
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let Some(list) = areas.iter().find(|a| a.name == "ReprtRct") else {
            return out;
        };
        let heights = self.sitrep_heights();
        let above = self.sitrep_bar.above(scroll_bar::fit(list, &heights));
        let items = self.shown_sitrep();
        for (i, y) in scroll_bar::showing(&heights, above, list.size[1]) {
            let (item, y) = (items[i].clone(), list.at[1] + y);
            let template = sitrep::template(item.severity).to_ascii_lowercase();
            let Some(l) = self.all.get(&template) else {
                continue;
            };
            let Some(root) = l.roots().next() else {
                continue;
            };
            let mut v = View::default();
            v.texts.insert("EvntTxtR".into(), item.marked());
            if !item.icon.is_empty() {
                v.pictures.insert("EvntIcnR".into(), item.icon.clone());
            }
            moo3_client::screen::links_shown();
            out.extend(moo3_client::screen::lay_out_node_at(
                l,
                root,
                [list.at[0], y],
                &v,
                painter,
            ));
            let shown = moo3_client::screen::links_shown().into_iter();
            let leads = item.links.into_iter().map(|l| l.to);
            let live = shown.zip(leads).filter_map(|(a, to)| Some((a, to?)));
            self.sitrep_links.borrow_mut().extend(live);
        }
        scroll_bar::within(out, list)
    }

    /// How far each shown report's top is from the next one's
    /// ([`moo3_client::sitrep::stacked`]).
    fn sitrep_heights(&self) -> Vec<f32> {
        use moo3_client::sitrep;
        let high = |item: &sitrep::Item| {
            let template = sitrep::template(item.severity).to_ascii_lowercase();
            let root = self.all.get(&template).and_then(|l| l.roots().next());
            root.and_then(|r| r.size()).map_or(0.0, |s| s[1])
        };
        sitrep::stacked(self.shown_sitrep().iter().map(high).collect())
    }

    /// Turns the wheel `by` presses of an arrow over the SitRep.
    fn sitrep_wheel(&mut self, by: isize) {
        let Some(screen) = self.all.get("sitrep_screen") else {
            return;
        };
        let areas = moo3_client::screen::areas(screen, [0.0; 2], &View::default());
        if let Some(list) = areas.iter().find(|a| a.name == "ReprtRct") {
            let fit = scroll_bar::fit(list, &self.sitrep_heights());
            self.sitrep_bar = self.sitrep_bar.step(by, fit);
        }
    }

    /// The planets list keeps its place as its order or its planets change,
    /// or goes as far as shows the picked one (`0x4c8760`).
    fn planets_again(&mut self, state: &GameState, player: Option<EmpireId>) {
        let spots = self.planet_spots(state, player).unwrap_or_default();
        let picked = spots.iter().position(|s| Some(*s) == self.planet_pick);
        let fit = scroll_bar::LineFit {
            room: 0.0,
            total: spots.len(),
            shown: main_screen::PLANET_LINES,
        };
        self.planet_bar = self.planet_bar.kept(picked, fit);
    }

    /// Turns the wheel `by` notches over the Planets screen: a line, however
    /// far it was turned.
    fn planets_wheel(&mut self, by: isize, state: &GameState, player: Option<EmpireId>) {
        let screen = main_screen::PLANETS_SCREEN.to_ascii_lowercase();
        let Some(screen) = self.all.get(&screen) else {
            return;
        };
        let areas = moo3_client::screen::areas(screen, [0.0; 2], &View::default());
        let list = areas.iter().find(|a| a.name == main_screen::PLANET_LIST);
        if let Some(list) = list {
            let lines = self.planet_spots(state, player).map_or(0, |s| s.len());
            let fit = main_screen::planet_fit(lines, list);
            self.planet_bar = self.planet_bar.step(by.signum(), fit);
        }
    }

    /// The budget tab's pieces the original adds at run time: three more
    /// slider rows, the policy list and the chosen policy's panel.
    fn budget_pieces(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let mut out = Vec::new();
        let (view, rows) = main_screen::budget_tab(
            self.budget_item,
            &self.budget_sliders,
            state,
            player,
            queued,
            self.strings.as_ref(),
        );
        for (i, row) in rows.iter().enumerate() {
            let at = [
                origin[0],
                origin[1] + main_screen::SLIDER_ROW * (i + 1) as f32,
            ];
            out.extend(moo3_client::screen::lay_out_rect(
                screen,
                main_screen::SPENDING_SLIDER,
                at,
                row,
                painter,
            ));
        }
        let areas = moo3_client::screen::areas(screen, origin, &view);
        let find = |name: &str| areas.iter().find(|a| a.name == name).map(|a| a.at);
        self.budget_at.set(find(main_screen::SPENDING_SLIDER));
        let names = self.strings.as_ref().and_then(|s| s.list("BFPOL"));
        let list = areas.iter().find(|a| a.name == main_screen::POLICY_LIST);
        if let (Some(list), Some(item)) = (list, self.all.get("budget_policy_item")) {
            for i in 0..main_screen::BUDGET_POLICIES.len() {
                let row = [list.at[0], list.at[1] + main_screen::POLICY_ROW * i as f32];
                // The chosen policy's row is lit across the list.
                if i == self.budget_item {
                    let lit = moo3_client::screen::Painter::picture(painter, "c4white_semi");
                    if let Some(image) = lit {
                        let size = [list.size[0], main_screen::POLICY_ROW];
                        out.push(Placed {
                            image,
                            at: row,
                            size,
                        });
                    }
                }
                let mut v = View::default();
                let words = names.and_then(|l| l.get(i)).cloned().unwrap_or_default();
                v.texts.insert("budFPItm/@17,0".into(), words);
                out.extend(lay_out(item, row, &v, painter));
            }
        }
        let panel = main_screen::BUDGET_POLICIES.get(self.budget_item);
        if let (Some(at), Some(panel)) = (
            find(main_screen::POLICY_HOLDER),
            panel.and_then(|p| self.all.get(&p.0.to_ascii_lowercase())),
        ) {
            for v in main_screen::budget_panel_views(self.budget_item, state, player, queued) {
                out.extend(lay_out(panel, at, &v, painter));
            }
        }
        out
    }

    /// A click on the budget tab: a policy in the list (the policy to
    /// show), or a radio button or tax spinner on its panel (the order).
    fn budget_tab_click(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(Option<usize>, Option<Command>)> {
        let areas = moo3_client::screen::areas(screen, origin, &View::default());
        let find = |name: &str| areas.iter().find(|a| a.name == name).map(|a| a.at);
        if let Some(at) = find(main_screen::POLICY_LIST) {
            let row = (q[1] - at[1]) / main_screen::POLICY_ROW;
            let inside = q[0] >= at[0] && q[0] < at[0] + 285.0;
            if inside && row >= 0.0 && row < main_screen::BUDGET_POLICIES.len() as f32 {
                return Some((Some(row as usize), None));
            }
        }
        let at = find(main_screen::POLICY_HOLDER)?;
        let (name, group, _, _) = *main_screen::BUDGET_POLICIES.get(self.budget_item)?;
        let panel = self.all.get(&name.to_ascii_lowercase())?;
        let hit = |p: [f32; 2], size: f32| {
            q[0] >= p[0] && q[0] < p[0] + size && q[1] >= p[1] && q[1] < p[1] + size
        };
        let click = if group.is_empty() {
            // The spinners: down at the left of each row, up at the right.
            main_screen::TAX_ROWS
                .iter()
                .enumerate()
                .find_map(|(row, r)| {
                    let y = at[1] + r.0 + 5.0 + 1.0;
                    let down = [at[0] + 8.0 + 62.0 + 1.0, y];
                    let up = [at[0] + 8.0 + 62.0 + 55.0, y];
                    if hit(down, 15.0) {
                        Some(main_screen::BudgetClick::Tax { row, up: false })
                    } else if hit(up, 15.0) {
                        Some(main_screen::BudgetClick::Tax { row, up: true })
                    } else {
                        None
                    }
                })
        } else {
            let root = panel.nodes.iter().find(|n| n.name.text() == group)?;
            let gp = root.position().unwrap_or_default();
            moo3_client::screen::radio_buttons(panel, root)
                .iter()
                .position(|b| {
                    let p = b.position().unwrap_or_default();
                    let size = b.size().unwrap_or_default();
                    let x = at[0] + gp[0] + p[0];
                    let y = at[1] + gp[1] + p[1];
                    q[0] >= x && q[0] < x + size[0] && q[1] >= y && q[1] < y + size[1]
                })
                .map(main_screen::BudgetClick::Radio)
        }?;
        let order = main_screen::budget_click(self.budget_item, click, state, player, queued);
        Some((None, order))
    }

    /// Opens the star system screen for `star` (a double click on it,
    /// `0x4897b0` case 2).
    fn open_system(
        &mut self,
        state: &GameState,
        star: moo3_core::StarId,
        player: Option<EmpireId>,
    ) {
        use moo3_client::system_screen::SystemView;
        self.selected = Some(star);
        // Its panel is made anew on the way back (`0x56e630`).
        *self.panel_civs.get_mut() = None;
        self.open = None;
        self.system_view = Some(SystemView::open(state, star.0 as usize, player));
        self.sounds.push(moo3_client::screen::PANEL_OPENS);
    }

    /// A layout by name, from the install's.
    fn layout_named(&self, name: &str) -> Option<&moo3_data::layout::Layout> {
        self.all.get(&name.to_ascii_lowercase())
    }

    /// Where the FORCES tab's panel is laid out from.
    fn forces_at(&self) -> [f32; 2] {
        let by = self.system_view.as_ref().map_or([0; 2], |v| v.forces_by);
        panel_drag::moved(moo3_client::system_screen::AREA_AT, by)
    }

    /// Where the forces box (`TFComndP`) of the FORCES tab's panel is.
    fn forces_box(&self) -> Option<[f32; 2]> {
        use moo3_client::system_screen as sys;
        let panel = self.layout_named(sys::TASK_FORCES)?;
        let parts = moo3_client::screen::areas(panel, self.forces_at(), &View::default());
        parts
            .iter()
            .find(|a| a.name == sys::FORCES_BOX)
            .map(|a| a.at)
    }

    /// The forces list's box on the shown forces panel.
    fn forces_list(&self, others: bool) -> Option<moo3_client::screen::Area> {
        use moo3_client::system_screen as sys;
        let name = if others {
            sys::OTHER_FORCES
        } else {
            sys::MY_FORCES
        };
        let panel = self.layout_named(name)?;
        let parts = moo3_client::screen::areas(panel, self.forces_box()?, &View::default());
        parts.into_iter().find(|a| a.name == sys::FORCE_LIST)
    }

    /// The forces list the system screen shows, of `n` entries.
    fn force_rows(
        &self,
        v: &moo3_client::system_screen::SystemView,
        n: usize,
    ) -> Option<moo3_client::system_screen::ForceRows> {
        let list = self.forces_list(v.others)?;
        Some(moo3_client::system_screen::ForceRows {
            at: list.at,
            size: list.size,
            n,
            bar: v.bar,
        })
    }

    /// The mouse wheel on the system screen's forces list: whether `q` is
    /// on it.
    fn forces_wheel(
        &mut self,
        q: [f32; 2],
        by: isize,
        state: &GameState,
        player: Option<EmpireId>,
    ) -> bool {
        let Some(v) = self.system_view.as_ref().filter(|v| v.forces) else {
            return false;
        };
        let on = self.forces_list(v.others).is_some_and(|l| l.contains(q));
        let n = moo3_client::system_screen::forces(state, v.star, player, v.others).len();
        let rows = self.force_rows(v, n);
        let (Some(rows), Some(v), true) = (rows, self.system_view.as_mut(), on) else {
            return false;
        };
        v.bar = v.bar.step(by, rows.fit());
        true
    }

    /// The star system screen's view over the map (plan 7.12), unless a
    /// screen covers it: the star in the map's corner, its planets on
    /// their rings with their names. It goes under the main screen's
    /// frame and bars.
    fn system_backdrop(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::screen::Painter;
        use moo3_client::system_screen as sys;
        let mut out = Vec::new();
        let (Some(v), None) = (&self.system_view, &self.open) else {
            return out;
        };
        // The map goes black behind the system.
        out.push(Placed {
            image: Image {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
                words: 0,
            },
            at: sys::AREA_AT,
            size: sys::AREA_SIZE,
        });
        // The star, larger than on the map.
        if let Some(star) = state.galaxy.stars.get(v.star) {
            let spectral = state
                .galaxy
                .systems
                .get(v.star)
                .and_then(|s| s.as_ref())
                .map_or("", |s| s.star.spectral.as_str());
            let name = moo3_client::scene::star_picture(star.kind, spectral);
            let normal = star.kind == moo3_sim::galaxy::StarKind::Normal;
            let colour = normal.then(|| sys::sun_picture(spectral));
            let moving = self.settings.diplomacy_animations;
            let playing = colour
                .filter(|_| moving)
                .and_then(|n| painter.assets.sun(n));
            let sun = colour.map(|n| painter.picture(n));
            if let Some(p) = playing {
                out.push(Placed::at(p, sys::STAR_AT));
            } else if let Some(p) = sun.flatten() {
                // Its lower right quarter; the rest is off the map.
                let half = [p.width / 2, p.height / 2];
                let quarter = p.crop(half[0], half[1], half[0], half[1]);
                out.push(Placed::at(quarter, sys::STAR_AT));
            } else if let Some(p) = self.star_pictures.get(name) {
                let size = [p.width as f32 * 4.0, p.height as f32 * 4.0];
                out.push(Placed {
                    image: p.clone(),
                    at: [
                        sys::STAR_AT[0] - size[0] / 2.0,
                        sys::STAR_AT[1] - size[1] / 2.0,
                    ],
                    size,
                });
            }
        }
        let mut spots = sys::orbit_spots(state, v.star, player);
        let colour = |s: &sys::OrbitSpot| sys::orbit_colour(state, s);
        // A ring for each planet, in its holder's colour (`0x492190`),
        // cut off at the map's edges.
        for s in &spots {
            if let Some(ring) = painter.picture(&sys::ring_picture(s.ring)) {
                let w = (ring.width as f32).min(sys::AREA_SIZE[0]);
                let h = (ring.height as f32).min(sys::AREA_SIZE[1]);
                let ring = sys::coloured(ring, colour(s));
                let ring = moo3_client::system_screen::cropped(ring, w as u32, h as u32);
                out.push(Placed {
                    image: ring,
                    at: sys::STAR_AT,
                    size: [w, h],
                });
            }
        }
        let style = self.layout_named(main_screen::SELECTION).and_then(|l| {
            let rect = l.nodes.iter().find(|n| n.name.text() == "SystNmeR")?;
            l.hooks(rect).iter().find_map(|h| TextStyle::of(h))
        });
        let k = painter.scale();
        let renamed = sys::star_name(state, v.star, queued);
        for s in &mut spots {
            // A name from the star's goes with its new name.
            let old = state.galaxy.names.get(v.star).map_or("", String::as_str);
            let own = state.galaxy.systems.get(v.star).and_then(|x| x.as_ref());
            let own = own.and_then(|x| x.planets.iter().find(|p| p.orbit == s.orbit));
            if old != renamed && own.is_some_and(|p| p.name.is_empty()) {
                s.name = s.name.replacen(old, &renamed, 1);
            }
        }
        for s in &spots {
            let d = s.diameter;
            let at = [s.centre[0] - d / 2.0, s.centre[1] - d / 2.0];
            let planet = state
                .galaxy
                .systems
                .get(v.star)
                .and_then(|x| x.as_ref())
                .and_then(|x| x.planets.iter().find(|p| p.orbit == s.orbit));
            if let Some(p) = planet {
                let variant = usize::from(p.variant);
                let globe = {
                    let look = p.body.look.as_deref();
                    self.soft_ball(rounded_climate(&p.body), variant, look, d, painter)
                };
                out.extend(globe.map(|image| Placed {
                    image,
                    at,
                    size: [d, d],
                }));
                // (The port keeps no number for a moon's picture.)
                for &(i, c, d) in &s.moons {
                    let Some(moon) = p.moons.get(i) else {
                        continue;
                    };
                    let globe = {
                        let (climate, look) = (rounded_climate(moon), moon.look.as_deref());
                        self.soft_ball(climate, variant + 1 + i, look, d, painter)
                    };
                    out.extend(globe.map(|image| Placed {
                        image,
                        at: [c[0] - d / 2.0, c[1] - d / 2.0],
                        size: [d, d],
                    }));
                }
            }
            // The picked planet's ring, turning.
            if v.planet == Some(s.orbit) {
                let turned = painter.assets.model_time;
                painter.assets.turning = true;
                if let Some(mark) = painter.picture(&sys::target_picture(s.size, turned)) {
                    let half = [mark.width as f32 / 2.0, mark.height as f32 / 2.0];
                    let at = [s.centre[0] - half[0], s.centre[1] - half[1]];
                    out.push(Placed::at(mark, at));
                }
            }
            // Its marks, in a column off its corner.
            let mut corner: Option<[f32; 2]> = None;
            for mark in sys::orbit_marks(state, v.star, s.orbit, player, queued) {
                let image = match mark {
                    sys::OrbitMark::Picture(name) => painter.picture(name),
                    sys::OrbitMark::Flag(e) => {
                        let civ = state.empires.iter().find(|x| x.id == e);
                        civ.and_then(|x| painter.picture(&format!("pflag{:02}_g", x.flag)))
                            .map(|p| sys::in_colour(p, moo3_client::scene::empire_color(state, e)))
                    }
                };
                let Some(image) = image else {
                    continue;
                };
                let w = image.width as f32;
                let [x, y] = corner.unwrap_or([at[0] - w, at[1] - w]);
                corner = Some([x, y + image.height as f32 + 2.0]);
                out.push(Placed::at(image, [x, y]));
            }
            if let Some(style) = &style {
                let mut st = style.clone();
                st.colour = Some(colour(s));
                st.size = 11.0;
                let word = player
                    .and_then(|me| main_screen::planet_word(state, v.star, s.orbit, me, queued));
                let name = word.map(|w| format!("{} ({w})", s.name));
                if let Some(img) = painter.text(name.as_ref().unwrap_or(&s.name), &st) {
                    let size = [img.width as f32 / k, img.height as f32 / k];
                    out.push(Placed {
                        image: img,
                        at: [s.centre[0] - size[0] / 2.0, s.centre[1] + d / 2.0 + 2.0],
                        size,
                    });
                }
            }
        }
        out
    }

    /// A planet or moon of the star system screen and the planets list:
    /// its small map (`name_s`) on a ball `wide` across (`0x48e3b0`).
    fn soft_ball(
        &self,
        climate: [i64; 2],
        variant: usize,
        look: Option<&moo3_sim::system::Look>,
        wide: f32,
        painter: &mut InstallPainter<'_>,
    ) -> Option<Image> {
        use moo3_client::screen::Painter;
        let names = self.skin(climate, variant, look)?;
        let turned = look.map_or(variant, |l| usize::from(l.turned));
        let px = (wide * painter.scale()).round().max(1.0) as u32;
        let key = (names, turned, px);
        if let Some(b) = self.balls.borrow().get(&key) {
            return Some(b.clone());
        }
        let mut small = |name: &str| {
            let short = painter.assets.picture_named(&format!("{name}_s"));
            short.or_else(|| painter.assets.picture_named(name))
        };
        let image = match small(&key.0 .0) {
            Some(map) => {
                let clouds = key.0 .1.as_deref().and_then(small);
                let whole = moo3_client::planet_ball::draw(&map, clouds.as_ref(), turned as u32);
                moo3_client::planet_ball::shrunk(whole, px)
            }
            None => ball(px, None),
        };
        self.balls.borrow_mut().insert(key, image.clone());
        Some(image)
    }

    /// The star's RENAME box and the corner it is laid out from: the star
    /// panel's (`0x490c20`).
    fn star_rename_box(&self) -> Option<(&moo3_data::layout::Layout, [f32; 2])> {
        use moo3_client::system_screen as sys;
        let panel = self.layout_named(sys::SUN_INFO)?;
        let parts = moo3_client::screen::areas(panel, sys::AREA_AT, &View::default());
        let at = parts.iter().find(|a| a.name == "PlntInfo")?.at;
        Some((self.layout_named(sys::RENAME_BOX)?, at))
    }

    /// Accepts the star's typed name, or leaves its box open.
    fn accept_star_name(&mut self, state: &GameState, queued: &[Command]) -> Option<Command> {
        use moo3_client::system_screen as sys;
        let v = self.system_view.as_mut()?;
        let typed = &v.rename.as_ref()?.text;
        let order = sys::rename_order(state, v.star, typed, queued)?;
        v.rename = None;
        Some(order)
    }

    /// Whether a text box in the game has the keys, of which the original
    /// then lets only Escape through.
    fn box_typing(&self) -> bool {
        self.chat.open
            || self.formation.as_ref().is_some_and(|f| f.typing())
            || self.task_force.as_ref().is_some_and(|f| f.typing())
            || self.encyclopedia.as_ref().is_some_and(|w| w.typing)
            || self.star_typing()
            || self.design_typing()
            || (self.new_design_open() && self.new_design.panel.as_ref().is_some_and(|p| p.typing))
            || (self.open.as_deref() == Some(main_screen::PLANET_INFO) && self.planet.typing())
    }

    /// Whether the star's RENAME box takes the keys.
    fn star_typing(&self) -> bool {
        self.open.is_none()
            && self
                .system_view
                .as_ref()
                .is_some_and(|v| v.rename.is_some())
    }

    /// A key while the star's RENAME box is open: `None` for Escape.
    fn star_key(
        &mut self,
        key: Option<&moo3_client::setup::Key>,
        state: &GameState,
        queued: &[Command],
    ) -> Option<Command> {
        use moo3_client::setup::Key;
        if key == Some(&Key::Enter) {
            return self.accept_star_name(state, queued);
        }
        let v = self.system_view.as_mut()?;
        match key {
            None => v.rename = None,
            Some(k) => {
                v.rename.as_mut()?.key(k);
            }
        }
        None
    }

    /// The star system screen's panels: the tab bar and the SURVEY or
    /// FORCES tab's panels, over the main screen.
    fn system_pictures(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::screen::Painter;
        use moo3_client::system_screen as sys;
        let mut out = Vec::new();
        let (Some(v), None) = (&self.system_view, &self.open) else {
            return out;
        };
        // The tab bar: the tab shown is pressed, its words white
        // (`0x58bcd0`).
        if let Some(bar) = self.layout_named(sys::MAIN_PANEL) {
            let mut view = View::default();
            let on = if v.forces {
                sys::FORCES_TAB
            } else {
                sys::SURVEY_TAB
            };
            view.buttons.insert(on.into(), 2);
            out.extend(lay_out(bar, sys::AREA_AT, &view, painter));
        }
        let names = &self.names;
        let renaming = |out: &mut Vec<Placed>, painter: &mut InstallPainter<'_>| {
            if let (Some(field), Some((l, at))) = (&v.rename, self.star_rename_box()) {
                let mut view = View::default();
                view.texts.insert("EUINRect/@2,3".into(), field.shown(true));
                out.extend(lay_out(l, at, &view, painter));
            }
        };
        if !v.forces {
            let survey = sys::survey_content(state, player, names, v, queued, self.networked);
            if let Some((name, content)) = survey {
                if let Some(panel) = self.layout_named(name) {
                    out.extend(content_pictures(panel, sys::AREA_AT, &content, painter));
                }
            }
            renaming(&mut out, painter);
            if let Some(g) = self.system_game(v, state, player, queued) {
                if let Some(panel) = system_economics(&g, v.economics_by) {
                    let pieces = panel.pieces(painter);
                    let copy = self.panel_copy(
                        Panel::Economics,
                        &pieces,
                        painter.scale(),
                        (state, player, queued),
                    );
                    out.extend(pieces.into_iter().chain(copy));
                }
            }
            return out;
        }
        let (panel_view, mut list_view) = sys::forces_content(state, player, names, v, queued);
        let forces = sys::forces(state, v.star, player, v.others);
        let rows = self.force_rows(v, forces.len());
        match &rows {
            Some(r) => r
                .bar
                .show_thumb(sys::FORCE_THUMB, r.fit(), &mut list_view.view),
            None => list_view.view.still.push(sys::FORCE_THUMB.into()),
        }
        let under = out.len();
        if let Some(panel) = self.layout_named(sys::TASK_FORCES) {
            out.extend(content_pictures(
                panel,
                self.forces_at(),
                &panel_view,
                painter,
            ));
        }
        let shown = if v.others {
            sys::OTHER_FORCES
        } else {
            sys::MY_FORCES
        };
        if let (Some(panel), Some(at)) = (self.layout_named(shown), self.forces_box()) {
            out.extend(content_pictures(panel, at, &list_view, painter));
        }
        if let Some(list) = rows {
            let template = self.layout_named(sys::FORCE_TEMPLATE);
            let mut entries = Vec::new();
            for (i, f) in forces.iter().enumerate() {
                let at = list.entry_at(i);
                if at[1] >= list.end()[1] || at[1] + sys::FORCE_STEP <= list.at[1] {
                    continue;
                }
                let out = &mut entries;
                if let Some(t) = template {
                    // The template's root lands on the entry's corner. Its
                    // backing is clear (its `+0x40` is 0) until it is picked.
                    let root = t.roots().next();
                    let [x, y] = root.and_then(|r| r.position()).unwrap_or_default();
                    let mut view = View::default();
                    if let Some(name) = root.map(|r| r.name.text()) {
                        let lit = f32::from(u8::from(v.picked == Some(*f)));
                        view.fades.insert(name, lit);
                    }
                    // The formation and the mission's icon, in the white
                    // frame the template puts round them.
                    if let Some((formation, icon)) = sys::force_pictures(state, *f) {
                        let hook = |h: &str| format!("{}/{h}", sys::FORCE_ICON);
                        view.pictures.insert(hook("TFrcFrmG"), formation);
                        view.pictures.insert(hook("TFrcMsnG"), icon.into());
                    }
                    out.extend(lay_out(t, [at[0] - x, at[1] - y], &view, painter));
                }
                let icon_at = [at[0] + 7.0, at[1] + 7.0];
                if let Some(mark) = sys::force_mark(state, *f, queued) {
                    if let Some(image) = painter.picture(mark) {
                        out.push(Placed {
                            image,
                            at: icon_at,
                            size: [64.0, 64.0],
                        });
                    }
                }
            }
            let shown = entries.into_iter();
            out.extend(shown.filter_map(|p| moo3_client::image::clipped(p, list.at, list.end())));
        }
        let copy = self.panel_copy(
            Panel::Forces,
            out.get(under..).unwrap_or_default(),
            painter.scale(),
            (state, player, queued),
        );
        if let (Some(words), Some(panel)) = (v.prompt(&self.names), self.layout_named(sys::PROMPT))
        {
            let mut view = View::default();
            view.texts.insert(sys::PROMPT_TEXT.into(), words);
            // The longest question is cut off at the rect's edge.
            view.clip.push(sys::PROMPT_TEXT.into());
            out.extend(lay_out(panel, sys::AREA_AT, &view, painter));
        }
        if let Some(content) = sys::planet_forces_content(state, player, v) {
            if let Some(panel) = self.layout_named(sys::FORCES_PLANET) {
                out.extend(content_pictures(panel, sys::AREA_AT, &content, painter));
            }
        }
        // With no planet picked the star's box is here too (`0x490db0`).
        if let Some(content) = sys::star_content(state, player, names, v, queued, self.networked) {
            if let Some(panel) = self.layout_named(sys::SUN_INFO) {
                out.extend(content_pictures(panel, sys::AREA_AT, &content, painter));
            }
        }
        renaming(&mut out, painter);
        out.extend(copy);
        out
    }

    /// A panel that can be dragged, while it shows: the box it is in.
    fn panel_box(
        &self,
        panel: Panel,
        (state, player, queued): (&GameState, Option<EmpireId>, &[Command]),
    ) -> Option<moo3_client::screen::Area> {
        use moo3_client::system_screen as sys;
        let parts = match panel {
            Panel::Fleets => {
                let (layout, origin, view, _) = self.fleet_panel_parts(state, queued)?;
                moo3_client::screen::areas(layout, origin, &view)
            }
            Panel::Forces => {
                let shown = self.system_view.as_ref().is_some_and(|v| v.forces);
                let layout = self.layout_named(sys::TASK_FORCES)?;
                let shown = shown && self.open.is_none();
                shown.then(|| {
                    moo3_client::screen::areas(layout, self.forces_at(), &View::default())
                })?
            }
            Panel::Economics => {
                let v = self.system_view.as_ref()?;
                let shown = !v.forces && self.open.is_none();
                let g = self.system_game(v, state, player, queued)?;
                return system_economics(&g, v.economics_by)
                    .filter(|_| shown)?
                    .area();
            }
        };
        parts.into_iter().next()
    }

    /// The panel of the star system screen under `q`, unless one that lies
    /// over it is.
    fn system_panel_under(
        &self,
        q: [f32; 2],
        game: (&GameState, Option<EmpireId>, &[Command]),
    ) -> Option<Panel> {
        use moo3_client::system_screen as sys;
        let (state, player, queued) = game;
        let v = self.system_view.as_ref()?;
        let panel = if v.forces {
            Panel::Forces
        } else {
            Panel::Economics
        };
        self.panel_box(panel, game).filter(|a| a.contains(q))?;
        // The star's box and the planet's lie over FORCES' panel.
        let covers = |name: &str| {
            self.layout_named(name).is_some_and(|l| {
                let parts = moo3_client::screen::areas(l, sys::AREA_AT, &View::default());
                parts.first().is_some_and(|a| a.contains(q))
            })
        };
        let names = &self.names;
        let covered = v.forces
            && (sys::planet_forces_content(state, player, v).is_some()
                && covers(sys::FORCES_PLANET)
                || sys::star_content(state, player, names, v, queued, self.networked).is_some()
                    && covers(sys::SUN_INFO));
        (!covered).then_some(panel)
    }

    /// The panel a press at `q` picks up: one with nothing there that takes
    /// the press for itself. Its headings, words and grounds let it
    /// through, and so does a scroll bar's track, which moves its list too.
    fn panel_picked(
        &self,
        q: [f32; 2],
        game: (&GameState, Option<EmpireId>, &[Command]),
    ) -> Option<Panel> {
        use moo3_client::screen::{areas, Area};
        use moo3_client::system_screen as sys;
        let (state, player, queued) = game;
        let on = |parts: &[Area], names: &[&str]| {
            parts
                .iter()
                .any(|a| names.contains(&a.name.as_str()) && a.contains(q))
        };
        // A bar's arrows; its thumb is held instead ([`Hud::hold_panel`]).
        let arrow = |a: &Area| {
            let y = q[1] - a.at[1];
            let end = moo3_client::screen::SCROLL_ARROW;
            scroll_bar::over(a, q) && (y < end || y >= a.size[1] - end)
        };
        if self
            .panel_box(Panel::Fleets, game)
            .is_some_and(|a| a.contains(q))
        {
            let (layout, origin, view, rows) = self.fleet_panel_parts(state, queued)?;
            let parts = areas(layout, origin, &view);
            let bar = self.fleet_panel.as_ref()?.bar;
            let above = bar.above(fleet_fit(layout, rows.len()));
            let line = |a: &Area| {
                let y = q[1] - a.at[1] + above;
                let row = (y / FLEET_ROW) as usize;
                !scroll_bar::over(a, q) && y % FLEET_ROW < FLEET_LINE && row < rows.len()
            };
            let taken = on(&parts, &[FLEET_CLEAR, FLEET_DISBAND])
                || parts.iter().any(|a| {
                    let list = a.name == FLEET_LIST_BOX;
                    (list || a.name == "TFrcInfo") && a.contains(q) && (arrow(a) || list && line(a))
                });
            return (!taken).then_some(Panel::Fleets);
        }
        let panel = self.system_panel_under(q, game)?;
        let v = self.system_view.as_ref()?;
        let taken = if panel == Panel::Economics {
            let g = self.system_game(v, state, player, queued)?;
            system_economics(&g, v.economics_by)?.takes(q)
        } else {
            let (tabs, list) = sys::forces_content(state, player, &self.names, v, queued);
            let tabs = areas(
                self.layout_named(sys::TASK_FORCES)?,
                self.forces_at(),
                &tabs.view,
            );
            let shown = if v.others {
                sys::OTHER_FORCES
            } else {
                sys::MY_FORCES
            };
            let parts = areas(self.layout_named(shown)?, self.forces_box()?, &list.view);
            let n = sys::forces(state, v.star, player, v.others).len();
            let rows = self.force_rows(v, n);
            on(
                &tabs,
                &[
                    sys::MY_TAB,
                    sys::OTHER_TAB,
                    sys::TO_CREATION,
                    sys::GROUND_TRANSPORT,
                ],
            ) || on(
                &parts,
                &[
                    "Header",
                    sys::DISBAND,
                    sys::SEND_COLONY,
                    sys::SEND_OUTPOST,
                    sys::SET_MIGRATION,
                ],
            ) || rows.is_some_and(|r| r.under(q).is_some())
                || self.forces_list(v.others).is_some_and(|a| arrow(&a))
        };
        (!taken).then_some(panel)
    }

    /// `panel` goes with the pointer, pressed at `q`, unless the press took
    /// a scroll bar's thumb.
    fn hold_panel(&mut self, panel: Option<Panel>, q: [f32; 2]) {
        if moo3_client::thumb::held().is_none() {
            self.panel_held = panel.map(|p| panel_drag::Held::new(p, q));
        }
    }

    /// The panel held is let go: it goes where its copy is. Whether one was.
    fn drop_panel(&mut self, game: (&GameState, Option<EmpireId>, &[Command])) -> bool {
        let Some(held) = self.panel_held.take() else {
            return false;
        };
        // A key can have closed it.
        if let Some(area) = self.panel_box(held.panel, game) {
            let by = held.lands(area.at, area.size);
            let place = match held.panel {
                Panel::Fleets => self.fleet_panel.as_mut().map(|p| &mut p.moved),
                Panel::Forces => self.system_view.as_mut().map(|v| &mut v.forces_by),
                Panel::Economics => self.system_view.as_mut().map(|v| &mut v.economics_by),
            };
            if let Some(place) = place {
                *place = [place[0] + by[0], place[1] + by[1]];
            }
        }
        true
    }

    /// The copy of `panel`, drawn as `pieces`, while it is held.
    fn panel_copy(
        &self,
        panel: Panel,
        pieces: &[Placed],
        scale: f32,
        game: (&GameState, Option<EmpireId>, &[Command]),
    ) -> Option<Placed> {
        let held = self.panel_held.filter(|h| h.panel == panel)?;
        let area = self.panel_box(panel, game)?;
        held.copy(pieces, area.at, area.size, scale)
    }

    /// A click on the star system screen, in the 800 by 600 frame: its
    /// tabs, buttons, forces lists and planets. Clicks on the map's area
    /// stay with it; `None` lets the rest of the main screen take the
    /// click.
    fn system_click(
        &mut self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(bool, Option<Command>)> {
        use moo3_client::system_screen as sys;
        if self.open.is_some() {
            return None;
        }
        let mut v = self.system_view.clone()?;
        let named = |layout: Option<&moo3_data::layout::Layout>, at: [f32; 2]| {
            layout.map_or_else(Vec::new, |l| {
                moo3_client::screen::areas(l, at, &View::default())
            })
        };
        let on = |parts: &[moo3_client::screen::Area], name: &str| {
            parts.iter().any(|a| a.name == name && a.contains(q))
        };
        let inside = q[0] >= sys::AREA_AT[0]
            && q[1] >= sys::AREA_AT[1]
            && q[0] < sys::AREA_AT[0] + sys::AREA_SIZE[0]
            && q[1] < sys::AREA_AT[1] + sys::AREA_SIZE[1];
        let bar = named(self.layout_named(sys::MAIN_PANEL), sys::AREA_AT);
        let mut order = None;
        let mut done = false;
        // A panel dragged over the tabs covers them.
        let on_panel = self
            .system_panel_under(q, (state, player, queued))
            .is_some();
        if !on_panel && on(&bar, sys::SURVEY_TAB) {
            v.show_forces(false);
            done = true;
        } else if !on_panel && on(&bar, sys::FORCES_TAB) {
            v.show_forces(true);
            done = true;
        }
        if done || (v.planet.is_some() && v.rename.is_some()) {
            v.rename = None;
        }
        if !done && v.planet.is_none() {
            let boxed = v.rename.as_ref().and_then(|_| self.star_rename_box());
            let parts = boxed.map_or_else(Vec::new, |(l, at)| named(Some(l), at));
            let panel = named(self.layout_named(sys::SUN_INFO), sys::AREA_AT);
            if on(&parts, sys::RENAME_ACCEPT) {
                let order = self.accept_star_name(state, queued);
                return Some((true, order));
            } else if on(&parts, sys::RENAME_CANCEL) {
                v.rename = None;
                done = true;
            } else if v.rename.is_none() && on(&panel, sys::RENAME) {
                let shown =
                    sys::star_content(state, player, &self.names, &v, queued, self.networked);
                let hidden =
                    |c: &main_screen::ScreenContent| c.view.hide.iter().any(|h| h == sys::RENAME);
                if shown.is_some_and(|c| !hidden(&c)) {
                    let now = sys::star_name(state, v.star, queued);
                    let max = moo3_sim::system::MAX_PLANET_NAME;
                    v.rename = Some(moo3_client::setup::TextField::with(&now, max));
                    done = true;
                }
            }
        }
        if !done && !v.forces {
            use moo3_client::planet_screen::SystemPress;
            let pressed = self.system_game(&v, state, player, queued).and_then(|g| {
                let panel = system_economics(&g, v.economics_by)?;
                panel.contains(q).then(|| panel.press(&g, q))
            });
            if let Some(press) = pressed {
                done = true;
                match press {
                    Some(SystemPress::Order(o)) => order = Some(o),
                    Some(SystemPress::Queue(which)) => {
                        if let Some(orbit) = v.planet {
                            use moo3_client::planet_screen::PlanetScreen;
                            self.open_planet((v.star, orbit), Opener::System);
                            let shows = moo3_client::sitrep::Shows::Queue(which);
                            self.show_planet(PlanetScreen::open_at(Opener::System, shows));
                        }
                    }
                    None => {}
                }
            }
        }
        if !done && v.forces && on_panel {
            let panel = named(self.layout_named(sys::TASK_FORCES), self.forces_at());
            let gathers = sys::makes_forces(state, v.star, player);
            if on(&panel, sys::MY_TAB) {
                if v.others {
                    // MY FORCES is laid anew (`0x58b060`).
                    v.kept = None;
                }
                (v.others, v.bar) = (false, Bar::default());
                v.picked = None;
                done = true;
            } else if on(&panel, sys::OTHER_TAB) {
                if sys::others_here(state, v.star, player) {
                    (v.others, v.bar) = (true, Bar::default());
                    v.picked = None;
                }
                done = true;
            } else if on(&panel, sys::TO_CREATION) {
                // `0x44d9b0`.
                if let (true, Some(me)) = (gathers, player) {
                    self.open_task_force(state, me, v.star, None);
                }
                done = true;
            } else if on(&panel, sys::GROUND_TRANSPORT) {
                if let (true, Some(me)) = (gathers, player) {
                    use moo3_client::formation_window::Goes;
                    self.form_force(state, me, queued, v.star, Goes::Transport);
                }
                done = true;
            }
            if !done && self.forces_list(v.others).is_some_and(|l| l.contains(q)) {
                let forces = sys::forces(state, v.star, player, v.others);
                let rows = self.force_rows(&v, forces.len());
                if let Some(bar) = rows.and_then(|r| r.bar_pressed(q)) {
                    v.bar = bar;
                } else if let Some(i) = rows.and_then(|r| r.under(q)) {
                    v.picked = forces.get(i).copied();
                    moo3_client::screen::set_pressed(moo3_client::screen::LIST_PICK);
                }
                done = true;
            }
            if !done && !v.others {
                let parts = match self.forces_box() {
                    Some(at) => named(self.layout_named(sys::MY_FORCES), at),
                    None => Vec::new(),
                };
                for button in [
                    sys::DISBAND,
                    sys::SEND_COLONY,
                    sys::SEND_OUTPOST,
                    sys::SET_MIGRATION,
                ] {
                    if on(&parts, button) {
                        order = v.press_force_button(state, player, &self.names, queued, button);
                        done = true;
                        break;
                    }
                }
            }
        }
        // The panel keeps every press on it from the planets beneath.
        if !done && !on_panel && inside {
            let spots = sys::orbit_spots(state, v.star, player);
            if let Some(orbit) = sys::planet_under(&spots, q) {
                let own = player.is_some_and(|me| {
                    state
                        .galaxy
                        .systems
                        .get(v.star)
                        .and_then(|s| s.as_ref())
                        .is_some_and(|s| {
                            s.planets
                                .iter()
                                .any(|p| p.orbit == orbit && p.owner == Some(me))
                        })
                });
                // A double click on the player's own planet opens its
                // information screen (`0x48fb00`, `0x491bc0`). A slow second
                // click, or any on another's planet or a free one, only
                // picks it.
                let again = v.planet == Some(orbit);
                // A button that waits for a planet has it.
                let answer = v.answer(state, player, &self.names, queued, orbit);
                if let Some(given) = answer {
                    order = given;
                }
                if again && own && self.double && self.ground.is_none() {
                    self.open_planet((v.star, orbit), Opener::System);
                }
                v.planet = Some(orbit);
                v.rename = None;
            } else if sys::on_star(q) {
                if self.double {
                    // Back to the map (`0x490db0`, `0x491cb0`).
                    self.system_view = None;
                    return Some((true, None));
                }
                v.pick_star(state, player, &self.names, queued);
            }
            done = true;
        }
        if !done && !on_panel {
            return None;
        }
        // ECONOMICS goes with the last planet that has it (`0x58bee0`).
        let game = self.system_game(&v, state, player, queued);
        if game.is_none_or(|g| system_economics(&g, [0; 2]).is_none()) {
            v.economics_by = [0; 2];
        }
        self.system_view = Some(v);
        Some((true, order))
    }

    /// The selected star's panel, when no screen covers the map.
    fn system_panel(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        camera: &Camera,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        self.panel_at.set(None);
        let (Some(star), None, None) = (self.selected, &self.open, &self.system_view) else {
            return Vec::new();
        };
        // A star the player may not see into shows only the small marker,
        // as does any on a map this far out.
        if !camera.near() || !main_screen::panel_opens(state, star.0 as usize, player) {
            return Vec::new();
        }
        let Some(layout) = self
            .all
            .get(&main_screen::SYSTEM_PANEL.to_ascii_lowercase())
        else {
            return Vec::new();
        };
        // The panel goes with its ring (`AnimTarg`) on the star, as
        // `0x56edc0` places it.
        let origin = match moo3_client::scene::star_point(state, star) {
            Some(at) => {
                let (scale, corner) = self.fit;
                let px = camera.to_screen(at);
                let q = [(px[0] - corner[0]) / scale, (px[1] - corner[1]) / scale];
                let root = layout
                    .roots()
                    .next()
                    .and_then(|r| r.position())
                    .unwrap_or([0.0, 0.0]);
                let c = main_screen::SYSTEM_PANEL_RING;
                [q[0] - c[0] - root[0], q[1] - c[1] - root[1]]
            }
            None => system_panel_origin(layout),
        };
        // On whole pixels, as the original's.
        let origin = origin.map(f32::round);
        self.panel_at.set(Some(origin));
        let content = main_screen::system_content(state, star.0 as usize, player);
        let mut out = content_pictures(layout, origin, &content, painter);
        let civs = self.star_civs(state, star);
        // The ring round the star, in its holders' colours.
        let parts = moo3_client::screen::areas(layout, origin, &View::default());
        let ring = parts.iter().find(|a| a.name == main_screen::RING);
        let picture = moo3_client::screen::Painter::picture(painter, main_screen::RING_PICTURE);
        if let (Some(at), Some(mut image)) = (ring.map(|a| a.at), picture) {
            let system = state.galaxy.systems.get(star.0 as usize);
            let planets = system
                .and_then(|s| s.as_ref())
                .map_or(0, |s| s.planets.len());
            main_screen::domination_ring(&mut image, planets, &civs);
            out.push(Placed::at(image, at));
        }
        // The empires there, each a line of the template.
        let list = parts.iter().find(|a| a.name == main_screen::SYSTEM_LIST);
        let template = self
            .all
            .get(&main_screen::CIV_TEMPLATE.to_ascii_lowercase());
        if let (Some(list), Some(template)) = (list, template) {
            let root = template
                .roots()
                .next()
                .and_then(|r| r.position())
                .unwrap_or([0.0, 0.0]);
            for (i, civ) in civs.iter().enumerate() {
                let at = [list.at[0], list.at[1] + main_screen::CIV_LINE * i as f32];
                if at[1] + 32.0 > list.at[1] + list.size[1] {
                    break;
                }
                let o = [at[0] - root[0], at[1] - root[1]];
                let mut view = View::default();
                view.texts.insert("SysFrTmp".into(), civ.name.clone());
                view.texts.insert(
                    "SysFrTmp#2".into(),
                    format!("Planets: {}, {}", civ.colonies, civ.outposts),
                );
                view.texts
                    .insert("SysFrTmp#3".into(), format!("Ships: {}", civ.ships));
                for words in ["SysFrTmp#2", "SysFrTmp#3"] {
                    let down = [0.0, main_screen::FOOT_DOWN];
                    view.nudge.insert(words.into(), down);
                }
                out.extend(lay_out(template, o, &view, painter));
                // The flag in its player colour (`CivIcon`).
                let name = format!("Graphics/Player Flags/pflag{:02}_g.png", civ.flag);
                if let Ok(flag) = painter.assets.picture(&name) {
                    let c = moo3_client::scene::empire_color(state, civ.owner);
                    let flag = moo3_client::system_screen::in_colour(flag, c);
                    let (w, h) = (flag.width as f32, flag.height as f32);
                    let k = (32.0 / w).min(32.0 / h).min(1.0);
                    let size = [w * k, h * k];
                    out.push(Placed {
                        image: flag,
                        at: [
                            at[0] + (32.0 - size[0]) / 2.0,
                            at[1] + (32.0 - size[1]) / 2.0,
                        ],
                        size,
                    });
                }
            }
        }
        out
    }

    /// The stars as the original draws them on the map: each its
    /// picture, centred on it, and the name of a star an empire holds
    /// under it in that empire's colour (the selected star's name is on
    /// its marker instead). First what the nebulae's light falls on: the
    /// stars, their banners and the ship pictures; then the words, which
    /// the original draws last (`0x5688c0`).
    fn map_stars(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        painter: &mut InstallPainter<'_>,
    ) -> [Vec<Placed>; 2] {
        use moo3_client::scene;
        let mut under = Vec::new();
        let mut out = Vec::new();
        if self.star_pictures.is_empty() {
            return [under, out];
        }
        let scale = painter.scale;
        let style = self
            .all
            .get(&main_screen::SELECTION.to_ascii_lowercase())
            .and_then(|l| {
                let rect = l.nodes.iter().find(|n| n.name.text() == "SystNmeR")?;
                l.hooks(rect)
                    .iter()
                    .find_map(|h| moo3_client::screen::TextStyle::of(h))
            });
        // Only between the menu bar and the tabs of the original's screen;
        // the window's bars either side of it stay black. A star just past
        // the edge still shows in part.
        let (s, _) = main_screen::fit(camera.viewport);
        let (lo, hi) = main_screen::map_box(camera.viewport);
        let past = 40.0 * s;
        for star in &state.galaxy.stars {
            let Some(at) = scene::star_point(state, star.id) else {
                continue;
            };
            let (px, depth) = camera.project(at);
            if px[0] < lo[0] - past
                || px[1] < lo[1] - past
                || px[0] > hi[0] + past
                || px[1] > hi[1] + past
            {
                continue;
            }
            let spectral = state
                .galaxy
                .systems
                .get(star.id.0 as usize)
                .and_then(|s| s.as_ref())
                .map_or("", |s| s.star.spectral.as_str());
            // With the borders on every star is a white one, in its owner's
            // colour (`0x566fd0` in mode 1, `0x5688c0`).
            let (name, tint) = if self.borders {
                let white = scene::star_picture(moo3_sim::galaxy::StarKind::Normal, "A");
                (white, scene::star_tint(state, star.id, player))
            } else {
                (scene::star_picture(star.kind, spectral), None)
            };
            let mut foot = STAR_NAME * 2.0;
            let lit = self.lit_star == Some(star.id);
            if let Some(p) = self.star_pictures.get(name) {
                let mut share = map_star_scale(depth, camera.zoom, s);
                if lit {
                    share += STAR_LIT;
                    foot = star_lit_foot(p.height as f32, share);
                } else {
                    foot = star_name_foot(p.height as f32, share);
                }
                let k = scale * share;
                let size = [p.width as f32 * k, p.height as f32 * k];
                let image = match tint {
                    Some(c) => {
                        let c = [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8);
                        moo3_client::system_screen::coloured(p.clone(), c)
                    }
                    None => p.clone(),
                };
                under.push(Placed {
                    image,
                    at: [px[0] - size[0] / 2.0, px[1] - size[1] / 2.0],
                    size,
                });
            }
            if !camera.near() {
                continue;
            }
            if self.borders {
                let tall = under.last().map_or(0.0, |p| p.size[1]);
                let top = [px[0], px[1] - tall / 2.0];
                under.extend(self.star_mark(state, star.id, player, top, painter));
            }
            let label = scene::star_label(state, star.id, player);
            let (Some(c), Some(style)) = (label, style.as_ref()) else {
                continue;
            };
            // The small marker has the name; the panel goes over it.
            let marked = self.selected == Some(star.id) && self.panel_at.get().is_none();
            if marked && self.open.is_none() {
                continue;
            }
            let high = if lit { STAR_LIT_NAME } else { STAR_NAME };
            let words = moo3_client::system_screen::star_name(state, star.id.0 as usize, queued);
            let words = &scene::star_words(state, star.id, player, &words);
            let colour = [c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            let key = (words.clone(), colour, high.to_bits(), scale.to_bits());
            let mut labels = self.star_labels.borrow_mut();
            if !labels.contains_key(&key) {
                let mut st = style.clone();
                st.colour = Some(colour);
                st.size = high;
                if let Some(img) = moo3_client::screen::Painter::text(painter, words, &st) {
                    labels.insert(key.clone(), img);
                }
            }
            if let Some(img) = labels.get(&key) {
                // The lowest row with ink is the letters' foot.
                let ink = img
                    .rgba
                    .chunks_exact(img.width as usize * 4)
                    .rposition(|row| row.chunks_exact(4).any(|p| p[3] > 127))
                    .map_or(img.height, |row| row as u32 + 1);
                out.push(Placed::at(
                    img.clone(),
                    [
                        (px[0] - img.width as f32 / 2.0).round(),
                        (px[1] + foot * scale - ink as f32).round(),
                    ],
                ));
            }
        }
        under.extend(self.map_fleets(state, player, queued, camera, painter, (lo, hi)));
        // The turns to the star under the pointer, 20 to its right
        // (`TFrcsETA`, 17 high).
        let arrival = self.arrival(state, player, queued);
        let arrival =
            arrival.and_then(|(star, words)| Some((scene::star_point(state, star)?, words)));
        if let (Some((at, words)), Some(style)) = (arrival, style.as_ref()) {
            let mut st = style.clone();
            // The first font, where the stars' names have the second.
            (st.colour, st.size, st.font) = (Some([255; 3]), 12.0, 1);
            if let Some(img) = moo3_client::screen::Painter::text(painter, &words, &st) {
                let (px, _) = camera.project(at);
                let down = (17.0 * scale - img.height as f32) / 2.0;
                out.push(Placed::at(
                    img,
                    [(px[0] + 20.0 * scale).round(), (px[1] + down).round()],
                ));
            }
        }
        // Nothing of the map runs past the original's screen into the
        // window's black bars.
        [under, out].map(|part| {
            part.into_iter()
                .filter_map(|p| moo3_client::image::clipped(p, lo, hi))
                .collect()
        })
    }

    /// The mark over a star while the borders show ([`scene::star_mark`]),
    /// its foot at `foot`: the holder's flag in its colour, 28 up in its
    /// frame's window if it has one (`0x5688c0`).
    fn star_mark(
        &self,
        state: &GameState,
        star: moo3_core::StarId,
        player: Option<EmpireId>,
        foot: [f32; 2],
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        use moo3_client::scene::{self, Side};
        use moo3_client::system_screen::coloured;
        let Some(mark) = scene::star_mark(state, star, player) else {
            return Vec::new();
        };
        let scale = painter.scale;
        let bytes = |c: [f32; 4]| [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8);
        let mut out = Vec::new();
        let mut stand = |image: Image, up: f32| {
            let size = [image.width as f32 * scale, image.height as f32 * scale];
            out.push(Placed {
                at: [
                    (foot[0] - size[0] / 2.0).round(),
                    (foot[1] - size[1] - up * scale).round(),
                ],
                size,
                image,
            });
        };
        let mut up = 0.0;
        if let Some((name, grey)) = mark.frame {
            if let Some(p) = moo3_client::screen::Painter::picture(painter, name) {
                up = 28.0;
                stand(if grey { coloured(p, [123; 3]) } else { p }, 0.0);
            }
        }
        let flag = match mark.side {
            Side::Nobody => None,
            Side::Contested => {
                moo3_client::screen::Painter::picture(painter, "ico_contestedsystem")
            }
            Side::Empire(e) => state.empire(e).and_then(|x| {
                let name = format!("pflag{:02}_g", x.flag);
                let p = moo3_client::screen::Painter::picture(painter, &name)?;
                Some(coloured(p, bytes(scene::empire_color(state, e))))
            }),
        };
        if let Some(p) = flag {
            stand(p, up);
        }
        out
    }

    /// The task forces the player sees, each as its owner's species'
    /// ship picture (`0x565150` loads one for each empire: `HumNavIcon`
    /// and the rest by species, `OriNavIcon` for the New Orions,
    /// `FleetIcon_Bogus` otherwise), where [`fleet_spots`] puts it, with
    /// `pic_harrowblue` in the owner's colour at its corner (the setting
    /// `showTaskForceCivColorsOnMap`, which is on).
    fn map_fleets(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
        painter: &mut InstallPainter<'_>,
        (lo, hi): ([f32; 2], [f32; 2]),
    ) -> Vec<Placed> {
        let scale = painter.scale;
        let (mut out, mut again) = (Vec::new(), Vec::new());
        let icon_for = |owner: EmpireId, painter: &mut InstallPainter<'_>| -> Option<Image> {
            let name = moo3_client::system_screen::nav_icon(state, owner)?;
            let mut icons = self.nav_icons.borrow_mut();
            icons
                .entry(name.to_owned())
                .or_insert_with(|| moo3_client::screen::Painter::picture(painter, name))
                .clone()
        };
        let held = self
            .fleet_panel
            .as_ref()
            .filter(|_| self.open.is_none())
            .map_or(&[][..], |p| &p.forces);
        for spot in fleet_spots(state, player, queued, self.map_lists, camera, (lo, hi)) {
            let icon = if spot.more {
                moo3_client::screen::Painter::picture(painter, "FleetIcon_Extended")
            } else {
                icon_for(spot.owner, painter)
            };
            let Some(icon) = icon else {
                continue;
            };
            // Up to 0.6 of its own size by how near it is, and larger under
            // the pointer or with its panel open.
            let key = Some((spot.star, spot.owner, spot.place));
            let more = if key == self.map_fleet || spot.forces.iter().any(|t| held.contains(t)) {
                0.4
            } else {
                0.0
            };
            let k = scale * (spot.shade.min(0.6) + more);
            let size = [icon.width as f32 * k, icon.height as f32 * k];
            let at = [
                spot.centre[0] - size[0] / 2.0,
                spot.centre[1] - size[1] / 2.0,
            ];
            let ship = Placed {
                image: icon,
                at,
                size,
            };
            let arrow = moo3_client::screen::Painter::picture(painter, "pic_harrowblue");
            if let Some(arrow) = arrow.filter(|_| !spot.more) {
                let c = moo3_client::scene::empire_color(state, spot.owner);
                let c = [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8);
                let arrow = moo3_client::system_screen::coloured(arrow, c);
                out.push(Placed {
                    at: [at[0] + size[0] - 7.0 * scale, at[1] + size[1] - 7.0 * scale],
                    size: [arrow.width as f32 * scale, arrow.height as f32 * scale],
                    image: arrow,
                });
            }
            out.push(ship.clone());
            again.push(ship);
        }
        // All a second time, which makes their soft parts more solid.
        out.extend(again);
        out
    }

    /// The pictures for a window `window` pixels big.
    /// The original's target marker and name on the selected star, unless
    /// a screen covers the map.
    fn selection(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        camera: &Camera,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let (Some(star), None) = (self.selected, &self.open) else {
            return Vec::new();
        };
        let Some(at) = moo3_client::scene::star_point(state, star) else {
            return Vec::new();
        };
        let px = camera.to_screen(at);
        let scale = painter.scale;
        let mut out = self.selection_at(state, star, player, painter);
        transform(&mut out, scale, px);
        out
    }

    /// The selection marker (`GalaxyLevel_SystemInfo`) for `star`, in
    /// layout units with the target's middle at 0, 0.
    fn selection_at(
        &self,
        state: &GameState,
        star: moo3_core::StarId,
        player: Option<EmpireId>,
        painter: &mut InstallPainter<'_>,
    ) -> Vec<Placed> {
        let Some(layout) = self.all.get(&main_screen::SELECTION.to_ascii_lowercase()) else {
            return Vec::new();
        };
        let mut view = View::default();
        view.texts.insert(
            "SystNmeR".into(),
            main_screen::marker_words(state, star.0 as usize, player),
        );
        let c = main_screen::SELECTION_CENTRE;
        lay_out(layout, [-c[0], -c[1]], &view, painter)
    }

    fn pictures(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
    ) -> Vec<Placed> {
        let mut out = self.screens(state, player, queued, camera);
        out.extend(self.help_pictures());
        out
    }

    /// The help box that is open, on top of everything.
    fn help_pictures(&mut self) -> Vec<Placed> {
        use moo3_client::help_text;
        let Some(help) = self.help.shown() else {
            return Vec::new();
        };
        let (scale, at) = self.fit;
        // Its key wins over its own words.
        let words = help
            .key
            .as_deref()
            .map_or(Some(help.words.as_str()), |key| {
                self.strings.as_ref().and_then(|s| s.get(key))
            });
        let Some(words) = words.map(str::to_owned) else {
            return Vec::new();
        };
        let help = moo3_client::screen::Help {
            types: false,
            at: [0, 1].map(|i| (help.at[i] - at[i]) / scale),
            size: help.size.map(|s| s / scale),
            words,
            key: None,
        };
        let Some(layout) = self.layout_named(help_text::LAYOUT).cloned() else {
            return Vec::new();
        };
        let Some(mut assets) = self.assets.take() else {
            return Vec::new();
        };
        let mut fonts = std::mem::take(&mut self.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale,
        };
        let mut out = help_text::draw(&layout, &help, &mut painter);
        transform(&mut out, scale, at);
        self.assets = Some(assets);
        self.fonts = fonts;
        out
    }

    /// The screens and panels that are up.
    fn screens(
        &mut self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
        camera: &Camera,
    ) -> Vec<Placed> {
        let window = camera.viewport;
        self.stars.clear();
        // A screen's notes wait until its frame is open.
        if self.slides.as_ref().is_none_or(|s| !s.moving()) {
            self.ask_notes(state, player);
        }
        moo3_client::screen::begin_shown();
        if let Some(a) = &mut self.assets {
            a.turning = false;
        }
        let personnel = self.open.as_deref() == Some("MainUI_LeadersPanel_Frame");
        self.personnel.shown(personnel);
        if self.front.is_some() {
            return self.front_pictures(state, player, window);
        }
        if self.battle.is_some() {
            return self.battle_pictures(state, player, window);
        }
        if self.setup.is_some() {
            return self.setup_pictures(state, player, queued, window);
        }
        if let (Some(layout), Some(mut assets)) = (self.layout.clone(), self.assets.take()) {
            let mut view = if self.main {
                let mut v = main_screen::view(state, player, queued);
                v.open = self.open.clone();
                // Its button's other frame, a second about (`0x734c60`).
                self.sitrep_lit = self
                    .sitrep_blink
                    .is_some_and(|since| since.elapsed().as_secs() % 2 == 1);
                let since = self.chat_blink;
                self.chat_lit = since.is_some_and(|s| s.elapsed().as_secs() % 2 == 1);
                if self.sitrep_lit {
                    v.buttons.insert(main_screen::SITREP.into(), 1);
                }
                // A treasury below 0 pulses while the bar shows.
                let owes = main_screen::shown_empire(state, player)
                    .and_then(|id| state.empire(id))
                    .is_some_and(|e| e.treasury < 0);
                if owes && self.system_view.is_none() {
                    let since = *self.debt_since.get_or_insert_with(std::time::Instant::now);
                    self.debt_step = since.elapsed().as_millis() / main_screen::PULSE_STEP_MS;
                    let lit = main_screen::pulse(self.debt_step);
                    v.dim.insert(main_screen::TREASURY.into(), lit);
                } else {
                    self.debt_since = None;
                }
                // A star system has no bar of the empire's figures.
                if self.system_view.is_some() {
                    v.hide.push(main_screen::FIGURES_BAR.into());
                }
                v.texts.insert(
                    main_screen::TIME_DISPLAY.into(),
                    main_screen::time_text(state, self.time_shown(), self.strings.as_ref()),
                );
                v
            } else {
                View::default()
            };
            let (scale, at) = main_screen::fit(window);
            self.fit = (scale, at);
            let mut fonts = std::mem::take(&mut self.fonts);
            let mut painter = InstallPainter {
                assets: &mut assets,
                fonts: &mut fonts,
                scale,
            };
            moo3_client::ledger::follow_treasury(&layout, &mut view, &mut painter);
            let mut out = Vec::new();
            if self.main {
                out = self.system_backdrop(state, player, queued, &mut painter);
            }
            out.extend(lay_out(&layout, [0.0, 0.0], &view, &mut painter));
            if self.main {
                // Over the empire's figures, cut at the menu bar and the
                // tabs.
                let [lo, hi] = main_screen::MAP_BOX;
                out.extend(
                    self.system_panel(state, player, camera, &mut painter)
                        .into_iter()
                        .filter_map(|p| moo3_client::image::clipped(p, lo, hi)),
                );
                out.extend(self.system_pictures(state, player, queued, &mut painter));
                let fleets = self.fleet_panel_pictures(state, player, queued, &mut painter);
                let copy = self.panel_copy(Panel::Fleets, &fleets, scale, (state, player, queued));
                out.extend(fleets.into_iter().chain(copy));
                out.extend(self.open_screen(state, player, queued, &mut painter));
                out.extend(self.ground_pictures(state, &mut painter));
                out.extend(self.formation_pictures(state, player, &mut painter));
                out.extend(self.task_force_pictures(state, player, &mut painter));
                out.extend(self.menus(&layout, state, player, &mut painter));
                if let Some(list) = self.list(state, player, queued) {
                    out.extend(list.pictures(&mut painter));
                }
            }
            transform(&mut out, scale, at);
            // The system screen hides the map's stars and marker.
            if self.main && (self.system_view.is_none() || self.open.is_some()) {
                let [stars, mut marker] =
                    self.map_stars(state, player, queued, camera, &mut painter);
                self.stars = stars;
                // The selected star's panel puts its own ring on the star
                // (`SectorLevel_SystemInfo`); the small marker
                // (`GalaxyLevel_SystemInfo`) only shows without it.
                if self.panel_at.get().is_none() {
                    let (lo, hi) = main_screen::map_box(camera.viewport);
                    marker.extend(
                        self.selection(state, player, camera, &mut painter)
                            .into_iter()
                            .filter_map(|p| moo3_client::image::clipped(p, lo, hi)),
                    );
                }
                marker.append(&mut out);
                out = marker;
            }
            self.assets = Some(assets);
            self.fonts = fonts;
            return out;
        }
        // No install: a plain turn bar.
        let mut out = Vec::new();
        let mut x = 12.0;
        if let Some(flag) = &self.flag {
            out.push(Placed::at(flag.clone(), [x, 10.0]));
            x += flag.width as f32 + 10.0;
        }
        let who = player.map_or("Watching".to_owned(), |e| format!("Empire {}", e.0));
        let line = format!(
            "Turn {}   {who}   Shift+Enter: end turn",
            main_screen::shown_turn(state)
        );
        let font = self
            .assets
            .as_mut()
            .and_then(|a| a.font("EUBC____.ttf").ok());
        if let Some(font) = font {
            out.push(Placed::at(
                Image::from_text(&font, 22.0, &line, [220, 230, 255]),
                [x, 14.0],
            ));
        }
        out
    }
}

/// What the setup screen hosts with: the install (for the handshake and
/// the galaxy), the galaxy settings, the new games' seeds and where to
/// listen.
struct HostPlan {
    /// The player's name, for the setup screen.
    name: String,
    install: Option<String>,
    settings: moo3_net::Settings,
    seeds: moo3_client::seeds::Seeds,
    at: String,
}

/// The time a network game gives the combat scheduler, in seconds, or -1.
fn scheduler_of(record: &moo3_net::SaveGame) -> i32 {
    let seconds = record.start.settings.scheduler;
    seconds.and_then(|s| i32::try_from(s).ok()).unwrap_or(-1)
}

/// A network turn's battles being fought (plan 4.8), from the state before
/// the turn.
struct Fight {
    before: GameState,
    /// Which of [`moo3_net::PHASES`] everyone is in, and whether the player
    /// is done with it.
    phase: u8,
    done: bool,
}

/// The game's cursors as the window takes them ([`App::show_pointer`]).
#[derive(Default)]
struct Pointers {
    /// How many times their own size they are made for.
    times: u32,
    /// Each one read: its pictures' times, and the pictures. `None` when
    /// it does not read.
    made: Vec<(moo3_client::cursors::Kind, Option<MadePointer>)>,
    /// What shows, since when, which picture of it, and whether as the
    /// system's own.
    showing: Option<(moo3_client::cursors::Pointer, bool)>,
    since: Option<std::time::Instant>,
    frame: usize,
}

type MadePointer = (
    moo3_client::cursors::Shape,
    Vec<winit::window::CustomCursor>,
);

/// A game being opened on a thread of its own ([`App::load`]).
struct Loading {
    /// How many turns are played again, of how many.
    told: std::sync::mpsc::Receiver<(usize, usize)>,
    run: std::thread::JoinHandle<Opened>,
}

/// What [`App::load`] opened.
enum Opened {
    Save(Box<Result<Loaded, String>>),
    Network(
        Box<moo3_client::net::Joined>,
        moo3_net::Versions,
        Box<Result<NetLoaded, String>>,
    ),
}

struct App {
    session: Session,
    /// The saves folder, where each turn is saved by itself
    /// ([`autosave`]); `None` for a run that does not.
    autosaves: Option<std::path::PathBuf>,
    /// The game being opened ([`App::load`]).
    loading: Option<Loading>,
    /// The save `--load` names, until the window is there to show it.
    load_first: Option<String>,
    /// What is being opened is that save: without it the program ends.
    load_only: bool,
    /// The speakers, once the window is open (`None` when muted or with
    /// no install or no output).
    audio: Option<audio::Audio>,
    /// The install to read the sounds from, until the window opens.
    sound_from: Option<moo3_data::Install>,
    /// Movies still to play, and where they are.
    movies: std::collections::VecDeque<&'static str>,
    /// The movie folder, when movies can play.
    movie_from: Option<std::path::PathBuf>,
    /// The movie playing, when it opened, when its clock started, and its
    /// last picture.
    movie: Option<(
        moo3_client::movie::Movie,
        std::time::Instant,
        Option<std::time::Instant>,
    )>,
    movie_picture: Option<Image>,
    /// The talking ambassadors, when movies can play.
    clips: Option<moo3_client::clips::Clips>,
    /// The cursors' folder, those read so far and the one showing.
    cursors: Option<std::path::PathBuf>,
    pointers: Pointers,
    /// Whether the pointer is in the window, and when the map last moved
    /// on with it at the edge.
    pointer_in: bool,
    edge_step: Option<std::time::Instant>,
    /// The map's keys held down, and when they last moved it.
    held: Vec<(winit::keyboard::PhysicalKey, moo3_client::hotkeys::MapMove)>,
    held_step: Option<std::time::Instant>,
    /// When what the left button is held down on makes its next step.
    held_clock: moo3_client::held::Clock,
    /// The button it is held down on, if it goes on, and where that is.
    held_button: Option<moo3_client::held::Button>,
    held_on: Option<ButtonOn>,
    /// When the last mouse button went down.
    pressed_when: Option<std::time::Instant>,
    /// When the 3D models on the screen last turned a step.
    model_step: Option<std::time::Instant>,
    /// What the next drawing of the window has to do first.
    frame: moo3_client::frame::Frame,
    /// Whether a text box's cursor is on the screen, since when, and
    /// whether it is lit ([`App::blink_caret`]).
    caret_shown: bool,
    caret_since: Option<std::time::Instant>,
    caret_lit: bool,
    /// When the nebulae started turning.
    map_start: std::time::Instant,
    /// When the battle being watched was last drawn, and the button that
    /// drags its camera.
    battle_step: Option<std::time::Instant>,
    /// When the ground battle report last moved on.
    report_step: Option<std::time::Instant>,
    /// When the planet attacked on the screen last moved on.
    siege_step: Option<std::time::Instant>,
    battle_drag: Option<MouseButton>,
    /// Where the mouse went down in the battle, to tell a click from a
    /// drag.
    battle_press: Option<[f32; 2]>,
    /// The turns of a network game, played on their own thread.
    net: Option<moo3_client::net::NetTurns>,
    /// A network turn's battles being fought (plan 4.8).
    fight: Option<Fight>,
    /// The lobby being hosted or joined from the setup screen, and the
    /// LAN beacon answering for a hosted game.
    lobby: Option<moo3_client::net::LobbyTask>,
    /// What a hosted game is made with, and where it listens.
    host: HostPlan,
    /// The game began on the main menu: leaving the setup screen goes
    /// back to it.
    menu_home: bool,
    hud: Hud,
    camera: Camera,
    /// Whether a game's map has been up since the program started.
    map_seen: bool,
    scene: Scene,
    window: Option<Arc<Window>>,
    renderer: Option<render::Renderer>,
    /// Shift+F4 was pressed: the next frame is saved as a picture.
    picture_due: bool,
    cursor: [f32; 2],
    /// Whether the left button is held down on a front screen, dragging
    /// a scroll bar's thumb.
    front_held: bool,
    /// The control under the pointer (its name and place), for the sound
    /// moving onto another makes.
    hovered: Option<(String, [i32; 2])>,
    /// Whether the left button went down on the galaxy map and is held.
    dragging: bool,
    /// Whether the right button went down there and is held: it drags the
    /// map.
    panning: bool,
    /// Where the left button went down, to tell a click from a drag.
    pressed_at: Option<[f32; 2]>,
    /// The star last clicked and when, to tell a double click.
    last_star_click: Option<(moo3_core::StarId, std::time::Instant)>,
    /// Where and when the last left press was, for double clicks.
    last_press: Option<([f32; 2], std::time::Instant)>,
    error: Option<String>,
}

impl App {
    fn title(&self) -> String {
        let who = match self.session.player {
            Some(e) => format!("empire {}", e.0),
            None => "watching".to_owned(),
        };
        format!(
            "Master of Orion 3 (rewrite) | turn {} | {who} | Shift+Enter: end turn",
            main_screen::shown_turn(self.session.view())
        )
    }

    fn refresh(&mut self) {
        self.lay_out();
        self.redraw();
    }

    /// Something changed that shows by the next drawing: however many such
    /// changes come before it, the screen is laid out for it once. A wheel
    /// turns faster than a full screen is laid out.
    fn refresh_soon(&mut self) {
        self.frame.change();
        self.redraw();
    }

    /// Lays out what the window shows, for the next drawing.
    fn lay_out(&mut self) {
        self.frame.laid_out();
        self.caret_shown = false;
        self.hud.catch_up(
            self.session.view(),
            self.session.player,
            self.session.queued(),
            &mut self.camera,
        );
        // The Technology screen gives its orders as it closes.
        for order in self.hud.school_orders(self.session.view(), false) {
            self.session.queue(order);
        }
        self.budget_orders(false);
        self.hud
            .note_fleets_tab(self.session.view(), self.session.player);
        self.hud.networked = self.net.is_some();
        if self.movie.is_some() {
            let pictures = self.movie_pictures();
            self.frame.show(pictures, false);
            return;
        }
        if self.loading.is_some() {
            self.scene = Scene::default();
            self.hud.stars.clear();
            let pictures = self.hud.loading_pictures(self.camera.viewport);
            self.frame.show(pictures, true);
            if let Some(w) = &self.window {
                w.set_title("Master of Orion 3 (rewrite) | loading");
            }
            return;
        }
        if self.hud.front.is_some() {
            self.scene = Scene::default();
        } else if self.hud.battle.is_none() {
            self.scene = Scene::build_for(self.session.view(), self.session.player);
            if self.hud.borders {
                self.scene
                    .show_borders(self.session.view(), self.session.player);
            }
            self.scene.routes = self.hud.routes(
                self.session.view(),
                self.session.player,
                self.session.queued(),
                &self.camera,
            );
        }
        use moo3_client::slide;
        let speed = slide::speed(self.hud.settings.lists[2]);
        let now = std::time::Instant::now();
        let slides = self.hud.slides.get_or_insert_default();
        if self.hud.front.is_none() && self.hud.battle.is_none() {
            let open = self.hud.open.as_deref();
            let parts = |o: &str| f32::from(u8::from(slide::slides(o))) * slide::OPEN;
            let want = open.map(|o| (o.to_owned(), parts(o)));
            slides.step(want, now, speed);
            let sounds = self.hud.slide_on(
                now,
                speed,
                self.session.view(),
                self.session.player,
                self.session.queued(),
            );
            if let Some(a) = &self.audio {
                sounds.into_iter().for_each(|s| a.play(s));
            }
        }
        let fighting = self.fight.as_ref().is_some_and(|f| !f.done);
        self.hud.lead = (self.session.can_replay() && self.net.is_none()) || fighting;
        let pictures = self.hud.pictures(
            self.session.view(),
            self.session.player,
            self.session.queued(),
            &self.camera,
        );
        self.caret_shown = moo3_client::screen::caret_seen();
        self.frame.show(pictures, true);
        if let Some(w) = &self.window {
            w.set_title(&self.title());
        }
    }

    /// Whether the galaxy map moves by itself: its dust twinkles with the
    /// graphic detail above 0, its lanes shimmer and its nebulae turn
    /// with it above 1 (`tUIMapDisplay_v13` checks `0x97a048`, kept from
    /// `GraphicLevelDetail`). A picked task force's route always moves.
    fn map_moves(&self) -> bool {
        let detail = self.hud.settings.lists[4];
        let scene = &self.scene;
        let high = !scene.nebulae.is_empty() || scene.lanes.iter().any(|l| l.shimmer.is_some());
        self.hud.main
            && (!scene.routes.is_empty()
                || (detail > 0 && !scene.dust.is_empty())
                || (detail > 1 && high))
    }

    /// Opens and closes the help box of the control under the pointer.
    fn tick_help(&mut self, event_loop: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        if self.movie.is_some() {
            return;
        }
        let now = std::time::Instant::now();
        let delay = moo3_client::help_text::delay(self.hud.settings.lists[1]);
        let under = moo3_client::screen::help_under(self.cursor);
        if self.hud.help.at(self.cursor, under, delay, now) {
            self.refresh();
        }
        let Some(opens) = self.hud.help.opens(delay) else {
            return;
        };
        let next = match event_loop.control_flow() {
            ControlFlow::WaitUntil(t) if t > now => t.min(opens),
            ControlFlow::Poll => return,
            _ => opens,
        };
        event_loop.set_control_flow(ControlFlow::WaitUntil(next));
    }

    /// While the galaxy map moves by itself, draw it a little further on
    /// every fifteenth of a second.
    fn move_map(&mut self, event_loop: &ActiveEventLoop) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(66);
        if self.movie.is_some() || !self.map_moves() {
            return;
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
        let next = std::time::Instant::now() + STEP;
        let sooner = match event_loop.control_flow() {
            winit::event_loop::ControlFlow::WaitUntil(t) if t > std::time::Instant::now() => {
                t.min(next)
            }
            winit::event_loop::ControlFlow::Poll => return,
            _ => next,
        };
        event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(sooner));
    }

    /// While a department's frame or a smaller panel slides open or shut,
    /// draw it a little further on every sixtieth of a second.
    fn slide_frames(&mut self, event_loop: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        let hud = &self.hud;
        let still = hud.front.is_some() || hud.battle.is_some() || !hud.sliding();
        if self.movie.is_some() || still {
            return;
        }
        self.refresh_soon();
        if event_loop.control_flow() != ControlFlow::Poll {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(16),
            ));
        }
    }

    /// While the SITREP button or the chat panel's tab blinks, draw it each
    /// time it changes.
    fn blink_buttons(&mut self, event_loop: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        let hud = &self.hud;
        if !hud.main || hud.front.is_some() || hud.battle.is_some() || self.movie.is_some() {
            return;
        }
        let blinks = [
            (hud.sitrep_blink, hud.sitrep_lit),
            (hud.chat_blink, hud.chat_lit),
        ];
        let blinks = blinks.map(|(since, lit)| since.map(|s| (s, lit)));
        let mut changed = false;
        for (since, lit) in blinks.into_iter().flatten() {
            let gone = since.elapsed().as_secs();
            changed |= (gone % 2 == 1) != lit;
            let next = since + std::time::Duration::from_secs(gone + 1);
            let sooner = match event_loop.control_flow() {
                ControlFlow::WaitUntil(t) if t > std::time::Instant::now() => t.min(next),
                ControlFlow::Poll => continue,
                _ => next,
            };
            event_loop.set_control_flow(ControlFlow::WaitUntil(sooner));
        }
        if changed {
            self.refresh();
        }
    }

    /// While the treasury is below 0 and shows, draw it at each step of its
    /// pulse.
    fn flash_debt(&mut self, event_loop: &ActiveEventLoop) {
        let hud = &self.hud;
        if !hud.main || hud.front.is_some() || hud.battle.is_some() || self.movie.is_some() {
            return;
        }
        let Some(since) = hud.debt_since else { return };
        let step = since.elapsed().as_millis() / main_screen::PULSE_STEP_MS;
        if step != hud.debt_step {
            self.refresh_soon();
        }
        let next = (step + 1) * main_screen::PULSE_STEP_MS;
        let next = std::time::Duration::from_millis(u64::try_from(next).unwrap_or(0));
        wake_by(event_loop, since + next);
    }

    /// The cursor of a text box with the focus blinks: half a second on,
    /// half a second off (`0x72ea40`).
    fn blink_caret(&mut self, event_loop: &ActiveEventLoop) {
        const HALF: std::time::Duration = std::time::Duration::from_millis(500);
        if !self.caret_shown {
            if self.caret_since.take().is_some() {
                moo3_client::screen::light_caret(true);
                self.caret_lit = true;
            }
            return;
        }
        let since = *self.caret_since.get_or_insert_with(std::time::Instant::now);
        let halves = (since.elapsed().as_millis() / HALF.as_millis()) as u32;
        let lit = halves.is_multiple_of(2);
        if lit != self.caret_lit {
            self.caret_lit = lit;
            moo3_client::screen::light_caret(lit);
            self.refresh();
        }
        wake_by(event_loop, since + HALF * (halves + 1));
    }

    /// While a message is viewed, its ambassador talks: each picture as
    /// it is due.
    fn play_clips(&mut self, event_loop: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        if self.movie.is_some() {
            return;
        }
        let Some(clips) = &mut self.clips else {
            return;
        };
        let session = &self.session;
        let viewed = self
            .hud
            .viewed(session.view(), session.player, session.queued());
        let Some(assets) = &mut self.hud.assets else {
            return;
        };
        let mut changed = false;
        if let Some(voices) = clips.view(viewed) {
            changed = assets.live.take().is_some();
            if let Some(a) = &self.audio {
                a.talk(&voices);
            }
        }
        let now = std::time::Instant::now();
        if let Some(p) = clips.picture(now) {
            if let Some(name) = clips.still() {
                assets.show_clip(name, &p);
            }
            changed = true;
        }
        let playing = clips.playing();
        if changed {
            self.refresh();
        }
        if playing {
            let next = now + std::time::Duration::from_millis(15);
            let sooner = match event_loop.control_flow() {
                ControlFlow::WaitUntil(t) if t > now => t.min(next),
                ControlFlow::Poll => return,
                _ => next,
            };
            event_loop.set_control_flow(ControlFlow::WaitUntil(sooner));
        }
    }

    /// Whether the galaxy map is what the player is on, with nothing
    /// before it that takes the pointer.
    fn on_map(&self) -> bool {
        let h = &self.hud;
        h.main
            && self.movie.is_none()
            && h.front.is_none()
            && h.setup.is_none()
            && h.open.is_none()
            && h.system_view.is_none()
            && h.encyclopedia.is_none()
            && h.depth() == 0
            && h.battle.is_none()
            && h.ground.is_none()
            && !h.assembling()
            && !h.in_phase()
            && !self.waits()
    }

    /// Whether the galaxy map is what the pointer is on at `p`: no screen is
    /// up, and nothing there takes a press. A click there goes to the map, so
    /// what the map shows under the pointer goes by it too.
    fn over_map(&self, p: [f32; 2]) -> bool {
        self.on_map() && moo3_client::screen::shown_under(p).is_none() && !self.hud.on_panel(p)
    }

    /// Whether the game works and takes no clicks.
    fn waits(&self) -> bool {
        self.hud.waiting
            || self.hud.resolving.is_some()
            || self.session.playing()
            || self.loading.is_some()
    }

    /// The window's edge the pointer is at, when the map scrolls there
    /// (`0x4516b0`).
    fn at_edge(&self) -> Option<[i8; 2]> {
        let free = self.pointer_in && !self.panning && !self.hud.settings.edge_scroll_off;
        let (scale, _) = main_screen::fit(self.camera.viewport);
        (free && self.on_map())
            .then(|| moo3_client::cursors::edge(self.cursor, self.camera.viewport, scale))
            .flatten()
    }

    /// Scrolls the map `by` parsecs towards the screen's `way`, as far as
    /// the last star.
    fn scroll(&mut self, way: [i8; 2], by: f32) {
        let [x, y] = way.map(|w| -f32::from(w) * by * self.camera.zoom);
        self.camera.pan(x, y);
        if let Some(bounds) = self.scene.bounds {
            self.camera.keep_in(bounds);
        }
    }

    /// Moves the map on for the keys held down (`0x567c00`), behind a
    /// Master's note too.
    fn hold_keys(&mut self, event_loop: &ActiveEventLoop) {
        use moo3_client::hotkeys::{zoom_step, MapMove, TURN_RATE};
        const STEP: std::time::Duration = std::time::Duration::from_millis(16);
        if self.held.is_empty() || !self.on_map() || self.hud.keys_wait() {
            self.held_step = None;
            return;
        }
        let now = std::time::Instant::now();
        let last = *self.held_step.get_or_insert(now);
        let passed = now.duration_since(last);
        if passed >= STEP {
            self.held_step = Some(now);
            let seconds = passed.as_secs_f32().min(0.1);
            let (scale, _) = main_screen::fit(self.camera.viewport);
            let before = self.camera;
            for (_, way) in self.held.clone() {
                let turn = |back| if back { -1.0 } else { 1.0 } * TURN_RATE * seconds;
                match way {
                    MapMove::Zoom { out } => self.camera.zoom_by(zoom_step(out, seconds)),
                    MapMove::Turn { back } => self.camera.turn_by(turn(back), 0.0),
                    MapMove::Tilt { back } => self.camera.turn_by(0.0, turn(back)),
                    MapMove::Scroll(way) => {
                        let speed = self.hud.settings.map_scroll_speed;
                        let zoom = self.camera.zoom / scale;
                        let by = moo3_client::cursors::scroll_speed(speed, zoom) * seconds;
                        self.scroll(way, by);
                    }
                }
            }
            if self.camera != before {
                self.moved_map();
            }
        }
        wake_by(event_loop, self.held_step.unwrap_or(now) + STEP);
    }

    /// The pointer at `p` with the left button held: whether it drags a
    /// spending slider's thumb.
    fn budget_drag(&mut self, p: [f32; 2]) -> bool {
        let (state, queued) = (self.session.view(), self.session.queued());
        let player = self.session.player;
        let drags = self.hud.budget_drag(p, state, player, queued);
        for order in self.hud.ground_orders.drain(..) {
            self.session.queue(order);
        }
        drags
    }

    /// Queues what the budget tab orders as it opens or closes, or as the
    /// turn `ends` with it open.
    fn budget_orders(&mut self, ends: bool) {
        // Not while the turn is being played: these are the next one's.
        if self.session.playing() {
            return;
        }
        let (state, queued) = (self.session.view(), self.session.queued());
        let player = self.session.player;
        for order in self.hud.budget_orders(state, player, queued, ends) {
            self.session.queue(order);
        }
    }

    /// What the left button is held down on that goes on, and its waits.
    fn holds(&self) -> Option<(Holds, Waits)> {
        let waits = |wait: &dyn Fn(bool) -> Option<std::time::Duration>| {
            Some(Waits::new(wait(true)?, wait(false)?))
        };
        if let Some(w) = self
            .hud
            .tech_held
            .and_then(|h| waits(&|first| h.wait(first)))
        {
            return Some((Holds::Slider, w));
        }
        if let Some(w) = waits(&|first| self.hud.budget_sliders.wait(first)) {
            return Some((Holds::Slider, w));
        }
        if !self.front_held {
            return None;
        }
        let ms = std::time::Duration::from_millis;
        if let Some(w) = waits(&|first| self.hud.planet.repeats(first).map(ms)) {
            return Some((Holds::Funds, w));
        }
        if design_panels::holding(&self.hud.new_design) {
            let [first, step] = design_panels::HELD_WAITS;
            return Some((Holds::Count, Waits::new(first, step)));
        }
        let button = self.held_button.as_ref()?;
        Some((Holds::Button, button.waits()))
    }

    /// Makes the steps that what is held down is due ([`moo3_client::held`]),
    /// and gives when the next one is.
    fn hold(&mut self, event_loop: &ActiveEventLoop) -> Option<std::time::Instant> {
        let Some((on, waits)) = self.holds() else {
            self.held_clock.stop();
            return None;
        };
        if on == Holds::Button {
            return self.hold_button(waits, event_loop);
        }
        let player = self.session.player;
        if on == Holds::Count {
            // Off the arrow it makes none, and back on it the first wait
            // starts again (`0x6fff80`).
            let (state, queued) = (self.session.view(), self.session.queued());
            if !self.hud.on_held_count(self.cursor, state, player, queued) {
                self.held_clock.stop();
                self.pressed_when = None;
                return None;
            }
        }
        let now = std::time::Instant::now();
        // From the press, not from here: showing it has taken a while.
        let pressed = self.pressed_when.unwrap_or(now);
        let (due, next) = self.held_clock.due(pressed, waits, now);
        for _ in 0..due {
            let (state, queued) = (self.session.view(), self.session.queued());
            match on {
                Holds::Slider => {
                    self.hud.school_again(self.cursor, state, player, queued);
                    self.hud.budget_again(self.cursor, state, player, queued);
                    for order in self.hud.ground_orders.drain(..) {
                        self.session.queue(order);
                    }
                }
                Holds::Funds => {
                    let order = self.hud.planet_again(self.cursor, state, player, queued);
                    self.planet_orders(order);
                }
                Holds::Count => design_panels::held_step(&mut self.hud.new_design),
                Holds::Button => {}
            }
        }
        if due > 0 {
            self.refresh();
        }
        Some(next)
    }

    /// The same for a button: each step is another click on it. It ends for
    /// good once the button is not what the pointer pressed any more.
    fn hold_button(
        &mut self,
        waits: Waits,
        event_loop: &ActiveEventLoop,
    ) -> Option<std::time::Instant> {
        if self.frame.is_stale() {
            self.refresh();
        }
        let now = std::time::Instant::now();
        let stays = self.held_on.as_ref() == Some(&self.button_on());
        let mut button = self.held_button.take().filter(|_| stays)?;
        let pressed = self.pressed_when.unwrap_or(now);
        let (at, steps, next) = match button.now(self.cursor) {
            Held::Gone => {
                self.held_clock.stop();
                return None;
            }
            Held::Rests => {
                self.held_button = Some(button);
                return None;
            }
            Held::Left(at) => {
                self.held_clock.set(now + waits.first);
                (at, 1, now + waits.first)
            }
            Held::Goes(at) => {
                let (due, mut next) = self.held_clock.due(pressed, waits, now);
                if button.is_track() && due > 0 {
                    // After a rest it does not catch up.
                    next = now + waits.step;
                    self.held_clock.set(next);
                }
                (at, button.at_once(due), next)
            }
        };
        self.held_button = Some(button);
        for _ in 0..steps {
            if !self.click_again(at, event_loop) {
                self.held_button = None;
                return None;
            }
        }
        if steps > 0 {
            self.refresh();
        }
        Some(next)
    }

    /// The left button's press once more, at `p`, for a button held down:
    /// with no sound, and nothing else taken in hand. Whether it was used.
    fn click_again(&mut self, p: [f32; 2], event_loop: &ActiveEventLoop) -> bool {
        let panel = self.hud.panel_held.take();
        self.hud.double = false;
        let (state, queued) = (self.session.view(), self.session.queued());
        let player = self.session.player;
        let (used, order) = self.hud.click(p, false, state, player, queued);
        self.hud.panel_held = panel;
        moo3_client::screen::take_pressed();
        self.clicked(order, event_loop);
        self.hud.sounds.clear();
        used
    }

    /// Gives the orders of a press that `order` came from, and does what
    /// else it asked for. Whether that leaves nothing more to do.
    fn clicked(&mut self, order: Option<Command>, event_loop: &ActiveEventLoop) -> bool {
        self.planet_orders(order);
        self.send_missions();
        self.send_chat();
        if !self.hud.save_acts.is_empty() {
            self.save_acts();
            return true;
        }
        if let Some(done) = self.hud.options_done.take() {
            self.options_done(done);
            return true;
        }
        if let Some(act) = self.hud.front_act.take() {
            self.front_act(act, event_loop);
            return true;
        }
        if self.hud.front.is_none() && self.hud.setup.is_some() {
            self.setup_actions(event_loop);
            return true;
        }
        false
    }

    /// Where a held button is: it ends when any of this changes.
    fn button_on(&self) -> ButtonOn {
        ButtonOn {
            screen: self.hud.open.clone(),
            front: self.hud.front.as_ref().map(std::mem::discriminant),
            setup: self.hud.setup.is_some(),
            note: self.hud.notes.showing().map(|n| n.number),
            turn: self.session.state.turn,
            playing: self.session.playing() || self.movie.is_some(),
        }
    }

    /// Tells the session of a planet a screen has loaded, which goes before
    /// any order from it.
    fn load_planet(&mut self) {
        if let Some((star, orbit)) = self.hud.planet_loads() {
            if let Ok(star) = u32::try_from(star) {
                self.session.planet_loaded(moo3_core::StarId(star), orbit);
            }
        }
    }

    /// Gives the orders the planet screen asked for, and takes back those
    /// they replace.
    fn planet_orders(&mut self, order: Option<Command>) {
        for old in self.hud.withdrawn.drain(..) {
            self.session.withdraw(&old);
        }
        let more = self.hud.ground_orders.drain(..);
        for order in order.into_iter().chain(more) {
            self.session.queue(order);
        }
    }

    /// Scrolls the map while the pointer is at the window's edge.
    fn scroll_at_edge(&mut self, event_loop: &ActiveEventLoop) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(16);
        let Some(way) = self.at_edge() else {
            self.edge_step = None;
            return;
        };
        let now = std::time::Instant::now();
        let last = *self.edge_step.get_or_insert(now);
        let passed = now.duration_since(last);
        if passed >= STEP {
            self.edge_step = Some(now);
            let (scale, _) = main_screen::fit(self.camera.viewport);
            let speed = self.hud.settings.map_scroll_speed;
            let by = moo3_client::cursors::scroll_speed(speed, self.camera.zoom / scale)
                * passed.as_secs_f32().min(0.1);
            let before = self.camera.center;
            self.scroll(way, by);
            if self.camera.center != before {
                self.moved_map();
            }
        }
        wake_by(event_loop, self.edge_step.unwrap_or(now) + STEP);
    }

    /// Gives the window the cursor for what the pointer is on, and moves
    /// an animated one on.
    fn show_pointer(&mut self, event_loop: &ActiveEventLoop) {
        use moo3_client::cursors::{pick, Now, Pointer, Shape};
        let Some(window) = self.window.clone() else {
            return;
        };
        let what = pick(Now {
            movie: self.movie.is_some(),
            waiting: self.waits(),
            dragging: self.panning,
            over_text: moo3_client::screen::types_under(self.cursor),
            edge: self.at_edge(),
        });
        // CURSOR: System, or the game's own.
        let own = self.hud.settings.lists[CURSOR_LIST] != 0;
        let (scale, _) = main_screen::fit(self.camera.viewport);
        let times = (scale.floor() as u32).clamp(1, 4);
        if self.pointers.times != times {
            self.pointers = Pointers {
                times,
                ..Pointers::default()
            };
        }
        let now = std::time::Instant::now();
        let new = self.pointers.showing != Some((what, own));
        if new {
            self.pointers.showing = Some((what, own));
            self.pointers.since = Some(now);
        }
        let kind = match what {
            Pointer::Game(kind) => kind,
            _ => {
                if new {
                    window.set_cursor_visible(what != Pointer::Hidden);
                    window.set_cursor(winit::window::CursorIcon::Text);
                }
                return;
            }
        };
        let found = self.pointers.made.iter().position(|(k, _)| *k == kind);
        let at = match (found, &self.cursors) {
            (Some(i), _) => Some(i),
            (None, Some(dir)) if own => {
                let made = Shape::load(dir, kind, times).and_then(|s| {
                    let [x, y] = s.point.map(|v| v as u16);
                    let frames = s.frames.iter().map(|f| {
                        let (w, h) = (f.width as u16, f.height as u16);
                        let source =
                            winit::window::CustomCursor::from_rgba(f.rgba.clone(), w, h, x, y)
                                .map_err(|e| e.to_string())?;
                        Ok(event_loop.create_custom_cursor(source))
                    });
                    let frames = frames.collect::<Result<Vec<_>, String>>()?;
                    Ok((s, frames))
                });
                let made = made.map_err(|e| eprintln!("error: cursor: {e}")).ok();
                self.pointers.made.push((kind, made));
                Some(self.pointers.made.len() - 1)
            }
            _ => None,
        };
        let made = at.filter(|_| own).and_then(|i| {
            let (_, made) = self.pointers.made.get(i)?;
            made.as_ref()
        });
        let Some((shape, frames)) = made else {
            if new {
                window.set_cursor_visible(true);
                window.set_cursor(system_pointer(kind));
            }
            return;
        };
        let since = self.pointers.since.unwrap_or(now);
        let (frame, next) = shape.at(now.duration_since(since));
        if new || frame != self.pointers.frame {
            if let Some(c) = frames.get(frame) {
                window.set_cursor(c.clone());
            }
            self.pointers.frame = frame;
        }
        if new {
            window.set_cursor_visible(true);
        }
        if let Some(next) = next {
            wake_by(event_loop, now + next);
        }
    }

    /// While a 3D model shows, draw it a little further round every
    /// fifteenth of a second.
    fn turn_models(&mut self, event_loop: &ActiveEventLoop) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(66);
        if self.movie.is_some() || !self.hud.assets.as_ref().is_some_and(|a| a.turning) {
            self.model_step = None;
            return;
        }
        let now = std::time::Instant::now();
        let last = *self.model_step.get_or_insert(now);
        let passed = now.duration_since(last);
        if passed >= STEP {
            self.model_step = Some(now);
            if let Some(a) = &mut self.hud.assets {
                a.model_time += passed.as_secs_f32().min(1.0);
            }
            self.refresh_soon();
        }
        let next = self.model_step.unwrap_or(now) + STEP;
        // Another part of the window may want to wake sooner.
        let sooner = match event_loop.control_flow() {
            winit::event_loop::ControlFlow::WaitUntil(t) if t > now => t.min(next),
            winit::event_loop::ControlFlow::Poll => return,
            _ => next,
        };
        event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(sooner));
    }

    /// While a planet is attacked on the screen, turn it, burn it and
    /// count its people down.
    fn play_siege(&mut self, event_loop: &ActiveEventLoop) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(40);
        self.hud.ready_siege(self.session.view());
        let cues = std::mem::take(&mut self.hud.siege_cues);
        if let Some(a) = &self.audio {
            cues.into_iter().for_each(|c| a.scene(c));
        }
        if self.hud.besieged().is_none() {
            self.siege_step = None;
            return;
        }
        let now = std::time::Instant::now();
        let last = *self.siege_step.get_or_insert(now);
        let passed = now.duration_since(last);
        if passed >= STEP {
            self.siege_step = Some(now);
            if self.hud.advance_siege(passed.as_secs_f32().min(0.25)) {
                self.refresh();
            }
        }
        wake_by(event_loop, self.siege_step.unwrap_or(now) + STEP);
    }

    /// Move the battle being watched on and draw it, twenty-five times a
    /// second.
    fn play_battle(&mut self, event_loop: &ActiveEventLoop) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(40);
        let Some(view) = &mut self.hud.battle else {
            self.battle_step = None;
            self.battle_drag = None;
            return;
        };
        let now = std::time::Instant::now();
        let last = *self.battle_step.get_or_insert(now);
        let passed = now.duration_since(last);
        if passed >= STEP {
            self.battle_step = Some(now);
            let was = view.time;
            view.advance(passed.as_secs_f32().min(0.25));
            if let Some(a) = &self.audio {
                for s in view.sounds(was, view.time, a.effects(), self.session.player) {
                    a.play_combat(&s, &mut view.crowd, view.time);
                }
            }
            if view.finished() {
                self.hud.close_battle();
            }
            self.refresh();
        }
        let next = self.battle_step.unwrap_or(now) + STEP;
        event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(next));
    }

    /// The ground battle the player led plays its radio report in its
    /// window: a line at a time, each as long as its voice.
    fn play_ground_report(&mut self, event_loop: &ActiveEventLoop) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(100);
        let audio = self.audio.as_ref();
        let state = self.session.view();
        let Some(window) = self.hud.ground.as_mut().filter(|w| w.report().is_some()) else {
            self.report_step = None;
            return;
        };
        let shown = window.moving(state);
        let Some(report) = window.report_mut() else {
            return;
        };
        let now = std::time::Instant::now();
        let last = *self.report_step.get_or_insert(now);
        self.report_step = Some(now);
        let passed = now.duration_since(last).as_secs_f32();
        let was_over = report.over();
        let started = report.advance(passed, |t| audio.and_then(|a| a.voice_length(t)));
        if let Some(a) = audio {
            for t in &started {
                a.play_voice(t);
            }
        }
        let playing = !report.over();
        let ended = !playing && !was_over;
        let moved = window.moving(state) != shown;
        if ended {
            // The battle's noise ends with it (`0x43ff70`).
            let quiet = moo3_client::mixer::Cue::Fade(0.5);
            self.hud.siege_cues.push(quiet);
        }
        // Another line, or the account that follows the last, or the units
        // and the map as they count down (`0x43ff70`).
        if ended || moved || !started.is_empty() {
            self.refresh();
        }
        if playing {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(now + STEP));
        }
    }

    /// The mouse and the keys while a battle is watched: true when they
    /// are its.
    fn battle_input(&mut self, event: &WindowEvent) -> bool {
        let Some(view) = &mut self.hud.battle else {
            return false;
        };
        let (scale, _) = main_screen::fit(self.camera.viewport);
        let mut click = None;
        let mut key = None;
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let now = [position.x as f32, position.y as f32];
                let by = [0, 1].map(|i| (now[i] - self.cursor[i]) / scale);
                match self.battle_drag {
                    Some(MouseButton::Left) => view.pan(by),
                    Some(_) => view.orbit(by),
                    None => view.hover = view.piece_at(now, self.camera.viewport, scale),
                }
                self.cursor = now;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed;
                self.battle_drag = down.then_some(*button);
                match (down, button) {
                    (true, MouseButton::Left) => self.battle_press = Some(self.cursor),
                    (false, MouseButton::Left) => {
                        let from = self.battle_press.take().unwrap_or([f32::MAX; 2]);
                        let moved = (from[0] - self.cursor[0]).hypot(from[1] - self.cursor[1]);
                        if moved < 5.0 {
                            click = Some(self.cursor);
                        }
                    }
                    // A right click lets an order that waits go.
                    (true, MouseButton::Right) => view.aim = None,
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 50.0,
                };
                view.zoom_by(1.15_f32.powf(steps));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && !event.repeat {
                    match event.logical_key {
                        Key::Named(NamedKey::Space) => view.paused = !view.paused,
                        Key::Named(NamedKey::Home) => view.restart(),
                        Key::Named(NamedKey::Escape) => {
                            self.hud.close_battle();
                            self.refresh();
                        }
                        Key::Named(NamedKey::Tab) => key = Some('\t'),
                        Key::Character(ref c) => key = c.chars().next(),
                        _ => {}
                    }
                }
            }
            _ => return false,
        }
        if let Some(at) = click {
            self.battle_click(at);
        }
        if let Some(k) = key {
            self.battle_key(k.to_ascii_lowercase());
        }
        true
    }

    /// What the player may lead in the battle shown: their empire, and
    /// their task forces there now.
    fn battle_lead(&self) -> Option<(EmpireId, Vec<usize>)> {
        let me = self.session.player?;
        let view = self.hud.battle.as_ref()?;
        let leads = self.hud.battle_panel(Some(me)) && view.moment().is_some();
        leads.then(|| (me, view.pieces_of(&[me])))
    }

    /// A click in the battle: on the command panel, or on the field to
    /// pick a task force or give a waiting order its place or enemy.
    fn battle_click(&mut self, pixel: [f32; 2]) {
        use moo3_client::battle_view::{Aim, Order};
        let Some(me) = self.session.player else {
            return;
        };
        let window = self.camera.viewport;
        let (scale, at) = main_screen::fit(window);
        let q = [(pixel[0] - at[0]) / scale, (pixel[1] - at[1]) / scale];
        let up = self.hud.settings.control_shelf_up;
        let panel =
            self.hud.battle_panel(Some(me)) && battle_panel::hit(&self.hud.all, up, q).is_some();
        let waits = self.hud.battle.as_ref().is_some_and(|v| v.aim.is_some());
        if panel || !waits || self.battle_lead().is_none() {
            match self.hud.battle_pick(me, pixel, window) {
                Some(k) => self.battle_key(k),
                None => self.refresh(),
            }
            return;
        }
        let Some(view) = &mut self.hud.battle else {
            return;
        };
        let under = view.piece_at(pixel, window, scale);
        let order = match (view.aim, view.selected) {
            (Some(aim @ (Aim::Move | Aim::Patrol)), Some(p)) => {
                let edge = moo3_sim::battle_map::EDGE as f32;
                let to = view.ground_at(pixel, window, scale);
                let to = to.map(|v| v.clamp(-edge, edge).round() as i64);
                let order = if aim == Aim::Move {
                    Order::Move(to)
                } else {
                    Order::Patrol(to)
                };
                Some((vec![p], order))
            }
            (Some(Aim::Attack), Some(p)) => {
                let enemy = under.filter(|&e| view.side_of(e) != view.side_of(p));
                enemy
                    .and_then(|e| view.party(e))
                    .map(|e| (vec![p], Order::Attack(e)))
            }
            _ => None,
        };
        if let Some((pieces, order)) = order {
            view.aim = None;
            self.battle_order(&pieces, order);
        }
        self.refresh();
    }

    /// The command keys: (M)ove, (A)ttack, (P)atrol, (H)alt, (R)etreat,
    /// G for the general retreat and Tab for the next task force. The
    /// panel's buttons come here too.
    fn battle_key(&mut self, key: char) {
        use moo3_client::battle_view::{Aim, Order};
        let Some((_, mine)) = self.battle_lead() else {
            return;
        };
        let Some(view) = &mut self.hud.battle else {
            return;
        };
        let selected = view.selected.filter(|p| mine.contains(p));
        let order = match (key, selected) {
            ('\t', _) => {
                let next = selected.and_then(|p| mine.iter().position(|&q| q == p));
                view.selected = mine.get(next.map_or(0, |i| (i + 1) % mine.len())).copied();
                view.aim = None;
                None
            }
            ('m', Some(_)) => {
                view.aim = Some(Aim::Move);
                None
            }
            ('a', Some(_)) => {
                view.aim = Some(Aim::Attack);
                None
            }
            ('p', Some(_)) => {
                view.aim = Some(Aim::Patrol);
                None
            }
            ('h', Some(p)) => Some((vec![p], Order::Halt)),
            ('r', Some(p)) => Some((vec![p], Order::Retreat)),
            ('g', _) => Some((mine, Order::Retreat)),
            _ => None,
        };
        if let Some((pieces, order)) = order {
            view.aim = None;
            self.battle_order(&pieces, order);
        }
        self.refresh();
    }

    /// Give an order to some of the player's task forces now, and play the
    /// turn again with it; the battle goes on from here as it now turns
    /// out.
    fn battle_order(&mut self, pieces: &[usize], order: moo3_client::battle_view::Order) {
        let Some(view) = &self.hud.battle else {
            return;
        };
        let (Some(at), star) = (view.moment(), view.star()) else {
            return;
        };
        let orders: Vec<Command> = pieces
            .iter()
            .filter_map(|&p| view.party(p))
            .map(|who| Command::BattleOrder {
                star,
                at,
                who,
                order,
            })
            .collect();
        if orders.is_empty() {
            return;
        }
        // Over the network the orders go to every machine, and the turn
        // comes back as it then turns out.
        if let (Some(net), Some(fight)) = (&self.net, &self.fight) {
            if !fight.done {
                net.battle(orders);
            }
            return;
        }
        let Some((_, report)) = self.session.replay_turn(orders) else {
            return;
        };
        self.autosave();
        self.show_turn(&report);
    }

    /// A mission chosen in the scheduler: the turn played again with it,
    /// here or, over the network, on every machine (the host lets it
    /// through only for a battle no other person is in).
    fn send_missions(&mut self) {
        let missions = std::mem::take(&mut self.hud.mission_out);
        if missions.is_empty() {
            return;
        }
        if let (Some(net), Some(fight)) = (&self.net, &self.fight) {
            if !fight.done {
                net.battle(missions);
            }
            return;
        }
        if let Some((_, report)) = self.session.replay_turn(missions) {
            self.autosave();
            self.show_turn(&report);
        }
    }

    /// The turn as it now turns out, without closing what is open: the
    /// battle watched goes on from where it was in the battle as it now
    /// goes.
    fn show_turn(&mut self, report: &TurnReport) {
        self.hud.turn_again(&self.session, report);
    }

    /// A network turn's battles (plan 4.8): show each new outcome, take the
    /// player through the phases with everyone else, and tell the host what
    /// they do.
    fn poll_fight(&mut self) {
        use moo3_client::net::BattleEvent;
        use moo3_net::{BattleNews, BattleStep};
        let events = self.net.as_ref().map(|n| n.battle_events());
        for e in events.unwrap_or_default() {
            match e {
                // A new host starts them again.
                BattleEvent::Begin => {
                    self.fight = None;
                    self.hud.leave_battles();
                    self.hud.waiting = true;
                }
                BattleEvent::Shown(f) => {
                    let (before, after, report) = *f;
                    self.session.state = after;
                    self.show_turn(&report);
                    if self.fight.is_none() {
                        let settings = self.session.record.as_ref().map(|r| &r.start.settings);
                        self.hud.phase = moo3_client::scheduler::Phase {
                            me: self.session.player,
                            timer: self.session.state.fleets.combat_timer,
                            combats: settings.map_or(moo3_net::Settings::COMBATS, |s| s.combats),
                            ..Default::default()
                        };
                        self.hud.shared = true;
                        self.hud.invasion.shared = true;
                        self.hud.enter_phase(0);
                        self.fight = Some(Fight {
                            before,
                            phase: 0,
                            done: false,
                        });
                    }
                }
                BattleEvent::News(BattleNews::PhaseOver) => {
                    if let Some(fight) = &mut self.fight {
                        fight.phase += 1;
                        fight.done = false;
                        self.hud.enter_phase(fight.phase);
                    }
                }
                BattleEvent::News(news) => {
                    if self.fight.as_ref().is_some_and(|f| !f.done) {
                        self.hud.battle_news(&news, self.session.view());
                    }
                }
            }
            self.refresh();
        }
        let (Some(net), Some(fight)) = (&self.net, &mut self.fight) else {
            return;
        };
        if fight.done {
            return;
        }
        let missions = std::mem::take(&mut self.hud.mission_out);
        if !missions.is_empty() {
            net.battle(missions);
        }
        for step in std::mem::take(&mut self.hud.steps_out) {
            net.battle_step(step);
        }
        if !self.hud.at_phase(fight.phase) {
            // After the last the turn is checked, and the panel stays.
            if fight.phase < moo3_net::PHASES {
                net.battle_step(BattleStep::Done);
            }
            fight.done = true;
            self.hud.waiting = true;
            self.refresh();
        }
    }

    /// The movie's last picture over black, filling the window.
    fn movie_pictures(&self) -> Vec<Placed> {
        let screen = self.camera.viewport;
        let mut black = Image::new(1, 1);
        black.rgba[3] = 255;
        let mut out = vec![Placed {
            image: black,
            at: [0.0, 0.0],
            size: screen,
        }];
        if let Some(p) = &self.movie_picture {
            let (at, size) = moo3_client::movie::fit(p.width, p.height, screen);
            out.push(Placed {
                image: p.clone(),
                at,
                size,
            });
        }
        out
    }

    /// Start the next movie that opens, or go back to the game.
    fn next_movie(&mut self) {
        self.stop_movie();
        if let Some(dir) = &self.movie_from {
            let next = moo3_client::movie::next_of(&mut self.movies, |name| {
                moo3_client::movie::Movie::open(&dir.join(name))
                    .map_err(|e| eprintln!("movie {name}: {e}"))
                    .ok()
            });
            self.movie = next.map(|m| (m, std::time::Instant::now(), None));
        }
        self.refresh();
    }

    fn stop_movie(&mut self) {
        if self.movie.take().is_some() {
            if let Some(a) = &self.audio {
                a.movie(None);
            }
        }
        self.movie_picture = None;
    }

    /// Queue `names` and play them, when movies can play.
    fn play_movies(&mut self, names: &[&'static str]) {
        if self.movie_from.is_none() || !self.hud.settings.cinematics {
            return;
        }
        self.movies.extend(names);
        if self.movie.is_none() {
            self.next_movie();
        }
    }

    /// After a turn: the ending's movie and the end game screen once the
    /// game is decided for this player (won, lost, or their empire gone).
    fn ending_movie(&mut self, before: &GameState) {
        // The turn's own movie first: the original plays it as the turn
        // ends (the senate convening, an Antaran X artifact).
        if let Some(name) = self.hud.turn_movie.take() {
            self.play_movies(&[name]);
        }
        let Some(me) = self.session.player else {
            return;
        };
        use moo3_client::end_game::Ending;
        let now = &self.session.state.victory;
        let Some(ending) = Ending::of(&before.victory, now, me) else {
            return;
        };
        self.play_movies(&[ending.movie()]);
        self.hud
            .open_end_game(ending, before, self.session.view(), me);
        // A fallen player leaves a network game at once (`0x4b9970`); the
        // others play on.
        if matches!(ending, Ending::Fallen(_)) {
            self.hud.game_left = true;
        }
        self.refresh();
    }

    /// Move the movie on: its sound starts with its clock (waiting for
    /// the first picture, and up to two seconds for the sound to decode), and pictures follow the clock.
    fn poll_movie(&mut self, event_loop: &ActiveEventLoop) {
        let Some((movie, opened, started)) = &mut self.movie else {
            return;
        };
        let now = std::time::Instant::now();
        let start = match *started {
            Some(t) => t,
            None => {
                let waited = now.duration_since(*opened).as_secs();
                // The picture first: the sound is given only once.
                let dark = !movie.ready() && waited < 10;
                let sound = if dark { None } else { movie.sound() };
                if dark || (sound.is_none() && movie.sound_pending() && waited < 2) {
                    event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                        now + std::time::Duration::from_millis(10),
                    ));
                    return;
                }
                if let Some(a) = &self.audio {
                    a.movie(sound);
                }
                *started = Some(now);
                now
            }
        };
        let t = now.duration_since(start).as_secs_f64();
        if let Some(p) = movie.picture(t) {
            self.movie_picture = Some(p);
            let pictures = self.movie_pictures();
            self.frame.show(pictures, false);
            self.redraw();
        }
        if self.movie.as_ref().is_some_and(|(m, _, _)| m.finished()) {
            self.next_movie();
            return;
        }
        event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
            now + std::time::Duration::from_millis(8),
        ));
    }

    /// The player chose race `choice` with these race picks (RACE
    /// PICKS) or none: on to START NEW GAME, or in a network game, told to
    /// the host.
    fn race_chosen(
        &mut self,
        choice: u8,
        name: String,
        banner: moo3_sim::empire::Banner,
        picks: Option<Vec<u32>>,
    ) {
        self.hud.race_picks = picks.clone().map(|p| (choice, p));
        let hosting = self.hud.setup.as_ref().is_some_and(|s| s.hosting);
        match &self.lobby {
            // A network game's guest tells the host and waits; the host
            // goes on to set the game up, as in the original (`0x4244c0`).
            Some(l) => {
                l.order(moo3_client::net::LobbyOrder::Race {
                    choice,
                    name: name.clone(),
                    banner,
                    picks,
                });
                if hosting {
                    self.hud.open_new_game(choice, &name);
                    if let Some(Front::NewGame(s)) = self.hud.front.take() {
                        self.hud.front = Some(Front::NewGame(Box::new(s.networked())));
                    }
                } else {
                    self.hud.front = None;
                    if let Some(s) = &mut self.hud.setup {
                        s.say("Waiting for the host to start the game.");
                    }
                }
            }
            None => self.hud.open_new_game(choice, &name),
        }
    }

    /// Carry out what the main menu or CHOOSE PLAYER RACE asked for.
    fn front_act(&mut self, act: FrontAct, event_loop: &ActiveEventLoop) {
        use moo3_client::choose_race::Done;
        use moo3_client::menu::Choice;
        use moo3_client::net::LobbyOrder;
        use moo3_client::new_game;
        match act {
            FrontAct::Menu(Choice::NewGame) => self.hud.open_race_screen(0, ""),
            FrontAct::Menu(Choice::QuickGame) => {
                if let Some((choice, name)) = self.hud.quick_game() {
                    let choices = self.hud.game_choices.clone();
                    self.start_game(choice, &name, &choices);
                }
            }
            FrontAct::Menu(Choice::LoadGame) => {
                use moo3_client::saves::{self, Mode, Panel};
                self.hud.saves = Some(
                    Panel::open(Mode::Load, saves::dir(), "")
                        .with_originals(self.hud.originals.clone()),
                );
            }
            FrontAct::Menu(Choice::Options) => {
                self.hud.options = Some(
                    moo3_client::options::Screen::new(&self.hud.settings)
                        .with_names(self.hud.strings.as_ref()),
                );
            }
            FrontAct::Menu(Choice::MultiPlayer) => {
                self.hud.front = None;
                self.hud.setup = Some(setup_screen(&self.host.name));
            }
            FrontAct::Menu(Choice::Credits) => {
                self.hud.front = Some(Front::Credits(std::time::Instant::now()));
                if let Some(a) = &self.audio {
                    a.music(moo3_client::credits::MUSIC);
                }
            }
            FrontAct::EndGame => {
                self.hud.leave_end();
                if let Some(a) = &self.audio {
                    a.music(audio::MAP_MUSIC);
                }
            }
            FrontAct::Credits(moo3_client::credits::Done::MainMenu) => {
                self.hud.front = Some(Front::Menu);
                if let Some(a) = &self.audio {
                    a.music(audio::MAP_MUSIC);
                }
            }
            FrontAct::Credits(moo3_client::credits::Done::Quit) => {
                event_loop.exit();
                return;
            }
            FrontAct::Menu(Choice::Quit) => {
                event_loop.exit();
                return;
            }
            // In a network game, leaving these screens leaves the game.
            FrontAct::Race(Done::Back) | FrontAct::NewGame(new_game::Done::Back)
                if self.lobby.is_some() =>
            {
                self.leave_lobby("Left the game.");
            }
            FrontAct::Race(Done::Back) => self.hud.front = Some(Front::Menu),
            FrontAct::Race(Done::Customize {
                choice,
                name,
                banner,
            }) => {
                self.hud.banner = banner;
                self.hud.open_race_picks(choice, &name);
            }
            FrontAct::RacePicks(_) if self.hud.picks_in_game => {
                // Opened from GAME MENU: back to the game, the race as it is.
                self.hud.picks_in_game = false;
                self.hud.front = None;
            }
            FrontAct::RacePicks(moo3_client::race_picks::Done::Back) => {
                if let Some(Front::RacePicks(s)) = self.hud.front.clone() {
                    let networked = self.lobby.is_some();
                    self.hud
                        .open_race_screen_for(s.card.choice, &s.name.text, networked);
                }
            }
            FrontAct::RacePicks(moo3_client::race_picks::Done::Confirm) => {
                if let Some(Front::RacePicks(s)) = self.hud.front.clone() {
                    let name = s.name.text.trim().to_owned();
                    let picks = Some(s.picks.clone());
                    self.race_chosen(s.card.choice, name, self.hud.banner, picks);
                }
            }
            FrontAct::Race(Done::Choose {
                choice,
                name,
                banner,
            }) => {
                self.hud.banner = banner;
                // CHOOSE RACE takes the race as it is.
                self.race_chosen(choice, name, banner, None);
            }
            FrontAct::NewGame(new_game::Done::Back) => self.hud.front = Some(Front::Menu),
            FrontAct::NewGame(new_game::Done::ChangeRace) => {
                if let Some(Front::NewGame(s)) = self.hud.front.clone() {
                    let multiplayer = self.lobby.is_some();
                    self.hud
                        .open_race_screen_for(s.race.choice, &s.name, multiplayer);
                }
            }
            FrontAct::NewGame(new_game::Done::Start) => {
                let Some(Front::NewGame(s)) = self.hud.front.clone() else {
                    return;
                };
                match &self.lobby {
                    Some(l) => {
                        l.order(LobbyOrder::Start {
                            settings: moo3_net::Settings {
                                scheduler: u32::try_from(self.hud.settings.scheduler).ok(),
                                ..s.choices.settings()
                            },
                            computers: s.choices.computers(),
                            races: self.hud.race_list.choices(),
                            senate: self.hud.race_list.senate.clone(),
                        });
                        self.hud.front = None;
                    }
                    None => {
                        // A single-player game remembers its choices
                        // and player for the next, and for QUICK GAME
                        // (`0x454c40`).
                        let mut choices = s.choices.clone();
                        choices.quick = Some(new_game::Quick {
                            race: s.race.choice,
                            name: s.name.clone(),
                            flag: self.hud.banner.flag,
                            colour: self.hud.banner.colour,
                            picks: self.hud.picks_for(s.race.choice),
                        });
                        if let Err(e) = choices.save(&new_game::path()) {
                            eprintln!("moo3-client: {e}");
                        }
                        self.hud.game_choices = choices.clone();
                        self.start_game(s.race.choice, &s.name, &choices)
                    }
                }
            }
        }
        self.refresh();
    }

    /// A new single-player game: the player's empire is the first, of
    /// race `choice`, named `name`.
    fn start_game(&mut self, choice: u8, name: &str, choices: &moo3_client::new_game::Choices) {
        let made = menu_game(
            self.host.install.as_deref(),
            self.host.seeds.next_game(),
            &self.hud.race_list,
            (choice, name, self.hud.banner),
            self.hud.picks_for(choice),
            choices,
        );
        let (state, player, record) = match made {
            Ok(g) => g,
            Err(e) => {
                eprintln!("error: the new game: {e}");
                return;
            }
        };
        self.session = Session::new(state, player);
        self.played();
        self.hud.new_game_notes(Some(&record));
        self.session.keep(record);
        self.hud.list_fleets(self.session.view());
        self.autosave();
        // Auto-run: the computer plays the player's empire up to that turn.
        self.session.auto_run = (choices.auto_run > 1).then_some(choices.auto_run);
        self.net = None;
        self.hud.leave_game();
        self.opening_news();
        self.scene = Scene::build_for(self.session.view(), self.session.player);
        self.open_view();
    }

    /// The SitRep of a game that opens with no turn played.
    fn opening_news(&mut self) {
        let (record, me) = (self.session.record.as_ref(), self.session.player);
        self.hud.saved_sitrep(record, None, self.session.view(), me);
    }

    /// Saves the turn the game is at by itself.
    fn autosave(&self) {
        autosave(self.autosaves.as_deref(), &self.session, &self.hud.notes);
    }

    /// A game is being played: remember the person's race for the main
    /// menu.
    fn played(&mut self) {
        // Shares moved in the game before are not this one's.
        self.hud.tech_shares = None;
        let race = self
            .session
            .player
            .and_then(|p| self.session.state.empire(p))
            .map(|e| e.race);
        if let Some(race) = race {
            self.hud.remember_race(race);
        }
        // Empire slots count from 1 (0 is the New Orions).
        self.hud.game_picks = self.session.player.and_then(|p| {
            let setups = &self.session.record.as_ref()?.start.empires;
            setups.get((p.0 as usize).checked_sub(1)?)?.picks.clone()
        });
    }

    /// Leave the network game being set up, back on the setup screen.
    fn leave_lobby(&mut self, why: &str) {
        self.lobby = None;
        self.hud.front = None;
        if let Some(s) = &mut self.hud.setup {
            s.hosting = false;
            s.joining = false;
            s.say(why);
        }
    }

    /// Carry out what the setup screen's clicks and keys asked for.
    fn setup_actions(&mut self, event_loop: &ActiveEventLoop) {
        use moo3_client::net::{host_lobby, join_lobby, HostAt, JoinAt, LobbyOrder, Room};
        use moo3_client::setup::{Action, Connect, Listed};
        let actions = std::mem::take(&mut self.hud.setup_actions);
        for action in actions {
            let install = self
                .host
                .install
                .as_deref()
                .map(moo3_data::Install::open)
                .and_then(Result::ok)
                .or_else(|| moo3_data::Install::from_env().and_then(Result::ok));
            let Some(setup) = self.hud.setup.as_mut() else {
                return;
            };
            match action {
                Action::ListSaves => {
                    let originals = self.hud.originals.as_deref();
                    let dir = moo3_client::saves::dir();
                    let saves = moo3_client::saves::list(&dir)
                        .into_iter()
                        .chain(moo3_client::saves::list_autosaves(&dir))
                        .chain(
                            originals
                                .into_iter()
                                .flat_map(moo3_client::saves::list_originals),
                        )
                        .map(|s| (s.name, s.turns))
                        .collect();
                    setup.show_saves(saves);
                }
                Action::Create {
                    name,
                    game,
                    resume,
                    relay,
                } => {
                    let resume = match resume {
                        None => None,
                        Some(n) => {
                            let originals = self.hud.originals.as_deref();
                            match hosted_save(&n, originals, self.host.install.as_deref()) {
                                Ok(save) => Some(save),
                                Err(e) => {
                                    setup.say(e);
                                    continue;
                                }
                            }
                        }
                    };
                    if let Some(relay) = relay {
                        keep_address(setup);
                        setup.say(format!("Opening a room on {relay} ..."));
                        setup.hosting = true;
                        self.lobby = Some(host_lobby(
                            HostAt::Relay(relay),
                            versions(install.as_ref()),
                            self.host.settings.clone(),
                            self.host.seeds.next_game(),
                            name,
                            None,
                            resume,
                        ));
                        continue;
                    }
                    keep_address(setup);
                    match std::net::TcpListener::bind(self.host.at.as_str()) {
                        Ok(listener) => {
                            let lan = setup.connect == Connect::Lan;
                            let listing = lan.then(|| {
                                let info = moo3_net::GameInfo {
                                    protocol: moo3_net::PROTOCOL,
                                    port: listener.local_addr().map_or(0, |a| a.port()),
                                    name: game.clone(),
                                    players: 1,
                                    seats: 0,
                                    started: false,
                                };
                                let (l, failed) =
                                    moo3_net::Listing::open(moo3_net::LISTED_AT, info);
                                if let Some(e) = failed {
                                    setup
                                        .say(format!("LAN players cannot find this game yet: {e}"));
                                }
                                l
                            });
                            let port = listener
                                .local_addr()
                                .map_or(moo3_net::DEFAULT_PORT, |a| a.port());
                            setup.hosted(&game, &self.host.at, port);
                            self.lobby = Some(host_lobby(
                                listener,
                                versions(install.as_ref()),
                                self.host.settings.clone(),
                                self.host.seeds.next_game(),
                                name,
                                listing,
                                resume,
                            ));
                        }
                        Err(e) => setup.say(format!("Cannot host on {}: {e}", self.host.at)),
                    }
                }
                Action::Launch => {
                    if let Some(l) = &self.lobby {
                        l.order(LobbyOrder::Launch);
                    }
                }
                Action::Join { address, name } => {
                    keep_address(setup);
                    setup.say(format!("Joining {address} ..."));
                    setup.joining = true;
                    self.lobby = Some(join_lobby(address, versions(install.as_ref()), name));
                }
                Action::JoinRoom { relay, code, name } => {
                    keep_address(setup);
                    setup.say(format!("Joining room {code} ..."));
                    setup.joining = true;
                    let to = JoinAt::Room(Room { relay, code });
                    self.lobby = Some(join_lobby(to, versions(install.as_ref()), name));
                }
                Action::Refresh => {
                    let found = moo3_net::discover(
                        moo3_net::DEFAULT_PORT,
                        std::time::Duration::from_millis(400),
                    )
                    .unwrap_or_default();
                    setup.games = found
                        .into_iter()
                        .map(|f| Listed {
                            name: f.info.name,
                            address: f.addr.to_string(),
                            // A new game takes as many as come.
                            players: match f.info.seats {
                                n if usize::from(n) >= moo3_sim::empire::MAX_EMPIRES - 1 => {
                                    format!("{} joined", f.info.players)
                                }
                                n => format!("{} of {n}", f.info.players),
                            },
                            playing: f.info.started,
                        })
                        .collect();
                    setup.picked = None;
                    setup.say(format!(
                        "Found {} game(s) on the network.",
                        setup.games.len()
                    ));
                }
                Action::Empire { player, person } => {
                    if let Some(l) = &self.lobby {
                        l.order(LobbyOrder::Empire { player, person });
                    }
                }
                Action::Say(text) => match &self.lobby {
                    Some(l) => l.order(LobbyOrder::Say(text)),
                    None => setup.say("Create or join a game to chat."),
                },
                Action::Back => {
                    keep_address(setup);
                    if self.lobby.take().is_some() {
                        setup.left_game();
                    } else if self.menu_home {
                        // Back to the main menu it came from.
                        self.hud.setup = None;
                        self.hud.front = Some(Front::Menu);
                        break;
                    } else {
                        event_loop.exit();
                        return;
                    }
                }
            }
        }
        self.refresh();
    }

    /// News from the lobby; once the game starts, the setup screen gives
    /// way to it.
    fn poll_lobby(&mut self, event_loop: &ActiveEventLoop) {
        use moo3_client::net::LobbyEvent;
        let Some(lobby) = &self.lobby else {
            return;
        };
        let events = lobby.poll();
        let mut changed = false;
        for e in events {
            changed = true;
            match e {
                LobbyEvent::Line(l) => {
                    if let Some(s) = &mut self.hud.setup {
                        s.say(l);
                    }
                }
                LobbyEvent::Seats(seats) => {
                    if let Some(s) = &mut self.hud.setup {
                        s.players = seats;
                    }
                }
                LobbyEvent::Room(code) => {
                    if let Some(s) = &mut self.hud.setup {
                        s.room_open(&code);
                    }
                }
                LobbyEvent::ChooseRace => {
                    // The player's name, typed on the setup screen.
                    let name = self.hud.setup.as_ref().map(|s| {
                        let field = if s.hosting {
                            &s.player_name
                        } else {
                            &s.your_name
                        };
                        field.text.clone()
                    });
                    self.hud
                        .open_race_screen_for(0, &name.unwrap_or_default(), true);
                }
                LobbyEvent::Failed(why) => {
                    self.lobby = None;
                    if let Some(s) = &mut self.hud.setup {
                        s.hosting = false;
                        s.joining = false;
                        s.say(why);
                    }
                    break;
                }
                LobbyEvent::Started(joined) => {
                    self.lobby = None;
                    let install = self
                        .host
                        .install
                        .as_deref()
                        .map(moo3_data::Install::open)
                        .and_then(Result::ok)
                        .or_else(|| moo3_data::Install::from_env().and_then(Result::ok));
                    let v = versions(install.as_ref());
                    let dir = self.host.install.clone();
                    self.load(move |told| {
                        let made = network_state(&joined, &v, dir.as_deref(), told);
                        Opened::Network(joined, v, Box::new(made))
                    });
                    break;
                }
            }
        }
        if changed {
            self.refresh();
        }
        if self.lobby.is_some() {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(50),
            ));
        }
    }

    /// Opens a game on a thread of its own, so that the window can show how far
    /// it is: a save may take a minute to play again. [`App::poll_loading`]
    /// goes on with it.
    fn load(&mut self, run: impl FnOnce(&dyn Fn(usize, usize)) -> Opened + Send + 'static) {
        let (tell, told) = std::sync::mpsc::channel();
        let run = move || {
            run(&|done, of| {
                let _ = tell.send((done, of));
            })
        };
        let thread = std::thread::Builder::new()
            .name("load".into())
            // As much room as a turn has ([`Session::begin_turn`]).
            .stack_size(16 << 20)
            .spawn(run);
        match thread {
            Ok(run) => {
                self.hud.loading = Some((0, 0));
                self.loading = Some(Loading { told, run });
            }
            Err(e) => eprintln!("error: loading: {e}"),
        }
        self.refresh();
    }

    /// Opens the save at `path` ([`App::load`]).
    fn load_save(&mut self, path: String) {
        let install = self.host.install.clone();
        self.load(move |told| {
            Opened::Save(Box::new(load_game(&path, install.as_deref(), None, told)))
        });
    }

    /// The game [`App::load`] opens: how far it is, and what it opens on once it
    /// is there.
    fn poll_loading(&mut self, event_loop: &ActiveEventLoop) {
        let Some(loading) = &self.loading else {
            return;
        };
        if let Some(far) = loading.told.try_iter().last() {
            self.hud.loading = Some(far);
            self.refresh();
        }
        if !self.loading.as_ref().is_some_and(|l| l.run.is_finished()) {
            let soon = std::time::Instant::now() + std::time::Duration::from_millis(50);
            wake_by(event_loop, soon);
            return;
        }
        self.hud.loading = None;
        let opened = self.loading.take().map(|l| l.run.join());
        // `--load`: with no game behind it, there is nothing to go back to.
        let only = std::mem::take(&mut self.load_only);
        match opened {
            None => {}
            Some(Ok(Opened::Save(made))) => match *made {
                Ok(game) => self.open_save(game),
                Err(e) if only => {
                    self.error = Some(e);
                    event_loop.exit();
                }
                Err(e) => self.not_loaded(&e),
            },
            Some(Ok(Opened::Network(joined, v, made))) => match *made {
                Ok(game) => self.open_network(*joined, v, game),
                Err(e) => {
                    if let Some(s) = &mut self.hud.setup {
                        s.say(format!("The game could not start: {e}"));
                    }
                }
            },
            // The replay's own panic, here where it would have been.
            Some(Err(e)) => std::panic::resume_unwind(e),
        }
        self.refresh();
    }

    fn not_loaded(&mut self, why: &str) {
        eprintln!("error: loading: {why}");
        if let Some(p) = &mut self.hud.saves {
            p.problem = Some("COULD NOT LOAD THAT GAME".to_owned());
        }
    }

    /// The game goes on from a save.
    fn open_save(&mut self, (state, player, record, last): Loaded) {
        self.session = Session::new(state, player);
        self.played();
        self.hud.new_game_notes(Some(&record));
        self.session.keep(record);
        self.hud.list_fleets(self.session.view());
        // A loaded game is played here, not over the network.
        self.net = None;
        let hud = &mut self.hud;
        hud.leave_game();
        hud.saved_sitrep(
            self.session.record.as_ref(),
            last.as_ref(),
            self.session.view(),
            self.session.player,
        );
        self.session.came_from = last.map(|l| l.before);
        hud.galaxy_opens(self.session.view(), self.session.player);
        self.scene = Scene::build_for(self.session.view(), self.session.player);
        if opens_on_home(false, self.map_seen) {
            self.open_view();
        }
    }

    /// The network game set up as `joined` starts, or goes on.
    fn open_network(
        &mut self,
        joined: moo3_client::net::Joined,
        v: moo3_net::Versions,
        (state, me, mut record, before): NetLoaded,
    ) {
        if !record.turns.is_empty() {
            let own = &moo3_client::saves::dir();
            if let Some(n) = moo3_client::saves::notes_seen(own, &record) {
                record.notes = n;
            }
        }
        let install = match &self.host.install {
            Some(dir) => moo3_data::Install::open(dir).ok(),
            None => moo3_data::Install::from_env().and_then(Result::ok),
        };
        let flag = state.empire(me).map_or(1, |e| e.flag);
        use moo3_client::planet_screen::PlanetScreen;
        let hud = Hud::load(install.as_ref(), flag, None);
        let last = std::mem::replace(&mut self.hud, hud);
        self.hud.planet = PlanetScreen::default().viewed_as(&last.planet);
        let successor = moo3_client::net::Successor::new(&joined, v);
        self.net = Some(moo3_client::net::NetTurns::spawn_with(
            joined.role,
            joined.empire,
            &state,
            joined.door,
            Some(successor),
        ));
        self.session = Session::new(state, Some(me));
        self.session.came_from = before;
        self.played();
        self.hud.host_scheduler = Some(scheduler_of(&record));
        self.hud.new_game_notes(Some(&record));
        let new = new_game(&record);
        self.session.keep(record);
        self.hud.list_fleets(self.session.view());
        if new {
            self.autosave();
        }
        self.opening_news();
        self.scene = Scene::build_for(self.session.view(), Some(me));
        if opens_on_home(new, self.map_seen) {
            self.open_view();
        }
    }

    /// The GAME OPTIONS screen closed: keep and use the settings if
    /// confirmed.
    fn options_done(&mut self, done: moo3_client::options::Done) {
        use moo3_client::options::{self, Done};
        self.hud.options = None;
        if let Done::Confirm(o) = done {
            if let Err(e) = o.save(&options::path()) {
                eprintln!("error: saving settings: {e}");
            }
            if let Some(a) = &self.audio {
                a.set_volumes(options::gain(o.ui_volume), options::gain(o.music_volume));
                a.set_combat_volume(options::gain(o.combat_volume));
            }
            // A changed alarm may ring again today (`0x455b70`).
            let s = &self.hud.settings;
            if (s.alarm_hour, s.alarm_minute, s.alarm_am_pm)
                != (o.alarm_hour, o.alarm_minute, o.alarm_am_pm)
            {
                self.hud.alarm_rung = None;
            }
            // Also over the host's time for the scheduler, on this machine
            // and in the saves it makes from here on (`0x4b166e`).
            self.hud.host_scheduler = None;
            let record = self.session.record.as_mut();
            if let Some(r) = record.filter(|_| self.net.is_some()) {
                r.start.settings.scheduler = u32::try_from(o.scheduler).ok();
            }
            self.hud.settings = o;
        }
        self.refresh();
    }

    /// What the SAVE GAME and LOAD GAME panels asked for.
    fn save_acts(&mut self) {
        use moo3_client::saves::{self, Act};
        let s = &self.session;
        for order in self.hud.plan_acts(&s.state, s.player, s.queued()) {
            self.session.queue(order);
        }
        for act in std::mem::take(&mut self.hud.save_acts) {
            let problem = match act {
                Act::Close => {
                    self.hud.saves = None;
                    None
                }
                // Its save would replay the game without the staging.
                Act::Save(_) if self.session.staged => {
                    Some("A STAGED BATTLE CANNOT BE SAVED".to_owned())
                }
                Act::Save(path) => match save_of(&self.session, &self.hud.notes) {
                    None => Some("NETWORK GAMES DO NOT SAVE YET".to_owned()),
                    Some(save) => match saves::write(&path, &save) {
                        Ok(()) => {
                            store_state(&path, save, &self.session, false);
                            self.hud.saves = None;
                            None
                        }
                        Err(e) => {
                            eprintln!("error: saving: {e}");
                            Some("COULD NOT SAVE".to_owned())
                        }
                    },
                },
                Act::Load(path) => {
                    self.load_save(path.to_string_lossy().into_owned());
                    None
                }
                Act::Delete(path) => {
                    if let Err(e) = std::fs::remove_file(&path) {
                        eprintln!("error: deleting {}: {e}", path.display());
                    }
                    if let Some(p) = &mut self.hud.saves {
                        p.refresh();
                    }
                    None
                }
            };
            if let (Some(p), Some(text)) = (&mut self.hud.saves, problem) {
                p.problem = Some(text);
            }
        }
        self.refresh();
    }

    /// End the turn: here, or over the network, where the waiting screen
    /// shows until everyone has played it.
    fn end_turn(&mut self) {
        // A turn being played here takes no second END TURN (plan row
        // 8.2: Enter pressed while a big battle held the window ended the
        // next turn too).
        if self.session.playing() {
            return;
        }
        if self.net.as_ref().is_some_and(|net| net.busy) {
            return;
        }
        // The turn takes the ASSEMBLY screens down with it (`0x44f920`):
        // nothing on them is an order yet. The panels go too.
        self.hud.close_assembly();
        self.hud.drop_panels();
        for order in self.hud.school_orders(self.session.view(), true) {
            self.session.queue(order);
        }
        self.budget_orders(true);
        self.queue_turn_time();
        match &mut self.net {
            Some(net) => {
                let state = self.session.state.clone();
                if let Some(mine) = self.session.send_orders() {
                    net.end_turn(state, mine);
                    self.hud.waiting = true;
                    self.hud.ended.extend(self.session.player);
                }
            }
            None => {
                // Played on its own thread: the window keeps drawing, with
                // the waiting panel over the map, and takes no orders until
                // it is done ([`App::poll_turn`]).
                if self.session.begin_turn() {
                    self.hud.waiting = true;
                    self.hud.playing = true;
                }
            }
        }
        self.refresh();
    }

    /// The turn [`App::end_turn`] began here, once it is played: what the
    /// player sees after a turn. While it is played, look again soon.
    fn poll_turn(&mut self, event_loop: &ActiveEventLoop) {
        if !self.session.playing() {
            return;
        }
        let Some((before, report)) = self.session.finish_turn(false) else {
            use winit::event_loop::ControlFlow;
            let soon = std::time::Instant::now() + std::time::Duration::from_millis(30);
            let at = match event_loop.control_flow() {
                ControlFlow::WaitUntil(t) => t.min(soon),
                _ => soon,
            };
            event_loop.set_control_flow(ControlFlow::WaitUntil(at));
            return;
        };
        self.autosave();
        self.hud.waiting = false;
        self.hud.playing = false;
        self.hud.turn_done(&self.session, &report);
        // With no battle of the player's to schedule, the scheduler only
        // says the others' battles are resolving.
        if !self.hud.scheduling && self.hud.battle.is_none() {
            self.hud.resolve(main_screen::RESOLVING_SPACE);
        }
        self.ending_movie(&before);
        self.refresh();
    }

    /// The music on the map: the player's race's theme for how the
    /// turn's battles went while their results show (the combat
    /// scheduler, `0x488530`), an empire's diplomatic theme while its
    /// messages are open (`0x434eb0`), then the map music (`0x4ada50`
    /// with 5, as the game opens and when the results or the foreign
    /// office close).
    fn game_music(&mut self) {
        if !self.hud.foreign_office_open() {
            self.hud.fo_theme = None;
        }
        use moo3_data::music::Mood;
        let Some(a) = &self.audio else {
            return;
        };
        if self.hud.front.is_some() || self.hud.setup.is_some() || !self.hud.main {
            return;
        }
        let Some(me) = self.session.player else {
            return;
        };
        let state = self.session.view();
        let Some(e) = state.empire(me) else {
            return;
        };
        let (species, race) = state
            .races
            .as_ref()
            .and_then(|r| r.race_for(me, e.race))
            .map_or((moo3_sim::empire::ELDER_SPECIES, 0), |i| {
                (i.race.species, i.race.race)
            });
        // READY on a ground battle stops the music (`0x441ed1`),
        // and so does an attack on ORBITAL ATTACK.
        if self.hud.siege_quiet || self.hud.ground.as_ref().is_some_and(|w| w.sent()) {
            a.no_music();
            return;
        }
        // A battle on screen plays its race's Conflict theme
        // (`tGameStateSpaceCombat_v4`, `0x4d9d30`).
        let mood = match &self.hud.battle {
            Some(_) => Mood::Conflict,
            // The scheduler's goes by the battles already finished on it.
            None if self.hud.scheduling => {
                let done = self.hud.schedule.iter().filter(|r| r.done);
                let fought: Vec<_> = done
                    .filter_map(|r| self.hud.battle_of(r).cloned())
                    .collect();
                main_screen::battle_mood(&fought, me).unwrap_or(Mood::Buildup)
            }
            None if self.hud.orbital.up || self.hud.invasion.up => Mood::Buildup,
            None => Mood::Navigation,
        };
        // The other empire's own race, for its messages.
        let theirs = self
            .hud
            .fo_theme
            .filter(|_| self.hud.battle.is_none())
            .and_then(|t| Some((t, state.empire(t)?)))
            .and_then(|(t, e)| state.races.as_ref()?.race_for(t, e.race))
            .map(|i| (i.race.species, i.race.race));
        if let Some((species, race)) = theirs {
            a.mood(Mood::Diplomatic, species, race);
            return;
        }
        a.mood(mood, species, race);
    }

    /// Ending a turn reports the time it took (`0x44f920` calls
    /// `0x6b4260`): in a timed game, the segment of the turn's bar, which
    /// moves the debt rate (order 94); untimed, a rate a timed turn moved
    /// goes back (the original's order then carries zeros).
    fn queue_turn_time(&mut self) {
        let minutes = self
            .session
            .record
            .as_ref()
            .and_then(|r| r.start.settings.turn_timer);
        let segment = match (minutes, self.hud.turn_clock) {
            (Some(m), Some((turn, ends))) if turn == self.session.state.turn => {
                let total = std::time::Duration::from_secs(u64::from(m) * 60);
                let left = ends.saturating_duration_since(std::time::Instant::now());
                // Whole seconds, rounded as the original's.
                let used = (total.saturating_sub(left).as_millis() + 500) / 1000;
                let used = u32::try_from(used).unwrap_or(u32::MAX);
                Some(moo3_sim::spending::time_segment(used, m))
            }
            _ => self
                .session
                .player
                .and_then(|me| self.session.state.empire(me))
                .is_some_and(|e| e.rate_adjust != [moo3_core::Fixed::ZERO; 2])
                .then_some(0),
        };
        if let Some(segment) = segment {
            self.session
                .queue(moo3_sim::Command::TurnTimeUsed { segment });
        }
    }

    /// A timed game (`Settings::turn_timer`): each turn gets its minutes
    /// from when it opens (`tGameStatePlayingGame` slot 3, `0x4d0140`)
    /// and ends by itself when they run out (slot 5, `0x4d0440`, ends
    /// the turn through `0x44f920` as the TURN button does). Auto-run and
    /// a turn already sent are left alone.
    /// The alarm clock and the play time reminder (`0x461c50`): checked
    /// while a game is being played, each shown in its box
    /// (`AlarmClock_Reminder`) unless one is up already.
    fn tick_alarm(&mut self, event_loop: &ActiveEventLoop) {
        use moo3_client::options;
        use std::time::{Duration, Instant};
        let front = self.hud.front.is_some() && !self.hud.picks_in_game;
        if front || self.hud.setup.is_some() {
            self.hud.remind_from = None;
            return;
        }
        let now = Instant::now();
        // They wait for a Master's note to close, and for the box before
        // (`0x4d0440`).
        let mut under = self.hud.under.iter();
        if self.hud.notes.showing().is_some()
            || self.hud.alarm_box.is_some()
            || under.any(|u| matches!(u, Under::Alarm(_)))
        {
            wake_by(event_loop, now + Duration::from_secs(1));
            return;
        }
        let from = *self.hud.remind_from.get_or_insert(now);
        let o = &self.hud.settings;
        let text = |key: &str, plain: &str| {
            self.hud
                .strings
                .as_ref()
                .and_then(|s| s.get(key))
                .unwrap_or(plain)
                .to_owned()
        };
        let mut words = None;
        let clock = jiff::Zoned::now();
        let (hour, minute) = (clock.hour() as u32, clock.minute() as u32);
        let day = i32::from(clock.day_of_year());
        if options::alarm_due(o, hour, minute, day, self.hud.alarm_rung) {
            self.hud.alarm_rung = Some(day);
            let t = text(
                "ALARMACT",
                "Hello, this is your friendly MOO3 alarm clock reminding you that it is now %currentTime%.",
            );
            words = Some(options::alarm_words(&t, hour, minute));
        }
        if options::reminder_due(o, now.duration_since(from).as_secs()) {
            self.hud.remind_from = Some(now);
            let t = text(
                "REMNDACT",
                "Hello, this is your friendly %reminderInterval% minute reminder.",
            );
            words = Some(options::reminder_words(&t, o.remind_minutes()));
        }
        if let Some(w) = words {
            self.hud.cover();
            self.hud.alarm_box = Some(w);
            self.refresh();
        }
        // Look again within the minute.
        wake_by(event_loop, now + Duration::from_secs(1));
    }

    /// The combat scheduler's time limit (`0x4b63c0`): the time left
    /// shows by the second, and when it runs out every battle left is
    /// ceded and committed.
    fn tick_schedule_clock(&mut self, event_loop: &ActiveEventLoop) {
        use std::time::{Duration, Instant};
        let orbital = &self.hud.orbital;
        let free = self.hud.resolving.is_none();
        let planets = orbital.up && orbital.open.is_none() && free;
        let ground = self.hud.invasion.up && !orbital.up && self.hud.ground.is_none() && free;
        if !self.hud.scheduling && !planets && !ground {
            self.hud.schedule_clock = None;
            return;
        }
        let Some(clock) = moo3_client::scheduler::Clock::of(self.hud.scheduler_limit()) else {
            self.hud.schedule_clock = None;
            return;
        };
        let now = Instant::now();
        let (began, clock) = *self.hud.schedule_clock.get_or_insert((now, clock));
        let elapsed = now.duration_since(began);
        if clock.up(elapsed.as_secs()) {
            self.hud.schedule_clock = None;
            if planets {
                self.hud.cede_planets();
                self.send_missions();
            } else if ground {
                self.hud.cede_ground();
            } else {
                self.hud.cede_all();
            }
            self.refresh();
            return;
        }
        self.refresh();
        let next = began + Duration::from_secs(elapsed.as_secs() + 1);
        wake_by(event_loop, next);
    }

    /// Takes the "Resolving Remaining Space Combats" panel down when its
    /// time is up.
    fn tick_resolving(&mut self, event_loop: &ActiveEventLoop) {
        let Some(until) = self.hud.resolving else {
            return;
        };
        if std::time::Instant::now() >= until {
            self.hud.resolving = None;
            self.refresh();
        } else {
            wake_by(event_loop, until);
        }
    }

    fn tick_turn_clock(&mut self, event_loop: &ActiveEventLoop) {
        use std::time::{Duration, Instant};
        let minutes = self
            .session
            .record
            .as_ref()
            .and_then(|r| r.start.settings.turn_timer);
        let playing = self.hud.front.is_none() && self.hud.setup.is_none();
        let (Some(minutes), true) = (minutes, playing) else {
            self.hud.turn_clock = None;
            return;
        };
        if self.session.auto_running() {
            return;
        }
        // The next turn has not opened while a network turn's battles are
        // chosen and fought, however long that takes.
        if self.fight.is_some() {
            self.hud.turn_clock = None;
            return;
        }
        let turn = self.session.state.turn;
        let now = Instant::now();
        let ends = match self.hud.turn_clock {
            Some((t, ends)) if t == turn => ends,
            _ => {
                let ends = now + Duration::from_secs(u64::from(minutes) * 60);
                self.hud.turn_clock = Some((turn, ends));
                ends
            }
        };
        if now >= ends {
            if !self.hud.waiting {
                self.end_turn();
            }
            return;
        }
        // The time left shows by the second.
        if self.hud.time_way == 3 {
            self.refresh();
        }
        let next = (now + Duration::from_secs(1)).min(ends);
        event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(next));
    }

    /// A network turn's result, when it has come.
    /// Pass the lines the player sent to the network.
    fn send_chat(&mut self) {
        let out = std::mem::take(&mut self.hud.chat_out);
        if let Some(net) = &self.net {
            for (to, text) in out {
                net.say(to, text);
            }
        }
    }

    /// The pointer moved to `p`: moving onto another control plays its
    /// rollover sound (`BTTNROVR`, `APRTROVR`), as the original's do.
    fn roll_over(&mut self, p: [f32; 2]) {
        let under = moo3_client::screen::shown_under(p);
        let key = under
            .as_ref()
            .map(|a| (a.name.clone(), [a.at[0] as i32, a.at[1] as i32]));
        if key == self.hovered {
            return;
        }
        self.hovered = key;
        // The button under the pointer lights up, on whichever screen or
        // panel is on top.
        if moo3_client::screen::set_lit(under.as_ref()) {
            self.refresh();
        }
        if let (Some(sound), Some(audio)) = (under.and_then(|a| a.rollover), &self.audio) {
            audio.play(sound);
        }
    }

    /// The pointer at `q`, in the layout's pixels, with a scroll bar's thumb
    /// held: the thumb follows it.
    /// Drags what the planet screen has held to `p` in the window.
    fn planet_drag(&mut self, p: [f32; 2]) -> bool {
        let (state, queued) = (self.session.view(), self.session.queued());
        self.hud.planet_drag(p, state, self.session.player, queued)
    }

    /// The panel held is let go. Whether one was.
    fn drop_panel(&mut self) -> bool {
        let (state, queued) = (self.session.view(), self.session.queued());
        self.hud.drop_panel((state, self.session.player, queued))
    }

    fn drag_thumb(&mut self, q: [f32; 2]) {
        let (state, queued) = (self.session.view(), self.session.queued());
        self.hud.drag_thumb(q, state, self.session.player, queued);
        self.refresh();
    }

    /// The pointer at `p` on the galaxy map: the ship picture under it
    /// grows, and with task forces picked in the fleet panel the way to the
    /// star under it shows.
    fn point_at(&mut self, p: [f32; 2]) {
        if self.find_under(p) {
            self.refresh();
        }
    }

    /// Finds what of the map is under the pointer at `p`. Whether it changed.
    fn find_under(&mut self, p: [f32; 2]) -> bool {
        let free = self.over_map(p);
        let (state, player) = (self.session.view(), self.session.player);
        let (queued, camera) = (self.session.queued(), &self.camera);
        self.hud.point_map(state, player, queued, camera, p, free)
    }

    fn poll_net(&mut self, event_loop: &ActiveEventLoop) {
        if std::mem::take(&mut self.hud.game_left) {
            self.net = None;
            self.fight = None;
            self.hud.shared = false;
            self.hud.waiting = false;
        }
        let Some(net) = &mut self.net else {
            return;
        };
        let heard = net.heard();
        if !heard.is_empty() {
            for h in heard {
                let state = self.session.view();
                let name = empire_name(state, EmpireId(h.from.into()));
                self.hud.chat.hear(&name, &h.text);
            }
            self.hud.chat_line();
            self.refresh();
        }
        self.poll_fight();
        let Some(net) = &mut self.net else {
            return;
        };
        let result = net.poll();
        let news = net.news();
        match result {
            Some(Ok((after, report, orders))) => {
                let before = std::mem::replace(&mut self.session.state, after);
                // While its battles were fought the turn showed already.
                let before = self.fight.take().map_or(before, |f| f.before);
                self.hud.leave_battles();
                self.session.recorded(&orders, &report);
                // Every machine keeps its own.
                self.autosave();
                // A player who left: the computer plays their empire now.
                let left = moo3_client::chat::left(&before, self.session.view());
                let back = moo3_client::chat::rejoined(&before, self.session.view());
                for id in left {
                    self.hud.player_left(self.session.view(), id);
                }
                let me = self.session.player;
                for id in back {
                    self.hud.player_back(self.session.view(), id, me);
                }
                // The turn has given them their empires.
                self.hud.players_back.clear();
                self.hud.waiting = false;
                self.hud.ended.clear();
                self.hud.turn_done(&self.session, &report);
                self.refresh();
                self.ending_movie(&before);
            }
            // The game stays open, to be saved or played on here.
            Some(Err(e)) => {
                eprintln!("error: network game: {e}");
                self.net = None;
                // The turn was not played: the game is at the one before,
                // with its orders, also where its battles showed already.
                let fight = self.fight.take();
                if fight.is_some() {
                    self.hud.leave_battles();
                    self.hud.leave_game();
                }
                self.session.not_played(fight.map(|f| f.before));
                self.hud.waiting = false;
                self.hud.ended.clear();
                self.hud.net_lost = true;
                self.hud.chat.note(&format!(
                    "The network game stopped ({e}). The game goes on here alone; save it to keep it."
                ));
                self.hud.chat.open = true;
                self.refresh();
            }
            None if net.busy => {
                event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                    std::time::Instant::now() + std::time::Duration::from_millis(50),
                ));
            }
            // Between turns, look for chat now and then.
            None => event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(100),
            )),
        }
        self.net_news(&news);
    }

    /// Who has ended their turn, left or come back, as it is heard.
    fn net_news(&mut self, news: &[moo3_net::News]) {
        use moo3_net::News;
        let state = self.session.view();
        for n in news {
            match *n {
                // Word of a turn already played may come late.
                News::Ended { turn, empire } if turn == state.turn => {
                    self.hud.ended.insert(EmpireId(empire.into()));
                }
                News::Ended { .. } => {}
                News::Left { empire } => {
                    self.hud.player_left(state, EmpireId(empire.into()));
                }
                News::Back { empire } => {
                    self.hud
                        .player_back(state, EmpireId(empire.into()), self.session.player);
                }
            }
        }
        if !news.is_empty() {
            self.refresh();
        }
    }

    /// Does what a hot key asks for ([`moo3_client::hotkeys`]).
    fn hot_key(&mut self, key: moo3_client::hotkeys::HotKey) {
        let done = self.hud.press_key(
            key,
            self.session.view(),
            self.session.player,
            self.session.queued(),
            &mut self.camera,
        );
        match done {
            KeyDone::Nothing => {}
            KeyDone::EndTurn => self.end_turn(),
            KeyDone::Shown(order) => {
                if let Some(order) = order {
                    self.session.queue(order);
                }
                self.refresh();
            }
        }
    }

    /// A key in the game, with no text box to take it.
    fn game_key(&mut self, event: &winit::event::KeyEvent) {
        use moo3_client::hotkeys::HotKey;
        let (held, key) = hot_key(event, self.hud.keys);
        if let Some(way) = held.filter(|_| !event.repeat) {
            self.held.push((event.physical_key, way));
        }
        // CONFIRM on the question whether to end the game (`0x44e390`),
        // under a Master's note too.
        if key == Some(HotKey::Level) && matches!(self.hud.top(), Some(Over::New)) {
            self.hud.end_game();
            self.refresh();
            return;
        }
        // A held key does it again and again, as the original's does; but
        // not whole turns, nor one save panel over the other.
        let once = [HotKey::EndTurn, HotKey::Save, HotKey::Load];
        if let Some(key) = key.filter(|k| !(event.repeat && once.contains(k))) {
            self.hot_key(key);
        }
        if is_escape(event) {
            self.hud.escape_or_ask();
            self.refresh();
        }
    }

    /// Whether a key goes to the panels over the game, or opens one of them,
    /// before any text box behind sees it.
    fn panel_key(&self, event: &winit::event::KeyEvent) -> bool {
        use moo3_client::hotkeys::HotKey;
        let key = hot_key(event, self.hud.keys).1;
        event.state == ElementState::Pressed
            && !self.session.playing()
            && self.hud.takes_keys()
            && (self.hud.depth() > 0 || matches!(key, Some(HotKey::Save | HotKey::Load)))
    }

    /// The view a game opens on ([`open_view`]).
    fn open_view(&mut self) {
        open_view(
            &mut self.camera,
            &self.scene,
            self.session.view(),
            self.session.player,
        );
        self.hud.lit_star = None;
        // Not the galaxy behind the main menu.
        self.map_seen |= self.hud.front.is_none();
    }

    /// After a pan or zoom: the selection marker follows its star.
    /// The map moved or zoomed: the stars, names and ship pictures are
    /// placed again with the lanes (QA saw the lanes zoom while the stars
    /// stayed put until the next click, plan 7.14, C3). Another star or ship
    /// picture can come under a pointer that rests.
    fn moved_map(&mut self) {
        if self.pointer_in {
            self.find_under(self.cursor);
        }
        self.refresh();
    }

    /// Whether this is a press of Shift+F4 that counts: not in a movie or
    /// while a turn is played, nor while a text box has the keys. Held, it
    /// goes on taking pictures.
    fn asks_picture(&self, event: &WindowEvent) -> bool {
        let WindowEvent::KeyboardInput { event, .. } = event else {
            return false;
        };
        event.state == ElementState::Pressed
            && hot_key(event, self.hud.keys).1 == Some(moo3_client::hotkeys::HotKey::Picture)
            && self.movie.is_none()
            && !self.session.playing()
            && !self.hud.box_typing()
    }

    fn redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

/// GAME OPTIONS' CURSOR among the lists of its settings.
const CURSOR_LIST: usize = 3;

/// The system's cursor in place of the game's (`0x739930`). The edges'
/// arrows have none.
fn system_pointer(kind: moo3_client::cursors::Kind) -> winit::window::CursorIcon {
    use moo3_client::cursors::Kind;
    use winit::window::CursorIcon;
    match kind {
        Kind::Waiting => CursorIcon::Wait,
        Kind::Direction => CursorIcon::AllScroll,
        _ => CursorIcon::Default,
    }
}

/// Whether the pointer is in the window after `event`, if it `was` before.
fn pointer_in(was: bool, event: &WindowEvent) -> bool {
    match event {
        WindowEvent::CursorMoved { .. } => true,
        // The place it was last at is not where it is in the new window, and
        // not every system says that it left: only a move tells.
        WindowEvent::CursorLeft { .. } | WindowEvent::Resized(_) => false,
        _ => was,
    }
}

/// Wakes the event loop by `next`, or sooner if another part of the
/// window wants it.
fn wake_by(event_loop: &ActiveEventLoop, next: std::time::Instant) {
    let now = std::time::Instant::now();
    let sooner = match event_loop.control_flow() {
        winit::event_loop::ControlFlow::WaitUntil(t) if t > now => t.min(next),
        winit::event_loop::ControlFlow::Poll => return,
        _ => next,
    };
    event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(sooner));
}

impl ApplicationHandler for App {
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // The game before it, if there is one, stands still.
        if self.loading.is_some() {
            self.poll_movie(event_loop);
            self.show_pointer(event_loop);
            self.poll_loading(event_loop);
            return;
        }
        self.load_planet();
        self.poll_net(event_loop);
        self.poll_lobby(event_loop);
        // CREDITS turns its pages by the clock.
        if matches!(self.hud.front, Some(Front::Credits(_))) {
            self.refresh();
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(250),
            ));
        }
        self.poll_movie(event_loop);
        self.tick_turn_clock(event_loop);
        self.tick_alarm(event_loop);
        self.tick_schedule_clock(event_loop);
        self.tick_resolving(event_loop);
        self.play_clips(event_loop);
        self.turn_models(event_loop);
        self.move_map(event_loop);
        self.slide_frames(event_loop);
        self.blink_buttons(event_loop);
        self.flash_debt(event_loop);
        self.blink_caret(event_loop);
        self.play_battle(event_loop);
        self.play_ground_report(event_loop);
        self.play_siege(event_loop);
        self.game_music();
        // Auto-run ends the computer's turns one after another, a frame
        // between them so the map keeps up.
        if self.net.is_none() && self.hud.front.is_none() && self.session.auto_running() {
            self.end_turn();
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(30),
            ));
        }
        self.poll_turn(event_loop);
        self.tick_help(event_loop);
        self.scroll_at_edge(event_loop);
        self.hold_keys(event_loop);
        if let Some(next) = self.hold(event_loop) {
            wake_by(event_loop, next);
        }
        self.show_pointer(event_loop);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.title())
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(format!("no window: {e}"));
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        self.camera.viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
        match render::Renderer::new(window.clone(), event_loop.owned_display_handle()) {
            Ok(r) => self.renderer = Some(r),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        }
        self.window = Some(window);
        if let Some(install) = self.sound_from.take() {
            match audio::Audio::start(&install) {
                Ok(a) => {
                    let s = &self.hud.settings;
                    a.set_volumes(
                        moo3_client::options::gain(s.ui_volume),
                        moo3_client::options::gain(s.music_volume),
                    );
                    a.set_combat_volume(moo3_client::options::gain(s.combat_volume));
                    self.audio = Some(a);
                }
                Err(e) => eprintln!("no sound: {e}"),
            }
        }
        match self.load_first.take() {
            Some(path) => {
                self.load_only = true;
                self.load_save(path);
            }
            None => self.open_view(),
        }
        // Not in a run told what to play, as the original skips them when
        // it is started with arguments.
        if self.menu_home {
            self.play_movies(&moo3_client::movie::OPENING);
        }
        self.refresh();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        // Only a movie takes clicks and keys while a game is opened.
        if self.loading.is_some() && self.movie.is_none() {
            match event {
                WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::KeyboardInput { .. } => return,
                WindowEvent::CursorMoved { position, .. } => {
                    self.pointer_in = true;
                    self.cursor = [position.x as f32, position.y as f32];
                    return;
                }
                _ => {}
            }
        }
        self.load_planet();
        self.pointer_in = pointer_in(self.pointer_in, &event);
        match event {
            WindowEvent::KeyboardInput { ref event, .. }
                if event.state == ElementState::Released =>
            {
                self.held.retain(|(key, _)| *key != event.physical_key);
            }
            // A key can close the screen a held thumb or button is on.
            WindowEvent::KeyboardInput { ref event, .. } => {
                moo3_client::thumb::release();
                let keys = [NamedKey::Shift, NamedKey::Control, NamedKey::Alt];
                if !keys.iter().any(|k| event.logical_key == Key::Named(*k)) {
                    self.held_button = None;
                }
            }
            WindowEvent::Focused(false) => {
                self.held.clear();
                self.held_button = None;
                self.hud.tech_held = None;
                self.hud.budget_sliders.release();
                moo3_client::thumb::release();
                if self.drop_panel() {
                    self.refresh();
                }
            }
            _ => {}
        }
        // The one key taken while a turn is played: Ctrl+2 stops auto-run.
        if stops_auto_run(&event, self.hud.keys) && self.session.stop_auto_run() {
            return;
        }
        if self.asks_picture(&event) {
            self.picture_due = true;
            self.redraw();
            return;
        }
        // A press goes by what is on the screen.
        if matches!(
            event,
            WindowEvent::MouseInput { .. } | WindowEvent::KeyboardInput { .. }
        ) && self.frame.is_stale()
        {
            self.refresh();
        }
        if self.movie.is_none() && self.battle_input(&event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.camera.resize([size.width as f32, size.height as f32]);
                if let Some(r) = &mut self.renderer {
                    r.resize(size.width, size.height);
                }
                self.refresh();
            }
            WindowEvent::RedrawRequested => {
                if self.frame.is_stale() {
                    self.lay_out();
                }
                let shown = self.frame.take();
                let moves = self.map_moves();
                let detail = self.hud.settings.lists[4];
                if let Some(r) = &mut self.renderer {
                    let seconds = if moves {
                        self.map_start.elapsed().as_secs_f32()
                    } else {
                        0.0
                    };
                    if let Some((pictures, scene)) = shown {
                        if scene {
                            r.set_scene(&self.scene);
                            r.set_stars(&self.hud.stars);
                        }
                        r.set_overlay(&pictures);
                    }
                    r.set_motion(detail, seconds);
                    r.draw(&self.camera);
                    if std::mem::take(&mut self.picture_due) {
                        if let Err(e) = save_picture(r, &self.camera) {
                            eprintln!("could not save the picture: {e}");
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let now = [position.x as f32, position.y as f32];
                let (scale, at) = self.hud.fit;
                let q = [0, 1].map(|i| (now[i] - at[i]) / scale);
                if self.front_held && moo3_client::dropdown::drag(q) {
                    self.refresh();
                } else if self.panning {
                    self.camera
                        .pan(now[0] - self.cursor[0], now[1] - self.cursor[1]);
                    if let Some(bounds) = self.scene.bounds {
                        self.camera.keep_in(bounds);
                    }
                    self.moved_map();
                } else if self.front_held && moo3_client::thumb::held().is_some() {
                    self.drag_thumb(q);
                } else if let Some(held) = &mut self.hud.panel_held {
                    if held.pull(q) {
                        self.refresh_soon();
                    }
                } else if self.front_held && self.budget_drag(now) {
                    self.refresh_soon();
                } else if self.front_held && self.hud.front.is_some() {
                    // Nothing else there goes with the pointer.
                } else if self.front_held
                    && (self.hud.ship_drag(now)
                        || self.hud.school_drag(now)
                        || self.planet_drag(now))
                {
                    self.refresh();
                } else {
                    self.roll_over(now);
                    self.point_at(now);
                }
                self.cursor = now;
            }
            WindowEvent::ModifiersChanged(m) => {
                self.hud.keys = m.state();
                // Ctrl sends the picked task forces another way.
                if self.hud.map_star.is_some() {
                    self.refresh();
                }
            }
            // A click, Escape or Space skips the movie playing, not the
            // ones after it; other keys do nothing.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } if self.movie.is_some() => self.next_movie(),
            WindowEvent::KeyboardInput { event, .. }
                if self.movie.is_some() && event.state == ElementState::Pressed =>
            {
                if !event.repeat && moo3_client::movie::skips(&event.logical_key) {
                    self.next_movie();
                }
            }
            WindowEvent::MouseInput { .. } if self.movie.is_some() => {}
            // Escape closes an open list before anything else on the screens
            // out of the game; in it the list only goes with its screen.
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && is_escape(&event)
                    && self.hud.escape_list() =>
            {
                self.refresh();
            }
            // A right press on an open list or its box does nothing.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } if self.hud.list_holds(self.cursor) => {}
            WindowEvent::MouseInput {
                state,
                button: button @ (MouseButton::Left | MouseButton::Right),
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                // Nothing else takes the mouse while a panel is held.
                if self.hud.panel_held.is_some() {
                    if button == MouseButton::Left {
                        self.front_held = false;
                        self.drop_panel();
                        self.refresh();
                    }
                    return;
                }
                if !pressed {
                    moo3_client::thumb::release();
                    moo3_client::dropdown::release();
                }
                if !pressed && button == MouseButton::Right && self.hud.help.ask() {
                    self.refresh();
                }
                if !pressed {
                    // What it was due since the last pass.
                    if self.holds().is_some_and(|(on, _)| on != Holds::Slider) {
                        self.hold(event_loop);
                    }
                    design_panels::let_go(&mut self.hud.new_design);
                }
                self.held_button = None;
                self.held_clock.stop();
                self.front_held = pressed && button == MouseButton::Left;
                if pressed {
                    self.hud.tech_held = None;
                }
                let let_go = self.hud.budget_sliders.release();
                if !pressed && let_go {
                    self.refresh();
                    return;
                }
                // The right button drags the map (`0x567c00`), the left does
                // not. Nothing over the map keeps it from it.
                if button == MouseButton::Right {
                    self.panning = pressed && self.on_map();
                }
                moo3_client::screen::take_pressed();
                if pressed {
                    let now = std::time::Instant::now();
                    self.pressed_when = Some(now);
                    let left = button == MouseButton::Left;
                    let near = |p: [f32; 2]| (0..2).all(|i| (p[i] - self.cursor[i]).abs() < 4.0);
                    self.hud.double = left
                        && self
                            .last_press
                            .is_some_and(|(p, t)| near(p) && now.duration_since(t) < DOUBLE_CLICK);
                    // A third press starts another pair.
                    self.last_press = (left && !self.hud.double).then_some((self.cursor, now));
                }
                let (used, order) = if pressed {
                    let right = button == MouseButton::Right;
                    let (hud, session, p) = (&mut self.hud, &self.session, self.cursor);
                    let mut click =
                        || hud.click(p, right, session.view(), session.player, session.queued());
                    if right {
                        click()
                    } else {
                        let press = || moo3_client::thumb::press(p, click);
                        let (done, button) = moo3_client::held::press(p, press);
                        self.held_button = button.filter(|_| done.0);
                        done
                    }
                } else {
                    let left = button == MouseButton::Left;
                    let (state, queued) = (self.session.view(), self.session.queued());
                    let player = self.session.player;
                    let dropped = left && self.hud.ship_drop(self.cursor, state, player);
                    if dropped {
                        self.refresh();
                        return;
                    }
                    if left && self.hud.school_drop(self.cursor, state, player, queued) {
                        self.refresh();
                        return;
                    }
                    if left {
                        let p = self.cursor;
                        let (used, order) = self.hud.planet_drop(p, state, player, queued);
                        if used {
                            self.planet_orders(order);
                            self.refresh();
                            return;
                        }
                    }
                    (false, None)
                };
                // The press sound of the control that took the click (a
                // button's, a panel tab's, ...), and what else it set off.
                let press = moo3_client::screen::take_pressed();
                let more = std::mem::take(&mut self.hud.sounds);
                if let (true, Some(a)) = (used, &self.audio) {
                    a.play(press.unwrap_or(audio::CLICK));
                    for s in more {
                        a.play(s);
                    }
                }
                self.held_on = self.held_button.map(|_| self.button_on());
                if self.clicked(order, event_loop) {
                    return;
                }
                if self.hud.front.is_some() {
                    if used {
                        self.refresh();
                    }
                    return;
                }
                let left = button == MouseButton::Left;
                if std::mem::take(&mut self.hud.end_turn) {
                    self.end_turn();
                }
                if self.hud.quit {
                    event_loop.exit();
                    return;
                }
                if used {
                    self.refresh();
                } else if left {
                    // A click that did not drag picks a star.
                    let click = self
                        .pressed_at
                        .take()
                        .filter(|p| (p[0] - self.cursor[0]).hypot(p[1] - self.cursor[1]) < 4.0);
                    let at = self.hud.star_under(
                        self.session.view(),
                        self.session.player,
                        self.session.queued(),
                        &self.camera,
                        self.cursor,
                    );
                    // With task forces picked in the fleet panel, a click
                    // on a star sends them there.
                    let sent = at
                        .filter(|_| !pressed && click.is_some() && self.dragging)
                        .and_then(|to| {
                            self.hud.fleet_panel_send(
                                self.session.view(),
                                self.session.player,
                                self.session.queued(),
                                to,
                            )
                        });
                    if pressed {
                        self.pressed_at = Some(self.cursor);
                    } else if let Some(orders) = sent {
                        self.hud
                            .fleet_panel_sent(self.session.view(), self.session.queued());
                        for order in orders {
                            self.session.queue(order);
                        }
                        self.refresh();
                    } else if click.is_some()
                        && self.dragging
                        && self.hud.open_fleet_panel(
                            self.session.view(),
                            self.session.player,
                            self.session.queued(),
                            &self.camera,
                            self.cursor,
                        )
                    {
                        // A ship picture opens the fleet panel.
                        self.refresh();
                    } else if click.is_some() && self.dragging {
                        self.hud.fleet_panel = None;
                        self.hud.pick_star(self.session.view(), at);
                        // A second click on the same star soon after
                        // the first opens its system screen
                        // (`0x4897b0`, case 2).
                        let now = std::time::Instant::now();
                        let double = self.last_star_click.is_some_and(|(s, t)| {
                            Some(s) == at && now.duration_since(t) < DOUBLE_CLICK
                        });
                        self.last_star_click = at.map(|s| (s, now));
                        if let (true, Some(star)) = (double, at) {
                            self.last_star_click = None;
                            let (state, player) = (self.session.view(), self.session.player);
                            if moo3_client::system_screen::enters(state, star, player) {
                                self.hud.open_system(state, star, player);
                            }
                        }
                        self.refresh();
                    }
                    self.dragging = pressed;
                }
            }
            // Shift and the middle button end the turn, as the original's.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Middle,
                ..
            } if self.hud.keys.shift_key() => {
                self.hot_key(moo3_client::hotkeys::HotKey::EndTurn);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 50.0,
                };
                let by = wheel_notch(steps);
                // A list that goes by pixels goes as after so many presses
                // of its arrow; one of whole lines goes a line.
                let far = scroll_bar::notch(by, self.hud.settings.wheel);
                // An open list keeps the wheel from the screen under it.
                if moo3_client::dropdown::wheel(far) {
                    self.refresh_soon();
                    return;
                }
                if self.hud.saves.is_some() {
                    self.hud.saves_wheel(far);
                    self.refresh_soon();
                    return;
                }
                if self.hud.notes_wheel(self.cursor, far) {
                    self.refresh_soon();
                    return;
                }
                if let Some(Front::End(s)) = &mut self.hud.front {
                    if s.history {
                        let (scale, at) = self.hud.fit;
                        let q = [0, 1].map(|i| (self.cursor[i] - at[i]) / scale);
                        let (state, me) = (self.session.view(), self.session.player);
                        self.hud.history_wheel(q, far, state, me);
                    } else {
                        s.scroll(by);
                    }
                    self.refresh_soon();
                    return;
                }
                if self.hud.front.is_some() {
                    if self.hud.front_wheel(self.cursor, far) {
                        self.refresh_soon();
                    }
                    return;
                }
                if self.hud.setup.is_some() {
                    self.hud.setup_wheel(self.cursor, far);
                    self.refresh_soon();
                    return;
                }
                if self.hud.encyclopedia.is_some() {
                    self.hud.encyclopedia_wheel(self.cursor, far);
                    self.refresh_soon();
                    return;
                }
                if self.hud.scheduling {
                    self.hud.scroll_schedule(by as i64);
                    self.refresh_soon();
                    return;
                }
                if self.hud.orbital.up {
                    self.hud.orbital.wheel(by, far);
                    self.refresh_soon();
                    return;
                }
                if self.hud.invasion.up && self.hud.ground.is_none() {
                    self.hud.invasion.scroll(by as i64);
                    self.refresh_soon();
                    return;
                }
                if let Some(window) = &mut self.hud.ground {
                    window.wheel(far);
                    self.refresh_soon();
                    return;
                }
                if self.hud.task_force.is_some() {
                    let (scale, at) = self.hud.fit;
                    let q = [0, 1].map(|i| (self.cursor[i] - at[i]) / scale);
                    self.hud.task_force_wheel(q, far);
                    self.refresh_soon();
                    return;
                }
                if self.hud.formation.is_some() {
                    let (scale, at) = self.hud.fit;
                    let q = [0, 1].map(|i| (self.cursor[i] - at[i]) / scale);
                    self.hud
                        .formation_wheel(q, far, self.session.view(), self.session.player);
                    self.refresh_soon();
                    return;
                }
                // Nor is there anything to scroll in a frame on its way.
                if self.hud.slides.as_ref().is_some_and(|s| s.moving()) {
                    return;
                }
                if self.hud.open.as_deref() == Some(main_screen::SITREP) {
                    self.hud.sitrep_wheel(far);
                    self.refresh_soon();
                    return;
                }
                // The HISTORY tab's graph and its list of empires, and the
                // STATUS tab's list of expeditions.
                if self.hud.open.as_deref() == Some(main_screen::VICTORY_FRAME)
                    && self.hud.victory_tab != 0
                {
                    let (scale, at) = self.hud.fit;
                    let q = [0, 1].map(|i| (self.cursor[i] - at[i]) / scale);
                    let (state, me) = (self.session.view(), self.session.player);
                    if self.hud.victory_tab == 1 {
                        self.hud.history_wheel(q, far, state, me);
                    } else {
                        self.hud.expedition_wheel(q, far, state, me);
                    }
                    self.refresh_soon();
                    return;
                }
                if self.hud.open.as_deref() == Some(main_screen::PLANETS_FRAME) {
                    let (state, player) = (self.session.view(), self.session.player);
                    self.hud.planets_wheel(by, state, player);
                    self.refresh_soon();
                    return;
                }
                if self.hud.open.as_deref() == Some(main_screen::SHIPYARDS_FRAME) {
                    let (state, player) = (self.session.view(), self.session.player);
                    let (scale, at) = self.hud.fit;
                    let q = [0, 1].map(|i| (self.cursor[i] - at[i]) / scale);
                    if self.hud.ship_fleets {
                        self.hud.fleets_wheel(q, by, state, player);
                    } else {
                        let queued = self.session.queued();
                        self.hud.design_wheel(q, far, state, player, queued);
                    }
                    self.refresh_soon();
                    return;
                }
                if self.hud.open.as_deref() == Some(main_screen::PLANET_INFO) {
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self
                        .hud
                        .planet_wheel(self.cursor, far, state, player, queued)
                    {
                        self.refresh_soon();
                    }
                    return;
                }
                if self.hud.open.as_deref() == Some("MainUI_TechPanel_Frame") {
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self.hud.tech_wheel(self.cursor, far, state, player, queued) {
                        self.refresh_soon();
                    }
                    return;
                }
                if self.hud.foreign_office_open() && !self.hud.fo_senate && !self.hud.fo_diplomacy {
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self
                        .hud
                        .matrix_wheel(self.cursor, far, state, player, queued)
                    {
                        self.refresh_soon();
                        return;
                    }
                }
                {
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self
                        .hud
                        .personnel_wheel(self.cursor, far, state, player, queued)
                    {
                        self.refresh_soon();
                        return;
                    }
                }
                if self.hud.foreign_office_open() && self.hud.fo_senate {
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self
                        .hud
                        .senate_wheel(self.cursor, far, state, player, queued)
                    {
                        self.refresh_soon();
                        return;
                    }
                }
                if self.hud.foreign_office_open() && self.hud.fo_diplomacy {
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self
                        .hud
                        .diplomacy_wheel(self.cursor, far, state, player, queued)
                    {
                        self.refresh_soon();
                        return;
                    }
                }
                if self.hud.open.is_none() {
                    let (scale, at) = self.hud.fit;
                    let q = [0, 1].map(|i| (self.cursor[i] - at[i]) / scale);
                    let (state, player) = (self.session.view(), self.session.player);
                    let queued = self.session.queued();
                    if self.hud.fleet_panel_wheel(q, far, state, queued)
                        || self.hud.forces_wheel(q, far, state, player)
                    {
                        self.refresh_soon();
                        return;
                    }
                }
                if steps != 0.0 {
                    self.camera.zoom_by(moo3_client::hotkeys::wheel_step(
                        steps < 0.0,
                        self.hud.settings.wheel,
                    ));
                    self.refresh_soon();
                }
            }
            // SAVE GAME's text box takes what is typed, but not Escape,
            // Ctrl+S and Ctrl+O; the other panels leave the game its keys.
            WindowEvent::KeyboardInput { event, .. } if self.panel_key(&event) => {
                use moo3_client::hotkeys::HotKey;
                let key = hot_key(&event, self.hud.keys).1;
                let opens = matches!(key, Some(HotKey::Save | HotKey::Load));
                let saves = matches!(self.hud.top(),
                    Some(Over::Saves(p)) if p.mode == moo3_client::saves::Mode::Save);
                if saves && !opens && !is_escape(&event) {
                    let key = typed(&event, self.hud.keys);
                    let panel = self.hud.saves.as_mut();
                    let act = key.and_then(|k| panel?.key(Some(&k)));
                    self.hud.save_acts.extend(act);
                    self.save_acts();
                } else {
                    self.game_key(&event);
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.options.is_some() && event.state == ElementState::Pressed =>
            {
                if event.logical_key == Key::Named(NamedKey::Escape) {
                    self.options_done(moo3_client::options::Done::Back);
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.saves.is_some() && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                let act = self.hud.saves.as_mut().and_then(|p| p.key(key.as_ref()));
                self.hud.save_acts.extend(act);
                self.save_acts();
            }
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.front.is_some() && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                match self.hud.front_key(key.as_ref()) {
                    Some(act) => self.front_act(act, event_loop),
                    None => self.refresh(),
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.setup.is_some() && event.state == ElementState::Pressed =>
            {
                use moo3_client::setup::Action;
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                let action = match (&key, self.hud.setup.as_mut()) {
                    (None, _) => Some(Action::Back),
                    (Some(k), Some(s)) => s.key(k),
                    _ => None,
                };
                self.hud.setup_actions.extend(action);
                self.setup_actions(event_loop);
            }
            // The chat panel of a network game: ` opens and closes it, and
            // while it is open it takes the keys but Escape, which does what
            // it does without it (`0x452620`).
            WindowEvent::KeyboardInput { event, .. }
                if self.net.is_some()
                    && self.hud.main
                    && event.state == ElementState::Pressed
                    && !is_escape(&event)
                    && (self.hud.chat_at().is_some() || event.text.as_deref() == Some("`")) =>
            {
                match typed(&event, self.hud.keys) {
                    Some(moo3_client::setup::Key::Text(t)) if t == "`" => self.hud.press_chat(),
                    // Shift, Num Lock and the like.
                    None => return,
                    Some(k) => {
                        let (me, others) = chat_people(self.session.view(), self.session.player);
                        let sent = self.hud.chat.key(&k, &me, &others);
                        self.hud.chat_out.extend(sent);
                    }
                }
                self.send_chat();
                self.refresh();
            }
            // So does the ground force's name while it is typed.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.formation.as_ref().is_some_and(|f| f.typing())
                    && !self.session.playing()
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                if let Some(window) = &mut self.hud.formation {
                    window.key(key.as_ref());
                }
                self.refresh();
            }
            // And the new task force's.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.task_force.as_ref().is_some_and(|f| f.typing())
                    && !self.session.playing()
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                let order = self.hud.task_force_act(
                    TaskForceAct::Key(key),
                    self.session.view(),
                    self.session.player,
                );
                if let Some(order) = order {
                    self.session.queue(order);
                }
                self.refresh();
            }
            // So does the star system screen's RENAME box, for a star.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.star_typing()
                    && !self.session.playing()
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                let order =
                    self.hud
                        .star_key(key.as_ref(), self.session.view(), self.session.queued());
                if let Some(order) = order {
                    self.session.queue(order);
                }
                self.refresh();
            }
            // So does the encyclopedia's keyword box.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.encyclopedia.as_ref().is_some_and(|w| w.typing)
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                if let (Some(w), Some(book)) = (&mut self.hud.encyclopedia, &self.hud.book) {
                    w.key(key.as_ref(), book);
                }
                self.refresh();
            }
            // So does the shipyards' NAME box. Escape closes the screen.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.design_typing()
                    && !self.session.playing()
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if is_escape(&event) {
                    self.hud.close_top();
                } else if let (Some(key), Some(name)) = (key, self.hud.design_name()) {
                    name.key(&key);
                } else {
                    // Shift, Num Lock and the like.
                    return;
                }
                self.refresh();
            }
            // So does the shipyards' speed box.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.new_design_open()
                    && self.hud.new_design.panel.as_ref().is_some_and(|p| p.typing)
                    && !self.session.playing()
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                let (state, player) = (self.session.view(), self.session.player);
                design_panels::key(key.as_ref(), state, player, &mut self.hud.new_design);
                self.refresh();
            }
            // The planet screen's RENAME box takes the keys while it is
            // open.
            WindowEvent::KeyboardInput { event, .. }
                if self.hud.planet.typing()
                    && self.hud.open.as_deref() == Some(main_screen::PLANET_INFO)
                    && !self.session.playing()
                    && event.state == ElementState::Pressed =>
            {
                let key = typed(&event, self.hud.keys);
                if key.is_none() && !is_escape(&event) {
                    // Shift, Num Lock and the like: not Escape.
                    return;
                }
                let order = self.hud.planet_key(
                    key.as_ref(),
                    self.session.view(),
                    self.session.player,
                    self.session.queued(),
                );
                if let Some(order) = order {
                    self.session.queue(order);
                }
                self.refresh();
            }
            // While a turn is played no key acts on the turn before it.
            WindowEvent::KeyboardInput { .. } if self.session.playing() => {}
            // No key ends the program.
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.game_key(&event);
            }
            _ => {}
        }
        // A character typed into a text box (`TEXTENTR`).
        if moo3_client::setup::take_typed() {
            if let Some(a) = &self.audio {
                a.play(moo3_client::setup::TYPED);
            }
        }
    }
}

/// The player's empire name and the other players' empires (id and
/// name), for the chat panel.
/// What an empire is called in the chat.
fn empire_name(state: &GameState, id: EmpireId) -> String {
    let empire = state.empire(id);
    empire.map_or_else(|| format!("Empire {}", id.0), |e| e.name.clone())
}

fn chat_people(state: &GameState, player: Option<EmpireId>) -> (String, Vec<(u8, String)>) {
    let me = player
        .and_then(|p| state.empire(p))
        .map(|e| e.name.clone())
        .unwrap_or_default();
    let others = state
        .empires
        .iter()
        .filter(|e| Some(e.id) != player && e.alive)
        .filter(|e| e.controller == moo3_sim::Controller::Human)
        .map(|e| (e.id.0 as u8, e.name.clone()))
        .collect();
    (me, others)
}

/// A key as the text boxes take it; `None` for Escape.
/// Whether a key is Escape: [`typed`] gives `None` for keys without
/// words too (Shift, Num Lock), which must not count as Escape.
/// Whether this is a press of Ctrl and the 2 above the letters, whatever
/// they would write (`0x4d22e0` asks for the key).
fn stops_auto_run(event: &WindowEvent, mods: winit::keyboard::ModifiersState) -> bool {
    use winit::keyboard::{KeyCode, PhysicalKey};
    let WindowEvent::KeyboardInput { event, .. } = event else {
        return false;
    };
    let two = event.physical_key == PhysicalKey::Code(KeyCode::Digit2);
    two && event.state == ElementState::Pressed && mods.control_key()
}

/// Saves what `renderer` draws as a PNG file named by the time.
fn save_picture(renderer: &mut render::Renderer, camera: &Camera) -> Result<(), String> {
    let png = renderer.picture(camera)?.to_png()?;
    let path = moo3_client::saves::picture_path(&jiff::Zoned::now());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))
}

/// What the map does while the key pressed is held, and the hot key the
/// press is, with the keys `mods` down.
fn hot_key(
    event: &winit::event::KeyEvent,
    mods: winit::keyboard::ModifiersState,
) -> (
    Option<moo3_client::hotkeys::MapMove>,
    Option<moo3_client::hotkeys::HotKey>,
) {
    use moo3_client::hotkeys::{character, held_character, held_named, named, Named, With};
    let with = With {
        shift: mods.shift_key(),
        ctrl: mods.control_key(),
        alt: mods.alt_key(),
    };
    let key = match &event.logical_key {
        Key::Character(c) => {
            let Some(c) = c.chars().next() else {
                return (None, None);
            };
            let pad = event.location == winit::keyboard::KeyLocation::Numpad;
            return (held_character(c, pad), character(c, with));
        }
        Key::Named(NamedKey::Space) => Named::Space,
        Key::Named(NamedKey::Enter) => Named::Enter,
        Key::Named(NamedKey::Tab) => Named::Tab,
        Key::Named(NamedKey::ArrowLeft) => Named::Left,
        Key::Named(NamedKey::ArrowRight) => Named::Right,
        Key::Named(NamedKey::ArrowUp) => Named::Up,
        Key::Named(NamedKey::ArrowDown) => Named::Down,
        Key::Named(NamedKey::Home) => Named::Home,
        Key::Named(NamedKey::End) => Named::End,
        Key::Named(NamedKey::PageUp) => Named::PageUp,
        Key::Named(NamedKey::Insert) => Named::Insert,
        Key::Named(NamedKey::F1) => Named::Function(1),
        Key::Named(NamedKey::F2) => Named::Function(2),
        Key::Named(NamedKey::F3) => Named::Function(3),
        Key::Named(NamedKey::F4) => Named::Function(4),
        Key::Named(NamedKey::F5) => Named::Function(5),
        Key::Named(NamedKey::F6) => Named::Function(6),
        Key::Named(NamedKey::F7) => Named::Function(7),
        Key::Named(NamedKey::F8) => Named::Function(8),
        Key::Named(NamedKey::F9) => Named::Function(9),
        _ => return (None, None),
    };
    (held_named(key), named(key, with))
}

/// What the player does on the SHIP TASK FORCE screen: a click at a point,
/// with the right button or not, or a key (`None` for Escape).
enum TaskForceAct {
    Click([f32; 2], bool),
    Key(Option<moo3_client::setup::Key>),
    /// The left button let go.
    Drop([f32; 2]),
}

/// How far right of the design panel's NAME box's left edge `q` is, when it
/// is on it.
fn design_name_at(areas: &[moo3_client::screen::Area], q: [f32; 2]) -> Option<f32> {
    let details = areas.iter().find(|a| a.name == "DetlRect")?;
    let (at, [wide, high]) = main_screen::DESIGN_NAME_BOX;
    let [x, y] = [0, 1].map(|i| q[i] - details.at[i] - at[i]);
    ((0.0..wide).contains(&x) && (0.0..high).contains(&y)).then_some(x)
}

fn is_escape(event: &winit::event::KeyEvent) -> bool {
    event.logical_key == Key::Named(NamedKey::Escape)
}

/// What a key does in a box that is typed in: every such box goes by this.
fn typed(
    event: &winit::event::KeyEvent,
    held: winit::keyboard::ModifiersState,
) -> Option<moo3_client::setup::Key> {
    use moo3_client::setup::Key as K;
    match &event.logical_key {
        Key::Named(NamedKey::Escape) => None,
        Key::Named(NamedKey::Backspace) => Some(K::Backspace),
        Key::Named(NamedKey::Delete) => Some(K::Delete),
        Key::Named(NamedKey::ArrowLeft) => Some(K::Left),
        Key::Named(NamedKey::ArrowRight) => Some(K::Right),
        Key::Named(NamedKey::Home) => Some(K::Home),
        Key::Named(NamedKey::End) => Some(K::End),
        Key::Named(NamedKey::Tab) => Some(K::Tab),
        Key::Named(NamedKey::Enter) => Some(K::Enter),
        _ => {
            #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
            let text = {
                use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
                event.text_with_all_modifiers()
            };
            #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
            let text = event.text.as_deref();
            K::typed(text, held.control_key(), held.alt_key())
        }
    }
}

fn main() -> ExitCode {
    let code = run();
    // The last saves get their states before the program ends.
    moo3_client::saves::finish_storing();
    code
}

fn run() -> ExitCode {
    let mut args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // With no install named, look for the original where GOG put it.
    let named =
        std::env::var_os(moo3_data::install::INSTALL_DIR_ENV).is_some_and(|v| !v.is_empty());
    if args.install.is_none() && !named {
        args.install = moo3_client::locate::find().map(|p| p.display().to_string());
    }
    let install = match &args.install {
        Some(dir) => moo3_data::Install::open(dir).ok(),
        None => moo3_data::Install::from_env().and_then(Result::ok),
    };
    // Each game made here is a new galaxy, unless `--seed` was given. The
    // opening game of a run that says what to play keeps the default seed,
    // but one hosted to be played is new too.
    let mut seeds = moo3_client::seeds::Seeds::new(args.seed_given.then_some(args.seed));
    let scripted = args.screenshot.is_some() || args.turns > 0;
    if args.menu || (args.host.is_some() && !scripted) {
        args.seed = seeds.next_game();
    }
    // With a window to show how far it is, a save opens in it; what is asked to
    // happen in the game first needs it here.
    let is_port = |w: &String| !w.to_lowercase().ends_with(".gam");
    let shown = args.screenshot.is_none()
        && args.turns == 0
        && args.battle.is_none()
        && args.open.is_none()
        && args.layout.is_none();
    let load_first = args.load.take_if(|w| shown && is_port(w));
    let networked = !args.multiplayer && (args.host.is_some() || args.join.is_some());
    let record;
    let mut last = None;
    let (mut state, player, net) = if let Some(wanted) = &args.load {
        match load_game(wanted, args.install.as_deref(), args.slot, &told_on_console) {
            Ok((state, player, save, played)) => {
                record = Some(save);
                last = played;
                (state, player, None)
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else if networked {
        match network_game(&args, install.as_ref()) {
            Ok((state, me, turns, save)) => {
                record = Some(save);
                (state, Some(me), Some(turns))
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        let settings = moo3_net::Settings::new(
            args.galaxy.as_deref().unwrap_or_default(),
            args.stars,
            DIFFICULTY,
        );
        let config = match game_config(&settings, args.install.as_deref()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        // Eight empires on the races of the first eight choices.
        let mut empires = new_game_empires(None, 7, &[]);
        if args.play {
            empires[0].controller = Controller::Human;
        }
        let state = GameState::with_empires(args.seed, &config, &empires);
        // Slot 0 is the New Orions; the first player's empire is slot 1.
        let player = args
            .play
            .then(|| state.empires.get(1).map(|e| e.id))
            .flatten();
        let v = versions(install.as_ref());
        let start = moo3_net::StartGame {
            settings,
            seed: args.seed,
            empires,
            people: player
                .and_then(|p| u8::try_from(p.0).ok())
                .map(|slot| (0, slot, args.name.clone()))
                .into_iter()
                .collect(),
        };
        record = Some(moo3_net::SaveGame::new(v.build, v.data, start));
        (state, player, None)
    };
    // `--battle`: stage a battle before any `--turns`.
    let staged = match args.battle {
        Some(staging) => {
            // The player's empire, else the first (slot 0 is the New Orions).
            let attacker =
                player.or_else(|| state.empires.iter().skip(1).find(|e| e.alive).map(|e| e.id));
            let star = args.battle_star.map(moo3_core::StarId);
            let staged = attacker
                .ok_or_else(|| "no empire to attack with".to_owned())
                .and_then(|a| moo3_sim::staging::stage_battle(&mut state, a, star, staging));
            match staged {
                Ok(b) => {
                    eprintln!(
                        "staged {} at star {} ({}) against empire {}, task forces {:?}{}",
                        match staging {
                            Staging::Space => "a space battle",
                            Staging::Invade => "an invasion",
                            Staging::Undefended => "an undefended invasion",
                        },
                        b.star.0,
                        state
                            .galaxy
                            .names
                            .get(b.star.0 as usize)
                            .map_or("", String::as_str),
                        b.defender.0,
                        b.task_forces.iter().map(|t| t.0).collect::<Vec<_>>(),
                        b.orbit.map_or(String::new(), |o| format!(
                            ", land at orbit {o}, {} escort ships added",
                            b.escorts
                        )),
                    );
                    Some(b)
                }
                Err(e) => {
                    eprintln!("error: --battle: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        None => None,
    };
    let mut hud = Hud::load(
        install.as_ref(),
        player.and_then(|e| state.empire(e)).map_or(1, |e| e.flag),
        args.layout.as_deref(),
    );
    hud.open = args.open.clone();
    hud.tech_tab_opens(&state);
    // `--open chat` shows the network game's chat panel, with a line in it.
    if args.open.as_deref() == Some(moo3_client::hotkeys::LAYOUT) {
        hud.open = None;
        hud.hot_list = true;
    }
    if args.open.as_deref() == Some(moo3_client::chat::PANEL) {
        hud.open = None;
        hud.chat.open = true;
        hud.chat.hear("Another empire", "hello");
    }
    // `--open WaitPlyr` shows a network game's wait for the other players,
    // and `--open NetworkDisconnected_Error` its end.
    if args.open.as_deref() == Some(main_screen::WAIT_PLAYERS) {
        hud.open = None;
        hud.waiting = true;
        hud.ended.extend(player);
    }
    if args.open.as_deref() == Some(main_screen::NET_LOST) {
        hud.open = None;
        hud.net_lost = true;
    }
    hud.settings = moo3_client::options::Options::load(&moo3_client::options::path());
    if args.menu {
        hud.front = Some(Front::Menu);
    }
    if args.multiplayer {
        hud.setup = Some(setup_screen(&args.name));
    }
    let mut session = Session::new(state, player);
    if net.is_some() {
        hud.host_scheduler = record.as_ref().map(scheduler_of);
    }
    hud.new_game_notes(record.as_ref());
    hud.saved_sitrep(
        record.as_ref(),
        last.as_ref(),
        session.view(),
        session.player,
    );
    if args.open.is_none() && staged.is_none() {
        hud.galaxy_opens(session.view(), session.player);
    }
    let new = record.as_ref().is_some_and(new_game);
    if let Some(record) = record {
        session.keep(record);
    }
    session.came_from = last.map(|l| l.before);
    hud.list_fleets(session.view());
    session.staged = staged.is_some();
    let told = std::env::var_os("MOO3_SAVE_DIR").is_some();
    let auto_dir =
        autosaves(args.screenshot.is_none(), args.menu, told).then(moo3_client::saves::dir);
    let auto_dir = auto_dir.as_deref();
    // The game behind the main menu is nobody's.
    // Nor is the one until the save is open.
    if new && !args.menu && !args.multiplayer && load_first.is_none() {
        autosave(auto_dir, &session, &hud.notes);
    }
    let mut net = net;
    for _ in 0..args.turns {
        match &mut net {
            Some(turns) => {
                let before = session.state.clone();
                let Some(mine) = session.send_orders() else {
                    break;
                };
                // Nobody watches the battles here.
                turns.end_turn_unwatched(before, mine);
                match turns.wait() {
                    Some(Ok((after, report, orders))) => {
                        session.state = after;
                        session.recorded(&orders, &report);
                        autosave(auto_dir, &session, &hud.notes);
                        hud.turn_done(&session, &report);
                    }
                    Some(Err(e)) => {
                        eprintln!("error: network game: {e}");
                        return ExitCode::FAILURE;
                    }
                    None => break,
                }
            }
            None => {
                hud.end_turn(&mut session);
                autosave(auto_dir, &session, &hud.notes);
            }
        }
    }
    if let (Some(moo3_client::end_game::LAYOUT), Some(me)) = (args.open.as_deref(), player) {
        hud.open = None;
        let won = moo3_client::end_game::Ending::Won(0);
        hud.open_end_game(won, session.view(), session.view(), me);
    }
    if let Some(path) = &args.screenshot {
        // START GAME can make another game here.
        let mut player = player;
        let borders = args.borders;
        hud.borders = borders;
        let draw_scene = |state: &GameState, player| {
            let mut scene = Scene::build_for(state, player);
            if borders {
                scene.show_borders(state, player);
            }
            scene
        };
        let mut scene = draw_scene(session.view(), player);
        let mut camera = Camera::new(args.size);
        open_view(&mut camera, &scene, session.view(), player);
        // What moves is shown at its end, or `MOO3_SCREEN_AT` seconds after
        // the last click (or since the game opened).
        let moved = std::env::var("MOO3_SCREEN_AT").ok();
        let moved = moved
            .and_then(|v| v.parse::<f32>().ok())
            .map(|v| std::time::Duration::from_secs_f32(v.clamp(0.0, 3600.0)));
        for (i, &(at, right, double)) in args.clicks.iter().enumerate() {
            // As the window has it (`App::refresh`): a turn an earlier
            // click ended can be fought again with orders.
            hud.lead = session.can_replay() && net.is_none();
            // The Resolving panel a click put up has gone by the next.
            hud.resolving = None;
            // A right click ends the battle on the screen.
            if right && hud.battle.is_some() {
                hud.close_battle();
                continue;
            }
            // Another picks something in it, or works its panel.
            if let (Some(view), Some(me)) = (&mut hud.battle, player) {
                view.time = args.battle_time;
                hud.battle_pick(me, at, args.size);
                continue;
            }
            hud.ready_siege(session.view());
            hud.rest(session.view(), player, session.queued());
            // Laying out first places the screens for the click.
            hud.pictures(session.view(), player, session.queued(), &camera);
            hud.double = double;
            let mut click = || hud.click(at, right, session.view(), player, session.queued());
            let (used, order) = if right {
                click()
            } else {
                moo3_client::thumb::press(at, click)
            };
            for order in hud.withdrawn.drain(..) {
                eprintln!("taken back: {order:?}");
                session.withdraw(&order);
            }
            let closing = hud.school_orders(session.view(), false);
            let more = hud.ground_orders.drain(..).chain(closing);
            for order in order.into_iter().chain(more) {
                eprintln!("order: {order:?}");
                session.queue(order);
            }
            for order in hud.budget_orders(session.view(), player, session.queued(), false) {
                eprintln!("order: {order:?}");
                session.queue(order);
            }
            if let Some((_, to)) = args.drags.iter().find(|d| d.0 == i + 1) {
                if moo3_client::thumb::held().is_some() {
                    // Laid out again, as the window is after a press.
                    hud.pictures(session.view(), player, session.queued(), &camera);
                    let q = [0, 1].map(|i| (to[i] - hud.fit.1[i]) / hud.fit.0);
                    hud.drag_thumb(q, session.view(), player, session.queued());
                } else if let Some(held) = &mut hud.panel_held {
                    let q = [0, 1].map(|i| (to[i] - hud.fit.1[i]) / hud.fit.0);
                    held.pull(q);
                } else if hud.budget_drag(*to, session.view(), player, session.queued()) {
                    for order in hud.ground_orders.drain(..) {
                        eprintln!("order: {order:?}");
                        session.queue(order);
                    }
                } else if !hud.school_drop(*to, session.view(), player, session.queued()) {
                    hud.ship_drop(*to, session.view(), player);
                    let (state, queued) = (session.view(), session.queued());
                    let (_, order) = hud.planet_drop(*to, state, player, queued);
                    for old in hud.withdrawn.drain(..) {
                        eprintln!("taken back: {old:?}");
                        session.withdraw(&old);
                    }
                    for order in order.into_iter().chain(hud.ground_orders.drain(..)) {
                        eprintln!("order: {order:?}");
                        session.queue(order);
                    }
                }
            }
            hud.tech_held = None;
            hud.budget_sliders.release();
            moo3_client::thumb::release();
            hud.drop_panel((session.view(), player, session.queued()));
            let missions = std::mem::take(&mut hud.mission_out);
            if !missions.is_empty() {
                if let Some((_, report)) = session.replay_turn(missions) {
                    autosave(auto_dir, &session, &hud.notes);
                    hud.turn_again(&session, &report);
                }
            }
            // A ground battle's report is told as far as --battle-time.
            if let Some(told) = hud.ground.as_mut().and_then(|w| w.report_mut()) {
                told.advance(args.battle_time, |_| None);
            }
            // The front screens lead on to each other here too.
            let mut start = None;
            match hud.front_act.take() {
                Some(FrontAct::Menu(moo3_client::menu::Choice::NewGame)) => {
                    hud.open_race_screen(0, "");
                }
                Some(FrontAct::Menu(moo3_client::menu::Choice::QuickGame)) => {
                    // The last game's setup starts at once; with none,
                    // the race screen.
                    if let Some((choice, name)) = hud.quick_game() {
                        start = Some((choice, name, hud.game_choices.clone()));
                    }
                }
                Some(FrontAct::Menu(moo3_client::menu::Choice::LoadGame)) => {
                    use moo3_client::saves::{self, Mode, Panel};
                    hud.saves = Some(
                        Panel::open(Mode::Load, saves::dir(), "")
                            .with_originals(hud.originals.clone()),
                    );
                }
                Some(FrontAct::Menu(moo3_client::menu::Choice::Options)) => {
                    hud.options = Some(
                        moo3_client::options::Screen::new(&hud.settings)
                            .with_names(hud.strings.as_ref()),
                    );
                }
                Some(FrontAct::Menu(moo3_client::menu::Choice::Credits)) => {
                    // A screenshot shows the first page faded in and half
                    // a second (`MOO3_CREDITS_AT` seconds) after.
                    let at = std::env::var("MOO3_CREDITS_AT")
                        .ok()
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(1.5);
                    let now = std::time::Instant::now();
                    let opened = now
                        .checked_sub(std::time::Duration::from_secs_f32(at.max(0.0)))
                        .unwrap_or(now);
                    hud.front = Some(Front::Credits(opened));
                }
                Some(FrontAct::Race(moo3_client::choose_race::Done::Choose {
                    choice,
                    name,
                    banner,
                })) => {
                    hud.banner = banner;
                    hud.race_picks = None;
                    hud.open_new_game(choice, &name);
                }
                Some(FrontAct::Race(moo3_client::choose_race::Done::Customize {
                    choice,
                    name,
                    banner,
                })) => {
                    hud.banner = banner;
                    hud.open_race_picks(choice, &name);
                }
                Some(FrontAct::EndGame) => hud.leave_end(),
                Some(FrontAct::RacePicks(_)) if hud.picks_in_game => {
                    hud.picks_in_game = false;
                    hud.front = None;
                }
                Some(FrontAct::RacePicks(moo3_client::race_picks::Done::Confirm)) => {
                    if let Some(Front::RacePicks(s)) = hud.front.clone() {
                        hud.race_picks = Some((s.card.choice, s.picks.clone()));
                        hud.open_new_game(s.card.choice, s.name.text.trim());
                    }
                }
                Some(FrontAct::NewGame(moo3_client::new_game::Done::Start)) => {
                    if let Some(Front::NewGame(s)) = hud.front.take() {
                        start = Some((s.race.choice, s.name.clone(), s.choices.clone()));
                    }
                }
                _ => {}
            }
            if let Some((choice, name, choices)) = start {
                hud.front = None;
                let made = menu_game(
                    args.install.as_deref(),
                    seeds.next_game(),
                    &hud.race_list,
                    (choice, &name, hud.banner),
                    hud.picks_for(choice),
                    &choices,
                );
                match made {
                    Ok((state, me, record)) => {
                        session = Session::new(state, me);
                        hud.new_game_notes(Some(&record));
                        session.keep(record);
                        hud.list_fleets(session.view());
                        autosave(auto_dir, &session, &hud.notes);
                        player = me;
                        scene = draw_scene(session.view(), player);
                        open_view(&mut camera, &scene, session.view(), player);
                    }
                    Err(e) => eprintln!("error: the new game: {e}"),
                }
            }
            if let Some(a) = &mut hud.assets {
                a.model_time = args.battle_time;
            }
            for order in hud.plan_acts(session.view(), player, session.queued()) {
                session.queue(order);
            }
            // Saving works here too (loading needs the window).
            for act in std::mem::take(&mut hud.save_acts) {
                use moo3_client::saves::{self, Act};
                match (act, save_of(&session, &hud.notes)) {
                    (Act::Save(_), _) if session.staged => {
                        eprintln!("error: a staged battle cannot be saved");
                    }
                    (Act::Save(path), Some(save)) => match saves::write(&path, &save) {
                        Ok(()) => {
                            store_state(&path, save, &session, false);
                            hud.saves = None;
                        }
                        Err(e) => eprintln!("error: saving: {e}"),
                    },
                    (Act::Close, _) => hud.saves = None,
                    _ => {}
                }
            }
            if std::mem::take(&mut hud.end_turn) {
                hud.end_turn(&mut session);
                autosave(auto_dir, &session, &hud.notes);
            }
            let star = hud.star_under(session.view(), player, session.queued(), &camera, at);
            let sent = star
                .filter(|_| !used && !right)
                .and_then(|to| hud.fleet_panel_send(session.view(), player, session.queued(), to));
            let fleet = sent.is_none()
                && !used
                && !right
                && hud.open_fleet_panel(session.view(), player, session.queued(), &camera, at);
            if let Some(orders) = sent {
                hud.fleet_panel_sent(session.view(), session.queued());
                for order in orders {
                    session.queue(order);
                }
            } else if !used && !right && !fleet {
                hud.fleet_panel = None;
                hud.pick_star(session.view(), star);
                let enters = |s: &moo3_core::StarId| {
                    moo3_client::system_screen::enters(session.view(), *s, player)
                };
                if let (true, Some(star)) = (double, star.filter(enters)) {
                    hud.open_system(session.view(), star, player);
                }
            }
        }
        if let Some(moved) = moved {
            let speed = moo3_client::slide::speed(hud.settings.lists[2]);
            let now = std::time::Instant::now();
            hud.slide_on(now, speed, session.view(), player, session.queued());
            hud.slide_on(now + moved, speed, session.view(), player, session.queued());
            hud.sitrep_blink = hud
                .sitrep_blink
                .map(|_| now.checked_sub(moved).unwrap_or(now));
        } else {
            hud.rest(session.view(), player, session.queued());
        }
        hud.lead = session.can_replay() && net.is_none();
        camera.turn_by(args.turn[0] / 360.0, args.turn[1] / 360.0);
        scene.routes = hud.routes(session.view(), player, session.queued(), &camera);
        if let Some(at) = args.hover {
            // Laying out first places the screens for the pointer.
            hud.pictures(session.view(), player, session.queued(), &camera);
            moo3_client::screen::set_lit(moo3_client::screen::shown_under(at).as_ref());
            // A help box, unless the option has them off.
            if moo3_client::help_text::delay(hud.settings.lists[1]).is_some() {
                let under = moo3_client::screen::help_under(at);
                hud.help.at(at, under, None, std::time::Instant::now());
                hud.help.ask();
            }
            // The star or ship picture there, and the way and the turns to a
            // star, with task forces picked.
            let free = hud.open.is_none()
                && moo3_client::screen::shown_under(at).is_none()
                && !hud.on_panel(at);
            hud.point_map(session.view(), player, session.queued(), &camera, at, free);
            scene.routes = hud.routes(session.view(), player, session.queued(), &camera);
        }
        if let Some(view) = &mut hud.battle {
            view.time = args.battle_time;
        }
        hud.ready_siege(session.view());
        // A little at a time, as the window does.
        for _ in 0..(args.battle_time * 25.0) as u32 {
            hud.advance_siege(0.04);
        }
        // An ambassador is caught at the first picture of their first clip.
        let viewed = hud.viewed(session.view(), player, session.queued());
        let talks = viewed.filter(|_| !args.no_movies);
        if let (Some(v), Some(i), Some(a)) = (talks, &install, &mut hud.assets) {
            match moo3_client::clips::Clips::open(&i.movies_mob()) {
                Ok(mut clips) => {
                    clips.view(Some(v.clone()));
                    while clips.playing() {
                        if let Some(p) = clips.picture(std::time::Instant::now()) {
                            a.show_clip(&v.still, &p);
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                }
                Err(e) => eprintln!("error: the ambassadors' clips: {e}"),
            }
        }
        let pictures = hud.pictures(session.view(), player, session.queued(), &camera);
        let detail = hud.settings.lists[4];
        return match render::screenshot(&scene, &camera, detail, &hud.stars, &pictures)
            .and_then(|b| std::fs::write(path, b).map_err(|e| format!("{path}: {e}")))
        {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let sound_from = if args.mute {
        None
    } else {
        match &args.install {
            Some(dir) => moo3_data::Install::open(dir).ok(),
            None => moo3_data::Install::from_env().and_then(Result::ok),
        }
    };
    let cursors = install.as_ref().map(moo3_data::Install::cursors);
    let movie_from = match (&install, args.no_movies) {
        (Some(i), false) => Some(i.movies_dir()),
        _ => None,
    };
    let clips = install
        .as_ref()
        .filter(|_| !args.no_movies)
        .and_then(|i| moo3_client::clips::Clips::open(&i.movies_mob()).ok());
    let mut app = App {
        session,
        autosaves: auto_dir.map(std::path::Path::to_path_buf),
        loading: None,
        load_first,
        load_only: false,
        audio: None,
        sound_from,
        movies: Default::default(),
        movie_from,
        movie: None,
        movie_picture: None,
        clips,
        model_step: None,
        frame: Default::default(),
        caret_shown: false,
        caret_since: None,
        caret_lit: true,
        map_start: std::time::Instant::now(),
        battle_step: None,
        report_step: None,
        siege_step: None,
        battle_drag: None,
        battle_press: None,
        net,
        fight: None,
        lobby: None,
        menu_home: args.menu,
        host: HostPlan {
            name: args.name.clone(),
            install: args.install.clone(),
            settings: moo3_net::Settings {
                galaxy: args.galaxy.clone().unwrap_or_default(),
                lanes: None,
                stars: args.stars,
                difficulty: 2,
                events: moo3_net::Settings::EVENTS,
                victories: moo3_net::Settings::VICTORIES,
                combat_timer: moo3_net::Settings::COMBAT_TIMER,
                specials: moo3_net::Settings::SPECIALS,
                turn_timer: moo3_net::Settings::TURN_TIMER,
                combats: moo3_net::Settings::COMBATS,
                scheduler: None,
            },
            seeds,
            at: args.host.clone().map_or_else(
                || format!("0.0.0.0:{}", moo3_net::DEFAULT_PORT),
                |h| match h.parse::<u16>() {
                    Ok(port) => format!("0.0.0.0:{port}"),
                    Err(_) => h,
                },
            ),
        },
        hud,
        camera: Camera::new([1280.0, 800.0]),
        map_seen: false,
        scene: Scene::default(),
        window: None,
        renderer: None,
        picture_due: false,
        cursors,
        pointers: Pointers::default(),
        pointer_in: false,
        edge_step: None,
        held: Vec::new(),
        held_step: None,
        held_clock: moo3_client::held::Clock::default(),
        held_button: None,
        held_on: None,
        pressed_when: None,
        cursor: [0.0; 2],
        front_held: false,
        hovered: None,
        dragging: false,
        panning: false,
        pressed_at: None,
        last_star_click: None,
        last_press: None,
        error: None,
    };
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: no event loop: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    match app.error {
        Some(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
        None => ExitCode::SUCCESS,
    }
}

/// Cuts pictures at the right and bottom of a `frame` that starts at the
/// origin.
fn clip(out: &mut [Placed], frame: [f32; 2]) {
    for p in out.iter_mut() {
        let (w, h) = (p.size[0], p.size[1]);
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let fx = ((frame[0] - p.at[0]) / w).clamp(0.0, 1.0);
        let fy = ((frame[1] - p.at[1]) / h).clamp(0.0, 1.0);
        if fx < 1.0 || fy < 1.0 {
            let iw = (p.image.width as f32 * fx).round() as u32;
            let ih = (p.image.height as f32 * fy).round() as u32;
            p.image = p.image.crop(0, 0, iw, ih);
            p.size = [w * fx, h * fy];
        }
    }
}

/// A dark, opaque rect, behind parts the layouts leave see-through.
/// A line of words around a middle, in layout coordinates.
fn line(
    painter: &mut InstallPainter,
    words: &str,
    size: f32,
    middle: [f32; 2],
    colour: Option<[u8; 3]>,
) -> Option<Placed> {
    use moo3_client::screen::{Align, Painter};
    let style = TextStyle {
        words: String::new(),
        key: None,
        size,
        font: 1,
        align: Align::Centre,
        valign: Align::Centre,
        wrap: false,
        breaks: false,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        colour,
    };
    let image = painter.text(words, &style)?;
    let size = [image.width, image.height].map(|v| v as f32 / painter.scale);
    Some(Placed {
        image,
        at: [0, 1].map(|i| middle[i] - size[i] / 2.0),
        size,
    })
}

/// The HISTORY panel's box of what is graphed, at `q`.
fn graph_box(
    parts: &[moo3_client::screen::Area],
    q: [f32; 2],
) -> Option<&moo3_client::screen::Area> {
    moo3_client::screen::hit(parts, q).filter(|a| a.name == main_screen::GRAPH_BY)
}

/// Puts the bars of a HISTORY panel at `at` in its view: the graph's two and
/// the list's.
fn history_bars(
    h: &main_screen::HistoryView,
    panel: &moo3_data::layout::Layout,
    at: [f32; 2],
    state: &GameState,
    me: EmpireId,
    view: &mut View,
) {
    let parts = moo3_client::screen::areas(panel, at, view);
    let part = |name: &str| parts.iter().find(|a| a.name == name);
    if let Some(rect) = part(main_screen::GRAPH_RECT) {
        let size = main_screen::history_graph(state, me, h, rect.size).size;
        let [across, down] = main_screen::graph_fits(size, rect.size);
        let [foot, side] = main_screen::GRAPH_THUMBS;
        h.across.show_thumb(foot, across, view);
        h.down.show_thumb(side, down, view);
    }
    if let Some(thumb) = moo3_client::screen::bar_name(panel, main_screen::HISTORY_LIST) {
        let rows = main_screen::history_list(state, me, h.all).len();
        h.list
            .show_thumb(&thumb, main_screen::history_fit(rows), view);
    }
}

/// A press at `q` on the HISTORY graph in `rect` or on its bars, one along
/// its foot and one down its side, a pixel from it. Whether it was.
fn graph_press(
    h: &mut main_screen::HistoryView,
    rect: &moo3_client::screen::Area,
    q: [f32; 2],
    state: &GameState,
    me: EmpireId,
) -> bool {
    let on = [q[0] - rect.at[0], q[1] - rect.at[1]];
    let inside = [0, 1].map(|i| (0.0..rect.size[i]).contains(&on[i]));
    let bar = [0, 1].map(|i| {
        let from = rect.size[i] + 1.0;
        (from..from + scroll_bar::WIDE).contains(&on[i])
    });
    let size = main_screen::history_graph(state, me, h, rect.size).size;
    let [across, down] = main_screen::graph_fits(size, rect.size);
    match (inside, bar) {
        ([true, true], _) => h.pick_turn(state, on[0], size, rect.size),
        ([true, _], [_, true]) => h.across = h.across.press(on[0], across),
        ([_, true], [true, _]) => h.down = h.down.press(on[1], down),
        _ => return false,
    }
    true
}

/// A click at `q` on a HISTORY panel laid out as `parts`: its empires,
/// then its arrows, grid and graph. Whether it was on one of them.
fn history_press(
    (history, pick): (
        &mut main_screen::HistoryView,
        &mut Option<main_screen::Shown>,
    ),
    keys: winit::keyboard::ModifiersState,
    parts: &[moo3_client::screen::Area],
    q: [f32; 2],
    state: &GameState,
    player: Option<EmpireId>,
) -> bool {
    let list = parts.iter().find(|a| a.name == main_screen::HISTORY_LIST);
    if let (Some(list), Some(me)) = (list, main_screen::shown_empire(state, player)) {
        let inside = q[0] >= list.at[0]
            && q[0] < list.at[0] + 171.0
            && q[1] >= list.at[1]
            && q[1] < list.at[1] + list.size[1];
        if inside {
            let empires = main_screen::history_list(state, me, history.all);
            let above = history.list.above(main_screen::history_fit(empires.len()));
            let row = ((q[1] - list.at[1] + above) / main_screen::HISTORY_ROW_STEP) as usize;
            if let Some(&e) = empires.get(row) {
                // Its tick box takes it off the graph or back on
                // (`IncEmprB`); the rest of the row analyses it.
                if q[0] < list.at[0] + 22.0 {
                    let hidden = &mut history.hidden;
                    match hidden.iter().position(|h| *h == e) {
                        Some(i) => {
                            hidden.remove(i);
                        }
                        None => hidden.push(e),
                    }
                } else {
                    *pick = Some(e);
                }
            }
            return true;
        }
        if scroll_bar::over(list, q) {
            moo3_client::screen::hit(parts, q);
            let rows = main_screen::history_list(state, me, history.all).len();
            let fit = main_screen::history_fit(rows);
            history.list = history.list.press(q[1] - list.at[1], fit);
            return true;
        }
    }
    let name = moo3_client::screen::hit(parts, q).map(|a| a.name.clone());
    let rect = parts.iter().find(|a| a.name == main_screen::GRAPH_RECT);
    if let (Some(rect), Some(me)) = (rect, main_screen::shown_empire(state, player)) {
        if graph_press(history, rect, q, state, me) {
            return true;
        }
    }
    name.is_some_and(|n| history_click(history, keys, &n, state))
}

/// The HISTORY tab's arrows and tick box: the turn shown, the Y scale and
/// the grid. True when it was one of them.
fn history_click(
    h: &mut main_screen::HistoryView,
    keys: winit::keyboard::ModifiersState,
    name: &str,
    state: &GameState,
) -> bool {
    let (shift, ctrl) = (keys.shift_key(), keys.control_key());
    match name {
        main_screen::TURN_BACK | main_screen::TURN_ON => {
            h.step_turn(state, name == main_screen::TURN_BACK, shift, ctrl);
        }
        main_screen::Y_SCALE_DOWN | main_screen::Y_SCALE_UP => {
            h.step_scale(name == main_screen::Y_SCALE_DOWN, shift, ctrl);
        }
        main_screen::SHOW_GRID => h.grid = !h.grid,
        _ => return false,
    }
    true
}

/// A line of words from its top left, in layout coordinates.
fn label(
    painter: &mut InstallPainter,
    words: &str,
    size: f32,
    at: [f32; 2],
    colour: Option<[u8; 3]>,
) -> Option<Placed> {
    use moo3_client::screen::{Align, Painter};
    let style = TextStyle {
        words: String::new(),
        key: None,
        size,
        font: 1,
        align: Align::Left,
        valign: Align::Left,
        wrap: false,
        breaks: false,
        one_line: false,
        inset: 0.0,
        drop: 0.0,
        colour,
    };
    let image = painter.text(words, &style)?;
    let size = [image.width, image.height].map(|v| v as f32 / painter.scale);
    Some(Placed { image, at, size })
}

/// Which letter of `words`, in the text box of a layout (laid out where the
/// second says) under `q`, a click there puts the cursor before; `None` with
/// no box there.
#[allow(clippy::type_complexity)]
fn letter_clicked(
    (assets, fonts): (
        &mut Option<Assets>,
        &mut HashMap<String, Option<moo3_client::image::Face>>,
    ),
    (layout, origin): (&moo3_data::layout::Layout, [f32; 2]),
    q: [f32; 2],
    words: &str,
) -> Option<usize> {
    let (x, style) = moo3_client::screen::edit_at(layout, origin, q)?;
    let Some(assets) = assets else {
        return Some(words.chars().count());
    };
    let mut painter = InstallPainter {
        assets,
        fonts,
        scale: 1.0,
    };
    let letters = moo3_client::screen::letters_before(words, x, &style, &mut painter);
    Some(letters)
}

/// One colour over `at`/`size`.
fn solid(rgba: [u8; 4], at: [f32; 2], size: [f32; 2]) -> Placed {
    let mut image = moo3_client::image::Image::new(1, 1);
    image.rgba = rgba.to_vec();
    Placed { image, at, size }
}

/// Which way the wheel moves a list: a step down for a turn towards the
/// player, and one step however far it was turned at once, as the original
/// reads it once a frame (`0x706c10`).
fn wheel_notch(turned: f32) -> isize {
    (-turned).round().clamp(-1.0, 1.0) as isize
}

/// The flags, swatches and colour menu CHOOSE PLAYER RACE draws over its
/// layout; `menu` is the colour menu's layout.
fn race_extras(
    painter: &mut InstallPainter,
    extras: &[choose_race::Extra],
    menu: Option<&moo3_data::layout::Layout>,
) -> Vec<Placed> {
    use choose_race::Extra;
    let to_u8 = |c: [f32; 4]| c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let mut out = Vec::new();
    for e in extras {
        match e {
            Extra::Flag {
                flag,
                at,
                size,
                cut,
                picked,
            } => {
                let (lo, hi) = ([cut[0], f32::MIN], [cut[1], f32::MAX]);
                let cut = |p| moo3_client::image::clipped(p, lo, hi);
                if *picked {
                    // The template's `c4white_semi` lights the one picked.
                    out.extend(cut(solid([255, 255, 255, 80], *at, *size)));
                }
                let name = format!("Graphics/Player Flags/pflag{flag:02}_cr.png");
                if let Ok(image) = painter.assets.picture(&name) {
                    let (w, h) = (image.width as f32, image.height as f32);
                    let corner = [at[0] + (size[0] - w) / 2.0, at[1] + (size[1] - h) / 2.0];
                    out.extend(cut(Placed::at(image, corner)));
                }
            }
            Extra::Menu { at } => {
                if let Some(l) = menu {
                    // Laid out with its back (`PColrMnu`) at `at`; the
                    // swatches follow as extras.
                    let parts = moo3_client::screen::areas(l, [0.0, 0.0], &View::default());
                    let home = parts.first().map_or([0.0, 0.0], |a| a.at);
                    let view = View {
                        hide: vec!["Colors".into()],
                        ..View::default()
                    };
                    out.extend(lay_out(
                        l,
                        [at[0] - home[0], at[1] - home[1]],
                        &view,
                        painter,
                    ));
                } else {
                    out.push(dark_backing(*at, choose_race::COLOUR_MENU_SIZE));
                }
            }
            Extra::Swatch {
                colour,
                at,
                size,
                picked,
            } => {
                let c = moo3_client::scene::player_colour(*colour).unwrap_or([0.5, 0.5, 0.5, 1.0]);
                if *picked {
                    out.push(solid(
                        [255, 255, 255, 255],
                        [at[0] - 2.0, at[1] - 2.0],
                        [size[0] + 4.0, size[1] + 4.0],
                    ));
                }
                out.push(solid(to_u8(c), *at, *size));
            }
        }
    }
    out
}

/// The temperature index and atmosphere a planet's pictures go by.
fn rounded_climate(body: &moo3_sim::system::Body) -> [i64; 2] {
    moo3_sim::population::climate(body).map(|v| v.round())
}

/// The names of the pictures of a planet's surface and clouds.
type Skin = (String, Option<String>);

/// The planet a siege's globe is of, and whether its ground battle's.
type Siege = (moo3_core::StarId, u8, bool);

/// A planet filling a picture `px` across, its climate's `map` round it.
fn ball(px: u32, map: Option<&Image>) -> Image {
    let half = px as f32 / 2.0;
    let mut c = moo3_client::battle_canvas::Canvas::new([px, px]);
    c.globe([half, half], half, map, 0.0);
    see_past(&mut c.image);
    c.image
}

/// A planet's map: its surface with its clouds over it (`0x4f3e40`), each
/// as solid as the stronger of its red and blue.
fn skin_map((surface, clouds): &Skin, painter: &mut InstallPainter<'_>) -> Option<Image> {
    let mut get = |name: &str| painter.assets.picture_named(name);
    let mut map = get(surface)?;
    let Some(over) = clouds.as_deref().and_then(get) else {
        return Some(map);
    };
    let (w, h) = (map.width.max(1), map.height.max(1));
    for (i, p) in map.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let at = (y * over.height / h * over.width + x * over.width / w) as usize * 4;
        let Some(&[r, g, b]) = over.rgba.get(at..at + 3).and_then(|c| c.first_chunk()) else {
            continue;
        };
        let solid = u32::from(r.max(b));
        for (under, c) in p.iter_mut().zip([r, g, b]) {
            let mixed = u32::from(c) * solid + u32::from(*under) * (255 - solid);
            *under = (mixed / 255) as u8;
        }
    }
    Some(map)
}

/// The black outside a planet's ball shows what is behind.
fn see_past(image: &mut Image) {
    for p in image.rgba.chunks_exact_mut(4) {
        if p[..3] == [0, 0, 0] {
            p[3] = 0;
        }
    }
}

fn dark_backing(at: [f32; 2], size: [f32; 2]) -> Placed {
    let mut image = moo3_client::image::Image::new(1, 1);
    image.rgba = vec![8, 12, 28, 255];
    Placed { image, at, size }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// QA: after a resize the map ran off towards where the pointer was
    /// before it.
    #[test]
    fn a_resize_forgets_where_the_pointer_was() {
        let moved = WindowEvent::CursorMoved {
            device_id: winit::event::DeviceId::dummy(),
            position: winit::dpi::PhysicalPosition::new(900.0, 400.0),
        };
        let resized = |w, h| WindowEvent::Resized(winit::dpi::PhysicalSize::new(w, h));
        assert!(pointer_in(false, &moved));
        assert!(!pointer_in(true, &resized(700, 860)));
        assert!(!pointer_in(true, &resized(0, 0)));
        assert!(pointer_in(true, &WindowEvent::Focused(true)));
        assert!(pointer_in(pointer_in(true, &resized(700, 860)), &moved));
    }

    /// A task force of `owner` at `star`, on no errand.
    fn force(state: &mut GameState, owner: u32, star: u32) -> moo3_core::TaskForceId {
        let id = moo3_core::TaskForceId(state.fleets.task_forces.len() as u32);
        state.fleets.task_forces.push(moo3_sim::fleet::TaskForce {
            id,
            owner: EmpireId(owner),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: moo3_core::StarId(star),
            rings: Default::default(),
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            troops: Vec::new(),
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: false,
            strike_orbit: None,
            landings: 0,
        });
        id
    }

    #[test]
    fn ship_pictures_stand_round_their_star() {
        let setups: Vec<_> = (0..8)
            .map(|i| moo3_sim::EmpireSetup {
                name: format!("E{i}"),
                controller: moo3_sim::Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &moo3_sim::GalaxyConfig::default(), &setups);
        s.fleets.task_forces.clear();
        let me = EmpireId(1);
        let theirs = force(&mut s, 2, 0);
        let mine = [force(&mut s, 1, 0), force(&mut s, 1, 0)];
        let going = force(&mut s, 1, 0);
        let mut camera = Camera::new([800.0, 600.0]);
        let star = moo3_client::scene::star_point(&s, moo3_core::StarId(0)).unwrap();
        camera.open_on([star[0], star[1]]);
        s.galaxy.stars[0].height = moo3_core::Fixed::ZERO;
        let orders = [Command::AddWaypoint {
            task_force: going,
            star: Some(moo3_core::StarId(1)),
        }];
        let all = ([0.0; 2], [800.0, 600.0]);
        let spots = |s: &GameState, camera: &Camera| {
            fleet_spots(s, Some(me), &orders, usize::MAX, camera, all)
                .into_iter()
                .map(|f| {
                    (
                        f.owner.0,
                        f.place,
                        f.off.map(|v| (v * 10.0).round() / 10.0),
                        f.forces,
                    )
                })
                .collect::<Vec<_>>()
        };
        // In the plane 25 pixels shrink to 25 x 25 / 31, up and right for
        // the first empire, right for the next; the player's own about to
        // leave are up and left.
        let expect = |k: f32| {
            let at = |p: [f32; 2]| p.map(|v| (v * k * 250.0 / 31.0).round() / 10.0);
            vec![
                (1, FleetPlace::Star, at([25.0, -25.0]), mine.to_vec()),
                (2, FleetPlace::Star, at([28.0, 0.0]), vec![theirs]),
                (1, FleetPlace::Leaving, at([-25.0, -25.0]), vec![going]),
            ]
        };
        // The other empire's shows only where the player's scan reached.
        let near = spots(&s, &camera);
        let want: Vec<_> = expect(1.0)
            .into_iter()
            .filter(|w| near.iter().any(|n| n.0 == w.0))
            .collect();
        assert_eq!(near, want);
        assert!(near.len() >= 2);
        // One away on an Antaran expedition is not at its star any more.
        for id in mine {
            s.fleets.task_forces[id.0 as usize].expedition = true;
        }
        let left = spots(&s, &camera);
        assert!(left.iter().all(|f| (f.0, f.1) != (1, FleetPlace::Star)));
        assert_eq!(left.len(), near.len() - 1);
        for id in mine {
            s.fleets.task_forces[id.0 as usize].expedition = false;
        }
        // Further out they close in: half as far at 2 pixels a parsec.
        camera.zoom = 2.0;
        let far = spots(&s, &camera);
        assert_eq!(far[0].2, expect(0.5)[0].2);
        // With no viewer all show, five places at most, the last for the rest.
        for e in 3..8 {
            force(&mut s, e, 0);
        }
        let crowd = fleet_spots(&s, None, &[], usize::MAX, &camera, all);
        assert_eq!(crowd.len(), 5);
        assert_eq!(crowd.iter().filter(|f| f.more).count(), 1);
    }

    /// The original's map lists the task forces when it is made and on `b`
    /// (`0x566fd0`), so one put together since is not on it.
    #[test]
    fn a_new_task_force_waits_for_the_map_to_list_it() {
        let (mut s, me, _) = a_game(7);
        let (me, star) = (me.unwrap(), moo3_core::StarId(0));
        s.fleets.task_forces.clear();
        let old = force(&mut s, me.0, star.0);
        let mut hud = Hud::load(None, 1, None);
        hud.main = true;
        hud.list_fleets(&s);
        let new = force(&mut s, me.0, star.0);
        let mut camera = Camera::new([800.0, 600.0]);
        let at = moo3_client::scene::star_point(&s, star).unwrap();
        camera.open_on([at[0], at[1]]);
        let all = ([0.0; 2], [800.0, 600.0]);
        let shown = |hud: &Hud| {
            let spots = fleet_spots(&s, Some(me), &[], hud.map_lists, &camera, all);
            spots.into_iter().flat_map(|f| f.forces).collect::<Vec<_>>()
        };
        // The `f` key opens the fleet panel without it.
        let stop = |hud: &mut Hud, key| {
            hud.press_key(key, &s, Some(me), &[], &mut camera.clone());
            hud.fleet_panel.as_ref().map(|p| p.forces.clone())
        };
        let fleet = moo3_client::hotkeys::HotKey::Fleet { back: false };
        assert_eq!(shown(&hud), vec![old]);
        assert_eq!(stop(&mut hud, fleet), Some(vec![old]));
        stop(&mut hud, moo3_client::hotkeys::HotKey::Borders);
        assert_eq!(shown(&hud), vec![old, new]);
        assert_eq!(stop(&mut hud, fleet), Some(vec![old, new]));
    }

    #[test]
    fn a_saves_combat_timer_is_in_seconds() {
        assert_eq!(combat_minutes(600), Some(10));
        assert_eq!(combat_minutes(300), Some(5));
        assert_eq!(combat_minutes(-1), None);
    }

    /// Texts are as wide as in the original's 800 by 600 screenshots,
    /// from the first dark column to the last.
    #[test]
    fn texts_are_as_wide_as_the_originals() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = Assets::open(&install).unwrap();
        let (cn, bold, wide) = (
            "EurostileLTStd-Cn.otf",
            "EUBC____.ttf",
            "EurostileLTStd-BoldEx2.otf",
        );
        for (file, size, words, seen) in [
            (wide, 24.0, "GAME OPTIONS", 271.0),
            (wide, 14.0, "GENERAL OPTIONS:", 198.0),
            (wide, 14.0, "SPACE COMBAT OPTIONS:", 267.0),
            (cn, 12.0, "Don't remind", 57.0),
            (cn, 12.0, "High Color", 47.0),
            (cn, 12.0, "Thriving Ecosystem", 87.0),
            (cn, 12.0, "Active Volcanoes", 76.0),
            (cn, 14.0, "Hard Scrabble", 75.0),
            (cn, 14.0, "Subsistence", 64.0),
            (cn, 12.0, "Impose Sanctions: QX-214-ZEID", 147.0),
            (cn, 12.0, "Become the sole superpower", 131.0),
            (bold, 14.0, "GENERAL GAME GRAPHIC DETAIL:", 176.0),
            (bold, 14.0, "SPACE COMBAT GRAPHIC DETAIL:", 175.0),
        ] {
            let font = assets.font(file).unwrap();
            let spacing = spacing(file, size);
            // Four times as large, to measure to a quarter pixel.
            let px = spacing.height(&font) * 4.0;
            let i = Image::from_spaced_text(&font, px, Some(&spacing), words, [255; 3]);
            let inked =
                |x: &u32| (0..i.height).any(|y| i.rgba[((y * i.width + x) * 4 + 3) as usize] > 127);
            let first = (0..i.width).find(inked).unwrap();
            let last = (0..i.width).rev().find(inked).unwrap();
            let width = (last + 1 - first) as f32 / 4.0;
            assert!((width - seen).abs() <= 1.75, "{words}: {width}, not {seen}");
        }
    }

    /// The Finance screen's SELECTED OPTION INFORMATION breaks at the words
    /// the original's does, in a window of any size.
    #[test]
    fn a_text_breaks_where_the_originals_does() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = Assets::open(&install).unwrap();
        let words = "This setting allows the AI to spend between 33-67% of the empire \
            income on military uses. Spending outside this range will cause some unrest.";
        // From QA's capture of the original (800 by 600).
        let seen = [
            "This setting allows the AI to spend between 33-67% of the",
            "empire income on military uses. Spending outside this range will",
            "cause some unrest.",
        ];
        let layouts = Assets::layouts(&install).unwrap();
        let mut all = layouts.iter().flat_map(|(_, file)| &file.layouts);
        let budget = all.find(|l| l.name == "BudgetScreen_BigItems").unwrap();
        let style = moo3_client::screen::text_style(budget, [6.0, 5.0]).unwrap();
        for scale in [1.0, 4.0 / 3.0, 1.8, 2.0] {
            let mut fonts = HashMap::new();
            let mut painter = InstallPainter {
                assets: &mut assets,
                fonts: &mut fonts,
                scale,
            };
            let size = [302.0, 117.0];
            let lines = moo3_client::screen::lines_of(size, words, &style, &mut painter);
            assert_eq!(lines, seen, "at {scale}");
        }
    }

    /// One of the original's saves loads, plays a turn, saves and loads
    /// again to the same game.
    #[test]
    fn an_original_save_loads_plays_and_saves() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let wanted = first.path.to_string_lossy().into_owned();
        let (mut state, player, mut record, _) =
            load_game(&wanted, None, None, &|_, _| {}).unwrap();
        assert_eq!(state.turn, first.turns);
        let me = player.unwrap();
        assert_eq!(state.empires[me.0 as usize].controller, Controller::Human);
        // The save's own combat timer, for the turn and the record alike.
        let data = record.original.clone().unwrap();
        let header = moo3_data::gam::Save::parse("save", &data).and_then(|s| s.header("save"));
        let timer = combat_minutes(header.unwrap().settings[0]);
        assert_eq!(state.fleets.combat_timer, timer);
        assert_eq!(record.start.settings.combat_timer, timer);
        // The listing names the player's race.
        assert_eq!(
            moo3_client::saves::player_slot(&record).map(u32::from),
            Some(me.0)
        );
        let r = state.advance(&[]);
        record.record(&[], r.hash.full);
        let dir = std::env::temp_dir().join(format!("moo3-import-{}", std::process::id()));
        let path = moo3_client::saves::path_for(&dir, "imported");
        moo3_client::saves::write(&path, &record).unwrap();
        let (again, _, back, _) =
            load_game(&path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        assert_eq!(again.state_hash(), state.state_hash());
        assert_eq!(back.original, record.original);
        // A game imported before the timer was read has five minutes in its
        // record, and still plays again with them.
        let mut old = moo3_net::SaveGame::new(record.build, record.data, record.start.clone());
        old.original = Some(data);
        old.start.settings.combat_timer = Some(5);
        let mut state = start_state_from(&old.start, old.original.as_deref(), None).unwrap();
        let r = state.advance(&[]);
        old.record(&[], r.hash.full);
        moo3_client::saves::write(&path, &old).unwrap();
        let (again, _, _, _) = load_game(&path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        assert_eq!(again.fleets.combat_timer, Some(5));
        assert_eq!(again.state_hash(), state.state_hash());
        let _ = std::fs::remove_dir_all(&dir);
        // The Master's notes the original's save says the player saw.
        let mut hud = Hud::load(Some(&install), 1, None);
        assert!(!hud.note_list.is_empty());
        hud.new_game_notes(Some(&record));
        let bytes = record.original.as_deref().unwrap();
        let master = moo3_data::gam::Save::parse("t", bytes)
            .and_then(|s| s.small_sections("t"))
            .unwrap()
            .master;
        for (number, seen) in master {
            if hud.note_list.iter().any(|n| n.number == number) {
                assert_eq!(hud.notes.seen(number), seen, "note {number}");
            }
        }
    }

    fn note(number: u32, screen: u8, next: u32) -> moo3_data::rules::masters_notes::Note {
        moo3_data::rules::masters_notes::Note {
            key: format!("N{number}"),
            number,
            screen,
            size: 1,
            across: 1,
            down: 1,
            min_turn: 1,
            next,
        }
    }

    /// A Hud with three notes: one for the galaxy map, and a chain of two
    /// for the planet screen; and a game.
    fn notes_game() -> (Hud, GameState) {
        let mut hud = Hud::load(None, 1, None);
        hud.main = true;
        hud.settings.masters_notes = true;
        hud.note_list = vec![note(1, 0, 0), note(2, 4, 3), note(3, 4, 0)];
        hud.new_game_notes(None);
        let empires = new_game_empires(Some((0, "Me", Default::default())), 1, &[]);
        let config = GalaxyConfig {
            star_count: 12,
            ..GalaxyConfig::default()
        };
        (hud, GameState::with_empires(3, &config, &empires))
    }

    fn tag(s: &str) -> moo3_data::layout::Tag {
        let mut b = [b' '; 8];
        b[8 - s.len()..].copy_from_slice(s.as_bytes());
        moo3_data::layout::Tag(b)
    }

    /// A rect of a layout. Links: first child, parent, previous, next,
    /// first hook.
    fn rect(
        id: u32,
        name: &str,
        links: [u32; 5],
        at: [f32; 2],
        size: [f32; 2],
    ) -> moo3_data::layout::Node {
        use moo3_data::layout::{Kind, Node, Value};
        let float = |v: f32| Value::U32(v.to_bits());
        let mut values: Vec<Value> = links.into_iter().map(Value::U32).collect();
        values.extend([1.0, 1.0, 1.0, at[0], at[1], 0.0].map(float));
        values.extend([0; 3].map(Value::U16));
        values.extend([0.0, 0.0, 0.0, size[0], size[1], 0.0].map(float));
        Node {
            id,
            class: tag("EUINRECT"),
            name: tag(name),
            kind: Kind::Rect,
            values,
        }
    }

    /// LIST OF SPIES lies over the tabs that open it and AGENTS IN THE
    /// FIELD: they still take their clicks. The places are the original's.
    #[test]
    fn the_spy_lists_page_leaves_its_tabs_clickable() {
        use moo3_data::layout::{Kind, Layout, Node, Tag, Value};
        let opens = |id, owner, target: &str| Node {
            id,
            class: tag("SMRTAPTR"),
            name: tag(""),
            kind: Kind::Hook,
            values: vec![
                Value::U32(owner),
                Value::U32(0),
                Value::U32(0),
                Value::U8(1),
                Value::Strs(vec!["but_bevtab_lt_2pb".into()]),
                Value::Tag(Tag([0; 8])),
                Value::Str(target.into()),
                Value::Str(personnel::RIGHT_AT.into()),
            ],
        };
        let layout = |name: &str, nodes| Layout {
            name: name.into(),
            flags: 0,
            nodes,
        };
        let page = [380.0, 344.0];
        let screen = vec![
            rect(
                1,
                "espRRght",
                [2, 0, 0, 0, 0],
                [376.0, 109.0],
                [390.0, 370.0],
            ),
            rect(2, "espRApAF", [0, 1, 0, 3, 20], [5.0, 6.0], [156.0, 32.0]),
            opens(20, 2, personnel::AGENTS_TAB),
            rect(3, "espRApLS", [0, 1, 2, 4, 30], [230.0, 6.0], [155.0, 32.0]),
            opens(30, 3, personnel::SPIES_TAB),
            rect(
                4,
                personnel::RIGHT_AT,
                [5, 1, 3, 0, 0],
                [5.0, 26.0],
                [380.0, 324.0],
            ),
            rect(
                5,
                personnel::AGENTS_PANEL,
                [0, 4, 0, 0, 0],
                [0.0, -20.0],
                page,
            ),
        ];
        let list = vec![rect(1, "espListR", [0; 5], [0.0, -20.0], page)];

        let (mut hud, state) = notes_game();
        let me = Some(moo3_core::EmpireId(1));
        for l in [
            layout(personnel::SCREEN, Vec::new()),
            layout(personnel::ESPIONAGE_SCREEN, screen),
            layout(personnel::SPIES_TAB, list),
        ] {
            hud.all.insert(l.name.to_ascii_lowercase(), l);
        }
        hud.open = Some("MainUI_LeadersPanel_Frame".to_owned());
        // Where QA clicked.
        let (agents, spies) = ([452.0, 126.0], [705.0, 126.0]);
        for _ in 0..2 {
            assert_eq!(
                hud.personnel_click(spies, false, &state, me, &[]),
                Some(None)
            );
            assert!(hud.personnel.spy_list);
            // The tab of the open page leaves it open, and so does a click
            // on the page.
            for q in [spies, [500.0, 300.0]] {
                assert_eq!(hud.personnel_click(q, false, &state, me, &[]), Some(None));
                assert!(hud.personnel.spy_list);
            }
            assert_eq!(
                hud.personnel_click(agents, false, &state, me, &[]),
                Some(None)
            );
            assert!(!hud.personnel.spy_list, "AGENTS IN THE FIELD opens");
        }
    }

    /// The main screen's bars, as the original places them, and the two
    /// ASSEMBLY screens as one empty rect each.
    fn bars_game() -> (Hud, GameState) {
        use moo3_data::layout::{Kind, Layout, Node, Tag, Value};
        let mut nodes = Vec::new();
        // Its place in the file is its number; a hook's is 100 more.
        let mut put = |name: &str, links: [u32; 4], at, size, opens: &str| {
            let id = nodes.len() as u32 / 2 + 1;
            let [child, parent, before, after] = links;
            nodes.push(rect(
                id,
                name,
                [child, parent, before, after, id + 100],
                at,
                size,
            ));
            let mut values: Vec<Value> = [id, 0, 0].map(Value::U32).to_vec();
            values.extend([Value::U8(5), Value::Strs(Vec::new())]);
            values.push(Value::Tag(Tag([0; 8])));
            values.push(Value::Str(opens.into()));
            nodes.push(Node {
                id: id + 100,
                class: tag(if opens.is_empty() {
                    "CALBKATO"
                } else {
                    "SMRTAPTR"
                }),
                name: tag(""),
                kind: Kind::Hook,
                values,
            });
        };
        let tab = [97.0, 45.0];
        put("MainRect", [2, 0, 0, 0], [0.0; 2], [800.0, 600.0], "");
        put(
            main_screen::GAME_MENU,
            [8, 1, 0, 3],
            [2.0, 1.0],
            [116.0, 16.0],
            "",
        );
        put(
            main_screen::SITREP,
            [0, 1, 2, 4],
            [123.0, 1.0],
            [100.0, 16.0],
            "",
        );
        put(
            main_screen::TIME_DISPLAY,
            [0, 1, 3, 5],
            [220.0, 1.0],
            [128.0, 16.0],
            "",
        );
        put(
            moo3_client::encyclopedia::BUTTON,
            [0, 1, 4, 6],
            [572.0, 1.0],
            [136.0, 16.0],
            "",
        );
        put(
            main_screen::END_TURN,
            [0, 1, 5, 7],
            [705.0, -2.0],
            [90.0, 24.0],
            "",
        );
        put("empr_btn", [0, 1, 6, 0], [203.0, 555.0], tab, EMPIRE);
        put(
            main_screen::GAME_MENU_LIST,
            [9, 2, 0, 0],
            [0.0, 17.0],
            [116.0, 126.0],
            "",
        );
        let items = [
            main_screen::NEW_GAME,
            main_screen::RACE_PICKS,
            main_screen::OPTIONS,
            main_screen::LOAD_GAME,
            main_screen::SAVE_GAME,
            main_screen::QUIT_GAME,
        ];
        for (k, name) in (0u32..).zip(items) {
            let before = if k == 0 { 0 } else { 8 + k };
            let after = if k == 5 { 0 } else { 10 + k };
            let at = [0.0, 18.0 * k as f32];
            put(name, [0, 8, before, after], at, [116.0, 18.0], "");
        }
        let layout = |name: &str, nodes| Layout {
            name: name.into(),
            flags: 0,
            nodes,
        };
        let (mut hud, state) = notes_game();
        hud.settings.masters_notes = false;
        hud.notes.off = true;
        hud.layout = Some(layout("PlayingGame", nodes));
        for name in [
            moo3_client::formation_window::LAYOUT,
            moo3_client::task_force_window::LAYOUT,
        ] {
            let page = rect(1, name, [0; 5], [0.0; 2], [796.0, 529.0]);
            hud.all
                .insert(name.to_ascii_lowercase(), layout(name, vec![page]));
        }
        (hud, state)
    }

    const EMPIRE: &str = "MainUI_EmpirePanel_Frame";

    /// Puts GROUND FORCES up over the planet screen, or SHIP TASK FORCE.
    fn assemble(hud: &mut Hud, state: &GameState, ships: bool) {
        let me = EmpireId(1);
        hud.open = Some(main_screen::PLANET_INFO.to_owned());
        if ships {
            hud.open_task_force(state, me, 0, None);
        } else {
            let goes = moo3_client::formation_window::Goes::Planet(0);
            hud.form_force(state, me, &[], 0, goes);
        }
    }

    /// The tabs, SITREP and ENCYCLOPEDIA close GROUND FORCES and SHIP TASK
    /// FORCE as CANCEL does and open their screens (`0x44fd00`, `0x44dd80`,
    /// `0x44e180`); TURN ends the turn, and the time box leaves them up.
    #[test]
    fn the_games_bars_work_over_the_assembly_screens() {
        let (mut hud, state) = bars_game();
        let me = Some(EmpireId(1));
        let up = |hud: &Hud| (hud.formation.is_some(), hud.task_force.is_some());
        for ships in [false, true] {
            assemble(&mut hud, &state, ships);
            assert_eq!(up(&hud), (!ships, ships));
            // Its own area, and the bars where no button is: nothing.
            for q in [[400.0, 300.0], [400.0, 10.0], [650.0, 580.0]] {
                assert_eq!(hud.click(q, false, &state, me, &[]), (true, None));
                assert_eq!(up(&hud), (!ships, ships));
                assert_eq!(hud.open.as_deref(), Some(main_screen::PLANET_INFO));
            }
            let way = hud.time_way;
            assert_eq!(
                hud.click([280.0, 9.0], false, &state, me, &[]),
                (true, None)
            );
            assert_ne!(hud.time_way, way, "the time box");
            assert_eq!(up(&hud), (!ships, ships));

            assert_eq!(
                hud.click([250.0, 580.0], false, &state, me, &[]),
                (true, None)
            );
            assert_eq!(hud.open.as_deref(), Some(EMPIRE));
            assert_eq!(up(&hud), (false, false));

            assemble(&mut hud, &state, ships);
            assert_eq!(
                hud.click([170.0, 9.0], false, &state, me, &[]),
                (true, None)
            );
            assert_eq!(hud.open.as_deref(), Some(main_screen::SITREP));
            assert_eq!(up(&hud), (false, false));

            assemble(&mut hud, &state, ships);
            assert_eq!(
                hud.click([640.0, 9.0], false, &state, me, &[]),
                (true, None)
            );
            assert!(hud.encyclopedia.take().is_some());
            assert_eq!(up(&hud), (false, false));

            // TURN gives no order of its own, and the next turn finds no
            // window left over.
            assemble(&mut hud, &state, ships);
            assert_eq!(
                hud.click([750.0, 9.0], false, &state, me, &[]),
                (true, None)
            );
            assert!(std::mem::take(&mut hud.end_turn));
            let mut session = Session::new(state.clone(), me);
            hud.end_turn(&mut session);
            assert_eq!(up(&hud), (false, false));
            assert_eq!(session.state.turn, state.turn + 1);
        }
    }

    /// GAME MENU's list and what its items open lie over the two screens,
    /// which stay as they were (`0x44e630`); Escape closes the top one
    /// first (`0x452160`).
    #[test]
    fn the_game_menu_opens_over_the_assembly_screens() {
        let (mut hud, state) = bars_game();
        let me = Some(EmpireId(1));
        for ships in [false, true] {
            assemble(&mut hud, &state, ships);
            let up = |hud: &Hud| hud.formation.is_some() || hud.task_force.is_some();
            let item = |hud: &mut Hud, row: f32| {
                assert_eq!(hud.click([60.0, 9.0], false, &state, me, &[]), (true, None));
                assert!(hud.menu && up(hud), "the list is down");
                let at = [60.0, 18.0 + 18.0 * row + 9.0];
                assert_eq!(hud.click(at, false, &state, me, &[]), (true, None));
                assert!(!hud.menu && up(hud), "row {row}");
            };
            item(&mut hud, 0.0);
            assert!(hud.confirm_new);
            assert!(hud.escape() && !hud.confirm_new && up(&hud));
            item(&mut hud, 2.0);
            assert!(hud.options.take().is_some());
            item(&mut hud, 3.0);
            assert!(hud.saves.take().is_some());
            item(&mut hud, 4.0);
            assert!(hud.saves.take().is_some());
            item(&mut hud, 5.0);
            assert!(hud.confirm_exit);
            assert!(hud.escape() && !hud.confirm_exit && up(&hud));
            // A click off the list closes it alone.
            hud.click([60.0, 9.0], false, &state, me, &[]);
            hud.click([400.0, 300.0], false, &state, me, &[]);
            assert!(!hud.menu && up(&hud));
            // Then Escape closes the screen, and the planet is there again.
            assert!(hud.escape() && !up(&hud));
            assert_eq!(hud.open.as_deref(), Some(main_screen::PLANET_INFO));
        }
    }

    /// Escape with nothing open asks whether to end the game, not the
    /// program (`0x452160` calls `0x44e400`); a second one cancels.
    #[test]
    fn escape_on_the_map_asks_to_end_the_game() {
        let (mut hud, _) = bars_game();
        (hud.open, hud.system_view, hud.selected) = (None, None, None);
        assert!(hud.escape_or_ask());
        assert!(hud.confirm_new && !hud.confirm_exit);
        assert!(hud.escape_or_ask());
        assert!(!hud.confirm_new && !hud.confirm_exit);
    }

    use moo3_client::hotkeys::HotKey;

    /// A press of a hot key on the map, and what came of it.
    fn press(hud: &mut Hud, state: &GameState, me: Option<EmpireId>, key: HotKey) -> KeyDone {
        hud.press_key(key, state, me, &[], &mut Camera::new([800.0, 600.0]))
    }

    /// The turn-200 save in the install, on its map.
    fn klackon_map() -> Option<(Hud, GameState, Option<EmpireId>)> {
        let (mut hud, state, me) = planets_screen()?;
        hud.open = None;
        Some((hud, state, me))
    }

    fn star_named(state: &GameState, name: &str) -> moo3_core::StarId {
        let at = state.galaxy.names.iter().position(|n| n == name).unwrap();
        moo3_core::StarId(at as u32)
    }

    /// The clouds' light falls on the banners and the ship pictures, which
    /// go under it with the stars; the names lie over it (`0x5688c0`).
    #[test]
    fn ships_and_banners_lie_under_the_clouds() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        hud.borders = true;
        let mut camera = Camera::new([800.0, 600.0]);
        let star = star_named(&state, "Achird");
        camera.center = camera.flat(moo3_client::scene::star_point(&state, star).unwrap());
        camera.zoom = 6.0;
        let over = hud.pictures(&state, me, &[], &camera);
        let assets = hud.assets.as_mut().unwrap();
        let frame = assets.picture_named("ico_TFframe_base").unwrap();
        let ship = hud.nav_icons.borrow()["InsNavIcon"].clone().unwrap();
        let has = |all: &[Placed], image: &Image| all.iter().filter(|p| p.image == *image).count();
        assert!(has(&hud.stars, &frame) > 0);
        assert!(has(&hud.stars, &ship) > 1, "each drawn twice");
        assert_eq!((has(&over, &frame), has(&over, &ship)), (0, 0));
        let labels = hud.star_labels.borrow();
        assert!(labels.values().any(|l| has(&over, l) > 0));
        assert!(labels.values().all(|l| has(&hud.stars, l) == 0));
    }

    /// `0x5688c0` on a picture 64 high in the map's plane, 25/31 of its size:
    /// 25.6 further down than an unlit star's name.
    #[test]
    fn a_lit_stars_name_stands_under_its_larger_picture() {
        let size = map_star_scale(0.0, 6.0, 1.0);
        let down = star_lit_foot(64.0, size + STAR_LIT) - star_name_foot(64.0, size);
        assert!((down - 25.6).abs() < 1e-3, "{down}");
    }

    /// The star under the pointer is drawn 0.4 of its size larger, its name 10
    /// high: explored or not, at any zoom, and still with the pointer on a
    /// panel. A ship picture that is nearer lights up instead.
    #[test]
    fn the_star_under_the_pointer_lights_up() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        let viewer = me.unwrap();
        let point = |s| moo3_client::scene::star_point(&state, s).unwrap();
        let mut camera = Camera::new([800.0, 600.0]);
        let voross = star_named(&state, "Voross");
        let unknown = state
            .galaxy
            .stars
            .iter()
            .map(|s| s.id)
            .find(|s| moo3_client::scene::star_label(&state, *s, me).is_none())
            .expect("a star the player knows nothing of");
        for (star, zoom) in [(voross, 6.0), (voross, 1.5), (unknown, 6.0)] {
            camera.center = [0, 1].map(|i| point(star)[i]);
            camera.zoom = zoom;
            let at = camera.to_screen(point(star));
            // Among the stars, the one whose picture's middle is there.
            let wide = |hud: &Hud| {
                let mid =
                    |p: &&Placed| (0..2).all(|i| (p.at[i] + p.size[i] / 2.0 - at[i]).abs() < 0.01);
                let p = hud.stars.iter().find(mid).unwrap();
                p.size[0] / p.image.width as f32
            };
            hud.lit_star = None;
            hud.pictures(&state, me, &[], &camera);
            let before = wide(&hud);
            assert!(hud.point_map(&state, me, &[], &camera, [at[0] + 9.0, at[1]], true));
            assert_eq!(hud.lit_star, Some(star));
            hud.pictures(&state, me, &[], &camera);
            assert!((wide(&hud) - before - 0.4).abs() < 1e-4);
        }
        assert!(hud
            .star_labels
            .borrow()
            .keys()
            .any(|k| k.0.contains("Voross") && k.2 == STAR_LIT_NAME.to_bits()));
        // On a panel it stays, and off every star it goes.
        assert!(!hud.point_map(&state, me, &[], &camera, [1.0, 1.0], false));
        assert_eq!(hud.lit_star, Some(unknown));
        let far = [-9000.0; 2];
        assert!(hud.point_map(&state, me, &[], &camera, far, true));
        assert_eq!(hud.lit_star, None);
        // A ship picture at a star, nearer the pointer than the star.
        camera.center = [0, 1].map(|i| point(voross)[i]);
        let all = ([f32::MIN; 2], [f32::MAX; 2]);
        let spots = fleet_spots(&state, me, &[], hud.map_lists, &camera, all);
        let spot = spots.iter().find(|s| s.owner == viewer).unwrap();
        hud.point_map(&state, me, &[], &camera, spot.centre, true);
        assert_eq!((hud.lit_star, hud.map_fleet.is_some()), (None, true));
    }

    /// The map writes the picked star's name under its panel (`0x5688c0`
    /// asks nothing of the star picked).
    #[test]
    fn the_picked_star_keeps_its_name() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        let star = star_named(&state, "Voross");
        let mut camera = Camera::new([800.0, 600.0]);
        let at = moo3_client::scene::star_point(&state, star).unwrap();
        camera.center = [at[0], at[1]];
        camera.zoom = 6.0;
        hud.selected = Some(star);
        let over = hud.pictures(&state, me, &[], &camera);
        assert!(hud.panel_at.get().is_some());
        let labels = hud.star_labels.borrow();
        let name = labels.iter().find(|(k, _)| k.0.contains("Voross"));
        let name = name.expect("its name is written").1;
        assert!(over.iter().any(|p| p.image == *name));
    }

    /// Tegmine lies under Achird's panel: a click there is the map's, for a
    /// star and for an order alike, and only the panel's two buttons and the
    /// whole fleet panel take one (`0x70bdb0`).
    #[test]
    fn a_star_under_the_stars_box_takes_the_click() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        let [achird, tegmine] = ["Achird", "Tegmine"].map(|n| star_named(&state, n));
        let point = |s| moo3_client::scene::star_point(&state, s).unwrap();
        let mut camera = Camera::new([800.0, 600.0]);
        camera.center = camera.flat(point(achird));
        camera.zoom = 6.0;
        hud.selected = Some(achird);
        hud.pictures(&state, me, &[], &camera);
        let panel = &hud.all[&main_screen::SYSTEM_PANEL.to_ascii_lowercase()];
        let at = hud.panel_at.get().expect("the panel shows");
        let parts = moo3_client::screen::areas(panel, at, &View::default());
        let middle = |name: &str| {
            let a = parts.iter().find(|a| a.name == name).unwrap();
            [0, 1].map(|i| a.at[i] + a.size[i] / 2.0)
        };
        let boxed = parts.iter().find(|a| a.name == "TFrcsBkg").unwrap().clone();
        let on = [main_screen::DEPLOY, main_screen::GROUND_TRANSPORT].map(middle);
        let through = ["Top", "SInfoBkg", "TFrcsBkg"].map(middle);

        let star = camera.to_screen(point(tegmine));
        assert!(boxed.contains(star), "{star:?} is under the panel");
        for right in [false, true] {
            for p in through.into_iter().chain([star]) {
                assert!(!hud.on_panel(p));
                assert!(!hud.click(p, right, &state, me, &[]).0, "{p:?}");
            }
        }
        assert_eq!(
            hud.star_under(&state, me, &[], &camera, star),
            Some(tegmine)
        );
        for p in on {
            assert!(hud.on_panel(p));
            assert!(hud.click(p, false, &state, me, &[]).0);
            (hud.task_force, hud.formation) = (None, None);
        }
        // A ship picture lets the star go: the press found no star.
        let spots = fleet_spots(
            &state,
            me,
            &[],
            hud.map_lists,
            &camera,
            main_screen::map_box(camera.viewport),
        );
        let ship = spots.iter().find(|s| s.star == achird).unwrap().centre;
        assert_eq!(hud.selected, Some(achird));
        assert!(hud.open_fleet_panel(&state, me, &[], &camera, ship));
        assert_eq!(hud.selected, None);
        // The fleet panel takes every press on it.
        hud.fit = (1.0, [0.0; 2]);
        assert!(hud.on_panel([110.0, 45.0]));
        assert!(hud.click([110.0, 45.0], false, &state, me, &[]).0);
    }

    /// The picked star's panel keeps the count of ships it opened with: a
    /// task force formed since is counted once the star is picked again, not
    /// on a click on the same star or the `b` key (`0x56edc0`), and at the
    /// next turn.
    #[test]
    fn the_stars_box_counts_ships_as_it_opens() {
        let (mut state, me, _) = a_game(7);
        let me = me.unwrap();
        let star = moo3_core::StarId(0);
        // A task force of one ship there.
        let form = |state: &mut GameState| {
            let task_force = Some(force(state, me.0, star.0));
            state.fleets.ships.push(moo3_sim::fleet::Ship {
                id: moo3_core::ShipId(state.fleets.ships.len() as u32),
                owner: me,
                design: 0,
                star,
                task_force,
                gone: false,
                regroup: 0,
                settle: None,
                orbit: None,
                people: None,
            });
        };
        let at = star.0 as usize;
        let ships = |civs: &[main_screen::CivLine]| {
            civs.iter().find(|c| c.owner == me).map_or(0, |c| c.ships)
        };
        let mut hud = Hud::load(None, 1, None);
        hud.pick_star(&state, Some(star));
        let before = ships(&hud.star_civs(&state, star));
        assert_eq!(before, ships(&main_screen::system_civs(&state, at)));
        form(&mut state);
        let after = ships(&main_screen::system_civs(&state, at));
        assert_eq!(after, before + 1);

        let shown = |hud: &Hud, state: &GameState| ships(&hud.star_civs(state, star));
        assert_eq!(shown(&hud, &state), before, "the panel is up");
        hud.pick_star(&state, Some(star));
        hud.list_fleets(&state);
        assert_eq!(shown(&hud, &state), before, "the same star, and `b`");
        hud.pick_star(&state, None);
        hud.pick_star(&state, Some(star));
        assert_eq!(shown(&hud, &state), after, "picked again");
        form(&mut state);
        assert_eq!(shown(&hud, &state), after);
        state.turn += 1;
        assert_eq!(shown(&hud, &state), after + 1, "a new turn");
    }

    /// Escape leaves the picked star, the fleet panel and GAME MENU as they
    /// are and asks whether to end the game (`0x452160`; QA saw the star's
    /// box behind the question).
    #[test]
    fn escape_does_not_close_the_stars_box() {
        let (mut hud, _) = bars_game();
        let star = Some(moo3_core::StarId(3));
        (hud.open, hud.system_view, hud.selected) = (None, None, star);
        hud.menu = true;
        assert!(hud.escape_or_ask());
        assert!(hud.confirm_new && hud.menu);
        assert_eq!(hud.selected, star);
    }

    /// It closes the encyclopedia, and the star system screen after what
    /// lies over it; under a Master's note it does nothing (`0x4ee240`).
    #[test]
    fn escape_closes_one_screen_at_a_time() {
        let (mut hud, state) = bars_game();
        hud.open = None;
        let me = Some(EmpireId(0));
        hud.open_system(&state, moo3_core::StarId(0), me);
        press(&mut hud, &state, me, HotKey::Encyclopedia);
        assert!(hud.encyclopedia.is_some());
        assert!(hud.escape_or_ask() && hud.encyclopedia.is_none());
        assert!(hud.system_view.is_some() && !hud.confirm_new);
        assert!(hud.escape_or_ask() && hud.system_view.is_none());
        assert!(!hud.confirm_new);
        // The planet screen: back to a SitRep, else to what is behind it.
        for (opener, behind) in [
            (Opener::Sitrep, Some(main_screen::SITREP)),
            (Opener::List, None),
            (Opener::Key, None),
        ] {
            hud.open_planet((0, 1), opener);
            assert!(hud.escape_or_ask());
            assert_eq!(hud.open.as_deref(), behind, "{opener:?}");
        }
        assert!(!hud.confirm_new);
    }

    /// When the original forgets which sliders were moved (`0x572b30`): as a
    /// screen takes a planet's figures in, not while it goes on showing them.
    #[test]
    fn a_screen_loads_a_planet_once_until_it_is_left() {
        let (mut hud, state) = bars_game();
        let me = Some(EmpireId(0));
        let (a, b) = ((0, 1), (0, 2));
        assert_eq!(hud.planet_loads(), None);
        hud.open_planet(a, Opener::Key);
        assert_eq!(hud.planet_loads(), Some(a));
        assert_eq!(hud.planet_loads(), None);
        // Another panel of the same screen.
        let shows = moo3_client::sitrep::Shows::Queue(0);
        hud.show_planet(moo3_client::planet_screen::PlanetScreen::open_at(
            Opener::Key,
            shows,
        ));
        assert_eq!(hud.planet_loads(), None);
        // The next planet and back.
        for at in [b, a] {
            hud.info_at = Some(at);
            assert_eq!(hud.planet_loads(), Some(at));
        }
        // A look in the encyclopedia, and closed and opened again.
        press(&mut hud, &state, me, HotKey::Encyclopedia);
        assert_eq!(hud.planet_loads(), None);
        hud.encyclopedia = None;
        hud.open_planet(a, Opener::Key);
        assert_eq!(hud.planet_loads(), Some(a));
        // The star system screen keeps its planet while something covers it
        // and as the planet's own screen opens from it.
        hud.open = None;
        hud.open_system(&state, moo3_core::StarId(0), me);
        hud.system_view.as_mut().unwrap().planet = Some(a.1);
        assert_eq!(hud.planet_loads(), Some(a));
        press(&mut hud, &state, me, HotKey::Department(2));
        assert_eq!(hud.planet_loads(), None);
        hud.open_planet(a, Opener::System);
        assert_eq!(hud.planet_loads(), None);
        hud.open = None;
        assert_eq!(hud.planet_loads(), None);
        for orbit in [b.1, a.1] {
            hud.system_view.as_mut().unwrap().planet = Some(orbit);
            assert_eq!(hud.planet_loads(), Some((0, orbit)));
        }
    }

    /// The encyclopedia is a screen like the departments: each closes the
    /// other (`0x44e180`).
    #[test]
    fn the_encyclopedia_and_a_department_are_not_open_together() {
        let (mut hud, state) = bars_game();
        let me = Some(EmpireId(0));
        for other in [HotKey::Department(2), HotKey::SitRep] {
            hud.open = None;
            press(&mut hud, &state, me, other);
            assert!(hud.open.is_some());
            press(&mut hud, &state, me, HotKey::Encyclopedia);
            assert!(hud.open.is_none() && hud.encyclopedia.is_some());
            press(&mut hud, &state, me, other);
            assert!(hud.open.is_some() && hud.encyclopedia.is_none());
        }
        // Again closes it.
        for _ in 0..2 {
            press(&mut hud, &state, me, HotKey::Encyclopedia);
        }
        assert!(hud.open.is_none() && hud.encyclopedia.is_none());
    }

    /// The bars' buttons work while it is open, as over a department: a tab
    /// and SITREP open in its place, its own button closes it, GAME MENU
    /// drops down over it and TURN ends the turn.
    #[test]
    fn the_games_bars_work_over_the_encyclopedia() {
        let (mut hud, state) = bars_game();
        let me = Some(EmpireId(1));
        let click = |hud: &mut Hud, q| {
            assert_eq!(hud.click(q, false, &state, me, &[]), (true, None));
        };
        let read = |hud: &mut Hud| {
            hud.encyclopedia = None;
            hud.open_encyclopedia();
            assert!(hud.open.is_none() && hud.encyclopedia.is_some());
        };
        for (at, opens) in [
            ([250.0, 580.0], EMPIRE),
            ([170.0, 9.0], main_screen::SITREP),
        ] {
            read(&mut hud);
            click(&mut hud, at);
            assert_eq!(hud.open.as_deref(), Some(opens));
            assert!(hud.encyclopedia.is_none(), "{opens}");
        }
        read(&mut hud);
        click(&mut hud, [640.0, 9.0]);
        assert!(hud.open.is_none() && hud.encyclopedia.is_none());

        // The list lies over it, and a click off the list closes that alone.
        read(&mut hud);
        for down in [true, false] {
            click(&mut hud, if down { [60.0, 9.0] } else { [400.0, 300.0] });
            assert_eq!((hud.menu, hud.encyclopedia.is_some()), (down, true));
        }
        // The bars where no button is: nothing.
        click(&mut hud, [650.0, 580.0]);
        assert!(hud.encyclopedia.is_some() && hud.open.is_none());
        click(&mut hud, [750.0, 9.0]);
        assert!(hud.end_turn);
    }

    /// The keys that go somewhere on the map do nothing when a screen
    /// covers it (`0x95846c`) or the star system screen is up (`+0xdc`).
    #[test]
    fn keys_of_the_map_need_the_map() {
        let (mut hud, state, me) = {
            let (hud, _) = bars_game();
            let (state, me, _) = a_game(7);
            (hud, state, me)
        };
        let keys = [
            HotKey::Home,
            HotKey::System { back: false },
            HotKey::Fleet { back: false },
            HotKey::Colony,
            HotKey::Borders,
        ];
        let home = me.and_then(|e| state.empire(e)).unwrap().home.unwrap();
        for key in keys {
            // A department, the encyclopedia, the star system screen.
            for over in 0..3 {
                (hud.open, hud.encyclopedia, hud.system_view) = (None, None, None);
                match over {
                    0 => hud.open = Some("MainUI_FinancePanel_Frame".into()),
                    1 => hud.open_encyclopedia(),
                    _ => hud.open_system(&state, home, me),
                }
                hud.selected = None;
                let open = hud.open.clone();
                press(&mut hud, &state, me, key);
                assert_eq!(hud.open, open, "{key:?}");
                assert_eq!(hud.encyclopedia.is_some(), over == 1, "{key:?}");
                assert_eq!(hud.system_view.is_some(), over == 2, "{key:?}");
                assert!(hud.selected.is_none() && !hud.borders, "{key:?}");
            }
        }
        // On the map they do.
        (hud.open, hud.encyclopedia, hud.system_view) = (None, None, None);
        press(&mut hud, &state, me, HotKey::Home);
        assert_eq!(hud.selected, Some(home));
        press(&mut hud, &state, me, HotKey::Borders);
        assert!(hud.borders);
        // `g` shows it, asking nothing and picking nothing.
        hud.open_system(&state, home, me);
        hud.open_planet((home.0 as usize, 1), Opener::Sitrep);
        press(&mut hud, &state, me, HotKey::Map);
        assert!(hud.open.is_none() && hud.system_view.is_none() && !hud.confirm_new);
        assert_eq!(hud.selected, Some(home));
    }

    /// `h` goes home as close as the map gets and closes the fleet panel;
    /// with home picked already it leaves the map be (`0x570a70`).
    #[test]
    fn h_goes_home_once() {
        let (mut hud, _) = bars_game();
        let (state, me, _) = a_game(7);
        let home = me.and_then(|e| state.empire(e)).unwrap().home.unwrap();
        let at = moo3_client::scene::star_point(&state, home).unwrap();
        let mut camera = Camera::new([800.0, 600.0]);
        hud.open = None;
        hud.press_key(HotKey::Home, &state, me, &[], &mut camera);
        assert_eq!(camera.center, [at[0], at[1]]);
        assert_eq!(hud.selected, Some(home));
        camera.look_at([1.0, 2.0]);
        hud.press_key(HotKey::Home, &state, me, &[], &mut camera);
        assert_eq!(camera.center, [1.0, 2.0]);
    }

    /// `s` goes through the systems in the order the empire gained them,
    /// as QA saw the original do.
    #[test]
    fn s_follows_the_empires_own_list() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        let mut step = |back: bool, n: usize| {
            let key = HotKey::System { back };
            let one = |_| {
                press(&mut hud, &state, me, key);
                state.galaxy.names[hud.selected.unwrap().0 as usize].clone()
            };
            (0..n).map(one).collect::<Vec<_>>()
        };
        assert_eq!(
            step(false, 5),
            ["Voross", "Achird", "Jobe", "Bleoberis", "Drakka"]
        );
        assert_eq!(step(true, 4), ["Bleoberis", "Jobe", "Achird", "Voross"]);
        // From a star that is not the player's: the first, or the last.
        let all = main_screen::held_planets(&state, me.unwrap());
        let other = (0u32..)
            .find(|&k| all.iter().all(|p| p.0 != k as usize))
            .map(moo3_core::StarId);
        hud.selected = other;
        press(&mut hud, &state, me, HotKey::System { back: true });
        let last = all.last().unwrap().0 as u32;
        assert_eq!(hud.selected, Some(moo3_core::StarId(last)));
        hud.selected = other;
        press(&mut hud, &state, me, HotKey::System { back: false });
        assert_eq!(hud.selected, Some(star_named(&state, "Voross")));
    }

    /// `f` goes through the player's ship pictures, those on lanes first
    /// and then star by star, and opens the fleet panel on each
    /// (`0x570ea0`).
    #[test]
    fn f_opens_the_fleet_panel_on_the_next_ship_picture() {
        let (mut state, me, _) = a_game(7);
        let mine = me.unwrap().0;
        state.fleets.task_forces.clear();
        let other = state.empires.iter().find(|e| Some(e.id) > me).unwrap().id;
        for star in [5, 2, 9] {
            force(&mut state, mine, star);
        }
        force(&mut state, mine, 2);
        force(&mut state, other.0, 2);
        let on_lane = force(&mut state, mine, 9);
        state.fleets.task_forces[on_lane.0 as usize].travel = Some(moo3_sim::travel::Leg {
            to: moo3_core::StarId(2),
            progress: moo3_core::Fixed::ONE,
            total: moo3_core::Fixed::from_int(4),
        });
        let (mut hud, _) = bars_game();
        hud.open = None;
        hud.selected = Some(moo3_core::StarId(1));
        let mut camera = Camera::new([800.0, 600.0]);
        let mut go = |hud: &mut Hud, back: bool| {
            let key = HotKey::Fleet { back };
            hud.press_key(key, &state, me, &[], &mut camera);
            let panel = hud.fleet_panel.as_ref().expect("the fleet panel");
            assert_eq!(panel.owner.0, mine);
            assert!(hud.selected.is_none(), "the star is let go");
            let lane = matches!(panel.place, FleetPlace::Lane(_));
            if !lane {
                let at = moo3_client::scene::star_point(&state, panel.star).unwrap();
                assert_eq!(camera.center, [at[0], at[1]]);
            }
            (panel.star.0, lane, panel.forces.len(), panel.picked.len())
        };
        let around = [
            (9, true, 1, 1),
            (2, false, 2, 2),
            (5, false, 1, 1),
            (9, false, 1, 1),
        ];
        for want in around.iter().chain(&around[..1]) {
            assert_eq!(go(&mut hud, false), *want);
        }
        for want in around.iter().rev() {
            assert_eq!(go(&mut hud, true), *want);
        }
        // From another empire's picture, clicked: the player's next.
        hud.hot_fleet = Some(moo3_core::TaskForceId(4));
        assert_eq!(go(&mut hud, false).0, 5);
    }

    /// A game whose home system has planets at orbits 1, 3 and 4, the capital
    /// the second. Without the install [`a_game`]'s stars have none.
    fn a_home() -> (GameState, Option<EmpireId>) {
        use moo3_core::Fixed;
        let (mut state, me, _) = a_game(7);
        let e = state.empires.iter_mut().find(|e| Some(e.id) == me).unwrap();
        e.capital = Some(3);
        let home = e.home.unwrap().0 as usize;
        let planet = |orbit: u8| moo3_sim::system::Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit,
            variant: 0,
            body: moo3_sim::system::Body {
                size: 2,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions: Vec::new(),
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            owner: me.filter(|_| orbit == 3),
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
            viceroy_off: false,
            repeat: false,
        };
        state.fog.explored[home] |= me.map_or(0, |m| 1 << m.0);
        let systems = &mut state.galaxy.systems;
        systems.resize_with(systems.len().max(home + 1), || None);
        systems[home] = Some(moo3_sim::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star: moo3_sim::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: Fixed::ONE,
                mass: Fixed::ONE,
                radius: Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: [1, 3, 4].map(planet).to_vec(),
        });
        (state, me)
    }

    /// `c` opens the planet shown last, or before any the capital, and
    /// closes it again; `-` does as Back does (`0x571d80`, `0x571760`).
    #[test]
    fn c_opens_the_capital_first_and_minus_goes_back() {
        let (mut hud, _) = bars_game();
        let (state, me) = a_home();
        let e = me.and_then(|e| state.empire(e)).unwrap();
        let capital = (e.home.unwrap().0 as usize, e.capital.unwrap());
        let planet = Some(main_screen::PLANET_INFO);
        hud.open = None;
        press(&mut hud, &state, me, HotKey::Colony);
        assert_eq!((hud.open.as_deref(), hud.info_at), (planet, Some(capital)));
        press(&mut hud, &state, me, HotKey::Colony);
        assert_eq!(hud.open, None);
        hud.info_at = Some((capital.0, 77));
        press(&mut hud, &state, me, HotKey::Colony);
        assert_eq!(hud.info_at, Some((capital.0, 77)));
        press(&mut hud, &state, me, HotKey::Back);
        assert_eq!(hud.open, None);
        for (opener, behind) in [
            (Opener::Sitrep, Some(main_screen::SITREP)),
            (Opener::List, Some(main_screen::PLANETS_FRAME)),
        ] {
            hud.open_planet(capital, opener);
            press(&mut hud, &state, me, HotKey::Colony);
            assert_eq!(hud.open.as_deref(), planet, "only its own");
            press(&mut hud, &state, me, HotKey::Back);
            assert_eq!(hud.open.as_deref(), behind);
        }
        // From the star system screen: back there, then to the map.
        hud.open_system(&state, e.home.unwrap(), me);
        hud.open_planet(capital, Opener::System);
        press(&mut hud, &state, me, HotKey::Back);
        assert!(hud.open.is_none() && hud.system_view.is_some());
        press(&mut hud, &state, me, HotKey::Back);
        assert!(hud.system_view.is_none());
    }

    /// `.` and `,` on the star system screen pick its planets in turn,
    /// whoever owns them (`0x4918c0`).
    #[test]
    fn full_stop_picks_the_next_planet_of_the_system() {
        let (mut hud, _) = bars_game();
        let (state, me) = a_home();
        let home = me.and_then(|e| state.empire(e)).unwrap().home.unwrap();
        let system = state.galaxy.systems[home.0 as usize].as_ref().unwrap();
        let mut orbits: Vec<u8> = system.planets.iter().map(|p| p.orbit).collect();
        orbits.sort_unstable();
        assert!(orbits.len() > 1, "{orbits:?}");
        hud.open_system(&state, home, me);
        let mut pick = |from: Option<u8>, back: bool| {
            hud.system_view.as_mut().unwrap().planet = from;
            press(&mut hud, &state, me, HotKey::Planet { back });
            hud.system_view.as_ref().unwrap().planet
        };
        let (first, last) = (orbits.first().copied(), orbits.last().copied());
        assert_eq!(pick(None, false), first);
        assert_eq!(pick(None, true), last);
        assert_eq!(pick(last, false), first);
        assert_eq!(pick(first, true), last);
        for two in orbits.windows(2) {
            assert_eq!(pick(Some(two[0]), false), Some(two[1]));
            assert_eq!(pick(Some(two[1]), true), Some(two[0]));
        }
    }

    /// A game on its map, with nothing over it. The keys' tests below need
    /// no install.
    fn bare_map() -> (Hud, GameState, Option<EmpireId>) {
        let (mut hud, _) = bars_game();
        let (state, me, _) = a_game(7);
        (hud.open, hud.system_view, hud.selected) = (None, None, None);
        hud.settings.masters_notes = false;
        (hud, state, me)
    }

    /// The panel to save or to load that is up.
    fn mode(hud: &Hud) -> Option<moo3_client::saves::Mode> {
        hud.saves.as_ref().map(|p| p.mode)
    }

    /// Ctrl+S and Ctrl+O come before every gate (`0x4d0020`): their panels
    /// open over the question whether to end the game, which is there again
    /// when they close. The table's other keys do nothing seen behind it.
    #[test]
    fn the_save_panels_open_over_the_question() {
        let (mut hud, state, me) = bare_map();
        for key in [HotKey::Save, HotKey::Load] {
            hud.confirm_new = true;
            press(&mut hud, &state, me, key);
            assert!(hud.saves.is_some() && !hud.confirm_new, "{key:?}");
            assert!(hud.escape_or_ask());
            assert!(hud.saves.is_none() && hud.confirm_new, "{key:?}");
        }
        for key in [
            HotKey::Encyclopedia,
            HotKey::Department(1),
            HotKey::SitRep,
            HotKey::Fleet { back: false },
            HotKey::Borders,
            HotKey::Tab { back: false },
            HotKey::Back,
        ] {
            assert_eq!(press(&mut hud, &state, me, key), KeyDone::Nothing);
            assert!(hud.confirm_new && !hud.borders && !hud.covered(), "{key:?}");
        }
    }

    /// A note stops the table's keys (`0x4ee240`) but not the map's own:
    /// `b` (`0x567c00`) goes on, where the map shows.
    #[test]
    fn the_borders_key_works_behind_a_note() {
        let (mut hud, state) = notes_game();
        let me = Some(EmpireId(1));
        hud.open = None;
        hud.ask_notes(&state, me);
        assert!(hud.notes.showing().is_some());
        let was = hud.borders;
        for now in [!was, was] {
            press(&mut hud, &state, me, HotKey::Borders);
            assert_eq!(hud.borders, now);
        }
        for key in [HotKey::Department(1), HotKey::List, HotKey::Map] {
            assert_eq!(press(&mut hud, &state, me, key), KeyDone::Nothing);
        }
        assert!(hud.escape_or_ask() && !hud.confirm_new);
        assert!(hud.notes.showing().is_some());
        // A department covers the map.
        hud.open = Some(EMPIRE.to_owned());
        press(&mut hud, &state, me, HotKey::Borders);
        assert_eq!(hud.borders, was);
    }

    /// Escape takes the first panel of the first kind it knows, wherever it
    /// lies (`0x452160`): with another over that one it does nothing.
    #[test]
    fn escape_is_dead_when_the_panel_it_finds_is_covered() {
        use moo3_client::saves::Mode;
        let (mut hud, state, me) = bare_map();
        // Load comes before Save, so it closes over it, and then Save.
        press(&mut hud, &state, me, HotKey::Save);
        press(&mut hud, &state, me, HotKey::Load);
        for left in [Some(Mode::Load), Some(Mode::Save), None] {
            assert_eq!(mode(&hud), left);
            assert!(left.is_none() || hud.escape_or_ask());
        }
        assert!(!hud.confirm_new);
        // Save over Load, and two of a kind, stay.
        for (first, then) in [
            (HotKey::Load, HotKey::Save),
            (HotKey::Save, HotKey::Save),
            (HotKey::Load, HotKey::Load),
        ] {
            let (mut hud, state, me) = bare_map();
            press(&mut hud, &state, me, first);
            press(&mut hud, &state, me, then);
            let top = mode(&hud);
            assert!(hud.escape_or_ask());
            assert_eq!(mode(&hud), top, "{first:?} {then:?}");
            // Closed by its button, the other is there, and Escape works.
            hud.saves = None;
            assert!(hud.escape_or_ask());
            assert_eq!(mode(&hud), None, "{first:?} {then:?}");
            assert!(!hud.confirm_new);
        }
    }

    /// `g` closes the panels one after the other, and asks nothing.
    #[test]
    fn the_map_key_closes_every_panel() {
        let (mut hud, state, me) = bare_map();
        hud.confirm_new = true;
        press(&mut hud, &state, me, HotKey::List);
        assert!(hud.hot_list && !hud.confirm_new);
        press(&mut hud, &state, me, HotKey::Load);
        // The list comes after the load panel, and the question last.
        press(&mut hud, &state, me, HotKey::Map);
        assert!(hud.saves.is_none() && !hud.hot_list && !hud.confirm_new);
    }

    /// Escape on the main menu does nothing (QA: it closed the program); from
    /// the screens it opens it goes back (`0x4bd870`).
    #[test]
    fn escape_stays_on_the_main_menu() {
        let (mut hud, _) = bars_game();
        hud.main = false;
        hud.front = Some(Front::Menu);
        assert!(hud.front_key(None).is_none());
        hud.front = Some(Front::Credits(std::time::Instant::now()));
        let act = hud.front_key(None);
        assert!(matches!(
            act,
            Some(FrontAct::Credits(moo3_client::credits::Done::MainMenu))
        ));
        hud.open_race_screen(0, "Me");
        let act = hud.front_key(None);
        assert!(matches!(
            act,
            Some(FrontAct::Race(moo3_client::choose_race::Done::Back))
        ));
    }

    /// `h`, `s` and Enter move the map behind a panel (`0x570a70`,
    /// `0x5678c0`), which shows once no panel is left. The fleet panel stays
    /// (`0x44cfc0`).
    #[test]
    fn the_maps_keys_work_unseen_behind_a_panel() {
        let (mut hud, state, me) = bare_map();
        let home = me.and_then(|e| state.empire(e)).and_then(|e| e.home);
        assert!(home.is_some());
        let mut camera = Camera::new([800.0, 600.0]);
        camera.turn_by(0.5, 0.0);
        let before = camera;
        hud.confirm_exit = true;
        press(&mut hud, &state, me, HotKey::List);
        for key in [HotKey::Home, HotKey::Level] {
            let done = hud.press_key(key, &state, me, &[], &mut camera);
            assert_eq!(done, KeyDone::Nothing);
        }
        hud.catch_up(&state, me, &[], &mut camera);
        assert!(hud.hot_list);
        for _ in 0..2 {
            assert_eq!((camera, hud.selected), (before, None));
            assert!(hud.escape_or_ask());
        }
        hud.catch_up(&state, me, &[], &mut camera);
        assert!(hud.selected == home && camera != before);
        // Not with a screen over the map, nor with a text box to type in.
        for screen in [true, false] {
            (hud.selected, hud.open) = (None, screen.then(|| EMPIRE.to_owned()));
            let key = if screen { HotKey::Load } else { HotKey::Save };
            press(&mut hud, &state, me, key);
            press(&mut hud, &state, me, HotKey::Home);
            assert!(hud.escape_or_ask());
            hud.catch_up(&state, me, &[], &mut camera);
            assert_eq!(hud.selected, None);
        }
    }

    /// `c` behind a panel opens nothing and is dead from then on
    /// (`0x9d9268`), until a planet screen opens or the turn ends.
    #[test]
    fn the_colony_key_is_lost_behind_a_panel() {
        let (mut hud, state, me) = bare_map();
        let planet = Some(main_screen::PLANET_INFO);
        hud.info_at = Some((0, 1));
        for turn in [false, true] {
            hud.confirm_new = true;
            press(&mut hud, &state, me, HotKey::Colony);
            assert!(hud.escape_or_ask() && hud.open.is_none());
            press(&mut hud, &state, me, HotKey::Colony);
            assert_eq!(hud.open, None);
            if turn {
                hud.drop_panels();
            } else {
                hud.open_planet((0, 1), Opener::List);
                hud.open = None;
            }
            press(&mut hud, &state, me, HotKey::Colony);
            assert_eq!(hud.open.as_deref(), planet, "{turn}");
            hud.open = None;
        }
    }

    /// `?` puts the list over a panel, once; the turn's end takes all of
    /// them down (`0x44f920`); a text box, SAVE GAME's too, keeps both.
    #[test]
    fn the_list_and_the_turns_end_behind_a_panel() {
        let (mut hud, state, me) = bare_map();
        hud.confirm_new = true;
        press(&mut hud, &state, me, HotKey::List);
        press(&mut hud, &state, me, HotKey::List);
        assert!(!hud.hot_list && hud.confirm_new);
        press(&mut hud, &state, me, HotKey::List);
        press(&mut hud, &state, me, HotKey::Load);
        // The list is under the panel: no second one.
        press(&mut hud, &state, me, HotKey::List);
        assert!(!hud.hot_list && hud.depth() == 3);
        let end = press(&mut hud, &state, me, HotKey::EndTurn);
        assert_eq!(end, KeyDone::EndTurn);
        hud.drop_panels();
        assert_eq!(hud.depth(), 0);
        hud.settle();
        assert_eq!(hud.depth(), 0);
        press(&mut hud, &state, me, HotKey::Save);
        for key in [HotKey::EndTurn, HotKey::List, HotKey::Map, HotKey::Note] {
            assert_eq!(press(&mut hud, &state, me, key), KeyDone::Nothing);
        }
        assert_eq!(hud.depth(), 1);
    }

    /// `m` shows a note over the question, and then goes to its button; a
    /// panel opened over a note leaves it be, and Escape dead.
    #[test]
    fn a_note_and_a_panel_lie_over_each_other() {
        let (mut hud, state) = notes_game();
        let me = Some(EmpireId(1));
        hud.open = None;
        hud.notes_last = 0;
        hud.confirm_new = true;
        press(&mut hud, &state, me, HotKey::Note);
        assert!(hud.note_on_top() && hud.confirm_new);
        // The map lies under the question.
        press(&mut hud, &state, me, HotKey::Borders);
        assert!(!hud.borders);
        assert!(hud.escape_or_ask() && hud.confirm_new);
        press(&mut hud, &state, me, HotKey::SitRep);
        assert!(hud.notes.showing().is_none() && hud.confirm_new);
        assert!(hud.escape_or_ask() && !hud.confirm_new);
        // LOAD GAME over a note.
        press(&mut hud, &state, me, HotKey::Note);
        press(&mut hud, &state, me, HotKey::Load);
        assert!(!hud.note_on_top());
        for key in [HotKey::SitRep, HotKey::Borders, HotKey::List] {
            assert_eq!(press(&mut hud, &state, me, key), KeyDone::Nothing);
        }
        assert!(hud.escape_or_ask() && hud.saves.is_some());
        hud.saves = None;
        hud.settle();
        assert!(hud.note_on_top() && hud.depth() == 0);
        // The question's CONFIRM takes the note with it.
        press(&mut hud, &state, me, HotKey::SitRep);
        hud.confirm_new = true;
        press(&mut hud, &state, me, HotKey::Note);
        hud.end_game();
        assert!(hud.notes.showing().is_none() && hud.depth() == 0);
        assert!(matches!(hud.front, Some(Front::Menu)));
    }

    /// GAME MENU's Race Picks is none of the panels Escape knows: it asks
    /// over it whether to end the game, or closes a department behind.
    #[test]
    fn escape_goes_past_race_picks_in_a_game() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        hud.open_race_picks(0, "Me");
        hud.picks_in_game = matches!(hud.front, Some(Front::RacePicks(_)));
        assert!(hud.picks_in_game);
        hud.open = Some(EMPIRE.to_owned());
        assert!(hud.escape_or_ask() && hud.open.is_none());
        assert!(hud.picks_in_game && !hud.confirm_new);
        assert!(hud.escape_or_ask() && hud.confirm_new && hud.picks_in_game);
        assert!(hud.escape_or_ask() && !hud.confirm_new && hud.picks_in_game);
        press(&mut hud, &state, me, HotKey::Load);
        assert!(hud.saves.is_some() && hud.escape_or_ask());
        hud.drop_panels();
        assert!(hud.front.is_none() && !hud.picks_in_game);
    }

    /// The battle phases know no hot key and no Escape (`0x4b6230`).
    #[test]
    fn the_battle_phases_take_no_keys() {
        let (mut hud, state, me) = bare_map();
        hud.scheduling = true;
        hud.phase.asking = true;
        assert!(hud.escape_or_ask() && hud.phase.asking && !hud.confirm_new);
        for key in [HotKey::Save, HotKey::Load, HotKey::List, HotKey::Borders] {
            assert_eq!(press(&mut hud, &state, me, key), KeyDone::Nothing);
        }
        assert_eq!(hud.depth(), 0);
    }

    /// Each panel darkens what lies under it, the question under SAVE GAME
    /// too, and each is drawn once.
    #[test]
    fn stacked_panels_are_drawn_over_each_other() {
        let Some((mut hud, state, me)) = klackon_map() else {
            return;
        };
        let camera = Camera::new([800.0, 600.0]);
        let dark = |hud: &mut Hud| {
            let out = hud.pictures(&state, me, &[], &camera);
            let shade = shaded();
            let is = |p: &&Placed| p.image == shade.image && p.size == shade.size;
            out.iter().filter(is).count()
        };
        assert_eq!(dark(&mut hud), 0);
        hud.confirm_new = true;
        assert_eq!(dark(&mut hud), 1);
        press(&mut hud, &state, me, HotKey::Save);
        assert_eq!(dark(&mut hud), 2);
        assert!(hud.escape_or_ask());
        assert_eq!(dark(&mut hud), 1);
        assert!(hud.escape_or_ask());
        assert_eq!(dark(&mut hud), 0);
    }

    /// Ctrl+S and Ctrl+O open GAME MENU's panels.
    #[test]
    fn ctrl_s_and_ctrl_o_open_the_save_panels() {
        let (mut hud, _) = bars_game();
        let (state, me, _) = a_game(7);
        for key in [HotKey::Save, HotKey::Load] {
            hud.saves = None;
            press(&mut hud, &state, me, key);
            assert!(hud.saves.is_some(), "{key:?}");
        }
    }

    /// The Planets screen of the turn-200 save in the install.
    fn planets_screen() -> Option<(Hud, GameState, Option<EmpireId>)> {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return None;
        };
        let save = install.root().join("SaveGameFiles/KLACKON  Turn 0200.gam");
        if !save.exists() {
            eprintln!("skipped: no turn-200 KLACKON save in the install");
            return None;
        }
        let (state, me, ..) = load_game(&save.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.open = Some(main_screen::PLANETS_FRAME.to_owned());
        Some((hud, state, me))
    }

    /// Nothing on any screen but the few controls that take the right button
    /// in the original answers a right click: it only shows help.
    #[test]
    fn a_right_click_gives_no_order_and_changes_nothing() {
        let Some((mut hud, mut state, me)) = planets_screen() else {
            return;
        };
        hud.fit = (1.0, [0.0, 0.0]);
        let own = state
            .galaxy
            .systems
            .iter()
            .enumerate()
            .find_map(|(s, sys)| {
                let mut planets = sys.as_ref()?.planets.iter();
                let p = planets.find(|p| p.owner == me && !p.ship_queue.is_empty())?;
                Some((s, p.orbit))
            });
        let (star, orbit) = own.unwrap();
        state.fleets.task_forces[0].star = moo3_core::StarId(star as u32);
        let camera = Camera::new([800.0, 600.0]);
        // A frame, and one of its tabs or something pressed on it first.
        let mut screens: Vec<(Option<&str>, Option<[f32; 2]>)> = vec![(None, None)];
        for (frame, _) in main_screen::SCREENS {
            screens.push((Some(frame), None));
        }
        for x in [80.0, 200.0, 330.0, 460.0, 590.0, 720.0] {
            for frame in ["MainUI_FinancePanel_Frame", "MainUI_EmpirePanel_Frame"] {
                screens.push((Some(frame), Some([x, 76.0])));
            }
        }
        for (frame, first) in screens {
            hud.open = frame.map(str::to_owned);
            hud.info_at = Some((star, orbit));
            hud.selected = Some(moo3_core::StarId(star as u32));
            hud.pictures(&state, me, &[], &camera);
            if let Some(q) = first {
                hud.click(q, false, &state, me, &[]);
                hud.ground_orders.clear();
                hud.withdrawn.clear();
            }
            let open = hud.open.clone();
            let shown = hud.pictures(&state, me, &[], &camera);
            for i in 0..3350 {
                let p = [(i % 67) as f32 * 12.0 + 3.0, (i / 67) as f32 * 12.0 + 3.0];
                let what = format!("{frame:?} {first:?} {p:?}");
                assert_eq!(hud.click(p, true, &state, me, &[]), (false, None), "{what}");
                assert!(hud.ground_orders.is_empty(), "{what}");
                assert!(hud.withdrawn.is_empty(), "{what}");
                assert!(!hud.menu && !hud.end_turn && !hud.confirm_new, "{what}");
                assert_eq!(hud.open, open, "{what}");
            }
            let now = hud.pictures(&state, me, &[], &camera);
            assert!(now == shown, "{frame:?} {first:?} looks different");
        }
    }

    /// A right press off an open list or menu closes it and does no more.
    #[test]
    fn a_right_click_closes_the_game_menu() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        hud.fit = (1.0, [0.0, 0.0]);
        hud.menu = true;
        assert_eq!(hud.click([20.0, 9.0], true, &state, me, &[]), (false, None));
        assert!(hud.menu, "on its own button");
        assert_eq!(
            hud.click([400.0, 300.0], true, &state, me, &[]),
            (true, None)
        );
        assert!(!hud.menu && hud.open.is_some());
    }

    /// A question over a screen, and a planet's side panel, hide the help
    /// of what is under them.
    #[test]
    fn help_comes_only_from_the_window_on_top() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        hud.fit = (1.0, [0.0, 0.0]);
        let camera = Camera::new([800.0, 600.0]);
        let helped = |hud: &mut Hud| {
            hud.pictures(&state, me, &[], &camera);
            let points = (0..7500).map(|i| [(i % 100) as f32 * 8.0, (i / 100) as f32 * 8.0]);
            points
                .filter(|p| moo3_client::screen::help_under(*p).is_some())
                .count()
        };
        assert!(helped(&mut hud) > 0);
        hud.confirm_new = true;
        assert_eq!(helped(&mut hud), 0);
        (hud.confirm_new, hud.confirm_exit) = (false, true);
        assert_eq!(helped(&mut hud), 0);
    }

    /// The DETAILS box takes the list to the picked planet as the others do
    /// (`0x4c8480`).
    #[test]
    fn the_planets_list_goes_to_the_picked_planet_with_details() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        hud.fit = (1.0, [0.0, 0.0]);
        let spots = hud.planet_spots(&state, me).unwrap();
        let fit = scroll_bar::LineFit {
            room: 310.0,
            total: spots.len(),
            shown: main_screen::PLANET_LINES,
        };
        hud.planet_pick = Some(spots[1]);
        hud.planet_bar = hud.planet_bar.step(10, fit);
        hud.click([180.0, 498.0], false, &state, me, &[]);
        let list = hud.list(&state, me, &[]).unwrap();
        let line = (0..600)
            .map(|y| [180.0, y as f32])
            .find(|q| list.line_at(*q) == Some(2));
        hud.click(line.unwrap(), false, &state, me, &[]);
        assert_eq!(hud.planet_details, 2);
        assert_eq!(hud.planet_bar.first(fit), 1);
    }

    /// The Technology screen's tab is where the original takes it (QA's
    /// click at 405, 63), and a school picked there starts its information
    /// at the top. The matrix's arrow moves its thumb five pixels.
    #[test]
    fn the_technology_tabs_and_bars_go_as_the_originals() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        hud.fit = (1.0, [0.0, 0.0]);
        hud.open = Some("MainUI_TechPanel_Frame".to_owned());
        hud.tech_matrix = true;
        let (rows, bar) = hud.matrix_rows(&state, me).unwrap();
        let fit = main_screen::matrix_fit(rows.len());
        let (screen, origin, _) = hud.open_content(&state, me, &[]).unwrap();
        let (panel, at, _) = hud.tech_panel(screen, origin, &state, me, &[]).unwrap();
        let (list, size) = Hud::matrix_box(panel, at).unwrap();
        hud.click(
            [list[0] + size[0] - 5.0, list[1] + 5.0],
            false,
            &state,
            me,
            &[],
        );
        let moved = bar.above(fit) - hud.matrix_scroll.unwrap().above(fit);
        assert!(
            moved > 0.0 && moved < main_screen::MATRIX_ROW_STEP,
            "{moved}"
        );
        // The wheel over the list, and over the information.
        let before = hud.matrix_scroll.unwrap();
        let on = [list[0] + 50.0, list[1] + 50.0];
        assert!(hud.tech_wheel(on, -4, &state, me, &[]));
        assert_eq!(hud.matrix_scroll, Some(before.step(-4, fit)));
        let long = scroll_bar::Fit {
            room: 100.0,
            tall: 400.0,
        };
        let four = Bar::default().step(4, long);
        let info = main_screen::MATRIX_INFO_LIST;
        moo3_client::screen::drew_list(info, long);
        let (screen, origin, _) = hud.open_content(&state, me, &[]).unwrap();
        let (panel, at, view) = hud.tech_panel(screen, origin, &state, me, &[]).unwrap();
        let parts = moo3_client::screen::areas(panel, at, &view.view);
        let on = parts.iter().find(|a| a.name == info).unwrap().at;
        assert!(hud.tech_wheel([on[0] + 20.0, on[1] + 20.0], 4, &state, me, &[]));
        assert_eq!(hud.matrix_info_bar, four);
        hud.click([405.0, 63.0], false, &state, me, &[]);
        assert!(!hud.tech_matrix, "RESEARCH took no click");
        // RESEARCH's three.
        for list in [main_screen::INFO_LIST, main_screen::OVERVIEW_LIST] {
            moo3_client::screen::drew_list(list, long);
        }
        let (screen, origin, content) = hud.open_content(&state, me, &[]).unwrap();
        let parts = moo3_client::screen::areas(screen, origin, &content.view);
        let spot = |name: &str| {
            let a = parts.iter().find(|a| a.name == name).unwrap();
            ([a.at[0] + 20.0, a.at[1] + 20.0], a.size[1])
        };
        let spots = ["UpInfRct", "OvervRct", main_screen::RESEARCH_ITEMS].map(spot);
        for (q, _) in spots {
            assert!(hud.tech_wheel(q, 4, &state, me, &[]));
        }
        assert_eq!((hud.tech_info_bar, hud.tech_overview_bar), (four, four));
        let e = state.empire(me.unwrap()).unwrap();
        let n = main_screen::research_item_apps(e).len();
        let fit = Hud::research_items_fit(n, spots[2].1);
        assert_eq!(hud.tech_items_bar, Bar::default().step(4, fit));
        assert!(!hud.tech_wheel([2.0, 2.0], 4, &state, me, &[]));
        hud.tech_info_bar = Bar::END;
        let (screen, origin, _) = hud.open_content(&state, me, &[]).unwrap();
        let parts = moo3_client::screen::areas(screen, origin, &View::default());
        let list = parts.iter().find(|a| a.name == "SchoolsR").unwrap().at;
        let line = main_screen::SCHOOL_LINE_STEP;
        hud.click(
            [list[0] + 20.0, list[1] + 2.5 * line],
            false,
            &state,
            me,
            &[],
        );
        assert_eq!(hud.tech_school, main_screen::school_order(&state)[2]);
        assert_eq!(hud.tech_info_bar, Bar::default());
    }

    /// BACK from a planet reached with the arrows picks that planet on the
    /// Planets list (`0x4c7c30`), and brings it into sight.
    #[test]
    fn back_from_a_planet_picks_the_one_last_shown() {
        use moo3_client::planet_screen::Done;
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        let spots = hud.planet_spots(&state, me).unwrap();
        hud.planet_pick = Some(spots[0]);
        hud.open_planet(spots[0], Opener::List);
        for _ in 0..6 {
            hud.planet_done(Done::Next { back: false }, &state, me);
        }
        let last = hud.info_at;
        assert_ne!(last, Some(spots[0]));
        hud.planet_done(Done::Back, &state, me);
        assert_eq!(hud.planet_pick, last);
        let line = spots.iter().position(|s| Some(*s) == last).unwrap();
        let fit = scroll_bar::LineFit {
            room: 310.0,
            total: spots.len(),
            shown: main_screen::PLANET_LINES,
        };
        let first = hud.planet_bar.first(fit);
        assert!((first..first + main_screen::PLANET_LINES).contains(&line));
    }

    /// The LOCATION map is 0.65 pixels a parsec from `plsLocRR`, with no
    /// marks of who holds the stars.
    #[test]
    fn the_location_map_is_where_the_original_has_it() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        hud.planets_location = true;
        let mut assets = hud.assets.take().unwrap();
        let mut fonts = HashMap::new();
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale: 1.0,
        };
        let origin = main_screen::FRAME_ORIGIN;
        let ([at, size], middle) = hud.planets_map_place(origin).unwrap();
        let shown = hud.planets_map(origin, &state, me, &mut painter);
        assert!(
            shown.iter().all(|p| p.size != [3.0; 2]),
            "a holder's square"
        );
        let achird = state
            .galaxy
            .names
            .iter()
            .position(|n| n == "Achird")
            .unwrap();
        let star = moo3_core::StarId(achird as u32);
        let p = moo3_client::scene::star_point(&state, star).unwrap();
        let spot = [middle[0] + 0.65 * p[0], middle[1] + 0.65 * p[1]];
        assert!(shown
            .iter()
            .skip(1)
            .any(|p| { (0..2).all(|i| (p.at[i] + p.size[i] / 2.0 - spot[i]).abs() < 0.01) }));
        assert_eq!([middle[0] - at[0], middle[1] - at[1]], [268.0, 161.0]);
        assert_eq!(size, [557.0, 303.0]);
    }

    /// A click on a line of the list only picks its planet, on the picked
    /// line too. A double click opens the empire's own planet (QA, the
    /// KLACKON turn-200 save).
    #[test]
    fn only_a_double_click_opens_a_planet_of_the_list() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        hud.fit = (1.0, [0.0, 0.0]);
        let own = main_screen::planet_rows(&state, me.unwrap());
        let mine = |s: &(usize, u8)| own.iter().any(|r| (r.star, r.orbit) == *s);
        let spots = hud.planet_spots(&state, me).unwrap();
        let fit = scroll_bar::LineFit {
            room: 310.0,
            total: spots.len(),
            shown: main_screen::PLANET_LINES,
        };
        let (screen, origin, content) = hud.open_content(&state, me, &[]).unwrap();
        let parts = moo3_client::screen::areas(screen, origin, &content.view);
        let list = parts.iter().find(|a| a.name == main_screen::PLANET_LIST);
        let at = list.unwrap().at;
        for ours in [true, false] {
            let line = spots.iter().position(|s| mine(s) == ours).unwrap();
            let bar = scroll_bar::Lines::default().step(line as isize, fit);
            let row = (line - bar.first(fit)) as f32;
            let y = at[1] + row * main_screen::PLANET_LINE_STEP + 12.0;
            // The planet's picture and its name.
            for x in [20.0, 70.0] {
                hud.planet_pick = None;
                for (double, opens) in [(false, false), (false, false), (true, ours)] {
                    hud.open = Some(main_screen::PLANETS_FRAME.to_owned());
                    hud.planet_bar = bar;
                    hud.double = double;
                    let (_, order) = hud.click([at[0] + x, y], false, &state, me, &[]);
                    assert_eq!(order, None);
                    assert_eq!(hud.planet_pick, Some(spots[line]));
                    let open = hud.open.as_deref() == Some(main_screen::PLANET_INFO);
                    assert_eq!(open, opens, "ours {ours}, {x}, double {double}");
                }
            }
        }
    }

    /// The list keeps its place as its order, view or filters change
    /// (`0x4c8760`), and moves only as far as shows the picked planet.
    #[test]
    fn the_planets_list_keeps_its_place() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        let spots = hud.planet_spots(&state, me).unwrap();
        let fit = scroll_bar::LineFit {
            room: 310.0,
            total: spots.len(),
            shown: main_screen::PLANET_LINES,
        };
        let first = |hud: &Hud| hud.planet_bar.first(fit);
        hud.planet_bar = hud.planet_bar.step(10, fit);
        hud.planet_view = 3;
        hud.planets_again(&state, me);
        assert_eq!(first(&hud), 10);
        for (picked, top) in [(12, 10), (3, 3), (8, 5), (5, 5)] {
            hud.planet_pick = Some(spots[picked]);
            hud.planets_again(&state, me);
            assert_eq!(first(&hud), top, "{picked}");
        }
        // Fewer planets: no further than the last.
        hud.planet_pick = None;
        hud.planet_bar = hud.planet_bar.step(1000, fit);
        hud.planet_filters = 1 << 3;
        hud.planets_again(&state, me);
        let total = hud.planet_spots(&state, me).unwrap().len();
        let less = scroll_bar::LineFit { total, ..fit };
        assert!(total > fit.shown && total < fit.total);
        assert_eq!(hud.planet_bar.first(less), total - fit.shown);
    }

    /// The planet screen's arrows go through the player's planets as the
    /// Planets list has them (`0x4c7c30`), here by name as it opens, or as
    /// the empire gained them when the screen's key opened it (`0x572210`).
    #[test]
    fn the_next_planet_goes_by_what_opened_the_screen() {
        use moo3_client::planet_screen::Done;
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        let stars = |hud: &mut Hud, back: bool| {
            let mut out: Vec<String> = Vec::new();
            for _ in 0..12 {
                hud.planet_done(Done::Next { back }, &state, me);
                let star = hud.info_at.unwrap().0;
                let name = &state.galaxy.names[star];
                if out.last() != Some(name) {
                    out.push(name.clone());
                }
            }
            out
        };
        let achird = state.galaxy.names.iter().position(|n| n == "Achird");
        let home = (achird.unwrap(), 1);
        hud.open_planet(home, Opener::List);
        let seen = stars(&mut hud, false);
        assert_eq!(seen[..3], ["Achird", "Bleoberis", "Drakka"]);
        // Not by the systems' numbers, where Tarsin follows Achird.
        let rows = main_screen::planet_rows(&state, me.unwrap());
        let by_number = rows.iter().find(|r| r.star > home.0).unwrap();
        assert_eq!(state.galaxy.names[by_number.star], "Tarsin");
        // The list's sort is followed, others' planets are passed over.
        hud.planet_sort = [1, 0];
        hud.open_planet(home, Opener::List);
        let held = main_screen::held_planets(&state, me.unwrap());
        let mut all = hud.planet_spots(&state, me).unwrap();
        all.retain(|p| held.contains(p));
        for k in 0..all.len() {
            hud.info_at = Some(all[k]);
            let next = all[(k + 1) % all.len()];
            assert_eq!(hud.next_planet(&state, me, false), Some(next));
            hud.info_at = Some(next);
            assert_eq!(hud.next_planet(&state, me, true), Some(all[k]));
        }
        // By the key, the empire's own list.
        hud.open_planet(held[0], Opener::Key);
        assert_eq!(hud.next_planet(&state, me, false), Some(held[1]));
        assert_eq!(hud.next_planet(&state, me, true), held.last().copied());
        // From the star system screen, that system's.
        hud.open_planet(home, Opener::System);
        for _ in 0..6 {
            hud.info_at = hud.next_planet(&state, me, false);
            assert_eq!(hud.info_at.unwrap().0, home.0);
        }
    }

    /// The picked line's mark lies under what the line shows, at the
    /// layout's full strength (`0x705590`; QA's picture of the original).
    #[test]
    fn the_picked_planets_mark_lies_under_its_line() {
        let Some((mut hud, state, me)) = planets_screen() else {
            return;
        };
        let camera = Camera::new([800.0, 600.0]);
        let spots = hud.planet_spots(&state, me).unwrap();
        // The first draws lay it out.
        hud.pictures(&state, me, &[], &camera);
        let plain = hud.pictures(&state, me, &[], &camera);
        hud.planet_pick = Some(spots[0]);
        let lit = hud.pictures(&state, me, &[], &camera);
        let same = |a: &Placed, b: &Placed| {
            a.at == b.at && a.size == b.size && a.image.rgba == b.image.rgba
        };
        let at = plain
            .iter()
            .zip(&lit)
            .position(|(a, b)| !same(a, b))
            .unwrap();
        let marks = lit.len() - plain.len();
        let pale = |p: &Placed| p.image.rgba[..4] == [110, 203, 250, 102];
        assert!(marks > 0 && lit[at..at + marks].iter().all(pale));
        // The planet's picture, the line's first, comes right after it.
        assert_eq!(plain[at].size, [50.0; 2]);
        assert!(same(&lit[at + marks], &plain[at]));
    }

    /// The hot keys work as the buttons do.
    #[test]
    fn keys_do_not_wait_for_the_assembly_screens() {
        use moo3_client::hotkeys::HotKey;
        let (mut hud, state) = bars_game();
        for ships in [false, true] {
            // (key, whether it does something, whether the screen stays)
            for (key, goes_on, stays) in [
                (HotKey::Department(2), true, false),
                (HotKey::Encyclopedia, true, false),
                (HotKey::SitRep, true, false),
                (HotKey::Map, true, false),
                (HotKey::EndTurn, true, true),
                (HotKey::List, true, true),
                (HotKey::Home, false, true),
                (HotKey::Colony, false, true),
                (HotKey::Planet { back: false }, false, true),
                (HotKey::Tab { back: false }, false, true),
                (HotKey::Level, false, true),
            ] {
                assemble(&mut hud, &state, ships);
                assert!(!hud.keys_wait());
                assert_eq!(hud.key_over_assembly(key), goes_on, "{key:?}");
                assert_eq!(hud.assembling(), stays, "{key:?}");
                hud.close_assembly();
            }
            assert!(hud.key_over_assembly(HotKey::Home), "on the map");
        }
    }

    /// After a load or a turn the map has asked before the SitRep opens, so
    /// the notes key shows the SitRep's note once it is closed (QA, section
    /// 159).
    #[test]
    fn the_notes_key_shows_the_sitreps_note_after_a_load() {
        let (mut hud, state) = notes_game();
        let me = Some(EmpireId(1));
        hud.note_list = vec![note(1, 0, 0), note(2, 5, 0)];
        hud.new_game_notes(None);
        hud.settings.masters_notes = false;
        for _ in 0..2 {
            hud.galaxy_opens(&state, me);
            hud.open = Some(main_screen::SITREP.to_owned());
            hud.ask_notes(&state, me);
            hud.open = None;
            hud.ask_notes(&state, me);
            hud.notes_again();
            assert_eq!(hud.notes.showing().map(|n| n.number), Some(2));
            hud.notes_next();
        }
        // With the SitRep left shut it is the map's.
        hud.galaxy_opens(&state, me);
        hud.ask_notes(&state, me);
        hud.notes_again();
        assert_eq!(hud.notes.showing().map(|n| n.number), Some(1));
    }

    /// Behind a note the whole screen, its bars too, shows at half its light.
    #[test]
    fn a_note_darkens_the_screen_behind_it() {
        let veil = noted();
        assert_eq!(veil.image.rgba, [0, 0, 0, 128]);
        assert_eq!((veil.at, veil.size), ([0.0; 2], [800.0, 600.0]));
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.new_game_notes(None);
        let empires = new_game_empires(Some((0, "Me", Default::default())), 1, &[]);
        let state = GameState::with_empires(3, &GalaxyConfig::default(), &empires);
        let camera = Camera::new([800.0, 600.0]);
        let veils = |hud: &mut Hud| {
            let out = hud.pictures(&state, Some(EmpireId(1)), &[], &camera);
            let dark = |p: &&Placed| p.image.rgba == [0, 0, 0, 128] && p.size == veil.size;
            out.iter().filter(dark).count()
        };
        hud.settings.masters_notes = false;
        assert_eq!(veils(&mut hud), 0);
        hud.notes_again();
        assert_eq!(veils(&mut hud), 1);
    }

    /// A Master's note over a battle phase is drawn there: unseen, it took
    /// every click of the combat scheduler's.
    #[test]
    fn a_note_shows_over_the_battle_phases() {
        use moo3_client::scheduler::{rows, Mode, LIST_AT, MODE_GROUP};
        use moo3_sim::battle_missions::{Came, Scheduled};
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (me, foe) = (EmpireId(1), EmpireId(2));
        let empires = new_game_empires(Some((0, "Me", Default::default())), 1, &[]);
        let state = GameState::with_empires(3, &GalaxyConfig::default(), &empires);
        let battle = Scheduled {
            person: true,
            star: moo3_core::StarId(3),
            empires: [me, foe],
            sides: [vec![me], vec![foe]],
            ships: [2, 3],
            strength: [vec![1], vec![3]],
            open: [[true, true, false, false, false]; 2],
            computer: [1, 1],
            missions: [1, 1],
            came: Came::CalledOff,
        };
        let camera = Camera::new([800.0, 600.0]);
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.new_game_notes(None);
        hud.schedule = rows(&[battle], me, &[]);
        hud.phase.me = Some(me);
        // The original's list has notes for all three (24 to 26).
        for (screen, phase) in [(24, 0), (25, 1), (26, 2)] {
            hud.scheduling = phase == 0;
            hud.orbital.up = phase == 1;
            hud.invasion.up = phase == 2;
            let noted = |hud: &mut Hud| {
                let out = hud.pictures(&state, Some(me), &[], &camera);
                out.iter().any(|p| p.image.rgba == [0, 0, 0, 128])
            };
            hud.settings.masters_notes = false;
            assert!(!noted(&mut hud), "{phase}");
            hud.notes_last = screen;
            hud.notes_again();
            if hud.notes.showing().is_none() {
                eprintln!("no note for screen {screen}");
                continue;
            }
            assert!(noted(&mut hud), "{phase}");
            for _ in 0..20 {
                let Some(shape) = hud.notes_shape.get() else {
                    break;
                };
                let button = [shape.at[0] + 300.0, shape.at[1] + shape.height - 20.0];
                hud.click(button, false, &state, Some(me), &[]);
                noted(&mut hud);
            }
            assert!(hud.notes.showing().is_none(), "{phase}");
        }
        // The scheduler's own buttons take clicks again.
        (hud.scheduling, hud.invasion.up) = (true, false);
        let control = [LIST_AT[0] + MODE_GROUP.0 + 20.0, LIST_AT[1] + 70.0];
        hud.click(control, false, &state, Some(me), &[]);
        assert_ne!(hud.schedule[0].mode, Mode::Cede);
    }

    /// "Your Home Solar System" is short: its box is as tall as its words ask,
    /// the blank lines at their end and the line more counted (`0x4ee2f0`), so
    /// nothing scrolls. "Galaxy Map" is longer than a box gets.
    #[test]
    fn a_short_masters_note_has_no_scroll_bar() {
        use moo3_client::masters_box::BODY;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (_, state) = bars_game();
        let me = state.empires.first().map(|e| e.id);
        let camera = Camera::new([800.0, 600.0]);
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.new_game_notes(None);
        let mut fit = |screen| {
            hud.notes_last = screen;
            hud.notes_again();
            hud.pictures(&state, me, &[], &camera);
            let key = hud.notes.showing().unwrap().key.clone();
            hud.notes_next();
            (key, moo3_client::screen::scrolled(BODY).unwrap())
        };
        let (key, home) = fit(2);
        assert_eq!(key, "SysS1");
        // Eleven lines, blank ones and all, ask for twelve of 14 points: just
        // the box at its tallest.
        assert_eq!((home.tall, home.room), (12.0 * 14.0, 168.0));
        assert!(home.fits());
        let (key, map) = fit(0);
        assert_eq!((key.as_str(), map.room), ("GMap1", 168.0));
        assert!(!map.fits());
    }

    /// The box's button, where the box for a long text puts it.
    fn press_button(hud: &mut Hud) {
        let n = hud.notes.showing().unwrap().clone();
        let shape = moo3_client::masters_box::shape(&n, 400.0);
        hud.notes_shape.set(Some(shape));
        hud.panel_click([shape.at[0] + 300.0, shape.at[1] + shape.height - 20.0]);
    }

    /// SHIP DESIGN's lists take a click where their rows are drawn, at the
    /// top and scrolled down.
    #[test]
    fn ship_design_rows_take_clicks_where_they_are() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        // A game far enough on for the designs to scroll.
        let games = originals.iter().map(|o| o.path.to_string_lossy());
        let mut games = games.filter_map(|p| load_game(&p, None, None, &|_, _| {}).ok());
        let Some((state, me, _, _)) = games.find(|(state, me, _, _)| {
            let e = me.and_then(|me| state.empire(me));
            e.is_some_and(|e| {
                main_screen::current_designs(state, e, main_screen::CurrentPicks::default()).len()
                    > 5
            })
        }) else {
            eprintln!("skipped: no .gam file with more than five designs in the install");
            return;
        };
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        hud.press_department(main_screen::SHIPYARDS_FRAME, &state);
        hud.design_current = true;
        let (screen, origin, content) = hud.open_content(&state, me, &[]).unwrap();
        let parts = content.tables[0].rows.len();
        let part_area = moo3_client::screen::areas(screen, origin, &View::default())
            .into_iter()
            .find(|a| a.name == design_lists::PARTS.rect)
            .unwrap();
        let (area, designs) = hud.current_designs_list(&state, me, origin).unwrap();
        for row in 0..parts.min(12) {
            let y = part_area.at[1] + 15.0 * row as f32 + 7.5;
            hud.click([part_area.at[0] + 20.0, y], false, &state, me, &[]);
            assert_eq!(hud.current_picks.part, row);
        }
        // Another design keeps the line of the parts (`0x517c10`).
        let part = hud.current_picks.part;
        for row in 0..5 {
            let y = area.at[1] + 17.0 * row as f32 + 8.5;
            hud.click([area.at[0] + 20.0, y], false, &state, me, &[]);
            assert_eq!(
                (hud.current_picks.design, hud.current_picks.part),
                (row, part)
            );
        }
        // The wheel over it scrolls it to its end, where the last design is
        // against the foot of the box.
        let over = [area.at[0] + 20.0, area.at[1] + 20.0];
        hud.design_wheel(over, 100, &state, me, &[]);
        let foot = area.at[1] + design_lists::DESIGNS.room;
        hud.click([over[0], foot - 8.5], false, &state, me, &[]);
        assert_eq!(hud.current_picks.design, designs.rows.len() - 1);
        // Its bar's up arrow moves it back, and picks nothing.
        let bar = hud.designs_bar;
        let arrow = [area.at[0] + area.size[0] + 7.0, area.at[1] + 7.0];
        hud.click(arrow, false, &state, me, &[]);
        assert_ne!(hud.designs_bar, bar);
        assert_eq!(hud.current_picks.design, designs.rows.len() - 1);
    }

    /// The wheel over an open item panel, as the original was seen to take
    /// it: SELECTED ITEM INFORMATION first, covered or not, then the panel's
    /// own lists, then the parts; and the Stealth box and filter by clicks.
    #[test]
    fn the_wheel_over_an_item_panel_and_the_stealth_controls() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let games = originals.iter().map(|o| o.path.to_string_lossy());
        let mut games = games.filter_map(|p| load_game(&p, None, None, &|_, _| {}).ok());
        // A game with more specials than the list shows at once.
        let Some((state, me, _, _)) = games.find(|(state, me, _, _)| {
            me.is_some_and(|me| design_panels::specials(state, Some(me)) > 7)
        }) else {
            eprintln!("skipped: no .gam file with enough specials in the install");
            return;
        };
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        hud.press_department(main_screen::SHIPYARDS_FRAME, &state);
        let press = |hud: &mut Hud, q: [f32; 2]| hud.click(q, false, &state, me, &[]);
        let wheel = |hud: &mut Hud, q: [f32; 2], by| hud.design_wheel(q, by, &state, me, &[]);

        // The Stealth box.
        press(&mut hud, [51.0, 228.0]);
        assert!(hud.new_design.stealth && hud.new_design.stealth_box);
        press(&mut hud, [51.0, 228.0]);
        assert!(!hud.new_design.stealth && !hud.new_design.stealth_box);

        // Enough parts for their list to scroll.
        for _ in 0..12 {
            press(&mut hud, [112.0, 414.0]);
            press(&mut hud, [643.0, 463.0]);
            assert!(hud.new_design.panel.is_none());
        }
        press(&mut hud, [112.0, 414.0]);
        let was = |hud: &Hud| {
            let info = hud.item_info(&state, me).1;
            (hud.new_design.panel.clone(), hud.parts_bar, info)
        };
        let start = was(&hud);
        assert!(start.0.is_some());
        // The list takes it, and no other.
        wheel(&mut hud, [300.0, 350.0], 1);
        let list = was(&hud);
        assert!(list.0 != start.0 && (list.1, list.2) == (start.1, start.2));
        wheel(&mut hud, [300.0, 350.0], -1);
        assert_eq!(was(&hud), start);
        // The description's right side is over the item information, which
        // has nothing to scroll and still takes it.
        wheel(&mut hud, [550.0, 360.0], 1);
        assert_eq!(was(&hud), start);
        // Under the list, the covered parts.
        wheel(&mut hud, [300.0, 450.0], 1);
        let parts = was(&hud);
        assert!(parts.1 != start.1 && parts.0 == start.0);
        // Beside every list, nothing.
        wheel(&mut hud, [100.0, 300.0], -1);
        assert_eq!(was(&hud), parts);
    }

    /// SHIP DESIGN by clicks and keys alone, as the original was seen to
    /// work: a design is named, changed and confirmed, is in the list and at
    /// the planets at once, and takes and loses its obsolete mark.
    #[test]
    fn a_design_is_named_confirmed_and_marked() {
        use main_screen::{DesignAsk, DesignLeave};
        use moo3_client::setup::Key;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let mut s = Session::new(state, me);
        let true_hash = s.state.state_hash();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        hud.press_department(main_screen::SHIPYARDS_FRAME, &s.state);
        fn click(hud: &mut Hud, s: &mut Session, at: [f32; 2]) {
            let (used, order) = hud.click(at, false, s.view(), s.player, s.queued());
            assert!(used, "{at:?}");
            for o in order.into_iter().chain(hud.ground_orders.drain(..)) {
                s.queue(o);
            }
        }
        let mine = |s: &Session| s.view().empire(me.unwrap()).unwrap().designs.clone();
        let words = |hud: &Hud, s: &Session| {
            let content = hud.open_content(s.view(), s.player, s.queued()).unwrap().2;
            content.view.texts[main_screen::DESIGN_NAME].clone()
        };
        const NAME: [f32; 2] = [635.0, 154.0];
        const CONFIRM: [f32; 2] = [368.0, 508.0];
        const AUTO: [f32; 2] = [196.0, 227.0];
        const NEW: [f32; 2] = [115.0, 119.0];
        const CURRENT: [f32; 2] = [320.0, 119.0];
        const FLEETS: [f32; 2] = [628.0, 85.0];
        const DESIGN: [f32; 2] = [405.0, 85.0];
        const CLOSE: [f32; 2] = [717.0, 508.0];
        let (yes, no, ok) = ([424.0, 365.0], [524.0, 365.0], [478.0, 362.0]);
        let n = mine(&s).len();

        // Naming: the box takes the keys until another click.
        click(&mut hud, &mut s, AUTO);
        assert!(!hud.design_typing());
        click(&mut hud, &mut s, NAME);
        assert!(hud.design_typing());
        let made = hud.new_design.name.field.text.clone();
        assert_eq!(hud.new_design.name.field.cursor, made.chars().count());
        for _ in 0..30 {
            hud.design_name().unwrap().key(&Key::Backspace);
        }
        // With no name it is invalid, and the box over it takes the clicks.
        click(&mut hud, &mut s, CONFIRM);
        assert_eq!(hud.new_design.asks, Some(DesignAsk::Invalid));
        click(&mut hud, &mut s, CLOSE);
        assert!(hud.new_design_open());
        click(&mut hud, &mut s, ok);
        assert_eq!(hud.new_design.asks, None);
        assert!(s.queued().is_empty());
        click(&mut hud, &mut s, NAME);
        hud.design_name().unwrap().key(&Key::Text("My ship".into()));
        hud.design_name().unwrap().key(&Key::Enter);
        assert!(hud.design_typing());
        assert_eq!(
            words(&hud, &s),
            format!("My ship{}", moo3_client::setup::CARET)
        );
        let long = "012345678901234567890123".to_owned();
        hud.design_name().unwrap().key(&Key::Text(long));
        assert_eq!(hud.new_design.name.field.text, "My ship0123456789012");
        for _ in 0..13 {
            hud.design_name().unwrap().key(&Key::Backspace);
        }

        // A part changed by hand: leaving asks first, but not for FLEETS.
        let parts = hud.new_design.draft.as_ref().unwrap().design.items.len();
        click(&mut hud, &mut s, [300.0, 284.0]);
        assert!(!hud.design_typing());
        click(&mut hud, &mut s, [373.0, 470.0]);
        if !hud.new_design.changed {
            // That line takes no more: any one that does will do.
            for row in 2..parts.min(12) {
                click(&mut hud, &mut s, [300.0, 269.0 + 15.0 * row as f32]);
                click(&mut hud, &mut s, [373.0, 470.0]);
            }
        }
        assert!(hud.new_design.changed);
        for (at, leave) in [
            (CURRENT, DesignLeave::CurrentTab),
            (NEW, DesignLeave::NewTab),
            (AUTO, DesignLeave::AutoBuild),
            (CLOSE, DesignLeave::Close),
        ] {
            click(&mut hud, &mut s, at);
            assert_eq!(hud.new_design.asks, Some(DesignAsk::Discard(leave)));
            click(&mut hud, &mut s, no);
            assert!(hud.new_design_open() && hud.new_design.asks.is_none());
            assert_eq!(words(&hud, &s), "My ship");
        }
        // YES for the open tab forgets the change but keeps the design.
        let draft = hud.new_design.draft.clone();
        click(&mut hud, &mut s, NEW);
        click(&mut hud, &mut s, yes);
        assert!(!hud.new_design.changed && hud.new_design.draft == draft);

        // Overfull it stays lit, and says it is invalid.
        let room = moo3_sim::designer::total::CAPACITY;
        hud.new_design.draft.as_mut().unwrap().design.totals[room] = Default::default();
        let content = hud.open_content(s.view(), me, &[]).unwrap().2;
        assert!(!content.view.buttons.contains_key(main_screen::CONFIRM_AT));
        click(&mut hud, &mut s, CONFIRM);
        assert_eq!(hud.new_design.asks, Some(DesignAsk::Invalid));
        click(&mut hud, &mut s, ok);

        // Confirmed: there at once, under its name, at the planets too.
        // AUTO-BUILD keeps the picked line, and REMOVE ITEM leaves it on the
        // next part.
        let told = |hud: &Hud, s: &Session| hud.item_info(s.view(), me).0;
        click(&mut hud, &mut s, [300.0, 299.0]);
        assert_eq!(hud.new_design.part_pick, 2);
        click(&mut hud, &mut s, AUTO);
        assert_eq!(hud.new_design.part_pick, 2);
        let before = told(&hud, &s);
        assert!(!before.is_empty());
        hud.new_design.name = main_screen::NameBox::of("My ship");
        click(&mut hud, &mut s, CONFIRM);
        assert_eq!(s.queued().len(), 1);
        assert_eq!(mine(&s).len(), n + 1);
        assert_eq!(mine(&s)[n].name, "My ship");
        assert_eq!(words(&hud, &s), "My ship");
        assert!(hud.new_design.confirmed && hud.new_design.draft.is_none());
        // The words of the last part stay, and CURRENT DESIGNS opens on
        // that line of its first design (`0x5182b0`).
        assert_eq!(told(&hud, &s), before);
        assert_eq!(hud.new_design.part_pick, 2);
        {
            click(&mut hud, &mut s, CURRENT);
            assert_eq!(hud.current_picks.part, 2);
            let picks = hud.current_picks;
            let own = main_screen::current_design_info(s.view(), me, &hud.names, picks);
            // A design with fewer parts lights none, and the words stay.
            let expected = if own.is_empty() { &before } else { &own };
            assert_eq!(&told(&hud, &s), expected);
            // Far past the end of any design's parts.
            let stay = told(&hud, &s);
            hud.current_picks.part = main_screen::BUCKET_LINES;
            hud.light_current(s.view(), me);
            assert_eq!(told(&hud, &s), stay);
            // NEW DESIGN starts again on the armour.
            click(&mut hud, &mut s, NEW);
            assert_eq!(hud.new_design.part_pick, 0);
            hud.new_design.name = main_screen::NameBox::of("My ship");
            hud.new_design.draft = None;
            hud.new_design.confirmed = true;
        }
        let e = s.view().empire(me.unwrap()).unwrap();
        let planets = s.view().galaxy.systems.iter().flatten();
        let planets = planets.flat_map(|x| &x.planets).filter(|p| p.owner == me);
        let new = u16::try_from(n).unwrap();
        assert!(planets
            .clone()
            .any(|p| main_screen::buildable_designs(s.view(), e, p).contains(&new)));
        // AUTO-BUILD now only blanks the name; a box starts over.
        click(&mut hud, &mut s, AUTO);
        assert_eq!(words(&hud, &s), "");
        click(&mut hud, &mut s, CONFIRM);
        assert_eq!(s.queued().len(), 1);
        main_screen::set_design_box(2, 0, s.view(), me, &mut hud.new_design);
        assert!(!hud.new_design.confirmed);
        assert_eq!(words(&hud, &s), "My ship");
        // So does coming back from FLEETS.
        hud.new_design.changed = true;
        click(&mut hud, &mut s, FLEETS);
        assert!(hud.ship_fleets && hud.new_design.asks.is_none());
        click(&mut hud, &mut s, DESIGN);
        assert!(hud.new_design_open() && !hud.new_design.changed);

        // Marked, it is `(obs)` in the list, and a second press ends that.
        click(&mut hud, &mut s, CURRENT);
        click(&mut hud, &mut s, [51.0, 228.0]);
        let list = |s: &Session, hud: &Hud| {
            let picks = hud.current_picks;
            let t = main_screen::current_design_view(s.view(), me, &hud.names, picks);
            t.unwrap().3.rows
        };
        let at = list(&s, &hud).len() - 1;
        hud.current_picks.design = at;
        let mark = [192.0, 227.0];
        click(&mut hud, &mut s, mark);
        assert_eq!(list(&s, &hud)[at], ["My ship (obs)"]);
        assert_eq!(words(&hud, &s), "My ship");
        assert_eq!(hud.current_picks.design, at);
        click(&mut hud, &mut s, mark);
        assert_eq!(list(&s, &hud)[at], ["My ship"]);
        assert_eq!(s.queued().len(), 1);
        // Hidden ones leave the list; past its end the first is picked.
        click(&mut hud, &mut s, [51.0, 228.0]);
        let shown = list(&s, &hud).len();
        hud.current_picks.design = shown - 1;
        click(&mut hud, &mut s, mark);
        assert_eq!(list(&s, &hud).len(), (shown - 1).max(1));
        assert_eq!(hud.current_picks.design, 0);
        // What is typed on this tab names nothing.
        click(&mut hud, &mut s, NAME);
        hud.design_name().unwrap().key(&Key::Text("zz".into()));
        assert!(words(&hud, &s).ends_with(&format!("zz{}", moo3_client::setup::CARET)));
        click(&mut hud, &mut s, [280.0, 145.0]);
        assert!(!words(&hud, &s).contains("zz"));

        // Shift with the mark takes its ships out of the queues at once.
        click(&mut hud, &mut s, [51.0, 228.0]);
        let last = list(&s, &hud).len() - 1;
        hud.current_picks.design = last;
        click(&mut hud, &mut s, mark);
        let place = s
            .state
            .galaxy
            .systems
            .iter()
            .enumerate()
            .find_map(|(i, x)| {
                let mut planets = x.iter().flat_map(|x| &x.planets);
                let p = planets.find(|p| p.owner == me && p.ship_queue.is_empty())?;
                Some((i, p.orbit))
            });
        if let Some((star, orbit)) = place {
            s.queue(Command::BuildShips {
                star: moo3_core::StarId(star as u32),
                orbit,
                design: new,
                count: 1,
            });
            let queue = |s: &Session| {
                let at = (star, orbit);
                main_screen::ordered_planet(s.view(), me.unwrap(), at, s.queued())
                    .unwrap()
                    .ship_queue
                    .len()
            };
            assert_eq!(queue(&s), 1);
            hud.keys = winit::keyboard::ModifiersState::SHIFT;
            click(&mut hud, &mut s, mark);
            hud.keys = winit::keyboard::ModifiersState::empty();
            assert_eq!(queue(&s), 0);
        }

        // All of it is only shown: the game changes as the turn is played,
        // to what was shown.
        assert_eq!(s.state.state_hash(), true_hash);
        let shown = mine(&s);
        let report = s.end_turn();
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let after = &s.state.empire(me.unwrap()).unwrap().designs;
        assert_eq!(after[n], shown[n]);
        assert_eq!(after.len(), n + 1);
    }

    /// Every drop-down box of the department screens, clicked where it is
    /// drawn, opens its list; a line picks, and a click elsewhere only
    /// closes it.
    #[test]
    fn drop_down_boxes_open_lists() {
        use main_screen::FleetMenu::{Forces, Ships};
        use moo3_client::dev_plans as plans;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        let yard = main_screen::SHIPYARDS_FRAME;
        let (empire, planets) = ("MainUI_EmpirePanel_Frame", "MainUI_PlanetsPanel_Frame");
        let (victory, tech) = ("MainUI_VictoryPanel_Frame", "MainUI_TechPanel_Frame");
        // The screen, its tab or category to click first, the box, and how
        // many lines its list has (0: it goes by the game).
        for (screen, tab, at, of, lines) in [
            (yard, None, [178.0, 158.0], ListBox::Design(0), 0),
            (yard, None, [178.0, 181.0], ListBox::Design(1), 0),
            (yard, None, [178.0, 204.0], ListBox::Design(2), 0),
            (
                yard,
                Some([320.0, 119.0]),
                [158.0, 151.0],
                ListBox::Filter(0),
                0,
            ),
            (
                yard,
                Some([320.0, 119.0]),
                [158.0, 174.0],
                ListBox::Filter(1),
                0,
            ),
            (
                yard,
                Some([320.0, 119.0]),
                [158.0, 199.0],
                ListBox::Filter(2),
                3,
            ),
            (
                yard,
                Some([628.0, 85.0]),
                [302.0, 116.0],
                ListBox::Fleets(Forces),
                6,
            ),
            (
                yard,
                Some([628.0, 85.0]),
                [644.0, 420.0],
                ListBox::Fleets(Ships),
                5,
            ),
            (
                empire,
                Some([558.0, 175.0]),
                [428.0, 326.0],
                ListBox::Government,
                0,
            ),
            (
                empire,
                Some([632.0, 86.0]),
                [134.0, 237.0],
                ListBox::Plan(plans::CLASS_BOX),
                35,
            ),
            (
                empire,
                Some([632.0, 86.0]),
                [134.0, 308.0],
                ListBox::Plan(plans::PLAN_BOX),
                12,
            ),
            (
                empire,
                Some([632.0, 86.0]),
                [134.0, 379.0],
                ListBox::Plan(plans::SLOT_BOX),
                3,
            ),
            (victory, None, [275.0, 136.0], ListBox::Analysed, 0),
            (
                victory,
                Some([520.0, 86.0]),
                [127.0, 306.0],
                ListBox::GraphBy,
                4,
            ),
            (
                victory,
                Some([670.0, 86.0]),
                [644.0, 185.0],
                ListBox::Expedition,
                0,
            ),
            (
                tech,
                Some([632.0, 87.0]),
                [214.0, 390.0],
                ListBox::Matrix,
                0,
            ),
            (planets, None, [180.0, 442.0], ListBox::PlanetSort(0), 17),
            (planets, None, [180.0, 461.0], ListBox::PlanetSort(1), 17),
            (planets, None, [180.0, 479.0], ListBox::PlanetView, 20),
            (planets, None, [180.0, 498.0], ListBox::PlanetDetails, 5),
        ] {
            hud.open = None;
            hud.ship_fleets = false;
            hud.design_current = false;
            hud.press_department(screen, &state);
            hud.victory_tab = 0;
            // The right button does nothing to a box.
            let click = |hud: &mut Hud, at, right: bool| {
                let (used, order) = hud.click(at, right, &state, me, &[]);
                assert_eq!(used, !right, "{of:?}");
                assert_eq!(order, None, "{of:?}");
            };
            if let Some(tab) = tab {
                click(&mut hud, tab, false);
            }
            click(&mut hud, at, true);
            assert!(hud.list(&state, me, &[]).is_none(), "{of:?}: right click");
            click(&mut hud, at, false);
            let list = hud.list(&state, me, &[]);
            let list = list.unwrap_or_else(|| panic!("{of:?} opened no list"));
            let n = list.items.len();
            assert!(n > 0 && (lines == 0 || n == lines), "{of:?}: {n} lines");
            assert!(list.items.iter().all(|i| !i.words.is_empty()), "{of:?}");
            // Only the planets screen's lists stand on their boxes here.
            let foot = list.at[1] + list.size[1] * n.min(moo3_client::dropdown::SHOWN) as f32;
            assert_eq!(foot == list.of[1], screen == planets, "{of:?}");
            // Off the list: it closes, and the screen stays up.
            click(&mut hud, [799.0, 599.0], false);
            assert!(hud.list(&state, me, &[]).is_none(), "{of:?}");
            assert_eq!(hud.open.as_deref(), Some(screen));
            // Its last line that shows is picked, and shown the next time.
            click(&mut hud, at, false);
            let line = n.min(moo3_client::dropdown::SHOWN) - 1;
            let y = list.at[1] + list.size[1] * line as f32 + 3.0;
            click(&mut hud, [list.at[0] + 5.0, y], false);
            assert!(hud.list(&state, me, &[]).is_none(), "{of:?}");
            click(&mut hud, at, false);
            let again = hud.list(&state, me, &[]).unwrap();
            assert_eq!(again.picked, line, "{of:?}");
            assert!(hud.close_list());
            assert!(!hud.close_list(), "nothing is left to close");
        }
    }

    /// FUNDING LEVELS stays in AU on another planet and in a loaded game,
    /// as `0x958fd0` does.
    #[test]
    fn the_au_view_outlives_the_planet_and_the_game() {
        let mut hud = Hud::load(None, 1, None);
        hud.planet.show_au(true);
        hud.open_planet((0, 0), Opener::List);
        assert!(hud.planet.in_au(), "opened again");
        hud.leave_game();
        assert!(hud.planet.in_au(), "another game loaded");
    }

    /// The lists the planet window, PERSONNEL and the foreign office keep
    /// themselves: the left button opens one, the right one does not, and
    /// Escape closes the screen with it, as the original's does.
    #[test]
    fn escape_closes_a_screen_with_its_open_list() {
        use moo3_client::diplomacy_screen::{diplomacy_empires, Panel, EMPHASIS, EXCHANGE};
        use moo3_client::planet_screen::PlanetScreen;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let loaded = originals.iter().find_map(|save| {
            let (state, me, ..) =
                load_game(&save.path.to_string_lossy(), None, None, &|_, _| {}).ok()?;
            let them = *diplomacy_empires(&state, me?).first()?;
            Some((state, me, them))
        });
        let Some((state, me, them)) = loaded else {
            eprintln!("skipped: no .gam file with a met empire in the install");
            return;
        };
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        let check = |hud: &mut Hud, at: [f32; 2], what: &str| {
            let screen = hud.open.clone();
            hud.click(at, true, &state, me, &[]);
            assert!(!hud.close_list(), "{what}: a right click opens no list");
            assert_eq!(hud.open, screen, "{what}");
            hud.click(at, false, &state, me, &[]);
            assert!(hud.close_list(), "{what}: a click opens the list");
            hud.click(at, false, &state, me, &[]);
            assert!(hud.escape() && hud.open.is_none(), "{what}: Escape");
            assert!(!hud.close_list(), "{what}: the list went too");
            hud.open = screen;
        };
        // PLANETARY INFRASTRUCTURE's kinds of area.
        let mut systems = state.galaxy.systems.iter().enumerate();
        let own = systems.find_map(|(star, s)| {
            let mut planets = s.as_ref()?.planets.iter();
            Some((star, planets.find(|p| p.owner == me)?.orbit))
        });
        hud.open_planet(own.unwrap(), Opener::System);
        hud.planet =
            PlanetScreen::open_at(Opener::System, moo3_client::sitrep::Shows::Infrastructure);
        let opens = |hud: &Hud, q: [f32; 2]| {
            let game = hud.planet_game(&state, me, &[]).unwrap();
            let mut planet = hud.planet.clone();
            planet.press(&game, q, false, false).is_some() && planet.close_list()
        };
        // Each try lays the screen out again; the box is over 100 wide and
        // over 8 high.
        let mut spots =
            (0..75).flat_map(|y| (0..9).map(move |x| [x as f32 * 90.0, y as f32 * 8.0]));
        let at = spots.find(|q| opens(&hud, *q)).unwrap();
        check(&mut hud, at, "the planet window");

        // The foreign matrix's two boxes.
        hud.open = Some(main_screen::FOREIGN_OFFICE_FRAME.to_owned());
        (hud.fo_senate, hud.fo_diplomacy) = (false, false);
        for name in ["MatrxCnR", "ShowCvDR"] {
            let (screen, origin, _) = hud.open_content(&state, me, &[]).unwrap();
            let parts = moo3_client::screen::areas(screen, origin, &View::default());
            let b = parts.iter().find(|a| a.name == name).unwrap().at;
            check(&mut hud, [b[0] + 3.0, b[1] + 3.0], name);
        }

        // A new exchange's emphasis; the first click is this turn's.
        hud.open_diplomacy();
        let (screen, origin, _) = hud.open_content(&state, me, &[]).unwrap();
        let spot = hud.diplomacy_at(screen, origin).unwrap();
        let panel = hud.layout_named(EXCHANGE).unwrap();
        let parts = moo3_client::screen::areas(panel, spot, &View::default());
        let b = parts.iter().find(|a| a.name == EMPHASIS).unwrap().at;
        hud.click([spot[0] + 1.0, spot[1] + 1.0], false, &state, me, &[]);
        (hud.fo_exchange.panel, hud.fo_exchange.them) = (Panel::New, Some(them));
        check(&mut hud, [b[0] + 3.0, b[1] + 3.0], "the exchange");

        // PERSONNEL's mission circles.
        hud.open = Some("MainUI_LeadersPanel_Frame".to_owned());
        hud.personnel.espionage = true;
        let (screen, origin, content) = hud.open_content(&state, me, &[]).unwrap();
        let mut all = hud.personnel_panels(screen, origin, &state, me, &[]);
        all.push((screen, origin, content));
        let mut parts = all
            .iter()
            .flat_map(|(l, at, c)| moo3_client::screen::areas(l, *at, &c.view));
        let b = parts.find(|a| a.name == personnel::CIRCLE_BOX).unwrap().at;
        let at = [b[0] + 3.0, b[1] + 3.0];
        drop(parts);
        drop(all);
        check(&mut hud, at, "PERSONNEL");
    }

    /// The empire box of the senate's PROPOSE NEW BILL, and those on the
    /// players' rows of a saved game about to be hosted.
    #[test]
    fn the_senates_and_the_lobbys_boxes_open_lists() {
        use moo3_client::setup::{Action, SeatShown, Setup};
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        // The bills are the rules'.
        let races = moo3_client::choose_race::Races::load(&install).unwrap();
        let choices = moo3_client::new_game::Choices::default();
        let me = (
            moo3_sim::empire::race_choice(3, 1),
            "Me",
            Default::default(),
        );
        let (mut state, me, _) = menu_game(None, 9, &races, me, None, &choices).unwrap();
        state.senate.seats[1] = moo3_sim::senate::seat::MEMBER;
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        hud.open = Some(main_screen::FOREIGN_OFFICE_FRAME.to_owned());
        (hud.fo_senate, hud.fo_diplomacy) = (true, false);
        hud.click([390.0, 490.0], false, &state, me, &[]);
        assert!(hud.fo_bills.proposing);
        hud.fo_bills.settle();
        let p = [425.0, 358.0];
        hud.click(p, true, &state, me, &[]);
        assert!(!hud.fo_bills.menu_open(), "a right click");
        hud.click(p, false, &state, me, &[]);
        assert!(hud.fo_bills.menu_open());
        hud.click([790.0, 300.0], true, &state, me, &[]);
        assert!(!hud.fo_bills.menu_open(), "a right click off it");
        hud.click(p, false, &state, me, &[]);
        assert!(hud.escape() && hud.open.is_none(), "Escape");
        assert!(!hud.fo_bills.menu_open());

        hud.open = None;
        let mut setup = Setup::new("Cy", "Cy's game");
        setup.hosting = true;
        let seat = |name: &str, person: usize| SeatShown {
            name: name.into(),
            empire: Some(["Velor", "Quan"][person].into()),
            empires: vec!["Velor".into(), "Quan".into()],
            person,
        };
        setup.players = vec![seat("Cy", 0), seat("Di", 1)];
        hud.setup = Some(setup);
        let (screen, ..) = hud.setup_layouts().unwrap();
        let games = moo3_client::screen::areas(&screen, [0.0, 0.0], &View::default())
            .into_iter()
            .find(|a| a.name == moo3_client::setup::GAMES)
            .unwrap();
        let on = (0..games.size[0] as i32)
            .step_by(10)
            .map(|x| [games.at[0] + x as f32, games.at[1] + 30.0])
            .find(|q| hud.seat_box(*q).is_some_and(|(i, _)| i == 1));
        let on = on.expect("the guest's empire box");
        hud.click(on, true, &state, me, &[]);
        assert!(hud.list(&state, me, &[]).is_none(), "a right click");
        hud.click(on, false, &state, me, &[]);
        let list = hud.list(&state, me, &[]).unwrap();
        assert_eq!((list.items[0].words.as_str(), list.picked), ("Velor", 1));
        hud.click([list.at[0] + 5.0, list.at[1] + 3.0], false, &state, me, &[]);
        assert_eq!(
            hud.setup_actions,
            [Action::Empire {
                player: 1,
                person: 0
            }]
        );
        assert!(hud.list(&state, me, &[]).is_none());
    }

    #[test]
    fn clicks_on_the_system_screens_free_planets_only_pick() {
        use moo3_client::system_screen as sys;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (mut state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let me = me.unwrap();
        let (mut hud, _) = notes_game();
        // A planet nobody owns, with a colony task force of ours at it.
        let free = |p: &moo3_sim::system::Planet| p.owner.is_none() && !p.body.regions.is_empty();
        let mut systems = state.galaxy.systems.iter();
        let at = systems
            .position(|s| s.as_ref().is_some_and(|s| s.planets.iter().any(free)))
            .unwrap();
        let star = moo3_core::StarId(at as u32);
        let system = state.galaxy.systems[at].as_mut().unwrap();
        let planet = system.planets.iter_mut().find(|p| free(p)).unwrap();
        let orbit = planet.orbit;
        planet.migration_targets = 0;
        planet.body.regions[0].holder = Some(me);
        state.fog.explored[at] |= 1 << me.0;
        state.fleets.task_forces.retain(|t| t.star != star);
        let mut force = state.fleets.task_forces[0].clone();
        let id = moo3_core::TaskForceId(60_000);
        (force.id, force.owner, force.star) = (id, me, star);
        force.mission = moo3_sim::fleet::COLONY_TASK_FORCE;
        (force.travel, force.colonize) = (None, None);
        state.fleets.task_forces.push(force);

        let spots = sys::orbit_spots(&state, at, Some(me));
        let spot = spots.iter().find(|s| s.orbit == orbit).unwrap().centre;
        hud.open_system(&state, star, Some(me));
        hud.system_view.as_mut().unwrap().planet = None;
        let mut click = |double, queued: &[Command]| {
            hud.double = double;
            let (used, order) = hud.system_click(spot, &state, Some(me), queued).unwrap();
            assert!(used);
            assert_eq!(hud.system_view.as_ref().unwrap().planet, Some(orbit));
            order
        };
        // A click only picks it, a second one and a double click too.
        for double in [false, true, false, false] {
            assert_eq!(click(double, &[]), None);
        }
        let settle = Command::Colonize {
            task_force: id,
            star,
            orbit,
        };
        // A migration target shows by its name.
        let mark = |on| Command::SetMigrationTarget { star, orbit, on };
        let marked = |queued: &[Command]| {
            let marks = sys::orbit_marks(&state, at, orbit, Some(me), queued);
            marks.contains(&sys::OrbitMark::Picture("ico_sys_policset"))
        };
        assert!(!marked(&[]));
        assert!(marked(&[mark(true)]));
        assert!(!marked(&[mark(true), mark(false)]));
        // The colony mark goes by the list of targets, not by the ships sent.
        let sent = |queued: &[Command]| {
            let marks = sys::orbit_marks(&state, at, orbit, Some(me), queued);
            marks.contains(&sys::OrbitMark::Picture("ico_sys_colshipSent"))
        };
        assert!(!sent(&[settle]));
        let on = true;
        assert!(sent(&[Command::SetColonyTarget { star, orbit, on }]));
    }

    #[test]
    fn the_system_screen_picks_planets_and_the_star() {
        use moo3_client::system_screen as sys;
        // A game with planets: the install's first save.
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let (mut hud, _) = notes_game();
        let star = state
            .galaxy
            .systems
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| !s.planets.is_empty()))
            .unwrap();
        hud.open_system(&state, moo3_core::StarId(star as u32), None);
        assert_eq!(hud.selected, Some(moo3_core::StarId(star as u32)));
        let spots = sys::orbit_spots(&state, star, None);
        let last = spots.last().unwrap();
        // A planet picks it; the star picks none.
        let done = hud.system_click(last.centre, &state, None, &[]);
        assert_eq!(done, Some((true, None)));
        assert_eq!(hud.system_view.as_ref().unwrap().planet, Some(last.orbit));
        let corner = [sys::STAR_AT[0] + 5.0, sys::STAR_AT[1] + 5.0];
        hud.system_click(corner, &state, me, &[]);
        assert_eq!(hud.system_view.as_ref().unwrap().planet, None);
        // Outside the map's area the main screen takes the click.
        assert_eq!(hud.system_click([400.0, 590.0], &state, me, &[]), None);
        // A screen over it takes its clicks.
        hud.open = Some(main_screen::PLANET_INFO.to_owned());
        assert_eq!(hud.system_click(last.centre, &state, me, &[]), None);
    }

    /// A slow second click on the player's own planet does nothing, a double
    /// click opens its screen, and one on the star goes back to the map.
    #[test]
    fn double_clicks_open_a_planet_and_leave_the_system() {
        use moo3_client::system_screen as sys;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let home = state.empire(me.unwrap()).unwrap().home.unwrap();
        assert!(sys::enters(&state, home, me));
        let (mut hud, _) = notes_game();
        hud.open_system(&state, home, me);
        let picked = hud.system_view.as_ref().unwrap().planet.unwrap();
        let spots = sys::orbit_spots(&state, home.0 as usize, me);
        let at = spots.iter().find(|s| s.orbit == picked).unwrap().centre;
        hud.double = false;
        hud.system_click(at, &state, me, &[]);
        assert_eq!(hud.open, None);
        hud.double = true;
        hud.system_click(at, &state, me, &[]);
        assert_eq!(hud.open.as_deref(), Some(main_screen::PLANET_INFO));
        hud.open = None;
        let corner = [sys::STAR_AT[0] + 5.0, sys::STAR_AT[1] + 5.0];
        hud.double = false;
        hud.system_click(corner, &state, me, &[]);
        assert_eq!(hud.system_view.as_ref().unwrap().planet, None);
        hud.double = true;
        hud.system_click(corner, &state, me, &[]);
        assert!(hud.system_view.is_none());
    }

    /// One step a notch, on every list, and one however far the wheel was
    /// turned at once (`0x706c10` reads it once a frame).
    #[test]
    fn a_notch_of_the_wheel_is_one_step() {
        let turned = [1.0, -1.0, 3.0, -7.0, 0.2, 0.0];
        assert_eq!(turned.map(wheel_notch), [-1, 1, -1, 1, 0, 0]);
        // For a bar that goes by pixels, times the setting.
        assert_eq!(scroll_bar::notch(-1, 4), -4);
    }

    /// The wheel over a Master's note scrolls its text; beside it the wheel
    /// is left to what is under it.
    #[test]
    fn the_wheel_scrolls_a_masters_note() {
        use moo3_client::masters_box::{shape, BODY};
        let (mut hud, _) = bars_game();
        hud.fit = (1.0, [0.0, 0.0]);
        let fit = scroll_bar::Fit {
            room: 100.0,
            tall: 400.0,
        };
        moo3_client::screen::drew_list(BODY, fit);
        hud.notes_shape.set(None);
        assert!(!hud.notes_wheel([400.0, 250.0], 4));
        let note = moo3_data::rules::masters_notes::Note {
            key: "GMap1".into(),
            number: 1,
            screen: 0,
            size: 1,
            across: 1,
            down: 1,
            min_turn: 0,
            next: 0,
        };
        let s = shape(&note, 400.0);
        hud.notes_shape.set(Some(s));
        assert!(!hud.notes_wheel([s.at[0] - 5.0, s.at[1] + 80.0], 4));
        assert_eq!(hud.notes_bar, Bar::default());
        assert!(hud.notes_wheel([s.at[0] + 100.0, s.at[1] + 80.0], 4));
        assert_eq!(hud.notes_bar, Bar::default().step(4, fit));
    }

    /// The FORCES list goes on past its box's foot, as the original's; its
    /// entries have no backing but the picked one's.
    #[test]
    fn the_forces_list_scrolls_to_every_ship() {
        use moo3_client::system_screen as sys;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (mut state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let me = me.unwrap();
        let kind = |s: &moo3_sim::fleet::Ship| state.design(s.owner, s.design).map(|d| d.kind);
        let mut ships = state.fleets.ships.iter();
        let system = |s: &&moo3_sim::fleet::Ship| {
            let system = kind(s) == Some(moo3_sim::fleet::HullKind::System);
            system && s.owner == me && !s.gone && s.task_force.is_none()
        };
        let one = ships.find(system).expect("a system ship").clone();
        // Seven of them there and nothing else of ours.
        for s in &mut state.fleets.ships {
            s.gone |= s.owner == me && s.star == one.star;
        }
        for t in &mut state.fleets.task_forces {
            t.disbanded |= t.owner == me && t.star == one.star;
        }
        for _ in 0..7 {
            let id = moo3_core::ShipId(state.fleets.ships.len() as u32);
            state
                .fleets
                .ships
                .push(moo3_sim::fleet::Ship { id, ..one.clone() });
        }
        let star = one.star.0 as usize;
        let all = sys::forces(&state, star, Some(me), false);
        assert_eq!(all.len(), 7);
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.open_system(&state, one.star, Some(me));
        hud.system_view.as_mut().unwrap().forces = true;
        let list = hud.forces_list(false).unwrap();
        let at = |x: f32, y: f32| [list.at[0] + x, list.at[1] + y];
        let mut pick = |q: [f32; 2]| {
            hud.system_click(q, &state, Some(me), &[]);
            hud.system_view.as_ref().unwrap().picked
        };
        // The second row shows but for its last few pixels.
        assert_eq!(pick(at(100.0, 100.0)), Some(all[3]));
        assert_eq!(pick(at(100.0, 75.0)), Some(all[1]));
        // The lower arrow brings the rows up some pixels and picks nothing.
        let down = at(165.0, list.size[1] - 5.0);
        assert_eq!(pick(down), Some(all[1]));
        assert_eq!(pick(at(100.0, 75.0)), Some(all[3]));
        // At the end the last row stands on the box's foot, whole.
        for _ in 0..20 {
            pick(down);
        }
        assert_eq!(pick(at(10.0, list.size[1] - 3.0)), Some(all[6]));

        // Only the picked entry has a backing, and the badge its own size.
        let mut hud_assets = hud.assets.take().unwrap();
        let mut fonts = std::mem::take(&mut hud.fonts);
        let mut painter = InstallPainter {
            assets: &mut hud_assets,
            fonts: &mut fonts,
            scale: 1.0,
        };
        let count = |hud: &Hud, painter: &mut InstallPainter<'_>, size: f32| {
            let out = hud.system_pictures(&state, Some(me), &[], painter);
            let inside =
                |p: &&Placed| p.at[0] >= list.at[0] && p.at[1] >= list.at[1] && p.size[0] == size;
            out.iter().filter(inside).count()
        };
        assert_eq!(count(&hud, &mut painter, 79.0), 1);
        assert_eq!(count(&hud, &mut painter, 32.0), 3);
        hud.system_view.as_mut().unwrap().picked = None;
        assert_eq!(count(&hud, &mut painter, 79.0), 0);
    }

    /// The fleet panel opens at its own place with every line picked and no
    /// details, holds task forces under the computer's orders until CLEAR
    /// AI ORDERS, and sends them once (`0x44d290`).
    #[test]
    fn the_fleet_panel_sends_only_what_no_order_holds() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (mut state, me, _) = a_game(7);
        let (me, star) = (me.unwrap(), moo3_core::StarId(0));
        state.fleets.task_forces.clear();
        let ids: Vec<_> = (0..4).map(|_| force(&mut state, me.0, star.0)).collect();
        state.fleets.task_forces[0].duty = Some(moo3_sim::fleet::Duty {
            kind: moo3_sim::fleet::duty::DEFEND,
            target: star,
            against: None,
        });
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.fit = (1.0, [0.0; 2]);
        let mut camera = Camera::new([800.0, 600.0]);
        let at = moo3_client::scene::star_point(&state, star).unwrap();
        camera.open_on([at[0], at[1]]);
        let spot = fleet_spots(
            &state,
            Some(me),
            &[],
            usize::MAX,
            &camera,
            main_screen::map_box([800.0, 600.0]),
        );
        let spot = spot.into_iter().find(|s| s.star == star).unwrap();
        assert!(hud.open_fleet_panel(&state, Some(me), &[], &camera, spot.centre));
        let panel = hud.fleet_panel.as_ref().unwrap();
        assert_eq!((&panel.picked, panel.aiming), (&ids, true));

        let (layout, origin, view, _) = hud.fleet_panel_parts(&state, &[]).unwrap();
        assert_eq!(view.texts["TFrcsLst"], "");
        assert_eq!(view.buttons.get(FLEET_CLEAR), Some(&3));
        assert_eq!(view.buttons.get(FLEET_DISBAND), None);
        let areas = moo3_client::screen::areas(layout, origin, &view);
        let named = |n: &str| areas.iter().find(|a| a.name == n).unwrap().at;
        let (list, clear) = (named(FLEET_LIST_BOX), named(FLEET_CLEAR));
        assert_eq!(named("TFrcComR"), [17.0, 37.0]);

        // The list's scroll bar stays though all four lines fit.
        let mut assets = hud.assets.take().unwrap();
        let mut fonts = std::mem::take(&mut hud.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale: 1.0,
        };
        let drawn = hud.fleet_panel_pictures(&state, Some(me), &[], &mut painter);
        let arrow = |p: &&Placed| p.at == [list[0] + 166.0, list[1]];
        assert_eq!(drawn.iter().filter(arrow).count(), 1);

        // One of them has an order: a star gets nothing from any.
        let to = state.galaxy.stars.iter().find(|s| s.id != star).unwrap().id;
        assert_eq!(
            hud.fleet_panel_send(&state, Some(me), &[], to),
            Some(vec![])
        );
        hud.fleet_panel_sent(&state, &[]);
        assert!(hud.fleet_panel.as_ref().unwrap().aiming);
        // Picked alone and cleared, it goes; the button is spent.
        let click = |hud: &mut Hud, q: [f32; 2], queued: &[Command]| {
            hud.fleet_panel_click(q, &state, Some(me), queued);
            std::mem::take(&mut hud.ground_orders)
        };
        assert!(click(&mut hud, [list[0] + 60.0, list[1] + 10.0], &[]).is_empty());
        assert_eq!(hud.fleet_panel.as_ref().unwrap().picked, [ids[0]]);
        let press = [clear[0] + 20.0, clear[1] + 10.0];
        let mut queued = click(&mut hud, press, &[]);
        assert_eq!(queued, [Command::ClearDuty { task_force: ids[0] }]);
        assert!(click(&mut hud, press, &queued).is_empty());
        let sent = hud.fleet_panel_send(&state, Some(me), &queued, to).unwrap();
        assert!(!sent.is_empty());
        hud.fleet_panel_sent(&state, &queued);
        queued.extend(sent);
        assert_eq!(hud.fleet_panel_send(&state, Some(me), &queued, to), None);
    }

    /// The SitRep's link opens the office at DIPLOMACY, whichever of its
    /// tabs showed last, with nobody picked.
    #[test]
    fn the_sitreps_link_opens_the_diplomacy_tab() {
        let (mut hud, state) = notes_game();
        hud.open = Some(main_screen::SITREP.to_owned());
        assert!(!hud.foreign_office_open());
        (hud.fo_senate, hud.fo_diplomacy) = (true, false);
        hud.fo_exchange.them = Some(EmpireId(2));
        hud.fo_theme = Some(EmpireId(2));
        hud.follow(&SitrepLink::Diplomacy, &state, None, &[]);
        assert!(hud.foreign_office_open());
        assert_eq!((hud.fo_senate, hud.fo_diplomacy), (false, true));
        assert_eq!((hud.fo_exchange.them, hud.fo_theme), (None, None));
    }

    /// A session a turn on from `state`, and that turn's report with
    /// `kinds` told to the player.
    fn told(state: &GameState, kinds: &[&str]) -> (Session, TurnReport) {
        let mut session = Session::new(state.clone(), Some(EmpireId(1)));
        let mut report = session.end_turn();
        let news = |k: &&str| moo3_sim::reports::Report::new(EmpireId(1), *k);
        report.reports = kinds.iter().map(news).collect();
        (session, report)
    }

    /// The SitRep comes up after a turn only with a report its filters
    /// show; a turn without news stays on the map (`0x450220`).
    #[test]
    fn a_turn_without_news_stays_on_the_map() {
        use moo3_client::sitrep::{Item, Severity};
        use moo3_sim::reports::kind::SPECIAL_DISCOVERED;
        let (mut hud, state) = notes_game();
        hud.settings.masters_notes = false;
        hud.settings.sitrep_every_turn = true;
        let sitrep = Some(main_screen::SITREP);
        let (session, quiet) = told(&state, &[]);
        hud.turn_done(&session, &quiet);
        assert_eq!((hud.open.as_deref(), hud.sitrep_waits), (None, false));
        let (session, news) = told(&state, &[SPECIAL_DISCOVERED]);
        hud.turn_done(&session, &news);
        assert_eq!(hud.open.as_deref(), sitrep);
        // Left open, it goes when the next turn has nothing.
        hud.turn_done(&session, &quiet);
        assert_eq!(hud.open, None);
        // Filtered out, or with the option off, it stays shut.
        hud.sitrep_filters = 0;
        hud.turn_done(&session, &news);
        let shown = moo3_client::sitrep::opens(&hud.sitrep, 0);
        assert_eq!(hud.open.is_some(), shown);
        assert_eq!(hud.sitrep[0].severity == Severity::Event, shown);
        hud.sitrep_filters = moo3_client::sitrep::ALL_FILTERS;
        hud.open = None;
        hud.settings.sitrep_every_turn = false;
        hud.turn_done(&session, &news);
        assert_eq!(hud.open, None);
        // The port's own lines are listed but are no news.
        let mut own: Item = hud.sitrep[0].clone();
        own.own = true;
        assert!(!moo3_client::sitrep::opens(
            &[own],
            moo3_client::sitrep::ALL_FILTERS
        ));
    }

    /// Behind a Master's note the SitRep waits only when it has news.
    #[test]
    fn the_sitrep_waits_behind_a_note_only_with_news() {
        use moo3_sim::reports::kind::SPECIAL_DISCOVERED;
        for news in [false, true] {
            let (mut hud, state) = notes_game();
            hud.settings.sitrep_every_turn = true;
            let kinds: &[&str] = if news { &[SPECIAL_DISCOVERED] } else { &[] };
            let (session, report) = told(&state, kinds);
            hud.turn_done(&session, &report);
            assert_eq!((hud.open.as_deref(), hud.sitrep_waits), (None, news));
            // The map shows its note either way.
            hud.ask_notes(session.view(), session.player);
            assert_eq!(hud.notes.showing().map(|n| n.number), Some(1));
            press_button(&mut hud);
            assert_eq!(hud.notes.showing(), None);
            let sitrep = news.then_some(main_screen::SITREP);
            assert_eq!(hud.open.as_deref(), sitrep);
        }
    }

    /// A folder of a test's own, for saves.
    fn scratch(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("moo3-main-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// A game of the player's, made as the menu makes one: with the
    /// original's rules when the install is there.
    fn a_game(seed: u64) -> (GameState, Option<EmpireId>, moo3_net::SaveGame) {
        let races = moo3_client::choose_race::Races::default();
        let choices = moo3_client::new_game::Choices::default();
        let me = (0, "Me", Default::default());
        menu_game(None, seed, &races, me, None, &choices).unwrap()
    }

    #[test]
    fn two_games_from_the_menu_have_different_galaxies() {
        let galaxies = |mut seeds: moo3_client::seeds::Seeds| {
            [(); 2].map(|()| {
                let (state, _, record) = a_game(seeds.next_game());
                assert_eq!(record.start.seed, state.seed);
                state.state_hash().full
            })
        };
        let [a, b] = galaxies(moo3_client::seeds::Seeds::new(None));
        assert_ne!(a, b);
        let [a, b] = galaxies(moo3_client::seeds::Seeds::new(Some(9)));
        assert_eq!(a, b);
    }

    #[test]
    fn each_turn_is_saved_and_loads_again() {
        let d = scratch("auto");
        let (state, me, record) = a_game(4);
        assert!(new_game(&record));
        let mut session = Session::new(state, me);
        session.record = Some(record);
        let notes = moo3_sim::masters_notes::MastersNotes::new(vec![note(1, 0, 0)]);
        autosave(Some(&d), &session, &notes);
        for _ in 0..3 {
            session.end_turn();
            autosave(Some(&d), &session, &notes);
        }
        // Played again with an order in its battle: the turn's own
        // autosave is written over.
        session.replay_turn(Vec::new()).unwrap();
        autosave(Some(&d), &session, &notes);
        moo3_client::saves::finish_storing();
        let list = moo3_client::saves::list_autosaves(&d);
        assert_eq!(list.len(), 4);
        let last = list.iter().find(|s| s.turns == 3).unwrap();
        // It holds the state before its last turn, and loads by that alone.
        let held = moo3_client::saves::read(&last.path).unwrap();
        assert_eq!(held.stored.as_ref().map(|s| s.played), Some(2));
        let told = std::cell::RefCell::new(Vec::new());
        let tell = |done, of| told.borrow_mut().push((done, of));
        load_game(&last.path.to_string_lossy(), None, None, &tell).unwrap();
        assert!(told.borrow().iter().all(|&(_, of)| of == 1), "{told:?}");
        assert_eq!(last.name, "AutoSaveHistory:AutoSave_00004");
        let (loaded, player, record, _) =
            load_game(&last.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        assert_eq!(loaded.state_hash(), session.state.state_hash());
        assert_eq!(player, me);
        assert_eq!(record.notes, [(1, false)]);
        assert!(!new_game(&record));
        // Orders given since wait in the save, and are there again.
        let me = me.unwrap();
        session.queue(moo3_sim::Command::SetOppression { level: 4 });
        let path = moo3_client::saves::path_for(&d, "mid-turn");
        let save = save_of(&session, &notes).unwrap();
        moo3_client::saves::write(&path, &save).unwrap();
        store_state(&path, save, &session, false);
        moo3_client::saves::finish_storing();
        assert!(moo3_client::saves::read(&path).unwrap().stored.is_some());
        let (state, player, record, _) =
            load_game(&path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        assert_eq!(player, Some(me));
        let mut back = Session::new(state, player);
        back.keep(record);
        assert_eq!(back.queued(), session.queued());
        assert_eq!(back.end_turn().hash, session.end_turn().hash);
        assert_eq!(back.state.empire(me).map(|e| e.oppression), Some(4));
        // Neither a staged battle nor a game with no record is saved, nor
        // one in a run that does not.
        let none = scratch("auto-none");
        session.staged = true;
        autosave(Some(&none), &session, &notes);
        session.staged = false;
        autosave(None, &session, &notes);
        session.record = None;
        autosave(Some(&none), &session, &notes);
        assert!(!none.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn message_lines_break_between_words() {
        let lines = ["one two three".to_owned(), "four".to_owned()];
        let width = |w: &str| w.len() as f32;
        let words = ["one two", "three", "four"];
        assert_eq!(wrapped(&lines, 8.0, width), words);
        assert_eq!(wrapped(&lines, 13.0, width), lines);
        // A word too long stands alone.
        assert_eq!(wrapped(&lines, 2.0, width), ["one", "two", "three", "four"]);
    }

    /// The line for a player who is back went into the shut chat panel unseen,
    /// and two players could have one name.
    #[test]
    fn a_player_who_is_back_lights_the_chat_tab() {
        let (mut state, _, _) = a_game(1);
        for e in &mut state.empires {
            e.name = "Player".into();
        }
        let id = state.empires[2].id;
        let mut hud = Hud::load(None, 1, None);
        hud.open = Some(main_screen::SITREP.to_owned());
        hud.player_left(&state, id);
        hud.player_left(&state, id);
        // The waiting screen shows who plays before the turn does.
        let computers = |hud: &Hud, state: &GameState| {
            let changed = [&hud.players_back, &hud.left_said];
            let v = main_screen::wait_players(state, &hud.ended, changed, &|_| None);
            let count = v.texts.values().find(|t| t.starts_with("Remaining"));
            let n = count.and_then(|t| t.rsplit(' ').next()?.parse().ok());
            n.unwrap_or(0usize)
        };
        state.empires[2].controller = Controller::Human;
        let gone = computers(&hud, &state);
        let own = state.empires[1].id;
        let me = Some(own);
        hud.player_back(&state, id, me);
        hud.player_back(&state, id, me);
        state.empires[2].controller = Controller::Ai;
        assert_eq!(computers(&hud, &state), gone - 1);
        assert_eq!(hud.chat.lines.len(), 2);
        assert!(hud.players_back.contains(&id));
        assert!(hud.chat_blink.is_some() && !hud.chat.open);
        // An old host comes back, whom no line said was gone; this
        // machine's own player needs none.
        let host = state.empires[3].id;
        hud.player_back(&state, host, me);
        assert_eq!(hud.chat.lines.len(), 3);
        hud.player_back(&state, own, me);
        assert_eq!(hud.chat.lines.len(), 3);
        // The tab opens it and shuts it again.
        hud.press_chat();
        assert!(hud.chat.open && hud.chat_blink.is_none());
        hud.chat_line();
        assert!(hud.chat_blink.is_none(), "the line is on show");
        hud.press_chat();
        assert!(!hud.chat.open);
        // It is there in a network game only.
        assert_eq!(hud.chat_tab_at(), None);
        hud.networked = true;
        assert_eq!(hud.chat_tab_at(), Some(moo3_client::chat::SHUT));
        // A battle phase covers panel and tab, which take no click there.
        hud.press_chat();
        assert!(hud.chat_at().is_some());
        hud.scheduling = true;
        assert_eq!((hud.chat_at(), hud.chat_tab_at()), (None, None));
        hud.scheduling = false;
        hud.orbital.up = true;
        assert_eq!((hud.chat_at(), hud.chat_tab_at()), (None, None));
    }

    #[test]
    fn the_menu_and_the_chat_move_in_and_out_and_a_quick_press_turns_them() {
        let (mut hud, state) = notes_game();
        let start = std::time::Instant::now();
        let at = |ms: u64| start + std::time::Duration::from_millis(ms);
        let (normal, off) = (moo3_client::slide::speed(2), moo3_client::slide::speed(0));
        let step = |hud: &mut Hud, ms, speed| hud.slide_on(at(ms), speed, &state, None, &[]);
        step(&mut hud, 0, normal);
        assert!(!hud.sliding());
        hud.menu = true;
        hud.chat.open = true;
        step(&mut hud, 100, normal);
        step(&mut hud, 130, normal);
        let part = Movers::part(&hud.movers.menu).unwrap();
        assert!((0.3..0.6).contains(&part), "{part}");
        assert!(Movers::part(&hud.movers.chat).is_some() && hud.sliding());
        // Neither is behind a tab, so the tabs still work.
        assert!(!hud.tabs_wait());
        // Shut again halfway, it goes back from where it is.
        hud.menu = false;
        step(&mut hud, 140, normal);
        assert!(Movers::part(&hud.movers.menu).unwrap() < part);
        step(&mut hud, 300, normal);
        assert!(!hud.sliding());
        // With the animations off it is there at once.
        hud.menu = true;
        step(&mut hud, 310, off);
        assert!(!hud.sliding());
    }

    #[test]
    fn tabs_and_presses_wait_while_a_panel_of_ship_design_moves() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let originals = moo3_client::saves::list_originals(&install.root().join("SaveGameFiles"));
        let Some(first) = originals.first() else {
            eprintln!("skipped: no .gam files in the install");
            return;
        };
        let (state, me, _, _) =
            load_game(&first.path.to_string_lossy(), None, None, &|_, _| {}).unwrap();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.settings.masters_notes = false;
        hud.fit = (1.0, [0.0, 0.0]);
        hud.press_department(main_screen::SHIPYARDS_FRAME, &state);
        let start = std::time::Instant::now();
        let at = |ms: u64| start + std::time::Duration::from_millis(ms);
        let normal = moo3_client::slide::speed(2);
        hud.slide_on(at(0), normal, &state, me, &[]);
        let click = |hud: &mut Hud, q| hud.click(q, false, &state, me, &[]).0;
        let (weapons, engines, inside) = ([95.0, 300.0], [95.0, 338.0], [300.0, 330.0]);
        assert!(click(&mut hud, weapons));
        let open = hud.new_design.panel.clone();
        assert!(open.is_some());
        hud.slide_on(at(100), normal, &state, me, &[]);
        hud.slide_on(at(150), normal, &state, me, &[]);
        assert!(hud.tabs_wait());
        // Another tab, a press on the panel and a department do nothing.
        for q in [engines, weapons, inside] {
            click(&mut hud, q);
            assert_eq!(hud.new_design.panel, open, "{q:?}");
        }
        hud.press_department("MainUI_TechPanel_Frame", &state);
        assert_eq!(hud.open.as_deref(), Some(main_screen::SHIPYARDS_FRAME));
        // Once it is there they work.
        let sounds = hud.slide_on(at(900), normal, &state, me, &[]);
        assert_eq!(sounds, [moo3_client::screen::PANEL_OPENS]);
        assert!(!hud.tabs_wait());
        hud.press_department("MainUI_TechPanel_Frame", &state);
        assert_eq!(hud.open.as_deref(), Some("MainUI_TechPanel_Frame"));
    }

    #[test]
    fn scripted_runs_leave_the_players_autosaves_alone() {
        assert!(!autosaves(false, false, false));
        assert!(autosaves(true, false, false));
        assert!(autosaves(false, true, false));
        assert!(autosaves(false, false, true));
    }

    /// An election opens the office at the senate by itself, and the
    /// SitRep that was to come up stays shut; not once the vote is given.
    #[test]
    fn an_election_opens_the_senate_by_itself() {
        use moo3_sim::senate::seat;
        let (mut hud, mut state) = notes_game();
        let me = Some(EmpireId(1));
        state.senate.seats[1] = seat::MEMBER;
        hud.open = Some(main_screen::SITREP.to_owned());
        hud.sitrep_waits = true;
        hud.fo_senate = false;
        hud.open_election(&state, me);
        assert_eq!(hud.open.as_deref(), Some(main_screen::SITREP));
        state.senate.election = true;
        state.senate.leaders = [Some(EmpireId(2)), Some(EmpireId(1))];
        hud.open_election(&state, me);
        assert!(hud.foreign_office_open() && hud.fo_senate && !hud.fo_diplomacy);
        assert!(!hud.sitrep_waits);
        // With nothing in the SitRep its button stays as it is.
        assert!(hud.sitrep_blink.is_none());
        state.senate.ballots[1] = Some(EmpireId(2));
        hud.open = None;
        hud.open_election(&state, me);
        assert_eq!(hud.open, None);
    }

    /// A battle at a planet of empire 1, attacked by empire 2.
    fn ground_battle() -> moo3_sim::ground::GroundRecord {
        use moo3_sim::ground::{Army, GroundRecord};
        GroundRecord {
            star: moo3_core::StarId(3),
            orbit: 1,
            empires: [2, 1].map(EmpireId),
            plans: [2, 25],
            result: -99,
            tallies: Default::default(),
            strength: [0, 30],
            forces: Vec::new(),
            holders: Vec::new(),
            turns: 0,
            before: [Army::default(), Army::default()],
            after: [Army::default(), Army::default()],
            ordered: [false; 2],
            person: true,
            rating: [3, 3],
            battleground: [1, 1],
            region: 0,
            terrain: 10,
            field: 7,
            attacker_first: true,
            special: Default::default(),
            species: [0, 1],
            value: 0,
            rng: moo3_core::rng::GameRng::new(5),
        }
    }

    /// In a network game a ground battle's COMMIT is told to the others once,
    /// and its row shows no result before the host says it is over.
    #[test]
    fn a_shared_ground_battle_waits_for_the_host() {
        use moo3_client::invasion::Invasion;
        use moo3_client::orbital::Click;
        use moo3_net::{BattleNews, BattleStep, Landing};
        let me = EmpireId(1);
        let state = GameState::new(5, &Default::default());
        let battle = ground_battle();
        let at = Landing::of(&battle);
        let mut hud = Hud::load(None, 1, None);
        hud.shared = true;
        hud.phase.me = Some(me);
        hud.invasion = Invasion::new(&[battle], me, &Default::default());
        hud.invasion.shared = true;
        hud.enter_phase(2);
        let all = std::iter::successors(Some([0.0f32, 0.0]), |p| {
            let p = [p[0] + 4.0, p[1]];
            let p = if p[0] < 800.0 { p } else { [0.0, p[1] + 4.0] };
            (p[1] < 600.0).then_some(p)
        });
        let commit = all
            .into_iter()
            .find(|p| matches!(hud.invasion.click(*p), Some(Click::Commit(0))))
            .unwrap();
        hud.invasion_click(commit, Some(me));
        assert_eq!(
            std::mem::take(&mut hud.steps_out),
            [BattleStep::CommitGround(at)]
        );
        assert!(!hud.invasion.rows[0].done);
        hud.battle_news(&BattleNews::GroundCommitted(at, 1), &state);
        // Only the first counts.
        hud.invasion_click(commit, Some(me));
        assert!(hud.steps_out.is_empty() && !hud.invasion.all_done());
        hud.battle_news(&BattleNews::GroundOver(at), &state);
        assert!(hud.invasion.all_done() && hud.at_phase(2));
    }

    /// Whoever leads their side sees the battle's report once the host says
    /// it is over, also when there was a space battle to end before it.
    #[test]
    fn a_shared_ground_battle_is_told_of_once_it_is_over() {
        use moo3_client::ground_window::Window;
        use moo3_client::invasion::Invasion;
        use moo3_net::{BattleNews, Landing};
        let state = GameState::new(5, &Default::default());
        let mut battle = ground_battle();
        battle.ordered = [true; 2];
        let at = Landing::of(&battle);
        for me in battle.empires {
            let mut hud = Hud::load(None, 1, None);
            hud.shared = true;
            hud.phase.me = Some(me);
            hud.end_phase();
            hud.invasion = Invasion::new(&[battle.clone()], me, &Default::default());
            hud.invasion.shared = true;
            hud.enter_phase(2);
            hud.invasion.rows[0].control = true;
            hud.ground = hud.invasion.commit(0).map(|b| Window::open(b, me));
            let told = |hud: &Hud| hud.ground.as_ref().unwrap().report().is_some();
            hud.ground_fought(&state);
            assert!(!told(&hud), "the other has yet to commit");
            hud.battle_news(&BattleNews::GroundOver(at), &state);
            assert!(told(&hud), "{me:?}");
        }
    }

    /// In a network game COMMIT waits for the others, and what follows a
    /// phase for everyone.
    #[test]
    fn a_shared_scheduler_waits_for_the_host() {
        use moo3_client::scheduler::{rows, Mode};
        use moo3_net::{BattleNews, BattleStep, Meeting, TakesPart};
        use moo3_sim::battle_missions::{Came, Scheduled};
        let setups = ["Ann", "Bo", "Cy"].map(|name| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: moo3_sim::empire::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let state = GameState::with_empires(7, &GalaxyConfig::default(), &setups);
        let [me, ally, foe] = [1, 2, 3].map(EmpireId);
        let battle = |star: u32, friends: &[EmpireId]| Scheduled {
            person: true,
            star: moo3_core::StarId(star),
            empires: [me, foe],
            sides: [friends.to_vec(), vec![foe]],
            ships: [2, 3],
            strength: [vec![1; friends.len()], vec![3]],
            open: [[true, true, false, false, false]; 2],
            computer: [1, 1],
            missions: [1, 1],
            came: Came::CalledOff,
        };
        let all = [battle(3, &[me]), battle(5, &[me, ally])];
        let [above, m] = [0, 1].map(|i| Meeting::of(&all[i]));
        let mut hud = Hud::load(None, 1, None);
        hud.shared = true;
        hud.phase.me = Some(me);
        hud.phase.combats = Some(5);
        hud.schedule = rows(&all, me, &[]);
        hud.enter_phase(0);
        assert!(hud.at_phase(0) && !hud.waiting);
        // The first to control cedes the one above it, and nothing opens.
        hud.schedule[1].mode = Mode::Control;
        hud.commit_battle(1, &state);
        let commit = BattleStep::Commit;
        let sent = [
            commit(above, TakesPart::Cede),
            commit(m, TakesPart::Control),
        ];
        assert_eq!(std::mem::take(&mut hud.steps_out), sent);
        assert!(hud.scheduling && hud.battle.is_none());
        assert_eq!(hud.phase.combats, Some(4));
        // The ally has yet to: the row is not in progress before that.
        hud.battle_news(&BattleNews::Committed(m, 1), &state);
        let row = |hud: &Hud| {
            let r = &hud.schedule[1];
            (r.committed, r.progress, r.done)
        };
        assert_eq!(row(&hud), (true, false, false));
        hud.battle_news(&BattleNews::Committed(m, 2), &state);
        assert_eq!(row(&hud), (true, true, false));
        // Nothing to see here: closed at once, and over when the host says.
        hud.battle_news(&BattleNews::Started(m, vec![1]), &state);
        assert_eq!(hud.steps_out, [BattleStep::Closed(m)]);
        assert_eq!((row(&hud).2, hud.scheduling), (false, true));
        hud.battle_news(&BattleNews::Settled(m), &state);
        assert!(row(&hud).2);
        // CEDE ALL ends the player's phase; the next one waits for all.
        hud.cede_all();
        assert!(!hud.at_phase(0) && hud.resolving.is_none());
        assert_eq!(hud.resolving_what, main_screen::RESOLVING_SPACE);
        hud.enter_phase(1);
        assert!(!hud.at_phase(1));
        assert_eq!(hud.resolving_what, main_screen::RESOLVING_BOMBARDMENTS);
        // The host's time for the scheduler comes before the player's.
        hud.settings.scheduler = 60;
        assert_eq!(hud.scheduler_limit(), 60);
        hud.host_scheduler = Some(-1);
        assert_eq!(hud.scheduler_limit(), -1);
    }

    /// "Spies have stolen the Sub-Light Drives technologies from us!" in
    /// the KLACKON save of turn 200, followed: as the original shows it.
    #[test]
    fn the_technology_screen_orders_shares_as_it_closes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let g = rules.game_rules().unwrap();
        let config = moo3_sim::GalaxyConfig {
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(moo3_sim::RaceRules::new(&g, 1)),
            ..Default::default()
        };
        let setup = moo3_sim::EmpireSetup {
            name: "E".into(),
            controller: moo3_sim::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let state = GameState::with_empires(5, &config, &[setup]);
        let schools = state.empires[1].tech.schools.len();
        assert!(schools > 0);
        let me = Some(state.empires[1].id);
        let mut hud = Hud::load(None, 1, None);
        hud.open = Some("MainUI_TechPanel_Frame".into());
        assert!(hud.school_orders(&state, true).is_empty(), "none was moved");
        hud.move_school(0, |now| now + 1, &state, me, &[]);
        assert!(hud.school_orders(&state, false).is_empty(), "still open");
        hud.open = None;
        assert_eq!(hud.school_orders(&state, false).len(), schools);
        assert!(hud.school_orders(&state, false).is_empty(), "only once");
        // The turn ending under the open screen sends them too.
        hud.open = Some("MainUI_TechPanel_Frame".into());
        hud.move_school(0, |now| now + 1, &state, me, &[]);
        assert_eq!(hud.school_orders(&state, true).len(), schools);
    }

    /// The budget tab's sliders order as they are moved, and all four as the
    /// tab opens and closes (`0x4220a0`, `0x4228b0`).
    #[test]
    fn the_budget_tab_orders_its_shares_as_it_opens_and_moves() {
        let (mut hud, mut state) = notes_game();
        let me = Some(EmpireId(1));
        state.empires[1].treasury = 1_000_000;
        let shares = state.empires[1].budget_shares;
        assert!(
            hud.budget_orders(&state, me, &[], true).is_empty(),
            "closed"
        );
        hud.open = Some("MainUI_FinancePanel_Frame".into());
        let mut queued = hud.budget_orders(&state, me, &[], false);
        assert_eq!(queued.len(), shares.iter().filter(|s| **s > 0).count());
        assert!(hud.budget_orders(&state, me, &queued, false).is_empty());
        // The last row's right arrow, then a step of it held.
        hud.budget_at.set(Some([100.0, 100.0]));
        let right = moo3_client::budget_slider::WIDE + 3.0;
        let y = main_screen::SLIDER_BAR[1] + main_screen::SLIDER_ROW * 3.0 + 5.0;
        let q = [100.0 + main_screen::SLIDER_BAR[0] + right, 100.0 + y];
        let (sliders, orders) = hud.budget_press(q, &state, me, &queued).unwrap();
        let item = main_screen::SLIDER_ITEMS[3] as u8;
        let share = shares[usize::from(item)] + 4;
        assert_eq!(orders, [Command::SetBudgetShare { item, share }]);
        hud.budget_sliders = sliders;
        queued.extend(orders);
        hud.budget_again(q, &state, me, &queued);
        assert_eq!(hud.ground_orders.len(), 1);
        // Closed, there is nothing left to say.
        queued.append(&mut hud.ground_orders);
        hud.open = None;
        assert!(hud.budget_orders(&state, me, &queued, false).is_empty());
    }

    /// The thumb is taken where the layout draws it.
    #[test]
    fn a_schools_thumb_is_drawn_where_it_is_taken() {
        use moo3_client::school_slider::{along, Held, HALF};
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let hud = Hud::load(Some(&install), 1, None);
        let screen = &hud.all[&main_screen::TECH_SCREEN.to_ascii_lowercase()];
        let line = main_screen::SCHOOL_LINE;
        let line = moo3_client::screen::child_named(screen, "SchoolsR", line).unwrap();
        for share in [0, 25, 100] {
            let mut view = View::default();
            let to = along(share).round() - HALF;
            view.shift.insert("Thumb".into(), [to, 0.0]);
            let parts = moo3_client::screen::node_areas(screen, line, [40.0, 60.0], &view);
            let part = |name: &str| parts.iter().find(|a| a.name == name).unwrap();
            let track = part(main_screen::SCHOOL_BAR).at[0] + main_screen::SCHOOL_TRACK_AT;
            let thumb = part("Thumb").at[0];
            assert!(Held::on_thumb(track, share, thumb + 1.0), "{share}");
            assert!(Held::on_thumb(track, share, thumb + 2.0 * HALF - 1.0));
            assert!(!Held::on_thumb(track, share, thumb - 1.0));
        }
    }

    #[test]
    fn a_stolen_technologys_link_shows_as_in_the_original() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let Some(save) = std::env::var_os("MOO3_KLACKON_SAVE") else {
            eprintln!("skipped: set MOO3_KLACKON_SAVE to the KLACKON save of turn 200 to run");
            return;
        };
        let root = install.root().to_string_lossy().into_owned();
        let (state, me, _, _) =
            load_game(&save.to_string_lossy(), Some(&root), None, &|_, _| {}).unwrap();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        // Another school, and rows scrolled away.
        hud.tech_school = 0;
        hud.matrix_scroll = Some(Bar::END);
        hud.matrix_info_bar = Bar::END;
        hud.follow(&SitrepLink::Research("WarpDrv3".into()), &state, me, &[]);
        let names = |r: &main_screen::MatrixRow| -> Vec<String> {
            let apps = &state.races.as_ref().unwrap().research.applications;
            let name = |&i: &usize| main_screen::Names::get(&hud.names.techs, &apps[i].id);
            r.apps.iter().map(name).collect()
        };
        let (rows, bar) = hud.matrix_rows(&state, me).unwrap();
        let above = bar.above(main_screen::matrix_fit(rows.len()));
        let first = (above / main_screen::MATRIX_ROW_STEP).round() as usize;
        let shown = &rows[first..first + main_screen::MATRIX_ROWS_SHOWN];
        let shown: Vec<_> = shown.iter().map(|r| (r.level, names(r))).collect();
        let row = |level, names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
            (level, names)
        };
        assert_eq!(
            shown,
            [
                row(9, &["Sub-Light Drives", "Catalyst Design"]),
                row(10, &[]),
                row(11, &[]),
                row(12, &["ECM II"]),
            ]
        );
        let (screen, origin, content) = hud.open_content(&state, me, &[]).unwrap();
        // The panel over the shut tab, and the open one over the panel.
        assert_eq!(content.view.raise, ["Backgrnd", "TMatrixR"]);
        let (_, _, panel) = hud.tech_panel(screen, origin, &state, me, &[]).unwrap();
        assert_eq!(panel.view.texts["Header#2"], "Sub-Light Drives, LEVEL 9");
        let words = &panel.view.texts[main_screen::MATRIX_INFO_LIST];
        assert!(words.starts_with("Sub-Light Drives allow maximum mobility"));
        for figure in ["158", "9%", "133"] {
            assert!(words.contains(figure), "{figure} in {words}");
        }
        let bar = panel.view.scroll[main_screen::MATRIX_INFO_LIST];
        assert_eq!(bar, Bar::default());
    }

    /// The galaxy map comes up with the SitRep over it, after the notes,
    /// if it has anything and the option says so; an election keeps it
    /// shut and its button blinks until pressed.
    #[test]
    fn the_sitrep_opens_first_and_blinks_under_an_election() {
        use moo3_sim::senate::seat;
        let (mut hud, mut state) = notes_game();
        let me = Some(EmpireId(1));
        let turn = moo3_net::SaveGame::new([0; 32], [0; 32], {
            moo3_net::StartGame {
                settings: moo3_net::Settings::new("A", None, DIFFICULTY),
                seed: 3,
                empires: Vec::new(),
                people: Vec::new(),
            }
        });
        // A new game has nothing to tell.
        hud.saved_sitrep(Some(&turn), None, &state, me);
        hud.galaxy_opens(&state, me);
        assert_eq!((hud.open.as_deref(), hud.sitrep_waits), (None, false));
        // A game loaded tells its last turn.
        let mut last = moo3_net::LastTurn {
            before: state.clone(),
            report: state.clone().advance(&[]),
        };
        let told = moo3_sim::reports::Report::new(EmpireId(1), "SpecialDiscovered");
        last.report.reports = vec![told];
        hud.saved_sitrep(Some(&turn), Some(&last), &state, me);
        assert!(!hud.sitrep.is_empty());
        // The map's note comes first.
        hud.galaxy_opens(&state, me);
        assert_eq!((hud.open.as_deref(), hud.sitrep_waits), (None, true));
        press_button(&mut hud);
        assert_eq!(hud.open.as_deref(), Some(main_screen::SITREP));
        hud.open = None;
        hud.settings.sitrep_every_turn = false;
        hud.galaxy_opens(&state, me);
        assert_eq!(hud.open, None);
        // The election.
        state.senate.seats[1] = seat::MEMBER;
        state.senate.election = true;
        state.senate.leaders = [Some(EmpireId(2)), Some(EmpireId(1))];
        hud.galaxy_opens(&state, me);
        assert!(hud.foreign_office_open() && hud.sitrep_blink.is_none());
        hud.settings.sitrep_every_turn = true;
        hud.galaxy_opens(&state, me);
        assert!(hud.foreign_office_open() && !hud.sitrep_waits);
        assert!(hud.sitrep_blink.is_some());
        hud.press_sitrep();
        assert_eq!(hud.open.as_deref(), Some(main_screen::SITREP));
        assert!(hud.sitrep_blink.is_none());
    }

    /// Where each SitRep link leads (`0x456740`).
    #[test]
    fn the_sitreps_links_lead_where_the_originals_do() {
        use moo3_client::sitrep::{Link, Shows};
        let (mut hud, _) = notes_game();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let config = GalaxyConfig {
            star_count: 12,
            systems: Some(std::sync::Arc::new(rules.game_rules().unwrap().stars)),
            ..GalaxyConfig::default()
        };
        let mut state = GameState::new(3, &config);
        let me = Some(EmpireId(1));
        let open = |hud: &Hud| hud.open.clone().unwrap_or_default();
        let mut planets = state.galaxy.systems.iter().enumerate();
        let (star, orbit) = planets
            .find_map(|(i, s)| Some((i, s.as_ref()?.planets.first()?.orbit)))
            .unwrap();
        let planet = Link::Planet {
            star,
            orbit,
            shows: Shows::Queue(0),
        };
        let owned = |state: &mut GameState, by| {
            let system = state.galaxy.systems[star].as_mut().unwrap();
            system
                .planets
                .iter_mut()
                .find(|p| p.orbit == orbit)
                .unwrap()
                .owner = by;
        };
        // The player's own planet: its screen.
        owned(&mut state, me);
        hud.open = Some(main_screen::SITREP.to_owned());
        hud.follow(&planet, &state, me, &[]);
        assert_eq!(open(&hud), main_screen::PLANET_INFO);
        assert_eq!(hud.info_at, Some((star, orbit)));
        // Another's: the star system screen, with it picked.
        owned(&mut state, Some(EmpireId(2)));
        hud.open = Some(main_screen::SITREP.to_owned());
        hud.follow(&planet, &state, me, &[]);
        assert_eq!(hud.open, None);
        let view = hud.system_view.take().unwrap();
        assert_eq!((view.star, view.planet), (star, Some(orbit)));
        // A star: picked on the map, or with Shift its system screen.
        hud.open = Some(main_screen::SITREP.to_owned());
        hud.follow(&Link::System(star), &state, me, &[]);
        assert_eq!((hud.open.clone(), hud.system_view.is_none()), (None, true));
        assert_eq!(hud.selected.map(|s| s.0 as usize), Some(star));
        hud.keys = winit::keyboard::ModifiersState::SHIFT;
        hud.follow(&Link::System(star), &state, me, &[]);
        assert_eq!(hud.system_view.take().map(|v| v.star), Some(star));
        hud.keys = Default::default();
        // The leaders and the spies.
        hud.follow(&Link::Leaders, &state, me, &[]);
        assert_eq!(open(&hud), "MainUI_LeadersPanel_Frame");
        assert!(!hud.personnel.espionage);
        let spy = moo3_client::sitrep::SpyLink::Line(0);
        hud.follow(&Link::Spy(spy), &state, me, &[]);
        assert!(hud.personnel.espionage && !hud.personnel.spy_list);
        assert_eq!(hud.personnel.linked, Some(spy));
        // An Antaran X on the Victory screen's last tab, and any other
        // technology in the matrix.
        hud.follow(&Link::Research("AntarX02".into()), &state, me, &[]);
        assert_eq!(open(&hud), "MainUI_VictoryPanel_Frame");
        assert_eq!(hud.victory_tab, 2);
        hud.follow(&Link::Research("Netizens".into()), &state, me, &[]);
        assert_eq!(open(&hud), "MainUI_TechPanel_Frame");
        assert!(hud.tech_matrix);
        // The senate for a member, else DIPLOMACY.
        hud.follow(&Link::Senate, &state, None, &[]);
        assert!(hud.foreign_office_open());
        let member = main_screen::shown_empire(&state, None)
            .is_some_and(|me| main_screen::senate_tab_open(&state, me));
        assert_eq!((hud.fo_senate, hud.fo_diplomacy), (member, !member));
    }

    #[test]
    fn screens_open_their_masters_notes_and_the_box_takes_clicks() {
        let (mut hud, state) = notes_game();
        let me = Some(EmpireId(1));
        // The galaxy map shows its note as the game starts.
        hud.ask_notes(&state, me);
        assert_eq!(hud.notes.showing().map(|n| n.number), Some(1));
        // Any click goes to the box; one beside its button does nothing.
        assert!(hud.panel_click([5.0, 5.0]));
        assert_eq!(hud.notes.showing().map(|n| n.number), Some(1));
        press_button(&mut hud);
        assert_eq!(hud.notes.showing(), None);
        // Back on the map, nothing more.
        hud.ask_notes(&state, me);
        assert_eq!(hud.notes.showing(), None);
        // The planet screen: NEXT, then CLOSE, and the waiting sitrep.
        hud.open = Some(main_screen::PLANET_INFO.to_owned());
        hud.ask_notes(&state, me);
        assert_eq!(hud.notes.showing().map(|n| n.number), Some(2));
        hud.sitrep_waits = true;
        press_button(&mut hud);
        assert_eq!(hud.notes.showing().map(|n| n.number), Some(3));
        assert_eq!(hud.open.as_deref(), Some(main_screen::PLANET_INFO));
        press_button(&mut hud);
        assert_eq!(hud.notes.showing(), None);
        assert_eq!(hud.open.as_deref(), Some(main_screen::SITREP));
        assert!(!hud.panel_click([5.0, 5.0]));
    }

    #[test]
    fn the_notes_key_shows_the_last_screens_notes_again() {
        let (mut hud, state) = notes_game();
        let me = Some(EmpireId(1));
        let shown = |hud: &Hud| hud.notes.showing().map(|n| n.number);
        hud.ask_notes(&state, me);
        press_button(&mut hud);
        hud.notes_again();
        assert_eq!(shown(&hud), Some(1));
        hud.notes_next();
        assert_eq!(shown(&hud), None);
        hud.open = Some(main_screen::PLANET_INFO.to_owned());
        hud.ask_notes(&state, me);
        press_button(&mut hud);
        press_button(&mut hud);
        // Back on the map, which asks only as a turn starts: the planet
        // screen's first note still.
        hud.open = None;
        hud.ask_notes(&state, me);
        hud.notes_again();
        assert_eq!(shown(&hud), Some(2));
        hud.notes_next();
        hud.notes_next();
        assert_eq!(shown(&hud), None);
        // The next turn it is the map's, with the notes turned off too.
        hud.galaxy_opens(&state, me);
        hud.settings.masters_notes = false;
        hud.open = None;
        hud.ask_notes(&state, me);
        assert_eq!(shown(&hud), None);
        hud.notes_again();
        assert_eq!(shown(&hud), Some(1));
    }

    #[test]
    fn the_history_graph_takes_clicks_drags_and_the_wheel() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (_, mut state) = notes_game();
        state.turn = 199;
        // Two hundred turns of fifty planets each.
        let held = moo3_sim::events::PowerTurn {
            planets: [50; 32],
            ..Default::default()
        };
        state.events.history = vec![held; 200];
        let me = Some(EmpireId(1));
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.fit = (1.0, [0.0, 0.0]);
        hud.open = Some(main_screen::VICTORY_FRAME.to_owned());
        hud.show_victory_tab(1);
        let (rect, size) = {
            let (s, o, _) = hud.open_content(&state, me, &[]).unwrap();
            let (panel, at, c) = hud.victory_panel(s, o, &state, me).unwrap();
            // Each of the graph's thumbs is placed by its own hook.
            assert!(c.view.thumbs.contains_key(main_screen::GRAPH_THUMBS[0]));
            let parts = moo3_client::screen::areas(panel, at, &c.view);
            let rect = parts.iter().find(|a| a.name == main_screen::GRAPH_RECT);
            let rect = rect.unwrap().clone();
            let g = main_screen::history_graph(&state, EmpireId(1), &hud.history, rect.size);
            (rect, g.size)
        };
        assert_eq!((rect.at[0], rect.size), (227.0, [518.0, 362.0]));
        let across = |hud: &Hud| hud.history.scrolled(size, rect.size)[0];
        let press = |hud: &mut Hud, q: [f32; 2], right| {
            moo3_client::thumb::press(q, || hud.click(q, right, &state, me, &[]));
        };
        let on = |x: f32, y: f32| [rect.at[0] + x, rect.at[1] + y];
        let end = size[0] - rect.size[0];
        assert_eq!(across(&hud), end);
        // A right click is not the graph's.
        press(&mut hud, on(100.0, 100.0), true);
        assert_eq!(hud.history.turn, None);
        press(&mut hud, on(100.0, 100.0), false);
        assert_eq!(hud.history.turn, Some(((end + 100.0) / 5.0) as u32));
        // Clicks made in the original on this turn, most on a turn's first
        // pixel.
        for (x, turn) in [
            (300.0, 111),
            (404.0, 131),
            (405.0, 132),
            (420.0, 135),
            (500.0, 151),
            (700.0, 191),
            (741.0, 199),
        ] {
            press(&mut hud, [x, 300.0], false);
            assert_eq!(hud.history.turn, Some(turn), "at {x}");
        }
        // The bar along the foot: its track, then its thumb dragged past
        // the end.
        let foot = rect.size[1] + 5.0;
        press(&mut hud, on(20.0, foot), false);
        assert_eq!(across(&hud), 0.0);
        press(&mut hud, on(30.0, foot), false);
        assert!(moo3_client::thumb::held().is_some());
        hud.drag_thumb(on(900.0, foot + 80.0), &state, me, &[]);
        assert_eq!(across(&hud), end);
        moo3_client::thumb::release();
        // The wheel goes up, never across, once there is more to see.
        hud.history.step_scale(false, false, true);
        hud.history.step_scale(false, false, true);
        let tall = |hud: &Hud| {
            main_screen::history_graph(&state, EmpireId(1), &hud.history, rect.size).size
        };
        let was = hud.history.scrolled(tall(&hud), rect.size);
        hud.history_wheel(on(100.0, 100.0), -2, &state, me);
        let now = hud.history.scrolled(tall(&hud), rect.size);
        assert_eq!(now[0], was[0]);
        assert!(tall(&hud)[1] > rect.size[1] && now[1] < was[1]);
        // Opened again it is at its end, on this turn.
        hud.victory_opens();
        assert_eq!((hud.history.turn, across(&hud)), (None, end));
    }

    #[test]
    fn the_departments_panels_lie_where_the_originals_do() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let hud = Hud::load(Some(&install), 1, None);
        for (frame, name) in main_screen::SCREENS {
            let screen = &hud.all[&name.to_ascii_lowercase()];
            let origin = main_screen::screen_origin(screen);
            let root = screen.roots().next().unwrap().position().unwrap();
            let at = [origin[0] + root[0], origin[1] + root[1]];
            let own = [
                main_screen::SITREP,
                main_screen::BUILD_QUEUE,
                main_screen::PLANET_INFO,
            ];
            if !own.contains(frame) {
                assert_eq!(at, [6.0, 25.0], "{name}");
            }
        }
        // The Y scale's right arrow on HISTORY takes a press from 391, 499.
        let (_, state) = notes_game();
        let me = Some(EmpireId(1));
        let mut hud = hud;
        hud.open = Some(main_screen::VICTORY_FRAME.to_owned());
        hud.show_victory_tab(1);
        let (s, o, _) = hud.open_content(&state, me, &[]).unwrap();
        let (panel, at, c) = hud.victory_panel(s, o, &state, me).unwrap();
        let parts = moo3_client::screen::areas(panel, at, &c.view);
        let arrow = parts.iter().find(|a| a.name == main_screen::Y_SCALE_UP);
        assert_eq!(arrow.unwrap().at, [391.0, 499.0]);
    }

    /// A left press at `from`, the pointer moved to `to`, and let go.
    fn drag(hud: &mut Hud, game: (&GameState, EmpireId), from: [f32; 2], to: [f32; 2]) {
        let (state, me) = (game.0, Some(game.1));
        moo3_client::thumb::press(from, || hud.click(from, false, state, me, &[]));
        if let Some(held) = &mut hud.panel_held {
            held.pull(to);
        }
        hud.drop_panel((state, me, &[]));
        moo3_client::thumb::release();
    }

    /// A game loaded in the same run keeps the map's place, a new one not.
    #[test]
    fn only_a_new_game_and_the_first_open_on_the_home_star() {
        assert!(opens_on_home(false, false));
        assert!(!opens_on_home(false, true));
        assert!(opens_on_home(true, true));
    }

    #[test]
    fn the_fleet_panel_goes_where_it_is_dragged() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (mut state, me, _) = a_game(7);
        let (me, star) = (me.unwrap(), moo3_core::StarId(0));
        state.fleets.task_forces.clear();
        let ids: Vec<_> = (0..9).map(|_| force(&mut state, me.0, star.0)).collect();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.fit = (1.0, [0.0; 2]);
        let mut camera = Camera::new([800.0, 600.0]);
        let at = moo3_client::scene::star_point(&state, star).unwrap();
        camera.open_on([at[0], at[1]]);
        let map = main_screen::map_box([800.0, 600.0]);
        let spots = fleet_spots(&state, Some(me), &[], usize::MAX, &camera, map);
        let spot = spots.into_iter().find(|s| s.star == star).unwrap().centre;
        let game = (&state, me);
        assert!(hud.open_fleet_panel(&state, Some(me), &[], &camera, spot));
        let corner = |hud: &Hud| {
            let shown = hud.panel_box(Panel::Fleets, (&state, Some(me), &[]));
            shown.unwrap().at
        };
        let list = |hud: &Hud| {
            let (layout, origin, view, _) = hud.fleet_panel_parts(&state, &[]).unwrap();
            let parts = moo3_client::screen::areas(layout, origin, &view);
            parts.into_iter().find(|a| a.name == FLEET_LIST_BOX)
        };
        // The fifth line is half in the box, and drawn cut there.
        let mut assets = hud.assets.take().unwrap();
        let mut fonts = std::mem::take(&mut hud.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale: 1.0,
        };
        let drawn = hud.fleet_panel_pictures(&state, Some(me), &[], &mut painter);
        let l = list(&hud).unwrap();
        let fifth = l.at[1] + 4.0 * FLEET_ROW;
        let foot = l.at[1] + l.size[1];
        let in_fifth = |p: &&Placed| {
            p.at[1] >= fifth && p.at[1] < foot && p.at[0] >= l.at[0] && p.at[0] < l.at[0] + 160.0
        };
        assert!(drawn.iter().filter(in_fifth).count() > 0);
        hud.assets = Some(assets);
        hud.fonts = fonts;
        // By its heading, as far as the pointer goes.
        drag(&mut hud, game, [60.0, 42.0], [260.0, 142.0]);
        assert_eq!(corner(&hud), [217.0, 137.0]);
        // A line there is picked, and does not drag; the gap under it does.
        let l = list(&hud).unwrap();
        let on = |x: f32, y: f32| [l.at[0] + x, l.at[1] + y];
        drag(&mut hud, game, on(60.0, FLEET_ROW + 10.0), on(0.0, 0.0));
        assert_eq!(hud.fleet_panel.as_ref().unwrap().picked, [ids[1]]);
        assert_eq!(corner(&hud), [217.0, 137.0]);
        drag(&mut hud, game, on(60.0, 34.0), on(50.0, 34.0));
        assert_eq!(hud.fleet_panel.as_ref().unwrap().picked, [ids[1]]);
        assert_eq!(corner(&hud), [207.0, 137.0]);
        // The arrows move the list alone, its track the panel too.
        let l = list(&hud).unwrap();
        let on = |x: f32, y: f32| [l.at[0] + x, l.at[1] + y];
        let above = |hud: &Hud| {
            let (layout, _, _, rows) = hud.fleet_panel_parts(&state, &[]).unwrap();
            let bar = hud.fleet_panel.as_ref().unwrap().bar;
            bar.above(fleet_fit(layout, rows.len()))
        };
        let foot = on(173.0, l.size[1] - 5.0);
        drag(&mut hud, game, foot, [400.0, 400.0]);
        let one = above(&hud);
        assert!(one > 0.0 && one < FLEET_ROW, "{one}");
        assert_eq!(corner(&hud), [207.0, 137.0]);
        let track = on(173.0, l.size[1] - 20.0);
        drag(&mut hud, game, track, [track[0] + 10.0, track[1]]);
        assert!(above(&hud) > one);
        assert_eq!(corner(&hud), [217.0, 137.0]);
        // It stays inside the map.
        drag(&mut hud, game, [230.0, 142.0], [-500.0, -500.0]);
        assert_eq!(corner(&hud), [2.0, 22.0]);
        drag(&mut hud, game, [15.0, 27.0], [900.0, 900.0]);
        assert_eq!(corner(&hud), [798.0 - 203.0, 555.0 - 323.0]);
        // Another picture shows in it where it is; once closed it opens at
        // its own place.
        assert!(hud.open_fleet_panel(&state, Some(me), &[], &camera, spot));
        assert_eq!(corner(&hud), [595.0, 232.0]);
        hud.fleet_panel = None;
        assert!(hud.open_fleet_panel(&state, Some(me), &[], &camera, spot));
        assert_eq!(corner(&hud), FLEET_PANEL_AT);
    }

    #[test]
    fn the_system_screens_panels_go_where_they_are_dragged() {
        use moo3_client::system_screen as sys;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (state, me, _) = a_game(7);
        let me = me.unwrap();
        let star = state
            .galaxy
            .systems
            .iter()
            .position(|s| {
                let mut planets = s.iter().flat_map(|s| &s.planets);
                planets.any(|p| p.owner == Some(me))
            })
            .unwrap();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.fit = (1.0, [0.0; 2]);
        hud.open_system(&state, moo3_core::StarId(star as u32), Some(me));
        let game = (&state, me);
        let corner = |hud: &Hud, panel| hud.panel_box(panel, (&state, Some(me), &[])).map(|a| a.at);
        let planet = hud.system_view.as_ref().unwrap().planet;
        assert!(planet.is_some());
        // ECONOMICS starts three pixels over the map's edge; any press on
        // its ground puts it inside.
        assert_eq!(corner(&hud, Panel::Economics), Some([488.0, 40.0]));
        let ground = [488.0 + 160.0, 40.0 + 8.0];
        drag(&mut hud, game, ground, ground);
        assert_eq!(corner(&hud, Panel::Economics), Some([485.0, 40.0]));
        // Over the tabs it covers them, and planets under it stay unpicked.
        let to = [ground[0] - 200.0, ground[1] + 300.0];
        drag(&mut hud, game, ground, to);
        let at = corner(&hud, Panel::Economics).unwrap();
        assert_eq!(at, [285.0, 555.0 - 313.0]);
        let mut x = at[0] + 1.0;
        while x < at[0] + 313.0 {
            drag(&mut hud, game, [x, at[1] + 311.0], [x, at[1] + 311.0]);
            let v = hud.system_view.as_ref().unwrap();
            assert_eq!((v.planet, v.forces), (planet, false));
            x += 12.0;
        }
        // Its button works where it went, and does not drag it.
        let auto = {
            let by = hud.system_view.as_ref().unwrap().economics_by;
            let panel = hud.layout_named(sys::ECONOMICS).unwrap();
            let origin = panel_drag::moved(sys::AREA_AT, by);
            let parts = moo3_client::screen::areas(panel, origin, &View::default());
            let a = parts
                .iter()
                .find(|a| a.name == main_screen::ECON_AI)
                .unwrap();
            [a.at[0] + 20.0, a.at[1] + 9.0]
        };
        let (_, order) = hud.click(auto, false, &state, Some(me), &[]);
        assert!(order.is_some());
        assert_eq!(hud.panel_held, None);
        // FORCES closes it, and SURVEY brings it back in its place.
        let tab = |hud: &Hud, name: &str| {
            let bar = hud.layout_named(sys::MAIN_PANEL).unwrap();
            let parts = moo3_client::screen::areas(bar, sys::AREA_AT, &View::default());
            let a = parts.iter().find(|a| a.name == name).unwrap();
            [a.at[0] + a.size[0] / 2.0, a.at[1] + a.size[1] / 2.0]
        };
        drag(&mut hud, game, [at[0] + 160.0, at[1] + 8.0], [600.0, 50.0]);
        let (survey, forces) = (tab(&hud, sys::SURVEY_TAB), tab(&hud, sys::FORCES_TAB));
        drag(&mut hud, game, forces, forces);
        assert_eq!(corner(&hud, Panel::Economics), None);
        assert_eq!(corner(&hud, Panel::Forces), Some([581.0, 23.0]));
        // The forces panel, by its edge; its list goes along.
        let before = hud.forces_list(false).unwrap().at;
        drag(&mut hud, game, [583.0, 250.0], [383.0, 290.0]);
        assert_eq!(corner(&hud, Panel::Forces), Some([381.0, 63.0]));
        let after = hud.forces_list(false).unwrap().at;
        assert_eq!(after, [before[0] - 200.0, before[1] + 40.0]);
        // Its MY FORCES tab takes the press.
        let mine = {
            let panel = hud.layout_named(sys::TASK_FORCES).unwrap();
            let parts = moo3_client::screen::areas(panel, hud.forces_at(), &View::default());
            let a = parts.iter().find(|a| a.name == sys::MY_TAB).unwrap();
            [a.at[0] + 20.0, a.at[1] + 12.0]
        };
        drag(&mut hud, game, mine, [0.0, 0.0]);
        assert_eq!(corner(&hud, Panel::Forces), Some([381.0, 63.0]));
        drag(&mut hud, game, survey, survey);
        assert_eq!(corner(&hud, Panel::Economics), Some([488.0, 40.0]));
        drag(&mut hud, game, forces, forces);
        assert_eq!(corner(&hud, Panel::Forces), Some([581.0, 23.0]));
    }

    #[test]
    fn the_expeditions_scroll_in_their_box() {
        use moo3_client::screen::Painter;
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (_, mut state) = notes_game();
        let me = Some(EmpireId(1));
        state.antarans.expeditions = (0..20)
            .map(|i| moo3_sim::antarans::Expedition {
                task_force: moo3_core::TaskForceId(9000 + i),
                empire: EmpireId(1),
                phase: if i < 12 {
                    0
                } else {
                    moo3_sim::antarans::phase::ARCHEOLOGY
                },
                finds: 1,
                brought: false,
                countdown: 5,
            })
            .collect();
        let mut hud = Hud::load(Some(&install), 1, None);
        hud.main = true;
        hud.fit = (1.0, [0.0; 2]);
        hud.open = Some(main_screen::VICTORY_FRAME.to_owned());
        hud.show_victory_tab(2);
        let parts = |hud: &Hud| {
            let (s, o, _) = hud.open_content(&state, me, &[]).unwrap();
            let (panel, at, c) = hud.victory_panel(s, o, &state, me).unwrap();
            let view = c.view;
            (
                moo3_client::screen::areas(panel, at, &view),
                panel.clone(),
                at,
                view,
            )
        };
        let top = |hud: &Hud, name: &str| {
            let parts = parts(hud).0;
            parts.iter().find(|a| a.name == name).unwrap().at[1]
        };
        let list = parts(&hud).0;
        let list = list.iter().find(|a| a.name == main_screen::EXPEDITION_LIST);
        let list = list.unwrap().clone();
        assert_eq!(list.size, [405.0, 198.0]);
        let y0 = top(&hud, "OutbondR");
        let press = |hud: &mut Hud, y: f32| {
            let q = [list.at[0] + 397.0, list.at[1] + y];
            moo3_client::thumb::press(q, || hud.click(q, false, &state, me, &[]));
            q
        };
        // Twenty lines of 18 in 198: the track goes on by a box, and the
        // thumb to the last line, which stands on the box's foot.
        press(&mut hud, 180.0);
        assert_eq!(top(&hud, "OutbondR"), y0 - 162.0);
        let foot = top(&hud, "ArcheolR") + 8.0 * 18.0;
        assert_eq!(foot, list.at[1] + 198.0);
        hud.expedition_bar = Bar::default();
        press(&mut hud, 190.0);
        assert!(top(&hud, "OutbondR") < y0);
        let q = [list.at[0] + 100.0, list.at[1] + 100.0];
        hud.expedition_wheel(q, -1, &state, me);
        assert_eq!(top(&hud, "OutbondR"), y0);
        hud.expedition_wheel([list.at[0] - 30.0, q[1]], 3, &state, me);
        assert_eq!(top(&hud, "OutbondR"), y0);
        let q = press(&mut hud, 30.0);
        assert!(moo3_client::thumb::held().is_some());
        hud.drag_thumb([q[0], q[1] + 500.0], &state, me, &[]);
        moo3_client::thumb::release();
        assert_eq!(top(&hud, "OutbondR"), y0 - 162.0);
        // What is drawn of the lines stays in the box.
        let (_, panel, at, view) = parts(&hud);
        let mut assets = hud.assets.take().unwrap();
        let mut fonts = std::mem::take(&mut hud.fonts);
        let mut painter = InstallPainter {
            assets: &mut assets,
            fonts: &mut fonts,
            scale: 1.0,
        };
        assert_eq!(painter.scale(), 1.0);
        let (_, rows) = main_screen::expedition_pieces(&panel, at, &view, &mut painter);
        let lines = hud.expedition_lines(&panel, at, &view, &state, me, &mut painter);
        assert!(!rows.is_empty() && !lines.is_empty());
        for p in rows.iter().chain(&lines) {
            assert!(p.at[1] >= list.at[1] - 0.01, "{:?}", p.at);
            assert!(p.at[1] + p.size[1] <= list.at[1] + 198.01, "{:?}", p.at);
        }
        // The tab opens at its top again.
        hud.show_victory_tab(0);
        hud.show_victory_tab(2);
        assert_eq!(hud.expedition_bar, Bar::default());
    }

    #[test]
    fn notes_follow_the_option_and_the_save() {
        let (mut hud, state) = notes_game();
        let me = Some(EmpireId(1));
        hud.settings.masters_notes = false;
        hud.ask_notes(&state, me);
        assert_eq!(hud.notes.showing(), None);
        // Turned on again, the screen shows it when next opened.
        hud.settings.masters_notes = true;
        hud.open = Some(main_screen::PLANET_INFO.to_owned());
        hud.ask_notes(&state, me);
        assert_eq!(hud.notes.showing().map(|n| n.number), Some(2));
        // A save keeps what was seen.
        let mut record = moo3_net::SaveGame::new([0; 32], [0; 32], {
            moo3_net::StartGame {
                settings: moo3_net::Settings::new("A", None, DIFFICULTY),
                seed: 3,
                empires: Vec::new(),
                people: Vec::new(),
            }
        });
        record.notes = hud.notes.saved();
        let record = moo3_net::SaveGame::decode(&record.encode()).unwrap();
        let (mut again, _) = notes_game();
        again.new_game_notes(Some(&record));
        assert!(!again.notes.seen(1) && again.notes.seen(2) && !again.notes.seen(3));
        // No box for a game with no player.
        again.open = Some(main_screen::PLANET_INFO.to_owned());
        again.ask_notes(&state, None);
        assert_eq!(again.notes.showing(), None);
    }

    #[test]
    fn real_games_from_the_menu_take_their_settings() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let races = moo3_client::choose_race::Races::load(&install).unwrap();
        // Sixteen computer players on the smallest galaxy, a later race
        // for the player.
        let mut choices = moo3_client::new_game::Choices::default();
        choices.counters[0] = 16;
        choices.lists = [2, 3, 3, 6, 0];
        choices.flags[3] = false;
        let choice = moo3_sim::empire::race_choice(3, 1);
        // The race's own picks, as confirmed on RACE PICKS.
        let card = races.card(choice).unwrap();
        let picks = races.book.defaults((card.species, card.race));
        assert_eq!(picks.len(), 18);
        let (mut state, me, record) = menu_game(
            None,
            9,
            &races,
            (choice, "Testers", Default::default()),
            Some(picks.clone()),
            &choices,
        )
        .unwrap();
        assert_eq!(record.start.empires[0].picks.as_ref(), Some(&picks));
        let custom = &state.races.as_ref().unwrap().custom;
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].empire, moo3_core::EmpireId(1));
        assert_eq!(
            state.empires.len(),
            18,
            "the New Orions, the player, 16 others"
        );
        // The Ithkul never sit in the Senate; the other races toss for it.
        let ithkul = moo3_sim::empire::race_choice(7, 0);
        for (e, setup) in state.empires[2..].iter().zip(&record.start.empires[1..]) {
            let never = setup.start == moo3_sim::StartPreference::Outer;
            assert_eq!(never, e.race == ithkul, "{}", e.name);
            assert!(!never || state.senate.seats[e.id.0 as usize] == -1);
        }
        assert!(state.empires[2..].iter().any(|e| e.race == ithkul));
        // Every species comes twice before one comes a third time, the
        // player's race counted, and another seed draws other races.
        for species in 0..moo3_sim::empire::SPECIES_GROUPS {
            let first = state.empires[1..17].iter();
            let of = first.filter(|e| e.race % moo3_sim::empire::SPECIES_GROUPS == species);
            assert_eq!(of.count(), 2, "species {species}");
        }
        let drawn = |seed| {
            let me = (choice, "Testers", Default::default());
            let (_, _, r) = menu_game(None, seed, &races, me, None, &choices).unwrap();
            r.start.empires.iter().map(|e| e.race).collect::<Vec<_>>()
        };
        let own: Vec<_> = record.start.empires.iter().map(|e| e.race).collect();
        assert_eq!(drawn(9), own);
        assert_ne!(drawn(10), own);
        // The computer empires have names of their races.
        for e in &state.empires[2..] {
            println!("{} (race {})", e.name, e.race);
            assert!(
                !e.name.is_empty() && !e.name.starts_with("Empire"),
                "{}",
                e.name
            );
        }
        let homeless: Vec<_> = state.empires[1..]
            .iter()
            .filter(|e| e.home.is_none())
            .map(|e| e.name.clone())
            .collect();
        assert!(homeless.is_empty(), "{homeless:?} have no homeworld");
        let me = me.unwrap();
        let mine = &state.empires[me.0 as usize];
        assert_eq!((mine.name.as_str(), mine.race), ("Testers", choice));
        let s = &record.start.settings;
        assert_eq!((s.galaxy.as_str(), s.lanes.as_deref()), ("D", Some("N")));
        assert_eq!((s.difficulty, s.events), (3, 2));
        assert_eq!(s.victories, [true, true, false]);
        // The game is the one its record rebuilds.
        let again = start_state_from(&record.start, None, None).unwrap();
        assert_eq!(again.state_hash(), state.state_hash());
        for _ in 0..2 {
            state.advance(&[]);
        }
    }
}
