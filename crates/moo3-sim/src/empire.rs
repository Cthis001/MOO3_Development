//! Empires: the 32 player slots of a game, human or AI.

use moo3_core::{EmpireId, Fixed, StableHash, StarId, StateHasher};

use crate::government::TaxRates;
use crate::start::StartPreference;
use crate::targets::{List, Target};

/// Most empires a game can hold, as in the original (32 slots).
pub const MAX_EMPIRES: usize = 32;

/// The New Orions: the original's empire 0, which no player controls. A
/// game with players has them; the players follow from id 1.
pub const NEW_ORIONS: EmpireId = EmpireId(0);

/// The New Orions' turns since a punishment when the game starts (the
/// constructor `0x6714a0` sets `+0x294` to 11 for slot 0).
pub const START_SMACKDOWNS: i64 = 11;
/// Most times an empire's punishments are counted (slot 109).
pub const MAX_SMACKDOWNS: i64 = 4;

/// Most players a game can hold: every slot but the New Orions'.
pub const MAX_PLAYERS: usize = MAX_EMPIRES - 1;

/// Player flags: `pflag01_cr` to `pflag38_cr` among the install's
/// pictures (the original keeps the count at `[0x9d8d94] + 0xdc`).
pub const FLAGS: u8 = 38;
/// Player colours: the rows of `PlayerColors.txt` (`0x6b3760` loads them).
pub const COLOURS: u8 = 32;

/// How a player shows: a flag (1 to [`FLAGS`]) and a colour (0 to
/// [`COLOURS`] - 1), picked on the race screen. `None` leaves it to the
/// game, as for computer players.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Banner {
    pub flag: Option<u8>,
    pub colour: Option<u8>,
}

/// A flag for a player who did not pick one (`0x6b3980`): a draw from 1
/// to [`FLAGS`], drawn again while another player has it (the original
/// checks only with more than 32 flags, which it has).
pub fn draw_flag(taken: &[u8], rng: &mut moo3_core::GameRng) -> u8 {
    loop {
        let f = rng.range_i64(1, i64::from(FLAGS) + 1) as u8;
        if !taken.contains(&f) || taken.len() >= usize::from(FLAGS) {
            return f;
        }
    }
}

/// A colour for a player who did not pick one (`0x6b39e0`): from a draw
/// in 0 to [`COLOURS`] - 1, the next colour on (wrapping round) that no
/// other player has; the last colour when all are taken.
pub fn draw_colour(taken: &[u8], rng: &mut moo3_core::GameRng) -> u8 {
    let n = i64::from(COLOURS);
    let start = rng.range_i64(0, n);
    let mut c = start;
    loop {
        c = (c + 1) % n;
        if c == start || !taken.contains(&(c as u8)) {
            break;
        }
    }
    if taken.contains(&(c as u8)) {
        COLOURS - 1
    } else {
        c as u8
    }
}

/// The New Orions' race "choice": they are not in the race-selection list,
/// so they are found by species and race (`Elder Civilizations`, species
/// 19, race 0, in `racemodifiers.txt`).
pub const ELDER_RACE: u8 = 0xff;

/// The Elder Civilizations' species (`0x4c62d0` makes empire 0 with `0x13`).
pub const ELDER_SPECIES: i64 = 19;

/// How many species the race-selection list has: a race choice below
/// this is the first race of species group `choice` (`UISpecies` in
/// `racemodifiers.txt`), and each further [`SPECIES_GROUPS`] picks the
/// group's next race (8 is the Evon, 16 the Psilon). See [`race_choice`].
pub const SPECIES_GROUPS: u8 = 8;

/// The race choice for the `nth` race (from 0) of species group `group`,
/// in the order `racemodifiers.txt` lists them.
pub const fn race_choice(group: u8, nth: u8) -> u8 {
    group + nth * SPECIES_GROUPS
}

/// Longest empire name accepted, in characters.
pub const MAX_NAME_CHARS: usize = 40;

/// Press freedom at the start (`0x685140`).
pub const START_PRESS: u8 = 1;
/// The most restricted press, Banned.
pub const MAX_PRESS: u8 = 5;

