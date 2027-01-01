//! Intelligence: each empire's office of spies (`tIntelligenceOffices`,
//! empire `+0x26c`), its recruits in training and its spies.
//!
//! The intelligence budget pays the spies' upkeep and trains recruits
//! (`0x68c900`); a recruit becomes a spy with random talents
//! (`0x6cd6d0`). A person or the AI orders a spy into another empire,
//! back out, or into retirement; the turn's five spy phases (step 6)
//! carry the orders out with chains of dice, one row of
//! `SpyMissionDieRolls` per step (insertion, papers, capture, prison and
//! so on), and run the missions of spies in place. See
//! `docs/reverse-engineering/spies.md`.
//!
//! A mission that succeeds draws one of the `SpyMissions` rows of the
//! spy's circle and acts as a random event's effect on the target
//! (`0x6cc5e0`); one that lasts acts again at the start of the next
//! turns' spy step.
//!
//! Also ported: the effects that send reserve ships and ground units to
//! the delay box, destroy ships and strike buildings, the scandals, the
//! office's settings (orders 9 to `0xd`: spending rows, focus, items,
//! operation points and risk; see [`crate::command::Command::SpyItem`]),
//! the leaders' spy skills, and the AI's use of spies (`crate::ai`). The
//! original has no moles, and its disinformation points are worked out
//! only by the screens (`docs/reverse-engineering/spies.md`, pass 139).
//! No table uses the other effects on the ground unit pool (`0x67bba0`,
//! `0x67bd70`, `0x67be80`), so they are not ported.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x68c700: Office slot 54: spies ordered in (+0x78 = 1) try to get into their target (slot 44)
//   and go to status 2.
// - 0x68c7c0: Office slot 55: each spy in the field acts (0x6cd5f0), fingered spies may lose it, and
//   a spy out of luck is lost or may panic (+0x64).
// - 0x68d970: Office slot 8: takes a spy out of the office.
// - 0x6ccb00: A spy's loyalty with SpLoyal, at most 100.
// - 0x6ccba0: A spy's luck with SpLuck.
// - 0x6ccd10: A spy's cloak with SpCloak, held 1 to 10.
// - 0x6ccdc0: How fingered a spy is, with SpyFingr.
// - 0x6cce70: A spy's dagger with SpDagger, held 1 to 10.
// - 0x679650: Empire slot 158: order 0xc to the spy office (operation points and their cost);
//   Command::SpyOperations.
// - 0x67d500: Empire slot 163: order 0xb to the spy office (buy item i); Command::SpyItem.
// - 0x689bc0: Spies on the bench, away, or by empire; training and upkeep.
// - 0x68c330: Spies on the bench, away, or by empire; training and upkeep.
// - 0x68c380: Spies on the bench, away, or by empire; training and upkeep.
// - 0x68ca90: Spies on the bench, away, or by empire; training and upkeep.
// - 0x68e020: Spies on the bench, away, or by empire; training and upkeep.
// - 0x6ccf70: Spies on the bench, away, or by empire; training and upkeep.
// - 0x6cd8c0: Spies on the bench, away, or by empire; training and upkeep.
// - 0x6d25e0: Spies on the bench, away, or by empire; training and upkeep.
// - 0x6ce6c0: How many spies an office may hold (SpyTotal).

use moo3_core::hash::{StableHash, StateHasher};
use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::rules::spies::{misc, row, MissionRow, SpyRules, CIRCLES, SKILLS};

use crate::events::Effect;
use crate::leaders::PlainLeader;
use crate::modifiers::{Entry, Modifiers, Tag};
use crate::reports::{Report, SpyNews, Value};

/// Empire slots the office keeps a value for.
pub const EMPIRES: usize = 32;

/// The office's spending rows' defaults (`0x689270`): `+0x8` to `+0x10`
/// are 0, `+0x14` to `+0x1c` are 1.
pub const ROWS: [[i64; 2]; 3] = [[0, 1]; 3];

/// A spy's status (`+0x58`).
pub mod status {
    /// On the bench at home.
    pub const BENCH: u8 = 0;
    /// Inserted this turn; in the field from the next.
    pub const INSERTED: u8 = 2;
    pub const FIELD: u8 = 3;
    pub const PRISON: u8 = 4;
}

/// A spy's standing order (`+0x78`).
pub mod order {
    pub const NONE: u8 = 0;
    pub const INSERT: u8 = 1;
    pub const EXTRACT: u8 = 2;
    pub const RETIRE: u8 = 3;
}

/// The skills the dice ask about (`SpySkills` columns).
pub mod skill {
    pub const CHARMING: u8 = 2;
    pub const DISGUISES: u8 = 5;
    pub const FULLY_INDOCTRINATED: u8 = 8;
    pub const OLD_SCHOOL: u8 = 12;
    pub const PARANOID: u8 = 13;
    pub const SEDUCTIVE: u8 = 15;
}

/// The Science circle (`+0x10`): the computer sends these where it knows
/// more than the target (`0x623180`).
pub const SCIENCE_CIRCLE: u8 = 6;

/// One spy (`0x88` bytes).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Spy {
    pub owner: EmpireId,
    /// The empire it works in (`+8`).
    pub target: Option<EmpireId>,
    /// `+0xc`: 0 to 10 at birth; the dice count it twice.
    pub experience: i64,
    /// Its circle, 0 (none) to 6 (`+0x10`).
    pub circle: u8,
    /// Raw talents, 1 to 10 (`+0x14`, `+0x18`); the owner's `SpDagger`
    /// and `SpCloak` are added when read.
    pub dagger: i64,
    pub cloak: i64,
    /// `+0x1c`: the spy is lost when it (with `SpLuck`) runs out.
    pub luck: i64,
    /// `+0x20`, read with `SpLoyal`, at most 100.
    pub loyalty: i64,
    /// Up to three skills (`+0x28`).
    pub skills: Vec<u8>,
    /// Its row in `OperativeNames` (`+0x4c`).
    pub name: i64,
    /// How fingered the spy is (`+0x50`), read with `SpyFingr`.
    pub fingered: i64,
    /// What it cost to train (`+0x54`), before `SpyCost`; upkeep is a
    /// share of it.
    pub cost: i64,
    /// See [`status`].
    pub status: u8,
    /// Turns in the field (`+0x60`).
    pub field_turns: i64,
    /// Blown, or nearly out of luck (`+0x64`): it may panic.
    pub exposed: bool,
    /// Runs its mission a second time this turn (`+0x65`).
    pub again: bool,
    /// What a failed insertion (1) or extraction (2) left behind
    /// (`+0x68`), with the empire for an insertion (`+0x70`).
    pub result: u8,
    pub result_target: Option<EmpireId>,
    /// See [`order`], with the empire to go into (`+0x80`).
    pub order: u8,
    pub order_target: Option<EmpireId>,
    /// The outcome of the last mission that succeeded: how open the
    /// target is to black and to blue operations
    /// (`ActivityOpportunityMods` columns).
    pub mission: Option<(u8, u8)>,
    /// Caught or dead this phase; the slot is emptied afterwards.
    gone: bool,
}

/// A recruit in training (`0x18` bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Recruit {
    pub circle: u8,
    /// Turns to train, and turns left.
    pub time: i64,
    pub left: i64,
    /// `SpyTimeCost` plus the circle's cost, before `SpyCost`.
    pub cost: i64,
    pub loyalty: i64,
    /// What the treasury paid for it ([`recruit_cost`]), for the refund. Only
    /// in a game of version 1.3; stored and hashed only when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<i64>,
}

/// How many points of social state, and of the government's legitimacy, lost to a
/// scandal that blames nobody make a point of unrest in a game of 1.3. This scale
/// is the port's own: nothing in the original reads either. `Modifiers.txt` says a
/// point of legitimacy is worth half one of social state, and a Major scandal's
/// then add about as much unrest as its own row does.
const SOCIAL_STATE_PER_UNREST: i64 = 2;
const LEGITIMACY_PER_UNREST: i64 = 4;

/// Where a mission's or a scandal's modifiers go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    Empire(EmpireId),
    Planet(StarId, u8),
}

/// What a scandal does to the target's view of the empire it blames, each
/// added to what there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Offence {
    pub casus_belli: i64,
    pub relation: i64,
    pub core: i64,
}

/// One empire's intelligence office.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Office {
    /// AU a turn for intelligence (the empire's budget item 8).
    pub budget: i64,
    /// Recruits in training; a cancelled one leaves an empty place until
    /// the next turn.
    pub queue: Vec<Option<Recruit>>,
    /// Spies by slot; orders name them by slot, so emptied slots stay.
    pub spies: Vec<Option<Spy>>,
    /// The office's edge over each empire's (`+0x110`): `SpOff` less their
    /// `SpDef`. Worked out at the start of each turn.
    pub advantage: [i64; EMPIRES],
    /// How risky each empire is to spy on, 0 to 3 (`+0x6c`).
    pub risk: [i64; EMPIRES],
    /// Spies caught from each empire.
    pub caught: [i64; EMPIRES],
    /// The spending rows a person sets (order 9): each row's low value
    /// (`+0x8 + 4i`) and high value (`+0x14 + 4i`). Only the high value of
    /// row 1 reaches the game: the scandals read it (office slot 20,
    /// `0x677200`); the rest is the screen's.
    pub rows: [[i64; 2]; 3],
    /// Order 10 (`+0x50`, 1 to start). Read only by office slot 25, a
    /// getter, and the dead slot 67.
    pub focus: i64,
    /// Operation points (order `0xc`, `+0x58`): each mission roll adds
    /// them times `MiscMissionRollMods` column 9 (`0x68e2a0`).
    pub operations: i64,
}

impl Default for Office {
    fn default() -> Self {
        Self {
            budget: 0,
            queue: Vec::new(),
            spies: Vec::new(),
            advantage: [0; EMPIRES],
            risk: [0; EMPIRES],
            caught: [0; EMPIRES],
            rows: ROWS,
            focus: 1,
            operations: 0,
        }
    }
}

impl Office {
    /// The setting the scandals read (office slot 20 with 1: `+0x18`).
    pub fn scandal_setting(&self) -> i64 {
        self.rows[1][1]
    }

    /// Order `0xb`'s price for item `item` (office slot 24, `0x68d880`):
    /// 15 for item 0 (`0x6891b0`); for item 1 (`0x6890f0`) 3, plus 2 and
    /// each of its task forces (1 and its ships) for each sector (the port
    /// has one an empire), times the empire's Heavy Foot of Government,
    /// truncated; for item 2 (`0x6891d0`) the office's spy places
    /// (`+0xf0`) plus 2.
    pub fn item_cost(
        &self,
        item: u8,
        task_force_ships: &[usize],
        heavy_foot: Fixed,
    ) -> Option<i64> {
        Some(match item {
            0 => 15,
            1 => {
                let ships: i64 = task_force_ships.iter().map(|&n| 1 + n as i64).sum();
                (Fixed::from_int(3 + 2 + ships) * heavy_foot).trunc()
            }
            2 => self.spies.len() as i64 + 2,
            _ => return None,
        })
    }
}

/// Every empire's office, by empire slot.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Spies {
    pub offices: Vec<Office>,
    /// Missions still acting (the mission table's list, `+0x3c`); a
    /// finished one leaves its place empty for the next.
    pub lasting: Vec<Option<Lasting>>,
}

/// A mission that acts for more turns (`0x20` bytes, `0x6cdeb0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Lasting {
    /// Turns it still acts (`+0`).
    pub turns: i64,
    /// Its `SpyMissions` row (`+4`).
    pub row: usize,
    pub owner: EmpireId,
    pub target: EmpireId,
    /// The spy's dagger when it struck (`+0x18`).
    pub dagger: i64,
}

/// What a mission does to the rest of the galaxy, carried out as it
/// happens.
pub trait Host {
    /// The projects within reach of `empire` with an allowance of one
    /// (`0x55bd10`), for research sabotage.
    fn reach(&self, empire: EmpireId) -> Vec<usize>;
    /// One of `empire`'s projects costs half as much again (`0x55fd80`).
    fn sabotage(&mut self, empire: EmpireId, app: usize);
    /// `tLeaderModifiersEffect` slot 4 (`0x67efd0`): `mods` change a leader
    /// drawn from the empire's entourage. Gives its name, or nothing when it
    /// has none.
    fn strike_leader(
        &mut self,
        empire: EmpireId,
        mods: &[Entry],
        rng: &mut GameRng,
    ) -> Option<String>;
    /// Whether a number times the dagger reaches the effect as a number, as by
    /// [`crate::state::PastRules::leaders_untouched`].
    fn dagger_counts(&self) -> bool {
        false
    }
    /// Whether the rolls' table is read with its fractions cut, as by
    /// [`crate::state::PastRules::spy_fractions_cut`].
    fn fractions_cut(&self) -> bool {
        false
    }
    /// Whether missions, scandals and the dice do what the original's tables
    /// say, as in a game of version 1.3 (`GameState::spies_count`).
    fn spies_count(&self) -> bool {
        false
    }
    /// `mods` last until the economy has read them, in a game of 1.3.
    fn keep_effect(&mut self, on: On, mods: Vec<Entry>) {
        let _ = (on, mods);
    }
    /// How much `a` dislikes `b`: minus its casus belli and their relation;
    /// `None` when the two are not in contact. For a game of 1.3.
    fn dislike(&self, a: EmpireId, b: EmpireId) -> Option<i64> {
        let _ = (a, b);
        None
    }
    /// `target` holds a scandal against `accused`, in a game of 1.3.
    fn offend(&mut self, target: EmpireId, accused: EmpireId, offence: Offence) {
        let _ = (target, accused, offence);
    }
    /// `thief` steals one of `victim`'s technologies
    /// (`tStealTechnologyEffect` slot 4, `0x680e00`); the technology, if
    /// any.
    fn steal(&mut self, victim: EmpireId, thief: EmpireId, rng: &mut GameRng) -> Option<usize>;
    /// The id of technology `app`, for a report.
    fn tech_id(&self, app: usize) -> Option<String>;
    /// `empire`'s capital planet (empire slot 85), for a report.
    fn capital(&self, empire: EmpireId) -> Option<(moo3_core::StarId, u8)> {
        let _ = empire;
        None
    }
    /// Post a situation report.
    fn report(&mut self, report: Report);
    /// Whether `a` and `b` have a relation record (`0x5b36a0`).
    fn met(&self, a: EmpireId, b: EmpireId) -> bool;
    /// A scandal's flag on `target`'s view of `accused` (`0x5b3700`,
    /// side `+0x28`); nothing when they have not met.
    fn scandal_flag(&mut self, target: EmpireId, accused: EmpireId, flag: u32);
    /// `EvShRDly` and `EvGrRDly` (empire slots 150, `0x67b8c0`, and 154,
    /// `0x67bce0`): `n` draws among `empire`'s reserve ships (`troops`
    /// false) or its troop pool (true); each pick that is there and not
    /// already waiting starts to wait. Returns how many did.
    fn send_to_wait(&mut self, empire: EmpireId, troops: bool, n: i64, rng: &mut GameRng) -> i64;
    /// `EvShADes` (empire slot 151, `0x67b950`): `n` ships drawn from one
    /// of `empire`'s task forces are destroyed. Returns how many.
    fn destroy_active(&mut self, empire: EmpireId, n: i64, rng: &mut GameRng) -> i64;
    /// `EvBldDes` (`tDestroyBuildingEffect` slot 4, `0x6800a0`): one
    /// building drawn among those in `empire`'s economy areas of kind
    /// `class` is destroyed. Returns its planet and technology.
    fn destroy_building(
        &mut self,
        empire: EmpireId,
        class: i64,
        rng: &mut GameRng,
    ) -> Option<(moo3_core::StarId, u8, crate::modifiers::Tag)>;
}

impl Spies {
    /// Nothing is left of `e`: its office, the spies in it or on their way
    /// to it, and the missions still acting for or against it.
    pub fn forget(&mut self, e: EmpireId) {
        let i = e.0 as usize;
        if let Some(o) = self.offices.get_mut(i) {
            *o = Office::default();
        }
        for o in &mut self.offices {
            for s in &mut o.spies {
                if s.as_ref().is_some_and(|s| s.target == Some(e)) {
                    *s = None;
                }
                if let Some(s) = s {
                    s.result_target = s.result_target.filter(|&t| t != e);
                    if s.order_target == Some(e) {
                        (s.order, s.order_target) = (order::NONE, None);
                    }
                }
            }
            for a in [&mut o.advantage, &mut o.risk, &mut o.caught] {
                if let Some(a) = a.get_mut(i) {
                    *a = 0;
                }
            }
        }
        for l in &mut self.lasting {
            *l = l.filter(|l| l.owner != e && l.target != e);
        }
    }

    pub fn office(&self, e: EmpireId) -> Option<&Office> {
        self.offices.get(e.0 as usize)
    }

    pub fn office_mut(&mut self, e: EmpireId) -> &mut Office {
        let i = e.0 as usize;
        if self.offices.len() <= i {
            self.offices.resize_with(i + 1, Office::default);
        }
        &mut self.offices[i]
    }
}

/// What the dice read about an empire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Empire {
    pub id: EmpireId,
    pub alive: bool,
    pub government: u8,
    pub oppression: i64,
    /// The empire's modifiers (race, technologies, leaders, laws).
    pub mods: Modifiers,
    /// Its ruler's ability (empire slot 12 and leader slot 19), 0 with
    /// none.
    pub ruler: i64,
    /// Its press freedom (empire `+0x20c`, order 22 with setting 2): Free
    /// (0) to Banned (5).
    pub press: u8,
    /// The leaders in its intelligence office's jobs 0 (internal
    /// security) and 1 (the spy office), and in its government offices
    /// job (home job 0). See [`crate::leaders::Jobs`].
    pub internal_security: Option<PlainLeader>,
    pub spy_office: Option<PlainLeader>,
    pub government_offices: Option<PlainLeader>,
}

