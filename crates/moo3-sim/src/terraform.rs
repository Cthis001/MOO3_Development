//! Terraforming: a planet's fourth spending category moves its climate
//! toward its race's ideal, and upkeep lets it drift back (planet slots
//! `0x1e0` to `0x1ec`, `0x568` to `0x574`, run from slot 45). See
//! `docs/reverse-engineering/terraforming.md`.
//!
//! The climate is a point (temperature index, atmosphere). The distance
//! moved from the planet's own climate sets the price: every `step` of
//! distance costs `first × multiplier^k` for the `k`-th step, times
//! (regions + `TFormCst` adds) × the `TFormCst` products. An empire can
//! move a planet at most `TFormRin` climate classes from where it started,
//! and into Paradise only with `TFormPar`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6c9bd0: A climate point's distance table by index.

use moo3_core::Fixed;
use moo3_data::rules::population::{PopulationTables, TerraformCost};
use moo3_data::rules::SpeciesHabitability;

use crate::modifiers::{Modifiers, Tag};
use crate::population::{class_of, climate, distance};
use crate::system::Body;

/// The terraforming tags.
pub mod tags {
    use crate::modifiers::Tag;
    /// Classes a planet can be moved (empire slot `0x358`).
    pub const RINGS: Tag = Tag::new("TFormRin");
    /// Above 0: Paradise can be reached (empire slot `0x35c`).
    pub const PARADISE: Tag = Tag::new("TFormPar");
    /// The cost.
    pub const COST: Tag = Tag::new("TFormCst");
}

/// The highest `TFormRin` level used (the clamp at `0x926460`).
pub const MAX_LEVEL: u8 = 7;

/// What terraforming a planet for one race reads.
#[derive(Debug, Clone, Copy)]
pub struct Terraform<'a> {
    pub cost: &'a TerraformCost,
    pub tables: &'a PopulationTables,
    /// The species with the most people there (planet slot `0x2a8`).
    pub species: &'a SpeciesHabitability,
    /// `TFormRin` adds, rounded, 0 to 7 (empire slot `0x358`, `0x676460`).
    pub level: u8,
    /// `TFormPar` (its `=` entries summed, `0x4181f0`) above 0, rounded
    /// (empire slot `0x35c`, `0x676510`).
    pub paradise: bool,
    /// The planet's regions plus the `TFormCst` adds.
    pub scale: Fixed,
    /// The `TFormCst` products.
    pub factor: Fixed,
}

impl<'a> Terraform<'a> {
    /// With the owner's modifiers for a planet of `regions` regions.
    pub fn new(
        cost: &'a TerraformCost,
        tables: &'a PopulationTables,
        species: &'a SpeciesHabitability,
        mods: &Modifiers,
        regions: usize,
    ) -> Self {
        let level = level(mods);
        let paradise = set_sum(mods, tags::PARADISE).round() > 0;
        Self {
            cost,
            tables,
            species,
            level,
            paradise,
            scale: Fixed::from_int(regions as i64) + mods.add(tags::COST),
            factor: mods.mul(tags::COST),
        }
    }

    fn ideal(&self) -> [i64; 2] {
        [
            self.species.temperature_factor,
            self.species.atmosphere_factor,
        ]
    }

    fn row(&self) -> (Fixed, Fixed) {
        self.cost.levels[usize::from(self.level)]
    }

    fn scaled(&self, v: Fixed) -> Fixed {
        v * self.scale * self.factor
    }

    /// The climate class now (body slot 23, `0x6b1430`).
    pub fn class_now(&self, body: &Body) -> u8 {
        let [t, a] = climate(body);
        class_of(self.tables, distance(self.ideal(), t, a))
    }

    /// The climate class of the planet's own climate (planet slot `0x1d8`,
    /// `0x694050` and `0x6ca860`).
    pub fn class_before(&self, body: &Body) -> u8 {
        let own = own(body);
        let [it, ia] = self.ideal();
        let (dt, da) = (it - own[0], ia - own[1]);
        class_of(self.tables, dt * dt + da * da)
    }

    /// How far the climate has been moved from its own, and the price
    /// step it is in.
    fn moved(&self, body: &Body) -> (Fixed, i64) {
        let [t, a] = climate(body);
        let d = Fixed::from_int(distance(own(body), t, a)).sqrt();
        let step = d.checked_div(self.cost.step).map_or(0, Fixed::trunc);
        (d, step)
    }

    /// The price of step `k`: the first step's, times the multiplier `k`
    /// times.
    fn price(&self, k: i64) -> Fixed {
        let (mult, first) = self.row();
        let mut p = first;
        for _ in 0..k {
            p = p * mult;
        }
        p
    }

