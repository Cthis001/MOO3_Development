//! What computer empires trade for, in games of 1.3 with and without the rules by
//! which they judge a trade (`docs/plans/fair-trades-1.3.md`).
//!
//! A measuring tool, not a test. It plays the same new games both ways and counts
//! the exchanges and demands sent, how they are answered, and what each empire gives
//! away on the whole, by its own reckoning. With `MOO3_BEGGAR=1` the first empire is a
//! person's who gives no other orders, and asks every other each turn for its dearest
//! technology in exchange for the cheapest it has; with 2 it demands it. The same offers
//! are also put to both rules with the same dice, `MOO3_DICE` times. `MOO3_TRACE=1` prints
//! every trade accepted, with the relation, the message's value without what it gives and
//! takes, both empires' places and what the taker got and gave.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_GAMES=8 MOO3_TURNS=200 \
//!   cargo test -p moo3-sim --release --test trade_values -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

#[path = "common/new_game.rs"]
mod new_game;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use moo3_core::EmpireId;
use moo3_sim::diplomacy::{self as d, status, Stance};
use moo3_sim::exchange::{self, Goods, Item};
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer,
    PastRules,
};
use new_game::{number, set_up};

#[derive(Default, Clone)]
struct Count {
    /// Exchanges and demands sent.
    sent: [u32; 2],
    /// Their answers: accepted, refused, countered, left open.
    answers: [[u32; 4]; 2],
    /// The same of peace, treaty and trade offers.
    others: [[u32; 4]; 3],
    /// Counter-offers taken and refused.
    counters: [u32; 2],
    /// Exchanges accepted for less than half of what is given.
    steals: u32,
    /// What those who accepted got and gave, by their own reckoning.
    got: i64,
    gave: i64,
    /// The same of those who made the offer.
    offered: i64,
    gained: i64,
    /// What each game's empires are ahead by all told: the worst and the best.
    worst: i64,
    best: i64,
    wars: u32,
    pairs: u32,
    product: i64,
    technologies: u32,
    /// What the beggar got.
    begged: u32,
    /// The same exchanges and demands put to the original's rules and to those of 1.3,
    /// with the same dice.
    same: [[Same; 2]; 2],
}

#[derive(Default, Clone, Copy)]
struct Same {
    asked: u32,
    yes: u32,
    counters: u32,
    got: i64,
    gave: i64,
}

