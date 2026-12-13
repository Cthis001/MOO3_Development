//! How a computer empire plays the Orion Senate (the foreign office's
//! `0x620620`, plan 5.8): which bill it seconds (`0x622210`), how it
//! votes and whom it backs for president (`0x622840`). See
//! `docs/reverse-engineering/senate.md`, "The AI in the senate".

use moo3_core::{EmpireId, Fixed, GameRng};

use crate::diplomacy::{Diplomacy, Stance, IMPOSE_EMBARGO, IMPOSE_SANCTIONS};
use crate::senate::{kind, vote, Bill, BillId, VOTE_TURNS};

/// The treaties that make two empires allies (`0x5be220`): kinds 22 and
/// 23, the two alliances.
const ALLIANCES: [u8; 2] = [22, 23];

/// What the AI reads besides the senate.
pub struct View<'a> {
    pub diplomacy: &'a Diplomacy,
    /// The last power snapshot (`0x6b9cf0`): each slot's power and place.
    pub power: &'a [Fixed],
    pub ranks: &'a [u8],
}

/// A bill's class (`+4`): 0 a law, 1 membership, 2 commendation, 3
/// condemnation, 4 a punishment, 5 lifting one.
fn class(b: &Bill) -> u8 {
    match b.id {
        BillId::Law(_) => 0,
        BillId::Proposal(kind::MEMBERSHIP) => 1,
        BillId::Proposal(kind::COMMENDATION) => 2,
        BillId::Proposal(kind::CONDEMNATION) => 3,
        BillId::Proposal(
            kind::CEASE_SANCTIONS
            | kind::CEASE_EMBARGO
            | kind::CEASE_LIMITED_WAR
            | kind::CEASE_TOTAL_WAR
            | kind::CEASE_REDUCTION,
        ) => 5,
        BillId::Proposal(_) => 4,
    }
}

/// Bill slot 2: the punishment a punishing proposal hands out
/// ([`crate::senate::punish`]), else none.
fn punishment(b: &Bill) -> Option<u8> {
    use crate::senate::punish;
    match b.id {
        BillId::Proposal(kind::SANCTIONS) => Some(punish::SANCTIONS),
        BillId::Proposal(kind::EMBARGO) => Some(punish::EMBARGO),
        BillId::Proposal(kind::REDUCTION) => Some(punish::REDUCTION),
        BillId::Proposal(kind::ISOLATION) => Some(punish::ISOLATION),
        BillId::Proposal(kind::EXPULSION) => Some(punish::EXPULSION),
        BillId::Proposal(kind::LIMITED_WAR) => Some(punish::LIMITED_WAR),
        BillId::Proposal(kind::TOTAL_WAR) => Some(punish::TOTAL_WAR),
        _ => None,
    }
}

/// Bill slot 1: whether it goes against its target (condemnation and the
/// punishments).
fn harms(b: &Bill) -> bool {
    matches!(class(b), 3 | 4)
}

impl View<'_> {
    /// `0x5bdf50`: the relation between two empires, 0 with no record.
    fn relation(&self, a: EmpireId, b: EmpireId) -> i32 {
        self.diplomacy.relation(a, b).map_or(0, |r| r.relation)
    }

    /// `0x5be280`: whether the treaty in force between them is one of
    /// `kinds`.
    fn treaty(&self, a: EmpireId, b: EmpireId, kinds: &[u8]) -> bool {
        self.diplomacy
            .relation(a, b)
            .and_then(|r| r.treaty.as_ref())
            .is_some_and(|m| kinds.contains(&m.kind))
    }

    /// `0x5be220`: in contact and allied.
    fn allied(&self, a: EmpireId, b: EmpireId) -> bool {
        self.diplomacy
            .relation(a, b)
            .is_some_and(|r| r.contact != 0)
            && self.treaty(a, b, &ALLIANCES)
    }

    fn place(&self, e: EmpireId) -> u8 {
        self.ranks.get(e.0 as usize).copied().unwrap_or(0)
    }

    fn power(&self, e: EmpireId) -> Fixed {
        self.power.get(e.0 as usize).copied().unwrap_or(Fixed::ZERO)
    }

    /// The New Orions' worry: `target` is first or second, and its power
    /// plus a third is at least theirs.
    fn rival(&self, target: EmpireId) -> bool {
        let p = self.power(target);
        self.place(target) < 3 && p + p.div_int(3) >= self.power(crate::empire::NEW_ORIONS)
    }
}

