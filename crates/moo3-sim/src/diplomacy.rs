//! Relations between empires: who has met whom, how they feel about each
//! other, and whether they fight. See `docs/reverse-engineering/diplomacy.md`.
//!
//! The original keeps one record (`tCivRelationship`, `0x178` bytes) for
//! each pair of empires that has met, in a map keyed by the two ids, the
//! lower first. The record holds the pair's stance (`+8`), whether they are
//! in contact (`+0xc`), their relation (`+0x10`, -200 to 200) and the base
//! it drifts back to (`+0x12`), and one block for each side's own view of
//! the other (`+0x40` for the lower id, `+0xd0` for the higher).
//!
//! Empires send each other messages ([`Message`]): pronouncements, such
//! as declaring war, and proposals of peace or a treaty, which the other
//! empire answers.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5b5500: A new relations record starts both sides at 1.
// - 0x5bdfe0: A band of the relation one empire has with another, by record or race.
// - 0x5be0b0: A band of the relation one empire has with another, by record or race.
// - 0x5be0f0: A band of the relation one empire has with another, by record or race.
// - 0x4ac0a0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x55b230: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b1be0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b1f60: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b29d0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b2f20: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b2fb0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b3030: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b3580: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b35a0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b35f0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b3780: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b5fb0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b5ff0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b7a70: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b7ae0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5b7ba0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5bce00: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5bd6b0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c0960: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c19e0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c7df0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c85c0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c86b0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c8790: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c88e0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c8990: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c8a30: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c8b30: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c8da0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c8ec0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c91b0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5c97a0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x5ca9e0: Relations, treaties, agreements, sanctions and what each message does to them.
// - 0x6d7920: Relations, treaties, agreements, sanctions and what each message does to them.

use moo3_core::hash::{StableHash, StateHasher};
use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::modifier::{Modifier, Op, Value};
use moo3_data::rules::diplomacy::TradeTerms;
use moo3_data::rules::DiplomacyRules;

use crate::modifiers::{fixed_from_f64, Modifiers, Tag};

/// A pair's stance (`+8`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Stance {
    /// A peace treaty forbids war for a number of turns (state 0).
    EnforcedPeace,
    /// A treaty is in force (state 1).
    Treaty,
    /// They have met and have no treaty (state 2, where every record
    /// starts). Empires in this stance fight when they meet.
    Neutral,
    /// At war (state 3).
    War,
}

impl Stance {
    /// The original's stance number (`+8`).
    pub fn code(self) -> u8 {
        match self {
            Stance::EnforcedPeace => 0,
            Stance::Treaty => 1,
            Stance::Neutral => 2,
            Stance::War => 3,
        }
    }
}

/// One empire's view of the other (`+0x40` or `+0xd0`, `0x90` bytes).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Side {
    /// Casus belli (`+0`): how justified this empire would feel going to
    /// war (low) or making peace (high), -200 to 200.
    pub casus_belli: i32,
    /// Every change to the casus belli is added here too (`+2`).
    pub casus_belli_change: i32,
    /// `BaseCore` modifiers received (`+4`).
    pub base_core: i32,
    /// What the last planet the other empire gave earned it (`+8`,
    /// [`Side::planet_given`]), 0 before any.
    pub planet_goodwill: i32,
    /// Turns since then (`+0xa`); it only counts while `planet_goodwill`
    /// is above 0.
    pub planet_goodwill_turns: i32,
    /// What the two governments think of each other (`+6`): `GovBaseRel`
    /// less the square of the difference in their slavery policy, at most
    /// 40. Set again every turn.
    pub government: i32,
    /// Core reactions (`+0x14` to `+0x1e`): `CRTreaty`, `CRPeaceT`,
    /// `CRTradeM`, `CRExchng`, `CRDipGon`, `CRLarges`. Messages knock them
    /// down; each turn they climb back 10 towards the empire's own
    /// modifier total.
    pub reactions: [i32; 6],
    /// "This means war" count (`+0x2c`), never below 0.
    pub means_war: i32,
    /// The count at which this empire is ready to declare war (`+0x2e`),
    /// from both empires' `MeansWar` modifiers; see [`means_war_limits`].
    pub war_limit: i32,
    /// Set each turn when diplomacy has broken down (`+0x20`): the
    /// `CRDipGon` reaction plus the attitude is below -100.
    pub gave_up: bool,
    /// Flags (`+0x28`): [`DECLARED_WAR`], [`DECLARED_JUSTIFIED_WAR`] and
    /// others. Those above the low four last until the next turn's
    /// orders ([`Diplomacy::start_turn`]); all go when contact is lost.
    pub flags: u32,
    /// Messages from the other empire waiting to be read (`+0x5c`).
    pub inbox: Vec<Message>,
    /// Messages read this turn (`+0x50`), answered by index
    /// ([`Diplomacy::reply`]) and settled after the next orders.
    pub read: Vec<Message>,
    /// What the other empire cost this one this turn (`+0x74` to `+0x8c`).
    pub losses: Losses,
    /// This turn's war losses, weighed (`+0x38`).
    pub war_score: Fixed,
    /// Last turn's (`+0x40`): the side's turn (`0x5b3a20`) keeps the
    /// score here before it weighs this turn's. Nothing found reads it.
    pub last_war_score: Fixed,
    /// Four counters (`+0xc` to `+0x12`), for peace offers, treaties,
    /// trade agreements and exchanges: each goes up every turn, and the
    /// one for the kind this empire last sent goes back to 0 (see
    /// `count_proposals`). The AI reads the other empire's to space its
    /// proposals.
    pub proposal_turns: [i32; 4],
    /// The kind of message this empire last sent the other (`+0x64`) in
    /// the turn just played, 0 for none. The AI does not send the same
    /// kind two turns running.
    pub last_sent: u8,
    /// This empire's border policy towards the other (`+0x30`, order 32):
    /// [`QUIET_FRONT`], [`DEFENSIVE_FRONT`], [`TOTAL_WAR_FRONT`],
    /// [`HOLY_WAR_FRONT`] or [`NO_POLICY`]. A new record starts at a defensive front. The
    /// military AI sets it (`0x6378f0`) and fights by it.
    pub border_policy: u8,
    /// The stance this empire's military last saw with the other (the
    /// military's `+0x1f0` table, order 31), -1 before any. When the
    /// stance changes the border policy starts again from the default.
    pub seen_stance: i8,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            casus_belli: 0,
            casus_belli_change: 0,
            base_core: 0,
            planet_goodwill: 0,
            planet_goodwill_turns: 0,
            government: 0,
            reactions: [0; 6],
            means_war: 0,
            war_limit: 0,
            gave_up: false,
            flags: 0,
            inbox: Vec::new(),
            read: Vec::new(),
            losses: Losses::default(),
            war_score: Fixed::ZERO,
            last_war_score: Fixed::ZERO,
            // `0x5b55ad`: a new record starts with a wait behind it.
            proposal_turns: [5; 4],
            last_sent: 0,
            border_policy: DEFENSIVE_FRONT,
            seen_stance: -1,
        }
    }
}

impl Side {
    /// The other empire gives this one a planet (`0x5b5200`), with this
    /// many people and regions: lasting goodwill of the people per region
    /// plus the regions, less what is left of the last planet's, which
    /// wears off by 1 a turn. So a poor planet soon after a rich one costs
    /// goodwill.
    pub fn planet_given(&mut self, people: Fixed, regions: usize) {
        let n = regions as i64;
        if n == 0 {
            return;
        }
        let worth = (people.div_int(n) + Fixed::from_int(n)).trunc() as i32;
        let left = (self.planet_goodwill - self.planet_goodwill_turns).max(0);
        self.base_core += worth - left;
        self.planet_goodwill = worth;
        self.planet_goodwill_turns = 0;
    }

    /// The other empire gives this one a technology (`0x5b5320`), whose
    /// first requirement is this many levels above this empire's field:
    /// lasting goodwill of 2 a level, or 1 when it is not above.
    pub fn technology_given(&mut self, short: i32) {
        self.base_core += if short > 0 { 2 * short } else { 1 };
    }
}

/// [`Side::border_policy`]: a quiet front.
pub const QUIET_FRONT: u8 = 0;
/// [`Side::border_policy`]: a defensive front.
pub const DEFENSIVE_FRONT: u8 = 1;
/// [`Side::border_policy`]: total war.
pub const TOTAL_WAR_FRONT: u8 = 2;
/// [`Side::border_policy`]: a holy war (`MilitaryAI.txt` `AdvantageNeeded`
/// names it), one above total war. Only a computer empire at war gets
/// there ([`crate::military_ai::border_policy`]).
pub const HOLY_WAR_FRONT: u8 = 3;
/// [`Side::border_policy`]: none (`0x5be080` without a record).
pub const NO_POLICY: u8 = 4;

/// War losses one empire suffered from another in a turn (`+0x74` to
/// `+0x8c`), counted from the start of the turn (step 4, `0x5b4b00`) and
/// weighed in the diplomacy step by `WarLossValues`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Losses {
    /// `Troops` (`+0x74`): space combat puts each battle's lost hull
    /// points / 100 here (`0x468970`).
    pub troops: i32,
    /// `Hull Size` (`+0x78`): planetary bases, buildings, areas and ground
    /// units lost.
    pub hulls: i32,
    /// `Population` (`+0x80`): people killed by bombardment or with their
    /// planet.
    pub population: Fixed,
    /// `Univalue` (`+0x88`): the value of planets lost.
    pub planet_value: i32,
    /// `Planets` (`+0x8c`): planets lost.
    pub planets: i32,
}

/// [`Side::flags`]: this empire has sanctions on the other.
pub const SANCTIONS: u32 = 1;
/// [`Side::flags`]: this empire has an embargo on the other.
pub const EMBARGO: u32 = 2;
/// [`Side::flags`]: this empire pays the other tribute.
pub const PAYS_TRIBUTE: u32 = 4;
/// [`Side::flags`]: this empire receives tribute from the other.
pub const GETS_TRIBUTE: u32 = 8;
/// [`Side::flags`]: this empire declared war without cause; `OathBreaker`
/// `Standard` applies to it, in the turn the declaration is read.
pub const DECLARED_WAR: u32 = 0x20;
/// [`Side::flags`]: this empire declared war with cause; `OathBreaker`
/// `Justified` applies to it, in the turn the declaration is read.
pub const DECLARED_JUSTIFIED_WAR: u32 = 0x10;

/// [`Side::flags`]: the other empire answered with a demand, or sent a
/// threat. A war between the two is justified for it the turn after.
pub const DEMANDED: u32 = 0x400;

/// `ForeignRelations` rows.
pub const ATTABOY: u8 = 1;
pub const WARNING: u8 = 2;
pub const THREAT: u8 = 3;
pub const END_THEIR_TRIBUTE: u8 = 4;
pub const END_TRIBUTE: u8 = 5;
pub const IMPOSE_SANCTIONS: u8 = 6;
pub const SANCTIONS_TO_EMBARGO: u8 = 7;
pub const IMPOSE_EMBARGO: u8 = 8;
pub const END_TRADE_AGREEMENTS: u8 = 9;
pub const END_TREATIES: u8 = 10;
pub const END_EMBARGO: u8 = 11;
pub const EASE_EMBARGO: u8 = 12;
pub const END_SANCTIONS: u8 = 13;
pub const DECLARE_WAR: u8 = 14;
pub const PAY_TRIBUTE: u8 = 15;
pub const CEASE_FIRE: u8 = 16;
pub const CONDITIONAL_SURRENDER: u8 = 19;
pub const UNCONDITIONAL_SURRENDER: u8 = 20;
pub const NON_AGGRESSION_PACT: u8 = 21;
pub const DEFENSIVE_ALLIANCE: u8 = 22;
pub const FULL_ALLIANCE: u8 = 23;
/// `Fullfill Full Obligation`: asks an ally to join a war
/// ([`Message::against`]).
pub const FULFILL_OBLIGATION: u8 = 24;
pub const ECONOMIC_TRADE: u8 = 25;
pub const IMPROVE_ECONOMIC_TRADE: u8 = 26;
pub const INTELLIGENCE_TRADE: u8 = 27;
pub const OPEN_BORDER_TRADE: u8 = 28;
pub const RESEARCH_TRADE: u8 = 29;
pub const IMPROVE_RESEARCH_TRADE: u8 = 30;
/// `Gift`, `Demand` and `Exhange Items`, which carry items
/// ([`crate::exchange`]).
pub const GIFT: u8 = 31;
pub const DEMAND: u8 = 32;
pub const EXCHANGE: u8 = 33;

/// Whether a message of this kind can be sent by itself: `Attaboy`,
/// `Warning`, `Threat`, `Declare War`, the peace offers (`Cease Fire` to `Unconditional
/// Surrender`) and the treaties (`Non-Aggression Pact` to `Full
/// Alliance`).
pub fn can_send(kind: u8) -> bool {
    matches!(kind, ATTABOY | WARNING | THREAT | DECLARE_WAR | PAY_TRIBUTE)
        || (END_THEIR_TRIBUTE..=END_SANCTIONS).contains(&kind)
        || is_peace(kind)
        || is_treaty(kind)
        || is_trade(kind)
}

/// Trade agreements, `TA: Economic` to `Improve TA: Research`.
pub fn is_trade(kind: u8) -> bool {
    (ECONOMIC_TRADE..=IMPROVE_RESEARCH_TRADE).contains(&kind)
}

/// The `TradeAgreementValues` column of a sized agreement: economic (0)
/// or research (1).
pub fn trade_column(kind: u8) -> Option<usize> {
    match kind {
        ECONOMIC_TRADE | IMPROVE_ECONOMIC_TRADE => Some(0),
        RESEARCH_TRADE | IMPROVE_RESEARCH_TRADE => Some(1),
        _ => None,
    }
}

/// `Cease Fire` to `Unconditional Surrender`.
pub fn is_peace(kind: u8) -> bool {
    (CEASE_FIRE..=UNCONDITIONAL_SURRENDER).contains(&kind)
}

/// `Non-Aggression Pact`, `Def Alliance`, `Full Alliance`.
pub fn is_treaty(kind: u8) -> bool {
    (NON_AGGRESSION_PACT..=FULL_ALLIANCE).contains(&kind)
}

/// Kinds whose turn pays tribute ([`Message::tribute`]): `Pay Tribute`
/// and the two surrenders, which carry one.
pub fn pays_tribute(kind: u8) -> bool {
    matches!(
        kind,
        PAY_TRIBUTE | CONDITIONAL_SURRENDER | UNCONDITIONAL_SURRENDER
    )
}

/// The tribute an accepted surrender carries (its slot 4, `0x5c9630` and
/// `0x5c97d0`, when its receiver reads it accepted): the sender pays its
/// taxes (slot 33) times 2 to 6, over 200, for a conditional surrender,
/// or times 3 to 7, over 100, for an unconditional one, drawn from `rng`
/// (the original's game stream, `[0x9d8d94] + 0xb0`). Other kinds carry
/// none.
pub fn surrender_tribute(kind: u8, taxes: i64, rng: &mut GameRng) -> i64 {
    // The original works in 32 bits.
    let taxes = i64::from(taxes as i32);
    match kind {
        CONDITIONAL_SURRENDER => taxes * rng.range_i64(2, 7) / 200,
        UNCONDITIONAL_SURRENDER => taxes * rng.range_i64(3, 8) / 100,
        _ => 0,
    }
}

/// A pronouncement, `Attaboy` to `Pay Tribute`: it needs no answer.
pub fn is_pronouncement(kind: u8) -> bool {
    (1..CEASE_FIRE).contains(&kind)
}

/// Whether this kind of message takes answers, a counter-offer among them:
/// a proposal, a demand and a gift, whose answer changes nothing it gives.
pub fn can_counter(kind: u8) -> bool {
    !is_pronouncement(kind)
}

/// A message's status (`+0x10`).
pub mod status {
    pub const REFUSED: u8 = 0;
    pub const NO_ANSWER: u8 = 1;
    pub const STALL: u8 = 2;
    pub const COUNTER: u8 = 3;
    pub const ACCEPTED: u8 = 4;
    /// A pronouncement once read.
    pub const DONE: u8 = 6;
    /// Every message until it is answered (or, a pronouncement, read): `0x5b5920` makes them so. Anything above 6 counts as no
    /// answer when replies are settled.
    pub const NEW: u8 = 8;
}

/// A message from one empire to another (`tDiplomaticMessage` and its
/// subclasses): a `ForeignRelations` row, how strongly it is put, and for
/// a declaration of war whether the sender had cause (`+0x4c`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Message {
    pub kind: u8,
    pub from: EmpireId,
    pub to: EmpireId,
    /// `EmphasisModifiers` row (`+4`), `Beg` 0 to `Demand` 6; 3 (`State`)
    /// by default.
    pub emphasis: u8,
    pub justified: bool,
    /// [`status`] (`+0x10`).
    pub status: u8,
    /// The emphasis of the answer (`+0x14`), 7 before one.
    pub reply_emphasis: u8,
    /// The rolled `OfferMods`, `ReceiveMods`, `AcceptMods` and
    /// `OngoingMods` (`+0x18` to `+0x3c`), rolled as the message is made
    /// ([`Message::roll_lists`]).
    pub mods: Vec<Vec<Rolled>>,
    /// A trade agreement's size (`+0x4c`), see [`trade_size`].
    pub size: u32,
    /// How much of its size a trade agreement pays (`+0x50`), -1 to 1.
    pub value: Fixed,
    /// What the sender gives and what the receiver gives (`+0x4c`,
    /// `+0x58`), in a gift, a demand or an exchange.
    pub items: [Vec<crate::exchange::Item>; 2],
    /// What the receiver wants from the sender besides, when it answered
    /// with a counter-offer (`tCounterOffer`, `+0x48`).
    pub counter: Vec<crate::exchange::Item>,
    /// The enemy an ally is asked to fight (`+0x4c` of `Fullfill Full
    /// Obligation`).
    pub against: Option<EmpireId>,
    /// AU a turn of tribute the sender pays the receiver: a `Pay
    /// Tribute`'s amount (`+0x50`), or the tribute an accepted surrender
    /// carries (`+0x4c`, made by its slot 4: [`surrender_tribute`]). Each
    /// turn it is kept, it adds to the payer's tribute paid and the
    /// receiver's tribute received ([`Gain`]).
    pub tribute: i64,
}

impl Message {
    /// A new message as an order sends it.
    pub fn new(kind: u8, from: EmpireId, to: EmpireId, emphasis: u8, justified: bool) -> Self {
        Message {
            kind,
            from,
            to,
            emphasis,
            justified,
            status: status::NEW,
            reply_emphasis: 7,
            mods: Vec::new(),
            size: 0,
            value: Fixed::ZERO,
            items: Default::default(),
            counter: Vec::new(),
            against: None,
            tribute: 0,
        }
    }

    /// Roll its four lists, once: the original does it as it makes a
    /// message (slot 0, `0x5b5f20`). `Increase Sanctions to Embargo` is made
    /// as an `Impose Embargo` and becomes itself once rolled (`0x5b6346`,
    /// `0x5c7f84`), so it has that row's modifiers. The shipped rows differ:
    /// -70 on each core reaction, not -30.
    pub(crate) fn roll_lists(&mut self, rules: &DiplomacyRules, rng: &mut GameRng) {
        let row = match self.kind {
            SANCTIONS_TO_EMBARGO if !rules.raised_sanctions_own_row => IMPOSE_EMBARGO,
            kind => kind,
        };
        let Some(kind) = rules.messages.get(usize::from(row)) else {
            return;
        };
        if self.mods.is_empty() {
            let lists = [&kind.offer, &kind.receive, &kind.accept, &kind.ongoing];
            let rolled = lists.map(|list| list.iter().map(|x| roll(x, rng)).collect());
            self.mods = rolled.into();
        }
    }

    fn list(&self, i: usize) -> &[Rolled] {
        self.mods.get(i).map_or(&[], Vec::as_slice)
    }

    /// Whether it imposes or raises sanctions or an embargo.
    fn punishes(&self) -> bool {
        (IMPOSE_SANCTIONS..=IMPOSE_EMBARGO).contains(&self.kind)
    }

    /// Slot 19: whether the message lapses once read rather than staying
    /// in force: `Attaboy`, `Warning`, `Threat` and the like.
    fn lapses(&self) -> bool {
        matches!(self.kind, 1..=5 | 9 | 10 | EASE_EMBARGO)
    }
}

/// Core reaction tags, in [`Side::reactions`] order.
pub const REACTIONS: [&str; 6] = [
    "CRTreaty", "CRPeaceT", "CRTradeM", "CRExchng", "CRDipGon", "CRLarges",
];

/// The record for one pair of empires.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Relation {
    /// The lower id first (`+4`, `+5`).
    pub empires: (EmpireId, EmpireId),
    pub stance: Stance,
    /// Contact level (`+0xc`); 0 when they have lost contact.
    pub contact: u8,
    /// Relation (`+0x10`), -200 (feud) to 200 (solidarity).
    pub relation: i32,
    /// What the relation drifts to (`+0x12`).
    pub base: i32,
    /// Every change to the relation is added here too (`+0x14`).
    pub change: i32,
    /// Turns at war since the last act of war (`+0x16`); after a war
    /// lapses, a countdown.
    pub war_turns: i32,
    /// Turns of enforced peace left (`+0x18`).
    pub peace_turns: i32,
    /// The lower id's view, then the higher's.
    pub sides: [Side; 2],
    /// The declaration of war in force (`+0x1c`).
    pub war_declaration: Option<Message>,
    /// The last peace agreed (`+0x2c`): cease fire to surrender.
    pub peace: Option<Message>,
    /// The treaty in force (`+0x30`): non-aggression pact or alliance.
    pub treaty: Option<Message>,
    /// Pronouncements in force (`+0x24`), such as sanctions.
    pub pronouncements: Vec<Message>,
    /// Trade agreements (`+0x38`).
    pub trade: Vec<Message>,
    /// What trade agreements pay this turn (`+0x170`): 1 at the start of
    /// each turn, times every `TradeAmt *=` that reaches the relation
    /// (sanctions and embargoes carry them).
    pub trade_mult: Fixed,
}

impl Relation {
    /// What is left of the trade between the two empires in version 1.3, of their
    /// spaceports and of their economic agreement alike: 1, times the `TradeAmt *=` of
    /// everything in force between them.
    ///
    /// Each empire's sanctions or embargo count once, as its flags say. In the original
    /// one raised from sanctions counts twice, and goes on after it has ended, for the
    /// message that raised it stays. An open border counts while there is an economic agreement,
    /// whichever is older.
    pub fn trade_share(&self) -> Fixed {
        if self.contact == 0 {
            return Fixed::ONE;
        }
        let held = [&self.war_declaration, &self.peace, &self.treaty];
        let held = held.into_iter().flatten().filter(|m| !m.lapses());
        let punishes = |m: &&Message| m.punishes() && self.in_force(m);
        let punishments = self.pronouncements.iter().filter(punishes);
        let economic = self.trade.iter().any(|m| m.kind == ECONOMIC_TRADE);
        let agreed = self.trade.iter().filter(|m| match m.kind {
            OPEN_BORDER_TRADE => economic,
            kind => kind != INTELLIGENCE_TRADE,
        });
        held.chain(punishments)
            .chain(agreed)
            .flat_map(|m| m.list(3))
            .filter(|x| x.tag == Tag::new("TradeAmt") && x.op == Op::Mul)
            .fold(Fixed::ONE, |share, x| share * x.value)
    }

    /// Whether a kept pronouncement still does anything in version 1.3. Sanctions and
    /// embargoes do as long as their sender's flags say so, its newest only, and the message
    /// that raised sanctions to an embargo leaves it to the embargo it made.
    fn in_force(&self, m: &Message) -> bool {
        let Some(kind) = self.punishment(m.from).filter(|_| m.punishes()) else {
            return !m.punishes();
        };
        let mut all = self.pronouncements.iter().rev();
        let newest = all.find(|x| x.kind == kind && x.from == m.from);
        newest.is_some_and(|x| std::ptr::eq(x, m))
    }

    /// The pronouncement by which `empire` punishes the other now, as its flags say:
    /// [`IMPOSE_EMBARGO`], [`IMPOSE_SANCTIONS`] or none.
    pub fn punishment(&self, empire: EmpireId) -> Option<u8> {
        let flags = self.side(empire)?.flags;
        if flags & EMBARGO != 0 {
            Some(IMPOSE_EMBARGO)
        } else if flags & SANCTIONS != 0 {
            Some(IMPOSE_SANCTIONS)
        } else {
            None
        }
    }

