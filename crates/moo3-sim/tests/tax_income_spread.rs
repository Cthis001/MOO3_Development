//! The Tax Income planets show a turn after the KLACKON turn 200 save is
//! loaded, over many rolls of the dice, and beside the original's own turn
//! 201 saves (`docs/plans/planet-tax-income.md`): a measuring tool.
//!
//! `MOO3_INSTALL_DIR=... KEPT_SAVES="turn200.gam" NEXT_SAVES="a201.gam;b201.gam"
//! SEEDS=200 cargo test --release -p moo3-sim --test tax_income_spread --
//! --ignored --nocapture`

#![allow(clippy::unwrap_used)]

mod common;

use moo3_core::StarId;
use moo3_sim::economy::AreaKind;
use moo3_sim::homeworld::tax_income;
use moo3_sim::system::Planet;
use moo3_sim::{Command, CommandBuffer, Controller, GameState, Issuer};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// `f` of every item, on half the machine's threads, in order.
fn spread<A: Sync, T: Send>(items: &[A], f: impl Fn(&A) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let size = items.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let f = &f;
        let hands: Vec<_> = items
            .chunks(size)
            .map(|c| scope.spawn(move || c.iter().map(f).collect::<Vec<_>>()))
            .collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// The labourers in the government areas of an owner's planets at a star,
/// as `orbit.region.slot x count`.
fn government(s: &GameState, star: usize, p: &Planet) -> String {
    let mut out = Vec::new();
    for q in &s.galaxy.systems[star].as_ref().unwrap().planets {
        if q.owner != p.owner {
            continue;
        }
        for (i, r) in q.body.regions.iter().enumerate() {
            for (k, l) in r.labourers.iter().enumerate() {
                if r.areas.0[k] == Some(AreaKind::Government) {
                    out.push(format!("{}.{i}.{k}x{}", q.orbit, l.len()));
                }
            }
        }
    }
    out.join(" ")
}

fn planet(s: &GameState, star: usize, orbit: u8) -> &Planet {
    let system = s.galaxy.systems[star].as_ref().unwrap();
    system.planets.iter().find(|p| p.orbit == orbit).unwrap()
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR and KEPT_SAVES"]
fn tax_income_a_turn_after_loading() {
    let Ok(path) = std::env::var("KEPT_SAVES") else {
        eprintln!("skipped: set MOO3_INSTALL_DIR and KEPT_SAVES");
        return;
    };
    let seeds: u64 = std::env::var("SEEDS").map_or(200, |s| s.parse().unwrap());
    let config = common::config();
    let first = common::load(&PathBuf::from(path), &config);
    let human = |e: &&moo3_sim::Empire| e.controller == Controller::Human;
    let me = first.empires.iter().find(human).unwrap().id;
    let star = first
        .galaxy
        .names
        .iter()
        .position(|n| n == "Achird")
        .unwrap();
    let orbits: Vec<u8> = {
        let s = first.galaxy.systems[star].as_ref().unwrap();
        s.planets.iter().map(|p| p.orbit).collect()
    };
    let (one, three) = (orbits[0], orbits[2]);
    let show = |s: &GameState, orbit: u8| {
        let p = planet(s, star, orbit);
        let mut anew = p.clone();
        anew.budget.collected_at = None;
        format!(
            "tax {} (worked out anew {}) took {} gdp {} trade {} rate {:.3} people {:.1}",
            tax_income(s, star, p),
            tax_income(s, star, &anew),
            p.budget.income,
            p.economy.gross_product,
            p.economy.trade,
            p.tax_rate.to_f64(),
            p.body
                .regions
                .iter()
                .map(|r| r.population.to_f64())
                .sum::<f64>()
        )
    };
    println!("turn {}: orbits {orbits:?}", first.turn + 1);
    println!(
        "  I {} | III {} | {}",
        show(&first, one),
        show(&first, three),
        government(&first, star, planet(&first, star, one))
    );

    // QA's three sets of orders, over many dice (0 is the save's own).
    for (name, taxed) in [
        ("no orders", vec![]),
        ("I at 21%", vec![one]),
        ("I and III at 21%", vec![one, three]),
    ] {
        let all: Vec<u64> = (0..seeds).collect();
        let runs = spread(&all, |seed| {
            let mut s = first.clone();
            s.seed = s
                .seed
                .wrapping_add(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let mut orders = CommandBuffer::new(Issuer::Empire(me), s.turn);
            for orbit in &taxed {
                orders.push(Command::SetPlanetTax {
                    star: StarId(star as _),
                    orbit: *orbit,
                    rate: 210,
                });
            }
            s.advance(&[orders]);
            format!(
                "I {} | III {} | {}",
                show(&s, one),
                show(&s, three),
                government(&s, star, planet(&s, star, one))
            )
        });
        println!("== {name}, dice 0: {}", runs[0]);
        let mut kinds: BTreeMap<&String, u32> = BTreeMap::new();
        for r in &runs {
            *kinds.entry(r).or_default() += 1;
        }
        let mut kinds: Vec<_> = kinds.into_iter().collect();
        kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
        for (k, n) in kinds.iter().take(14) {
            println!("{n:>5} x {k}");
        }
    }

    // What every planet collected beside the original's next saves. A save
    // just loaded has its lists filled anew, so its Tax Income is not the
    // one the original showed: what it collected is.
    let Ok(next) = std::env::var("NEXT_SAVES") else {
        return;
    };
    for file in next.split(';') {
        let b = common::load(&PathBuf::from(file), &config);
        assert_eq!(
            (b.turn, &b.galaxy.stars),
            (first.turn + 1, &first.galaxy.stars)
        );
        println!("== {file}\n  I {} | III {}", show(&b, one), show(&b, three));
        let mut played = first.clone();
        played.advance(&[]);
        let mut tally: BTreeMap<(bool, &str), [i64; 5]> = BTreeMap::new();
        for (star, (x, y)) in (played.galaxy.systems.iter())
            .zip(&b.galaxy.systems)
            .enumerate()
        {
            let (Some(x), Some(y)) = (x, y) else { continue };
            for p in &x.planets {
                let q = y.planets.iter().find(|q| q.orbit == p.orbit);
                let Some(q) = q.filter(|q| p.owner.is_some() && p.owner == q.owner) else {
                    continue;
                };
                // A collector's figure takes in its whole system's product.
                let sums = |s: &moo3_sim::system::StarSystem| {
                    let own = s.planets.iter().filter(|x| x.owner == q.owner);
                    own.fold((0, 0), |(g, t), x| {
                        (g + x.economy.gross_product, t + x.economy.trade)
                    })
                };
                let money = |p: &Planet| (p.economy.gross_product, p.economy.trade, p.tax_rate);
                let alike = money(p) == money(q) && sums(x) == sums(y);
                let shown = tax_income(&played, star, p);
                let kind = if alike {
                    "money alike"
                } else {
                    "money differs"
                };
                for (name, on) in [(kind, true), ("all", true)] {
                    let t = tally.entry((q.owner == Some(me), name)).or_default();
                    t[0] += i64::from(on);
                    t[1] += i64::from(p.budget.income == q.budget.income);
                    t[2] += i64::from(shown == p.budget.income);
                    t[3] += shown;
                    t[4] += q.budget.income;
                }
                if alike && p.budget.income != q.budget.income {
                    println!(
                        "  {} {}: collected {} / {}",
                        first.galaxy.names[star], p.orbit, p.budget.income, q.budget.income
                    );
                }
            }
        }
        println!("  mine: planets, collected as the save, shown as collected, sums shown / save");
        for (k, v) in tally {
            println!("  {k:?}: {v:?}");
        }
    }
}

/// One figure of the person's empire over the dice, and QA's original:
/// where it falls in the port's spread.
fn place(name: &str, mut ours: Vec<f64>, original: Option<f64>) -> bool {
    ours.sort_by(f64::total_cmp);
    let at = |part: f64| ours[((ours.len() - 1) as f64 * part) as usize];
    let (least, most) = (at(0.0), at(1.0));
    let Some(o) = original else {
        println!("  {name:<24} {least:.1} to {most:.1}");
        return true;
    };
    let under = ours.iter().filter(|v| **v < o).count();
    let inside = (least..=most).contains(&o);
    println!(
        "{} {name:<24} original {o:.1}, port {least:.1} / {:.1} / {most:.1}, {under} of {} under it",
        if inside { " " } else { "!" },
        at(0.5),
        ours.len()
    );
    inside
}

/// Whether anything of the person's planets and ledger on turns 201 and 202
/// lies outside what the port's dice give. The first of `NEXT_SAVES` is the
/// original's turn 201; its ledger and turn 202 are QA's of 2026-12-27.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR, KEPT_SAVES and NEXT_SAVES"]
fn what_is_left_is_the_dice() {
    let (Ok(path), Ok(next)) = (std::env::var("KEPT_SAVES"), std::env::var("NEXT_SAVES")) else {
        eprintln!("skipped: set MOO3_INSTALL_DIR, KEPT_SAVES and NEXT_SAVES");
        return;
    };
    let seeds: u64 = std::env::var("SEEDS").map_or(200, |s| s.parse().unwrap());
    let config = common::config();
    let first = common::load(&PathBuf::from(path), &config);
    let next = next.split(';').next().unwrap().to_owned();
    let b = common::load(&PathBuf::from(next), &config);
    let human = |e: &&moo3_sim::Empire| e.controller == Controller::Human;
    let me = first.empires.iter().find(human).unwrap().id;
    let star = first.galaxy.names.iter().position(|n| n == "Achird");
    let star = star.unwrap();
    let figures = |s: &GameState| {
        let mut out = BTreeMap::new();
        for (star, system) in s.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|s| &s.planets) {
                if p.owner != Some(me) {
                    continue;
                }
                let at = format!("{} {}", s.galaxy.names[star], p.orbit);
                let people = p.body.regions.iter().map(|r| r.population.to_f64());
                out.insert(format!("{at} people"), people.sum::<f64>());
                out.insert(format!("{at} tax"), p.budget.income as f64);
                out.insert(format!("{at} unrest"), f64::from(p.worst_unrest()));
                let points = p.body.regions.iter().map(|r| r.unrest.to_f64());
                out.insert(format!("{at} points"), points.sum::<f64>());
            }
        }
        let e = s.empire(me).unwrap();
        out.insert("ledger taxes".into(), e.ledger.taxes as f64);
        out.insert("ledger gifts".into(), e.ledger.planet_gifts as f64);
        out.insert("trade".into(), e.trade_income as f64);
        out
    };
    let all: Vec<u64> = (0..seeds).collect();
    let runs = spread(&all, |seed| {
        let mut s = first.clone();
        s.seed = s
            .seed
            .wrapping_add(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        s.advance(&[]);
        let mut one = figures(&s);
        let seat = planet(&s, star, 1).body.regions[1].labourers[1].len();
        one.insert("seat labourers".into(), seat as f64);
        s.advance(&[]);
        (one, figures(&s))
    });
    let of = |two: bool, name: &str| -> Vec<f64> {
        let runs = runs.iter().map(|r| if two { &r.1 } else { &r.0 });
        runs.filter_map(|r| r.get(name).copied()).collect()
    };
    println!("== turn 201");
    let (mut inside, mut count) = (0, 0);
    for (name, original) in figures(&b) {
        let ours = of(false, &name);
        if !ours.is_empty() {
            count += 1;
            inside += u32::from(place(&name, ours, Some(original)));
        }
    }
    println!("{inside} of {count} inside the spread");
    for (name, original) in [
        ("ledger taxes", 47_306.0),
        ("ledger gifts", 24_347.0),
        ("trade", 4247.0),
    ] {
        place(&format!("QA {name}"), of(false, name), Some(original));
    }
    println!("== turn 202");
    for (name, original) in [("ledger taxes", 46_911.0), ("ledger gifts", 37_549.0)] {
        place(&format!("QA {name}"), of(true, name), Some(original));
    }
    // Unrest there on turn 202 by the labourers left in the system seat's
    // area as turn 201 opens.
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    for (one, two) in &runs {
        let worst = [2, 3, 4, 6].map(|o| two[&format!("Achird {o} unrest")]);
        let points = [2, 3, 4, 6].map(|o| two[&format!("Achird {o} points")].round());
        let left = one["seat labourers"];
        let key = format!("{left} labourers: states {worst:?} points {points:?}");
        *kinds.entry(key).or_default() += 1;
    }
    for (k, n) in kinds {
        println!("{n:>5} x {k}");
    }
}
