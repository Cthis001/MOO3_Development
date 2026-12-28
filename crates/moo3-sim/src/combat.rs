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

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x53f6e0: Ship hull damage, repair and copying of its values, by state.
// - 0x53f799: Ship hull damage, repair and copying of its values, by state.
// - 0x53f7af: Ship hull damage, repair and copying of its values, by state.
// - 0x53f7f9: Ship hull damage, repair and copying of its values, by state.
// - 0x53f83a: Ship hull damage, repair and copying of its values, by state.

use moo3_core::{Fixed, GameRng};
use moo3_data::rules::combat::{ShipWeapon, WeaponStats};
use moo3_data::ships;

use crate::modifiers::fixed_from_f64;

/// A weapon's combat numbers, as the original copies them into the
/// weapon component when a ship enters combat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Weapon {
    pub max_accuracy: Fixed,
    pub accuracy_start: Fixed,
    pub accuracy_end: Fixed,
    pub near_damage: Fixed,
    pub far_damage: Fixed,
    pub damage_start: Fixed,
    pub damage_end: Fixed,
    /// How far a hit's damage can fall short (`DmgDelta`, [`Weapon::roll`]).
    /// `None`: every hit does all of it, as until network protocol 64.
    pub damage_delta: Option<Fixed>,
    /// Shots each time it fires.
    pub shots: u32,
    /// Seconds between firings.
    pub fire_delay: Fixed,
    /// Multiplies what a shield blocks of its hits (`ShldPen`).
    pub shield_penetration: Fixed,
    /// Multiplies an armor's chance to block its hits (`ArmrPier`).
    pub armor_piercing: Fixed,
    /// How its shots look and sound (`Visual`, an `SCD_Effects` id; 0
    /// for none). Nothing in the battle depends on it.
    pub visual: u16,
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
            damage_delta: Some(fixed_from_f64(s.damage_delta)),
            shots: s.multifire.max(0.0) as u32,
            fire_delay: fixed_from_f64(s.fire_delay),
            shield_penetration: fixed_from_f64(s.shield_penetration),
            armor_piercing: fixed_from_f64(s.armor_piercing),
            visual: 0,
        }
    }

    /// A weapon as a ship design carries it: all its stats as its mount and
    /// modifications leave them, shots and fire delay too (`0x520260` reads
    /// both from the design, at `+0xa8` and `+0xb0`), and the look of its
    /// `WeaponsTable` row. `None` if the row is missing.
    pub fn from_design(w: &ships::Weapon, table: &[WeaponRow]) -> Option<Self> {
        let row = table.iter().find(|r| r.index == w.kind)?;
        let s = w.stats();
        let fx = |v: ships::Fixed| Fixed::from_raw(v.raw());
        Some(Self {
            max_accuracy: fx(s.max_accuracy),
            accuracy_start: fx(s.accuracy_falloff_start),
            accuracy_end: fx(s.accuracy_falloff_end),
            near_damage: fx(s.near_damage),
            far_damage: fx(s.far_damage),
            damage_start: fx(s.damage_falloff_start),
            damage_end: fx(s.damage_falloff_end),
            damage_delta: Some(fx(s.damage_delta)),
            shots: u32::from(w.mode),
            fire_delay: fx(w.value2),
            shield_penetration: fx(s.shield_penetration),
            armor_piercing: fx(s.armor_piercing),
            visual: row.visual,
        })
    }

    /// A missile warhead or fighter weapon as a design carries it. Its 14
    /// values are, as far as they match the `MissileInfo` and
    /// `fighterweapons` columns: 0 not known (it scales with the
    /// missile's size), then `MaxAccry`, `AccDisSt`, `AccDisEn`,
    /// `NearDamg`, `FarDamag`, `DmgDisSt`, `DmgDisEn`, `DmgDelta`,
    /// `ArmrPier`, `ShldPen` (the last two in the order ship weapons use),
    /// 11 not known, `Multfire` and `FireDlay`.
    pub fn from_warhead(w: &ships::Warhead) -> Self {
        let v = &w.values;
        let fx = |v: ships::Fixed| Fixed::from_raw(v.raw());
        Self {
            max_accuracy: fx(v[1]),
            accuracy_start: fx(v[2]),
            accuracy_end: fx(v[3]),
            near_damage: fx(v[4]),
            far_damage: fx(v[5]),
            damage_start: fx(v[6]),
            damage_end: fx(v[7]),
            damage_delta: Some(fx(v[8])),
            shots: u32::try_from(fx(v[12]).trunc()).unwrap_or(0),
            fire_delay: fx(v[13]),
            armor_piercing: fx(v[9]),
            shield_penetration: fx(v[10]),
            visual: 0,
        }
    }

    /// What one hit of so much damage does: a whole number from the damage
    /// less the weapon's delta up to the damage (`0x470a30`).
    pub fn roll(&self, damage: Fixed, rng: &mut GameRng) -> Fixed {
        let Some(delta) = self.damage_delta else {
            return damage;
        };
        let least = (damage - delta).trunc().max(0);
        Fixed::from_int(rng.range_i64(least, damage.trunc() + 1))
    }

    /// The hit this weapon makes on a target, for [`Defenses::take`].
    pub fn hit(&self, damage: Fixed, time: i64) -> Hit {
        Hit {
            damage,
            shield_factor: self.shield_penetration,
            armor_factor: self.armor_piercing,
            time,
        }
    }
}

