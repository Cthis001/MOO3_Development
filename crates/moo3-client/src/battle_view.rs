//! Shows a space battle again from its film (`moo3_sim::film`), as the
//! original draws one (`tGameStateSpaceCombat`): the race families' 3D
//! ships in their formations over a green grid, planets, weapon fire and
//! explosions, seen by a camera that turns, tilts and zooms. A person
//! picks their own task forces and the place or enemy an order is for
//! here; the order itself is worked out by the sim. The notes are in
//! `docs/reverse-engineering/combat-and-columns.md`.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use moo3_core::{EmpireId, StarId};
use moo3_data::rules::effects::WeaponEffect;
use moo3_data::rules::PlanetPictures;
use moo3_sim::battle::BattleRecord;
pub use moo3_sim::battle_orders::{Order, Party};
use moo3_sim::combat::FIGHTER_SPEED;
use moo3_sim::film::{struck, ActorKind, Film, Happening, FRAME};
use moo3_sim::GameState;

use crate::assets::Assets;
use crate::battle_canvas::Canvas;
use crate::image::Image;

/// The camera's limits (`0x52f470`) and where it starts (`0x52f270`):
/// layout pixels a unit of distance, and angles in radians. The original
/// stops zooming out at 0.025, which cuts off the widest battles.
const ZOOM: [f32; 2] = [0.0125, 0.3];
const START_ZOOM: f32 = 0.12;
const ABOVE: [f32; 2] = [0.04 * PI, 0.5 * PI];
const START_ABOVE: f32 = PI / 8.0;
const START_TURN: f32 = PI - PI / 3.0;

/// The grid on the ground (`0x5a9880`): a line every this far, out to the
/// edge of the battle.
const GRID: i32 = 3_400;
const EDGE: i32 = 68_000;
const GRID_COLOR: [f32; 3] = [0.0, 41.0, 0.0];

/// How large each family draws its seven ships (`0x915d90`).
const SHIP_SCALE: [[f32; 7]; 8] = [
    [0.35, 0.55, 0.35, 0.45, 0.55, 0.5, 0.7],
    [0.35, 0.45, 0.35, 0.45, 0.65, 0.45, 0.85],
    [0.35, 0.45, 0.25, 0.35, 0.55, 0.4, 0.7],
    [0.35, 0.5, 0.4, 0.45, 0.55, 0.55, 0.7],
    [0.35, 0.5, 0.45, 0.5, 0.6, 0.5, 0.75],
    [0.35, 0.55, 0.45, 0.5, 0.7, 0.6, 1.35],
    [0.15, 0.65, 0.45, 0.5, 0.6, 0.55, 0.6],
    [0.35, 0.65, 0.4, 0.5, 0.6, 0.55, 0.8],
];
/// On top of those, and for fighters (`0x915e78`, `0x915e70`); every model
/// is then drawn four times that (`0x5a9ca0`).
const SHIPS: f32 = 0.7;
const FIGHTERS: f32 = 0.125;
const MODELS: f32 = 4.0;
/// Ships do not shrink below their size at this zoom, so a battle seen
/// whole still shows them. The original lets them.
const SMALLEST: f32 = 0.1;

/// Seconds a beam shows, an explosion lasts and a ship that gets away
/// takes to fade. Provisional.
const BEAM: f32 = 0.3;
/// The most of a jump in time that is heard, in seconds.
const SOUNDS_BACK: f32 = 0.5;
const BLAST: f32 = 2.0;
const FADE: f32 = 1.0;

/// A hit's picture is drawn this much of its size (and its row's
/// `H_Scale`); a shot's at its row's `A_Scale`. Provisional.
const HIT: f32 = 0.3;

/// The picture of an effect `age` seconds in: its base name when it has
/// one picture, else `base_NN` counting from 01 at `fps` a second. A shot
/// goes round its pictures; a hit shows them once and is then over.
fn frame(base: &str, frames: i64, fps: f64, age: f32, round: bool) -> Option<String> {
    if base.is_empty() {
        return None;
    }
    if frames <= 1 {
        return (round || age < 1.0 / fps.max(1.0) as f32).then(|| base.to_owned());
    }
    let n = (age.max(0.0) * fps as f32) as i64;
    let n = if round {
        n.rem_euclid(frames)
    } else if n < frames {
        n
    } else {
        return None;
    };
    Some(format!("{base}_{:02}", n + 1))
}

/// How many turned pictures a model has in a full circle.
const TURNS: i32 = 128;

/// The orders that wait for a place or an enemy to be clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Move,
    Attack,
    Patrol,
}

/// How near the mouse must be to a task force to pick it, in layout
/// pixels.
const PICK: f32 = 24.0;

/// What to draw for an actor.
#[derive(Debug, Clone)]
enum Look {
    Model {
        file: String,
        object: String,
        scale: f32,
    },
    Planet {
        picture: Option<String>,
        /// In units of distance.
        radius: f32,
    },
}

/// A model's picture: its file and object, and steps of its turn, of the
/// camera's height and of its size.
type Pose = (String, String, i32, i32, i32);

/// The battle on the screen.
pub struct View {
    film: Film,
    star: StarId,
    /// The main empire of the side left alone at the end, if one was.
    winner: Option<EmpireId>,
    /// The person's task force picked, by piece, and an order waiting for
    /// its place or enemy.
    pub selected: Option<usize>,
    pub aim: Option<Aim>,
    looks: Vec<Look>,
    colors: Vec<[f32; 3]>,
    /// Where each ship stands in its task force: ahead and to its left.
    places: Vec<[f32; 2]>,
    /// When each actor is gone, and whether it got away.
    ends: Vec<Option<(f32, bool)>>,
    /// Each fighter's shots: when, and at what.
    strikes: BTreeMap<usize, Vec<(f32, usize)>>,
    /// Seconds into the battle.
    pub time: f32,
    pub paused: bool,
    focus: [f32; 2],
    zoom: f32,
    above: f32,
    turn: f32,
    /// The camera keeps the fighting in view until the player moves it.
    follow: bool,
    models: BTreeMap<Pose, Option<Image>>,
    pictures: BTreeMap<String, Option<Image>>,
}

