//! Ground forces (plan 5.2). So far: which troops an empire builds.
//!
//! See `docs/reverse-engineering/ground-combat.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x67d100: Empire slot 252: finds a pool ground unit of a type and level for a force.
// - 0x59d4d0: tGroundForce constructor with its three bytes (type, experience, level).
// - 0x4d2100: Turn step 13: ground battle clean-up (gcbtDone).
// - 0x637770: A landing force that has troops lands them.
// - 0x462410: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x49bb90: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x55d690: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x58e620: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x594d10: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x595440: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x595450: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x595460: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x597850: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x5992a0: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x599c40: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x599c60: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59b160: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59c5e0: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59d6a0: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59dcb0: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59dcc0: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59de30: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59f160: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x59f8b0: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x665200: Ground battles: sides, plans, morale, order of fire, orders and losses.
// - 0x6ca7d0: Ground battles: sides, plans, morale, order of fire, orders and losses.

use moo3_core::{Fixed, GameRng};

use crate::projects::ceil;

use crate::modifiers::fixed_from_f64;

/// Unit types by the original's index (`0x58d7d0`).
pub mod unit {
    pub const INFANTRY: usize = 0;
    pub const MARINE: usize = 1;
    pub const MOBILE: usize = 2;
    pub const ARMOR: usize = 3;
    pub const BATTLEOID: usize = 4;
    pub const MILITIA: usize = 5;
    pub const PSYOPS: usize = 6;
    pub const COMMANDO: usize = 7;
    pub const HACKER: usize = 8;
    pub const COMMAND_CENTER: usize = 9;
    pub const MAGAZINE: usize = 10;
    pub const COUNT: usize = 11;
}

/// The technology (`Type_ID`) that lets an empire build each unit type,
/// as `0x67cbf0` asks for it. Militia need none.
pub const UNIT_TECH: [Option<&str>; unit::COUNT] = [
    Some("Infantry"),
    Some("SpcMarin"),
    Some("Mobile"),
    Some("Armor"),
    Some("Battloid"),
    None,
    Some("Psyops"),
    Some("Commando"),
    Some("Hackers"),
    Some("ComCntr"),
    Some("Magazine"),
];

/// The share of new troops of each type an AI empire builds
/// (`tEmpire` `0x67cbf0`). Of the line units it uses only the best it
/// knows: battleoids, else armor, else marines and mobile infantry (either
/// or both), else infantry. Every support unit it knows is added. Each
/// share is the type's `TroopRatios` value over the sum; all zero when
/// nothing is known.
pub fn troop_mix(
    ratios: &[f64; unit::COUNT],
    knows: impl Fn(usize) -> bool,
) -> [Fixed; unit::COUNT] {
    let mut want = [0i64; unit::COUNT];
    let mut take = |u: usize| want[u] = fixed_from_f64(ratios[u]).trunc();
    if knows(unit::BATTLEOID) {
        take(unit::BATTLEOID);
    } else if knows(unit::ARMOR) {
        take(unit::ARMOR);
    } else if knows(unit::MARINE) || knows(unit::MOBILE) {
        for u in [unit::MARINE, unit::MOBILE] {
            if knows(u) {
                take(u);
            }
        }
    } else if knows(unit::INFANTRY) {
        take(unit::INFANTRY);
    }
    for u in [
        unit::COMMAND_CENTER,
        unit::MAGAZINE,
        unit::COMMANDO,
        unit::HACKER,
        unit::PSYOPS,
    ] {
        if knows(u) {
            take(u);
        }
    }
    let total: i64 = want.iter().sum();
    let mut out = [Fixed::ZERO; unit::COUNT];
    if total == 0 {
        return out;
    }
    for (o, w) in out.iter_mut().zip(want) {
        *o = Fixed::from_int(w)
            .checked_div(Fixed::from_int(total))
            .unwrap_or(Fixed::ZERO);
    }
    out
}

/// The next unit type an AI empire builds (`0x62c3b0`), or `None` when it
/// can build none it wants.
///
/// `want` is [`troop_mix`]; `have` counts the empire's units of each type
/// (the original adds three lists, by the look of it units in reserve, in
/// service and being built); `can_build` says which types the empire can
/// raise now. Each wanted, buildable type gets a weight of
/// `ceil((wanted share - share it has) x 10 + 2)`, at least 1, and one is
/// drawn from the original's weighted list ([`weighted_pick`]).
pub fn pick_troop(
    want: &[Fixed; unit::COUNT],
    have: &[i64; unit::COUNT],
    can_build: impl Fn(usize) -> bool,
    rng: &mut GameRng,
) -> Option<usize> {
    let total: i64 = have.iter().sum();
    let mut list = Vec::new();
    for u in 0..unit::COUNT {
        if !can_build(u) || want[u] <= Fixed::ZERO {
            continue;
        }
        let share = if total == 0 {
            Fixed::ZERO
        } else {
            Fixed::from_int(have[u])
                .checked_div(Fixed::from_int(total))
                .unwrap_or(Fixed::ZERO)
        };
        let w = ceil((want[u] - share) * Fixed::from_int(10) + Fixed::from_int(2)).max(1);
        list.push((u, w));
    }
    weighted_pick(&list, Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO), rng)
}

/// The original's weighted list with its "squared" flag set
/// (`0x4201c0` mode 2 adds, `0x420760` draws), given the entries in the
/// order they were added. Each entry counts with its weight squared.
/// Entries go in at the front, so the draw walks them last to first, and
/// any whose squared weight is below `floor` x the average squared
/// weight (rounded up) is left out. One roll of `rng` in `[0, sum)`.
pub fn weighted_pick<T: Copy>(entries: &[(T, i64)], floor: Fixed, rng: &mut GameRng) -> Option<T> {
    weighted_draw(entries, floor, true, |sum| rng.range_i64(0, sum))
}

/// [`weighted_pick`] with a roll in `[0, sum)` of the caller's own.
pub fn weighted_pick_by<T: Copy>(
    entries: &[(T, i64)],
    floor: Fixed,
    roll: impl FnOnce(i64) -> i64,
) -> Option<T> {
    weighted_draw(entries, floor, true, roll)
}

/// [`weighted_pick_by`] with the original's own numbers. It keeps each square
/// whole but draws by its low 32 bits, as a signed number, so a weight above
/// 46,340 counts as whatever is left of its square, or not at all when that
/// comes out below 0 (original bug 221). With nothing left at all it takes the
/// largest weight, the last entered of equals (`0x4209c0`).
pub fn wrapped_pick_by<T: Copy>(
    entries: &[(T, i32)],
    floor: Fixed,
    roll: impl FnOnce(i64) -> i64,
) -> Option<T> {
    let square = |w: i32| if w > 0 { w.wrapping_mul(w) } else { 0 };
    // The list's sum of all from `least` up (`0x420710`).
    let sum = |least: i32| {
        let squares = entries.iter().map(|&(_, w)| square(w));
        squares
            .filter(|&s| s >= least)
            .fold(0u32, |a, s| a.wrapping_add(s as u32))
    };
    let all = sum(0);
    if all == 0 {
        let positive = entries.iter().rev().filter(|&&(_, w)| w > 0);
        let largest = positive.reduce(|best, e| if e.1 > best.1 { e } else { best });
        return largest.map(|&(t, _)| t);
    }
    let average = Fixed::from_int(i64::from(all)).div_int(entries.len() as i64);
    let least = (ceil(average * floor) as i32).max(0);
    let roll = roll(i64::from(sum(least)));
    let mut upto = 0u32;
    for &(t, w) in entries.iter().rev() {
        let s = square(w);
        if s < least || s <= 0 {
            continue;
        }
        upto = upto.wrapping_add(s as u32);
        if roll < i64::from(upto) {
            return Some(t);
        }
    }
    None
}

/// [`weighted_pick`] with the list's "squared" flag clear: each entry
/// counts with its weight as it is.
pub fn plain_pick<T: Copy>(entries: &[(T, i64)], floor: Fixed, rng: &mut GameRng) -> Option<T> {
    weighted_draw(entries, floor, false, |sum| rng.range_i64(0, sum))
}

/// The original's weighted list made by `0x420090` with 0 or 1: each
/// entry counts with its weight as it is, and only entries of at least
/// `share` of the largest weight (rounded up) take part.
pub fn top_pick<T: Copy>(entries: &[(T, i64)], share: Fixed, rng: &mut GameRng) -> Option<T> {
    let max = entries.iter().map(|&(_, w)| w).max()?;
    if max <= 0 {
        return None;
    }
    let threshold = ceil(Fixed::from_int(max) * share);
    let sum: i64 = entries
        .iter()
        .map(|&(_, w)| w)
        .filter(|&w| w >= threshold)
        .sum();
    let roll = rng.range_i64(0, sum);
    let mut acc = 0;
    for &(t, w) in entries.iter().rev() {
        if w < threshold || w <= 0 {
            continue;
        }
        acc += w;
        if roll < acc {
            return Some(t);
        }
    }
    None
}

fn weighted_draw<T: Copy>(
    entries: &[(T, i64)],
    floor: Fixed,
    squared: bool,
    roll: impl FnOnce(i64) -> i64,
) -> Option<T> {
    if entries.is_empty() {
        return None;
    }
    let sq = |w: i64| match w {
        ..=0 => 0,
        w if squared => w * w,
        w => w,
    };
    let total: i64 = entries.iter().map(|&(_, w)| sq(w)).sum();
    if total == 0 {
        // The entry with the largest weight (`0x4209c0`): none is above 0.
        return None;
    }
    let n = i64::try_from(entries.len()).unwrap_or(i64::MAX);
    let avg = Fixed::from_int(total)
        .checked_div(Fixed::from_int(n))
        .unwrap_or(Fixed::ZERO);
    // The second threshold, a share of the largest weight, is 0 here.
    let threshold = ceil(avg * floor).max(0);
    let sum: i64 = entries
        .iter()
        .map(|&(_, w)| sq(w))
        .filter(|&s| s >= threshold)
        .sum();
    let roll = roll(sum);
    let mut acc = 0;
    for &(t, w) in entries.iter().rev() {
        let s = sq(w);
        if s < threshold || s <= 0 {
            continue;
        }
        acc += s;
        if roll < acc {
            return Some(t);
        }
    }
    None
}

/// Which row of each stat table a ground unit uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct UnitRows {
    /// Experience, Recruit (0) to Elite (5) (`+0x26`).
    pub level: usize,
    /// Unit type, see [`unit`] (`+0x24`).
    pub kind: usize,
    /// The race's `GndCombt` value: its `RaceTrait` row (`+0x40`).
    pub race_trait: usize,
    /// The `SpeciesModifier` row (`+0x34`).
    pub species: usize,
}

/// The empire's best ground equipment (empire slot `0x3e4`): a row of
/// `Armor Level`, `Armor Material`, `Combat Shields` and `Weapons`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Gear {
    pub armor_level: usize,
    pub armor_material: usize,
    pub shield: usize,
    pub weapon: usize,
}

impl Gear {
    /// The better row of each table.
    pub fn best(self, other: Gear) -> Gear {
        Gear {
            armor_level: self.armor_level.max(other.armor_level),
            armor_material: self.armor_material.max(other.armor_material),
            shield: self.shield.max(other.shield),
            weapon: self.weapon.max(other.weapon),
        }
    }
}

/// Each empire's ground equipment ([`crate::research::Research::gear`]).
pub fn equipment(state: &crate::GameState) -> Vec<(moo3_core::EmpireId, Gear)> {
    let Some(races) = state.races.as_deref() else {
        return Vec::new();
    };
    let gear = |e: &crate::empire::Empire| (e.id, e.tech.gear(&races.research));
    state.empires.iter().map(gear).collect()
}

/// `empire`'s equipment in [`equipment`]'s list.
pub fn gear_of(all: &[(moo3_core::EmpireId, Gear)], empire: moo3_core::EmpireId) -> Option<Gear> {
    all.iter().find(|(e, _)| *e == empire).map(|&(_, g)| g)
}

/// Experience points at each level (`0x59f100`).
pub const LEVEL_XP: [i64; 6] = [0, 10, 30, 60, 100, 150];

/// One of a ground unit's eighteen stats before the battlefield
/// (`0x59e690`): the sum of its rows in `UnitLevels`, `UnitTypes`,
/// `RaceTrait` and `SpeciesModifier`, plus, when its empire has ground
/// equipment, its rows in `Armor Level`, `Armor Material`, `Combat
/// Shields` and `Weapons`. A row or stat out of range counts 0, as in the
/// original (`0x58d0e0`).
pub fn base_stat(
    rules: &moo3_data::rules::GroundRules,
    rows: &UnitRows,
    gear: Option<&Gear>,
    stat: usize,
) -> i64 {
    let cell = |table: &str, row: usize| {
        rules
            .table(table)
            .and_then(|t| t.rows.get(row))
            .and_then(|r| r.stats.get(stat))
            .map_or(0, |&v| fixed_from_f64(v).trunc())
    };
    let mut v = cell("UnitLevels", rows.level)
        + cell("UnitTypes", rows.kind)
        + cell("RaceTrait", rows.race_trait)
        + cell("SpeciesModifier", rows.species);
    if let Some(g) = gear {
        v += cell("Armor Level", g.armor_level)
            + cell("Armor Material", g.armor_material)
            + cell("Combat Shields", g.shield)
            + cell("Weapons", g.weapon);
    }
    v
}

/// `MiscParams` columns used when a battle opens.
mod param {
    pub const INITIATIVE: usize = 10;
    pub const ROUNDS: usize = 11;
    pub const AAC: usize = 12;
    pub const BG: usize = 13;
}

/// The surrender plans (`A_S`, `D_S`): no rounds are fought.
pub const ATTACKER_SURRENDERS: usize = 1;
pub const DEFENDER_SURRENDERS: usize = 24;

/// How a ground battle opens (`0x597620`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Opening {
    /// The attacker's and defender's shares from `BattlePlanMatrix`
    /// (`+0x88`, `+0x178`): the cell and 200 minus it.
    pub attacker_share: i64,
    pub defender_share: i64,
    /// Rounds to fight (`+0x26c`).
    pub rounds: i64,
    /// Whether the attacker acts first (`+0x268`).
    pub attacker_first: bool,
}

/// Open a ground battle (`0x597620`) with the attacker's plan (0 to 22)
/// and the defender's (23 to 45). `extra` is whether each side fights at
/// high intensity (`+0x260` / `+0x264`, [`high_intensity`]), which adds a
/// round. Rounds are both
/// plans' `Rounds` plus the flags, at least 1, or none when either side
/// surrenders. The attacker goes first when the plans' `Initiative` sums
/// above 0; at exactly 0 two rolls of `[0, 11)` on the battle's stream
/// decide (the attacker's must be the lower).
pub fn open_battle(
    rules: &moo3_data::rules::GroundRules,
    attack: usize,
    defend: usize,
    extra: [bool; 2],
    rng: &mut GameRng,
) -> Opening {
    let plans = moo3_data::rules::ground::ATTACK_PLANS;
    let share = defend
        .checked_sub(plans)
        .and_then(|d| rules.plan_matrix.get(attack).and_then(|r| r.get(d)))
        .copied()
        .unwrap_or(100)
        // A byte in the original.
        & 0xff;
    let p = |plan: usize, col: usize| rules.plan_params.get(plan).map_or(0, |r| r[col]);
    let mut rounds = p(defend, param::ROUNDS) + p(attack, param::ROUNDS);
    rounds += i64::from(extra[0]) + i64::from(extra[1]);
    rounds = rounds.max(1);
    if attack == ATTACKER_SURRENDERS || defend == DEFENDER_SURRENDERS {
        rounds = 0;
    }
    let initiative = p(defend, param::INITIATIVE) + p(attack, param::INITIATIVE);
    let attacker_first = match initiative {
        i if i > 0 => true,
        0 => {
            let a = rng.range_i64(0, 11);
            let d = rng.range_i64(0, 11);
            d < a
        }
        _ => false,
    };
    Opening {
        attacker_share: share,
        defender_share: 200 - share,
        rounds,
        attacker_first,
    }
}

/// A unit in a ground battle: its battle stats (`0x59ea80`, stats 0 to
/// 10 by [`moo3_data::rules::ground::stat`]) and how it stands. The
/// caller works the stats out; [`base_stat`] is their first part.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Fighter {
    pub stats: [i64; 11],
    /// Experience level (`+0x26`).
    pub level: usize,
    /// Hits taken (`+0x2c`).
    pub wounds: i64,
    /// Hit since it last acted (`+0x30`).
    pub shaken: bool,
    /// Running (`+0x31`).
    pub routed: bool,
    /// Out of the battle (`+0x32`).
    pub dead: bool,
    /// This round's initiative (`+0x44`).
    pub initiative: i64,
    /// Its `Strength` with the battlefield (`0x59e7d0` stat 13), summed
    /// for the strength ratio when the battle ends.
    pub strength: i64,
    /// Has `NegNBCEnv`: special attacks do not help against it.
    pub shielded: bool,
    /// Its stats when facing a shielded unit, if they differ (its side's
    /// special attacks do not count); `stats` otherwise.
    pub vs_shielded: Option<[i64; 11]>,
    /// Its place in its side's unit list (the port's bookkeeping, to
    /// write the battle back to the units).
    pub unit: usize,
}

/// A side's battle record (`+0x3c` to `+0x50`): the shots it fired, and what
/// came of those fired at it. The original counts the first on the shooter's
/// record and the rest on the target's (`0x59ee20`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Tally {
    pub fired: u32,
    pub missed: u32,
    pub stopped: u32,
    pub wounded: u32,
    pub killed: u32,
}

/// Units of this class or above do not fight (`0x596f70`).
const NON_COMBAT_CLASS: i64 = 10;

fn class_cell(rules: &moo3_data::rules::GroundRules, table: &str, level: usize) -> i64 {
    use moo3_data::rules::ground::stat;
    rules
        .table(table)
        .and_then(|t| t.rows.get(level))
        .map_or(0, |r| fixed_from_f64(r.stats[stat::CLASS]).trunc())
}

impl Fighter {
    /// A stat against a foe (`0x59ea80`'s second argument).
    fn stat(&self, stat: usize, foe_shielded: bool) -> i64 {
        match (foe_shielded, &self.vs_shielded) {
            (true, Some(v)) => v[stat],
            _ => self.stats[stat],
        }
    }

    /// A stat the unit asks of itself (it is its own foe argument).
    fn own(&self, stat: usize) -> i64 {
        self.stat(stat, self.shielded)
    }

    /// Whether it may act (`0x59ef60`). A shaken unit tests its nerve:
    /// a roll of `[0, Morale + Routs + 10)` under `Routs + 2` routs it,
    /// under `Morale + 3` steadies it, and anything else pins it.
    fn ready(&mut self, rng: &mut GameRng) -> bool {
        use moo3_data::rules::ground::stat;
        if self.dead || self.routed {
            return false;
        }
        if !self.shaken {
            return true;
        }
        let morale = self.own(stat::MORALE);
        let routs = self.own(stat::ROUTS);
        let roll = rng.range_i64(0, morale + 8 + routs + 2);
        if roll < routs + 2 {
            self.routed = true;
            return false;
        }
        if roll < morale + 3 {
            self.shaken = false;
            return true;
        }
        false
    }

    /// Rally a routed unit (`0x59f000`): a roll of `[0, Rally + odds +
    /// 4)` under `odds + 4` loses it. Returns whether it is still in the
    /// battle.
    pub fn rally(&mut self, odds: i64, tally: &mut Tally, rng: &mut GameRng) -> bool {
        use moo3_data::rules::ground::stat;
        if self.dead {
            return false;
        }
        self.shaken = false;
        if self.routed {
            let roll = rng.range_i64(0, self.own(stat::RALLY) + odds + 4);
            if roll < odds + 4 {
                tally.killed += 1;
                self.dead = true;
                return false;
            }
            self.routed = false;
        }
        true
    }
}

/// One unit firing on another (`0x59ee20`): each of its attacks rolls
/// `[0, Accuracy + Evade)` and hits under its `Accuracy`; a hit rolls
/// `[0, AttackStrength + Armor)` and wounds under its `AttackStrength`,
/// shaking the target. The target is out once its wounds reach its
/// `Hits`.
///
/// `tally` is the target's side's record. Returns how many shots it fired,
/// for the shooter's.
fn fire(shooter: &Fighter, target: &mut Fighter, tally: &mut Tally, rng: &mut GameRng) -> u32 {
    use moo3_data::rules::ground::stat;
    let accuracy = shooter.stat(stat::ACCURACY, target.shielded);
    let strength = shooter.stat(stat::ATTACK_STRENGTH, target.shielded);
    let attacks = shooter.stat(stat::ATTACKS, target.shielded);
    let evade = target.stat(stat::EVADE, shooter.shielded);
    let armor = target.stat(stat::ARMOR, shooter.shielded);
    let hits = target.stat(stat::HITS, shooter.shielded);
    let mut fired = 0;
    for _ in 0..attacks.max(0) {
        let roll = rng.range_i64(0, accuracy + evade);
        fired += 1;
        if roll >= accuracy {
            tally.missed += 1;
            continue;
        }
        let roll = rng.range_i64(0, strength + armor);
        if roll >= strength {
            tally.stopped += 1;
            continue;
        }
        target.shaken = true;
        target.wounds += 1;
        tally.wounded += 1;
        if target.wounds >= hits {
            target.dead = true;
            tally.killed += 1;
            break;
        }
    }
    fired
}

