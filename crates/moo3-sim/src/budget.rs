//! The budget tab's unrest item (`0x679ae0`, from the empire's update
//! after the orders, slot 78): money that buys the planets' unrest down,
//! the worst first.
//!
//! The original adds each reduction to the planet's own modifier list as
//! `MdUnrest-`, which is cleared at the start of aging before any region
//! reads it. But it also keeps them on the empire (`+0x8dc`: planet and
//! amount), and empire slot 47 puts them on the planets again as the turn
//! ages, so each counts once, in the same turn. [`unrest`] works out the
//! reductions; the economy step takes them off (`homeworld::produce`).

use moo3_core::Fixed;

/// A planet the unrest money can reach: its unrest (the highest of its
/// regions', planet slot 179) and gross product (planet slot 37).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Planet {
    pub unrest: Fixed,
    pub gross_product: i64,
}

/// What the unrest item cost and bought.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bought {
    /// Money that reached planets.
    pub spent: i64,
    /// Money lost on the way (`MoneyTransferInefficiency`).
    pub lost: i64,
    /// How far each planet's unrest was bought down, by the planets'
    /// order (0 for one that got nothing).
    pub reductions: Vec<Fixed>,
}

impl Bought {
    /// What comes off the treasury.
    pub fn cost(&self) -> i64 {
        self.spent + self.lost
    }
}

/// Unrest at which a planet is among the worst (`0x6f49e0`, at least).
const HIGH: i64 = 50;
const MEDIUM: i64 = 20;

/// What buying out every planet's unrest costs (`0x679950`), for
/// planets at 50 or more, at 20 or more, and the rest: each costs
/// `unrest x gross / 100`, rounded up, as [`unrest`] prices it.
pub fn unrest_costs(planets: &[Planet]) -> [i64; 3] {
    let mut out = [0; 3];
    for p in planets {
        let u = p.unrest.min(Fixed::from_int(100));
        if u <= Fixed::ZERO {
            continue;
        }
        let cost =
            crate::projects::ceil((u * Fixed::from_int(p.gross_product.max(1))).div_int(100));
        let g = if u >= Fixed::from_int(HIGH) {
            0
        } else if u >= Fixed::from_int(MEDIUM) {
            1
        } else {
            2
        };
        out[g] += cost;
    }
    out
}

/// Spend `amount` on the planets' unrest (`0x679ae0`). First `loss`
/// (rounded up) is taken off. A planet's unrest, at most 100, costs
/// `unrest x gross / 100` (rounded up, gross at least 1). Planets at 50
/// or more are served first, then those at 20 or more, then the rest:
/// a group that fits is paid in full; otherwise the money is shared by
/// cost (unsigned 32-bit), and what that leaves goes to the planet the
/// share loop last found costliest, up to what it still needs. A group
/// of one that does not fit gets all of the money left, but it is not
/// counted as spent (a quirk). A planet's reduction is what it got times
/// 100 over its gross product, at most 100. When less than the money
/// after the loss is spent, the loss is kept only if anything was.
pub fn unrest(amount: i64, loss: Fixed, planets: &[Planet]) -> Bought {
    let mut out = Bought {
        reductions: vec![Fixed::ZERO; planets.len()],
        ..Bought::default()
    };
    if amount == 0 {
        return out;
    }
    let mut lost = crate::projects::ceil(Fixed::from_int(amount) * loss);
    let money = amount - lost;
    let hundred = Fixed::from_int(100);
    // Each group: (planet index, cost, gross).
    let mut groups: [Vec<(usize, i64, i64)>; 3] = Default::default();
    for (i, p) in planets.iter().enumerate() {
        let u = if p.unrest < hundred {
            p.unrest
        } else {
            hundred
        };
        if u <= Fixed::ZERO {
            continue;
        }
        let gross = p.gross_product.max(1);
        let cost = crate::projects::ceil((u * Fixed::from_int(gross)).div_int(100));
        let g = if u >= Fixed::from_int(HIGH) {
            0
        } else if u >= Fixed::from_int(MEDIUM) {
            1
        } else {
            2
        };
        groups[g].push((i, cost, gross));
    }
    let mut left = money;
    let mut spent = 0;
    for (g, group) in groups.iter_mut().enumerate() {
        // The first group runs even with nothing left.
        if group.is_empty() || (g > 0 && left == 0) {
            continue;
        }
        let total: i64 = group.iter().map(|p| p.1).sum();
        let fits = total <= left;
        let cap = left.min(total);
        let mut paid = if fits { total } else { 0 };
        let mut best = 0;
        let mut best_cost = 0;
        let n = group.len();
        for (k, entry) in group.iter_mut().enumerate() {
            let (i, cost, gross) = *entry;
            let got = if fits {
                cost
            } else if n == 1 {
                cap
            } else {
                let share = i64::from((cap as u32).wrapping_mul(cost as u32) / total as u32);
                paid += share;
                if best_cost < cost {
                    best = k;
                    entry.1 -= share;
                    best_cost = cost;
                }
                share
            };
            out.reductions[i] = reduction(got, gross);
        }
        if !fits && n > 1 && paid < cap {
            let (i, still, gross) = group[best];
            let extra = (cap - paid).min(still);
            paid += extra;
            // A second entry for the same planet.
            out.reductions[i] += reduction(extra, gross);
        }
        spent += paid;
        left -= paid;
    }
    if spent != money && money != 0 {
        // Times the spent share of the money, rounded up: 1 or 0.
        let part = Fixed::from_int(spent).div_int(money);
        lost *= crate::projects::ceil(part);
    }
    out.spent = spent;
    out.lost = lost;
    out
}

