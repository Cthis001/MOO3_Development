//! Landing probe: whether another empire's ships keep a colony task
//! force from landing as they do in the original (plan row 5.11).
//!
//! For every two saves of one game a turn apart (as `autosave_compare`
//! pairs them), each colony task force that has reached the free planet
//! it was sent to settle is listed when another empire's task force or
//! system ships are at that star, with their treaty, the guards at the
//! star before, after the port's turn and in the next save, and whether
//! the planet was settled in the port and in the original. The last line
//! counts every such landing and how many agree.
//!
//! It asserts nothing. Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR="$HOME/MOO3_RE/longrun;$HOME/MOO3_RE/savegames_backup" \
//!   cargo test -p moo3-sim --release --test landing_compare -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use moo3_core::{EmpireId, StarId};
use moo3_sim::GameState;

fn saves() -> Vec<PathBuf> {
    let Ok(dir) = std::env::var("MOO3_INSTALL_DIR") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dirs = match std::env::var("MOO3_COMPARE_DIR") {
        Ok(other) => other.split(';').map(PathBuf::from).collect(),
        Err(_) => vec![Path::new(&dir).join("SaveGameFiles")],
    };
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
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

fn owner_of(s: &GameState, star: StarId, orbit: u8) -> Option<EmpireId> {
    s.galaxy
        .systems
        .get(star.0 as usize)
        .and_then(|x| x.as_ref())
        .and_then(|x| x.planets.iter().find(|p| p.orbit == orbit))
        .and_then(|p| p.owner)
}

/// The empires with a task force (not on a lane) or a system ship at
/// `star`, as `colonize::kept_away` counts them.
fn guards(s: &GameState, star: StarId) -> Vec<u32> {
    let mut g: Vec<u32> = s
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.active() && t.travel.is_none() && t.star == star)
        .map(|t| t.owner.0)
        .collect();
    for sh in s.fleets.ships.iter().filter(|x| !x.gone && x.star == star) {
        let system = s
            .empire(sh.owner)
            .and_then(|e| e.designs.get(usize::from(sh.design)))
            .is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::System);
        if system {
            g.push(sh.owner.0);
        }
    }
    g.sort_unstable();
    g.dedup();
    g
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn landings_against_the_next_save() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut loaded = Vec::new();
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = GameState::from_original(&data, &file, &config).unwrap();
        loaded.push((path.parent().map(Path::to_path_buf), file, state));
    }
    let (mut all, mut agree, mut guarded, mut guarded_agree) = (0u32, 0u32, 0u32, 0u32);
    for pair in loaded.windows(2) {
        let (dir, file, a) = &pair[0];
        let (next_dir, _, b) = &pair[1];
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if dir != next_dir || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        let mut played = a.clone();
        played.advance(&[]);
        for t in &a.fleets.task_forces {
            let Some((star, orbit)) = t.colonize else {
                continue;
            };
            if !t.active() || t.travel.is_some() || t.star != star {
                continue;
            }
            if owner_of(a, star, orbit).is_some() {
                continue;
            }
            let save = owner_of(b, star, orbit) == Some(t.owner);
            let port = owner_of(&played, star, orbit) == Some(t.owner);
            all += 1;
            agree += u32::from(save == port);
            let others: Vec<String> = guards(a, star)
                .into_iter()
                .filter(|&o| o != t.owner.0)
                .map(|o| {
                    let r = a.diplomacy.relation(t.owner, EmpireId(o));
                    let treaty = r.and_then(|r| r.treaty.as_ref()).map(|m| m.kind);
                    format!("{o} (treaty {treaty:?})")
                })
                .collect();
            if others.is_empty() {
                continue;
            }
            guarded += 1;
            guarded_agree += u32::from(save == port);
            println!(
                "turn {} star {} orbit {}: empire {} with {} there; guards before {:?}, port after {:?}, save after {:?}; settled: port {port}, save {save} ({file})",
                a.turn + 1,
                star.0,
                orbit,
                t.owner.0,
                others.join(", "),
                guards(a, star),
                guards(&played, star),
                guards(b, star),
            );
        }
    }
    println!(
        "landing task forces {all}: agree {agree}; with another empire's ships there {guarded}: agree {guarded_agree}"
    );
}
