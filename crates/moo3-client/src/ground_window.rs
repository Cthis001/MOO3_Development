//! The ground battle window (GROUND COMBAT: PHASE 2): what the player's
//! side may use in this turn's battle for a planet, and its battle plan.
//!
//! The original opens `GroundCombat_Phase2_Panel` in the turn's combat
//! step, once the troops are down (`0x442d60`), and takes the orders at
//! READY (`0x441970`). The port asks before the turn ends: when the player
//! sends troops down, or clicks a planet they are already fighting over.
//! READY queues the plan ([`Command::GroundPlan`]) and the weapons
//! ([`Command::GroundWeapons`]). Without them the side draws its own.

use crate::main_screen::{attack_of, planet_name, ScreenContent, Table};
use moo3_core::{EmpireId, StarId};
use moo3_data::rules::ground::{Intensity, PLANS, RACE_COLUMNS};
use moo3_sim::ground::{self, unit};
use moo3_sim::{Command, GameState};

pub const LAYOUT: &str = "GroundCombat_Phase2_Panel";
/// The OVERVIEW tab's panel and where it goes in the window.
pub const OVERVIEW: &str = "GroundCombat_Phase2Overview_Panel";
pub const OVERVIEW_AT: [f32; 2] = [0.0, 416.0];
pub const READY: &str = "ReadyBtR";
/// The map of the planet: the attacker's share of its regions is coloured
/// from the left, the defender's from the right (`0x43fda0`).
pub const MAP: &str = "MercatrR";
pub const MAP_PICTURE: &str = "pic_mercator";

const WEAPONS: &str = "WpnAuthR";
/// The weapon boxes, in [`Command::GroundWeapons`]' order: nuclear,
/// biological and chemical.
const WEAPON_BOXES: [&str; 3] = ["RBtnR001", "RBtnR003", "RBtnR002"];
const COLLATERAL: &str = "ClltDmgR";
/// The battle intensity's radio group has no name of its own.
const INTENSITY: &str = "EUINRect@13,61";
const PLAN: &str = "BttlPlnR";

/// Parts not drawn: the timer, the DETAILS tab with the unit it picks,
/// the tabs' buttons, and what does not fit the pre-battle list without
/// scrolling.
const HIDDEN: [&str; 6] = [
    "timerR", "Go2DtlsR", "Go2OvrvR", "UInfoLst", "MessgesR", "TrnsCntH",
];
/// Rects whose words are titles, at the top.
const TITLES: [&str; 7] = [
    WEAPONS, COLLATERAL, "UnitInfo", "PreBttlR", "GravPrfH", "TerrPrfH", "BatFPrfH",
];
/// How far the pre-battle lists move up to fit their panel.
const MOVED: [(&str, [f32; 2]); 4] = [
    ("GravPrfH", [0.0, -27.0]),
    ("TerrPrfH", [0.0, -32.0]),
    ("BatFPrfH", [0.0, -37.0]),
    ("EUINRect@119,0", [12.0, 0.0]),
];

/// Unit types as the overview lists them.
const UNITS: [&str; unit::COUNT] = crate::main_screen::UNIT_NAMES;

/// The window, open for one planet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub star: usize,
    pub orbit: u8,
    /// The player attacks the planet; otherwise they hold it.
    pub attacking: bool,
    special: [bool; 3],
    collateral: u8,
    plan: u8,
}

/// Whether `viewer` has a ground battle to fight this turn for the planet
/// at `orbit` of `star`: as its attacker (`true`), with troops there or
/// ordered down, or as its owner (`false`).
pub fn battle(
    state: &GameState,
    star: usize,
    orbit: u8,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<bool> {
    let p = planet(state, star, orbit)?;
    let owner = p.owner?;
    if owner == viewer {
        let attacked = p.troops.iter().any(|f| f.empire != owner);
        return attacked.then_some(false);
    }
    let here = p.troops.iter().any(|f| f.empire == viewer);
    let landing = landings(star, orbit, queued).next().is_some();
    (here || landing).then_some(true)
}

fn planet(state: &GameState, star: usize, orbit: u8) -> Option<&moo3_sim::system::Planet> {
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    system.planets.iter().find(|p| p.orbit == orbit)
}

/// The task forces ordered to land on the planet.
fn landings(
    star: usize,
    orbit: u8,
    queued: &[Command],
) -> impl Iterator<Item = moo3_core::TaskForceId> + '_ {
    queued
        .iter()
        .filter(|c| matches!(c, Command::LandTroops { .. }))
        .filter_map(attack_of)
        .filter(move |(_, s, o)| s.0 as usize == star && *o == orbit)
        .map(|(id, ..)| id)
}

