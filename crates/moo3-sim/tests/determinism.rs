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

#[test]
fn galaxy_config_from_original_shape() {
    use moo3_data::rules::galaxy::{Distances, GalaxyConfiguration, GalaxyMenu, StarCounts};
    let mut shape = GalaxyConfiguration {
        name: "Test".into(),
        key: "A".into(),
        menu: GalaxyMenu::Shape,
        stars: Some(StarCounts {
            total: 120,
            arm_percent: 40,
            bulge_percent: 20,
        }),
        arms: None,
        lanes: None,
        lane_chance: None,
        distances: Distances {
            max_from_arm: None,
            bulge_radius: Some(90),
            sprinkle_radius: Some(150),
            min_star_separation: Some(10),
            min_lane_separation: None,
        },
        specials: vec![],
        initial_zoom: None,
        string_tag: String::new(),
        offroad: None,
    };
    let config = GalaxyConfig::from_original(&shape).unwrap();
    assert_eq!(config.star_count, 120);
    assert_eq!(config.radius, 150.0);
    assert_eq!(GameState::new(5, &config).galaxy.stars.len(), 120);

    shape.menu = GalaxyMenu::StarLanes;
    assert!(GalaxyConfig::from_original(&shape).is_none());
}
