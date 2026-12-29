//! What a new game tells the player on turn 1 (rows 8.8 and 8.12,
//! `docs/plans/turn-1-sitrep.md`). Needs the original's rules
//! (`MOO3_INSTALL_DIR`); without them it does nothing.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use moo3_core::EmpireId;
use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, PastRules};

/// Small clusters with three computer players, as START NEW GAME sets them up.
fn config(install: &moo3_data::install::Install) -> GalaxyConfig {
    let rules = install.rules().unwrap();
    let rows = moo3_data::rules::galaxy::load(&rules).unwrap();
    let row = |menu, key: &str| {
        let row = rows.iter().find(|g| g.menu == menu && g.key == key);
        row.unwrap()
    };
    let game = rules.game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let specials = moo3_data::rules::specials::load(&rules).unwrap();
    let shape = row(GalaxyMenu::Shape, "D");
    let base = GalaxyConfig::from_original(shape, Some(&specials.for_setting(0))).unwrap();
    GalaxyConfig {
        systems: Some(Arc::new(moo3_data::rules::starsheet::load(&rules).unwrap())),
        start: moo3_data::rules::start::load(&rules).unwrap(),
        races: Some(moo3_sim::RaceRules::with_names(
            &game,
            0,
            &install.leader_names().unwrap(),
        )),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&game, &designs))),
        planet_specials: Some(moo3_sim::specials::SpecialRules::new(&game, 0)),
        event_frequency: 1,
        victories: [true; 3],
        ..base.with_lanes(row(GalaxyMenu::StarLanes, "H"))
    }
}

/// Of 118 first saves of the original with this set-up, 61 tell something:
/// contact, a leader, a found technology (by the event's own line alone) or a
/// second colony in the home system, which has no output yet.
#[test]
fn turn_one_tells_what_the_original_does() {
    let Some(install) = moo3_data::install::Install::from_env() else {
        eprintln!("skipped: MOO3_INSTALL_DIR is not set");
        return;
    };
    let config = config(&install.unwrap());
    let empires: Vec<_> = (0..4u8)
        .map(|i| EmpireSetup {
            name: String::new(),
            controller: match i {
                0 => Controller::Human,
                _ => Controller::Ai,
            },
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let games = 60u64;
    let mut quiet = 0;
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    for n in 1..=games {
        let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let state = GameState::with_empires(seed, &config, &empires);
        quiet += u32::from(!state.reports.iter().any(|r| r.empire == EmpireId(1)));
        for r in &state.reports {
            *kinds.entry(r.kind.clone()).or_default() += 1;
        }
        let new: Vec<_> = state
            .reports
            .iter()
            .filter(|r| r.kind == "NewColony")
            .collect();
        for r in &new {
            let Some(moo3_sim::reports::Value::Planet { star, orbit }) = &r.value1 else {
                panic!("{r:?}");
            };
            let e = state.empire(r.empire).unwrap();
            assert_eq!(e.home, Some(*star));
            let system = state.galaxy.systems[star.0 as usize].as_ref().unwrap();
            let p = system.planets.iter().find(|p| p.orbit == *orbit).unwrap();
            assert_eq!(p.owner, Some(r.empire));
            assert_eq!(p.economy.gross_product, 0);
            assert_eq!(p.standing.since, 1);
            // The empire's planet share, which its economy minister may have
            // moved since; a planet nobody owns has 1%.
            assert!(p.tax_rate.to_f64() > 0.1, "{:?}", p.tax_rate);
        }
        // Until network protocol 95 it was the finder's already, untold.
        if !new.is_empty() {
            let past = PastRules {
                splinters_join_at_once: true,
                ..PastRules::default()
            };
            let state = GameState::with_empires_by(seed, &config, &empires, past);
            assert!(state.reports.iter().all(|r| r.kind != "NewColony"));
        }
    }
    println!("{quiet} of {games} quiet, {kinds:?}");
    assert!((10..50).contains(&quiet), "{quiet} of {games} quiet");
    for kind in ["FirstContact", "NewColony", "SpecialResearch"] {
        assert!(kinds.contains_key(kind), "no {kind}: {kinds:?}");
    }
    assert!(!kinds.contains_key("TechProjectComplete"), "{kinds:?}");
}