/// The cover-up's die (`0x68a790`, see `Dice::exposed`): the target's
/// internal security leader's ability, whole; the owner's government
/// offices leader's over the `Internal Security Ability Multiplier` row
/// (the original reads row 0, not the `Gov Offices Ability Divider`) and
/// its ruler's over the `Big Leader Ability Divider`; the target office's
/// `setting`; the owner's press freedom; all times the `Total
/// Multiplier`. The `Double Agent Adder` is never read.
fn cover_up_total(rules: &SpyRules, owner: Option<&Empire>, target: &Empire, setting: i64) -> i64 {
    let c = &rules.scandals;
    let over = |ability: i64, div: Fixed| {
        if div > Fixed::ZERO {
            Fixed::from_int(ability)
                .checked_div(div)
                .unwrap_or(Fixed::ZERO)
                .trunc()
        } else {
            0
        }
    };
    let mut x = target.internal_security.map_or(0, |l| i64::from(l.ability));
    if let Some(l) = owner.and_then(|o| o.government_offices) {
        x += over(i64::from(l.ability), c.cover_up[0]);
    }
    if let Some(o) = owner.filter(|o| o.ruler > 0) {
        x += over(o.ruler, c.cover_up[2]);
    }
    x += setting;
    let press = owner.map_or(0, |o| usize::from(o.press));
    x += c.press.get(press).copied().unwrap_or(0);
    (Fixed::from_int(x) * c.cover_up[4]).trunc()
}

/// The same in a game of version 1.3, by the rows' names: internal security
/// times its multiplier, the government offices over their own divider, and
/// the `Double Agent Adder` when the target has an `agent`.
fn cover_up_by_name(
    rules: &SpyRules,
    owner: Option<&Empire>,
    target: &Empire,
    (setting, agent): (i64, bool),
) -> i64 {
    let c = &rules.scandals;
    let over = |ability: i64, div: Fixed| {
        let share = Fixed::from_int(ability).checked_div(div);
        share.filter(|_| div > Fixed::ZERO).map_or(0, Fixed::trunc)
    };
    let ability = |l: Option<PlainLeader>| l.map_or(0, |l| i64::from(l.ability));
    let mut x = (Fixed::from_int(ability(target.internal_security)) * c.cover_up[0]).trunc();
    x += over(
        ability(owner.and_then(|o| o.government_offices)),
        c.cover_up[1],
    );
    x += over(owner.map_or(0, |o| o.ruler.max(0)), c.cover_up[2]);
    x += setting;
    let press = owner.map_or(0, |o| usize::from(o.press));
    x += c.press.get(press).copied().unwrap_or(0);
    if agent {
        x += c.cover_up[3].trunc();
    }
    (Fixed::from_int(x) * c.cover_up[4]).trunc()
}

/// What a leader in a spy job adds to the edge (`0x6d2390` by its type,
/// leader slot 13, plus `0x6d23c0` by its nature, slot 14), in the
/// offensive (0) or defensive (1) row. A plain leader (`tLeaderFB`)
/// answers 0 for both slots, so it reads the first type and nature
/// columns.
fn leader_edge(rules: &SpyRules, row: usize, leader: Option<&PlainLeader>) -> i64 {
    leader.map_or(0, |_| rules.leader_mod(row, 0, 0))
}

fn add(mods: &Modifiers, tag: &str) -> i64 {
    mods.add(Tag::new(tag)).trunc()
}

/// The owner's modifiers a spy reads.
#[derive(Debug, Clone, Copy, Default)]
struct Owner {
    luck: i64,
    cloak: i64,
    dagger: i64,
    loyalty: i64,
    fingered: i64,
    insert: i64,
}

impl Owner {
    fn new(mods: &Modifiers) -> Self {
        Self {
            luck: add(mods, "SpLuck"),
            cloak: add(mods, "SpCloak"),
            dagger: add(mods, "SpDagger"),
            loyalty: add(mods, "SpLoyal"),
            fingered: add(mods, "SpyFingr"),
            insert: add(mods, "SpInsert"),
        }
    }

    fn figures(&self, s: &Spy) -> Figures {
        Figures {
            cloak: (s.cloak + self.cloak).clamp(1, 10),
            dagger: (s.dagger + self.dagger).clamp(1, 10),
            luck: s.luck + self.luck,
            loyalty: (s.loyalty + self.loyalty).min(100),
        }
    }
}

/// What a spy counts for and the screens show: its own figures with its
/// owner's modifiers (`0x6ccd10`, `0x6cce70`, `0x6ccba0`, `0x6ccb00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figures {
    pub cloak: i64,
    pub dagger: i64,
    pub luck: i64,
    pub loyalty: i64,
}

/// The figures of `s`, whose owner has `mods`.
pub fn figures(mods: &Modifiers, s: &Spy) -> Figures {
    Owner::new(mods).figures(s)
}

impl Spy {
    /// A spy as the record's constructor leaves it (`0x6cc4c0`).
    pub fn new(owner: EmpireId) -> Self {
        Self {
            owner,
            target: None,
            experience: 0,
            circle: 0,
            dagger: 0,
            cloak: 0,
            luck: 0,
            loyalty: 0,
            skills: Vec::new(),
            name: 0,
            fingered: 0,
            cost: 0,
            status: status::BENCH,
            field_turns: 0,
            exposed: false,
            again: false,
            result: 0,
            result_target: None,
            order: order::NONE,
            order_target: None,
            mission: None,
            gone: false,
        }
    }

    fn has(&self, s: u8) -> bool {
        self.skills.contains(&s)
    }

    /// `0x6cd080`: never below 0.
    fn add_luck(&mut self, v: i64) {
        self.luck = (self.luck + v).max(0);
    }

    /// `0x6cd020`.
    fn add_loyalty(&mut self, v: i64) {
        self.loyalty = (self.loyalty + v).max(0);
    }

    /// `0x6ccfb0`.
    fn add_fingered(&mut self, v: i64) {
        if v < 0 && self.fingered + v < 0 {
            self.fingered = 0;
        } else {
            self.fingered += v;
        }
    }

    fn slot(&self) -> usize {
        self.target.map_or(0, |t| t.0 as usize).min(EMPIRES - 1)
    }
}

/// 1 to |n|, with n's sign (`0x6cd0a0` and its kin).
fn signed_roll(rng: &mut GameRng, n: i64) -> i64 {
    let r = rng.range_i64(1, n.abs() + 1);
    if n < 0 {
        -r
    } else {
        r
    }
}

/// Whether a check's roll is under its sum. The original compares without
/// sign (`0x68a3fd`, `0x68a594`), so a sum below 0 always passes; see
/// `docs/original-bugs.md`. With a `sign`, as in a game of version 1.3, it
/// fails.
fn under(roll: i64, sum: i64, sign: bool) -> bool {
    roll < sum || (sum < 0 && !sign)
}

/// The nearest whole number, a half away from 0. ([`Fixed::round`] is the
/// original's, which takes one from a whole number below 0.)
fn nearest(v: Fixed) -> i64 {
    let n = (v.abs() + Fixed::ONE.div_int(2)).trunc();
    if v < Fixed::ZERO {
        -n
    } else {
        n
    }
}

/// What a spy was doing when its dice turned against it (the last
/// argument of office slots 38 to 45: 0 to 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Doing {
    Insertion,
    Mission,
    Extraction,
    /// Hunted by the secret police.
    Hiding,
}

/// The dice of one office's spies.
struct Dice<'a> {
    rules: &'a SpyRules,
    owner: Owner,
    advantage: [i64; EMPIRES],
    risk: [i64; EMPIRES],
    /// The office's operation points (`+0x58`).
    operations: i64,
    /// Every office's scandal setting, by empire slot.
    settings: &'a [i64],
    empires: &'a [Empire],
    /// Spies on the bench in each empire's office.
    bench: &'a [i64],
    /// The empires that hold one of the office's spies in prison as the phase
    /// starts.
    jailers: Vec<EmpireId>,
    rng: &'a mut GameRng,
    /// (empire, spy's owner) for each spy an empire caught.
    caught: Vec<(usize, usize)>,
    planets: &'a [Vec<(StarId, u8)>],
    host: &'a mut dyn Host,
    /// Missions that go on acting.
    lasting: Vec<Lasting>,
}