/// Who decides an empire's orders.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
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
    /// Empty for a computer empire the game names after its race's people
    /// ([`crate::names::NameRules::empire`]).
    pub name: String,
    pub controller: Controller,
    pub start: StartPreference,
    /// The race, as a race choice ([`race_choice`]).
    pub race: u8,
    /// The flag and colour picked, if any.
    pub banner: Banner,
    /// The race's picks, if the player changed them with CUSTOMIZE: one
    /// per pick table, the option taken or the special attributes as bits
    /// ([`crate::homeworld::RaceRules::customised`]). Picks the race may
    /// not have are ignored.
    pub picks: Option<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Empire {
    pub id: EmpireId,
    pub name: String,
    pub controller: Controller,
    /// The computer plays this empire for the game's own player, who started
    /// the game with auto-run: it goes without what computer players get for the
    /// difficulty ([`crate::government::empire_modifiers`]). Gone once anyone is
    /// given the empire. The empire of a player who left a network game does not
    /// have it: to the host that one is a computer player's.
    pub auto_run: bool,
    /// False once the empire is eliminated or has resigned.
    pub alive: bool,
    /// The starting star, if the galaxy had room for one; the capital's
    /// star once the capital has moved.
    pub home: Option<StarId>,
    /// The capital's orbit at `home` (empire `+0x84`): the homeworld, until
    /// the capital check moves it (see [`crate::capital`]).
    pub capital: Option<u8>,
    /// Why its last capital left it (`+0x88`, [`crate::breakaway::reason`]):
    /// what it dies of when its last planet goes. Not hashed: it only
    /// tells a death's reason, which is.
    pub capital_lost: u8,
    /// The race, as a race choice ([`race_choice`]).
    pub race: u8,
    /// Whose people its own are (empire `+0x81`): itself, or for an empire
    /// that broke away the one its people started in, dead or alive. After
    /// a change call [`crate::GameState::name_peoples`].
    pub kin: EmpireId,
    /// Its slot in the original's list of empires: that of the save a game
    /// was loaded from, else its own number. Battles' dice go by it
    /// ([`crate::battle_missions::Dice`]).
    pub slot: u8,
    /// Its flag (player `+0x1c`, 1 to [`FLAGS`]) and colour (player
    /// `+0x1a`, an index into the player colours): only shown, so not
    /// hashed.
    pub flag: u8,
    pub colour: u8,
    /// Government, by index into [`crate::government::NAMES`].
    pub government: u8,
    pub taxes: TaxRates,
    /// How hard the empire oppresses its people (empire `+0x200`); starts
    /// at what its species expects under its government.
    pub oppression: i64,
    /// Slave oppression (empire `+0x204`), which feeds research overruns.
    pub slave_oppression: i64,
    /// Forced labour is forbidden (empire `+0x1fc`, order 22 with setting
    /// 3): the empire takes no labourers and holds none. Every empire
    /// starts with it allowed, for no species or government of the shipped
    /// table forbids it.
    pub no_labourers: bool,
    /// The war footing (empire `+0x14c`, set by order 22 with setting 0):
    /// 0 peace and prosperity, 1 peace through strength, 2 limited war,
    /// 3 total war, 4 holy war. It starts at 0.
    pub war_footing: u8,
    /// How its planets spend (empire `+0x150`, order 22 with setting 1):
    /// [`SPENDING`], [`BALANCED`] (every empire starts here, `0x671c10`)
    /// or [`SAVINGS`].
    pub spending_policy: u8,
    /// The regional zoning policy (empire `+0x208`): [`ZONING_SPECIALIZED`],
    /// [`ZONING_NATURAL`] (every empire starts here) or [`ZONING_BALANCED`].
    /// The planets' governors read it ([`crate::governor`]).
    pub zoning: u8,
    /// Press freedom (empire `+0x20c`, order 22 with setting 2): Free (0)
    /// to Banned (5), which scandals read. The constructor leaves it at 0;
    /// the starting government sets [`START_PRESS`].
    pub press: u8,
    /// The empire a computer player has chosen to fight (the player
    /// record's `+0x18`, order 92), `None` for no one (`0xff`).
    pub fight: Option<EmpireId>,
    /// The Colonization policy (order 80, the empire screen's On and
    /// Off): a person's advisers send their colony ships for them. The
    /// original keeps one byte for the local player, outside the turn
    /// hash (the game's `+0x48`); the port's advisers run in the turn, so
    /// each empire has its own. Off at the start. Computer empires do
    /// not read it.
    pub auto_colonize: bool,
    /// Its military may send colony ships though the original's turn 9 has
    /// not come (`+0x2f8`, [`crate::ai::may_settle`]). Never unset.
    pub may_settle: bool,
    /// The military AI's garrison lists (`+0x2b0`, `+0x2bc`, `+0x2c8`):
    /// the unrest list with the margin, the unrest list, the threats. They
    /// only ever grow ([`crate::military_ai::garrison`]). Not in saved
    /// games of the original, which starts them afresh on loading.
    pub posts: [Vec<crate::military_ai::Post>; 3],
    /// Planets its AI has sent a system colony ship to (its
    /// `tColonyRequest`s with state 2, set by order 34). It sends no other
    /// ship there until the planet has had an owner, even when the ship
    /// was lost or the colony died out (plan 9.72). A task force's own
    /// planet is not kept here: its request is taken only while it goes.
    pub settling: Vec<(StarId, u8)>,
    /// The planets the empire wants a colony on, and those it wants an
    /// outpost on, in the order they were put there (the military's
    /// `+0x1dc` and `+0x1e8`; see [`crate::targets`]).
    pub colony_targets: Vec<Target>,
    pub outpost_targets: Vec<Target>,
    /// The New Orions' military only: the empire they mean to punish (the
    /// military's `+0x27c`, set by `0x638610`), `None` for none (0).
    pub smackdown: Option<EmpireId>,
    /// Empire `+0x294` (slots 108 to 110): for the New Orions the turns
    /// since their last punishment (11 at the start, one more every turn);
    /// for others how often they were punished, at most 4.
    pub smackdowns: i64,
    /// What the last turn's space battles asked of its research ministry
    /// (`tAIEmpire` `+0x40`, handed to research by `0x620180`), read and
    /// cleared on the ministry's next turn.
    pub research_requests: Vec<crate::research_requests::ResearchRequest>,
    /// What its research ministry settled on this turn (order 19; empire
    /// `+0x350`, `+0x358`; slot 211). The spies' recruiting reads the tag.
    pub research_goal: crate::research_requests::Goal,
    /// The budget tab's four spending sliders (empire `+0xe0 + 4n`, order
    /// 60), in thousandths of what the empire can spend: [`GRANTS`],
    /// [`MILITARY_GRANTS`], [`ADDITIONAL_RESEARCH`] and [`UNREST`]. They
    /// start at [`START_SHARES`].
    pub budget_shares: [u16; BUDGET_ITEMS],
    /// What each costs a turn (budget items 0 to 3, `+0xb8 + 4n`), fixed
    /// when its share is set ([`budget_amount`]).
    pub budget_items: [i64; BUDGET_ITEMS],
    /// Budget item 9, military maintenance (`+0xb8 + 36`): what the
    /// finance adviser last set from what the empire's units cost a turn
    /// ([`crate::fleet::maintenance`]), paid with the other items.
    pub maintenance: i64,
    /// Budget items 4 and 6 as last paid: interest on its debt and what
    /// trade lost it ([`Ledger::debt_interest`], `trade_income`).
    pub owed: i64,
    /// Money lost on the way to its planets, over the whole game
    /// (`+0x10c`, [`crate::budget::grants`]). The finance adviser
    /// counts it as spending.
    pub transfers_lost: i64,
    /// Tribute received and paid this turn (`+0x33c`, `+0x340`, slots 299
    /// and 300): cleared as each turn starts (slot 9, `0x672960`), then each
    /// tribute it receives or pays adds its amount (slots 305 and 306, from
    /// the tribute's turn, `0x5c93c0`). What is received counts as income in
    /// the forecasts and never reaches the treasury; what is paid is budget
    /// item 7 (see `original-bugs.md`).
    /// A game of 1.3 leaves these and the item below alone
    /// ([`crate::GameState::tributes`]).
    pub tribute_received: i64,
    pub tribute_paid: i64,
    /// Budget item 7, tribute (`+0xb8 + 28`), as the finance adviser last
    /// set it (order 59): what it pays this turn. The update after the orders
    /// pays it with the others.
    pub tribute_item: i64,
    /// The systems it has or had planets in, in the order it came to have
    /// them (its sectors' lists). One it lost stays in the list, and the
    /// Heavy Foot of Government counts it
    /// ([`crate::upkeep::heavy_foot`]); [`crate::GameState::system_order`]
    /// leaves those out and adds any newer ones.
    pub systems: Vec<moo3_core::StarId>,
    /// Stars where it had planets beside another empire's (`+0x35c`, see
    /// [`crate::trade_stars::note_shared`]), in star order.
    pub shared_stars: Vec<moo3_core::StarId>,
    /// Stars one lane from its planets where another empire had planets at
    /// its last turn (`+0x39c`, see [`crate::trade_stars::note_near`]), in
    /// star order.
    pub near_stars: Vec<moo3_core::StarId>,
    /// Its border and threatened stars, and the other empires' systems met
    /// inside its border (`+0x37c`, `+0x36c`, `+0x38c`; see
    /// [`crate::frontier`]), in star order.
    pub border_stars: Vec<moo3_core::StarId>,
    pub threatened_stars: Vec<moo3_core::StarId>,
    pub met_stars: Vec<moo3_core::StarId>,
    /// The Heavy Foot of Government (`+0x28`): what the empire's size
    /// multiplies its building prices, upkeep and spies' pay by
    /// ([`crate::upkeep::heavy_foot`]), 1 for a small one. Worked out at
    /// the start of each turn.
    pub heavy_foot: Fixed,
    /// What its planets' governors asked for (`+0x8c8`): the planet and
    /// the amount, in the order asked. The grants to planets go by it
    /// ([`crate::budget::grants`]), which takes those served off.
    pub asks: Vec<(moo3_core::StarId, u8, i64)>,
    /// Turns since its government changed (`+0x94`), counted at the
    /// start of each of its turns; 5 at the start of the game, so no
    /// `GovChange` unrest.
    pub government_turns: u32,
    /// Whether that change moved to another series (`+0x98`).
    pub other_series: bool,
    /// Set when its AI finds the treasury has run dry (order 96, empire
    /// `+0x8c`); cleared whenever the count of turns until it runs dry
    /// ([`turns_until_broke`]) comes out above 0. Still set with the count
    /// at 0 at the end of a turn, the empire goes bankrupt.
    pub bankrupt: bool,
    /// The timed game's moves to the surplus and debt interest rates
    /// (`+0x318`, `+0x320`), set by order 94 when the player ends a turn
    /// ([`crate::spending::rate_adjustments`]) and added to the rates each
    /// turn for a person's empire (slot 291, `0x67b340`).
    pub rate_adjust: [moo3_core::Fixed; 2],
    /// Development plans by planet classification (empire `+0x214`,
    /// order 45). See [`crate::classes`].
    pub plans: crate::classes::Plans,
    /// Money in hand, in AU.
    pub treasury: i64,
    /// What trade agreements paid this turn (`+0x334`), into the treasury
    /// at the start of the next.
    pub trade_income: i64,
    /// What its own forced labourers ([`Empire::labourers`]) made this
    /// turn, "Economic FLU production" (`+0x654`, slot 332): paid into the
    /// treasury in its turn and counted in its income afterwards.
    pub labour_income: i64,
    /// The systems it holds, by star, each with the orbits of its planets
    /// there, in the order it gained them (its sector's systems and each
    /// system's planets, `tSystemImp`): the homeworld first. Planets
    /// share food and minerals in this order ([`crate::sharing::hold`]).
    pub holdings: Vec<(u32, Vec<u8>)>,
    /// The turn's figures the finance ledger shows. Of those the game reads
    /// back, the debt's interest is hashed here, and the gross product and
    /// trade by [`crate::GameState::state_hash`].
    pub ledger: Ledger,
    /// Research points this turn (empire `+0x110`): what its planets
    /// bought, and after the diplomacy step what the senate's trade and
    /// research agreements added. The next turn's step after the orders
    /// (`0x55cf00`) spends them.
    pub research: i64,
    /// What the diplomacy step added to [`Empire::research`] this turn
    /// (`+0x13c`, slot 307), which the estimate of the next turn's points
    /// counts again.
    pub research_brought: i64,
    /// Progress in the fields of study.
    pub tech: crate::research::Research,
    /// Ship designs, by the index ships use.
    pub designs: Vec<crate::fleet::Design>,
    /// The four entourage places (empire `+0x23c`).
    pub entourage: [Option<crate::leaders::Entourage>; crate::leaders::PLACES],
    /// What the entourage does (kept with the empire so every read of
    /// its modifiers sees it).
    pub leader_effects: Vec<crate::modifiers::Entry>,
    /// What its government, oppression and the difficulty do to it each
    /// turn ([`crate::government::empire_modifiers`]; not hashed, they
    /// follow from what is).
    pub government_effects: Vec<crate::modifiers::Entry>,
    /// What random events do to it this turn (not hashed, the events
    /// are), and in version 1.3 the senate's laws too
    /// ([`crate::senate::Senate::law_effects`]).
    pub event_effects: Vec<crate::modifiers::Entry>,
    /// Its own modifier list (`+0x50`), emptied when aging starts (slot
    /// 49, `0x6781f0`): what finding planet specials gave it
    /// (`DiscoverEffect`, special slot 24, `0x6c4530`) and what the ruins
    /// it found give each turn ([`crate::specials::ruin_effects`]).
    pub own_effects: Vec<crate::modifiers::Entry>,
    /// The ruler (empire job of kind `0x2c`, empire `+0x20`).
    pub ruler: Option<crate::leaders::Ruler>,
    /// The plain leader in the empire's job of kind `0x2b` (`+0x238`).
    pub deputy: Option<crate::leaders::PlainLeader>,
    /// A person's orders for planets' taxes and spending shares its AI
    /// keeps for a while, which hold the viceroy back ([`crate::government::KeptOrder`]).
    pub kept_orders: Vec<crate::government::KeptOrder>,
    /// The plain leaders in the empire's other jobs: its home
    /// ministries, intelligence office, military and territorial
    /// administration.
    pub jobs: crate::leaders::Jobs,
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

/// The regional zoning policies (the empire screen's Regional Zoning):
/// planets do more of what they do most, what they need, or a little of
/// everything.
pub const ZONING_SPECIALIZED: u8 = 0;
pub const ZONING_NATURAL: u8 = 1;
pub const ZONING_BALANCED: u8 = 2;

/// The budget's big items that have sliders (the original keeps ten:
/// 4 to 9 are other costs, intelligence is 8).
pub const BUDGET_ITEMS: usize = 4;
/// Grants to planets: every empire pays it at the end of its update
/// (`0x65d830`, pass 121).
pub const GRANTS: usize = 0;
/// Military grants: paid each turn, and spent on the planets' military
/// queues after their own money ([`crate::military_grants`], `0x633990`).
pub const MILITARY_GRANTS: usize = 1;
/// Additional research: paid each turn, and buys research points.
pub const ADDITIONAL_RESEARCH: usize = 2;
/// Unrest: buys the planets' unrest down ([`crate::budget::unrest`]).
pub const UNREST: usize = 3;
/// The shares a new empire starts with (`0x6714a0`); what they cost is
/// worked out then, when there is nothing to spend, so 0.
pub const START_SHARES: [u16; BUDGET_ITEMS] = [100, 50, 50, 0];

/// What a share (thousandths) of `available` comes to (`0x677bd0`):
/// truncated, 0 when either is not above 0.
pub fn budget_amount(share: u16, available: i64) -> i64 {
    if share == 0 || available < 1 {
        return 0;
    }
    i64::from(share) * available / 1000
}

/// What the empire can put into the four items (slot 349, `0x677d10`):
/// its taxes, at most twice its gross product plus the treasury, plus
/// the treasury, less budget items 4 to 9 (the port has 4, 6, 8 and 9:
/// debt interest, trade losses, intelligence and maintenance).
pub fn budget_available(taxes: i64, gross_product: i64, treasury: i64, other_items: i64) -> i64 {
    taxes.min(2 * gross_product + treasury) + treasury - other_items
}

/// How soon a treasury runs dry (empire slot 281, `0x677e40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dry {
    /// Income covers expenses (-1 in the original).
    Never,
    /// In this many turns, rounded up (0 with nothing left to spend).
    In(i64),
    /// The treasury is already below the gross product's worth of debt:
    /// 0, and the only answer that leaves the bankrupt flag set.
    Already,
}