/// The places of `count` ships in a ring of a task force that has `all`
/// ships: wedges for the core and the escorts (`0x530670`), a circle for
/// the pickets (`0x530450`), as the original's formation test lays them
/// out. The room between ships in a wedge is the port's.
fn formation(count: usize, ring: usize, all: usize) -> Vec<[f32; 2]> {
    let (n, k) = (count as f32, ring as f32);
    if all == 1 {
        return vec![[0.0; 2]; count];
    }
    if ring == 2 {
        let far = 650.0 * (k + 1.0);
        return (0..count)
            .map(|i| {
                let (s, c) = (i as f32 / n * TAU).sin_cos();
                [c * far, s * far]
            })
            .collect();
    }
    let long = 150.0 * n + 200.0 * (k + 1.0);
    let step = long / n.max(1.0);
    let tip = long / 8.0 + (long / 4.0 + 50.0) * k;
    (0..count)
        .map(|i| {
            // The tip and then the two arms in turn; an even number has no
            // ship at the tip.
            let (row, left) = if count % 2 == 1 {
                (i.div_ceil(2) as f32, i % 2 == 1)
            } else {
                ((i / 2) as f32 + 0.5, i % 2 == 0)
            };
            let aside = if left { row * step } else { -row * step };
            [tip - row * step, aside]
        })
        .collect()
}

/// The empire an actor belongs to: a fighter's is its carrier's.
fn owner(film: &Film, i: usize) -> EmpireId {
    match film.actors.get(i).map(|a| a.kind) {
        Some(ActorKind::Ship { owner, .. } | ActorKind::Planet { owner, .. }) => owner,
        Some(ActorKind::Fighter { from, .. }) if from < i => self::owner(film, from),
        _ => EmpireId(0),
    }
}

/// What each actor looks like.
fn looks(
    state: &GameState,
    b: &BattleRecord,
    film: &Film,
    planets: Option<&PlanetPictures>,
) -> Vec<Look> {
    let system = state.galaxy.systems.get(b.star.0 as usize);
    let system = system.and_then(|s| s.as_ref());
    let family = |owner: EmpireId| -> i64 {
        let race = state.empire(owner).map_or(0, |e| e.race);
        let races = state.races.as_ref();
        races
            .and_then(|r| r.race_for(owner, race))
            .map_or(0, |i| i.race.species)
    };
    let look = |(i, kind): (usize, ActorKind)| match kind {
        ActorKind::Ship { owner, design, .. } => {
            let family = family(owner);
            let size = state.design(owner, design).map_or(1, |d| d.hull_size);
            let hull = usize::try_from(size - 1).unwrap_or(0);
            let scales = usize::try_from(family)
                .ok()
                .and_then(|f| SHIP_SCALE.get(f))
                .unwrap_or(&SHIP_SCALE[0]);
            Look::Model {
                file: moo3_data::model::ships_file(family, false),
                object: moo3_data::model::ship_object(hull),
                scale: scales[(hull / 2).min(6)] * SHIPS * MODELS,
            }
        }
        ActorKind::Fighter { .. } => Look::Model {
            file: moo3_data::model::ships_file(family(owner(film, i)), false),
            object: "fit01".into(),
            scale: FIGHTERS * MODELS,
        },
        ActorKind::Planet { index, .. } => {
            let p = system.and_then(|s| s.planets.get(index));
            let picture = p.and_then(|p| {
                if p.body.destroyed {
                    return Some("PIANSSFire3");
                }
                let [warmth, air] = match p.body.terraformed {
                    Some(t) => t.map(|v| v.round()),
                    None => [
                        i64::from(p.body.temperature_index),
                        i64::from(p.body.atmosphere),
                    ],
                };
                planets?.pick(warmth, air, usize::from(p.variant))
            });
            Look::Planet {
                picture: picture.map(str::to_owned),
                // The port's measure.
                radius: 250.0 + 50.0 * p.map_or(5.0, |p| f32::from(p.body.size)),
            }
        }
    };
    let kinds = film.actors.iter().map(|a| a.kind);
    kinds.enumerate().map(look).collect()
}

/// The middle of the box around some places.
fn middle(spots: &[[f32; 2]]) -> [f32; 2] {
    [0, 1].map(|i| {
        let all = spots.iter().map(|s| s[i]);
        let low = all.clone().fold(f32::MAX, f32::min);
        (low + all.fold(f32::MIN, f32::max)) / 2.0
    })
}

fn apart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// From `a` toward `b`, all the way at 1.
fn between(a: [f32; 2], b: [f32; 2], k: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}

/// The ground as the camera sees it, in window pixels.
struct Lens {
    middle: [f32; 2],
    focus: [f32; 2],
    /// Pixels a unit.
    zoom: f32,
    turn: f32,
    above: f32,
}

impl Lens {
    /// A direction on the ground as seen: right, and away from the viewer.
    fn seen(&self, v: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.turn.sin_cos();
        [v[0] * c + v[1] * s, v[1] * c - v[0] * s]
    }

    fn spot(&self, at: [f32; 2]) -> [f32; 2] {
        let [right, away] = self.seen([at[0] - self.focus[0], at[1] - self.focus[1]]);
        [
            self.middle[0] + right * self.zoom,
            self.middle[1] - away * self.above.sin() * self.zoom,
        ]
    }
}

