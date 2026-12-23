//! The star system screen (plan 7.12, QA v11): what a double click on a
//! star opens over the map (`0x4897b0` zooms in and makes the system view,
//! `tSysViewSurveyMode`, `0x4919f0`). The view draws the star, an orbit
//! ring for each planet and the planets on them with their names
//! (`0x492190`), and lays `SystemLevel_Main_Panel` along the bottom with
//! its SURVEY and FORCES tabs (`0x58bcd0`).
//!
//! SURVEY (`0x588f20`) shows the picked planet in
//! `SystemSurvey_PlanetInfo_Panel` (the player's planets and no one's) or
//! `SystemSurvey_PlanetInfoOther_Panel` (another empire's), filled by
//! `0x48ea50`, and the economics of the player's own planet in
//! `SystemSurvey_PlanetEcon_Panel` (`0x58bee0`). FORCES (`0x58b6e0`) lays
//! `SystemForces_TaskForces_Panel` on the right with MY FORCES
//! (`0x58b060`) or OTHER FORCES (`0x58b430`) inside it, each a list of
//! task forces and system ships (`0x58a290`), and the planet's forces in
//! `SystemForces_PlanetInfo_Panel` (`0x48f800`).
//!
//! Everything here reads the game's state; `main.rs` draws it.

use crate::main_screen::{planet_name, Names, ScreenContent, Table};
use moo3_core::{EmpireId, ShipId, StarId, TaskForceId};
use moo3_sim::{Command, GameState};

/// The map's rect (`StarDspR` of `MainUI_Screen`): the system screen's
/// panels are laid out from its corner, as the original attaches them to it.
pub const AREA_AT: [f32; 2] = [2.0, 22.0];
pub const AREA_SIZE: [f32; 2] = [796.0, 533.0];

/// Where the star sits: the map's top-left corner. The ring pictures
/// (`orbitring01` to `orbitring08`, `Graphics/UI/System`) are quarter
/// circles round that corner, the outermost as big as the map.
pub const STAR_AT: [f32; 2] = AREA_AT;

/// The tab bar and its tabs.
pub const MAIN_PANEL: &str = "SystemLevel_Main_Panel";
pub const SURVEY_TAB: &str = "SrveyMdR";
pub const FORCES_TAB: &str = "FrcesMdR";

/// SURVEY's panels.
pub const PLANET_INFO: &str = "SystemSurvey_PlanetInfo_Panel";
pub const PLANET_INFO_OTHER: &str = "SystemSurvey_PlanetInfoOther_Panel";
pub const SUN_INFO: &str = "SystemLevel_SunInfo_Panel";
pub const ECONOMICS: &str = "SystemSurvey_PlanetEcon_Panel";

/// FORCES' panels and buttons.
pub const TASK_FORCES: &str = "SystemForces_TaskForces_Panel";
pub const MY_FORCES: &str = "SystemForces_MyForces_Panel";
pub const OTHER_FORCES: &str = "SystemForces_EnemyForces_Panel";
pub const FORCES_PLANET: &str = "SystemForces_PlanetInfo_Panel";
pub const FORCE_TEMPLATE: &str = "SystemForces_TaskForce_Template";
/// The box MY FORCES and OTHER FORCES go in (`TFComndP`), and its tabs.
pub const FORCES_BOX: &str = "TFComndP";
pub const MY_TAB: &str = "2MyFrcsR";
pub const OTHER_TAB: &str = "2EnFrcsR";
pub const TO_CREATION: &str = "GoTFCreR";
pub const GROUND_TRANSPORT: &str = "GoGTrnsR";
pub const DISBAND: &str = "DsbndTFR";
pub const SEND_COLONY: &str = "CColonyR";
pub const SEND_OUTPOST: &str = "COutpstR";
pub const SET_MIGRATION: &str = "SetMigrR";
/// The list's box and the picked force's details.
pub const FORCE_LIST: &str = "TFrcsRct";
pub const FORCE_INFO: &str = "TFrcInfR";
/// An entry of the list is 79 by 79, two to a row (`0x58a290` adds a
/// row's height every second entry).
pub const FORCE_STEP: f32 = 79.0;
pub const FORCE_ICON: &str = "TFrcIcnR";

/// What a greyed button's words look like (the original greys a disabled
/// `tCallBackButtonInt32`, `+0x8c`).
pub const GREYED: [u8; 3] = [110, 110, 110];

/// The pictures of a task force's formation and of a system ship, by
/// species group (`0x588e50`, `0x588ed0`, tables at `0x9124cc`): Humanoid,
/// Ethereal, Geodic, Cybernetic, Ithkul, Harvester, Insectoid, Sauri.
const SPECIES: [&str; 8] = ["Hum", "Eth", "Geo", "Cyb", "Ith", "Har", "Ins", "Sau"];
/// The system ships' picture of the Ithkul is spelt `IchSysShip`.
const SYSTEM_SHIP: [&str; 8] = [
    "HumSysShip",
    "EthSysShip",
    "GeoSysShip",
    "CybSysShip",
    "IchSysShip",
    "HarSysShip",
    "InsSysShip",
    "SauSysShip",
];
/// A mission's icon (`0x4d6590`, table at `0x905e00`); system ships have
/// `icon_tf_SysShips`.
pub const MISSION_ICONS: [&str; 8] = [
    "icon_tf_LngRngAtk",
    "icon_tf_ShtRngAtk",
    "icon_tf_IndrctFire",
    "icon_tf_Carrier",
    "icon_tf_Recon",
    "icon_tf_Transport",
    "icon_tf_Colony",
    "icon_tf_Outpost",
];
pub const SYSTEM_SHIP_ICON: &str = "icon_tf_SysShips";

/// One of the forces a FORCES list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Force {
    TaskForce(TaskForceId),
    /// A ship in no task force: the original's system ships.
    Ship(ShipId),
}

/// The system screen's state: the star, the picked planet (by orbit; none
/// is the star itself), the tab, and FORCES' choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemView {
    pub star: usize,
    pub planet: Option<u8>,
    pub forces: bool,
    pub others: bool,
    pub picked: Option<Force>,
}

impl SystemView {
    /// The screen as a double click opens it: on SURVEY (`0x58bcd0`), with
    /// the viewer's first planet in the system picked
    /// (`tSysViewSurveyMode_v12`, `0x491f80`: the empire's presence's
    /// `+0x1c`), or none.
    pub fn open(state: &GameState, star: usize, viewer: Option<EmpireId>) -> SystemView {
        let planet = viewer.and_then(|v| {
            let system = state.galaxy.systems.get(star)?.as_ref()?;
            system
                .planets
                .iter()
                .filter(|p| p.owner == Some(v))
                .map(|p| p.orbit)
                .min()
        });
        SystemView {
            star,
            planet,
            forces: false,
            others: false,
            picked: None,
        }
    }
}

