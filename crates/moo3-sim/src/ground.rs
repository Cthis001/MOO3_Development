//! Ground forces (plan 5.2). So far: which troops an empire builds.
//!
//! See `docs/reverse-engineering/ground-combat.md`.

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
    if entries.is_empty() {
        return None;
    }
    let sq = |w: i64| if w < 1 { 0 } else { w * w };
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
    let roll = rng.range_i64(0, sum);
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gear {
    pub armor_level: usize,
    pub armor_material: usize,
    pub shield: usize,
    pub weapon: usize,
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
}

/// The surrender plans (`A_S`, `D_S`): no rounds are fought.
pub const ATTACKER_SURRENDERS: usize = 1;
pub const DEFENDER_SURRENDERS: usize = 24;

/// How a ground battle opens (`0x597620`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
/// and the defender's (23 to 45). `extra` is each side's flag at
/// `+0x260` / `+0x264` (not decoded; 1 adds a round). Rounds are both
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

/// Region unrest state 4: in revolt (see [`crate::system::Region`]).
const REVOLT: u8 = 4;

/// How many militia units a planet raises when it is invaded
/// (`0x596a40`): one for each of its owner's settled regions that is not
/// in revolt.
///
/// The original asks each region for its ` Militia` modifiers
/// (`0x6c0160`: the region's, then its race's, then the planet's) and
/// multiplies the `*` and `/` ones from 1 (`0x418440`), rounded. No
/// shipped table has such a modifier, so each region gives one. A region
/// counts when its owner is the planet's (here: it has population) and it
/// has a place on the planet map.
pub fn militia(planet: &crate::system::Planet) -> usize {
    if planet.owner.is_none() {
        return 0;
    }
    planet
        .body
        .regions
        .iter()
        .filter(|r| r.population > Fixed::ZERO && r.unrest_state != REVOLT)
        .count()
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

    const RATIOS: [f64; unit::COUNT] = [10.0, 20.0, 30.0, 40.0, 50.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0];

    fn half() -> Fixed {
        Fixed::from_ratio(1, 2).unwrap()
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
            terrain: 0,
            ecosystem: 0,
            population: Fixed::ZERO,
            areas: Default::default(),
            unrest: Fixed::ZERO,
            unrest_state: 0,
        };
        let mut p = Planet {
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
                regions: vec![region; 4],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            owner: None,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            ship_queue: Vec::new(),
            scans: Vec::new(),
        };
        assert_eq!(militia(&p), 0);
        p.owner = Some(moo3_core::EmpireId(1));
        for r in &mut p.body.regions[..3] {
            r.population = Fixed::ONE;
        }
        p.body.regions[1].unrest_state = REVOLT;
        // Subjugated regions still raise militia.
        p.body.regions[2].unrest_state = 5;
        assert_eq!(militia(&p), 2);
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

    #[test]
    fn nothing_known_builds_nothing() {
        assert!(troop_mix(&RATIOS, |_| false)
            .iter()
            .all(|&s| s == Fixed::ZERO));
    }
}
