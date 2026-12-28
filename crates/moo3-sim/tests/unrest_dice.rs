//! The unrest level a turn's dice give the person's capital after a tax rise
//! (`docs/plans/unrest-levels.md`): a measuring tool.
//!
//! `MOO3_INSTALL_DIR=... KEPT_SAVES="turn1.gam" SEEDS=400 EMPIRE_TAX=100
//! cargo test --release -p moo3-sim --test unrest_dice -- --ignored --nocapture`

#![allow(clippy::unwrap_used)]

mod common;

use moo3_core::Fixed;
use moo3_sim::{Command, CommandBuffer, Controller, GameState, Issuer};
use std::collections::BTreeMap;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn unrest_levels_by_dice() {
    let (Some(Ok(install)), Ok(path)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("KEPT_SAVES"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and KEPT_SAVES");
        return;
    };
    let number = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    let rules = install.rules().unwrap().game_rules().unwrap();
    let config = common::config();
    // What one region's two dice can do at a score, of 225.
    for score in [0, 25, 57] {
        let mut by: BTreeMap<i64, u32> = BTreeMap::new();
        for a in 1..=15u8 {
            for b in 1..=15u8 {
                *by.entry(rules.government.unrest_change(score, a + b))
                    .or_default() += 1;
            }
        }
        println!("score {score}: change and ways of 225 {by:?}");
    }
    let data = std::fs::read(&path).unwrap();
    let first = GameState::from_original(&data, &path, &config).unwrap();
    let human = |e: &&moo3_sim::Empire| e.controller == Controller::Human;
    let me = first.empires.iter().find(human).unwrap();
    println!("{} taxes {:?}", me.name, me.taxes);
    let me = me.id;
    let mut seen: BTreeMap<(i64, Vec<u8>), u32> = BTreeMap::new();
    let mut worst = [0u32; 6];
    for seed in 0..number("SEEDS", 200) {
        let mut s = first.clone();
        s.seed = s
            .seed
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut orders = CommandBuffer::new(Issuer::Empire(me), s.turn);
        let rate = number("EMPIRE_TAX", 100) as u16;
        let level = number("WAR_FOOTING", 2) as u8;
        orders
            .push(Command::SetEmpireTax { rate })
            .push(Command::SetWarFooting { level });
        s.advance(&[orders]);
        let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
        for p in planets.filter(|p| p.owner == Some(me)) {
            let lived = |r: &&moo3_sim::system::Region| r.population > Fixed::ZERO;
            let regions = p.body.regions.iter().filter(lived);
            let states: Vec<u8> = regions.map(|r| r.unrest_state).collect();
            if states.is_empty() {
                continue;
            }
            worst[usize::from(p.worst_unrest())] += 1;
            let score = moo3_sim::government::planet_unrest(&p.body.regions).trunc();
            if seed == 0 {
                println!("as saved: score {score} states {states:?}");
            }
            let mut sorted = states;
            sorted.sort_unstable();
            *seen.entry((score, sorted)).or_default() += 1;
        }
    }
    println!("worst state, planets: {worst:?}");
    println!("{seen:?}");
}

/// Each person's planet in saves of the original (`KEPT_SAVES`, split by
/// `;`): its unrest, its regions' states and the empire's tax rate.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn unrest_levels_in_saves() {
    let (Some(Ok(_)), Ok(paths)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("KEPT_SAVES"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and KEPT_SAVES");
        return;
    };
    let config = common::config();
    for path in paths.split(';') {
        let data = std::fs::read(path).unwrap();
        let s = GameState::from_original(&data, path, &config).unwrap();
        let human = |e: &&moo3_sim::Empire| e.controller == Controller::Human;
        let me = s.empires.iter().find(human).unwrap();
        let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
        for p in planets.filter(|p| p.owner == Some(me.id)) {
            let lived = |r: &&moo3_sim::system::Region| r.population > Fixed::ZERO;
            let regions = p.body.regions.iter().filter(lived);
            let states: Vec<_> = regions
                .map(|r| (r.unrest.to_f64(), r.unrest_state))
                .collect();
            println!(
                "{path}: turn {} tax {:.4} {states:.2?}",
                s.turn + 1,
                me.taxes.empire.to_f64()
            );
        }
    }
}