/// The planet a ground battle order is for.
pub fn ordered(c: &Command) -> Option<(StarId, u8)> {
    match *c {
        Command::GroundPlan { star, orbit, .. } | Command::GroundWeapons { star, orbit, .. } => {
            Some((star, orbit))
        }
        _ => None,
    }
}

impl Window {
    /// Opens on the orders already queued for the planet, or as the
    /// original does: no special weapons, high collateral damage (the
    /// layout's choice) and the first plan. (The original starts on the
    /// plan the side drew, which the port does not know before the turn.)
    pub fn open(
        state: &GameState,
        star: usize,
        orbit: u8,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Option<Window> {
        let attacking = battle(state, star, orbit, viewer, queued)?;
        let mut w = Window {
            star,
            orbit,
            attacking,
            special: [false; 3],
            collateral: ground::HIGH_COLLATERAL,
            plan: 0,
        };
        w.plan = *w.plans(state, viewer, queued).first()?;
        let at = (StarId(star as u32), orbit);
        for c in queued.iter().filter(|c| ordered(c) == Some(at)) {
            match *c {
                Command::GroundPlan { plan, .. } => w.plan = plan,
                Command::GroundWeapons {
                    special,
                    collateral,
                    ..
                } => {
                    w.special = special;
                    w.collateral = collateral;
                }
                _ => {}
            }
        }
        Some(w)
    }

    /// The player's units in the battle: on the planet, and aboard the
    /// task forces ordered to land.
    fn ours(
        &self,
        state: &GameState,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Vec<ground::Trooper> {
        let mut all = self.on_planet(state, viewer);
        if self.attacking {
            for id in landings(self.star, self.orbit, queued) {
                let tf = state.fleets.task_forces.iter().find(|t| t.id == id);
                for f in tf.iter().flat_map(|t| &t.troops) {
                    all.extend(f.units.iter().copied());
                }
            }
        }
        all
    }

    /// The other side's units, once the two have met on the planet; before
    /// that the player does not know them.
    fn theirs(&self, state: &GameState, viewer: EmpireId) -> Option<Vec<ground::Trooper>> {
        let met = planet(state, self.star, self.orbit)
            .is_some_and(|p| !self.attacking || p.troops.iter().any(|f| f.empire == viewer));
        let them = self.enemy(state).filter(|_| met)?;
        Some(self.on_planet(state, them))
    }

    fn on_planet(&self, state: &GameState, empire: EmpireId) -> Vec<ground::Trooper> {
        let forces = planet(state, self.star, self.orbit).map_or(&[][..], |p| &p.troops[..]);
        let side = forces.iter().filter(|f| f.empire == empire);
        side.flat_map(|f| f.units.iter().copied()).collect()
    }

    /// The other side: the planet's owner, or the empire whose troops
    /// attack the player's planet (the last to land, as the battle has it).
    fn enemy(&self, state: &GameState) -> Option<EmpireId> {
        let p = planet(state, self.star, self.orbit)?;
        if self.attacking {
            return p.owner;
        }
        let mut last = p.troops.iter().rev().map(|f| f.empire);
        last.find(|&e| Some(e) != p.owner)
    }

    /// The attacker and the defender.
    pub fn sides(&self, state: &GameState, viewer: EmpireId) -> [Option<EmpireId>; 2] {
        let them = self.enemy(state);
        if self.attacking {
            [Some(viewer), them]
        } else {
            [them, Some(viewer)]
        }
    }

    /// The plans the side may choose (`0x5997a0`): vertical ones only with
    /// a unit that can make them.
    fn plans(&self, state: &GameState, viewer: EmpireId, queued: &[Command]) -> Vec<u8> {
        let Some(races) = state.races.as_ref() else {
            return Vec::new();
        };
        let units = self.ours(state, viewer, queued);
        let rows: Vec<ground::UnitRows> = units.iter().map(|t| t.rows).collect();
        let gear = ground::gear_of(&ground::equipment(state), viewer);
        let vertical = ground::makeup(&races.ground, &rows, gear.as_ref()).vertical;
        (0..PLANS.len())
            .filter(|&p| ground::plan_allowed(p, self.attacking))
            .filter(|&p| {
                let limits = races.ground.plan_limits.get(p);
                vertical || !limits.is_some_and(|l| l.vertical)
            })
            .filter_map(|p| u8::try_from(p).ok())
            .collect()
    }

    fn siege<'a>(&self, state: &'a GameState) -> Option<&'a ground::Siege> {
        let star = StarId(self.star as u32);
        let mut all = state.ground.sieges.iter();
        all.find(|s| s.star == star && s.orbit == self.orbit)
    }

