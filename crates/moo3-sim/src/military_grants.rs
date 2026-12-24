//! What an empire's military grants (budget item 1) build (`0x633990`).
//!
//! Once every planet has spent its own budget (planet slot 45), each with
//! something left in its military queue lists the industry it has not used
//! at each price tier. The grants buy that up, a tier at a time over all
//! the empire's planets, and what they cannot use goes back to the
//! treasury. The person's empire does this too.

use moo3_core::{Fixed, GameRng};

use crate::projects::ceil;
use crate::shipyard::BuildItem;
use crate::spending::{tier_price, TIERS};

/// Turns in the queue after which an item is paid for even when a tier
/// cannot finish it.
const LONG_WAIT: i64 = 5;
/// Rounds of draws a tier gets at most.
const ROUNDS: u32 = 10_000;

/// A planet with a military queue, as its own spending left it (the 0x38
/// byte record slot 45 adds at its end).
#[derive(Debug, Clone)]
pub struct Yard {
    pub queue: Vec<BuildItem>,
    /// Its industry (slot 181).
    pub industry: i64,
    /// The points it can still sell at each tier; the last has no limit.
    pub left: [i64; TIERS],
    /// The pollution the planet can still absorb
    /// ([`crate::pollution::Pollution::room`]). The original takes it for
    /// AU of building.
    pub room: Fixed,
    /// What an AU of building costs with its clean-up
    /// ([`crate::pollution::Pollution::factor`]).
    pub factor: Fixed,
    /// The items the grants finished.
    pub done: Vec<BuildItem>,
}

impl Yard {
    fn first_need(&self) -> Option<i64> {
        self.queue.first().map(|i| i.cost - i.progress)
    }

    /// What `points` cost at `price`, whether that takes up all the room,
    /// and the price of a point then.
    fn cost(&self, points: i64, price: Fixed) -> (i64, bool, Fixed) {
        let plain = ceil(price * Fixed::from_int(points));
        let room = self.room.round();
        if room < 1 {
            let dirty = ceil(self.factor * Fixed::from_int(plain));
            (dirty, false, price * self.factor)
        } else if plain < room {
            (plain, false, price)
        } else {
            let dirty = ceil(self.factor * Fixed::from_int(plain - room)) + room;
            (dirty, true, price * self.factor)
        }
    }

    /// Pay for up to `points` at `price` from `money`. True when the money
    /// covered them all; it is gone otherwise.
    fn buy(&mut self, points: i64, price: Fixed, money: &mut i64, exact: bool) -> bool {
        let (cost, full, unit) = self.cost(points, price);
        if full {
            self.room = Fixed::ZERO;
        } else if self.room.round() >= 1 {
            self.room -= Fixed::from_int(cost);
        }
        let covered = cost < *money || (exact && cost == *money);
        let points = if covered {
            *money -= cost;
            points
        } else {
            let some = Fixed::from_int(*money).checked_div(unit);
            *money = 0;
            some.unwrap_or(Fixed::ZERO).round().min(points)
        };
        let done = crate::shipyard::pay(&mut self.queue, points);
        self.done.extend(done);
        covered
    }
}

