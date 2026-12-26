//! Antaran expeditions and the five Antaran artifacts (plan item 5.6). See
//! `docs/reverse-engineering/antarans.md`.
//!
//! An empire sends a task force off the map (order 86). After a countdown
//! it searches for Antaran space (phase 1), digs until it has five finds
//! (phase 2) and comes home (phase 3). Each turn of a phase is one draw from
//! a lottery of `Antaran.txt` balls: still searching, a ship lost, or a
//! success whose balls grow with the expedition's score. Coming home brings
//! one of the artifacts nobody has yet, which opens its Antaran technology
//! (`AntarX01` to `AntarX05`) to the empire.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x464970: Who holds which Antaran artifact.
// - 0x4649b0: Who holds which Antaran artifact.
// - 0x464a50: Who holds which Antaran artifact.
// - 0x49b940: The Antarans' and Guardian's forces and travel.
// - 0x49cbc0: The Antarans' and Guardian's forces and travel.
// - 0x49e090: The Antarans' and Guardian's forces and travel.
// - 0x5a6e10: The Antarans' and Guardian's forces and travel.

use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StateHasher, TaskForceId};
use moo3_data::rules::AntaranRules;

/// How many artifacts there are (`0x464710` makes five).
pub const ARTIFACTS: usize = 5;

/// An expedition's phase (`+4`).
pub mod phase {
    /// On its way: the countdown runs.
    pub const TRAVEL: u8 = 0;
    pub const DESTINATION: u8 = 1;
    pub const ARCHEOLOGY: u8 = 2;
    pub const INBOUND: u8 = 3;
}

/// Finds that end the archeology phase (`0x463ce0`).
pub const FINDS: u8 = 5;

/// One expedition (`0x463040`, `0x1c` bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Expedition {
    /// The task force it took (`+0`).
    pub task_force: TaskForceId,
    /// `+0x18`.
    pub empire: EmpireId,
    /// See [`phase`] (`+4`).
    pub phase: u8,
    /// Finds in the archeology phase (`+8`).
    pub finds: u8,
    /// It has brought an artifact home already (`+0xc`).
    pub brought: bool,
    /// Turns until it arrives (`+0x10`).
    pub countdown: i64,
}

impl StableHash for Expedition {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.task_force);
        h.value(&self.empire);
        h.u8(self.phase);
        h.u8(self.finds);
        h.bool(self.brought);
        h.i64(self.countdown);
    }
}

/// The artifacts (`0x9e3788`, five of `0x20` bytes) and the expeditions.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Antarans {
    /// Every empire's expeditions, in the order they were sent (each
    /// empire's list, `+0x274`, kept in one).
    pub expeditions: Vec<Expedition>,
    /// Someone has it (`+0`).
    pub claimed: [bool; ARTIFACTS],
    /// The empires that brought it home, in order (`+0x14`).
    pub holders: [Vec<EmpireId>; ARTIFACTS],
    /// Antaran X movies due: an empire newly added to artifact `k`'s
    /// holders sees movie `k + 1` (`0x464ac0` sets the local player's
    /// game `+0xf4`). Not hashed; the turn hands them out with its
    /// report ([`crate::state::TurnReport::movies`]).
    pub movies: Vec<(EmpireId, u8)>,
}

impl StableHash for Antarans {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.expeditions);
        for c in self.claimed {
            h.bool(c);
        }
        for list in &self.holders {
            h.value(list);
        }
    }
}

impl Antarans {
    /// `0x4648c0`: one of the artifacts nobody has, chosen with a roll in
    /// `[0, left)`; `None`, with no roll, when all are taken.
    pub fn pick(&self, rng: &mut GameRng) -> Option<usize> {
        let left: Vec<usize> = (0..ARTIFACTS).filter(|&k| !self.claimed[k]).collect();
        if left.is_empty() {
            return None;
        }
        let i = rng.range_i64(0, left.len() as i64);
        usize::try_from(i).ok().and_then(|i| left.get(i).copied())
    }

