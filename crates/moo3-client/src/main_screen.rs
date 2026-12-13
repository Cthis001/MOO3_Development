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

/// The main screen's texts for `player`'s empire (or, watching, the first
/// living one).
pub fn view(state: &GameState, player: Option<EmpireId>) -> View {
    let mut v = View {
        hide: HIDDEN.iter().map(|s| (*s).to_owned()).collect(),
        ..View::default()
    };
    let shown = player.or_else(|| {
        state
            .empires
            .iter()
            .find(|e| e.alive && e.id.0 > 0)
            .map(|e| e.id)
    });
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

    #[test]
    fn view_names_the_turn_and_hides_menus() {
        let state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let v = view(&state, None);
        assert_eq!(v.texts.get("TimeDspR").map(String::as_str), Some("TURN 0"));
        assert!(v.hide.iter().any(|h| h == "ChatDspR"));
    }
}
