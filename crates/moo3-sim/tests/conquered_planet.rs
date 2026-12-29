//! A planet conquered in the turn that wrote one of the original's saves
//! (docs/plans/conquered-planet-import.md): Pinell IV, KLACKON, turn 203.
//! Prints what the port makes of it:
//!
//! `MOO3_INSTALL_DIR=... CONQUERED_SAVE=qaB_conquered_orig_t203.gam cargo test
//! --release -p moo3-sim --test conquered_planet -- --ignored --nocapture`
//!
//! `pinell_iv_falls_again` plays that turn from the save before it
//! (`LANDING_SAVE=qaB_landing_orig_t202.gam`, with `CONQUERED_SAVE`), by the
//! rules of today and of network protocol 88, over other dice.

#![allow(clippy::unwrap_used)]

use moo3_core::Fixed;
use moo3_sim::system::Planet;
use moo3_sim::GameState;
use std::sync::Arc;

/// Pinell IV's star and place there.
const AT: (usize, usize) = (1, 3);

fn planet(s: &GameState) -> &Planet {
    &s.galaxy.systems[AT.0].as_ref().unwrap().planets[AT.1]
}

fn config(install: &moo3_data::install::Install) -> moo3_sim::GalaxyConfig {
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    }
}

/// Sets what each empire takes that turn against the original's next save.
/// The troops are put down on the planet, with no space battle or bombardment
/// before them.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR, LANDING_SAVE and CONQUERED_SAVE"]
fn pinell_iv_falls_again() {
    use moo3_sim::ground::{unit, GroundForce, Siege, Trooper, UnitRows, CONQUERED};
    let (Some(Ok(install)), Ok(before), Ok(after)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("LANDING_SAVE"),
        std::env::var("CONQUERED_SAVE"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR, LANDING_SAVE and CONQUERED_SAVE");
        return;
    };
    let config = config(&install);
    let load = |p: &str| GameState::from_original(&std::fs::read(p).unwrap(), p, &config).unwrap();
    let (mut start, fell) = (load(&before), load(&after));
    let (loser, winner) = (planet(&start).owner.unwrap(), planet(&fell).owner.unwrap());
    let orbit = planet(&start).orbit;
    let star = moo3_core::StarId(AT.0 as u32);
    println!("loser {loser:?} winner {winner:?}");
    let show = |what: &str, s: &GameState| {
        let e = |id: moo3_core::EmpireId| {
            let e = s.empires.iter().find(|e| e.id == id).unwrap();
            let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
            let own = planets.filter(|p| p.owner == Some(id));
            let product: i64 = own.map(|p| p.economy.gross_product).sum();
            (e.ledger.taxes, product, e.research, e.capital)
        };
        let p = planet(s);
        println!(
            "{what:<10} loser {:?} winner {:?} planet product {} state {} owner {:?}",
            e(loser),
            e(winner),
            p.economy.gross_product,
            p.worst_unrest(),
            p.owner
        );
    };
    show("t202", &start);
    show("original", &fell);
    let elite = Trooper {
        rows: UnitRows {
            kind: unit::BATTLEOID,
            level: 5,
            ..Default::default()
        },
        ..Default::default()
    };
    start.skip.space_battles = true;
    let p = &mut start.galaxy.systems[AT.0].as_mut().unwrap().planets[AT.1];
    p.troops.push(GroundForce {
        empire: winner,
        units: vec![elite; 150],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    });
    let mut quiet = start.clone();
    quiet.skip.ground_battles = true;
    start.ground.sieges.push(Siege {
        star,
        orbit,
        turns: 0,
    });
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    let past = builds.find(|p| p.conquests_in_battle).unwrap();
    for seed in 0..4 {
        for (what, from, rules) in [
            ("no battle", &quiet, Default::default()),
            ("today", &start, Default::default()),
            ("as in 88", &start, past),
        ] {
            let mut s = from.clone();
            s.seed = s.seed.wrapping_add(seed * 7919);
            let r = s.advance_by(&[], rules);
            assert!(r
                .ground
                .iter()
                .all(|g| g.star != star || g.result == CONQUERED));
            show(what, &s);
        }
    }
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and CONQUERED_SAVE"]
fn a_planet_just_conquered() {
    let (Some(Ok(install)), Ok(path)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("CONQUERED_SAVE"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and CONQUERED_SAVE");
        return;
    };
    let config = config(&install);
    let data = std::fs::read(&path).unwrap();
    let load = |d: &[u8]| GameState::from_original(d, &path, &config).unwrap();
    let state = load(&data);
    let tax = |s: &GameState| moo3_sim::homeworld::tax_income(s, AT.0, planet(s));
    let p = planet(&state);
    let (spent, points) = moo3_sim::spending::planet_spending(&state, p);
    println!(
        "worst {} kept {:?} class now {:?} tax {} spent {spent:?} points {points}",
        p.worst_unrest(),
        p.standing,
        state.planet_class(AT.0, p.orbit),
        tax(&state),
    );
    // As the original's planet screen shows them.
    assert_eq!(p.worst_unrest(), 5);
    assert_eq!(state.planet_class(AT.0, p.orbit), Some([24, 2]));
    assert_eq!(tax(&state), 56);
    for (i, r) in p.body.regions.iter().enumerate() {
        println!(
            "region {i} people {:?} {:?} areas {:?} eco {} terrain {} infrastructure {:?}",
            r.population, r.people, r.areas, r.ecosystem, r.terrain, r.infrastructure
        );
    }
    println!(
        "rate {:?} product {} trade {} balance {} income {} granted {} shares {:?}",
        p.tax_rate,
        p.economy.gross_product,
        p.economy.trade,
        p.budget.balance,
        p.budget.income,
        p.budget.granted,
        p.budget.shares
    );
    // The collection multipliers, in millionths: its own and the system's.
    let mut s = state.clone();
    let me = p.owner.unwrap();
    let e = s.empires.iter_mut().find(|e| e.id == me).unwrap();
    println!("rates {:?}", e.taxes);
    e.taxes.system = Fixed::ZERO;
    println!("tax without the system's {}", tax(&s));
    let q = &mut s.galaxy.systems[AT.0].as_mut().unwrap().planets[AT.1];
    (q.economy.gross_product, q.tax_rate) = (1_000_000, Fixed::ONE);
    q.standing.just_fallen = false;
    println!("own collection {}", tax(&s));
    let e = s.empires.iter_mut().find(|e| e.id == me).unwrap();
    e.taxes.system = Fixed::ONE;
    println!("own and the system's {}", tax(&s));

    for r in &state.races.as_ref().unwrap().races {
        println!("race {r:?}");
    }
    for h in &state.races.as_ref().unwrap().habitability {
        println!("likes {h:?}");
    }

    // The area its governor asks for, over other dice: the save's seeds are
    // the last three of its game manager's numbers.
    let save = moo3_data::gam::Save::parse(&path, &data).unwrap();
    let n = save.small_sections(&path).unwrap().game.numbers;
    let seeds: Vec<u8> = n[3..6].iter().flat_map(|v| v.to_be_bytes()).collect();
    let at = data.windows(12).position(|w| w == seeds).unwrap();
    println!("save's dice: {}", queued(p));
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    for k in 0..30u32 {
        let mut other = data.clone();
        other[at..at + 4].copy_from_slice(&k.wrapping_mul(2_654_435_761).to_le_bytes());
        *seen.entry(queued(planet(&load(&other)))).or_default() += 1;
    }
    println!("{seen:#?}");
}

fn queued(p: &Planet) -> String {
    let items = p.improvement_queue.iter().map(|i| {
        format!(
            "area/building {:?}/{:?} region {:?} turns {}",
            i.design, i.building, i.region, i.turns
        )
    });
    items.collect::<Vec<_>>().join("; ")
}
