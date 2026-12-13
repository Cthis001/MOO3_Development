//! The main game screen (plan 6.4): the original's `MainUI_Screen` layout
//! with this game's numbers in it.

use moo3_core::EmpireId;
use moo3_sim::GameState;

use crate::screen::View;

/// The original's size, which layouts are drawn in.
pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 600.0;

/// The layout's name in `PlayingGame.dat`.
pub const LAYOUT: &str = "MainUI_Screen";

/// Parts of the layout the original only shows on demand: the game menu's
/// list, the multiplayer chat and a fleet's arrival time.
const HIDDEN: &[&str] = &["GMenuDsp", "ChatDspR", "TFrcsETA"];

/// What an empire's planets produce this turn: food, minerals, industry.
pub fn production(state: &GameState, empire: EmpireId) -> [i64; 3] {
    let mut sum = [0i64; 3];
    for system in state.galaxy.systems.iter().flatten() {
        for p in system.planets.iter().filter(|p| p.owner == Some(empire)) {
            let e = &p.economy;
            sum[0] += e.bio.to_f64() as i64;
            sum[1] += e.minerals.to_f64() as i64;
            sum[2] += e.industry.to_f64() as i64;
        }
    }
    sum
}

/// The rect names the main screen hides.
pub fn view_hidden() -> Vec<String> {
    HIDDEN.iter().map(|s| (*s).to_owned()).collect()
}

/// The main screen's texts for `player`'s empire (or, watching, the first
/// living one).
pub fn view(state: &GameState, player: Option<EmpireId>) -> View {
    let mut v = View {
        hide: view_hidden(),
        ..View::default()
    };
    let shown = shown_empire(state, player);
    let mut text = |rect: &str, words: String| {
        v.texts.insert(rect.to_owned(), words);
    };
    text("TimeDspR", format!("TURN {}", state.turn));
    let Some(empire) = shown.and_then(|id| state.empires.iter().find(|e| e.id == id)) else {
        return v;
    };
    let [food, minerals, industry] = production(state, empire.id);
    text("EmpBudgR", empire.treasury.to_string());
    text("EmpCEstR", String::new());
    text("FoodPrdR", food.to_string());
    text("MinrPrdR", minerals.to_string());
    text("IndProdR", industry.to_string());
    text("RschPrdR", empire.research.to_string());
    // Not ported to a single number yet.
    text("PPntPrdR", String::new());
    text("UnrstLvR", String::new());
    v
}

/// The screen each bottom button opens, by the frame layout the button
/// names: the screens are not tied to the buttons in the data, so this is
/// the client's own table. Screens not drawn yet open their frame alone.
pub const SCREENS: &[(&str, &str)] = &[
    ("MainUI_TechPanel_Frame", "TechView"),
    ("MainUI_FinancePanel_Frame", "BudgetScreen"),
    ("MainUI_EmpirePanel_Frame", "Empire_screen"),
    ("MainUI_LeadersPanel_Frame", "Personnel_Screen"),
    (
        "MainUI_ForeignOfficePanel_Frame",
        "ForeignOffice_screen_Matrix",
    ),
    ("MainUI_PlanetsPanel_Frame", "Planets_Screen"),
    ("MainUI_ShipDesignPanel_Frame", "ShipDesignScreen"),
];

/// What the screen layout `screen` shows of this game.
pub fn screen_view(screen: &str, state: &GameState, player: Option<EmpireId>) -> View {
    let mut v = View::default();
    let empire =
        shown_empire(state, player).and_then(|id| state.empires.iter().find(|e| e.id == id));
    if let (Some(e), "BudgetScreen") = (empire, screen) {
        v.values.insert(
            "TREASURY BALANCE AT BEGINNING OF CYCLE:  %value% AU".into(),
            e.treasury.to_string(),
        );
    }
    v
}

/// Where an open screen's frame goes: the map's rect (`StarDspR`).
pub const FRAME_ORIGIN: [f32; 2] = [2.0, 22.0];
pub const FRAME_SIZE: [f32; 2] = [796.0, 533.0];

/// One line of the planets screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanetRow {
    pub name: String,
    /// Millions, one decimal.
    pub population: String,
    pub food: i64,
    pub minerals: i64,
    pub industry: i64,
    /// The worst region's unrest.
    pub unrest: &'static str,
}

impl PlanetRow {
    pub const HEADINGS: [&'static str; 6] = [
        "PLANET",
        "POPULATION",
        "FOOD",
        "MINERALS",
        "INDUSTRY",
        "UNREST",
    ];

    pub fn cells(&self) -> [String; 6] {
        [
            self.name.clone(),
            self.population.clone(),
            self.food.to_string(),
            self.minerals.to_string(),
            self.industry.to_string(),
            self.unrest.to_owned(),
        ]
    }
}

fn unrest_name(state: u8) -> &'static str {
    match state {
        0 => "Content",
        1..=3 => "Unrest",
        4 => "Revolt",
        _ => "Subjugated",
    }
}