/// Spend `money` on the yards' military queues at `prices` (level `level`,
/// the empire's own `OverProd`), and return what is left.
pub fn spend(
    prices: &[Vec<Fixed>],
    level: usize,
    mut money: i64,
    yards: &mut [Yard],
    rng: &mut GameRng,
) -> i64 {
    if money <= 0 {
        return money;
    }
    // Each yard starts at its first tier with industry left, the most
    // industry first. The original's sort leaves ties in no set order.
    let mut tiers: [Vec<usize>; TIERS] = Default::default();
    for (i, y) in yards.iter().enumerate() {
        if let Some(t) = y.left.iter().position(|&l| l > 0) {
            tiers[t].push(i);
        }
    }
    for t in &mut tiers {
        t.sort_by_key(|&i| std::cmp::Reverse(yards[i].industry));
    }
    for t in 0..TIERS - 1 {
        let price = tier_price(prices, t, level);
        // First the items this tier can finish and those that have waited
        // long, one yard at a time, drawn at random.
        for _ in 0..ROUNDS {
            if money <= 0 {
                break;
            }
            tiers[t].retain(|&i| !yards[i].queue.is_empty());
            let mut picks: Vec<usize> = tiers[t]
                .iter()
                .copied()
                .filter(|&i| {
                    let y = &yards[i];
                    let need = y.first_need().unwrap_or(0);
                    let finishes = need < y.left[t] && y.cost(need, price).0 <= money;
                    let waited = y.queue.first().is_some_and(|q| q.turns >= LONG_WAIT);
                    need != 0 && y.left[t] > 0 && (finishes || waited)
                })
                .collect();
            if picks.is_empty() {
                break;
            }
            while !picks.is_empty() && money > 0 {
                let k = rng.below(picks.len() as u64) as usize;
                let y = &mut yards[picks[k]];
                let points = y.first_need().unwrap_or(0).min(y.left[t]);
                if points >= 1 && !y.buy(points, price, &mut money, true) {
                    break;
                }
                y.left[t] -= points.max(0);
                picks.remove(k);
            }
        }
        // Then each queue in turn takes all the tier has left; what it
        // still needs waits for the next tier.
        for i in std::mem::take(&mut tiers[t]) {
            if money <= 0 {
                break;
            }
            let y = &mut yards[i];
            if y.queue.is_empty() {
                continue;
            }
            let points = y.left[t].min(crate::shipyard::points_left(&y.queue));
            if points >= 1 {
                if !y.buy(points, price, &mut money, false) {
                    break;
                }
                y.left[t] -= points;
            }
            tiers[t + 1].push(i);
        }
    }
    // The last tier sells without limit: three rounds of an item each.
    let price = tier_price(prices, TIERS - 1, level);
    let mut last: std::collections::VecDeque<usize> = std::mem::take(&mut tiers[TIERS - 1]).into();
    let mut tries = last.len() * 3;
    while money > 0 && tries > 0 {
        let Some(i) = last.pop_front() else { break };
        let y = &mut yards[i];
        let Some(need) = y.first_need() else {
            tries -= 1;
            continue;
        };
        if need > 0 {
            tries -= 1;
            if y.buy(need, price, &mut money, true) {
                last.push_back(i);
            }
        }
    }
    money
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn item(cost: i64, turns: i64) -> BuildItem {
        let one = Fixed::ONE;
        let mut i = BuildItem::new(0, 1, Fixed::from_int(cost), Fixed::ZERO, one);
        i.turns = turns;
        i
    }

    fn yard(industry: i64, used: i64, cost: i64) -> Yard {
        let mut left = [industry; TIERS];
        left[0] -= used;
        left[TIERS - 1] = i64::from(i32::MAX);
        Yard {
            queue: vec![item(cost, 1)],
            industry,
            left,
            room: Fixed::ZERO,
            factor: Fixed::ONE,
            done: Vec::new(),
        }
    }

    fn prices() -> Vec<Vec<Fixed>> {
        (0..TIERS as u32)
            .map(|t| vec![Fixed::from_int(1 << t)])
            .collect()
    }

    fn run(money: i64, yards: &mut [Yard]) -> i64 {
        spend(&prices(), 0, money, yards, &mut GameRng::new(1))
    }

    #[test]
    fn grants_fill_a_tier_everywhere_before_the_next() {
        let mut y = [yard(100, 30, 5000), yard(200, 50, 5000)];
        // 70 and 150 points are left at the first price, 1 AU.
        assert_eq!(run(220, &mut y), 0);
        assert_eq!(y.each_ref().map(|y| y.queue[0].progress), [70, 150]);
        // The next AU go to the bigger yard, at 2 AU a point.
        let mut y = [yard(100, 30, 5000), yard(200, 50, 5000)];
        assert_eq!(run(320, &mut y), 0);
        assert_eq!(y.each_ref().map(|y| y.queue[0].progress), [70, 200]);
    }

    #[test]
    fn what_can_be_finished_comes_first_and_the_rest_goes_back() {
        // The small yard's item can be finished; the big one's cannot.
        let mut y = [yard(1000, 0, 9000), yard(100, 0, 60)];
        assert_eq!(run(60, &mut y), 0);
        assert_eq!(y[1].done.len(), 1);
        assert_eq!(y[0].queue[0].progress, 0);
        // With nothing else to build the money is not lost.
        let mut y = [yard(100, 0, 60)];
        assert_eq!(run(500, &mut y), 440);
        assert_eq!(run(500, &mut []), 500);
    }

    #[test]
    fn pollution_makes_points_dearer_past_the_room() {
        let mut y = [yard(1000, 0, 9000)];
        y[0].factor = Fixed::from_int(2);
        y[0].room = Fixed::from_int(40);
        // 40 AU at 1 AU a point, the rest at 2: all 1000 would cost 1960.
        assert_eq!(y[0].cost(1000, Fixed::ONE).0, 1960);
        // Short of that, the original prices every point with clean-up.
        assert_eq!(run(300, &mut y), 0);
        assert_eq!(y[0].queue[0].progress, 150);
    }

    #[test]
    fn a_grant_gives_no_turn() {
        let mut y = [yard(100, 0, 60)];
        y[0].queue[0].turns = 0;
        y[0].queue[0].min_turns = 1;
        run(500, &mut y);
        assert!(y[0].done.is_empty());
        assert_eq!((y[0].queue[0].turns, y[0].queue[0].progress), (0, 59));
    }
}
