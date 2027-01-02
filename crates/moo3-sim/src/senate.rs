//! The Orion Senate (plan item 5.4): who sits in it, how many votes each
//! member has, the bills members propose, second and vote on, the laws
//! it passes, the punishments it hands out and its president. A port of
//! the senate object at `0x9593e4` and its turn (`0x5c21e0`); see
//! `docs/reverse-engineering/senate.md`.
//!
//! The New Orions are empire 0, in seat 2 and president at the start.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5c1d30: The computer's Senate orders (types 37 to 39).
// - 0x5c1f80: The computer's Senate orders (types 37 to 39).
// - 0x5c0c60: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c0cc0: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c1850: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c18d0: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c1950: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c1e50: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c2420: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c4210: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c4d00: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c4e00: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c4f00: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x5c5210: Seats, observers, punishments, laws in force and what a passed bill does.
// - 0x6ca730: Seats, observers, punishments, laws in force and what a passed bill does.

use std::collections::BTreeSet;

use moo3_core::{EmpireId, Fixed, GameRng};
use moo3_data::rules::senate::{LawRules, SenateRules};
use moo3_data::rules::DiplomacyRules;

use crate::diplomacy::{establish, relation_modifier, roll, Diplomacy, Party};
use crate::modifiers::{Combine, Entry, Modifiers, Tag};
use moo3_core::hash::{StableHash, StateHasher};

/// Empire slots the senate keeps.
pub const SLOTS: usize = 32;
/// Turns a president serves (`+0x54`).
pub const TERM: i64 = 20;
/// The laws that ban a weapon of ground battles: nuclear, biological and
/// chemical, as [`crate::ground::BattleSide::special`] has them.
const BANS: [&str; 3] = ["SenLaw20", "SenLaw21", "SenLaw22"];
/// Unrest for using a weapon, before its ban multiplies it. Version 1.3's own
/// choice, as the original has none: what the spy mission `CitizenFear` gives.
const WEAPON_UNREST: i64 = 5;
/// Turns a seconded bill is voted on (`+0x2e`, set to 3 by `0x5c1000`).
pub const VOTE_TURNS: u8 = 3;

/// An empire's seat (`+0x0c`, eight bytes each).
pub mod seat {
    /// Not in the senate.
    pub const OUT: i8 = -1;
    /// Readmitted after losing its seat: half the senate's trade, no
    /// votes.
    pub const OBSERVER: i8 = 0;
    pub const MEMBER: i8 = 1;
    /// The New Orions' permanent seat.
    pub const ORION: i8 = 2;
}

/// Punishments, by bit of [`Senate::punished`] (`0x918d20`).
pub mod punish {
    pub const SANCTIONS: u8 = 0;
    pub const EMBARGO: u8 = 1;
    pub const REDUCTION: u8 = 2;
    pub const ISOLATION: u8 = 3;
    pub const EXPULSION: u8 = 4;
    pub const LIMITED_WAR: u8 = 5;
    pub const TOTAL_WAR: u8 = 6;
}

/// What a proposal does (`0x5c3060` picks the class by its id). The
/// first thirteen are `OrionProposals` rows in order; the last two have
/// no row, so no modifiers.
pub mod kind {
    pub const MEMBERSHIP: u8 = 0;
    pub const COMMENDATION: u8 = 1;
    pub const CONDEMNATION: u8 = 2;
    pub const SANCTIONS: u8 = 3;
    pub const EMBARGO: u8 = 4;
    pub const ISOLATION: u8 = 5;
    pub const EXPULSION: u8 = 6;
    pub const LIMITED_WAR: u8 = 7;
    pub const TOTAL_WAR: u8 = 8;
    pub const CEASE_SANCTIONS: u8 = 9;
    pub const CEASE_EMBARGO: u8 = 10;
    pub const CEASE_LIMITED_WAR: u8 = 11;
    pub const CEASE_TOTAL_WAR: u8 = 12;
    pub const REDUCTION: u8 = 13;
    pub const CEASE_REDUCTION: u8 = 14;
    pub const COUNT: u8 = 15;
    /// Their ids, by kind.
    pub const IDS: [&str; COUNT as usize] = [
        "OSPFLMBR", "OSPCOMND", "OSPCONDM", "OSPECSAN", "OSPECEMB", "OSPDIPIS", "OSPEXSEN",
        "OSPLIMWR", "OSPTOTWR", "OSPCSECS", "OSPCSECE", "OSPCSLWR", "OSPCSTWR", "OSPMREDC",
        "OSPCSRDC",
    ];
}

/// A vote on a bill (`+0x20`, one per empire).
pub mod vote {
    /// Not voted yet: the member may still vote.
    pub const NONE: u8 = 0;
    /// Voted neither way; counted on neither side.
    pub const ABSTAIN: u8 = 1;
    pub const AGAINST: u8 = 2;
    pub const FOR: u8 = 3;
}

/// Which bill: a proposal, by [`kind`], or a law, by its `Orion Senate
/// Laws` row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BillId {
    Proposal(u8),
    Law(u16),
}

/// A bill before the senate, or a law in force (`tOrionSenateBill`,
/// `0xb8` bytes).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bill {
    pub id: BillId,
    /// `+0x18`: none for the laws the senate proposes itself.
    pub proposer: Option<EmpireId>,
    /// `+0x19`.
    pub seconder: Option<EmpireId>,
    /// `+0xb0`: the empire a proposal is about.
    pub target: Option<EmpireId>,
    /// `+0xb8`: the seat a membership proposal gives, or the punishment
    /// a proposal to cease one lifts.
    pub param: i8,
    /// `+0x1c`: 0 proposed, 1 waiting for a second, 2 and on voted.
    pub stage: u8,
    /// `+0x20`: each empire's [`vote`].
    pub votes: [u8; SLOTS],
    /// `+0xa0`, `+0xa2`: the votes for and against when counted.
    pub yes: i64,
    pub no: i64,
    /// `+0xa4`: turns a law has left.
    pub turns: i64,
    /// `+0xa8`, `+0xac`: the years ([`year`]) a law was put forward and
    /// came into force; 0 for a proposal.
    pub years: [i64; 2],
}

/// The year of a turn, by the original's count of turns (from 1): the
/// game's years a turn (`+0x28`, one and a half in every save seen) times
/// it, rounded down (the saves' laws of turns 37, 41, 61, 65 and 195).
pub fn year(turn: i64) -> i64 {
    turn * 3 / 2
}

impl Bill {
    pub fn new(id: BillId, proposer: Option<EmpireId>, target: Option<EmpireId>) -> Self {
        let param = match id {
            BillId::Proposal(kind::MEMBERSHIP) => seat::MEMBER,
            BillId::Proposal(kind::CEASE_SANCTIONS) => punish::SANCTIONS as i8,
            BillId::Proposal(kind::CEASE_EMBARGO) => punish::EMBARGO as i8,
            BillId::Proposal(kind::CEASE_REDUCTION) => punish::REDUCTION as i8,
            BillId::Proposal(kind::CEASE_LIMITED_WAR) => punish::LIMITED_WAR as i8,
            BillId::Proposal(kind::CEASE_TOTAL_WAR) => punish::TOTAL_WAR as i8,
            _ => 0,
        };
        Bill {
            id,
            proposer,
            seconder: None,
            target,
            param,
            stage: 0,
            votes: [vote::NONE; SLOTS],
            yes: 0,
            no: 0,
            turns: 0,
            years: [0; 2],
        }
    }
}

/// What an empire's seat earns this turn (`0x5c2230`): `au` goes straight
/// to the treasury (slot 276), `research` to this turn's points (slot
/// 307).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dues {
    pub empire: EmpireId,
    pub au: i64,
    pub research: i64,
}