/// The weighted list the foreign office draws from (`0x4201c0` mode 0,
/// thresholds `"0.2"` of the average and `"0"` of the largest).
fn draw<T: Copy>(entries: &[(T, i64)], rng: &mut GameRng) -> Option<T> {
    crate::ground::weighted_pick(entries, Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO), rng)
}

/// The bill `empire` seconds this turn, if any (`0x622210`). Every bill
/// waiting for a second that it did not propose and wants to see voted
/// on goes into a draw at weight 10, against nothing at weight 20.
pub fn second<'b>(
    view: &View,
    bills: &'b [Bill],
    empire: EmpireId,
    rng: &mut GameRng,
) -> Option<&'b Bill> {
    let mut list: Vec<(Option<usize>, i64)> = Vec::new();
    for (i, b) in bills.iter().enumerate() {
        if b.stage != 1 || b.proposer == Some(empire) {
            continue;
        }
        if wants_second(view, b, empire, rng) {
            list.push((Some(i), 10));
        }
    }
    list.push((None, 20));
    draw(&list, rng).flatten().map(|i| &bills[i])
}

fn wants_second(view: &View, b: &Bill, empire: EmpireId, rng: &mut GameRng) -> bool {
    if b.target == Some(empire) {
        return !harms(b);
    }
    let Some(target) = b.target else {
        // A law the senate put forward: 61 times in 100.
        return rng.range_i64(0, 100) <= 60;
    };
    let mut want =
        empire == crate::empire::NEW_ORIONS && !matches!(class(b), 2 | 5) && view.rival(target);
    let Some(r) = view.diplomacy.relation(empire, target) else {
        return want;
    };
    let friend_of_proposer = || b.proposer.is_some_and(|p| view.relation(empire, p) > 49);
    match punishment(b) {
        None => {
            if r.relation >= 50 && friend_of_proposer() {
                want = true;
            }
            return want;
        }
        Some(p) => {
            let ours = |kind: u8| {
                r.pronouncements
                    .iter()
                    .any(|m| m.kind == kind && m.from == empire)
            };
            // Sanctions it imposes itself, or an embargo, back the
            // senate's; then any punishment of an enemy at war.
            if p == crate::senate::punish::SANCTIONS && ours(IMPOSE_SANCTIONS) {
                want = true;
            }
            if p <= crate::senate::punish::EMBARGO && ours(IMPOSE_EMBARGO) {
                want = true;
            }
            if r.stance == Stance::War {
                want = true;
            }
        }
    }
    if !want && r.relation < -79 && friend_of_proposer() {
        want = true;
    }
    want
}

