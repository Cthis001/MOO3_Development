//! How a computer empire plays the Orion Senate (the foreign office's
//! `0x620620`, plan 5.8): what it proposes (`0x5c0d00`, `0x621a70` to
//! `0x622180`), which bill it seconds (`0x622210`), how it votes and
//! whom it backs for president (`0x622840`). See
//! `docs/reverse-engineering/senate.md`, "The AI in the senate".

use moo3_core::{EmpireId, Fixed, GameRng};

use crate::diplomacy::Party;
use crate::diplomacy::{Diplomacy, Stance, IMPOSE_EMBARGO, IMPOSE_SANCTIONS};
use crate::modifiers::Tag;
use crate::senate::{kind, seat, vote, Bill, BillId, Senate, VOTE_TURNS};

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
/// thresholds `"0.2"` of the average and `"0"` of the largest). Adding an
/// entry of weight 0 does nothing (`0x4201c0` returns at once), so it does
/// not count in the average either.
pub(crate) fn draw<T: Copy>(entries: &[(T, i64)], rng: &mut GameRng) -> Option<T> {
    let weighed: Vec<(T, i64)> = entries.iter().copied().filter(|e| e.1 != 0).collect();
    crate::ground::weighted_pick(
        &weighed,
        Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO),
        rng,
    )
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

/// A proposal the AI may put forward: its kind, its target and its
/// weight in the draw.
pub type Candidate = (u8, EmpireId, i64);

/// The proposal that hands out punishment `p` (`0x5c1be0`).
fn punishing(p: u8) -> u8 {
    use crate::senate::punish;
    match p {
        punish::SANCTIONS => kind::SANCTIONS,
        punish::EMBARGO => kind::EMBARGO,
        punish::REDUCTION => kind::REDUCTION,
        punish::ISOLATION => kind::ISOLATION,
        punish::EXPULSION => kind::EXPULSION,
        punish::LIMITED_WAR => kind::LIMITED_WAR,
        _ => kind::TOTAL_WAR,
    }
}

/// The proposal that lifts punishment `p` (`0x5c1b20`); isolation and
/// expulsion have none.
fn lifting(p: u8) -> Option<u8> {
    use crate::senate::punish;
    match p {
        punish::SANCTIONS => Some(kind::CEASE_SANCTIONS),
        punish::EMBARGO => Some(kind::CEASE_EMBARGO),
        punish::REDUCTION => Some(kind::CEASE_REDUCTION),
        punish::LIMITED_WAR => Some(kind::CEASE_LIMITED_WAR),
        punish::TOTAL_WAR => Some(kind::CEASE_TOTAL_WAR),
        _ => None,
    }
}

/// `0x5c1280`: a bill of kind `k` about `target` is already before the
/// senate.
fn pending(senate: &Senate, k: u8, target: EmpireId) -> bool {
    senate
        .bills
        .iter()
        .any(|b| b.id == BillId::Proposal(k) && b.target == Some(target))
}

/// `0x5c0d00`: whether `me` puts a proposal forward this turn. Only with a
/// seat above 0; a plain draw between yes, at (20 + `OSMayILB` added) x
/// `OSMayILB` multiplied, and no, at 100 when the New Orions are in the
/// game (and `me` is not them), plus 2 for every member (the New Orions
/// included), 1 for every observer, and 1 for every empire with a seat
/// whose species family (empire slot 93) is 0. `seated` lists every
/// empire in the game with its species family.
pub fn may_propose(
    senate: &Senate,
    me: &Party,
    seated: &[(EmpireId, usize)],
    new_orions: bool,
    rng: &mut GameRng,
) -> bool {
    if senate.seat(me.id) < seat::MEMBER {
        return false;
    }
    let tag = Tag::new("OSMayILB");
    let yes = ((Fixed::from_int(20) + me.mods.add(tag)) * me.mods.mul(tag)).trunc();
    let mut no = if new_orions && me.id != crate::empire::NEW_ORIONS {
        100
    } else {
        0
    };
    for &(e, species) in seated {
        let s = senate.seat(e);
        if s >= seat::MEMBER {
            no += 2;
        } else if s == seat::OBSERVER {
            no += 1;
        }
        if s != seat::OUT && species == 0 {
            no += 1;
        }
    }
    crate::foreign_ai::plain_draw(&[(true, yes), (false, no)], rng).unwrap_or(false)
}

