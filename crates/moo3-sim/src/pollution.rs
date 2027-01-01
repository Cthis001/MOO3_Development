//! A planet's pollution and what cleaning it up costs (planet slots 126
//! to 132, `0x6a0540` to `0x6a0c80`). See
//! `docs/reverse-engineering/economy-turn.md`, "Pollution (pass 173)".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x66a920: Area slot 31: PollutionMess row for the planet's pollution.

use moo3_core::{Fixed, StableHash, StateHasher};

use crate::economy::{BaseValues, Ledger};
use crate::modifiers::{Modifiers, Tag};
use crate::projects::ceil;

const POLLUTION: Tag = Tag::new("Pollutio");
const CLEANING: Tag = Tag::new("PolluCln");
const MAINTENANCE: Tag = Tag::new("mMaintAU");
/// What a senate's law does to the price of cleaning, in version 1.3. No
/// table of the original has the tag ([`crate::senate::Senate::law_effects`]).
pub const CLEANING_PRICE: Tag = Tag::new("mCleanAU");

/// What a planet knows about its pollution, worked out with its upkeep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pollution {
    /// What was not paid for last turn (colony `+0xc8`), still there.
    pub unpaid: i64,
    /// That for each region (colony `+0xc4`), which slows its areas
    /// ([`Pollution::factor`]).
    pub mess: i64,
    /// What people and mining made last turn (colony `+0x190` and
    /// `+0x198`) less what the planet absorbs (`+0x1a8`).
    pub base: Fixed,
    /// What each AU spent on building makes (`0x69fef0`).
    pub per_unit: Fixed,
    /// `1 + PolluCln`: what a unit of money cleans.
    pub cleaning: Fixed,
    /// The planet's `mMaintAU` multipliers, with the Heavy Foot of
    /// Government.
    pub price: Fixed,
}

impl Default for Pollution {
    fn default() -> Self {
        Self {
            unpaid: 0,
            mess: 0,
            base: Fixed::ZERO,
            per_unit: Fixed::ONE,
            cleaning: Fixed::ONE,
            price: Fixed::ONE,
        }
    }
}

impl StableHash for Pollution {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.i64(self.unpaid);
        h.i64(self.mess);
        for v in [self.base, self.per_unit, self.cleaning, self.price] {
            h.value(&v);
        }
    }
}

fn or_one(v: Fixed) -> Fixed {
    if v == Fixed::ZERO {
        Fixed::ONE
    } else {
        v
    }
}

impl Pollution {
    /// Take the planet's figures and modifiers as they now stand.
    pub fn refresh(&mut self, ledger: &Ledger, base: &BaseValues, mods: &Modifiers) {
        self.base =
            ledger.pollution_from_people + ledger.pollution_from_mining - ledger.pollution_absorbed;
        self.per_unit = or_one(base.pollution_per_cement * mods.mul(POLLUTION));
        self.cleaning = Fixed::ONE + mods.add(CLEANING);
        self.price = mods.mul(MAINTENANCE) * mods.mul(CLEANING_PRICE);
    }

    /// The pollution the planet starts with, below 0 when it can absorb
    /// more.
    fn start(&self) -> Fixed {
        self.base + Fixed::from_int(self.unpaid)
    }

    /// The pollution left to clean after `spending` AU of building
    /// (`0x6a03f0`), at least 0.
    pub fn level(&self, spending: i64) -> Fixed {
        (self.start() + self.per_unit * Fixed::from_int(spending)).max(Fixed::ZERO)
    }

    /// What cleaning `level` up costs (slot 127, `0x6a0570`), rounded up.
    fn price_of(&self, level: Fixed) -> i64 {
        let units = level.checked_div(self.cleaning).unwrap_or(Fixed::ZERO);
        if units <= Fixed::ZERO {
            return 0;
        }
        ceil(units * self.price).max(0)
    }

    /// What the planet pays to clean up after `spending` AU of building;
    /// with 0 it is one of its fixed costs (slot 132, `0x6a0c80`).
    pub fn cost(&self, spending: i64) -> i64 {
        self.price_of(self.level(spending))
    }

    /// The part of that the spending itself brings (slot 130, `0x6a09a0`).
    pub fn extra(&self, spending: i64) -> i64 {
        let made = self.per_unit * Fixed::from_int(spending);
        let start = self.start().min(Fixed::ZERO);
        self.price_of((start + made).max(Fixed::ZERO))
    }

    /// What an AU of building costs with its clean-up (`0x6a0010`), at
    /// least once the planet absorbs no more.
    pub fn factor(&self) -> Fixed {
        let one = Fixed::ONE;
        let clean = or_one(one.checked_div(or_one(self.cleaning)).unwrap_or(one));
        let f = one + self.per_unit * (clean * or_one(self.price));
        if f == Fixed::ZERO {
            Fixed::from_int(2)
        } else {
            f
        }
    }

