//! Orders the map gives: the player's task forces and where they go.

use moo3_core::{EmpireId, StarId, TaskForceId};
use moo3_sim::{Command, GameState};

/// The player's task forces at `star` that can take orders (not
/// disbanded, not on an Antaran expedition), in id order.
pub fn task_forces_at(state: &GameState, player: EmpireId, star: StarId) -> Vec<TaskForceId> {
    state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == player && t.active() && t.star == star && t.travel.is_none())
        .map(|t| t.id)
        .collect()
}

/// Orders that send every one of the player's task forces at `from`
/// straight to `to`: each route is cleared, then `to` added (order 64).
pub fn send(state: &GameState, player: EmpireId, from: StarId, to: StarId) -> Vec<Command> {
    if from == to {
        return Vec::new();
    }
    task_forces_at(state, player, from)
        .into_iter()
        .flat_map(|task_force| {
            [
                Command::AddWaypoint {
                    task_force,
                    star: None,
                },
                Command::AddWaypoint {
                    task_force,
                    star: Some(to),
                },
            ]
        })
        .collect()
}

/// Where each task force will be headed once this turn's orders are in:
/// its route, replaced or extended by the queued waypoint orders.
pub fn planned_routes(state: &GameState, queued: &[Command]) -> Vec<(TaskForceId, Vec<StarId>)> {
    let mut routes: Vec<(TaskForceId, Vec<StarId>)> = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.active() && !t.route.is_empty())
        .map(|t| (t.id, t.route.clone()))
        .collect();
    for c in queued {
        let Command::AddWaypoint { task_force, star } = c else {
            continue;
        };
        let i = match routes.iter().position(|(id, _)| id == task_force) {
            Some(i) => i,
            None => {
                routes.push((*task_force, Vec::new()));
                routes.len() - 1
            }
        };
        match star {
            Some(s) => routes[i].1.push(*s),
            None => routes[i].1.clear(),
        }
    }
    routes.retain(|(_, r)| !r.is_empty());
    routes
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

    fn game() -> GameState {
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: if i == 1 {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        GameState::with_empires(5, &GalaxyConfig::default(), &setups)
    }

    /// A game with the install's starting fleets, when there is one.
    pub(crate) fn real_game() -> Option<GameState> {
        let install = moo3_data::Install::from_env()?.ok()?;
        let g = install.rules().ok()?.game_rules().ok()?;
        let designs = install.ship_designs().ok()?;
        let config = GalaxyConfig {
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(moo3_sim::RaceRules::new(&g, 2)),
            fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(&g, &designs))),
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: if i == 0 {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        Some(GameState::with_empires(5, &config, &setups))
    }

    #[test]
    fn sends_the_players_task_forces_from_a_star() {
        let Some(state) = real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let Some(home) = state.empires[1].home else {
            panic!("no home star");
        };
        let mine = task_forces_at(&state, me, home);
        assert!(!mine.is_empty());
        let to = StarId(if home.0 == 0 { 1 } else { 0 });
        let orders = send(&state, me, home, to);
        assert_eq!(orders.len(), mine.len() * 2);
        assert!(send(&state, me, home, home).is_empty());
        // Nobody else's task forces are ordered.
        for c in &orders {
            if let Command::AddWaypoint { task_force, .. } = c {
                assert!(mine.contains(task_force));
            }
        }
        let routes = planned_routes(&state, &orders);
        assert!(mine
            .iter()
            .all(|t| routes.iter().any(|(id, r)| id == t && r == &vec![to])));
        // The orders are ones the sim takes.
        let mut session = crate::Session::new(state, Some(me));
        for c in orders {
            session.queue(c);
        }
        let report = session.end_turn();
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    }

    #[test]
    fn queued_waypoints_replace_or_extend_routes() {
        let state = game();
        let tf = TaskForceId(0);
        let wp = |s: Option<u32>| Command::AddWaypoint {
            task_force: tf,
            star: s.map(StarId),
        };
        let q = [wp(Some(3)), wp(Some(4)), wp(None), wp(Some(7))];
        assert_eq!(planned_routes(&state, &q), [(tf, vec![StarId(7)])]);
        assert!(planned_routes(&state, &q[..3]).is_empty());
    }
}
