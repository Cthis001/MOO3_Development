//! Random events (`0x6baba0`) and the power graph's rankings
//! (`0x6b9750`, `tEmpire` slot 255). See
//! `docs/reverse-engineering/random-events.md`.
//!
//! Each turn, while the galaxy ages, the events under way take their turn
//! and the finished ones end; then each empire has a one in
//! `TurnsPerEventPerEmpire` chance of making a new one. A new event
//! strikes a random empire, is good or bad by that empire's place in last
//! turn's power ranking, and is a weighted pick among the table's good or
//! bad rows. What it does depends on its class.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x67bf30: Empire power (slot 255): events::power.
// - 0x67c450: Empire slot 322: looks over the entourage for EvLdrMod and never finds one, so the
//   event does nothing (events.rs, Leader).
// - 0x67ecd0: Planet modifier effects reach the planet or its owner's planets.
// - 0x67ef00: Planet modifier effects reach the planet or its owner's planets.
// - 0x67fff0: A random event's effects, each told whose it is.
// - 0x6bafe0: A random event's effects, each told whose it is.

use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StarId, StateHasher};
use moo3_data::modifier::{parse_one, Op};
use moo3_data::rules::events::{EventRow, EventRules, PowerRules};

use crate::modifiers::{Combine, Entry};

/// The original's player slots.
pub const SLOTS: usize = 32;

/// What an event does (the effect classes of `0x9274d8`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    /// `EvEmpMod`: modifiers on the empire.
    Empire(Vec<Entry>),
    /// `EvPltMod`: modifiers on one of its planets, picked when the event
    /// strikes (none if it had none).
    Planet {
        at: Option<(StarId, u8)>,
        mods: Vec<Entry>,
    },
    /// `EvLdrMod`: modifiers on a leader. The original asks the empire
    /// for one (slot 322), which never finds any, so it does nothing.
    Leader(Vec<Entry>),
    /// `EvResApp`: that many technologies within reach become known.
    Research(i64),
    /// `EvResSab`: that many projects cost half as much again.
    Sabotage(i64),
    /// `EvCollat`: one of the empire's regions takes collateral damage
    /// of this strength (aimed at `class`).
    Collateral { strength: i64, class: i64 },
    /// `EvLdrEnt` (`tEntourageLeaderEffect`): each turn the empire hires
    /// an entourage leader (slot 4, `0x681980`, empire slot 342,
    /// `0x673340`). Only the rescued-leader special uses it.
    Hire,
    /// A class the original knows but the shipped table never uses
    /// (sector, system and building effects and the like): not ported.
    Other,
}

/// The classes the original can make (`0x67eac0`); any other makes no
/// event.
const CLASSES: [&str; 20] = [
    "EvEmpMod", "EvSctMod", "EvSysMod", "EvPltMod", "EvLdrMod", "EvResApp", "EvResFld", "EvResSab",
    "EvCollat", "EvBldDes", "EvShADly", "EvShRDly", "EvShADes", "EvShRDes", "EvGrADly", "EvGrRDly",
    "EvGrADes", "EvGrRDes", "EvTechXf", "EvLdrEnt",
];

/// The row of an event a planet special started (it has none).
pub const SPECIAL: usize = usize::MAX;

/// One event under way (`tRandomEvent`, `0x20` bytes).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Event {
    /// Its row in the loaded table (`+8`); [`SPECIAL`] for one a planet
    /// special started.
    pub row: usize,
    /// Turns left (`+4`).
    pub turns: i64,
    /// The empire it struck (`+0xc`).
    pub empire: EmpireId,
    /// Not yet past its first turn (`+0x1c`; the reports read it).
    pub first: bool,
    pub effect: Effect,
    /// The report its effect posts on its first turn (the row's `Sitrep`,
    /// the effect's `+4`; none when empty). Read from the row, so not
    /// hashed.
    pub sitrep: String,
}

/// The events under way, and last turn's power ranking.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Events {
    pub active: Vec<Event>,
    /// The game's "random events" setting (`0x9c711b`): 0 to 2, 1 by
    /// default.
    pub setting: u8,
    /// Each slot's power in the last snapshot (`tPowerGraphEntry +8`).
    pub power: [Fixed; SLOTS],
    /// Each slot's place, 1 for the strongest (`+0x108`).
    pub ranks: [u8; SLOTS],
    /// Every snapshot so far, oldest first, for the Victory screen's
    /// HISTORY graph (`tPowerGraph`, `POWERGSV`). Only shown, never read
    /// by the turn, so not hashed.
    pub history: Vec<PowerTurn>,
    /// The dead empires whose slots breakaway empires took
    /// ([`crate::GameState::found_empire`]), oldest first. Only shown, as
    /// the history, so not hashed.
    pub fallen: Vec<Fallen>,
}

