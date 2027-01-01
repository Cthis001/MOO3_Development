//! Commands: the only way anything changes the game (plan item 3.3).
//!
//! Every player action, every AI decision and every host action (such as
//! handing a dropped player's empire to the AI) is a [`Command`]. A turn's
//! commands from one issuer travel as a [`CommandBuffer`], which has a
//! fixed little-endian byte encoding for the network, saves and replays
//! (`docs/design/multiplayer-protocol.md`).
//!
//! Commands are checked when they are applied, on every machine, with the
//! same result, so a modified client cannot do anything the rules forbid.
//! The enum grows as the simulation does; each variant gets a stable tag
//! that is never reused.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x674aa0: Empire slot 270: builds order 59, a budget item's slider (the finance adviser and the
//   person).
// - 0x674b70: Empire slot 271: order 60, a budget slider's share.
// - 0x678c60: Empire slot 164: reads a policy setting by number (order 22's settings: war footing,
//   savings, press freedom, ...).
// - 0x67d5a0: Empire slot 165: order 22 with setting 0 and a level (war footing).
// - 0x67d860: Empire slot 161: sends order 9 (a spy office's settings).
// - 0x67d940: Empire slot 162: order 10, the spy office's focus.
// - 0x6c3640: Sector slot 74: order 46 makes the task force object in the sector's list
//   (FormTaskForce).
// - 0x6c3710: Sector slot 81: sends order 46 (an empty task force at a place, the builder 0x5a27d0);
//   the port forms task forces with FormTaskForce.
// - 0x6c38d0: Sector slot 82: sends order 47 (a task force with a mission byte pair and a name);
//   FormTaskForce.
// - 0x6c3d30: Sector slot 75: order 49 makes an empty ground force (LoadTroops, GarrisonTroops).
// - 0x59d7c0: Builds order 78 (break up a ground force, BreakUpForce).
// - 0x59deb0: Builds order 50 (a pool unit into a force; LoadTroops, GarrisonTroops).
// - 0x68d5d0: Office slot 36: sends the screen's pending insert, extract and retire orders (0x1d,
//   0x1c, 0x1e).

use std::fmt;

use moo3_core::{EmpireId, ShipId, StarId, TaskForceId};

use crate::battle_orders::{Order, Party};
use crate::empire::Controller;
use crate::exchange::Goods;

/// Who issued a command buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Issuer {
    /// The game host, for session-level changes: player dropped, rejoined.
    /// Ordered before every empire.
    System,
    /// An empire's player or its AI.
    Empire(EmpireId),
}

impl fmt::Display for Issuer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System => f.write_str("system"),
            Self::Empire(e) => write!(f, "empire {}", e.0),
        }
    }
}

