//! Destroying planets (planet slot 317 with its destroy flag, `0x6a27a0`).
//! See `docs/reverse-engineering/ground-combat.md`, "Destroying a planet".

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::modifier::Value;
use moo3_data::rules::tech::{TechApplication, TechTree};

use crate::fleet::{Design, TaskForce};
use crate::state::GameState;

/// What destroying a planet does to its climate: the temperature index
/// and the atmosphere it is left with (`+0x79`, `+0x7a`), and the two as
/// terraformed (`+0x80`, `+0x88`), which do not match them.
const CLIMATE: [u8; 2] = [120, 0];
const CLIMATE_NOW: [i64; 2] = [120, 10];
/// The ecosystem of a destroyed planet's regions: none.
pub const NO_ECOSYSTEM: i8 = -10;

/// Rows of `MoralOutrage`.
const EMPTY: usize = 5;
const PEOPLED: usize = 6;
const OWNED: usize = 7;

fn has(app: &TechApplication, tag: &str) -> bool {
    app.values
        .iter()
        .any(|m| m.tag.trim() == tag && matches!(m.value, Value::Number(_)))
}

/// Whether a ship of this design can destroy a planet (`0x49f3d0`): it
/// has a weapon whose technology has a `PntDstWp` value on a mount whose
/// technology has a `PntDstMt` one.
pub fn can_destroy(tree: &TechTree, design: &Design) -> bool {
    design.combat.weapons.iter().any(|(weapon, mount)| {
        let apps = &tree.applications;
        apps.iter()
            .any(|a| a.type_id.trim() == weapon.as_str().trim() && has(a, "PntDstWp"))
            && apps.iter().any(|a| {
                a.string_key
                    .trim()
                    .eq_ignore_ascii_case(mount.as_str().trim())
                    && has(a, "PntDstMt")
            })
    })
}

/// Whether the task force has a ship that can destroy a planet
/// (`0x49ac10`).
pub fn carries_destroyer(state: &GameState, tf: &TaskForce) -> bool {
    let Some(rules) = state.fleet_rules.as_deref().and_then(|r| r.design.as_ref()) else {
        return false;
    };
    let Some(empire) = state.empire(tf.owner) else {
        return false;
    };
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|id| state.fleets.ships.get(id.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| empire.designs.get(usize::from(s.design)))
        .any(|d| can_destroy(&rules.tech, d))
}

/// The row of `MoralOutrage` for destroying a planet, and the chance in a
/// hundred that anyone minds (`0x5bed30`): eight for each region and one
/// for each of its people when an empire owns it, eight a region when only
/// others live there, five a region when it is empty.
fn outrage(owned: bool, people: Fixed, regions: usize) -> (usize, Fixed) {
    let regions = i64::try_from(regions).unwrap_or(0);
    if owned {
        (OWNED, people + Fixed::from_int(8 * regions))
    } else if people > Fixed::ZERO {
        (PEOPLED, Fixed::from_int(8 * regions))
    } else {
        (EMPTY, Fixed::from_int(5 * regions))
    }
}

