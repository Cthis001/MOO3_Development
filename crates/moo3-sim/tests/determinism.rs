//! The simulation must be fully reproducible from its seed.

use moo3_sim::{GalaxyConfig, GameState};

#[test]
fn same_seed_gives_same_galaxy() {
    let config = GalaxyConfig::default();
    let a = GameState::new(1234, &config);
    let b = GameState::new(1234, &config);
    let pos = |s: &GameState| -> Vec<(f64, f64)> {
        s.galaxy
            .stars
            .iter()
            .map(|st| (st.position.x, st.position.y))
            .collect()
    };
    assert_eq!(pos(&a), pos(&b));
}

#[test]
fn stars_lie_inside_radius() {
    let config = GalaxyConfig {
        star_count: 500,
        radius: 50.0,
    };
    let state = GameState::new(99, &config);
    assert_eq!(state.galaxy.stars.len(), 500);
    for star in &state.galaxy.stars {
        assert!(star.position.distance(Default::default()) <= config.radius);
    }
}

#[test]
fn long_game_runs_without_panicking() {
    let mut state = GameState::new(7, &GalaxyConfig::default());
    for expected in 1..=1000 {
        assert_eq!(state.advance_turn().turn, expected);
    }
}
