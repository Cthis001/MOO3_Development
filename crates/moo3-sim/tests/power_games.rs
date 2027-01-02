//! What counting power and natives' specials rightly changes in whole games of 1.3
//! (`docs/plans/count-power-right-1.3.md`).
//!
//! A measuring tool, not a test. It plays every seed three times: by the rule of protocol
//! 174, by today's, and by the older one with other dice from turn `MOO3_DICE_FROM` on,
//! which shows what chance alone does. Every `MOO3_EVERY` turns of the first it also counts
//! the same state both ways, and plays two turns from it with each, by the same dice.
//!
//! Without `MOO3_INSTALL_DIR` it plays moo3-data's made-up rules, which have no random
//! events, natives or technologies to speak of: that only shows that the tool works.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_GAMES=16 MOO3_TURNS=200 \
//!   cargo test -p moo3-sim --release --test power_games -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use moo3_core::{EmpireId, Fixed};
use moo3_sim::diplomacy::Stance;
use moo3_sim::events::Events;
use moo3_sim::modifiers::Tag;
use moo3_sim::system::Planet;
use moo3_sim::{
    Command, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules,
};
use new_game::{number, set_up};

const WAYS: [&str; 3] = ["before", "today's", "before, other dice"];

/// Sums by name; printed as they are, or as a mean over a count.
#[derive(Default, Clone)]
struct Sums(BTreeMap<String, (f64, f64)>);

impl Sums {
    fn add(&mut self, name: impl Into<String>, value: f64) {
        let s = self.0.entry(name.into()).or_default();
        s.0 += value;
        s.1 += 1.0;
    }
    fn join(&mut self, o: &Sums) {
        for (k, v) in &o.0 {
            let s = self.0.entry(k.clone()).or_default();
            s.0 += v.0;
            s.1 += v.1;
        }
    }
    fn sum(&self, name: &str) -> f64 {
        self.0.get(name).map_or(0.0, |s| s.0)
    }
}

fn made_up() -> (GalaxyConfig, Vec<u8>) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
    let g = rules.game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    Arc::make_mut(&mut races).power.mods = [4, 2, 1, 100].map(Fixed::from_int);
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    (config, vec![0])
}

