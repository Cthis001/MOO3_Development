//! An empire that breaks away has the effects of every technology it brings in
//! a game of version 1.3 and none of them in one of the original's (original
//! bug 130, plan row 10.32), on moo3-data's made-up rules.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::rules::RuleSet;
use moo3_sim::breakaway::reason;
use moo3_sim::government::REVOLT;
use moo3_sim::modifiers::{Combine, Entry, Tag};
use moo3_sim::projects::{know, state::COMPLETE};
use moo3_sim::{Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules};
use std::sync::Arc;

/// The empire a planet breaks away from.
const OLD: usize = 1;

/// The made-up technologies, in the table's order: a building that gives the
/// empire `ReseaEff += 1`, which takes research, and a hull part, known from the
/// start.
const LAB: usize = 0;
const PLATE: usize = 1;

fn entry(tag: &str, op: Combine, value: i64) -> Entry {
    let (tag, value) = (Tag::new(tag), Fixed::from_int(value));
    Entry { tag, op, value }
}

/// Two computers. The first knows both technologies.
fn game(edition: Edition) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setup = |i: u8| EmpireSetup {
        name: format!("E{i}"),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let mut s = GameState::with_empires(4, &config, &[setup(0), setup(1)]);
    learn(&mut s, OLD, &[PLATE, LAB]);
    s
}

fn learn(s: &mut GameState, of: usize, apps: &[usize]) {
    let rules = s.races.clone().unwrap();
    let mut rng = moo3_core::GameRng::stream(1, &[1]);
    for &app in apps {
        know(&rules.research, &mut s.empires[of].tech, app, 0, &mut rng);
    }
}

fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.breakaways_lack_effects).unwrap()
}

fn home(s: &GameState, of: usize) -> (StarId, u8) {
    let e = &s.empires[of];
    (e.home.unwrap(), e.capital.unwrap())
}

/// The empire the homeworld of `of` founds as it breaks away.
fn founded(s: &mut GameState, of: usize) -> usize {
    let (star, orbit) = home(s, of);
    let id = s.break_away(star, orbit, reason::REVOLT).unwrap();
    assert_eq!(id.0 as usize, s.empires.len() - 1, "a new one");
    id.0 as usize
}

fn effects(s: &GameState, of: usize) -> Vec<Entry> {
    s.empires[of].tech.effects.0.clone()
}

/// The effects and nothing else, dice too, are what tells the versions apart.
#[test]
fn it_has_the_effects_of_what_it_brings_in_1_3_only() {
    let (mut old, mut new) = (game(Edition::Original), game(Edition::V1_3));
    let all = effects(&new, OLD);
    assert_eq!(all, [entry("ReseaEff", Combine::Add, 1)]);
    let at = founded(&mut old, OLD);
    assert_eq!(founded(&mut new, OLD), at);
    assert_eq!(effects(&old, at), []);
    assert_eq!(effects(&new, at), all);
    assert_eq!(effects(&new, OLD), all, "the old empire keeps its own");
    new.empires[at].tech.effects = Default::default();
    assert_eq!(new.empires, old.empires);
    new.edition = Edition::Original;
    assert_eq!(new.state_hash(), old.state_hash());
}

/// A planet in revolt founds it as the turn ends. By the rule before, and in
/// the original, it has nothing, and makes less research from then on.
#[test]
fn its_research_is_the_better_for_it() {
    let played = |edition, past| {
        let mut s = game(edition);
        // Research here is done by the people, not in areas.
        let per_head = entry("TTperPop", Combine::Add, 1);
        let races = Arc::make_mut(s.races.as_mut().unwrap());
        races.research.applications[LAB].effects = vec![per_head];
        s.empires[OLD].tech.effects.0 = vec![per_head];
        let (star, orbit) = home(&s, OLD);
        let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
        let planet = system.planets.iter_mut().find(|p| p.orbit == orbit);
        for r in &mut planet.unwrap().body.regions {
            r.unrest_state = REVOLT;
        }
        let count = s.empires.len();
        let parts = s.advance_by(&[], past).hash.parts;
        assert_eq!(s.empires.len(), count + 1);
        let given = effects(&s, count);
        // What is made as it breaks away was the old empire's, and counts in the
        // turn after.
        s.advance_by(&[], past);
        let first = s.empires[count].research;
        s.advance_by(&[], past);
        (given, [first, s.empires[count].research], parts)
    };
    let today = PastRules::default();
    let (none, slow, _) = played(Edition::V1_3, before());
    let (some, fast, _) = played(Edition::V1_3, today);
    assert_eq!(none, []);
    assert_eq!(some, [entry("TTperPop", Combine::Add, 1)]);
    assert_eq!(fast[0], slow[0]);
    assert!(fast[1] > slow[1], "{fast:?} against {slow:?}");
    let (was, is) = (
        played(Edition::Original, before()),
        played(Edition::Original, today),
    );
    assert_eq!(was, is, "a game of the original's goes on as it did");
    assert_eq!((is.0, is.1), (none, slow));
}

