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
        at: [f32; 3],
        radius: f32,
        color: [f32; 4],
    },
    /// A ring (a disc's outline).
    Ring {
        at: [f32; 3],
        radius: f32,
        color: [f32; 4],
    },
    /// A straight line between two galaxy points.
    Line {
        from: [f32; 3],
        to: [f32; 3],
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
    /// The nebulae's cloud puffs, drawn under everything else
    /// ([`crate::nebula`]); empty when the map's nebulae are hidden.
    pub nebulae: Vec<crate::nebula::Puff>,
    /// The star lanes and wormholes, drawn under the shapes.
    pub lanes: Vec<Lane>,
    /// The dust, drawn over the lanes ([`crate::dust`]); empty when the
    /// nebulae are hidden, as in the original.
    pub dust: Vec<crate::dust::Mote>,
    /// The routes of the task forces picked in the fleet panel, over
    /// everything else.
    pub routes: Vec<Route>,
}

/// A picked task force's way, as the map draws it (the end of `0x5688c0`):
/// from its ship picture to each star it will go to in turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub points: Vec<[f32; 3]>,
    /// How far the ship picture's middle is from the first point, in the
    /// window's pixels.
    pub off: [f32; 2],
}

impl Route {
    /// The way of task force `id` in `routes` ([`crate::orders::planned_routes`]),
    /// its picture `off` from where it is; `None` when it goes nowhere.
    pub fn of(
        state: &GameState,
        id: moo3_core::TaskForceId,
        routes: &[(moo3_core::TaskForceId, Vec<moo3_core::StarId>)],
        off: [f32; 2],
    ) -> Option<Route> {
        let tf = state.fleets.task_forces.get(id.0 as usize)?;
        let mut points = vec![on_lane(state, tf).or_else(|| point(state, tf.star))?];
        // It ends the lane it is on first.
        points.extend(tf.travel.as_ref().and_then(|leg| point(state, leg.to)));
        let planned = routes.iter().find(|(r, _)| *r == id);
        let stars = planned.map_or(&[][..], |(_, stars)| stars);
        points.extend(stars.iter().filter_map(|&s| point(state, s)));
        (points.len() > 1).then_some(Route { points, off })
    }
}

/// The colours of a route's line and of the one on either side of it.
pub const ROUTE: [[f32; 4]; 2] = [[1.0; 4], CONTESTED];

/// The dashes of a route's line `long` pixels long, `seconds` on: 8 drawn
/// and 4 left out, moving along it 10 pixels a second (`0x7783c0`).
pub fn dashes(long: f32, seconds: f32) -> Vec<[f32; 2]> {
    const DASH: f32 = 8.0;
    const STEP: f32 = 12.0;
    let first = (seconds * 10.0).rem_euclid(STEP) - STEP;
    (0..)
        .map(|i| first + i as f32 * STEP)
        .take_while(|&at| at < long)
        .map(|at| [at.max(0.0), (at + DASH).min(long)])
        .filter(|[a, b]| b > a)
        .collect()
}

/// A link between two stars as the original's map draws it (`0x5688c0`):
/// a line a pixel wide with one half as bright on either side of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lane {
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// Its colour, five bits a channel.
    pub color: [u8; 3],
    /// Its place in the shimmer, 0 to 1 of a turn; `None` for a colour
    /// that does not shimmer.
    pub shimmer: Option<f32>,
}

/// The original's link colours (`0x566fd0`): a lane explored at both
/// ends, one explored at one, and a wormhole likewise. With the borders on
/// a lane explored at both ends has its owner's colour instead, or this
/// grey. Off-road links never show.
const LANE: [u8; 3] = [12, 12, 31];
const LANE_HALF: [u8; 3] = [31, 31, 31];
const WORMHOLE: [u8; 3] = [10, 20, 10];
const WORMHOLE_HALF: [u8; 3] = [24, 31, 27];
const LANE_BETWEEN: [u8; 3] = [15, 15, 15];

