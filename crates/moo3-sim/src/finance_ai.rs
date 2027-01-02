//! The finance adviser (`0x61e6d0`, from `tAIEmpire` slot 9): it sets the
//! empire's ten budget items. Computer empires run it each turn with their
//! AI. A person's runs when their turn opens (`0x4ac4b0`): on turn 1 it
//! sets the sliders; after that it sends the person's own sliders back
//! unchanged. See
//! `docs/reverse-engineering/ai.md`, "The finance adviser".
//!
//! Not ported: the ministries' requests that pin an item in a band (the
//! port's ministries make none, and with none every band is open; a
//! person's adviser reads them every turn, `0x61e6d0`'s type 2 branch,
//! but after turn 1 it sends the person's own sliders whatever they say)
//! and the robots (item 5).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x620010: tAIEmpire slot 12: the military's band.
// - 0x678050: The finance adviser's income.
// - 0x678120: The finance adviser's expenses.
// - 0x6773c0: Figures the finance adviser reads.
// - 0x677b70: Figures the finance adviser reads.
// - 0x678c00: Figures the finance adviser reads.

use std::borrow::Cow;
use std::collections::BTreeMap;

use moo3_core::{EmpireId, Fixed, GameRng};

use crate::command::Command;
use crate::state::GameState;

/// The original's ten budget items.
pub const ITEMS: usize = 10;
/// Item 7: tribute.
pub const TRIBUTE: usize = 7;
/// Item 8: intelligence.
pub const INTELLIGENCE: usize = 8;
/// Item 9: military maintenance.
pub const MAINTENANCE: usize = 9;

/// The order the rounds give money in (`0x9218ec`), and each item's share
/// of what is left at the round's start, in percent (`0x9218fc`):
/// military grants, grants to planets, additional research, unrest.
const ROUND_ITEMS: [usize; 4] = [1, 0, 2, 3];
const ROUND_PERCENT: [i64; 4] = [30, 30, 30, 10];
/// Rounds at most.
const ROUNDS: usize = 3;
/// An unrest item under this is dropped.
const UNREST_MIN: i64 = 10;

/// What the adviser reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Input {
    /// A computer empire (player type 3).
    pub computer: bool,
    /// What the empire can spend (empire slot `0x440`): its taxes, at most
    /// twice its gross product plus the treasury, plus the treasury.
    pub available: i64,
    /// Money in hand (`+0x9c`).
    pub treasury: i64,
    /// Taxes (`+0x30`) plus debt interest (`+0x328`, below 0) plus trade
    /// (`+0x334`).
    pub income: i64,
    /// The general budgetary policy (`+0x150`).
    pub policy: u8,
    /// What the turn is expected to leave (empire slot 282, `0x678030`):
    /// the gross product at the empire's own tax rate, the senate's
    /// dues, and trade and interest above 0, less the ten items as they
    /// stand and trade and interest below 0.
    pub net: i64,
    /// Its gross product (`+0x34`, [`GameState::gross_product`]).
    pub gross: i64,
    /// Items 4 to 9 as the turn finds them: debt interest, robots,
    /// negative trade, tribute, the spies' upkeep (intelligence office
    /// slot 30) and maintenance. 0 to 3 are 0.
    pub fixed: [i64; ITEMS],
    /// What the empire's planets spend (`tAIPlanet` slot 12): every
    /// category's amount, their fixed amounts and pollution clean-up.
    pub planet_spending: i64,
    /// The military part of that (category 1).
    pub planet_military: i64,
    /// The budget items as they stand (`+0xb8 + 4n`).
    pub items: [i64; ITEMS],
    /// The war footing's `MilSpendingFloor` and `MilSpendingCap`, in
    /// percent.
    pub military_floor: i64,
    pub military_cap: i64,
    /// Money lost on the way to the planets over the whole game (empire
    /// `+0x10c`), which counts as spending every turn.
    pub lost: i64,
    /// Research points the planets' capacity still has room for at the
    /// first price tier (empire slot 51): the capacity of them all less
    /// what the last planet's research money buys there. The original
    /// means to take off what every planet buys, but each planet's count
    /// (`0x6a1490`) clears the one before.
    pub research_room: i64,
    /// What buying out the planets' unrest costs, for those at 50 or more,
    /// at 20 or more, and the rest (`0x679950`).
    pub unrest: [i64; 3],
    /// What a computer empire's spy money reads.
    pub spies: Spies,
}

