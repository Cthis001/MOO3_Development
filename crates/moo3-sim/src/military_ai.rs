//! The military AI's war plans (plan 5.8): the border policy a computer
//! empire keeps towards every other empire (`0x6378f0`) and the warships
//! it sends to defend its systems (`0x62d5d0`). See
//! `docs/reverse-engineering/ai.md`, "Border policy" and "Defending
//! colonies".

use std::collections::{BTreeMap, BTreeSet};

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed, ShipId, StarId, TaskForceId};
use moo3_data::rules::fleet::MilitaryBuild;

use crate::command::Command;
use crate::diplomacy::{Diplomacy, Stance};
use crate::fleet::{duty, Design, HullKind, Ship, TaskForce};
use crate::state::GameState;

/// A weight that keeps an entry out of the draw.
const NEVER: i64 = -5000;

/// What the military changes about its border policy towards `other`
/// this turn (`0x6378f0`, for a computer empire): the stance to note
/// (order 31) and the new policy (order 32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PolicyChange {
    pub note_stance: Option<u8>,
    pub policy: Option<u8>,
}

/// `0x6378f0` for one other empire. Without a record the policy is "none"
/// already, so nothing changes. When the stance differs from the one the
/// military last saw, it notes the stance and starts again from the
/// stance's `DefaultBorderPolicy`. Then a draw between keeping, raising
/// and lowering the policy (`BorderPolicyModificationPref`), raising
/// only up to the default and lowering only from it, none of it under
/// enforced peace beyond a quiet front, and moved by this empire's
/// casus belli band against the other: the lower the band, the likelier
/// a rise.
pub fn border_policy(
    rules: &MilitaryBuild,
    casus_belli_bars: &[i64],
    diplomacy: &Diplomacy,
    me: EmpireId,
    other: EmpireId,
    rng: &mut GameRng,
) -> PolicyChange {
    let mut out = PolicyChange::default();
    let Some(r) = diplomacy.relation(me, other) else {
        return out;
    };
    let Some(side) = r.side(me) else {
        return out;
    };
    let stance = r.stance.code();
    let default = rules.border_policy[usize::from(stance)];
    let current = i64::from(side.border_policy);
    let mut policy = current;
    if i16::from(stance) != i16::from(side.seen_stance) {
        out.note_stance = Some(stance);
        policy = default;
    }
    let mut keep = rules.border_shift[0];
    let (mut raise, mut lower) = match policy.cmp(&default) {
        std::cmp::Ordering::Less => (rules.border_shift[1], NEVER),
        std::cmp::Ordering::Equal => (rules.border_shift[1], rules.border_shift[2]),
        std::cmp::Ordering::Greater => (NEVER, rules.border_shift[2]),
    };
    if stance == 0 {
        if policy >= 2 {
            keep = NEVER;
            raise = NEVER;
        } else if policy == 1 {
            raise = NEVER;
        }
    }
    let b = crate::foreign_ai::band(casus_belli_bars, side.casus_belli) as i64;
    match policy {
        0 => {
            raise += 8 - b;
            lower = NEVER;
        }
        1 => {
            raise += 6 - b;
            lower += b - 12;
        }
        2 => {
            raise += 2 - b;
            lower += b - 10;
        }
        3 => {
            raise = NEVER;
            lower += b - 8;
        }
        _ => {}
    }
    let list: Vec<(u8, i64)> = [(0, keep), (1, raise), (2, lower)]
        .into_iter()
        .filter(|&(_, w)| w > 0)
        .collect();
    match crate::senate_ai::draw(&list, rng) {
        Some(1) => policy += 1,
        Some(2) => policy -= 1,
        _ => {}
    }
    if policy != current {
        out.policy = u8::try_from(policy).ok();
    }
    out
}

