//! What an empire's military grants (budget item 1) buy: build points for
//! its planets' military queues, at the prices the planets themselves pay
//! past their industry (`0x633990`, at the end of empire slot 78,
//! `0x6777c0`). See `docs/reverse-engineering/economy-turn.md`, "Military
//! grants".

// Original functions this module covers (checked for plan section 9.39, see
// docs/parity/function-verdicts.tsv):
// - 0x633990: spending the grants tier by tier.
// - 0x633910: the order of the planets, most industry first.

use std::collections::VecDeque;

use moo3_core::{Fixed, GameRng};

use crate::projects::ceil;
use crate::shipyard::{points_left, BuildItem};
use crate::spending::{tier_price, TIERS};

/// The most passes over a tier's planets.
const PASSES: usize = 10_000;
/// Turns after which an item is paid for in part.
const PATIENCE: i64 = 5;

/// A planet that still has military building to pay for once it has spent
/// its own budget (planet slot 45 lists it, `0x69be90`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Site {
    pub industry: i64,
    /// AU of building before clean-up is charged for.
    pub free: Fixed,
    /// What an AU costs with its clean-up after that.
    pub factor: Fixed,
    /// The points each price tier still sells.
    pub room: [i64; TIERS],
    pub queue: Vec<BuildItem>,
    /// The items finished, in order.
    pub done: Vec<BuildItem>,
}

impl Site {
    /// What `points` cost at `price`, with clean-up.
    fn cost(&self, price: Fixed, points: i64) -> i64 {
        let plain = ceil(price * Fixed::from_int(points));
        let free = self.free.round();
        let dear = |au: i64| ceil(self.factor * Fixed::from_int(au));
        if free < 1 {
            dear(plain)
        } else if plain < free {
            plain
        } else {
            dear(plain - free) + free
        }
    }

    /// Buy `points` at `tier`, or what `money` reaches. Returns the money
    /// left. With `over`, money that is just enough counts as too little:
    /// the points are then the money over the last point's price.
    fn buy(&mut self, price: Fixed, tier: usize, points: i64, money: i64, over: bool) -> i64 {
        let cost = self.cost(price, points);
        let plain = ceil(price * Fixed::from_int(points));
        let mut each = price;
        if self.free.round() >= 1 && plain < self.free.round() {
            self.free -= Fixed::from_int(plain);
        } else {
            if self.free.round() >= 1 {
                self.free = Fixed::ZERO;
            }
            each = price * self.factor;
        }
        let (points, left) = if money < cost || (over && money == cost) {
            let reach = reach(money, each);
            let unlimited = reach == i64::from(i32::MAX);
            (if unlimited { reach } else { reach.min(points) }, 0)
        } else {
            self.room[tier] -= points;
            (points, money - cost)
        };
        let done = crate::shipyard::progress_granted(&mut self.queue, points);
        self.done.extend(done);
        left
    }

    /// What the item at the front still needs.
    fn front(&self) -> i64 {
        self.queue.first().map_or(0, |i| i.cost - i.progress)
    }
}

/// The points `money` buys at `price` (`0x6f4850`). The original shifts the
/// money up in 32 bits, so from 32,768 AU it may come out below 0, which
/// the queue then reads as no limit.
fn reach(money: i64, price: Fixed) -> i64 {
    let wide = i64::from(((money as u32) << 16) as i32);
    let points = Fixed::from_raw(wide)
        .checked_div(price)
        .map_or(0, Fixed::round);
    if points < 0 {
        i64::from(i32::MAX)
    } else {
        points
    }
}

