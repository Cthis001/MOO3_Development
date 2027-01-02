//! Planets in space combat (`0x520e80`, pass 94): what a planet fights
//! with, from its buildings and the best parts its owner knows.
//!
//! The original first picks the owner's best known part of each kind (the
//! highest technology number, `+0x30`): shield generator (`ShldTech`),
//! fighter weapon (`FtrWeapn`), missile warhead (`Warheads`), armor class
//! (`ArmorCls`), missile chassis (`MslChass`), fighter chassis
//! (`FtrChass`) and ship weapon (`ShWepSys`). Every known missile and
//! fighter chassis option (`MslChOpt`, `FtrChOpt`), in the empire's map
//! order, sets the missiles' or fighters' `ArmorVal`, `Deflects`,
//! `  StpPow`, `  ShdStr` and `Recharge` (0 until one does). Then each of
//! the planet's working buildings adds a part by its id, its stats
//! multiplied by the building's own values (a value it lacks counts 1):
//!
//! * `PlnShd01`: a shield from the best generator, its strength,
//!   block share and recharge times `  ShdStr`, `  StpPow` and
//!   `Recharge`;
//! * `MisBase1`: a missile rack of 100 launches from the best warhead
//!   and chassis: the missile's size is the chassis's times `UniSpace`,
//!   its damage the warhead's times the chassis's damage factors times
//!   `NearDamg` and `FarDamag`, its shots the warhead's times
//!   ` NumLnch`, its reload the warhead's times the chassis's;
//! * `BeamBase`: the best ship weapon, each stat times the building's
//!   value of the same name, firing `MultFire` shots;
//! * `SpaceBas`: a fighter bay from the best fighter weapon and chassis,
//!   as for missiles.
//!
//! The planet's hull is 15 times the best armor class's armor, or 1000
//! with none; it has no armor of its own.
//!
//! Not ported: buildings put out of action (no damage to buildings yet),
//! the stat-14 value (`0x5a6f90`), and the
//! planet's flags (`+0xd8`, `+0xd9`, `+0xc0`).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6644a0: Building slot 0: a modifier value by tag, with a default.

use moo3_core::Fixed;
use moo3_data::ships::{self, Item};

use crate::battle::{BayMount, CombatShip, Mount, RackMount};
use crate::combat::{Armor, Bay, Defenses, Rack, Shield, Weapon, WeaponRow};
use crate::designer::Catalog;
use crate::modifiers::Tag;
use crate::research::{Research, ResearchRules};

/// A missile's or fighter's chassis option values: `ArmorVal`,
/// `Deflects`, `  StpPow`, `  ShdStr`, `Recharge`.
pub type Options = [Fixed; 5];

fn fx(v: ships::Fixed) -> Fixed {
    Fixed::from_raw(v.raw())
}

fn raw(v: Fixed) -> ships::Fixed {
    ships::Fixed(v.raw())
}

/// The parts an empire's planets fight with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arsenal {
    /// Block share, strength and recharge.
    pub shield: Option<[Fixed; 3]>,
    pub weapon: Option<Weapon>,
    pub warhead: Option<ships::Warhead>,
    pub chassis: Option<ships::MissileChassis>,
    pub missile_options: Options,
    pub fighter_weapon: Option<ships::Warhead>,
    /// How its shots look ([`crate::combat::fighter_look`]).
    pub fighter_look: u16,
    pub fighter_chassis: Option<ships::FighterChassis>,
    pub fighter_options: Options,
    /// The best armor class's armor (`ArmorVal`).
    pub armor: Option<Fixed>,
}

/// The part with the highest technology number; the first on a tie.
fn best(list: &[ships::Component]) -> Option<&Item> {
    let mut out: Option<(u32, &Item)> = None;
    for c in list {
        let Some(n) = crate::designer::base_of(&c.item).map(|b| b.number) else {
            continue;
        };
        if out.map_or(true, |(m, _)| m < n) {
            out = Some((n, &c.item));
        }
    }
    out.map(|(_, i)| i)
}