    /// `0x464d10` then `0x464ac0`: the artifact is taken and `empire` is
    /// added to its holders. Returns whether `empire` is new to the list:
    /// only then is its technology opened (`0x55d5a0` keeps its own list).
    pub fn claim(&mut self, empire: EmpireId, artifact: usize) -> bool {
        let Some(c) = self.claimed.get_mut(artifact) else {
            return false;
        };
        *c = true;
        self.hold(empire, artifact)
    }

    /// `0x464da0`: an artifact taken but held by nobody is free again, as
    /// when the Antaran X keeping it goes.
    pub fn release(&mut self, artifact: usize) {
        if self.holders.get(artifact).is_some_and(Vec::is_empty) {
            self.claimed[artifact] = false;
        }
    }

    /// `0x464ac0`: `empire` is added to the artifact's holders, once,
    /// without taking it. Returns whether it is new to the list.
    pub fn hold(&mut self, empire: EmpireId, artifact: usize) -> bool {
        let Some(list) = self.holders.get_mut(artifact) else {
            return false;
        };
        if list.contains(&empire) {
            return false;
        }
        list.push(empire);
        if empire != crate::guardian::NOBODY {
            self.movies.push((empire, artifact as u8 + 1));
        }
        true
    }

    /// Expeditions of `empire` past their countdown (`0x463370` counts the
    /// empire's list entries in phases 1 to 3).
    pub fn active(&self, empire: EmpireId) -> i64 {
        self.expeditions
            .iter()
            .filter(|e| {
                e.empire == empire && (phase::DESTINATION..=phase::INBOUND).contains(&e.phase)
            })
            .count() as i64
    }
}

/// The id of artifact `k`'s technology (`0x464710`): `AntarX01` to
/// `AntarX05`.
pub fn tech_id(k: usize) -> String {
    format!("AntarX{:02}", k + 1)
}

/// The original's plain weighted list (`0x409140` with its squared flag
/// clear, `0x4201c0` mode 0 adding, `0x420760` drawing). `entries` are
/// `(key, balls)` in the order added; a zero weight is not added. Entries
/// go in at the front, so the draw walks them last to first. Negative
/// weights stay in the list but never win. 0, with no roll, when the list
/// is empty or holds nothing positive.
pub fn lottery(entries: &[(u8, i64)], rng: &mut GameRng) -> u8 {
    let list: Vec<(u8, i64)> = entries.iter().copied().filter(|&(_, w)| w != 0).collect();
    let total: i64 = list.iter().map(|&(_, w)| w).filter(|&w| w >= 0).sum();
    if total <= 0 {
        return 0;
    }
    let roll = rng.range_i64(0, total);
    let mut acc = 0;
    for &(key, w) in list.iter().rev() {
        if w <= 0 {
            continue;
        }
        acc += w;
        if roll < acc {
            return key;
        }
    }
    0
}

/// What an expedition's score (`0x463370`) is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreParts {
    /// The average highest level needed of the empire's fields in the
    /// physical, biological and social schools (`BS`, `PS`, `SS`), or in
    /// energy and mathematics (`EN`, `MC`) when inbound; 1 with none.
    pub tech: Fixed,
    /// The empire's `AntarMod`, 1 when it is 0 or less.
    pub antar_mod: Fixed,
    /// The empire's expeditions past their countdown.
    pub active: i64,
    /// Phase 1: its ships. Later: each ship's [`crate::fleet::Design::hull_size`]
    /// added up.
    pub ships: i64,
    /// The task force leader's value (its slot `0x4c`, a byte); not ported,
    /// task forces have no leaders yet.
    pub leader: i64,
}

/// `round(tech x AntarMod x 2 / (active + 1) + ships + leader)`.
pub fn score(p: &ScoreParts) -> i64 {
    let antar = if p.antar_mod <= Fixed::ZERO {
        Fixed::ONE
    } else {
        p.antar_mod
    };
    let share = Fixed::from_int(2).div_int(p.active + 1);
    (p.tech * antar * share + Fixed::from_int(p.ships) + Fixed::from_int(p.leader)).round()
}