/// A ground force that goes aboard the transports formed for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Army {
    /// Its units, by their places in the empire's troop pool.
    pub units: Vec<u32>,
    /// What it is formed as (see [`Command::LoadTroops`]).
    pub level: u8,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Hand an empire to a person or to the AI, before anyone's orders for the
    /// turn. System only.
    SetController {
        empire: EmpireId,
        controller: Controller,
    },
    /// The same, but as the turn ends: whoever has the empire gives its orders
    /// for this turn, and the other opens the next one. System only.
    HandOver {
        empire: EmpireId,
        controller: Controller,
    },
    /// The computer, which has the empire, gives all its orders for the turn
    /// and the person's own follow them: auto-run's two turns with a person at
    /// the screen, turn 1 and the one it hands the empire back on. `controller`
    /// has the empire once the computer's orders are carried out
    /// ([`crate::GameState::opened_by_computer`] shows them). System only.
    ShareTurn {
        empire: EmpireId,
        controller: Controller,
    },
    /// Rename the issuing empire.
    SetName { name: String },
    /// The issuing empire leaves the game for good.
    Resign,
    /// Set an available technology's funding level (original order 18):
    /// 0 none, 1 cancel, 2 to 5 a quarter to full, 6 crash. `technology`
    /// is its `Type_ID`.
    SetResearchFunding { technology: String, level: u8 },
    /// Set a school's research slider (order 57). Without `raw` the other
    /// schools make room and the points are split again.
    SetSchoolSlider {
        school: String,
        slider: u8,
        raw: bool,
    },
    /// Lock a school's research slider or let it go: the others then neither
    /// take from it nor give to it. The original writes the lock straight
    /// into the game without an order (`0x458560`, `0x58c580`).
    SetSchoolLock { school: String, locked: bool },
    /// Set a field's research slider within its school (order 58).
    SetFieldSlider {
        field: String,
        slider: u8,
        raw: bool,
    },
    /// Add a star to the end of a task force's route, or with `None` clear
    /// the route (order 64).
    AddWaypoint {
        task_force: TaskForceId,
        star: Option<StarId>,
    },
    /// Send a task force to settle the planet at `orbit` of `star` (order
    /// 73 with mission 1). Its colony and outpost ships land at the end of
    /// a turn it is there.
    Colonize {
        task_force: TaskForceId,
        star: StarId,
        orbit: u8,
    },
    /// Call back a task force sent to settle a planet (order 73 with mission
    /// -1, `0x49be50` from `0x58a7f0`). Its route stays, and what it had
    /// aboard is wanted again on its owner's lists.
    CallBackSettlers { task_force: TaskForceId },
    /// Land every ground force aboard a task force on the colony at
    /// `orbit` of `star`, where the task force is (`tLandGroundForceEvent`).
    /// The task force then disbands.
    LandTroops {
        task_force: TaskForceId,
        star: StarId,
        orbit: u8,
    },
    /// Bombard the planet at `orbit` of `star` with a task force there,
    /// at `level` 1 to 4 (quarters of its full strength), in the turn's
    /// bombardment step (planet slot 316).
    Bombard {
        task_force: TaskForceId,
        star: StarId,
        orbit: u8,
        level: u8,
    },
    /// Destroy the planet at `orbit` of `star` with a task force there
    /// that has a planet destroyer, in the turn's bombardment step (planet
    /// slot 316 with its destroy flag). See [`crate::destroy`].
    DestroyPlanet {
        task_force: TaskForceId,
        star: StarId,
        orbit: u8,
    },
    /// The battle plan for the issuer's side in this turn's ground battle
    /// for the planet at `orbit` of `star` (`0x59c6c0`): an attacker plan
    /// 2 to 22 or a defender plan 25 to 45 (`BattlePlan` order). A plan
    /// for the other side is ignored; without one the side draws its
    /// default.
    GroundPlan { star: StarId, orbit: u8, plan: u8 },
    /// What the issuer's side may use in this turn's ground battle for the
    /// planet at `orbit` of `star` (`0x59c6c0`): `special` authorizes
    /// nuclear, biological and chemical weapons, and `collateral` is how
    /// much damage to the battlefield's people and buildings it accepts:
    /// low 0, average 1 or high 2. Without one the side has low damage and,
    /// one time in ten, nuclear weapons.
    GroundWeapons {
        star: StarId,
        orbit: u8,
        special: [bool; 3],
        collateral: u8,
    },
    /// How hard the issuer's side fights in this turn's ground battle for
    /// the planet at `orbit` of `star`, where its plan leaves that open:
    /// at high or low intensity. Without one the side goes by its roll. Only
    /// in a game of version 1.3; the original loses the choice (original
    /// bug 67) and a game of its refuses the order.
    GroundIntensity { star: StarId, orbit: u8, high: bool },
    /// An order to the issuer's own in this turn's space battle at `star`,
    /// given `at` hundredths of a second into it; the issuer then leads
    /// the battle. See [`crate::battle_orders`].
    BattleOrder {
        star: StarId,
        at: u32,
        who: Party,
        order: Order,
    },
    /// The issuer's mission in this turn's space battle at `star` against
    /// `against` (one of [`crate::battle_missions`]'s codes), in place of
    /// the computer's choice when it is open to the side.
    BattleMission {
        star: StarId,
        against: EmpireId,
        mission: u8,
    },
    /// The planet the issuer's side goes for in this turn's space battle at
    /// `star` against `against`, by its orbit, while its mission is Assault
    /// Planet. See [`crate::battle_orders::Aim`].
    BattleTarget {
        star: StarId,
        against: EmpireId,
        orbit: u8,
    },
    /// The issuer watches (or with `control`, leads their side of) this
    /// turn's space battle at `star` against `against`, from `at`
    /// hundredths of a second into it. See [`crate::battle_orders::Part`].
    TakePart {
        star: StarId,
        against: EmpireId,
        control: bool,
        at: u32,
    },
    /// One thing the issuer does in this turn's bombardment phase at the
    /// planet at `orbit` of `star`, if its assault there is won. With none
    /// the computer attacks it for them. See [`crate::bombardment`].
    OrbitalAttack {
        star: StarId,
        orbit: u8,
        act: crate::bombardment::Act,
    },
    /// Put units from the issuer's pool aboard a task force as a new
    /// ground force (orders 49 and 50). `units` are pool indexes, and
    /// `level` is what the force is formed as: a division 0, a corps 1
    /// or an army 2 (order 49's third byte).
    LoadTroops {
        task_force: TaskForceId,
        units: Vec<u32>,
        level: u8,
    },
    /// Put units from the issuer's pool on one of its colonies as a new
    /// ground force (orders 49 and 50), formed as `level`.
    GarrisonTroops {
        star: StarId,
        orbit: u8,
        units: Vec<u32>,
        level: u8,
        /// What the player calls the force; empty from the computer.
        name: String,
    },
    /// Add `count` ships (1 to 10) of one of the issuer's designs to the
    /// end of the ship queue of its planet at `orbit` of `star` (order 61,
    /// adding to queue 1).
    BuildShips {
        star: StarId,
        orbit: u8,
        design: u16,
        count: u8,
    },
    /// Add `count` ground units (1 to 10) of type `kind` to the end of the
    /// ground unit queue of the issuer's planet at `orbit` of `star`
    /// (order 61, adding to queue 2). The empire must know the type.
    RecruitTroops {
        star: StarId,
        orbit: u8,
        kind: u8,
        count: u8,
    },
    /// Add a ship design to the issuer's designs (order 54). `data` is
    /// the design as the game serializes it, the `.shp` file format.
    AddDesign { data: Vec<u8> },
    /// Delete one of the issuer's designs (order 52). Its index stays
    /// taken, so later designs keep theirs.
    DeleteDesign { design: u16 },
    /// Mark one of the issuer's designs obsolete, or take the mark off
    /// (the shipyards' MARK OBSOLETE, `0x518140`: the original's AI
    /// command `0x51`, `0x50a760`). Computer players and the build lists
    /// pass obsolete designs by.
    SetDesignObsolete { design: u16, obsolete: bool },
    /// Send empire `to` a message (order 90): `kind` is its
    /// `ForeignRelations` row and `emphasis` its `EmphasisModifiers` row
    /// (`Beg` 0 to `Demand` 6). For a declaration of war, `justified` says
    /// the issuer has cause. Only pronouncements (kinds 1 to 14) can be
    /// sent so far. The receiver reads it in this turn's diplomacy step.
    SendMessage {
        to: EmpireId,
        kind: u8,
        emphasis: u8,
        justified: bool,
    },
    /// Offer another empire technologies, planets and promises, ask it for
    /// some, or both: a `Gift` (31), a `Demand` (32) or an `Exhange Items` (33), at
    /// most three from each (order 90).
    SendOffer {
        to: EmpireId,
        kind: u8,
        emphasis: u8,
        gives: Vec<Goods>,
        asks: Vec<Goods>,
    },
    /// Answer message `index` of those the issuer read last turn from
    /// empire `to` (order 88): `status` 0 refuse, 1 no answer, 2 stall
    /// (read it again next turn) or 4 accept, with the answer's
    /// `emphasis` (0 to 6). It takes effect after this turn's orders.
    /// The issuer's own proposal, come back with a counter-offer, is
    /// answered the same way.
    ReplyMessage {
        to: EmpireId,
        index: u32,
        status: u8,
        emphasis: u8,
    },
    /// Answer message `index` of those the issuer read last turn from
    /// empire `to` with a counter-offer (order 89): it also wants up to
    /// three things `asks` from the sender, who answers next turn.
    CounterMessage {
        to: EmpireId,
        index: u32,
        emphasis: u8,
        asks: Vec<Goods>,
    },
    /// Ask an ally to join the issuer's war with `against` (order 90 with a
    /// `Fullfill Full Obligation`); see
    /// [`crate::foreign_ai::obligations`].
    CallAlly {
        to: EmpireId,
        against: EmpireId,
        emphasis: u8,
    },
    /// Put a proposal about empire `target` before the Orion Senate
    /// (order `0x25`): `kind` is a [`crate::senate::kind`]. Only members
    /// can; another member must second it next turn.
    SenatePropose { kind: u8, target: EmpireId },
    /// Second a bill waiting for one (order `0x26`): a proposal (`law`
    /// false, `id` its kind, with its target) or a law the senate put
    /// forward (`law` true, `id` its row, no target).
    SenateSecond {
        law: bool,
        id: u16,
        target: Option<EmpireId>,
    },
    /// Vote on a seconded bill (order `0x27`), named as for
    /// [`Command::SenateSecond`]: `vote` is a [`crate::senate::vote`],
    /// for, against or abstain.
    SenateVote {
        law: bool,
        id: u16,
        target: Option<EmpireId>,
        vote: u8,
    },
    /// Vote for `candidate` in the senate's next presidential election.
    SenateBallot { candidate: EmpireId },
    /// Ignore the senate's law `law` (its `Orion Senate Laws` row), or heed
    /// it again (order `0x28`).
    IgnoreLaw { law: u16, on: bool },
    /// AU a turn for intelligence (budget item 8, order 1): paid each
    /// turn, then the office pays its spies' upkeep and trains recruits
    /// with what is left.
    IntelligenceBudget { amount: u32 },
    /// Train a spy of `circle` (0 to 6), paying for it now (order `0x2a`).
    RecruitSpy { circle: u8 },
    /// Take the recruit at `index` out of training, refunding the turns
    /// it had left (order `0x2b`).
    CancelRecruit { index: u8 },
    /// Send the spy in office slot `spy` into `target` (order `0x1d`).
    InsertSpy { spy: u16, target: EmpireId },
    /// Bring the spy home (order `0x1c`).
    ExtractSpy { spy: u16 },
    /// Retire the spy (order `0x1e`).
    RetireSpy { spy: u16 },
    /// Send a task force on an Antaran expedition (order 86): its ships
    /// leave the map until it comes home or is lost.
    SendExpedition { task_force: TaskForceId },
    /// Split this many research points a turn across the schools and
    /// fields with the current sliders (order 93, `0x55c930`). The AI's
    /// research ministry sends it after setting its sliders.
    SplitResearch { points: u32 },
    /// Put an economy area of `kind` (1 farm to 8 spaceport, the area
    /// codes) into the improvement queue of the issuer's planet at `orbit`
    /// of `star` (colony queue 0, item type 2), before the item at place
    /// `at` (at the end when `at` is past it). Its region is chosen now
    /// and a place zoned for it, an asked-for place first (see
    /// `crate::zoning`); refused when there is no region or place.
    BuildArea {
        star: StarId,
        orbit: u8,
        kind: u8,
        at: u8,
    },
    /// Form a task force of `mission` and `size` (rows of
    /// `TaskForceRules.txt`) from the issuer's free starships at `star`
    /// (the task force builder, `0x5a11c0`, `0x5a2100`, `0x5a27d0`, then
    /// order 55 for each ship). Refused when the ships there cannot make
    /// it.
    FormTaskForce { star: StarId, mission: u8, size: u8 },
    /// Set the issuer's border policy towards `empire` (order 32, side
    /// `+0x30`): 0 quiet front, 1 defensive front, 2 total war, 3, or 4
    /// none.
    SetBorderPolicy { empire: EmpireId, policy: u8 },
    /// The issuer's military notes the stance it sees with `empire`
    /// (order 31, the military's `+0x1f0` table).
    NoteStance { empire: EmpireId, stance: u8 },
    /// Give the issuer's task force a duty towards a star (order 73 with
    /// kinds 2 to 5, the military AI's bookkeeping; see
    /// [`crate::fleet::duty`]). It does not move it: waypoints do.
    SetDuty {
        task_force: TaskForceId,
        kind: u8,
        target: StarId,
        /// The empire it attacks, for kind 5.
        against: Option<EmpireId>,
    },
    /// Form a task force as [`Command::FormTaskForce`] does, give it a
    /// duty towards `target` and send it along `route` (the stars after
    /// `star`, the last one `target`): the military AI's `0x5a27d0`, then
    /// orders 73 and 64 for the new task force.
    FormTaskForceFor {
        star: StarId,
        mission: u8,
        size: u8,
        kind: u8,
        target: StarId,
        against: Option<EmpireId>,
        route: Vec<StarId>,
    },
    /// Form a transport task force at `star` (the military AI's
    /// `0x5a11c0` with an army, `0x5a3190`, `0x5a27d0`), put `units` from
    /// the issuer's troop pool aboard as one force formed as `level`
    /// (see [`Command::LoadTroops`]), give it a duty towards `target` and
    /// send it along `route`, as [`Command::FormTaskForceFor`] does.
    FormTransport {
        star: StarId,
        units: Vec<u32>,
        level: u8,
        kind: u8,
        target: StarId,
        against: Option<EmpireId>,
        route: Vec<StarId>,
        /// What the player calls the force; empty from the computer.
        name: String,
    },
    /// Form the task force the player put together on the SHIP TASK FORCE
    /// screen (`0x5a27d0`: order 46, then order 55 for each ship, then its
    /// army): these ships in these rings, of `mission` and `size` (rows of
    /// `TaskForceRules.txt`), at `star`, a system the issuer gathers its
    /// fleets at. Refused as a whole when a ship is not free or may not be
    /// in its ring, when a rule is broken, or when the army is not all in
    /// the pool ([`crate::fleet::form_chosen`]).
    FormChosenTaskForce {
        star: StarId,
        mission: u8,
        size: u8,
        name: String,
        rings: crate::fleet::Rings,
        /// The ground force that goes aboard a transport (mission 5).
        army: Option<Army>,
    },
    /// Redesign the issuer's ships for a row of `MissionShipRules` (order
    /// 53, `0x6380d0` in mode 2): its old designs of that mission are
    /// dropped and the ship designer's new ones added.
    Redesign { mission: u8 },
    /// Forget the kinds of ship part learned since the last redesign
    /// (order 33, `0x6383a0`).
    ForgetRefits,
    /// Take the issuer's outdated ships out of its military queues
    /// (`0x6a9510`, which sends an order 61 for each): of the first three
    /// items of each queue, those nothing was put into yet.
    DropOldBuilds,
    /// Take the ships of one design out of all the issuer's military
    /// queues (empire slot 69, `0x6a9430`): of the first three items of
    /// each queue, those nothing was put into yet go; with `started` the
    /// others are marked to be scrapped.
    ClearDesignBuilds { design: u16, started: bool },
    /// The military AI's garrison lists as its turn leaves them (no order
    /// in the original, which writes its own lists): the entries it added,
    /// each with its list, then the troops sent, as the list, the entry and
    /// what its count rises by. See [`crate::military_ai::garrison`].
    KeepPosts {
        new: Vec<(u8, crate::military_ai::Post)>,
        sent: Vec<(u8, u32, u32)>,
    },
    /// Mark one of the issuer's forces on the planet at `orbit` of `star`
    /// (by its place in the planet's list of forces) to break up as the
    /// turn starts, before its battles, its units going back to the pool
    /// (order 78).
    BreakUpForce { star: StarId, orbit: u8, force: u16 },
    /// Take order 78's mark off such a force (order 78 with 0,
    /// `0x59d870`: the planet screen's Cancel Disband).
    KeepForce { star: StarId, orbit: u8, force: u16 },
    /// Mark one of the issuer's task forces to be disbanded as the turn
    /// starts, before its battles, its ships going back to the empire (order 79).
    DisbandTaskForce { task_force: TaskForceId },
    /// Take order 79's mark off one of the issuer's task forces (order 79
    /// with 0: the FLEETS tab's Cancel Disband Order, `0x49c250`).
    KeepTaskForce { task_force: TaskForceId },
    /// The galaxy map's fleet panel's CLEAR AI ORDERS: the issuer's task
    /// force drops the duty and the stars still to go to that the
    /// computer gave it (a lane it is on it still finishes). The port's
    /// own order: the original's handler is not traced yet.
    ClearDuty { task_force: TaskForceId },
    /// The issuer's task forces drop the duties the computer gave them, but
    /// go on along their routes, and those sent to settle go on to do so: what
    /// the original does as auto-run ends (`0x624460`, order 73 with mission
    /// -1 for each).
    EndDuties,
    /// Mark one of the issuer's task forces to be scrapped as the turn
    /// starts, before its battles, or take the mark off (order 77, `tFlotilla` `+0x0a`,
    /// `0x49c300` and `0x49c3b0`: the FLEETS tab's SCRAP TASK FORCE and
    /// Cancel Scrap Order). Marking it takes order 79's mark off, as the
    /// tab sends order 79 with 0 alongside (`0x5133b0`, `0x513650`).
    ScrapTaskForce { task_force: TaskForceId, on: bool },
    /// Mark some of the issuer's ships in no task force to be scrapped this
    /// turn, or take their marks off: the FLEETS tab's Scrap Ship, Scrap
    /// Design and Scrap Obsolete and their Cancel buttons. The original
    /// sends an order for each ship: 76 for one in reserve (`tEmpire`
    /// `+0x2ac`), 75 for a system ship or orbital (`tSystemImp` `+0xa4`),
    /// each setting a byte by the ship's place in its list.
    ScrapShips { ships: Vec<ShipId>, on: bool },
    /// Dismiss the leader in place `place` (0 to 3) of the issuer's
    /// entourage: the LEADERS tab's DISMISS SELECTED LEADER (order 14 to
    /// the leader's job, `0x443cb0` and `0x68f9b0`).
    DismissLeader { place: u8 },
    /// Make a colony task force of one of the issuer's free colony ships
    /// (the military AI's colony step, `0x6274c0`) at `star`, a system it
    /// gathers its fleets at (`None` for its home), and with a `target`
    /// send it along `route` to settle that planet (orders 73 and 64).
    FormColonyTaskForce {
        ship: ShipId,
        star: Option<StarId>,
        target: Option<(StarId, u8)>,
        route: Vec<StarId>,
    },
    /// Send one of the issuer's system ships with colony or outpost pods
    /// to settle the planet at `orbit` of its own system, or call it back
    /// (order 65, `0x41`).
    SettleInSystem { ship: ShipId, orbit: Option<u8> },
    /// Set the issuer's war footing, 0 (peace and prosperity) to 4 (holy
    /// war) (order 22 with setting 0, `0x678d40`).
    SetWarFooting { level: u8 },
    /// Put a building, the technology `tech` (its 8-letter id), into the
    /// improvement queue of the issuer's planet at `orbit` of `star`
    /// (colony queue 0), before the item at place `at`. The empire must
    /// know the technology and the planet have a place for it; where it
    /// goes is decided now and checked again when it is built (see
    /// `crate::planet_buildings`).
    BuildBuilding {
        star: StarId,
        orbit: u8,
        tech: crate::modifiers::Tag,
        at: u8,
    },
    /// Set one spending share, in thousandths (0 to 1000), of the issuer's
    /// planet at `orbit` of `star` (order 6, `0x692200`): category 0 to 6
    /// (see `crate::spending`).
    SetSpendingShare {
        star: StarId,
        orbit: u8,
        category: u8,
        share: u16,
    },
    /// Set a spending share that another slider the person moved pushed down
    /// (order 6 with `+0x10` 1, `0x578ba0`). It counts as
    /// [`Command::SetSpendingShare`] does, but the empire's AI does not keep it
    /// as the person's.
    PushSpendingShare {
        star: StarId,
        orbit: u8,
        category: u8,
        share: u16,
    },
    /// Change the issuer's government, 0 to 10 (order 1, `0x6853b0`).
    /// For five turns its planets take `GovChange` unrest.
    SetGovernment { government: u8 },
    /// Set the issuer's oppression, 0 to 10 (order 7, empire `+0x200`).
    SetOppression { level: u8 },
    /// Set the issuer's slave oppression, 0 to 10 (order 8, empire
    /// `+0x204`).
    SetSlaveOppression { level: u8 },
    /// Set the issuer's own tax rate, in thousandths (order 4, empire
    /// `+0xa0` = `rate / 1000`).
    SetEmpireTax { rate: u16 },
    /// Set the rate each system takes, in thousandths (order 5, empire
    /// `+0xa8`).
    SetSystemTax { rate: u16 },
    /// Set how the issuer's planets spend: 0 spending, 1 balanced, 2
    /// savings (order 22 with setting 1, empire `+0x150`).
    SetSpendingPolicy { policy: u8 },
    /// Set one of the budget tab's four sliders: `item` 0 grants to
    /// planets, 1 military grants, 2 additional research, 3 unrest, at
    /// `share` thousandths of what the empire can spend (order 60,
    /// empire slot 280: `+0xe0 + 4n`, and the item's cost).
    SetBudgetShare { item: u8, share: u16 },
    /// AU a turn for military maintenance (budget item 9), as the finance
    /// adviser sets it (`0x61e5a0`).
    MaintenanceBudget { amount: u32 },
    /// AU a turn for tribute (budget item 7), as the finance adviser sets
    /// it (`0x61e5a0`, order 59): the tribute the empire has paid over the
    /// game (`+0x340`).
    TributeBudget { amount: u32 },
    /// In a timed game, the segment (1 to 10) of the turn's time the
    /// player ended it in (order 94 from `0x6b4260`, with the
    /// `InterestRateAdjust` values for it); 0, as after loading a game
    /// without a timer, puts the rates back.
    TurnTimeUsed { segment: u8 },
    /// Set the spy office's spending row `row` (0 to 2) to `low` and
    /// `high` (order 9, office `+0x8` and `+0x14`); `high` of row 1 is the
    /// setting the scandals read.
    SpySpending { row: u8, low: i32, high: i32 },
    /// Set the spy office's focus (order 10, office `+0x50`).
    SpyFocus { focus: u8 },
    /// Buy the spy office's item 0 to 2, paying its cost now (order
    /// `0xb`).
    SpyItem { item: u8 },
    /// Set the spy office's operation points (order `0xc`, office
    /// `+0x58`), which every mission roll counts.
    SpyOperations { points: i32 },
    /// Set how risky `target` is to spy on (order `0xd`, office `+0x6c`);
    /// the next turn works it out again.
    SpyRisk { target: EmpireId, risk: i32 },
    /// Set the issuer's press freedom, Free (0) to Banned (5) (order 22
    /// with setting 2, empire `+0x20c`).
    SetPressFreedom { level: u8 },
    /// Set the issuer's regional zoning policy: 0 specialized, 1 natural,
    /// 2 balanced (empire `+0x208`), which its planets' governors follow
    /// when they choose areas ([`crate::governor`]).
    SetZoning { policy: u8 },
    /// Allow or forbid forced labour in the issuer's empire (order 22 with
    /// setting 3, empire `+0x1fc`). Forbidding it lets every labourer go at
    /// once ([`crate::labour::free`]).
    SetForcedLabour { allowed: bool },
    /// Form a task force of `mission` and `size` from the issuer's free
    /// starships at `star` and send it on an Antaran expedition at once
    /// (the AI's `0x62d0a0`: the task force builder, then order 86).
    FormExpedition { star: StarId, mission: u8, size: u8 },
    /// Add `value` to the issuer's casus belli towards `toward` (order 91:
    /// a `CasusBel +=` modifier on the issuer's side of the relation,
    /// `0x5b4b50`, so damped as any). The AI's choice of an enemy sends
    /// it.
    AddCasusBelli { toward: EmpireId, value: i32 },
    /// Note the empire the issuer's computer player means to fight, or
    /// none (order 92, the player record's `+0x18`).
    SetFightTarget { empire: Option<EmpireId> },
    /// Turn the issuer's Colonization policy on or off (order 80, sent by
    /// the empire screen): while it is on, a person's advisers send their
    /// colony ships out for them.
    SetAutoColonize { on: bool },
    /// Make the planet a migration target of the issuer, or stop (order
    /// 36, sent by the planets screen's Set Migration and by a computer
    /// player's governors). The original asks nothing about the planet,
    /// so neither does the port. See [`crate::migration`].
    SetMigrationTarget { star: StarId, orbit: u8, on: bool },
    /// Put a planet on the issuer's list of colony targets, or take it off
    /// (orders 66 and 68, the Planets tab's Send Colony Ship): the military
    /// sends colony ships there. See [`crate::targets`].
    SetColonyTarget { star: StarId, orbit: u8, on: bool },
    /// The same for the outpost targets (orders 69 and 71, Send Outpost
    /// Ship).
    SetOutpostTarget { star: StarId, orbit: u8, on: bool },
    /// Take item `at` (from 0) out of one of a planet's build queues
    /// (order 61 with the place and nothing to add, `0x666c00`): queue 0
    /// is the military one, 1 the planetary one and 2 the improvements.
    /// What was put into the item is lost.
    RemoveBuild {
        star: StarId,
        orbit: u8,
        queue: u8,
        at: u8,
    },
    /// Mark item `at` of one of a planet's build queues to be scrapped, or
    /// take the mark off: the planet screen's SCRAP ITEM and UNSCRAP ITEM
    /// for an item points went into (`0x5750e0`), and REMOVE THIS ITEM for
    /// an improvement (`0x57ffe0`). The original keeps the mark on the
    /// screen's side and, as the turn is sent, takes out what is marked
    /// (`0x584a80`, `0x6677b0`: order 61); here the items go once all the
    /// empire's orders are carried out.
    ScrapBuild {
        star: StarId,
        orbit: u8,
        queue: u8,
        at: u8,
        on: bool,
    },
    /// Move item `from` of one of a planet's build queues to place `to`
    /// (order 61's move, `0x6673a0`). Only the first three places can be
    /// asked for, as in the original.
    MoveBuild {
        star: StarId,
        orbit: u8,
        queue: u8,
        from: u8,
        to: u8,
    },
    /// Zone one of the area places of the issuer's planet at `orbit` of
    /// `star` (order 62, `tPlanet` slot 1 case `0x3e`; see
    /// [`crate::zoning`]). `action` 0 plans an area of kind `value` (0 to
    /// 7) for `region` at an open place, 1 changes the place's kind to
    /// `value` (and its queued area's), 2 moves it to `region`, 3 sets its
    /// state to `value`. A person's places are asked for: the governor
    /// builds those first.
    SetZone {
        star: StarId,
        orbit: u8,
        place: u8,
        action: u8,
        value: u8,
        region: u8,
    },
    /// Stop (`on` false) or start the issuer's planet at `orbit` of
    /// `star` sending its gift to the treasury (order 101, `tPlanet` slot 1
    /// case `0x65`, colony `+0xac`; see [`crate::gifts`]).
    SetGift { star: StarId, orbit: u8, on: bool },
    /// Switch the viceroy of the issuer's planet on or off (order 72,
    /// case `0x48`, planet `+0x178`; the planet screen's button, planet
    /// slot 243).
    SetViceroy { star: StarId, orbit: u8, on: bool },
    /// Set the tax rate of the issuer's planet, in thousandths (order 4,
    /// colony `+0x80`). The viceroy, while on, moves it again.
    SetPlanetTax { star: StarId, orbit: u8, rate: u16 },
    /// Make the military queue of the issuer's planet repeat what it
    /// finishes, or stop it (order 102, case `0x66`, the queue's `+0x18`).
    SetRepeat { star: StarId, orbit: u8, on: bool },
    /// Mark a building `id` of the issuer's planet to be pulled down, or
    /// take the mark off one: in the area in `slot` of `region` (order 25),
    /// among the region's own (order 26, `slot` 0xff) or the planet's
    /// (order 27, `region` 0xff too). See [`crate::demolition`].
    MarkBuilding {
        star: StarId,
        orbit: u8,
        region: u8,
        slot: u8,
        id: crate::modifiers::Tag,
        on: bool,
    },
    /// Mark the area in `slot` (0 and 1 general, 2 the spaceport) of
    /// region `region` of the issuer's planet to be pulled down, or take
    /// the mark off (order 2, case 2; see [`crate::demolition`]).
    MarkArea {
        star: StarId,
        orbit: u8,
        region: u8,
        slot: u8,
        on: bool,
    },
    /// Mark the area in `slot` of `region` to be pulled down and an area
    /// of `kind` zoned in its place (order 103, case `0x67`).
    ReplaceArea {
        star: StarId,
        orbit: u8,
        region: u8,
        slot: u8,
        kind: u8,
    },
    /// A planet's governor asks its empire for `amount` AU (order 20,
    /// `0x64c780`). The grants to planets are shared out by what was asked
    /// ([`crate::budget::grants`]).
    AskMoney {
        star: StarId,
        orbit: u8,
        amount: u32,
    },
    /// The New Orions mean to punish `target` (`0x638610`, called by their
    /// AI's answer to a declaration of war). Only the New Orions' computer
    /// player sends it.
    MarkSmackdown { target: EmpireId },
    /// The New Orions have sent a strike force at `target`: one more
    /// punishment for it (slot 109, at most 4), their mark cleared and
    /// their turns since a punishment back to 0 (slot 110). Only the New
    /// Orions' computer player sends it.
    PunishEmpire { target: EmpireId },
    /// The New Orions' strike force reached `target`'s planet
    /// (`tClearOrionSmackdownEvent`): its punishments are cleared (slot
    /// 110). Only the New Orions' computer player sends it.
    EndSmackdown { target: EmpireId },
    /// The New Orions' task forces formed this turn to attack `target` are
    /// sent at its planet at `orbit` (order 73 `+0x24`). With `call_off`
    /// the strike fell short of its aim, and they break up at the end of
    /// the turn (order 79 to each, `0x49c1a0`), after they have moved and
    /// fought. Only the New Orions' computer player sends it.
    AimSmackdown {
        target: EmpireId,
        orbit: u8,
        call_off: bool,
    },
    /// Give the issuer's planet a classification (orders 23 and 24: the
    /// colony's first class, `+0x10`, when `which` is 0, else its second,
    /// `+0x14`). The turn keeps a class from 31 up (a player's own) and
    /// replaces any other. See [`crate::classes`].
    SetPlanetClass {
        star: StarId,
        orbit: u8,
        which: u8,
        class: u8,
    },
    /// Name the issuer's planet (order 99, the planet screen's RENAME).
    SetPlanetName {
        star: StarId,
        orbit: u8,
        name: String,
    },
    /// Name a star with a planet of the issuer's (order 98, RENAME on the
    /// star system screen, `0x490660`).
    SetStarName { star: StarId, name: String },
    /// Put a development plan (`DevelopmentPlans`' `Type_ID`) in one of
    /// a classification's three slots, or empty the slot with none (order
    /// 45, `0x671130` and `0x671110`).
    SetDevelopmentPlan {
        class: u8,
        slot: u8,
        plan: Option<crate::modifiers::Tag>,
    },
    /// The research ministry's goal for the turn (order 19): the stat
    /// nothing of the empire's raises yet, if a request for one won its
    /// lottery, and the winning ticket's weight. Sent every turn.
    SetResearchGoal {
        tag: Option<crate::modifiers::Tag>,
        weight: i32,
    },
}