    /// The view of `empire`, to change.
    pub fn side_mut(&mut self, empire: EmpireId) -> Option<&mut Side> {
        if empire == self.empires.0 {
            Some(&mut self.sides[0])
        } else if empire == self.empires.1 {
            Some(&mut self.sides[1])
        } else {
            None
        }
    }

    /// The other empire of the pair, if `empire` is one of them.
    pub fn other(&self, empire: EmpireId) -> Option<EmpireId> {
        if empire == self.empires.0 {
            Some(self.empires.1)
        } else if empire == self.empires.1 {
            Some(self.empires.0)
        } else {
            None
        }
    }

    /// The view of `empire`, if it is one of the pair.
    pub fn side(&self, empire: EmpireId) -> Option<&Side> {
        if empire == self.empires.0 {
            Some(&self.sides[0])
        } else if empire == self.empires.1 {
            Some(&self.sides[1])
        } else {
            None
        }
    }

    /// How warmly `empire` regards the other (`0x5c7d70`): (relation +
    /// casus belli) / 4, plus `BaseCore` up to 60, plus the governments'
    /// view.
    pub fn attitude(&self, empire: EmpireId) -> i32 {
        let Some(s) = self.side(empire) else {
            return 0;
        };
        (self.relation + s.casus_belli) / 4 + s.base_core.min(60) + s.government
    }
}

/// Every relation and who has seen whom.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Diplomacy {
    /// Sorted by the pair, as the original's map is.
    pub relations: Vec<Relation>,
    /// Empires each empire has seen (empire `+0x6b4`, one bit per id),
    /// indexed by empire id. Never cleared during a game.
    pub seen: Vec<u32>,
    /// Situation reports raised by the relations' turns, for the state
    /// to take; not hashed.
    pub reports: Vec<crate::reports::Report>,
    /// Each empire's war counters (empire slot 308: `+0x5c8`, `+0x5cc`,
    /// `+0x5d0`), by empire id: relations at war, empires embargoing it
    /// and empires sanctioning it, counted by each relation's turn in
    /// contact ([`count_wars`]) and cleared by the empire's slot 9 after
    /// the computer players' orders ([`Diplomacy::clear_counters`]).
    pub counters: Vec<[i32; 3]>,
    /// Pairs whose intelligence agreement had its turn, sender first, in
    /// order, for the state to take ([`crate::fog::Fog::share`]); not
    /// hashed.
    pub sharing: Vec<(EmpireId, EmpireId)>,
}

/// The war counters' places in [`Diplomacy::counters`].
pub mod counter {
    pub const WARS: usize = 0;
    pub const EMBARGOED: usize = 1;
    pub const SANCTIONED: usize = 2;
}

fn key(a: EmpireId, b: EmpireId) -> (EmpireId, EmpireId) {
    if a.0 < b.0 {
        (a, b)
    } else {
        (b, a)
    }
}

impl Diplomacy {
    /// Nothing is left of `id` (`0x5c0670`): its relations, and every
    /// message about it. Its successor in the slot has met nobody.
    pub fn forget(&mut self, id: EmpireId) {
        let i = id.0 as usize;
        self.relations.retain(|r| r.other(id).is_none());
        let about = |m: &Message| m.against == Some(id);
        for r in &mut self.relations {
            r.pronouncements.retain(|m| !about(m));
            r.trade.retain(|m| !about(m));
        }
        if let Some(s) = self.seen.get_mut(i) {
            *s = 0;
        }
        for s in &mut self.seen {
            *s &= !(1u32 << id.0);
        }
        if let Some(c) = self.counters.get_mut(i) {
            *c = [0; 3];
        }
        self.sharing.retain(|&(a, b)| a != id && b != id);
    }

    /// Every relation's trade multiplier goes back to 1, before the orders
    /// (`0x5bebf0`, step 4 of the turn). Planets trade before the
    /// relations' turns, so sanctions, embargoes and open borders never
    /// reach their trade. In version 1.3 planets ask [`Relation::trade_share`] instead.
    pub fn reset_trade(&mut self) {
        for r in &mut self.relations {
            r.trade_mult = Fixed::ONE;
        }
    }

    /// Empire slot 309 (`0x67de80`): the number of wars its relations'
    /// last turns counted (`+0x5c8`), not the relations at war now.
    pub fn wars(&self, e: EmpireId) -> i64 {
        self.counters
            .get(e.0 as usize)
            .map_or(0, |c| i64::from(c[counter::WARS]))
    }

    /// Empire slot 9 (`0x672960`) clears the war counters.
    pub fn clear_counters(&mut self) {
        self.counters.fill([0; 3]);
    }

    /// Step 4 of the turn, after the computers have chosen and before any
    /// order is carried out: the kind each side last sent is forgotten
    /// (`0x5b4b06`), and as the original builds every relation again from
    /// its snapshot, only the low four flags are left (`0x5b54f3`).
    pub fn start_turn(&mut self) {
        for s in self.relations.iter_mut().flat_map(|r| &mut r.sides) {
            s.last_sent = 0;
            s.flags &= SANCTIONS | EMBARGO | PAYS_TRIBUTE | GETS_TRIBUTE;
        }
    }

    /// Empire slot 308 (`0x67d2b0`): one more war, embargo or sanctions.
    fn count(&mut self, e: EmpireId, add: [bool; 3]) {
        let i = e.0 as usize;
        if self.counters.len() <= i {
            self.counters.resize(i + 1, [0; 3]);
        }
        for (c, a) in self.counters[i].iter_mut().zip(add) {
            *c += i32::from(a);
        }
    }

    /// The record for `a` and `b` (`0x5b36a0`).
    pub fn relation(&self, a: EmpireId, b: EmpireId) -> Option<&Relation> {
        let k = key(a, b);
        self.relations
            .binary_search_by_key(&k, |r| r.empires)
            .ok()
            .map(|i| &self.relations[i])
    }

    pub fn relation_mut(&mut self, a: EmpireId, b: EmpireId) -> Option<&mut Relation> {
        let k = key(a, b);
        self.relations
            .binary_search_by_key(&k, |r| r.empires)
            .ok()
            .map(|i| &mut self.relations[i])
    }

    /// `0x5be180`: whether two empires fight when they meet. Never with
    /// itself; always with an empire it has no record with; otherwise
    /// unless they are in enforced peace or a treaty is in force.
    pub fn hostile(&self, a: EmpireId, b: EmpireId) -> bool {
        if a == b {
            return false;
        }
        match self.relation(a, b) {
            None => true,
            Some(r) => match r.stance {
                Stance::EnforcedPeace => false,
                Stance::Treaty => r.treaty.is_none(),
                Stance::Neutral | Stance::War => true,
            },
        }
    }

    /// `0x5be1d0`: whether a treaty is in force between two empires (or
    /// they are one).
    pub fn in_treaty(&self, a: EmpireId, b: EmpireId) -> bool {
        a == b
            || self
                .relation(a, b)
                .is_some_and(|r| r.stance == Stance::Treaty && r.treaty.is_some())
    }

    /// `0x5be220`: whether two empires that have met are in a defensive or
    /// full alliance.
    pub fn allied(&self, a: EmpireId, b: EmpireId) -> bool {
        self.relation(a, b).is_some_and(|r| {
            r.contact != 0
                && r.treaty
                    .as_ref()
                    .is_some_and(|t| matches!(t.kind, DEFENSIVE_ALLIANCE | FULL_ALLIANCE))
        })
    }

    /// Send a message (order 90): it waits in the receiver's view of the
    /// sender until the receiver's next turn. The two must have met.
    pub fn send(&mut self, message: Message) -> Result<(), String> {
        if message.from == message.to {
            return Err("an empire cannot send itself a message".into());
        }
        let r = self.relation_mut(message.from, message.to).ok_or_else(|| {
            format!(
                "empire {} has not met empire {}",
                message.from.0, message.to.0
            )
        })?;
        let i = usize::from(message.to != r.empires.0);
        r.sides[1 - i].last_sent = message.kind;
        r.sides[i].inbox.push(message);
        Ok(())
    }

    /// Answer a message `me` read this turn from `other` (order 88): set
    /// its status and the emphasis of the answer. It takes effect after
    /// the next orders ([`settle_replies`]).
    pub fn reply(
        &mut self,
        me: EmpireId,
        other: EmpireId,
        index: usize,
        status: u8,
        emphasis: u8,
    ) -> Result<(), String> {
        let r = self
            .relation_mut(me, other)
            .ok_or_else(|| format!("empire {} has not met empire {}", me.0, other.0))?;
        let i = usize::from(me != r.empires.0);
        let m = r.sides[i]
            .read
            .get_mut(index)
            .filter(|m| m.from == other || !m.counter.is_empty())
            .ok_or_else(|| format!("no message {index} from empire {}", other.0))?;
        // Answered otherwise in the same turn, a counter-offer is off.
        if m.from == other && m.status == status::COUNTER {
            m.counter.clear();
        }
        m.status = status;
        m.reply_emphasis = emphasis;
        Ok(())
    }

    /// Empire `me` answers message `index` of those it read from `other`
    /// with a counter-offer (order 89): it wants `counter` besides.
    pub fn counter(
        &mut self,
        (me, other): (EmpireId, EmpireId),
        index: usize,
        emphasis: u8,
        counter: Vec<crate::exchange::Item>,
    ) -> Result<(), String> {
        let m = self
            .relation_mut(me, other)
            .and_then(|r| r.side_mut(me))
            .and_then(|s| s.read.get_mut(index))
            .filter(|m| m.from == other && can_counter(m.kind))
            .ok_or_else(|| format!("no proposal {index} from empire {}", other.0))?;
        m.status = status::COUNTER;
        m.reply_emphasis = emphasis;
        m.counter = counter;
        Ok(())
    }

    /// `victim` lost something to `by` (`0x5becb0`, `0x5bed00`): added to
    /// the victim's view of `by`, when they have met.
    pub fn record_loss(&mut self, victim: EmpireId, by: EmpireId, add: impl FnOnce(&mut Losses)) {
        if let Some(s) = self
            .relation_mut(victim, by)
            .and_then(|r| r.side_mut(victim))
        {
            add(&mut s.losses);
        }
    }

    /// The results of the turn's battles (`0x468970`, from `0x469310`): every
    /// empire of one side against every one of the other starts the count of
    /// turns without an act of war again (`0x5bec80`, `0x5b3490`), whatever
    /// the stance and whoever won, a battle called off too. So a war does not
    /// lapse while it is fought. Nothing else about a relation changes here:
    /// no attack declares war or breaks an agreement.
    pub fn note_battles(&mut self, battles: &[crate::battle::BattleRecord]) {
        for b in battles {
            let side = |i: usize| {
                std::iter::once(b.empires[i]).chain(b.allies[i].iter().map(|a| a.empire))
            };
            for x in side(0) {
                for y in side(1) {
                    if let Some(r) = self.relation_mut(x, y) {
                        r.war_turns = 0;
                    }
                }
            }
        }
    }

    /// Whether `a` saw `b` on the last turn played ([`mark_seen`]).
    pub fn has_seen(&self, a: EmpireId, b: EmpireId) -> bool {
        self.seen
            .get(a.0 as usize)
            .is_some_and(|m| b.0 < 32 && m & (1 << b.0) != 0)
    }

    fn mark_seen(&mut self, a: EmpireId, b: EmpireId) {
        let i = a.0 as usize;
        if b.0 >= 32 || i >= 32 {
            return;
        }
        if self.seen.len() <= i {
            self.seen.resize(i + 1, 0);
        }
        self.seen[i] |= 1 << b.0;
    }
}

impl StableHash for Side {
    fn stable_hash(&self, h: &mut StateHasher) {
        for v in [
            self.casus_belli,
            self.casus_belli_change,
            self.base_core,
            self.planet_goodwill,
            self.planet_goodwill_turns,
            self.government,
        ]
        .iter()
        .chain(&self.reactions)
        .chain(&[self.means_war, self.war_limit])
        {
            h.i64(i64::from(*v));
        }
        h.bool(self.gave_up);
        h.u32(self.flags);
        h.value(&self.inbox);
        h.value(&self.read);
        let l = &self.losses;
        h.i64(i64::from(l.troops));
        h.i64(i64::from(l.hulls));
        h.i64(l.population.raw());
        h.i64(i64::from(l.planet_value));
        h.i64(i64::from(l.planets));
        h.i64(self.war_score.raw());
        h.i64(self.last_war_score.raw());
        for v in self.proposal_turns {
            h.i64(i64::from(v));
        }
        h.u8(self.last_sent);
        h.u8(self.border_policy);
        h.i64(i64::from(self.seen_stance));
    }
}

impl StableHash for Rolled {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.bytes(&self.tag.0);
        h.u8(self.op as u8);
        h.i64(self.value.raw());
    }
}

impl StableHash for Message {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.kind);
        h.value(&self.from);
        h.value(&self.to);
        h.u8(self.emphasis);
        h.bool(self.justified);
        h.u8(self.status);
        h.u8(self.reply_emphasis);
        h.u64(self.mods.len() as u64);
        for l in &self.mods {
            h.value(l);
        }
        h.u32(self.size);
        h.i64(self.value.raw());
        if let Some(e) = &self.against {
            h.u8(0x45);
            h.value(e);
        }
        // Only tribute is hashed, so games without it hash as before.
        if self.tribute != 0 {
            h.u8(0x54);
            h.i64(self.tribute);
        }
        let counter = std::slice::from_ref(&self.counter);
        for (tag, lists) in [(0x49, &self.items[..]), (0x43, counter)] {
            if lists.iter().all(|l| l.is_empty()) {
                continue;
            }
            h.u8(tag);
            for list in lists {
                h.u64(list.len() as u64);
                for i in list {
                    match i.goods {
                        crate::exchange::Goods::Tech(app) => h.u32(u32::from(app)),
                        crate::exchange::Goods::Planet { star, orbit } => {
                            h.u32(1 << 31 | u32::from(orbit));
                            h.u32(star.0);
                        }
                        crate::exchange::Goods::Promise { kind, against } => {
                            h.u32(1 << 30 | u32::from(kind));
                            h.u32(against.map_or(u32::MAX, |e| e.0));
                        }
                    }
                    h.i64(i64::from(i.worth[0]));
                    h.i64(i64::from(i.worth[1]));
                }
            }
        }
    }
}

impl StableHash for Relation {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.empires.0);
        h.value(&self.empires.1);
        h.u8(self.stance.code());
        h.u8(self.contact);
        for v in [
            self.relation,
            self.base,
            self.change,
            self.war_turns,
            self.peace_turns,
        ] {
            h.i64(i64::from(v));
        }
        h.value(&self.sides[0]);
        h.value(&self.sides[1]);
        for m in [&self.war_declaration, &self.peace, &self.treaty] {
            match m {
                Some(m) => {
                    h.bool(true);
                    h.value(m);
                }
                None => h.bool(false),
            }
        }
        h.value(&self.pronouncements);
        h.value(&self.trade);
        h.i64(self.trade_mult.raw());
    }
}

impl StableHash for Diplomacy {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.relations);
        h.u64(self.seen.len() as u64);
        for m in &self.seen {
            h.u32(*m);
        }
        h.u64(self.counters.len() as u64);
        for c in self.counters.iter().flatten() {
            h.i64(i64::from(*c));
        }
    }
}

/// What the diplomacy code needs to know about one empire.
#[derive(Debug, Clone)]
pub struct Party {
    pub id: EmpireId,
    /// Species family (empire `+0x80`), the `SpeciesBaseRel` index.
    pub species: usize,
    /// Government (`+0x90`).
    pub government: usize,
    /// Whether the empire bans slavery (`+0x1fc`): set at game start when
    /// its species and government allow no slaves.
    pub no_slaves: bool,
    /// The empire's modifiers (race and technologies).
    pub mods: Modifiers,
    /// Gross product (`+0x34`, slot 37): its planets' summed.
    pub gross_product: i64,
    /// Research points (`+0x110`, slot 207).
    pub research: i64,
    /// Taxes this turn (`+0x30`, slot 33), which a surrender's tribute
    /// is reckoned from.
    pub taxes: i64,
    /// Government series (slot 97): 0 Unique, 1 Absolutist, 2
    /// Representative, 3 Collectivist.
    pub series: u8,
    /// Whether it has a seat in the Orion Senate (`0x5c0c40` above -1).
    pub member: bool,
    /// The stars a trade agreement's size counts.
    pub stars: crate::trade_stars::TradeStars,
}

fn tag_total(mods: &Modifiers, tag: &str) -> i32 {
    mods.add(Tag::new(tag)).trunc() as i32
}

/// `0x5b1da0`, the governments' part: `GovBaseRel` for the two
/// governments (the lower id's government picks the column) less the
/// square of the difference in slavery policy, at most 40.
pub fn government_relation(rules: &DiplomacyRules, lo: &Party, hi: &Party) -> i32 {
    let g = rules
        .government
        .get(lo.government)
        .and_then(|c| c.get(hi.government))
        .copied()
        .unwrap_or(0) as i32;
    let d = i32::from(lo.no_slaves) - i32::from(hi.no_slaves);
    (g - d * d).min(40)
}

/// `0x5b1da0`, the war limits: both empires' `MeansWar` modifiers
/// together; the lower id's limit is that sum held to 1 to 8, the
/// higher's is the plain sum (the original sums the same list twice and
/// only clamps the first).
pub fn means_war_limits(lo: &Party, hi: &Party) -> (i32, i32) {
    let sum = tag_total(&lo.mods, "MeansWar") + tag_total(&hi.mods, "MeansWar");
    (sum.clamp(1, 8), sum)
}

fn set_government(r: &mut Relation, rules: &DiplomacyRules, lo: &Party, hi: &Party) {
    let g = government_relation(rules, lo, hi);
    let (a, b) = means_war_limits(lo, hi);
    r.sides[0].government = g;
    r.sides[1].government = g;
    r.sides[0].war_limit = a;
    r.sides[1].war_limit = b;
}

/// A new record (`0x5b14f0`): base relation from `SpeciesBaseRel` (the
/// lower id's species picks the column) plus both empires' `BaseRel`
/// modifiers; the relation starts there; each side's core reactions are
/// its own empire's modifier totals.
pub fn new_relation(rules: &DiplomacyRules, lo: &Party, hi: &Party, contact: u8) -> Relation {
    let species = rules
        .species
        .get(lo.species)
        .and_then(|c| c.get(hi.species))
        .copied()
        .unwrap_or(0) as i32;
    let base = species + tag_total(&lo.mods, "BaseRel") + tag_total(&hi.mods, "BaseRel");
    let mut r = Relation {
        empires: (lo.id, hi.id),
        stance: Stance::Neutral,
        contact,
        relation: base,
        base,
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
    };
    set_government(&mut r, rules, lo, hi);
    for (side, party) in r.sides.iter_mut().zip([lo, hi]) {
        for (v, tag) in side.reactions.iter_mut().zip(REACTIONS) {
            *v = tag_total(&party.mods, tag);
        }
    }
    r
}

/// Which empires own a planet at each star, one bit an empire (star slot 29
/// and system slot 75). People on a planet nobody owns do not count.
pub(crate) fn owners(galaxy: &crate::galaxy::Galaxy) -> Vec<u32> {
    let mut owners = vec![0; galaxy.stars.len()];
    for (mask, sys) in owners.iter_mut().zip(&galaxy.systems) {
        for o in sys.iter().flat_map(|s| &s.planets).filter_map(|p| p.owner) {
            if o.0 < 32 {
                *mask |= 1 << o.0;
            }
        }
    }
    owners
}

/// Mark who each empire sees this turn (`0x6db9c0`, every empire's presence
/// in every system; empire slot 9, `0x672960`, forgets the last turn's): an
/// empire that owns a planet at a star sees every empire owning a planet
/// there, one star lane or wormhole away, or two. Off-road links do not
/// count.
///
/// Run before the planets' ownership check, so a planet settled this turn
/// counts from the next.
pub(crate) fn mark_seen(diplomacy: &mut Diplomacy, galaxy: &crate::galaxy::Galaxy) {
    diplomacy.seen.fill(0);
    let holes = galaxy.wormholes.iter().map(|w| (w.a, w.b));
    let links = galaxy.lanes.iter().map(|l| (l.from, l.to)).chain(holes);
    mark_near(diplomacy, &owners(galaxy), links);
}

/// As [`mark_seen`] until network protocol 37: by star lanes alone, by the
/// owners at the end of the turn, and for good
/// ([`crate::state::PastRules::contact_by_lanes`]).
pub(crate) fn mark_seen_by_lanes(diplomacy: &mut Diplomacy, galaxy: &crate::galaxy::Galaxy) {
    let links = galaxy.lanes.iter().map(|l| (l.from, l.to));
    mark_near(diplomacy, &owners(galaxy), links);
}

/// Mark for every empire all the [`owners`] within two `links` of its stars.
fn mark_near(
    diplomacy: &mut Diplomacy,
    owners: &[u32],
    links: impl Iterator<Item = (moo3_core::StarId, moo3_core::StarId)> + Clone,
) {
    // Who owns a planet within so many links of each star.
    let mut near = owners.to_vec();
    for _ in 0..2 {
        let from = near.clone();
        for (a, b) in links.clone() {
            let (a, b) = (a.0 as usize, b.0 as usize);
            if a < near.len() && b < near.len() {
                near[a] |= from[b];
                near[b] |= from[a];
            }
        }
    }
    for e in 0..32u32 {
        let mine = owners
            .iter()
            .zip(&near)
            .filter(|(o, _)| **o & (1 << e) != 0);
        let seen = mine.fold(0, |all, (_, n)| all | n);
        for o in (0..32).filter(|o| seen & (1 << o) != 0) {
            diplomacy.mark_seen(EmpireId(e), EmpireId(o));
        }
    }
}

/// Contact between every pair of empires (`0x67b3b0`, run by each
/// empire): an empire that has seen another makes contact
/// (`0x5bd720`, creating the record the first time); one that has not
/// loses it (`0x5bdb90`). Two empires with seats in the Orion Senate
/// always have contact.
///
/// A new record tells both empires (`FirstContact`, with the other
/// empire), and contact made again after it was lost `ReestablishContact`.
/// The original tells whichever of the two is the local player.
pub fn make_contact(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    parties: &[Party],
) -> Vec<crate::reports::Report> {
    use crate::reports::{kind, Report, Value};
    let mut reports = Vec::new();
    for me in parties {
        for other in parties.iter().filter(|o| o.id != me.id) {
            if (me.member && other.member) || diplomacy.has_seen(me.id, other.id) {
                let kind = match establish(diplomacy, rules, me, other, 1) {
                    Some(Contact::First) => kind::FIRST_CONTACT,
                    Some(Contact::Again) => kind::REESTABLISH_CONTACT,
                    None => continue,
                };
                for (a, b) in [(me.id, other.id), (other.id, me.id)] {
                    reports.push(Report::new(a, kind).value1(Value::Empire(b)));
                }
            } else if lose_contact(diplomacy, me.id, other.id) {
                for (a, b) in [(me.id, other.id), (other.id, me.id)] {
                    reports.push(Report::new(a, kind::LOSE_CONTACT).value1(Value::Empire(b)));
                }
            }
        }
    }
    reports
}

/// What [`establish`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    /// Made the pair's record.
    First,
    /// Raised its contact level.
    Again,
}

/// When the Orion Senate opens at game start (`0x5c1000`), every member
/// makes contact with every other.
pub fn make_contact_members(diplomacy: &mut Diplomacy, rules: &DiplomacyRules, parties: &[Party]) {
    for me in parties.iter().filter(|p| p.member) {
        for other in parties.iter().filter(|o| o.member && o.id != me.id) {
            establish(diplomacy, rules, other, me, 1);
        }
    }
}

/// `0x5bd720`: raise the pair's contact to `level`, creating the record
/// when they have none. Returns what changed, if anything.
pub fn establish(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    a: &Party,
    b: &Party,
    level: u8,
) -> Option<Contact> {
    if a.id == b.id || a.id.0 >= 32 || b.id.0 >= 32 {
        return None;
    }
    if let Some(r) = diplomacy.relation_mut(a.id, b.id) {
        if r.contact < level {
            r.contact = level;
            return Some(Contact::Again);
        }
        return None;
    }
    let (lo, hi) = if a.id.0 < b.id.0 { (a, b) } else { (b, a) };
    let r = new_relation(rules, lo, hi, level);
    let at = diplomacy
        .relations
        .partition_point(|x| x.empires < r.empires);
    diplomacy.relations.insert(at, r);
    Some(Contact::First)
}

