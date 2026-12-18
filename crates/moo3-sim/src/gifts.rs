//! Planet gifts: a rich planet sends money it does not need up to its
//! empire (planet slot 26, `0x6993b0`, run over the empire's planets by
//! empire slot 26, `0x6b4c10`, at the end of the empire's turn, slot 77).
//! The planet works the gift out then (colony `+0xb0`) and sends it when
//! it spends, in the update after the orders (slot 45 takes slot 184 off
//! its balance and budget); what survives the way (slot 185) reaches the
//! treasury at the end of the next turn's slot 77 (empire `+0x32c`). The
//! empire's ledger shows the next gifts as "Gifts from planets"
//! (`+0x330`). Order 101 stops or starts a planet's gift (colony `+0xac`).
//! See `docs/reverse-engineering/economy-turn.md`, "Planet gifts".

use moo3_core::Fixed;

use crate::economy::AreaKind;
use crate::system::Planet;

/// The balance a planet keeps whatever it sends.
const KEEP: i64 = 1000;

/// At most this much terraforming counts among what the planet needs.
const TERRAFORM_CAP: i64 = 300;

/// What a planet's gift reads besides the planet itself.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// `PlanetAIValues` `Gift2Emp` (`0x6427c0`), rounded: how many turns
    /// of income the planet keeps.
    pub factor: i64,
    /// `OverDriveRsch` and the planet's research price level (slot 368).
    pub research_prices: &'a [Vec<Fixed>],
    pub research_level: usize,
    /// `OverDriveProd` and its build price level.
    pub build_prices: &'a [Vec<Fixed>],
    pub build_level: usize,
    /// What finishing its terraforming costs (slot 122, `0x695070`).
    pub terraform: Fixed,
}

/// Whether some region has room for a new area (slot 270 with
/// `(0, 1, 1)`, region slot 31, `0x6bc6e0`): two general slots, less the
/// places zoned for it and not yet built, less each slot holding an area
/// not marked to be pulled down.
pub fn room(planet: &Planet) -> bool {
    planet.body.regions.iter().enumerate().any(|(i, r)| {
        let used = (0..2)
            .filter(|&s| r.areas.0[s].is_some() && r.marked[s].is_none())
            .count();
        2 > crate::zoning::planned_in(&planet.zones, i) + used
    })
}

/// Whether some region has an industry area (slot 292 with `(3, 1)`,
/// `0x6a41d0`: region slot 36 counts areas of the kind, marked or not).
fn has_industry(planet: &Planet) -> bool {
    planet
        .body
        .regions
        .iter()
        .any(|r| r.areas.0.contains(&Some(AreaKind::Industry)))
}

/// The gift a planet will send (planet slot 26, `0x6993b0`). Nothing
/// unless no grant reached it last turn (`+0x3c` below 1) and its
/// balance is over 1000, and not when it has no industry area but room
/// for one (it saves for it). Otherwise it is the balance above `factor`
/// turns of its income, held to the balance above what it needs, and
/// leaving at least 1000. What it needs: its fixed costs (slot 187),
/// buying twice its research capacity (slot 366) and twice its industry
/// (slot 364) with that spending's clean-up (slot 130), and finishing its
/// terraforming, rounded, at most 300. The sums run in 32 bits as the
/// original's unsigned ones do.
pub fn plan(planet: &Planet, f: &Facts<'_>) -> i64 {
    let b = &planet.budget;
    if b.granted >= 1 || b.balance <= KEEP {
        return 0;
    }
    if !has_industry(planet) && room(planet) {
        return 0;
    }
    let balance = b.balance as i32;
    let kept = (b.income as i32).wrapping_mul(f.factor as i32);
    if kept >= balance {
        return 0;
    }
    let mut gift = balance.wrapping_sub(kept) as u32;
    let research = planet.economy.research.trunc();
    let industry = planet.economy.industry.trunc();
    let research_money =
        crate::spending::money_for(f.research_prices, f.research_level, research, research * 2);
    let build_money =
        crate::spending::money_for(f.build_prices, f.build_level, industry, industry * 2);
    let clean = b.pollution.extra(build_money);
    let terraform = f.terraform.round();
    let terraform = if terraform <= TERRAFORM_CAP {
        terraform
    } else {
        TERRAFORM_CAP
    };
    let need = [
        b.fixed_costs(),
        research_money,
        build_money,
        clean,
        terraform,
    ]
    .iter()
    .fold(0u32, |sum, &v| sum.wrapping_add(v as u32));
    let have = balance as u32;
    let spare = have.saturating_sub(need);
    gift = gift.min(spare);
    if have.wrapping_sub(gift) < KEEP as u32 {
        gift = have.wrapping_sub(KEEP as u32);
    }
    i64::from(gift as i32)
}

