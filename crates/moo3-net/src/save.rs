//! Saved games as replays (plan 4.6): the start message and every turn's
//! orders. Because every machine runs the same deterministic turn, playing
//! the orders again from the start rebuilds the exact state, so a save is
//! small and needs no encoding of the state itself. The hash after each
//! turn is kept, so a load with another build or other rules stops at the
//! first turn that comes out different instead of going on wrong. Before it
//! stops, it tries that turn by the rules of the earlier builds the sim
//! still knows ([`PastRules`]).
//!
//! The host sends this to clients to resume a game, and to a machine that
//! desynced to repair it (`Resync`).
//!
//! A long game takes minutes to play again, so a save can also hold the
//! state before its last turn ([`SaveGame::store`]). It is a short cut and no
//! more: where it does not read or does not fit, the turns are played.

use crate::lobby::{get_start_game_of, put_start_game, StartGame};
use crate::message::Digest;
use crate::wire::{Reader, WireError, Writer};
use moo3_core::EmpireId;
use moo3_sim::{Command, CommandBuffer, GameState, Issuer, PastRules, TurnReport};

const MAGIC: &[u8; 8] = b"MOO3SAVE";
/// Version 2 added the events, victories and combat timer to the
/// settings; version 1 saves still load, with those at their defaults.
/// Version 3 added each empire's flag and colour; older saves leave them
/// to the game. Version 4 added the original's save a game was loaded
/// from (plan 7.5). Version 5 added each empire's race picks
/// (CUSTOMIZE); older saves have none. Version 6 added the specials
/// setting; older saves play Average, as they were made. Version 7 added
/// the turn timer; older saves have none. Version 8 added the Master's
/// notes the player has seen; older saves have seen none. Version 9 added
/// the combats per turn; older saves have START NEW GAME's default.
/// Version 10 added the order that says how a person takes part in a battle
/// (`Command::TakePart`), which older builds cannot read; older saves have
/// none, and their battles play as they did. Version 11 added the order
/// that names a planet (`Command::SetPlanetName`).
/// Version 12 added the bombardment phase's order (`Command::OrbitalAttack`)
/// and ground forces' names; an unnamed force's order is as it was.
/// Version 13 added the order for a task force put together by hand
/// (`Command::FormChosenTaskForce`). Version 14 added the order that
/// scraps single ships (`Command::ScrapShips`). That build also reads which
/// designs an original save marks obsolete, so an older save of a game
/// begun from an original one with such marks stops at its first turn as
/// "another build or other rules". Version 15 added the order to ignore a
/// law of the senate (`Command::IgnoreLaw`). That build also counts the
/// laws' years and who ignores them in the state's hash, so older saves
/// stop at their first turn the same way. Version 16 added the orders that
/// keep a governor's posts and pull down or mark buildings (104 to 106), the
/// one that names a star (122) and the one that dismisses a leader (123).
/// Version 17 added the order that sets the regional zoning (125). That build
/// also reads the policy from an original save, so an older save of a game
/// begun from one that is not Natural stops at its first turn. It rounds what
/// government areas give in the original's order and prices a loaded original
/// save's clean-up before its first turn too, so older saves can stop at a turn.
/// Version 18 added the orders for colony and outpost targets (126, 127).
/// Version 19 added the order that takes a design's ships out of the build
/// queues (128) and the one that forbids forced labour (129).
/// Later builds also count the goodwill of a given planet in the state's
/// hash, so older saves stop at their first turn as version 14's do.
/// A gift takes its `CRLarges` off the receiver since, so an older save in
/// which one was sent stops at that turn.
/// Version 20 added the orders given in the turn not ended yet
/// ([`SaveGame::waiting`]); older saves have none.
/// Version 21 added the host's time for the combat scheduler to the settings;
/// older saves have no limit.
/// Version 22 added the state before the last turn ([`SaveGame::stored`]);
/// older saves have none.
/// Version 23 added the network game's name ([`StartGame::game`]); older
/// saves have none.
/// Version 24 added the version the game is played by
/// ([`crate::Settings::edition`]); older saves are the original's.
pub(crate) const VERSION: u16 = 24;

/// The newest rules a save without a note of its own can have been played by: a
/// format's version, and how many entries [`PastRules::ALL`] had in the last
/// build that wrote it so. 22 ended with protocol 90 and 23 with 144. Saves of 24
/// tell it themselves since 2027-01-01; those of before have the client's id
/// whole ([`CLIENT`]), which tells them from one whose note is damaged. Saves
/// older than 22 hold no state to go on from, so every turn is played again.
const NEWEST: [(u16, u32); 3] = [(22, 57), (23, 93), (24, 106)];

/// What the client made its [`crate::build_id`] of until then.
const CLIENT: &str = "moo3-client 0.1.0";

/// Where in [`SaveGame::build`] the rules of the last turn are told: how many
/// entries [`PastRules::ALL`] had (`u32`), then 8 bytes that prove it
/// ([`SaveGame::note`]). Nothing ever read those bytes, and all older saves have
/// the same hash there, so the layout of a save is as it was.
const RULES_AT: usize = 20;

/// What the reason a save does not open says where a newer build wrote it, so that
/// the player can be told to update.
pub const NEWER: &str = "from a newer version of the game";

/// A game as its start and its orders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveGame {
    /// The build and rules it was played with ([`crate::build_id`],
    /// [`crate::data_id`]). The end of `build` tells the rules of the last turn
    /// played ([`Self::record`]), in saves written since 2027-01-01.
    pub build: Digest,
    pub data: Digest,
    pub start: StartGame,
    /// For a game loaded from one of the original's saves, that save's
    /// bytes: the game starts from it ([`GameState::from_original`])
    /// rather than from a new galaxy.
    pub original: Option<Vec<u8>>,
    /// Each turn played: its orders and the full state hash after it.
    pub turns: Vec<SavedTurn>,
    /// The Master's notes, as the original's `MASTERSV` keeps them: each
    /// note's number and whether this machine's player has seen it. They
    /// change nothing in the game.
    pub notes: Vec<(u32, bool)>,
    /// The orders the player had given in the turn after the last one played
    /// when the game was saved, as END TURN would have sent them. Its issuer
    /// is whose game was saved: in a network game a machine knows no other
    /// player's orders before the turn. [`Self::replay`] leaves them be.
    pub waiting: Option<CommandBuffer>,
    /// The state after one of the turns, to go on from it ([`Self::store`]).
    pub stored: Option<Stored>,
}

