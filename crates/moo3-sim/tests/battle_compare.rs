//! Battle probe: how close the port's space battles come to the
//! original's (plan row 5.11).
//!
//! For every two saves of one game a turn apart (as `autosave_compare`
//! pairs them), the first is loaded, played one turn with no orders, and
//! at every star where a battle may have happened the survivors are set
//! against the next save: each empire's ships there by design, and each
//! planet's bases (`PlnShd01`, `MisBase1`, `BeamBase`, `SpaceBas`). A star
//! counts as a battle star when the port fought there, when two hostile
//! empires stood there in either save, or when a planet there lost a base
//! in the original; only the stars where something changed in either game
//! are printed and counted.
//!
//! It asserts nothing. Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=$HOME/MOO3_RE/longrun \
//!   cargo test -p moo3-sim --release --test battle_compare -- --ignored --nocapture
//! ```
//!
//! `MOO3_BATTLE_TURNS=46,47` keeps only pairs starting at those turns
//! (the original's numbering).

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use moo3_core::StarId;
use moo3_sim::modifiers::Tag;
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

const BASES: [&str; 4] = ["PlnShd01", "MisBase1", "BeamBase", "SpaceBas"];

/// Empire name -> design name -> ships at the star (not on a lane).
type Ships = BTreeMap<String, BTreeMap<String, u32>>;
/// Orbit -> (owner name, bases).
type Bases = BTreeMap<u8, (String, Vec<&'static str>)>;

fn ships_at(state: &GameState, star: StarId) -> Ships {
    let mut out = Ships::new();
    let f = &state.fleets;
    for s in f.ships.iter().filter(|s| !s.gone && s.star == star) {
        let moving = s
            .task_force
            .and_then(|t| f.task_forces.get(t.0 as usize))
            .is_some_and(|t| t.travel.is_some());
        if moving {
            continue;
        }
        let empire = state
            .empire(s.owner)
            .map_or_else(|| format!("#{}", s.owner.0), |e| e.name.clone());
        let design = state
            .design(s.owner, s.design)
            .map_or_else(|| format!("design {}", s.design), |d| d.name.clone());
        *out.entry(empire).or_default().entry(design).or_default() += 1;
    }
    out
}

fn bases_at(state: &GameState, star: StarId) -> Bases {
    let mut out = Bases::new();
    let Some(Some(system)) = state.galaxy.systems.get(star.0 as usize) else {
        return out;
    };
    for p in &system.planets {
        let Some(owner) = p.owner else { continue };
        let name = state
            .empire(owner)
            .map_or_else(|| format!("#{}", owner.0), |e| e.name.clone());
        let have: Vec<&'static str> = BASES
            .into_iter()
            .filter(|b| p.buildings.iter().any(|t| *t == Tag::new(b)))
            .collect();
        out.insert(p.orbit, (name, have));
    }
    out
}

fn show_ships(s: &Ships) -> String {
    let parts: Vec<String> = s
        .iter()
        .map(|(e, d)| {
            let ds: Vec<String> = d.iter().map(|(n, c)| format!("{n} x{c}")).collect();
            format!("{e}: {}", ds.join(", "))
        })
        .collect();
    parts.join("; ")
}

fn show_bases(b: &Bases) -> String {
    let parts: Vec<String> = b
        .iter()
        .filter(|(_, (_, v))| !v.is_empty())
        .map(|(o, (e, v))| format!("orbit {o} {e} [{}]", v.join(" ")))
        .collect();
    parts.join("; ")
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn battles_against_the_next_save() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let only: Option<Vec<u32>> = std::env::var("MOO3_BATTLE_TURNS")
        .ok()
        .map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect());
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
    let (mut stars, mut ships_ok, mut bases_ok, mut kept_ok) = (0u32, 0u32, 0u32, 0u32);
    for pair in loaded.windows(2) {
        let (dir, file, a) = &pair[0];
        let (next_dir, next_file, b) = &pair[1];
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if dir != next_dir || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        let turn = a.turn + 1;
        if only.as_ref().is_some_and(|o| !o.contains(&turn)) {
            continue;
        }
        let mut played = a.clone();
        let report = played.advance(&[]);
        let mut at: BTreeSet<StarId> = report.battles.iter().map(|r| r.star).collect();
        at.extend(moo3_sim::battle::find_battles(a).iter().map(|c| c.star));
        at.extend(moo3_sim::battle::find_battles(b).iter().map(|c| c.star));
        let mut header = false;
        for star in at {
            let (sa, sp, sb) = (
                ships_at(a, star),
                ships_at(&played, star),
                ships_at(b, star),
            );
            let (ba, bp, bb) = (
                bases_at(a, star),
                bases_at(&played, star),
                bases_at(b, star),
            );
            let fought = report.battles.iter().filter(|r| r.star == star).count();
            if sa == sp && sa == sb && ba == bp && ba == bb && fought == 0 {
                continue;
            }
            if !header {
                println!("{file} -> {next_file} (turn {turn})");
                header = true;
            }
            stars += 1;
            ships_ok += u32::from(sp == sb);
            bases_ok += u32::from(bp == bb);
            // Only the empires that were there before: what survived.
            let kept = |s: &Ships| -> Ships {
                s.iter()
                    .filter(|(e, _)| sa.contains_key(*e))
                    .map(|(e, d)| {
                        let d = d
                            .iter()
                            .filter(|(n, _)| sa[e].contains_key(*n))
                            .map(|(n, c)| (n.clone(), (*c).min(sa[e][n])))
                            .collect();
                        (e.clone(), d)
                    })
                    .collect()
            };
            let same = kept(&sp) == kept(&sb);
            kept_ok += u32::from(same);
            let mark = match (same, bp == bb) {
                (true, true) => "",
                (false, true) => " SURVIVORS DIFFER",
                (true, false) => " BASES DIFFER",
                (false, false) => " SURVIVORS AND BASES DIFFER",
            };
            println!("  star {}: port battles {fought}{mark}", star.0);
            println!("    before ships: {}", show_ships(&sa));
            println!("    port   ships: {}", show_ships(&sp));
            println!("    save   ships: {}", show_ships(&sb));
            println!("    before bases: {}", show_bases(&ba));
            println!("    port   bases: {}", show_bases(&bp));
            println!("    save   bases: {}", show_bases(&bb));
            for r in report.battles.iter().filter(|r| r.star == star) {
                println!(
                    "    port battle {:?}: ships {:?} planets {:?} hull {:?} lost {:?} retreated {:?} winner {:?}",
                    r.empires, r.ships, r.planets, r.hull, r.lost, r.retreated, r.winner
                );
            }
        }
    }
    println!(
        "battle stars {stars}: ships match {ships_ok}, survivors match {kept_ok}, bases match {bases_ok}"
    );
}