impl Command {
    /// The task force the order is for. Not an order in a battle's
    /// ([`Command::BattleOrder`]), which is given after the turn is played.
    pub fn task_force_mut(&mut self) -> Option<&mut TaskForceId> {
        match self {
            Command::AddWaypoint { task_force, .. }
            | Command::Colonize { task_force, .. }
            | Command::LandTroops { task_force, .. }
            | Command::Bombard { task_force, .. }
            | Command::DestroyPlanet { task_force, .. }
            | Command::LoadTroops { task_force, .. }
            | Command::SendExpedition { task_force }
            | Command::SetDuty { task_force, .. }
            | Command::DisbandTaskForce { task_force }
            | Command::KeepTaskForce { task_force }
            | Command::CallBackSettlers { task_force }
            | Command::ClearDuty { task_force }
            | Command::ScrapTaskForce { task_force, .. } => Some(task_force),
            _ => None,
        }
    }

    /// Whether the order forms a task force.
    pub fn forms_task_force(&self) -> bool {
        matches!(
            self,
            Command::FormTaskForce { .. }
                | Command::FormTaskForceFor { .. }
                | Command::FormTransport { .. }
                | Command::FormChosenTaskForce { .. }
                | Command::FormExpedition { .. }
                | Command::FormColonyTaskForce { .. }
        )
    }

    /// Whether the player sees what the order does before the turn is played
    /// ([`crate::GameState::with_orders_shown`]): it puts together a task
    /// force or a ground force, changes the empire's ship designs, takes the
    /// computer's duties off its task forces, or names a planet or a star.
    pub fn shows_at_once(&self) -> bool {
        self.forms_task_force()
            || matches!(
                self,
                Command::LoadTroops { .. }
                    | Command::GarrisonTroops { .. }
                    | Command::AddDesign { .. }
                    | Command::DeleteDesign { .. }
                    | Command::SetDesignObsolete { .. }
                    | Command::EndDuties
                    | Command::SetPlanetName { .. }
                    | Command::SetStarName { .. }
            )
    }

    /// Takes the order at `at` out of a player's `orders` for the turn. When
    /// it forms a task force, the orders given to that one go too, and
    /// those to the ones formed after it follow their new numbers: `first` is
    /// how many task forces there were before the turn's orders.
    pub fn take_back(orders: &mut Vec<Command>, at: usize, first: usize) {
        if at >= orders.len() {
            return;
        }
        let forms = |c: &&Command| c.forms_task_force();
        let gone = first + orders[..at].iter().filter(forms).count();
        let formed = orders.remove(at).forms_task_force();
        if !formed {
            return;
        }
        orders.retain_mut(|c| match c.task_force_mut() {
            Some(id) if id.0 as usize == gone => false,
            Some(id) => {
                if id.0 as usize > gone {
                    id.0 -= 1;
                }
                true
            }
            None => true,
        });
    }

