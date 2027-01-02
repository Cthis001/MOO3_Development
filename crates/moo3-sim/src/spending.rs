//! A planet's own budget and what it buys (planet slot 45, `0x69be90`):
//! the planet keeps the tax it raises at its own rate, splits a budget
//! across seven spending categories, and buys research in price tiers.
//! See `docs/reverse-engineering/economy-turn.md`.
//!
//! Ported so far: the budget from the planet's income and balance, the
//! split, research, the three build queues' points, and terraforming's
//! money (category 4, spent by `crate::terraform`), and the grants an
//! empire gives. Pollution clean-up is not built yet, so it costs nothing.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x673a20: Empire slot 77: the treasury and research points from the planets' ledgers.
// - 0x6774c0: Empire slot 208: research points (planets' sum, less the research share, plus 0x6775c0
//   and AddReseE). The share (+0x678) is not ported, as economy-turn.md says.
// - 0x667d80: What a point costs in a price tier, and buying in those tiers.
// - 0x6775a0: What a point costs in a price tier, and buying in those tiers.
// - 0x69b540: What a point costs in a price tier, and buying in those tiers.
// - 0x6a0ea0: What a point costs in a price tier, and buying in those tiers.

use moo3_core::{Fixed, StableHash, StateHasher};

/// Spending categories (colony `+0x90`, one 16-bit share each).
pub const CATEGORIES: usize = 7;
/// The research category.
pub const RESEARCH: usize = 5;
/// The terraforming category.
pub const TERRAFORMING: usize = 4;
/// The category that pays for the military queue (colony `+0x18`, planet
/// slot 283: ships, ground units and `PlanSecu` buildings).
pub const MILITARY: usize = 1;
/// The category that pays for the planetary queue (colony `+0x34`, slot
/// 285: `PlanPlan` buildings).
pub const PLANETARY: usize = 2;
/// The category that pays for the improvement queue (colony `+0x50`, slot
/// 284: economy areas and their buildings).
pub const IMPROVEMENTS: usize = 3;
/// The shares a new colony starts with, in thousandths (`0x6923c0`).
pub const DEFAULT_SHARES: [u16; CATEGORIES] = [80, 180, 180, 180, 80, 180, 0];
/// Price tiers (`OverDriveRsch` columns); the last takes whatever is left.
pub const TIERS: usize = 8;

/// A colony's money (colony `+0x88` and planet `+0x30`) and spending
/// settings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Budget {
    /// Money the planet holds (colony `+0x88`); negative is debt.
    pub balance: i64,
    /// The tax that came to the planet last turn (planet `+0x30`, through
    /// slot 41): what it raised at its own rate and, where it collects
    /// for its system, the system's.
    pub income: i64,
    /// The empire whose system tax this planet collects (the system's
    /// `+0x1c`): the first planet an empire has in a system, until it
    /// loses it.
    pub collects_for: Option<moo3_core::EmpireId>,
    /// Grants from its empire on their way (planet `+0x40`), given with
    /// the orders ([`crate::budget::grants`]).
    pub granting: i64,
    /// The grants that reached it last turn (planet `+0x3c`), already in
    /// its balance. The governor's split counts them as income.
    pub granted: i64,
    /// Spending shares by category, in thousandths (order 6).
    pub shares: [u16; CATEGORIES],
    /// Research points bought this turn (colony `+0x1d0`).
    pub research_points: i64,
    /// What the planet pays to keep up what stands on it, by category
    /// (colony `+0x9e` to `+0xa6`, [`crate::upkeep::planet_upkeep`]).
    pub upkeep: [i64; crate::upkeep::CATEGORIES],
    /// Its pollution, which it also pays to clean up.
    pub pollution: crate::pollution::Pollution,
    /// Whether it sends its gift to the empire (colony `+0xac`, 1 from
    /// the colony's constructor `0x6923c0`; order 101 sets it).
    pub gift_on: bool,
    /// The gift it worked out at the end of its empire's last turn
    /// (colony `+0xb0`, [`gift`]).
    pub gift: i64,
    /// The build points an AU of building money bought in each of the last
    /// five turns, the oldest first (planet `+0x180`).
    pub yields: Vec<Fixed>,
    /// The rates the last turn collected its taxes at. Its screen reads
    /// them until the next turn. It follows from the rest of the turn and
    /// no rule reads it, so it is not hashed.
    pub collected_at: Option<CollectedAt>,
}

/// What a planet's taxes were multiplied by. The original fills the
/// modifier lists before the turn's forced labour (`0x4ac140`) and only
/// reads them afterwards, so labourers lost or gained since do not count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CollectedAt {
    /// Whose planet it was.
    pub owner: moo3_core::EmpireId,
    /// The collection multipliers.
    pub rates: crate::government::Collection,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            balance: 0,
            income: 0,
            collects_for: None,
            granting: 0,
            granted: 0,
            shares: DEFAULT_SHARES,
            research_points: 0,
            upkeep: [0; crate::upkeep::CATEGORIES],
            pollution: crate::pollution::Pollution::default(),
            gift_on: true,
            gift: 0,
            yields: Vec::new(),
            collected_at: None,
        }
    }
}

/// How many turns' build yields a planet keeps ([`Budget::yields`]).
const YIELDS: usize = 5;

impl Budget {
    /// Keeps what this turn's building money bought (`0x69b440`): `points`
    /// per AU of `money`, or 1 when none was spent. Only the last five
    /// turns' stay.
    pub fn note_yield(&mut self, money: i64, points: i64) {
        let got = Fixed::from_int(points)
            .checked_div(Fixed::from_int(money))
            .unwrap_or(Fixed::ONE);
        self.yields.push(got);
        let extra = self.yields.len().saturating_sub(YIELDS);
        self.yields.drain(..extra);
    }

    /// The planet's usual build yield (`0x643050`): the kept ones less the
    /// largest and the smallest, over 3 however many there are, so a new
    /// colony's is low. The largest counts as at least 0 and the smallest
    /// as at most 100.
    pub fn usual_yield(&self) -> Fixed {
        let sum = self.yields.iter().fold(Fixed::ZERO, |a, &y| a + y);
        let most = self.yields.iter().fold(Fixed::ZERO, |a, &y| a.max(y));
        let least = self.yields.iter();
        let least = least.fold(Fixed::from_int(100), |a, &y| a.min(y));
        (sum - most - least).div_int(3)
    }

    /// The planet's fixed costs (slot 187, `0x69a0f0`): its upkeep, and
    /// cleaning up the pollution it has before it builds.
    pub fn fixed_costs(&self) -> i64 {
        self.upkeep.iter().sum::<i64>() + self.pollution.cost(0)
    }

    /// What it sends its empire this turn (slot 184, `0x6995a0`): its
    /// gift while sending is on, else nothing.
    pub fn transfer(&self) -> i64 {
        if self.gift_on {
            self.gift
        } else {
            0
        }
    }

    /// What its empire granted it arrives (slot 25, `0x6b49f0`, just
    /// before the taxes of its turn).
    pub fn receive_grants(&mut self) {
        self.granted = std::mem::take(&mut self.granting);
        self.balance = self.balance.saturating_add(self.granted);
    }
}

