//! The messages a player is offered to send another empire (`0x5b6070`
//! with its last argument 0, which the foreign office's new-exchange
//! panel, `0x432480`, lists as a tree). Computer empires go through the
//! same function with dice, interest and the sheet's relation and casus
//! belli bounds (`0x5b7850`), which let everything through for a player;
//! those are in [`crate::foreign_ai`].
//!
//! Nothing here changes a game or draws a random number: it only says
//! what the screen lists. What an order may send is
//! [`crate::diplomacy::can_send`]'s, which is wider (computer empires send
//! `Attaboy`, `Warning` and `Pay Tribute`; a player is offered none).

use moo3_core::{EmpireId, Fixed};

use crate::diplomacy::{self as d, Relation, Stance};
use crate::senate::punish;
use crate::state::GameState;

/// A header of the tree: list `PROTC`'s entries from 1 (its 0, `Establish
/// Embassy`, never holds anything).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Pronouncements,
    PeaceOffers,
    Treaties,
    TradeAgreements,
    Exchanges,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Pronouncements,
        Category::PeaceOffers,
        Category::Treaties,
        Category::TradeAgreements,
        Category::Exchanges,
    ];

    /// Its place in the string list `PROTC`.
    pub fn index(self) -> usize {
        self as usize + 1
    }
}

/// A row of the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// `ForeignRelations` row.
    pub kind: u8,
    /// The enemy an ally is asked to fight.
    pub against: Option<EmpireId>,
    /// The message's cause (`+0x4c`), which only a declaration of war
    /// uses: the other empire demanded something or threatened.
    pub justified: bool,
}

/// What `me` can send `them` now, by category, those with nothing in them
/// left out. Empty without a record of the two.
pub fn offers(state: &GameState, me: EmpireId, them: EmpireId) -> Vec<(Category, Vec<Offer>)> {
    let Some(r) = state.diplomacy.relation(me, them) else {
        return Vec::new();
    };
    let member = state.senate.sits(me);
    let punished = |p: u8| member && state.senate.is_punished(them, p);
    let enemies = crate::foreign_ai::obligations(&state.diplomacy, me, them);
    // An agreement in force is offered again, as an improvement, only
    // when its new size is above `ImprovementReq` times its size.
    let better = |kind: u8, size: u32| {
        let new = state.trade_offer(kind, me, them).map_or(0, |t| t.0);
        let terms = state.races.as_ref().zip(d::trade_column(kind));
        let req = terms.map_or(0.0, |(r, c)| r.diplomacy.trade[c].improvement_req);
        let bar = Fixed::from_int(i64::from(size)) * crate::modifiers::fixed_from_f64(req);
        i64::from(new) > bar.trunc()
    };
    listed(r, me, &punished, &better, &enemies)
}

