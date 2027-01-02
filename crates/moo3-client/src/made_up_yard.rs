//! A made-up game for tests of SHIP DESIGN: its player knows a few ship parts
//! that are nobody's but these tests', so they run without the original's
//! files. Part of both the library's tests and the program's.
#![allow(dead_code, clippy::unwrap_used)]

use std::sync::Arc;

use moo3_core::{EmpireId, Fixed};
use moo3_data::rules::tech::{ApplicationClass, TechApplication};
use moo3_data::ShipDesign;
use moo3_sim::designer::{add_by_hand, Catalog, Draft, HandPart};
use moo3_sim::{Edition, GameState};

pub const ME: EmpireId = EmpireId(1);

/// The parts' ids, classes and values.
const PARTS: [(&str, &str, &str); 18] = [
    ("HullA", "ShipHull", "ShpCpcty = 100, SystCost = 10"),
    ("HullB", "ShipHull", "ShpCpcty = 200, SystCost = 20"),
    (
        "Systship",
        "ShHulOpt",
        "ShpCpcty = 1, ShipWarp = 0, SystCost = 1",
    ),
    ("ArmA", "ArmorCls", "ArmorVal = 100, SystCost = 10"),
    ("ThkNone", "ArmorThk", "ArmorVal = 0, SystCost = 0"),
    ("ThkThin", "ArmorThk", "ArmorVal = 0.5, SystCost = 0.5"),
    ("ThkFull", "ArmorThk", "ArmorVal = 1, SystCost = 1"),
    (
        "EngFast",
        "ShEngine",
        "MaxSpeed = 200, UniSpace = 0.25, SystCost = 10",
    ),
    (
        "EngSlow",
        "ShEngine",
        "MaxSpeed = 100, UniSpace = 0.125, SystCost = 5",
    ),
    (
        "ShldA",
        "ShldTech",
        "ShdStr = 10, UniSpace = 0.5, SystCost = 1",
    ),
    (
        "ShldB",
        "ShldTech",
        "ShdStr = 20, UniSpace = 0.5, SystCost = 2",
    ),
    (
        "GenA",
        "ShdGenSz",
        "ShdStr = 1, UniSpace = 0.25, SystCost = 1",
    ),
    ("Bridge", "ShReqSys", "UniSpace = 5, SystCost = 1"),
    ("GunA", "ShWepSys", "InfoWeap = 0"),
    ("GunB", "ShWepSys", "InfoWeap = 0"),
    ("Mount", "WpnMntOp", "UniSpace = 1"),
    ("Chass", "MslChass", "FireDlay = 0.5, SystCost = 1"),
    ("Head", "Warheads", "InfoMisl = 0"),
];
/// And two options for the missiles' chassis.
const OPTIONS: [&str; 2] = ["OptA", "OptB"];

/// A game of `edition` whose player has `designs`, and knows every part but
/// `unknown`.
pub fn yard(edition: Edition, unknown: &[&str], designs: &[ShipDesign]) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
    let mut g = rules.game_rules().unwrap();
    let options = OPTIONS.map(|id| (id, "MslChOpt", "SystCost = 1"));
    for (id, class, values) in PARTS.into_iter().chain(options) {
        g.tech.applications.push(TechApplication {
            name: id.into(),
            string_key: format!("TA{id}"),
            description_key: format!("TB{id}"),
            type_id: id.into(),
            class: class.into(),
            sort_tags: Vec::new(),
            requires: Vec::new(),
            global_modifiers: Vec::new(),
            values: moo3_data::modifier::parse_list(values).unwrap(),
            icon: String::new(),
        });
    }
    for (class, pick_limit) in [("ShEngine", 0), ("ShldTech", 1), ("ShWepSys", 2)] {
        g.tech.classes.retain(|c| c.type_id != class);
        g.tech.classes.push(ApplicationClass {
            type_id: class.into(),
            pick_limit,
        });
    }
    let config = moo3_sim::GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(moo3_sim::RaceRules::new(&g, 1)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&g, &Default::default()))),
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
    let mut state = GameState::with_empires(5, &config, &[setup]);
    let ids: Vec<String> = {
        let research = &state.races.as_ref().unwrap().research;
        research.applications.iter().map(|a| a.id.clone()).collect()
    };
    let e = state.empires.iter_mut().find(|e| e.id == ME).unwrap();
    for (app, id) in e.tech.apps.iter_mut().zip(ids) {
        let known = !unknown.contains(&id.as_str());
        app.project = known.then(|| {
            let mut p = app.project.unwrap_or_default();
            p.state = moo3_sim::projects::state::COMPLETE;
            p
        });
    }
    e.designs = designs
        .iter()
        .map(|d| moo3_sim::fleet::Design::from_data(d, &[]))
        .collect();
    state
}

/// What the player of `state` can design with.
pub fn catalog(state: &GameState) -> Catalog {
    let rules = state.fleet_rules.as_ref().unwrap().design.clone().unwrap();
    let research = &state.races.as_ref().unwrap().research;
    let e = state.empire(ME).unwrap();
    Catalog::of_empire(&rules.tech, &rules.combat, research, &e.tech)
}

/// A design called `name` of the first hull and the fast engine, with armor
/// of `thickness` and `parts`.
pub fn design(name: &str, thickness: usize, parts: &[HandPart]) -> ShipDesign {
    let all = catalog(&yard(Edition::Original, &[], &[]));
    let mut d = Draft::new(&all, 1, 0);
    d.set_style(&all, 0);
    d.set_hull(&all, 0);
    let engine = HandPart::Engine {
        engine: 0,
        speed: Fixed::from_int(200),
    };
    let armor = HandPart::Defense {
        armor: 0,
        thickness,
        shield: None,
    };
    for part in [engine, armor].iter().chain(parts) {
        assert!(add_by_hand(&mut d, &all, part), "{part:?}");
    }
    d.design.name = name.into();
    d.design
}

/// `count` of the first gun.
pub fn guns(count: u32) -> HandPart {
    HandPart::Weapon {
        weapon: 0,
        mount: 0,
        mods: Vec::new(),
        count,
    }
}