impl StableHash for Budget {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.i64(self.balance);
        h.i64(self.income);
        h.u32(self.collects_for.map_or(u32::MAX, |e| e.0));
        h.i64(self.granting);
        h.i64(self.granted);
        for s in self.shares {
            h.u32(u32::from(s));
        }
        h.i64(self.research_points);
        for v in self.upkeep {
            h.i64(v);
        }
        h.value(&self.pollution);
        // Only when not as a new colony has them, so old hashes hold.
        if !self.gift_on || self.gift != 0 {
            h.u8(b'G');
            h.bool(self.gift_on);
            h.i64(self.gift);
        }
        if !self.yields.is_empty() {
            h.u8(b'Y');
            for y in &self.yields {
                h.value(y);
            }
        }
    }
}

/// The debt interest rate every empire starts each turn with (empire
/// slot 291, `0x67b340`: `"0.08"` read as fixed point). Savings earn
/// nothing: the surplus rate (`"0.06"`) is never applied.
pub fn debt_rate() -> Fixed {
    Fixed::parse_decimal("0.08").unwrap_or(Fixed::ZERO)
}

/// An empire's debt rate this turn (slot 293): [`debt_rate`], plus, for
/// a person's empire (the player table's 2), the timed game's move
/// (slot 291 adds `+0x320` to `+0x310`).
pub fn empire_debt_rate(e: &crate::empire::Empire) -> Fixed {
    match e.controller {
        crate::empire::Controller::Human => debt_rate() + e.rate_adjust[1],
        crate::empire::Controller::Ai => debt_rate(),
    }
}

/// The surplus rate an empire shows (`"0.06"` plus, for a person's
/// empire, the timed game's move): the Victory screen's Interest Rates
/// while the treasury is not in debt. Nothing is ever paid at it.
pub fn empire_surplus_rate(e: &crate::empire::Empire) -> Fixed {
    let rate = Fixed::parse_decimal("0.06").unwrap_or(Fixed::ZERO);
    match e.controller {
        crate::empire::Controller::Human => rate + e.rate_adjust[0],
        crate::empire::Controller::Ai => rate,
    }
}

/// The segment of a timed turn's bar a player ended it in (`0x6b4260`):
/// the seconds used over a tenth of the turn (`minutes x 60 / 10`, whole
/// seconds), rounded up (`0x6f3bb0`), 1 to 10. A turn of 0 minutes is
/// all in the last segment.
pub fn time_segment(used_seconds: u32, minutes: u32) -> u8 {
    let tenth = minutes.saturating_mul(60) / 10;
    if tenth == 0 {
        return 10;
    }
    used_seconds.div_ceil(tenth).clamp(1, 10) as u8
}

/// The surplus and debt rate moves for `segment` (order 94): the table's
/// percentages over 100, the division truncating as the original's
/// (`0x6b4260`). Segment 0 moves nothing; `None` past 10.
pub fn rate_adjustments(
    table: &moo3_data::rules::RateAdjustments,
    segment: u8,
) -> Option<[Fixed; 2]> {
    let s = usize::from(segment);
    if s == 0 {
        return Some([Fixed::ZERO; 2]);
    }
    let hundredth = |v: Fixed| Fixed::from_raw(v.raw() / 100);
    Some([
        hundredth(*table.surplus.get(s - 1)?),
        hundredth(*table.debt.get(s - 1)?),
    ])
}

/// The debt step at the end of the planet turn (`0x6ad060`): a planet in
/// debt adds `balance x` its owner's debt rate (empire slot 293), rounded
/// by `0x6f3b50`, to its balance (slot 288) and keeps it as this turn's
/// interest (colony `+0x8c`, read only by reports). Returns the interest,
/// 0 without debt.
/// The rate is the owner's ([`empire_debt_rate`]). The empire's own
/// figure (slot 302, `0x67b290`: its treasury at the start of the turn
/// times the same rate) only feeds the expense reports:
/// `Empire.ledger.debt_interest`.
pub fn pay_interest(b: &mut Budget, rate: Fixed) -> i64 {
    if b.balance >= 0 {
        return 0;
    }
    let interest = (Fixed::from_int(b.balance) * rate).round();
    b.balance = b.balance.saturating_add(interest);
    interest
}

/// Money the planet can spend (slot 246, `0x69f940`): its balance, plus
/// its income capped at twice its gross product plus the balance (slot
/// 247).
pub fn available(b: &Budget, gross_product: i64) -> i64 {
    let cap = gross_product.saturating_mul(2).saturating_add(b.balance);
    b.income.min(cap).saturating_add(b.balance)
}

/// The budget to split (slot 245, `0x69f8f0`): the money [`available`]
/// less the planet's fixed costs and its gift to the empire
/// ([`Budget::transfer`]).
pub fn to_split(b: &Budget, gross_product: i64) -> i64 {
    available(b, gross_product) - b.fixed_costs() - b.transfer()
}

/// What each category may have of a budget (slot 363, `0x69a410`): `budget
/// x share / 1000`, as the original's unsigned 32-bit arithmetic does.
/// Nothing when the budget is under 1. Research gets nothing without
/// research capacity.
pub fn split(budget: i64, shares: &[u16; CATEGORIES], research_capacity: i64) -> [i64; CATEGORIES] {
    let mut out = [0; CATEGORIES];
    if budget < 1 {
        return out;
    }
    let b = budget as u32;
    for (k, o) in out.iter_mut().enumerate().take(RESEARCH + 1).skip(1) {
        *o = i64::from(b.wrapping_mul(u32::from(shares[k])) / 1000);
    }
    if research_capacity == 0 {
        out[RESEARCH] = 0;
    }
    out
}

/// The research price of a tier at an achievement level (`0x667e00`):
/// `OverDriveRsch[tier][level]`. A level past the table's rows reads the
/// last row (the original takes the row count from `OverDriveProd`'s
/// first column; both tables have the same rows).
pub fn tier_price(table: &[Vec<Fixed>], tier: usize, level: usize) -> Fixed {
    match table.get(tier) {
        Some(col) if !col.is_empty() => col[level.min(col.len() - 1)],
        _ => Fixed::from_int(tier as i64),
    }
}

/// `money / price`, truncated, as `0x6f4cc0` divides: the money is shifted
/// up through a 32-bit register, so only its low 16 bits survive.
fn points_for(money: i64, price: Fixed) -> i64 {
    if price.raw() == 0 {
        return 0;
    }
    let wide = (u64::from((money as u32) << 16) << 16) as i64;
    Fixed::from_raw(wide / price.raw()).trunc()
}

/// Research points `money` buys at a planet with `capacity` research
/// (slot 367, `0x6a1490`). Each tier sells up to the capacity at its
/// price; tiers 0 to 6 take at most what that costs, and the last tier
/// takes all that is left. Build points are bought the same way from
/// industry, at `OverDriveProd` prices (slot 365, `0x6a12a0`).
pub fn buy_research(table: &[Vec<Fixed>], level: usize, capacity: i64, money: i64) -> i64 {
    buy_in_tiers(table, level, capacity, money).0
}

/// [`buy_research`], with the points each tier sold (the colony keeps
/// them at `+0x1b0`, eight counts).
pub fn buy_in_tiers(
    table: &[Vec<Fixed>],
    level: usize,
    capacity: i64,
    money: i64,
) -> (i64, [i64; TIERS]) {
    let mut tiers = [0; TIERS];
    if money == 0 || capacity < 1 {
        return (0, tiers);
    }
    let mut left = money;
    let mut total: i64 = 0;
    let mut tier = 0;
    while left > 0 {
        let price = tier_price(table, tier, level);
        let mut spend = left;
        if tier < TIERS - 1 {
            let full = crate::projects::ceil(price * Fixed::from_int(capacity));
            if full <= left {
                spend = full;
            }
        }
        let points = points_for(spend, price).min(capacity);
        tiers[tier] += points;
        total += points;
        left -= spend;
        tier = (tier + 1).min(TIERS - 1);
    }
    (total, tiers)
}

