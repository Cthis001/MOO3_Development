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
use moo3_sim::film::{struck, ActorKind, Film, Globe, Happening, Part, WingSpot, FRAME};
use moo3_sim::GameState;

use crate::assets::Assets;
use crate::battle_canvas::Canvas;
use crate::battle_controls::Controls;
use crate::image::Image;
use crate::model::Solid;
use crate::ranks::{self, Member};
use crate::volleys::{shown_until, Fired, Leaves};
use crate::wrecks::{self, Wreck};

/// The camera's limits (`0x52f470`) and where a battle starts it
/// (`0x52f270`, and `0x4d84a0` for the height): layout pixels a unit of
/// distance, and angles in radians.
const ZOOM: [f32; 2] = [0.025, 0.3];
const START_ZOOM: f32 = 0.12;
pub(crate) const ABOVE: [f32; 2] = [0.04 * PI, 0.5 * PI];
pub(crate) const START_ABOVE: f32 = 0.075 * PI;
const START_TURN: f32 = PI - PI / 3.0;

/// The grid on the ground (`0x5a9880`): a line every this far, out to the
/// edge of the battle.
const GRID: i32 = 3_400;
pub(crate) const EDGE: i32 = 68_000;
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
const MISSILES: f32 = 0.25;
const MODELS: f32 = 4.0;
/// The Guardian and the New Orions have sizes of their own: 0.3 for a ship
/// (`0x52ed4d`), 1.5 or 2 times that for a larger one of theirs, and 15
/// times for the Guardian (`0x5a9ca0`).
const THEIRS: f32 = 0.3;
const GUARDIAN: f32 = 15.0;
/// The families, by the race table's numbers, that have them.
const ORION_FAMILY: i64 = 19;
const GUARDIAN_FAMILY: i64 = 32;

/// The outline round a task force or planet (`0x537040`): a five-pointed
/// shape a quarter larger than this at its front and back points
/// (`0x536bc0`), or for a planet at every point (`0x536760`).
const OUTLINE: f32 = 1_100.0;
const WIDER: f32 = 1.25;
/// Its two colours, in 31sts, for the player's side, an enemy's and the
/// one picked, and how much brighter it is under the mouse.
const OWN_LINES: [[f32; 3]; 2] = [[3.0, 10.0, 3.0], [2.0, 6.0, 2.0]];
const ENEMY_LINES: [[f32; 3]; 2] = [[10.0, 3.0, 3.0], [6.0, 2.0, 4.0]];
const NOBODYS_LINES: [[f32; 3]; 2] = [[10.0; 3], [3.0; 3]];
const PICKED_LINES: [[f32; 3]; 2] = [[20.0, 20.0, 10.0], [7.0, 7.0, 2.0]];
const LIT: f32 = 10.0;
/// The box drawn to pick task forces, and to pick what to attack.
const BOX_LINES: [f32; 3] = [10.0, 18.0, 10.0];
const ATTACK_BOX_LINES: [f32; 3] = [18.0, 10.0, 10.0];

/// How long a battle's number shows, the wait before it does (`0x5ad140`),
/// how far it rises in layout pixels and its size in points.
const NUMBER: f32 = 7.0;
const NUMBER_WAIT: f32 = 1.25;
const NUMBER_RISE: f32 = 150.0;
pub const NUMBER_POINTS: f32 = 10.0;

/// The words at the end (`0x4d8af0`): their size in points when grown,
/// and how long that takes.
const RESULT_POINTS: f32 = 72.0;
/// Their colours: 15 and 20 of 31.
const WON: [u8; 3] = [0, 123, 0];
const BEATEN: [u8; 3] = [165, 0, 0];
const DRAWN: [u8; 3] = [165, 165, 0];
/// The size of the general retreat's words (`0x906088`).
const RETREAT_POINTS: f32 = 50.0;

/// The words at the end of a battle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ended {
    pub key: &'static str,
    pub english: &'static str,
    /// Whether a "!" follows.
    pub loud: bool,
    pub colour: [u8; 3],
    pub size: f32,
    /// How opaque they are now, 0 to 1.
    pub lit: f32,
}

/// How opaque words that pulse are, `age` seconds after they began
/// (`0x72db40`): the first step comes with the first drawing.
fn pulsing(age: f32) -> f32 {
    let steps = age.max(0.0) * 1000.0 / crate::main_screen::PULSE_STEP_MS as f32;
    crate::main_screen::pulse(steps as u128 + 1)
}

/// The most of a jump in time that is heard, in seconds.
const SOUNDS_BACK: f32 = 0.5;
/// Seconds from a battle's decision to the word for it, and to its closing
/// (`0x544d10`: half of `+0x40`, and all of it).
const WORD_AFTER: f32 = 5.0;
const CLOSES_AFTER: f32 = moo3_sim::battle::CLOSING as f32 / 100.0;
/// Seconds between the looks that set a force's fighters to In Bay, from the
/// battle's start (`0x544290`): 90, and the wait for its goal's next look, which
/// comes every 5 or so.
const BAYS_LOOK: f32 = 92.5;
/// Seconds a missile's hit is drawn for at most, and a ship that gets away
/// takes to fade. The port's own.
const AFTER: f32 = 4.0;
const FADE: f32 = 1.0;
/// Seconds between two frames of the film.
const EVERY: f32 = FRAME as f32 / 100.0;
/// How far to each side of its middle a wing of fighters reaches, as read in
/// the running original.
const WING: f32 = 200.0;
/// Seconds before it gets to its enemy that it opens out.
const OPENS: f32 = 1.0;

/// A bolt is drawn as if the camera were no farther than this
/// (`0x90c74c`), and a beam than this (`0x90c6d0`).
const BOLT_ZOOM: f32 = 0.2;
const BEAM_ZOOM: f32 = 0.5;
/// How bright weapons' pictures are at most (`0x90c688`).
const BRIGHT: f32 = 0.99;
/// A beam narrows and dims to this at its target, or dims to this when it
/// misses, and ends this far short of what a shield covers
/// (`0x90c75c`, `0x90c70c`, `0x90c744`).
const BEAM_END: f32 = 0.6;
const BEAM_MISS: f32 = 0.4;
const BEAM_SHORT: f32 = 30.0;
/// How far a shot that misses goes on, and over how much more of its way a
/// bolt then fades (`0x90c750`, `0x90c758`).
const PAST: f32 = 1_500.0;
const PAST_FADE: f32 = 500.0;
/// The longest any shot flies, in seconds: across the battle at the
/// slowest row's speed, with room.
const FLIGHT: f32 = 40.0;
/// Seconds between two pictures of a battle that plays, at most.
const LONG_PICTURE: f32 = 0.5;

/// The pictures of a hit: the base of their names, how many and how many
/// a second. A shield's (`0x539150`: it draws one of seven for its sound
/// and then always shows this one), the hull's (`0x539390`) and what armor
/// blocked of a missile (`0x5392d0`); a shot's armor hit is its row's.
const SHIELD_HIT: (&str, i64, f64) = ("ShieldHitC", 15, 20.0);
const HULL_HIT: (&str, i64, f64) = ("ExploB", 15, 20.0);
/// How deep the middle of the picture is and the most anything can be, in
/// the original's pixels, the larger the nearer (`0x5a8ee0`); and how much
/// nearer than its middle all of a planet's ball counts (`0x5ab040`).
const MIDDLE_DEPTH: f32 = 1_000.0;
const MOST_DEPTH: f32 = 8_000.0;
const BALL_DEPTH: f32 = 10.0;
/// A missile's trail at its newest: 20 of 31 grey.
const TRAIL: [f32; 3] = [20.0 * 255.0 / 31.0; 3];
const MISSILE_ARMOR_HIT: (&str, i64, f64) = ("ExploC", 15, 20.0);
/// The size of a hit's picture for each step of its target's class
/// (`0x90c768`): fighters are class 1 and ships 5 to 11 (`0x915d48`,
/// `0x46c410`), and an explosion is never drawn below its own size.
const HIT_STEP: f32 = 0.625;

/// On the Guardian a shield hit and an explosion are drawn this many times
/// their size (`0x52bad0`, `0x52c0a0`).
const GUARDIAN_HIT: f32 = 15.0;
const GUARDIAN_BLAST: f32 = 7.0;
/// The shock wave of a large ship's end: a quarter of a ring.
const WAVE: &str = "RWave01";
/// A dying ship is drawn in this much of a ship's light (0.35 both ways
/// against 0.45 and 0.55).
const DYING_LIGHT: f32 = 0.7;

/// How loud a battle's sound is (`0x538530`): in the middle of the
/// picture, at least, and how many layout pixels away from there it falls
/// to nothing.
const LOUD: f32 = 0.6;
const LEAST_LOUD: f32 = 0.3;
const HEARD: f32 = 500.0;
/// How many battle sounds play at once at most, in all and of one kind,
/// and the seconds between two of a kind.
const SOUNDS: usize = 15;
const OF_A_KIND: usize = 3;
const APART: f32 = 0.15;

/// What a battle's sound is of. Sounds of a kind keep out of each other's
/// way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A shot, by its weapon's look.
    Shot(u16),
    Shield,
    Armor,
    Hull,
    Explosion,
    /// The battle's end, which always plays.
    End,
}

/// A sound due in the battle.
#[derive(Debug, Clone, PartialEq)]
pub struct Noise {
    /// Its file's stem.
    pub name: String,
    pub kind: Kind,
    pub volume: f32,
    /// Seconds it takes to die away; none for one that plays out.
    pub fade: Option<f32>,
}

/// The battle's sounds still playing: when each began, by kind.
#[derive(Debug, Default)]
pub struct Crowd(BTreeMap<Kind, Vec<(f32, f32)>>);

impl Crowd {
    /// Whether a sound of `kind`, `length` seconds long, is let in at
    /// `now`.
    pub fn admits(&mut self, kind: Kind, length: f32, now: f32) -> bool {
        if kind == Kind::End {
            return true;
        }
        for v in self.0.values_mut() {
            // One that began later is from before a jump back.
            v.retain(|&(at, long)| at <= now && now - at <= long);
        }
        let all: usize = self.0.values().map(Vec::len).sum();
        let mine = self.0.entry(kind).or_default();
        let close = mine.last().is_some_and(|l| now - l.0 < APART);
        let room = all < SOUNDS && mine.len() < OF_A_KIND && !close;
        if room {
            mine.push((now, length));
        }
        room
    }
}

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

/// A ship lost in the battle, where it was and the way it was going.
struct Lost {
    who: usize,
    wreck: Wreck,
    at: [f32; 2],
    heading: f32,
    /// Units a second.
    speed: f32,
    /// The file of its pieces and their size.
    debris: (&'static str, f32),
}

impl Lost {
    /// Where the ship is, or was as it broke up.
    fn place(&self, age: f32) -> [f32; 2] {
        let far = self.speed * age.min(self.wreck.life);
        let (s, c) = self.heading.sin_cos();
        [self.at[0] - s * far, self.at[1] + c * far]
    }
}

/// A model's picture: its file and object, and steps of its turn, of the
/// camera's height and of its size.
type Pose = (String, String, i32, i32, i32);

/// The most an orbital's box says of its speed (`0x523300`).
const ORBITAL_SPEED: i64 = 150;

/// What a task force's box in the panel says ([`View::facts`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts {
    pub damage: i64,
    pub range: i64,
    pub volleys: u32,
    pub fighters: u8,
    pub speed: i64,
}

/// A wing's first frame, and its place and how far it is open in each.
type Track = (usize, Vec<(WingSpot, f32)>);

/// The battle on the screen.
pub struct View {
    film: Film,
    star: StarId,
    empires: [EmpireId; 2],
    /// The main empire of the side left alone at the end, if one was.
    winner: Option<EmpireId>,
    /// The pieces picked, in the order they were, and an order waiting for
    /// its place or enemy.
    pub selected: Vec<usize>,
    pub aim: Option<Aim>,
    pub controls: Controls,
    looks: Vec<Look>,
    /// What the film's planet and moons look like.
    globes: Vec<Look>,
    colors: Vec<[f32; 3]>,
    /// How large a hit on each actor is drawn.
    hits: Vec<f32>,
    lost: Vec<Lost>,
    /// The options' space combat detail, 0 to 2 (`0x97a06c`).
    effects: u8,
    /// The file of the missiles each actor sends.
    missiles: Vec<String>,
    /// What is heard now.
    pub crowd: Crowd,
    /// Where each ship is and its heading, a place each [`EVERY`] seconds.
    ways: BTreeMap<usize, Vec<([f32; 2], f32)>>,
    /// When each actor is gone by the rules, and whether it got away.
    ends: Vec<Option<(f32, bool)>>,
    /// When it leaves the picture: a lost one as the shot that ended it is
    /// shown.
    leaves: Leaves,
    /// When the last wreck of a task force that is lost is gone.
    cleared: BTreeMap<usize, f32>,
    /// The shots that are shown, by when they go off.
    shots: Vec<Fired>,
    /// Since when those are seen that went off between two pictures.
    begun: BTreeMap<usize, f32>,
    /// The time of the last picture drawn.
    drawn: f32,
    /// Since when each fighter makes for which piece, in order.
    flights: BTreeMap<usize, Vec<(f32, usize)>>,
    /// The ways wings flew, by what launched them and when: the first frame
    /// they are in, and how far they have opened out in each from 0 to 1.
    tracks: BTreeMap<(usize, i64), Track>,
    /// Seconds into the battle.
    pub time: f32,
    pub paused: bool,
    /// No health bars, whatever is chosen: in a network game someone who only
    /// watches a battle sees none (`0x4d85b0`).
    pub no_bars: bool,
    pub(crate) focus: [f32; 2],
    pub(crate) zoom: f32,
    pub(crate) above: f32,
    pub(crate) turn: f32,
    /// Who watches, whose task forces the camera starts over.
    me: Option<EmpireId>,
    /// The battle's clock in seconds, counted down in the corner; none
    /// without a limit.
    clock: Option<u32>,
    /// What the mouse is over.
    pub hover: Option<usize>,
    /// The task force whose lines the panel's box shows.
    pub detail: Option<usize>,
    /// When the general retreat was last called, in seconds.
    called: Option<f32>,
    /// The turn is being played again with an order: the battle holds its
    /// moment until the new outcome takes this one's place.
    pub held: bool,
    /// Seconds held since the general retreat, in which its words pulse on.
    held_for: f32,
    models: BTreeMap<Pose, Option<Solid>>,
    pictures: BTreeMap<String, Option<Image>>,
}

/// A shield's sound: the original draws one of 0 to 7 (7 is A again).
fn shield_sound(t: f32, by: usize) -> String {
    let pick = ((t * 100.0) as usize + by) % 8 % 7;
    format!("ShieldHit{}", char::from(b'A' + pick as u8))
}

/// The empire an actor belongs to: a fighter's is its carrier's.
fn owner(film: &Film, i: usize) -> EmpireId {
    match film.actors.get(i).map(|a| a.kind) {
        Some(ActorKind::Ship { owner, .. } | ActorKind::Planet { owner, .. }) => owner,
        Some(ActorKind::Fighter { from, .. }) if from < i => self::owner(film, from),
        _ => EmpireId(0),
    }
}