/// A missile rack: the warhead its missiles carry, how many launches it
/// has and what a missile is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rack {
    /// The warhead; its fire delay is also the rack's reload time (the
    /// original uses the same value, `+0xa0`, for both). Its shots are
    /// how many missiles a launch holds: each flies on its own and hits
    /// once (`0x5404a0`).
    pub warhead: Weapon,
    /// The rack's own number (design item `+0x50`), copied to the combat
    /// rack's ammunition (`+8`), which each launch takes one from.
    pub ammo: u32,
    /// One missile's hull (the chassis's first value, rack item `+0x90`),
    /// armor and shield.
    pub missile: Defenses,
}

impl Rack {
    pub fn from_design(ammo: u32, chassis: &ships::MissileChassis) -> Self {
        Self {
            warhead: Weapon::from_warhead(&chassis.warhead),
            ammo,
            missile: Defenses::of_craft(
                Fixed::from_raw(chassis.values[0].raw()),
                &options(&chassis.more_values),
            ),
        }
    }
}

/// A fighter bay: the fighter it launches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bay {
    /// The fighter's weapon, which it fires again and again.
    pub weapon: Weapon,
    /// The fighter's hull (its weapon's first value, bay item `+0xb0`),
    /// armor and shield.
    pub fighter: Defenses,
}

/// `0x540b30`: a bay launches again 90 seconds after it last did.
pub const BAY_RELAUNCH: i64 = 90 * 100;

impl Bay {
    pub fn from_design(c: &ships::FighterChassis) -> Self {
        Self {
            weapon: Weapon::from_warhead(&c.weapon),
            fighter: Defenses::of_craft(
                Fixed::from_raw(c.weapon.values[0].raw()),
                &options(&c.more_values),
            ),
        }
    }
}

/// The first five of a chassis's further values: its options' `ArmorVal`,
/// `Deflects`, `  StpPow`, `  ShdStr` and `Recharge`.
fn options(more: &[ships::Fixed; 6]) -> [Fixed; 5] {
    [0, 1, 2, 3, 4].map(|i| Fixed::from_raw(more[i].raw()))
}

/// How fast missiles fly, a second (`0x470440`: at least 15,000, times
/// the 0.2171 at `0x8fcf1c`).
pub const MISSILE_SPEED: Fixed = Fixed::from_raw(6513 << 15);
/// How fast fighters fly (at least 10,000 times the same).
pub const FIGHTER_SPEED: Fixed = Fixed::from_raw(2171 << 16);
/// How near a missile comes before it goes off, and a fighter before it
/// fires (1700 x 1.5, `0x90d8bc` and `0x90d8c0`).
pub const STRIKE_RANGE: i64 = 2550;
/// The same for a missile aimed at a planet (`0x550f30`).
pub const PLANET_STRIKE_RANGE: i64 = 5100;

/// Clock units (hundredths of a second) to fly `distance`; at least 1.
pub fn flight_time(distance: Fixed, speed: Fixed) -> i64 {
    let secs = distance.checked_div(speed).unwrap_or(Fixed::ZERO);
    (secs * Fixed::from_int(100)).trunc().max(1)
}

/// What a design weapon takes from its `WeaponsTable` row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponRow {
    /// `Weapon#`, which a design weapon names.
    pub index: u32,
    pub shots: u32,
    pub fire_delay: Fixed,
    /// `Visual`.
    pub visual: u16,
}