/// Research points an empire's additional research money buys
/// (`0x6775c0`, from empire slot 77). It buys in the planets' price
/// tiers, on top of what they bought: tier `t` sells up to the planets'
/// research capacity less the points they bought at `t` (empire `+0x118`
/// and `+0x11c + 4t`, sums of colony `+0x100` and `+0x1b0 + 4t`), and the
/// last tier sells without limit. Unlike a planet's purchase, a tier's
/// points are not capped and are added up unrounded; the sum is
/// truncated and at least 0. `level` is the empire's `OverRsch`
/// achievement (`0x677440`).
pub fn additional_research(
    table: &[Vec<Fixed>],
    level: usize,
    capacity: i64,
    bought: &[i64; TIERS],
    money: i64,
) -> i64 {
    if money < 1 {
        return 0;
    }
    let mut left = money;
    let mut points = Fixed::ZERO;
    let mut tier = 0;
    while left > 0 {
        let price = tier_price(table, tier, level);
        let room = if tier < TIERS - 1 {
            (capacity - bought[tier]).max(0)
        } else {
            // The last tier's room is `0x7fffffff / price`: all of it.
            i64::from(i32::MAX)
        };
        let spend = (Fixed::from_int(room) * price).trunc().min(left);
        if price.raw() != 0 {
            let wide = (u64::from((spend as u32) << 16) << 16) as i64;
            points += Fixed::from_raw(wide / price.raw());
        }
        left -= spend;
        tier = (tier + 1).min(TIERS - 1);
    }
    points.trunc().max(0)
}

/// The money `points` cost at a planet with `capacity` (slot 364,
/// `0x6a0fe0`, build points at `OverDriveProd` prices; slot 366,
/// `0x6a1140`, research at `OverDriveRsch`): each tier sells up to the
/// capacity at its price, the last tier the rest, and the sum is
/// truncated. With no capacity, every point is at the last tier's price
/// for level 0.
pub fn money_for(table: &[Vec<Fixed>], level: usize, capacity: i64, points: i64) -> i64 {
    if points == 0 {
        return 0;
    }
    if capacity < 1 {
        return (Fixed::from_int(points) * tier_price(table, TIERS - 1, 0)).trunc();
    }
    let mut total = Fixed::ZERO;
    let mut left = points;
    let mut tier = 0;
    while left > 0 {
        let chunk = if tier < TIERS - 1 && capacity <= left {
            capacity
        } else {
            left
        };
        total += tier_price(table, tier, level) * Fixed::from_int(chunk);
        left -= chunk;
        tier = (tier + 1).min(TIERS - 1);
    }
    total.trunc()
}

/// What a planet's spending reads besides its budget.
#[derive(Debug, Clone, Copy)]
pub struct Capacity<'a> {
    /// Research capacity (slot 182, colony `+0x100`).
    pub research: i64,
    /// `OverDriveRsch` and its price level (slot 368).
    pub research_prices: &'a [Vec<Fixed>],
    pub research_level: usize,
    /// Industry capacity (slot 181, colony `+0x130`, truncated).
    pub industry: i64,
    /// `OverDriveProd` and its price level (slot 369, `OverProd` adds).
    pub build_prices: &'a [Vec<Fixed>],
    pub build_level: usize,
    /// The build points the military, planetary and improvement queues
    /// still need (`0x6653f0` on colony `+0x18`, `+0x34` and `+0x50`,
    /// [`crate::shipyard::points_left`]): they take money for no more.
    pub needs: [i64; 3],
    /// The planet's regions.
    pub regions: usize,
    /// What finishing the planet's terraforming costs, rounded up (slot
    /// 122, `0x695070`): terraforming's money is capped at it, and is 0
    /// when it is 0.
    pub terraform_cap: i64,
    /// The terraforming upkeep, truncated (slot 349), and what clearing
    /// the planet's specials takes (slot 374).
    pub terraform_upkeep: i64,
    pub clearing: i64,
}

/// What a turn of spending bought.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bought {
    pub research: i64,
    /// The research points each price tier sold (colony `+0x1b0`).
    pub research_tiers: [i64; TIERS],
    /// The money spent on the three build queues, and the build points
    /// each price tier sold for it (slot 365).
    pub building: i64,
    pub build_tiers: [i64; TIERS],
    /// Build points for the military queue.
    pub military_points: i64,
    /// Build points for the planetary queue.
    pub planetary_points: i64,
    /// Build points for the improvement queue.
    pub improvement_points: i64,
    /// Money for terraforming, not yet taken from the balance: the caller
    /// takes off what is spent.
    pub terraform: i64,
    /// What was paid toward clearing planet specials (slot 45, before
    /// terraforming), from the money available (slot 246) less the
    /// upkeep.
    pub clearing: i64,
    /// The gift taken from the balance for the empire ([`Budget::transfer`]);
    /// [`gift_received`] says what reaches it.
    pub sent: i64,
}

/// The money for the build queues (the end of slot 363, `0x69a410`), from
/// what their shares allow (`money`) and the points they need (`needs`).
///
/// It goes price tier by price tier, as the points will be bought. A
/// tier sells up to the planet's industry, the last one without limit,
/// and every AU also brings pollution to clean up, which comes out of the
/// queue's share too ([`crate::pollution::Pollution::factor`]) once the
/// planet absorbs no more. Each tier's points go to the queues by what
/// they could pay for, never past what they need. Returns the money for
/// the points alone; clean-up is paid on its own.
pub fn build_money(
    prices: &[Vec<Fixed>],
    level: usize,
    industry: i64,
    money: [i64; 3],
    needs: [i64; 3],
    pollution: &crate::pollution::Pollution,
) -> [i64; 3] {
    build_money_over(prices, level, industry, money, needs, pollution).0
}