    /// The attacker's share of the planet's regions, from 0 to 1.
    pub fn attacker_share(&self, state: &GameState, viewer: EmpireId) -> f32 {
        let held = self.siege(state).map_or(&[][..], |s| &s.held[..]);
        let [attacker, _] = self.sides(state, viewer);
        let Some(attacker) = attacker.and_then(|e| u8::try_from(e.0).ok()) else {
            return 0.0;
        };
        let taken = held.iter().filter(|&&h| h == attacker);
        taken.count() as f32 / held.len().max(1) as f32
    }

    /// A click on the window's rect `rect`, inside the panel `group`
    /// ([`group_at`]). A right click steps the plan back. READY gives the
    /// orders, and the window should close.
    pub fn click(
        &mut self,
        (group, rect): (&str, &str),
        right: bool,
        state: &GameState,
        viewer: EmpireId,
        queued: &[Command],
    ) -> Option<[Command; 2]> {
        if rect == READY {
            let (star, orbit) = (StarId(self.star as u32), self.orbit);
            return Some([
                Command::GroundPlan {
                    star,
                    orbit,
                    plan: self.plan,
                },
                Command::GroundWeapons {
                    star,
                    orbit,
                    special: self.special,
                    collateral: self.collateral,
                },
            ]);
        }
        if rect == PLAN {
            let all = self.plans(state, viewer, queued);
            let i = all.iter().position(|&p| p == self.plan).unwrap_or(0);
            if let Some(&p) = all.get(crate::main_screen::next_offer(i, all.len(), right)) {
                self.plan = p;
            }
        }
        if group == WEAPONS {
            if let Some(i) = WEAPON_BOXES.iter().position(|b| *b == rect) {
                self.special[i] = !self.special[i];
            }
        }
        if group == COLLATERAL {
            // The buttons are numbered from 1, low to high.
            let n = rect.strip_prefix("RBtnR").and_then(|n| n.parse().ok());
            if let Some(n @ 1..=3) = n {
                self.collateral = n - 1;
            }
        }
        None
    }

