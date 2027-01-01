//! The classes the planet screen shows on one of the original's saves just
//! loaded, turn 217 of the long KLACKON game, against those the original
//! shows on it (docs/plans/planet-classifications.md). The save is not in the
//! repository:
//!
//! `MOO3_INSTALL_DIR=... MOO3_KL217_SAVE=T217.gam cargo test --release -p
//! moo3-sim --test planet_class_save -- --nocapture`

#![allow(clippy::unwrap_used)]

use moo3_sim::classes::{
    FRONTIER, GREEN_RING, HIGH_BIODIVERSITY, LOW_BIODIVERSITY, MINERAL_RICH, SECONDARY, SMALL,
    STARVING, YELLOW_RING,
};
use moo3_sim::{FleetRules, GalaxyConfig, GameState, RaceRules};
use std::sync::Arc;

/// Star, place in its system from 1, and what the original shows.
const SHOWN: [(&str, usize, [u8; 2]); 14] = [
    ("Achird", 1, [FRONTIER, MINERAL_RICH]),
    ("Achird", 2, [FRONTIER, LOW_BIODIVERSITY]),
    ("Achird", 3, [STARVING, FRONTIER]),
    ("Achird", 4, [STARVING, SECONDARY]),
    ("Achird", 5, [FRONTIER, LOW_BIODIVERSITY]),
    ("Achird", 6, [STARVING, SECONDARY]),
    ("Bleoberis", 1, [FRONTIER, SMALL]),
    ("Bleoberis", 2, [SECONDARY, HIGH_BIODIVERSITY]),
    ("Bleoberis", 3, [FRONTIER, GREEN_RING]),
    ("Drakka", 3, [FRONTIER, LOW_BIODIVERSITY]),
    ("Drakka", 4, [FRONTIER, YELLOW_RING]),
    ("Drakka", 5, [FRONTIER, HIGH_BIODIVERSITY]),
    ("Enzu", 1, [SECONDARY, HIGH_BIODIVERSITY]),
    ("Enzu", 2, [FRONTIER, MINERAL_RICH]),
];

#[test]
fn a_loaded_save_shows_the_originals_classes() {
    let (Some(Ok(install)), Ok(path)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("MOO3_KL217_SAVE"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and MOO3_KL217_SAVE");
        return;
    };
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        races: Some(RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(FleetRules::new(&rules, &designs))),
        ..GalaxyConfig::default()
    };
    let state = GameState::from_original(&std::fs::read(&path).unwrap(), &path, &config).unwrap();
    let mut wrong = Vec::new();
    for (name, place, shown) in SHOWN {
        let star = state.galaxy.names.iter().position(|s| s == name);
        let star = star.unwrap();
        let system = state.galaxy.systems[star].as_ref().unwrap();
        let p = &system.planets[place - 1];
        let e = state.empire(p.owner.unwrap()).unwrap();
        let id = moo3_core::StarId(star as u32);
        let ours = state.planet_class(star, p.orbit).unwrap();
        println!(
            "{name} {place}: orbit {} worth in the save {:?} worked out anew {} border {} capital's system {} kept classes {:?} ours {ours:?} original {shown:?}",
            p.orbit,
            p.standing.worth,
            moo3_sim::planet_value::planet_value(&state, star, p).total(),
            moo3_sim::capital::border(&state, id, e.id),
            e.home == Some(id),
            p.standing.classes,
        );
        if ours != shown {
            wrong.push((name, place));
        }
    }
    assert!(wrong.is_empty(), "not as the original shows: {wrong:?}");
}
