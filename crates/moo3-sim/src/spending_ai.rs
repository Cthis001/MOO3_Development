//! How a computer planet splits its budget (`0x64c910`, at the end of the
//! planet governor's turn): a band for the military from the war footing,
//! what the first three items of each build queue, research and
//! terraforming would cost, and, when the money is short, three weighted
//! rounds. The result is the planet's spending shares (order 6). See
//! `docs/reverse-engineering/planet-governor.md`, "The spending split".
//!
//! A person's own orders for the shares are kept some turns
//! ([`crate::government::KeptOrder`]) and hold the split in bands
//! ([`Request`]).

use moo3_core::Fixed;

use crate::spending::{CATEGORIES, IMPROVEMENTS, MILITARY, PLANETARY, RESEARCH, TERRAFORMING};

/// Categories the split sets (0 to 5; category 6 is left alone).
pub const SET: usize = CATEGORIES - 1;
/// Items of each queue the split prices (`0x923398`).
pub const ITEMS: usize = 3;
/// The order money left over after a round's weighted shares goes in
/// (`0x9233d0`).
const LEFTOVER_ORDER: [usize; 5] = [IMPROVEMENTS, PLANETARY, MILITARY, TERRAFORMING, RESEARCH];
/// The order amounts are cut in when the budget cannot pay the fixed ones
/// (`0x9233e8`).
const CUT_ORDER: [usize; 5] = [TERRAFORMING, RESEARCH, PLANETARY, MILITARY, IMPROVEMENTS];
/// Terraforming's least weight (`TFormVal`'s goal is never scored, so it
/// is this).
const TERRAFORM_WEIGHT: i64 = 50;

/// A band a category's amount is held in (`0x61bb00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Band {
    /// The amount asked for; the military's own band asks for its top.
    mid: i64,
    lo: i64,
    hi: i64,
}

fn clamp(x: i64, band: Option<Band>) -> i64 {
    match band {
        Some(b) => x.min(b.hi).max(b.lo),
        None => x,
    }
}

/// A person's kept order for one of the planet's shares (`0x61b720`, order
/// 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub category: u8,
    /// Its share, in thousandths.
    pub share: i64,
    /// Its weight, rounded up. From 10 up the amount is held still; each
    /// point below lets it move 10 thousandths more either way.
    pub weight: i64,
}

impl Request {
    /// The AU it asks for, of a budget of `b`.
    pub fn amount(&self, b: i64) -> i64 {
        self.band(b).mid.max(0)
    }

    /// The band it holds its category's amount in, of a budget of `b`.
    fn band(&self, b: i64) -> Band {
        let part = |share: i64| (share * b / 1000).min(b);
        let share = self.share.min(1000);
        let mid = part(share);
        let room = (10 - self.weight) * 10;
        if room < 1 {
            return Band {
                mid,
                lo: mid,
                hi: mid,
            };
        }
        Band {
            mid,
            lo: part((share - room).max(0)),
            hi: part((share + room).min(1000)),
        }
    }
}

/// The shares a person's kept orders ask for the three queues, before the
/// split moves any of them: the least that pays each order's AU (slot 252).
/// The original counts the clean-up of what they build with their money
/// (slot 128, `0x6a0780`), and that is paid out of the same money
/// ([`crate::spending::build_money`]), so an order brings less pollution than
/// its AU spent on building alone.
pub fn asked_shares(requests: &[Request], budget: i64) -> [u16; CATEGORIES] {
    let mut out = [0u16; CATEGORIES];
    for r in requests {
        let k = usize::from(r.category);
        if (MILITARY..=IMPROVEMENTS).contains(&k) {
            let share = share_for(r.amount(budget), budget);
            out[k] = u16::try_from(share.min(1000)).unwrap_or(0);
        }
    }
    out
}