/// Put what computer empires have read to both rules, `dice` times each.
fn put_to_both(s: &GameState, dice: u64, same: &mut [[Same; 2]; 2]) {
    for r in &s.diplomacy.relations {
        for (side, me) in r.sides.iter().zip([r.empires.0, r.empires.1]) {
            let computer = s.empire(me).is_some_and(|e| e.controller == Controller::Ai);
            let other = r.other(me).unwrap();
            let open = |m: &d::Message| {
                let trade = (d::DEMAND..=d::EXCHANGE).contains(&m.kind);
                trade && m.from == other && m.counter.is_empty()
            };
            if !computer || !side.read.iter().any(open) {
                continue;
            }
            for die in 0..dice {
                let ways = [Edition::Original, Edition::V1_3].into_iter();
                for (way, edition) in ways.enumerate() {
                    let mut s = s.clone();
                    s.edition = edition;
                    s.seed ^= die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    let orders = moo3_sim::ai::orders(&s, me);
                    for (i, m) in side.read.iter().enumerate().filter(|x| open(x.1)) {
                        let n = &mut same[usize::from(m.kind == d::DEMAND)][way];
                        n.asked += 1;
                        for c in &orders {
                            let (to, index, answer) = match c {
                                Command::ReplyMessage {
                                    to, index, status, ..
                                } => (*to, *index, *status),
                                Command::CounterMessage { to, index, .. } => {
                                    (*to, *index, status::COUNTER)
                                }
                                _ => continue,
                            };
                            if to != other || index as usize != i {
                                continue;
                            }
                            n.counters += u32::from(answer == status::COUNTER);
                            if answer == status::ACCEPTED {
                                n.yes += 1;
                                n.got += worth(&m.items[0], 1);
                                n.gave += worth(&m.items[1], 1);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Count {
    fn add(&mut self, o: &Count) {
        let pairs = self.answers.iter_mut().chain(&mut self.others);
        for (a, b) in pairs.zip(o.answers.iter().chain(&o.others)) {
            a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
        }
        for i in 0..2 {
            self.sent[i] += o.sent[i];
            self.counters[i] += o.counters[i];
        }
        self.steals += o.steals;
        self.got += o.got;
        self.gave += o.gave;
        self.offered += o.offered;
        self.gained += o.gained;
        self.worst = self.worst.min(o.worst);
        self.best = self.best.max(o.best);
        self.wars += o.wars;
        self.pairs += o.pairs;
        self.product += o.product;
        self.technologies += o.technologies;
        self.begged += o.begged;
        for (a, b) in self.same.iter_mut().flatten().zip(o.same.iter().flatten()) {
            a.asked += b.asked;
            a.yes += b.yes;
            a.counters += b.counters;
            a.got += b.got;
            a.gave += b.gave;
        }
    }

    fn print(&self, name: &str) {
        println!("{name}:");
        for (i, kind) in ["exchanges", "demands"].iter().enumerate() {
            let sent = self.sent[i];
            println!(
                "  {kind}: sent {sent}, yes/no/counter/open {:?}",
                self.answers[i]
            );
        }
        println!("  peace, treaties, trade agreements: {:?}", self.others);
        println!("  counter-offers taken, refused: {:?}", self.counters);
        println!(
            "  who accepted got {} for {}, under half {} times; who offered got {} for {}",
            self.got, self.gave, self.steals, self.gained, self.offered
        );
        println!("  an empire's balance: {} to {}", self.worst, self.best);
        for (kind, ways) in ["exchanges", "demands"].iter().zip(&self.same) {
            for (way, n) in ["the original's rules", "1.3's"].iter().zip(ways) {
                println!(
                    "  the same {kind} by {way}: {} put, {} taken and {} countered, {} got for {}",
                    n.asked, n.yes, n.counters, n.got, n.gave
                );
            }
        }
        let wars = f64::from(self.wars) / f64::from(self.pairs.max(1));
        println!(
            "  at war {wars:.3} of the time, product {}, technologies {}, begged {}",
            self.product, self.technologies, self.begged
        );
    }
}

fn worth(items: &[Item], who: usize) -> i64 {
    items.iter().map(|i| i64::from(i.worth[who])).sum()
}

fn slot(answer: u8) -> usize {
    match answer {
        status::ACCEPTED => 0,
        status::REFUSED => 1,
        status::COUNTER => 2,
        _ => 3,
    }
}

/// What the beggar sends: for each empire's dearest technology the cheapest it
/// has, or nothing.
fn beg(s: &GameState, me: EmpireId, how: u32) -> CommandBuffer {
    let mut out = CommandBuffer::new(Issuer::Empire(me), s.turn);
    for other in s.empires.iter().filter(|e| e.alive && e.id != me) {
        let met = s.diplomacy.relation(me, other.id);
        if other.id.0 == 0 || !met.is_some_and(|r| r.contact != 0) {
            continue;
        }
        let goods = |from, to| exchange::technologies(s, from, to, me, None);
        let dearest = goods(other.id, me).into_iter().map(|e| e.0);
        let Some(asked) = dearest.max_by_key(|i| i.worth[0]) else {
            continue;
        };
        let cheapest = goods(me, other.id).into_iter().map(|e| e.0);
        let gives: Vec<Goods> = match how {
            1 => cheapest
                .min_by_key(|i| i.worth[0])
                .map(|i| i.goods)
                .into_iter()
                .collect(),
            _ => Vec::new(),
        };
        out.push(Command::SendOffer {
            to: other.id,
            kind: if how == 1 { d::EXCHANGE } else { d::DEMAND },
            emphasis: 3,
            gives,
            asks: vec![asked.goods],
        });
    }
    out
}

/// One accepted trade, by its taker's reckoning.
fn trace(s: &GameState, m: &d::Message, (got, gave): (i64, i64), name: &str) {
    let r = s.diplomacy.relation(m.from, m.to).unwrap();
    let place = |e: EmpireId| s.events.ranks[e.0 as usize];
    println!(
        "{name} turn {} {} {}->{} relation {} value {} places {}/{} product {} got {got} gave {gave}",
        s.turn,
        if m.kind == d::DEMAND { "demand" } else { "exchange" },
        m.from.0,
        m.to.0,
        r.relation,
        d::message_value(r, m),
        place(m.from),
        place(m.to),
        s.gross_product(m.to).0,
    );
}

fn play(mut s: GameState, turns: u32, past: PastRules, beggar: u32, name: &str) -> Count {
    let tracing = number("MOO3_TRACE", 0) != 0;
    let mut c = Count::default();
    let mut ahead: BTreeMap<u32, i64> = BTreeMap::new();
    let first = s.empires[1].id;
    for _ in 0..turns {
        for r in s.diplomacy.relations.iter().filter(|r| r.contact != 0) {
            c.pairs += 1;
            c.wars += u32::from(r.stance == Stance::War);
        }
        put_to_both(&s, number("MOO3_DICE", 4), &mut c.same);
        let orders = (beggar > 0).then(|| beg(&s, first, beggar));
        let before = s.diplomacy.clone();
        let then = tracing.then(|| s.clone());
        let report = s.advance_by(orders.as_slice(), past);
        assert!(
            beggar == 0 || report.rejected.len() < 3,
            "{:?}",
            report.rejected
        );
        for (issuer, order) in &report.applied {
            let Issuer::Empire(me) = *issuer else {
                continue;
            };
            let (to, index, answer) = match order {
                Command::SendOffer { kind, .. } => {
                    match *kind {
                        d::EXCHANGE => c.sent[0] += 1,
                        d::DEMAND => c.sent[1] += 1,
                        _ => {}
                    }
                    continue;
                }
                Command::ReplyMessage {
                    to, index, status, ..
                } => (*to, *index, *status),
                Command::CounterMessage { to, index, .. } => (*to, *index, status::COUNTER),
                _ => continue,
            };
            let side = before.relation(me, to).and_then(|r| r.side(me));
            let Some(m) = side.and_then(|x| x.read.get(index as usize)) else {
                continue;
            };
            let at = slot(answer);
            if m.from == me {
                c.counters[usize::from(answer != status::ACCEPTED)] += 1;
                continue;
            }
            match m.kind {
                16..=20 => c.others[0][at] += 1,
                21..=24 => c.others[1][at] += 1,
                25..=30 => c.others[2][at] += 1,
                d::EXCHANGE => c.answers[0][at] += 1,
                d::DEMAND => c.answers[1][at] += 1,
                _ => {}
            }
            if answer != status::ACCEPTED || !(d::DEMAND..=d::EXCHANGE).contains(&m.kind) {
                continue;
            }
            let [given, asked] = &m.items;
            let (got, gave) = (worth(given, 1), worth(asked, 1));
            let (gained, offered) = (worth(asked, 0), worth(given, 0));
            if let Some(s) = &then {
                trace(s, m, (got, gave), name);
            }
            c.got += got;
            c.gave += gave;
            c.gained += gained;
            c.offered += offered;
            c.steals += u32::from(got * 2 < gave);
            c.begged += u32::from(m.from == first);
            *ahead.entry(me.0).or_default() += got - gave;
            *ahead.entry(m.from.0).or_default() += gained - offered;
        }
        if s.victory.over() {
            break;
        }
    }
    if tracing {
        println!("{name} ahead by {ahead:?}");
    }
    c.worst = ahead.values().copied().min().unwrap_or(0);
    c.best = ahead.values().copied().max().unwrap_or(0);
    for e in s.empires.iter().filter(|e| e.alive && e.id.0 != 0) {
        c.product += s.gross_product(e.id).0;
        let apps = 0..e.tech.apps.len();
        c.technologies += apps.filter(|&a| exchange::knows(&e.tech, a)).count() as u32;
    }
    c
}

fn begun(config: &GalaxyConfig, playable: &[u8], n: u64) -> GameState {
    let races = config.races.as_ref().unwrap();
    let seed = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let count = number("MOO3_COMPUTERS", 7);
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
    let mut state = GameState::with_empires(seed, config, &empires);
    if number("MOO3_BEGGAR", 0) != 0 {
        state.empires[1].controller = Controller::Human;
    }
    state
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn what_trades_are_worth() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (mut config, playable) = set_up(&key);
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 8), number("MOO3_TURNS", 200));
    let (threads, beggar) = (number("MOO3_THREADS", 8), number("MOO3_BEGGAR", 0));
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let without = PastRules {
        trades_unweighed: true,
        ..PastRules::default()
    };
    let (next, all) = (
        AtomicUsize::new(0),
        Mutex::new([(); 2].map(|()| Count::default())),
    );
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                if n >= 2 * games {
                    break;
                }
                let state = begun(&config, &playable, first + n as u64 / 2);
                let past = [without, PastRules::default()][n % 2];
                let name = format!("game {} {}", n / 2, ["without", "with"][n % 2]);
                let count = play(state, turns, past, beggar, &name);
                all.lock().unwrap()[n % 2].add(&count);
            });
        }
    });
    println!("{games} games of {turns} turns, galaxy {key}");
    let all = all.into_inner().unwrap();
    all[0].print("1.3 without the new rules");
    all[1].print("1.3 with them");
}