/// How many times a unit goes into its side's target pool (`0x59f1b0`):
/// its `TargetPriority`, plus the defender plan's `ASFD` for an attacker
/// whose class is 10. The original reads the class from `UnitTypes` by
/// the unit's level, so with the shipped table that never happens.
fn exposure(
    rules: &moo3_data::rules::GroundRules,
    unit: &Fighter,
    attacker: bool,
    defend_plan: usize,
) -> usize {
    use moo3_data::rules::ground::stat;
    let mut n = unit.own(stat::TARGET_PRIORITY);
    if attacker && class_cell(rules, "UnitTypes", unit.level) == NON_COMBAT_CLASS {
        n += rules.plan_params.get(defend_plan).map_or(0, |r| r[3]);
    }
    // A 16-bit count in the original.
    (n & 0xffff) as usize
}

/// One round of a ground battle (`0x597060`). Every unit rolls its
/// initiative (`Initiative` + `[0, 100)`, attackers first) and each side
/// is sorted by it, highest first. Each unit goes into its side's target
/// pool by [`exposure`]. The two sides then act in turn by initiative,
/// the defender on a tie: a ready unit fires on a target drawn from the
/// other side's pool (a dead target leaves the pool) and goes into its
/// own pool twice more. The dead leave both sides at the end.
pub fn ground_round(
    rules: &moo3_data::rules::GroundRules,
    plans: [usize; 2],
    sides: &mut [Vec<Fighter>; 2],
    tallies: &mut [Tally; 2],
    rng: &mut GameRng,
) {
    use moo3_data::rules::ground::stat;
    for side in sides.iter_mut() {
        for u in side.iter_mut() {
            u.initiative = u.own(stat::INITIATIVE) + rng.range_i64(0, 100);
        }
        side.sort_by_key(|u| std::cmp::Reverse(u.initiative));
    }
    // Pools of (side, index).
    let mut pools: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for (s, pool) in pools.iter_mut().enumerate() {
        for (i, u) in sides[s].iter().enumerate() {
            pool.extend(std::iter::repeat(i).take(exposure(rules, u, s == 0, plans[1])));
        }
    }
    let (mut a, mut d) = (0, 0);
    while a < sides[0].len() || d < sides[1].len() {
        let s = if d >= sides[1].len()
            || (a < sides[0].len() && sides[0][a].initiative > sides[1][d].initiative)
        {
            a += 1;
            0
        } else {
            d += 1;
            1
        };
        let i = if s == 0 { a - 1 } else { d - 1 };
        let o = 1 - s;
        if !sides[s][i].ready(rng) {
            continue;
        }
        if class_cell(rules, "UnitLevels", sides[s][i].level) >= NON_COMBAT_CLASS {
            continue;
        }
        if !pools[o].is_empty() {
            let pick = rng.range_i64(0, pools[o].len() as i64) as usize;
            let t = pools[o][pick];
            let shooter = sides[s][i].clone();
            let shots = fire(&shooter, &mut sides[o][t], &mut tallies[o], rng);
            tallies[s].fired += shots;
            if sides[o][t].dead {
                pools[o].retain(|&x| x != t);
            }
        }
        pools[s].push(i);
        pools[s].push(i);
    }
    for side in sides.iter_mut() {
        side.retain(|u| !u.dead);
    }
}

/// Fight a ground battle (`0x599260`): open it, then fight up to its
/// rounds while both sides have units. Returns the opening; `sides` and
/// `tallies` hold the outcome. What follows the rounds (`0x5978a0`) is
/// not ported yet.
pub fn fight_ground_battle(
    rules: &moo3_data::rules::GroundRules,
    plans: [usize; 2],
    extra: [bool; 2],
    sides: &mut [Vec<Fighter>; 2],
    tallies: &mut [Tally; 2],
    rng: &mut GameRng,
) -> Opening {
    let opening = open_battle(rules, plans[0], plans[1], extra, rng);
    let mut round = 0;
    while round < opening.rounds && !sides[0].is_empty() && !sides[1].is_empty() {
        ground_round(rules, plans, sides, tallies, rng);
        round += 1;
    }
    opening
}

/// Where a battle is fought, as the battle object holds it: the
/// battleground column (`+0x40`: 6 to 9, else none), the terrain column
/// (`+0x3c`: 10 to 12) and the gravity column (`+0x44`: 0 to 4) of
/// `gcRaceModifiers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Battlefield {
    pub battleground: usize,
    pub terrain: usize,
    pub gravity: usize,
}

/// A unit's stat on the battlefield (`0x59e7d0`): `base` ([`base_stat`])
/// plus four rows chosen by how its species rates the place (`unit`
/// gives its type and species rows). Its unit type's `RaceTable` (0 to 2) picks a `RaceModifiers` table, its species
/// row (`+0x34`) a row of it, and the battleground, terrain and gravity
/// columns give ratings 0 to 5, which are rows of the battleground's own
/// table (none when there is no battleground), `Terrain` and `Gravity`.
/// The fourth row, of `Environment`, is how well the planet suits the
/// species (the planet's rating, less 2, at least 0), one better when
/// the unit has `NegNBCEnv` (`shielded`). A unit not in a battle gets
/// another bonus instead (not ported).
pub fn field_stat(
    rules: &moo3_data::rules::GroundRules,
    base: i64,
    stat: usize,
    unit: &UnitRows,
    field: &Battlefield,
    planet_rating: i64,
    shielded: bool,
) -> i64 {
    use moo3_data::rules::ground::{BATTLEGROUNDS, FIRST_BATTLEGROUND};
    if stat >= 18 {
        return 0;
    }
    let cell = |table: &str, row: i64| {
        usize::try_from(row)
            .ok()
            .and_then(|row| rules.table(table).and_then(|t| t.rows.get(row)))
            .map_or(0, |r| fixed_from_f64(r.stats[stat]).trunc())
    };
    // A race table other than 0 to 2, or a species past the table's
    // end, rates everything 0 (Green0).
    let rating = |col: usize| {
        usize::try_from(race_table_of(rules, unit.kind))
            .ok()
            .and_then(|t| rules.race_modifiers.get(t))
            .and_then(|t| t.get(unit.species))
            .and_then(|r| r.get(col))
            .copied()
            .unwrap_or(0)
    };
    let mut v = base;
    if let Some(table) = field
        .battleground
        .checked_sub(FIRST_BATTLEGROUND)
        .and_then(|i| BATTLEGROUNDS.get(i))
    {
        v += cell(table, rating(field.battleground));
    }
    v += cell("Terrain", rating(field.terrain));
    v += cell("Gravity", rating(field.gravity));
    let mut env = (planet_rating - 2).max(0);
    if shielded && env != 0 {
        env -= 1;
    }
    v + cell("Environment", env)
}

fn race_table_of(rules: &moo3_data::rules::GroundRules, kind: usize) -> i64 {
    use moo3_data::rules::ground::stat as s;
    rules
        .table("UnitTypes")
        .and_then(|t| t.rows.get(kind))
        .map_or(0, |r| fixed_from_f64(r.stats[s::RACE_TABLE]).trunc())
}

/// What a unit's side brings to its battle stats (the side's battle
/// record, unit `+4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleSide {
    /// The side's share from the plan matrix (`+0x34`, the opening's
    /// [`Opening::attacker_share`] or `defender_share`).
    pub share: i64,
    /// Special attacks it can make: nuclear (`+0xd8`), biological
    /// (`+0xda`), chemical (`+0xd9`), the `SpecialAttacks` rows 0 to 2.
    pub special: [bool; 3],
    /// Its four support values (`+0x20` to `+0x2c`), weighting the
    /// `UnitTypes` rows of PsyOps, Commandos, Hackers and CommandCenter.
    pub support: [i64; 4],
}

/// A unit's stat in battle (`0x59ea80`), from `stat_here`, its stat with
/// the battlefield (`0x59e7d0`; [`base_stat`] before the battlefield).
///
/// The side's special attacks add their `SpecialAttacks` rows unless the
/// unit it faces is shielded (`foe_shielded`: any of its rows has
/// `NegNBCEnv`). For `Initiative`, `Accuracy` and `AttackStrength`, the
/// side's support adds `PsyOps`, `Commandos` and `Hackers` rows by its
/// first three support values, less the `CommandCenter` row by the foe's
/// fourth, never below 0. The sum is scaled by the side's share (in
/// percent) for every stat but `TargetPriority` and `Hits`, which stay
/// as they are and get no bonus. The original also looks up the plan's
/// `AttackingGrunts`, `AttackingVerticalGrunts` or `DefendingGrunts`
/// row and the plans' `MiscParams` here, but never adds them.
pub fn battle_stat(
    rules: &moo3_data::rules::GroundRules,
    stat_here: i64,
    stat: usize,
    side: &BattleSide,
    foe: &BattleSide,
    foe_shielded: bool,
) -> i64 {
    use moo3_data::rules::ground::stat as s;
    if stat == s::TARGET_PRIORITY || stat == s::HITS {
        return stat_here;
    }
    let cell = |table: &str, row: usize| {
        rules
            .table(table)
            .and_then(|t| t.rows.get(row))
            .and_then(|r| r.stats.get(stat))
            .map_or(0, |&v| fixed_from_f64(v).trunc())
    };
    let mut v = stat_here;
    if !foe_shielded {
        for (row, &on) in side.special.iter().enumerate() {
            if on {
                v += cell("SpecialAttacks", row);
            }
        }
    }
    if matches!(stat, s::INITIATIVE | s::ACCURACY | s::ATTACK_STRENGTH) {
        let support = cell("UnitTypes", unit::PSYOPS) * side.support[0]
            + cell("UnitTypes", unit::COMMANDO) * side.support[1]
            + cell("UnitTypes", unit::HACKER) * side.support[2]
            - cell("UnitTypes", unit::COMMAND_CENTER) * foe.support[3];
        v += support.max(0);
    }
    // An unsigned multiply and divide in the original.
    (v * side.share).max(0) / 100
}

/// Whether a unit has an ability (`0x59ed30`): a non-zero `stat` in its
/// `UnitLevels` or `UnitTypes` row or, with its empire's equipment, any
/// of the four equipment rows. Race and species rows do not count.
pub fn has_ability(
    rules: &moo3_data::rules::GroundRules,
    rows: &UnitRows,
    gear: Option<&Gear>,
    stat: usize,
) -> bool {
    let cell = |table: &str, row: usize| {
        rules
            .table(table)
            .and_then(|t| t.rows.get(row))
            .and_then(|r| r.stats.get(stat))
            .is_some_and(|&v| fixed_from_f64(v).trunc() != 0)
    };
    cell("UnitLevels", rows.level)
        || cell("UnitTypes", rows.kind)
        || gear.is_some_and(|g| {
            cell("Armor Level", g.armor_level)
                || cell("Armor Material", g.armor_material)
                || cell("Combat Shields", g.shield)
                || cell("Weapons", g.weapon)
        })
}

/// What a side fields (`0x594ec0`), counted from its units' types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Makeup {
    /// PsyOps, Commandos, Hackers and CommandCenters (side `+0x20` to
    /// `+0x2c`): [`BattleSide::support`].
    pub support: [i64; 4],
    /// Line weight (`+0x5c`): 7 per infantry, 9 per marine, 15 per mobile
    /// or armor unit, 25 per battleoid.
    pub weight: i64,
    /// Any unit with `VerticalEnv` (`+0x30`): the side may pick vertical
    /// plans.
    pub vertical: bool,
}

/// Count a side's units by type (`0x594ec0`), each given with what it fights
/// with. Magazines also add 50 less
/// 10 times a unit value not decoded (`+0x58`); not ported.
pub fn makeup(
    rules: &moo3_data::rules::GroundRules,
    units: &[(UnitRows, Option<&Gear>)],
) -> Makeup {
    use moo3_data::rules::ground::stat;
    let mut m = Makeup::default();
    for &(ref u, gear) in units {
        if has_ability(rules, u, gear, stat::VERTICAL_ENV) {
            m.vertical = true;
        }
        match u.kind {
            unit::INFANTRY => m.weight += 7,
            unit::MARINE => m.weight += 9,
            unit::MOBILE | unit::ARMOR => m.weight += 15,
            unit::BATTLEOID => m.weight += 25,
            unit::PSYOPS => m.support[0] += 1,
            unit::COMMANDO => m.support[1] += 1,
            unit::HACKER => m.support[2] += 1,
            unit::COMMAND_CENTER => m.support[3] += 1,
            _ => {}
        }
    }
    m
}

/// A side's default orders (`0x595080`), before any player or AI order
/// replaces them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SideOrders {
    pub plan: usize,
    /// [`BattleSide::special`]: nuclear one time in ten, never the
    /// others.
    pub special: [bool; 3],
    /// Side `+0xd0`, even odds: high intensity, for a plan that leaves it
    /// open ([`high_intensity`]).
    pub high: bool,
    /// The terrain column the side's species rates best (`+0x60`, 10 to
    /// 12, the first on a tie) and its preferred battleground (`+0x64`).
    pub terrain: usize,
    pub battleground: usize,
}

/// Draw a side's default orders (`0x595080`) on the battle's stream:
/// rolls of `[0, 10)` for nuclear (on a 1), biological and chemical (both
/// ignored) and the flag (5 or more), then a plan of `[0, 15)` from the
/// side's first ordinary plan (`A_MAS` or `D_MAS`). `race` is the side's
/// `gcRaceModifiers` row (picked by the unit type's table).
pub fn default_orders(attacker: bool, race: Option<&[i64; 22]>, rng: &mut GameRng) -> SideOrders {
    let rate = |col: usize| race.map_or(0, |r| r[col]);
    let mut terrain = 10;
    for col in 11..13 {
        if rate(col) < rate(terrain) {
            terrain = col;
        }
    }
    let nuclear = rng.range_i64(0, 10) == 1;
    rng.range_i64(0, 10);
    rng.range_i64(0, 10);
    let high = rng.range_i64(0, 10) >= 5;
    let roll = rng.range_i64(0, 15) as usize;
    let first = if attacker { 2 } else { 25 };
    SideOrders {
        plan: first + roll,
        special: [nuclear, false, false],
        high,
        terrain,
        battleground: rate(5) as usize,
    }
}

/// The plans a side falls back on when it may not use its own (`A_SD`,
/// `D_SD`).
const FALLBACK_PLANS: [usize; 2] = [19, 41];

/// The plan a side fights (`0x5992f0`, `0x5993a0`): a vertical one, for a
/// side with no unit that can make it, becomes `A_SD` or `D_SD`.
pub fn usable_plan(
    rules: &moo3_data::rules::GroundRules,
    plan: usize,
    attacker: bool,
    vertical: bool,
) -> usize {
    if !vertical && rules.plan_limits.get(plan).is_some_and(|l| l.vertical) {
        FALLBACK_PLANS[usize::from(!attacker)]
    } else {
        plan
    }
}

/// Whether a side fights at high intensity (`0x599640`, `0x5996c0`): as
/// its plan says, or as it rolled (`rolled`, [`SideOrders::high`]), or in
/// version 1.3 ordered, when the plan leaves it open.
pub fn high_intensity(rules: &moo3_data::rules::GroundRules, plan: usize, rolled: bool) -> bool {
    use moo3_data::rules::ground::Intensity;
    match rules.plan_limits.get(plan).map(|l| l.intensity) {
        Some(Intensity::High) => true,
        Some(Intensity::Either) => rolled,
        Some(Intensity::Low) | None => false,
    }
}

/// Where on the planet the battle is fought (`0x597410`): returns the
/// region and its terrain column (`+0x270`, `+0x3c`). `owners` and
/// `terrain` are each region's owner and terrain (0 to 2); `races` the
/// attacker's and defender's `RaceModifiers0` rows.
///
/// If the attacker holds no region, every region is a candidate and the
/// attacker's species judges. Otherwise, without `attacker_first`, the
/// attacker's regions that border a defender's (the regions form a ring)
/// are candidates and the attacker judges; with it, the defender's
/// regions bordering the attacker's, judged by the defender. The
/// candidate whose terrain the judge rates best (lowest; the first on a
/// tie) wins, else region 0.
pub fn pick_battlefield(
    owners: &[u8],
    terrain: &[u8],
    sides: [u8; 2],
    attacker_first: bool,
    races: [Option<&[i64; 22]>; 2],
) -> (usize, usize) {
    let n = owners.len().min(terrain.len());
    let [attacker, defender] = sides;
    let (holder, foe, judge) = if !owners[..n].contains(&attacker) {
        (None, attacker, races[0])
    } else if attacker_first {
        (Some(defender), attacker, races[1])
    } else {
        (Some(attacker), defender, races[0])
    };
    let candidate = |i: usize| match holder {
        None => true,
        Some(h) => owners[i] == h && (owners[(i + n - 1) % n] == foe || owners[(i + 1) % n] == foe),
    };
    let col = |i: usize| usize::from(terrain[i]) + 10;
    let mut best = (0, terrain.first().map_or(10, |&t| usize::from(t) + 10));
    let mut best_rating = 99;
    for i in (0..n).filter(|&i| candidate(i)) {
        let rating = judge.map_or(0, |r| r.get(col(i)).copied().unwrap_or(0));
        if rating < best_rating {
            best_rating = rating;
            best = (i, col(i));
        }
    }
    best
}

/// The battleground column (`+0x40`, end of `0x597620`): when the two
/// plans' `BG` sum is above 0 the attacker's preferred battleground
/// (`BG_Pref` of its `RaceModifiers0` row), below 0 the defender's, else
/// none (0).
pub fn battleground(
    rules: &moo3_data::rules::GroundRules,
    plans: [usize; 2],
    races: [Option<&[i64; 22]>; 2],
) -> usize {
    let p = |plan: usize| rules.plan_params.get(plan).map_or(0, |r| r[param::BG]);
    let pref = |r: Option<&[i64; 22]>| r.map_or(0, |r| r[5].max(0) as usize);
    match (p(plans[1]) + p(plans[0])).signum() {
        1 => pref(races[0]),
        -1 => pref(races[1]),
        _ => 0,
    }
}

/// The planet is the attacker's (`+0xa0` = 99).
pub const CONQUERED: i64 = 99;
/// The invasion is thrown off (-99).
pub const REPULSED: i64 = -99;

/// After the rounds (`0x5978a0`), every unit rallies (`Fighter::rally`)
/// with odds of 5, 6 when one side fights at high intensity (`extra`) and
/// 8 when both do;
/// those lost or out leave. Returns the attacker's result: regions it
/// gains (negative: loses), [`CONQUERED`] or [`REPULSED`].
///
/// With no attackers left, or the attacker surrendering, it is
/// repulsed; with no defenders, or the defender surrendering, the planet
/// falls. Otherwise the score is the `StrengthRatio` heading for the
/// attacker's strength over the defender's (in percent), plus the
/// `CasualtyRatio` heading for the attacker's wounds over the
/// defender's (each plus one, in percent), plus 1 if `attacker_first`
/// (else minus 1), plus both plans' `AAC`, plus a roll of `[0, 10)`; the
/// first `AdvanceAfterCombat` heading at or above it gives the regions,
/// else the last cell.
pub fn finish_battle(
    rules: &moo3_data::rules::GroundRules,
    plans: [usize; 2],
    opening: &Opening,
    extra: [bool; 2],
    sides: &mut [Vec<Fighter>; 2],
    tallies: &mut [Tally; 2],
    rng: &mut GameRng,
) -> i64 {
    let odds = match extra {
        [true, true] => 8,
        [true, false] | [false, true] => 6,
        [false, false] => 5,
    };
    for (side, tally) in sides.iter_mut().zip(tallies.iter_mut()) {
        side.retain_mut(|u| u.rally(odds, tally, rng));
    }
    if sides[0].is_empty() || plans[0] == ATTACKER_SURRENDERS {
        return REPULSED;
    }
    if sides[1].is_empty() || plans[1] == DEFENDER_SURRENDERS {
        return CONQUERED;
    }
    let strength = |s: &[Fighter]| s.iter().map(|u| u.strength).sum::<i64>().max(0);
    let (att, def) = (strength(&sides[0]), strength(&sides[1]));
    // The original divides unsigned and would fault on a defender with no
    // strength; count that as no limit.
    let ratio = (att * 100).checked_div(def).unwrap_or(i64::MAX);
    let mut score = heading_while(&rules.strength_ratio, |thr| ratio < thr);
    let wounds = |t: &Tally| i64::from(t.wounded);
    let casualties = (wounds(&tallies[0]) + 1) * 100 / (wounds(&tallies[1]) + 1);
    score += heading_while(&rules.casualty_ratio, |thr| casualties <= thr);
    score += if opening.attacker_first { 1 } else { -1 };
    let aac = |plan: usize| rules.plan_params.get(plan).map_or(0, |r| r[param::AAC]);
    score += aac(plans[1]) + aac(plans[0]);
    score += rng.range_i64(0, 10);
    rules
        .advance
        .iter()
        .find(|&&(head, _)| score <= head)
        .or(rules.advance.last())
        .map_or(0, |&(_, gain)| gain)
}

/// The heading of the last entry, walking from the first, whose
/// threshold still holds; the first heading if none does.
fn heading_while(table: &[(i64, i64)], holds: impl Fn(i64) -> bool) -> i64 {
    let mut v = table.first().map_or(0, |e| e.0);
    for &(head, thr) in table {
        if !holds(thr) {
            break;
        }
        v = head;
    }
    v
}

/// Hand `count` regions to `winner` (`0x59afd0`). If it would take all
/// it lacks, it takes them all; otherwise it takes them outward from the
/// battlefield region `start`, alternately after and before it.
pub fn transfer_regions(owners: &mut [u8], winner: u8, count: usize, start: usize) {
    let n = owners.len();
    if owners.iter().filter(|&&o| o != winner).count() <= count {
        owners.iter_mut().for_each(|o| *o = winner);
        return;
    }
    let mut taken = 0;
    for k in 0..n {
        for i in [(start + k) % n, (start + n - k % n) % n] {
            if owners[i] != winner {
                owners[i] = winner;
                taken += 1;
                if taken == count {
                    return;
                }
            }
        }
    }
}