impl Dry {
    /// The original's figure: `None` for -1.
    pub fn turns(self) -> Option<i64> {
        match self {
            Dry::Never => None,
            Dry::In(n) => Some(n),
            Dry::Already => Some(0),
        }
    }
}

/// The turns until a treasury runs dry (`0x677e40`): with `expenses`
/// above `income`, what the empire can draw on (twice its gross product
/// plus the treasury, slot 274) over the deficit, rounded up.
pub fn turns_until_broke(expenses: i64, income: i64, gross: i64, treasury: i64) -> Dry {
    if expenses <= income {
        return Dry::Never;
    }
    let reserve = 2 * gross + treasury;
    if treasury < -reserve {
        return Dry::Already;
    }
    let deficit = expenses - income;
    Dry::In((reserve + deficit - 1) / deficit)
}

/// What the finance screen's ledger reads from the empire (`0x420b50`,
/// `0x420c40`) that the port keeps nowhere else.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    /// slot 302). The next turn pays it as budget item 4.
    pub debt_interest: i64,
    /// The gifts its planets will send next (`+0x330`, empire slot 26 at
    /// the end of slot 77; order 101 moves a planet's in or out). See
    /// [`crate::gifts`].
    pub planet_gifts: i64,
    /// The gross product and the trade of the planets it had when they
    /// worked (`+0x34`, `+0x38`; slots 22 and 23, called by slot 77 alone).
    /// They stand until its next turn, whatever planets it wins or loses
    /// meanwhile, and slot 37 reads them.
    pub gross_product: i64,
    pub trade: i64,
}