impl Lane {
    /// The colours of the line and of its two sides, `seconds` into the
    /// shimmer; `None` below the High graphic detail, where it is still.
    /// The line has the depth shade (`0x568840`, range 200) of its two
    /// ends' mean `depth` in 32nds of the lane's colour, 20 in the plane,
    /// and the sides half of that. The shimmer (0.125 turns a
    /// second, `0x90f2c8`) multiplies a channel by 0.75, or by up to 1.25
    /// near the top of its wave, and leaves a full one as it is.
    pub fn colors(&self, seconds: Option<f32>, depth: f32) -> [[f32; 4]; 2] {
        let light = match (self.shimmer, seconds) {
            (Some(at), Some(s)) => {
                let wave = ((at + s * 0.125).fract() * std::f32::consts::TAU).cos();
                if wave <= 0.75 {
                    0.75
                } else {
                    (wave - 0.75) * 4.0 * 0.5 + 0.75
                }
            }
            _ => 1.0,
        };
        let near = (depth_shade(depth, 200.0) * 31.0).round() as u32;
        [near, near / 2].map(|shade| {
            let c = self.color.map(|c| {
                let v = (u32::from(c) * shade / 32) as f32;
                (v * light).round().min(31.0) / 31.0
            });
            [c[0], c[1], c[2], 1.0]
        })
    }
}

/// The lanes and wormholes `viewer` knows. The original adds the links
/// star by star, each star's lanes, off-road links and wormholes in turn,
/// and a link's number there says when it shimmers, unknown links and
/// off-road ones counted too. With `borders` a lane between two stars most
/// of whose planets one empire owns ([`main_owner`]) is in its colour.
fn lanes(state: &GameState, viewer: Option<EmpireId>, borders: bool) -> Vec<Lane> {
    let g = &state.galaxy;
    let explored = |s: moo3_core::StarId| viewer.is_none_or(|v| state.fog.is_explored(v, s));
    // Each link's ends, and its colour if the viewer knows it.
    let pick = |known: bool, whole: bool, all: [u8; 3], half: [u8; 3]| {
        known.then_some(if whole { all } else { half })
    };
    let mut links = Vec::new();
    for (i, l) in g.lanes.iter().enumerate() {
        let known = viewer.is_none_or(|v| state.fog.knows_lane(v, i));
        let whole = viewer.is_none_or(|v| state.fog.knows_whole_lane(v, i));
        let color = if borders {
            match (main_owner(state, l.from), main_owner(state, l.to)) {
                (Some(a), Some(b)) if a == b => {
                    let c = empire_color(state, a);
                    [c[0], c[1], c[2]].map(|v| (v * 31.0).round() as u8)
                }
                _ => LANE_BETWEEN,
            }
        } else {
            LANE
        };
        links.push((l.from, l.to, pick(known, whole, color, LANE_HALF)));
    }
    links.extend(g.offroad.iter().map(|l| (l.from, l.to, None)));
    for w in &g.wormholes {
        let (a, b) = (explored(w.a), explored(w.b));
        let color = pick(a || b, a && b, WORMHOLE, WORMHOLE_HALF);
        links.push((w.a, w.b, color));
    }
    let mut at_star = vec![Vec::new(); g.stars.len()];
    for (i, &(a, b, _)) in links.iter().enumerate() {
        for s in [a, b] {
            if let Some(v) = at_star.get_mut(s.0 as usize) {
                v.push(i);
            }
        }
    }
    let mut seen = vec![false; links.len()];
    let order: Vec<usize> = at_star
        .into_iter()
        .flatten()
        .filter(|&i| !std::mem::replace(&mut seen[i], true))
        .collect();
    let shimmers =
        |c: Option<[u8; 3]>| c.is_some_and(|c| [LANE, WORMHOLE, WORMHOLE_HALF].contains(&c));
    // Half of those that shimmer make a whole turn; with none, two do.
    let count = match links.iter().filter(|l| shimmers(l.2)).count() {
        0 => 2,
        n => n,
    };
    let turn = count.div_ceil(2);
    order
        .iter()
        .enumerate()
        .filter_map(|(n, &i)| {
            let (a, b, color) = links[i];
            Some(Lane {
                from: point(state, a)?,
                to: point(state, b)?,
                color: color?,
                shimmer: shimmers(color).then(|| (n % turn) as f32 / turn as f32),
            })
        })
        .collect()
}
const STAR: [f32; 4] = [0.95, 0.92, 0.8, 1.0];
const BLACK_HOLE: [f32; 4] = [0.45, 0.2, 0.55, 1.0];
const NEUTRON_STAR: [f32; 4] = [0.6, 0.85, 1.0, 1.0];

/// The player colours (`PlayerColors.txt`), set once from the install.
static PALETTE: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();

/// Sets the player colours from the rows of `PlayerColors.txt`, five bits
/// a channel as the original's 16-bit colours (`0x769330`). Only the
/// first call counts.
pub fn set_palette(rows: &[[u8; 3]]) {
    let v = rows
        .iter()
        .map(|c| {
            let f = |x: u8| f32::from(x.min(31)) / 31.0;
            [f(c[0]), f(c[1]), f(c[2]), 1.0]
        })
        .collect();
    let _ = PALETTE.set(v);
}

