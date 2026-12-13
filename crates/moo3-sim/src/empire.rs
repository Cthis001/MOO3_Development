//! Empires: the 32 player slots of a game, human or AI.

use moo3_core::{EmpireId, StableHash, StarId, StateHasher};

use crate::government::TaxRates;
use crate::start::StartPreference;

/// Most empires a game can hold, as in the original (32 slots).
pub const MAX_EMPIRES: usize = 32;

/// The New Orions: the original's empire 0, which no player controls. A
/// game with players has them; the players follow from id 1.
pub const NEW_ORIONS: EmpireId = EmpireId(0);

/// Most players a game can hold: every slot but the New Orions'.
pub const MAX_PLAYERS: usize = MAX_EMPIRES - 1;

/// The New Orions' race "choice": they are not in the race-selection list,
/// so they are found by species and race (`Elder Civilizations`, species
/// 19, race 0, in `racemodifiers.txt`).
pub const ELDER_RACE: u8 = 0xff;

/// The Elder Civilizations' species (`0x4c62d0` makes empire 0 with `0x13`).
pub const ELDER_SPECIES: i64 = 19;

/// Longest empire name accepted, in characters.
pub const MAX_NAME_CHARS: usize = 40;

/// Who decides an empire's orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Controller {
    /// A person, locally or over the network.
    Human,
    /// The built-in AI, computed inside the simulation on every machine.
    Ai,
}

impl Controller {
    pub fn code(self) -> u8 {
        match self {
            Self::Human => 0,
            Self::Ai => 1,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Human),
            1 => Some(Self::Ai),
            _ => None,
        }
    }
}

/// How an empire is set up at the start of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmpireSetup {
    pub name: String,
    pub controller: Controller,
    pub start: StartPreference,
    /// Position in the race-selection list (`ui_species` in
    /// `racemodifiers.txt`).
    pub race: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Empire {
    pub id: EmpireId,
    pub name: String,
    pub controller: Controller,
    /// False once the empire is eliminated or has resigned.
    pub alive: bool,
    /// The starting star, if the galaxy had room for one; the capital's
    /// star once the capital has moved.
    pub home: Option<StarId>,
    /// The capital's orbit at `home` (empire `+0x84`): the homeworld, until
    /// the capital check moves it (see [`crate::capital`]).
    pub capital: Option<u8>,
    /// Position in the race-selection list.
    pub race: u8,
    /// Government, by index into [`crate::government::NAMES`].
    pub government: u8,
    pub taxes: TaxRates,
    /// How hard the empire oppresses its people (empire `+0x200`); starts
    /// at what its species expects under its government.
    pub oppression: i64,
    /// Slave oppression (empire `+0x204`), which feeds research overruns.
    pub slave_oppression: i64,
    /// The war footing (empire `+0x14c`, set by order 22 with setting 0):
    /// 0 peace and prosperity, 1 peace through strength, 2 limited war,
    /// 3 total war, 4 holy war. It starts at 0.
    pub war_footing: u8,
    /// How its planets spend (empire `+0x150`, order 22 with setting 1):
    /// [`SPENDING`], [`BALANCED`] (every empire starts here, `0x671c10`)
    /// or [`SAVINGS`].
    pub spending_policy: u8,
    /// Turns since its government changed (`+0x94`), counted at the
    /// start of each of its turns; 5 at the start of the game, so no
    /// `GovChange` unrest.
    pub government_turns: u32,
    /// Whether that change moved to another series (`+0x98`).
    pub other_series: bool,
    /// Money in hand, in AU.
    pub treasury: i64,
    /// What trade agreements paid this turn (`+0x334`), into the treasury
    /// at the start of the next.
    pub trade_income: i64,
    /// The turn's figures the finance ledger shows (not hashed: nothing in
    /// the game reads them back).
    pub ledger: Ledger,
    /// Research points this turn (empire `+0x110`): what its planets
    /// bought.
    pub research: i64,
    /// Progress in the fields of study.
    pub tech: crate::research::Research,
    /// Ship designs, by the index ships use.
    pub designs: Vec<crate::fleet::Design>,
    /// The four entourage places (empire `+0x23c`).
    pub entourage: [Option<crate::leaders::Entourage>; crate::leaders::PLACES],
    /// What the entourage does (kept with the empire so every read of
    /// its modifiers sees it).
    pub leader_effects: Vec<crate::modifiers::Entry>,
    /// What the Orion Senate's laws do to it (refreshed with the
    /// leaders'; not hashed, the senate is).
    pub law_effects: Vec<crate::modifiers::Entry>,
    /// What its government, oppression and the difficulty do to it each
    /// turn ([`crate::government::empire_modifiers`]; not hashed, they
    /// follow from what is).
    pub government_effects: Vec<crate::modifiers::Entry>,
    /// What random events do to it this turn (not hashed, the events
    /// are).
    pub event_effects: Vec<crate::modifiers::Entry>,
    /// The ruler (empire job of kind `0x2c`, empire `+0x20`).
    pub ruler: Option<crate::leaders::Ruler>,
    /// The plain leader in the empire's job of kind `0x2b` (`+0x238`).
    pub deputy: Option<crate::leaders::PlainLeader>,
    /// Ground units not in any force (`+0x2b4`): a unit's index here
    /// names it in orders, so emptied slots stay.
    pub troop_pool: Vec<Option<crate::ground::Trooper>>,
    /// Forced labourers working for the economy as a whole (`+0x27c`,
    /// kind 5). See [`crate::labour`].
    pub labourers: Vec<crate::labour::Labourer>,
}

