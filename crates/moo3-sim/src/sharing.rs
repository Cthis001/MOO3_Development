//! Food and minerals shared between an empire's planets (`tAIEmpire`
//! slot 18, `0x6202f0`, run twice from the empire's slot 77 while the
//! galaxy ages: territory slot 19, `0x65dcd0`). See
//! `docs/reverse-engineering/economy-turn.md`, "Sharing food and
//! minerals".
//!
//! In each of the empire's systems, planets short of food take it from
//! planets with some to spare (`tAISystem` slot 19, `0x65cb60`); then
//! planets anywhere in the empire do the same. The first pass feeds
//! people: what arrives fills the planet's shortage, which growth reads.
//! The second pass works the balances out again without the people's
//! needs and shares for industry.
//!
//! Not ported: blockaded systems (system `+0x8c`) keep out of the second
//! step; the port has no blockades. The territory's second list
//! (`+0x58`) is not mapped.

use moo3_core::{EmpireId, Fixed};

use crate::economy::Ledger;
use crate::system::StarSystem;

/// Which good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Good {
    Food,
    Minerals,
}

fn balance(l: &Ledger, g: Good) -> Fixed {
    match g {
        Good::Food => l.bio_balance,
        Good::Minerals => l.mineral_balance,
    }
}

/// Planet slot `0x3b0` or `0x3b8`: give `amount`, or all of a smaller
/// positive balance as a whole number. What is given counts as eaten
/// (first pass) or used (second pass) here.
fn give(l: &mut Ledger, g: Good, amount: Fixed, feeding: bool) -> Fixed {
    let (bal, stock) = match g {
        Good::Food => (&mut l.bio_balance, &mut l.bio_stock),
        Good::Minerals => (&mut l.mineral_balance, &mut l.mineral_stock),
    };
    let given = if *bal >= amount {
        *bal -= amount;
        *stock -= amount;
        amount
    } else if *bal > Fixed::ZERO {
        let all = Fixed::from_int(bal.trunc());
        *bal = Fixed::ZERO;
        *stock -= all;
        all
    } else {
        Fixed::ZERO
    };
    if given > Fixed::ZERO {
        let out = match (g, feeding) {
            (Good::Food, true) => &mut l.bio_eaten,
            (Good::Food, false) => &mut l.bio_used,
            (Good::Minerals, true) => &mut l.minerals_eaten,
            (Good::Minerals, false) => &mut l.minerals_used,
        };
        *out += given;
    }
    given
}

/// Planet slot `0x3ac` or `0x3b4`: take `amount` in. The first pass also
/// fills the shortage, which never goes above 0.
fn receive(l: &mut Ledger, g: Good, amount: Fixed, feeding: bool) {
    let (bal, stock, short) = match g {
        Good::Food => (&mut l.bio_balance, &mut l.bio_stock, &mut l.bio_shortage),
        Good::Minerals => (
            &mut l.mineral_balance,
            &mut l.mineral_stock,
            &mut l.mineral_shortage,
        ),
    };
    *stock += amount;
    *bal += amount;
    if feeding {
        *short += amount;
        if *short > Fixed::ZERO {
            *short = Fixed::ZERO;
        }
    }
}

/// Planet slot `0x5c8` (second pass only): the stock less the people's
/// needs, and the balance that leaves after industry's wants.
fn rebalance(l: &mut Ledger) {
    l.bio_stock -= l.bio_food_needed;
    l.mineral_stock -= l.mineral_food_needed;
    l.bio_balance = l.bio_stock - l.industry_bio_wanted;
    l.mineral_balance = l.mineral_stock - l.industry_minerals_wanted;
}

/// Each planet short of `g` takes from the others in order, as much as
/// each can spare, until it has what it lacks. `short` says whether a
/// balance counts as short; `transfer` is what the move turns an amount
/// into.
fn settle(
    ledgers: &mut [&mut Ledger],
    g: Good,
    feeding: bool,
    short: impl Fn(Fixed) -> bool,
    transfer: impl Fn(Fixed) -> Fixed,
) {
    for p in 0..ledgers.len() {
        let b = balance(ledgers[p], g);
        if !short(b) {
            continue;
        }
        let mut need = -b;
        for q in 0..ledgers.len() {
            if need <= Fixed::ZERO {
                break;
            }
            if q == p {
                continue;
            }
            let spare = balance(ledgers[q], g);
            if spare <= Fixed::ZERO {
                continue;
            }
            let amount = transfer(spare.min(need));
            let given = give(ledgers[q], g, amount, feeding);
            receive(ledgers[p], g, given, feeding);
            need -= given;
        }
    }
}

/// Moving goods inside a system (system slot `0x214`, `0x6daec0`): the
/// amount over 10, through the empire (slot `0x350`, which only counts
/// it), times 10.
fn in_system(amount: Fixed) -> Fixed {
    amount.div_int(10) * Fixed::from_int(10)
}