/// The race family an empire's ships are drawn from.
pub(crate) fn family(state: &GameState, owner: EmpireId) -> i64 {
    if owner == moo3_sim::guardian::GUARDIAN {
        return GUARDIAN_FAMILY;
    }
    let race = state.empire(owner).map_or(0, |e| e.race);
    let races = state.races.as_ref();
    races
        .and_then(|r| r.race_for(owner, race))
        .map_or(0, |i| i.race.species)
}

/// A ship's class (`0x915d48`, `0x46c410`): 5 to 11 by its hull.
fn class(state: &GameState, kind: ActorKind) -> u8 {
    match kind {
        ActorKind::Ship { owner, .. } if family(state, owner) == GUARDIAN_FAMILY => {
            wrecks::GUARDIAN
        }
        ActorKind::Ship { owner, design, .. } => {
            let size = state.design(owner, design).map_or(1, |d| d.hull_size);
            wrecks::SHIP + ((size - 1).max(0) / 2).min(6) as u8
        }
        ActorKind::Fighter { .. } => 1,
        ActorKind::Planet { .. } => 11,
    }
}

/// The way a planet's or moon's outline points: back, as in QA's pictures of
/// Pinell IV and its moon in the original.
const PLANETS_HEADING: f32 = PI;

/// The part of a line, from the middle of a ball on the ground, that is
/// `before` the ball as the camera sees it, or behind.
fn half(lens: &Lens, [a, b]: [[f32; 2]; 2], before: bool) -> Option<[[f32; 2]; 2]> {
    let away = [a, b].map(|p| lens.seen(p)[1]);
    let kept = away.map(|v| (v < 0.0) == before);
    let cut = || between(a, b, away[0] / (away[0] - away[1]));
    match kept {
        [true, true] => Some([a, b]),
        [true, false] => Some([a, cut()]),
        [false, true] => Some([cut(), b]),
        [false, false] => None,
    }
}

/// How far from a planet's middle its outline is: 8 for each of the 5 its
/// ball's radius has, and 50 more (`0x537040`).
fn round_planet(radius: f32) -> f32 {
    radius * 8.0 / 5.0 + 50.0
}

/// How large a family's pieces are drawn (`0x5abac0`).
fn debris_scale(family: i64) -> f32 {
    match family {
        1 | 2 | 3 | 7 => 8.0,
        GUARDIAN_FAMILY => 15.0,
        _ => 4.0,
    }
}

/// What a planet or moon looks like, by its body and which of its climate's
/// pictures it has. Its ball is 10 across for each of its size's 17 points
/// (`0x5ab040`, `0x46b480`).
fn ball(of: Option<(&moo3_sim::system::Body, usize)>, planets: Option<&PlanetPictures>) -> Look {
    let picture = of.and_then(|(body, variant)| {
        if body.destroyed {
            return Some("PIANSSFire3");
        }
        let climate = match body.terraformed {
            Some(t) => t.map(|v| v.round()),
            None => [
                i64::from(body.temperature_index),
                i64::from(body.atmosphere),
            ],
        };
        let kept = body.look.as_ref().map(|l| l.pictures[0].as_str());
        planets?.pick(climate, variant, kept)
    });
    Look::Planet {
        picture: picture.map(str::to_owned),
        radius: 5.0 * 17.0 * of.map_or(5.0, |(body, _)| f32::from(body.size)),
    }
}

/// What the planet a battle is at and its moons look like.
fn globes(
    state: &GameState,
    b: &BattleRecord,
    film: &Film,
    planets: Option<&PlanetPictures>,
) -> Vec<Look> {
    let system = state.galaxy.systems.get(b.star.0 as usize);
    let system = system.and_then(|s| s.as_ref());
    let look = |g: &Globe| {
        let p = system.and_then(|s| s.planets.get(g.planet));
        let body = p.and_then(|p| {
            let variant = usize::from(p.variant);
            match g.moon {
                Some(n) => p.moons.get(n).map(|m| (m, variant + 1 + n)),
                None => Some((&p.body, variant)),
            }
        });
        ball(body, planets)
    };
    film.globes.iter().map(look).collect()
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
    let look = |(i, kind): (usize, ActorKind)| match kind {
        ActorKind::Ship { owner, .. } => {
            let family = family(state, owner);
            let size = usize::from(class(state, kind).saturating_sub(wrecks::SHIP));
            let (object, scale) = match (family, size) {
                (GUARDIAN_FAMILY, _) => ("guard".into(), THEIRS * GUARDIAN),
                (ORION_FAMILY, 0 | 1) => ("shp0".into(), THEIRS * MODELS),
                (ORION_FAMILY, _) => ("shp1".into(), THEIRS * 1.5 * MODELS),
                _ => {
                    let scales = usize::try_from(family)
                        .ok()
                        .and_then(|f| SHIP_SCALE.get(f))
                        .unwrap_or(&SHIP_SCALE[0]);
                    let object = moo3_data::model::ship_object(size * 2);
                    (object, scales[size.min(6)] * SHIPS * MODELS)
                }
            };
            Look::Model {
                file: moo3_data::model::battle_files(family).0,
                object,
                scale,
            }
        }
        ActorKind::Fighter { .. } => {
            let family = family(state, owner(film, i));
            let (object, scale) = match family {
                ORION_FAMILY => ("fit1", 0.1 * 2.0),
                _ => ("fit01", FIGHTERS * MODELS),
            };
            Look::Model {
                file: moo3_data::model::battle_files(family).0,
                object: object.into(),
                scale,
            }
        }
        ActorKind::Planet { index, .. } => {
            let p = system.and_then(|s| s.planets.get(index));
            ball(p.map(|p| (&p.body, usize::from(p.variant))), planets)
        }
    };
    let kinds = film.actors.iter().map(|a| a.kind);
    kinds.enumerate().map(look).collect()
}

/// How large a hit on this is drawn, against its picture
/// ([`HIT_STEP`]). A planet's class is not traced: the port draws its hits
/// as the largest ship's.
fn hit_size(state: &GameState, kind: ActorKind) -> f32 {
    match class(state, kind) {
        wrecks::GUARDIAN => GUARDIAN_HIT,
        class => f32::from(class) * HIT_STEP,
    }
}

/// How large an explosion is where a hit is drawn so large.
fn blast_size(hit: f32) -> f32 {
    if hit == GUARDIAN_HIT {
        GUARDIAN_BLAST
    } else {
        hit.max(1.0)
    }
}

/// The angle that turns a picture's top to point along `way` on the
/// screen.
fn heads(way: [f32; 2]) -> f32 {
    way[1].atan2(way[0]) + PI / 2.0
}

/// A health bar's colour.
pub fn health_colour(health: f32) -> [f32; 3] {
    match health {
        h if h < 0.25 => [165.0, 0.0, 0.0],
        h if h < 0.5 => [165.0, 165.0, 0.0],
        _ => [0.0, 165.0, 0.0],
    }
}

pub(crate) fn apart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// From `a` toward `b`, all the way at 1.
fn between(a: [f32; 2], b: [f32; 2], k: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}

/// The light of a hit or an explosion at a place on the field.
#[derive(Debug, Clone, PartialEq)]
struct Glare {
    name: String,
    at: [f32; 2],
    /// How many times its picture's size, at a zoom of 1.
    size: f32,
    /// A shield's is turned toward the shooter.
    angle: Option<f32>,
}

impl Glare {
    /// An explosion on what takes hits of `hit` size.
    fn blast(name: String, at: [f32; 2], hit: f32) -> Glare {
        Glare {
            name,
            at,
            size: blast_size(hit),
            angle: None,
        }
    }
}

/// What is drawn on the field, one after the other.
#[derive(Debug, PartialEq)]
enum Drawn {
    /// By its place in the film.
    Actor(usize),
    /// A planet or moon with no part in the battle, by its place in the film.
    Still(usize),
    Glare(Glare),
    Missile(Missile),
}

/// A missile on its way and the trail behind it.
#[derive(Debug, Clone, PartialEq)]
struct Missile {
    from: usize,
    /// The way it flies on the ground.
    way: [f32; 2],
    at: [f32; 2],
    /// Where it was, the newest first, and how bright the trail is there.
    trail: Vec<([f32; 2], f32)>,
}

/// The ground as the camera sees it, in window pixels.
pub(crate) struct Lens {
    middle: [f32; 2],
    focus: [f32; 2],
    /// Pixels a unit.
    pub(crate) zoom: f32,
    /// Window pixels for one of the original's.
    scale: f32,
    turn: f32,
    above: f32,
}

impl Lens {
    /// How far past the middle of the picture a place is from the viewer, in
    /// the original's pixels.
    fn past(&self, at: [f32; 2]) -> f32 {
        let away = self.seen([at[0] - self.focus[0], at[1] - self.focus[1]])[1];
        away * self.above.cos() * self.zoom / self.scale
    }

    /// How deep a place is drawn, the larger the nearer (`0x5a8ee0`).
    fn depth(&self, at: [f32; 2]) -> f32 {
        (MIDDLE_DEPTH - self.past(at)).clamp(0.0, MOST_DEPTH)
    }

    /// A direction on the ground as seen: right, and away from the viewer.
    fn seen(&self, v: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.turn.sin_cos();
        [v[0] * c + v[1] * s, v[1] * c - v[0] * s]
    }

    pub(crate) fn spot(&self, at: [f32; 2]) -> [f32; 2] {
        let [right, away] = self.seen([at[0] - self.focus[0], at[1] - self.focus[1]]);
        [
            self.middle[0] + right * self.zoom,
            self.middle[1] - away * self.above.sin() * self.zoom,
        ]
    }
}

