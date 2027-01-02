//! The foreign office's view of a relation (`0x6210b0`): which message a
//! computer empire sends another this turn. See `diplomacy.md`, "The AI's
//! messages (pass 69)".
//!
//! The message builder (`0x5b6070`, with its AI flag set) fills five
//! lists: pronouncements, peace offers, treaties, trade agreements, and
//! gifts, demands and exchanges. A kind goes into its list
//! when its own check passes and its interest roll (message slot 6) gives
//! a weight above 0. The first list that is not empty is drawn from, by
//! weight.

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed};
use moo3_data::rules::DiplomacyRules;

use crate::diplomacy::{self as d, Diplomacy, Party, Relation, Side, Stance};
use crate::senate::{punish, Senate};

/// The weight a proposal is listed at. `LottryWt` is blank for an exchange
/// and the original's loader seems to skip a blank cell (`0x5bfb1b`), which
/// leaves whatever was in memory. Its computers do send exchanges (13 in
/// the saves of turns 31 to 100), so that is above 0. An exchange is alone
/// in its list, or nearly always, so 1 stands for it.
fn list_weight(kind: u8, lottery: i64) -> i64 {
    if kind == d::EXCHANGE && lottery == 0 {
        1
    } else {
        lottery
    }
}

/// What the foreign office reads besides the two empires.
pub struct View<'a> {
    /// What the empires know, for the items they give and ask for.
    pub state: &'a crate::state::GameState,
    pub rules: &'a DiplomacyRules,
    pub diplomacy: &'a Diplomacy,
    pub senate: &'a Senate,
    /// Each slot's place in the last power snapshot, 1 for the strongest.
    pub ranks: &'a [u8],
}

/// A message to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub kind: u8,
    /// `rng(0, 4) + rng(0, 4)`, 0 to 6.
    pub emphasis: u8,
    /// A declaration of war's cause (`+0x4c`).
    pub justified: bool,
    /// What it gives and what it asks for, in a gift, a demand or an
    /// exchange.
    pub items: [Vec<crate::exchange::Item>; 2],
    /// The enemy an ally is asked to fight.
    pub against: Option<EmpireId>,
}

/// One entry of a list: the kind, its weight (the interest, `+0xc`), its
/// cause and the enemy an ally is asked to fight.
type Entry = (u8, i64, bool, Option<EmpireId>);

/// Flags a reply's emphasis leaves on a side (see `read_messages`).
const BEGGED: u32 = 0x100;
const PLEADED: u32 = 0x200;

/// In version 1.3, the chance in 100 that a computer empire thinks of ending its sanctions
/// or embargo, each turn in which the relation allows it. Our own figure: the original's
/// sheet gives none.
const RELENT: i64 = 10;

/// What ending an embargo, easing it and ending sanctions weigh beside what else an empire
/// could pronounce in version 1.3: as the promises to do so weigh in an exchange (`0x5babd0`'s
/// 5, 12 and 20, see [`crate::exchange::promises`]).
const RELIEF: [i64; 3] = [5, 12, 20];

/// `SenateSanctions` columns.
const VOTING: usize = 0;
const LOTTERY: usize = 1;

/// The view of `empire` and the other's view, in that order.
fn sides(r: &Relation, empire: EmpireId) -> (&Side, &Side) {
    let i = usize::from(empire != r.empires.0);
    (&r.sides[i], &r.sides[1 - i])
}

/// `0x5c07a0`, `0x5c07d0`: the band a value falls in. Band `i` runs up
/// to `bars[i + 1]`: the original compares with the bar after (it reads
/// the table from `+0x910` and `+0x8cc`, one past where `0x5bf110`
/// loads `CasusBelli` and `RelationBar`), so the first bar is never
/// read and a value above the last is band 16.
pub fn band(bars: &[i64], v: i32) -> usize {
    let v = i64::from(v);
    let mut i = 0;
    while i + 1 < bars.len() && bars[i + 1] < v {
        i += 1;
    }
    i
}

fn roll100(rng: &mut GameRng) -> i64 {
    rng.range_i64(1, 101)
}

/// Two dice of ten (`rng_range(1, 11)` twice).
fn two_d10(rng: &mut GameRng) -> i64 {
    rng.range_i64(1, 11) + rng.range_i64(1, 11)
}