/// Ship missions below this are warships (design `+0x48` under 7): their
/// hulls make an empire's strength.
const WARSHIP_MISSIONS: u32 = 7;
/// Task force missions 0 to 3 (long range, short range, indirect fire,
/// carrier) are the warship task forces the military sends.
const WARSHIP_TASK_FORCES: u8 = 4;
/// Most task forces formed for one threat (`DAT_009055d0`).
const MAX_FORMED: usize = 10;
/// How far past the threat a defender may arrive, in turns (`0x62ef00`).
const LATE: i64 = 4;
/// The research fields whose levels scale a foreign task force's
/// strength (`0x922210`).
const TECH_FIELDS: [&str; 3] = ["Energ", "MthCm", "Const"];

/// The hull points of a task force's ships: its strength as the military
/// weighs it (`0x49e2d0`, design `+0x80`).
pub(crate) fn strength(designs: &[Design], ships: &[Ship], tf: &TaskForce) -> Fixed {
    tf.rings
        .core
        .iter()
        .chain(&tf.rings.escorts)
        .chain(&tf.rings.pickets)
        .filter_map(|s| ships.get(s.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| designs.get(usize::from(s.design)))
        .fold(Fixed::ZERO, |a, d| a + d.combat.defenses.hull)
}

/// One plus an empire's levels in energy, mathematics and construction,
/// or 200 for the New Orions and ids past 31 (`0x631f30`).
fn tech_level(state: &GameState, rules: &crate::research::ResearchRules, id: EmpireId) -> Fixed {
    if id.0 == 0 || id.0 >= 32 {
        return Fixed::from_int(200);
    }
    let mut v = 1;
    if let Some(e) = state.empire(id) {
        for field in TECH_FIELDS {
            if let Some(i) = rules.fields.iter().position(|f| f.id == field) {
                v += e.tech.fields.get(i).map_or(0, |f| i64::from(f.level));
            }
        }
    }
    Fixed::from_int(v)
}

/// How much a foreign task force's hull points count (`0x631f30`): the
/// other empire's [`tech_level`] over this one's, halfway back towards 1
/// above 1 and never under 1.
pub fn tech_factor(mine: Fixed, other: Fixed) -> Fixed {
    let v = other.checked_div(mine).unwrap_or(Fixed::ONE);
    if v <= Fixed::ONE {
        Fixed::ONE
    } else {
        v - (v - Fixed::ONE).div_int(2)
    }
}

/// Whole turns to cover `distance` at `speed`, rounded up.
fn turns(distance: Fixed, speed: Fixed) -> i64 {
    crate::projects::ceil(distance.checked_div(speed).unwrap_or(Fixed::ZERO))
}

/// Where a task force is going and in how many turns (`0x49de00`,
/// `0x49cc80`): the last star of its route, else the star of the lane
/// it is on, else where it is.
fn destination(
    costs: &crate::travel::TravelCosts,
    galaxy: &crate::galaxy::Galaxy,
    tf: &TaskForce,
    speed: Fixed,
) -> (StarId, i64) {
    let mut left = Fixed::ZERO;
    let mut at = tf.star;
    if let Some(leg) = tf.travel {
        left += leg.total - leg.progress;
        at = leg.to;
    }
    for &s in &tf.route {
        if s == at {
            continue;
        }
        left += crate::travel::leg_cost(costs, galaxy, at, s).unwrap_or(Fixed::ZERO);
        at = s;
    }
    (at, turns(left, speed).max(0))
}

/// The turns a path of stars from `from` takes at `speed`.
fn path_turns(
    costs: &crate::travel::TravelCosts,
    galaxy: &crate::galaxy::Galaxy,
    from: StarId,
    path: &[StarId],
    speed: Fixed,
) -> i64 {
    let mut left = Fixed::ZERO;
    let mut at = from;
    for &s in path {
        left += crate::travel::leg_cost(costs, galaxy, at, s).unwrap_or(Fixed::ZERO);
        at = s;
    }
    turns(left, speed)
}

/// One of the empire's warship task forces that is free to send
/// (`0x62e3b0`'s first map).
struct Free {
    id: TaskForceId,
    star: StarId,
    moving: bool,
    dest: usize,
    eta: i64,
    strength: Fixed,
    speed: Fixed,
    size: u8,
    sent: bool,
}

/// The warships a computer empire sends to its threatened systems this
/// turn (`0x62d5d0` up to the defense, `0x62f990` mode 1). Every task
/// force of an empire it may fight that sits at a star where it has a
/// planet is a threat: its hull points scaled by [`tech_factor`]. Under
/// enforced peace only once the peace has run out. Against the threats it
/// sets its defenders on their way there and its free warship task
/// forces. It wants `ratio` times each threat: what it has free (reserve,
/// free task forces, defenders) over all the threats, from 1.5 to 3. For
/// each threatened system, its capital first, then by star, it sends free
/// task forces that are at a star, can get there within 4 turns and are
/// not more than twice what it still needs (`0x62ef00`), then forms new
/// ones from the free warships at the nearest star that has some, while
/// its reserve stays above what it keeps back (`0x62fde0`, `0x62f240`).
pub fn defend(state: &GameState, me: EmpireId, rng: &mut GameRng) -> Vec<Command> {
    let mut out = Vec::new();
    let (Some(races), Some(fleet_rules), Some(e)) = (
        state.races.as_deref(),
        state.fleet_rules.as_deref(),
        state.empire(me),
    ) else {
        return out;
    };
    let ships = &state.fleets.ships;
    let galaxy = &state.galaxy;
    let costs = &fleet_rules.travel;
    let designs = e.designs.as_slice();
    let designs_of = |id: EmpireId| state.empire(id).map_or(&[][..], |e| e.designs.as_slice());
    let has_planet = |star: usize| {
        galaxy.systems.get(star).is_some_and(|s| {
            s.as_ref()
                .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(me)))
        })
    };
    // The threats at its systems (the gather's `F` map and `+0x2c` sum).
    let mine = tech_level(state, &races.research, me);
    let mut threats: BTreeMap<usize, Fixed> = BTreeMap::new();
    for tf in &state.fleets.task_forces {
        if tf.owner == me || !tf.active() || tf.travel.is_some() {
            continue;
        }
        let fights = match state.diplomacy.relation(me, tf.owner) {
            Some(r) if r.stance == Stance::EnforcedPeace => r.peace_turns <= 0,
            _ => state.diplomacy.hostile(me, tf.owner),
        };
        let star = tf.star.0 as usize;
        if !fights || !has_planet(star) {
            continue;
        }
        let factor = tech_factor(mine, tech_level(state, &races.research, tf.owner));
        let s = strength(designs_of(tf.owner), ships, tf) * factor;
        *threats.entry(star).or_insert(Fixed::ZERO) += s;
    }
    let threat: Fixed = threats.values().fold(Fixed::ZERO, |a, &v| a + v);
    if threats.is_empty() || threat <= Fixed::ZERO {
        return out;
    }
    // Its own warship task forces: defenders bound for a threatened
    // system (`B`), and the free ones (`A`).
    let mut defenders: BTreeMap<usize, Vec<(i64, Fixed)>> = BTreeMap::new();
    let mut defending: Vec<(usize, u8)> = Vec::new();
    let mut free: Vec<Free> = Vec::new();
    let mut deployed_free = Fixed::ZERO;
    let mut deployed_defending = Fixed::ZERO;
    for tf in &state.fleets.task_forces {
        if tf.owner != me
            || !tf.active()
            || tf.mission >= WARSHIP_TASK_FORCES
            || tf.colonize.is_some()
            || !tf.troops.is_empty()
        {
            continue;
        }
        let speed = crate::travel::speed(designs, ships, tf);
        let (dest, eta) = destination(costs, galaxy, tf, speed);
        let dest = dest.0 as usize;
        let s = strength(designs, ships, tf);
        match tf.duty {
            Some(d) if d.kind == duty::DEFEND && threats.contains_key(&dest) => {
                defenders.entry(dest).or_default().push((eta, s));
                defending.push((dest, tf.size));
                deployed_defending += s;
            }
            Some(d) if d.kind != duty::DEFEND => {}
            _ => {
                deployed_free += s;
                free.push(Free {
                    id: tf.id,
                    star: tf.star,
                    moving: tf.travel.is_some(),
                    dest,
                    eta,
                    strength: s,
                    speed,
                    size: tf.size,
                    sent: false,
                });
            }
        }
    }
    free.sort_by_key(|f| (f.dest, f.eta));
    // The reserve, and what it keeps back (`0x62d5d0`).
    // Only starships: system ships never leave their system.
    let warship = |s: &Ship| {
        designs
            .get(usize::from(s.design))
            .is_some_and(|d| d.mission < WARSHIP_MISSIONS && d.kind == HullKind::Star)
    };
    let hull = |s: &Ship| {
        designs
            .get(usize::from(s.design))
            .map_or(Fixed::ZERO, |d| d.combat.defenses.hull)
    };
    let mut reserve = Fixed::ZERO;
    let mut deployed = Fixed::ZERO;
    for s in ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && warship(s))
    {
        if s.task_force.is_some() {
            deployed += hull(s);
        } else {
            reserve += hull(s);
        }
    }
    let total = reserve + deployed;
    // The war footing is not ported: peace.
    let share = races.military_build.reserve_size[0].div_int(100);
    let keep = total
        - Fixed::from_int(
            total
                .checked_div(Fixed::ONE + share)
                .unwrap_or(Fixed::ZERO)
                .trunc(),
        );
    let low = Fixed::from_ratio(3, 2).unwrap_or(Fixed::ONE);
    let high = Fixed::from_int(3);
    let ratio = (reserve + deployed_defending + deployed_free)
        .checked_div(threat)
        .unwrap_or(high)
        .clamp(low, high);
    // The threatened systems, its capital first.
    let mut order: Vec<usize> = threats.keys().copied().collect();
    if let Some(home) = e.home.map(|h| h.0 as usize) {
        if let Some(i) = order.iter().position(|&s| s == home) {
            let h = order.remove(i);
            order.insert(0, h);
        }
    }
    let links = crate::settling::links(galaxy);
    let map = crate::settling::Map {
        systems: &galaxy.systems,
        links: &links,
        fog: &state.fog,
        home: e.home,
    };
    let mut taken: BTreeSet<ShipId> = BTreeSet::new();
    for star in order {
        let target = StarId(star as u32);
        let want = threats[&star] * ratio;
        let mut have = defenders.get(&star).map_or(Fixed::ZERO, |v| {
            v.iter()
                .filter(|(eta, _)| *eta <= 0)
                .fold(Fixed::ZERO, |a, (_, s)| a + *s)
        });
        if have >= want {
            continue;
        }
        // Free task forces first (`0x62ef00`).
        for f in free.iter_mut() {
            if have >= want {
                break;
            }
            if f.sent || f.moving || f.strength.div_int(2) > want - have {
                continue;
            }
            let Some(path) = crate::settling::route(&map, me, f.star.0 as usize, star) else {
                continue;
            };
            if path_turns(costs, galaxy, f.star, &path, f.speed) > LATE {
                continue;
            }
            out.push(Command::SetDuty {
                task_force: f.id,
                kind: duty::DEFEND,
                target,
            });
            out.push(Command::AddWaypoint {
                task_force: f.id,
                star: None,
            });
            for s in path {
                out.push(Command::AddWaypoint {
                    task_force: f.id,
                    star: Some(s),
                });
            }
            have += f.strength;
            f.sent = true;
            defending.push((star, f.size));
        }
        if have >= want {
            continue;
        }
        // Then new task forces, at least a size larger than the biggest
        // already defending it (`0x62fde0`).
        let smallest = defending
            .iter()
            .filter(|(d, _)| *d == star)
            .map(|&(_, size)| size.saturating_add(1))
            .max()
            .unwrap_or(0)
            .min(5);
        let Some((source, path)) = source(state, &map, me, star, &taken) else {
            continue;
        };
        let mut pool: Vec<ShipId> = ships
            .iter()
            .filter(|s| {
                s.owner == me
                    && s.star == source
                    && !s.gone
                    && s.task_force.is_none()
                    && !taken.contains(&s.id)
                    && designs
                        .get(usize::from(s.design))
                        .is_some_and(|d| d.kind == HullKind::Star)
            })
            .map(|s| s.id)
            .collect();
        let ratios = &races.military_build.task_force_ratios;
        // Task force mission, and the ship missions whose designs let it
        // form one (`0x62f240`, design lookups by empire slot `0x3f0`).
        const MISSIONS: [(u8, &[u32]); 5] =
            [(0, &[0, 2]), (1, &[1]), (2, &[3]), (3, &[4]), (4, &[6])];
        let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
        let mut first: Option<u8> = None;
        let mut formed = 0;
        for size in (smallest..=5).rev() {
            if have >= want || formed >= MAX_FORMED || first.is_some_and(|f| size + 2 < f) {
                break;
            }
            let mut entries: Vec<(u8, i64)> = MISSIONS
                .iter()
                .filter(|(_, ms)| {
                    designs
                        .iter()
                        .any(|d| !d.deleted && d.kind == HullKind::Star && ms.contains(&d.mission))
                })
                .map(|&(m, _)| (m, ratios[usize::from(m)]))
                .collect();
            while have < want && reserve > keep && !entries.is_empty() && formed < MAX_FORMED {
                let Some(m) = crate::ground::weighted_pick(&entries, floor, rng) else {
                    break;
                };
                let mut left = pool.clone();
                let rings = crate::fleet::build(
                    &fleet_rules.task_forces,
                    designs,
                    ships,
                    &mut left,
                    m,
                    size,
                    (0, 0),
                );
                let Some(rings) = rings else {
                    entries.retain(|&(x, _)| x != m);
                    continue;
                };
                let s = rings
                    .core
                    .iter()
                    .chain(&rings.escorts)
                    .chain(&rings.pickets)
                    .filter_map(|id| ships.get(id.0 as usize))
                    .fold(Fixed::ZERO, |a, s| a + hull(s));
                if size != 0 && (s > want - have || s > reserve - keep) {
                    entries.retain(|&(x, _)| x != m);
                    continue;
                }
                out.push(Command::FormTaskForceFor {
                    star: source,
                    mission: m,
                    size,
                    kind: duty::DEFEND,
                    target,
                    route: path.clone(),
                });
                for id in pool.iter().filter(|id| !left.contains(id)) {
                    taken.insert(*id);
                }
                pool = left;
                first.get_or_insert(size);
                formed += 1;
                have += s;
                reserve -= s;
                defending.push((star, size));
            }
        }
    }
    out
}

