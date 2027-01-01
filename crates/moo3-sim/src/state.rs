//! Top-level game state and the turn pipeline (plan item 3.2).
//!
//! A turn is a pure function of the state and every issuer's orders:
//! `advance` runs a fixed list of [`Phase`]s in the original game's order
//! (`docs/reverse-engineering/turn-and-multiplayer.md`) and ends with a
//! [`StateHash`] that every machine in a multiplayer game compares.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6777c0: Empire slot 78: the empire's update after the orders.
// - 0x4ac3c0: Turn step 2: computer empires give their orders.
// - 0x4c4ce0: The AI runs the same way while a player is waited for.
// - 0x61ce10: Runs an order: finds its target, hands it over, logs it on the alternate path.
// - 0x4ae660: Reseeds from the three saved seeds and refills the 3,072-byte random table; the port
//   starts the turn's shared dice and the other seeded streams instead (turn-and-multiplayer.md).
// - 0x4d21f0: Turn step 6: five empire phases (tEmpire slots 0x4f4 to 0x504), each over all 32
//   empires before the next.
// - 0x4d2390: The turn state machine: one step a frame, through orders, empire phases, battles,
//   ground combat, ageing and the autosave. The port runs the same order in State::advance.
// - 0x68fea0: Resolves a 32-bit object id and returns nothing if the object's id changed, so a stale
//   order fails; the port's orders name their target and are rejected when it is gone.
// - 0x46b180: Which side of a battle a person commands.
// - 0x676a60: Empire slot 239: order 76 with 1 on a reserve ship (Command::ScrapShips).
// - 0x676b50: Empire slot 240: order 76 with 0 on a reserve ship (Command::ScrapShips).

use moo3_core::{stable_hash, EmpireId, Fixed, GameRng, StableHash, StateHasher};

use crate::ai;
use crate::battle_orders::{Given, Order};
use crate::command::{Command, CommandBuffer, Issuer};
use crate::empire::{Controller, Empire, EmpireSetup, MAX_NAME_CHARS, MAX_PLAYERS, NEW_ORIONS};
use crate::galaxy::{Galaxy, GalaxyConfig};
use crate::government::TaxRates;
use crate::homeworld::RaceRules;
use crate::reports::{Step, Steps};
use crate::targets::List;
use std::sync::Arc;

/// Keys for [`GameRng::stream`], one per subsystem, so their random
/// numbers never interfere. Never renumber these.
pub mod streams {
    pub const GALAXY: u64 = 1;
    pub const AI: u64 = 2;
    pub const COMBAT: u64 = 3;
    pub const ECONOMY: u64 = 4;
    pub const GROUND: u64 = 5;
    pub const BOMBARD: u64 = 6;
    pub const DIPLOMACY: u64 = 7;
    pub const SPIES: u64 = 8;
    pub const EVENTS: u64 = 9;
    pub const ANTARANS: u64 = 10;
    pub const BREAKAWAY: u64 = 11;
    /// The turn's shared dice ([`GameState::take_dice`]).
    pub const SHARED: u64 = 12;
}

/// The steps of a turn, in the order they run. Mirrors the original's
/// `tGameStateProcessGameTurn` steps 5 to 14; the waits between them in the
/// original are network barriers, which live in the multiplayer layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    /// AI empires choose orders from the start-of-turn state, then every
    /// buffer is applied: system first, then by empire slot.
    ApplyOrders,
    /// Five passes over all empires (the original's AI/empire phases and
    /// espionage), each pass finished for every empire before the next.
    EmpirePhases,
    /// Pair up empires at war in the same system.
    FindBattles,
    /// Fleet updates, then space combat.
    SpaceCombat,
    Bombardment,
    GroundCombat,
    /// "Aging the galaxy": production, growth, research, then eliminations.
    AgeGalaxy,
}

impl Phase {
    pub const ALL: [Phase; 7] = [
        Phase::ApplyOrders,
        Phase::EmpirePhases,
        Phase::FindBattles,
        Phase::SpaceCombat,
        Phase::Bombardment,
        Phase::GroundCombat,
        Phase::AgeGalaxy,
    ];
}

/// Why a command or a whole buffer was not applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// The buffer is for a different turn.
    WrongTurn { expected: u32, got: u32 },
    /// A second buffer from an issuer that already sent one this turn.
    DuplicateBuffer,
    /// The issuing empire does not exist or is out of the game.
    NoSuchIssuer,
    /// An AI-controlled empire sent orders; the AI decides for it.
    IssuerIsAi,
    /// Only the system may issue this command.
    NotAllowed,
    /// The command names an empire that does not exist.
    NoSuchEmpire(EmpireId),
    /// The command's values break the rules.
    Invalid(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub issuer: Issuer,
    /// Index into the buffer's commands; `None` when the whole buffer was
    /// refused.
    pub command: Option<usize>,
    pub reason: Rejection,
}

/// The subsystem parts of [`StateHash`], in hash order. The network layer
/// decodes part names against this list.
pub const HASH_PARTS: [&str; 13] = [
    "header",
    "galaxy",
    "empires",
    "fleets",
    "fog",
    "leaders",
    "ground",
    "diplomacy",
    "senate",
    "spies",
    "events",
    "antarans",
    "victory",
];

/// Hash of the whole game state plus one per subsystem and one per empire,
/// so a desync report can say where two machines diverged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateHash {
    /// Covers the parts, which cover everything (the empires through the
    /// `empires` part).
    pub full: u64,
    pub parts: Vec<(&'static str, u64)>,
    /// Each empire's own hash, in slot order.
    pub empires: Vec<u64>,
    /// Random numbers drawn in the last turn (also in the `header` part).
    pub draws: u64,
}

/// What happened during one turn, for logs, frontends and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnReport {
    /// The turn number after the turn ran.
    pub turn: u32,
    pub phases: Vec<Phase>,
    /// Commands applied, per issuer, in application order.
    pub applied: Vec<(Issuer, Command)>,
    pub rejected: Vec<Rejected>,
    /// The space battles fought, in the order fought.
    pub battles: Vec<crate::battle::BattleRecord>,
    /// The space battles with a person in them, as the combat scheduler
    /// shows them: each side's missions and what came of them.
    pub schedule: Vec<crate::battle_missions::Scheduled>,
    /// The planets people attacked from orbit after winning their way
    /// there, as the bombardment phase shows them.
    pub attacks: Vec<crate::bombardment::Attack>,
    /// The ground battles fought, in the order fought.
    pub ground: Vec<crate::ground::GroundRecord>,
    /// The situation reports of the turn that opens, in the order raised.
    /// Those a game opens with are in [`GameState::reports`] until its
    /// first turn is played.
    pub reports: Vec<crate::reports::Report>,
    /// The full-screen movies the turn set, in the order set: an
    /// empire's last one is the one it sees at the end of the turn
    /// (`tGameStateProcessGameTurn` slot 5's last stage plays
    /// [`TURN_MOVIES`] at game `+0xf4`, when movies are on).
    pub movies: Vec<(EmpireId, u8)>,
    pub hash: StateHash,
}

/// The movies a turn can end with, by the number in
/// [`TurnReport::movies`] (table `0x900fe8`): the senate convenes for an
/// election (`0x5c24a0`, for each empire with a seat), then the five
/// Antaran X artifacts' (`0x464ac0`).
pub const TURN_MOVIES: [&str; 6] = [
    "senate_election.bik",
    "first_x_.bik",
    "second_x_.bik",
    "third_x_.bik",
    "fourth_x_.bik",
    "fifth_x_.bik",
];

impl TurnReport {
    /// The movie `empire` sees at the end of the turn: the last one set.
    pub fn movie(&self, empire: EmpireId) -> Option<&'static str> {
        self.movies
            .iter()
            .rev()
            .find(|m| m.0 == empire)
            .and_then(|m| TURN_MOVIES.get(usize::from(m.1)).copied())
    }
}

/// Parts of the turn a test may leave out, after the original's developer
/// preferences `enableSpaceCombat` and `enableGroundCombat` (turn steps at
/// `0x4d2020` and `0x4d2080`, which then do nothing). Enemies share a star in
/// peace; landed troops wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Skip {
    pub space_battles: bool,
    pub ground_battles: bool,
}

/// Rules of earlier builds that a turn can still be played by. A saved game
/// is its orders, played again on load, so a turn from before a rule changed
/// comes out as it did only by the rule of its day. The default is today's
/// rules, by which every new turn is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PastRules {
    /// Migrants leave system by system in star order, as until network
    /// protocol 22, not in the order the empire gained its systems.
    pub migration_by_star: bool,
    /// Without the rules of plan rows 9.95, 9.97 and 9.98: a lost region
    /// keeps its seats of government, and so does a system's old main
    /// planet; a dead empire's regions stay its own; a killed project is
    /// not rolled again; and a planet with money for its clean-up alone
    /// still splits it.
    pub before_lost_seats: bool,
    /// A senate bill no one seconded lapses on the turn an election is
    /// counted too, as until network protocol 26.
    pub bills_lapse_in_elections: bool,
    /// The places of the areas queued on a planet that leaves its owner stay
    /// queued, as until network protocol 28.
    pub lost_queue_keeps_places: bool,
    /// The orbitals at a planet that leaves its owner stay the old owner's,
    /// and a planet taken in a ground battle keeps its queues, as until
    /// network protocol 30.
    pub before_lost_orbitals: bool,
    /// Nobody stays listed at a star for people settled over
    /// ([`crate::system::OldClaim`]), and CLEAR AI ORDERS leaves an order to
    /// settle a planet, as until 7d02dc3 (#563). That and the two rules below
    /// changed while the network protocol stayed at 22.
    pub before_old_claims: bool,
    /// A gift costs the giver's casus belli, a planet given keeps the worth
    /// it was sent with, and only a star with a planet of the taker's counts
    /// as near, as until 3eb3667 (#558).
    pub gifts_cost_giver: bool,
    /// New ground units train twice on the turn they are made, as they join
    /// the pool and again with it, as until 7297120 (#557). The rules
    /// before that are those of 40ec0b2 (#553), the oldest kept.
    pub recruits_train_twice: bool,
    /// An empire that is a person's again by [`Command::SetController`] goes
    /// that turn without its advisers, as until network protocol 33.
    pub back_without_advisers: bool,
    /// The orders for taxes and spending an empire's AI keeps age as the next
    /// turn is played, so a tax order holds the viceroy a turn too long, and
    /// those in one of the original's saves are not read
    /// ([`GameState::from_original_by`]), as until network protocol 34.
    pub before_kept_orders: bool,
    /// On a planet nobody owns, the `MaxPop` and `MnMaxPop` technologies of
    /// the empire that holds a region count in the planet's own figure of its
    /// limit, not in the moons' shares alone, as until network protocol 35.
    pub holders_limits_whole: bool,
    /// Who an empire sees goes by star lanes alone, not wormholes, by who
    /// owns what as the turn ends, and is never forgotten, as until network
    /// protocol 37.
    pub contact_by_lanes: bool,
    /// A governor judges a farm or mine it may scrap by an estimate that
    /// leaves out the planet's infrastructure, not by what the area made on
    /// its last turn, as until network protocol 38.
    pub scraps_by_estimate: bool,
    /// A gift is done once it is read, and nobody can answer it, as until
    /// network protocol 40.
    pub gifts_take_no_answer: bool,
    /// A battle does not start the count of a war's quiet turns again, so a
    /// war can lapse while it is fought, as until network protocol 41.
    pub battles_let_wars_lapse: bool,
    /// A planet taken in a ground battle has the unrest of its regions rolled
    /// that same turn, tells its new owner of it, and is lost at once when
    /// nobody lives there, as until network protocol 42.
    pub fallen_settle_at_once: bool,
    /// All empires of one race are one people: a planet that breaks away can
    /// join any of them, and one that founds an empire is of its old
    /// owner's race whoever lives there, as until network protocol 44.
    pub peoples_by_race: bool,
    /// A game begun from one of the original's saves forgets which stances
    /// the computers' militaries had seen; a small chance to relax or harden
    /// a border policy never comes up; and `Increase Sanctions to Embargo`
    /// has its own row's modifiers, not `Impose Embargo`'s. The New Orions
    /// answer every proposal, and members of the senate those of an empire it
    /// isolates. No spy office weighs the risk of an empire on the turn they
    /// meet. As until network protocol 45.
    pub before_seen_stances: bool,
    /// A new game has the people's starting task forces from the first, so
    /// that their first turn's ledger has the ships at what they cost in
    /// service, as until network protocol 45. This is about the start of a
    /// game ([`GameState::with_empires_by`]), not a turn.
    pub starts_in_task_forces: bool,
    /// What a planet's moons add to its mines and farms goes by its owner's
    /// race, not by the people most of it is; and what clearing its specials
    /// will cost, as the figures kept at the end of a turn have it, counts
    /// taxes that are not there yet; and the finance adviser leaves last
    /// turn's spy money out of the spending its military's band goes by; and a
    /// computer empire's war footing, and all it orders after it, goes by the
    /// border policies of the turn before; and the finance adviser goes
    /// through a system's planets by orbit, not as they were gained. As until
    /// network protocol 47.
    pub before_prompt_footing: bool,
    /// Troops aboard ships lost in a space battle are lost with them at once,
    /// not as the turn ends, and a force that leaves empty can still land,
    /// as until network protocol 48.
    pub troops_die_with_ships: bool,
    /// As until network protocol 49: a computer empire defends its systems
    /// against all that is on its way as if it were there, and takes only
    /// task forces at a star for that, none on a lane; which planet an
    /// assault aims at is drawn with the game's dice, over the planets by
    /// orbit; and a ground battle's collateral damage from a side goes by
    /// the shots fired at it.
    pub older_landings: bool,
    /// How good a region is for a farm or a mine goes by the planet's owner's
    /// race, not by the people who live there, as until network protocol 50.
    pub owners_judge_sites: bool,
    /// A planet that goes from one empire to another without a ground battle
    /// (given, exchanged or broken away) is marked conquered, with this turn
    /// as the one it was taken in, as until network protocol 52.
    pub gifts_count_as_conquests: bool,
    /// A planet's militia fight with its owner's equipment, not with the
    /// attacker's, as until network protocol 53.
    pub militia_bear_own_arms: bool,
    /// A task force with an order that loses its last colony or outpost ship,
    /// or its last transport, in a space battle goes on with what is left; and
    /// it is a person's task forces that end so by sabotage, not those with an
    /// order, and their troops are lost. As until network protocol 55.
    pub spent_forces_go_on: bool,
    /// In a space battle every gun fires as soon as it is ready, at anything
    /// in range; planets without a weapon are targets; and orbitals and
    /// system ships chase the enemy one by one, as until network protocol
    /// 56. Not the switch for firing at recharge
    /// ([`crate::battle::tactics::Firing`]), which leaves the rest as it is.
    pub guns_fire_when_ready: bool,
    /// Nobody works on a new game's homeworlds before their first turn, so
    /// that turn's colony factor is 1, and the New Orions' home has every
    /// building their technologies allow, as until network protocol 57. This is
    /// about the start of a game ([`GameState::with_empires_by`]), not a turn.
    pub starts_unstaffed: bool,
    /// In a space battle missiles and fighters are sent only at task forces,
    /// orbitals and planets, never at incoming missiles and fighters, as
    /// until network protocol 58.
    pub launches_spare_incoming: bool,
    /// A war that lapses leaves its declaration held, so it still shows as a
    /// war and the two can hold no treaty or trade agreement, as until network
    /// protocol 59.
    pub ended_wars_stay_declared: bool,
    /// A game begun from one of the original's saves plays its first turn
    /// without what its empires' governments, war footings and entourages do to them
    /// ([`GameState::from_original_by`]), as until network protocol 60.
    pub loads_without_effects: bool,
    /// Random events are rolled for dead empires too, and strike them, as
    /// until network protocol 61.
    pub events_strike_the_dead: bool,
    /// In a space battle only task forces of missile ships and carriers keep
    /// under cover, while scouts, transports, colony and outpost ships go for
    /// the enemy; everyone starts facing the star; and every enemy is seen,
    /// as until network protocol 62.
    pub scouts_attack: bool,
    /// The regions' unrest is rolled before their planets work, so a region
    /// works at once in the state it comes to, not from the next turn, and
    /// hunger counts from the turn before; and a planet that breaks away or
    /// is given keeps the unrest its regions had, and does not settle at
    /// Unrest2. As until network protocol 63. The start of a game
    /// ([`GameState::with_empires_by`]) goes by it too.
    pub unrest_before_work: bool,
    /// Every hit in a space battle does all the damage its weapon can;
    /// fighters fight the fighters and missiles they were sent at first,
    /// and fire at their recharge from 2550; and a battle ends with a side's
    /// last ship or planet, not at a look. As until network protocol 64.
    pub before_wings: bool,
    /// Growth leaves a region with any people at all, not only with 0.0008
    /// or more ([`crate::migration::add`]); and when a region is weighed for
    /// settlers, an empty one counts its planet's moons, and one settled
    /// earlier that turn goes by its new people's limit
    /// ([`crate::system::Region::remembered`]). As until network protocol 65.
    /// The start of a game ([`GameState::with_empires_by`]) goes by it too.
    pub crumbs_stay: bool,
    /// In a space battle a planet's system ships line up before the task
    /// forces, in the middle of their side, and not after them. As until network
    /// protocol 66.
    pub system_ships_first: bool,
    /// In a space battle everyone picks something to fire at from the first
    /// moment, and at once after an order, as until network protocol 67.
    pub fires_at_first_look: bool,
    /// The planets spend their budgets and finish what they build after the
    /// turn's battles, so what is finished this turn is not in them. As until
    /// network protocol 68.
    pub spends_after_battles: bool,
    /// In a space battle every shot, missile and fighter picks among what
    /// the ones before it in the same volley have left, so none is spent on a
    /// ship already lost, and nobody shoots better or worse for how many are
    /// after it. As until network protocol 69.
    pub before_volleys: bool,
    /// Task forces marked to disband or be scrapped, and ground forces marked
    /// to break up, end after the turn's battles, so they fight once more. As
    /// until network protocol 70.
    pub disbands_after_battles: bool,
    /// The fighters of a battle somebody watches or leads fly straight at one
    /// enemy, through planets. As until network protocol 71.
    pub fighters_fly_straight: bool,
    /// Task forces that hide in a battle do so behind the enemy's armed planet
    /// too, and above all. As until network protocol 72.
    pub hides_behind_any_planet: bool,
    /// A ship's guns fire as often as their `WeaponsTable` rows say, whatever
    /// their mounts and modifications, and all of a task force's as soon as
    /// the longest one reaches the target; nobody turns to far missiles or
    /// fighters; and enemies stay in sight for the first ten seconds or so. As
    /// until network protocol 72.
    pub before_reaches: bool,
    /// Migrants do not go through wormholes, nor through a system where their
    /// empire has only people on a planet nobody owns or had a planet once,
    /// and such a system is nobody's to others. As until network protocol 73.
    pub migrants_stop_at_old_systems: bool,
    /// The New Orions keep every ship they have in reserve, however many
    /// ([`crate::military_ai::spare_reserves`]). As until network protocol
    /// 74.
    pub orions_keep_all: bool,
    /// A battle stops the moment it is decided or its time is up, not ten
    /// seconds later ([`crate::battle::CLOSING`]), and time that runs out leaves
    /// the win to a side that is alone. As until network protocol 76.
    pub battles_stop_when_decided: bool,
    /// The moons of a battle's planet keep no lookout for the side that has
    /// it, what a side has launched looks only for ships and orbitals, and the
    /// moons after the first stand by their place in the planet's list, one
    /// too near, not by their own slot
    /// ([`crate::system::Planet::moon_slots`]). As until network protocol 77.
    pub moons_keep_no_lookout: bool,
    /// The planets of a battle face +y, not the way everyone starts out
    /// facing, so those sent at one go to another side of it. As until network
    /// protocol 78.
    pub planets_face_north: bool,
    /// Task forces turn in an arc as a battle starts, keep the first place they
    /// are given at an enemy, and go round nothing but planets on the way
    /// there. As until network protocol 79.
    pub forces_keep_places: bool,
    /// A game begun from one of the original's saves gives every empire its
    /// race's own picks, also one changed with CUSTOMIZE
    /// ([`GameState::from_original_by`]), as until network protocol 80. This is
    /// about the start of a game, not a turn.
    pub loads_without_picks: bool,
    /// The growth spill's question how full a region is, which every region is
    /// asked, leaves nothing in an empty one: settled by the spill that turn, it
    /// goes by its new people's limit at once
    /// ([`crate::system::Region::remembered`]). As until network protocol 81.
    /// The start of a game ([`GameState::with_empires_by`]) goes by it too.
    pub spills_forget: bool,
    /// A game begun from one of the original's saves takes the slot of a found
    /// ruin's finder for an empire of the port's
    /// ([`GameState::from_original_by`]), so that computer empires get nothing
    /// from theirs, as until network protocol 83. This is about the start of a
    /// game, not a turn.
    pub loads_ruins_by_slot: bool,
    /// In a watched or led battle the way of a fighter wing whose end is
    /// a cell off is that cell twice, and task forces stand in the way
    /// where they are themselves, as until network protocol 84. It starts
    /// with what its list held before ([`crate::battle_ways::Field`]), and
    /// they stand where their ships are, a second behind.
    pub ways_without_leftovers: bool,
    /// A task force that gets away from a battle takes the fighters it has out
    /// with it, and has no part in the bombardment and landings after a battle
    /// its side won ([`crate::bombardment`]). As until network protocol 85.
    pub retreats_take_all: bool,
    /// In a space battle those on cover orders go straight to where they hide,
    /// which is not always where the original has it, and ways go round task
    /// forces where they are themselves, the first ones too. As until network
    /// protocol 86.
    pub covers_apart: bool,
    /// Empires see along every lane with one end explored and at every star
    /// their scan gets to, by how things stand when they are asked and not
    /// when the turn ended ([`crate::sight`]). As until network protocol 87.
    pub sees_unexplored_lanes: bool,
    /// A planet won in a ground battle is the winner's from the battle on,
    /// not from the turn's ownership check ([`GameState::revolts`]), and an
    /// invader's hold on its first region does not put that check off. A region
    /// of an owned planet left empty is the owner's again, whoever holds it. An
    /// empire that lost its capital is without one until the ground battles
    /// of the turn after. As until network protocol 88.
    pub conquests_in_battle: bool,
    /// A new galaxy's black holes, neutron stars and wormholes are counted by
    /// cutting `stars / b + d12` to a whole number, not by the original's
    /// rounding up ([`crate::Galaxy::generate`]). About the start of a game.
    /// As until network protocol 91.
    pub cuts_star_specials: bool,
    /// Under auto-run the player's empire gets `DifficultyModifiers` as a
    /// computer player's does: it has no [`crate::Empire::auto_run`]. About the
    /// start of a game. As until network protocol 92.
    pub auto_run_gets_bonus: bool,
    /// What a planet's own list adds to `MaxPop`, as its caves do, counts in
    /// its moons' shares of the limit too, not in its own figure alone
    /// ([`crate::RaceRules::moons_share_specials`]). As until network
    /// protocol 93. The start of a game ([`GameState::with_empires_by`])
    /// goes by it too.
    pub moons_share_specials: bool,
    /// Each task force of the New Orions' strike bombards its planet by
    /// itself, not the side once with all it has
    /// ([`crate::ground::bombard_planets`]). As until network protocol 93.
    pub strikes_apart: bool,
    /// The missile racks a ship fired empty in the battle count in what it
    /// bombards with after it ([`crate::ground::bombard_power`]). As until
    /// network protocol 93.
    pub empty_racks_bombard: bool,
    /// A splinter colony of the finder's own people makes the planet the
    /// finder's as it is found, untold, not at the next ownership check
    /// ([`crate::specials::splinter`]). The start of a game
    /// ([`GameState::with_empires_by`]) goes by it too. As until network
    /// protocol 95.
    pub splinters_join_at_once: bool,
    /// Two allies at a star with an enemy fight it twice, in a battle of each
    /// with the other's help, not once together ([`crate::battle::find_battles`]).
    /// As until network protocol 96.
    pub allies_battle_apart: bool,
    /// The count of turns since a planet was struck ([`crate::classes::Standing::struck`])
    /// runs down on planets nobody owns too, so migrants settle one again a few
    /// turns after a bombardment emptied it, not only on an empire's planets. As
    /// until network protocol 97.
    pub nobodys_planets_calm: bool,
    /// A task force that got away from a battle still keeps other empires'
    /// colony ships from landing at the star it fought at, that turn. As
    /// until network protocol 97.
    pub retreated_keep_away: bool,
    /// A star's later battles are planned only once those before them are
    /// over, and a task force that got away from one fights in the next
    /// ([`crate::battle::fight_scheduled_battles`]). As until network
    /// protocol 98.
    pub later_battles_anew: bool,
    /// The computer choosing a battle's mission and planet counts every orbital
    /// ship at the star as strength of its owner's side, not each only for the
    /// planet it is at, and goes by the planets' worth as the battle starts, not
    /// as their last turn left it ([`crate::battle_missions::strength`],
    /// [`crate::classes::Standing::worth`]). As until network protocol 100.
    pub stations_guard_all: bool,
    /// The spending split of a planet with shares a person set counts their
    /// clean-up on top of their money, not out of it
    /// ([`crate::spending_ai::asked_shares`]). As until network protocol 105.
    pub asked_clean_up_on_top: bool,
    /// A battle is found between any two hostile empires at a star, ships or
    /// not, the lower id first ([`crate::battle::find_battles`]); ships away on
    /// an Antaran expedition fight in it; and orbital ships count for a
    /// side's fleet, not for the defences of their planet
    /// ([`crate::military_ai::planet_defences`]); and a side that never met
    /// the other draws whether to hold back with plain weights, not squared
    /// ones. As until network protocol 106.
    pub older_scheduler_rows: bool,
    /// A game loaded from one of the original's saves takes the buildings
    /// destroyed in the turn before it for standing ones. As until network
    /// protocol 106.
    pub loads_destroyed_buildings: bool,
    /// An empire's system ships take no part in the bombardment of a planet its
    /// side won ([`crate::bombardment::phase`]): only task forces do. As until
    /// network protocol 107.
    pub system_ships_hold_fire: bool,
    /// An order given in one of a star's battles counts in every battle its
    /// empire has there that turn, not in that one alone
    /// ([`crate::battle_orders::Given::against`]). As until network protocol
    /// 108.
    pub orders_in_every_battle: bool,
    /// Warships away on an Antaran expedition still guard the system they left
    /// against piracy ([`crate::piracy::piracy`]). As until network protocol 110.
    pub expeditions_guard: bool,
    /// The New Orions' strike bombards only at the star it was sent to, whoever
    /// won there, and goes for the first planet of its empire there
    /// ([`crate::military_ai::smackdown_arrival`]); not the planet of any
    /// battle it won ([`crate::bombardment::phase`]). As until network
    /// protocol 111.
    pub strikes_at_target_only: bool,
    /// An order in a battle counts only for its giver's own ships, not for
    /// those of an ally on their side ([`crate::battle_orders::Given`]). As
    /// until network protocol 113.
    pub allies_take_no_orders: bool,
    /// A new game's homes are in none of their owners' sets of stars, so no
    /// computer empire attacks one ([`crate::frontier::new_homes`]). About the
    /// start of a game. As until network protocol 114.
    pub homes_unmarked: bool,
    /// Computer empires offer and ask only for technologies in an exchange, never
    /// for planets or promises ([`crate::exchange::exchange`]), and weigh one by
    /// all that its giver knows, not by those the taker lacks. As until network
    /// protocol 114.
    pub technologies_only_traded: bool,
    /// What is destroyed on a planet is gone at once: its governor orders it
    /// again the next turn, not a turn later, and takes its area's room for
    /// free ([`crate::planet_buildings::Ruin`]). As until network protocol 115.
    pub ruins_go_at_once: bool,
    /// A side in a battle first decides whether to break off five seconds in,
    /// and leaves the fighters in flight out of what each side can do
    /// ([`crate::battle::retreat_chance`]). As until network protocol 115.
    pub retreats_by_ships: bool,
    /// The New Orions send warships out to explore, look for planets to
    /// settle and send Antaran expeditions as the other computer empires do
    /// ([`crate::ai`], [`crate::military_ai::expedition`]). As until network
    /// protocol 117.
    pub orions_explore: bool,
    /// Computer empires send no scout to an unexplored star across a
    /// wormhole ([`crate::ai`]). As until network protocol 117.
    pub wormholes_unscouted: bool,
    /// An empire's budget, the count of turns until its treasury runs dry and
    /// what others offer it go by the gross product of the planets it holds
    /// now, not by what those of its last turn made
    /// ([`crate::empire::Ledger::gross_product`]). As until network
    /// protocol 118.
    pub budgets_by_held_planets: bool,
    /// The empire of the game's own player under auto-run is like any computer
    /// player's: the missions in its battles are not paired, so none is called
    /// off, and it is told of none at a planet; and computer empires attack it
    /// no more readily at the higher difficulties
    /// (`GameState::plays_as_person`). As until network protocol 119.
    pub auto_run_battles_unpaired: bool,
    /// A task force whose last ship was lost in this turn's battle still keeps
    /// colony and outpost ships from landing at its star that turn
    /// ([`crate::colonize::land_colonies`]). As until network protocol 122.
    pub lost_keep_away: bool,
    /// Whether farms can work in a region goes by the planet's owner's race,
    /// not by the people who live there: no farm is queued, and a queued one
    /// is dropped, where only the latter could farm
    /// ([`crate::improvements::RegionFacts::farms`]). As until network
    /// protocol 122.
    pub owners_farm: bool,
    /// A colony ship that lands this turn still blockades the systems at its
    /// star that turn, also those of empires after its owner
    /// ([`crate::blockade::lifted`]). As until network protocol 122.
    pub landed_blockade: bool,
    /// To the worth of a planet a colony ship picks, a star is inside an
    /// empire as soon as the empire knows its lanes, though they need not
    /// lead only to its own systems ([`crate::frontier::inside`]). As until
    /// network protocol 122.
    pub known_is_inside: bool,
    /// A person's border policies stay as they are when a stance changes, so
    /// their fleets go by a defensive front with a partner and in a war alike
    /// ([`crate::ai`], `stance_policies`). As until network protocol 124.
    pub person_keeps_policies: bool,
    /// Whether an empire may settle before the original's turn 9 goes by the
    /// map as it stands, not by what its last turn found, so its first colony
    /// ships leave a turn sooner ([`crate::ai::may_settle`]). As until network
    /// protocol 125.
    pub settles_by_map: bool,
    /// Another empire's colony at a neighbouring star the empire has not
    /// explored does not make a planet worth less to its colony ships
    /// ([`crate::settling::Map::report`]). As until network protocol 125.
    pub unexplored_uncounted: bool,
    /// A colony ship picks its planet by what each is worth to the empire's own
    /// people, whoever is aboard ([`crate::fleet::Ship::people`]). As until
    /// network protocol 125.
    pub settlers_unasked: bool,
    /// Assassins and the random event that strikes a leader find none
    /// ([`crate::leaders::struck`]), and spies hold up or destroy ships and
    /// ground units, as many as the row's number times the dagger
    /// ([`crate::spies`], `with_dagger`). As until network protocol 126.
    pub leaders_untouched: bool,
    /// A game begun from a save of the original forgets what the diplomatic
    /// messages in it give, ask for and counter with
    /// ([`crate::original::relations`]), so a planet given the turn before
    /// never changes hands. As until network protocol 129.
    pub loads_without_items: bool,
    /// The fractions in the table of the spies' rolls are cut, where the
    /// original takes -1.5 for -15 ([`crate::spies`], `Dice::modifier`), and a
    /// game begun from a save of the original has no edge of one spy office
    /// over another until its first turn is over ([`crate::original::spies`]).
    /// As until network protocol 130.
    pub spy_fractions_cut: bool,
    /// Three tables are read as their files have them, not as the original
    /// reads them ([`crate::RaceRules::read_tables`]). The start of a game
    /// ([`GameState::with_empires_by`]) goes by it too. As until network
    /// protocol 131.
    pub tables_by_file: bool,
    /// An entourage leader who dies takes its effects along before the
    /// planets work that turn, and a new one's count while the next turn is
    /// open. As until network protocol 132.
    pub leaders_go_at_once: bool,
    /// Task forces explore after people have migrated and settled their
    /// planets, so people a scout finds are a colony only a turn later. As
    /// until network protocol 134.
    pub explores_after_settling: bool,
    /// Every empire researches the Antaran field, which takes about half of
    /// the Energy school's points ([`crate::research::ResearchRules::opens`]).
    /// As until network protocol 135.
    pub antaran_field_opens: bool,
    /// The computer's and the viceroy's spending goes by the owner's race for
    /// how much a planet's terraforming wants, not by the people with the most
    /// there, and cuts the cost of a step of it. As until network protocol 136.
    pub terraforms_for_owner: bool,
    /// As until network protocol 136, the research of regions an empire's
    /// systems list besides its planets ([`crate::system::OldClaim`], and its
    /// regions on planets nobody owns) did not count for the budget's
    /// additional research.
    pub listed_regions_idle: bool,
    /// As until network protocol 137, spaceports did not trade through
    /// wormholes ([`crate::spaceports`]).
    pub wormholes_untraded: bool,
    /// As until network protocol 138, those on cover orders in a space battle
    /// aimed at a task force before any planet, and chose before anybody had
    /// looked who is in sight ([`crate::battle`]): carriers far off picked a
    /// fleet that was out of sight a moment later, and launched at nobody for
    /// five seconds.
    pub covers_before_looks: bool,
    /// A government, military or recreation area destroyed since its planet's
    /// last turn gives nothing any more as the empires' areas are counted, and
    /// neither does a seat of government
    /// ([`crate::planet_buildings::with_fallen`]). As until network protocol
    /// 139.
    pub fallen_areas_idle: bool,
    /// The government areas are counted once more after the planets' turns, by
    /// who worked in this turn and not in the one before, and the regions keep
    /// the infrastructure of that. As until network protocol 139.
    pub areas_counted_again: bool,
    /// How hard a planet with a government area works goes by its people after
    /// the battles, not by those it had as its budget was spent. As until network
    /// protocol 139.
    pub factors_after_battles: bool,
    /// Every task force of the winning side at a star bombards the planet won
    /// there, counts its troops and lands them, not only the ten or fewer that
    /// were in the battle ([`crate::bombardment::phase`]). As until network
    /// protocol 140.
    pub idle_fleets_bombard: bool,
    /// Ships leave the reserve for a new task force in the order they stand in,
    /// not the fastest first ([`crate::fleet::ShipOrder`]). As until network
    /// protocol 142.
    pub ships_as_listed: bool,
    /// A computer empire keeps each troop transport whose own star is under
    /// attack, not all or none by the star of the last group of free task forces,
    /// and draws no target for a group all sent to defend. As until network
    /// protocol 145.
    pub transports_by_own_star: bool,
    /// In a game of version 1.3 the senate's laws do nothing, as in the
    /// original. As until network protocol 146.
    pub laws_do_nothing: bool,
    /// In a game of 1.3 tribute adds up and only the payer's money moves, as
    /// in the original's ([`GameState::tributes`]). As until network protocol
    /// 147.
    pub tribute_adds_up: bool,
    /// In a game of 1.3 a battle called off bars its sides from a planet won in
    /// another, and a star's later battle counts ships that are gone, as in the
    /// original's ([`GameState::only_battles_fought_count`]). As until network
    /// protocol 148.
    pub called_off_counts_as_lost: bool,
    /// A planet is worth up to 350 more for economy areas that hold every
    /// building known ([`crate::planet_value`]). As until network protocol 149.
    pub full_areas_add_worth: bool,
    /// In a game of 1.3 the picks that add to a race's ground combat rating do
    /// nothing, as in the original's ([`GameState::ground_picks_count`]). As until
    /// network protocol 151.
    pub ground_picks_do_nothing: bool,
    /// In a game of 1.3 an expedition sent from a black hole, or from the star
    /// farthest from Orion, never arrives, as in the original's
    /// (`GameState::expeditions_arrive`). As until network protocol 152.
    pub expeditions_may_start_at_zero: bool,
    /// In a game of 1.3 an empire that breaks away has none of the effects of the
    /// technologies it brings, and one from the New Orions knows their five
    /// Antaran ones, as in the original's (`GameState::breakaways_have_effects`).
    /// As until network protocol 154.
    pub breakaways_lack_effects: bool,
    /// In a game of 1.3 an empire that cannot pay for its forces scraps far more of
    /// them than that, as in the original's (`GameState::force_cuts_fit`). As until
    /// network protocol 155.
    pub force_cuts_overshoot: bool,
    /// In a game of the original's an empire that breaks away has the ground
    /// equipment of all it knows, also one in a save of the original's, and one
    /// from the New Orions knows their five Antaran technologies
    /// (`GameState::breakaways_start_bare`). As until network protocol 156.
    pub breakaways_fully_equipped: bool,
    /// In a game of 1.3 economy areas that hold every building known add nothing
    /// to what a planet is worth, as in the original's
    /// (`GameState::full_areas_count`). As from network protocol 150 to 157; before
    /// that they did in both versions ([`PastRules::full_areas_add_worth`]).
    pub full_areas_idle: bool,
    /// In a game of 1.3 computer empires judge a trade by the relation alone, a
    /// demand costs nothing and the tone of a message does not count, as in the
    /// original's (`GameState::weighs_trades`). As until network protocol 158.
    pub trades_unweighed: bool,
    /// Wherever a turn rule asks what a planet is worth, it is worked out as
    /// things stand, not the one its last turn left
    /// ([`crate::planet_value::Valuer::kept`]). As until network protocol 159.
    pub worth_anew: bool,
    /// In a game of 1.3 spy missions and scandals fall as short of the original's
    /// tables as in the original, and so do the spies' dice and the refund of one
    /// taken out of training (`GameState::spies_count`). As until network protocol
    /// 160.
    pub spies_fall_short: bool,
}

impl PastRules {
    /// Which ships a new task force takes first.
    pub fn ship_order(&self) -> crate::fleet::ShipOrder {
        if self.ships_as_listed {
            crate::fleet::ShipOrder::AsListed
        } else {
            crate::fleet::ShipOrder::FastestFirst
        }
    }

    /// What is left of what is destroyed.
    pub(crate) fn leaves(&self) -> crate::planet_buildings::Leaves {
        use crate::planet_buildings::Leaves;
        match (self.ruins_go_at_once, self.fallen_areas_idle) {
            (true, _) => Leaves::Nothing,
            (_, true) => Leaves::Ruins,
            _ => Leaves::Seats,
        }
    }

    /// These rules without the fields no turn of a game of `edition` asks. Two
    /// that are then the same play every turn of it the same, so a turn
    /// needs trying by one of them only. A field missing here costs a loaded game
    /// time; one wrongly here stops saves.
    pub fn in_a_turn(self, edition: crate::Edition) -> PastRules {
        let mut by = PastRules {
            // Asked only while a game's first state is made.
            starts_in_task_forces: false,
            starts_unstaffed: false,
            loads_without_effects: false,
            loads_without_picks: false,
            loads_ruins_by_slot: false,
            loads_destroyed_buildings: false,
            loads_without_items: false,
            cuts_star_specials: false,
            homes_unmarked: false,
            ..self
        };
        if edition.is_original() {
            by = PastRules {
                laws_do_nothing: false,
                tribute_adds_up: false,
                called_off_counts_as_lost: false,
                ground_picks_do_nothing: false,
                expeditions_may_start_at_zero: false,
                breakaways_lack_effects: false,
                force_cuts_overshoot: false,
                full_areas_idle: false,
                trades_unweighed: false,
                spies_fall_short: false,
                ..by
            };
        } else {
            by.breakaways_fully_equipped = false;
        }
        by
    }

    /// What to try, in this order, on a saved turn that comes out different
    /// by today's rules: each build's rules, the newest first.
    pub const ALL: [PastRules; 107] = [
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: false,
            force_cuts_overshoot: false,
            breakaways_fully_equipped: false,
            full_areas_idle: false,
            trades_unweighed: false,
            worth_anew: false,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: false,
            force_cuts_overshoot: false,
            breakaways_fully_equipped: false,
            full_areas_idle: false,
            trades_unweighed: false,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: false,
            force_cuts_overshoot: false,
            breakaways_fully_equipped: false,
            full_areas_idle: false,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: false,
            force_cuts_overshoot: false,
            breakaways_fully_equipped: false,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: false,
            force_cuts_overshoot: false,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: false,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: false,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: false,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: false,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: false,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: false,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: false,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: false,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: false,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: false,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: false,
            areas_counted_again: false,
            factors_after_battles: false,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: false,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: false,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: false,
            listed_regions_idle: false,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: false,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: false,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: false,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: false,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: false,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: false,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: false,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: false,
            unexplored_uncounted: false,
            settlers_unasked: false,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: false,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: false,
            owners_farm: false,
            landed_blockade: false,
            known_is_inside: false,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: false,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: false,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: false,
            wormholes_unscouted: false,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: false,
            retreats_by_ships: false,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: false,
            technologies_only_traded: false,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: false,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: false,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: false,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: false,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: false,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: false,
            loads_destroyed_buildings: false,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: false,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: false,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: false,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: false,
            retreated_keep_away: false,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: false,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: false,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: false,
            strikes_apart: false,
            empty_racks_bombard: false,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: false,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: false,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: false,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: false,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: false,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: false,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: false,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: false,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: false,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: false,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: false,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: false,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: false,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: false,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: false,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: false,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: false,
            before_reaches: false,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: false,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: false,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: false,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: false,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: false,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: false,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: false,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: false,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: false,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: false,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: false,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: false,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: false,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: false,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: false,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: false,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: false,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: false,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: false,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: false,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: false,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: false,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: false,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: false,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: false,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: false,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: false,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: false,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: false,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: false,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: false,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: false,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: false,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: false,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: false,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: false,
            before_lost_orbitals: true,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: false,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: false,
            bills_lapse_in_elections: true,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: false,
            before_lost_seats: true,
            bills_lapse_in_elections: true,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: true,
            before_lost_seats: true,
            bills_lapse_in_elections: true,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: false,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: true,
            before_lost_seats: true,
            bills_lapse_in_elections: true,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: true,
            gifts_cost_giver: false,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: true,
            before_lost_seats: true,
            bills_lapse_in_elections: true,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: true,
            gifts_cost_giver: true,
            recruits_train_twice: false,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
        PastRules {
            migration_by_star: true,
            before_lost_seats: true,
            bills_lapse_in_elections: true,
            lost_queue_keeps_places: true,
            before_lost_orbitals: true,
            before_old_claims: true,
            gifts_cost_giver: true,
            recruits_train_twice: true,
            back_without_advisers: true,
            before_kept_orders: true,
            holders_limits_whole: true,
            contact_by_lanes: true,
            scraps_by_estimate: true,
            gifts_take_no_answer: true,
            battles_let_wars_lapse: true,
            fallen_settle_at_once: true,
            peoples_by_race: true,
            before_seen_stances: true,
            starts_in_task_forces: true,
            before_prompt_footing: true,
            troops_die_with_ships: true,
            older_landings: true,
            owners_judge_sites: true,
            gifts_count_as_conquests: true,
            militia_bear_own_arms: true,
            spent_forces_go_on: true,
            guns_fire_when_ready: true,
            starts_unstaffed: true,
            launches_spare_incoming: true,
            ended_wars_stay_declared: true,
            loads_without_effects: true,
            events_strike_the_dead: true,
            scouts_attack: true,
            unrest_before_work: true,
            before_wings: true,
            crumbs_stay: true,
            system_ships_first: true,
            fires_at_first_look: true,
            spends_after_battles: true,
            before_volleys: true,
            disbands_after_battles: true,
            fighters_fly_straight: true,
            hides_behind_any_planet: true,
            before_reaches: true,
            migrants_stop_at_old_systems: true,
            orions_keep_all: true,
            battles_stop_when_decided: true,
            moons_keep_no_lookout: true,
            planets_face_north: true,
            forces_keep_places: true,
            loads_without_picks: true,
            spills_forget: true,
            loads_ruins_by_slot: true,
            ways_without_leftovers: true,
            retreats_take_all: true,
            covers_apart: true,
            sees_unexplored_lanes: true,
            conquests_in_battle: true,
            cuts_star_specials: true,
            auto_run_gets_bonus: true,
            moons_share_specials: true,
            strikes_apart: true,
            empty_racks_bombard: true,
            splinters_join_at_once: true,
            allies_battle_apart: true,
            nobodys_planets_calm: true,
            retreated_keep_away: true,
            later_battles_anew: true,
            stations_guard_all: true,
            asked_clean_up_on_top: true,
            older_scheduler_rows: true,
            loads_destroyed_buildings: true,
            system_ships_hold_fire: true,
            orders_in_every_battle: true,
            expeditions_guard: true,
            strikes_at_target_only: true,
            allies_take_no_orders: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            ruins_go_at_once: true,
            retreats_by_ships: true,
            orions_explore: true,
            wormholes_unscouted: true,
            budgets_by_held_planets: true,
            auto_run_battles_unpaired: true,
            lost_keep_away: true,
            owners_farm: true,
            landed_blockade: true,
            known_is_inside: true,
            person_keeps_policies: true,
            settles_by_map: true,
            unexplored_uncounted: true,
            settlers_unasked: true,
            leaders_untouched: true,
            loads_without_items: true,
            spy_fractions_cut: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            covers_before_looks: true,
            fallen_areas_idle: true,
            areas_counted_again: true,
            factors_after_battles: true,
            idle_fleets_bombard: true,
            ships_as_listed: true,
            transports_by_own_star: true,
            laws_do_nothing: true,
            tribute_adds_up: true,
            called_off_counts_as_lost: true,
            full_areas_add_worth: true,
            ground_picks_do_nothing: true,
            expeditions_may_start_at_zero: true,
            breakaways_lack_effects: true,
            force_cuts_overshoot: true,
            breakaways_fully_equipped: true,
            full_areas_idle: true,
            trades_unweighed: true,
            worth_anew: true,
            spies_fall_short: true,
        },
    ];

    /// The rules of diplomacy, with these earlier ones switched on.
    fn diplomacy(
        self,
        rules: &moo3_data::rules::diplomacy::DiplomacyRules,
    ) -> std::borrow::Cow<'_, moo3_data::rules::diplomacy::DiplomacyRules> {
        let mut by = std::borrow::Cow::Borrowed(rules);
        if self.gifts_cost_giver {
            by.to_mut().gifts_cost_giver = true;
        }
        if self.gifts_take_no_answer {
            by.to_mut().gifts_take_no_answer = true;
        }
        if self.before_seen_stances {
            by.to_mut().raised_sanctions_own_row = true;
        }
        if self.ended_wars_stay_declared {
            by.to_mut().ended_wars_stay_declared = true;
        }
        by
    }
}

/// The task forces one issuer's orders have formed so far this turn. A
/// player gives a new task force orders before the turn makes it, and cannot
/// know the number it will get: the turn plays the empires' orders one empire
/// after another. So in orders a number from the count the turn starts with
/// stands for one of the issuer's own: the first of them is what the first
/// order that forms a task force makes, and so on. Those a returning person's
/// advisers form as the turn opens for them come before these
/// ([`GameState::open_turn_for`]).
struct Made {
    /// How many task forces there were before anyone's orders.
    first: usize,
    /// What each order that forms one made; `None` when it was refused.
    forces: Vec<Option<moo3_core::TaskForceId>>,
}

impl Made {
    fn new(first: usize) -> Made {
        Made {
            first,
            forces: Vec::new(),
        }
    }

    /// The real number of the task force an order names.
    fn real(&self, id: moo3_core::TaskForceId) -> Option<moo3_core::TaskForceId> {
        match (id.0 as usize).checked_sub(self.first) {
            None => Some(id),
            Some(n) => self.forces.get(n).copied().flatten(),
        }
    }
}

/// The complete state of one game. Owning everything in one place, with
/// cross-references done by id, keeps lifetimes simple and makes the whole
/// game easy to save, load and replay.
///
/// No random generator is stored between turns: each turn starts one from
/// `seed` and `turn` that most of its steps share ([`GameState::take_dice`]),
/// and the rest derive a stream of their own from those and their own keys,
/// so the state is just data.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameState {
    pub seed: u64,
    /// The version the game is played by, the same from its start to its end.
    /// A game of the original's is stored and hashed without it, as before
    /// there was another.
    #[serde(default, skip_serializing_if = "crate::Edition::is_original")]
    pub edition: crate::Edition,
    /// Turns completed so far; orders submitted now are for this turn.
    pub turn: u32,
    pub galaxy: Galaxy,
    pub empires: Vec<Empire>,
    /// Race rules the turn reads (not part of the state hash: they never
    /// change during a game, but for whose people an empire's are, which
    /// [`GameState::name_peoples`] copies from the empires).
    #[serde(skip)]
    pub races: Option<Arc<RaceRules>>,
    pub fleets: crate::fleet::Fleets,
    /// Ship and travel rules (not hashed: they never change).
    #[serde(skip)]
    pub fleet_rules: Option<Arc<crate::fleet::FleetRules>>,
    /// Who used nuclear, biological or chemical weapons in this turn's ground
    /// battles, in a game of version 1.3, until the senate's laws ask (not
    /// hashed or saved: empty between turns).
    #[serde(skip)]
    pub(crate) weapons_used: Vec<(EmpireId, [bool; 3])>,
    /// What this turn's spy missions and scandals do to empires and planets, in a
    /// game of version 1.3, until the economy's lists take it (not hashed or
    /// saved: empty between turns).
    #[serde(skip)]
    pub(crate) spy_effects: Vec<(crate::spies::On, Vec<crate::modifiers::Entry>)>,
    /// Steps a test leaves out (not hashed or saved: set for a whole run).
    #[serde(skip)]
    pub skip: Skip,
    /// The rules of the turn being played ([`GameState::advance_by`]).
    /// Today's between turns, so neither saved nor hashed.
    #[serde(skip)]
    pub(crate) past: PastRules,
    /// The peoples are named by the race table, as a turn played by
    /// [`PastRules::peoples_by_race`] leaves them until the next turn. Not
    /// hashed: the names it is about are.
    pub(crate) peoples_by_race: bool,
    /// What each empire has explored.
    pub fog: crate::fog::Fog,
    /// How firmly each empire is settled at each star. Not hashed: it follows
    /// from the planets, their people and the task forces.
    pub presence: crate::presence::Presence,
    /// Which empires have had each entourage leader.
    pub hired: crate::leaders::Hired,
    /// Planets being fought over on the ground.
    pub ground: crate::ground::Ground,
    /// Relations between empires.
    pub diplomacy: crate::diplomacy::Diplomacy,
    /// The Orion Senate.
    pub senate: crate::senate::Senate,
    /// Every empire's intelligence office.
    pub spies: crate::spies::Spies,
    /// Random events under way and the power ranking.
    pub events: crate::events::Events,
    /// Antaran expeditions and artifacts.
    pub antarans: crate::antarans::Antarans,
    /// Who has died and whether the game is won.
    pub victory: crate::victory::Victory,
    /// Random numbers drawn by the last turn, or by setting up the game.
    /// Two machines that draw a different count have diverged even if
    /// the state still matches.
    pub draws: u64,
    /// True only while the new game ages the galaxy once (see
    /// [`GameState::with_empires`]): its random streams take turn key 0,
    /// which no turn uses, so they differ from the first turn's.
    #[serde(skip)]
    opening: bool,
    /// The turn's shared dice, while a turn is played and no step holds
    /// them ([`GameState::take_dice`]). `None` between turns, so they are
    /// neither saved nor hashed.
    #[serde(skip)]
    dice: Option<GameRng>,
    /// True only while a person's advisers' orders are carried out: what
    /// they build is their planets' governors' order
    /// ([`crate::shipyard::BuildItem::governor`]).
    #[serde(skip)]
    advising: bool,
    /// The empire whose person's own orders are carried out while the computer
    /// has it ([`Command::ShareTurn`]): they are a person's all the same (the
    /// original tells them by the order's second object, which the computer's
    /// have, `+0x10`).
    #[serde(skip)]
    by_hand: Option<EmpireId>,
    /// What each person's units cost when their turn opened, before their
    /// advisers' orders were applied (`+0x2bc` and `+0x2c0`, kept by the
    /// economy turn): the figure their maintenance budget is held against
    /// ([`GameState::cut_forces`]). Not part of the state hash: it is
    /// worked out again every turn.
    kept_upkeep: Vec<(EmpireId, i64)>,
    /// What the budget's unrest item took off planets with this turn's
    /// orders, by star and orbit, until the turn ages (empire `+0x8dc`).
    /// Empty between turns, so it is neither saved nor hashed.
    calmed: Vec<(moo3_core::StarId, u8, Fixed)>,
    /// Loaded from one of the original's saves and not turned yet
    /// ([`GameState::areas_counted`], [`GameState::planet_room`]). Only
    /// what the planet screens show goes by it, so it is neither saved nor hashed.
    loaded: bool,
    /// The ships marked by this turn's orders to be scrapped
    /// ([`Command::ScrapShips`]). Empty between turns, so it is neither
    /// saved nor hashed.
    scrap_marks: std::collections::BTreeSet<moo3_core::ShipId>,
    /// Situation reports raised and not yet handed out in a
    /// [`TurnReport`]; not part of the state hash.
    pub reports: Vec<crate::reports::Report>,
    /// The turn's movies so far ([`TurnReport::movies`]); not hashed.
    movies: Vec<(EmpireId, u8)>,
}

impl GameState {
    /// A game with no empires (for galaxy tests and tools).
    pub fn new(seed: u64, config: &GalaxyConfig) -> Self {
        Self::with_empires(seed, config, &[])
    }

    /// How often each government area is in its planet's count, which
    /// weakens what it gives (`GovDimRet`). The original saves the count
    /// (colony `+0x208`) and fills the lists again on loading (`0x4ac6c0`)
    /// without clearing it, so until the turn's ageing does (planet slot
    /// 49) a loaded game counts each area twice (`docs/original-bugs.md`).
    pub fn areas_counted(&self) -> usize {
        1 + usize::from(self.loaded)
    }

    /// Whether this is one of the original's saves, loaded and not turned
    /// yet. Then a region's limit goes by what the screens have asked
    /// ([`GameState::survey_room`]).
    pub fn just_loaded(&self) -> bool {
        self.loaded
    }

    /// A game from one of the original's saves (`.gam`), going on from
    /// where it was saved; `file` names it in errors. `config` gives the
    /// rules (its race and fleet rules are needed) and the game options;
    /// its map settings are not used.
    ///
    /// The map, empires, designs, ships, task forces and research come
    /// from the save ([`crate::original`]). So do the turn (the save's
    /// turn less one: the original counts from 1), the senate's seats
    /// (`ORNSENSV`, each slot's seat) and which empires have met (a
    /// pair in `FRGNRLSV`; the treaties and attitudes are not read yet).
    /// The seed is made from the save's three random seeds. What the
    /// port keeps and the save does not (leaders, ground forces,
    /// colonies' own figures) starts as in a new game.
    pub fn from_original(data: &[u8], file: &str, config: &GalaxyConfig) -> Result<Self, String> {
        Self::from_original_by(data, file, config, PastRules::default())
    }

    /// [`Self::from_original`] as an earlier build did it, for a game that was
    /// begun from the save on that build.
    pub fn from_original_by(
        data: &[u8],
        file: &str,
        config: &GalaxyConfig,
        past: PastRules,
    ) -> Result<Self, String> {
        Self::load_original(data, file, config, past, false)
    }

    /// [`Self::from_original`] of a game the original plays under auto-run: the
    /// computer keeps the player's empire, and no advisers open the turn for a
    /// person. For playing the original's auto-run games on.
    pub fn from_original_auto_run(
        data: &[u8],
        file: &str,
        config: &GalaxyConfig,
    ) -> Result<Self, String> {
        Self::load_original(data, file, config, PastRules::default(), true)
    }

    fn load_original(
        data: &[u8],
        file: &str,
        config: &GalaxyConfig,
        past: PastRules,
        auto_run: bool,
    ) -> Result<Self, String> {
        let first_draw = moo3_core::rng::draws();
        let err = |e: moo3_data::DataError| e.to_string();
        let save = moo3_data::gam::Save::parse(file, data).map_err(err)?;
        let header = save.header(file).map_err(err)?;
        let small = save.small_sections(file).map_err(err)?;
        let mut g = save.galaxy(file).map_err(err)?;
        let ruins = if past.ruins_go_at_once {
            Vec::new()
        } else {
            crate::original::ruins(&g, past.leaves())
        };
        if !past.loads_destroyed_buildings {
            crate::original::clear_destroyed(&mut g);
        }
        let players = save.players(file).map_err(err)?;
        let tech = save.technology(file).map_err(err)?;
        let mut races = config
            .races
            .clone()
            .ok_or("loading a save needs the race rules")?;
        // The game's difficulty (`0x9c7100`) is the save's, the fifth of
        // the header's settings (`0x4b19b0`), not the one asked for.
        if let Some(d) = header
            .settings
            .get(4)
            .and_then(|&d| usize::try_from(d).ok())
            .filter(|&d| d <= 4)
        {
            if races.difficulty != d {
                let mut own = (*races).clone();
                own.difficulty = d;
                races = std::sync::Arc::new(own);
            }
        }
        let rules = config
            .fleet
            .clone()
            .ok_or("loading a save needs the fleet rules")?;
        let orion = crate::original::new_orions_star(&players);
        let mut galaxy = crate::original::galaxy(&g, orion);
        let records: &[_] = if past.loads_without_picks {
            &[]
        } else {
            &small.species
        };
        let mut e = crate::original::empires(&header, &players, records, &g, &races, &mut galaxy);
        let races = e.races.clone();
        if !past.loads_destroyed_buildings {
            crate::original::clear_destroyed_areas(&mut galaxy, &g);
        }
        crate::original::set_ruins(&mut galaxy, ruins);
        if !past.loads_ruins_by_slot {
            crate::original::finders(&mut galaxy, &|s| e.of_slot(s));
        }
        if past.before_kept_orders {
            e.empires.iter_mut().for_each(|x| x.kept_orders.clear());
        }
        if past.settles_by_map {
            e.empires.iter_mut().for_each(|x| x.may_settle = false);
        }
        // An empire that broke away takes a low slot too, but was not there
        // on the first turn the power graph has: the computer plays it.
        if let Some(first) = small.power.entries.first() {
            for (x, &slot) in e.empires.iter_mut().zip(&e.slots) {
                if first.field_148.get(usize::from(slot)) == Some(&0) {
                    x.controller = Controller::Ai;
                }
            }
        }
        if auto_run {
            for x in e
                .empires
                .iter_mut()
                .filter(|x| x.controller == Controller::Human)
            {
                x.controller = Controller::Ai;
                x.auto_run = true;
            }
        }
        // The save keeps the Colonization policy of the player who made
        // it (the no-sync data's last byte).
        if small.no_sync.colonization == Some(1) {
            for x in e
                .empires
                .iter_mut()
                .filter(|x| x.controller == Controller::Human)
            {
                x.auto_colonize = true;
            }
        }
        let (mut fleets, expeditions) =
            crate::original::fleets(&players, &g, &mut e, &rules.weapons, &races).map_err(err)?;
        crate::original::guardian(&players, &g, &mut galaxy, &mut fleets);
        fleets.combat_timer = config.combat_timer;
        if past.sees_unexplored_lanes {
            fleets.seen.clear();
        }
        for (empire, &slot) in e.empires.iter_mut().zip(&e.slots) {
            empire.tech = crate::original::research(&tech, slot, &races.research);
            let player = players.iter().find(|p| p.slot == slot);
            empire.tech.refits = player.map(crate::original::refits).unwrap_or_default();
            // An empire that broke away has none of their effects.
            if let Some(p) = player {
                crate::original::keep_saved(&mut empire.tech.effects, &p.empire.modifiers);
                if !past.breakaways_fully_equipped {
                    let gear = crate::original::equipment(p.empire.equipment);
                    empire.tech.set_gear(&races.research, gear);
                }
            }
        }
        let hired = crate::original::leaders(
            &players,
            &e.slots,
            &races.leaders,
            &small.leader_history.leaders,
            &mut e.empires,
        );
        let n = small.game.numbers;
        let seed = u64::from(n[3] as u32)
            ^ u64::from(n[4] as u32).rotate_left(21)
            ^ u64::from(n[5] as u32).rotate_left(42);
        let mut fog = crate::fog::Fog::new(&galaxy);
        for p in galaxy
            .systems
            .iter_mut()
            .flatten()
            .flat_map(|s| &mut s.planets)
        {
            // By slot until now ([`crate::original::galaxy`]).
            p.scans = e
                .slots
                .iter()
                .map(|&slot| p.scans.get(usize::from(slot)).copied().unwrap_or_default())
                .collect();
        }
        fog.claim_owned(&mut galaxy);
        // The systems each empire has explored (star `+0x5c`, a byte a
        // slot: 2 when explored).
        for (i, star) in g.stars.iter().enumerate() {
            for (id, &slot) in e.slots.iter().enumerate() {
                if star.field_5c.get(usize::from(slot)) == Some(&2) {
                    fog.explore(
                        &mut galaxy,
                        EmpireId(id as u32),
                        moo3_core::StarId(i as u32),
                    );
                }
            }
        }
        (fog.enclosed, fog.clear) = crate::original::lane_marks(&g, &e.slots);
        fog.news.clear();
        let mut senate = crate::senate::Senate::new(std::iter::empty());
        for (i, &slot) in e.slots.iter().enumerate() {
            // Each member's seat and votes (`+0x0c`), and its punishments
            // (`+0x34`, a bit each).
            if let (Some(&(seat, votes)), Some(place)) = (
                small.senate.members.get(usize::from(slot)),
                senate.seats.get_mut(i),
            ) {
                *place = seat as i32 as i8;
                senate.votes[i] = i64::from(votes as i32);
            }
            if let (Some(&bits), Some(place)) = (
                small.senate.field_34.get(usize::from(slot)),
                senate.punished.get_mut(i),
            ) {
                *place = bits as u8;
            }
        }
        if senate.seats.first() == Some(&crate::senate::seat::ORION) {
            senate.seat_new_orions();
        }
        // The president (`+0x50`), by slot.
        if let Some(p) = u8::try_from(small.senate.field_50)
            .ok()
            .and_then(|slot| e.of_slot(slot))
        {
            senate.president = Some(p);
        }
        // The senate's clocks (`+0x3c` turns to the next law put forward,
        // `+0x40` an election under way, `+0x54` turns to the next one).
        senate.next_law = i64::from(small.senate.field_3c as i32);
        senate.election = small.senate.field_40 != 0;
        senate.term = i64::from(small.senate.field_54 as i32);
        // `+0x48`: the ballots while an election is under way, else what
        // each leader took of the last one.
        for (i, &slot) in e.slots.iter().enumerate() {
            let saved = small.senate.field_48.get(usize::from(slot));
            if let (Some(&v), Some(place), false) =
                (saved, senate.shares.get_mut(i), senate.election)
            {
                *place = i64::from(v as i32);
            }
        }
        // Its bills, a law it put forward among them, and its laws.
        let of_slot = |slot: u8| e.of_slot(slot);
        senate.bills = crate::original::senate_bills(&small.senate.bills, &races.senate, &of_slot);
        senate.laws = crate::original::senate_bills(&small.senate.laws, &races.senate, &of_slot);
        crate::original::senate_ballots(&small.senate, &e.slots, &mut senate);
        crate::original::ignored_laws(&players, &races.senate, &of_slot, &mut senate);
        let mut state = Self {
            seed,
            edition: config.edition,
            weapons_used: Vec::new(),
            spy_effects: Vec::new(),
            turn: u32::from(small.game.turn.max(1)) - 1,
            galaxy,
            empires: e.empires.clone(),
            races: Some(races.clone()),
            fleets,
            fleet_rules: config.fleet.clone(),
            skip: Skip::default(),
            past: PastRules::default(),
            peoples_by_race: false,
            presence: crate::original::presence(&g.stars, &|s| e.of_slot(s)),
            fog,
            hired,
            ground: Default::default(),
            diplomacy: Default::default(),
            senate,
            spies: Default::default(),
            events: crate::events::Events {
                active: crate::original::events(
                    &small.events.events,
                    &|s| e.of_slot(s),
                    &races.events.rows,
                ),
                // The save keeps the setting as its turns per event.
                setting: races
                    .events
                    .frequency
                    .iter()
                    .position(|&t| t == i64::from(small.events.field_global))
                    .and_then(|i| u8::try_from(i).ok())
                    .unwrap_or(config.event_frequency),
                ..Default::default()
            },
            antarans: crate::original::antarans(&small.antarans, expeditions, &|s| e.of_slot(s)),
            victory: crate::victory::Victory {
                enabled: config.victories,
                ..Default::default()
            },
            draws: 0,
            opening: false,
            dice: None,
            advising: false,
            by_hand: None,
            kept_upkeep: Vec::new(),
            calmed: Vec::new(),
            loaded: false,
            scrap_marks: Default::default(),
            reports: Vec::new(),
            movies: Vec::new(),
        };
        // The original fills every empire's modifier lists as a game is
        // loaded (`0x4ac6c0`), so its first orders go by them.
        if !past.loads_without_effects {
            for e in &mut state.empires {
                e.leader_effects = crate::leaders::modifiers(&races.leaders, &e.entourage);
                e.government_effects = government_effects(&races, e);
            }
        }
        // The build that began the game went by its own rules here too, down to
        // the first orders of the player's own AI.
        state.past = past;
        state.read_races_by(past);
        // What found ruins give is among them. Only the research points expected
        // next turn read it before the turn fills the lists again.
        state.feed_finders();
        Self::apply_events(&state.events, &mut state.empires, &mut state.galaxy.systems);
        state.pay_discoveries();
        let parties = state.parties(&races);
        for r in &small.relations {
            let (Some(a), Some(b)) = (e.of_slot(r.between.0), e.of_slot(r.between.1)) else {
                continue;
            };
            let (Some(pa), Some(pb)) = (
                parties.iter().find(|p| p.id == a),
                parties.iter().find(|p| p.id == b),
            ) else {
                continue;
            };
            crate::diplomacy::establish(&mut state.diplomacy, &races.diplomacy, pa, pb, 1);
            crate::diplomacy::establish(&mut state.diplomacy, &races.diplomacy, pb, pa, 1);
        }
        let seen = if past.before_seen_stances {
            &[]
        } else {
            &players[..]
        };
        crate::original::relations(
            &small.relations,
            seen,
            (!past.loads_without_items).then_some(&*races.research.applications),
            &|s| e.of_slot(s),
            &mut state.diplomacy,
        );
        crate::original::spies(
            &players,
            &|s| e.of_slot(s),
            !past.spy_fractions_cut,
            &mut state.spies,
        );
        crate::original::ground_forces(
            &players,
            &|s| e.of_slot(s),
            &mut state.galaxy.systems,
            &mut state.fleets,
        );
        // The war counters as the save's diplomacy left them (`+0x5c8`).
        for (i, &slot) in e.slots.iter().enumerate() {
            if let Some(p) = players.iter().find(|p| p.slot == slot) {
                let c = p.empire.field_5c8.map(|v| v as i32);
                if state.diplomacy.counters.len() <= i {
                    state.diplomacy.counters.resize(i + 1, [0; 3]);
                }
                state.diplomacy.counters[i] = c;
            }
        }
        // The intelligence budget (budget item 8), which the office spends.
        for (i, &slot) in e.slots.iter().enumerate() {
            let item = players
                .iter()
                .find(|p| p.slot == slot)
                .map_or(0, |p| i64::from(p.empire.budget_items[8]));
            if item != 0 {
                state.spies.office_mut(EmpireId(i as u32)).budget = item;
            }
        }
        // The HISTORY graph's turns so far, as the save keeps them. The
        // newest has the power and places in force; they are worked out
        // only for a save without any.
        state.snapshot_power();
        let history = crate::original::power_history(&small.power, &e.slots, &state.empires);
        state.events.keep_history(history);
        // The candidates of an election under way are not in the save.
        let mut rng = GameRng::stream(state.seed, &[state.turn_key(), streams::DIPLOMACY, 2]);
        let ranks = (!state.events.history.is_empty()).then_some(state.events.ranks);
        let ranks = ranks.as_ref().map(|r| &r[..]);
        state.senate.find_candidates(ranks, &mut rng);
        state.loaded = true;
        crate::homeworld::refresh_government_figures(&mut state);
        crate::homeworld::price_clean_up(&mut state);
        crate::homeworld::find_unrest_causes(&mut state);
        // A person's starting task forces are formed by the military's
        // turn step (`tAIMilitary_v9`, `0x6242e0`: on turn 1, for an
        // empire a person plays, `0x6383b0`), after the turn-1 autosave is
        // written: so that save keeps the ships free, and loading it in
        // the original shows them in task forces. The economy turn's
        // figure for what the units cost was kept before, at the reserve's
        // rate. A save that has them already leaves no free ships to form
        // them from.
        state.open_turn_forming(small.game.turn == 1);
        state.past = PastRules::default();
        state.read_races_by(state.past);
        state.dice = None;
        state.draws = moo3_core::rng::draws().wrapping_sub(first_draw);
        Ok(state)
    }

    /// A new game. With any players, the New Orions are empire 0 (the
    /// original's slot 0, made by `0x4c62d0` and housed at Orion by
    /// `0x405260`) and the players follow from id 1 in order; more than
    /// [`MAX_PLAYERS`] are ignored.
    pub fn with_empires(seed: u64, config: &GalaxyConfig, empires: &[EmpireSetup]) -> Self {
        Self::with_empires_by(seed, config, empires, PastRules::default())
    }

    /// [`Self::with_empires`] as a build with the rules `past` made it.
    pub fn with_empires_by(
        seed: u64,
        config: &GalaxyConfig,
        empires: &[EmpireSetup],
        past: PastRules,
    ) -> Self {
        let first_draw = moo3_core::rng::draws();
        let setups = &empires[..empires.len().min(MAX_PLAYERS)];
        // Races changed with CUSTOMIZE go into this game's race rules, for
        // the players' empires (id 1 on); their Orion Senate pick says
        // where they start.
        let mut prefs: Vec<_> = setups.iter().map(|e| e.start).collect();
        let mut custom_config;
        let config = match &config.races {
            Some(races) if !setups.is_empty() => {
                let mut rules = (**races).clone();
                let players = setups.iter().map(|s| s.race);
                rules.peoples = crate::homeworld::Peoples {
                    starters: std::iter::once(crate::empire::ELDER_RACE)
                        .chain(players)
                        .enumerate()
                        .map(|(i, race)| (EmpireId(i as u32), race))
                        .collect(),
                    ..Default::default()
                };
                for (i, s) in setups.iter().enumerate() {
                    let Some(picks) = &s.picks else {
                        continue;
                    };
                    if let Ok(c) = rules.customised(s.race, picks) {
                        prefs[i] = c.start;
                        rules.custom.push(crate::homeworld::CustomRace {
                            empire: EmpireId(i as u32 + 1),
                            race: c.race,
                            series: c.series,
                            homeworld: c.homeworld,
                        });
                    }
                }
                custom_config = config.clone();
                custom_config.races = Some(Arc::new(rules));
                &custom_config
            }
            _ => config,
        };
        let mut rng = GameRng::stream(seed, &[0, streams::GALAXY]);
        let mut galaxy = Galaxy::generate_by(config, &mut rng, past.cuts_star_specials);
        let mut start_rng = GameRng::stream(seed, &[0, streams::GALAXY, 2]);
        let starts = crate::start::place(&galaxy, &prefs, &config.start, &mut start_rng);
        // Slot 0 first: the New Orions, at Orion.
        let elder = EmpireSetup {
            name: "New Orions".into(),
            controller: Controller::Ai,
            start: Default::default(),
            race: crate::empire::ELDER_RACE,
            banner: Default::default(),
            picks: None,
        };
        let all: Vec<(&EmpireSetup, Option<moo3_core::StarId>)> = if setups.is_empty() {
            Vec::new()
        } else {
            std::iter::once((&elder, starts.orion))
                .chain(
                    setups
                        .iter()
                        .enumerate()
                        .map(|(i, e)| (e, starts.homes.get(i).copied().flatten())),
                )
                .collect()
        };
        let empires: Vec<Empire> = all
            .iter()
            .enumerate()
            .map(|(i, &(e, home))| {
                Empire::new(
                    EmpireId(i as u32),
                    e.name.clone(),
                    e.controller,
                    e.race,
                    home,
                )
            })
            .collect();
        let mut empires = empires;
        // Computer empires' names grow from their race's (`0x4c62d0`,
        // `0x640050`); with no name lists they are numbered.
        for e in empires.iter_mut().filter(|e| e.name.is_empty()) {
            let info = config
                .races
                .as_ref()
                .and_then(|r| Some((r, r.race_for(e.id, e.race)?)));
            if let Some((rules, info)) = info {
                let key = [0, streams::GALAXY, 7, u64::from(e.id.0)];
                let mut rng = GameRng::stream(seed, &key);
                e.name = rules
                    .names
                    .empire(info.race.species, info.race.race, &mut rng);
            }
            if e.name.is_empty() {
                e.name = format!("Empire {}", e.id.0);
            }
        }
        // Flags and colours: what the players picked, then draws for the
        // rest in slot order, each from the slot's own seed as the
        // original's player records do (`0x6b3980`, `0x6b39e0`).
        let banners: Vec<crate::empire::Banner> = all.iter().map(|(e, _)| e.banner).collect();
        let mut flags: Vec<u8> = banners.iter().filter_map(|b| b.flag).collect();
        let mut colours: Vec<u8> = banners.iter().filter_map(|b| b.colour).collect();
        for (e, b) in empires.iter_mut().zip(&banners) {
            let key = [0, streams::GALAXY, 6, u64::from(e.id.0)];
            e.flag = b.flag.unwrap_or_else(|| {
                let f = crate::empire::draw_flag(&flags, &mut GameRng::stream(seed, &key));
                flags.push(f);
                f
            });
            e.colour = b.colour.unwrap_or_else(|| {
                let c = crate::empire::draw_colour(&colours, &mut GameRng::stream(seed, &key));
                colours.push(c);
                c
            });
        }
        // `0x685140` (empire slot 74, the starting government) sets press
        // freedom to 1 for every empire; the samples agree.
        for e in &mut empires {
            e.press = crate::empire::START_PRESS;
        }
        // The constructor (`0x6714a0`) starts the New Orions' turns since a
        // punishment at 11.
        for e in empires
            .iter_mut()
            .filter(|e| e.id == crate::empire::NEW_ORIONS)
        {
            e.smackdowns = crate::empire::START_SMACKDOWNS;
        }
        // What the New Orions know as their home is made.
        let mut orions_before = None;
        if let Some(races) = &config.races {
            for e in &mut empires {
                if let Some(info) = races.race_for(e.id, e.race) {
                    let mut rng =
                        GameRng::stream(seed, &[0, streams::GALAXY, 4, u64::from(e.id.0)]);
                    e.government = crate::government::starting_government(
                        &races.government,
                        info.race.species,
                        info.series,
                        &mut rng,
                    );
                    e.taxes = TaxRates::new(&races.government, e.government);
                    e.oppression = crate::government::expected_oppression(
                        &races.government,
                        info.race.species,
                        e.government,
                    );
                    e.slave_oppression = crate::government::slave_oppression(
                        &races.government,
                        info.race.species,
                        e.government,
                    );
                }
            }
            // Each empire's own tech tree (`0x55a720`), then its fields and
            // the projects open at game start.
            let chances: Vec<Fixed> = empires
                .iter()
                .map(|e| {
                    races
                        .race_for(e.id, e.race)
                        .map_or(Fixed::ZERO, |i| tech_chance(i.race))
                })
                .collect();
            let mut rng = GameRng::stream(seed, &[0, streams::GALAXY, 5]);
            let trees = crate::projects::trees(&races.research, &chances, &mut rng);
            for (e, tree) in empires.iter_mut().zip(trees) {
                e.tech = crate::research::Research::with_tree(&races.research, tree, &mut rng);
            }
            orions_before = empires.first().map(|e| e.tech.clone());
            // The New Orions know the Antaran technologies and every other
            // project they have (`0x40a780`).
            if let Some(e) = empires.first_mut().filter(|e| e.id == NEW_ORIONS) {
                let r = &races.research;
                // Each field starts at a level rolled from 5 to 15, its
                // points at that level's cost and the next level's cost
                // what it needs (not the running totals a field climbing
                // its levels keeps).
                for (f, rule) in e.tech.fields.iter_mut().zip(&r.fields) {
                    let level = rng.range_i64(
                        i64::from(NEW_ORION_FIELDS.0),
                        i64::from(NEW_ORION_FIELDS.1) + 1,
                    ) as u8;
                    f.level = level;
                    f.points = crate::research::level_cost(rule, level);
                    f.cost = crate::research::level_cost(rule, level + 1);
                }
                crate::projects::open(r, &mut e.tech, 0, &mut rng, &mut Vec::new());
                for k in 0..crate::antarans::ARTIFACTS {
                    let id = crate::antarans::tech_id(k);
                    if let Some(i) = r.applications.iter().position(|a| a.id == id) {
                        crate::projects::know(r, &mut e.tech, i, 0, &mut rng);
                    }
                }
                let made: Vec<usize> = (0..e.tech.apps.len())
                    .filter(|&i| e.tech.apps[i].project.is_some())
                    .collect();
                for i in made {
                    crate::projects::know(r, &mut e.tech, i, 0, &mut rng);
                }
            }
        }
        galaxy.orion = starts.orion;
        galaxy.antaran_x = starts.antaran_x;
        // Each planet's specials (`0x6c8240`), before the homeworlds
        // (`0x405260`): both in `0x404780`, in this order, so a homeworld
        // has none.
        let mut artifacts = crate::antarans::Antarans::default();
        let mut specials_rng = GameRng::stream(seed, &[0, streams::GALAXY, 7]);
        if let Some(rules) = &config.planet_specials {
            crate::specials::place(
                rules,
                &mut galaxy.systems,
                &mut artifacts,
                &mut specials_rng,
            );
        }
        if let (Some(races), Some(sheet)) = (&config.races, &config.systems) {
            // Each empire's best system moves to its starting star.
            let effects: Vec<_> = empires.iter().map(Empire::effects).collect();
            let seats: Vec<_> = empires
                .iter()
                .zip(&effects)
                .map(|(e, fx)| crate::homeworld::Seat {
                    id: e.id,
                    race: e.race,
                    start: e.home,
                    effects: fx,
                })
                .collect();
            let knows = empires.first().map(|e| &e.tech);
            let orions_before = orions_before.filter(|_| !past.starts_unstaffed);
            let homes = crate::homeworld::place_homeworlds(
                races,
                sheet,
                &mut galaxy,
                &seats,
                [orions_before.as_ref(), knows],
                &mut artifacts,
                seed,
            );
            for (e, home) in empires.iter_mut().zip(homes) {
                e.home = home;
            }
            // The capital (empire `+0x84`) is the homeworld.
            for e in &mut empires {
                let Some(home) = e.home else { continue };
                let planet = galaxy
                    .systems
                    .get_mut(home.0 as usize)
                    .and_then(Option::as_mut)
                    .and_then(|s| s.planets.iter_mut().find(|p| p.owner == Some(e.id)));
                // It starts at the government's planet share of the taxes
                // (empire slot 74 ends with planet slot 43, `0x6937e0`).
                e.capital = planet.as_ref().map(|p| p.orbit);
                if let Some(p) = planet {
                    p.tax_rate = e.taxes.planet;
                    // Then the empire staffs its planets (its slot 31).
                    if !past.starts_unstaffed {
                        let rate = p.tax_rate + e.taxes.system + e.taxes.empire;
                        crate::economy::first_staffing(&races.dea, &races.research, p, rate);
                    }
                }
            }
        }
        let mut fleets = crate::fleet::Fleets {
            combat_timer: config.combat_timer,
            ..Default::default()
        };
        if let Some(rules) = &config.fleet {
            for e in &mut empires {
                let info = config.races.as_ref().and_then(|r| r.race_for(e.id, e.race));
                let species = info.map(|i| i.race.species);
                let race = info.map(|i| i.race.race);
                // A computer designs its ships from what it knows before it
                // gets its first ones: in every save of turn 1 its own
                // designs come first and none is marked (plan 9.36). It
                // goes by mission (`0x672d40`), not by what it learned,
                // which stays for the redesign of turn 16.
                let designer = (e.controller == Controller::Ai)
                    .then_some(rules.design.as_deref())
                    .flatten();
                if let (Some(design), Some(races)) = (designer, &config.races) {
                    for mission in 0..10 {
                        crate::designer::redesign(
                            design,
                            &rules.task_forces.ships,
                            &races.research,
                            &rules.weapons,
                            e,
                            mission,
                            &Default::default(),
                        );
                    }
                }
                crate::fleet::give_starting_ships(rules, &mut fleets, e, species, race);
            }
            let people = |e: &&Empire| past.starts_in_task_forces && e.controller != Controller::Ai;
            for e in empires.iter().filter(people) {
                crate::fleet::form_starting_task_forces(rules, &mut fleets, e);
            }
        }
        // Then the Guardian (`0x6c8710`), if its design exists.
        if let (Some(specials), Some(_)) = (
            &config.planet_specials,
            config.fleet.as_ref().and_then(|f| f.guardian.as_ref()),
        ) {
            // The species the original reads is always 0.
            let ideal = config
                .races
                .as_ref()
                .and_then(|r| r.habitability.iter().find(|h| h.species == 0))
                .map_or([0, 0], |h| {
                    [
                        u8::try_from(h.temperature_factor).unwrap_or(0),
                        u8::try_from(h.atmosphere_factor).unwrap_or(0),
                    ]
                });
            crate::guardian::place(
                &specials.tables.guardians,
                &galaxy.antaran_x,
                &mut galaxy.systems,
                &mut galaxy.names,
                &mut artifacts,
                &mut fleets,
                ideal,
                &mut specials_rng,
            );
        }
        // Each empire sees its homeworld in full and has explored its
        // home system.
        let mut fog = crate::fog::Fog::new(&galaxy);
        fog.claim_owned(&mut galaxy);
        if !past.homes_unmarked {
            crate::frontier::new_homes(&galaxy, &mut fog, &mut empires);
        }
        // Players' seats follow their starting positions (setup order).
        let mut senate = crate::senate::Senate::new(
            empires
                .iter()
                .filter(|e| {
                    (e.id.0 as usize)
                        .checked_sub(1)
                        .is_some_and(|i| starts.members.get(i) == Some(&true))
                })
                .map(|e| e.id),
        );
        if !empires.is_empty() {
            senate.seat_new_orions();
        }
        let presence = crate::presence::Presence::new(&galaxy);
        let mut state = Self {
            seed,
            edition: config.edition,
            weapons_used: Vec::new(),
            spy_effects: Vec::new(),
            turn: 0,
            galaxy,
            empires,
            races: config.races.clone(),
            fleets,
            fleet_rules: config.fleet.clone(),
            skip: Skip::default(),
            past: PastRules::default(),
            peoples_by_race: false,
            presence,
            fog,
            hired: Default::default(),
            ground: Default::default(),
            diplomacy: Default::default(),
            senate,
            spies: Default::default(),
            events: crate::events::Events {
                setting: config.event_frequency,
                ..Default::default()
            },
            antarans: artifacts,
            victory: crate::victory::Victory {
                enabled: config.victories,
                ..Default::default()
            },
            draws: 0,
            opening: false,
            dice: None,
            advising: false,
            by_hand: None,
            kept_upkeep: Vec::new(),
            calmed: Vec::new(),
            loaded: false,
            scrap_marks: Default::default(),
            reports: Vec::new(),
            movies: Vec::new(),
        };
        // The home systems' specials, found as their owners took the
        // homeworlds (`0x406820`) and paid at once. No SitRep tells of
        // them: it is shut while the game is made (`0x587990`, opened
        // again by `0x587980` at the end of `0x4c62d0`).
        //
        // From here on the game goes by the rules of the build that began it.
        state.past = past;
        state.read_races_by(past);
        state.pay_discoveries();
        state.reports.clear();
        // The senate opens (`0x5c1000`): its members make contact.
        if let Some(rules) = state.races.clone() {
            let parties = state.parties(&rules);
            crate::diplomacy::make_contact_members(
                &mut state.diplomacy,
                &rules.diplomacy,
                &parties,
            );
        }
        // The first power snapshot (`0x4c62d0` calls `0x6b9750`).
        state.snapshot_power();
        state.record_power();
        // Making a game (`tGameStateMakeGame` slot 4, `0x4c68e0`) ages the
        // galaxy once (`0x4ac190`) right after creating it, so the first
        // turn opens with the planets' output, taxes, research and the
        // senate's trade already worked out.
        if !state.empires.is_empty() {
            state.opening = true;
            state.dice = Some(state.shared_dice());
            let owners = state.owners();
            state.age_galaxy(&mut Steps::default(), None);
            // A splinter colony of the home system is new this turn.
            if !past.splinters_join_at_once {
                state.new_rates(&owners);
            }
            state.opening = false;
        }
        // The people's starting task forces are formed only now, by the
        // military's turn step (`0x6383b0`), once the ships' cost in the
        // reserve is kept.
        state.open_turn_forming(!past.starts_in_task_forces);
        state.past = PastRules::default();
        state.read_races_by(state.past);
        state.dice = None;
        state.draws = moo3_core::rng::draws().wrapping_sub(first_draw);
        state
    }

    /// What travel costs: the rules' table, else the exe's defaults.
    pub(crate) fn travel_costs(&self) -> crate::travel::TravelCosts {
        self.fleet_rules
            .as_ref()
            .map(|r| r.travel)
            .unwrap_or_default()
    }

    pub fn empire(&self, id: EmpireId) -> Option<&Empire> {
        self.empires.get(id.0 as usize).filter(|e| e.id == id)
    }

    /// A ship's design: its owner's, or for the Guardian its one design.
    pub fn design(&self, owner: EmpireId, index: u16) -> Option<&crate::fleet::Design> {
        if owner == crate::guardian::GUARDIAN {
            return self
                .fleet_rules
                .as_ref()
                .and_then(|f| f.guardian.as_ref())
                .filter(|_| index == 0);
        }
        self.empire(owner)
            .and_then(|e| e.designs.get(usize::from(index)))
    }

    fn empire_mut(&mut self, id: EmpireId) -> Option<&mut Empire> {
        self.empires.get_mut(id.0 as usize).filter(|e| e.id == id)
    }

    /// A person's turn opens (`0x4ac4b0`): their own AI player runs
    /// ([`ai::advisers`]). The original carries its orders out with the
    /// turn, ahead of the person's own; doing it now gives the same turn
    /// and shows the result at once, as the original's screens do.
    fn open_turn(&mut self) {
        self.open_turn_forming(false);
    }

    /// [`Self::open_turn`], forming the people's starting task forces
    /// first if `start_forces` (a new game or a loaded turn-1 save), once
    /// what their units cost is kept.
    fn open_turn_forming(&mut self, start_forces: bool) {
        // Every AI player, a person's own too, starts by looking for a capital
        // where the old one is gone (`0x654780`). The original undoes that
        // with the rest of what they did (`0x4b0070`) and does it again after
        // the ground battles; the port lets it stand.
        if !self.past.conquests_in_battle {
            self.replace_capitals();
        }
        self.tidy_targets();
        let people: Vec<EmpireId> = self
            .empires
            .iter()
            .filter(|e| e.alive && e.controller == Controller::Human)
            .map(|e| e.id)
            .collect();
        // The original runs a person's advisers' orders with the
        // person's own, after the economy turn kept what their units
        // cost. The port applies them now, so it keeps the figure first:
        // a colony task force the advisers form costs more than the
        // ship did in reserve, and must not look like a shortfall.
        self.kept_upkeep = people
            .iter()
            .map(|&id| (id, self.unit_upkeep(id)))
            .collect();
        if start_forces {
            if let Some(rules) = self.fleet_rules.clone() {
                for e in self.empires.iter().filter(|e| people.contains(&e.id)) {
                    crate::fleet::form_starting_task_forces(&rules, &mut self.fleets, e);
                }
            }
        }
        for id in people {
            self.advise(id);
        }
    }

    /// Every empire whose capital is no longer its own gets another
    /// ([`crate::capital`]).
    fn replace_capitals(&mut self) {
        for (i, star, orbit) in crate::capital::moves(self) {
            self.empires[i].home = Some(star);
            self.empires[i].capital = Some(orbit);
        }
    }

    /// The person's own AI player gives its orders for the turn that opens.
    fn advise(&mut self, id: EmpireId) {
        let orders = ai::advisers(self, id);
        self.advising = true;
        for c in orders {
            // The advisers' orders are checked like a person's; one
            // that does not fit is dropped.
            let _ = self.apply(Issuer::Empire(id), &c);
        }
        self.advising = false;
        self.check_treasury(id);
        self.viceroys_run(id);
    }

    /// The viceroys of a person's planets, which are part of their AI player's
    /// run as the turn opens, and make no kept order.
    fn viceroys_run(&mut self, id: EmpireId) {
        if let Some(rules) = self.races.clone() {
            if let Some(e) = self.empires.iter().find(|e| e.id == id) {
                crate::homeworld::run_viceroys(&rules, &mut self.galaxy.systems, e);
            }
        }
    }

    /// The turn opens for a person whose empire the computer had as it did
    /// for everyone else ([`Command::SetController`]): auto-run was stopped,
    /// a save made during one was loaded, or a network player is back. The
    /// original has an AI player's orders in every one of these
    /// (`docs/plans/auto-run-stop-losses.md`). Without them the budget of the
    /// turn before stands, and the military scraps what that does not pay for.
    /// Nothing happens where the turn opened as a person's. Returns the task
    /// forces the advisers formed.
    fn open_turn_for(&mut self, id: EmpireId) -> Vec<Option<moo3_core::TaskForceId>> {
        let person = |e: &Empire| e.alive && e.controller == Controller::Human;
        if !self.empire(id).is_some_and(person) || self.kept_upkeep.iter().any(|k| k.0 == id) {
            return Vec::new();
        }
        let first = self.fleets.task_forces.len();
        self.kept_upkeep.push((id, self.unit_upkeep(id)));
        // As between turns, so that it comes out the same in
        // [`Self::opened_for`].
        let dice = self.dice.take();
        // On turn 1 the military puts a person's first ships together
        // (`0x6383b0`), as the computer never does.
        if let (0, Some(rules)) = (self.turn, self.fleet_rules.clone()) {
            if let Some(e) = self.empires.iter().find(|e| e.id == id) {
                crate::fleet::form_starting_task_forces(&rules, &mut self.fleets, e);
            }
        }
        self.advise(id);
        self.dice = dice;
        let formed = self.fleets.task_forces.iter().skip(first);
        formed.map(|t| Some(t.id)).collect()
    }

    /// The game as it will be for a person whose empire is theirs again by
    /// the [`Command::SetController`] this turn ends with, before any orders of
    /// theirs. For looking at only, as [`Self::with_orders_shown`].
    pub fn opened_for(&self, id: EmpireId) -> GameState {
        let mut seen = self.clone();
        if let Some(e) = seen.empire_mut(id) {
            e.controller = Controller::Human;
        }
        seen.open_turn_for(id);
        seen.reports.clone_from(&self.reports);
        seen
    }

    /// The game with the computer's orders for this turn carried out for `id`,
    /// which it has, before any of the person's who shares the turn with it
    /// ([`Command::ShareTurn`]): the original gives them as the turn opens
    /// (`0x4ac4b0`) and does them at once on the player's own game. For looking
    /// at only, as [`Self::with_orders_shown`]; each task force formed has the
    /// number the turn's orders name it by.
    pub fn opened_by_computer(&self, id: EmpireId, controller: Controller) -> GameState {
        let mut seen = self.clone();
        let mut made = Made::new(self.fleets.task_forces.len());
        let orders = ai::orders(self, id);
        seen.kept_upkeep.push((id, self.unit_upkeep(id)));
        seen.check_treasury(id);
        for mut c in orders {
            let count = seen.fleets.task_forces.len();
            let _ = seen.carry_out(Issuer::Empire(id), &mut c, &mut made);
            if c.forms_task_force() && seen.fleets.task_forces.len() == count {
                seen.fleets.push_none(id);
            }
        }
        seen.viceroys_run(id);
        if let Some(e) = seen.empire_mut(id) {
            e.controller = controller;
        }
        seen.reports.clone_from(&self.reports);
        seen
    }

    /// A copy on which orders are carried out as the advisers' own, to see
    /// what they leave.
    pub(crate) fn advised(&self) -> Self {
        let mut next = self.clone();
        next.advising = true;
        next
    }

    /// Whether a build order of `id` comes from its planets' governors: a
    /// computer's always do, a person's while their advisers' orders are
    /// carried out.
    fn governs(&self, id: EmpireId) -> bool {
        self.advising || self.orders_itself(id)
    }

    /// Whether an order of `id` is the computer's own: it has the empire, and
    /// the order is not the person's who shares the turn with it.
    fn orders_itself(&self, id: EmpireId) -> bool {
        self.by_hand != Some(id)
            && self
                .empire(id)
                .is_some_and(|e| e.controller == crate::empire::Controller::Ai)
    }

    /// The empire's AI keeps a person's order for a planet's tax rate or
    /// spending share for some turns, which holds the viceroy back
    /// (`0x61ce10`).
    fn keep_order(
        &mut self,
        id: EmpireId,
        (star, orbit): (moo3_core::StarId, u8),
        category: Option<u8>,
        value: i64,
        turns: i8,
    ) {
        if let Some(e) = self.empire_mut(id) {
            let ability = e.ruler.as_ref().map(|r| r.ability);
            crate::government::keep_order(
                &mut e.kept_orders,
                crate::government::KeptOrder {
                    star,
                    orbit,
                    category,
                    value,
                    weight: crate::government::kept_weight(ability),
                    turns,
                },
            );
        }
    }

    /// A random stream of this turn's diplomacy, the same for everyone who
    /// asks with the same key.
    pub(crate) fn diplomacy_rng(&self, key: &[u64]) -> GameRng {
        let mut full = vec![self.turn_key(), streams::DIPLOMACY];
        full.extend(key);
        GameRng::stream(self.seed, &full)
    }

    /// Send a message with its lists rolled, as the original rolls them the
    /// moment it makes one (slot 0, `0x5b5f20`).
    fn send_message(&mut self, mut m: crate::diplomacy::Message) -> Result<(), String> {
        if let Some(rules) = &self.races {
            let waiting = self.diplomacy.relation(m.from, m.to);
            let waiting = waiting.and_then(|r| r.side(m.to));
            let waiting = waiting.map_or(0, |s| s.inbox.len() as u64);
            let key = [5, u64::from(m.from.0), u64::from(m.to.0), waiting];
            m.roll_lists(
                &self.past.diplomacy(&rules.diplomacy),
                &mut self.diplomacy_rng(&key),
            );
        }
        self.diplomacy.send(m)
    }

    /// The turn part of every random stream's key: the turn plus 1, or 0
    /// while a new game is made.
    fn turn_key(&self) -> u64 {
        if self.opening {
            0
        } else {
            u64::from(self.turn) + 1
        }
    }

    /// The turn's shared dice as it starts, from the seed and the turn alone: the
    /// original's shared stream (game `+0xb0`) starts every turn from entry
    /// 0 of the table that `0x4ae660` fills from the saved seeds.
    fn shared_dice(&self) -> GameRng {
        GameRng::stream(self.seed, &[self.turn_key(), streams::SHARED])
    }

    /// The turn's shared dice, for one step to draw from and give back with
    /// [`GameState::keep_dice`]. The steps draw one after another, as in the
    /// original: playing a turn again with the same orders gives the same
    /// turn, and an order that adds or drops a roll shifts every later one.
    ///
    /// A step inside the one that holds them (a capital that falls to a
    /// random event) draws from a branch of its own.
    fn take_dice(&mut self) -> GameRng {
        let dice = self.dice.take().unwrap_or_else(|| self.shared_dice());
        self.dice = Some(dice.branch());
        dice
    }

    fn keep_dice(&mut self, dice: GameRng) {
        self.dice = Some(dice);
    }

    /// A random stream for this turn, subsystem and object.
    pub fn rng(&self, stream: u64, object: u64) -> GameRng {
        GameRng::stream(self.seed, &[self.turn_key(), stream, object])
    }

    /// Run one turn with no orders from anyone but the AI.
    pub fn advance_turn(&mut self) -> TurnReport {
        self.advance(&[])
    }

    /// [`Self::advance`] by an earlier build's rules, for a saved turn that
    /// was played by them.
    pub fn advance_by(&mut self, orders: &[CommandBuffer], past: PastRules) -> TurnReport {
        self.past = past;
        self.read_races_by(past);
        let report = self.advance(orders);
        self.past = PastRules::default();
        self.read_races_by(self.past);
        report
    }

    /// Have the race rules read as `past` has them
    /// ([`RaceRules::moons_share_specials`], [`RaceRules::read_tables`],
    /// [`crate::research::ResearchRules::antaran_opens`]).
    fn read_races_by(&mut self, past: PastRules) {
        let by = past.moons_share_specials;
        if let Some(races) = self.races.as_mut() {
            if races.moons_share_specials != by {
                Arc::make_mut(races).moons_share_specials = by;
            }
            if races.tables_by_file != past.tables_by_file {
                Arc::make_mut(races).read_tables(past.tables_by_file);
            }
            if races.research.antaran_opens != past.antaran_field_opens {
                Arc::make_mut(races).research.antaran_opens = past.antaran_field_opens;
            }
        }
    }

    /// Run one turn. `orders` may come in any order; they are sorted by
    /// issuer here, so every machine applies them identically.
    pub fn advance(&mut self, orders: &[CommandBuffer]) -> TurnReport {
        self.rename_peoples(self.past.peoples_by_race);
        // The turn's ageing clears what loading counted twice.
        self.loaded = false;
        // And it works every planet's unrest state out again (`0x699630`).
        let planets = self.galaxy.systems.iter_mut().flatten();
        for p in planets.flat_map(|s| &mut s.planets) {
            p.standing.just_fallen = false;
            if self.past.stations_guard_all {
                p.standing.worth = None;
            }
            // The map is read anew from the snapshot (`0x4ac0a0`), without
            // what its regions remembered.
            for r in &mut p.body.regions {
                r.remembered = None;
            }
        }
        // What was told as the turn opened went with its SitRep, which the
        // original empties as the turn ends (`0x4d0760`, `0x587ca0`). Only a
        // game just made or loaded still has any here.
        self.reports.clear();
        let first_draw = moo3_core::rng::draws();
        // Which of the original's steps each report belongs to.
        let mut steps = Steps::default();
        let mut report = TurnReport {
            turn: self.turn,
            phases: Vec::with_capacity(Phase::ALL.len()),
            applied: Vec::new(),
            rejected: Vec::new(),
            battles: Vec::new(),
            schedule: Vec::new(),
            attacks: Vec::new(),
            ground: Vec::new(),
            reports: Vec::new(),
            movies: Vec::new(),
            hash: StateHash {
                full: 0,
                parts: Vec::new(),
                empires: Vec::new(),
                draws: 0,
            },
        };
        self.dice = Some(self.shared_dice());
        self.diplomacy.reset_trade();
        let mut conflicts = Vec::new();
        // How every battle was set up, those between computers too.
        let mut planned = Vec::new();
        self.forget_ruins();
        // What the planets spent before the battles, for the ageing.
        let mut spent = None;
        let mut owners = self.owners();
        let mut known = self.empires.len();
        for phase in Phase::ALL {
            match phase {
                Phase::ApplyOrders => {
                    self.apply_orders(orders, &mut report, &mut steps);
                    spent = self.spend_budgets(&mut steps);
                }
                // Filled in as the systems are built (plan 3.4 onward).
                Phase::AgeGalaxy => {
                    self.age_galaxy(&mut steps, spent.take());
                    // Each empire's AI ages the orders it keeps, this turn's
                    // too (empire slot 44, `0x6737c4`): the viceroys of the
                    // turn that opens next see them as the autosave has them.
                    if !self.past.before_kept_orders {
                        self.age_kept_orders();
                    }
                }
                Phase::FindBattles => {
                    // Before the battles too (turn step 8).
                    self.clear_lost_task_forces();
                    if !self.skip.space_battles {
                        conflicts = crate::battle::find_battles(self);
                    }
                }
                Phase::SpaceCombat => {
                    let (battles, schedule) =
                        crate::battle::fight_scheduled_battles(self, &conflicts);
                    crate::blockade::set(&mut self.galaxy.systems, &battles);
                    if !self.past.battles_let_wars_lapse {
                        self.diplomacy.note_battles(&battles);
                    }
                    report.battles = battles;
                    report.schedule = schedule.iter().filter(|s| s.person).cloned().collect();
                    planned = schedule;
                    self.file_research_requests(&report.battles);
                    for b in &report.battles {
                        let assault = self.assault(b, &planned);
                        self.reports.extend(crate::reports::battle(b, assault));
                    }
                    if self.past.strikes_at_target_only {
                        self.smackdown_arrivals(&mut report);
                    }
                }
                Phase::GroundCombat => {
                    if !self.skip.ground_battles {
                        report.ground = crate::ground::fight_ground_battles(self);
                        if self.laws_act() {
                            let sides = report.ground.iter().flat_map(|g| {
                                let sides = g.empires.into_iter().zip(g.special);
                                sides.filter(|(_, used)| used.contains(&true))
                            });
                            self.weapons_used.extend(sides);
                        }
                    }
                    let told = report.ground.iter().flat_map(crate::reports::ground);
                    self.reports.extend(told);
                    self.capture_technologies(&report.ground);
                    // The turn's last state step (slot 18): every empire's
                    // capital check.
                    self.replace_capitals();
                }
                Phase::Bombardment => {
                    crate::ground::bombard_planets(self);
                    report.attacks = crate::bombardment::phase(self, &report.battles, &planned);
                    self.fleets.emptied.clear();
                    self.fleets.defended.clear();
                }
                Phase::EmpirePhases => {
                    steps.at(Step::Fighting, &self.reports);
                    self.spy_phases();
                }
            }
            self.new_rates(&owners);
            let now = self.owners();
            crate::trade_stars::note_shared(&mut self.empires, &owners, &now, known);
            crate::frontier::update(
                &self.galaxy,
                &mut self.fog,
                &mut self.empires,
                &owners,
                &now,
                known,
            );
            known = self.empires.len();
            owners = now;
            report.phases.push(phase);
        }
        steps.at(Step::After, &self.reports);
        self.deaths();
        self.dice = None;
        self.hand_over_empires(&report);
        self.turn += 1;
        self.open_turn();
        self.draws = moo3_core::rng::draws().wrapping_sub(first_draw);
        report.turn = self.turn;
        report.hash = self.state_hash();
        // Only the empires hear them: the Guardian finds its planet's
        // specials too, but no one plays it.
        let mut reports = steps.sort(std::mem::take(&mut self.reports));
        reports.retain(|r| self.empires.iter().any(|e| e.id == r.empire));
        report.reports = reports;
        self.movies.append(&mut self.antarans.movies);
        report.movies = std::mem::take(&mut self.movies);
        report
    }

    /// The planet a battle was fought for, if it was for one: the combat
    /// scheduler's entry for the same star and sides says which.
    fn assault(
        &self,
        b: &crate::battle::BattleRecord,
        schedule: &[crate::battle_missions::Scheduled],
    ) -> Option<crate::reports::Assault> {
        use crate::battle_missions::Came;
        let s = schedule
            .iter()
            .find(|s| s.star == b.star && s.empires == b.empires)?;
        if !self.pairs_missions(&s.sides) {
            return None;
        }
        let (i, open) = match s.came {
            Came::Fought(Some(i)) => (i, false),
            Came::Won(_, i) => (i, true),
            _ => return None,
        };
        let system = self.galaxy.systems.get(b.star.0 as usize)?.as_ref()?;
        let planet = system.planets.get(i)?;
        Some(crate::reports::Assault {
            orbit: planet.orbit,
            defender: s.side_of(planet.owner?)?,
            defenceless: planet.owner.filter(|_| open),
        })
    }

    /// Whether only battles that came to a fight count against a side, and only
    /// ships still there count in a star's later battle: version 1.3's rule
    /// (bugs 108 and 220 of `docs/original-bugs.md`).
    pub(crate) fn only_battles_fought_count(&self) -> bool {
        !self.edition.is_original() && !self.past.called_off_counts_as_lost
    }

    /// Whether an empire is a person's to the computer players and in the
    /// setting up of battles: one a person has, or the game's own player's while
    /// the computer has it under auto-run ([`crate::Empire::auto_run`]), which
    /// the original tells by the local player's number, not by who plays it.
    pub(crate) fn plays_as_person(&self, e: &crate::Empire) -> bool {
        e.controller == crate::Controller::Human
            || (e.auto_run && !self.past.auto_run_battles_unpaired)
    }

    /// Whether the two sides' missions in a battle are paired before it
    /// ([`crate::battle_missions::pair`]), so that the fight may be called off:
    /// with an empire in it that [plays as a person](Self::plays_as_person).
    /// Under auto-run the original cedes its player's battles (`0x4da610`,
    /// `0x475350`), and a ceded battle is paired like any other of a person's.
    pub(crate) fn pairs_missions(&self, sides: &[Vec<EmpireId>; 2]) -> bool {
        let mut all = sides.iter().flatten();
        all.any(|&o| self.empire(o).is_some_and(|e| self.plays_as_person(e)))
    }

    /// Give each empire what the planet specials it found give
    /// ([`crate::specials::reward`]), as the original does the moment it
    /// finds them.
    pub(crate) fn pay_discoveries(&mut self) {
        self.free_guardians();
        let races = self.races.clone();
        let mut rng = self.take_dice();
        let reports = crate::specials::pay(
            &mut self.fog.found,
            &mut self.empires,
            &mut self.events,
            &mut self.antarans,
            races.as_deref().map_or(&[][..], |r| &r.special_events[..]),
            &mut self.galaxy.systems,
            races.as_deref(),
            self.past.splinters_join_at_once,
            &mut rng,
        );
        self.keep_dice(rng);
        self.reports.extend(reports);
    }

    /// Found Guardian planets left with no Guardian ship and no troops
    /// are freed (`tSpecGuardian` slot 16, run when one is found and from
    /// each planet's end-of-turn step; the port runs it whenever finds are
    /// paid, which follows both): lost to no one (`0x6a2c40(2, 0xff)`,
    /// each region's owner cleared), and the artifact it keeps goes to
    /// every empire with a task force at the star (`0x6c62b0`: taken,
    /// [`crate::specials::Found::Artifact`]). The Antaran win it checks
    /// for (`0x464dd0`) comes with research, as for every other artifact.
    pub fn free_guardians(&mut self) {
        let freed = crate::guardian::freed(&mut self.galaxy.systems, &self.fleets);
        for f in freed {
            self.abandon(f.star, f.orbit, crate::breakaway::reason::DEPOPULATED);
            if usize::from(f.artifact) < crate::antarans::ARTIFACTS {
                for e in crate::guardian::present(&self.fleets, f.star) {
                    self.fog
                        .found
                        .push((e, crate::specials::Found::Artifact(f.artifact)));
                }
            }
        }
    }

    /// Who owns each planet, star by star.
    fn owners(&self) -> Vec<Vec<Option<EmpireId>>> {
        let systems = self.galaxy.systems.iter();
        systems
            .map(|s| s.iter().flat_map(|s| &s.planets).map(|p| p.owner).collect())
            .collect()
    }

    /// A planet with a new owner since `before` starts at its planet share
    /// of the taxes (empire slot 89, `+0xb0`), however it was taken:
    /// settled, conquered or gone over (planet slot 138, `0x693c90`).
    ///
    /// The colony also notes the turn (colony `+0x78`, the ownership check
    /// `0x69c8b0`): settled from nobody it is new, taken in a ground battle
    /// conquered, and lost it keeps neither mark (see [`crate::classes`]).
    /// Given away or exchanged, it keeps its turn and its marks; one in
    /// revolt had them set as it went ([`GameState::revolts`]).
    fn new_rates(&mut self, before: &[Vec<Option<EmpireId>>]) {
        // As a game is made the original's counter is at 1 already.
        let now = self.original_turn() - u16::from(self.opening);
        for (system, before) in self.galaxy.systems.iter_mut().zip(before) {
            let planets = system.iter_mut().flat_map(|s| &mut s.planets);
            for (p, was) in planets.zip(before).filter(|(p, was)| p.owner != **was) {
                let owner = p.owner.and_then(|o| self.empires.get(o.0 as usize));
                if let Some(e) = owner {
                    p.tax_rate = e.taxes.planet;
                }
                match p.owner {
                    Some(_) => {
                        let fell = p.standing.just_fallen || self.past.gifts_count_as_conquests;
                        if was.is_none() || fell {
                            p.standing.taken(now, was.is_some());
                        }
                    }
                    None => {
                        p.standing.lost();
                        p.leader = None;
                    }
                }
            }
        }
    }

    /// The turn as the original counts it while this turn is played: a
    /// save holds the turn one above [`GameState::turn`], and the
    /// original's counter is already the next save's (colonies settled
    /// in the turn that writes save 30 note turn 30).
    pub(crate) fn original_turn(&self) -> u16 {
        u16::try_from(self.turn.saturating_add(2)).unwrap_or(u16::MAX)
    }

    /// What the turn would class an owned planet as now, whatever class of
    /// its own the player gave it (planet slot `0x49c`). By the worth its last
    /// turn kept, as the original's panels ask it.
    pub fn planet_class(&self, star: usize, orbit: u8) -> Option<[u8; 2]> {
        let system = self.galaxy.systems.get(star)?.as_ref()?;
        let at = system.planets.iter().position(|p| p.orbit == orbit)?;
        self.planet_classes(self.races.as_deref()?, Some((star, at)))
            .first()
            .map(|&(_, _, c)| c)
    }

    /// Keep every owned planet's worth until its next turn
    /// ([`crate::classes::Standing::worth`]). One nobody owns has no turn: it
    /// keeps what it had.
    fn keep_worth(&mut self) {
        let values = crate::planet_value::Valuer::new(self);
        let worth = |(star, s): (usize, &Option<crate::system::StarSystem>)| -> Vec<u32> {
            let planets = s.iter().flat_map(|s| &s.planets);
            let of = |p: &crate::system::Planet| match p.owner {
                Some(_) => values.value(star, p).total(),
                None => p.standing.worth.unwrap_or(0),
            };
            planets.map(of).collect()
        };
        let worths: Vec<Vec<u32>> = self.galaxy.systems.iter().enumerate().map(worth).collect();
        for (s, worths) in self.galaxy.systems.iter_mut().zip(worths) {
            for (p, w) in s.iter_mut().flat_map(|s| &mut s.planets).zip(worths) {
                p.standing.worth = Some(w);
            }
        }
    }

    /// Every owned colony's classes this turn (the planet turn's
    /// `0x6a65b0`, after its value), from what the turn's economy left,
    /// as `(star, planet index, classes)`; or one planet's alone.
    fn planet_classes(
        &self,
        rules: &RaceRules,
        only: Option<(usize, usize)>,
    ) -> Vec<(usize, usize, [u8; 2])> {
        let now = self.original_turn();
        let values = crate::planet_value::Valuer::new(self);
        let worst_state = |p: &crate::system::Planet| {
            p.body
                .regions
                .iter()
                .map(|r| r.unrest_state)
                .max()
                .unwrap_or(0)
        };
        let mut out: Vec<(usize, usize, [u8; 2])> = Vec::new();
        for (star, system) in self.galaxy.systems.iter().enumerate() {
            let Some(system) = system else { continue };
            for (i, p) in system.planets.iter().enumerate() {
                if only.is_some_and(|o| o != (star, i)) {
                    continue;
                }
                let Some(e) = p.owner.and_then(|o| self.empire(o)) else {
                    continue;
                };
                let l = &p.economy;
                let food = crate::governor::Supply {
                    eaten: l.bio_food_needed,
                    industry: l.industry_bio_wanted,
                    produced: l.bio,
                    balance: l.bio_balance,
                }
                .ratio(Fixed::ZERO);
                let s = moo3_core::StarId(star as u32);
                let own = rules
                    .race_for(e.id, e.race)
                    .map(|info| crate::migration::people_of(&info));
                let species = crate::migration::main_people(&p.body.regions, own).map_or(0, |w| {
                    if w.species > 0x15 {
                        0
                    } else {
                        w.species
                    }
                });
                let climate = rules
                    .habitability
                    .iter()
                    .find(|h| h.species == i64::from(species))
                    .map_or(7, |h| {
                        crate::population::climate_class(&rules.population, &p.body, h)
                    });
                let state = worst_state(p);
                let facts = crate::classes::Facts {
                    standing: p.standing,
                    now,
                    capital: e.home == Some(s) && e.capital == Some(p.orbit),
                    revolt: state == 3 || state == 4,
                    food,
                    capital_system: e.home == Some(s),
                    border: crate::capital::border(self, s, e.id),
                    // The one kept (`+0x168`): the turn has just worked it
                    // out ([`Self::keep_worth`]; `None` until network
                    // protocol 100), and a screen asks later, when people
                    // have grown and moved since.
                    value: (p.standing.worth).unwrap_or_else(|| values.value(star, p).total()),
                    minerals: p.body.minerals,
                    biodiversity: p.body.biodiversity,
                    size: u8::try_from(p.body.regions.len()).unwrap_or(u8::MAX),
                    climate,
                };
                out.push((star, i, crate::classes::classify(&facts)));
            }
        }
        out
    }

    /// The New Orions' strike forces at the stars where they fought this
    /// turn reach their planet, as until network protocol 111
    /// ([`PastRules::strikes_at_target_only`]): they bombard it before the
    /// turn's bombardments, the punishment ends and they break up at the
    /// turn's end. Since then it is part of [`crate::bombardment::phase`].
    fn smackdown_arrivals(&mut self, report: &mut TurnReport) {
        let orions = crate::empire::NEW_ORIONS;
        let stars: Vec<moo3_core::StarId> = report
            .battles
            .iter()
            .filter(|b| b.empires.contains(&orions))
            .map(|b| b.star)
            .collect();
        if stars.is_empty() {
            return;
        }
        for c in crate::military_ai::smackdown_arrival(self, orions, Some(&stars)) {
            if self.apply(Issuer::Empire(orions), &c).is_ok() {
                report.applied.push((Issuer::Empire(orions), c));
            }
        }
    }

    /// What the planets' economy reads of each empire, by slot.
    fn economies<'a>(
        (empires, effects): (&'a [Empire], &'a [Vec<crate::modifiers::Entry>]),
        kept_upkeep: &[(EmpireId, i64)],
        past: PastRules,
        opening: bool,
    ) -> Vec<crate::homeworld::EmpireEconomy<'a>> {
        empires
            .iter()
            .zip(effects)
            .map(|(e, fx)| crate::homeworld::EmpireEconomy {
                id: e.id,
                race: e.race,
                government: e.government,
                taxes: e.taxes,
                oppression: e.oppression,
                slave_oppression: e.slave_oppression,
                effects: fx,
                sources: e.unrest_sources(),
                tech: &e.tech,
                holdings: &e.holdings,
                kept_orders: &e.kept_orders,
                // Kept for exactly those whose turn opened as a
                // person's, also when they left since.
                viceroys_ran: kept_upkeep.iter().any(|k| k.0 == e.id),
                conquests_in_battle: past.conquests_in_battle,
                fallen_areas_idle: past.fallen_areas_idle,
                areas_counted_again: past.areas_counted_again,
                factors_after_battles: past.factors_after_battles,
                owners_work_moons: past.before_prompt_footing,
                sites: crate::homeworld::SiteRules::of(&past),
                // Paid with the orders (`pay_budget_items`), which do
                // not come while a game is made.
                military_grants: if e.alive && !opening {
                    e.budget_items[crate::empire::MILITARY_GRANTS].max(0)
                } else {
                    0
                },
            })
            .collect()
    }

    /// Every planet's star, orbit and owner, in the order of the map.
    fn held_planets(&self) -> impl Iterator<Item = crate::homeworld::Held> + '_ {
        let systems = self.galaxy.systems.iter().enumerate();
        systems.flat_map(|(star, s)| {
            let planets = s.iter().flat_map(|s| &s.planets);
            planets.map(move |p| (star, p.orbit, p.owner))
        })
    }

    /// What keeping ships and buildings costs, by [`moo3_data::rules::fleet::upkeep`].
    fn maintenance_rates(&self) -> [Fixed; 10] {
        let rates = self.fleet_rules.as_ref().map(|r| r.maintenance);
        rates.unwrap_or([Fixed::ZERO; 10])
    }

    /// Every planet spends its budget and finishes what it can (planet slot
    /// 45), then its empire's military grants are spent: near the end of the
    /// empires' updates after the orders (slot 78, `0x6777c0`), and so before
    /// the turn's battles. A ship finished now is in them. It reads the
    /// modifiers as the orders left them ([`Self::spend_research`]).
    /// Production comes with the ageing ([`Self::age_galaxy`]).
    fn spend_budgets(&mut self, steps: &mut Steps) -> Option<crate::homeworld::Spent> {
        if self.past.spends_after_battles {
            return None;
        }
        let rules = self.races.clone()?;
        for e in &mut self.empires {
            crate::sharing::hold(&mut e.holdings, e.id, &self.galaxy.systems);
        }
        // The step fills the empires' own lists first (slot 47), so they go
        // by what the orders changed. The Heavy Foot is still last turn's:
        // the saves' planets have paid by that one.
        for e in &mut self.empires {
            e.government_effects = government_effects(&rules, e);
        }
        let labour = self
            .held_planets()
            .zip(self.labour_facts(&rules).into_iter().flatten())
            .collect();
        let effects: Vec<_> = self.empires.iter().map(Empire::effects).collect();
        let economies = Self::economies(
            (&self.empires, &effects),
            &self.kept_upkeep,
            self.past,
            self.opening,
        );
        let rates = self.maintenance_rates();
        let links = crate::homeworld::Links::new(&self.galaxy);
        let mut rng = GameRng::stream(self.seed, &[self.turn_key(), streams::ECONOMY, 0]);
        let stood = crate::homeworld::labourers(&self.galaxy.systems);
        let ground_picks = self.ground_picks_count();
        let mut spent = crate::homeworld::spend(
            &rules,
            &mut self.galaxy.systems,
            &links,
            &economies,
            &crate::homeworld::SpendingFacts {
                building_rate: rates[moo3_data::rules::fleet::upkeep::BUILDINGS],
                stood: &stood,
                garrisons: &crate::fleet::garrison_upkeep(&rates, &self.empires, &self.fleets),
                opening: self.opening,
                old_main_keeps: self.past.before_lost_seats,
                ground_picks,
            },
            &mut rng,
        );
        self.settle_spending(&mut spent.income, steps);
        self.launch_built(&mut spent.income);
        spent.labour = labour;
        Some(spent)
    }

    /// Tells the empires what their planets finished and scrapped, sends new
    /// ground units to their pools and gives back the grants left over.
    fn settle_spending(
        &mut self,
        income: &mut [crate::homeworld::EmpireIncome],
        steps: &mut Steps,
    ) {
        for (e, i) in self.empires.iter_mut().zip(income) {
            steps.at(Step::Spending, &self.reports);
            let mut told = Vec::new();
            for (star, orbit, category) in std::mem::take(&mut i.scrapped) {
                use crate::reports::{kind, Report, Value};
                let kind = match category {
                    crate::spending::IMPROVEMENTS => kind::ECON_MAINT_SCRAP,
                    crate::spending::MILITARY => kind::SECURITY_MAINT_SCRAP,
                    // Told under a name no text has (see `kind`).
                    _ => continue,
                };
                let planet = Value::Planet { star, orbit };
                told.push((star, orbit, Report::new(e.id, kind).value1(planet)));
            }
            let built = |(star, orbit, item, military): &(_, _, _, bool)| {
                let planet = crate::reports::Value::Planet {
                    star: *star,
                    orbit: *orbit,
                };
                crate::reports::built(e.id, planet, item, *military, &e.designs)
            };
            told.extend(i.finished.iter().map(|f| (f.0, f.1, built(f))));
            // The planets spend in the order the empire gained them.
            told.sort_by_key(|&(star, orbit, _)| crate::sharing::place(&e.holdings, star.0, orbit));
            self.reports.extend(told.into_iter().map(|t| t.2));
            steps.at(Step::Grants, &self.reports);
            self.reports.extend(i.granted.iter().map(built));
            // New ground units join the pool (empire slot 231), where
            // they train once with the rest of it, further on this turn
            // (`train_pool`).
            for mut unit in std::mem::take(&mut i.recruits) {
                if self.past.recruits_train_twice {
                    unit.train(crate::ground::Duty::Pool);
                }
                crate::ground::return_to_pool(&mut e.troop_pool, unit);
            }
            // What its planets could not keep up.
            for ship in std::mem::take(&mut i.scrapped_ships) {
                if let Some(s) = self.fleets.ships.get_mut(ship) {
                    s.gone = true;
                    s.task_force = None;
                }
            }
            // The military grants nothing was left to build with go
            // back at once, so the ageing starts with them.
            if i.grants_left > 0 {
                e.treasury = e.treasury.saturating_add(i.grants_left);
                e.ledger.start_treasury = e.ledger.start_treasury.saturating_add(i.grants_left);
                e.ledger.debt_interest = debt_interest(e, e.ledger.start_treasury);
            }
        }
    }

    /// Finished ship queue items become ships at their star, or in the
    /// reserve.
    fn launch_built(&mut self, income: &mut [crate::homeworld::EmpireIncome]) {
        let of = self.empires.iter().map(|e| e.id).zip(income);
        let built: Vec<_> = of
            .flat_map(|(id, i)| {
                std::mem::take(&mut i.built)
                    .into_iter()
                    .map(move |b| (id, b))
            })
            .collect();
        for (owner, (star, orbit, item, crew)) in built {
            let kind = self.design(owner, item.design).map(|d| d.kind);
            let home = self.empire(owner).and_then(|e| e.home);
            let star = match home {
                Some(home) if kind == Some(crate::fleet::HullKind::Star) => home,
                _ => star,
            };
            let orbital = kind == Some(crate::fleet::HullKind::Orbital);
            let orbit = orbital.then_some(orbit);
            crate::fleet::launch(&mut self.fleets, owner, (star, orbit), &item, crew);
        }
    }

    /// The task forces marked by order 79 are disbanded and those marked by
    /// order 77 scrapped, in their sectors' turn (slot 45, `0x6c34a0`), before
    /// anything moves or fights.
    fn end_marked_task_forces(&mut self, steps: &mut Steps) {
        steps.at(Step::Disbands, &self.reports);
        // Task forces marked by order 79 are disbanded (the sectors'
        // turns, `0x6c34a0`, `0x49c460`): their ships go back to the
        // empire. One marked by order 77 and not 79 is scrapped
        // (`0x49c5c0`): its owner is paid for its ships and troops.
        let rules = self.fleet_rules.clone();
        for i in 0..self.fleets.task_forces.len() {
            let tf = &self.fleets.task_forces[i];
            if tf.scrapping && !tf.disbanding {
                let owner = tf.owner;
                self.end_settling(i);
                let (Some(rules), Some(e)) = (
                    rules.as_deref(),
                    self.empires.iter_mut().find(|e| e.id == owner),
                ) else {
                    continue;
                };
                let cut =
                    crate::force_cuts::scrap_task_force(rules, &e.designs, &mut self.fleets, i);
                e.treasury = e.treasury.saturating_add(cut.refund);
                continue;
            }
            self.fleets.task_forces[i].scrapping = false;
            if std::mem::take(&mut self.fleets.task_forces[i].disbanding) {
                self.break_up_task_force(i);
            }
        }
    }

    /// Disbands a task force at once (`0x49c460`): its ships go back to the
    /// empire.
    pub(crate) fn break_up_task_force(&mut self, i: usize) {
        let regroup = self.regroup_table();
        let before = self.reports.len();
        self.disband_told(i, &regroup);
        let told = self.reports.len() - before;
        // The forces aboard break up, the last first (`0x49a340`,
        // `0x59d920`): their units go back to the pool to regroup.
        let tf = &mut self.fleets.task_forces[i];
        let owner = tf.owner;
        if let Some(e) = self.empires.iter_mut().find(|e| e.id == owner) {
            for force in std::mem::take(&mut tf.troops).into_iter().rev() {
                let reports = &mut self.reports;
                crate::ground::disband_force(&mut e.troop_pool, force, reports);
            }
        }
        // They are told of before the task force itself.
        self.reports[before..].rotate_left(told);
    }

    /// Ground forces on planets marked by order 78 break up, at the end of
    /// their sector's turn (slot 45, `0x6c34a0`).
    fn break_up_marked_forces(&mut self) {
        let mut pools: Vec<(EmpireId, &mut Vec<Option<crate::ground::Trooper>>)> = self
            .empires
            .iter_mut()
            .map(|e| (e.id, &mut e.troop_pool))
            .collect();
        let planets = self.galaxy.systems.iter_mut().flatten();
        for planet in planets.flat_map(|s| s.planets.iter_mut()) {
            crate::ground::break_up_marked(&mut planet.troops, &mut pools, &mut self.reports);
        }
    }

    /// Found ruins put what they give on their finders' own lists
    /// ([`crate::specials::ruin_effects`]), as the galaxy's modifier lists are
    /// filled again.
    fn feed_finders(&mut self) {
        for (id, entry) in crate::specials::ruin_effects(&self.galaxy.systems) {
            if let Some(e) = self.empires.iter_mut().find(|e| e.id == id) {
                e.own_effects.push(entry);
            }
        }
    }

    /// Slot 44 marks each empire that may settle from the next turn on
    /// (`0x6736f0`), before this turn's ships explore
    /// ([`crate::ai::may_settle`]).
    fn mark_may_settle(&mut self) {
        if self.past.settles_by_map {
            return;
        }
        for i in 0..self.empires.len() {
            let e = &self.empires[i];
            if e.alive && !e.may_settle && crate::ai::neighbours_explored(self, e.id) {
                self.empires[i].may_settle = true;
            }
        }
    }

    /// Production, growth and research; only growth so far.
    fn age_galaxy(&mut self, steps: &mut Steps, spent: Option<crate::homeworld::Spent>) {
        // First of all, what every empire sees (`0x4a38f0`).
        self.fleets.seen = match self.past.sees_unexplored_lanes {
            true => Vec::new(),
            false => crate::sight::scan(self),
        };
        // Each empire's own modifier list empties first (slot 49,
        // `0x6781f0`), taking what specials found last turn gave.
        for e in &mut self.empires {
            e.own_effects.clear();
        }
        // Random events come before the empires' turns (`0x6baba0`).
        steps.at(Step::Events, &self.reports);
        self.random_events();
        // Then the galaxy's modifier lists are rebuilt (`0x4ac140`).
        self.feed_finders();
        steps.at(Step::Expeditions, &self.reports);
        self.expeditions();
        if self.past.disbands_after_battles {
            self.end_marked_task_forces(steps);
        }
        // Every force's units train, on planets and aboard task forces,
        // before the empires' turns see to their pools.
        for tf in &mut self.fleets.task_forces {
            tf.troops.iter_mut().for_each(crate::ground::train_force);
        }
        let planets = self.galaxy.systems.iter_mut().flatten();
        for planet in planets.flat_map(|s| s.planets.iter_mut()) {
            let troops = planet.troops.iter_mut();
            troops.for_each(crate::ground::train_force);
        }
        if self.past.disbands_after_battles {
            self.break_up_marked_forces();
        }
        // Each empire's turn (slot 44) counts its reserve ships' wait down,
        // then its troop pool's.
        let alive: Vec<EmpireId> = self
            .empires
            .iter()
            .filter(|e| e.alive)
            .map(|e| e.id)
            .collect();
        let repairs_held = self.repairs_held();
        for s in self
            .fleets
            .ships
            .iter_mut()
            .filter(|s| !s.gone && s.task_force.is_none() && alive.contains(&s.owner))
        {
            let held = repairs_held.iter().filter(|h| h.0 == s.owner).map(|h| h.1);
            if s.regroup > 0 {
                let longest = s.regroup.max(crate::fleet::LONGEST_REGROUP);
                s.regroup = s.regroup.saturating_add(held.sum()).min(longest);
            }
            s.regroup = s.regroup.saturating_sub(1);
        }
        for e in self.empires.iter_mut().filter(|e| e.alive) {
            crate::ground::regroup_pool(&mut e.troop_pool);
        }
        self.mark_may_settle();
        // Slot 44 also counts the New Orions' turns since a punishment.
        if let Some(e) = self
            .empire_mut(crate::empire::NEW_ORIONS)
            .filter(|e| e.alive)
        {
            e.smackdowns += 1;
        }
        // The turn's modifier lists take the ecosystems as they are.
        for p in self
            .galaxy
            .systems
            .iter_mut()
            .flatten()
            .flat_map(|s| &mut s.planets)
        {
            for r in &mut p.body.regions {
                r.eco_new = 0;
            }
        }
        // The planets nobody owns as the turn's modifier lists are built
        // (`0x4ac140`): one settled later in the turn keeps those lists
        // until the next.
        let unowned: Vec<(moo3_core::StarId, u8)> = self
            .galaxy
            .systems
            .iter()
            .enumerate()
            .flat_map(|(i, s)| {
                s.iter()
                    .flat_map(|s| &s.planets)
                    .filter(|p| p.owner.is_none())
                    .map(move |p| (moo3_core::StarId(i as u32), p.orbit))
            })
            .collect();
        // Those of them where nobody lives.
        let mut bare = unowned.clone();
        bare.retain(|&(star, orbit)| {
            let system = self.galaxy.systems[star.0 as usize].as_ref();
            let mut planets = system.iter().flat_map(|s| &s.planets);
            planets.any(|p| {
                let mut regions = p.body.regions.iter();
                p.orbit == orbit && regions.all(|r| r.population == Fixed::ZERO)
            })
        });
        let races = self.races.clone();
        let mut restless = Vec::new();
        if let Some(rules) = &races {
            if !self.senate.ignored.is_empty() {
                let parties = self.parties(rules);
                self.senate.resent_ignored(&mut self.diplomacy, &parties);
            }
            // Every empire's AI (`tAIEmpire`, run for people too) orders a
            // ruler for an empty ruler's place (order 82, three seeds) and a
            // plain leader for its second place (order 83).
            let mut ai_rng = GameRng::stream(self.seed, &[self.turn_key(), streams::ECONOMY, 3]);
            for e in self.empires.iter_mut().filter(|e| e.alive) {
                let Some(info) = rules.race_for(e.id, e.race) else {
                    continue;
                };
                let cx = |job| crate::leaders::Context {
                    job,
                    species: usize::try_from(info.race.species).unwrap_or(0),
                    government: usize::from(e.government),
                    oppression: usize::try_from(e.oppression.clamp(0, 10)).unwrap_or(0),
                };
                if e.ruler.is_none() {
                    let seeds = crate::leaders::ruler_seeds(&mut ai_rng);
                    e.ruler = Some(crate::leaders::roll_ruler(
                        &rules.leaders,
                        &rules.names,
                        (info.race.species, info.race.race),
                        &cx(crate::leaders::RULER_JOB),
                        seeds,
                    ));
                }
                if e.deputy.is_none() {
                    e.deputy = Some(crate::leaders::plain_leader(
                        &rules.leaders,
                        &cx(crate::leaders::JobKind::Admin),
                    ));
                }
                // Then its ministries order plain leaders for their own
                // empty jobs the same way.
                e.jobs.fill(&rules.leaders, cx);
            }
            // Each empire's turn starts with its intelligence office (slot
            // 44 calls office slot 11): edges, risks and spies' luck.
            steps.at(Step::Officers, &self.reports);
            let mut spy_rng = self.take_dice();
            Self::spies_start_turn(
                rules,
                (
                    &self.empires,
                    &self.diplomacy,
                    &mut self.spies,
                    &self.events,
                ),
                &mut self.reports,
                &mut spy_rng,
            );
            self.keep_dice(spy_rng);
            // The events' effects (`0x6baf20`), then it ages its entourage.
            // The senate's laws come just before (`0x4ac140`), but in the
            // original never add their modifiers (original bug 125).
            Self::apply_events(&self.events, &mut self.empires, &mut self.galaxy.systems);
            self.apply_laws(&rules.senate);
            self.apply_spy_effects();
            // The lists are filled before a leader dies (slot 47, then slot
            // 44), so its effects last this turn out.
            for e in &mut self.empires {
                e.leader_effects = crate::leaders::modifiers(&rules.leaders, &e.entourage);
                for leader in crate::leaders::age(&mut e.entourage) {
                    if self.past.leaders_untouched || crate::leaders::tells_of_end(&leader) {
                        self.reports.push(crate::leaders::died(e.id, &leader));
                    }
                }
                if self.past.leaders_go_at_once {
                    e.leader_effects = crate::leaders::modifiers(&rules.leaders, &e.entourage);
                }
                // Then the empire's own (slot 47).
                e.government_effects = government_effects(rules, e);
                // Then its main turn starts by counting the turns since
                // its government changed (slot 44, `+0x94`).
                e.government_turns = e.government_turns.saturating_add(1);
                // It keeps the treasury it starts with (`+0x148`) for the
                // ledger, and the interest on it when in debt (slot 302,
                // the first thing slot 77 does).
                e.ledger.start_treasury = e.treasury;
                e.ledger.debt_interest = debt_interest(e, e.treasury);
            }
            // Systems gained since the last turn; the lost ones stay.
            for i in 0..self.empires.len() {
                for star in self.system_order(self.empires[i].id) {
                    let list = &mut self.empires[i].systems;
                    if !list.contains(&star) {
                        list.push(star);
                    }
                }
            }
            crate::trade_stars::note_near(&mut self.empires, &self.galaxy);
            // Each empire's forced labour (`0x6838d0`) comes before its
            // planets' turns.
            let mut facts = self.labour_facts(rules);
            if let Some(spent) = &spent {
                // An area finished this turn is not staffed until the next
                // (area `+0x28`), so it has no room for labourers yet. A
                // planet taken since goes by its new owner's.
                let now = facts.iter_mut().flatten().zip(self.held_planets());
                for ((facts, at), (then, before)) in now.zip(&spent.labour) {
                    if at == *then {
                        facts.clone_from(before);
                    }
                }
            }
            let stood = crate::homeworld::labourers(&self.galaxy.systems);
            let mut labour_rng = self.take_dice();
            Self::forced_labour(
                rules,
                &facts,
                &mut self.galaxy.systems,
                &mut self.empires,
                &mut labour_rng,
            );
            self.keep_dice(labour_rng);
            // Then slot 267 sums the empire's accounts, and what its own
            // labourers made (slot 332, `+0x654`) goes into the treasury
            // (slot 276).
            for e in self.empires.iter_mut().filter(|e| e.alive) {
                e.labour_income = crate::labour::economy_income(&e.labourers);
                e.treasury = e.treasury.saturating_add(e.labour_income);
            }
            Self::heavy_feet(rules, &self.galaxy, &mut self.empires);
            let effects: Vec<Vec<crate::modifiers::Entry>> =
                self.empires.iter().map(Empire::effects).collect();
            // The planet turn ends with the debt step (`0x6ad060`), at
            // the owner's debt rate.
            let rates: Vec<(EmpireId, Fixed)> = self
                .empires
                .iter()
                .map(|e| (e.id, crate::spending::empire_debt_rate(e)))
                .collect();
            for planet in self
                .galaxy
                .systems
                .iter_mut()
                .flatten()
                .flat_map(|s| s.planets.iter_mut())
                .filter(|p| p.owner.is_some())
            {
                let rate = rates
                    .iter()
                    .find(|(id, _)| Some(*id) == planet.owner)
                    .map_or_else(crate::spending::debt_rate, |r| r.1);
                crate::spending::pay_interest(&mut planet.budget, rate);
            }
            for e in self.empires.iter_mut() {
                crate::sharing::hold(&mut e.holdings, e.id, &self.galaxy.systems);
            }
            // Piracy counts the ships left after the turn's battles. The
            // original's turn counter starts at 1, the port's at 0.
            let piracy = if self.turn >= 1 {
                crate::piracy::piracy(self)
            } else {
                Vec::new()
            };
            // Unrest rolls on these, the planets' own steps on theirs.
            let mut shared = self.take_dice();
            let economies = Self::economies(
                (&self.empires, &effects),
                &self.kept_upkeep,
                self.past,
                self.opening,
            );
            let rates = self.maintenance_rates();
            let garrisons = crate::fleet::garrison_upkeep(&rates, &self.empires, &self.fleets);
            let lifted = crate::blockade::lifted(self, || self.landed_fleets(rules));
            let mut rng = GameRng::stream(self.seed, &[self.turn_key(), streams::ECONOMY, 0]);
            let links = crate::homeworld::Links::new(&self.galaxy);
            let calmed = std::mem::take(&mut self.calmed);
            let settled = spent.is_some();
            let ground_picks = self.ground_picks_count();
            let (mut income, unsettled) = crate::homeworld::produce(
                rules,
                &mut self.galaxy.systems,
                &links,
                &economies,
                &calmed,
                crate::homeworld::TurnFacts {
                    unrest_first: self.past.unrest_before_work,
                    listed_idle: self.past.listed_regions_idle,
                    spending: crate::homeworld::SpendingFacts {
                        building_rate: rates[moo3_data::rules::fleet::upkeep::BUILDINGS],
                        stood: &stood,
                        garrisons: &garrisons,
                        opening: self.opening,
                        old_main_keeps: self.past.before_lost_seats,
                        ground_picks,
                    },
                    spent,
                    fallen: &self.ground.fallen,
                    lanes: &self.galaxy.lanes,
                    offroad: &self.galaxy.offroad,
                    wormholes: if self.past.wormholes_untraded {
                        &[]
                    } else {
                        &self.galaxy.wormholes
                    },
                    lifted: &lifted,
                    // 1 for empires with no record (`0x5be700`).
                    relation: &|a, b| {
                        let r = self.diplomacy.relation(a, b);
                        r.map_or(Fixed::ONE, |r| r.trade_mult)
                    },
                    piracy: &piracy,
                    built_guard: &|id, item| {
                        self.empires
                            .iter()
                            .find(|e| e.id == id)
                            .and_then(|e| e.designs.get(usize::from(item.design)))
                            .map_or(0, |d| {
                                crate::piracy::built_guard(d.kind, d.hull_size, item.count)
                            })
                    },
                },
                (&mut rng, &mut shared),
            );
            self.keep_dice(shared);
            restless = unsettled;
            if !settled {
                self.settle_spending(&mut income, steps);
            }
            for (e, i) in self.empires.iter_mut().zip(&income) {
                steps.at(Step::Stars, &self.reports);
                for &(star, orbit, count) in &i.revolts {
                    use crate::reports::{kind, Report, Value};
                    self.reports.push(
                        Report::new(e.id, kind::REVOLT_DESTROY_BUILDINGS)
                            .value1(Value::Planet { star, orbit })
                            .value2(Value::Number(i64::from(count))),
                    );
                }
                e.treasury = e.treasury.saturating_add(i.taxes);
                e.ledger.taxes = i.taxes;
                (e.ledger.gross_product, e.ledger.trade) = i.worked;
                // The planets' gifts reach the treasury at the end of slot
                // 77 (`+0x32c`), and the ledger shows the next ones
                // (`+0x330`, empire slot 26).
                e.treasury = e.treasury.saturating_add(i.gifts);
                e.ledger.planet_gifts = i.planned_gifts;
                let mut mods = rules
                    .race_for(e.id, e.race)
                    .map(|i| tech_modifiers(i.race))
                    .unwrap_or_default();
                mods.0.extend(e.effects());
                // The empire's points (slot 77): what its planets bought,
                // plus what the budget's additional research buys at the
                // empire's `OverRsch` price level (`0x677440`).
                let level =
                    usize::try_from(mods.add(crate::modifiers::Tag::new("OverRsch")).round())
                        .unwrap_or(0);
                let extra = crate::spending::additional_research(
                    &rules.dea.overdrive_research,
                    level,
                    i.research_capacity.trunc(),
                    &i.research_tiers,
                    e.budget_items[crate::empire::ADDITIONAL_RESEARCH],
                );
                // Plus the `AddReseE` adds on the empire's lists, truncated
                // (found ruins), at least 0.
                let ruins = mods.add(crate::modifiers::Tag::new("AddReseE")).trunc();
                // The diplomacy step adds the senate's trade and research
                // agreements (slot 307); the next turn's step after the
                // orders spends it all ([`Self::spend_research`]).
                e.research = (i.research + extra + ruins).max(0);
                e.research_brought = 0;
            }
            // Late in the planet turn its worth is worked out and kept
            // (`0x6a79e0`), before the people grow and move.
            if !self.past.stations_guard_all {
                self.keep_worth();
            }
            // The planet turn ends with the colonies' classes (`0x6a65b0`),
            // before ships land and settle new ones.
            for (star, i, classes) in self.planet_classes(rules, None) {
                if let Some(Some(system)) = self.galaxy.systems.get_mut(star) {
                    system.planets[i].standing.set(classes);
                }
            }
            self.launch_built(&mut income);
            // A repeating queue orders what it finished again, as its
            // owner (order 61, posted for the next orders): a design
            // deleted since, or a unit type no longer known, is refused,
            // as the original finds it missing from what the planet can
            // build (`0x666650`).
            let owners: Vec<_> = self.empires.iter().map(|e| e.id).collect();
            for (owner, i) in owners.into_iter().zip(income) {
                for command in i.repeats {
                    let _ = self.apply(Issuer::Empire(owner), &command);
                }
            }
            // Colony and outpost ships land once the planets have had
            // their turn (`tSector` slot 44 runs the planets first).
            if let Some(fleet) = &self.fleet_rules {
                let empires: Vec<_> = self
                    .empires
                    .iter()
                    .map(|e| crate::colonize::EmpireView {
                        race: e.race,
                        designs: &e.designs,
                        settles: e.controller == Controller::Ai || e.auto_colonize,
                    })
                    .collect();
                let (told, landings) = crate::colonize::land_colonies(
                    &mut self.fleets,
                    &mut self.galaxy.systems,
                    &empires,
                    rules,
                    &fleet.colonists,
                    &self.diplomacy,
                    &self.past,
                );
                steps.at(Step::TaskForceShips, &self.reports);
                self.reports.extend(told);
                let landed = crate::colonize::land_system_ships(
                    &mut self.fleets,
                    &mut self.galaxy.systems,
                    &empires,
                    rules,
                    &fleet.colonists,
                    &self.diplomacy,
                    &self.past,
                );
                steps.at(Step::SystemShips, &self.reports);
                self.reports.extend(landed);
                for l in &landings {
                    self.note_landing(l);
                }
            }
            if !self.past.contact_by_lanes {
                crate::diplomacy::mark_seen(&mut self.diplomacy, &self.galaxy);
                self.make_contact(rules, steps);
            }
            let mut rng = self.take_dice();
            let reports = crate::specials::pay(
                &mut self.fog.found,
                &mut self.empires,
                &mut self.events,
                &mut self.antarans,
                &rules.special_events,
                &mut self.galaxy.systems,
                Some(rules),
                self.past.splinters_join_at_once,
                &mut rng,
            );
            self.keep_dice(rng);
            // Finds the turn's orders and battles made.
            steps.at(Step::Fighting, &self.reports);
            self.reports.extend(reports);
            steps.at(Step::Hired, &self.reports);
            // The empire's turn ends with a chance to hire an entourage
            // leader (slot 335).
            let key = self.turn_key();
            let mut rng = self.take_dice();
            for e in self.empires.iter_mut().filter(|e| e.alive) {
                let joined = crate::leaders::maybe_hire(
                    &rules.leaders,
                    &mut self.hired,
                    e.id,
                    &mut e.entourage,
                    &mut rng,
                );
                if let Some(leader) = joined {
                    let mut rng = leader_names(self.seed, key, e.id, leader);
                    crate::leaders::christen(&rules.leaders, &rules.names, leader, &mut rng);
                    self.reports.push(crate::leaders::joined(e.id, leader));
                }
                // It counts once the lists are filled again, after the next
                // orders.
                if self.past.leaders_go_at_once {
                    e.leader_effects = crate::leaders::modifiers(&rules.leaders, &e.entourage);
                }
            }
            self.keep_dice(rng);
        }
        // The sectors clear their lists of what the turn's battles, spies
        // and landings left empty (slot 70, turn step 14).
        self.clear_lost_task_forces();
        // Each empire's turn (slot 44) ends with its pool's units training,
        // after its planets' new recruits joined.
        for e in self.empires.iter_mut().filter(|e| e.alive) {
            crate::ground::train_pool(&mut e.troop_pool);
        }
        // After the treasury, every star's turn (`0x403a10`): its planets'
        // specials count down, their people grow, then growth spills over
        // on each planet and task forces explore the systems they are in.
        crate::specials::end_of_turn(&mut self.galaxy.systems);
        self.lose_labourers();
        let growth = self.grow_planets(&unowned, &bare);
        self.presence.pass(&self.galaxy, &self.fleets);
        // Each planet's turn with its star ends with its unrest (slot 359).
        let wrecked = self.settle_unrest(restless);
        // People a task force finds are its empire's at once, so they
        // migrate and settle their planet with the rest.
        if !self.past.explores_after_settling {
            let explored = self
                .fog
                .explore_with_task_forces(&mut self.galaxy, &self.fleets);
            self.tell_explored(explored);
            self.pay_discoveries();
        }
        steps.at(Step::Stars, &self.reports);
        let unrest = crate::reports::unrest(&self.galaxy.systems, &self.ground.fallen, &wrecked);
        self.reports.extend(unrest);
        // Then people migrate (`0x6b6260`), once every star has had its
        // turn.
        steps.at(Step::Migration, &self.reports);
        self.move_people(&growth, &unowned, &bare);
        steps.at(Step::Owners, &self.reports);
        // Only then the planets' ownership check (`0x403a50`, star slot 63,
        // `0x69c8b0`): full ones stop being migration targets, those in
        // revolt break away, and settlers take the planet they are on.
        self.drop_full_targets(&unowned);
        self.revolts();
        self.ground.fallen.clear();
        self.drop_settled();
        // A planet its people settle becomes the empire's colony at the
        // ownership check, which tells it (`NewColony`).
        for &(star, orbit) in &unowned {
            let Some(p) = self
                .galaxy
                .systems
                .get(star.0 as usize)
                .and_then(|s| s.as_ref())
                .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
            else {
                continue;
            };
            if let Some(owner) = p.owner {
                self.reports.push(
                    crate::reports::Report::new(owner, crate::reports::kind::NEW_COLONY)
                        .value1(crate::reports::Value::Planet { star, orbit }),
                );
            }
        }
        // A new owner sees its planet in full and explores the system.
        steps.at(Step::Stars, &self.reports);
        let mut explored = self.fog.claim_owned(&mut self.galaxy);
        if self.past.explores_after_settling {
            explored.extend(
                self.fog
                    .explore_with_task_forces(&mut self.galaxy, &self.fleets),
            );
        }
        self.tell_explored(explored);
        self.pay_discoveries();
        // Research checked each empire for the Antaran win (`0x464dd0`).
        self.antaran_victory();
        self.diplomacy_turn(steps);
        // The statistics after the relations (`0x6b9750`).
        self.snapshot_power();
        self.record_power();
    }

    /// A newly explored system tells its empire (`ExpEntireSystem`).
    fn tell_explored(&mut self, explored: Vec<(EmpireId, moo3_core::StarId)>) {
        for (owner, star) in explored {
            self.reports.push(
                crate::reports::Report::new(owner, crate::reports::kind::EXP_ENTIRE_SYSTEM)
                    .value1(crate::reports::Value::Star(star)),
            );
        }
    }

    /// The designs `id`'s ships and military queues use (`0x678ff0`,
    /// `0x6a95d0`).
    fn designs_in_use(&self, id: EmpireId) -> std::collections::BTreeSet<u16> {
        let ships = self.fleets.ships.iter();
        let ships = ships.filter(|s| s.owner == id && !s.gone).map(|s| s.design);
        let planets = self
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets);
        let queued = planets
            .filter(|p| p.owner == Some(id))
            .flat_map(|p| &p.ship_queue)
            .filter(|q| !q.troop && q.building.is_none() && q.region.is_none())
            .map(|q| q.design);
        ships.chain(queued).collect()
    }

    /// Order 34: the empire's AI has sent a system colony ship to a planet
    /// of its list ([`crate::Empire::settling`]). A person's own orders do
    /// not touch the list.
    fn ask_settling(&mut self, id: EmpireId, star: moo3_core::StarId, orbit: u8) {
        let theirs = self.governs(id);
        if let Some(e) = self.empire_mut(id) {
            if theirs && !e.settling.contains(&(star, orbit)) {
                e.settling.push((star, orbit));
            }
        }
    }

    /// A planet with an owner leaves every empire's list (`0x624e90`), so
    /// it is open again if it ever loses that owner.
    fn drop_settled(&mut self) {
        let systems = &self.galaxy.systems;
        let owned = |(star, orbit): &(moo3_core::StarId, u8)| {
            let system = systems.get(star.0 as usize).and_then(Option::as_ref);
            let mut planets = system.iter().flat_map(|s| &s.planets);
            planets.any(|p| p.orbit == *orbit && p.owner.is_some())
        };
        for e in &mut self.empires {
            e.settling.retain(|t| !owned(t));
            e.colony_targets.retain(|t| !owned(&t.at()));
        }
    }

    /// The regions' own turn (region slot 78), before their people grow:
    /// the ecosystem follows the buildings
    /// ([`crate::planet_buildings::refresh_ecosystem`]) and labourers in
    /// the areas may be lost ([`crate::labour::expire`]).
    fn lose_labourers(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let mut rng = self.take_dice();
        // Each empire's race, effects and slave oppression.
        let empires: Vec<(EmpireId, u8, Vec<crate::modifiers::Entry>, i64)> = self
            .empires
            .iter()
            .map(|e| (e.id, e.race, e.effects(), e.slave_oppression))
            .collect();
        let find = |id: Option<EmpireId>| empires.iter().find(|e| Some(e.0) == id);
        for planet in self
            .galaxy
            .systems
            .iter_mut()
            .flatten()
            .flat_map(|s| &mut s.planets)
        {
            for r in &mut planet.body.regions {
                crate::planet_buildings::refresh_ecosystem(&rules.research, r);
            }
            let any = |r: &crate::system::Region| r.labourers.iter().any(|l| !l.is_empty());
            if !planet.body.regions.iter().any(any) {
                continue;
            }
            let capacity = match find(planet.owner) {
                Some((_, race, fx, _)) => {
                    crate::homeworld::labour_capacity(&rules, *race, fx, planet)
                }
                None => Vec::new(),
            };
            let owner = planet.owner;
            for (r, region) in planet.body.regions.iter_mut().enumerate() {
                let holder = find(owner.or(region.holder)).map(|e| e.3);
                let cap = capacity.get(r).copied().unwrap_or_default();
                crate::labour::expire(&rules.labour, holder, region, cap, &mut rng);
            }
        }
        self.keep_dice(rng);
    }

    /// The unrest of the planets that worked this turn
    /// ([`crate::homeworld::unrest_turn`]). Returns how much the revolts
    /// pulled down on each planet where they did, by its star and orbit.
    fn settle_unrest(
        &mut self,
        restless: Vec<crate::homeworld::Restless>,
    ) -> Vec<(moo3_core::StarId, u8, u32)> {
        let mut wrecked = Vec::new();
        let Some(rules) = self.races.clone() else {
            return wrecked;
        };
        let effects: Vec<Vec<crate::modifiers::Entry>> =
            self.empires.iter().map(Empire::effects).collect();
        let ruins = self.past.leaves();
        let mut dice = self.take_dice();
        for r in restless {
            let star = moo3_core::StarId(r.star as u32);
            let system = self.galaxy.systems.get_mut(r.star).and_then(Option::as_mut);
            let Some(planet) = system.and_then(|s| s.planets.get_mut(r.index)) else {
                continue;
            };
            let fx = effects.get(r.owner.0 as usize).map_or(&[][..], |e| e);
            let orbit = planet.orbit;
            let fallen = self.ground.fallen.contains(&(star, orbit));
            let gone =
                crate::homeworld::unrest_turn(&rules, r, fx, planet, fallen, ruins, &mut dice);
            if gone > 0 {
                wrecked.push((star, orbit, gone));
            }
        }
        self.keep_dice(dice);
        wrecked
    }

    /// Every planet's growth (planet slot 358, `0x699150`, from its
    /// star's turn): worked out and added to the regions. `fresh` is the
    /// planets nobody owned when the turn's lists were built, `bare` those
    /// where nobody lived either. Returns
    /// each region's change, for the steps that move people.
    fn grow_planets(
        &mut self,
        fresh: &[(moo3_core::StarId, u8)],
        bare: &[(moo3_core::StarId, u8)],
    ) -> Vec<Vec<Fixed>> {
        let Some(rules) = self.races.clone() else {
            return Vec::new();
        };
        let effects: Vec<Vec<crate::modifiers::Entry>> =
            self.empires.iter().map(Empire::effects).collect();
        let owners: Vec<(u8, &[crate::modifiers::Entry])> = self
            .empires
            .iter()
            .zip(&effects)
            .map(|(e, fx)| (e.race, fx.as_slice()))
            .collect();
        let growth = crate::homeworld::grow(
            &rules,
            &self.galaxy.systems,
            &owners,
            fresh,
            bare,
            self.past.holders_limits_whole,
        );
        // An empire's planets each start their turn by counting this down
        // (`0x699100`, from the empire's own turn). Those nobody owns have no
        // such turn, and stay struck until someone settles them.
        let calms = self.past.nobodys_planets_calm;
        for (star, system) in self.galaxy.systems.iter_mut().enumerate() {
            let star = moo3_core::StarId(star as u32);
            for p in system.iter_mut().flat_map(|s| &mut s.planets) {
                // What was destroyed since its last turn is cleared away.
                p.ruins.clear();
                let calm = p.standing.struck == 0;
                if !calm && (calms || !fresh.contains(&(star, p.orbit))) {
                    p.standing.struck -= 1;
                }
            }
        }
        crate::homeworld::apply_growth(
            &mut self.galaxy.systems,
            &growth,
            self.past.crumbs_stay,
            self.past.conquests_in_battle,
        );
        // What the planet screen shows of it.
        let planets = self.galaxy.systems.iter_mut().flatten();
        for (planet, deltas) in planets.flat_map(|s| &mut s.planets).zip(&growth) {
            planet.moves = crate::system::PeopleMoves {
                growth: deltas.iter().fold(Fixed::ZERO, |a, &d| a + d),
                ..Default::default()
            };
        }
        growth
    }

    /// The most people an owned planet holds, each region by its own
    /// people's limit (the first figure of planet slot 174, `0x695b60`).
    /// It is crowded past three quarters of it and overcrowded past 85%.
    pub fn planet_limit(&self, planet: &crate::system::Planet) -> Fixed {
        planet
            .owner
            .map_or(Fixed::ZERO, |o| self.planet_room(planet, o, None))
    }

    /// The most people a planet holds as the planets list gives it to
    /// `viewer`: an owned one its [`GameState::planet_limit`], one nobody
    /// owns what it could hold ([`crate::migration::room`]). A region with
    /// people holds what it can of them. An empty one goes by `species`,
    /// the one the list shows the planet for, or without one by the
    /// planet's main people. On a planet nobody owns so do the regions an
    /// empire holds, in a game just loaded from one of the original's saves
    /// until a turn is played (`docs/original-bugs.md`, row 36).
    pub fn planet_room(
        &self,
        planet: &crate::system::Planet,
        viewer: EmpireId,
        species: Option<u8>,
    ) -> Fixed {
        self.room_for(planet, viewer, species, (true, true))
    }

    /// The most people a planet holds as SURVEY gives it to `viewer`
    /// (`0x48ea50`): [`GameState::planet_room`], but asked for the planet's
    /// owner. So on a planet nobody owns no empire's technologies count, on
    /// its moons either. In a game just loaded from one of the original's
    /// saves every region of a planet not the viewer's goes by `species`,
    /// until the planet has been `asked` who lives there. What a screen has
    /// asked is the screen's to know: it is no part of the game, which must
    /// be the same on every player's computer.
    pub fn survey_room(
        &self,
        planet: &crate::system::Planet,
        viewer: EmpireId,
        species: Option<u8>,
        asked: bool,
    ) -> Fixed {
        self.room_for(planet, viewer, species, (false, asked))
    }

    /// [`GameState::planet_room`]; `counts` is whether the viewer's
    /// technologies are asked for on a planet nobody owns, `asked_who`
    /// whether the planet has been asked who lives there.
    fn room_for(
        &self,
        planet: &crate::system::Planet,
        viewer: EmpireId,
        species: Option<u8>,
        (counts, asked_who): (bool, bool),
    ) -> Fixed {
        // The Guardian's planets have no empire for an owner either.
        let owner = planet.owner.filter(|&o| o != crate::guardian::GUARDIAN);
        let asker = self.empire(owner.unwrap_or(viewer));
        let (Some(rules), Some(e)) = (self.races.as_deref(), asker) else {
            return Fixed::ZERO;
        };
        let effects = e.effects();
        // Asking a planet who most of its people are makes its regions
        // remember their own people's limits (`0x6958a0`). The planets list
        // and the planet screen ask that first, SURVEY only on the viewer's
        // own planet and of any other only after it has asked for the limit.
        let asked_who = asked_who || owner == Some(viewer);
        // The limit reads the species' race 0 row.
        let asked = species.map(|species| crate::system::People { species, race: 0 });
        rules.race_for(e.id, e.race).map_or(Fixed::ZERO, |info| {
            if owner.is_some() {
                let reader = (&info, &effects[..]);
                let remembered = asked_who || !self.loaded;
                // SURVEY asks in the owner's name, the list in the viewer's.
                let visitor = self.empire(viewer).filter(|v| counts && v.id != e.id);
                let visitor = visitor.map(Empire::effects);
                let visitor = visitor.as_deref();
                return crate::migration::crowding_for(
                    rules, planet, reader, false, asked, remembered, visitor,
                )
                .limit;
            }
            let own = crate::migration::people_of(&info);
            let who = asked
                .or_else(|| crate::migration::main_people(&planet.body.regions, None))
                .unwrap_or(own);
            let people = if who == own {
                Some(info)
            } else {
                rules.people(who)
            };
            let held = |id: EmpireId| {
                let e = self.empire(id)?;
                Some((rules.race_for(e.id, e.race)?, e.effects()))
            };
            // The question names nobody here, so a region an empire holds
            // does not remember its answer; growth names the holder.
            let remembered = |region: &crate::system::Region| {
                !self.loaded || (asked_who && region.holder.is_none())
            };
            let asker = if counts { &effects[..] } else { &[] };
            people.map_or(Fixed::ZERO, |people| {
                crate::migration::room(rules, planet, (who, people), asker, (&remembered, &held))
            })
        })
    }

    /// Whether `empire` may make the planet at `orbit` of `star` a
    /// migration target (planet slot 144, `0x693a30`), as the original's
    /// Set Migration button asks before it orders anything: its own
    /// planet, under three quarters full ([`crate::migration::may_target`]),
    /// or a planet nobody owns where it holds a region.
    pub fn may_target(&self, star: moo3_core::StarId, orbit: u8, empire: EmpireId) -> bool {
        let system = self.galaxy.systems.get(star.0 as usize);
        let planet = system
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit));
        if planet.is_some_and(|p| crate::migration::holds_region(p, empire)) {
            return true;
        }
        let planet = planet.filter(|p| p.owner == Some(empire));
        let (Some(rules), Some(p), Some(e)) = (&self.races, planet, self.empire(empire)) else {
            return false;
        };
        rules.race_for(e.id, e.race).is_some_and(|info| {
            let owner = (&info, &e.effects()[..]);
            crate::migration::may_target(&crate::migration::crowding(rules, p, owner, false))
        })
    }

    /// The ownership check's word on migration targets (`0x69c8b0`): an
    /// owned planet that has filled up stops being one, for every empire
    /// ([`crate::migration::outgrown`]). A planet settled this turn
    /// (`fresh`) takes the check's other branch, which only drops the
    /// other empires' marks ([`crate::system::Planet::keep_target_of`]).
    fn drop_full_targets(&mut self, fresh: &[(moo3_core::StarId, u8)]) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let mut effects: Vec<(EmpireId, Vec<crate::modifiers::Entry>)> = Vec::new();
        let mut full = Vec::new();
        for (s, system) in self.galaxy.systems.iter().enumerate() {
            let star = moo3_core::StarId(s as u32);
            for p in system.iter().flat_map(|s| &s.planets) {
                let Some(owner) = p.owner else {
                    continue;
                };
                if p.migration_targets == 0 || fresh.contains(&(star, p.orbit)) {
                    continue;
                }
                if crate::breakaway::invaded(p) && !self.past.conquests_in_battle {
                    continue;
                }
                let Some(e) = self.empire(owner) else {
                    continue;
                };
                let Some(info) = rules.race_for(e.id, e.race) else {
                    continue;
                };
                let at = match effects.iter().position(|(id, _)| *id == owner) {
                    Some(at) => at,
                    None => {
                        effects.push((owner, e.effects()));
                        effects.len() - 1
                    }
                };
                let c = crate::migration::crowding(&rules, p, (&info, &effects[at].1), false);
                if crate::migration::outgrown(&c) {
                    full.push((star, p.orbit));
                }
            }
        }
        for (star, orbit) in full {
            if let Some(p) = self.planet_mut(star, orbit) {
                p.migration_targets = 0;
            }
        }
    }

    /// The growth spill on every planet (`0x6b6180`, in each star's
    /// turn) and then migration (`0x6b6260`); see [`crate::migration`].
    /// An empire is told of the people who came to a planet it made a
    /// migration target (`TargetedMigration`, empire slot 223; the
    /// original tells only the player at the machine).
    fn move_people(
        &mut self,
        growth: &[Vec<Fixed>],
        fresh: &[(moo3_core::StarId, u8)],
        bare: &[(moo3_core::StarId, u8)],
    ) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let Some(tables) = rules.migration.as_ref() else {
            return;
        };
        let effects: Vec<Vec<crate::modifiers::Entry>> =
            self.empires.iter().map(Empire::effects).collect();
        let owners: Vec<(u8, &[crate::modifiers::Entry])> = self
            .empires
            .iter()
            .zip(&effects)
            .map(|(e, fx)| (e.race, fx.as_slice()))
            .collect();
        let cx = crate::migration::Cx {
            rules: &rules,
            tables,
            empires: &owners,
            fresh,
            bare,
            past: self.past.holders_limits_whole,
            crumbs_stay: self.past.crumbs_stay,
            spills_forget: self.past.spills_forget,
            conquests_in_battle: self.past.conquests_in_battle,
        };
        let (seed, key) = (self.seed, self.turn_key());
        crate::migration::spill(&cx, &mut self.galaxy.systems, growth, |star| {
            GameRng::stream(seed, &[key, streams::ECONOMY, 6, u64::from(star.0)])
        });
        let mut rng = GameRng::stream(seed, &[key, streams::ECONOMY, 7]);
        // Without an order `migrate` goes by star.
        let orders: Vec<_> = self
            .empires
            .iter()
            .filter(|_| !self.past.migration_by_star)
            .map(|e| crate::migration::walk_order(&e.systems, self.planet_order(e.id)))
            .collect();
        let had = crate::migration::old_systems(&self.empires, self.galaxy.stars.len());
        let today = !self.past.migrants_stop_at_old_systems;
        let map = crate::migration::Map {
            orders: &orders,
            ways: crate::migration::Ways {
                lanes: &self.galaxy.lanes,
                wormholes: if today { &self.galaxy.wormholes } else { &[] },
                fog: &self.fog,
                fleets: &self.fleets,
                had: today.then_some(had.as_slice()),
            },
        };
        let arrived =
            crate::migration::migrate(&cx, &map, &mut self.galaxy.systems, growth, &mut rng);
        for (star, orbit, people) in arrived {
            let targets = self
                .galaxy
                .systems
                .get(star.0 as usize)
                .and_then(|s| s.as_ref())
                .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
                .map_or(0, |p| p.migration_targets);
            for e in self.empires.iter().filter(|e| e.id.0 < 32) {
                if targets & (1 << e.id.0) != 0 {
                    self.reports.push(
                        crate::reports::Report::new(e.id, crate::reports::kind::TARGETED_MIGRATION)
                            .value1(crate::reports::Value::Planet { star, orbit })
                            .value2(crate::reports::Value::Number(
                                (people * Fixed::from_int(1000)).round(),
                            )),
                    );
                }
            }
        }
    }

    /// Each empire's planets, in the order the empire lists them.
    fn planet_lists(&self) -> Vec<Vec<(moo3_core::StarId, u8)>> {
        let mut out = vec![Vec::new(); self.empires.len()];
        for (star, system) in self.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|s| &s.planets) {
                if let Some(list) = p.owner.and_then(|o| out.get_mut(o.0 as usize)) {
                    list.push((moo3_core::StarId(star as u32), p.orbit));
                }
            }
        }
        out
    }

    /// What each empire has that counts toward its power (`0x67bf30`).
    pub fn power_holdings(&self, rules: &RaceRules) -> Vec<Option<crate::events::Holdings>> {
        use crate::events::{Holdings, POWER_MISSIONS, POWER_SCHOOLS};
        let research = &rules.research;
        let mut out: Vec<Holdings> = self
            .empires
            .iter()
            .map(|e| Holdings {
                treasury: e.treasury,
                levels: research
                    .fields
                    .iter()
                    .zip(&e.tech.fields)
                    .filter(|(rule, _)| {
                        rule.held()
                            && rule
                                .school
                                .and_then(|s| research.schools.get(s))
                                .is_some_and(|s| POWER_SCHOOLS.contains(&s.id.as_str()))
                    })
                    .map(|(_, f)| i64::from(f.highest))
                    .sum(),
                ..Default::default()
            })
            .collect();
        // Its ground units, in its pool or in forces on planets and in
        // task forces.
        let mut unit = |e: EmpireId, t: &crate::ground::Trooper| {
            let h = out.get_mut(e.0 as usize);
            if let Some(n) = h.and_then(|h| h.units.get_mut(t.rows.kind)) {
                *n += 1;
            }
        };
        for e in &self.empires {
            for t in e.troop_pool.iter().flatten() {
                unit(e.id, t);
            }
        }
        let planets = || {
            self.galaxy
                .systems
                .iter()
                .flatten()
                .flat_map(|s| &s.planets)
        };
        let landed = planets().flat_map(|p| &p.troops);
        let forces = self.fleets.task_forces.iter().filter(|t| !t.expedition);
        let aboard = forces.flat_map(|t| &t.troops);
        for f in landed.chain(aboard) {
            for t in &f.units {
                unit(f.empire, t);
            }
        }
        // System ships are kept with their system, which is not asked.
        let on_map = |s: &&crate::fleet::Ship| !s.gone && !self.fleets.away(s);
        for s in self.fleets.ships.iter().filter(on_map) {
            let design = self
                .empire(s.owner)
                .and_then(|e| e.designs.get(usize::from(s.design)))
                .filter(|d| d.kind == crate::fleet::HullKind::Star)
                .filter(|d| d.mission < POWER_MISSIONS);
            if let (Some(d), Some(h)) = (design, out.get_mut(s.owner.0 as usize)) {
                h.hulls += d.hull_size;
            }
        }
        let people: Vec<_> = self
            .empires
            .iter()
            .map(|e| {
                rules
                    .race_for(e.id, e.race)
                    .map(|i| crate::migration::people_of(&i))
            })
            .collect();
        for (i, e) in self.empires.iter().enumerate() {
            let own = people[i];
            // Its planets in the order it came to have them.
            let mut order = e.holdings.clone();
            crate::sharing::hold(&mut order, e.id, &self.galaxy.systems);
            let held: Vec<_> = order
                .iter()
                .filter_map(|(s, orbits)| {
                    let system = self.galaxy.systems.get(*s as usize)?.as_ref()?;
                    Some((moo3_core::StarId(*s), system, orbits))
                })
                .flat_map(|(star, system, orbits)| {
                    orbits
                        .iter()
                        .filter_map(move |o| system.planets.iter().find(|p| p.orbit == *o))
                        .map(move |p| (star, p))
                })
                .collect();
            // The original reads the capital's people as (species, race)
            // into the pair it compares as (race, species), and a race
            // number is an empire's own (0 for natives), so an empire with
            // a capital finds its own people strange. Only a Human one
            // (species 0) takes someone for its race: the natives.
            let seat = held
                .iter()
                .any(|(star, p)| Some(p.orbit) == e.capital && Some(*star) == e.home);
            let h = &mut out[i];
            for (k, (_, p)) in held.iter().enumerate() {
                // The list of people is not emptied between planets, and is
                // added up again after each: a planet's count once for it
                // and once for every planet after it.
                let times = Fixed::from_int((held.len() - k) as i64);
                // A region with any unrest counts none of its people.
                for r in p.body.regions.iter().filter(|r| r.unrest_state == 0) {
                    let n = r.population * times;
                    let who = r.people.or(own);
                    if seat {
                        let native = who.is_some_and(crate::specials::native);
                        if native && own.is_some_and(|w| w.species == 0) {
                            h.race += n;
                        } else {
                            h.others += n;
                        }
                    } else if who == own {
                        h.race += n;
                        h.species += n;
                    } else {
                        h.others += n;
                    }
                }
            }
        }
        for p in planets() {
            let Some(h) = p.owner.and_then(|o| out.get_mut(o.0 as usize)) else {
                continue;
            };
            // Planet slot 373 (`0x6a3790`): the buildings with a tag, each
            // counted once whatever its value, on the planet and in the
            // regions and areas (an owned planet's are all its owner's).
            let count =
                |tag: &str| {
                    let t = crate::modifiers::Tag::new(tag);
                    p.buildings
                        .iter()
                        .chain(p.body.regions.iter().flat_map(|r| {
                            r.buildings.iter().chain(r.area_buildings.iter().flatten())
                        }))
                        .filter(|&&b| {
                            crate::planet_buildings::values(research, b)
                                .iter()
                                .any(|v| v.tag == t)
                        })
                        .count() as i64
                };
            h.shields += count("PlanShld");
            h.bases += count("MisBase") + count("FireBase") + count("FightBas");
        }
        out.into_iter().map(Some).collect()
    }

    /// `0x6b9750`: every empire's power and place.
    fn snapshot_power(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let holdings = self.power_holdings(&rules);
        crate::events::snapshot(&mut self.events, &rules.power, &holdings);
    }

    /// Keep the snapshot just taken for the HISTORY graph: the power and
    /// place, and each empire's planets, their average region count, its
    /// people, its fields' average level and whom it has met.
    fn record_power(&mut self) {
        use crate::events::SLOTS;
        let mut turn = crate::events::PowerTurn {
            power: self.events.power,
            ranks: self.events.ranks,
            ..Default::default()
        };
        let mut regions = [0u32; SLOTS];
        for p in self
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
        {
            let Some(i) = p.owner.map(|o| o.0 as usize).filter(|&i| i < SLOTS) else {
                continue;
            };
            turn.planets[i] += 1;
            regions[i] += p.body.regions.len() as u32;
            for r in &p.body.regions {
                turn.people[i] += r.population;
            }
        }
        for (i, e) in self.empires.iter().enumerate().take(SLOTS) {
            if let Some(avg) = regions[i].checked_div(turn.planets[i]) {
                turn.regions[i] = avg.min(255) as u8;
            }
            let levels: Vec<_> = match &self.races {
                Some(r) => {
                    let rules = r.research.fields.iter();
                    let held = rules.zip(&e.tech.fields).filter(|(rule, _)| rule.held());
                    held.map(|(_, f)| f).collect()
                }
                None => e.tech.fields.iter().collect(),
            };
            // The average leaves the lowest field out.
            if let Some(low) = levels.iter().map(|f| u32::from(f.level)).min() {
                let sum: u32 = levels.iter().map(|f| u32::from(f.level)).sum();
                let avg = (sum - low).checked_div(levels.len() as u32 - 1);
                turn.tech[i] = avg.unwrap_or(0).min(255) as u8;
            }
            let mut met = 1u32 << i;
            for j in (0..self.empires.len().min(SLOTS)).filter(|&j| j != i) {
                let (a, b) = (EmpireId(i as u32), EmpireId(j as u32));
                if self.diplomacy.relation(a, b).is_some_and(|r| r.contact > 0) {
                    met |= 1 << j;
                }
            }
            turn.met[i] = met;
        }
        self.events.history.push(turn);
    }

    /// Whether a race's picks count in its units' ground combat rating
    /// ([`crate::ground::race_trait`]): in a game of version 1.3.
    pub(crate) fn ground_picks_count(&self) -> bool {
        !self.edition.is_original() && !self.past.ground_picks_do_nothing
    }

    /// Whether an empire that breaks away has the effects of the technologies it
    /// brings ([`GameState::found_empire`]): in a game of version 1.3.
    pub(crate) fn breakaways_have_effects(&self) -> bool {
        !self.edition.is_original() && !self.past.breakaways_lack_effects
    }

    /// Whether an empire that breaks away starts with the lowest ground equipment
    /// and, from the New Orions, without their Antaran technologies
    /// ([`GameState::found_empire`]): in a game of the original's. In one of 1.3
    /// its troops have what it knows.
    pub(crate) fn breakaways_start_bare(&self) -> bool {
        self.edition.is_original() && !self.past.breakaways_fully_equipped
    }

    /// Whether an economy area that holds every building its owner knows adds to
    /// what its planet is worth ([`crate::planet_value`]): in a game of version
    /// 1.3, and in both until network protocol 149.
    pub(crate) fn full_areas_count(&self) -> bool {
        let chosen = !self.edition.is_original() && !self.past.full_areas_idle;
        self.past.full_areas_add_worth || chosen
    }

    /// Whether an expedition sent from where its way would end arrives the next
    /// turn, not never: in a game of version 1.3.
    fn expeditions_arrive(&self) -> bool {
        !self.edition.is_original() && !self.past.expeditions_may_start_at_zero
    }

    /// Whether an empire that cannot pay for its forces scraps only what covers the
    /// shortfall ([`crate::force_cuts::Counting`]): in a game of version 1.3.
    fn force_cuts_fit(&self) -> bool {
        !self.edition.is_original() && !self.past.force_cuts_overshoot
    }

    /// Whether spy missions and scandals have their effects, and the spies' dice
    /// and money go as the original's tables say ([`crate::spies`]): in a game of
    /// version 1.3.
    pub(crate) fn spies_count(&self) -> bool {
        !self.edition.is_original() && !self.past.spies_fall_short
    }

    /// How many turns longer each empire's reserve ships wait for their repairs
    /// this turn (`BoxDelay`, which nothing in the original reads).
    fn repairs_held(&self) -> Vec<(EmpireId, u8)> {
        let tag = crate::modifiers::Tag::new("BoxDelay");
        let on = |(on, mods): &(crate::spies::On, Vec<crate::modifiers::Entry>)| {
            let crate::spies::On::Empire(id) = *on else {
                return None;
            };
            let turns = crate::modifiers::Modifiers(mods.clone()).add(tag).trunc();
            Some((id, u8::try_from(turns).ok().filter(|&t| t > 0)?))
        };
        self.spy_effects.iter().filter_map(on).collect()
    }

    /// What this turn's spy missions and scandals do, in a game of version 1.3, on
    /// top of the events' effects.
    fn apply_spy_effects(&mut self) {
        for (on, mods) in std::mem::take(&mut self.spy_effects) {
            match on {
                crate::spies::On::Empire(id) => {
                    if let Some(e) = self.empire_mut(id).filter(|e| e.alive) {
                        e.event_effects.extend(mods);
                    }
                }
                crate::spies::On::Planet(star, orbit) => {
                    let system = self.galaxy.systems.get_mut(star.0 as usize);
                    let mut planets = system.into_iter().flatten().flat_map(|s| &mut s.planets);
                    if let Some(p) = planets.find(|p| p.orbit == orbit) {
                        p.event_effects.extend(mods);
                    }
                }
            }
        }
    }

    /// Whether computer empires judge a trade by what it gives and takes
    /// ([`crate::exchange::judge`]), a demand costs its sender and the tone of a
    /// message counts: in a game of version 1.3.
    pub(crate) fn weighs_trades(&self) -> bool {
        !self.edition.is_original() && !self.past.trades_unweighed
    }

    /// Whether the senate's laws do anything: in a game of version 1.3.
    fn laws_act(&self) -> bool {
        !self.edition.is_original() && !self.past.laws_do_nothing
    }

    /// What the senate's laws do this turn, in a game of version 1.3: to each
    /// empire with a seat, on top of the events' effects, and between them.
    fn apply_laws(&mut self, rules: &moo3_data::rules::SenateRules) {
        let used = std::mem::take(&mut self.weapons_used);
        if !self.laws_act() || self.senate.laws.is_empty() {
            return;
        }
        for e in self.empires.iter_mut().filter(|e| e.alive) {
            let effects = self.senate.law_effects(rules, e.id);
            e.event_effects.extend(effects);
            let mut weapons = [false; 3];
            for (_, kinds) in used.iter().filter(|u| u.0 == e.id) {
                for (w, k) in weapons.iter_mut().zip(kinds) {
                    *w |= k;
                }
            }
            let unrest = self.senate.weapon_unrest(rules, e.id, weapons);
            e.event_effects.extend(unrest);
            let paid = self.senate.law_payments(rules, e.id);
            e.treasury = e.treasury.saturating_add(paid);
        }
        self.senate.bring_closer(rules, &mut self.diplomacy);
    }

    /// What the laws multiply `tag` by for `id`, in a game of version 1.3, where
    /// the original reads no multiplier: 1 in a game of the original's.
    pub(crate) fn law_factor(&self, id: EmpireId, tag: crate::modifiers::Tag) -> Fixed {
        match self.empire(id) {
            Some(e) if self.laws_act() => {
                crate::modifiers::Modifiers(e.event_effects.clone()).mul(tag)
            }
            _ => Fixed::ONE,
        }
    }

    /// What the events under way do to empires and planets (`0x6baf20`).
    fn apply_events(
        events: &crate::events::Events,
        empires: &mut [Empire],
        systems: &mut [Option<crate::system::StarSystem>],
    ) {
        for e in empires {
            e.event_effects = crate::events::empire_effects(events, e.id);
        }
        for (star, system) in systems.iter_mut().enumerate() {
            for p in system.iter_mut().flat_map(|s| &mut s.planets) {
                let at = (moo3_core::StarId(star as u32), p.orbit);
                p.event_effects = crate::events::planet_effects(events, at);
            }
        }
    }

    /// A technology captured by a conquering attacker (`0x595cd0`). The
    /// original draws it in the ground battle screen once the radio
    /// report is built (`0x599f00`), so only in a battle a person fought,
    /// from the battle's stream after the report's rolls, the report heard
    /// by that person: the attacker when it is a person, else the
    /// defender. The capture ([`crate::radio::capture`]) is learned at
    /// once as a stolen one is, and the attacker told `GCTechCaptured`
    /// with the technology.
    fn capture_technologies(&mut self, battles: &[crate::ground::GroundRecord]) {
        use crate::projects::{state, status_with};
        let Some(rules) = self.races.clone() else {
            return;
        };
        let human = |s: &Self, e: EmpireId| {
            s.empire(e)
                .is_some_and(|e| e.controller == Controller::Human)
        };
        for b in battles {
            if b.result != crate::ground::CONQUERED {
                continue;
            }
            let [attacker, defender] = b.empires;
            let listener = if human(self, attacker) {
                true
            } else if human(self, defender) {
                false
            } else {
                continue;
            };
            let mut rng = b.rng.clone();
            let none = moo3_data::rules::radio::RadioTables::default();
            crate::radio::report_with(b, listener, &none, &mut rng);
            let (Some(a), Some(d)) = (self.empire(attacker), self.empire(defender)) else {
                continue;
            };
            let research = &rules.research;
            let known = |r: &crate::research::Research, i: usize| {
                status_with(research, r, i, 5) == state::COMPLETE && r.apps[i].project.is_some()
            };
            let n = research
                .applications
                .len()
                .min(a.tech.apps.len())
                .min(d.tech.apps.len());
            let list: Vec<usize> = (0..n)
                .filter(|&i| known(&d.tech, i) && !known(&a.tech, i))
                .collect();
            let Some(app) = crate::radio::capture(b.value, &list, &mut rng) else {
                continue;
            };
            let mut host = EventHost {
                state: self,
                rules: &rules,
            };
            let learned = host.learn_at_once(attacker, app, true, &mut rng);
            if let Some(id) = learned.and_then(|i| research.applications.get(i)) {
                let id = id.id.clone();
                self.reports.push(
                    crate::reports::Report::new(attacker, "GCTechCaptured")
                        .value1(crate::reports::Value::Tech(id)),
                );
            }
        }
    }

    /// `0x6baba0`: the events under way take their turn, then new ones.
    fn random_events(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let mut rng = self.take_dice();
        let planets = self.planet_lists();
        let mut events = std::mem::take(&mut self.events);
        let mut host = EventHost {
            state: self,
            rules: &rules,
        };
        crate::events::tick(&mut events, &planets, &mut host, &mut rng);
        let planets = self.planet_lists();
        // A dead empire's place in the table is empty (`0x4ae1b0`).
        let past = self.past.events_strike_the_dead;
        let of = |dead: bool| {
            let empires = self.empires.iter();
            empires.filter(move |e| dead != e.alive).map(|e| e.id)
        };
        let (empires, dead): (Vec<_>, Vec<_>) = if past {
            (
                self.empires.iter().map(|e| e.id).collect(),
                of(true).collect(),
            )
        } else {
            (of(false).collect(), Vec::new())
        };
        let world = crate::events::World {
            rules: &rules.events,
            empires: &empires,
            dead: &dead,
            planets: &planets,
        };
        crate::events::strike(&mut events, &world, &mut rng);
        self.keep_dice(rng);
        self.events = events;
    }

    /// `0x464dd0`, for every empire in order: knowing `AntarX01` to
    /// `AntarX05` wins.
    fn antaran_victory(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let apps: Vec<Option<usize>> = (0..crate::antarans::ARTIFACTS)
            .map(|k| {
                let id = crate::antarans::tech_id(k);
                rules.research.applications.iter().position(|a| a.id == id)
            })
            .collect();
        let winners: Vec<EmpireId> = self
            .empires
            .iter()
            // The New Orions start knowing them; the original checks when a
            // technology is learned, so they never win this way.
            .filter(|e| e.alive && e.id != NEW_ORIONS)
            .filter(|e| {
                apps.iter().all(|a| {
                    a.and_then(|i| e.tech.apps.get(i))
                        .and_then(|a| a.project)
                        .is_some_and(|p| p.state == crate::projects::state::COMPLETE)
                })
            })
            .map(|e| e.id)
            .collect();
        for w in winners {
            self.victory
                .win(Some(w), crate::victory::kind::ANTARAN, self.turn);
        }
    }

    /// The end of the turn (`0x4ac190`'s last loop), empire by empire,
    /// those founded on the way included: one that still holds its
    /// capital dies only of bankruptcy, when its [`Empire::bankrupt`] flag
    /// is set and the turns until its treasury runs dry
    /// ([`GameState::money_left`]) come to 0: every planet breaks away
    /// (slot 284, [`crate::breakaway`]) and it dies with reason 3. One that
    /// lost its capital dies when it has no planets left, of what took its
    /// capital ([`Empire::capital_lost`]); one that
    /// resigned dies too. A death (`0x4ae1b0`) takes the empire out of the
    /// artifacts' lists (`0x464c70`; an artifact nobody holds is free
    /// again) and, when one empire is left, it wins by conquest. Its
    /// senate seat goes at the senate's next turn.
    fn deaths(&mut self) {
        let recorded: Vec<EmpireId> = self.victory.deaths.iter().map(|d| d.empire).collect();
        let mut i = 0;
        while i < self.empires.len() {
            let e = &self.empires[i];
            let id = e.id;
            i += 1;
            // Without race rules no homeworlds are made, so nobody can
            // lose them; nor can an empire whose race the rules lack.
            let has_homeworld = self
                .races
                .as_ref()
                .is_some_and(|r| r.race_for(e.id, e.race).is_some());
            let reason = if !e.alive {
                if recorded.contains(&id) {
                    continue;
                }
                crate::victory::reason::RESIGNED
            } else if self.holds_capital(id) {
                if !(e.bankrupt && self.money_left(id) == Some(0)) {
                    continue;
                }
                for (star, orbit) in self.planets_of(id) {
                    self.break_away(star, orbit, crate::breakaway::reason::BANKRUPT);
                }
                crate::victory::reason::BANKRUPT
            } else if has_homeworld && self.planets_of(id).is_empty() {
                self.empires[i - 1].capital_lost
            } else {
                continue;
            };
            self.kill(id, reason);
        }
    }

    /// The fleets as this turn's colony and outpost ships will leave them once
    /// they have landed; `None` by an earlier build's rule
    /// ([`PastRules::landed_blockade`]).
    fn landed_fleets(&self, rules: &crate::homeworld::RaceRules) -> Option<crate::fleet::Fleets> {
        let fleet = self.fleet_rules.as_ref()?;
        if self.past.landed_blockade {
            return None;
        }
        let (mut fleets, mut systems) = (self.fleets.clone(), self.galaxy.systems.clone());
        let empires = self.settling_views();
        let facts = (&fleet.colonists, &self.diplomacy, &self.past);
        crate::colonize::land_colonies(
            &mut fleets,
            &mut systems,
            &empires,
            rules,
            facts.0,
            facts.1,
            facts.2,
        );
        crate::colonize::land_system_ships(
            &mut fleets,
            &mut systems,
            &empires,
            rules,
            facts.0,
            facts.1,
            facts.2,
        );
        fleets.drop_dead_ships();
        Some(fleets)
    }

    /// Each empire as the landings see it.
    fn settling_views(&self) -> Vec<crate::colonize::EmpireView<'_>> {
        self.empires
            .iter()
            .map(|e| crate::colonize::EmpireView {
                race: e.race,
                designs: &e.designs,
                settles: e.controller == Controller::Ai || e.auto_colonize,
            })
            .collect()
    }

    /// Every task force with no ship left goes (sector slot 70, `0x6c3060`,
    /// `0x49cb30`): it leaves its place in its empire's list empty for the
    /// next one made. Nobody is told. The original runs it for every empire
    /// before the space battles and again at the end of its turn, so one
    /// lost in a battle is still there for the bombardment and the ground
    /// battles. Those on an expedition are not on the list.
    /// The troops one with ships left has no room for any more go too
    /// (`0x49ba50`).
    fn clear_lost_task_forces(&mut self) {
        self.end_spent_task_forces();
        for i in self.fleets.drop_dead_ships() {
            self.end_settling(i);
            let tf = &mut self.fleets.task_forces[i];
            tf.colonize = None;
            tf.duty = None;
            tf.travel = None;
            tf.route.clear();
            // No ship, no room (`0x49ba50`).
            tf.troops.clear();
            tf.disbanding = false;
            tf.scrapping = false;
            tf.disbanded = true;
        }
        if self.past.troops_die_with_ships {
            return;
        }
        for i in 0..self.fleets.task_forces.len() {
            let tf = &self.fleets.task_forces[i];
            if !tf.active() || tf.troops.is_empty() {
                continue;
            }
            if let Some(e) = self.empires.iter().find(|e| e.id == tf.owner) {
                self.fleets.cap_troops(i, &e.designs);
            }
        }
    }

    /// The task forces with an order that lost their last colony or outpost
    /// ship, or their last transport, in a space battle end
    /// ([`crate::fleet::Fleets::take_fallen`]).
    fn end_spent_task_forces(&mut self) {
        let mut fallen = std::mem::take(&mut self.fleets.fallen);
        if fallen.is_empty() || self.past.spent_forces_go_on {
            return;
        }
        fallen.sort_by_key(|f| (f.0, f.1));
        let regroup = self.regroup_table();
        for of_one in fallen.chunk_by(|a, b| a.0 == b.0) {
            let i = of_one[0].0 .0 as usize;
            let Some(tf) = self.fleets.task_forces.get(i) else {
                continue;
            };
            let Some(e) = self.empires.iter().find(|e| e.id == tf.owner) else {
                continue;
            };
            let ships: Vec<(u8, u16)> = of_one.iter().map(|f| (f.1, f.2)).collect();
            if self.fleets.take_fallen(i, &ships, &e.designs) {
                self.fleets.disband(i, |s| regroup.reserve(s));
                self.end_disbanded(i);
            }
        }
    }

    /// What `0x49a340` does with a task force besides its ships: the troops
    /// aboard go to its empire's pool, the last force first, and its order
    /// ends.
    fn end_disbanded(&mut self, index: usize) {
        self.end_settling(index);
        let tf = &mut self.fleets.task_forces[index];
        tf.colonize = None;
        tf.duty = None;
        tf.travel = None;
        tf.route.clear();
        tf.disbanding = false;
        tf.scrapping = false;
        let owner = tf.owner;
        let troops = std::mem::take(&mut tf.troops);
        let Some(e) = self.empires.iter_mut().find(|e| e.id == owner) else {
            return;
        };
        for force in troops.into_iter().rev() {
            crate::ground::disband_force(&mut e.troop_pool, force, &mut self.reports);
        }
    }

    /// Whether `id` may form task forces at `star`: one of its planets
    /// there gathers its fleets (`0x5a27d0` asks the system's slot 27).
    fn gathers(&self, id: EmpireId, star: moo3_core::StarId) -> Result<(), Rejection> {
        if crate::military_ai::gathering_systems(self, id).contains(&(star.0 as usize)) {
            return Ok(());
        }
        Err(Rejection::Invalid(format!(
            "no planet at star {} gathers the fleets",
            star.0
        )))
    }

    /// Disband a task force into the reserve and tell its owner
    /// (`0x49c460`): the longest wait of its ships, its name and how many
    /// they are.
    fn disband_told(&mut self, index: usize, regroup: &RegroupTable) {
        use crate::reports::{kind, Report, Value};
        let Some(tf) = self.fleets.task_forces.get(index) else {
            return;
        };
        let (owner, name) = (tf.owner, tf.name.clone());
        self.end_settling(index);
        let (wait, ships) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
        self.fleets.disband(index, |s| {
            let (turns, home) = regroup.reserve(s);
            wait.set(wait.get().max(turns));
            ships.set(ships.get() + 1);
            (turns, home)
        });
        if wait.get() > 0 {
            let mut told = Report::new(owner, kind::TASK_FORCE_DISBAND)
                .value1(Value::Number(i64::from(wait.get())))
                .value2(Value::Text(name));
            told.value3 = Some(Value::Number(ships.get()));
            self.reports.push(told);
        }
    }

    /// What [`crate::fleet::regroup_turns`] reads for each empire.
    fn regroup_table(&self) -> RegroupTable {
        // How many systems it gathers its fleets at (slots 206 and 205).
        let systems = self
            .empires
            .iter()
            .map(|e| crate::military_ai::gathering_systems(self, e.id).len() as i64)
            .collect::<Vec<_>>();
        RegroupTable {
            homes: self
                .empires
                .iter()
                .filter_map(|e| Some((e.id, e.home?)))
                .collect(),
            empires: self
                .empires
                .iter()
                .zip(systems)
                .map(|(e, n)| (e.id, (e.designs.iter().map(|d| d.warp_speed).collect(), n)))
                .collect(),
        }
    }

    /// `0x4ae1b0`: `id` dies for `reason`. Unless it resigned or its
    /// capital was conquered (both 0), every empire in contact with it is
    /// told (`EmpireDied`).
    fn kill(&mut self, id: EmpireId, reason: u8) {
        if let Some(e) = self.empire_mut(id) {
            e.alive = false;
        }
        if reason != crate::victory::reason::CONQUERED {
            self.tell_in_contact(id, &[id], crate::reports::kind::EMPIRE_DIED);
        }
        // `0x5c0670`: every other empire and the dead one free their spies
        // in each other (office slots 64 and 68).
        let others: Vec<EmpireId> = self
            .empires
            .iter()
            .filter(|e| e.alive && e.id != id)
            .map(|e| e.id)
            .collect();
        for u in others {
            let freed = crate::spies::cut_off(&mut self.spies, u, id);
            self.reports.extend(freed);
        }
        if !self.past.before_lost_seats {
            self.end_occupations(id);
        }
        self.victory.deaths.push(crate::victory::Death {
            empire: id,
            reason,
            turn: self.turn,
        });
        for k in 0..crate::antarans::ARTIFACTS {
            let list = &mut self.antarans.holders[k];
            list.retain(|&h| h != id);
            if list.is_empty() {
                self.antarans.claimed[k] = false;
            }
        }
        let alive: Vec<(EmpireId, bool)> = self.empires.iter().map(|e| (e.id, e.alive)).collect();
        let left = alive.iter().filter(|(_, a)| *a).count();
        if left == 1 {
            self.victory.win(
                crate::victory::last_standing(&alive),
                crate::victory::kind::CONQUEST,
                self.turn,
            );
        }
    }

    /// `dead`'s ground forces on other empires' planets, and on free ones, go
    /// with it, back to no pool, and the regions it holds on those planets go
    /// to the planet's owner at Unrest2 (empire slot 125, `0x676df0`; planet
    /// slot 314, `0x6a56f0`). Regions on a planet where none of its forces
    /// stands stay in its name.
    fn end_occupations(&mut self, dead: EmpireId) {
        let systems = self.galaxy.systems.iter_mut().flatten();
        for p in systems.flat_map(|s| &mut s.planets) {
            if p.owner == Some(dead) || !p.troops.iter().any(|f| f.empire == dead) {
                continue;
            }
            p.troops.retain(|f| f.empire != dead);
            for r in &mut p.body.regions {
                if r.holder == Some(dead) {
                    r.holder = None;
                    r.unrest_state = crate::ground::RETAKEN;
                }
            }
        }
    }

    /// Report `kind` about `about` to every empire in contact with it
    /// (`0x5bdf80`), but those in `except`.
    fn tell_in_contact(&mut self, about: EmpireId, except: &[EmpireId], kind: &str) {
        use crate::reports::{Report, Value};
        let told: Vec<EmpireId> = self
            .empires
            .iter()
            .map(|e| e.id)
            .filter(|e| !except.contains(e))
            .filter(|&e| {
                self.diplomacy
                    .relation(about, e)
                    .is_some_and(|r| r.contact != 0)
            })
            .collect();
        for e in told {
            self.reports
                .push(Report::new(e, kind).value1(Value::Empire(about)));
        }
    }

    /// `tEmpire` slot 86 (`0x675ec0`, from `0x6a2c40` when a planet is
    /// lost): `victim` loses its capital to `by` while it holds fewer than
    /// two planets, that one included. Every empire in contact with the
    /// conqueror feels `MoralOutrage` `CulturalGenocide` towards it
    /// (`0x5befa0`: the `Senate` column when both sit in the senate, else
    /// `NonSenate`; halved when the two empires are of one species family
    /// and one people, three quarters when of one family only); the conqueror
    /// holds every artifact the victim held (`0x464fc0`, not from the New
    /// Orions); and it is told `EmpireKilled`, and the others in contact
    /// with the victim `EmpireDied`.
    pub fn capital_taken(&mut self, victim: EmpireId, by: EmpireId) {
        use crate::reports::kind;
        let Some(rules) = self.races.clone() else {
            return;
        };
        let (Some(v), Some(b)) = (self.empire(victim), self.empire(by)) else {
            return;
        };
        let (vp, bp) = (self.party(&rules, v), self.party(&rules, b));
        let mut scale = Fixed::ONE;
        if vp.species == bp.species {
            let one = if rules.peoples.by_table() {
                v.race == b.race
            } else {
                v.kin == b.kin
            };
            scale = if one {
                scale.div_int(2)
            } else {
                Fixed::from_int(3).div_int(4)
            };
        }
        let parties = self.parties(&rules);
        let mut rng = self.take_dice();
        if let Some(row) = rules.diplomacy.moral_outrage.get(1) {
            let senate = &self.senate;
            crate::diplomacy::moral_outrage(
                &mut self.diplomacy,
                row,
                &parties,
                by,
                |e| senate.sits(e),
                scale,
                &mut rng,
            );
        }
        self.keep_dice(rng);
        if victim != NEW_ORIONS {
            for k in 0..crate::antarans::ARTIFACTS {
                if self.antarans.holders[k].contains(&victim) {
                    self.antarans.hold(by, k);
                }
            }
        }
        self.reports.push(
            crate::reports::Report::new(by, kind::EMPIRE_KILLED)
                .value1(crate::reports::Value::Empire(victim)),
        );
        self.tell_in_contact(victim, &[victim, by], kind::EMPIRE_DIED);
    }

    /// Whether `id` still owns its capital (empire slot 85 is its own).
    fn holds_capital(&self, id: EmpireId) -> bool {
        let Some(e) = self.empire(id) else {
            return false;
        };
        let (Some(star), Some(orbit)) = (e.home, e.capital) else {
            return false;
        };
        self.galaxy
            .systems
            .get(star.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
            .is_some_and(|p| p.owner == Some(id))
    }

    /// `EvBldDes` (`0x6800a0`): the candidates are every building in an economy area of kind
    /// `class` (area `+0x8`) in the regions of `empire`'s planets (the
    /// original asks each region's owner; the port's regions are the
    /// planet's owner's), by planet, region, area slot and building; one
    /// is drawn and destroyed. The original marks it and removes it at
    /// the planet's turn (region slot 65); here it goes at once.
    pub(crate) fn destroy_area_building(
        &mut self,
        empire: EmpireId,
        class: i64,
        rng: &mut GameRng,
    ) -> Option<(moo3_core::StarId, u8, crate::modifiers::Tag)> {
        let kind = crate::economy::AreaKind::from_code(class)?;
        let planets = self.planets_of(empire);
        let mut found: Vec<((moo3_core::StarId, u8), usize, usize, usize)> = Vec::new();
        for &at in &planets {
            let Some(p) = self.planet_at_mut(at) else {
                continue;
            };
            for (r, region) in p.body.regions.iter().enumerate() {
                for (slot, area) in region.areas.0.iter().enumerate() {
                    if *area != Some(kind) {
                        continue;
                    }
                    for b in 0..region.area_buildings[slot].len() {
                        found.push((at, r, slot, b));
                    }
                }
            }
        }
        if found.is_empty() {
            return None;
        }
        let (at, r, slot, b) = found[rng.range_i64(0, found.len() as i64) as usize];
        let leaves = self.past.leaves();
        let planet = self.planet_at_mut(at)?;
        let region = planet.body.regions.get_mut(r)?;
        let id = region.area_buildings[slot].remove(b);
        let seat = leaves.seat(r, slot, id);
        planet.ruins.extend(seat);
        Some((at.0, at.1, id))
    }

    /// By [`PastRules::ruins_go_at_once`], what a turn by later rules left
    /// counts no more. A turn by that rule leaves nothing itself: the battles and
    /// the revolts come before some of what looks at the ruins.
    fn forget_ruins(&mut self) {
        if self.past.ruins_go_at_once {
            let planets = self.galaxy.systems.iter_mut().flatten();
            for p in planets.flat_map(|s| &mut s.planets) {
                p.ruins.clear();
            }
        }
    }

    fn planet_at_mut(&mut self, at: (moo3_core::StarId, u8)) -> Option<&mut crate::system::Planet> {
        self.galaxy
            .systems
            .get_mut(at.0 .0 as usize)
            .and_then(|s| s.as_mut())
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == at.1))
    }

    /// `id`'s planet at `orbit` of `star`, for an order to it.
    fn own_planet_mut(
        &mut self,
        id: EmpireId,
        star: moo3_core::StarId,
        orbit: u8,
    ) -> Result<&mut crate::system::Planet, Rejection> {
        self.galaxy
            .systems
            .get_mut(star.0 as usize)
            .and_then(|s| s.as_mut())
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == orbit))
            .filter(|p| p.owner == Some(id))
            .ok_or_else(|| {
                Rejection::Invalid(format!(
                    "no planet of yours at orbit {orbit} of star {}",
                    star.0
                ))
            })
    }

    /// `id`'s planets, by star and orbit.
    pub(crate) fn planets_of(&self, id: EmpireId) -> Vec<(moo3_core::StarId, u8)> {
        let mut out = Vec::new();
        for (star, system) in self.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|s| &s.planets) {
                if p.owner == Some(id) {
                    out.push((moo3_core::StarId(star as u32), p.orbit));
                }
            }
        }
        out
    }

    /// The gross product and trade of the planets `id` holds now.
    fn held_product(&self, id: EmpireId) -> (i64, i64) {
        let planets = self.galaxy.systems.iter().flatten();
        let planets = planets.flat_map(|s| &s.planets);
        let held = planets.filter(|p| p.owner == Some(id));
        held.fold((0, 0), |(gross, trade), p| {
            (gross + p.economy.gross_product, trade + p.economy.trade)
        })
    }

    /// An empire's gross product and trade as the game reads them (empire
    /// slots 37 and 38, `0x577000`, `0x576ff0`): what its planets made on its
    /// last turn, with those it has lost since and without those it has won.
    pub fn gross_product(&self, id: EmpireId) -> (i64, i64) {
        if self.past.budgets_by_held_planets {
            return self.held_product(id);
        }
        self.empire(id)
            .map_or((0, 0), |e| (e.ledger.gross_product, e.ledger.trade))
    }

    /// What `id` pays and takes in a turn, as the count of turns until its
    /// treasury runs dry adds them up (empire slot 281, `0x677e40`).
    /// Expenses: budget items 9, 1, 0, 2, 3, 8, 7 and 5 (the port has no
    /// robots, 5), trade below 0 and interest on debt. Income: taxes, the
    /// senate's dues, tribute received (slot 299, `+0x33c`),
    /// the economy's forced labour, scrapping (not in the port yet) and
    /// trade above 0. The ledger's gifts from planets are left out.
    pub fn cash_flow(&self, id: EmpireId) -> (i64, i64) {
        let Some(e) = self.empire(id) else {
            return (0, 0);
        };
        let intelligence = self.spies.office(id).map_or(0, |o| o.budget);
        let mut expenses = e.budget_items.iter().sum::<i64>()
            + intelligence
            + e.maintenance
            + self.tribute_item(e);
        let mut income =
            e.ledger.taxes + e.ledger.senate_trade + self.tribute_received(e) + e.labour_income;
        for v in [e.trade_income, e.ledger.debt_interest] {
            if v < 0 {
                expenses -= v;
            } else {
                income += v;
            }
        }
        (expenses, income)
    }

    /// Whether tribute goes by the original's two totals
    /// ([`Empire::tribute_paid`], [`Empire::tribute_received`]), by which the
    /// payer pays more every turn and the receiver gets nothing. In 1.3 each
    /// turn's amount goes from the one to the other ([`Self::tributes`]), and
    /// the totals stay as they are.
    fn tribute_adds_up(&self) -> bool {
        self.edition.is_original() || self.past.tribute_adds_up
    }

    /// 1.3's tributes: those in force between empires in contact that both
    /// live. What they are as a turn opens is what the ledger shows and what
    /// is paid after that turn's orders.
    pub fn tributes(&self) -> Vec<crate::diplomacy::Tribute> {
        let lives = |id| self.empire(id).is_some_and(|e| e.alive);
        let met = self.diplomacy.relations.iter().filter(|r| r.contact != 0);
        met.filter(|r| lives(r.empires.0) && lives(r.empires.1))
            .flat_map(|r| r.tributes())
            .collect()
    }

    /// Budget item 7: the tribute `e` pays after this turn's orders.
    pub fn tribute_item(&self, e: &Empire) -> i64 {
        if self.tribute_adds_up() {
            return e.tribute_item;
        }
        let mine = self.tributes().into_iter().filter(|t| t.from == e.id);
        mine.map(|t| t.amount).sum()
    }

    /// The tribute that counts as `e`'s income: all it was ever promised in
    /// the original, this turn's in 1.3.
    pub fn tribute_received(&self, e: &Empire) -> i64 {
        if self.tribute_adds_up() {
            return e.tribute_received;
        }
        let mine = self.tributes().into_iter().filter(|t| t.to == e.id);
        mine.map(|t| t.amount).sum()
    }

    /// What the finance adviser makes budget item 7 (`+0x340`, slot 300).
    pub(crate) fn tribute_to_pay(&self, e: &Empire) -> i64 {
        if self.tribute_adds_up() {
            e.tribute_paid
        } else {
            self.tribute_item(e)
        }
    }

    /// In 1.3 a war ends the tribute between the two, its message too: the
    /// original only forgets the flags it is ended by, and it is paid on.
    fn end_tributes_at_war(&mut self) {
        if !self.tribute_adds_up() {
            let all = self.diplomacy.relations.iter_mut();
            all.for_each(crate::diplomacy::end_tribute_at_war);
        }
    }

    /// The turns until `id`'s treasury runs dry (empire slot 281,
    /// `0x677e40`; see [`crate::empire::turns_until_broke`]), `None` while
    /// its income covers its expenses. Like the original, working it out
    /// clears [`Empire::bankrupt`] unless the treasury is already below
    /// its gross product's worth of debt.
    pub fn money_left(&mut self, id: EmpireId) -> Option<i64> {
        let (expenses, income) = self.cash_flow(id);
        let (gross, _) = self.gross_product(id);
        let e = self.empire_mut(id)?;
        let dry = crate::empire::turns_until_broke(expenses, income, gross, e.treasury);
        if dry != crate::empire::Dry::Already {
            e.bankrupt = false;
        }
        dry.turns()
    }

    /// Step 8 of an empire's AI turn (`0x654780`): when its treasury has
    /// run dry it orders 96, which marks it bankrupt.
    /// With fewer than 11 turns left it is told (`EmpireBankrupt`, with
    /// the turns).
    fn check_treasury(&mut self, id: EmpireId) {
        let left = self.money_left(id);
        if left == Some(0) {
            if let Some(e) = self.empire_mut(id) {
                e.bankrupt = true;
            }
        }
        if let Some(n) = left.filter(|&n| (0..11).contains(&n)) {
            self.reports.push(
                crate::reports::Report::new(id, crate::reports::kind::EMPIRE_BANKRUPT)
                    .value1(crate::reports::Value::Number(n)),
            );
        }
    }

    /// Every empire's expeditions take their turn (`tEmpire` slot 354).
    fn expeditions(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        if self.antarans.expeditions.is_empty() {
            return;
        }
        let mut rng = self.take_dice();
        let mut all = std::mem::take(&mut self.antarans);
        let mut host = ExpeditionHost {
            state: self,
            rules: &rules,
        };
        crate::antarans::turn(&rules.antarans, &mut all, &mut host, &mut rng);
        self.antarans = all;
        self.keep_dice(rng);
    }

    /// Order 86 (`tFlotilla` case `0x56`): the task force's ships leave
    /// the map on an expedition (`0x463040`). Its countdown is 1 for an
    /// empire whose `TransDim` is 1; otherwise the turns to the nearest
    /// black hole or to the star farthest from Orion
    /// ([`crate::travel::expedition_turns`]). At either of those stars it is 0
    /// and the expedition never arrives (original bug 163), but in a game of
    /// version 1.3 it is at least 1.
    fn send_expedition(
        &mut self,
        id: EmpireId,
        task_force: moo3_core::TaskForceId,
    ) -> Result<(), Rejection> {
        let i = task_force.0 as usize;
        let ok = self.fleets.task_forces.get(i).is_some_and(|t| {
            t.owner == id && t.active() && t.travel.is_none() && !t.rings.is_empty()
        });
        if !ok {
            return Err(Rejection::Invalid(format!(
                "no task force {} of yours at a star",
                task_force.0
            )));
        }
        let trans_dim = self.empire_value(id, "TransDim");
        let countdown = if trans_dim == Fixed::ONE {
            1
        } else {
            let tf = &self.fleets.task_forces[i];
            let speed = self
                .empire(id)
                .map(|e| crate::travel::speed(&e.designs, &self.fleets.ships, tf))
                .unwrap_or(Fixed::ONE);
            let costs = self
                .fleet_rules
                .as_ref()
                .map(|r| r.travel)
                .unwrap_or_default();
            let knows = |s: usize| self.fog.is_explored(id, moo3_core::StarId(s as u32));
            let turns =
                crate::travel::expedition_turns(&self.galaxy, &costs, &knows, tf.star, speed);
            turns.max(i64::from(self.expeditions_arrive()))
        };
        self.end_settling(i);
        let tf = &mut self.fleets.task_forces[i];
        tf.expedition = true;
        tf.route.clear();
        tf.colonize = None;
        self.antarans.expeditions.push(crate::antarans::Expedition {
            task_force,
            empire: id,
            phase: crate::antarans::phase::TRAVEL,
            finds: 0,
            brought: false,
            countdown,
        });
        Ok(())
    }

    /// `0x638610`: the New Orions mean to punish `target`, when they are
    /// a computer empire still in the game (`0x62d040(0)`, their AI
    /// military) and `target` is alive.
    /// The research requests this turn's space battles file (combat
    /// results slot 11, `0x468970`): last turn's are cleared (their
    /// ministry read them when it gave this turn's orders), then for each
    /// battle each side's best combat stats are set against the empire on
    /// the other side, which gets a request for each stat it lags in
    /// ([`crate::research_requests::requests`]).
    fn file_research_requests(&mut self, battles: &[crate::battle::BattleRecord]) {
        for e in &mut self.empires {
            e.research_requests.clear();
        }
        let (Some(design), Some(races)) = (
            self.fleet_rules.as_ref().and_then(|f| f.design.as_ref()),
            self.races.as_deref(),
        ) else {
            return;
        };
        let mut stats = std::collections::BTreeMap::new();
        let mut filed = Vec::new();
        for b in battles {
            let mut of = |id: EmpireId| -> Option<[Fixed; 4]> {
                if let Some(s) = stats.get(&id) {
                    return Some(*s);
                }
                let e = self.empires.iter().find(|e| e.id == id)?;
                let catalog = crate::designer::Catalog::of_empire(
                    &design.tech,
                    &design.combat,
                    &races.research,
                    &e.tech,
                );
                let s = crate::research_requests::combat_stats(&catalog);
                stats.insert(id, s);
                Some(s)
            };
            for (side, other) in [(0, 1), (1, 0)] {
                let (Some(best), Some(theirs)) = (of(b.empires[side]), of(b.empires[other])) else {
                    continue;
                };
                filed.push((
                    b.empires[other],
                    crate::research_requests::requests(best, theirs),
                ));
            }
        }
        for (id, requests) in filed {
            if let Some(e) = self.empires.iter_mut().find(|e| e.id == id) {
                e.research_requests.extend(requests);
            }
        }
    }

    pub(crate) fn mark_for_smackdown(&mut self, target: EmpireId) {
        if !self.empire(target).is_some_and(|e| e.alive) {
            return;
        }
        if let Some(e) = self
            .empire_mut(crate::empire::NEW_ORIONS)
            .filter(|e| e.alive && e.controller == crate::empire::Controller::Ai)
        {
            e.smackdown = Some(target);
        }
    }

    /// An empire's total for one modifier tag: its race's and its
    /// technologies' and effects', added (`0x418260`).
    fn empire_value(&self, id: EmpireId, tag: &str) -> Fixed {
        let Some(e) = self.empire(id) else {
            return Fixed::ZERO;
        };
        let mut mods = self
            .races
            .as_ref()
            .and_then(|r| r.race_for(e.id, e.race))
            .map(|i| tech_modifiers(i.race))
            .unwrap_or_default();
        mods.0.extend(e.effects());
        mods.add(crate::modifiers::Tag::new(tag))
    }

    /// Who meets whom and who loses touch (`0x67b3b0`, in each empire's turn
    /// after its systems marked whom it sees and its colony ships landed).
    fn make_contact(&mut self, rules: &crate::homeworld::RaceRules, steps: &mut Steps) {
        let parties = self.parties(rules);
        let met = crate::diplomacy::make_contact(&mut self.diplomacy, &rules.diplomacy, &parties);
        // Losing contact (`0x5b1c20` with 0) also frees both sides' spies
        // in each other (office slots 64 and 68). Each pair's first
        // `LoseContact` report names it.
        let lost: Vec<(EmpireId, EmpireId)> = met
            .iter()
            .filter(|r| r.kind == crate::reports::kind::LOSE_CONTACT)
            .filter_map(|r| match r.value1 {
                Some(crate::reports::Value::Empire(b)) if r.empire < b => Some((r.empire, b)),
                _ => None,
            })
            .collect();
        steps.at(Step::Contact, &self.reports);
        if !self.past.before_seen_stances {
            self.weigh_new_contacts(&met);
        }
        self.reports.extend(met);
        for (a, b) in lost {
            let freed = crate::spies::cut_off(&mut self.spies, a, b);
            self.reports.extend(freed);
        }
    }

    /// The senate's and the relations' turn (`0x5be770`, after the treasury
    /// and the planets' ownership check).
    fn diplomacy_turn(&mut self, steps: &mut Steps) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        if !self.past.gifts_cost_giver {
            crate::exchange::revalue_gifts(self);
        }
        crate::exchange::revalue(&mut self.diplomacy, &self.empires, &self.galaxy);
        if self.past.contact_by_lanes {
            crate::diplomacy::mark_seen_by_lanes(&mut self.diplomacy, &self.galaxy);
            self.make_contact(&rules, steps);
        }
        let parties = self.parties(&rules);
        steps.at(Step::Diplomacy, &self.reports);
        // The senate's turn comes first (`0x5be770`).
        let holdings: Vec<crate::senate::Holdings> =
            parties.iter().map(|p| self.holdings(p.id)).collect();
        let mut senate_rng = self.take_dice();
        let world = crate::senate::World {
            rules: &rules.senate,
            diplomacy_rules: &rules.diplomacy,
            parties: &parties,
            holdings: &holdings,
            stars: self.galaxy.stars.len() as i64,
            ranks: (!self.events.history.is_empty()).then_some(&self.events.ranks[..]),
            // The original counts turns from 1, and the turn goes up before
            // the senate meets.
            year: crate::senate::year(i64::from(self.turn) + 2),
            lapse_in_election: self.past.bills_lapse_in_elections,
        };
        let electing = self.senate.election;
        let dues = crate::senate::senate_turn(
            &mut self.senate,
            &mut self.diplomacy,
            &world,
            &mut senate_rng,
        );
        self.keep_dice(senate_rng);
        let told = std::mem::take(&mut self.senate.reports);
        // The movies in the order the original sets them: the Antaran X
        // ones so far, then the senate's (`0x5c24a0`).
        self.movies.append(&mut self.antarans.movies);
        for r in &told {
            if r.kind == crate::reports::kind::SENATE_ELECTION_STARTS {
                self.movies.push((r.empire, 0));
            }
        }
        self.reports.extend(told);
        for t in std::mem::take(&mut self.senate.smackdowns) {
            self.mark_for_smackdown(t);
        }
        // `0x5c34c0`: a president other than the New Orions wins.
        if electing && !self.senate.election {
            if let Some(p) = self.senate.president.filter(|&p| p != NEW_ORIONS) {
                self.victory
                    .win(Some(p), crate::victory::kind::DIPLOMATIC, self.turn);
            }
        }
        for d in dues {
            if let Some(e) = self.empire_mut(d.empire) {
                e.treasury = e.treasury.saturating_add(d.au);
                e.ledger.senate_trade = d.au;
                e.research = e.research.saturating_add(d.research);
                e.research_brought = e.research_brought.saturating_add(d.research);
            }
        }
        // Seats may have changed.
        let parties = self.parties(&rules);
        let planets = crate::diplomacy::PlanetCounts::of(&self.galaxy);
        let mut rng = self.take_dice();
        let mut by = self.past.diplomacy(&rules.diplomacy);
        if self.weighs_trades() {
            by.to_mut().demands_sour = true;
        }
        let gains = crate::diplomacy::diplomacy_turn(
            &mut self.diplomacy,
            &by,
            &parties,
            &planets,
            &mut rng,
        );
        self.keep_dice(rng);
        self.end_tributes_at_war();
        let told = std::mem::take(&mut self.diplomacy.reports);
        self.reports.extend(told);
        // Intelligence agreements share what each side explored
        // (`0x5ca6f0`), in the relations' order.
        let sharing = std::mem::take(&mut self.diplomacy.sharing);
        if !sharing.is_empty() {
            for (a, b) in sharing {
                self.fog.share(&mut self.galaxy, a, b);
            }
            self.pay_discoveries();
        }
        // Trade agreements' income waits for the next turn's start (empire
        // `+0x334`); their research points add to this turn's (`+0x110`),
        // which are spent in the next ([`Self::spend_research`]).
        let adds_up = self.tribute_adds_up();
        for g in gains {
            if let Some(e) = self.empire_mut(g.empire) {
                e.trade_income = e.trade_income.saturating_add(g.income);
                e.research = e.research.saturating_add(g.research);
                e.research_brought = e.research_brought.saturating_add(g.research);
                if adds_up {
                    e.tribute_received = e.tribute_received.saturating_add(g.tribute_received);
                    e.tribute_paid = e.tribute_paid.saturating_add(g.tribute_paid);
                }
            }
        }
    }

    /// An empire's modifiers: race, technologies and leaders.
    /// The empire's modifiers: its race's, with its technologies,
    /// leaders, government and events.
    pub fn empire_modifiers(&self, id: EmpireId) -> crate::modifiers::Modifiers {
        match &self.races {
            Some(rules) => self.empire_mods(rules, id),
            None => Default::default(),
        }
    }

    /// What `id`'s units cost as the turn found them: the figure a
    /// person's turn kept before their advisers' orders ([`Self::open_turn`]),
    /// else [`Self::unit_upkeep`].
    pub fn kept_unit_upkeep(&self, id: EmpireId) -> i64 {
        self.kept_upkeep
            .iter()
            .find(|k| k.0 == id)
            .map_or_else(|| self.unit_upkeep(id), |k| k.1)
    }

    /// What `id`'s units cost a turn (empire slots 334 and 335):
    /// its ships ([`crate::fleet::maintenance`]) and its ground units
    /// ([`Self::ground_upkeep`]).
    pub fn unit_upkeep(&self, id: EmpireId) -> i64 {
        let (Some(rules), Some(e)) = (&self.fleet_rules, self.empire(id)) else {
            return 0;
        };
        let ships = crate::fleet::maintenance(&rules.maintenance, &e.designs, &self.fleets, id);
        // No code of the original reads `FltMaint`.
        let law = self.law_factor(id, crate::modifiers::Tag::new("FltMaint"));
        let ships = match law == Fixed::ONE {
            true => ships,
            false => (Fixed::from_int(ships) * law).trunc(),
        };
        ships + self.ground_upkeep(id)
    }

    /// What `id`'s ground units cost a turn (empire slot 335,
    /// [`crate::ground::upkeep`]): those in its pool, and its forces on
    /// planets and aboard task forces.
    pub fn ground_upkeep(&self, id: EmpireId) -> i64 {
        let (Some(rules), Some(e)) = (&self.fleet_rules, self.empire(id)) else {
            return 0;
        };
        let landed = self
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| s.planets.iter())
            .flat_map(|p| p.troops.iter());
        let aboard = self
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.active())
            .flat_map(|t| t.troops.iter());
        crate::ground::upkeep(
            &rules.maintenance,
            &rules.unit_prices,
            &e.troop_pool,
            landed.chain(aboard).filter(|f| f.empire == id),
        )
    }

    /// What the empire's spies cost a turn (intelligence office slot 30,
    /// `0x689bf0`).
    pub fn spy_upkeep(&self, id: EmpireId) -> i64 {
        let (Some(rules), Some(office)) = (&self.races, self.spies.office(id)) else {
            return 0;
        };
        let heavy_foot = self.empire(id).map_or(Fixed::ONE, |e| e.heavy_foot);
        office
            .spies
            .iter()
            .flatten()
            .map(|s| crate::spies::upkeep(&rules.spies, office, s, heavy_foot))
            .sum()
    }

    /// Work out each empire's Heavy Foot of Government for the turn
    /// (empire slot 44).
    fn heavy_feet(rules: &RaceRules, galaxy: &Galaxy, empires: &mut [Empire]) {
        let mut size = vec![Fixed::ZERO; empires.len()];
        for p in galaxy.systems.iter().flatten().flat_map(|s| &s.planets) {
            if let Some(people) = p.owner.and_then(|o| size.get_mut(o.0 as usize)) {
                *people += p
                    .body
                    .regions
                    .iter()
                    .fold(Fixed::ZERO, |a, r| a + r.population);
            }
        }
        for (e, people) in empires.iter_mut().zip(size) {
            let mods = empire_mods(rules, e);
            let divisors = rules.government.heavy_foot;
            e.heavy_foot = crate::upkeep::heavy_foot(people, e.systems.len(), &mods, divisors);
        }
    }

    fn empire_mods(&self, rules: &RaceRules, id: EmpireId) -> crate::modifiers::Modifiers {
        self.empire(id)
            .map(|e| empire_mods(rules, e))
            .unwrap_or_default()
    }

    /// What `RecruitSpy` of `circle` puts in `id`'s training line, for the
    /// screens; `None` without rules.
    pub fn spy_recruit(&self, id: EmpireId, circle: u8) -> Option<crate::spies::Recruit> {
        let rules = self.races.as_deref()?;
        let mods = self.empire_mods(rules, id);
        Some(crate::spies::new_recruit(&rules.spies, &mods, circle))
    }

    /// The figures of `id`'s spy `s`, with the empire's modifiers.
    pub fn spy_figures(&self, id: EmpireId, s: &crate::spies::Spy) -> crate::spies::Figures {
        let rules = self.races.as_deref();
        let mods = rules.map(|r| self.empire_mods(r, id)).unwrap_or_default();
        crate::spies::figures(&mods, s)
    }

    /// How many recruits `id`'s office trains at once.
    pub fn spy_places(&self, id: EmpireId) -> i64 {
        let Some(rules) = self.races.as_deref() else {
            return 0;
        };
        crate::spies::training_places(&rules.spies, &self.empire_mods(rules, id))
    }

    fn spy_mut(&mut self, owner: EmpireId, slot: u16) -> Result<&mut crate::spies::Spy, Rejection> {
        self.spies
            .office_mut(owner)
            .spies
            .get_mut(usize::from(slot))
            .and_then(Option::as_mut)
            .ok_or_else(|| Rejection::Invalid(format!("no spy {slot}")))
    }

    /// Each empire's update after the orders: the intelligence budget.
    /// The build item a `BuildShips` of `id`'s `design` adds.
    pub fn ship_item(
        &self,
        id: EmpireId,
        design: u16,
        count: u8,
    ) -> Result<crate::shipyard::BuildItem, Rejection> {
        let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
        let d = empire
            .designs
            .get(usize::from(design))
            .filter(|d| !d.deleted)
            .ok_or_else(|| Rejection::Invalid(format!("no design {design}")))?;
        let mods = self
            .races
            .as_ref()
            .and_then(|r| r.race_for(empire.id, empire.race))
            .map(|i| i.modifiers(&empire.effects()))
            .unwrap_or_default();
        let tag = crate::modifiers::Tag::new("mBuildAU");
        Ok(crate::shipyard::BuildItem::new(
            design,
            count,
            d.cost,
            mods.add(tag),
            mods.mul(tag),
        ))
    }

    /// The build item and queue a `BuildBuilding` of `tech` on `id`'s
    /// planet at `orbit` of `star` would add, or why it is refused: the
    /// empire must know it and the planet have a place for it (order 61,
    /// adding a building). The screens ask this to offer what can be built.
    pub fn building_item(
        &self,
        id: EmpireId,
        star: moo3_core::StarId,
        orbit: u8,
        tech: crate::modifiers::Tag,
    ) -> Result<(crate::shipyard::BuildItem, crate::planet_buildings::Queue), Rejection> {
        self.building_item_at(id, star, orbit, tech, &Default::default())
    }

    /// [`GameState::building_item`] for one building of many on a planet:
    /// `sites` keeps what they all read of it, between calls with nothing
    /// changed.
    fn building_item_at(
        &self,
        id: EmpireId,
        star: moo3_core::StarId,
        orbit: u8,
        tech: crate::modifiers::Tag,
        sites: &std::cell::OnceCell<BuildingSites>,
    ) -> Result<(crate::shipyard::BuildItem, crate::planet_buildings::Queue), Rejection> {
        let rules = self
            .races
            .as_deref()
            .ok_or_else(|| Rejection::Invalid("no rules loaded".into()))?;
        let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
        let app = crate::planet_buildings::rule(&rules.research, tech)
            .filter(|a| {
                matches!(
                    a.building.place,
                    Some(
                        crate::planet_buildings::Place::Area(_)
                            | crate::planet_buildings::Place::Region
                            | crate::planet_buildings::Place::Planet
                    )
                )
            })
            .ok_or_else(|| Rejection::Invalid("no such building".into()))?;
        if !empire.tech.knows(&rules.research, &app.id) {
            return Err(Rejection::Invalid(format!("you do not know {}", app.id)));
        }
        let info = rules
            .race_for(empire.id, empire.race)
            .ok_or_else(|| Rejection::Invalid("no race".into()))?;
        let planet = self
            .galaxy
            .systems
            .get(star.0 as usize)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
            .filter(|p| p.owner == Some(id))
            .ok_or_else(|| {
                Rejection::Invalid(format!(
                    "no planet of yours at orbit {orbit} of star {}",
                    star.0
                ))
            })?;
        // A system seat goes on no planet of the capital's system but the
        // capital itself (planet slot `0x44c`, `0x6a34d0`).
        if tech == crate::planet_buildings::SYSTEM_SEAT
            && empire.home == Some(star)
            && empire.capital.is_some_and(|c| c != orbit)
        {
            return Err(Rejection::Invalid(
                "the capital governs its own system".into(),
            ));
        }
        let (mods, sites) = sites.get_or_init(|| {
            let mut mods = info.modifiers(&empire.effects());
            for &b in &planet.buildings {
                mods.0
                    .extend_from_slice(crate::planet_buildings::values(&rules.research, b));
            }
            let past = crate::homeworld::SiteRules::of(&self.past);
            let sites = crate::homeworld::area_sites(rules, &info, &mods, planet, past);
            (mods, sites)
        });
        let code =
            crate::planet_buildings::place_code(app, planet, &rules.placement, &sites.regions);
        if code == 0 {
            return Err(Rejection::Invalid(format!(
                "no place for {} on that planet",
                app.id
            )));
        }
        let tag = crate::modifiers::Tag::new("mBuildAU");
        let (cost, min_turns) = crate::planet_buildings::cost(
            app,
            planet.body.regions.len(),
            mods.add(tag),
            mods.mul(tag),
        );
        let item = crate::shipyard::BuildItem {
            design: 0,
            count: 1,
            cost,
            min_turns,
            turns: 0,
            progress: 0,
            building: Some((tech, code)),
            troop: false,
            governor: false,
            region: None,
            scrap: false,
        };
        let queue = crate::planet_buildings::queue_of(app).ok_or_else(|| {
            Rejection::Invalid(format!("{} is not built in a planet's queues", app.id))
        })?;
        Ok((item, queue))
    }

    /// The buildings the queue `queue` of `id`'s planet `p` of `star` can
    /// still take, in map order (`0x666020`): those the empire knows that
    /// [`crate::planet_buildings::takes`] lets in. `p` is the planet with
    /// its queues as the asker sees them, such as after this turn's orders.
    pub fn building_offers(
        &self,
        id: EmpireId,
        star: usize,
        p: &crate::system::Planet,
        queue: crate::planet_buildings::Queue,
    ) -> Vec<crate::modifiers::Tag> {
        let (Some(rules), Some(e)) = (self.races.as_deref(), self.empire(id)) else {
            return Vec::new();
        };
        let known = e.tech.known_ids(&rules.research);
        self.offers_among(id, &rules.research, &known, star, p, queue)
            .iter()
            .map(|a| crate::modifiers::Tag::new(&a.id))
            .collect()
    }

    /// [`GameState::building_offers`] for the technologies in `known`.
    pub(crate) fn offers_among<'a>(
        &self,
        id: EmpireId,
        research: &'a crate::research::ResearchRules,
        known: &std::collections::BTreeSet<&str>,
        star: usize,
        p: &crate::system::Planet,
        queue: crate::planet_buildings::Queue,
    ) -> Vec<&'a crate::projects::AppRule> {
        let rank = crate::planet_buildings::Rank::of(self, id, star, p.orbit);
        let at = moo3_core::StarId(star as u32);
        let sites = Default::default();
        let placed = |a: &crate::projects::AppRule| {
            let tag = crate::modifiers::Tag::new(&a.id);
            self.building_item_at(id, at, p.orbit, tag, &sites).is_ok()
        };
        let apps = research.applications.iter();
        apps.filter(|a| known.contains(a.id.as_str()))
            .filter(|a| crate::planet_buildings::takes(research, p, queue, rank, a, placed))
            .collect()
    }

    /// What an empire can put into the budget tab's items (slot 349):
    /// last turn's taxes and its planets' gross product, the treasury,
    /// and the intelligence budget.
    pub fn budget_available(&self, id: EmpireId) -> Option<i64> {
        let e = self.empire(id)?;
        let (gross, _) = self.gross_product(id);
        let intelligence = self.spies.office(id).map_or(0, |o| o.budget);
        Some(crate::empire::budget_available(
            e.ledger.taxes,
            gross,
            e.treasury,
            intelligence + e.maintenance + self.tribute_item(e)
                - e.ledger.debt_interest.min(0)
                - e.trade_income.min(0),
        ))
    }

    /// The systems an empire has planets in, in the order it came to
    /// have them, which is the order the original goes through them:
    /// [`crate::Empire::systems`] without those it lost, then any newer
    /// ones by star.
    pub fn system_order(&self, id: EmpireId) -> Vec<moo3_core::StarId> {
        let held = |star: &moo3_core::StarId| {
            let s = self.galaxy.systems.get(star.0 as usize);
            s.and_then(Option::as_ref)
                .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(id)))
        };
        let mut out: Vec<_> = self
            .empire(id)
            .map(|e| e.systems.iter().copied().filter(held).collect())
            .unwrap_or_default();
        let all = (0..self.galaxy.systems.len() as u32).map(moo3_core::StarId);
        let newer: Vec<_> = all.filter(held).filter(|s| !out.contains(s)).collect();
        out.extend(newer);
        out
    }

    /// The planets an empire has, by system, in the order it came to have
    /// them (empire slot 181, `0x6763b0`: its sectors, their systems, their
    /// planets). A system lost and won back keeps its place
    /// ([`crate::Empire::systems`]); a planet does not.
    pub fn planet_order(&self, id: EmpireId) -> Vec<(moo3_core::StarId, Vec<u8>)> {
        let Some(e) = self.empire(id) else {
            return Vec::new();
        };
        let mut held = e.holdings.clone();
        crate::sharing::hold(&mut held, id, &self.galaxy.systems);
        let mut out: Vec<_> = held
            .into_iter()
            .map(|(star, orbits)| (moo3_core::StarId(star), orbits))
            .collect();
        // Stable: systems newer than that list stay as they were gained.
        let place = |star| e.systems.iter().position(|s| *s == star);
        out.sort_by_key(|(star, _)| place(*star).unwrap_or(usize::MAX));
        out
    }

    /// The rest of slot 78's payments: military maintenance (item 9),
    /// additional research and military grants (items 2 and 1; the grants
    /// are spent once the planets have spent their own money,
    /// [`crate::military_grants`]), then the unrest item
    /// ([`crate::budget::unrest`]), which reaches the planets in the
    /// empire's planet order, then the grants to planets (item 0,
    /// `0x65d830`), which every empire pays, a person's too (pass 121).
    /// Where a grant lands is not found yet (planet `+0x40`, which nothing
    /// was found to read), so the port only takes it off the treasury.
    ///
    /// `tributes` are 1.3's as the turn opened ([`Self::tributes`]): each is
    /// paid once, in debt too, unless one of the two has gone since.
    fn pay_budget_items(&mut self, tributes: &[crate::diplomacy::Tribute]) {
        let adds_up = self.tribute_adds_up();
        let alive = |id| self.empire(id).is_some_and(|e| e.alive);
        let mut due = tributes.to_vec();
        due.retain(|t| !adds_up && alive(t.from) && alive(t.to));
        let loss_of = |item: usize| {
            let rules = self.races.as_ref();
            rules
                .and_then(|r| r.government.transfer_loss.get(item).copied())
                .unwrap_or(Fixed::ZERO)
        };
        let loss = loss_of(crate::empire::UNREST);
        let grant_loss = loss_of(crate::empire::GRANTS);
        for i in 0..self.empires.len() {
            let e = &self.empires[i];
            if !e.alive {
                continue;
            }
            let id = e.id;
            let items = e.budget_items;
            let lost = self.grant_planets(id, items[crate::empire::GRANTS], grant_loss);
            let mut at = Vec::new();
            let mut planets = Vec::new();
            for (star, s) in self.galaxy.systems.iter().enumerate() {
                let owned = s.iter().flat_map(|s| &s.planets);
                for p in owned.filter(|p| p.owner == Some(id)) {
                    at.push((moo3_core::StarId(star as u32), p.orbit));
                    planets.push(crate::budget::Planet {
                        unrest: crate::government::planet_unrest(&p.body.regions),
                        gross_product: p.economy.gross_product,
                    });
                }
            }
            let unrest = crate::budget::unrest(items[crate::empire::UNREST], loss, &planets);
            let bought = at.into_iter().zip(&unrest.reductions);
            self.calmed.extend(
                bought
                    .filter(|(_, v)| **v > Fixed::ZERO)
                    .map(|((star, orbit), v)| (star, orbit, *v)),
            );
            let e = &mut self.empires[i];
            e.transfers_lost += lost;
            // Item 4: the interest on last turn's debt.
            let interest = -e.ledger.debt_interest.min(0);
            e.owed += interest;
            // Item 7: tribute, in the original the total paid over the game.
            let tribute = if adds_up {
                e.tribute_item
            } else {
                let of = |who: fn(&crate::diplomacy::Tribute) -> EmpireId| -> i64 {
                    due.iter().filter(|t| who(t) == id).map(|t| t.amount).sum()
                };
                of(|t| t.from) - of(|t| t.to)
            };
            e.treasury = e.treasury
                - interest
                - tribute
                - e.maintenance
                - items[crate::empire::ADDITIONAL_RESEARCH]
                - items[crate::empire::MILITARY_GRANTS]
                - unrest.cost()
                - items[crate::empire::GRANTS].max(0);
        }
    }

    /// Hand an empire's grants to its planets (item 0, `0x65d830`): those
    /// that asked ([`crate::empire::Empire::asks`]), or the neediest when
    /// none did. Returns what is lost on the way. Planets it no longer
    /// owns drop off the list (the original only drops those whose
    /// governor is gone).
    fn grant_planets(&mut self, id: EmpireId, amount: i64, loss: Fixed) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let values = crate::planet_value::Valuer::new(self);
        let asker = |star: usize, p: &crate::system::Planet, weight: i64| crate::budget::Asker {
            weight,
            available: crate::spending::available(&p.budget, p.economy.gross_product),
            income: p.budget.income,
            balance: p.budget.balance,
            fixed: p.budget.fixed_costs(),
            value: values.kept(star, p),
        };
        let mut at: Vec<(moo3_core::StarId, u8)> = Vec::new();
        let mut askers = Vec::new();
        let asks = self.empire(id).map(|e| e.asks.clone()).unwrap_or_default();
        for (star, orbit, weight) in asks {
            let system = self.galaxy.systems.get(star.0 as usize);
            let planet = system
                .and_then(Option::as_ref)
                .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
                .filter(|p| p.owner == Some(id));
            if let Some(p) = planet {
                at.push((star, orbit));
                askers.push(asker(star.0 as usize, p, weight));
            }
        }
        if askers.iter().all(|a| a.weight == 0) {
            let mut places = Vec::new();
            let mut all = Vec::new();
            for star in self.system_order(id) {
                let system = self.galaxy.systems.get(star.0 as usize);
                let planets = system.and_then(Option::as_ref).map(|s| &s.planets);
                for p in planets.into_iter().flatten() {
                    if p.owner == Some(id) {
                        places.push((star, p.orbit));
                        all.push(asker(star.0 as usize, p, crate::budget::UNASKED));
                    }
                }
            }
            for k in crate::budget::unasked(&all) {
                at.push(places[k]);
                askers.push(all[k]);
            }
        }
        let grants = crate::budget::grants(amount, loss, &askers);
        for g in &grants {
            let (star, orbit) = at[g.to];
            let system = self.galaxy.systems.get_mut(star.0 as usize);
            let planets = system.and_then(Option::as_mut).map(|s| &mut s.planets);
            if let Some(p) = planets.into_iter().flatten().find(|p| p.orbit == orbit) {
                p.budget.granting += g.amount;
            }
        }
        // The ones served are off the list; any others wait.
        let waiting = (0..at.len())
            .filter(|k| !grants.iter().any(|g| g.to == *k))
            .map(|k| (at[k].0, at[k].1, askers[k].weight))
            .collect();
        if let Some(e) = self.empire_mut(id) {
            e.asks = waiting;
        }
        grants.iter().map(|g| g.lost).sum()
    }

    /// Take ships of the designs `which` picks out of an empire's military
    /// queues (`0x6a9510`, `0x6a9430`): of the first three items of each,
    /// those nothing was put into yet. With `started` the others of those
    /// three are marked to be scrapped.
    fn drop_builds(&mut self, id: EmpireId, which: impl Fn(u16) -> bool, started: bool) {
        // The systems may be shared with other copies of the game, which
        // changing them ends.
        let has = |p: &crate::system::Planet| {
            p.owner == Some(id)
                && p.ship_queue
                    .iter()
                    .take(3)
                    .any(|i| !i.troop && which(i.design))
        };
        if !self
            .galaxy
            .systems
            .iter()
            .flatten()
            .any(|s| s.planets.iter().any(has))
        {
            return;
        }
        let planets = self.galaxy.systems.iter_mut().flatten();
        let planets = planets.flat_map(|s| &mut s.planets);
        for p in planets.filter(|p| p.owner == Some(id)) {
            crate::shipyard::drop_ships(&mut p.ship_queue, &which, started);
        }
    }

    /// Scrap the marked ships that are in reserve (`reserve`), or those of
    /// the systems, and pay their owners ([`crate::force_cuts::scrap_ship`]).
    fn scrap_marked(
        &mut self,
        marks: &std::collections::BTreeSet<moo3_core::ShipId>,
        reserve: bool,
    ) {
        let Some(rules) = self.fleet_rules.clone() else {
            return;
        };
        for id in marks {
            let Some(ship) = self.fleets.ships.get_mut(id.0 as usize) else {
                continue;
            };
            let Some(e) = self.empires.iter_mut().find(|e| e.id == ship.owner) else {
                continue;
            };
            if crate::force_cuts::in_reserve(&e.designs, ship) == reserve {
                let refund = crate::force_cuts::scrap_ship(&rules, &e.designs, ship);
                e.treasury = e.treasury.saturating_add(refund);
            }
        }
    }

    /// Each empire's military scraps the forces its maintenance budget
    /// cannot pay for (`0x632850`, from `tEmpire` slot 78 once the items
    /// are paid): when the item is more than 1 below what its units cost
    /// (`owed`, as the turn found them), by the difference. The scrap
    /// value goes into the treasury and the empire is told
    /// (`MilitaryMaintReserveScrap`). See [`crate::force_cuts::cut`].
    ///
    /// In a game of version 1.3 a ship or unit counts for what it costs, and
    /// what the orders since took off the cost is not scrapped for again.
    fn cut_forces(&mut self, owed: &[(EmpireId, i64)]) {
        let Some(rules) = self.fleet_rules.clone() else {
            return;
        };
        let mut rng = self.take_dice();
        for &(id, owed) in owed {
            let (owed, counting) = if self.force_cuts_fit() {
                let ships = self.law_factor(id, crate::modifiers::Tag::new("FltMaint"));
                let counting = crate::force_cuts::Counting::AsPaid { ships };
                (owed.min(self.unit_upkeep(id)), counting)
            } else {
                (owed, crate::force_cuts::Counting::AsInReserve)
            };
            let Some(e) = self.empires.iter_mut().find(|e| e.id == id && e.alive) else {
                continue;
            };
            if e.maintenance + 1 >= owed {
                continue;
            }
            let cut = crate::force_cuts::cut(
                &rules,
                id,
                owed - e.maintenance,
                counting,
                crate::force_cuts::Forces {
                    designs: &e.designs,
                    fleets: &mut self.fleets,
                    pool: &mut e.troop_pool,
                    landed: self
                        .galaxy
                        .systems
                        .iter_mut()
                        .flatten()
                        .flat_map(|s| s.planets.iter_mut())
                        .map(|p| &mut p.troops)
                        .collect(),
                },
                &mut rng,
            );
            e.treasury = e.treasury.saturating_add(cut.refund);
            self.reports.push(crate::reports::Report::new(
                id,
                crate::reports::kind::MILITARY_MAINT_RESERVE_SCRAP,
            ));
        }
        self.keep_dice(rng);
    }

    fn spy_budgets(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let mut rng = self.take_dice();
        let keep = self.spies_count();
        for i in 0..self.empires.len() {
            if !self.empires[i].alive {
                continue;
            }
            let id = self.empires[i].id;
            let mods = self.empire_mods(&rules, id);
            let office = self.spies.office_mut(id);
            let budget = office.budget;
            let goal = self.empires[i].research_goal.tag.is_some();
            let foot = self.empires[i].heavy_foot;
            let spent = crate::spies::budget(
                &rules.spies,
                &mods,
                office,
                id,
                (goal, foot, keep),
                &mut self.reports,
                &mut rng,
            );
            let e = &mut self.empires[i];
            e.treasury = e.treasury - budget - spent;
            // Slot 78 then clears the senate's trade (`+0x338`).
            e.ledger.senate_trade = 0;
        }
        self.keep_dice(rng);
    }

    /// Step 6: the five spy phases, each run by every empire in turn.
    fn spy_phases(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        let empires = spy_empires(&rules, &self.empires);
        let planets = self.planet_lists();
        let world = crate::spies::World {
            rules: &rules.spies,
            empires: &empires,
            planets: &planets,
        };
        let mut rng = self.take_dice();
        let mut spies = std::mem::take(&mut self.spies);
        let mut host = EventHost {
            state: self,
            rules: &rules,
        };
        // The missions still acting strike first (`0x6cecf0`).
        crate::spies::lasting_turn(&world, &mut spies, &mut host, &mut rng);
        for phase in 1..=5 {
            crate::spies::phase(&world, &mut spies, phase, &mut host, &mut rng);
        }
        self.spies = spies;
        self.keep_dice(rng);
    }

    /// The spies' part of a turn alone: the five phases, then the start of
    /// each empire's next turn. For probes that want the odds of each spy over
    /// many dice without playing whole turns.
    #[doc(hidden)]
    pub fn play_spies(&mut self, past: PastRules) {
        self.past = past;
        self.spy_phases();
        let Some(rules) = self.races.clone() else {
            return;
        };
        let mut rng = self.take_dice();
        Self::spies_start_turn(
            &rules,
            (
                &self.empires,
                &self.diplomacy,
                &mut self.spies,
                &self.events,
            ),
            &mut self.reports,
            &mut rng,
        );
        self.keep_dice(rng);
    }

    /// What `me`'s border policy towards `other` and the powers add to the
    /// risk of spying on it, none for strangers and under enforced peace.
    fn spy_risk(
        diplomacy: &crate::diplomacy::Diplomacy,
        events: &crate::events::Events,
        me: EmpireId,
        other: EmpireId,
    ) -> Option<i64> {
        let r = diplomacy
            .relation(me, other)
            .filter(|r| r.stance != crate::diplomacy::Stance::EnforcedPeace)?;
        let policy = r.side(me).map_or(0, |s| match s.border_policy {
            0 => -1,
            p @ 1..=3 => i64::from(p),
            _ => 0,
        });
        Some(policy + crate::spies::power_risk(events, me, other))
    }

    /// The original plays each empire's whole turn before the next one's, so
    /// an office that starts after a lower empire made contact already weighs
    /// the risk of that empire (`0x6736f0`: the office, then `0x67b3b0`). The
    /// others weigh it from the next turn on.
    fn weigh_new_contacts(&mut self, met: &[crate::reports::Report]) {
        let first = |r: &&crate::reports::Report| r.kind == crate::reports::kind::FIRST_CONTACT;
        let told: Vec<_> = met.iter().filter(first).collect();
        // Both empires are told, the one that made contact first.
        for pair in told.chunks(2) {
            let [by, with] = pair else { continue };
            let (by, with) = (by.empire, with.empire);
            if by > with {
                continue;
            }
            let base = Self::spy_risk(&self.diplomacy, &self.events, with, by);
            let office = self.spies.office_mut(with);
            if let (Some(base), Some(&edge)) = (base, office.advantage.get(by.0 as usize)) {
                office.risk[by.0 as usize] = crate::spies::risk(base, edge);
            }
        }
    }

    /// The start of each empire's turn: its office's edges, risks and
    /// spies' luck.
    fn spies_start_turn(
        rules: &RaceRules,
        state: (
            &[Empire],
            &crate::diplomacy::Diplomacy,
            &mut crate::spies::Spies,
            &crate::events::Events,
        ),
        reports: &mut Vec<crate::reports::Report>,
        rng: &mut GameRng,
    ) {
        let (all, diplomacy, spies, events) = state;
        let empires = spy_empires(rules, all);
        let world = crate::spies::World {
            rules: &rules.spies,
            empires: &empires,
            planets: &[],
        };
        for e in empires.iter().filter(|e| e.alive) {
            // An empire is risky to spy on only once they have met and
            // are not under enforced peace (`0x5bdfb0`). The relation and
            // casus belli bands never count (the original compares band
            // numbers with relation values); this empire's border policy
            // towards it does, and so do the powers.
            let alive = |id: EmpireId| empires.iter().any(|o| o.id == id && o.alive);
            let risk =
                |id: EmpireId| alive(id).then(|| Self::spy_risk(diplomacy, events, e.id, id))?;
            let office = spies.office_mut(e.id);
            crate::spies::start_turn(&world, office, e.id, &risk, reports, rng);
        }
    }

    /// What the senate's vote count reads about an empire: systems it
    /// holds a planet in, its planets and its whole population points.
    fn holdings(&self, e: EmpireId) -> crate::senate::Holdings {
        let mut h = crate::senate::Holdings::default();
        let mut population = Fixed::ZERO;
        for sys in self.galaxy.systems.iter().flatten() {
            let mut here = false;
            for p in sys.planets.iter().filter(|p| p.owner == Some(e)) {
                here = true;
                h.planets += 1;
                for r in &p.body.regions {
                    population += r.population;
                }
            }
            h.systems += i64::from(here);
        }
        h.population = population.trunc();
        h
    }

    /// What diplomacy reads about every living empire.
    pub(crate) fn parties(&self, rules: &RaceRules) -> Vec<crate::diplomacy::Party> {
        self.empires
            .iter()
            .filter(|e| e.alive)
            .map(|e| self.party(rules, e))
            .collect()
    }

    /// Lets the forced labourers of an empire that forbids them go.
    fn free_labourers(&mut self, id: EmpireId) {
        let mut empires = self.empires.iter_mut();
        if let Some(e) = empires.find(|e| e.id == id && e.no_labourers) {
            let systems = self.galaxy.systems.iter_mut().flatten();
            let planets = systems.flat_map(|s| s.planets.iter_mut());
            let own = planets.filter(|p| p.owner == Some(id));
            crate::labour::free(&mut e.labourers, own);
        }
    }

    /// Every empire's forced labour step ([`crate::labour`]), with the
    /// planets' values and areas' room worked out first. Planets nobody
    /// owns let their labourers go.
    fn labour_facts(&self, rules: &RaceRules) -> Vec<Vec<crate::labour::Facts>> {
        let effects: Vec<Vec<crate::modifiers::Entry>> =
            self.empires.iter().map(Empire::effects).collect();
        let mut facts: Vec<Vec<crate::labour::Facts>> = Vec::new();
        let values = crate::planet_value::Valuer::new(self);
        for (star, system) in self.galaxy.systems.iter().enumerate() {
            let planets = system.iter().flat_map(|s| &s.planets);
            facts.push(
                planets
                    .map(|p| match p.owner.and_then(|o| self.empire(o)) {
                        Some(e) => crate::labour::Facts {
                            capacity: crate::homeworld::labour_capacity(
                                rules,
                                e.race,
                                effects.get(e.id.0 as usize).map_or(&[], Vec::as_slice),
                                p,
                            ),
                            value: i64::from(values.kept(star, p)),
                        },
                        None => crate::labour::Facts::default(),
                    })
                    .collect(),
            );
        }
        facts
    }

    fn forced_labour(
        rules: &RaceRules,
        facts: &[Vec<crate::labour::Facts>],
        systems: &mut [Option<crate::system::StarSystem>],
        empires: &mut [Empire],
        rng: &mut GameRng,
    ) {
        for p in systems
            .iter_mut()
            .flatten()
            .flat_map(|s| s.planets.iter_mut())
            .filter(|p| p.owner.is_none())
        {
            p.labourers.clear();
            for r in &mut p.body.regions {
                r.labourers = Default::default();
            }
        }
        for e in empires.iter_mut().filter(|e| e.alive) {
            let info = rules.race_for(e.id, e.race);
            let species = info.as_ref().map_or(0, |i| i.race.species);
            let owner = crate::labour::Owner {
                people: info.as_ref().map_or(
                    crate::system::People {
                        species: 0,
                        race: 0,
                    },
                    crate::migration::people_of,
                ),
                allowed: !e.no_labourers
                    && crate::labour::allowed(&rules.government, species, e.government),
                slave_oppression: e.slave_oppression,
            };
            let mut planets: Vec<(&mut crate::system::Planet, crate::labour::Facts)> = systems
                .iter_mut()
                .zip(facts)
                .flat_map(|(s, f)| {
                    s.iter_mut()
                        .flat_map(|s| s.planets.iter_mut())
                        .zip(f.iter().cloned())
                })
                .filter(|(p, _)| p.owner == Some(e.id))
                .collect();
            let named = |p| rules.by_table(p);
            crate::labour::empire_turn(
                &rules.labour,
                &owner,
                &mut e.labourers,
                &mut planets,
                &named,
                rng,
            );
        }
    }

    /// The size and starting value of a trade agreement of `kind` that
    /// `from` offers `to` now ([`crate::diplomacy::trade_size`]); `None`
    /// for the kinds that have none.
    pub fn trade_offer(&self, kind: u8, from: EmpireId, to: EmpireId) -> Option<(u32, Fixed)> {
        let col = crate::diplomacy::trade_column(kind)?;
        let rules = self.races.as_ref()?;
        Some(crate::diplomacy::trade_size(
            &rules.diplomacy.trade[col],
            col == 1,
            &self.party(rules, self.empire(from)?),
            &self.party(rules, self.empire(to)?),
        ))
    }

    /// What diplomacy reads about an empire.
    pub(crate) fn party(&self, rules: &RaceRules, e: &Empire) -> crate::diplomacy::Party {
        let info = rules.race_for(e.id, e.race);
        let species = info.as_ref().map_or(0, |i| i.race.species);
        let mods = info
            .as_ref()
            .map(|i| i.modifiers(&e.effects()))
            .unwrap_or_default();
        let no_slaves =
            e.no_labourers || !crate::labour::allowed(&rules.government, species, e.government);
        let (gross_product, _) = self.gross_product(e.id);
        crate::diplomacy::Party {
            id: e.id,
            species: usize::try_from(species).unwrap_or(0),
            government: usize::from(e.government),
            no_slaves,
            mods,
            gross_product,
            research: e.research,
            taxes: e.ledger.taxes,
            series: crate::government::series(e.government),
            member: self.senate.sits(e.id),
            stars: crate::trade_stars::TradeStars::of(&self.galaxy, e),
        }
    }

    /// The computer players' orders ([`ai::orders`]), each empire's on a
    /// thread of its own when there are several. The draws they make count
    /// as this thread's, so the turn's draw count is the same either way.
    fn ai_orders(&self, ids: &[EmpireId]) -> Vec<Vec<Command>> {
        let work = |id: EmpireId| {
            let before = moo3_core::rng::draws();
            let commands = ai::orders(self, id);
            (commands, moo3_core::rng::draws().wrapping_sub(before))
        };
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        if ids.len() < 2 || threads < 2 {
            return ids.iter().map(|&id| ai::orders(self, id)).collect();
        }
        let done: Vec<(Vec<Command>, u64)> = std::thread::scope(|s| {
            let running: Vec<_> = ids.iter().map(|&id| s.spawn(move || work(id))).collect();
            running
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        done.into_iter()
            .map(|(commands, n)| {
                moo3_core::rng::add_draws(n);
                commands
            })
            .collect()
    }

    /// Carries out the turn's [`Command::HandOver`] orders, once the turn is
    /// played and before the next opens, which a person's advisers do.
    fn hand_over_empires(&mut self, report: &TurnReport) {
        for (_, c) in &report.applied {
            if let Command::HandOver { empire, controller } = c {
                if let Some(e) = self.empire_mut(*empire) {
                    e.controller = *controller;
                    e.auto_run = false;
                }
                if *controller == Controller::Human {
                    self.end_duties(*empire);
                }
            }
        }
    }

    /// The person gets the task forces without the duties the computer gave
    /// them (`0x624460`: order 73 with mission -1 for every one but those sent
    /// to settle; one in retreat takes no order). Their routes stay.
    fn end_duties(&mut self, empire: EmpireId) {
        let tfs = self.fleets.task_forces.iter_mut();
        tfs.filter(|t| t.owner == empire && t.active() && !t.blocked)
            .for_each(|t| t.duty = None);
    }

    fn age_kept_orders(&mut self) {
        for e in &mut self.empires {
            crate::government::age_kept_orders(&mut e.kept_orders);
        }
    }

    fn apply_orders(
        &mut self,
        orders: &[CommandBuffer],
        report: &mut TurnReport,
        steps: &mut Steps,
    ) {
        // Who plays each empire this turn comes first: the computer orders
        // for a player who left in the turn they leave, as the original's
        // does (`0x4c6ac0`), and one who is back has their orders taken.
        let first_new = self.fleets.task_forces.len();
        let mut opened = Vec::new();
        // Whose computer's orders the person's own follow, and who has the
        // empire after those of the computer.
        let mut shared: Vec<(EmpireId, Controller)> = Vec::new();
        for b in orders {
            if b.issuer != Issuer::System || b.turn != self.turn {
                continue;
            }
            for c in &b.commands {
                if let Command::ShareTurn { empire, controller } = c {
                    if self.shares_turn(*empire) && !shared.iter().any(|s| s.0 == *empire) {
                        shared.push((*empire, *controller));
                    }
                }
                if let Command::SetController { empire, .. } = c {
                    // Refusals are reported with the turn's other orders.
                    let _ = self.apply(b.issuer, c);
                    if !self.past.back_without_advisers {
                        // What they are told is of the turn that ends.
                        let told = self.reports.len();
                        opened.push((*empire, self.open_turn_for(*empire)));
                        self.reports.truncate(told);
                    }
                }
            }
        }
        if self.past.before_kept_orders {
            self.age_kept_orders();
        }
        // What each empire's units cost as the turn finds them (`+0x2bc`
        // and `+0x2c0`, kept by the economy turn): what the finance
        // adviser reads, and what the maintenance budget is held against
        // once it is paid.
        let upkeep: Vec<(EmpireId, i64)> = self
            .empires
            .iter()
            .filter(|e| e.alive)
            .map(|e| {
                let kept = self
                    .kept_upkeep
                    .iter()
                    .find(|k| k.0 == e.id && e.controller == Controller::Human);
                (e.id, kept.map_or_else(|| self.unit_upkeep(e.id), |k| k.1))
            })
            .collect();
        // AI orders come from the start-of-turn state, before anyone's
        // orders change it. Each computer player's are worked out on a
        // thread of its own (they only read the state and draw from their
        // own streams), and taken in empire order.
        let ids: Vec<EmpireId> = self
            .empires
            .iter()
            .filter(|e| e.alive && e.controller == Controller::Ai)
            .map(|e| e.id)
            .collect();
        let mut buffers: Vec<CommandBuffer> = self
            .ai_orders(&ids)
            .into_iter()
            .zip(&ids)
            .map(|(commands, &id)| CommandBuffer {
                issuer: Issuer::Empire(id),
                turn: self.turn,
                commands,
            })
            .collect();
        // Then every empire's slot 9 empties its military's lists
        // (`0x6240b0`): a task force made from here on is new to the
        // military's next orders.
        self.fleets.empty_lists();
        // Slot 9 also clears the war counters (`+0x5c8` to `+0x5d0`).
        self.diplomacy.clear_counters();
        // The computers saw what they sent last turn and what was said to
        // them; both are forgotten before this turn's orders.
        self.diplomacy.start_turn();
        // What the players were shown, before the orders change it.
        let tributes = self.tributes();
        // The AI's last step checks the treasury (order 96).
        let computers: Vec<EmpireId> = buffers
            .iter()
            .filter_map(|b| match b.issuer {
                Issuer::Empire(id) => Some(id),
                _ => None,
            })
            .collect();
        for id in computers {
            self.check_treasury(id);
        }

        let mut submitted: Vec<&CommandBuffer> = orders.iter().collect();
        // Stable sort: a duplicate keeps its submission position, so the
        // first one sent wins.
        submitted.sort_by_key(|b| b.issuer);
        let mut last: Option<Issuer> = None;
        for b in submitted {
            let refuse = if b.turn != self.turn {
                Some(Rejection::WrongTurn {
                    expected: self.turn,
                    got: b.turn,
                })
            } else if last == Some(b.issuer) {
                Some(Rejection::DuplicateBuffer)
            } else {
                match b.issuer {
                    Issuer::System => None,
                    Issuer::Empire(id) => match self.empire(id) {
                        Some(e) if !e.alive => Some(Rejection::NoSuchIssuer),
                        Some(e)
                            if e.controller == Controller::Ai
                                && !shared.iter().any(|s| s.0 == id) =>
                        {
                            Some(Rejection::IssuerIsAi)
                        }
                        Some(_) => None,
                        None => Some(Rejection::NoSuchIssuer),
                    },
                }
            };
            if let Some(reason) = refuse {
                report.rejected.push(Rejected {
                    issuer: b.issuer,
                    command: None,
                    reason,
                });
                continue;
            }
            last = Some(b.issuer);
            buffers.push(b.clone());
        }
        buffers.sort_by_key(|b| b.issuer);

        // The computer's orders come before those of the person who shares the
        // turn, who names the task forces they form as their own.
        let mut before: Option<(Issuer, Made)> = None;
        for b in buffers {
            let scraps = |c: &Command| {
                matches!(
                    c,
                    Command::ScrapBuild { .. } | Command::ClearDesignBuilds { started: true, .. }
                )
            };
            let scraps = b.commands.iter().any(scraps);
            let forbids = |c: &Command| matches!(c, Command::SetForcedLabour { allowed: false });
            let forbids = b.commands.iter().any(forbids);
            let second = before.take().filter(|m| m.0 == b.issuer);
            let after_computer = second.is_some();
            let mut made = second.map_or_else(|| Made::new(first_new), |m| m.1);
            let sharing = shared.iter().find(|s| Issuer::Empire(s.0) == b.issuer);
            self.by_hand = sharing.filter(|_| after_computer).map(|s| s.0);
            for (id, forces) in &opened {
                if b.issuer == Issuer::Empire(*id) {
                    made.forces.extend(forces);
                }
            }
            for (i, mut c) in b.commands.into_iter().enumerate() {
                match self.carry_out(b.issuer, &mut c, &mut made) {
                    Ok(()) => report.applied.push((b.issuer, c)),
                    Err(reason) => report.rejected.push(Rejected {
                        issuer: b.issuer,
                        command: Some(i),
                        reason,
                    }),
                }
            }
            self.by_hand = None;
            if let (Some(&(id, controller)), false) = (sharing, after_computer) {
                before = Some((b.issuer, made));
                // The viceroys are part of the computer's run as the turn
                // opens, so they come before the person's orders.
                self.viceroys_run(id);
                let cost = upkeep.iter().find(|u| u.0 == id);
                self.kept_upkeep.extend(cost.copied());
                if let Some(e) = self.empire_mut(id) {
                    e.controller = controller;
                    e.auto_run &= controller == Controller::Ai;
                }
            }
            if scraps {
                let systems = self.galaxy.systems.iter_mut().flatten();
                let planets = systems.flat_map(|s| &mut s.planets);
                planets.for_each(crate::zoning::drop_scrapped);
            }
            if let (true, Issuer::Empire(id)) = (forbids, b.issuer) {
                self.free_labourers(id);
            }
        }
        // Answers to messages take effect right after the orders
        // (`0x4ac530` → `0x5bea10`).
        if let Some(rules) = self.races.clone() {
            let parties = self.parties(&rules);
            let mut surrender_rng = self.take_dice();
            let moved = crate::diplomacy::settle_replies(
                &mut self.diplomacy,
                &rules.diplomacy,
                &parties,
                &mut surrender_rng,
            );
            self.keep_dice(surrender_rng);
            let mut rng = self.take_dice();
            crate::diplomacy::join_wars(&mut self.diplomacy, &rules.diplomacy, &parties, &mut rng);
            self.end_tributes_at_war();
            let adds_up = self.tribute_adds_up();
            let mut host = EventHost {
                state: self,
                rules: &rules,
            };
            for m in moved {
                for item in &m.items {
                    if m.goodwill {
                        let research = &rules.research;
                        crate::exchange::warm(host.state, research, m.from, m.to, item.goods);
                    }
                    match item.goods {
                        crate::exchange::Goods::Tech(app) => {
                            host.learn_at_once(m.to, usize::from(app), true, &mut rng);
                        }
                        crate::exchange::Goods::Planet { star, orbit } => {
                            host.state.hand_over(star, orbit, m.from, m.to);
                        }
                        crate::exchange::Goods::Promise { kind, against } => {
                            crate::diplomacy::keep_promise(
                                &mut host.state.diplomacy,
                                &rules.diplomacy,
                                &parties,
                                (m.from, m.to),
                                (kind, against),
                                if adds_up {
                                    crate::diplomacy::promised_tribute(item)
                                } else {
                                    crate::diplomacy::whole_tribute(item)
                                },
                                &mut rng,
                            );
                        }
                    }
                }
            }
            self.keep_dice(rng);
        }
        steps.at(Step::Research, &self.reports);
        self.spend_research();
        // Each empire's update first scraps the reserve ships its player
        // marked (`0x6777c0`).
        let marks = std::mem::take(&mut self.scrap_marks);
        self.scrap_marked(&marks, true);
        // Each empire's update (`tEmpire` slot 78): last turn's trade
        // income goes into the treasury.
        for e in &mut self.empires {
            e.treasury = e.treasury.saturating_add(e.trade_income);
            // A loss is budget item 6.
            e.owed = -e.trade_income.min(0);
            e.trade_income = 0;
        }
        // The same update pays the intelligence budget (budget item 8),
        // then the office pays upkeep and trains recruits (office slot 12).
        steps.at(Step::Training, &self.reports);
        self.spy_budgets();
        steps.at(Step::ForceCuts, &self.reports);
        self.pay_budget_items(&tributes);
        self.cut_forces(&upkeep);
        // Then each system scraps its own marked ships before its planets
        // spend (slot 45, `0x6da450`).
        self.scrap_marked(&marks, false);
        // Task forces move right after orders, in each empire's update
        // (`tEmpire` slot 78 reaches every sector's slot 45, `0x6c34a0`). Those
        // marked to end do so instead.
        if !self.past.disbands_after_battles {
            self.end_marked_task_forces(steps);
        }
        let costs = self
            .fleet_rules
            .as_ref()
            .map(|r| r.travel)
            .unwrap_or_default();
        let designs: Vec<&[crate::fleet::Design]> =
            self.empires.iter().map(|e| e.designs.as_slice()).collect();
        crate::travel::move_fleets(
            &mut self.fleets,
            &designs,
            &costs,
            &self.galaxy,
            &self.diplomacy,
        );
        // Then marked ground forces break up, before the planets spend.
        if !self.past.disbands_after_battles {
            self.break_up_marked_forces();
        }
    }

    /// The step after the orders (`0x4ac530`) starts each empire's update
    /// with its research (`0x55cf00`): last turn's points go into the
    /// fields and its projects run a turn. So a technology finished now
    /// counts in this turn's production.
    fn spend_research(&mut self) {
        let Some(rules) = self.races.clone() else {
            return;
        };
        // Every empire's modifier lists are filled again first (`0x4ac140`,
        // slot 47), with what the orders changed.
        for e in &mut self.empires {
            e.leader_effects = crate::leaders::modifiers(&rules.leaders, &e.entourage);
            e.government_effects = government_effects(&rules, e);
        }
        let mut research_rng = self.take_dice();
        for e in self.empires.iter_mut().filter(|e| e.alive) {
            let mut mods = rules
                .race_for(e.id, e.race)
                .map(|i| tech_modifiers(i.race))
                .unwrap_or_default();
            mods.0.extend(e.effects());
            // The turn's points flow into the fields along the split
            // made when orders were applied (`0x55cf00`): the AI's
            // research ministry splits last turn's points with its new
            // sliders (order 93, see `ai.rs`).
            let tag = |t: &str| mods.add(crate::modifiers::Tag::new(t));
            let scores = crate::projects::Scores {
                seed: self.seed,
                empire: e.id.0,
                slave_oppression: e.slave_oppression,
                over: tag("TechOver"),
                disc: tag("TechDisc"),
                pos: tag("TechPosO"),
                leader: e.jobs.research_ability(),
                edition: self.edition,
                killed_keeps: self.past.before_lost_seats,
            };
            // Each field that completes a level is told
            // (`TechTheoreticalComplete`), with the level.
            let mut levels = Vec::new();
            let mut told = Vec::new();
            e.tech.turn(
                &rules.research,
                e.research,
                &scores,
                &mut research_rng,
                &mut levels,
                &mut told,
            );
            for (f, level) in levels {
                if let Some(rule) = rules.research.fields.get(f) {
                    self.reports.push(
                        crate::reports::Report::new(e.id, crate::reports::kind::TECH_LEVEL)
                            .value1(crate::reports::Value::Field(rule.id.clone()))
                            .value2(crate::reports::Value::Number(i64::from(level))),
                    );
                }
            }
            // Then what its projects tell (`0x55e910`).
            for (app, t) in told {
                self.reports.extend(t.report(&rules.research, e.id, app));
            }
        }
        self.keep_dice(research_rng);
    }

    /// Carry out one of an issuer's orders ([`Self::apply`]), one that names
    /// a task force the same orders form this turn included ([`Made`]).
    /// `command` then names it by its real number.
    fn carry_out(
        &mut self,
        issuer: Issuer,
        command: &mut Command,
        made: &mut Made,
    ) -> Result<(), Rejection> {
        if let Some(id) = command.task_force_mut() {
            *id = made
                .real(*id)
                .ok_or_else(|| Rejection::Invalid(format!("task force {} was not formed", id.0)))?;
        }
        let before = self.fleets.task_forces.len();
        let done = self.apply(issuer, command);
        if command.forms_task_force() {
            let new = self.fleets.task_forces.get(before).map(|t| t.id);
            made.forces.push(new);
        }
        done
    }

    /// The game as `me` sees it with `orders` given and the turn not ended:
    /// those that show at once ([`Command::shows_at_once`]) are carried out,
    /// one after another as given, by the turn's own rules. Each task force
    /// formed has the number an order names it by this turn ([`Made`]). Other
    /// orders are left to the screens, which show them as waiting. This is for
    /// looking at only: the turn is played from the game itself.
    pub fn with_orders_shown(&self, me: EmpireId, orders: &[Command]) -> GameState {
        let mut seen = self.clone();
        seen.by_hand = Some(me);
        let mut made = Made::new(self.fleets.task_forces.len());
        for c in orders.iter().filter(|c| c.shows_at_once()) {
            let count = seen.fleets.task_forces.len();
            // The turn refuses what is refused here, and says so then.
            let _ = seen.carry_out(Issuer::Empire(me), &mut c.clone(), &mut made);
            if c.forms_task_force() && seen.fleets.task_forces.len() == count {
                // It keeps its number all the same.
                seen.fleets.push_none(me);
            }
        }
        seen.by_hand = None;
        seen.reports.clone_from(&self.reports);
        seen
    }

    /// Whether the computer has the living empire `id`, so that a person can
    /// share a turn with it ([`Command::ShareTurn`]).
    fn shares_turn(&self, id: EmpireId) -> bool {
        self.empire(id)
            .is_some_and(|e| e.alive && e.controller == Controller::Ai)
    }

    /// Check and apply one command.
    pub(crate) fn apply(&mut self, issuer: Issuer, command: &Command) -> Result<(), Rejection> {
        match (issuer, command) {
            (Issuer::System, Command::SetController { empire, controller }) => {
                let e = self
                    .empire_mut(*empire)
                    .ok_or(Rejection::NoSuchEmpire(*empire))?;
                e.controller = *controller;
                e.auto_run = false;
                Ok(())
            }
            // [`Self::hand_over_empires`] does it as the turn ends.
            (Issuer::System, Command::HandOver { empire, .. }) => self
                .empire(*empire)
                .map(|_| ())
                .ok_or(Rejection::NoSuchEmpire(*empire)),
            // [`Self::apply_orders`] does it with the empire's orders.
            (Issuer::System, Command::ShareTurn { empire, .. }) => self
                .shares_turn(*empire)
                .then_some(())
                .ok_or(Rejection::NoSuchEmpire(*empire)),
            (
                Issuer::Empire(_),
                Command::SetController { .. }
                | Command::HandOver { .. }
                | Command::ShareTurn { .. },
            ) => Err(Rejection::NotAllowed),
            (Issuer::Empire(id), Command::SetName { name }) => {
                let name = name.trim();
                let chars = name.chars().count();
                if chars == 0 || chars > MAX_NAME_CHARS || name.chars().any(char::is_control) {
                    return Err(Rejection::Invalid(format!(
                        "empire names are 1 to {MAX_NAME_CHARS} printable characters"
                    )));
                }
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.name = name.to_owned();
                Ok(())
            }
            (Issuer::Empire(id), Command::Resign) => {
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.alive = false;
                Ok(())
            }
            (
                Issuer::System,
                Command::SetName { .. }
                | Command::Resign
                | Command::SetResearchFunding { .. }
                | Command::SetSchoolSlider { .. }
                | Command::SetSchoolLock { .. }
                | Command::SetFieldSlider { .. }
                | Command::SplitResearch { .. }
                | Command::SetResearchGoal { .. }
                | Command::BuildArea { .. }
                | Command::BuildBuilding { .. }
                | Command::SetSpendingShare { .. }
                | Command::PushSpendingShare { .. }
                | Command::TurnTimeUsed { .. },
            ) => Err(Rejection::NotAllowed),
            (
                Issuer::System,
                Command::AddWaypoint { .. }
                | Command::Colonize { .. }
                | Command::CallBackSettlers { .. }
                | Command::LandTroops { .. }
                | Command::LoadTroops { .. }
                | Command::GarrisonTroops { .. }
                | Command::RecruitTroops { .. }
                | Command::Bombard { .. }
                | Command::DestroyPlanet { .. }
                | Command::GroundPlan { .. }
                | Command::BattleOrder { .. }
                | Command::BattleMission { .. }
                | Command::BattleTarget { .. }
                | Command::TakePart { .. }
                | Command::OrbitalAttack { .. }
                | Command::GroundWeapons { .. }
                | Command::GroundIntensity { .. }
                | Command::SendMessage { .. }
                | Command::CallAlly { .. }
                | Command::ReplyMessage { .. }
                | Command::SenatePropose { .. }
                | Command::SenateSecond { .. }
                | Command::SenateVote { .. }
                | Command::SenateBallot { .. }
                | Command::IgnoreLaw { .. }
                | Command::IntelligenceBudget { .. }
                | Command::MaintenanceBudget { .. }
                | Command::TributeBudget { .. }
                | Command::RecruitSpy { .. }
                | Command::CancelRecruit { .. }
                | Command::InsertSpy { .. }
                | Command::ExtractSpy { .. }
                | Command::RetireSpy { .. }
                | Command::SpySpending { .. }
                | Command::SpyFocus { .. }
                | Command::SpyItem { .. }
                | Command::SpyOperations { .. }
                | Command::SpyRisk { .. }
                | Command::SetPressFreedom { .. }
                | Command::SetZoning { .. }
                | Command::SetForcedLabour { .. }
                | Command::SendExpedition { .. }
                | Command::BuildShips { .. }
                | Command::AddDesign { .. }
                | Command::DeleteDesign { .. }
                | Command::SetDesignObsolete { .. }
                | Command::FormTaskForce { .. }
                | Command::FormExpedition { .. }
                | Command::AddCasusBelli { .. }
                | Command::SetFightTarget { .. }
                | Command::SetAutoColonize { .. }
                | Command::SetMigrationTarget { .. }
                | Command::SetColonyTarget { .. }
                | Command::SetOutpostTarget { .. }
                | Command::RemoveBuild { .. }
                | Command::ScrapBuild { .. }
                | Command::MoveBuild { .. }
                | Command::SetZone { .. }
                | Command::SetGift { .. }
                | Command::SetViceroy { .. }
                | Command::SetPlanetTax { .. }
                | Command::SetRepeat { .. }
                | Command::MarkArea { .. }
                | Command::MarkBuilding { .. }
                | Command::ReplaceArea { .. }
                | Command::AskMoney { .. }
                | Command::MarkSmackdown { .. }
                | Command::PunishEmpire { .. }
                | Command::EndSmackdown { .. }
                | Command::AimSmackdown { .. }
                | Command::SetPlanetClass { .. }
                | Command::SetPlanetName { .. }
                | Command::SetStarName { .. }
                | Command::SetDevelopmentPlan { .. }
                | Command::SetBorderPolicy { .. }
                | Command::SetWarFooting { .. }
                | Command::SetGovernment { .. }
                | Command::SetOppression { .. }
                | Command::SetSlaveOppression { .. }
                | Command::SetEmpireTax { .. }
                | Command::SetSystemTax { .. }
                | Command::SetSpendingPolicy { .. }
                | Command::SetBudgetShare { .. }
                | Command::NoteStance { .. }
                | Command::SetDuty { .. }
                | Command::FormTaskForceFor { .. }
                | Command::FormTransport { .. }
                | Command::FormChosenTaskForce { .. }
                | Command::Redesign { .. }
                | Command::ForgetRefits
                | Command::DropOldBuilds
                | Command::ClearDesignBuilds { .. }
                | Command::KeepPosts { .. }
                | Command::BreakUpForce { .. }
                | Command::KeepForce { .. }
                | Command::DisbandTaskForce { .. }
                | Command::KeepTaskForce { .. }
                | Command::ClearDuty { .. }
                | Command::EndDuties
                | Command::ScrapTaskForce { .. }
                | Command::ScrapShips { .. }
                | Command::DismissLeader { .. }
                | Command::SettleInSystem { .. }
                | Command::SendOffer { .. }
                | Command::CounterMessage { .. }
                | Command::FormColonyTaskForce { .. },
            ) => Err(Rejection::NotAllowed),
            (
                Issuer::Empire(id),
                Command::SetDuty {
                    task_force,
                    kind,
                    target,
                    against,
                },
            ) => {
                if target.0 as usize >= self.galaxy.stars.len() {
                    return Err(Rejection::Invalid(format!("no star {}", target.0)));
                }
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|t| t.owner == id && t.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                // One that got away from a battle takes no order until
                // it has moved (`0x49bf50`).
                if tf.blocked {
                    return Ok(());
                }
                self.end_settling(task_force.0 as usize);
                let tf = &mut self.fleets.task_forces[task_force.0 as usize];
                tf.duty = Some(crate::fleet::Duty {
                    kind: *kind,
                    target: *target,
                    against: *against,
                });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::FormTaskForceFor {
                    star,
                    mission,
                    size,
                    kind,
                    target,
                    against,
                    route,
                },
            ) => {
                self.gathers(id, *star)?;
                let stars = self.galaxy.stars.len();
                if let Some(s) = std::iter::once(target)
                    .chain(route.iter())
                    .find(|s| s.0 as usize >= stars)
                {
                    return Err(Rejection::Invalid(format!("no star {}", s.0)));
                }
                let rules = self
                    .fleet_rules
                    .clone()
                    .ok_or_else(|| Rejection::Invalid("no fleet rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = empire.designs.clone();
                let new = crate::fleet::form_task_force(
                    &rules.task_forces,
                    self.past.ship_order(),
                    &mut self.fleets,
                    id,
                    &designs,
                    *star,
                    *mission,
                    *size,
                    0,
                    None,
                )
                .ok_or_else(|| {
                    Rejection::Invalid(format!(
                        "the ships at star {} cannot form that task force",
                        star.0
                    ))
                })?;
                let tf = &mut self.fleets.task_forces[new.0 as usize];
                tf.duty = Some(crate::fleet::Duty {
                    kind: *kind,
                    target: *target,
                    against: *against,
                });
                tf.route = route.clone();
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::FormTransport {
                    star,
                    units,
                    level,
                    kind,
                    target,
                    against,
                    route,
                    name,
                },
            ) => {
                self.gathers(id, *star)?;
                let stars = self.galaxy.stars.len();
                if let Some(s) = std::iter::once(target)
                    .chain(route.iter())
                    .find(|s| s.0 as usize >= stars)
                {
                    return Err(Rejection::Invalid(format!("no star {}", s.0)));
                }
                let rules = self
                    .fleet_rules
                    .clone()
                    .ok_or_else(|| Rejection::Invalid("no fleet rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = empire.designs.clone();
                // The units must all be there before any ship moves.
                crate::ground::take_from_pool(&mut empire.troop_pool.clone(), units)
                    .map_err(Rejection::Invalid)?;
                let new = crate::fleet::form_transport(
                    &rules.task_forces,
                    self.past.ship_order(),
                    &mut self.fleets,
                    id,
                    &designs,
                    *star,
                    units.len() as i64,
                )
                .ok_or_else(|| {
                    Rejection::Invalid(format!(
                        "the ships at star {} cannot carry {} units",
                        star.0,
                        units.len()
                    ))
                })?;
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                let units = crate::ground::take_from_pool(&mut empire.troop_pool, units)
                    .map_err(Rejection::Invalid)?;
                let tf = &mut self.fleets.task_forces[new.0 as usize];
                tf.troops.push(crate::ground::GroundForce {
                    empire: id,
                    units,
                    breaking: false,
                    kind: *level,
                    formed: None,
                    fought: false,
                    name: force_name(name),
                });
                tf.duty = Some(crate::fleet::Duty {
                    kind: *kind,
                    target: *target,
                    against: *against,
                });
                tf.route = route.clone();
                Ok(())
            }
            (
                Issuer::Empire(id),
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
                },
            ) => {
                if usize::from(*category) >= crate::spending::CATEGORIES || *share > 1000 {
                    return Err(Rejection::Invalid(format!(
                        "no share {share} of category {category}"
                    )));
                }
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                planet.budget.shares[usize::from(*category)] = *share;
                // One another slider pushed is not kept, and leaves an older
                // kept one be (the order's `+0x10` is 1, `0x61ce10`).
                let moved = matches!(command, Command::SetSpendingShare { .. });
                if moved && !self.governs(id) {
                    self.keep_order(
                        id,
                        (*star, *orbit),
                        Some(*category),
                        i64::from(*share),
                        crate::government::KEPT_SHARE_TURNS,
                    );
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SetGovernment { government }) => {
                if usize::from(*government) >= moo3_data::rules::government::GOVERNMENTS {
                    return Err(Rejection::Invalid(format!("no government {government}")));
                }
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                // `0x6853b0`: the same government changes nothing.
                if e.government != *government {
                    e.other_series = crate::government::series(*government)
                        != crate::government::series(e.government);
                    e.government = *government;
                    e.government_turns = 0;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SetOppression { level }) => {
                if *level > MAX_OPPRESSION {
                    return Err(Rejection::Invalid(format!("no oppression {level}")));
                }
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .oppression = i64::from(*level);
                Ok(())
            }
            (Issuer::Empire(id), Command::SetSlaveOppression { level }) => {
                if *level > MAX_OPPRESSION {
                    return Err(Rejection::Invalid(format!("no slave oppression {level}")));
                }
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .slave_oppression = i64::from(*level);
                Ok(())
            }
            (Issuer::Empire(id), Command::SetEmpireTax { rate }) => {
                let rate = tax_rate(*rate)?;
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .taxes
                    .empire = rate;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetSystemTax { rate }) => {
                let rate = tax_rate(*rate)?;
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .taxes
                    .system = rate;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetBudgetShare { item, share }) => {
                let item = usize::from(*item);
                if item >= crate::empire::BUDGET_ITEMS || *share > 1000 {
                    return Err(Rejection::Invalid(format!(
                        "budget item {item} cannot take {share} thousandths"
                    )));
                }
                let available = self.budget_available(id).ok_or(Rejection::NoSuchIssuer)?;
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.budget_shares[item] = *share;
                e.budget_items[item] = crate::empire::budget_amount(*share, available);
                Ok(())
            }
            (Issuer::Empire(id), Command::TurnTimeUsed { segment }) => {
                let interest = self.races.as_ref().map(|r| r.interest).unwrap_or_default();
                let moves = crate::spending::rate_adjustments(&interest, *segment)
                    .ok_or_else(|| Rejection::Invalid(format!("no turn segment {segment}")))?;
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .rate_adjust = moves;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetSpendingPolicy { policy }) => {
                if *policy > crate::empire::SAVINGS {
                    return Err(Rejection::Invalid(format!("no spending policy {policy}")));
                }
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .spending_policy = *policy;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetZoning { policy }) => {
                if *policy > crate::empire::ZONING_BALANCED {
                    return Err(Rejection::Invalid(format!("no zoning policy {policy}")));
                }
                self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?.zoning = *policy;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetForcedLabour { allowed }) => {
                // The labourers go once every order is in, for the last
                // one counts (the original's screen sends only that).
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .no_labourers = !allowed;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetPressFreedom { level }) => {
                // The original takes any number; the scandals' press table
                // has six rows.
                if *level > crate::empire::MAX_PRESS {
                    return Err(Rejection::Invalid(format!("no press freedom {level}")));
                }
                self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?.press = *level;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetWarFooting { level }) => {
                if *level > MAX_WAR_FOOTING {
                    return Err(Rejection::Invalid(format!("no war footing {level}")));
                }
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .war_footing = *level;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetBorderPolicy { empire, policy }) => {
                if *policy > crate::diplomacy::NO_POLICY {
                    return Err(Rejection::Invalid(format!("no border policy {policy}")));
                }
                let side = self
                    .diplomacy
                    .relation_mut(id, *empire)
                    .and_then(|r| r.side_mut(id))
                    .ok_or(Rejection::NoSuchEmpire(*empire))?;
                side.border_policy = *policy;
                Ok(())
            }
            (Issuer::Empire(id), Command::NoteStance { empire, stance }) => {
                if *stance > 3 {
                    return Err(Rejection::Invalid(format!("no stance {stance}")));
                }
                let side = self
                    .diplomacy
                    .relation_mut(id, *empire)
                    .and_then(|r| r.side_mut(id))
                    .ok_or(Rejection::NoSuchEmpire(*empire))?;
                side.seen_stance = *stance as i8;
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::SendMessage {
                    to,
                    kind,
                    emphasis,
                    justified,
                },
            ) => {
                let mut message =
                    crate::diplomacy::Message::new(*kind, id, *to, *emphasis, *justified);
                if let Some(terms) = self.trade_offer(*kind, id, *to) {
                    (message.size, message.value) = terms;
                }
                if !crate::diplomacy::can_send(*kind) {
                    return Err(Rejection::Invalid(format!(
                        "message kind {kind} cannot be sent yet"
                    )));
                }
                if *emphasis > 6 {
                    return Err(Rejection::Invalid(format!("no emphasis {emphasis}")));
                }
                self.empire(*to)
                    .filter(|e| e.alive)
                    .ok_or(Rejection::NoSuchEmpire(*to))?;
                self.send_message(message).map_err(Rejection::Invalid)
            }
            (
                Issuer::Empire(id),
                Command::CallAlly {
                    to,
                    against,
                    emphasis,
                },
            ) => {
                use crate::diplomacy::{Message, FULFILL_OBLIGATION};
                if *emphasis > 6 {
                    return Err(Rejection::Invalid(format!("no emphasis {emphasis}")));
                }
                for e in [to, against] {
                    self.empire(*e)
                        .filter(|e| e.alive)
                        .ok_or(Rejection::NoSuchEmpire(*e))?;
                }
                if !crate::foreign_ai::obligations(&self.diplomacy, id, *to).contains(against) {
                    return Err(Rejection::Invalid(
                        "no alliance covers that war".to_string(),
                    ));
                }
                let mut m = Message::new(FULFILL_OBLIGATION, id, *to, *emphasis, true);
                m.against = Some(*against);
                self.send_message(m).map_err(Rejection::Invalid)
            }
            (
                Issuer::Empire(id),
                Command::SendOffer {
                    to,
                    kind,
                    emphasis,
                    gives,
                    asks,
                },
            ) => {
                if *emphasis > 6 {
                    return Err(Rejection::Invalid(format!("no emphasis {emphasis}")));
                }
                self.empire(*to)
                    .filter(|e| e.alive)
                    .ok_or(Rejection::NoSuchEmpire(*to))?;
                let put = (*kind, *emphasis);
                crate::exchange::message(self, (id, *to), put, gives, asks)
                    .and_then(|m| self.send_message(m))
                    .map_err(Rejection::Invalid)
            }
            (
                Issuer::Empire(id),
                Command::ReplyMessage {
                    to,
                    index,
                    status,
                    emphasis,
                },
            ) => {
                use crate::diplomacy::status as st;
                if ![st::REFUSED, st::NO_ANSWER, st::STALL, st::ACCEPTED].contains(status) {
                    return Err(Rejection::Invalid(format!("no answer {status}")));
                }
                if *emphasis > 6 {
                    return Err(Rejection::Invalid(format!("no emphasis {emphasis}")));
                }
                self.diplomacy
                    .reply(id, *to, *index as usize, *status, *emphasis)
                    .map_err(Rejection::Invalid)
            }
            (
                Issuer::Empire(id),
                Command::CounterMessage {
                    to,
                    index,
                    emphasis,
                    asks,
                },
            ) => {
                if *emphasis > 6 {
                    return Err(Rejection::Invalid(format!("no emphasis {emphasis}")));
                }
                crate::exchange::counter_items(self, (*to, id), asks)
                    .and_then(|items| {
                        let index = *index as usize;
                        self.diplomacy.counter((id, *to), index, *emphasis, items)
                    })
                    .map_err(Rejection::Invalid)
            }
            (Issuer::Empire(id), Command::SenatePropose { kind, target }) => {
                self.empire(*target)
                    .filter(|e| e.alive)
                    .ok_or(Rejection::NoSuchEmpire(*target))?;
                self.senate
                    .propose(id, *kind, *target)
                    .map_err(Rejection::Invalid)
            }
            (
                Issuer::Empire(id),
                Command::SenateSecond {
                    law,
                    id: bill,
                    target,
                },
            ) => self
                .senate
                .second(id, senate_bill(*law, *bill)?, *target)
                .map_err(Rejection::Invalid),
            (
                Issuer::Empire(id),
                Command::SenateVote {
                    law,
                    id: bill,
                    target,
                    vote,
                },
            ) => self
                .senate
                .cast(id, senate_bill(*law, *bill)?, *target, *vote)
                .map_err(Rejection::Invalid),
            (Issuer::Empire(id), Command::SenateBallot { candidate }) => {
                self.empire(*candidate)
                    .filter(|e| e.alive)
                    .ok_or(Rejection::NoSuchEmpire(*candidate))?;
                self.senate
                    .ballot(id, *candidate)
                    .map_err(Rejection::Invalid)
            }
            (Issuer::Empire(id), Command::IgnoreLaw { law, on }) => {
                let rules = self.races.as_ref().ok_or(Rejection::NotAllowed)?;
                if usize::from(*law) >= rules.senate.laws.len() {
                    return Err(Rejection::Invalid(format!("no law {law}")));
                }
                self.senate.ignore(id, *law, *on);
                Ok(())
            }
            (Issuer::Empire(id), Command::IntelligenceBudget { amount }) => {
                self.spies.office_mut(id).budget = i64::from(*amount);
                Ok(())
            }
            (Issuer::Empire(id), Command::MaintenanceBudget { amount }) => {
                self.empire_mut(id)
                    .ok_or(Rejection::NoSuchIssuer)?
                    .maintenance = i64::from(*amount);
                Ok(())
            }
            (Issuer::Empire(id), Command::TributeBudget { amount }) => {
                // In 1.3 nobody sets what is paid.
                let adds_up = self.tribute_adds_up();
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                if adds_up {
                    e.tribute_item = i64::from(*amount);
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::RecruitSpy { circle }) => {
                let rules = self.races.clone().ok_or(Rejection::NotAllowed)?;
                let c = usize::from(*circle);
                if c >= moo3_data::rules::spies::CIRCLES {
                    return Err(Rejection::Invalid(format!("no circle {circle}")));
                }
                let mods = self.empire_mods(&rules, id);
                let cost = crate::spies::recruit_cost(&rules.spies, &mods, c);
                // Order 0x2a pays first; a full line keeps the money.
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.treasury -= cost;
                let paid = self.spies_count().then_some(cost);
                let office = self.spies.office_mut(id);
                crate::spies::enqueue(&rules.spies, &mods, office, *circle, paid);
                Ok(())
            }
            (Issuer::Empire(id), Command::CancelRecruit { index }) => {
                let refund = crate::spies::cancel(self.spies.office_mut(id), usize::from(*index))
                    .ok_or_else(|| Rejection::Invalid(format!("no recruit {index}")))?;
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.treasury += refund;
                Ok(())
            }
            (Issuer::Empire(id), Command::InsertSpy { spy, target }) => {
                if *target == id {
                    return Err(Rejection::Invalid("a spy works abroad".into()));
                }
                self.empire(*target)
                    .filter(|e| e.alive)
                    .ok_or(Rejection::NoSuchEmpire(*target))?;
                let s = self.spy_mut(id, *spy)?;
                s.order = crate::spies::order::INSERT;
                s.order_target = Some(*target);
                Ok(())
            }
            (Issuer::Empire(id), Command::ExtractSpy { spy }) => {
                let s = self.spy_mut(id, *spy)?;
                s.order = crate::spies::order::EXTRACT;
                s.order_target = None;
                Ok(())
            }
            (Issuer::Empire(id), Command::SendExpedition { task_force }) => {
                self.send_expedition(id, *task_force)
            }
            (
                Issuer::Empire(id),
                Command::FormExpedition {
                    star,
                    mission,
                    size,
                },
            ) => {
                let rules = self
                    .fleet_rules
                    .clone()
                    .ok_or_else(|| Rejection::Invalid("no fleet rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = empire.designs.clone();
                let new = crate::fleet::form_task_force(
                    &rules.task_forces,
                    self.past.ship_order(),
                    &mut self.fleets,
                    id,
                    &designs,
                    *star,
                    *mission,
                    *size,
                    0,
                    None,
                )
                .ok_or_else(|| {
                    Rejection::Invalid(format!(
                        "the ships at star {} cannot form that task force",
                        star.0
                    ))
                })?;
                self.send_expedition(id, new)
            }
            (Issuer::Empire(id), Command::AddCasusBelli { toward, value }) => {
                let me = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                // The issuer's `PositvCB` damps a gain; without race rules
                // it has no modifiers.
                let mods = match self.races.as_deref() {
                    Some(rules) => self.party(rules, me).mods,
                    None => Default::default(),
                };
                let r = self.diplomacy.relation_mut(id, *toward).ok_or_else(|| {
                    Rejection::Invalid(format!("no relation with empire {}", toward.0))
                })?;
                let side = r.side_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                crate::diplomacy::side_modifier(
                    side,
                    &mods,
                    &crate::diplomacy::Rolled {
                        tag: crate::modifiers::Tag::new("CasusBel"),
                        op: moo3_data::modifier::Op::Add,
                        value: Fixed::from_int(i64::from(*value)),
                    },
                );
                Ok(())
            }
            (Issuer::Empire(id), Command::SetFightTarget { empire }) => {
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.fight = *empire;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetAutoColonize { on }) => {
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.auto_colonize = *on;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetMigrationTarget { star, orbit, on }) => {
                // Order 36 (`tEmpire` slot 1, `0x674c30`): the empire's
                // bit on the planet, whoever owns it.
                if id.0 >= 32 {
                    return Err(Rejection::NoSuchIssuer);
                }
                let planet = self.planet_mut(*star, *orbit).ok_or_else(|| {
                    Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                })?;
                if *on {
                    planet.migration_targets |= 1 << id.0;
                } else {
                    planet.migration_targets &= !(1 << id.0);
                }
                // The original's fault: order 36 runs on into order 67
                // with 0 (`0x6752da`), so a colony target there wants
                // ships again (docs/original-bugs.md).
                if let Some(e) = self.empire_mut(id) {
                    let targets = e.colony_targets.iter_mut();
                    for t in targets.filter(|t| t.at() == (*star, *orbit)) {
                        t.sent = 0;
                    }
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::SetColonyTarget { star, orbit, on }
                | Command::SetOutpostTarget { star, orbit, on },
            ) => {
                if !crate::colonize::planet_exists(&self.galaxy.systems, *star, *orbit) {
                    return Err(Rejection::Invalid(format!(
                        "no planet at orbit {orbit} of star {}",
                        star.0
                    )));
                }
                let list = match command {
                    Command::SetColonyTarget { .. } => List::Colony,
                    _ => List::Outpost,
                };
                if *on {
                    self.add_target(id, list, (*star, *orbit));
                } else {
                    let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                    e.targets_mut(list).retain(|t| t.at() != (*star, *orbit));
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::SetPlanetClass {
                    star,
                    orbit,
                    which,
                    class,
                },
            ) => {
                // Orders 23 and 24 (`tPlanet` slot 1, `0x6a1af0`) write the
                // colony's class as sent; the port takes them for the
                // planet's owner and the classes there are.
                if *class > crate::classes::LAST_CLASS || *which > 1 {
                    return Err(Rejection::Invalid(format!("no class {class} ({which})")));
                }
                let planet = self.planet_mut(*star, *orbit).ok_or_else(|| {
                    Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                })?;
                if planet.owner != Some(id) {
                    return Err(Rejection::NotAllowed);
                }
                planet.standing.classes[usize::from(*which)] = *class;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetPlanetName { star, orbit, name }) => {
                // Order 99, sent by RENAME (`0x572600`); its box takes 20
                // letters and an empty name is refused.
                let name = name.trim();
                let chars = name.chars().count();
                if chars == 0
                    || chars > crate::system::MAX_PLANET_NAME
                    || name.chars().any(char::is_control)
                {
                    return Err(Rejection::Invalid(format!(
                        "planet names are 1 to {} printable characters",
                        crate::system::MAX_PLANET_NAME
                    )));
                }
                let planet = self.planet_mut(*star, *orbit).ok_or_else(|| {
                    Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                })?;
                if planet.owner != Some(id) {
                    return Err(Rejection::NotAllowed);
                }
                planet.name = name.to_owned();
                Ok(())
            }
            (Issuer::Empire(id), Command::SetStarName { star, name }) => {
                // Order 98, sent by the star system screen's RENAME
                // (`0x490660`): by an empire with a planet there, and no
                // two stars have the same name.
                let name = name.trim();
                let chars = name.chars().count();
                if chars == 0
                    || chars > crate::system::MAX_PLANET_NAME
                    || name.chars().any(char::is_control)
                    || self.galaxy.names.iter().any(|n| n == name)
                {
                    return Err(Rejection::Invalid(format!(
                        "star names are 1 to {} printable characters, each star's its own",
                        crate::system::MAX_PLANET_NAME
                    )));
                }
                let at = star.0 as usize;
                let system = self.galaxy.systems.get(at).and_then(Option::as_ref);
                if !system.is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(id))) {
                    return Err(Rejection::NotAllowed);
                }
                let slot = self.galaxy.names.get_mut(at);
                let slot = slot.ok_or_else(|| Rejection::Invalid(format!("no star {at}")))?;
                *slot = name.to_owned();
                Ok(())
            }
            (Issuer::Empire(id), Command::SetDevelopmentPlan { class, slot, plan }) => {
                // Order 45 (`tEmpire` slot 1, `0x674c30`).
                if *slot > 2 || *class > crate::classes::LAST_CLASS {
                    return Err(Rejection::Invalid(format!(
                        "no slot {slot} of class {class}"
                    )));
                }
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.plans.set(*class, usize::from(*slot), *plan);
                Ok(())
            }
            (Issuer::Empire(id), Command::MarkSmackdown { target }) => {
                if id != crate::empire::NEW_ORIONS {
                    return Err(Rejection::NotAllowed);
                }
                self.mark_for_smackdown(*target);
                Ok(())
            }
            (Issuer::Empire(id), Command::PunishEmpire { target }) => {
                if id != crate::empire::NEW_ORIONS {
                    return Err(Rejection::NotAllowed);
                }
                let t = self
                    .empire_mut(*target)
                    .ok_or(Rejection::NoSuchEmpire(*target))?;
                t.smackdowns = (t.smackdowns + 1).min(crate::empire::MAX_SMACKDOWNS);
                if let Some(o) = self.empire_mut(id) {
                    o.smackdown = None;
                    o.smackdowns = 0;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::EndSmackdown { target }) => {
                if id != crate::empire::NEW_ORIONS {
                    return Err(Rejection::NotAllowed);
                }
                let t = self
                    .empire_mut(*target)
                    .ok_or(Rejection::NoSuchEmpire(*target))?;
                t.smackdowns = 0;
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::AimSmackdown {
                    target,
                    orbit,
                    call_off,
                },
            ) => {
                if id != crate::empire::NEW_ORIONS {
                    return Err(Rejection::NotAllowed);
                }
                // Their task forces formed this turn to attack `target`.
                for tf in self.fleets.task_forces.iter_mut().filter(|tf| {
                    tf.owner == id
                        && tf.active()
                        && tf.fresh
                        && tf.duty.is_some_and(|d| {
                            d.kind == crate::fleet::duty::ATTACK && d.against == Some(*target)
                        })
                }) {
                    tf.strike_orbit = Some(*orbit);
                    tf.disbanding |= *call_off;
                }
                Ok(())
            }
            // Orders 9 to `0xd` (office slot 1, `0x689c40`). The original
            // checks no index; the port refuses one out of range.
            (Issuer::Empire(id), Command::SpySpending { row, low, high }) => {
                let o = self.spies.office_mut(id);
                let r = o
                    .rows
                    .get_mut(usize::from(*row))
                    .ok_or_else(|| Rejection::Invalid(format!("no spending row {row}")))?;
                *r = [i64::from(*low), i64::from(*high)];
                Ok(())
            }
            (Issuer::Empire(id), Command::SpyFocus { focus }) => {
                self.spies.office_mut(id).focus = i64::from(*focus);
                Ok(())
            }
            (Issuer::Empire(id), Command::SpyItem { item }) => {
                // The item's 16 bytes are cleared and its price paid; what
                // an item does is never read (office slots 23 and 67 have
                // no caller).
                let ships: Vec<usize> = self
                    .fleets
                    .task_forces
                    .iter()
                    .filter(|t| t.owner == id && !t.disbanded)
                    .map(|t| t.rings.len())
                    .collect();
                let foot = self.empire(id).map_or(Fixed::ONE, |e| e.heavy_foot);
                let cost = self
                    .spies
                    .office_mut(id)
                    .item_cost(*item, &ships, foot)
                    .ok_or_else(|| Rejection::Invalid(format!("no office item {item}")))?;
                self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?.treasury -= cost;
                Ok(())
            }
            (Issuer::Empire(id), Command::SpyOperations { points }) => {
                self.spies.office_mut(id).operations = i64::from(*points);
                Ok(())
            }
            (Issuer::Empire(id), Command::SpyRisk { target, risk }) => {
                let r = self
                    .spies
                    .office_mut(id)
                    .risk
                    .get_mut(target.0 as usize)
                    .ok_or(Rejection::NoSuchEmpire(*target))?;
                *r = i64::from(*risk);
                Ok(())
            }
            (Issuer::Empire(id), Command::RetireSpy { spy }) => {
                let s = self.spy_mut(id, *spy)?;
                s.order = crate::spies::order::RETIRE;
                s.order_target = None;
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::BattleOrder {
                    star,
                    at,
                    who,
                    order,
                },
            ) => {
                // Whether there is such a battle, and such a task force
                // in it, is only known in the battle.
                if let Order::Move(to) | Order::Patrol(to) = order {
                    let edge = -crate::battle_map::EDGE..=crate::battle_map::EDGE;
                    if !to.iter().all(|v| edge.contains(v)) {
                        return Err(Rejection::Invalid(format!("{to:?} is off the map")));
                    }
                }
                // The battle they last took part in there: one is over before
                // the next opens. None in games saved before people said so.
                let orders = &mut self.fleets.battle_orders;
                let mut parts = orders.parts.iter().rev();
                let part = parts.find(|p| p.by == id && p.star == *star);
                let against = part.map(|p| p.against);
                orders.given.push(Given {
                    by: id,
                    star: *star,
                    against,
                    at: i64::from(*at),
                    who: *who,
                    order: *order,
                });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::BattleMission {
                    star,
                    against,
                    mission,
                },
            ) => {
                if *mission >= crate::battle_missions::NONE {
                    return Err(Rejection::Invalid(format!("no battle mission {mission}")));
                }
                // Whether the battle is there, and the mission open, is
                // only known when the battles are found. The last word
                // counts.
                let orders = &mut self.fleets.battle_orders.missions;
                orders.retain(|m| !(m.by == id && m.star == *star && m.against == *against));
                orders.push(crate::battle_orders::Chosen {
                    by: id,
                    star: *star,
                    against: *against,
                    mission: *mission,
                });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::BattleTarget {
                    star,
                    against,
                    orbit,
                },
            ) => {
                // As a mission: the last word counts, for a planet of the
                // other side's.
                let aims = &mut self.fleets.battle_orders.aims;
                aims.retain(|m| !(m.by == id && m.star == *star && m.against == *against));
                aims.push(crate::battle_orders::Aim {
                    by: id,
                    star: *star,
                    against: *against,
                    orbit: *orbit,
                });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::TakePart {
                    star,
                    against,
                    control,
                    at,
                },
            ) => {
                // As a mission: the last word counts, in a battle that is
                // there.
                let parts = &mut self.fleets.battle_orders.parts;
                parts.retain(|p| !(p.by == id && p.star == *star && p.against == *against));
                parts.push(crate::battle_orders::Part {
                    by: id,
                    star: *star,
                    against: *against,
                    control: *control,
                    at: i64::from(*at),
                });
                Ok(())
            }
            (Issuer::Empire(id), Command::OrbitalAttack { star, orbit, act }) => {
                // Whether the planet is won is only known after the space
                // battles.
                self.ground.attacks.push(crate::bombardment::Ordered {
                    by: id,
                    star: *star,
                    orbit: *orbit,
                    act: *act,
                });
                Ok(())
            }
            (Issuer::Empire(id), Command::GroundPlan { star, orbit, plan }) => {
                let p = usize::from(*plan);
                if !crate::ground::plan_allowed(p, true) && !crate::ground::plan_allowed(p, false) {
                    return Err(Rejection::Invalid(format!("no battle plan {plan}")));
                }
                self.galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == *orbit))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                    })?;
                self.ground.plans.push((id, *star, *orbit, *plan));
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::GroundWeapons {
                    star,
                    orbit,
                    special,
                    collateral,
                },
            ) => {
                if *collateral > crate::ground::HIGH_COLLATERAL {
                    return Err(Rejection::Invalid(format!(
                        "no collateral damage setting {collateral}"
                    )));
                }
                self.galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == *orbit))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                    })?;
                self.ground.weapons.push(crate::ground::WeaponsOrder {
                    empire: id,
                    star: *star,
                    orbit: *orbit,
                    special: *special,
                    collateral: *collateral,
                });
                Ok(())
            }
            (Issuer::Empire(id), Command::GroundIntensity { star, orbit, high }) => {
                // The original's order has no such choice (original bug 67).
                if self.edition.is_original() {
                    return Err(Rejection::Invalid(
                        "the original's ground battles take no intensity".into(),
                    ));
                }
                self.galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == *orbit))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                    })?;
                self.ground.intensities.push((id, *star, *orbit, *high));
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::Bombard {
                    task_force,
                    star,
                    orbit,
                    level,
                },
            ) => {
                if *level == 0 || *level > crate::ground::FULL_BOMBARDMENT {
                    return Err(Rejection::Invalid(format!("no bombardment level {level}")));
                }
                self.fleets
                    .task_forces
                    .get(task_force.0 as usize)
                    .filter(|t| t.owner == id && t.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                let planet = self
                    .galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == *orbit))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                    })?;
                if planet.owner == Some(id) {
                    return Err(Rejection::Invalid("cannot bombard your own planet".into()));
                }
                self.ground.bombardments.push(crate::ground::Bombardment {
                    empire: id,
                    task_force: *task_force,
                    star: *star,
                    orbit: *orbit,
                    level: *level,
                });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::DestroyPlanet {
                    task_force,
                    star,
                    orbit,
                },
            ) => {
                let able = self
                    .fleets
                    .task_forces
                    .get(task_force.0 as usize)
                    .filter(|t| t.owner == id && t.active())
                    .is_some_and(|t| crate::destroy::carries_destroyer(self, t));
                if !able {
                    return Err(Rejection::Invalid(format!(
                        "no task force {} of yours with a planet destroyer",
                        task_force.0
                    )));
                }
                let there = self
                    .galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner != Some(id) && !p.body.destroyed);
                if there.is_none() {
                    return Err(Rejection::Invalid(format!(
                        "no planet to destroy at orbit {orbit} of star {}",
                        star.0
                    )));
                }
                self.ground.bombardments.push(crate::ground::Bombardment {
                    empire: id,
                    task_force: *task_force,
                    star: *star,
                    orbit: *orbit,
                    level: crate::ground::DESTROY,
                });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::BuildArea {
                    star,
                    orbit,
                    kind,
                    at,
                },
            ) => {
                let area = crate::economy::AreaKind::from_code(i64::from(*kind))
                    .ok_or_else(|| Rejection::Invalid(format!("no area kind {kind}")))?;
                let races = self.races.clone();
                let rules = races
                    .as_deref()
                    .ok_or_else(|| Rejection::Invalid("no rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let mods = rules
                    .race_for(empire.id, empire.race)
                    .map(|i| i.modifiers(&empire.effects()))
                    .unwrap_or_default();
                let tag = crate::modifiers::Tag::new("mBuildAU");
                let mut item = crate::improvements::area_order(
                    &rules.dea.base_cost,
                    area,
                    mods.add(tag),
                    mods.mul(tag),
                );
                item.governor = self.governs(id);
                let info = rules
                    .race_for(empire.id, empire.race)
                    .ok_or_else(|| Rejection::Invalid("no race".into()))?;
                let effects = empire.effects();
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                // Its region is chosen now, and a place planned for it
                // (`0x64b5e0`).
                let mut mods = info.modifiers(&effects);
                mods.0.extend_from_slice(&planet.event_effects);
                mods.0.extend(crate::specials::planet_effects(planet));
                for &b in &planet.buildings {
                    mods.0
                        .extend_from_slice(crate::planet_buildings::values(&rules.research, b));
                }
                let sites = crate::homeworld::area_sites(
                    rules,
                    &info,
                    &mods,
                    &crate::planet_buildings::with_ruins(planet),
                    crate::homeworld::SiteRules::of(&self.past),
                );
                let (region, asked) =
                    crate::zoning::queue_area(planet, area, &sites, &rules.placement).ok_or_else(
                        || Rejection::Invalid(format!("no place for area {kind} on that planet")),
                    )?;
                item.region = Some(region);
                if asked {
                    item.governor = false;
                }
                let at = usize::from(*at).min(planet.improvement_queue.len());
                planet.improvement_queue.insert(at, item);
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::BuildBuilding {
                    star,
                    orbit,
                    tech,
                    at,
                },
            ) => {
                let (mut item, queue) = self.building_item(id, *star, *orbit, *tech)?;
                item.governor = self.governs(id);
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .ok_or_else(|| Rejection::Invalid("no such planet".into()))?;
                let queue = match queue {
                    crate::planet_buildings::Queue::Military => &mut planet.ship_queue,
                    crate::planet_buildings::Queue::Planetary => &mut planet.planet_queue,
                    crate::planet_buildings::Queue::Improvements => &mut planet.improvement_queue,
                };
                let at = usize::from(*at).min(queue.len());
                queue.insert(at, item);
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::AskMoney {
                    star,
                    orbit,
                    amount,
                },
            ) => {
                let owned = self
                    .galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .is_some_and(|s| {
                        s.planets
                            .iter()
                            .any(|p| p.orbit == *orbit && p.owner == Some(id))
                    });
                if !owned {
                    return Err(Rejection::Invalid(format!(
                        "no planet of yours at orbit {orbit} of star {}",
                        star.0
                    )));
                }
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                empire.asks.push((*star, *orbit, i64::from(*amount)));
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::ScrapBuild {
                    star,
                    orbit,
                    queue,
                    at,
                    on,
                },
            ) => {
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                let items = match queue {
                    0 => &mut planet.ship_queue,
                    1 => &mut planet.planet_queue,
                    2 => &mut planet.improvement_queue,
                    _ => return Err(Rejection::Invalid(format!("no build queue {queue}"))),
                };
                let item = items
                    .get_mut(usize::from(*at))
                    .ok_or_else(|| Rejection::Invalid(format!("no item {at} in that queue")))?;
                item.scrap = *on;
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::RemoveBuild {
                    star,
                    orbit,
                    queue,
                    at,
                },
            ) => {
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                let items = match queue {
                    0 => &mut planet.ship_queue,
                    1 => &mut planet.planet_queue,
                    2 => &mut planet.improvement_queue,
                    _ => return Err(Rejection::Invalid(format!("no build queue {queue}"))),
                };
                let at = usize::from(*at);
                if at >= items.len() {
                    return Err(Rejection::Invalid(format!("no item {at} in that queue")));
                }
                let item = items.remove(at);
                // An area's place goes back to open (`0x6675a0` with 2).
                if *queue == 2 {
                    crate::zoning::unqueue(planet, &item);
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::SetZone {
                    star,
                    orbit,
                    place,
                    action,
                    value,
                    region,
                },
            ) => {
                let asked = !self.governs(id);
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                let done = match action {
                    0 => crate::zoning::plan(planet, *place, *value, *region, asked),
                    1 => crate::zoning::set_kind(planet, *place, *value, asked),
                    2 => crate::zoning::set_region(planet, *place, *region, asked),
                    3 => crate::zoning::set_state(planet, *place, *value),
                    _ => false,
                };
                if !done {
                    return Err(Rejection::Invalid(format!(
                        "cannot zone place {place} that way ({action})"
                    )));
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SetGift { star, orbit, on }) => {
                let planet = self.own_planet_mut(id, *star, *orbit)?;
                // A change moves the gift in or out of the ledger's gifts
                // from planets (empire slot 295, `0x67ddf0`).
                let b = &mut planet.budget;
                if b.gift_on == *on {
                    return Ok(());
                }
                let change = if *on { b.gift } else { -b.gift };
                b.gift_on = *on;
                if let Some(e) = self.empire_mut(id) {
                    e.ledger.planet_gifts += change;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SetViceroy { star, orbit, on }) => {
                self.own_planet_mut(id, *star, *orbit)?.viceroy_off = !*on;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetRepeat { star, orbit, on }) => {
                self.own_planet_mut(id, *star, *orbit)?.repeat = *on;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetPlanetTax { star, orbit, rate }) => {
                // No bounds: the order takes any rate (`fx_div_int` by
                // 1000).
                self.own_planet_mut(id, *star, *orbit)?.tax_rate =
                    Fixed::from_int(i64::from(*rate)).div_int(1000);
                // The viceroy's own changes are not orders here, so every
                // order 4 is a person's.
                self.keep_order(
                    id,
                    (*star, *orbit),
                    None,
                    i64::from(*rate),
                    crate::government::KEPT_TAX_TURNS,
                );
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::MarkArea {
                    star,
                    orbit,
                    region,
                    slot,
                    on,
                },
            ) => {
                let planet = self.own_planet_mut(id, *star, *orbit)?;
                if !crate::demolition::mark(planet, *region, *slot, *on) {
                    return Err(Rejection::Invalid(format!(
                        "no area in slot {slot} of region {region}"
                    )));
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::MarkBuilding {
                    star,
                    orbit,
                    region,
                    slot,
                    id: building,
                    on,
                },
            ) => {
                let planet = self.own_planet_mut(id, *star, *orbit)?;
                let at = crate::demolition::Condemned {
                    region: *region,
                    slot: *slot,
                    id: *building,
                };
                if !crate::demolition::mark_building(planet, at, *on) {
                    return Err(Rejection::Invalid(format!(
                        "no building {building} there to mark or let stand"
                    )));
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::ReplaceArea {
                    star,
                    orbit,
                    region,
                    slot,
                    kind,
                },
            ) => {
                let planet = self.own_planet_mut(id, *star, *orbit)?;
                if !crate::demolition::replace(planet, *region, *slot, *kind) {
                    return Err(Rejection::Invalid(format!(
                        "no area in slot {slot} of region {region}"
                    )));
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::MoveBuild {
                    star,
                    orbit,
                    queue,
                    from,
                    to,
                },
            ) => {
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                let items = match queue {
                    0 => &mut planet.ship_queue,
                    1 => &mut planet.planet_queue,
                    2 => &mut planet.improvement_queue,
                    _ => return Err(Rejection::Invalid(format!("no build queue {queue}"))),
                };
                if usize::from(*from) >= items.len() || *to > 2 {
                    return Err(Rejection::Invalid(format!(
                        "cannot move item {from} to {to} in that queue"
                    )));
                }
                crate::shipyard::move_item(items, usize::from(*from), usize::from(*to));
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::RecruitTroops {
                    star,
                    orbit,
                    kind,
                    count,
                },
            ) => {
                if *count == 0 || *count > crate::shipyard::MAX_BATCH {
                    return Err(Rejection::Invalid(format!(
                        "cannot recruit {count} units at once"
                    )));
                }
                let races = self.races.clone();
                let rules = races
                    .as_deref()
                    .ok_or_else(|| Rejection::Invalid("no rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let kind = usize::from(*kind);
                if !crate::ground::knows_unit(&rules.research, &empire.tech, kind) {
                    return Err(Rejection::Invalid(format!("unit type {kind} is not known")));
                }
                let mods = rules
                    .race_for(empire.id, empire.race)
                    .map(|i| i.modifiers(&empire.effects()))
                    .unwrap_or_default();
                let tag = crate::modifiers::Tag::new("mBuildAU");
                let item = crate::ground::recruit_order(
                    &rules.research,
                    kind,
                    *count,
                    mods.add(tag),
                    mods.mul(tag),
                )
                .ok_or_else(|| Rejection::Invalid(format!("unit type {kind} has no cost")))?;
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                planet.ship_queue.push(item);
                Ok(())
            }
            (Issuer::Empire(id), Command::AddDesign { data }) => {
                let d = moo3_data::ShipDesign::parse("design order", data)
                    .map_err(|e| Rejection::Invalid(format!("bad design: {e}")))?;
                let rules = self.fleet_rules.clone();
                let weapons = rules.as_deref().map_or(&[][..], |r| &r.weapons[..]);
                let design = crate::fleet::Design::from_data(&d, weapons);
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                if empire.designs.len() >= usize::from(u16::MAX) {
                    return Err(Rejection::Invalid("too many designs".into()));
                }
                empire.designs.push(design);
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::FormTaskForce {
                    star,
                    mission,
                    size,
                },
            ) => {
                self.gathers(id, *star)?;
                let rules = self
                    .fleet_rules
                    .clone()
                    .ok_or_else(|| Rejection::Invalid("no fleet rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = empire.designs.clone();
                crate::fleet::form_task_force(
                    &rules.task_forces,
                    self.past.ship_order(),
                    &mut self.fleets,
                    id,
                    &designs,
                    *star,
                    *mission,
                    *size,
                    0,
                    None,
                )
                .map(|_| ())
                .ok_or_else(|| {
                    Rejection::Invalid(format!(
                        "the ships at star {} cannot form that task force",
                        star.0
                    ))
                })
            }
            (
                Issuer::Empire(id),
                Command::FormChosenTaskForce {
                    star,
                    mission,
                    size,
                    name,
                    rings,
                    army,
                },
            ) => {
                self.gathers(id, *star)?;
                let rules = self
                    .fleet_rules
                    .clone()
                    .ok_or_else(|| Rejection::Invalid("no fleet rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = empire.designs.clone();
                // The units must all be there before any ship moves.
                if let Some(army) = army {
                    if army.units.is_empty() {
                        return Err(Rejection::Invalid("an army with no units".into()));
                    }
                    crate::ground::take_from_pool(&mut empire.troop_pool.clone(), &army.units)
                        .map_err(Rejection::Invalid)?;
                }
                let new = crate::fleet::form_chosen(
                    &rules.task_forces,
                    &mut self.fleets,
                    id,
                    &designs,
                    *star,
                    *mission,
                    *size,
                    force_name(name),
                    rings,
                    army.as_ref().map(|a| a.units.len() as i64),
                )
                .map_err(Rejection::Invalid)?;
                if let Some(army) = army {
                    let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                    let units = crate::ground::take_from_pool(&mut empire.troop_pool, &army.units)
                        .map_err(Rejection::Invalid)?;
                    let tf = &mut self.fleets.task_forces[new.0 as usize];
                    tf.troops.push(crate::ground::GroundForce {
                        empire: id,
                        units,
                        breaking: false,
                        kind: army.level,
                        formed: None,
                        fought: false,
                        name: force_name(&army.name),
                    });
                }
                use crate::reports::{kind, Report, Value};
                let told = Report::new(id, kind::TASK_FORCE_FORMED).value1(Value::Star(*star));
                self.reports.push(told);
                Ok(())
            }
            (Issuer::Empire(id), Command::Redesign { mission }) => {
                let (Some(fleet), Some(races)) = (self.fleet_rules.clone(), self.races.clone())
                else {
                    return Err(Rejection::Invalid("no ship rules loaded".into()));
                };
                let Some(design) = fleet.design.as_deref() else {
                    return Err(Rejection::Invalid("no ship designer rules loaded".into()));
                };
                let rows = &fleet.task_forces.ships;
                if usize::from(*mission) >= rows.len() {
                    return Err(Rejection::Invalid(format!("no mission {mission}")));
                }
                let in_use = self.designs_in_use(id);
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                crate::designer::redesign(
                    design,
                    rows,
                    &races.research,
                    &fleet.weapons,
                    empire,
                    *mission,
                    &in_use,
                );
                Ok(())
            }
            (Issuer::Empire(id), Command::KeepPosts { new, sent }) => {
                let bad = || Rejection::Invalid("no such garrison list entry".into());
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                let mut lists = empire.posts.clone();
                for (list, post) in new {
                    let list = lists.get_mut(usize::from(*list)).ok_or_else(bad)?;
                    list.push(post.clone());
                }
                for (list, at, more) in sent {
                    let list = lists.get_mut(usize::from(*list));
                    let post = list.and_then(|l| l.get_mut(*at as usize));
                    let post = post.ok_or_else(bad)?;
                    post.troops = post.troops.saturating_add(i64::from(*more));
                }
                empire.posts = lists;
                Ok(())
            }
            (Issuer::Empire(id), Command::ForgetRefits) => {
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                empire.tech.refits.clear();
                Ok(())
            }
            (Issuer::Empire(id), Command::DropOldBuilds) => {
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let old: Vec<bool> = empire.designs.iter().map(|d| d.obsolete).collect();
                self.drop_builds(id, |d| old.get(usize::from(d)) == Some(&true), false);
                Ok(())
            }
            (Issuer::Empire(id), Command::ClearDesignBuilds { design, started }) => {
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                if usize::from(*design) >= empire.designs.len() {
                    return Err(Rejection::Invalid(format!("no design {design}")));
                }
                self.drop_builds(id, |d| d == *design, *started);
                Ok(())
            }
            (Issuer::Empire(id), Command::DeleteDesign { design }) => {
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                let d = empire
                    .designs
                    .get_mut(usize::from(*design))
                    .filter(|d| !d.deleted)
                    .ok_or_else(|| Rejection::Invalid(format!("no design {design}")))?;
                d.deleted = true;
                Ok(())
            }
            (Issuer::Empire(id), Command::SetDesignObsolete { design, obsolete }) => {
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                let d = empire
                    .designs
                    .get_mut(usize::from(*design))
                    .filter(|d| !d.deleted)
                    .ok_or_else(|| Rejection::Invalid(format!("no design {design}")))?;
                d.obsolete = *obsolete;
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::BuildShips {
                    star,
                    orbit,
                    design,
                    count,
                },
            ) => {
                if *count == 0 || *count > crate::shipyard::MAX_BATCH {
                    return Err(Rejection::Invalid(format!(
                        "cannot build {count} ships at once"
                    )));
                }
                let item = self.ship_item(id, *design, *count)?;
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .filter(|p| p.owner == Some(id))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no planet of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                planet.ship_queue.push(item);
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::Colonize {
                    task_force,
                    star,
                    orbit,
                },
            ) => {
                if !crate::colonize::planet_exists(&self.galaxy.systems, *star, *orbit) {
                    return Err(Rejection::Invalid(format!(
                        "no planet at orbit {orbit} of star {}",
                        star.0
                    )));
                }
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|t| t.owner == id && t.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                // The military notes the ships as sent whether or not the
                // task force can take the order (`0x626ad0`).
                let blocked = tf.blocked;
                let index = task_force.0 as usize;
                if !blocked {
                    self.end_settling(index);
                    self.fleets.task_forces[index].colonize = Some((*star, *orbit));
                }
                if self.governs(id) {
                    let pods = self.pods_aboard(&self.fleets.task_forces[index]);
                    self.cover_target(id, (*star, *orbit), pods);
                }
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::LandTroops {
                    task_force,
                    star,
                    orbit,
                },
            ) => {
                // `tLandGroundForceEvent` (`0x59f920`): every force aboard
                // goes to the planet, and the task force disbands.
                let index = task_force.0 as usize;
                let tf = self
                    .fleets
                    .task_forces
                    .get(index)
                    .filter(|t| t.owner == id && t.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                if tf.travel.is_some() || tf.star != *star {
                    return Err(Rejection::Invalid(format!(
                        "task force {} is not at star {}",
                        task_force.0, star.0
                    )));
                }
                if tf.troops.is_empty() {
                    return Err(Rejection::Invalid(format!(
                        "task force {} carries no troops",
                        task_force.0
                    )));
                }
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no planet at orbit {orbit} of star {}", star.0))
                    })?;
                if planet.owner.is_none() {
                    return Err(Rejection::Invalid("troops land only on a colony".into()));
                }
                let forces = std::mem::take(&mut self.fleets.task_forces[index].troops);
                for force in forces {
                    crate::ground::place_force(planet, *star, force, &mut self.ground);
                }
                let regroup = self.regroup_table();
                self.disband_told(index, &regroup);
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::LoadTroops {
                    task_force,
                    units,
                    level,
                },
            ) => {
                // Order 49 for a force aboard the task force, then order
                // 50 for each unit.
                let index = task_force.0 as usize;
                self.fleets
                    .task_forces
                    .get(index)
                    .filter(|t| t.owner == id && t.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let room = self.fleets.troop_capacity(index, &empire.designs);
                let carried: i64 = self.fleets.task_forces[index]
                    .troops
                    .iter()
                    .map(|f| f.units.len() as i64)
                    .sum();
                if carried + units.len() as i64 > room {
                    return Err(Rejection::Invalid(format!(
                        "task force {} has room for {} more units",
                        task_force.0,
                        (room - carried).max(0)
                    )));
                }
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                let units = crate::ground::take_from_pool(&mut empire.troop_pool, units)
                    .map_err(Rejection::Invalid)?;
                self.fleets.task_forces[index]
                    .troops
                    .push(crate::ground::GroundForce {
                        empire: id,
                        units,
                        breaking: false,
                        kind: *level,
                        formed: None,
                        fought: false,
                        name: String::new(),
                    });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::FormColonyTaskForce {
                    ship,
                    star,
                    target,
                    route,
                },
            ) => {
                if let Some(star) = star {
                    self.gathers(id, *star)?;
                }
                let stars = self.galaxy.stars.len();
                if let Some(s) = target
                    .iter()
                    .map(|t| &t.0)
                    .chain(route.iter())
                    .find(|s| s.0 as usize >= stars)
                {
                    return Err(Rejection::Invalid(format!("no star {}", s.0)));
                }
                if let Some((star, orbit)) = target {
                    if !crate::colonize::planet_exists(&self.galaxy.systems, *star, *orbit) {
                        return Err(Rejection::Invalid(format!(
                            "no planet at orbit {orbit} of star {}",
                            star.0
                        )));
                    }
                }
                let rules = self
                    .fleet_rules
                    .clone()
                    .ok_or_else(|| Rejection::Invalid("no fleet rules loaded".into()))?;
                let empire = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = empire.designs.clone();
                let star = star
                    .or(empire.home)
                    .ok_or_else(|| Rejection::Invalid("nowhere to form it".into()))?;
                let new = crate::fleet::form_colony_task_force(
                    &rules.task_forces,
                    &mut self.fleets,
                    id,
                    &designs,
                    *ship,
                    star,
                )
                .ok_or_else(|| {
                    Rejection::Invalid(format!("ship {} cannot form a colony task force", ship.0))
                })?;
                let tf = &mut self.fleets.task_forces[new.0 as usize];
                tf.colonize = *target;
                tf.route = route.clone();
                if let (true, Some(at)) = (self.governs(id), *target) {
                    let pods = self.pods_aboard(&self.fleets.task_forces[new.0 as usize]);
                    self.cover_target(id, at, pods);
                }
                // Sent by the person's ministry, not by the person.
                if let (true, Some((star, orbit))) = (self.advising, *target) {
                    use crate::reports::{kind, Report, Value};
                    let outpost = self.fleets.ships.get(ship.0 as usize).is_some_and(|s| {
                        let design = designs.get(usize::from(s.design));
                        design.is_some_and(|d| d.colony_pods == 0)
                    });
                    let kind = if outpost {
                        kind::OUTPOST_TF_CHRISTENED
                    } else {
                        kind::COLONY_TF_CHRISTENED
                    };
                    let at = Value::Planet { star, orbit };
                    self.reports.push(Report::new(id, kind).value1(at));
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SettleInSystem { ship, orbit }) => {
                let designs = self.empire(id).ok_or(Rejection::NoSuchIssuer)?;
                let designs = designs.designs.clone();
                let ships = &mut self.fleets.ships;
                let s = ships
                    .get_mut(ship.0 as usize)
                    .filter(|s| s.owner == id && !s.gone)
                    .filter(|s| {
                        designs.get(usize::from(s.design)).is_some_and(|d| {
                            d.kind == crate::fleet::HullKind::System
                                && (d.colony_pods > 0 || d.outpost_pods > 0)
                        })
                    })
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("ship {} cannot settle its system", ship.0))
                    })?;
                let system = self.galaxy.systems.get(s.star.0 as usize);
                let there = |o: &u8| {
                    let planets = system.iter().copied().flatten().flat_map(|s| &s.planets);
                    planets.into_iter().any(|p| p.orbit == *o)
                };
                if orbit.as_ref().is_some_and(|o| !there(o)) {
                    return Err(Rejection::Invalid("no such planet in its system".into()));
                }
                s.settle = *orbit;
                let (star, design) = (s.star, usize::from(s.design));
                if let Some(orbit) = orbit {
                    let pods = designs.get(design);
                    let pods = pods.map_or((0, 0), |d| (d.colony_pods, d.outpost_pods));
                    let at = (star, *orbit);
                    if !(self.governs(id) && self.cover_target(id, at, pods)) {
                        self.ask_settling(id, star, *orbit);
                    }
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::DisbandTaskForce { task_force }) => {
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|tf| tf.owner == id && tf.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                tf.disbanding = true;
                // By the person's ministry, once it has failed twice.
                if self.advising && tf.colonize.is_some() && tf.landings >= 2 {
                    use crate::reports::{kind, Report, Value};
                    let at = Value::Star(tf.star);
                    let told = Report::new(id, kind::COLONY_TF_DISBANDED).value1(at);
                    self.reports.push(told);
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::KeepTaskForce { task_force }) => {
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|tf| tf.owner == id && tf.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                tf.disbanding = false;
                Ok(())
            }
            (Issuer::Empire(id), Command::CallBackSettlers { task_force }) => {
                let index = task_force.0 as usize;
                let tf = self.fleets.task_forces.get(index);
                let tf = tf.filter(|tf| tf.owner == id && tf.active());
                let blocked = tf.map(|tf| tf.blocked).ok_or_else(|| {
                    Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                })?;
                // One in retreat takes no order (`+0x2c`).
                if !blocked {
                    self.end_settling(index);
                    self.fleets.task_forces[index].colonize = None;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::EndDuties) => {
                self.end_duties(id);
                Ok(())
            }
            (Issuer::Empire(id), Command::ClearDuty { task_force }) => {
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|tf| tf.owner == id && tf.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                tf.duty = None;
                tf.route.clear();
                // Settling a planet is such an order too (kind 1).
                if !self.past.before_old_claims {
                    self.end_settling(task_force.0 as usize);
                    self.fleets.task_forces[task_force.0 as usize].colonize = None;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::ScrapTaskForce { task_force, on }) => {
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|tf| tf.owner == id && tf.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                tf.scrapping = *on;
                // The FLEETS tab takes order 79's mark off with it
                // (`0x5133b0`, `0x513650`).
                if *on {
                    tf.disbanding = false;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::ScrapShips { ships, on }) => {
                for ship in ships {
                    let known = self.fleets.ships.get(ship.0 as usize);
                    if !known.is_some_and(|s| s.owner == id) {
                        return Err(Rejection::Invalid(format!("no ship {} of yours", ship.0)));
                    }
                }
                // One that is in a task force by the time the turn scraps
                // them stays ([`crate::force_cuts::scrap_ship`]).
                for ship in ships {
                    if *on {
                        self.scrap_marks.insert(*ship);
                    } else {
                        self.scrap_marks.remove(ship);
                    }
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::DismissLeader { place }) => {
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                // What it did ends with the next look at the entourage, as
                // the turn starts. It is not hired again.
                let at = e.entourage.get_mut(usize::from(*place));
                at.and_then(Option::take)
                    .ok_or_else(|| Rejection::Invalid(format!("no leader in place {place}")))?;
                Ok(())
            }
            (
                Issuer::Empire(id),
                order @ (Command::BreakUpForce { star, orbit, force }
                | Command::KeepForce { star, orbit, force }),
            ) => {
                let f = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .and_then(|p| p.troops.get_mut(usize::from(*force)))
                    .filter(|f| f.empire == id)
                    .ok_or_else(|| {
                        Rejection::Invalid(format!(
                            "no force {force} of yours at orbit {orbit} of star {}",
                            star.0
                        ))
                    })?;
                f.breaking = matches!(order, Command::BreakUpForce { .. });
                Ok(())
            }
            (
                Issuer::Empire(id),
                Command::GarrisonTroops {
                    star,
                    orbit,
                    units,
                    level,
                    name,
                },
            ) => {
                // Order 49 for a force on one of the issuer's planets, then
                // order 50 for each unit.
                let owned = self
                    .galaxy
                    .systems
                    .get(star.0 as usize)
                    .and_then(|s| s.as_ref())
                    .and_then(|s| s.planets.iter().find(|p| p.orbit == *orbit))
                    .is_some_and(|p| p.owner == Some(id));
                if !owned {
                    return Err(Rejection::Invalid(format!(
                        "no colony of yours at orbit {orbit} of star {}",
                        star.0
                    )));
                }
                let empire = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                let units = crate::ground::take_from_pool(&mut empire.troop_pool, units)
                    .map_err(Rejection::Invalid)?;
                let planet = self
                    .galaxy
                    .systems
                    .get_mut(star.0 as usize)
                    .and_then(|s| s.as_mut())
                    .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == *orbit))
                    .ok_or(Rejection::NotAllowed)?;
                let force = crate::ground::GroundForce {
                    empire: id,
                    units,
                    breaking: false,
                    kind: *level,
                    formed: None,
                    fought: false,
                    name: force_name(name),
                };
                crate::ground::place_force(planet, *star, force, &mut self.ground);
                let at = crate::reports::Value::Planet {
                    star: *star,
                    orbit: *orbit,
                };
                let kind = crate::reports::kind::GROUND_FORCE_FORMED;
                let told = crate::reports::Report::new(id, kind).value1(at);
                self.reports.push(told);
                Ok(())
            }
            (Issuer::Empire(id), Command::AddWaypoint { task_force, star }) => {
                if let Some(s) = star {
                    if s.0 as usize >= self.galaxy.stars.len() {
                        return Err(Rejection::Invalid(format!("no star {}", s.0)));
                    }
                }
                let tf = self
                    .fleets
                    .task_forces
                    .get_mut(task_force.0 as usize)
                    .filter(|t| t.owner == id && t.active())
                    .ok_or_else(|| {
                        Rejection::Invalid(format!("no task force {} of yours", task_force.0))
                    })?;
                // `0x49dea0` and `0x49dfd0` send nothing for one that
                // got away from a battle.
                if tf.blocked {
                    return Ok(());
                }
                match star {
                    Some(s) => tf.route.push(*s),
                    None => tf.route.clear(),
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SetResearchFunding { technology, level }) => {
                let rules = self.research_rules()?;
                let app = rules
                    .research
                    .applications
                    .iter()
                    .position(|a| a.id == *technology)
                    .ok_or_else(|| Rejection::Invalid(format!("no technology {technology:?}")))?;
                if *level > 6 {
                    return Err(Rejection::Invalid("funding levels are 0 to 6".into()));
                }
                let keeps = self.past.before_lost_seats;
                let mut rng = self.take_dice();
                let Some(e) = self.empire_mut(id) else {
                    self.keep_dice(rng);
                    return Err(Rejection::NoSuchIssuer);
                };
                // The original funds whatever project it finds; its screen
                // only offers those being researched, so only those are
                // accepted here.
                let project = e.tech.apps.get_mut(app);
                let done = match project.and_then(|a| Some((a.first_level, a.project.as_mut()?))) {
                    Some((first, p)) if p.state == crate::projects::state::AVAILABLE => {
                        if *level == 0 && !keeps {
                            p.kill(&rules.research, app, first, &mut rng);
                        } else {
                            p.fund(*level);
                        }
                        Ok(())
                    }
                    _ => Err(Rejection::Invalid(format!(
                        "{technology} is not being researched"
                    ))),
                };
                self.keep_dice(rng);
                done
            }
            (
                Issuer::Empire(id),
                Command::SetSchoolSlider {
                    school,
                    slider,
                    raw,
                },
            ) => {
                let rules = self.research_rules()?;
                let i = rules
                    .research
                    .schools
                    .iter()
                    .position(|s| s.id == *school)
                    .ok_or_else(|| Rejection::Invalid(format!("no school {school:?}")))?;
                check_slider(*slider)?;
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.tech.set_school_slider(&rules.research, i, *slider, *raw);
                Ok(())
            }
            (Issuer::Empire(id), Command::SetSchoolLock { school, locked }) => {
                let rules = self.research_rules()?;
                let i = rules
                    .research
                    .schools
                    .iter()
                    .position(|s| s.id == *school)
                    .ok_or_else(|| Rejection::Invalid(format!("no school {school:?}")))?;
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                if let Some(s) = e.tech.schools.get_mut(i) {
                    s.locked = *locked;
                }
                Ok(())
            }
            (Issuer::Empire(id), Command::SetFieldSlider { field, slider, raw }) => {
                let rules = self.research_rules()?;
                let i = rules
                    .research
                    .fields
                    .iter()
                    .position(|f| f.id == *field)
                    .ok_or_else(|| Rejection::Invalid(format!("no field {field:?}")))?;
                check_slider(*slider)?;
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.tech.set_field_slider(&rules.research, i, *slider, *raw);
                Ok(())
            }
            (Issuer::Empire(id), Command::SplitResearch { points }) => {
                let rules = self.research_rules()?;
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.tech.allocate(&rules.research, i64::from(*points), false);
                Ok(())
            }
            (Issuer::Empire(id), Command::SetResearchGoal { tag, weight }) => {
                let e = self.empire_mut(id).ok_or(Rejection::NoSuchIssuer)?;
                e.research_goal = crate::research_requests::Goal {
                    tag: *tag,
                    weight: *weight,
                };
                Ok(())
            }
        }
    }

    /// The research rules, when the game has races (and so research).
    fn research_rules(&self) -> Result<Arc<RaceRules>, Rejection> {
        self.races
            .clone()
            .ok_or_else(|| Rejection::Invalid("this game has no research".into()))
    }

    /// The desync check value: a hash of everything that affects the game.
    pub fn state_hash(&self) -> StateHash {
        let parts = vec![
            (HASH_PARTS[0], {
                let mut h = StateHasher::new();
                h.u64(self.seed);
                h.u32(self.turn);
                h.u64(self.draws);
                if !self.edition.is_original() {
                    h.str(self.edition.key());
                }
                h.finish()
            }),
            (HASH_PARTS[1], stable_hash(&self.galaxy)),
            (HASH_PARTS[2], self.empires_hash()),
            (HASH_PARTS[3], stable_hash(&self.fleets)),
            (HASH_PARTS[4], stable_hash(&self.fog)),
            (HASH_PARTS[5], stable_hash(&self.hired)),
            (HASH_PARTS[6], stable_hash(&self.ground)),
            (HASH_PARTS[7], stable_hash(&self.diplomacy)),
            (HASH_PARTS[8], stable_hash(&self.senate)),
            (HASH_PARTS[9], stable_hash(&self.spies)),
            (HASH_PARTS[10], stable_hash(&self.events)),
            (HASH_PARTS[11], stable_hash(&self.antarans)),
            (HASH_PARTS[12], stable_hash(&self.victory)),
        ];
        let mut h = StateHasher::new();
        for (name, v) in &parts {
            h.str(name);
            h.u64(*v);
        }
        StateHash {
            full: h.finish(),
            parts,
            empires: self.empires.iter().map(stable_hash).collect(),
            draws: self.draws,
        }
    }
}

impl GameState {
    /// The empires, and what each one's planets made on its last turn where
    /// that is not what its planets of now did, so other games hash as before.
    fn empires_hash(&self) -> u64 {
        let empires = stable_hash(&self.empires);
        if self.past.budgets_by_held_planets {
            return empires;
        }
        let mut h = StateHasher::new();
        let mut any = false;
        for e in &self.empires {
            let made = (e.ledger.gross_product, e.ledger.trade);
            if made != self.held_product(e.id) {
                any = true;
                h.u32(e.id.0);
                h.i64(made.0);
                h.i64(made.1);
            }
        }
        if !any {
            return empires;
        }
        h.u64(empires);
        h.finish()
    }
}

impl StableHash for GameState {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.state_hash().full);
    }
}

/// An empire's chance in percent that a technology is in its tree: the
/// race's `Techs` plus its `TechKnow` modifiers (`0x55a720`).
/// The race's own and default-pick modifiers that research reads. (The
/// original reads them from the empire's modifier list, which also gets
/// government modifiers; not ported yet. Technology effects are added
/// where they are read.)
/// An empire's modifiers: race, technologies and leaders.
fn empire_mods(rules: &RaceRules, e: &Empire) -> crate::modifiers::Modifiers {
    rules
        .race_for(e.id, e.race)
        .map(|i| i.modifiers(&e.effects()))
        .unwrap_or_default()
}

/// What the spies' dice read about every empire.
fn spy_empires(rules: &RaceRules, empires: &[Empire]) -> Vec<crate::spies::Empire> {
    empires
        .iter()
        .map(|e| crate::spies::Empire {
            id: e.id,
            alive: e.alive,
            government: e.government,
            oppression: e.oppression,
            mods: empire_mods(rules, e),
            ruler: e.ruler.as_ref().map_or(0, |r| i64::from(r.ability)),
            press: e.press,
            internal_security: e.jobs.internal_security().copied(),
            spy_office: e.jobs.spy_office().copied(),
            government_offices: e.jobs.government_offices().copied(),
        })
        .collect()
}

fn tech_modifiers(race: &moo3_data::rules::Race) -> crate::modifiers::Modifiers {
    crate::modifiers::Modifiers(
        race.modifiers
            .iter()
            .chain(&race.creativity)
            .filter_map(crate::modifiers::Entry::from_data)
            .collect(),
    )
}

fn tech_chance(race: &moo3_data::rules::Race) -> Fixed {
    let mods = tech_modifiers(race);
    Fixed::from_int(race.techs.unwrap_or(0)) + mods.add(crate::modifiers::Tag::new("TechKnow"))
}

/// A senate bill named in an order.
fn senate_bill(law: bool, id: u16) -> Result<crate::senate::BillId, Rejection> {
    if law {
        Ok(crate::senate::BillId::Law(id))
    } else {
        u8::try_from(id)
            .map(crate::senate::BillId::Proposal)
            .map_err(|_| Rejection::Invalid(format!("no senate proposal {id}")))
    }
}

fn check_slider(v: u8) -> Result<(), Rejection> {
    if v > 100 {
        return Err(Rejection::Invalid("sliders are 0 to 100".into()));
    }
    Ok(())
}

/// What a random event's turn reaches into: the struck empire's research
/// and its planets.
struct ExpeditionHost<'a> {
    state: &'a mut GameState,
    rules: &'a RaceRules,
}

impl ExpeditionHost<'_> {
    fn ring_ships(&self, ex: &crate::antarans::Expedition) -> Vec<moo3_core::ShipId> {
        self.state
            .fleets
            .task_forces
            .get(ex.task_force.0 as usize)
            .map(|t| {
                t.rings
                    .core
                    .iter()
                    .chain(&t.rings.escorts)
                    .chain(&t.rings.pickets)
                    .copied()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn live(&self, id: moo3_core::ShipId) -> Option<&crate::fleet::Ship> {
        self.state
            .fleets
            .ships
            .get(id.0 as usize)
            .filter(|s| !s.gone)
    }
}

impl crate::antarans::Host for ExpeditionHost<'_> {
    fn report(&mut self, report: crate::reports::Report) {
        self.state.reports.push(report);
    }

    fn score_parts(
        &self,
        ex: &crate::antarans::Expedition,
        all: &crate::antarans::Antarans,
    ) -> crate::antarans::ScoreParts {
        use crate::antarans::phase;
        let ships = self.ring_ships(ex);
        let ships = if ex.phase == phase::DESTINATION {
            ships.iter().filter(|&&s| self.live(s).is_some()).count() as i64
        } else {
            ships
                .iter()
                .filter_map(|&s| self.live(s))
                .filter_map(|s| {
                    self.state
                        .empire(s.owner)
                        .and_then(|e| e.designs.get(usize::from(s.design)))
                })
                .map(|d| d.hull_size)
                .sum()
        };
        let schools: &[&str] = if ex.phase == phase::INBOUND {
            &["EN", "MC"]
        } else {
            &["BS", "PS", "SS"]
        };
        let research = &self.rules.research;
        let (mut sum, mut n) = (0i64, 0i64);
        if let Some(e) = self.state.empire(ex.empire) {
            for (f, rule) in e.tech.fields.iter().zip(&research.fields) {
                let school = rule.school.and_then(|s| research.schools.get(s));
                if rule.held()
                    && school.is_some_and(|s| schools.contains(&s.id.trim()))
                    && f.highest != 0
                {
                    sum += i64::from(f.highest);
                    n += 1;
                }
            }
        }
        let tech = if n == 0 {
            Fixed::ONE
        } else {
            Fixed::from_int(sum).div_int(n)
        };
        crate::antarans::ScoreParts {
            tech,
            antar_mod: self.state.empire_value(ex.empire, "AntarMod"),
            active: all.active(ex.empire),
            ships,
            leader: 0,
        }
    }

    fn lose_ship(&mut self, ex: &crate::antarans::Expedition, rng: &mut GameRng) -> i64 {
        let ring = self.ring_ships(ex);
        let n = ring.iter().filter(|&&s| self.live(s).is_some()).count() as i64;
        if n == 0 {
            return 0;
        }
        let r = rng.range_i64(0, n);
        let Some(tf) = self
            .state
            .fleets
            .task_forces
            .get_mut(ex.task_force.0 as usize)
        else {
            return 0;
        };
        let mut r = usize::try_from(r).unwrap_or(0);
        let mut lost = None;
        for list in [
            &mut tf.rings.core,
            &mut tf.rings.escorts,
            &mut tf.rings.pickets,
        ] {
            if r < list.len() {
                lost = Some(list.remove(r));
                break;
            }
            r -= list.len();
        }
        if let Some(s) = lost.and_then(|id| self.state.fleets.ships.get_mut(id.0 as usize)) {
            s.gone = true;
            s.task_force = None;
        }
        self.ring_ships(ex)
            .iter()
            .filter(|&&s| self.live(s).is_some())
            .count() as i64
    }

    fn come_home(&mut self, ex: &crate::antarans::Expedition) {
        let i = ex.task_force.0 as usize;
        if let Some(tf) = self.state.fleets.task_forces.get_mut(i) {
            tf.expedition = false;
        }
        let regroup = self.state.regroup_table();
        self.state.fleets.disband(i, |s| regroup.reserve(s));
    }

    fn open_tech(&mut self, empire: EmpireId, k: usize, rng: &mut GameRng) {
        let research = &self.rules.research;
        let id = crate::antarans::tech_id(k);
        let Some(app) = research.applications.iter().position(|a| a.id == id) else {
            return;
        };
        if let Some(e) = self.state.empire_mut(empire) {
            let leader = e.jobs.research_ability();
            let told = crate::projects::make_available(research, &mut e.tech, app, leader, rng);
            let report = told.and_then(|t| t.report(research, empire, app));
            self.state.reports.extend(report);
        }
    }

    fn end(&mut self, ex: &crate::antarans::Expedition) {
        let i = ex.task_force.0 as usize;
        if let Some(tf) = self.state.fleets.task_forces.get_mut(i) {
            tf.expedition = false;
        }
        let regroup = self.state.regroup_table();
        self.state.fleets.disband(i, |s| regroup.reserve(s));
    }
}

/// Each empire's design speeds and systems, for a disbanding ship's wait.
struct RegroupTable {
    empires: std::collections::BTreeMap<EmpireId, (Vec<Fixed>, i64)>,
    /// Where each empire's reserve is: its home star.
    homes: std::collections::BTreeMap<EmpireId, moo3_core::StarId>,
}

impl RegroupTable {
    /// A disbanding ship's wait and the star of its owner's reserve.
    fn reserve(&self, s: &crate::fleet::Ship) -> (u8, Option<moo3_core::StarId>) {
        (self.turns(s), self.homes.get(&s.owner).copied())
    }

    fn turns(&self, s: &crate::fleet::Ship) -> u8 {
        let (speeds, systems) = self
            .empires
            .get(&s.owner)
            .map_or((None, 0), |(d, n)| (d.get(usize::from(s.design)), *n));
        crate::fleet::regroup_turns(speeds.copied().unwrap_or(Fixed::ZERO), systems)
    }
}

/// What every building asks of the planet it may go on
/// ([`GameState::building_item_at`]): its modifiers, the owner's among them,
/// and its regions.
type BuildingSites = (crate::modifiers::Modifiers, crate::homeworld::AreaSites);

struct EventHost<'a> {
    state: &'a mut GameState,
    rules: &'a RaceRules,
}

impl EventHost<'_> {
    /// The artifact a technology comes from, if any.
    fn artifact(&self, app: usize) -> Option<usize> {
        let id = self.rules.research.applications.get(app)?.id.as_str();
        (0..crate::antarans::ARTIFACTS).find(|&k| crate::antarans::tech_id(k) == id)
    }

    /// Have an empire know a technology at once, as one stolen or given to
    /// it is (`0x55d3c0` with state 3): its project is made if there is
    /// none, then completed. With `tell` the empire hears of it as of a
    /// project of its own.
    fn learn_at_once(
        &mut self,
        empire: EmpireId,
        app: usize,
        tell: bool,
        rng: &mut GameRng,
    ) -> Option<usize> {
        let research = &self.rules.research;
        let scores = self.scores(self.state.empire(empire)?);
        let e = self.state.empire_mut(empire)?;
        if e.tech.apps.get(app)?.project.is_none() {
            // Told once, as complete.
            let leader = e.jobs.research_ability();
            crate::projects::make_available(research, &mut e.tech, app, leader, rng);
        }
        let told = crate::projects::complete_now(research, &mut e.tech, app, &scores)?;
        if tell {
            let report = told.report(research, empire, app);
            self.state.reports.extend(report);
        }
        if let Some(k) = self.artifact(app) {
            self.state.antarans.hold(empire, k);
        }
        Some(app)
    }

    fn scores(&self, e: &Empire) -> crate::projects::Scores {
        let mut mods = self
            .rules
            .race_for(e.id, e.race)
            .map(|i| tech_modifiers(i.race))
            .unwrap_or_default();
        mods.0.extend(e.effects());
        let tag = |t: &str| mods.add(crate::modifiers::Tag::new(t));
        crate::projects::Scores {
            seed: self.state.seed,
            empire: e.id.0,
            slave_oppression: e.slave_oppression,
            over: tag("TechOver"),
            disc: tag("TechDisc"),
            pos: tag("TechPosO"),
            leader: e.jobs.research_ability(),
            edition: self.state.edition,
            killed_keeps: self.state.past.before_lost_seats,
        }
    }

    fn planet_mut(&mut self, at: (moo3_core::StarId, u8)) -> Option<&mut crate::system::Planet> {
        self.state
            .galaxy
            .systems
            .get_mut(at.0 .0 as usize)
            .and_then(|s| s.as_mut())
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == at.1))
    }
}

/// Spy missions act on the galaxy through the same host as events.
impl crate::spies::Host for EventHost<'_> {
    /// The port has no reserve list with empty places: its reserve is the
    /// empire's star ships outside task forces, in ship order.
    fn send_to_wait(&mut self, empire: EmpireId, troops: bool, n: i64, rng: &mut GameRng) -> i64 {
        let mut sent = 0;
        if troops {
            let Some(e) = self.state.empires.iter_mut().find(|e| e.id == empire) else {
                return 0;
            };
            for _ in 0..n.max(0) {
                let len = e.troop_pool.len() as i64;
                let i = rng.range_i64(0, len) as usize;
                if let Some(Some(u)) = e.troop_pool.get_mut(i) {
                    if u.regroup == 0 {
                        u.regroup = crate::ground::REGROUP_TURNS;
                        sent += 1;
                    }
                }
            }
            return sent;
        }
        let Some(designs) = self.state.empire(empire).map(|e| e.designs.clone()) else {
            return 0;
        };
        let reserve: Vec<usize> = self
            .state
            .fleets
            .ships
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.owner == empire
                    && !s.gone
                    && s.task_force.is_none()
                    && designs
                        .get(usize::from(s.design))
                        .is_some_and(|d| d.kind == crate::fleet::HullKind::Star)
            })
            .map(|(i, _)| i)
            .collect();
        let regroup = self.state.regroup_table();
        for _ in 0..n.max(0) {
            let i = rng.range_i64(0, reserve.len() as i64) as usize;
            let Some(s) = reserve
                .get(i)
                .and_then(|&k| self.state.fleets.ships.get_mut(k))
            else {
                continue;
            };
            if s.regroup == 0 {
                s.regroup = regroup.turns(s);
                sent += 1;
            }
        }
        sent
    }

    fn destroy_building(
        &mut self,
        empire: EmpireId,
        class: i64,
        rng: &mut GameRng,
    ) -> Option<(moo3_core::StarId, u8, crate::modifiers::Tag)> {
        self.state.destroy_area_building(empire, class, rng)
    }

    /// A random sector (every empire has one: a draw of 1), then a
    /// random task force of it (the port's: the empire's not disbanded,
    /// in order); see [`crate::fleet::Fleets::destroy_drawn`].
    fn destroy_active(&mut self, empire: EmpireId, n: i64, rng: &mut GameRng) -> i64 {
        rng.range_i64(0, 1);
        let list: Vec<usize> = self
            .state
            .fleets
            .task_forces
            .iter()
            .enumerate()
            .filter(|(_, t)| t.owner == empire && !t.disbanded)
            .map(|(i, _)| i)
            .collect();
        if list.is_empty() {
            return 0;
        }
        let tf = list[rng.range_i64(0, list.len() as i64) as usize];
        let Some(e) = self.state.empire(empire) else {
            return 0;
        };
        let designs = e.designs.clone();
        let past = self.state.past.spent_forces_go_on;
        let ordered = if past {
            e.controller != Controller::Ai
        } else {
            self.state.fleets.task_forces[tf].has_order()
        };
        let regroup = self.state.regroup_table();
        let reserve = |s: &crate::fleet::Ship| regroup.reserve(s);
        let fleets = &mut self.state.fleets;
        let lost = fleets.destroy_drawn(tf, n, &designs, ordered, reserve, rng);
        if !past && self.state.fleets.task_forces[tf].disbanded {
            self.state.end_disbanded(tf);
        }
        lost
    }

    fn met(&self, a: EmpireId, b: EmpireId) -> bool {
        self.state.diplomacy.relation(a, b).is_some()
    }

    fn scandal_flag(&mut self, target: EmpireId, accused: EmpireId, flag: u32) {
        if let Some(s) = self
            .state
            .diplomacy
            .relation_mut(target, accused)
            .and_then(|r| r.side_mut(target))
        {
            s.flags |= flag;
        }
    }

    fn capital(&self, empire: EmpireId) -> Option<(moo3_core::StarId, u8)> {
        crate::events::Host::capital(self, empire)
    }

    fn reach(&self, empire: EmpireId) -> Vec<usize> {
        crate::events::Host::reach(self, empire, 1)
    }

    fn sabotage(&mut self, empire: EmpireId, app: usize) {
        crate::events::Host::sabotage(self, empire, app);
    }

    fn strike_leader(
        &mut self,
        empire: EmpireId,
        mods: &[crate::modifiers::Entry],
        rng: &mut GameRng,
    ) -> Option<String> {
        crate::events::Host::strike_leader(self, empire, mods, rng)
    }

    fn dagger_counts(&self) -> bool {
        self.state.past.leaders_untouched
    }

    fn fractions_cut(&self) -> bool {
        self.state.past.spy_fractions_cut
    }

    fn spies_count(&self) -> bool {
        self.state.spies_count()
    }

    fn keep_effect(&mut self, on: crate::spies::On, mods: Vec<crate::modifiers::Entry>) {
        self.state.spy_effects.push((on, mods));
    }

    fn dislike(&self, a: EmpireId, b: EmpireId) -> Option<i64> {
        let r = self.state.diplomacy.relation(a, b);
        let r = r.filter(|r| r.contact != 0)?;
        Some(-i64::from(r.relation) - i64::from(r.side(a)?.casus_belli))
    }

    fn offend(&mut self, target: EmpireId, accused: EmpireId, offence: crate::spies::Offence) {
        let party = |id| {
            let e = self.state.empire(id)?;
            Some(self.state.party(self.rules, e))
        };
        let (Some(a), Some(b)) = (party(target), party(accused)) else {
            return;
        };
        let Some(r) = self.state.diplomacy.relation_mut(target, accused) else {
            return;
        };
        for (tag, value) in [
            ("CasusBel", offence.casus_belli),
            ("DiploPts", offence.relation),
            ("BaseCore", offence.core),
        ] {
            let m = crate::diplomacy::Rolled {
                tag: crate::modifiers::Tag::new(tag),
                op: moo3_data::modifier::Op::Add,
                value: Fixed::from_int(value),
            };
            crate::diplomacy::relation_modifier(r, &a, &b, &m);
        }
    }

    /// `tStealTechnologyEffect` slot 4 (`0x680e00`): a lottery (weights
    /// squared, the `"0.2"` threshold) over the technologies the victim
    /// knows and the thief does not (`0x55be80` state 3 with an
    /// allowance of 5), 2 balls each and 3 when the thief is shown it
    /// (state 1). The New Orions' Antaran technologies cannot be stolen.
    /// The thief's project is opened if it has none (`0x55d3c0` state 2)
    /// and finished at once (`0x55fdf0`), without the report of a finished
    /// project (the flag at `0x681618` is off: the mission tells); an Antaran technology also
    /// makes the thief one of its artifact's holders (`0x464ba0`).
    fn steal(&mut self, victim: EmpireId, thief: EmpireId, rng: &mut GameRng) -> Option<usize> {
        use crate::projects::{state, status_with};
        let research = &self.rules.research;
        let v = self.state.empire(victim)?;
        let t = self.state.empire(thief)?;
        let n = research
            .applications
            .len()
            .min(v.tech.apps.len())
            .min(t.tech.apps.len());
        let known = |r: &crate::research::Research, i: usize| {
            status_with(research, r, i, 5) == state::COMPLETE && r.apps[i].project.is_some()
        };
        let shown = |r: &crate::research::Research, i: usize| {
            status_with(research, r, i, 5) == state::VISIBLE && r.apps[i].project.is_some()
        };
        let entries: Vec<(usize, i64)> = (0..n)
            .filter(|&i| known(&v.tech, i) && !known(&t.tech, i))
            .map(|i| (i, 2 + i64::from(shown(&t.tech, i))))
            .collect();
        let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
        let app = crate::ground::weighted_pick(&entries, floor, rng)?;
        if victim == NEW_ORIONS && self.artifact(app).is_some() {
            return None;
        }
        self.learn_at_once(thief, app, false, rng)
    }

    fn tech_id(&self, app: usize) -> Option<String> {
        crate::events::Host::tech_id(self, app)
    }

    fn report(&mut self, report: crate::reports::Report) {
        self.state.reports.push(report);
    }
}

impl crate::events::Host for EventHost<'_> {
    fn report(&mut self, report: crate::reports::Report) {
        self.state.reports.push(report);
    }

    fn tech_id(&self, app: usize) -> Option<String> {
        self.rules
            .research
            .applications
            .get(app)
            .map(|a| a.id.clone())
    }

    fn capital(&self, empire: EmpireId) -> Option<(moo3_core::StarId, u8)> {
        self.state
            .empire(empire)
            .and_then(|e| Some((e.home?, e.capital?)))
    }

    fn owner(&self, (star, orbit): (moo3_core::StarId, u8)) -> Option<EmpireId> {
        let system = self.state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
        system.planets.iter().find(|p| p.orbit == orbit)?.owner
    }

    fn reach(&self, empire: EmpireId, allowance: i64) -> Vec<usize> {
        let past = self.state.past.events_strike_the_dead;
        let e = self.state.empire(empire).filter(|e| past || e.alive);
        e.map_or_else(Vec::new, |e| {
            crate::projects::within_reach(&self.rules.research, &e.tech, allowance)
        })
    }

    fn complete(&mut self, empire: EmpireId, app: usize) {
        let Some(scores) = self.state.empire(empire).map(|e| self.scores(e)) else {
            return;
        };
        if let Some(e) = self.state.empire_mut(empire) {
            let research = &self.rules.research;
            // Only the event's own line tells of it: `0x67f1e0` completes the
            // project untold (`0x55fdf0` with 0).
            crate::projects::complete_now(research, &mut e.tech, app, &scores);
        }
    }

    fn sabotage(&mut self, empire: EmpireId, app: usize) {
        if let Some(e) = self.state.empire_mut(empire) {
            // It is told with the turns it needed before (`+0x38`, which
            // `0x55fd80` does not work out again).
            let id = self.rules.research.applications.get(app);
            let project = e.tech.apps.get(app).and_then(|a| a.project);
            crate::projects::sabotage(&mut e.tech, app);
            if let (Some(id), Some(p)) = (id, project) {
                use crate::reports::{kind, Report, Value};
                let mut told = Report::new(empire, kind::TECH_OVERRUN_UNKNOWN)
                    .value1(Value::Tech(id.id.clone()))
                    .value2(Value::Number(p.turns_left(self.state.edition)));
                told.value3 = Some(Value::Number(p.rate));
                self.state.reports.push(told);
            }
        }
    }

    fn regions(&self, at: (moo3_core::StarId, u8)) -> usize {
        self.state
            .galaxy
            .systems
            .get(at.0 .0 as usize)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.planets.iter().find(|p| p.orbit == at.1))
            .map_or(0, |p| p.body.regions.len())
    }

    fn strike_leader(
        &mut self,
        empire: EmpireId,
        mods: &[crate::modifiers::Entry],
        rng: &mut GameRng,
    ) -> Option<String> {
        if self.state.past.leaders_untouched {
            return None;
        }
        let e = self.state.empire_mut(empire)?;
        crate::leaders::struck(&mut e.entourage, mods, rng)
    }

    fn hire(&mut self, empire: EmpireId, rng: &mut GameRng) {
        let state = &mut *self.state;
        let key = state.turn_key();
        if let Some(e) = state.empires.iter_mut().find(|e| e.id == empire) {
            let joined = crate::leaders::hire(
                &self.rules.leaders,
                &mut state.hired,
                empire,
                &mut e.entourage,
                rng,
            );
            if let Some(leader) = joined {
                let mut rng = leader_names(state.seed, key, empire, leader);
                let rules = self.rules;
                crate::leaders::christen(&rules.leaders, &rules.names, leader, &mut rng);
                state.reports.push(crate::leaders::joined(empire, leader));
            }
            e.leader_effects = crate::leaders::modifiers(&self.rules.leaders, &e.entourage);
        }
    }

    /// Region slot 64: the buildings and areas
    /// ([`crate::planet_buildings::collateral`]), then the people, as for
    /// bombardment.
    fn collateral(
        &mut self,
        at: (moo3_core::StarId, u8),
        region: usize,
        strength: i64,
        class: i64,
        rng: &mut moo3_core::GameRng,
    ) {
        let owner = self
            .planet_mut(at)
            .and_then(|p| p.owner)
            .and_then(|o| self.state.empire(o))
            .map(|e| (e.id, e.race, e.effects()));
        let rules = self.rules;
        let ruins = self.state.past.leaves();
        let Some(planet) = self.planet_mut(at) else {
            return;
        };
        let strength = u32::try_from(strength.max(0)).unwrap_or(0);
        let owner = owner
            .as_ref()
            .and_then(|(id, race, fx)| Some((rules.race_for(*id, *race)?, fx.as_slice())));
        let rooms = crate::migration::rooms(rules, planet, owner.as_ref().map(|(i, fx)| (i, *fx)));
        let max = rooms.get(region).copied().unwrap_or(Fixed::ONE);
        let research = &rules.research;
        crate::planet_buildings::collateral(research, planet, region, class, strength, ruins, rng);
        if let Some(r) = planet.body.regions.get_mut(region) {
            r.population = crate::ground::bombard_population(r.population, max, strength);
        }
    }
}

/// The highest war footing, holy war (`EconSettingMods` has five rows).
const MAX_WAR_FOOTING: u8 = 4;

/// A tax order's rate in thousandths as the share the empire keeps
/// (orders 4 and 5 divide by 1000 and check nothing; the port refuses more
/// than the whole).
fn tax_rate(rate: u16) -> Result<Fixed, Rejection> {
    if rate > 1000 {
        return Err(Rejection::Invalid(format!("no tax rate {rate}")));
    }
    Ok(Fixed::from_int(i64::from(rate)).div_int(1000))
}

/// Highest oppression and slave oppression (`AgentOppress` has rows 0 to
/// 10).
const MAX_OPPRESSION: u8 = 10;

/// The interest on a treasury in debt (empire slot 302), 0 or less.
fn debt_interest(e: &Empire, treasury: i64) -> i64 {
    if treasury < 0 {
        (Fixed::from_int(treasury) * crate::spending::empire_debt_rate(e)).round()
    } else {
        0
    }
}

/// The stream a leader hired in turn `key` draws its name from
/// ([`crate::leaders::christen`]).
fn leader_names(
    seed: u64,
    key: u64,
    empire: EmpireId,
    leader: &crate::leaders::Entourage,
) -> GameRng {
    let who = [u64::from(empire.0), u64::from(leader.leader)];
    GameRng::stream(seed, &[key, streams::ECONOMY, 8, who[0], who[1]])
}

/// An empire's slot-47 modifiers ([`crate::government::empire_modifiers`]).
fn government_effects(
    rules: &crate::homeworld::RaceRules,
    e: &crate::empire::Empire,
) -> Vec<crate::modifiers::Entry> {
    let Some(info) = rules.race_for(e.id, e.race) else {
        return Vec::new();
    };
    crate::government::empire_modifiers(
        &rules.government,
        &crate::government::EmpireSettings {
            species: info.race.species,
            government: e.government,
            footing: e.war_footing,
            oppression: e.oppression,
            change_turns: e.government_turns,
            other_series: e.other_series,
            computer: e.controller == Controller::Ai && !e.auto_run,
            difficulty: rules.difficulty,
        },
    )
}

/// The levels the New Orions' fields start between (`0x40a780`:
/// `rng_range(DAT_8f1414, DAT_8f1410 + 1)`, 5 and 15).
const NEW_ORION_FIELDS: (u8, u8) = (5, 15);

#[cfg(test)]
mod spy_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::projects::{state, status_with};

    #[test]
    fn sabotage_destroys_a_building_in_an_area_of_the_kind() {
        use crate::economy::AreaKind;
        use crate::modifiers::Tag;
        let config = GalaxyConfig {
            star_count: 30,
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &config, &setups);
        let target = EmpireId(1);
        // A made-up colony at orbit 9 of the first system.
        use crate::planet_buildings::tests::{planet, region};
        let mut p = planet(vec![region([None; 3], 1), region([None; 3], 1)]);
        p.orbit = 9;
        p.owner = Some(target);
        s.galaxy.systems[0] = crate::specials::tests::system(p);
        let at = (moo3_core::StarId(0), 9);
        let count = |s: &mut GameState| {
            let p = s.planet_at_mut(at).unwrap();
            p.body
                .regions
                .iter()
                .map(|r| r.area_buildings[0].len())
                .sum::<usize>()
        };
        let r = &mut s.planet_at_mut(at).unwrap().body.regions[1];
        r.areas.0[0] = Some(AreaKind::Military);
        r.area_buildings[0] = vec![Tag::new("Fort1"), Tag::new("Fort2")];
        let before = count(&mut s);
        let mut rng = GameRng::new(3);
        // No area of kind 99, nothing in a research area.
        assert_eq!(s.destroy_area_building(target, 99, &mut rng), None);
        assert_eq!(s.destroy_area_building(target, 4, &mut rng), None);
        let (star, orbit, id) = s.destroy_area_building(target, 6, &mut rng).unwrap();
        assert_eq!((star, orbit), at);
        assert!(id == Tag::new("Fort1") || id == Tag::new("Fort2"));
        assert_eq!(count(&mut s), before - 1);
        // Another empire's areas are not searched.
        assert_eq!(s.destroy_area_building(EmpireId(2), 6, &mut rng), None);
    }

    /// The grants to planets (`0x65d830`) and the forced labour step go by the
    /// planets' kept values: of planets that lack nothing the one worth least
    /// gets its grant first.
    #[test]
    fn grants_and_labour_go_by_the_kept_value() {
        use crate::planet_value::tests::{colonies, now, planet, ME};
        let served = |worth, anew| {
            let (mut s, at) = colonies(worth, anew);
            let planets = s.galaxy.systems.iter_mut().flatten();
            for p in planets.flat_map(|s| &mut s.planets) {
                p.budget = Default::default();
            }
            // The homeworld is asked for nothing.
            let e = s.empire_mut(ME).unwrap();
            e.asks = at.map(|(star, orbit)| (star, orbit, 1)).to_vec();
            s.grant_planets(ME, 1, Fixed::ZERO);
            at.map(|a| planet(&s, a).budget.granting)
        };
        assert_eq!(served([300, 900], false), [1, 0]);
        assert_eq!(served([900, 300], false), [0, 1]);
        assert_eq!(served([300, 900], true), served([900, 300], true));

        for anew in [false, true] {
            let (s, at) = colonies([300, 900], anew);
            let facts = s.labour_facts(s.races.as_ref().unwrap());
            let value = |i: usize| {
                let (star, orbit) = at[i];
                let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
                let k = system.planets.iter().position(|p| p.orbit == orbit);
                facts[star.0 as usize][k.unwrap()].value
            };
            let want = match anew {
                true => at.map(|a| i64::from(now(&s, a))),
                false => [300, 900],
            };
            assert_eq!([value(0), value(1)], want);
        }
    }

    /// An event that hires a leader (`EvLdrEnt`) tells its empire as the
    /// turn's end does, and tells nothing with no place free.
    #[test]
    fn an_events_leader_is_told_of() {
        use crate::leaders::{Entourage, EntourageRule};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let mut rules = RaceRules::new(&rules.game_rules().unwrap(), 2);
        let own = Arc::get_mut(&mut rules).unwrap();
        own.leaders.entourage = ["Ann", "Bo"]
            .map(|name| EntourageRule {
                name: name.into(),
                description: String::new(),
                picture: String::new(),
                icons: Default::default(),
                species: 0,
                race: 0,
                modifiers: Vec::new(),
                min_luck: 5,
                max_luck: 6,
            })
            .into();
        let setups = [0, 1].map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        });
        let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
        let me = s.empires[1].id;
        s.reports.clear();
        let mut rng = GameRng::new(4);
        let mut host = EventHost {
            state: &mut s,
            rules: &rules,
        };
        crate::events::Host::hire(&mut host, me, &mut rng);
        let leader = s.empires[1].entourage.iter().flatten().next().unwrap();
        let name = rules.leaders.entourage[usize::from(leader.leader)]
            .name
            .clone();
        let told = crate::reports::Report::new(me, crate::reports::kind::ENTOURAGE_LEADER)
            .value1(crate::reports::Value::Leader(name));
        assert_eq!(s.reports, [told]);
        let full = Entourage {
            leader: 0,
            luck: 9,
            name: String::new(),
        };
        s.empires[1].entourage = std::array::from_fn(|_| Some(full.clone()));
        s.reports.clear();
        let mut host = EventHost {
            state: &mut s,
            rules: &rules,
        };
        crate::events::Host::hire(&mut host, me, &mut rng);
        assert!(s.reports.is_empty());
    }

    #[test]
    fn a_spy_steals_a_technology_the_thief_lacks() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let g = install.unwrap().rules().unwrap().game_rules().unwrap();
        let config = GalaxyConfig {
            star_count: 40,
            systems: Some(Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 2)),
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(2, &config, &setups);
        let rules = s.races.clone().unwrap();
        let research = &rules.research;
        let (victim, thief) = (EmpireId(1), EmpireId(2));
        let known = |s: &GameState, e: EmpireId, i: usize| {
            let r = &s.empire(e).unwrap().tech;
            status_with(research, r, i, 5) == state::COMPLETE && r.apps[i].project.is_some()
        };
        // Teach the victim something the thief does not know.
        let n = research.applications.len();
        let gap = (0..n)
            .find(|&i| {
                !known(&s, thief, i)
                    && !research.applications[i].id.starts_with("Antar")
                    && s.empire(victim).unwrap().tech.apps[i].in_tree
            })
            .unwrap();
        let mut rng = GameRng::new(9);
        crate::projects::know(
            research,
            &mut s.empire_mut(victim).unwrap().tech,
            gap,
            0,
            &mut rng,
        );
        assert!(known(&s, victim, gap));
        let before = (0..n).filter(|&i| known(&s, thief, i)).count();
        let mut host = EventHost {
            state: &mut s,
            rules: &rules,
        };
        let told = host.state.reports.len();
        let app = crate::spies::Host::steal(&mut host, victim, thief, &mut rng).unwrap();
        assert_eq!(
            host.state.reports.len(),
            told,
            "the mission tells, not the project"
        );
        assert!(known(&s, thief, app), "the thief knows what it stole");
        assert_eq!((0..n).filter(|&i| known(&s, thief, i)).count(), before + 1);
        // Nothing is left to steal from an empire whose every
        // technology the thief knows.
        let mut host = EventHost {
            state: &mut s,
            rules: &rules,
        };
        assert_eq!(
            crate::spies::Host::steal(&mut host, thief, thief, &mut rng),
            None
        );
    }

    /// A conquering attacker may capture what the defender knows, only in
    /// a battle a person fought, and is told so.
    #[test]
    fn a_conquest_can_capture_a_technology() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let g = install.unwrap().rules().unwrap().game_rules().unwrap();
        let config = GalaxyConfig {
            star_count: 40,
            systems: Some(Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 2)),
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: if i == 0 {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(2, &config, &setups);
        let rules = s.races.clone().unwrap();
        let research = &rules.research;
        let (attacker, defender) = (EmpireId(1), EmpireId(2));
        let known = |s: &GameState, e: EmpireId, i: usize| {
            let r = &s.empire(e).unwrap().tech;
            status_with(research, r, i, 5) == state::COMPLETE && r.apps[i].project.is_some()
        };
        let n = research.applications.len();
        let gap = (0..n)
            .find(|&i| {
                !known(&s, attacker, i)
                    && !research.applications[i].id.starts_with("Antar")
                    && s.empire(defender).unwrap().tech.apps[i].in_tree
            })
            .unwrap();
        let mut rng = GameRng::new(9);
        crate::projects::know(
            research,
            &mut s.empire_mut(defender).unwrap().tech,
            gap,
            0,
            &mut rng,
        );
        let others = (0..n)
            .filter(|&i| known(&s, defender, i) && !known(&s, attacker, i))
            .count();
        assert!(others >= 1);
        let record = crate::ground::GroundRecord {
            star: moo3_core::StarId(1),
            orbit: 1,
            empires: [attacker, defender],
            plans: [2, 25],
            result: crate::ground::CONQUERED,
            tallies: Default::default(),
            strength: [10, 0],
            rating: [3, 3],
            battleground: [1, 1],
            region: 0,
            terrain: 10,
            field: 7,
            attacker_first: true,
            special: Default::default(),
            species: [0, 1],
            forces: Vec::new(),
            holders: Vec::new(),
            turns: 0,
            before: Default::default(),
            after: Default::default(),
            ordered: [false; 2],
            person: true,
            value: 1000,
            rng: GameRng::new(4),
        };
        // Repulsed, or fought by computers alone, nothing is taken.
        let mut lost = record.clone();
        lost.result = crate::ground::REPULSED;
        s.capture_technologies(&[lost]);
        s.empire_mut(attacker).unwrap().controller = Controller::Ai;
        s.capture_technologies(std::slice::from_ref(&record));
        s.empire_mut(attacker).unwrap().controller = Controller::Human;
        assert!(s.reports.iter().all(|r| r.kind != "GCTechCaptured"));
        // A planet worth 1000 always gives one up.
        let before = (0..n).filter(|&i| known(&s, attacker, i)).count();
        s.capture_technologies(&[record]);
        assert_eq!(
            (0..n).filter(|&i| known(&s, attacker, i)).count(),
            before + 1
        );
        let told: Vec<_> = s
            .reports
            .iter()
            .filter(|r| r.kind == "GCTechCaptured")
            .collect();
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].empire, attacker);
        let Some(crate::reports::Value::Tech(id)) = &told[0].value1 else {
            panic!("{:?}", told[0]);
        };
        let app = research
            .applications
            .iter()
            .position(|a| &a.id == id)
            .unwrap();
        assert!(known(&s, attacker, app) && known(&s, defender, app));
    }
}

/// A ground force's name as the screen's box holds it.
fn force_name(typed: &str) -> String {
    typed.chars().take(crate::ground::MAX_FORCE_NAME).collect()
}

#[cfg(test)]
mod smackdown_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// The turn hands out the Antaran X movies its artifacts set, and an
    /// empire sees the last one set for it.
    #[test]
    fn a_turn_ends_with_its_movies() {
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
        let (a, b) = (s.empires[1].id, s.empires[2].id);
        s.antarans.hold(a, 0);
        let r = s.advance(&[]);
        assert_eq!(r.movie(a), Some("first_x_.bik"));
        assert_eq!(r.movie(b), None);
        assert!(s.antarans.movies.is_empty());
        let mut r = s.advance(&[]);
        assert_eq!(r.movie(a), None);
        r.movies = vec![(b, 4), (a, 0), (b, 0)];
        assert_eq!(r.movie(b), Some("senate_election.bik"));
        assert_eq!(r.movie(a), Some("senate_election.bik"));
        r.movies.push((b, 9));
        assert_eq!(r.movie(b), None);
    }

    /// Budget item 7 (tribute) is set by order 59 and paid with the other
    /// items; tribute received counts as income in the forecasts but never
    /// reaches the treasury.
    #[test]
    fn tribute_is_paid_as_item_7_and_received_only_on_paper() {
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
        let (a, b) = (s.empires[1].id, s.empires[2].id);
        let (expenses, income) = s.cash_flow(a);
        s.apply(Issuer::Empire(a), &Command::TributeBudget { amount: 70 })
            .unwrap();
        assert_eq!(s.empire(a).unwrap().tribute_item, 70);
        assert_eq!(s.cash_flow(a), (expenses + 70, income));
        s.empire_mut(b).unwrap().tribute_received = 70;
        let (_, before) = s.cash_flow(b);
        assert_eq!(before, s.cash_flow(a).1 + 70);
        let treasury = [a, b].map(|id| s.empire(id).unwrap().treasury);
        s.pay_budget_items(&[]);
        assert_eq!(s.empire(a).unwrap().treasury, treasury[0] - 70);
        assert_eq!(s.empire(b).unwrap().treasury, treasury[1]);
    }

    /// An empire's gross product is what its planets made on its last turn: a
    /// planet it lost since still counts, one it won does not, and only then
    /// does the figure show in the hash.
    #[test]
    fn gross_product_stands_until_the_next_turn() {
        let setups = [EmpireSetup {
            name: "E".into(),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        }];
        let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
        let id = s.empires[1].id;
        let system = crate::specials::tests::system(crate::planet_buildings::tests::planet(vec![]));
        s.galaxy.systems = vec![system].into();
        let place = |s: &mut GameState, owner| {
            let mut planets = s.galaxy.systems.iter_mut().flatten();
            let p = planets.find_map(|s| s.planets.first_mut()).unwrap();
            p.owner = owner;
            (p.economy.gross_product, p.economy.trade) = (500, 20);
        };
        place(&mut s, Some(id));
        let e = s.empire_mut(id).unwrap();
        (e.ledger.gross_product, e.ledger.trade) = (500, 20);
        e.budget_items = [100, 0, 0, 0];
        e.treasury = 0;
        let mut old = s.clone();
        old.past.budgets_by_held_planets = true;
        assert_eq!(s.state_hash().full, old.state_hash().full);
        assert_eq!(s.money_left(id), old.money_left(id));
        for s in [&mut s, &mut old] {
            place(s, None);
        }
        assert_eq!(s.gross_product(id), (500, 20));
        assert_eq!(old.gross_product(id), (0, 0));
        assert_eq!(s.money_left(id), Some(10));
        assert_eq!(old.money_left(id), Some(0));
        assert_ne!(s.state_hash().full, old.state_hash().full);
    }

    #[test]
    fn the_new_orions_mark_an_empire_and_count_their_turns() {
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
        let orions = crate::empire::NEW_ORIONS;
        let (a, b) = (s.empires[1].id, s.empires[2].id);
        // 11, and one more as making the game ages the galaxy once.
        assert_eq!(s.empire(orions).unwrap().smackdowns, 12);
        assert_eq!(s.empire(a).unwrap().smackdowns, 0);
        // Only the New Orions send the order.
        assert_eq!(
            s.apply(Issuer::Empire(a), &Command::MarkSmackdown { target: b }),
            Err(Rejection::NotAllowed)
        );
        s.apply(
            Issuer::Empire(orions),
            &Command::MarkSmackdown { target: a },
        )
        .unwrap();
        assert_eq!(s.empire(orions).unwrap().smackdown, Some(a));
        // A dead empire is not marked.
        s.empire_mut(b).unwrap().alive = false;
        s.mark_for_smackdown(b);
        assert_eq!(s.empire(orions).unwrap().smackdown, Some(a));
        // Their turn counts one more.
        s.advance(&[]);
        assert_eq!(s.empire(orions).unwrap().smackdowns, 13);
        assert_eq!(s.empire(a).unwrap().smackdowns, 0);
        // The punishment: counted for the victim, up to 4; the mark and
        // the New Orions' count cleared.
        assert_eq!(
            s.apply(Issuer::Empire(b), &Command::PunishEmpire { target: a }),
            Err(Rejection::NotAllowed)
        );
        for _ in 0..5 {
            s.apply(Issuer::Empire(orions), &Command::PunishEmpire { target: a })
                .unwrap();
        }
        assert_eq!(s.empire(a).unwrap().smackdowns, 4);
        assert_eq!(s.empire(orions).unwrap().smackdown, None);
        assert_eq!(s.empire(orions).unwrap().smackdowns, 0);
        // The strike force's arrival clears the victim's count.
        assert_eq!(
            s.apply(Issuer::Empire(b), &Command::EndSmackdown { target: a }),
            Err(Rejection::NotAllowed)
        );
        s.apply(Issuer::Empire(orions), &Command::EndSmackdown { target: a })
            .unwrap();
        assert_eq!(s.empire(a).unwrap().smackdowns, 0);
    }

    #[test]
    fn a_strike_short_of_its_aim_is_sent_and_breaks_up() {
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
        let orions = crate::empire::NEW_ORIONS;
        let (a, b) = (s.empires[1].id, s.empires[2].id);
        let strike = |id: u32, against: EmpireId, fresh: bool| crate::fleet::TaskForce {
            id: moo3_core::TaskForceId(id),
            owner: orions,
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: moo3_core::StarId(0),
            rings: Default::default(),
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: Some(crate::fleet::Duty {
                kind: crate::fleet::duty::ATTACK,
                target: moo3_core::StarId(1),
                against: Some(against),
            }),
            last_star: None,
            blocked: false,
            fresh,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        };
        let first = s.fleets.task_forces.len() as u32;
        s.fleets.task_forces.extend([
            strike(first, a, true),
            strike(first + 1, b, true),
            strike(first + 2, a, false),
        ]);
        let aim = |call_off| Command::AimSmackdown {
            target: a,
            orbit: 2,
            call_off,
        };
        assert_eq!(
            s.apply(Issuer::Empire(a), &aim(true)),
            Err(Rejection::NotAllowed)
        );
        s.apply(Issuer::Empire(orions), &aim(true)).unwrap();
        let tfs = &s.fleets.task_forces[first as usize..];
        // Only the one formed this turn against that empire.
        assert_eq!(
            tfs.iter()
                .map(|t| (t.strike_orbit, t.disbanding))
                .collect::<Vec<_>>(),
            [(Some(2), true), (None, false), (None, false)]
        );
        // One that reached its aim keeps going.
        s.fleets.task_forces[first as usize].disbanding = false;
        s.apply(Issuer::Empire(orions), &aim(false)).unwrap();
        assert!(!s.fleets.task_forces[first as usize].disbanding);
    }

    /// CLEAR AI ORDERS leaves a task force with no order 73, one to settle
    /// a planet (kind 1) included, and no route (`0x44bf10`).
    #[test]
    fn a_cleared_task_force_has_no_order_left() {
        let mut s = GameState::with_empires(
            3,
            &GalaxyConfig::default(),
            &[EmpireSetup {
                name: "E".into(),
                controller: Controller::Human,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            }],
        );
        let me = s.empires[1].id;
        let id = moo3_core::TaskForceId(s.fleets.task_forces.len() as u32);
        let star = moo3_core::StarId;
        s.fleets.task_forces.push(crate::fleet::TaskForce {
            id,
            owner: me,
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: star(0),
            rings: Default::default(),
            travel: None,
            route: vec![star(1)],
            colonize: Some((star(1), 2)),
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: false,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        });
        s.apply(Issuer::Empire(me), &Command::ClearDuty { task_force: id })
            .unwrap();
        let t = &s.fleets.task_forces[id.0 as usize];
        assert!(t.colonize.is_none() && t.route.is_empty());
        // Handed back by the computer, it loses the computer's duty alone.
        let t = &mut s.fleets.task_forces[id.0 as usize];
        t.route = vec![star(1)];
        t.colonize = Some((star(1), 2));
        t.duty = Some(crate::fleet::Duty {
            kind: 2,
            target: star(1),
            against: None,
        });
        let mut report = s.clone().advance_turn();
        for controller in [Controller::Ai, Controller::Human] {
            let order = Command::HandOver {
                empire: me,
                controller,
            };
            report.applied = vec![(Issuer::System, order)];
            s.hand_over_empires(&report);
            let t = &s.fleets.task_forces[id.0 as usize];
            assert_eq!(t.duty.is_some(), controller == Controller::Ai);
            assert!(t.colonize.is_some() && !t.route.is_empty());
        }
        // The player's own order does the same, but not to one in retreat.
        for blocked in [true, false] {
            let t = &mut s.fleets.task_forces[id.0 as usize];
            t.blocked = blocked;
            t.duty = Some(crate::fleet::Duty {
                kind: 2,
                target: star(1),
                against: None,
            });
            s.apply(Issuer::Empire(me), &Command::EndDuties).unwrap();
            let t = &s.fleets.task_forces[id.0 as usize];
            assert_eq!(t.duty.is_some(), blocked);
            assert!(t.colonize.is_some() && !t.route.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's steps draw one after another on one stream, begun
    /// afresh each turn from the saved seeds.
    #[test]
    fn a_turns_steps_share_dice_that_start_the_same_every_time() {
        let step = |s: &mut GameState, rolls: usize| -> Vec<u64> {
            let mut dice = s.take_dice();
            let out = (0..rolls).map(|_| dice.next_u64()).collect();
            s.keep_dice(dice);
            out
        };
        let game = GameState::new(5, &GalaxyConfig::default());
        let (mut a, mut again, mut other) = (game.clone(), game.clone(), game.clone());
        // The same steps give the same rolls after a reload.
        let first = step(&mut a, 2);
        assert_eq!(first, step(&mut again, 2));
        let second = step(&mut a, 2);
        assert_eq!(second, step(&mut again, 2));
        assert_ne!(first, second, "a later step goes on, it does not repeat");
        // One roll more in an earlier step shifts the later step's.
        assert_eq!(step(&mut other, 3)[..2], first[..]);
        assert_eq!(step(&mut other, 1)[0], second[1]);
        // Another turn has other dice.
        let mut later = game.clone();
        later.turn += 1;
        assert_ne!(step(&mut later, 2), first);
    }

    #[test]
    fn a_step_inside_another_does_not_repeat_its_dice() {
        let mut s = GameState::new(5, &GalaxyConfig::default());
        let mut outer = s.take_dice();
        let mut inner = s.take_dice();
        assert_ne!(outer.clone().next_u64(), inner.next_u64());
        s.keep_dice(inner);
        let mut next = s.take_dice();
        assert_ne!(outer.next_u64(), next.next_u64());
        s.keep_dice(next);
        let goes_on = outer.clone().next_u64();
        s.keep_dice(outer);
        assert_eq!(s.take_dice().next_u64(), goes_on);
    }

    /// Losing its last colony ship or transport in a battle ends a task force
    /// that has an order (`0x4998c0`): the ships still alive go to the reserve
    /// and the troops aboard to the pool. Until network protocol 55 the
    /// escorts went on.
    #[test]
    fn a_task_force_without_its_colony_ship_or_transports_ends() {
        use crate::fleet::{duty, Design, Duty, HullKind, Rings, Ship, TaskForce};
        use crate::ground::{GroundForce, Trooper};
        use moo3_core::{ShipId, StarId, TaskForceId};
        let hull = |colony_pods, troop_capacity| Design {
            data: None,
            name: String::new(),
            kind: HullKind::Star,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods,
            outpost_pods: 0,
            troop_capacity,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        const WARSHIP: u16 = 0;
        const COLONY: u16 = 1;
        const TRANSPORT: u16 = 2;
        let me = EmpireId(0);
        let order = Some(Duty {
            kind: duty::ATTACK,
            target: StarId(3),
            against: None,
        });
        // A task force with these ships left and those lost: whether it is
        // still there, how many of its ships wait in the reserve, the units
        // aboard and in the pool.
        let after = |left: &[u16], lost: &[u16], duty: Option<Duty>, past: PastRules| {
            let mut s = GameState::new(1, &GalaxyConfig::default());
            let mut e = Empire::new(me, String::new(), Controller::Ai, 0, None);
            e.designs = vec![hull(0, 0), hull(1, 0), hull(0, 4)];
            s.empires = vec![e];
            s.past = past;
            s.fleets = Default::default();
            let ids: Vec<ShipId> = (0..left.len()).map(|i| ShipId(i as u32)).collect();
            s.fleets.ships = left
                .iter()
                .zip(&ids)
                .map(|(&design, &id)| Ship {
                    id,
                    owner: me,
                    design,
                    star: StarId(5),
                    task_force: Some(TaskForceId(0)),
                    gone: false,
                    regroup: 0,
                    settle: None,
                    people: None,
                    orbit: None,
                })
                .collect();
            s.fleets.fallen = lost.iter().map(|&d| (TaskForceId(0), 0, d)).collect();
            s.fleets.task_forces.push(TaskForce {
                id: TaskForceId(0),
                owner: me,
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star: StarId(5),
                rings: Rings {
                    core: ids,
                    ..Default::default()
                },
                travel: None,
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                scrapping: false,
                expedition: false,
                duty,
                last_star: None,
                blocked: false,
                fresh: false,
                strike_orbit: None,
                landings: 0,
                troops: vec![GroundForce {
                    empire: me,
                    units: vec![Trooper::default(); 8],
                    breaking: false,
                    kind: 0,
                    formed: None,
                    fought: false,
                    name: String::new(),
                }],
            });
            s.clear_lost_task_forces();
            assert!(s.fleets.fallen.is_empty());
            let tf = &s.fleets.task_forces[0];
            (
                tf.active(),
                s.fleets
                    .ships
                    .iter()
                    .filter(|s| s.task_force.is_none())
                    .count(),
                tf.troops.iter().map(|f| f.units.len()).sum::<usize>(),
                s.empires[0].troop_pool.iter().flatten().count(),
            )
        };
        let now = PastRules::default();
        let past = PastRules {
            spent_forces_go_on: true,
            ..now
        };
        // The last transport: the eight units aboard are all saved.
        let gone = (false, 2, 0, 8);
        assert_eq!(after(&[WARSHIP; 2], &[TRANSPORT; 2], order, now), gone);
        // One of two: it goes on, with room for four.
        let on = (true, 0, 4, 0);
        assert_eq!(after(&[TRANSPORT], &[TRANSPORT], order, now), on);
        // The last colony ship, with four units in the transport beside it.
        let mixed = [WARSHIP, TRANSPORT];
        assert_eq!(after(&mixed, &[COLONY], order, now), gone);
        assert!(after(&[COLONY], &[COLONY], order, now).0);
        // An escort alone changes nothing, and one with no order goes on.
        assert!(after(&[WARSHIP], &[WARSHIP], order, now).0);
        let stays = (true, 0, 0, 0);
        assert_eq!(after(&[WARSHIP], &[TRANSPORT], None, now), stays);
        assert_eq!(after(&[WARSHIP], &[TRANSPORT], order, past), stays);
        // With no ship left at all the units are saved the same way.
        assert_eq!(
            after(&[], &[TRANSPORT, WARSHIP], order, now),
            (false, 0, 0, 8)
        );
    }

    #[test]
    fn no_dice_are_kept_between_turns() {
        let mut s = GameState::new(5, &GalaxyConfig::default());
        assert!(s.dice.is_none());
        s.advance_turn();
        assert!(s.dice.is_none());
    }
}