/// `0x621af0`: lifting each punishment `target` is under, at one more
/// than the punishment's number times 20 for `me` itself, times 5 for an
/// empire it holds a treaty with (10 for a full alliance), 0 at war, and
/// times 1 otherwise.
pub fn lift(
    view: &View,
    senate: &Senate,
    me: EmpireId,
    target: EmpireId,
    out: &mut Vec<Candidate>,
) {
    for p in 0..=crate::senate::punish::TOTAL_WAR {
        if !senate.is_punished(target, p) {
            continue;
        }
        let Some(k) = lifting(p) else {
            continue;
        };
        let base = i64::from(p) + 1;
        let w = if me == target {
            base * 20
        } else {
            match view.diplomacy.relation(me, target).map(|r| r.stance) {
                Some(Stance::Treaty) => {
                    if view.treaty(me, target, &[23]) {
                        base * 10
                    } else {
                        base * 5
                    }
                }
                Some(Stance::War) => 0,
                _ => base,
            }
        };
        out.push((k, target, w));
    }
}

/// `0x621a70`: the proposals about `other` that follow from the message
/// `me` just sent it (`sent`, see [`crate::foreign_ai::choose`]), then
/// membership (`0x621de0`).
///
/// * An attaboy: a commendation, at 20, unless one is pending.
/// * A warning or threat: a condemnation, at 20, unless one is pending or
///   a treaty other than a non-aggression pact is in force.
/// * Sanctions, an embargo, ending trade or treaties, or war: the
///   punishment that goes with it (isolation; isolation, or expulsion
///   when the other has a seat; limited war; sanctions; an embargo; total
///   war) unless the other is already under it, at its `Punishment
///   Lottery` weight.
/// * Ending sanctions or an embargo: lifting the other's punishments.
/// * Membership for an empire without a seat, unless one is pending:
///   when `me` is the New Orions and the other is placed first or second
///   with twice its power at least theirs, or when the two are allies.
///   Its weight is a roll of 1 to 20 times both empires' `OSMembLB`
///   multipliers.
#[allow(clippy::too_many_arguments)]
pub fn about(
    view: &View,
    senate: &Senate,
    rules: &moo3_data::rules::SenateRules,
    me: &Party,
    other: &Party,
    sent: Option<u8>,
    rng: &mut GameRng,
    out: &mut Vec<Candidate>,
) {
    use crate::diplomacy as d;
    use crate::senate::punish;
    let target = other.id;
    match sent {
        Some(d::ATTABOY) => {
            if !pending(senate, kind::COMMENDATION, target) {
                out.push((kind::COMMENDATION, target, 20));
            }
        }
        Some(2 | 3) => {
            let treaty = view
                .diplomacy
                .relation(me.id, target)
                .and_then(|r| r.treaty.as_ref())
                .map(|m| m.kind);
            if treaty.map_or(true, |k| k == d::NON_AGGRESSION_PACT)
                && !pending(senate, kind::CONDEMNATION, target)
            {
                out.push((kind::CONDEMNATION, target, 20));
            }
        }
        Some(k @ (6..=10 | 14)) => {
            let p = match k {
                6 => punish::ISOLATION,
                7 if senate.seat(target) == seat::OUT => punish::ISOLATION,
                7 => punish::EXPULSION,
                8 => punish::LIMITED_WAR,
                9 => punish::SANCTIONS,
                10 => punish::EMBARGO,
                _ => punish::TOTAL_WAR,
            };
            if !senate.is_punished(target, p) {
                let w = rules.lottery.get(usize::from(p)).copied().unwrap_or(0);
                out.push((punishing(p), target, w));
            }
        }
        Some(11..=13) => lift(view, senate, me.id, target, out),
        _ => {}
    }
    if senate.seat(target) != seat::OUT || pending(senate, kind::MEMBERSHIP, target) {
        return;
    }
    let mut want = false;
    if me.id == crate::empire::NEW_ORIONS && view.place(target) <= 2 {
        let p = view.power(target);
        want = p + p >= view.power(crate::empire::NEW_ORIONS);
    }
    if !want && !view.allied(me.id, target) {
        return;
    }
    let tag = Tag::new("OSMembLB");
    let mut w = rng.range_i64(1, 21);
    for p in [me, other] {
        w = (p.mods.mul(tag) * Fixed::from_int(w)).trunc();
    }
    out.push((kind::MEMBERSHIP, target, w));
}

