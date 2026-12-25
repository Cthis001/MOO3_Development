//! Unrest on homeworlds in a new game's first turns
//! (`docs/plans/early-unrest.md`): new games over several seeds, or one of
//! the original's early saves played on.
//!
//! A measuring tool, not a test: it asserts nothing.
//!
//! ```text
//! MOO3_INSTALL_DIR=... [MOO3_EARLY_SAVE=x.gam] [MOO3_EARLY_SEEDS=20] [MOO3_EARLY_TURNS=20] \
//!   [MOO3_EARLY_TAX=40] [MOO3_EARLY_MILITARY=300] [MOO3_EARLY_SHOW=1] cargo test -p moo3-sim --release --test early_unrest -- --ignored --nocapture
//! ```
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_sim::command::{Command, CommandBuffer, Issuer};
use moo3_sim::empire::{Controller, EmpireSetup};
use moo3_sim::{FleetRules, GalaxyConfig, GameState, RaceRules};

fn show(state: &GameState) {
    println!("turn {}", state.turn + 1);
    for e in &state.empires {
        let Some(home) = e.home else { continue };
        let Some(system) = &state.galaxy.systems[home.0 as usize] else {
            continue;
        };
        for p in system.planets.iter().filter(|p| p.owner == Some(e.id)) {
            let regions: Vec<String> = p
                .body
                .regions
                .iter()
                .filter(|r| r.population.to_f64() > 0.0)
                .map(|r| {
                    format!(
                        "{:.2}/{} inf {:.2} pop {:.1}",
                        r.unrest.to_f64(),
                        r.unrest_state,
                        r.infrastructure.to_f64(),
                        r.population.to_f64()
                    )
                })
                .collect();
            println!(
                "  {:<14} race {} {:?} gov {} star {} orbit {} food {:.1}/{:.1} minerals {:.1}/{:.1} industry {:.1} research {:.1} gdp {} shares {:?} own tax {:.3} total {:.3} {regions:?} causes {:?}",
                e.name,
                e.race,
                e.controller,
                e.government,
                home.0,
                p.orbit,
                p.economy.bio.to_f64(),
                p.economy.bio_food_needed.to_f64(),
                p.economy.minerals.to_f64(),
                (p.economy.mineral_food_needed + p.economy.industry_minerals_wanted).to_f64(),
                p.economy.industry.to_f64(),
                p.economy.research.to_f64(),
                p.economy.gross_product,
                p.budget.shares,
                p.tax_rate.to_f64(),
                (p.tax_rate + e.taxes.system + e.taxes.empire).to_f64(),
                p.unrest_causes.iter().map(|(n, v)| format!("{n} {:.1}", v.to_f64())).collect::<Vec<_>>()
            );
        }
    }
}

fn number(name: &str, or: i64) -> i64 {
    std::env::var(name).map_or(or, |v| v.parse().unwrap())
}