/// `0x5bdb90` and `0x5b1c20(0)`: the pair loses contact. Their stance
/// goes back to no treaty and each side's casus belli to 0 (the
/// original also drops their agreements and pending messages). Returns
/// whether they had contact to lose; both are then told (`LoseContact`,
/// with the other empire).
pub fn lose_contact(diplomacy: &mut Diplomacy, a: EmpireId, b: EmpireId) -> bool {
    let Some(r) = diplomacy.relation_mut(a, b) else {
        return false;
    };
    if r.contact == 0 {
        return false;
    }
    r.stance = Stance::Neutral;
    for s in &mut r.sides {
        s.casus_belli = 0;
        s.flags = 0;
        s.inbox.clear();
        s.read.clear();
    }
    r.war_declaration = None;
    r.peace = None;
    r.treaty = None;
    r.pronouncements.clear();
    r.trade.clear();
    r.contact = 0;
    true
}

/// One step of `RelationsGravitation`: roll 1 to 10 and move `value`
/// that far towards `target` (up when equal). Every step is added to
/// `mirror` too.
fn drift(
    rules: &DiplomacyRules,
    rng: &mut GameRng,
    value: &mut i32,
    mirror: &mut i32,
    target: i32,
) {
    let roll = rng.range_i64(1, 11);
    let mut d = rules
        .gravitation
        .get((roll - 1) as usize)
        .copied()
        .unwrap_or(0) as i32;
    if target < *value {
        d = -d;
    }
    *value += d;
    *mirror += d;
}

/// One relation's turn (`0x5b2420`). The lower id's empire is `lo`.
pub fn relation_turn(
    r: &mut Relation,
    rules: &DiplomacyRules,
    lo: &Party,
    hi: &Party,
    rng: &mut GameRng,
    gains: &mut Vec<Gain>,
    reports: &mut Vec<crate::reports::Report>,
) -> Turned {
    let mut turned = Turned::default();
    r.trade_mult = Fixed::ONE;
    set_government(r, rules, lo, hi);
    let mut expired = false;
    if r.contact == 0 {
        // Out of contact the relation creeps one point towards its base.
        let step = (r.base - r.relation).signum();
        r.relation += step;
        r.change += step;
    } else {
        if r.stance == Stance::War {
            r.war_turns += 1;
            if r.sides[0].means_war > 0 || r.sides[1].means_war > 0 {
                r.war_turns = 0;
                r.sides[0].means_war = 0;
                r.sides[1].means_war = 0;
            }
            let turns = r.war_turns;
            if i64::from(turns) > rules.pre_lapse {
                // The war lapses with a chance of the relation / 4 (or / 2
                // when not above 0) plus the turns squared, in percent.
                let part = if r.relation < 1 {
                    r.relation / 2
                } else {
                    r.relation / 4
                };
                let chance = part + turns * turns;
                if chance > 0 && rng.range_i64(1, 101) <= i64::from(chance) {
                    r.stance = Stance::Neutral;
                    if !rules.ended_wars_stay_declared {
                        // Held on, it would still show as a war and keep
                        // out every treaty and trade agreement ([`keep`]).
                        r.war_declaration = None;
                    }
                    r.war_turns = rules.post_lapse as i32;
                    use crate::reports::{kind, Report, Value};
                    for (a, b) in [(lo.id, hi.id), (hi.id, lo.id)] {
                        reports.push(Report::new(a, kind::WAR_LAPSE).value1(Value::Empire(b)));
                    }
                }
            }
        } else {
            if r.war_turns > 0 {
                r.war_turns -= 1;
            }
            // Not in the original, which leaves none: games played until
            // network protocol 59 hold the declarations of wars long over.
            if !rules.ended_wars_stay_declared {
                r.war_declaration = None;
            }
        }
        if r.peace_turns != 0 {
            r.stance = Stance::EnforcedPeace;
            r.peace_turns -= 1;
            expired = r.peace_turns == 0;
        }
        if r.peace_turns == 0 && r.stance != Stance::War {
            r.stance = if r.treaty.is_some() || !r.trade.is_empty() {
                Stance::Treaty
            } else {
                Stance::Neutral
            };
            // With no enforced peace left the peace agreed is dropped
            // (`+0x2c`), so only a war declared during one ends it.
            r.peace = None;
        }
        let (a, b) = (r.sides[0].casus_belli, r.sides[1].casus_belli);
        let (low, high) = if b < a { (b, a) } else { (a, b) };
        drift(rules, rng, &mut r.relation, &mut r.change, low);
        drift(rules, rng, &mut r.relation, &mut r.change, high);
        turned.sharing = ongoing(r, rules, lo, hi, rng, gains);
        let target = r.relation;
        for s in &mut r.sides {
            drift(
                rules,
                rng,
                &mut s.casus_belli,
                &mut s.casus_belli_change,
                target,
            );
        }
        let base = r.base;
        for s in &mut r.sides {
            drift(
                rules,
                rng,
                &mut s.casus_belli,
                &mut s.casus_belli_change,
                base,
            );
        }
        drift(rules, rng, &mut r.relation, &mut r.change, base);
        // Slot 308 for both empires: at war, and the other side's
        // embargo (flag 2) and sanctions (flag 1).
        let war = r.stance == Stance::War;
        let of = |s: &Side| [war, s.flags & EMBARGO != 0, s.flags & SANCTIONS != 0];
        turned.counted = Some([of(&r.sides[1]), of(&r.sides[0])]);
    }
    for (i, (party, other)) in [(lo, hi), (hi, lo)].into_iter().enumerate() {
        count_proposals(&mut r.sides[i]);
        // The side hears that its enforced peace ends in 3 turns, or has
        // ended (`0x5b3a20`, the side's turn).
        {
            use crate::reports::{kind, Report, Value};
            let them = Value::Empire(other.id);
            if r.peace_turns == 3 {
                let mut x = Report::new(party.id, kind::ENFORCED_PEACE_EXPIRING).value2(them);
                x.value3 = Some(Value::Number(3));
                reports.push(x);
            } else if expired {
                reports.push(Report::new(party.id, kind::ENFORCED_PEACE_EXPIRED).value2(them));
            }
        }
        let (pending, outrage) = read_messages(r, i, rules, party, other, rng, reports);
        turned.pending[i] = pending;
        turned.outrage.extend(outrage);
        let flags = r.sides[i].flags;
        let list = if flags & DECLARED_WAR != 0 {
            Some(&rules.oath_breaker[0])
        } else if flags & DECLARED_JUSTIFIED_WAR != 0 {
            Some(&rules.oath_breaker[1])
        } else {
            None
        };
        if let Some(list) = list {
            for m in list {
                let m = roll(m, rng);
                relation_modifier(r, party, other, &m);
            }
        }
        war_losses(r, i, rules, party, other, &mut turned.thanks);
        let relation = r.relation;
        let contact = r.contact;
        side_turn(&mut r.sides[i], party, relation, contact);
    }
    turned
}

/// What a relation's turn hands back to the galaxy's diplomacy
/// ([`diplomacy_turn`]).
#[derive(Debug, Default)]
pub struct Turned {
    /// `DiploPts` earned with the victims' enemies.
    pub thanks: Vec<Thanks>,
    /// Slot 308 for the lower id, then the higher (in contact only).
    pub counted: Option<[[bool; 3]; 2]>,
    /// Each side read a pronouncement with no report of its own (the
    /// side's turn, `0x5b3a20`, returns 1).
    pub pending: [bool; 2],
    /// Declarations of war that ended an enforced peace.
    pub outrage: Vec<Outrage>,
    /// The two share what they explored (an intelligence agreement).
    pub sharing: Option<(EmpireId, EmpireId)>,
}

/// A declaration of war that ended an enforced peace (`0x5b34a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outrage {
    pub by: EmpireId,
    /// Declared with cause: the outrage is halved.
    pub justified: bool,
}

/// `0x5b34a0` then `0x5befa0`: ending an enforced peace by war costs the
/// declarer the `MoralOutrage` row `EndEnforcedPeace` (row 0) with every
/// empire in contact, halved when the war had cause. The chance passed
/// is 1, so it applies only on a roll of 1 in 1 to 100.
pub fn end_enforced_peace(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    parties: &[Party],
    o: Outrage,
    rng: &mut GameRng,
) {
    // The chance (1) below 100 rolls 1 to 100 and must reach the roll.
    if rng.range_i64(1, 101) > 1 {
        return;
    }
    let Some(row) = rules.moral_outrage.first() else {
        return;
    };
    let scale = if o.justified {
        Fixed::ONE.div_int(2)
    } else {
        Fixed::ONE
    };
    let sits = |e: EmpireId| parties.iter().any(|p| p.id == e && p.member);
    moral_outrage(diplomacy, row, parties, o.by, sits, scale, rng);
}

/// Step 5 of a side's turn: what the other empire cost this one. Troops
/// x 2, hulls x 1, population x 4, planet value x 0.01 and planets x 4
/// (`WarLossValues` `Factor`) make the war score. When it is above 0 its
/// square root, times `VictimMult`, raises this empire's casus belli
/// against the other (in contact only; it lowers it when they are not at
/// war, or when this empire fights a holy war, [`HOLY_WAR_FRONT`]); and the root times `EnemyOfEnemyMult` becomes `DiploPts`
/// between the other empire and every empire at war with this one that
/// it is in contact with, which the caller applies (returned with
/// [`Thanks`]). Before a war, each
/// loss times its `MeansWar` adds to the "this means war" count.
fn war_losses(
    r: &mut Relation,
    i: usize,
    rules: &DiplomacyRules,
    me: &Party,
    other: &Party,
    thanks: &mut Vec<Thanks>,
) {
    let f = |k: usize| fixed_from_f64(rules.war_loss[k]);
    let l = r.sides[i].losses;
    // Last turn's score is kept first (`+0x40`).
    r.sides[i].last_war_score = r.sides[i].war_score;
    let ints = [l.troops, l.hulls];
    let mut score = Fixed::from_int(i64::from(ints[0])) * f(0);
    score += Fixed::from_int(i64::from(ints[1])) * f(1);
    score += l.population * f(2);
    score += Fixed::from_int(i64::from(l.planet_value)) * f(3);
    score += Fixed::from_int(i64::from(l.planets)) * f(4);
    r.sides[i].war_score = score;
    if r.stance != Stance::War {
        let m = |k: usize| fixed_from_f64(rules.war_loss_means_war[k]);
        let mut add = (Fixed::from_int(i64::from(l.troops)) * m(0)).trunc();
        add += (Fixed::from_int(i64::from(l.hulls)) * m(1)).trunc();
        add += (l.population * m(2)).trunc();
        add += (Fixed::from_int(i64::from(l.planet_value)) * m(3)).trunc();
        add += (Fixed::from_int(i64::from(l.planets)) * m(4)).round();
        r.sides[i].means_war = (r.sides[i].means_war + add as i32) as i16 as i32;
    }
    if score <= Fixed::ZERO {
        return;
    }
    let root = score.sqrt();
    if r.contact != 0 {
        let mut v = root * f(5);
        if r.stance != Stance::War || r.sides[i].border_policy == HOLY_WAR_FRONT {
            v = -v;
        }
        let m = Rolled {
            tag: Tag::new("CasusBel"),
            op: Op::Add,
            value: v,
        };
        side_modifier(&mut r.sides[i], &me.mods, &m);
    }
    thanks.push(Thanks {
        victim: me.id,
        by: other.id,
        points: Rolled {
            tag: Tag::new("DiploPts"),
            op: Op::Add,
            value: root * f(6),
        },
    });
}

/// `DiploPts` an empire earns with its victim's enemies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thanks {
    pub victim: EmpireId,
    pub by: EmpireId,
    pub points: Rolled,
}

/// A modifier with its value rolled (`0x418560`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rolled {
    pub tag: Tag,
    pub op: Op,
    pub value: Fixed,
}

/// Roll a modifier's value (`0x418560`): a range `(low:high)` is scaled
/// to whole numbers by its decimals, rolled with the high end left out,
/// and scaled back.
pub fn roll(m: &Modifier, rng: &mut GameRng) -> Rolled {
    let value = match m.value {
        Value::Number(v) => fixed_from_f64(v),
        Value::Range(a, b) => {
            let mut scale = 1i64;
            while scale < 10_000
                && ((a * scale as f64).fract() != 0.0 || (b * scale as f64).fract() != 0.0)
            {
                scale *= 10;
            }
            let lo = (a * scale as f64) as i64;
            let hi = (b * scale as f64) as i64;
            Fixed::from_int(rng.range_i64(lo, hi)).div_int(scale)
        }
    };
    Rolled {
        tag: Tag::new(&m.tag),
        op: m.op,
        value,
    }
}

/// `0x5b1fa0`: apply a modifier to the relation between `a` and `b`.
/// `DiploPts` changes the relation ([`diplomacy_points`]); `EnfPeace`
/// imposes that many turns of enforced peace if more than are left;
/// `TradeAmt` (`*=`) scales [`Relation::trade_mult`]; anything else
/// goes to `a`'s view of `b` ([`side_modifier`]).
pub fn relation_modifier(r: &mut Relation, a: &Party, b: &Party, m: &Rolled) {
    if m.tag == Tag::new("DiploPts") {
        diplomacy_points(r, m.value, &a.mods, &b.mods);
    } else if m.tag == Tag::new("EnfPeace") {
        let turns = m.value.trunc() as i32;
        if r.peace_turns < turns {
            r.peace_turns = turns;
            r.stance = Stance::EnforcedPeace;
            r.war_declaration = None;
        }
    } else if m.tag == Tag::new("TradeAmt") {
        if m.op == Op::Mul {
            r.trade_mult = r.trade_mult * m.value;
        }
    } else if let Some(i) = side_index(r, a.id) {
        side_modifier(&mut r.sides[i], &a.mods, m);
    }
}

fn side_index(r: &Relation, e: EmpireId) -> Option<usize> {
    if e == r.empires.0 {
        Some(0)
    } else if e == r.empires.1 {
        Some(1)
    } else {
        None
    }
}

/// `0x5b4b50`: apply a modifier to one empire's view of another. Only
/// `+=` counts. The core reactions, `BaseCore` and `MeansWar` (never
/// below 0) add the value; `CasusBel` is damped like [`diplomacy_points`]
/// (with `owner`'s `PositvCB` multiplier on gains) and held to -200 to
/// 200. Other tags have no effect (the original logs them).
pub fn side_modifier(s: &mut Side, owner: &Modifiers, m: &Rolled) {
    if m.op != Op::Add {
        return;
    }
    let v = m.value.trunc() as i32;
    let reaction = REACTIONS.iter().position(|t| Tag::new(t) == m.tag);
    if let Some(i) = reaction {
        s.reactions[i] += v;
    } else if m.tag == Tag::new("BaseCore") {
        s.base_core += v;
    } else if m.tag == Tag::new("MeansWar") {
        s.means_war = (s.means_war + v).max(0);
    } else if m.tag == Tag::new("CasusBel") {
        let mut v = m.value;
        let cb = s.casus_belli as i16 as u16;
        if v > Fixed::ZERO {
            if cb >= 0x86 {
                v = v.div_int(3);
            } else if cb > 0x42 {
                v = (v * Fixed::from_int(2)).div_int(3);
            }
            v = v * owner.mul(Tag::new("PositvCB"));
        } else if v < Fixed::ZERO {
            if cb < 0xff7b {
                v = v.div_int(3);
            } else if cb < 0xffbe {
                v = (v * Fixed::from_int(2)).div_int(3);
            } else {
                v = v * Fixed::from_int(2);
            }
        }
        let now = Fixed::from_int(i64::from(s.casus_belli));
        if now + v > Fixed::from_int(200) {
            v = Fixed::from_int(200 - i64::from(s.casus_belli));
        } else if now + v < Fixed::from_int(-200) {
            v = Fixed::from_int(-200 - i64::from(s.casus_belli));
        }
        let d = v.trunc() as i32;
        s.casus_belli += d;
        s.casus_belli_change += d;
    }
}

/// `0x5befa0`: a row of `MoralOutrage` turns every empire in contact
/// with `by` against it: each relation of `by`'s with contact takes the
/// row's `Senate` column when both sit in the senate (`sits`), else its
/// `NonSenate` one, rolled, each value times `scale`, as the other
/// empire's view of `by`. (The original rolls a game setting's chance
/// first; its callers so far pass 200, which always passes.)
pub fn moral_outrage(
    diplomacy: &mut Diplomacy,
    row: &[Vec<Modifier>; 3],
    parties: &[Party],
    by: EmpireId,
    sits: impl Fn(EmpireId) -> bool,
    scale: Fixed,
    rng: &mut GameRng,
) {
    let find = |id: EmpireId| parties.iter().find(|p| p.id == id);
    for r in &mut diplomacy.relations {
        if r.contact == 0 {
            continue;
        }
        let Some(other) = r.other(by) else {
            continue;
        };
        let column = usize::from(sits(by) && sits(other));
        let rolled: Vec<_> = row[column]
            .iter()
            .map(|m| {
                let mut x = roll(m, rng);
                x.value = x.value * scale;
                x
            })
            .collect();
        let (Some(o), Some(b)) = (find(other), find(by)) else {
            continue;
        };
        for x in &rolled {
            relation_modifier(r, o, b, x);
        }
    }
}

/// `0x5b34a0`: war. The stance becomes war, the war and peace counters
/// go to 0, and trade agreements, the treaty and the peace end. Returns
/// whether a peace was held: ending one costs the declarer
/// `MoralOutrage` ([`end_enforced_peace`], which the caller applies).
pub fn start_war(r: &mut Relation) -> bool {
    r.stance = Stance::War;
    r.war_turns = 0;
    r.trade.clear();
    r.treaty = None;
    for s in &mut r.sides {
        s.flags &= !0xc;
    }
    let ended = r.peace.take().is_some();
    r.peace_turns = 0;
    ended
}

/// A tribute of 1.3: `from` pays `to` this much a turn
/// ([`crate::GameState::tributes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tribute {
    pub from: EmpireId,
    pub to: EmpireId,
    pub amount: i64,
}

impl Relation {
    /// The tributes agreed between the two: those promised or demanded, and the
    /// one a surrender carries while its peace lasts.
    pub(crate) fn tributes(&self) -> impl Iterator<Item = Tribute> + '_ {
        let held = self.peace.iter().chain(&self.pronouncements);
        let held = held.filter(|m| m.tribute > 0 && pays_tribute(m.kind));
        held.map(|m| Tribute {
            from: m.from,
            to: m.to,
            amount: m.tribute,
        })
    }
}

/// 1.3: two empires at war pay each other no tribute, and owe none once the
/// war is over.
pub(crate) fn end_tribute_at_war(r: &mut Relation) {
    if r.stance == Stance::War {
        r.pronouncements.retain(|m| m.kind != PAY_TRIBUTE);
        for s in &mut r.sides {
            s.flags &= !(PAYS_TRIBUTE | GETS_TRIBUTE);
        }
    }
}

/// Each agreement's turn (slot 18, during the drift): every message in
/// force that does not lapse applies its `OngoingMods`, sender first.
/// The declaration of war, the peace, the treaty, then the pronouncements
/// and trade agreements, in the order they were made (so an open border's
/// `TradeAmt` reaches only an economic agreement made after it).
/// Returns the empires sharing what they explored, sender first: an
/// intelligence agreement's whole turn (`0x5ca6f0`), which applies no
/// modifiers, moves no value and draws nothing.
fn ongoing(
    r: &mut Relation,
    rules: &DiplomacyRules,
    lo: &Party,
    hi: &Party,
    rng: &mut GameRng,
    gains: &mut Vec<Gain>,
) -> Option<(EmpireId, EmpireId)> {
    // In version 1.3 all of it is in the relation's share before any agreement pays.
    let counted = |x: &Rolled| rules.sanctions_act && x.tag == Tag::new("TradeAmt");
    let mut sharing = None;
    let mut lists: Vec<(EmpireId, Vec<Rolled>)> = Vec::new();
    let held = [&r.war_declaration, &r.peace, &r.treaty];
    for m in held.into_iter().flatten().chain(&r.pronouncements) {
        if !m.lapses() && (!rules.sanctions_act || r.in_force(m)) {
            lists.push((m.from, m.list(3).to_vec()));
            // A tribute's turn (`0x5c93c0`; a surrender's, `0x5c9600`,
            // runs the tribute it carries): the payer's tribute paid and
            // the receiver's tribute received grow by its amount.
            if m.tribute != 0 && pays_tribute(m.kind) {
                gains.push(Gain {
                    tribute_paid: m.tribute,
                    ..Gain::new(m.from)
                });
                gains.push(Gain {
                    tribute_received: m.tribute,
                    ..Gain::new(m.to)
                });
            }
        }
    }
    for (from, list) in lists {
        let (a, b) = if from == lo.id { (lo, hi) } else { (hi, lo) };
        for x in list.iter().filter(|x| !counted(x)) {
            relation_modifier(r, a, b, x);
        }
    }
    if rules.sanctions_act {
        r.trade_mult = r.trade_share();
    }
    for n in 0..r.trade.len() {
        if r.trade[n].kind == INTELLIGENCE_TRADE {
            sharing = Some((r.trade[n].from, r.trade[n].to));
            continue;
        }
        let (from, list) = (r.trade[n].from, r.trade[n].list(3).to_vec());
        let (a, b) = if from == lo.id { (lo, hi) } else { (hi, lo) };
        for x in list.iter().filter(|x| !counted(x)) {
            relation_modifier(r, a, b, x);
        }
        trade_turn(r, n, a, b, rng, gains);
    }
    sharing
}

/// What a trade agreement paid an empire this turn: AU (empire
/// `+0x334`, into the treasury at the start of next turn) and research
/// points (`+0x110`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gain {
    pub empire: EmpireId,
    pub income: i64,
    pub research: i64,
    /// Tribute received and paid this turn (empire slots 305 and 306,
    /// `+0x33c` and `+0x340`), which only add to the empire's totals.
    pub tribute_received: i64,
    pub tribute_paid: i64,
}

impl Gain {
    fn new(empire: EmpireId) -> Self {
        Gain {
            empire,
            income: 0,
            research: 0,
            tribute_received: 0,
            tribute_paid: 0,
        }
    }
}

/// A trade agreement's turn (slot 18, after its `OngoingMods`), `from`
/// its proposer and `to` the other.
///
/// Its value moves by (relation / 2 + 1 to 200 + 25) / 60, truncated,
/// hundredths, and stays within -1 to 1 (`0x5ca150`). Then:
///
/// * Economic (`0x5ca330`): it pays its value times its size, truncated
///   (times the relation's trade multiplier, 1 unless sanctions change
///   it, see [`Relation::trade_mult`]). Each empire, the receiver first, adds its own
///   `TradeAmt` (`+` and `-`) and, when the total is above 0, multiplies
///   by its `TradeAmt` (`*`, `/`); that is its income. When both have a
///   gross product, the proposer gains `DiploPts` of 1 to the payment x
///   500 / the smaller gross product + 1 with the other.
/// * Research (`0x5ca810`): the payment, at most the smaller of the two
///   empires' research points, is research for both; a loss is taken
///   from both incomes. The two gain `DiploPts` of payment x 50 / those
///   points + 1 (just 1 when nothing is paid).
///
/// An open border has only its `OngoingMods` and its value's move. An
/// intelligence agreement does not come here ([`ongoing`]).
fn trade_turn(
    r: &mut Relation,
    n: usize,
    from: &Party,
    to: &Party,
    rng: &mut GameRng,
    gains: &mut Vec<Gain>,
) {
    let roll = rng.range_i64(1, 201);
    let step = (Fixed::from_int(i64::from(r.relation)).div_int(2) + Fixed::from_int(roll + 25))
        .div_int(60)
        .trunc();
    let t = &mut r.trade[n];
    t.value += Fixed::from_int(step).div_int(100);
    t.value = t.value.clamp(-Fixed::ONE, Fixed::ONE);
    let pay = Fixed::from_raw(t.value.raw() * i64::from(t.size)).trunc();
    let kind = t.kind;
    let tag = Tag::new("TradeAmt");
    let diplo = |v: Fixed| Rolled {
        tag: Tag::new("DiploPts"),
        op: Op::Add,
        value: v,
    };
    match kind {
        ECONOMIC_TRADE | IMPROVE_ECONOMIC_TRADE => {
            let pay = if pay != 0 {
                (Fixed::from_int(pay) * r.trade_mult).trunc()
            } else {
                pay
            };
            for p in [to, from] {
                let mut amount = pay + p.mods.add(tag).trunc();
                if amount > 0 {
                    amount = (Fixed::from_int(amount) * p.mods.mul(tag)).trunc();
                }
                gains.push(Gain {
                    income: amount,
                    ..Gain::new(p.id)
                });
            }
            let least = to.gross_product.min(from.gross_product);
            if to.gross_product > 0 && from.gross_product > 0 {
                let v = rng.range_i64(1, pay * 500 / least + 2);
                relation_modifier(r, from, to, &diplo(Fixed::from_int(v)));
            }
        }
        RESEARCH_TRADE | IMPROVE_RESEARCH_TRADE => {
            let least = to.research.min(from.research);
            let pay = pay.min(least);
            let mut points = Fixed::ONE;
            for p in [to, from] {
                if pay < 0 {
                    gains.push(Gain {
                        income: pay,
                        ..Gain::new(p.id)
                    });
                } else if pay > 0 {
                    gains.push(Gain {
                        research: pay,
                        ..Gain::new(p.id)
                    });
                }
            }
            if pay > 0 {
                points = Fixed::from_int(pay * 50).div_int(least) + Fixed::ONE;
            }
            relation_modifier(r, to, from, &diplo(points));
        }
        _ => {}
    }
}