fn star_id(star: usize) -> StarId {
    StarId(u32::try_from(star).unwrap_or(u32::MAX))
}

fn planet_at(
    state: &GameState,
    star: usize,
    orbit: u8,
) -> Option<(usize, &moo3_sim::system::Planet)> {
    state
        .galaxy
        .systems
        .get(star)?
        .as_ref()?
        .planets
        .iter()
        .enumerate()
        .find(|(_, p)| p.orbit == orbit)
}

/// Who holds a planet as `viewer` knows it.
fn seen_owner(p: &moo3_sim::system::Planet, viewer: Option<EmpireId>) -> Option<EmpireId> {
    match viewer {
        Some(v) => moo3_sim::fog::view(p, v).surface.and_then(|s| s.owner),
        None => p.owner,
    }
}

/// A planet in the orbit view: where it is drawn and what with.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitSpot {
    pub orbit: u8,
    /// Which ring picture (`orbitring01` to `orbitring08`): the orbit's
    /// place among the system's eight (`0x492190` counts them 1 to 8).
    pub ring: usize,
    /// The planet's centre and how wide it is drawn, in screen pixels.
    pub centre: [f32; 2],
    pub diameter: f32,
    pub name: String,
    /// Its holder as the viewer knows it, for the ring's and the name's
    /// colour: its owner, or on a planet nobody owns the one empire with
    /// people there, or the viewer if it is one of several.
    pub owner: Option<EmpireId>,
    /// Several empires have people there, none of them the viewer: drawn
    /// in the contested grey.
    pub contested: bool,
    pub size: u8,
}

/// The ring picture's name for ring `n` (`orbitring%02d`).
pub fn ring_picture(n: usize) -> String {
    format!("orbitring{n:02}")
}

/// The picked planet's marker (`0x48fb00`): small under size 4, medium
/// under 8, else large.
pub fn target_picture(size: u8) -> &'static str {
    match size {
        0..=3 => "target_sysSML0001",
        4..=7 => "target_sysMED0001",
        _ => "target_sysLRG0001",
    }
}

/// How wide a planet of `size` (1 to 12 regions) is drawn.
pub fn planet_diameter(size: u8) -> f32 {
    14.0 + 3.0 * f32::from(size.min(12))
}

/// The angle down from the map's top edge each planet is drawn at: the
/// original puts every planet at the camera's angle (`0x492190`, `fpatan`
/// of the camera's place), so they lie on one line out from the star.
/// This angle keeps the eighth orbit's planet above the tab bar and clear
/// of the SURVEY tab's panels.
pub const PLANET_ANGLE: f32 = 0.58;

/// Ring `n`'s radius on the screen: the original's `0x33 + 0x5f * n`
/// (`0x492190`), which is also how far the arc of picture
/// `orbitring0n` is from its corner.
pub fn ring_radius(n: usize) -> f32 {
    51.0 + 95.0 * n as f32
}

/// The planets of `star` as the orbit view draws them, each on the ring
/// of its orbit (1 to 8). An unexplored system shows no planets.
pub fn orbit_spots(state: &GameState, star: usize, viewer: Option<EmpireId>) -> Vec<OrbitSpot> {
    let explored = viewer.is_none_or(|v| state.fog.is_explored(v, star_id(star)));
    let Some(system) = state.galaxy.systems.get(star).and_then(Option::as_ref) else {
        return Vec::new();
    };
    if !explored {
        return Vec::new();
    }
    let (sin, cos) = PLANET_ANGLE.sin_cos();
    system
        .planets
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.body.destroyed)
        .map(|(index, p)| {
            let ring = usize::from(p.orbit).clamp(1, 8);
            let r = ring_radius(ring);
            // Who has people on a planet nobody owns, once the viewer has
            // seen its surface.
            let seen =
                viewer.is_none_or(|v| moo3_sim::fog::scan(p, v) >= moo3_sim::fog::Scan::Surface);
            let settlers = if seen { p.settlers() } else { Vec::new() };
            let ours = viewer.filter(|v| settlers.contains(v));
            let holder = match settlers.as_slice() {
                [one] => Some(*one),
                _ => ours,
            };
            OrbitSpot {
                orbit: p.orbit,
                ring,
                centre: [STAR_AT[0] + r * cos, STAR_AT[1] + r * sin],
                diameter: planet_diameter(p.body.size),
                name: crate::scene::held_words(
                    &planet_name(state, star, index),
                    settlers.len() > 1 && ours.is_some(),
                    !settlers.is_empty(),
                ),
                owner: seen_owner(p, viewer).or(holder),
                contested: settlers.len() > 1 && ours.is_none(),
                size: p.body.size,
            }
        })
        .collect()
}

/// The planet under `q`, if any.
pub fn planet_under(spots: &[OrbitSpot], q: [f32; 2]) -> Option<u8> {
    spots
        .iter()
        .find(|s| {
            let r = (s.diameter / 2.0).max(9.0);
            (q[0] - s.centre[0]).hypot(q[1] - s.centre[1]) <= r
        })
        .map(|s| s.orbit)
}

/// Whether `q` is on the star (`SunButnR`), in the map's corner.
pub fn on_star(q: [f32; 2]) -> bool {
    (q[0] - STAR_AT[0]).hypot(q[1] - STAR_AT[1]) <= 45.0
}

fn word(names: &Names, key: &str, or: &str) -> String {
    names.strings.get(key).unwrap_or(or).to_owned()
}

fn unknown(names: &Names) -> String {
    word(names, "PIFUNKWN", "Unknown")
}

fn none(names: &Names) -> String {
    word(names, "CMNNONE2", "None")
}

pub(crate) fn list_word(names: &Names, list: &str, n: usize) -> Option<String> {
    names.strings.list(list).and_then(|l| l.get(n).cloned())
}

/// A race's name in the game's words, as `0x6cae40` returns it from the
/// race table `0x6c9c00` loads (at `0x6ca3ff`): of the eight species one
/// may play, an item of the string list `RACE0` to `RACE7`; of the others
/// the string `RACE_`, the species in two digits and the race in one
/// (`RACE_190`, the New Orions' "Antaran").
pub fn race_name(names: &Names, species: i64, race: i64) -> Option<String> {
    race_word(&names.strings, species, race)
}