/// The capital's highest unrest state, its unrest and its food.
fn capital(state: &GameState, slot: usize) -> Option<(u8, f64, f64, f64)> {
    let e = &state.empires[slot];
    let system = state.galaxy.systems[e.home?.0 as usize].as_ref()?;
    let p = system
        .planets
        .iter()
        .filter(|p| p.owner == Some(e.id))
        .max_by_key(|p| p.economy.gross_product)?;
    let worst = p.body.regions.iter().map(|r| r.unrest_state).max()?;
    let unrest = moo3_sim::government::planet_unrest(&p.body.regions);
    Some((
        worst,
        unrest.to_f64(),
        p.economy.bio.to_f64(),
        p.economy.industry.to_f64(),
    ))
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn early_unrest() {
    let Some(Ok(install)) = moo3_data::install::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR");
        return;
    };
    let rules = install.rules().unwrap();
    let game = rules.game_rules().unwrap();
    let rows = moo3_data::rules::galaxy::load(&rules).unwrap();
    let wanted = std::env::var("MOO3_EARLY_GALAXY").unwrap_or("2 Arm Galaxy, Large".into());
    let shape = rows
        .iter()
        .filter(|g| g.menu == GalaxyMenu::Shape)
        .find(|g| {
            let plain = |s: &str| s.to_lowercase().replace([' ', '-'], "");
            plain(&g.name).contains(&plain(&wanted)) || g.key == wanted
        })
        .unwrap_or_else(|| {
            let names: Vec<_> = rows.iter().map(|g| (&g.key, &g.name)).collect();
            panic!("no {wanted:?} in {names:?}")
        });
    let lanes = rows.iter().find(|g| g.menu == GalaxyMenu::StarLanes);
    let specials = moo3_data::rules::specials::load(&rules)
        .ok()
        .map(|s| s.for_setting(0));
    let mut config = GalaxyConfig::from_original(shape, specials.as_ref()).unwrap();
    if let Some(l) = lanes {
        config = config.with_lanes(l);
    }
    let designs = install.ship_designs().unwrap();
    config.systems = moo3_data::rules::starsheet::load(&rules).ok().map(Arc::new);
    config.start = moo3_data::rules::start::load(&rules).unwrap_or_default();
    config.races = Some(RaceRules::new(&game, 0));
    config.fleet = Some(Arc::new(FleetRules::new(&game, &designs)));
    config.planet_specials = Some(moo3_sim::specials::SpecialRules::new(&game, 0));
    config.event_frequency = 1;

    let turns = number("MOO3_EARLY_TURNS", 20);
    if let Ok(path) = std::env::var("MOO3_EARLY_SAVE") {
        let data = std::fs::read(&path).unwrap();
        let mut state = GameState::from_original(&data, &path, &config).unwrap();
        show(&state);
        for _ in 0..turns {
            state.advance(&[]);
            show(&state);
        }
        return;
    }
    let races: Vec<u8> = (0..moo3_sim::empire::SPECIES_GROUPS).collect();
    println!(
        "races {:?}",
        races
            .iter()
            .map(|&r| config.races.as_ref().and_then(|x| x.race(r)).map(|i| (
                r,
                i.race.species,
                i.race.race
            )))
            .collect::<Vec<_>>()
    );
    let human = number("MOO3_EARLY_RACE", 0) as u8;
    let (tax, military) = (
        number("MOO3_EARLY_TAX", 0),
        number("MOO3_EARLY_MILITARY", 0),
    );
    let seeds = number("MOO3_EARLY_SEEDS", 20);
    let verbose = number("MOO3_EARLY_SHOW", 1);
    // By turn, the person's capital and the computers': how many are in each
    // state, and the sums of unrest, food and industry.
    let mut table = vec![[([0u32; 6], [0f64; 3]); 2]; turns as usize + 1];
    for seed in 0..seeds {
        let setups: Vec<EmpireSetup> = (0..9u8)
            .map(|i| EmpireSetup {
                name: if i == 0 { "Me".into() } else { String::new() },
                controller: if i == 0 {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                start: Default::default(),
                race: if i == 0 {
                    human
                } else {
                    races[usize::from(i) % races.len()]
                },
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(seed as u64 + 1, &config, &setups);
        for t in 0..=turns {
            if seed < verbose {
                show(&state);
            }
            for slot in 1..state.empires.len() {
                if let Some((worst, unrest, food, industry)) = capital(&state, slot) {
                    let row = &mut table[t as usize][usize::from(slot > 1)];
                    row.0[usize::from(worst)] += 1;
                    for (a, b) in row.1.iter_mut().zip([unrest, food, industry]) {
                        *a += b;
                    }
                }
            }
            let mut orders = CommandBuffer::new(Issuer::Empire(state.empires[1].id), state.turn);
            if t == 0 {
                let e = &state.empires[1];
                let star = e.home.unwrap();
                let planets = &state.galaxy.systems[star.0 as usize]
                    .as_ref()
                    .unwrap()
                    .planets;
                for p in planets.iter().filter(|p| p.owner == Some(e.id)) {
                    if tax != 0 {
                        let rate = (p.tax_rate * moo3_core::Fixed::from_int(1000)).trunc() + tax;
                        orders.push(Command::SetPlanetTax {
                            star,
                            orbit: p.orbit,
                            rate: rate as u16,
                        });
                    }
                    if military != 0 {
                        orders.push(Command::SetSpendingShare {
                            star,
                            orbit: p.orbit,
                            category: 1,
                            share: military as u16,
                        });
                    }
                }
            }
            state.advance(&[orders]);
        }
    }
    println!("turn: person's capital by state, mean unrest, food, industry | computers'");
    for (t, row) in table.iter().enumerate() {
        let line = |(n, s): &([u32; 6], [f64; 3])| {
            let of = f64::from(n.iter().sum::<u32>().max(1));
            format!("{n:?} {:.2} {:.1} {:.1}", s[0] / of, s[1] / of, s[2] / of)
        };
        println!("{:>3}: {} | {}", t + 1, line(&row[0]), line(&row[1]));
    }
}