/// A state on the way through a save's turns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// How many of the save's turns led to it.
    pub played: u32,
    /// [`GameState::to_snapshot`].
    pub state: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTurn {
    pub orders: Vec<CommandBuffer>,
    pub hash: u64,
}

/// The last turn of a save: the state before it, and its report.
#[derive(Debug, Clone)]
pub struct LastTurn {
    pub before: GameState,
    pub report: moo3_sim::TurnReport,
}

/// Why a save did not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    Wire(WireError),
    /// Turn `turn` gave another hash than the one saved, by today's rules
    /// and by every one of [`PastRules::ALL`]: a build older than those,
    /// other rule files, or a damaged save. `got` is by today's rules.
    Diverged {
        turn: u32,
        saved: u64,
        got: u64,
    },
}

impl LoadError {
    /// The turn that came out different; `None` for a save that cannot be read.
    fn turn(&self) -> Option<u32> {
        match self {
            LoadError::Wire(_) => None,
            LoadError::Diverged { turn, .. } => Some(*turn),
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Wire(e) => write!(f, "bad save: {e}"),
            LoadError::Diverged { turn, saved, got } => write!(
                f,
                "turn {turn} came out {got:016x}, the save says {saved:016x}: another build or other rules"
            ),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<WireError> for LoadError {
    fn from(e: WireError) -> Self {
        LoadError::Wire(e)
    }
}

/// A saved turn played again, and the rules it came out by.
struct Played {
    before: GameState,
    state: GameState,
    report: TurnReport,
    by: PastRules,
}

/// Today's rules and those of every earlier build, the newest first.
fn all_rules() -> impl Iterator<Item = PastRules> {
    std::iter::once(PastRules::default()).chain(PastRules::ALL)
}

/// The order to try rules in: `first`, then the others, the newest first.
fn after(first: PastRules) -> Vec<PastRules> {
    let others = all_rules().filter(|r| *r != first);
    std::iter::once(first).chain(others).collect()
}

/// The order to try rules in on a turn played by `newest` or older ones: those
/// first, and the newer ones after them.
fn from(newest: PastRules) -> Vec<PastRules> {
    let mut all: Vec<_> = all_rules().collect();
    let at = all.iter().position(|r| *r == newest);
    all.rotate_left(at.unwrap_or(0));
    all
}

/// `order` without the rules that can only play a turn from `before` as some
/// before them do ([`PastRules::in_a_turn`]).
fn distinct(before: &GameState, order: &[PastRules]) -> Vec<PastRules> {
    let mut tried = Vec::new();
    let mut new = |r: &PastRules| {
        let same = r.in_a_turn(before.edition);
        let new = !tried.contains(&same);
        tried.push(same);
        new
    };
    order.iter().copied().filter(|r| new(r)).collect()
}

/// How many rules a turn is tried by at once: each holds a whole state.
const AT_ONCE: usize = 2;

/// The first of `all` that `works` gives something for, as if they were tried one
/// after another. They are tried on threads of their own, a few at once.
fn first_that<T: Send>(
    all: &[PastRules],
    works: impl Fn(PastRules) -> Option<T> + Sync,
) -> Option<T> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let threads = threads.min(AT_ONCE).min(all.len());
    if threads < 2 {
        return all.iter().find_map(|&by| works(by));
    }
    let next = AtomicUsize::new(0);
    // The place of the first that works, of those tried so far.
    let found = AtomicUsize::new(usize::MAX);
    let run = || {
        let mut best = None;
        loop {
            let i = next.fetch_add(1, Ordering::SeqCst);
            // The places go up, so all before the one found are tried or being
            // tried.
            if i >= all.len() || i > found.load(Ordering::SeqCst) {
                return best;
            }
            if let Some(t) = works(all[i]) {
                found.fetch_min(i, Ordering::SeqCst);
                best = best.or(Some((i, t)));
            }
        }
    };
    let done: Vec<_> = std::thread::scope(|s| {
        let running: Vec<_> = (0..threads).map(|_| s.spawn(run)).collect();
        let joined = running.into_iter().map(std::thread::ScopedJoinHandle::join);
        joined
            .map(|r| r.unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    let works = done.into_iter().flatten();
    works.min_by_key(|(i, _)| *i).map(|(_, t)| t)
}

/// Plays `turn` from the state `before` it by the first rules of `order` or, if
/// it does not come out as saved, by the next that do. The state comes back with
/// the error.
fn play_turn(
    before: GameState,
    turn: &SavedTurn,
    order: &[PastRules],
) -> Result<Played, Box<(GameState, LoadError)>> {
    let of_turn = |r: PastRules| r.in_a_turn(before.edition);
    let today = of_turn(PastRules::default());
    // What it comes to by today's rules.
    let now = std::sync::Mutex::new((before.turn, 0));
    let as_saved = |by| {
        let mut state = before.clone();
        let report = state.advance_by(&turn.orders, by);
        if of_turn(by) == today {
            *now.lock().unwrap_or_else(|e| e.into_inner()) = (report.turn, report.hash.full);
        }
        (report.hash.full == turn.hash).then_some((state, report, by))
    };
    // Nearly always the one: alone, as no other is then played for nothing.
    let found = order.first().and_then(|&first| as_saved(first));
    let found = found.or_else(|| {
        let order = distinct(&before, order);
        first_that(order.get(1..)?, as_saved)
    });
    if let Some((state, report, by)) = found {
        return Ok(Played {
            before,
            state,
            report,
            by,
        });
    }
    let (number, got) = now.into_inner().unwrap_or_else(|e| e.into_inner());
    let stopped = LoadError::Diverged {
        turn: number,
        saved: turn.hash,
        got,
    };
    Err(Box::new((before, stopped)))
}

/// Plays `turn` once more after no rules gave it from `tried`, the state that
/// the turn before it, `earlier`, led to from `start`. The hash leaves out what
/// is worked out from the rest of the state, as what an empire's leaders do is
/// ([`moo3_sim::Empire::leader_effects`]). So `earlier` can come out right by
/// rules it was not played by and still lead to another state, which shows only
/// here: each state that other rules lead to is played on from too.
fn play_two(
    start: &GameState,
    earlier: &SavedTurn,
    tried: GameState,
    turn: &SavedTurn,
) -> Option<Played> {
    let mut seen = vec![tried];
    for by in all_rules() {
        let mut state = start.clone();
        let report = state.advance_by(&earlier.orders, by);
        if report.hash.full != earlier.hash || seen.contains(&state) {
            continue;
        }
        match play_turn(state, turn, &after(by)) {
            Ok(played) => return Some(played),
            Err(failed) => seen.push(failed.0),
        }
    }
    None
}

impl SaveGame {
    pub fn new(build: Digest, data: Digest, start: StartGame) -> Self {
        Self {
            build,
            data,
            start,
            original: None,
            turns: Vec::new(),
            notes: Vec::new(),
            waiting: None,
            stored: None,
        }
    }

    /// Record a turn just played: its orders and the hash it ended with.
    /// Nothing waits any more, and no state is stored for it yet. The save tells
    /// that it was played by today's rules, for a later build to try those first.
    pub fn record(&mut self, orders: &[CommandBuffer], hash: u64) {
        self.turns.push(SavedTurn {
            orders: orders.to_vec(),
            hash,
        });
        self.waiting = None;
        self.stored = None;
        let note = self.note(PastRules::ALL.len() as u32);
        self.build[RULES_AT..].copy_from_slice(&note);
    }

    /// What tells that the last turn was played by the newest rules of a build
    /// with `known` entries in [`PastRules::ALL`]. It holds for that turn alone,
    /// so a damaged note, or one left from another turn, tells nothing: by the
    /// wrong rules a turn can come out right and lead to another state.
    fn note(&self, known: u32) -> [u8; 12] {
        let known = known.to_le_bytes();
        let mut h = crate::sha256::Sha256::new();
        h.update(b"rules of the last turn");
        h.update(&known);
        h.update(&(self.turns.len() as u64).to_le_bytes());
        h.update(&self.turns.last().map_or(0, |t| t.hash).to_le_bytes());
        let mut note = [0; 12];
        note[..4].copy_from_slice(&known);
        note[4..].copy_from_slice(&h.finish()[..8]);
        note
    }

    /// Keeps `before`, the state before the last turn, so that loading plays
    /// that turn alone. Returns whether it did: not where `before` is not that
    /// state, nor for a game of one turn, which is as quick from its start.
    pub fn store(&mut self, before: &GameState) -> bool {
        let played = self.turns.len().saturating_sub(1);
        let hash = played.checked_sub(1).map(|last| self.turns[last].hash);
        if hash != Some(before.state_hash().full) {
            return false;
        }
        self.stored = before.to_snapshot().ok().map(|state| Stored {
            played: played as u32,
            state,
        });
        self.stored.is_some()
    }

    /// The stored state and how many turns led to it, where there is one this
    /// build can read and it is the one the turns led to. `first` has the
    /// game's rules.
    fn stored_state(&self, first: &GameState) -> Option<(GameState, usize)> {
        let stored = self.stored.as_ref()?;
        let played = stored.played as usize;
        let hash = self.turns.get(played.checked_sub(1)?)?.hash;
        let state = GameState::from_snapshot(&stored.state, first).ok()?;
        (state.state_hash().full == hash).then_some((state, played))
    }

    /// How many entries [`PastRules::ALL`] had in the build that played the last
    /// turn, where the save tells.
    fn noted(&self) -> Option<u32> {
        let note = &self.build[RULES_AT..];
        let known = note[..4].try_into().map_or(0, u32::from_le_bytes);
        (*note == self.note(known)).then_some(known)
    }

    /// Whether the last turn was played by a build with more rules than this one
    /// knows. Such a save may still open: the newer rules need not have
    /// changed that turn.
    pub fn is_newer(&self) -> bool {
        let known = self.noted().filter(|_| !self.turns.is_empty());
        known.is_some_and(|n| n as usize > PastRules::ALL.len())
    }

    /// The newest rules the last turn can have been played by, where the save
    /// tells, else today's: the ones to try first.
    fn last_rules(&self) -> PastRules {
        let Some(known) = self.noted() else {
            return PastRules::default();
        };
        // Every rule changed since put one entry in front.
        let since = PastRules::ALL.len().checked_sub(known as usize);
        let at = since.and_then(|n| n.checked_sub(1));
        at.and_then(|i| PastRules::ALL.get(i).copied())
            .unwrap_or_default()
    }

    /// The empire whose player saved the game, where the save tells.
    pub fn saved_by(&self) -> Option<EmpireId> {
        match self.waiting.as_ref()?.issuer {
            Issuer::Empire(e) => Some(e),
            Issuer::System => None,
        }
    }

    /// The save as the player of `empire` gets it: the waiting orders are
    /// secret until the turn, so only their own player has them. Those that
    /// follow the computer's ([`Command::ShareTurn`]) are for the game of one
    /// player alone.
    pub fn for_empire(&self, empire: EmpireId) -> SaveGame {
        let mut save = self.clone();
        let shared = |c: &Command| matches!(c, Command::ShareTurn { .. });
        if self.saved_by() != Some(empire) {
            save.waiting = None;
        } else if let Some(b) = &mut save.waiting {
            if b.commands.iter().any(shared) {
                b.commands.clear();
            }
        }
        save
    }

    /// The waiting orders as the turn takes them: a [`Command::ShareTurn`]
    /// ahead of them is the system's.
    pub fn waiting_buffers(&self) -> Vec<CommandBuffer> {
        let Some(b) = &self.waiting else {
            return Vec::new();
        };
        let shared = |c: &Command| matches!(c, Command::ShareTurn { .. });
        let (system, own) = b.commands.iter().cloned().partition(shared);
        let buffer = |issuer, commands| CommandBuffer {
            issuer,
            turn: b.turn,
            commands,
        };
        let mut all = vec![buffer(Issuer::System, system), buffer(b.issuer, own)];
        all.retain(|b| b.issuer != Issuer::System || !b.commands.is_empty());
        all
    }

    /// Rebuild the game: `build` turns the start message into the first
    /// state (the caller loads the rules from its install), then the saved
    /// turns are played again, those after the stored state or else all of
    /// them, and their hashes checked.
    pub fn replay(
        &self,
        build: impl FnOnce(&StartGame) -> GameState,
    ) -> Result<GameState, LoadError> {
        self.replay_to_last(build).map(|(state, _)| state)
    }

    /// [`Self::replay`], and the last turn played: the state before it and
    /// what it did, for the reports a loaded game opens with.
    pub fn replay_to_last(
        &self,
        build: impl FnOnce(&StartGame) -> GameState,
    ) -> Result<(GameState, Option<LastTurn>), LoadError> {
        self.replay_told(build(&self.start), &|_, _| {})
    }

    /// [`Self::replay_to_last`] from the `first` state. `told` hears how many
    /// turns are played and how many there are to play, before each one.
    fn replay_told(
        &self,
        first: GameState,
        told: &dyn Fn(usize, usize),
    ) -> Result<(GameState, Option<LastTurn>), LoadError> {
        if let Some((state, played)) = self.stored_state(&first) {
            if let Ok(done) =
                Self::play(state, &self.turns[played..], from(self.last_rules()), told)
            {
                return Ok(done);
            }
        }
        Self::play(first, &self.turns, after(PastRules::default()), told)
    }

    /// Plays `turns` again from the state before them, the first by the rules
    /// of `order`. Each after it is tried by those the turn before came out by
    /// first, as it was mostly played by the same build.
    fn play(
        mut state: GameState,
        turns: &[SavedTurn],
        mut order: Vec<PastRules>,
        told: &dyn Fn(usize, usize),
    ) -> Result<(GameState, Option<LastTurn>), LoadError> {
        let mut last: Option<LastTurn> = None;
        for (i, t) in turns.iter().enumerate() {
            told(i, turns.len());
            let played = match play_turn(state, t, &order) {
                Ok(played) => played,
                Err(failed) => {
                    let (state, stopped) = *failed;
                    last.as_ref()
                        .and_then(|l| play_two(&l.before, &turns[i - 1], state, t))
                        .ok_or(stopped)?
                }
            };
            if order.first() != Some(&played.by) || i == 0 {
                order = after(played.by);
            }
            state = played.state;
            last = Some(LastTurn {
                before: played.before,
                report: played.report,
            });
        }
        Ok((state, last))
    }

    /// [`Self::replay_to_last`] from what `start` makes: the first state as
    /// today's build makes it or, for a game begun on an earlier build, as
    /// that build did. Builds differ in it too: in how a galaxy is made, in
    /// what they read of one of the original's saves, and in the orders the
    /// player's own AI gives as the first turn opens. `told` hears
    /// how many turns are played and how many there are to play, before each
    /// one.
    pub fn replay_started(
        &self,
        start: impl Fn(PastRules) -> Result<GameState, String>,
        told: &dyn Fn(usize, usize),
    ) -> Result<(GameState, Option<LastTurn>), String> {
        let first = start(PastRules::default())?;
        if let Some((state, played)) = self.stored_state(&first) {
            if let Ok(done) =
                Self::play(state, &self.turns[played..], from(self.last_rules()), told)
            {
                return Ok(done);
            }
        }
        if self.turns.is_empty() {
            return Ok((first, None));
        }
        let mut stopped = None;
        // The states a first turn that came out right led to. Many builds
        // share them, and each is played on from only once.
        let opened = std::cell::RefCell::new(Vec::new());
        let mut from = |first: &GameState, past: PastRules| {
            let on = self.play_from(first, past, &mut opened.borrow_mut(), told)?;
            match on {
                Ok(played) => return Some(played),
                Err(e) if stopped.as_ref().and_then(LoadError::turn) < e.turn() => {
                    stopped = Some(e);
                }
                Err(_) => {}
            }
            None
        };
        // Most games were begun and first played by one build, so each start is
        // tried with its own build's rules, the newest first.
        if let Some(played) = from(&first, PastRules::default()) {
            return Ok(played);
        }
        let mut starts = vec![first];
        for past in PastRules::ALL {
            let first = start(past)?;
            if let Some(played) = from(&first, past) {
                return Ok(played);
            }
            // Many builds begin a game alike.
            if !starts.contains(&first) {
                starts.push(first);
            }
        }
        // The rest were saved before their first turn, which another build
        // played: no start's own rules gave it.
        let begun = !opened.borrow().is_empty();
        for first in starts.iter().filter(|_| !begun) {
            for past in std::iter::once(PastRules::default()).chain(PastRules::ALL) {
                if let Some(played) = from(first, past) {
                    return Ok(played);
                }
            }
        }
        // The attempt that went furthest tells where the save really stops.
        Err(stopped.map_or_else(String::new, |e| e.to_string()))
    }

    /// [`Self::replay_started`] for a player who waits. Trying every earlier
    /// build's rules on a save of a newer build ([`Self::is_newer`]) takes many
    /// minutes late in a game, nearly always for nothing. So of such a save the
    /// last turn alone is played, from the state before it and by today's
    /// rules. Where it does not come out as saved, or this build cannot read that
    /// state, the error says [`NEWER`].
    pub fn open(
        &self,
        start: impl Fn(PastRules) -> Result<GameState, String>,
        told: &dyn Fn(usize, usize),
    ) -> Result<(GameState, Option<LastTurn>), String> {
        if !self.is_newer() {
            return self.replay_started(start, told);
        }
        let first = start(PastRules::default())?;
        let before = match self.turns.len() {
            1 => Some((first, 0)),
            _ => self.stored_state(&first),
        };
        let (Some((before, played)), Some((turn, earlier))) = (before, self.turns.split_last())
        else {
            return Err(format!("{NEWER}: its stored state cannot be read"));
        };
        if played != earlier.len() {
            return Err(format!("{NEWER}: its stored state is of another turn"));
        }
        told(0, 1);
        let played = play_turn(before, turn, &[PastRules::default()]);
        let played = played.map_err(|failed| format!("{NEWER}: {}", failed.1))?;
        let last = LastTurn {
            before: played.before,
            report: played.report,
        };
        Ok((played.state, Some(last)))
    }

    /// Plays every turn from `first`, the first one by the rules `past` alone.
    /// `None` if that leads to a state in `opened`, which was played on from
    /// already.
    fn play_from(
        &self,
        first: &GameState,
        past: PastRules,
        opened: &mut Vec<GameState>,
        told: &dyn Fn(usize, usize),
    ) -> Option<Result<(GameState, Option<LastTurn>), LoadError>> {
        let (turn, rest) = self.turns.split_first()?;
        told(0, self.turns.len());
        let mut state = first.clone();
        let report = state.advance_by(&turn.orders, past);
        if report.hash.full != turn.hash {
            return Some(Err(LoadError::Diverged {
                turn: report.turn,
                saved: turn.hash,
                got: report.hash.full,
            }));
        }
        if opened.contains(&state) {
            return None;
        }
        opened.push(state.clone());
        let played = Self::play(state, rest, after(past), &|n, of| told(n + 1, of + 1));
        let before = first.clone();
        Some(played.map(|(s, last)| (s, last.or(Some(LastTurn { before, report })))))
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.raw(MAGIC);
        w.u16(VERSION);
        w.raw(&self.build);
        w.raw(&self.data);
        put_start_game(&mut w, &self.start);
        match &self.original {
            Some(b) => {
                w.u8(1);
                w.bytes(b);
            }
            None => w.u8(0),
        }
        w.u32(self.turns.len() as u32);
        for t in &self.turns {
            w.u64(t.hash);
            w.u32(t.orders.len() as u32);
            for b in &t.orders {
                w.bytes(&b.encode());
            }
        }
        w.u32(self.notes.len() as u32);
        for &(number, seen) in &self.notes {
            w.u32(number);
            w.u8(u8::from(seen));
        }
        match &self.waiting {
            Some(b) => {
                w.u8(1);
                w.bytes(&b.encode());
            }
            None => w.u8(0),
        }
        match &self.stored {
            Some(s) => {
                w.u8(1);
                w.u32(s.played);
                w.bytes(&s.state);
            }
            None => w.u8(0),
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut r = Reader::new(bytes);
        if r.take(8)? != MAGIC {
            return Err(r.err("not a saved game"));
        }
        let version = r.u16()?;
        if version > VERSION {
            return Err(r.err(format!("save version {version} is {NEWER}")));
        }
        if version == 0 {
            return Err(r.err(format!("save version {version} is not supported")));
        }
        let build = r.array32()?;
        let data = r.array32()?;
        let start = get_start_game_of(&mut r, version)?;
        let original = match version >= 4 {
            true if r.u8()? != 0 => Some(r.bytes()?.to_vec()),
            _ => None,
        };
        let n = r.count(8 + 4)?;
        let mut turns = Vec::with_capacity(n);
        // The first orders this build does not know. The turns after them are
        // gone through all the same, as the note of the rules needs the last.
        let mut unknown = None;
        for _ in 0..n {
            let hash = r.u64()?;
            let m = r.count(4)?;
            let mut orders = Vec::with_capacity(m);
            for _ in 0..m {
                let b = r.bytes()?;
                match CommandBuffer::decode(b) {
                    Ok(b) => orders.push(b),
                    Err(e) => unknown = unknown.or_else(|| Some(r.err(format!("orders: {e}")))),
                }
            }
            turns.push(SavedTurn { orders, hash });
        }
        let mut save = Self::new(build, data, start);
        save.original = original;
        save.turns = turns;
        // Why orders cannot be read: a newer build may have more kinds of them.
        let newer = save.is_newer();
        let why = |mut e: WireError| {
            if newer {
                e.message = format!("{NEWER}: {}", e.message);
            }
            e
        };
        if let Some(e) = unknown {
            return Err(why(e));
        }
        let mut notes = Vec::new();
        if version >= 8 {
            let n = r.count(4 + 1)?;
            for _ in 0..n {
                notes.push((r.u32()?, r.u8()? != 0));
            }
        }
        let waiting = match version >= 20 {
            true if r.u8()? != 0 => {
                let b = r.bytes()?;
                let b = CommandBuffer::decode(b);
                Some(b.map_err(|e| why(r.err(format!("orders: {e}"))))?)
            }
            _ => None,
        };
        let stored = match version >= 22 {
            true if r.u8()? != 0 => Some(Stored {
                played: r.u32()?,
                state: r.bytes()?.to_vec(),
            }),
            _ => None,
        };
        r.end()?;
        save.notes = notes;
        save.waiting = waiting;
        save.stored = stored;
        // Put into the save, and not kept beside it, so that whoever is sent it
        // tries the rules in the same order.
        let unnoted = version < 24 || save.build == crate::build_id(CLIENT);
        let newest = NEWEST.iter().find(|n| unnoted && n.0 == version);
        if let (false, Some(&(_, known))) = (save.turns.is_empty(), newest) {
            let note = save.note(known);
            save.build[RULES_AT..].copy_from_slice(&note);
        }
        Ok(save)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby::Settings;
    use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, StartPreference};

    fn start() -> StartGame {
        StartGame {
            game: String::new(),
            settings: Settings {
                galaxy: String::new(),
                lanes: None,
                stars: Some(20),
                difficulty: 2,
                events: Settings::EVENTS,
                victories: Settings::VICTORIES,
                combat_timer: Settings::COMBAT_TIMER,
                specials: Settings::SPECIALS,
                turn_timer: Settings::TURN_TIMER,
                combats: Settings::COMBATS,
                scheduler: None,
                edition: moo3_sim::Edition::Original,
            },
            seed: 5,
            empires: (0..2)
                .map(|i| EmpireSetup {
                    name: format!("E{i}"),
                    controller: Controller::Human,
                    start: StartPreference::Either,
                    race: 0,
                    // One picked flag and colour, one left to the game.
                    banner: moo3_sim::empire::Banner {
                        flag: (i == 0).then_some(7),
                        colour: (i == 0).then_some(31),
                    },
                    picks: None,
                })
                .collect(),
            people: vec![(0, 0, "host".into()), (1, 1, "guest".into())],
        }
    }

    fn build(s: &StartGame) -> GameState {
        let mut c = GalaxyConfig::default();
        c.star_count = s.settings.stars.unwrap_or(c.star_count);
        GameState::with_empires(s.seed, &c, &s.empires)
    }

    #[test]
    fn the_original_save_goes_with_the_game() {
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        save.original = Some(vec![9, 8, 7]);
        save.record(&[], 42);
        save.notes = vec![(1, true), (2, false)];
        let back = SaveGame::decode(&save.encode()).unwrap();
        assert_eq!(back, save);
    }

    #[test]
    fn orders_waiting_for_the_turn_are_kept() {
        let mut state = build(&start());
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        let r = state.advance(&[]);
        save.record(&[], r.hash.full);
        assert_eq!(save.saved_by(), None);
        let without = save.encode();
        let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(2)), state.turn);
        b.push(Command::SetName {
            name: "Waiting".into(),
        });
        save.waiting = Some(b.clone());
        let back = SaveGame::decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        assert_eq!(back.saved_by(), Some(EmpireId(2)));
        // They are not played: the game is where it was saved.
        let loaded = back.replay(build).unwrap();
        assert_eq!(loaded.state_hash(), state.state_hash());
        // Only their own player is given them.
        assert_eq!(back.for_empire(EmpireId(2)), save);
        assert_eq!(back.for_empire(EmpireId(1)).waiting, None);
        assert_eq!(back.for_empire(EmpireId(1)).turns, save.turns);
        // The turn played, nothing waits.
        let r = state.advance(std::slice::from_ref(&b));
        save.record(&[b], r.hash.full);
        assert_eq!(save.waiting, None);
        // Version 19 was the same but for these, the stored state, the game's
        // name, and the scheduler's time and the version played, the last of the
        // settings.
        let mut old = without[..without.len() - 2].to_vec();
        let mut settings = Writer::default();
        crate::lobby::put_settings(&mut settings, &start().settings);
        let at = 8 + 2 + 32 + 32;
        let (mut full, mut nameless) = (Writer::default(), Writer::default());
        crate::lobby::put_start_game(&mut full, &start());
        crate::lobby::put_start_game_of(&mut nameless, &start(), true, true);
        old.splice(at..at + full.0.len(), nameless.0);
        let end = at + settings.0.len();
        old.drain(end - 2..end);
        old[8..10].copy_from_slice(&19u16.to_le_bytes());
        let old = SaveGame::decode(&old).unwrap();
        assert_eq!((old.waiting, old.turns.len()), (None, 1));
    }

    /// A save of a 1.3 game is one of 1.3, by its turns and by its stored
    /// state; its turns do not come out by the original's rules.
    #[test]
    fn a_save_keeps_the_version_played() {
        use moo3_sim::Edition;
        let by = |s: &StartGame| {
            let config = GalaxyConfig {
                star_count: 20,
                edition: s.settings.edition,
                ..GalaxyConfig::default()
            };
            GameState::with_empires(s.seed, &config, &s.empires)
        };
        let mut start = start();
        start.settings.edition = Edition::V1_3;
        let mut state = by(&start);
        let mut save = SaveGame::new([1; 32], [2; 32], start);
        let mut before = state.clone();
        for _ in 0..3 {
            before = state.clone();
            save.record(&[], state.advance(&[]).hash.full);
        }
        for stored in [false, true] {
            assert!(!stored || save.store(&before));
            let back = SaveGame::decode(&save.encode()).unwrap();
            assert_eq!(back.start.settings.edition, Edition::V1_3);
            let loaded = back.replay(by).unwrap();
            assert_eq!((loaded.edition, &loaded), (Edition::V1_3, &state));
        }
        save.start.settings.edition = Edition::Original;
        save.stored = None;
        assert!(save.replay(by).is_err());
    }

    #[test]
    fn a_save_tells_the_rules_of_its_last_turn() {
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        assert_eq!(save.last_rules(), PastRules::default(), "it tells none");
        save.record(&[], 7);
        assert_eq!(save.last_rules(), PastRules::default());
        let told = |save: &SaveGame, known: usize| {
            let mut save = save.clone();
            let note = save.note(known as u32);
            save.build[20..].copy_from_slice(&note);
            SaveGame::decode(&save.encode()).unwrap().last_rules()
        };
        // As after later builds put one and three entries in front.
        let n = PastRules::ALL.len();
        assert_eq!(told(&save, n - 1), PastRules::ALL[0]);
        assert_eq!(told(&save, n - 3), PastRules::ALL[2]);
        assert_eq!(told(&save, 0), PastRules::ALL[n - 1]);
        assert_eq!(told(&save, n + 4), PastRules::default(), "a later build's");
        // A damaged note, or one of another turn, tells nothing.
        for at in 20..32 {
            let mut save = save.clone();
            let note = save.note(n as u32 - 1);
            save.build[20..].copy_from_slice(&note);
            assert_eq!(save.last_rules(), PastRules::ALL[0]);
            save.build[at] ^= 1;
            assert_eq!(save.last_rules(), PastRules::default(), "byte {at}");
        }
        let note = save.note(n as u32 - 1);
        save.build[20..].copy_from_slice(&note);
        save.turns[0].hash = 9;
        assert_eq!(save.last_rules(), PastRules::default());
        // The next turn is this build's again.
        save.record(&[], 8);
        assert_eq!(save.last_rules(), PastRules::default());
        assert_eq!(save.build[..20], [1; 20]);
    }

    /// Three turns with the state before the last, whose note is of a build with
    /// `more` rules than this one.
    fn played_by(more: i64) -> (SaveGame, GameState) {
        let mut state = build(&start());
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        let mut before = state.clone();
        for _ in 0..3 {
            before = state.clone();
            save.record(&[], state.advance(&[]).hash.full);
        }
        assert!(save.store(&before));
        noted_by(&mut save, more);
        (save, state)
    }

    fn noted_by(save: &mut SaveGame, more: i64) {
        let known = PastRules::ALL.len() as i64 + more;
        let note = save.note(u32::try_from(known).unwrap());
        save.build[RULES_AT..].copy_from_slice(&note);
    }

    /// [`SaveGame::open`], and how many first states it made.
    fn opened(save: &SaveGame) -> (Result<GameState, String>, usize) {
        let made = std::cell::Cell::new(0);
        let start = |past| {
            made.set(made.get() + 1);
            let mut config = GalaxyConfig::default();
            config.star_count = save.start.settings.stars.unwrap_or(config.star_count);
            Ok(GameState::with_empires_by(
                save.start.seed,
                &config,
                &save.start.empires,
                past,
            ))
        };
        let played = save.open(start, &|_, _| {});
        (played.map(|(state, _)| state), made.get())
    }

    /// A newer build's rules need not have changed the turn.
    #[test]
    fn a_newer_builds_save_that_fits_opens() {
        for more in [1, 2, 50] {
            let (save, state) = played_by(more);
            assert!(save.is_newer());
            let save = SaveGame::decode(&save.encode()).unwrap();
            assert_eq!(opened(&save), (Ok(state), 1), "{more} more");
        }
        // One of a single turn keeps no state: it is played from the start.
        let mut state = build(&start());
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        save.record(&[], state.advance(&[]).hash.full);
        noted_by(&mut save, 1);
        assert_eq!(opened(&save), (Ok(state), 1));
    }

    #[test]
    fn a_newer_builds_save_that_does_not_fit_is_refused_at_once() {
        let refused = |save: &SaveGame| {
            let (played, made) = opened(save);
            let why = played.unwrap_err();
            assert!(why.contains(NEWER), "{why}");
            assert_eq!(made, 1, "no older build's start is tried");
        };
        let (mut save, _) = played_by(1);
        save.turns[2].hash ^= 1;
        noted_by(&mut save, 1);
        refused(&save);
        // One that keeps no state this build can read, from a new layout.
        let (mut save, _) = played_by(1);
        save.stored.as_mut().unwrap().state.truncate(40);
        refused(&save);
        save.stored = None;
        refused(&save);
    }

    /// Only a whole note of more rules than this build has changes how a save
    /// opens.
    #[test]
    fn other_saves_are_tried_by_every_rule_as_before() {
        // A turn that no rules give, for every rule to be tried.
        let tried = |save: &SaveGame| {
            assert!(!save.is_newer());
            let save = &SaveGame {
                stored: None,
                ..save.clone()
            };
            let (played, made) = opened(save);
            let why = played.unwrap_err();
            assert!(!why.contains(NEWER), "{why}");
            assert_eq!(made, 1 + PastRules::ALL.len());
        };
        // Also a number that a build of a branch had and another rule got since.
        for more in [0, -1] {
            let (mut save, _) = played_by(more);
            save.turns[0].hash ^= 1;
            tried(&save);
        }
        let (mut save, state) = played_by(1);
        save.build[RULES_AT + 7] ^= 1;
        assert_eq!(opened(&save).0, Ok(state), "a damaged note");
        save.turns[0].hash ^= 1;
        tried(&save);
        // None, and one before its first turn.
        save.build = [1; 32];
        tried(&save);
        assert!(!SaveGame::new([1; 32], [2; 32], start()).is_newer());
    }

    /// A newer build's file this one cannot read says so too.
    #[test]
    fn a_newer_builds_format_or_orders_are_told() {
        let (save, _) = played_by(0);
        let mut bytes = save.encode();
        bytes[8..10].copy_from_slice(&(VERSION + 1).to_le_bytes());
        let why = SaveGame::decode(&bytes).unwrap_err().to_string();
        assert!(why.contains(NEWER), "{why}");
        bytes[8..10].copy_from_slice(&[0, 0]);
        let why = SaveGame::decode(&bytes).unwrap_err().to_string();
        assert!(!why.contains(NEWER), "{why}");

        // An order of a kind this build does not have, in a turn and waiting.
        let mut orders = CommandBuffer::new(Issuer::Empire(EmpireId(0)), 1);
        orders.push(Command::Resign);
        let whole = orders.encode();
        let mut unknown = whole.clone();
        let differs = (0..whole.len()).rev().find(|&i| {
            unknown[i] = 0xff;
            let fails = CommandBuffer::decode(&unknown).is_err();
            unknown[i] = if fails { 0xff } else { whole[i] };
            fails
        });
        assert!(differs.is_some());
        for (more, waiting) in [(1, false), (1, true), (0, false), (0, true)] {
            let (mut save, _) = played_by(more);
            if waiting {
                save.waiting = Some(orders.clone());
            } else {
                save.turns[1].orders = vec![orders.clone()];
            }
            let mut bytes = save.encode();
            assert!(SaveGame::decode(&bytes).is_ok());
            let places = bytes.windows(whole.len()).position(|w| w == whole);
            let at = places.unwrap();
            bytes[at..at + whole.len()].copy_from_slice(&unknown);
            let why = SaveGame::decode(&bytes).unwrap_err().to_string();
            assert!(why.contains("orders"), "{why}");
            assert_eq!(why.contains(NEWER), more > 0, "{why}");
        }
    }

    /// A save of an earlier format cannot have been played by rules newer than it.
    #[test]
    fn an_earlier_format_tells_how_new_the_rules_can_be() {
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        save.record(&[], 7);
        let read = |build: Digest, version: u16| {
            let mut save = save.clone();
            save.build = build;
            let mut bytes = save.encode();
            bytes[8..10].copy_from_slice(&version.to_le_bytes());
            SaveGame::decode(&bytes).unwrap()
        };
        let rules = |known: usize| {
            let past = PastRules::ALL.len().checked_sub(known + 1);
            past.map_or_else(PastRules::default, |i| PastRules::ALL[i])
        };
        // Version 24 adds one byte to the settings, so 23 is not read from here.
        let client = crate::build_id(CLIENT);
        assert_eq!(read(client, 24).last_rules(), rules(106));
        assert_eq!(read([1; 32], 24).last_rules(), PastRules::default());
        // As the host sends it on.
        let sent = SaveGame::decode(&read(client, 24).encode()).unwrap();
        assert_eq!(sent.last_rules(), rules(106));
        assert!(rules(93).transports_by_own_star && !rules(93).ships_as_listed);
        // The newest kept save without a note is by the last build that wrote
        // none. While that is this protocol's, the count is today's.
        let name = format!("tests/saves/rules-{}.moo3save", crate::PROTOCOL);
        let kept = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
        let kept = std::fs::read(kept).expect("this protocol's kept save");
        let noted = kept[30..42] != [1; 12];
        let count = NEWEST[2].1 as usize;
        assert!(count == PastRules::ALL.len() || noted, "count {count}");
    }

    /// The rules tried side by side give what one after another would: the first
    /// that fits, however long it takes, and none twice.
    #[test]
    fn rules_tried_at_once_give_the_first_that_fits() {
        let all = PastRules::ALL;
        let place = |by: PastRules| all.iter().position(|r| *r == by).unwrap();
        for fits in [vec![0], vec![5, 6, 7], vec![all.len() - 1], vec![]] {
            let got = first_that(&all, |by| {
                let i = place(by);
                if Some(&i) == fits.first() {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                fits.contains(&i).then_some(i)
            });
            assert_eq!(got.as_ref(), fits.first());
        }
        let state = build(&start());
        let rest = distinct(&state, &after(PastRules::default()))[1..].to_vec();
        // Rules of 1.3 alone are none to a game of the original's.
        let trades = all.iter().find(|p| p.trades_unweighed).unwrap();
        assert!(!rest.contains(trades));
        assert!(rest.len() + 9 < all.len(), "{} tries", rest.len());
        let mut kept = rest.iter().map(|r| place(*r));
        let first = kept.next().unwrap();
        assert!(kept.try_fold(first, |a, b| (a < b).then_some(b)).is_some());
        // One that a game of the original's asks, wherever it stands.
        let first = *all.iter().find(|p| p.tribute_never_cleared).unwrap();
        let rest = distinct(&state, &after(first));
        assert_eq!(rest[..2], [first, PastRules::default()]);
        assert!(!rest[1..].contains(&first));
        // Older ones come before the newer where the save tells how new.
        let order = from(all[40]);
        assert_eq!(order.len(), all.len() + 1);
        assert_eq!(order[..2], all[40..42]);
        let newer = all.len() - 40;
        assert_eq!(order[newer..newer + 2], [PastRules::default(), all[0]]);
        assert_eq!(order[all.len()], all[39]);
    }

    #[test]
    fn a_replay_rebuilds_the_game() {
        let mut state = build(&start());
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        for turn in 0..4 {
            let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(turn % 2)), state.turn);
            b.push(Command::SetName {
                name: format!("Name {turn}"),
            });
            let orders = vec![b];
            let r = state.advance(&orders);
            save.record(&orders, r.hash.full);
        }
        let bytes = save.encode();
        let back = SaveGame::decode(&bytes).unwrap();
        assert_eq!(back, save);
        let loaded = back.replay(build).unwrap();
        assert_eq!(loaded.state_hash(), state.state_hash());
        assert_eq!((loaded.empires[1].flag, loaded.empires[1].colour), (7, 31));
        assert_eq!(loaded.turn, 4);
        // Its last turn comes with it, but a save of none has none.
        let (_, last) = back.replay_to_last(build).unwrap();
        let last = last.unwrap();
        assert_eq!(last.before.turn, 3);
        assert_eq!(last.report.hash.full, save.turns[3].hash);
        let new = SaveGame::new([1; 32], [2; 32], start());
        assert!(new.replay_to_last(build).unwrap().1.is_none());
        // A save from other rules stops at the first turn that differs.
        let mut other = save.clone();
        other.turns[2].hash ^= 1;
        assert!(matches!(
            other.replay(build),
            Err(LoadError::Diverged { turn: 3, .. })
        ));
        for cut in [0, 8, 10, bytes.len() - 1] {
            assert!(SaveGame::decode(&bytes[..cut]).is_err());
        }
    }

    #[test]
    fn colony_and_outpost_targets_come_back_with_the_game() {
        let build = |s: &StartGame| {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../moo3-data/tests/fixtures/spreadsheets");
            let rules = moo3_data::RuleSet::from_dir(&dir).unwrap();
            let c = GalaxyConfig {
                star_count: 20,
                systems: Some(std::sync::Arc::new(rules.game_rules().unwrap().stars)),
                ..GalaxyConfig::default()
            };
            GameState::with_empires(s.seed, &c, &s.empires)
        };
        let mut state = build(&start());
        let systems = state.galaxy.systems.iter().enumerate();
        let free: Vec<_> = systems
            .flat_map(|(star, s)| {
                s.iter()
                    .flat_map(move |s| s.planets.iter().map(move |p| (star, p)))
            })
            .filter(|(_, p)| p.owner.is_none())
            .map(|(star, p)| (moo3_core::StarId(star as u32), p.orbit))
            .take(3)
            .collect();
        let mut save = SaveGame::new([1; 32], [2; 32], start());
        let orders = |turn: usize| {
            let (star, orbit) = free[turn];
            let on = true;
            match turn {
                1 => Command::SetOutpostTarget { star, orbit, on },
                _ => Command::SetColonyTarget { star, orbit, on },
            }
        };
        for turn in 0..3 {
            let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(1)), state.turn);
            b.push(orders(turn));
            let orders = vec![b];
            let r = state.advance(&orders);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
            save.record(&orders, r.hash.full);
        }
        let back = SaveGame::decode(&save.encode()).unwrap();
        let loaded = back.replay(build).unwrap();
        let (now, then) = (&loaded.empires[1], &state.empires[1]);
        assert_eq!(
            (now.colony_targets.len(), now.outpost_targets.len()),
            (2, 1)
        );
        assert_eq!(now.colony_targets, then.colony_targets);
        assert_eq!(now.outpost_targets, then.outpost_targets);
        assert_eq!(loaded.state_hash(), state.state_hash());
    }

    #[test]
    fn first_version_saves_still_load() {
        let mut start = start();
        start.settings.events = 2;
        start.settings.victories = [true, false, true];
        start.settings.combat_timer = None;
        start.settings.combats = None;
        let save = SaveGame::new([1; 32], [2; 32], start.clone());
        let back = SaveGame::decode(&save.encode()).unwrap();
        assert_eq!(back.start.settings, start.settings);
        // The same save as version 1 wrote it: no events, victories or
        // combat timer, which load as the defaults.
        let mut settings = Writer::default();
        crate::lobby::put_settings(&mut settings, &start.settings);
        // The events, victories, no combat timer, the specials, no turn
        // timer, no limit on combats or on the scheduler and the version.
        let rest = 1 + 3 + 1 + 1 + 1 + 1 + 1 + 1;
        let old_settings = &settings.0[..settings.0.len() - rest];
        let bytes = save.encode();
        let at = 8 + 2 + 32 + 32;
        let mut version = Writer::default();
        version.u16(1);
        // Nor flags and colours (version 3).
        let mut plain = Writer::default();
        crate::lobby::put_start_game_of(&mut plain, &start, false, false);
        let mut full = Writer::default();
        crate::lobby::put_start_game(&mut full, &start);
        let mut old = bytes[..8].to_vec();
        old.extend_from_slice(&version.0);
        old.extend_from_slice(&bytes[10..at]);
        old.extend_from_slice(old_settings);
        old.extend_from_slice(&plain.0[settings.0.len()..]);
        // Nor the original's save (version 4): skip its flag byte. Nor the
        // Master's notes (version 8): leave off their empty list's count. Nor
        // orders waiting (version 20) and a stored state (version 22): leave off
        // their flags.
        old.extend_from_slice(&bytes[at + full.0.len() + 1..bytes.len() - 6]);
        let back = SaveGame::decode(&old).unwrap();
        assert_eq!(back.start.settings.events, Settings::EVENTS);
        assert_eq!(back.start.settings.victories, Settings::VICTORIES);
        assert_eq!(back.start.settings.combat_timer, Settings::COMBAT_TIMER);
        assert_eq!(back.start.settings.combats, Settings::COMBATS);
        let unpicked: Vec<_> = start
            .empires
            .iter()
            .map(|e| EmpireSetup {
                banner: Default::default(),
                ..e.clone()
            })
            .collect();
        assert_eq!(back.start.empires, unpicked);
    }
}
