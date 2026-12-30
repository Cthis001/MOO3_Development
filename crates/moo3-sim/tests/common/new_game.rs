//! New games as START NEW GAME sets them up, for the measuring tests.

use std::sync::Arc;

use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_sim::GalaxyConfig;

/// A number from the environment, or `or`.
pub fn number<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).map_or(or, |v| v.parse().ok().unwrap())
}

/// The set-up START NEW GAME makes at Easy with the galaxy of `key`, one
/// computer player and everything else as it opens.
pub fn set_up(key: &str) -> (GalaxyConfig, Vec<u8>) {
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap();
    let rows = moo3_data::rules::galaxy::load(&rules).unwrap();
    let row = |menu, key: &str| {
        rows.iter()
            .find(|g| g.menu == menu && g.key == key)
            .unwrap()
    };
    let game = rules.game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let difficulty: usize = number("MOO3_DIFFICULTY", 0);
    let specials = moo3_data::rules::specials::load(&rules).unwrap();
    let shape = row(GalaxyMenu::Shape, key);
    eprintln!("{} {:?}", shape.name, shape.stars.as_ref().map(|s| s.total));
    let base = GalaxyConfig::from_original(
        shape,
        Some(&specials.for_setting(number("MOO3_SPECIALS", 0))),
    )
    .unwrap();
    let config = GalaxyConfig {
        systems: Some(Arc::new(moo3_data::rules::starsheet::load(&rules).unwrap())),
        start: moo3_data::rules::start::load(&rules).unwrap(),
        races: Some(moo3_sim::RaceRules::with_names(
            &game,
            difficulty,
            &install.leader_names().unwrap(),
        )),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&game, &designs))),
        planet_specials: Some(moo3_sim::specials::SpecialRules::new(&game, 0)),
        event_frequency: 1,
        victories: [true, true, true],
        ..base.with_lanes(row(GalaxyMenu::StarLanes, "H"))
    };
    let races = moo3_data::rules::race::load(&rules).unwrap();
    (config, playable(&races))
}

/// The races of the race list (`moo3_client::choose_race::Races::build`).
fn playable(rows: &[moo3_data::rules::race::Race]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in 0..moo3_sim::empire::SPECIES_GROUPS {
        let members = rows
            .iter()
            .filter(|r| r.ui_species == Some(i64::from(group)));
        out.extend((0..members.count()).map(|n| moo3_sim::empire::race_choice(group, n as u8)));
    }
    out
}
