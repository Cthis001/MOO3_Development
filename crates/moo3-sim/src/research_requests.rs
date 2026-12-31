//! What a space battle asks of each side's research (`tCombatResultsForPlayer`,
//! `0x46e320` and slot 11 `0x468970`; see `ai.md`, "Research requests from
//! space battles"). After a battle each side's best known combat stats
//! are set against each empire on the other side; where that empire lags,
//! its research ministry is asked to raise the stat, harder the further
//! behind it is. The ministry reads the requests on its next turn: a
//! lottery ([`draw`]) between them and a few tickets that stand for
//! nothing settles its goal for the turn ([`plan`]).
//!
//! The planets' governors ask too, the same turn ([`governor_asks`],
//! [`capacity_asks`]): for each thing a planet wants that fewer than two
//! known buildings would give it. Most goals in the original's saves come
//! from them.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x643190: A governor's requests for research.
// - 0x46ea70: A battle's end: its results feed the research requests.
// - 0x55bc50: Technologies by state (another list).
// - 0x55bfe0: Technologies by state (known, available, ...).
// - 0x58d400: A research request's tag names and their worth.
// - 0x6901b0: A job's kind read back from its id, for the request bonus.

use crate::designer::Catalog;
use crate::modifiers::Tag;
use crate::projects::{self, state};
use crate::research::{Research, ResearchRules};
use moo3_core::{Fixed, GameRng};
use moo3_data::ships::Item;

/// One request to an empire's research ministry (`0x18` bytes: the stat's
/// tag at `+0`, the research job at `+0xc`, the weight at `+0x10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ResearchRequest {
    /// The stat to raise.
    pub tag: Tag,
    /// Its weight in the research goal lottery.
    pub weight: i64,
}

/// The tag each stat's request names, by the stat's place in
/// [`combat_stats`] (`0x469d31`'s switch). The armour and shield stats are
/// the other way round from their tags: a lag in armour asks for shield
/// strength and a lag in shields for armour ([`crate`]'s bug 28).
pub const STAT_TAGS: [&str; 4] = ["AccDisEn", "NearDamg", "  ShdStr", "ArmorVal"];

/// A request's weight by how far behind the empire is (`0x469cf2`'s
/// switch), level 0 to 3.
pub const WEIGHTS: [i64; 4] = [50, 300, 700, 1000];

/// The ratios (the other side's best over the empire's own) above which
/// the level is 3, 2, 1 and 0 (`0x8fd3e7`: "1.7", "1.4", "1.1", "0.9").
fn bands() -> [Fixed; 4] {
    let r = |n: i64| Fixed::from_ratio(n, 10).unwrap_or(Fixed::ZERO);
    [r(17), r(14), r(11), r(9)]
}

/// An empire's best known combat stats (`0x46d990`), over the parts of
/// the technologies it knows, each at least 0: a weapon's accuracy
/// falloff end (`+0x68`, `AccDisEn`) and near damage (`+0x70`,
/// `NearDamg`), an armour class's `ArmorVal` (`+0x38`) and a shield's
/// strength (`+0x58`, `  ShdStr`), the technology's own, before any
/// generator size.
pub fn combat_stats(catalog: &Catalog) -> [Fixed; 4] {
    let fx = |v: moo3_data::ships::Fixed| Fixed::from_raw(v.raw());
    let mut best = [Fixed::ZERO; 4];
    let mut raise = |k: usize, v: Fixed| {
        if best[k] < v {
            best[k] = v;
        }
    };
    for c in &catalog.weapons {
        if let Item::Weapon(w) = &c.item {
            let s = w.stats();
            raise(0, fx(s.accuracy_falloff_end));
            raise(1, fx(s.near_damage));
        }
    }
    for c in &catalog.armors {
        if let Item::ArmorClass { values, .. } = &c.item {
            raise(2, fx(values[0]));
        }
    }
    for c in &catalog.shields {
        if let Item::Shield { values, .. } = &c.item {
            raise(3, fx(values[1]));
        }
    }
    best
}