/// How `empire` votes on `b` this turn (`0x622840`): a [`vote`] code,
/// [`vote::NONE`] to wait. Only bills being voted on that it has not
/// voted on yet. Its own and its seconded bills it backs; a bill against
/// itself it opposes; otherwise a draw between waiting, abstaining and
/// either side, weighted by its relation with the target.
pub fn vote(view: &View, b: &Bill, empire: EmpireId, rng: &mut GameRng) -> u8 {
    let Some(i) = usize::try_from(empire.0)
        .ok()
        .filter(|&i| i < b.votes.len())
    else {
        return vote::NONE;
    };
    if !(2..=6).contains(&b.stage) || b.votes[i] != vote::NONE {
        return vote::NONE;
    }
    if b.proposer == Some(empire) || b.seconder == Some(empire) {
        return vote::FOR;
    }
    let bad = harms(b);
    if bad && b.target == Some(empire) {
        return vote::AGAINST;
    }
    // Waiting is likely in the first two turns of voting, rare in the last.
    let mut list: Vec<(u8, i64)> = Vec::new();
    let turns = i64::from(b.stage) - 2;
    list.push((
        vote::NONE,
        if turns < i64::from(VOTE_TURNS) - 1 {
            20
        } else {
            5
        },
    ));
    let (yes, no) = (vote::FOR, vote::AGAINST);
    let side = |against_target: bool| if bad == against_target { yes } else { no };
    match b.target {
        None => {
            list.extend([(no, 10), (vote::ABSTAIN, 10), (yes, 40)]);
        }
        Some(_)
            if empire == crate::empire::NEW_ORIONS
                && punishment(b) == Some(crate::senate::punish::EXPULSION) =>
        {
            list.extend([(no, 20), (vote::ABSTAIN, 10)]);
        }
        Some(t) => {
            let stance = view.diplomacy.relation(empire, t).map(|r| r.stance);
            if stance == Some(Stance::War) {
                list.push((side(true), if bad { 20 } else { 30 }));
            } else if view.allied(empire, t) {
                list.push((side(false), if bad { 30 } else { 20 }));
            } else if empire == crate::empire::NEW_ORIONS && view.rival(t) {
                list.push((side(true), 20));
            } else {
                let a = if t == empire {
                    200
                } else {
                    view.relation(empire, t)
                };
                if a > 80 {
                    list.push((side(false), i64::from(a) - 70));
                } else if a == 80 {
                    list.push((vote::ABSTAIN, 20));
                } else {
                    list.push((side(true), 90 - i64::from(a)));
                }
            }
        }
    }
    draw(&list, rng).unwrap_or(vote::NONE)
}