/// Spend `money` on `sites`, and return what is left of it, with the site
/// of each item finished, in the order they were. `level` is the empire's `OverProd` achievement (empire slot 213).
///
/// Each planet starts in its cheapest price tier with room. In a tier the
/// items at the front of the queues come first: those the tier has room for
/// and the money pays for whole, or that have been built for
/// [`PATIENCE`] turns, in a random order, until none is left. Then the
/// planets with the most industry fill their queues at that price, and all
/// go on to the next tier. In the last tier the planets take turns, an
/// item each, three rounds at most.
pub(crate) fn spend(
    prices: &[Vec<Fixed>],
    level: usize,
    sites: &mut [Site],
    money: i64,
    rng: &mut GameRng,
) -> (i64, Vec<usize>) {
    let mut left = money.max(0);
    let mut finished = Vec::new();
    if left == 0 {
        return (0, finished);
    }
    // One site buys, and what it finishes is noted.
    let mut buy = |sites: &mut [Site], i: usize, (price, tier), points, money, over| {
        let site: &mut Site = &mut sites[i];
        let before = site.done.len();
        let left = site.buy(price, tier, points, money, over);
        finished.extend((before..site.done.len()).map(|_| i));
        left
    };
    let mut order: Vec<usize> = (0..sites.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(sites[i].industry));
    let mut tiers: [VecDeque<usize>; TIERS] = Default::default();
    for i in order {
        if let Some(t) = sites[i].room.iter().position(|&r| r > 0) {
            tiers[t].push_back(i);
        }
    }
    for tier in 0..TIERS - 1 {
        let price = tier_price(prices, tier, level);
        for _ in 0..PASSES {
            if left <= 0 {
                break;
            }
            tiers[tier].retain(|&i| !sites[i].queue.is_empty());
            let mut ready: Vec<usize> = tiers[tier]
                .iter()
                .copied()
                .filter(|&i| {
                    let s = &sites[i];
                    let need = s.front();
                    need != 0
                        && s.room[tier] > 0
                        && ((need < s.room[tier] && s.cost(price, need) <= left)
                            || s.queue[0].turns >= PATIENCE)
                })
                .collect();
            if ready.is_empty() {
                break;
            }
            while !ready.is_empty() && left > 0 {
                let i = ready.remove(rng.below(ready.len() as u64) as usize);
                let points = sites[i].front().min(sites[i].room[tier]);
                if points > 0 {
                    left = buy(sites, i, (price, tier), points, left, false);
                }
            }
        }
        while left > 0 {
            let Some(i) = tiers[tier].pop_front() else {
                break;
            };
            if sites[i].queue.is_empty() {
                continue;
            }
            let points = points_left(&sites[i].queue).min(sites[i].room[tier]);
            if points > 0 {
                left = buy(sites, i, (price, tier), points, left, true);
            }
            tiers[tier + 1].push_back(i);
        }
    }
    let last = &mut tiers[TIERS - 1];
    let price = tier_price(prices, TIERS - 1, level);
    let mut turns = last.len() * 3;
    while left > 0 && turns > 0 {
        let Some(i) = last.pop_front() else {
            break;
        };
        let points = sites[i].front();
        if sites[i].queue.is_empty() {
            turns -= 1;
        } else if points > 0 {
            left = buy(sites, i, (price, TIERS - 1), points, left, false);
            last.push_back(i);
            turns -= 1;
        }
    }
    (left, finished)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tier `t` costs `t + 1` AU a point.
    fn prices() -> Vec<Vec<Fixed>> {
        (1..=TIERS as i64)
            .map(|p| vec![Fixed::from_int(p)])
            .collect()
    }

    fn site(industry: i64, costs: &[i64]) -> Site {
        let mut room = [industry; TIERS];
        room[TIERS - 1] = i64::from(i32::MAX);
        // Each has had its turn: grants do not count as one.
        let item = |&cost: &i64| {
            let cost_au = Fixed::from_int(cost);
            let mut i = BuildItem::new(0, 1, cost_au, Fixed::ZERO, Fixed::ONE);
            i.turns = 1;
            i
        };
        Site {
            industry,
            factor: Fixed::ONE,
            room,
            queue: costs.iter().map(item).collect(),
            ..Site::default()
        }
    }

    fn run(sites: &mut [Site], money: i64) -> i64 {
        spend(&prices(), 0, sites, money, &mut GameRng::new(1)).0
    }

    #[test]
    fn whole_items_come_first_and_the_rest_comes_back() {
        // The small planet's item fits the first tier; the big planet's
        // does not, though it has the most industry.
        let mut s = [site(100, &[150]), site(50, &[40])];
        assert_eq!(run(&mut s, 60), 0);
        assert_eq!(s[1].done.len(), 1);
        assert_eq!((s[0].done.len(), s[0].queue[0].progress), (0, 20));
        // 100 points at 1 AU and 50 at 2: what is over comes back.
        let mut s = [site(100, &[150])];
        assert_eq!(run(&mut s, 300), 100);
        assert!(s[0].queue.is_empty());
        // Nothing to build, or no industry: all of it does.
        assert_eq!(run(&mut [site(100, &[])], 70), 70);
        assert_eq!(run(&mut [], 70), 70);
    }

    #[test]
    fn finished_items_are_noted_in_the_order_they_finish() {
        // Both of the small planet's items fit the first tier, the second
        // once the first is done; the big planet's comes a tier later.
        let mut s = [site(100, &[150]), site(50, &[20, 10])];
        let (_, order) = spend(&prices(), 0, &mut s, 1000, &mut GameRng::new(1));
        assert_eq!(order, [1, 1, 0]);
    }

    #[test]
    fn building_past_what_the_planet_absorbs_costs_its_clean_up() {
        let mut s = [site(100, &[60])];
        s[0].factor = Fixed::from_int(2);
        s[0].free = Fixed::from_int(20);
        // 20 plain and 40 at twice the price.
        assert_eq!(run(&mut s, 100), 0);
        assert_eq!(s[0].done.len(), 1);
        assert_eq!(s[0].free, Fixed::ZERO);
        let mut s = [site(100, &[60])];
        s[0].factor = Fixed::from_int(2);
        assert_eq!(run(&mut s, 60), 0);
        assert_eq!(s[0].queue[0].progress, 30);
    }

    #[test]
    fn a_very_large_sum_wraps() {
        assert_eq!(reach(100, Fixed::from_int(2)), 50);
        assert_eq!(reach(32_767, Fixed::ONE), 32_767);
        assert_eq!(reach(40_000, Fixed::ONE), i64::from(i32::MAX));
        assert_eq!(reach(65_546, Fixed::ONE), 10);
    }

    #[test]
    fn the_last_tier_goes_round_the_planets() {
        let only_last = |mut s: Site| {
            s.room = [0; TIERS];
            s.room[TIERS - 1] = i64::from(i32::MAX);
            s
        };
        let mut s = [
            only_last(site(10, &[5, 5, 5, 5, 5, 5, 5])),
            only_last(site(20, &[5])),
        ];
        // Six goes in all: the second planet's item, its empty queue, and
        // four of the first's.
        assert_eq!(run(&mut s, 1000), 1000 - 5 * 40);
        assert_eq!((s[0].done.len(), s[1].done.len()), (4, 1));
    }
}