/// A ground unit as the game keeps it between battles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Trooper {
    pub rows: UnitRows,
    /// Experience points (`+0x28`). They never count less than its level
    /// needs ([`LEVEL_XP`]).
    pub experience: i64,
    /// Hits taken (`+0x2c`): they stay with the unit from battle to
    /// battle and from bombardment.
    pub wounds: i64,
    /// Turns before it may join a force again (`+0x2a`): 5 when its
    /// force breaks up, one less at each of its empire's turns while it
    /// waits in the empire's pool.
    pub regroup: u8,
}

/// How a unit spent the turn, for [`Trooper::train`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duty {
    /// Waiting in its empire's pool (0).
    Pool,
    /// In a force that did not fight (1).
    Force,
    /// In a force that fought on the ground (2).
    Battle,
}

impl Trooper {
    /// A turn's end for the unit (`0x59e560`, over `0x59e4b0`): it learns
    /// by how it spent the turn, its level follows its points, and its
    /// wounds heal. In the pool a recruit gains 5 and a regular 1; in a
    /// force both gain 3; a battle teaches anyone 9.
    ///
    /// The original heals one wound instead of all for a force on a
    /// planet whose colony has a mark at `+0x200`, but nothing ever sets
    /// that mark (planet slot 312, `0x6a56a0`, has no callers).
    pub fn train(&mut self, duty: Duty) {
        let floor = LEVEL_XP.get(self.rows.level).copied().unwrap_or(0);
        let points = self.experience.max(floor)
            + match (duty, self.rows.level) {
                (Duty::Pool, 0) => 5,
                (Duty::Pool, 1) => 1,
                (Duty::Force, 0 | 1) => 3,
                (Duty::Battle, _) => 9,
                _ => 0,
            };
        self.experience = points;
        self.rows.level = LEVEL_XP.iter().rposition(|&xp| points >= xp).unwrap_or(0);
        self.wounds = 0;
    }

    /// Hits it can still take (`0x59f280`): its base `Hits` less its
    /// wounds.
    pub fn hits_left(&self, rules: &moo3_data::rules::GroundRules, gear: Option<&Gear>) -> i64 {
        use moo3_data::rules::ground::stat;
        base_stat(rules, &self.rows, gear, stat::HITS) - self.wounds
    }

    /// Take a hit (`0x59ef20`); returns whether that leaves it with none
    /// (exactly none: a unit already past its hits never falls).
    fn wound(&mut self, rules: &moo3_data::rules::GroundRules, gear: Option<&Gear>) -> bool {
        self.wounds += 1;
        self.hits_left(rules, gear) == 0
    }
}

impl moo3_core::StableHash for Trooper {
    fn stable_hash(&self, h: &mut moo3_core::StateHasher) {
        for v in [
            self.rows.level,
            self.rows.kind,
            self.rows.race_trait,
            self.rows.species,
        ] {
            h.u64(v as u64);
        }
        h.i64(self.experience);
        h.i64(self.wounds);
        h.u8(self.regroup);
    }
}

/// One empire's ground units together (`tGroundForce`): on a planet or
/// aboard a task force.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GroundForce {
    /// Its empire (`+0x1c`).
    pub empire: moo3_core::EmpireId,
    /// Its units (`+0x14`/`+0x18`).
    pub units: Vec<Trooper>,
    /// Marked by order 78 to break up before the turn's battles (`+0x45`).
    pub breaking: bool,
    /// What it was formed as (`+0x1e`, the army builder's level): a
    /// division 0, a corps 1 or an army 2. It sets what its units cost a
    /// turn ([`upkeep`]).
    pub kind: u8,
    /// The unit type it was formed around (`+0x1d`) and its experience row
    /// (`+0x1f`), which the screens show whatever its units are now. Not
    /// known of the forces the port forms itself. Only shown, so not hashed:
    /// older saves of loaded games go on working.
    pub formed: Option<[u8; 2]>,
    /// It fought on the ground this turn (`+0x44`, set by `0x59ddd0`).
    pub fought: bool,
    /// What the player called it on the ground force screen; the computer's
    /// have none here.
    pub name: String,
}

/// The ability of the leader over an empire's forces in a sector: a plain
/// leader in the sector's second job (`tSector` slot 77, `+0x68`, kind
/// `0x1d`, made at `0x6c2700`).
pub fn sector_leader(state: &crate::GameState, empire: moo3_core::EmpireId) -> i64 {
    let (Some(rules), Some(e)) = (state.races.as_deref(), state.empire(empire)) else {
        return 0;
    };
    let race = rules.race_for(e.id, e.race);
    let (Some(info), Some(job)) = (race, crate::leaders::job_kind(SECTOR_FORCES_JOB)) else {
        return 0;
    };
    let cx = crate::leaders::Context {
        job,
        species: usize::try_from(info.race.species).unwrap_or(0),
        government: usize::from(e.government),
        oppression: usize::try_from(e.oppression.clamp(0, 10)).unwrap_or(0),
    };
    i64::from(crate::leaders::plain_leader(&rules.leaders, &cx).ability)
}

/// The kind of a sector's job over its ground forces.
const SECTOR_FORCES_JOB: u8 = 0x1d;

/// A force's figure `stat` as the planet screen gives it (`0x59e1a0`): the
/// mean over its units that fight (their type's `Class` under 10), rounded
/// down. Out of battle a unit's figure is its own and the ability of the
/// `leader` over its force, whatever the figure (`0x59e7d0`). Hits are what
/// the units have left (`0x59e280`), without him.
pub fn force_stat(
    rules: &moo3_data::rules::GroundRules,
    force: &GroundForce,
    gear: Option<&Gear>,
    leader: i64,
    stat: usize,
) -> i64 {
    use moo3_data::rules::ground::stat::{CLASS, HITS};
    let class = |kind: usize| {
        let row = rules.table("UnitTypes").and_then(|t| t.rows.get(kind));
        row.map_or(0.0, |r| r.stats[CLASS])
    };
    // Compared without a sign, so a class under 0 is left out too.
    let fights = |u: &&Trooper| (0.0..10.0).contains(&class(u.rows.kind));
    let (mut sum, mut count) = (0, 0);
    for u in force.units.iter().filter(fights) {
        sum += match stat {
            HITS => u.hits_left(rules, gear),
            _ => base_stat(rules, &u.rows, gear, stat) + leader,
        };
        count += 1;
    }
    if count == 0 {
        0
    } else {
        sum / count
    }
}

/// The longest name a force may have. The original's box stops typing at 17
/// characters but starts with longer names ("57 Command Center Division").
pub const MAX_FORCE_NAME: usize = 32;

/// The ground forces an empire has now, on planets and aboard its task
/// forces (empire slot `0x3e0`, `0x676da0`).
pub fn forces_of(state: &crate::GameState, empire: moo3_core::EmpireId) -> usize {
    let planets = state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets);
    let landed = planets.flat_map(|p| &p.troops);
    let aboard = state.fleets.task_forces.iter().filter(|t| t.active());
    landed
        .chain(aboard.flat_map(|t| &t.troops))
        .filter(|f| f.empire == empire)
        .count()
}

/// A turn's end for a force (`0x59db60`, in its sector's turn, slot 44):
/// its units train ([`Trooper::train`]).
pub fn train_force(force: &mut GroundForce) {
    let duty = if std::mem::take(&mut force.fought) {
        Duty::Battle
    } else {
        Duty::Force
    };
    for unit in &mut force.units {
        unit.train(duty);
    }
}

impl moo3_core::StableHash for GroundForce {
    fn stable_hash(&self, h: &mut moo3_core::StateHasher) {
        h.value(&self.empire);
        h.value(&self.units);
        h.bool(self.breaking);
        if self.kind != 0 {
            h.u8(0x4b);
            h.u8(self.kind);
        }
        if self.fought {
            h.u8(0x4c);
        }
        if !self.name.is_empty() {
            h.u8(0x4e);
            h.str(&self.name);
        }
    }
}

/// A planet with another empire's troops on it: an entry of the galaxy's
/// ground battle list (galaxy `+0x7c`, 0x74-byte entries).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Siege {
    pub star: moo3_core::StarId,
    pub orbit: u8,
    /// Turns the entry has been on the list (`+0`, one more at each
    /// turn's end, `0x59ca70`).
    pub turns: u32,
}

impl moo3_core::StableHash for Siege {
    fn stable_hash(&self, h: &mut moo3_core::StateHasher) {
        h.value(&self.star);
        h.u8(self.orbit);
        h.u32(self.turns);
    }
}

/// A ground battle as its radio report tells it ([`crate::radio`]):
/// what the battle object holds once it is over. Kept in the turn's
/// report, not the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundRecord {
    pub star: moo3_core::StarId,
    pub orbit: u8,
    /// The attacker and the defender.
    pub empires: [moo3_core::EmpireId; 2],
    /// Their battle plans ([`moo3_data::rules::ground::PLANS`]).
    pub plans: [usize; 2],
    /// The attacker's result ([`Outcome::result`]).
    pub result: i64,
    /// What each side suffered.
    pub tallies: [Tally; 2],
    /// Each side's strength once the battle is over (`+0xc8`, `+0x1b8`).
    pub strength: [i64; 2],
    /// Everyone on the planet's ground before the battle, the owner's
    /// militia last as a force of its own.
    pub forces: Vec<GroundForce>,
    /// Who held each region then.
    pub holders: Vec<moo3_core::EmpireId>,
    /// Turns the planet has been fought over ([`Siege::turns`]).
    pub turns: u32,
    /// Each side's units and strength before the battle, and after it, as
    /// the combat scheduler's ground phase shows them (`0x59c270`'s record
    /// `+0x1c` to `+0x40`, then `+0x5c` to `+0x68`).
    pub before: [Army; 2],
    pub after: [Army; 2],
    /// Which sides had an order for the battle, and did not leave it to
    /// the computer (the record's `+0x10` and `+0x11`).
    pub ordered: [bool; 2],
    /// Whether a person fights on either side.
    pub person: bool,
    /// How well the planet suits each side's species
    /// ([`Force::planet_rating`]).
    pub rating: [i64; 2],
    /// Each side's species' `RaceModifiers0` cell for the battlefield's
    /// terrain (`0x58e5a0`).
    pub battleground: [i64; 2],
    /// The region fought over (`+0x270`, from 0), and the columns of its
    /// terrain (`+0x3c`) and of the battleground (`+0x40`) in
    /// [`moo3_data::rules::ground::RACE_COLUMNS`].
    pub region: usize,
    pub terrain: usize,
    pub field: usize,
    /// Whether the attacker acted first (`+0x268`).
    pub attacker_first: bool,
    /// Each side's special attacks in play: nuclear, biological and
    /// chemical.
    pub special: [[bool; 3]; 2],
    /// Each side's species.
    pub species: [usize; 2],
    /// The planet's value to its owner before the battle (`+0x168`),
    /// the chance in thousandths of a technology captured on conquest.
    pub value: u32,
    /// The battle's stream once the battle is over, for the report's
    /// rolls.
    pub rng: GameRng,
}

/// How many units a side has, and their strength together (`0x595460`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Army {
    pub units: usize,
    pub strength: i64,
    /// The same of each type of unit (`0x5954a0`, `0x595580`).
    pub kinds: [(usize, i64); unit::COUNT],
}

/// The battlefield a battle's sides are first weighed on, before the
/// battle picks its own (`0x596480`): plain surface, whatever the planet.
const WEIGHED_ON: (usize, usize) = (7, 10);

/// `force` as it comes to the battle, on a planet of gravity column
/// `gravity`.
fn weighed(rules: &moo3_data::rules::GroundRules, force: &Force, gravity: usize) -> Army {
    use moo3_data::rules::ground::stat;
    let (battleground, terrain) = WEIGHED_ON;
    let field = Battlefield {
        battleground,
        terrain,
        gravity,
    };
    let strength = |t: &Trooper| {
        let gear = force.gear(&t.rows);
        field_stat(
            rules,
            base_stat(rules, &t.rows, gear, stat::STRENGTH),
            stat::STRENGTH,
            &t.rows,
            &field,
            force.rating(t.rows.species),
            has_ability(rules, &t.rows, gear, stat::NEG_NBC_ENV),
        )
    };
    let mut kinds = [(0, 0); unit::COUNT];
    for t in &force.units {
        // One of no known type counts as the last.
        let kind = t.rows.kind.min(unit::COUNT - 1);
        kinds[kind].0 += 1;
        kinds[kind].1 += strength(t);
    }
    Army {
        units: force.units.len(),
        strength: kinds.iter().map(|k| k.1).sum(),
        kinds,
    }
}

/// The forces `empire` has on `planet`, weighed as the Combat Scheduler
/// weighs a side before a battle there (`0x595460`), but without the militia
/// that stands up only for the battle. Version 1.3 shows their strength on
/// MILITARY INFO (row 181 of `docs/original-bugs.md`).
pub fn army_on(
    state: &crate::GameState,
    planet: &crate::system::Planet,
    empire: moo3_core::EmpireId,
) -> Army {
    let Some(races) = state.races.as_deref() else {
        return Army::default();
    };
    let class = |h: &moo3_data::rules::habitability::SpeciesHabitability| {
        i64::from(crate::population::climate_class(
            &races.population,
            &planet.body,
            h,
        ))
    };
    let own = state.empire(empire);
    let own = own.and_then(|e| races.race_for(e.id, e.race));
    let forces = planet.troops.iter().filter(|f| f.empire == empire);
    let force = Force {
        empire: u8::try_from(empire.0).unwrap_or(NO_OWNER),
        units: forces.flat_map(|f| f.units.iter().copied()).collect(),
        gear: gear_of(&equipment(state), empire),
        militia_gear: None,
        planet_rating: own.map_or(0, |r| class(r.habitability)),
        ratings: races
            .habitability
            .iter()
            .filter_map(|h| Some((usize::try_from(h.species).ok()?, class(h))))
            .collect(),
        race: None,
        plan: None,
        special: None,
        high: None,
    };
    weighed(&races.ground, &force, usize::from(planet.body.gravity))
}

/// Ground war state kept between turns.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Ground {
    /// Planets to fight over, first listed first.
    pub sieges: Vec<Siege>,
    /// Bombardments ordered this turn, for the bombardment step.
    pub bombardments: Vec<Bombardment>,
    /// What people do at the planets they win this turn, in the order
    /// given.
    pub attacks: Vec<crate::bombardment::Ordered>,
    /// Battle plans ordered this turn (order 0x59c6c0's plan), for the
    /// ground combat step: empire, star, orbit and plan.
    pub plans: Vec<(moo3_core::EmpireId, moo3_core::StarId, u8, u8)>,
    /// Weapons authorized this turn, for the same step.
    pub weapons: Vec<WeaponsOrder>,
    /// Battle intensities ordered this turn in a game of version 1.3, for
    /// the same step: empire, star, orbit and whether high. Hashed and stored
    /// only when there are any, as a game of the original's has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intensities: Vec<(moo3_core::EmpireId, moo3_core::StarId, u8, bool)>,
    /// By the rules until network protocol 88, which gave a planet to its
    /// conqueror in the battle ([`crate::state::PastRules::conquests_in_battle`]):
    /// the planets taken in this turn's battles, until its ownership check, so
    /// that nothing between is said or rolled for the new owner. Else empty.
    pub fallen: Vec<(moo3_core::StarId, u8)>,
}

/// The highest collateral damage setting a side may order.
pub const HIGH_COLLATERAL: u8 = 2;

/// What a side may use in this turn's ground battle for a planet (order
/// `0x59c6c0`'s weapon flags and collateral setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WeaponsOrder {
    pub empire: moo3_core::EmpireId,
    pub star: moo3_core::StarId,
    pub orbit: u8,
    /// Nuclear, biological and chemical ([`BattleSide::special`]).
    pub special: [bool; 3],
    /// Low 0, average 1 or high 2 ([`battle_collateral`]).
    pub collateral: u8,
}

impl moo3_core::StableHash for Ground {
    fn stable_hash(&self, h: &mut moo3_core::StateHasher) {
        h.value(&self.sieges);
        h.value(&self.bombardments);
        h.u32(self.plans.len() as u32);
        for (e, star, orbit, plan) in &self.plans {
            h.u32(e.0);
            h.u32(star.0);
            h.u8(*orbit);
            h.u8(*plan);
        }
        if !self.attacks.is_empty() {
            h.str("orbital attacks");
            h.value(&self.attacks);
        }
        if !self.weapons.is_empty() {
            h.str("ground weapons");
            for w in &self.weapons {
                h.u32(w.empire.0);
                h.u32(w.star.0);
                h.u8(w.orbit);
                for on in w.special {
                    h.u8(u8::from(on));
                }
                h.u8(w.collateral);
            }
        }
        if !self.intensities.is_empty() {
            h.str("ground intensities");
            for (e, star, orbit, high) in &self.intensities {
                h.u32(e.0);
                h.u32(star.0);
                h.u8(*orbit);
                h.u8(u8::from(*high));
            }
        }
    }
}

/// The plans a side may order (`0x5997a0`): attacker plans 2 to 22 and
/// defender plans 25 to 45; the fail and surrender plans are left out.
pub fn plan_allowed(plan: usize, attacker: bool) -> bool {
    if attacker {
        (2..=22).contains(&plan)
    } else {
        (25..=45).contains(&plan)
    }
}

/// A bombardment ordered by an empire's task force.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bombardment {
    pub empire: moo3_core::EmpireId,
    pub task_force: moo3_core::TaskForceId,
    pub star: moo3_core::StarId,
    pub orbit: u8,
    /// 1 to 4: quarters of the full strength. [`DESTROY`] destroys the
    /// planet instead.
    pub level: u8,
}

impl moo3_core::StableHash for Bombardment {
    fn stable_hash(&self, h: &mut moo3_core::StateHasher) {
        h.u32(self.empire.0);
        h.u32(self.task_force.0);
        h.u32(self.star.0);
        h.u8(self.orbit);
        h.u8(self.level);
    }
}

/// The highest bombardment level, full strength.
pub const FULL_BOMBARDMENT: u8 = 4;
/// [`Bombardment::level`] of an order to destroy the planet (the destroy
/// flag of planet slot 316).
pub const DESTROY: u8 = 0;

/// A bombardment's strength (`0x43e2e0`, `0x637720`): the task force's
/// summed bombard power (`0x525c70`), truncated, times the level, over 4.
pub fn bombard_strength(power: Fixed, level: u8) -> u32 {
    let p = u64::try_from(power.trunc()).unwrap_or(0);
    u32::try_from(p * u64::from(level) / 4).unwrap_or(u32::MAX)
}

/// What a task force's ships still flying bombard with together
/// (`0x525c70`), without the missile racks they fired empty in the battle
/// before.
pub fn bombard_power(state: &crate::GameState, tf: &crate::fleet::TaskForce) -> Fixed {
    let rings = &tf.rings;
    let ids = rings
        .core
        .iter()
        .chain(&rings.escorts)
        .chain(&rings.pickets);
    ships_power(state, ids.copied())
}

/// What some ships bombard with together, those still flying.
fn ships_power(state: &crate::GameState, ids: impl Iterator<Item = moo3_core::ShipId>) -> Fixed {
    ids.filter_map(|id| state.fleets.ships.get(id.0 as usize))
        .filter(|s| !s.gone)
        .filter_map(|s| Some((s, state.design(s.owner, s.design)?)))
        .fold(Fixed::ZERO, |a, (s, d)| {
            let empty = state.fleets.emptied.get(&s.id).copied();
            a + d.bombard - empty.unwrap_or(Fixed::ZERO)
        })
}

/// What the system ships of `side` that were in the turn's battles at `star`
/// bombard with. Each empire's are an ordinary task force in a battle
/// (`0x525970`, kind 1), so the original's sum (`0x525c70`) has them.
pub fn system_ships_power(
    state: &crate::GameState,
    side: &[moo3_core::EmpireId],
    star: moo3_core::StarId,
) -> Fixed {
    let there = |id: &moo3_core::ShipId| {
        let ship = state.fleets.ships.get(id.0 as usize);
        ship.is_some_and(|s| s.star == star && side.contains(&s.owner))
    };
    ships_power(state, state.fleets.defended.iter().copied().filter(there))
}

/// The turn's bombardment step: each ordered bombardment whose task force
/// is still at the planet hits it (planet slot 317, `0x6a5970`): the
/// strength split evenly over the regions hits each region's buildings
/// and areas ([`crate::planet_buildings::collateral`], aimed at class 0)
/// and then its people (see [`bombard_population`]), then the full
/// strength wears the troops down ([`bombard_troops`]). A planet's own
/// empire cannot bombard it.
///
/// The New Orions' strike ([`crate::military_ai::smackdown_arrival`]) is an
/// order for each of its task forces, but hits the planet once, with the
/// power of them all (`0x637080`), and is told once.
pub fn bombard_planets(state: &mut crate::GameState) {
    let orders = std::mem::take(&mut state.ground.bombardments);
    let strikes = !state.past.strikes_apart;
    let together = |a: &Bombardment, b: &Bombardment| {
        let what = |o: &Bombardment| (o.empire, o.star, o.orbit, o.level);
        let strike = strikes && a.empire == crate::empire::NEW_ORIONS && a.level != DESTROY;
        strike && what(a) == what(b)
    };
    for (n, orders) in orders.chunk_by(together).enumerate() {
        let (order, mut power) = (&orders[0], None);
        let destroy = order.level == DESTROY;
        for o in orders {
            let index = o.task_force.0 as usize;
            let Some(tf) = state.fleets.task_forces.get(index) else {
                continue;
            };
            if tf.owner != o.empire || !tf.active() || tf.travel.is_some() || tf.star != o.star {
                continue;
            }
            // The ships that could may have been lost in battle since.
            if destroy && !crate::destroy::carries_destroyer(state, tf) {
                continue;
            }
            power = Some(power.unwrap_or(Fixed::ZERO) + bombard_power(state, tf));
        }
        let Some(power) = power else {
            continue;
        };
        let strength = bombard_strength(power, order.level);
        let mut rng = state.rng(crate::state::streams::BOMBARD, n as u64);
        let at = (order.star, order.orbit);
        hit_planet(state, order.empire, at, strength, destroy, true, &mut rng);
    }
}

