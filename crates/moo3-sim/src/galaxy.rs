//! Galaxy layout: where the stars are and which are special (plan item
//! 3.1).
//!
//! A port of the original's `tStarMapGenerator` (`0x40bdd0`, `0x40e4f0`,
//! `0x40ec40`), described in
//! `docs/reverse-engineering/galaxy-generation.md`. Positions are fixed
//! point and the trigonometry comes from [`moo3_core::trig`], so every
//! machine lays out the same galaxy from the same seed.
//!
//! Homeworlds are built and their systems swapped to the starting stars
//! in [`crate::homeworld::place_homeworlds`]. A nebula's effects
//! (`NebulaEffects`) do nothing in the original: the star gathers them
//! each turn and throws them away (`0x6d7b20`), and nothing else, combat
//! and shields included, reads a nebula (rechecked in 5.12), so the port
//! has none. A nebula is only drawn on the map (`moo3_client::nebula`).

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x403920: Star types, specials at a star and its lists, made with the galaxy.
// - 0x4184e0: Star types, specials at a star and its lists, made with the galaxy.
// - 0x6da430: Star types, specials at a star and its lists, made with the galaxy.

use moo3_core::trig::{self, CIRCLE};
use moo3_core::{Fixed, GameRng, StableHash, StarId, StateHasher, Vec2};
use moo3_data::rules::galaxy::{GalaxyConfiguration, GalaxyMenu, OffroadLanes};
use moo3_data::rules::specials::{GalacticSpecial, GalacticSpecials};

use std::sync::Arc;

use moo3_data::rules::starsheet::StarSheet;
use moo3_data::rules::HomeworldSelection;

use crate::lanes::{self, Lane, LaneConfig};
use crate::system::{StarMass, StarSystem};

/// Settings for generating a new galaxy: the original's `Num_Stars`,
/// `Arm_Descript` and `Distances` values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalaxyConfig {
    /// Stars to aim for. The original stops after three passes, so a tight
    /// minimum separation can leave it short.
    pub star_count: u32,
    /// Percent of stars along the arms, in the central bulge; the rest are
    /// sprinkled over a wider disc.
    pub arm_percent: u32,
    pub bulge_percent: u32,
    pub arms: u32,
    pub segments: u32,
    pub segment_length: i64,
    /// Turn per segment, in 1/8192 of a circle.
    pub segment_rotation: i64,
    pub segment_length_increment: i64,
    pub segment_rotation_decrement: i64,
    /// How far an arm star may sit from the arm's line, per axis.
    pub max_from_arm: i64,
    pub bulge_radius: i64,
    pub sprinkle_radius: i64,
    /// Stars closer than this (in the galactic plane) are dropped.
    pub min_separation: i64,
    /// How many black holes and neutron stars to make; none when `None`.
    pub black_holes: Option<GalacticSpecial>,
    pub neutron_stars: Option<GalacticSpecial>,
    /// Star lanes; none when `None`.
    pub lanes: Option<LaneConfig>,
    /// Off-road links (the shape row's `OffRoad_Lanes`); none when `None`.
    pub offroad: Option<OffroadLanes>,
    /// How many wormholes to make; none when `None`.
    pub wormholes: Option<GalacticSpecial>,
    /// Wormholes only join stars farther apart than this (the shape row's
    /// first `Specials` value, 100 in the shipped data).
    pub wormhole_min_distance: i64,
    pub nebulae: bool,
    /// The star sheet, to build each normal star's system; no systems when
    /// `None`.
    pub systems: Option<Arc<StarSheet>>,
    pub star_mass: StarMass,
    /// How empires' starting stars are chosen.
    pub start: HomeworldSelection,
    /// Races, homeworld templates and population tables; without them (or
    /// without `systems`) empires get no homeworld.
    pub races: Option<Arc<crate::homeworld::RaceRules>>,
    /// Starting ships and the task-force rules; without them empires
    /// start with no ships.
    pub fleet: Option<Arc<crate::fleet::FleetRules>>,
    /// The "random events" setting (`0x9c711b`): which `Frequency` row
    /// of `RandomEvents.txt` to use, 0 to 2; 1 by default.
    pub event_frequency: u8,
    /// Which wins end the game (game `+0x30`): conquest, the Antaran
    /// technologies, the senate's presidency. All on by default.
    pub victories: [bool; 3],
    /// The space combat timer in minutes (`0x97a030`, kept in seconds):
    /// 5 by default, `None` for no limit.
    pub combat_timer: Option<u32>,
    /// Regional and planetary specials for the specials setting; none
    /// are placed when `None`.
    pub planet_specials: Option<Arc<crate::specials::SpecialRules>>,
    /// The version the game is played by; the original by default.
    pub edition: crate::Edition,
}