fn begun(config: &GalaxyConfig, playable: &[u8], n: u64, past: PastRules) -> GameState {
    let races = config.races.as_ref().unwrap();
    let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let count = number("MOO3_COMPUTERS", 8);
    let mut empires: Vec<_> = moo3_sim::start::computer_races(seed, &[], count, playable)
        .into_iter()
        .map(|race| EmpireSetup {
            name: String::new(),
            controller: Controller::Ai,
            start: Default::default(),
            race,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    moo3_sim::start::by_race(&mut empires, |race| races.start(race));
    GameState::with_empires_by(seed, config, &empires, past)
}

/// Each slot's power as `s` counts it in `edition`, and its place.
fn powers(s: &GameState, edition: Edition) -> Events {
    let mut s = s.clone();
    s.edition = edition;
    let rules = s.races.clone().unwrap();
    let held = s.power_holdings(&rules);
    moo3_sim::events::snapshot(&mut s.events, &rules.power, &held);
    s.events
}

/// How likely an event that strikes the empire at `place` is a good one, in percent, as
/// `moo3_sim::events` rolls it.
fn luck(s: &GameState, place: u8) -> f64 {
    let players = s.empires.iter().filter(|e| e.alive).count() as i64;
    let mult = s.races.as_ref().unwrap().events.pgraph_mult;
    let x = (i64::from(place) * 2 - players - 1) * mult;
    let p = 1000.0 / (x.abs() + 20) as f64;
    if x < 0 {
        p
    } else {
        100.0 - p
    }
}

/// Planets nobody owns where natives live, by star and orbit, and whether a special there
/// changes how they grow and how many there can be.
fn natives(s: &GameState) -> BTreeMap<(usize, u8), (&Planet, [bool; 2])> {
    let systems = s.galaxy.systems.iter().enumerate();
    let all = systems.flat_map(|(i, s)| s.iter().flat_map(|s| &s.planets).map(move |p| (i, p)));
    let wild = all.filter(|(_, p)| p.owner.is_none() && people(p) > 0.0);
    wild.map(|(star, p)| {
        let regions = p.body.regions.iter().flat_map(|r| &r.specials);
        let effects = p.specials.iter().chain(regions).flat_map(|s| &s.effect);
        let tags: Vec<Tag> = effects.map(|e| e.tag).collect();
        let has = |names: [&str; 2]| names.iter().any(|n| tags.contains(&Tag::new(n)));
        let does = [has(["mPopGrow", "StrvRate"]), has(["MaxPop", "MnMaxPop"])];
        ((star, p.orbit), (p, does))
    })
    .collect()
}

fn real(n: Fixed) -> f64 {
    n.raw() as f64 / f64::from(1 << 16)
}

fn people(p: &Planet) -> f64 {
    let n = p.body.regions.iter();
    real(n.fold(Fixed::ZERO, |a, r| a + r.population))
}

fn share(yes: bool) -> f64 {
    f64::from(u8::from(yes))
}

/// The same state counted both ways, and a turn from it by each.
fn compare(s: &GameState, before: PastRules, out: &mut Sums) {
    let [old, new] = [Edition::Original, Edition::V1_3].map(|e| powers(s, e));
    let alive: Vec<EmpireId> = s.empires.iter().filter(|e| e.alive).map(|e| e.id).collect();
    for e in &alive {
        let i = e.0 as usize;
        let (a, b) = (old.ranks[i], new.ranks[i]);
        out.add("state: another place, share", share(a != b));
        out.add("state: two places or more, share", share(a.abs_diff(b) > 1));
        out.add("state: places moved", f64::from(a.abs_diff(b)));
        let moved = (luck(s, a) - luck(s, b)).abs();
        out.add("state: chance of a good event moved, points", moved);
        out.add("state: power before", real(old.power[i]));
        out.add("state: power today", real(new.power[i]));
        if *e == moo3_sim::empire::NEW_ORIONS {
            out.add("state: the New Orions' place before", f64::from(a));
            out.add("state: the New Orions' place today", f64::from(b));
        }
    }
    let first = |ev: &Events| alive.iter().position(|e| ev.ranks[e.0 as usize] == 1);
    out.add(
        "state: another leader, share",
        share(first(&old) != first(&new)),
    );
    // A turn from it, each with its own snapshot, by the same dice.
    let [a, b] = [(old, before), (new, PastRules::default())].map(|(events, past)| {
        let mut s = s.clone();
        s.events.power = events.power;
        s.events.ranks = events.ranks;
        let mut orders = s.advance_by(&[], past).applied;
        // What computers order by the risks of that turn comes in the next.
        let after = s.clone();
        orders.extend(s.advance_by(&[], past).applied);
        (after, orders)
    });
    for r in s.diplomacy.relations.iter().filter(|r| r.contact != 0) {
        for (me, other) in [r.empires, (r.empires.1, r.empires.0)] {
            let risk = |s: &GameState| s.spies.office(me).map_or(0, |o| o.risk[other.0 as usize]);
            let (x, y) = (risk(&a.0), risk(&b.0));
            out.add("turn: spy risk before", x as f64);
            out.add("turn: spy risk today", y as f64);
            out.add("turn: another spy risk, share", share(x != y));
        }
    }
    for (name, way) in [("before", &a), ("today", &b)] {
        let money = way.1.iter().filter_map(|(_, c)| match c {
            Command::IntelligenceBudget { amount } => Some(f64::from(*amount)),
            _ => None,
        });
        out.add(
            format!("two turns: AU ordered for spies {name}"),
            money.sum(),
        );
    }
    let most = a.1.len().max(b.1.len()).max(1) as f64;
    let same = a.1.iter().filter(|o| b.1.contains(o)).count() as f64;
    out.add("two turns: orders that differ, share", 1.0 - same / most);
    // How natives grow in that one turn.
    let (now, old, new) = (natives(s), natives(&a.0), natives(&b.0));
    for (at, (_, [grow, _])) in now.iter().filter(|(_, (_, does))| does[0]) {
        if let (true, Some((p, _)), Some((q, _))) = (*grow, old.get(at), new.get(at)) {
            out.add(
                "turn: growth under growth specials before",
                real(p.moves.growth),
            );
            out.add(
                "turn: growth under growth specials today",
                real(q.moves.growth),
            );
        }
    }
}

/// A whole game: what it came to, and if `first` what [`compare`] finds along it.
fn play(
    mut s: GameState,
    past: PastRules,
    turns: u32,
    dice: Option<u32>,
    first: bool,
) -> [Sums; 2] {
    let every: u32 = number("MOO3_EVERY", 10);
    let (mut out, mut states) = (Sums::default(), Sums::default());
    let mut owners = s.owners_of_planets();
    let mut places = s.events.ranks;
    for turn in 1..=turns {
        if dice == Some(turn) {
            s.seed ^= 0x5851_f42d_4c95_7f2d;
        }
        if first && turn % every == 0 {
            compare(&s, past, &mut states);
        }
        s.advance_by(&[], past);
        // One a planet special started goes by no empire's place, and has no row.
        let rolled = |e: &&moo3_sim::events::Event| e.first && e.row != moo3_sim::events::SPECIAL;
        for e in s.events.active.iter().filter(rolled) {
            let good = s.races.as_ref().unwrap().events.rows[e.row].good;
            let players = s.empires.iter().filter(|e| e.alive).count();
            let upper = usize::from(places[e.empire.0 as usize]) * 2 <= players;
            out.add("events", 1.0);
            out.add("good events", share(good));
            let half = if upper { "stronger" } else { "weaker" };
            out.add(format!("good events, the {half} half"), share(good));
            out.add(format!("bad events, the {half} half"), share(!good));
        }
        let moved = places
            .iter()
            .zip(&s.events.ranks)
            .filter(|(a, b)| a != b)
            .count();
        out.add("changes of place", moved as f64);
        places = s.events.ranks;
        let met = || s.diplomacy.relations.iter().filter(|r| r.contact != 0);
        out.add(
            "pairs at war, a turn",
            met().filter(|r| r.stance == Stance::War).count() as f64 / f64::from(turns),
        );
        let risks = met().flat_map(|r| [r.empires, (r.empires.1, r.empires.0)]);
        let risks = risks.filter_map(|(a, b)| Some(s.spies.office(a)?.risk[b.0 as usize] as f64));
        let risks: Vec<f64> = risks.collect();
        let mean = risks.iter().sum::<f64>() / risks.len().max(1) as f64;
        out.add("spy risk, mean of the turns", mean / f64::from(turns));
        let offices = || s.spies.offices.iter();
        let spies = offices().flat_map(|o| &o.spies).flatten().count() as f64;
        out.add("spies, mean of the turns", spies / f64::from(turns));
        let paid: i64 = offices().map(|o| o.budget).sum();
        out.add("AU for spies, a turn", paid as f64 / f64::from(turns));
        let now = s.owners_of_planets();
        let taken = now
            .iter()
            .filter(|(at, o)| owners.get(at).is_some_and(|x| x != *o))
            .count();
        out.add("planets that went to another empire", taken as f64);
        owners = now;
        if turn == turns / 4 || turn == turns / 2 || turn == turns {
            for (p, [grow, most]) in natives(&s).into_values() {
                let kind = match (grow, most) {
                    (true, _) => "under growth specials",
                    (_, true) => "under room specials",
                    _ => "under neither",
                };
                out.add(format!("natives {kind}, turn {turn:03}"), people(p));
                out.add(format!("planets of natives {kind}, turn {turn:03}"), 1.0);
            }
        }
        if s.victory.over() {
            break;
        }
    }
    let caught: i64 = s.spies.offices.iter().flat_map(|o| &o.caught).sum();
    out.add("spies caught", caught as f64);
    out.add(
        "empires left",
        s.empires.iter().filter(|e| e.alive).count() as f64,
    );
    out.add("planets owned", owners.len() as f64);
    let seats = s
        .empires
        .iter()
        .filter(|e| e.alive && e.id != moo3_sim::empire::NEW_ORIONS);
    let product: Vec<f64> = seats.map(|e| s.gross_product(e.id).0 as f64).collect();
    let all = product.iter().sum::<f64>();
    out.add("product of the empires", all);
    let best = product.iter().copied().fold(0.0, f64::max);
    out.add(
        "share of the largest product, percent",
        100.0 * best / all.max(1.0),
    );
    [out, states]
}

/// What the planets at each empire's home star are like.
fn homes(s: &GameState) -> Vec<Vec<(u8, u8, Fixed)>> {
    let stars = s.empires.iter().filter_map(|e| e.home);
    let systems = stars.filter_map(|h| s.galaxy.systems[h.0 as usize].as_ref());
    let like = |p: &Planet| (p.orbit, p.body.size, p.body.temperature);
    systems
        .map(|s| s.planets.iter().map(like).collect())
        .collect()
}

/// Who has each planet that has an owner.
trait Owners {
    fn owners_of_planets(&self) -> BTreeMap<(usize, u8), EmpireId>;
}

impl Owners for GameState {
    fn owners_of_planets(&self) -> BTreeMap<(usize, u8), EmpireId> {
        let systems = self.galaxy.systems.iter().enumerate();
        let all = systems.flat_map(|(i, s)| s.iter().flat_map(|s| &s.planets).map(move |p| (i, p)));
        all.filter_map(|(i, p)| Some(((i, p.orbit), p.owner?)))
            .collect()
    }
}

#[test]
#[ignore = "measuring tool: run with --ignored --nocapture, with MOO3_INSTALL_DIR for the original's rules"]
fn what_counting_once_does() {
    let (mut config, playable) = if std::env::var_os("MOO3_INSTALL_DIR").is_some() {
        set_up(&std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into()))
    } else {
        println!("made-up rules: these figures say nothing of the game");
        made_up()
    };
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 4u64), number("MOO3_TURNS", 50));
    let from: u64 = number("MOO3_SEED_FROM", 1);
    let dice: u32 = number("MOO3_DICE_FROM", 31);
    let before = PastRules {
        counts_repeat: true,
        ..PastRules::default()
    };
    let done = Mutex::new(vec![[(); 3].map(|()| Sums::default()); games as usize]);
    let states = Mutex::new(Sums::default());
    let other_homes = AtomicU64::new(0);
    let next = AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number("MOO3_THREADS", 4) {
            scope.spawn(|| loop {
                let job = next.fetch_add(1, Ordering::Relaxed);
                if job >= games * 3 {
                    break;
                }
                let (game, way) = (job / 3, (job % 3) as usize);
                let past = [before, PastRules::default(), before][way];
                let s = begun(&config, &playable, from + game, past);
                if way == 1 {
                    let old = begun(&config, &playable, from + game, before);
                    let other = homes(&s) != homes(&old);
                    other_homes.fetch_add(u64::from(other), Ordering::Relaxed);
                }
                let [out, seen] = play(s, past, turns, (way == 2).then_some(dice), way == 0);
                done.lock().unwrap()[game as usize][way] = out;
                states.lock().unwrap().join(&seen);
            });
        }
    });
    println!("{games} seeds from {from}, {turns} turns, other dice from turn {dice}");
    println!(
        "seeds with another home system: {}",
        other_homes.into_inner()
    );
    println!("\nFrom the same states, along the games by the rule before (mean, count):");
    for (name, (sum, n)) in &states.into_inner().unwrap().0 {
        println!("  {name}: {:.3} ({n})", sum / n);
    }
    println!(
        "\nWhole games, a game's mean; then the difference to the first, with twice its error:"
    );
    println!("  {}", WAYS.join(" | "));
    let done = done.into_inner().unwrap();
    let mut names: Vec<&String> = done.iter().flatten().flat_map(|s| s.0.keys()).collect();
    names.sort();
    names.dedup();
    let n = games as f64;
    for name in names {
        let of = |way: usize| -> Vec<f64> { done.iter().map(|g| g[way].sum(name)).collect() };
        let mean = |x: &[f64]| x.iter().sum::<f64>() / n;
        let old = of(0);
        let less = |way: usize| {
            let d: Vec<f64> = of(way).iter().zip(&old).map(|(a, b)| a - b).collect();
            let m = mean(&d);
            let spread = d.iter().map(|x| (x - m).powi(2)).sum::<f64>();
            (m, 2.0 * (spread / (n - 1.0).max(1.0) / n).sqrt())
        };
        let ((t, te), (c, ce)) = (less(1), less(2));
        println!(
            "  {name}: {:.2} | {:.2} | {:.2}; today's {t:+.2} +-{te:.2}, dice {c:+.2} +-{ce:.2}",
            mean(&old),
            mean(&of(1)),
            mean(&of(2))
        );
    }
}