/// A dead empire whose slot another took. The original forgets it; here
/// the history screens still show it. Its part of
/// [`Events::history`] is its slot's, in the snapshots from `from` up to
/// `until`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fallen {
    /// The slot it had.
    pub empire: EmpireId,
    pub name: String,
    pub race: u8,
    pub flag: u8,
    pub colour: u8,
    /// When and why it died.
    pub death: Option<crate::victory::Death>,
    pub from: usize,
    pub until: usize,
}

/// One snapshot of the power graph (`tPowerGraphEntry`), by empire id.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PowerTurn {
    /// Power (`+8`), the Score.
    pub power: [Fixed; SLOTS],
    /// Place (`+0x108`).
    pub ranks: [u8; SLOTS],
    /// The fields' average level (`+0x128`).
    pub tech: [u8; SLOTS],
    /// Planets held (`+0x148`).
    pub planets: [u32; SLOTS],
    /// The planets' average region count (`+0x1c8`).
    pub regions: [u8; SLOTS],
    /// People (`+0x1e8`), the Population Count.
    pub people: [Fixed; SLOTS],
    /// Whom each empire had met by then, a bit per empire id (the
    /// original keeps the turns of contact in its list of empires).
    pub met: [u32; SLOTS],
}

impl Default for PowerTurn {
    fn default() -> Self {
        Self {
            power: [Fixed::ZERO; SLOTS],
            ranks: [1; SLOTS],
            tech: [0; SLOTS],
            planets: [0; SLOTS],
            regions: [0; SLOTS],
            people: [Fixed::ZERO; SLOTS],
            met: [0; SLOTS],
        }
    }
}

impl Default for Events {
    fn default() -> Self {
        Self {
            active: Vec::new(),
            setting: 1,
            power: [Fixed::ZERO; SLOTS],
            ranks: [1; SLOTS],
            history: Vec::new(),
            fallen: Vec::new(),
        }
    }
}

impl Events {
    /// The first snapshot that is of the empire now in slot `id`.
    pub fn since(&self, id: EmpireId) -> usize {
        let before = self.fallen.iter().rev().find(|f| f.empire == id);
        before.map_or(0, |f| f.until)
    }

    /// Take over a save's power graph. Its newest entry is the snapshot in
    /// force (`0x6b9cf0`), so the power and places come from it.
    pub fn keep_history(&mut self, history: Vec<PowerTurn>) {
        if let Some(newest) = history.last() {
            self.power = newest.power;
            self.ranks = newest.ranks;
        }
        self.history = history;
    }
}

fn hash_entries(h: &mut StateHasher, v: &[Entry]) {
    h.u64(v.len() as u64);
    for e in v {
        h.value(e);
    }
}

impl StableHash for Event {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.row as u64);
        h.i64(self.turns);
        h.value(&self.empire);
        h.bool(self.first);
        match &self.effect {
            Effect::Empire(m) => {
                h.u8(0);
                hash_entries(h, m);
            }
            Effect::Planet { at, mods } => {
                h.u8(1);
                match at {
                    Some((s, o)) => {
                        h.bool(true);
                        h.value(s);
                        h.u8(*o);
                    }
                    None => h.bool(false),
                }
                hash_entries(h, mods);
            }
            Effect::Leader(m) => {
                h.u8(2);
                hash_entries(h, m);
            }
            Effect::Research(n) => {
                h.u8(3);
                h.i64(*n);
            }
            Effect::Sabotage(n) => {
                h.u8(4);
                h.i64(*n);
            }
            Effect::Collateral { strength, class } => {
                h.u8(5);
                h.i64(*strength);
                h.i64(*class);
            }
            Effect::Other => h.u8(6),
            Effect::Hire => h.u8(7),
        }
    }
}

impl StableHash for Events {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.setting);
        h.value(&self.active);
        for p in &self.power {
            h.value(p);
        }
        h.bytes(&self.ranks);
    }
}

/// `0x6e6210`: a whole number, or nothing.
pub(crate) fn strict(s: &str) -> Option<i64> {
    s.trim().parse().ok()
}

/// `0x418960`: comma-separated modifiers, each rolled (`0x418560`);
/// items that do not read are skipped.
fn modifiers(text: &str, rng: &mut GameRng) -> Vec<Entry> {
    text.split(',')
        .filter(|s| !s.is_empty())
        .filter_map(|item| parse_one(item).ok())
        .filter_map(|m| {
            let r = crate::diplomacy::roll(&m, rng);
            let op = match r.op {
                Op::Set => Combine::Set,
                Op::Add => Combine::Add,
                Op::Sub => Combine::Sub,
                Op::Mul => Combine::Mul,
                Op::Div => Combine::Div,
                Op::AtMost | Op::AtLeast | Op::NotEqual => return None,
            };
            Some(Entry {
                tag: r.tag,
                op,
                value: r.value,
            })
        })
        .collect()
}

