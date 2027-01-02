//! What sanctions, embargoes and open borders do to trade in whole games of 1.3, and how
//! often computer empires use and end them (`docs/plans/sanctions-trade-1.3.md` and
//! `docs/plans/ending-sanctions-1.3.md`).
//!
//! A measuring tool, not a test. It plays the same new games by today's rules and by those
//! before a change (`MOO3_BEFORE=169` for the one that made them count, else the one that
//! lets computers end them), and counts what is pronounced, promised and in force. Every
//! `MOO3_EVERY` turns it also plays the next turn again from the same state with other
//! relations: as they are without any of the three, then with every two empires in contact
//! under sanctions, an embargo or an open border, by today's rule.
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_GAMES=8 MOO3_TURNS=200 \
//!   cargo test -p moo3-sim --release --test sanction_games -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

#[path = "common/new_game.rs"]
mod new_game;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use moo3_core::Fixed;
use moo3_data::modifier::Op;
use moo3_sim::diplomacy::{self as d, Message, Rolled, Stance};
use moo3_sim::exchange::Goods;
use moo3_sim::modifiers::Tag;
use moo3_sim::{
    Command, Controller, Edition, EmpireSetup, GalaxyConfig, GameState, Issuer, PastRules,
};
use new_game::{number, set_up};

const CASES: [&str; 5] = [
    "as it is",
    "none of the three",
    "sanctions between all",
    "an embargo between all",
    "an open border between all",
];
/// Kinds of message counted as sent.
const SENT: [(u8, &str); 8] = [
    (d::IMPOSE_SANCTIONS, "sanctions"),
    (d::SANCTIONS_TO_EMBARGO, "raised to an embargo"),
    (d::IMPOSE_EMBARGO, "embargo"),
    (d::END_SANCTIONS, "sanctions ended"),
    (d::EASE_EMBARGO, "embargo eased"),
    (d::END_EMBARGO, "embargo ended"),
    (d::ECONOMIC_TRADE, "economic agreement proposed"),
    (d::OPEN_BORDER_TRADE, "open border proposed"),
];

#[derive(Default, Clone)]
struct Count {
    sent: [u32; 8],
    /// Promises to end an embargo or sanctions between the two: put in offers, and kept by an
    /// empire that had them, or had none.
    promised: u32,
    kept: [u32; 2],
    /// Turns of pairs in contact: all, at war, under sanctions, under an embargo, with an
    /// economic agreement, with an open border, and both of these.
    pairs: [u64; 7],
    /// AU over all turns and empires: what ports and agreements brought.
    ports: i64,
    agreements: i64,
    /// The sampled turns, by case: ports, then agreements.
    cases: [[i64; 2]; 5],
    /// The sampled turns' empires that are in one of the three: their ports as it is and without.
    touched: [i64; 2],
    product: i64,
    money: i64,
    /// Turns of an empire's sanctions, then of its embargo, by the relation of the two: 17
    /// steps of 25 from -200. The third and fourth are those with a treaty or agreement.
    relations: [[u64; 17]; 4],
    /// Each time an empire had sanctions or an embargo on another without a break: how
    /// long, the best relation meanwhile, and whether it was over before the game.
    spells: Vec<(u32, i32, bool)>,
}

impl Count {
    fn add(&mut self, o: &Count) {
        let sum = |a: &mut [i64], b: &[i64]| a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
        for (a, b) in self.sent.iter_mut().zip(o.sent) {
            *a += b;
        }
        for (a, b) in self.pairs.iter_mut().zip(o.pairs) {
            *a += b;
        }
        self.promised += o.promised;
        self.kept[0] += o.kept[0];
        self.kept[1] += o.kept[1];
        for (a, b) in self.cases.iter_mut().zip(&o.cases) {
            sum(a, b);
        }
        sum(&mut self.touched, &o.touched);
        self.ports += o.ports;
        self.agreements += o.agreements;
        self.product += o.product;
        self.money += o.money;
        for (a, b) in self
            .relations
            .iter_mut()
            .flatten()
            .zip(o.relations.iter().flatten())
        {
            *a += b;
        }
        self.spells.extend(&o.spells);
    }