/// [`build_money`], and what is left over of each queue's share once it
/// has all the points it needs.
fn build_money_over(
    prices: &[Vec<Fixed>],
    level: usize,
    industry: i64,
    money: [i64; 3],
    needs: [i64; 3],
    pollution: &crate::pollution::Pollution,
) -> ([i64; 3], [i64; 3]) {
    let mut assigned = [0i64; 3];
    let mut over = [0i64; 3];
    let mut money = money.map(|v| v.max(0));
    // A queue asks for no more points than it has AU (`0x69a72f`).
    let mut needs: [i64; 3] = std::array::from_fn(|q| needs[q].clamp(0, money[q]));
    let mut total: i64 = money.iter().sum();
    let factor = pollution.factor();
    let mut free = pollution.free();
    for tier in 0..TIERS {
        for q in 0..3 {
            if needs[q] == 0 {
                let left = std::mem::take(&mut money[q]);
                total -= left;
                over[q] = over[q].max(left);
            }
        }
        let mut points: i64 = needs.iter().sum();
        if total < 1 || points == 0 {
            break;
        }
        let price = tier_price(prices, tier, level);
        if tier < TIERS - 1 {
            points = points.min(industry);
        }
        let plain = price * Fixed::from_int(points);
        // `sum` AU of building with its clean-up.
        let dirty = |sum: Fixed| {
            if free == Fixed::ZERO {
                sum * factor
            } else if free > sum {
                sum
            } else {
                (sum - free) * factor + free
            }
        };
        let mut unit = price;
        let cost;
        let spent;
        if dirty(plain).trunc() < total {
            // The tier sells all it can.
            cost = dirty(plain);
            spent = plain.round();
            if free > plain {
                free -= plain;
            } else {
                unit = unit * factor;
                free = Fixed::ZERO;
            }
        } else {
            // The money runs out here.
            cost = Fixed::from_int(total);
            let mut clean = cost;
            if free > clean {
                free -= clean;
            } else {
                clean = (clean - free).checked_div(factor).unwrap_or(Fixed::ZERO) + free;
                // The original divides the price here, where it multiplies
                // it above.
                unit = unit.checked_div(factor).unwrap_or(unit);
                free = Fixed::ZERO;
            }
            points = clean.checked_div(price).map_or(0, Fixed::trunc);
            spent = clean.round();
        }
        let mut weights = [0i64; 3];
        for q in 0..3 {
            weights[q] = money[q].min(crate::projects::ceil(unit * Fixed::from_int(needs[q])));
        }
        let got = share_points(Fixed::from_int(points), weights, needs);
        let paid = share_points(cost, got, money);
        let part = share_points(Fixed::from_int(spent), got, money);
        for q in 0..3 {
            needs[q] = (needs[q] - got[q]).max(0);
            money[q] = (money[q] - paid[q]).max(0);
            assigned[q] += part[q];
        }
        total -= cost.round();
    }
    (assigned, over)
}

/// What a planet's funding would do at some shares, as its screen's
/// sliders show it (`0x577470`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Funding {
    /// Each category's share of the budget, in AU.
    pub money: [i64; CATEGORIES],
    /// Categories with nothing (more) to spend theirs on (slot 202,
    /// `0x69a050`).
    pub idle: [bool; CATEGORIES],
    /// Build points for the military, planetary and improvement queues
    /// (slot 196, `0x69b930`).
    pub points: [i64; 3],
    /// How far past its industry the planet builds, and past its test
    /// tubes it researches: 0 within them, 1 up to twice, to 5
    /// (`0x577160`).
    pub strain: [usize; 2],
}

/// A planet's [`Funding`] at `shares`.
pub fn funding(
    state: &crate::state::GameState,
    planet: &crate::system::Planet,
    shares: &[u16; CATEGORIES],
) -> Funding {
    let mut out = Funding::default();
    let (Some(rules), Some(_)) = (state.races.as_deref(), planet.owner) else {
        return out;
    };
    let mods = crate::homeworld::own_modifiers(state, planet);
    let level =
        |tag: &str| usize::try_from(mods.add(crate::modifiers::Tag::new(tag)).round()).unwrap_or(0);
    let (b, l) = (&planet.budget, &planet.economy);
    let mut pollution = b.pollution;
    pollution.refresh(l, &rules.base_values, &mods);
    let budget = to_split(b, l.gross_product);
    // The screen writes a share of a budget there is, tubes or no tubes.
    out.money = split(budget, shares, 1);
    let queues = [
        &planet.ship_queue,
        &planet.planet_queue,
        &planet.improvement_queue,
    ];
    let needs = queues.map(|q| crate::shipyard::points_left(q));
    let prices = &rules.dea.overdrive_production;
    let industry = l.industry.trunc();
    let parts = [MILITARY, PLANETARY, IMPROVEMENTS].map(|k| out.money[k]);
    let (money, over) = build_money_over(
        prices,
        level("OverProd"),
        industry,
        parts,
        needs,
        &pollution,
    );
    let bought = buy_in_tiers(prices, level("OverProd"), industry, money.iter().sum()).0;
    out.points = share_points(Fixed::from_int(bought), money, NO_LIMIT);
    for (q, k) in [MILITARY, PLANETARY, IMPROVEMENTS].into_iter().enumerate() {
        // An AU over is the rounding's.
        out.idle[k] = needs[q] == 0 || over[q] > 1;
    }
    let finish = crate::homeworld::to_terraform(state, planet);
    out.idle[TERRAFORMING] = finish < 1 || finish < out.money[TERRAFORMING];
    let tubes = l.research.trunc();
    out.idle[RESEARCH] = tubes == 0;
    if budget < 1 {
        out.idle = [true; CATEGORIES];
    }
    let prices = &rules.dea.overdrive_research;
    let (found, _) = buy_in_tiers(prices, level("OverRsch"), tubes, out.money[RESEARCH]);
    let strain = |of: i64, made: i64| (0..5).find(|i| made <= (i + 1) * of).unwrap_or(5) as usize;
    out.strain = [strain(industry, bought), strain(tubes, found)];
    out
}

/// What a planet's queues would spend at its own shares, or at `shares`
/// where given (slot 189, `0x69a260`), from its figures as they stand,
/// with `pollution` its pollution then.
pub fn planned_building(
    prices: &[Vec<Fixed>],
    level: usize,
    planet: &crate::system::Planet,
    shares: Option<&[u16; CATEGORIES]>,
    pollution: &crate::pollution::Pollution,
) -> i64 {
    planned_money(prices, level, planet, shares, pollution)
        .iter()
        .sum()
}

/// [`planned_building`] by queue: military, planetary, improvements.
fn planned_money(
    prices: &[Vec<Fixed>],
    level: usize,
    planet: &crate::system::Planet,
    shares: Option<&[u16; CATEGORIES]>,
    pollution: &crate::pollution::Pollution,
) -> [i64; 3] {
    let (b, l) = (&planet.budget, &planet.economy);
    let parts = split(
        to_split(b, l.gross_product),
        shares.unwrap_or(&b.shares),
        l.research.trunc(),
    );
    let queues = [
        &planet.ship_queue,
        &planet.planet_queue,
        &planet.improvement_queue,
    ];
    build_money(
        prices,
        level,
        l.industry.trunc(),
        [parts[MILITARY], parts[PLANETARY], parts[IMPROVEMENTS]],
        queues.map(|q| crate::shipyard::points_left(q)),
        pollution,
    )
}

/// The build points a planet's military queue would get as things stand
/// (planet slots `0x3f4`, `0x2fc` and `0x310`, as `0x6297a0` reads them):
/// its part of what the three queues' planned money buys together. A queue
/// with nothing left to pay for gets none.
pub fn military_points(state: &crate::state::GameState, planet: &crate::system::Planet) -> i64 {
    let (Some(rules), Some(_)) = (state.races.as_ref(), planet.owner) else {
        return 0;
    };
    let mods = crate::homeworld::own_modifiers(state, planet);
    let level =
        usize::try_from(mods.add(crate::modifiers::Tag::new("OverProd")).round()).unwrap_or(0);
    let prices = &rules.dea.overdrive_production;
    let mut pollution = planet.budget.pollution;
    pollution.refresh(&planet.economy, &rules.base_values, &mods);
    let money = planned_money(prices, level, planet, None, &pollution);
    let industry = planet.economy.industry.trunc();
    let points = buy_in_tiers(prices, level, industry, money.iter().sum()).0;
    share_points(Fixed::from_int(points), money, NO_LIMIT)[0]
}