/// `0x622180`: one proposal drawn from the candidates (the foreign
/// office's list: squared, `"0.2"` of the average). When none has a weight
/// above 0 the draw (`0x420760`) answers 0, which here is the place of the
/// first candidate, so that one is proposed. This is how an isolation,
/// whose `Punishment Lottery` weight is 0, comes before the senate.
pub fn pick(candidates: &[Candidate], rng: &mut GameRng) -> Option<(u8, EmpireId)> {
    let entries: Vec<((u8, EmpireId), i64)> =
        candidates.iter().map(|&(k, t, w)| ((k, t), w)).collect();
    draw(&entries, rng).or_else(|| entries.first().map(|e| e.0))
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

    fn party(id: u32) -> Party {
        Party {
            id: EmpireId(id),
            species: 1,
            government: 0,
            no_slaves: false,
            mods: Default::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: true,
            stars: Default::default(),
        }
    }

    #[test]
    fn only_members_may_propose() {
        let senate = Senate::new([EmpireId(1), EmpireId(2)]);
        let seated = [(EmpireId(1), 1), (EmpireId(2), 1), (EmpireId(3), 1)];
        let mut rng = GameRng::new(3);
        assert!(!may_propose(&senate, &party(3), &seated, false, &mut rng));
        // Yes at 20 against no at 4: mostly yes.
        let yes = (0..200)
            .filter(|_| may_propose(&senate, &party(1), &seated, false, &mut rng))
            .count();
        assert!(yes > 120, "{yes}");
        // The New Orions in the game add 100 to no.
        let yes = (0..200)
            .filter(|_| may_propose(&senate, &party(1), &seated, true, &mut rng))
            .count();
        assert!(yes < 80, "{yes}");
    }

    #[test]
    fn lifting_punishments_is_weighed_by_who_and_which() {
        use crate::senate::punish;
        let mut senate = Senate::new([EmpireId(1), EmpireId(2), EmpireId(3)]);
        senate.punished[2] = 1 << punish::SANCTIONS | 1 << punish::ISOLATION;
        senate.punished[1] = 1 << punish::LIMITED_WAR;
        let mut d = Diplomacy::default();
        d.relations.push(relation(1, 2, 0, Stance::Treaty));
        d.relations.push(relation(1, 3, 0, Stance::War));
        let v = view(&d);
        let mut out = Vec::new();
        lift(&v, &senate, EmpireId(1), EmpireId(1), &mut out);
        assert_eq!(out, vec![(kind::CEASE_LIMITED_WAR, EmpireId(1), 120)]);
        out.clear();
        // Isolation cannot be lifted by proposal.
        lift(&v, &senate, EmpireId(1), EmpireId(2), &mut out);
        assert_eq!(out, vec![(kind::CEASE_SANCTIONS, EmpireId(2), 5)]);
        senate.punished[3] = 1 << punish::EMBARGO;
        out.clear();
        lift(&v, &senate, EmpireId(1), EmpireId(3), &mut out);
        assert_eq!(out, vec![(kind::CEASE_EMBARGO, EmpireId(3), 0)]);
    }

    #[test]
    fn messages_lead_to_proposals() {
        use crate::diplomacy as dp;
        use crate::senate::punish;
        let mut senate = Senate::new([EmpireId(1), EmpireId(2)]);
        let rules = moo3_data::rules::SenateRules {
            lottery: [1, 2, 3, 4, 5, 6, 7],
            ..Default::default()
        };
        let mut d = Diplomacy::default();
        d.relations.push(relation(1, 2, 0, Stance::Neutral));
        let v = view(&d);
        let mut rng = GameRng::new(1);
        let mut out = Vec::new();
        let (me, other) = (party(1), party(2));
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::ATTABOY),
            &mut rng,
            &mut out,
        );
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::WARNING),
            &mut rng,
            &mut out,
        );
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::IMPOSE_SANCTIONS),
            &mut rng,
            &mut out,
        );
        // A member is expelled rather than isolated.
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::SANCTIONS_TO_EMBARGO),
            &mut rng,
            &mut out,
        );
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::DECLARE_WAR),
            &mut rng,
            &mut out,
        );
        assert_eq!(
            out,
            vec![
                (kind::COMMENDATION, EmpireId(2), 20),
                (kind::CONDEMNATION, EmpireId(2), 20),
                (kind::ISOLATION, EmpireId(2), 4),
                (kind::EXPULSION, EmpireId(2), 5),
                (kind::TOTAL_WAR, EmpireId(2), 7),
            ]
        );
        // Not twice, and not a punishment already in force.
        senate
            .propose(EmpireId(1), kind::COMMENDATION, EmpireId(2))
            .unwrap();
        senate.punished[2] = 1 << punish::TOTAL_WAR;
        out.clear();
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::ATTABOY),
            &mut rng,
            &mut out,
        );
        about(
            &v,
            &senate,
            &rules,
            &me,
            &other,
            Some(dp::DECLARE_WAR),
            &mut rng,
            &mut out,
        );
        assert!(out.is_empty(), "{out:?}");
        // Membership for an ally without a seat.
        let mut d = Diplomacy::default();
        let mut r = relation(1, 3, 0, Stance::Treaty);
        r.treaty = Some(Message::new(23, EmpireId(1), EmpireId(3), 3, true));
        d.relations.push(r);
        let v = view(&d);
        out.clear();
        about(
            &v,
            &senate,
            &rules,
            &me,
            &party(3),
            None,
            &mut rng,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].0, out[0].1), (kind::MEMBERSHIP, EmpireId(3)));
        assert!((1..=20).contains(&out[0].2));
    }

    /// `0x4201c0` drops a weight of 0, and `0x420760` answers entry 0 when
    /// nothing in the list can be drawn, so `0x622180` proposes the first
    /// candidate: how isolation, which the lottery gives 0, is proposed.
    #[test]
    fn with_no_weight_the_first_candidate_is_proposed() {
        let mut rng = GameRng::new(1);
        let isolation = (kind::ISOLATION, EmpireId(6), 0);
        for _ in 0..20 {
            assert_eq!(
                pick(&[isolation], &mut rng),
                Some((kind::ISOLATION, EmpireId(6)))
            );
            assert_eq!(
                pick(&[isolation, (kind::ISOLATION, EmpireId(3), 0)], &mut rng),
                Some((kind::ISOLATION, EmpireId(6)))
            );
            // Beside anything with a weight it is never drawn.
            assert_eq!(
                pick(&[isolation, (kind::TOTAL_WAR, EmpireId(2), 1)], &mut rng),
                Some((kind::TOTAL_WAR, EmpireId(2)))
            );
        }
        assert_eq!(pick(&[], &mut rng), None);
    }

    /// Entries of weight 0 are not in the original's list, so they do not
    /// lower the average the 0.2 threshold is taken from: against a 20,
    /// an 8 (64 of an average 232, bar 47) can be drawn but a 6 (36 of
    /// 218, bar 44) cannot, however many zeroes stand beside it.
    #[test]
    fn weightless_candidates_do_not_lower_the_bar() {
        let z = (kind::ISOLATION, EmpireId(9), 0);
        let of = |w: i64| {
            let mut rng = GameRng::new(7);
            let list = [
                (kind::COMMENDATION, EmpireId(1), 20),
                (kind::MEMBERSHIP, EmpireId(2), w),
                z,
                z,
                z,
            ];
            (0..2000)
                .filter(|_| pick(&list, &mut rng) == Some((kind::MEMBERSHIP, EmpireId(2))))
                .count()
        };
        assert!(of(8) > 0);
        assert_eq!(of(6), 0);
    }
}