/// [`race_name`] from the game's strings alone.
pub fn race_word(strings: &moo3_data::Strings, species: i64, race: i64) -> Option<String> {
    let own = if species < 8 {
        let list = strings.list(&format!("RACE{species}"));
        list.and_then(|l| l.get(usize::try_from(race).ok()?))
            .map(String::as_str)
    } else {
        strings.get(&format!("RACE_{species:02}{race}"))
    };
    own.map(|w| w.trim().to_owned())
}

/// The name of an empire's race: [`race_name`]'s, or without the game's
/// strings the rules' own, whose row for the New Orions is not named
/// after the Antarans.
pub fn empire_race(state: &GameState, names: &Names, id: EmpireId) -> Option<String> {
    let e = state.empire(id)?;
    let race = state.races.as_ref()?.race_for(id, e.race)?.race;
    let plain = || match race.species {
        moo3_sim::empire::ELDER_SPECIES => "Antaran".to_owned(),
        _ => race.name.clone(),
    };
    Some(race_name(names, race.species, race.race).unwrap_or_else(plain))
}

/// What SURVEY shows: the panel's layout name and its texts. With no
/// planet picked it is the star's (`SystemLevel_SunInfo_Panel`).
pub fn survey_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
) -> Option<(&'static str, ScreenContent)> {
    let Some(orbit) = view.planet else {
        return Some((SUN_INFO, sun_content(state, view.star)?));
    };
    let (index, p) = planet_at(state, view.star, orbit)?;
    let owner = seen_owner(p, viewer);
    // `0x48ea50`: the player's and no one's planets have the panel with
    // income and shipyard; another empire's the one saying who holds it.
    let own = owner.is_none() || owner == viewer;
    let layout = if own { PLANET_INFO } else { PLANET_INFO_OTHER };
    let mine = viewer.is_some() && owner == viewer;
    let mut c = ScreenContent::default();
    // The title keeps its layout place, 15 down: the middle of the
    // panel's black bar (plan 7.14, E1).
    let t = &mut c.view.texts;
    t.insert("PlntInfo".into(), planet_name(state, view.star, index));
    if !own {
        let who = owner
            .and_then(|o| state.empire(o))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| unknown(names));
        t.insert("CtrldByR#2".into(), who);
    }
    let b = &p.body;
    let rules = state.races.as_deref();
    let info = viewer
        .and_then(|v| state.empire(v))
        .zip(rules)
        .and_then(|(e, r)| r.race_for(e.id, e.race));
    let class = rules
        .zip(info.as_ref())
        .map(|(r, i)| moo3_sim::population::climate_class(&r.population, b, i.habitability));
    // Desirability: the `PLHAB` word for the climate class, from 1
    // (`Unknown` is 0).
    let desirability = class
        .and_then(|c| list_word(names, "PLHAB", usize::from(c) + 1))
        .unwrap_or_else(|| unknown(names));
    t.insert("DesirabR#2".into(), desirability);
    // Population: now and at most for the player's race, each times 1000
    // (`0x48ea50`: `fx_mul_int(.., 1000)` and rounded).
    let people: f64 = b.regions.iter().map(|r| r.population.to_f64()).sum();
    let most = rules.zip(info.as_ref()).map_or(0.0, |(r, i)| {
        i.limit(&r.population, p).to_f64() * b.regions.len() as f64
    });
    let population = if owner.is_none() && people <= 0.0 && most <= 0.0 {
        unknown(names)
    } else {
        format!(
            "{} / {}",
            (people * 1000.0).round() as i64,
            (most * 1000.0).round() as i64
        )
    };
    t.insert("PopulatR#2".into(), population);
    t.insert(
        "DomPopuR#2".into(),
        dominant_people(state, p, names).unwrap_or_else(|| none(names)),
    );
    t.insert(
        "MinrRchR#2".into(),
        list_word(names, "MINER", usize::from(b.minerals))
            .unwrap_or_else(|| b.minerals.to_string()),
    );
    // Gross income, the player's own planets only; `None` at nothing.
    let income = if mine {
        let n = p.budget.income;
        if n > 0 {
            n.to_string()
        } else {
            none(names)
        }
    } else {
        unknown(names)
    };
    t.insert("GrosIncR#2".into(), income);
    t.insert("PlntSzeR#2".into(), b.size.to_string());
    t.insert(
        "PlntGrvR#2".into(),
        list_word(names, "PlGrv", usize::from(b.gravity)).unwrap_or_else(|| b.gravity.to_string()),
    );
    // The gravity's colour as the planets screen's: how well the
    // player's race works there.
    if let (Some(r), Some(i)) = (rules, info.as_ref()) {
        let colour = gravity_colour(r, b.gravity, i.gravity);
        c.view.colours.insert("PlntGrvR#2".into(), colour);
    }
    let t = &mut c.view.texts;
    let fertility = rules
        .zip(class)
        .and_then(|(r, cl)| fertility_word(r, p, cl, names));
    t.insert(
        "AvgFertR#2".into(),
        fertility.unwrap_or_else(|| unknown(names)),
    );
    t.insert("SpecialR#2".into(), specials(p, names));
    // Shipyard capacity: the largest hull, the player's planets only
    // (`TAHULL%02d` of the capacity less one).
    let shipyard = if mine {
        shipyard_word(state, p, names)
    } else {
        unknown(names)
    };
    t.insert("SYrdCapR#2".into(), shipyard);
    Some((layout, c))
}

/// The people most of a planet are (species and race), and their share.
pub fn dominant(state: &GameState, p: &moo3_sim::system::Planet) -> Option<((i64, i64), f64)> {
    let rules = state.races.as_deref()?;
    let mut groups: Vec<((i64, i64), f64)> = Vec::new();
    for r in &p.body.regions {
        let n = r.population.to_f64();
        if n <= 0.0 {
            continue;
        }
        // A region's own people, or its holder's race.
        let key = match r.people {
            Some(people) => (i64::from(people.species), i64::from(people.race)),
            None => {
                let e = p.owner.and_then(|o| state.empire(o))?;
                let race = rules.race_for(e.id, e.race)?.race;
                (race.species, race.race)
            }
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some(g) => g.1 += n,
            None => groups.push((key, n)),
        }
    }
    let total: f64 = groups.iter().map(|g| g.1).sum();
    let (people, n) = groups.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some((people, n / total))
}

/// [`dominant`] in words: `%raceName% - %percent%%`.
fn dominant_people(
    state: &GameState,
    p: &moo3_sim::system::Planet,
    names: &Names,
) -> Option<String> {
    let ((species, race), share) = dominant(state, p)?;
    let name = race_name(names, species, race).unwrap_or_else(|| format!("{species}_{race}"));
    let pct = (share * 100.0).round() as i64;
    Some(format!("{name} - {pct}%"))
}

