//! What very high taxes do to the KLACKON turn 200 save, turn by turn (QA item
//! 323, `docs/plans/high-taxes.md`): a measuring tool.
//!
//! `MOO3_INSTALL_DIR=... KEPT_SAVES="turn200.gam" SEEDS=12 cargo test
//! --release -p moo3-sim --test high_taxes -- --ignored --nocapture`

#![allow(clippy::unwrap_used)]

use moo3_core::Fixed;
use moo3_sim::{Command, CommandBuffer, Controller, GameState, Issuer};
use std::sync::Arc;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn high_taxes_turn_by_turn() {
    let (Some(Ok(install)), Ok(path)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("KEPT_SAVES"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and KEPT_SAVES");
        return;
    };
    let number = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    let seeds = number("SEEDS", 1);
    let (empire, system) = (number("EMPIRE_TAX", 300), number("SYSTEM_TAX", 200));
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let data = std::fs::read(&path).unwrap();
    let first = GameState::from_original(&data, &path, &config).unwrap();
    let human = |e: &&moo3_sim::Empire| e.controller == Controller::Human;
    let me = first.empires.iter().find(human).unwrap().id;
    let play = |seed: u64| {
        let mut s = first.clone();
        s.seed = s
            .seed
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut out = format!("== dice {seed}\n");
        let mut bank = 0;
        for turn in 0..7 {
            let planets = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
            let mine: Vec<_> = planets.filter(|p| p.owner == Some(me)).collect();
            let sum = |f: &dyn Fn(&moo3_sim::economy::Ledger) -> Fixed| {
                mine.iter().map(|p| f(&p.economy).to_f64()).sum::<f64>()
            };
            let mut states = [0; 6];
            let regions = mine.iter().flat_map(|p| &p.body.regions);
            for r in regions.filter(|r| r.population > Fixed::ZERO) {
                states[usize::from(r.unrest_state)] += 1;
            }
            let e = s.empire(me).unwrap();
            out += &format!(
                "turn {}: alive {} planets {} food {:.0}/{:.0} minerals {:.0}/{:.0} bank {} ({:+}) taxes {} states {states:?}\n",
                s.turn + 1,
                e.alive,
                mine.len(),
                sum(&|l| l.bio),
                sum(&|l| l.bio_food_needed),
                sum(&|l| l.minerals),
                sum(&|l| l.mineral_food_needed),
                e.treasury,
                e.treasury - bank,
                e.ledger.taxes,
            );
            bank = e.treasury;
            let mut orders = CommandBuffer::new(Issuer::Empire(me), s.turn);
            if turn == 0 {
                orders
                    .push(Command::SetEmpireTax {
                        rate: empire as u16,
                    })
                    .push(Command::SetSystemTax {
                        rate: system as u16,
                    });
            }
            s.advance(&[orders]);
        }
        out
    };
    std::thread::scope(|scope| {
        let play = &play;
        let hands: Vec<_> = (0..seeds).map(|n| scope.spawn(move || play(n))).collect();
        for h in hands {
            print!("{}", h.join().unwrap());
        }
    });
}