impl View {
    /// `None` for a battle without a film.
    pub fn new(
        state: &GameState,
        b: &BattleRecord,
        planets: Option<&PlanetPictures>,
    ) -> Option<View> {
        let film = b.film.clone()?;
        let count = film.actors.len();
        let looks = looks(state, b, &film, planets);
        let colors = (0..count)
            .map(|i| {
                let c = crate::scene::empire_color(state, owner(&film, i));
                [c[0], c[1], c[2]].map(|v| v * 255.0)
            })
            .collect();
        let mut places = vec![[0.0; 2]; count];
        let mut forces: BTreeMap<usize, [Vec<usize>; 3]> = BTreeMap::new();
        for (i, a) in film.actors.iter().enumerate() {
            if let ActorKind::Ship { ring, .. } = a.kind {
                forces.entry(a.piece).or_default()[usize::from(ring.min(2))].push(i);
            }
        }
        for rings in forces.values() {
            let all = rings.iter().map(Vec::len).sum();
            for (ring, ships) in rings.iter().enumerate() {
                for (&i, at) in ships.iter().zip(formation(ships.len(), ring, all)) {
                    places[i] = at;
                }
            }
        }
        let mut ends: Vec<Option<(f32, bool)>> = vec![None; count];
        let mut strikes: BTreeMap<usize, Vec<(f32, usize)>> = BTreeMap::new();
        for &(t, what) in &film.events {
            let t = t as f32 / 100.0;
            let (who, away) = match what {
                Happening::Lost { who } => (who, false),
                Happening::Away { who } => (who, true),
                Happening::Shot { from, to, .. } => {
                    let kind = film.actors.get(from).map(|a| a.kind);
                    if matches!(kind, Some(ActorKind::Fighter { .. })) {
                        strikes.entry(from).or_default().push((t, to));
                    }
                    continue;
                }
                _ => continue,
            };
            if let Some(e) = ends.get_mut(who) {
                e.get_or_insert((t, away));
            }
        }
        let mut view = View {
            film,
            star: b.star,
            winner: b.winner,
            selected: None,
            aim: None,
            looks,
            colors,
            places,
            ends,
            strikes,
            time: 0.0,
            paused: false,
            focus: [0.0; 2],
            zoom: START_ZOOM,
            above: START_ABOVE,
            turn: START_TURN,
            follow: true,
            models: BTreeMap::new(),
            pictures: BTreeMap::new(),
        };
        (view.focus, view.zoom) = view.framing();
        Some(view)
    }

    pub fn star(&self) -> StarId {
        self.star
    }

    /// The moment now, in hundredths of a second, while the battle is on.
    pub fn moment(&self) -> Option<u32> {
        let t = (self.time * 100.0).round() as i64;
        let on = t < self.film.length;
        on.then(|| u32::try_from(t.max(1)).unwrap_or(u32::MAX))
    }

    /// The first actor of a piece that is no fighter.
    fn first(&self, piece: usize) -> Option<usize> {
        let actors = self.film.actors.iter().enumerate();
        let mut of = actors.filter(|(_, a)| a.piece == piece);
        of.find(|(_, a)| !matches!(a.kind, ActorKind::Fighter { .. }))
            .map(|(i, _)| i)
    }

    /// What a piece takes its orders as.
    pub fn party(&self, piece: usize) -> Option<Party> {
        self.first(piece).map(|i| self.film.actors[i].party)
    }

    /// Some empires' task forces and lone ships still in the battle, in
    /// the order they came.
    pub fn pieces_of(&self, empires: &[EmpireId]) -> Vec<usize> {
        let mut out = Vec::new();
        for (i, a) in self.film.actors.iter().enumerate() {
            let ship = matches!(a.kind, ActorKind::Ship { owner, .. } if empires.contains(&owner));
            if ship && !out.contains(&a.piece) && self.here(i) {
                out.push(a.piece);
            }
        }
        out
    }

    /// How many ships a piece has left, and its health from 0 to 1.
    pub fn strength(&self, piece: usize) -> (usize, f32) {
        let actors = self.film.actors.iter().enumerate();
        let ships = actors.filter(|(i, a)| {
            a.piece == piece && matches!(a.kind, ActorKind::Ship { .. }) && self.here(*i)
        });
        (ships.count(), self.spot(piece).2)
    }

    /// The side a piece fights on.
    pub fn side_of(&self, piece: usize) -> Option<u8> {
        self.first(piece).map(|i| self.film.actors[i].side)
    }

    /// Keep the camera, the clock and the choices of the view this one
    /// takes the place of.
    pub fn carry(&mut self, from: &View) {
        self.time = from.time;
        self.paused = from.paused;
        self.focus = from.focus;
        self.zoom = from.zoom;
        self.above = from.above;
        self.turn = from.turn;
        self.follow = from.follow;
        self.selected = from.selected;
        self.aim = from.aim;
    }

    fn lens(&self, size: [f32; 2], scale: f32) -> Lens {
        Lens {
            middle: size.map(|v| v / 2.0),
            focus: self.focus,
            zoom: self.zoom * scale,
            turn: self.turn,
            above: self.above,
        }
    }

    /// The place on the ground under a window pixel.
    pub fn ground_at(&self, pixel: [f32; 2], size: [f32; 2], scale: f32) -> [f32; 2] {
        let lens = self.lens(size, scale);
        let right = (pixel[0] - lens.middle[0]) / lens.zoom;
        let away = (lens.middle[1] - pixel[1]) / (lens.zoom * lens.above.sin().max(0.01));
        let (s, c) = lens.turn.sin_cos();
        [
            lens.focus[0] + right * c - away * s,
            lens.focus[1] + right * s + away * c,
        ]
    }

    /// The task force, lone ship or planet nearest a window pixel, if one
    /// is near enough.
    pub fn piece_at(&self, pixel: [f32; 2], size: [f32; 2], scale: f32) -> Option<usize> {
        let lens = self.lens(size, scale);
        let mut best: Option<(f32, usize)> = None;
        for (i, a) in self.film.actors.iter().enumerate() {
            let fighter = matches!(a.kind, ActorKind::Fighter { .. });
            if fighter || !self.here(i) {
                continue;
            }
            let far = apart(lens.spot(self.spot(a.piece).0), pixel);
            let reach = match self.looks[i] {
                Look::Planet { radius, .. } => (radius * lens.zoom).max(PICK * scale),
                Look::Model { .. } => PICK * scale,
            };
            if far <= reach && best.is_none_or(|b| far < b.0) {
                best = Some((far, a.piece));
            }
        }
        best.map(|b| b.1)
    }

