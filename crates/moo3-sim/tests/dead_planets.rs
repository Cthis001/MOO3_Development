//! Measuring tool for what a planet keeps when its people die out
//! (docs/plans/dead-planets.md): one turn played from each save, set against
//! the original's next save. It asserts nothing, so it is ignored by default:
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... DEAD_SEEDS=5 cargo test -p moo3-sim \
//!     --release --test dead_planets -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use moo3_core::Fixed;
use moo3_sim::economy::AreaKind;
use moo3_sim::system::Planet;
use moo3_sim::GameState;

/// Every save under the folder, by the folder it lies in, so that only turns
/// of one run are set against each other.
fn saves() -> Vec<PathBuf> {
    let Ok(dir) = std::env::var("MOO3_INSTALL_DIR") else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return Vec::new();
    };
    let mut dirs = match std::env::var("MOO3_COMPARE_DIR") {
        Ok(other) => vec![PathBuf::from(other)],
        Err(_) => vec![Path::new(&dir).join("SaveGameFiles")],
    };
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

fn people(p: &Planet) -> Fixed {
    let regions = p.body.regions.iter();
    regions.fold(Fixed::ZERO, |a, r| a + r.population)
}

/// Areas but spaceports, the buildings in them, and the planet's buildings.
fn stands(p: &Planet) -> [usize; 3] {
    let mut out = [0, 0, p.buildings.len()];
    for r in &p.body.regions {
        for (area, buildings) in r.areas.0.iter().zip(&r.area_buildings) {
            if area.is_some_and(|a| a != AreaKind::Spaceport) {
                out[0] += 1;
                out[1] += buildings.len();
            }
        }
    }
    out
}

/// Every planet struck in the turn, in the port or in the original: its
/// people (thousandths), and what stands on it, before and after.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn struck_planets() {
    let paths = saves();
    if paths.is_empty() {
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
    let load = |p: &PathBuf| {
        let data = std::fs::read(p).unwrap();
        GameState::from_original(&data, &p.display().to_string(), &config).unwrap()
    };
    let seeds = std::env::var("DEAD_SEEDS").ok();
    let seeds: u64 = seeds.and_then(|n| n.parse().ok()).unwrap_or(5);
    let milli = |p: &Planet| (people(p) * Fixed::from_int(1000)).round();
    for pair in paths.windows(2) {
        if pair[0].parent() != pair[1].parent() {
            continue;
        }
        let (a, b) = (load(&pair[0]), load(&pair[1]));
        if b.turn != a.turn + 1 || a.galaxy.names != b.galaxy.names {
            continue;
        }
        println!("{} T{}", pair[0].display(), a.turn + 1);
        for seed in 0..seeds {
            let mut port = a.clone();
            if seed > 0 {
                port.seed = seed;
            }
            port.advance(&[]);
            for (s, system) in a.galaxy.systems.iter().enumerate() {
                for (i, was) in system.iter().flat_map(|s| s.planets.iter().enumerate()) {
                    let at =
                        |g: &GameState| g.galaxy.systems[s].as_ref().unwrap().planets[i].clone();
                    let (p, q) = (at(&port), at(&b));
                    let struck = |p: &Planet| p.standing.struck >= 4 && p.standing.struck < 200;
                    if was.owner.is_none() || !(struck(&p) || struck(&q)) {
                        continue;
                    }
                    let line = |p: &Planet| {
                        format!(
                            "{:?} struck {} people {} stands {:?}",
                            p.owner.map(|o| o.0),
                            p.standing.struck,
                            milli(p),
                            stands(p)
                        )
                    };
                    println!(
                        "  seed {seed} star {s} planet {i} regions {}\n    was  {}\n    port {}\n    save {}",
                        was.body.regions.len(), line(was), line(&p), line(&q)
                    );
                }
            }
        }
    }
}
