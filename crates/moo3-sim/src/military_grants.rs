//! Military grants: how an empire's budget item 1 is spent on its
//! planets' military queues (`0x633990`, the last thing empire slot 78,
//! `0x6777c0`, does). See `docs/reverse-engineering/economy-turn.md`,
//! "Military grants".

use moo3_core::{Fixed, GameRng};

use crate::projects::ceil;
use crate::shipyard::{points_left, progress_granted, BuildItem};
use crate::spending::TIERS;

/// The last price tier, which sells without limit.
const LAST: usize = TIERS - 1;
/// An item that has had points this many turns is helped even when the
/// money or the tier cannot finish it.
const LONG_WAIT: i64 = 5;
/// The original gives up on a tier's first pass after this many rounds.
const ROUNDS: usize = 10_000;

/// A planet whose military queue still wants points after its own
/// spending. Slot 45 (`0x69be90`) lists them in the empire's planet order.
#[derive(Debug, Clone, Default)]
pub(crate) struct Site {
    pub queue: Vec<BuildItem>,
    /// Its industry, whole points.
    pub industry: i64,
    /// The pollution it still absorbs after its own building
    /// ([`crate::pollution::Pollution::absorbs`]), read here as AU.
    pub absorb: Fixed,
    /// What an AU of building costs with its clean-up
    /// ([`crate::pollution::Pollution::factor`]).
    pub factor: Fixed,
    /// The points each price tier can still sell it.
    pub room: [i64; TIERS],
}

impl Site {
    /// What `points` cost at `price`, with their clean-up once the planet
    /// absorbs no more, and the price of each point then.
    fn cost(&self, points: i64, price: Fixed) -> (i64, Fixed) {
        let money = ceil(Fixed::from_int(points) * price);
        let free = self.absorb.round();
        let dirty = |money| ceil(Fixed::from_int(money) * self.factor);
        if free < 1 {
            (dirty(money), price * self.factor)
        } else if money < free {
            (money, price)
        } else {
            (dirty(money - free) + free, price * self.factor)
        }
    }

    /// [`Site::cost`], with what the planet absorbs used up.
    fn charge(&mut self, points: i64, price: Fixed) -> (i64, Fixed) {
        let cost = self.cost(points, price);
        let money = ceil(Fixed::from_int(points) * price);
        let free = self.absorb.round();
        if free >= 1 {
            self.absorb = if money < free {
                self.absorb - Fixed::from_int(money)
            } else {
                Fixed::ZERO
            };
        }
        cost
    }

    /// The points the first item still needs.
    fn need(&self) -> i64 {
        self.queue.first().map_or(0, |i| i.cost - i.progress)
    }
}

/// The points the last `money` buys, at most `points`. The division
/// (`0x6f4850`) keeps the money's low 16 bits, with their sign.
fn last_points(money: i64, price: Fixed, points: i64) -> i64 {
    let money = Fixed::from_int(i64::from(money as i16));
    let bought = money.checked_div(price).unwrap_or(Fixed::ZERO);
    bought.round().min(points)
}

/// The money left, and what it finished.
struct Purse {
    left: i64,
    done: Vec<(usize, BuildItem)>,
}

impl Purse {
    fn build(&mut self, sites: &mut [Site], at: usize, points: i64) {
        let done = progress_granted(&mut sites[at].queue, points);
        self.done.extend(done.into_iter().map(|item| (at, item)));
    }
}