impl Default for GalaxyConfig {
    /// A small cluster, for tests and runs without the original's data.
    fn default() -> Self {
        Self {
            star_count: 64,
            arm_percent: 0,
            bulge_percent: 20,
            arms: 0,
            segments: 0,
            segment_length: 0,
            segment_rotation: 0,
            segment_length_increment: 0,
            segment_rotation_decrement: 0,
            max_from_arm: 0,
            bulge_radius: 75,
            sprinkle_radius: 100,
            min_separation: 10,
            black_holes: None,
            neutron_stars: None,
            lanes: Some(LaneConfig::default()),
            offroad: None,
            wormholes: None,
            wormhole_min_distance: 0,
            nebulae: true,
            systems: None,
            star_mass: StarMass::default(),
            start: HomeworldSelection::default(),
            races: None,
            fleet: None,
            event_frequency: 1,
            victories: [true; 3],
            combat_timer: Some(5),
            planet_specials: None,
            edition: crate::Edition::default(),
        }
    }
}

fn non_negative(v: Option<i64>) -> i64 {
    v.unwrap_or(0).max(0)
}

impl GalaxyConfig {
    /// Settings from one of the original game's galaxy shapes
    /// (`GalaxyConfigurations.txt`), with black holes and neutron stars from
    /// `Specials.txt` when given. Lanes use the "Medium Star Lanes, Few"
    /// settings until [`with_lanes`](Self::with_lanes) picks a preset.
    ///
    /// `None` for rows that are not a galaxy shape (the star-lane density
    /// rows) or lack a star count.
    pub fn from_original(
        shape: &GalaxyConfiguration,
        specials: Option<&GalacticSpecials>,
    ) -> Option<Self> {
        if shape.menu != GalaxyMenu::Shape {
            return None;
        }
        let stars = shape.stars?;
        let total = u32::try_from(stars.total).ok().filter(|&n| n > 0)?;
        let pct = |v: i64| u32::try_from(v.clamp(0, 100)).unwrap_or(0);
        let arms = shape.arms;
        let d = &shape.distances;
        Some(Self {
            star_count: total,
            arm_percent: pct(stars.arm_percent),
            bulge_percent: pct(stars.bulge_percent),
            arms: arms.map_or(0, |a| u32::try_from(a.arms.max(0)).unwrap_or(0)),
            segments: arms.map_or(0, |a| u32::try_from(a.segments.max(0)).unwrap_or(0)),
            segment_length: arms.map_or(0, |a| a.segment_length),
            segment_rotation: arms.map_or(0, |a| a.segment_rotation),
            segment_length_increment: arms.map_or(0, |a| a.segment_length_increment),
            segment_rotation_decrement: arms.map_or(0, |a| a.segment_rotation_decrement),
            max_from_arm: non_negative(d.max_from_arm),
            bulge_radius: non_negative(d.bulge_radius),
            sprinkle_radius: non_negative(d.sprinkle_radius),
            min_separation: non_negative(d.min_star_separation),
            black_holes: specials.map(|s| s.black_holes.clone()),
            neutron_stars: specials.map(|s| s.neutron_stars.clone()),
            lanes: Some(LaneConfig {
                black_hole_clearance: shape.specials.get(1).copied().unwrap_or(0).max(0),
                ..LaneConfig::default()
            }),
            offroad: shape.offroad,
            wormholes: specials.map(|s| s.wormholes.clone()),
            wormhole_min_distance: shape.specials.first().copied().unwrap_or(0).max(0),
            nebulae: true,
            systems: None,
            star_mass: StarMass::default(),
            start: HomeworldSelection::default(),
            races: None,
            fleet: None,
            event_frequency: 1,
            victories: [true; 3],
            combat_timer: Some(5),
            planet_specials: None,
            edition: crate::Edition::default(),
        })
    }
}