/// What the computer's spy money (`0x61e6d0`, after the military's floor)
/// reads of its intelligence office.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spies {
    /// The riskiest other empire, 0 to 3 (office slot 26, `+0x6c`).
    pub risk: i64,
    /// Places in the spy list, empty ones too (office slot 15, `+0xf0`).
    pub places: i64,
    /// Empires in contact (`0x5b3660`).
    pub contacts: i64,
    /// The New Orions, whose want grows with the game's turn.
    pub new_orions: bool,
    /// The game's turn counter (1 on the first turn).
    pub turn: i64,
    /// Places free in the training line (`0x6cdd10`): empty ones plus
    /// the room it has left.
    pub free: i64,
    /// The dearest and cheapest spy to train, with `SpyCost`, at least 1
    /// (`0x6cd8e0`, `0x6cd9b0`).
    pub most_cost: i64,
    pub least_cost: i64,
    /// Its research ministry settled on a goal (empire `+0x350`/`+0x354`,
    /// the tag order 19 last set; see [`crate::research_requests::Goal`]).
    pub goal: bool,
}

/// How many more spies a computer empire wants: two for each level of
/// risk above none, for each empire in contact (the New Orions want no
/// more than their turn over 47, at most 5), as many again (at least 5)
/// when it wants any, less the places it has; one more when its research
/// ministry has a goal (`0x61fa20`: empire `+0x350` or `+0x354`, the goal's
/// tag, set by order 19) and it wants any.
fn spies_wanted(s: &Spies) -> i64 {
    let mut want = (s.risk + 1) * 2;
    if s.new_orions {
        want = want.min((s.turn / 47).min(5));
    }
    let total = want * s.contacts;
    let extra = if total > 0 { total.max(5) } else { 0 };
    let n = (total + extra - s.places).max(0);
    if s.goal && n > 0 {
        n + 1
    } else {
        n
    }
}

/// What a computer empire deep in debt takes off its budget
/// (`0x61e6d0`). It can draw on twice its gross product (empire slot
/// 274). When the treasury and the turn's net together are below nine
/// tenths of that in debt, the cut is the larger of what they are below
/// it and the smaller of twice the net's size and what they are below
/// three quarters of it.
fn debt_cut(treasury: i64, net: i64, gross: i64) -> i64 {
    let draw = 2 * gross;
    let have = treasury + net;
    let most = (draw * 9 / 10).max(0);
    if have >= -most {
        return 0;
    }
    let short = (-(most + have)).max(0);
    let twice = (net.abs() * 2).max(0);
    let lower = (-(draw * 3 / 4 + have)).max(0);
    short.max(twice.min(lower))
}

/// How much the empire means to spend (`0x61e6d0`, the start): by policy,
/// from the income `u` and treasury `m`.
fn target(policy: u8, u: i64, m: i64) -> i64 {
    if u == 0 {
        return 100;
    }
    match policy {
        0 => (u * 120 / 100).abs(),
        1 => {
            if u < m {
                (u + (m - u) * 25 / 100).max(100)
            } else if m < u {
                (u + (m - u) * 20 / 100).max(100)
            } else {
                u
            }
        }
        2 => (u * 88 / 100).abs(),
        _ => 0,
    }
}

/// The military grants' floor and cap: the footing's percentages of the
/// planets' and the budget's spending plus `t`, less what the military
/// gets already, less maintenance. The second value is the cap before
/// maintenance comes off.
fn military(i: &Input, t: i64) -> (i64, i64, i64) {
    let items = &i.items;
    // `0x620010` adds the items up without item 8, but the saves only come
    // out with last turn's spy money among them.
    let spending = i.planet_spending + i.lost + items[1..].iter().sum::<i64>();
    let military = i.planet_military + items[MAINTENANCE] + items[1];
    let u = Fixed::from_int(i64::from((spending + t) as u32));
    let lo = Fixed::from_int(i.military_floor).div_int(100);
    let hi = Fixed::from_int(i.military_cap).div_int(100);
    let whole = (spending + t) as u32 as i64;
    let over_cap = crate::projects::ceil((Fixed::ONE - hi) * u);
    let over_floor = ((Fixed::ONE - lo) * u).trunc();
    let floor = (whole - over_floor - military).max(0);
    let cap = (whole - over_cap - military).max(0);
    let m = i.fixed[MAINTENANCE];
    ((floor - m).max(0), (cap - m).max(0), cap)
}