/// One bombardment of the planet at `at` by `by` (planet slot 317,
/// `0x6a5970`), or with `destroy` its destruction. `told` is the call's
/// report flag. Nothing happens at `by`'s own planet.
pub fn hit_planet(
    state: &mut crate::GameState,
    by: moo3_core::EmpireId,
    (star, orbit): (moo3_core::StarId, u8),
    strength: u32,
    destroy: bool,
    told: bool,
    rng: &mut GameRng,
) {
    let Some(races) = state.races.clone() else {
        return;
    };
    let gear = equipment(state);
    let ruins = state.leaves();
    let owners: Vec<(moo3_core::EmpireId, u8, Vec<crate::modifiers::Entry>)> = state
        .empires
        .iter()
        .map(|e| (e.id, e.race, e.effects()))
        .collect();
    let Some(planet) = state
        .galaxy
        .systems
        .get_mut(star.0 as usize)
        .and_then(Option::as_mut)
        .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == orbit))
    else {
        return;
    };
    if planet.owner == Some(by) {
        return;
    }
    // Both empires are told, whatever the strength: the planet's
    // owner `TheyBombarded`, the bombarding empire `WeBombarded`, each
    // with the other empire and the planet.
    if let Some(owner) = planet.owner.filter(|_| told) {
        use crate::reports::{kind, Report, Value};
        let at = Value::Planet { star, orbit };
        let kinds = if destroy {
            [kind::THEY_DESTROYED, kind::WE_DESTROYED]
        } else {
            [kind::THEY_BOMBARDED, kind::WE_BOMBARDED]
        };
        for (to, other, k) in [(owner, by, kinds[0]), (by, owner, kinds[1])] {
            state.reports.push(
                Report::new(to, k)
                    .value1(Value::Empire(other))
                    .value2(at.clone()),
            );
        }
    }
    if destroy {
        state.destroy_planet(star, orbit, by, rng);
        return;
    }
    if strength == 0 {
        return;
    }
    let regions = planet.body.regions.len();
    let share = if regions == 0 {
        0
    } else {
        strength / regions as u32
    };
    if share > 0 {
        // What falls here still counts until the planet's next turn.
        let owner = planet
            .owner
            .and_then(|o| owners.iter().find(|(id, _, _)| *id == o))
            .and_then(|(id, race, fx)| Some((races.race_for(*id, *race)?, fx.as_slice())));
        let rooms = crate::migration::rooms(&races, planet, owner.as_ref().map(|(i, fx)| (i, *fx)));
        for (i, &max) in rooms.iter().enumerate() {
            // A bombardment aims at military targets (class 0).
            let fallen = crate::planet_buildings::collateral(
                &races.research,
                planet,
                i,
                0,
                share,
                ruins,
                rng,
            );
            let owner = planet.owner;
            let region = &mut planet.body.regions[i];
            let people = region.population;
            region.population = bombard_population(people, max, share);
            // A war loss for the region's empire (`0x6c0620` → `0x5becb0`):
            // what fell and the dead.
            if let Some(victim) = region.holder.or(owner) {
                let dead = people - region.population;
                state.diplomacy.record_loss(victim, by, |l| {
                    let fallen = i32::try_from(fallen).unwrap_or(i32::MAX);
                    l.hulls = l.hulls.saturating_add(fallen);
                    l.population += dead;
                });
            }
        }
    }
    let mut forces: Vec<(Vec<Trooper>, Option<Gear>)> = planet
        .troops
        .iter_mut()
        .map(|f| (std::mem::take(&mut f.units), gear_of(&gear, f.empire)))
        .collect();
    bombard_troops(&races.ground, &mut forces, regions, strength, rng);
    for (f, (units, _)) in planet.troops.iter_mut().zip(forces) {
        f.units = units;
    }
    planet.troops.retain(|f| !f.units.is_empty());
}

/// Put a force on the planet at `orbit` of `star` (`0x59dcd0`): it joins
/// the planet's forces, and a force not of the planet's owner puts the
/// planet on the ground battle list unless it is there already
/// (`0x59c140`).
pub fn place_force(
    planet: &mut crate::system::Planet,
    star: moo3_core::StarId,
    force: GroundForce,
    ground: &mut Ground,
) {
    if planet.owner != Some(force.empire)
        && !ground
            .sieges
            .iter()
            .any(|s| s.star == star && s.orbit == planet.orbit)
    {
        ground.sieges.push(Siege {
            star,
            orbit: planet.orbit,
            turns: 0,
        });
    }
    planet.troops.push(force);
}

/// Units in a formation of experience row `quality` and `level`
/// (division 0, corps 1, army 2): `GCArmySize` (`0x58f820`), 0 out of
/// range.
pub fn formation_size(rules: &moo3_data::rules::GroundRules, quality: usize, level: usize) -> i64 {
    rules.formations.get(quality).map_or(0, |f| match level {
        0 => f.division,
        1 => f.corps,
        2 => f.army,
        _ => 0,
    })
}

/// What a unit is priced at when its type has no technology
/// (`0x59f7c0`).
pub const UNIT_PRICE: i64 = 10;

/// What a unit of each type is priced at, for its upkeep and its scrap
/// value (`0x59f7c0`, `0x59f6d0`): the first `Cost` of the `PlanSecu`
/// technology whose `InfoGrnd` value is the type's number (the table
/// `0x58f560` keeps at `0x9c2488`), [`UNIT_PRICE`] without one. Militia
/// have such a technology too, though nothing builds them.
pub fn unit_prices(tree: &moo3_data::rules::tech::TechTree) -> [Fixed; unit::COUNT] {
    use moo3_data::modifier::Value;
    let number = |a: &moo3_data::rules::tech::TechApplication, tag: &str| {
        a.values
            .iter()
            .find(|m| m.tag.trim() == tag)
            .and_then(|m| match m.value {
                Value::Number(v) => Some(fixed_from_f64(v)),
                _ => None,
            })
    };
    let mut out = [Fixed::from_int(UNIT_PRICE); unit::COUNT];
    let mut seen = [false; unit::COUNT];
    for a in &tree.applications {
        if a.class.trim() != "PlanSecu" {
            continue;
        }
        let Some(v) = number(a, "InfoGrnd") else {
            continue;
        };
        let Ok(k) = usize::try_from(v.trunc()) else {
            continue;
        };
        if k >= unit::COUNT || seen[k] {
            continue;
        }
        seen[k] = true;
        // `0x6f4a50`: the value must be the type's number exactly.
        if v != Fixed::from_int(k as i64) {
            continue;
        }
        if let Some(cost) = number(a, "Cost") {
            out[k] = cost;
        }
    }
    out
}

/// The row of the maintenance rates a formation's units pay
/// (`0x563ca0`): divisions, corps and armies in service, and armies in
/// reserve for any other kind.
pub(crate) fn upkeep_row(kind: u8) -> usize {
    use moo3_data::rules::fleet::upkeep;
    match kind {
        0 => upkeep::DIVISIONS_IN_SERVICE,
        1 => upkeep::CORPS_IN_SERVICE,
        2 => upkeep::ARMIES_IN_SERVICE,
        _ => upkeep::ARMIES_IN_RESERVE,
    }
}

/// What one unit costs a turn at a rate (`0x59f7c0`): its type's price
/// times the rate.
pub fn unit_upkeep(prices: &[Fixed; unit::COUNT], unit: &Trooper, rate: Fixed) -> Fixed {
    let price = prices
        .get(unit.rows.kind)
        .copied()
        .unwrap_or(Fixed::from_int(UNIT_PRICE));
    price * rate
}

/// What an empire's ground units cost a turn (empire slot 335,
/// `0x678980`, kept at `+0x2c0` by slot 44): each unit in its pool at the
/// rate for armies in reserve, and each unit of its formations
/// (`0x59dc10`) at the rate for the formation's kind, summed in fixed
/// point and truncated.
pub fn upkeep<'a>(
    rates: &[Fixed; 10],
    prices: &[Fixed; unit::COUNT],
    pool: &[Option<Trooper>],
    forces: impl Iterator<Item = &'a GroundForce>,
) -> i64 {
    use moo3_data::rules::fleet::upkeep;
    let mut sum = Fixed::ZERO;
    for u in pool.iter().flatten() {
        sum += unit_upkeep(prices, u, rates[upkeep::ARMIES_IN_RESERVE]);
    }
    for f in forces {
        let rate = rates[upkeep_row(f.kind)];
        for u in &f.units {
            sum += unit_upkeep(prices, u, rate);
        }
    }
    sum.trunc()
}

/// Unit types a formation can be built around: infantry to battleoids.
pub const FORMATION_TYPES: usize = 5;

/// An army a computer empire puts together from its troop pool for a
/// formation `level` (the army builder `0x590ab0`, `0x592dc0` in mode 2,
/// `0x592840` and `0x5911b0`): the indexes of its units in `pool`. Units
/// still regrouping and those in `skip` are left out. `None` when no
/// formation of that level can be made. See [`build_army_in`].
pub fn build_army(
    rules: &moo3_data::rules::GroundRules,
    pool: &[Option<Trooper>],
    skip: &[u32],
    level: usize,
) -> Option<Vec<u32>> {
    build_army_in(rules, pool, skip, level, 2)
}

/// The army builder in one of its modes (`0x592dc0`), which set the
/// order the unit types are tried in and the first experience row:
/// mode 0 infantry up to battleoids from row 1, mode 2 battleoids down to
/// infantry from row 1, any other mode mobile infantry, marines, armor,
/// battleoids, infantry from row 2.
///
/// For each unit type in that order, at each experience row from the
/// first down to row 0, a formation can be built when the
/// units of the type at that row or above are at least half its size
/// (rounded up). The first that can is filled: half its size from the
/// type's least experienced units at the row or above, then the rest of
/// the type, experienced before recruits, up to its size; then other
/// combat units (by experience, then type) at the row or above, up to a
/// third of its size; then support units (class 10 and up), a type at a
/// time, up to the square of the level plus one. It must hold at least
/// half its size at the row or above, at most its size in combat units,
/// at most a third of it in combat units of other types, and at most the
/// square of the level plus one in support units.
pub fn build_army_in(
    rules: &moo3_data::rules::GroundRules,
    pool: &[Option<Trooper>],
    skip: &[u32],
    level: usize,
    mode: u8,
) -> Option<Vec<u32>> {
    let reach = formation_reach(rules, pool, skip);
    let (order, first): ([usize; FORMATION_TYPES], usize) = match mode {
        0 => ([0, 1, 2, 3, 4], 1),
        2 => ([4, 3, 2, 1, 0], 1),
        _ => ([2, 3, 1, 4, 0], 2),
    };
    let formation = (0..=first)
        .rev()
        .flat_map(|quality| {
            order.map(|kind| Formation {
                kind,
                level,
                quality,
            })
        })
        .find(|f| usize::from(reach[f.kind][f.quality]) > level)?;
    let army = fill_formation(rules, pool, skip, formation);
    // What is filled has enough of its own type, so either way will do.
    let ok = formation_rules(rules, pool, &army, formation, false);
    ok.iter().all(|r| r.kept).then_some(army)
}

/// A ground force to build: what the army builder is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Formation {
    /// The unit type at its core, infantry (0) to battleoids (4)
    /// (`+0xb0`).
    pub kind: usize,
    /// A division (0), a corps (1) or an army (2) (`+0xb1`).
    pub level: usize,
    /// The experience row half of it must reach (`+0xb2`).
    pub quality: usize,
}

/// A unit the army builder may use.
#[derive(Clone, Copy)]
struct PoolUnit {
    index: u32,
    kind: usize,
    level: usize,
    support: bool,
}

fn free_units(
    rules: &moo3_data::rules::GroundRules,
    pool: &[Option<Trooper>],
    skip: &[u32],
) -> Vec<PoolUnit> {
    let class = |kind: usize| class_cell(rules, "UnitTypes", kind);
    pool.iter()
        .enumerate()
        .filter_map(|(i, u)| {
            let u = u.as_ref()?;
            let index = i as u32;
            (u.regroup == 0 && !skip.contains(&index)).then(|| PoolUnit {
                index,
                kind: u.rows.kind,
                level: u.rows.level,
                support: class(u.rows.kind) >= NON_COMBAT_CLASS,
            })
        })
        .collect()
}

/// How big a formation each unit type can make at each experience row
/// (`0x5924b0`): 0 for none, else the biggest level plus one whose size,
/// halved and rounded up, the units of that type at the row or above
/// reach. Units still regrouping and those in `skip` do not count.
pub fn formation_reach(
    rules: &moo3_data::rules::GroundRules,
    pool: &[Option<Trooper>],
    skip: &[u32],
) -> [[u8; 6]; FORMATION_TYPES] {
    let rows = rules.levels().len().min(6);
    let mut at_or_above = [[0i64; 6]; FORMATION_TYPES];
    for u in free_units(rules, pool, skip) {
        if u.kind < FORMATION_TYPES && u.level < rows {
            at_or_above[u.kind][u.level] += 1;
        }
    }
    let mut reach = [[0; 6]; FORMATION_TYPES];
    for (counts, reach) in at_or_above.iter_mut().zip(&mut reach) {
        for q in (0..rows).rev() {
            if q + 1 < rows {
                counts[q] += counts[q + 1];
            }
            for l in 0..3u8 {
                let size = formation_size(rules, q, usize::from(l));
                if size - size / 2 <= counts[q] {
                    reach[q] = l + 1;
                }
            }
        }
    }
    reach
}

/// Fill a formation from the pool (`0x592840`, AUTO-BUILD on the army
/// screen), as [`build_army_in`] tells. Empty when it cannot be built.
pub fn fill_formation(
    rules: &moo3_data::rules::GroundRules,
    pool: &[Option<Trooper>],
    skip: &[u32],
    formation: Formation,
) -> Vec<u32> {
    let Formation {
        kind,
        level,
        quality,
    } = formation;
    let reach = formation_reach(rules, pool, skip);
    let reach = reach.get(kind).and_then(|r| r.get(quality));
    if !reach.is_some_and(|&r| usize::from(r) > level) {
        return Vec::new();
    }
    let free = free_units(rules, pool, skip);
    let size = formation_size(rules, quality, level);
    let mut left = free.clone();
    let mut army: Vec<PoolUnit> = Vec::new();
    let take = |u: PoolUnit, left: &mut Vec<PoolUnit>, army: &mut Vec<PoolUnit>| {
        left.retain(|x| x.index != u.index);
        army.push(u);
    };
    let others: Vec<PoolUnit> = {
        let mut v: Vec<PoolUnit> = free
            .iter()
            .filter(|u| u.kind != kind && !u.support)
            .copied()
            .collect();
        v.sort_by_key(|u| (u.level, u.kind));
        v
    };
    let mut supports: Vec<PoolUnit> = free
        .iter()
        .filter(|u| u.kind != kind && u.support)
        .copied()
        .collect();
    let mut support_kinds: Vec<usize> = Vec::new();
    for u in &supports {
        if !support_kinds.contains(&u.kind) {
            support_kinds.push(u.kind);
        }
    }
    let of_kind = |left: &[PoolUnit]| {
        let mut v: Vec<PoolUnit> = left.iter().filter(|u| u.kind == kind).copied().collect();
        v.sort_by_key(|u| u.level);
        v
    };
    let half = size - size / 2;
    let mut n = 0;
    for u in of_kind(&left) {
        if n >= half {
            break;
        }
        if u.level >= quality {
            take(u, &mut left, &mut army);
            n += 1;
        }
    }
    let rest = of_kind(&left);
    if army.len() as i64 != size {
        for veteran in [true, false] {
            for &u in &rest {
                if army.len() as i64 >= size {
                    break;
                }
                if (u.level != 0) == veteran {
                    take(u, &mut left, &mut army);
                }
            }
        }
        let mut budget = size / 3;
        for &u in &others {
            if budget <= 0 || army.len() as i64 >= size {
                break;
            }
            if u.level >= quality {
                take(u, &mut left, &mut army);
                budget -= 1;
            }
        }
        let cap = ((level + 1) * (level + 1)) as i64;
        let mut added = 0;
        let mut k = 0;
        while added < cap && !supports.is_empty() {
            if let Some(pos) = supports.iter().position(|u| u.kind == support_kinds[k]) {
                let u = supports.remove(pos);
                take(u, &mut left, &mut army);
                added += 1;
            }
            k = (k + 1) % support_kinds.len();
        }
    }
    army.iter().map(|u| u.index).collect()
}

/// One of the army screen's rules: its number, and whether the force
/// keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormationRule {
    pub size: i64,
    pub kept: bool,
}

/// Check the units of a formation (`0x5911b0`), by their places in the
/// pool. In the original's order: how many must be at its quality or
/// better (`ARMMINQT`); the most combat units (`ARMMAXSZ`); the most
/// of those of another type (`ARMMAXOT`); and the most support units
/// (`ARMMAXSP`).
///
/// The words of the first say the formation's own type, and with `own_type`
/// only those count, as in version 1.3. The original counts units of any type
/// (original bug 69).
pub fn formation_rules(
    rules: &moo3_data::rules::GroundRules,
    pool: &[Option<Trooper>],
    units: &[u32],
    formation: Formation,
    own_type: bool,
) -> [FormationRule; 4] {
    let size = formation_size(rules, formation.quality, formation.level);
    let side = formation.level as i64 + 1;
    let [mut good, mut combat, mut other, mut support] = [0i64; 4];
    for u in units.iter().filter_map(|&u| pool.get(u as usize)?.as_ref()) {
        let counts = !own_type || u.rows.kind == formation.kind;
        good += i64::from(counts && u.rows.level >= formation.quality);
        if class_cell(rules, "UnitTypes", u.rows.kind) >= NON_COMBAT_CLASS {
            support += 1;
        } else {
            combat += 1;
            other += i64::from(u.rows.kind != formation.kind);
        }
    }
    let least = size - size / 2;
    let most = |size, n| FormationRule {
        size,
        kept: n <= size,
    };
    [
        FormationRule {
            size: least,
            kept: good >= least,
        },
        most(size, combat),
        most(size / 3, other),
        most(side * side, support),
    ]
}

/// Turns a unit waits after its force breaks up (`0x59f8d0`).
pub const REGROUP_TURNS: u8 = 5;

/// Put a unit in its empire's pool (empire slot 231, `0x676880`): in the
/// first empty slot, else at the end.
pub fn return_to_pool(pool: &mut Vec<Option<Trooper>>, unit: Trooper) {
    match pool.iter_mut().find(|s| s.is_none()) {
        Some(slot) => *slot = Some(unit),
        None => pool.push(Some(unit)),
    }
}

/// Break a force up (`0x59d920`): its units go back to the empire's pool,
/// each to wait [`REGROUP_TURNS`] before it may join another force. Its
/// empire is told, when it had any.
pub fn disband_force(
    pool: &mut Vec<Option<Trooper>>,
    force: GroundForce,
    reports: &mut Vec<crate::reports::Report>,
) {
    use crate::reports::{kind, Report, Value};
    if !force.units.is_empty() {
        let mut r = Report::new(force.empire, kind::GROUND_FORCE_DISBAND)
            .value1(Value::Number(i64::from(REGROUP_TURNS)))
            .value2(Value::Text(force.name));
        r.value3 = Some(Value::Number(force.units.len() as i64));
        reports.push(r);
    }
    for mut unit in force.units {
        unit.regroup = REGROUP_TURNS;
        return_to_pool(pool, unit);
    }
}

/// Take units out of an empire's pool for a new force (order 50, empire
/// slot 233, `0x676820`): each index must name a unit that is not still
/// regrouping, and none twice. Takes nothing on an error.
pub fn take_from_pool(pool: &mut [Option<Trooper>], units: &[u32]) -> Result<Vec<Trooper>, String> {
    for (i, &u) in units.iter().enumerate() {
        match pool.get(u as usize) {
            Some(Some(t)) if t.regroup == 0 => {}
            Some(Some(_)) => return Err(format!("unit {u} is still regrouping")),
            _ => return Err(format!("no unit {u} in the pool")),
        }
        if units[..i].contains(&u) {
            return Err(format!("unit {u} named twice"));
        }
    }
    Ok(units
        .iter()
        .filter_map(|&u| pool[u as usize].take())
        .collect())
}

/// Break up the forces on a planet (`troops`) marked by order 78 (the
/// sector's turn, slot 45 `0x6c34a0`, then `0x59d920`): their units go
/// back to their empires' pools (`pools`, by empire id) to regroup. The
/// other forces keep their order.
pub fn break_up_marked(
    troops: &mut Vec<GroundForce>,
    pools: &mut [(moo3_core::EmpireId, &mut Vec<Option<Trooper>>)],
    reports: &mut Vec<crate::reports::Report>,
) {
    if !troops.iter().any(|f| f.breaking) {
        return;
    }
    for force in std::mem::take(troops) {
        if !force.breaking {
            troops.push(force);
            continue;
        }
        match pools.iter_mut().find(|(id, _)| *id == force.empire) {
            Some((_, pool)) => disband_force(pool, force, reports),
            None => troops.push(GroundForce {
                breaking: false,
                ..force
            }),
        }
    }
}