    /// How long the battle lasted, in seconds.
    pub fn length(&self) -> f32 {
        self.film.length as f32 / 100.0
    }

    /// The sounds due after `from` and up to `to` seconds into the
    /// battle, as the original's shot effects play them (`0x52a190`,
    /// `0x52aea0`): each shot's own sound as it fires; as it hits, its hit
    /// sound if armor blocked, else a shield's (one of seven) if a shield
    /// took some, and `HullHit` if the hull was hit; `StackExplode` for
    /// each ship lost; and at the end `win`, `loss` or `draw` for `me`
    /// (`0x4d8af0`). By file stem; a jump of more than half a second
    /// sounds only its last half second.
    pub fn sounds(
        &self,
        from: f32,
        to: f32,
        effects: &[WeaponEffect],
        me: Option<EmpireId>,
    ) -> Vec<String> {
        let from = from.max(to - SOUNDS_BACK);
        let due = |t: f32| t > from && t <= to;
        let mut out = Vec::new();
        for &(t, what) in &self.film.events {
            let t = t as f32 / 100.0;
            if t > to {
                break;
            }
            match what {
                Happening::Shot {
                    from: by,
                    visual,
                    struck,
                    ..
                } => {
                    let effect = effects.iter().find(|e| e.id == i64::from(visual));
                    if let (true, Some(e)) = (due(t), effect) {
                        out.push(e.attack_sound.clone());
                    }
                    let lands = t + if effect.is_some_and(|e| e.beam) {
                        0.0
                    } else {
                        BEAM
                    };
                    if !due(lands) {
                        continue;
                    }
                    if struck & struck::ARMOR != 0 {
                        out.extend(effect.map(|e| e.hit_sound.clone()));
                    } else if struck & struck::SHIELD != 0 {
                        // The original draws one of 0 to 7 (7 is A again).
                        let pick = ((t * 100.0) as usize + by) % 8 % 7;
                        out.push(format!("ShieldHit{}", char::from(b'A' + pick as u8)));
                    }
                    if struck & struck::HULL != 0 {
                        out.push("HullHit".into());
                    }
                }
                Happening::Lost { .. } if due(t) => out.push("StackExplode".into()),
                _ => {}
            }
        }
        if due(self.length()) {
            let end = match (self.winner, me) {
                (None, _) | (_, None) => "draw",
                (Some(w), Some(m))
                    if self
                        .sides()
                        .iter()
                        .any(|s| s.contains(&w) && s.contains(&m)) =>
                {
                    "win"
                }
                _ => "loss",
            };
            out.push(end.into());
        }
        out
    }

    /// The last explosions are over.
    pub fn finished(&self) -> bool {
        self.time >= self.length() + BLAST
    }

    /// The empires on each side with ships or planets in the battle.
    pub fn sides(&self) -> [Vec<EmpireId>; 2] {
        let mut sides = [Vec::new(), Vec::new()];
        for (i, a) in self.film.actors.iter().enumerate() {
            let who = owner(&self.film, i);
            let side = &mut sides[usize::from(a.side.min(1))];
            if !side.contains(&who) {
                side.push(who);
            }
        }
        sides
    }

    /// Some empires' ships still there.
    pub fn left(&self, empires: &[EmpireId]) -> usize {
        (0..self.film.actors.len())
            .filter(|&i| {
                let kind = self.film.actors[i].kind;
                matches!(kind, ActorKind::Ship { owner, .. } if empires.contains(&owner))
                    && self.here(i)
            })
            .count()
    }

    /// Let `seconds` go by.
    pub fn advance(&mut self, seconds: f32) {
        if !self.paused {
            self.time = (self.time + seconds).min(self.length() + BLAST);
        }
        if self.follow {
            let (focus, zoom) = self.framing();
            let k = 1.0 - (-seconds * 1.5).exp();
            self.focus = between(self.focus, focus, k);
            self.zoom += (zoom - self.zoom) * k;
        }
    }

    pub fn restart(&mut self) {
        self.time = 0.0;
        self.paused = false;
        self.follow = true;
    }

    /// Slide the ground by layout pixels.
    pub fn pan(&mut self, by: [f32; 2]) {
        self.follow = false;
        let right = -by[0] / self.zoom;
        let away = by[1] / self.zoom / self.above.sin();
        let (s, c) = self.turn.sin_cos();
        let edge = EDGE as f32;
        self.focus[0] = (self.focus[0] + right * c - away * s).clamp(-edge, edge);
        self.focus[1] = (self.focus[1] + right * s + away * c).clamp(-edge, edge);
    }

    /// Turn and tilt the camera by layout pixels dragged.
    pub fn orbit(&mut self, by: [f32; 2]) {
        self.turn = (self.turn + by[0] * 0.01).rem_euclid(TAU);
        self.above = (self.above + by[1] * 0.005).clamp(ABOVE[0], ABOVE[1]);
    }

    pub fn zoom_by(&mut self, times: f32) {
        self.follow = false;
        self.zoom = (self.zoom * times).clamp(ZOOM[0], ZOOM[1]);
    }

    /// Is this actor in the battle now?
    fn here(&self, i: usize) -> bool {
        let launched = match self.film.actors.get(i).map(|a| a.kind) {
            Some(ActorKind::Fighter { at, .. }) => at as f32 / 100.0 <= self.time,
            Some(_) => true,
            None => false,
        };
        launched && self.ends[i].is_none_or(|(t, _)| self.time < t)
    }

    /// How opaque a ship that just got away still is.
    fn fading(&self, i: usize) -> Option<f32> {
        let (t, away) = self.ends[i]?;
        let age = self.time - t;
        (away && (0.0..FADE).contains(&age)).then_some(1.0 - age / FADE)
    }