    /// Wire tag. Never reuse a retired tag.
    fn tag(&self) -> u16 {
        match self {
            Self::SetController { .. } => 1,
            Self::HandOver { .. } => 137,
            Self::ShareTurn { .. } => 141,
            Self::EndDuties => 138,
            Self::PushSpendingShare { .. } => 139,
            Self::SetName { .. } => 2,
            Self::Resign => 3,
            Self::SetResearchFunding { .. } => 4,
            Self::SetSchoolSlider { .. } => 5,
            Self::SetSchoolLock { .. } => 135,
            Self::SetFieldSlider { .. } => 6,
            Self::AddWaypoint { .. } => 7,
            Self::Colonize { .. } => 8,
            Self::CallBackSettlers { .. } => 136,
            Self::BuildShips { .. } => 9,
            Self::AddDesign { .. } => 10,
            Self::DeleteDesign { .. } => 11,
            Self::LandTroops { .. } => 12,
            Self::LoadTroops { .. } => 13,
            Self::Bombard { .. } => 16,
            Self::GroundPlan { .. } => 17,
            Self::RecruitTroops { .. } => 15,
            // Named forces have orders of their own, so older saves' read as
            // they did.
            Self::GarrisonTroops { name, .. } if !name.is_empty() => 100,
            Self::GarrisonTroops { .. } => 14,
            Self::SendMessage { .. } => 18,
            Self::ReplyMessage { .. } => 19,
            Self::SenatePropose { .. } => 20,
            Self::SenateSecond { .. } => 21,
            Self::SenateVote { .. } => 22,
            Self::SenateBallot { .. } => 23,
            Self::IntelligenceBudget { .. } => 24,
            Self::RecruitSpy { .. } => 25,
            Self::CancelRecruit { .. } => 26,
            Self::InsertSpy { .. } => 27,
            Self::ExtractSpy { .. } => 28,
            Self::RetireSpy { .. } => 29,
            Self::SendExpedition { .. } => 30,
            Self::SplitResearch { .. } => 31,
            Self::BuildArea { .. } => 32,
            Self::FormTaskForce { .. } => 33,
            Self::SetBorderPolicy { .. } => 34,
            Self::NoteStance { .. } => 35,
            Self::SetDuty { .. } => 36,
            Self::FormTaskForceFor { .. } => 37,
            Self::FormTransport { name, .. } if !name.is_empty() => 101,
            Self::FormTransport { .. } => 38,
            Self::Redesign { .. } => 39,
            Self::ForgetRefits => 40,
            Self::DropOldBuilds => 104,
            Self::ClearDesignBuilds { .. } => 128,
            Self::MarkBuilding { .. } => 105,
            Self::BreakUpForce { .. } => 41,
            Self::KeepForce { .. } => 130,
            Self::DisbandTaskForce { .. } => 42,
            Self::FormColonyTaskForce {
                star: None,
                target: None,
                ..
            } => 43,
            Self::FormColonyTaskForce { .. } => 102,
            Self::FormChosenTaskForce { .. } => 103,
            Self::SetWarFooting { .. } => 44,
            Self::BuildBuilding { .. } => 45,
            Self::SetSpendingShare { .. } => 46,
            Self::SetGovernment { .. } => 47,
            Self::SetOppression { .. } => 48,
            Self::SetSlaveOppression { .. } => 49,
            Self::SetEmpireTax { .. } => 50,
            Self::SetSystemTax { .. } => 51,
            Self::SetSpendingPolicy { .. } => 52,
            Self::SetBudgetShare { .. } => 53,
            Self::MaintenanceBudget { .. } => 54,
            Self::TurnTimeUsed { .. } => 55,
            Self::SpySpending { .. } => 56,
            Self::SpyFocus { .. } => 57,
            Self::SpyItem { .. } => 58,
            Self::SpyOperations { .. } => 59,
            Self::SpyRisk { .. } => 60,
            Self::SetPressFreedom { .. } => 61,
            Self::SetZoning { .. } => 125,
            Self::SetForcedLabour { .. } => 129,
            Self::FormExpedition { .. } => 62,
            Self::AddCasusBelli { .. } => 63,
            Self::SetFightTarget { .. } => 64,
            Self::MarkSmackdown { .. } => 65,
            Self::PunishEmpire { .. } => 66,
            Self::EndSmackdown { .. } => 67,
            Self::SetResearchGoal { .. } => 68,
            Self::SetAutoColonize { .. } => 69,
            Self::SetMigrationTarget { .. } => 70,
            Self::RemoveBuild { .. } => 71,
            Self::AskMoney { .. } => 72,
            Self::SettleInSystem { .. } => 73,
            Self::SendOffer { .. } => 74,
            Self::CounterMessage { .. } => 75,
            Self::DestroyPlanet { .. } => 76,
            Self::CallAlly { .. } => 77,
            Self::GroundWeapons { .. } => 78,
            Self::GroundIntensity { .. } => 142,
            Self::BattleOrder { .. } => 79,
            Self::BattleMission { .. } => 80,
            Self::BattleTarget { .. } => 140,
            Self::AimSmackdown { .. } => 81,
            Self::SetPlanetClass { .. } => 82,
            Self::SetDevelopmentPlan { .. } => 83,
            Self::MoveBuild { .. } => 84,
            Self::SetZone { .. } => 85,
            Self::SetGift { .. } => 86,
            Self::MarkArea { .. } => 87,
            Self::ReplaceArea { .. } => 88,
            Self::SetViceroy { .. } => 89,
            Self::SetPlanetTax { .. } => 90,
            Self::SetRepeat { .. } => 91,
            Self::KeepTaskForce { .. } => 92,
            Self::ScrapTaskForce { .. } => 93,
            Self::ScrapShips { .. } => 120,
            Self::IgnoreLaw { .. } => 121,
            Self::DismissLeader { .. } => 123,
            Self::ScrapBuild { .. } => 124,
            Self::SetColonyTarget { .. } => 126,
            Self::SetOutpostTarget { .. } => 127,
            Self::ClearDuty { .. } => 94,
            Self::SetDesignObsolete { .. } => 95,
            Self::TributeBudget { .. } => 96,
            Self::TakePart { .. } => 97,
            Self::SetPlanetName { .. } => 98,
            Self::SetStarName { .. } => 122,
            Self::OrbitalAttack { .. } => 99,
            Self::KeepPosts { .. } => 106,
        }
    }
}

/// One issuer's commands for one turn, in the order they were given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandBuffer {
    pub issuer: Issuer,
    /// The turn these orders are for (the state's `turn` when they apply).
    pub turn: u32,
    pub commands: Vec<Command>,
}

/// Version byte at the start of every encoded buffer.
const FORMAT_VERSION: u8 = 1;

/// Longest design accepted when decoding, in bytes. The shipped designs
/// are under 4 KiB.
const MAX_DESIGN_BYTES: usize = 65_536;

/// Longest string accepted when decoding, in bytes. Names are capped far
/// lower by the rules; this only stops a bad buffer allocating wildly.
const MAX_STRING_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    pub offset: usize,
    pub message: String,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "command buffer, offset {}: {}",
            self.offset, self.message
        )
    }
}

impl std::error::Error for DecodeError {}

impl CommandBuffer {
    pub fn new(issuer: Issuer, turn: u32) -> Self {
        Self {
            issuer,
            turn,
            commands: Vec::new(),
        }
    }

    pub fn push(&mut self, command: Command) -> &mut Self {
        self.commands.push(command);
        self
    }

