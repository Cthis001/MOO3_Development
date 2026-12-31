//! What spaceports make (plan item 5.9); see "What spaceports make" in
//! `docs/reverse-engineering/economy-turn.md`.
//!
//! A port is worth its region's people times its base efficiency times
//! what taxes leave of 1. Local travel pays a flat rate on that into the
//! planet's gross product. Then ports sell to each other: to the other
//! planets of their system, and to ports up to their range in jumps away.
//! That money is the planet's trade (planet `+0x38`), which is taxed
//! beside its gross product.
//!
//! A blockaded system's ports are left off what reaches other systems
//! ([`crate::blockade`]).

use moo3_core::{EmpireId, Fixed};
use moo3_data::rules::dea::DeaTables;

use crate::economy::AreaKind;

/// The jumps a port can reach.
const JUMPS: usize = 4;

/// The `PortDistanceDiminish` row the original always reads (`0x69e7f0`
/// asks for row 4, whatever the empire knows).
const DISTANCE_ROW: usize = 3;

/// One spaceport, as planets and stars list it (`0x60a6e0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port {
    /// The empire its region answers to.
    pub empire: EmpireId,
    /// The species of the region's people; 255 with nobody.
    pub species: u8,
    /// What it is worth (area `+0x40`): see [`worth`].
    pub worth: Fixed,
    /// Its capacity (area slot 18) as a whole number: 1 trades within the
    /// system, each one more reaches a jump further. 0 trades with nobody.
    pub range: i64,
}

impl Port {
    /// The last list the port goes into: 0 its own system, then jumps.
    fn reach(&self) -> Option<usize> {
        let last = usize::try_from(self.range).ok()?.checked_sub(1)?;
        Some(last.min(JUMPS))
    }
}

/// The table values trade reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rates {
    /// `BaseValues`, `Commuter Trade`: what local travel pays per unit of
    /// a port's worth.
    pub commuter: Fixed,
    /// `System Trade` and `InterstellarTrade`.
    pub system: Fixed,
    pub interstellar: Fixed,
    /// `SameCivDiffSpecies`, `DiffCivSameSpecies`, `DiffCivDiffSpecies`.
    pub other_species: Fixed,
    pub other_empire: Fixed,
    pub other_both: Fixed,
    /// What is left of trade 1 to 4 jumps away.
    pub distance: [Fixed; JUMPS],
}

impl Rates {
    pub fn new(dea: &DeaTables) -> Self {
        let v = |row: usize| dea.base_values.get(row).map_or(Fixed::ZERO, |&(_, x)| x);
        Self {
            commuter: v(18),
            system: v(19),
            interstellar: v(20),
            other_species: v(21),
            other_empire: v(22),
            other_both: v(23),
            distance: dea.port_distance.map(|jump| jump[DISTANCE_ROW]),
        }
    }
}

/// The efficiency a port keeps (area `+0x3c`; `0x66f0a0`).
///
/// The original also works out the port's efficiency like any other
/// area's (`SPortEff`, infrastructure, gravity, unrest, pollution), then
/// drops the result and keeps the base, so none of that counts. With fewer
/// people than its jobs, the base shrinks by people / `Required`.
pub fn efficiency(dea: &DeaTables, people: Fixed) -> Fixed {
    let area = AreaKind::Spaceport as usize - 1;
    let mut e = Fixed::from_int(dea.base_capacity[area][1]);
    let [jobs, required] = dea.population_req[area];
    if people < jobs && jobs > Fixed::ZERO {
        e = e * people.checked_div(required).unwrap_or(Fixed::ZERO);
    }
    e
}

/// `0x66f0a0`: what a port is worth with `people` in its region under a
/// total tax rate of `tax`, at its [`efficiency`].
pub fn worth(dea: &DeaTables, people: Fixed, tax: Fixed) -> Fixed {
    people * (Fixed::ONE - tax) * efficiency(dea, people)
}

/// What ports of one empire and species are worth together.
#[derive(Debug, Clone, Copy)]
struct Goods {
    empire: EmpireId,
    species: u8,
    worth: Fixed,
}

