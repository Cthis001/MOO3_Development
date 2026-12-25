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
//! Blockaded systems keep out of the second step ([`crate::blockade`]).
//! Not ported: the territory's second list (`+0x58`) is not mapped.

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

/// The systems an empire holds and its planets in each, in the order it
/// gained them: `(star, orbits)`.
pub type Holdings = [(u32, Vec<u8>)];

/// Brings `holdings` up to date with who owns what: planets `empire` no
/// longer owns leave, keeping the others' order, and planets it now owns
/// join at the end of their system's list, a new system at the end of the
/// empire's. The original adds a planet to its system (`tSystemImp`) when
/// the empire gains it; planets gained in one turn join here in map order.
pub fn hold(holdings: &mut Vec<(u32, Vec<u8>)>, empire: EmpireId, systems: &[Option<StarSystem>]) {
    let owned = |star: u32, orbit: u8| {
        systems
            .get(star as usize)
            .and_then(Option::as_ref)
            .is_some_and(|s| {
                s.planets
                    .iter()
                    .any(|p| p.orbit == orbit && p.owner == Some(empire))
            })
    };
    for (star, orbits) in holdings.iter_mut() {
        orbits.retain(|&o| owned(*star, o));
    }
    holdings.retain(|(_, orbits)| !orbits.is_empty());
    for (s, system) in systems.iter().enumerate() {
        let Some(system) = system else {
            continue;
        };
        let star = s as u32;
        for p in system.planets.iter().filter(|p| p.owner == Some(empire)) {
            match holdings.iter_mut().find(|(t, _)| *t == star) {
                Some((_, orbits)) => {
                    if !orbits.contains(&p.orbit) {
                        orbits.push(p.orbit);
                    }
                }
                None => holdings.push((star, vec![p.orbit])),
            }
        }
    }
}

/// Where a planet comes in the order the empire gained its planets, last if
/// it has not got it.
pub(crate) fn place(holdings: &Holdings, star: u32, orbit: u8) -> (usize, usize) {
    let system = holdings.iter().position(|h| h.0 == star);
    let planet = system.and_then(|i| holdings[i].1.iter().position(|&o| o == orbit));
    (system.unwrap_or(usize::MAX), planet.unwrap_or(usize::MAX))
}

/// One pass for `empire`: every system in the order it gained them, its
/// planets in the same order, then the empire.
fn pass(systems: &mut [Option<StarSystem>], empire: EmpireId, holdings: &Holdings, feeding: bool) {
    let mut far: Vec<(usize, usize)> = Vec::new();
    for (star, orbits) in holdings {
        let s = *star as usize;
        let Some(system) = systems.get_mut(s).and_then(Option::as_mut) else {
            continue;
        };
        let at: Vec<usize> = orbits
            .iter()
            .filter_map(|&o| {
                system
                    .planets
                    .iter()
                    .position(|p| p.orbit == o && p.owner == Some(empire))
            })
            .collect();
        if at.is_empty() {
            continue;
        }
        let mut ledgers: Vec<Ledger> = at.iter().map(|&i| system.planets[i].economy).collect();
        if !feeding {
            for l in ledgers.iter_mut() {
                rebalance(l);
            }
        }
        let open = !system.blockaded.contains(&empire);
        let food: Fixed = ledgers.iter().fold(Fixed::ZERO, |a, l| a + l.bio_balance);
        let minerals: Fixed = ledgers
            .iter()
            .fold(Fixed::ZERO, |a, l| a + l.mineral_balance);
        {
            let mut refs: Vec<&mut Ledger> = ledgers.iter_mut().collect();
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
        }
        for (&i, l) in at.iter().zip(&ledgers) {
            system.planets[i].economy = *l;
        }
        if open && (food != Fixed::ZERO || minerals != Fixed::ZERO) {
            for (&i, l) in at.iter().zip(&ledgers) {
                if l.bio_balance != Fixed::ZERO || l.mineral_balance != Fixed::ZERO {
                    far.push((s, i));
                }
            }
        }
    }
    if far.len() < 2 {
        return;
    }
    // Planets anywhere in the empire, in the same order.
    let ledger = |systems: &[Option<StarSystem>], &(s, i): &(usize, usize)| {
        systems
            .get(s)
            .and_then(Option::as_ref)
            .and_then(|sys| sys.planets.get(i))
            .map_or_else(Ledger::default, |p| p.economy)
    };
    let mut ledgers: Vec<Ledger> = far.iter().map(|at| ledger(systems, at)).collect();
    {
        let mut refs: Vec<&mut Ledger> = ledgers.iter_mut().collect();
        settle(&mut refs, Good::Food, feeding, |b| b < Fixed::ZERO, |a| a);
        settle(
            &mut refs,
            Good::Minerals,
            feeding,
            |b| b < Fixed::ZERO,
            |a| a,
        );
    }
    for (&(s, i), l) in far.iter().zip(ledgers) {
        if let Some(p) = systems
            .get_mut(s)
            .and_then(Option::as_mut)
            .and_then(|sys| sys.planets.get_mut(i))
        {
            p.economy = l;
        }
    }
}