/// What the split reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitInput {
    /// The budget to split (planet slot 245), at least 1.
    pub budget: i64,
    /// What it can spend once its pollution, and what the spending makes,
    /// is cleaned up (slot 244, [`crate::pollution::Pollution::spendable`]).
    /// Under 1 the split gives up, as with the budget.
    pub cleaned: i64,
    /// The planet's fixed costs (slot 187), already off the budget: they
    /// come off the target too.
    pub fixed: i64,
    /// The planet's pollution: what it builds adds clean-up to what it
    /// wants.
    pub pollution: crate::pollution::Pollution,
    /// The planet's balance (colony `+0x88`).
    pub balance: i64,
    /// Its own tax income (planet `+0x30`).
    pub income: i64,
    /// The grants it got last turn (`+0x3c`), income too for the target
    /// (planet slot 34).
    pub granted: i64,
    /// Its gross product (`+0x34`).
    pub gross_product: i64,
    /// The owner's spending policy (empire `+0x150`).
    pub policy: u8,
    /// `MilSpendingFloor` and `MilSpendingCap` for the owner's war footing,
    /// in percent.
    pub military_floor: Fixed,
    pub military_cap: Fixed,
    /// What the planet's military already costs in upkeep (slot 251 for
    /// category 1, colony `+0xa2`): it comes off both ends of the
    /// military's band.
    pub military_upkeep: i64,
    /// What the first three items of each queue cost, by round (from
    /// [`queue_money`]): military, planetary, improvements.
    pub queue_costs: [[i64; ITEMS]; 3],
    /// The governor's priorities of those items (`tAIPlanet +0x30`).
    pub weights: [[i64; ITEMS]; 3],
    /// Research capacity (slot 182) and the money it takes to buy it all
    /// (slot 366 of the capacity).
    pub research_capacity: i64,
    pub research_want: i64,
    /// What terraforming would take this turn: the cost of one step,
    /// at most what finishing costs; 0 when it is not possible.
    pub terraform_want: i64,
    /// Whether industry capacity is under 15 and the improvement queue
    /// starts with an industry area.
    pub factory_first: bool,
    /// The person's kept orders for the planet's shares.
    pub requests: Vec<Request>,
    /// What those orders would build, in AU: its clean-up comes off the
    /// target ([`asked_shares`]).
    pub asked_building: i64,
}

/// What a queue's item still needs, as the split sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueItem {
    /// Build points left (item `+0x10` less `+0x1c`).
    pub left: i64,
}

/// The money the first three items of each queue need, by round
/// (`0x64c140`). Round `i` prices each queue's item `i` on top of the
/// points of the earlier rounds, through `money` (slot 364); when the
/// round as a whole costs more than its items one by one, the difference
/// is shared by `max(items, weight)` of each queue.
///
/// The original walks each queue's ring list one step a round whether or
/// not the queue has an item there, so a queue shorter than the rounds
/// passes its end marker and starts again: with one item, rounds 0 and 2
/// both price it (`i % (len + 1)`). Kept as the original does it.
pub fn queue_money(
    queues: [&[QueueItem]; 3],
    weights: &[[i64; ITEMS]; 3],
    money: impl Fn(i64) -> i64,
) -> [[i64; ITEMS]; 3] {
    let mut out = [[0i64; ITEMS]; 3];
    let counts = queues.map(|q| q.len().min(ITEMS) as i64);
    let rounds = counts.iter().copied().max().unwrap_or(0) as usize;
    let mut spent = 0i64;
    let mut points = 0i64;
    for i in 0..rounds {
        let mut sum = 0i64;
        for (q, queue) in queues.iter().enumerate() {
            let Some(item) = queue.get(i % (queue.len() + 1)) else {
                continue;
            };
            if item.left < 1 {
                continue;
            }
            sum += item.left;
            let m = money(item.left + points);
            if spent < m {
                out[q][i] = m - spent;
            }
        }
        let whole = money(sum + points);
        let round = if spent < whole { whole - spent } else { 0 };
        let each: i64 = (0..3).map(|q| out[q][i]).sum();
        if each < round {
            let shares: [i64; 3] = std::array::from_fn(|q| weights[q][i].max(counts[q]));
            let total = shares.iter().sum::<i64>().max(1);
            let ratio = Fixed::from_int(round - each)
                .checked_div(Fixed::from_int(total))
                .unwrap_or(Fixed::ZERO);
            for q in 0..3 {
                out[q][i] += (Fixed::from_int(shares[q]) * ratio).trunc();
            }
        }
        spent += round;
        points += sum;
    }
    out
}

/// The money the planet aims to spend (`0x64c910`), by the empire's
/// spending policy (`+0x150`). Spending and savings aim at the budget, up
/// to 120% or 88% of the income. Balanced (the default) takes the income,
/// moved a quarter of the way toward the balance when the balance is
/// larger, else a fifth of the way down (but not below half the income),
/// through the original's ratio in thousandths. 100 without income.
fn target(income: i64, balance: i64, budget: i64, policy: u8) -> i64 {
    let inc = income as u32;
    if inc == 0 {
        return 100;
    }
    if policy == crate::empire::SPENDING || policy == crate::empire::SAVINGS {
        // The budget in thousandths of the income, capped, times the
        // income (`0x7bd320`, signed 64-bit division).
        let r = (i64::from(budget as i32) * 1000 / i64::from(inc)) as u32;
        let cap = if policy == crate::empire::SPENDING {
            1200
        } else {
            880
        };
        let m = i64::from(r.min(cap) as i32);
        return (i64::from(inc as i32) * m / 1000) as i32 as i64;
    }
    let bal = balance as u32;
    let d = i64::from((bal as i32).wrapping_sub(inc as i32));
    let aim = if inc < bal {
        inc.wrapping_add(((d * 25) / 100) as i32 as u32)
    } else if inc == bal {
        inc
    } else {
        let down = inc.wrapping_add(((d * 20) / 100) as i32 as u32);
        down.max(inc >> 1)
    };
    let ratio = (u64::from(aim) * 1000 / u64::from(inc)) as u32;
    (u64::from(inc) * u64::from(ratio) / 1000) as u32 as i32 as i64
}