/// How far a battle goes on when `passed` has gone by since it last did.
///
/// All of it, however few pictures the computer draws: the original's clock
/// for a battle's rules has no limit (`0x76c140`), and over the network the
/// host's does not wait either. In a game played alone (not `shared`) a gap
/// no drawing takes, a computer that slept, passes the battle by; that is
/// the port's own, as its pause is.
pub fn goes_on(passed: std::time::Duration, shared: bool) -> f32 {
    const SLEPT: std::time::Duration = std::time::Duration::from_secs(10);
    if !shared && passed > SLEPT {
        return 0.0;
    }
    passed.as_secs_f32()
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
        let globes = globes(state, b, &film, planets);
        let colors = (0..count)
            .map(|i| {
                let c = crate::scene::empire_color(state, owner(&film, i));
                [c[0], c[1], c[2]].map(|v| v * 255.0)
            })
            .collect();
        let hits = film.actors.iter().map(|a| hit_size(state, a.kind));
        let hits = hits.collect();
        let missiles = (0..count)
            .map(|i| moo3_data::model::battle_files(family(state, owner(&film, i))).0)
            .collect();
        let mut ends: Vec<Option<(f32, bool)>> = vec![None; count];
        for &(t, what) in &film.events {
            let t = t as f32 / 100.0;
            let (who, away) = match what {
                Happening::Lost { who } => (who, false),
                Happening::Away { who } => (who, true),
                _ => continue,
            };
            if let Some(e) = ends.get_mut(who) {
                e.get_or_insert((t, away));
            }
        }
        let (shots, leaves) = shown_until(&film, &ends);
        let mut flights: BTreeMap<usize, Vec<(f32, usize)>> = BTreeMap::new();
        for f in &film.flights {
            let leg = (f.since as f32 / 100.0, f.to);
            flights.entry(f.who).or_default().push(leg);
        }
        let tracks = film.tracks.iter().map(|w| {
            let mut open = 0.0f32;
            let keeps = (-FRAME as f32 / 100.0).exp();
            let spots = w.spots.iter().map(|&s| {
                open = if s.near {
                    1.0 - (1.0 - open) * keeps
                } else {
                    open * keeps
                };
                (s, open)
            });
            ((w.piece, w.launched), (w.first, spots.collect()))
        });
        let tracks = tracks.collect();
        let mut view = View {
            film,
            star: b.star,
            empires: b.empires,
            winner: b.winner,
            selected: Vec::new(),
            aim: None,
            controls: Controls::default(),
            looks,
            globes,
            colors,
            hits,
            lost: Vec::new(),
            effects: 2,
            missiles,
            crowd: Crowd::default(),
            ways: BTreeMap::new(),
            ends,
            leaves,
            cleared: BTreeMap::new(),
            shots,
            begun: BTreeMap::new(),
            drawn: 0.0,
            flights,
            tracks,
            time: 0.0,
            paused: false,
            no_bars: false,
            focus: [0.0; 2],
            zoom: START_ZOOM,
            above: START_ABOVE,
            turn: START_TURN,
            me: None,
            clock: None,
            hover: None,
            detail: None,
            called: None,
            held: false,
            held_for: 0.0,
            models: BTreeMap::new(),
            pictures: BTreeMap::new(),
        };
        view.ways = view.flown(state);
        view.cleared = view.clears(state);
        view.lost = view.losses(state);
        view.start_camera();
        Some(view)
    }

    /// The class of an actor, and what makes the dice of its end its own.
    fn dying(&self, state: &GameState, who: usize, since: f32) -> (u8, u64) {
        let kind = self.film.actors.get(who).map(|a| a.kind);
        let by = (who as u64) << 32 | u64::from((since * 100.0) as u32);
        (kind.map_or(1, |k| class(state, k)), by)
    }

    /// When a ship is lost, and when its wreck is gone: once its last
    /// explosion is over, and that of the last shot still fired at it
    /// (`0x533050`).
    fn wrecked(&self, state: &GameState, who: usize) -> Option<(f32, f32)> {
        let (_, pictures, a_second) = HULL_HIT;
        let burning = pictures as f32 / a_second as f32;
        let (since, _) = self.leaves[who].filter(|e| !e.1)?;
        let (class, by) = self.dying(state, who, since);
        let life = Wreck::new(class, since, by, self.effects).life;
        let shots = self.shots.iter().filter(|f| f.to == who).map(|f| f.at);
        Some((since, shots.fold(since + life, f32::max) + burning))
    }

    /// When the last wreck of each task force nobody is left of is gone.
    fn clears(&self, state: &GameState) -> BTreeMap<usize, f32> {
        let mut out: BTreeMap<usize, Option<f32>> = BTreeMap::new();
        for (i, a) in self.film.actors.iter().enumerate() {
            if !matches!(a.kind, ActorKind::Ship { .. }) {
                continue;
            }
            let gone = self.wrecked(state, i).map(|w| w.1);
            let last = out.entry(a.piece).or_insert(Some(0.0));
            *last = last.zip(gone).map(|(a, b)| a.max(b));
        }
        out.into_iter().filter_map(|(p, t)| Some((p, t?))).collect()
    }

    /// The task forces lost, with wrecks still there: each one's first actor.
    /// Their outlines stay as long (`0x537040` goes through all of `+0x174`).
    fn burning(&self) -> Vec<usize> {
        let still = self.cleared.iter().filter(|&(_, &t)| self.time < t);
        let first = still.filter_map(|(&p, _)| self.first(p));
        first
            .filter(|&i| !self.stands(self.film.actors[i].piece) && self.sees(i))
            .collect()
    }

    /// The way each ship flies, a place for each frame of the film and on
    /// until the picture ends.
    fn flown(&self, state: &GameState) -> BTreeMap<usize, Vec<([f32; 2], f32)>> {
        let mut forces: BTreeMap<usize, Vec<(usize, Member)>> = BTreeMap::new();
        for (i, a) in self.film.actors.iter().enumerate() {
            let ActorKind::Ship { ring, .. } = a.kind else {
                continue;
            };
            let lost = self.wrecked(state, i);
            let ring = usize::from(ring.min(2));
            let member = Member { ring, lost };
            forces.entry(a.piece).or_default().push((i, member));
        }
        let until = self.length() + AFTER;
        let mut out = BTreeMap::new();
        for (piece, ships) in forces {
            let members: Vec<Member> = ships.iter().map(|s| s.1).collect();
            let middle = |t: f32| {
                let (at, heading, _) = self.spot_at(piece, t);
                (at, heading)
            };
            for ((i, m), places) in ships.iter().zip(ranks::places(&members)) {
                let until = m.lost.map_or(until, |l| l.1);
                out.insert(*i, ranks::flown(&places, EVERY, until, middle));
            }
        }
        out
    }

    /// The ships and fighters that are lost, and how each goes.
    fn losses(&self, state: &GameState) -> Vec<Lost> {
        let leaves = self.leaves.iter().enumerate();
        let lost = leaves.filter_map(|(i, e)| e.filter(|e| !e.1).map(|e| (i, e.0)));
        lost.filter_map(|(who, since)| {
            let kind = self.film.actors.get(who)?.kind;
            if matches!(kind, ActorKind::Planet { .. }) {
                return None;
            }
            let (at, heading) = self.place_at(who, since);
            // It drifts on as fast as its task force went (`0x52cbc0`).
            let before = (since - EVERY).max(0.0);
            let middle = |t: f32| match kind {
                ActorKind::Ship { .. } => self.spot_at(self.film.actors[who].piece, t).0,
                _ => self.place_at(who, t).0,
            };
            let moved = apart(middle(before), middle(since));
            let family = family(state, owner(&self.film, who));
            let (class, by) = self.dying(state, who, since);
            Some(Lost {
                who,
                wreck: Wreck::new(class, since, by, self.effects),
                at,
                heading,
                speed: moved / (since - before).max(0.01),
                debris: (
                    moo3_data::model::battle_files(family).1,
                    debris_scale(family),
                ),
            })
        })
        .collect()
    }

    /// The battle as `me` sees it, with the game's combat timer in
    /// minutes.
    pub fn seen_by(mut self, me: Option<EmpireId>, minutes: Option<u32>) -> View {
        self.me = me;
        self.clock = minutes.map(|m| m * 60);
        self.start_camera();
        self
    }

    /// The battle with the options' space combat detail, 0 to 2.
    pub fn detailed(mut self, state: &GameState, effects: u8) -> View {
        self.effects = effects.min(2);
        self.lost = self.losses(state);
        self
    }

    /// The trail of a missile launched at `t` (`tSCD_ShipTrail`,
    /// `0x529b30`): the seconds ago it was at each of its points, the
    /// newest first, and how bright the line to it is. It keeps a point
    /// every so often, each for a while.
    fn trail(&self, t: f32) -> Vec<(f32, f32)> {
        let (life, every) = match self.effects {
            0 => (0.5, 0.1),
            1 => (0.75, 0.07),
            _ => (1.0, 0.05),
        };
        let age = self.time - t;
        let last = (age / every).floor() as i32;
        let points = (0..=last).rev().map(|k| age - k as f32 * every);
        points
            .take_while(|&ago| ago < life)
            .map(|ago| (ago, 1.0 - ago / life))
            .collect()
    }

    /// How far round the planets are: they turn only at the highest detail,
    /// once in 200 seconds (`0x528f91`, `0x46b9fc`), and 20 times slower with
    /// no `owner`.
    fn planets_turned(&self, owner: bool) -> f32 {
        let turn = if owner { 0.005 } else { 0.000_25 };
        match self.effects {
            0 | 1 => turn,
            _ => turn + self.time * turn,
        }
    }

    /// The planet the battle is at and its moons, by their places in the
    /// film, but for a planet still in the fight, which is an actor.
    fn still(&self) -> Vec<usize> {
        let fights = |g: &Globe| {
            g.moon.is_none()
                && self.film.actors.iter().enumerate().any(|(i, a)| {
                    matches!(a.kind, ActorKind::Planet { index, .. } if index == g.planet)
                        && self.here(i)
                })
        };
        let globes = self.film.globes.iter().enumerate();
        globes.filter(|(_, g)| !fights(g)).map(|(k, _)| k).collect()
    }

    /// The camera as a battle starts it (`0x4d84a0`): over the middle of
    /// the task forces of the player's side.
    fn start_camera(&mut self) {
        let mut pieces = self.ours();
        if pieces.is_empty() {
            // Only planets, or someone else's battle.
            let side = self.my_side();
            let actors = self.film.actors.iter();
            let own = actors.filter(|a| side == Some(a.side) || self.me.is_none());
            pieces = own.map(|a| a.piece).collect();
            pieces.sort_unstable();
            pieces.dedup();
        }
        self.focus = self.middle(&pieces);
        self.zoom = START_ZOOM;
        self.above = START_ABOVE;
        self.turn = START_TURN;
    }

    /// The middle of where some pieces are.
    pub(crate) fn middle(&self, pieces: &[usize]) -> [f32; 2] {
        let n = pieces.len().max(1) as f32;
        let all = pieces.iter().map(|&p| self.spot(p).0);
        let sum = all.fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
        sum.map(|v| v / n)
    }

    /// The seconds left on the battle's clock.
    pub fn time_left(&self) -> Option<u32> {
        let gone = self.time.min(self.length()) as u32;
        self.clock.map(|c| c.saturating_sub(gone))
    }

    /// How opaque the countdown is: it pulses from `hurry` seconds left on,
    /// and is steady again at 0 (`0x4d9f00`).
    pub fn countdown_lit(&self, hurry: u32) -> f32 {
        match (self.clock, self.time_left()) {
            (Some(clock), Some(left)) if left > 0 && left <= hurry => {
                pulsing(self.time - clock.saturating_sub(hurry) as f32)
            }
            _ => 1.0,
        }
    }

    /// How the battle ended for the player, once it is over: the words'
    /// tag and English, whether they end in a "!", their colour, and their
    /// size in points, which grows in a quarter of a second (`0x4d8af0`).
    /// They are steady: `0x544d10` turns the pulse off.
    pub fn result(&self) -> Option<Ended> {
        let age = self.time - self.word_at()?;
        if age <= 0.0 {
            return None;
        }
        let (key, english, loud, colour) = match self.outcome(self.me) {
            Some(true) => ("SCHVICTR", "VICTORY", true, WON),
            Some(false) => ("SCHDFEAT", "DEFEAT", true, BEATEN),
            None if self.time_left() == Some(0) => ("SPBTIMEO", "DRAW /pTIME OUT", false, DRAWN),
            None => ("SCHDRAW", "DRAW", false, DRAWN),
        };
        let left = (1.0 - age * 2.0).max(0.01);
        let size = (RESULT_POINTS / left - RESULT_POINTS).clamp(1.0, RESULT_POINTS);
        Some(Ended {
            key,
            english,
            loud,
            colour,
            size,
            lit: 1.0,
        })
    }

    /// The general retreat (`0x4d7550`): the task forces of `me`'s side,
    /// their allies' too, that are there and not on their way out yet, which
    /// are picked too. With any, its words show. Nothing once the battle is
    /// decided. With `alone` only `me`'s own: over the network, an ally may
    /// lead the side while `me` just watches.
    pub fn call_off(&mut self, me: EmpireId, alone: bool) -> Vec<usize> {
        if self.moment().is_none() {
            return Vec::new();
        }
        let mut going = match alone {
            true => self.pieces_of(&[me]),
            false => self.on_side_of(me),
        };
        going.retain(|&p| matches!(self.party(p), Some(Party::TaskForce(_))) && !self.leaving(p));
        for &p in &going {
            if !self.selected.contains(&p) {
                self.selected.push(p);
            }
        }
        if !going.is_empty() {
            self.called = Some(self.time);
            self.held_for = 0.0;
        }
        going
    }

    /// Whether a piece has begun to get away: it is away that much later.
    fn leaving(&self, piece: usize) -> bool {
        let takes = moo3_sim::battle::RETREAT_DELAY as f32 / 100.0;
        let actors = self.film.actors.iter().zip(&self.ends);
        let mut ends = actors.filter(|(a, _)| a.piece == piece).map(|(_, e)| e);
        ends.any(|e| e.is_some_and(|(t, away)| away && t - takes <= self.time))
    }

    /// The general retreat's words, which pulse until the first task force
    /// after it is away (`0x546290`) or the battle's end has its own.
    pub fn retreat_words(&self) -> Option<Ended> {
        let called = self.called?;
        let gone = |&(t, away): &(f32, bool)| away && t > called && t <= self.time;
        let over = self.moment().is_none() || self.ends.iter().flatten().any(gone);
        (!over).then(|| Ended {
            key: "SPBGRETR",
            english: "GENERAL RETREAT",
            loud: true,
            colour: BEATEN,
            size: RETREAT_POINTS,
            lit: pulsing(self.time - called + self.held_for),
        })
    }

    /// Whether `me`'s side won; none for a draw.
    fn outcome(&self, me: Option<EmpireId>) -> Option<bool> {
        let (winner, me) = (self.winner?, me?);
        let sides = self.sides();
        Some(sides.iter().any(|s| s.contains(&winner) && s.contains(&me)))
    }

    /// The numbers over the battle now (`0x5ab930`): the words, the middle
    /// of their top in window pixels, their colour and how opaque they
    /// are. Red is off the hull, yellow the armor, blue the shield.
    pub fn numbers(&self, size: [f32; 2], scale: f32) -> Vec<(String, [f32; 2], [u8; 3], f32)> {
        let lens = self.lens(size, scale);
        let from = self.time - NUMBER_WAIT - NUMBER;
        let time = |e: &(i64, Happening)| e.0 as f32 / 100.0;
        let first = self.film.events.partition_point(|e| time(e) < from);
        let mut out = Vec::new();
        for e in &self.film.events[first..] {
            let age = (self.time - time(e) - NUMBER_WAIT) / NUMBER;
            if age < 0.0 {
                break;
            }
            let (_, Happening::Hurt { who, from, by }) = *e else {
                continue;
            };
            let Some(a) = self.film.actors.get(who) else {
                continue;
            };
            // It takes `age / 30` off every frame past a quarter; at
            // thirty frames a second that is this.
            let faded = (age * age - 0.0625).max(0.0) * NUMBER / 2.0;
            if faded >= 1.0 || matches!(a.kind, ActorKind::Fighter { .. }) {
                continue;
            }
            let spot = lens.spot(self.spot_at(a.piece, time(e)).0);
            let colour = match from {
                Part::Hull => [255, 0, 0],
                Part::Armor => [255, 255, 0],
                Part::Shield => [0, 0, 255],
            };
            let at = [spot[0], spot[1] - NUMBER_RISE * age * scale];
            out.push((format!("-{by}"), at, colour, 1.0 - faded));
        }
        out
    }

    /// A piece's lines for the panel's box (`0x4d6650`): the damage a second
    /// it is thought to do and the furthest it shoots, as last estimated, the
    /// missile volleys left, whether its fighters are in their bays (1), out
    /// (2) or it has none (0), and its speed. That and whether it has fighters
    /// are as it came (`0x520000`), whatever it has lost since.
    pub fn facts(&self, state: &GameState, piece: usize) -> Facts {
        let mut f = Facts::default();
        let now = self.time * 100.0;
        if let Some(e) = self.film.estimate_of(piece, now as i64) {
            (f.damage, f.range) = (e.damage, e.range);
        }
        let mut volleys = self.film.volleys.iter().rev();
        let last = volleys.find(|v| v.1 == piece && v.0 as f32 <= now);
        f.volleys = last.map_or(0, |v| v.2);
        for a in &self.film.actors {
            if a.piece != piece {
                continue;
            }
            let (owner, design) = match a.kind {
                ActorKind::Ship { owner, design, .. } => (owner, design),
                ActorKind::Fighter { .. } => continue,
                ActorKind::Planet { index, .. } => {
                    f.fighters = f.fighters.max(u8::from(self.bases(index)[2] > 0));
                    continue;
                }
            };
            let Some(d) = state.design(owner, design) else {
                continue;
            };
            if !d.combat.bays.is_empty() {
                f.fighters = f.fighters.max(1);
            }
            let mut speed = d.combat.speed.round();
            if d.kind == moo3_sim::fleet::HullKind::Orbital {
                speed = speed.min(ORBITAL_SPEED);
            }
            f.speed = if f.speed == 0 {
                speed
            } else {
                f.speed.min(speed)
            };
        }
        if f.fighters > 0 && self.fueling(piece) {
            f.fighters = 2;
        }
        f
    }

    /// Whether a piece's box says its fighters are fueling: from a launch
    /// (`0x46fe40`) until the next look that sets them all to In Bay, however
    /// many are out or lost.
    fn fueling(&self, piece: usize) -> bool {
        let looked = (self.time / BAYS_LOOK).floor() * BAYS_LOOK;
        self.film.actors.iter().any(|a| {
            let ActorKind::Fighter { at, .. } = a.kind else {
                return false;
            };
            let at = at as f32 / 100.0;
            a.piece == piece && at >= looked && at <= self.time
        })
    }

    /// The missile, beam and fighter bases a planet came with, by its place
    /// in the system's list. The game itself is past the battle already, and
    /// a beaten planet has lost them there; the original's box keeps them.
    pub fn bases(&self, planet: usize) -> [i64; 3] {
        let of = self.film.bases.iter().find(|b| b.0 == planet);
        of.map_or([0; 3], |b| b.1)
    }

    /// The piece whose figures the panel's box shows: the one whose picture
    /// was clicked, or the only one picked (`0x4d725a`).
    pub fn detailed_piece(&self) -> Option<usize> {
        let picked = self.picked();
        match picked[..] {
            [one] => Some(one),
            _ => self.detail.filter(|d| picked.contains(d)),
        }
    }

    pub fn star(&self) -> StarId {
        self.star
    }

    /// Whether `b` is the battle shown, maybe as it now turns out.
    pub fn is_battle(&self, b: &BattleRecord) -> bool {
        (b.star, b.empires) == (self.star, self.empires)
    }

    /// The moment now, in hundredths of a second, until the battle is
    /// decided: orders and keys do nothing after (`0x533380`).
    pub fn moment(&self) -> Option<u32> {
        let t = (self.time * 100.0).round() as i64;
        let on = t < self.film.decided.unwrap_or(self.film.length);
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

    /// The side `me` is on, if they are in the battle.
    fn side_with(&self, me: EmpireId) -> Option<u8> {
        let mut actors = self.film.actors.iter().enumerate();
        let mine = actors.find(|(i, _)| owner(&self.film, *i) == me);
        mine.map(|(_, a)| a.side)
    }

    /// The side of the player who watches (`0x46b1d0`). The original's battle
    /// screen knows only sides: an ally's ships are the player's own there, in
    /// colour, to pick and to order.
    pub(crate) fn my_side(&self) -> Option<u8> {
        self.me.and_then(|me| self.side_with(me))
    }

    /// The task forces and lone ships of `me`'s side that are still there.
    fn on_side_of(&self, me: EmpireId) -> Vec<usize> {
        let side = self.side_with(me).map(usize::from);
        side.map_or_else(Vec::new, |s| self.pieces_of(&self.sides()[s.min(1)]))
    }

    /// Those the player who watches may tell what to do.
    pub fn ours(&self) -> Vec<usize> {
        self.me.map_or_else(Vec::new, |me| self.on_side_of(me))
    }

    /// Whether a piece is `me`'s: a task force, a lone ship or a planet.
    pub fn is_of(&self, piece: usize, me: EmpireId) -> bool {
        self.first(piece)
            .is_some_and(|i| owner(&self.film, i) == me)
    }

    /// Whether any of a piece is still in the battle.
    pub fn stands(&self, piece: usize) -> bool {
        self.pieces()
            .iter()
            .any(|&i| self.film.actors[i].piece == piece)
    }

    /// How many ships a piece has left, and its health from 0 to 1.
    pub fn strength(&self, piece: usize) -> (usize, f32) {
        let actors = self.film.actors.iter().enumerate();
        let ships = actors.filter(|(i, a)| {
            a.piece == piece && matches!(a.kind, ActorKind::Ship { .. }) && self.here(*i)
        });
        (ships.count(), self.spot(piece).2)
    }

    /// A planet's picture, by its climate.
    pub fn planet_picture(&self, piece: usize) -> Option<&str> {
        match &self.looks[self.first(piece)?] {
            Look::Planet { picture, .. } => picture.as_deref(),
            Look::Model { .. } => None,
        }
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
        self.no_bars = from.no_bars;
        self.focus = from.focus;
        self.zoom = from.zoom;
        self.above = from.above;
        self.turn = from.turn;
        self.me = from.me;
        self.clock = from.clock;
        self.hover = from.hover;
        self.detail = from.detail;
        self.called = from.called;
        self.held_for = from.held_for;
        self.selected.clone_from(&from.selected);
        self.aim = from.aim;
        self.controls = from.controls.clone();
    }

    pub(crate) fn lens(&self, size: [f32; 2], scale: f32) -> Lens {
        Lens {
            middle: size.map(|v| v / 2.0),
            focus: self.focus,
            zoom: self.zoom * scale,
            scale,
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

    /// The task forces, lone ships and planets here now.
    pub(crate) fn standing(&self) -> Vec<usize> {
        let first = self.pieces();
        first.iter().map(|&i| self.film.actors[i].piece).collect()
    }

    /// How large a planet is, in units of distance.
    pub(crate) fn radius(&self, piece: usize) -> Option<f32> {
        match self.looks[self.first(piece)?] {
            Look::Planet { radius, .. } => Some(radius),
            Look::Model { .. } => None,
        }
    }

    /// How long the battle lasted, in seconds.
    pub fn length(&self) -> f32 {
        self.film.length as f32 / 100.0
    }

    /// When the word for how it ended comes, in seconds. A battle that ends
    /// as nobody can do harm closes without one (`0x542a40`).
    fn word_at(&self) -> Option<f32> {
        self.film.decided.map(|t| t as f32 / 100.0 + WORD_AFTER)
    }

    /// When it closes by itself, in seconds.
    fn closes_at(&self) -> f32 {
        let decided = self.film.decided.map(|t| t as f32 / 100.0 + CLOSES_AFTER);
        self.length().max(decided.unwrap_or(0.0))
    }

    /// How loud a sound is that is made at a place in the battle: less the
    /// farther from the middle of the picture (`0x538530`, for the
    /// original's 800 by 600). The camera's nearness would add to it but
    /// never comes near enough.
    fn volume(&self, at: [f32; 2]) -> f32 {
        let lens = self.lens([0.0; 2], 1.0);
        let [x, y] = lens.spot(at);
        let off = (x.hypot(y) / HEARD).min(1.0);
        ((1.0 - off) * LOUD).max(LEAST_LOUD)
    }

    /// The sounds due after `from` and up to `to` seconds into the
    /// battle, as the original's shot effects play them (`0x52a190`,
    /// `0x52aea0`): each shot's own sound as it fires; as it hits, its hit
    /// sound if armor blocked, else a shield's (one of seven) if a shield
    /// took some, and `HullHit` if the hull was hit; `StackExplode` for
    /// each ship lost; and with the word at the end `win`, `loss` or `draw` for
    /// `me` (`0x4d8af0`). A jump of more than half a second sounds only its last
    /// half second.
    pub fn sounds(
        &self,
        from: f32,
        to: f32,
        effects: &[WeaponEffect],
        me: Option<EmpireId>,
    ) -> Vec<Noise> {
        let from = from.max(to - SOUNDS_BACK);
        let due = |t: f32| t > from && t <= to;
        let mut out = Vec::new();
        // Each dies away in a second, a beam's as long as it shows.
        let noise = |name: &str, kind: Kind, who: usize, fade: f32| Noise {
            name: name.to_owned(),
            kind,
            volume: self.volume(self.place(who).0),
            fade: Some(fade),
        };
        for s in self.shots(from, to) {
            let Some(e) = effects.iter().find(|e| e.id == i64::from(s.visual)) else {
                continue;
            };
            if due(s.at) {
                let fade = if e.beam { e.duration as f32 } else { 1.0 };
                out.push(noise(&e.attack_sound, Kind::Shot(s.visual), s.from, fade));
            }
            if !due(s.at + self.reaches(e, s.from, s.to, s.at)) {
                continue;
            }
            if s.struck & struck::ARMOR != 0 {
                out.push(noise(&e.hit_sound, Kind::Armor, s.to, 1.0));
            } else if s.struck & struck::SHIELD != 0 {
                out.push(noise(&shield_sound(s.at, s.from), Kind::Shield, s.to, 1.0));
            }
            if s.struck & struck::HULL != 0 {
                out.push(noise("HullHit", Kind::Hull, s.to, 1.0));
            }
        }
        for &(t, what) in &self.film.events {
            let t = t as f32 / 100.0;
            if t > to {
                break;
            }
            match what {
                // A missile sounds for each part it hit (`0x52c5d0`).
                Happening::Burst {
                    from: by,
                    to: at,
                    struck,
                } if due(t) => {
                    if struck & struck::HULL != 0 {
                        out.push(noise("HullHit", Kind::Hull, at, 1.0));
                    }
                    if struck & struck::ARMOR != 0 {
                        out.push(noise("ArmorHit", Kind::Armor, at, 1.0));
                    }
                    if struck & struck::SHIELD != 0 {
                        out.push(noise(&shield_sound(t, by), Kind::Shield, at, 1.0));
                    }
                }
                _ => {}
            }
        }
        // One lost sounds as it goes up.
        for (who, e) in self.leaves.iter().enumerate() {
            if e.is_some_and(|(t, away)| !away && due(t)) {
                out.push(noise("StackExplode", Kind::Explosion, who, 1.0));
            }
        }
        if self.word_at().is_some_and(due) {
            let end = match self.outcome(me) {
                None => "draw",
                Some(true) => "win",
                Some(false) => "loss",
            };
            out.push(Noise {
                name: end.into(),
                kind: Kind::End,
                volume: 1.0,
                fade: None,
            });
        }
        out
    }

    /// The word for how it ended has had its time.
    pub fn finished(&self) -> bool {
        self.time >= self.closes_at()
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
        if self.paused {
            return;
        }
        if self.held {
            self.held_for += seconds;
        } else {
            self.time = (self.time + seconds).min(self.closes_at());
        }
    }

    /// What the picture goes by but for what a person's click or key
    /// changes: the moment, the camera and what the mouse is over. While it
    /// stays the same nothing on the screen moves.
    pub fn look(&self) -> ([f32; 6], Option<usize>) {
        let [x, y] = self.focus;
        let at = [
            self.time + self.held_for,
            x,
            y,
            self.zoom,
            self.above,
            self.turn,
        ];
        (at, self.hover)
    }

    /// Slide the ground by layout pixels.
    pub fn pan(&mut self, by: [f32; 2]) {
        self.slide(-by[0] / self.zoom, by[1] / self.zoom / self.above.sin());
    }

    /// Move the camera over the ground by units of distance, to the right
    /// and away from the viewer.
    pub(crate) fn slide(&mut self, right: f32, away: f32) {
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
        self.zoom = (self.zoom * times).clamp(ZOOM[0], ZOOM[1]);
    }

    /// Is this actor in the battle now?
    fn here(&self, i: usize) -> bool {
        self.launched(i) && self.ends[i].is_none_or(|(t, _)| self.time < t)
    }

    /// Is it in the picture? One lost still is until the shot that ended it
    /// is shown.
    fn shows(&self, i: usize) -> bool {
        self.launched(i) && self.leaves[i].is_none_or(|(t, _)| self.time < t)
    }

    fn launched(&self, i: usize) -> bool {
        match self.film.actors.get(i).map(|a| a.kind) {
            Some(ActorKind::Fighter { at, .. }) => at as f32 / 100.0 <= self.time,
            Some(_) => true,
            None => false,
        }
    }

    /// Does the player who watches see this actor now? The enemy's can be
    /// out of their side's sight (`0x4d65d0`, `0x4d85b0`); someone with no
    /// side in the battle sees all.
    fn sees(&self, i: usize) -> bool {
        let Some(a) = self.film.actors.get(i) else {
            return false;
        };
        if !self.is_enemy(a.side) {
            return true;
        }
        match a.kind {
            ActorKind::Fighter { from, at, .. } => {
                let piece = self.film.actors.get(from).map_or(a.piece, |f| f.piece);
                !self.unseen((false, piece, at))
            }
            _ => {
                let at = self.time.min(self.length()) * 100.0 / FRAME as f32;
                let last = self.film.frames.len().saturating_sub(1);
                let frame = self.film.frames.get((at as usize).min(last));
                frame.and_then(|f| f.get(a.piece)).is_none_or(|s| s.seen)
            }
        }
    }

    /// Is a side the enemy of the player who watches?
    fn is_enemy(&self, side: u8) -> bool {
        self.my_side().is_some_and(|mine| mine != side)
    }

    /// Are missiles or fighters launched from a piece at a moment out of
    /// their enemy's sight now?
    fn unseen(&self, (missiles, piece, launched): (bool, usize, i64)) -> bool {
        let now = (self.time * 100.0) as i64;
        self.film.unseen.iter().any(|u| {
            (u.missiles, u.piece, u.launched) == (missiles, piece, launched)
                && (u.from..u.until).contains(&now)
        })
    }

    /// How opaque a ship that just got away still is.
    fn fading(&self, i: usize) -> Option<f32> {
        let (t, away) = self.ends[i]?;
        let age = self.time - t;
        (away && (0.0..FADE).contains(&age)).then_some(1.0 - age / FADE)
    }

    /// Where a task force or planet is, its heading in radians and its
    /// health from 0 to 1.
    pub(crate) fn spot(&self, piece: usize) -> ([f32; 2], f32, f32) {
        self.spot_at(piece, self.time)
    }

    fn spot_at(&self, piece: usize, time: f32) -> ([f32; 2], f32, f32) {
        let at = time.min(self.length()) * 100.0 / FRAME as f32;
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
        self.place_at(i, self.time)
    }

    fn place_at(&self, i: usize, time: f32) -> ([f32; 2], f32) {
        let Some(a) = self.film.actors.get(i) else {
            return ([0.0; 2], 0.0);
        };
        if let ActorKind::Fighter { from, at, .. } = a.kind {
            if from < i {
                return self.flight(i, from, at as f32 / 100.0, time);
            }
        }
        let (at, heading, _) = self.spot_at(a.piece, time);
        let Some(way) = self.ways.get(&i) else {
            return (at, heading);
        };
        let along = (time / EVERY).max(0.0);
        let last = way.len() - 1;
        let n = (along as usize).min(last);
        let ((a, from), (b, to)) = (way[n], way[(n + 1).min(last)]);
        let k = (along - n as f32).clamp(0.0, 1.0);
        let turn = (to - from + PI).rem_euclid(TAU) - PI;
        (between(a, b, k), from + turn * k)
    }

    /// Where the wing that left `home` at `launched` is, the way it faces and
    /// how far it has opened out, when the film has its way.
    fn tracked(&self, home: usize, launched: f32, time: f32) -> Option<([f32; 2], f32, f32)> {
        let key = (home, (launched * 100.0).round() as i64);
        let (first, spots) = self.tracks.get(&key)?;
        let last = spots.len().checked_sub(1)?;
        let first_at = *first as f32 * FRAME as f32 / 100.0;
        // It leaves the middle of what launched it before its first frame.
        if time < first_at {
            let (from, _, _) = self.spot_at(home, launched);
            let k = (time - launched) / (first_at - launched).max(0.01);
            let (to, _) = spots[0];
            let at = between(from, to.at.map(|v| v as f32), k.clamp(0.0, 1.0));
            return Some((at, to.heading as f32 * TAU / 8192.0, 0.0));
        }
        let at = (time - first_at) * 100.0 / FRAME as f32;
        let i = (at as usize).min(last);
        let ((a, x), (b, y)) = (spots[i], spots[(i + 1).min(last)]);
        let k = (at - i as f32).clamp(0.0, 1.0);
        let turn = (b.heading - a.heading + 4096).rem_euclid(8192) - 4096;
        Some((
            between(a.at.map(|v| v as f32), b.at.map(|v| v as f32), k),
            (a.heading as f32 + turn as f32 * k) * TAU / 8192.0,
            x + (y - x) * k,
        ))
    }

    /// A wing of fighters goes the way the film has for it, or else flies
    /// straight from the middle of the task force or
    /// planet that launched it for one enemy after another, all together. A
    /// second from its enemy it opens out and flies about over it.
    fn flight(&self, i: usize, from: usize, launched: f32, time: f32) -> ([f32; 2], f32) {
        let home = self.film.actors.get(from).map_or(0, |a| a.piece);
        let (mut at, mut heading, _) = self.spot_at(home, launched);
        // How far it has opened out, from 0 to 1.
        let mut open = 0.0f32;
        let legs = self.flights.get(&i).map_or(&[][..], Vec::as_slice);
        let tracked = self.tracked(home, launched, time);
        if let Some(way) = tracked {
            (at, heading, open) = way;
        }
        let legs = if tracked.is_some() { &[] } else { legs };
        for (n, &(since, piece)) in legs.iter().enumerate() {
            if since > time {
                break;
            }
            let end = legs.get(n + 1).map_or(f32::INFINITY, |l| l.0);
            let until = end.min(time);
            let there = self.spot_at(piece, until).0;
            let way = [there[0] - at[0], there[1] - at[1]];
            let far = way[0].hypot(way[1]);
            let speed = FIGHTER_SPEED.to_f64() as f32;
            let flown = (until - since) * speed;
            if far > 1.0 {
                heading = (-way[0]).atan2(way[1]);
            }
            let gone = until - since;
            let there_for = (gone - far / speed + OPENS).clamp(0.0, gone.max(0.0));
            open *= (there_for - gone).exp();
            open = 1.0 - (1.0 - open) * (-there_for).exp();
            at = match flown < far {
                true => between(at, there, flown / far),
                false => there,
            };
        }
        // Strewn over a small square on the way.
        let strewn = [12.9898, 78.233].map(|k| {
            let at_random = ((i as f32 * k).sin() * 437.585).rem_euclid(1.0);
            WING * (2.0 * at_random - 1.0)
        });
        let (about, turned) = crate::swarm::about(i, time);
        let off = between(strewn, about, open);
        let at = [at[0] + off[0], at[1] + off[1]];
        let heading = if open > 0.5 { turned } else { heading };
        (at, heading)
    }

    /// The shots fired by `to` that may still fly at `from`.
    fn shots(&self, from: f32, to: f32) -> &[Fired] {
        &self.shots[self.flying_shots(from, to)]
    }

    fn flying_shots(&self, from: f32, to: f32) -> std::ops::Range<usize> {
        let first = self.shots.partition_point(|s| s.at + FLIGHT < from);
        let end = self.shots.partition_point(|s| s.at <= to);
        first.min(end)..end
    }

    /// The shots that may be seen now, each from when it is seen: the
    /// original's clock for a shot starts as it is first drawn (`0x52aec1`),
    /// so that on a slow computer too each has a picture at its brightest.
    fn seen_shots(&self) -> Vec<Fired> {
        let now = self.flying_shots(self.time, self.time);
        now.map(|i| Fired {
            at: self.begun.get(&i).copied().unwrap_or(self.shots[i].at),
            ..self.shots[i]
        })
        .collect()
    }

    /// Start the clocks of the shots that went off since the last picture.
    fn begin_shots(&mut self) {
        let was = std::mem::replace(&mut self.drawn, self.time);
        let after = |t: f32| self.shots.partition_point(|s| s.at <= t);
        let new = after(was)..after(self.time);
        // Not after a jump in time.
        if (0.0..=LONG_PICTURE).contains(&(self.time - was)) {
            self.begun.extend(new.map(|i| (i, self.time)));
        } else {
            self.begun.clear();
        }
    }

    /// How long a shot fired at `t` takes to reach what it was fired at: a
    /// beam none, a bolt as its row's speed has it.
    fn reaches(&self, e: &WeaponEffect, from: usize, to: usize, t: f32) -> f32 {
        if e.beam || e.speed <= 0.0 {
            return 0.0;
        }
        apart(self.place_at(from, t).0, self.place_at(to, t).0) / e.speed as f32
    }

    /// What stands and flies on the field and the `glares` on it, the
    /// farthest first.
    /// A hit goes before a ship as far away as it is, which then stands in
    /// front of it: the original tests how deep each pixel is, and a hit is
    /// no deeper than the middle of its ship. A planet's hits are over it.
    fn order(&self, lens: &Lens, glares: Vec<Glare>) -> Vec<Drawn> {
        let away = |at: [f32; 2]| lens.seen(at)[1];
        let mut order: Vec<(f32, Drawn)> = (0..self.film.actors.len())
            .filter(|&i| self.shows(i) || self.fading(i).is_some())
            .filter(|&i| self.sees(i))
            .map(|i| (away(self.place(i).0), Drawn::Actor(i)))
            .collect();
        // The planet and moons with no part in it.
        order.extend(self.still().into_iter().map(|k| {
            let at = self.film.globes[k].at.map(|v| v as f32);
            (away(at), Drawn::Still(k))
        }));
        let glares = glares.into_iter().map(|g| (away(g.at), Drawn::Glare(g)));
        order.extend(glares);
        let flying = self.flying().into_iter();
        order.extend(flying.map(|m| (away(m.at), Drawn::Missile(m))));
        let turn = |d: &Drawn| match d {
            Drawn::Actor(i) if matches!(self.looks[*i], Look::Model { .. }) => 2,
            Drawn::Glare(_) => 1,
            _ => 0,
        };
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(turn(&a.1).cmp(&turn(&b.1))));
        order.into_iter().map(|(_, d)| d).collect()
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
        self.begin_shots();
        let mut canvas = Canvas::new(size);
        let lens = Lens {
            middle: size.map(|v| v as f32 / 2.0),
            focus: self.focus,
            zoom: self.zoom * scale,
            scale,
            turn: self.turn,
            above: self.above,
        };
        let shown = self.controls.shown;
        let edge = EDGE as f32;
        let lines = (-EDGE..=EDGE).step_by(GRID as usize);
        for at in lines.filter(|_| shown.grid) {
            let at = at as f32;
            let ends = [[at, -edge], [at, edge]].map(|p| lens.spot(p));
            canvas.line(ends[0], ends[1], GRID_COLOR, 1.0);
            let ends = [[-edge, at], [edge, at]].map(|p| lens.spot(p));
            canvas.line(ends[0], ends[1], GRID_COLOR, 1.0);
        }
        self.outlines(&mut canvas, &lens, scale, None);
        // The key that hides the ships stops working at the end.
        let ships = shown.ships || self.moment().is_none();
        for next in self.order(&lens, self.glares(effects, &lens)) {
            let i = match next {
                Drawn::Glare(g) => {
                    self.glare(assets, &mut canvas, &lens, &g);
                    continue;
                }
                Drawn::Missile(m) => {
                    self.missile(assets, &mut canvas, &lens, &m);
                    continue;
                }
                Drawn::Still(k) => {
                    self.globe(assets, &mut canvas, &lens, k);
                    let n = self.film.actors.len() + k;
                    self.outlines(&mut canvas, &lens, scale, Some(n));
                    continue;
                }
                Drawn::Actor(i) => i,
            };
            let planet = matches!(self.looks[i], Look::Planet { .. });
            if !ships && !planet {
                continue;
            }
            self.actor(assets, &mut canvas, &lens, scale, i);
            if planet {
                self.outlines(&mut canvas, &lens, scale, Some(i));
            }
        }
        self.wrecks(assets, &mut canvas, &lens);
        self.fire(assets, effects, &mut canvas, &lens, scale);
        // The bars go as the word for the end comes (`0x4d8af0`).
        if shown.bars && !self.no_bars && self.result().is_none() {
            self.bars(&mut canvas, &lens, scale);
        }
        if let Some([a, b]) = self.controls.drawn {
            let line = match self.aim {
                Some(Aim::Attack) => ATTACK_BOX_LINES,
                _ => BOX_LINES,
            };
            let line = line.map(|v| v * 255.0 / 31.0);
            let [a, b] = [a, b].map(|p| p.map(|v| v * scale));
            let corners = [a, [b[0], a[1]], b, [a[0], b[1]]];
            for k in 0..4 {
                canvas.line(corners[k], corners[(k + 1) % 4], line, scale);
            }
        }
        canvas.image
    }

    /// The task forces, lone ships and planets here now that the player
    /// sees: each one's first actor.
    fn pieces(&self) -> Vec<usize> {
        let mut seen = Vec::new();
        let actors = self.film.actors.iter().enumerate();
        actors
            .filter(|(i, a)| {
                let fighter = matches!(a.kind, ActorKind::Fighter { .. });
                let new = !fighter && self.here(*i) && !seen.contains(&a.piece) && self.sees(*i);
                if new {
                    seen.push(a.piece);
                }
                new
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// A five-pointed outline, `far` from its middle by point: all of it, or
    /// the part `before` or behind a ball in its middle.
    #[allow(clippy::too_many_arguments)]
    fn outline(
        &self,
        canvas: &mut Canvas,
        lens: &Lens,
        scale: f32,
        (at, heading): ([f32; 2], f32),
        far: impl Fn(usize) -> f32,
        lines: [[f32; 3]; 2],
        before: Option<bool>,
    ) {
        let lines = lines.map(|l| l.map(|v| v * 255.0 / 31.0));
        let point = |k: usize| {
            let (s, c) = ((k % 5) as f32 * TAU / 5.0 - heading).sin_cos();
            let r = far(k % 5);
            [r * s, r * c]
        };
        for k in 0..5 {
            let side = match before {
                Some(before) => half(lens, [point(k), point(k + 1)], before),
                None => Some([point(k), point(k + 1)]),
            };
            let Some(side) = side else {
                continue;
            };
            let [from, to] = side.map(|p| lens.spot([at[0] + p[0], at[1] + p[1]]));
            let solid = before == Some(true);
            // The bright one last, to cover the dark ones on the ball.
            for (by, line) in [(2.0, lines[1]), (1.0, lines[1]), (0.0, lines[0])] {
                let aside = |p: [f32; 2]| [p[0] + by * scale, p[1] + by * scale];
                canvas.stroke(aside(from), aside(to), line, scale, solid);
            }
        }
    }

    /// The colours of what is on a side: an ally's are the player's own, and
    /// there is no third.
    fn lines_of(&self, side: u8) -> [[f32; 3]; 2] {
        match self.my_side() == Some(side) {
            true => OWN_LINES,
            false => ENEMY_LINES,
        }
    }

    /// The outline round each task force, planet and moon (`0x537040`), its
    /// first point ahead. Of a planet or moon it is the part behind the ball;
    /// with `ball`, numbered as they are drawn, only that one's part before.
    fn outlines(&self, canvas: &mut Canvas, lens: &Lens, scale: f32, ball: Option<usize>) {
        let count = self.film.actors.len();
        let my_side = self.my_side();
        let wanted = |n: usize| ball.is_none_or(|b| b == n);
        let forces = self.pieces().into_iter().chain(self.burning());
        for i in forces.filter(|&i| wanted(i)) {
            let a = &self.film.actors[i];
            if !self.controls.shown.outlines && self.hover != Some(a.piece) {
                continue;
            }
            let (at, heading, _) = self.spot(a.piece);
            let mut lines = match self.selected.contains(&a.piece) {
                true => PICKED_LINES,
                false => self.lines_of(a.side),
            };
            if self.hover == Some(a.piece) {
                lines[0] = lines[0].map(|v| (v + LIT).min(31.0));
            }
            let far = |k: usize| match self.looks[i] {
                Look::Planet { radius, .. } => round_planet(radius),
                Look::Model { .. } if k == 1 || k == 4 => OUTLINE,
                Look::Model { .. } => OUTLINE * WIDER,
            };
            let (heading, before) = match self.looks[i] {
                Look::Planet { .. } => (PLANETS_HEADING, Some(ball.is_some())),
                Look::Model { .. } => (heading, None),
            };
            self.outline(canvas, lens, scale, (at, heading), far, lines, before);
        }
        let still = self.still().into_iter();
        for k in still.filter(|&k| self.controls.shown.outlines && wanted(count + k)) {
            let g = &self.film.globes[k];
            let Look::Planet { radius, .. } = self.globes[k] else {
                continue;
            };
            let lines = match g.owner {
                None => NOBODYS_LINES,
                Some(o) if my_side.is_some() && self.side_with(o) == my_side => OWN_LINES,
                o if o == self.me => OWN_LINES,
                _ => ENEMY_LINES,
            };
            let at = g.at.map(|v| v as f32);
            self.outline(
                canvas,
                lens,
                scale,
                (at, PLANETS_HEADING),
                |_| round_planet(radius),
                lines,
                Some(ball.is_some()),
            );
        }
    }

    /// The planet the battle is at or a moon, by its place in the film.
    fn globe(&mut self, assets: &mut Assets, canvas: &mut Canvas, lens: &Lens, k: usize) {
        let g = self.film.globes[k];
        let Look::Planet { picture, radius } = self.globes[k].clone() else {
            return;
        };
        let at = g.at.map(|v| v as f32);
        let (spot, depth) = (lens.spot(at), lens.depth(at) + BALL_DEPTH);
        let turned = self.planets_turned(g.owner.is_some());
        let picture = picture.and_then(|p| self.picture(assets, &p));
        let seen = [lens.turn, lens.above];
        canvas.planet(spot, radius * lens.zoom, picture, turned, seen, depth);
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
                let turned = self.planets_turned(true);
                let depth = lens.depth(at) + BALL_DEPTH;
                let picture = picture.and_then(|p| self.picture(assets, &p));
                let seen = [lens.turn, lens.above];
                canvas.planet(spot, radius * lens.zoom, picture, turned, seen, depth);
            }
            Look::Model {
                file,
                object,
                scale: own,
            } => {
                let room = own * self.zoom * scale;
                if !canvas.shows(spot, 200.0 * room) {
                    return;
                }
                // The models' noses point away from the viewer.
                let way = lens.seen([-heading.sin(), heading.cos()]);
                let turn = way[0].atan2(way[1]);
                let color = self.colors[i];
                match self.model(assets, file, object, turn, room) {
                    Some(ship) => canvas.solid(ship, spot, lens.depth(at), scale, alpha),
                    None => canvas.glow(spot, 3.0 * scale, color, alpha),
                }
            }
        }
    }

    /// A beam `age` seconds after it was fired (`0x52aea0`). One that
    /// misses runs on past its target.
    #[allow(clippy::too_many_arguments)]
    fn beam(
        &mut self,
        assets: &mut Assets,
        canvas: &mut Canvas,
        lens: &Lens,
        scale: f32,
        e: &WeaponEffect,
        (from, to): (usize, usize),
        struck: u8,
        age: f32,
    ) {
        let left = BRIGHT - age / e.duration.max(0.01) as f32;
        if left <= 0.0 {
            return;
        }
        let (home, there) = (self.place(from).0, self.place(to).0);
        let (a, mut b) = (lens.spot(home), lens.spot(there));
        let long = apart(a, b).max(1.0);
        let on = |by: f32| between(a, b, 1.0 + by * lens.zoom / long);
        b = match struck {
            struck::MISS => on(PAST),
            s if s & struck::SHIELD != 0 => on(-BEAM_SHORT),
            _ => b,
        };
        // Fewer turns of its picture the farther the camera is.
        let zoom = self.zoom.max(BEAM_ZOOM);
        let few = (1.0 - (BEAM_ZOOM - self.zoom).max(0.0)).powi(2);
        let slid = ((age * e.scroll as f32).round() % 100.0) / 100.0;
        let end = if struck == struck::MISS {
            BEAM_MISS
        } else {
            BEAM_END
        };
        let name = frame(&e.texture, e.frames, e.fps, age, true);
        if let Some(p) = name.and_then(|n| self.picture(assets, &n)) {
            let laid = few * apart(home, there) / p.height.max(1) as f32 * e.compression as f32;
            let wide = [e.width as f32 * zoom * scale, BEAM_END];
            // Flat past its target, and as deep there as short of it.
            let depths = [home, there].map(|at| lens.depth(at));
            canvas.beam([a, b], p, wide, (laid, slid), [left, left * end], depths);
        }
    }

    /// A bolt fired at `t`, on its way from where the shooter was then to
    /// where the target is (`0x52a190`), its picture's top ahead. One that
    /// misses flies on past and fades.
    #[allow(clippy::too_many_arguments)]
    fn bolt(
        &mut self,
        assets: &mut Assets,
        canvas: &mut Canvas,
        lens: &Lens,
        scale: f32,
        e: &WeaponEffect,
        (from, to): (usize, usize),
        struck: u8,
        t: f32,
    ) {
        let age = self.time - t;
        let far = self.reaches(e, from, to, t) * e.speed as f32;
        let gone = age * e.speed as f32;
        let past = gone - far;
        let light = match struck {
            struck::MISS if past > PAST => BRIGHT - (past - PAST) / PAST_FADE,
            struck::MISS => BRIGHT,
            _ if past < 0.0 => BRIGHT,
            _ => 0.0,
        };
        if light <= 0.0 {
            return;
        }
        let (home, there) = (self.place_at(from, t).0, self.place(to).0);
        let at = between(home, there, gone / apart(home, there).max(1.0));
        let (a, b) = (lens.spot(home), lens.spot(there));
        let large = e.scale as f32 * self.zoom.max(BOLT_ZOOM) * scale;
        let name = frame(&e.texture, e.frames, e.fps, age, true);
        if let Some(p) = name.and_then(|n| self.picture(assets, &n)) {
            let angle = heads([b[0] - a[0], b[1] - a[1]]);
            canvas.turned(p, lens.spot(at), large, angle, light, Some(lens.depth(at)));
        }
    }

    /// A hit's pictures (`0x539150`, `0x539390`, `0x5392d0`), as light: a
    /// shield's on the target, turned to the shooter; what armor blocked
    /// and a hull hit as explosions where the target was when hit.
    fn hit(
        &self,
        lens: &Lens,
        (from, to): (usize, usize),
        struck: u8,
        armor: (&str, i64, f64),
        landed: f32,
        out: &mut Vec<Glare>,
    ) {
        let since = self.time - landed;
        let size = self.hits.get(to).copied().unwrap_or(1.0);
        let then = self.place_at(to, landed).0;
        let show = |(base, frames, fps): (&str, i64, f64)| frame(base, frames, fps, since, false);
        if struck & struck::SHIELD != 0 {
            if let Some(name) = show(SHIELD_HIT) {
                let at = self.place(to).0;
                let (a, b) = (lens.spot(self.place(from).0), lens.spot(at));
                let angle = Some(heads([a[0] - b[0], a[1] - b[1]]));
                out.push(Glare {
                    name,
                    at,
                    size,
                    angle,
                });
            }
        }
        for (bit, pictures) in [(struck::ARMOR, armor), (struck::HULL, HULL_HIT)] {
            if struck & bit == 0 {
                continue;
            }
            out.extend(show(pictures).map(|name| Glare::blast(name, then, size)));
        }
    }

    /// The hits and explosions to be seen now.
    fn glares(&self, effects: &[WeaponEffect], lens: &Lens) -> Vec<Glare> {
        let now = self.time;
        let mut out = Vec::new();
        let shots = self.seen_shots().into_iter();
        for s in shots.filter(|s| s.struck & !struck::MISS != 0) {
            let Some(e) = effects.iter().find(|e| e.id == i64::from(s.visual)) else {
                continue;
            };
            let landed = s.at + self.reaches(e, s.from, s.to, s.at);
            if now >= landed {
                let armor = (e.hit_texture.as_str(), e.hit_frames, e.hit_fps);
                self.hit(lens, (s.from, s.to), s.struck, armor, landed, &mut out);
            }
        }
        for &(launched, what) in &self.film.events {
            let t = launched as f32 / 100.0;
            if t > now {
                break;
            }
            if let Happening::Burst { from, to, struck } = what {
                if now - t < AFTER {
                    self.hit(lens, (from, to), struck, MISSILE_ARMOR_HIT, t, &mut out);
                }
            }
        }
        // The explosions on the ships that go.
        for lost in &self.lost {
            for from in lost.wreck.bursts() {
                let age = now - lost.wreck.since - from;
                let (base, frames, fps) = HULL_HIT;
                if let Some(name) = frame(base, frames, fps, age, false).filter(|_| age >= 0.0) {
                    out.push(Glare::blast(name, lost.place(from), self.hits[lost.who]));
                }
            }
        }
        out
    }

    /// Draws a hit or explosion.
    fn glare(&mut self, assets: &mut Assets, canvas: &mut Canvas, lens: &Lens, g: &Glare) {
        let Some(p) = self.picture(assets, &g.name) else {
            return;
        };
        let (at, large) = (lens.spot(g.at), g.size * lens.zoom);
        match g.angle {
            Some(angle) => canvas.turned(p, at, large, angle, BRIGHT, None),
            None => canvas.picture(p, at, large, BRIGHT, true),
        }
    }

    /// The ships that were just lost: tumbling, their explosions and shock
    /// waves, and then their pieces.
    fn wrecks(&self, assets: &mut Assets, canvas: &mut Canvas, lens: &Lens) {
        const NEAR: f32 = 200.0;
        let above = lens.above.to_degrees();
        for lost in &self.lost {
            let age = self.time - lost.wreck.since;
            if age < 0.0 || age > lost.wreck.life + 6.0 {
                continue;
            }
            let place = lost.place(age);
            let now = lens.spot(place);
            if let (
                Some(t),
                Look::Model {
                    file,
                    object,
                    scale,
                },
            ) = (lost.wreck.tumbled(age), &self.looks[lost.who])
            {
                let room = scale * lens.zoom;
                let way = lens.seen([-lost.heading.sin(), lost.heading.cos()]);
                let turn = (way[0].atan2(way[1]) - t).to_degrees();
                let angles = [above + t.to_degrees(), 0.0, turn];
                let large = canvas.shows(now, NEAR * room);
                let model = assets.model_file(file).filter(|_| large);
                let image = model
                    .and_then(|f| crate::model::tumbling(f, object, angles, room, DYING_LIGHT));
                if let Some(p) = image {
                    canvas.solid(&p, now, lens.depth(place), lens.scale, 1.0);
                }
            }
            if let Some((far, light)) = lost.wreck.wave(age) {
                let half = [[1.0, 0.0], [0.0, 1.0]].map(|way: [f32; 2]| {
                    let [right, away] = lens.seen(way);
                    let far = far * lens.zoom;
                    [right * far, -away * lens.above.sin() * far]
                });
                if let Some(p) = assets.picture_named(WAVE) {
                    canvas.laid(&p, now, half, light);
                }
            }
            for piece in &lost.wreck.pieces {
                let Some(f) = piece.flown(age - lost.wreck.life) else {
                    continue;
                };
                let end = lost.place(lost.wreck.life);
                let mut at = lens.spot([end[0] + f.at[0], end[1] + f.at[1]]);
                at[1] -= f.at[2] * lens.above.cos() * lens.zoom;
                let room = piece.size * lost.debris.1 * lens.zoom;
                if !canvas.shows(at, NEAR * room) {
                    continue;
                }
                let [tilt, roll, turn] = f.angles.map(f32::to_degrees);
                let angles = [above + tilt, roll, turn - lens.turn.to_degrees()];
                let object = format!("debris{}", piece.object);
                let image = assets
                    .model_file(lost.debris.0)
                    .and_then(|m| crate::model::tumbling(m, &object, angles, room, f.light));
                if let Some(p) = image {
                    canvas.picture(&p.image, at, 1.0, 1.0, false);
                }
            }
        }
    }

    /// Beams and bolts.
    fn fire(
        &mut self,
        assets: &mut Assets,
        effects: &[WeaponEffect],
        canvas: &mut Canvas,
        lens: &Lens,
        scale: f32,
    ) {
        let now = self.time;
        for s in self.seen_shots() {
            // One whose look has no row is not seen.
            let Some(e) = effects.iter().find(|e| e.id == i64::from(s.visual)) else {
                continue;
            };
            let ends = (s.from, s.to);
            if e.beam {
                self.beam(assets, canvas, lens, scale, e, ends, s.struck, now - s.at);
            } else {
                self.bolt(assets, canvas, lens, scale, e, ends, s.struck, s.at);
            }
        }
    }

    /// The missiles on their way that are to be seen now.
    fn flying(&self) -> Vec<Missile> {
        let mut out = Vec::new();
        for &(launched, what) in &self.film.events {
            let t = launched as f32 / 100.0;
            if t > self.time {
                break;
            }
            let Happening::Missiles { from, to, lands } = what else {
                continue;
            };
            let lands = lands as f32 / 100.0;
            let sender = self.film.actors.get(from);
            let hidden = sender
                .is_some_and(|a| self.is_enemy(a.side) && self.unseen((true, a.piece, launched)));
            if self.time >= lands || hidden {
                continue;
            }
            let (a, b) = (self.place(from).0, self.place(to).0);
            let age = self.time - t;
            let along = |passed: f32| {
                let k = passed / (lands - t).max(0.01);
                between(a, b, k.clamp(0.0, 1.0))
            };
            let trail = self.trail(t).into_iter();
            out.push(Missile {
                from,
                way: [b[0] - a[0], b[1] - a[1]],
                at: along(age),
                trail: trail
                    .map(|(ago, light)| (along(age - ago), light))
                    .collect(),
            });
        }
        out
    }

    /// Draws a missile, as solid as a ship (`0x52c5d0`, `0x5a9ca0`), and its
    /// trail. The original has the trail's depth the wrong way round
    /// (`0x529b30`): past the middle of the picture it is behind every ship,
    /// and on the viewer's side of it before them all.
    fn missile(&mut self, assets: &mut Assets, canvas: &mut Canvas, lens: &Lens, m: &Missile) {
        let mut newer = m.at;
        for &(older, light) in &m.trail {
            let ends = [newer, older].map(|at| lens.spot(at));
            let depths = [newer, older].map(|at| lens.past(at));
            canvas.line_at(ends, TRAIL.map(|v| v * light), lens.scale, depths, true);
            newer = older;
        }
        let way = lens.seen(m.way);
        let turn = way[0].atan2(way[1]);
        let file = self.missiles[m.from].clone();
        let (object, large) = match file.as_str() {
            "neworions25.vsx" => ("mis1", 0.35),
            _ => ("mis01", MISSILES * MODELS),
        };
        let head = lens.spot(m.at);
        match self.model(assets, file, object.into(), turn, large * lens.zoom) {
            Some(p) => canvas.solid(p, head, lens.depth(m.at), lens.scale, 1.0),
            None => canvas.glow(head, 3.0 * lens.scale, [255.0, 230.0, 180.0], 1.0),
        }
    }

    /// Each task force's and planet's health under it, one bar a group, as
    /// `healthBarsX` has it (`0x4d85b0`): red below a quarter, yellow below
    /// a half, else green, in a grey frame.
    fn bars(&self, canvas: &mut Canvas, lens: &Lens, scale: f32) {
        // Wider the nearer the camera, lower the higher it is.
        let near = ((self.zoom - ZOOM[0]) / (ZOOM[1] - ZOOM[0])).max(0.08);
        let high = (self.above - ABOVE[0]) / (ABOVE[1] - ABOVE[0]);
        for i in self.pieces() {
            let (at, _, health) = self.spot(self.film.actors[i].piece);
            let (wide, down) = match self.looks[i] {
                Look::Planet { radius, .. } => (140.0, radius * self.zoom + 8.0),
                Look::Model { .. } => (135.0, 600.0 * (1.0 + high) * self.zoom),
            };
            let spot = lens.spot(at);
            let (w, h) = (wide * near * 2.0 * scale, 6.0 * scale);
            let corner = [spot[0] - w / 2.0, spot[1] + down * scale];
            const FRAME_GREY: [f32; 3] = [132.0; 3];
            for (at, size) in [
                ([0.0, 0.0], [w, scale]),
                ([0.0, h - scale], [w, scale]),
                ([0.0, 0.0], [scale, h]),
                ([w - scale, 0.0], [scale, h]),
            ] {
                canvas.fill([corner[0] + at[0], corner[1] + at[1]], size, FRAME_GREY);
            }
            let inside = [(w - 4.0 * scale) * health, 2.0 * scale];
            let corner = corner.map(|v| v + 2.0 * scale);
            canvas.fill(corner, inside, health_colour(health));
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
    ) -> Option<&Solid> {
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
pub(crate) mod tests {
    use super::*;
    use moo3_sim::film::{Actor, Spot};

    /// A ship of each side closing in for ten seconds, and a planet. The
    /// second side's ship fires at two seconds (a made-up bolt, look 7,
    /// that a shield and the hull took) and is lost at eight.
    pub(crate) fn battle() -> View {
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
                    seen: true,
                };
                vec![
                    spot([0, i * 100 - 10_000], 0),
                    spot([0, 10_000 - i * 100], 4096),
                    spot([0, 12_000], 0),
                ]
            })
            .collect();
        let estimate = |at, piece, damage| moo3_sim::film::Estimate {
            at,
            piece,
            damage,
            range: 1700,
        };
        let film = Film {
            actors: vec![ship(0), ship(1), planet],
            globes: Vec::new(),
            frames,
            events: vec![
                (
                    200,
                    Happening::Shot {
                        from: 1,
                        to: 0,
                        visual: 7,
                        struck: struck::SHIELD | struck::HULL,
                        by: 60,
                        count: 1,
                    },
                ),
                (
                    200,
                    Happening::Hurt {
                        who: 0,
                        from: Part::Hull,
                        by: 59,
                    },
                ),
                (800, Happening::Lost { who: 1 }),
            ],
            unseen: Vec::new(),
            flights: Vec::new(),
            tracks: Vec::new(),
            bases: vec![(0, [1, 1, 1])],
            volleys: vec![(0, 0, 0), (0, 1, 5), (0, 2, 100), (300, 2, 99)],
            estimates: vec![estimate(0, 0, 40), estimate(0, 1, 90), estimate(600, 0, 25)],
            decided: Some(1000),
            length: 2000,
        };
        battle_of(film)
    }

    fn battle_of(film: Film) -> View {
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
            called_off: false,
            allies: Default::default(),
            casualties: Vec::new(),
            film: Some(film),
            fought: Default::default(),
        };
        match View::new(&state, &record, None) {
            Some(mut v) => {
                // Shown as it is fired, not a little late by dice.
                v.shots[0].at = 2.0;
                v
            }
            None => unreachable!("the record has a film"),
        }
    }

    /// The general retreat picks the player's task forces that are not on
    /// their way out, and its words pulse until one is away.
    #[test]
    fn a_general_retreat_says_so_until_one_is_away() {
        let words = |v: &View| v.retreat_words().map(|w| (w.key, w.colour, w.size));
        let said = Some(("SPBGRETR", BEATEN, 50.0));
        let mut v = battle();
        v.film.decided = Some(3_000);
        v.film.length = 4_000;
        v.time = 1.25;
        assert_eq!(words(&v), None);
        // An empire that is not there has none to take out.
        assert!(v.call_off(EmpireId(3), false).is_empty());
        assert_eq!((words(&v), v.selected.len()), (None, 0));
        assert_eq!(v.call_off(EmpireId(1), false), [0]);
        assert_eq!((words(&v), &v.selected[..]), (said, &[0][..]));
        // The turn played again with it: away fifteen seconds later.
        let mut next = battle();
        next.film.decided = Some(3_000);
        next.film.length = 4_000;
        next.ends[0] = Some((16.25, true));
        next.carry(&v);
        let mut at = |t: f32| {
            next.time = t;
            words(&next)
        };
        assert_eq!([at(2.25), at(2.75), at(16.1)], [said; 3]);
        assert_eq!(at(17.1), None);
        // Down a tenth every 0.05 seconds to a quarter, and up again.
        let mut lit = |age: f32| {
            next.time = 1.25 + age;
            next.retreat_words().map(|w| (w.lit * 100.0).round())
        };
        let steps = [0.02, 0.32, 0.37, 0.42, 0.72, 0.77, 0.82].map(&mut lit);
        assert_eq!(steps, [90., 30., 25., 35., 95., 100., 90.].map(Some));
        // They pulse on while the battle holds its moment for the turn to be
        // played again, and go on from there in the battle it gives.
        let mut old = battle();
        old.film.decided = Some(3_000);
        old.film.length = 4_000;
        old.time = 1.25;
        old.call_off(EmpireId(1), false);
        old.held = true;
        let look = old.look();
        old.advance(0.32);
        assert_eq!(old.time, 1.25);
        assert_ne!(old.look(), look);
        let lit = |v: &View| v.retreat_words().map(|w| (w.lit * 100.0).round());
        assert_eq!(lit(&old), Some(30.0));
        next.carry(&old);
        assert_eq!(
            (next.held, next.time, lit(&next)),
            (false, 1.25, Some(30.0))
        );
        next.advance(0.05);
        assert_eq!(lit(&next), Some(25.0));
        // It is going already, so there is nobody to call.
        next.time = 5.0;
        assert!(next.call_off(EmpireId(1), false).is_empty());
        // Nothing once the battle is decided.
        v.time = 30.0;
        assert!(v.call_off(EmpireId(1), false).is_empty());
        assert_eq!(words(&v), None);
    }

    /// An enemy ship out of sight has no outline, bar or facts to click on,
    /// and is not drawn; to its own side it is there.
    #[test]
    fn an_enemy_out_of_sight_is_not_shown() {
        let see = |me: Option<u32>, time: f32| {
            let mut v = battle();
            for f in &mut v.film.frames[10..20] {
                f[1].seen = false;
            }
            v.me = me.map(EmpireId);
            v.time = time;
            (v.standing(), v.sees(1))
        };
        assert_eq!(see(Some(1), 1.0), (vec![0, 1, 2], true));
        assert_eq!(see(Some(1), 3.0), (vec![0, 2], false));
        assert_eq!(see(Some(1), 5.0), (vec![0, 1, 2], true));
        assert_eq!(see(Some(2), 3.0), (vec![0, 1, 2], true));
        assert_eq!(see(None, 3.0), (vec![0, 1, 2], true));
    }

    /// The same for missiles and fighters on their way.
    #[test]
    fn missiles_out_of_sight_are_not_shown() {
        let mut v = battle();
        v.film.unseen.push(moo3_sim::film::Unseen {
            missiles: true,
            piece: 1,
            launched: 100,
            from: 200,
            until: 300,
        });
        for (time, hidden) in [(1.5, false), (2.5, true), (3.5, false)] {
            v.time = time;
            assert_eq!(v.unseen((true, 1, 100)), hidden);
            assert!(!v.unseen((false, 1, 100)));
        }
    }

    /// A wing that is shot down before it fires was on its way to its enemy
    /// all the same, and it keeps together.
    #[test]
    fn fighters_fly_together_at_the_enemy_they_were_sent_at() {
        let mut film = battle().film;
        let planet = film.actors[2];
        for _ in 0..70 {
            film.flights.push(moo3_sim::film::Flight {
                who: film.actors.len(),
                since: 200,
                to: 0,
            });
            film.actors.push(Actor {
                kind: ActorKind::Fighter {
                    from: 2,
                    at: 200,
                    first: true,
                },
                ..planet
            });
        }
        let v = battle_of(film);
        let middle = |time: f32| {
            let all: Vec<[f32; 2]> = (3..73).map(|i| v.place_at(i, time).0).collect();
            let mean = [0, 1].map(|k| all.iter().map(|p| p[k]).sum::<f32>() / 70.0);
            let far = |p: &[f32; 2]| (p[0] - mean[0]).hypot(p[1] - mean[1]);
            let near = all.iter().filter(|p| far(p) < WING * 1.6).count();
            (mean, near)
        };
        // From the planet at 12,000 down to the ship, 2,171 a second.
        for (time, y) in [(2.0, 12_000.0), (4.0, 7_658.0), (5.0, 5_487.0)] {
            let (at, near) = middle(time);
            assert_eq!(near, 70, "{time}");
            assert!(
                at[0].abs() < 60.0 && (at[1] - y).abs() < 60.0,
                "{time}: {at:?}"
            );
        }
        // There they fly about all round it.
        let ((at, near), ship) = (middle(16.0), v.spot_at(0, 16.0).0);
        assert!((at[1] - ship[1]).abs() < 400.0, "{at:?} {ship:?}");
        assert!(near < 20, "{near}");
    }

    /// A wing is drawn where the film has it, round a planet or not, and
    /// opens out once it is near.
    #[test]
    fn fighters_are_drawn_on_the_way_they_flew() {
        let mut film = battle().film;
        let planet = film.actors[2];
        let at = [[0, 12_000], [2_000, 11_000], [2_500, 9_000]];
        let spot = |i: usize| WingSpot {
            at: at[i.min(2)],
            heading: 2048,
            near: i >= 2,
        };
        film.tracks.push(moo3_sim::film::Track {
            piece: planet.piece,
            launched: 200,
            first: 10,
            spots: (0..30).map(spot).collect(),
        });
        for _ in 0..70 {
            film.actors.push(Actor {
                kind: ActorKind::Fighter {
                    from: 2,
                    at: 200,
                    first: true,
                },
                ..planet
            });
        }
        let v = battle_of(film);
        let mean = |time: f32| {
            let all: Vec<[f32; 2]> = (3..73).map(|i| v.place_at(i, time).0).collect();
            [0, 1].map(|k| all.iter().map(|p| p[k]).sum::<f32>() / 70.0)
        };
        for (time, x, y) in [
            (2.0, 0.0, 12_000.0),
            (2.1, 1_000.0, 11_500.0),
            (2.2, 2_000.0, 11_000.0),
        ] {
            let at = mean(time);
            assert!(
                (at[0] - x).abs() < 60.0 && (at[1] - y).abs() < 60.0,
                "{time}: {at:?}"
            );
        }
        let open = |time| v.tracked(planet.piece, 2.0, time).unwrap().2;
        assert!(open(2.2) < 0.01);
        assert!(open(4.0) > 0.7, "{}", open(4.0));
    }

    #[test]
    fn ships_move_between_frames_and_go_when_lost() {
        let mut v = battle();
        assert_eq!(v.sides(), [vec![EmpireId(1)], vec![EmpireId(2)]]);
        // A ship alone is 60 off the middle.
        assert_eq!(v.place(0).0, [0.0, -10_060.0]);
        // Halfway to the second frame the ship has only just set off.
        v.advance(0.1);
        assert_eq!(v.spot(0).0, [0.0, -9_950.0]);
        assert!((-10_060.0..-10_055.0).contains(&v.place(0).0[1]));
        // It ends up a second's way behind: 500.
        let at = v.place_at(0, 7.0).0;
        assert!(
            (at[1] - (v.spot_at(0, 7.0).0[1] - 560.0)).abs() < 15.0,
            "{at:?}"
        );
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
    fn a_missiles_trail_fades_behind_it() {
        let mut v = battle();
        v.time = 3.02;
        // A point each twentieth of a second, for a second.
        let t = v.trail(1.0);
        assert_eq!(t.len(), 20);
        assert!((t[0].0 - 0.02).abs() < 0.001 && (t[0].1 - 0.98).abs() < 0.001);
        assert!(t.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 < w[0].1));
        // Just launched, it has only where it started.
        assert_eq!(v.trail(3.0).len(), 1);
        v.effects = 0;
        assert_eq!(v.trail(1.0).len(), 5);
    }

    #[test]
    fn planets_turn_at_the_highest_detail_only() {
        let mut v = battle();
        v.time = 100.0;
        assert!((v.planets_turned(true) - 0.505).abs() < 1e-4);
        v.effects = 1;
        assert_eq!(v.planets_turned(true), 0.005);
    }

    /// A planet's figures are the ones it came with and its volleys go down
    /// with its launches, though the game has it beaten and bare already.
    #[test]
    fn a_planets_box_has_the_bases_it_came_with() {
        let mut v = battle();
        let state = crate::system_screen::tests::three_planets(true);
        assert_eq!((v.bases(0), v.bases(1)), ([1; 3], [0; 3]));
        v.time = 1.0;
        let f = v.facts(&state, 2);
        assert_eq!((f.volleys, f.fighters), (100, 1));
        // Its fighters leave at 2 seconds and stay out for the box even when
        // lost, until the look a minute and a half into the battle.
        let mut film = v.film.clone();
        film.actors.push(Actor {
            side: 1,
            piece: 2,
            party: Party::Planet(0),
            kind: ActorKind::Fighter {
                from: 2,
                at: 200,
                first: true,
            },
        });
        let mut v = battle_of(film);
        let fighters = |v: &mut View, time| {
            v.time = time;
            v.facts(&state, 2).fighters
        };
        assert_eq!(
            [1.9, 2.1, 80.0, 93.0].map(|t| fighters(&mut v, t)),
            [1, 2, 2, 1]
        );
        v.time = 5.0;
        assert_eq!(v.facts(&state, 2).volleys, 99);
        assert_eq!(v.facts(&state, 1).volleys, 5);
        // The damage is the last estimate, whoever is lost.
        let damage = |v: &View, piece| v.facts(&state, piece).damage;
        assert_eq!([0, 1].map(|p| damage(&v, p)), [40, 90]);
        v.time = 9.0;
        assert_eq!([0, 1].map(|p| damage(&v, p)), [25, 90]);
    }

    /// The planet a battle is at and its moons are drawn with or without a
    /// part in it: a planet that fights is an actor until it is out.
    #[test]
    fn the_planet_and_its_moons_stay_on_the_map() {
        let mut v = battle();
        let globe = |at, moon| Globe {
            at,
            owner: Some(EmpireId(2)),
            planet: 0,
            moon,
        };
        v.film.globes = vec![globe([0, 0], None), globe([7_500, 0], Some(0))];
        assert_eq!(v.still(), [1]);
        v.ends[2] = Some((0.0, true));
        assert_eq!(v.still(), [0, 1]);
        // Neither is among what can be picked or has a health bar.
        assert_eq!(v.standing(), [0, 1]);
        // A size's ball and outline (`0x5ab040`, `0x537040`).
        let state = crate::system_screen::tests::three_planets(true);
        let planet = &state.galaxy.systems[0].as_ref().unwrap().planets[0];
        let Look::Planet { radius, .. } = ball(Some((&planet.body, 0)), None) else {
            unreachable!("a ball");
        };
        let size = f32::from(planet.body.size);
        assert_eq!(radius, 85.0 * size);
        assert_eq!(round_planet(radius), 136.0 * size + 50.0);
    }

    /// A hit burns behind the ship it is on and those nearer, and over what
    /// is farther away.
    #[test]
    fn hits_burn_behind_their_ship() {
        let v = battle();
        let lens = Lens {
            middle: [400.0, 300.0],
            focus: [0.0; 2],
            zoom: 1.0,
            scale: 1.0,
            turn: 0.0,
            above: 0.5,
        };
        let on = |i: usize| Glare::blast(format!("on {i}"), v.place(i).0, 1.0);
        let away = |i: usize| lens.seen(v.place(i).0)[1];
        let mut ships: Vec<usize> = (0..v.film.actors.len())
            .filter(|&i| v.here(i) && matches!(v.looks[i], Look::Model { .. }))
            .collect();
        ships.sort_by(|&a, &b| away(b).total_cmp(&away(a)));
        ships.dedup_by(|a, b| away(*a) == away(*b));
        let (far, near) = (ships[0], ships[ships.len() - 1]);
        assert_ne!(far, near);
        let order = v.order(&lens, vec![on(far), on(near)]);
        let when = |d: Drawn| order.iter().position(|o| *o == d).unwrap();
        assert!(when(Drawn::Glare(on(far))) < when(Drawn::Actor(far)));
        assert!(when(Drawn::Actor(far)) < when(Drawn::Glare(on(near))));
        assert!(when(Drawn::Glare(on(near))) < when(Drawn::Actor(near)));
    }

    /// How deep a place is, as the original has it (`0x5a8ee0`): more the
    /// nearer the viewer, in its own pixels in a window of any size.
    #[test]
    fn what_is_nearer_is_deeper() {
        let mut v = battle();
        (v.focus, v.turn) = ([0.0; 2], 0.0);
        let small = v.lens([800.0, 600.0], 1.0);
        let large = v.lens([3200.0, 2400.0], 4.0);
        assert_eq!(small.depth([0.0; 2]), 1_000.0);
        let near = small.depth([0.0, -1_000.0]);
        assert!((near - 1_000.0 - 120.0 * START_ABOVE.cos()).abs() < 0.01);
        assert!((near - large.depth([0.0, -1_000.0])).abs() < 0.01);
        assert_eq!(small.depth([0.0, 60_000.0]), 0.0);
        assert!(small.past([0.0, 500.0]) > 0.0);
    }

    /// A missile flies with its trail behind it, and is drawn after what is
    /// farther away than it.
    #[test]
    fn a_missile_goes_between_the_ships() {
        let mut v = battle();
        v.time = 3.0;
        let missiles = Happening::Missiles {
            from: 0,
            to: 1,
            lands: 400,
        };
        v.film.events.push((200, missiles));
        v.film.events.sort_by_key(|e| e.0);
        let m = v.flying();
        assert_eq!(m.len(), 1);
        let (a, b) = (v.place(0).0, v.place(1).0);
        assert!(apart(m[0].at, between(a, b, 0.5)) < 1.0);
        assert!(m[0].trail.len() > 1);
        let mut lens = v.lens([800.0, 600.0], 1.0);
        (lens.focus, lens.turn) = ([0.0; 2], 0.0);
        let order = v.order(&lens, Vec::new());
        let when = |d: Drawn| order.iter().position(|o| *o == d).unwrap();
        let flies = when(Drawn::Missile(m[0].clone()));
        assert!(when(Drawn::Actor(1)) < flies && flies < when(Drawn::Actor(0)));
        v.time = 4.0;
        assert!(v.flying().is_empty());
    }

    /// The back of a planet's outline goes behind its ball, the front before.
    #[test]
    fn a_planets_outline_is_cut_at_its_ball() {
        let lens = Lens {
            middle: [400.0, 300.0],
            focus: [0.0; 2],
            zoom: 1.0,
            scale: 1.0,
            turn: 0.0,
            above: 0.5,
        };
        let side = [[-10.0, -5.0], [10.0, 15.0]];
        assert_eq!(half(&lens, side, true), Some([side[0], [-5.0, 0.0]]));
        assert_eq!(half(&lens, side, false), Some([[-5.0, 0.0], side[1]]));
        let near = [[0.0, -5.0], [9.0, -1.0]];
        assert_eq!(half(&lens, near, true), Some(near));
        assert_eq!(half(&lens, near, false), None);
    }

    /// A battle keeps real time with one picture in two seconds as with
    /// twenty-five in one; only a computer that slept is left out, and not
    /// over the network, where the host's clock went on.
    #[test]
    fn a_slow_computer_plays_a_battle_in_real_time() {
        use std::time::Duration;
        for (pictures, each) in [(500, 40), (50, 400), (10, 2000)] {
            let step = goes_on(Duration::from_millis(each), false);
            let gone = (0..pictures).fold(0.0, |t, _| t + step);
            assert!((gone - 20.0).abs() < 0.01, "{each} ms a picture: {gone}");
        }
        let slept = Duration::from_secs(600);
        assert_eq!(goes_on(slept, false), 0.0);
        assert_eq!(goes_on(slept, true), 600.0);
    }

    /// A paused battle looks the same until the camera or the pointer
    /// moves.
    #[test]
    fn a_paused_battle_stays_as_it_is() {
        let mut v = battle();
        v.advance(1.0);
        v.paused = true;
        let was = v.look();
        v.advance(1.0);
        assert_eq!(v.look(), was);
        v.zoom_by(0.5);
        assert_ne!(v.look(), was);
        let was = v.look();
        v.paused = false;
        v.advance(0.04);
        assert_ne!(v.look(), was);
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
        let names = |n: Vec<Noise>| -> Vec<String> { n.into_iter().map(|n| n.name).collect() };
        let heard = |from, to| names(v.sounds(from, to, &effects, me));
        assert!(heard(0.0, 1.9).is_empty());
        assert_eq!(heard(1.9, 2.0), ["s_zap"]);
        // It has 18,870 units to fly at 5,000 a second, as each ship is most
        // of a second's way behind its place. Then a shield took some, so one of the shield sounds, and the hull was hit.
        assert!((v.reaches(&effects[0], 1, 0, 2.0) - 3.773).abs() < 0.01);
        assert!(heard(2.0, 2.4).is_empty());
        let landed = heard(5.6, 5.9);
        assert_eq!(landed.len(), 2, "{landed:?}");
        assert!(landed[0].starts_with("ShieldHit"));
        assert_eq!(landed[1], "HullHit");
        assert_eq!(heard(7.9, 8.0), ["StackExplode"]);
        // Empire 1's side won.
        assert_eq!(heard(14.9, 15.0), ["win"]);
        assert_eq!(
            names(v.sounds(14.9, 15.0, &effects, Some(EmpireId(2)))),
            ["loss"]
        );
        // A jump back, or a long one, sounds nothing old.
        assert!(heard(5.0, 1.0).is_empty());
        assert!(heard(0.0, 7.0).is_empty());
        // A look with no effect makes no shot sound.
        assert!(v.sounds(1.9, 2.0, &[], me).is_empty());
    }

    /// Pictures' tops point the way they are turned, and a hit is as
    /// large as its target's class.
    #[test]
    fn hits_are_turned_and_sized() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(heads([0.0, -1.0]), 0.0));
        assert!(near(heads([1.0, 0.0]), PI / 2.0));
        let v = battle();
        // A made-up design is the smallest hull, class 5.
        assert_eq!(v.hits, [5.0 * HIT_STEP, 5.0 * HIT_STEP, 11.0 * HIT_STEP]);
    }

    /// A missile sounds for each part it hit.
    #[test]
    fn a_missile_sounds_where_it_goes_off() {
        let mut v = battle();
        let burst = Happening::Burst {
            from: 1,
            to: 0,
            struck: struck::SHIELD | struck::ARMOR | struck::HULL,
        };
        v.film.events.insert(2, (300, burst));
        let heard = v.sounds(2.9, 3.0, &[], None);
        let heard: Vec<_> = heard.into_iter().map(|n| n.name).collect();
        assert_eq!(heard[..2], ["HullHit", "ArmorHit"]);
        assert!(heard[2].starts_with("ShieldHit"));
    }

    /// Sounds are quieter away from the middle of the picture, and no more
    /// than a few of a kind play at once.
    #[test]
    fn sounds_are_placed_and_kept_apart() {
        let mut v = battle();
        v.focus = [0.0; 2];
        assert!((v.volume([0.0; 2]) - LOUD).abs() < 1e-5);
        assert_eq!(v.volume([60_000.0, 0.0]), LEAST_LOUD);
        let mut c = Crowd::default();
        let hull = Kind::Hull;
        assert!(c.admits(hull, 2.0, 1.0));
        assert!(!c.admits(hull, 2.0, 1.1));
        assert!(c.admits(Kind::Armor, 2.0, 1.1));
        assert!(c.admits(hull, 2.0, 1.2) && c.admits(hull, 2.0, 1.4));
        assert!(!c.admits(hull, 2.0, 2.9));
        // The first is over.
        assert!(c.admits(hull, 2.0, 3.1));
        for i in 0..11 {
            assert!(c.admits(Kind::Shot(i), 9.0, 3.1), "{i}");
        }
        assert!(!c.admits(Kind::Shield, 2.0, 3.1));
        assert!(c.admits(Kind::End, 2.0, 3.1));
    }

    /// A lost ship goes on the way it was going until it breaks up.
    #[test]
    fn a_lost_ship_drifts_on() {
        let v = battle();
        let [lost] = &v.lost[..] else {
            panic!("one ship is lost")
        };
        assert_eq!((lost.who, lost.wreck.since), (1, 8.0));
        // 500 units a second, down the field.
        assert!((lost.speed - 500.0).abs() < 1.0);
        // A second's way behind its place at 5,940.
        let y = lost.at[1];
        assert!((y - 6_440.0).abs() < 15.0, "{y}");
        assert!((lost.place(0.5)[1] - y + 250.0).abs() < 1.0);
        assert_eq!(lost.place(9.0), lost.place(lost.wreck.life));
        assert!((7..=11).contains(&lost.wreck.pieces.len()));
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
    }

    #[test]
    fn the_camera_starts_over_the_players_ships_and_moves_with_the_mouse() {
        let mut v = battle().seen_by(Some(EmpireId(1)), Some(10));
        let lens = |v: &View| Lens {
            middle: [400.0, 300.0],
            focus: v.focus,
            zoom: v.zoom,
            scale: 1.0,
            turn: v.turn,
            above: v.above,
        };
        assert_eq!(v.focus, v.spot(0).0);
        assert_eq!((v.zoom, v.above), (START_ZOOM, START_ABOVE));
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
    fn numbers_come_up_red_rise_and_fade() {
        let mut v = battle().seen_by(Some(EmpireId(1)), None);
        let at = |v: &mut View, t: f32| {
            v.time = t;
            v.numbers([800.0, 600.0], 1.0)
        };
        // Hit at two seconds; it shows a moment later.
        assert!(at(&mut v, 3.0).is_empty());
        let new = at(&mut v, 3.3);
        assert_eq!(new.len(), 1);
        assert_eq!((new[0].0.as_str(), new[0].2), ("-59", [255, 0, 0]));
        assert_eq!(new[0].3, 1.0);
        let later = at(&mut v, 6.0);
        assert!(later[0].1[1] < new[0].1[1] && later[0].3 < 1.0);
        assert!(at(&mut v, 9.0).is_empty());
    }

    /// Its last ten seconds pulse, and it is steady again at 0.
    #[test]
    fn the_countdown_pulses_at_its_end() {
        let mut v = battle().seen_by(Some(EmpireId(1)), Some(1));
        v.film.decided = None;
        v.film.length = 7_000;
        let mut lit = |t: f32| {
            v.time = t;
            (v.time_left(), (v.countdown_lit(10) * 100.0).round())
        };
        assert_eq!(lit(49.9), (Some(11), 100.0));
        assert_eq!(lit(50.02), (Some(10), 90.0));
        assert_eq!(lit(50.37), (Some(10), 25.0));
        assert_eq!(lit(60.37), (Some(0), 100.0));
    }

    #[test]
    fn the_clock_counts_down_and_the_end_says_who_won() {
        let mut v = battle().seen_by(Some(EmpireId(1)), Some(10));
        assert_eq!(v.time_left(), Some(600));
        assert_eq!(v.result(), None);
        v.time = 5.5;
        assert_eq!(v.time_left(), Some(595));
        assert_eq!(v.countdown_lit(10), 1.0);
        // Decided at 10, the word comes at 15 and it closes at 20.
        v.time = 14.9;
        assert_eq!((v.result(), v.moment()), (None, None));
        v.time = 16.0;
        let said = |v: &View| v.result().map(|r| (r.key, r.loud, r.colour, r.size));
        assert_eq!(said(&v), Some(("SCHVICTR", true, [0, 123, 0], 72.0)));
        let mut v = v.seen_by(Some(EmpireId(2)), None);
        assert_eq!(said(&v), Some(("SCHDFEAT", true, [165, 0, 0], 72.0)));
        assert_eq!(v.time_left(), None);
        v.winner = None;
        assert_eq!(said(&v), Some(("SCHDRAW", false, [165, 165, 0], 72.0)));
        v.advance(3.9);
        assert!(!v.finished());
        v.advance(0.2);
        assert!(v.finished());
        // Nobody could do harm: closed at once, without a word.
        v.film.decided = None;
        v.film.length = 500;
        v.time = 6.0;
        assert!(v.result().is_none() && v.finished());
    }

    #[test]
    fn a_click_finds_the_place_and_the_task_force_under_it() {
        let mut v = battle();
        v.zoom = ZOOM[0];
        let size = [800.0, 600.0];
        let lens = v.lens(size, 1.0);
        for at in [[0.0, 0.0], [1_000.0, -2_500.0]] {
            let back = v.ground_at(lens.spot(at), size, 1.0);
            assert!(apart(back, at) < 1.0, "{back:?}");
        }
        let window = crate::battle_controls::Window { size, scale: 1.0 };
        let on = |piece| v.piece_at(lens.spot(v.spot(piece).0), window);
        assert_eq!([on(0), on(1), on(2)], [Some(0), Some(1), Some(2)]);
        assert_eq!(v.pieces_of(&[EmpireId(1)]), [0]);
        assert_eq!(
            v.party(1),
            Some(Party::TaskForce(moo3_core::TaskForceId(1)))
        );
        assert_eq!(v.side_of(2), Some(1));
        assert!(v.is_of(1, EmpireId(2)) && !v.is_of(1, EmpireId(1)));
        assert!(v.stands(1));
        v.time = 8.1;
        assert!(!v.stands(1) && v.stands(0));
        v.time = 0.0;
        assert_eq!(v.moment(), Some(1));
    }

    /// A shot is at its brightest in the first picture it is in, however long
    /// ago it went off; after a jump in time it is as old as it is.
    #[test]
    fn a_shot_is_seen_from_its_first_picture() {
        let mut v = battle();
        let mut at = |t: f32| {
            v.time = t;
            v.begin_shots();
            v.seen_shots().first().map(|s| s.at)
        };
        assert_eq!([at(0.4), at(0.8), at(1.2), at(1.6), at(1.9)], [None; 5]);
        assert_eq!([at(2.2), at(2.3)], [Some(2.2); 2]);
        assert_eq!(at(1.0), None);
        assert_eq!(at(2.2), Some(2.0));
    }

    /// The battle of [`battle`] with an ally of empire 1 beside it: empire 3,
    /// whose task force is piece 3.
    pub(crate) fn allied() -> View {
        let mut film = battle().film;
        let mut ally = film.actors[0];
        ally.piece = 3;
        ally.party = Party::TaskForce(moo3_core::TaskForceId(3));
        ally.kind = ActorKind::Ship {
            owner: EmpireId(3),
            design: 0,
            ring: 0,
        };
        film.actors.push(ally);
        for f in &mut film.frames {
            let mut its = f[0];
            its.at[0] = 4_000;
            f.push(its);
        }
        battle_of(film)
    }

    /// The battle screen knows sides, not empires (`0x46b1d0`): an ally's
    /// task force has the colour of one's own, the camera opens over both,
    /// and the general retreat takes it along.
    #[test]
    fn an_allys_ships_are_as_ones_own() {
        for me in [1, 3] {
            let mut v = allied().seen_by(Some(EmpireId(me)), None);
            assert_eq!([0, 1].map(|s| v.lines_of(s)), [OWN_LINES, ENEMY_LINES]);
            assert_eq!(v.ours(), [0, 3]);
            assert_eq!(v.focus[0], 2_000.0);
            v.film.decided = Some(3_000);
            v.film.length = 4_000;
            assert_eq!(v.call_off(EmpireId(me), false), [0, 3]);
            // While the ally leads and `me` only watches.
            let own = if me == 1 { 0 } else { 3 };
            v.selected.clear();
            assert_eq!(v.call_off(EmpireId(me), true), [own]);
            assert_eq!(v.selected, [own]);
        }
        let v = allied().seen_by(Some(EmpireId(2)), None);
        assert_eq!([0, 1].map(|s| v.lines_of(s)), [ENEMY_LINES, OWN_LINES]);
        assert_eq!(v.ours(), [1]);
    }

    /// The outline of a task force stays until its last wreck is gone, 1.75 to
    /// 2.5 seconds after the ship was lost; its bar and the rest go at once.
    #[test]
    fn a_lost_force_keeps_its_outline_while_it_burns() {
        let mut v = battle();
        let see = |v: &mut View, t: f32| {
            v.time = t;
            (v.burning(), v.stands(1))
        };
        assert_eq!(see(&mut v, 7.9), (vec![], true));
        assert_eq!(see(&mut v, 8.1), (vec![1], false));
        assert_eq!(see(&mut v, 9.7), (vec![1], false));
        assert_eq!(see(&mut v, 10.6), (vec![], false));
    }

    /// Four ships of a task force that stands still. One is lost; when its
    /// wreck is gone the others spread out round the circle.
    #[test]
    fn the_rest_of_a_ring_close_up_when_a_wreck_is_gone() {
        let mut film = battle().film;
        let ship = film.actors[0];
        film.actors = vec![ship; 4];
        for f in &mut film.frames {
            f[0].at = [1_000, 0];
        }
        film.events.truncate(1);
        film.events.push((300, Happening::Lost { who: 1 }));
        let state_of = |v: &View, t: f32| {
            [0, 2, 3].map(|i| {
                let [x, y] = v.place_at(i, t).0;
                [(x - 1_000.0).round(), y.round()]
            })
        };
        let v = battle_of(film);
        let four = [[650.0, 0.0], [-650.0, 0.0], [0.0, -650.0]];
        // The wreck lasts 1 to 1.75 seconds and its last explosion 0.75.
        assert_eq!(state_of(&v, 2.9), four);
        assert_eq!(state_of(&v, 4.5), four);
        assert_ne!(state_of(&v, 6.0), four);
        let three = [[563.0, 325.0], [-563.0, 325.0], [0.0, -650.0]];
        let at = state_of(&v, 13.0);
        for (a, b) in at.iter().zip(three) {
            assert!(apart(*a, b) < 4.0, "{at:?}");
        }
    }
}