    /// The canonical byte encoding: version, issuer, turn, then each
    /// command as a `u16` tag and its fields. Little-endian throughout.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Vec::new();
        w.push(FORMAT_VERSION);
        match self.issuer {
            Issuer::System => w.push(0),
            Issuer::Empire(e) => {
                w.push(1);
                w.extend(e.0.to_le_bytes());
            }
        }
        w.extend(self.turn.to_le_bytes());
        w.extend((self.commands.len() as u32).to_le_bytes());
        for c in &self.commands {
            w.extend(c.tag().to_le_bytes());
            match c {
                Command::SetController { empire, controller }
                | Command::HandOver { empire, controller }
                | Command::ShareTurn { empire, controller } => {
                    w.extend(empire.0.to_le_bytes());
                    w.push(controller.code());
                }
                Command::SetName { name } => put_string(&mut w, name),
                Command::Resign | Command::EndDuties => {}
                Command::SetResearchFunding { technology, level } => {
                    put_string(&mut w, technology);
                    w.push(*level);
                }
                Command::SetSchoolSlider {
                    school: id,
                    slider,
                    raw,
                }
                | Command::SetFieldSlider {
                    field: id,
                    slider,
                    raw,
                } => {
                    put_string(&mut w, id);
                    w.push(*slider);
                    w.push(u8::from(*raw));
                }
                Command::SetSchoolLock { school, locked } => {
                    put_string(&mut w, school);
                    w.push(u8::from(*locked));
                }
                Command::AddWaypoint { task_force, star } => {
                    w.extend(task_force.0.to_le_bytes());
                    w.push(u8::from(star.is_some()));
                    if let Some(s) = star {
                        w.extend(s.0.to_le_bytes());
                    }
                }
                Command::Colonize {
                    task_force,
                    star,
                    orbit,
                }
                | Command::LandTroops {
                    task_force,
                    star,
                    orbit,
                } => {
                    w.extend(task_force.0.to_le_bytes());
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                }
                Command::SendMessage {
                    to,
                    kind,
                    emphasis,
                    justified,
                } => {
                    w.extend(to.0.to_le_bytes());
                    w.push(*kind);
                    w.push(*emphasis);
                    w.push(u8::from(*justified));
                }
                Command::ReplyMessage {
                    to,
                    index,
                    status,
                    emphasis,
                } => {
                    w.extend(to.0.to_le_bytes());
                    w.extend(index.to_le_bytes());
                    w.push(*status);
                    w.push(*emphasis);
                }
                Command::SenatePropose { kind, target } => {
                    w.push(*kind);
                    w.extend(target.0.to_le_bytes());
                }
                Command::SenateSecond { law, id, target } => {
                    w.push(u8::from(*law));
                    w.extend(id.to_le_bytes());
                    w.extend(target.map_or(u32::MAX, |t| t.0).to_le_bytes());
                }
                Command::SenateVote {
                    law,
                    id,
                    target,
                    vote,
                } => {
                    w.push(u8::from(*law));
                    w.extend(id.to_le_bytes());
                    w.extend(target.map_or(u32::MAX, |t| t.0).to_le_bytes());
                    w.push(*vote);
                }
                Command::SenateBallot { candidate } => {
                    w.extend(candidate.0.to_le_bytes());
                }
                Command::IgnoreLaw { law, on } => {
                    w.extend(law.to_le_bytes());
                    w.push(u8::from(*on));
                }
                Command::IntelligenceBudget { amount }
                | Command::MaintenanceBudget { amount }
                | Command::TributeBudget { amount } => w.extend(amount.to_le_bytes()),
                Command::SplitResearch { points } => w.extend(points.to_le_bytes()),
                Command::Redesign { mission } => w.push(*mission),
                Command::SetWarFooting { level } => w.push(*level),
                Command::SetSpendingPolicy { policy } => w.push(*policy),
                Command::TurnTimeUsed { segment } => w.push(*segment),
                Command::SpySpending { row, low, high } => {
                    w.push(*row);
                    w.extend(low.to_le_bytes());
                    w.extend(high.to_le_bytes());
                }
                Command::SpyFocus { focus } => w.push(*focus),
                Command::SetPressFreedom { level } => w.push(*level),
                Command::SetZoning { policy } => w.push(*policy),
                Command::SetForcedLabour { allowed } => w.push(u8::from(*allowed)),
                Command::AddCasusBelli { toward, value } => {
                    w.extend(toward.0.to_le_bytes());
                    w.extend(value.to_le_bytes());
                }
                Command::SetFightTarget { empire } => {
                    w.extend(empire.map_or(u32::MAX, |e| e.0).to_le_bytes());
                }
                Command::SetAutoColonize { on } => w.push(u8::from(*on)),
                Command::SetMigrationTarget { star, orbit, on }
                | Command::SetColonyTarget { star, orbit, on }
                | Command::SetOutpostTarget { star, orbit, on } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(u8::from(*on));
                }
                Command::RemoveBuild {
                    star,
                    orbit,
                    queue,
                    at,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *queue, *at]);
                }
                Command::MoveBuild {
                    star,
                    orbit,
                    queue,
                    from,
                    to,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *queue, *from, *to]);
                }
                Command::SetZone {
                    star,
                    orbit,
                    place,
                    action,
                    value,
                    region,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *place, *action, *value, *region]);
                }
                Command::SetGift { star, orbit, on }
                | Command::SetViceroy { star, orbit, on }
                | Command::SetRepeat { star, orbit, on } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, u8::from(*on)]);
                }
                Command::SetPlanetTax { star, orbit, rate } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.extend(rate.to_le_bytes());
                }
                Command::MarkArea {
                    star,
                    orbit,
                    region,
                    slot,
                    on,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *region, *slot, u8::from(*on)]);
                }
                Command::MarkBuilding {
                    star,
                    orbit,
                    region,
                    slot,
                    id,
                    on,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *region, *slot]);
                    w.extend(id.0);
                    w.push(u8::from(*on));
                }
                Command::ReplaceArea {
                    star,
                    orbit,
                    region,
                    slot,
                    kind,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *region, *slot, *kind]);
                }
                Command::AskMoney {
                    star,
                    orbit,
                    amount,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.extend(amount.to_le_bytes());
                }
                Command::MarkSmackdown { target }
                | Command::PunishEmpire { target }
                | Command::EndSmackdown { target } => w.extend(target.0.to_le_bytes()),
                Command::AimSmackdown {
                    target,
                    orbit,
                    call_off,
                } => {
                    w.extend(target.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(u8::from(*call_off));
                }
                Command::SetPlanetClass {
                    star,
                    orbit,
                    which,
                    class,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *which, *class]);
                }
                Command::SetPlanetName { star, orbit, name } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    put_string(&mut w, name);
                }
                Command::SetStarName { star, name } => {
                    w.extend(star.0.to_le_bytes());
                    put_string(&mut w, name);
                }
                Command::SetDevelopmentPlan { class, slot, plan } => {
                    w.extend([*class, *slot]);
                    w.extend(plan.map_or([0u8; 8], |t| t.0));
                }
                Command::SetResearchGoal { tag, weight } => {
                    // No tag is eight zero bytes, as in the original.
                    w.extend(tag.map_or([0u8; 8], |t| t.0));
                    w.extend(weight.to_le_bytes());
                }
                Command::SpyItem { item } => w.push(*item),
                Command::SpyOperations { points } => w.extend(points.to_le_bytes()),
                Command::SpyRisk { target, risk } => {
                    w.extend(target.0.to_le_bytes());
                    w.extend(risk.to_le_bytes());
                }
                Command::SetBudgetShare { item, share } => {
                    w.push(*item);
                    w.extend(share.to_le_bytes());
                }
                Command::SetEmpireTax { rate } | Command::SetSystemTax { rate } => {
                    w.extend(rate.to_le_bytes())
                }
                Command::SetGovernment { government } => w.push(*government),
                Command::SetOppression { level } | Command::SetSlaveOppression { level } => {
                    w.push(*level)
                }
                Command::BuildBuilding {
                    star,
                    orbit,
                    tech,
                    at,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.extend(tech.0);
                    w.push(*at);
                }
                Command::SetSpendingShare {
                    star,
                    orbit,
                    category,
                    share,
                }
                | Command::PushSpendingShare {
                    star,
                    orbit,
                    category,
                    share,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(*category);
                    w.extend(share.to_le_bytes());
                }
                Command::ForgetRefits | Command::DropOldBuilds => {}
                Command::ClearDesignBuilds { design, started } => {
                    w.extend(design.to_le_bytes());
                    w.push(u8::from(*started));
                }
                Command::KeepPosts { new, sent } => {
                    w.extend((new.len() as u32).to_le_bytes());
                    for (list, p) in new {
                        w.push(*list);
                        w.extend(p.star.0.to_le_bytes());
                        w.push(p.orbit);
                        w.push(p.level);
                        w.extend(p.want.raw().to_le_bytes());
                        w.extend(p.troops.to_le_bytes());
                        w.extend(p.shield.to_le_bytes());
                    }
                    w.extend((sent.len() as u32).to_le_bytes());
                    for (list, at, more) in sent {
                        w.push(*list);
                        w.extend(at.to_le_bytes());
                        w.extend(more.to_le_bytes());
                    }
                }
                Command::BreakUpForce { star, orbit, force }
                | Command::KeepForce { star, orbit, force } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.extend(force.to_le_bytes());
                }
                Command::BuildArea {
                    star,
                    orbit,
                    kind,
                    at,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(*kind);
                    w.push(*at);
                }
                Command::FormTaskForce {
                    star,
                    mission,
                    size,
                }
                | Command::FormExpedition {
                    star,
                    mission,
                    size,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*mission);
                    w.push(*size);
                }
                Command::SetBorderPolicy { empire, policy } => {
                    w.extend(empire.0.to_le_bytes());
                    w.push(*policy);
                }
                Command::NoteStance { empire, stance } => {
                    w.extend(empire.0.to_le_bytes());
                    w.push(*stance);
                }
                Command::SetDuty {
                    task_force,
                    kind,
                    target,
                    against,
                } => {
                    w.extend(task_force.0.to_le_bytes());
                    w.push(*kind);
                    w.extend(target.0.to_le_bytes());
                    put_empire(&mut w, *against);
                }
                Command::FormTaskForceFor {
                    star,
                    mission,
                    size,
                    kind,
                    target,
                    against,
                    route,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*mission);
                    w.push(*size);
                    w.push(*kind);
                    w.extend(target.0.to_le_bytes());
                    put_empire(&mut w, *against);
                    w.extend((route.len() as u32).to_le_bytes());
                    for s in route {
                        w.extend(s.0.to_le_bytes());
                    }
                }
                Command::FormTransport {
                    star,
                    units,
                    level,
                    kind,
                    target,
                    against,
                    route,
                    name,
                } => {
                    w.extend(star.0.to_le_bytes());
                    put_units(&mut w, units);
                    w.push(*level);
                    w.push(*kind);
                    w.extend(target.0.to_le_bytes());
                    put_empire(&mut w, *against);
                    w.extend((route.len() as u32).to_le_bytes());
                    for s in route {
                        w.extend(s.0.to_le_bytes());
                    }
                    if !name.is_empty() {
                        put_string(&mut w, name);
                    }
                }
                Command::FormChosenTaskForce {
                    star,
                    mission,
                    size,
                    name,
                    rings,
                    army,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*mission);
                    w.push(*size);
                    put_string(&mut w, name);
                    for ring in [&rings.core, &rings.escorts, &rings.pickets] {
                        let ships: Vec<u32> = ring.iter().map(|s| s.0).collect();
                        put_units(&mut w, &ships);
                    }
                    w.push(u8::from(army.is_some()));
                    if let Some(army) = army {
                        put_units(&mut w, &army.units);
                        w.push(army.level);
                        put_string(&mut w, &army.name);
                    }
                }
                Command::RecruitSpy { circle } => w.push(*circle),
                Command::CancelRecruit { index } => w.push(*index),
                Command::InsertSpy { spy, target } => {
                    w.extend(spy.to_le_bytes());
                    w.extend(target.0.to_le_bytes());
                }
                Command::ExtractSpy { spy } | Command::RetireSpy { spy } => {
                    w.extend(spy.to_le_bytes());
                }
                Command::SendExpedition { task_force }
                | Command::DisbandTaskForce { task_force }
                | Command::KeepTaskForce { task_force }
                | Command::CallBackSettlers { task_force }
                | Command::ClearDuty { task_force } => w.extend(task_force.0.to_le_bytes()),
                Command::ScrapTaskForce { task_force, on } => {
                    w.extend(task_force.0.to_le_bytes());
                    w.push(u8::from(*on));
                }
                Command::ScrapShips { ships, on } => {
                    let ships: Vec<u32> = ships.iter().map(|s| s.0).collect();
                    put_units(&mut w, &ships);
                    w.push(u8::from(*on));
                }
                Command::DismissLeader { place } => w.push(*place),
                Command::ScrapBuild {
                    star,
                    orbit,
                    queue,
                    at,
                    on,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend([*orbit, *queue, *at, u8::from(*on)]);
                }
                Command::FormColonyTaskForce {
                    ship,
                    star,
                    target,
                    route,
                } => {
                    w.extend(ship.0.to_le_bytes());
                    if star.is_some() || target.is_some() {
                        let none = u32::MAX;
                        w.extend(star.map_or(none, |s| s.0).to_le_bytes());
                        w.extend(target.map_or(none, |t| t.0 .0).to_le_bytes());
                        w.push(target.map_or(0, |t| t.1));
                        w.extend((route.len() as u32).to_le_bytes());
                        for s in route {
                            w.extend(s.0.to_le_bytes());
                        }
                    }
                }
                Command::SendOffer {
                    to,
                    kind,
                    emphasis,
                    gives,
                    asks,
                } => {
                    w.extend(to.0.to_le_bytes());
                    w.push(*kind);
                    w.push(*emphasis);
                    write_goods(&mut w, gives);
                    write_goods(&mut w, asks);
                }
                Command::CounterMessage {
                    to,
                    index,
                    emphasis,
                    asks,
                } => {
                    w.extend(to.0.to_le_bytes());
                    w.extend(index.to_le_bytes());
                    w.push(*emphasis);
                    write_goods(&mut w, asks);
                }
                Command::CallAlly {
                    to,
                    against,
                    emphasis,
                } => {
                    w.extend(to.0.to_le_bytes());
                    w.extend(against.0.to_le_bytes());
                    w.push(*emphasis);
                }
                Command::DestroyPlanet {
                    task_force,
                    star,
                    orbit,
                } => {
                    w.extend(task_force.0.to_le_bytes());
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                }
                Command::SettleInSystem { ship, orbit } => {
                    w.extend(ship.0.to_le_bytes());
                    w.push(u8::from(orbit.is_some()));
                    w.push(orbit.unwrap_or(0));
                }
                Command::GroundPlan { star, orbit, plan } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(*plan);
                }
                Command::GroundWeapons {
                    star,
                    orbit,
                    special,
                    collateral,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.extend(special.map(u8::from));
                    w.push(*collateral);
                }
                Command::GroundIntensity { star, orbit, high } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(u8::from(*high));
                }
                Command::BattleMission {
                    star,
                    against,
                    mission,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend(against.0.to_le_bytes());
                    w.push(*mission);
                }
                Command::BattleTarget {
                    star,
                    against,
                    orbit,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend(against.0.to_le_bytes());
                    w.push(*orbit);
                }
                Command::OrbitalAttack { star, orbit, act } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(act.code());
                }
                Command::TakePart {
                    star,
                    against,
                    control,
                    at,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend(against.0.to_le_bytes());
                    w.push(u8::from(*control));
                    w.extend(at.to_le_bytes());
                }
                Command::BattleOrder {
                    star,
                    at,
                    who,
                    order,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.extend(at.to_le_bytes());
                    write_party(&mut w, *who);
                    let (kind, to) = match order {
                        Order::Move(to) => (0, Some(to)),
                        Order::Patrol(to) => (1, Some(to)),
                        Order::Attack(_) => (2, None),
                        Order::Halt => (3, None),
                        Order::Retreat => (4, None),
                    };
                    w.push(kind);
                    for v in to.into_iter().flatten() {
                        w.extend(v.to_le_bytes());
                    }
                    if let Order::Attack(enemy) = order {
                        write_party(&mut w, *enemy);
                    }
                }
                Command::Bombard {
                    task_force,
                    star,
                    orbit,
                    level,
                } => {
                    w.extend(task_force.0.to_le_bytes());
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(*level);
                }
                Command::RecruitTroops {
                    star,
                    orbit,
                    kind,
                    count,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.push(*kind);
                    w.push(*count);
                }
                Command::BuildShips {
                    star,
                    orbit,
                    design,
                    count,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    w.extend(design.to_le_bytes());
                    w.push(*count);
                }
                Command::AddDesign { data } => {
                    w.extend((data.len() as u32).to_le_bytes());
                    w.extend(data);
                }
                Command::DeleteDesign { design } => w.extend(design.to_le_bytes()),
                Command::SetDesignObsolete { design, obsolete } => {
                    w.extend(design.to_le_bytes());
                    w.push(u8::from(*obsolete));
                }
                Command::LoadTroops {
                    task_force,
                    units,
                    level,
                } => {
                    w.extend(task_force.0.to_le_bytes());
                    put_units(&mut w, units);
                    w.push(*level);
                }
                Command::GarrisonTroops {
                    star,
                    orbit,
                    units,
                    level,
                    name,
                } => {
                    w.extend(star.0.to_le_bytes());
                    w.push(*orbit);
                    put_units(&mut w, units);
                    w.push(*level);
                    if !name.is_empty() {
                        put_string(&mut w, name);
                    }
                }
            }
        }
        w
    }

    /// Decode [`encode`](Self::encode)'s output. Rejects trailing bytes,
    /// unknown tags and unknown versions.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader { b: bytes, p: 0 };
        let version = r.u8()?;
        if version != FORMAT_VERSION {
            return Err(r.err_at(0, format!("unknown format version {version}")));
        }
        let issuer = match r.u8()? {
            0 => Issuer::System,
            1 => Issuer::Empire(EmpireId(r.u32()?)),
            k => return Err(r.err(format!("unknown issuer kind {k}"))),
        };
        let turn = r.u32()?;
        let count = r.u32()? as usize;
        // Each command takes at least its 2-byte tag.
        if count > r.remaining() / 2 {
            return Err(r.err(format!("{count} commands cannot fit in the buffer")));
        }
        let mut commands = Vec::with_capacity(count);
        for _ in 0..count {
            let at = r.p;
            let tag = r.u16()?;
            let command = match tag {
                1 | 137 | 141 => {
                    let empire = EmpireId(r.u32()?);
                    let code = r.u8()?;
                    let controller = Controller::from_code(code)
                        .ok_or_else(|| r.err(format!("unknown controller {code}")))?;
                    match tag {
                        1 => Command::SetController { empire, controller },
                        137 => Command::HandOver { empire, controller },
                        _ => Command::ShareTurn { empire, controller },
                    }
                }
                2 => Command::SetName { name: r.string()? },
                3 => Command::Resign,
                138 => Command::EndDuties,
                139 => Command::PushSpendingShare {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    category: r.u8()?,
                    share: r.u16()?,
                },
                4 => Command::SetResearchFunding {
                    technology: r.string()?,
                    level: r.u8()?,
                },
                5 => Command::SetSchoolSlider {
                    school: r.string()?,
                    slider: r.u8()?,
                    raw: r.flag()?,
                },
                135 => Command::SetSchoolLock {
                    school: r.string()?,
                    locked: r.flag()?,
                },
                6 => Command::SetFieldSlider {
                    field: r.string()?,
                    slider: r.u8()?,
                    raw: r.flag()?,
                },
                7 => {
                    let task_force = TaskForceId(r.u32()?);
                    let star = if r.flag()? {
                        Some(StarId(r.u32()?))
                    } else {
                        None
                    };
                    Command::AddWaypoint { task_force, star }
                }
                8 => Command::Colonize {
                    task_force: TaskForceId(r.u32()?),
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                },
                9 => Command::BuildShips {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    design: r.u16()?,
                    count: r.u8()?,
                },
                18 => Command::SendMessage {
                    to: EmpireId(r.u32()?),
                    kind: r.u8()?,
                    emphasis: r.u8()?,
                    justified: r.u8()? != 0,
                },
                20 => Command::SenatePropose {
                    kind: r.u8()?,
                    target: EmpireId(r.u32()?),
                },
                21 => Command::SenateSecond {
                    law: r.u8()? != 0,
                    id: r.u16()?,
                    target: Some(r.u32()?).filter(|&t| t != u32::MAX).map(EmpireId),
                },
                22 => Command::SenateVote {
                    law: r.u8()? != 0,
                    id: r.u16()?,
                    target: Some(r.u32()?).filter(|&t| t != u32::MAX).map(EmpireId),
                    vote: r.u8()?,
                },
                23 => Command::SenateBallot {
                    candidate: EmpireId(r.u32()?),
                },
                24 => Command::IntelligenceBudget { amount: r.u32()? },
                25 => Command::RecruitSpy { circle: r.u8()? },
                26 => Command::CancelRecruit { index: r.u8()? },
                27 => Command::InsertSpy {
                    spy: r.u16()?,
                    target: EmpireId(r.u32()?),
                },
                28 => Command::ExtractSpy { spy: r.u16()? },
                29 => Command::RetireSpy { spy: r.u16()? },
                30 => Command::SendExpedition {
                    task_force: TaskForceId(r.u32()?),
                },
                31 => Command::SplitResearch { points: r.u32()? },
                39 => Command::Redesign { mission: r.u8()? },
                40 => Command::ForgetRefits,
                104 => Command::DropOldBuilds,
                128 => Command::ClearDesignBuilds {
                    design: r.u16()?,
                    started: r.u8()? != 0,
                },
                105 => Command::MarkBuilding {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    region: r.u8()?,
                    slot: r.u8()?,
                    id: {
                        let mut t = [0u8; 8];
                        for b in &mut t {
                            *b = r.u8()?;
                        }
                        crate::modifiers::Tag(t)
                    },
                    on: r.u8()? != 0,
                },
                106 => {
                    // Checked first, so a bad count allocates nothing.
                    let n = r.u32()? as usize;
                    if n > r.remaining() / 31 {
                        return Err(r.err(format!("{n} posts do not fit in the buffer")));
                    }
                    let mut new = Vec::with_capacity(n);
                    for _ in 0..n {
                        let list = r.u8()?;
                        new.push((
                            list,
                            crate::military_ai::Post {
                                star: StarId(r.u32()?),
                                orbit: r.u8()?,
                                level: r.u8()?,
                                want: moo3_core::Fixed::from_raw(r.i64()?),
                                troops: r.i64()?,
                                shield: r.i64()?,
                            },
                        ));
                    }
                    let n = r.u32()? as usize;
                    if n > r.remaining() / 9 {
                        return Err(r.err(format!("{n} posts do not fit in the buffer")));
                    }
                    let mut sent = Vec::with_capacity(n);
                    for _ in 0..n {
                        sent.push((r.u8()?, r.u32()?, r.u32()?));
                    }
                    Command::KeepPosts { new, sent }
                }
                44 => Command::SetWarFooting { level: r.u8()? },
                47 => Command::SetGovernment {
                    government: r.u8()?,
                },
                48 => Command::SetOppression { level: r.u8()? },
                49 => Command::SetSlaveOppression { level: r.u8()? },
                50 => Command::SetEmpireTax { rate: r.u16()? },
                51 => Command::SetSystemTax { rate: r.u16()? },
                52 => Command::SetSpendingPolicy { policy: r.u8()? },
                53 => Command::SetBudgetShare {
                    item: r.u8()?,
                    share: r.u16()?,
                },
                54 => Command::MaintenanceBudget { amount: r.u32()? },
                96 => Command::TributeBudget { amount: r.u32()? },
                55 => Command::TurnTimeUsed { segment: r.u8()? },
                56 => Command::SpySpending {
                    row: r.u8()?,
                    low: r.u32()? as i32,
                    high: r.u32()? as i32,
                },
                57 => Command::SpyFocus { focus: r.u8()? },
                61 => Command::SetPressFreedom { level: r.u8()? },
                125 => Command::SetZoning { policy: r.u8()? },
                129 => Command::SetForcedLabour {
                    allowed: r.u8()? != 0,
                },
                63 => Command::AddCasusBelli {
                    toward: EmpireId(r.u32()?),
                    value: r.u32()? as i32,
                },
                64 => Command::SetFightTarget {
                    empire: Some(r.u32()?).filter(|&e| e != u32::MAX).map(EmpireId),
                },
                65 => Command::MarkSmackdown {
                    target: EmpireId(r.u32()?),
                },
                66 => Command::PunishEmpire {
                    target: EmpireId(r.u32()?),
                },
                67 => Command::EndSmackdown {
                    target: EmpireId(r.u32()?),
                },
                81 => Command::AimSmackdown {
                    target: EmpireId(r.u32()?),
                    orbit: r.u8()?,
                    call_off: r.u8()? != 0,
                },
                82 => Command::SetPlanetClass {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    which: r.u8()?,
                    class: r.u8()?,
                },
                98 => Command::SetPlanetName {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    name: r.string()?,
                },
                122 => Command::SetStarName {
                    star: StarId(r.u32()?),
                    name: r.string()?,
                },
                83 => Command::SetDevelopmentPlan {
                    class: r.u8()?,
                    slot: r.u8()?,
                    plan: {
                        let mut t = [0u8; 8];
                        t.copy_from_slice(r.take(8)?);
                        (t != [0u8; 8]).then_some(crate::modifiers::Tag(t))
                    },
                },
                69 => Command::SetAutoColonize { on: r.u8()? != 0 },
                70 => Command::SetMigrationTarget {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    on: r.u8()? != 0,
                },
                126 => Command::SetColonyTarget {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    on: r.u8()? != 0,
                },
                127 => Command::SetOutpostTarget {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    on: r.u8()? != 0,
                },
                71 => Command::RemoveBuild {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    queue: r.u8()?,
                    at: r.u8()?,
                },
                85 => Command::SetZone {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    place: r.u8()?,
                    action: r.u8()?,
                    value: r.u8()?,
                    region: r.u8()?,
                },
                86 => Command::SetGift {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    on: r.u8()? != 0,
                },
                91 => Command::SetRepeat {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    on: r.u8()? != 0,
                },
                89 => Command::SetViceroy {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    on: r.u8()? != 0,
                },
                90 => Command::SetPlanetTax {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    rate: r.u16()?,
                },
                87 => Command::MarkArea {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    region: r.u8()?,
                    slot: r.u8()?,
                    on: r.u8()? != 0,
                },
                88 => Command::ReplaceArea {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    region: r.u8()?,
                    slot: r.u8()?,
                    kind: r.u8()?,
                },
                84 => Command::MoveBuild {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    queue: r.u8()?,
                    from: r.u8()?,
                    to: r.u8()?,
                },
                74 => {
                    let to = EmpireId(r.u32()?);
                    let (kind, emphasis) = (r.u8()?, r.u8()?);
                    let (gives, asks) = (read_goods(&mut r)?, read_goods(&mut r)?);
                    Command::SendOffer {
                        to,
                        kind,
                        emphasis,
                        gives,
                        asks,
                    }
                }
                79 => {
                    let (star, at) = (StarId(r.u32()?), r.u32()?);
                    let who = read_party(&mut r)?;
                    let order = match r.u8()? {
                        0 => Order::Move([r.i64()?, r.i64()?]),
                        1 => Order::Patrol([r.i64()?, r.i64()?]),
                        2 => Order::Attack(read_party(&mut r)?),
                        3 => Order::Halt,
                        4 => Order::Retreat,
                        v => return Err(r.err(format!("no battle order {v}"))),
                    };
                    Command::BattleOrder {
                        star,
                        at,
                        who,
                        order,
                    }
                }
                80 => Command::BattleMission {
                    star: StarId(r.u32()?),
                    against: EmpireId(r.u32()?),
                    mission: r.u8()?,
                },
                140 => Command::BattleTarget {
                    star: StarId(r.u32()?),
                    against: EmpireId(r.u32()?),
                    orbit: r.u8()?,
                },
                99 => Command::OrbitalAttack {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    act: {
                        let code = r.u8()?;
                        crate::bombardment::Act::from_code(code)
                            .ok_or_else(|| r.err(format!("no orbital attack {code}")))?
                    },
                },
                97 => Command::TakePart {
                    star: StarId(r.u32()?),
                    against: EmpireId(r.u32()?),
                    control: r.u8()? != 0,
                    at: r.u32()?,
                },
                78 => Command::GroundWeapons {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    special: [r.u8()? != 0, r.u8()? != 0, r.u8()? != 0],
                    collateral: r.u8()?,
                },
                142 => Command::GroundIntensity {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    high: r.u8()? != 0,
                },
                77 => Command::CallAlly {
                    to: EmpireId(r.u32()?),
                    against: EmpireId(r.u32()?),
                    emphasis: r.u8()?,
                },
                76 => Command::DestroyPlanet {
                    task_force: TaskForceId(r.u32()?),
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                },
                75 => Command::CounterMessage {
                    to: EmpireId(r.u32()?),
                    index: r.u32()?,
                    emphasis: r.u8()?,
                    asks: read_goods(&mut r)?,
                },
                73 => Command::SettleInSystem {
                    ship: ShipId(r.u32()?),
                    orbit: {
                        let some = r.u8()? != 0;
                        let orbit = r.u8()?;
                        some.then_some(orbit)
                    },
                },
                72 => Command::AskMoney {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    amount: r.u32()?,
                },
                68 => Command::SetResearchGoal {
                    tag: {
                        let mut t = [0u8; 8];
                        t.copy_from_slice(r.take(8)?);
                        (t != [0u8; 8]).then_some(crate::modifiers::Tag(t))
                    },
                    weight: r.u32()? as i32,
                },
                62 => Command::FormExpedition {
                    star: StarId(r.u32()?),
                    mission: r.u8()?,
                    size: r.u8()?,
                },
                58 => Command::SpyItem { item: r.u8()? },
                59 => Command::SpyOperations {
                    points: r.u32()? as i32,
                },
                60 => Command::SpyRisk {
                    target: EmpireId(r.u32()?),
                    risk: r.u32()? as i32,
                },
                45 => Command::BuildBuilding {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    tech: {
                        let mut t = [0u8; 8];
                        t.copy_from_slice(r.take(8)?);
                        crate::modifiers::Tag(t)
                    },
                    at: r.u8()?,
                },
                46 => Command::SetSpendingShare {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    category: r.u8()?,
                    share: r.u16()?,
                },
                43 => Command::FormColonyTaskForce {
                    ship: ShipId(r.u32()?),
                    star: None,
                    target: None,
                    route: Vec::new(),
                },
                102 => {
                    let ship = ShipId(r.u32()?);
                    let star = Some(StarId(r.u32()?)).filter(|s| s.0 != u32::MAX);
                    let to = StarId(r.u32()?);
                    let orbit = r.u8()?;
                    let n = r.u32()?;
                    let mut route = Vec::new();
                    for _ in 0..n {
                        route.push(StarId(r.u32()?));
                    }
                    Command::FormColonyTaskForce {
                        ship,
                        star,
                        target: (to.0 != u32::MAX).then_some((to, orbit)),
                        route,
                    }
                }
                42 => Command::DisbandTaskForce {
                    task_force: TaskForceId(r.u32()?),
                },
                92 => Command::KeepTaskForce {
                    task_force: TaskForceId(r.u32()?),
                },
                136 => Command::CallBackSettlers {
                    task_force: TaskForceId(r.u32()?),
                },
                94 => Command::ClearDuty {
                    task_force: TaskForceId(r.u32()?),
                },
                121 => Command::IgnoreLaw {
                    law: r.u16()?,
                    on: r.u8()? != 0,
                },
                120 => Command::ScrapShips {
                    ships: r.units()?.into_iter().map(ShipId).collect(),
                    on: r.u8()? != 0,
                },
                123 => Command::DismissLeader { place: r.u8()? },
                124 => Command::ScrapBuild {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    queue: r.u8()?,
                    at: r.u8()?,
                    on: r.u8()? != 0,
                },
                93 => Command::ScrapTaskForce {
                    task_force: TaskForceId(r.u32()?),
                    on: r.u8()? != 0,
                },
                130 => Command::KeepForce {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    force: r.u16()?,
                },
                41 => Command::BreakUpForce {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    force: r.u16()?,
                },
                33 => Command::FormTaskForce {
                    star: StarId(r.u32()?),
                    mission: r.u8()?,
                    size: r.u8()?,
                },
                34 => Command::SetBorderPolicy {
                    empire: EmpireId(r.u32()?),
                    policy: r.u8()?,
                },
                35 => Command::NoteStance {
                    empire: EmpireId(r.u32()?),
                    stance: r.u8()?,
                },
                36 => Command::SetDuty {
                    task_force: TaskForceId(r.u32()?),
                    kind: r.u8()?,
                    target: StarId(r.u32()?),
                    against: r.empire()?,
                },
                37 => {
                    let star = StarId(r.u32()?);
                    let mission = r.u8()?;
                    let size = r.u8()?;
                    let kind = r.u8()?;
                    let target = StarId(r.u32()?);
                    let against = r.empire()?;
                    let n = r.u32()?;
                    let mut route = Vec::new();
                    for _ in 0..n {
                        route.push(StarId(r.u32()?));
                    }
                    Command::FormTaskForceFor {
                        star,
                        mission,
                        size,
                        kind,
                        target,
                        against,
                        route,
                    }
                }
                38 | 101 => {
                    let star = StarId(r.u32()?);
                    let units = r.units()?;
                    let level = r.u8()?;
                    let kind = r.u8()?;
                    let target = StarId(r.u32()?);
                    let against = r.empire()?;
                    let n = r.u32()?;
                    let mut route = Vec::new();
                    for _ in 0..n {
                        route.push(StarId(r.u32()?));
                    }
                    Command::FormTransport {
                        star,
                        units,
                        level,
                        kind,
                        target,
                        against,
                        route,
                        name: r.name(tag == 101)?,
                    }
                }
                103 => {
                    let star = StarId(r.u32()?);
                    let mission = r.u8()?;
                    let size = r.u8()?;
                    let name = r.string()?;
                    let mut ring = || -> Result<Vec<ShipId>, DecodeError> {
                        Ok(r.units()?.into_iter().map(ShipId).collect())
                    };
                    let rings = crate::fleet::Rings {
                        core: ring()?,
                        escorts: ring()?,
                        pickets: ring()?,
                    };
                    let army = if r.u8()? != 0 {
                        Some(Army {
                            units: r.units()?,
                            level: r.u8()?,
                            name: r.string()?,
                        })
                    } else {
                        None
                    };
                    Command::FormChosenTaskForce {
                        star,
                        mission,
                        size,
                        name,
                        rings,
                        army,
                    }
                }
                32 => Command::BuildArea {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    kind: r.u8()?,
                    at: r.u8()?,
                },
                19 => Command::ReplyMessage {
                    to: EmpireId(r.u32()?),
                    index: r.u32()?,
                    status: r.u8()?,
                    emphasis: r.u8()?,
                },
                17 => Command::GroundPlan {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    plan: r.u8()?,
                },
                16 => Command::Bombard {
                    task_force: TaskForceId(r.u32()?),
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    level: r.u8()?,
                },
                15 => Command::RecruitTroops {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    kind: r.u8()?,
                    count: r.u8()?,
                },
                10 => Command::AddDesign { data: r.bytes()? },
                11 => Command::DeleteDesign { design: r.u16()? },
                95 => Command::SetDesignObsolete {
                    design: r.u16()?,
                    obsolete: r.u8()? != 0,
                },
                13 => Command::LoadTroops {
                    task_force: TaskForceId(r.u32()?),
                    units: r.units()?,
                    level: r.u8()?,
                },
                14 | 100 => Command::GarrisonTroops {
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                    units: r.units()?,
                    level: r.u8()?,
                    name: r.name(tag == 100)?,
                },
                12 => Command::LandTroops {
                    task_force: TaskForceId(r.u32()?),
                    star: StarId(r.u32()?),
                    orbit: r.u8()?,
                },
                t => return Err(r.err_at(at, format!("unknown command tag {t}"))),
            };
            commands.push(command);
        }
        if r.remaining() != 0 {
            return Err(r.err(format!("{} bytes after the last command", r.remaining())));
        }
        Ok(Self {
            issuer,
            turn,
            commands,
        })
    }
}