/// The class's effect, read from the row's `Modifiers` (each class's slot
/// 7). `None` for a class the original cannot make.
fn make(row: &EventRow, rng: &mut GameRng) -> Option<Effect> {
    effect_of(row.class.as_str(), row.modifiers.as_str(), rng)
}

/// Whether the original can make an effect of `class` (`0x67eac0`).
pub(crate) fn known_class(class: &str) -> bool {
    CLASSES.contains(&class)
}

/// An effect by its class (`0x67eac0`), reading `text` (slot 7).
pub(crate) fn effect_of(class: &str, text: &str, rng: &mut GameRng) -> Option<Effect> {
    if !CLASSES.contains(&class) {
        return None;
    }
    Some(match class {
        "EvEmpMod" => Effect::Empire(modifiers(text, rng)),
        "EvPltMod" => Effect::Planet {
            at: None,
            mods: modifiers(text, rng),
        },
        // `0x67f150`: what comes before the `;` is not used.
        "EvLdrMod" => Effect::Leader(modifiers(
            text.split_once(';').map_or("", |(_, rest)| rest),
            rng,
        )),
        "EvResApp" => Effect::Research(strict(text).unwrap_or(0)),
        "EvResSab" => Effect::Sabotage(strict(text).unwrap_or(0)),
        "EvCollat" => {
            let (a, b) = text.split_once(',').unwrap_or((text, ""));
            Effect::Collateral {
                strength: strict(a).unwrap_or(1),
                class: strict(b).unwrap_or(1),
            }
        }
        "EvLdrEnt" => Effect::Hire,
        _ => Effect::Other,
    })
}

/// Start the event a found event special names (`0x6c5dd0`): the
/// `EffectTable` row's class reads its `Params`, the event lasts the
/// special's `duration` and strikes the finder, and it joins the events
/// under way. An unknown class starts nothing.
pub fn from_special(
    events: &mut Events,
    row: &moo3_data::rules::specials::planet::EffectRow,
    duration: i64,
    empire: EmpireId,
    rng: &mut GameRng,
) {
    if let Some(effect) = effect_of(row.class.as_str(), row.params.as_str(), rng) {
        events.active.push(Event {
            row: SPECIAL,
            turns: duration,
            empire,
            first: true,
            effect,
            sitrep: row.sitrep.clone(),
        });
    }
}

/// `0x6bb0a0`: whether the event that strikes an empire is good. The
/// further from the middle of the ranking, the likelier the luck turns
/// against the leaders and for the stragglers.
fn good_luck(rank: u8, players: i64, mult: i64, rng: &mut GameRng) -> bool {
    let x = (i64::from(rank) * 2 - players - 1) * mult;
    let r = rng.range_i64(0, 10_000_000);
    let p = 100_000_000 / (x.abs() + 20);
    if x < 0 {
        r < p
    } else {
        r >= p
    }
}

/// A row of the given luck, picked by its lottery balls (the table is
/// walked from its last row to its second: the first row never comes).
fn pick(rows: &[EventRow], good: bool, rng: &mut GameRng) -> Option<usize> {
    let mut picks = Vec::new();
    let mut total = 0;
    for i in (1..rows.len()).rev() {
        if rows[i].good == good {
            total += rows[i].balls;
            picks.push((i, total));
        }
    }
    if picks.is_empty() {
        return None;
    }
    let r = rng.range_i64(0, total);
    let k = picks[..picks.len() - 1]
        .iter()
        .position(|&(_, cum)| r < cum)
        .unwrap_or(picks.len() - 1);
    Some(picks[k].0)
}

/// `NdS`: N rolls of 1 to S, or just N when S is 1.
fn duration(row: &EventRow, rng: &mut GameRng) -> i64 {
    if row.sides == 1 {
        return row.dice;
    }
    (0..row.dice).map(|_| rng.range_i64(0, row.sides) + 1).sum()
}

/// What the events need of the galaxy.
pub struct World<'a> {
    pub rules: &'a EventRules,
    /// The empires in the game, in order of their slots.
    pub empires: &'a [EmpireId],
    /// Those of them that are dead and always get good luck: none by today's
    /// rules ([`crate::state::PastRules::events_strike_the_dead`]).
    pub dead: &'a [EmpireId],
    /// Each empire's planets, in the empire's order.
    pub planets: &'a [Vec<(StarId, u8)>],
}