/// What the votes count reads about an empire (`0x5c27f0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Holdings {
    /// Systems it holds a planet in (slot 182).
    pub systems: i64,
    /// Planets it owns (slot 181).
    pub planets: i64,
    /// Its population, whole points (slot 19).
    pub population: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Senate {
    /// Each empire's [`seat`].
    pub seats: [i8; SLOTS],
    /// Each empire's votes, counted every turn (`+0x0c` second word).
    pub votes: [i64; SLOTS],
    /// Bills before the senate (`+0x18`).
    pub bills: Vec<Bill>,
    /// Laws in force (`+0x24`).
    pub laws: Vec<Bill>,
    /// Each empire's [`punish`] bits (`+0x34`).
    pub punished: [u8; SLOTS],
    /// Who each empire votes for as president (`+0x48`).
    pub ballots: [Option<EmpireId>; SLOTS],
    /// `+0x50`: the New Orions at first.
    pub president: Option<EmpireId>,
    /// `+0x54`: turns until the next election.
    pub term: i64,
    /// `+0x40`: an election is under way.
    pub election: bool,
    /// `+0x58`, `+0x5c`: the two members with the most votes.
    pub leaders: [Option<EmpireId>; 2],
    /// `+0x3c`: turns until the senate puts a law forward.
    pub next_law: i64,
    /// The laws each empire ignores (the empire's map at `+0x6b8`), by
    /// `Orion Senate Laws` row. One stays here when the law lapses, so the
    /// empire ignores it again should it come back.
    pub ignored: BTreeSet<(EmpireId, u16)>,
    /// Situation reports raised by the bills, for the state to take; not
    /// hashed.
    pub reports: Vec<crate::reports::Report>,
    /// Empires the New Orions mean to punish for a total war bill (see
    /// [`resolve_bills`]), last one last, for the state to take; not
    /// hashed.
    pub smackdowns: Vec<EmpireId>,
    /// What each leader took of the last count, in percent (the ballots'
    /// own array `+0x48`, which the count fills with this once it is
    /// done): 0 for an empire that did not lead. Not hashed: only the
    /// Victory screen reads it.
    pub shares: [i64; SLOTS],
}

impl Default for Senate {
    /// The senate as `0x5c1000` opens it, with nobody in it.
    fn default() -> Self {
        Senate {
            seats: [seat::OUT; SLOTS],
            votes: [0; SLOTS],
            bills: Vec::new(),
            laws: Vec::new(),
            punished: [0; SLOTS],
            shares: [0; SLOTS],
            ballots: [None; SLOTS],
            president: None,
            term: TERM,
            election: false,
            leaders: [None; 2],
            next_law: 1,
            ignored: BTreeSet::new(),
            reports: Vec::new(),
            smackdowns: Vec::new(),
        }
    }
}

fn slot(e: EmpireId) -> Option<usize> {
    let i = e.0 as usize;
    (i < SLOTS).then_some(i)
}

impl Senate {
    /// The senate at game start: `members` sit in it (`0x405260` seats the
    /// empires placed nearer the centre).
    pub fn new(members: impl IntoIterator<Item = EmpireId>) -> Self {
        let mut s = Senate::default();
        for e in members {
            if let Some(i) = slot(e) {
                s.seats[i] = seat::MEMBER;
            }
        }
        s
    }

    /// The New Orions take seat 2 (`0x5c0ed0(0, 2)`) and the presidency
    /// (`0x5c1000`).
    pub fn seat_new_orions(&mut self) {
        if let Some(i) = slot(crate::empire::NEW_ORIONS) {
            self.seats[i] = seat::ORION;
        }
        self.president = Some(crate::empire::NEW_ORIONS);
    }

    /// The percent of the votes `e` took in the last election
    /// (`0x5c1540`); `None` while one is under way.
    pub fn last_share(&self, e: EmpireId) -> Option<i64> {
        (!self.election).then(|| slot(e).map_or(0, |i| self.shares[i]))
    }

    /// `0x5c0c40`.
    pub fn seat(&self, e: EmpireId) -> i8 {
        slot(e).map_or(seat::OUT, |i| self.seats[i])
    }

    /// Nothing is left of `e` (`0x5c0ed0` with no seat): its seat, votes
    /// and punishments, and the bills it made or that are about it.
    pub fn forget(&mut self, e: EmpireId) {
        let Some(i) = slot(e) else {
            return;
        };
        self.seats[i] = seat::OUT;
        self.votes[i] = 0;
        self.punished[i] = 0;
        self.ballots[i] = None;
        for b in &mut self.ballots {
            *b = b.filter(|&x| x != e);
        }
        self.president = self.president.filter(|&x| x != e);
        for l in &mut self.leaders {
            *l = l.filter(|&x| x != e);
        }
        self.bills
            .retain(|b| b.proposer != Some(e) && b.target != Some(e));
        self.laws.retain(|b| b.target != Some(e));
        for b in self.bills.iter_mut().chain(&mut self.laws) {
            b.votes[i] = vote::NONE;
            b.proposer = b.proposer.filter(|&x| x != e);
            b.seconder = b.seconder.filter(|&x| x != e);
        }
        self.smackdowns.retain(|&x| x != e);
    }

    /// In the senate at all, as an observer or better.
    pub fn sits(&self, e: EmpireId) -> bool {
        self.seat(e) != seat::OUT
    }

    /// Can propose, second and vote (`0x5c1750` asks for a seat above 0).
    pub fn can_vote(&self, e: EmpireId) -> bool {
        self.seat(e) > seat::OBSERVER
    }

    pub fn is_punished(&self, e: EmpireId, p: u8) -> bool {
        slot(e).is_some_and(|i| self.punished[i] & (1 << p) != 0)
    }

    fn punish(&mut self, e: EmpireId, p: u8) {
        if let Some(i) = slot(e) {
            self.punished[i] |= 1 << p;
        }
    }

    fn pardon(&mut self, e: EmpireId, p: u8) {
        if let Some(i) = slot(e) {
            self.punished[i] &= !(1 << p);
        }
    }

    /// The bill with this id and target (`0x5c1280`).
    pub fn bill_mut(&mut self, id: BillId, target: Option<EmpireId>) -> Option<&mut Bill> {
        self.bills
            .iter_mut()
            .find(|b| b.id == id && b.target == target)
    }

    /// Order `0x25`: a member puts a proposal forward (`0x5c3060`).
    pub fn propose(&mut self, by: EmpireId, k: u8, target: EmpireId) -> Result<(), String> {
        if !self.can_vote(by) {
            return Err("only senate members can propose".into());
        }
        if k >= kind::COUNT {
            return Err(format!("no senate proposal {k}"));
        }
        slot(target).ok_or_else(|| format!("no empire {}", target.0))?;
        self.bills
            .push(Bill::new(BillId::Proposal(k), Some(by), Some(target)));
        Ok(())
    }

    /// Order `0x26`: a member seconds a bill waiting for one.
    pub fn second(
        &mut self,
        by: EmpireId,
        id: BillId,
        target: Option<EmpireId>,
    ) -> Result<(), String> {
        if !self.can_vote(by) {
            return Err("only senate members can second".into());
        }
        let b = self.bill_mut(id, target).ok_or("no such bill")?;
        if b.stage == 1 && b.seconder.is_none() {
            b.seconder = Some(by);
        }
        Ok(())
    }

    /// Order `0x27`: a member votes on a seconded bill (a later vote
    /// replaces an earlier one). The original takes any value; only for
    /// and against count.
    pub fn cast(
        &mut self,
        by: EmpireId,
        id: BillId,
        target: Option<EmpireId>,
        v: u8,
    ) -> Result<(), String> {
        if !self.can_vote(by) {
            return Err("only senate members can vote".into());
        }
        if v > vote::FOR {
            return Err(format!("no vote {v}"));
        }
        let i = slot(by).ok_or("no such empire")?;
        let b = self.bill_mut(id, target).ok_or("no such bill")?;
        if b.stage > 1 || b.seconder.is_some() {
            b.votes[i] = v;
        }
        Ok(())
    }

    /// `0x5c1600`: an empire's vote for president.
    pub fn ballot(&mut self, by: EmpireId, candidate: EmpireId) -> Result<(), String> {
        let i = slot(by).ok_or("no such empire")?;
        slot(candidate).ok_or("no such candidate")?;
        self.ballots[i] = Some(candidate);
        Ok(())
    }

    /// Order `0x28` (`0x6755d9`): an empire ignores a law, or heeds it
    /// again. The original asks for no seat.
    pub fn ignore(&mut self, by: EmpireId, law: u16, on: bool) {
        if on {
            self.ignored.insert((by, law));
        } else {
            self.ignored.remove(&(by, law));
        }
    }