/// The requests an empire with stats `theirs` gets from a battle against
/// a side whose best stats are `best` (`0x46e320`), stat by stat: the
/// ratio `best / theirs` above 1.7 gives level 3, above 1.4 level 2,
/// above 1.1 level 1, above 0.9 level 0, else none; a stat the empire
/// lacks altogether gives level 3 when the other side has any of it.
pub fn requests(best: [Fixed; 4], theirs: [Fixed; 4]) -> Vec<ResearchRequest> {
    let bands = bands();
    let mut out = Vec::new();
    for k in 0..4 {
        let level = if theirs[k] == Fixed::ZERO {
            (best[k] > Fixed::ZERO).then_some(3)
        } else {
            let r = best[k].checked_div(theirs[k]).unwrap_or(Fixed::ZERO);
            bands.iter().position(|b| r > *b).map(|i| 3 - i)
        };
        if let Some(l) = level {
            out.push(ResearchRequest {
                tag: Tag::new(STAT_TAGS[k]),
                weight: WEIGHTS[l],
            });
        }
    }
    out
}

/// What the research ministry settled on this turn (order 19; empire
/// `+0x350` the tag, `+0x358` the weight; empire slot 211 reads them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Goal {
    /// The stat no project of the empire's serves yet, when a request won
    /// the lottery and nothing shown or under way raises it.
    pub tag: Option<Tag>,
    /// The winning ticket's weight, whichever ticket won.
    pub weight: i32,
}

/// What a planet's governor asks research for once it has filled its
/// queues (`0x643190`). `goals` are its goals with how many buildings and
/// areas it could add serve each. A goal that fewer than two serve, and
/// whose priority is above 1, is asked for: the priority over one more
/// than their number.
///
/// The original reads the priority as unsigned, so one below 0 is a huge
/// number: with nothing to serve it the weight comes out as the priority
/// itself, below 0, but with one item it is about 2,147,483,600
/// ([`crate`]'s bug 162).
///
/// The job of a planet has no leader to add to the weight, and the
/// distance from the empire's capital comes off it (`0x655650`, in whole
/// parsecs).
pub fn governor_asks(goals: &[(Tag, Fixed, u32)], distance: i64) -> Vec<ResearchRequest> {
    goals
        .iter()
        .filter(|&&(_, _, serve)| serve < 2)
        .filter_map(|&(tag, priority, serve)| {
            let p = priority.trunc() as u32;
            (p > 1).then(|| ResearchRequest {
                tag,
                weight: i64::from((p / (serve + 1)) as i32) - distance,
            })
        })
        .collect()
}

/// What a planet asks research for when its spending split puts more money
/// into research than its capacity (the end of `0x64c910`): research
/// capacity and efficiency, both weighing ten times the excess over the
/// capacity, at most 1000, or 1000 with no capacity at all.
pub fn capacity_asks(money: i64, capacity: i64, distance: i64) -> Vec<ResearchRequest> {
    let (money, capacity) = (money as u32, capacity as u32);
    if money <= capacity {
        return Vec::new();
    }
    let weight = ((money - capacity).wrapping_mul(10))
        .checked_div(capacity)
        .map_or(1000, |w| w.min(1000));
    ["ReseaCap", "ReseaEff"]
        .map(|tag| ResearchRequest {
            tag: Tag::new(tag),
            weight: i64::from(weight) - distance,
        })
        .to_vec()
}

