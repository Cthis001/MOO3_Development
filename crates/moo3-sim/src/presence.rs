//! How firmly each empire is settled in each star's system (star slots 31
//! and 32, the figures at star `+0x6c`): a computer empire that asks for a
//! planet in an exchange weighs its own figure there against the owner's
//! ([`crate::exchange::planets`]), and asks for none where it has none.
//! See `docs/reverse-engineering/diplomacy.md`, "Planets as items".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6d5560: Adds to an empire's figure at a star.
// - 0x6d54a0: An empire's figure at a star, as those who ask read it.

use moo3_core::{EmpireId, Fixed, StarId};
use serde::{Deserialize, Serialize};

use crate::fleet::Fleets;
use crate::galaxy::Galaxy;
use crate::system::Planet;

/// A figure never goes above this (`0x6d5560`).
const MOST: i64 = 60;
/// Nor does it count for more than this (`0x6d54a0`).
const COUNTS: i64 = 50;
/// What people a planet has are worth a turn, for each unit of them.
const PEOPLE: i64 = 10;
/// The first task force of all at a star, the first colony of all there
/// besides what every planet gained adds, and an empire with over half the
/// system's people.
const FIRST_FLEET: i64 = 2;
const FIRST_COLONY: i64 = 3;
const MAJORITY: i64 = 5;

/// One star's figures.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figures {
    /// An empire's task force has been here (`+0x64`).
    pub visited: bool,
    /// An empire has founded a colony here (`+0x65`).
    pub settled: bool,
    /// The figure of each empire that has one, in no order.
    pub of: Vec<(EmpireId, Fixed)>,
}

impl Figures {
    fn add(&mut self, e: EmpireId, by: Fixed) {
        let i = match self.of.iter().position(|f| f.0 == e) {
            Some(i) => i,
            None => {
                self.of.push((e, Fixed::ZERO));
                self.of.len() - 1
            }
        };
        self.of[i].1 = (self.of[i].1 + by).min(Fixed::from_int(MOST));
    }

    fn get(&self, e: EmpireId) -> Fixed {
        let mut of = self.of.iter();
        of.find(|f| f.0 == e).map_or(Fixed::ZERO, |f| f.1)
    }
}

/// Every star's figures, by star.
///
/// Not part of the state hash: they follow from the planets, their people
/// and the task forces, which are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence(pub Vec<Figures>);

fn people(p: &Planet) -> Fixed {
    let regions = p.body.regions.iter();
    regions.fold(Fixed::ZERO, |sum, r| sum + r.population)
}

impl Presence {
    /// A new game's: homes count as if a turn had passed.
    pub fn new(galaxy: &Galaxy) -> Self {
        let mut out = Self::default();
        out.pass(galaxy, &Fleets::default());
        for (figures, system) in out.0.iter_mut().zip(&galaxy.systems) {
            let owned = system.iter().flat_map(|s| &s.planets);
            figures.settled = owned.filter(|p| p.owner.is_some()).count() > 1;
        }
        out
    }

    fn at(&mut self, star: StarId) -> &mut Figures {
        let i = star.0 as usize;
        if self.0.len() <= i {
            self.0.resize_with(i + 1, Default::default);
        }
        &mut self.0[i]
    }

    /// Every star's turn (star slot 62, `0x6d4bf0`): each planet adds its
    /// people to its owner's figure. The first task force ever at a star
    /// has counted as it came (star slot 55, `0x6d7a40`).
    pub fn pass(&mut self, galaxy: &Galaxy, fleets: &Fleets) {
        self.0.resize_with(galaxy.systems.len(), Default::default);
        let forces = fleets.task_forces.iter();
        // Those a new game sets down at a star have not come there.
        for t in forces.filter(|t| t.active() && t.travel.is_none() && t.last_star.is_some()) {
            let figures = self.at(t.star);
            if !figures.visited {
                figures.visited = true;
                figures.add(t.owner, Fixed::from_int(FIRST_FLEET));
            }
        }
        for (figures, system) in self.0.iter_mut().zip(&galaxy.systems) {
            for p in system.iter().flat_map(|s| &s.planets) {
                let owner = p.owner.filter(|&o| o != crate::guardian::GUARDIAN);
                if let Some(owner) = owner {
                    figures.add(owner, people(p) * Fixed::from_int(PEOPLE));
                }
            }
        }
    }

    /// An empire gets a planet at `star`. The first colony ever founded there
    /// counts for more; a planet conquered or gone over in a revolt is
    /// no colony `founded` (the last argument of slot 31).
    pub fn gain(&mut self, star: StarId, e: EmpireId, founded: bool) {
        let figures = self.at(star);
        let mut by = 1;
        if founded && !figures.settled {
            figures.settled = true;
            by += FIRST_COLONY;
        }
        figures.add(e, Fixed::from_int(by));
    }

    /// An empire loses a planet at `star` (`0x6a2c40`).
    pub fn lose(&mut self, star: StarId, e: EmpireId) {
        self.at(star).add(e, Fixed::from_int(-1));
    }

    /// An empire's figure at a star as it counts (star slot 32): 5 more with
    /// over half the people there, 50 at most.
    pub fn counts(&self, galaxy: &Galaxy, star: StarId, e: EmpireId) -> i64 {
        let i = star.0 as usize;
        let Some(figures) = self.0.get(i) else {
            return 0;
        };
        let mut out = figures.get(e).trunc();
        let system = galaxy.systems.get(i).and_then(Option::as_ref);
        let (mut own, mut all) = (Fixed::ZERO, Fixed::ZERO);
        for p in system.iter().flat_map(|s| &s.planets) {
            all += people(p);
            if p.owner == Some(e) {
                own += people(p);
            }
        }
        if own * Fixed::from_int(2) > all {
            out += MAJORITY;
        }
        out.min(COUNTS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: EmpireId = EmpireId(1);
    const B: EmpireId = EmpireId(2);
    const S: StarId = StarId(3);

    #[test]
    fn the_first_colony_counts_four_and_later_ones_one() {
        let mut p = Presence::default();
        p.gain(S, A, true);
        p.gain(S, A, true);
        p.gain(S, B, true);
        assert_eq!(p.0[3].get(A), Fixed::from_int(5));
        assert_eq!(p.0[3].get(B), Fixed::from_int(1));
    }

    #[test]
    fn a_planet_won_or_lost_counts_one_and_no_figure_passes_sixty() {
        let mut p = Presence::default();
        p.gain(S, A, false);
        assert!(!p.0[3].settled);
        p.lose(S, A);
        p.lose(S, B);
        assert_eq!(p.0[3].get(A), Fixed::ZERO);
        assert_eq!(p.0[3].get(B), Fixed::from_int(-1));
        p.0[3].add(A, Fixed::from_int(500));
        assert_eq!(p.0[3].get(A), Fixed::from_int(60));
    }
}