    /// Where a task force or planet is, its heading in radians and its
    /// health from 0 to 1.
    fn spot(&self, piece: usize) -> ([f32; 2], f32, f32) {
        let at = self.time.min(self.length()) * 100.0 / FRAME as f32;
        let last = self.film.frames.len().saturating_sub(1);
        let i = (at as usize).min(last);
        let get = |i: usize| self.film.frames.get(i).and_then(|f| f.get(piece));
        let Some(a) = get(i) else {
            return ([0.0; 2], 0.0, 0.0);
        };
        let b = get((i + 1).min(last)).unwrap_or(a);
        let k = (at - i as f32).clamp(0.0, 1.0);
        let turn = (b.heading - a.heading + 4096).rem_euclid(8192) - 4096;
        (
            between(a.at.map(|v| v as f32), b.at.map(|v| v as f32), k),
            (a.heading as f32 + turn as f32 * k) * TAU / 8192.0,
            f32::from(a.health) / 1000.0,
        )
    }

    /// Where an actor is, and the way it faces.
    fn place(&self, i: usize) -> ([f32; 2], f32) {
        let Some(a) = self.film.actors.get(i) else {
            return ([0.0; 2], 0.0);
        };
        if let ActorKind::Fighter { from, at } = a.kind {
            if from < i {
                return self.flight(i, from, at as f32 / 100.0);
            }
        }
        let (at, heading, _) = self.spot(a.piece);
        let [ahead, left] = self.places[i];
        let (s, c) = heading.sin_cos();
        let off = [-s * ahead - c * left, c * ahead - s * left];
        ([at[0] + off[0], at[1] + off[1]], heading)
    }

    /// A fighter flies from its carrier to its first target and then
    /// circles whatever it fires at.
    fn flight(&self, i: usize, from: usize, launched: f32) -> ([f32; 2], f32) {
        let (home, facing) = self.place(from);
        let Some(strikes) = self.strikes.get(&i).filter(|s| !s.is_empty()) else {
            // It never got to fire: straight out.
            let far = (self.time - launched) * FIGHTER_SPEED.to_f64() as f32;
            let (s, c) = facing.sin_cos();
            return ([home[0] - s * far, home[1] + c * far], facing);
        };
        let first = strikes[0].0;
        let now = strikes.iter().rposition(|s| s.0 <= self.time);
        let target = strikes[now.unwrap_or(0)].1;
        // A target launched after it would lead back here.
        let there = if target < i {
            self.place(target).0
        } else {
            let piece = self.film.actors.get(target).map_or(0, |a| a.piece);
            self.spot(piece).0
        };
        let angle = i as f32 * 2.4 + (self.time - first).max(0.0) * 1.5;
        let (s, c) = angle.sin_cos();
        let round = [there[0] + c * 350.0, there[1] + s * 350.0];
        if now.is_some() {
            return (round, angle);
        }
        let k = (self.time - launched) / (first - launched).max(0.01);
        let way = [round[0] - home[0], round[1] - home[1]];
        (
            between(home, round, k.clamp(0.0, 1.0)),
            (-way[0]).atan2(way[1]),
        )
    }

    /// The camera's place and zoom that show every ship, and the planet
    /// nearest to them.
    fn framing(&self) -> ([f32; 2], f32) {
        let mut spots: Vec<[f32; 2]> = Vec::new();
        let mut planets: Vec<[f32; 2]> = Vec::new();
        let mut seen = Vec::new();
        for (i, a) in self.film.actors.iter().enumerate() {
            if seen.contains(&a.piece) || !self.here(i) {
                continue;
            }
            seen.push(a.piece);
            match a.kind {
                ActorKind::Planet { .. } => planets.push(self.spot(a.piece).0),
                _ => spots.push(self.spot(a.piece).0),
            }
        }
        if spots.is_empty() {
            spots.extend(planets.first());
        } else {
            let from = middle(&spots);
            let far = |p: &[f32; 2]| apart(*p, from);
            spots.extend(planets.iter().min_by(|a, b| far(a).total_cmp(&far(b))));
        }
        if spots.is_empty() {
            return (self.focus, self.zoom);
        }
        let focus = middle(&spots);
        let far = spots.iter().map(|&s| apart(s, focus)).fold(0.0, f32::max);
        (focus, (340.0 / (far + 900.0)).clamp(ZOOM[0], START_ZOOM))
    }