    /// What the window shows, then the overview panel. `races` are the
    /// races' names by their place in the race list.
    pub fn content(
        &self,
        state: &GameState,
        viewer: EmpireId,
        races: &[String],
        strings: &moo3_data::Strings,
        queued: &[Command],
    ) -> [ScreenContent; 2] {
        let mut c = ScreenContent::default();
        c.view.hide = HIDDEN.map(String::from).to_vec();
        c.view.top = TITLES.map(String::from).to_vec();
        for (rect, by) in MOVED {
            c.view.shift.insert(rect.into(), by);
        }
        let name = |e: Option<EmpireId>| {
            let e = e.and_then(|e| state.empire(e));
            e.map(|e| e.name.clone()).unwrap_or_default()
        };
        let [attacker, defender] = self.sides(state, viewer);
        let rules = state.races.as_ref().map(|r| &r.ground);
        let plan = usize::from(self.plan);
        let t = &mut c.view.texts;
        let system = state.galaxy.systems.get(self.star).and_then(Option::as_ref);
        let index = system.and_then(|s| s.planets.iter().position(|p| p.orbit == self.orbit));
        if let Some(i) = index {
            let label = strings.get("GRCPLNET").unwrap_or("PLANET:").trim_end();
            let name = planet_name(state, self.star, i);
            t.insert("PlntNmeR".into(), format!("{label} {name}"));
            t.insert("PlntNmeR#2".into(), String::new());
        }
        t.insert("AttkingR".into(), name(attacker));
        t.insert("DefdingR".into(), name(defender));
        t.insert("AttackrR#2".into(), name(attacker));
        let race = attacker
            .and_then(|e| state.empire(e))
            .and_then(|e| races.get(usize::from(e.race)));
        t.insert(
            "DomRaceR/EUINRect@119,0".into(),
            race.cloned().unwrap_or_default(),
        );
        // The original falls back on the plan's code where its tag has no
        // string.
        let tag = rules.and_then(|r| r.plan_tags.get(plan));
        let words = tag.and_then(|k| strings.get(k));
        let code = PLANS.get(plan).copied().unwrap_or_default();
        t.insert(PLAN.into(), words.unwrap_or(code).to_owned());
        // What each side's people fight best on (`0x5958d0`, `0x595960`,
        // `0x5959f0`).
        let them = self.enemy(state);
        for (side, at) in [(Some(viewer), "@0,16#2"), (them, "@0,32#2")] {
            let liked = side.map_or([""; 3], |e| preferences(state, e));
            for (rect, word) in ["GravPrfR", "TerrPrfR", "BatFPrfR"].iter().zip(liked) {
                t.insert(format!("{rect}{at}"), word.to_owned());
            }
        }
        // The original counts the turns at the end of the pre-battle list.
        if let Some(n) = self.siege(state).map(|s| s.turns).filter(|&n| n > 0) {
            let title = strings.get("GRCPHSE2").unwrap_or("GROUND COMBAT: PHASE 2");
            t.insert("Header".into(), format!("{title}/pTurns contested: {n}"));
        }
        for (b, on) in WEAPON_BOXES.iter().zip(self.special) {
            c.view.checks.insert(format!("{WEAPONS}/{b}"), on);
        }
        let radio = &mut c.view.radio;
        radio.insert(COLLATERAL.into(), usize::from(self.collateral));
        // The plan sets the intensity. One that leaves it open has it
        // rolled, whatever the original's buttons say (its bug 67), so
        // neither lights.
        let intensity = rules.and_then(|r| r.plan_limits.get(plan));
        match intensity.map(|l| l.intensity) {
            Some(Intensity::High) => radio.insert(INTENSITY.into(), 1),
            Some(Intensity::Low) => radio.insert(INTENSITY.into(), 0),
            Some(Intensity::Either) | None => None,
        };
        let overview = ScreenContent {
            tables: vec![self.unit_list(state, viewer, strings, queued)],
            ..Default::default()
        };
        [c, overview]
    }

    /// How many of each type of unit the two sides have.
    fn unit_list(
        &self,
        state: &GameState,
        viewer: EmpireId,
        strings: &moo3_data::Strings,
        queued: &[Command],
    ) -> Table {
        let word = |key: &str, plain: &str| {
            let w = strings.get(key).unwrap_or(plain);
            w.trim_end_matches([' ', ':']).to_owned()
        };
        let (ours, theirs) = (word("GRCOURS_", "OURS"), word("GRCTHEIR", "THEIRS"));
        let mut list = Table::new("OvrvwRct", &[0, 320, 640], &["", &ours, &theirs]);
        let count = |units: Vec<ground::Trooper>| {
            let mut n = [0usize; unit::COUNT];
            for u in units {
                if let Some(n) = n.get_mut(u.rows.kind) {
                    *n += 1;
                }
            }
            n
        };
        let ours = count(self.ours(state, viewer, queued));
        let theirs = self.theirs(state, viewer).map(count);
        for (i, (kind, a)) in UNITS.iter().zip(ours).enumerate() {
            let b = theirs.map(|n| n[i]);
            if a + b.unwrap_or(0) > 0 {
                let b = b.map_or("?".to_owned(), |b| b.to_string());
                list.rows.push(vec![(*kind).to_owned(), a.to_string(), b]);
            }
        }
        list
    }
}

/// The gravity, terrain and battlefield an empire's race fights best on.
/// Ratings run from 0, the best; the first wins a tie.
fn preferences(state: &GameState, e: EmpireId) -> [&'static str; 3] {
    let row = state.races.as_ref().and_then(|races| {
        let e = state.empire(e)?;
        let species = races.race_for(e.id, e.race)?.race.species;
        let species = usize::try_from(species).ok()?;
        races.ground.race_modifiers[0].get(species)
    });
    favourites(row)
}