    /// What has been done is worth (planet slot `0x570`, `0x6952b0`):
    /// each whole step at its price, the part of the step it is in at that
    /// step's price, scaled.
    pub fn worth(&self, body: &Body) -> Fixed {
        let (mult, first) = self.row();
        let (d, k) = self.moved(body);
        let mut total = Fixed::ZERO;
        let mut p = first;
        for _ in 0..k {
            total += p;
            p = p * mult;
        }
        let part = d - Fixed::from_int(k) * self.cost.step;
        total += part.checked_div(self.cost.step).unwrap_or(Fixed::ZERO) * p;
        self.scaled(total)
    }

    /// Upkeep (slot `0x574`, `0x6956d0`): the worth times the upkeep share.
    pub fn upkeep(&self, body: &Body) -> Fixed {
        self.worth(body) * self.cost.upkeep
    }

    /// What moving the climate `x` further costs (slot `0x568`,
    /// `0x694080`): the rest of the current step at its price, and the
    /// remainder, however long, at the next step's price.
    pub fn cost(&self, body: &Body, x: Fixed) -> Fixed {
        if x == Fixed::ZERO {
            return x;
        }
        let (mult, _) = self.row();
        let (d, k) = self.moved(body);
        let mut p = self.price(k);
        let step = self.cost.step;
        let rest = step - (d - Fixed::from_int(k) * step);
        let mut x = x;
        let mut total = Fixed::ZERO;
        if rest < x {
            total += rest.checked_div(step).unwrap_or(Fixed::ZERO) * p;
            p = p * mult;
            x -= rest;
        }
        total += x.checked_div(step).unwrap_or(Fixed::ZERO) * p;
        self.scaled(total)
    }

    /// Whether the planet can be moved further (slot `0x1ec`,
    /// `0x695770`): not in Paradise, not in Sweet Spot without `TFormPar`,
    /// and moved fewer classes than the level.
    pub fn possible(&self, body: &Body) -> bool {
        let now = self.class_now(body);
        if now == 0 || (now == 1 && !self.paradise) {
            return false;
        }
        i64::from(self.class_before(body)) - i64::from(now) < i64::from(self.level)
    }

    /// What finishing would cost (slot `0x1e8`, `0x695070`), 0 when it
    /// is not possible. The target class is the planet's own class less
    /// the level (and less one more with `TFormPar`); from Sweet Spot it is
    /// one class better than its own. The distance priced is
    /// `sqrt(d² − limit)`, with `d²` from the planet's own climate to the
    /// ideal and `limit` the target class's squared limit (as the
    /// original computes it).
    pub fn to_finish(&self, body: &Body) -> Fixed {
        if !self.possible(body) {
            return Fixed::ZERO;
        }
        let now = self.class_now(body);
        let before = i64::from(self.class_before(body));
        let steps = if now == 1 {
            i64::from(self.paradise)
        } else {
            let n = if self.paradise { before } else { before - 1 };
            // An unsigned compare: below 0 is past the level.
            if n < 0 || i64::from(self.level) <= n {
                i64::from(self.level)
            } else {
                n
            }
        };
        let target = before - steps;
        let limit = if target == -1 {
            0
        } else {
            self.tables.ring_limits[target.clamp(0, 7) as usize]
        };
        let own = own(body);
        let [it, ia] = self.ideal();
        let (dt, da) = (own[0] - it, own[1] - ia);
        let d2 = dt * dt + da * da;
        if d2 <= limit {
            return Fixed::ZERO;
        }
        let r = self.cost(body, Fixed::from_int(d2 - limit).sqrt());
        r.max(Fixed::ZERO)
    }

    /// Spend `money` moving the climate toward `target` (slot `0x56c`,
    /// `0x694510`), at most what finishing costs. Returns the money left.
    /// The rest of the current step is bought first; each further whole
    /// step moves only as far as that first rest (as the original does),
    /// and the money left buys part of a step.
    pub fn spend(&self, body: &mut Body, money: i64, target: [i64; 2]) -> i64 {
        let full = self.to_finish(body).trunc();
        let m = money.min(full);
        if m <= 0 {
            return money;
        }
        let left = money - m;
        let mut m = Fixed::from_int(m);
        let (mult, _) = self.row();
        let (d, k) = self.moved(body);
        let step = self.cost.step;
        let mut p = self.price(k);
        let rest = step - (d - Fixed::from_int(k) * step);
        let mut cost = self.scaled(rest.checked_div(step).unwrap_or(Fixed::ZERO) * p);
        if m >= cost {
            while m >= cost {
                m -= cost;
                move_toward(body, rest, target);
                p = p * mult;
                cost = self.scaled(p);
                if cost <= Fixed::ZERO {
                    return left;
                }
            }
            let part = m.checked_div(cost).unwrap_or(Fixed::ZERO) * step;
            move_toward(body, part, target);
        } else if let Some(share) = m.checked_div(cost) {
            move_toward(body, share * rest, target);
        }
        left
    }