fn put_units(w: &mut Vec<u8>, units: &[u32]) {
    w.extend((units.len() as u32).to_le_bytes());
    for u in units {
        w.extend(u.to_le_bytes());
    }
}

/// An optional empire: a flag, then its id.
fn put_empire(w: &mut Vec<u8>, e: Option<EmpireId>) {
    w.push(u8::from(e.is_some()));
    if let Some(e) = e {
        w.extend(e.0.to_le_bytes());
    }
}

fn put_string(w: &mut Vec<u8>, s: &str) {
    w.extend((s.len() as u32).to_le_bytes());
    w.extend(s.as_bytes());
}

/// A list of goods: how many, then each with its kind first.
fn write_goods(w: &mut Vec<u8>, list: &[Goods]) {
    w.push(list.len().min(255) as u8);
    for goods in list.iter().take(255) {
        match goods {
            Goods::Tech(app) => {
                w.push(0);
                w.extend(app.to_le_bytes());
            }
            Goods::Planet { star, orbit } => {
                w.push(1);
                w.extend(star.0.to_le_bytes());
                w.push(*orbit);
            }
            Goods::Promise { kind, against } => {
                w.push(if against.is_some() { 3 } else { 2 });
                w.push(*kind);
                if let Some(e) = against {
                    w.extend(e.0.to_le_bytes());
                }
            }
        }
    }
}