/// The start of an empire's turn for its pool (empire slot 44,
/// `0x6736f0`, by `0x59f8b0`): every unit waiting to regroup is a turn
/// closer. The end of it takes another off, so a wait of 5 is over in three
/// turns (original bug 146); in version 1.3 each turn takes one.
pub fn regroup_pool(pool: &mut [Option<Trooper>]) {
    for unit in pool.iter_mut().flatten() {
        unit.regroup = unit.regroup.saturating_sub(1);
    }
}

/// The end of an empire's turn for its pool (`0x6736f0`, by `0x59e560`),
/// after its planets' turns: its units train ([`Trooper::train`]), those
/// recruited this turn too.
pub fn train_pool(pool: &mut [Option<Trooper>]) {
    for unit in pool.iter_mut().flatten() {
        unit.train(Duty::Pool);
    }
}

/// Region unrest state 5: subjugated (see [`crate::system::Region`]).
const SUBJUGATED: u8 = 5;
/// Region unrest state 2, which a region retaken by the planet's owner
/// gets, and a subjugated one once its planet is the invader's
/// (`0x6bca90`).
pub(crate) const RETAKEN: u8 = 2;
/// No owner, in a region owner byte.
const NO_OWNER: u8 = 0xff;

/// The ground combat step of the turn (`0x59c270` to `0x59ca70`): every
/// planet on the ground battle list, first listed first, has one battle
/// between its owner and the last other empire with forces there.
///
/// The owner's forces and the planet's militia ([`militia`]) defend; the
/// other empire's forces attack. Units knocked out or dropped at the
/// rally leave their forces, survivors keep their wounds, and the forces
/// of a side that loses outright break up, their survivors going back to
/// the empire's pool ([`disband_force`]; `0x595400`, `0x5952b0`). Regions change hands as the battle says, each taking
/// the unrest state the original's `0x6bca90` gives it: a region of the
/// planet's owner taken by another empire is subjugated, one the owner
/// takes back goes to unrest 2. A planet with every region taken is still
/// its owner's: the turn's ownership check gives it to the attacker
/// ([`crate::GameState::revolts`]). The battlefield
/// region then takes each side's collateral damage ([`battle_collateral`], then
/// [`crate::planet_buildings::collateral`] and [`bombard_population`]).
/// A planet with no colony or no foreign force left leaves the list; the
/// others stay, one turn older.
///
/// Each battle of each turn has a random stream of its own, as in the original.
pub fn fight_ground_battles(state: &mut crate::GameState) -> Vec<GroundRecord> {
    let Some(races) = state.races.clone() else {
        return Vec::new();
    };
    let mut told = Vec::new();
    let mut records = Vec::new();
    let rules = &races.ground;
    let seats_go = !state.past.before_lost_seats;
    let ruins = state.leaves();
    let empties = !state.past.before_lost_orbitals;
    let at_once = state.past.conquests_in_battle;
    let waits = !state.past.fallen_settle_at_once;
    let by_target = state.past.older_landings;
    let own_arms = state.past.militia_bear_own_arms || state.landings_are_fair();
    let picks = state.ground_picks_count();
    let mut fallen = Vec::new();
    let sieges = std::mem::take(&mut state.ground.sieges);
    let plans = std::mem::take(&mut state.ground.plans);
    let weapons = std::mem::take(&mut state.ground.weapons);
    let intensities = std::mem::take(&mut state.ground.intensities);
    let mut kept = Vec::with_capacity(sieges.len());
    let mut lost_planets = Vec::new();
    let mut lost_units = Vec::new();
    let mut used = Vec::new();
    let mut capitals = Vec::new();
    let mut smackdowns = Vec::new();
    let gear = equipment(state);
    let mut pools: Vec<(moo3_core::EmpireId, Vec<Option<Trooper>>)> = state
        .empires
        .iter_mut()
        .map(|e| (e.id, std::mem::take(&mut e.troop_pool)))
        .collect();
    let people: Vec<moo3_core::EmpireId> = state
        .empires
        .iter()
        .filter(|e| e.controller == crate::Controller::Human)
        .map(|e| e.id)
        .collect();
    for (n, mut siege) in sieges.into_iter().enumerate() {
        let mut rng = state.rng(crate::state::streams::GROUND, n as u64);
        let empires: Vec<(moo3_core::EmpireId, u8)> =
            state.empires.iter().map(|e| (e.id, e.race)).collect();
        let effects: Vec<(moo3_core::EmpireId, Vec<crate::modifiers::Entry>)> =
            state.empires.iter().map(|e| (e.id, e.effects())).collect();
        // The planet's value to its owner (`+0x168`), which a conquest
        // records as a war loss.
        let value = state
            .galaxy
            .systems
            .get(siege.star.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == siege.orbit))
            .map_or(0, |p| {
                crate::planet_value::planet_value(state, siege.star.0 as usize, p).total()
            });
        // Whether the planet is its owner's capital and, with it, all but
        // one of its planets (`0x675ec0` counts them before the loss).
        let last_capital = state
            .galaxy
            .systems
            .get(siege.star.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == siege.orbit))
            .and_then(|p| p.owner)
            .and_then(|o| state.empire(o))
            .is_some_and(|e| {
                e.home == Some(siege.star)
                    && e.capital == Some(siege.orbit)
                    && state.planets_of(e.id).len() < 2
            });
        let Some(planet) = state
            .galaxy
            .systems
            .get_mut(siege.star.0 as usize)
            .and_then(Option::as_mut)
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == siege.orbit))
        else {
            continue;
        };
        let Some(owner) = planet.owner else {
            continue;
        };
        let Some(attacker) = planet
            .troops
            .iter()
            .rev()
            .map(|f| f.empire)
            .find(|&e| e != owner)
        else {
            continue;
        };
        let byte = |e: moo3_core::EmpireId| u8::try_from(e.0).unwrap_or(NO_OWNER);
        // An empty region is the planet's owner's too (`0x693c90`).
        let mut held: Vec<u8> = planet
            .body
            .regions
            .iter()
            .map(|r| byte(r.holder.unwrap_or(owner)))
            .collect();
        let info = |e: moo3_core::EmpireId| {
            empires
                .iter()
                .find(|(id, _)| *id == e)
                .and_then(|&(_, race)| races.race_for(e, race))
        };
        // What each side authorized here, the last order given.
        let authorized = |e: moo3_core::EmpireId| {
            weapons
                .iter()
                .rev()
                .find(|w| (w.empire, w.star, w.orbit) == (e, siege.star, siege.orbit))
        };
        let settings =
            [attacker, owner].map(|e| authorized(e).map_or(0, |w| u32::from(w.collateral)));
        // How well the planet suits a species (`0x6b1430`).
        let class = |h: &moo3_data::rules::habitability::SpeciesHabitability| {
            i64::from(crate::population::climate_class(
                &races.population,
                &planet.body,
                h,
            ))
        };
        let side = |e: moo3_core::EmpireId, units: Vec<Trooper>| {
            let race = info(e);
            // The side's last plan for this planet, if it may use it.
            let plan = plans
                .iter()
                .rev()
                .find(|(pe, star, orbit, p)| {
                    *pe == e
                        && *star == siege.star
                        && *orbit == siege.orbit
                        && plan_allowed(usize::from(*p), e == attacker)
                })
                .map(|(_, _, _, p)| usize::from(*p));
            let species = race.map(|r| usize::try_from(r.race.species).unwrap_or(0));
            Force {
                empire: byte(e),
                units,
                gear: gear_of(&gear, e),
                militia_gear: gear_of(&gear, if own_arms { e } else { attacker }),
                planet_rating: race.map_or(0, |r| class(r.habitability)),
                ratings: races
                    .habitability
                    .iter()
                    .filter_map(|h| Some((usize::try_from(h.species).ok()?, class(h))))
                    .collect(),
                race: species.and_then(|s| rules.race_modifiers[0].get(s).copied()),
                plan,
                special: authorized(e).map(|w| w.special),
                high: intensities
                    .iter()
                    .rev()
                    .find(|&&(ie, star, orbit, _)| {
                        (ie, star, orbit) == (e, siege.star, siege.orbit)
                    })
                    .map(|&(_, _, _, high)| high),
            }
        };
        let gather = |e: moo3_core::EmpireId| -> (Vec<Trooper>, Vec<(usize, usize)>) {
            let mut units = Vec::new();
            let mut at = Vec::new();
            for (fi, f) in planet
                .troops
                .iter()
                .enumerate()
                .filter(|(_, f)| f.empire == e)
            {
                for (ui, u) in f.units.iter().enumerate() {
                    units.push(*u);
                    at.push((fi, ui));
                }
            }
            (units, at)
        };
        let (attack_units, attack_at) = gather(attacker);
        let (mut defend_units, defend_at) = gather(owner);
        let mut present = planet.troops.clone();
        let holders = planet.body.regions.iter();
        let holders = holders.map(|r| r.holder.unwrap_or(owner)).collect();
        let regulars = defend_units.len();
        // Each region's militia are its own people.
        defend_units.extend(militia(planet).into_iter().map(|who| {
            let people = who.map_or_else(|| info(owner), |p| races.people(p));
            Trooper {
                rows: people.map_or_else(
                    || UnitRows {
                        kind: unit::MILITIA,
                        ..Default::default()
                    },
                    |i| people_rows(&i, unit::MILITIA, picks),
                ),
                ..Default::default()
            }
        }));
        if defend_units.len() > regulars {
            present.push(GroundForce {
                empire: owner,
                units: defend_units[regulars..].to_vec(),
                breaking: false,
                kind: 0,
                formed: None,
                fought: false,
                name: String::new(),
            });
        }
        let forces = [side(attacker, attack_units), side(owner, defend_units)];
        let gravity = usize::from(planet.body.gravity);
        let before_battle = [0, 1].map(|i| weighed(rules, &forces[i], gravity));
        let terrain: Vec<u8> = planet.body.regions.iter().map(|r| r.terrain).collect();
        let before = held.clone();
        let outcome = fight_invasion(
            rules,
            [&forces[0], &forces[1]],
            &mut held,
            &terrain,
            usize::from(planet.body.gravity),
            &mut rng,
        );
        // Regions that changed hands.
        for ((region, was), now) in planet.body.regions.iter_mut().zip(&before).zip(&held) {
            if was == now {
                continue;
            }
            region.holder = (*now == byte(attacker)).then_some(attacker);
            if *was == byte(owner) {
                // Its seats of government go (`0x6a2eb0`, from `0x6bca90`).
                if seats_go {
                    crate::planet_buildings::lose_seats(region);
                }
                region.unrest_state = SUBJUGATED;
            } else if *now == byte(owner) {
                region.unrest_state = RETAKEN;
            }
        }
        // The battlefield region takes collateral damage from each side
        // in turn, attacker first (`0x5978a0`), aimed at the side's target
        // class (side `+0x6c`, always 0: no window sets it) and reported to
        // no one.
        let lord = info(owner).zip(effects.iter().find(|(id, _)| *id == owner));
        let rooms = crate::migration::rooms(
            &races,
            planet,
            lord.as_ref().map(|(i, (_, fx))| (i, fx.as_slice())),
        );
        let max = rooms.get(outcome.region).copied().unwrap_or(Fixed::ONE);
        // Everyone on the planet, whoever holds the region (slot 19).
        let regions = planet.body.regions.iter();
        let living = regions.fold(Fixed::ZERO, |a, r| a + r.population);
        for (s, &setting) in settings.iter().enumerate() {
            // By the side that fired them, or once by the side fired at.
            let shots = outcome.tallies[if by_target { 1 - s } else { s }].fired;
            let strength = battle_collateral(shots, setting, outcome.special[s]);
            crate::planet_buildings::collateral(
                &races.research,
                planet,
                outcome.region,
                0,
                strength,
                ruins,
                &mut rng,
            );
            if let Some(r) = planet.body.regions.get_mut(outcome.region) {
                r.population = bombard_population(r.population, max, strength);
            }
            used.push(Used {
                by: [attacker, owner][s],
                own: s == 1,
                weapons: outcome.special[s],
                living,
            });
        }
        let strength = |s: &[Fighter]| s.iter().map(|u| u.strength).sum::<i64>().max(0);
        let species = |e: moo3_core::EmpireId| {
            info(e).map_or(0, |r| usize::try_from(r.race.species).unwrap_or(0))
        };
        records.push(GroundRecord {
            star: siege.star,
            orbit: siege.orbit,
            empires: [attacker, owner],
            plans: outcome.plans,
            result: outcome.result,
            tallies: outcome.tallies,
            strength: [0, 1].map(|i| strength(&outcome.survivors[i])),
            forces: present,
            holders,
            turns: siege.turns,
            before: before_battle,
            after: [0, 1].map(|i| {
                let mut kinds = [(0, 0); unit::COUNT];
                for u in outcome.survivors[i].iter().filter(|u| !u.dead) {
                    let own = forces[i].units.get(u.unit);
                    let kind = own.map_or(0, |t| t.rows.kind).min(unit::COUNT - 1);
                    kinds[kind].0 += 1;
                    kinds[kind].1 += u.strength;
                }
                Army {
                    units: kinds.iter().map(|k| k.0).sum(),
                    strength: strength(&outcome.survivors[i]),
                    kinds,
                }
            }),
            ordered: [attacker, owner].map(|e| {
                let at = (e, siege.star, siege.orbit);
                authorized(e).is_some() || plans.iter().any(|&(e, s, o, _)| (e, s, o) == at)
            }),
            person: [attacker, owner].iter().any(|e| people.contains(e)),
            rating: [0, 1].map(|i| forces[i].planet_rating),
            battleground: [0, 1].map(|i| {
                let row = forces[i].race.as_ref();
                row.and_then(|r| r.get(outcome.terrain))
                    .copied()
                    .unwrap_or(0)
            }),
            region: outcome.region,
            terrain: outcome.terrain,
            field: battleground(
                rules,
                outcome.plans,
                [forces[0].race.as_ref(), forces[1].race.as_ref()],
            ),
            attacker_first: outcome.opening.attacker_first,
            special: outcome.special,
            species: [species(attacker), species(owner)],
            value,
            rng: rng.clone(),
        });
        // Units lost, militia too, are a war loss to the other side
        // (`0x5952b0` → `0x5becb0`).
        for (s, (victim, by)) in [(attacker, owner), (owner, attacker)]
            .into_iter()
            .enumerate()
        {
            let lost = forces[s]
                .units
                .len()
                .saturating_sub(outcome.survivors[s].len());
            lost_units.push((victim, by, i32::try_from(lost).unwrap_or(i32::MAX)));
        }
        // The units' fate: survivors keep their wounds, the rest leave; a
        // side beaten outright loses all its forces here.
        let beaten = [outcome.result == REPULSED, outcome.result == CONQUERED];
        let mut fate: Vec<Vec<Option<i64>>> = planet
            .troops
            .iter()
            .map(|f| vec![None; f.units.len()])
            .collect();
        for (s, at) in [attack_at, defend_at].iter().enumerate() {
            for f in &outcome.survivors[s] {
                if let Some(&(fi, ui)) = at.get(f.unit) {
                    fate[fi][ui] = Some(f.wounds);
                }
            }
        }
        for (force, fate) in planet.troops.iter_mut().zip(fate) {
            if force.empire != attacker && force.empire != owner {
                continue;
            }
            let mut i = 0;
            force.units.retain_mut(|u| {
                let keep = fate[i].map(|w| u.wounds = w).is_some();
                i += 1;
                keep
            });
        }
        // A beaten side's forces break up; their survivors go back to
        // their empire's pool.
        let forces = std::mem::take(&mut planet.troops);
        for force in forces {
            let side = [attacker, owner].iter().position(|&e| e == force.empire);
            if side.is_some_and(|s| beaten[s]) {
                if let Some(e) = pools.iter_mut().find(|(id, _)| *id == force.empire) {
                    disband_force(&mut e.1, force, &mut told);
                }
            } else if !force.units.is_empty() {
                let fought = side.is_some();
                planet.troops.push(GroundForce { fought, ..force });
            }
        }
        // The planet itself is its owner's until the turn's ownership check
        // ([`crate::GameState::revolts`]).
        if outcome.result == CONQUERED && at_once {
            if last_capital {
                capitals.push((owner, attacker));
            }
            if let Some(e) = state.empires.iter_mut().find(|e| e.id == owner) {
                if (e.home, e.capital) == (Some(siege.star), Some(siege.orbit)) {
                    e.capital_lost = crate::breakaway::reason::CONQUERED;
                }
            }
            let people = |e: moo3_core::EmpireId| {
                let race = empires.iter().find(|(id, _)| *id == e)?.1;
                let info = races.race_for(e, race)?;
                Some(crate::migration::people_of(&info))
            };
            crate::migration::rename(&mut planet.body.regions, people(owner), people(attacker));
            if empties {
                crate::breakaway::empty_queues(planet, true);
                let (star, orbit) = (siege.star, siege.orbit);
                crate::breakaway::lose_orbitals(&mut state.fleets, owner, star, orbit);
            }
            planet.owner = Some(attacker);
            planet.standing.just_fallen = true;
            if waits {
                fallen.push((siege.star, siege.orbit));
            }
            // Every region goes to the new owner (`0x693c90`), and what was
            // subjugated settles at Unrest2 (`0x6bca90`).
            for region in &mut planet.body.regions {
                region.holder = None;
                if region.unrest_state == SUBJUGATED {
                    region.unrest_state = RETAKEN;
                }
            }
            crate::breakaway::leave_targets(planet, crate::breakaway::reason::CONQUERED);
            // Any force there but the conqueror's breaks up (`0x6a2c40` with
            // it for heir), a third empire's that only looked on.
            for force in std::mem::take(&mut planet.troops) {
                if force.empire == attacker {
                    planet.troops.push(force);
                } else if let Some(e) = pools.iter_mut().find(|(id, _)| *id == force.empire) {
                    disband_force(&mut e.1, force, &mut told);
                }
            }
            // The New Orions mean to punish whoever takes one of their
            // planets (the ownership check, `0x69c8b0` → `0x638610`).
            if owner == crate::empire::NEW_ORIONS {
                smackdowns.push(attacker);
            }
            // A war loss for the old owner (`0x6a2c40` → `0x5bed00`): the
            // planet's value and one planet.
            lost_planets.push((owner, attacker, value));
        }
        let new_owner = planet.owner;
        if planet.troops.iter().any(|f| Some(f.empire) != new_owner) {
            siege.turns += 1;
            kept.push(siege);
        }
    }
    state.ground.sieges = kept;
    state.ground.fallen = fallen;
    for (e, (_, pool)) in state.empires.iter_mut().zip(pools) {
        e.troop_pool = pool;
    }
    for (victim, by) in capitals {
        state.capital_taken(victim, by);
    }
    for t in smackdowns {
        state.mark_for_smackdown(t);
    }
    for (victim, by, lost) in lost_units {
        state
            .diplomacy
            .record_loss(victim, by, |l| l.hulls = l.hulls.saturating_add(lost));
    }
    for (victim, by, value) in lost_planets {
        state.diplomacy.record_loss(victim, by, |l| {
            let value = i32::try_from(value).unwrap_or(i32::MAX);
            if value > 0 {
                l.planet_value = l.planet_value.saturating_add(value);
            }
            l.planets += 1;
        });
    }
    if state.weapons_anger() {
        used.retain(|u| u.weapons.contains(&true));
        anger(state, &races.diplomacy, &used);
    }
    state.reports.append(&mut told);
    records
}

/// What a side of a ground battle did with its nuclear, biological and chemical
/// weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Used {
    by: moo3_core::EmpireId,
    /// On its own planet.
    own: bool,
    /// [`BattleSide::special`].
    weapons: [bool; 3],
    /// The people who lived on the planet as the battle began.
    living: Fixed,
}

/// Each weapon of [`BattleSide::special`] as `MoralOutrage` has it: its row, and how
/// many times the planet's people count (`0x5bed30` cases 2 to 4). The sheet has
/// chemical weapons before biological ones.
const OUTRAGE: [(usize, i64); 3] = [(2, 1), (4, 3), (3, 2)];

impl Used {
    /// The rows of `MoralOutrage` the side risks, each with the chance in a hundred
    /// that anyone minds, and how much of the row counts: half of both on its
    /// own planet (`0x5bed30`).
    fn risks(&self) -> (Vec<(usize, Fixed)>, Fixed) {
        let scale = if self.own {
            Fixed::ONE.div_int(2)
        } else {
            Fixed::ONE
        };
        let rows = OUTRAGE.into_iter().zip(self.weapons);
        let rows = rows.filter(|(_, used)| *used);
        let rows =
            rows.map(|((row, times), _)| (row, self.living * Fixed::from_int(times) * scale));
        (rows.collect(), scale)
    }
}

