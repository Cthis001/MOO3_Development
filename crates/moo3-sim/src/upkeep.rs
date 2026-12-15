//! What a planet pays each turn to keep up what stands on it, before it
//! splits the rest of its money (`0x6a9780`, planet slot 321; kept at
//! colony `+0xa0` to `+0xa6`). See
//! `docs/reverse-engineering/economy-turn.md`, "Planet upkeep (pass 171)".

use moo3_core::Fixed;

use crate::modifiers::{Modifiers, Tag};
use crate::planet_buildings::{queue_of, rule, Queue};
use crate::research::ResearchRules;
use crate::spending::{IMPROVEMENTS, MILITARY, PLANETARY, TERRAFORMING};
use crate::system::Planet;

/// The categories upkeep is kept for: 0 (nothing) to
/// [`TERRAFORMING`].
pub const CATEGORIES: usize = TERRAFORMING + 1;

/// The planet's upkeep multiplier (`mMaintAU`).
const MAINTENANCE: Tag = Tag::new("mMaintAU");

/// A planet's upkeep by spending category.
///
/// * Each economy area costs its `BaseCost` times the rate for buildings
///   (`CostandValue`, 0.05), and its buildings their `Cost` times the same,
///   each rounded, as improvements (area slot 19, `0x66a430`).
/// * A region's buildings (`0x6bfa10`, rounded) and the planet's own
///   (truncated) cost the same share of their `Cost`, in the category of
///   the queue that builds them.
/// * `ships` is what the system ships and orbitals here cost
///   ([`crate::fleet::garrison_upkeep`]), as military.
/// * `terraform` is the money estimate for terraforming
///   ([`crate::terraform::Terraform::estimate`]) with what clearing
///   specials takes.
///
/// Each category is then multiplied by the planet's `mMaintAU` and
/// truncated. Robots' upkeep is left out: the shipped game makes none.
pub fn planet_upkeep(
    rate: Fixed,
    base_cost: &[i64],
    research: &ResearchRules,
    planet: &Planet,
    mods: &Modifiers,
    ships: i64,
    terraform: i64,
) -> [i64; CATEGORIES] {
    let mut out = [0i64; CATEGORIES];
    let price = |ids: &[Tag], queue: Option<Queue>| {
        ids.iter()
            .filter_map(|&id| rule(research, id))
            .filter(|a| queue.is_none() || queue_of(a) == queue)
            .filter_map(|a| a.cost)
            .fold(Fixed::ZERO, |a, c| a + c)
    };
    const QUEUES: [(Queue, usize); 3] = [
        (Queue::Military, MILITARY),
        (Queue::Planetary, PLANETARY),
        (Queue::Improvements, IMPROVEMENTS),
    ];
    for region in &planet.body.regions {
        for (area, buildings) in region.areas.0.iter().zip(&region.area_buildings) {
            let Some(kind) = area else { continue };
            let base = kind.column().and_then(|i| base_cost.get(i));
            let base = Fixed::from_int(base.copied().unwrap_or(0));
            out[IMPROVEMENTS] += (base * rate).round() + (price(buildings, None) * rate).round();
        }
        for (queue, category) in QUEUES {
            out[category] += (price(&region.buildings, Some(queue)) * rate).round();
        }
    }
    for (queue, category) in QUEUES {
        out[category] += (price(&planet.buildings, Some(queue)) * rate).trunc();
    }
    out[MILITARY] += ships;
    out[TERRAFORMING] += terraform;
    let mul = mods.mul(MAINTENANCE);
    out.map(|v| (Fixed::from_int(v) * mul).trunc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::AreaKind;
    use crate::modifiers::Combine;
    use crate::planet_buildings::tests::{app, planet, region};
    use crate::projects::AppRule;

    fn building(id: &str, class: &str, cost: i64) -> AppRule {
        let mut a = app(id, 1, Vec::new());
        a.class = class.into();
        a.cost = Some(Fixed::from_int(cost));
        a
    }

    #[test]
    fn areas_buildings_and_ships_cost_a_share_of_their_price() {
        let mut research = ResearchRules {
            applications: vec![
                building("AreaBldg", "PlanEcon", 44),
                building("PlanBldg", "PlanPlan", 46),
                building("SecuBldg", "PlanSecu", 100),
            ],
            ..ResearchRules::default()
        };
        research
            .applications
            .sort_by_key(|a| crate::research::map_key(&a.id));
        let areas = [Some(AreaKind::Farm), Some(AreaKind::Industry), None];
        let mut planet = planet(vec![region(areas, 5)]);
        planet.body.regions[0].area_buildings[0] = vec![Tag::new("AreaBldg")];
        planet.body.regions[0].buildings = vec![Tag::new("PlanBldg")];
        planet.buildings = vec![Tag::new("PlanBldg"), Tag::new("SecuBldg")];
        let cost = [50, 0, 150, 0, 0, 0, 0, 0];
        let rate = Fixed::from_ratio(1, 16).unwrap_or(Fixed::ZERO);
        let mut mods = Modifiers::default();
        // The areas' 3.125 and 9.375 round to 3 and 9, the farm's
        // building's 2.75 to 3; the region's building's 2.875 rounds to 3
        // and the planet's own is cut to 2; the security building's 6.25
        // joins 20 for ships.
        let got = planet_upkeep(rate, &cost, &research, &planet, &mods, 20, 4);
        assert_eq!(got, [0, 26, 5, 15, 4]);
        // The multiplier applies to each sum, cut to whole AU.
        mods.push(MAINTENANCE, Combine::Mul, Fixed::ONE.div_int(2));
        let got = planet_upkeep(rate, &cost, &research, &planet, &mods, 20, 4);
        assert_eq!(got, [0, 13, 2, 7, 2]);
    }
}