    /// How much of `money` the planet can spend with the clean-up of its
    /// pollution, and of what the spending makes, paid out of it (slot 244,
    /// `0x69f350`).
    pub fn spendable(&self, money: i64) -> i64 {
        let one = Fixed::ONE;
        if self.cleaning <= Fixed::ZERO {
            return 0;
        }
        let clean = one.checked_div(self.cleaning).unwrap_or(Fixed::ZERO);
        let price = clean * self.price;
        let share = one + self.per_unit * price;
        if clean <= Fixed::ZERO || self.per_unit <= Fixed::ZERO || share <= Fixed::ZERO {
            return money;
        }
        let m = Fixed::from_int(money);
        let start = self.start();
        // What it absorbs lets the first AU go free.
        let (free, owed) = if start >= Fixed::ZERO {
            (Fixed::ZERO, start * price)
        } else {
            (self.free(), Fixed::ZERO)
        };
        let rest = (m - owed - free).checked_div(share).unwrap_or(m);
        money.min((rest + free).trunc())
    }

    /// The AU of building the planet still absorbs (`0x6a02c0`).
    pub fn free(&self) -> Fixed {
        let start = self.start();
        if start >= Fixed::ZERO {
            return Fixed::ZERO;
        }
        (Fixed::ZERO - start)
            .checked_div(self.per_unit)
            .unwrap_or(Fixed::ZERO)
    }

    /// The clean-up a planet leaves the empire's military grants after
    /// `spending` AU of its own building (`0x6a03f0`, the last argument).
    /// The original means what it can still absorb, but gives all it
    /// absorbs (`absorbed`), as long as there is nothing to clean.
    pub fn allowance(&self, spending: i64, absorbed: Fixed) -> Fixed {
        if self.level(spending) > Fixed::ZERO {
            Fixed::ZERO
        } else {
            absorbed
        }
    }

    /// What a region's areas make with the mess about (region slot 47,
    /// `0x6be9c0`).
    pub fn output_factor(&self) -> Fixed {
        Fixed::ONE - Fixed::from_int(self.mess).div_int(250)
    }

    /// Pay for `spending` AU of building's clean-up from `money`, on a
    /// planet with `regions` regions (slot 45), and return what was paid.
    /// What the money does not cover stays.
    pub fn clean(&mut self, spending: i64, money: i64, regions: usize) -> i64 {
        let cost = self.cost(spending);
        if money >= cost || cost <= 0 {
            self.unpaid = 0;
            self.mess = 0;
            return cost.max(0);
        }
        let mut left = self.level(spending);
        let paid = money.max(0);
        if paid > 0 {
            left = left * (Fixed::ONE - Fixed::from_int(paid).div_int(cost));
        }
        self.unpaid = ceil(left);
        self.mess = self.unpaid / (regions.max(1) as i64);
        paid
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn sample() -> Pollution {
        Pollution {
            base: Fixed::from_int(-40),
            per_unit: Fixed::from_int(2),
            cleaning: Fixed::from_int(2),
            ..Pollution::default()
        }
    }

    #[test]
    fn a_planet_absorbs_some_and_cleans_the_rest() {
        let p = sample();
        // 20 AU make the 40 it absorbs.
        assert_eq!(p.free(), Fixed::from_int(20));
        assert_eq!(p.cost(20), 0);
        // 10 more make 20, cleaned 2 for an AU.
        assert_eq!(p.level(30), Fixed::from_int(20));
        assert_eq!((p.cost(30), p.extra(30), p.cost(0)), (10, 10, 0));
        assert_eq!(p.factor(), Fixed::from_int(2));
        // Rounded up, at the planet's upkeep price.
        let dear = Pollution {
            price: Fixed::from_ratio(21, 20).unwrap(),
            ..p
        };
        assert_eq!(dear.cost(30), 11);
        // Pollution it already has is not the building's.
        let dirty = Pollution { unpaid: 60, ..p };
        assert_eq!(dirty.free(), Fixed::ZERO);
        assert_eq!(
            (dirty.cost(0), dirty.cost(30), dirty.extra(30)),
            (10, 40, 30)
        );
    }

    #[test]
    fn what_can_be_spent_leaves_room_for_the_cleaning() {
        // It absorbs what 20 AU make; each AU after that costs 2.
        let p = sample();
        assert_eq!(p.spendable(100), 60);
        assert_eq!(p.spendable(10), 10);
        // Its own 20 left over cost 10 first.
        let dirty = Pollution { unpaid: 60, ..p };
        assert_eq!(dirty.spendable(100), 45);
        assert_eq!(dirty.spendable(11), 0);
        // Nothing is cleaned at all, or spending makes nothing.
        let never = Pollution {
            cleaning: Fixed::ZERO,
            ..p
        };
        assert_eq!(never.spendable(100), 0);
        let clean = Pollution {
            per_unit: Fixed::ZERO,
            ..dirty
        };
        assert_eq!(clean.spendable(100), 100);
    }

    #[test]
    fn what_is_not_paid_for_stays() {
        // 10 AU clean up after 30 of building.
        let mut p = sample();
        assert_eq!(p.clean(30, 100, 4), 10);
        assert_eq!((p.unpaid, p.mess), (0, 0));
        // Half the money leaves half of the 20, over 4 regions.
        assert_eq!(p.clean(30, 5, 4), 5);
        assert_eq!((p.unpaid, p.mess), (10, 2));
        assert_eq!(
            p.output_factor(),
            Fixed::ONE - Fixed::from_int(2).div_int(250)
        );
        // With no money all of it stays, and adds to the next turn's.
        assert_eq!(p.clean(30, -3, 4), 0);
        assert_eq!(p.unpaid, 30);
        // Paying clears it.
        assert_eq!(p.clean(0, 100, 4), 0);
        assert_eq!((p.unpaid, p.output_factor()), (0, Fixed::ONE));
    }
}
