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
//! * every missile rack launches as soon as it is ready while it has
//!   ammunition; the missile flies the engagement distance at its
//!   chassis speed and then fires its warhead once at a random living
//!   enemy. Point defense does not shoot missiles down yet;
//! * every fighter bay launches one fighter at once and another every 90
//!   seconds (the original's relaunch time). A fighter flies in like a
//!   missile, then joins the battle with its own hull and weapon, firing
//!   as a ship does, and can be shot down. How many fighters a launch
//!   holds is not decoded;
//! * all mounts ready at the same instant fire, in ship and mount order,
//!   even those on ships destroyed in that instant, so neither side gets
//!   a first shot and the result depends only on the ships and seed;
//! * the battle ends when at most one side has ships left or the time
//!   limit passes. A planet ([`crate::planet_combat`]) fights as a ship
//!   that cannot move.
//!
//! The rolls, damage and what a hit does are the original's.

use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::ships;

use crate::combat::{fire, next_fire, Bay, Defenses, Rack, Shot, Weapon, WeaponRow, BAY_RELAUNCH};
use crate::fleet::CombatProfile;

/// One weapon mount and when it can fire next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mount {
    pub weapon: Weapon,
    pub ready_at: i64,
}

/// A missile rack and when it can launch next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RackMount {
    pub rack: Rack,
    /// Launches left.
    pub ammo: u32,
    pub ready_at: i64,
}

/// A fighter bay and when it can launch next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BayMount {
    pub bay: Bay,
    pub ready_at: i64,
}

/// A ship in a battle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatShip {
    /// Ships on the same side never fire at each other.
    pub side: u8,
    pub mounts: Vec<Mount>,
    pub racks: Vec<RackMount>,
    pub bays: Vec<BayMount>,
    pub defenses: Defenses,
    /// A fighter launched in this battle, not one of the fleet's ships.
    pub fighter: bool,
    /// A planet ([`crate::planet_combat`]).
    pub planet: bool,
}

impl CombatShip {
    /// A ship as its design builds it (see [`CombatProfile::from_data`]).
    pub fn from_design(side: u8, d: &ships::ShipDesign, table: &[WeaponRow]) -> Self {
        Self::from_profile(side, &CombatProfile::from_data(d, table))
    }

    /// A ship from its design's combat profile, everything ready at 0.
    pub fn from_profile(side: u8, p: &CombatProfile) -> Self {
        Self {
            side,
            mounts: p
                .mounts
                .iter()
                .map(|&weapon| Mount {
                    weapon,
                    ready_at: 0,
                })
                .collect(),
            racks: p
                .racks
                .iter()
                .map(|&rack| RackMount {
                    rack,
                    ammo: rack.ammo,
                    ready_at: 0,
                })
                .collect(),
            bays: p
                .bays
                .iter()
                .map(|&bay| BayMount { bay, ready_at: 0 })
                .collect(),
            defenses: p.defenses,
            fighter: false,
            planet: false,
        }
    }

    /// A fighter from a bay: its hull and its one weapon.
    fn launched(side: u8, bay: &Bay) -> Self {
        Self {
            side,
            mounts: vec![Mount {
                weapon: bay.weapon,
                ready_at: 0,
            }],
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: Defenses {
                shield: None,
                armor: crate::combat::Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: bay.hull,
                destroyed: false,
            },
            fighter: true,
            planet: false,
        }
    }

    pub fn alive(&self) -> bool {
        !self.defenses.destroyed
    }

    fn armed(&self) -> bool {
        !self.mounts.is_empty() || !self.bays.is_empty() || self.racks.iter().any(|r| r.ammo > 0)
    }
}

