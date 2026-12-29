//! Harvesters feeding on a planet's other peoples (pass 168): the head of
//! planet slot 21 (`0x69daf0`) with region slot 70 (`0x6bea20`). See
//! `docs/reverse-engineering/economy-turn.md`, "Harvesters feeding".

use moo3_core::Fixed;

use crate::system::{People, Region};

/// The species family that feeds on others (region `+0x18` = 5).
pub const HARVESTERS: u8 = 5;

/// `UnrestBad` rows: people living beside Harvesters, and Harvesters with
/// nobody to eat.
const EATEN: usize = 11;
const HUNGRY: usize = 12;

/// What one turn's feeding did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meal {
    /// Food added to what the planet grew (ledger `+0x20`).
    pub bio: Fixed,
    /// Minerals added to what it mined (ledger `+0x28`).
    pub minerals: Fixed,
    /// Unrest put on single regions, by the region's index.
    pub unrest: Vec<(usize, Fixed)>,
}

/// The most numerous Harvester race here (the first of equals), how many
/// they are, and whether anyone else lives here too (planet slot 175).
fn harvesters(regions: &[Region], own: People) -> Option<(People, Fixed, bool)> {
    let mut counts: Vec<(People, Fixed)> = Vec::new();
    for r in regions.iter().filter(|r| r.population > Fixed::ZERO) {
        let who = r.people.unwrap_or(own);
        match counts.iter_mut().find(|(p, _)| *p == who) {
            Some((_, n)) => *n += r.population,
            None => counts.push((who, r.population)),
        }
    }
    let mut best: Option<(People, Fixed)> = None;
    for &(who, n) in counts.iter().filter(|(p, _)| p.species == HARVESTERS) {
        if best.map_or(true, |b| b.1 < n) {
            best = Some((who, n));
        }
    }
    best.map(|(who, n)| (who, n, counts.len() > 1))
}

/// Feeds the Harvesters of a planet whose owner's people are `own`. They
/// eat up to a tenth of their own number, region by region in order, from
/// everyone but their own race. `worth` gives a people's `FoodVal`: each
/// million eaten yields ten times that in food and ten times the rest of 1
/// in minerals, and a people worth less than 0 is left alone. Those who are
/// left grow restless by the number of Harvesters. Harvesters who ate
/// nobody worth 1 or more are angry themselves. `free` is
/// [`crate::migration::add`]'s.
pub fn feed(
    regions: &mut [Region],
    own: People,
    free: bool,
    unrest_bad: &[Fixed],
    worth: impl Fn(People) -> Fixed,
) -> Meal {
    let mut meal = Meal::default();
    let Some((eaters, many, others)) = harvesters(regions, own) else {
        return meal;
    };
    let row = |i: usize| unrest_bad.get(i).copied().unwrap_or(Fixed::ZERO);
    let ten = Fixed::from_int(10);
    let mut left = many.div_int(10);
    let mut fed = false;
    for (i, r) in regions.iter_mut().enumerate().filter(|_| others) {
        let who = r.people.unwrap_or(own);
        if r.population <= Fixed::ZERO || who == eaters {
            continue;
        }
        let value = worth(who);
        if value < Fixed::ZERO {
            continue;
        }
        if left > Fixed::ZERO {
            let eaten = if r.population > left {
                left
            } else {
                r.population
            };
            meal.bio += value * eaten * ten;
            if value < Fixed::ONE {
                meal.minerals += (Fixed::ONE - value) * eaten * ten;
            } else {
                fed = true;
            }
            crate::migration::add(r, free, -eaten);
            left -= eaten;
        }
        if r.population > Fixed::ZERO {
            meal.unrest.push((i, many * row(EATEN)));
        }
    }
    if !fed {
        let hungry = regions.iter().enumerate().filter(|(_, r)| {
            r.population > Fixed::ZERO && r.people.unwrap_or(own).species == HARVESTERS
        });
        meal.unrest.extend(hungry.map(|(i, _)| (i, row(HUNGRY))));
    }
    meal
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn f(s: &str) -> Fixed {
        Fixed::parse_decimal(s).unwrap()
    }

    const OWN: People = People {
        species: HARVESTERS,
        race: 0,
    };

    fn planet(people: &[(Option<u8>, &str)]) -> Vec<Region> {
        let empty = crate::planet_buildings::tests::region([None; 3], 0);
        let live = |(species, n): &(Option<u8>, &str)| Region {
            holder: None,
            people: species.map(|species| People { species, race: 0 }),
            population: f(n),
            ..empty.clone()
        };
        people.iter().map(live).collect()
    }

    /// 2 for each million Harvesters, 20 for going without.
    fn bad() -> Vec<Fixed> {
        let mut v = vec![Fixed::ZERO; 11];
        v.extend([Fixed::from_int(2), Fixed::from_int(20)]);
        v
    }

    #[test]
    fn harvesters_alone_go_hungry() {
        let mut r = planet(&[(None, "3"), (None, "0"), (None, "2")]);
        let before = r.clone();
        let meal = feed(&mut r, OWN, false, &bad(), |_| Fixed::ONE);
        assert_eq!(r, before);
        let hungry = Fixed::from_int(20);
        assert_eq!(meal.unrest, [(0, hungry), (2, hungry)]);
        assert_eq!((meal.bio, meal.minerals), (Fixed::ZERO, Fixed::ZERO));
    }

    #[test]
    fn harvesters_eat_a_tenth_of_their_number() {
        let mut r = planet(&[
            (None, "5"),
            (Some(9), "0.25"),
            (Some(8), "3"),
            (Some(8), "1"),
        ]);
        let meal = feed(&mut r, OWN, false, &bad(), |_| Fixed::ONE);
        let eaten = Fixed::from_int(5).div_int(10);
        // The first people are gone, the next give the rest.
        assert_eq!((r[1].population, r[1].people), (Fixed::ZERO, None));
        assert_eq!(r[2].population, f("3") - (eaten - f("0.25")));
        assert_eq!(r[3].population, f("1"));
        assert_eq!(meal.bio, eaten * Fixed::from_int(10));
        assert_eq!(meal.minerals, Fixed::ZERO);
        // Everyone left is afraid, reached or not, and nobody is hungry.
        let fear = Fixed::from_int(10);
        assert_eq!(meal.unrest, [(2, fear), (3, fear)]);
    }

    #[test]
    fn what_people_are_worth_decides_the_meal() {
        // Worth 0: eaten for minerals, and the Harvesters stay angry.
        let mut r = planet(&[(None, "4"), (Some(2), "2")]);
        let meal = feed(&mut r, OWN, false, &bad(), |_| Fixed::ZERO);
        assert_eq!(meal.bio, Fixed::ZERO);
        assert_eq!(
            meal.minerals,
            Fixed::from_int(4).div_int(10) * Fixed::from_int(10)
        );
        assert_eq!(
            meal.unrest,
            [(1, Fixed::from_int(8)), (0, Fixed::from_int(20))]
        );
        // Worth less than 0: neither eaten nor afraid.
        let mut r = planet(&[(None, "4"), (Some(9), "2")]);
        let before = r.clone();
        let meal = feed(&mut r, OWN, false, &bad(), |_| -Fixed::ONE);
        assert_eq!(r, before);
        assert_eq!(meal.unrest, [(0, Fixed::from_int(20))]);
    }

    #[test]
    fn other_planets_are_left_alone() {
        let human = People {
            species: 0,
            race: 0,
        };
        let mut r = planet(&[(None, "4"), (Some(9), "2")]);
        assert_eq!(
            feed(&mut r, human, false, &bad(), |_| Fixed::ONE),
            Meal::default()
        );
    }
}
