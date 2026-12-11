//! Governments and taxes (plan item 3.8): the starting government, the
//! empire's tax split, the viceroy that sets each planet's tax rate, and
//! the taxes each planet pays. See
//! `docs/reverse-engineering/government-unrest-research.md`.

use moo3_core::{Fixed, GameRng, StableHash, StateHasher};
use moo3_data::rules::government::{GovernmentTables, GOVERNMENTS};

use crate::modifiers::{Modifiers, Tag};

/// Government names, by index (the column order of the tables).
pub const NAMES: [&str; GOVERNMENTS] = [
    "Unique",
    "Despotism",
    "Monarchy",
    "Oligarchy",
    "Constitutional Monarchy",
    "Corporate",
    "Democracy",
    "Parliamentary",
    "Republicanism",
    "Hive",
    "Unification",
];

/// The governments each series allows, first to last (hard-coded at
/// `0x9283a0`): Unique; Absolutist; Representative; Collectivist.
const SERIES: [(u8, u8); 4] = [(0, 0), (1, 4), (5, 8), (9, 10)];

/// Highest planet tax rate the viceroy sets, in thousandths (`0x922e78`).
pub const MAX_PLANET_TAX: i64 = 450;

/// Most the viceroy moves a planet's tax rate in one turn, in thousandths.
const VICEROY_STEP: i64 = 10;

/// The empire's tax rates (empire `+0xa0`, `+0xa8`, `+0xb0`), as shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TaxRates {
    /// The empire's own rate, on every planet.
    pub empire: Fixed,
    /// The system's rate, on every planet (returned by each system).
    pub system: Fixed,
    /// The part of the normal total left for planets.
    pub planet: Fixed,
}

impl TaxRates {
    /// The starting split for a government (`0x685140`): the empire and
    /// system take their percent of the total, and planets the rest.
    pub fn new(tables: &GovernmentTables, government: u8) -> Self {
        let g = usize::from(government).min(GOVERNMENTS - 1);
        let total = tables.total_tax[g];
        let empire = Fixed::from_int(tables.empire_tax[g] * total).div_int(10000);
        let system = Fixed::from_int(tables.system_tax[g] * total).div_int(10000);
        let planet = Fixed::from_int(total).div_int(100) - (empire + system);
        Self {
            empire,
            system,
            planet,
        }
    }
}

impl StableHash for TaxRates {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.empire);
        h.value(&self.system);
        h.value(&self.planet);
    }
}

/// The starting government (`0x685140`): a draw among the governments the
/// race's series allows, each weighted by the square of how much the
/// species likes it (`SpecGovernment`). Governments it does not like
/// (weight 0 or less) are never drawn; if it likes none, the series' first
/// government. A race with no series draws from all eleven.
pub fn starting_government(
    tables: &GovernmentTables,
    species: i64,
    series: Option<u8>,
    rng: &mut GameRng,
) -> u8 {
    let (first, last) = series
        .and_then(|s| SERIES.get(usize::from(s)))
        .copied()
        .unwrap_or((0, GOVERNMENTS as u8 - 1));
    let prefs = usize::try_from(species)
        .ok()
        .and_then(|s| tables.preference.get(s));
    // The original's weighted list (`0x4201c0`) inserts each entry at the
    // front, so the draw walks the governments last to first.
    let weights: Vec<(u8, i64)> = (first..=last)
        .rev()
        .filter_map(|g| {
            let w = prefs.map_or(0, |p| p[usize::from(g)]);
            (w > 0).then_some((g, w))
        })
        .collect();
    let total: i64 = weights.iter().map(|&(_, w)| w * w).sum();
    if total == 0 {
        return first;
    }
    let r = rng.range_i64(0, total);
    let mut sum = 0;
    for &(g, w) in &weights {
        sum += w * w;
        if r < sum {
            return g;
        }
    }
    first
}

/// The viceroy's new tax rate for a planet, in thousandths (`0x6436d0`).
///
/// It compares how far the planet's total rate (planet, system and empire)
/// is above the government's normal total with how far unrest allows
/// (`UnrestTaxAdjustment`), and moves the planet's rate toward that by at
/// most 1 % a turn, never above 45 %.
pub fn viceroy_rate(
    tables: &GovernmentTables,
    government: u8,
    rates: &TaxRates,
    planet_rate: Fixed,
    unrest: i64,
) -> i64 {
    let current = (planet_rate * Fixed::from_int(1000)).trunc();
    let total = planet_rate + rates.system + rates.empire;
    let normal = tables
        .total_tax
        .get(usize::from(government))
        .copied()
        .unwrap_or(0);
    let over = (total * Fixed::from_int(1000) - Fixed::from_int(normal * 10)).trunc();
    let allowed = tables.tax_adjustment(unrest) * 10;
    let next = match allowed.cmp(&over) {
        std::cmp::Ordering::Equal => current,
        std::cmp::Ordering::Less => current - (over - allowed).min(VICEROY_STEP),
        std::cmp::Ordering::Greater => current + (allowed - over).min(VICEROY_STEP),
    };
    next.min(MAX_PLANET_TAX)
}