impl WeaponRow {
    pub fn from_table(table: &[ShipWeapon]) -> Vec<Self> {
        table
            .iter()
            .filter_map(|r| {
                Some(Self {
                    index: u32::try_from(r.index).ok()?,
                    shots: r.stats.multifire.max(0.0) as u32,
                    fire_delay: fixed_from_f64(r.stats.fire_delay),
                    visual: u16::try_from(r.visual).unwrap_or(0),
                })
            })
            .collect()
    }
}

/// How a fighter's shots look: its row of the fighter weapons' table, by
/// its weapon's number (`0x520260`, `0x5a6f90`). It is only for the
/// battle's film, so no design keeps it.
pub fn fighter_look(
    table: &[moo3_data::rules::combat::FighterWeapon],
    weapon: &ships::Warhead,
) -> u16 {
    let row = table.get(weapon.kind as usize);
    row.map_or(0, |r| u16::try_from(r.visual).unwrap_or(0))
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
    /// How many enemies are after whoever fires (`+0xa0`, counted by
    /// `0x54dfd0`): at 0 both fall-off ends are doubled, at 2 or more accuracy
    /// is 0.7 times.
    pub mode: Fixed,
}

impl Shot {
    /// At `distance`, with no modifiers, by someone one enemy is after, which
    /// changes nothing.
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

impl Weapon {
    /// A missile's warhead when its launcher has `after` enemies after it: it
    /// keeps what a gun would have then ([`Shot::mode`]) all its way
    /// (`0x5238c0`).
    pub fn launched(mut self, after: Fixed) -> Self {
        if after == Fixed::ZERO {
            self.accuracy_end = self.accuracy_end * Fixed::from_int(2);
            self.damage_end = self.damage_end * Fixed::from_int(2);
        }
        if after >= Fixed::from_int(2) {
            self.max_accuracy = self.max_accuracy * HARASSED;
        }
        self
    }
}

/// What two enemies or more after it leave of a ship's accuracy: 0.7, as the
/// original rounds it.
const HARASSED: Fixed = Fixed::from_raw(45875);

/// Chance to hit in thousandths, truncated.
pub fn hit_chance(w: &Weapon, s: &Shot) -> i64 {
    let mut end = w.accuracy_end;
    let mut accuracy = w.max_accuracy;
    if s.mode == Fixed::ZERO {
        end = end * Fixed::from_int(2);
    }
    if s.mode >= Fixed::from_int(2) {
        accuracy = accuracy * HARASSED;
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
    /// The most each hit can do ([`Weapon::roll`]).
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

/// One incoming hit as the target's components see it (the original's
/// hit record).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// Damage still to be taken; each component lowers it.
    pub damage: Fixed,
    /// Multiplies what the shield blocks (`+0x70`).
    pub shield_factor: Fixed,
    /// Multiplies the armor's chance to block (`+0x78`).
    pub armor_factor: Fixed,
    /// Combat clock when it lands, for shield recharge.
    pub time: i64,
}

/// What happened to a hit (the original's result bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HitResult {
    /// Damage the shield took (bit 2 when the shield was up).
    pub shielded: Option<Fixed>,
    /// Damage the armor took when it blocked (bit 4).
    pub armored: Option<Fixed>,
    /// Damage the hull took (bit 8), after any overkill is taken off.
    pub hull: Fixed,
    /// The ship was destroyed by this hit (bits 0x18).
    pub destroyed: bool,
}

/// A ship's shield generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shield {
    pub strength: Fixed,
    pub max: Fixed,
    /// Share of each hit it blocks, before the hit's shield factor.
    pub block: Fixed,
    /// Strength regained per 100 clock units.
    pub recharge: Fixed,
    /// Clock of the last hit.
    pub last_hit: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Armor {
    pub points: Fixed,
    pub max: Fixed,
    /// Hits below this do nothing when the armor blocks them.
    pub threshold: Fixed,
}

/// A ship in combat: what stands between a hit and its hull.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Defenses {
    pub shield: Option<Shield>,
    pub armor: Armor,
    pub hull: Fixed,
    pub destroyed: bool,
}

