//! What three planets of the KLACKON turn 200 save grow on turn 202 over many
//! rolls of the dice (`docs/plans/food-turn-202.md`): a measuring tool.
//!
//! `MOO3_INSTALL_DIR=... KEPT_SAVES="turn200.gam" SEEDS=400 cargo test
//! --release -p moo3-sim --test food_spread -- --ignored --nocapture`

#![allow(clippy::unwrap_used)]

use moo3_sim::GameState;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Achird I, Enzu IV and Enzu V: star, orbit, and what the original's runs grew on turn 202.
const PLANETS: [(usize, u8, &[f64]); 3] = [
    (25, 1, &[57.0, 51.0]),
    (83, 4, &[161.0]),
    (83, 5, &[409.0, 425.0, 386.0, 366.0]),
];

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn food_on_turn_202_over_many_seeds() {
    let (Some(Ok(install)), Ok(path)) = (
        moo3_data::install::Install::from_env(),
        std::env::var("KEPT_SAVES"),
    ) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and KEPT_SAVES");
        return;
    };
    let seeds: u64 = std::env::var("SEEDS").map_or(400, |s| s.parse().unwrap());
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let data = std::fs::read(&path).unwrap();
    let first = GameState::from_original(&data, &path, &config).unwrap();
    // The labourers in each area, as `region.slot kind x count`, and the food.
    let look = |s: &GameState, (star, orbit): (usize, u8)| {
        let system = s.galaxy.systems[star].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        let mut areas = Vec::new();
        for (i, r) in p.body.regions.iter().enumerate() {
            for (k, l) in r.labourers.iter().enumerate() {
                if let (Some(kind), false) = (r.areas.0[k], l.is_empty()) {
                    areas.push(format!("{i}.{k}{kind:?}x{}", l.len()));
                }
            }
        }
        (areas.join(" "), p.economy.bio.to_f64())
    };
    // For each seed (0 the save's own): each planet's labourers as turn 201
    // opens, and its food then and on turn 202.
    let play = |seed: u64| {
        let mut s = first.clone();
        s.seed = s
            .seed
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        s.advance(&[]);
        let one = PLANETS.map(|p| look(&s, (p.0, p.1)));
        s.advance(&[]);
        let two = PLANETS.map(|p| look(&s, (p.0, p.1)));
        std::array::from_fn::<_, 3, _>(|i| (one[i].0.clone(), one[i].1, two[i].1))
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1)) as u64;
    let runs: Vec<_> = std::thread::scope(|scope| {
        let play = &play;
        let hands: Vec<_> = (0..threads)
            .map(|t| {
                let mine = (t..seeds).step_by(threads as usize);
                scope.spawn(move || mine.map(play).collect::<Vec<_>>())
            })
            .collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for (i, (star, orbit, original)) in PLANETS.iter().enumerate() {
        println!(
            "== star {star} orbit {orbit}: turn 200 {:?}",
            look(&first, (*star, *orbit))
        );
        let mut food: Vec<f64> = runs.iter().map(|r| r[i].2).collect();
        food.sort_by(f64::total_cmp);
        let at = |part: f64| food[((food.len() - 1) as f64 * part) as usize];
        println!(
            "turn 202 food: least {:.1}, 5% {:.1}, half {:.1}, 95% {:.1}, most {:.1}",
            at(0.0),
            at(0.05),
            at(0.5),
            at(0.95),
            at(1.0)
        );
        for o in *original {
            let near = food.iter().filter(|f| (*f - o).abs() < 1.0).count();
            let under = food.iter().filter(|f| **f < o - 1.0).count();
            println!("  original {o}: {near} seeds within 1, {under} below");
        }
        let mut kinds: BTreeMap<(String, String, String), u32> = BTreeMap::new();
        for r in &runs {
            let (areas, one, two) = &r[i];
            let key = (areas.clone(), format!("{one:.1}"), format!("{two:.1}"));
            *kinds.entry(key).or_default() += 1;
        }
        let mut kinds: Vec<_> = kinds.into_iter().collect();
        kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
        for ((areas, one, two), n) in kinds.into_iter().take(25) {
            println!("  {n:>4} x food {one} then {two}, labourers {areas}");
        }
    }
}