impl Goods {
    fn like(&self, o: &Goods) -> bool {
        (self.empire, self.species) == (o.empire, o.species)
    }
}

/// Lists of goods: the system's, then 1 to 4 jumps away.
type Lists = [Vec<Goods>; JUMPS + 1];

/// Adds `g` to the goods like it, or to the end of the list.
fn merge(list: &mut Vec<Goods>, g: Goods) {
    match list.iter_mut().find(|x| x.like(&g)) {
        Some(x) => x.worth += g.worth,
        None => list.push(g),
    }
}

/// What every planet with ports earns by trade (star slot 64, `0x6d4e40`,
/// then planet slot 361, `0x69e7f0`): `planets` has each one's star and
/// ports, `links` the stars one jump from each star, off-road links and
/// wormholes included, `relation` the trade multiplier between two empires, and
/// `blockaded` whether an empire's system at a star is blockaded.
///
/// With it comes each port's share, as its area keeps it for the screen
/// (`0x66f3a0`): of what each of its planet's entries earned, in whole AU, by its part of
/// the entry's worth.
pub fn trade(
    rates: &Rates,
    links: &[Vec<usize>],
    planets: &[(usize, Vec<Port>)],
    relation: &dyn Fn(EmpireId, EmpireId) -> Fixed,
    blockaded: &dyn Fn(usize, EmpireId) -> bool,
) -> Vec<(i64, Vec<Fixed>)> {
    // Planets list a port at every distance it reaches (planet slot 239);
    // stars list it for their system, and at its furthest (star slot 33).
    let mut stars = std::collections::BTreeMap::<usize, Lists>::new();
    let mut own = Vec::with_capacity(planets.len());
    for (star, ports) in planets {
        let mut mine = Lists::default();
        let here = stars.entry(*star).or_default();
        for p in ports {
            let Some(last) = p.reach() else { continue };
            let g = Goods {
                empire: p.empire,
                species: p.species,
                worth: p.worth,
            };
            for list in &mut mine[..=last] {
                merge(list, g);
            }
            if last > 0 {
                merge(&mut here[last], g);
            }
            merge(&mut here[0], g);
        }
        own.push(mine);
    }
    let away: std::collections::BTreeMap<usize, Lists> = stars
        .keys()
        .map(|&star| (star, from_afar(&stars, links, star, blockaded)))
        .collect();
    planets
        .iter()
        .zip(&own)
        .map(|((star, ports), mine)| {
            let mut income = 0i64;
            let mut shares = vec![Fixed::ZERO; ports.len()];
            let mut sell = |jumps: usize, others: &[Goods], rate: Fixed| {
                let mut total = Fixed::ZERO;
                for g in &mine[jumps] {
                    let earned = demand(rates, g, others, relation).sqrt() * g.worth;
                    total += earned;
                    for (p, share) in ports.iter().zip(&mut shares) {
                        let listed = p.reach().is_some_and(|last| jumps <= last);
                        if listed && (p.empire, p.species) == (g.empire, g.species) {
                            let part = p.worth.checked_div(g.worth).unwrap_or(Fixed::ZERO);
                            *share += Fixed::from_int((earned * rate).trunc()) * part;
                        }
                    }
                }
                income = income.saturating_add((total * rate).trunc());
            };
            if let Some(away) = away.get(star) {
                for jumps in (1..=JUMPS).rev() {
                    let rate = rates.interstellar * rates.distance[jumps - 1];
                    sell(jumps, &away[jumps], rate);
                }
            }
            // In the system, the planet's own goods are taken out first.
            let mut others = stars.get(star).map_or(Vec::new(), |s| s[0].clone());
            for o in &mut others {
                if let Some(g) = mine[0].iter().find(|g| g.like(o)) {
                    o.worth -= g.worth;
                }
            }
            sell(0, &others, rates.system);
            (income, shares)
        })
        .collect()
}