    /// Whether `e` ignores a law (slot 323, `0x67d2e0`).
    pub fn ignores(&self, e: EmpireId, law: u16) -> bool {
        self.ignored.contains(&(e, law))
    }

    /// The other half of `0x5c2a70`: for each law in force that a seated
    /// empire ignores, every other seated empire takes `CasusBel += -5`
    /// (tag `IgnorLaw`) against it, every turn.
    pub fn resent_ignored(&self, diplomacy: &mut Diplomacy, parties: &[Party]) {
        let sitting: Vec<&Party> = parties.iter().filter(|p| self.sits(p.id)).collect();
        for me in &sitting {
            for l in self.laws.iter().filter(|l| l.target != Some(me.id)) {
                if !matches!(l.id, BillId::Law(row) if self.ignores(me.id, row)) {
                    continue;
                }
                let m = crate::diplomacy::Rolled {
                    tag: Tag::new("CasusBel"),
                    op: moo3_data::modifier::Op::Add,
                    value: Fixed::from_int(-5),
                };
                for other in sitting.iter().filter(|p| p.id != me.id) {
                    if let Some(r) = diplomacy.relation_mut(other.id, me.id) {
                        relation_modifier(r, other, me, &m);
                    }
                }
            }
        }
    }

    /// The laws in force that act on `e` in a game of version 1.3: every one,
    /// if it has a seat, but those aimed at it or that it ignores.
    fn binding<'a>(
        &'a self,
        rules: &'a SenateRules,
        e: EmpireId,
    ) -> impl Iterator<Item = &'a LawRules> + 'a {
        let laws = self.laws.iter().filter(move |_| self.sits(e));
        laws.filter(move |l| l.target != Some(e))
            .filter_map(move |l| match l.id {
                BillId::Law(row) if !self.ignores(e, row) => rules.laws.get(usize::from(row)),
                _ => None,
            })
    }

    /// What the laws put on `e`'s list of event effects this turn, in version
    /// 1.3. The original reads them into an `EvEmpMod` effect (`0x5c2a70`) and
    /// never uses it (original bug 125).
    ///
    /// Two entries would do the reverse of their law's text there, so they count
    /// as the text says: `SpInsert` helps the spies of others into the empire,
    /// not its own out of it, and `PolluCln` raises what cleaning costs
    /// ([`crate::pollution::CLEANING_PRICE`]), not what it cleans. What is not
    /// for the list is left out: see [`Senate::law_payments`],
    /// [`Senate::bring_closer`] and [`Senate::weapon_unrest`].
    pub fn law_effects(&self, rules: &SenateRules, e: EmpireId) -> Vec<Entry> {
        let apart = ["MeansWar", "DiploPts", "mAddGold", "UnresNBC"].map(Tag::new);
        let entries = self.binding(rules, e).flat_map(|l| &l.modifiers);
        let entries = entries.filter_map(Entry::from_data);
        entries
            .filter(|m| !apart.contains(&m.tag))
            .map(|m| {
                if m.tag == Tag::new("SpInsert") && m.op == Combine::Add {
                    Entry {
                        tag: Tag::new("SpRepel"),
                        op: Combine::Sub,
                        ..m
                    }
                } else if m.tag == Tag::new("PolluCln") && m.op == Combine::Mul {
                    Entry {
                        tag: crate::pollution::CLEANING_PRICE,
                        ..m
                    }
                } else {
                    m
                }
            })
            .collect()
    }

    /// What the laws give `e`'s treasury this turn, in version 1.3: below 0
    /// for what it pays (`mAddGold`).
    pub fn law_payments(&self, rules: &SenateRules, e: EmpireId) -> i64 {
        let entries = self.binding(rules, e).flat_map(|l| &l.modifiers);
        let list = Modifiers(entries.filter_map(Entry::from_data).collect());
        list.add(Tag::new("mAddGold")).trunc()
    }

    /// What the laws do between each two empires that both heed them, in
    /// version 1.3: `DiploPts` moves the relation by just that much, without
    /// what dampens a message's ([`crate::diplomacy::diplomacy_points`]), and
    /// `MeansWar` each side's count, not the limit it is held against.
    pub fn bring_closer(&self, rules: &SenateRules, diplomacy: &mut Diplomacy) {
        let acts = |l: &LawRules| {
            let mut tags = l.modifiers.iter().map(|m| Tag::new(&m.tag));
            tags.any(|t| t == Tag::new("DiploPts") || t == Tag::new("MeansWar"))
        };
        for r in &mut diplomacy.relations {
            let (a, b) = r.empires;
            for l in self.binding(rules, a).filter(|l| acts(l)) {
                if !self.binding(rules, b).any(|other| std::ptr::eq(other, l)) {
                    continue;
                }
                let list = Modifiers(l.modifiers.iter().filter_map(Entry::from_data).collect());
                let points = list.add(Tag::new("DiploPts")).trunc() as i32;
                let moved = (r.relation + points).clamp(-200, 200) - r.relation;
                r.relation += moved;
                r.change += moved;
                let war = list.add(Tag::new("MeansWar")).trunc() as i32;
                for side in &mut r.sides {
                    side.means_war = (side.means_war + war).max(0);
                }
            }
        }
    }

    /// The unrest `e` has this turn in version 1.3 for the weapons it `used` in
    /// this turn's ground battles (nuclear, biological and chemical) against a
    /// ban it is bound by.
    pub fn weapon_unrest(
        &self,
        rules: &SenateRules,
        e: EmpireId,
        used: [bool; 3],
    ) -> Option<Entry> {
        let mut sum = Fixed::ZERO;
        for l in self.binding(rules, e) {
            let weapon = BANS.iter().position(|id| *id == l.id);
            if weapon.is_some_and(|w| used[w]) {
                let list = Modifiers(l.modifiers.iter().filter_map(Entry::from_data).collect());
                sum += Fixed::from_int(WEAPON_UNREST) * list.mul(Tag::new("UnresNBC"));
            }
        }
        (sum > Fixed::ZERO).then_some(Entry {
            tag: Tag::new("MdUnrest"),
            op: Combine::Add,
            value: sum,
        })
    }

    /// Finds the two candidates again in a loaded save, which does not
    /// keep them (`0x5c1a50` calls `0x5c2610` when an election runs).
    pub fn find_candidates(&mut self, ranks: Option<&[u8]>, rng: &mut GameRng) {
        if self.election {
            find_leaders(self, ranks, rng);
        }
    }

    /// `0x5c0ed0`: give `e` a seat. An empire that had none makes contact
    /// with everyone in the senate.
    fn seat_empire(
        &mut self,
        e: EmpireId,
        s: i8,
        diplomacy: &mut Diplomacy,
        drules: &DiplomacyRules,
        parties: &[Party],
    ) {
        let Some(i) = slot(e) else {
            return;
        };
        if self.seats[i] == seat::OUT && s != seat::OUT {
            if let Some(me) = parties.iter().find(|p| p.id == e) {
                for other in parties.iter().filter(|p| self.sits(p.id)) {
                    establish(diplomacy, drules, other, me, 1);
                }
            }
        }
        self.seats[i] = s;
    }
}

impl StableHash for BillId {
    fn stable_hash(&self, h: &mut StateHasher) {
        match self {
            BillId::Proposal(k) => {
                h.u8(0);
                h.u8(*k);
            }
            BillId::Law(r) => {
                h.u8(1);
                h.u32(u32::from(*r));
            }
        }
    }
}

fn hash_empire(h: &mut StateHasher, e: Option<EmpireId>) {
    h.u32(e.map_or(u32::MAX, |e| e.0));
}

impl StableHash for Bill {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        hash_empire(h, self.proposer);
        hash_empire(h, self.seconder);
        hash_empire(h, self.target);
        h.i64(i64::from(self.param));
        h.u8(self.stage);
        h.bytes(&self.votes);
        h.i64(self.yes);
        h.i64(self.no);
        h.i64(self.turns);
        h.i64(self.years[0]);
        h.i64(self.years[1]);
    }
}