/// Where new defenders for `target` form, and their way there (empire
/// slot `0x330`): the star nearest it, lowest id on a tie, with free
/// warships not yet used this turn and a way along known links.
fn source(
    state: &GameState,
    map: &crate::settling::Map<'_>,
    me: EmpireId,
    target: usize,
    taken: &BTreeSet<ShipId>,
) -> Option<(StarId, Vec<StarId>)> {
    let designs = state.empire(me).map_or(&[][..], |e| e.designs.as_slice());
    let hops = crate::settling::hops(map, me, &[target]);
    let mut best: Option<(u32, usize)> = None;
    for s in state.fleets.ships.iter().filter(|s| {
        s.owner == me
            && !s.gone
            && s.task_force.is_none()
            && !taken.contains(&s.id)
            && designs
                .get(usize::from(s.design))
                .is_some_and(|d| d.kind == HullKind::Star && d.mission < WARSHIP_MISSIONS)
    }) {
        let star = s.star.0 as usize;
        let Some(h) = hops.get(star).copied().flatten() else {
            continue;
        };
        if best.map_or(true, |(bh, bs)| (h, star) < (bh, bs)) {
            best = Some((h, star));
        }
    }
    let (_, star) = best?;
    let path = crate::settling::route(map, me, star, target)?;
    Some((StarId(star as u32), path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_strength_counts_more_with_better_tech() {
        let f = Fixed::from_int;
        assert_eq!(tech_factor(f(10), f(10)), Fixed::ONE);
        assert_eq!(tech_factor(f(10), f(5)), Fixed::ONE);
        // Twice the levels: 2, halfway back to 1.
        assert_eq!(tech_factor(f(5), f(10)), Fixed::from_ratio(3, 2).unwrap());
        // The New Orions count 200: (200 / 4 + 1) / 2.
        assert_eq!(tech_factor(f(4), f(200)), Fixed::from_ratio(51, 2).unwrap());
    }

    #[test]
    fn turns_round_up() {
        let f = Fixed::from_int;
        assert_eq!(turns(f(10), f(4)), 3);
        assert_eq!(turns(f(8), f(4)), 2);
        assert_eq!(turns(Fixed::ZERO, f(4)), 0);
    }
    use crate::diplomacy::{Relation, Side, Stance};
    use moo3_core::Fixed;

    fn rules() -> MilitaryBuild {
        MilitaryBuild {
            border_policy: [1, 0, 1, 2],
            border_shift: [8, 7, 3],
            ..Default::default()
        }
    }

    fn diplomacy(stance: Stance, seen: i8, policy: u8, casus_belli: i32) -> Diplomacy {
        let side = Side {
            seen_stance: seen,
            border_policy: policy,
            casus_belli,
            ..Side::default()
        };
        let mut d = Diplomacy::default();
        d.relations.push(Relation {
            empires: (EmpireId(1), EmpireId(2)),
            stance,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: [side, Side::default()],
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        });
        d
    }

    // Seventeen bands; a casus belli of 0 falls in band 8.
    const BARS: [i64; 17] = [
        -175, -150, -125, -100, -75, -50, -25, -1, 0, 25, 50, 75, 100, 125, 150, 175, 200,
    ];

    #[test]
    fn a_new_stance_starts_from_the_default() {
        let d = diplomacy(Stance::War, 2, 0, 0);
        let mut rng = GameRng::new(1);
        let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
        assert_eq!(c.note_stance, Some(3));
        // From total war: keep 8, raise 7 + 2 - 8, lower 3 + 8 - 10, so
        // mostly it stays at 2, ordered over the 0 it had.
        assert!(matches!(c.policy, Some(1..=3)), "{c:?}");
        // No record: nothing.
        let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(3), &mut rng);
        assert_eq!(c, PolicyChange::default());
    }

    #[test]
    fn enforced_peace_holds_a_quiet_or_defensive_front() {
        let mut rng = GameRng::new(2);
        for _ in 0..50 {
            // Defensive under enforced peace: keep or lower, never raise.
            let d = diplomacy(Stance::EnforcedPeace, 0, 1, 0);
            let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
            assert_eq!(c.note_stance, None);
            assert!(matches!(c.policy, None | Some(0)), "{c:?}");
        }
        // Total war under enforced peace can only come down.
        let d = diplomacy(Stance::EnforcedPeace, 0, 2, 0);
        let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
        assert_eq!(c.policy, Some(1));
    }

    #[test]
    fn a_low_casus_belli_raises_the_policy() {
        let mut rng = GameRng::new(3);
        let mut up = [0; 2];
        for (i, cb) in [-200, 200].into_iter().enumerate() {
            for _ in 0..200 {
                let d = diplomacy(Stance::Neutral, 2, 1, cb);
                let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
                if c.policy == Some(2) {
                    up[i] += 1;
                }
            }
        }
        // Band 0: raise at 13 against keep 8; band 16: raise never.
        assert!(up[0] > 100, "{up:?}");
        assert_eq!(up[1], 0);
    }
}