impl Empire {
    /// Its colony targets or its outpost targets.
    pub(crate) fn targets_mut(&mut self, list: List) -> &mut Vec<Target> {
        match list {
            List::Colony => &mut self.colony_targets,
            List::Outpost => &mut self.outpost_targets,
        }
    }

    /// A new empire as the original's constructor leaves it (`0x6714a0`):
    /// a balanced spending policy, the starting budget shares, five turns
    /// since its government changed, and nothing else.
    pub fn new(
        id: EmpireId,
        name: String,
        controller: Controller,
        race: u8,
        home: Option<StarId>,
    ) -> Self {
        Self {
            id,
            name,
            controller,
            auto_run: false,
            alive: true,
            home,
            race,
            kin: id,
            slot: id.0 as u8,
            flag: 1,
            colour: 0,
            government: 0,
            taxes: TaxRates::default(),
            oppression: 0,
            slave_oppression: 0,
            no_labourers: false,
            war_footing: 0,
            spending_policy: BALANCED,
            zoning: ZONING_NATURAL,
            press: 0,
            fight: None,
            auto_colonize: false,
            may_settle: false,
            smackdown: None,
            smackdowns: 0,
            posts: Default::default(),
            settling: Vec::new(),
            colony_targets: Vec::new(),
            outpost_targets: Vec::new(),
            research_requests: Vec::new(),
            research_goal: Default::default(),
            budget_shares: START_SHARES,
            budget_items: [0; BUDGET_ITEMS],
            maintenance: 0,
            owed: 0,
            transfers_lost: 0,
            tribute_received: 0,
            tribute_paid: 0,
            tribute_item: 0,
            systems: Vec::new(),
            shared_stars: Vec::new(),
            near_stars: Vec::new(),
            border_stars: Vec::new(),
            threatened_stars: Vec::new(),
            met_stars: Vec::new(),
            heavy_foot: Fixed::ONE,
            asks: Vec::new(),
            government_turns: crate::government::CHANGE_TURNS,
            capital: None,
            capital_lost: 0,
            other_series: false,
            bankrupt: false,
            rate_adjust: [moo3_core::Fixed::ZERO; 2],
            plans: crate::classes::Plans::default(),
            treasury: 0,
            trade_income: 0,
            labour_income: 0,
            holdings: Vec::new(),
            ledger: Default::default(),
            research: 0,
            research_brought: 0,
            tech: Default::default(),
            designs: Vec::new(),
            entourage: Default::default(),
            leader_effects: Vec::new(),
            government_effects: Vec::new(),
            event_effects: Vec::new(),
            own_effects: Vec::new(),
            labourers: Vec::new(),
            ruler: None,
            deputy: None,
            kept_orders: Vec::new(),
            jobs: crate::leaders::Jobs::default(),
            troop_pool: Vec::new(),
        }
    }

