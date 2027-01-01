//! Application projects: the individual technologies an empire researches
//! once its fields are far enough along.
//!
//! See `docs/reverse-engineering/research.md` ("Application projects"). At
//! game start every empire gets its own tech tree (`0x55a720`): some
//! technologies are left out of it at random, and the first field level each
//! one needs moves by up to a level. A project opens when its fields come
//! within reach (`0x55b800`, `0x55ba30`), is funded in full as soon as its
//! fields are there, and gains a fixed share of its cost each turn
//! (`0x55e740`), whatever the empire's research points.

use moo3_core::{Fixed, GameRng, StableHash, StateHasher};

use crate::edition::Edition;
use crate::research::{level_cost, ResearchRules};

/// How many levels short of the first field level a project may be and
/// still be shown (`0x55ba30(empire, 5)`).
const ALLOWANCE: i64 = 5;

/// Funding levels, as a percentage of the full rate (`0x90e1a8`): none,
/// cancelled, 1/4, 1/2, 3/4, full, crash.
pub const FUNDING_PERCENT: [i64; 7] = [0, 0, 25, 50, 75, 100, 125];

/// Full funding (`Fundlevel` row `Full`).
pub const FULL: u8 = 5;

/// A field level a technology needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirement {
    /// Index into [`ResearchRules::fields`]; `None` when no field has that
    /// id. `antaran` marks the id `Antar`.
    pub field: Option<usize>,
    pub antaran: bool,
    pub level: u8,
}

/// A technology (`TechApplications`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppRule {
    /// `Type_ID`.
    pub id: String,
    /// `KEEPTHIS` in its sort tags: in every empire's tree.
    pub keep: bool,
    /// `HIDETHIS` in its sort tags: the Technology screen never lists it
    /// (`0x457cfe`, `0x45af06`).
    pub hidden: bool,
    /// One of the five Antaran technologies `AntarX01` to `AntarX05`, which
    /// gain a third of the usual share a turn.
    pub antaran_x: bool,
    pub requires: Vec<Requirement>,
    /// What knowing it gives the empire (`0x55ec90`): an `Achieve`
    /// technology's `Tag_Values`, less its `Cost`, `MinTurn`, `Employee`
    /// and `CollatSz`/`CollatDs`/`CollatCl`; any other technology's
    /// `Global_Tags`.
    pub effects: Vec<crate::modifiers::Entry>,
    /// The item's own `Cost` and `MinTurn` values, what building one
    /// takes (`0x664a70` reads them for anything that is not a ship).
    pub cost: Option<Fixed>,
    pub min_turns: Option<Fixed>,
    /// Its `Hull_Bld+=` values above 0, each rounded, added up: how much
    /// larger the hulls the empire can build once it knows it (`0x6765f0`).
    pub hull_bld: i64,
    /// Its row's class in `ApplicationsClasses` (`Type`, such as
    /// `ShWepSys`).
    pub class: String,
    /// The weapon it is, or the one it changes: the first `InfoWeap` value
    /// of a `ShWepSys` or `ShWepMod` technology. `None` for -1 as for none.
    pub weapon: Option<Fixed>,
    /// What the weapon or warhead row its `InfoWeap` or `InfoMisl` value
    /// names has for the stats the military asks research for
    /// ([`ResearchRules::name_stats`]).
    pub named: Vec<crate::modifiers::Entry>,
    /// The ground equipment knowing it gives: its `InfoGd..` values, never
    /// for an `Achieve` technology.
    pub gear: crate::ground::Gear,
    /// All of its own `Tag_Values`: what a building of it puts on the list
    /// it is placed on (`tBuildingBase` slot 2).
    pub values: Vec<crate::modifiers::Entry>,
    /// Where a building of it goes and what that needs.
    pub building: crate::planet_buildings::BuildingRule,
}

/// A technology learned: its effects are the empire's ([`add_effects`]), its
/// kind of ship part is one to redesign for, and it raises the record of ground
/// equipment where one is kept.
pub(crate) fn learn(rules: &ResearchRules, research: &mut crate::research::Research, app: usize) {
    // `0x55f3fa`: a ship part class goes on the list the AI's designers
    // read (`+0x274`), here kept as the groups of missions it marks.
    if let Some(g) = crate::designer::refit_group(&rules.applications[app].class) {
        if !research.refits.contains(&g) {
            research.refits.push(g);
        }
    }
    add_effects(rules, &mut research.effects, app);
    if let Some(gear) = &mut research.own_gear {
        *gear = gear.best(rules.applications[app].gear);
    }
}

/// Add a known technology's effects to the empire's (`0x55ec90`). An `=`
/// effect meeting an `=` of the same tag keeps the better of the two (the
/// higher, unless `Modifiers.txt` says lower is better) instead of being
/// added.
fn add_effects(rules: &ResearchRules, effects: &mut crate::modifiers::Modifiers, app: usize) {
    use crate::modifiers::Combine;
    for e in &rules.applications[app].effects {
        if e.op == Combine::Set {
            let higher = !rules.lower_better.contains(&e.tag);
            let mut all = effects.0.iter_mut();
            if let Some(old) = all.find(|o| o.tag == e.tag && o.op == Combine::Set) {
                if (higher && e.value > old.value) || (!higher && e.value < old.value) {
                    old.value = e.value;
                }
                continue;
            }
        }
        effects.0.push(*e);
    }
}

/// What all the technologies known give an empire, in the table's order.
pub(crate) fn effects_of_known(
    rules: &ResearchRules,
    research: &crate::research::Research,
) -> crate::modifiers::Modifiers {
    let mut effects = crate::modifiers::Modifiers::default();
    for (i, app) in research.apps.iter().enumerate() {
        if app.project.is_some_and(|p| p.state == state::COMPLETE) {
            add_effects(rules, &mut effects, i);
        }
    }
    effects
}

/// Where a project stands (`+0x58`).
pub mod state {
    /// Not in the tree: as one of the five Antaran technologies is left to an
    /// empire that broke away from the New Orions.
    pub const NONE: u8 = 0;
    /// Shown, but its fields are not there yet.
    pub const VISIBLE: u8 = 1;
    /// Its fields are there: being researched.
    pub const AVAILABLE: u8 = 2;
    /// Known.
    pub const COMPLETE: u8 = 3;
}

