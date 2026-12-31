//! What the probes that set the port against the original's saves share:
//! finding the saves, playing one turn from each, and counting what comes
//! out as the original's next save has it. `autosave_compare`,
//! `battle_compare` and `landing_compare` print the counts and the misses;
//! `parity_floors` fails when a count drops.

#![allow(dead_code, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use moo3_data::gam::players::Player;
use moo3_data::gam::Save;
use moo3_sim::{GalaxyConfig, GameState};

pub mod battles;
pub mod figures;
pub mod landings;

/// Every `.gam` under the folders, in name order.
pub fn saves_under(mut dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gam")) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// Every save under the install's `SaveGameFiles`, or under the folders of
/// `MOO3_COMPARE_DIR` (split by `;`) when that is set: saves kept outside
/// the install, such as a long game's, which the install's own tests would
/// also read. Says so when there are none.
pub fn saves() -> Vec<PathBuf> {
    let found = std::env::var("MOO3_INSTALL_DIR").map_or_else(
        |_| Vec::new(),
        |dir| {
            saves_under(match std::env::var("MOO3_COMPARE_DIR") {
                Ok(other) => other.split(';').map(PathBuf::from).collect(),
                Err(_) => vec![Path::new(&dir).join("SaveGameFiles")],
            })
        },
    );
    if found.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
    }
    found
}

/// The install's rules and ship designs, to load its saves with.
pub fn config() -> GalaxyConfig {
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    }
}

pub fn load(path: &Path, config: &GalaxyConfig) -> GameState {
    let data = std::fs::read(path).unwrap();
    GameState::from_original(&data, &path.display().to_string(), config).unwrap()
}

/// The same for a game the original played under auto-run. Handing the empire to
/// the computer after [`load`] is too late: the person's turn has opened, and on
/// turn 1 the computer then scraps half of its first ships.
pub fn load_auto_run(path: &Path, config: &GalaxyConfig) -> GameState {
    let data = std::fs::read(path).unwrap();
    GameState::from_original_auto_run(&data, &path.display().to_string(), config).unwrap()
}

/// [`load_auto_run`] with other dice, or as a person's game who gives no orders
/// (`idle`). The dice are changed in the save itself: viceroys fill their build
/// queues with them while it loads. `die` 0 is the save as it is.
pub fn load_with_dice(path: &Path, config: &GalaxyConfig, die: u64, idle: bool) -> GameState {
    let mut data = std::fs::read(path).unwrap();
    if die > 0 {
        // The generator's three states stand 21 bytes after this mark, big-endian.
        let at = data.windows(8).position(|w| w == b"VSRGMMAG").unwrap() + 29;
        let mut x = die.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc;
        for state in data[at..at + 12].chunks_exact_mut(4) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let v = 1 + u32::try_from((x >> 20) % 29_999).unwrap();
            state.copy_from_slice(&v.to_be_bytes());
        }
    }
    let file = path.display().to_string();
    if idle {
        GameState::from_original(&data, &file, config).unwrap()
    } else {
        GameState::from_original_auto_run(&data, &file, config).unwrap()
    }
}

/// Two saves of one game a turn apart: the one to play from and the one
/// the original made of it.
pub struct Turn {
    pub file: String,
    pub next_file: String,
    pub a: GameState,
    pub b: GameState,
    /// The empires of the second save as they stand in the file.
    pub next_players: Vec<Player>,
}

impl Turn {
    /// The pair loaded, if it is one: the same folder and map, and every
    /// empire one more turn into its government.
    pub fn load(pair: &[PathBuf], config: &GalaxyConfig) -> Option<Turn> {
        let (first, next) = (&pair[0], &pair[1]);
        if first.parent() != next.parent() {
            return None;
        }
        let (a, b) = (load(first, config), load(next, config));
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if a.galaxy.stars != b.galaxy.stars || !later {
            return None;
        }
        let next_file = next.display().to_string();
        let data = std::fs::read(next).unwrap();
        let next_players = Save::parse(&next_file, &data)
            .unwrap()
            .players(&next_file)
            .unwrap();
        Some(Turn {
            file: first.display().to_string(),
            next_file,
            a,
            b,
            next_players,
        })
    }

    /// The original's number of the turn played from.
    pub fn number(&self) -> u32 {
        self.a.turn + 1
    }
}

/// `f` of every pair of saves a turn apart, in the saves' order, worked out
/// on half the machine's threads.
pub fn each_turn<T: Send>(
    saves: &[PathBuf],
    config: &GalaxyConfig,
    f: impl Fn(&Turn) -> T + Sync,
) -> Vec<T> {
    let pairs: Vec<&[PathBuf]> = saves.windows(2).collect();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(BTreeMap::new());
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(pairs.len()) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(pair) = pairs.get(i) else { break };
                if let Some(turn) = Turn::load(pair, config) {
                    let out = f(&turn);
                    done.lock().unwrap().insert(i, out);
                }
            });
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

/// Per figure: how many match the original's, and how many were compared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts(pub BTreeMap<String, (u32, u32)>);

impl Counts {
    pub fn count(&mut self, name: &str, same: bool) {
        self.add(name, u32::from(same), 1);
    }

    pub fn add(&mut self, name: &str, same: u32, of: u32) {
        let t = self.0.entry(name.to_owned()).or_default();
        t.0 += same;
        t.1 += of;
    }

    pub fn join(&mut self, other: &Counts) {
        for (name, &(same, of)) in &other.0 {
            self.add(name, same, of);
        }
    }

    pub fn get(&self, name: &str) -> (u32, u32) {
        self.0.get(name).copied().unwrap_or_default()
    }
}