/// Both passes for every empire in `owners`, in order: first to feed
/// people, then for industry. Each empire comes with its holdings
/// ([`hold`]).
pub fn share(systems: &mut [Option<StarSystem>], owners: &[(EmpireId, &Holdings)]) {
    for &(e, holdings) in owners {
        pass(systems, e, holdings, true);
        pass(systems, e, holdings, false);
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
    fn holdings_keep_the_order_planets_were_gained() {
        use crate::system::{Planet, StarInfo};
        let e = EmpireId(1);
        let planets: Vec<Planet> = (1..=4)
            .map(|orbit| Planet {
                orbit,
                owner: (orbit != 3).then_some(e),
                ..crate::planet_buildings::tests::planet(Vec::new())
            })
            .collect();
        let star = StarInfo {
            luminosity_class: "V".into(),
            spectral: "G2".into(),
            temperature: 5800,
            luminosity: Fixed::ONE,
            mass: Fixed::ONE,
            radius: Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        let mut systems = vec![
            None,
            Some(StarSystem {
                star,
                planets,
                blockaded: Vec::new(),
                old_claims: Vec::new(),
            }),
        ];
        // The homeworld at orbit 4 came first, then orbit 1.
        let mut holdings = vec![(1, vec![4, 1])];
        hold(&mut holdings, e, &systems);
        assert_eq!(holdings, vec![(1, vec![4, 1, 2])]);
        // Orbit 1 is lost and orbit 3 gained.
        if let Some(s) = systems[1].as_mut() {
            s.planets[0].owner = None;
            s.planets[2].owner = Some(e);
        }
        hold(&mut holdings, e, &systems);
        assert_eq!(holdings, vec![(1, vec![4, 2, 3])]);
        // Minerals go to the homeworld's factories first.
        for (i, p) in systems[1]
            .iter_mut()
            .flat_map(|s| s.planets.iter_mut())
            .enumerate()
        {
            p.economy = Ledger {
                mineral_stock: f(5),
                mineral_balance: if i == 1 { f(4) } else { f(-3) },
                ..Ledger::default()
            };
        }
        pass(&mut systems, e, &holdings, true);
        let balance = |i: usize| {
            systems[1]
                .as_ref()
                .map_or(Fixed::ZERO, |s| s.planets[i].economy.mineral_balance)
        };
        // The homeworld (orbit 4) is served before orbit 3, though orbit
        // 3 comes first on the map.
        assert!(balance(3).trunc() >= 0, "{}", balance(3));
        assert!(balance(2) < f(-1), "{}", balance(2));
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

    /// A blockaded system neither gives to nor takes from the others.
    #[test]
    fn a_blockade_keeps_goods_in_the_system() {
        use crate::system::{Planet, StarInfo};
        let e = EmpireId(1);
        let star = || StarInfo {
            luminosity_class: "V".into(),
            spectral: "G2".into(),
            temperature: 5800,
            luminosity: Fixed::ONE,
            mass: Fixed::ONE,
            radius: Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        let system = |balance: i64, blockaded: Vec<EmpireId>| {
            Some(StarSystem {
                star: star(),
                planets: vec![Planet {
                    orbit: 1,
                    owner: Some(e),
                    economy: ledger(balance),
                    ..crate::planet_buildings::tests::planet(Vec::new())
                }],
                blockaded,
                old_claims: Vec::new(),
            })
        };
        let holdings = [(0, vec![1]), (1, vec![1])];
        let short = |shut: Vec<EmpireId>| {
            let mut systems = vec![system(9, shut), system(-5, Vec::new())];
            pass(&mut systems, e, &holdings, true);
            systems[1]
                .as_ref()
                .map(|s| s.planets[0].economy.bio_balance)
        };
        assert_eq!(short(Vec::new()), Some(f(0)));
        assert_eq!(short(vec![EmpireId(2)]), Some(f(0)));
        assert_eq!(short(vec![e]), Some(f(-5)));
    }
}
