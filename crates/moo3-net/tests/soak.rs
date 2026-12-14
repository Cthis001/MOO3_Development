//! Multiplayer soak (plan 4.10) on the built-in galaxy. The headless
//! runner's `--players` runs the same on the original's galaxies.
//! `MOO3_SOAK_TURNS` sets the length (default 40).

use moo3_net::{soak::Soak, TurnError};
use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

fn soak(tamper: Option<(u8, u32)>) -> Soak {
    Soak {
        seed: 2026,
        config: GalaxyConfig {
            star_count: 60,
            ..GalaxyConfig::default()
        },
        // Four people and two AI empires.
        empires: (0..6)
            .map(|i| EmpireSetup {
                name: format!("Empire {i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect(),
        people: 4,
        turns: std::env::var("MOO3_SOAK_TURNS")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(40),
        tamper,
    }
}

#[test]
fn several_machines_play_a_long_game_in_step() {
    let a = soak(None).run().unwrap();
    // The same game again comes out the same.
    assert_eq!(soak(None).run().unwrap(), a);
}

#[test]
fn a_machine_that_drifts_is_caught() {
    match soak(Some((2, 3))).run() {
        // Turn 3's hash was fine; the drift shows in turn 4's.
        Err(TurnError::Desync { empire, divergence }) => {
            assert_eq!(empire, 2);
            assert_eq!(divergence.turn, 4);
            assert!(divergence.parts.contains(&"empires"), "{divergence:?}");
        }
        other => panic!("{other:?}"),
    }
}