/// What an event's turn does to the galaxy, carried out as it happens.
pub trait Host {
    /// The projects within reach of `empire` with `allowance`
    /// (`0x55bd10`).
    fn reach(&self, empire: EmpireId, allowance: i64) -> Vec<usize>;
    /// Make a technology known at once (`0x55fdf0`).
    fn complete(&mut self, empire: EmpireId, app: usize);
    /// Raise a project's cost by half (`0x55fd80`).
    fn sabotage(&mut self, empire: EmpireId, app: usize);
    /// How many regions a planet has.
    fn regions(&self, at: (StarId, u8)) -> usize;
    /// Hire an entourage leader at once (empire slot 342, `0x673340`).
    fn hire(&mut self, empire: EmpireId, rng: &mut GameRng) {
        let _ = (empire, rng);
    }
    /// Change a leader drawn from the empire's entourage (`0x67efd0`), and
    /// give its name; nothing when it has none.
    fn strike_leader(
        &mut self,
        empire: EmpireId,
        mods: &[Entry],
        rng: &mut GameRng,
    ) -> Option<String> {
        let _ = (empire, mods, rng);
        None
    }
    /// Post a situation report.
    fn report(&mut self, report: crate::reports::Report) {
        let _ = report;
    }
    /// The application id of project `app`, for a report.
    fn tech_id(&self, app: usize) -> Option<String> {
        let _ = app;
        None
    }
    /// The empire's capital planet (empire slot 85), for a report.
    fn capital(&self, empire: EmpireId) -> Option<(StarId, u8)> {
        let _ = empire;
        None
    }
    /// Who holds a planet now.
    fn owner(&self, at: (StarId, u8)) -> Option<EmpireId>;
    /// Collateral damage to a region (region slot 64).
    fn collateral(
        &mut self,
        at: (StarId, u8),
        region: usize,
        strength: i64,
        class: i64,
        rng: &mut GameRng,
    );
}

/// The start of `0x6baba0`: each event under way, last first, takes its
/// turn (slot 4 of its effects), loses one turn left and ends at none.
/// Research and collateral effects act here, so they come the turn after
/// the event strikes.
///
/// On its first turn an event with a report posts it (each effect's slot 4
/// with the first-turn flag): empire modifiers to the empire, with its
/// capital, and planet modifiers to whoever holds the planet by then, with
/// the planet (both `0x67ebc0`); research and sabotage once for each project
/// with its technology (`0x67f1e0`, `0x67f9f0`); collateral damage with the
/// planet hit (`0x67fe00`), and none when there was nothing to hit; leader
/// modifiers with the leader they struck (`0x67efd0`), and none when the empire
/// has none. The entourage posts none here.
pub fn tick(
    events: &mut Events,
    planets: &[Vec<(StarId, u8)>],
    host: &mut dyn Host,
    rng: &mut GameRng,
) {
    for i in (0..events.active.len()).rev() {
        let e = events.active[i].empire;
        let sitrep = (events.active[i].first && !events.active[i].sitrep.is_empty())
            .then(|| events.active[i].sitrep.clone());
        let planet = |(star, orbit)| crate::reports::Value::Planet { star, orbit };
        let post = |host: &mut dyn Host, to: EmpireId, v: Option<crate::reports::Value>| {
            if let Some(kind) = &sitrep {
                let mut r = crate::reports::Report::new(to, kind.as_str());
                r.value1 = v;
                host.report(r);
            }
        };
        match &events.active[i].effect {
            Effect::Empire(_) => {
                let capital = host.capital(e).map(planet);
                post(host, e, capital);
            }
            Effect::Planet { at: Some(at), .. } => {
                if let Some(owner) = host.owner(*at) {
                    post(host, owner, Some(planet(*at)));
                }
            }
            Effect::Research(n) | Effect::Sabotage(n) => {
                let n = *n;
                let research = matches!(events.active[i].effect, Effect::Research(_));
                let list = host.reach(e, if research { 5 } else { 1 });
                for _ in 0..n.max(0) {
                    if list.is_empty() {
                        break;
                    }
                    let k = list[rng.range_i64(0, list.len() as i64) as usize];
                    if research {
                        host.complete(e, k);
                    } else {
                        host.sabotage(e, k);
                    }
                    let tech = host.tech_id(k).map(crate::reports::Value::Tech);
                    post(host, e, tech);
                }
            }
            Effect::Collateral { strength, class } => {
                let (strength, class) = (*strength, *class);
                let own = planets.get(e.0 as usize).map_or(&[][..], Vec::as_slice);
                if !own.is_empty() {
                    let at = own[rng.range_i64(0, own.len() as i64) as usize];
                    let n = host.regions(at);
                    if n > 0 {
                        let region = rng.range_i64(0, n as i64) as usize;
                        host.collateral(at, region, strength, class, rng);
                        post(host, e, Some(planet(at)));
                    }
                }
            }
            Effect::Leader(mods) => {
                if let Some(name) = host.strike_leader(e, mods, rng) {
                    post(host, e, Some(crate::reports::Value::Leader(name)));
                }
            }
            Effect::Hire => host.hire(e, rng),
            _ => {}
        }
        let ev = &mut events.active[i];
        ev.first = false;
        ev.turns -= 1;
        if ev.turns < 1 {
            events.active.remove(i);
        }
    }
}

