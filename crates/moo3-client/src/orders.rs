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
#[cfg(test)]
pub(crate) fn send(state: &GameState, player: EmpireId, from: StarId, to: StarId) -> Vec<Command> {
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

/// How a click on a star sends the picked task forces there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Along the lanes, dropping the route they had.
    Lanes,
    /// Along the lanes from the end of the route they have (Shift; the
    /// port's own).
    On,
    /// Straight there, off the lanes (Ctrl, `0x44d445`).
    Straight,
}

/// How many turns the task forces `picked` need for `to`, where `orders`
/// sends them: the fewest and the most (`0x44d290`). One that is there
/// needs none. `None` when no way there is known.
pub fn arrival(
    state: &GameState,
    picked: &[TaskForceId],
    to: StarId,
    orders: &[Command],
) -> Option<(u32, u32)> {
    let there = |id: TaskForceId| {
        let force = state.fleets.task_forces.get(id.0 as usize);
        force.is_some_and(|t| t.star == to && t.travel.is_none())
    };
    let turns = picked
        .iter()
        .filter_map(|id| match heading(state, *id, orders) {
            Some((_, turns)) => turns,
            None => there(*id).then_some(0),
        });
    turns.fold(None, |all: Option<(u32, u32)>, n| {
        let (low, high) = all.unwrap_or((n, n));
        Some((low.min(n), high.max(n)))
    })
}

/// Orders that send the player's task forces `picked` to `to` the `way`
/// given (`moo3_sim::travel::path`), as the original's map does once task
/// forces are picked in the ship panel and a star clicked. Task forces not
/// the player's, gone, or already there with nothing planned get nothing.
pub fn send_picked(
    state: &GameState,
    player: EmpireId,
    picked: &[TaskForceId],
    to: StarId,
    way: Way,
    queued: &[Command],
) -> Vec<Command> {
    let append = way == Way::On;
    let routes = planned_routes(state, queued);
    let mut out = Vec::new();
    for &id in picked {
        let Some(t) = state
            .fleets
            .task_forces
            .get(id.0 as usize)
            .filter(|t| t.owner == player && t.active())
        else {
            continue;
        };
        let planned = routes
            .iter()
            .find(|(r, _)| *r == id)
            .map(|(_, r)| r.as_slice())
            .unwrap_or(&[]);
        let here = t.travel.as_ref().map_or(t.star, |l| l.to);
        let from = if append {
            planned.last().copied().unwrap_or(here)
        } else {
            here
        };
        let path = match way {
            Way::Straight if from != to => vec![to],
            _ => moo3_sim::travel::path(state, player, from, to),
        };
        if path.is_empty() && (append || (planned.is_empty() && t.travel.is_none())) {
            continue;
        }
        if !append {
            out.push(Command::AddWaypoint {
                task_force: id,
                star: None,
            });
        }
        out.extend(path.into_iter().map(|s| Command::AddWaypoint {
            task_force: id,
            star: Some(s),
        }));
    }
    out
}