/// The goods that reach `star` from each distance (star slot 64).
///
/// Two oddities of the original are kept. It puts each list entry in and
/// then adds it again to the first of its kind, so far goods count twice.
/// And how far it looks comes from the star's own ports with a range of up
/// to 4: with none, or only ones of 5 and more, it stops after one jump.
fn from_afar(
    stars: &std::collections::BTreeMap<usize, Lists>,
    links: &[Vec<usize>],
    star: usize,
    blockaded: &dyn Fn(usize, EmpireId) -> bool,
) -> Lists {
    let mut away = Lists::default();
    let Some(here) = stars.get(&star) else {
        return away;
    };
    let Some(last) = here[..JUMPS].iter().rposition(|l| !l.is_empty()) else {
        return away;
    };
    let mut seen = std::collections::BTreeSet::from([star]);
    let mut edge = vec![star];
    for jumps in 1..=last + 1 {
        let mut next = Vec::new();
        for &s in &edge {
            for &n in links.get(s).map_or(&[][..], |l| &l[..]) {
                if seen.insert(n) {
                    next.push(n);
                }
            }
        }
        let list = &mut away[jumps];
        for (&n, goods) in next.iter().filter_map(|n| stars.get_key_value(n)) {
            for g in goods[jumps..].iter().flatten() {
                if blockaded(n, g.empire) {
                    continue;
                }
                list.push(*g);
                merge(list, *g);
            }
        }
        edge = next;
    }
    away
}