impl StableHash for Senate {
    fn stable_hash(&self, h: &mut StateHasher) {
        for s in self.seats {
            h.i64(i64::from(s));
        }
        for v in self.votes {
            h.i64(v);
        }
        h.value(&self.bills);
        h.value(&self.laws);
        h.bytes(&self.punished);
        for b in self.ballots {
            hash_empire(h, b);
        }
        hash_empire(h, self.president);
        h.i64(self.term);
        h.bool(self.election);
        hash_empire(h, self.leaders[0]);
        hash_empire(h, self.leaders[1]);
        h.i64(self.next_law);
        h.u32(self.ignored.len() as u32);
        for (e, law) in &self.ignored {
            h.u32(e.0);
            h.u32(u32::from(*law));
        }
    }
}

/// Everything the senate's turn reads.
pub struct World<'a> {
    pub rules: &'a SenateRules,
    pub diplomacy_rules: &'a DiplomacyRules,
    /// The living empires.
    pub parties: &'a [Party],
    /// Each party's holdings, in the same order.
    pub holdings: &'a [Holdings],
    /// Stars in the galaxy.
    pub stars: i64,
    /// Each slot's place in the last power snapshot, 1 the strongest
    /// (`0x6ba1b0`), once the galaxy has one (`0x6b9cf0`).
    pub ranks: Option<&'a [u8]>,
    /// The [`year`] of the turn that begins.
    pub year: i64,
    /// [`crate::PastRules::bills_lapse_in_elections`].
    pub lapse_in_election: bool,
}

impl World<'_> {
    fn party(&self, e: EmpireId) -> Option<&Party> {
        self.parties.iter().find(|p| p.id == e)
    }
}

/// The senate's turn (`0x5c21e0`), the first step of the diplomacy turn.
/// Returns what each seat earned.
pub fn senate_turn(
    senate: &mut Senate,
    diplomacy: &mut Diplomacy,
    world: &World<'_>,
    rng: &mut GameRng,
) -> Vec<Dues> {
    // An empire that died lost its seat then (`0x5c0670`).
    for (i, s) in senate.seats.iter_mut().enumerate() {
        if world.party(EmpireId(i as u32)).is_none() {
            *s = seat::OUT;
        }
    }
    age_laws(senate);
    let dues = dues(senate, world);
    count_votes(senate, world);
    resolve_bills(senate, diplomacy, world, rng);
    find_leaders(senate, world.ranks, rng);
    if senate.election {
        let before = senate.president;
        elect(senate);
        // Every member hears who is president now (`NewPresident`, or
        // `PresReelected` when it is the same empire).
        if let Some(p) = senate.president {
            let kind = if before == Some(p) {
                crate::reports::kind::PRES_REELECTED
            } else {
                crate::reports::kind::NEW_PRESIDENT
            };
            for e in sitting(senate) {
                senate.reports.push(
                    crate::reports::Report::new(e, kind).value1(crate::reports::Value::Empire(p)),
                );
            }
        }
    } else if senate.term < 1 {
        // `0x5c24a0`: the election runs next turn; ballots start empty.
        // Every member hears that the senate convenes to elect a new
        // president (`FOENWSEN`).
        senate.election = true;
        senate.ballots = [None; SLOTS];
        senate.shares = [0; SLOTS];
        for e in sitting(senate) {
            senate.reports.push(
                crate::reports::Report::new(e, crate::reports::kind::SENATE_ELECTION_STARTS)
                    .value1(crate::reports::Value::String(crate::specials::name_tag(
                        "FOENWSEN",
                    ))),
            );
        }
    } else {
        senate.term -= 1;
    }
    if !senate.election {
        // `0x5c25c0`: every 10 to 22 turns the senate puts a law forward.
        if senate.next_law < 1 {
            put_law_forward(senate, world, rng);
            senate.next_law = rng.range_i64(10, 23);
        } else {
            senate.next_law -= 1;
        }
    }
    dues
}

/// `0x5c2a00`: each law's turns run down; one at 0 lapses.
fn age_laws(senate: &mut Senate) {
    for l in &mut senate.laws {
        if l.turns != 0 {
            l.turns -= 1;
        }
    }
    senate.laws.retain(|l| l.turns != 0);
}

/// `0x5c2230`: the senate's trade. Every seat counts 1, a sanctioned
/// empire's a half and an embargoed one's nothing; each seat earns the
/// square of the total (an observer half that), times its `OSTradAU`
/// product, in AU, and half that in research.
fn dues(senate: &Senate, world: &World<'_>) -> Vec<Dues> {
    let mut total = Fixed::ZERO;
    for i in 0..SLOTS {
        let e = EmpireId(i as u32);
        if !senate.sits(e) {
            continue;
        }
        if senate.is_punished(e, punish::SANCTIONS) {
            total += Fixed::ONE.div_int(2);
        } else if !senate.is_punished(e, punish::EMBARGO) {
            total += Fixed::ONE;
        }
    }
    total = total * total;
    world
        .parties
        .iter()
        .filter(|p| senate.sits(p.id))
        .map(|p| {
            let mut amount = total;
            if senate.seat(p.id) == seat::OBSERVER {
                amount = amount.div_int(2);
            }
            amount = amount * p.mods.mul(Tag::new("OSTradAU"));
            Dues {
                empire: p.id,
                au: amount.trunc(),
                research: amount.div_int(2).trunc(),
            }
        })
        .collect()
}

/// `0x5c27f0`: each member's votes: the New Orions' row of `VoteParams`
/// for seat 2, `Everyone Else` for seat 1.
fn count_votes(senate: &mut Senate, world: &World<'_>) {
    senate.votes = [0; SLOTS];
    for (p, h) in world.parties.iter().zip(world.holdings) {
        let Some(i) = slot(p.id) else {
            continue;
        };
        let v = match senate.seats[i] {
            seat::ORION => world.rules.new_orions,
            seat::MEMBER => world.rules.members,
            _ => continue,
        };
        {
            senate.votes[i] = v.base
                + v.per_star * world.stars
                + v.per_system * h.systems
                + v.per_planet * h.planets
                + v.per_pop * h.population;
        }
    }
}

/// `0x5c37c0`: move every bill on; a passed proposal takes effect, a
/// passed law comes into force.
///
/// Every empire with a seat (`0x5c0c40`) hears of a bill proposed, but
/// its proposer (`BillProposed`), and of one seconded (`BillSeconded`),
/// with the bill. A bill no one seconded posts `BillNotSeconded` to its
/// proposer, which only version 1.3 shows ([`crate::reports::kind::NEWER`]).
fn resolve_bills(
    senate: &mut Senate,
    diplomacy: &mut Diplomacy,
    world: &World<'_>,
    rng: &mut GameRng,
) {
    let bills = std::mem::take(&mut senate.bills);
    let mut kept = Vec::new();
    let mut told = Vec::new();
    for mut b in bills {
        let stage = b.stage;
        let outcome = advance(&mut b, senate, diplomacy, world, rng);
        let seconded = b.seconder.is_some();
        // `0x5c3c50` with `0x638610`: a total war bill against the New
        // Orions marks its proposer when proposed; theirs marks its target
        // when no one seconds it.
        if b.id == BillId::Proposal(kind::TOTAL_WAR) && !matches!(outcome, Outcome::Gone) {
            let orions = Some(crate::empire::NEW_ORIONS);
            let marked = match stage {
                0 if b.target == orions => b.proposer,
                1 if b.proposer == orions && !seconded => b.target,
                _ => None,
            };
            senate.smackdowns.extend(marked);
        }
        let kind = match (stage, &outcome) {
            (0, _) => Some(crate::reports::kind::BILL_PROPOSED),
            (1, Outcome::Pending) if seconded => Some(crate::reports::kind::BILL_SECONDED),
            _ => None,
        };
        if let Some(kind) = kind {
            for e in sitting(senate) {
                if stage == 0 && b.proposer == Some(e) {
                    continue;
                }
                told.push(crate::reports::Report::new(e, kind).value1(
                    crate::reports::Value::Bill {
                        id: b.id,
                        target: b.target,
                    },
                ));
            }
        }
        match outcome {
            Outcome::Pending => kept.push(b),
            Outcome::Gone => {}
            Outcome::Failed => {
                let unheeded = b.proposer.filter(|&e| stage == 1 && senate.sits(e));
                told.extend(unheeded.map(|e| {
                    let kind = crate::reports::kind::BILL_NOT_SECONDED;
                    crate::reports::Report::new(e, kind).value1(crate::reports::Value::Bill {
                        id: b.id,
                        target: b.target,
                    })
                }));
                // `BillFail` to every member.
                for e in sitting(senate) {
                    told.push(
                        crate::reports::Report::new(e, crate::reports::kind::BILL_FAIL).value1(
                            crate::reports::Value::Bill {
                                id: b.id,
                                target: b.target,
                            },
                        ),
                    );
                }
            }
            Outcome::Passed => {
                take_effect(&b, senate, diplomacy, world);
                // Bill slot 3 (`0x5c4240`): every member hears the row's
                // `Start Sitrep`, with the bill. The proposals' have no
                // `ReportType` row, so the original shows only the laws'.
                let start = match b.id {
                    BillId::Proposal(k) => kind::IDS
                        .get(usize::from(k))
                        .and_then(|id| world.rules.proposal(id))
                        .map(|r| r.start_sitrep.as_str()),
                    BillId::Law(row) => world
                        .rules
                        .laws
                        .get(usize::from(row))
                        .map(|l| l.start_sitrep.as_str()),
                };
                if let Some(start) = start.filter(|s| !s.is_empty()) {
                    for e in sitting(senate) {
                        told.push(crate::reports::Report::new(e, start).value1(
                            crate::reports::Value::Bill {
                                id: b.id,
                                target: b.target,
                            },
                        ));
                    }
                }
                if let BillId::Law(row) = b.id {
                    b.turns = duration(world.rules, row, rng);
                    b.years[1] = world.year;
                    senate.laws.push(b);
                }
            }
        }
    }
    // Proposals made while the bills moved (none in the port) go after.
    kept.append(&mut senate.bills);
    senate.bills = kept;
    senate.reports.append(&mut told);
}