/// `0x5bde20`: empires in contact with both.
pub(crate) fn known_to_both(diplomacy: &Diplomacy, a: EmpireId, b: EmpireId) -> Vec<EmpireId> {
    let mut count = [0u8; 32];
    for r in &diplomacy.relations {
        if r.contact == 0 {
            continue;
        }
        let (lo, hi) = r.empires;
        if lo == a || lo == b {
            if let Some(c) = count.get_mut(hi.0 as usize) {
                *c += 1;
            }
        } else if hi == a || hi == b {
            if let Some(c) = count.get_mut(lo.0 as usize) {
                *c += 1;
            }
        }
    }
    (0..32u32)
        .filter(|&i| count[i as usize] == 2)
        .map(EmpireId)
        .collect()
}

/// The enemies `me` may call on its ally `other` to fight (`0x5c9a40`),
/// lowest id first: empires both know that `me` is at war with and
/// `other` is not. Under a defensive alliance only those that declared the
/// war themselves; none without an alliance.
pub fn obligations(diplomacy: &Diplomacy, me: EmpireId, other: EmpireId) -> Vec<EmpireId> {
    let treaty = diplomacy
        .relation(me, other)
        .and_then(|r| r.treaty.as_ref())
        .map(|m| m.kind);
    let full = treaty == Some(d::FULL_ALLIANCE);
    if !full && treaty != Some(d::DEFENSIVE_ALLIANCE) {
        return Vec::new();
    }
    let at_war = |a, b| {
        diplomacy
            .relation(a, b)
            .is_some_and(|r| r.stance == Stance::War)
    };
    let attacked = |x| {
        diplomacy
            .relation(me, x)
            .and_then(|r| r.war_declaration.as_ref())
            .is_some_and(|m| m.from == x)
    };
    known_to_both(diplomacy, me, other)
        .into_iter()
        .filter(|&x| at_war(me, x) && !at_war(other, x) && (full || attacked(x)))
        .collect()
}