/// The rest of `0x6baba0`: new events. Each empire in the game has a one in
/// `TurnsPerEventPerEmpire` chance (`0x6bb140`); each event strikes a
/// random empire, rolls its luck and its row, reads its effect, rolls its
/// duration and picks its target (a planet for planet modifiers).
pub fn strike(events: &mut Events, world: &World<'_>, rng: &mut GameRng) {
    let rules = world.rules;
    let players = world.empires.len() as i64;
    let every = rules.turns_per_event(events.setting);
    let count = (0..players)
        .filter(|_| rng.range_i64(0, every) == 0)
        .count();
    for _ in 0..count {
        let empire = world.empires[rng.range_i64(0, players) as usize];
        let slot = empire.0 as usize;
        let rank = events.ranks.get(slot).copied().unwrap_or(1);
        let good = world.dead.contains(&empire) || good_luck(rank, players, rules.pgraph_mult, rng);
        let Some(row) = pick(&rules.rows, good, rng) else {
            return;
        };
        let def = &rules.rows[row];
        let Some(mut effect) = make(def, rng) else {
            continue;
        };
        let turns = duration(def, rng);
        if let Effect::Planet { at, .. } = &mut effect {
            let own = world.planets.get(slot).map_or(&[][..], Vec::as_slice);
            if !own.is_empty() {
                *at = Some(own[rng.range_i64(0, own.len() as i64) as usize]);
            }
        }
        events.active.push(Event {
            row,
            turns,
            empire,
            first: true,
            effect,
            sitrep: def.sitrep.clone(),
        });
    }
}

/// `0x6baf20`: the modifiers the events put on an empire this turn.
pub fn empire_effects(events: &Events, empire: EmpireId) -> Vec<Entry> {
    let mut out = Vec::new();
    for ev in events.active.iter().rev() {
        if let (Effect::Empire(m), true) = (&ev.effect, ev.empire == empire) {
            out.extend_from_slice(m);
        }
    }
    out
}

/// `0x6baf20`: the modifiers the events put on a planet this turn.
pub fn planet_effects(events: &Events, at: (StarId, u8)) -> Vec<Entry> {
    let mut out = Vec::new();
    for ev in events.active.iter().rev() {
        if let Effect::Planet { at: Some(p), mods } = &ev.effect {
            if *p == at {
                out.extend_from_slice(mods);
            }
        }
    }
    out
}

/// What counts toward an empire's power.
#[derive(Debug, Clone, Default)]
pub struct Holdings {
    /// The people on its planets whose race number is its own, whatever
    /// their species.
    pub race: Fixed,
    /// Those of them of its own species.
    pub species: Fixed,
    /// The rest of the people on its planets.
    pub others: Fixed,
    /// The highest levels known (`+0x11`) of the fields of the schools
    /// [`POWER_SCHOOLS`], added up.
    pub levels: i64,
    pub treasury: i64,
    /// The hull numbers of its ships whose mission is under
    /// [`POWER_MISSIONS`], added up.
    pub hulls: i64,
    /// Its ground units by type, in its pool and in its forces.
    pub units: [i64; crate::ground::unit::COUNT],
    /// Its planets' `PlanShld` and bases, added up.
    pub shields: i64,
    pub bases: i64,
}

/// The schools whose field levels count toward the power (`0x67bf30`).
pub const POWER_SCHOOLS: [&str; 3] = ["PS", "EN", "MC"];

/// Ship missions below this count toward the power (`0x678e90`).
pub const POWER_MISSIONS: u32 = 7;