/// An empire's production points, as the galaxy screen's top bar shows
/// them (`PPntPrdT`, `0x450220`): over its planets, planet slot 195
/// (`0x69b4e0`), the build points its planned building money
/// ([`planned_building`], at its own shares) buys from its industry at
/// `OverDriveProd` prices (slot 365, `0x6a12a0`).
pub fn production_points(state: &crate::state::GameState, empire: moo3_core::EmpireId) -> i64 {
    state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(empire))
        .map(|p| planet_spending(state, p).1)
        .sum()
}

/// The research points an empire makes next turn as things stand (empire
/// slot 208, `0x6774c0`), beside this turn's in the top bar: what its
/// planets' money buys at their own shares, what its additional research
/// buys on top, its `AddReseE` adds and what diplomacy brought. It comes
/// out high, as the original's: each planet's purchase clears the counts
/// of what the tiers sold (`0x6a1490`), so the additional research only
/// has the last planet's taken off. Its planets come in the order it
/// gained them ([`crate::empire::Empire::holdings`]), which decides which
/// one is last. In version 1.3 every planet's are taken off, and the
/// capacities are added up before they are cut, as the turn itself does.
pub fn research_estimate(state: &crate::state::GameState, empire: moo3_core::EmpireId) -> i64 {
    let extra = state
        .empire(empire)
        .map_or(0, |e| e.budget_items[crate::empire::ADDITIONAL_RESEARCH]);
    research_estimate_by(state, empire, extra, &Default::default())
}

/// [`research_estimate`] with `extra` as the additional research's money and
/// these spending shares ordered, by star, orbit and category.
pub fn research_estimate_by(
    state: &crate::state::GameState,
    empire: moo3_core::EmpireId,
    extra: i64,
    ordered: &std::collections::BTreeMap<(u32, u8, usize), u16>,
) -> i64 {
    let (Some(rules), Some(e)) = (state.races.as_deref(), state.empire(empire)) else {
        return 0;
    };
    let mods = state.empire_modifiers(empire);
    let add = |tag: &str| mods.add(crate::modifiers::Tag::new(tag));
    let level = usize::try_from(add("OverRsch").round()).unwrap_or(0);
    let prices = &rules.dea.overdrive_research;
    let original = state.edition.is_original();
    let (mut points, mut capacity, mut tiers) = (0, Fixed::ZERO, [0; TIERS]);
    let systems = &state.galaxy.systems;
    let mut held = e.holdings.clone();
    crate::sharing::hold(&mut held, empire, systems);
    let planets = held.iter().flat_map(|(star, orbits)| {
        let system = systems.get(*star as usize).and_then(Option::as_ref);
        orbits
            .iter()
            .filter_map(move |o| system?.planets.iter().find(|p| p.orbit == *o))
            .map(move |p| (*star, p))
    });
    for (star, p) in planets {
        let (b, l) = (&p.budget, &p.economy);
        let tubes = l.research.trunc();
        let mut shares = b.shares;
        for (category, share) in shares.iter_mut().enumerate() {
            if let Some(now) = ordered.get(&(star, p.orbit, category)) {
                *share = *now;
            }
        }
        let money = split(to_split(b, l.gross_product), &shares, tubes);
        let (bought, at) = buy_in_tiers(prices, level, tubes, money[RESEARCH]);
        points += bought;
        if original {
            capacity += Fixed::from_int(tubes);
            tiers = at;
        } else {
            capacity += l.research;
            for (sum, sold) in tiers.iter_mut().zip(at) {
                *sum += sold;
            }
        }
    }
    let extra = additional_research(prices, level, capacity.trunc(), &tiers, extra);
    points + extra + add("AddReseE").trunc() + e.research_brought
}

/// The research points a planet's own money buys as things stand (planet
/// slot `0x330`, `0x69b510`), which its screen shows;
/// `planet.budget.research_points` is what it bought last turn.
pub fn research_points(state: &crate::state::GameState, planet: &crate::system::Planet) -> i64 {
    let Some(rules) = state.races.as_deref() else {
        return 0;
    };
    let mods = crate::homeworld::own_modifiers(state, planet);
    let level = mods.add(crate::modifiers::Tag::new("OverRsch")).round();
    let (b, l) = (&planet.budget, &planet.economy);
    let tubes = l.research.trunc();
    let money = split(to_split(b, l.gross_product), &b.shares, tubes);
    buy_research(
        &rules.dea.overdrive_research,
        usize::try_from(level).unwrap_or(0),
        tubes,
        money[RESEARCH],
    )
}

/// What the planet screen's REVENUE box shows a planet paying this turn
/// (`0x576ac0`): all that its shares buy (slot 193), its fixed costs
/// (slot 187, the clean-up it starts with among them), cleaning up after
/// its building (slot 127 of the money slot 189 gives, which counts that
/// clean-up again) and its gift to the treasury (slot 184). In a game of
/// version 1.3 that line is only what the building adds to the clean-up, so the
/// four come to what the turn takes (row 149 of `docs/original-bugs.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Expenses {
    /// The queues' building, terraforming and research (`0x69a410`).
    pub production: i64,
    /// The queues' part of that (slot 189).
    pub building: i64,
    pub maintenance: i64,
    pub pollution: i64,
    pub gift: i64,
}

impl Expenses {
    /// EXPENSES: the four lines added up.
    pub fn total(&self) -> i64 {
        self.production + self.maintenance + self.pollution + self.gift
    }
}

/// A planet's [`Expenses`] and its production points (planet slot 195,
/// `0x69b4e0`, the build points that building buys from its industry),
/// as [`production_points`] works them out for the top bar.
pub fn planet_spending(
    state: &crate::state::GameState,
    planet: &crate::system::Planet,
) -> (Expenses, i64) {
    let (Some(rules), Some(_)) = (state.races.as_ref(), planet.owner) else {
        return (Expenses::default(), 0);
    };
    let mods = crate::homeworld::own_modifiers(state, planet);
    let level =
        usize::try_from(mods.add(crate::modifiers::Tag::new("OverProd")).round()).unwrap_or(0);
    let prices = &rules.dea.overdrive_production;
    let mut pollution = planet.budget.pollution;
    pollution.refresh(&planet.economy, &rules.base_values, &mods);
    let building = planned_building(prices, level, planet, None, &pollution);
    let points = buy_in_tiers(prices, level, planet.economy.industry.trunc(), building).0;
    let (b, l) = (&planet.budget, &planet.economy);
    let parts = split(to_split(b, l.gross_product), &b.shares, l.research.trunc());
    let finish = crate::homeworld::to_terraform(state, planet);
    let counted = if state.edition.is_original() {
        0
    } else {
        pollution.cost(0)
    };
    let expenses = Expenses {
        production: building + parts[TERRAFORMING].min(finish) + parts[RESEARCH],
        building,
        maintenance: b.upkeep.iter().sum::<i64>() + pollution.cost(0),
        pollution: pollution.cost(building) - counted,
        gift: b.transfer(),
    };
    (expenses, points)
}