impl View<'_> {
    fn member(&self, e: EmpireId) -> bool {
        self.senate.sits(e)
    }

    /// `0x5c2e30`: any punishment at all.
    fn punished_at_all(&self, e: EmpireId) -> bool {
        (0..=punish::TOTAL_WAR).any(|p| self.senate.is_punished(e, p))
    }

    fn place(&self, e: EmpireId) -> u8 {
        self.ranks.get(e.0 as usize).copied().unwrap_or(0)
    }

    /// The stance between two empires (`0x5bdfb0`), none without a record.
    fn stance(&self, a: EmpireId, b: EmpireId) -> Option<Stance> {
        self.diplomacy.relation(a, b).map(|r| r.stance)
    }

    /// Empire slot 309 (`+0x5c8`): the wars the relations' last turns
    /// counted (slot 308), so not one declared since.
    fn wars(&self, e: EmpireId) -> i64 {
        self.diplomacy.wars(e)
    }

    /// `0x5b7850`: the relation within the kind's `CRMinAsk` to
    /// `CRMaxAsk`, this empire's casus belli within `CBMinAsk` to
    /// `CBMaxAsk`, and the other has not given up on diplomacy.
    fn asks(&self, kind: u8, r: &Relation, me: EmpireId) -> bool {
        let Some(m) = self.rules.messages.get(usize::from(kind)) else {
            return false;
        };
        let (mine, theirs) = sides(r, me);
        let rel = i64::from(r.relation);
        let cb = i64::from(mine.casus_belli);
        (m.cr_min_ask..=m.cr_max_ask).contains(&rel)
            && !theirs.gave_up
            && (m.cb_min_ask..=m.cb_max_ask).contains(&cb)
    }

    fn lottery(&self, kind: u8) -> i64 {
        self.rules
            .messages
            .get(usize::from(kind))
            .map_or(0, |m| m.lottery)
    }

    /// Message slot 5: how warmly the other empire would take the kind,
    /// read from its view of this one.
    fn welcome(&self, kind: u8, r: &Relation, other: EmpireId) -> i64 {
        let (theirs, _) = sides(r, other);
        let core = theirs.base_core.min(60) + theirs.government;
        let v = match kind {
            // `0x5c9420`.
            16..=20 => (theirs.casus_belli + 1) / 2 + core + theirs.reactions[1],
            // `0x5c98a0`.
            21..=24 => r.attitude(other) + theirs.reactions[0],
            // `0x5c9d30`.
            25..=30 => (r.relation + 1) / 2 + core + theirs.reactions[2],
            // `0x5bccc0`, and `0x5bd490` for an exchange.
            d::GIFT | d::DEMAND => (r.relation + 1) / 2 + core + theirs.reactions[3],
            d::EXCHANGE => (r.relation + 1) / 2 + core + theirs.reactions[3] - 100,
            // `0x5c7d70`.
            _ => r.attitude(other),
        };
        i64::from(v)
    }

    /// Message slot 6 (`0x5b74e0`, and `0x5c8310`, `0x5c8420`,
    /// `0x5c8f50` for their kinds): the weight this empire gives sending
    /// `kind` now, 0 or less for not at all.
    fn interest(
        &self,
        kind: u8,
        r: &Relation,
        me: &Party,
        other: EmpireId,
        rng: &mut GameRng,
    ) -> i64 {
        let (mine, _) = sides(r, me.id);
        match kind {
            d::ATTABOY => {
                // `0x5c8310`: a chance in 100 of this turn's change in the
                // relation, doubled after a begging answer.
                let mut chance = i64::from(r.change);
                if mine.flags & BEGGED != 0 {
                    chance *= 2;
                }
                let mut v = 0;
                if roll100(rng) <= chance.max(1) {
                    v = self.lottery(kind);
                }
                if self.member(me.id) && self.senate.is_punished(other, punish::ISOLATION) {
                    v = -1;
                }
                v
            }
            d::WARNING => {
                // `0x5c8420`: of this turn's fall in the casus belli.
                let mut chance = -i64::from(mine.casus_belli_change);
                if mine.flags & PLEADED != 0 {
                    chance *= 2;
                }
                if roll100(rng) <= chance.max(1) {
                    self.lottery(kind)
                } else {
                    0
                }
            }
            d::THREAT => {
                // `0x5c8520`: of this turn's fall in the relation.
                let mut chance = -i64::from(r.change);
                if mine.flags & d::DEMANDED != 0 {
                    chance *= 2;
                }
                if roll100(rng) <= chance.max(1) {
                    self.lottery(kind)
                } else {
                    0
                }
            }
            d::DECLARE_WAR => self.war_interest(r, me.id, rng),
            d::DEMAND => self.demand_interest(r, me.id, other, rng),
            d::END_EMBARGO..=d::END_SANCTIONS if self.state.punishments_end() => {
                // As in the original, not while the senate punishes the other.
                if self.member(me.id) && self.punished_at_all(other) {
                    -1
                } else if roll100(rng) <= RELENT {
                    RELIEF[usize::from(kind - d::END_EMBARGO)]
                } else {
                    0
                }
            }
            _ => self.proposal_interest(kind, r, me, other, rng),
        }
    }

    /// `0x5c8f50`. Holding sanctions on the other is reason enough.
    /// Otherwise a roll of 1 to 100 plus the attitude without `BaseCore`
    /// (but with `BaseCore` up to 60) is checked against
    /// `DeclareWarChecks`: `Fair Reaction` after losing population or
    /// planets this turn (more than 10 or any planet value without a
    /// treaty, more than 12 or a planet value above 150 with one),
    /// `NoWarHateGuts` (no roll) or `TreatiedHate` once the casus belli
    /// sinks low enough and no war is under way, and `MeansWarCount` when
    /// the "this means war" count reaches its limit. A failed roll's
    /// `FailMods` are not applied here: they would change the relation
    /// from inside the orders.
    fn war_interest(&self, r: &Relation, me: EmpireId, rng: &mut GameRng) -> i64 {
        let (mine, _) = sides(r, me);
        let lottery = self.lottery(d::DECLARE_WAR);
        if mine.flags & d::SANCTIONS != 0 {
            return lottery;
        }
        let checks = &self.rules.war_checks;
        let check = |row: usize| checks.get(row).cloned().unwrap_or_default();
        let cb = i64::from(mine.casus_belli);
        let attitude = i64::from(
            (r.relation + mine.casus_belli) / 4 + mine.base_core.min(60) + mine.government,
        );
        let lost = mine.losses.population;
        let value = mine.losses.planet_value;
        let fair = match r.stance {
            Stance::Neutral => lost > Fixed::from_int(10) || value != 0,
            Stance::Treaty => lost > Fixed::from_int(12) || value > 150,
            _ => false,
        };
        let mut v = 0;
        if fair {
            let c = check(1);
            if cb < c.cb_max && roll100(rng) + attitude < c.asking_check {
                v = lottery;
            }
        }
        if r.war_turns <= 0 {
            if r.stance == Stance::Neutral {
                if cb < check(2).cb_max {
                    v = lottery;
                }
            } else if r.stance == Stance::Treaty {
                let c = check(3);
                if cb < c.cb_max && roll100(rng) + attitude < c.asking_check {
                    v = lottery;
                }
            }
        }
        if v == 0 && mine.means_war >= mine.war_limit {
            let c = check(5);
            if roll100(rng) + attitude < c.asking_check {
                v = lottery;
            }
        }
        v
    }

    /// `0x5b74e0`: a roll of 1 to 100, plus the empire's own modifiers
    /// for the kind (`OffPeace`, `TretyAsk`, `EconomTA`, `ResrchTA`), plus
    /// how warmly the other would take it, against the kind's
    /// `AskingCheck`: at least it for the offers, at most it for the
    /// pronouncements. A peace offer adds 5, 10, 20 or 40 for being at war
    /// with two to five or more empires, and must also beat a roll of 1 to
    /// 8 by its number (3, 2, 1, 4, 2). Against an empire the senate
    /// punishes, a senate member sends no offer and no attaboy while it is
    /// isolated, no end to sanctions or tribute while it is punished at
    /// all, and its sanctions use `SenateSanctions`.
    fn proposal_interest(
        &self,
        kind: u8,
        r: &Relation,
        me: &Party,
        other: EmpireId,
        rng: &mut GameRng,
    ) -> i64 {
        let Some(row) = self.rules.messages.get(usize::from(kind)) else {
            return 0;
        };
        let mut asking = row.asking_check;
        let mut lottery = list_weight(kind, row.lottery);
        let roll = roll100(rng);
        let member = self.member(me.id);
        let isolated = member && self.senate.is_punished(other, punish::ISOLATION);
        let mut odds = 9;
        let mut high = false;
        let mut tag = None;
        let mut extra = self.welcome(kind, r, other);
        match kind {
            0 | 21..=23 | 25..=30 | 33 => {
                if isolated {
                    lottery = -1;
                }
                high = true;
                tag = match kind {
                    21..=23 => Some("TretyAsk"),
                    25 | 26 => Some("EconomTA"),
                    29 | 30 => Some("ResrchTA"),
                    _ => None,
                };
            }
            4 | 11..=13 => {
                if member && self.punished_at_all(other) {
                    lottery = -1;
                }
            }
            5 => high = true,
            6..=10 => {
                let i = usize::from(kind - 6);
                let p = [0, 1, 1, 3, 3][i];
                if member && self.senate.is_punished(other, p) {
                    asking = self.rules.senate_sanctions[VOTING][i];
                    lottery = self.rules.senate_sanctions[LOTTERY][i];
                }
            }
            16..=20 => {
                odds = [3, 2, 1, 4, 2][usize::from(kind - 16)];
                high = true;
                tag = Some("OffPeace");
                extra += [0, 0, 5, 10, 20, 40][self.wars(me.id).clamp(0, 5) as usize];
            }
            1..=3 | 14 | 24 | 31 | 32 => {}
            _ => return 0,
        }
        let mods = tag.map_or(0, |t| me.mods.add(crate::modifiers::Tag::new(t)).trunc());
        let total = roll + mods + extra;
        let pass = if high {
            asking <= total
        } else {
            total <= asking
        };
        if !pass || (odds < 9 && odds < rng.range_i64(1, 9)) {
            return 0;
        }
        lottery
    }

    /// A demand's interest (`0x5bd2a0`), only of an empire it has a
    /// treaty with: its `LottryWt` when this empire lost more than
    /// the other in the wars both are in, both this turn and the last,
    /// and a roll of 1 to 100 is below half of last turn's gap.
    fn demand_interest(
        &self,
        r: &Relation,
        me: EmpireId,
        other: EmpireId,
        rng: &mut GameRng,
    ) -> i64 {
        if r.stance != Stance::Treaty {
            return 0;
        }
        let losses = |a: EmpireId, b: EmpireId| {
            let r = self.diplomacy.relation(a, b)?;
            let s = r.side(a).filter(|_| r.stance == Stance::War)?;
            Some([s.war_score.round(), s.last_war_score.round()])
        };
        let (mut now, mut before) = (0, 0);
        for x in known_to_both(self.diplomacy, me, other) {
            if let (Some(m), Some(o)) = (losses(me, x), losses(other, x)) {
                now += m[0] - o[0];
                before += m[1] - o[1];
            }
        }
        if now > 0 && before > 0 && roll100(rng) < before / 2 {
            self.lottery(d::DEMAND)
        } else {
            0
        }
    }

    /// The pronouncements (`0x5b6070`'s first list), each kind's check in
    /// the builder's order.
    fn pronouncements(
        &self,
        r: &Relation,
        me: &Party,
        other: EmpireId,
        rng: &mut GameRng,
        out: &mut Vec<Entry>,
    ) {
        let (mine, theirs) = sides(r, me.id);
        let flags = mine.flags;
        let contact = r.contact != 0;
        let stance = r.stance;
        let member = self.member(me.id);
        // `0x5c8610` and the rest: a punishment the senate has handed out
        // is reason enough.
        let senate = |p: u8| member && self.senate.is_punished(other, p);
        let bars = &self.rules.casus_belli;
        let cb_fell =
            band(bars, mine.casus_belli) < band(bars, mine.casus_belli - mine.casus_belli_change);
        let has_treaty = r.treaty.is_some();
        let bars = &self.rules.relation_bar;
        let fell = band(bars, r.relation) < band(bars, r.relation - r.change);
        // An end to a punishment. The original wants no treaty or agreement between the
        // two, and has no weight for it. In version 1.3 each goes by its own bounds, and
        // friends end theirs too; during a war nobody does.
        let relents = |kind: u8| {
            if self.state.punishments_end() {
                return contact && stance < Stance::War && self.asks(kind, r, me.id);
            }
            let bounds = match kind {
                d::EASE_EMBARGO => d::SANCTIONS_TO_EMBARGO,
                kind => kind,
            };
            contact && stance > Stance::Treaty && self.asks(bounds, r, me.id)
        };
        let checks: [(u8, bool); 14] = [
            (
                d::ATTABOY,
                contact
                    && r.change >= 1
                    && stance <= Stance::Neutral
                    && self.asks(d::ATTABOY, r, me.id),
            ),
            (
                d::WARNING,
                contact && cb_fell && stance < Stance::War && self.asks(d::WARNING, r, me.id),
            ),
            // `0x5c84c0`.
            (
                d::THREAT,
                contact && fell && stance < Stance::War && self.asks(d::THREAT, r, me.id),
            ),
            (
                d::IMPOSE_SANCTIONS,
                contact
                    && flags & (d::SANCTIONS | d::EMBARGO) == 0
                    && (senate(punish::SANCTIONS)
                        || (stance > Stance::Treaty && self.asks(d::IMPOSE_SANCTIONS, r, me.id))),
            ),
            (
                d::SANCTIONS_TO_EMBARGO,
                contact
                    && flags & d::EMBARGO == 0
                    && flags & d::SANCTIONS != 0
                    && (senate(punish::EMBARGO)
                        || (stance > Stance::Treaty
                            && self.asks(d::SANCTIONS_TO_EMBARGO, r, me.id))),
            ),
            (
                d::IMPOSE_EMBARGO,
                contact
                    && flags & d::EMBARGO == 0
                    && (senate(punish::EMBARGO)
                        || (stance > Stance::Treaty && self.asks(d::IMPOSE_EMBARGO, r, me.id))),
            ),
            (
                d::END_SANCTIONS,
                relents(d::END_SANCTIONS) && flags & d::EMBARGO == 0 && flags & d::SANCTIONS != 0,
            ),
            // `0x5c89e0` asks within `Increase Sanctions to Embargo`'s
            // bounds.
            (
                d::EASE_EMBARGO,
                relents(d::EASE_EMBARGO) && flags & d::EMBARGO != 0,
            ),
            (
                d::END_EMBARGO,
                relents(d::END_EMBARGO) && flags & d::EMBARGO != 0,
            ),
            (
                d::END_TRIBUTE,
                flags & d::PAYS_TRIBUTE != 0 && self.asks(d::END_TRIBUTE, r, me.id),
            ),
            (
                d::END_THEIR_TRIBUTE,
                flags & d::GETS_TRIBUTE != 0 && self.asks(d::END_THEIR_TRIBUTE, r, me.id),
            ),
            (
                d::END_TRADE_AGREEMENTS,
                !r.trade.is_empty()
                    && (senate(punish::ISOLATION) || self.asks(d::END_TRADE_AGREEMENTS, r, me.id)),
            ),
            (
                d::END_TREATIES,
                has_treaty && (senate(punish::ISOLATION) || self.asks(d::END_TREATIES, r, me.id)),
            ),
            (
                d::DECLARE_WAR,
                theirs.flags & d::DEMANDED != 0
                    || matches!(stance, Stance::Treaty | Stance::Neutral),
            ),
        ];
        for (kind, ok) in checks {
            if !ok {
                continue;
            }
            let v = self.interest(kind, r, me, other, rng);
            if v >= 1 {
                let justified = match kind {
                    d::DECLARE_WAR => theirs.flags & d::DEMANDED != 0,
                    d::END_TRADE_AGREEMENTS | d::END_TREATIES => false,
                    _ => true,
                };
                out.push((kind, v, justified, None));
            }
        }
    }

    /// The trade agreements (`0x5b6070`'s fourth list): economic, then
    /// intelligence, research and open border. When an economic or
    /// research agreement is held, the offer is to improve it, and only
    /// when the new size is more than `ImprovementReq` times the old.
    fn trade(
        &self,
        r: &Relation,
        me: &Party,
        other: &Party,
        rng: &mut GameRng,
        out: &mut Vec<Entry>,
    ) {
        let open = r.contact == 1 && r.stance < Stance::War;
        let held = |k: u8| r.trade.iter().find(|m| m.kind == k);
        for kind in [
            d::ECONOMIC_TRADE,
            d::INTELLIGENCE_TRADE,
            d::RESEARCH_TRADE,
            d::OPEN_BORDER_TRADE,
        ] {
            let ok = match kind {
                d::INTELLIGENCE_TRADE => {
                    r.contact == 1 && r.treaty.is_some() && held(kind).is_none()
                }
                d::OPEN_BORDER_TRADE => {
                    open && held(d::ECONOMIC_TRADE).is_some() && held(kind).is_none()
                }
                _ => open,
            };
            if !ok || !self.asks(kind, r, me.id) {
                continue;
            }
            let mut send = kind;
            if let Some(old) = held(kind) {
                let col = usize::from(kind == d::RESEARCH_TRADE);
                let terms = &self.rules.trade[col];
                let (size, _) = d::trade_size(terms, col == 1, me, other);
                let req = crate::modifiers::fixed_from_f64(terms.improvement_req);
                let bar = (Fixed::from_int(i64::from(old.size)) * req).trunc();
                if i64::from(size) <= bar {
                    continue;
                }
                send = kind + 1;
            }
            let v = self.interest(send, r, me, other.id, rng);
            if v >= 1 {
                out.push((send, v, true, None));
            }
        }
    }
}