/// The military band in money: the floor and cap moved a quarter of the
/// way toward each other (the low end at least 5%), of the target, each
/// end less what the military's upkeep already takes, at least 0
/// (`0x64d870`, slot 251 with category 1).
fn military_band(s: i64, floor: Fixed, cap: Fixed, upkeep: i64) -> Band {
    let (mut lo, mut hi) = (floor.trunc(), cap.trunc());
    if hi < lo {
        lo = 0;
        hi = 0;
    }
    let lo = Fixed::from_int(lo.max(0)).div_int(100);
    let hi = Fixed::from_int(hi.min(100)).div_int(100);
    let low = (lo + (hi - lo).div_int(4)).max(Fixed::from_int(5).div_int(100));
    let high = lo + ((hi - lo) * Fixed::from_int(3)).div_int(4);
    let s = Fixed::from_int(s);
    let hi = ((s * high).trunc() - upkeep).max(0);
    Band {
        mid: hi,
        lo: ((s * low).trunc() - upkeep).max(0),
        hi,
    }
}

/// The smallest share, in thousandths, that gives at least `amount` of
/// `budget` (planet slot 252, `0x69b2c0`; it gives up after ten steps).
pub fn share_for(amount: i64, budget: i64) -> i64 {
    if amount <= 0 || budget <= 0 {
        return 0;
    }
    let mut s = (Fixed::from_int(amount) * Fixed::from_int(1000))
        .div_int(budget)
        .trunc();
    let mut i = 0;
    while s * budget / 1000 < amount && i < 10 {
        s += 1;
        i += 1;
    }
    s
}

/// Cut the amounts until they fit the budget (`0x64f140`): first down to
/// each band's floor, in [`CUT_ORDER`], then to nothing.
fn cut(amounts: &mut [i64; CATEGORIES], bands: &[Option<Band>; CATEGORIES], budget: i64) {
    let mut total: i64 = amounts[1..].iter().sum();
    for &k in &CUT_ORDER {
        let over = total - budget;
        let floor = bands[k].map_or(0, |b| b.lo);
        let keep = amounts[k] - over;
        if keep > 0 && floor <= keep {
            amounts[k] = keep;
            return;
        }
        let was = amounts[k];
        amounts[k] = floor.max(0);
        total -= was - amounts[k];
        if total <= budget {
            return;
        }
    }
    for &k in &CUT_ORDER {
        let over = total - budget;
        let keep = amounts[k] - over;
        if keep > 0 {
            amounts[k] = keep;
            return;
        }
        total -= amounts[k];
        amounts[k] = 0;
        if total <= budget {
            return;
        }
    }
}

/// What a planet short of income asks its empire for at least to reach
/// (AU a turn).
const ASK_INCOME: i64 = 1000;

/// What the split comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    /// The shares, in thousandths, of categories 0 to 5.
    pub shares: [i64; SET],
    /// The money the planet asks its empire for.
    pub ask: i64,
    /// The money that goes to research, and the capacity it was set
    /// against: above it the planet asks for better research
    /// ([`crate::research_requests::capacity_asks`]).
    pub research: i64,
    pub capacity: i64,
}

/// The spending shares, in thousandths, for categories 0 to 5.
pub fn split(i: &SplitInput) -> [i64; SET] {
    split_and_ask(i).shares
}

/// The shares, and the money the planet asks its empire for (`0x64c780`,
/// 0 for none): what its income lacks of [`ASK_INCOME`]; 1000 more than
/// its debt when that is over twice its gross product; and when its money
/// pays for all it wants, instead of those, twice that less its balance.
pub fn split_and_ask(i: &SplitInput) -> Split {
    let mut ask = (ASK_INCOME - i.income).max(0);
    let mut amounts = [0i64; CATEGORIES];
    let mut bands: [Option<Band>; CATEGORIES] = [None; CATEGORIES];
    let b = i.budget;
    let deep_debt = i.balance < 0 && -i.balance > 2 * i.gross_product;
    if deep_debt {
        ask = ask.max(ASK_INCOME - i.balance);
    } else if b >= 1 && i.cleaned >= 1 {
        ask = plan(i, &mut amounts, &mut bands).unwrap_or(ask);
    }
    Split {
        shares: shares(&amounts, &bands, b.max(1)),
        ask,
        research: amounts[RESEARCH],
        capacity: i.research_capacity,
    }
}

fn total(amounts: &[i64; CATEGORIES]) -> i64 {
    amounts.iter().sum()
}