/// In a game of version 1.3: every empire in contact with one that used nuclear,
/// biological or chemical weapons in this turn's ground battles may take it
/// badly (original bug 68: the original has the rule and never asks it). On
/// dice of its own, so that the turn's other rolls stay.
fn anger(
    state: &mut crate::GameState,
    rules: &moo3_data::rules::diplomacy::DiplomacyRules,
    used: &[Used],
) {
    let Some(races) = state.races.clone().filter(|_| !used.is_empty()) else {
        return;
    };
    let parties = state.parties(&races);
    for (n, u) in used.iter().enumerate() {
        let mut rng = state.rng(crate::state::streams::OUTRAGE, n as u64);
        let (rows, scale) = u.risks();
        for (row, chance) in rows {
            // `0x5befa0`: a chance of 100 or more needs no roll.
            let minds =
                chance >= Fixed::from_int(100) || chance >= Fixed::from_int(rng.range_i64(1, 101));
            if let Some(row) = rules.moral_outrage.get(row).filter(|_| minds) {
                let senate = &state.senate;
                crate::diplomacy::moral_outrage(
                    &mut state.diplomacy,
                    row,
                    &parties,
                    u.by,
                    |e| senate.sits(e),
                    scale,
                    &mut rng,
                );
            }
        }
    }
}

/// Bombardment's toll on the troops on a planet (`0x6a5970`, after the
/// regions take their share). `forces` are the planet's ground forces,
/// each with its empire's equipment; `regions` the planet's region
/// count; `strength` the bombardment's strength.
///
/// With `N` units holding `S` hits between them and room for `cap` (each
/// region holds the last `GCArmySize` level's army plus 9), `strength /
/// 3` times `N` loses `0.015 x N / cap`; the hits dealt are `S` times the
/// share of `N` lost, truncated. They are split evenly over
/// the forces (the first ones take the remainder), each landing on a
/// unit drawn from its force while the force has more than one; units
/// left with no hits are removed.
pub fn bombard_troops(
    rules: &moo3_data::rules::GroundRules,
    forces: &mut [(Vec<Trooper>, Option<Gear>)],
    regions: usize,
    strength: u32,
    rng: &mut GameRng,
) {
    if regions == 0 || strength / regions as u32 == 0 {
        return;
    }
    let biggest = rules.formations.last().map_or(0, |f| f.army);
    let cap = Fixed::from_int(regions as i64 * (biggest + 9));
    let count: i64 = forces.iter().map(|(u, _)| u.len() as i64).sum();
    let hits: i64 = forces
        .iter()
        .flat_map(|(u, g)| u.iter().map(move |t| t.hits_left(rules, g.as_ref())))
        .sum();
    if count == 0 {
        return;
    }
    let start = Fixed::from_int(count);
    let rate = Fixed::parse_decimal("0.015").unwrap_or(Fixed::ZERO);
    let mut left = start;
    for _ in 0..strength / 3 {
        let density = left.checked_div(cap).unwrap_or(Fixed::ZERO);
        left -= rate * density;
    }
    let dealt = (Fixed::from_int(hits) * (start - left))
        .checked_div(start)
        .unwrap_or(Fixed::ZERO)
        .trunc();
    if dealt <= 0 {
        return;
    }
    let n = forces.len() as i64;
    for (i, (units, gear)) in forces.iter_mut().enumerate() {
        let mut share = dealt / n + i64::from((i as i64) < dealt % n);
        while share > 0 && units.len() > 1 {
            let pick = rng.range_i64(0, units.len() as i64) as usize;
            if units[pick].wound(rules, gear.as_ref()) {
                units.remove(pick);
            }
            share -= 1;
        }
    }
}

/// Bombardment's toll on a region's people (end of `0x6c0620`): with
/// `strength` the region's share, `strength / 5` times the population
/// loses `0.02 x population / max`, where `max` is what the region can
/// hold for the race; under 0.02 it is wiped out. Returns the new
/// population.
pub fn bombard_population(population: Fixed, max: Fixed, strength: u32) -> Fixed {
    let rate = Fixed::parse_decimal("0.02").unwrap_or(Fixed::ZERO);
    let mut left = population;
    for _ in 0..strength / 5 {
        let density = left.checked_div(max).unwrap_or(Fixed::ZERO);
        left -= rate * density;
    }
    if left < rate {
        Fixed::ZERO
    } else {
        left
    }
}

/// One side of a ground battle as the game knows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Force {
    pub empire: u8,
    pub units: Vec<Trooper>,
    /// The empire's ground equipment, if it has a record.
    pub gear: Option<Gear>,
    /// What its militia fight with: the attacker's equipment, as `0x596c51`
    /// makes their group for the attacker's empire (original bug 198); in version
    /// 1.3 the side's own.
    pub militia_gear: Option<Gear>,
    /// How well the planet suits the side's own species (`0x6b1430`: its
    /// climate class), for the battle's report.
    pub planet_rating: i64,
    /// The same for each species, as a unit fights by its own people's
    /// (unit `+0x34`; see [`field_stat`]). One not listed takes the side's.
    pub ratings: Vec<(usize, i64)>,
    /// Its species' `RaceModifiers0` row, which judges terrain and names
    /// its preferred battleground.
    pub race: Option<[i64; 22]>,
    /// Its owner's orders, replacing the defaults when given.
    pub plan: Option<usize>,
    pub special: Option<[bool; 3]>,
    /// The intensity ordered, only in a game of version 1.3: it replaces the
    /// roll where the plan leaves it open.
    pub high: Option<bool>,
}

impl Force {
    /// What `unit` fights with.
    fn gear(&self, unit: &UnitRows) -> Option<&Gear> {
        let militia = unit.kind == unit::MILITIA;
        let gear = [&self.gear, &self.militia_gear][usize::from(militia)];
        gear.as_ref()
    }

    fn rating(&self, species: usize) -> i64 {
        let own = self.ratings.iter().find(|(s, _)| *s == species);
        own.map_or(self.planet_rating, |&(_, class)| class)
    }
}

/// How a ground battle went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The attacker's result: regions gained, [`CONQUERED`] or
    /// [`REPULSED`].
    pub result: i64,
    pub plans: [usize; 2],
    pub opening: Opening,
    /// The battlefield region, and its terrain's `RaceModifiers` column
    /// (`+0x3c`).
    pub region: usize,
    pub terrain: usize,
    pub survivors: [Vec<Fighter>; 2],
    pub tallies: [Tally; 2],
    /// Each side's special attacks in play ([`BattleSide::special`]).
    pub special: [[bool; 3]; 2],
}

/// The strength of a side's collateral damage to the battlefield region
/// after a ground battle (`0x594fa0`): the shots the side fired
/// (`+0x3c`) times 2/3 for the side's collateral setting 0, 1 for 1 and
/// 3/2 for 2 (side `+0x68`, from its orders; the default orders set 0),
/// and 3/2 again for each of its special attacks in play, truncated.
pub fn battle_collateral(fired: u32, setting: u32, special: [bool; 3]) -> u32 {
    let (mut num, mut den) = match setting {
        0 => (2u64, 3u64),
        2 => (3, 2),
        _ => (1, 1),
    };
    for _ in special.iter().filter(|s| **s) {
        num *= 3;
        den *= 2;
    }
    u32::try_from(u64::from(fired) * num / den).unwrap_or(u32::MAX)
}

/// Build a unit for battle: its stats on this battlefield (`field_stat`)
/// as its side brings them to bear (`battle_stat`).
#[allow(clippy::too_many_arguments)]
pub fn muster(
    rules: &moo3_data::rules::GroundRules,
    rows: &UnitRows,
    gear: Option<&Gear>,
    field: &Battlefield,
    planet_rating: i64,
    side: &BattleSide,
    foe: &BattleSide,
) -> Fighter {
    use moo3_data::rules::ground::stat;
    let shielded = has_ability(rules, rows, gear, stat::NEG_NBC_ENV);
    let here = |s: usize| {
        field_stat(
            rules,
            base_stat(rules, rows, gear, s),
            s,
            rows,
            field,
            planet_rating,
            shielded,
        )
    };
    let mut stats = [0; 11];
    let mut vs_shielded = [0; 11];
    for (s, (v, w)) in stats.iter_mut().zip(vs_shielded.iter_mut()).enumerate() {
        let h = here(s);
        *v = battle_stat(rules, h, s, side, foe, false);
        *w = battle_stat(rules, h, s, side, foe, true);
    }
    Fighter {
        stats,
        level: rows.level,
        strength: here(stat::STRENGTH),
        shielded,
        vs_shielded: (vs_shielded != stats).then_some(vs_shielded),
        ..Default::default()
    }
}

/// Fight a ground battle for a planet from start to end, as `0x596a40`
/// sets it up and `0x599260` fights it, on the battle's stream `rng`.
/// `owners` and `terrain` are the planet's regions (owners change with
/// the result) and `gravity` its gravity column (0 to 4).
///
/// Each side is counted ([`makeup`]) and draws default orders, the
/// attacker first; a side's own orders replace them. The intensity is its
/// plan's or, where that leaves it open, the one it rolled
/// ([`high_intensity`]; original bug 67) or, in version 1.3, ordered
/// ([`Force::high`]). The battle opens,
/// picks its region and battleground, musters both sides and fights its
/// rounds while both have units, then [`finish_battle`] scores it. The
/// regions won change hands ([`transfer_regions`], all of them on a
/// conquest), and a side left with no region loses outright.
pub fn fight_invasion(
    rules: &moo3_data::rules::GroundRules,
    forces: [&Force; 2],
    owners: &mut [u8],
    terrain: &[u8],
    gravity: usize,
    rng: &mut GameRng,
) -> Outcome {
    let makeups = forces.map(|f| {
        let rows = f.units.iter().map(|t| (t.rows, f.gear(&t.rows)));
        makeup(rules, &rows.collect::<Vec<_>>())
    });
    let defaults = [
        default_orders(true, forces[0].race.as_ref(), rng),
        default_orders(false, forces[1].race.as_ref(), rng),
    ];
    let plans = [0, 1].map(|i| {
        let plan = forces[i].plan.unwrap_or(defaults[i].plan);
        usable_plan(rules, plan, i == 0, makeups[i].vertical)
    });
    let extra = [0, 1].map(|i| {
        let open = forces[i].high.unwrap_or(defaults[i].high);
        high_intensity(rules, plans[i], open)
    });
    let special = [0, 1].map(|i| forces[i].special.unwrap_or(defaults[i].special));
    let opening = open_battle(rules, plans[0], plans[1], extra, rng);
    let races = [forces[0].race.as_ref(), forces[1].race.as_ref()];
    let (region, terrain_col) = pick_battlefield(
        owners,
        terrain,
        [forces[0].empire, forces[1].empire],
        opening.attacker_first,
        races,
    );
    let field = Battlefield {
        battleground: battleground(rules, plans, races),
        terrain: terrain_col,
        gravity,
    };
    let sides_of = [
        BattleSide {
            share: opening.attacker_share,
            special: special[0],
            support: makeups[0].support,
        },
        BattleSide {
            share: opening.defender_share,
            special: special[1],
            support: makeups[1].support,
        },
    ];
    let mut sides = [0, 1].map(|i| {
        forces[i]
            .units
            .iter()
            .enumerate()
            .map(|(unit, t)| Fighter {
                wounds: t.wounds,
                unit,
                ..muster(
                    rules,
                    &t.rows,
                    forces[i].gear(&t.rows),
                    &field,
                    forces[i].rating(t.rows.species),
                    &sides_of[i],
                    &sides_of[1 - i],
                )
            })
            .collect::<Vec<_>>()
    });
    let mut tallies = [Tally::default(); 2];
    let mut round = 0;
    while round < opening.rounds && !sides[0].is_empty() && !sides[1].is_empty() {
        ground_round(rules, plans, &mut sides, &mut tallies, rng);
        round += 1;
    }
    let mut result = finish_battle(rules, plans, &opening, extra, &mut sides, &mut tallies, rng);
    if result != 0 {
        let winner = if result > 0 {
            forces[0].empire
        } else {
            forces[1].empire
        };
        transfer_regions(owners, winner, result.unsigned_abs() as usize, region);
    }
    if !owners.contains(&forces[0].empire) {
        result = REPULSED;
    }
    if !owners.contains(&forces[1].empire) {
        result = CONQUERED;
    }
    Outcome {
        result,
        plans,
        opening,
        region,
        terrain: terrain_col,
        survivors: sides,
        tallies,
        special,
    }
}

/// Region unrest state 4: in revolt (see [`crate::system::Region`]).
const REVOLT: u8 = 4;

/// The `RaceTrait` row of a people's units (`0x6cacb0`): the first
/// `GndCombt` of its race's row, whatever its operator but `-` and `/`,
/// truncated; 0 without one. Its picks come after its race's own values, so
/// in the original they never count (original bug 56). With `picks` they are
/// added, as in version 1.3 ([`crate::GameState::ground_picks_count`]).
pub fn race_trait(info: &crate::homeworld::RaceInfo<'_>, picks: bool) -> usize {
    use crate::modifiers::{Combine, Entry, Modifiers, Tag};
    const GROUND: Tag = Tag::new("GndCombt");
    let row = info.modifiers(&[]);
    let first = row.0.iter().find(|e| e.tag == GROUND);
    let v = first.map_or(Fixed::ZERO, |e| match e.op {
        Combine::Sub => -e.value,
        Combine::Div => Fixed::ONE.checked_div(e.value).unwrap_or(Fixed::ZERO),
        _ => e.value,
    });
    if picks {
        let added = info.race.picks.iter().filter_map(Entry::from_data);
        let v = Modifiers(added.collect()).apply(GROUND, v);
        return usize::try_from(v.trunc()).unwrap_or(0);
    }
    // A row past the table's end, as a negative one is, adds nothing.
    usize::try_from(v.trunc()).unwrap_or(usize::MAX)
}

/// The table rows of a new unit of `kind` raised from a people
/// (`0x59e3b0`): its species, and its race's [`race_trait`], with its `picks`
/// or without.
pub fn people_rows(info: &crate::homeworld::RaceInfo<'_>, kind: usize, picks: bool) -> UnitRows {
    UnitRows {
        kind,
        species: usize::try_from(info.race.species).unwrap_or(0),
        race_trait: race_trait(info, picks),
        ..Default::default()
    }
}

/// The militia units a planet raises when it is invaded (`0x596a40`): one
/// for each of its owner's settled regions that is not in revolt, of the
/// people who live there (region slot 21), `None` for the owner's own.
///
/// The original asks each region for its ` Militia` modifiers
/// (`0x6c0160`: the region's, then its race's, then the planet's) and
/// multiplies the `*` and `/` ones from 1 (`0x418440`), rounded. No
/// shipped table has such a modifier, so each region gives one. A region
/// counts when its owner is the planet's and it has people.
pub fn militia(planet: &crate::system::Planet) -> Vec<Option<crate::system::People>> {
    if planet.owner.is_none() {
        return Vec::new();
    }
    planet
        .body
        .regions
        .iter()
        .filter(|r| r.held_by(planet.owner))
        .filter(|r| r.population > Fixed::ZERO && r.unrest_state != REVOLT)
        .map(|r| r.people)
        .collect()
}

/// An order for `count` new units of type `kind` (`0x665140`,
/// `0x664a70`): the cost is the unit technology's `Cost` plus the
/// `mBuildAU` additions, times its multipliers, as for a ship (see
/// [`crate::shipyard::ship_cost`]); a batch of 1 to 10 costs the count
/// times that, less the count in percent. It takes its `MinTurn` turns,
/// 1 when it has none. `None` for a type without a technology or a
/// technology without a cost.
pub fn recruit_order(
    rules: &crate::research::ResearchRules,
    kind: usize,
    count: u8,
    add: Fixed,
    mul: Fixed,
) -> Option<crate::shipyard::BuildItem> {
    let id = UNIT_TECH.get(kind).copied().flatten()?;
    let app = rules.applications.iter().find(|a| a.id == id)?;
    let cost = app.cost?;
    let count = if count == 0 || count > crate::shipyard::MAX_BATCH {
        1
    } else {
        count
    };
    let one = crate::shipyard::ship_cost(cost, add, mul);
    Some(crate::shipyard::BuildItem {
        design: u16::try_from(kind).ok()?,
        count,
        cost: crate::shipyard::batch_cost(one, count),
        min_turns: app.min_turns.map_or(1, Fixed::trunc),
        turns: 0,
        progress: 0,
        building: None,
        troop: true,
        governor: false,
        region: None,
        scrap: false,
    })
}

/// The units a finished ground unit order makes (`0x667110`): `count`
/// recruits of its type (1 when the count is 0 or over 10), of `people`,
/// the planet's most numerous (planet slot 170). With nobody there they
/// are no one's, and only their type counts. In the original each also
/// takes a number from the empire's counter (slot 256). `picks` as for
/// [`race_trait`].
pub fn recruits(
    item: &crate::shipyard::BuildItem,
    people: Option<&crate::homeworld::RaceInfo<'_>>,
    picks: bool,
) -> Vec<Trooper> {
    let count = if item.count == 0 || item.count > crate::shipyard::MAX_BATCH {
        1
    } else {
        item.count
    };
    let kind = usize::from(item.design);
    let rows = people.map_or(
        UnitRows {
            kind,
            species: usize::MAX,
            ..Default::default()
        },
        |p| people_rows(p, kind, picks),
    );
    let unit = Trooper {
        rows,
        ..Default::default()
    };
    vec![unit; usize::from(count)]
}