impl Dice<'_> {
    fn luck(&self, s: &Spy) -> i64 {
        self.owner.figures(s).luck
    }
    fn cloak(&self, s: &Spy) -> i64 {
        self.owner.figures(s).cloak
    }
    fn dagger(&self, s: &Spy) -> i64 {
        self.owner.figures(s).dagger
    }
    fn loyalty(&self, s: &Spy) -> i64 {
        self.owner.figures(s).loyalty
    }
    fn fingered(&self, s: &Spy) -> i64 {
        s.fingered + self.owner.fingered
    }

    /// An office's scandal setting; 1 for an empire with none.
    fn setting(&self, e: Option<EmpireId>) -> i64 {
        e.and_then(|e| self.settings.get(e.0 as usize))
            .copied()
            .unwrap_or(ROWS[1][1])
    }

    /// Any empire, living or not (`0x6b4230`).
    fn empire(&self, id: EmpireId) -> Option<&Empire> {
        self.empires.iter().find(|e| e.id == id)
    }

    fn target(&self, s: &Spy) -> Option<&Empire> {
        let t = s.target?;
        self.empires.iter().find(|e| e.id == t && e.alive)
    }

    /// The target's oppression plus its spies on the bench per
    /// `ReserveSpiesPerOppressPt`.
    fn pressure(&self, t: &Empire) -> Fixed {
        let bench = self.bench.get(t.id.0 as usize).copied().unwrap_or(0);
        Fixed::from_int(t.oppression)
            + Fixed::from_int(bench).div_int(self.rules.reserve_per_oppression.max(1))
    }

    /// `0x68e2a0`: what the spy adds to a roll of `row`. The original reads
    /// the table's -1.5 for an escape as -15, so each point fingered costs a
    /// spy as much as ten were meant to; see `docs/original-bugs.md`.
    fn modifier(&self, s: &Spy, row: usize) -> i64 {
        let r = self.rules;
        let table = if self.host.fractions_cut() {
            &r.misc_cut
        } else {
            &r.misc
        };
        let misc = |column: usize| table.get(column).map_or(0, |c| c[row]);
        let mut m: i64 = s
            .skills
            .iter()
            .map(|&k| r.skill_mod(usize::from(k), row))
            .sum();
        m += self.advantage[s.slot()];
        m += self.cloak(s) * misc(misc::CLOAK) + self.dagger(s) * misc(misc::DAGGER);
        // In 1.3 these two count as the table has them, rounded together.
        let (operations, fingered) = (self.operations, self.fingered(s));
        m += if self.host.spies_count() {
            let exact = |n: i64, column: usize| {
                let cell = r.misc_exact.get(column).map_or(Fixed::ZERO, |c| c[row]);
                Fixed::from_int(n) * cell
            };
            nearest(exact(operations, misc::OPERATIONS) + exact(fingered, misc::FINGERED))
        } else {
            operations * misc(misc::OPERATIONS) + fingered * misc(misc::FINGERED)
        };
        let (pressure, government) = match self.target(s) {
            Some(t) => (self.pressure(t), Some(t.government)),
            None => (Fixed::from_int(2), None),
        };
        let column = match government {
            Some(0 | 9) => misc::UNIQUE_HIVE,
            Some(1 | 5 | 10) => misc::DESPOTIC,
            _ => misc::OTHER,
        };
        m + pressure.round() * misc(column)
    }

    /// One roll of `row`'s die plus the spy's modifier and `extra`.
    fn roll(&mut self, s: &Spy, row: usize, extra: i64) -> Option<usize> {
        let d = self.rng.range_i64(1, self.rules.die(row) + 1);
        let v = d + self.modifier(s, row) + extra;
        self.rules.outcome(row, v)
    }

    /// `0x68a2b0`: a d150 check on experience, talents, luck and loyalty.
    fn check(&mut self, s: &Spy) -> bool {
        let mut v = s.experience * 2 + (self.cloak(s) + self.dagger(s)) * 2;
        v += if self.risk[s.slot()] == 0 { 10 } else { -5 };
        v += self.luck(s) + self.loyalty(s);
        if s.has(skill::FULLY_INDOCTRINATED) {
            v += 10;
        }
        if s.has(skill::OLD_SCHOOL) {
            v += 5;
        }
        if let Some(t) = self.target(s) {
            v -= self.pressure(t).round();
        }
        v += self.advantage[s.slot()];
        under(self.rng.range_i64(1, 151), v, self.host.spies_count())
    }

    /// `0x68a420`: the saving roll (`SpySavingRolls`).
    fn saving(&mut self, s: &Spy) -> bool {
        let r = self.rules;
        let mut v = self.luck(s) + (self.cloak(s) + self.dagger(s)) / 2;
        if s.has(skill::OLD_SCHOOL) {
            v += r.saving[0];
        }
        if s.has(skill::CHARMING) {
            v += r.saving[1];
        }
        if s.has(skill::SEDUCTIVE) {
            v += r.saving[2];
        }
        if let Some(t) = self.target(s) {
            v -= self.pressure(t).round();
        }
        v += self.advantage[s.slot()];
        let roll = self.rng.range_i64(1, r.saving_die + 1);
        under(roll, v, self.host.spies_count())
    }

    /// Tell the owner, and the target where it hears, what became of `s`
    /// (`0x68dbf0`).
    fn tell(&mut self, s: &Spy, news: SpyNews) {
        for r in crate::reports::spy(news, s.owner, s.target, s.name) {
            self.host.report(r);
        }
    }

    /// The spy's end, told as `news`.
    fn dies(&mut self, s: &mut Spy, news: SpyNews) {
        self.tell(s, news);
        s.gone = true;
    }

    /// The spy goes to prison.
    fn jailed(&mut self, s: &mut Spy, news: SpyNews) {
        self.tell(s, news);
        s.status = status::PRISON;
    }

    fn luck_roll(&mut self, s: &mut Spy, n: i64) {
        let v = signed_roll(self.rng, n);
        s.add_luck(v);
    }

    fn loyalty_roll(&mut self, s: &mut Spy, n: i64) {
        let v = signed_roll(self.rng, n);
        s.add_loyalty(v);
    }

    fn fingered_roll(&mut self, s: &mut Spy, n: i64) {
        let v = signed_roll(self.rng, n);
        s.add_fingered(v);
    }

    /// `SpInsert` less the target's `SpRepel`.
    fn insert_edge(&self, s: &Spy) -> i64 {
        self.owner.insert - self.target(s).map_or(0, |t| add(&t.mods, "SpRepel"))
    }

    /// Office slot 44 (`0x68ba90`): getting into the target.
    fn insertion(&mut self, s: &mut Spy) -> bool {
        let edge = self.insert_edge(s);
        match self.roll(s, row::INSERTION, edge) {
            Some(0) => {
                s.add_luck(-2);
                self.evasion(s, Doing::Insertion)
            }
            Some(1) => {
                s.add_luck(-1);
                self.papers(s, Doing::Insertion)
            }
            Some(2) => self.papers(s, Doing::Insertion),
            Some(3) => {
                s.add_luck(-1);
                s.result = 1;
                s.result_target = s.target;
                self.tell(s, SpyNews::InsertFailed);
                false
            }
            Some(4) => self.fingered_step(s, Doing::Insertion),
            Some(5) => true,
            Some(6) => {
                s.again = true;
                true
            }
            _ => false,
        }
    }

    /// Slot 41 (`0x68b550`): getting out.
    fn extraction(&mut self, s: &mut Spy) -> bool {
        let edge = self.insert_edge(s);
        match self.roll(s, row::EXTRACTION, edge) {
            Some(0) => {
                s.add_luck(-2);
                self.evasion(s, Doing::Extraction)
            }
            Some(1) => {
                s.add_luck(-1);
                self.papers(s, Doing::Extraction)
            }
            Some(2) => {
                s.add_luck(-1);
                s.result = 2;
                s.result_target = None;
                self.tell(s, SpyNews::ExtractFailed);
                false
            }
            Some(3) => true,
            _ => false,
        }
    }

    /// Slot 45 (`0x68bd30`): the spy's papers are checked.
    fn papers(&mut self, s: &mut Spy, d: Doing) -> bool {
        match self.roll(s, row::PAPERS, 0) {
            Some(0) => {
                s.add_luck(-3);
                if self.saving(s) {
                    self.evasion(s, d)
                } else {
                    self.captured(s, d)
                }
            }
            Some(1) => {
                s.add_luck(-1);
                self.fingered_step(s, d)
            }
            Some(2) => true,
            Some(3) => {
                s.add_luck(1);
                true
            }
            _ => false,
        }
    }

    /// Slot 42 (`0x68b790`): the spy is fingered.
    fn fingered_step(&mut self, s: &mut Spy, d: Doing) -> bool {
        match self.roll(s, row::FINGERED, 0) {
            Some(0) => self.captured(s, d),
            Some(1) => {
                self.fingered_roll(s, 8);
                true
            }
            Some(2) => {
                self.fingered_roll(s, 6);
                true
            }
            Some(3) => {
                self.fingered_roll(s, 4);
                true
            }
            Some(4) => {
                s.add_fingered(1);
                true
            }
            Some(5) => {
                if self.saving(s) {
                    self.luck_roll(s, 4);
                }
                true
            }
            _ => false,
        }
    }

    /// A spy who got away tells its owner what came to nothing.
    fn slips_away(&mut self, s: &Spy, d: Doing) {
        match d {
            Doing::Insertion => self.tell(s, SpyNews::InsertFailedEvades),
            Doing::Mission => self.tell(s, SpyNews::MissionFailedEvades),
            Doing::Extraction => self.tell(s, SpyNews::ExtractFailedEvades),
            Doing::Hiding => {}
        }
    }

    /// Slot 40 (`0x68b3c0`): the spy tries to slip away.
    fn evasion(&mut self, s: &mut Spy, d: Doing) -> bool {
        match self.roll(s, row::EVASION, 0) {
            Some(0) => self.squeezed(s),
            Some(1) => {
                if self.saving(s) {
                    self.luck_roll(s, -6);
                    false
                } else {
                    self.captured(s, d)
                }
            }
            Some(2) => {
                if self.saving(s) {
                    false
                } else {
                    s.exposed = true;
                    self.fingered_step(s, d)
                }
            }
            Some(3) => {
                self.slips_away(s, d);
                false
            }
            Some(4) => {
                self.luck_roll(s, 4);
                self.slips_away(s, d);
                false
            }
            Some(5) => true,
            _ => false,
        }
    }

    /// Slot 38 (`0x68af90`): the spy is caught.
    fn captured(&mut self, s: &mut Spy, d: Doing) -> bool {
        match self.roll(s, row::CAPTURED, 0) {
            Some(0) => self.squeezed(s),
            Some(1) => {
                if self.check(s) {
                    let news = if s.status == status::PRISON {
                        SpyNews::DeadSuicideEscaping
                    } else {
                        SpyNews::DeadSuicideCaptured
                    };
                    self.dies(s, news);
                    false
                } else {
                    self.squeezed(s)
                }
            }
            Some(2) => {
                if !self.check(s) {
                    let news = if s.status == status::PRISON {
                        SpyNews::DeadKilledEscaping
                    } else {
                        SpyNews::DeadKilledCaptured
                    };
                    self.dies(s, news);
                    false
                } else if !self.saving(s) {
                    self.squeezed(s)
                } else {
                    let r = self.escape(s, d);
                    s.add_luck(-1);
                    r
                }
            }
            Some(3) => {
                let r = self.escape(s, d);
                if r && s.status != status::PRISON {
                    self.tell(s, SpyNews::EscapesCapture);
                }
                r
            }
            Some(4) => {
                let r = self.evasion(s, d);
                self.luck_roll(s, 3);
                r
            }
            Some(5) => true,
            _ => false,
        }
    }

    /// Slot 39 (`0x68b170`): the spy tries to escape.
    fn escape(&mut self, s: &mut Spy, d: Doing) -> bool {
        match self.roll(s, row::ESCAPE, 0) {
            Some(0) => self.squeezed(s),
            Some(1) => {
                if self.check(s) {
                    self.dies(s, SpyNews::DeadSuicideEscaping);
                    false
                } else {
                    self.captured(s, d)
                }
            }
            Some(2) => {
                if self.check(s) {
                    if self.saving(s) {
                        s.exposed = true;
                        let r = self.fingered_step(s, d);
                        s.add_luck(-1);
                        r
                    } else {
                        let r = self.evasion(s, d);
                        s.add_luck(-2);
                        r
                    }
                } else {
                    if self.saving(s) {
                        if s.status != status::PRISON {
                            self.jailed(s, SpyNews::PrisonEscapeCapture);
                        }
                    } else if self.saving(s) {
                        self.dies(s, SpyNews::DeadKilledEscaping);
                    } else {
                        self.squeezed(s);
                        s.add_luck(-2);
                    }
                    false
                }
            }
            Some(3) => {
                if self.saving(s) {
                    self.fingered_step(s, d)
                } else {
                    let r = self.evasion(s, d);
                    s.add_luck(-1);
                    r
                }
            }
            Some(4) => {
                let r = self.fingered_step(s, d);
                self.luck_roll(s, 3);
                r
            }
            Some(5) => true,
            _ => false,
        }
    }

    /// Slot 47 (`0x68c060`): the spy is squeezed for what it knows.
    fn squeezed(&mut self, s: &mut Spy) -> bool {
        match self.roll(s, row::SQUEEZED, 0) {
            Some(0) => {
                if self.check(s) {
                    if let Some(t) = self.target(s) {
                        self.caught.push((t.id.0 as usize, s.owner.0 as usize));
                    }
                    self.dies(s, SpyNews::DeadKilledSqueeze);
                }
                false
            }
            Some(1) => {
                if self.check(s) {
                    self.jailed(s, SpyNews::PrisonSqueeze);
                }
                false
            }
            Some(2) => {
                self.jailed(s, SpyNews::PrisonSqueeze);
                false
            }
            Some(3) => {
                if self.saving(s) {
                    self.fingered_roll(s, 10);
                    s.exposed = true;
                } else {
                    self.jailed(s, SpyNews::PrisonSqueeze);
                }
                false
            }
            Some(4) => {
                self.tell(s, SpyNews::SqueezeLetGo);
                true
            }
            Some(5) => {
                self.luck_roll(s, 4);
                self.tell(s, SpyNews::SqueezeLetGo);
                true
            }
            _ => false,
        }
    }

    /// Slot 43 (`0x68b8c0`): a turn in prison.
    fn imprisoned(&mut self, s: &mut Spy) -> bool {
        match self.roll(s, row::IMPRISONED, 0) {
            Some(0) => {
                self.luck_roll(s, -4);
                self.loyalty_roll(s, -10);
                self.squeezed(s)
            }
            Some(1) => {
                s.add_luck(-2);
                self.loyalty_roll(s, -7);
                if self.check(s) {
                    false
                } else {
                    self.squeezed(s)
                }
            }
            Some(2) => {
                s.add_luck(-1);
                self.loyalty_roll(s, -5);
                false
            }
            Some(3) => {
                if self.check(s) {
                    self.escape(s, Doing::Mission)
                } else {
                    s.add_luck(-1);
                    s.add_loyalty(-2);
                    false
                }
            }
            Some(4) => {
                if self.saving(s) {
                    self.escape(s, Doing::Mission)
                } else {
                    s.add_luck(-1);
                    s.add_loyalty(-1);
                    false
                }
            }
            Some(5) => {
                if self.saving(s) {
                    true
                } else {
                    self.escape(s, Doing::Mission)
                }
            }
            _ => false,
        }
    }

    /// Slot 46 (`0x68be50`): the target's secret police search.
    fn secret_police(&mut self, s: &mut Spy) -> bool {
        match self.roll(s, row::SECRET_POLICE, 0) {
            Some(0) => {
                self.squeezed(s);
                false
            }
            Some(1) => {
                if self.saving(s) {
                    self.escape(s, Doing::Hiding)
                } else {
                    self.captured(s, Doing::Hiding)
                }
            }
            Some(2) => {
                if self.check(s) {
                    self.papers(s, Doing::Hiding)
                } else if self.saving(s) {
                    self.escape(s, Doing::Hiding)
                } else {
                    let r = self.captured(s, Doing::Hiding);
                    self.luck_roll(s, -4);
                    r
                }
            }
            Some(3) => {
                if self.saving(s) {
                    s.exposed = true;
                    true
                } else if self.saving(s) {
                    self.evasion(s, Doing::Hiding)
                } else {
                    let r = self.escape(s, Doing::Hiding);
                    s.add_luck(-1);
                    r
                }
            }
            Some(4) => {
                if self.saving(s) {
                    true
                } else {
                    self.fingered_step(s, Doing::Hiding)
                }
            }
            Some(5) => true,
            _ => false,
        }
    }

    /// Slot 37 (`0x68aa00`): the spy's mission. A success carries the two
    /// numbers that pick what the mission does.
    fn mission(&mut self, s: &mut Spy) -> Option<(u8, u8)> {
        let ok = |r: bool| r.then_some((0, 0));
        match self.roll(s, row::MISSION, 0) {
            Some(0) => {
                if self.saving(s) {
                    ok(self.captured(s, Doing::Mission))
                } else {
                    ok(self.squeezed(s))
                }
            }
            Some(1) => {
                if self.saving(s) || self.check(s) {
                    ok(self.escape(s, Doing::Mission))
                } else {
                    ok(self.captured(s, Doing::Mission))
                }
            }
            Some(2) => {
                if self.check(s) {
                    Some(if self.saving(s) { (1, 2) } else { (2, 3) })
                } else if self.saving(s) {
                    self.tell(s, SpyNews::MissionFailed);
                    None
                } else if self.saving(s) {
                    ok(self.fingered_step(s, Doing::Mission))
                } else {
                    ok(self.evasion(s, Doing::Mission))
                }
            }
            Some(3) => Some(if self.check(s) { (1, 2) } else { (2, 3) }),
            Some(4) => Some((1, 1)),
            Some(5) => Some((0, 1)),
            Some(6) => Some((0, 0)),
            Some(7) => {
                self.luck_roll(s, 2);
                Some((0, 0))
            }
            _ => {
                self.tell(s, SpyNews::MissionFailed);
                None
            }
        }
    }

    /// `0x6cd5f0`: a turn in prison, or the spy's mission.
    fn act(&mut self, s: &mut Spy) {
        if s.status == status::PRISON {
            s.exposed = true;
            if self.imprisoned(s) {
                self.tell(s, SpyNews::EscapesPrison);
                s.status = status::FIELD;
            }
        } else if let Some(m) = self.mission(s) {
            s.mission = Some(m);
            self.carry_out(s, m);
        }
    }

    /// `0x6cc5e0`: what a successful mission does. A row of the spy's
    /// circle is drawn, its effect strikes the target, the owner hears of
    /// it and a mission of more than a turn goes on acting.
    fn carry_out(&mut self, s: &Spy, (black, blue): (u8, u8)) {
        let Some(target) = s.target else { return };
        let Some(row) = draw(self.rules, s.circle, black, blue, self.rng) else {
            return;
        };
        let Some(m) = self.rules.missions.get(row) else {
            return;
        };
        let dagger = self.dagger(s);
        // StealTech reads the thief instead of its dagger (`0x6cea80`).
        let thief = (m.id == "SPYMIS26").then_some(s.owner);
        let Some(struck) = strike(
            m,
            (target, dagger, thief),
            self.planets,
            &mut *self.host,
            self.rng,
        ) else {
            return;
        };
        // The thief hears of a theft with the technology and the victim,
        // and nothing when none was taken (`0x9c6060`/`0x9c6064`, set by
        // `0x680e00` and cleared after each mission); every other mission
        // names its target.
        if !m.source.is_empty() {
            let target = Value::Empire(target);
            let r = Report::new(s.owner, m.source.as_str());
            let r = match struck.stolen {
                _ if m.source != "StealTechS" => Some(r.value1(target)),
                Some(app) => self
                    .host
                    .tech_id(app)
                    .map(|id| r.value1(Value::Tech(id)).value2(target)),
                None => None,
            };
            if let Some(r) = r {
                self.host.report(r);
            }
        }
        if m.turns > 1 {
            self.lasting.push(Lasting {
                turns: i64::from(m.turns) - 1,
                row,
                owner: s.owner,
                target,
                dagger,
            });
        }
        self.scandal(s, target, (m.cover_up, m.scandal));
    }

    /// What follows a mission (`0x6cc5e0`, the owner's office slots 56 to
    /// 63): unless it is covered up, a scandal of some level breaks in
    /// the target; the target may blame someone. In the original its modifiers
    /// go on lists the ageing step empties, and its diplomatic modifiers are
    /// ones the relation ignores, so only its dice and flags remain. In 1.3
    /// they count: unrest, and for a target that blames nobody its social state
    /// and the government's legitimacy, as unrest too (nothing reads either:
    /// `Modifiers.txt` weighs a point of them 20 and 10 against unrest's 20).
    fn scandal(&mut self, s: &Spy, target: EmpireId, (cover_up, factor): (i64, i64)) {
        let Some(roll) = self.exposed(s, cover_up) else {
            return;
        };
        let level = self.fallout_level(s, roll, factor);
        let row = level.and_then(|l| self.rules.scandals.fallout.get(l).copied());
        let row = row.unwrap_or_default();
        // Slot 63 (`0x68ce90`): the faction roll is dropped.
        self.rng.range_i64(1, row.faction_die + 1);
        let unrest = self.rng.range_i64(1, row.unrest_die + 1) + row.unrest_mod;
        if matches!(level, Some(2..=4)) {
            // Slot 59 (`0x689ed0`): `EvEmpMod` `MdUnrest-=` on the target,
            // whose modifier the ageing step drops; the target hears
            // `CitizenFearT` with its capital.
            let _ = crate::events::effect_of("EvEmpMod", &format!("MdUnrest-={unrest}"), self.rng);
            let mut r = Report::new(target, crate::reports::kind::CITIZEN_FEAR);
            let capital = self.host.capital(target);
            r.value1 = capital.map(|(star, orbit)| Value::Planet { star, orbit });
            self.host.report(r);
            if self.host.spies_count() {
                self.stir(target, Fixed::from_int(unrest));
            }
        }
        match self.accused(s, target) {
            Some(accused) => {
                self.diplomatic_fallout(target, accused, level);
                if self.host.spies_count() {
                    self.tell_blame(target, accused, s.owner);
                }
            }
            None => {
                // Slot 60 (`0x68cad0`): `SocState` and a roll of
                // `GovLegit` on the target's own list.
                let die = level
                    .and_then(|l| self.rules.scandals.legitimacy_die.get(l))
                    .copied()
                    .unwrap_or(0);
                let mut legitimacy = 0;
                if die > 0 {
                    legitimacy = self.rng.range_i64(1, die + 1);
                }
                if self.host.spies_count() {
                    let social = level.and_then(|l| self.rules.scandals.social.get(l));
                    let social = Fixed::from_int(-social.copied().unwrap_or(0));
                    let unrest = social.div_int(SOCIAL_STATE_PER_UNREST)
                        + Fixed::from_int(legitimacy).div_int(LEGITIMACY_PER_UNREST);
                    self.stir(target, unrest);
                }
            }
        }
    }

    /// Unrest in all of `target` for a turn, in a game of 1.3.
    fn stir(&mut self, target: EmpireId, unrest: Fixed) {
        if unrest > Fixed::ZERO {
            let rise = Entry {
                tag: Tag::new("MdUnrest"),
                op: crate::modifiers::Combine::Add,
                value: unrest,
            };
            self.host.keep_effect(On::Empire(target), vec![rise]);
        }
    }

    /// The original's texts for who blames whom, which it never posts: to the
    /// target, and to the accused, rightly or not.
    fn tell_blame(&mut self, target: EmpireId, accused: EmpireId, owner: EmpireId) {
        use crate::reports::kind;
        let by = Value::Empire(target);
        let to_target = Report::new(target, kind::SCANDAL_ACCUSER);
        self.host.report(to_target.value1(Value::Empire(accused)));
        let told = match accused == owner {
            true => kind::SCANDAL_CORRECT,
            false => kind::SCANDAL_LIE,
        };
        self.host.report(Report::new(accused, told).value1(by));
    }

    /// Slot 57 (`0x68a790`): the cover-up. `None` when the mission stays
    /// hidden (or has no target), else the roll, at most `cover_up`. The
    /// roll is one to the sum of the target's internal security leader's
    /// ability (whole: the `Internal Security Ability Multiplier` row is
    /// never read), the owner's government offices leader's ability over
    /// that multiplier row (not the `Gov Offices Ability Divider`: see
    /// `docs/original-bugs.md`), the owner's ruler's over the `Big Leader`
    /// divider, the target office's setting 1 (1: the orders that change
    /// it are not ported) and the owner's press freedom, times the total
    /// multiplier.
    fn exposed(&mut self, s: &Spy, cover_up: i64) -> Option<i64> {
        let target = self.empire(s.target?)?;
        let owner = self.empires.iter().find(|e| e.id == s.owner);
        let setting = self.setting(s.target);
        let total = if self.host.spies_count() {
            let agent = self.jailers.contains(&target.id);
            cover_up_by_name(self.rules, owner, target, (setting, agent))
        } else {
            cover_up_total(self.rules, owner, target, setting)
        };
        let roll = self.rng.range_i64(1, total + 1);
        (cover_up >= roll).then_some(roll)
    }

    /// Slot 58 (`0x68c250`): the level, Slight (0) to Major (4): a roll of
    /// the `DieSize`, plus the cover-up roll over 5 rounded up and the
    /// mission's scandal factor, less the target's ruler's ability and
    /// its office's setting 1. `None` past every level.
    fn fallout_level(&mut self, s: &Spy, roll: i64, factor: i64) -> Option<usize> {
        let c = &self.rules.scandals;
        let d = self.rng.range_i64(1, c.die + 1);
        let mut v = crate::projects::ceil(Fixed::from_int(roll).div_int(5)) + factor;
        if let Some(t) = s.target.and_then(|t| self.empire(t)) {
            v -= t.ruler + self.setting(Some(t.id));
        }
        let total = d + v;
        c.fallout.iter().position(|f| total <= f.max)
    }

    /// Slots 56 and 61 (`0x68a5b0`, `0x68d020`): whom the target blames.
    /// The scandal roll (with the owner's press) gives a certainty; a
    /// lottery over its row picks rightly accused, a known enemy or none
    /// (weights as they are, no threshold: `0x68d0c7`). A known enemy is drawn the
    /// same way from the empires the target has no record with (2 balls
    /// each: the original counts minus the two relation bands, -1 each
    /// without a record). Rightly accused falls through to the "none"
    /// exit (a missing `break`), so the spy's owner is never blamed; see
    /// `docs/original-bugs.md`. In 1.3 it is, and a known enemy is one the
    /// target is in contact with and dislikes, the more the likelier.
    fn accused(&mut self, s: &Spy, target: EmpireId) -> Option<EmpireId> {
        let press = self
            .empires
            .iter()
            .find(|e| e.id == s.owner)
            .map_or(0, |o| usize::from(o.press));
        let extra = self.empire(target).map_or(0, |_| {
            self.rules
                .attribution_press
                .get(press)
                .copied()
                .unwrap_or(0)
        });
        let certainty = match self.roll(s, row::SCANDAL, extra)? {
            c @ 0..=4 => c,
            6 => 5,
            _ => return None,
        };
        let c = &self.rules.scandals;
        let balls: Vec<(usize, i64)> = (0..3)
            .map(|col| (col, c.attribution[certainty][col]))
            .filter(|&(_, w)| w != 0)
            .collect();
        let counts = self.host.spies_count();
        match lottery(self.rng, &balls)? {
            0 if counts => return Some(s.owner),
            1 => {}
            _ => return None,
        }
        if counts {
            let enemies: Vec<(EmpireId, i64)> = self
                .empires
                .iter()
                .filter(|e| e.alive && e.id != target && e.id != s.owner)
                .filter_map(|e| Some((e.id, self.host.dislike(target, e.id)?)))
                .filter(|&(_, w)| w > 0)
                .collect();
            return crate::ground::plain_pick(&enemies, Fixed::ZERO, self.rng);
        }
        let strangers: Vec<(EmpireId, i64)> = self
            .empires
            .iter()
            .filter(|e| e.id != target && !self.host.met(target, e.id))
            .map(|e| (e.id, 2))
            .collect();
        crate::ground::plain_pick(&strangers, Fixed::ZERO, self.rng)
    }

    /// Slot 62 (`0x68cbc0`): `CasusBel -=` and `DiploPts -=` (sums of the
    /// level's dice) and `BaseCore +=` the offended core reaction when
    /// above 0, applied as the target's view of the accused. The relation
    /// takes only `+=`, so they do nothing; a Significant, Big or Major
    /// scandal sets a flag on that view (`0x8000`, `0x4000`, `0x2000`). In 1.3
    /// all three count.
    fn diplomatic_fallout(&mut self, target: EmpireId, accused: EmpireId, level: Option<usize>) {
        let d = level
            .and_then(|l| self.rules.scandals.diplomatic.get(l))
            .copied()
            .unwrap_or_default();
        let mut offence = Offence {
            core: d.core,
            ..Offence::default()
        };
        for _ in 0..d.casus_belli_dice {
            offence.casus_belli -= self.rng.range_i64(1, d.casus_belli_die + 1);
        }
        for _ in 0..d.relation_dice {
            offence.relation -= self.rng.range_i64(1, d.relation_die + 1);
        }
        if self.host.spies_count() {
            self.host.offend(target, accused, offence);
        }
        let flag = match level {
            Some(2) => 0x8000,
            Some(3) => 0x4000,
            Some(4) => 0x2000,
            _ => 0,
        };
        if flag != 0 {
            self.host.scandal_flag(target, accused, flag);
        }
    }

    /// The panic check of phase 2 (`0x68c3d0`): `true` when the spy
    /// bolts for home.
    fn panics(&mut self, s: &Spy) -> bool {
        let p = &self.rules.panic;
        let (pressure, government) = match self.target(s) {
            Some(t) => (self.pressure(t), Some(t.government)),
            None => (Fixed::from_int(2), None),
        };
        let factor = match government {
            Some(0 | 9) => p[0],
            Some(1 | 5 | 10) => p[1],
            _ => p[2],
        };
        let mut v = (factor * pressure).trunc();
        let mut f = Fixed::from_int(self.fingered(s));
        if !s.has(skill::PARANOID) {
            f = f.div_int(2);
        }
        v += crate::projects::ceil(f);
        v += p[3].trunc() - self.luck(s) + p[4].trunc() - self.loyalty(s);
        v >= self.rng.range_i64(1, 101)
    }
}