/// One turn of a planet's spending (slot 45): split the budget, buy
/// research, and buy build points for the three build queues
/// (military, planetary and improvements) from industry with their money
/// together (`0x69b930`), shared out by [`share_points`]. What was spent
/// comes off the balance.
///
/// The upkeep of the first three categories is paid first, as far as the
/// money goes (it can also leave nothing for what follows), then cleaning
/// up pollution, then clearing specials. What was assigned to
/// terraforming's upkeep joins category 4's money, in proportion when the
/// money left is short of it.
pub fn spend(b: &mut Budget, gross_product: i64, c: &Capacity<'_>) -> Bought {
    let budget = to_split(b, gross_product);
    let money_available = available(b, gross_product);
    let mut parts = split(budget, &b.shares, c.research);
    parts[TERRAFORMING] = parts[TERRAFORMING].min(c.terraform_cap.max(0));
    let money = build_money(
        c.build_prices,
        c.build_level,
        c.industry,
        [parts[MILITARY], parts[PLANETARY], parts[IMPROVEMENTS]],
        c.needs,
        &b.pollution,
    );
    let building: i64 = money.iter().sum();
    let owed = b.upkeep[MILITARY] + b.upkeep[PLANETARY] + b.upkeep[IMPROVEMENTS];
    let paid = owed.min(money_available).max(0);
    let left = money_available - owed;
    let cleaned = b.pollution.clean(building, left, c.regions);
    let left = left - cleaned;
    let clearing = if c.clearing > 0 && left > 0 {
        c.clearing.min(left)
    } else {
        0
    };
    let assigned = b.upkeep[TERRAFORMING] - c.clearing;
    if assigned > 0 && c.terraform_upkeep != 0 {
        let left = left - clearing;
        parts[TERRAFORMING] += if left < 1 {
            0
        } else if left < assigned {
            (Fixed::from_int(left).div_int(assigned) * Fixed::from_int(c.terraform_upkeep)).trunc()
        } else {
            c.terraform_upkeep
        };
    }
    let (research, research_tiers) = buy_in_tiers(
        c.research_prices,
        c.research_level,
        c.research,
        parts[RESEARCH],
    );
    let (points, build_tiers) = buy_in_tiers(c.build_prices, c.build_level, c.industry, building);
    b.note_yield(building, points);
    let [military_points, planetary_points, improvement_points] =
        share_points(Fixed::from_int(points), money, NO_LIMIT);
    b.research_points = research;
    let sent = b.transfer();
    b.balance = b
        .balance
        .saturating_sub(sent)
        .saturating_sub(paid)
        .saturating_sub(cleaned)
        .saturating_sub(clearing)
        .saturating_sub(parts[RESEARCH])
        .saturating_sub(building);
    Bought {
        research,
        research_tiers,
        building,
        build_tiers,
        military_points,
        planetary_points,
        improvement_points,
        terraform: parts[TERRAFORMING],
        clearing,
        sent,
    }
}

/// How many points [`share_points`] gives each queue that can take more
/// before one is full or fewer are left than queues. Where the gaps between
/// their exact shares and what they have are less than a point apart, each
/// is given one before any is given two, so those rounds can be given at once:
/// a planet with thousands of points left would else be long about it.
fn whole_rounds(exact: &[Fixed; 3], got: &[i64; 3], caps: &[i64; 3], left: i64) -> i64 {
    let open = || (0..3).filter(|&i| got[i] < caps[i]);
    let gaps = || open().map(|i| exact[i] - Fixed::from_int(got[i]));
    let (Some(low), Some(high)) = (gaps().min(), gaps().max()) else {
        return 0;
    };
    if high - low >= Fixed::ONE {
        return 0;
    }
    let room = open().map(|i| caps[i] - got[i]).min().unwrap_or(0);
    room.min(left / open().count().max(1) as i64)
}

/// No cap for [`share_points`].
const NO_LIMIT: [i64; 3] = [u32::MAX as i64; 3];