/// A planet's gravity in the colour of how well a race of gravity
/// `race` works there: green, yellow or red.
pub fn gravity_colour(rules: &moo3_sim::RaceRules, gravity: u8, race: u8) -> [u8; 3] {
    let f = moo3_sim::economy::gravity_factor(&rules.dea, gravity, race).to_f64();
    if f >= 0.9 {
        [0, 255, 0]
    } else if f >= 0.7 {
        [255, 255, 0]
    } else {
        [255, 0, 0]
    }
}

/// A planet's average fertility for a race of climate class `class`: the
/// `PLFRT` word for its regions' levels, averaged and rounded.
pub fn fertility_word(
    rules: &moo3_sim::RaceRules,
    p: &moo3_sim::system::Planet,
    class: u8,
    names: &Names,
) -> Option<String> {
    let levels: Vec<usize> = p
        .body
        .regions
        .iter()
        .map(|g| moo3_sim::economy::fertility_level(&rules.population, g.ecosystem, class))
        .collect();
    let sum: usize = levels.iter().sum();
    let avg = (sum as f64 / levels.len().max(1) as f64).round() as usize;
    list_word(names, "PLFRT", avg)
}

/// Shipyard capacity: the largest hull (`TAHULL%02d` of the capacity
/// less one) the planet's modules allow.
pub fn shipyard_word(state: &GameState, p: &moo3_sim::system::Planet, names: &Names) -> String {
    let rules = state.races.as_deref();
    let hull = rules.map(|r| moo3_sim::planet_buildings::max_hull(&r.research, p));
    match hull {
        Some(h) if h > 0 => word(names, &format!("TAHULL{:02}", h - 1), &format!("{h}")),
        _ => unknown(names),
    }
}

/// A planet's specials by their words, the first two (`0x48ea50`), or
/// `None`.
pub fn specials(p: &moo3_sim::system::Planet, names: &Names) -> String {
    let mut out: Vec<String> = Vec::new();
    let all = p
        .specials
        .iter()
        .chain(p.body.regions.iter().flat_map(|r| r.specials.iter()));
    for s in all {
        let key = s.name.to_string();
        let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
        let name = names.strings.get(key).unwrap_or(key).to_owned();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out.truncate(2);
    if out.is_empty() {
        none(names)
    } else {
        // A second special goes on a line of its own under the first: the
        // rect is one line high and its words would run over its label.
        out.join(",/p")
    }
}

/// The star's panel (`SystemLevel_SunInfo_Panel`): its class,
/// temperature, size, mass and age.
pub fn sun_content(state: &GameState, star: usize) -> Option<ScreenContent> {
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    let s = &system.star;
    let mut c = ScreenContent::default();
    c.view.top.push("PlntInfo".into());
    // RENAME is not wired.
    c.view.hide.push("RnmeStrR".into());
    let t = &mut c.view.texts;
    t.insert(
        "PlntInfo".into(),
        state.galaxy.names.get(star).cloned().unwrap_or_default(),
    );
    t.insert(
        "SunClssR#2".into(),
        format!("{}{}", s.spectral.trim(), s.luminosity_class.trim()),
    );
    t.insert("SunTempR#2".into(), format!("{} K", s.temperature));
    t.insert("SunSizeR#2".into(), format!("{:.2}", s.radius.to_f64()));
    t.insert("SunMassR#2".into(), format!("{:.2}", s.mass.to_f64()));
    t.insert("SunAge_R#2".into(), s.age.to_string());
    Some(c)
}

/// The economics panel's funding boxes, by spending category 1 to 6
/// (`0x58bee0` loops 1 to 6 over two tables the game fills at start-up;
/// the order here follows the categories: military, planetary, economic
/// development, terraforming, research, and debt reduction or savings).
pub const FUNDING_BOXES: [&str; 6] = [
    "MiltFndR", "PlntFndR", "EconFndR", "EnvrFndR", "RschFndR", "DebtFndR",
];

/// What the economics panel shows of the player's own planet (`0x58bee0`,
/// `0x576ac0`, `0x577250`): its name, the bank at the turn's start and
/// what is left at its end, the first item of each build queue with its
/// turns, and the planet's funding shares. Another's planet has none.
pub fn economics_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
) -> Option<ScreenContent> {
    let me = viewer?;
    let (index, p) = planet_at(state, view.star, view.planet?)?;
    if p.owner != Some(me) {
        return None;
    }
    let mut c = ScreenContent::default();
    let t = &mut c.view.texts;
    t.insert("PlntNmeR".into(), planet_name(state, view.star, index));
    // Ending bank is the start plus tax income and grants, less the
    // planet's costs (`0x576ac0`). The port's balance is already the
    // turn's end (it is the planet screen's ENDING BANK), so the start is
    // worked back from it.
    let b = &p.budget;
    let costs: i64 = b.upkeep.iter().sum();
    t.insert(
        "StrBankR#2".into(),
        (b.balance - b.income - b.granted + costs).to_string(),
    );
    t.insert("EndBankR#2".into(), b.balance.to_string());
    for (k, rect) in FUNDING_BOXES.iter().enumerate() {
        let share = crate::main_screen::spending_share(p, view.star, k + 1, queued);
        t.insert((*rect).into(), format!("{}%", (u32::from(share) + 5) / 10));
    }
    // The queues' first items' turns (`BLDQTURN`); empty with none.
    let turns = |queue: &[moo3_sim::shipyard::BuildItem]| {
        queue.first().map_or_else(String::new, |it| {
            word(names, "BLDQTURN", "%turnsLeft% /pturns")
                .replace("%turnsLeft%", &it.turns.max(1).to_string())
        })
    };
    t.insert("MltTurnR".into(), turns(&p.ship_queue));
    t.insert("PltTurnR".into(), turns(&p.planet_queue));
    // The items' pictures are not drawn: each queue's first item is named
    // in its box instead, and the scrapped marks stay hidden.
    for queue in ["MiltBldQ", "PlntBldQ"] {
        for k in 1..=3 {
            c.view
                .pictures
                .insert(format!("{queue}/BldItem{k}"), String::new());
        }
    }
    let designs = state.empire(me).map(|e| &e.designs);
    let name_of = |it: &moo3_sim::shipyard::BuildItem| {
        if let Some((tag, _)) = it.building {
            return tag.to_string().trim().to_owned();
        }
        let name = designs
            .and_then(|d| d.get(usize::from(it.design)))
            .map_or_else(|| "Unit".to_owned(), |d| d.name.clone());
        if it.count > 1 {
            format!("{} x{}", name, it.count)
        } else {
            name
        }
    };
    let mut military = Table::new("MiltBldQ", &[0], &[""]);
    let mut planetary = Table::new("PlntBldQ", &[0], &[""]);
    military.rows.clear();
    planetary.rows.clear();
    if let Some(it) = p.ship_queue.first() {
        military.rows.push(vec![name_of(it)]);
    }
    if let Some(it) = p.planet_queue.first() {
        planetary.rows.push(vec![name_of(it)]);
    }
    c.tables.push(military);
    c.tables.push(planetary);
    // The sliders' arrows, Planet Econ AI and the queue buttons are not
    // wired.
    c.view.hide.push("BuildAIR".into());
    Some(c)
}

