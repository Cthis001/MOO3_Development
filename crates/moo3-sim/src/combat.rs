//! Space combat (plan 5.1): how a weapon fires, ported from the original's
//! weapon component (`tSC_Weapon`, its query handler `0x53f890`). See
//! `docs/reverse-engineering/combat-and-columns.md`.
//!
//! A weapon has a chance to hit and a damage, both by distance. The chance
//! is its accuracy up to the accuracy fall-off start, then falls in a
//! straight line to nothing at the fall-off end. Damage is the near damage
//! up to the damage fall-off start and the far damage from its end, in a
//! straight line between. Each time a weapon fires it rolls once a shot,
//! 0 to 999, against the chance in thousandths.

use moo3_core::{Fixed, GameRng};
use moo3_data::rules::combat::WeaponStats;

use crate::modifiers::fixed_from_f64;

/// A weapon's combat numbers, as the original copies them into the
/// weapon component when a ship enters combat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weapon {
    pub max_accuracy: Fixed,
    pub accuracy_start: Fixed,
    pub accuracy_end: Fixed,
    pub near_damage: Fixed,
    pub far_damage: Fixed,
    pub damage_start: Fixed,
    pub damage_end: Fixed,
    /// Shots each time it fires.
    pub shots: u32,
    /// Seconds between firings.
    pub fire_delay: Fixed,
}

impl Weapon {
    pub fn from_stats(s: &WeaponStats) -> Self {
        Self {
            max_accuracy: fixed_from_f64(s.max_accuracy),
            accuracy_start: fixed_from_f64(s.accuracy_falloff_start),
            accuracy_end: fixed_from_f64(s.accuracy_falloff_end),
            near_damage: fixed_from_f64(s.near_damage),
            far_damage: fixed_from_f64(s.far_damage),
            damage_start: fixed_from_f64(s.damage_falloff_start),
            damage_end: fixed_from_f64(s.damage_falloff_end),
            shots: s.multifire.max(0.0) as u32,
            fire_delay: fixed_from_f64(s.fire_delay),
        }
    }
}

/// The circumstances of one firing, as the combat code fills in its
/// fire-weapons query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shot {
    /// Distance to the target.
    pub distance: Fixed,
    /// Multiplies the weapon's accuracy.
    pub accuracy_mod: Fixed,
    /// Multiply near and far damage. The original applies them only when
    /// the target is inside the fall-off start or beyond its end; in
    /// between it uses the plain values.
    pub near_mod: Fixed,
    pub far_mod: Fixed,
    /// A setting of the query (`+0xa0`) whose meaning is not decoded: at 0
    /// both fall-off ends are doubled, at 2 or more accuracy is 0.7 times.
    pub mode: Fixed,
}

impl Shot {
    /// At `distance`, with no modifiers, in the setting that changes
    /// nothing.
    pub fn at(distance: Fixed) -> Self {
        Self {
            distance,
            accuracy_mod: Fixed::ONE,
            near_mod: Fixed::ONE,
            far_mod: Fixed::ONE,
            mode: Fixed::ONE,
        }
    }
}

fn lerp_down(top: Fixed, start: Fixed, end: Fixed, at: Fixed) -> Fixed {
    let span = end - start;
    top - (top * (at - start))
        .checked_div(span)
        .unwrap_or(Fixed::ZERO)
}

/// Chance to hit in thousandths, truncated.
pub fn hit_chance(w: &Weapon, s: &Shot) -> i64 {
    let mut end = w.accuracy_end;
    let mut accuracy = w.max_accuracy;
    if s.mode == Fixed::ZERO {
        end = end * Fixed::from_int(2);
    }
    if s.mode >= Fixed::from_int(2) {
        accuracy = accuracy * Fixed::from_raw(45875); // 0.7, as the original rounds it
    }
    let accuracy = accuracy * s.accuracy_mod;
    let at = if s.distance >= end {
        Fixed::ZERO
    } else if s.distance <= w.accuracy_start {
        accuracy
    } else {
        lerp_down(accuracy, w.accuracy_start, end, s.distance)
    };
    (at * Fixed::from_int(1000)).trunc()
}

/// Damage of one hit.
pub fn damage(w: &Weapon, s: &Shot) -> Fixed {
    let mut end = w.damage_end;
    if s.mode == Fixed::ZERO {
        end = end * Fixed::from_int(2);
    }
    if s.distance >= end {
        w.far_damage * s.far_mod
    } else if s.distance <= w.damage_start {
        w.near_damage * s.near_mod
    } else {
        let span = end - w.damage_start;
        w.near_damage
            + ((w.far_damage - w.near_damage) * (s.distance - w.damage_start))
                .checked_div(span)
                .unwrap_or(Fixed::ZERO)
    }
}

/// What one firing did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volley {
    /// Damage of each hit.
    pub damage: Fixed,
    pub hits: u32,
    pub misses: u32,
}

