//! What the player has found, for the screens of a 1.3 game (plan row
//! 10.24). The original's star panel, system screen and Exchange Items ask
//! nothing about it, and a game of the original's keeps that: there
//! everything counts as found here. See `docs/plans/show-only-found-1.3.md`.

use moo3_core::{EmpireId, StarId};
use moo3_sim::fleet::{Ship, TaskForce};
use moo3_sim::fog::Scan;
use moo3_sim::system::Planet;
use moo3_sim::GameState;

/// Whose knowledge the screens go by: `None` in a game of the original's and
/// for someone who only watches, who see everything.
fn asks(state: &GameState, viewer: Option<EmpireId>) -> Option<EmpireId> {
    viewer.filter(|_| !state.edition.is_original())
}

/// Whether `viewer` has found a planet, and so knows who holds it: its scan
/// shows the surface. Exploring a star scans all its planets.
pub fn planet(state: &GameState, viewer: Option<EmpireId>, p: &Planet) -> bool {
    asks(state, viewer)
        .is_none_or(|v| p.owner == Some(v) || moo3_sim::fog::scan(p, v) >= Scan::Surface)
}

/// The same for the planet at a star's orbit.
pub fn planet_at(state: &GameState, viewer: EmpireId, star: StarId, orbit: u8) -> bool {
    crate::main_screen::planet_at(state, star.0 as usize, orbit)
        .is_some_and(|p| planet(state, Some(viewer), p))
}

/// Whether `viewer` sees a task force: as the galaxy map, by the last scan.
pub fn task_forces(
    state: &GameState,
    viewer: Option<EmpireId>,
) -> impl Fn(&TaskForce) -> bool + '_ {
    let sees = asks(state, viewer).map(|v| moo3_sim::sight::seen_by(state, v));
    move |t| sees.as_ref().is_none_or(|sees| sees(t))
}

/// Whether `viewer` sees the system ships at a star, which no scan marks:
/// where its scan would show it a task force there now.
pub fn system_ships(
    state: &GameState,
    viewer: Option<EmpireId>,
    star: StarId,
) -> impl Fn(&Ship) -> bool + '_ {
    let viewer = asks(state, viewer);
    // Worked out only for a star with ships to ask about.
    let sight = std::cell::OnceCell::new();
    move |s| {
        let Some(v) = viewer.filter(|&v| v != s.owner) else {
            return true;
        };
        let cloaked = state
            .design(s.owner, s.design)
            .is_some_and(moo3_sim::fleet::Design::cloaked);
        sight
            .get_or_init(|| moo3_sim::sight::of_empire(state, v, false))
            .sees_at(star, cloaked)
    }
}