/// The forces at the star the FORCES tab lists (`0x58b060`,
/// `0x58b430`): the viewer's own, or everyone else's, task forces first,
/// then ships in no task force. Task forces on their way through are not
/// at the star.
pub fn forces(
    state: &GameState,
    star: usize,
    viewer: Option<EmpireId>,
    others: bool,
) -> Vec<Force> {
    let at = star_id(star);
    let whose = |owner: EmpireId| match viewer {
        Some(v) => (owner == v) != others,
        None => others,
    };
    let mut out: Vec<Force> = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.active() && t.star == at && t.travel.is_none() && whose(t.owner))
        .map(|t| Force::TaskForce(t.id))
        .collect();
    // Others' ships show only where the viewer can see the star.
    out.extend(
        state
            .fleets
            .ships
            .iter()
            .filter(|s| !s.gone && s.star == at && s.task_force.is_none() && whose(s.owner))
            .filter(|s| !moo3_sim::battle::in_reserve(state, s))
            .map(|s| Force::Ship(s.id)),
    );
    out
}

/// Whether OTHER FORCES has anything to show (`0x58b6e0` greys it
/// otherwise): another empire's ships or planets at the star.
pub fn others_here(state: &GameState, star: usize, viewer: Option<EmpireId>) -> bool {
    let Some(v) = viewer else {
        return false;
    };
    let planets = state
        .galaxy
        .systems
        .get(star)
        .and_then(Option::as_ref)
        .is_some_and(|s| {
            s.planets
                .iter()
                .any(|p| seen_owner(p, viewer).is_some_and(|o| o != v))
        });
    planets || !forces(state, star, viewer, true).is_empty()
}

/// Whether the viewer has a planet or ships at the star: GO TO TASK FORCE
/// CREATION and CREATE GROUND TRANSPORT are greyed without (`0x58b6e0`).
pub fn present(state: &GameState, star: usize, viewer: Option<EmpireId>) -> bool {
    let Some(v) = viewer else {
        return false;
    };
    let planet = state
        .galaxy
        .systems
        .get(star)
        .and_then(Option::as_ref)
        .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(v)));
    planet || !forces(state, star, viewer, false).is_empty()
}

/// A force's two pictures (`0x58a290`): its formation, by its holder's
/// species group (circle under size 4, delta from there, `0x588e50`), or
/// the system ship's (`0x588ed0`); and its mission's icon. The New Orions
/// and the monsters (no species group) have the Orion pictures.
pub fn force_pictures(state: &GameState, force: Force) -> Option<(String, &'static str)> {
    let group = |owner: EmpireId| -> Option<usize> {
        let e = state.empire(owner)?;
        let race = state.races.as_deref()?.race_for(e.id, e.race)?.race;
        race.ui_species
            .and_then(|g| usize::try_from(g).ok())
            .filter(|g| *g < 8)
    };
    match force {
        Force::TaskForce(id) => {
            let t = state.fleets.task_forces.iter().find(|t| t.id == id)?;
            let formation = match group(t.owner) {
                Some(g) if t.size < 4 => format!("{}CircleCombat", SPECIES[g]),
                Some(g) => format!("{}DeltaCombat", SPECIES[g]),
                None => "OriDeltaCombat".to_owned(),
            };
            let icon = MISSION_ICONS
                .get(usize::from(t.mission))
                .copied()
                .unwrap_or(SYSTEM_SHIP_ICON);
            Some((formation, icon))
        }
        Force::Ship(id) => {
            let s = state.fleets.ships.get(id.0 as usize)?;
            let picture = match group(s.owner) {
                Some(g) => SYSTEM_SHIP[g].to_owned(),
                None => "OriGuardianCombat".to_owned(),
            };
            Some((picture, SYSTEM_SHIP_ICON))
        }
    }
}

/// The mark over a force in the list (`0x58a160`): the player's task
/// force that is to break up, or one sent to settle a planet.
pub fn force_mark(state: &GameState, force: Force, queued: &[Command]) -> Option<&'static str> {
    let Force::TaskForce(id) = force else {
        return None;
    };
    let t = state.fleets.task_forces.iter().find(|t| t.id == id)?;
    let ordered = queued
        .iter()
        .any(|c| matches!(c, Command::DisbandTaskForce { task_force } if *task_force == id));
    if t.disbanding || ordered {
        return Some("pic_tfdisbanded");
    }
    let settling = t.colonize.is_some()
        || queued
            .iter()
            .any(|c| matches!(c, Command::Colonize { task_force, .. } if *task_force == id));
    settling.then_some("System_Forc_colon")
}

/// The picked force's details (`0x589460`): `SYSTFDET` for a task force,
/// `SYSSSDET` for a system ship. The destination of another's force is
/// not known (`CMNUNKNW`).
pub fn force_details(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    force: Force,
) -> Option<String> {
    let empire_name = |o: EmpireId| state.empire(o).map(|e| e.name.clone()).unwrap_or_default();
    let destination = |owner: EmpireId, to: Option<StarId>| {
        if viewer != Some(owner) {
            return word(names, "CMNUNKNW", "Unknown");
        }
        to.and_then(|s| state.galaxy.names.get(s.0 as usize).cloned())
            .unwrap_or_else(|| none(names))
    };
    match force {
        Force::TaskForce(id) => {
            let t = state.fleets.task_forces.iter().find(|t| t.id == id)?;
            let mission = list_word(names, "TFRCM", usize::from(t.mission)).unwrap_or_default();
            let to = t.route.last().copied().or(t.colonize.map(|c| c.0));
            let text = word(
                names,
                "SYSTFDET",
                "Name: %name% /pMission: %mission% /pCore: %numCore%, Escort: %numEscort%, Picket: %numPicket% /pBelongs to: %empireName% /pDestination: %dest%",
            );
            Some(
                text.replace("%name%", &t.name)
                    .replace("%mission%", &mission)
                    .replace("%numCore%", &t.rings.core.len().to_string())
                    .replace("%numEscort%", &t.rings.escorts.len().to_string())
                    .replace("%numPicket%", &t.rings.pickets.len().to_string())
                    .replace("%empireName%", &empire_name(t.owner))
                    .replace("%dest%", &destination(t.owner, to)),
            )
        }
        Force::Ship(id) => {
            let s = state.fleets.ships.get(id.0 as usize)?;
            let design = state
                .empire(s.owner)
                .and_then(|e| e.designs.get(usize::from(s.design)));
            let mission = design
                .and_then(|d| list_word(names, "MISNL", d.mission as usize))
                .unwrap_or_default();
            let text = word(
                names,
                "SYSSSDET",
                "Design: %design% /pMission: %mission% /pBelongs to: %empireName% /pDestination: %dest%",
            );
            Some(
                text.replace(
                    "%design%",
                    &design.map(|d| d.name.clone()).unwrap_or_default(),
                )
                .replace("%mission%", &mission)
                .replace("%empireName%", &empire_name(s.owner))
                .replace("%dest%", &none(names)),
            )
        }
    }
}