    fn print(&self, name: &str) {
        println!("{name}:");
        for ((_, what), n) in SENT.iter().zip(self.sent) {
            println!("  {what}: {n}");
        }
        println!(
            "  promises to end: {} offered or asked, kept by one that had them {}, that had none {}",
            self.promised, self.kept[0], self.kept[1]
        );
        let all = self.pairs[0].max(1) as f64;
        let part = |i: usize| 100.0 * self.pairs[i] as f64 / all;
        println!(
            "  pair turns {}: war {:.2}%, sanctions {:.2}%, embargo {:.2}%, economic {:.2}%, open border {:.2}%, both {:.2}%",
            self.pairs[0], part(1), part(2), part(3), part(4), part(5), part(6)
        );
        println!(
            "  ports {} AU, agreements {} AU, last product {}, last treasuries {}",
            self.ports, self.agreements, self.product, self.money
        );
        for (what, n) in [
            "sanctions",
            "embargo",
            "sanctions, friends",
            "embargo, friends",
        ]
        .iter()
        .zip(&self.relations)
        {
            println!("  turns under {what} by relation, from -200 in steps of 25: {n:?}");
        }
        let n = self.spells.len().max(1) as f64;
        let over = self.spells.iter().filter(|x| x.2).count();
        let turns: u32 = self.spells.iter().map(|x| x.0).sum();
        println!(
            "  spells {}, over {over}, {:.1} turns each; best relation at least:",
            self.spells.len(),
            f64::from(turns) / n
        );
        for least in [-110, -87, -62, -50, -37, -25, -13, 0, 14, 38, 62] {
            let m = self.spells.iter().filter(|x| x.1 >= least).count();
            println!("    {least}: {:.1}%", 100.0 * m as f64 / n);
        }
        let free = self.cases[1];
        for (case, n) in CASES.iter().zip(&self.cases) {
            let of = |i: usize| 100.0 * n[i] as f64 / (free[i].max(1)) as f64;
            println!(
                "  sampled, {case}: ports {} ({:.1}%), agreements {} ({:.1}%)",
                n[0],
                of(0),
                n[1],
                of(1)
            );
        }
        println!(
            "  sampled, empires touched: ports {} as it is, {} without",
            self.touched[0], self.touched[1]
        );
    }
}

fn held(r: &d::Relation, kind: u8) -> bool {
    r.trade.iter().any(|m| m.kind == kind)
}

fn touched(r: &d::Relation) -> bool {
    let punished = [r.empires.0, r.empires.1].map(|e| r.punishment(e));
    r.contact != 0 && (punished.iter().any(Option::is_some) || held(r, d::OPEN_BORDER_TRADE))
}

/// The same state with what `case` says between every two empires in contact.
fn with(s: &GameState, case: usize) -> GameState {
    let mut s = s.clone();
    if case == 0 {
        return s;
    }
    let message = |kind, (from, to), share: &str| {
        let mut m = Message::new(kind, from, to, 3, true);
        m.status = d::status::DONE;
        m.mods = vec![Vec::new(); 4];
        m.mods[3].push(Rolled {
            tag: Tag::new("TradeAmt"),
            op: Op::Mul,
            value: Fixed::parse_decimal(share).unwrap(),
        });
        m
    };
    for r in s.diplomacy.relations.iter_mut().filter(|r| r.contact != 0) {
        r.pronouncements
            .retain(|m| !(d::IMPOSE_SANCTIONS..=d::IMPOSE_EMBARGO).contains(&m.kind));
        r.trade.retain(|m| m.kind != d::OPEN_BORDER_TRADE);
        for side in &mut r.sides {
            side.flags &= !(d::SANCTIONS | d::EMBARGO);
        }
        match case {
            2 | 3 => {
                let (kind, flag, share) = [
                    (d::IMPOSE_SANCTIONS, d::SANCTIONS, "0.6"),
                    (d::IMPOSE_EMBARGO, d::EMBARGO, "0.1"),
                ][case - 2];
                r.sides[0].flags |= flag;
                r.pronouncements.push(message(kind, r.empires, share));
            }
            4 => {
                let border = message(d::OPEN_BORDER_TRADE, r.empires, "1.3");
                r.trade.push(border);
                // It counts beside an economic agreement only.
                if !held(r, d::ECONOMIC_TRADE) {
                    let mut m = message(d::ECONOMIC_TRADE, r.empires, "1");
                    m.size = 0;
                    r.trade.push(m);
                }
            }
            _ => {}
        }
    }
    s
}