/// The original's weighted list in its own 32 bits ([`crate::ground::weighted_pick`]
/// has the rule): a governor's huge weights make the squares, their sum
/// and the average wrap, and a weight of 2,147,483,645 counts as 9. The
/// draw gives 0 when nothing has weight.
fn pick(tickets: &[(usize, i32)], rng: &mut GameRng) -> usize {
    let square = |w: i32| if w < 1 { 0 } else { w.wrapping_mul(w) };
    let sum = |least: i32| {
        tickets
            .iter()
            .map(|t| square(t.1))
            .filter(|&s| s >= least)
            .fold(0i32, i32::wrapping_add)
    };
    let total = sum(0);
    if total == 0 {
        // `0x4209c0`: the heaviest, when it is above 0 at all.
        let most = tickets.iter().map(|t| t.1).max().unwrap_or(0);
        return tickets
            .iter()
            .rev()
            .find(|t| most > 0 && t.1 == most)
            .map_or(0, |t| t.0);
    }
    let n = i64::try_from(tickets.len()).unwrap_or(i64::MAX).max(1);
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let share = Fixed::from_int(i64::from(total)).div_int(n) * floor;
    let least = crate::projects::ceil(share).max(0) as i32;
    let roll = rng.range_i64(0, i64::from(sum(least))) as u32;
    let mut so_far = 0u32;
    for &(id, w) in tickets.iter().rev() {
        let s = square(w);
        if s >= least && s > 0 {
            so_far = so_far.wrapping_add(s as u32);
            if roll < so_far {
                return id;
            }
        }
    }
    0
}

/// What a request gains from the leader of the job that files it
/// (`0x68f310`): the military's own job (kind `0x25`) is in the third
/// band of `0x929748` (`45 44 36 24 8 1`), which `0x9291a0` (`5 5 3 2 1
/// 0`) turns into 3. The military fills the job on its first turn, before
/// any battle.
pub const REQUESTER_BONUS: i64 = 3;

/// An available project funded below level 2, as the lottery sees it
/// (`0x655650`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlowProject {
    /// How many field levels it needs, the fields the empire lacks too.
    pub requirements: u32,
    /// For each field the empire has: its level and the level needed.
    pub fields: Vec<(u8, u8)>,
}

/// The ticket the lottery drew: below the number of requests it is that
/// request, anything else stands for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawn {
    pub ticket: usize,
    pub weight: i32,
}

/// Half of `v`, toward 0 (`0x655eb0`'s shift).
fn half(v: u32) -> u32 {
    ((v as i32) / 2) as u32
}