/// Of two `=` figures with one tag the better is kept, as when each is
/// learned, whatever the order.
#[test]
fn the_better_of_two_set_figures_is_kept() {
    for (a, b) in [(2, 5), (5, 2)] {
        let mut s = game(Edition::V1_3);
        let races = Arc::make_mut(s.races.as_mut().unwrap());
        let apps = &mut races.research.applications;
        apps[PLATE].effects = vec![entry("OverRsch", Combine::Set, a)];
        apps[LAB].effects = vec![
            entry("OverRsch", Combine::Set, b),
            entry("SpLuck", Combine::Add, 3),
        ];
        let at = founded(&mut s, OLD);
        let kept = [
            entry("OverRsch", Combine::Set, 5),
            entry("SpLuck", Combine::Add, 3),
        ];
        assert_eq!(effects(&s, at), kept);
    }
}

/// What is not known gives nothing.
#[test]
fn only_what_is_known_counts() {
    let mut s = game(Edition::V1_3);
    s.empires[OLD].tech.apps[LAB]
        .project
        .as_mut()
        .unwrap()
        .state = 2;
    let at = founded(&mut s, OLD);
    assert_eq!(effects(&s, at), []);
}

/// An old empire that has none itself, as one that broke away in an earlier
/// build's game, still passes on what the technologies give.
#[test]
fn one_from_an_empire_without_effects_has_them() {
    let mut s = game(Edition::V1_3);
    let all = std::mem::take(&mut s.empires[OLD].tech.effects).0;
    let at = founded(&mut s, OLD);
    assert_eq!(effects(&s, at), all);
    assert_eq!(effects(&s, OLD), [], "and it stays as it was");
}

/// The kinds of ship part to redesign for come along as they are: the designs
/// do too.
#[test]
fn nothing_is_redesigned_for_it() {
    let mut s = game(Edition::V1_3);
    s.empires[OLD].tech.refits = vec![3];
    let at = founded(&mut s, OLD);
    assert_eq!(s.empires[at].tech.refits, [3]);
}

/// The New Orions' five Antaran technologies stay with them (`0x4adbf0`
/// sets each to 0, not known). An original game goes on as before.
#[test]
fn the_antaran_technologies_stay_with_the_new_orions() {
    for edition in Edition::ALL {
        let mut s = game(edition);
        // The first computer as the New Orions: in slot 0, with the lab
        // one of the five.
        let races = Arc::make_mut(s.races.as_mut().unwrap());
        races.research.applications[LAB].antaran_x = true;
        let orions = EmpireId(0);
        let (star, orbit) = home(&s, OLD);
        s.empires[0].tech = s.empires[OLD].tech.clone();
        let knows = |s: &GameState, of: usize, app: usize| {
            let project = s.empires[of].tech.apps[app].project;
            project.is_some_and(|p| p.state == COMPLETE)
        };
        let from = |s: &GameState, parent| {
            let mut s = s.clone();
            let id = s.found_empire(parent, star, orbit).unwrap();
            let at = id.0 as usize;
            assert!(knows(&s, parent.0 as usize, LAB));
            assert_eq!(knows(&s, at, PLATE), knows(&s, 0, PLATE));
            (knows(&s, at, LAB), effects(&s, at).len())
        };
        let (rebels, others) = (from(&s, orions), from(&s, s.empires[OLD].id));
        if edition.is_original() {
            assert_eq!((rebels, others), ((true, 0), (true, 0)));
        } else {
            assert_eq!((rebels, others), ((false, 0), (true, 1)));
        }
    }
}