/// The ten items the adviser sets. A computer empire that wants spies
/// draws its spy money from `rng` (the AI stream).
pub fn plan(i: &Input, rng: &mut GameRng) -> [i64; ITEMS] {
    let avail = i.available.clamp(0, i64::from(i32::MAX));
    let mut t = target(i.policy, i.income, i.treasury);
    if t > avail {
        t = avail;
    }
    let mut items = i.fixed;
    for x in &mut items[..4] {
        *x = 0;
    }
    let (mut floor, mut cap, cap_before) = military(i, t);
    if cap_before < items[MAINTENANCE] {
        // Maintenance alone passes the cap: plan to spend all there is.
        t = avail;
        (floor, cap, _) = military(i, t);
    }
    let fixed: i64 = items[4..].iter().sum();
    if i.computer && t <= fixed && fixed <= avail {
        return items;
    }
    if i.computer {
        // Deep in debt: the spies' upkeep, maintenance and the robots
        // give way, in that order, and nothing else is spent.
        let mut cut = debt_cut(i.treasury, i.net, i.gross);
        if cut > 0 {
            for k in [INTELLIGENCE, MAINTENANCE, 5] {
                let x = cut.min(items[k]);
                items[k] -= x;
                cut -= x;
            }
            return items;
        }
    }
    let mut sum: i64 = items.iter().sum();
    items[1] = floor.min((avail - sum).max(0));
    sum += items[1];
    let mut left = t - sum;
    if left <= 0 {
        return items;
    }
    if i.computer {
        let n = spies_wanted(&i.spies);
        if n > 0 {
            // A twentieth of what is left for each level of risk above
            // none, and one time in ten half of it too, up to what the
            // spies wanted (or the free places in training) cost.
            let lucky = rng.range_i64(1, 11) == 1;
            let s = &i.spies;
            let mut money = (s.risk + 1) * left / 20 + if lucky { left / 2 } else { 0 };
            money = money.min(n.max(s.free) * s.most_cost);
            if money >= s.least_cost {
                items[INTELLIGENCE] += money;
                sum += money;
                left = t - sum;
                if left <= 0 {
                    return items;
                }
            }
        }
    }
    let [high, medium, low] = i.unrest;
    let unrest_caps = [high, high + medium, high + medium + low];
    for round in 0..ROUNDS {
        if left <= 0 {
            break;
        }
        let start = left;
        for (&k, &pct) in ROUND_ITEMS.iter().zip(&ROUND_PERCENT) {
            let old = items[k];
            let mut want = old + start * pct / 100;
            match k {
                1 => want = want.min(cap),
                2 if round < 2 => want = want.min(i.research_room),
                3 => {
                    // Round 0 raises it to what the worst planets cost,
                    // round 1 to those at 20 or more too, each less what
                    // it already has, when that is more than the round's
                    // share; never more than all of them.
                    if round < 2 {
                        want = want.max(unrest_caps[round] - old);
                    }
                    want = want.min(unrest_caps[2]);
                }
                _ => {}
            }
            if want == old {
                continue;
            }
            // The step is unsigned: one below 0 takes all that is left.
            let step = want - old;
            let step = if step >= 0 && step < left { step } else { left };
            items[k] = old + step;
            sum += step;
            left = t - sum;
        }
    }
    if items[3] < UNREST_MIN {
        items[3] = 0;
    }
    items
}

/// The share, in thousandths, that buys `amount` of `available`
/// (`0x677c30`): `amount x 1000 / available`, raised (at most six times)
/// until it buys enough; at most 1000.
pub fn share_for(amount: i64, available: i64) -> u16 {
    if amount <= 0 {
        return 0;
    }
    let a = available.max(1);
    let mut s = amount * 1000 / a;
    let mut i = 0;
    while s * a / 1000 < amount && i < 6 {
        s += 1;
        i += 1;
    }
    s.clamp(0, 1000) as u16
}

/// What the spy money reads of `empire`'s office.
fn spies(state: &GameState, empire: EmpireId) -> Spies {
    let Some(rules) = state.races.as_ref() else {
        return Spies::default();
    };
    let r = &rules.spies;
    let mods = state.empire_modifiers(empire);
    let mul = mods.mul(crate::modifiers::Tag::new("SpyCost"));
    let cost = |c: i64| (Fixed::from_int(c) * mul).trunc().max(1);
    let office = state.spies.office(empire);
    let risk = office.map_or(0, |o| {
        o.risk
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != empire.0 as usize)
            .map(|(_, &v)| v)
            .fold(0, i64::max)
    });
    let free = office.map_or(0, |o| {
        let room =
            (r.max_training + mods.add(crate::modifiers::Tag::new("SpyTotal")).trunc()) as u8;
        let empty = o.queue.iter().filter(|q| q.is_none()).count() as i64;
        (empty + i64::from(room) - o.queue.len() as i64).max(0)
    });
    Spies {
        risk,
        places: office.map_or(0, |o| o.spies.len() as i64),
        contacts: state
            .diplomacy
            .relations
            .iter()
            .filter(|rel| rel.other(empire).is_some() && rel.contact > 0)
            .count() as i64,
        new_orions: empire == crate::empire::NEW_ORIONS,
        turn: i64::from(state.turn) + 1,
        free,
        most_cost: cost(r.most_cost),
        least_cost: cost(r.least_cost),
        goal: state
            .empire(empire)
            .is_some_and(|e| e.research_goal.tag.is_some()),
    }
}