    /// What its leaders and its random events do to it, by the name the
    /// original shows as a cause of unrest.
    pub(crate) fn unrest_sources(&self) -> [(&'static str, &[crate::modifiers::Entry]); 2] {
        [
            ("LEADER", &self.leader_effects),
            ("EvEmpMod", &self.event_effects),
        ]
    }

    /// The modifiers the empire's technologies, leaders, government and
    /// random events add to its race's. The senate's laws add none (original
    /// bug 125) but in a game of version 1.3, whose are among the events'.
    ///
    /// The Heavy Foot of Government ([`Empire::heavy_foot`]) comes with
    /// them, as a multiplier on `mBuildAU` and `mMaintAU`: the original
    /// multiplies a planet's building prices (`0x664a70`) and upkeep
    /// (`0x6a9780`) by it right after those two.
    pub fn effects(&self) -> Vec<crate::modifiers::Entry> {
        let mut v = self.tech.effects.0.clone();
        v.extend_from_slice(&self.leader_effects);
        v.extend_from_slice(&self.government_effects);
        v.extend_from_slice(&self.event_effects);
        v.extend_from_slice(&self.own_effects);
        if self.heavy_foot != Fixed::ONE {
            v.extend(["mBuildAU", "mMaintAU"].map(|tag| crate::modifiers::Entry {
                tag: crate::modifiers::Tag::new(tag),
                op: crate::modifiers::Combine::Mul,
                value: self.heavy_foot,
            }));
        }
        v
    }
}

impl StableHash for Empire {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        h.str(&self.name);
        h.u8(self.controller.code());
        // Only an auto-run is hashed, so other games hash as before.
        if self.auto_run {
            h.u8(0x72);
        }
        h.bool(self.alive);
        h.u8(self.race);
        // Only another's people are hashed, so other games hash as before.
        if self.kin != self.id {
            h.u8(0x4b);
            h.value(&self.kin);
        }
        h.u8(self.government);
        h.value(&self.taxes);
        h.i64(self.oppression);
        h.i64(self.maintenance);
        h.i64(self.owed);
        h.i64(self.transfers_lost);
        // Only tribute is hashed, so games without it hash as before.
        let tribute = [self.tribute_received, self.tribute_paid, self.tribute_item];
        if tribute != [0; 3] {
            h.u8(0x54);
            for v in tribute {
                h.i64(v);
            }
        }
        h.u32(self.asks.len() as u32);
        for (star, orbit, amount) in &self.asks {
            h.u32(star.0);
            h.u8(*orbit);
            h.i64(*amount);
        }
        h.value(&self.heavy_foot);
        h.u32(self.systems.len() as u32);
        for s in &self.systems {
            h.u32(s.0);
        }
        // Only stars noted are hashed, so games without them hash as before.
        for (code, set) in [
            (0x4e, &self.shared_stars),
            (0x6e, &self.near_stars),
            (0x37, &self.border_stars),
            (0x36, &self.threatened_stars),
            (0x38, &self.met_stars),
        ] {
            if !set.is_empty() {
                h.u8(code);
                h.u32(set.len() as u32);
                for s in set {
                    h.u32(s.0);
                }
            }
        }
        // The next turn pays it.
        h.i64(self.ledger.debt_interest);
        h.u8(self.war_footing);
        h.u8(self.spending_policy);
        // Only a press that is not free is hashed, so games hash as before.
        if self.press != 0 {
            h.u8(0x50);
            h.u8(self.press);
        }
        // Only forbidden labour is hashed, so games hash as before.
        if self.no_labourers {
            h.u8(0x4c);
        }
        // Only a zoning that is not natural is hashed, so games hash as before.
        if self.zoning != ZONING_NATURAL {
            h.u8(0x5a);
            h.u8(self.zoning);
        }
        // Only a chosen enemy is hashed, so games hash as before.
        if let Some(f) = self.fight {
            h.u8(0x46);
            h.value(&f);
        }
        // Only the policy turned on is hashed, so games hash as before.
        if self.auto_colonize {
            h.u8(0x43);
        }
        // Only a mark that is set is hashed, so games by older rules hash as
        // before.
        if self.may_settle {
            h.u8(0x4d);
        }
        if let Some(t) = self.smackdown {
            h.u8(0x53);
            h.value(&t);
        }
        // Only entries are hashed, so games without garrisons hash as before.
        for (i, list) in self.posts.iter().enumerate() {
            if !list.is_empty() {
                h.u8(0x60 + i as u8);
                h.u32(list.len() as u32);
                list.iter().for_each(|p| h.value(p));
            }
        }
        if !self.settling.is_empty() {
            h.u8(0x63);
            h.u32(self.settling.len() as u32);
            for (star, orbit) in &self.settling {
                h.value(star);
                h.u8(*orbit);
            }
        }
        for (code, list) in [(0x54, &self.colony_targets), (0x55, &self.outpost_targets)] {
            if !list.is_empty() {
                h.u8(code);
                h.value(list);
            }
        }
        if self.smackdowns != 0 {
            h.u8(0x73);
            h.i64(self.smackdowns);
        }
        // Only requests are hashed, so games without battles hash as before.
        for r in &self.research_requests {
            h.u8(0x52);
            h.bytes(&r.tag.0);
            h.i64(r.weight);
        }
        if self.research_goal != Default::default() {
            h.u8(0x47);
            h.bytes(&self.research_goal.tag.map_or([0u8; 8], |t| t.0));
            h.i64(i64::from(self.research_goal.weight));
        }
        for s in self.budget_shares {
            h.u32(u32::from(s));
        }
        for a in self.budget_items {
            h.i64(a);
        }
        h.u32(self.government_turns);
        match self.capital {
            Some(o) => {
                h.bool(true);
                h.u8(o);
            }
            None => h.bool(false),
        }
        h.bool(self.other_series);
        h.bool(self.bankrupt);
        // Only moved rates are hashed, so untimed games hash as before.
        if self.rate_adjust != [moo3_core::Fixed::ZERO; 2] {
            h.u8(1);
            h.value(&self.rate_adjust[0]);
            h.value(&self.rate_adjust[1]);
        }
        // Only an empire with plans hashes them.
        if !self.plans.0.is_empty() {
            h.u8(2);
            h.value(&self.plans);
        }
        h.i64(self.slave_oppression);
        h.i64(self.treasury);
        h.i64(self.trade_income);
        h.i64(self.labour_income);
        h.u64(self.holdings.len() as u64);
        for (star, orbits) in &self.holdings {
            h.u32(*star);
            h.u64(orbits.len() as u64);
            h.bytes(orbits);
        }
        h.i64(self.research);
        h.i64(self.research_brought);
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
        // Hashed only once filled, so games with no leader rules keep
        // their hashes.
        if !self.jobs.is_empty() {
            h.value(&self.jobs);
        }
        // Likewise only when a person's orders are kept.
        if !self.kept_orders.is_empty() {
            h.u32(self.kept_orders.len() as u32);
            for k in &self.kept_orders {
                h.value(k);
            }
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
        h.u64(self.own_effects.len() as u64);
        for e in &self.own_effects {
            h.value(e);
        }
    }
}
