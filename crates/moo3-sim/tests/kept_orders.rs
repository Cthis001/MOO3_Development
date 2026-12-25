//! A person's hand-set taxes and spending in the original's saves (row 9.8,
//! `docs/plans/kept-orders.md`): a measuring tool. For each save it prints the
//! orders the person's AI still keeps and what the viceroy left of them as the
//! save opened, and the person's bank and taxes over the turns after it.
//!
//! `MOO3_INSTALL_DIR=... KEPT_SAVES="a.gam;b.gam" KEPT_TURNS=7 cargo test
//! --release -p moo3-sim --test kept_orders -- --ignored --nocapture`

#![allow(clippy::unwrap_used)]

use moo3_sim::{Controller, GameState};
use std::sync::Arc;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn kept_orders_and_the_bank() {
    let (Some(Ok(install)), Ok(saves)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("KEPT_SAVES"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and KEPT_SAVES");
        return;
    };
    let turns: u32 = std::env::var("KEPT_TURNS").map_or(0, |t| t.parse().unwrap());
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    for path in saves.split(';') {
        let data = std::fs::read(path).unwrap();
        let mut s = GameState::from_original(&data, path, &config).unwrap();
        let human = |e: &&moo3_sim::Empire| e.controller == Controller::Human;
        let me = s.empires.iter().find(human).unwrap().id;
        println!("== {path}");
        for turn in 0..=turns {
            let e = s.empire(me).unwrap();
            println!(
                "turn {}: bank {} taxes {} kept {}",
                s.turn + 1,
                e.treasury,
                e.ledger.taxes,
                e.kept_orders.len()
            );
            for k in &e.kept_orders {
                let system = s.galaxy.systems[k.star.0 as usize].as_ref().unwrap();
                let p = system.planets.iter().find(|p| p.orbit == k.orbit).unwrap();
                println!(
                    "  star {} orbit {} category {:?}: ordered {}, weight {}, {} turns left; tax {:.4}, shares {:?}",
                    k.star.0,
                    k.orbit,
                    k.category,
                    k.value,
                    k.weight.to_f64(),
                    k.turns,
                    p.tax_rate.to_f64(),
                    p.budget.shares
                );
            }
            if turn < turns {
                s.advance(&[]);
            }
        }
    }
}