/// Spend `money` at the price of each tier, and return what is left and
/// the items finished, each with its place in `sites`.
///
/// Each planet starts at the first tier it has points left in, biggest
/// industry first. In each tier the planets whose first item the money and
/// the tier can finish (or that has waited [`LONG_WAIT`] turns) are served
/// first, in random order; then the rest in turn buy what the tier still
/// sells them and move on to the next. The last tier has no limit: there
/// each planet finishes an item at a time, about three in all.
pub(crate) fn spend(
    money: i64,
    prices: &[Fixed; TIERS],
    sites: &mut [Site],
    rng: &mut GameRng,
) -> (i64, Vec<(usize, BuildItem)>) {
    let mut purse = Purse {
        left: money,
        done: Vec::new(),
    };
    let mut tiers: [Vec<usize>; TIERS] = Default::default();
    for (i, s) in sites.iter().enumerate() {
        if let Some(t) = s.room.iter().position(|&r| r > 0) {
            tiers[t].push(i);
        }
    }
    for t in &mut tiers {
        t.sort_by_key(|&i| std::cmp::Reverse(sites[i].industry));
    }
    for t in 0..LAST {
        if purse.left <= 0 {
            break;
        }
        finish_firsts(t, prices[t], &mut tiers[t], sites, &mut purse, rng);
        for at in std::mem::take(&mut tiers[t]) {
            if purse.left <= 0 {
                break;
            }
            let s = &mut sites[at];
            if s.queue.is_empty() {
                continue;
            }
            let points = s.room[t].min(points_left(&s.queue));
            if points >= 1 {
                let (cost, price) = s.charge(points, prices[t]);
                if cost >= purse.left {
                    let points = last_points(purse.left, price, points);
                    purse.left = 0;
                    purse.build(sites, at, points);
                    break;
                }
                purse.left -= cost;
                s.room[t] -= points;
                purse.build(sites, at, points);
            }
            tiers[t + 1].push(at);
        }
    }
    finish_in_turn(prices[LAST], &tiers[LAST], sites, &mut purse);
    (purse.left, purse.done)
}

/// A tier's first pass: planets whose first item it can finish.
fn finish_firsts(
    t: usize,
    price: Fixed,
    tier: &mut Vec<usize>,
    sites: &mut [Site],
    purse: &mut Purse,
    rng: &mut GameRng,
) {
    for _ in 0..ROUNDS {
        if purse.left <= 0 {
            return;
        }
        tier.retain(|&i| !sites[i].queue.is_empty());
        let mut ready: Vec<usize> = tier
            .iter()
            .copied()
            .filter(|&i| {
                let s = &sites[i];
                let need = s.need();
                if need == 0 || s.room[t] <= 0 {
                    return false;
                }
                (need < s.room[t] && s.cost(need, price).0 <= purse.left)
                    || s.queue[0].turns >= LONG_WAIT
            })
            .collect();
        if ready.is_empty() {
            return;
        }
        while !ready.is_empty() && purse.left > 0 {
            let at = ready.remove(rng.range_i64(0, ready.len() as i64) as usize);
            let s = &mut sites[at];
            let points = s.need().min(s.room[t]);
            if points < 1 {
                continue;
            }
            let (cost, price) = s.charge(points, price);
            if purse.left < cost {
                let points = last_points(purse.left, price, points);
                purse.left = 0;
                purse.build(sites, at, points);
            } else {
                purse.left -= cost;
                s.room[t] -= points;
                purse.build(sites, at, points);
            }
        }
    }
}