/// `planet` with the building orders of this turn's earlier AI orders
/// (`planned`) in its queues: the original's governors put theirs straight
/// in, so its adviser counts what they cost.
fn with_planned_builds<'a>(
    state: &GameState,
    empire: EmpireId,
    star: moo3_core::StarId,
    planet: &'a crate::system::Planet,
    planned: &[Command],
) -> Cow<'a, crate::system::Planet> {
    use crate::planet_buildings::Queue;
    let mut out = Cow::Borrowed(planet);
    let here = |s: moo3_core::StarId, o: u8| s == star && o == planet.orbit;
    let mut put = |queue: Queue, at: u8, new: Option<crate::shipyard::BuildItem>| {
        let p = out.to_mut();
        let items = match queue {
            Queue::Military => &mut p.ship_queue,
            Queue::Planetary => &mut p.planet_queue,
            Queue::Improvements => &mut p.improvement_queue,
        };
        let at = usize::from(at);
        match new {
            Some(item) => items.insert(at.min(items.len()), item),
            None if at < items.len() => {
                items.remove(at);
            }
            None => {}
        }
    };
    for c in planned {
        match *c {
            Command::BuildArea {
                star: s,
                orbit,
                kind,
                at,
            } if here(s, orbit) => {
                let info = state.races.as_deref().and_then(|r| {
                    let e = state.empire(empire)?;
                    Some((r, r.race_for(empire, e.race)?.modifiers(&e.effects())))
                });
                let kind = crate::economy::AreaKind::from_code(i64::from(kind));
                if let (Some((rules, race)), Some(kind)) = (info, kind) {
                    let tag = crate::modifiers::Tag::new("mBuildAU");
                    let costs = &rules.dea.base_cost;
                    let new =
                        crate::improvements::area_order(costs, kind, race.add(tag), race.mul(tag));
                    put(Queue::Improvements, at, Some(new));
                }
            }
            Command::BuildBuilding {
                star: s,
                orbit,
                tech,
                at,
            } if here(s, orbit) => {
                if let Ok((new, queue)) = state.building_item(empire, star, orbit, tech) {
                    put(queue, at, Some(new));
                }
            }
            Command::RemoveBuild {
                star: s,
                orbit,
                queue,
                at,
            } if here(s, orbit) => {
                let queue = match queue {
                    0 => Queue::Military,
                    1 => Queue::Planetary,
                    _ => Queue::Improvements,
                };
                put(queue, at, None);
            }
            _ => {}
        }
    }
    out
}