/// What reaches the empire of `sent` (slot 185, `0x6995d0`): less its
/// `loss` share (`MoneyTransferInefficiency` row 0, `0x686ba0(0)`),
/// rounded up, and at least 0.
pub fn received(sent: i64, loss: Fixed) -> i64 {
    if sent == 0 {
        return 0;
    }
    let lost = crate::projects::ceil(Fixed::from_int(sent) * loss);
    (sent - lost).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::Areas;

    fn planet(balance: i64, income: i64) -> Planet {
        let mut p = crate::zoning::tests::planet(2);
        p.budget.balance = balance;
        p.budget.income = income;
        p
    }

    fn facts() -> Facts<'static> {
        Facts {
            factor: 10,
            research_prices: &[],
            research_level: 0,
            build_prices: &[],
            build_level: 0,
            terraform: Fixed::ZERO,
        }
    }

    fn full(p: &mut Planet) {
        for r in &mut p.body.regions {
            r.areas = Areas([Some(AreaKind::Farm), Some(AreaKind::Industry), None]);
        }
    }

    #[test]
    fn a_rich_planet_sends_what_it_does_not_need() {
        let mut p = planet(5000, 100);
        full(&mut p);
        // 5000 less ten turns of income, 1000.
        assert_eq!(plan(&p, &facts()), 4000);
        // Fixed costs come off the balance first.
        p.budget.upkeep[0] = 1500;
        assert_eq!(plan(&p, &facts()), 3500);
        // It always keeps 1000.
        p.budget.upkeep[0] = 0;
        p.budget.income = 0;
        assert_eq!(plan(&p, &facts()), 4000);
        // A grant last turn, or too little money: nothing.
        p.budget.granted = 1;
        assert_eq!(plan(&p, &facts()), 0);
        p.budget.granted = 0;
        p.budget.balance = 1000;
        assert_eq!(plan(&p, &facts()), 0);
    }

    #[test]
    fn a_planet_with_room_and_no_industry_saves() {
        let mut p = planet(5000, 100);
        assert!(room(&p));
        assert_eq!(plan(&p, &facts()), 0);
        // An industry area anywhere lets it send.
        p.body.regions[0].areas = Areas([Some(AreaKind::Industry), None, None]);
        assert_eq!(plan(&p, &facts()), 4000);
        // Full regions: no room. An area marked to go counts as room.
        full(&mut p);
        p.body.regions[0].areas.0[1] = Some(AreaKind::Farm);
        p.body.regions[1].areas.0[1] = Some(AreaKind::Farm);
        p.body.regions[1].areas.0[0] = Some(AreaKind::Farm);
        p.body.regions[0].areas.0[0] = Some(AreaKind::Farm);
        assert!(!room(&p));
        assert_eq!(plan(&p, &facts()), 4000);
        p.body.regions[1].marked[0] = Some(0);
        assert!(room(&p));
        assert_eq!(plan(&p, &facts()), 0);
    }

    #[test]
    fn part_of_a_gift_is_lost_on_the_way() {
        let loss = Fixed::parse_decimal("0.1").unwrap_or(Fixed::ZERO);
        assert_eq!(received(1005, loss), 904);
        assert_eq!(received(0, loss), 0);
    }
}