/// Whether an empire's research knows the unit type's technology.
pub fn knows_unit(
    rules: &crate::research::ResearchRules,
    research: &crate::research::Research,
    u: usize,
) -> bool {
    UNIT_TECH[u].is_some_and(|id| research.knows(rules, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapon_is_minded_by_the_people_living_there() {
        let f = Fixed::from_int;
        let by = |own, weapons| Used {
            by: moo3_core::EmpireId(1),
            own,
            weapons,
            living: f(10),
        };
        let all = by(false, [true; 3]).risks();
        // Nuclear once, biological three times, chemical twice.
        assert_eq!(all, (vec![(2, f(10)), (4, f(30)), (3, f(20))], f(1)));
        let (rows, scale) = by(true, [false, true, false]).risks();
        assert_eq!((rows, scale), (vec![(4, f(15))], half()));
        assert_eq!(by(false, [false; 3]).risks().0, []);
    }

    const RATIOS: [f64; unit::COUNT] = [10.0, 20.0, 30.0, 40.0, 50.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0];

    fn half() -> Fixed {
        Fixed::from_ratio(1, 2).unwrap()
    }

    /// Achird on turn 223 of the game QA sent: the original bombs planet III
    /// in 14 replays of 18, though planet VI weighs more. VI's square comes out
    /// below 0 in 32 bits, III's above.
    #[test]
    fn large_weights_run_over_as_in_the_original() {
        let fifth = Fixed::from_ratio(1, 5).unwrap();
        let pick = |entries: &[(u8, i32)], at: i64| {
            let mut asked = 0;
            let got = wrapped_pick_by(entries, fifth, |n| {
                asked = n;
                at
            });
            (got, asked)
        };
        let achird = [(2, 4300), (3, 74435), (6, 106_628)];
        let left = (74435i64 * 74435) % (1 << 32);
        assert_eq!(pick(&achird, 0), (Some(3), left));
        assert_eq!(pick(&achird, left - 1), (Some(3), left));
        let whole = achird.map(|(p, w)| (p, i64::from(w)));
        assert_eq!(weighted_pick_by(&whole, fifth, |_| 0), Some(6));
        // Small ones draw as they always did, last to first.
        let small = [(1, 30), (2, 40)];
        assert_eq!(pick(&small, 1599), (Some(2), 2500));
        assert_eq!(pick(&small, 1600), (Some(1), 2500));
        // Nothing left of any square: the largest weight, without a roll.
        let gone = [(1, 65536), (2, 131_072), (3, 131_072)];
        assert_eq!(pick(&gone, 0), (Some(3), 0));
    }

    #[test]
    fn only_the_best_line_unit() {
        let mix = troop_mix(&RATIOS, |u| u <= unit::ARMOR);
        // Armor beats marines, mobile and infantry.
        assert_eq!(mix[unit::ARMOR], Fixed::ONE);
        assert_eq!(mix[unit::INFANTRY], Fixed::ZERO);
    }

    #[test]
    fn marines_and_mobile_together() {
        let mix = troop_mix(&RATIOS, |u| u <= unit::MOBILE);
        assert_eq!(mix[unit::MARINE], Fixed::from_ratio(2, 5).unwrap());
        assert_eq!(mix[unit::MOBILE], Fixed::from_ratio(3, 5).unwrap());
        assert_eq!(mix[unit::INFANTRY], Fixed::ZERO);
    }

    #[test]
    fn support_units_add_to_the_line() {
        let mix = troop_mix(&RATIOS, |u| u == unit::INFANTRY || u == unit::MAGAZINE);
        assert_eq!(mix[unit::INFANTRY], Fixed::from_ratio(2, 3).unwrap());
        assert_eq!(mix[unit::MAGAZINE], Fixed::from_ratio(1, 3).unwrap());
        let mix = troop_mix(&[1.0; unit::COUNT], |u| {
            u == unit::MARINE || u == unit::HACKER
        });
        assert_eq!((mix[unit::MARINE], mix[unit::HACKER]), (half(), half()));
    }

    #[test]
    fn picks_what_is_missing() {
        // Wanted half and half; it has only marines, so mobile infantry
        // weighs ceil(0.5 x 10 + 2) = 7 against ceil(-0.5 x 10 + 2) = 1
        // for marines: 49 to 1.
        let mut want = [Fixed::ZERO; unit::COUNT];
        want[unit::MARINE] = half();
        want[unit::MOBILE] = half();
        let mut have = [0; unit::COUNT];
        have[unit::MARINE] = 10;
        let mut rng = GameRng::new(5);
        let picks: Vec<_> = (0..200)
            .filter_map(|_| pick_troop(&want, &have, |_| true, &mut rng))
            .collect();
        let mobile = picks.iter().filter(|&&u| u == unit::MOBILE).count();
        // The average squared weight is 25, so the floor is ceil(5) and
        // marines (1) drop out entirely.
        assert_eq!(mobile, 200);
        // A type it cannot build is never picked.
        assert_eq!(
            pick_troop(&want, &have, |u| u == unit::MARINE, &mut rng),
            Some(unit::MARINE)
        );
        assert_eq!(pick_troop(&want, &have, |_| false, &mut rng), None);
    }

    #[test]
    fn weighted_pick_draws_every_entry() {
        // Equal weights: each entry is drawn about a third of the time.
        let mut rng = GameRng::new(1);
        let mut seen = [0; 3];
        for _ in 0..300 {
            let t = weighted_pick(&[(0usize, 2), (1, 2), (2, 2)], Fixed::ZERO, &mut rng).unwrap();
            seen[t] += 1;
        }
        assert!(seen.iter().all(|&n| n > 60), "{seen:?}");
        assert_eq!(weighted_pick::<u8>(&[], Fixed::ZERO, &mut rng), None);
    }

    #[test]
    fn militia_from_settled_calm_regions() {
        use crate::system::{Body, Planet, Region};
        let region = Region {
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
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
        };
        let mut p = Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit: 1,
            variant: 0,
            body: Body {
                size: 4,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions: vec![region; 4],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            moon_slots: Vec::new(),
            owner: None,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
            viceroy_off: false,
            repeat: false,
        };
        assert!(militia(&p).is_empty());
        p.owner = Some(moo3_core::EmpireId(1));
        for r in &mut p.body.regions[..3] {
            r.population = Fixed::ONE;
        }
        p.body.regions[1].unrest_state = REVOLT;
        // Subjugated regions still raise militia.
        p.body.regions[2].unrest_state = 5;
        // Natives living there defend it as themselves.
        let natives = crate::system::People {
            species: 14,
            race: 0,
        };
        p.body.regions[2].people = Some(natives);
        assert_eq!(militia(&p), [None, Some(natives)]);
        // A region an invader took raises none.
        p.body.regions[0].holder = Some(moo3_core::EmpireId(2));
        assert_eq!(militia(&p), [Some(natives)]);
    }

    #[test]
    fn stats_add_up_by_table() {
        use moo3_data::rules::ground::{GroundRow, GroundRules, GroundTable};
        let row = |hits: f64| {
            let mut stats = [0.0; 18];
            stats[7] = hits;
            GroundRow {
                name: String::new(),
                tag: String::new(),
                stats,
                special: String::new(),
            }
        };
        let table = |name: &str, hits: &[f64]| GroundTable {
            name: name.into(),
            rows: hits.iter().map(|&h| row(h)).collect(),
        };
        let rules = GroundRules {
            tables: vec![
                table("UnitLevels", &[1.0, 2.0]),
                table("UnitTypes", &[10.0, 20.0]),
                table("RaceTrait", &[100.0]),
                table("SpeciesModifier", &[0.0, 1000.0]),
                table("Armor Level", &[5.0]),
                table("Weapons", &[0.0, 7.0]),
            ],
            ..Default::default()
        };
        let u = UnitRows {
            level: 1,
            kind: 1,
            race_trait: 0,
            species: 1,
        };
        assert_eq!(base_stat(&rules, &u, None, 7), 1122);
        let gear = Gear {
            weapon: 1,
            ..Default::default()
        };
        // Missing tables count 0.
        assert_eq!(base_stat(&rules, &u, Some(&gear), 7), 1134);
        assert_eq!(base_stat(&rules, &u, None, 18), 0);
        assert_eq!(
            base_stat(&rules, &UnitRows { level: 9, ..u }, None, 7),
            1120
        );
    }

    #[test]
    fn a_battle_opens() {
        use moo3_data::rules::ground::GroundRules;
        let mut rules = GroundRules {
            plan_matrix: vec![[100; 23]; 23],
            plan_params: vec![[0; 14]; 46],
            ..Default::default()
        };
        rules.plan_matrix[2][5] = 130;
        rules.plan_params[2][param::ROUNDS] = 3;
        rules.plan_params[28][param::ROUNDS] = -1;
        rules.plan_params[2][param::INITIATIVE] = 1;
        let mut rng = GameRng::new(3);
        let o = open_battle(&rules, 2, 28, [true, false], &mut rng);
        assert_eq!(
            o,
            Opening {
                attacker_share: 130,
                defender_share: 70,
                rounds: 3,
                attacker_first: true,
            }
        );
        // At least one round, none on surrender.
        assert_eq!(open_battle(&rules, 0, 28, [false; 2], &mut rng).rounds, 1);
        assert_eq!(open_battle(&rules, 2, 24, [false; 2], &mut rng).rounds, 0);
        assert_eq!(open_battle(&rules, 1, 28, [false; 2], &mut rng).rounds, 0);
        rules.plan_params[28][param::INITIATIVE] = -2;
        assert!(!open_battle(&rules, 2, 28, [false; 2], &mut rng).attacker_first);
    }

    fn trooper(stats: [i64; 11]) -> Fighter {
        Fighter {
            stats,
            ..Default::default()
        }
    }

    #[test]
    fn a_sure_shot_kills() {
        let rules = moo3_data::rules::GroundRules::default();
        // Initiative, priority, 2 attacks, sure accuracy and strength, 2 hits.
        let strong = trooper([50, 1, 2, 10, 0, 10, 0, 2, 0, 0, 0]);
        let weak = trooper([0, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0]);
        let mut sides = [vec![strong], vec![weak]];
        let mut tallies = [Tally::default(); 2];
        let mut rng = GameRng::new(1);
        ground_round(&rules, [2, 25], &mut sides, &mut tallies, &mut rng);
        assert!(sides[1].is_empty());
        assert_eq!(
            tallies[1],
            Tally {
                fired: 0,
                missed: 0,
                stopped: 0,
                wounded: 2,
                killed: 1,
            }
        );
        let fired = Tally {
            fired: 2,
            ..Tally::default()
        };
        assert_eq!(tallies[0], fired);
    }

    #[test]
    fn misses_and_armor() {
        let rules = moo3_data::rules::GroundRules::default();
        // Never hits: no accuracy.
        let blind = trooper([0, 1, 3, 0, 0, 10, 0, 1, 0, 0, 0]);
        // Always hits, never gets through.
        let weak = trooper([0, 1, 3, 10, 0, 0, 0, 1, 0, 0, 0]);
        let target = trooper([0, 1, 0, 0, 5, 0, 5, 1, 0, 0, 0]);
        let mut rng = GameRng::new(2);
        let mut sides = [vec![blind, weak], vec![target]];
        let mut tallies = [Tally::default(); 2];
        ground_round(&rules, [2, 25], &mut sides, &mut tallies, &mut rng);
        assert_eq!(tallies[0].fired, 6);
        assert_eq!(tallies[1].missed, 3);
        assert_eq!(tallies[1].stopped, 3);
        assert_eq!(sides[1].len(), 1);
    }

    #[test]
    fn shaken_units_may_rout() {
        // No morale: a shaken unit routs on any roll under 2 of 10.
        let mut rng = GameRng::new(5);
        let mut routed = 0;
        for _ in 0..1000 {
            let mut u = trooper([0; 11]);
            u.shaken = true;
            if !u.ready(&mut rng) {
                assert!(u.routed || u.shaken);
                routed += usize::from(u.routed);
            }
        }
        assert!((150..250).contains(&routed), "{routed}");
        // A routed unit rallies or is lost.
        let mut t = Tally::default();
        let mut u = trooper([0; 11]);
        u.routed = true;
        assert!(!u.rally(0, &mut t, &mut rng));
        assert_eq!(t.killed, 1);
    }

    #[test]
    fn a_battle_ends_when_a_side_is_gone() {
        let mut rules = moo3_data::rules::GroundRules {
            plan_matrix: vec![[100; 23]; 23],
            plan_params: vec![[0; 14]; 46],
            ..Default::default()
        };
        rules.plan_params[2][param::ROUNDS] = 10;
        let strong = trooper([50, 1, 2, 10, 0, 10, 0, 2, 0, 0, 0]);
        let weak = trooper([0, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0]);
        let mut sides = [vec![strong], vec![weak.clone(), weak]];
        let mut tallies = [Tally::default(); 2];
        let mut rng = GameRng::new(9);
        let o = fight_ground_battle(
            &rules,
            [2, 25],
            [false; 2],
            &mut sides,
            &mut tallies,
            &mut rng,
        );
        assert_eq!(o.rounds, 10);
        assert!(sides[1].is_empty());
        assert_eq!(tallies[1].killed, 2);
        assert_eq!(sides[0].len(), 1);
    }

    fn after_rules() -> moo3_data::rules::GroundRules {
        moo3_data::rules::GroundRules {
            plan_matrix: vec![[100; 23]; 23],
            plan_params: vec![[0; 14]; 46],
            advance: vec![(-2, 2), (0, 1), (2, 0), (4, -1)],
            casualty_ratio: vec![(2, 300), (1, 150), (0, 67), (-1, 0)],
            strength_ratio: vec![(-2, 300), (-1, 150), (0, 67), (1, 0)],
            ..Default::default()
        }
    }

    #[test]
    fn a_battle_scores_its_ground() {
        let rules = after_rules();
        let opening = Opening {
            attacker_share: 100,
            defender_share: 100,
            rounds: 1,
            attacker_first: false,
        };
        let unit = |strength| Fighter {
            strength,
            ..Default::default()
        };
        let mut tallies = [Tally::default(); 2];
        let mut rng = GameRng::new(4);
        // Gone or surrendering sides decide it.
        let mut sides = [vec![], vec![unit(1)]];
        assert_eq!(
            finish_battle(
                &rules,
                [2, 25],
                &opening,
                [false; 2],
                &mut sides,
                &mut tallies,
                &mut rng
            ),
            REPULSED
        );
        let mut sides = [vec![unit(1)], vec![unit(1)]];
        assert_eq!(
            finish_battle(
                &rules,
                [2, 24],
                &opening,
                [false; 2],
                &mut sides,
                &mut tallies,
                &mut rng
            ),
            CONQUERED
        );
        // Four times as strong (-2), even losses (1), not first (-1):
        // -2 plus a roll of 0 to 9, so anything from 2 regions gained to
        // 1 lost.
        for _ in 0..50 {
            let mut sides = [vec![unit(4)], vec![unit(1)]];
            let r = finish_battle(
                &rules,
                [2, 25],
                &opening,
                [false; 2],
                &mut sides,
                &mut tallies,
                &mut rng,
            );
            assert!((-1..=2).contains(&r), "{r}");
        }
        assert_eq!(heading_while(&rules.strength_ratio, |t| 400 < t), -2);
        assert_eq!(heading_while(&rules.strength_ratio, |t| 100 < t), -1);
        assert_eq!(heading_while(&rules.casualty_ratio, |t| 100 <= t), 1);
    }

    #[test]
    fn regions_change_hands_outward() {
        let mut owners = [1, 1, 1, 1, 1];
        transfer_regions(&mut owners, 2, 2, 3);
        assert_eq!(owners, [1, 1, 1, 2, 2]);
        transfer_regions(&mut owners, 2, 1, 3);
        assert_eq!(owners, [1, 1, 2, 2, 2]);
        transfer_regions(&mut owners, 2, 2, 0);
        assert_eq!(owners, [2; 5]);
    }

    #[test]
    fn battle_stats_scale_by_share() {
        use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
        let row = |name: &str, at: usize, v: f64| {
            let mut stats = [0.0; 18];
            stats[at] = v;
            GroundRow {
                name: name.into(),
                stats,
                ..Default::default()
            }
        };
        let mut types: Vec<GroundRow> = (0..10).map(|i| row(&i.to_string(), 0, 0.0)).collect();
        types[unit::PSYOPS] = row("PsyOps", stat::ACCURACY, 5.0);
        types[unit::COMMAND_CENTER] = row("CommandCenter", stat::ACCURACY, 2.0);
        let rules = moo3_data::rules::GroundRules {
            tables: vec![
                GroundTable {
                    name: "UnitTypes".into(),
                    rows: types,
                },
                GroundTable {
                    name: "SpecialAttacks".into(),
                    rows: vec![row("Nuclear", stat::ACCURACY, 10.0)],
                },
            ],
            ..Default::default()
        };
        let side = BattleSide {
            share: 150,
            special: [true, false, false],
            support: [2, 0, 0, 0],
        };
        let foe = BattleSide {
            share: 50,
            special: [false; 3],
            support: [0, 0, 0, 1],
        };
        // (20 + 10 nuclear + 2 x 5 psyops - 1 x 2 command centre) x 150%.
        assert_eq!(
            battle_stat(&rules, 20, stat::ACCURACY, &side, &foe, false),
            57
        );
        // Shielded foes stop the special attack.
        assert_eq!(
            battle_stat(&rules, 20, stat::ACCURACY, &side, &foe, true),
            42
        );
        // Evade gets no support, and hits nothing at all.
        assert_eq!(battle_stat(&rules, 20, stat::EVADE, &side, &foe, true), 30);
        assert_eq!(battle_stat(&rules, 20, stat::HITS, &side, &foe, false), 20);
    }

    #[test]
    fn the_battlefield_adds_rows_by_rating() {
        use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
        let table = |name: &str, per_row: [f64; 6]| GroundTable {
            name: name.into(),
            rows: per_row
                .iter()
                .map(|&v| {
                    let mut stats = [0.0; 18];
                    stats[stat::ACCURACY] = v;
                    GroundRow {
                        stats,
                        ..Default::default()
                    }
                })
                .collect(),
        };
        let mut kind = GroundRow::default();
        kind.stats[stat::RACE_TABLE] = 1.0;
        let mut row = [0; 22];
        row[7] = 1; // Surface: Green1
        row[11] = 4; // Broken: Red4
        row[2] = 2; // Middle-G: Yellow2
        let rules = moo3_data::rules::GroundRules {
            tables: vec![
                GroundTable {
                    name: "UnitTypes".into(),
                    rows: vec![GroundRow::default(), kind],
                },
                table("Surface", [10.0, 8.0, 6.0, 4.0, 2.0, 0.0]),
                table("Terrain", [5.0, 4.0, 3.0, 2.0, 1.0, 0.0]),
                table("Gravity", [50.0, 40.0, 30.0, 20.0, 10.0, 0.0]),
                table("Environment", [500.0, 400.0, 300.0, 200.0, 100.0, 0.0]),
            ],
            race_modifiers: [vec![], vec![[0; 22], row], vec![]],
            ..Default::default()
        };
        let armor = UnitRows {
            kind: 1,
            species: 1,
            ..Default::default()
        };
        let infantry = UnitRows { kind: 0, ..armor };
        let field = Battlefield {
            battleground: 7,
            terrain: 11,
            gravity: 2,
        };
        // 1 + Surface Green1 (8) + Terrain Red4 (1) + Gravity Yellow2 (30)
        // + Environment row 3 - 2 = 1 (400).
        assert_eq!(
            field_stat(&rules, 1, stat::ACCURACY, &armor, &field, 3, false),
            440
        );
        // Shielded: one row better.
        assert_eq!(
            field_stat(&rules, 1, stat::ACCURACY, &armor, &field, 3, true),
            540
        );
        // No battleground; unit type 0 uses RaceModifiers0, which is empty:
        // every rating is 0.
        let open = Battlefield {
            battleground: 0,
            ..field
        };
        assert_eq!(
            field_stat(&rules, 0, stat::ACCURACY, &infantry, &open, 0, false),
            555
        );
    }

    #[test]
    fn sides_count_their_units() {
        use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
        let mut flyer = GroundRow::default();
        flyer.stats[stat::VERTICAL_ENV] = 1.0;
        let rules = moo3_data::rules::GroundRules {
            tables: vec![GroundTable {
                name: "UnitTypes".into(),
                rows: (0..11)
                    .map(|k| {
                        if k == unit::MARINE {
                            flyer.clone()
                        } else {
                            GroundRow::default()
                        }
                    })
                    .collect(),
            }],
            ..Default::default()
        };
        let of = |kind| UnitRows {
            kind,
            ..Default::default()
        };
        let m = makeup(
            &rules,
            &[
                (of(unit::INFANTRY), None),
                (of(unit::BATTLEOID), None),
                (of(unit::PSYOPS), None),
                (of(unit::COMMAND_CENTER), None),
            ],
        );
        assert_eq!(m.weight, 32);
        assert_eq!(m.support, [1, 0, 0, 1]);
        assert!(!m.vertical);
        assert!(makeup(&rules, &[(of(unit::MARINE), None)]).vertical);
    }

    #[test]
    fn default_orders_draw_a_plan() {
        let mut race = [0; 22];
        race[10] = 3;
        race[11] = 1;
        race[12] = 1;
        race[5] = 9;
        let mut rng = GameRng::new(7);
        let mut nuclear = 0;
        for _ in 0..1000 {
            let a = default_orders(true, Some(&race), &mut rng);
            assert!((2..17).contains(&a.plan));
            assert_eq!((a.terrain, a.battleground), (11, 9));
            nuclear += usize::from(a.special[0]);
            let d = default_orders(false, None, &mut rng);
            assert!((25..40).contains(&d.plan));
            assert_eq!(d.terrain, 10);
        }
        assert!((50..150).contains(&nuclear), "{nuclear}");
    }

    #[test]
    fn the_battlefield_is_chosen_on_the_front() {
        let mut attacker = [0; 22];
        attacker[10] = 3; // plain
        attacker[11] = 1; // broken
        attacker[12] = 5; // mountain
        let mut defender = [0; 22];
        defender[10] = 0;
        defender[11] = 4;
        defender[12] = 4;
        let races = [Some(&attacker), Some(&defender)];
        let terrain = [0, 1, 2, 1, 0, 2];
        // No foothold: the attacker picks the best terrain anywhere.
        assert_eq!(
            pick_battlefield(&[2; 6], &terrain, [1, 2], false, races),
            (1, 11)
        );
        // A foothold at 2 and 3: its border regions are 2 and 3; the
        // attacker likes broken ground (3).
        let owners = [2, 2, 1, 1, 2, 2];
        assert_eq!(
            pick_battlefield(&owners, &terrain, [1, 2], false, races),
            (3, 11)
        );
        // With the initiative the defender picks among 1 and 4: plain (4).
        assert_eq!(
            pick_battlefield(&owners, &terrain, [1, 2], true, races),
            (4, 10)
        );
    }

    #[test]
    fn plans_may_pick_a_battleground() {
        let mut rules = moo3_data::rules::GroundRules {
            plan_params: vec![[0; 14]; 46],
            ..Default::default()
        };
        let mut a = [0; 22];
        a[5] = 9;
        let mut d = [0; 22];
        d[5] = 6;
        let races = [Some(&a), Some(&d)];
        assert_eq!(battleground(&rules, [2, 25], races), 0);
        rules.plan_params[2][param::BG] = 1;
        assert_eq!(battleground(&rules, [2, 25], races), 9);
        rules.plan_params[25][param::BG] = -2;
        assert_eq!(battleground(&rules, [2, 25], races), 6);
    }

    #[test]
    fn an_invasion_runs_to_a_result() {
        use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
        // One unit type, every stat given by the type row.
        let mut grunt = GroundRow::default();
        for (s, v) in [
            (stat::INITIATIVE, 10.0),
            (stat::TARGET_PRIORITY, 1.0),
            (stat::ATTACKS, 2.0),
            (stat::ACCURACY, 60.0),
            (stat::EVADE, 40.0),
            (stat::ATTACK_STRENGTH, 50.0),
            (stat::ARMOR, 50.0),
            (stat::HITS, 2.0),
            (stat::MORALE, 5.0),
            (stat::RALLY, 5.0),
            (stat::STRENGTH, 3.0),
        ] {
            grunt.stats[s] = v;
        }
        let mut rules = after_rules();
        rules.tables = vec![GroundTable {
            name: "UnitTypes".into(),
            rows: vec![grunt],
        }];
        for plan in &mut rules.plan_params {
            plan[param::ROUNDS] = 3;
        }
        let force = |empire, n| Force {
            empire,
            units: vec![Trooper::default(); n],
            ..Default::default()
        };
        let (big, small) = (force(1, 12), force(2, 2));
        let terrain = [0; 6];
        let mut won = 0;
        for seed in 0..20 {
            let mut owners = [2; 6];
            let mut rng = GameRng::new(seed);
            let o = fight_invasion(&rules, [&big, &small], &mut owners, &terrain, 2, &mut rng);
            assert!((2..17).contains(&o.plans[0]) && (25..40).contains(&o.plans[1]));
            assert!(o.tallies[0].fired > 0);
            let held = owners.iter().filter(|&&e| e == 1).count() as i64;
            match o.result {
                CONQUERED => assert_eq!(held, 6),
                REPULSED => assert_eq!(held, 0),
                r => assert_eq!(held, r.max(0)),
            }
            won += usize::from(o.result > 0);
        }
        // Six to one, the invader nearly always gains ground.
        assert!(won >= 15, "{won}");
        // The same seed fights the same battle.
        let run = |seed| {
            let mut owners = [2; 6];
            fight_invasion(
                &rules,
                [&big, &small],
                &mut owners,
                &terrain,
                2,
                &mut GameRng::new(seed),
            )
        };
        assert_eq!(run(5), run(5));
    }

    #[test]
    fn plans_set_how_hard_a_side_fights() {
        use moo3_data::rules::ground::{Intensity, PlanLimits};
        let mut rules = after_rules();
        // Without limits every plan is usable and fought at low intensity.
        assert_eq!(usable_plan(&rules, 3, true, false), 3);
        assert!(!high_intensity(&rules, 3, true));
        rules.plan_limits = vec![PlanLimits::default(); 46];
        rules.plan_limits[2].intensity = Intensity::High;
        rules.plan_limits[3].vertical = true;
        rules.plan_limits[30].vertical = true;
        rules.plan_limits[4].intensity = Intensity::Either;
        assert!(high_intensity(&rules, 2, false));
        assert!(!high_intensity(&rules, 5, true));
        assert!(high_intensity(&rules, 4, true) && !high_intensity(&rules, 4, false));
        // A vertical plan needs units that can make it.
        assert_eq!(usable_plan(&rules, 3, true, true), 3);
        assert_eq!(usable_plan(&rules, 3, true, false), 19);
        assert_eq!(usable_plan(&rules, 30, false, false), 41);
        // High intensity on either side adds a round.
        for plan in &mut rules.plan_params {
            plan[param::ROUNDS] = 1;
        }
        let opening = |plans: [usize; 2]| {
            let force = |empire, plan| Force {
                empire,
                units: vec![Trooper::default()],
                plan: Some(plan),
                ..Default::default()
            };
            let (a, d) = (force(1, plans[0]), force(2, plans[1]));
            let mut rng = GameRng::new(1);
            fight_invasion(&rules, [&a, &d], &mut [2; 3], &[0; 3], 2, &mut rng).opening
        };
        assert_eq!(opening([2, 25]).rounds, opening([5, 25]).rounds + 1);
    }

    /// An ordered intensity counts where the plan fought leaves it open, for
    /// either side, and no die is saved or spent for it.
    #[test]
    fn an_ordered_intensity_replaces_the_roll_only() {
        use moo3_data::rules::ground::{Intensity, PlanLimits};
        let mut rules = after_rules();
        rules.plan_limits = vec![PlanLimits::default(); 46];
        // Plan 3 cannot be made without the units for it: 19 is fought.
        for (high, either, vertical, fallback) in [(2, 4, 3, 19), (25, 27, 26, 41)] {
            rules.plan_limits[high].intensity = Intensity::High;
            rules.plan_limits[either].intensity = Intensity::Either;
            rules.plan_limits[vertical].intensity = Intensity::High;
            rules.plan_limits[vertical].vertical = true;
            rules.plan_limits[fallback].intensity = Intensity::Either;
        }
        for plan in &mut rules.plan_params {
            plan[param::ROUNDS] = 1;
        }
        let fight = |side: usize, plan: usize, high, seed| {
            let force = |i: usize| Force {
                empire: i as u8 + 1,
                units: vec![Trooper::default()],
                // The other side's fixes low.
                plan: Some(if i == side { plan } else { [5, 28][i] }),
                high: if i == side { high } else { None },
                ..Default::default()
            };
            let mut rng = GameRng::new(seed);
            fight_invasion(
                &rules,
                [&force(0), &force(1)],
                &mut [2; 3],
                &[0; 3],
                2,
                &mut rng,
            )
        };
        for (side, [high, low, either, vertical]) in
            [[2, 5, 4, 3], [25, 28, 27, 26]].iter().enumerate()
        {
            let mut rolled = [0; 2];
            for seed in 0..40 {
                let rounds = |plan: usize, order| fight(side, plan, order, seed).opening.rounds;
                let least = rounds(*low, None);
                for order in [None, Some(false), Some(true)] {
                    assert_eq!(rounds(*low, order), least, "a low plan stays low");
                    assert_eq!(rounds(*high, order), least + 1, "a high one high");
                }
                for open in [*either, *vertical] {
                    assert_eq!(rounds(open, Some(false)), least);
                    assert_eq!(rounds(open, Some(true)), least + 1);
                }
                // As rolled without an order, and the same battle as when
                // ordered what was rolled.
                let plain = fight(side, *either, None, seed);
                let high = plain.opening.rounds > least;
                rolled[usize::from(high)] += 1;
                assert_eq!(fight(side, *either, Some(high), seed), plain);
            }
            assert!(rolled.iter().all(|&n| n > 5), "{rolled:?}");
        }
    }

    #[test]
    fn the_pool_hands_out_ready_units() {
        let ready = |kind| {
            Some(Trooper {
                rows: UnitRows {
                    kind,
                    ..Default::default()
                },
                ..Default::default()
            })
        };
        let mut pool = vec![ready(1), None, ready(2), ready(3)];
        pool[3].as_mut().unwrap().regroup = 2;
        assert!(take_from_pool(&mut pool, &[1]).is_err(), "empty slot");
        assert!(take_from_pool(&mut pool, &[3]).is_err(), "regrouping");
        assert!(take_from_pool(&mut pool, &[0, 0]).is_err(), "twice");
        assert!(take_from_pool(&mut pool, &[0, 9]).is_err(), "no such unit");
        assert_eq!(pool[0], ready(1), "an error takes nothing");
        let got = take_from_pool(&mut pool, &[2, 0]).unwrap();
        assert_eq!(got.iter().map(|u| u.rows.kind).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(pool, vec![None, None, None, pool[3]]);
        // A broken-up force fills the empty slots first, then the end.
        let force = GroundForce {
            empire: moo3_core::EmpireId(0),
            units: vec![Trooper::default(); 4],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        };
        let mut told = Vec::new();
        disband_force(&mut pool, force, &mut told);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].value3, Some(crate::reports::Value::Number(4)));
        assert_eq!(pool.len(), 5);
        assert!(pool.iter().flatten().all(|u| u.regroup >= 2));
        // A turn takes one off at its start and one at its end, where the
        // units also train.
        regroup_pool(&mut pool);
        assert_eq!(pool[0].unwrap().experience, 0);
        train_pool(&mut pool);
        regroup_pool(&mut pool);
        assert_eq!(pool[3].unwrap().regroup, 0);
        assert_eq!(pool[0].unwrap().regroup, REGROUP_TURNS - 2);
        assert_eq!(pool[0].unwrap().experience, 5);
    }

    #[test]
    fn units_learn_by_how_they_spend_the_turn() {
        let unit = |level, experience| Trooper {
            rows: UnitRows {
                level,
                ..Default::default()
            },
            experience,
            wounds: 4,
            ..Default::default()
        };
        let after = |mut u: Trooper, duty, turns| {
            (0..turns).for_each(|_| u.train(duty));
            assert_eq!(u.wounds, 0);
            (u.rows.level, u.experience)
        };
        // Waiting: 5 a turn as a recruit, 1 as a regular, then nothing.
        assert_eq!(after(unit(0, 0), Duty::Pool, 1), (0, 5));
        assert_eq!(after(unit(0, 0), Duty::Pool, 2), (1, 10));
        assert_eq!(after(unit(1, 10), Duty::Pool, 5), (1, 15));
        assert_eq!(after(unit(1, 29), Duty::Pool, 9), (2, 30));
        // In a force: 3 a turn up to level 2.
        assert_eq!(after(unit(0, 0), Duty::Force, 10), (2, 30));
        assert_eq!(after(unit(2, 30), Duty::Force, 10), (2, 30));
        // A battle teaches every level.
        assert_eq!(after(unit(4, 145), Duty::Battle, 1), (5, 154));
        assert_eq!(after(unit(5, 154), Duty::Battle, 1), (5, 163));
        // A unit never has fewer points than its level needs.
        assert_eq!(after(unit(3, 0), Duty::Battle, 1), (3, 69));
        // A force forgets its battle once its units have learned from it.
        let mut force = GroundForce {
            empire: moo3_core::EmpireId(0),
            units: vec![unit(2, 30)],
            breaking: false,
            kind: 0,
            formed: None,
            fought: true,
            name: String::new(),
        };
        train_force(&mut force);
        train_force(&mut force);
        assert_eq!((force.units[0].experience, force.fought), (39, false));
    }

    #[test]
    fn armies_are_built_around_one_type() {
        use moo3_data::rules::ground::{stat, FormationSize, GroundRow, GroundTable};
        // Unit type 9 supports (class 10); the others fight.
        let mut types = vec![GroundRow::default(); 10];
        types[9].stats[stat::CLASS] = 10.0;
        let size = |n| FormationSize {
            level: String::new(),
            division: n,
            corps: 2 * n,
            army: 3 * n,
        };
        let rules = moo3_data::rules::GroundRules {
            tables: vec![
                GroundTable {
                    name: "UnitTypes".into(),
                    rows: types,
                },
                GroundTable {
                    name: "UnitLevels".into(),
                    rows: vec![GroundRow::default(); 3],
                },
            ],
            formations: vec![size(4), size(4), size(4)],
            ..Default::default()
        };
        let unit = |kind, level| {
            Some(Trooper {
                rows: UnitRows {
                    kind,
                    level,
                    ..Default::default()
                },
                ..Default::default()
            })
        };
        // Infantry 0 to 5 (four seasoned), armor 6, supports 7 and 8,
        // a battleoid 9.
        let pool = vec![
            unit(0, 1),
            unit(0, 1),
            unit(0, 1),
            unit(0, 1),
            unit(0, 0),
            unit(0, 0),
            unit(3, 2),
            unit(9, 0),
            unit(9, 0),
            unit(4, 0),
        ];
        // A seasoned infantry division and one support unit.
        assert_eq!(build_army(&rules, &pool, &[], 0), Some(vec![0, 1, 2, 3, 7]));
        // With three of the seasoned ones taken: a recruit division, the
        // seasoned one, a battleoid and a support unit.
        assert_eq!(
            build_army(&rules, &pool, &[0, 1, 2], 0),
            Some(vec![4, 5, 3, 9, 7])
        );
        // Not enough for a corps of 8.
        assert_eq!(build_army(&rules, &pool, &[0, 1, 2, 3], 1), None);
        // Two seasoned battleoids can make a division too: mode 2 builds
        // around them, mode 0 around the infantry.
        let mut more = pool.clone();
        more.extend([unit(4, 1), unit(4, 1)]);
        let kind = |i: u32| more[i as usize].as_ref().map_or(99, |u| u.rows.kind);
        let first = |mode| build_army_in(&rules, &more, &[], 0, mode).map(|a| kind(a[0]));
        assert_eq!(first(2), Some(4));
        assert_eq!(first(0), Some(0));
        // The army screen's rules: a seasoned infantry division of 4 needs
        // two seasoned units, and takes one unit of another type and one
        // support unit at most.
        let infantry = Formation {
            kind: 0,
            level: 0,
            quality: 1,
        };
        let check = |units: &[u32]| formation_rules(&rules, &pool, units, infantry, false);
        assert_eq!(check(&[0, 1, 4, 6, 7]).map(|r| r.size), [2, 4, 1, 1]);
        assert_eq!(check(&[0, 1, 4, 6, 7]).map(|r| r.kept), [true; 4]);
        // Units of any type count towards the quality.
        assert!(check(&[0, 6]).iter().all(|r| r.kept));
        // In version 1.3 only the force's own do.
        let own = |units: &[u32]| formation_rules(&rules, &pool, units, infantry, true);
        assert_eq!(own(&[0, 6]).map(|r| r.kept), [false, true, true, true]);
        assert_eq!(own(&[0, 1, 6]).map(|r| r.kept), [true; 4]);
        assert_eq!(own(&[0, 4]).map(|r| r.kept), [false, true, true, true]);
        let broken = check(&[0, 4, 5, 9, 7, 8]).map(|r| r.kept);
        assert_eq!(broken, [false, true, true, false]);
        let broken = check(&[0, 1, 2, 6, 9]).map(|r| r.kept);
        assert_eq!(broken, [true, false, false, true]);
        // Six infantry reach half a corps (8) and half an army (12); the
        // four seasoned ones only a corps.
        let reach = formation_reach(&rules, &pool, &[]);
        assert_eq!((reach[0][0], reach[0][1], reach[0][2]), (3, 2, 0));
        assert_eq!(formation_reach(&rules, &pool, &[0, 1, 2, 3, 4])[0][0], 0);
        assert!(fill_formation(&rules, &pool, &[0, 1, 2, 3, 4], infantry).is_empty());
    }

    #[test]
    fn marked_forces_break_up_into_the_pool() {
        let force = |empire, n, breaking| GroundForce {
            empire: moo3_core::EmpireId(empire),
            units: vec![Trooper::default(); n],
            breaking,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        };
        let mut troops = vec![force(1, 2, false), force(1, 3, true), force(2, 1, true)];
        let mut mine = vec![None, Some(Trooper::default())];
        let mut theirs = Vec::new();
        let mut pools = [
            (moo3_core::EmpireId(1), &mut mine),
            (moo3_core::EmpireId(2), &mut theirs),
        ];
        break_up_marked(&mut troops, &mut pools, &mut Vec::new());
        assert_eq!(troops, vec![force(1, 2, false)]);
        assert_eq!(mine.iter().flatten().count(), 4);
        let waiting = mine.iter().flatten().filter(|u| u.regroup == REGROUP_TURNS);
        assert_eq!(waiting.count(), 3);
        assert_eq!(theirs.len(), 1);
    }

    #[test]
    fn bombardment_strength_by_level() {
        let power = Fixed::from_ratio(379, 10).unwrap();
        assert_eq!(bombard_strength(power, 4), 37);
        assert_eq!(bombard_strength(power, 1), 9);
        assert_eq!(bombard_strength(power, 3), 27);
        assert_eq!(bombard_strength(-power, 4), 0);
    }

    #[test]
    fn bombardment_wears_troops_down() {
        use moo3_data::rules::ground::{stat, FormationSize, GroundRow, GroundTable};
        let mut tough = GroundRow::default();
        tough.stats[stat::HITS] = 3.0;
        let rules = moo3_data::rules::GroundRules {
            tables: vec![GroundTable {
                name: "UnitTypes".into(),
                rows: vec![tough],
            }],
            formations: vec![FormationSize {
                level: "Elite".into(),
                division: 1,
                corps: 2,
                army: 1,
            }],
            ..Default::default()
        };
        let force = |n| (vec![Trooper::default(); n], None);
        // 30 units of 3 hits, room for 1 x (1 + 9) = 10.
        let mut forces = vec![force(20), force(10)];
        let mut rng = GameRng::new(3);
        // Too weak to share among the regions: nothing happens.
        bombard_troops(&rules, &mut forces, 4, 3, &mut rng);
        assert_eq!(forces[0].0, vec![Trooper::default(); 20]);
        bombard_troops(&rules, &mut forces, 1, 300, &mut rng);
        let wounds: i64 = forces.iter().flat_map(|f| &f.0).map(|t| t.wounds).sum();
        let lost = 30 - forces[0].0.len() - forces[1].0.len();
        // 100 steps each losing 0.15% of what is left: about 14% of 90
        // hits, 12, split 6 and 6.
        assert_eq!(wounds + 3 * lost as i64, 12);
        // A force keeps its last unit.
        let mut lone = vec![force(1)];
        bombard_troops(&rules, &mut lone, 1, 300, &mut rng);
        assert_eq!(lone[0].0.len(), 1);
        assert_eq!(lone[0].0[0].wounds, 0);
    }

    #[test]
    fn bombardment_kills_people() {
        let fx = Fixed::from_int;
        // Too weak for a single step.
        assert_eq!(bombard_population(fx(5), fx(10), 4), fx(5));
        // Each step loses 0.02 x 5/10 = 0.01 at first.
        let p = bombard_population(fx(5), fx(10), 5);
        assert_eq!(
            p,
            fx(5) - Fixed::parse_decimal("0.02").unwrap() * fx(5).checked_div(fx(10)).unwrap()
        );
        let long = bombard_population(fx(5), fx(10), 500);
        assert!(long < fx(5) && long > fx(4), "{long}");
        // Remnants are wiped out.
        assert_eq!(
            bombard_population(Fixed::from_ratio(1, 100).unwrap(), fx(10), 5),
            Fixed::ZERO
        );
    }

    #[test]
    fn nothing_known_builds_nothing() {
        assert!(troop_mix(&RATIOS, |_| false)
            .iter()
            .all(|&s| s == Fixed::ZERO));
    }

    #[test]
    fn battle_collateral_follows_the_shots_and_specials() {
        // Setting 0 (the default): two thirds, truncated.
        assert_eq!(battle_collateral(10, 0, [false; 3]), 6);
        assert_eq!(battle_collateral(10, 1, [false; 3]), 10);
        assert_eq!(battle_collateral(10, 2, [false; 3]), 15);
        // Each special attack in play: half as much again.
        assert_eq!(battle_collateral(10, 1, [true, false, true]), 22);
        assert_eq!(battle_collateral(12, 0, [true; 3]), 27);
        assert_eq!(battle_collateral(0, 2, [true; 3]), 0);
    }
}

#[cfg(test)]
mod upkeep_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use moo3_data::modifier::{Modifier, Op, Value};
    use moo3_data::rules::tech::{TechApplication, TechTree};

    fn tech(id: &str, class: &str, values: &[(&str, Op, f64)]) -> TechApplication {
        TechApplication {
            name: id.into(),
            string_key: String::new(),
            description_key: String::new(),
            type_id: id.into(),
            class: class.into(),
            sort_tags: Vec::new(),
            requires: Vec::new(),
            global_modifiers: Vec::new(),
            icon: String::new(),
            values: values
                .iter()
                .map(|&(tag, op, v)| Modifier {
                    tag: tag.into(),
                    op,
                    value: Value::Number(v),
                })
                .collect(),
        }
    }

    fn tree(applications: Vec<TechApplication>) -> TechTree {
        TechTree {
            schools: Vec::new(),
            fields: Vec::new(),
            applications,
            classes: Vec::new(),
        }
    }

    #[test]
    fn a_unit_is_priced_by_its_types_technology() {
        let prices = unit_prices(&tree(vec![
            tech(
                "Walkers",
                "PlanSecu",
                &[
                    ("InfoGrnd", Op::AtMost, 3.0),
                    ("Cost", Op::Set, 45.0),
                    ("Cost", Op::Set, 99.0),
                ],
            ),
            // Not a ground technology.
            tech(
                "Dome",
                "Building",
                &[("InfoGrnd", Op::AtMost, 1.0), ("Cost", Op::Set, 70.0)],
            ),
            // No cost of its own.
            tech("Scouts", "PlanSecu", &[("InfoGrnd", Op::AtMost, 2.0)]),
            // A second technology for a type is not used.
            tech(
                "Striders",
                "PlanSecu",
                &[("InfoGrnd", Op::AtMost, 3.0), ("Cost", Op::Set, 5.0)],
            ),
            // Its value is not a type's number.
            tech(
                "Odd",
                "PlanSecu",
                &[("InfoGrnd", Op::AtMost, 4.5), ("Cost", Op::Set, 60.0)],
            ),
            // No such type.
            tech(
                "Far",
                "PlanSecu",
                &[("InfoGrnd", Op::AtMost, 40.0), ("Cost", Op::Set, 60.0)],
            ),
        ]));
        for (k, p) in prices.iter().enumerate() {
            let want = if k == unit::ARMOR { 45 } else { UNIT_PRICE };
            assert_eq!(*p, Fixed::from_int(want), "type {k}");
        }
    }

    fn rates() -> [Fixed; 10] {
        let mut r = [Fixed::ZERO; 10];
        // Reserve, divisions, corps, armies.
        r[4] = Fixed::from_ratio(1, 4).unwrap();
        r[5] = Fixed::from_ratio(1, 2).unwrap();
        r[6] = Fixed::from_ratio(1, 8).unwrap();
        r[7] = Fixed::ONE;
        r
    }

    fn force(kind: u8, types: &[usize]) -> GroundForce {
        GroundForce {
            empire: moo3_core::EmpireId(1),
            units: types
                .iter()
                .map(|&k| Trooper {
                    rows: UnitRows {
                        kind: k,
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .collect(),
            breaking: false,
            name: String::new(),
            kind,
            formed: None,
            fought: false,
        }
    }

    #[test]
    fn units_pay_their_formations_rate() {
        let mut prices = [Fixed::from_int(UNIT_PRICE); unit::COUNT];
        prices[unit::ARMOR] = Fixed::from_int(40);
        let pool = force(0, &[unit::INFANTRY, unit::ARMOR]).units;
        let pool: Vec<Option<Trooper>> = vec![Some(pool[0]), None, Some(pool[1])];
        // The pool: (10 + 40) / 4 = 12.5, truncated once at the end.
        assert_eq!(upkeep(&rates(), &prices, &pool, std::iter::empty()), 12);
        let forces = [
            // A division: (10 + 40) / 2 = 25.
            force(0, &[unit::INFANTRY, unit::ARMOR]),
            // A corps: 40 / 8 = 5.
            force(1, &[unit::ARMOR]),
            // An army: 10 + 10 = 20.
            force(2, &[unit::INFANTRY, unit::MARINE]),
            // Any other kind pays the reserve rate: 10 / 4 = 2.5.
            force(9, &[unit::INFANTRY]),
        ];
        assert_eq!(upkeep(&rates(), &prices, &[], forces.iter()), 52);
        // The halves add up before the sum is truncated.
        assert_eq!(upkeep(&rates(), &prices, &pool, forces.iter()), 65);
        // A type past the table is priced as one without a technology.
        let odd = [force(2, &[99])];
        assert_eq!(upkeep(&rates(), &prices, &[], odd.iter()), UNIT_PRICE);
    }

    #[test]
    fn a_forces_kind_is_hashed_only_when_set() {
        let hash = |f: &GroundForce| {
            let mut h = moo3_core::StateHasher::new();
            h.value(f);
            h.finish()
        };
        let plain = force(0, &[unit::INFANTRY]);
        assert_ne!(hash(&plain), hash(&force(2, &[unit::INFANTRY])));
        assert_ne!(
            hash(&force(1, &[unit::INFANTRY])),
            hash(&force(2, &[unit::INFANTRY]))
        );
    }
}