/// Tags taxes read.
pub mod tags {
    use super::Tag;

    /// Tax collection on the planet.
    pub const PLANET_COLLECTION: Tag = Tag::new("mTaxColl");
    /// Tax collection from the system and empire.
    pub const COLLECTION: Tag = Tag::new("gTaxColl");
}

/// What a planet pays in taxes this turn (`tPlanet` slot 41, `0x6b4ab0`):
/// its gross product times its own tax rate, times the collection
/// multipliers, truncated. The original also taxes a second planet value
/// (planet `+0x38`, the sum of its children's slot 23) the same way; a
/// planet has no children yet, so it is 0 here.
pub fn planet_taxes(gross_product: i64, rate: Fixed, mods: &Modifiers) -> i64 {
    let base = Fixed::from_raw(gross_product.saturating_mul(rate.raw()));
    let mul = mods.mul(tags::PLANET_COLLECTION) * mods.mul(tags::COLLECTION);
    (base * mul).trunc()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> GovernmentTables {
        let mut prefs = [0; GOVERNMENTS];
        prefs[5] = 1;
        prefs[6] = 3;
        GovernmentTables {
            preference: vec![prefs],
            total_tax: [40; GOVERNMENTS],
            empire_tax: [25; GOVERNMENTS],
            system_tax: [15; GOVERNMENTS],
            race_series: Vec::new(),
            unrest_tax_adjustment: vec![(0, 3), (20, -1)],
        }
    }

    #[test]
    fn tax_split() {
        let r = TaxRates::new(&tables(), 6);
        assert_eq!(r.empire, Fixed::from_ratio(1, 10).unwrap());
        assert_eq!(r.system, Fixed::from_ratio(6, 100).unwrap());
        // 0.40 - 0.16, each rounded down to 1/65536 first.
        assert_eq!(
            r.planet,
            Fixed::from_int(40).div_int(100) - (r.empire + r.system)
        );
    }

    #[test]
    fn government_draw_follows_squared_weights() {
        let t = tables();
        let mut counts = [0u32; GOVERNMENTS];
        let mut rng = GameRng::new(7);
        for _ in 0..10_000 {
            counts[usize::from(starting_government(&t, 0, Some(2), &mut rng))] += 1;
        }
        // Weights 1 and 3: one in ten Corporate, nine in ten Democracy.
        assert_eq!(counts[5] + counts[6], 10_000);
        assert!((800..1200).contains(&counts[5]), "{counts:?}");
        // A series the species likes nothing in gives its first government.
        assert_eq!(starting_government(&t, 0, Some(3), &mut rng), 9);
        // An unknown species likes nothing.
        assert_eq!(starting_government(&t, 5, Some(1), &mut rng), 1);
    }

    #[test]
    fn viceroy_steps_toward_allowed_rate() {
        let t = tables();
        let r = TaxRates::new(&t, 6);
        // Total 16 %, normal 40 %, allowed 3 points over: raise by 1 %.
        assert_eq!(viceroy_rate(&t, 6, &r, Fixed::ZERO, 0), 10);
        // Within a step of the target: land on it.
        let near = Fixed::from_int(265).div_int(1000);
        let at = viceroy_rate(&t, 6, &r, near, 0);
        assert!((269..=270).contains(&at), "{at}");
        // High unrest: lower it. 0.30 is stored a little under, so it reads
        // back as 299 thousandths, as in the original.
        let high = Fixed::from_int(30).div_int(100);
        assert_eq!(viceroy_rate(&t, 6, &r, high, 50), 289);
        // Never above 45 %.
        let mut big = t.clone();
        big.unrest_tax_adjustment = vec![(0, 90)];
        let top = Fixed::from_int(445).div_int(1000);
        assert_eq!(viceroy_rate(&big, 6, &r, top, 0), MAX_PLANET_TAX);
    }

    #[test]
    fn taxes_on_gross_product() {
        let rate = Fixed::from_int(2).div_int(10);
        assert_eq!(planet_taxes(1000, rate, &Modifiers::default()), 199);
        assert_eq!(planet_taxes(0, rate, &Modifiers::default()), 0);
    }
}