impl Defenses {
    /// `0x520260`: a ship's defenses as its design gives them. Armor
    /// points and threshold are the design's cached totals 5 and 6
    /// (`+0x98`, `+0xa0`), the hull its total 2 (`+0x80`). A shield
    /// generator item (`ShldTech`) gives the block share, strength and
    /// recharge from its first three values (`+0x50`, `+0x58`, `+0x60`);
    /// it starts at full strength.
    pub fn from_design(d: &ships::ShipDesign) -> Self {
        let fx = |v: ships::Fixed| Fixed::from_raw(v.raw());
        let shield = d.items.iter().find_map(|c| match &c.item {
            ships::Item::Shield { values, .. } => Some(Shield {
                strength: fx(values[1]),
                max: fx(values[1]),
                block: fx(values[0]),
                recharge: fx(values[2]),
                last_hit: 0,
            }),
            _ => None,
        });
        let armor = fx(d.totals[5]);
        Self {
            shield,
            armor: Armor {
                points: armor,
                max: armor,
                threshold: fx(d.totals[6]),
            },
            hull: fx(d.totals[2]),
            destroyed: false,
        }
    }
}

impl Defenses {
    /// `0x5238c0`: what a missile or fighter is made of: a hull, armor
    /// when its chassis's options give some, and a shield when they give
    /// one strength.
    pub fn of_craft(hull: Fixed, options: &[Fixed; 5]) -> Self {
        let [armor, deflects, block, strength, recharge] = *options;
        Self {
            shield: (strength > Fixed::ZERO).then_some(Shield {
                strength,
                max: strength,
                block,
                recharge,
                last_hit: 0,
            }),
            armor: Armor {
                points: armor,
                max: armor,
                threshold: deflects,
            },
            hull,
            destroyed: false,
        }
    }
}

impl Shield {
    /// `0x53f3c3`: recharge for the time since the last hit, then, if any
    /// strength is left, block the hit's damage times the block share and
    /// the hit's shield factor (all of it if that is more than the
    /// damage). Strength can go below zero; the shield is then down until
    /// it recharges.
    fn take(&mut self, hit: &mut Hit) -> Option<Fixed> {
        let elapsed = hit.time - self.last_hit;
        self.last_hit = hit.time;
        self.strength += (self.recharge * Fixed::from_int(elapsed)).div_int(100);
        if self.strength > self.max {
            self.strength = self.max;
        }
        if self.strength <= Fixed::ZERO {
            return None;
        }
        let blocked = hit.damage * self.block * hit.shield_factor;
        let taken = if hit.damage < blocked {
            hit.damage
        } else {
            blocked
        };
        self.strength -= taken;
        hit.damage -= taken;
        Some(taken)
    }
}

impl Armor {
    /// `0x53f554`: block with a chance of the armor left over its
    /// maximum, times 1000 and the hit's armor factor, against a roll of 0
    /// to 999. A blocked hit below the threshold does nothing; one the
    /// armor can hold wears it down; one it cannot wears it away. In that
    /// last case the original takes the (already zeroed) armor off the
    /// damage, so the whole hit goes on to the hull; the port keeps that.
    fn take(&mut self, hit: &mut Hit, rng: &mut GameRng) -> Option<Fixed> {
        if self.max <= Fixed::ZERO || self.points <= Fixed::ZERO {
            return None;
        }
        let share = self.points.checked_div(self.max).unwrap_or(Fixed::ZERO);
        let chance = (share * Fixed::from_int(1000) * hit.armor_factor).trunc();
        if rng.range_i64(0, 1000) >= chance {
            return None;
        }
        if hit.damage < self.threshold {
            hit.damage = Fixed::ZERO;
            Some(Fixed::ZERO)
        } else if hit.damage < self.points {
            let taken = hit.damage;
            self.points -= taken;
            hit.damage = Fixed::ZERO;
            Some(taken)
        } else {
            let taken = self.points;
            self.points = Fixed::ZERO;
            Some(taken)
        }
    }
}