/// What MY FORCES' buttons are: each's words and whether it can be
/// pressed (`0x58b060`, then `0x589100` for the picked planet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForceButtons {
    pub disband: bool,
    pub colony: (String, bool),
    pub outpost: (String, bool),
    pub migration: (String, bool),
}

/// The buttons' state: DISBAND SELECTED TASK FORCE needs one of the
/// viewer's task forces picked and not yet to break up; SEND COLONY and
/// SEND OUTPOST a picked planet that is not the viewer's (each says
/// CANCEL ... once one is on its way, `0x625240`), and SEND OUTPOST one
/// with no outpost on it either; SET MIGRATION a planet
/// the viewer may make a migration target (CANCEL MIGRATION once it is).
pub fn force_buttons(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
) -> ForceButtons {
    let disband = match (view.picked, viewer) {
        (Some(f @ Force::TaskForce(id)), Some(v)) => {
            state
                .fleets
                .task_forces
                .iter()
                .any(|t| t.id == id && t.owner == v)
                && force_mark(state, f, queued) != Some("pic_tfdisbanded")
        }
        _ => false,
    };
    let planet = view.planet.and_then(|o| planet_at(state, view.star, o));
    let (mut colony, mut outpost, mut migration) = (
        (word(names, "SYSSDCNY", "SEND COLONY"), false),
        (word(names, "SYSSDOUT", "SEND OUTPOST"), false),
        (word(names, "SYSMIGRT", "SET MIGRATION"), false),
    );
    if let (Some((_, p)), Some(v)) = (planet, viewer) {
        let mine = p.owner == Some(v);
        let sent = crate::main_screen::settling(state, view.star, p.orbit, v, queued);
        if sent {
            colony.0 = word(names, "SYSCNCLY", "CANCEL COLONY");
            outpost.0 = word(names, "SYSCNOUT", "CANCEL OUTPOST");
        }
        colony.1 = !mine && !sent;
        outpost.1 = !mine && !sent && p.outpost_of().is_none();
        let at = star_id(view.star);
        if state.may_target(at, p.orbit, v) {
            migration.1 = true;
            if crate::main_screen::migration_target(p, view.star, v, queued) {
                migration.0 = word(names, "SYSCNMIG", "CANCEL MIGRATION");
            }
        }
    }
    ForceButtons {
        disband,
        colony,
        outpost,
        migration,
    }
}

/// The order a MY FORCES button gives, if it can be pressed.
pub fn button_order(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
    button: &str,
) -> Option<Command> {
    let me = viewer?;
    let b = force_buttons(state, viewer, names, view, queued);
    match button {
        DISBAND if b.disband => match view.picked? {
            Force::TaskForce(task_force) => Some(Command::DisbandTaskForce { task_force }),
            Force::Ship(_) => None,
        },
        SEND_COLONY | SEND_OUTPOST => {
            let k = usize::from(button == SEND_OUTPOST);
            let on = if k == 0 { b.colony.1 } else { b.outpost.1 };
            let orbit = view.planet?;
            on.then(|| crate::main_screen::planet_order(state, me, k, (view.star, orbit), queued))
                .flatten()
        }
        SET_MIGRATION if b.migration.1 => {
            let orbit = view.planet?;
            let (_, p) = planet_at(state, view.star, orbit)?;
            Some(Command::SetMigrationTarget {
                star: star_id(view.star),
                orbit,
                on: !crate::main_screen::migration_target(p, view.star, me, queued),
            })
        }
        _ => None,
    }
}

/// The forces panel's texts: the title, the picked force's details and
/// the buttons' words, greyed where they cannot be pressed.
pub fn forces_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    view: &SystemView,
    queued: &[Command],
) -> (ScreenContent, ScreenContent) {
    let mut panel = ScreenContent::default();
    let name = state
        .galaxy
        .names
        .get(view.star)
        .cloned()
        .unwrap_or_default();
    panel.view.texts.insert(
        "TFSystmR".into(),
        word(names, "SYSTFRCS", "TASK FORCES - %systemName%").replace("%systemName%", &name),
    );
    if !others_here(state, view.star, viewer) {
        panel.view.colours.insert(OTHER_TAB.into(), GREYED);
    }
    if !present(state, view.star, viewer) {
        panel.view.colours.insert(TO_CREATION.into(), GREYED);
        panel.view.colours.insert(GROUND_TRANSPORT.into(), GREYED);
    }
    let mut list = ScreenContent::default();
    let details = view
        .picked
        .and_then(|f| force_details(state, viewer, names, f))
        .unwrap_or_default();
    list.view.texts.insert(FORCE_INFO.into(), details);
    if !view.others {
        let b = force_buttons(state, viewer, names, view, queued);
        let mut set = |rect: &str, (words, on): (String, bool)| {
            list.view.texts.insert(rect.into(), words);
            if !on {
                list.view.colours.insert(rect.into(), GREYED);
            }
        };
        set(
            DISBAND,
            (
                word(names, "SYSDSBND", "DISBAND SELECTED TASK FORCE"),
                b.disband,
            ),
        );
        set(SEND_COLONY, b.colony);
        set(SEND_OUTPOST, b.outpost);
        set(SET_MIGRATION, b.migration);
    }
    (panel, list)
}

