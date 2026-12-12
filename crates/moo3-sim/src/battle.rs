//! Auto-resolved space battles, built on the ported weapon and hit rules
//! in [`crate::combat`].
//!
//! The original fights a real-time 3-D battle: ships maneuver, pick
//! targets through their AI and fire as their weapons come ready. Until
//! the coordinator, movement and targeting are decoded, this resolves a
//! battle with a provisional model, kept small so it can be swapped out:
//!
//! * every ship fights at one engagement distance, the same for all;
//! * every weapon mount fires as soon as it is ready, at a random living
//!   enemy, starting at time 0;
//! * all mounts ready at the same instant fire, in ship and mount order,
//!   even those on ships destroyed in that instant, so neither side gets
//!   a first shot and the result depends only on the ships and seed;
//! * the battle ends when at most one side has ships left or the time
//!   limit passes.
//!
//! The rolls, damage and what a hit does are the original's.

use moo3_core::{Fixed, GameRng};
use moo3_data::rules::combat::ShipWeapon;
use moo3_data::ships;

use crate::combat::{fire, next_fire, Defenses, Shot, Weapon};

/// One weapon mount and when it can fire next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mount {
    pub weapon: Weapon,
    pub ready_at: i64,
}

/// A ship in a battle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatShip {
    /// Ships on the same side never fire at each other.
    pub side: u8,
    pub mounts: Vec<Mount>,
    pub defenses: Defenses,
}

impl CombatShip {
    /// A ship as its design builds it: one mount for each copy of each
    /// weapon, defenses from [`Defenses::from_design`]. Weapons whose
    /// table row is missing are left off.
    pub fn from_design(side: u8, d: &ships::ShipDesign, table: &[ShipWeapon]) -> Self {
        let mut mounts = Vec::new();
        for c in &d.items {
            if let ships::Item::Weapon(w) = &c.item {
                if let Some(weapon) = Weapon::from_design(w, table) {
                    for _ in 0..w.standard.count {
                        mounts.push(Mount {
                            weapon,
                            ready_at: 0,
                        });
                    }
                }
            }
        }
        Self {
            side,
            mounts,
            defenses: Defenses::from_design(d),
        }
    }