/// `tEmpire` slot 255 (`0x67bf30`): an empire's power. People with its own
/// race number count `RacePopMult` and, of its species too,
/// `SpeciesPopMult` more (others `NonRacePopMult`); then the field levels, the treasury over `TreasuryDiv`,
/// the hull numbers, its ground units through the `UnitValues` chain
/// (which multiplies each running sum by the next type's value instead of
/// each count by its own), and its planets' shields and bases.
pub fn power(rules: &PowerRules, h: &Holdings) -> Fixed {
    let [race, species, others, div] = rules.mods;
    let mut total = h.race * race + h.species * species + h.others * others;
    total += Fixed::from_int(h.levels);
    total += Fixed::from_int(h.treasury)
        .checked_div(div)
        .unwrap_or(Fixed::ZERO);
    total += Fixed::from_int(h.hulls);
    let u = &rules.units;
    let n = &h.units;
    let mut chain = Fixed::from_int(n[0]) * u[1];
    for k in 1..5 {
        chain = (chain + Fixed::from_int(n[k])) * u[k + 1];
    }
    chain = (chain + Fixed::from_int(n[6] + n[7] + n[10])) * u[6];
    total + chain + Fixed::from_int(h.shields) * u[7] + Fixed::from_int(h.bases) * u[8]
}

/// `0x6ba140`: each slot's place, one more than the slots with strictly
/// more power.
pub fn rank(power: &[Fixed; SLOTS]) -> [u8; SLOTS] {
    let mut out = [1u8; SLOTS];
    for (i, r) in out.iter_mut().enumerate() {
        *r += power.iter().filter(|p| **p > power[i]).count() as u8;
    }
    out
}

