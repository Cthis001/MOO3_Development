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

use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::ships;

use crate::combat::{fire, next_fire, Defenses, Shot, Weapon, WeaponRow};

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
    pub fn from_design(side: u8, d: &ships::ShipDesign, table: &[WeaponRow]) -> Self {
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

/// Two empires that fight at a star this turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Conflict {
    pub star: StarId,
    /// The lower empire id first.
    pub empires: (EmpireId, EmpireId),
}

/// `0x5be180`: whether two empires fight when they meet. An empire never
/// fights itself. Two empires with no diplomatic relation fight; so do
/// two whose relation is not peace (state 0), with one more check for
/// state 1. Diplomacy is not ported yet (plan 5.3), so every pair of
/// empires has no relation and fights.
pub fn hostile(a: EmpireId, b: EmpireId) -> bool {
    a != b
}

/// `0x4d0a50` (find battles): at each star, the empires with ships there
/// (not passing through on a lane) and the empires whose colonies are
/// there, in id order, and one conflict for each hostile pair, the lower
/// id first. Stars in id order.
///
/// Which planets the original counts is decided by two planet methods
/// (`+0x12c` and a check of the planet's items) that are not traced yet;
/// here every owned planet counts.
pub fn find_battles(state: &crate::GameState) -> Vec<Conflict> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut present: BTreeMap<StarId, BTreeSet<EmpireId>> = BTreeMap::new();
    let fleets = &state.fleets;
    for ship in fleets.ships.iter().filter(|s| !s.gone) {
        let moving = ship
            .task_force
            .and_then(|t| fleets.task_forces.get(t.0 as usize))
            .is_some_and(|t| t.travel.is_some());
        if !moving {
            present.entry(ship.star).or_default().insert(ship.owner);
        }
    }
    for (i, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        for owner in system.planets.iter().filter_map(|p| p.owner) {
            present.entry(StarId(i as u32)).or_default().insert(owner);
        }
    }
    let mut out = Vec::new();
    for (star, empires) in present {
        let empires: Vec<EmpireId> = empires.into_iter().collect();
        for (n, &a) in empires.iter().enumerate() {
            for &b in &empires[n + 1..] {
                if hostile(a, b) {
                    out.push(Conflict {
                        star,
                        empires: (a, b),
                    });
                }
            }
        }
    }
    out
}

/// Distance every battle is fought at, for now: where most weapons in
/// `WeaponsTable` are still at full accuracy and damage. Provisional.
pub const ENGAGEMENT_DISTANCE: i64 = 4500;
/// Combat clock at which a battle stops: three minutes. Provisional.
pub const TIME_LIMIT: i64 = 18_000;

/// The ships one empire has at a star and not on a lane, in id order.
fn ships_at(state: &crate::GameState, star: StarId, owner: EmpireId) -> Vec<usize> {
    let fleets = &state.fleets;
    (0..fleets.ships.len())
        .filter(|&i| {
            let s = &fleets.ships[i];
            !s.gone
                && s.owner == owner
                && s.star == star
                && !s
                    .task_force
                    .and_then(|t| fleets.task_forces.get(t.0 as usize))
                    .is_some_and(|t| t.travel.is_some())
        })
        .collect()
}

/// Space combat: each conflict, in order, fought out with [`resolve`]
/// between the two empires' ships at the star. A conflict needs ships on
/// both sides and a weapon on at least one; planets do not fight yet.
/// Destroyed ships are gone and leave their task forces.
pub fn fight_battles(state: &mut crate::GameState, conflicts: &[Conflict]) {
    for (n, c) in conflicts.iter().enumerate() {
        let (a, b) = c.empires;
        let sides = [ships_at(state, c.star, a), ships_at(state, c.star, b)];
        if sides.iter().any(Vec::is_empty) {
            continue;
        }
        let mut ids = Vec::new();
        let mut ships = Vec::new();
        for (side, list) in sides.iter().enumerate() {
            for &i in list {
                let ship = &state.fleets.ships[i];
                let Some(design) = state
                    .empire(ship.owner)
                    .and_then(|e| e.designs.get(usize::from(ship.design)))
                else {
                    continue;
                };
                ids.push(i);
                ships.push(CombatShip {
                    side: side as u8,
                    mounts: design
                        .combat
                        .mounts
                        .iter()
                        .map(|&weapon| Mount {
                            weapon,
                            ready_at: 0,
                        })
                        .collect(),
                    defenses: design.combat.defenses,
                });
            }
        }
        if ships.iter().all(|s| s.mounts.is_empty()) {
            continue;
        }
        let mut rng = state.rng(crate::state::streams::COMBAT, n as u64);
        let cfg = BattleConfig {
            distance: Fixed::from_int(ENGAGEMENT_DISTANCE),
            time_limit: TIME_LIMIT,
        };
        let report = resolve(ships, cfg, &mut rng);
        for (k, ship) in report.ships.iter().enumerate() {
            if ship.alive() {
                continue;
            }
            let i = ids[k];
            let id = state.fleets.ships[i].id;
            state.fleets.ships[i].gone = true;
            if let Some(t) = state.fleets.ships[i].task_force.take() {
                if let Some(tf) = state.fleets.task_forces.get_mut(t.0 as usize) {
                    tf.rings.core.retain(|&s| s != id);
                    tf.rings.escorts.retain(|&s| s != id);
                    tf.rings.pickets.retain(|&s| s != id);
                }
            }
        }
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
    fn battles_where_empires_meet() {
        use crate::fleet::{Rings, Ship, TaskForce};
        use crate::travel::Leg;
        use moo3_core::{ShipId, TaskForceId};
        let mut s = crate::GameState::new(1, &Default::default());
        // No colonies in this test: only ships.
        for sys in s.galaxy.systems.iter_mut().flatten() {
            for p in &mut sys.planets {
                p.owner = None;
            }
        }
        let mut add = |owner: u32, star: u32, task_force: Option<u32>| {
            let id = ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: EmpireId(owner),
                design: 0,
                star: StarId(star),
                task_force: task_force.map(TaskForceId),
                gone: false,
            });
        };
        add(2, 5, None);
        add(0, 5, None);
        add(1, 5, None);
        add(0, 5, None);
        add(3, 6, None);
        // Empire 1 is only passing star 6.
        add(1, 6, Some(0));
        add(3, 7, None);
        s.fleets.task_forces.push(TaskForce {
            id: TaskForceId(0),
            owner: EmpireId(1),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(6),
            rings: Rings::default(),
            travel: Some(Leg {
                to: StarId(7),
                progress: Fixed::ZERO,
                total: Fixed::ONE,
            }),
            route: Vec::new(),
            colonize: None,
            disbanded: false,
        });
        let c = |star: u32, a: u32, b: u32| Conflict {
            star: StarId(star),
            empires: (EmpireId(a), EmpireId(b)),
        };
        assert_eq!(find_battles(&s), vec![c(5, 0, 1), c(5, 0, 2), c(5, 1, 2)]);
        // Landing at 6 brings it into a fight there.
        s.fleets.task_forces[0].travel = None;
        assert_eq!(find_battles(&s).last(), Some(&c(6, 1, 3)));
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