/// The original's plain weighted list (`0x620ff0`: `0x4201c0` mode 0, no
/// thresholds, `0x420760`): one roll in `[0, total)`, the entries walked
/// last to first.
pub(crate) fn plain_draw<T: Copy>(list: &[(T, i64)], rng: &mut GameRng) -> Option<T> {
    plain_draw_by(list, |total| rng.range_i64(0, total))
}

/// [`plain_draw`] with a roll in `[0, total)` of the caller's own.
pub(crate) fn plain_draw_by<T: Copy>(
    list: &[(T, i64)],
    roll: impl FnOnce(i64) -> i64,
) -> Option<T> {
    let total: i64 = list.iter().map(|e| e.1.max(0)).sum();
    if total <= 0 {
        return None;
    }
    let roll = roll(total);
    let mut acc = 0;
    for &(t, w) in list.iter().rev() {
        if w <= 0 {
            continue;
        }
        acc += w;
        if roll < acc {
            return Some(t);
        }
    }
    None
}

fn draw(list: &[Entry], rng: &mut GameRng) -> Option<Entry> {
    let entries: Vec<(Entry, i64)> = list.iter().map(|&e| (e, e.1)).collect();
    plain_draw(&entries, rng)
}

/// `0x6210b0`: the message `me` sends `other` this turn, if any. The New
/// Orions send none.
pub fn choose(view: &View, me: &Party, other: &Party, rng: &mut GameRng) -> Option<Choice> {
    if me.id == crate::empire::NEW_ORIONS {
        return None;
    }
    let r = view.diplomacy.relation(me.id, other.id)?;
    let (mine, theirs) = sides(r, me.id);
    let mut lists: [Vec<Entry>; 5] = Default::default();
    // `0x5b6070`: nothing while the other has given up on diplomacy.
    // Its counters space the offers.
    if !theirs.gave_up {
        view.pronouncements(r, me, other.id, rng, &mut lists[0]);
        if lists[0].is_empty() && theirs.proposal_turns[0] > 2 && r.stance == Stance::War {
            for kind in d::CEASE_FIRE..=d::UNCONDITIONAL_SURRENDER {
                if view.asks(kind, r, me.id) {
                    let v = view.interest(kind, r, me, other.id, rng);
                    if v >= 1 {
                        lists[1].push((kind, v, true, None));
                    }
                }
            }
        }
        let mut found = lists.iter().any(|l| !l.is_empty());
        if !found {
            // Not while the other holds a treaty with an empire this one
            // is at war with.
            let mut torn = false;
            if view.wars(me.id) != 0 {
                torn = known_to_both(view.diplomacy, me.id, other.id)
                    .into_iter()
                    .any(|x| {
                        view.stance(me.id, x) == Some(Stance::War)
                            && view.stance(other.id, x) == Some(Stance::Treaty)
                    });
            }
            if two_d10(rng) < i64::from(theirs.proposal_turns[1]) {
                if !torn {
                    let held = r.treaty.as_ref().map(|m| m.kind);
                    let treaties = [
                        (
                            d::NON_AGGRESSION_PACT,
                            r.contact == 1 && r.stance < Stance::War && held.is_none(),
                        ),
                        (22, held == Some(d::NON_AGGRESSION_PACT)),
                        (
                            d::FULL_ALLIANCE,
                            matches!(held, Some(d::NON_AGGRESSION_PACT) | Some(22)),
                        ),
                    ];
                    for (kind, ok) in treaties {
                        if ok && view.asks(kind, r, me.id) {
                            let v = view.interest(kind, r, me, other.id, rng);
                            if v >= 1 {
                                lists[2].push((kind, v, true, None));
                            }
                        }
                    }
                }
                // `0x5c9bb0`: the kind's weight for a full alliance, half of
                // it for a defensive one.
                let mut v = view.lottery(d::FULFILL_OBLIGATION);
                if r.treaty.as_ref().map(|m| m.kind) != Some(d::FULL_ALLIANCE) {
                    v /= 2;
                }
                if v >= 1 {
                    for x in obligations(view.diplomacy, me.id, other.id) {
                        lists[2].push((d::FULFILL_OBLIGATION, v, true, Some(x)));
                    }
                }
                found = torn || !lists[2].is_empty();
            }
        }
        let embargo = |e: EmpireId| {
            r.pronouncements
                .iter()
                .any(|m| m.kind == d::IMPOSE_EMBARGO && m.from == e)
        };
        if !found
            && !embargo(me.id)
            && !embargo(other.id)
            && i64::from(theirs.proposal_turns[2]) > two_d10(rng)
        {
            view.trade(r, me, other, rng, &mut lists[3]);
            found = !lists[3].is_empty();
        }
        // Demands and exchanges. (A gift's interest is always 0, so none
        // comes from here.)
        if !found && i64::from(theirs.proposal_turns[3]) > two_d10(rng) {
            for kind in [d::DEMAND, d::EXCHANGE] {
                let calm = kind == d::DEMAND || r.stance < Stance::War;
                if r.contact != 0 && calm && view.asks(kind, r, me.id) {
                    let v = view.interest(kind, r, me, other.id, rng);
                    if v >= 1 {
                        lists[4].push((kind, v, true, None));
                    }
                }
            }
        }
    }
    // After a demanding answer, perhaps war (`0x6210b0` itself): a roll
    // of 1 to 100, plus 100 when this empire is placed more than twice as
    // high, under 25. At 100 or more it gives a technology instead.
    let mut gift = None;
    if mine.flags & d::DEMANDED != 0 {
        let mut roll = roll100(rng);
        if i64::from(view.place(me.id)) * 2 < i64::from(view.place(other.id)) {
            roll += 100;
        }
        if roll < 25 {
            lists[0].push((d::DECLARE_WAR, 50, true, None));
        } else if roll >= 100 {
            gift = crate::exchange::gift(view.state, me.id, other.id, rng);
            if gift.is_some() {
                lists[0].push((d::GIFT, 50, true, None));
            }
        }
    }
    let list = lists.iter().find(|l| !l.is_empty())?;
    let (kind, _, justified, against) = draw(list, rng)?;
    // War on the New Orions waits for a field of research past level 24
    // (empire slot 329, `0x67d480`).
    let ready = |e: &crate::empire::Empire| e.tech.fields.iter().any(|f| f.level > 24);
    if kind == d::DECLARE_WAR
        && other.id == crate::empire::NEW_ORIONS
        && !view.state.empire(me.id).is_some_and(ready)
    {
        return None;
    }
    let items = match kind {
        d::GIFT => [gift.into_iter().collect(), Vec::new()],
        d::DEMAND => {
            let product = other.gross_product;
            let asks = crate::exchange::demand(view.state, me.id, other.id, product, rng);
            // The original would send a demand for nothing.
            if asks.is_empty() {
                return None;
            }
            [Vec::new(), asks]
        }
        d::EXCHANGE => {
            let band = band(&view.rules.relation_bar, r.relation);
            let percent = view.rules.min_trade.get(band).copied().unwrap_or(0);
            crate::exchange::exchange(view.state, me.id, other.id, percent, rng)?
        }
        _ => Default::default(),
    };
    if kind == mine.last_sent {
        return None;
    }
    let emphasis = rng.range_i64(0, 4) + rng.range_i64(0, 4);
    Some(Choice {
        kind,
        emphasis: emphasis as u8,
        justified,
        items,
        against,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exchange_is_listed_though_its_weight_is_blank() {
        assert_eq!(list_weight(d::EXCHANGE, 0), 1);
        // A mod that fills the cell in is obeyed.
        assert_eq!(list_weight(d::EXCHANGE, 30), 30);
        assert_eq!(list_weight(d::DEMAND, 0), 0);
        assert_eq!(list_weight(d::CEASE_FIRE, 0), 0);
    }

    #[test]
    fn bands_are_found_from_the_bottom() {
        let bars: Vec<i64> = (0..17).map(|i| -200 + i * 25).collect();
        // Bars -200, -175 ... 200: band i runs up to bar i + 1.
        assert_eq!(band(&bars, -300), 0);
        assert_eq!(band(&bars, -175), 0);
        assert_eq!(band(&bars, -174), 1);
        assert_eq!(band(&bars, 0), 7);
        assert_eq!(band(&bars, 1), 8);
        assert_eq!(band(&bars, 200), 15);
        assert_eq!(band(&bars, 500), 16);
    }

    #[test]
    fn allies_are_called_against_enemies_they_do_not_fight() {
        let rules = DiplomacyRules::default();
        let party = |id: u32| Party {
            id: EmpireId(id),
            species: 0,
            government: 0,
            no_slaves: false,
            mods: Default::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: false,
            stars: Default::default(),
        };
        let parties = [party(0), party(1), party(2), party(3)];
        let [me, ally, x, y] = [0, 1, 2, 3].map(EmpireId);
        let mut dip = Diplomacy::default();
        for (i, a) in parties.iter().enumerate() {
            for b in &parties[i + 1..] {
                d::establish(&mut dip, &rules, a, b, 1);
            }
        }
        // `x` attacked this empire; this empire attacked `y`.
        for (from, to) in [(x, me), (me, y)] {
            let r = dip.relation_mut(from, to).unwrap();
            d::start_war(r);
            r.war_declaration = Some(d::Message::new(d::DECLARE_WAR, from, to, 3, true));
        }
        assert!(obligations(&dip, me, ally).is_empty());
        for (kind, enemies) in [
            (d::NON_AGGRESSION_PACT, vec![]),
            (d::DEFENSIVE_ALLIANCE, vec![x]),
            (d::FULL_ALLIANCE, vec![x, y]),
        ] {
            let r = dip.relation_mut(me, ally).unwrap();
            r.treaty = Some(d::Message::new(kind, me, ally, 3, true));
            assert_eq!(obligations(&dip, me, ally), enemies);
        }
        // Not once the ally fights them too.
        d::start_war(dip.relation_mut(ally, x).unwrap());
        assert_eq!(obligations(&dip, me, ally), [y]);
        assert!(obligations(&dip, ally, me).is_empty());
    }

    #[test]
    fn draws_walk_the_list_from_the_end() {
        let list = [(1, 1, true, None), (2, 0, true, None), (3, 3, true, None)];
        let mut seen = [0; 4];
        let mut rng = GameRng::new(7);
        for _ in 0..400 {
            let (k, _, _, _) = draw(&list, &mut rng).unwrap();
            seen[usize::from(k)] += 1;
        }
        assert_eq!(seen[2], 0);
        assert!(seen[3] > seen[1] * 2);
        assert_eq!(draw(&[(1, 0, true, None)], &mut rng), None);
    }
}