/// Where task force `id` will be headed once this turn's orders are in,
/// and in how many turns it gets to the end of that (`None` when it goes
/// nowhere or the turns are not known).
pub fn heading(
    state: &GameState,
    id: TaskForceId,
    queued: &[Command],
) -> Option<(StarId, Option<u32>)> {
    let routes = planned_routes(state, queued);
    let route = routes
        .iter()
        .find(|(r, _)| *r == id)
        .map(|(_, r)| r.clone());
    let t = state.fleets.task_forces.get(id.0 as usize)?;
    match route {
        Some(r) => {
            let last = *r.last()?;
            Some((last, moo3_sim::travel::eta(state, id, &r)))
        }
        None => {
            let leg = t.travel.as_ref()?;
            Some((leg.to, moo3_sim::travel::eta(state, id, &[])))
        }
    }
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
        let (task_force, star) = match c {
            Command::AddWaypoint { task_force, star } => (task_force, star),
            // CLEAR AI ORDERS drops the route with the order.
            Command::ClearDuty { task_force } => (task_force, &None),
            _ => continue,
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

    pub(crate) fn game() -> GameState {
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

    /// A task force with no ships, at `star`.
    pub(crate) fn force(owner: EmpireId, star: StarId) -> moo3_sim::fleet::TaskForce {
        moo3_sim::fleet::TaskForce {
            id: TaskForceId(0),
            owner,
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star,
            rings: Default::default(),
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            troops: Vec::new(),
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: false,
            strike_orbit: None,
            landings: 0,
            formed_with: None,
        }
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
    fn sends_picked_task_forces_along_the_lanes() {
        let Some(state) = real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.expect("a home star");
        let mine = task_forces_at(&state, me, home);
        let (first, rest) = mine.split_first().expect("task forces at home");
        // The farthest star the lanes reach, so the path has steps.
        let far = (0..state.galaxy.stars.len() as u32)
            .map(StarId)
            .filter(|&s| s != home)
            .max_by_key(|&s| moo3_sim::travel::path(&state, me, home, s).len())
            .expect("another star");
        let path = moo3_sim::travel::path(&state, me, home, far);
        assert_eq!(path.last(), Some(&far));
        let orders = send_picked(&state, me, &[*first], far, Way::Lanes, &[]);
        assert_eq!(orders.len(), path.len() + 1, "{orders:?}");
        assert!(matches!(orders[0], Command::AddWaypoint { star: None, .. }));
        // Only the picked one moves; heading and turns follow the orders.
        let routes = planned_routes(&state, &orders);
        assert_eq!(routes, [(*first, path.clone())]);
        let (to, eta) = heading(&state, *first, &orders).expect("a heading");
        assert_eq!(to, far);
        assert!(eta.is_some_and(|n| n >= 1), "{eta:?}");
        for id in rest {
            assert_eq!(heading(&state, *id, &orders), None);
        }
        // Shift goes on from the end of what is planned.
        // The turns that takes, and straight there it is one leg.
        let turns = arrival(&state, &[*first], far, &orders).unwrap();
        assert!(turns.0 == turns.1 && turns.0 > 0, "{turns:?}");
        assert_eq!(arrival(&state, &[*first], far, &[]), None);
        // To the star it is at: none, also where the click drops its way.
        assert_eq!(arrival(&state, &[*first], home, &[]), Some((0, 0)));
        let stay = send_picked(&state, me, &[*first], home, Way::Lanes, &orders);
        assert_eq!(stay.len(), 1);
        let all = [orders.clone(), stay].concat();
        assert_eq!(arrival(&state, &[*first], home, &all), Some((0, 0)));
        let straight = send_picked(&state, me, &[*first], far, Way::Straight, &[]);
        assert_eq!(planned_routes(&state, &straight), [(*first, vec![far])]);
        let back = send_picked(&state, me, &[*first], home, Way::On, &orders);
        assert!(!back
            .iter()
            .any(|c| matches!(c, Command::AddWaypoint { star: None, .. })));
        let mut all = orders.clone();
        all.extend(back);
        let routes = planned_routes(&state, &all);
        assert_eq!(routes[0].1.first(), path.first());
        assert_eq!(routes[0].1.last(), Some(&home));
        // Nothing for a star it is at with nothing planned, nor for another
        // empire's task force.
        assert!(send_picked(&state, me, &[*first], home, Way::Lanes, &[]).is_empty());
        // Computers start with none, so one of its own changes hands.
        let mut taken = state.clone();
        taken.fleets.task_forces[first.0 as usize].owner = EmpireId(2);
        assert!(send_picked(&taken, me, &[*first], far, Way::Lanes, &[]).is_empty());
        // The sim takes them.
        let mut session = crate::Session::new(state, Some(me));
        for c in all {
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