/// One empire's project for a technology (`tApplicationResearchProgress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Project {
    /// See [`state`].
    pub state: u8,
    /// Points to complete (`+08`).
    pub cost: i64,
    /// Share of the cost gained each turn at full funding, in percent
    /// (`+0c`).
    pub percent: i64,
    /// Points a turn at full funding (`+10`).
    pub full_rate: i64,
    /// Funding level, by [`FUNDING_PERCENT`] (`+14`).
    pub funding: u8,
    /// Points a turn at the current funding (`+18`).
    pub rate: i64,
    /// Points so far (`+1c`).
    pub points: i64,
    /// Turns researched (`+3c`).
    pub turns: u32,
    /// The roll (1 to 100) that decides when an overrun can happen (`+28`).
    pub overrun_roll: i64,
    /// Points the overruns have added to the cost (`+20`).
    pub overrun_total: i64,
    /// Overruns so far (`+24`).
    pub overruns: u32,
    /// Whether the last overrun was a discovery (`+40`).
    pub discovered: bool,
    /// Whether it ran over in the last turn it was worked on, discovered
    /// or not: the technology screen tells it either way (`0x4588f0`).
    pub late: bool,
    /// A roll made with the project and kept for life (`+48`), which only
    /// [`Project::turns_left`] reads. No rule does, so it is not in the
    /// state hash.
    pub slack: i64,
}

impl Project {
    /// The turns the original says it still needs (`0x560c50`), at least 1;
    /// 1,000 for one with no money. That is what is left over the share of
    /// the cost a turn, plus its [`slack`](Self::slack) less 3, rounded up:
    /// up to 9 turns too many or 2 too few. Version 1.3 leaves the slack out.
    pub fn turns_left(&self, edition: Edition) -> i64 {
        // `0x90e1a8`; none and cancelled leave the 1,000.
        let funded = FUNDING_PERCENT[usize::from(self.funding.min(6))];
        let share = i128::from(self.cost) * i128::from(self.percent) * i128::from(funded);
        if self.funding < 2 || share <= 0 {
            return 1000;
        }
        // Fixed point there: the quotient is cut to 1/65536.
        let left = (i128::from(self.cost - self.points) * 10_000 * 65_536 / share) as i64;
        let slack = if edition.is_original() {
            self.slack - 3
        } else {
            0
        };
        ceil(Fixed::from_raw(left) + Fixed::from_int(slack)).max(1)
    }
}

/// The roll that a new project's [`Project::slack`] is (`0x55e400`): 1 to 12,
/// the most of it less by half the ability of the empire's research leader
/// (its job `0x21`; 0 with nobody there). The original takes it from the
/// game's dice; here it is taken beside them.
fn slack_roll(leader: u8, rng: &GameRng) -> i64 {
    rng.aside(1, 13 - i64::from(leader / 2))
}

/// What an empire brings to its overrun, discovery and bonus scores: its
/// seed slot, its slave oppression (empire `+0x204`) and its `TechOver`,
/// `TechDisc` and `TechPosO` modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Scores {
    pub seed: u64,
    /// Our empire index.
    pub empire: u32,
    pub slave_oppression: i64,
    pub over: Fixed,
    pub disc: Fixed,
    pub pos: Fixed,
    /// The ability of its research leader
    /// ([`crate::leaders::Jobs::research_ability`]), for [`Project::slack`].
    pub leader: u8,
    /// The version played, for the turns an overrun is told with
    /// ([`Project::turns_left`]).
    pub edition: Edition,
    /// An earlier build's rule: a killed project is not rolled again
    /// ([`crate::state::PastRules`]).
    pub killed_keeps: bool,
}

/// One technology in one empire's tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct App {
    /// Whether the empire can ever research it (bit of `+0x1e8`).
    pub in_tree: bool,
    /// The empire's own first field level (its copy of the requirement
    /// list, `+0x50 + empire x 12`).
    pub first_level: u8,
    pub project: Option<Project>,
}

impl StableHash for App {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.bool(self.in_tree);
        h.u8(self.first_level);
        match &self.project {
            None => h.bool(false),
            Some(p) => {
                h.bool(true);
                h.u8(p.state);
                h.i64(p.cost);
                h.i64(p.percent);
                h.i64(p.full_rate);
                h.u8(p.funding);
                h.i64(p.rate);
                h.i64(p.points);
                h.u32(p.turns);
                h.i64(p.overrun_roll);
                h.i64(p.overrun_total);
                h.u32(p.overruns);
                h.bool(p.discovered);
                h.bool(p.late);
            }
        }
    }
}

/// Every empire's tech tree at game start (`0x55a720`). `chances[e]` is
/// empire `e`'s chance in percent that a technology is in its tree: the
/// race's `Techs` plus its `TechKnow` modifiers. Our empire `e` is the
/// original's slot `e`. Slot 0 is the New Orions, who have every technology in
/// their tree without a roll.
pub fn trees(rules: &ResearchRules, chances: &[Fixed], rng: &mut GameRng) -> Vec<Vec<App>> {
    let n = chances.len();
    let mut out: Vec<Vec<App>> = (0..n)
        .map(|_| {
            rules
                .applications
                .iter()
                .map(|a| App {
                    in_tree: true,
                    first_level: a.requires.first().map_or(0, |r| r.level),
                    project: None,
                })
                .collect()
        })
        .collect();
    // Which technologies each empire may get: a d100 under its chance.
    for (i, app) in rules.applications.iter().enumerate() {
        if app.keep {
            continue;
        }
        for (e, chance) in chances.iter().enumerate().skip(1) {
            let roll = rng.range_i64(1, 101);
            out[e][i].in_tree = Fixed::from_int(roll) < *chance;
        }
    }
    // A weapon modification leaves the tree of an empire that cannot get
    // the weapon it changes, even one that is in every tree.
    for (i, app) in rules.applications.iter().enumerate() {
        let Some(weapon) = app.weapon.filter(|_| app.class == "ShWepMod") else {
            continue;
        };
        if app.requires.is_empty() {
            continue;
        }
        // The New Orions' slot is not looked at.
        for tree in out.iter_mut().skip(1) {
            let has = rules
                .applications
                .iter()
                .zip(tree.iter())
                .any(|(a, t)| t.in_tree && a.class == "ShWepSys" && a.weapon == Some(weapon));
            if !has {
                tree[i].in_tree = false;
            }
        }
    }
    // The first field level moves by -1 to +1 for each of the 32 slots,
    // when any level is above 0. Levels stay at 0 or more, and at most 50
    // unless they are 80 or more (markers, never reached).
    for (i, app) in rules.applications.iter().enumerate() {
        let Some(first) = app.requires.first() else {
            continue;
        };
        if app.requires.iter().all(|r| r.level == 0) {
            continue;
        }
        for slot in 0..crate::empire::MAX_EMPIRES {
            let mut v = i64::from(first.level) + rng.range_i64(1, 4) - 2;
            v = v.max(0);
            if v < 80 {
                v = v.min(50);
            }
            if let Some(row) = out.get_mut(slot) {
                row[i].first_level = v as u8;
            }
        }
    }
    out
}

/// Points a project costs (`0x55b2b0`): each required field level's cost
/// (`0x55b4b0`) times the primary share for the first and the secondary
/// share for the rest, 100 for a missing `Antar` field, rounded up.
pub fn project_cost(rules: &ResearchRules, app: &AppRule, first_level: u8) -> i64 {
    let mut total = Fixed::ZERO;
    for (k, r) in app.requires.iter().enumerate() {
        let level = if k == 0 { first_level } else { r.level };
        match r.field {
            None if r.antaran => total += Fixed::from_int(100),
            None => {}
            Some(f) => {
                let share = if k == 0 {
                    rules.tables.primary_field_cost
                } else {
                    rules.tables.secondary_field_cost
                };
                total += Fixed::from_int(level_cost(&rules.fields[f], level)) * share;
            }
        }
    }
    ceil(total)
}

