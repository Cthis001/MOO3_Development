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
//! takes, both empires' places, what the taker got and gave and each thing in it. `MOO3_WORTH_ANEW=1` plays by a
//! planet's value worked out anew, as until network protocol 159.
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
    for (what, items) in ["gives", "asks for"].iter().zip(&m.items) {
        for i in items {
            let value = match i.goods {
                Goods::Planet { star, orbit } => planet_values(s, star, orbit),
                _ => String::new(),
            };
            println!("{name}   {what} {:?}, worth {:?}{value}", i.goods, i.worth);
        }
    }
}

/// A planet's value as its last turn left it, and worked out anew.
fn planet_values(s: &GameState, star: moo3_core::StarId, orbit: u8) -> String {
    use moo3_sim::planet_value::{kept_value, planet_value};
    let at = star.0 as usize;
    let planets = s.galaxy.systems[at].iter().flat_map(|s| &s.planets);
    let Some(p) = planets.clone().find(|p| p.orbit == orbit) else {
        return String::new();
    };
    let anew = planet_value(s, at, p).total();
    format!(", value kept {} anew {anew}", kept_value(s, at, p))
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

/// The rules to compare with: those before any trade was weighed, or with
/// `MOO3_AGAINST=159` those of that protocol, where a planet went by the same share as
/// anything else.
fn against(with: PastRules) -> PastRules {
    let cheap = number("MOO3_AGAINST", 0) == 159;
    PastRules {
        trades_unweighed: !cheap,
        planets_sold_cheaply: true,
        ..with
    }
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
    let with = PastRules {
        worth_anew: number("MOO3_WORTH_ANEW", 0) != 0,
        ..PastRules::default()
    };
    let without = against(with);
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
                let past = [without, with][n % 2];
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

/// What a demand asks for in [`how_large_demands_go`].
const ASKED: [&str; 4] = [
    "the dearest technology",
    "a middling planet",
    "the dearest planet",
    "the three dearest things",
];

fn demanded(s: &GameState, me: EmpireId, of: EmpireId, what: usize) -> Vec<Goods> {
    let mut list: Vec<Item> = exchange::technologies(s, of, me, me, None)
        .into_iter()
        .chain(exchange::planets(s, of, me, me))
        .map(|e| e.0)
        .filter(|i| match what {
            0 => matches!(i.goods, Goods::Tech(_)),
            3 => true,
            _ => matches!(i.goods, Goods::Planet { .. }),
        })
        .collect();
    list.sort_by_key(|i| -i.worth[1]);
    match what {
        1 => list.drain(..list.len() / 2).for_each(drop),
        3 if list.len() < 3 => list.clear(),
        _ => {}
    }
    let many = if what == 3 { 3 } else { 1 };
    list.iter().take(many).map(|i| i.goods).collect()
}

/// Run `work` for every number below `n` on `MOO3_THREADS` threads.
fn share_out(n: usize, work: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number("MOO3_THREADS", 8) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                work(i);
            });
        }
    });
}