/// The empires with a seat (`0x5c0c40` not -1), whom the senate's reports
/// go to.
fn sitting(senate: &Senate) -> Vec<EmpireId> {
    (0..SLOTS)
        .map(|i| EmpireId(i as u32))
        .filter(|&e| senate.sits(e))
        .collect()
}

enum Outcome {
    Pending,
    /// Not seconded, or voted down (`-1`).
    Failed,
    /// The empire it is about is gone (`-2`).
    Gone,
    Passed,
}

/// Roll a modifier list and apply it to `target`'s view of `of`
/// (`0x418960`, then `0x5bec40`). The dice are rolled even when the two
/// have no relation.
fn react(
    list: &[moo3_data::modifier::Modifier],
    target: Option<EmpireId>,
    of: Option<EmpireId>,
    diplomacy: &mut Diplomacy,
    world: &World<'_>,
    rng: &mut GameRng,
) {
    let rolled: Vec<_> = list.iter().map(|m| roll(m, rng)).collect();
    let (Some(t), Some(o)) = (target, of) else {
        return;
    };
    let (Some(tp), Some(op)) = (world.party(t), world.party(o)) else {
        return;
    };
    if let Some(r) = diplomacy.relation_mut(t, o) {
        for m in &rolled {
            relation_modifier(r, tp, op, m);
        }
    }
}

/// `0x5c3c50`: one turn of a bill.
fn advance(
    b: &mut Bill,
    senate: &Senate,
    diplomacy: &mut Diplomacy,
    world: &World<'_>,
    rng: &mut GameRng,
) -> Outcome {
    if let Some(t) = b.target {
        if world.party(t).is_none() {
            return Outcome::Gone;
        }
    }
    let row = match b.id {
        BillId::Proposal(k) => kind::IDS
            .get(usize::from(k))
            .and_then(|id| world.rules.proposal(id)),
        BillId::Law(_) => None,
    };
    match b.stage {
        0 => {
            b.stage = 1;
            if let Some(r) = row {
                react(&r.propose, b.target, b.proposer, diplomacy, world, rng);
            }
            Outcome::Pending
        }
        1 => {
            if b.seconder.is_none() {
                // The turn an election is counted (`0x5c0ff0`), a bill no
                // one seconded waits another turn: the bills move before the
                // count ends the election.
                return if senate.election && !world.lapse_in_election {
                    Outcome::Pending
                } else {
                    Outcome::Failed
                };
            }
            b.stage = 2;
            if let Some(r) = row {
                react(&r.second, b.target, b.seconder, diplomacy, world, rng);
            }
            Outcome::Pending
        }
        _ => {
            b.stage += 1;
            if b.stage - 2 < VOTE_TURNS {
                return Outcome::Pending;
            }
            let (mut yes, mut no) = (0, 0);
            for i in 0..SLOTS {
                let voter = Some(EmpireId(i as u32));
                match b.votes[i] {
                    vote::AGAINST => {
                        no += senate.votes[i];
                        if let Some(r) = row {
                            react(&r.vote_against, b.target, voter, diplomacy, world, rng);
                        }
                    }
                    vote::FOR => {
                        yes += senate.votes[i];
                        if let Some(r) = row {
                            react(&r.vote_for, b.target, voter, diplomacy, world, rng);
                        }
                    }
                    _ => {}
                }
            }
            (b.yes, b.no) = (yes, no);
            if no < yes {
                Outcome::Passed
            } else {
                Outcome::Failed
            }
        }
    }
}

/// Slot 3 of each proposal class: what passing it does.
fn take_effect(b: &Bill, senate: &mut Senate, diplomacy: &mut Diplomacy, world: &World<'_>) {
    let BillId::Proposal(k) = b.id else {
        return;
    };
    let Some(t) = b.target else {
        return;
    };
    let alive = world.party(t).is_some();
    let mut seat_as = |senate: &mut Senate, s: i8| {
        senate.seat_empire(t, s, diplomacy, world.diplomacy_rules, world.parties);
    };
    match k {
        kind::MEMBERSHIP => {
            if alive {
                seat_as(senate, b.param);
            }
        }
        kind::COMMENDATION => {
            if let Some(i) = slot(t) {
                senate.punished[i] = 0;
            }
        }
        // `Condemnation` marks the empire (slot 325: the turn and who
        // proposed it); nothing found reads the mark.
        kind::CONDEMNATION => {}
        kind::SANCTIONS => senate.punish(t, punish::SANCTIONS),
        kind::EMBARGO => senate.punish(t, punish::EMBARGO),
        kind::ISOLATION => senate.punish(t, punish::ISOLATION),
        kind::LIMITED_WAR => senate.punish(t, punish::LIMITED_WAR),
        kind::REDUCTION => {
            // As shipped it takes the whole seat, like an expulsion.
            if alive {
                seat_as(senate, seat::OUT);
            }
            senate.punish(t, punish::REDUCTION);
        }
        kind::EXPULSION => {
            if alive {
                seat_as(senate, seat::OUT);
                senate.punish(t, punish::EXPULSION);
            }
        }
        kind::TOTAL_WAR => {
            if alive {
                seat_as(senate, seat::OUT);
            }
            senate.punish(t, punish::TOTAL_WAR);
        }
        kind::CEASE_SANCTIONS | kind::CEASE_LIMITED_WAR | kind::CEASE_TOTAL_WAR => {
            senate.pardon(t, b.param as u8);
        }
        kind::CEASE_EMBARGO => {
            // Eased to sanctions.
            senate.pardon(t, punish::EMBARGO);
            senate.punish(t, punish::SANCTIONS);
        }
        kind::CEASE_REDUCTION => {
            senate.pardon(t, punish::REDUCTION);
            match senate.seat(t) {
                seat::OUT => seat_as(senate, seat::OBSERVER),
                seat::OBSERVER if t == crate::empire::NEW_ORIONS => seat_as(senate, seat::ORION),
                seat::OBSERVER => seat_as(senate, seat::MEMBER),
                _ => {}
            }
        }
        _ => {}
    }
}

/// `0x5c4320`: how long a law lasts: its `Duration`, or when that is -1
/// its dice.
fn duration(rules: &SenateRules, row: u16, rng: &mut GameRng) -> i64 {
    let Some(l) = rules.laws.get(usize::from(row)) else {
        return 0;
    };
    if l.duration != -1 {
        return l.duration;
    }
    (0..l.dice.max(0))
        .map(|_| rng.range_i64(1, l.die_size + 1))
        .sum()
}