/// The research goal lottery (`0x656070`, `0x655650`). Every request is a
/// ticket of its weight, which already has the requester's leader and
/// distance in it. With `n` requests, their
/// average weight `avg` and the spread `range` between the heaviest and
/// the lightest (10 and 100 with none), four more tickets follow:
///
/// * `n`: `range / 5 + avg`;
/// * `n + 1`, when any `slow` project has a field to compare: one even
///   draw between the project whose fields are furthest ahead of what it
///   needs and the one that needs the lowest level; `range` for the first
///   (when there is such a lead), else `avg`, plus half of `avg`;
/// * `n + 2`, likewise between the project with the least lead and the
///   one that needs the highest level: `avg` for the first, `range` for
///   the second, plus half of `avg`;
/// * `n + 3`: half of `avg`, or twice the heaviest request for an empire
///   that got a technology from an Antaran artifact (`artifact`).
///
/// A ticket weighing 0 is left out; the rest are drawn by their weights
/// squared ([`pick`], floor 0.2). All of the
/// arithmetic is the original's unsigned 32-bit.
pub fn draw(
    requests: &[ResearchRequest],
    slow: &[SlowProject],
    artifact: bool,
    rng: &mut GameRng,
) -> Drawn {
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let n = requests.len();
    let mut tickets: Vec<(usize, i32)> = Vec::new();
    let add = |tickets: &mut Vec<(usize, i32)>, id: usize, w: u32| {
        // `0x4201c0` takes no more than 32,001.
        if w != 0 && tickets.len() <= 32_000 {
            tickets.push((id, w as i32));
        }
    };
    let (mut sum, mut least, mut most) = (0u32, i32::MAX, i32::MIN);
    for (i, r) in requests.iter().enumerate() {
        let w = r.weight as i32;
        add(&mut tickets, i, w as u32);
        sum = sum.wrapping_add(w as u32);
        least = least.min(w);
        most = most.max(w);
    }
    let (avg, range) = if n == 0 {
        (10u32, 100u32)
    } else {
        (sum / n as u32, most.wrapping_sub(least) as u32)
    };
    add(
        &mut tickets,
        n,
        (range.wrapping_mul(2) / 10).wrapping_add(avg),
    );

    // The slow projects: whose fields lead what they need by most and by
    // least on average, and which need the lowest and the highest level.
    let (mut lead_most, mut lead_least) = (0u32, u32::MAX);
    let (mut need_low, mut need_high) = (u32::MAX, 0u32);
    let (mut deep, mut shallow, mut low, mut high) = (false, false, false, false);
    for p in slow.iter().filter(|p| p.requirements != 0) {
        let mut lead = 0u32;
        for &(level, need) in &p.fields {
            let need = u32::from(need);
            lead = lead.wrapping_add((i32::from(level as i8) as u32).wrapping_sub(need));
            if need < need_low {
                need_low = need;
                low = true;
            }
            if need_high < need {
                need_high = need;
                high = true;
            }
        }
        let lead = lead / p.requirements;
        if lead < lead_least {
            lead_least = lead;
            shallow = true;
        }
        if lead_most < lead {
            lead_most = lead;
            deep = true;
        }
    }
    let pair = |a: bool, b: bool, rng: &mut GameRng| -> Option<u8> {
        let mut two: Vec<(u8, i64)> = Vec::new();
        if a {
            two.push((0, 1));
        }
        if b {
            two.push((1, 1));
        }
        if two.is_empty() {
            return None;
        }
        Some(crate::ground::weighted_pick(&two, floor, rng).unwrap_or(0))
    };
    if let Some(side) = pair(deep, low, rng) {
        let w = if side == 0 && lead_most != 0 {
            lead_most.wrapping_mul(range) / lead_most
        } else {
            avg
        };
        add(&mut tickets, n + 1, w.wrapping_add(half(avg)));
    }
    if let Some(side) = pair(shallow, high, rng) {
        let w = if side != 0 && need_high != 0 {
            range.wrapping_mul(need_high) / need_high
        } else {
            avg
        };
        add(&mut tickets, n + 2, w.wrapping_add(half(avg)));
    }
    let last = if artifact {
        // With no request the heaviest is still the lowest number there
        // is, and twice that wraps to 0.
        (most as u32).wrapping_shl(1)
    } else {
        half(avg)
    };
    add(&mut tickets, n + 3, last);

    let ticket = pick(&tickets, rng);
    let weight = tickets
        .iter()
        .filter(|t| t.0 == ticket)
        .fold(0i32, |a, t| a.wrapping_add(t.1));
    Drawn { ticket, weight }
}

/// What a technology's own value for `tag` is worth (the first one;
/// `0x418ab0`), 0 when it has none.
fn worth(rules: &ResearchRules, app: usize, tag: Tag) -> Fixed {
    rules.applications[app]
        .values
        .iter()
        .find(|v| v.tag == tag)
        .map_or(Fixed::ZERO, |v| {
            crate::governor::value_worth(rules.scales.get(&tag).copied(), v)
        })
}

/// What the weapon or warhead it gives is worth for `tag` (the second half
/// of `0x656620`), 0 when it gives none or the tables lack the stat.
fn named_worth(rules: &ResearchRules, app: usize, tag: Tag) -> Fixed {
    let named = &rules.applications[app].named;
    named
        .iter()
        .find(|v| v.tag == tag)
        .map_or(Fixed::ZERO, |v| {
            crate::governor::value_worth(rules.scales.get(&tag).copied(), v)
        })
}