/// A missile on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Missile {
    side: u8,
    arrive_at: i64,
    warhead: Weapon,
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
    let mut flying: Vec<Missile> = Vec::new();
    let mut fighters: Vec<(i64, CombatShip)> = Vec::new();
    while sides_left(&ships).len() > 1 {
        // The next instant something happens: a mount or rack on a living
        // ship comes ready, or a missile arrives.
        let living = ships.iter().filter(|s| s.alive());
        let Some(t) = living
            .flat_map(|s| {
                s.mounts
                    .iter()
                    .map(|m| m.ready_at)
                    .chain(s.racks.iter().filter(|r| r.ammo > 0).map(|r| r.ready_at))
                    .chain(s.bays.iter().map(|b| b.ready_at))
            })
            .chain(flying.iter().map(|m| m.arrive_at))
            .chain(fighters.iter().map(|f| f.0))
            .min()
        else {
            break;
        };
        if t > cfg.time_limit {
            break;
        }
        // Everything due at that instant acts, even on a ship destroyed
        // during it: ship fire and launches first, in ship order, then
        // arriving missiles in launch order.
        let living: Vec<usize> = (0..ships.len()).filter(|&i| ships[i].alive()).collect();
        for &i in &living {
            for m in 0..ships[i].mounts.len() {
                if ships[i].mounts[m].ready_at != t {
                    continue;
                }
                let weapon = ships[i].mounts[m].weapon;
                // A weapon with no delay would fire forever at one instant.
                ships[i].mounts[m].ready_at = next_fire(t, &weapon).max(t + 1);
                let side = ships[i].side;
                volleys += strike(&mut ships, side, &weapon, &shot, t, rng);
            }
            for r in 0..ships[i].racks.len() {
                let rm = ships[i].racks[r];
                if rm.ready_at != t || rm.ammo == 0 {
                    continue;
                }
                ships[i].racks[r].ammo -= 1;
                ships[i].racks[r].ready_at = next_fire(t, &rm.rack.warhead).max(t + 1);
                flying.push(Missile {
                    side: ships[i].side,
                    arrive_at: t + rm.rack.flight_time(cfg.distance),
                    warhead: rm.rack.warhead,
                });
            }
        }
        for &i in &living {
            for b in 0..ships[i].bays.len() {
                let bm = ships[i].bays[b];
                if bm.ready_at != t {
                    continue;
                }
                ships[i].bays[b].ready_at = t + BAY_RELAUNCH;
                let arrive = t + bm.bay.flight_time(cfg.distance);
                fighters.push((arrive, CombatShip::launched(ships[i].side, &bm.bay)));
            }
        }
        // Fighters that arrive join the battle and fire at once.
        let (joining, still): (Vec<_>, Vec<_>) = fighters.into_iter().partition(|f| f.0 == t);
        fighters = still;
        for (_, mut f) in joining {
            let side = f.side;
            let weapon = f.mounts[0].weapon;
            f.mounts[0].ready_at = next_fire(t, &weapon).max(t + 1);
            ships.push(f);
            volleys += strike(&mut ships, side, &weapon, &shot, t, rng);
        }
        let (now, later): (Vec<Missile>, Vec<Missile>) =
            flying.into_iter().partition(|m| m.arrive_at == t);
        flying = later;
        for m in now {
            volleys += strike(&mut ships, m.side, &m.warhead, &shot, t, rng);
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

/// One firing at a random living enemy of `side`; 0 if there is none.
fn strike(
    ships: &mut [CombatShip],
    side: u8,
    weapon: &Weapon,
    shot: &Shot,
    t: i64,
    rng: &mut GameRng,
) -> u32 {
    let targets = enemies(ships, side);
    if targets.is_empty() {
        return 0;
    }
    let target = targets[rng.range_i64(0, targets.len() as i64) as usize];
    let volley = fire(weapon, shot, rng);
    for _ in 0..volley.hits {
        ships[target]
            .defenses
            .take(weapon.hit(volley.damage, t), rng);
    }
    1
}

/// Two empires that fight at a star this turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Conflict {
    pub star: StarId,
    /// The lower empire id first.
    pub empires: (EmpireId, EmpireId),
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
            .is_some_and(|t| t.travel.is_some() || t.expedition);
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
                if state.diplomacy.hostile(a, b) {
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
/// Combat clock at which a battle no one plays stops (`0x46caa0`, the
/// combat's `+0x2b` unset): half the game's combat timer, never under two
/// minutes. With no timer (-1 seconds in the original) half of it is below
/// two minutes too, so such a battle also stops at two minutes.
pub fn time_limit(timer: Option<u32>) -> i64 {
    let seconds = timer.map_or(-1, |m| i64::from(m) * 60);
    // The original halves a float: -0.5 for no timer.
    if seconds < 240 {
        12_000
    } else {
        seconds * 100 / 2
    }
}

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

/// The planets one empire owns at a star, in orbit order.
fn planets_at(state: &crate::GameState, star: StarId, owner: EmpireId) -> Vec<usize> {
    state
        .galaxy
        .systems
        .get(star.0 as usize)
        .and_then(|s| s.as_ref())
        .map(|s| {
            (0..s.planets.len())
                .filter(|&i| s.planets[i].owner == Some(owner))
                .collect()
        })
        .unwrap_or_default()
}

/// The parts an empire's planets fight with (none without the designer's
/// rules).
fn arsenal(state: &crate::GameState, empire: EmpireId) -> crate::planet_combat::Arsenal {
    let (Some(fleet), Some(races), Some(e)) = (
        state.fleet_rules.as_ref(),
        state.races.as_ref(),
        state.empire(empire),
    ) else {
        return Default::default();
    };
    let Some(design) = fleet.design.as_ref() else {
        return Default::default();
    };
    crate::planet_combat::Arsenal::of_empire(design, &races.research, &e.tech, &fleet.weapons)
}

/// Space combat: each conflict, in order, fought out with [`resolve`]
/// between the two empires' ships at the star and their planets there
/// ([`crate::planet_combat`], after the ships). A conflict needs ships on
/// at least one side, ships or a planet on the other, and a weapon on
/// either. Destroyed ships are gone and leave their task forces; a
/// planet keeps nothing of the battle.
pub fn fight_battles(state: &mut crate::GameState, conflicts: &[Conflict]) -> Vec<BattleRecord> {
    let mut records = Vec::new();
    let mut arsenals: std::collections::BTreeMap<EmpireId, crate::planet_combat::Arsenal> =
        std::collections::BTreeMap::new();
    for (n, c) in conflicts.iter().enumerate() {
        let (a, b) = c.empires;
        let sides = [ships_at(state, c.star, a), ships_at(state, c.star, b)];
        let planets = [planets_at(state, c.star, a), planets_at(state, c.star, b)];
        if sides.iter().all(Vec::is_empty)
            || (0..2).any(|i| sides[i].is_empty() && planets[i].is_empty())
        {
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
                ships.push(CombatShip::from_profile(side as u8, &design.combat));
            }
        }
        for (side, (list, owner)) in planets.iter().zip([a, b]).enumerate() {
            if list.is_empty() {
                continue;
            }
            arsenals
                .entry(owner)
                .or_insert_with(|| arsenal(state, owner));
            let (Some(x), Some(races), Some(system)) = (
                arsenals.get(&owner),
                state.races.as_ref(),
                state
                    .galaxy
                    .systems
                    .get(c.star.0 as usize)
                    .and_then(|s| s.as_ref()),
            ) else {
                continue;
            };
            for &p in list {
                ships.push(crate::planet_combat::combatant(
                    side as u8,
                    x,
                    &races.research,
                    &system.planets[p].buildings,
                ));
            }
        }
        if !ships.iter().any(CombatShip::armed) {
            continue;
        }
        let mut rng = state.rng(crate::state::streams::COMBAT, n as u64);
        let cfg = BattleConfig {
            distance: Fixed::from_int(ENGAGEMENT_DISTANCE),
            time_limit: time_limit(state.fleets.combat_timer),
        };
        let hulls: Vec<Fixed> = ships.iter().map(|s| s.defenses.hull).collect();
        let mut record = BattleRecord {
            star: c.star,
            empires: [a, b],
            ships: [0; 2],
            planets: [planets[0].len() as u32, planets[1].len() as u32],
            hull: [0; 2],
            lost: [0; 2],
            winner: None,
        };
        for (ship, hull) in ships.iter().zip(&hulls) {
            let side = usize::from(ship.side);
            record.hull[side] += hull.round();
        }
        for &i in &ids {
            record.ships[usize::from(state.fleets.ships[i].owner != a)] += 1;
        }
        let report = resolve(ships, cfg, &mut rng);
        record.winner = report.winner.map(|w| record.empires[usize::from(w)]);
        // Fighters were added after the fleet's ships.
        let mut hit = Vec::new();
        let mut lost = [Fixed::ZERO; 2];
        for ((ship, &i), hull) in report.ships.iter().zip(&ids).zip(&hulls) {
            if ship.alive() {
                continue;
            }
            let side = usize::from(state.fleets.ships[i].owner != a);
            lost[side] += *hull;
            record.lost[side] += 1;
            let id = state.fleets.ships[i].id;
            state.fleets.ships[i].gone = true;
            if let Some(t) = state.fleets.ships[i].task_force.take() {
                if let Some(tf) = state.fleets.task_forces.get_mut(t.0 as usize) {
                    tf.rings.core.retain(|&s| s != id);
                    tf.rings.escorts.retain(|&s| s != id);
                    tf.rings.pickets.retain(|&s| s != id);
                    hit.push(t.0 as usize);
                }
            }
        }
        // A task force that lost ships loses the troops it no longer has
        // room for (`0x4998c0`).
        hit.sort_unstable();
        hit.dedup();
        for t in hit {
            let owner = state.fleets.task_forces[t].owner;
            if let Some(e) = state.empires.iter().find(|e| e.id == owner) {
                state.fleets.cap_troops(t, &e.designs);
            }
        }
        // War losses (`0x468970`): each side's lost hull points / 100,
        // rounded, at least 1, against the other.
        for (side, (victim, by)) in [(a, b), (b, a)].into_iter().enumerate() {
            if lost[side] > Fixed::ZERO {
                let n = lost[side].div_int(100).round().max(1) as i32;
                state.diplomacy.record_loss(victim, by, |l| l.troops += n);
            }
        }
        records.push(record);
    }
    records
}

/// What a space battle came to, for the turn report: the two sides
/// (the lower empire id first) and, for each, its ships (task force ships
/// only, not fighters), planets, hull points at the start, and ships
/// lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleRecord {
    pub star: StarId,
    pub empires: [EmpireId; 2],
    pub ships: [u32; 2],
    pub planets: [u32; 2],
    pub hull: [i64; 2],
    pub lost: [u32; 2],
    /// The only side with ships left, if exactly one has.
    pub winner: Option<EmpireId>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Armor;

    fn f(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    #[test]
    fn the_time_limit_is_half_the_combat_timer() {
        // Five minutes (the default): two and a half.
        assert_eq!(time_limit(Some(5)), 15_000);
        assert_eq!(time_limit(Some(20)), 60_000);
        // Never under two minutes, nor with no timer.
        assert_eq!(time_limit(Some(1)), 12_000);
        assert_eq!(time_limit(Some(4)), 12_000);
        assert_eq!(time_limit(None), 12_000);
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
            racks: Vec::new(),
            bays: Vec::new(),
            fighter: false,
            planet: false,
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
            disbanding: false,
            expedition: false,
            duty: None,
            troops: Vec::new(),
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

    fn launcher(side: u8, ammo: u32, hull: i64) -> CombatShip {
        let mut s = ship(side, 0, hull);
        s.racks.push(RackMount {
            rack: Rack {
                // Reloads in 10 seconds, hits for 25.
                warhead: Weapon {
                    near_damage: f(25),
                    far_damage: f(25),
                    fire_delay: f(10),
                    ..gun()
                },
                ammo,
                speed: f(100),
                hull: f(1),
            },
            ammo,
            ready_at: 0,
        });
        s
    }

    #[test]
    fn missiles_fly_then_hit() {
        // 500 away at 100 a second: launched at 0, they land at 500.
        let r = resolve(
            vec![launcher(0, 2, 1000), ship(1, 0, 40)],
            cfg(),
            &mut GameRng::new(1),
        );
        // The first does 25, the second (launched at 1000) finishes it.
        assert_eq!(r.winner, Some(0));
        assert_eq!(r.ended_at, 1500);
        assert_eq!(r.volleys, 2);
        assert_eq!(r.ships[0].racks[0].ammo, 0);
    }

    #[test]
    fn a_rack_runs_out() {
        let r = resolve(
            vec![launcher(0, 1, 1000), ship(1, 0, 40)],
            cfg(),
            &mut GameRng::new(1),
        );
        assert_eq!((r.winner, r.ended_at, r.volleys), (None, 500, 1));
        assert_eq!(r.ships[1].defenses.hull, f(15));
    }

    #[test]
    fn fighters_fly_in_and_fight() {
        let mut carrier = ship(0, 0, 1000);
        carrier.bays.push(BayMount {
            bay: Bay {
                weapon: gun(),
                hull: f(15),
                speed: f(100),
            },
            ready_at: 0,
        });
        // The fighter lands at 500 and fires each second for 10: 35 hull
        // takes four shots, at 500, 600, 700 and 800.
        let r = resolve(vec![carrier, ship(1, 0, 35)], cfg(), &mut GameRng::new(1));
        assert_eq!(r.winner, Some(0));
        assert_eq!(r.ended_at, 800);
        assert_eq!(r.ships.len(), 3);
        assert!(r.ships[2].fighter && r.ships[2].alive());
    }

    #[test]
    fn fighters_can_be_shot_down() {
        let mut carrier = ship(0, 0, 1000);
        carrier.bays.push(BayMount {
            bay: Bay {
                weapon: Weapon {
                    max_accuracy: Fixed::ZERO,
                    ..gun()
                },
                hull: f(15),
                speed: f(100),
            },
            ready_at: 0,
        });
        let r = resolve(
            vec![carrier, ship(1, 1, 1000)],
            BattleConfig {
                time_limit: 1000,
                ..cfg()
            },
            &mut GameRng::new(1),
        );
        // The defender's gun picks between the carrier and the fighter.
        let lost = r.ships.iter().filter(|s| s.fighter && !s.alive()).count();
        assert!(lost >= 1, "{:?}", r.ships);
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