/// Whether the window draws the stars as the original's pictures
/// ([`star_picture`]) and their names over the map: the scene then leaves
/// out its own discs and owner rings for them.
static STAR_PICTURES: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// The stars are drawn as pictures from now on.
pub fn use_star_pictures() {
    let _ = STAR_PICTURES.set(());
}

/// The picture a star is drawn with on the galaxy map. The original's
/// map sprites are `Graphics/Junk/StarTest1` to `9`: a red glow, orange,
/// yellow and pale yellow four-pointed flares, a white and a blue-white
/// star with a halo, a small violet one, a swirl and a cyan burst. The
/// test map (`0x4db3b0`) gives 1 to 7 the weights 36, 23, 16, 11, 7, 4
/// and 3 in 100, the spectral classes' M, K, G, F, A, B, O shares, so they
/// are taken as M to O; 8 (the swirl) is a black hole and 9 a neutron
/// star. Which code picks them for the real map is not traced.
pub fn star_picture(kind: StarKind, spectral: &str) -> &'static str {
    match kind {
        StarKind::BlackHole => "StarTest8",
        StarKind::NeutronStar => "StarTest9",
        StarKind::Normal => match spectral
            .trim()
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase())
        {
            Some('M') => "StarTest1",
            Some('K') => "StarTest2",
            Some('F') => "StarTest4",
            Some('A') => "StarTest5",
            Some('B') => "StarTest6",
            Some('O') => "StarTest7",
            _ => "StarTest3",
        },
    }
}

/// Player colour `i` from the install's palette, if it is loaded.
pub fn player_colour(i: u8) -> Option<[f32; 4]> {
    PALETTE.get()?.get(usize::from(i)).copied()
}

/// An empire's colour: its player colour from the palette, or without
/// the install's palette one of a few stand-ins by slot.
pub fn empire_color(state: &GameState, e: EmpireId) -> [f32; 4] {
    colour_of(state.empire(e).map(|em| em.colour), e)
}

/// A colour of the game's palette, or without one the port's own for the
/// slot.
pub fn colour_of(colour: Option<u8>, e: EmpireId) -> [f32; 4] {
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
    let pick = PALETTE
        .get()
        .and_then(|p| colour.and_then(|c| p.get(usize::from(c))));
    pick.copied().unwrap_or(COLORS[e.0 as usize % COLORS.len()])
}

fn point(state: &GameState, star: moo3_core::StarId) -> Option<[f32; 3]> {
    state.galaxy.stars.get(star.0 as usize).map(|s| {
        [
            s.position.x.to_f64() as f32,
            s.position.y.to_f64() as f32,
            s.height.to_f64() as f32,
        ]
    })
}

impl Scene {
    /// Everything, as no one empire sees it.
    pub fn build(state: &GameState) -> Scene {
        Scene::build_for(state, None)
    }