/// One pass for `empire`: every system in star order, then the empire.
fn pass(systems: &mut [Option<StarSystem>], empire: EmpireId, feeding: bool) {
    let mut far: Vec<(usize, usize)> = Vec::new();
    for (s, system) in systems.iter_mut().enumerate() {
        let Some(system) = system else {
            continue;
        };
        let mut ledgers: Vec<(usize, &mut Ledger)> = system
            .planets
            .iter_mut()
            .enumerate()
            .filter(|(_, p)| p.owner == Some(empire))
            .map(|(i, p)| (i, &mut p.economy))
            .collect();
        if ledgers.is_empty() {
            continue;
        }
        if !feeding {
            for (_, l) in ledgers.iter_mut() {
                rebalance(l);
            }
        }
        let food: Fixed = ledgers
            .iter()
            .fold(Fixed::ZERO, |a, (_, l)| a + l.bio_balance);
        let minerals: Fixed = ledgers
            .iter()
            .fold(Fixed::ZERO, |a, (_, l)| a + l.mineral_balance);
        let mut refs: Vec<&mut Ledger> = ledgers.iter_mut().map(|(_, l)| &mut **l).collect();
        settle(
            &mut refs,
            Good::Food,
            feeding,
            |b| b < Fixed::ZERO,
            in_system,
        );
        settle(
            &mut refs,
            Good::Minerals,
            feeding,
            |b| b.trunc() < 0,
            in_system,
        );
        if food != Fixed::ZERO || minerals != Fixed::ZERO {
            for (i, l) in &ledgers {
                if l.bio_balance != Fixed::ZERO || l.mineral_balance != Fixed::ZERO {
                    far.push((s, *i));
                }
            }
        }
    }
    if far.len() < 2 {
        return;
    }
    // Planets anywhere in the empire. Each listed planet is borrowed once.
    let mut refs: Vec<&mut Ledger> = Vec::with_capacity(far.len());
    let mut rest: &mut [Option<StarSystem>] = systems;
    let mut base = 0;
    let mut k = 0;
    while k < far.len() {
        let s = far[k].0;
        let (_, tail) = std::mem::take(&mut rest).split_at_mut(s - base);
        let (one, after) = tail.split_at_mut(1);
        base = s + 1;
        rest = after;
        let Some(system) = one[0].as_mut() else {
            k += 1;
            continue;
        };
        let wanted: Vec<usize> = far[k..]
            .iter()
            .take_while(|&&(t, _)| t == s)
            .map(|&(_, i)| i)
            .collect();
        k += wanted.len();
        for (i, p) in system.planets.iter_mut().enumerate() {
            if wanted.contains(&i) {
                refs.push(&mut p.economy);
            }
        }
    }
    settle(&mut refs, Good::Food, feeding, |b| b < Fixed::ZERO, |a| a);
    settle(
        &mut refs,
        Good::Minerals,
        feeding,
        |b| b < Fixed::ZERO,
        |a| a,
    );
}

/// Both passes for every empire in `owners`, in order: first to feed
/// people, then for industry.
pub fn share(systems: &mut [Option<StarSystem>], owners: &[EmpireId]) {
    for &e in owners {
        pass(systems, e, true);
        pass(systems, e, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64) -> Fixed {
        Fixed::from_int(n)
    }

    fn ledger(balance: i64) -> Ledger {
        Ledger {
            bio_balance: f(balance),
            bio_stock: f(balance.max(0) + 10),
            bio_shortage: f(balance.min(0)),
            ..Ledger::default()
        }
    }

    #[test]
    fn short_planets_are_fed_from_spare_food() {
        let mut a = ledger(-5);
        let mut b = ledger(3);
        let mut c = ledger(4);
        let mut refs = vec![&mut a, &mut b, &mut c];
        settle(&mut refs, Good::Food, true, |x| x < Fixed::ZERO, |x| x);
        // b gives all 3, c the 2 still lacking.
        assert_eq!(a.bio_balance, f(0));
        assert_eq!(a.bio_shortage, f(0));
        assert_eq!(a.bio_stock, f(15));
        assert_eq!((b.bio_balance, b.bio_eaten), (f(0), f(3)));
        assert_eq!((c.bio_balance, c.bio_eaten), (f(2), f(2)));
    }

    #[test]
    fn industry_pass_counts_use_and_keeps_shortage() {
        let mut a = ledger(-5);
        let mut b = ledger(9);
        let mut refs = vec![&mut a, &mut b];
        settle(&mut refs, Good::Food, false, |x| x < Fixed::ZERO, |x| x);
        assert_eq!(a.bio_balance, f(0));
        assert_eq!(a.bio_shortage, f(-5));
        assert_eq!((b.bio_balance, b.bio_used), (f(4), f(5)));
    }

    #[test]
    fn moves_in_a_system_lose_the_last_raw_digit() {
        assert_eq!(in_system(f(10)), f(10));
        assert_eq!(in_system(f(7)), Fixed::from_raw(458_750));
        assert_eq!(in_system(Fixed::from_raw(19)), Fixed::from_raw(10));
    }

    #[test]
    fn rebalance_takes_needs_then_wants() {
        let mut l = Ledger {
            bio_stock: f(10),
            bio_food_needed: f(4),
            industry_bio_wanted: f(3),
            ..Ledger::default()
        };
        rebalance(&mut l);
        assert_eq!((l.bio_stock, l.bio_balance), (f(6), f(3)));
    }
}