/// Set the amounts. Returns what the planet asks its empire for when that
/// is not what its income lacks: when its money covers all it wants, or a
/// person has fixed every share.
fn plan(
    i: &SplitInput,
    amounts: &mut [i64; CATEGORIES],
    bands: &mut [Option<Band>; CATEGORIES],
) -> Option<i64> {
    let b = i.budget;
    for r in &i.requests {
        if let Some(band) = bands.get_mut(usize::from(r.category)) {
            *band = Some(r.band(b));
        }
    }
    for (amount, band) in amounts.iter_mut().zip(&*bands).skip(1) {
        *amount = band.map_or(0, |b| b.mid.max(0));
    }
    // The clean-up of what is asked for so far, over that of nothing
    // (`0x64c890`).
    let fixed = i.fixed + i.pollution.cost(i.asked_building) - i.pollution.cost(0);
    let held = |b: &Option<Band>| b.is_some_and(|b| b.lo == b.mid && b.mid == b.hi);
    if bands[1..=RESEARCH].iter().all(held) {
        // Nothing left to decide.
        let sum = total(amounts);
        if b < sum {
            cut(amounts, bands, b);
        }
        let over = sum + fixed - (i.income + i.granted);
        return (over > 0).then_some(over);
    }
    // The target, less fixed costs and pollution clean-up.
    let aim = target(i.income + i.granted, i.balance, b, i.policy) - fixed;
    let s = b.min(aim.max(0));
    let own = military_band(s, i.military_floor, i.military_cap, i.military_upkeep);
    let asked = bands[MILITARY];
    let band = asked.map_or(own, |asked| narrowed(asked, own));
    bands[MILITARY] = Some(band);
    amounts[MILITARY] = clamp(band.lo, bands[MILITARY]);
    let mut sum = total(amounts);
    if sum == b {
        return None;
    }
    if b < sum {
        cut(amounts, bands, b);
        return None;
    }
    if i.factory_first && b > sum {
        amounts[IMPROVEMENTS] = clamp(amounts[IMPROVEMENTS] + (b - sum), bands[IMPROVEMENTS]);
        sum = total(amounts);
    }
    if amounts[MILITARY] < band.lo {
        let others = sum - amounts[MILITARY];
        amounts[MILITARY] = if s < others + band.lo && b < others + band.lo {
            (b - others).max(0)
        } else {
            band.lo
        };
        sum = total(amounts);
    }
    if s <= sum {
        return None;
    }
    // What each category would like.
    let wanted = |q: usize| i.queue_costs[q].iter().sum::<i64>();
    let military_raw = wanted(0);
    let military = clamp(military_raw, bands[MILITARY]);
    let planetary = clamp(wanted(1), bands[PLANETARY]);
    let improvements = clamp(wanted(2), bands[IMPROVEMENTS]);
    let research = clamp(i.research_want, bands[RESEARCH]);
    let terraform = i.terraform_want.max(0);
    // Cleaning up after the building (slot 131, `0x6a0980`). The rounds
    // below leave it out; with money for everything, each queue gets a
    // third of it on top.
    let clean = i.pollution.extra(military + planetary + improvements);
    let want = military + planetary + improvements + research + terraform + clean;
    if s < want {
        rounds(i, amounts, bands, s, research, terraform);
    } else {
        amounts[MILITARY] = clamp(military + clean / 3, bands[MILITARY]).max(0);
        amounts[PLANETARY] = clamp(planetary + clean / 3, bands[PLANETARY]).max(0);
        amounts[IMPROVEMENTS] = clamp(improvements + clean / 3, bands[IMPROVEMENTS]).max(0);
        amounts[RESEARCH] = clamp(research, bands[RESEARCH]).max(0);
        amounts[TERRAFORMING] = clamp(terraform, bands[TERRAFORMING]).max(0);
        let mut rest = s - total(amounts) - clean;
        // The rest goes to terraforming while the climate can still
        // improve (its class is not 0, which "possible" already says).
        if rest > 0 && terraform > 0 {
            amounts[TERRAFORMING] = clamp(terraform + rest, bands[TERRAFORMING]).max(0);
            rest = s - total(amounts) - clean;
        }
        if rest > 0 {
            amounts[RESEARCH] = clamp(research + rest, bands[RESEARCH]).max(0);
        }
    }
    rebalance(i, amounts, bands, (military_raw, asked.is_some()));
    (s >= want).then_some((2 * want - i.balance).max(0))
}

/// A person's band for the military with the war footing's own: where they
/// overlap, else the nearest end of the person's.
fn narrowed(asked: Band, own: Band) -> Band {
    let (lo, hi) = if own.lo >= asked.hi {
        (asked.hi, asked.hi)
    } else if own.hi <= asked.lo {
        (asked.lo, asked.lo)
    } else {
        (asked.lo.max(own.lo), asked.hi.min(own.hi))
    };
    Band { lo, hi, ..asked }
}