/// `0x6f3bb0`: the whole part, plus one when there is any fraction.
pub(crate) fn ceil(v: Fixed) -> i64 {
    let whole = v.raw() >> 16;
    if v.raw() & 0xffff != 0 {
        whole + 1
    } else {
        whole
    }
}

/// `0x55fd50`: points a turn at a funding level.
fn rate(cost: i64, percent: i64, funding: u8) -> i64 {
    let pct = FUNDING_PERCENT[usize::from(funding.min(6))];
    // Unsigned 32-bit arithmetic in the original.
    let v = (cost as u32)
        .wrapping_mul(percent as u32)
        .wrapping_mul(pct as u32)
        / 10_000;
    i64::from(v)
}

/// The share of its cost a project takes a turn, in percent.
fn share_roll(rules: &ResearchRules, app: &AppRule, rng: &mut GameRng) -> i64 {
    let lo = (rules.tables.percent_per_turn.0 * Fixed::from_int(100)).trunc();
    let hi = (rules.tables.percent_per_turn.1 * Fixed::from_int(100)).trunc();
    let percent = rng.range_i64(lo, hi + 1);
    if app.antaran_x {
        percent / 3
    } else {
        percent
    }
}

impl Project {
    /// A new project (`0x55e400`): its cost, and rolls for its share a turn
    /// and its overrun point, and one for the turns it is said to need.
    fn new(
        rules: &ResearchRules,
        app: &AppRule,
        first_level: u8,
        leader: u8,
        rng: &mut GameRng,
    ) -> Self {
        let slack = slack_roll(leader, rng);
        let cost = project_cost(rules, app, first_level);
        let percent = share_roll(rules, app, rng);
        let overrun_roll = rng.range_i64(1, 101);
        Self {
            state: 0,
            cost,
            percent,
            full_rate: (cost as u32).wrapping_mul(percent as u32) as i64 / 100,
            funding: 0,
            rate: 0,
            points: 0,
            turns: 0,
            overrun_roll,
            overrun_total: 0,
            overruns: 0,
            discovered: false,
            late: false,
            slack,
        }
    }

    /// Set the funding level (`0x55fba0`), up to crash (6). Starting from 0
    /// recomputes the full rate.
    pub fn fund(&mut self, level: u8) {
        let level = level.min(6);
        if level == self.funding {
            return;
        }
        match level {
            // See [`Project::kill`] for what else happens after an overrun.
            0 => {
                self.funding = 0;
                self.rate = 0;
                self.points = 0;
                self.overrun_total = 0;
                self.turns = 0;
            }
            1 => {
                self.funding = 1;
                self.rate = 0;
            }
            _ => {
                if self.funding == 0 {
                    self.full_rate =
                        (self.cost as u32).wrapping_mul(self.percent as u32) as i64 / 100;
                }
                self.funding = level;
                self.rate = rate(self.cost, self.percent, level);
            }
        }
    }

    /// Funding level 0 (`0x55fe20`): everything it had goes. After an
    /// overrun it starts anew, too: the cost of a new project, a new share a
    /// turn and a new overrun roll. Nothing is rolled without one.
    pub fn kill(&mut self, rules: &ResearchRules, i: usize, first_level: u8, rng: &mut GameRng) {
        if self.funding == 0 {
            return;
        }
        self.fund(0);
        if self.overruns == 0 {
            return;
        }
        let Some(app) = rules.applications.get(i) else {
            return;
        };
        self.cost = project_cost(rules, app, first_level);
        self.percent = share_roll(rules, app, rng);
        self.full_rate = (self.cost as u32).wrapping_mul(self.percent as u32) as i64 / 100;
        self.overrun_roll = rng.range_i64(1, 101);
        self.overruns = 0;
    }

    /// Mark it known (the end of `0x55ec90`).
    fn complete(&mut self) {
        self.rate = 0;
        self.full_rate = 0;
        self.funding = 0;
        self.state = state::COMPLETE;
    }
}

/// Where a technology stands for an empire (`0x55b800`): 3 when it needs no
/// field level, 2 when the fields are there, 1 when only the first field
/// level is short and by no more than [`ALLOWANCE`], else 0. A project
/// already available or complete keeps its state.
pub fn status(rules: &ResearchRules, research: &crate::research::Research, app: usize) -> u8 {
    status_with(rules, research, app, ALLOWANCE)
}

/// [`status`] with another allowance for the first field.
pub fn status_with(
    rules: &ResearchRules,
    research: &crate::research::Research,
    app: usize,
    allowance: i64,
) -> u8 {
    let a = &research.apps[app];
    if let Some(p) = &a.project {
        if p.state == state::AVAILABLE || p.state == state::COMPLETE {
            return p.state;
        }
    }
    if !a.in_tree {
        return 0;
    }
    let (mut known, mut met, mut near) = (true, true, true);
    for (k, r) in rules.applications[app].requires.iter().enumerate() {
        // A field the empire does not have gives 0, and nobody has the
        // Antaran one. The New Orions know the five Antaran technologies
        // from the start (`0x40a780`); everyone else gets one only from an
        // artifact (`0x464d10`), which makes its project directly.
        let Some(f) = r.field.filter(|_| !r.antaran) else {
            return 0;
        };
        let level = if k == 0 { a.first_level } else { r.level };
        if level == 0 {
            continue;
        }
        known = false;
        let short = i64::from(level) - i64::from(research.fields[f].level);
        if short > 0 {
            met = false;
            if k == 0 && short > allowance {
                near = false;
            }
        }
    }
    if known {
        state::COMPLETE
    } else if met {
        state::AVAILABLE
    } else if near {
        state::VISIBLE
    } else {
        0
    }
}

/// A project's overrun score (`TechOver`, `0x560320`): the funding level's
/// `Fundlevel` overrun, slave oppression times `Oppressometer`, `Ability`
/// times 5, how far (up to 2 levels) its first and second fields are short
/// times `Overrequired` taken off, and the empire's `TechOver` modifiers.
fn tech_over(
    rules: &ResearchRules,
    research: &crate::research::Research,
    app: usize,
    funding: u8,
    scores: &Scores,
) -> i64 {
    let t = &rules.tables;
    let base = t
        .fund_overrun
        .get(usize::from(funding))
        .copied()
        .unwrap_or(0)
        + t.oppressometer[0] * scores.slave_oppression
        + t.ability[0] * 5;
    let mut v = Fixed::from_int(base);
    let reqs = &rules.applications[app].requires;
    for (k, r) in reqs.iter().take(2).enumerate() {
        let level = if k == 0 {
            research.apps[app].first_level
        } else {
            r.level
        };
        let short = match r.field {
            Some(f) if !r.antaran => {
                (i64::from(level) - i64::from(research.fields[f].level)).min(2)
            }
            _ => 0,
        };
        v -= Fixed::from_int(t.overrequired[k] * short);
    }
    (v + scores.over).trunc()
}