fn read_goods(r: &mut Reader<'_>) -> Result<Vec<Goods>, DecodeError> {
    let mut list = Vec::new();
    for _ in 0..r.u8()? {
        list.push(match r.u8()? {
            0 => Goods::Tech(r.u16()?),
            1 => Goods::Planet {
                star: StarId(r.u32()?),
                orbit: r.u8()?,
            },
            2 => Goods::Promise {
                kind: r.u8()?,
                against: None,
            },
            3 => Goods::Promise {
                kind: r.u8()?,
                against: Some(EmpireId(r.u32()?)),
            },
            other => return Err(r.err(format!("no goods {other}"))),
        });
    }
    Ok(list)
}

fn write_party(w: &mut Vec<u8>, party: Party) {
    let (kind, id) = match party {
        Party::TaskForce(t) => (0, t.0),
        Party::Ship(s) => (1, s.0),
        Party::Planet(p) => (2, u32::from(p)),
    };
    w.push(kind);
    w.extend(id.to_le_bytes());
}

fn read_party(r: &mut Reader<'_>) -> Result<Party, DecodeError> {
    let (kind, id) = (r.u8()?, r.u32()?);
    match (kind, u8::try_from(id)) {
        (0, _) => Ok(Party::TaskForce(TaskForceId(id))),
        (1, _) => Ok(Party::Ship(ShipId(id))),
        (2, Ok(p)) => Ok(Party::Planet(p)),
        _ => Err(r.err(format!("no party {id} of kind {kind} in a battle"))),
    }
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn err(&self, message: impl Into<String>) -> DecodeError {
        self.err_at(self.p, message)
    }

    fn err_at(&self, offset: usize, message: impl Into<String>) -> DecodeError {
        DecodeError {
            offset,
            message: message.into(),
        }
    }

    fn remaining(&self) -> usize {
        self.b.len() - self.p
    }

    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        if n > self.remaining() {
            return Err(self.err("unexpected end of buffer"));
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    fn flag(&mut self) -> Result<bool, DecodeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(self.err_at(self.p - 1, format!("flag must be 0 or 1, got {v}"))),
        }
    }

    fn u16(&mut self) -> Result<u16, DecodeError> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    fn empire(&mut self) -> Result<Option<EmpireId>, DecodeError> {
        Ok(if self.flag()? {
            Some(EmpireId(self.u32()?))
        } else {
            None
        })
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn i64(&mut self) -> Result<i64, DecodeError> {
        let mut v = [0; 8];
        v.copy_from_slice(self.take(8)?);
        Ok(i64::from_le_bytes(v))
    }

    fn bytes(&mut self) -> Result<Vec<u8>, DecodeError> {
        let n = self.u32()? as usize;
        if n > MAX_DESIGN_BYTES {
            return Err(self.err(format!("design of {n} bytes is too long")));
        }
        Ok(self.take(n)?.to_vec())
    }

    /// A list of pool indexes, at most as many as the rest of the buffer
    /// can hold.
    fn units(&mut self) -> Result<Vec<u32>, DecodeError> {
        let n = self.u32()? as usize;
        if n > self.remaining() / 4 {
            return Err(self.err(format!("{n} units do not fit in the buffer")));
        }
        (0..n).map(|_| self.u32()).collect()
    }

    /// A force's name, in the orders that have one.
    fn name(&mut self, has: bool) -> Result<String, DecodeError> {
        if has {
            self.string()
        } else {
            Ok(String::new())
        }
    }

    fn string(&mut self) -> Result<String, DecodeError> {
        let n = self.u32()? as usize;
        if n > MAX_STRING_BYTES {
            return Err(self.err(format!("string of {n} bytes is too long")));
        }
        let at = self.p;
        let s = self.take(n)?;
        String::from_utf8(s.to_vec()).map_err(|_| self.err_at(at, "string is not UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CommandBuffer {
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(3)), 12);
        b.push(Command::SetName {
            name: "Psilon Ascendancy".into(),
        })
        .push(Command::Resign)
        .push(Command::EndDuties)
        .push(Command::SetController {
            empire: EmpireId(4),
            controller: Controller::Ai,
        })
        .push(Command::HandOver {
            empire: EmpireId(4),
            controller: Controller::Human,
        })
        .push(Command::ShareTurn {
            empire: EmpireId(4),
            controller: Controller::Ai,
        })
        .push(Command::SetResearchFunding {
            technology: "TstLab01".into(),
            level: 6,
        })
        .push(Command::SetSchoolSlider {
            school: "EN".into(),
            slider: 40,
            raw: false,
        })
        .push(Command::SetSchoolLock {
            school: "EN".into(),
            locked: true,
        })
        .push(Command::SetFieldSlider {
            field: "Energ".into(),
            slider: 100,
            raw: true,
        })
        .push(Command::AddWaypoint {
            task_force: TaskForceId(3),
            star: Some(StarId(17)),
        })
        .push(Command::AddWaypoint {
            task_force: TaskForceId(3),
            star: None,
        })
        .push(Command::Colonize {
            task_force: TaskForceId(3),
            star: StarId(17),
            orbit: 4,
        })
        .push(Command::BuildShips {
            star: StarId(2),
            orbit: 3,
            design: 513,
            count: 4,
        })
        .push(Command::AddDesign {
            data: vec![0xc1, 0, 7, 255],
        })
        .push(Command::DeleteDesign { design: 2 })
        .push(Command::SetDesignObsolete {
            design: 3,
            obsolete: true,
        })
        .push(Command::LandTroops {
            task_force: TaskForceId(4),
            star: StarId(9),
            orbit: 2,
        })
        .push(Command::LoadTroops {
            task_force: TaskForceId(4),
            units: vec![0, 7],
            level: 1,
        })
        .push(Command::GroundPlan {
            star: StarId(9),
            orbit: 2,
            plan: 30,
        })
        .push(Command::GroundWeapons {
            star: StarId(9),
            orbit: 2,
            special: [true, false, true],
            collateral: 2,
        })
        .push(Command::GroundIntensity {
            star: StarId(9),
            orbit: 2,
            high: true,
        })
        .push(Command::BattleMission {
            star: StarId(9),
            against: EmpireId(3),
            mission: 4,
        })
        .push(Command::BattleTarget {
            star: StarId(9),
            against: EmpireId(3),
            orbit: 2,
        })
        .push(Command::OrbitalAttack {
            star: StarId(9),
            orbit: 2,
            act: crate::bombardment::Act::LandAll,
        })
        .push(Command::TakePart {
            star: StarId(9),
            against: EmpireId(3),
            control: true,
            at: 250,
        })
        .push(Command::BattleOrder {
            star: StarId(9),
            at: 1_234,
            who: Party::TaskForce(TaskForceId(4)),
            order: Order::Move([-5_000, 68_000]),
        })
        .push(Command::BattleOrder {
            star: StarId(9),
            at: 1_235,
            who: Party::Ship(ShipId(7)),
            order: Order::Patrol([1, -2]),
        })
        .push(Command::BattleOrder {
            star: StarId(9),
            at: 1_236,
            who: Party::Planet(3),
            order: Order::Attack(Party::TaskForce(TaskForceId(5))),
        })
        .push(Command::BattleOrder {
            star: StarId(9),
            at: 1_237,
            who: Party::TaskForce(TaskForceId(4)),
            order: Order::Halt,
        })
        .push(Command::BattleOrder {
            star: StarId(9),
            at: 1_238,
            who: Party::TaskForce(TaskForceId(4)),
            order: Order::Retreat,
        })
        .push(Command::Bombard {
            task_force: TaskForceId(4),
            star: StarId(9),
            orbit: 2,
            level: 3,
        })
        .push(Command::RecruitTroops {
            star: StarId(9),
            orbit: 2,
            kind: 3,
            count: 4,
        })
        .push(Command::GarrisonTroops {
            star: StarId(9),
            orbit: 2,
            units: vec![],
            level: 2,
            name: "57 Mobile Division".into(),
        })
        .push(Command::SendMessage {
            to: EmpireId(2),
            kind: 14,
            emphasis: 3,
            justified: true,
        })
        .push(Command::ReplyMessage {
            to: EmpireId(2),
            index: 1,
            status: 4,
            emphasis: 6,
        })
        .push(Command::CallAlly {
            to: EmpireId(2),
            against: EmpireId(3),
            emphasis: 5,
        })
        .push(Command::SenatePropose {
            kind: 3,
            target: EmpireId(2),
        })
        .push(Command::SenateSecond {
            law: true,
            id: 12,
            target: None,
        })
        .push(Command::SenateVote {
            law: false,
            id: 3,
            target: Some(EmpireId(2)),
            vote: crate::senate::vote::FOR,
        })
        .push(Command::SenateBallot {
            candidate: EmpireId(1),
        })
        .push(Command::IgnoreLaw { law: 20, on: true })
        .push(Command::IntelligenceBudget { amount: 120 })
        .push(Command::RecruitSpy { circle: 3 })
        .push(Command::CancelRecruit { index: 1 })
        .push(Command::InsertSpy {
            spy: 2,
            target: EmpireId(1),
        })
        .push(Command::ExtractSpy { spy: 4 })
        .push(Command::RetireSpy { spy: 5 })
        .push(Command::SendExpedition {
            task_force: TaskForceId(3),
        })
        .push(Command::SplitResearch { points: 77 })
        .push(Command::BuildArea {
            star: StarId(5),
            orbit: 3,
            kind: 4,
            at: 1,
        })
        .push(Command::SetBorderPolicy {
            empire: EmpireId(4),
            policy: 2,
        })
        .push(Command::NoteStance {
            empire: EmpireId(4),
            stance: 3,
        })
        .push(Command::FormTaskForce {
            star: StarId(6),
            mission: 6,
            size: 0,
        })
        .push(Command::SetDuty {
            task_force: TaskForceId(2),
            kind: 3,
            target: StarId(7),
            against: None,
        })
        .push(Command::FormTaskForceFor {
            star: StarId(6),
            mission: 1,
            size: 2,
            kind: 5,
            target: StarId(8),
            against: Some(EmpireId(3)),
            route: vec![StarId(7), StarId(8)],
        })
        .push(Command::FormTransport {
            star: StarId(6),
            units: vec![4, 1, 9],
            level: 2,
            kind: 5,
            target: StarId(8),
            against: None,
            route: vec![StarId(8)],
            name: "Übung".into(),
        })
        .push(Command::FormChosenTaskForce {
            star: StarId(6),
            mission: 2,
            size: 1,
            name: "15  Long Squad".into(),
            rings: crate::fleet::Rings {
                core: vec![ShipId(9), ShipId(4)],
                escorts: Vec::new(),
                pickets: vec![ShipId(700)],
            },
            army: None,
        })
        .push(Command::FormChosenTaskForce {
            star: StarId(6),
            mission: 5,
            size: 0,
            name: String::new(),
            rings: crate::fleet::Rings {
                core: vec![ShipId(9)],
                ..Default::default()
            },
            army: Some(Army {
                units: vec![4, 1, 9],
                level: 2,
                name: "Übung".into(),
            }),
        })
        .push(Command::Redesign { mission: 4 })
        .push(Command::ForgetRefits)
        .push(Command::DropOldBuilds)
        .push(Command::ClearDesignBuilds {
            design: 513,
            started: true,
        })
        .push(Command::KeepPosts {
            new: vec![(
                2,
                crate::military_ai::Post {
                    star: StarId(9),
                    orbit: 3,
                    level: 1,
                    want: moo3_core::Fixed::from_int(40),
                    troops: 6,
                    shield: 11,
                },
            )],
            sent: vec![(2, 0, 9)],
        })
        .push(Command::BreakUpForce {
            star: StarId(3),
            orbit: 2,
            force: 1,
        })
        .push(Command::KeepForce {
            star: StarId(3),
            orbit: 2,
            force: 1,
        })
        .push(Command::DisbandTaskForce {
            task_force: TaskForceId(7),
        })
        .push(Command::KeepTaskForce {
            task_force: TaskForceId(8),
        })
        .push(Command::CallBackSettlers {
            task_force: TaskForceId(5),
        })
        .push(Command::ClearDuty {
            task_force: TaskForceId(8),
        })
        .push(Command::ScrapTaskForce {
            task_force: TaskForceId(9),
            on: true,
        })
        .push(Command::ScrapShips {
            ships: vec![ShipId(70_000), ShipId(3)],
            on: true,
        })
        .push(Command::DismissLeader { place: 2 })
        .push(Command::ScrapBuild {
            star: StarId(78),
            orbit: 4,
            queue: 1,
            at: 2,
            on: true,
        })
        .push(Command::FormColonyTaskForce {
            ship: ShipId(12),
            star: None,
            target: None,
            route: Vec::new(),
        })
        .push(Command::FormColonyTaskForce {
            ship: ShipId(13),
            star: Some(StarId(6)),
            target: Some((StarId(300), 4)),
            route: vec![StarId(7), StarId(300)],
        })
        .push(Command::DestroyPlanet {
            task_force: TaskForceId(7),
            star: StarId(300),
            orbit: 4,
        })
        .push(Command::CounterMessage {
            to: EmpireId(4),
            index: 2,
            emphasis: 1,
            asks: vec![Goods::Tech(9)],
        })
        .push(Command::SendOffer {
            to: EmpireId(4),
            kind: 33,
            emphasis: 2,
            gives: vec![
                Goods::Tech(7),
                Goods::Promise {
                    kind: 14,
                    against: Some(EmpireId(5)),
                },
                Goods::Promise {
                    kind: 15,
                    against: None,
                },
            ],
            asks: vec![Goods::Planet {
                star: StarId(12),
                orbit: 3,
            }],
        })
        .push(Command::SettleInSystem {
            ship: ShipId(13),
            orbit: Some(2),
        })
        .push(Command::SettleInSystem {
            ship: ShipId(14),
            orbit: None,
        })
        .push(Command::SetWarFooting { level: 3 })
        .push(Command::BuildBuilding {
            star: StarId(4),
            orbit: 3,
            tech: crate::modifiers::Tag::new("SoilEnrc"),
            at: 1,
        })
        .push(Command::SetSpendingShare {
            star: StarId(4),
            orbit: 3,
            category: 5,
            share: 420,
        })
        .push(Command::PushSpendingShare {
            star: StarId(4),
            orbit: 3,
            category: 1,
            share: 80,
        })
        .push(Command::SetGovernment { government: 6 })
        .push(Command::SetOppression { level: 2 })
        .push(Command::SetSlaveOppression { level: 9 })
        .push(Command::SetEmpireTax { rate: 125 })
        .push(Command::SetSystemTax { rate: 40 })
        .push(Command::SetSpendingPolicy { policy: 2 })
        .push(Command::SetBudgetShare {
            item: 3,
            share: 250,
        })
        .push(Command::MaintenanceBudget { amount: 1040 })
        .push(Command::TributeBudget { amount: 37 })
        .push(Command::TurnTimeUsed { segment: 3 })
        .push(Command::SpySpending {
            row: 1,
            low: -4,
            high: 6,
        })
        .push(Command::SpyFocus { focus: 2 })
        .push(Command::SpyItem { item: 1 })
        .push(Command::SpyOperations { points: 9 })
        .push(Command::SpyRisk {
            target: EmpireId(3),
            risk: 2,
        })
        .push(Command::SetPressFreedom { level: 4 })
        .push(Command::SetZoning { policy: 2 })
        .push(Command::SetForcedLabour { allowed: false })
        .push(Command::FormExpedition {
            star: StarId(5),
            mission: 1,
            size: 2,
        })
        .push(Command::AddCasusBelli {
            toward: EmpireId(2),
            value: -17,
        })
        .push(Command::SetFightTarget {
            empire: Some(EmpireId(3)),
        })
        .push(Command::SetFightTarget { empire: None })
        .push(Command::MarkSmackdown {
            target: EmpireId(4),
        })
        .push(Command::PunishEmpire {
            target: EmpireId(5),
        })
        .push(Command::EndSmackdown {
            target: EmpireId(6),
        })
        .push(Command::AimSmackdown {
            target: EmpireId(7),
            orbit: 3,
            call_off: true,
        })
        .push(Command::SetPlanetClass {
            star: StarId(79),
            orbit: 2,
            which: 1,
            class: 33,
        })
        .push(Command::SetPlanetName {
            star: StarId(79),
            orbit: 2,
            name: "New Terra".into(),
        })
        .push(Command::SetStarName {
            star: StarId(79),
            name: "New Sol".into(),
        })
        .push(Command::SetDevelopmentPlan {
            class: 5,
            slot: 2,
            plan: Some(crate::modifiers::Tag::new("PlanMine")),
        })
        .push(Command::SetDevelopmentPlan {
            class: 1,
            slot: 0,
            plan: None,
        })
        .push(Command::SetResearchGoal {
            tag: Some(crate::modifiers::Tag::new("NearDamg")),
            weight: -53,
        })
        .push(Command::SetResearchGoal {
            tag: None,
            weight: 30,
        })
        .push(Command::SetAutoColonize { on: true })
        .push(Command::SetAutoColonize { on: false })
        .push(Command::SetMigrationTarget {
            star: StarId(77),
            orbit: 3,
            on: true,
        })
        .push(Command::SetColonyTarget {
            star: StarId(300),
            orbit: 4,
            on: true,
        })
        .push(Command::SetOutpostTarget {
            star: StarId(301),
            orbit: 5,
            on: false,
        })
        .push(Command::RemoveBuild {
            star: StarId(78),
            orbit: 4,
            queue: 2,
            at: 1,
        })
        .push(Command::MoveBuild {
            star: StarId(78),
            orbit: 4,
            queue: 1,
            from: 3,
            to: 0,
        })
        .push(Command::SetZone {
            star: StarId(80),
            orbit: 2,
            place: 5,
            action: 0,
            value: 3,
            region: 1,
        })
        .push(Command::SetGift {
            star: StarId(81),
            orbit: 3,
            on: false,
        })
        .push(Command::MarkArea {
            star: StarId(82),
            orbit: 1,
            region: 2,
            slot: 1,
            on: true,
        })
        .push(Command::MarkBuilding {
            star: StarId(82),
            orbit: 1,
            region: 2,
            slot: 0xff,
            id: crate::modifiers::Tag::new("SoilEnrc"),
            on: true,
        })
        .push(Command::ReplaceArea {
            star: StarId(83),
            orbit: 6,
            region: 0,
            slot: 0,
            kind: 4,
        })
        .push(Command::SetViceroy {
            star: StarId(84),
            orbit: 2,
            on: false,
        })
        .push(Command::SetPlanetTax {
            star: StarId(85),
            orbit: 4,
            rate: 615,
        })
        .push(Command::SetRepeat {
            star: StarId(86),
            orbit: 1,
            on: true,
        })
        .push(Command::AskMoney {
            star: StarId(79),
            orbit: 5,
            amount: 978,
        });
        b
    }

    #[test]
    fn round_trips() {
        let b = sample();
        assert_eq!(CommandBuffer::decode(&b.encode()), Ok(b));
        let sys = CommandBuffer::new(Issuer::System, 0);
        assert_eq!(CommandBuffer::decode(&sys.encode()), Ok(sys));
    }

    #[test]
    fn encoding_is_pinned() {
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(1)), 2);
        b.push(Command::Resign);
        assert_eq!(b.encode(), [1, 1, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 3, 0]);
    }

    #[test]
    fn a_force_without_a_name_reads_as_older_saves_wrote_it() {
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(1)), 2);
        b.push(Command::GarrisonTroops {
            star: StarId(9),
            orbit: 2,
            units: vec![],
            level: 1,
            name: String::new(),
        });
        let bytes = b.encode();
        // The tag, star, orbit, no units and the level, and nothing after.
        assert_eq!(bytes[14..], [14, 0, 9, 0, 0, 0, 2, 0, 0, 0, 0, 1]);
        assert_eq!(CommandBuffer::decode(&bytes), Ok(b));
    }

    #[test]
    fn rejects_damaged_buffers() {
        let bytes = sample().encode();
        for cut in 0..bytes.len() {
            assert!(
                CommandBuffer::decode(&bytes[..cut]).is_err(),
                "cut at {cut}"
            );
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(CommandBuffer::decode(&extra).is_err());
        let mut bad_tag = CommandBuffer::new(Issuer::System, 0).encode();
        bad_tag[6] = 1; // count = 1
        bad_tag.extend([250, 0]);
        let e = CommandBuffer::decode(&bad_tag).unwrap_err();
        assert!(e.message.contains("unknown command tag 250"), "{e}");
        // A huge count must not allocate.
        let mut huge = CommandBuffer::new(Issuer::System, 0).encode();
        huge[6..10].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(CommandBuffer::decode(&huge).is_err());
    }
}
