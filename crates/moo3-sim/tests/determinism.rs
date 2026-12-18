//! The simulation must be fully reproducible from its seed.

use moo3_core::Fixed;
use moo3_sim::{GalaxyConfig, GameState};

#[test]
fn same_seed_gives_same_galaxy() {
    let config = GalaxyConfig::default();
    let a = GameState::new(1234, &config);
    let b = GameState::new(1234, &config);
    assert_eq!(a.galaxy, b.galaxy);
    assert_ne!(a.galaxy, GameState::new(1235, &config).galaxy);
}

#[test]
fn stars_lie_inside_radius_and_apart() {
    let config = GalaxyConfig {
        star_count: 100,
        ..GalaxyConfig::default()
    };
    let state = GameState::new(99, &config);
    let stars = &state.galaxy.stars;
    assert!(stars.len() > 90 && stars.len() <= 100, "{}", stars.len());
    let r = Fixed::from_int(config.sprinkle_radius);
    let min = Fixed::from_int(config.min_separation);
    for (i, star) in stars.iter().enumerate() {
        assert_eq!(star.id.0 as usize, i);
        let d2 = star.position.distance_squared(Default::default());
        assert!(d2 <= r * r);
        for other in &stars[..i] {
            assert!(star.position.distance_squared(other.position) >= min * min);
        }
    }
    // Nearest the centre first.
    assert!(stars
        .windows(2)
        .all(|w| w[0].position.distance_squared(Default::default())
            <= w[1].position.distance_squared(Default::default())));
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
    let config = GalaxyConfig::from_original(&shape, None).unwrap();
    assert_eq!(config.star_count, 120);
    assert_eq!((config.bulge_radius, config.sprinkle_radius), (90, 150));
    assert_eq!(config.arms, 0, "no arm layout");
    let n = GameState::new(5, &config).galaxy.stars.len();
    assert!(n > 100 && n <= 120, "{n}");

    shape.menu = GalaxyMenu::StarLanes;
    assert!(GalaxyConfig::from_original(&shape, None).is_none());
}

#[test]
fn spiral_arms_and_specials() {
    use moo3_data::rules::specials::GalacticSpecial;
    use moo3_sim::galaxy::StarKind;
    // The original's "2 Arm Galaxy, Large" settings.
    let rule = |lo, hi| GalacticSpecial {
        min_number: hi,
        max_number: lo,
        d12: [0; 12],
        chance: None,
    };
    let config = GalaxyConfig {
        star_count: 150,
        arm_percent: 45,
        bulge_percent: 25,
        arms: 2,
        segments: 14,
        segment_length: 25,
        segment_rotation: 375,
        segment_length_increment: 2,
        segment_rotation_decrement: 0,
        max_from_arm: 35,
        bulge_radius: 120,
        sprinkle_radius: 200,
        min_separation: 10,
        black_holes: Some(rule(50, 80)),
        neutron_stars: Some(rule(20, 40)),
        lanes: None,
        ..GalaxyConfig::default()
    };
    let g = GameState::new(3, &config).galaxy;
    assert!(g.stars.len() > 120, "{}", g.stars.len());
    let count = |k| g.stars.iter().filter(|s| s.kind == k).count();
    // 150 / 50..80 = 1 or 2 black holes; 150 / 20..40 = 3 to 7 neutron stars.
    assert!((1..=3).contains(&count(StarKind::BlackHole)));
    assert!((3..=7).contains(&count(StarKind::NeutronStar)));
    assert_eq!(g.stars[0].kind, StarKind::Normal);
    // Arms reach well past the bulge.
    let far = g
        .stars
        .iter()
        .filter(|s| s.position.distance(Default::default()) > Fixed::from_int(200))
        .count();
    assert!(far > 0);
}