/// The progress past which an overrun happens (`0x560240`): the first
/// `ProjectOverrun` row whose key is above `TechOver` plus the project's
/// roll, else the last.
fn overrun_point(rules: &ResearchRules, key: i64) -> Fixed {
    let rows = &rules.tables.project_overrun;
    rows.iter()
        .find(|(k, _)| key < *k)
        .or(rows.last())
        .map_or(Fixed::ZERO, |(_, v)| *v)
}

/// An overrun (`0x55ffc0`): the cost grows by a rolled percentage, from
/// the first `OverrunAmount` row whose key is above the progress in
/// percent; the share a turn and the overrun roll are rolled again.
fn overrun(rules: &ResearchRules, app: &AppRule, p: &mut Project, pct: i64, rng: &mut GameRng) {
    let t = &rules.tables;
    let pct = pct.clamp(0, 100);
    let Some(&(_, start, end)) = t
        .overrun_amount
        .iter()
        .find(|(k, _, _)| pct < *k)
        .or(t.overrun_amount.last())
    else {
        return;
    };
    let roll = rng.range_i64(start, end + 1);
    let extra = i64::from((p.cost as u32).wrapping_mul(roll as u32) / 100);
    p.overrun_total += extra;
    p.cost += extra;
    p.overruns += 1;
    let lo = (t.percent_per_turn.0 * Fixed::from_int(100)).trunc();
    let hi = (t.percent_per_turn.1 * Fixed::from_int(100)).trunc();
    p.percent = rng.range_i64(lo, hi + 1);
    if app.antaran_x {
        p.percent /= 3;
    }
    p.full_rate = (p.cost as u32).wrapping_mul(p.percent as u32) as i64 / 100;
    p.rate = rate(p.cost, p.percent, p.funding);
    p.overrun_roll = (rng.range_i64(1, 101) - t.overruns_mod * i64::from(p.overruns)).max(0);
}

/// `d100 + TechDisc < Discovery` (`0x5601f0`, `0x560920`).
fn discovery(rules: &ResearchRules, scores: &Scores, rng: &mut GameRng) -> bool {
    let t = &rules.tables;
    let disc = (Fixed::from_int(t.ability[0] * 5 + t.oppressometer[1] * scores.slave_oppression)
        + scores.disc)
        .trunc();
    rng.range_i64(1, 101) + disc < t.discovery
}

/// `trunc(v x m / 10)` the way `0x55ec90` splits points between fields.
fn tenths(v: i64, m: i64) -> i64 {
    Fixed::from_raw((Fixed::from_int(v) * Fixed::from_int(m)).raw() / 10).trunc()
}

/// The points a completed project passes to its fields (`0x55ec90`), only
/// after an overrun: a bonus share of the overrun total, and the points
/// over the cost. With two or more fields, `min(d10, d10)` tenths of the
/// bonus go to the first field and the rest to the second, and the same
/// for the points over, the other way round. The rolls come from a
/// generator seeded the same for the empire every time.
fn bonus(rules: &ResearchRules, p: &Project, two: bool, scores: &Scores) -> (i64, i64) {
    if p.overrun_total == 0 {
        return (0, 0);
    }
    let t = &rules.tables;
    let mut rng = GameRng::stream(
        scores.seed,
        &[
            0,
            crate::state::streams::ECONOMY,
            2,
            u64::from(scores.empire),
        ],
    );
    let roll = rng.range_i64(1, 101);
    let pos = (Fixed::from_int(t.ability[1] * 5 + t.oppressometer[2] * scores.slave_oppression)
        + scores.pos)
        .trunc();
    let key = (((roll + pos) as i32).wrapping_mul(p.overrun_total as i32) / 100).max(0);
    let row = t.overrun_bonus.iter().find(|(k, _)| i64::from(key) < *k);
    let amount = match (row, t.overrun_bonus.get(1)) {
        (Some((_, a)), _) => Some(*a),
        (None, Some((_, a))) => Some(*a),
        _ => None,
    };
    let total = amount.map_or(0, |a| {
        Fixed::from_raw(a.raw().saturating_mul(p.overrun_total)).trunc()
    });
    let (mut first, mut second) = if two {
        let m = rng.range_i64(1, 11).min(rng.range_i64(1, 11));
        let x = tenths(total, m);
        (x, total - x)
    } else {
        (total, 0)
    };
    let over = p.points - p.cost;
    if two {
        let m = rng.range_i64(1, 11).min(rng.range_i64(1, 11));
        let y = tenths(over, m);
        first += over - y;
        second += y;
    } else {
        first += over;
    }
    (first, second)
}

/// What a project's step tells its empire (`0x55e910`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// In sight, not yet researchable.
    Visible,
    /// Ready to research.
    Available,
    /// Not finished but at 90% of its cost or more
    /// (`cost * 9 / 10 <= points < cost`, unsigned), told every turn it
    /// stays there.
    Prototype,
    /// It overran, with the turns it still needs, 0 when it finished all
    /// the same ([`Project::turns_left`]).
    Overrun(i64),
    Complete,
    /// Done, and its overrun gave its first field points.
    PositiveOverrun,
}

impl Told {
    /// Its report to `empire` about technology `app`.
    pub fn report(
        self,
        rules: &ResearchRules,
        empire: moo3_core::EmpireId,
        app: usize,
    ) -> Option<crate::reports::Report> {
        use crate::reports::{kind, Report, Value};
        let kind = match self {
            Self::Visible => kind::TECH_VISIBLE,
            Self::Available => kind::TECH_AVAILABLE,
            Self::Prototype => kind::TECH_PROTOTYPE,
            Self::Overrun(_) => kind::TECH_OVERRUN,
            Self::Complete => kind::TECH_COMPLETE,
            Self::PositiveOverrun => kind::TECH_POSITIVE_OVERRUN,
        };
        let id = rules.applications.get(app)?.id.clone();
        let mut r = Report::new(empire, kind).value1(Value::Tech(id));
        if let Self::Overrun(turns) = self {
            r.value2 = Some(Value::Number(turns));
        }
        Some(r)
    }
}

