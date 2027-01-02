//! Planets one empire handed to another, in a game of version 1.3: until the
//! two are at war, the mission proposed to a person at a star where the other
//! has only such planets is to defend, never to assault them. They may still
//! choose the assault. The original keeps no such list
//! (`docs/plans/gifted-planet-attack.md`).

use moo3_core::{EmpireId, StarId, StateHasher};

use crate::battle_missions::Side;
use crate::diplomacy::Stance;
use crate::GameState;

/// A planet handed over, as a gift or in an exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GivenPlanet {
    pub star: StarId,
    pub orbit: u8,
    pub from: EmpireId,
    pub to: EmpireId,
}

/// Hashed only when there is one, so other games hash as before.
pub(crate) fn hash(h: &mut StateHasher, all: &[GivenPlanet]) {
    for g in all {
        h.u8(0x67);
        h.u32(g.star.0);
        h.u8(g.orbit);
        h.u32(g.from.0);
        h.u32(g.to.0);
    }
}

impl GameState {
    /// Whether planets handed over are remembered: in a game of version 1.3.
    pub(crate) fn spares_given_planets(&self) -> bool {
        !self.edition.is_original() && !self.past.given_planets_assaulted
    }

    /// `from` has handed the planet to `to`.
    pub(crate) fn note_given(&mut self, star: StarId, orbit: u8, from: EmpireId, to: EmpireId) {
        if self.spares_given_planets() {
            let given = GivenPlanet {
                star,
                orbit,
                from,
                to,
            };
            self.given_planets
                .retain(|g| (g.star, g.orbit) != (star, orbit));
            self.given_planets.push(given);
        }
    }

    /// Before the turn's battles: a planet its taker no longer has is forgotten, and
    /// so is one once the two empires are at war, for good.
    pub(crate) fn forget_given(&mut self) {
        let mut all = std::mem::take(&mut self.given_planets);
        all.retain(|g| {
            let system = self.galaxy.systems.get(g.star.0 as usize);
            let mut planets = system
                .iter()
                .flat_map(|s| s.iter())
                .flat_map(|s| &s.planets);
            let held = planets.any(|p| p.orbit == g.orbit && p.owner == Some(g.to));
            let relation = self.diplomacy.relation(g.from, g.to);
            held && relation.map_or(true, |r| r.stance != Stance::War)
        });
        self.given_planets = all;
    }

    /// The planets of `them` at `star`, by their place in the system's list, that
    /// a person of `me` gave away.
    pub(crate) fn given_by(&self, star: StarId, me: &Side, them: &Side) -> Vec<usize> {
        let Some(Some(system)) = self.galaxy.systems.get(star.0 as usize) else {
            return Vec::new();
        };
        let person = |id| self.empire(id).is_some_and(|e| self.plays_as_person(e));
        let given = |p: &usize| {
            let orbit = system.planets.get(*p).map(|p| p.orbit);
            self.given_planets.iter().any(|g| {
                (g.star, Some(g.orbit)) == (star, orbit)
                    && me.empires.contains(&g.from)
                    && them.empires.contains(&g.to)
                    && person(g.from)
            })
        };
        them.planets.iter().copied().filter(given).collect()
    }
}