/// The fields `app` still needs levels of, in the order it lists them
/// (the empire's own copy, so its own first level), each with how many.
pub fn short_fields(rules: &ResearchRules, research: &Research, app: usize) -> Vec<(usize, u8)> {
    let Some(a) = research.apps.get(app) else {
        return Vec::new();
    };
    rules.applications[app]
        .requires
        .iter()
        .enumerate()
        .filter_map(|(k, r)| {
            let f = r
                .field
                .filter(|&f| !r.antaran && f < research.fields.len())?;
            let need = if k == 0 { a.first_level } else { r.level };
            let level = research.fields[f].level;
            (level < need).then(|| (f, need - level))
        })
        .collect()
}

/// The ministry's goal for the turn and the project it leans its sliders
/// toward (`tAIResearch` slot 10, `0x654ee0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Plan {
    pub goal: Goal,
    /// Index into [`ResearchRules::applications`].
    pub project: Option<usize>,
}

/// Settle the research goal: draw the lottery, and when a request wins,
/// see what serves its stat.
///
/// * A project under way (available, funded at level 2 or more) whose
///   technology has a value for the stat worth more than 0 serves it
///   already (`0x6588c0`): nothing more.
/// * Else the projects only shown are scored (`0x656620`): the worth of
///   the technology's value for the stat, plus 10 for an `Achieve`
///   technology that has one, plus the worth of the stat in the weapon or
///   warhead row the technology names. With none above 0 the stat becomes the
///   goal's tag. Otherwise the one whose fields are short by the fewest
///   levels (the first of them) is the project the sliders lean toward,
///   and there is no tag (`0x656390`).
///
/// The weight is the drawn ticket's either way.
pub fn plan(
    rules: &ResearchRules,
    research: &Research,
    requests: &[ResearchRequest],
    artifact: bool,
    rng: &mut GameRng,
) -> Plan {
    let apps = research.apps.len().min(rules.applications.len());
    let project_of = |app: usize| {
        research.apps[app]
            .project
            .filter(|p| p.state != state::COMPLETE)
    };
    let need = |app: usize, k: usize| -> u8 {
        if k == 0 {
            research.apps[app].first_level
        } else {
            rules.applications[app].requires[k].level
        }
    };
    let field_of = |app: usize, k: usize| -> Option<usize> {
        let r = &rules.applications[app].requires[k];
        r.field.filter(|&f| !r.antaran && f < research.fields.len())
    };
    let mut slow = Vec::new();
    let mut under_way = Vec::new();
    let mut shown = Vec::new();
    for app in 0..apps {
        let Some(p) = project_of(app) else {
            continue;
        };
        match projects::status(rules, research, app) {
            state::AVAILABLE if p.funding >= 2 => under_way.push(app),
            state::AVAILABLE => {
                let reqs = &rules.applications[app].requires;
                slow.push(SlowProject {
                    requirements: reqs.len() as u32,
                    fields: (0..reqs.len())
                        .filter_map(|k| {
                            field_of(app, k).map(|f| (research.fields[f].level, need(app, k)))
                        })
                        .collect(),
                });
            }
            state::VISIBLE => shown.push(app),
            _ => {}
        }
    }
    let drawn = draw(requests, &slow, artifact, rng);
    let mut plan = Plan {
        goal: Goal {
            tag: None,
            weight: drawn.weight,
        },
        project: None,
    };
    let Some(request) = requests.get(drawn.ticket) else {
        return plan;
    };
    let tag = request.tag;
    if under_way
        .iter()
        .any(|&app| worth(rules, app, tag) > Fixed::ZERO)
    {
        return plan;
    }
    let has = |app: usize| rules.applications[app].values.iter().any(|v| v.tag == tag);
    let candidates: Vec<usize> = shown
        .into_iter()
        .filter(|&app| {
            let mut score = worth(rules, app, tag);
            if has(app) && rules.applications[app].class.trim() == "Achieve" {
                score += Fixed::from_int(10);
            }
            score += named_worth(rules, app, tag);
            score > Fixed::ZERO
        })
        .collect();
    if candidates.is_empty() {
        plan.goal.tag = Some(tag);
        return plan;
    }
    // Every field is open in the shipped data, so only the open fields'
    // shortfall counts (a field merely seen would count five times).
    let mut best = u32::MAX;
    for app in candidates {
        let short: u32 = short_fields(rules, research, app)
            .iter()
            .map(|&(_, d)| u32::from(d))
            .sum();
        if short != 0 && short < best {
            best = short;
            plan.project = Some(app);
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fixed {
        Fixed::from_ratio(n, d).unwrap_or(Fixed::ZERO)
    }

    #[test]
    fn a_governor_asks_for_what_fewer_than_two_things_give() {
        let t = |n: &str| Tag::new(n);
        let asks = governor_asks(
            &[
                (t("ManufEff"), Fixed::from_int(900), 0),
                (t("MineEff"), Fixed::from_int(900), 1),
                (t("BioHaEff"), Fixed::from_int(900), 2),
                // Above 1 as a whole number only.
                (t("GovEff"), f(19, 10), 0),
                // Below 0: read as unsigned.
                (t("DEAFarm"), Fixed::from_int(-5), 0),
                (t("DEAMine"), Fixed::from_int(-5), 1),
            ],
            20,
        );
        let got: Vec<(Tag, i64)> = asks.iter().map(|a| (a.tag, a.weight)).collect();
        assert_eq!(
            got,
            vec![
                (t("ManufEff"), 880),
                (t("MineEff"), 430),
                (t("DEAFarm"), -25),
                (t("DEAMine"), 2_147_483_645 - 20),
            ]
        );
    }

    #[test]
    fn money_above_the_capacity_asks_for_better_research() {
        let weights =
            |m, c| -> Vec<i64> { capacity_asks(m, c, 5).iter().map(|a| a.weight).collect() };
        assert!(weights(100, 100).is_empty());
        assert_eq!(weights(250, 100), vec![10, 10]);
        assert_eq!(weights(100_000, 100), vec![995, 995]);
        assert_eq!(weights(1, 0), vec![995, 995]);
    }

    /// A weight of 2,147,483,645 squares to 9 in 32 bits, so it wins only
    /// against small ones.
    #[test]
    fn a_huge_weight_hardly_counts() {
        let mut rng = GameRng::new(1);
        let mut won = [0; 2];
        for _ in 0..1000 {
            won[pick(&[(0, 3), (1, 2_147_483_645)], &mut rng)] += 1;
        }
        assert!(won[0] > 400 && won[1] > 400, "{won:?}");
        assert_eq!(pick(&[(0, 100), (1, 2_147_483_645)], &mut rng), 0);
    }

    #[test]
    fn a_lag_asks_harder_the_further_behind() {
        let one = Fixed::ONE;
        let best = [f(18, 10), f(15, 10), f(12, 10), one];
        let theirs = [one, one, one, one];
        let got = requests(best, theirs);
        let tags: Vec<Tag> = got.iter().map(|r| r.tag).collect();
        let weights: Vec<i64> = got.iter().map(|r| r.weight).collect();
        // Even stats still ask at level 0; armour asks for shields.
        assert_eq!(
            tags,
            vec![
                Tag::new("AccDisEn"),
                Tag::new("NearDamg"),
                Tag::new("  ShdStr"),
                Tag::new("ArmorVal")
            ]
        );
        assert_eq!(weights, vec![1000, 700, 300, 50]);
        // Ahead by more than 0.9: nothing; exactly at a band: the lower.
        let got = requests([f(9, 10), f(17, 10), one, one], [one; 4]);
        assert_eq!(
            got.iter().map(|r| r.weight).collect::<Vec<_>>(),
            vec![700, 50, 50]
        );
    }

    #[test]
    fn a_stat_the_empire_lacks_asks_at_the_top() {
        let z = Fixed::ZERO;
        let got = requests([Fixed::ONE, z, z, z], [z; 4]);
        assert_eq!(
            got,
            vec![ResearchRequest {
                tag: Tag::new("AccDisEn"),
                weight: 1000
            }]
        );
    }

    #[test]
    fn with_no_request_the_lottery_draws_nothing() {
        // One ticket of 100 / 5 + 10; twice the heaviest of none wraps
        // to 0 and is left out.
        for seed in 0..20 {
            let mut rng = GameRng::new(seed);
            let d = draw(&[], &[], true, &mut rng);
            assert_eq!(
                d,
                Drawn {
                    ticket: 0,
                    weight: 30
                }
            );
        }
    }

    #[test]
    fn requests_share_the_lottery_with_tickets_for_nothing() {
        let requests = [
            ResearchRequest {
                tag: Tag::new("ArmorVal"),
                weight: 1003,
            },
            ResearchRequest {
                tag: Tag::new("NearDamg"),
                weight: 303,
            },
        ];
        // Average 653, spread 700.
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..300 {
            let mut rng = GameRng::new(seed);
            let d = draw(&requests, &[], true, &mut rng);
            let want = match d.ticket {
                0 => 1003,
                1 => 303,
                2 => 140 + 653,
                5 => 2006,
                t => panic!("ticket {t}"),
            };
            assert_eq!(d.weight, want);
            seen.insert(d.ticket);
        }
        // The light request is under a fifth of the average square, so it
        // never wins.
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![0, 2, 5]);
        // An empire with no artifact has half the average at the end.
        let mut rng = GameRng::new(1);
        let d = (0..300)
            .map(|_| draw(&requests, &[], false, &mut rng))
            .find(|d| d.ticket == 5);
        assert_eq!(d.map(|d| d.weight), Some(326));
    }

    #[test]
    fn slow_projects_add_two_tickets() {
        // One project two levels ahead of the 3 it needs: with no
        // requests the tickets weigh 30, then 100 or 10 plus 5, twice.
        let slow = [SlowProject {
            requirements: 1,
            fields: vec![(5, 3)],
        }];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..300 {
            let mut rng = GameRng::new(seed);
            let d = draw(&[], &slow, true, &mut rng);
            match d.ticket {
                0 => assert_eq!(d.weight, 30),
                1 | 2 => assert!(d.weight == 105 || d.weight == 15, "{d:?}"),
                t => panic!("ticket {t}"),
            }
            seen.insert((d.ticket, d.weight));
        }
        assert!(seen.contains(&(1, 105)) && seen.contains(&(2, 105)));
    }

    mod plans {
        use super::super::*;
        use crate::modifiers::{Combine, Entry};
        use crate::projects::{App, AppRule, Project, Requirement};
        use crate::research::{FieldRule, SchoolRule};

        fn app(id: &str, level: u8, values: &[&str]) -> AppRule {
            AppRule {
                gear: Default::default(),
                named: Vec::new(),
                weapon: None,
                id: id.into(),
                keep: true,
                hidden: false,
                antaran_x: false,
                requires: vec![Requirement {
                    field: Some(0),
                    antaran: false,
                    level,
                }],
                effects: Vec::new(),
                cost: None,
                min_turns: None,
                hull_bld: 0,
                class: String::new(),
                values: values
                    .iter()
                    .map(|t| Entry {
                        tag: Tag::new(t),
                        op: Combine::Add,
                        value: Fixed::from_int(5),
                    })
                    .collect(),
                building: Default::default(),
            }
        }

        /// One field at level 2; a project under way and two only shown,
        /// short by 4 and by 2 levels.
        fn setup(under_way: &[&str], shown: &[&str]) -> (ResearchRules, Research) {
            let rules = ResearchRules {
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
                    app("Have", 1, under_way),
                    app("Far", 6, shown),
                    app("Near", 4, shown),
                ],
                tables: Default::default(),
                lower_better: Default::default(),
                scales: Default::default(),
                priorities: Default::default(),
            };
            let mut research = Research::new(&rules);
            research.fields[0].level = 2;
            let project = |st: u8, funding: u8| {
                Some(Project {
                    state: st,
                    funding,
                    ..Project::default()
                })
            };
            research.apps = vec![
                App {
                    in_tree: true,
                    first_level: 1,
                    project: project(state::AVAILABLE, 5),
                },
                App {
                    in_tree: true,
                    first_level: 6,
                    project: project(state::VISIBLE, 0),
                },
                App {
                    in_tree: true,
                    first_level: 4,
                    project: project(state::VISIBLE, 0),
                },
            ];
            (rules, research)
        }

        fn requests() -> [ResearchRequest; 2] {
            [
                ResearchRequest {
                    tag: Tag::new("ArmorVal"),
                    weight: 1003,
                },
                ResearchRequest {
                    tag: Tag::new("NearDamg"),
                    weight: 1003,
                },
            ]
        }

        /// The plans of 300 seeds, each with the request that won, if one
        /// did. The last ticket is half the average, so both requests win
        /// often.
        fn plans(rules: &ResearchRules, research: &Research) -> Vec<Plan> {
            (0..300)
                .map(|seed| {
                    let mut rng = GameRng::new(seed);
                    plan(rules, research, &requests(), false, &mut rng)
                })
                .collect()
        }

        #[test]
        fn a_request_nothing_serves_becomes_the_goal() {
            let (rules, research) = setup(&[], &[]);
            let all = plans(&rules, &research);
            // Both requests weigh 1003, like the ticket for nothing; the
            // last ticket weighs 501.
            assert!(all.iter().all(|p| p.project.is_none()));
            assert!(all
                .iter()
                .all(|p| p.goal.weight == 1003 || p.goal.weight == 501));
            for t in ["ArmorVal", "NearDamg"] {
                assert!(all.iter().any(|p| p.goal.tag == Some(Tag::new(t))));
            }
            assert!(all.iter().any(|p| p.goal.tag.is_none()));
        }

        #[test]
        fn a_shown_project_takes_the_place_of_the_tag() {
            let (rules, research) = setup(&[], &["ArmorVal"]);
            let all = plans(&rules, &research);
            // Armour has two shown projects; the one short by fewer
            // levels is picked and the goal has no tag. Damage has none.
            assert!(all.iter().all(|p| p.goal.tag != Some(Tag::new("ArmorVal"))));
            assert!(all.iter().any(|p| p.project == Some(2)));
            assert!(all
                .iter()
                .all(|p| p.project.is_none() || p.project == Some(2)));
            assert!(all
                .iter()
                .any(|p| p.goal.tag == Some(Tag::new("NearDamg")) && p.project.is_none()));
            assert_eq!(short_fields(&rules, &research, 2), vec![(0, 2)]);
        }

        #[test]
        fn a_shown_weapon_counts_by_its_row() {
            let (mut rules, research) = setup(&[], &[]);
            let row = |value| Entry {
                tag: Tag::new("NearDamg"),
                op: Combine::Set,
                value: Fixed::from_int(value),
            };
            rules.applications[2].named = vec![row(8)];
            let all = plans(&rules, &research);
            assert!(all.iter().all(|p| p.goal.tag != Some(Tag::new("NearDamg"))));
            assert!(all.iter().any(|p| p.project == Some(2)));
            assert!(all.iter().any(|p| p.goal.tag == Some(Tag::new("ArmorVal"))));
            // One under way does not serve a request by its row
            // (`0x6588c0` reads the technology's own values only).
            let (mut rules, research) = setup(&[""], &[]);
            rules.applications[0].named = vec![row(8)];
            let all = plans(&rules, &research);
            assert!(all.iter().any(|p| p.goal.tag == Some(Tag::new("NearDamg"))));
        }

        #[test]
        fn a_project_under_way_already_serves_the_request() {
            let (rules, research) = setup(&["ArmorVal"], &["ArmorVal"]);
            let all = plans(&rules, &research);
            assert!(all.iter().all(|p| p.project.is_none()));
            assert!(all.iter().all(|p| p.goal.tag != Some(Tag::new("ArmorVal"))));
            assert!(all.iter().any(|p| p.goal.tag == Some(Tag::new("NearDamg"))));
        }
    }
}