/// One turn of every funded project (`0x55e740`), then new projects
/// (`0x55ba30`). What each tells goes on `told`, with its technology's
/// index. An overrun is listed only when it was a discovery (`+40`,
/// `0x55e910`'s last argument).
pub fn turn(
    rules: &ResearchRules,
    research: &mut crate::research::Research,
    scores: &Scores,
    rng: &mut GameRng,
    told: &mut Vec<(usize, Told)>,
) {
    for i in 0..research.apps.len() {
        let Some(mut p) = research.apps[i].project else {
            continue;
        };
        if p.funding == 0 {
            continue;
        }
        if p.funding == 1 {
            if scores.killed_keeps {
                p.fund(0);
            } else {
                p.kill(rules, i, research.apps[i].first_level, rng);
            }
        }
        if p.cost == 0 || p.rate == 0 {
            research.apps[i].project = Some(p);
            continue;
        }
        p.turns += 1;
        p.points += p.rate;
        p.late = false;
        let point = overrun_point(
            rules,
            tech_over(rules, research, i, p.funding, scores) + p.overrun_roll,
        );
        let progress = Fixed::from_raw((p.points << 16) / p.cost);
        let mut late = false;
        if progress > point && point > Fixed::ZERO {
            let pct = (progress * Fixed::from_int(100)).trunc();
            overrun(rules, &rules.applications[i], &mut p, pct, rng);
            p.discovered = discovery(rules, scores, rng);
            p.late = true;
            late = p.discovered;
        }
        if p.points >= p.cost {
            told.push((i, finish(rules, research, i, p, scores)));
            if late {
                told.push((i, Told::Overrun(0)));
            }
            continue;
        }
        if late {
            told.push((i, Told::Overrun(p.turns_left(scores.edition))));
        }
        if (p.cost * 9) / 10 <= p.points {
            told.push((i, Told::Prototype));
        }
        research.apps[i].project = Some(p);
    }
    open(rules, research, scores.leader, rng, told);
}

/// Completion (`0x55ec90`): the bonus to the fields if it overran, then
/// the technology is known and its effects learned.
fn finish(
    rules: &ResearchRules,
    research: &mut crate::research::Research,
    i: usize,
    mut p: Project,
    scores: &Scores,
) -> Told {
    let reqs = &rules.applications[i].requires;
    // `0x55ee4d`: the first required field's highest level needed.
    if let Some(r) = reqs.first().filter(|r| !r.antaran) {
        if let Some(f) = r.field.and_then(|f| research.fields.get_mut(f)) {
            f.highest = f.highest.max(r.level);
        }
    }
    let (first, second) = bonus(rules, &p, reqs.len() >= 2, scores);
    for (r, pts) in reqs.iter().zip([first, second]) {
        if let (Some(f), false) = (r.field, r.antaran) {
            if pts != 0 {
                research.fields[f].points += pts;
            }
        }
    }
    p.complete();
    research.apps[i].project = Some(p);
    learn(rules, research, i);
    if first == 0 {
        Told::Complete
    } else {
        Told::PositiveOverrun
    }
}

/// The projects (by technology, in order) shown or being researched and
/// not known yet, judged with `allowance` (`0x55bd10`, which random events
/// call with 5 and 1).
pub fn within_reach(
    rules: &ResearchRules,
    research: &crate::research::Research,
    allowance: i64,
) -> Vec<usize> {
    (0..rules.applications.len().min(research.apps.len()))
        .filter(|&i| {
            matches!(
                status_with(rules, research, i, allowance),
                state::VISIBLE | state::AVAILABLE
            ) && research.apps[i]
                .project
                .is_some_and(|p| p.state != state::COMPLETE)
        })
        .collect()
}

/// Finish a project at once (`0x55fdf0`: its points set to its cost,
/// then completion), as a random event's free technology does. Returns
/// what to tell, if there was a project.
pub fn complete_now(
    rules: &ResearchRules,
    research: &mut crate::research::Research,
    i: usize,
    scores: &Scores,
) -> Option<Told> {
    let mut p = research.apps.get(i).and_then(|a| a.project)?;
    p.points = p.cost;
    Some(finish(rules, research, i, p, scores))
}

/// Open a technology to research at full funding (`0x55d3c0` with state
/// 2, as an Antaran artifact does): a project is made if there is none
/// (rolling its rate and overrun point), whether or not the technology is
/// in the empire's tree. The original would also turn a known technology
/// back to state 2; here a known one stays known. Returns what to tell,
/// if it was opened.
pub fn make_available(
    rules: &ResearchRules,
    research: &mut crate::research::Research,
    i: usize,
    leader: u8,
    rng: &mut GameRng,
) -> Option<Told> {
    let (Some(rule), Some(app)) = (rules.applications.get(i), research.apps.get_mut(i)) else {
        return None;
    };
    let p = app
        .project
        .get_or_insert_with(|| Project::new(rules, rule, app.first_level, leader, rng));
    if p.state == state::AVAILABLE || p.state == state::COMPLETE {
        return None;
    }
    p.state = state::AVAILABLE;
    p.fund(FULL);
    Some(Told::Available)
}

/// Know a technology at once (`0x55d3c0` with state 3): a project is made
/// if there is none (rolling its rate and overrun point), then completed
/// with no overrun.
pub fn know(
    rules: &ResearchRules,
    research: &mut crate::research::Research,
    i: usize,
    leader: u8,
    rng: &mut GameRng,
) {
    let (Some(rule), Some(app)) = (rules.applications.get(i), research.apps.get_mut(i)) else {
        return;
    };
    let p = app
        .project
        .get_or_insert_with(|| Project::new(rules, rule, app.first_level, leader, rng));
    if p.state == state::COMPLETE {
        return;
    }
    p.points = p.cost;
    p.complete();
    learn(rules, research, i);
}

/// Sabotage (`0x55fd80`): the project costs half as much again.
pub fn sabotage(research: &mut crate::research::Research, i: usize) {
    if let Some(p) = research.apps.get_mut(i).and_then(|a| a.project.as_mut()) {
        p.cost += p.cost / 2;
    }
}