impl Defenses {
    /// A hit runs through the shield, then the armor, then the hull, as
    /// the components are numbered.
    pub fn take(&mut self, mut hit: Hit, rng: &mut GameRng) -> HitResult {
        let mut r = HitResult::default();
        if self.destroyed {
            return r;
        }
        if let Some(s) = &mut self.shield {
            r.shielded = s.take(&mut hit);
        }
        r.armored = self.armor.take(&mut hit, rng);
        // `0x53f6fe`.
        let mut taken = hit.damage;
        self.hull -= hit.damage;
        if hit.damage > Fixed::ZERO && self.hull <= Fixed::ZERO {
            self.destroyed = true;
            r.destroyed = true;
        }
        if self.hull < Fixed::ZERO {
            taken += self.hull;
        }
        r.hull = taken;
        r
    }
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
            damage_delta: None,
            shots: 2,
            fire_delay: Fixed::from_ratio(5, 2).unwrap(),
            shield_penetration: Fixed::ONE,
            armor_piercing: Fixed::ONE,
            visual: 0,
        }
    }

    fn base() -> ships::ItemBase {
        ships::ItemBase {
            category: Default::default(),
            code: Default::default(),
            value: Default::default(),
            application: Default::default(),
            tech: Default::default(),
            number: 0,
        }
    }

    #[test]
    fn a_hit_falls_short_of_its_damage_by_up_to_the_delta() {
        let mut rng = GameRng::new(1);
        let mut w = beam();
        let mut all = |w: &Weapon, damage| -> std::collections::BTreeSet<Fixed> {
            (0..500).map(|_| w.roll(damage, &mut rng)).collect()
        };
        let twelve = Fixed::from_ratio(123, 10).unwrap();
        w.damage_delta = Some(f(4));
        assert_eq!(all(&w, twelve), (8..=12).map(f).collect());
        assert_eq!(all(&w, f(2)), (0..=2).map(f).collect());
        w.damage_delta = Some(Fixed::ZERO);
        assert_eq!(all(&w, twelve), [f(12)].into());
        w.damage_delta = None;
        assert_eq!(all(&w, twelve), [twelve].into());
    }

    #[test]
    fn defenses_from_a_design() {
        let sf = |v: i64| ships::Fixed::from_int(v);
        let mut totals = [ships::Fixed::default(); 9];
        totals[2] = sf(300);
        totals[5] = sf(120);
        totals[6] = sf(4);
        let mut d = ships::ShipDesign {
            name: "Test".into(),
            hull: Default::default(),
            hull_style: Default::default(),
            hull_style_code: Default::default(),
            armor_thickness: Default::default(),
            armor_class: Default::default(),
            mission: 0,
            header_flag: 0,
            items: Vec::new(),
            frame: Vec::new(),
            tail_bytes: [0; 2],
            tail_u16: 0,
            tail_u32: 0,
            totals,
            tail_flags: [0; 3],
        };
        let s = Defenses::from_design(&d);
        assert_eq!(s.shield, None);
        assert_eq!((s.armor.points, s.armor.max), (f(120), f(120)));
        assert_eq!(s.armor.threshold, f(4));
        assert_eq!(s.hull, f(300));
        d.items.push(ships::Component {
            class: Default::default(),
            item: ships::Item::Shield {
                standard: ships::Standard {
                    base: base(),
                    amount: Default::default(),
                    count: 1,
                    modifiers: Vec::new(),
                },
                values: [ships::Fixed(1 << 15), sf(80), sf(6)],
                tag: Default::default(),
                value: Default::default(),
            },
        });
        let s = Defenses::from_design(&d).shield.unwrap();
        assert_eq!((s.strength, s.max), (f(80), f(80)));
        assert_eq!(s.block, Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(s.recharge, f(6));
    }

    #[test]
    fn a_design_weapon_takes_shots_and_delay_from_its_row() {
        use moo3_data::rules::combat::{ShipWeapon, WeaponStats};
        let sf = |v: i64| ships::Fixed::from_int(v);
        let row = ShipWeapon {
            stats: WeaponStats {
                name: "Beam".into(),
                fire_delay: 2.5,
                multifire: 3.0,
                near_damage: 1.0,
                far_damage: 1.0,
                damage_falloff_start: 1.0,
                damage_falloff_end: 1.0,
                damage_delta: 0.0,
                max_accuracy: 1.0,
                accuracy_falloff_start: 1.0,
                accuracy_falloff_end: 1.0,
                cost: 1.0,
                space: 1.0,
                shield_penetration: 1.0,
                armor_piercing: 1.0,
            },
            kind: "Beam".into(),
            level: 1,
            index: 4,
            size_fudge: 1.0,
            visual: 0,
        };
        let half = ships::Fixed(1 << 15);
        let w = ships::Weapon {
            standard: ships::Standard {
                base: base(),
                amount: Default::default(),
                count: 1,
                modifiers: Vec::new(),
            },
            kind: 4,
            values: [
                half,
                sf(100),
                sf(300),
                sf(20),
                sf(4),
                sf(150),
                sf(350),
                sf(16),
                ships::Fixed::ONE,
                half,
            ],
            mode: 2,
            value2: ships::Fixed::from_int(3),
            mount: Default::default(),
            tag2: Default::default(),
            modifications: Vec::new(),
        };
        let rows = WeaponRow::from_table(&[row]);
        let got = Weapon::from_design(&w, &rows).unwrap();
        assert_eq!(got.max_accuracy, Fixed::from_ratio(1, 2).unwrap());
        assert_eq!((got.accuracy_start, got.accuracy_end), (f(100), f(300)));
        assert_eq!((got.near_damage, got.far_damage), (f(20), f(4)));
        assert_eq!((got.damage_start, got.damage_end), (f(150), f(350)));
        // Its own, not its row's 3 shots every 2.5 seconds.
        assert_eq!((got.shots, got.fire_delay), (2, f(3)));
        let h = got.hit(f(10), 7);
        assert_eq!(h.shield_factor, Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(h.armor_factor, Fixed::ONE);
        assert!(Weapon::from_design(&ships::Weapon { kind: 5, ..w }, &rows).is_none());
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
        // A missile keeps the same from its launch on.
        let at = |after, d| hit_chance(&w.launched(f(after)), &Shot::at(f(d)));
        assert_eq!([at(0, 3000), at(1, 3000), at(2, 500)], [450, 0, 524]);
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

    fn ship(shield: bool) -> Defenses {
        Defenses {
            shield: shield.then_some(Shield {
                strength: f(20),
                max: f(30),
                block: Fixed::from_ratio(1, 2).unwrap(),
                recharge: f(1),
                last_hit: 0,
            }),
            armor: Armor {
                points: f(40),
                max: f(40),
                threshold: f(5),
            },
            hull: f(50),
            destroyed: false,
        }
    }

    fn hit(damage: i64, time: i64) -> Hit {
        Hit {
            damage: f(damage),
            shield_factor: Fixed::ONE,
            armor_factor: Fixed::ONE,
            time,
        }
    }

    #[test]
    fn hits_go_through_shield_armor_and_hull() {
        let mut rng = GameRng::new(1);
        let mut s = ship(true);
        // Full armor always blocks (chance 1000). The shield takes half
        // of 16; the armor takes the other 8.
        let r = s.take(hit(16, 0), &mut rng);
        assert_eq!(r.shielded, Some(f(8)));
        assert_eq!(r.armored, Some(f(8)));
        assert_eq!(r.hull, Fixed::ZERO);
        assert_eq!(s.shield.unwrap().strength, f(12));
        assert_eq!(s.armor.points, f(32));
        // 300 units later the shield has regained 3.
        let r = s.take(hit(4, 300), &mut rng);
        assert_eq!(s.shield.unwrap().strength, f(13));
        // 2 gets past the shield, under the armor's threshold: nothing.
        assert_eq!(r.armored, Some(Fixed::ZERO));
        assert_eq!(s.armor.points, f(32));
    }

    #[test]
    fn worn_through_armor_lets_the_whole_hit_through() {
        let mut rng = GameRng::new(1);
        let mut s = ship(false);
        s.armor.points = f(40);
        let r = s.take(hit(45, 0), &mut rng);
        assert_eq!(r.armored, Some(f(40)));
        assert_eq!(s.armor.points, Fixed::ZERO);
        assert_eq!(r.hull, f(45));
        assert_eq!(s.hull, f(5));
        // Overkill is not counted as damage taken.
        let r = s.take(hit(9, 0), &mut rng);
        assert!(r.destroyed && s.destroyed);
        assert_eq!(r.hull, f(5));
        assert_eq!(s.take(hit(9, 0), &mut rng), HitResult::default());
    }

    #[test]
    fn worn_armor_blocks_less_often() {
        let mut rng = GameRng::new(9);
        let mut blocked = 0;
        for _ in 0..1000 {
            let mut a = Armor {
                points: f(10),
                max: f(40),
                threshold: f(100),
            };
            let mut h = hit(1, 0);
            if a.take(&mut h, &mut rng).is_some() {
                blocked += 1;
            }
        }
        assert!((200..300).contains(&blocked), "{blocked}");
    }

    #[test]
    fn damage_rate_for_the_ai() {
        let w = beam();
        // 0.75 x 2 shots / 2.5 s x 10 damage = 6 a second.
        assert_eq!(damage_rate(&w, &Shot::at(f(0))).round(), 6);
        assert_eq!(damage_rate(&w, &Shot::at(f(3000))), Fixed::ZERO);
    }
}