/// The messages part of a side's turn (`0x5b3a20`): side `i` reads what
/// the other empire sent. A message's modifier lists are rolled the first
/// time it is read (`tDiplomaticMessage` slot 0: offer, receive, accept,
/// ongoing). Slot 1: while it is pronounced, its `OfferMods` apply to the
/// sender (`DiploPts` to the relation, the rest to the sender's view); a
/// declaration of war marks the sender (cause or none) and starts the
/// war. A new message costs each of the receiver's core reactions 10 and
/// starts its wait for such a proposal of its own again.
/// Slot 2: while new, its `ReceiveMods` apply to the receiver's
/// view (straight to the view, so `DiploPts` there does nothing), and it
/// is done; an answer instead marks the receiver by its emphasis (`0x100`
/// for 0, `0x200` for 5, `0x400` for 6). Then it waits in the read list.
fn read_messages(
    r: &mut Relation,
    i: usize,
    rules: &DiplomacyRules,
    me: &Party,
    sender: &Party,
    rng: &mut GameRng,
    reports: &mut Vec<crate::reports::Report>,
) -> (bool, Vec<Outrage>) {
    use crate::reports::{kind, Report, Value};
    let mut pending = false;
    let mut outrage = Vec::new();
    let inbox = std::mem::take(&mut r.sides[i].inbox);
    for mut m in inbox {
        if usize::from(m.kind) >= rules.messages.len() {
            continue;
        }
        // Only one sent before lists were rolled as messages are made.
        m.roll_lists(rules, rng);
        let new = m.status == status::NEW;
        // The receiver is told of the breaks and wars pronounced, and of
        // the answers to its proposals.
        let told = if new {
            match m.kind {
                END_TRADE_AGREEMENTS => Some(kind::BROKEN_TRADE_AGREEMENT),
                END_TREATIES => Some(kind::BROKEN_TREATY),
                DECLARE_WAR => Some(kind::DECLARED_WAR),
                _ => None,
            }
        } else {
            match m.status {
                status::REFUSED => Some(kind::DECLINED_OFFER),
                status::COUNTER => Some(kind::COUNTER_OFFER),
                status::ACCEPTED => Some(kind::ACCEPTED_OFFER),
                _ => None,
            }
        };
        if let Some(k) = told {
            reports.push(Report::new(me.id, k).value2(Value::Empire(sender.id)));
        } else if new {
            // Any other new message, a proposal too, makes the side's turn
            // return 1, for `PendingMessages`.
            pending = true;
        }
        outrage.extend(take_effect(r, i, &m, (me, sender), rules, rng));
        // A demand's own slot 1 (`0x5bd180`).
        if new && m.kind == DEMAND && rules.demands_sour {
            let size = demand_size(&m, me.gross_product);
            let points = Rolled {
                tag: Tag::new("DiploPts"),
                op: Op::Add,
                value: Fixed::from_int(-size),
            };
            relation_modifier(r, me, sender, &points);
        }
        if new {
            for v in &mut r.sides[i].reactions {
                *v -= 10;
            }
            // The empire waits before it proposes such a thing itself.
            if let Some(group) = proposal_group(m.kind) {
                r.sides[i].proposal_turns[group] = 0;
            }
        }
        receive(r, i, &m, me);
        if new {
            // A proposal stays new until it is answered.
            if !can_counter(m.kind) || (m.kind == GIFT && rules.gifts_take_no_answer) {
                m.status = status::DONE;
            }
        } else if !m.list(1).is_empty() {
            // `0x5b7ae0` marks once for each of the kind's `ReceiveMods`,
            // so an answer about trade, which has none, leaves no mark.
            let flag = match m.reply_emphasis {
                0 => 0x100,
                5 => 0x200,
                6 => DEMANDED,
                _ => 0,
            };
            r.sides[i].flags |= flag;
        }
        // A gift (`0x5bce20`) warms the receiver by 2000 times its worth to
        // it over its gross product, plus its `CRLarges`; twice as much
        // comes off that same `CRLarges`, so a large gift costs the
        // receiver's casus belli in this turn's `side_turn`. An answered one
        // does it again to whoever reads it, by the taker's product still; in
        // version 1.3 it warms once, as it is first read.
        let product = if m.to == me.id { me } else { sender }.gross_product;
        if m.kind == GIFT && product > 0 && (new || !rules.gifts_need_a_yes) {
            let worth = crate::exchange::received(&m).saturating_mul(2000);
            let points = Fixed::from_int(worth).div_int(product).round()
                + i64::from(r.sides[i].reactions[5]);
            if points > 0 {
                let change = |tag: &str, value: i64| Rolled {
                    tag: Tag::new(tag),
                    op: Op::Add,
                    value: Fixed::from_int(value),
                };
                relation_modifier(r, me, sender, &change("DiploPts", points));
                let large = change("CRLarges", -2 * points);
                if rules.gifts_cost_giver {
                    side_modifier(&mut r.sides[1 - i], &sender.mods, &large);
                } else {
                    side_modifier(&mut r.sides[i], &me.mods, &large);
                }
            }
        }
        r.sides[i].read.push(m);
    }
    (pending, outrage)
}

/// Slot 1 of a message side `i` gets: what a pronouncement does to the
/// relation and to its sender's side.
fn take_effect(
    r: &mut Relation,
    i: usize,
    m: &Message,
    (me, sender): (&Party, &Party),
    rules: &DiplomacyRules,
    rng: &mut GameRng,
) -> Option<Outrage> {
    let mut outrage = None;
    if m.status == status::NEW {
        for x in m.list(0) {
            if x.tag == Tag::new("DiploPts") {
                diplomacy_points(r, x.value, &sender.mods, &me.mods);
            } else {
                side_modifier(&mut r.sides[1 - i], &sender.mods, x);
            }
        }
    }
    let oath = if m.justified {
        DECLARED_JUSTIFIED_WAR
    } else {
        DECLARED_WAR
    };
    let flags = &mut r.sides[1 - i].flags;
    match m.kind {
        DECLARE_WAR => {
            *flags |= oath;
            if start_war(r) {
                outrage = Some(Outrage {
                    by: m.from,
                    justified: m.justified,
                });
            }
        }
        IMPOSE_SANCTIONS => *flags |= SANCTIONS,
        SANCTIONS_TO_EMBARGO => {
            *flags = (*flags & !SANCTIONS) | EMBARGO;
            replace(r, m, IMPOSE_SANCTIONS, IMPOSE_EMBARGO, rules, rng);
        }
        IMPOSE_EMBARGO => *flags = (*flags & !SANCTIONS) | EMBARGO,
        END_TRADE_AGREEMENTS => {
            r.trade.clear();
            r.sides[1 - i].flags |= oath;
        }
        END_TREATIES => {
            r.treaty = None;
            r.trade.clear();
            r.sides[1 - i].flags |= oath;
        }
        END_EMBARGO => {
            *flags &= !(SANCTIONS | EMBARGO);
            r.pronouncements
                .retain(|x| x.kind != IMPOSE_EMBARGO || x.from != m.from);
        }
        EASE_EMBARGO => {
            *flags = (*flags | SANCTIONS) & !EMBARGO;
            replace(r, m, IMPOSE_EMBARGO, IMPOSE_SANCTIONS, rules, rng);
        }
        END_SANCTIONS => {
            *flags &= !SANCTIONS;
            r.pronouncements
                .retain(|x| x.kind != IMPOSE_SANCTIONS || x.from != m.from);
        }
        END_THEIR_TRIBUTE => {
            *flags &= !GETS_TRIBUTE;
            r.pronouncements
                .retain(|x| x.kind != PAY_TRIBUTE || x.from != m.to);
        }
        END_TRIBUTE => {
            *flags &= !PAYS_TRIBUTE;
            r.pronouncements
                .retain(|x| x.kind != PAY_TRIBUTE || x.from != m.from);
        }
        PAY_TRIBUTE => {
            // The receiver warms to the payer: (200 - relation) / 2.
            let v = Fixed::from_int(i64::from((200 - r.relation) >> 1));
            let points = Rolled {
                tag: Tag::new("DiploPts"),
                op: Op::Add,
                value: v,
            };
            relation_modifier(r, me, sender, &points);
            r.sides[1 - i].flags |= PAYS_TRIBUTE;
        }
        _ => {}
    }
    outrage
}

/// Slot 2: what a pronouncement does to its receiver's side.
fn receive(r: &mut Relation, i: usize, m: &Message, me: &Party) {
    if m.status == status::NEW {
        for x in m.list(1) {
            side_modifier(&mut r.sides[i], &me.mods, x);
        }
    }
    match m.kind {
        PAY_TRIBUTE => {
            let v = (200 - r.sides[i].casus_belli) >> 1;
            let cb = Rolled {
                tag: Tag::new("CasusBel"),
                op: Op::Add,
                value: Fixed::from_int(i64::from(v)),
            };
            side_modifier(&mut r.sides[i], &me.mods, &cb);
            r.sides[i].flags |= GETS_TRIBUTE;
        }
        END_THEIR_TRIBUTE => r.sides[i].flags &= !PAYS_TRIBUTE,
        END_TRIBUTE => r.sides[i].flags &= !GETS_TRIBUTE,
        // `0x5c8590`: as after a demanding answer.
        THREAT => r.sides[i].flags |= DEMANDED,
        _ => {}
    }
}

/// What a promised `Pay Tribute` pays a turn (`0x5baba0`): what the item
/// is worth to the message's sender (`+4`), over 18. The giver's worth is
/// 18 times the tribute, so a tribute the sender offers pays it in full;
/// one the sender asks for is worth 12 times it to the sender, so it pays
/// two thirds (see `original-bugs.md`).
pub fn promised_tribute(item: &crate::exchange::Item) -> i64 {
    match item.goods {
        crate::exchange::Goods::Promise {
            kind: PAY_TRIBUTE, ..
        } => i64::from(item.worth[0]) / 18,
        _ => 0,
    }
}

/// What a promised `Pay Tribute` pays a turn in 1.3: the amount it was weighed
/// at, whoever asked for it. It is worth 18 times that to its giver and 12
/// times to its taker ([`crate::exchange::promises`]), so the giver's worth is
/// the larger.
pub fn whole_tribute(item: &crate::exchange::Item) -> i64 {
    match item.goods {
        crate::exchange::Goods::Promise {
            kind: PAY_TRIBUTE, ..
        } => i64::from(item.worth[0].max(item.worth[1])) / 18,
        _ => 0,
    }
}

/// `from` keeps the promise it gave `to` (slot 10 of the two
/// pronouncement items).
///
/// About the two of them (`0x5baae0`), the pronouncement is made, read and
/// kept at once. About a third empire (`against`, `0x5bb1d0`), it goes to
/// that empire, to be read in its turn, and `Trade3rdPartyPronounce`
/// changes how `from` gets on with `to`, and the third empire with `to`.
/// A promised `Pay Tribute` pays `tribute` a turn ([`promised_tribute`],
/// [`whole_tribute`]).
pub fn keep_promise(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    parties: &[Party],
    (from, to): (EmpireId, EmpireId),
    (kind, against): (u8, Option<EmpireId>),
    tribute: i64,
    rng: &mut GameRng,
) {
    let find = |id: EmpireId| parties.iter().find(|p| p.id == id);
    let (Some(a), Some(b)) = (find(from), find(to)) else {
        return;
    };
    let Some(third) = against else {
        let Some(r) = diplomacy.relation_mut(from, to) else {
            return;
        };
        let i = usize::from(to != r.empires.0);
        let mut m = Message::new(kind, from, to, 3, true);
        if kind == PAY_TRIBUTE {
            m.tribute = tribute;
        }
        m.roll_lists(rules, rng);
        let outrage = take_effect(r, i, &m, (b, a), rules, rng);
        receive(r, i, &m, b);
        m.status = status::DONE;
        if !m.lapses() {
            keep(r, m, &rules.trade);
        }
        if let Some(o) = outrage {
            end_enforced_peace(diplomacy, rules, parties, o, rng);
        }
        return;
    };
    let Some(c) = find(third) else {
        return;
    };
    if let Some(side) = diplomacy
        .relation_mut(third, from)
        .and_then(|r| r.side_mut(third))
    {
        let mut m = Message::new(kind, from, third, 3, false);
        m.roll_lists(rules, rng);
        side.inbox.push(m);
    }
    let row = usize::from(kind).checked_sub(usize::from(IMPOSE_SANCTIONS));
    let Some(row) = row.and_then(|i| rules.third_party.get(i)) else {
        return;
    };
    for (x, mods) in [(a, &row.between), (c, &row.third)] {
        if let Some(r) = diplomacy.relation_mut(x.id, to) {
            for m in mods {
                relation_modifier(r, x, b, &roll(m, rng));
            }
        }
    }
}

/// The allies that agreed to join a war go to war (`0x5c9c30`, slot 4 of
/// an accepted `Fullfill Full Obligation`). Run right after
/// [`settle_replies`], which sends each answer back to the empire that
/// asked, where it lies in the inbox until that empire's turn.
///
/// The ally declares war with cause on the enemy, unless it is already at
/// war with it or does not know it. The war starts at once, and the
/// declaration, its effects done, goes to the enemy's inbox.
pub fn join_wars(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    parties: &[Party],
    rng: &mut GameRng,
) {
    let joins: Vec<(EmpireId, EmpireId)> = diplomacy
        .relations
        .iter()
        .flat_map(|r| &r.sides)
        .flat_map(|s| &s.inbox)
        .filter(|m| m.kind == FULFILL_OBLIGATION && m.status == status::ACCEPTED)
        .filter_map(|m| Some((m.to, m.against?)))
        .collect();
    let find = |id: EmpireId| parties.iter().find(|p| p.id == id);
    for (ally, enemy) in joins {
        let (Some(a), Some(e)) = (find(ally), find(enemy)) else {
            continue;
        };
        let Some(r) = diplomacy.relation_mut(ally, enemy) else {
            continue;
        };
        if r.stance == Stance::War {
            continue;
        }
        let i = usize::from(enemy != r.empires.0);
        let mut m = Message::new(DECLARE_WAR, ally, enemy, 3, true);
        m.roll_lists(rules, rng);
        let outrage = take_effect(r, i, &m, (e, a), rules, rng);
        receive(r, i, &m, e);
        m.status = status::DONE;
        r.sides[i].inbox.push(m);
        if let Some(o) = outrage {
            end_enforced_peace(diplomacy, rules, parties, o, rng);
        }
    }
}

/// Moving between sanctions and an embargo (slot 1 of `Increase
/// Sanctions to Embargo` and `Ease Your Embargo`): the sender's kept
/// `old` pronouncements to the other go (`0x5b2db0`), and a new `new` one
/// from it, its lists rolled, is kept in their place (`0x5b2d80`).
fn replace(
    r: &mut Relation,
    m: &Message,
    old: u8,
    new: u8,
    rules: &DiplomacyRules,
    rng: &mut GameRng,
) {
    r.pronouncements
        .retain(|x| x.kind != old || x.from != m.from);
    let mut made = Message::new(new, m.from, m.to, 3, false);
    made.roll_lists(rules, rng);
    r.pronouncements.push(made);
}

/// Keep a message that has taken effect (`0x5b2b90`): a declaration of
/// war if none is held; a peace (dropping the declaration of war); while
/// no war is declared, a treaty (replacing the one in force) or a trade
/// agreement; pronouncements go to their list. `Fullfill Full
/// Obligation`, the embassy and exchanges are not kept.
fn keep(r: &mut Relation, m: Message, terms: &[TradeTerms; 2]) {
    let k = m.kind;
    if k == DECLARE_WAR {
        if r.war_declaration.is_none() {
            r.war_declaration = Some(m);
        }
    } else if (1..CEASE_FIRE).contains(&k) {
        r.pronouncements.push(m);
    } else if is_peace(k) {
        r.peace = Some(m);
        r.war_declaration = None;
    } else if r.war_declaration.is_some() {
    } else if is_treaty(k) {
        r.treaty = Some(m);
    } else if is_trade(k) {
        // An improvement goes to the agreement it improves, and a second
        // agreement of a kind to the first (slot 28).
        let target = match k {
            IMPROVE_ECONOMIC_TRADE => ECONOMIC_TRADE,
            IMPROVE_RESEARCH_TRADE => RESEARCH_TRADE,
            _ => k,
        };
        match r.trade.iter_mut().find(|t| t.kind == target) {
            Some(t) => improve(t, &m, terms),
            None => r.trade.push(m),
        }
    }
}

/// `0x5ca080`: a larger size for an agreement in force. The new part
/// starts at `StartingValue` (the economic column's for `TA: Economic`,
/// the research column's for the others), the old part keeps its value,
/// weighted by size.
fn improve(t: &mut Message, new: &Message, terms: &[TradeTerms; 2]) {
    if t.size >= new.size {
        return;
    }
    let start = fixed_from_f64(terms[usize::from(t.kind != ECONOMIC_TRADE)].starting);
    let mut v = Fixed::from_int(i64::from(new.size - t.size)) * start;
    v += Fixed::from_raw(t.value.raw() * i64::from(t.size));
    t.value = v.div_int(i64::from(new.size));
    t.size = new.size;
}

/// The size of a trade agreement `from` proposes to `to` (`0x5c9d90`,
/// slot 26, when the proposal is made): `BaseValue`, plus `SameSpecies`
/// for the same species family and `SameGovSeries` for governments of
/// the same series, `ShareSystem` for each system the receiver shares
/// where the sender has one (to 2) and `OneJumpAway` for each star one lane
/// from the receiver's (to 4), times the smaller of the two empires' gross products
/// (research points for a research agreement), divided by
/// `MinimumMaxValue` and rounded up, times `MinimumMaxValue`. Its value
/// starts at `StartingValue`.
pub fn trade_size(terms: &TradeTerms, research: bool, from: &Party, to: &Party) -> (u32, Fixed) {
    let mut base = fixed_from_f64(terms.base);
    if from.species == to.species {
        base += fixed_from_f64(terms.same_species);
    }
    if from.series == to.series {
        base += fixed_from_f64(terms.same_series);
    }
    let (shared, near) = to.stars.met_by(&from.stars);
    base += fixed_from_f64(terms.share_system) * Fixed::from_int(shared);
    base += fixed_from_f64(terms.one_jump_away) * Fixed::from_int(near);
    let least = if research {
        from.research.min(to.research)
    } else {
        from.gross_product.min(to.gross_product)
    };
    let mut size = 0;
    if terms.min_max_value != 0 {
        let t = (Fixed::from_int(least) * base).div_int(terms.min_max_value);
        let raw = t.raw();
        let steps = raw / 0x10000 + i64::from(raw & 0xffff != 0);
        size = (steps * terms.min_max_value).clamp(0, i64::from(u32::MAX)) as u32;
    }
    (size, fixed_from_f64(terms.starting))
}

/// Settle the answers (`0x5be7a0` → `0x5b1f10` for every relation, right
/// after the orders): each relation's change counters go back to 0; then
/// each side, the lower id's first, goes through the messages it read
/// last turn (`0x5b5000`). Its own messages coming back are kept if
/// accepted and dropped otherwise. The other's: an answer above 6 (none
/// given) counts as no answer; an accepted message's `AcceptMods` apply
/// (slot 4, through [`relation_modifier`], sender first); then an
/// accepted or refused message goes back to the sender, a stalled one
/// waits to be read again, one with no answer is dropped, and a
/// pronouncement that is done is kept unless it lapses. Counter-offers
/// are not ported.
///
/// Returns the items that change hands (slot 4): a gift's whatever its
/// status, a demand's and an exchange's once accepted. In version 1.3 a gift's
/// too only once accepted (`DiplomacyRules::gifts_need_a_yes`), and then what a
/// counter-offer to it asks for as well, as a bargain without goodwill.
pub fn settle_replies(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    parties: &[Party],
    rng: &mut GameRng,
) -> Vec<crate::exchange::HandOver> {
    let mut moved = Vec::new();
    let terms = &rules.trade;
    let find = |id: EmpireId| parties.iter().find(|p| p.id == id);
    for r in &mut diplomacy.relations {
        r.change = 0;
        for s in &mut r.sides {
            s.casus_belli_change = 0;
            // Step 4 of the turn (`0x5b4b00`), before anything is lost.
            s.losses = Losses::default();
        }
        for i in 0..2 {
            let me = if i == 0 { r.empires.0 } else { r.empires.1 };
            let read = std::mem::take(&mut r.sides[i].read);
            for mut m in read {
                // Answered for good: by the other empire, or with a
                // counter-offer, by the one that made the proposal.
                let own = m.from == me;
                let countered = !m.counter.is_empty();
                if own && countered && m.status == status::COUNTER {
                    m.status = status::NO_ANSWER;
                }
                let back = !own && m.status == status::COUNTER;
                if own != countered && !back {
                    if m.status == status::ACCEPTED && !m.lapses() {
                        keep(r, m, terms);
                    }
                    continue;
                }
                if m.status > 6 {
                    m.status = status::NO_ANSWER;
                }
                let accepted = m.status == status::ACCEPTED;
                let waits = m.kind == GIFT && rules.gifts_need_a_yes;
                let given_anyway = m.kind == GIFT && !waits;
                if given_anyway || (accepted && (GIFT..=EXCHANGE).contains(&m.kind)) {
                    let [given, asked] = &m.items;
                    // An exchange names no relation to warm (`0x5bd550`).
                    let goodwill = m.kind != EXCHANGE && !(waits && countered);
                    for (from, to, items) in [(m.from, m.to, given), (m.to, m.from, asked)] {
                        if !items.is_empty() {
                            moved.push(crate::exchange::HandOver {
                                from,
                                to,
                                items: items.clone(),
                                goodwill,
                                gift: waits,
                            });
                        }
                    }
                }
                // What a gift gives is all it settles: the rest is `0x5b5fb0`,
                // which its slot 4 does not call.
                if accepted && countered && !given_anyway {
                    moved.push(crate::exchange::HandOver {
                        from: m.from,
                        to: m.to,
                        items: m.counter.clone(),
                        // Nor does a counter-offer (`0x5bc8a0`).
                        goodwill: false,
                        gift: false,
                    });
                }
                if accepted && m.kind != GIFT {
                    if let (Some(a), Some(b)) = (find(m.from), find(m.to)) {
                        // A surrender's slot 4 makes its tribute first.
                        if is_peace(m.kind) {
                            m.tribute = surrender_tribute(m.kind, a.taxes, rng);
                        }
                        for x in m.list(2).to_vec() {
                            relation_modifier(r, a, b, &x);
                        }
                    }
                }
                match m.status {
                    status::REFUSED | status::ACCEPTED | status::COUNTER => {
                        r.sides[1 - i].inbox.push(m)
                    }
                    status::STALL => r.sides[i].inbox.push(m),
                    status::DONE if !m.lapses() => keep(r, m, terms),
                    _ => {}
                }
            }
        }
    }
    moved
}

