//! What a planet pays each turn to keep up what stands on it, before it
//! splits the rest of its money (`0x6a9780`, planet slot 321; kept at
//! colony `+0xa0` to `+0xa6`). See
//! `docs/reverse-engineering/economy-turn.md`, "Planet upkeep (pass 171)".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x66a610: Area slot 20: the area's upkeep, its kind's base plus its buildings' Cost; 0 when the
//   area is off.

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
pub(crate) const MAINTENANCE: Tag = Tag::new("mMaintAU");

/// The Heavy Foot of Government's modifiers.
const HEAVY_FOOT: Tag = Tag::new("HFofGovt");

/// The Heavy Foot of Government (`0x6745a0`, empire slot 352): what an
/// empire of `systems` systems ([`crate::Empire::systems`], those it lost
/// too) and `people` people multiplies its costs by. `divisors` is
/// `HFOGDivisors`: people to a system, then systems (the sheet's `Stars`).
///
/// With more people to a system than the first divisor, it is the fourth
/// root of how many times more, less 1; more systems than the second
/// multiply that by the square root of how many times more. Each point of
/// `HFofGovt` adds 0.01, its multipliers apply to the sum, and 1 is added,
/// between 0.01 and 50. An empire without systems has 1. The original's
/// last term, -0.01 times empire `+0x658` (slot 330: something only for an
/// empire with forced labourers of its own on over 5 planets), is left out.
pub fn heavy_foot(people: Fixed, systems: usize, mods: &Modifiers, divisors: [Fixed; 2]) -> Fixed {
    let count = Fixed::from_int(systems as i64);
    let Some(crowd) = people.checked_div(count) else {
        return Fixed::ONE;
    };
    let over = |v: Fixed, d: Fixed| if v > d { v.checked_div(d) } else { None };
    let crowded = over(crowd, divisors[0]).map_or(Fixed::ZERO, |v| v.sqrt().sqrt() - Fixed::ONE);
    let wide = over(count, divisors[1]).map_or(Fixed::ONE, Fixed::sqrt);
    let percent = Fixed::from_ratio(1, 100).unwrap_or(Fixed::ZERO);
    let v = (crowded * wide + mods.add(HEAVY_FOOT) * percent) * mods.mul(HEAVY_FOOT) + Fixed::ONE;
    v.max(percent).min(Fixed::from_int(50))
}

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
    fn crowded_and_wide_empires_pay_more() {
        let f = Fixed::from_int;
        let mut mods = Modifiers::default();
        let foot =
            |people, systems, mods: &Modifiers| heavy_foot(f(people), systems, mods, [f(16), f(4)]);
        // Up to 16 people to a system, the number of systems is free.
        assert_eq!(foot(16, 1, &mods), Fixed::ONE);
        assert_eq!(foot(1600, 100, &mods), Fixed::ONE);
        // 256 to a system: the fourth root of 16 is 2, so one more.
        assert_eq!(foot(256, 1, &mods), f(2));
        // On 16 systems the one more doubles.
        assert_eq!(foot(256 * 16, 16, &mods), f(3));
        // Points add a hundredth each before the multipliers.
        mods.push(HEAVY_FOOT, Combine::Add, f(-50));
        mods.push(HEAVY_FOOT, Combine::Mul, Fixed::ONE.div_int(2));
        let percent = Fixed::from_ratio(1, 100).unwrap();
        let half = (Fixed::ONE + f(-50) * percent) * Fixed::ONE.div_int(2);
        assert_eq!(foot(256, 1, &mods), half + Fixed::ONE);
        // Never below a hundredth or above 50; nothing held is 1.
        mods.push(HEAVY_FOOT, Combine::Add, f(-900));
        assert_eq!(foot(16, 1, &mods), percent);
        mods.push(HEAVY_FOOT, Combine::Add, f(20_000));
        assert_eq!(foot(16, 1, &mods), f(50));
        assert_eq!(foot(0, 0, &mods), Fixed::ONE);
        // A missing divisor never applies.
        let none = heavy_foot(f(900), 9, &Modifiers::default(), [Fixed::ZERO; 2]);
        assert_eq!(none, Fixed::ONE);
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