/// `0x6cfc70`: a mission of the spy's circle, by lottery: each row's
/// balls, black and blue operations times how open the target is to
/// them, rounded down, however few (see [`lottery`]). A row of class `NA` draws nothing.
fn draw(rules: &SpyRules, circle: u8, black: u8, blue: u8, rng: &mut GameRng) -> Option<usize> {
    let open = |i: u8| {
        rules
            .activity
            .get(usize::from(i))
            .copied()
            .unwrap_or(Fixed::ZERO)
    };
    let mut balls = Vec::new();
    for (i, m) in rules.missions.iter().enumerate() {
        if m.circle != circle {
            continue;
        }
        let b = Fixed::from_int(m.balls);
        let b = match m.ops {
            0 => b * open(black),
            1 => b * open(blue),
            _ => b,
        };
        add_balls(&mut balls, i, b.trunc());
    }
    let row = lottery(rng, &balls)?;
    (rules.missions.get(row)?.class != "NA").then_some(row)
}

/// `0x6ce9d0`: the text the effect reads, by `DaggerUsage`. The original
/// puts the number itself in the text as one character (`0x6e63d0`), not its
/// digits, so an effect that reads a number finds none (an original bug, see
/// `docs/original-bugs.md`). `digits` writes it out, by the older rule.
fn with_dagger(m: &MissionRow, dagger: i64, digits: bool, rng: &mut GameRng) -> String {
    let n = moo3_data::rules::diplomacy::atoi(&m.modifiers);
    let n = match m.dagger {
        1 => n * dagger,
        2 => n * rng.range_i64(1, dagger + 1),
        _ => return m.modifiers.clone(),
    };
    if digits {
        n.to_string()
    } else {
        char::from(n as u8).to_string()
    }
}

/// What a mission's effect did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Struck {
    /// The technology a theft took.
    stolen: Option<usize>,
}

/// A mission's effect on `target` for one turn (`0x6cc5e0` and
/// `0x6cdf00`): the effect of its class takes the target (a planet of it
/// for planet modifiers, a roll), reads the row's text with the dagger
/// (or the thief's number for StealTech), takes a turn with the
/// first-turn flag (which posts the row's target report) and applies its
/// modifiers. `None` for a class the original cannot make.
///
/// The modifiers go on the target's lists, which the ageing step empties
/// (empire slot 49) before anything reads them, so they never count; see
/// `docs/original-bugs.md`. In 1.3 they last ([`Host::keep_effect`]), and a
/// number times the dagger is one.
fn strike(
    m: &MissionRow,
    (target, dagger, thief): (EmpireId, i64, Option<EmpireId>),
    planets: &[Vec<(StarId, u8)>],
    host: &mut dyn Host,
    rng: &mut GameRng,
) -> Option<Struck> {
    if !crate::events::known_class(&m.class) {
        return None;
    }
    let done = Some(Struck::default());
    let mut at = None;
    if m.class == "EvPltMod" {
        let own = planets
            .get(target.0 as usize)
            .map_or(&[][..], Vec::as_slice);
        if !own.is_empty() {
            at = Some(own[rng.range_i64(0, own.len() as i64) as usize]);
        }
    }
    let text = match thief {
        Some(t) => t.0.to_string(),
        None => {
            let digits = host.dagger_counts() || host.spies_count();
            with_dagger(m, dagger, digits, rng)
        }
    };
    let tech_report = |host: &mut dyn Host, app: usize| {
        if !m.target.is_empty() {
            let mut r = Report::new(target, m.target.as_str());
            r.value1 = host.tech_id(app).map(Value::Tech);
            r.value2 = Some(Value::Empire(target));
            host.report(r);
        }
    };
    // `tStealTechnologyEffect`: the text is the thief's number (slot 7,
    // a byte; 0 when it is not a number).
    if m.class == "EvTechXf" {
        let thief = crate::events::strict(&text).map_or(0, |n| u32::from(n as u8));
        let stolen = host.steal(target, EmpireId(thief), rng);
        if let Some(app) = stolen {
            tech_report(host, app);
        }
        return Some(Struck { stolen });
    }
    // `tSendReserveShipsToDelayBox` and `tSendReserveGruntsToDelayBox`
    // (slot 4, `0x680740`, `0x680b00`): the text is the count; the target
    // report has the number that went.
    if matches!(m.class.as_str(), "EvShRDly" | "EvGrRDly" | "EvShADes") {
        let n = crate::events::strict(&text).unwrap_or(0);
        let sent = if m.class == "EvShADes" {
            // `tDestroyActiveShips` (`0x680830`).
            host.destroy_active(target, n, rng)
        } else {
            host.send_to_wait(target, m.class == "EvGrRDly", n, rng)
        };
        if sent != 0 && !m.target.is_empty() {
            let mut r = Report::new(target, m.target.as_str());
            r.value1 = Some(Value::Number(sent));
            host.report(r);
        }
        return done;
    }
    // The text is the area kind; the target report has the planet and
    // the building.
    if m.class == "EvBldDes" {
        let class = crate::events::strict(&text).unwrap_or(0);
        if let Some((star, orbit, id)) = host.destroy_building(target, class, rng) {
            if !m.target.is_empty() {
                let mut r = Report::new(target, m.target.as_str());
                r.value1 = Some(Value::Planet { star, orbit });
                r.value2 = Some(Value::Tech(id.to_string()));
                host.report(r);
            }
        }
        return done;
    }
    let effect = crate::events::effect_of(&m.class, &text, rng)?;
    if host.spies_count() {
        let on = match &effect {
            Effect::Empire(mods) => Some((On::Empire(target), mods)),
            Effect::Planet { mods, .. } => at.map(|(star, orbit)| (On::Planet(star, orbit), mods)),
            _ => None,
        };
        if let Some((on, mods)) = on {
            host.keep_effect(on, mods.clone());
        }
    }
    match effect {
        // `0x67ebc0`, as for planet modifiers.
        Effect::Empire(_) if !m.target.is_empty() => {
            let mut r = Report::new(target, m.target.as_str());
            let capital = host.capital(target);
            r.value1 = capital.map(|(star, orbit)| Value::Planet { star, orbit });
            host.report(r);
        }
        // An assassin: its target hears which leader was struck.
        Effect::Leader(mods) => {
            let name = host.strike_leader(target, &mods, rng);
            if let (Some(name), false) = (name, m.target.is_empty()) {
                let r = Report::new(target, m.target.as_str());
                host.report(r.value1(Value::Leader(name)));
            }
        }
        Effect::Planet { .. } => {
            if let (Some((star, orbit)), false) = (at, m.target.is_empty()) {
                let mut r = Report::new(target, m.target.as_str());
                r.value1 = Some(Value::Planet { star, orbit });
                host.report(r);
            }
        }
        Effect::Sabotage(n) => {
            let list = host.reach(target);
            for _ in 0..n.max(0) {
                if list.is_empty() {
                    break;
                }
                let app = list[rng.range_i64(0, list.len() as i64) as usize];
                host.sabotage(target, app);
                let mut r = Report::new(target, m.target.as_str());
                r.value1 = host.tech_id(app).map(Value::Tech);
                if !m.target.is_empty() {
                    host.report(r);
                }
            }
        }
        _ => {}
    }
    done
}

/// The start of the spy step (`0x6cecf0`): each lasting mission, in
/// place order, loses a turn and strikes again; one with no turns left
/// ends.
pub fn lasting_turn(world: &World<'_>, spies: &mut Spies, host: &mut dyn Host, rng: &mut GameRng) {
    for slot in &mut spies.lasting {
        let Some(l) = slot.as_mut() else { continue };
        if l.turns < 1 {
            *slot = None;
            continue;
        }
        l.turns -= 1;
        let Some(m) = world.rules.missions.get(l.row) else {
            *slot = None;
            continue;
        };
        let struck = strike(m, (l.target, l.dagger, None), world.planets, host, rng);
        if struck.is_none() || l.turns == 0 {
            *slot = None;
        }
    }
    while spies.lasting.last().is_some_and(Option::is_none) {
        spies.lasting.pop();
    }
}

/// The inputs of a spy phase or the budget for one office.
pub struct World<'a> {
    pub rules: &'a SpyRules,
    pub empires: &'a [Empire],
    /// Each empire's planets, by slot, for missions aimed at a planet.
    pub planets: &'a [Vec<(StarId, u8)>],
}

impl World<'_> {
    fn empire(&self, id: EmpireId) -> Option<&Empire> {
        self.empires.iter().find(|e| e.id == id)
    }
}

fn bench_counts(spies: &Spies) -> Vec<i64> {
    let mut v = vec![0; EMPIRES];
    for (i, o) in spies.offices.iter().enumerate().take(EMPIRES) {
        v[i] = o
            .spies
            .iter()
            .flatten()
            .filter(|s| s.status == status::BENCH)
            .count() as i64;
    }
    v
}

/// Places a new spy in the first empty slot (`0x68a050`).
fn place(office: &mut Office, spy: Spy) {
    match office.spies.iter().position(Option::is_none) {
        Some(i) => office.spies[i] = Some(spy),
        None => office.spies.push(Some(spy)),
    }
}

/// `0x6ccc50`: a spy's upkeep this turn, times the empire's Heavy Foot of
/// Government (empire `+0x28`), rounded up.
pub fn upkeep(rules: &SpyRules, office: &Office, spy: &Spy, heavy_foot: Fixed) -> i64 {
    let share = if spy.status == status::BENCH {
        rules.upkeep[0]
    } else {
        let risk = office.risk[spy.slot()].clamp(0, 3) as usize;
        rules.upkeep[1 + risk]
    };
    crate::projects::ceil(Fixed::from_int(spy.cost) * share * heavy_foot)
}

/// `0x6cda80`: what a recruit of `circle` costs, with `SpyCost`.
pub fn recruit_cost(rules: &SpyRules, mods: &Modifiers, circle: usize) -> i64 {
    let (_, cost) = rules.training(circle);
    (Fixed::from_int(cost) * mods.mul(Tag::new("SpyCost"))).trunc()
}

/// How many recruits an office trains at once (`0x6ce6c0`):
/// `MaxSpiesPerBurner` plus `SpyTotal`.
pub fn training_places(rules: &SpyRules, mods: &Modifiers) -> i64 {
    rules.max_training + add(mods, "SpyTotal")
}

/// A recruit of `circle` as it joins the line. Its cost is the bare one:
/// `SpyCost` counts only for what the treasury pays ([`recruit_cost`]).
pub fn new_recruit(rules: &SpyRules, mods: &Modifiers, circle: u8) -> Recruit {
    let circle = if usize::from(circle) < CIRCLES {
        circle
    } else {
        0
    };
    let (time, cost) = rules.training(usize::from(circle));
    let time = time + add(mods, "SpyTime");
    Recruit {
        circle,
        time,
        left: time,
        cost,
        loyalty: rules.loyalty,
        paid: None,
    }
}

/// `0x6cdc40`: queues a recruit if there is room ([`training_places`]). In a
/// game of 1.3 it remembers what was `paid`.
pub fn enqueue(
    rules: &SpyRules,
    mods: &Modifiers,
    office: &mut Office,
    circle: u8,
    paid: Option<i64>,
) -> bool {
    let room = training_places(rules, mods);
    if i64::try_from(office.queue.len()).unwrap_or(i64::MAX) >= room {
        return false;
    }
    office.queue.push(Some(Recruit {
        paid,
        ..new_recruit(rules, mods, circle)
    }));
    true
}

/// `0x6cd290`'s lottery (and `0x6cd180`, `0x6cd450`): the generic
/// weighted list, entries merged by key (`0x4201c0` mode 0), each with
/// its weight as it is (they all clear the "squared" flag). They set the
/// `"0.2"` threshold and then clear it (`0x6cfce1` to `0x6cfcf0` in the
/// mission's draw), so an entry with few balls still takes part.
fn lottery(rng: &mut GameRng, balls: &[(usize, i64)]) -> Option<usize> {
    crate::ground::plain_pick(balls, Fixed::ZERO, rng)
}

/// Adds `w` balls for `key`, merging with an entry already there
/// (`0x4201c0` mode 0); no balls adds nothing.
fn add_balls(list: &mut Vec<(usize, i64)>, key: usize, w: i64) {
    if w == 0 {
        return;
    }
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some(e) => e.1 += w,
        None => list.push((key, w)),
    }
}