/// The start of a side's turn (`0x5b3a20`): the four proposal counters
/// go up, and the one for the kind the empire last sent (peace offers 16
/// to 20, treaties 21 to 24, trade agreements 25 to 30, exchanges 31 to
/// 33) goes back to 0. The last kind is this turn's
/// ([`Diplomacy::start_turn`]), so the counter goes up again from
/// the next turn on.
fn count_proposals(s: &mut Side) {
    for v in &mut s.proposal_turns {
        *v = v.saturating_add(1);
    }
    if let Some(group) = proposal_group(s.last_sent) {
        s.proposal_turns[group] = 0;
    }
    if s.planet_goodwill > 0 {
        s.planet_goodwill_turns += 1;
    }
}

/// Which of [`Side::proposal_turns`] a kind of message is spaced by.
fn proposal_group(kind: u8) -> Option<usize> {
    match kind {
        16..=20 => Some(0),
        21..=24 => Some(1),
        25..=30 => Some(2),
        31..=33 => Some(3),
        _ => None,
    }
}

/// One side's turn (`0x5b3a20`), the parts that are ported: in contact,
/// each core reaction climbs 10 back towards the empire's own modifier
/// total (`0x5b37b0`); diplomacy breaks down when `CRDipGon` plus the
/// attitude is below -100; and every core reaction below -200 takes the
/// difference off the casus belli, which stops at -200.
fn side_turn(s: &mut Side, party: &Party, relation: i32, contact: u8) {
    if contact == 0 {
        return;
    }
    for (v, tag) in s.reactions.iter_mut().zip(REACTIONS) {
        let target = tag_total(&party.mods, tag);
        if target - 10 < *v && *v < target + 10 {
            *v = target;
        } else if target < *v {
            *v -= 10;
        } else {
            *v += 10;
        }
    }
    let attitude = (relation + s.casus_belli) / 4 + s.base_core.min(60) + s.government;
    s.gave_up = s.reactions[4] + attitude < -100;
    let over: i32 = s
        .reactions
        .iter()
        .filter(|&&v| v < -200)
        .map(|v| -200 - v)
        .sum();
    if over > 0 {
        s.casus_belli = (s.casus_belli - over).max(-200);
    }
}

/// `0x5b1fa0`, `DiploPts`: change the relation by `value`, less the
/// further it already is in that direction. A gain is cut to two thirds
/// above 66 and to a third from 134 (and, as the original compares the
/// relation unsigned, below 0); a loss is cut to a third from 0 up and at
/// -134 and below, to two thirds from -133 to -67, and doubled from -66
/// to -1. Then both empires' `PositvDP` (or `NegatvDP`) multipliers
/// apply, and the result is held to -200 to 200.
pub fn diplomacy_points(r: &mut Relation, value: Fixed, lo: &Modifiers, hi: &Modifiers) {
    let mut v = value;
    let cr = r.relation as i16 as u16;
    let tag = if v > Fixed::ZERO {
        if cr >= 0x86 {
            v = v.div_int(3);
        } else if cr > 0x42 {
            v = (v * Fixed::from_int(2)).div_int(3);
        }
        "PositvDP"
    } else if v < Fixed::ZERO {
        if cr < 0xff7b {
            v = v.div_int(3);
        } else if cr < 0xffbe {
            v = (v * Fixed::from_int(2)).div_int(3);
        } else {
            v = v * Fixed::from_int(2);
        }
        "NegatvDP"
    } else {
        ""
    };
    if !tag.is_empty() {
        let t = Tag::new(tag);
        v = v * lo.mul(t) * hi.mul(t);
    }
    let rel = Fixed::from_int(i64::from(r.relation));
    if rel + v > Fixed::from_int(200) {
        v = Fixed::from_int(200 - i64::from(r.relation));
    } else if rel + v < Fixed::from_int(-200) {
        v = Fixed::from_int(-200 - i64::from(r.relation));
    }
    let d = v.trunc() as i32;
    r.relation += d;
    r.change += d;
}

/// The galaxy's diplomacy for one turn (`0x5be770`): every relation's
/// turn in order, then the size check: an empire owning more than an
/// eighth of the galaxy's planets loses that many points of relation
/// (`DiploPts` tagged `OrbtLimt`) with everyone it is in contact with.
pub fn diplomacy_turn(
    diplomacy: &mut Diplomacy,
    rules: &DiplomacyRules,
    parties: &[Party],
    planets: &PlanetCounts,
    rng: &mut GameRng,
) -> Vec<Gain> {
    let mut gains = Vec::new();
    let mut pending: Vec<EmpireId> = Vec::new();
    let find = |id: EmpireId| parties.iter().find(|p| p.id == id);
    for n in 0..diplomacy.relations.len() {
        let r = &mut diplomacy.relations[n];
        let (Some(lo), Some(hi)) = (find(r.empires.0), find(r.empires.1)) else {
            continue;
        };
        let turned = relation_turn(r, rules, lo, hi, rng, &mut gains, &mut diplomacy.reports);
        diplomacy.sharing.extend(turned.sharing);
        let ids = [lo.id, hi.id];
        if let Some(counted) = turned.counted {
            for (e, add) in ids.into_iter().zip(counted) {
                diplomacy.count(e, add);
            }
        }
        for (e, p) in ids.into_iter().zip(turned.pending) {
            if p && !pending.contains(&e) {
                pending.push(e);
            }
        }
        for o in turned.outrage {
            end_enforced_peace(diplomacy, rules, parties, o, rng);
        }
        // The empire that caused a side's war losses earns `DiploPts`
        // with that side's enemies (`0x5bdd60`).
        for t in turned.thanks {
            let Thanks { victim, by, points } = t;
            let enemies: Vec<EmpireId> = diplomacy
                .relations
                .iter()
                .filter(|x| x.stance == Stance::War)
                .filter_map(|x| x.other(victim))
                .filter(|&x| x != by)
                .collect();
            for x in enemies {
                let Some(rel) = diplomacy.relation_mut(by, x) else {
                    continue;
                };
                if rel.contact == 0 {
                    continue;
                }
                if let (Some(p), Some(q)) = (find(by), find(x)) {
                    relation_modifier(rel, p, q, &points);
                }
            }
        }
    }
    // An empire whose relations read pronouncements without reports of
    // their own hears it has messages waiting (`PendingMessages`), once,
    // in the order the relations first gave it.
    for e in pending {
        diplomacy.reports.push(crate::reports::Report::new(
            e,
            crate::reports::kind::PENDING_MESSAGES,
        ));
    }
    let limit = planets.total / 8;
    for p in parties {
        let owned = planets.owned(p.id);
        if owned <= limit {
            continue;
        }
        let value = Fixed::from_int(limit - owned);
        for r in &mut diplomacy.relations {
            if r.contact == 0 || (r.empires.0 != p.id && r.empires.1 != p.id) {
                continue;
            }
            let (Some(lo), Some(hi)) = (find(r.empires.0), find(r.empires.1)) else {
                continue;
            };
            diplomacy_points(r, value, &lo.mods, &hi.mods);
        }
    }
    gains
}

/// What a message is worth to its receiver (slot 5), from the receiver's
/// view of the sender: for a peace offer (casus belli + 1) / 2, for a
/// trade agreement (relation + 1) / 2, otherwise the attitude's
/// (relation + casus belli) / 4; plus `BaseCore` up to 60 and the
/// governments' view; plus the core reaction for peace (`CRPeaceT`),
/// treaties (`CRTreaty`) or trade (`CRTradeM`). Gifts, demands and
/// exchanges (`0x5bccc0`) go by the relation as trade does, with
/// `CRExchng`, an exchange 100 lower (`0x5bd490`).
pub fn message_value(r: &Relation, m: &Message) -> i32 {
    // With a counter-offer, the sender judges a gift, a demand or an
    // exchange (`0x5bccc0`).
    let goods = (GIFT..=EXCHANGE).contains(&m.kind);
    let judge = if goods && !m.counter.is_empty() {
        m.from
    } else {
        m.to
    };
    let Some(s) = r.side(judge) else {
        return 0;
    };
    let common = s.base_core.min(60) + s.government;
    let k = m.kind;
    if is_peace(k) {
        (s.casus_belli + 1) / 2 + common + s.reactions[1]
    } else if is_treaty(k) || k == FULFILL_OBLIGATION {
        (r.relation + s.casus_belli) / 4 + common + s.reactions[0]
    } else if (25..=30).contains(&k) {
        (r.relation + 1) / 2 + common + s.reactions[2]
    } else if goods {
        (r.relation + 1) / 2 + common + s.reactions[3] - if k == EXCHANGE { 100 } else { 0 }
    } else {
        (r.relation + s.casus_belli) / 4 + common
    }
}

/// How much a demand asks for, 0 to 100: 400 times what its receiver would
/// give, by its own reckoning, over the receiver's gross product (slot 26,
/// `0x5bd0c0`), so a quarter of it is the most. The original adds up what the
/// receiver gets instead, which is nothing, and always finds 0 (original
/// bug 57). Used in version 1.3.
pub fn demand_size(m: &Message, gross_product: i64) -> i64 {
    let asked: i64 = m.items[1].iter().map(|i| i64::from(i.worth[1])).sum();
    let share = asked.saturating_mul(400);
    if share < 1 {
        0
    } else if share > gross_product.saturating_mul(100) {
        100
    } else {
        Fixed::from_int(share).div_int(gross_product).round()
    }
}

/// The AI's answer to a proposal (slot 11, `0x5b78d0`), with the
/// emphasis of the answer. Two rolls of 1 to 4 less 2 give 0 to 6; how
/// far that is from the message's emphasis picks the `MissedByModifier`
/// share of the emphasis's `EmphasisModifiers` value. A roll of 1 to 100
/// plus that plus [`message_value`] is compared with the kind's
/// `MaxRefuse` (refuse), `MaxNoAns` (no answer), `MaxStall` (stall) and
/// `MaxCounter` (counter); above that it is accepted. Who gives no answer
/// whatever the roll is up to the caller (`ai::answer_messages`).
pub fn reply_roll(
    rules: &DiplomacyRules,
    r: &Relation,
    m: &Message,
    rng: &mut GameRng,
) -> (u8, u8) {
    answer_by(rules, r, m, (&rules.emphasis, &rules.missed_by), 0, rng)
}

/// [`reply_roll`] in a game of version 1.3: how the message is worded counts,
/// and `points` for what it gives and takes are added to the roll.
pub fn weighed_reply_roll(
    rules: &DiplomacyRules,
    r: &Relation,
    m: &Message,
    points: i64,
    rng: &mut GameRng,
) -> (u8, u8) {
    answer_by(rules, r, m, (&rules.tone, &rules.tone_missed), points, rng)
}

fn answer_by(
    rules: &DiplomacyRules,
    r: &Relation,
    m: &Message,
    (tone, missed_by): (&[i64; 7], &[f64; 7]),
    points: i64,
    rng: &mut GameRng,
) -> (u8, u8) {
    let a = rng.range_i64(1, 5);
    let b = rng.range_i64(1, 5);
    let e = usize::from(m.emphasis.min(6));
    let missed = (a + b - 2 - e as i64).unsigned_abs() as usize;
    let weight = fixed_from_f64(missed_by.get(missed).copied().unwrap_or(0.0));
    let emphasis = Fixed::from_int(tone[e]) * weight;
    let value = i64::from(message_value(r, m)) + points;
    let roll = rng.range_i64(1, 101) + value + emphasis.trunc();
    let answer_emphasis = if missed < 3 { missed + 1 } else { missed } as u8;
    let Some(k) = rules.messages.get(usize::from(m.kind)) else {
        return (status::NO_ANSWER, answer_emphasis);
    };
    let answer = if roll <= k.max_refuse {
        status::REFUSED
    } else if roll <= k.max_no_answer {
        status::NO_ANSWER
    } else if roll <= k.max_stall {
        status::STALL
    } else if roll > k.max_counter {
        status::ACCEPTED
    } else {
        status::COUNTER
    };
    (answer, answer_emphasis)
}

/// Planets in the galaxy (`0x4039a0`, each star's planet count) and how
/// many each empire owns (empire slot 54, over its systems).
#[derive(Debug, Clone, Default)]
pub struct PlanetCounts {
    pub total: i64,
    pub by_empire: Vec<(EmpireId, i64)>,
}

impl PlanetCounts {
    pub fn of(galaxy: &crate::galaxy::Galaxy) -> Self {
        let mut c = PlanetCounts::default();
        for sys in galaxy.systems.iter().flatten() {
            c.total += sys.planets.len() as i64;
            for o in sys.planets.iter().filter_map(|p| p.owner) {
                match c.by_empire.iter_mut().find(|(e, _)| *e == o) {
                    Some((_, n)) => *n += 1,
                    None => c.by_empire.push((o, 1)),
                }
            }
        }
        c
    }

    pub fn owned(&self, e: EmpireId) -> i64 {
        self.by_empire
            .iter()
            .find(|(x, _)| *x == e)
            .map_or(0, |(_, n)| *n)
    }
}