/// Take the power snapshot (`0x6b9750`): every slot in the game, the rest
/// at 0.
pub fn snapshot(events: &mut Events, rules: &PowerRules, holdings: &[Option<Holdings>]) {
    events.power = [Fixed::ZERO; SLOTS];
    for (i, h) in holdings.iter().enumerate().take(SLOTS) {
        if let Some(h) = h {
            events.power[i] = power(rules, h);
        }
    }
    events.ranks = rank(&events.power);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::Tag;

    #[derive(Default)]
    struct Log(Vec<String>);

    impl Host for Log {
        fn reach(&self, e: EmpireId, allowance: i64) -> Vec<usize> {
            if e.0 == 0 {
                assert_eq!(allowance, 5);
                vec![7]
            } else {
                assert_eq!(allowance, 1);
                vec![4, 9]
            }
        }
        fn complete(&mut self, e: EmpireId, app: usize) {
            self.0.push(format!("complete {} {app}", e.0));
        }
        fn sabotage(&mut self, e: EmpireId, app: usize) {
            self.0.push(format!("sabotage {} {app}", e.0));
        }
        fn regions(&self, _: (StarId, u8)) -> usize {
            3
        }
        fn collateral(
            &mut self,
            at: (StarId, u8),
            region: usize,
            strength: i64,
            _class: i64,
            _rng: &mut GameRng,
        ) {
            assert!(region < 3);
            assert_eq!(strength, 5);
            self.0
                .push(format!("collateral {} {} {region}", at.0 .0, at.1));
        }
        fn report(&mut self, r: crate::reports::Report) {
            self.0
                .push(format!("report {} {} {:?}", r.empire.0, r.kind, r.value1));
        }
        fn tech_id(&self, app: usize) -> Option<String> {
            Some(format!("T{app}"))
        }
        fn capital(&self, e: EmpireId) -> Option<(StarId, u8)> {
            Some((StarId(e.0 + 20), 1))
        }
        fn owner(&self, at: (StarId, u8)) -> Option<EmpireId> {
            // Star 4's planet has gone over to empire 0.
            Some(EmpireId(u32::from(at.0 .0 != 4)))
        }
    }

    fn row(name: &str, good: bool, balls: i64, class: &str, mods: &str) -> EventRow {
        EventRow {
            name: name.into(),
            sitrep: name.into(),
            good,
            deck: 0,
            dice: 2,
            sides: 6,
            balls,
            class: class.into(),
            modifiers: mods.into(),
        }
    }

    fn rules() -> EventRules {
        EventRules {
            rows: vec![
                row("Never", true, 1000, "EvResApp", "1"),
                row(
                    "Boom",
                    true,
                    10,
                    "EvEmpMod",
                    "TTperPop*=1.5,PositvDP+=(1:6)",
                ),
                row("Bust", false, 10, "EvPltMod", "MineEff*=.5"),
                row("Quake", false, 10, "EvCollat", "60,1"),
            ],
            frequency: vec![20, 1, 6],
            pgraph_mult: 5,
            ifp_mult: 5,
        }
    }

    #[test]
    fn luck_turns_against_the_leaders() {
        let mut rng = GameRng::new(1);
        let mut top = 0;
        let mut bottom = 0;
        for _ in 0..2000 {
            top += i32::from(good_luck(1, 8, 5, &mut rng));
            bottom += i32::from(good_luck(8, 8, 5, &mut rng));
        }
        assert!(top < 600 && bottom > 1400, "{top} {bottom}");
    }

    #[test]
    fn the_first_row_never_comes() {
        let r = rules();
        let mut rng = GameRng::new(2);
        for _ in 0..200 {
            assert_eq!(pick(&r.rows, true, &mut rng), Some(1));
            assert!(matches!(pick(&r.rows, false, &mut rng), Some(2 | 3)));
        }
    }

    #[test]
    fn events_strike_last_and_end() {
        let r = rules();
        let mut ev = Events::default();
        let planets = vec![vec![(StarId(3), 2)], vec![]];
        let world = World {
            rules: &r,
            empires: &[EmpireId(0), EmpireId(1)],
            dead: &[],
            planets: &planets,
        };
        let mut rng = GameRng::new(5);
        // The setting gives one in 1: every slot makes an event.
        strike(&mut ev, &world, &mut rng);
        assert_eq!(ev.active.len(), 2);
        for e in &ev.active {
            assert!((2..=12).contains(&e.turns));
            match &e.effect {
                Effect::Empire(m) => {
                    assert_eq!(m[0].tag, Tag::new("TTperPop"));
                    let dp = m[1].value.trunc();
                    assert!((1..6).contains(&dp));
                    assert_eq!(empire_effects(&ev, e.empire).len(), 2);
                }
                Effect::Planet { at, mods } => match at {
                    Some(at) => {
                        assert_eq!(e.empire, EmpireId(0));
                        assert_eq!(planet_effects(&ev, *at), *mods);
                    }
                    // Empire 1 has no planet to strike.
                    None => assert_eq!(e.empire, EmpireId(1)),
                },
                Effect::Collateral { strength, class } => assert_eq!((*strength, *class), (60, 1)),
                other => panic!("{other:?}"),
            }
        }
        let mut host = Log::default();
        for _ in 0..12 {
            tick(&mut ev, &planets, &mut host, &mut rng);
        }
        assert!(ev.active.is_empty());
    }

    #[test]
    fn only_empires_in_the_game_are_struck() {
        let r = rules();
        let planets = vec![Vec::new(); 4];
        let struck = |seed, empires: &[EmpireId], dead: &[EmpireId]| {
            let mut ev = Events::default();
            let world = World {
                rules: &r,
                empires,
                dead,
                planets: &planets,
            };
            // One in 1: as many events as empires.
            strike(&mut ev, &world, &mut GameRng::new(seed));
            ev.active
        };
        let all = [0, 1, 2, 3].map(EmpireId);
        let living = [0, 3].map(EmpireId);
        for seed in 0..20 {
            let events = struck(seed, &living, &[]);
            assert_eq!(events.len(), 2);
            assert!(events.iter().all(|e| living.contains(&e.empire)));
        }
        // By the rules until protocol 61 the dead get good events.
        let events = struck(5, &all, &all);
        assert_eq!(events.len(), 4);
        assert!(events.iter().all(|e| r.rows[e.row].good));
    }

    #[test]
    fn events_come_as_often_as_the_table_says() {
        let r = EventRules {
            frequency: vec![20, 10, 6],
            ..rules()
        };
        let empires: Vec<EmpireId> = (0..9).map(EmpireId).collect();
        let world = World {
            rules: &r,
            empires: &empires,
            dead: &[],
            planets: &vec![Vec::new(); 9],
        };
        for (setting, every) in [(0, 20), (1, 10), (2, 6)] {
            let mut ev = Events {
                setting,
                ..Events::default()
            };
            let mut rng = GameRng::new(3);
            let turns = 20_000;
            for _ in 0..turns {
                strike(&mut ev, &world, &mut rng);
            }
            let mine = ev.active.iter().filter(|e| e.empire.0 == 1).count();
            let expected = turns / every;
            assert!(mine.abs_diff(expected) < expected / 8, "{setting}: {mine}");
        }
    }

    #[test]
    fn research_and_quakes_act_on_their_turn() {
        let mut ev = Events::default();
        for (n, effect) in [
            (0, Effect::Research(1)),
            (1, Effect::Sabotage(2)),
            (
                0,
                Effect::Collateral {
                    strength: 5,
                    class: 1,
                },
            ),
        ] {
            ev.active.push(Event {
                row: 1,
                turns: 1,
                empire: EmpireId(n),
                first: true,
                effect,
                sitrep: String::new(),
            });
        }
        let planets = vec![vec![(StarId(3), 2)], vec![]];
        let mut host = Log::default();
        let mut rng = GameRng::new(9);
        tick(&mut ev, &planets, &mut host, &mut rng);
        assert!(ev.active.is_empty());
        assert_eq!(host.0.len(), 4);
        assert!(host.0[0].starts_with("collateral 3 2 "), "{:?}", host.0);
        assert!(host.0[1] == "sabotage 1 4" || host.0[1] == "sabotage 1 9");
        assert_eq!(host.0[3], "complete 0 7");
    }

    #[test]
    fn events_report_on_their_first_turn() {
        use crate::reports::Value;
        let mut ev = Events::default();
        for (n, effect) in [
            (0, Effect::Research(1)),
            (
                1,
                Effect::Planet {
                    at: Some((StarId(3), 2)),
                    mods: Vec::new(),
                },
            ),
            (
                0,
                Effect::Collateral {
                    strength: 5,
                    class: 1,
                },
            ),
            (1, Effect::Empire(Vec::new())),
            (
                1,
                Effect::Planet {
                    at: Some((StarId(4), 1)),
                    mods: Vec::new(),
                },
            ),
            // Nothing of empire 2's to hit, so nothing to tell.
            (
                2,
                Effect::Collateral {
                    strength: 5,
                    class: 1,
                },
            ),
            (0, Effect::Leader(Vec::new())),
        ] {
            ev.active.push(Event {
                row: 1,
                turns: 2,
                empire: EmpireId(n),
                first: true,
                effect,
                sitrep: format!("Ev{n}"),
            });
        }
        let planets = vec![vec![(StarId(3), 2)], vec![]];
        let mut host = Log::default();
        let mut rng = GameRng::new(9);
        tick(&mut ev, &planets, &mut host, &mut rng);
        let reports: Vec<&String> = host.0.iter().filter(|l| l.starts_with("report")).collect();
        // Last first. A planet's event goes to who holds it now, an empire's
        // has the capital, and the collateral damage has the planet hit.
        let planet = |star, orbit| {
            Some(Value::Planet {
                star: StarId(star),
                orbit,
            })
        };
        let tech = Some(Value::Tech("T7".into()));
        assert_eq!(
            reports,
            [
                &format!("report 0 Ev1 {:?}", planet(4, 1)),
                &format!("report 1 Ev1 {:?}", planet(21, 1)),
                &format!("report 0 Ev0 {:?}", planet(3, 2)),
                &format!("report 1 Ev1 {:?}", planet(3, 2)),
                &format!("report 0 Ev0 {tech:?}"),
            ]
        );
        // Not again on the second turn.
        host.0.clear();
        tick(&mut ev, &planets, &mut host, &mut rng);
        assert!(host.0.iter().all(|l| !l.starts_with("report")));
    }

    #[test]
    fn a_loaded_history_gives_the_places_in_force() {
        let mut old = PowerTurn::default();
        old.ranks[1] = 9;
        let mut new = PowerTurn::default();
        new.power[1] = Fixed::from_int(15);
        new.ranks[1] = 4;
        let mut events = Events::default();
        events.ranks[1] = 7;
        // With nothing saved, the figures worked out stay.
        events.keep_history(Vec::new());
        assert_eq!(events.ranks[1], 7);
        events.keep_history(vec![old, new]);
        assert_eq!(events.ranks[1], 4);
        assert_eq!(events.power[1], Fixed::from_int(15));
        assert_eq!(events.history.len(), 2);
    }

    #[test]
    fn power_counts_people_money_and_the_unit_chain() {
        let rules = PowerRules {
            mods: [4, 2, 1, 100].map(Fixed::from_int),
            units: [1, 1, 2, 1, 1, 1, 3, 1, 1].map(Fixed::from_int),
        };
        let mut h = Holdings {
            species: Fixed::from_int(10),
            race: Fixed::from_int(10),
            treasury: 250,
            ..Default::default()
        };
        assert_eq!(
            power(&rules, &h),
            Fixed::from_int(60) + Fixed::from_ratio(5, 2).unwrap()
        );
        h.species = Fixed::ZERO;
        h.race = Fixed::ZERO;
        h.treasury = 0;
        // ((((1 x 1 + 1) x 2 + 0) x 1 + 0) x 1 + 0) x 1 + 1) x 3 = 15
        h.units[0] = 1;
        h.units[1] = 1;
        h.units[10] = 1;
        assert_eq!(power(&rules, &h), Fixed::from_int(15));
        // Field levels, hulls and bases count 1 each here, others' people
        // once and shields by their own value.
        h.levels = 2;
        h.hulls = 3;
        h.others = Fixed::from_int(4);
        h.shields = 1;
        h.bases = 5;
        assert_eq!(power(&rules, &h), Fixed::from_int(30));
        let mut p = [Fixed::ZERO; SLOTS];
        p[0] = Fixed::from_int(5);
        p[1] = Fixed::from_int(9);
        p[2] = Fixed::from_int(5);
        let r = rank(&p);
        assert_eq!(&r[..4], &[2, 1, 2, 4]);
    }
}
