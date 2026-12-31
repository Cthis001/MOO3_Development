//! What the diplomatic messages waiting in one of the original's saves give and
//! ask for changes hands in the turn after, as in the original
//! (docs/plans/pending-diplomacy-in-original-saves.md). Counts the items of every
//! save that has some against the original's own next save:
//!
//! `MOO3_INSTALL_DIR=... PENDING_SAVES=list.txt cargo test --release -p moo3-sim
//! --test pending_diplomacy -- --ignored --nocapture`
//!
//! Each line of the list is a save and the original's next one, with a tab
//! between. A gift moves always; whether an exchange is taken is a draw, so of
//! those only the sums compare.

#![allow(clippy::unwrap_used)]

use moo3_core::EmpireId;
use moo3_sim::diplomacy::GIFT;
use moo3_sim::exchange::{knows, Goods};
use moo3_sim::{GalaxyConfig, GameState, PastRules};
use std::sync::Arc;

/// Whether `taker` has it.
fn has(s: &GameState, goods: Goods, taker: EmpireId) -> Option<bool> {
    match goods {
        Goods::Planet { star, orbit } => {
            let system = s.galaxy.systems.get(star.0 as usize)?.as_ref()?;
            let planet = system.planets.iter().find(|p| p.orbit == orbit)?;
            Some(planet.owner == Some(taker))
        }
        Goods::Tech(app) => Some(knows(&s.empire(taker)?.tech, usize::from(app))),
        Goods::Promise { .. } => None,
    }
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and PENDING_SAVES"]
fn what_waits_in_a_save_changes_hands() {
    let (Some(Ok(install)), Ok(list)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("PENDING_SAVES"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and PENDING_SAVES");
        return;
    };
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let old = PastRules::ALL
        .into_iter()
        .find(|p| p.loads_without_items)
        .unwrap();
    let load = |p: &str, past| {
        let data = std::fs::read(p).unwrap();
        GameState::from_original_by(&data, p, &config, past).unwrap()
    };
    let list = std::fs::read_to_string(list).unwrap();
    let pairs: Vec<_> = list.lines().filter_map(|l| l.split_once('\t')).collect();
    // By gift or not and planet or technology: items, then those moved in the
    // original, in the port today and in the port before.
    let mut sums = [[[0; 4]; 2]; 2];
    std::thread::scope(|scope| {
        let each = pairs.len().div_ceil(6).max(1);
        let parts: Vec<_> = pairs
            .chunks(each)
            .map(|part| {
                scope.spawn(move || {
                    let mut found = Vec::new();
                    for (from, next) in part {
                        let start = load(from, PastRules::default());
                        let original = load(next, PastRules::default());
                        let (mut today, mut before) = (start.clone(), load(from, old));
                        let played = today.advance(&[]);
                        before.advance(&[]);
                        for r in &start.diplomacy.relations {
                            for m in r.sides.iter().flat_map(|s| &s.read) {
                                let given = m.items[0].iter().chain(&m.counter).map(|i| (i, m.to));
                                let asked = m.items[1].iter().map(|i| (i, m.from));
                                for (i, taker) in given.chain(asked) {
                                    let of = |s| has(s, i.goods, taker);
                                    if of(&start) != Some(false) {
                                        continue;
                                    }
                                    let got = [of(&original), of(&today), of(&before)];
                                    let gift = m.kind == GIFT;
                                    let planet = matches!(i.goods, Goods::Planet { .. });
                                    if let (true, Goods::Planet { star, .. }) = (gift, i.goods) {
                                        for b in played.battles.iter().filter(|b| b.star == star) {
                                            println!(
                                                "{from}: battle at {star:?} of {:?}",
                                                b.empires
                                            );
                                        }
                                    }
                                    if gift || planet {
                                        println!(
                                            "{from} kind {} {:?} to {taker:?}: {got:?}",
                                            m.kind, i.goods
                                        );
                                    }
                                    found.push((gift, planet, got));
                                }
                            }
                        }
                    }
                    found
                })
            })
            .collect();
        for (gift, planet, got) in parts.into_iter().flat_map(|p| p.join().unwrap()) {
            let sum = &mut sums[usize::from(gift)][usize::from(planet)];
            sum[0] += 1;
            for (n, g) in sum[1..].iter_mut().zip(got) {
                *n += i32::from(g == Some(true));
            }
        }
    });
    for (g, what) in ["exchanges and counter-offers", "gifts"]
        .into_iter()
        .enumerate()
    {
        for (p, kind) in ["technologies", "planets"].into_iter().enumerate() {
            let [all, original, today, before] = sums[g][p];
            println!("{what}, {kind}: {all}; moved in the original {original}, today {today}, before {before}");
        }
    }
}