/// What an expedition's turn asks of the game.
pub trait Host {
    /// The parts of its score.
    fn score_parts(&self, ex: &Expedition, all: &Antarans) -> ScoreParts;
    /// Lose one of its ships (`0x49b760`): of its `n` ships, the one a roll
    /// in `[0, n)` lands on, counting the core, escort and picket rings in
    /// order; no roll without ships. Returns the ships left.
    fn lose_ship(&mut self, ex: &Expedition, rng: &mut GameRng) -> i64;
    /// Its mission ends and the ships go back to the empire (`0x49a340`).
    fn come_home(&mut self, ex: &Expedition);
    /// Open artifact `k`'s technology to `empire` (`0x55d5a0`).
    fn open_tech(&mut self, empire: EmpireId, k: usize, rng: &mut GameRng);
    /// The expedition is over (`0x4630a0` deletes its task force).
    fn end(&mut self, ex: &Expedition);
    /// Tell its empire how the turn went.
    fn report(&mut self, report: crate::reports::Report) {
        let _ = report;
    }
}

/// What `0x463ce0` reports (`AntaranExp1` to `AntaranExp9`; 10 is nothing).
mod outcome {
    pub const ARRIVED: u8 = 0;
    pub const LOST_SHIP_SEARCHING: u8 = 1;
    pub const FOUND: u8 = 2;
    pub const DONE_DIGGING: u8 = 3;
    pub const LOST_SHIP_DIGGING: u8 = 4;
    pub const BROUGHT: u8 = 5;
    pub const HOME: u8 = 6;
    pub const LOST_SHIP_INBOUND: u8 = 7;
    pub const LOST: u8 = 8;
    pub const NOTHING: u8 = 10;
}

/// One phase's lottery (`0x463590`, `0x4637a0`, `0x4639b0`): still
/// searching (key 0), attrition (key 1), and, while an artifact is left,
/// success (key 2) at `Success x score` balls; inbound also adds key 3 at
/// half of that, which brings it home. Checking for an artifact rolls for
/// one (`0x4648c0`), and that roll is thrown away.
fn draw(
    rules: &AntaranRules,
    ex: &Expedition,
    all: &Antarans,
    host: &dyn Host,
    rng: &mut GameRng,
) -> u8 {
    let col = usize::from(ex.phase.saturating_sub(1));
    let success = if all.pick(rng).is_some() {
        rules
            .success(col)
            .wrapping_mul(score(&host.score_parts(ex, all)))
    } else {
        0
    };
    let mut entries = vec![
        (0, rules.searching(col)),
        (1, rules.attrition(col)),
        (2, success),
    ];
    if ex.phase == phase::INBOUND {
        entries.push((3, success / 2));
    }
    lottery(&entries, rng)
}

/// `0x463ce0`: one turn of a phase.
fn step(
    rules: &AntaranRules,
    ex: &mut Expedition,
    all: &Antarans,
    host: &mut dyn Host,
    rng: &mut GameRng,
) -> u8 {
    let key = draw(rules, ex, all, &*host, rng);
    let lost = |host: &mut dyn Host, ex: &Expedition, rng: &mut GameRng, survived: u8| {
        if host.lose_ship(ex, rng) == 0 {
            outcome::LOST
        } else {
            survived
        }
    };
    match (ex.phase, key) {
        (phase::DESTINATION, 1) => lost(host, ex, rng, outcome::LOST_SHIP_SEARCHING),
        (phase::DESTINATION, 2) => {
            ex.phase = phase::ARCHEOLOGY;
            outcome::ARRIVED
        }
        (phase::ARCHEOLOGY, 1) => lost(host, ex, rng, outcome::LOST_SHIP_DIGGING),
        (phase::ARCHEOLOGY, 2) => {
            ex.finds = ex.finds.saturating_add(1);
            if ex.finds == FINDS {
                ex.phase = phase::INBOUND;
                outcome::DONE_DIGGING
            } else {
                outcome::FOUND
            }
        }
        (phase::INBOUND, 1) => lost(host, ex, rng, outcome::LOST_SHIP_INBOUND),
        (phase::INBOUND, 2) if !ex.brought => {
            ex.brought = true;
            outcome::BROUGHT
        }
        (phase::INBOUND, 3) => {
            host.come_home(ex);
            outcome::HOME
        }
        _ => outcome::NOTHING,
    }
}

