//! Why an empire's gross product and treasury differ from the original's
//! next save (plan row 7.4): every figure they are made of, over many dice.
//!
//! Measuring tool, ignored by default. For every pair of saves a turn apart
//! it plays the first one turn with `MOO3_DICE` dice (16) and prints a line
//! `empire`, `planet` or `region` for each figure with its name, the save's
//! value and the port's under each die, tab separated, unless all are the
//! save's. Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=... cargo test -p moo3-sim --release --test money_causes -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use moo3_sim::system::Planet;
use moo3_sim::{Controller, Empire, GameState};

type Row = Vec<(String, f64)>;

fn empire(state: &GameState, was: &Empire, e: &Empire) -> Row {
    let planets = || {
        let all = state.galaxy.systems.iter().flatten();
        all.flat_map(|s| &s.planets)
            .filter(|p| p.owner == Some(e.id))
    };
    let i = e.budget_items;
    let owed = -was.ledger.debt_interest.min(0);
    let paid = i[0].max(0) + i[1] + i[2] + i[3] + e.maintenance + e.tribute_item + owed;
    let rest = e.treasury - e.ledger.start_treasury - e.ledger.taxes - e.labour_income;
    let f = |n: &str, v: i64| (n.to_owned(), v as f64);
    vec![
        f("gross", planets().map(|p| p.economy.gross_product).sum()),
        f("planets", planets().count() as i64),
        f("treasury", e.treasury),
        f("start", e.ledger.start_treasury),
        // What moved the treasury with the orders besides the items.
        f(
            "before start",
            e.ledger.start_treasury + paid - was.treasury,
        ),
        f("taxes in", e.ledger.taxes),
        f("labour", e.labour_income),
        // What moved it after the start besides taxes and labour.
        f("after start", rest),
        f("gifts next", e.ledger.planet_gifts),
        f("item 0", i[0]),
        f("item 1", i[1]),
        f("item 2", i[2]),
        f("item 3", i[3]),
        f("tribute", e.tribute_item),
        f("maintenance", e.maintenance),
        f("trade", e.trade_income),
        f("senate", e.ledger.senate_trade),
        f("war footing", i64::from(e.war_footing)),
        f("policy", i64::from(e.spending_policy)),
    ]
}