/// `0x6cd6d0`: a new spy from a finished recruit.
pub fn new_spy(
    rules: &SpyRules,
    office: &Office,
    owner: EmpireId,
    r: &Recruit,
    rng: &mut GameRng,
) -> Spy {
    let mut s = Spy {
        owner,
        experience: rng.range_i64(0, 11),
        circle: r.circle,
        cost: r.cost,
        ..Spy::new(owner)
    };
    s.cloak = rng.range_i64(1, 11);
    s.dagger = rng.range_i64(1, 11);
    s.luck = rng.range_i64(21, 31) + r.time;
    s.loyalty = r.loyalty;
    // Each talent may move by one: 10, 70 and 20 balls for down, none
    // and up (`0x92e288`).
    for talent in [&mut s.cloak, &mut s.dagger] {
        match lottery(rng, &[(0, 10), (1, 70), (2, 20)]) {
            Some(0) if *talent > 1 => *talent -= 1,
            Some(2) if *talent < 10 => *talent += 1,
            _ => {}
        }
    }
    // Skills: 0, 1 or 2 draws (`0x92e278`), never the same skill twice.
    let draws = lottery(rng, &[(0, 10), (1, 70), (2, 20)]).unwrap_or(0);
    if draws > 0 {
        let mut balls = Vec::new();
        for k in 0..SKILLS {
            add_balls(&mut balls, k, rules.skill_balls[k]);
            if r.circle != 0 {
                add_balls(&mut balls, k, rules.circle_balls[k][usize::from(r.circle)]);
            }
        }
        for _ in 0..draws {
            let Some(k) = lottery(rng, &balls) else {
                break;
            };
            balls.retain(|&(b, _)| b != k);
            s.skills.push(k as u8);
        }
    }
    // A name no other spy of the office has (`0x6d1e90`).
    if rules.names > 0 {
        let first = rng.range_i64(0, rules.names);
        let mut n = first;
        while office.spies.iter().flatten().any(|o| o.name == n) {
            n = (n + 1) % rules.names;
            if n == first {
                break;
            }
        }
        s.name = n;
    }
    s
}

/// Office slot 12 (`0x68c900`), from the empire's update after the
/// orders: pays the spies' upkeep, trains recruits with what is left of
/// the budget, and moves the first recruit in line on by a turn.
/// Returns what it took from the treasury. A new spy goes on `reports`. With
/// `keep` its recruits remember what was paid for them.
pub fn budget(
    rules: &SpyRules,
    mods: &Modifiers,
    office: &mut Office,
    owner: EmpireId,
    (goal, heavy_foot, keep): (bool, Fixed, bool),
    reports: &mut Vec<Report>,
    rng: &mut GameRng,
) -> i64 {
    let upkeep: i64 = office
        .spies
        .iter()
        .flatten()
        .map(|s| upkeep(rules, office, s, heavy_foot))
        .sum();
    let mut spent = upkeep;
    let mut left = office.budget - upkeep;
    while left > 0 {
        // 1 to 8, or 1 to 10 for an empire whose research has a goal
        // (slot 211's tag, `0x68c962`), capped at 6.
        let circle = rng.range_i64(1, if goal { 11 } else { 9 }).min(6) as usize;
        let cost = recruit_cost(rules, mods, circle);
        if cost <= 0 || left < cost {
            break;
        }
        if enqueue(rules, mods, office, circle as u8, keep.then_some(cost)) {
            spent += cost;
        }
        left -= cost;
    }
    train(rules, office, owner, reports, rng);
    spent
}

/// `0x6ce770`, `0x6cdd60`: the first recruit in line trains a turn.
fn train(
    rules: &SpyRules,
    office: &mut Office,
    owner: EmpireId,
    reports: &mut Vec<Report>,
    rng: &mut GameRng,
) {
    office.queue.retain(Option::is_some);
    let Some(Some(r)) = office.queue.first_mut() else {
        return;
    };
    r.left -= 1;
    if r.left == 0 {
        let r = *r;
        office.queue.remove(0);
        let spy = new_spy(rules, office, owner, &r, rng);
        reports.extend(crate::reports::spy(SpyNews::Built, owner, None, spy.name));
        place(office, spy);
    }
}

/// Office slots 64 and 68 (`0x689fa0`, `0x68e4f0`), for each side when
/// two empires lose contact (`0x5b1c20` with 0) or one dies (`0x5c0670`,
/// against every other): each side's spies in the other's prison die
/// (`SpyDeadImprisonedKilled`, and the `E` report to the jailer), then
/// each side's spies working in the other are back on the bench. Their
/// target and orders stay.
pub fn cut_off(spies: &mut Spies, a: EmpireId, b: EmpireId) -> Vec<Report> {
    let mut reports = Vec::new();
    for (owner, other) in [(a, b), (b, a)] {
        let Some(office) = spies.offices.get_mut(owner.0 as usize) else {
            continue;
        };
        for slot in &mut office.spies {
            let Some(s) = slot else { continue };
            if s.target == Some(other) && s.status == status::PRISON {
                let news = SpyNews::DeadImprisonedKilled;
                reports.extend(crate::reports::spy(news, owner, s.target, s.name));
                *slot = None;
            }
        }
    }
    for (owner, other) in [(a, b), (b, a)] {
        let Some(office) = spies.offices.get_mut(owner.0 as usize) else {
            continue;
        };
        for s in office.spies.iter_mut().flatten() {
            if s.target == Some(other) {
                s.status = status::BENCH;
            }
        }
    }
    reports
}

/// Order `0x2b`: a recruit leaves training; the treasury gets back its
/// cost for the turns it had left. Returns the refund. The original gives back
/// the full price, also where `SpyCost` made it cheaper; in 1.3 it is what was
/// paid.
pub fn cancel(office: &mut Office, index: usize) -> Option<i64> {
    let r = office.queue.get_mut(index)?.take()?;
    Some(if r.time > 0 {
        r.paid.unwrap_or(r.cost) * r.left / r.time
    } else {
        0
    })
}

/// What the powers add to the risk of `me` spying on `other` (`0x689810`):
/// a third of the difference in the last snapshot, for when `me` is
/// placed level or better and against when it is behind. The first turn
/// has no snapshot yet and adds nothing.
pub fn power_risk(events: &crate::events::Events, me: EmpireId, other: EmpireId) -> i64 {
    let (a, b) = (me.0 as usize, other.0 as usize);
    let at = |i: usize| Some((*events.power.get(i)?, *events.ranks.get(i)?));
    let (Some(mine), Some(theirs)) = (at(a), at(b)) else {
        return 0;
    };
    let gap = if mine.0 > theirs.0 {
        mine.0 - theirs.0
    } else {
        theirs.0 - mine.0
    };
    let gap = gap.div_int(3).round();
    if mine.1 <= theirs.1 {
        gap
    } else {
        -gap
    }
}

/// How risky an empire is to spy on, 0 to 3 (`0x689810`): what the border
/// policy and the powers add up to, and the office's `edge` over it.
pub fn risk(base: i64, edge: i64) -> i64 {
    let edge = if edge < 0 {
        -Fixed::from_int(-edge).div_int(5).round()
    } else {
        Fixed::from_int(edge).div_int(10).round()
    };
    ((base + edge) / 4).clamp(0, 3)
}

/// Office slot 11 (`0x68c8b0`), at the start of the empire's turn: the
/// office's edge over every other, how risky each is, and each spy's luck.
/// A spy who runs out of it leaves (slot 9), told on `reports`.
pub fn start_turn(
    world: &World<'_>,
    office: &mut Office,
    owner: EmpireId,
    risk_in: &dyn Fn(EmpireId) -> Option<i64>,
    reports: &mut Vec<Report>,
    rng: &mut GameRng,
) {
    let Some(me) = world.empire(owner) else {
        return;
    };
    // `0x689600`: SpOff and the spy office's leader (empire slot 174
    // with 1) less each empire's SpDef and its internal security leader
    // (slot 174 with 0).
    let off = add(&me.mods, "SpOff") + leader_edge(world.rules, 0, me.spy_office.as_ref());
    for (i, adv) in office.advantage.iter_mut().enumerate() {
        *adv = if i == owner.0 as usize {
            0
        } else {
            match world.empire(EmpireId(i as u32)) {
                Some(e) => {
                    off - add(&e.mods, "SpDef")
                        - leader_edge(world.rules, 1, e.internal_security.as_ref())
                }
                None => off,
            }
        };
    }
    // `0x689810`.
    for i in 0..EMPIRES {
        let id = EmpireId(i as u32);
        office.risk[i] = match (i == owner.0 as usize, risk_in(id)) {
            (false, Some(base)) => risk(base, office.advantage[i]),
            _ => 0,
        };
    }
    // `0x6cd0e0`: each spy's luck.
    let luck = add(&me.mods, "SpLuck");
    for slot in &mut office.spies {
        let Some(s) = slot else { continue };
        if s.status == status::INSERTED {
            s.status = status::FIELD;
        }
        if rng.range_i64(1, 101) < 85 {
            s.luck -= 1;
        }
        if s.status == status::PRISON {
            s.luck -= 1;
        }
        if s.luck + luck > 0 {
            if s.status == status::FIELD {
                s.field_turns += 1;
            } else {
                s.field_turns = 0;
            }
        } else {
            let news = SpyNews::DeadNoLuck;
            reports.extend(crate::reports::spy(news, owner, s.target, s.name));
            *slot = None;
        }
    }
}

/// One of the turn's five spy phases (step 6, office slots 51 to 55),
/// for every empire in turn.
pub fn phase(
    world: &World<'_>,
    spies: &mut Spies,
    phase: u8,
    host: &mut dyn Host,
    rng: &mut GameRng,
) {
    for e in world.empires.iter().filter(|e| e.alive) {
        let bench = bench_counts(spies);
        let settings: Vec<i64> = (0..EMPIRES)
            .map(|i| {
                spies
                    .office(EmpireId(i as u32))
                    .map_or(ROWS[1][1], Office::scandal_setting)
            })
            .collect();
        let office = spies.office_mut(e.id);
        let jailed = office.spies.iter().flatten();
        let jailed = jailed.filter(|s| s.status == status::PRISON);
        let jailers = jailed.filter_map(|s| s.target).collect();
        let mut dice = Dice {
            rules: world.rules,
            owner: Owner::new(&e.mods),
            advantage: office.advantage,
            risk: office.risk,
            operations: office.operations,
            settings: &settings,
            empires: world.empires,
            bench: &bench,
            jailers,
            rng,
            caught: Vec::new(),
            planets: world.planets,
            host: &mut *host,
            lasting: Vec::new(),
        };
        run_phase(&mut dice, office, phase);
        // `0x6cfe60`: each goes in the first empty place.
        for l in std::mem::take(&mut dice.lasting) {
            match spies.lasting.iter_mut().find(|x| x.is_none()) {
                Some(x) => *x = Some(l),
                None => spies.lasting.push(Some(l)),
            }
        }
        let caught = std::mem::take(&mut dice.caught);
        for (catcher, owner) in caught {
            if catcher < EMPIRES && owner < EMPIRES {
                spies.office_mut(EmpireId(catcher as u32)).caught[owner] += 1;
            }
        }
    }
}

fn drop_gone(slot: &mut Option<Spy>) {
    if slot.as_ref().is_some_and(|s| s.gone) {
        *slot = None;
    }
}

fn run_phase(dice: &mut Dice<'_>, office: &mut Office, phase: u8) {
    match phase {
        // Slot 51: spies told to retire leave.
        1 => {
            for slot in &mut office.spies {
                if let Some(s) = slot.as_ref().filter(|s| s.order == order::RETIRE) {
                    dice.tell(s, SpyNews::DeadNoLuck);
                    *slot = None;
                }
            }
        }
        // Slot 52: recalls, and spies who panic. A spy in prison, or one
        // who keeps its nerve, ends the phase for the whole office.
        2 => {
            for slot in &mut office.spies {
                let Some(s) = slot.as_mut() else { continue };
                if s.status == status::BENCH {
                    continue;
                }
                if s.order == order::EXTRACT {
                    if dice.extraction(s) {
                        s.status = status::BENCH;
                        s.fingered = 0;
                        dice.tell(s, SpyNews::ExtractSuccess);
                    }
                    s.order = order::NONE;
                    s.order_target = None;
                } else if s.status == status::PRISON {
                    break;
                } else if s.exposed {
                    if !dice.panics(s) {
                        drop_gone(slot);
                        break;
                    }
                    dice.extraction(s);
                }
                drop_gone(slot);
            }
        }
        // Slot 53: the secret police hunt spies in the field.
        3 => {
            for slot in &mut office.spies {
                if let Some(s) = slot.as_mut().filter(|s| s.status == status::FIELD) {
                    dice.secret_police(s);
                }
                drop_gone(slot);
            }
        }
        // Slot 54: insertions.
        4 => {
            for slot in &mut office.spies {
                let Some(s) = slot.as_mut().filter(|s| s.order == order::INSERT) else {
                    continue;
                };
                s.target = s.order_target;
                if dice.insertion(s) {
                    s.status = status::INSERTED;
                    dice.tell(s, SpyNews::InsertSuccess);
                }
                s.order = order::NONE;
                s.order_target = None;
                drop_gone(slot);
            }
        }
        // Slot 55: missions and prison, then luck.
        5 => {
            let busy = |s: &Spy| s.status != status::BENCH && s.status != status::INSERTED;
            for slot in &mut office.spies {
                if let Some(s) = slot.as_mut().filter(|s| busy(s)) {
                    dice.act(s);
                }
                drop_gone(slot);
            }
            for slot in &mut office.spies {
                let Some(s) = slot.as_mut().filter(|s| busy(s)) else {
                    continue;
                };
                if s.again {
                    dice.act(s);
                    s.again = false;
                }
                if s.has(skill::DISGUISES) && dice.fingered(s) > 0 {
                    s.add_fingered(-1);
                }
                let luck = dice.luck(s);
                if s.gone {
                    // Already told how it ended.
                } else if luck < 1 {
                    dice.dies(s, SpyNews::DeadNoLuck);
                } else if luck < 6 {
                    s.exposed = true;
                }
                drop_gone(slot);
            }
        }
        _ => {}
    }
}

impl StableHash for Spy {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.owner);
        h.u32(self.target.map_or(u32::MAX, |t| t.0));
        h.i64(self.experience);
        h.u8(self.circle);
        h.i64(self.dagger);
        h.i64(self.cloak);
        h.i64(self.luck);
        h.i64(self.loyalty);
        h.bytes(&self.skills);
        h.i64(self.name);
        h.i64(self.fingered);
        h.i64(self.cost);
        h.u8(self.status);
        h.i64(self.field_turns);
        h.bool(self.exposed);
        h.bool(self.again);
        h.u8(self.result);
        h.u32(self.result_target.map_or(u32::MAX, |t| t.0));
        h.u8(self.order);
        h.u32(self.order_target.map_or(u32::MAX, |t| t.0));
        match self.mission {
            Some((a, b)) => {
                h.bool(true);
                h.u8(a);
                h.u8(b);
            }
            None => h.bool(false),
        }
    }
}

impl StableHash for Office {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.i64(self.budget);
        h.u32(self.queue.len() as u32);
        for r in &self.queue {
            match r {
                Some(r) => {
                    h.bool(true);
                    h.u8(r.circle);
                    h.i64(r.time);
                    h.i64(r.left);
                    h.i64(r.cost);
                    h.i64(r.loyalty);
                    if let Some(paid) = r.paid {
                        h.u8(0x5f);
                        h.i64(paid);
                    }
                }
                None => h.bool(false),
            }
        }
        h.u32(self.spies.len() as u32);
        for s in &self.spies {
            match s {
                Some(s) => {
                    h.bool(true);
                    h.value(s);
                }
                None => h.bool(false),
            }
        }
        for v in self.advantage.iter().chain(&self.risk).chain(&self.caught) {
            h.i64(*v);
        }
        // Hashed only once a person changes them.
        if self.rows != ROWS || self.focus != 1 || self.operations != 0 {
            h.u8(0x5e);
            for v in self.rows.iter().flatten() {
                h.i64(*v);
            }
            h.i64(self.focus);
            h.i64(self.operations);
        }
    }
}