/// The last tier: one item a planet, round and round.
fn finish_in_turn(price: Fixed, tier: &[usize], sites: &mut [Site], purse: &mut Purse) {
    let mut line: std::collections::VecDeque<usize> = tier.iter().copied().collect();
    let mut tries = 3 * line.len();
    while purse.left > 0 && tries > 0 {
        let Some(at) = line.pop_front() else {
            return;
        };
        let s = &mut sites[at];
        if s.queue.is_empty() {
            tries -= 1;
            continue;
        }
        let points = s.need();
        if points <= 0 {
            continue;
        }
        let (cost, price) = s.charge(points, price);
        if purse.left < cost {
            let points = last_points(purse.left, price, points);
            purse.left = 0;
            purse.build(sites, at, points);
        } else {
            purse.left -= cost;
            s.room[LAST] -= points;
            purse.build(sites, at, points);
            line.push_back(at);
        }
        tries -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(cost: i64, progress: i64) -> BuildItem {
        BuildItem {
            design: 0,
            count: 1,
            cost,
            min_turns: 1,
            turns: 1,
            progress,
            building: None,
            troop: false,
            governor: false,
            region: None,
        }
    }

    fn site(queue: Vec<BuildItem>, industry: i64) -> Site {
        let mut room = [industry; TIERS];
        room[LAST] = i64::from(i32::MAX);
        Site {
            queue,
            industry,
            absorb: Fixed::ZERO,
            factor: Fixed::ONE,
            room,
        }
    }

    /// Tier `t` costs `t + 1` AU a point.
    fn prices() -> [Fixed; TIERS] {
        std::array::from_fn(|t| Fixed::from_int(t as i64 + 1))
    }

    fn run(money: i64, sites: &mut [Site]) -> (i64, Vec<(usize, BuildItem)>) {
        spend(money, &prices(), sites, &mut GameRng::new(1))
    }

    #[test]
    fn grants_finish_what_the_money_can() {
        let mut s = [site(vec![item(50, 20)], 100)];
        let (left, done) = run(100, &mut s);
        assert_eq!((left, done.len()), (70, 1));
        assert!(s[0].queue.is_empty());
    }

    #[test]
    fn a_ship_out_of_reach_gets_what_there_is() {
        // 30 points wanted and 12 AU: twelve points at the first price.
        let mut s = [site(vec![item(50, 20)], 100)];
        let (left, done) = run(12, &mut s);
        assert_eq!((left, done.len()), (0, 0));
        assert_eq!(s[0].queue[0].progress, 32);
        // The grant does not count as a turn of building.
        assert_eq!(s[0].queue[0].turns, 1);
    }

    #[test]
    fn a_full_tier_sells_on_at_the_next_price() {
        // Ten points at 1 AU, ten at 2, five at 3.
        let mut s = [site(vec![item(25, 0)], 10)];
        let (left, done) = run(100, &mut s);
        assert_eq!((left, done.len()), (100 - 10 - 20 - 15, 1));
    }

    #[test]
    fn a_planet_that_used_up_a_tier_starts_at_the_next() {
        let mut s = [site(vec![item(5, 0)], 10)];
        s[0].room[0] = 0;
        assert_eq!(run(100, &mut s).0, 90);
    }

    #[test]
    fn ships_that_can_be_finished_come_before_bigger_industry() {
        // The big planet's ship is out of reach, the small one's is not.
        let mut s = [site(vec![item(500, 0)], 100), site(vec![item(10, 0)], 20)];
        let (left, done) = run(40, &mut s);
        assert_eq!(left, 0);
        assert_eq!(done.iter().map(|d| d.0).collect::<Vec<_>>(), [1]);
        assert_eq!(s[0].queue[0].progress, 30);
    }

    #[test]
    fn the_biggest_industry_comes_first_when_none_can_be_finished() {
        let mut s = [site(vec![item(500, 0)], 20), site(vec![item(500, 0)], 90)];
        assert_eq!(run(40, &mut s).0, 0);
        assert_eq!(s.map(|s| s.queue[0].progress), [0, 40]);
    }

    #[test]
    fn building_past_what_the_planet_absorbs_pays_for_the_clean_up() {
        // Thirty points: the first ten absorbed, the rest at twice the
        // price.
        let mut s = [site(vec![item(30, 0)], 100)];
        s[0].absorb = Fixed::from_int(10);
        s[0].factor = Fixed::from_int(2);
        assert_eq!(run(100, &mut s).0, 100 - 10 - 40);
        assert_eq!(s[0].absorb, Fixed::ZERO);
    }

    #[test]
    fn nothing_to_build_leaves_the_money() {
        assert_eq!(run(100, &mut []).0, 100);
        assert_eq!(run(0, &mut [site(vec![item(5, 0)], 10)]).0, 0);
    }
}