impl Arsenal {
    /// From the parts the empire knows (`catalog`), its chassis options
    /// and the weapons table.
    pub fn new(
        catalog: &Catalog,
        missile_options: Options,
        fighter_options: Options,
        weapons: &[WeaponRow],
    ) -> Self {
        let shield = match best(&catalog.shields) {
            Some(Item::Shield { values, .. }) => Some(values.map(fx)),
            _ => None,
        };
        let weapon = match best(&catalog.weapons) {
            Some(Item::Weapon(w)) => Weapon::from_design(w, weapons),
            _ => None,
        };
        let warhead = match best(&catalog.warheads) {
            Some(Item::Warhead(h)) => Some((**h).clone()),
            _ => None,
        };
        let chassis = match best(&catalog.chassis) {
            Some(Item::MissileChassis(c)) => Some((**c).clone()),
            _ => None,
        };
        let fighter_weapon = match best(&catalog.fighter_weapons) {
            Some(Item::Warhead(h)) => Some((**h).clone()),
            _ => None,
        };
        let fighter_chassis = match best(&catalog.fighter_chassis) {
            Some(Item::FighterChassis(c)) => Some((**c).clone()),
            _ => None,
        };
        let armor = match best(&catalog.armors) {
            Some(Item::ArmorClass { values, .. }) => Some(fx(values[0])),
            _ => None,
        };
        Self {
            shield,
            weapon,
            warhead,
            chassis,
            missile_options,
            fighter_look: 0,
            fighter_weapon,
            fighter_chassis,
            fighter_options,
            armor,
        }
    }

    /// An empire's arsenal: the parts of the technologies it has
    /// finished, and its chassis options in map order.
    pub fn of_empire(
        design: &crate::designer::DesignRules,
        rules: &ResearchRules,
        research: &Research,
        weapons: &[WeaponRow],
    ) -> Self {
        let catalog = Catalog::of_empire(&design.tech, &design.combat, rules, research);
        let options = |class: &str| -> Options {
            let mut o = [Fixed::ZERO; 5];
            for (r, a) in rules.applications.iter().zip(&research.apps) {
                let known = a
                    .project
                    .is_some_and(|p| p.state == crate::projects::state::COMPLETE);
                if !known || r.class.trim() != class {
                    continue;
                }
                let Some(i) = design
                    .tech
                    .applications
                    .iter()
                    .position(|t| t.type_id.trim() == r.id.trim())
                else {
                    continue;
                };
                let Some(Item::ChassisOption { modifiers, .. }) =
                    crate::designer::part(&design.tech, i).map(|c| c.item)
                else {
                    continue;
                };
                for m in &modifiers {
                    let slot = match m.target.as_str().trim() {
                        "ArmorVal" => 0,
                        "Deflects" => 1,
                        "StpPow" => 2,
                        "ShdStr" => 3,
                        "Recharge" => 4,
                        _ => continue,
                    };
                    o[slot] = fx(m.value);
                }
            }
            o
        };
        let mut out = Self::new(&catalog, options("MslChOpt"), options("FtrChOpt"), weapons);
        out.fighter_look = (out.fighter_weapon.as_ref()).map_or(0, |w| {
            crate::combat::fighter_look(&design.combat.fighter_weapons, w)
        });
        out
    }
}

/// A building's value for `tag` (its last entry for it), 1 when it has
/// none (`tBuildingBase` slot 0 with a default of 1).
fn value(rules: &ResearchRules, building: Tag, tag: &str) -> Fixed {
    let t = Tag::new(tag);
    crate::planet_buildings::values(rules, building)
        .iter()
        .rev()
        .find(|e| e.tag == t)
        .map_or(Fixed::ONE, |e| e.value)
}