    /// Draw the battle for a window of `size` pixels, `scale` of them a
    /// layout pixel.
    pub fn draw(
        &mut self,
        assets: &mut Assets,
        effects: &[WeaponEffect],
        size: [u32; 2],
        scale: f32,
    ) -> Image {
        let mut canvas = Canvas::new(size);
        let lens = Lens {
            middle: size.map(|v| v as f32 / 2.0),
            focus: self.focus,
            zoom: self.zoom * scale,
            turn: self.turn,
            above: self.above,
        };
        canvas.stars(
            [self.turn / TAU, self.above / PI],
            [scale.clamp(1.0, 2.0); 2],
        );
        let edge = EDGE as f32;
        for at in (-EDGE..=EDGE).step_by(GRID as usize) {
            let at = at as f32;
            let ends = [[at, -edge], [at, edge]].map(|p| lens.spot(p));
            canvas.line(ends[0], ends[1], GRID_COLOR, 1.0);
            let ends = [[-edge, at], [edge, at]].map(|p| lens.spot(p));
            canvas.line(ends[0], ends[1], GRID_COLOR, 1.0);
        }
        // The farthest first.
        let mut order: Vec<(f32, usize)> = (0..self.film.actors.len())
            .filter(|&i| self.here(i) || self.fading(i).is_some())
            .map(|i| (lens.seen(self.place(i).0)[1], i))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, i) in order {
            self.actor(assets, &mut canvas, &lens, scale, i);
        }
        self.fire(assets, effects, &mut canvas, &lens, scale);
        self.bars(&mut canvas, &lens, scale);
        self.ring(&mut canvas, &lens, scale);
        canvas.image
    }

    /// A green ring around the task force picked.
    fn ring(&self, canvas: &mut Canvas, lens: &Lens, scale: f32) {
        let Some(piece) = self.selected else {
            return;
        };
        if self.first(piece).is_none_or(|i| !self.here(i)) {
            return;
        }
        let at = lens.spot(self.spot(piece).0);
        let r = PICK * scale;
        let point = |k: usize| {
            let (s, c) = (k as f32 / 24.0 * TAU).sin_cos();
            [at[0] + c * r, at[1] + s * r * lens.above.sin().max(0.3)]
        };
        for k in 0..24 {
            canvas.line(point(k), point(k + 1), [0.0, 220.0, 0.0], 1.5 * scale);
        }
    }

    /// A planet, ship or fighter.
    fn actor(
        &mut self,
        assets: &mut Assets,
        canvas: &mut Canvas,
        lens: &Lens,
        scale: f32,
        i: usize,
    ) {
        let (at, heading) = self.place(i);
        let spot = lens.spot(at);
        let alpha = self.fading(i).unwrap_or(1.0);
        match self.looks[i].clone() {
            Look::Planet { picture, radius } => {
                let turned = self.time * 0.02;
                let picture = picture.and_then(|p| self.picture(assets, &p));
                canvas.globe(spot, radius * lens.zoom, picture, turned);
            }
            Look::Model {
                file,
                object,
                scale: own,
            } => {
                let room = own * self.zoom.max(SMALLEST) * scale;
                if !canvas.shows(spot, 200.0 * room) {
                    return;
                }
                // The models' noses point away from the viewer.
                let way = lens.seen([-heading.sin(), heading.cos()]);
                let turn = way[0].atan2(way[1]);
                let color = self.colors[i];
                match self.model(assets, file, object, turn, room) {
                    Some(image) => canvas.picture(image, spot, 1.0, alpha, false),
                    None => canvas.glow(spot, 3.0 * scale, color, alpha),
                }
            }
        }
    }

    /// Beams, missiles and explosions.
    fn fire(
        &mut self,
        assets: &mut Assets,
        effects: &[WeaponEffect],
        canvas: &mut Canvas,
        lens: &Lens,
        scale: f32,
    ) {
        let now = self.time;
        let near = (self.zoom / START_ZOOM).max(0.7) * scale;
        let events = std::mem::take(&mut self.film.events);
        for &(t, what) in &events {
            let t = t as f32 / 100.0;
            if t > now {
                break;
            }
            let age = now - t;
            match what {
                Happening::Shot {
                    from,
                    to,
                    visual,
                    struck,
                } if effects.iter().any(|e| e.id == i64::from(visual)) => {
                    let Some(e) = effects.iter().find(|e| e.id == i64::from(visual)) else {
                        continue;
                    };
                    let (a, b) = (lens.spot(self.place(from).0), lens.spot(self.place(to).0));
                    let flight = if e.beam { 0.0 } else { BEAM };
                    if e.beam && age < e.duration as f32 {
                        let name = frame(&e.texture, e.frames, e.fps, age, true);
                        let left = 1.0 - age / e.duration as f32;
                        let wide = e.width as f32 * lens.zoom;
                        let tile = wide / (e.compression as f32).max(0.05);
                        let slid = e.scroll as f32 * age * lens.zoom;
                        if let Some(p) = name.and_then(|n| self.picture(assets, &n)) {
                            canvas.beam(a, b, p, wide, (tile, slid), left);
                        }
                    } else if !e.beam && age < flight {
                        let k = age / flight;
                        let at = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
                        let name = frame(&e.texture, e.frames, e.fps, age, true);
                        // The pictures' heads face left: turned to fly on.
                        let angle = (b[1] - a[1]).atan2(b[0] - a[0]) - PI;
                        if let Some(p) = name.and_then(|n| self.picture(assets, &n)) {
                            canvas.turned(p, at, e.scale as f32 * near, angle);
                        }
                    }
                    let since = age - flight;
                    if struck != 0 && since >= 0.0 {
                        let name = frame(&e.hit_texture, e.hit_frames, e.hit_fps, since, false);
                        if let Some(p) = name.and_then(|n| self.picture(assets, &n)) {
                            canvas.picture(p, b, e.hit_scale as f32 * HIT * near, 1.0, true);
                        }
                    }
                }
                Happening::Shot { from, to, .. } if age < BEAM => {
                    let (a, b) = (lens.spot(self.place(from).0), lens.spot(self.place(to).0));
                    let left = 1.0 - age / BEAM;
                    let glow = self.colors[from].map(|c| (c * 0.8 + 40.0) * left);
                    canvas.line(a, b, glow, 3.0 * scale);
                    canvas.line(a, b, [255.0 * left; 3], scale);
                }
                Happening::Missiles { from, to, lands } => {
                    let lands = lands as f32 / 100.0;
                    if now < lands {
                        let (a, b) = (self.place(from).0, self.place(to).0);
                        let along = |passed: f32| {
                            let k = passed / (lands - t).max(0.01);
                            lens.spot(between(a, b, k.clamp(0.0, 1.0)))
                        };
                        let head = along(age);
                        canvas.line(along(age - 0.4), head, [150.0, 90.0, 30.0], 2.0 * scale);
                        canvas.glow(head, 3.0 * scale, [255.0, 230.0, 180.0], 1.0);
                    } else if now < lands + BEAM {
                        let left = 1.0 - (now - lands) / BEAM;
                        let at = lens.spot(self.place(to).0);
                        canvas.glow(at, 8.0 * scale, [255.0, 170.0, 80.0], left);
                    }
                }
                Happening::Lost { who } if age < BLAST => {
                    // Thirty pictures, numbered from 30.
                    let picture = format!("ExploE{:04}", 30 + (age / BLAST * 30.0) as u32);
                    let at = lens.spot(self.place(who).0);
                    let fighter = matches!(self.film.actors[who].kind, ActorKind::Fighter { .. });
                    let near = (self.zoom / START_ZOOM).max(0.7) * scale;
                    let large = near * if fighter { 0.2 } else { 0.6 };
                    match self.picture(assets, &picture) {
                        Some(p) => canvas.picture(p, at, large, 1.0, true),
                        None => {
                            let left = 1.0 - age / BLAST;
                            canvas.glow(at, 40.0 * large, [255.0, 180.0, 90.0], left);
                        }
                    }
                }
                _ => {}
            }
        }
        self.film.events = events;
    }

    /// Each task force's and planet's health over it, as `healthBarsX`
    /// has it: red below a quarter, yellow below a half, else green. The
    /// frame is its empire's colour.
    fn bars(&self, canvas: &mut Canvas, lens: &Lens, scale: f32) {
        let mut seen = Vec::new();
        for (i, a) in self.film.actors.iter().enumerate() {
            let fighter = matches!(a.kind, ActorKind::Fighter { .. });
            if fighter || seen.contains(&a.piece) || !self.here(i) {
                continue;
            }
            seen.push(a.piece);
            let (at, _, health) = self.spot(a.piece);
            let up = match self.looks[i] {
                Look::Planet { radius, .. } => radius * self.zoom + 8.0,
                Look::Model { .. } => 22.0,
            };
            let spot = lens.spot(at);
            let (w, h) = (40.0 * scale, 5.0 * scale);
            let corner = [spot[0] - w / 2.0, spot[1] - up * scale - h];
            canvas.fill(corner, [w, h], self.colors[i]);
            let inner = [w - 2.0 * scale, h - 2.0 * scale];
            let corner = corner.map(|v| v + scale);
            canvas.fill(corner, inner, [10.0; 3]);
            let color = match health {
                h if h < 0.25 => [165.0, 0.0, 0.0],
                h if h < 0.5 => [165.0, 165.0, 0.0],
                _ => [0.0, 165.0, 0.0],
            };
            canvas.fill(corner, [inner[0] * health, inner[1]], color);
        }
    }

    fn picture(&mut self, assets: &mut Assets, name: &str) -> Option<&Image> {
        self.pictures
            .entry(name.to_owned())
            .or_insert_with(|| assets.picture_named(name))
            .as_ref()
    }

    /// A model's picture, kept for when it is wanted again.
    fn model(
        &mut self,
        assets: &mut Assets,
        file: String,
        object: String,
        turn: f32,
        scale: f32,
    ) -> Option<&Image> {
        let step = ((turn / TAU * TURNS as f32).round() as i32).rem_euclid(TURNS);
        let above = (self.above.to_degrees() / 2.0).round() as i32;
        let large = (scale * 200.0).round().max(1.0) as i32;
        if self.models.len() > 2_000 {
            self.models.clear();
        }
        let key = (file, object, step, above, large);
        if !self.models.contains_key(&key) {
            let image = assets.model_file(&key.0).and_then(|f| {
                let turn = step as f32 * 360.0 / TURNS as f32;
                crate::model::stand(f, &key.1, turn, above as f32 * 2.0, large as f32 / 200.0)
            });
            self.models.insert(key.clone(), image);
        }
        self.models.get(&key)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_sim::film::{Actor, Spot};

    /// A ship of each side closing in for ten seconds, and a planet. The
    /// second side's ship fires at two seconds (a made-up bolt, look 7,
    /// that a shield and the hull took) and is lost at eight.
    fn battle() -> View {
        let ship = |side: u8| Actor {
            side,
            piece: usize::from(side),
            party: Party::TaskForce(moo3_core::TaskForceId(u32::from(side))),
            kind: ActorKind::Ship {
                owner: EmpireId(u32::from(side) + 1),
                design: 0,
                ring: 0,
            },
        };
        let planet = Actor {
            side: 1,
            piece: 2,
            party: Party::Planet(0),
            kind: ActorKind::Planet {
                owner: EmpireId(2),
                index: 0,
            },
        };
        let frames = (0..=50i64)
            .map(|i| {
                let spot = |at, heading| Spot {
                    at,
                    heading,
                    health: 1000,
                };
                vec![
                    spot([0, i * 100 - 10_000], 0),
                    spot([0, 10_000 - i * 100], 4096),
                    spot([0, 12_000], 0),
                ]
            })
            .collect();
        let film = Film {
            actors: vec![ship(0), ship(1), planet],
            frames,
            events: vec![
                (
                    200,
                    Happening::Shot {
                        from: 1,
                        to: 0,
                        visual: 7,
                        struck: struck::SHIELD | struck::HULL,
                    },
                ),
                (800, Happening::Lost { who: 1 }),
            ],
            length: 1000,
        };
        let setups = [0, 1].map(|i| moo3_sim::EmpireSetup {
            name: format!("E{i}"),
            controller: moo3_sim::Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let config = moo3_sim::GalaxyConfig::default();
        let state = GameState::with_empires(5, &config, &setups);
        let record = BattleRecord {
            star: moo3_core::StarId(2),
            empires: [EmpireId(1), EmpireId(2)],
            ships: [1, 1],
            planets: [0, 1],
            hull: [10, 10],
            lost: [0, 1],
            retreated: [0, 0],
            winner: Some(EmpireId(1)),
            allies: Default::default(),
            film: Some(film),
        };
        match View::new(&state, &record, None) {
            Some(v) => v,
            None => unreachable!("the record has a film"),
        }
    }

    #[test]
    fn ships_move_between_frames_and_go_when_lost() {
        let mut v = battle();
        assert_eq!(v.sides(), [vec![EmpireId(1)], vec![EmpireId(2)]]);
        assert_eq!(v.place(0).0, [0.0, -10_000.0]);
        v.advance(0.1);
        // Halfway to the second frame.
        assert!((v.place(0).0[1] + 9_950.0).abs() < 0.1);
        assert_eq!(v.left(&[EmpireId(2)]), 1);
        v.advance(8.0);
        assert_eq!(v.left(&[EmpireId(2)]), 0);
        assert_eq!(v.left(&[EmpireId(1)]), 1);
        assert!(!v.finished());
        v.advance(20.0);
        assert!(v.finished());
    }

    /// A shot goes round its pictures; a hit shows its once; one picture
    /// goes by its base name.
    #[test]
    fn effects_pick_their_pictures() {
        assert_eq!(
            frame("Comet", 10, 15.0, 0.0, true).as_deref(),
            Some("Comet_01")
        );
        assert_eq!(
            frame("Comet", 10, 15.0, 0.7, true).as_deref(),
            Some("Comet_01")
        );
        assert_eq!(
            frame("Comet", 10, 15.0, 0.6, true).as_deref(),
            Some("Comet_10")
        );
        assert_eq!(
            frame("ExploC", 15, 15.0, 0.5, false).as_deref(),
            Some("ExploC_08")
        );
        assert_eq!(frame("ExploC", 15, 15.0, 1.0, false), None);
        assert_eq!(
            frame("EnergyBolt", 1, 0.0, 3.0, true).as_deref(),
            Some("EnergyBolt")
        );
        assert_eq!(frame("", 3, 15.0, 0.0, true), None);
    }

    #[test]
    fn the_battle_sounds_as_it_goes() {
        let v = battle();
        let bolt = WeaponEffect {
            id: 7,
            beam: false,
            texture: "Zap".into(),
            frames: 1,
            speed: 5000.0,
            duration: 0.0,
            attack_sound: "s_zap".into(),
            hit_sound: "h_zap".into(),
            hit_texture: "Boom".into(),
            hit_frames: 1,
            fps: 15.0,
            scale: 0.4,
            width: 0.0,
            scroll: 0.0,
            compression: 0.0,
            hit_fps: 15.0,
            hit_scale: 1.0,
        };
        let effects = [bolt];
        let me = Some(EmpireId(1));
        let heard = |from, to| v.sounds(from, to, &effects, me);
        assert!(heard(0.0, 1.9).is_empty());
        assert_eq!(heard(1.9, 2.0), ["s_zap"]);
        // A bolt lands a moment later: a shield took some, so one of the
        // shield sounds, and the hull was hit.
        let landed = heard(2.0, 2.4);
        assert_eq!(landed.len(), 2, "{landed:?}");
        assert!(landed[0].starts_with("ShieldHit"));
        assert_eq!(landed[1], "HullHit");
        assert_eq!(heard(7.9, 8.0), ["StackExplode"]);
        // Empire 1's side won.
        assert_eq!(heard(9.9, 10.0), ["win"]);
        assert_eq!(v.sounds(9.9, 10.0, &effects, Some(EmpireId(2))), ["loss"]);
        // A jump back, or a long one, sounds nothing old.
        assert!(heard(5.0, 1.0).is_empty());
        assert!(heard(0.0, 7.0).is_empty());
        // A look with no effect makes no shot sound.
        assert_eq!(v.sounds(1.9, 2.0, &[], me), Vec::<String>::new());
    }

    #[test]
    fn a_pause_holds_the_battle() {
        let mut v = battle();
        v.paused = true;
        v.advance(3.0);
        assert_eq!(v.time, 0.0);
        v.paused = false;
        v.advance(3.0);
        assert_eq!(v.time, 3.0);
        v.restart();
        assert_eq!(v.time, 0.0);
    }

    #[test]
    fn the_camera_shows_every_ship_and_moves_with_the_mouse() {
        let mut v = battle();
        let lens = |v: &View| Lens {
            middle: [400.0, 300.0],
            focus: v.focus,
            zoom: v.zoom,
            turn: v.turn,
            above: v.above,
        };
        for piece in 0..3 {
            let [x, y] = lens(&v).spot(v.spot(piece).0);
            assert!((0.0..800.0).contains(&x) && (0.0..600.0).contains(&y));
        }
        // What was under the mouse stays under it.
        let before = lens(&v).spot([0.0, 0.0]);
        v.pan([30.0, -20.0]);
        let after = lens(&v).spot([0.0, 0.0]);
        assert!((after[0] - before[0] - 30.0).abs() < 0.1);
        assert!((after[1] - before[1] + 20.0).abs() < 0.1);
        // Within the limits.
        v.zoom_by(1_000.0);
        v.orbit([0.0, 9_999.0]);
        assert_eq!((v.zoom, v.above), (ZOOM[1], ABOVE[1]));
    }

    #[test]
    fn a_click_finds_the_place_and_the_task_force_under_it() {
        let v = battle();
        let size = [800.0, 600.0];
        let lens = v.lens(size, 1.0);
        for at in [[0.0, 0.0], [1_000.0, -2_500.0]] {
            let back = v.ground_at(lens.spot(at), size, 1.0);
            assert!(apart(back, at) < 1.0, "{back:?}");
        }
        let on = |piece| v.piece_at(lens.spot(v.spot(piece).0), size, 1.0);
        assert_eq!([on(0), on(1), on(2)], [Some(0), Some(1), Some(2)]);
        assert_eq!(v.pieces_of(&[EmpireId(1)]), [0]);
        assert_eq!(
            v.party(1),
            Some(Party::TaskForce(moo3_core::TaskForceId(1)))
        );
        assert_eq!(v.side_of(2), Some(1));
        assert_eq!(v.moment(), Some(1));
    }

    #[test]
    fn wedges_point_ahead_and_pickets_stand_around() {
        assert_eq!(formation(1, 0, 1), [[0.0; 2]]);
        let wedge = formation(5, 0, 5);
        assert!(wedge[1..].iter().all(|p| p[0] < wedge[0][0]));
        assert_eq!(wedge[1][1], -wedge[2][1]);
        let ring = formation(4, 2, 9);
        assert!(ring.iter().all(|p| (p[0].hypot(p[1]) - 1950.0).abs() < 1.0));
    }
}