/// A number in Roman numerals, as planets are numbered within a system.
pub fn roman(mut n: u32) -> String {
    const PARTS: [(u32, &str); 9] = [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (v, s) in PARTS {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

/// A planet's name: its star's name and its place among the system's
/// planets, counted out from the star (`Sol III`). Without names, the
/// star's number stands in.
pub fn planet_name(state: &GameState, star: usize, index: usize) -> String {
    let star = state
        .galaxy
        .names
        .get(star)
        .cloned()
        .unwrap_or_else(|| format!("Star {star}"));
    format!("{star} {}", roman(index as u32 + 1))
}

/// The planets `empire` owns, by star and orbit.
pub fn planet_rows(state: &GameState, empire: EmpireId) -> Vec<PlanetRow> {
    let mut out = Vec::new();
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        let owned = system.planets.iter().enumerate();
        for (index, p) in owned.filter(|(_, p)| p.owner == Some(empire)) {
            let regions = &p.body.regions;
            let people: f64 = regions.iter().map(|r| r.population.to_f64()).sum();
            let worst = regions.iter().map(|r| r.unrest_state).max().unwrap_or(0);
            out.push(PlanetRow {
                name: planet_name(state, star, index),
                population: format!("{people:.1}"),
                food: p.economy.bio.to_f64() as i64,
                minerals: p.economy.minerals.to_f64() as i64,
                industry: p.economy.industry.to_f64() as i64,
                unrest: unrest_name(worst),
            });
        }
    }
    out
}

/// The empire the screens show: the player's or, watching, the first
/// living one.
pub fn shown_empire(state: &GameState, player: Option<EmpireId>) -> Option<EmpireId> {
    player.or_else(|| {
        state
            .empires
            .iter()
            .find(|e| e.alive && e.id.0 > 0)
            .map(|e| e.id)
    })
}

/// How to fit the original's 800 by 600 screen into a window: the scale
/// and the top-left corner.
pub fn fit(window: [f32; 2]) -> (f32, [f32; 2]) {
    let s = (window[0] / WIDTH).min(window[1] / HEIGHT).max(0.01);
    let at = [
        (window[0] - WIDTH * s) / 2.0,
        (window[1] - HEIGHT * s) / 2.0,
    ];
    (s, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_the_original_screen() {
        assert_eq!(fit([800.0, 600.0]), (1.0, [0.0, 0.0]));
        assert_eq!(fit([1600.0, 900.0]), (1.5, [200.0, 0.0]));
    }

    fn region(people: i64, unrest_state: u8) -> moo3_sim::system::Region {
        moo3_sim::system::Region {
            terrain: 0,
            ecosystem: 0,
            population: moo3_core::Fixed::from_int(people),
            areas: Default::default(),
            unrest: moo3_core::Fixed::ZERO,
            unrest_state,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
        }
    }

    fn planet(orbit: u8, owner: Option<EmpireId>) -> moo3_sim::system::Planet {
        use moo3_core::Fixed;
        let economy = moo3_sim::economy::Ledger {
            bio: Fixed::from_int(12),
            industry: Fixed::from_int(7),
            ..Default::default()
        };
        moo3_sim::system::Planet {
            orbit,
            variant: 0,
            body: moo3_sim::system::Body {
                size: 2,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                terraformed: None,
                regions: vec![region(3, 0), region(2, 4)],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            owner,
            economy,
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
        }
    }

    #[test]
    fn lists_the_empires_planets() {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let me = EmpireId(1);
        let star = moo3_sim::system::StarInfo {
            luminosity_class: "V".into(),
            spectral: "G2".into(),
            temperature: 5800,
            luminosity: moo3_core::Fixed::ONE,
            mass: moo3_core::Fixed::ONE,
            radius: moo3_core::Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        state.galaxy.systems = vec![
            None,
            Some(moo3_sim::system::StarSystem {
                star,
                planets: vec![planet(2, Some(me)), planet(3, None), planet(5, Some(me))],
            }),
        ];
        let rows = planet_rows(&state, me);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].cells(),
            ["Star 1 I", "5.0", "12", "0", "7", "Revolt"].map(String::from)
        );
        assert_eq!(rows[1].name, "Star 1 III");
        state.galaxy.names = vec!["Alpha".into(), "Beta".into()];
        assert_eq!(planet_rows(&state, me)[1].name, "Beta III");
        assert_eq!(production(&state, me), [24, 0, 14]);
    }

    #[test]
    fn roman_numerals() {
        let r: Vec<_> = [1, 2, 3, 4, 5, 9, 10, 14, 40, 99].map(roman).to_vec();
        assert_eq!(
            r,
            ["I", "II", "III", "IV", "V", "IX", "X", "XIV", "XL", "XCIX"]
        );
    }

    #[test]
    fn unrest_names() {
        assert_eq!(unrest_name(0), "Content");
        assert_eq!(unrest_name(2), "Unrest");
        assert_eq!(unrest_name(4), "Revolt");
        assert_eq!(unrest_name(5), "Subjugated");
    }

    #[test]
    fn view_names_the_turn_and_hides_menus() {
        let state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let v = view(&state, None);
        assert_eq!(v.texts.get("TimeDspR").map(String::as_str), Some("TURN 0"));
        assert!(v.hide.iter().any(|h| h == "ChatDspR"));
    }
}