impl GameState {
    /// `by` destroys the planet at `orbit` of `star` (`0x6a27a0`). Every
    /// empire in contact with `by` may take it badly; its owner loses it,
    /// with everything on it, and gets its troops back; and it is left
    /// with no people, no ecosystem and a climate nobody can live in.
    /// False when there is no such planet or it is destroyed already.
    pub fn destroy_planet(
        &mut self,
        star: StarId,
        orbit: u8,
        by: EmpireId,
        rng: &mut GameRng,
    ) -> bool {
        let Some(planet) = self
            .galaxy
            .systems
            .get(star.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
            .filter(|p| !p.body.destroyed)
        else {
            return false;
        };
        let owner = planet.owner;
        let people = planet
            .body
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a + r.population);
        let value = crate::planet_value::planet_value(self, star.0 as usize, planet).total();
        let buildings = planet.buildings.len();

        let (row, chance) = outrage(owner.is_some(), people, planet.body.regions.len());
        // `0x5befa0`: a chance of 100 or more needs no roll.
        let minds =
            chance >= Fixed::from_int(100) || chance >= Fixed::from_int(rng.range_i64(1, 101));
        if let Some(rules) = self.races.clone().filter(|_| minds) {
            if let Some(row) = rules.diplomacy.moral_outrage.get(row) {
                let parties = self.parties(&rules);
                let senate = &self.senate;
                crate::diplomacy::moral_outrage(
                    &mut self.diplomacy,
                    row,
                    &parties,
                    by,
                    |e| senate.sits(e),
                    Fixed::ONE,
                    rng,
                );
            }
        }

        if let Some(owner) = owner {
            let last_capital = self.empire(owner).is_some_and(|e| {
                e.home == Some(star) && e.capital == Some(orbit) && self.planets_of(owner).len() < 2
            });
            if last_capital {
                self.capital_taken(owner, by);
            }
            self.abandon(star, orbit, crate::breakaway::reason::CONQUERED);
            self.diplomacy.record_loss(owner, by, |l| {
                let value = i32::try_from(value).unwrap_or(i32::MAX);
                l.planet_value = l.planet_value.saturating_add(value);
                l.planets += 1;
                l.hulls = l.hulls.saturating_add(count(buildings));
            });
        }

        let Some(planet) = self.planet_mut(star, orbit) else {
            return false;
        };
        let troops = std::mem::take(&mut planet.troops);
        // What each region's empire loses there (`0x6c1810`): its
        // buildings, its areas and theirs, and its people.
        let mut lost = Vec::new();
        for r in &mut planet.body.regions {
            let things = r.buildings.len()
                + r.areas.0.iter().flatten().count()
                + r.area_buildings.iter().map(Vec::len).sum::<usize>();
            if let Some(e) = r.holder.or(owner) {
                lost.push((e, things, r.population));
            }
            r.buildings.clear();
            r.areas = Default::default();
            r.area_buildings = Default::default();
            r.labourers = Default::default();
            r.specials.clear();
            r.population = Fixed::ZERO;
            r.people = None;
            r.holder = None;
            r.ecosystem = NO_ECOSYSTEM;
            r.eco_raised = 0;
            r.eco_new = 0;
            r.infrastructure = Fixed::ZERO;
            r.unrest = Fixed::ZERO;
            r.unrest_state = 0;
        }
        planet.buildings.clear();
        planet.labourers.clear();
        planet.economy = Default::default();
        planet.tax_rate = Fixed::ZERO;
        planet.budget = Default::default();
        let body = &mut planet.body;
        body.destroyed = true;
        [body.temperature_index, body.atmosphere] = CLIMATE;
        body.terraformed = Some(CLIMATE_NOW.map(Fixed::from_int));

        for (victim, things, people) in lost {
            self.diplomacy.record_loss(victim, by, |l| {
                l.hulls = l.hulls.saturating_add(count(things));
                l.population += people;
            });
        }
        // The other empires' forces break up into their pools (`0x6a2c40`);
        // the destroyer's own go with the planet, and so do any on a
        // planet nobody owns.
        for force in troops {
            if force.empire == by || owner.is_none() {
                if force.empire != by {
                    let units = count(force.units.len());
                    self.diplomacy.record_loss(force.empire, by, |l| {
                        l.hulls = l.hulls.saturating_add(units)
                    });
                }
            } else if let Some(e) = self.empires.iter_mut().find(|e| e.id == force.empire) {
                crate::ground::disband_force(&mut e.troop_pool, force, &mut self.reports);
            }
        }
        self.ground
            .sieges
            .retain(|s| (s.star, s.orbit) != (star, orbit));
        true
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_more_lived_there_the_more_mind() {
        let f = Fixed::from_int;
        assert_eq!(outrage(true, f(20), 6), (OWNED, f(68)));
        assert_eq!(outrage(false, f(20), 6), (PEOPLED, f(48)));
        assert_eq!(outrage(false, Fixed::ZERO, 6), (EMPTY, f(30)));
    }
}