/// What the adviser reads for `empire`, or `None` without rules. The
/// original's planets and war footing already stand as this turn's
/// earlier AI orders (`planned`) leave them.
pub fn input(
    state: &GameState,
    empire: EmpireId,
    computer: bool,
    planned: &[Command],
) -> Option<Input> {
    let rules = state.races.as_ref()?;
    let e = state.empire(empire)?;
    let mods = state.empire_modifiers(empire);
    let level =
        usize::try_from(mods.add(crate::modifiers::Tag::new("OverRsch")).round()).unwrap_or(0);
    let build_level =
        usize::try_from(mods.add(crate::modifiers::Tag::new("OverProd")).round()).unwrap_or(0);
    let (gross, trade) = state.gross_product(empire);
    let (mut spending, mut military, mut capacity, mut bought) = (0, 0, 0, 0);
    let mut unrest = Vec::new();
    let mut shares = BTreeMap::new();
    let mut footing = e.war_footing;
    for c in planned {
        match c {
            Command::SetSpendingShare {
                star,
                orbit,
                category,
                share,
            } => {
                shares.insert((star.0, *orbit, usize::from(*category)), *share);
            }
            Command::SetWarFooting { level } => footing = *level,
            _ => {}
        }
    }
    let systems = &state.galaxy.systems;
    let system = |star: moo3_core::StarId| systems.get(star.0 as usize)?.as_ref();
    // The planets as the empire came to have them: whose is last counts
    // below.
    let order = if state.past.before_prompt_footing {
        let orbits = |s: &crate::StarSystem| s.planets.iter().map(|p| p.orbit).collect();
        let stars = state.system_order(empire).into_iter();
        stars
            .map(|star| (star, system(star).map_or_else(Vec::new, orbits)))
            .collect()
    } else {
        state.planet_order(empire)
    };
    let places = order
        .iter()
        .flat_map(|(star, orbits)| orbits.iter().map(move |&o| (*star, o)));
    let planets = places.filter_map(|(star, orbit)| {
        let mut planets = system(star)?.planets.iter();
        Some((star, planets.find(|p| p.orbit == orbit)?))
    });
    for (star, p) in planets.filter(|(_, p)| p.owner == Some(empire)) {
        let l = &p.economy;
        // `tAIPlanet` slot 12: each category's amount (budget x share /
        // 1000, slot 253) plus fixed costs and clean-up of the
        // pollution its building makes.
        let b = crate::spending::to_split(&p.budget, l.gross_product);
        let amount = |k: usize| {
            let share = shares.get(&(star.0, p.orbit, k));
            let share = share.copied().unwrap_or(p.budget.shares[k]);
            (b * i64::from(share) / 1000).max(0)
        };
        spending += (0..=crate::spending::RESEARCH).map(amount).sum::<i64>();
        spending += p.budget.upkeep.iter().sum::<i64>();
        let now = std::array::from_fn(|k| {
            let share = shares.get(&(star.0, p.orbit, k));
            share.copied().unwrap_or(p.budget.shares[k])
        });
        // The original reads the planet's pollution as it stands (`0x6a0570`
        // and `0x6a02c0` work from the colony's figures and modifiers),
        // so it is worked out afresh, as the governor does: a planet
        // loaded from a save has had no economy turn to set it yet.
        let mut pollution = p.budget.pollution;
        let own = crate::homeworld::own_modifiers(state, p);
        pollution.refresh(l, &rules.base_values, &own);
        let building = crate::spending::planned_building(
            &rules.dea.overdrive_production,
            build_level,
            &with_planned_builds(state, empire, star, p, planned),
            Some(&now),
            &pollution,
        );
        spending += pollution.cost(building);
        // The military part: category 1's amount and its fixed amount
        // (`0x6523b0`: slot 253 and slot 251 of category 1).
        military += amount(crate::spending::MILITARY) + p.budget.upkeep[crate::spending::MILITARY];
        // Empire slot 51: research capacity, and what the planet's
        // research money buys in the first tier.
        let cap = l.research.trunc();
        capacity += cap;
        let (_, tiers) = crate::spending::buy_in_tiers(
            &rules.dea.overdrive_research,
            level,
            cap,
            amount(crate::spending::RESEARCH),
        );
        bought = tiers[0];
        unrest.push(crate::budget::Planet {
            unrest: crate::government::planet_unrest(&p.body.regions),
            gross_product: l.gross_product,
        });
    }
    let mut fixed = [0; ITEMS];
    if e.ledger.debt_interest < 0 {
        fixed[4] = -e.ledger.debt_interest;
    }
    if e.trade_income < 0 {
        fixed[6] = -e.trade_income;
    }
    // Item 7: the tribute paid this turn (`+0x340`).
    fixed[7] = state.tribute_to_pay(e);
    fixed[INTELLIGENCE] = state.spy_upkeep(empire);
    fixed[MAINTENANCE] = state.kept_unit_upkeep(empire);
    let mut items = [0; ITEMS];
    items[..crate::empire::BUDGET_ITEMS].copy_from_slice(&e.budget_items);
    if !state.past.before_prompt_footing {
        items[INTELLIGENCE] = state.spies.office(empire).map_or(0, |o| o.budget);
    }
    items[MAINTENANCE] = e.maintenance;
    // Items 4 and 6 together.
    items[4] = e.owed;
    items[7] = state.tribute_item(e);
    let f = usize::from(footing.min(4));
    let mb = &rules.military_build;
    let (expenses, _) = state.cash_flow(empire);
    let taxed = crate::government::empire_taxes(gross, trade, e.taxes.empire);
    let earned = taxed
        + e.ledger.senate_trade
        + state.tribute_received(e)
        + e.labour_income
        + e.trade_income.max(0)
        + e.ledger.debt_interest.max(0);
    Some(Input {
        computer,
        net: earned.max(0) - expenses.max(0),
        gross,
        available: crate::empire::budget_available(e.ledger.taxes, gross, e.treasury, 0),
        treasury: e.treasury,
        income: e.ledger.taxes + e.ledger.debt_interest + e.trade_income,
        policy: e.spending_policy,
        fixed,
        planet_spending: spending,
        planet_military: military,
        lost: e.transfers_lost,
        items,
        military_floor: mb.mil_spending_floor[f].trunc(),
        military_cap: mb.mil_spending_cap[f].trunc(),
        research_room: capacity - bought,
        unrest: crate::budget::unrest_costs(&unrest),
        spies: if computer {
            spies(state, empire)
        } else {
            Spies::default()
        },
    })
}