/// The planet as a combatant on `side`: its buildings' parts from
/// `arsenal` (see the module notes).
pub fn combatant(
    side: u8,
    arsenal: &Arsenal,
    rules: &ResearchRules,
    buildings: &[Tag],
) -> CombatShip {
    let mut ship = CombatShip {
        side,
        mounts: Vec::new(),
        racks: Vec::new(),
        bays: Vec::new(),
        defenses: Defenses {
            shield: None,
            armor: Armor {
                points: Fixed::ZERO,
                max: Fixed::ZERO,
                threshold: Fixed::ZERO,
            },
            hull: arsenal
                .armor
                .map_or(Fixed::from_int(1000), |a| a * Fixed::from_int(15)),
            destroyed: false,
        },
        fighter: false,
        launched_at: 0,
        planet: true,
        group: None,
        retreated: false,
        cover: false,
        looks: Fixed::ONE,
        hides: Fixed::ONE,
    };
    for &b in buildings {
        let v = |tag: &str| value(rules, b, tag);
        let id = BASES.into_iter().find(|n| Tag::new(n) == b);
        match id.unwrap_or("") {
            "PlnShd01" => {
                if let Some([block, strength, recharge]) = arsenal.shield {
                    let strength = strength * v("ShdStr");
                    ship.defenses.shield = Some(Shield {
                        strength,
                        max: strength,
                        block: block * v("StpPow"),
                        recharge: recharge * v("Recharge"),
                        last_hit: 0,
                    });
                }
            }
            "MisBase1" => {
                let (Some(h), Some(c)) = (&arsenal.warhead, &arsenal.chassis) else {
                    continue;
                };
                let mut h = h.clone();
                let mul = |a: &mut ships::Fixed, b: Fixed| *a = raw(fx(*a) * b);
                mul(&mut h.values[4], fx(c.values[1]) * v("NearDamg"));
                mul(&mut h.values[5], fx(c.values[2]) * v("FarDamag"));
                mul(&mut h.values[13], fx(c.values[3]));
                let mut warhead = Weapon::from_warhead(&h);
                let launch = u32::try_from(v("NumLnch").trunc()).unwrap_or(0);
                warhead.shots = warhead.shots.saturating_mul(launch);
                let rack = Rack {
                    warhead,
                    ammo: 100,
                    missile: Defenses::of_craft(
                        fx(c.values[0]) * v("UniSpace"),
                        &arsenal.missile_options,
                    ),
                };
                ship.racks.push(RackMount {
                    rack,
                    ammo: rack.ammo,
                    ready_at: 0,
                });
            }
            "BeamBase" => {
                let Some(mut w) = arsenal.weapon else {
                    continue;
                };
                w.max_accuracy = w.max_accuracy * v("MaxAccry");
                w.accuracy_start = w.accuracy_start * v("AccDisSt");
                w.accuracy_end = w.accuracy_end * v("AccDisEn");
                w.near_damage = w.near_damage * v("NearDamg");
                w.far_damage = w.far_damage * v("FarDamag");
                w.damage_start = w.damage_start * v("DmgDisSt");
                w.damage_end = w.damage_end * v("DmgDisEn");
                w.damage_delta = w.damage_delta.map(|d| d * v("DmgDelta"));
                w.shield_penetration = w.shield_penetration * v("ShldPen");
                w.armor_piercing = w.armor_piercing * v("ArmrPier");
                w.fire_delay = w.fire_delay * v("FireDlay");
                w.shots = u32::try_from(v("MultFire").trunc()).unwrap_or(0);
                ship.mounts.push(Mount {
                    weapon: w,
                    ready_at: 0,
                });
            }
            "SpaceBas" => {
                let (Some(h), Some(c)) = (&arsenal.fighter_weapon, &arsenal.fighter_chassis) else {
                    continue;
                };
                let mut h = h.clone();
                let mul = |a: &mut ships::Fixed, b: Fixed| *a = raw(fx(*a) * b);
                mul(&mut h.values[4], fx(c.values[0]) * v("NearDamg"));
                mul(&mut h.values[5], fx(c.values[1]) * v("FarDamag"));
                mul(&mut h.values[13], fx(c.values[2]));
                let bay = Bay {
                    weapon: Weapon {
                        visual: arsenal.fighter_look,
                        ..Weapon::from_warhead(&h)
                    },
                    fighter: Defenses::of_craft(
                        fx(c.standard.amount) * v("UniSpace"),
                        &arsenal.fighter_options,
                    ),
                };
                ship.bays.push(BayMount { bay, ready_at: 0 });
            }
            _ => {}
        }
    }
    ship
}

