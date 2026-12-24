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
//!
//! And its grants to planets (item 0): [`grants`].

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x677a90: Sets a budget item and sees that it can be paid.
// - 0x677dd0: Sets a budget item and sees that it can be paid.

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

/// How many planets share the grants when none asked for money.
pub const GRANTED: usize = 10;
/// The weight each of them then has.
pub const UNASKED: i64 = 100;

/// A planet that may get a grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Asker {
    /// What its governor asked for ([`UNASKED`] when nobody asked).
    pub weight: i64,
    /// Money it can spend ([`crate::spending::available`]).
    pub available: i64,
    /// Its own tax income and its balance.
    pub income: i64,
    pub balance: i64,
    /// What it must pay (planet slot 187).
    pub fixed: i64,
    /// Its value (`+0x168`, [`crate::planet_value`]).
    pub value: u32,
}

/// What one planet got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    /// Its place in the list given to [`grants`].
    pub to: usize,
    /// What reaches it, and what is lost on the way.
    pub amount: i64,
    pub lost: i64,
}

/// What a planet chosen before another is short of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    /// Money for what it must pay, or for that out of its income alone.
    Short(i64),
    /// Nothing: the planets went by their value.
    None,
}

/// Whether `a` gets a grant before `b` (`0x65d690`): the one shorter of
/// money for its fixed costs, else of income for them while it holds less
/// than its income, else the less valuable; `a` when they are equal. The
/// need that comes with it is the winner's.
fn before(a: &Asker, b: &Asker) -> (bool, Need) {
    let by = |x: i64, y: i64| (x >= y, Need::Short(x.max(y)));
    let (x, y) = (a.fixed - a.available, b.fixed - b.available);
    if x > 0 || y > 0 {
        return by(x, y);
    }
    let (x, y) = (a.fixed - a.income, b.fixed - b.income);
    if (x > 0 && a.balance < a.income) || (y > 0 && b.balance < b.income) {
        return by(x, y);
    }
    (a.value <= b.value, Need::None)
}

/// Share the grants to planets (item 0, `0x65d830`) among `askers`. Each
/// in turn, the neediest first ([`before`]), gets its weight's share of
/// `amount` and `loss` on top, at least 1 and at least what it is short
/// of, while any is left; `loss` of that, rounded up, never arrives. A
/// planet short of money gets what the *last* comparison made found, not
/// always its own need (the original's quirk).
pub fn grants(amount: i64, loss: Fixed, askers: &[Asker]) -> Vec<Grant> {
    let mut out = Vec::new();
    let total: i64 = askers.iter().map(|a| a.weight).sum();
    if amount <= 0 || total <= 0 {
        return out;
    }
    let each = Fixed::from_int(amount).div_int(total);
    let more = Fixed::ONE + loss;
    let mut left = amount;
    let mut waiting: Vec<usize> = (0..askers.len()).collect();
    while left > 0 && !waiting.is_empty() {
        let mut best = 0;
        let mut need = Need::None;
        for i in 1..waiting.len() {
            let (wins, n) = before(&askers[waiting[i]], &askers[waiting[best]]);
            need = n;
            if wins {
                best = i;
            }
        }
        let to = waiting.remove(best);
        let mut v = (each * Fixed::from_int(askers[to].weight) * more).trunc();
        if let Need::Short(n) = need {
            v = v.max(crate::projects::ceil(Fixed::from_int(n) * more));
        }
        let v = v.max(1).min(left);
        let lost = crate::projects::ceil(Fixed::from_int(v) * loss).min(v);
        out.push(Grant {
            to,
            amount: v - lost,
            lost,
        });
        left -= v;
    }
    out
}

/// The planets that share the grants when none asked: the first
/// [`GRANTED`] by [`before`], each with the same weight.
pub fn unasked(planets: &[Asker]) -> Vec<usize> {
    let mut waiting: Vec<usize> = (0..planets.len()).collect();
    let mut out = Vec::new();
    while out.len() < GRANTED && !waiting.is_empty() {
        let mut best = 0;
        for i in 1..waiting.len() {
            if before(&planets[waiting[i]], &planets[waiting[best]]).0 {
                best = i;
            }
        }
        out.push(waiting.remove(best));
    }
    out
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

    fn asker(weight: i64, value: u32) -> Asker {
        Asker {
            weight,
            value,
            available: 500,
            income: 100,
            balance: 400,
            fixed: 0,
        }
    }

    #[test]
    fn grants_go_by_what_was_asked_the_least_valuable_first() {
        let got = |amount, askers: &[Asker]| -> Vec<(usize, i64, i64)> {
            grants(amount, five_percent(), askers)
                .iter()
                .map(|g| (g.to, g.amount, g.lost))
                .collect()
        };
        // One planet gets it all; a twentieth, rounded up, is lost.
        assert_eq!(got(330, &[asker(978, 5)]), [(0, 313, 17)]);
        // Three to one: the poorer planet first, with the loss on top of
        // its share (just under 315 in 16.16); the other gets the rest.
        assert_eq!(
            got(400, &[asker(100, 90), asker(300, 20)]),
            [(1, 298, 16), (0, 81, 5)]
        );
        // Equal ones: the later first.
        assert_eq!(got(200, &[asker(1, 7), asker(1, 7)])[0].0, 1);
        // Nothing to give, or nobody asking.
        assert!(got(0, &[asker(1, 1)]).is_empty());
        assert!(got(-5, &[asker(1, 1)]).is_empty());
        assert!(got(200, &[]).is_empty());
        // At least 1 each, then nothing is left.
        assert_eq!(got(3, &[asker(1, 1); 40]).len(), 3);
    }

    #[test]
    fn a_planet_short_of_money_is_helped_first_and_in_full() {
        let poor = Asker {
            available: -200,
            balance: -300,
            ..asker(1, 900)
        };
        let g = grants(400, five_percent(), &[asker(99, 1), poor]);
        // 200 and a twentieth (just under, in 16.16) on top.
        assert_eq!((g[0].to, g[0].amount + g[0].lost), (1, 210));
        assert_eq!(g[1].to, 0);
    }

    #[test]
    fn ten_planets_share_what_nobody_asked_for() {
        let planets: Vec<Asker> = (0..14).map(|v| asker(UNASKED, 20 - v)).collect();
        let chosen = unasked(&planets);
        assert_eq!(chosen, [13, 12, 11, 10, 9, 8, 7, 6, 5, 4]);
    }
}