/// Three rounds of the first, second and third items' wants, shared by
/// weight when the money left is short.
fn rounds(
    i: &SplitInput,
    amounts: &mut [i64; CATEGORIES],
    bands: &[Option<Band>; CATEGORIES],
    s: i64,
    research: i64,
    terraform: i64,
) {
    let cap = |k: usize| bands[k].map_or(i64::from(i32::MAX), |b| b.hi);
    let mut want = [[0i64; ITEMS]; CATEGORIES];
    for (q, k) in [MILITARY, PLANETARY, IMPROVEMENTS].into_iter().enumerate() {
        for (slot, &cost) in want[k].iter_mut().zip(&i.queue_costs[q]) {
            *slot = cap(k).min(cost);
        }
    }
    want[TERRAFORMING] = [cap(TERRAFORMING).min(terraform); ITEMS];
    want[RESEARCH] = [research / 2, research / 4, research / 4].map(|v| cap(RESEARCH).min(v));
    let w = Fixed::from_int(TERRAFORM_WEIGHT);
    let mut weight = [[Fixed::ZERO; ITEMS]; CATEGORIES];
    for (q, k) in [MILITARY, PLANETARY, IMPROVEMENTS].into_iter().enumerate() {
        weight[k] = i.weights[q].map(Fixed::from_int);
    }
    weight[TERRAFORMING] = [w, w.div_int(2), w.div_int(2)];
    weight[RESEARCH] = [75, 75, 50].map(Fixed::from_int);
    for r in 0..ITEMS {
        let left = (s - total(amounts)).max(0);
        if left == 0 {
            break;
        }
        let round_want: i64 = (1..=RESEARCH).map(|k| want[k][r]).sum();
        if left < round_want {
            let total_weight = (1..=RESEARCH)
                .filter(|&k| want[k][r] != 0)
                .fold(Fixed::ZERO, |a, k| a + weight[k][r]);
            let mut unit = Fixed::from_int(left);
            if total_weight != Fixed::ZERO {
                unit = unit.checked_div(total_weight).unwrap_or(Fixed::ZERO);
            }
            let mut leftover = 0i64;
            let mut more = [0i64; CATEGORIES];
            for k in 1..=RESEARCH {
                if want[k][r] == 0 {
                    continue;
                }
                let share = (Fixed::from_int(amounts[k]) + unit * weight[k][r]).trunc();
                let full = amounts[k] + want[k][r];
                amounts[k] = clamp(full.min(share), bands[k]).max(0);
                leftover += share - amounts[k];
                more[k] = if amounts[k] < full {
                    full - amounts[k]
                } else if k == RESEARCH {
                    research / 2
                } else {
                    0
                };
            }
            if leftover > 0 {
                for &k in &LEFTOVER_ORDER {
                    if more[k] == 0 {
                        continue;
                    }
                    let old = amounts[k];
                    let add = if leftover < 4 { leftover } else { leftover / 2 };
                    amounts[k] = clamp((old + more[k]).min(old + add), bands[k])
                        .max(0)
                        .max(old);
                    leftover -= amounts[k] - old;
                    if leftover < 1 {
                        break;
                    }
                }
            }
        } else {
            for k in 1..=RESEARCH {
                amounts[k] = clamp(amounts[k] + want[k][r], bands[k]).max(0);
            }
        }
    }
}

/// Money moves from research to the military when the military gets less
/// than its queue wants and research more than three times its capacity.
fn rebalance(
    i: &SplitInput,
    amounts: &mut [i64; CATEGORIES],
    bands: &mut [Option<Band>; CATEGORIES],
    (military_want, asked): (i64, bool),
) {
    let (m, r) = (amounts[MILITARY], amounts[RESEARCH]);
    let capacity = i.research_capacity;
    if !(m < military_want && m < r && r > 3 * capacity) {
        return;
    }
    let x = (r - 2 * capacity)
        .min(r / 2)
        .min((r - m) / 2)
        .min(military_want - m);
    if x == 0 {
        return;
    }
    amounts[RESEARCH] = clamp(r - x, bands[RESEARCH]);
    let moved = r - amounts[RESEARCH];
    if moved == 0 {
        return;
    }
    // The band the split set for the military is dropped; a person's opens
    // up to as far above their share as its floor is below.
    bands[MILITARY] = bands[MILITARY].filter(|_| asked).map(|mut band| {
        if band.hi < band.mid {
            let top = 2 * band.mid - band.lo;
            if top <= i.budget {
                band.hi = top;
            } else if i.budget > 0 {
                band.hi = i.budget;
            }
        }
        band
    });
    amounts[MILITARY] = clamp(m + moved, bands[MILITARY]);
    // What it has no room for goes back.
    let back = moved - (amounts[MILITARY] - m);
    if back > 0 {
        let research = (amounts[RESEARCH] + back).max(0);
        amounts[RESEARCH] = clamp(research, bands[RESEARCH]);
    }
}

