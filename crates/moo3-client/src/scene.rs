//! What the galaxy map shows, built from the simulation's state: stars,
//! star lanes and task forces, in galaxy coordinates. The renderer turns
//! it into pixels with the [`crate::Camera`].

use moo3_core::EmpireId;
use moo3_sim::{GameState, StarKind};

/// One thing to draw. Sizes are in pixels so the map stays readable at
/// any zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A filled disc at a galaxy point.
    Disc {
        at: [f32; 2],
        radius: f32,
        color: [f32; 4],
    },
    /// A ring (a disc's outline).
    Ring {
        at: [f32; 2],
        radius: f32,
        color: [f32; 4],
    },
    /// A straight line between two galaxy points.
    Line {
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        color: [f32; 4],
    },
}

/// Everything on the map, drawn in order (lanes first, then stars, then
/// task forces).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub shapes: Vec<Shape>,
    /// The smallest box holding every star, for [`crate::Camera::fit`].
    pub bounds: Option<([f32; 2], [f32; 2])>,
}

const LANE: [f32; 4] = [0.25, 0.35, 0.55, 1.0];
const OFFROAD: [f32; 4] = [0.18, 0.2, 0.25, 1.0];
const STAR: [f32; 4] = [0.95, 0.92, 0.8, 1.0];
const BLACK_HOLE: [f32; 4] = [0.45, 0.2, 0.55, 1.0];
const NEUTRON_STAR: [f32; 4] = [0.6, 0.85, 1.0, 1.0];

/// A colour for each empire slot (the New Orions are slot 0).
pub fn empire_color(e: EmpireId) -> [f32; 4] {
    const COLORS: [[f32; 4]; 9] = [
        [0.85, 0.85, 0.85, 1.0],
        [0.9, 0.25, 0.2, 1.0],
        [0.25, 0.55, 0.95, 1.0],
        [0.3, 0.85, 0.35, 1.0],
        [0.95, 0.8, 0.2, 1.0],
        [0.75, 0.35, 0.9, 1.0],
        [0.2, 0.85, 0.85, 1.0],
        [0.95, 0.55, 0.15, 1.0],
        [0.95, 0.45, 0.7, 1.0],
    ];
    COLORS[e.0 as usize % COLORS.len()]
}

fn point(state: &GameState, star: moo3_core::StarId) -> Option<[f32; 2]> {
    state
        .galaxy
        .stars
        .get(star.0 as usize)
        .map(|s| [s.position.x.to_f64() as f32, s.position.y.to_f64() as f32])
}

impl Scene {
    pub fn build(state: &GameState) -> Scene {
        let mut shapes = Vec::new();
        let galaxy = &state.galaxy;
        for (lanes, color, width) in [(&galaxy.offroad, OFFROAD, 1.0), (&galaxy.lanes, LANE, 1.5)] {
            for l in lanes {
                if let (Some(a), Some(b)) = (point(state, l.from), point(state, l.to)) {
                    shapes.push(Shape::Line {
                        from: a,
                        to: b,
                        width,
                        color,
                    });
                }
            }
        }
        let mut bounds: Option<([f32; 2], [f32; 2])> = None;
        for star in &galaxy.stars {
            let Some(at) = point(state, star.id) else {
                continue;
            };
            bounds = Some(match bounds {
                None => (at, at),
                Some((lo, hi)) => (
                    [lo[0].min(at[0]), lo[1].min(at[1])],
                    [hi[0].max(at[0]), hi[1].max(at[1])],
                ),
            });
            let color = match star.kind {
                StarKind::Normal => STAR,
                StarKind::BlackHole => BLACK_HOLE,
                StarKind::NeutronStar => NEUTRON_STAR,
            };
            shapes.push(Shape::Disc {
                at,
                radius: 4.0,
                color,
            });
            // A ring in the colour of the empire holding most of the
            // star's planets.
            if let Some(owner) = owner_of(state, star.id) {
                shapes.push(Shape::Ring {
                    at,
                    radius: 8.0,
                    color: empire_color(owner),
                });
            }
        }
        for tf in state.fleets.task_forces.iter().filter(|t| !t.disbanded) {
            let Some(at) = point(state, tf.star) else {
                continue;
            };
            // On a lane, part of the way to the next star.
            let at = match &tf.travel {
                Some(leg) => match point(state, leg.to) {
                    Some(to) if leg.total > moo3_core::Fixed::ZERO => {
                        let t = (leg.progress.to_f64() / leg.total.to_f64()).clamp(0.0, 1.0) as f32;
                        [at[0] + (to[0] - at[0]) * t, at[1] + (to[1] - at[1]) * t]
                    }
                    _ => at,
                },
                None => [at[0], at[1]],
            };
            shapes.push(Shape::Disc {
                at: [at[0], at[1]],
                radius: 2.5,
                color: empire_color(tf.owner),
            });
        }
        Scene { shapes, bounds }
    }
}