/// Fire once: a roll per shot.
pub fn fire(w: &Weapon, s: &Shot, rng: &mut GameRng) -> Volley {
    let chance = hit_chance(w, s);
    let hits = (0..w.shots)
        .filter(|_| rng.range_i64(0, 1000) < chance)
        .count() as u32;
    Volley {
        damage: damage(w, s),
        hits,
        misses: w.shots - hits,
    }
}

/// When the weapon can fire again: the original adds the fire delay times
/// 100 to the combat clock.
pub fn next_fire(now: i64, w: &Weapon) -> i64 {
    now + (w.fire_delay * Fixed::from_int(100)).trunc()
}

/// Expected damage a second at `distance`, which the AI uses to judge
/// ranges (the same handler's estimate): chance times shots over the fire
/// delay times the damage. Here the damage modifiers apply at every
/// distance.
pub fn damage_rate(w: &Weapon, s: &Shot) -> Fixed {
    let accuracy = w.max_accuracy * s.accuracy_mod;
    let chance = if s.distance >= w.accuracy_end {
        Fixed::ZERO
    } else if s.distance <= w.accuracy_start {
        accuracy
    } else {
        lerp_down(accuracy, w.accuracy_start, w.accuracy_end, s.distance)
    };
    let mut rate = chance * Fixed::from_int(i64::from(w.shots));
    if w.fire_delay != Fixed::ZERO {
        rate = rate.checked_div(w.fire_delay).unwrap_or(rate);
    }
    let near = w.near_damage * s.near_mod;
    let far = w.far_damage * s.far_mod;
    let hit = if s.distance >= w.damage_end {
        far
    } else if s.distance <= w.damage_start {
        near
    } else {
        near + ((far - near) * (s.distance - w.damage_start))
            .checked_div(w.damage_end - w.damage_start)
            .unwrap_or(Fixed::ZERO)
    };
    hit * rate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    /// Made-up numbers: accuracy 0.75 to 1000, gone by 3000; damage 10
    /// to 1000, 2 from 3000.
    fn beam() -> Weapon {
        Weapon {
            max_accuracy: Fixed::from_ratio(3, 4).unwrap(),
            accuracy_start: f(1000),
            accuracy_end: f(3000),
            near_damage: f(10),
            far_damage: f(2),
            damage_start: f(1000),
            damage_end: f(3000),
            shots: 2,
            fire_delay: Fixed::from_ratio(5, 2).unwrap(),
        }
    }

    #[test]
    fn chance_falls_to_nothing() {
        let w = beam();
        assert_eq!(hit_chance(&w, &Shot::at(f(500))), 750);
        assert_eq!(hit_chance(&w, &Shot::at(f(1000))), 750);
        assert_eq!(hit_chance(&w, &Shot::at(f(2000))), 375);
        assert_eq!(hit_chance(&w, &Shot::at(f(3000))), 0);
        // Setting 0 doubles the reach; 2 or more costs accuracy.
        let doubled = Shot {
            mode: Fixed::ZERO,
            ..Shot::at(f(3000))
        };
        // Reach doubles to 6000: 0.75 less 0.75 x 2000/5000.
        assert_eq!(hit_chance(&w, &doubled), 450);
        let worse = Shot {
            mode: f(2),
            ..Shot::at(f(500))
        };
        assert_eq!(hit_chance(&w, &worse), 524);
    }

    #[test]
    fn damage_falls_to_far() {
        let w = beam();
        assert_eq!(damage(&w, &Shot::at(f(0))), f(10));
        assert_eq!(damage(&w, &Shot::at(f(2000))), f(6));
        assert_eq!(damage(&w, &Shot::at(f(4000))), f(2));
        // The modifiers count only outside the fall-off.
        let s = |d| Shot {
            near_mod: f(2),
            far_mod: f(3),
            ..Shot::at(f(d))
        };
        assert_eq!(damage(&w, &s(0)), f(20));
        assert_eq!(damage(&w, &s(2000)), f(6));
        assert_eq!(damage(&w, &s(5000)), f(6));
    }

    #[test]
    fn firing_rolls_each_shot() {
        let w = beam();
        let mut rng = GameRng::new(4);
        let mut hits = 0;
        for _ in 0..1000 {
            let v = fire(&w, &Shot::at(f(500)), &mut rng);
            assert_eq!(v.hits + v.misses, 2);
            assert_eq!(v.damage, f(10));
            hits += v.hits;
        }
        assert!((1400..1600).contains(&hits), "{hits}");
        assert_eq!(fire(&w, &Shot::at(f(9000)), &mut rng).hits, 0);
        assert_eq!(next_fire(1000, &w), 1250);
    }

    #[test]
    fn damage_rate_for_the_ai() {
        let w = beam();
        // 0.75 x 2 shots / 2.5 s x 10 damage = 6 a second.
        assert_eq!(damage_rate(&w, &Shot::at(f(0))).round(), 6);
        assert_eq!(damage_rate(&w, &Shot::at(f(3000))), Fixed::ZERO);
    }
}