fn planet(p: &Planet) -> Row {
    let l = &p.economy;
    let mut out: Row = Vec::new();
    let mut f = |n: &str, v: f64| out.push((n.to_owned(), v));
    f("gross", l.gross_product as f64);
    f("au", l.au as f64);
    f("trade", l.trade as f64);
    f("idle", l.idle.to_f64());
    f("employed", l.employed.to_f64());
    f("staffing", l.staffing.to_f64());
    f("factor", l.factor.to_f64());
    f("bio need", l.bio_food_needed.to_f64());
    f("min need", l.mineral_food_needed.to_f64());
    f("ind bio want", l.industry_bio_wanted.to_f64());
    f("ind min want", l.industry_minerals_wanted.to_f64());
    f("bio", l.bio.to_f64());
    f("minerals", l.minerals.to_f64());
    f("research", l.research.to_f64());
    f("industry", l.industry.to_f64());
    f("bio eaten", l.bio_eaten.to_f64());
    f("min eaten", l.minerals_eaten.to_f64());
    f("bio used", l.bio_used.to_f64());
    f("min used", l.minerals_used.to_f64());
    f("bio stock", l.bio_stock.to_f64());
    f("min stock", l.mineral_stock.to_f64());
    f("tax rate", p.tax_rate.to_f64());
    f("mess", p.budget.pollution.mess as f64);
    f("balance", p.budget.balance as f64);
    f("income", p.budget.income as f64);
    f("granted", p.budget.granted as f64);
    f("mess left", p.budget.pollution.unpaid as f64);
    f("upkeep", p.budget.upkeep.iter().sum::<i64>() as f64);
    f("buildings", p.buildings.len() as f64);
    f("specials", p.specials.len() as f64);
    f("labourers", p.labourers.len() as f64);
    for (i, r) in p.body.regions.iter().enumerate() {
        let mut f = |n: &str, v: f64| out.push((format!("r{i} {n}"), v));
        f("population", r.population.to_f64());
        f("species", r.people.map_or(-1.0, |x| f64::from(x.race)));
        f("unrest", r.unrest.to_f64());
        f("unrest state", f64::from(r.unrest_state));
        f("infrastructure", r.infrastructure.to_f64());
        f("ecosystem", f64::from(r.ecosystem));
        f("terrain", f64::from(r.terrain));
        f("buildings", r.buildings.len() as f64);
        f("specials", r.specials.len() as f64);
        for k in 0..3 {
            let area = r.areas.0[k].map_or(-1.0, |a| a as i32 as f64);
            f(&format!("area {k}"), area);
            f(&format!("area {k} made"), r.kept[k].made.to_f64());
            f(
                &format!("area {k} buildings"),
                r.area_buildings[k].len() as f64,
            );
            f(&format!("area {k} labour"), r.labourers[k].len() as f64);
        }
    }
    out
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn money_causes() {
    let saves = common::saves();
    let dice = std::env::var("MOO3_DICE").map_or(16u64, |d| d.parse().unwrap());
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let games: Vec<GameState> = (0..dice)
            .map(|die| {
                let mut played = turn.a.clone();
                let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                played.seed = played.seed.wrapping_add(step);
                played.advance(&[]);
                played
            })
            .collect();
        let mut out = String::new();
        let t = turn.number();
        let mut tell = |kind: &str, key: &str, save: Row, ours: Vec<Option<Row>>| {
            for (n, (name, v)) in save.iter().enumerate() {
                let ours: Vec<Option<f64>> = ours
                    .iter()
                    .map(|o| o.as_ref().and_then(|o| o.get(n)).map(|x| x.1))
                    .collect();
                if ours
                    .iter()
                    .all(|o| o.is_some_and(|o| (o - v).abs() < 0.0005))
                {
                    continue;
                }
                let _ = write!(out, "{kind}\t{t}\t{key}\t{name}\t{v}\t");
                for o in ours {
                    let _ = match o {
                        Some(o) => write!(out, "{o:.4},"),
                        None => write!(out, "x,"),
                    };
                }
                out.push('\n');
            }
        };
        let named = |s: &GameState, name: &str| s.empires.iter().position(|e| e.name == name);
        let mut owners = BTreeMap::new();
        for e in turn.b.empires.iter().filter(|e| e.alive) {
            let Some(was) = turn.a.empires.iter().find(|w| w.name == e.name) else {
                continue;
            };
            if e.controller == Controller::Human {
                continue;
            }
            owners.insert(e.id, e.name.trim().to_owned());
            let ours = games.iter().map(|g| {
                let i = named(g, &e.name)?;
                Some(empire(g, was, &g.empires[i]))
            });
            tell(
                "empire",
                &format!("{}\t-", e.name.trim()),
                empire(&turn.b, was, e),
                ours.collect(),
            );
        }
        for (star, s) in turn.b.galaxy.systems.iter().enumerate() {
            for q in s.iter().flat_map(|s| &s.planets) {
                let Some(name) = q.owner.and_then(|o| owners.get(&o)) else {
                    continue;
                };
                let find = |g: &GameState| -> Option<Row> {
                    let s = g.galaxy.systems[star].as_ref()?;
                    let p = s.planets.iter().find(|p| p.orbit == q.orbit)?;
                    (p.owner == q.owner).then(|| planet(p))
                };
                let ours = games.iter().map(find).collect();
                tell(
                    "planet",
                    &format!("{name}\t{star}.{}", q.orbit),
                    planet(q),
                    ours,
                );
            }
        }
        out
    });
    for t in turns {
        print!("{t}");
    }
}