/// Each category's share of the budget (slot 252), cut to 1000 in all:
/// evenly, first above each band's floor, then into it.
fn shares(amounts: &[i64; CATEGORIES], bands: &[Option<Band>; CATEGORIES], b: i64) -> [i64; SET] {
    let mut s: [i64; SET] = std::array::from_fn(|k| share_for(amounts[k], b));
    let sum: i64 = s.iter().sum();
    if sum <= 1000 {
        return s;
    }
    let mut floor = [0i64; SET];
    let mut room = [0i64; SET];
    for k in 0..SET {
        if let Some(band) = bands[k] {
            if s[k] > 0 {
                floor[k] = band.lo * 1000 / b;
            }
        }
        room[k] = if s[k] < 1 { 0 } else { s[k] - floor[k] };
    }
    let mut over = sum - 1000;
    for pass in 0..2 {
        for _ in 0..SET {
            if over < 1 {
                break;
            }
            let n = room.iter().filter(|&&v| v != 0).count() as i64;
            if n == 0 {
                break;
            }
            let each = (over + n - 1) / n;
            for k in 0..SET {
                if s[k] > 0 {
                    let c = room[k].min(each);
                    over -= c;
                    s[k] -= c;
                    room[k] -= c;
                }
            }
        }
        if pass == 0 && over > 0 {
            for k in 0..SET {
                room[k] += floor[k];
                floor[k] = 0;
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> SplitInput {
        SplitInput {
            budget: 1000,
            cleaned: 1000,
            balance: 400,
            income: 600,
            gross_product: 800,
            policy: crate::empire::BALANCED,
            military_floor: Fixed::from_int(10),
            military_cap: Fixed::from_int(30),
            research_capacity: 50,
            pollution: crate::pollution::Pollution {
                per_unit: Fixed::ZERO,
                ..Default::default()
            },
            ..SplitInput::default()
        }
    }

    #[test]
    fn no_money_past_the_cleaning_gives_up() {
        let mut i = input();
        i.queue_costs = [[50; ITEMS]; 3];
        assert_ne!(split_and_ask(&i).shares, [0; 6]);
        i.cleaned = 0;
        let s = split_and_ask(&i);
        assert_eq!(s.shares, [0; 6]);
        // It still asks for what its income lacks.
        assert_eq!(s.ask, 400);
    }

    #[test]
    fn the_military_upkeep_comes_off_its_band() {
        // A target of 1000 with a floor of 10% and a cap of 30%: 15% and
        // 25% (a hair under, in the game's fixed point), less 60 of
        // upkeep, and never below 0.
        let band = |lo, hi| Band { mid: hi, lo, hi };
        let (lo, hi) = (Fixed::from_int(10), Fixed::from_int(30));
        assert_eq!(military_band(1000, lo, hi, 0), band(149, 249));
        assert_eq!(military_band(1000, lo, hi, 60), band(89, 189));
        assert_eq!(military_band(1000, lo, hi, 400), band(0, 0));
        // In the split, the floor the military starts at drops with it.
        let mut i = input();
        i.queue_costs = [[0; ITEMS]; 3];
        let paid = |i: &SplitInput| split(i)[MILITARY];
        let without = paid(&i);
        i.military_upkeep = 60;
        assert!(paid(&i) < without, "{} {}", paid(&i), without);
    }

    #[test]
    fn the_target_leans_toward_the_balance() {
        // A quarter of the way up, a fifth of the way down, not below
        // half the income.
        // Through a ratio in thousandths, truncated twice.
        assert_eq!(target(600, 1000, 0, 1), 699);
        assert_eq!(target(600, 600, 0, 1), 600);
        assert_eq!(target(600, 100, 0, 1), 499);
        assert_eq!(target(600, 0, 0, 1), 480);
        assert_eq!(target(1000, 0, 0, 1), 800);
        assert_eq!(target(0, 500, 0, 1), 100);
        // A negative balance compares as a huge unsigned one, and the
        // quarter step down wraps: the target is huge.
        assert_eq!(target(600, -5000, 0, 1), 1_717_986_118);
    }

    #[test]
    fn spending_and_savings_aim_at_the_budget() {
        use crate::empire::{SAVINGS, SPENDING};
        // Within the caps the budget itself, truncated through
        // thousandths of the income.
        assert_eq!(target(600, 0, 500, SPENDING), 499);
        assert_eq!(target(600, 0, 500, SAVINGS), 499);
        // Capped at 120% and 88% of the income.
        assert_eq!(target(600, 0, 2000, SPENDING), 720);
        assert_eq!(target(600, 0, 2000, SAVINGS), 528);
        assert_eq!(target(0, 0, 2000, SAVINGS), 100);
        let mut i = input();
        i.policy = SAVINGS;
        assert_ne!(split(&i), split(&input()));
    }

    #[test]
    fn shares_are_the_least_that_pay_the_amount() {
        assert_eq!(share_for(333, 1000), 333);
        assert_eq!(share_for(100, 3), 33_334);
        assert_eq!(share_for(10, 3000), 4);
        assert_eq!(share_for(0, 3000), 0);
    }

    #[test]
    fn queue_money_prices_each_round_on_the_last() {
        let a = [QueueItem { left: 10 }, QueueItem { left: 10 }];
        let b = [QueueItem { left: 5 }];
        // Two money a point for the first 12, then three.
        let money = |p: i64| if p <= 12 { 2 * p } else { 24 + 3 * (p - 12) };
        let w = [[0; ITEMS]; 3];
        let out = queue_money([&a, &b, &[]], &w, money);
        // Round 0: 20 and 10 alone; together 15 points cost 33, and the
        // 3 more go by item counts (2 and 1).
        assert_eq!(out[0][0], 22);
        assert_eq!(out[1][0], 11);
        // Round 1: 10 points on top of 15 cost 30.
        assert_eq!(out[0][1], 30);
    }

    #[test]
    fn a_short_queue_comes_round_again_in_a_later_round() {
        let a = [QueueItem { left: 10 }; 3];
        let b = [QueueItem { left: 2 }];
        let money = |p: i64| p;
        let w = [[0; ITEMS]; 3];
        let out = queue_money([&a, &b, &[]], &w, money);
        // The one item is priced in round 0, passed over in round 1 (the
        // list's end), and priced again in round 2.
        assert_eq!(out[1], [2, 0, 2]);
        assert_eq!(out[0], [10, 10, 10]);
    }

    #[test]
    fn plenty_of_money_buys_every_want_and_the_rest_goes_to_research() {
        let mut i = input();
        i.queue_costs = [[50, 0, 0], [30, 0, 0], [100, 0, 0]];
        i.research_want = 200;
        let s = split(&i);
        // The balance is below the income, so the target is a fifth of
        // the way down: 559. The military's band is 15% to 25% of it, 83
        // to 139, and its queue wants 50, so 83; planetary 30,
        // improvements 100, research 200 and the 146 left.
        assert_eq!(s[MILITARY], 83);
        assert_eq!(s[PLANETARY], 30);
        assert_eq!(s[IMPROVEMENTS], 100);
        assert_eq!(s[RESEARCH], 346);
        assert_eq!(s[0], 0);
    }

    #[test]
    fn building_also_wants_its_clean_up() {
        let mut i = input();
        i.queue_costs = [[50, 0, 0], [30, 0, 0], [100, 0, 0]];
        i.research_want = 200;
        // An AU of building makes 1 of pollution, and the planet absorbs
        // 113: of the 213 wanted (83 for the military), 100 are to clean.
        i.pollution = crate::pollution::Pollution {
            base: Fixed::from_int(-113),
            ..Default::default()
        };
        let s = split(&i);
        // A third of that for each queue; with the 100 taken off what is
        // left too, research gets only what it wants.
        assert_eq!(s, [0, 116, 63, 133, 0, 200]);
        // The whole want is 513.
        assert_eq!(split_and_ask(&i).ask, 2 * 513 - 400);
    }

    #[test]
    fn a_short_budget_is_shared_by_weight() {
        let mut i = input();
        i.queue_costs = [[0, 0, 0], [400, 0, 0], [400, 0, 0]];
        i.weights = [[0; ITEMS], [10, 0, 0], [30, 0, 0]];
        i.research_want = 200;
        let s = split(&i);
        // 559 to spend; the military floor takes 83, leaving 476 for
        // planetary (weight 10), improvements (30) and research (75, for
        // half its want, 100): 41, 124 and 100, with 210 over. The 210
        // goes by halves in the order improvements (+105), planetary
        // (+52), research (+26). The second round gives research the 28
        // left of its next 50, less a truncation.
        assert_eq!(s, [0, 83, 93, 229, 0, 153]);
        let spent: i64 = s.iter().sum();
        assert!(spent <= 559);
    }

    #[test]
    fn deep_debt_spends_nothing() {
        let mut i = input();
        i.balance = -2000;
        assert_eq!(split(&i), [0; SET]);
    }

    #[test]
    fn grants_raise_the_target_but_not_what_is_asked() {
        let mut i = input();
        i.granted = 200;
        // The target is 639 rather than 559: 800 a fifth of the way down
        // to 400, through thousandths.
        let more: i64 = split(&i).iter().sum();
        let less: i64 = split(&input()).iter().sum();
        assert!(more > less, "{more} {less}");
        i.research_want = 5000;
        let mut plain = input();
        plain.research_want = 5000;
        assert_eq!(split_and_ask(&i).ask, split_and_ask(&plain).ask);
    }

    #[test]
    fn planets_ask_for_what_they_lack() {
        // It cannot pay for all it wants: up to an income of 1000.
        let mut i = input();
        i.research_want = 5000;
        assert_eq!(split_and_ask(&i).ask, 400);
        i.income = 1200;
        assert_eq!(split_and_ask(&i).ask, 0);
        // It can: twice its wants, less its balance.
        let mut i = input();
        i.queue_costs = [[50, 0, 0], [30, 0, 0], [100, 0, 0]];
        i.research_want = 200;
        // Military 83 (its floor), 30, 100 and 200.
        assert_eq!(split_and_ask(&i).ask, 2 * 413 - 400);
        i.balance = 5000;
        i.budget = 5600;
        assert_eq!(split_and_ask(&i).ask, 0);
        // Deep in debt: 1000 more than the debt.
        let mut i = input();
        i.balance = -2000;
        let s = split_and_ask(&i);
        assert_eq!((s.shares, s.ask), ([0; SET], 3000));
    }

    #[test]
    fn a_persons_shares_hold_the_split() {
        let ask = |category: usize, share, weight| Request {
            category: category as u8,
            share,
            weight,
        };
        let mut i = input();
        i.queue_costs = [[50, 0, 0], [30, 0, 0], [100, 0, 0]];
        i.research_want = 200;
        assert_eq!(split(&i), [0, 83, 30, 100, 0, 346]);
        // Held still while the weight is 10 or more: planetary projects
        // get their 150, and research has that much less.
        i.requests = vec![ask(PLANETARY, 150, 30)];
        assert_eq!(split(&i), [0, 83, 150, 100, 0, 226]);
        // A weight of 8 lets it move 20 thousandths either way.
        i.requests = vec![ask(PLANETARY, 150, 8)];
        assert_eq!(split(&i), [0, 83, 130, 100, 0, 246]);
        // The military's own band (83 to 139) gives way to the person's.
        i.requests = vec![ask(MILITARY, 300, 30)];
        assert_eq!(split(&i)[MILITARY], 300);
        i.requests = vec![ask(MILITARY, 0, 30)];
        assert_eq!(split(&i)[MILITARY], 0);
        // With every share fixed there is nothing to split, whatever the
        // target; the planet asks for what its income does not cover.
        i.requests = (MILITARY..=RESEARCH).map(|k| ask(k, 180, 10)).collect();
        let s = split_and_ask(&i);
        assert_eq!((s.shares, s.ask), ([0, 180, 180, 180, 180, 180], 300));
        // More than the budget is cut in the usual order.
        i.requests = (MILITARY..=RESEARCH).map(|k| ask(k, 300, 10)).collect();
        assert_eq!(split(&i).iter().sum::<i64>(), 1000);
    }

    /// Lesath IV on turn 5 of a game of the original's, with the military's
    /// share kept at 155: the original leaves 562 AU to split and gives
    /// development 233 (logged as it loads the save).
    #[test]
    fn the_clean_up_of_a_kept_share_comes_out_of_its_own_money() {
        let pollution = crate::pollution::Pollution {
            unpaid: 0,
            mess: 0,
            base: Fixed::from_raw(-3_581_262),
            per_unit: Fixed::from_raw(78_643),
            cleaning: Fixed::ONE,
            price: Fixed::ONE,
        };
        let requests = vec![Request {
            category: MILITARY as u8,
            share: 155,
            weight: 6,
        }];
        let budget = 1376;
        let shares = asked_shares(&requests, budget);
        assert_eq!(shares, [0, 155, 0, 0, 0, 0, 0]);
        let prices = vec![vec![Fixed::ONE]; 5];
        let needs = [1501, 0, 157];
        let built = crate::spending::build_money(&prices, 0, 81, [213, 0, 0], needs, &pollution);
        let i = SplitInput {
            budget,
            cleaned: 650,
            fixed: 87,
            pollution,
            balance: 909,
            income: 554,
            granted: 132,
            gross_product: 2094,
            policy: crate::empire::BALANCED,
            military_cap: Fixed::from_int(10),
            military_upkeep: 16,
            queue_costs: [[369, 84_908, 49_024], [0; 3], [25, 15_607, 0]],
            weights: [[0; 3], [0; 3], [19, 12, 0]],
            research_capacity: 18,
            research_want: 18,
            requests,
            asked_building: built.iter().sum(),
            ..SplitInput::default()
        };
        // 170 thousandths of 1376 are 233.
        assert_eq!(split(&i), [0, 115, 0, 170, 0, 26]);
        // The earlier rule had it paid on top.
        let on_top = SplitInput {
            asked_building: 213,
            ..i
        };
        assert_eq!(split(&on_top), [0, 115, 0, 124, 0, 26]);
    }

    #[test]
    fn a_first_factory_takes_the_whole_budget() {
        let mut i = input();
        i.factory_first = true;
        i.research_want = 200;
        let s = split(&i);
        assert_eq!(s[MILITARY], 83);
        assert_eq!(s[IMPROVEMENTS], 917);
        assert_eq!(s[RESEARCH], 0);
    }
}