/// The spending policies (the finance screen's General Budgetary Policy).
pub const SPENDING: u8 = 0;
pub const BALANCED: u8 = 1;
pub const SAVINGS: u8 = 2;

/// What the finance screen's ledger reads from the empire (`0x420b50`,
/// `0x420c40`) that the port keeps nowhere else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// The treasury at the start of the empire's turn (`+0x148`, copied
    /// from `+0x9c` by slot 44).
    pub start_treasury: i64,
    /// Taxes the planets paid this turn (`+0x30`).
    pub taxes: i64,
    /// The Orion Senate's dues paid to it (`+0x338`), cleared by the
    /// update after the orders (slot 78).
    pub senate_trade: i64,
    /// Interest on a treasury in debt at the start of the turn (`+0x328`,
    /// slot 302): shown, never paid.
    pub debt_interest: i64,
}

impl Empire {
    /// The modifiers the empire's technologies, leaders, the senate's
    /// laws and random events add to its race's.
    pub fn effects(&self) -> Vec<crate::modifiers::Entry> {
        let mut v = self.tech.effects.0.clone();
        v.extend_from_slice(&self.leader_effects);
        v.extend_from_slice(&self.law_effects);
        v.extend_from_slice(&self.government_effects);
        v.extend_from_slice(&self.event_effects);
        v
    }
}

impl StableHash for Empire {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        h.str(&self.name);
        h.u8(self.controller.code());
        h.bool(self.alive);
        h.u8(self.race);
        h.u8(self.government);
        h.value(&self.taxes);
        h.i64(self.oppression);
        h.u8(self.war_footing);
        h.u8(self.spending_policy);
        h.u32(self.government_turns);
        match self.capital {
            Some(o) => {
                h.bool(true);
                h.u8(o);
            }
            None => h.bool(false),
        }
        h.bool(self.other_series);
        h.i64(self.slave_oppression);
        h.i64(self.treasury);
        h.i64(self.trade_income);
        h.i64(self.research);
        h.value(&self.tech);
        h.value(&self.designs);
        for place in &self.entourage {
            match place {
                Some(e) => {
                    h.bool(true);
                    h.value(e);
                }
                None => h.bool(false),
            }
        }
        match &self.ruler {
            Some(r) => {
                h.bool(true);
                h.value(r);
            }
            None => h.bool(false),
        }
        match &self.deputy {
            Some(d) => {
                h.bool(true);
                h.value(d);
            }
            None => h.bool(false),
        }
        match self.home {
            Some(s) => {
                h.bool(true);
                h.value(&s);
            }
            None => h.bool(false),
        }
        h.u64(self.troop_pool.len() as u64);
        for unit in &self.troop_pool {
            match unit {
                Some(u) => {
                    h.bool(true);
                    h.value(u);
                }
                None => h.bool(false),
            }
        }
        crate::labour::hash(h, &self.labourers);
    }
}