/// The planet's forces (`SystemForces_PlanetInfo_Panel`, `0x48f800`):
/// the viewer's ground units on it, its missile, beam and fighter bases
/// and the orbitals at it.
pub fn planet_forces_content(
    state: &GameState,
    viewer: Option<EmpireId>,
    view: &SystemView,
) -> Option<ScreenContent> {
    let (index, p) = planet_at(state, view.star, view.planet?)?;
    let mut c = ScreenContent::default();
    c.view.top.push("PlntInfo".into());
    let t = &mut c.view.texts;
    t.insert("PlntInfo".into(), planet_name(state, view.star, index));
    let units: usize = p
        .troops
        .iter()
        .filter(|f| Some(f.empire) == viewer)
        .map(|f| f.units.len())
        .sum();
    t.insert("GrdUnitR#2".into(), units.to_string());
    let bases = base_counts(p);
    for (rect, n) in ["MslBaseR", "BemBaseR", "FgtBaseR"].into_iter().zip(bases) {
        t.insert(format!("{rect}#2"), n.to_string());
    }
    // Orbitals: the holder's ships with orbital hulls at the planet.
    let orbitals = p.owner.map_or(0, |o| {
        let designs = state.empire(o).map(|e| &e.designs);
        state
            .fleets
            .ships
            .iter()
            .filter(|s| !s.gone && s.owner == o && s.guards(star_id(view.star), p.orbit))
            .filter(|s| {
                designs
                    .and_then(|d| d.get(usize::from(s.design)))
                    .is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::Orbital)
            })
            .count()
    });
    t.insert("OrbitalR#2".into(), orbitals.to_string());
    Some(c)
}

/// A planet's missile, beam and fighter bases, by their buildings' names
/// (the original reads the planet's ` MisBase`, `FireBase` and `FightBas`
/// counts, `+0x78`).
pub fn base_counts(p: &moo3_sim::system::Planet) -> [usize; 3] {
    let count = |prefixes: &[&str]| {
        p.buildings
            .iter()
            .filter(|b| {
                let name = b.to_string();
                let name = name.trim();
                prefixes.iter().any(|x| name.starts_with(x))
            })
            .count()
    };
    [
        count(&["MisBase"]),
        count(&["BeamBase", "FireBase"]),
        count(&["FightBas", "SpaceBas"]),
    ]
}

/// Where entry `k` of a forces list goes, from the list's corner: two to
/// a row.
pub fn force_entry_at(list: [f32; 2], k: usize) -> [f32; 2] {
    [
        list[0] + (k % 2) as f32 * 80.0,
        list[1] + (k / 2) as f32 * FORCE_STEP,
    ]
}

/// Which entry of a forces list `q` is on, if any.
pub fn force_entry_under(list: [f32; 2], size: [f32; 2], n: usize, q: [f32; 2]) -> Option<usize> {
    if q[0] < list[0] || q[1] < list[1] || q[0] >= list[0] + size[0] || q[1] >= list[1] + size[1] {
        return None;
    }
    let col = ((q[0] - list[0]) / 80.0) as usize;
    let row = ((q[1] - list[1]) / FORCE_STEP) as usize;
    let k = row * 2 + col.min(1);
    (k < n).then_some(k)
}

/// How many list entries fit in the box (whole rows only).
pub fn forces_shown(size: [f32; 2]) -> usize {
    ((size[1] / FORCE_STEP).floor() as usize).max(1) * 2
}

/// `image`'s colours multiplied by `c`: a ring in its holder's colour.
pub fn tinted(mut image: crate::image::Image, c: [u8; 3]) -> crate::image::Image {
    for px in image.rgba.chunks_exact_mut(4) {
        for k in 0..3 {
            px[k] = ((u16::from(px[k]) * u16::from(c[k])) / 255) as u8;
        }
    }
    image
}

