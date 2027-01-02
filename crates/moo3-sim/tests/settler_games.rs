//! What counting the ships sent properly changes in whole games of 1.3
//! (`docs/plans/count-settlers-1.3.md`).
//!
//! A measuring tool, not a test. It plays every seed three times: by the rule of protocol
//! 175, by today's, and by the older one with other dice from turn `MOO3_DICE_FROM` on,
//! which shows what chance alone does. Only computers play.
//!
//! Without `MOO3_INSTALL_DIR` it plays moo3-data's made-up rules, which say little of the
//! real game.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_GAMES=8 MOO3_TURNS=150 \
//!   cargo test -p moo3-sim --release --test settler_games -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use moo3_core::{EmpireId, Fixed};
use moo3_sim::diplomacy::Stance;
use moo3_sim::reports::kind;
use moo3_sim::{
    Command, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules,
};
use new_game::{number, set_up};

const WAYS: [&str; 3] = ["before", "today's", "before, other dice"];

type Sums = BTreeMap<String, f64>;

fn made_up() -> (GalaxyConfig, Vec<u8>) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
    let g = g.game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&g, &Default::default()))),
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

/// Who has each planet that has an owner.
fn owners(s: &GameState) -> BTreeMap<(usize, u8), EmpireId> {
    let systems = s.galaxy.systems.iter().enumerate();
    let all = systems.flat_map(|(i, s)| s.iter().flat_map(|s| &s.planets).map(move |p| (i, p)));
    all.filter_map(|(i, p)| Some(((i, p.orbit), p.owner?)))
        .collect()
}

/// The colony and outpost ships there are.
fn settlers(s: &GameState) -> std::collections::BTreeSet<u32> {
    let design = |x: &&moo3_sim::fleet::Ship| {
        let e = s.empire(x.owner)?;
        e.designs.get(usize::from(x.design))
    };
    let all = s.fleets.ships.iter().filter(|x| !x.gone);
    all.filter(|x| design(x).is_some_and(|d| d.colony_pods + d.outpost_pods > 0))
        .map(|x| x.id.0)
        .collect()
}

/// A whole game: what it came to.
fn play(mut s: GameState, past: PastRules, turns: u32, dice: Option<u32>) -> Sums {
    let mut out = Sums::new();
    let mut add = |name: String, n: f64| *out.entry(name).or_default() += n;
    let (mut had, mut ships) = (owners(&s), settlers(&s));
    for turn in 1..=turns {
        if dice == Some(turn) {
            s.seed ^= 0x5851_f42d_4c95_7f2d;
        }
        let report = s.advance_by(&[], past);
        for (_, c) in &report.applied {
            match c {
                Command::Colonize { .. }
                | Command::FormColonyTaskForce { .. }
                | Command::SettleInSystem { .. } => add("orders to settle".into(), 1.0),
                Command::FormTransport { units, .. } => {
                    add("transport task forces formed".into(), 1.0);
                    add("units sent".into(), units.len() as f64);
                }
                _ => {}
            }
        }
        // What was lost besides the ships that landed.
        let now = settlers(&s);
        let gone = ships.difference(&now).count() as f64;
        let told = |k| report.reports.iter().filter(|r| r.kind == k).count() as f64;
        let landed = told(kind::COLONY_SHIP_LANDED);
        add("colony ships landed".into(), landed);
        add("settler ships gone, outposts set up too".into(), gone);
        add("of them not landed colonies".into(), gone - landed);
        ships = now;
        let now = owners(&s);
        for (at, o) in &now {
            match had.get(at) {
                None => add("colonies founded".into(), 1.0),
                Some(x) if x != o => add("planets that went to another empire".into(), 1.0),
                _ => {}
            }
        }
        let lost = had.keys().filter(|at| !now.contains_key(at)).count();
        add("colonies that died out".into(), lost as f64);
        had = now;
        let wars = s.diplomacy.relations.iter();
        let wars = wars.filter(|r| r.contact != 0 && r.stance == Stance::War);
        add(
            "pairs at war, a turn".into(),
            wars.count() as f64 / f64::from(turns),
        );
        if [turns / 4, turns / 2, turns * 3 / 4, turns].contains(&turn) {
            add(format!("planets owned, turn {turn:03}"), had.len() as f64);
        }
        if s.victory.over() {
            break;
        }
    }
    let alive = s.empires.iter().filter(|e| e.alive).count();
    add("empires left".into(), alive as f64);
    let people = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
    let people = people.filter(|p| p.owner.is_some());
    let people = people
        .flat_map(|p| &p.body.regions)
        .fold(Fixed::ZERO, |a, r| a + r.population);
    add("people of the empires".into(), people.round() as f64);
    out
}

#[test]
#[ignore = "measuring tool: run with --ignored --nocapture, with MOO3_INSTALL_DIR for the original's rules"]
fn what_counting_settlers_does() {
    let (mut config, playable) = if std::env::var_os("MOO3_INSTALL_DIR").is_some() {
        set_up(&std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into()))
    } else {
        println!("made-up rules: these figures say little of the game");
        made_up()
    };
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 4u64), number("MOO3_TURNS", 100));
    let from: u64 = number("MOO3_SEED_FROM", 1);
    let dice: u32 = number("MOO3_DICE_FROM", 11);
    let before = PastRules {
        settlers_miscounted: true,
        ..PastRules::default()
    };
    let done = Mutex::new(vec![[(); 3].map(|()| Sums::new()); games as usize]);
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
                let out = play(s, past, turns, (way == 2).then_some(dice));
                done.lock().unwrap()[game as usize][way] = out;
            });
        }
    });
    println!("{games} seeds from {from}, {turns} turns, other dice from turn {dice}");
    println!("A game's mean; then the difference to the first, with twice its error:");
    println!("  {}", WAYS.join(" | "));
    let done = done.into_inner().unwrap();
    let mut names: Vec<&String> = done.iter().flatten().flat_map(|s| s.keys()).collect();
    names.sort();
    names.dedup();
    let n = games as f64;
    for name in names {
        let get = |s: &Sums| s.get(name).copied().unwrap_or(0.0);
        let of = |way: usize| -> Vec<f64> { done.iter().map(|g| get(&g[way])).collect() };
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
