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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRule {
    /// `Type_ID`.
    pub id: String,
    /// `KEEPTHIS` in its sort tags: in every empire's tree.
    pub keep: bool,
    /// One of the five Antaran technologies `AntarX01` to `AntarX05`, which
    /// gain a third of the usual share a turn.
    pub antaran_x: bool,
    pub requires: Vec<Requirement>,
}

/// Where a project stands (`+0x58`).
pub mod state {
    /// Shown, but its fields are not there yet.
    pub const VISIBLE: u8 = 1;
    /// Its fields are there: being researched.
    pub const AVAILABLE: u8 = 2;
    /// Known.
    pub const COMPLETE: u8 = 3;
}

/// One empire's project for a technology (`tApplicationResearchProgress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
}

/// One technology in one empire's tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
            }
        }
    }
}

/// Every empire's tech tree at game start (`0x55a720`). `chances[e]` is
/// empire `e`'s chance in percent that a technology is in its tree: the
/// race's `Techs` plus its `TechKnow` modifiers. Our empire `e` is the
/// original's player slot `e + 1` (slot 0 is not a player).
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
        for (e, chance) in chances.iter().enumerate() {
            let roll = rng.range_i64(1, 101);
            out[e][i].in_tree = Fixed::from_int(roll) < *chance;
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
            if let Some(e) = slot.checked_sub(1).filter(|&e| e < n) {
                out[e][i].first_level = v as u8;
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
                    rules.primary_field_cost
                } else {
                    rules.secondary_field_cost
                };
                total += Fixed::from_int(level_cost(&rules.fields[f], level)) * share;
            }
        }
    }
    ceil(total)
}

/// `0x6f3bb0`: the whole part, plus one when there is any fraction.
fn ceil(v: Fixed) -> i64 {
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

impl Project {
    /// A new project (`0x55e400`): its cost, and rolls for its share a turn
    /// and its overrun point. (The original also rolls a value only used to
    /// estimate turns left on screen; not ported.)
    fn new(rules: &ResearchRules, app: &AppRule, first_level: u8, rng: &mut GameRng) -> Self {
        let cost = project_cost(rules, app, first_level);
        let lo = (rules.percent_per_turn.0 * Fixed::from_int(100)).trunc();
        let hi = (rules.percent_per_turn.1 * Fixed::from_int(100)).trunc();
        let mut percent = rng.range_i64(lo, hi + 1);
        if app.antaran_x {
            percent /= 3;
        }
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
            0 => {
                self.funding = 0;
                self.rate = 0;
                self.points = 0;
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

    /// Mark it known (`0x55ec90`; the bonus points and the technology's
    /// effects are not ported yet).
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
        let Some(f) = r.field else {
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
            if k == 0 && short > ALLOWANCE {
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

/// One turn of every funded project (`0x55e740`, overruns not ported yet),
/// then new projects (`0x55ba30`).
pub fn turn(rules: &ResearchRules, research: &mut crate::research::Research, rng: &mut GameRng) {
    for a in research.apps.iter_mut() {
        let Some(p) = a.project.as_mut() else {
            continue;
        };
        if p.funding == 0 {
            continue;
        }
        if p.funding == 1 {
            p.fund(0);
        }
        if p.cost == 0 || p.rate == 0 {
            continue;
        }
        p.turns += 1;
        p.points += p.rate;
        if p.points >= p.cost {
            p.complete();
        }
    }
    open(rules, research, rng);
}

/// New and newly available projects (`0x55ba30`), in technology order. A
/// project that needs nothing is known at once; an available one is funded
/// in full.
pub fn open(rules: &ResearchRules, research: &mut crate::research::Research, rng: &mut GameRng) {
    for i in 0..rules.applications.len() {
        let st = status(rules, research, i);
        let app = &mut research.apps[i];
        match &mut app.project {
            None => {
                if st == 0 {
                    continue;
                }
                let mut p = Project::new(rules, &rules.applications[i], app.first_level, rng);
                match st {
                    state::COMPLETE => {
                        p.points = p.cost;
                        p.complete();
                    }
                    state::AVAILABLE => {
                        p.state = st;
                        p.fund(FULL);
                    }
                    _ => p.state = st,
                }
                app.project = Some(p);
            }
            Some(p) => {
                if p.state == state::VISIBLE && st == state::AVAILABLE {
                    p.state = st;
                    p.fund(FULL);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::{FieldRule, Research, SchoolRule};

    fn rules() -> ResearchRules {
        let req = |field: usize, level: u8| Requirement {
            field: Some(field),
            antaran: false,
            level,
        };
        ResearchRules {
            schools: vec![SchoolRule { id: "AA".into() }],
            fields: vec![FieldRule {
                id: "Fa".into(),
                school: Some(0),
                multiplier: Fixed::from_int(10),
                base: Fixed::from_int(2),
            }],
            applications: vec![
                AppRule {
                    id: "Start".into(),
                    keep: true,
                    antaran_x: false,
                    requires: vec![req(0, 0)],
                },
                AppRule {
                    id: "Next".into(),
                    keep: true,
                    antaran_x: false,
                    requires: vec![req(0, 2)],
                },
                AppRule {
                    id: "Far".into(),
                    keep: true,
                    antaran_x: false,
                    requires: vec![req(0, 9)],
                },
            ],
            primary_field_cost: Fixed::from_ratio(1, 2).unwrap(),
            secondary_field_cost: Fixed::from_ratio(1, 10).unwrap(),
            percent_per_turn: (
                Fixed::from_ratio(1, 5).unwrap(),
                Fixed::from_ratio(1, 5).unwrap(),
            ),
        }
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
        let t = trees(&r, &[Fixed::from_int(101), Fixed::ZERO], &mut rng);
        // Chance 101 always passes, 0 never does; kept ones always in.
        assert!(t[0][1].in_tree && !t[1][1].in_tree);
        assert!(t[1][0].in_tree && t[1][2].in_tree);
        // Needs no level: never moved.
        assert_eq!(t[0][0].first_level, 0);
        for tree in &t {
            assert!((1..=3).contains(&tree[1].first_level));
            assert!((8..=10).contains(&tree[2].first_level));
        }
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
        open(&r, &mut res, &mut rng);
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
        turn(&r, &mut res, &mut rng);
        let p = res.apps[1].project.unwrap();
        // 20 x 19 x 100 / 10000 = 3.8, cut to 3.
        assert_eq!((p.state, p.funding, p.rate), (state::AVAILABLE, FULL, 3));
        for _ in 0..6 {
            turn(&r, &mut res, &mut rng);
        }
        let p = res.apps[1].project.unwrap();
        assert_eq!((p.state, p.points, p.turns), (state::AVAILABLE, 18, 6));
        turn(&r, &mut res, &mut rng);
        let p = res.apps[1].project.unwrap();
        assert_eq!(
            (p.state, p.points, p.turns, p.funding),
            (state::COMPLETE, 21, 7, 0)
        );
    }
}