/// How computer empires answer large demands at a few relations, by the
/// original's rules and by those of 1.3. In each of `MOO3_GAMES` games, at turns 50,
/// 100 and 150, each of three empires demands something of all it has met. The turn is
/// played, so the demand is read and sours the relation, and the answer then
/// taken with `MOO3_DICE` dice.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn how_large_demands_go() {
    const RELATIONS: [i32; 4] = [0, 60, 120, 200];
    let (mut config, playable) = set_up("D");
    config.edition = Edition::V1_3;
    let (games, dice) = (number("MOO3_GAMES", 4), number("MOO3_DICE", 12u64));
    // Put, accepted, by roll alone, size, relation after.
    let all = Mutex::new([[[[0i64; 5]; 2]; 4]; 4]);
    share_out(games, |game| {
        let mut state = begun(&config, &playable, 1 + game as u64);
        for _ in 0..3 {
            (0..50).for_each(|_| drop(state.advance(&[])));
            let asks = state.empires.iter().filter(|e| e.alive && e.id.0 != 0);
            for me in asks.map(|e| e.id).take(3).collect::<Vec<_>>() {
                for (way, edition) in [Edition::Original, Edition::V1_3].into_iter().enumerate() {
                    for (at, relation) in RELATIONS.into_iter().enumerate() {
                        for what in 0..ASKED.len() {
                            let mut s = state.clone();
                            s.edition = edition;
                            s.empires
                                .iter_mut()
                                .find(|e| e.id == me)
                                .unwrap()
                                .controller = Controller::Human;
                            let mut orders = CommandBuffer::new(Issuer::Empire(me), s.turn);
                            let mut asked = Vec::new();
                            for r in &mut s.diplomacy.relations {
                                let Some(other) = r.other(me) else { continue };
                                if r.contact != 0 && r.stance != Stance::War && other.0 != 0 {
                                    r.relation = relation;
                                    asked.push(other);
                                }
                            }
                            asked.retain(|&to| {
                                let asks = demanded(&s, me, to, what);
                                let some = !asks.is_empty();
                                if some {
                                    orders.push(Command::SendOffer {
                                        to,
                                        kind: d::DEMAND,
                                        emphasis: 3,
                                        gives: Vec::new(),
                                        asks,
                                    });
                                }
                                some
                            });
                            s.advance(&[orders]);
                            s.edition = edition;
                            let mut sum = [0i64; 5];
                            for to in asked {
                                let r = s.diplomacy.relation(me, to).unwrap();
                                let read = &r.side(to).unwrap().read;
                                let Some(i) = read
                                    .iter()
                                    .position(|m| m.kind == d::DEMAND && m.from == me)
                                else {
                                    continue;
                                };
                                let size = d::demand_size(&read[i], s.gross_product(to).0);
                                let place = |e: EmpireId| s.events.ranks[e.0 as usize];
                                let weak = place(me) > place(to) + 2;
                                for die in 0..dice {
                                    let mut s = s.clone();
                                    s.seed ^= die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                                    let yes = moo3_sim::ai::orders(&s, to).iter().any(|c| {
                                        matches!(c, Command::ReplyMessage { to: x, index, status: a, .. }
                                            if *x == me && *index as usize == i && *a == status::ACCEPTED)
                                    });
                                    sum[0] += 1;
                                    sum[1] += i64::from(yes);
                                    sum[2] += i64::from(yes && !weak);
                                }
                                sum[3] += size * dice as i64;
                                sum[4] += i64::from(r.relation) * dice as i64;
                            }
                            let mut all = all.lock().unwrap();
                            for (a, b) in all[what][at][way].iter_mut().zip(sum) {
                                *a += b;
                            }
                        }
                    }
                }
            }
        }
    });
    for (what, rows) in ASKED.iter().zip(all.into_inner().unwrap()) {
        println!("a demand for {what}:");
        for (relation, ways) in RELATIONS.iter().zip(rows) {
            for (way, [put, yes, strong, size, after]) in ["original's", "1.3's"].iter().zip(ways) {
                let n = put.max(1) as f64;
                println!(
                    "  relation {relation}, {way} rules: {put} put, {yes} accepted ({:.1}%), {strong} of them not by a strong empire's mercy; size {:.0}, relation after {:.0}",
                    yes as f64 * 100.0 / n, size as f64 / n, after as f64 / n
                );
            }
        }
    }
}