/// Share `points` between the three build queues by their money
/// (`0x69b9c0`), none past its cap. Each queue gets its share of the
/// points, truncated. Of what is left, the queue with the second least
/// money (above 0) gets one point if at least two are left, then the one
/// with the least gets one; the rest go one at a time to the queue whose
/// exact share is furthest above what it has (the first on a tie).
pub fn share_points(points: Fixed, money: [i64; 3], caps: [i64; 3]) -> [i64; 3] {
    let mut got = [0i64; 3];
    let mut m = money.map(|v| u32::try_from(v.max(0)).unwrap_or(u32::MAX));
    let total = m.iter().map(|&v| u64::from(v)).sum::<u64>();
    if total == 0 {
        return got;
    }
    if total > 0x7fff_ffff {
        m = m.map(|v| v >> 1);
    }
    let points = if points > Fixed::from_int(i64::from(i32::MAX)) {
        Fixed::from_int(i64::from(i32::MAX))
    } else {
        points.max(Fixed::from_int(-1))
    };
    let exact: [Fixed; 3] = m.map(|v| {
        if v == 0 {
            Fixed::ZERO
        } else {
            Fixed::from_int(i64::from(v)).div_int(total as i64) * points
        }
    });
    for i in 0..3 {
        got[i] = exact[i].trunc().min(caps[i]);
    }
    let room: i64 = caps.iter().sum();
    let mut left = points.trunc().min(room) - got.iter().sum::<i64>();
    if left <= 0 {
        return got;
    }
    // The least and second least money among queues that have some and
    // can take more.
    let (mut least, mut second) = (None::<usize>, None::<usize>);
    for i in 0..3 {
        if m[i] == 0 || got[i] >= caps[i] {
            continue;
        }
        match least {
            None => least = Some(i),
            Some(l) if m[i] < m[l] => {
                if second.map_or(true, |s| m[l] < m[s]) {
                    second = Some(l);
                }
                least = Some(i);
            }
            Some(_) => {
                if second.map_or(true, |s| m[i] < m[s]) {
                    second = Some(i);
                }
            }
        }
    }
    if left > 1 {
        if let Some(s) = second {
            got[s] += 1;
            left -= 1;
        }
    }
    if left > 0 {
        if let Some(l) = least {
            got[l] += 1;
            left -= 1;
        }
    }
    while left > 0 {
        let rounds = whole_rounds(&exact, &got, &caps, left);
        if rounds > 0 {
            for i in (0..3).filter(|&i| got[i] < caps[i]).collect::<Vec<_>>() {
                got[i] += rounds;
                left -= rounds;
            }
            continue;
        }
        let mut best = None;
        let mut gap = Fixed::from_int(i64::from(i32::MIN));
        for i in (0..3).filter(|&i| got[i] < caps[i]) {
            let g = exact[i] - Fixed::from_int(got[i]);
            if g > gap {
                gap = g;
                best = Some(i);
            }
        }
        let Some(i) = best else { break };
        got[i] += 1;
        left -= 1;
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rest of [`share_points`] a point at a time, as the original.
    fn one_by_one(exact: [Fixed; 3], mut got: [i64; 3], caps: [i64; 3], mut left: i64) -> [i64; 3] {
        while left > 0 {
            let mut best = None;
            let mut gap = Fixed::from_int(i64::from(i32::MIN));
            for i in (0..3).filter(|&i| got[i] < caps[i]) {
                let g = exact[i] - Fixed::from_int(got[i]);
                if g > gap {
                    gap = g;
                    best = Some(i);
                }
            }
            let Some(i) = best else { break };
            got[i] += 1;
            left -= 1;
        }
        got
    }

    #[test]
    fn whole_rounds_give_what_single_points_do() {
        let mut rng = moo3_core::GameRng::stream(5, &[1]);
        let mut many = 0;
        for _ in 0..20_000 {
            let exact = [(); 3].map(|()| Fixed::from_raw(rng.range_i64(0, 40 << 16)));
            let mut got = exact.map(|e| e.trunc());
            got[rng.range_i64(0, 3) as usize] += rng.range_i64(0, 2);
            let caps = got.map(|g| g + rng.range_i64(0, 60) * rng.range_i64(0, 2));
            let mut left = rng.range_i64(1, 150);
            let want = one_by_one(exact, got, caps, left);
            // As [`share_points`] goes about it.
            while left > 0 {
                let rounds = whole_rounds(&exact, &got, &caps, left);
                let open = (0..3).filter(|&i| got[i] < caps[i]).count() as i64;
                if rounds > 0 {
                    many += 1;
                    let caps = &caps;
                    let before = got;
                    for i in (0..3).filter(|&i| before[i] < caps[i]) {
                        got[i] += rounds;
                    }
                    left -= rounds * open;
                } else if open == 0 {
                    break;
                } else {
                    got = one_by_one(exact, got, caps, 1);
                    left -= 1;
                }
            }
            assert_eq!(got, want, "{exact:?} {caps:?}");
        }
        assert!(many > 10_000);
    }

    #[test]
    fn a_planet_keeps_five_turns_of_build_yields() {
        let mut b = Budget::default();
        // With none kept the smallest is still 100.
        assert_eq!(b.usual_yield(), Fixed::from_int(-100).div_int(3));
        for (money, points) in [(10, 5), (0, 0), (100, 100), (10, 0), (4, 2), (4, 3)] {
            b.note_yield(money, points);
        }
        // The first is gone; without 1 and 0 it is (1 + 1/2 + 3/4) / 3.
        assert_eq!(b.yields.len(), 5);
        assert_eq!(b.usual_yield(), Fixed::from_ratio(3, 4).unwrap());
    }

    #[test]
    fn debt_pays_interest_and_savings_earn_none() {
        let mut b = Budget {
            balance: -1000,
            ..Budget::default()
        };
        // 0.08 is 5242/65536: 1000 of debt costs 79.98, rounded to 80.
        assert_eq!(pay_interest(&mut b, debt_rate()), -80);
        assert_eq!(b.balance, -1080);
        // 100 of debt: -7.998 rounds to -8; 25 of debt: -1.9995 to -2.
        b.balance = -100;
        assert_eq!(pay_interest(&mut b, debt_rate()), -8);
        b.balance = -25;
        assert_eq!(pay_interest(&mut b, debt_rate()), -2);
        // A debt of 1 costs nothing (-0.08 rounds to 0).
        b.balance = -1;
        assert_eq!(pay_interest(&mut b, debt_rate()), 0);
        b.balance = 500;
        assert_eq!(pay_interest(&mut b, debt_rate()), 0);
        assert_eq!(b.balance, 500);
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn timed_turns_move_the_debt_rate() {
        // A ten-minute turn has one-minute segments, rounded up.
        assert_eq!(time_segment(0, 10), 1);
        assert_eq!(time_segment(60, 10), 1);
        assert_eq!(time_segment(61, 10), 2);
        assert_eq!(time_segment(599, 10), 10);
        assert_eq!(time_segment(5000, 10), 10);
        // Three minutes: 18-second segments.
        assert_eq!(time_segment(37, 3), 3);
        assert_eq!(time_segment(5, 0), 10);
        let f = |n| Fixed::from_int(n);
        let mut table = moo3_data::rules::RateAdjustments::default();
        table.surplus[0] = f(2);
        table.debt[0] = f(-4);
        table.debt[9] = f(4);
        let [surplus, debt] = rate_adjustments(&table, 1).unwrap();
        // Percent over 100, the raw value divided and truncated.
        assert_eq!(surplus, Fixed::from_raw(2 * 65536 / 100));
        assert_eq!(debt, Fixed::from_raw(-4 * 65536 / 100));
        assert_eq!(rate_adjustments(&table, 0), Some([Fixed::ZERO; 2]));
        assert_eq!(rate_adjustments(&table, 11), None);
        // A person's empire pays its moved rate, the computer the base.
        let mut e = crate::empire::Empire::new(
            moo3_core::EmpireId(0),
            "Made-up".into(),
            crate::empire::Controller::Human,
            0,
            None,
        );
        e.rate_adjust = [surplus, debt];
        assert_eq!(empire_debt_rate(&e), debt_rate() + debt);
        let mut b = Budget {
            balance: -1000,
            ..Budget::default()
        };
        // 0.04: 1000 of debt costs 40 rather than 80.
        assert_eq!(pay_interest(&mut b, empire_debt_rate(&e)), -40);
        e.controller = crate::empire::Controller::Ai;
        assert_eq!(empire_debt_rate(&e), debt_rate());
    }

    fn prices() -> Vec<Vec<Fixed>> {
        // Base row only: 1, 2, 4 ... 128 AU a point.
        (0..8).map(|t| vec![Fixed::from_int(1 << t)]).collect()
    }

    #[test]
    fn budget_and_split() {
        let b = Budget {
            balance: 100,
            income: 500,
            ..Budget::default()
        };
        // Income capped at 2 x 150 + 100 = 400.
        assert_eq!(available(&b, 150), 500);
        assert_eq!(available(&b, 1000), 600);
        let parts = split(1000, &DEFAULT_SHARES, 10);
        assert_eq!(parts, [0, 180, 180, 180, 80, 180, 0]);
        assert_eq!(split(1000, &DEFAULT_SHARES, 0)[RESEARCH], 0);
        assert_eq!(split(0, &DEFAULT_SHARES, 10), [0; CATEGORIES]);
        // 333 x 180 / 1000 = 59.94, truncated.
        assert_eq!(split(333, &DEFAULT_SHARES, 10)[RESEARCH], 59);
    }

    #[test]
    fn research_in_price_tiers() {
        let t = prices();
        // Capacity 10: the first 10 points cost 1 each, the next 10 cost 2.
        assert_eq!(buy_research(&t, 0, 10, 10), 10);
        assert_eq!(buy_research(&t, 0, 10, 20), 15);
        assert_eq!(buy_research(&t, 0, 10, 30), 20);
        assert_eq!(buy_research(&t, 0, 10, 0), 0);
        assert_eq!(buy_research(&t, 0, 0, 50), 0);
        // Past the levels the table has: the last row.
        assert_eq!(tier_price(&t, 2, 9), Fixed::from_int(4));
        // The last tier takes all that is left but still sells at most
        // the capacity: 1+2+4+...+64 = 127 x 10 AU buy 70 points, then
        // 10 000 AU at 128 each buy 78, capped at 10.
        assert_eq!(buy_research(&t, 0, 10, 1270 + 10_000), 80);
    }

    #[test]
    fn the_empire_buys_above_what_its_planets_bought() {
        let t = prices();
        // Capacity 10, 15 AU: 10 at 1, then 2 points at 2 (1 AU over).
        let (points, tiers) = buy_in_tiers(&t, 0, 10, 15);
        assert_eq!((points, tiers[0], tiers[1]), (12, 10, 2));
        // The empire's money starts where the planets stopped: tier 0 is
        // full, tier 1 has 8 points of room at 2 AU.
        assert_eq!(additional_research(&t, 0, 10, &tiers, 16), 8);
        // 16 more AU go to tier 2 at 4: 4 points more.
        assert_eq!(additional_research(&t, 0, 10, &tiers, 32), 12);
        // Tiers' points are not capped, and the last sells without limit:
        // with no room anywhere, 128 x 3 AU buy 3 points at the last tier.
        let full = [10; TIERS];
        assert_eq!(additional_research(&t, 0, 10, &full, 384), 3);
        assert_eq!(additional_research(&t, 0, 10, &full, 0), 0);
    }

    #[test]
    fn money_wraps_past_16_bits() {
        let t = prices();
        // 65 536 AU in the last tier divide as 0 (the original's shift).
        assert_eq!(points_for(65_536, Fixed::ONE), 0);
        assert_eq!(points_for(65_537, Fixed::ONE), 1);
        assert_eq!(buy_research(&t, 0, 1_000_000, 70_000), 70_000 - 65_536);
    }

    /// A planet whose building makes no pollution.
    fn clean() -> crate::pollution::Pollution {
        crate::pollution::Pollution {
            per_unit: Fixed::ZERO,
            ..Default::default()
        }
    }

    #[test]
    fn a_queue_needs_no_more_points_than_it_has_money() {
        // An AU of clean-up on each AU of building: 200 AU buy 100 points.
        // The first queue needs 5,000 points but asks for 100, its money,
        // so the two weigh 100 and 50, halved for the clean-up.
        let pollution = crate::pollution::Pollution::default();
        assert_eq!(pollution.factor(), Fixed::from_int(2));
        let price = [vec![Fixed::ONE]];
        let money = build_money(&price, 0, 1000, [100, 100, 0], [5000, 50, 0], &pollution);
        assert_eq!(money, [66, 34, 0]);
    }

    #[test]
    fn queues_get_only_the_money_they_can_use() {
        let t = prices();
        let buy = |money, needs, p: &_| build_money(&t, 0, 50, money, needs, p);
        // 30 points at 1 AU each is all the first queue needs.
        assert_eq!(buy([180, 0, 0], [30, 0, 0], &clean()), [30, 0, 0]);
        // An empty queue takes nothing, and leaves the tier to the other.
        assert_eq!(buy([100, 50, 0], [0, 1000, 0], &clean()), [0, 50, 0]);
        // 50 points at 1, then 130 AU at 2, which buy 50 at 2 and leave
        // 30 for the third tier.
        assert_eq!(buy([180, 0, 0], [1000, 0, 0], &clean()), [180, 0, 0]);
        // With clean-up at 1 AU for each AU, 50 points cost 100 of the
        // 180, and the 80 left are half for points.
        let dirty = crate::pollution::Pollution::default();
        assert_eq!(buy([180, 0, 0], [1000, 0, 0], &dirty), [90, 0, 0]);
        // The planet absorbs the first 60: 50 points for 50, then 130
        // at 2, of which 10 are free and 120 cost double.
        let absorbs = crate::pollution::Pollution {
            base: Fixed::from_int(-60),
            ..dirty
        };
        assert_eq!(buy([180, 0, 0], [1000, 0, 0], &absorbs), [120, 0, 0]);
        // No industry buys nothing before the last tier (128 AU a point).
        assert_eq!(
            build_money(&t, 0, 0, [1280, 0, 0], [5, 0, 0], &clean()),
            [640, 0, 0]
        );
    }

    #[test]
    fn spending_takes_research_from_the_balance() {
        let t = prices();
        let mut b = Budget {
            balance: 0,
            income: 1000,
            pollution: clean(),
            ..Budget::default()
        };
        let c = Capacity {
            research: 100,
            research_prices: &t,
            research_level: 0,
            industry: 50,
            build_prices: &t,
            build_level: 0,
            needs: [0; 3],
            regions: 1,
            terraform_cap: 0,
            terraform_upkeep: 0,
            clearing: 0,
        };
        let p = spend(&mut b, 1000, &c).research;
        assert_eq!(p, 100 + 40);
        assert_eq!(b.research_points, p);
        assert_eq!(b.balance, -180);
        // With ships queued, category 1 buys build points too: 50 at 1,
        // then 130 at 2 buys 50 more (capped by the industry), 15 left
        // at 4 buy 3... until the money runs out.
        let mut b = Budget {
            balance: 0,
            income: 1000,
            pollution: clean(),
            ..Budget::default()
        };
        let got = spend(
            &mut b,
            1000,
            &Capacity {
                needs: [1000, 0, 0],
                ..c
            },
        );
        assert_eq!(got.research, 140);
        assert_eq!(got.military_points, 50 + 50 + 7);
        assert_eq!(b.balance, -360);
        // The same with pollution: 90 for points and 90 to clean up.
        let mut b = Budget {
            balance: 0,
            income: 1000,
            ..Budget::default()
        };
        let got = spend(
            &mut b,
            1000,
            &Capacity {
                needs: [1000, 0, 0],
                ..c
            },
        );
        assert_eq!(got.military_points, 50 + 20);
        assert_eq!(b.balance, -360);
        assert_eq!(b.pollution.unpaid, 0);
    }

    #[test]
    fn upkeep_is_paid_before_the_shares() {
        let t: Vec<Vec<Fixed>> = vec![vec![Fixed::ONE]; TIERS];
        let c = Capacity {
            research: 1000,
            research_prices: &t,
            research_level: 0,
            industry: 0,
            build_prices: &t,
            build_level: 0,
            needs: [0; 3],
            regions: 1,
            terraform_cap: 0,
            terraform_upkeep: 0,
            clearing: 0,
        };
        let mut b = Budget {
            income: 1000,
            shares: [0, 0, 0, 0, 0, 500, 0],
            upkeep: [0, 60, 10, 30, 0],
            ..Budget::default()
        };
        // 100 of upkeep, then half of the 900 left for research.
        assert_eq!(to_split(&b, 5000), 900);
        assert_eq!(spend(&mut b, 5000, &c).research, 450);
        assert_eq!(b.balance, -550);
        // Money short of the upkeep all goes to it, and nothing else.
        let mut poor = Budget {
            income: 70,
            balance: 0,
            ..b.clone()
        };
        let got = spend(&mut poor, 5000, &Capacity { clearing: 5, ..c });
        assert_eq!((got.research, got.clearing), (0, 0));
        assert_eq!(poor.balance, -70);
        // Clearing specials takes what it costs of the money left.
        let mut b = Budget { balance: 0, ..b };
        b.upkeep[TERRAFORMING] = 5;
        let got = spend(&mut b, 5000, &Capacity { clearing: 5, ..c });
        assert_eq!((got.research, got.clearing), (447, 5));
        assert_eq!(b.balance, -100 - 5 - 447);
    }

    #[test]
    fn points_shared_by_money() {
        // 11 points over 300, 200 and 100 AU: 5, 3 and 1 by share, and
        // the two left go to the second least (200), then the least.
        assert_eq!(
            share_points(Fixed::from_int(11), [300, 200, 100], NO_LIMIT),
            [5, 4, 2]
        );
        // With 10, one is left and the least money gets it.
        assert_eq!(
            share_points(Fixed::from_int(10), [300, 200, 100], NO_LIMIT),
            [5, 3, 2]
        );
        // One left goes to the least money.
        assert_eq!(
            share_points(Fixed::from_int(7), [0, 100, 200], NO_LIMIT),
            [0, 3, 4]
        );
        // Larger remainders: after the two small ones, by the gap.
        assert_eq!(
            share_points(Fixed::from_int(11), [1, 1, 1], NO_LIMIT),
            [4, 4, 3]
        );
        assert_eq!(
            share_points(Fixed::from_int(9), [0, 0, 50], NO_LIMIT),
            [0, 0, 9]
        );
        assert_eq!(
            share_points(Fixed::from_int(5), [0, 0, 0], NO_LIMIT),
            [0, 0, 0]
        );
    }
}