impl GalaxyConfig {
    /// The 15 numbers `0x409400` fills from the shape row, in the
    /// original's order (galaxy-generation.md, "Settings"): stars, arm
    /// and bulge percent, the percent sprinkled, the six arm numbers,
    /// bulge radius, sprinkle radius, distance from an arm, the second
    /// `Specials` value and the minimum separation.
    pub fn settings(&self) -> [u32; 15] {
        let w = |v: i64| v as u32;
        [
            self.star_count,
            self.arm_percent,
            self.bulge_percent,
            100u32.saturating_sub(self.arm_percent + self.bulge_percent),
            self.arms,
            self.segments,
            w(self.segment_length),
            w(self.segment_rotation),
            w(self.segment_length_increment),
            w(self.segment_rotation_decrement),
            w(self.bulge_radius),
            w(self.sprinkle_radius),
            w(self.max_from_arm),
            w(self.lanes.as_ref().map_or(0, |l| l.black_hole_clearance)),
            w(self.min_separation),
        ]
    }

    /// Use one of the original's star-lane rows (`H` to `N`), keeping the
    /// shape's black-hole clearance. Unchanged if the row has no lane
    /// settings.
    pub fn with_lanes(mut self, row: &GalaxyConfiguration) -> Self {
        if let Some(mut l) = LaneConfig::from_original(row) {
            l.black_hole_clearance = self.lanes.as_ref().map_or(0, |c| c.black_hole_clearance);
            self.lanes = Some(l);
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum StarKind {
    #[default]
    Normal,
    BlackHole,
    NeutronStar,
}

impl StarKind {
    fn code(self) -> u8 {
        match self {
            StarKind::Normal => 0,
            StarKind::BlackHole => 1,
            StarKind::NeutronStar => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Star {
    pub id: StarId,
    /// Position in the galactic plane, parsecs from the centre.
    pub position: Vec2,
    /// Height above or below the plane. Distances between stars include it
    /// (lane building and travel costs).
    pub height: Fixed,
    pub kind: StarKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Wormhole {
    pub a: StarId,
    pub b: StarId,
    /// Set in (100 - `%Chance`)% of wormholes. Probably means passable both
    /// ways; not confirmed.
    pub two_way: bool,
    /// Rolled in `4..11`. Not the trip's length: travel through a
    /// wormhole costs 1 (`tWormHole` slot 19). Meaning not known.
    pub length: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Nebula {
    pub star: StarId,
    /// Rolled in `0..65536`: the seed of its clouds on the map
    /// (`moo3_client::nebula`).
    pub shape: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Galaxy {
    /// Nearest the centre first; a star's id is its index.
    pub stars: Vec<Star>,
    /// In the order they were made.
    pub lanes: Vec<Lane>,
    /// Off-road links, in the order they were made.
    pub offroad: Vec<Lane>,
    pub wormholes: Vec<Wormhole>,
    pub nebulae: Vec<Nebula>,
    /// The star kept for Orion (the centre star), once empires are placed.
    pub orion: Option<StarId>,
    /// Stars set aside as Antaran X systems, once empires are placed.
    pub antaran_x: Vec<StarId>,
    /// Indexed by star id; `None` for black holes, neutron stars, and every
    /// star when the galaxy was made without the star sheet.
    pub systems: crate::shared::Shared<Vec<Option<StarSystem>>>,
    /// Star names, indexed by star id; empty when the galaxy was made
    /// without the star sheet. See [`name_stars`].
    pub names: Vec<String>,
    /// The map's 15 settings as the original keeps them (`0x9572bc`,
    /// saved by `0x5feaa0`; see [`GalaxyConfig::settings`]). Only the
    /// galaxy map's background dust reads them (`0x566900`,
    /// `moo3_client::dust`); the rules never do, so they are not hashed.
    pub settings: [u32; 15],
}

/// What the original calls a star it finds no name for.
pub const UNNAMED: &str = "Unnamed Star";

/// The `StarNames` column a star's name comes from: its spectral class
/// letter and luminosity class (`G V`), or `S BH` and `S NS` for black
/// holes and neutron stars.
pub fn name_column(kind: StarKind, system: Option<&StarSystem>) -> Option<String> {
    match kind {
        StarKind::BlackHole => Some("S BH".to_owned()),
        StarKind::NeutronStar => Some("S NS".to_owned()),
        StarKind::Normal => {
            let star = &system?.star;
            let letter = star.spectral.chars().next()?;
            Some(format!("{letter} {}", star.luminosity_class))
        }
    }
}

/// Names every star, nearest the centre first, as the original's
/// `0x4091f0` does while it makes them. In the star's column it draws row
/// numbers in `0..rows`, skipping rows already drawn in that column (a
/// drawn row stays used even when its cell is empty) until it finds a
/// name; when every row of the column has been drawn it tries the next
/// column (only for columns before `BLANK`), then the one before, then
/// gives up with [`UNNAMED`]. Columns missing from the table (such as
/// `Ia+` and `VI` stars) get [`UNNAMED`] too.
pub fn name_stars(
    names: &moo3_data::rules::starsheet::StarNames,
    columns: &[Option<String>],
    rng: &mut GameRng,
) -> Vec<String> {
    let rows = names.rows.len();
    let blank = names.column("BLANK");
    let mut used: Vec<Vec<usize>> = vec![Vec::new(); names.columns.len()];
    let mut pick = |col: usize, rng: &mut GameRng| -> Option<String> {
        let taken = used.get_mut(col)?;
        while taken.len() < rows {
            let r = rng.range_i64(0, rows as i64) as usize;
            if taken.contains(&r) {
                continue;
            }
            taken.push(r);
            match names.rows.get(r).and_then(|row| row.get(col)) {
                Some(n) if !n.is_empty() => return Some(n.clone()),
                _ => {}
            }
        }
        None
    };
    columns
        .iter()
        .map(|c| {
            let Some(col) = c.as_deref().and_then(|c| names.column(c)) else {
                return UNNAMED.to_owned();
            };
            if let Some(n) = pick(col, rng) {
                return n;
            }
            if blank.is_some_and(|b| col < b) {
                if let Some(n) = pick(col + 1, rng) {
                    return n;
                }
                if let Some(n) = col.checked_sub(1).and_then(|c| pick(c, rng)) {
                    return n;
                }
            }
            UNNAMED.to_owned()
        })
        .collect()
}

/// A point `r` from the centre at a random angle, as the original rolls
/// it: angle first (`0..65536`, low 13 bits used), then `r` in `0..radius`.
fn polar(rng: &mut GameRng, radius: i64) -> (Vec2, i64) {
    let angle = rng.range_i64(0, 0x10000) as u32;
    let r = rng.range_i64(0, radius);
    let (s, c) = trig::sin_cos(angle);
    let r_fx = Fixed::from_int(r);
    // Across by the sine (`0x9d95c4`), along by the cosine (`0x9db5c4`).
    (Vec2::new(r_fx * s, r_fx * c), r)
}

struct Layout<'a> {
    config: &'a GalaxyConfig,
    stars: Vec<(Vec2, Fixed)>,
}

impl Layout<'_> {
    fn full(&self) -> bool {
        self.stars.len() >= self.config.star_count as usize
    }

    /// `0x40a9f0`: keep the star unless it is within the minimum separation
    /// of one already placed.
    fn add(&mut self, position: Vec2, height: Fixed) {
        let min = Fixed::from_int(self.config.min_separation);
        let min2 = min * min;
        if self
            .stars
            .iter()
            .all(|(p, _)| p.distance_squared(position) >= min2)
        {
            self.stars.push((position, height));
        }
    }

    fn bulge(&mut self, rng: &mut GameRng) {
        let c = self.config;
        let n = c.star_count * c.bulge_percent / 100;
        let radius = c.bulge_radius;
        for _ in 0..n {
            if self.full() {
                break;
            }
            let (p, r) = polar(rng, radius);
            // Thicker near the centre.
            let span = radius - r;
            let z = rng.range_i64(0, span + 1) - span / 2;
            self.add(p, Fixed::from_int(z));
        }
    }

    fn arms(&mut self, rng: &mut GameRng) {
        let c = self.config;
        if c.arms == 0 || c.segments == 0 {
            return;
        }
        let per_segment = c.star_count * c.arm_percent / 100 / (c.segments * c.arms);
        let m = c.max_from_arm;
        let mut start: i64 = 0;
        for _ in 0..c.arms {
            start += i64::from(CIRCLE / c.arms);
            let mut angle = start;
            let mut rotation = c.segment_rotation;
            let mut length = c.segment_length;
            let mut point = Vec2::default();
            for _ in 0..c.segments {
                let (s, co) = trig::sin_cos(angle as u32);
                let len = Fixed::from_int(length);
                point = Vec2::new(point.x + len * s, point.y + len * co);
                for _ in 0..per_segment {
                    if self.full() {
                        break;
                    }
                    let dx = rng.range_i64(0, 2 * m) - m;
                    let dy = rng.range_i64(0, 2 * m) - m;
                    let z = rng.range_i64(0, 15) - 7;
                    let p = Vec2::new(point.x + Fixed::from_int(dx), point.y + Fixed::from_int(dy));
                    self.add(p, Fixed::from_int(z));
                }
                angle += rotation;
                rotation -= c.segment_rotation_decrement;
                length += c.segment_length_increment;
            }
        }
    }

    fn sprinkle(&mut self, rng: &mut GameRng) {
        let c = self.config;
        let pct = 100u32.saturating_sub(c.arm_percent + c.bulge_percent);
        for _ in 0..c.star_count * pct / 100 {
            if self.full() {
                break;
            }
            let (p, _) = polar(rng, c.sprinkle_radius);
            let z = rng.range_i64(0, 20) - 10;
            self.add(p, Fixed::from_int(z));
        }
    }
}

/// `0x6c8610`: `stars / b + d12[roll]`, `b` drawn between the two numbers,
/// made whole by `0x6f3bb0`: any fraction counts one more. `cuts` drops the
/// fraction instead ([`crate::PastRules::cuts_star_specials`]).
fn special_count(rng: &mut GameRng, stars: usize, rule: &GalacticSpecial, cuts: bool) -> i64 {
    let lo = rule.max_number.min(rule.min_number);
    let hi = rule.max_number.max(rule.min_number);
    let b = rng.range_i64(lo, hi).max(1);
    let roll = rng.range_i64(0, 12) as usize;
    let stars = stars as i64;
    let count = if cuts {
        stars / b + rule.d12[roll]
    } else {
        let count = Fixed::from_int(stars).div_int(b) + Fixed::from_int(rule.d12[roll]);
        crate::homeworld::to_int_up(count)
    };
    count.max(0)
}

/// `0x40e880`: wormholes between normal stars, `stars / b + d12` of them.
fn make_wormholes(
    stars: &[Star],
    rule: &GalacticSpecial,
    min_distance: i64,
    rng: &mut GameRng,
    cuts: bool,
) -> Vec<Wormhole> {
    let n = stars.len();
    let mut out: Vec<Wormhole> = Vec::new();
    let mut left = special_count(rng, n, rule, cuts);
    // The data gives the chance of a one-way hole.
    let two_way_pct = 100 - rule.chance.unwrap_or(0);
    let min = Fixed::from_int(min_distance);
    let has_hole = |out: &[Wormhole], i: usize| {
        let id = StarId(i as u32);
        out.iter().any(|w| w.a == id || w.b == id)
    };
    let mut tries = 0;
    while left > 0 && tries < n {
        tries += 1;
        let s = rng.range_i64(0, n as i64) as usize;
        if stars[s].kind != StarKind::Normal {
            continue;
        }
        // 0x40bba0: every other star farther than the minimum (3D).
        let far: Vec<usize> = (0..n)
            .filter(|&j| j != s)
            .filter(|&j| {
                let dz = stars[s].height - stars[j].height;
                let d2 = stars[s].position.distance_squared(stars[j].position) + dz * dz;
                d2 > min * min
            })
            .collect();
        if far.is_empty() {
            continue;
        }
        let t = if far.len() == 1 {
            far[0]
        } else {
            // From a random start, the first candidate without a wormhole;
            // if all have one, the last one looked at (just before the
            // start), as the original's loop ends there.
            let len = far.len();
            let start = rng.range_i64(0, len as i64) as usize;
            (0..len)
                .map(|k| far[(start + k) % len])
                .find(|&j| !has_hole(&out, j))
                .unwrap_or(far[(start + len - 1) % len])
        };
        if stars[t].kind != StarKind::Normal {
            continue;
        }
        let two_way = rng.range_i64(0, 100) < two_way_pct;
        let length = rng.range_i64(4, 11) as u8;
        out.push(Wormhole {
            a: stars[s].id,
            b: stars[t].id,
            two_way,
            length,
        });
        left -= 1;
    }
    out
}

/// `0x40eec0`: one nebula per 20 stars or so, each on one star, likelier
/// towards the rim.
fn make_nebulae(stars: &[Star], rng: &mut GameRng) -> Vec<Nebula> {
    let n = stars.len() as i64;
    if n == 0 {
        return Vec::new();
    }
    let k = n / 20;
    let count = rng.range_i64((k / 2).max(1), k + 1);
    (0..count)
        .map(|_| {
            let shape = rng.range_i64(0, 0x10000) as u16;
            loop {
                let i = rng.range_i64(0, n) as usize;
                let r = stars[i].position.distance(Vec2::default()).round();
                if rng.range_i64(0, 500 - r) < 30 {
                    break Nebula {
                        star: stars[i].id,
                        shape,
                    };
                }
            }
        })
        .collect()
}

impl Galaxy {
    pub fn generate(config: &GalaxyConfig, rng: &mut GameRng) -> Self {
        Self::generate_by(config, rng, false)
    }

    /// [`Self::generate`]; `cuts` is
    /// [`crate::PastRules::cuts_star_specials`].
    pub(crate) fn generate_by(config: &GalaxyConfig, rng: &mut GameRng, cuts: bool) -> Self {
        let mut layout = Layout {
            config,
            stars: Vec::new(),
        };
        // Up to three passes of bulge, arms and sprinkle, until full.
        for _ in 0..3 {
            if layout.full() {
                break;
            }
            layout.bulge(rng);
            layout.arms(rng);
            layout.sprinkle(rng);
        }
        // 0x40e4f0: order by distance from the centre (stable).
        let mut placed = layout.stars;
        placed.sort_by_key(|(p, _)| p.distance_squared(Vec2::default()));
        let mut stars: Vec<Star> = placed
            .into_iter()
            .enumerate()
            .map(|(i, (position, height))| Star {
                id: StarId(i as u32),
                position,
                height,
                kind: StarKind::Normal,
            })
            .collect();
        // 0x40ec40: black holes (at least one) then neutron stars, never
        // the star nearest the centre.
        let n = stars.len();
        for (rule, kind, at_least) in [
            (&config.black_holes, StarKind::BlackHole, 1),
            (&config.neutron_stars, StarKind::NeutronStar, 0),
        ] {
            let Some(rule) = rule else { continue };
            let free = stars
                .iter()
                .skip(1)
                .filter(|s| s.kind == StarKind::Normal)
                .count();
            let want = (special_count(rng, n, rule, cuts).max(at_least) as usize).min(free);
            let mut made = 0;
            while made < want {
                let i = rng.range_i64(1, n as i64) as usize;
                if stars[i].kind == StarKind::Normal {
                    stars[i].kind = kind;
                    made += 1;
                }
            }
        }
        let lanes = config
            .lanes
            .as_ref()
            .map_or_else(Vec::new, |l| lanes::place(&stars, l, rng));
        let wormholes = config.wormholes.as_ref().map_or_else(Vec::new, |rule| {
            make_wormholes(&stars, rule, config.wormhole_min_distance, rng, cuts)
        });
        let offroad = config
            .offroad
            .as_ref()
            .map_or_else(Vec::new, |o| lanes::place_offroad(&stars, &lanes, o, rng));
        let nebulae = if config.nebulae {
            make_nebulae(&stars, rng)
        } else {
            Vec::new()
        };
        let system_seed = rng.next_u64();
        let systems = stars
            .iter()
            .map(|s| {
                let sheet = config.systems.as_ref()?;
                if s.kind != StarKind::Normal {
                    return None;
                }
                // Each system gets its own stream, so systems do not depend
                // on each other or on the layout's draws.
                let mut r = GameRng::stream(system_seed, &[u64::from(s.id.0)]);
                StarSystem::generate(sheet, &mut r, config.star_mass)
            })
            .collect::<Vec<_>>();
        // Names draw from a stream of their own (the key is past every
        // star id), so adding them changed no system.
        let names = config.systems.as_ref().map_or_else(Vec::new, |sheet| {
            let columns: Vec<_> = stars
                .iter()
                .zip(&systems)
                .map(|(s, sys)| name_column(s.kind, sys.as_ref()))
                .collect();
            let mut r = GameRng::stream(system_seed, &[u64::MAX]);
            name_stars(&sheet.names, &columns, &mut r)
        });
        Self {
            stars,
            lanes,
            offroad,
            wormholes,
            nebulae,
            orion: None,
            antaran_x: Vec::new(),
            systems: systems.into(),
            names,
            settings: config.settings(),
        }
    }

    /// The star's system, if it has one.
    pub fn system(&self, id: StarId) -> Option<&StarSystem> {
        self.systems.get(id.0 as usize)?.as_ref()
    }

    /// Stars linked to `id` by a lane, in lane order.
    pub fn lane_neighbours(&self, id: StarId) -> impl Iterator<Item = StarId> + '_ {
        self.lanes.iter().filter_map(move |l| {
            if l.from == id {
                Some(l.to)
            } else if l.to == id {
                Some(l.from)
            } else {
                None
            }
        })
    }

    pub fn star(&self, id: StarId) -> Option<&Star> {
        self.stars.get(id.0 as usize).filter(|s| s.id == id)
    }
}

impl StableHash for Star {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        h.value(&self.position);
        h.value(&self.height);
        h.u8(self.kind.code());
    }
}

impl StableHash for Wormhole {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.a);
        h.value(&self.b);
        h.bool(self.two_way);
        h.u8(self.length);
    }
}

impl StableHash for Nebula {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.star);
        h.u32(u32::from(self.shape));
    }
}

impl StableHash for Galaxy {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.stars);
        h.value(&self.lanes);
        h.value(&self.offroad);
        h.value(&self.wormholes);
        h.value(&self.nebulae);
        h.bool(self.orion.is_some());
        if let Some(o) = &self.orion {
            h.value(o);
        }
        h.value(&self.antaran_x);
        h.u32(self.systems.len() as u32);
        for s in &self.systems {
            match s {
                Some(s) => {
                    h.bool(true);
                    h.value(s);
                }
                None => h.bool(false),
            }
        }
        h.u32(self.names.len() as u32);
        for n in &self.names {
            h.str(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names_table() -> moo3_data::rules::starsheet::StarNames {
        let cols = ["G V", "K V", "BLANK", "S BH"];
        let rows = [
            ["Alpha", "", "", "Hole"],
            ["Beta", "Kappa", "", ""],
            ["", "", "", ""],
        ];
        moo3_data::rules::starsheet::StarNames {
            columns: cols.map(String::from).to_vec(),
            rows: rows.iter().map(|r| r.map(String::from).to_vec()).collect(),
        }
    }

    #[test]
    fn a_new_galaxy_keeps_the_original_s_map_settings() {
        let config = GalaxyConfig {
            arms: 2,
            segments: 5,
            segment_length: 25,
            segment_rotation: 375,
            arm_percent: 45,
            bulge_percent: 25,
            max_from_arm: 35,
            ..GalaxyConfig::default()
        };
        let g = Galaxy::generate(&config, &mut GameRng::new(1));
        assert_eq!(
            g.settings,
            [64, 45, 25, 30, 2, 5, 25, 375, 0, 0, 75, 100, 35, 0, 10]
        );
    }

    #[test]
    fn star_specials_are_counted_by_rounding_up() {
        let mut rule = GalacticSpecial {
            min_number: 60,
            max_number: 60,
            d12: [0; 12],
            chance: None,
        };
        let mut count = |stars, d12: i64, cuts| {
            rule.d12 = [d12; 12];
            special_count(&mut GameRng::new(1), stars, &rule, cuts)
        };
        // 50 / 60 is a part of one: one more star than the cut gives.
        assert_eq!((count(50, 0, false), count(50, 0, true)), (1, 0));
        assert_eq!((count(50, 1, false), count(50, 1, true)), (2, 1));
        // -0.17 is cut to 0 before the one is added; -1.17 gives 0.
        assert_eq!((count(50, -1, false), count(50, -1, true)), (1, 0));
        assert_eq!((count(50, -2, false), count(50, -2, true)), (0, 0));
        // Without a fraction nothing is added.
        assert_eq!((count(120, 0, false), count(120, 0, true)), (2, 2));
    }

    #[test]
    fn stars_get_unused_names_from_their_column_then_its_neighbours() {
        let t = names_table();
        let col = |c: &str| Some(c.to_owned());
        let columns = [
            col("G V"),
            col("G V"),
            col("G V"),
            col("G V"),
            col("S BH"),
            col("S BH"),
            None,
            col("M Ia"),
        ];
        let names = name_stars(&t, &columns, &mut GameRng::new(3));
        // Two names in G V, then the next column's one, then nothing left
        // (there is no column before G V).
        let mut g = names[..3].to_vec();
        g.sort();
        assert_eq!(g, ["Alpha", "Beta", "Kappa"]);
        assert_eq!(names[3], UNNAMED);
        // Special columns, after BLANK, do not borrow.
        assert_eq!(names[4], "Hole");
        assert_eq!(names[5], UNNAMED);
        assert_eq!(names[6], UNNAMED);
        assert_eq!(names[7], UNNAMED);
        assert_eq!(names, name_stars(&t, &columns, &mut GameRng::new(3)));
    }
}