/// `0x5c2610`: the two members (or the New Orions) with the most votes,
/// in slot order. A three-way tie (both leaders' votes equal to this
/// empire's) is settled:
///
/// * before the galaxy has a power snapshot (`0x6b9cf0`), by a roll of 0
///   to 2: 0 or 1 takes that place;
/// * after, by the places in it (`0x6ba1b0`, 1 the strongest). Placed
///   above the first leader: above the second as well, it goes first and
///   the first second; below the second, it takes the first's place; level
///   with the second, a roll of 0 to 1 picks the place it takes. Else,
///   placed above the second it takes the second's place; else, level
///   with the first, the roll of 0 to 2 again. (So level with the second
///   only, it stays out.)
fn find_leaders(senate: &mut Senate, ranks: Option<&[u8]>, rng: &mut GameRng) {
    let mut best: [Option<EmpireId>; 2] = [None, None];
    let mut most: [i64; 2] = [-1, -1];
    // An empire's place; an empty leader's (slot -1) reads as 0.
    let place = |ranks: &[u8], e: Option<EmpireId>| {
        e.and_then(|e| ranks.get(e.0 as usize))
            .copied()
            .unwrap_or(0)
    };
    for i in 0..SLOTS {
        if senate.seats[i] <= seat::OBSERVER {
            continue;
        }
        let e = Some(EmpireId(i as u32));
        let v = senate.votes[i];
        if most[0] < v {
            best = [e, best[0]];
            most = [v, most[0]];
        } else if most[1] < v {
            best[1] = e;
            most[1] = v;
        } else if most[0] == most[1] && most[0] == v {
            let take = match ranks {
                None => Some(rng.range_i64(0, 3) as usize).filter(|&u| u < 2),
                Some(ranks) => {
                    let (r0, r1, r) = (
                        place(ranks, best[0]),
                        place(ranks, best[1]),
                        place(ranks, e),
                    );
                    if r < r0 {
                        if r0 < r1 {
                            best = [e, best[0]];
                            most = [v, most[0]];
                            None
                        } else if r1 < r0 {
                            Some(0)
                        } else {
                            Some(rng.range_i64(0, 2) as usize)
                        }
                    } else if r < r1 {
                        Some(1)
                    } else if r0 == r {
                        Some(rng.range_i64(0, 3) as usize).filter(|&u| u < 2)
                    } else {
                        None
                    }
                }
            };
            if let Some(u) = take {
                best[u] = e;
                most[u] = v;
            }
        }
    }
    senate.leaders = best;
}

/// `0x5c34c0`: count the ballots. A leader with more than half the votes
/// cast by the senate becomes president; otherwise the president stays.
/// (When the galaxy's victory settings include it, `0x4ae400` makes the
/// new president the winner; plan 5.7.)
fn elect(senate: &mut Senate) {
    let (mut first, mut second, mut total) = (0, 0, 0);
    for i in 0..SLOTS {
        if senate.seats[i] <= seat::OBSERVER {
            continue;
        }
        let v = senate.votes[i];
        if senate.ballots[i] == senate.leaders[0] {
            first += v;
        } else if senate.ballots[i] == senate.leaders[1] {
            second += v;
        }
        total += v;
    }
    senate.ballots = [None; SLOTS];
    // The ballots' places then hold the leaders' shares, in percent, cut
    // to whole numbers; the second written last.
    senate.shares = [0; SLOTS];
    if total != 0 {
        for (leader, votes) in senate.leaders.into_iter().zip([first, second]) {
            if let Some(i) = leader.and_then(slot) {
                let part = Fixed::from_int(votes).div_int(total);
                senate.shares[i] = (part * Fixed::from_int(100)).trunc();
            }
        }
    }
    if total - first < first {
        senate.president = senate.leaders[0];
    } else if total - second < second && senate.leaders[1].is_some() {
        senate.president = senate.leaders[1];
    }
    senate.term = TERM;
    senate.election = false;
}