/// What happens to the expedition after its turn (`0x464160`).
enum After {
    Keep,
    End,
    /// Bring an artifact home, then keep or end it.
    Award {
        end: bool,
    },
}

fn after(
    rules: &AntaranRules,
    ex: &mut Expedition,
    all: &Antarans,
    host: &mut dyn Host,
    rng: &mut GameRng,
) -> After {
    if ex.phase == phase::TRAVEL {
        ex.countdown -= 1;
        if ex.countdown == 0 {
            ex.phase = phase::DESTINATION;
        }
        return After::Keep;
    }
    let o = step(rules, ex, all, host, rng);
    // Its empire hears of each outcome but nothing (`AntaranExp1` to 9).
    if o <= outcome::LOST {
        host.report(crate::reports::Report::new(
            ex.empire,
            format!("AntaranExp{}", o + 1),
        ));
    }
    match o {
        outcome::BROUGHT => After::Award { end: false },
        outcome::LOST => After::End,
        outcome::HOME if ex.brought => After::End,
        outcome::HOME => After::Award { end: true },
        _ => After::Keep,
    }
}

/// Every empire's expeditions for the turn (`tEmpire` slot 354,
/// `0x679770`), empires in id order and each one's in the order sent.
/// Bringing an artifact home rolls for which (`0x4648c0`); with none left
/// the expedition is kept even if it came home.
pub fn turn(rules: &AntaranRules, all: &mut Antarans, host: &mut dyn Host, rng: &mut GameRng) {
    let mut empires: Vec<EmpireId> = all.expeditions.iter().map(|e| e.empire).collect();
    empires.sort_unstable();
    empires.dedup();
    for empire in empires {
        let mut i = 0;
        while i < all.expeditions.len() {
            if all.expeditions[i].empire != empire {
                i += 1;
                continue;
            }
            let mut ex = all.expeditions[i];
            let what = after(rules, &mut ex, all, host, rng);
            all.expeditions[i] = ex;
            let end = match what {
                After::Keep => false,
                After::End => true,
                After::Award { end } => match all.pick(rng) {
                    Some(k) => {
                        if all.claim(empire, k) {
                            host.open_tech(empire, k, rng);
                        }
                        end
                    }
                    None => false,
                },
            };
            if end {
                host.end(&ex);
                all.expeditions.remove(i);
            } else {
                i += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lottery_walks_last_added_first() {
        // Three keys of 1 ball each: roll 0 is the last one added.
        let mut found = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let mut rng = GameRng::new(seed);
            found.insert(lottery(&[(0, 1), (1, 1), (2, 1)], &mut rng));
        }
        assert_eq!(found.len(), 3);
        let mut rng = GameRng::new(1);
        assert_eq!(lottery(&[(0, 0), (1, -4)], &mut rng), 0);
        assert_eq!(lottery(&[(0, 0), (2, 9)], &mut rng), 2);
    }

    #[test]
    fn score_shares_tech_between_expeditions() {
        let p = ScoreParts {
            tech: Fixed::from_int(3),
            antar_mod: Fixed::ZERO,
            active: 2,
            ships: 4,
            leader: 0,
        };
        // 3 x 1 x 2/3 + 4 = 6.
        assert_eq!(score(&p), 6);
        let p = ScoreParts {
            antar_mod: Fixed::from_int(2),
            active: 0,
            ..p
        };
        assert_eq!(score(&p), 16);
    }

    /// `0x464ac0`: a new holder of artifact `k` sees Antaran X movie
    /// `k + 1`, once; the Guardian's no one sees none.
    #[test]
    fn a_new_holder_sees_the_artifacts_movie() {
        let mut a = Antarans::default();
        assert!(a.claim(EmpireId(1), 2));
        assert!(!a.hold(EmpireId(1), 2));
        assert!(a.hold(crate::guardian::NOBODY, 0));
        assert!(a.hold(EmpireId(3), 0));
        assert_eq!(a.movies, vec![(EmpireId(1), 3), (EmpireId(3), 1)]);
    }

    #[test]
    fn claims_and_picks() {
        let mut a = Antarans::default();
        let mut rng = GameRng::new(3);
        for _ in 0..ARTIFACTS {
            let k = a.pick(&mut rng).unwrap();
            assert!(a.claim(EmpireId(1), k));
        }
        assert_eq!(a.pick(&mut rng), None);
        assert!(!a.claim(EmpireId(1), 0));
        assert!(a.claim(EmpireId(2), 0));
        assert_eq!(tech_id(4), "AntarX05");
    }

    struct Fake {
        ships: i64,
        opened: Vec<(EmpireId, usize)>,
        ended: usize,
        home: usize,
    }

    impl Host for Fake {
        fn score_parts(&self, _: &Expedition, _: &Antarans) -> ScoreParts {
            ScoreParts {
                tech: Fixed::ONE,
                antar_mod: Fixed::ONE,
                active: 0,
                ships: self.ships,
                leader: 0,
            }
        }
        fn lose_ship(&mut self, _: &Expedition, rng: &mut GameRng) -> i64 {
            if self.ships > 0 {
                rng.range_i64(0, self.ships);
                self.ships -= 1;
            }
            self.ships
        }
        fn come_home(&mut self, _: &Expedition) {
            self.home += 1;
        }
        fn open_tech(&mut self, empire: EmpireId, k: usize, _: &mut GameRng) {
            self.opened.push((empire, k));
        }
        fn end(&mut self, _: &Expedition) {
            self.ended += 1;
        }
    }

    fn sent(countdown: i64) -> Expedition {
        Expedition {
            task_force: TaskForceId(0),
            empire: EmpireId(1),
            phase: phase::TRAVEL,
            finds: 0,
            brought: false,
            countdown,
        }
    }

    #[test]
    fn a_sure_expedition_brings_one_artifact() {
        // No searching or attrition balls: every draw is a success.
        let rules = AntaranRules {
            phases: [[0, 0, 1]; 3],
        };
        let mut all = Antarans::default();
        all.expeditions.push(sent(2));
        let mut host = Fake {
            ships: 3,
            opened: Vec::new(),
            ended: 0,
            home: 0,
        };
        let mut rng = GameRng::new(9);
        for t in 0..30 {
            turn(&rules, &mut all, &mut host, &mut rng);
            if t == 0 {
                assert_eq!(all.expeditions[0].countdown, 1);
            }
            if t == 1 {
                assert_eq!(all.expeditions[0].phase, phase::DESTINATION);
            }
        }
        assert!(all.expeditions.is_empty());
        assert_eq!(host.ended, 1);
        // Brought one (key 2) or came home with one (key 3); never two.
        assert_eq!(host.opened.len(), 1);
        assert_eq!(all.claimed.iter().filter(|&&c| c).count(), 1);
    }

    #[test]
    fn attrition_can_lose_the_whole_expedition() {
        let rules = AntaranRules {
            phases: [[0, 1, 0]; 3],
        };
        let mut all = Antarans::default();
        all.expeditions.push(sent(1));
        let mut host = Fake {
            ships: 2,
            opened: Vec::new(),
            ended: 0,
            home: 0,
        };
        let mut rng = GameRng::new(2);
        for _ in 0..3 {
            turn(&rules, &mut all, &mut host, &mut rng);
        }
        assert!(all.expeditions.is_empty());
        assert_eq!((host.ships, host.ended, host.opened.len()), (0, 1, 0));
    }
}