/// The swap a greedy player puts to `friend`: what brings it most for what costs it
/// least, that the friend may accept at all. `full` is whether a planet counts by
/// its whole worth, or `None` when the friend does not mind what it gets.
fn milk(
    s: &GameState,
    me: EmpireId,
    friend: EmpireId,
    full: Option<bool>,
    planets: bool,
) -> Option<d::Message> {
    let keep = |i: &Item| planets || !matches!(i.goods, Goods::Planet { .. });
    let goods = |a, b| {
        let list = exchange::all_goods(s, a, b, me).into_iter().map(|e| e.0);
        list.filter(keep).collect::<Vec<Item>>()
    };
    let mut theirs: Vec<Item> = goods(friend, me);
    theirs.retain(|i| !matches!(i.goods, Goods::Promise { .. }) && i.worth[1] > 0);
    theirs.sort_by_key(|i| -i.worth[1]);
    let mut mine = goods(me, friend);
    mine.retain(|i| i.worth[1] > 0 && !matches!(i.goods, Goods::Planet { .. }));
    // The cheapest to give for what they bring, and the dearest to the friend.
    mine.sort_by_key(|i| {
        (
            i64::from(i.worth[0]) * 1000 / i64::from(i.worth[1]),
            -i.worth[1],
        )
    });
    let r = s.diplomacy.relation(me, friend)?;
    let product = s.gross_product(friend).0;
    for many in [3, 2, 1] {
        if theirs.len() < many {
            continue;
        }
        for from in 0..theirs.len() - many + 1 {
            let asks = theirs[from..from + many].to_vec();
            for gives in 1..=3.min(mine.len()) {
                for at in 0..mine.len() - gives + 1 {
                    let mut m = d::Message::new(d::EXCHANGE, me, friend, 3, true);
                    m.items = [mine[at..at + gives].to_vec(), asks.clone()];
                    let rules = &s.races.as_ref()?.diplomacy;
                    if full.map_or(true, |f| {
                        exchange::judge(rules, r, &m, product, f).short == 0
                    }) {
                        return Some(m);
                    }
                }
            }
        }
    }
    None
}