/// A space base sends out as many fighters at once as its ` NumLnch` says,
/// 70 in the game's rules (`0x520e80`, bay item `+0x9c`), where
/// [`combatant`] has the single one of the rules until network protocol 56.
pub fn full_wings(ship: &mut CombatShip, rules: &ResearchRules) {
    let wing = value(rules, Tag::new("SpaceBas"), "NumLnch").trunc();
    let wing = usize::try_from(wing).unwrap_or(0);
    ship.bays = ship
        .bays
        .iter()
        .flat_map(|b| std::iter::repeat(*b).take(wing))
        .collect();
}

/// The buildings a planet fights with, which it loses when it is beaten.
const BASES: [&str; 4] = ["PlnShd01", "MisBase1", "BeamBase", "SpaceBas"];

/// A planet beaten in space combat loses its shield, missile, beam and
/// space bases (`0x468970`). Returns how many. The original marks them
/// destroyed and the planet's next turn takes them away; here they go at
/// once.
pub fn lose_bases(buildings: &mut Vec<Tag>) -> u32 {
    let before = buildings.len();
    buildings.retain(|b| !BASES.iter().any(|n| Tag::new(n) == *b));
    (before - buildings.len()) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::{Combine, Entry};
    use crate::projects::AppRule;

    fn f(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    fn app(id: &str, values: &[(&str, Combine, i64)]) -> AppRule {
        AppRule {
            gear: Default::default(),
            named: Vec::new(),
            weapon: None,
            id: id.into(),
            keep: false,
            hidden: false,
            antaran_x: false,
            requires: Vec::new(),
            effects: Vec::new(),
            cost: None,
            min_turns: None,
            hull_bld: 0,
            class: "PlanSecu".into(),
            values: values
                .iter()
                .map(|&(t, op, v)| Entry {
                    tag: Tag::new(t),
                    op,
                    value: f(v),
                })
                .collect(),
            building: Default::default(),
        }
    }

    fn rules(apps: Vec<AppRule>) -> ResearchRules {
        let mut apps = apps;
        apps.sort_by_key(|a| crate::research::map_key(&a.id));
        ResearchRules {
            antaran_opens: false,
            keys: Default::default(),
            schools: Vec::new(),
            fields: Vec::new(),
            applications: apps,
            tables: Default::default(),
            lower_better: Default::default(),
            scales: Default::default(),
            priorities: Default::default(),
        }
    }

    fn gun() -> Weapon {
        Weapon {
            max_accuracy: Fixed::ONE,
            accuracy_start: f(1000),
            accuracy_end: f(2000),
            near_damage: f(10),
            far_damage: f(4),
            damage_start: f(1000),
            damage_end: f(2000),
            damage_delta: None,
            shots: 1,
            fire_delay: f(3),
            shield_penetration: Fixed::ONE,
            armor_piercing: Fixed::ONE,
            visual: 0,
        }
    }

    #[test]
    fn a_bare_planet_has_only_its_hull() {
        let r = rules(Vec::new());
        let p = combatant(1, &Arsenal::default(), &r, &[]);
        assert_eq!(p.defenses.hull, f(1000));
        assert!(p.mounts.is_empty() && p.racks.is_empty() && p.bays.is_empty());
        assert!(p.planet);
        let armored = Arsenal {
            armor: Some(f(4)),
            ..Arsenal::default()
        };
        assert_eq!(combatant(1, &armored, &r, &[]).defenses.hull, f(60));
    }

    #[test]
    fn buildings_scale_the_best_parts() {
        let r = rules(vec![
            app(
                "BeamBase",
                &[
                    ("NearDamg", Combine::Mul, 5),
                    ("FireDlay", Combine::Mul, 2),
                    ("MultFire", Combine::Mul, 10),
                ],
            ),
            app(
                "PlnShd01",
                &[("ShdStr", Combine::Mul, 20), ("Recharge", Combine::Mul, 5)],
            ),
            app("Unrelated", &[("NearDamg", Combine::Mul, 9)]),
        ]);
        let a = Arsenal {
            weapon: Some(gun()),
            shield: Some([Fixed::ONE, f(3), f(2)]),
            ..Arsenal::default()
        };
        let ids = [
            Tag::new("BeamBase"),
            Tag::new("PlnShd01"),
            Tag::new("Unrelated"),
        ];
        let p = combatant(0, &a, &r, &ids);
        assert_eq!(p.mounts.len(), 1);
        let w = p.mounts[0].weapon;
        assert_eq!(w.near_damage, f(50));
        assert_eq!(w.far_damage, f(4));
        assert_eq!(w.fire_delay, f(6));
        assert_eq!(w.shots, 10);
        let s = p.defenses.shield.unwrap();
        assert_eq!((s.strength, s.max), (f(60), f(60)));
        assert_eq!((s.block, s.recharge), (Fixed::ONE, f(10)));
        // Without the part, the building adds nothing.
        let p = combatant(0, &Arsenal::default(), &r, &ids);
        assert!(p.mounts.is_empty() && p.defenses.shield.is_none());
    }

    #[test]
    fn a_beaten_planet_loses_only_its_bases() {
        let mut b = ["Lab", "MisBase1", "MisBase1", "SpaceBas", "ShipYard"]
            .map(Tag::new)
            .to_vec();
        assert_eq!(lose_bases(&mut b), 3);
        assert_eq!(b, ["Lab", "ShipYard"].map(Tag::new));
        assert_eq!(lose_bases(&mut b), 0);
    }

    #[test]
    fn missile_bases_launch_numbers_of_missiles() {
        let r = rules(vec![app(
            "MisBase1",
            &[
                ("NearDamg", Combine::Mul, 4),
                ("UniSpace", Combine::Mul, 3),
                ("NumLnch", Combine::Set, 30),
            ],
        )]);
        let one = ships::Fixed(1 << 16);
        let mut warhead = ships::Warhead {
            base: ships::ItemBase {
                category: Default::default(),
                code: Default::default(),
                value: one,
                application: Default::default(),
                tech: Default::default(),
                number: 0,
            },
            kind: 0,
            values: [one; 14],
            tags: Vec::new(),
        };
        warhead.values[4] = raw(f(5));
        warhead.values[12] = raw(f(2));
        let chassis = ships::MissileChassis {
            base: warhead.base.clone(),
            values: [raw(f(2)), raw(f(3)), one, one],
            number: 0,
            warhead: warhead.clone(),
            more_values: [ships::Fixed(0); 6],
            tags: Vec::new(),
        };
        let a = Arsenal {
            warhead: Some(warhead),
            chassis: Some(chassis),
            missile_options: [f(800), f(0), f(0), f(0), f(0)],
            ..Arsenal::default()
        };
        let p = combatant(0, &a, &r, &[Tag::new("MisBase1")]);
        let rack = p.racks[0].rack;
        assert_eq!(p.racks[0].ammo, 100);
        // 5 x 3 (chassis) x 4 (building).
        assert_eq!(rack.warhead.near_damage, f(60));
        assert_eq!(rack.warhead.shots, 60);
        assert_eq!(rack.missile.hull, f(6));
        assert_eq!(rack.missile.armor.points, f(800));
        assert!(rack.missile.shield.is_none());
    }
}