/// The gravity, terrain and battlefield a `RaceModifiers` row rates best.
pub(crate) fn favourites(row: Option<&[i64; RACE_COLUMNS.len()]>) -> [&'static str; 3] {
    let Some(row) = row else {
        return [""; 3];
    };
    let best = |cols: std::ops::Range<usize>| cols.min_by_key(|&c| row[c]).unwrap_or(0);
    let field = usize::try_from(row[5]).unwrap_or(0);
    [best(0..5), best(10..13), field].map(|c| RACE_COLUMNS.get(c).copied().unwrap_or_default())
}

/// The weapon or collateral panel around the point `p`, by name.
pub fn group_at(areas: &[crate::screen::Area], p: [f32; 2]) -> &'static str {
    let inside = |n: &str| areas.iter().any(|a| a.name == n && a.contains(p));
    [WEAPONS, COLLATERAL]
        .into_iter()
        .find(|n| inside(n))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_window_orders_a_landings_weapons_and_plan() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (me, them) = (EmpireId(1), EmpireId(2));
        let star = state.empire(them).unwrap().home.unwrap();
        let at = star.0 as usize;
        let planets = &state.galaxy.systems[at].as_ref().unwrap().planets;
        let orbit = planets
            .iter()
            .find(|p| p.owner == Some(them))
            .unwrap()
            .orbit;
        let soldier = ground::Trooper {
            rows: ground::UnitRows {
                kind: unit::INFANTRY,
                ..Default::default()
            },
            ..Default::default()
        };
        let force = |empire, n| ground::GroundForce {
            empire,
            units: vec![soldier; n],
            breaking: false,
            kind: 0,
            fought: false,
        };
        let fleets = &mut state.fleets.task_forces;
        let tf = fleets.iter_mut().find(|t| t.owner == me).unwrap();
        tf.star = star;
        tf.troops = vec![force(me, 3)];
        let task_force = tf.id;
        // No battle before the landing is ordered.
        assert_eq!(Window::open(&state, at, orbit, me, &[]), None);
        assert_eq!(battle(&state, at, orbit, them, &[]), None);
        let queued = vec![Command::LandTroops {
            task_force,
            star,
            orbit,
        }];
        let mut w = Window::open(&state, at, orbit, me, &queued).unwrap();
        assert!(w.attacking);
        assert_eq!(w.sides(&state, me), [Some(me), Some(them)]);
        // Infantry cannot drop from orbit, so plan 3 is left out.
        let plans = w.plans(&state, me, &queued);
        assert!(plans.len() == 20 && !plans.contains(&3));
        let strings = moo3_data::Strings::default();
        let [c, o] = w.content(&state, me, &[], &strings, &queued);
        assert_eq!(c.view.radio["ClltDmgR"], 2);
        assert!(!c.view.checks["WpnAuthR/RBtnR001"]);
        assert!(!c.view.texts["GravPrfR@0,32#2"].is_empty());
        // Our units only: theirs are not known yet.
        assert_eq!(o.tables[0].rows, [["Infantry", "3", "?"]]);
        assert_eq!(w.attacker_share(&state, me), 0.0);
        let mut press = |group, rect| w.click((group, rect), false, &state, me, &queued);
        assert_eq!(press("WpnAuthR", "RBtnR002"), None);
        assert_eq!(press("ClltDmgR", "RBtnR001"), None);
        assert_eq!(press("", "BttlPlnR"), None);
        let orders = press("", READY).unwrap();
        assert_eq!(
            orders,
            [
                Command::GroundPlan {
                    star,
                    orbit,
                    plan: 4
                },
                Command::GroundWeapons {
                    star,
                    orbit,
                    special: [false, false, true],
                    collateral: 0
                }
            ]
        );
        // Opened again, it shows what was ordered.
        let mut all = queued.clone();
        all.extend(orders);
        assert_eq!(Window::open(&state, at, orbit, me, &all).unwrap(), w);
        // Once our troops are down there, the owner has a battle too.
        let planets = &mut state.galaxy.systems[at].as_mut().unwrap().planets;
        let p = planets.iter_mut().find(|p| p.orbit == orbit).unwrap();
        p.troops = vec![force(them, 1), force(me, 2)];
        let d = Window::open(&state, at, orbit, them, &[]).unwrap();
        assert!(!d.attacking);
        assert_eq!(d.sides(&state, them), [Some(me), Some(them)]);
        assert_eq!(d.plan, 25);
        let [_, o] = w.content(&state, me, &[], &strings, &[]);
        assert_eq!(o.tables[0].rows, [["Infantry", "2", "1"]]);
    }
}