/// Whether a close friend can be stripped by uneven swaps. From turn 80 of each game
/// one empire is a person's who gives no order but one swap a turn, the
/// greediest its friend may accept, for `MOO3_TURNS` turns.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn what_a_friend_gives_away() {
    let (mut config, playable) = set_up("D");
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 4), number("MOO3_TURNS", 60u32));
    let without = against(PastRules::default());
    let begun: Vec<Mutex<Option<GameState>>> = (0..games).map(|_| Mutex::new(None)).collect();
    share_out(games, |g| {
        let mut s = begun_at(&config, &playable, g);
        (0..80).for_each(|_| drop(s.advance(&[])));
        *begun[g].lock().unwrap() = Some(s);
    });
    let begun: Vec<GameState> = begun
        .into_iter()
        .map(|m| m.into_inner().unwrap().unwrap())
        .collect();
    // The relation at first, and whether it is held there.
    let ways = [(200, true), (200, false), (120, false)];
    let lines = Mutex::new(Vec::new());
    share_out(games * 3 * ways.len() * 4, |n| {
        let (game, n) = (n % games, n / games);
        let (player, n) = (n % 3, n / 3);
        let ((relation, held), n) = (ways[n % ways.len()], n / ways.len());
        let (with, planets) = (n % 2 == 1, n / 2 == 1);
        let mut s = begun[game].clone();
        let alive = s.empires.iter().filter(|e| e.alive && e.id.0 != 0);
        let Some(me) = alive.map(|e| e.id).nth(player) else {
            return;
        };
        let friend = s.diplomacy.relations.iter().filter_map(|r| {
            let other = r.other(me)?;
            let computer = s.empire(other).is_some_and(|e| e.alive && other.0 != 0);
            (computer && r.contact != 0 && r.stance != Stance::War).then_some(other)
        });
        let Some(friend) = friend.min_by_key(|e| e.0) else {
            return;
        };
        s.empires
            .iter_mut()
            .find(|e| e.id == me)
            .unwrap()
            .controller = Controller::Human;
        s.diplomacy.relation_mut(me, friend).unwrap().relation = relation;
        let owned = |s: &GameState| {
            let all = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
            all.filter(|p| p.owner == Some(friend)).count()
        };
        let knows = |s: &GameState| {
            let t = &s.empire(friend).unwrap().tech;
            (0..t.apps.len()).filter(|&a| exchange::knows(t, a)).count()
        };
        let (planets_then, known) = (owned(&s), knows(&s));
        let product_then = s.gross_product(friend).0;
        let (mut put, mut yes, mut got, mut gave, mut promised) = (0, 0, 0i64, 0i64, 0);
        let (mut lost, mut last, mut silent) = (0, 0, 0);
        let past = if with { PastRules::default() } else { without };
        let full = (!past.trades_unweighed).then_some(!past.planets_sold_cheaply);
        for turn in 0..turns {
            if held {
                if let Some(r) = s.diplomacy.relation_mut(me, friend) {
                    r.relation = relation;
                }
            }
            let Some(at) = s.diplomacy.relation(me, friend).filter(|r| r.contact != 0) else {
                break;
            };
            let war = at.stance == Stance::War;
            let mut orders = CommandBuffer::new(Issuer::Empire(me), s.turn);
            if let Some(m) = milk(&s, me, friend, full, planets).filter(|_| !war) {
                put += 1;
                orders.push(Command::SendOffer {
                    to: friend,
                    kind: d::EXCHANGE,
                    emphasis: 3,
                    gives: m.items[0].iter().map(|i| i.goods).collect(),
                    asks: m.items[1].iter().map(|i| i.goods).collect(),
                });
            } else {
                silent += 1;
            }
            let before = s.diplomacy.clone();
            let report = s.advance_by(&[orders], past);
            for (issuer, order) in &report.applied {
                let Command::ReplyMessage {
                    to,
                    index,
                    status: a,
                    ..
                } = order
                else {
                    continue;
                };
                if *issuer != Issuer::Empire(friend) || *to != me || *a != status::ACCEPTED {
                    continue;
                }
                let side = before.relation(me, friend).and_then(|r| r.side(friend));
                let Some(m) = side.and_then(|x| x.read.get(*index as usize)) else {
                    continue;
                };
                if m.from != me || m.kind != d::EXCHANGE {
                    continue;
                }
                yes += 1;
                last = turn;
                got += worth(&m.items[0], 1);
                gave += worth(&m.items[1], 1);
                let count = |list: &[Item], f: fn(&Goods) -> bool| {
                    list.iter().filter(|i| f(&i.goods)).count()
                };
                promised += count(&m.items[0], |g| matches!(g, Goods::Promise { .. }));
                lost += count(&m.items[1], |g| matches!(g, Goods::Planet { .. }));
            }
            if s.victory.over() || s.empire(friend).is_none_or(|e| !e.alive) {
                break;
            }
        }
        let after = s
            .diplomacy
            .relation(me, friend)
            .map_or(-999, |r| r.relation);
        let line = format!(
            "{} relation {relation}{} with {with} game {game} {}->{}: {put} put, {yes} taken (last turn {last}, none to put {silent}), friend got {got} gave {gave}, promises {promised}, planets given {lost} of {planets_then}, has {}; knows {known} then {}; product {product_then} then {}; relation {after}",
            if planets { "all" } else { "technologies" },
            if held { " held" } else { "" },
            me.0, friend.0, owned(&s), knows(&s), s.gross_product(friend).0,
        );
        lines.lock().unwrap().push(line);
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    lines.iter().for_each(|l| println!("{l}"));
}

/// What becomes of the proposals computer empires read, by the relation: of every kind
/// but gifts and pronouncements, each answered with `MOO3_DICE` dice by today's rules.
/// An empire that rolls "no answer" says so in an order; one that wants a counter-offer
/// and finds nothing to ask for gave none at all until network protocol 167. With
/// `MOO3_AGAINST=167` the games go on by that rule, so the offers are the same as then.
#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn what_gets_no_answer() {
    const BANDS: [(i32, &str); 4] = [
        (i32::MIN, "below 0"),
        (0, "0 to 59"),
        (60, "60 to 119"),
        (120, "120 and above"),
    ];
    const KINDS: [&str; 5] = [
        "peace",
        "treaties",
        "trade agreements",
        "demands",
        "exchanges",
    ];
    const ANSWERS: [&str; 6] = [
        "accepted",
        "refused",
        "counter-offer",
        "put off",
        "no answer rolled",
        "no order at all",
    ];
    let (mut config, playable) = set_up("D");
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 6), number("MOO3_TURNS", 200u32));
    let dice = number("MOO3_DICE", 4u64);
    let past = PastRules {
        silent_without_counter: number("MOO3_AGAINST", 0) == 167,
        ..PastRules::default()
    };
    let all = Mutex::new([[[0u32; 6]; 4]; 5]);
    share_out(games, |game| {
        let mut s = begun_at(&config, &playable, game);
        let mut sum = [[[0u32; 6]; 4]; 5];
        for _ in 0..turns {
            for r in &s.diplomacy.relations {
                for (side, me) in r.sides.iter().zip([r.empires.0, r.empires.1]) {
                    let computer = s.empire(me).is_some_and(|e| e.controller == Controller::Ai);
                    let other = r.other(me).unwrap();
                    let asked = |m: &d::Message| {
                        let told = d::is_pronouncement(m.kind) || m.kind == d::GIFT;
                        !told && m.from == other && m.counter.is_empty()
                    };
                    if !computer || me.0 == 0 || !side.read.iter().any(asked) {
                        continue;
                    }
                    let band = BANDS.iter().rposition(|b| r.relation >= b.0).unwrap();
                    for die in 0..dice {
                        let mut s = s.clone();
                        s.seed ^= die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        let orders = moo3_sim::ai::orders(&s, me);
                        for (i, m) in side.read.iter().enumerate().filter(|x| asked(x.1)) {
                            let kind = match m.kind {
                                16..=20 => 0,
                                21..=24 => 1,
                                25..=30 => 2,
                                d::DEMAND => 3,
                                d::EXCHANGE => 4,
                                _ => continue,
                            };
                            let answer = orders.iter().find_map(|c| match *c {
                                Command::ReplyMessage {
                                    to, index, status, ..
                                } if to == other && index as usize == i => Some(status),
                                Command::CounterMessage { to, index, .. }
                                    if to == other && index as usize == i =>
                                {
                                    Some(status::COUNTER)
                                }
                                _ => None,
                            });
                            let at = match answer {
                                Some(status::ACCEPTED) => 0,
                                Some(status::REFUSED) => 1,
                                Some(status::COUNTER) => 2,
                                Some(status::STALL) => 3,
                                Some(_) => 4,
                                None => 5,
                            };
                            sum[kind][band][at] += 1;
                        }
                    }
                }
            }
            s.advance_by(&[], past);
            if s.victory.over() {
                break;
            }
        }
        let mut all = all.lock().unwrap();
        for (a, b) in all
            .iter_mut()
            .flatten()
            .flatten()
            .zip(sum.iter().flatten().flatten())
        {
            *a += b;
        }
    });
    let all = all.into_inner().unwrap();
    println!("{games} games of {turns} turns, {dice} dice: {ANSWERS:?}");
    for (kind, bands) in KINDS.iter().zip(all) {
        for ((_, band), n) in BANDS.iter().zip(bands) {
            println!(
                "  {kind}, relation {band}: {n:?} of {}",
                n.iter().sum::<u32>()
            );
        }
    }
    for (b, (_, band)) in BANDS.iter().enumerate() {
        let n: [u32; 6] = std::array::from_fn(|a| all.iter().map(|k| k[b][a]).sum());
        println!("  all, relation {band}: {n:?} of {}", n.iter().sum::<u32>());
    }
    let n: [u32; 6] = std::array::from_fn(|a| all.iter().flatten().map(|k| k[a]).sum());
    println!("  all: {n:?} of {}", n.iter().sum::<u32>());
}

fn begun_at(config: &GalaxyConfig, playable: &[u8], game: usize) -> GameState {
    begun(config, playable, 1 + game as u64)
}