/// What `others` would buy of `g`: their worth, more where the species or
/// the empire differs, times the two empires' trade multiplier.
fn demand(
    rates: &Rates,
    g: &Goods,
    others: &[Goods],
    relation: &dyn Fn(EmpireId, EmpireId) -> Fixed,
) -> Fixed {
    others.iter().fold(Fixed::ZERO, |sum, o| {
        let same_species = g.species == o.species;
        sum + if g.empire == o.empire {
            if same_species {
                o.worth
            } else {
                o.worth * rates.other_species
            }
        } else {
            let rate = if same_species {
                rates.other_empire
            } else {
                rates.other_both
            };
            o.worth * rate * relation(g.empire, o.empire)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each planet earns, without its ports' shares.
    fn trade(
        rates: &Rates,
        links: &[Vec<usize>],
        planets: &[(usize, Vec<Port>)],
        relation: &dyn Fn(EmpireId, EmpireId) -> Fixed,
        blockaded: &dyn Fn(usize, EmpireId) -> bool,
    ) -> Vec<i64> {
        let all = super::trade(rates, links, planets, relation, blockaded);
        all.into_iter().map(|(income, _)| income).collect()
    }

    /// A planet's ports share what it earns by their worth.
    #[test]
    fn ports_share_their_planets_trade() {
        let mine = vec![port(0, 1, 9, 1), port(0, 1, 3, 1), port(0, 1, 50, 0)];
        let planets = [(0, mine), (0, vec![port(0, 1, 16, 1)])];
        let all = super::trade(&rates(), &row(1), &planets, &one, &open);
        // sqrt(16) x 12 for the planet; the port of no range sells nothing.
        assert_eq!(all[0].0, 48);
        let shares: Vec<i64> = all[0].1.iter().map(|s| s.round()).collect();
        assert_eq!(shares, [36, 12, 0]);
    }

    fn f(s: &str) -> Fixed {
        Fixed::parse_decimal(s).unwrap()
    }

    fn rates() -> Rates {
        Rates {
            commuter: f("2"),
            system: f("1"),
            interstellar: f("0.5"),
            other_species: f("1.5"),
            other_empire: f("3"),
            other_both: f("2"),
            distance: [f("0.5"), f("0.25"), f("0.125"), f("0.0625")],
        }
    }

    fn port(empire: u32, species: u8, worth: i64, range: i64) -> Port {
        Port {
            empire: EmpireId(empire),
            species,
            worth: Fixed::from_int(worth),
            range,
        }
    }

    /// Stars 0 to n in a row.
    fn row(n: usize) -> Vec<Vec<usize>> {
        (0..n)
            .map(|i| {
                let mut l = Vec::new();
                l.extend(i.checked_sub(1));
                l.extend((i + 1 < n).then_some(i + 1));
                l
            })
            .collect()
    }

    fn one(_: EmpireId, _: EmpireId) -> Fixed {
        Fixed::ONE
    }

    fn open(_: usize, _: EmpireId) -> bool {
        false
    }

    #[test]
    fn a_lone_planet_has_nobody_to_sell_to() {
        let planets = [(0, vec![port(0, 1, 10, 1), port(0, 1, 6, 1)])];
        assert_eq!(trade(&rates(), &row(1), &planets, &one, &open), [0]);
    }

    #[test]
    fn planets_of_a_system_trade() {
        // sqrt(16) x 9, and sqrt(9) x 16.
        let planets = [(0, vec![port(0, 1, 9, 1)]), (0, vec![port(0, 1, 16, 1)])];
        assert_eq!(trade(&rates(), &row(1), &planets, &one, &open), [36, 48]);
        // Another species of the same empire: sqrt(24 x 1.5) x 10.
        let planets = [(0, vec![port(0, 1, 10, 1)]), (0, vec![port(0, 2, 24, 1)])];
        assert_eq!(trade(&rates(), &row(1), &planets, &one, &open)[0], 60);
        // Another empire: x 3 for the same species, x 2 for another, and
        // the relation's multiplier.
        let planets = [(0, vec![port(0, 1, 10, 1)]), (0, vec![port(1, 1, 12, 1)])];
        assert_eq!(trade(&rates(), &row(1), &planets, &one, &open)[0], 60);
        let planets = [(0, vec![port(0, 1, 10, 1)]), (0, vec![port(1, 2, 18, 1)])];
        assert_eq!(trade(&rates(), &row(1), &planets, &one, &open)[0], 60);
        let embargo = |_: EmpireId, _: EmpireId| Fixed::ZERO;
        assert_eq!(trade(&rates(), &row(1), &planets, &embargo, &open), [0, 0]);
        // A port with no capacity trades with nobody.
        let planets = [(0, vec![port(0, 1, 9, 0)]), (0, vec![port(0, 1, 16, 1)])];
        assert_eq!(trade(&rates(), &row(1), &planets, &one, &open), [0, 0]);
    }

    #[test]
    fn both_ports_must_reach() {
        let links = row(3);
        let at = |a: i64, b: i64, star: usize| {
            let planets = [(0, vec![port(0, 1, 8, a)]), (star, vec![port(0, 1, 8, b)])];
            trade(&rates(), &links, &planets, &one, &open)
        };
        assert_eq!(at(1, 2, 1), [0, 0]);
        // Far goods count twice: sqrt(2 x 8) x 8 x 0.5 x 0.5.
        assert_eq!(at(2, 2, 1), [8, 8]);
        assert_eq!(at(2, 2, 2), [0, 0]);
        // Two jumps: x 0.25 instead.
        assert_eq!(at(3, 3, 2), [4, 4]);
    }

    /// A star whose ports all have a range of 5 or more looks one jump
    /// away only, as in the original.
    #[test]
    fn the_longest_ranges_look_one_jump_away() {
        let links = row(3);
        let planets = |range| {
            [
                (0, vec![port(0, 1, 8, range)]),
                (2, vec![port(0, 1, 8, range)]),
            ]
        };
        assert_eq!(trade(&rates(), &links, &planets(4), &one, &open), [4, 4]);
        assert_eq!(trade(&rates(), &links, &planets(5), &one, &open), [0, 0]);
    }

    /// A blockaded port sells nothing to other systems and others buy
    /// nothing of its goods, but its own system still trades with it.
    #[test]
    fn a_blockade_keeps_ports_from_other_systems() {
        let planets = [
            (0, vec![port(0, 1, 8, 2)]),
            (0, vec![port(0, 1, 8, 2)]),
            (1, vec![port(0, 1, 8, 2)]),
        ];
        let at = |shut: usize| trade(&rates(), &row(2), &planets, &one, &|star, _| star == shut);
        let free = trade(&rates(), &row(2), &planets, &one, &open);
        let shut = at(0);
        assert_eq!(shut[2], 0, "nothing reaches star 1");
        assert!(free[2] > 0);
        // The original marks what a port sells, not what it buys: the
        // blockaded system still trades with star 1's port.
        assert_eq!(shut[..2], free[..2]);
        assert!(at(1)[0] < free[0]);
        assert!(at(1)[0] > 0, "the system's own trade goes on");
    }
}