impl Scene {
    /// Draws each route (a task force and the stars it will go to, in
    /// order) as lines in its owner's colour.
    pub fn add_routes(
        &mut self,
        state: &GameState,
        routes: &[(moo3_core::TaskForceId, Vec<moo3_core::StarId>)],
    ) {
        for (id, stars) in routes {
            let Some(tf) = state.fleets.task_forces.get(id.0 as usize) else {
                continue;
            };
            let color = empire_color(tf.owner);
            let mut from = point(state, tf.star);
            for s in stars {
                let to = point(state, *s);
                if let (Some(a), Some(b)) = (from, to) {
                    self.shapes.push(Shape::Line {
                        from: a,
                        to: b,
                        width: 2.5,
                        color,
                    });
                }
                from = to;
            }
        }
    }
}

/// Where a star is on the map, in parsecs.
pub fn star_point(state: &GameState, star: moo3_core::StarId) -> Option<[f32; 2]> {
    point(state, star)
}

/// The star drawn nearest the pixel `px`, if one is within `reach` pixels.
pub fn star_at(
    state: &GameState,
    camera: &crate::Camera,
    px: [f32; 2],
    reach: f32,
) -> Option<moo3_core::StarId> {
    let mut best: Option<(f32, moo3_core::StarId)> = None;
    for star in &state.galaxy.stars {
        let Some(at) = point(state, star.id) else {
            continue;
        };
        let s = camera.to_screen(at);
        let d = (s[0] - px[0]).hypot(s[1] - px[1]);
        if d <= reach && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, star.id));
        }
    }
    best.map(|(_, id)| id)
}

/// The empire owning the most planets at a star (lowest id on a tie).
pub fn owner_of(state: &GameState, star: moo3_core::StarId) -> Option<EmpireId> {
    let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
    let mut counts: Vec<(EmpireId, usize)> = Vec::new();
    for owner in system.planets.iter().filter_map(|p| p.owner) {
        match counts.iter_mut().find(|(e, _)| *e == owner) {
            Some((_, n)) => *n += 1,
            None => counts.push((owner, 1)),
        }
    }
    counts.sort_by_key(|&(e, n)| (std::cmp::Reverse(n), e.0));
    counts.first().map(|&(e, _)| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

    fn game() -> GameState {
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
            })
            .collect();
        GameState::with_empires(3, &GalaxyConfig::default(), &setups)
    }

    #[test]
    fn a_click_picks_the_nearest_star() {
        let s = game();
        let mut cam = crate::Camera::new([800.0, 600.0]);
        if let Some((lo, hi)) = Scene::build(&s).bounds {
            cam.fit(lo, hi);
        }
        for star in s.galaxy.stars.iter().take(20) {
            let Some(at) = star_point(&s, star.id) else {
                continue;
            };
            let px = cam.to_screen(at);
            let got = star_at(&s, &cam, [px[0] + 0.5, px[1]], 10.0);
            // Another star may sit closer to the click, never farther.
            let got_px = got
                .and_then(|g| star_point(&s, g))
                .map(|p| cam.to_screen(p));
            let d = got_px.map(|g| (g[0] - px[0] - 0.5).hypot(g[1] - px[1]));
            assert!(d.is_some_and(|d| d <= 0.5 + 1e-3), "{:?}", star.id);
        }
        assert_eq!(star_at(&s, &cam, [-1000.0, -1000.0], 10.0), None);
    }

    #[test]
    fn every_star_and_lane_is_drawn() {
        let s = game();
        let scene = Scene::build(&s);
        let discs = scene
            .shapes
            .iter()
            .filter(|x| matches!(x, Shape::Disc { radius, .. } if *radius == 4.0))
            .count();
        let lines = scene
            .shapes
            .iter()
            .filter(|x| matches!(x, Shape::Line { .. }))
            .count();
        assert_eq!(discs, s.galaxy.stars.len());
        assert_eq!(lines, s.galaxy.lanes.len() + s.galaxy.offroad.len());
        let (lo, hi) = scene.bounds.unwrap_or(([0.0; 2], [0.0; 2]));
        for star in &s.galaxy.stars {
            let x = star.position.x.to_f64() as f32;
            assert!(x >= lo[0] && x <= hi[0]);
        }
    }

    #[test]
    fn building_the_scene_leaves_the_game_alone() {
        let s = game();
        let before = s.state_hash();
        let _ = Scene::build(&s);
        assert_eq!(s.state_hash(), before);
    }
}