fn play(mut s: GameState, turns: u32, past: PastRules) -> Count {
    let every: u32 = number("MOO3_EVERY", 10);
    let mut c = Count::default();
    let mut spells = std::collections::BTreeMap::new();
    for turn in 0..turns {
        for r in &s.diplomacy.relations {
            for (by, of) in [r.empires, (r.empires.1, r.empires.0)] {
                let alive = |e| s.empire(e).is_some_and(|e| e.alive);
                let now = r.punishment(by).filter(|_| alive(by) && alive(of));
                let Some(kind) = now else {
                    if let Some((turns, best)) = spells.remove(&(by, of)) {
                        c.spells.push((turns, best, true));
                    }
                    continue;
                };
                let spell = spells.entry((by, of)).or_insert((0, i32::MIN));
                *spell = (spell.0 + 1, spell.1.max(r.relation));
                let step = ((r.relation + 200) / 25).clamp(0, 16) as usize;
                let embargo = usize::from(kind == d::IMPOSE_EMBARGO);
                c.relations[embargo][step] += 1;
                if r.stance == Stance::Treaty {
                    c.relations[2 + embargo][step] += 1;
                }
            }
        }
        for r in s.diplomacy.relations.iter().filter(|r| r.contact != 0) {
            let punished = [r.empires.0, r.empires.1].map(|e| r.punishment(e));
            let has = |k| punished.contains(&Some(k));
            let (economic, border) = (held(r, d::ECONOMIC_TRADE), held(r, d::OPEN_BORDER_TRADE));
            let now = [
                true,
                r.stance == Stance::War,
                has(d::IMPOSE_SANCTIONS),
                has(d::IMPOSE_EMBARGO),
                economic,
                border,
                economic && border,
            ];
            for (n, now) in c.pairs.iter_mut().zip(now) {
                *n += u64::from(now);
            }
        }
        if turn % every == every - 1 {
            let relations = s.diplomacy.relations.iter().filter(|r| touched(r));
            let few: Vec<_> = relations.flat_map(|r| [r.empires.0, r.empires.1]).collect();
            for case in 0..CASES.len() {
                let mut s = with(&s, case);
                s.advance(&[]);
                for e in s.empires.iter().filter(|e| e.alive) {
                    c.cases[case][0] += e.ledger.trade;
                    c.cases[case][1] += e.trade_income;
                    if case < 2 && few.contains(&e.id) {
                        c.touched[case] += e.ledger.trade;
                    }
                }
            }
        }
        let before = s.diplomacy.clone();
        let report = s.advance_by(&[], past);
        for (issuer, order) in &report.applied {
            let Issuer::Empire(me) = *issuer else {
                continue;
            };
            let end = |g: &Goods| match *g {
                Goods::Promise {
                    kind,
                    against: None,
                } => (d::END_EMBARGO..=d::END_SANCTIONS).contains(&kind),
                _ => false,
            };
            match order {
                Command::SendMessage { kind, .. } => {
                    if let Some(i) = SENT.iter().position(|x| x.0 == *kind) {
                        c.sent[i] += 1;
                    }
                }
                Command::SendOffer { gives, asks, .. } => {
                    c.promised += gives.iter().chain(asks).filter(|g| end(g)).count() as u32;
                }
                Command::ReplyMessage {
                    to,
                    index,
                    status: d::status::ACCEPTED,
                    ..
                } => {
                    let r = before.relation(me, *to).unwrap();
                    let Some(m) = r.side(me).and_then(|x| x.read.get(*index as usize)) else {
                        continue;
                    };
                    // The sender gives the first list and its receiver the second.
                    for (items, giver) in m.items.iter().zip([m.from, m.to]) {
                        let n = items.iter().filter(|i| end(&i.goods)).count() as u32;
                        c.kept[usize::from(r.punishment(giver).is_none())] += n;
                    }
                }
                _ => {}
            }
        }
        for e in s.empires.iter().filter(|e| e.alive) {
            c.ports += e.ledger.trade;
            c.agreements += e.trade_income;
        }
        if s.victory.over() {
            break;
        }
    }
    c.spells
        .extend(spells.into_values().map(|(n, best)| (n, best, false)));
    for e in s.empires.iter().filter(|e| e.alive && e.id.0 != 0) {
        c.product += s.gross_product(e.id).0;
        c.money += e.treasury;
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
    GameState::with_empires(seed, config, &empires)
}

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR; run with --ignored --nocapture"]
fn what_sanctions_do() {
    let key = std::env::var("MOO3_GALAXY").unwrap_or_else(|_| "D".into());
    let (mut config, playable) = set_up(&key);
    config.edition = Edition::V1_3;
    let (games, turns) = (number("MOO3_GAMES", 8u64), number("MOO3_TURNS", 200));
    let first: u64 = number("MOO3_SEED_FROM", 1);
    let before = PastRules {
        sanctions_spare_trade: number("MOO3_BEFORE", 0u32) == 169,
        punishments_last: true,
        ..PastRules::default()
    };
    let each = Mutex::new(vec![[[0i64; 3]; 2]; games as usize]);
    let all = Mutex::new([Count::default(), Count::default()]);
    let next = AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..number("MOO3_THREADS", 4) {
            scope.spawn(|| loop {
                let job = next.fetch_add(1, Ordering::Relaxed);
                if job >= games * 2 {
                    break;
                }
                let way = (job % 2) as usize;
                let past = [before, PastRules::default()][way];
                let c = play(begun(&config, &playable, first + job / 2), turns, past);
                each.lock().unwrap()[(job / 2) as usize][way] = [c.ports, c.agreements, c.product];
                all.lock().unwrap()[way].add(&c);
            });
        }
    });
    let all = all.into_inner().unwrap();
    println!("{games} games of {turns} turns");
    // How much today's rule brings of what the one before does, game by game: by how far
    // these lie apart one can tell what is chance.
    let each = each.into_inner().unwrap();
    for (i, what) in ["ports", "agreements", "last product"].iter().enumerate() {
        let part = |g: &[[i64; 3]; 2]| (g[1][i].max(1) as f64 / g[0][i].max(1) as f64).ln();
        let logs: Vec<f64> = each.iter().map(part).collect();
        let n = logs.len() as f64;
        let mean = logs.iter().sum::<f64>() / n;
        let spread = logs.iter().map(|x| (x - mean).powi(2)).sum::<f64>();
        let error = (spread / (n - 1.0).max(1.0) / n).sqrt();
        let (least, most) = ((mean - 2.0 * error).exp(), (mean + 2.0 * error).exp());
        println!(
            "{what}, today's over before: {:.1}% ({:.1}% to {:.1}%); {:.2?}",
            100.0 * mean.exp(),
            100.0 * least,
            100.0 * most,
            logs.iter().map(|x| x.exp()).collect::<Vec<_>>()
        );
    }
    all[0].print("by the rule before");
    all[1].print("by today's");
}