/// Whom `empire` backs for president during an election (`0x622840`):
/// one of the two leaders, if it is that leader or allied with it (either
/// alliance); with both, the one placed higher (the second on a tie).
pub fn ballot(view: &View, leaders: [Option<EmpireId>; 2], empire: EmpireId) -> Option<EmpireId> {
    let backs =
        |l: Option<EmpireId>| l.is_some_and(|l| l == empire || view.treaty(l, empire, &ALLIANCES));
    match (backs(leaders[0]), backs(leaders[1])) {
        (true, true) => {
            let (a, b) = (leaders[0]?, leaders[1]?);
            Some(if view.place(a) < view.place(b) { a } else { b })
        }
        (true, false) => leaders[0],
        (false, true) => leaders[1],
        (false, false) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diplomacy::{Message, Relation, Side};

    fn relation(a: u32, b: u32, value: i32, stance: Stance) -> Relation {
        Relation {
            empires: (EmpireId(a.min(b)), EmpireId(a.max(b))),
            stance,
            contact: 1,
            relation: value,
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

    fn bill(k: u8, proposer: u32, target: u32, stage: u8) -> Bill {
        let mut b = Bill::new(
            BillId::Proposal(k),
            Some(EmpireId(proposer)),
            Some(EmpireId(target)),
        );
        b.stage = stage;
        b
    }

    const POWER: [Fixed; 32] = [Fixed::ZERO; 32];
    const RANKS: [u8; 32] = [1; 32];

    fn view(d: &Diplomacy) -> View<'_> {
        View {
            diplomacy: d,
            power: &POWER,
            ranks: &RANKS,
        }
    }

    #[test]
    fn classes() {
        assert_eq!(class(&bill(kind::SANCTIONS, 1, 2, 0)), 4);
        assert_eq!(class(&bill(kind::CEASE_REDUCTION, 1, 2, 0)), 5);
        assert!(harms(&bill(kind::CONDEMNATION, 1, 2, 0)));
        assert!(!harms(&bill(kind::COMMENDATION, 1, 2, 0)));
        assert_eq!(
            punishment(&bill(kind::REDUCTION, 1, 2, 0)),
            Some(crate::senate::punish::REDUCTION)
        );
    }

    #[test]
    fn own_bills_and_bills_against_itself() {
        let d = Diplomacy::default();
        let v = view(&d);
        let mut rng = GameRng::new(5);
        assert_eq!(
            vote(&v, &bill(kind::SANCTIONS, 3, 2, 2), EmpireId(3), &mut rng),
            vote::FOR
        );
        assert_eq!(
            vote(&v, &bill(kind::SANCTIONS, 3, 2, 2), EmpireId(2), &mut rng),
            vote::AGAINST
        );
        // Not yet voted on, or already voted.
        assert_eq!(
            vote(&v, &bill(kind::SANCTIONS, 3, 2, 1), EmpireId(3), &mut rng),
            vote::NONE
        );
        let mut b = bill(kind::SANCTIONS, 3, 2, 3);
        b.votes[3] = vote::ABSTAIN;
        assert_eq!(vote(&v, &b, EmpireId(3), &mut rng), vote::NONE);
    }

    #[test]
    fn enemies_at_war_are_punished_and_allies_spared() {
        let mut d = Diplomacy::default();
        d.relations.push(relation(1, 2, -150, Stance::War));
        let mut ally = relation(1, 3, 0, Stance::Treaty);
        ally.treaty = Some(Message::new(23, EmpireId(1), EmpireId(3), 3, false));
        d.relations.push(ally);
        let v = view(&d);
        // At war with the target: only waiting or backing its punishment.
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let mut rng = GameRng::new(seed);
            seen.insert(vote(
                &v,
                &bill(kind::EMBARGO, 4, 2, 2),
                EmpireId(1),
                &mut rng,
            ));
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            [vote::NONE, vote::FOR]
        );
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let mut rng = GameRng::new(seed);
            seen.insert(vote(
                &v,
                &bill(kind::EMBARGO, 4, 3, 2),
                EmpireId(1),
                &mut rng,
            ));
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            [vote::NONE, vote::AGAINST]
        );
        // The ally's own commendation it backs.
        let mut rng = GameRng::new(1);
        let b = bill(kind::COMMENDATION, 4, 3, 4);
        let mut any_for = false;
        for _ in 0..20 {
            any_for |= vote(&v, &b, EmpireId(1), &mut rng) == vote::FOR;
        }
        assert!(any_for);
    }

    #[test]
    fn seconds() {
        let mut d = Diplomacy::default();
        d.relations.push(relation(1, 2, -150, Stance::War));
        let v = view(&d);
        let bills = [
            bill(kind::SANCTIONS, 3, 2, 1),
            bill(kind::SANCTIONS, 1, 2, 1),
            bill(kind::SANCTIONS, 3, 2, 2),
        ];
        let mut picked = 0;
        for seed in 0..50 {
            let mut rng = GameRng::new(seed);
            if let Some(b) = second(&v, &bills, EmpireId(1), &mut rng) {
                // Only the first: the second is its own, the third voted on.
                assert!(std::ptr::eq(b, &bills[0]));
                picked += 1;
            }
        }
        // One part in five (10 squared against 20 squared).
        assert!((3..=20).contains(&picked), "{picked}");
        // An empire with no reason to second it never does.
        for seed in 0..20 {
            let mut rng = GameRng::new(seed);
            assert!(second(&v, &bills, EmpireId(5), &mut rng).is_none());
        }
    }

    #[test]
    fn ballots() {
        let mut d = Diplomacy::default();
        let mut ally = relation(1, 3, 0, Stance::Treaty);
        ally.treaty = Some(Message::new(22, EmpireId(1), EmpireId(3), 3, false));
        d.relations.push(ally);
        let mut ranks = [1u8; 32];
        ranks[1] = 2;
        ranks[3] = 1;
        let v = View {
            diplomacy: &d,
            power: &POWER,
            ranks: &ranks,
        };
        let leaders = [Some(EmpireId(1)), Some(EmpireId(3))];
        assert_eq!(ballot(&v, leaders, EmpireId(1)), Some(EmpireId(3)));
        assert_eq!(ballot(&v, leaders, EmpireId(3)), Some(EmpireId(3)));
        assert_eq!(ballot(&v, [Some(EmpireId(4)), None], EmpireId(1)), None);
        assert_eq!(
            ballot(&v, [None, Some(EmpireId(1))], EmpireId(1)),
            Some(EmpireId(1))
        );
    }
}