/// [`offers`] from what it reads: the pair's record, whether the senate
/// punishes the other empire (and `me` sits in it), whether an agreement
/// of a kind and size could be improved, and the wars an ally could join.
fn listed(
    r: &Relation,
    me: EmpireId,
    punished: &dyn Fn(u8) -> bool,
    better: &dyn Fn(u8, u32) -> bool,
    enemies: &[EmpireId],
) -> Vec<(Category, Vec<Offer>)> {
    let (Some(mine), Some(theirs)) = (r.side(me), r.other(me).and_then(|o| r.side(o))) else {
        return Vec::new();
    };
    let contact = r.contact != 0;
    // Trade and the first treaty want a contact level of exactly 1.
    let open = r.contact == 1 && r.stance < Stance::War;
    let calm = contact && r.stance < Stance::War;
    let free = r.stance > Stance::Treaty;
    let has = |flag: u32| mine.flags & flag != 0;
    let (sanctions, embargo) = (has(d::SANCTIONS), has(d::EMBARGO));
    let treaty = r.treaty.as_ref().map(|t| t.kind);
    let held = |k: u8| r.trade.iter().find(|t| t.kind == k);
    let cause = theirs.flags & d::DEMANDED != 0;

    // In the order `0x5b6070` makes them.
    let pronouncements = [
        (d::THREAT, calm),
        (
            d::IMPOSE_SANCTIONS,
            contact && !sanctions && !embargo && (free || punished(punish::SANCTIONS)),
        ),
        (
            d::SANCTIONS_TO_EMBARGO,
            contact && sanctions && !embargo && (free || punished(punish::EMBARGO)),
        ),
        (
            d::IMPOSE_EMBARGO,
            contact && !embargo && (free || punished(punish::EMBARGO)),
        ),
        (d::END_SANCTIONS, contact && free && sanctions && !embargo),
        (d::EASE_EMBARGO, contact && free && embargo),
        (d::END_EMBARGO, contact && free && embargo),
        (d::END_TRIBUTE, has(d::PAYS_TRIBUTE)),
        (d::END_THEIR_TRIBUTE, has(d::GETS_TRIBUTE)),
        (d::END_TRADE_AGREEMENTS, !r.trade.is_empty()),
        (d::END_TREATIES, treaty.is_some()),
        (
            d::DECLARE_WAR,
            cause || matches!(r.stance, Stance::Treaty | Stance::Neutral),
        ),
    ];
    let peace = (d::CEASE_FIRE..=d::UNCONDITIONAL_SURRENDER).map(|k| (k, r.stance == Stance::War));
    let treaties = [
        (d::NON_AGGRESSION_PACT, open && treaty.is_none()),
        (
            d::DEFENSIVE_ALLIANCE,
            treaty == Some(d::NON_AGGRESSION_PACT),
        ),
        (
            d::FULL_ALLIANCE,
            matches!(treaty, Some(d::NON_AGGRESSION_PACT | d::DEFENSIVE_ALLIANCE)),
        ),
    ];
    // One in force becomes its improvement, the next kind.
    let sized = |k: u8| match held(k) {
        None => (k, open),
        Some(t) => (k + 1, open && better(k, t.size)),
    };
    let trade = [
        sized(d::ECONOMIC_TRADE),
        (
            d::INTELLIGENCE_TRADE,
            r.contact == 1 && treaty.is_some() && held(d::INTELLIGENCE_TRADE).is_none(),
        ),
        sized(d::RESEARCH_TRADE),
        (
            d::OPEN_BORDER_TRADE,
            open && held(d::ECONOMIC_TRADE).is_some() && held(d::OPEN_BORDER_TRADE).is_none(),
        ),
    ];
    let exchanges = [
        (d::GIFT, contact),
        (d::DEMAND, contact),
        (d::EXCHANGE, calm),
    ];

    fn rows(list: impl IntoIterator<Item = (u8, bool)>, cause: bool) -> Vec<Offer> {
        list.into_iter()
            .filter(|&(_, ok)| ok)
            .map(|(kind, _)| Offer {
                kind,
                against: None,
                justified: match kind {
                    d::DECLARE_WAR => cause,
                    d::END_TRADE_AGREEMENTS | d::END_TREATIES => false,
                    _ => true,
                },
            })
            .collect()
    }
    let mut treaties = rows(treaties, cause);
    treaties.extend(enemies.iter().map(|&e| Offer {
        kind: d::FULFILL_OBLIGATION,
        against: Some(e),
        justified: true,
    }));
    [
        (Category::Pronouncements, rows(pronouncements, cause)),
        (Category::PeaceOffers, rows(peace, cause)),
        (Category::Treaties, treaties),
        (Category::TradeAgreements, rows(trade, cause)),
        (Category::Exchanges, rows(exchanges, cause)),
    ]
    .into_iter()
    .filter(|(_, l)| !l.is_empty())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diplomacy::{Message, Side};

    const ME: EmpireId = EmpireId(1);
    const THEM: EmpireId = EmpireId(2);

    fn pair() -> Relation {
        Relation {
            empires: (ME, THEM),
            stance: Stance::Neutral,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: [Side::default(), Side::default()],
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        }
    }

    fn message(kind: u8) -> Message {
        Message::new(kind, ME, THEM, 3, false)
    }

    fn kinds(r: &Relation) -> Vec<u8> {
        with(r, &|_| false, &|_, _| false, &[])
    }

    fn with(
        r: &Relation,
        punished: &dyn Fn(u8) -> bool,
        better: &dyn Fn(u8, u32) -> bool,
        enemies: &[EmpireId],
    ) -> Vec<u8> {
        let all = listed(r, ME, punished, better, enemies);
        assert!(all.iter().all(|(_, l)| !l.is_empty()));
        assert!(all.windows(2).all(|w| w[0].0 < w[1].0), "in order");
        all.iter()
            .flat_map(|(_, l)| l.iter().map(|o| o.kind))
            .collect()
    }

    #[test]
    fn a_new_neighbour_is_offered_what_the_original_shows_on_turn_two() {
        let all = listed(&pair(), ME, &|_| false, &|_, _| false, &[]);
        let all: Vec<(Category, Vec<u8>)> = all
            .into_iter()
            .map(|(c, l)| (c, l.iter().map(|o| o.kind).collect()))
            .collect();
        assert_eq!(
            all,
            [
                (Category::Pronouncements, vec![3, 6, 8, 14]),
                (Category::Treaties, vec![21]),
                (Category::TradeAgreements, vec![25, 29]),
                (Category::Exchanges, vec![31, 32, 33]),
            ]
        );
    }

    #[test]
    fn at_war_only_peace_and_goods_are_offered() {
        let mut r = pair();
        r.stance = Stance::War;
        assert_eq!(kinds(&r), [6, 8, 16, 17, 18, 19, 20, 31, 32]);
    }

    #[test]
    fn an_enforced_peace_forbids_war_unless_goaded() {
        let mut r = pair();
        r.stance = Stance::EnforcedPeace;
        assert_eq!(kinds(&r), [3, 21, 25, 29, 31, 32, 33]);
        // The other empire's threat gives cause, even now.
        r.sides[1].flags = d::DEMANDED;
        let all = listed(&r, ME, &|_| false, &|_, _| false, &[]);
        let war = all[0].1.iter().find(|o| o.kind == d::DECLARE_WAR);
        assert!(war.unwrap().justified);
        // The player's own threat gives none.
        r.sides = [Side::default(), Side::default()];
        r.sides[0].flags = d::DEMANDED;
        assert!(!kinds(&r).contains(&d::DECLARE_WAR));
    }

    #[test]
    fn a_war_without_cause_is_not_justified() {
        let all = listed(&pair(), ME, &|_| false, &|_, _| false, &[]);
        let war = all[0].1.iter().find(|o| o.kind == d::DECLARE_WAR);
        assert!(!war.unwrap().justified);
    }

    #[test]
    fn sanctions_and_embargoes_can_be_raised_and_ended() {
        let mut r = pair();
        r.sides[0].flags = d::SANCTIONS;
        assert_eq!(kinds(&r)[..5], [3, 7, 8, 13, 14]);
        r.sides[0].flags = d::EMBARGO;
        assert_eq!(kinds(&r)[..4], [3, 12, 11, 14]);
        r.sides[0].flags = d::SANCTIONS | d::EMBARGO;
        assert_eq!(kinds(&r)[..4], [3, 12, 11, 14]);
        // The other empire's own do not count.
        r.sides[0].flags = 0;
        r.sides[1].flags = d::SANCTIONS;
        assert_eq!(kinds(&r)[..4], [3, 6, 8, 14]);
    }

    #[test]
    fn the_senate_allows_sanctions_against_a_treaty() {
        let mut r = pair();
        r.stance = Stance::Treaty;
        assert_eq!(kinds(&r)[..2], [3, 14]);
        let k = with(&r, &|p| p == punish::SANCTIONS, &|_, _| false, &[]);
        assert_eq!(k[..3], [3, 6, 14]);
        let k = with(&r, &|p| p == punish::EMBARGO, &|_, _| false, &[]);
        assert_eq!(k[..3], [3, 8, 14]);
    }

    #[test]
    fn tribute_can_be_ended_by_who_pays_and_who_is_paid() {
        let mut r = pair();
        r.sides[0].flags = d::PAYS_TRIBUTE;
        assert!(kinds(&r).contains(&d::END_TRIBUTE));
        assert!(!kinds(&r).contains(&d::END_THEIR_TRIBUTE));
        r.sides[0].flags = d::GETS_TRIBUTE;
        assert!(!kinds(&r).contains(&d::END_TRIBUTE));
        assert!(kinds(&r).contains(&d::END_THEIR_TRIBUTE));
    }

    #[test]
    fn treaties_lead_on_to_alliances() {
        let mut r = pair();
        r.stance = Stance::Treaty;
        let at = |r: &Relation| -> Vec<u8> {
            let k = with(r, &|_| false, &|_, _| false, &[EmpireId(5), EmpireId(6)]);
            k.into_iter().filter(|k| (21..=24).contains(k)).collect()
        };
        r.treaty = Some(message(d::NON_AGGRESSION_PACT));
        assert_eq!(at(&r), [22, 23, 24, 24]);
        assert!(kinds(&r).contains(&d::END_TREATIES));
        assert!(kinds(&r).contains(&d::INTELLIGENCE_TRADE));
        r.treaty = Some(message(d::DEFENSIVE_ALLIANCE));
        assert_eq!(at(&r), [23, 24, 24]);
        r.treaty = Some(message(d::FULL_ALLIANCE));
        assert_eq!(at(&r), [24, 24]);
    }

    #[test]
    fn a_trade_agreement_in_force_is_offered_as_its_improvement() {
        let mut r = pair();
        let mut t = message(d::ECONOMIC_TRADE);
        t.size = 40;
        r.trade = vec![t];
        let trade = |r: &Relation, better: bool| -> Vec<u8> {
            let k = with(r, &|_| false, &|_, _| better, &[]);
            k.into_iter().filter(|&k| d::is_trade(k)).collect()
        };
        assert_eq!(trade(&r, false), [29, 28]);
        assert_eq!(trade(&r, true), [26, 29, 28]);
        assert!(kinds(&r).contains(&d::END_TRADE_AGREEMENTS));
        r.trade.push(message(d::OPEN_BORDER_TRADE));
        r.trade.push(message(d::RESEARCH_TRADE));
        assert_eq!(trade(&r, true), [26, 30]);
    }

    #[test]
    fn out_of_contact_nothing_new_can_be_proposed() {
        let mut r = pair();
        r.contact = 0;
        assert_eq!(kinds(&r), [d::DECLARE_WAR]);
    }
}