/// Natives on a planet nobody owns, under the multipliers two of the original's specials
/// have (`spPoll` 0.74, `spMicrb` 0.33) and a faster one, by both rules, on made-up rules.
#[test]
#[ignore = "measuring tool: run with --ignored --nocapture"]
fn how_natives_under_growth_specials_grow() {
    use moo3_sim::specials::{outreach, Class, Effect, Extra, Special};
    let (mut config, _) = made_up();
    config.edition = Edition::V1_3;
    let mut s = begun(&config, &[0], 1, PastRules::default());
    for e in &mut s.empires {
        e.controller = Controller::Human;
    }
    let star = s.empires[1].home.unwrap().0 as usize;
    let planets = &mut s.galaxy.systems[star].as_mut().unwrap().planets;
    let mut wild = planets.iter().find(|p| p.owner.is_some()).unwrap().clone();
    planets.retain(|p| p.owner.is_some());
    (wild.orbit, wild.owner) = (19, None);
    wild.specials.clear();
    wild.troops.clear();
    wild.buildings.clear();
    let multipliers = ["1", "0.74", "0.33", "1.5"];
    for (i, r) in wild.body.regions.iter_mut().enumerate() {
        let lived_in = i < multipliers.len();
        r.population = Fixed::from_ratio(i64::from(lived_in), 2).unwrap();
        r.people = lived_in.then_some(moo3_sim::system::People {
            species: 1,
            race: 0,
        });
        r.holder = None;
        r.ecosystem = 0;
        r.specials.clear();
        r.buildings.clear();
        r.areas = Default::default();
        r.area_buildings = Default::default();
        let Some(m) = multipliers.get(i).filter(|m| **m != "1") else {
            continue;
        };
        r.specials.push(Special {
            class: Class::Generic,
            name: Tag::new("spTest"),
            description: Tag::new("spTestD"),
            guard: 0,
            durable: 50,
            outreach: outreach::REGION,
            effect: vec![Effect {
                tag: Tag::new("mPopGrow"),
                op: b'*',
                value: Fixed::parse_decimal(m).unwrap(),
            }],
            discover: Vec::new(),
            flags: [0; 2],
            extra: Extra::None,
        });
    }
    planets.push(wild);
    let before = PastRules {
        counts_repeat: true,
        ..PastRules::default()
    };
    println!(
        "turn: people in a region under x{}",
        multipliers.join(", x")
    );
    for (what, past) in [("before", before), ("today", PastRules::default())] {
        let mut s = s.clone();
        for turn in 1..=100 {
            s.advance_by(&[], past);
            if [1, 10, 25, 50, 100].contains(&turn) {
                let all = natives(&s);
                let p = all[&(star, 19)].0;
                let n: Vec<String> = p.body.regions[..multipliers.len()]
                    .iter()
                    .map(|r| format!("{:.3}", real(r.population)))
                    .collect();
                println!("  {what}, {turn}: {}", n.join(", "));
            }
        }
    }
}