    pub fn alive(&self) -> bool {
        !self.defenses.destroyed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleConfig {
    /// Distance every shot is fired at.
    pub distance: Fixed,
    /// Combat clock (hundredths of a second) at which the battle stops.
    pub time_limit: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleReport {
    /// The ships as the battle left them, in the order given.
    pub ships: Vec<CombatShip>,
    /// The only side with ships left, if exactly one has.
    pub winner: Option<u8>,
    /// Clock of the last shot.
    pub ended_at: i64,
    /// Volleys fired.
    pub volleys: u32,
}

fn enemies(ships: &[CombatShip], side: u8) -> Vec<usize> {
    (0..ships.len())
        .filter(|&i| ships[i].alive() && ships[i].side != side)
        .collect()
}

fn sides_left(ships: &[CombatShip]) -> Vec<u8> {
    let mut s: Vec<u8> = ships.iter().filter(|s| s.alive()).map(|s| s.side).collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// Fight it out.
pub fn resolve(mut ships: Vec<CombatShip>, cfg: BattleConfig, rng: &mut GameRng) -> BattleReport {
    let shot = Shot::at(cfg.distance);
    let mut ended_at = 0;
    let mut volleys = 0;
    while sides_left(&ships).len() > 1 {
        // The next instant a mount on a living ship is ready.
        let Some(t) = ships
            .iter()
            .filter(|s| s.alive())
            .flat_map(|s| s.mounts.iter().map(|m| m.ready_at))
            .min()
        else {
            break;
        };
        if t > cfg.time_limit {
            break;
        }
        // Everything ready at that instant fires, even if it is destroyed
        // during it: fire is simultaneous.
        let firing: Vec<(usize, usize)> = ships
            .iter()
            .enumerate()
            .filter(|(_, s)| s.alive())
            .flat_map(|(i, s)| {
                s.mounts
                    .iter()
                    .enumerate()
                    .filter(move |(_, m)| m.ready_at == t)
                    .map(move |(m, _)| (i, m))
            })
            .collect();
        for (i, m) in firing {
            let weapon = ships[i].mounts[m].weapon;
            // A weapon with no delay would fire forever at one instant.
            ships[i].mounts[m].ready_at = next_fire(t, &weapon).max(t + 1);
            let targets = enemies(&ships, ships[i].side);
            if targets.is_empty() {
                continue;
            }
            let target = targets[rng.range_i64(0, targets.len() as i64) as usize];
            let volley = fire(&weapon, &shot, rng);
            for _ in 0..volley.hits {
                ships[target]
                    .defenses
                    .take(weapon.hit(volley.damage, t), rng);
            }
            volleys += 1;
        }
        ended_at = t;
    }
    let left = sides_left(&ships);
    BattleReport {
        winner: (left.len() == 1).then(|| left[0]),
        ships,
        ended_at,
        volleys,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Armor;

    fn f(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    /// Made-up numbers: always hits within 1000, 10 damage, one shot a
    /// second.
    fn gun() -> Weapon {
        Weapon {
            max_accuracy: Fixed::ONE,
            accuracy_start: f(1000),
            accuracy_end: f(2000),
            near_damage: f(10),
            far_damage: f(10),
            damage_start: f(1000),
            damage_end: f(2000),
            shots: 1,
            fire_delay: Fixed::ONE,
            shield_penetration: Fixed::ONE,
            armor_piercing: Fixed::ONE,
        }
    }

    fn ship(side: u8, guns: usize, hull: i64) -> CombatShip {
        CombatShip {
            side,
            mounts: vec![
                Mount {
                    weapon: gun(),
                    ready_at: 0,
                };
                guns
            ],
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: f(hull),
                destroyed: false,
            },
        }
    }

    fn cfg() -> BattleConfig {
        BattleConfig {
            distance: f(500),
            time_limit: 10_000,
        }
    }

    #[test]
    fn the_stronger_side_wins() {
        let ships = vec![ship(0, 1, 50), ship(1, 3, 50)];
        let r = resolve(ships, cfg(), &mut GameRng::new(1));
        assert_eq!(r.winner, Some(1));
        // Three guns take 50 hull in two rounds: shots at 0 and 100.
        assert_eq!(r.ended_at, 100);
        assert!(!r.ships[0].alive());
        assert_eq!(r.ships[1].defenses.hull, f(30));
    }

    #[test]
    fn out_of_range_means_a_draw_at_the_limit() {
        let ships = vec![ship(0, 1, 50), ship(1, 1, 50)];
        let r = resolve(
            ships,
            BattleConfig {
                distance: f(5000),
                ..cfg()
            },
            &mut GameRng::new(1),
        );
        assert_eq!(r.winner, None);
        assert_eq!(r.ended_at, 10_000);
        assert!(r.ships.iter().all(CombatShip::alive));
    }

    #[test]
    fn same_seed_same_battle() {
        let fleet = || {
            vec![
                ship(0, 2, 40),
                ship(0, 1, 40),
                ship(1, 2, 40),
                ship(1, 1, 40),
                ship(2, 1, 40),
            ]
        };
        let a = resolve(fleet(), cfg(), &mut GameRng::new(7));
        let b = resolve(fleet(), cfg(), &mut GameRng::new(7));
        assert_eq!(a, b);
        assert!(a.winner.is_some());
    }

    #[test]
    fn fire_in_one_instant_is_simultaneous() {
        let r = resolve(
            vec![ship(0, 1, 10), ship(1, 1, 10)],
            cfg(),
            &mut GameRng::new(1),
        );
        assert_eq!((r.winner, r.volleys, r.ended_at), (None, 2, 0));
        assert!(r.ships.iter().all(|s| !s.alive()));
    }

    #[test]
    fn no_fighting_with_one_side() {
        let r = resolve(
            vec![ship(0, 1, 5), ship(0, 1, 5)],
            cfg(),
            &mut GameRng::new(1),
        );
        assert_eq!((r.winner, r.volleys), (Some(0), 0));
    }
}