/// Stars where `empire` owns a planet.
pub fn colony_stars(galaxy: &crate::galaxy::Galaxy, empire: EmpireId) -> Vec<StarId> {
    galaxy
        .systems
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.as_ref()
                .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(empire)))
        })
        .map(|(i, _)| StarId(i as u32))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::Combine;

    fn party(id: u32, species: usize, government: usize) -> Party {
        Party {
            id: EmpireId(id),
            species,
            government,
            no_slaves: false,
            mods: Modifiers::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: false,
            stars: Default::default(),
        }
    }

    /// Six stars with a planet each, linked by hand as `lanes`, `offroad`
    /// links and `holes` say, the first one empire 1's and the last 2's.
    fn six_stars(
        lanes: &[(u32, u32)],
        offroad: &[(u32, u32)],
        holes: &[(u32, u32)],
    ) -> crate::galaxy::Galaxy {
        use moo3_core::StarId;
        let mut g = crate::GameState::new(7, &Default::default()).galaxy;
        g.systems.fill(None);
        for (i, sys) in g.systems.iter_mut().take(6).enumerate() {
            let mut planet = crate::zoning::tests::planet(1);
            planet.owner = match i {
                0 => Some(EmpireId(1)),
                5 => Some(EmpireId(2)),
                _ => None,
            };
            *sys = crate::specials::tests::system(planet);
        }
        let link = |&(from, to): &(u32, u32)| crate::lanes::Lane {
            from: StarId(from),
            to: StarId(to),
            level: 0,
        };
        g.lanes = lanes.iter().map(link).collect();
        g.offroad = offroad.iter().map(link).collect();
        let hole = |&(a, b): &(u32, u32)| crate::galaxy::Wormhole {
            a: StarId(a),
            b: StarId(b),
            two_way: false,
            length: 4,
        };
        g.wormholes = holes.iter().map(hole).collect();
        g
    }

    #[test]
    fn empires_two_links_apart_see_each_other() {
        let sees = |g: &crate::galaxy::Galaxy| {
            let mut d = Diplomacy::default();
            mark_seen(&mut d, g);
            let both = [(1, 2), (2, 1)].map(|(a, b)| d.has_seen(EmpireId(a), EmpireId(b)));
            assert_eq!(both[0], both[1]);
            let mut old = Diplomacy::default();
            mark_seen_by_lanes(&mut old, g);
            (both[0], old.has_seen(EmpireId(1), EmpireId(2)))
        };
        assert_eq!(sees(&six_stars(&[(0, 5)], &[], &[])), (true, true));
        assert_eq!(sees(&six_stars(&[(0, 1), (5, 1)], &[], &[])), (true, true));
        let three = [(0, 1), (1, 2), (2, 5)];
        assert_eq!(sees(&six_stars(&three, &[], &[])), (false, false));
        // A wormhole is a link like a lane, first or second, from either
        // end; until protocol 37 it was none.
        assert_eq!(sees(&six_stars(&[], &[], &[(5, 0)])), (true, false));
        assert_eq!(sees(&six_stars(&[(0, 1)], &[], &[(1, 5)])), (true, false));
        assert_eq!(sees(&six_stars(&[(1, 5)], &[], &[(1, 0)])), (true, false));
        // An off-road link is none, alone or on the way.
        assert_eq!(sees(&six_stars(&[], &[(0, 5)], &[])), (false, false));
        assert_eq!(sees(&six_stars(&[(0, 1)], &[(1, 5)], &[])), (false, false));
        // Nor are people on a planet nobody owns.
        let mut g = six_stars(&[(0, 5)], &[], &[]);
        let p = &mut g.systems[5].as_mut().unwrap().planets[0];
        p.owner = None;
        p.body.regions[0].holder = Some(EmpireId(2));
        assert_eq!(sees(&g), (false, false));
    }

    #[test]
    fn whom_an_empire_saw_is_forgotten_each_turn() {
        let g = six_stars(&[(0, 5)], &[], &[]);
        let mut d = Diplomacy::default();
        d.mark_seen(EmpireId(1), EmpireId(7));
        let mut old = d.clone();
        mark_seen(&mut d, &g);
        assert!(d.has_seen(EmpireId(1), EmpireId(2)));
        assert!(!d.has_seen(EmpireId(1), EmpireId(7)));
        mark_seen_by_lanes(&mut old, &g);
        assert!(old.has_seen(EmpireId(1), EmpireId(7)));
    }

    #[test]
    fn contact_tells_both_empires_first_and_again() {
        use crate::reports::{kind, Value};
        let mut d = Diplomacy::default();
        let (a, b) = (party(1, 0, 0), party(2, 1, 0));
        d.mark_seen(a.id, b.id);
        d.mark_seen(b.id, a.id);
        let out = make_contact(&mut d, &rules(), &[a.clone(), b.clone()]);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|r| r.kind == kind::FIRST_CONTACT));
        assert_eq!(out[0].empire, a.id);
        assert_eq!(out[0].value1, Some(Value::Empire(b.id)));
        assert_eq!(out[1].value1, Some(Value::Empire(a.id)));
        // Nothing new while it lasts.
        assert!(make_contact(&mut d, &rules(), &[a.clone(), b.clone()]).is_empty());
        assert!(lose_contact(&mut d, a.id, b.id), "had contact to lose");
        assert!(!lose_contact(&mut d, a.id, b.id));
        assert!(establish(&mut d, &rules(), &a, &b, 1) == Some(Contact::Again));
    }

    fn rules() -> DiplomacyRules {
        let mut r = DiplomacyRules::default();
        r.species[0][1] = 30;
        r.species[1][0] = -20;
        r.government[2][3] = 12;
        r.gravitation = [1, 1, 1, 2, 2, 3, 3, 4, 5, 6];
        r.pre_lapse = 4;
        r.post_lapse = 5;
        r
    }

    #[test]
    fn a_new_relation_starts_at_its_base() {
        let mut a = party(0, 0, 2);
        a.mods
            .push(Tag::new("BaseRel"), Combine::Add, Fixed::from_int(5));
        a.mods
            .push(Tag::new("CRTreaty"), Combine::Add, Fixed::from_int(50));
        a.mods
            .push(Tag::new("MeansWar"), Combine::Add, Fixed::from_int(12));
        let mut b = party(1, 1, 3);
        b.no_slaves = true;
        let r = new_relation(&rules(), &a, &b, 1);
        // Column of the lower id's species, row of the other's.
        assert_eq!(r.base, 35);
        assert_eq!(r.relation, 35);
        assert_eq!(r.stance, Stance::Neutral);
        assert_eq!(r.sides[0].government, 11);
        assert_eq!(r.sides[0].reactions[0], 50);
        assert_eq!(r.sides[1].reactions[0], 0);
        assert_eq!((r.sides[0].war_limit, r.sides[1].war_limit), (8, 12));
    }

    #[test]
    fn only_treaties_and_enforced_peace_stop_fighting() {
        let mut d = Diplomacy::default();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        assert!(d.hostile(a.id, b.id));
        assert!(!d.hostile(a.id, a.id));
        establish(&mut d, &rules(), &b, &a, 1);
        assert!(d.hostile(a.id, b.id));
        d.relations[0].stance = Stance::EnforcedPeace;
        assert!(!d.hostile(b.id, a.id));
        d.relations[0].stance = Stance::War;
        assert!(d.hostile(a.id, b.id));
    }

    #[test]
    fn drift_pulls_towards_the_target() {
        let r = rules();
        let mut rng = GameRng::new(7);
        let (mut v, mut m) = (10, 0);
        drift(&r, &mut rng, &mut v, &mut m, 0);
        assert!((4..10).contains(&v) && m == v - 10);
        let (mut v, mut m) = (0, 0);
        drift(&r, &mut rng, &mut v, &mut m, 0);
        assert!(v > 0, "equal moves up");
    }

    #[test]
    fn long_wars_lapse() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.stance = Stance::War;
        let mut rng = GameRng::new(1);
        let mut turns = 0;
        while rel.stance == Stance::War && turns < 30 {
            relation_turn(
                &mut rel,
                &r,
                &a,
                &b,
                &mut rng,
                &mut Vec::new(),
                &mut Vec::new(),
            );
            turns += 1;
        }
        // 4 turns can never lapse; by 15 the chance is over 100 percent.
        assert!((5..=15).contains(&turns), "{turns}");
        assert_eq!(rel.stance, Stance::Neutral);
        assert_eq!(rel.war_turns, 5);
    }

    /// A war that lapses takes its declaration with it (`0x5b2656`), so the
    /// two can hold a treaty again. Until network protocol 59 it stayed; one
    /// left so goes at the relation's next turn.
    #[test]
    fn a_lapsed_war_is_no_longer_declared() {
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut past = rules();
        past.ended_wars_stay_declared = true;
        let turn = |rel: &mut Relation, r: &DiplomacyRules, rng: &mut GameRng| {
            relation_turn(rel, r, &a, &b, rng, &mut Vec::new(), &mut Vec::new());
        };
        for r in [&rules(), &past] {
            let stays = r.ended_wars_stay_declared;
            let mut rel = new_relation(r, &a, &b, 1);
            start_war(&mut rel);
            rel.war_declaration = Some(Message::new(DECLARE_WAR, b.id, a.id, 3, true));
            let mut rng = GameRng::new(1);
            for _ in 0..30 {
                turn(&mut rel, r, &mut rng);
                if rel.stance != Stance::War {
                    break;
                }
                assert!(rel.war_declaration.is_some(), "while the war lasts");
            }
            assert_eq!(rel.stance, Stance::Neutral);
            assert_eq!(rel.war_declaration.is_some(), stays);
            let mut left = rel.clone();
            turn(&mut left, &rules(), &mut rng);
            assert!(left.war_declaration.is_none());

            let pact = Message::new(NON_AGGRESSION_PACT, a.id, b.id, 3, true);
            keep(&mut rel, pact, &r.trade);
            assert_eq!(rel.treaty.is_none(), stays);
        }
    }

    #[test]
    fn enforced_peace_counts_down() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.peace_turns = 2;
        let mut rng = GameRng::new(1);
        relation_turn(
            &mut rel,
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert_eq!((rel.stance, rel.peace_turns), (Stance::EnforcedPeace, 1));
        relation_turn(
            &mut rel,
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert_eq!((rel.stance, rel.peace_turns), (Stance::Neutral, 0));
    }

    #[test]
    fn sides_hear_of_answers_wars_and_peace_ending() {
        use crate::reports::{kind, Value};
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.peace_turns = 4;
        // b's answer to a's proposal, and b's declaration of war, both wait
        // in a's side.
        let mut answer = Message::new(ECONOMIC_TRADE, b.id, a.id, 3, false);
        answer.status = status::ACCEPTED;
        rel.sides[0].inbox.push(answer);
        rel.sides[0]
            .inbox
            .push(Message::new(DECLARE_WAR, b.id, a.id, 3, false));
        let mut rng = GameRng::new(1);
        let mut told = Vec::new();
        relation_turn(&mut rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut told);
        let kinds: Vec<_> = told.iter().map(|t| (t.empire, t.kind.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (a.id, kind::ENFORCED_PEACE_EXPIRING),
                (a.id, kind::ACCEPTED_OFFER),
                (a.id, kind::DECLARED_WAR),
            ]
        );
        // The war ended the peace before b's side took its turn.
        assert_eq!(told[1].value2, Some(Value::Empire(b.id)));
        assert_eq!(told[0].value3, Some(Value::Number(3)));
    }

    #[test]
    fn diplomacy_points_are_damped() {
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&rules(), &a, &b, 1);
        let none = Modifiers::default();
        let f = Fixed::from_int;
        for (start, value, end) in [
            (0, 30, 30),
            (100, 30, 120),
            (150, 30, 160),
            (-10, 30, 0),
            (195, 30, 200),
            (0, -30, -10),
            (-100, -30, -120),
            (-30, -30, -90),
            (-150, -30, -160),
            (-190, -60, -200),
        ] {
            rel.relation = start;
            diplomacy_points(&mut rel, f(value), &none, &none);
            assert_eq!(rel.relation, end, "{start} {value}");
        }
        let mut half = Modifiers::default();
        half.push(
            Tag::new("PositvDP"),
            Combine::Mul,
            Fixed::from_ratio(1, 2).unwrap(),
        );
        rel.relation = 0;
        diplomacy_points(&mut rel, f(30), &half, &none);
        assert_eq!(rel.relation, 15);
    }

    #[test]
    fn core_reactions_recover() {
        let mut p = party(0, 0, 0);
        p.mods
            .push(Tag::new("CRTreaty"), Combine::Add, Fixed::from_int(20));
        let mut s = Side {
            reactions: [-25, 15, 0, 0, -250, 0],
            ..Default::default()
        };
        side_turn(&mut s, &p, 0, 1);
        assert_eq!(s.reactions[0], -15);
        assert_eq!(s.reactions[1], 5, "0 is the target, 15 is not within 10");
        assert_eq!(s.reactions[4], -240);
        // 40 below -200 comes off the casus belli.
        assert_eq!(s.casus_belli, -40);
        assert!(s.gave_up);
    }

    fn rolled(tag: &str, op: Op, v: i64) -> Rolled {
        Rolled {
            tag: Tag::new(tag),
            op,
            value: Fixed::from_int(v),
        }
    }

    #[test]
    fn ranges_roll_without_their_high_end() {
        let mut rng = GameRng::new(3);
        let m = moo3_data::modifier::parse_one("DiploPts+=(-3:-1)").unwrap();
        let mut seen = [false; 2];
        for _ in 0..200 {
            let v = roll(&m, &mut rng).value.trunc();
            assert!((-3..-1).contains(&v), "{v}");
            seen[(v + 3) as usize] = true;
        }
        assert_eq!(seen, [true, true]);
        let half = moo3_data::modifier::parse_one("X+=(0.5:1)").unwrap();
        for _ in 0..50 {
            let v = roll(&half, &mut rng).value;
            assert!(v >= Fixed::from_ratio(1, 2).unwrap() && v < Fixed::ONE);
        }
    }

    #[test]
    fn moral_outrage_turns_those_in_contact_against_the_culprit() {
        let r = rules();
        let (a, b, c) = (party(1, 0, 0), party(2, 0, 0), party(3, 0, 0));
        let mut d = Diplomacy {
            relations: vec![
                new_relation(&r, &a, &b, 1),
                new_relation(&r, &a, &c, 0),
                new_relation(&r, &b, &c, 1),
            ],
            ..Default::default()
        };
        let p = |t: &str| moo3_data::modifier::parse_one(t).unwrap();
        let row = [
            vec![p("CRDipGon+=-40")],
            vec![p("CRDipGon+=-60")],
            vec![p("CRDipGon+=-90")],
        ];
        let parties = [a.clone(), b.clone(), c.clone()];
        let mut rng = GameRng::new(1);
        let half = Fixed::ONE.div_int(2);
        moral_outrage(&mut d, &row, &parties, a.id, |e| e != c.id, half, &mut rng);
        // b sits with a in the senate: the `Senate` column, halved, as
        // b's view of a.
        assert_eq!(d.relations[0].sides[1].reactions[4], -30);
        assert_eq!(d.relations[0].sides[0].reactions[4], 0);
        assert_eq!(d.relations[1].sides[1].reactions[4], 0, "no contact");
        assert_eq!(d.relations[2].sides[0].reactions[4], 0, "not a's");
        // Outside the senate, the `NonSenate` column.
        moral_outrage(
            &mut d,
            &row,
            &parties,
            a.id,
            |_| false,
            Fixed::ONE,
            &mut rng,
        );
        assert_eq!(d.relations[0].sides[1].reactions[4], -70);
    }

    #[test]
    fn side_modifiers_count_only_additions() {
        let mut s = Side::default();
        let none = Modifiers::default();
        side_modifier(&mut s, &none, &rolled("CRDipGone", Op::Add, -30));
        side_modifier(&mut s, &none, &rolled("CRTreaty", Op::Sub, 20));
        side_modifier(&mut s, &none, &rolled("MeansWar", Op::Add, -3));
        side_modifier(&mut s, &none, &rolled("BaseCore", Op::Add, -5));
        assert_eq!(s.reactions, [0, 0, 0, 0, -30, 0]);
        assert_eq!((s.means_war, s.base_core), (0, -5));
        // Casus belli is damped by how far it already is.
        let cases = [
            (0, 30, 30),
            (100, 30, 20),
            (150, 30, 10),
            (-10, 30, 10),
            (0, -30, -10),
            (-100, -30, -20),
            (-50, -30, -60),
            (-190, -30, -10),
            (195, 30, 5),
        ];
        for (cb, v, want) in cases {
            let mut s = Side {
                casus_belli: cb,
                ..Default::default()
            };
            side_modifier(&mut s, &none, &rolled("CasusBel", Op::Add, v));
            assert_eq!(s.casus_belli - cb, want, "{cb} {v}");
            assert_eq!(s.casus_belli_change, want);
        }
    }

    /// A message's lists are rolled as it is made; reading it rolls
    /// nothing more (9.51).
    #[test]
    fn a_message_rolls_its_lists_once() {
        let r = rules();
        let mut m = Message::new(DECLARE_WAR, EmpireId(0), EmpireId(1), 3, false);
        assert!(m.mods.is_empty());
        m.roll_lists(&r, &mut GameRng::new(1));
        assert_eq!(m.mods.len(), 4);
        let made = m.clone();
        let mut rng = GameRng::new(2);
        m.roll_lists(&r, &mut rng);
        assert_eq!(m, made);
        assert_eq!(rng.next_u64(), GameRng::new(2).next_u64(), "no roll");
    }

    /// Sanctions raised to an embargo carry `Impose Embargo`'s modifiers, as
    /// the original's saves show them.
    #[test]
    fn raised_sanctions_weigh_as_an_embargo() {
        let list = |v: &str| moo3_data::rules::diplomacy::modifiers(&format!("CRTreaty+={v}"));
        let mut r = rules();
        r.messages[usize::from(SANCTIONS_TO_EMBARGO)].receive = list("-30");
        r.messages[usize::from(IMPOSE_EMBARGO)].receive = list("-70");
        let weight = |r: &DiplomacyRules| {
            let mut m = Message::new(SANCTIONS_TO_EMBARGO, EmpireId(0), EmpireId(1), 3, false);
            m.roll_lists(r, &mut GameRng::new(1));
            assert_eq!(m.kind, SANCTIONS_TO_EMBARGO);
            m.list(1)[0].value
        };
        assert_eq!(weight(&r), Fixed::from_int(-70));
        // As until network protocol 45.
        r.raised_sanctions_own_row = true;
        assert_eq!(weight(&r), Fixed::from_int(-30));
    }

    #[test]
    fn a_threat_justifies_a_war() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.send(Message::new(THREAT, b.id, a.id, 3, false)).unwrap();
        let mut rng = GameRng::new(1);
        let rel = &mut d.relations[0];
        relation_turn(rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut Vec::new());
        assert_eq!(rel.sides[0].flags & DEMANDED, DEMANDED);
        assert_eq!(rel.sides[1].flags & DEMANDED, 0);
        assert_eq!(rel.stance, Stance::Neutral);
        // It is not kept.
        settle_replies(&mut d, &r, &[a, b], &mut GameRng::new(0));
        assert!(d.relations[0].pronouncements.is_empty());
    }

    #[test]
    fn an_ally_joins_a_war() {
        let r = rules();
        let parties = [party(0, 0, 0), party(1, 0, 0), party(2, 0, 0)];
        let [a, b, c] = &parties;
        for (answer, stance) in [
            (status::ACCEPTED, Stance::War),
            (status::REFUSED, Stance::Neutral),
        ] {
            let mut d = Diplomacy::default();
            for (x, y) in [(a, b), (a, c), (b, c)] {
                establish(&mut d, &r, x, y, 1);
            }
            start_war(d.relation_mut(a.id, c.id).unwrap());
            let mut m = Message::new(FULFILL_OBLIGATION, a.id, b.id, 3, true);
            m.against = Some(c.id);
            d.send(m).unwrap();
            let mut rng = GameRng::new(1);
            let mut turn = |d: &mut Diplomacy| {
                for rel in &mut d.relations {
                    let find = |id| parties.iter().find(|p| p.id == id).unwrap();
                    let (x, y) = (find(rel.empires.0), find(rel.empires.1));
                    relation_turn(rel, &r, x, y, &mut rng, &mut Vec::new(), &mut Vec::new());
                }
            };
            turn(&mut d);
            d.reply(b.id, a.id, 0, answer, 3).unwrap();
            settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
            join_wars(&mut d, &r, &parties, &mut GameRng::new(2));
            let war = |d: &Diplomacy| d.relation(b.id, c.id).unwrap().stance;
            assert_eq!(war(&d), stance);
            // The ally had cause, and the declaration is kept.
            turn(&mut d);
            settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
            join_wars(&mut d, &r, &parties, &mut GameRng::new(2));
            let rel = d.relation(b.id, c.id).unwrap();
            assert_eq!(rel.stance, stance);
            let joined = answer == status::ACCEPTED;
            assert_eq!(rel.war_declaration.is_some(), joined);
            assert_eq!(
                rel.sides[0].flags & (DECLARED_WAR | DECLARED_JUSTIFIED_WAR),
                if joined { DECLARED_JUSTIFIED_WAR } else { 0 }
            );
            assert!(d.relation(a.id, b.id).unwrap().sides[0].inbox.is_empty());
        }
    }

    #[test]
    fn declaring_war() {
        let mut r = rules();
        r.messages[usize::from(DECLARE_WAR)] = moo3_data::rules::diplomacy::MessageRules {
            offer: moo3_data::rules::diplomacy::modifiers("DiploPts+=(-30:-29), MeansWar+=1"),
            receive: moo3_data::rules::diplomacy::modifiers("CRTreaty+=-75"),
            ..Default::default()
        };
        r.oath_breaker = [
            moo3_data::rules::diplomacy::modifiers("BaseCore+=-5"),
            moo3_data::rules::diplomacy::modifiers("BaseCore+=-3"),
        ];
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut d = Diplomacy::default();
        assert!(d
            .send(Message::new(DECLARE_WAR, b.id, a.id, 3, false))
            .is_err());
        establish(&mut d, &r, &a, &b, 1);
        d.relations[0].relation = 0;
        d.relations[0].base = 0;
        d.send(Message::new(DECLARE_WAR, b.id, a.id, 3, false))
            .unwrap();
        assert_eq!(d.relations[0].sides[0].inbox.len(), 1);
        let mut rng = GameRng::new(1);
        let rel = &mut d.relations[0];
        relation_turn(rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut Vec::new());
        assert_eq!(rel.stance, Stance::War);
        assert!(rel.sides[0].inbox.is_empty());
        // The receiver's reactions: -10 for the message, -75 received,
        // then 10 back.
        assert_eq!(rel.sides[0].reactions[0], -75);
        // The sender: marked, means war (reset by the war next turn), and
        // the oath breaker's toll in its own turn.
        assert_eq!(rel.sides[1].flags, DECLARED_WAR);
        assert_eq!(rel.sides[1].means_war, 1);
        assert_eq!(rel.sides[1].base_core, -5);
        // -30 damped to -10 at 0, then the drift.
        assert!(rel.relation < -3, "{}", rel.relation);
        relation_turn(rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut Vec::new());
        assert_eq!(rel.sides[1].base_core, -10);
        assert_eq!(rel.war_turns, 0);
        assert_eq!(rel.sides[1].means_war, 0);
        // Settled, the declaration is kept.
        settle_replies(&mut d, &r, &[a.clone(), b.clone()], &mut GameRng::new(0));
        assert!(d.relations[0].war_declaration.is_some());
        lose_contact(&mut d, a.id, b.id);
        assert_eq!(d.relations[0].sides[1].flags, 0);
        assert!(d.relations[0].war_declaration.is_none());
    }

    #[test]
    fn gifts_warm_the_receiver_and_items_move_when_settled() {
        let r = rules();
        let item = |app, worth| crate::exchange::Item {
            goods: crate::exchange::Goods::Tech(app),
            worth,
        };
        let (a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        b.gross_product = 1000;
        let parties = [a.clone(), b.clone()];
        let start = || {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            d.relations[0].relation = 0;
            d.relations[0].base = 0;
            d
        };
        let read = |d: &mut Diplomacy| {
            let rel = &mut d.relations[0];
            let mut rng = GameRng::new(2);
            read_messages(rel, 1, &r, &b, &a, &mut rng, &mut Vec::new());
        };

        let mut d = start();
        let mut gift = Message::new(GIFT, a.id, b.id, 3, true);
        gift.items[0] = vec![item(7, [90, 10])];
        d.send(gift).unwrap();
        let before = [0, 1].map(|i| d.relations[0].sides[i].reactions[5]);
        read(&mut d);
        // 10 to the receiver: 2000 x 10 / 1000 = 20 points, less the 10
        // that reading it took off every reaction; twice that comes off
        // how much gifts please the receiver, who read it.
        assert_eq!(d.relations[0].relation, 10);
        assert_eq!(d.relations[0].sides[1].reactions[5], before[1] - 10 - 20);
        assert_eq!(d.relations[0].sides[0].reactions[5], before[0]);
        assert_eq!(d.relations[0].sides[1].read[0].status, status::NEW);
        let moved = settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        assert_eq!(moved.len(), 1);
        assert_eq!((moved[0].from, moved[0].to), (a.id, b.id));
        assert!(moved[0].goodwill);
        assert!(d.relations[0].sides[1].read.is_empty());
        assert!(settle_replies(&mut d, &r, &parties, &mut GameRng::new(0)).is_empty());

        // A demand and an exchange only when accepted.
        for kind in [DEMAND, EXCHANGE] {
            for answer in [status::ACCEPTED, status::REFUSED] {
                let mut d = start();
                let mut m = Message::new(kind, a.id, b.id, 3, true);
                m.items[1] = vec![item(3, [5, 5])];
                if kind == EXCHANGE {
                    m.items[0] = vec![item(4, [5, 5])];
                }
                d.send(m).unwrap();
                read(&mut d);
                d.reply(b.id, a.id, 0, answer, 3).unwrap();
                let moved = settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
                assert!(moved.iter().all(|m| m.goodwill == (kind == DEMAND)));
                let ways: Vec<_> = moved.iter().map(|m| (m.from, m.to)).collect();
                match (answer, kind) {
                    (status::REFUSED, _) => assert!(ways.is_empty()),
                    (_, DEMAND) => assert_eq!(ways, [(b.id, a.id)]),
                    _ => assert_eq!(ways, [(a.id, b.id), (b.id, a.id)]),
                }
            }
        }
    }

    /// A gift lists answers as a proposal does, and none of them matters to
    /// what is given (`0x5bcff0` never looks at the status).
    #[test]
    fn a_gift_is_given_whatever_the_answer() {
        let r = rules();
        let item = |app| crate::exchange::Item {
            goods: crate::exchange::Goods::Tech(app),
            worth: [0, 0],
        };
        let (mut a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        // The giver's own product is never asked for.
        (a.gross_product, b.gross_product) = (0, 1000);
        let parties = [a.clone(), b.clone()];
        let mut rng = GameRng::new(2);
        let read = |d: &mut Diplomacy, i: usize| {
            let (me, from) = if i == 0 { (&a, &b) } else { (&b, &a) };
            let mut told = Vec::new();
            let rel = &mut d.relations[0];
            read_messages(rel, i, &r, me, from, &mut GameRng::new(2), &mut told);
            told
        };
        for answer in [
            status::NO_ANSWER,
            status::REFUSED,
            status::STALL,
            status::COUNTER,
            status::ACCEPTED,
        ] {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            let mut gift = Message::new(GIFT, a.id, b.id, 3, true);
            gift.items[0] = vec![item(7)];
            // The sheet's `AcceptMods`, which a gift never applies.
            gift.mods = vec![
                Vec::new(),
                Vec::new(),
                vec![rolled("CasusBel", Op::Add, 60)],
                Vec::new(),
            ];
            d.send(gift).unwrap();
            read(&mut d, 1);
            let before = d.relations[0].sides.clone().map(|s| s.casus_belli);
            match answer {
                status::NO_ANSWER => {}
                status::COUNTER => d.counter((b.id, a.id), 0, 3, vec![item(9)]).unwrap(),
                _ => d.reply(b.id, a.id, 0, answer, 3).unwrap(),
            }
            let moved = settle_replies(&mut d, &r, &parties, &mut rng);
            assert_eq!(moved.len(), 1, "{answer}");
            assert_eq!((moved[0].from, moved[0].to), (a.id, b.id));
            assert_eq!(moved[0].items, [item(7)]);
            let after = d.relations[0].sides.clone().map(|s| s.casus_belli);
            assert_eq!(before, after, "{answer}");
            let waiting = |i: usize| d.relations[0].sides[i].inbox.len();
            let want = match answer {
                status::NO_ANSWER => (0, 0),
                status::STALL => (0, 1),
                _ => (1, 0),
            };
            assert_eq!((waiting(0), waiting(1)), want, "{answer}");
            if answer == status::STALL {
                // It is there to answer again, and is given again.
                read(&mut d, 1);
                assert_eq!(d.relations[0].sides[1].read[0].status, status::STALL);
                let again = settle_replies(&mut d, &r, &parties, &mut rng);
                assert_eq!(again.len(), 1);
            }
            if want == (1, 0) {
                // The giver's gifts please it by 5: read back, that warms
                // both once more, by the taker's product.
                d.relations[0].sides[0].reactions[5] = 5;
                let relation = d.relations[0].relation;
                let told = read(&mut d, 0);
                assert_eq!(told.len(), 1, "{answer}");
                assert!(d.relations[0].relation > relation);
                assert_eq!(d.relations[0].sides[0].reactions[5], 5 - 10);
            }
            if answer == status::COUNTER {
                // Agreed to, what it asks for still stays where it is.
                d.reply(a.id, b.id, 0, status::ACCEPTED, 3).unwrap();
                let moved = settle_replies(&mut d, &r, &parties, &mut rng);
                assert_eq!(moved.len(), 1);
                assert_eq!(moved[0].items, [item(7)]);
            }
        }

        // Until protocol 39 a gift was only read.
        let mut old = rules();
        old.gifts_take_no_answer = true;
        let mut d = Diplomacy::default();
        establish(&mut d, &old, &a, &b, 1);
        d.send(Message::new(GIFT, a.id, b.id, 3, true)).unwrap();
        let rel = &mut d.relations[0];
        read_messages(rel, 1, &old, &b, &a, &mut rng, &mut Vec::new());
        assert_eq!(rel.sides[1].read[0].status, status::DONE);
    }

    /// In version 1.3 a gift waits for a yes, moves once and warms once; with a
    /// counter-offer it is a bargain.
    #[test]
    fn a_gift_of_1_3_takes_a_yes() {
        let mut r = rules();
        r.gifts_need_a_yes = true;
        let item = |app, worth| crate::exchange::Item {
            goods: crate::exchange::Goods::Tech(app),
            worth,
        };
        let (mut a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        (a.gross_product, b.gross_product) = (1000, 1000);
        let parties = [a.clone(), b.clone()];
        let mut rng = GameRng::new(2);
        let read = |d: &mut Diplomacy, i: usize| {
            let (me, from) = if i == 0 { (&a, &b) } else { (&b, &a) };
            let rel = &mut d.relations[0];
            let before = rel.relation;
            let mut rng = GameRng::new(2);
            read_messages(rel, i, &r, me, from, &mut rng, &mut Vec::new());
            rel.relation - before
        };
        let start = || {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            (d.relations[0].relation, d.relations[0].base) = (0, 0);
            let mut gift = Message::new(GIFT, a.id, b.id, 3, true);
            gift.items[0] = vec![item(7, [90, 10])];
            d.send(gift).unwrap();
            assert_eq!(read(&mut d, 1), 10, "it warms as it is read");
            d
        };
        for answer in [status::NO_ANSWER, status::REFUSED, status::ACCEPTED] {
            let mut d = start();
            if answer != status::NO_ANSWER {
                d.reply(b.id, a.id, 0, answer, 3).unwrap();
            }
            let moved = settle_replies(&mut d, &r, &parties, &mut rng);
            let yes = usize::from(answer == status::ACCEPTED);
            assert_eq!(moved.len(), yes, "{answer}");
            assert!(moved.iter().all(|m| m.goodwill && m.gift));
            assert_eq!(read(&mut d, 0), 0, "hearing the answer warms nobody");
            assert!(settle_replies(&mut d, &r, &parties, &mut rng).is_empty());
        }
        let mut d = start();
        for _ in 0..2 {
            d.reply(b.id, a.id, 0, status::STALL, 3).unwrap();
            assert!(settle_replies(&mut d, &r, &parties, &mut rng).is_empty());
            assert_eq!(read(&mut d, 1), 0, "nor does reading it again");
        }
        d.reply(b.id, a.id, 0, status::ACCEPTED, 3).unwrap();
        assert_eq!(settle_replies(&mut d, &r, &parties, &mut rng).len(), 1);

        for answer in [status::COUNTER, status::REFUSED, status::ACCEPTED] {
            let mut d = start();
            let more = vec![item(9, [5, 5])];
            d.counter((b.id, a.id), 0, 3, more.clone()).unwrap();
            assert!(settle_replies(&mut d, &r, &parties, &mut rng).is_empty());
            read(&mut d, 0);
            if answer != status::COUNTER {
                d.reply(a.id, b.id, 0, answer, 3).unwrap();
            }
            let moved = settle_replies(&mut d, &r, &parties, &mut rng);
            if answer == status::ACCEPTED {
                let all: Vec<_> = moved.iter().map(|m| (m.from, m.to, m.goodwill)).collect();
                assert_eq!(all, [(a.id, b.id, false); 2]);
                assert_eq!(moved[1].items, more);
            } else {
                assert!(moved.is_empty());
            }
            read(&mut d, 1);
            assert!(settle_replies(&mut d, &r, &parties, &mut rng).is_empty());
        }
    }

    /// Voross IV given to the Devin on KLACKON's turn 200, as the
    /// original's save of turn 201 holds it: the taker's `CRLarges` at
    /// -664 and its casus belli at -200, the giver's untouched.
    #[test]
    fn a_large_gift_costs_the_takers_casus_belli_at_once() {
        let r = rules();
        let (a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        // 2000 x 10 / 58 = 345, less the 10 for reading it: 335 points.
        b.gross_product = 58;
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.relations[0].sides[0].casus_belli = 20;
        d.relations[0].sides[1].casus_belli = 49;
        let mut gift = Message::new(GIFT, a.id, b.id, 3, true);
        gift.items[0] = vec![crate::exchange::Item {
            goods: crate::exchange::Goods::Tech(7),
            worth: [90, 10],
        }];
        d.send(gift).unwrap();
        let rel = &mut d.relations[0];
        side_turn(&mut rel.sides[0], &a, 0, 1);
        let mut rng = GameRng::new(2);
        read_messages(rel, 1, &r, &b, &a, &mut rng, &mut Vec::new());
        side_turn(&mut rel.sides[1], &b, 0, 1);
        assert_eq!(rel.sides[1].reactions[5], -670);
        assert_eq!(rel.sides[1].casus_belli, -200);
        assert_eq!(rel.sides[0].reactions[5], 0);
        assert_eq!(rel.sides[0].casus_belli, 20);

        // Until #558 it came off the giver's.
        let mut old = rules();
        old.gifts_cost_giver = true;
        let mut d = Diplomacy::default();
        establish(&mut d, &old, &a, &b, 1);
        let mut gift = Message::new(GIFT, a.id, b.id, 3, true);
        gift.items[0] = vec![crate::exchange::Item {
            goods: crate::exchange::Goods::Tech(7),
            worth: [90, 10],
        }];
        d.send(gift).unwrap();
        let rel = &mut d.relations[0];
        read_messages(rel, 1, &old, &b, &a, &mut rng, &mut Vec::new());
        assert_eq!(rel.sides[0].reactions[5], -670);
        assert_eq!(rel.sides[1].reactions[5], -10);
    }

    #[test]
    fn a_given_planet_or_technology_is_remembered() {
        let f = |v: f64| crate::modifiers::fixed_from_f64(v);
        let mut s = Side::default();
        // 31.5 people in 4 regions: 7.875 + 4.
        s.planet_given(f(31.5), 4);
        assert_eq!((s.base_core, s.planet_goodwill), (11, 11));
        // Another the same turn adds only what it is worth more.
        s.planet_given(f(40.0), 4);
        assert_eq!((s.base_core, s.planet_goodwill), (14, 14));
        // Three turns on 11 of the 14 are left: a poor planet costs.
        for _ in 0..3 {
            count_proposals(&mut s);
        }
        assert_eq!(s.planet_goodwill_turns, 3);
        s.planet_given(Fixed::ZERO, 2);
        assert_eq!((s.base_core, s.planet_goodwill), (5, 2));
        assert_eq!(s.planet_goodwill_turns, 0);
        // Once it has worn off the next counts in full.
        for _ in 0..5 {
            count_proposals(&mut s);
        }
        s.planet_given(f(9.0), 3);
        assert_eq!(s.base_core, 11);
        // Technologies: 2 a level short, else 1; no wearing off.
        s.technology_given(4);
        s.technology_given(0);
        s.technology_given(-3);
        assert_eq!((s.base_core, s.planet_goodwill), (21, 6));
        // Without a planet given nothing is counted.
        let mut none = Side::default();
        count_proposals(&mut none);
        assert_eq!(none.planet_goodwill_turns, 0);
    }

    #[test]
    fn a_counter_offer_goes_back_to_the_sender() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let wanted = vec![crate::exchange::Item {
            goods: crate::exchange::Goods::Tech(3),
            worth: [5, 5],
        }];
        let read = |d: &mut Diplomacy, i: usize| {
            let (me, from) = if i == 0 { (&a, &b) } else { (&b, &a) };
            let (mut rng, mut told) = (GameRng::new(2), Vec::new());
            let rel = &mut d.relations[0];
            read_messages(rel, i, &r, me, from, &mut rng, &mut told);
            told.len()
        };
        for answer in [status::ACCEPTED, status::REFUSED, status::COUNTER] {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            d.send(Message::new(NON_AGGRESSION_PACT, a.id, b.id, 3, false))
                .unwrap();
            read(&mut d, 1);
            let pair = (b.id, a.id);
            d.counter(pair, 0, 3, wanted.clone()).unwrap();
            // A change of mind leaves no counter-offer behind.
            d.reply(b.id, a.id, 0, status::REFUSED, 3).unwrap();
            assert!(d.relations[0].sides[1].read[0].counter.is_empty());
            d.counter(pair, 0, 3, wanted.clone()).unwrap();
            assert!(settle_replies(&mut d, &r, &parties, &mut GameRng::new(0)).is_empty());
            assert_eq!(read(&mut d, 0), 1, "the sender hears of it");
            // Only the other empire can make one.
            let own = (a.id, b.id);
            assert!(d.counter(own, 0, 3, wanted.clone()).is_err());
            if answer != status::COUNTER {
                d.reply(a.id, b.id, 0, answer, 3).unwrap();
            }
            let moved = settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
            let kept = |d: &Diplomacy| d.relations[0].treaty.is_some();
            match answer {
                status::ACCEPTED => {
                    assert_eq!(moved.len(), 1);
                    assert_eq!((moved[0].from, moved[0].to), (a.id, b.id));
                    assert_eq!(moved[0].items, wanted);
                }
                _ => assert!(moved.is_empty()),
            }
            assert!(!kept(&d), "the other empire reads the answer first");
            let heard = usize::from(answer != status::COUNTER);
            assert_eq!(read(&mut d, 1), heard);
            assert!(settle_replies(&mut d, &r, &parties, &mut GameRng::new(0)).is_empty());
            assert_eq!(kept(&d), answer == status::ACCEPTED);
        }
    }

    #[test]
    fn a_treaty_proposed_and_accepted() {
        let mut r = rules();
        r.messages[usize::from(NON_AGGRESSION_PACT)] = moo3_data::rules::diplomacy::MessageRules {
            receive: moo3_data::rules::diplomacy::modifiers("CRTreaty+=-30"),
            accept: moo3_data::rules::diplomacy::modifiers("DiploPts+=40"),
            ongoing: moo3_data::rules::diplomacy::modifiers("DiploPts+=3"),
            ..Default::default()
        };
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.relations[0].relation = 0;
        d.relations[0].base = 0;
        d.send(Message::new(NON_AGGRESSION_PACT, a.id, b.id, 3, false))
            .unwrap();
        let mut rng = GameRng::new(2);
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        // Read: its `ReceiveMods` count, and the ten every new message
        // costs is climbed back the same turn. It waits for an answer.
        assert_eq!(d.relations[0].sides[1].reactions[0], -30);
        assert_eq!(d.relations[0].sides[1].reactions[1], 0);
        assert_eq!(d.relations[0].sides[1].read.len(), 1);
        assert!(d.reply(b.id, a.id, 1, status::ACCEPTED, 2).is_err());
        assert!(d.reply(a.id, b.id, 0, status::ACCEPTED, 2).is_err());
        d.reply(b.id, a.id, 0, status::ACCEPTED, 2).unwrap();
        d.relations[0].relation = 10;
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        // Accepted: the full 40 from 0 to 66.
        assert_eq!(d.relations[0].relation, 50);
        assert_eq!(d.relations[0].sides[0].inbox.len(), 1, "back to the sender");
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert_eq!(d.relations[0].sides[0].read.len(), 1);
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        assert!(d.relations[0].treaty.is_some());
        assert!(d.hostile(a.id, b.id), "the stance changes in the next turn");
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert_eq!(d.relations[0].stance, Stance::Treaty);
        assert!(!d.hostile(a.id, b.id));
        // War ends it.
        start_war(&mut d.relations[0]);
        assert!(d.relations[0].treaty.is_none());
        assert!(d.hostile(a.id, b.id));
    }

    #[test]
    fn unanswered_proposals_are_dropped_and_stalled_ones_come_back() {
        let mut r = rules();
        r.messages[usize::from(CEASE_FIRE)].receive =
            moo3_data::rules::diplomacy::modifiers("CRPeaceT+=-30");
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.send(Message::new(CEASE_FIRE, a.id, b.id, 3, false))
            .unwrap();
        let mut rng = GameRng::new(4);
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        d.reply(b.id, a.id, 0, status::STALL, 5).unwrap();
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        assert_eq!(d.relations[0].sides[1].inbox.len(), 1);
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert_eq!(d.relations[0].sides[1].flags & 0x200, 0x200);
        // A stalled message keeps its answer until it gets another.
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        assert_eq!(d.relations[0].sides[1].inbox.len(), 1);
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        d.reply(b.id, a.id, 0, status::NO_ANSWER, 3).unwrap();
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        let rel = &d.relations[0];
        assert!(rel
            .sides
            .iter()
            .all(|s| s.inbox.is_empty() && s.read.is_empty()));
        assert!(rel.peace.is_none());
    }

    /// A proposal its reader gives no order about is gone when the next
    /// turn's answers are settled (`0x5b5000`: any status above 6 counts as
    /// no answer). Its sender hears nothing, neither side pays for it, and
    /// the sender may write again at once.
    #[test]
    fn a_proposal_left_alone_is_gone_the_turn_after() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        let mut rng = GameRng::new(4);
        let mut turn = |d: &mut Diplomacy| {
            let mut told = Vec::new();
            let rel = &mut d.relations[0];
            relation_turn(rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut told);
            told
        };
        for _ in 0..2 {
            d.send(Message::new(ECONOMIC_TRADE, a.id, b.id, 3, false))
                .unwrap();
            turn(&mut d);
            let read = &d.relations[0].sides[1].read;
            assert_eq!(read.len(), 1, "only this turn's");
            assert_eq!(read[0].status, status::NEW);

            let before = d.relations[0].clone();
            let moved = settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
            assert!(moved.is_empty());
            let rel = &d.relations[0];
            assert_eq!(rel.relation, before.relation);
            assert!(rel.trade.is_empty());
            for (s, was) in rel.sides.iter().zip(&before.sides) {
                assert!(s.inbox.is_empty() && s.read.is_empty());
                assert_eq!(s.casus_belli, was.casus_belli);
                assert_eq!(s.reactions, was.reactions);
                assert_eq!(s.flags, was.flags);
            }
        }
        assert!(turn(&mut d).is_empty());
        assert!(d.relations[0].sides.iter().all(|s| s.read.is_empty()));
    }

    fn loss_rules() -> DiplomacyRules {
        let mut r = rules();
        r.war_loss = [2.0, 1.0, 4.0, 0.01, 4.0, 1.5, 1.0];
        r.war_loss_means_war = [0.0, 0.0, 0.0, 0.0, 1.0];
        r
    }

    #[test]
    fn war_losses_raise_the_victims_grievance() {
        let r = loss_rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.stance = Stance::War;
        rel.sides[0].losses.troops = 8;
        let mut thanks = Vec::new();
        war_losses(&mut rel, 0, &r, &a, &b, &mut thanks);
        // 8 x 2 = 16, root 4, x 1.5.
        assert_eq!(rel.sides[0].war_score, Fixed::from_int(16));
        assert_eq!(rel.sides[0].casus_belli, 6);
        assert_eq!(rel.sides[0].means_war, 0, "already at war");
        assert_eq!(thanks.len(), 1);
        assert_eq!(thanks[0].by, b.id);
        assert_eq!(thanks[0].points.value, Fixed::from_int(4));
        // In a holy war the same losses lower it: 6 the other way, a
        // third of it when falling.
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.stance = Stance::War;
        rel.sides[0].border_policy = HOLY_WAR_FRONT;
        rel.sides[0].losses.troops = 8;
        war_losses(&mut rel, 0, &r, &a, &b, &mut Vec::new());
        assert_eq!(rel.sides[0].war_score, Fixed::from_int(16));
        assert_eq!(rel.sides[0].casus_belli, -2);
        // Only the victim's own policy counts.
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.stance = Stance::War;
        rel.sides[1].border_policy = HOLY_WAR_FRONT;
        rel.sides[0].losses.troops = 8;
        war_losses(&mut rel, 0, &r, &a, &b, &mut Vec::new());
        assert_eq!(rel.sides[0].casus_belli, 6);
        // Not at war: the grievance goes down, and a lost planet means war.
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.sides[1].losses.planets = 1;
        war_losses(&mut rel, 1, &r, &b, &a, &mut thanks);
        assert_eq!(rel.sides[1].casus_belli, -1, "-3 a third when falling");
        assert_eq!(rel.sides[1].means_war, 1);
        // Nothing lost, nothing happens.
        let mut rel = new_relation(&r, &a, &b, 1);
        war_losses(&mut rel, 0, &r, &a, &b, &mut thanks);
        assert_eq!(thanks.len(), 2);
    }

    #[test]
    fn the_enemy_of_my_enemy() {
        let mut r = loss_rules();
        // No drift, so only the points move the relation.
        r.gravitation = [0; 10];
        let (a, b, c) = (party(0, 0, 0), party(1, 0, 0), party(2, 0, 0));
        let parties = [a.clone(), b.clone(), c.clone()];
        let run = |troops: i32| {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            establish(&mut d, &r, &a, &c, 1);
            establish(&mut d, &r, &b, &c, 1);
            for (x, y) in [(a.id, b.id), (a.id, c.id)] {
                start_war(d.relation_mut(x, y).unwrap());
            }
            d.record_loss(a.id, b.id, |l| l.troops = troops);
            let mut rng = GameRng::new(3);
            diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
            d.relation(b.id, c.id).unwrap().relation
        };
        // Empire 1 hurt empire 0, which is at war with empire 2: 1 and 2
        // grow closer by the root of 16.
        assert_eq!(run(8), run(0) + 4);
    }

    fn terms() -> TradeTerms {
        TradeTerms {
            min_max_value: 20,
            base: 0.01,
            same_species: 0.0025,
            same_series: 0.0025,
            share_system: 0.005,
            one_jump_away: 0.0025,
            starting: -0.1,
            improvement_req: 1.25,
        }
    }

    #[test]
    fn trade_agreements_are_sized_in_steps() {
        let mut a = party(0, 0, 0);
        let mut b = party(1, 0, 0);
        a.gross_product = 1000;
        b.gross_product = 3000;
        // Same species and series: 0.015 x 1000 = 15, one step of 20.
        let (size, value) = trade_size(&terms(), false, &a, &b);
        assert_eq!(size, 20);
        assert_eq!(value, fixed_from_f64(-0.1));
        b.species = 1;
        b.series = 2;
        a.gross_product = 4000;
        b.gross_product = 5000;
        // 0.01 x 4000 is a hair under 40 in fixed point: two steps.
        assert_eq!(trade_size(&terms(), false, &a, &b).0, 40);
        // Research agreements go by research points.
        a.research = 100;
        b.research = 900;
        assert_eq!(trade_size(&terms(), true, &a, &b).0, 20);
        // Neighbours trade more: 0.01 + 2 x 0.005 + 1 x 0.0025 of 4000 is
        // 90, five steps. The receiver's sets count, not the sender's.
        let stars = |v: &[u32]| v.iter().map(|&s| moo3_core::StarId(s)).collect::<Vec<_>>();
        a.stars.systems = stars(&[1, 2, 3, 4]);
        b.stars.shared = stars(&[1, 2, 3]);
        b.stars.near = stars(&[4, 9]);
        assert_eq!(trade_size(&terms(), false, &a, &b).0, 100);
        assert_eq!(trade_size(&terms(), false, &b, &a).0, 40);
        // Improving: the new 20 starts at -0.1, the old 20 keeps 0.5.
        let mut old = Message::new(ECONOMIC_TRADE, a.id, b.id, 3, false);
        old.size = 20;
        old.value = Fixed::ONE.div_int(2);
        let mut new = Message::new(IMPROVE_ECONOMIC_TRADE, a.id, b.id, 3, false);
        new.size = 40;
        improve(&mut old, &new, &[terms(), terms()]);
        assert_eq!(old.size, 40);
        assert_eq!(
            old.value,
            (fixed_from_f64(-0.1) * Fixed::from_int(20) + Fixed::from_int(10)).div_int(40)
        );
    }

    #[test]
    fn trade_agreements_pay() {
        let r = rules();
        let mut a = party(0, 0, 0);
        let mut b = party(1, 0, 0);
        a.gross_product = 1000;
        b.gross_product = 2000;
        b.mods
            .push(Tag::new("TradeAmt"), Combine::Add, Fixed::from_int(5));
        b.mods
            .push(Tag::new("TradeAmt"), Combine::Mul, Fixed::from_int(2));
        let mut rel = new_relation(&r, &a, &b, 1);
        let mut m = Message::new(ECONOMIC_TRADE, a.id, b.id, 3, false);
        m.size = 40;
        m.value = Fixed::ONE.div_int(2);
        rel.trade.push(m);
        rel.relation = 0;
        let mut gains = Vec::new();
        let mut rng = GameRng::new(5);
        let before = rel.relation;
        trade_turn(&mut rel, 0, &a, &b, &mut rng, &mut gains);
        let t = &rel.trade[0];
        assert!(
            t.value >= Fixed::ONE.div_int(2),
            "relation 0 never moves it down"
        );
        let pay = Fixed::from_raw(t.value.raw() * 40).trunc();
        // The receiver first, with its own trade modifiers.
        assert_eq!(gains[0].empire, b.id);
        assert_eq!(gains[0].income, (pay + 5) * 2);
        assert_eq!(gains[1].income, pay);
        assert!(rel.relation > before, "goodwill");
        // The value stays within -1 and 1.
        rel.trade[0].value = Fixed::ONE;
        trade_turn(&mut rel, 0, &a, &b, &mut rng, &mut gains);
        assert_eq!(rel.trade[0].value, Fixed::ONE);

        // Research: no more than the smaller empire makes.
        a.research = 7;
        b.research = 50;
        let mut m = Message::new(RESEARCH_TRADE, a.id, b.id, 3, false);
        m.size = 40;
        m.value = Fixed::ONE.div_int(2);
        rel.trade = vec![m];
        let mut gains = Vec::new();
        trade_turn(&mut rel, 0, &a, &b, &mut rng, &mut gains);
        assert_eq!(gains.len(), 2);
        assert!(gains.iter().all(|g| g.research == 7 && g.income == 0));
        // A loss comes out of income instead.
        rel.trade[0].value = -Fixed::ONE;
        let mut gains = Vec::new();
        trade_turn(&mut rel, 0, &a, &b, &mut rng, &mut gains);
        assert!(gains.iter().all(|g| g.income < 0 && g.research == 0));
    }

    #[test]
    fn an_intelligence_agreement_only_shares_exploration() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        let mut m = Message::new(INTELLIGENCE_TRADE, b.id, a.id, 3, false);
        m.size = 40;
        m.value = Fixed::ONE.div_int(2);
        rel.trade.push(m);
        let before = rel.clone();
        let mut gains = Vec::new();
        let (mut rng, mut same) = (GameRng::new(5), GameRng::new(5));
        let sharing = ongoing(&mut rel, &r, &a, &b, &mut rng, &mut gains);
        assert_eq!(sharing, Some((b.id, a.id)), "the sender first");
        assert_eq!(rel, before, "its value stays");
        assert!(gains.is_empty());
        assert_eq!(rng.range_i64(1, 1000), same.range_i64(1, 1000), "no dice");
    }

    #[test]
    fn an_open_border_raises_only_a_later_economic_agreement() {
        let r = rules();
        let (mut a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        a.gross_product = 1000;
        b.gross_product = 1000;
        let paid = |kinds: [u8; 2]| {
            let mut rel = new_relation(&r, &a, &b, 1);
            for k in kinds {
                let mut m = Message::new(k, a.id, b.id, 3, false);
                m.size = 100;
                m.value = Fixed::ONE;
                m.mods = vec![Vec::new(); 4];
                if k == OPEN_BORDER_TRADE {
                    m.mods[3].push(Rolled {
                        tag: Tag::new("TradeAmt"),
                        op: Op::Mul,
                        value: Fixed::from_int(13).div_int(10),
                    });
                }
                rel.trade.push(m);
            }
            let mut gains = Vec::new();
            ongoing(&mut rel, &r, &a, &b, &mut GameRng::new(5), &mut gains);
            assert!(rel.trade_mult > Fixed::ONE);
            gains[0].income
        };
        assert_eq!(paid([ECONOMIC_TRADE, OPEN_BORDER_TRADE]), 100);
        assert!(paid([OPEN_BORDER_TRADE, ECONOMIC_TRADE]) >= 129);
    }

    /// The shipped figures: 0.6 for sanctions, 0.1 for an embargo and 1.3 for an open
    /// border.
    fn punishing_rules() -> DiplomacyRules {
        use moo3_data::rules::diplomacy::modifiers;
        let mut r = rules();
        r.gravitation = [0; 10];
        r.sanctions_act = true;
        r.raised_sanctions_own_row = true;
        for (kind, list) in [
            (IMPOSE_SANCTIONS, "TradeAmt*=0.6"),
            (SANCTIONS_TO_EMBARGO, "TradeAmt*=0.1"),
            (IMPOSE_EMBARGO, "TradeAmt*=0.1"),
            (OPEN_BORDER_TRADE, "TradeAmt*=1.3"),
        ] {
            r.messages[usize::from(kind)].ongoing = modifiers(list);
        }
        r
    }

    /// In version 1.3 an open border raises an economic agreement, whichever is older, and
    /// alone it raises nothing.
    #[test]
    fn in_1_3_an_open_border_raises_an_older_agreement_too() {
        let r = punishing_rules();
        let (mut a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        (a.gross_product, b.gross_product) = (1000, 1000);
        let paid = |kinds: &[u8]| {
            let mut rel = new_relation(&r, &a, &b, 1);
            for &k in kinds {
                let mut m = Message::new(k, a.id, b.id, 3, false);
                (m.size, m.value) = (100, Fixed::ONE);
                m.roll_lists(&r, &mut GameRng::new(1));
                rel.trade.push(m);
            }
            let mut gains = Vec::new();
            ongoing(&mut rel, &r, &a, &b, &mut GameRng::new(5), &mut gains);
            assert_eq!(rel.trade_mult, rel.trade_share());
            (gains.first().map_or(0, |g| g.income), rel.trade_share())
        };
        let raised = paid(&[ECONOMIC_TRADE, OPEN_BORDER_TRADE]);
        assert!((129..=130).contains(&raised.0), "{raised:?}");
        assert_eq!(paid(&[OPEN_BORDER_TRADE, ECONOMIC_TRADE]), raised);
        assert_eq!(paid(&[ECONOMIC_TRADE]), (100, Fixed::ONE));
        assert_eq!(paid(&[OPEN_BORDER_TRADE]), (0, Fixed::ONE));
    }

    /// What an embargo costs the relation each turn counts once too, and no longer than it
    /// lasts.
    #[test]
    fn in_1_3_a_raised_embargo_sours_once_and_until_it_ends() {
        use moo3_data::rules::diplomacy::modifiers;
        let mut r = punishing_rules();
        for kind in [SANCTIONS_TO_EMBARGO, IMPOSE_EMBARGO] {
            r.messages[usize::from(kind)].ongoing = modifiers("DiploPts+=-3,TradeAmt*=0.1");
        }
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let fall = |flags: u32, rules: &DiplomacyRules| {
            let mut rel = new_relation(rules, &a, &b, 1);
            rel.relation = 0;
            for kind in [IMPOSE_EMBARGO, SANCTIONS_TO_EMBARGO] {
                let mut m = Message::new(kind, a.id, b.id, 3, false);
                m.roll_lists(rules, &mut GameRng::new(1));
                rel.pronouncements.push(m);
            }
            rel.sides[0].flags = flags;
            let (rng, gains) = (&mut GameRng::new(5), &mut Vec::new());
            ongoing(&mut rel, rules, &a, &b, rng, gains);
            -rel.relation
        };
        let original = DiplomacyRules {
            sanctions_act: false,
            ..r.clone()
        };
        let once = fall(EMBARGO, &r);
        assert!(once > 0);
        assert!(fall(EMBARGO, &original) > once);
        assert_eq!(fall(0, &r), 0);
        assert!(fall(0, &original) > 0, "the original's goes on");
    }

    /// In version 1.3 each empire's sanctions or embargo count once, however they came
    /// about, and are over when they are ended.
    #[test]
    fn in_1_3_punishments_count_once_and_end() {
        let r = punishing_rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let share = |sent: &[(u8, &Party, &Party)]| {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            let mut rng = GameRng::new(8);
            for (kind, from, to) in sent {
                d.send(Message::new(*kind, from.id, to.id, 3, false))
                    .unwrap();
                let rel = &mut d.relations[0];
                let (gains, reports) = (&mut Vec::new(), &mut Vec::new());
                relation_turn(rel, &r, &a, &b, &mut rng, gains, reports);
                settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
            }
            let share = d.relations[0].trade_share();
            (share * Fixed::from_int(1000)).round()
        };
        let (sanctions, raise, embargo) = (IMPOSE_SANCTIONS, SANCTIONS_TO_EMBARGO, IMPOSE_EMBARGO);
        assert_eq!(share(&[]), 1000);
        assert_eq!(share(&[(sanctions, &a, &b)]), 600);
        assert_eq!(share(&[(embargo, &a, &b)]), 100);
        assert_eq!(share(&[(sanctions, &a, &b), (embargo, &a, &b)]), 100);
        let raised = [(sanctions, &a, &b), (raise, &a, &b)];
        assert_eq!(share(&raised), 100, "not 10");
        let then = |kind| [raised[0], raised[1], (kind, &a, &b)];
        assert_eq!(share(&then(END_EMBARGO)), 1000, "it ends");
        assert_eq!(share(&then(EASE_EMBARGO)), 600);
        assert_eq!(share(&[(sanctions, &a, &b), (END_SANCTIONS, &a, &b)]), 1000);
        // Each of the two punishes the other.
        assert_eq!(share(&[(sanctions, &a, &b), (sanctions, &b, &a)]), 360);
        // One empire cannot end what the other has.
        assert_eq!(share(&[(sanctions, &a, &b), (END_SANCTIONS, &b, &a)]), 600);
    }

    #[test]
    fn promises_are_kept() {
        use moo3_data::rules::diplomacy::{modifiers, ThirdPartyPromise};
        let mut r = rules();
        r.third_party = vec![ThirdPartyPromise::default(); 9];
        r.third_party[0].between = modifiers("DiploPts+=12");
        r.third_party[0].third = modifiers("DiploPts+=-9");
        let parties = [party(0, 0, 0), party(1, 0, 0), party(2, 0, 0)];
        let mut d = Diplomacy::default();
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            establish(&mut d, &r, &parties[a], &parties[b], 1);
        }
        for r in &mut d.relations {
            r.relation = 0;
        }
        let [a, b, c] = [0, 1, 2].map(EmpireId);
        let mut rng = GameRng::new(4);
        // Tribute is paid at once, and stays.
        keep_promise(
            &mut d,
            &r,
            &parties,
            (b, a),
            (PAY_TRIBUTE, None),
            9,
            &mut rng,
        );
        let pair = d.relation(a, b).unwrap();
        assert_eq!(pair.pronouncements[0].tribute, 9, "its amount");
        assert_eq!(pair.side(b).unwrap().flags, PAYS_TRIBUTE);
        assert_eq!(pair.side(a).unwrap().flags, GETS_TRIBUTE);
        assert_eq!(pair.pronouncements.len(), 1);
        keep_promise(
            &mut d,
            &r,
            &parties,
            (a, b),
            (END_THEIR_TRIBUTE, None),
            0,
            &mut rng,
        );
        let pair = d.relation_mut(a, b).unwrap();
        assert!(pair.sides.iter().all(|s| s.flags == 0));
        assert!(pair.pronouncements.is_empty());
        pair.relation = 0;
        // Sanctions on a third empire wait for it to read them, and it
        // blames the empire they were promised to.
        let promise = (IMPOSE_SANCTIONS, Some(c));
        keep_promise(&mut d, &r, &parties, (a, b), promise, 0, &mut rng);
        assert!(d.relation(a, b).unwrap().relation > 0);
        assert!(d.relation(b, c).unwrap().relation < 0);
        let wronged = d.relation(a, c).unwrap();
        assert_eq!(wronged.relation, 0);
        let inbox = &wronged.side(c).unwrap().inbox;
        assert_eq!((inbox[0].kind, inbox[0].from), (IMPOSE_SANCTIONS, a));
    }

    #[test]
    fn sanctions_and_embargoes() {
        use moo3_data::rules::diplomacy::{modifiers, MessageRules};
        let mut r = rules();
        r.gravitation = [0; 10];
        let mods = |ongoing: &str| MessageRules {
            ongoing: modifiers(ongoing),
            ..Default::default()
        };
        r.messages[usize::from(IMPOSE_SANCTIONS)] = mods("TradeAmt*=0.5");
        r.messages[usize::from(IMPOSE_EMBARGO)] = mods("TradeAmt*=0");
        let (mut a, mut b) = (party(0, 0, 0), party(1, 0, 0));
        a.gross_product = 100;
        b.gross_product = 100;
        let parties = [a.clone(), b.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.relations[0].relation = 0;
        d.relations[0].base = 0;
        let mut t = Message::new(ECONOMIC_TRADE, a.id, b.id, 3, false);
        t.size = 40;
        t.value = Fixed::ONE;
        d.relations[0].trade.push(t);
        let mut rng = GameRng::new(8);
        let mut turn = |d: &mut Diplomacy| {
            let mut gains = Vec::new();
            relation_turn(
                &mut d.relations[0],
                &r,
                &a,
                &b,
                &mut rng,
                &mut gains,
                &mut Vec::new(),
            );
            settle_replies(d, &r, &parties, &mut GameRng::new(0));
            gains.first().map_or(0, |g| g.income)
        };
        assert_eq!(turn(&mut d), 40, "nothing in the way");
        d.send(Message::new(IMPOSE_SANCTIONS, b.id, a.id, 3, false))
            .unwrap();
        // Read this turn (after the agreement paid), kept when settled.
        assert_eq!(turn(&mut d), 40);
        assert_eq!(d.relations[0].sides[1].flags, SANCTIONS);
        assert_eq!(d.relations[0].pronouncements.len(), 1);
        assert_eq!(turn(&mut d), 20, "sanctions halve it");
        d.send(Message::new(SANCTIONS_TO_EMBARGO, b.id, a.id, 3, false))
            .unwrap();
        turn(&mut d);
        assert_eq!(d.relations[0].sides[1].flags, EMBARGO);
        let kinds: Vec<u8> = d.relations[0]
            .pronouncements
            .iter()
            .map(|m| m.kind)
            .collect();
        assert_eq!(kinds, [IMPOSE_EMBARGO, SANCTIONS_TO_EMBARGO]);
        assert_eq!(turn(&mut d), 0, "an embargo stops it");
        d.send(Message::new(END_EMBARGO, b.id, a.id, 3, false))
            .unwrap();
        turn(&mut d);
        assert_eq!(d.relations[0].sides[1].flags, 0);
        // The embargo is gone, but not the message that raised the sanctions,
        // which weighs the same.
        let kept = &mut d.relations[0].pronouncements;
        assert!(kept.iter().all(|m| m.kind != IMPOSE_EMBARGO));
        assert_eq!(turn(&mut d), 0);
        d.relations[0]
            .pronouncements
            .retain(|m| m.kind != SANCTIONS_TO_EMBARGO);
        assert_eq!(turn(&mut d), 40);
        // Ending all trade agreements breaks an oath.
        d.send(Message::new(END_TRADE_AGREEMENTS, b.id, a.id, 3, true))
            .unwrap();
        turn(&mut d);
        assert!(d.relations[0].trade.is_empty());
        assert_eq!(d.relations[0].sides[1].flags, DECLARED_JUSTIFIED_WAR);
    }

    #[test]
    fn tribute() {
        let mut r = rules();
        r.gravitation = [0; 10];
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.relations[0].relation = 0;
        d.relations[0].base = 0;
        d.send(Message::new(PAY_TRIBUTE, a.id, b.id, 3, false))
            .unwrap();
        let mut rng = GameRng::new(1);
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        let rel = &d.relations[0];
        // (200 - 0) / 2 = 100 points, damped to a third past 66.
        assert!(rel.relation > 66, "{}", rel.relation);
        // The receiver's casus belli rises by (200 - 0) / 2, damped too.
        assert!(rel.sides[1].casus_belli > 66);
        assert_eq!(rel.sides[0].flags, PAYS_TRIBUTE);
        assert_eq!(rel.sides[1].flags, GETS_TRIBUTE);
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(0));
        assert_eq!(d.relations[0].pronouncements.len(), 1, "kept");
        // The receiver lets the payer off.
        d.send(Message::new(END_THEIR_TRIBUTE, b.id, a.id, 3, false))
            .unwrap();
        relation_turn(
            &mut d.relations[0],
            &r,
            &a,
            &b,
            &mut rng,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        let rel = &d.relations[0];
        assert_eq!((rel.sides[0].flags, rel.sides[1].flags), (0, 0));
        assert!(rel.pronouncements.is_empty());
    }

    #[test]
    fn a_kept_tribute_adds_to_both_totals_each_turn() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        let mut m = Message::new(PAY_TRIBUTE, a.id, b.id, 3, true);
        m.status = status::DONE;
        m.tribute = 40;
        d.relations[0].pronouncements.push(m);
        let mut rng = GameRng::new(1);
        for turn in 1..=2 {
            let mut gains = Vec::new();
            relation_turn(
                &mut d.relations[0],
                &r,
                &a,
                &b,
                &mut rng,
                &mut gains,
                &mut Vec::new(),
            );
            let sum = |id: EmpireId, f: fn(&Gain) -> i64| -> i64 {
                gains.iter().filter(|g| g.empire == id).map(f).sum()
            };
            assert_eq!(sum(a.id, |g| g.tribute_paid), 40, "turn {turn}");
            assert_eq!(sum(b.id, |g| g.tribute_received), 40);
            assert_eq!(sum(a.id, |g| g.tribute_received), 0);
            // No money moves with it.
            assert!(gains.iter().all(|g| g.income == 0));
        }
    }

    #[test]
    fn an_accepted_surrender_carries_a_tribute() {
        let r = rules();
        let (mut a, b) = (party(0, 0, 0), party(1, 0, 0));
        a.taxes = 1000;
        let parties = [a.clone(), b.clone()];
        for (kind, lo, hi) in [
            (CONDITIONAL_SURRENDER, 10, 30),
            (UNCONDITIONAL_SURRENDER, 30, 70),
        ] {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            let mut m = Message::new(kind, a.id, b.id, 3, false);
            m.status = status::ACCEPTED;
            d.relations[0].sides[1].read.push(m);
            settle_replies(&mut d, &r, &parties, &mut GameRng::new(4));
            let back = &d.relations[0].sides[0].inbox;
            assert_eq!(back.len(), 1, "back to the sender");
            let t = back[0].tribute;
            assert!((lo..=hi).contains(&t), "{kind}: {t}");
            // Kept by the sender, it pays every turn.
            settle_replies(&mut d, &r, &parties, &mut GameRng::new(4));
        }
        // Refused, or another peace, carries none.
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        let mut m = Message::new(CEASE_FIRE, a.id, b.id, 3, false);
        m.status = status::ACCEPTED;
        d.relations[0].sides[1].read.push(m);
        settle_replies(&mut d, &r, &parties, &mut GameRng::new(4));
        assert_eq!(d.relations[0].sides[0].inbox[0].tribute, 0);
        assert_eq!(
            surrender_tribute(CONDITIONAL_SURRENDER, 0, &mut GameRng::new(1)),
            0
        );
    }

    #[test]
    fn a_promised_tribute_pays_the_senders_worth_over_18() {
        use crate::exchange::{Goods, Item};
        let item = |worth| Item {
            goods: Goods::Promise {
                kind: PAY_TRIBUTE,
                against: None,
            },
            worth,
        };
        // Offered: 18 times the tribute to the sender, who pays it.
        assert_eq!(promised_tribute(&item([18 * 7, 12 * 7])), 7);
        // Asked for: the sender's worth is 12 times it, so two thirds.
        assert_eq!(promised_tribute(&item([12 * 9, 18 * 9])), 6);
        let other = Item {
            goods: Goods::Tech(3),
            worth: [180, 0],
        };
        assert_eq!(promised_tribute(&other), 0);
    }

    #[test]
    fn the_reply_roll() {
        let mut r = rules();
        r.emphasis = [60, 30, 10, 5, 10, 30, 60];
        r.missed_by = [1.0, 0.4, 0.0, -0.2, -0.4, -0.6, -0.8];
        r.messages[usize::from(CEASE_FIRE)] = moo3_data::rules::diplomacy::MessageRules {
            max_refuse: 34,
            max_no_answer: 44,
            max_stall: 54,
            max_counter: 64,
            ..Default::default()
        };
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.sides[1].casus_belli = 101;
        rel.sides[1].reactions[1] = 7;
        let m = Message::new(CEASE_FIRE, a.id, b.id, 3, false);
        // (101 + 1) / 2 + 7.
        assert_eq!(message_value(&rel, &m), 58);
        let mut counts = [0; 5];
        let mut rng = GameRng::new(9);
        for _ in 0..400 {
            let (answer, emphasis) = reply_roll(&r, &rel, &m, &mut rng);
            assert!((1..=6).contains(&emphasis));
            counts[usize::from(answer)] += 1;
        }
        // 1 to 100 plus 58 plus at most 5: from 59 up, so only counter or
        // accept.
        assert_eq!(counts[..3], [0, 0, 0]);
        assert!(counts[3] > 0 && counts[4] > counts[3], "{counts:?}");
    }

    #[test]
    fn proposal_counters_rest_on_the_last_kind_sent() {
        let mut s = Side::default();
        count_proposals(&mut s);
        assert_eq!(s.proposal_turns, [6, 6, 6, 6]);
        s.last_sent = NON_AGGRESSION_PACT;
        count_proposals(&mut s);
        count_proposals(&mut s);
        assert_eq!(s.proposal_turns, [8, 0, 8, 8]);
        s.last_sent = ATTABOY;
        count_proposals(&mut s);
        assert_eq!(s.proposal_turns, [9, 1, 9, 9]);
    }

    #[test]
    fn the_last_kind_sent_is_forgotten_the_turn_after() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.send(Message::new(NON_AGGRESSION_PACT, a.id, b.id, 3, false))
            .unwrap();
        count_proposals(&mut d.relations[0].sides[0]);
        assert_eq!(d.relations[0].sides[0].last_sent, NON_AGGRESSION_PACT);
        assert_eq!(d.relations[0].sides[0].proposal_turns, [6, 0, 6, 6]);
        for turns in 1..4 {
            d.start_turn();
            count_proposals(&mut d.relations[0].sides[0]);
            assert_eq!(d.relations[0].sides[0].last_sent, 0);
            assert_eq!(d.relations[0].sides[0].proposal_turns[1], turns);
        }
    }

    #[test]
    fn only_the_low_flags_outlive_the_turn() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        let side = &mut d.relations[0].sides[0];
        side.flags = SANCTIONS | GETS_TRIBUTE | DEMANDED | 0x200 | DECLARED_WAR;
        d.start_turn();
        assert_eq!(d.relations[0].sides[0].flags, SANCTIONS | GETS_TRIBUTE);
    }

    /// A seed whose first roll of 1 to 100 is (or is not) 1.
    fn seed_rolling_one(one: bool) -> u64 {
        (0..10_000)
            .find(|&s| (GameRng::new(s).range_i64(1, 101) == 1) == one)
            .unwrap()
    }

    #[test]
    fn ending_an_enforced_peace_by_war_costs_moral_outrage() {
        let mut r = rules();
        r.gravitation = [0; 10];
        let p = |t: &str| moo3_data::modifier::parse_one(t).unwrap();
        // EndEnforcedPeace: NonSenate, Senate, SenateBanned.
        r.moral_outrage = vec![[
            vec![p("CRDipGon+=-40")],
            vec![p("CRDipGon+=-60")],
            vec![p("CRDipGon+=-90")],
        ]];
        let (a, b, c) = (party(0, 0, 0), party(1, 0, 0), party(2, 0, 0));
        let parties = [a.clone(), b.clone(), c.clone()];
        let fresh = || {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            establish(&mut d, &r, &a, &c, 1);
            establish(&mut d, &r, &b, &c, 1);
            d
        };
        // No peace held: war costs nothing.
        let mut d = fresh();
        assert!(!start_war(d.relation_mut(a.id, b.id).unwrap()));
        // A peace held is dropped and reported.
        let rel = d.relation_mut(a.id, b.id).unwrap();
        rel.peace = Some(Message::new(CEASE_FIRE, a.id, b.id, 3, true));
        rel.peace_turns = 4;
        assert!(start_war(rel));
        assert!(rel.peace.is_none() && rel.peace_turns == 0);
        // The chance is 1 in 100: only a roll of 1 applies it, to every
        // empire in contact with the declarer, as its view of it.
        let o = Outrage {
            by: a.id,
            justified: false,
        };
        let cr =
            |d: &Diplomacy, x: EmpireId| d.relation(a.id, x).unwrap().side(x).unwrap().reactions[4];
        let mut d = fresh();
        end_enforced_peace(
            &mut d,
            &r,
            &parties,
            o,
            &mut GameRng::new(seed_rolling_one(false)),
        );
        assert_eq!(cr(&d, c.id), 0, "the roll missed");
        let mut d = fresh();
        end_enforced_peace(
            &mut d,
            &r,
            &parties,
            o,
            &mut GameRng::new(seed_rolling_one(true)),
        );
        assert_eq!((cr(&d, b.id), cr(&d, c.id)), (-40, -40));
        assert_eq!(d.relation(b.id, c.id).unwrap().sides[0].reactions[4], 0);
        // Halved with cause; the Senate column when both sit.
        let mut seated = parties.clone();
        seated[0].member = true;
        seated[2].member = true;
        let mut d = fresh();
        let o = Outrage {
            by: a.id,
            justified: true,
        };
        end_enforced_peace(
            &mut d,
            &r,
            &seated,
            o,
            &mut GameRng::new(seed_rolling_one(true)),
        );
        assert_eq!((cr(&d, b.id), cr(&d, c.id)), (-20, -30));
    }

    #[test]
    fn a_war_declared_in_an_enforced_peace_reports_the_outrage() {
        let r = rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        let rel = &mut d.relations[0];
        rel.peace = Some(Message::new(CEASE_FIRE, a.id, b.id, 3, true));
        rel.peace_turns = 5;
        rel.sides[0]
            .inbox
            .push(Message::new(DECLARE_WAR, b.id, a.id, 3, true));
        let mut rng = GameRng::new(1);
        let turned = relation_turn(rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut Vec::new());
        assert_eq!(rel.stance, Stance::War);
        assert_eq!(
            turned.outrage,
            [Outrage {
                by: b.id,
                justified: true
            }]
        );
        // Once an enforced peace runs out the peace agreed goes, so a later
        // war ends none.
        let rel = &mut d.relations[0];
        rel.stance = Stance::EnforcedPeace;
        rel.peace = Some(Message::new(CEASE_FIRE, a.id, b.id, 3, true));
        rel.peace_turns = 1;
        relation_turn(rel, &r, &a, &b, &mut rng, &mut Vec::new(), &mut Vec::new());
        assert_eq!(rel.stance, Stance::Neutral);
        assert!(rel.peace.is_none());
    }

    #[test]
    fn last_turns_war_score_is_kept() {
        let r = loss_rules();
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let mut rel = new_relation(&r, &a, &b, 1);
        rel.stance = Stance::War;
        rel.sides[0].losses.troops = 8;
        war_losses(&mut rel, 0, &r, &a, &b, &mut Vec::new());
        assert_eq!(rel.sides[0].last_war_score, Fixed::ZERO);
        rel.sides[0].losses.troops = 2;
        war_losses(&mut rel, 0, &r, &a, &b, &mut Vec::new());
        assert_eq!(rel.sides[0].last_war_score, Fixed::from_int(16));
        assert_eq!(rel.sides[0].war_score, Fixed::from_int(4));
    }

    #[test]
    fn war_counters_come_from_the_relations_turns() {
        let mut r = rules();
        r.gravitation = [0; 10];
        let (a, b, c) = (party(0, 0, 0), party(1, 0, 0), party(2, 0, 0));
        let parties = [a.clone(), b.clone(), c.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        establish(&mut d, &r, &a, &c, 1);
        establish(&mut d, &r, &b, &c, 0);
        // a fights b; c embargoes a and is out of contact with b, at war.
        start_war(d.relation_mut(a.id, b.id).unwrap());
        d.relation_mut(a.id, c.id).unwrap().sides[1].flags = EMBARGO;
        start_war(d.relation_mut(b.id, c.id).unwrap());
        assert_eq!(d.wars(a.id), 0, "nothing counted yet");
        let mut rng = GameRng::new(4);
        diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
        assert_eq!(d.counters[0], [1, 1, 0]);
        // b and c are at war but not in contact: not counted.
        assert_eq!(d.counters[1], [1, 0, 0]);
        assert_eq!(d.counters[2], [0, 0, 0]);
        // A war declared after the count is not seen until the next.
        start_war(d.relation_mut(a.id, c.id).unwrap());
        assert_eq!(d.wars(a.id), 1);
        // They add up until cleared (slot 9).
        diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
        assert_eq!(d.wars(a.id), 3);
        d.clear_counters();
        assert_eq!(d.wars(a.id), 0);
        assert_eq!(d.wars(EmpireId(9)), 0);
    }

    #[test]
    fn pronouncements_read_leave_messages_pending() {
        let mut r = rules();
        r.gravitation = [0; 10];
        let (a, b, c) = (party(0, 0, 0), party(1, 0, 0), party(2, 0, 0));
        let parties = [a.clone(), b.clone(), c.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        establish(&mut d, &r, &a, &c, 1);
        d.send(Message::new(IMPOSE_SANCTIONS, b.id, a.id, 3, false))
            .unwrap();
        d.send(Message::new(ATTABOY, c.id, a.id, 3, false)).unwrap();
        // A declaration of war has its own report.
        d.send(Message::new(DECLARE_WAR, a.id, b.id, 3, false))
            .unwrap();
        let mut rng = GameRng::new(4);
        diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
        let pending: Vec<EmpireId> = d
            .reports
            .iter()
            .filter(|x| x.kind == crate::reports::kind::PENDING_MESSAGES)
            .map(|x| x.empire)
            .collect();
        assert_eq!(pending, [a.id], "once, and not for the war");
        let last = d.reports.last().unwrap();
        assert_eq!(last.kind, crate::reports::kind::PENDING_MESSAGES);
        assert!(last.value1.is_none() && last.value2.is_none());
    }

    #[test]
    fn a_proposal_read_is_news_as_a_pronouncement_is() {
        let mut r = rules();
        r.gravitation = [0; 10];
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let read = |kinds: &[u8]| {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            d.relation_mut(a.id, b.id).unwrap().sides[0].proposal_turns = [5; 4];
            for &k in kinds {
                d.send(Message::new(k, b.id, a.id, 3, false)).unwrap();
            }
            let mut rng = GameRng::new(4);
            diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
            d
        };
        let d = read(&[ECONOMIC_TRADE]);
        let kinds: Vec<_> = d.reports.iter().map(|x| (x.empire, &*x.kind)).collect();
        assert_eq!(kinds, [(a.id, crate::reports::kind::PENDING_MESSAGES)]);
        let side = &d.relations[0].sides[0];
        // The wait before the reader proposes the same kind starts again.
        assert_eq!(side.proposal_turns, [6, 6, 0, 6]);
        // Ten off each core reaction, which the turn then gives back.
        assert_eq!(side.reactions, [0; 6]);
        // It waits for an answer; a pronouncement is done.
        assert_eq!(side.read[0].status, status::NEW);
        let d = read(&[ATTABOY, NON_AGGRESSION_PACT]);
        let side = &d.relations[0].sides[0];
        assert_eq!(side.read[0].status, status::DONE);
        assert_eq!(side.proposal_turns, [6, 0, 6, 6]);
        assert_eq!(side.reactions, [-10; 6], "twenty off, ten back");
    }

    /// `0x5b7ae0` marks the reader in its loop over the `ReceiveMods`.
    #[test]
    fn an_answer_about_trade_leaves_no_mark() {
        let mut r = rules();
        r.messages[usize::from(NON_AGGRESSION_PACT)].receive =
            moo3_data::rules::diplomacy::modifiers("CRTreaty+=-30");
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        for (kind, mark) in [(NON_AGGRESSION_PACT, DEMANDED), (ECONOMIC_TRADE, 0)] {
            let mut d = Diplomacy::default();
            establish(&mut d, &r, &a, &b, 1);
            let mut m = Message::new(kind, a.id, b.id, 3, false);
            (m.status, m.reply_emphasis) = (status::REFUSED, 6);
            d.relations[0].sides[0].inbox.push(m);
            let parties = [a.clone(), b.clone()];
            let mut rng = GameRng::new(4);
            diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
            assert_eq!(d.relations[0].sides[0].flags & DEMANDED, mark);
        }
    }

    /// The original neither drops nor refuses it (`0x5b3a20`): an offer
    /// made in peace is read beside the war declared the same turn.
    #[test]
    fn a_trade_offer_is_still_read_when_war_comes_with_it() {
        let mut r = rules();
        r.gravitation = [0; 10];
        let (a, b) = (party(0, 0, 0), party(1, 0, 0));
        let parties = [a.clone(), b.clone()];
        let mut d = Diplomacy::default();
        establish(&mut d, &r, &a, &b, 1);
        d.send(Message::new(IMPROVE_ECONOMIC_TRADE, b.id, a.id, 0, false))
            .unwrap();
        d.send(Message::new(DECLARE_WAR, a.id, b.id, 3, false))
            .unwrap();
        let mut rng = GameRng::new(4);
        diplomacy_turn(&mut d, &r, &parties, &PlanetCounts::default(), &mut rng);
        assert_eq!(d.relations[0].stance, Stance::War);
        let read = &d.relations[0].sides[0].read;
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].kind, IMPROVE_ECONOMIC_TRADE);
        // Unanswered, it is gone with the next orders.
        settle_replies(&mut d, &r, &parties, &mut rng);
        assert!(d.relations[0].sides[0].read.is_empty());
    }
}