/// How many planets share the grants a turn (`0x67cb00`'s list).
const GRANTED: usize = 10;

/// What of the grants to planets (item 0, `0x65d830`) is lost on the
/// way, for an empire of `planets` planets: each of up to ten in turn
/// gets an equal share of `amount` and `loss` on top, at least 1, while
/// any is left, and `loss` of that, rounded up, never arrives.
pub fn grants_lost(amount: i64, loss: Fixed, planets: usize) -> i64 {
    let n = planets.min(GRANTED);
    let mut left = amount.max(0);
    let mut lost = 0;
    for _ in 0..n {
        if left == 0 {
            break;
        }
        let share = Fixed::from_int(amount).div_int(n as i64) * (Fixed::ONE + loss);
        let v = share.trunc().max(1).min(left);
        lost += crate::projects::ceil(Fixed::from_int(v) * loss);
        left -= v;
    }
    lost
}

/// `got x 100 / gross`, at most 100.
fn reduction(got: i64, gross: i64) -> Fixed {
    let r = (Fixed::from_int(got) * Fixed::from_int(100)).div_int(gross);
    let hundred = Fixed::from_int(100);
    if r < hundred {
        r
    } else {
        hundred
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planet(unrest: i64, gross: i64) -> Planet {
        Planet {
            unrest: Fixed::from_int(unrest),
            gross_product: gross,
        }
    }

    fn five_percent() -> Fixed {
        Fixed::from_int(5).div_int(100)
    }

    #[test]
    fn enough_money_pays_every_planet_in_full() {
        // Costs 30 x 200 / 100 = 60 and 10 x 50 / 100 = 5.
        let b = unrest(100, five_percent(), &[planet(30, 200), planet(10, 50)]);
        assert_eq!((b.spent, b.lost, b.cost()), (65, 5, 70));
        assert_eq!(b.reductions, vec![Fixed::from_int(30), Fixed::from_int(10)]);
    }

    #[test]
    fn the_worst_planets_come_first_and_share_by_cost() {
        // 50 after the loss of 3 (rounded up); the two high planets cost
        // 60 and 30, so they share it 33 and 16, and the costlier gets the
        // one left over. The low planet gets nothing.
        let planets = [planet(60, 100), planet(5, 100), planet(50, 60)];
        let b = unrest(53, five_percent(), &planets);
        assert_eq!((b.spent, b.lost), (50, 3));
        assert_eq!(b.reductions[1], Fixed::ZERO);
        assert_eq!(b.reductions[0], Fixed::from_int(34));
    }

    #[test]
    fn a_lone_planet_that_does_not_fit_is_not_counted() {
        // The planet gets the 9 left after the loss, but nothing counts
        // as spent, so only the loss comes off.
        let b = unrest(10, five_percent(), &[planet(80, 100)]);
        assert_eq!((b.spent, b.lost), (0, 0));
        assert_eq!(b.reductions[0], Fixed::from_int(9));
        // Nothing to buy: the loss is kept only if anything was spent.
        assert_eq!(unrest(10, five_percent(), &[]).cost(), 0);
        assert_eq!(unrest(0, five_percent(), &[planet(80, 1)]).cost(), 0);
    }

    #[test]
    fn grants_lose_a_little_on_the_way() {
        let loss = Fixed::from_ratio(1, 20).unwrap();
        // One planet gets it all: a twentieth, rounded up.
        assert_eq!(grants_lost(330, loss, 1), 17);
        // Two: 105 and the 95 left, each rounded up on its own.
        assert_eq!(grants_lost(200, loss, 2), 6 + 5);
        // Nothing to give, or nobody to give it to.
        assert_eq!(grants_lost(0, loss, 3), 0);
        assert_eq!(grants_lost(-5, loss, 3), 0);
        assert_eq!(grants_lost(200, loss, 0), 0);
        // At most ten planets get any: 1 AU each, then nothing is left.
        assert_eq!(grants_lost(5, loss, 40), 5);
    }
}