/// New and newly available projects (`0x55ba30`), in technology order. A
/// project that needs nothing is known at once; an available one is funded
/// in full. Each is told (`0x55d3c0`).
pub fn open(
    rules: &ResearchRules,
    research: &mut crate::research::Research,
    leader: u8,
    rng: &mut GameRng,
    told: &mut Vec<(usize, Told)>,
) {
    for i in 0..rules.applications.len() {
        let st = status(rules, research, i);
        let app = &mut research.apps[i];
        match &mut app.project {
            None => {
                if st == 0 {
                    continue;
                }
                let rule = &rules.applications[i];
                let mut p = Project::new(rules, rule, app.first_level, leader, rng);
                match st {
                    state::COMPLETE => {
                        p.points = p.cost;
                        p.complete();
                        app.project = Some(p);
                        learn(rules, research, i);
                        told.push((i, Told::Complete));
                        continue;
                    }
                    state::AVAILABLE => {
                        p.state = st;
                        p.fund(FULL);
                        told.push((i, Told::Available));
                    }
                    _ => {
                        p.state = st;
                        told.push((i, Told::Visible));
                    }
                }
                app.project = Some(p);
            }
            Some(p) => {
                if p.state == state::VISIBLE && st == state::AVAILABLE {
                    p.state = st;
                    p.fund(FULL);
                    told.push((i, Told::Available));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::{FieldRule, Research, SchoolRule};
    use moo3_data::rules::research::ResearchTables;

    fn rules() -> ResearchRules {
        let req = |field: usize, level: u8| Requirement {
            field: Some(field),
            antaran: false,
            level,
        };
        ResearchRules {
            antaran_opens: false,
            keys: Default::default(),
            schools: vec![SchoolRule { id: "AA".into() }],
            fields: vec![FieldRule {
                id: "Fa".into(),
                school: Some(0),
                multiplier: Fixed::from_int(10),
                base: Fixed::from_int(2),
            }],
            applications: vec![
                AppRule {
                    gear: Default::default(),
                    named: Vec::new(),
                    weapon: None,
                    id: "Start".into(),
                    keep: true,
                    hidden: false,
                    antaran_x: false,
                    requires: vec![req(0, 0)],
                    effects: Vec::new(),
                    cost: None,
                    min_turns: None,
                    hull_bld: 0,
                    class: String::new(),
                    values: Vec::new(),
                    building: Default::default(),
                },
                AppRule {
                    gear: Default::default(),
                    named: Vec::new(),
                    weapon: None,
                    id: "Next".into(),
                    keep: true,
                    hidden: false,
                    antaran_x: false,
                    requires: vec![req(0, 2)],
                    effects: Vec::new(),
                    cost: None,
                    min_turns: None,
                    hull_bld: 0,
                    class: String::new(),
                    values: Vec::new(),
                    building: Default::default(),
                },
                AppRule {
                    gear: Default::default(),
                    named: Vec::new(),
                    weapon: None,
                    id: "Far".into(),
                    keep: true,
                    hidden: false,
                    antaran_x: false,
                    requires: vec![req(0, 9)],
                    effects: Vec::new(),
                    cost: None,
                    min_turns: None,
                    hull_bld: 0,
                    class: String::new(),
                    values: Vec::new(),
                    building: Default::default(),
                },
            ],
            tables: ResearchTables {
                primary_field_cost: Fixed::from_ratio(1, 2).unwrap(),
                secondary_field_cost: Fixed::from_ratio(1, 10).unwrap(),
                percent_per_turn: (
                    Fixed::from_ratio(1, 5).unwrap(),
                    Fixed::from_ratio(1, 5).unwrap(),
                ),
                fund_overrun: vec![0; 7],
                ..Default::default()
            },
            lower_better: Default::default(),
            scales: Default::default(),
            priorities: Default::default(),
        }
    }

    #[test]
    fn an_antaran_technology_never_opens_by_itself() {
        let mut r = rules();
        // "Start" at level 0 is known from the start; needing the Antaran
        // field, which no player has, it never opens.
        let mut research = Research::new(&r);
        research.apps = vec![
            App {
                in_tree: true,
                ..App::default()
            };
            3
        ];
        assert_eq!(status(&r, &research, 0), state::COMPLETE);
        r.applications[0].antaran_x = true;
        r.applications[0].requires[0].antaran = true;
        assert_eq!(status(&r, &research, 0), 0);
    }

    #[test]
    fn cost_takes_shares_of_the_field_levels_and_rounds_up() {
        let r = rules();
        // 10 x 2^2 = 40, half of it.
        assert_eq!(project_cost(&r, &r.applications[1], 2), 20);
        let mut two = r.applications[1].clone();
        two.requires.push(Requirement {
            field: Some(0),
            antaran: false,
            level: 1,
        });
        // 20 + 10 x 2 x 0.1 (0.1 is 6553/65536, so just under 2: rounds up).
        assert_eq!(project_cost(&r, &two, 2), 22);
        two.requires.push(Requirement {
            field: None,
            antaran: true,
            level: 3,
        });
        assert_eq!(project_cost(&r, &two, 2), 122);
    }

    #[test]
    fn rate_is_integer_percent_of_cost() {
        assert_eq!(rate(200, 13, FULL), 26);
        assert_eq!(rate(200, 13, 2), 6);
        assert_eq!(rate(200, 13, 6), 32);
    }

    #[test]
    fn trees_roll_in_order_and_clamp_levels() {
        let mut r = rules();
        r.applications[1].keep = false;
        let mut rng = GameRng::stream(1, &[1]);
        let chances = [Fixed::ZERO, Fixed::from_int(101), Fixed::ZERO];
        let t = trees(&r, &chances, &mut rng);
        // Chance 101 always passes, 0 never does; kept ones always in. The
        // New Orions do not roll.
        assert!(t[0][1].in_tree && t[1][1].in_tree && !t[2][1].in_tree);
        assert!(t[2][0].in_tree && t[2][2].in_tree);
        // Needs no level: never moved.
        assert_eq!(t[0][0].first_level, 0);
        for tree in &t {
            assert!((1..=3).contains(&tree[1].first_level));
            assert!((8..=10).contains(&tree[2].first_level));
        }
    }

    #[test]
    fn a_weapon_modification_needs_its_weapon_in_the_tree() {
        let mut r = rules();
        for (app, class, weapon) in [(0, "ShWepSys", 4), (1, "ShWepMod", 4), (2, "ShWepMod", 5)] {
            r.applications[app].class = class.into();
            r.applications[app].weapon = Some(Fixed::from_int(weapon));
            r.applications[app].keep = app != 0;
        }
        let mut rng = GameRng::stream(1, &[1]);
        let all = Fixed::from_int(101);
        let t = trees(&r, &[Fixed::ZERO, all, Fixed::ZERO], &mut rng);
        let inside = |e: usize| [0, 1, 2].map(|i| t[e][i].in_tree);
        // The first empire has weapon 4 and its modification; nobody has
        // weapon 5. The second has no weapon at all.
        assert_eq!(inside(1), [true, true, false]);
        assert_eq!(inside(2), [false; 3]);
    }

    #[test]
    fn projects_open_get_funded_and_complete() {
        let r = rules();
        let mut res = Research::new(&r);
        res.apps = vec![
            App {
                in_tree: true,
                first_level: 0,
                project: None,
            },
            App {
                in_tree: true,
                first_level: 2,
                project: None,
            },
            App {
                in_tree: true,
                first_level: 9,
                project: None,
            },
        ];
        let mut rng = GameRng::stream(1, &[2]);
        open(&r, &mut res, 0, &mut rng, &mut Vec::new());
        // Needs nothing: known at once.
        assert_eq!(res.apps[0].project.unwrap().state, state::COMPLETE);
        // Field level 1, needs 2: one short, shown.
        let p = res.apps[1].project.unwrap();
        // 0.2 is just under 13107/65536, so the share rolls 19.
        assert_eq!(
            (p.state, p.funding, p.cost, p.percent),
            (state::VISIBLE, 0, 20, 19)
        );
        // Eight short: not shown.
        assert!(res.apps[2].project.is_none());
        res.fields[0].level = 2;
        let mut told = Vec::new();
        turn(&r, &mut res, &Scores::default(), &mut rng, &mut told);
        assert_eq!(told, [(1, Told::Available)]);
        let p = res.apps[1].project.unwrap();
        // 20 x 19 x 100 / 10000 = 3.8, cut to 3.
        assert_eq!((p.state, p.funding, p.rate), (state::AVAILABLE, FULL, 3));
        // Under 90% of the cost (18 of 20) no prototype is told; at 18,
        // not yet done, it is (`TechPrototype`, `0x55e740`).
        told.clear();
        for _ in 0..5 {
            turn(&r, &mut res, &Scores::default(), &mut rng, &mut told);
        }
        assert!(told.is_empty());
        turn(&r, &mut res, &Scores::default(), &mut rng, &mut told);
        assert_eq!(told, [(1, Told::Prototype)]);
        let p = res.apps[1].project.unwrap();
        assert_eq!((p.state, p.points, p.turns), (state::AVAILABLE, 18, 6));
        // Done this turn: no prototype report.
        told.clear();
        turn(&r, &mut res, &Scores::default(), &mut rng, &mut told);
        assert_eq!(told, [(1, Told::Complete)]);
        let p = res.apps[1].project.unwrap();
        assert_eq!(
            (p.state, p.points, p.turns, p.funding),
            (state::COMPLETE, 21, 7, 0)
        );
    }

    /// Cancelled, a project is killed on its next turn (`0x55fe20`), and
    /// rolled again only after an overrun.
    #[test]
    fn a_killed_project_starts_anew_after_an_overrun() {
        let r = rules();
        let mut first = Research::new(&r);
        let app = App {
            in_tree: true,
            first_level: 2,
            project: None,
        };
        first.apps = vec![App::default(), app, App::default()];
        let mut dice = GameRng::stream(1, &[2]);
        make_available(&r, &mut first, 1, 0, &mut dice);
        let run = |over: u32, scores: Scores| {
            let mut res = first.clone();
            let p = res.apps[1].project.as_mut().unwrap();
            (p.cost, p.percent, p.points) = (33, 7, 5);
            (p.overrun_roll, p.overruns, p.overrun_total) = (500, over, 13);
            p.fund(1);
            let mut rng = GameRng::stream(1, &[3]);
            turn(&r, &mut res, &scores, &mut rng, &mut Vec::new());
            (res.apps[1].project.unwrap(), rng.next_u64())
        };
        let still = GameRng::stream(1, &[3]).next_u64();
        let (p, next) = run(0, Scores::default());
        assert_eq!((p.funding, p.points, p.overrun_total), (0, 0, 0));
        assert_eq!((p.cost, p.percent, p.overrun_roll), (33, 7, 500));
        assert_eq!(next, still);
        let (p, next) = run(2, Scores::default());
        assert_eq!((p.funding, p.points, p.overrun_total), (0, 0, 0));
        assert_eq!((p.cost, p.percent, p.overruns), (20, 19, 0));
        assert_eq!(p.full_rate, 3);
        assert!((1..=100).contains(&p.overrun_roll));
        assert_eq!(p.state, state::AVAILABLE);
        assert_ne!(next, still);
        // As an earlier build played it.
        let before = Scores {
            killed_keeps: true,
            ..Default::default()
        };
        let (p, next) = run(2, before);
        assert_eq!((p.cost, p.percent, p.overruns, next), (33, 7, 2, still));
    }

    /// The original's own figures (`+0x38`) in its saves, with the roll each
    /// project keeps.
    #[test]
    fn turns_left_are_the_originals_with_its_roll() {
        let p = |cost, percent, points, slack| Project {
            cost,
            percent,
            funding: FULL,
            rate: rate(cost, percent, FULL),
            points,
            slack,
            ..Default::default()
        };
        // Soil Enrichment on turn 38, then on 39, a turn before it was done.
        assert_eq!(p(74, 22, 48, 12).turns_left(Edition::Original), 11);
        assert_eq!(p(74, 22, 64, 12).turns_left(Edition::Original), 10);
        assert_eq!(p(120, 18, 21, 1).turns_left(Edition::Original), 3);
        // Too few: 7.7 turns, said to be 6.
        assert_eq!(p(211, 13, 0, 1).turns_left(Edition::Original), 6);
        // The KLACKON turn 200 save's only one: a 3 adds nothing.
        assert_eq!(p(10_300, 14, 0, 3).turns_left(Edition::Original), 8);
        // Never under 1, and 1,000 without money.
        assert_eq!(p(211, 21, 176, 1).turns_left(Edition::Original), 1);
        for level in [0, 1] {
            let mut none = p(211, 21, 176, 12);
            none.fund(FULL);
            none.fund(level);
            assert_eq!(none.turns_left(Edition::Original), 1000);
        }
    }

    #[test]
    fn a_game_of_1_3_leaves_the_roll_out_of_the_turns() {
        // What the roll makes 11, 10, 3, 6 and 8 in the test above.
        for (cost, percent, points, turns) in [
            (74, 22, 48, 2),
            (74, 22, 64, 1),
            (120, 18, 21, 5),
            (211, 13, 0, 8),
            (10_300, 14, 0, 8),
            (211, 21, 176, 1),
        ] {
            for slack in 1..=12 {
                let mut p = Project {
                    cost,
                    percent,
                    funding: FULL,
                    points,
                    slack,
                    ..Default::default()
                };
                assert_eq!(p.turns_left(Edition::V1_3), turns);
                p.funding = 1;
                assert_eq!(p.turns_left(Edition::V1_3), 1000);
            }
        }
    }

    /// An overrun is told with the same turns as the screen shows. Nothing
    /// else differs between the versions, the dice neither.
    #[test]
    fn an_overrun_is_told_with_the_turns_of_its_version() {
        let mut r = rules();
        r.tables.project_overrun = vec![(1000, Fixed::from_ratio(1, 2).unwrap())];
        r.tables.overrun_amount = vec![(1000, 10, 10)];
        r.tables.discovery = 1000;
        let mut first = Research::new(&r);
        first.apps = vec![App::default(); 3];
        first.apps[1] = App {
            in_tree: true,
            first_level: 2,
            project: Some(Project {
                state: state::AVAILABLE,
                cost: 1000,
                percent: 10,
                full_rate: 100,
                funding: FULL,
                rate: 100,
                points: 450,
                slack: 12,
                ..Default::default()
            }),
        };
        let run = |edition| {
            let mut res = first.clone();
            let scores = Scores {
                edition,
                ..Default::default()
            };
            let mut rng = GameRng::stream(1, &[3]);
            let mut told = Vec::new();
            turn(&r, &mut res, &scores, &mut rng, &mut told);
            let turns = match told[..] {
                [(1, Told::Overrun(turns))] => turns,
                _ => panic!("{told:?}"),
            };
            let p = res.apps[1].project.unwrap();
            assert_eq!(turns, p.turns_left(edition));
            (turns, res, rng.next_u64())
        };
        let (old, new) = (run(Edition::Original), run(Edition::V1_3));
        assert_eq!(old.0, new.0 + 9);
        assert_eq!((old.1, old.2), (new.1, new.2));
    }

    #[test]
    fn a_research_leader_shortens_the_roll() {
        let most = |leader| {
            let roll = |n| slack_roll(leader, &GameRng::new(n));
            assert_eq!((0..500).map(roll).min(), Some(1));
            (0..500).map(roll).max().unwrap()
        };
        assert_eq!([0, 1, 4, 10, 11].map(most), [12, 12, 10, 7, 7]);
    }

    #[test]
    fn overrun_point_is_the_first_row_above_the_key() {
        let mut r = rules();
        let half = Fixed::from_ratio(1, 2).unwrap();
        r.tables.project_overrun = vec![(10, Fixed::ZERO), (50, half), (90, Fixed::ONE)];
        assert_eq!(overrun_point(&r, 9), Fixed::ZERO);
        assert_eq!(overrun_point(&r, 10), half);
        assert_eq!(overrun_point(&r, 500), Fixed::ONE);
    }

    #[test]
    fn tech_over_adds_funding_oppression_ability_and_shortfall() {
        let mut r = rules();
        r.tables.fund_overrun = vec![0, 0, -3, -2, -1, 0, 10];
        r.tables.oppressometer = [2, 0, 0];
        r.tables.ability = [1, 0];
        r.tables.overrequired = [-4, 0];
        let mut res = Research::new(&r);
        res.apps = vec![App::default(); 3];
        res.apps[2].first_level = 9;
        let scores = Scores {
            slave_oppression: 3,
            over: Fixed::from_int(7),
            ..Default::default()
        };
        // 10 (crash) + 2 x 3 + 1 x 5 + 7, and field level 1 is 8 short of
        // 9, counted as 2: 4 x 2 more.
        assert_eq!(tech_over(&r, &res, 2, 6, &scores), 10 + 6 + 5 + 7 + 8);
        res.fields[0].level = 12;
        // 3 levels over: -3 x -4 off.
        assert_eq!(tech_over(&r, &res, 2, 6, &scores), 10 + 6 + 5 + 7 - 12);
    }

    #[test]
    fn overruns_raise_the_cost_and_pay_a_bonus_at_completion() {
        let mut r = rules();
        r.tables.project_overrun = vec![(50, Fixed::from_ratio(1, 2).unwrap())];
        r.tables.overrun_amount = vec![(200, 10, 10)];
        r.tables.overrun_bonus = vec![(1000, Fixed::from_ratio(1, 2).unwrap())];
        let mut res = Research::new(&r);
        res.apps = vec![App::default(); 3];
        res.fields[0].level = 5;
        res.apps[1] = App {
            in_tree: true,
            first_level: 2,
            project: Some(Project {
                state: state::AVAILABLE,
                cost: 100,
                percent: 60,
                full_rate: 60,
                funding: FULL,
                rate: 60,
                ..Default::default()
            }),
        };
        let mut rng = GameRng::stream(1, &[3]);
        let scores = Scores::default();
        turn(&r, &mut res, &scores, &mut rng, &mut Vec::new());
        let p = res.apps[1].project.unwrap();
        // 60% done is past the half: the cost grows by 10%, and the share
        // is rolled again (19), so the rate is 110 x 19 / 100 = 20.
        assert_eq!(
            (p.cost, p.overrun_total, p.overruns, p.rate, p.points),
            (110, 10, 1, 20, 60)
        );
        res.apps[1].project.as_mut().unwrap().points = 115;
        let before = res.fields[0].points;
        let mut told = Vec::new();
        turn(&r, &mut res, &scores, &mut rng, &mut told);
        assert_eq!(told[0], (1, Told::PositiveOverrun));
        let p = res.apps[1].project.unwrap();
        // Another 10% (of 110), then done at 135: half the 21 overrun
        // points and the 14 over the cost go to the field.
        assert_eq!(
            (p.state, p.cost, p.overrun_total),
            (state::COMPLETE, 121, 21)
        );
        assert_eq!(res.fields[0].points - before, 10 + 14);
    }

    #[test]
    fn an_empire_has_the_best_equipment_it_knows() {
        use crate::ground::Gear;
        let mut rules = rules();
        let n = rules.applications.len();
        assert!(n >= 3);
        rules.applications[0].gear = Gear {
            weapon: 4,
            armor_level: 1,
            ..Gear::default()
        };
        rules.applications[1].gear = Gear {
            weapon: 2,
            shield: 3,
            ..Gear::default()
        };
        rules.applications[2].gear.weapon = 9;
        let app = |state| App {
            project: Some(Project {
                state,
                ..Project::default()
            }),
            ..Default::default()
        };
        // The third is still being researched.
        let research = crate::research::Research {
            apps: [state::COMPLETE, state::COMPLETE, state::AVAILABLE]
                .map(app)
                .to_vec(),
            ..Default::default()
        };
        let expected = Gear {
            weapon: 4,
            shield: 3,
            armor_level: 1,
            armor_material: 0,
        };
        assert_eq!(research.gear(&rules), expected);
        assert_eq!(
            crate::research::Research::default().gear(&rules),
            Gear::default()
        );
    }

    #[test]
    fn learning_adds_effects_and_keeps_the_better_level() {
        use crate::modifiers::{Combine, Entry, Tag};
        let mut r = rules();
        let e = |tag: &str, op, v: i64| Entry {
            tag: Tag::new(tag),
            op,
            value: Fixed::from_int(v),
        };
        r.applications[0].effects = vec![e("Eff", Combine::Add, 2), e("Lvl", Combine::Set, 3)];
        r.applications[1].effects = vec![e("Lvl", Combine::Set, 2), e("Low", Combine::Set, 5)];
        r.applications[2].effects = vec![e("Lvl", Combine::Set, 4), e("Low", Combine::Set, 4)];
        r.lower_better.insert(Tag::new("Low"));
        let mut res = Research::new(&r);
        res.apps = vec![App::default(); 3];
        for app in [0, 1, 2, 0] {
            learn(&r, &mut res, app);
        }
        let m = &res.effects;
        // `+` adds up; `=` keeps one entry with the best value.
        assert_eq!(m.add(Tag::new("Eff")), Fixed::from_int(4));
        assert_eq!(m.level(Tag::new("Lvl")), Some(Fixed::from_int(4)));
        assert_eq!(m.level(Tag::new("Low")), Some(Fixed::from_int(4)));
        assert_eq!(m.0.len(), 4);
        // Known from the start: its effects count too.
        let mut res = Research::new(&r);
        res.apps = vec![
            App {
                in_tree: true,
                ..Default::default()
            };
            3
        ];
        open(
            &r,
            &mut res,
            0,
            &mut GameRng::stream(1, &[4]),
            &mut Vec::new(),
        );
        assert_eq!(res.effects.add(Tag::new("Eff")), Fixed::from_int(2));
    }
}