    /// The money estimate (planet slot `0x1e4`, `0x6955b0`) without
    /// clearing specials: the upkeep, at most what finishing would cost
    /// once the upkeep had moved the climate back.
    pub fn estimate(&self, body: &Body) -> Fixed {
        let upkeep = self.upkeep(body);
        let mut after = body.clone();
        self.spend(&mut after, upkeep.trunc(), own(body));
        upkeep.min(self.to_finish(&after))
    }

    /// A turn's terraforming (in planet slot 45): upkeep, which the planet
    /// does not pay for, moves the climate back toward its own; then
    /// `money` (category 4) moves it toward the race's ideal, when the
    /// class is less than the level above where it started (as the
    /// original compares it). Returns what was spent.
    /// Also says whether category 4's step changed the climate class
    /// (slot `0x5c` before and after it), when the planet's specials face
    /// [`crate::specials::terraform_survival`].
    pub fn turn(&self, body: &mut Body, money: i64) -> (i64, bool) {
        let upkeep = self.upkeep(body).trunc();
        if upkeep != 0 {
            self.spend(body, upkeep, own(body));
        }
        if money == 0 {
            return (0, false);
        }
        let now = self.class_now(body);
        if i64::from(now) - i64::from(self.class_before(body)) >= i64::from(self.level) {
            return (0, false);
        }
        let spent = money - self.spend(body, money, self.ideal());
        (spent, self.class_now(body) != now)
    }
}

/// The `TFormRin` level: its adds, rounded, 0 to 7 (empire slot `0x358`,
/// `0x676460`). Population limits shift the climate class by it too.
pub fn level(mods: &Modifiers) -> u8 {
    mods.add(tags::RINGS).round().clamp(0, i64::from(MAX_LEVEL)) as u8
}

/// The planet's own climate (planet `+0x79` and `+0x7a`).
pub fn own(body: &Body) -> [i64; 2] {
    [
        i64::from(body.temperature_index),
        i64::from(body.atmosphere),
    ]
}

/// `0x4181f0`: every `=` entry for `tag`, summed.
fn set_sum(mods: &Modifiers, tag: Tag) -> Fixed {
    mods.0
        .iter()
        .filter(|e| e.tag == tag && e.op == crate::modifiers::Combine::Set)
        .fold(Fixed::ZERO, |a, e| a + e.value)
}