/// The top-left `w` by `h` pixels of `image`.
pub fn cropped(image: crate::image::Image, w: u32, h: u32) -> crate::image::Image {
    let (w, h) = (w.min(image.width), h.min(image.height));
    if (w, h) == (image.width, image.height) {
        return image;
    }
    let mut out = crate::image::Image::new(w, h);
    for y in 0..h as usize {
        let from = y * image.width as usize * 4;
        let to = y * w as usize * 4;
        out.rgba[to..to + w as usize * 4].copy_from_slice(&image.rgba[from..from + w as usize * 4]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game started from the install's rules, or none without one.
    fn state() -> Option<GameState> {
        let s = crate::orders::tests::real_game();
        if s.is_none() {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        }
        s
    }

    #[test]
    fn races_are_named_from_the_originals_strings() {
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::strings::StringTable::parse_str(
            "wsTest.txt",
            "\\!RACE0\r\n\\-Human\r\n\\-Evon\r\n\r\n\\*RACE_080 Darlok\r\n\\*RACE_190 Antaran\r\n",
        ));
        let names = Names {
            strings,
            ..Names::default()
        };
        let name = |species, race| race_name(&names, species, race);
        assert_eq!(name(0, 1).as_deref(), Some("Evon"));
        assert_eq!(name(8, 0).as_deref(), Some("Darlok"));
        assert_eq!(name(19, 0).as_deref(), Some("Antaran"));
        assert_eq!(name(0, 2), None);
        assert_eq!(name(19, 1), None);
    }

    /// The New Orions are "Antaran" from the install's strings and, when
    /// there are none, from the port's own word.
    #[test]
    fn the_new_orions_are_antaran() {
        let Some(mut s) = state() else {
            return;
        };
        let install = moo3_data::Install::from_env().unwrap().unwrap();
        let strings = install.strings("English").unwrap();
        let real = Names {
            strings,
            ..Names::default()
        };
        assert_eq!(race_name(&real, 19, 0).as_deref(), Some("Antaran"));
        assert_eq!(race_name(&real, 6, 0).as_deref(), Some("Klackon"));
        let id = EmpireId(2);
        let first = empire_race(&s, &real, id).unwrap();
        s.empires.iter_mut().find(|e| e.id == id).unwrap().race = moo3_sim::empire::ELDER_RACE;
        for names in [&real, &Names::default()] {
            assert_eq!(empire_race(&s, names, id).as_deref(), Some("Antaran"));
        }
        assert_ne!(first, "Antaran");
    }

    fn home(s: &GameState) -> (EmpireId, usize) {
        let me = EmpireId(1);
        (me, s.empire(me).unwrap().home.unwrap().0 as usize)
    }

    #[test]
    fn opens_on_survey_with_the_players_planet_picked() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let v = SystemView::open(&s, star, Some(me));
        assert!(!v.forces);
        let p = v.planet.expect("a planet of the player's is picked");
        let (_, planet) = planet_at(&s, star, p).unwrap();
        assert_eq!(planet.owner, Some(me));
        // Another empire's home: none of the player's, nothing picked.
        let other = s
            .empires
            .iter()
            .find(|e| e.alive && e.id.0 > 0 && e.id != me)
            .and_then(|e| e.home)
            .unwrap();
        assert_eq!(
            SystemView::open(&s, other.0 as usize, Some(me)).planet,
            None
        );
    }

    #[test]
    fn planets_lie_on_their_rings_and_take_clicks() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let spots = orbit_spots(&s, star, Some(me));
        assert!(!spots.is_empty());
        let n = s.galaxy.systems[star].as_ref().unwrap().planets.len();
        assert_eq!(spots.len(), n);
        for w in spots.windows(2) {
            // Further orbits are further out.
            assert!(w[1].centre[0] >= w[0].centre[0]);
            assert!(w[1].ring > w[0].ring);
        }
        let first = &spots[0];
        assert_eq!(planet_under(&spots, first.centre), Some(first.orbit));
        assert_eq!(planet_under(&spots, [0.0, 0.0]), None);
        assert!(on_star([STAR_AT[0] + 10.0, STAR_AT[1] + 10.0]));
        // The home planet's name and holder.
        assert!(spots.iter().any(|p| p.owner == Some(me)));
    }

    #[test]
    fn survey_fills_the_planets_figures() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let names = Names::default();
        let v = SystemView::open(&s, star, Some(me));
        let (layout, c) = survey_content(&s, Some(me), &names, &v).unwrap();
        assert_eq!(layout, PLANET_INFO);
        let t = &c.view.texts;
        for k in [
            "PlntInfo",
            "DesirabR#2",
            "PopulatR#2",
            "DomPopuR#2",
            "MinrRchR#2",
            "GrosIncR#2",
            "PlntSzeR#2",
            "PlntGrvR#2",
            "AvgFertR#2",
            "SpecialR#2",
            "SYrdCapR#2",
        ] {
            assert!(t.contains_key(k), "{k} missing");
        }
        // Population now and at most, each times 1000.
        assert!(t["PopulatR#2"].contains(" / "));
        // The star's own panel with nothing picked.
        let sun = SystemView { planet: None, ..v };
        let (layout, c) = survey_content(&s, Some(me), &names, &sun).unwrap();
        assert_eq!(layout, SUN_INFO);
        assert!(c.view.texts["SunTempR#2"].ends_with(" K"));
    }

    #[test]
    fn economics_only_for_the_players_planet() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let names = Names::default();
        let v = SystemView::open(&s, star, Some(me));
        let c = economics_content(&s, Some(me), &names, &v, &[]).unwrap();
        for k in FUNDING_BOXES {
            assert!(c.view.texts[k].ends_with('%'));
        }
        assert!(c.view.texts.contains_key("StrBankR#2"));
        assert!(c.view.texts.contains_key("EndBankR#2"));
        let none = SystemView {
            planet: None,
            ..v.clone()
        };
        assert!(economics_content(&s, Some(me), &names, &none, &[]).is_none());
        // Another's planet: no economics.
        let (other, _) = (
            s.empires
                .iter()
                .find(|e| e.alive && e.id.0 > 0 && e.id != me)
                .unwrap()
                .id,
            0,
        );
        assert!(economics_content(&s, Some(other), &names, &v, &[]).is_none());
    }

    #[test]
    fn forces_list_the_players_own_and_disband_orders() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let names = Names::default();
        let mine = forces(&s, star, Some(me), false);
        assert!(!mine.is_empty(), "a home system starts with ships");
        let theirs = forces(&s, star, Some(me), true);
        assert!(theirs.iter().all(|f| !mine.contains(f)));
        let mut v = SystemView::open(&s, star, Some(me));
        v.forces = true;
        // Nothing picked: DISBAND is greyed and gives no order.
        assert_eq!(button_order(&s, Some(me), &names, &v, &[], DISBAND), None);
        let tf = mine.iter().find_map(|f| match f {
            Force::TaskForce(id) => Some(*id),
            Force::Ship(_) => None,
        });
        if let Some(id) = tf {
            v.picked = Some(Force::TaskForce(id));
            assert_eq!(
                button_order(&s, Some(me), &names, &v, &[], DISBAND),
                Some(Command::DisbandTaskForce { task_force: id })
            );
            let queued = [Command::DisbandTaskForce { task_force: id }];
            assert_eq!(
                force_mark(&s, Force::TaskForce(id), &queued),
                Some("pic_tfdisbanded")
            );
            assert_eq!(
                button_order(&s, Some(me), &names, &v, &queued, DISBAND),
                None
            );
            let details = force_details(&s, Some(me), &names, Force::TaskForce(id)).unwrap();
            assert!(details.starts_with("Name: "));
        }
        for f in &mine {
            assert!(force_pictures(&s, *f).is_some());
        }
        // The player's own planet: no colony or outpost to send there.
        let b = force_buttons(&s, Some(me), &names, &v, &[]);
        assert!(!b.colony.1 && !b.outpost.1);
        assert_eq!(
            button_order(&s, Some(me), &names, &v, &[], SEND_COLONY),
            None
        );
        let (panel, list) = forces_content(&s, Some(me), &names, &v, &[]);
        assert_eq!(
            panel.view.texts["TFSystmR"],
            format!("TASK FORCES - {}", s.galaxy.names[star])
        );
        assert_eq!(list.view.colours.get(SEND_COLONY), Some(&GREYED));
    }

    #[test]
    fn planet_forces_count_the_players_units() {
        let Some(s) = state() else {
            return;
        };
        let (me, star) = home(&s);
        let v = SystemView::open(&s, star, Some(me));
        let c = planet_forces_content(&s, Some(me), &v).unwrap();
        for k in [
            "GrdUnitR#2",
            "MslBaseR#2",
            "BemBaseR#2",
            "FgtBaseR#2",
            "OrbitalR#2",
        ] {
            assert!(c.view.texts[k].parse::<usize>().is_ok(), "{k}");
        }
    }

    #[test]
    fn list_entries_go_two_to_a_row() {
        assert_eq!(force_entry_at([10.0, 20.0], 0), [10.0, 20.0]);
        assert_eq!(force_entry_at([10.0, 20.0], 3), [90.0, 99.0]);
        assert_eq!(
            force_entry_under([10.0, 20.0], [159.0, 200.0], 4, [95.0, 100.0]),
            Some(3)
        );
        assert_eq!(
            force_entry_under([10.0, 20.0], [159.0, 200.0], 3, [95.0, 100.0]),
            None
        );
        assert_eq!(forces_shown([174.0, 216.0]), 4);
        assert_eq!(target_picture(3), "target_sysSML0001");
        assert_eq!(target_picture(9), "target_sysLRG0001");
        assert_eq!(ring_picture(3), "orbitring03");
    }
}