/// `0x5c2e80`: the senate puts a random law forward, unless it is in
/// force already, and tells the members (`BillProposed`); a member must
/// second it by the next turn.
fn put_law_forward(senate: &mut Senate, world: &World<'_>, rng: &mut GameRng) {
    let rules = world.rules;
    if rules.laws.is_empty() {
        return;
    }
    let row = rng.range_i64(0, rules.laws.len() as i64) as u16;
    if senate.laws.iter().any(|l| l.id == BillId::Law(row)) {
        return;
    }
    let mut b = Bill::new(BillId::Law(row), None, None);
    b.stage = 1;
    b.years[0] = world.year;
    // The members hear of it (`BillProposed`): the original tells the
    // local player when it has a seat; the port tells every member.
    for e in sitting(senate) {
        senate.reports.push(
            crate::reports::Report::new(e, crate::reports::kind::BILL_PROPOSED).value1(
                crate::reports::Value::Bill {
                    id: b.id,
                    target: b.target,
                },
            ),
        );
    }
    senate.bills.push(b);
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_data::rules::diplomacy::modifiers;
    use moo3_data::rules::senate::{LawRules, ProposalRules, VoteParams};

    fn party(id: u32) -> Party {
        Party {
            id: EmpireId(id),
            species: 0,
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

    fn rules() -> SenateRules {
        let mut proposals: Vec<ProposalRules> = kind::IDS[..13]
            .iter()
            .map(|id| ProposalRules {
                id: (*id).into(),
                ..Default::default()
            })
            .collect();
        proposals[usize::from(kind::SANCTIONS)].vote_for = modifiers("CasusBel+=7");
        SenateRules {
            proposals,
            laws: vec![
                LawRules {
                    id: "SenLaw01".into(),
                    duration: 4,
                    modifiers: modifiers("MineEff+=1"),
                    ..Default::default()
                },
                LawRules {
                    id: "SenLaw02".into(),
                    duration: -1,
                    dice: 2,
                    die_size: 3,
                    ..Default::default()
                },
            ],
            members: VoteParams {
                base: 1,
                per_planet: 10,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    struct Game {
        senate: Senate,
        diplomacy: Diplomacy,
        rules: SenateRules,
        drules: DiplomacyRules,
        parties: Vec<Party>,
        holdings: Vec<Holdings>,
        ranks: Option<Vec<u8>>,
        rng: GameRng,
        lapse_in_election: bool,
    }

    impl Game {
        fn new(n: u32, planets: &[i64]) -> Self {
            let parties: Vec<Party> = (0..n).map(party).collect();
            let drules = DiplomacyRules::default();
            let mut diplomacy = Diplomacy::default();
            for a in &parties {
                for b in &parties {
                    establish(&mut diplomacy, &drules, a, b, 1);
                }
            }
            Game {
                senate: Senate::new((0..n).map(EmpireId)),
                diplomacy,
                rules: rules(),
                drules,
                holdings: planets
                    .iter()
                    .map(|&p| Holdings {
                        planets: p,
                        ..Default::default()
                    })
                    .collect(),
                parties,
                ranks: None,
                rng: GameRng::new(3),
                lapse_in_election: false,
            }
        }

        fn turn(&mut self) -> Vec<Dues> {
            let world = World {
                rules: &self.rules,
                diplomacy_rules: &self.drules,
                parties: &self.parties,
                holdings: &self.holdings,
                stars: 50,
                ranks: self.ranks.as_deref(),
                year: 55,
                lapse_in_election: self.lapse_in_election,
            };
            senate_turn(&mut self.senate, &mut self.diplomacy, &world, &mut self.rng)
        }
    }

    #[test]
    fn seats_earn_the_square_of_the_senate() {
        let mut g = Game::new(3, &[1, 1, 1]);
        g.senate.punish(EmpireId(2), punish::SANCTIONS);
        g.senate.seats[1] = seat::OBSERVER;
        let dues = g.turn();
        // 1 + 1 + 0.5 = 2.5, squared 6.25.
        assert_eq!((dues[0].au, dues[0].research), (6, 3));
        assert_eq!((dues[1].au, dues[1].research), (3, 1), "an observer half");
        assert_eq!(g.senate.votes[..3], [11, 0, 11]);
    }

    #[test]
    fn a_proposal_is_seconded_voted_and_passed() {
        let mut g = Game::new(3, &[3, 1, 1]);
        g.senate.next_law = 99;
        g.senate
            .propose(EmpireId(0), kind::SANCTIONS, EmpireId(2))
            .unwrap();
        let id = BillId::Proposal(kind::SANCTIONS);
        let target = Some(EmpireId(2));
        // Votes before a second do not count.
        g.senate
            .cast(EmpireId(1), id, target, vote::AGAINST)
            .unwrap();
        g.turn();
        assert_eq!(g.senate.bills[0].stage, 1);
        assert_eq!(g.senate.bills[0].votes[1], vote::NONE);
        // Every member but the proposer hears of it.
        let heard = |g: &mut Game, k: &str| -> Vec<u32> {
            std::mem::take(&mut g.senate.reports)
                .into_iter()
                .filter(|r| r.kind == k)
                .map(|r| r.empire.0)
                .collect()
        };
        assert_eq!(heard(&mut g, crate::reports::kind::BILL_PROPOSED), [1, 2]);
        g.senate.second(EmpireId(1), id, target).unwrap();
        g.senate.cast(EmpireId(0), id, target, vote::FOR).unwrap();
        g.senate
            .cast(EmpireId(1), id, target, vote::AGAINST)
            .unwrap();
        g.turn();
        assert_eq!(g.senate.bills[0].stage, 2);
        assert_eq!(
            heard(&mut g, crate::reports::kind::BILL_SECONDED),
            [0, 1, 2]
        );
        g.turn();
        g.turn();
        assert!(g.senate.bills.len() == 1, "voted on for three turns");
        let cb = g
            .diplomacy
            .relation(EmpireId(0), EmpireId(2))
            .unwrap()
            .sides[1]
            .casus_belli;
        g.turn();
        assert!(g.senate.bills.is_empty());
        // 31 votes for, 11 against.
        assert!(g.senate.is_punished(EmpireId(2), punish::SANCTIONS));
        let after = g
            .diplomacy
            .relation(EmpireId(0), EmpireId(2))
            .unwrap()
            .sides[1]
            .casus_belli;
        assert_eq!(
            after - cb,
            7,
            "the target holds the vote against its backer"
        );
        // Sanctions halve what the target brings the senate.
        let dues = g.turn();
        assert_eq!(dues[0].au, 6);
    }

    #[test]
    fn an_unseconded_bill_fails() {
        let mut g = Game::new(2, &[1, 1]);
        g.senate.next_law = 99;
        g.senate
            .propose(EmpireId(0), kind::EXPULSION, EmpireId(1))
            .unwrap();
        g.turn();
        g.turn();
        assert!(g.senate.bills.is_empty());
        let failed: Vec<u32> = g
            .senate
            .reports
            .iter()
            .filter(|r| r.kind == crate::reports::kind::BILL_FAIL)
            .map(|r| r.empire.0)
            .collect();
        assert_eq!(failed, [0, 1], "every member hears it failed");
        // Its proposer hears why, first (only version 1.3 shows it).
        let bill = crate::reports::Value::Bill {
            id: BillId::Proposal(kind::EXPULSION),
            target: Some(EmpireId(1)),
        };
        let why = crate::reports::kind::BILL_NOT_SECONDED;
        let why = crate::reports::Report::new(EmpireId(0), why).value1(bill);
        let told = &g.senate.reports;
        assert_eq!(told.iter().filter(|r| r.kind == why.kind).count(), 1);
        let at = told.iter().position(|r| *r == why).unwrap();
        assert_eq!(told[at + 1].kind, crate::reports::kind::BILL_FAIL);
        assert!(g.senate.sits(EmpireId(1)));
        assert!(g
            .senate
            .propose(EmpireId(5), kind::EXPULSION, EmpireId(1))
            .is_err());
    }

    #[test]
    fn an_election_gives_an_unseconded_bill_another_turn() {
        for lapse in [false, true] {
            let mut g = Game::new(2, &[1, 1]);
            g.lapse_in_election = lapse;
            g.senate.next_law = 99;
            // The election opens on the turn the bill is put forward, and is
            // counted on the next.
            g.senate.term = 0;
            g.senate
                .propose(EmpireId(0), kind::EXPULSION, EmpireId(1))
                .unwrap();
            g.turn();
            assert!(g.senate.election);
            g.senate.reports.clear();
            g.turn();
            assert!(!g.senate.election);
            assert_eq!(g.senate.bills.is_empty(), lapse, "the earlier rule");
            if lapse {
                continue;
            }
            // Still waiting, and nothing is said of it.
            assert_eq!(g.senate.bills[0].stage, 1);
            assert!(!g.senate.reports.iter().any(|r| {
                r.kind == crate::reports::kind::BILL_SECONDED
                    || r.kind == crate::reports::kind::BILL_FAIL
            }));
            g.turn();
            assert!(g.senate.bills.is_empty(), "with no election it lapses");
        }
    }

    #[test]
    fn the_new_orions_mark_whom_no_one_would_fight_with_them() {
        for seconded in [false, true] {
            let mut g = Game::new(3, &[1, 1, 1]);
            g.senate.next_law = 99;
            let target = EmpireId(2);
            g.senate
                .propose(crate::empire::NEW_ORIONS, kind::TOTAL_WAR, target)
                .unwrap();
            g.turn();
            if seconded {
                g.senate
                    .second(EmpireId(1), BillId::Proposal(kind::TOTAL_WAR), Some(target))
                    .unwrap();
            }
            g.turn();
            let marked: &[EmpireId] = if seconded { &[] } else { &[target] };
            assert_eq!(g.senate.smackdowns, marked);
        }
    }

    #[test]
    fn laws_come_and_go() {
        let mut g = Game::new(2, &[1, 1]);
        g.senate.next_law = 0;
        g.turn();
        assert_eq!(g.senate.bills.len(), 1);
        assert!(g.senate.next_law >= 10 && g.senate.next_law < 23);
        // Every member hears of the law put forward.
        let told: Vec<u32> = std::mem::take(&mut g.senate.reports)
            .into_iter()
            .filter(|r| r.kind == crate::reports::kind::BILL_PROPOSED)
            .map(|r| r.empire.0)
            .collect();
        assert_eq!(told, [0, 1]);
        let BillId::Law(row) = g.senate.bills[0].id else {
            panic!("a law");
        };
        g.senate
            .second(EmpireId(1), BillId::Law(row), None)
            .unwrap();
        g.senate
            .cast(EmpireId(0), BillId::Law(row), None, vote::FOR)
            .unwrap();
        for _ in 0..4 {
            g.turn();
        }
        assert_eq!(g.senate.laws.len(), 1);
        assert_eq!(g.senate.laws[0].years, [55, 55]);
        let turns = g.senate.laws[0].turns;
        assert!((2..=6).contains(&turns) || turns == 4);
        for _ in 0..turns {
            g.turn();
        }
        assert!(g.senate.laws.is_empty(), "lapsed");
    }

    #[test]
    fn an_ignored_law_is_resented() {
        let mut g = Game::new(3, &[1, 1, 1]);
        g.senate.seats[2] = seat::OBSERVER;
        let mut law = Bill::new(BillId::Law(0), None, None);
        law.turns = 9;
        g.senate.laws.push(law);
        let me = EmpireId(0);
        let feels = |g: &Game, who: u32, of: u32| {
            let (who, of) = (EmpireId(who), EmpireId(of));
            let r = g.diplomacy.relation(who, of).unwrap();
            r.sides[usize::from(r.empires.0 != who)].casus_belli
        };
        g.senate.resent_ignored(&mut g.diplomacy, &g.parties);
        assert_eq!(feels(&g, 1, 0), 0, "nobody ignores it");
        g.senate.ignore(me, 0, true);
        g.senate.resent_ignored(&mut g.diplomacy, &g.parties);
        // -5, a third of it from a clean slate, as `0x5b4b50` damps it.
        assert_eq!((feels(&g, 1, 0), feels(&g, 2, 0)), (-1, -1));
        assert_eq!((feels(&g, 0, 1), feels(&g, 1, 2)), (0, 0));
        // Heeded again, it is as it was.
        g.senate.ignore(me, 0, false);
        g.senate.resent_ignored(&mut g.diplomacy, &g.parties);
        assert_eq!(feels(&g, 1, 0), -1);
    }

    #[test]
    fn elections_follow_the_term() {
        let mut g = Game::new(3, &[5, 1, 2]);
        g.senate.next_law = 99;
        g.senate.term = 0;
        g.turn();
        assert!(g.senate.election);
        let kinds = |g: &mut Game| -> Vec<(u32, String, Option<crate::reports::Value>)> {
            std::mem::take(&mut g.senate.reports)
                .into_iter()
                .map(|r| (r.empire.0, r.kind, r.value1))
                .collect()
        };
        let told = kinds(&mut g);
        assert_eq!(told.len(), 3);
        assert!(told
            .iter()
            .all(|t| t.1 == crate::reports::kind::SENATE_ELECTION_STARTS));
        assert_eq!(g.senate.leaders, [Some(EmpireId(0)), Some(EmpireId(2))]);
        // 51 + 21 of 83 votes for empire 2.
        g.senate.ballot(EmpireId(0), EmpireId(2)).unwrap();
        g.senate.ballot(EmpireId(2), EmpireId(2)).unwrap();
        g.senate.ballot(EmpireId(1), EmpireId(0)).unwrap();
        g.turn();
        assert!(!g.senate.election);
        assert_eq!(g.senate.president, Some(EmpireId(2)));
        let told = kinds(&mut g);
        assert_eq!(told.len(), 3);
        assert!(told
            .iter()
            .all(|t| t.1 == crate::reports::kind::NEW_PRESIDENT
                && t.2 == Some(crate::reports::Value::Empire(EmpireId(2)))));
        assert_eq!(g.senate.term, TERM);
        // The count leaves the leaders' shares: 72 of 83 and 11 of 83.
        assert_eq!(g.senate.last_share(EmpireId(2)), Some(86));
        assert_eq!(g.senate.last_share(EmpireId(0)), Some(13));
        assert_eq!(g.senate.last_share(EmpireId(1)), Some(0));
        g.senate.election = true;
        assert_eq!(g.senate.last_share(EmpireId(2)), None);
    }

    #[test]
    fn expulsion_and_readmission() {
        let mut g = Game::new(2, &[1, 1]);
        let mut b = Bill::new(BillId::Proposal(kind::EXPULSION), None, Some(EmpireId(1)));
        let world = World {
            rules: &g.rules,
            diplomacy_rules: &g.drules,
            parties: &g.parties,
            holdings: &g.holdings,
            stars: 0,
            ranks: None,
            year: 0,
            lapse_in_election: false,
        };
        take_effect(&b, &mut g.senate, &mut g.diplomacy, &world);
        assert!(!g.senate.sits(EmpireId(1)));
        assert!(g.senate.is_punished(EmpireId(1), punish::EXPULSION));
        b.id = BillId::Proposal(kind::CEASE_REDUCTION);
        take_effect(&b, &mut g.senate, &mut g.diplomacy, &world);
        assert_eq!(g.senate.seat(EmpireId(1)), seat::OBSERVER);
        take_effect(&b, &mut g.senate, &mut g.diplomacy, &world);
        assert_eq!(g.senate.seat(EmpireId(1)), seat::MEMBER);
    }

    #[test]
    fn leader_ties_go_by_power_rank() {
        let e = |i: u32| Some(EmpireId(i));
        // Three members level on 10 votes: 0 and 1 lead when 2 is reached.
        let leaders = |ranks: Option<&[u8]>, seed: u64| {
            let mut s = Senate::new((0..3).map(EmpireId));
            s.votes[..3].copy_from_slice(&[10, 10, 10]);
            find_leaders(&mut s, ranks, &mut GameRng::new(seed));
            s.leaders
        };
        // Above both: first, and the first leader second.
        assert_eq!(leaders(Some(&[2, 3, 1]), 0), [e(2), e(0)]);
        // Above the first, below the second: the first's place.
        assert_eq!(leaders(Some(&[3, 2, 1]), 0), [e(2), e(1)]);
        // Above the second only: the second's place.
        assert_eq!(leaders(Some(&[1, 3, 2]), 0), [e(0), e(2)]);
        for seed in 0..20 {
            // Level with the second only: it stays out, no roll.
            assert_eq!(leaders(Some(&[1, 2, 2]), seed), [e(0), e(1)]);
            // Above the first, the leaders level: a roll of 0 to 1.
            let l = leaders(Some(&[2, 2, 1]), seed);
            assert!(l == [e(2), e(1)] || l == [e(0), e(2)], "{l:?}");
            // Level with the first: the roll of 0 to 2.
            let l = leaders(Some(&[2, 1, 2]), seed);
            assert!(l == [e(2), e(1)] || l == [e(0), e(2)] || l == [e(0), e(1)]);
        }
        // Before any power snapshot, every tie rolls 0 to 2.
        let seen: Vec<_> = (0..40).map(|s| leaders(None, s)).collect();
        for l in [[e(2), e(1)], [e(0), e(2)], [e(0), e(1)]] {
            assert!(seen.contains(&l), "{l:?}");
        }
        // More votes still win outright.
        let mut s = Senate::new((0..3).map(EmpireId));
        s.votes[..3].copy_from_slice(&[5, 10, 7]);
        find_leaders(&mut s, Some(&[3, 2, 1]), &mut GameRng::new(1));
        assert_eq!(s.leaders, [e(1), e(2)]);
    }

    #[test]
    fn a_passed_bill_posts_its_start_sitrep() {
        let heard = |g: &mut Game, k: &str| -> Vec<(u32, Option<crate::reports::Value>)> {
            std::mem::take(&mut g.senate.reports)
                .into_iter()
                .filter(|r| r.kind == k)
                .map(|r| (r.empire.0, r.value1))
                .collect()
        };
        // A proposal.
        let mut g = Game::new(3, &[3, 1, 1]);
        g.rules.proposals[usize::from(kind::SANCTIONS)].start_sitrep = "OSPESSRP".into();
        g.senate.next_law = 99;
        let id = BillId::Proposal(kind::SANCTIONS);
        let target = Some(EmpireId(2));
        g.senate
            .propose(EmpireId(0), kind::SANCTIONS, EmpireId(2))
            .unwrap();
        g.turn();
        g.senate.second(EmpireId(1), id, target).unwrap();
        g.senate.cast(EmpireId(0), id, target, vote::FOR).unwrap();
        for _ in 0..3 {
            g.turn();
        }
        assert!(heard(&mut g, "OSPESSRP").is_empty(), "still voting");
        g.turn();
        assert!(g.senate.is_punished(EmpireId(2), punish::SANCTIONS));
        let bill = Some(crate::reports::Value::Bill { id, target });
        assert_eq!(
            heard(&mut g, "OSPESSRP"),
            [(0, bill.clone()), (1, bill.clone()), (2, bill)]
        );
        // A law the senate put forward.
        let mut g = Game::new(2, &[1, 1]);
        g.rules.laws[0].start_sitrep = "LW01SSIT".into();
        g.rules.laws[1].start_sitrep = "LW02SSIT".into();
        g.senate.next_law = 0;
        g.turn();
        let BillId::Law(row) = g.senate.bills[0].id else {
            panic!("a law");
        };
        let id = BillId::Law(row);
        g.senate.second(EmpireId(1), id, None).unwrap();
        g.senate.cast(EmpireId(0), id, None, vote::FOR).unwrap();
        for _ in 0..4 {
            g.turn();
        }
        assert_eq!(g.senate.laws.len(), 1);
        let name = ["LW01SSIT", "LW02SSIT"][usize::from(row)];
        let bill = Some(crate::reports::Value::Bill { id, target: None });
        assert_eq!(heard(&mut g, name), [(0, bill.clone()), (1, bill)]);
        // A failed bill posts none.
        let mut g = Game::new(2, &[1, 1]);
        g.rules.laws[0].start_sitrep = "LW01SSIT".into();
        g.rules.laws[1].start_sitrep = "LW02SSIT".into();
        g.senate.next_law = 0;
        for _ in 0..3 {
            g.turn();
        }
        let r = std::mem::take(&mut g.senate.reports);
        assert!(r.iter().any(|r| r.kind == crate::reports::kind::BILL_FAIL));
        assert!(!r.iter().any(|r| r.kind.starts_with("LW0")));
    }
}