/// Move the climate `x` toward `target` in a straight line, stopping there
/// (planet slot `0x1e0`, `0x694c60`).
pub fn move_toward(body: &mut Body, x: Fixed, target: [i64; 2]) {
    if x == Fixed::ZERO {
        return;
    }
    let [t, a] = climate(body);
    let goal = [Fixed::from_int(target[0]), Fixed::from_int(target[1])];
    if t == goal[0] && a == goal[1] {
        return;
    }
    let (dt, da) = (goal[0] - t, goal[1] - a);
    let len = (dt * dt + da * da).sqrt();
    let next = if x > len {
        goal
    } else {
        let along = |d: Fixed| (d * x).checked_div(len).unwrap_or(Fixed::ZERO);
        [t + along(dt), a + along(da)]
    };
    body.terraformed = Some(next);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::Combine;
    use crate::system::Region;

    fn cost() -> TerraformCost {
        let f = Fixed::from_int;
        TerraformCost {
            step: f(8),
            upkeep: f(5).div_int(100),
            levels: [(f(2), f(100)); 9],
        }
    }

    fn tables() -> PopulationTables {
        let mut ring_limits = [0i64; 8];
        // Classes every 10 points of distance: limits 100, 400, 900 ...
        for (i, l) in ring_limits.iter_mut().enumerate() {
            let r = 10 * (i as i64 + 1);
            *l = r * r;
        }
        PopulationTables {
            ring_limits,
            cap_by_class: [Fixed::ONE; 8],
            cap_by_size: [Fixed::ONE; 13],
            subterranean: [Fixed::ZERO; 13],
            fly: [Fixed::ZERO; 12],
            aquatic: [Fixed::ZERO; 10],
            ecosystem: [Fixed::ONE; 6],
            fertility: [[3; 8]; 5],
            growth_rate: [Fixed::ZERO; 10],
            preferred_gravity: vec![2],
            terraform: cost(),
        }
    }

    fn species() -> SpeciesHabitability {
        SpeciesHabitability {
            species: 0,
            name: "Testoid".into(),
            atmosphere_factor: 50,
            temperature_factor: 50,
        }
    }

    /// A one-region planet whose own climate is `distance` straight
    /// above the ideal in temperature.
    fn body(distance: u8) -> Body {
        Body {
            size: 1,
            minerals: 0,
            biodiversity: 0,
            gravity: 0,
            atmosphere: 50,
            temperature: Fixed::ZERO,
            temperature_index: 50 + distance,
            look: None,
            terraformed: None,
            destroyed: false,
            regions: vec![Region {
                holder: None,
                terrain: 0,
                ecosystem: 0,
                population: Fixed::ZERO,
                people: None,
                areas: Default::default(),
                unrest: Fixed::ZERO,
                unrest_state: 0,
                buildings: Vec::new(),
                area_buildings: Default::default(),
                labourers: Default::default(),
                eco_raised: 0,
                eco_new: 0,
                infrastructure: Fixed::ONE,
                specials: Vec::new(),
                marked: Default::default(),
            }],
        }
    }

    fn mods(rings: i64, paradise: bool) -> Modifiers {
        let mut m = Modifiers::default();
        m.push(tags::RINGS, Combine::Add, Fixed::from_int(rings));
        if paradise {
            m.push(tags::PARADISE, Combine::Set, Fixed::ONE);
        }
        m
    }

    #[test]
    fn classes_limit_what_can_be_done() {
        let (c, t, s) = (cost(), tables(), species());
        let b = body(35); // 35² = 1225: class 3 (over 900, at most 1600).
        let none = Terraform::new(&c, &t, &s, &mods(0, false), 1);
        assert_eq!(none.class_now(&b), 3);
        assert!(!none.possible(&b));
        assert_eq!(none.to_finish(&b), Fixed::ZERO);
        let two = Terraform::new(&c, &t, &s, &mods(2, false), 1);
        assert!(two.possible(&b));
        // Target class 3 - 2 = 1: limit 400, sqrt(1225 - 400) = 28.72...
        // From the start: 8 at 100 a step (100), then 20.72 at 200 a
        // step (518), scaled by one region.
        let x = Fixed::from_int(825).sqrt();
        assert_eq!(two.to_finish(&b), two.cost(&b, x));
        let expect = Fixed::from_int(100)
            + (x - Fixed::from_int(8))
                .checked_div(Fixed::from_int(8))
                .unwrap()
                * Fixed::from_int(200);
        assert_eq!(two.to_finish(&b), expect);
        // Sweet Spot needs TFormPar to go further.
        let near = body(15);
        assert_eq!(two.class_now(&near), 1);
        assert!(!two.possible(&near));
        assert!(Terraform::new(&c, &t, &s, &mods(2, true), 1).possible(&near));
    }

    #[test]
    fn money_moves_the_climate_and_upkeep_moves_it_back() {
        let (c, t, s) = (cost(), tables(), species());
        let tf = Terraform::new(&c, &t, &s, &mods(2, false), 1);
        let mut b = body(35);
        // 50 AU buys half the first step: 4 points of distance.
        assert_eq!(tf.turn(&mut b, 50).0, 50);
        assert_eq!(
            b.terraformed,
            Some([Fixed::from_int(81), Fixed::from_int(50)])
        );
        assert_eq!(tf.worth(&b), Fixed::from_int(50));
        // Upkeep is 5% of 50 = 2.5, truncated to 2 AU, which moves it back
        // 0.16, to 81.16. The distance moved is read truncated (3.84² =
        // 14.7 reads as 14, so 3.74), so 53.2 AU finish the step (4.26
        // points) and the other 96.8 buy 3.87 at 200 a step: about 73.03.
        let (spent, _) = tf.turn(&mut b, 150);
        assert_eq!(spent, 150);
        let [temp, _] = b.terraformed.unwrap();
        let near = |v: Fixed, x: &str| {
            (v - Fixed::parse_decimal(x).unwrap()).abs() < Fixed::parse_decimal("0.01").unwrap()
        };
        assert!(near(temp, "73.03"), "{}", temp.to_f64());
        // Nothing moves a planet that is not being terraformed.
        let mut still = body(35);
        let none = Terraform::new(&c, &t, &s, &mods(0, false), 1);
        assert_eq!(none.turn(&mut still, 500), (0, false));
        assert_eq!(still.terraformed, None);
    }

    #[test]
    fn the_climate_stops_at_its_target() {
        let mut b = body(10);
        move_toward(&mut b, Fixed::from_int(30), [50, 50]);
        assert_eq!(
            b.terraformed,
            Some([Fixed::from_int(50), Fixed::from_int(50)])
        );
        move_toward(&mut b, Fixed::from_int(3), [50, 54]);
        assert_eq!(
            b.terraformed,
            Some([Fixed::from_int(50), Fixed::from_int(53)])
        );
    }
}