/// Order 59 for item 7 (tribute), when it changes what the empire has:
/// the original sends it every time, which leaves the item as it is
/// when it is the same.
fn tribute_order(amount: i64, now: i64) -> Option<Command> {
    (amount != now).then(|| Command::TributeBudget {
        amount: u32::try_from(amount.max(0)).unwrap_or(u32::MAX),
    })
}

/// The adviser's orders for `empire` (`0x61e5a0`): the intelligence
/// budget (item 8), maintenance (item 9) and tribute (item 7; the next
/// turn pays items 4 and 6 without an order, as they are never cut), then
/// each slider's share of what is then available.
pub fn orders(
    state: &GameState,
    empire: EmpireId,
    computer: bool,
    planned: &[Command],
    rng: &mut GameRng,
) -> Vec<Command> {
    let Some(i) = input(state, empire, computer, planned) else {
        return Vec::new();
    };
    // A person after turn 1: `0x61e6d0` stops before planning, and
    // `0x61e5a0` sends items 4 to 9 as the turn finds them (item 8 the
    // spies' upkeep, item 9 the units') and the person's own shares of
    // items 0 to 3 (empire `+0xe0`). The shares stay, but each order
    // works its amount out again from what is available now (`0x677af0`
    // with its flag set), so a person's spending follows their income:
    // the original's autosaves show each turn's amounts as the shares of
    // the turn before's available sum.
    if !computer && state.turn > 0 {
        let Some(e) = state.empire(empire) else {
            return Vec::new();
        };
        let mut out = vec![
            Command::IntelligenceBudget {
                amount: u32::try_from(i.fixed[INTELLIGENCE].max(0)).unwrap_or(u32::MAX),
            },
            Command::MaintenanceBudget {
                amount: u32::try_from(i.fixed[MAINTENANCE].max(0)).unwrap_or(u32::MAX),
            },
        ];
        out.extend(tribute_order(i.fixed[TRIBUTE], i.items[TRIBUTE]));
        for (k, &share) in e.budget_shares.iter().enumerate() {
            out.push(Command::SetBudgetShare {
                item: k as u8,
                share,
            });
        }
        return out;
    }
    let items = plan(&i, rng);
    let amount = |k: usize| u32::try_from(items[k].max(0)).unwrap_or(u32::MAX);
    let mut out = vec![
        Command::IntelligenceBudget {
            amount: amount(INTELLIGENCE),
        },
        Command::MaintenanceBudget {
            amount: amount(MAINTENANCE),
        },
    ];
    out.extend(tribute_order(items[TRIBUTE], i.items[TRIBUTE]));
    let other: i64 = items[4..].iter().sum();
    let available = i.available - other;
    for (k, &amount) in items.iter().enumerate().take(crate::empire::BUDGET_ITEMS) {
        out.push(Command::SetBudgetShare {
            item: k as u8,
            share: share_for(amount, available),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_follows_the_policy() {
        // Spending: 120% of the income; savings: 88%.
        assert_eq!(target(0, 200, 0), 240);
        assert_eq!(target(2, 200, 0), 176);
        // Balanced: a fifth of the way down to a smaller treasury, a
        // quarter of the way up to a bigger one, at least 100.
        assert_eq!(target(1, 200, 100), 180);
        assert_eq!(target(1, 200, 600), 300);
        assert_eq!(target(1, 110, -500), 100);
        assert_eq!(target(1, 200, 200), 200);
        // No income: 100.
        assert_eq!(target(1, 0, 900), 100);
    }

    #[test]
    fn the_share_buys_at_least_the_amount() {
        assert_eq!(share_for(0, 500), 0);
        assert_eq!(share_for(50, 500), 100);
        // 33 of 70: 471 buys 32, 472 buys 33.
        assert_eq!(share_for(33, 70), 472);
        assert_eq!(share_for(900, 100), 1000);
        // Nothing to spend counts as 1.
        assert_eq!(share_for(1, 0), 1000);
    }

    #[test]
    fn rounds_share_out_the_target() {
        let i = Input {
            available: 300,
            treasury: 100,
            income: 200,
            policy: 1,
            planet_spending: 100,
            planet_military: 10,
            military_floor: 10,
            military_cap: 30,
            research_room: 20,
            ..Input::default()
        };
        // Target 180. The military starts at its floor (18) and stops at
        // its cap (73); research stops at its room (20) for two rounds;
        // grants take 30% of what is left each round. 12 is left over.
        let items = plan(&i, &mut GameRng::new(1));
        assert_eq!(items[..4], [68, 73, 27, 0]);
        assert_eq!(items[4..], [0; 6]);
    }

    /// The player who was away for one turn of a network game (QA, 2027-01-02): what
    /// their planets spend on the military is over its cap, so the computer spends all
    /// there is, 2,892 AU and not the 1,160 of its policy. With no spies and an enemy at
    /// the highest risk, 2,013 of it is spy money, as it is one time in ten.
    #[test]
    fn a_computer_that_takes_over_spends_the_savings() {
        let i = Input {
            computer: true,
            available: 875 + 2017,
            treasury: 2017,
            income: 875,
            policy: 1,
            planet_spending: 3000,
            planet_military: 2000,
            military_cap: 30,
            gross: 8621,
            fixed: [0, 0, 0, 0, 0, 0, 0, 0, 0, 16],
            research_room: 184,
            spies: Spies {
                risk: 3,
                contacts: 3,
                most_cost: 150,
                least_cost: 120,
                ..Spies::default()
            },
            ..Input::default()
        };
        assert_eq!(target(1, 875, 2017), 1160);
        let plans = (0..200).map(|seed| plan(&i, &mut GameRng::new(seed)));
        let money: std::collections::BTreeSet<i64> = plans.map(|p| p[INTELLIGENCE]).collect();
        assert_eq!(money.into_iter().collect::<Vec<_>>(), [575, 2013]);
        // The planets' military spending within its cap: the policy's target.
        let calm = Input {
            planet_military: 100,
            ..i
        };
        let items = plan(&calm, &mut GameRng::new(1));
        assert!(items.iter().sum::<i64>() <= 1160, "{items:?}");
    }

    #[test]
    fn spy_money_counts_in_the_militarys_band() {
        let mut i = Input {
            planet_spending: 1000,
            planet_military: 100,
            military_floor: 25,
            military_cap: 50,
            ..Input::default()
        };
        assert_eq!(military(&i, 1000), (400, 900, 900));
        // A quarter and a half of last turn's spy money come on top.
        i.items[INTELLIGENCE] = 400;
        assert_eq!(military(&i, 1000), (500, 1100, 1100));
    }

    #[test]
    fn unrest_is_bought_worst_first_then_by_its_share() {
        let mut i = Input {
            available: 1000,
            treasury: 1000,
            income: 1000,
            policy: 1,
            military_cap: 0,
            unrest: [40, 100, 1000],
            ..Input::default()
        };
        // Target 1000. A tenth of what is left each round, as the worst
        // planets cost less than that: 100, 60 and 36.
        let items = plan(&i, &mut GameRng::new(1));
        assert_eq!(items[3], 196);
        // The worst planets are bought out at once when they cost more.
        i.unrest = [300, 0, 0];
        assert_eq!(plan(&i, &mut GameRng::new(1))[3], 300);
        // Never more than all the planets cost.
        i.unrest = [0, 0, 57];
        assert_eq!(plan(&i, &mut GameRng::new(1))[3], 57);
        // Under 10 is dropped.
        i.income = 30;
        i.treasury = 30;
        i.available = 30;
        i.unrest = [0, 0, 9];
        assert_eq!(plan(&i, &mut GameRng::new(1))[3], 0);
    }

    #[test]
    fn computers_buy_spies_for_their_contacts() {
        let s = Spies {
            risk: 1,
            places: 3,
            contacts: 2,
            turn: 9,
            free: 2,
            most_cost: 150,
            least_cost: 100,
            ..Spies::default()
        };
        // Four for each of two contacts, at least 5 more (8 more), less
        // the 3 places: 13.
        assert_eq!(spies_wanted(&s), 13);
        // The New Orions want at most their turn over 47.
        let n = Spies {
            new_orions: true,
            ..s.clone()
        };
        assert_eq!(spies_wanted(&n), 0);
        // Turn 100: two each, 4, then 5 more, less 3.
        assert_eq!(spies_wanted(&Spies { turn: 100, ..n }), 6);
        // A research goal wants one more, but only when it wants any.
        let goal = Spies {
            goal: true,
            ..s.clone()
        };
        assert_eq!(spies_wanted(&goal), 14);
        let full = Spies {
            places: 20,
            ..goal.clone()
        };
        assert_eq!(spies_wanted(&full), 0);
        let i = Input {
            computer: true,
            available: 3000,
            treasury: 1000,
            income: 1000,
            policy: 1,
            spies: s,
            ..Input::default()
        };
        // Target 1000, nothing spent: two twentieths of it (100), plus
        // half of it one time in ten.
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            seen.insert(plan(&i, &mut GameRng::new(seed))[INTELLIGENCE]);
        }
        assert_eq!(seen, [100, 600].into_iter().collect());
        // Under the cheapest spy, nothing.
        let poor = Input {
            spies: Spies {
                least_cost: 101,
                ..i.spies.clone()
            },
            ..i.clone()
        };
        assert_eq!(plan(&poor, &mut GameRng::new(2))[INTELLIGENCE] % 600, 0);
        // A person draws nothing and buys no spies.
        let person = Input {
            computer: false,
            ..i
        };
        let mut rng = GameRng::new(3);
        assert_eq!(plan(&person, &mut rng)[INTELLIGENCE], 0);
        assert_eq!(
            rng.range_i64(0, 1 << 30),
            GameRng::new(3).range_i64(0, 1 << 30)
        );
    }

    #[test]
    fn computers_in_debt_cut_spies_then_maintenance() {
        // It can draw on 2,000; nine tenths is 1,800 and three quarters
        // 1,500. At -1,800 nothing is cut.
        assert_eq!(debt_cut(-1700, -100, 1000), 0);
        // At -1,900: 100 below nine tenths, 400 below three quarters,
        // and twice the net is 200. The larger of 100 and 200.
        assert_eq!(debt_cut(-1800, -100, 1000), 200);
        // A small net leaves what it is below nine tenths.
        assert_eq!(debt_cut(-1895, -5, 1000), 100);
        // A net above 0 counts by its size too.
        assert_eq!(debt_cut(-2400, 300, 1000), 600);
        let mut fixed = [0; ITEMS];
        fixed[INTELLIGENCE] = 30;
        fixed[MAINTENANCE] = 250;
        let i = Input {
            computer: true,
            available: 100,
            treasury: -1800,
            income: 50,
            policy: 1,
            net: -100,
            gross: 1000,
            fixed,
            planet_spending: 100,
            military_floor: 10,
            military_cap: 30,
            ..Input::default()
        };
        // 200 to cut: all 30 of the spies' upkeep, then 170 of
        // maintenance. Nothing goes to the sliders.
        let items = plan(&i, &mut GameRng::new(1));
        assert_eq!(items[INTELLIGENCE], 0);
        assert_eq!(items[MAINTENANCE], 80);
        assert_eq!(items[..4], [0; 4]);
        // A person in the same debt cuts nothing.
        let person = Input {
            computer: false,
            ..i
        };
        assert_eq!(plan(&person, &mut GameRng::new(1))[MAINTENANCE], 250);
    }

    #[test]
    fn tribute_paid_is_item_7_and_its_order_goes_when_it_changes() {
        let i = Input {
            computer: true,
            available: 3000,
            treasury: 1000,
            income: 1000,
            policy: 1,
            fixed: [0, 0, 0, 0, 0, 0, 0, 120, 0, 0],
            ..Input::default()
        };
        let items = plan(&i, &mut GameRng::new(1));
        assert_eq!(items[TRIBUTE], 120);
        assert_eq!(
            tribute_order(items[TRIBUTE], 0),
            Some(Command::TributeBudget { amount: 120 })
        );
        assert_eq!(tribute_order(120, 120), None);
        assert_eq!(tribute_order(0, 0), None);
    }

    #[test]
    fn money_lost_on_the_way_counts_as_spending() {
        let mut i = Input {
            military_floor: 50,
            military_cap: 75,
            ..Input::default()
        };
        // Half and three quarters of the 1000 it means to spend, then of
        // 1200.
        assert_eq!(military(&i, 1000), (500, 750, 750));
        i.lost = 200;
        assert_eq!(military(&i, 1000), (600, 900, 900));
    }

    #[test]
    fn unrest_costs_by_band() {
        let p = |u: i64, g: i64| crate::budget::Planet {
            unrest: Fixed::from_int(u),
            gross_product: g,
        };
        let costs =
            crate::budget::unrest_costs(&[p(60, 50), p(150, 10), p(25, 10), p(5, 0), p(0, 99)]);
        // 30 + 10 (unrest at most 100); 2.5 up to 3; 5% of 1.
        assert_eq!(costs, [40, 3, 1]);
    }
}