impl StableHash for Spies {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.offices.len() as u32);
        for o in &self.offices {
            h.value(o);
        }
        // Hashed only once there is one, so games without spy missions
        // keep their hashes.
        if !self.lasting.is_empty() {
            h.u32(self.lasting.len() as u32);
            for l in &self.lasting {
                match l {
                    Some(l) => {
                        h.bool(true);
                        h.i64(l.turns);
                        h.u32(l.row as u32);
                        h.value(&l.owner);
                        h.value(&l.target);
                        h.i64(l.dagger);
                    }
                    None => h.bool(false),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_data::rules::spies::DieRow;

    fn rules() -> SpyRules {
        let mut r = SpyRules {
            time: 2,
            cost: 50,
            max_training: 2,
            loyalty: 90,
            reserve_per_oppression: 5,
            saving_die: 100,
            names: 3,
            ..SpyRules::default()
        };
        r.upkeep = [Fixed::from_ratio(1, 10).unwrap(); 5];
        r.skill_balls = [1; SKILLS];
        r.dice = vec![
            DieRow {
                size: 10,
                outcomes: vec![999],
            };
            12
        ];
        r
    }

    /// Every roll of `row` comes out as `outcome`.
    fn fix(r: &mut SpyRules, row: usize, outcome: usize) {
        let mut o = vec![-1000; outcome];
        o.push(1000);
        r.dice[row].outcomes = o;
    }

    fn empires() -> Vec<Empire> {
        (0..2)
            .map(|i| Empire {
                id: EmpireId(i),
                alive: true,
                government: 6,
                oppression: 0,
                mods: Modifiers::default(),
                ruler: 0,
                press: 0,
                internal_security: None,
                spy_office: None,
                government_offices: None,
            })
            .collect()
    }

    #[test]
    fn the_budget_pays_upkeep_and_trains_recruits() {
        let r = rules();
        let mods = Modifiers::default();
        let mut rng = GameRng::new(1);
        let mut o = Office {
            budget: 120,
            ..Office::default()
        };
        // Two recruits of 50 AU fit; the line is then full.
        let plain = (false, Fixed::ONE, false);
        assert_eq!(
            budget(
                &r,
                &mods,
                &mut o,
                EmpireId(0),
                plain,
                &mut Vec::new(),
                &mut rng
            ),
            100
        );
        assert_eq!(o.queue.len(), 2);
        assert_eq!(o.queue[0].unwrap().left, 1);
        // Nothing more fits; the first recruit finishes.
        assert_eq!(
            budget(
                &r,
                &mods,
                &mut o,
                EmpireId(0),
                plain,
                &mut Vec::new(),
                &mut rng
            ),
            0
        );
        assert_eq!(o.queue.len(), 1);
        let s = o.spies[0].as_ref().unwrap();
        assert_eq!((s.cost, s.loyalty, s.status), (50, 90, status::BENCH));
        assert!((1..=10).contains(&s.cloak) && (1..=10).contains(&s.dagger));
        assert!((23..33).contains(&s.luck), "21 to 30 plus 2 turns");
        assert!(s.skills.len() <= 2);
        // Upkeep: a tenth of 50, rounded up; a 50 AU recruit still fits.
        assert_eq!(upkeep(&r, &o, s, Fixed::ONE), 5);
        assert_eq!(upkeep(&r, &o, s, Fixed::from_int(2)), 10);
        assert_eq!(
            budget(
                &r,
                &mods,
                &mut o,
                EmpireId(0),
                plain,
                &mut Vec::new(),
                &mut rng
            ),
            55
        );
        // A recruit leaves with half its cost back.
        o.queue[1].as_mut().unwrap().left = 1;
        assert_eq!(cancel(&mut o, 1), Some(25));
        assert_eq!(cancel(&mut o, 1), None);
    }

    #[test]
    fn spies_of_an_office_get_different_names() {
        let r = rules();
        let mut o = Office::default();
        let mut rng = GameRng::new(7);
        let recruit = Recruit {
            circle: 2,
            time: 1,
            left: 0,
            cost: 50,
            loyalty: 90,
            paid: None,
        };
        for _ in 0..3 {
            let s = new_spy(&r, &o, EmpireId(0), &recruit, &mut rng);
            place(&mut o, s);
        }
        let mut names: Vec<i64> = o.spies.iter().flatten().map(|s| s.name).collect();
        names.sort_unstable();
        assert_eq!(names, vec![0, 1, 2]);
        for s in o.spies.iter().flatten() {
            let mut k = s.skills.clone();
            k.dedup();
            assert_eq!(k.len(), s.skills.len(), "no skill twice");
        }
    }

    fn spy(target: Option<u32>, status: u8) -> Spy {
        Spy {
            target: target.map(EmpireId),
            status,
            luck: 20,
            loyalty: 90,
            cloak: 5,
            dagger: 5,
            ..Spy::new(EmpireId(0))
        }
    }

    /// The dice of empire 0's office.
    fn dice<'a>(
        rules: &'a SpyRules,
        empires: &'a [Empire],
        log: &'a mut Log,
        rng: &'a mut GameRng,
    ) -> Dice<'a> {
        Dice {
            rules,
            owner: Owner::new(&empires[0].mods),
            advantage: [0; EMPIRES],
            risk: [1; EMPIRES],
            operations: 0,
            settings: &[],
            empires,
            bench: &[],
            jailers: Vec::new(),
            rng,
            caught: Vec::new(),
            planets: &[],
            host: log,
            lasting: Vec::new(),
        }
    }

    fn run(r: &SpyRules, spies: &mut Spies, p: u8) {
        let e = empires();
        let world = World {
            rules: r,
            empires: &e,
            planets: &[],
        };
        phase(&world, spies, p, &mut Log::default(), &mut GameRng::new(3));
    }

    #[test]
    fn losing_contact_kills_prisoners_and_calls_spies_home() {
        let mut spies = Spies::default();
        let (a, b) = (EmpireId(1), EmpireId(2));
        let jailed = Spy {
            name: 7,
            ..spy(Some(2), status::PRISON)
        };
        spies.office_mut(a).spies = vec![
            Some(jailed),
            Some(spy(Some(2), status::FIELD)),
            Some(spy(Some(3), status::FIELD)),
        ];
        spies.office_mut(b).spies = vec![Some(spy(Some(1), status::INSERTED))];
        let reports = cut_off(&mut spies, a, b);
        let o = spies.office(a).unwrap();
        // The prisoner's place stays, empty.
        assert!(o.spies[0].is_none());
        assert_eq!(o.spies[1].as_ref().unwrap().status, status::BENCH);
        assert_eq!(o.spies[1].as_ref().unwrap().target, Some(b));
        // A spy in a third empire is left alone.
        assert_eq!(o.spies[2].as_ref().unwrap().status, status::FIELD);
        let theirs = spies.office(b).unwrap().spies[0].as_ref().unwrap();
        assert_eq!(theirs.status, status::BENCH);
        let kinds: Vec<(u32, &str)> = reports
            .iter()
            .map(|r| (r.empire.0, r.kind.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (1, "SpyDeadImprisonedKilled"),
                (2, "SpyDeadImprisonedKilledE")
            ]
        );
        assert_eq!(reports[0].value1, Some(Value::Spy(7)));
        assert_eq!(reports[1].value1, Some(Value::Empire(a)));
    }

    #[test]
    fn orders_insert_recall_and_retire() {
        let mut r = rules();
        fix(&mut r, row::INSERTION, 5);
        fix(&mut r, row::EXTRACTION, 3);
        let mut spies = Spies::default();
        let o = spies.office_mut(EmpireId(0));
        let mut a = spy(None, status::BENCH);
        a.order = order::INSERT;
        a.order_target = Some(EmpireId(1));
        let mut b = spy(Some(1), status::FIELD);
        b.order = order::EXTRACT;
        b.fingered = 4;
        let mut c = spy(None, status::BENCH);
        c.order = order::RETIRE;
        o.spies = vec![Some(a), Some(b), Some(c)];
        for p in 1..=4 {
            run(&r, &mut spies, p);
        }
        let o = &spies.offices[0];
        let a = o.spies[0].as_ref().unwrap();
        assert_eq!(
            (a.status, a.target, a.order),
            (status::INSERTED, Some(EmpireId(1)), order::NONE)
        );
        let b = o.spies[1].as_ref().unwrap();
        assert_eq!(
            (b.status, b.fingered, b.order),
            (status::BENCH, 0, order::NONE)
        );
        assert!(o.spies[2].is_none(), "retired");
    }

    #[test]
    fn a_failed_insertion_can_end_in_prison() {
        let mut r = rules();
        // Insertion goes wrong, the papers fail the saving roll (the die
        // is 100 against no luck), capture, and the spy is squeezed.
        fix(&mut r, row::INSERTION, 1);
        fix(&mut r, row::PAPERS, 0);
        fix(&mut r, row::CAPTURED, 0);
        fix(&mut r, row::SQUEEZED, 2);
        r.saving_die = 1000;
        let mut spies = Spies::default();
        let mut s = spy(None, status::BENCH);
        s.order = order::INSERT;
        s.order_target = Some(EmpireId(1));
        s.luck = 3;
        spies.office_mut(EmpireId(0)).spies = vec![Some(s)];
        run(&r, &mut spies, 4);
        let s = spies.offices[0].spies[0].as_ref().unwrap();
        assert_eq!(s.status, status::PRISON);
        assert_eq!(s.luck, 0, "-1, then -3 floored at 0");
    }

    /// QA's spy Coyote: "captured and is being questioned" and "slain" in one
    /// turn. The secret police run before the spies act (`0x4d21f0`), and a
    /// spy they jail (`0x68c060`) already spends that turn in prison
    /// (`0x6cd5f0`), so the original tells both too.
    #[test]
    fn a_spy_can_be_caught_and_killed_in_one_turn() {
        let empires = empires();
        let mut r = rules();
        fix(&mut r, row::SECRET_POLICE, 0);
        fix(&mut r, row::SQUEEZED, 2);
        let mut spies = Spies::default();
        let mut s = spy(Some(1), status::FIELD);
        s.luck = 20;
        s.loyalty = 100;
        s.experience = 50;
        spies.office_mut(EmpireId(0)).spies = vec![Some(s)];
        let mut log = Log::default();
        let mut rng = GameRng::new(3);
        for p in 1..=5 {
            // What the prison's roll and the second questioning come to.
            if p == 5 {
                fix(&mut r, row::IMPRISONED, 0);
                fix(&mut r, row::SQUEEZED, 0);
            }
            let world = World {
                rules: &r,
                empires: &empires,
                planets: &[],
            };
            phase(&world, &mut spies, p, &mut log, &mut rng);
        }
        assert!(spies.offices[0].spies[0].is_none());
        let told = |e: u32| -> Vec<&str> {
            let to = log.reports.iter().filter(|r| r.empire == EmpireId(e));
            to.map(|r| r.kind.as_str()).collect()
        };
        assert_eq!(told(0), ["SpyPrisonSqueeze", "SpyDeadKilledSqueeze"]);
        assert_eq!(told(1), ["SpyPrisonSqueezeE", "SpyDeadKilledSqueezeE"]);
    }

    /// The table's -1.5 for an escape counts as -15, so a spy fingered once
    /// stays in a prison it left by the older rule.
    #[test]
    fn a_fingered_spy_hardly_escapes() {
        let mut r = rules();
        let table = |v: i64| {
            let mut t = vec![[0; moo3_data::rules::spies::ROWS]; misc::FINGERED + 1];
            t[misc::FINGERED][row::ESCAPE] = v;
            t
        };
        (r.misc, r.misc_cut) = (table(-15), table(-1));
        r.dice[row::ESCAPE].size = 1;
        r.dice[row::ESCAPE].outcomes = vec![-5, -4, -3, -2, -1, 1000];
        r.saving_die = i64::from(i32::MAX);
        fix(&mut r, row::IMPRISONED, 5);
        fix(&mut r, row::SQUEEZED, 2);
        for (cut, fingered, left) in [
            (false, 0, status::FIELD),
            (false, 1, status::PRISON),
            (true, 1, status::FIELD),
        ] {
            let mut spies = Spies::default();
            let jailed = Spy {
                fingered,
                luck: 9,
                ..spy(Some(1), status::PRISON)
            };
            spies.office_mut(EmpireId(0)).spies = vec![Some(jailed)];
            let empires = empires();
            let world = World {
                rules: &r,
                empires: &empires,
                planets: &[],
            };
            let mut log = Log {
                cut,
                ..Log::default()
            };
            phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(3));
            let now = spies.offices[0].spies[0].as_ref().unwrap().status;
            assert_eq!(now, left, "cut {cut}, fingered {fingered}");
        }
    }

    /// `SpLuck`, `SpCloak` and `SpDagger` as QA's turn 100 save has them,
    /// and a cheaper `SpyCost`.
    fn spy_mods() -> Modifiers {
        let entry = |tag, op, value| crate::modifiers::Entry {
            tag: Tag::new(tag),
            op,
            value,
        };
        use crate::modifiers::Combine::{Add, Mul};
        Modifiers(vec![
            entry("SpLuck", Add, Fixed::from_int(15)),
            entry("SpCloak", Add, Fixed::from_int(2)),
            entry("SpDagger", Add, Fixed::from_int(1)),
            entry("SpyCost", Mul, Fixed::from_ratio(3, 4).unwrap()),
        ])
    }

    #[test]
    fn a_spys_figures_count_its_owners_modifiers() {
        let mods = spy_mods();
        let shown = |cloak, dagger, luck, loyalty| {
            let s = Spy {
                cloak,
                dagger,
                luck,
                loyalty,
                ..Spy::new(EmpireId(1))
            };
            let f = figures(&mods, &s);
            [f.cloak, f.dagger, f.luck, f.loyalty]
        };
        // The four spies of that save, as the original shows them.
        assert_eq!(shown(6, 3, 13, 80), [8, 4, 28, 80]);
        assert_eq!(shown(5, 10, -10, 95), [7, 10, 5, 95]);
        assert_eq!(shown(1, 10, -8, 95), [3, 10, 7, 95]);
        assert_eq!(shown(8, 9, 26, 95), [10, 10, 41, 95]);
    }

    #[test]
    fn a_recruit_keeps_its_bare_cost() {
        let (r, mods) = (rules(), spy_mods());
        let (_, bare) = r.training(3);
        assert_eq!(new_recruit(&r, &mods, 3).cost, bare);
        assert!(recruit_cost(&r, &mods, 3) < bare);
    }

    #[test]
    fn luck_runs_out() {
        let r = rules();
        let e = empires();
        let world = World {
            rules: &r,
            empires: &e,
            planets: &[],
        };
        let mut o = Office::default();
        let mut s = spy(Some(1), status::INSERTED);
        s.luck = 30;
        let mut t = spy(Some(1), status::PRISON);
        t.luck = 1;
        o.spies = vec![Some(s), Some(t)];
        let none = |_| None;
        start_turn(
            &world,
            &mut o,
            EmpireId(0),
            &none,
            &mut Vec::new(),
            &mut GameRng::new(5),
        );
        let s = o.spies[0].as_ref().unwrap();
        assert_eq!((s.status, s.field_turns), (status::FIELD, 1));
        assert!(o.spies[1].is_none(), "out of luck in prison");
        // A spy in the field with little luck left is exposed.
        let mut r2 = rules();
        fix(&mut r2, row::MISSION, 6);
        let mut spies = Spies::default();
        let mut s = spy(Some(1), status::FIELD);
        s.luck = 4;
        spies.office_mut(EmpireId(0)).spies = vec![Some(s)];
        run(&r2, &mut spies, 5);
        let s = spies.offices[0].spies[0].as_ref().unwrap();
        assert!(s.exposed);
        assert_eq!(s.mission, Some((0, 0)));
    }

    fn mission(id: &str, circle: u8, ops: u8, class: &str, turns: u8, text: &str) -> MissionRow {
        MissionRow {
            id: id.to_string(),
            circle,
            ops,
            balls: 40,
            source: format!("{id}S"),
            target: format!("{id}T"),
            class: class.to_string(),
            turns,
            modifiers: text.to_string(),
            ..MissionRow::default()
        }
    }

    /// A galaxy that writes down what the missions do.
    #[derive(Default)]
    struct Log {
        sabotaged: Vec<(EmpireId, usize)>,
        stolen: Vec<(EmpireId, EmpireId)>,
        nothing_to_steal: bool,
        reports: Vec<Report>,
        /// Pairs with a relation record.
        met: Vec<(u32, u32)>,
        flags: Vec<(EmpireId, EmpireId, u32)>,
        waits: Vec<(EmpireId, bool, i64)>,
        /// The leaders struck, and whether a dagger's number counts.
        struck: Vec<(EmpireId, Vec<Entry>)>,
        digits: bool,
        /// Whether the rolls' table is read with its fractions cut.
        cut: bool,
        /// Whether it is a game of 1.3, and what only happens there.
        counts: bool,
        kept: Vec<(On, Vec<Entry>)>,
        /// Who dislikes whom, and how much.
        dislikes: Vec<(u32, u32, i64)>,
        offences: Vec<(EmpireId, EmpireId, Offence)>,
    }

    impl Host for Log {
        fn reach(&self, empire: EmpireId) -> Vec<usize> {
            if empire.0 == 1 {
                vec![7, 9]
            } else {
                Vec::new()
            }
        }
        fn sabotage(&mut self, empire: EmpireId, app: usize) {
            self.sabotaged.push((empire, app));
        }
        fn strike_leader(
            &mut self,
            empire: EmpireId,
            mods: &[Entry],
            _: &mut GameRng,
        ) -> Option<String> {
            self.struck.push((empire, mods.to_vec()));
            (empire.0 == 1).then(|| "Syn".to_string())
        }
        fn dagger_counts(&self) -> bool {
            self.digits
        }
        fn fractions_cut(&self) -> bool {
            self.cut
        }
        fn spies_count(&self) -> bool {
            self.counts
        }
        fn keep_effect(&mut self, on: On, mods: Vec<Entry>) {
            self.kept.push((on, mods));
        }
        fn dislike(&self, a: EmpireId, b: EmpireId) -> Option<i64> {
            let of = |d: &&(u32, u32, i64)| (d.0, d.1) == (a.0, b.0);
            self.dislikes.iter().find(of).map(|d| d.2)
        }
        fn offend(&mut self, target: EmpireId, accused: EmpireId, offence: Offence) {
            self.offences.push((target, accused, offence));
        }
        fn steal(&mut self, victim: EmpireId, thief: EmpireId, _: &mut GameRng) -> Option<usize> {
            self.stolen.push((victim, thief));
            (!self.nothing_to_steal).then_some(4)
        }
        fn tech_id(&self, app: usize) -> Option<String> {
            Some(format!("Tech{app}"))
        }
        fn report(&mut self, report: Report) {
            self.reports.push(report);
        }
        fn met(&self, a: EmpireId, b: EmpireId) -> bool {
            self.met.contains(&(a.0, b.0)) || self.met.contains(&(b.0, a.0))
        }
        fn scandal_flag(&mut self, target: EmpireId, accused: EmpireId, flag: u32) {
            self.flags.push((target, accused, flag));
        }
        fn send_to_wait(&mut self, empire: EmpireId, troops: bool, n: i64, _: &mut GameRng) -> i64 {
            self.waits.push((empire, troops, n));
            n.min(2)
        }
        fn destroy_active(&mut self, empire: EmpireId, n: i64, _: &mut GameRng) -> i64 {
            self.waits.push((empire, true, -n));
            n.min(1)
        }
        fn destroy_building(
            &mut self,
            empire: EmpireId,
            class: i64,
            _: &mut GameRng,
        ) -> Option<(moo3_core::StarId, u8, crate::modifiers::Tag)> {
            self.waits.push((empire, false, 100 + class));
            (class == 6).then(|| {
                (
                    moo3_core::StarId(2),
                    3,
                    crate::modifiers::Tag::new("Barracks"),
                )
            })
        }
    }

    /// A Significant scandal every time: the cover-up roll is 1, against
    /// a cover-up rating of 5, and the level's total comes to 11.
    fn scandalous(attribution: [i64; 3]) -> SpyRules {
        let mut r = rules();
        fix(&mut r, row::MISSION, 6);
        fix(&mut r, row::SCANDAL, 1);
        r.activity = [Fixed::ONE; 4];
        let mut m = mission("Loud", 6, 0, "EvEmpMod", 1, "MdUnrest+=1");
        m.cover_up = 5;
        m.scandal = 10;
        r.missions = vec![m];
        let c = &mut r.scandals;
        c.cover_up[4] = Fixed::ONE;
        c.die = 1;
        for (f, max) in c.fallout.iter_mut().zip([0, 5, 100, 200, 999]) {
            f.max = max;
            f.unrest_die = 4;
        }
        c.attribution[1] = attribution;
        c.diplomatic[2].casus_belli_die = 20;
        c.diplomatic[2].casus_belli_dice = 2;
        r
    }

    fn scandal_world(r: &SpyRules) -> (Vec<Empire>, Vec<Vec<(StarId, u8)>>) {
        let mut e = empires();
        e.push(Empire {
            id: EmpireId(2),
            ..e[1].clone()
        });
        let _ = r;
        (e, vec![Vec::new(); 3])
    }

    #[test]
    fn a_scandal_blames_an_empire_the_target_never_met() {
        let r = scandalous([0, 50, 0]);
        let (e, planets) = scandal_world(&r);
        let world = World {
            rules: &r,
            empires: &e,
            planets: &planets,
        };
        let mut spies = Spies::default();
        let mut a = spy(Some(1), status::FIELD);
        a.circle = 6;
        spies.office_mut(EmpireId(0)).spies = vec![Some(a)];
        let mut log = Log {
            met: vec![(0, 1)],
            ..Log::default()
        };
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(5));
        // Only empire 2 is a stranger to the target, so it is blamed; a
        // Significant scandal flags the target's view of it.
        assert_eq!(log.flags, [(EmpireId(1), EmpireId(2), 0x8000)]);
    }

    #[test]
    fn rightly_accusing_the_owner_blames_nobody() {
        let r = scandalous([50, 0, 0]);
        let (e, planets) = scandal_world(&r);
        let world = World {
            rules: &r,
            empires: &e,
            planets: &planets,
        };
        let mut spies = Spies::default();
        let mut a = spy(Some(1), status::FIELD);
        a.circle = 6;
        spies.office_mut(EmpireId(0)).spies = vec![Some(a)];
        let mut log = Log::default();
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(5));
        assert!(log.flags.is_empty());
        // Both hear of the mission, the target of its people's fear too.
        let told: Vec<_> = log.reports.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(told, ["LoudT", "LoudS", crate::reports::kind::CITIZEN_FEAR]);
    }

    /// A mission of empire 0 in empire 1 that ends in a Significant scandal, in a
    /// game of 1.3 where `log` says who dislikes whom.
    fn scandal_of_1_3(r: &SpyRules, mut log: Log, seed: u64) -> Log {
        let (e, planets) = scandal_world(r);
        let world = World {
            rules: r,
            empires: &e,
            planets: &planets,
        };
        let mut spies = Spies::default();
        let mut a = spy(Some(1), status::FIELD);
        a.circle = 6;
        spies.office_mut(EmpireId(0)).spies = vec![Some(a)];
        log.counts = true;
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(seed));
        log
    }

    /// The unrest kept for empire 1, but for the mission's own point.
    fn stirred(log: &Log) -> Vec<Fixed> {
        let unrest = |(on, mods): &(On, Vec<Entry>)| {
            assert_eq!(*on, On::Empire(EmpireId(1)));
            let [m] = mods.as_slice() else {
                panic!("{mods:?}");
            };
            assert_eq!(m.tag, Tag::new("MdUnrest"));
            assert_eq!(m.op, crate::modifiers::Combine::Add);
            m.value
        };
        log.kept.iter().skip(1).map(unrest).collect()
    }

    /// Plan row 10.28: the owner rightly accused is blamed, and all of the
    /// fallout counts.
    #[test]
    fn in_1_3_the_owner_rightly_accused_is_blamed() {
        let mut r = scandalous([50, 0, 0]);
        let d = &mut r.scandals.diplomatic[2];
        (d.relation_die, d.relation_dice, d.core) = (10, 3, -5);
        r.scandals.fallout[2].unrest_mod = 7;
        let log = scandal_of_1_3(&r, Log::default(), 5);
        let (target, owner) = (EmpireId(1), EmpireId(0));
        assert_eq!(log.flags, [(target, owner, 0x8000)]);
        let [(a, b, o)] = log.offences[..] else {
            panic!("{:?}", log.offences);
        };
        assert_eq!((a, b, o.core), (target, owner, -5));
        assert!((-40..=-2).contains(&o.casus_belli), "two d20: {o:?}");
        assert!((-30..=-3).contains(&o.relation), "three d10: {o:?}");
        // Its people rise by a d4 and 7, and nothing more.
        let [unrest] = stirred(&log)[..] else {
            panic!("{:?}", log.kept);
        };
        assert!((8..=11).contains(&unrest.trunc()), "{unrest:?}");
        let told: Vec<_> = log.reports.iter().map(|r| (r.empire.0, &*r.kind)).collect();
        use crate::reports::kind;
        assert_eq!(
            told[2..],
            [
                (1, kind::CITIZEN_FEAR),
                (1, kind::SCANDAL_ACCUSER),
                (0, kind::SCANDAL_CORRECT)
            ]
        );
        assert_eq!(log.reports[3].value1, Some(Value::Empire(owner)));
        assert_eq!(log.reports[4].value1, Some(Value::Empire(target)));
    }

    /// A known enemy is one the target knows and dislikes, never the spy's owner.
    #[test]
    fn in_1_3_a_scandal_blames_a_known_enemy() {
        let r = scandalous([0, 50, 0]);
        let blamed = |dislikes: &[(u32, u32, i64)]| {
            let dislikes = dislikes.to_vec();
            let log = Log {
                dislikes,
                ..Log::default()
            };
            let log = scandal_of_1_3(&r, log, 5);
            let kinds = log.reports.iter().map(|r| r.kind.clone()).collect();
            let all: Vec<u32> = log.offences.iter().map(|o| o.1 .0).collect();
            (all, kinds)
        };
        let (all, kinds): (_, Vec<_>) = blamed(&[(1, 0, 90), (1, 2, 1)]);
        assert_eq!(all, [2]);
        assert_eq!(kinds.last().unwrap(), crate::reports::kind::SCANDAL_LIE);
        // Not one it likes, has no quarrel with or never met.
        assert!(blamed(&[(1, 0, 90), (1, 2, -5)]).0.is_empty());
        assert!(blamed(&[(1, 0, 90), (1, 2, 0)]).0.is_empty());
        assert!(blamed(&[(1, 0, 90)]).0.is_empty());
    }

    /// With nobody to blame the people blame their government.
    #[test]
    fn in_1_3_a_scandal_nobody_is_blamed_for_costs_the_government() {
        let mut r = scandalous([0, 0, 50]);
        r.scandals.social[2] = -7;
        let of = |r: &SpyRules| {
            let log = scandal_of_1_3(r, Log::default(), 5);
            assert!(log.offences.is_empty() && log.flags.is_empty());
            stirred(&log)
        };
        let all = of(&r);
        assert_eq!(all.len(), 2, "the people's fear, then the social hit");
        let social = Fixed::from_int(7).div_int(SOCIAL_STATE_PER_UNREST);
        assert_eq!(all[1], social);
        // And its share of the legitimacy lost, a die of 10 here.
        r.scandals.legitimacy_die[2] = 10;
        let more = of(&r)[1] - social;
        let share = |points| Fixed::from_int(points).div_int(LEGITIMACY_PER_UNREST);
        assert!(more >= share(1) && more <= share(10));
    }

    /// A game of the original's keeps none of it and draws the same dice.
    #[test]
    fn in_the_original_a_scandal_still_costs_nothing() {
        for lottery in [[50, 0, 0], [0, 50, 0], [0, 0, 50]] {
            let mut r = scandalous(lottery);
            r.scandals.social = [-7; 5];
            let (e, planets) = scandal_world(&r);
            let world = World {
                rules: &r,
                empires: &e,
                planets: &planets,
            };
            let mut spies = Spies::default();
            let mut a = spy(Some(1), status::FIELD);
            a.circle = 6;
            spies.office_mut(EmpireId(0)).spies = vec![Some(a)];
            let mut log = Log {
                met: vec![(0, 1), (1, 2)],
                dislikes: vec![(1, 0, 90), (1, 2, 90)],
                ..Log::default()
            };
            phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(5));
            assert!(log.kept.is_empty() && log.offences.is_empty());
            assert!(log.flags.is_empty());
            assert_eq!(log.reports.len(), 3);
        }
    }

    #[test]
    fn a_covered_up_mission_makes_no_scandal() {
        let mut r = scandalous([0, 50, 0]);
        r.missions[0].cover_up = 0;
        let (e, planets) = scandal_world(&r);
        let world = World {
            rules: &r,
            empires: &e,
            planets: &planets,
        };
        let mut spies = Spies::default();
        let mut a = spy(Some(1), status::FIELD);
        a.circle = 6;
        spies.office_mut(EmpireId(0)).spies = vec![Some(a)];
        let mut log = Log::default();
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(5));
        assert!(log.flags.is_empty());
    }

    #[test]
    fn missions_strike_the_target_and_may_go_on() {
        let mut r = rules();
        fix(&mut r, row::MISSION, 6);
        r.activity = [Fixed::ONE; 4];
        r.missions = vec![
            mission("Sneak", 6, 0, "EvResSab", 2, "1"),
            mission("Grab", 1, 1, "EvPltMod", 1, "ManufEff*=.9"),
            mission("Never", 6, 1, "EvNothing", 1, "1"),
        ];
        // The unknown class draws no balls only by luck, so give it none.
        r.missions[2].balls = 0;
        let e = empires();
        let planets = vec![Vec::new(), vec![(StarId(3), 2)]];
        let world = World {
            rules: &r,
            empires: &e,
            planets: &planets,
        };
        let mut spies = Spies::default();
        let mut a = spy(Some(1), status::FIELD);
        a.circle = 6;
        let mut b = spy(Some(1), status::FIELD);
        b.circle = 1;
        spies.office_mut(EmpireId(0)).spies = vec![Some(a), Some(b)];
        let mut rng = GameRng::new(3);
        let mut log = Log::default();
        phase(&world, &mut spies, 5, &mut log, &mut rng);
        assert_eq!(log.sabotaged.len(), 1);
        assert_eq!(log.sabotaged[0].0, EmpireId(1));
        assert!([7, 9].contains(&log.sabotaged[0].1));
        let kinds: Vec<(u32, &str)> = log
            .reports
            .iter()
            .map(|r| (r.empire.0, r.kind.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [(1, "SneakT"), (0, "SneakS"), (1, "GrabT"), (0, "GrabS")]
        );
        let tech = format!("Tech{}", log.sabotaged[0].1);
        assert_eq!(log.reports[0].value1, Some(Value::Tech(tech)));
        assert_eq!(log.reports[1].value1, Some(Value::Empire(EmpireId(1))));
        assert_eq!(
            log.reports[2].value1,
            Some(Value::Planet {
                star: StarId(3),
                orbit: 2
            })
        );
        // The two-turn sabotage acts once more, then ends.
        assert_eq!(spies.lasting.len(), 1);
        assert_eq!(spies.lasting[0].map(|l| (l.turns, l.row)), Some((1, 0)));
        let mut log = Log::default();
        lasting_turn(&world, &mut spies, &mut log, &mut rng);
        assert_eq!(log.sabotaged.len(), 1);
        assert!(spies.lasting.is_empty());
    }

    #[test]
    fn a_thief_steals_and_both_sides_hear() {
        let mut r = rules();
        fix(&mut r, row::MISSION, 6);
        r.activity = [Fixed::ONE; 4];
        let mut m = mission("SPYMIS26", 6, 0, "EvTechXf", 1, "1");
        m.source = "StealTechS".to_string();
        m.target = "StealTechT".to_string();
        r.missions = vec![m];
        let e = empires();
        let world = World {
            rules: &r,
            empires: &e,
            planets: &[],
        };
        let mut spies = Spies::default();
        let mut a = spy(Some(0), status::FIELD);
        a.owner = EmpireId(1);
        a.circle = 6;
        spies.office_mut(EmpireId(1)).spies = vec![Some(a)];
        let mut log = Log::default();
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(3));
        assert_eq!(log.stolen, [(EmpireId(0), EmpireId(1))]);
        // Each side hears of the technology and the victim, the victim first.
        let tech = Some(Value::Tech("Tech4".to_string()));
        let victim = Some(Value::Empire(EmpireId(0)));
        for (r, (to, kind)) in log
            .reports
            .iter()
            .zip([(0, "StealTechT"), (1, "StealTechS")])
        {
            assert_eq!((r.empire, r.kind.as_str()), (EmpireId(to), kind));
            assert_eq!((&r.value1, &r.value2), (&tech, &victim));
        }
        assert_eq!(log.reports.len(), 2);
        // With nothing to take, nobody hears of it.
        let mut log = Log {
            nothing_to_steal: true,
            ..Log::default()
        };
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(3));
        assert_eq!(log.stolen.len(), 1);
        assert!(log.reports.is_empty(), "{:?}", log.reports);
    }

    #[test]
    fn a_check_with_a_sum_below_zero_passes() {
        assert!(under(1, 2, false) && under(100, -1, false));
        assert!(!under(2, 2, false) && !under(1, 0, false));
    }

    /// In 1.3 a spy with nothing going for it fails both of its checks.
    #[test]
    fn in_1_3_a_check_with_a_sum_below_zero_fails() {
        let r = rules();
        let passed = |counts: bool| {
            let mut log = Log {
                counts,
                ..Log::default()
            };
            let e = empires();
            let mut rng = GameRng::new(6);
            let mut dice = dice(&r, &e, &mut log, &mut rng);
            let mut s = spy(Some(1), status::FIELD);
            (s.luck, s.loyalty, s.cloak, s.dagger) = (-60, 0, 0, 0);
            let checks = (0..50).filter(|_| dice.check(&s)).count();
            (checks, (0..50).filter(|_| dice.saving(&s)).count())
        };
        assert_eq!(passed(false), (50, 50));
        assert_eq!(passed(true), (0, 0));
    }

    /// A point of fingered takes 1.5 from an escape in 1.3, and an operation point
    /// gives a half, rounded once.
    #[test]
    fn in_1_3_the_dice_read_the_fractions() {
        let mut r = rules();
        let half = Fixed::ONE.div_int(2);
        r.misc = vec![[0; 12]; 11];
        r.misc_exact = vec![[Fixed::ZERO; 12]; 11];
        r.misc[misc::FINGERED][row::ESCAPE] = -15;
        r.misc_exact[misc::FINGERED][row::ESCAPE] = half * Fixed::from_int(-3);
        r.misc[misc::OPERATIONS][row::EVASION] = 5;
        r.misc_exact[misc::OPERATIONS][row::EVASION] = half;
        let e = empires();
        let added = |counts: bool, fingered: i64, operations: i64, row: usize| {
            let mut log = Log {
                counts,
                ..Log::default()
            };
            let mut rng = GameRng::new(6);
            let mut dice = dice(&r, &e, &mut log, &mut rng);
            dice.operations = operations;
            let mut s = spy(Some(1), status::PRISON);
            s.fingered = fingered;
            dice.modifier(&s, row)
        };
        let escape = [1, 2, 3, 4].map(|n| added(true, n, 0, row::ESCAPE));
        assert_eq!(escape, [-2, -3, -5, -6]);
        assert_eq!(added(false, 2, 0, row::ESCAPE), -30);
        let evasion = [1, 2, 3, 4].map(|n| added(true, 0, n, row::EVASION));
        assert_eq!(evasion, [1, 1, 2, 2]);
        assert_eq!(added(false, 0, 2, row::EVASION), 10);
    }

    /// A recruit taken out of training gives back its share of what was paid.
    #[test]
    fn in_1_3_the_refund_is_of_what_was_paid() {
        let (r, mods) = (rules(), spy_mods());
        let paid = recruit_cost(&r, &mods, 3);
        let refund = |keep: bool| {
            let mut o = Office {
                budget: 1000,
                ..Office::default()
            };
            assert!(enqueue(&r, &mods, &mut o, 3, keep.then_some(paid)));
            let all = cancel(&mut o, 0);
            // One of the office's own, a turn on.
            o.queue.clear();
            let how = (false, Fixed::ONE, keep);
            let (mut told, mut rng) = (Vec::new(), GameRng::new(1));
            budget(&r, &mods, &mut o, EmpireId(0), how, &mut told, &mut rng);
            let first = o.queue[0].unwrap();
            let part = cancel(&mut o, 0).unwrap();
            (all, part * first.time, first.left)
        };
        let (_, bare) = r.training(3);
        assert!(paid < bare);
        let (all, part, left) = refund(false);
        assert_eq!(all, Some(bare));
        assert!(part > paid * left);
        let (all, part, left) = refund(true);
        assert_eq!(all, Some(paid));
        assert!(part <= paid * left);
        // One from before, when nothing was written down, gives the full price.
        let mut o = Office {
            queue: vec![Some(new_recruit(&r, &mods, 3))],
            ..Office::default()
        };
        assert_eq!(cancel(&mut o, 0), Some(bare));
    }

    /// What was paid is in the hash only when it is known, and in what is stored.
    #[test]
    fn what_was_paid_is_kept_only_when_known() {
        let (r, mods) = (rules(), spy_mods());
        let mut o = Office {
            queue: vec![Some(new_recruit(&r, &mods, 3))],
            ..Office::default()
        };
        let hash = |o: &Office| {
            let mut h = StateHasher::new();
            h.value(o);
            h.finish()
        };
        let named = |o: &Office| {
            let stored = rmp_serde::to_vec_named(o).unwrap();
            (stored.windows(4).any(|w| w == b"paid"), stored)
        };
        assert!(!named(&o).0);
        let bare = hash(&o);
        o.queue[0].as_mut().unwrap().paid = Some(4);
        assert_ne!(hash(&o), bare);
        let (has, stored) = named(&o);
        assert!(has);
        assert_eq!(rmp_serde::from_slice::<Office>(&stored).unwrap(), o);
    }

    #[test]
    fn a_mission_with_few_balls_is_still_drawn() {
        let mut r = rules();
        r.activity = [Fixed::ONE; 4];
        r.missions = vec![
            mission("Often", 6, 0, "EvResSab", 1, "1"),
            mission("Rare", 6, 0, "EvResSab", 1, "1"),
        ];
        // A tenth of the average weight.
        r.missions[0].balls = 95;
        r.missions[1].balls = 5;
        let mut rng = GameRng::new(4);
        let rare = (0..2000)
            .filter(|_| draw(&r, 6, 0, 0, &mut rng) == Some(1))
            .count();
        assert!((60..140).contains(&rare), "{rare}");
    }

    #[test]
    fn closed_targets_draw_no_mission() {
        let mut r = rules();
        fix(&mut r, row::MISSION, 6);
        // Nil for both kinds of operation.
        r.activity = [Fixed::ZERO; 4];
        r.missions = vec![mission("Sneak", 6, 0, "EvResSab", 2, "1")];
        let mut spies = Spies::default();
        let mut a = spy(Some(1), status::FIELD);
        a.circle = 6;
        spies.office_mut(EmpireId(0)).spies = vec![Some(a)];
        let e = empires();
        let world = World {
            rules: &r,
            empires: &e,
            planets: &[],
        };
        let mut log = Log::default();
        phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(3));
        assert!(log.reports.is_empty() && log.sabotaged.is_empty());
        assert!(spies.lasting.is_empty());
        assert_eq!(
            spies.offices[0].spies[0].as_ref().unwrap().mission,
            Some((0, 0))
        );
    }

    #[test]
    fn a_mission_against_a_whole_empire_tells_it() {
        let mut m = mission("Fear", 6, 0, "EvEmpMod", 1, "MdUnrest+=5");
        let mut log = Log::default();
        let mut rng = GameRng::new(2);
        assert!(strike(&m, (EmpireId(1), 4, None), &[], &mut log, &mut rng).is_some());
        assert_eq!(log.reports.len(), 1);
        assert_eq!(
            (log.reports[0].empire, log.reports[0].kind.as_str()),
            (EmpireId(1), "FearT")
        );
        // A row with no report for the target tells nothing.
        m.target.clear();
        assert!(strike(&m, (EmpireId(1), 4, None), &[], &mut log, &mut rng).is_some());
        assert_eq!(log.reports.len(), 1);
    }

    /// Plan row 10.12: in 1.3 a mission's modifiers are kept for the economy, each
    /// turn it acts.
    #[test]
    fn in_1_3_what_a_mission_changes_is_kept() {
        let planets = [Vec::new(), vec![(StarId(3), 2)]];
        for counts in [false, true] {
            let mut log = Log {
                counts,
                ..Log::default()
            };
            let mut rng = GameRng::new(2);
            let m = mission("Fear", 6, 0, "EvEmpMod", 1, "MdUnrest+=5");
            strike(&m, (EmpireId(1), 4, None), &planets, &mut log, &mut rng).unwrap();
            let m = mission("Burn", 6, 0, "EvPltMod", 3, "ManufEff*=.95");
            strike(&m, (EmpireId(1), 4, None), &planets, &mut log, &mut rng).unwrap();
            let on: Vec<On> = log.kept.iter().map(|k| k.0).collect();
            if !counts {
                assert!(on.is_empty());
                continue;
            }
            assert_eq!(on, [On::Empire(EmpireId(1)), On::Planet(StarId(3), 2)]);
            assert_eq!(
                stirred(&Log {
                    kept: vec![log.kept[0].clone(), log.kept[0].clone()],
                    ..Log::default()
                }),
                [Fixed::from_int(5)]
            );
            assert_eq!(log.kept[1].1[0].tag, Tag::new("ManufEff"));
        }
    }

    /// The dagger's number reaches the three military missions in 1.3.
    #[test]
    fn in_1_3_the_dagger_counts() {
        for class in ["EvShRDly", "EvGrRDly", "EvShADes"] {
            let mut m = mission("Cut", 1, 0, class, 1, "3");
            m.dagger = 2;
            let sent = |counts: bool| {
                let mut log = Log {
                    counts,
                    ..Log::default()
                };
                let at = (EmpireId(1), 4, None);
                strike(&m, at, &[], &mut log, &mut GameRng::new(1)).unwrap();
                (log.waits[0].2.abs(), log.reports.len())
            };
            assert_eq!(sent(false), (0, 0));
            let (n, told) = sent(true);
            assert!([3, 6, 9, 12].contains(&n), "{n}");
            assert_eq!(told, 1);
        }
    }

    #[test]
    fn delaying_missions_report_how_many_went() {
        let mut m = mission("Cut", 1, 0, "EvShRDly", 1, "3");
        m.target = "CutT".into();
        let mut log = Log::default();
        let mut rng = GameRng::new(1);
        assert!(strike(&m, (EmpireId(1), 4, None), &[], &mut log, &mut rng).is_some());
        m.class = "EvGrRDly".into();
        assert!(strike(&m, (EmpireId(2), 4, None), &[], &mut log, &mut rng).is_some());
        m.class = "EvShADes".into();
        assert!(strike(&m, (EmpireId(3), 4, None), &[], &mut log, &mut rng).is_some());
        assert_eq!(
            log.waits,
            [
                (EmpireId(1), false, 3),
                (EmpireId(2), true, 3),
                (EmpireId(3), true, -3)
            ]
        );
        // The mock sends at most two and destroys one; the report has the
        // number.
        assert_eq!(log.reports.len(), 3);
        assert_eq!(log.reports[2].value1, Some(Value::Number(1)));
        assert_eq!(log.reports[0].kind, "CutT");
        assert_eq!(log.reports[0].value1, Some(Value::Number(2)));
        // Nothing sent, nothing reported.
        m.modifiers = "0".into();
        assert!(strike(&m, (EmpireId(1), 4, None), &[], &mut log, &mut rng).is_some());
        assert_eq!(log.reports.len(), 3);
        // A building: the text is the area kind; none found, no report.
        let mut m = mission("Raze", 1, 0, "EvBldDes", 1, "6");
        m.target = "RazeT".into();
        assert!(strike(&m, (EmpireId(4), 4, None), &[], &mut log, &mut rng).is_some());
        assert_eq!(log.waits.last(), Some(&(EmpireId(4), false, 106)));
        let r = log.reports.last().unwrap();
        assert_eq!(r.kind, "RazeT");
        assert_eq!(r.value2, Some(Value::Tech("Barracks".into())));
        m.modifiers = "5".into();
        assert!(strike(&m, (EmpireId(4), 4, None), &[], &mut log, &mut rng).is_some());
        assert_eq!(log.reports.len(), 4);
    }

    #[test]
    fn a_persons_office_settings_and_item_prices() {
        let mut o = Office::default();
        assert_eq!(o.scandal_setting(), 1);
        o.rows[1] = [0, 4];
        assert_eq!(o.scandal_setting(), 4);
        assert_eq!(o.item_cost(0, &[], Fixed::ONE), Some(15));
        // Two task forces of 2 and 0 ships: 3 + 2 + 3 + 1.
        assert_eq!(o.item_cost(1, &[2, 0], Fixed::ONE), Some(9));
        let half = Fixed::ONE.div_int(2);
        assert_eq!(o.item_cost(1, &[2, 0], half), Some(4));
        o.spies = vec![None, None, None];
        assert_eq!(o.item_cost(2, &[], half), Some(5));
        assert_eq!(o.item_cost(3, &[], half), None);
        // The defaults leave the hash as it was.
        let hash = |o: &Office| {
            let mut h = StateHasher::new();
            h.value(o);
            h.finish()
        };
        let base = hash(&Office::default());
        let mut changed = Office {
            operations: 0,
            ..Office::default()
        };
        assert_eq!(hash(&changed), base);
        changed.operations = 2;
        assert_ne!(hash(&changed), base);
    }

    #[test]
    fn an_assassin_strikes_a_leader_of_the_target() {
        let m = mission("Kill", 2, 0, "EvLdrMod", 1, "P;LeadLuck+=-125");
        let mut log = Log::default();
        for target in [1, 2] {
            let at = (EmpireId(target), 5, None);
            strike(&m, at, &[], &mut log, &mut GameRng::new(1)).unwrap();
        }
        assert_eq!(log.struck.len(), 2);
        assert_eq!(log.struck[0].1[0].tag, Tag::new("LeadLuck"));
        // Empire 2 has no leader, so it hears of nothing.
        assert_eq!(log.reports.len(), 1);
        let told = &log.reports[0];
        assert_eq!((told.empire, told.kind.as_str()), (EmpireId(1), "KillT"));
        assert_eq!(told.value1, Some(Value::Leader("Syn".into())));
    }

    #[test]
    fn the_dagger_scales_what_the_effect_reads() {
        let mut m = mission("Cut", 1, 0, "EvShRDly", 1, "3");
        let mut rng = GameRng::new(1);
        assert_eq!(with_dagger(&m, 4, true, &mut rng), "3");
        assert_eq!(with_dagger(&m, 4, false, &mut rng), "3");
        m.dagger = 1;
        assert_eq!(with_dagger(&m, 4, true, &mut rng), "12");
        assert_eq!(with_dagger(&m, 4, false, &mut rng), "\u{c}");
        m.dagger = 2;
        for _ in 0..20 {
            let v: i64 = with_dagger(&m, 4, true, &mut rng).parse().unwrap();
            assert!([3, 6, 9, 12].contains(&v));
            // The original's text holds the number as a character: no number.
            let text = with_dagger(&m, 4, false, &mut rng);
            assert_eq!(crate::events::strict(&text), None);
        }
    }

    fn leader(ability: u8) -> Option<PlainLeader> {
        Some(PlainLeader { ability, luck: 50 })
    }

    #[test]
    fn spy_job_leaders_join_the_edge() {
        let mut r = rules();
        let mut offence = vec![0; 25];
        offence[0] = 3;
        offence[9] = 1;
        offence[1] = 50;
        let mut defence = vec![0; 25];
        defence[0] = 2;
        defence[9] = 4;
        r.leader_mods = [offence, defence];
        let mut e = empires();
        e[0].mods.push(
            Tag::new("SpOff"),
            crate::modifiers::Combine::Add,
            Fixed::from_int(25),
        );
        // The owner's internal security and the other's spy office do
        // not count; a plain leader reads type 0 and nature 0.
        e[0].internal_security = leader(9);
        e[0].spy_office = leader(1);
        e[1].internal_security = leader(1);
        e[1].spy_office = leader(9);
        let world = World {
            rules: &r,
            empires: &e,
            planets: &[],
        };
        let mut o = Office::default();
        start_turn(
            &world,
            &mut o,
            EmpireId(0),
            &|_| None,
            &mut Vec::new(),
            &mut GameRng::new(5),
        );
        assert_eq!(
            (o.advantage[0], o.advantage[1], o.advantage[2]),
            (0, 29 - 6, 29)
        );
        assert_eq!(r.leader_mod(0, 9, 8), 0);
    }

    #[test]
    fn the_cover_up_reads_the_job_leaders() {
        let mut r = rules();
        let c = &mut r.scandals;
        c.cover_up = [1, 2, 3, 10, 2].map(Fixed::from_int);
        c.press[1] = 4;
        let mut e = empires();
        // Setting 1 and press: (1 + 0) x 2.
        assert_eq!(cover_up_total(&r, Some(&e[0]), &e[1], 1), 2);
        // Internal security 5 whole, government offices 7 over row 0
        // (1, not row 1's 2), ruler 7 over 3: (5 + 7 + 2 + 1 + 4) x 2.
        e[1].internal_security = leader(5);
        e[0].government_offices = leader(7);
        e[0].ruler = 7;
        e[0].press = 1;
        assert_eq!(cover_up_total(&r, Some(&e[0]), &e[1], 1), 38);
        // The owner's own internal security and the target's offices do
        // not count.
        e[0].internal_security = leader(9);
        e[1].government_offices = leader(9);
        assert_eq!(cover_up_total(&r, Some(&e[0]), &e[1], 1), 38);
    }

    /// In 1.3 each row of the formula counts for what it is named.
    #[test]
    fn in_1_3_the_cover_up_reads_each_row() {
        let mut r = rules();
        let c = &mut r.scandals;
        c.cover_up = [3, 2, 3, 10, 2].map(Fixed::from_int);
        c.press[1] = 4;
        let mut e = empires();
        assert_eq!(cover_up_by_name(&r, None, &e[1], (1, false)), 2);
        // Security 5 x 3, offices 7 / 2, ruler 7 / 3, 1 and press 4.
        e[1].internal_security = leader(5);
        e[0].government_offices = leader(7);
        e[0].ruler = 7;
        e[0].press = 1;
        let total = |agent| cover_up_by_name(&r, Some(&e[0]), &e[1], (1, agent));
        assert_eq!(total(false), (15 + 3 + 2 + 1 + 4) * 2);
        assert_eq!(total(true), total(false) + 20);
        // The dice go by it: the roll is of one to the total.
        let highest = |counts: bool, jailers: Vec<EmpireId>| {
            let mut log = Log {
                counts,
                ..Log::default()
            };
            let mut rng = GameRng::new(6);
            let mut dice = dice(&r, &e, &mut log, &mut rng);
            dice.jailers = jailers;
            let s = spy(Some(1), status::FIELD);
            (0..2000).filter_map(|_| dice.exposed(&s, 1000)).max()
        };
        assert_eq!(highest(false, vec![EmpireId(1)]), Some((5 + 2 + 2 + 5) * 2));
        assert_eq!(highest(true, Vec::new()), Some(50));
        assert_eq!(highest(true, vec![EmpireId(0)]), Some(50));
        assert_eq!(highest(true, vec![EmpireId(1)]), Some(70));
    }

    /// A spy of the office in the target's prison is the target's source.
    #[test]
    fn in_1_3_a_prisoner_helps_the_cover_up() {
        let mut r = scandalous([50, 0, 0]);
        r.scandals.cover_up = [1, 2, 3, 10_000, 1].map(Fixed::from_int);
        let (e, planets) = scandal_world(&r);
        let world = World {
            rules: &r,
            empires: &e,
            planets: &planets,
        };
        for (jailer, scandals) in [(1, 0), (2, 1)] {
            let mut spies = Spies::default();
            let mut a = spy(Some(1), status::FIELD);
            a.circle = 6;
            let held = spy(Some(jailer), status::PRISON);
            spies.office_mut(EmpireId(0)).spies = vec![Some(a), Some(held)];
            let mut log = Log {
                counts: true,
                ..Log::default()
            };
            phase(&world, &mut spies, 5, &mut log, &mut GameRng::new(5));
            assert_eq!(log.offences.len(), scandals, "held by {jailer}");
        }
    }

    #[test]
    fn the_powers_make_the_weaker_riskier() {
        let mut events = crate::events::Events::default();
        events.power[1] = Fixed::from_int(100);
        events.power[2] = Fixed::from_int(70);
        events.ranks = crate::events::rank(&events.power);
        let risk = |a, b| power_risk(&events, EmpireId(a), EmpireId(b));
        assert_eq!((risk(1, 2), risk(2, 1)), (10, -10));
        // Level powers share a place and add nothing.
        assert_eq!(risk(3, 4), 0);
    }

    #[test]
    fn the_edge_and_the_risk() {
        let r = rules();
        let mut e = empires();
        e[0].mods.push(
            Tag::new("SpOff"),
            crate::modifiers::Combine::Add,
            Fixed::from_int(25),
        );
        e[1].mods.push(
            Tag::new("SpDef"),
            crate::modifiers::Combine::Add,
            Fixed::from_int(5),
        );
        let world = World {
            rules: &r,
            empires: &e,
            planets: &[],
        };
        let mut o = Office::default();
        let met = |id: EmpireId| (id.0 == 1).then_some(0);
        start_turn(
            &world,
            &mut o,
            EmpireId(0),
            &met,
            &mut Vec::new(),
            &mut GameRng::new(5),
        );
        assert_eq!(
            (o.advantage[0], o.advantage[1], o.advantage[2]),
            (0, 20, 25)
        );
        // 20 / 10 = 2, / 4 rounds to 0; a bigger edge would count.
        assert_eq!(o.risk[1], 0);
        let met = |_| Some(4);
        start_turn(
            &world,
            &mut o,
            EmpireId(0),
            &met,
            &mut Vec::new(),
            &mut GameRng::new(5),
        );
        assert_eq!((o.risk[0], o.risk[1], o.risk[2]), (0, 1, 1));
    }
}