#[test]
fn lanes_connect_the_galaxy() {
    use moo3_sim::StarKind;
    let config = GalaxyConfig {
        star_count: 120,
        ..GalaxyConfig::default()
    };
    let g = GameState::new(11, &config).galaxy;
    let max = config.lanes.as_ref().unwrap().max_lanes_per_star as usize;
    assert!(!g.lanes.is_empty());
    let mut seen = std::collections::BTreeSet::new();
    for l in &g.lanes {
        assert_ne!(l.from, l.to);
        let key = (l.from.0.min(l.to.0), l.from.0.max(l.to.0));
        assert!(seen.insert(key), "duplicate lane {key:?}");
    }
    // Every normal star is reached from the centre star (lanes keep growing
    // with a longer reach until no star is left out).
    let mut reached = vec![false; g.stars.len()];
    let mut todo = vec![g.stars[0].id];
    reached[0] = true;
    while let Some(s) = todo.pop() {
        for t in g.lane_neighbours(s) {
            if !reached[t.0 as usize] {
                reached[t.0 as usize] = true;
                todo.push(t);
            }
        }
    }
    for (s, r) in g.stars.iter().zip(&reached) {
        if s.kind == StarKind::Normal {
            assert!(*r, "star {} not connected", s.id.0);
        }
    }
    // The growth rounds respect the limit; only stars that join late (which
    // may link to a busy star, as in the original) can push a star past it.
    let over = g
        .stars
        .iter()
        .filter(|s| g.lane_neighbours(s.id).count() > max)
        .count();
    assert!(over * 5 < g.stars.len(), "{over} stars over the limit");
}

#[test]
fn wormholes_and_nebulae() {
    use moo3_data::rules::specials::GalacticSpecial;
    use moo3_sim::StarKind;
    let config = GalaxyConfig {
        star_count: 200,
        wormholes: Some(GalacticSpecial {
            min_number: 40,
            max_number: 20,
            d12: [1; 12],
            chance: Some(75),
        }),
        offroad: Some(moo3_data::rules::galaxy::OffroadLanes {
            short_distance: 30,
            medium_distance: 45,
            long_distance: 60,
            short_max_per_star: 4,
            medium_max_per_star: 5,
            long_max_per_star: 3,
        }),
        ..GalaxyConfig::default()
    };
    let g = GameState::new(5, &config).galaxy;
    assert!(!g.offroad.is_empty());
    let mut pairs = std::collections::BTreeSet::new();
    for l in g.lanes.iter().chain(&g.offroad) {
        let key = (l.from.0.min(l.to.0), l.from.0.max(l.to.0));
        assert!(pairs.insert(key), "two links between {key:?}");
    }
    for l in &g.offroad {
        for s in [l.from, l.to] {
            assert_eq!(g.stars[s.0 as usize].kind, StarKind::Normal);
        }
    }
    assert!(!g.wormholes.is_empty());
    for w in &g.wormholes {
        assert_ne!(w.a, w.b);
        assert!((4..11).contains(&w.length));
        for s in [w.a, w.b] {
            assert_eq!(g.stars[s.0 as usize].kind, StarKind::Normal);
        }
    }
    // 200 stars: between 5 and 10 nebulae.
    assert!((5..=10).contains(&g.nebulae.len()), "{}", g.nebulae.len());
    // No star sheet given, so no systems.
    assert!(g.systems.iter().all(Option::is_none));
    assert_eq!(GameState::new(5, &config).galaxy, g);
}

#[test]
fn starting_positions() {
    use moo3_data::rules::HomeworldSelection;
    use moo3_sim::{Controller, EmpireSetup, StartPreference};
    let config = GalaxyConfig {
        star_count: 150,
        start: HomeworldSelection {
            min_homeworld_size: 5,
            min_separation: 2,
            min_star_lanes: 2,
            cluster_mod: 2,
            ideal_planet: [0; 8],
        },
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..6)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: [
                StartPreference::Inner,
                StartPreference::Outer,
                StartPreference::Either,
            ][i % 3],
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(9, &config, &setups);
    let g = &s.galaxy;
    assert_eq!(g.orion, Some(g.stars[0].id));
    assert_eq!(g.antaran_x.len(), 5);
    // The New Orions live at Orion; every player has a home of its own.
    assert_eq!(s.empires[0].home, g.orion);
    let homes: Vec<_> = s.empires[1..].iter().filter_map(|e| e.home).collect();
    assert_eq!(homes.len(), 6, "every empire placed");
    let mut used = std::collections::BTreeSet::new();
    for h in homes.iter().chain(&g.antaran_x) {
        assert_ne!(Some(*h), g.orion);
        assert!(used.insert(h.0), "star {} used twice", h.0);
        assert!(g.lane_neighbours(*h).count() >= 2);
        assert!(!g.wormholes.iter().any(|w| w.a == *h || w.b == *h));
    }
    // Homes are at least one lane jump from each other (the separation
    // may have been lowered from 2, but never below 1 here).
    for &h in &homes {
        for t in g.lane_neighbours(h) {
            assert!(!homes.contains(&t), "homes {} and {} adjacent", h.0, t.0);
        }
    }
    assert_eq!(GameState::with_empires(9, &config, &setups), s);
}
