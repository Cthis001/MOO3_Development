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
//!   that cannot move;
//! * a side that is losing may break off ([`retreat_chance`]): its task
//!   forces fight on for fifteen seconds and are then away, out of the
//!   battle and unharmed from there on.
//!
//! The rolls, damage and what a hit does are the original's.

use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::ships;

use crate::combat::{
    damage_rate, fire, next_fire, Bay, Defenses, Rack, Shot, Weapon, WeaponRow, BAY_RELAUNCH,
};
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
    /// The task force it fights in, numbered within the battle. `None`
    /// for a planet and for a ship in no task force, which cannot
    /// retreat; a fighter has its carrier's.
    pub group: Option<u32>,
    /// It got away from the battle: it neither fires nor is fired at.
    pub retreated: bool,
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
            group: None,
            retreated: false,
        }
    }

    /// A fighter from a bay: its hull and its one weapon.
    fn launched(side: u8, group: Option<u32>, bay: &Bay) -> Self {
        Self {
            side,
            group,
            retreated: false,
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

    /// Still in the fight: not destroyed and not away.
    pub fn present(&self) -> bool {
        self.alive() && !self.retreated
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
        .filter(|&i| ships[i].present() && ships[i].side != side)
        .collect()
}

fn sides_left(ships: &[CombatShip]) -> Vec<u8> {
    let mut s: Vec<u8> = ships
        .iter()
        .filter(|s| s.present())
        .map(|s| s.side)
        .collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// How a side's empire stands with its enemy's, which its retreat is
/// decided with (`tSCAI_ActionGoalBase` slot 7, `0x5423f0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetreatRule {
    /// Its casus belli against the enemy (`0x5c0640`; 0 with no record).
    pub casus_belli: i32,
    /// Its border policy toward the enemy (`0x5be080`): 0 a quiet front,
    /// 1 a defensive front, 2 total war, 4 with no record.
    pub border_policy: u8,
}

/// What a side sees when it decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Odds {
    /// The damage a second its task forces and planets are estimated to
    /// do, and the enemy's.
    pub own_damage: Fixed,
    pub enemy_damage: Fixed,
    /// Its ships still fighting, and the enemy's.
    pub own_ships: u32,
    pub enemy_ships: u32,
    /// Its ships when the battle began.
    pub started_with: u32,
}

/// Distance the damage estimate is taken at (`0x6a4`), whatever the
/// distance the battle is fought at.
pub const ESTIMATE_DISTANCE: i64 = 1700;
/// Hundredths of a second between a side's decisions (the goal's period,
/// 5.0), before the jitter.
pub const RETREAT_CHECK: i64 = 500;
/// Hundredths of a second a task force still fights after the order to
/// retreat (`tSCAI_GroupRetreat` `+0x5c`, 15.0).
pub const RETREAT_DELAY: i64 = 1500;

/// The chance a side breaks off at one decision (`0x5423f0`), `None`
/// when it stays for certain.
///
/// `R` is its estimated damage over the enemy's (its own as it is when
/// the enemy's is nothing). At a half or more it stays. From a quarter
/// to a half it stays while it still has the numbers: with `T` = casus
/// belli x 0.0005 + 0.5, when the part of its ships it has left is
/// above `T` it stays if its ships for each enemy ship are above `T`
/// too, and otherwise only if it has two ships or more for each enemy
/// ship. Failing that, and always below a quarter, the chance is
/// `(1 - R) / 2` plus 0.25 on a quiet front (or with no record), 0.10
/// on a defensive front, 0.05 in total war.
pub fn retreat_chance(rule: &RetreatRule, o: &Odds) -> Option<Fixed> {
    let part = |n: i64, d: i64| Fixed::from_ratio(n, d).unwrap_or(Fixed::ZERO);
    let half = part(1, 2);
    let quarter = part(1, 4);
    let r = o
        .own_damage
        .checked_div(o.enemy_damage)
        .unwrap_or(o.own_damage);
    if r >= half {
        return None;
    }
    if r >= quarter {
        let t = part(i64::from(rule.casus_belli), 2000) + half;
        let left = part(i64::from(o.own_ships), i64::from(o.started_with));
        let each = Fixed::from_ratio(i64::from(o.own_ships), i64::from(o.enemy_ships))
            .unwrap_or(Fixed::from_int(i64::from(o.own_ships)));
        let stays = if left > t {
            each > t
        } else {
            each >= Fixed::from_int(2)
        };
        if stays {
            return None;
        }
    }
    let base = match rule.border_policy {
        1 => part(10, 100),
        2 => part(5, 100),
        3 => Fixed::ZERO,
        _ => quarter,
    };
    Some((Fixed::ONE - r) * half + base)
}

/// The two sides' retreat decisions through a battle.
struct Watch {
    rules: [Option<RetreatRule>; 2],
    /// Each side's ships at the start (the goal's `+0xb0`).
    started: [u32; 2],
    /// When each side next decides.
    check_at: [Option<i64>; 2],
    /// When each side's task forces are away, once it has decided to go.
    away_at: [Option<i64>; 2],
    /// Which entry each starting ship counts in: its task force's first
    /// ship, or itself.
    entry: Vec<usize>,
    /// Each entry's estimate, kept from the last time it was above
    /// nothing (`0x552b00` stores `+0xc8` only then).
    estimate: Vec<Fixed>,
}

impl Watch {
    fn new(ships: &[CombatShip], rules: [Option<RetreatRule>; 2]) -> Self {
        let entry: Vec<usize> = (0..ships.len())
            .map(|i| match ships[i].group {
                Some(g) => (0..i)
                    .find(|&j| ships[j].side == ships[i].side && ships[j].group == Some(g))
                    .unwrap_or(i),
                None => i,
            })
            .collect();
        let mut w = Self {
            rules,
            started: [0; 2],
            check_at: [None; 2],
            away_at: [None; 2],
            estimate: vec![Fixed::ZERO; ships.len()],
            entry,
        };
        for side in 0..2u8 {
            let s = usize::from(side);
            w.started[s] = w.count(ships, side);
            // A side with no task force has nothing that could go.
            let can_go = ships.iter().any(|x| x.side == side && x.group.is_some());
            w.check_at[s] = (rules[s].is_some() && can_go).then_some(RETREAT_CHECK);
        }
        w
    }

    /// A ship whose task force has been told to go is out of the counts
    /// and the estimates (`+0x1f`).
    fn going(&self, s: &CombatShip) -> bool {
        let told = self.away_at.get(usize::from(s.side));
        s.group.is_some() && told.is_some_and(Option::is_some)
    }

    /// A side's ships still fighting (`0x5a8490`): not its planets nor
    /// its fighters.
    fn count(&self, ships: &[CombatShip], side: u8) -> u32 {
        ships
            .iter()
            .filter(|s| s.side == side && s.present() && !s.planet && !s.fighter && !self.going(s))
            .count() as u32
    }

    /// Estimate every entry again (`tQuery_EstimatedDamage`, `0x5a7e30`):
    /// what its guns do a second at [`ESTIMATE_DISTANCE`]. Missiles and
    /// fighters are not in it (their components answer no such query).
    fn estimate(&mut self, ships: &[CombatShip]) {
        let at = Shot::at(Fixed::from_int(ESTIMATE_DISTANCE));
        let mut fresh = vec![Fixed::ZERO; self.estimate.len()];
        for (i, &e) in self.entry.iter().enumerate() {
            if ships[i].present() {
                for m in &ships[i].mounts {
                    fresh[e] += damage_rate(&m.weapon, &at);
                }
            }
        }
        for (kept, new) in self.estimate.iter_mut().zip(fresh) {
            if new > Fixed::ZERO {
                *kept = new;
            }
        }
    }

    /// A side's estimates summed over its entries still fighting.
    fn damage(&self, ships: &[CombatShip], side: u8) -> Fixed {
        let mut sum = Fixed::ZERO;
        for e in 0..self.estimate.len() {
            let fights = self.entry.iter().enumerate().any(|(i, &x)| {
                x == e && ships[i].side == side && ships[i].present() && !self.going(&ships[i])
            });
            if fights {
                sum += self.estimate[e];
            }
        }
        sum
    }

    /// One side's decision at `t`. The goal first draws when it decides
    /// next: the period, a third of it either way in tenths of a second.
    fn decide(&mut self, ships: &[CombatShip], side: u8, t: i64, ai: &mut GameRng) {
        let s = usize::from(side);
        let Some(rule) = self.rules[s] else {
            return;
        };
        let down = ai.range_i64(0, 2) == 0;
        let tenths = ai.range_i64(0, 18);
        let jitter = if down { -tenths } else { tenths } * 10;
        self.check_at[s] = Some(t + RETREAT_CHECK + jitter);
        self.estimate(ships);
        let can_go = ships
            .iter()
            .any(|x| x.side == side && x.group.is_some() && x.present());
        if !can_go {
            self.check_at[s] = None;
            return;
        }
        let other = 1 - side;
        let odds = Odds {
            own_damage: self.damage(ships, side),
            enemy_damage: self.damage(ships, other),
            own_ships: self.count(ships, side),
            enemy_ships: self.count(ships, other),
            started_with: self.started[s],
        };
        let Some(chance) = retreat_chance(&rule, &odds) else {
            return;
        };
        let roll = Fixed::from_ratio(ai.range_i64(0, 10_000), 10_000).unwrap_or(Fixed::ZERO);
        if roll <= chance {
            self.away_at[s] = Some(t + RETREAT_DELAY);
            self.check_at[s] = None;
        }
    }
}

/// Fight it out, neither side breaking off.
pub fn resolve(ships: Vec<CombatShip>, cfg: BattleConfig, rng: &mut GameRng) -> BattleReport {
    // With no rule the other generator is never drawn from.
    let mut unused = GameRng::new(0);
    resolve_with_retreats(ships, cfg, [None; 2], &mut unused, rng)
}

/// Fight it out. A side with a rule decides every five seconds or so
/// whether to break off ([`retreat_chance`]), with rolls from `ai` (the
/// original's global generator, not the combat's); a side with none
/// never does (one a player commands, or one at its own capital).
pub fn resolve_with_retreats(
    mut ships: Vec<CombatShip>,
    cfg: BattleConfig,
    rules: [Option<RetreatRule>; 2],
    ai: &mut GameRng,
    rng: &mut GameRng,
) -> BattleReport {
    let shot = Shot::at(cfg.distance);
    let mut watch = Watch::new(&ships, rules);
    let mut ended_at = 0;
    let mut volleys = 0;
    let mut flying: Vec<Missile> = Vec::new();
    let mut fighters: Vec<(i64, CombatShip)> = Vec::new();
    while sides_left(&ships).len() > 1 {
        // The next instant something happens: a mount or rack on a living
        // ship comes ready, or a missile arrives.
        let living = ships.iter().filter(|s| s.present());
        let Some(fire_at) = living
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
        // A side's decision, or its getting away, may come first.
        let t = watch
            .check_at
            .iter()
            .chain(&watch.away_at)
            .flatten()
            .fold(fire_at, |t, &e| t.min(e));
        if t > cfg.time_limit {
            break;
        }
        // Task forces that have had their fifteen seconds are away
        // (`tSCD_TaskForceRetreat`), their fighters with them.
        for side in 0..2u8 {
            if watch.away_at[usize::from(side)] != Some(t) {
                continue;
            }
            watch.away_at[usize::from(side)] = None;
            for s in ships.iter_mut().filter(|s| s.side == side) {
                if s.group.is_some() && s.alive() {
                    s.retreated = true;
                }
            }
            fighters.retain(|f| f.1.side != side || f.1.group.is_none());
        }
        if sides_left(&ships).len() < 2 {
            ended_at = t;
            break;
        }
        for side in 0..2u8 {
            if watch.check_at[usize::from(side)] == Some(t) {
                watch.decide(&ships, side, t, ai);
            }
        }
        // Everything due at that instant acts, even on a ship destroyed
        // during it: ship fire and launches first, in ship order, then
        // arriving missiles in launch order.
        let living: Vec<usize> = (0..ships.len()).filter(|&i| ships[i].present()).collect();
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
                let craft = CombatShip::launched(ships[i].side, ships[i].group, &bm.bay);
                fighters.push((arrive, craft));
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
/// (not passing through on a lane, nor waiting in reserve: [`in_reserve`]) and the empires whose colonies are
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
    for ship in fleets.ships.iter() {
        if ship.gone || in_reserve(state, ship) {
            continue;
        }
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

/// The most task forces a side brings to a battle (`0x9055d0`). Its system
/// ships count as one.
pub const MOST_TASK_FORCES: usize = 10;
/// The most of an empire's system ships that fight (`0x46bd90`).
pub const MOST_SYSTEM_SHIPS: usize = 18;

/// Whether a ship waits for a task force. The original keeps such ships on
/// the empire's own list (`+0x29c`), at no star, so they neither fight nor
/// are fought. The Guardian's ships stand with the system's.
fn in_reserve(state: &crate::GameState, ship: &crate::fleet::Ship) -> bool {
    ship.task_force.is_none()
        && ship.owner != crate::guardian::GUARDIAN
        && state
            .design(ship.owner, ship.design)
            .is_some_and(|d| d.kind == crate::fleet::HullKind::Star)
}

/// The ships one empire fights with at a star, in id order: those of its
/// task forces not on a lane, and its system ships and orbitals. The
/// system ships are one more task force, "System Defense Ships", with at
/// most [`MOST_SYSTEM_SHIPS`] of them. That one counts first, then the
/// task forces in id order, up to [`MOST_TASK_FORCES`] (`0x4d0a50`); the
/// rest sit the battle out.
fn ships_at(state: &crate::GameState, star: StarId, owner: EmpireId) -> Vec<usize> {
    let here = all_ships_at(state, star, owner);
    let fleets = &state.fleets;
    let is_system = |i: usize| {
        let s = &fleets.ships[i];
        s.task_force.is_none()
            && state
                .design(s.owner, s.design)
                .is_some_and(|d| d.kind == crate::fleet::HullKind::System)
    };
    let system = here.iter().filter(|&&i| is_system(i)).count();
    let forces: std::collections::BTreeSet<u32> = here
        .iter()
        .filter_map(|&i| fleets.ships[i].task_force.map(|t| t.0))
        .collect();
    let room = MOST_TASK_FORCES - usize::from(system > 0);
    let fights: Vec<u32> = forces.into_iter().take(room).collect();
    let mut placed = 0;
    here.into_iter()
        .filter(|&i| match fleets.ships[i].task_force {
            Some(t) => fights.contains(&t.0),
            None if is_system(i) => {
                placed += 1;
                placed <= MOST_SYSTEM_SHIPS
            }
            None => true,
        })
        .collect()
}

/// The ships one empire has at a star, not on a lane nor in reserve, in id
/// order.
fn all_ships_at(state: &crate::GameState, star: StarId, owner: EmpireId) -> Vec<usize> {
    let fleets = &state.fleets;
    (0..fleets.ships.len())
        .filter(|&i| {
            let s = &fleets.ships[i];
            !s.gone
                && s.owner == owner
                && s.star == star
                && !in_reserve(state, s)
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

/// Space combat: each conflict, in order, fought out with
/// [`resolve_with_retreats`] between the two empires' ships at the star
/// and their planets there ([`crate::planet_combat`], after the ships).
/// A conflict needs ships on at least one side, ships or a planet on the
/// other, and a weapon on either. Destroyed ships are gone and leave
/// their task forces; a planet keeps nothing of the battle. A task force
/// that got away is turned back ([`turn_back`]).
///
/// No battle is played by hand here, so the computer decides the retreat
/// of both sides (the original does so for every side no player
/// commands, `0x46b050`), a person's task forces included. A side at its
/// own capital never retreats.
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
                let Some(design) = state.design(ship.owner, ship.design) else {
                    continue;
                };
                ids.push(i);
                let mut combatant = CombatShip::from_profile(side as u8, &design.combat);
                combatant.group = ship.task_force.map(|t| t.0);
                ships.push(combatant);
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
        // The retreat rolls have a generator of their own, as in the
        // original.
        let mut ai = state.rng(crate::state::streams::COMBAT, (1 << 32) | n as u64);
        let rule = |me: EmpireId, other: EmpireId| {
            let at_capital = state
                .empire(me)
                .is_some_and(|e| e.capital.is_some() && e.home == Some(c.star));
            let side = state.diplomacy.relation(me, other).and_then(|r| r.side(me));
            (!at_capital).then(|| RetreatRule {
                casus_belli: side.map_or(0, |s| s.casus_belli),
                border_policy: side.map_or(crate::diplomacy::NO_POLICY, |s| s.border_policy),
            })
        };
        let rules = [rule(a, b), rule(b, a)];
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
            retreated: [0; 2],
            winner: None,
        };
        for (ship, hull) in ships.iter().zip(&hulls) {
            let side = usize::from(ship.side);
            record.hull[side] += hull.round();
        }
        for &i in &ids {
            record.ships[usize::from(state.fleets.ships[i].owner != a)] += 1;
        }
        let report = resolve_with_retreats(ships, cfg, rules, &mut ai, &mut rng);
        record.winner = report.winner.map(|w| record.empires[usize::from(w)]);
        // Fighters were added after the fleet's ships.
        let mut hit = Vec::new();
        let mut away = Vec::new();
        let mut lost = [Fixed::ZERO; 2];
        for ((ship, &i), hull) in report.ships.iter().zip(&ids).zip(&hulls) {
            let side = usize::from(state.fleets.ships[i].owner != a);
            if ship.alive() {
                if ship.retreated {
                    record.retreated[side] += 1;
                    away.extend(state.fleets.ships[i].task_force.map(|t| t.0 as usize));
                }
                continue;
            }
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
        away.sort_unstable();
        away.dedup();
        for t in away {
            turn_back(state, t);
        }
        records.push(record);
    }
    records
}

/// What becomes of a task force that got away from a battle (the combat
/// results' case 1, `0x639770`): it drops its duty and what it was to
/// settle, its route becomes the star it last left, and it is blocked
/// ([`crate::fleet::TaskForce::blocked`]) until it has moved. One that
/// never moved goes to a star one lane away instead, each as likely. A
/// person whose colony task force it was is told `ColonyShipBlocked`,
/// unless the Colonization policy has the AI settling for them.
pub fn turn_back(state: &mut crate::GameState, task_force: usize) {
    let Some(tf) = state.fleets.task_forces.get(task_force) else {
        return;
    };
    let (owner, star) = (tf.owner, tf.star);
    let told = tf.colonize.is_some()
        && state
            .empire(owner)
            .is_some_and(|e| e.controller == crate::empire::Controller::Human && !e.auto_colonize);
    let known = |s: &StarId| (s.0 as usize) < state.galaxy.stars.len();
    let back = tf.last_star.filter(known).or_else(|| {
        let near: Vec<StarId> = state
            .galaxy
            .lanes
            .iter()
            .filter_map(|l| match (l.from == star, l.to == star) {
                (true, _) => Some(l.to),
                (_, true) => Some(l.from),
                _ => None,
            })
            .collect();
        let mut rng = state.rng(crate::state::streams::COMBAT, (2 << 32) | task_force as u64);
        (!near.is_empty()).then(|| near[rng.range_i64(0, near.len() as i64) as usize])
    });
    if told {
        state.reports.push(crate::reports::Report::new(
            owner,
            crate::reports::kind::COLONY_SHIP_BLOCKED,
        ));
    }
    let tf = &mut state.fleets.task_forces[task_force];
    tf.duty = None;
    tf.colonize = None;
    tf.route.clear();
    tf.route.extend(back);
    tf.blocked = true;
}

/// What a space battle came to, for the turn report: the two sides
/// (the lower empire id first) and, for each, its ships (task force ships
/// only, not fighters), planets, hull points at the start, ships lost,
/// and ships that got away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleRecord {
    pub star: StarId,
    pub empires: [EmpireId; 2],
    pub ships: [u32; 2],
    pub planets: [u32; 2],
    pub hull: [i64; 2],
    pub lost: [u32; 2],
    pub retreated: [u32; 2],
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
            group: None,
            retreated: false,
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

    fn odds(own: i64, enemy: i64, ships: [u32; 3]) -> Odds {
        Odds {
            own_damage: f(own),
            enemy_damage: f(enemy),
            own_ships: ships[0],
            enemy_ships: ships[1],
            started_with: ships[2],
        }
    }

    fn rule(casus_belli: i32, border_policy: u8) -> RetreatRule {
        RetreatRule {
            casus_belli,
            border_policy,
        }
    }

    #[test]
    fn a_side_stays_while_it_does_half_the_enemys_damage() {
        let r = rule(0, 0);
        assert_eq!(retreat_chance(&r, &odds(50, 100, [1, 9, 9])), None);
        assert_eq!(retreat_chance(&r, &odds(300, 100, [1, 9, 9])), None);
        // Against an enemy that does none, its own figure stands alone.
        assert_eq!(retreat_chance(&r, &odds(1, 0, [1, 9, 9])), None);
        // Doing none itself, the chance is a half plus the front's part.
        let c = |n: i64| Fixed::from_ratio(n, 100);
        assert_eq!(retreat_chance(&r, &odds(0, 100, [1, 1, 1])), c(75));
        assert_eq!(retreat_chance(&r, &odds(0, 0, [1, 1, 1])), c(75));
        assert_eq!(retreat_chance(&rule(0, 1), &odds(0, 100, [1, 1, 1])), c(60));
        assert_eq!(retreat_chance(&rule(0, 2), &odds(0, 100, [1, 1, 1])), c(55));
        assert_eq!(retreat_chance(&rule(0, 3), &odds(0, 100, [1, 1, 1])), c(50));
        assert_eq!(retreat_chance(&rule(0, 4), &odds(0, 100, [1, 1, 1])), c(75));
        // A fifth of the enemy's damage: (1 - 0.2) / 2 + 0.25.
        assert_eq!(retreat_chance(&r, &odds(20, 100, [9, 1, 9])), c(65));
    }

    #[test]
    fn between_a_quarter_and_a_half_the_numbers_decide() {
        // R is 0.4, so a roll would be at (1 - 0.4) / 2 + 0.25 = 0.55,
        // give or take the last bit.
        let rolls = |c: Option<Fixed>| c.is_some_and(|c| (c - f(55).div_int(100)).raw().abs() < 4);
        let r = rule(0, 0);
        // T is 0.5. With more than half its ships left it stays while it
        // has more than half a ship for each of the enemy's.
        assert_eq!(retreat_chance(&r, &odds(40, 100, [6, 10, 10])), None);
        assert!(rolls(retreat_chance(&r, &odds(40, 100, [6, 12, 10]))));
        // With half or fewer left it needs two for one.
        assert_eq!(retreat_chance(&r, &odds(40, 100, [5, 2, 10])), None);
        assert!(rolls(retreat_chance(&r, &odds(40, 100, [5, 3, 10]))));
        // No enemy ships (a planet): its own count is the figure.
        assert_eq!(retreat_chance(&r, &odds(40, 100, [2, 0, 10])), None);
        assert!(rolls(retreat_chance(&r, &odds(40, 100, [1, 0, 10]))));
        // A casus belli of 400 lifts T to 0.7: six in ten left is no
        // longer above it.
        assert!(rolls(retreat_chance(
            &rule(400, 0),
            &odds(40, 100, [6, 10, 10])
        )));
        assert_eq!(
            retreat_chance(&rule(400, 0), &odds(40, 100, [6, 3, 10])),
            None
        );
    }

    /// A ship in task force `group`.
    fn grouped(side: u8, guns: usize, hull: i64, group: u32) -> CombatShip {
        CombatShip {
            group: Some(group),
            ..ship(side, guns, hull)
        }
    }

    #[test]
    fn the_weaker_side_gets_away() {
        // Unarmed and tough against one gun: its chance is three in four
        // at each decision, and the gun cannot end it first.
        let fleet = || vec![grouped(0, 0, 100_000, 0), grouped(1, 1, 50, 1)];
        let rules = [Some(rule(0, 0)); 2];
        let r = resolve_with_retreats(
            fleet(),
            cfg(),
            rules,
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert_eq!(r.winner, Some(1));
        assert!(r.ships[0].alive() && r.ships[0].retreated);
        assert!(!r.ships[1].retreated);
        // The first decision is at five seconds, and it takes fifteen
        // more to be away.
        assert!(r.ended_at >= RETREAT_CHECK + RETREAT_DELAY);
        assert!(r.ended_at < cfg().time_limit);
        // It was fired at until then, and not after.
        assert!(r.ships[0].defenses.hull < f(100_000));
        assert_eq!(i64::from(r.volleys), (r.ended_at - 1) / 100 + 1);
        // With no rule it stays to the end.
        let stays = resolve_with_retreats(
            fleet(),
            cfg(),
            [None, Some(rule(0, 0))],
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert_eq!(stays.winner, None);
        assert_eq!(stays.ended_at, cfg().time_limit);
        assert!(!stays.ships[0].retreated);
        // A ship in no task force cannot go.
        let loose = resolve_with_retreats(
            vec![ship(0, 0, 100_000), grouped(1, 1, 50, 1)],
            cfg(),
            rules,
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert_eq!(loose.winner, None);
        assert!(!loose.ships[0].retreated);
    }

    #[test]
    fn evenly_matched_sides_fight_it_out() {
        let fleet = vec![grouped(0, 1, 400, 0), grouped(1, 1, 400, 1)];
        let r = resolve_with_retreats(
            fleet.clone(),
            cfg(),
            [Some(rule(0, 0)); 2],
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert!(r.ships.iter().all(|s| !s.retreated));
        // Nothing was drawn from the combat's generator for it: the
        // battle is the one fought with no rules.
        assert_eq!(r, resolve(fleet, cfg(), &mut GameRng::new(1)));
    }

    #[test]
    fn only_the_task_forces_go() {
        // Side 0: an unarmed task force and a ship in none.
        let ships = vec![
            grouped(0, 0, 100_000, 0),
            ship(0, 0, 100_000),
            grouped(1, 1, 50, 1),
        ];
        let r = resolve_with_retreats(
            ships,
            cfg(),
            [Some(rule(0, 0)); 2],
            &mut GameRng::new(3),
            &mut GameRng::new(1),
        );
        assert!(r.ships[0].retreated && !r.ships[1].retreated);
        // The battle goes on against what stayed.
        assert_eq!(r.winner, None);
        assert_eq!(r.ended_at, cfg().time_limit);
    }

    #[test]
    fn an_estimate_is_kept_until_a_new_one_is_above_nothing() {
        // One task force: a gun ship and an unarmed one. The made-up gun
        // does about 3 a second at the estimate's distance (accuracy 0.3).
        let one = damage_rate(&gun(), &Shot::at(f(ESTIMATE_DISTANCE)));
        assert_eq!(one.round(), 3);
        let mut ships = vec![
            grouped(0, 1, 50, 0),
            grouped(0, 0, 50, 0),
            grouped(1, 2, 50, 1),
        ];
        let mut w = Watch::new(&ships, [Some(rule(0, 0)); 2]);
        assert_eq!(w.started, [2, 1]);
        w.estimate(&ships);
        assert_eq!((w.damage(&ships, 0), w.damage(&ships, 1)), (one, one + one));
        // The gun ship is lost: the task force keeps its old figure.
        ships[0].defenses.destroyed = true;
        w.estimate(&ships);
        assert_eq!(w.damage(&ships, 0), one);
        assert_eq!(w.count(&ships, 0), 1);
        // Told to go, it is out of both sums.
        w.away_at[0] = Some(1);
        assert_eq!((w.damage(&ships, 0), w.count(&ships, 0)), (Fixed::ZERO, 0));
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
                regroup: 0,
                settle: None,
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
            last_star: None,
            blocked: false,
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

    #[test]
    fn ten_task_forces_and_eighteen_system_ships_fight() {
        use crate::fleet::{Design, HullKind, Rings, Ship, TaskForce};
        use moo3_core::{ShipId, TaskForceId};
        let mut s = crate::GameState::new(1, &Default::default());
        let me = EmpireId(1);
        let hull = |kind| Design {
            name: String::new(),
            kind,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        for id in [EmpireId(0), me] {
            let ai = crate::empire::Controller::Ai;
            let mut e = crate::empire::Empire::new(id, String::new(), ai, 0, None);
            e.designs = vec![hull(HullKind::Star), hull(HullKind::System)];
            s.empires.push(e);
        }
        s.fleets = Default::default();
        let mut add = |design: u16, force: Option<u32>| {
            let id = ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: me,
                design,
                star: StarId(5),
                task_force: force.map(TaskForceId),
                gone: false,
                regroup: 0,
                settle: None,
            });
        };
        // Twelve task forces of one ship, and one ship in reserve.
        for t in 0..12 {
            add(0, Some(t));
        }
        add(0, None);
        for t in 0..12 {
            s.fleets.task_forces.push(TaskForce {
                id: TaskForceId(t),
                owner: me,
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star: StarId(5),
                rings: Rings::default(),
                travel: None,
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                expedition: false,
                duty: None,
                last_star: None,
                blocked: false,
                troops: Vec::new(),
            });
        }
        let star = StarId(5);
        assert_eq!(ships_at(&s, star, me), (0..10).collect::<Vec<_>>());
        // Twenty system ships take one of the ten places, and two of them
        // have no room.
        for _ in 0..20 {
            let id = ShipId(s.fleets.ships.len() as u32);
            let ship = Ship {
                id,
                design: 1,
                task_force: None,
                ..s.fleets.ships[0].clone()
            };
            s.fleets.ships.push(ship);
        }
        let fight: Vec<usize> = (0..9).chain(13..31).collect();
        assert_eq!(ships_at(&s, star, me), fight);
        // A ship in reserve alone starts no battle.
        for ship in &mut s.fleets.ships {
            ship.gone = ship.id.0 != 12;
        }
        assert!(!in_reserve(&s, &s.fleets.ships[0]));
        assert!(in_reserve(&s, &s.fleets.ships[12]));
        assert!(find_battles(&s).iter().all(|c| c.star != star));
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