    /// The map as `viewer` knows it: every star, but only the lanes it
    /// knows (an end explored), owners only of planets it has scanned,
    /// and other empires' task forces only where it can see them.
    pub fn build_for(state: &GameState, viewer: Option<EmpireId>) -> Scene {
        let mut shapes = Vec::new();
        let galaxy = &state.galaxy;
        let mut bounds: Option<([f32; 2], [f32; 2])> = None;
        for star in &galaxy.stars {
            let Some(at) = point(state, star.id) else {
                continue;
            };
            bounds = Some(match bounds {
                None => ([at[0], at[1]], [at[0], at[1]]),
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
            if STAR_PICTURES.get().is_some() {
                continue;
            }
            shapes.push(Shape::Disc {
                at,
                radius: 4.0,
                color,
            });
            // A ring in the colour of the empire holding most of the
            // star's planets.
            if let Some(owner) = owner_seen(state, star.id, viewer) {
                shapes.push(Shape::Ring {
                    at,
                    radius: 8.0,
                    color: empire_color(state, owner),
                });
            }
        }
        for tf in seen_task_forces(state, viewer) {
            let Some(at) = on_lane(state, tf).or_else(|| point(state, tf.star)) else {
                continue;
            };
            // With the install's pictures the window draws each task force
            // as its species' ship instead (plan 7.14, C4).
            if STAR_PICTURES.get().is_none() {
                shapes.push(Shape::Disc {
                    at,
                    radius: 2.5,
                    color: empire_color(state, tf.owner),
                });
            }
        }
        Scene {
            shapes,
            bounds,
            nebulae: crate::nebula::all(state),
            lanes: lanes(state, viewer, false),
            dust: crate::dust::all(state),
            routes: Vec::new(),
        }
    }
}

impl Scene {
    /// The empires' borders, on with the original's `b` key (`0x566fd0`
    /// in its mode 1): the lanes in their owners' colours. The flags over
    /// the stars go with it ([`star_mark`]).
    pub fn show_borders(&mut self, state: &GameState, viewer: Option<EmpireId>) {
        self.lanes = lanes(state, viewer, true);
    }
}

/// Where a task force on a lane is, part of the way to its next star.
pub fn on_lane(state: &GameState, tf: &moo3_sim::fleet::TaskForce) -> Option<[f32; 3]> {
    let leg = tf.travel.as_ref()?;
    if leg.total <= moo3_core::Fixed::ZERO {
        return None;
    }
    let (from, to) = (point(state, tf.star)?, point(state, leg.to)?);
    let t = (leg.progress.to_f64() / leg.total.to_f64()).clamp(0.0, 1.0) as f32;
    Some([0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * t))
}

/// Where a star is on the map, in parsecs: across, down the screen, and
/// up out of the plane.
pub fn star_point(state: &GameState, star: moo3_core::StarId) -> Option<[f32; 3]> {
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

/// The task forces the map shows `viewer`: its own, and those its scan
/// reached as the turn ended (`0x5667b0` asks for the empire's bit in the
/// task force's `+0x1c`, `0x49e4f0`; see [`moo3_sim::sight`]). All of them
/// with no viewer. One away on an Antaran expedition is no task force any
/// more (order 86 moves its ships to the empire's list at `+0x274`, and the
/// turn's clean-up, `0x6c3060`, deletes it from its sector's list, which is
/// what the map goes through), so it has no place on the map.
pub fn seen_task_forces(
    state: &GameState,
    viewer: Option<EmpireId>,
) -> Vec<&moo3_sim::fleet::TaskForce> {
    use moo3_sim::sight;
    let scan = viewer.map(|v| (v, sight::of_empire(state, v)));
    let sees = |t: &moo3_sim::fleet::TaskForce| {
        scan.as_ref()
            .is_none_or(|(v, s)| t.owner == *v || s.sees(t, sight::cloaked(state, t)))
    };
    let forces = state.fleets.task_forces.iter();
    forces.filter(|t| t.active() && sees(t)).collect()
}

/// The contested-system grey, `(15, 15, 15)` of 31 (`0x769330`).
pub const CONTESTED: [f32; 4] = [15.0 / 31.0, 15.0 / 31.0, 15.0 / 31.0, 1.0];

/// White, the map's colour 6 (`0x769680`) for a name with no holder.
pub const UNHELD: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// How near a thing on the map is, as a share of full (`0x568840`, 8 to 31
/// of 31): `depth` pixels above the plane, against a `range` it sets for
/// each kind of thing. A star's picture is drawn at this share of its size.
pub fn depth_shade(depth: f32, range: f32) -> f32 {
    (0.05 * (depth + range) + 10.0).trunc().clamp(8.0, 31.0) / 31.0
}

/// Whether the galaxy map names a star for `viewer`, and in what colour,
/// as the original's star list does (`0x565380`): the name shows when the
/// viewer has explored the star, or when an empire holding a planet there
/// is one the viewer has contact with. It is white with no holder, in the
/// holder's colour with one. With several it is the owner's colour if only
/// one planet has an owner, else the viewer's if it owns a planet there,
/// else the contested grey. An empire with people on a planet nobody owns,
/// such as an outpost, is a holder too. The planets' true holders count,
/// not what the viewer has scanned.
pub fn star_label(
    state: &GameState,
    star: moo3_core::StarId,
    viewer: Option<EmpireId>,
) -> Option<[f32; 4]> {
    Some(match star_side(state, star, viewer)? {
        Side::Nobody => UNHELD,
        Side::Empire(e) => empire_color(state, e),
        Side::Contested => CONTESTED,
    })
}

/// Whose star the map says one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Nobody,
    Empire(EmpireId),
    Contested,
}

/// Whose star the map tells `viewer` this is; `None` if it does not say
/// ([`star_label`]).
fn star_side(state: &GameState, star: moo3_core::StarId, viewer: Option<EmpireId>) -> Option<Side> {
    let (owners, holders) = star_holders(state, star);
    if let Some(v) = viewer {
        if !state.fog.is_explored(v, star) && !holders.iter().any(|&o| met(state, v, o)) {
            return None;
        }
    }
    Some(match holders.as_slice() {
        [] => Side::Nobody,
        [one] => Side::Empire(*one),
        _ => match (owners.as_slice(), viewer.filter(|v| owners.contains(v))) {
            ([one], _) => Side::Empire(*one),
            (_, Some(v)) => Side::Empire(v),
            _ => Side::Contested,
        },
    })
}

/// What the map draws over a star while the borders show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarMark {
    /// The empire's flag in its colour, or `ico_contestedsystem`.
    pub side: Side,
    /// The frame the flag stands in, if any, and whether it is grey: the
    /// player has none of the bases there.
    pub frame: Option<(&'static str, bool)>,
}

/// The mark over a star for `viewer` (`0x565380`, `0x5688c0`): nothing on
/// a star the map does not name or nobody holds. The frame is
/// `ico_TFframe_base` where a planet has a Mobilization Center and
/// `_baseseat` where an empire has its capital: a capital counts as having
/// a centre (`0x6a33a0`), so `ico_TFframe_seat` never shows.
pub fn star_mark(
    state: &GameState,
    star: moo3_core::StarId,
    viewer: Option<EmpireId>,
) -> Option<StarMark> {
    let side = star_side(state, star, viewer).filter(|&s| s != Side::Nobody)?;
    let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
    let seat = |p: &moo3_sim::system::Planet| {
        p.owner
            .and_then(|o| state.empire(o))
            .is_some_and(|e| e.home == Some(star) && e.capital == Some(p.orbit))
    };
    let centre = moo3_sim::modifiers::Tag::new("MoblCent");
    let bases: Vec<EmpireId> = system
        .planets
        .iter()
        .filter(|p| seat(p) || p.buildings.contains(&centre))
        .filter_map(|p| p.owner)
        .collect();
    let picture = if system.planets.iter().any(seat) {
        Some("ico_TFframe_baseseat")
    } else if bases.is_empty() {
        None
    } else {
        Some("ico_TFframe_base")
    };
    let foreign = !bases.is_empty() && !viewer.is_some_and(|v| bases.contains(&v));
    Some(StarMark {
        side,
        frame: picture.map(|p| (p, foreign)),
    })
}

/// The empire that owns the most planets at a star, or none when two own
/// as many (star slot 30, `0x6d7960`).
fn main_owner(state: &GameState, star: moo3_core::StarId) -> Option<EmpireId> {
    let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
    let owners: Vec<EmpireId> = system.planets.iter().filter_map(|p| p.owner).collect();
    let count = |e: EmpireId| owners.iter().filter(|&&o| o == e).count();
    let most = owners.iter().map(|&o| count(o)).max()?;
    let first = *owners.iter().find(|&&o| count(o) == most)?;
    owners
        .iter()
        .all(|&o| o == first || count(o) < most)
        .then_some(first)
}

/// The colour a star is drawn in for `viewer` while the borders show
/// (`0x567229`): that of the empire with the most planets there, if the
/// viewer has contact with it. The rest stay white.
pub fn star_tint(
    state: &GameState,
    star: moo3_core::StarId,
    viewer: Option<EmpireId>,
) -> Option<[f32; 4]> {
    let known = |o: &EmpireId| viewer.is_none_or(|v| met(state, v, *o));
    main_owner(state, star)
        .filter(known)
        .map(|o| empire_color(state, o))
}

/// Whether `other` is `viewer` or an empire it has contact with.
fn met(state: &GameState, viewer: EmpireId, other: EmpireId) -> bool {
    let relation = || state.diplomacy.relation(viewer, other);
    other == viewer || relation().is_some_and(|r| r.contact > 0)
}

/// Who holds something at a star: each owned planet's owner, and every
/// empire there once, those with only people on planets nobody owns too.
fn star_holders(state: &GameState, star: moo3_core::StarId) -> (Vec<EmpireId>, Vec<EmpireId>) {
    let system = state.galaxy.systems.get(star.0 as usize);
    let planets = || {
        system
            .iter()
            .flat_map(|s| s.iter())
            .flat_map(|s| &s.planets)
    };
    let owners: Vec<EmpireId> = planets().filter_map(|p| p.owner).collect();
    let mut holders: Vec<EmpireId> = Vec::new();
    let settlers = planets().flat_map(|p| p.settlers());
    for o in owners.iter().copied().chain(settlers) {
        if !holders.contains(&o) {
            holders.push(o);
        }
    }
    (owners, holders)
}

/// A star's name as the map writes it for `viewer` (`0x565380`): in
/// brackets when the viewer is one of several holders, and in small
/// letters when there are only outposts there.
pub fn star_words(
    state: &GameState,
    star: moo3_core::StarId,
    viewer: Option<EmpireId>,
    name: &str,
) -> String {
    let (owners, holders) = star_holders(state, star);
    let shared = holders.len() > 1 && viewer.is_some_and(|v| holders.contains(&v));
    held_words(name, shared, owners.is_empty() && !holders.is_empty())
}

/// A name as the maps write it: in brackets when `shared`, in small
/// letters when held by outposts only.
pub fn held_words(name: &str, shared: bool, outposts: bool) -> String {
    let name = if shared {
        format!("({name})")
    } else {
        name.to_owned()
    };
    if outposts {
        name.to_ascii_lowercase()
    } else {
        name
    }
}

/// The owner `viewer` sees at a star: as [`owner_of`], counting only
/// planets it has scanned to the surface.
pub fn owner_seen(
    state: &GameState,
    star: moo3_core::StarId,
    viewer: Option<EmpireId>,
) -> Option<EmpireId> {
    let Some(v) = viewer else {
        return owner_of(state, star);
    };
    let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
    let owners = system
        .planets
        .iter()
        .filter_map(|p| moo3_sim::fog::view(p, v).surface.and_then(|s| s.owner));
    most(owners)
}

/// The empire owning the most planets at a star (lowest id on a tie).
pub fn owner_of(state: &GameState, star: moo3_core::StarId) -> Option<EmpireId> {
    let system = state.galaxy.systems.get(star.0 as usize)?.as_ref()?;
    most(system.planets.iter().filter_map(|p| p.owner))
}

/// The empire named most often (lowest id on a tie).
fn most(owners: impl Iterator<Item = EmpireId>) -> Option<EmpireId> {
    let mut counts: Vec<(EmpireId, usize)> = Vec::new();
    for owner in owners {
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
                banner: Default::default(),
                picks: None,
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
    fn an_empire_sees_only_what_it_knows() {
        let s = game();
        let all = Scene::build(&s);
        let lines = |sc: &Scene| sc.lanes.len();
        let discs = |sc: &Scene| {
            sc.shapes
                .iter()
                .filter(|x| matches!(x, Shape::Disc { radius, .. } if *radius == 4.0))
                .count()
        };
        // An empire slot past the game's has explored nothing.
        let blind = Scene::build_for(&s, Some(EmpireId(30)));
        assert_eq!(discs(&blind), s.galaxy.stars.len());
        assert_eq!(lines(&blind), 0);
        assert!(!blind.shapes.iter().any(|x| matches!(x, Shape::Ring { .. })));
        // A playing empire knows some lanes, never more than there are.
        let me = Scene::build_for(&s, Some(EmpireId(1)));
        assert!(lines(&me) <= lines(&all));
    }

    #[test]
    fn lanes_have_the_originals_colours() {
        let mut s = game();
        let me = EmpireId(1);
        let ends = s.galaxy.lanes[0];
        s.fog.explore(&mut s.galaxy, me, ends.from);
        s.fog.explore(&mut s.galaxy, me, ends.to);
        let map = Scene::build_for(&s, Some(me));
        let whole = (0..s.galaxy.lanes.len())
            .filter(|&i| s.fog.knows_whole_lane(me, i))
            .count();
        let blue = map.lanes.iter().filter(|l| l.color == LANE).count();
        assert!(blue > 0 && blue < map.lanes.len());
        assert_eq!(blue, whole);
        // As on a capture of the original's first turn: a white lane's
        // line at 19 of 31 and its sides at 9, whatever the moment.
        let mut lane = Lane {
            from: [0.0; 3],
            to: [1.0; 3],
            color: LANE_HALF,
            shimmer: None,
        };
        let bits = |c: [[f32; 4]; 2]| c.map(|c| [c[0], c[2]].map(|v| (v * 31.0).round() as u8));
        assert_eq!(bits(lane.colors(Some(2.0), 0.0)), [[19, 19], [9, 9]]);
        // A blue one shimmers on High only: 7 and 19, by 0.75 to 1.25.
        lane.color = LANE;
        lane.shimmer = Some(0.0);
        assert_eq!(bits(lane.colors(None, 0.0)), [[7, 19], [3, 9]]);
        assert_eq!(bits(lane.colors(Some(2.0), 0.0))[0], [5, 14]);
        assert_eq!(bits(lane.colors(Some(0.0), 0.0))[0], [9, 24]);
    }

    #[test]
    fn borders_mark_the_stars_and_their_lanes() {
        use crate::main_screen::tests::planet;
        let mut s = game();
        let (me, them) = (EmpireId(1), EmpireId(2));
        let lane = s.galaxy.lanes[0];
        let one = moo3_core::Fixed::ONE;
        let system = |planets| {
            Some(moo3_sim::system::StarSystem {
                blockaded: Vec::new(),
                old_claims: Vec::new(),
                star: moo3_sim::system::StarInfo {
                    luminosity_class: "V".into(),
                    spectral: "G2".into(),
                    temperature: 5800,
                    luminosity: one,
                    mass: one,
                    radius: one,
                    first_orbit: 1,
                    age: 1000,
                },
                planets,
            })
        };
        s.galaxy.systems = vec![None; s.galaxy.stars.len()].into();
        let (home, other) = (lane.from, lane.to);
        s.galaxy.systems[home.0 as usize] = system(vec![planet(1, Some(me)), planet(2, Some(me))]);
        s.galaxy.systems[other.0 as usize] = system(vec![planet(1, None)]);
        for e in s.empires.iter_mut().filter(|e| e.id == me) {
            e.home = Some(home);
            e.capital = Some(1);
        }
        let mark = |s: &GameState, v| star_mark(s, home, v);
        let frame = |s: &GameState, v| mark(s, v).unwrap().frame;
        assert_eq!(mark(&s, Some(me)).unwrap().side, Side::Empire(me));
        assert_eq!(frame(&s, Some(me)), Some(("ico_TFframe_baseseat", false)));
        assert_eq!(star_mark(&s, other, None), None);
        // Whole but between two sides, the lane is grey and does not shimmer.
        let seen = |s: &GameState| {
            let mut map = Scene::build_for(s, None);
            map.show_borders(s, None);
            (map.lanes[0].color, map.lanes[0].shimmer)
        };
        assert_eq!(seen(&s), (LANE_BETWEEN, None));
        // One empire at both ends: its colour. As many planets each: grey.
        let at = |s: &mut GameState, star: moo3_core::StarId, i: usize, e| {
            let sys = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
            sys.planets[i].owner = e;
        };
        at(&mut s, other, 0, Some(me));
        let c = empire_color(&s, me);
        let c = [c[0], c[1], c[2]].map(|v| (v * 31.0).round() as u8);
        assert_eq!(seen(&s), (c, None));
        at(&mut s, home, 1, Some(them));
        assert_eq!(seen(&s), (LANE_BETWEEN, None));
        // A capital counts as a base with no building there, so the frame is
        // grey to the side that has none. Two strangers' star is contested.
        assert_eq!(frame(&s, Some(them)), Some(("ico_TFframe_baseseat", true)));
        let sys = s.galaxy.systems[home.0 as usize].as_mut().unwrap();
        let centre = moo3_sim::modifiers::Tag::new("MoblCent");
        sys.planets[1].buildings.push(centre);
        assert_eq!(frame(&s, Some(me)), Some(("ico_TFframe_baseseat", false)));
        assert_eq!(frame(&s, Some(them)), Some(("ico_TFframe_baseseat", false)));
        assert_eq!(mark(&s, None).unwrap().side, Side::Contested);
        // The capital moved away: the building alone, grey to the player.
        for e in s.empires.iter_mut().filter(|e| e.id == me) {
            e.capital = None;
        }
        assert_eq!(frame(&s, Some(me)), Some(("ico_TFframe_base", true)));
        assert_eq!(frame(&s, Some(them)), Some(("ico_TFframe_base", false)));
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
        assert_eq!(discs, s.galaxy.stars.len());
        // Off-road links are never shown.
        assert_eq!(
            scene.lanes.len(),
            s.galaxy.lanes.len() + s.galaxy.wormholes.len()
        );
        let (lo, hi) = scene.bounds.unwrap_or(([0.0; 2], [0.0; 2]));
        for star in &s.galaxy.stars {
            let x = star.position.x.to_f64() as f32;
            assert!(x >= lo[0] && x <= hi[0]);
        }
    }

    #[test]
    fn the_map_names_explored_stars_and_those_of_empires_met() {
        let s = game();
        let me = EmpireId(1);
        for star in &s.galaxy.stars {
            let label = star_label(&s, star.id, Some(me));
            let holders: Vec<EmpireId> = s
                .galaxy
                .systems
                .get(star.id.0 as usize)
                .and_then(|x| x.as_ref())
                .map(|x| x.planets.iter().filter_map(|p| p.owner).collect())
                .unwrap_or_default();
            let met = holders
                .iter()
                .any(|&o| o == me || s.diplomacy.relation(me, o).is_some_and(|r| r.contact > 0));
            assert_eq!(
                label.is_some(),
                s.fog.is_explored(me, star.id) || met,
                "{:?}",
                star.id
            );
            if label.is_some() && holders.is_empty() {
                assert_eq!(label, Some(UNHELD));
            }
            if holders.len() == 1 && label.is_some() {
                assert_eq!(label, Some(empire_color(&s, holders[0])));
            }
        }
        // With no viewer every star is named.
        assert!(s
            .galaxy
            .stars
            .iter()
            .all(|st| star_label(&s, st.id, None).is_some()));
    }

    fn system_of(planets: Vec<moo3_sim::system::Planet>) -> moo3_sim::system::StarSystem {
        let one = moo3_core::Fixed::ONE;
        moo3_sim::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star: moo3_sim::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: one,
                mass: one,
                radius: one,
                first_orbit: 1,
                age: 1000,
            },
            planets,
        }
    }

    #[test]
    fn outposts_colour_and_change_a_stars_name() {
        let mut s = game();
        let (me, them) = (EmpireId(1), EmpireId(2));
        // A system of two planets nobody owns, the first with two regions.
        use crate::main_screen::tests::{planet, region};
        let (at, star) = (0, moo3_core::StarId(0));
        let mut planets = vec![planet(1, None), planet(2, None)];
        planets[0].body.regions = vec![region(0, 0); 2];
        s.galaxy.systems = vec![Some(system_of(planets))].into();
        let mut settle = |region: usize, e: EmpireId| {
            let system = s.galaxy.systems[at].as_mut().unwrap();
            let r = &mut system.planets[0].body.regions[region];
            r.holder = Some(e);
            r.population = moo3_core::Fixed::ONE;
            s.clone()
        };
        let one = settle(0, them);
        let theirs = Some(empire_color(&one, them));
        assert_eq!(star_label(&one, star, None), theirs);
        assert_eq!(star_words(&one, star, Some(me), "Sol"), "sol");
        // The viewer has one there too, but no planet: still contested.
        let two = settle(1, me);
        assert_eq!(star_label(&two, star, None), Some(CONTESTED));
        assert_eq!(star_words(&two, star, Some(me), "Sol"), "(sol)");
        assert_eq!(star_words(&two, star, None, "Sol"), "sol");
        // A planet's owner comes before outposts.
        let mut three = two;
        three.galaxy.systems[at].as_mut().unwrap().planets[1].owner = Some(them);
        let label = star_label(&three, star, None);
        assert_eq!(label, Some(empire_color(&three, them)));
        assert_eq!(star_words(&three, star, None, "Sol"), "Sol");
    }

    /// With the borders on a star has the colour of the empire with the
    /// most planets there, once the viewer has met it.
    #[test]
    fn a_star_takes_its_main_owners_colour() {
        let mut s = game();
        let (me, them) = (EmpireId(1), EmpireId(2));
        let star = moo3_core::StarId(0);
        for star in &s.galaxy.stars {
            let tint = star_tint(&s, star.id, None);
            assert_eq!(tint.is_some(), main_owner(&s, star.id).is_some());
        }
        let owners = |s: &mut GameState, of: [Option<EmpireId>; 3]| {
            use crate::main_screen::tests::planet;
            let planets = (1..).zip(of).map(|(k, o)| planet(k, o)).collect();
            s.galaxy.systems = vec![Some(system_of(planets))].into();
        };
        crate::personnel::tests::meet(&mut s, me, them);
        s.diplomacy.relation_mut(me, them).unwrap().contact = 0;
        owners(&mut s, [Some(me), None, None]);
        assert_eq!(star_tint(&s, star, Some(me)), Some(empire_color(&s, me)));
        // As many each: white.
        owners(&mut s, [Some(me), Some(them), None]);
        assert_eq!(star_tint(&s, star, Some(me)), None);
        owners(&mut s, [None; 3]);
        assert_eq!(star_tint(&s, star, Some(me)), None);
        owners(&mut s, [Some(me), Some(them), Some(them)]);
        assert_eq!(star_tint(&s, star, Some(me)), None, "not met");
        s.diplomacy.relation_mut(me, them).unwrap().contact = 1;
        let theirs = Some(empire_color(&s, them));
        assert_eq!(star_tint(&s, star, Some(me)), theirs);
    }

    #[test]
    fn a_route_is_dashed_and_moves_along() {
        assert_eq!(dashes(20.0, 0.0), [[0.0, 8.0], [12.0, 20.0]]);
        // Half a second on, five pixels along: the dash before comes in.
        assert_eq!(dashes(20.0, 0.5), [[0.0, 1.0], [5.0, 13.0], [17.0, 20.0]]);
        assert!(dashes(0.0, 3.0).is_empty());
    }

    #[test]
    fn building_the_scene_leaves_the_game_alone() {
        let s = game();
        let before = s.state_hash();
        let _ = Scene::build(&s);
        assert_eq!(s.state_hash(), before);
    }
}
