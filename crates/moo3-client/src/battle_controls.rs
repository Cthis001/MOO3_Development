//! What the player picks and moves in a space battle, as the original's
//! battle screen has it (`0x533380` to `0x535820` for the mouse,
//! `0x4d9070` and `0x4d8db0` for the keys): several task forces at once,
//! by a click, a box or a group's number, orders by a right click, and the
//! camera by held keys, the window's edges and the wheel. See "The
//! battle's mouse and keys" in
//! `docs/reverse-engineering/combat-and-columns.md`.

use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

use moo3_sim::battle_map;

use crate::battle_view::{apart, Aim, Order, View, ABOVE, EDGE, START_ABOVE};
use crate::cursors::Kind;
use crate::hotkeys::MapMove;

/// How far from a piece the pointer still is on it (`0x533380`), in units
/// of distance as they are seen.
const REACH: f32 = 750.0;
/// Two clicks this close in time and in units are one double click.
const TWICE: Duration = Duration::from_millis(500);
const TWICE_REACH: f32 = 250.0;

/// How fast held keys move the camera (`0x4d8db0`): layout pixels, radians
/// and times its zoom a second. It gathers that speed, and loses it, in a
/// quarter of a second.
const PAN: f32 = 1200.0 * 0.95;
const SWING: f32 = PI;
const CLOSER: f32 = 6.0;
const GATHER: f32 = 4.0;
/// The original's wheel turns the zoom for a number of its frames,
/// however long they last, so the slower it draws a battle the farther a
/// notch goes: 0.87 times out at 80 frames a second, 0.65 at 40. The zoom
/// moves here by whole frames, however fast or seldom the battle is drawn.
const FRAME: f32 = crate::hotkeys::DRAWN_FRAME;
/// A notch of the wheel holds the zoom key this many frames for each step
/// of `MouseWheelSensitivity` (`0x531670`).
const NOTCH: f32 = 1.5;

/// Following, the camera closes this many times the distance a second. Its
/// step grows by 150 units a second every frame (`0x532700`), at the
/// original's thirty frames a second.
const CLOSES: f32 = 2.0;
const HASTE: f32 = 150.0 * 30.0;

/// Whose a piece is, for picking: only one kind is picked at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    Own,
    Enemy,
    Other,
}

/// What of the battle is drawn, each switched by a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The lines on the ground (G, `0x915d08`).
    pub grid: bool,
    /// The ships (V, `0x915d0c`).
    pub ships: bool,
    /// The health bars (X, `0x905d90`).
    pub bars: bool,
    /// The outlines round task forces and planets (T); the one under the
    /// pointer keeps its own.
    pub outlines: bool,
}

impl Default for Shown {
    fn default() -> Shown {
        Shown {
            grid: true,
            ships: true,
            bars: true,
            outlines: true,
        }
    }
}

/// How the camera is driven now: -1 to 1 for each way it moves.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Drive {
    /// Right and down.
    pan: [f32; 2],
    turn: f32,
    tilt: f32,
    zoom: f32,
}

impl Drive {
    /// What the keys held and the window's `edge` the pointer is at ask.
    pub fn of(held: impl IntoIterator<Item = MapMove>, edge: Option<[i8; 2]>) -> Drive {
        let mut d = Drive::default();
        let sign = |back: bool| if back { -1.0 } else { 1.0 };
        let scrolls = edge.into_iter().map(MapMove::Scroll);
        for way in held.into_iter().chain(scrolls) {
            match way {
                MapMove::Scroll(way) => {
                    for (p, w) in d.pan.iter_mut().zip(way) {
                        *p = (*p + f32::from(w)).clamp(-1.0, 1.0);
                    }
                }
                MapMove::Turn { back } => d.turn += sign(back),
                // `;` and Home bring the camera down (`0x4d8db0`).
                MapMove::Tilt { back } => d.tilt -= sign(back),
                MapMove::Zoom { out } => d.zoom += sign(out),
            }
        }
        d
    }
}

/// The player's hold on the battle shown, but for what is picked.
#[derive(Debug, Clone, Default)]
pub struct Controls {
    pub shown: Shown,
    /// Whether the camera goes with the pieces picked (F and Tab).
    pub follow: bool,
    /// The task forces under each number key.
    groups: [Vec<usize>; 10],
    /// The box being drawn, in layout pixels from the window's corner.
    pub(crate) drawn: Option<[[f32; 2]; 2]>,
    /// The last click on the field: when, and where in the window.
    last: Option<(Instant, [f32; 2])>,
    /// How fast the camera moves now, and the frames the wheel still
    /// zooms: less than none for out.
    now: Drive,
    wheel: f32,
    /// Seconds not yet zoomed, less than a frame of them.
    owed: f32,
    /// How fast it follows, in units a second.
    pace: f32,
}

/// The window a battle is shown in: its size, and its pixels to a layout
/// pixel.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub size: [f32; 2],
    pub scale: f32,
}

/// The keys held with a click.
#[derive(Debug, Clone, Copy, Default)]
pub struct With {
    pub shift: bool,
    pub ctrl: bool,
}

/// `now` a step nearer `to`.
fn ease(now: f32, to: f32, step: f32) -> f32 {
    now + (to - now).clamp(-step, step)
}

impl View {
    /// Whose a piece is to the player who watches. An ally's on their side
    /// is as good as their own (`0x52fff0`, `0x533380`).
    pub fn whose(&self, piece: usize) -> Whose {
        match (self.my_side(), self.side_of(piece)) {
            (Some(mine), Some(its)) if mine == its => Whose::Own,
            (Some(_), Some(_)) => Whose::Enemy,
            _ => Whose::Other,
        }
    }

    /// The pieces picked that are still in the battle.
    pub fn picked(&self) -> Vec<usize> {
        let picked = self.selected.iter().copied();
        picked.filter(|&p| self.stands(p)).collect()
    }

    /// The pieces under a window pixel, the nearest first.
    fn under(&self, pixel: [f32; 2], window: Window) -> Vec<usize> {
        let lens = self.lens(window.size, window.scale);
        let mut found: Vec<(f32, usize)> = self
            .standing()
            .into_iter()
            .filter_map(|p| {
                let far = apart(lens.spot(self.spot(p).0), pixel);
                let reach = REACH.max(self.radius(p).unwrap_or(0.0)) * lens.zoom;
                (far <= reach).then_some((far, p))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|f| f.1).collect()
    }

    /// The task force, lone ship or planet nearest a window pixel, if one
    /// is near enough.
    pub fn piece_at(&self, pixel: [f32; 2], window: Window) -> Option<usize> {
        self.under(pixel, window).first().copied()
    }

    /// The pieces of the first kind there is, of `of`: the player's own
    /// before an enemy's.
    fn of_a_kind(&self, of: Vec<usize>) -> Vec<usize> {
        let first = of.iter().map(|&p| self.whose(p)).min();
        of.into_iter()
            .filter(|&p| Some(self.whose(p)) == first)
            .collect()
    }

    /// Picks `new`, or with Shift adds them to what is picked of their
    /// kind; one that a click finds picked already is let go.
    fn pick(&mut self, new: Vec<usize>, shift: bool, click: bool) {
        let Some(kind) = new.first().map(|&p| self.whose(p)) else {
            return;
        };
        // The box keeps the one it shows while that stays picked.
        self.detail = self.detailed_piece();
        if !shift {
            self.selected = new;
        } else {
            let mut all = std::mem::take(&mut self.selected);
            all.retain(|&p| self.whose(p) == kind);
            for p in new {
                match all.iter().position(|&q| q == p) {
                    Some(i) if click => {
                        all.remove(i);
                    }
                    Some(_) => {}
                    None => all.push(p),
                }
            }
            self.selected = all;
        }
        if self.detail.is_some_and(|d| !self.selected.contains(&d)) {
            self.detail = None;
        }
    }

    /// A click on the field at `now`: picks what is under it. With nothing
    /// there what is picked stays. A double click, or one with Ctrl, on a
    /// task force of the player's picks all theirs on the screen with its
    /// mission, by what `mission` says of a piece.
    pub fn click(
        &mut self,
        pixel: [f32; 2],
        window: Window,
        with: With,
        now: Instant,
        mission: impl Fn(&View, usize) -> Option<String>,
    ) {
        let near = TWICE_REACH * self.zoom * window.scale;
        let last = self.controls.last.take();
        let twice =
            last.is_some_and(|(at, p)| now.duration_since(at) < TWICE && apart(p, pixel) < near);
        if !twice {
            self.controls.last = Some((now, pixel));
        }
        let Some(&hit) = self.of_a_kind(self.under(pixel, window)).first() else {
            return;
        };
        if (twice || with.ctrl) && self.whose(hit) == Whose::Own {
            let lens = self.lens(window.size, window.scale);
            let seen = |p: usize| {
                let at = lens.spot(self.spot(p).0);
                (0..2).all(|i| at[i] >= 0.0 && at[i] < window.size[i])
            };
            let like = mission(self, hit);
            let all = self.standing().into_iter().filter(|&p| {
                self.whose(p) == Whose::Own && seen(p) && mission(self, p) == like || p == hit
            });
            let all = all.collect();
            self.pick(all, with.shift, false);
        } else {
            self.pick(vec![hit], with.shift, true);
        }
    }

    /// The pieces in a box between two window pixels, of one kind.
    fn boxed(&self, [a, b]: [[f32; 2]; 2], window: Window) -> Vec<usize> {
        let lens = self.lens(window.size, window.scale);
        let inside = |p: &usize| {
            let at = lens.spot(self.spot(*p).0);
            (0..2).all(|i| at[i] >= a[i].min(b[i]) && at[i] <= a[i].max(b[i]))
        };
        self.of_a_kind(self.standing().into_iter().filter(inside).collect())
    }

    /// Picks what is in a box; with nothing in it what is picked stays.
    pub fn pick_box(&mut self, corners: [[f32; 2]; 2], window: Window, shift: bool) {
        let new = self.boxed(corners, window);
        self.pick(new, shift, false);
    }

    /// The box being drawn from one window pixel to another, or none.
    pub fn draw_box(&mut self, corners: Option<[[f32; 2]; 2]>, window: Window) {
        self.controls.drawn = corners.map(|c| c.map(|p| p.map(|v| v / window.scale)));
    }

    /// The place on the ground under a window pixel, for an order.
    fn place_for(&self, pixel: [f32; 2], window: Window) -> [i64; 2] {
        let edge = battle_map::EDGE as f32;
        let at = self.ground_at(pixel, window.size, window.scale);
        at.map(|v| v.clamp(-edge, edge).round() as i64)
    }

    /// The order the waiting [`Aim`] makes of a click at `pixel`, or of a
    /// box. The aim is over either way; an attack let go on a piece that
    /// is no enemy, or on a box with none in it, is no order.
    pub fn aimed(
        &mut self,
        pixel: [f32; 2],
        corners: Option<[[f32; 2]; 2]>,
        window: Window,
    ) -> Option<Order> {
        let to = self.place_for(pixel, window);
        match self.aim.take()? {
            Aim::Move => Some(Order::Move(to)),
            Aim::Patrol => Some(Order::Patrol(to)),
            Aim::Attack => {
                let under = match corners {
                    Some(c) => self.boxed(c, window),
                    None => self.under(pixel, window),
                };
                let enemy = under.iter().find(|&&p| self.whose(p) == Whose::Enemy);
                match enemy {
                    Some(&e) => self.party(e).map(Order::Attack),
                    None if under.is_empty() && corners.is_none() => Some(Order::Move(to)),
                    None => None,
                }
            }
        }
    }

    /// The order a right click gives the task forces picked: attack an
    /// enemy, or else go there (`0x533380`).
    pub fn ordered(&self, pixel: [f32; 2], window: Window) -> Option<Order> {
        let under = self.under(pixel, window);
        match under.iter().find(|&&p| self.whose(p) == Whose::Enemy) {
            Some(&e) => self.party(e).map(Order::Attack),
            None => Some(Order::Move(self.place_for(pixel, window))),
        }
    }

    /// A number key: with Ctrl the player's task forces picked become its
    /// group, else the group is picked, and one picked already is brought
    /// under the camera (`0x4d8250`, `0x4d84a0`).
    pub fn group(&mut self, number: usize, ctrl: bool) {
        let Some(group) = self.controls.groups.get(number).cloned() else {
            return;
        };
        if ctrl {
            let own = self.selected.iter().copied();
            let own = own.filter(|&p| self.whose(p) == Whose::Own).collect();
            self.controls.groups[number] = own;
            return;
        }
        let group: Vec<usize> = group.into_iter().filter(|&p| self.stands(p)).collect();
        if group.is_empty() {
            return;
        }
        if group.iter().all(|p| self.selected.contains(p)) && group.len() == self.selected.len() {
            self.focus = self.middle(&group);
            self.above = START_ABOVE;
        } else {
            self.pick(group, false, false);
        }
    }

    /// Straight above the star, looking down, unturned (Enter).
    pub fn from_above(&mut self) {
        self.focus = [0.0; 2];
        self.turn = 0.0;
        self.above = ABOVE[1];
    }

    /// The wheel turned by `notches`, with the player's setting. Another
    /// notch starts the frames anew and adds none (`0x531670`, `0x5316b0`).
    pub fn wheel(&mut self, notches: f32, sensitivity: u8) {
        if notches != 0.0 {
            // Part of a notch, from a touchpad, is that much of one.
            let part = notches.clamp(-1.0, 1.0);
            self.controls.wheel = part * f32::from(sensitivity) * NOTCH;
        }
    }

    /// Moves the camera on by `seconds` as it is driven, and after what it
    /// follows.
    pub fn steer(&mut self, drive: Drive, seconds: f32) {
        let to = drive;
        let step = GATHER * seconds;
        let now = &mut self.controls.now;
        for (v, to) in now.pan.iter_mut().zip(to.pan) {
            *v = ease(*v, to, step);
        }
        now.turn = ease(now.turn, to.turn.clamp(-1.0, 1.0), step);
        now.tilt = ease(now.tilt, to.tilt.clamp(-1.0, 1.0), step);
        let now = *now;
        let far = PAN * seconds / self.zoom;
        self.slide(now.pan[0] * far, -now.pan[1] * far);
        self.turn = (self.turn + now.turn * SWING * seconds).rem_euclid(TAU);
        self.above = (self.above + now.tilt * SWING * seconds).clamp(ABOVE[0], ABOVE[1]);
        // One long step would zoom many times as far as its frames do.
        self.controls.owed += seconds;
        while self.controls.owed >= FRAME * 0.999 {
            self.controls.owed -= FRAME;
            self.zoom_frame(drive.zoom);
        }
        self.go_after(seconds);
    }

    /// A frame of the zoom, driven by the keys and the wheel.
    fn zoom_frame(&mut self, keys: f32) {
        let c = &mut self.controls;
        let turned = if c.wheel == 0.0 {
            0.0
        } else {
            c.wheel.signum()
        };
        c.wheel = ease(c.wheel, 0.0, 1.0);
        let to = (keys + turned).clamp(-1.0, 1.0);
        c.now.zoom = ease(c.now.zoom, to, GATHER * FRAME);
        let by = c.now.zoom * CLOSER * FRAME;
        self.zoom_by(1.0 + by);
    }

    /// Moves the camera on towards what it follows, if it does.
    fn go_after(&mut self, seconds: f32) {
        let picked = self.picked();
        if !self.controls.follow || picked.is_empty() {
            self.controls.pace = 0.0;
            return;
        }
        let to = self.middle(&picked);
        let far = apart(self.focus, to);
        let pace = (self.controls.pace + HASTE * seconds).min(far * CLOSES);
        self.controls.pace = pace;
        if far > 0.0 {
            let k = (pace * seconds / far).min(1.0);
            let edge = EDGE as f32;
            for i in 0..2 {
                let v = self.focus[i] + (to[i] - self.focus[i]) * k;
                self.focus[i] = v.clamp(-edge, edge);
            }
        }
    }

    /// The cursor over the field at `pixel` (`0x533380`, `0x4d8db0`).
    pub fn cursor(&self) -> Kind {
        let over = self.hover.map(|p| self.whose(p));
        match (self.aim, over) {
            (Some(Aim::Move), _) => Kind::Move,
            (Some(Aim::Patrol), _) => Kind::Patrol,
            (Some(Aim::Attack), Some(Whose::Enemy)) => Kind::Attacking,
            (Some(Aim::Attack), Some(Whose::Own)) => Kind::Invalid,
            (Some(Aim::Attack), _) => Kind::Attack,
            (None, Some(Whose::Own)) => Kind::Friend,
            (None, Some(Whose::Enemy)) => Kind::Enemy,
            (None, _) => Kind::Arrow,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_view::tests::{allied, battle};
    use moo3_core::EmpireId;
    use moo3_sim::battle_orders::Party;

    const WINDOW: Window = Window {
        size: [800.0, 600.0],
        scale: 1.0,
    };
    const SHIFT: With = With {
        shift: true,
        ctrl: false,
    };

    /// The first empire's ship is piece 0; the second's ship is 1 and its
    /// planet 2. All of the battle is in sight.
    fn seen() -> View {
        let mut v = battle().seen_by(Some(EmpireId(1)), None);
        v.focus = [0.0; 2];
        v.zoom = 0.025;
        v.above = ABOVE[1];
        v.turn = 0.0;
        v
    }

    fn pixel(v: &View, piece: usize) -> [f32; 2] {
        v.lens(WINDOW.size, 1.0).spot(v.spot(piece).0)
    }

    fn click(v: &mut View, piece: usize, with: With) {
        let at = pixel(v, piece);
        v.controls.last = None;
        v.click(at, WINDOW, with, Instant::now(), |_, _| None);
    }

    #[test]
    fn a_click_picks_one_and_shift_more_of_its_kind() {
        let mut v = seen();
        assert_eq!([0, 1, 2].map(|p| v.whose(p)), {
            [Whose::Own, Whose::Enemy, Whose::Enemy]
        });
        click(&mut v, 0, With::default());
        assert_eq!(v.selected, [0]);
        // Nothing there: it stays.
        v.click(
            [5.0, 5.0],
            WINDOW,
            With::default(),
            Instant::now(),
            |_, _| None,
        );
        assert_eq!(v.selected, [0]);
        click(&mut v, 1, SHIFT);
        assert_eq!(v.selected, [1]);
        click(&mut v, 2, SHIFT);
        assert_eq!(v.selected, [1, 2]);
        click(&mut v, 1, SHIFT);
        assert_eq!(v.selected, [2]);
    }

    /// An ally's is picked with one's own, by either of them.
    #[test]
    fn an_allys_is_picked_with_ones_own() {
        for me in [1, 3] {
            let v = allied().seen_by(Some(EmpireId(me)), None);
            let whose = [0, 1, 2, 3].map(|p| v.whose(p));
            use Whose::{Enemy, Own};
            assert_eq!(whose, [Own, Enemy, Enemy, Own]);
            let of = seen();
            let mut w = v;
            (w.focus, w.zoom) = (of.focus, of.zoom);
            (w.above, w.turn) = (of.above, of.turn);
            click(&mut w, 0, With::default());
            click(&mut w, 3, SHIFT);
            assert_eq!(w.selected, [0, 3]);
        }
    }

    /// One click opens the box on what is under it, a planet too; picking
    /// more leaves it there while that one stays picked (`0x4d6d50`).
    #[test]
    fn the_only_one_picked_has_its_figures_shown() {
        let mut v = seen();
        assert_eq!(v.detailed_piece(), None);
        click(&mut v, 2, With::default());
        assert_eq!(v.detailed_piece(), Some(2));
        click(&mut v, 1, SHIFT);
        assert_eq!(
            (v.selected.as_slice(), v.detailed_piece()),
            (&[2, 1][..], Some(2))
        );
        click(&mut v, 2, SHIFT);
        assert_eq!(v.detailed_piece(), Some(1));
        // Several at once: none until its picture is clicked.
        v.selected.clear();
        let all = [pixel(&v, 1), pixel(&v, 2)];
        let round = [all[0].map(|x| x + 9.0), all[1].map(|x| x - 9.0)];
        v.pick_box(round, WINDOW, false);
        assert_eq!((v.selected.len(), v.detailed_piece()), (2, None));
        v.detail = Some(2);
        assert_eq!(v.detailed_piece(), Some(2));
    }

    #[test]
    fn a_box_picks_the_players_own_first() {
        let mut v = seen();
        let all = [[0.0, 0.0], [800.0, 600.0]];
        v.pick_box(all, WINDOW, false);
        assert_eq!(v.selected, [0]);
        // Drawn from any corner.
        let a = pixel(&v, 1);
        let b = pixel(&v, 2);
        let round = [[a[0] + 9.0, a[1] + 9.0], [b[0] - 9.0, b[1] - 9.0]];
        v.pick_box(round, WINDOW, false);
        assert_eq!(v.selected, [1, 2]);
        v.pick_box([[0.0; 2], [3.0; 2]], WINDOW, false);
        assert_eq!(v.selected, [1, 2]);
    }

    #[test]
    fn a_double_click_picks_the_players_alike() {
        let mut v = seen();
        let at = pixel(&v, 0);
        let now = Instant::now();
        v.selected = vec![1];
        v.click(at, WINDOW, With::default(), now, |_, _| {
            Some("Carrier".into())
        });
        let soon = now + Duration::from_millis(200);
        assert!(v.controls.last.is_some());
        v.click(at, WINDOW, With::default(), soon, |_, _| {
            Some("Carrier".into())
        });
        assert_eq!(v.selected, [0]);
        // The pair is over: a third click is a first one.
        assert!(v.controls.last.is_none());
    }

    #[test]
    fn a_right_click_attacks_or_goes_there() {
        let v = seen();
        let enemy = Party::TaskForce(moo3_core::TaskForceId(1));
        assert_eq!(v.ordered(pixel(&v, 1), WINDOW), Some(Order::Attack(enemy)));
        // One's own ship is a place like another.
        let Some(Order::Move(to)) = v.ordered(pixel(&v, 0), WINDOW) else {
            panic!("not a move");
        };
        assert!((to[1] + 10_000).abs() < 5, "{to:?}");
    }

    #[test]
    fn a_waiting_order_takes_its_place_or_enemy() {
        let mut v = seen();
        let enemy = Party::Planet(0);
        let aim = |v: &mut View, aim, at, corners| {
            v.aim = Some(aim);
            let order = v.aimed(at, corners, WINDOW);
            assert_eq!(v.aim, None);
            order
        };
        let at = pixel(&v, 2);
        assert_eq!(
            aim(&mut v, Aim::Attack, at, None),
            Some(Order::Attack(enemy))
        );
        let own = pixel(&v, 0);
        assert_eq!(aim(&mut v, Aim::Attack, own, None), None);
        let open = [100.0, 300.0];
        let there = aim(&mut v, Aim::Attack, open, None);
        assert!(matches!(there, Some(Order::Move(_))));
        let empty = Some([[0.0; 2], [9.0; 2]]);
        assert_eq!(aim(&mut v, Aim::Attack, open, empty), None);
        let patrol = aim(&mut v, Aim::Patrol, open, None);
        assert!(matches!(patrol, Some(Order::Patrol(_))));
    }

    #[test]
    fn the_cursor_says_what_a_click_does() {
        let mut v = seen();
        let mut at = |aim, hover| {
            (v.aim, v.hover) = (aim, hover);
            v.cursor()
        };
        assert_eq!(at(None, None), Kind::Arrow);
        assert_eq!(at(None, Some(0)), Kind::Friend);
        assert_eq!(at(None, Some(1)), Kind::Enemy);
        assert_eq!(at(Some(Aim::Attack), None), Kind::Attack);
        assert_eq!(at(Some(Aim::Attack), Some(1)), Kind::Attacking);
        assert_eq!(at(Some(Aim::Attack), Some(0)), Kind::Invalid);
        assert_eq!(at(Some(Aim::Move), Some(1)), Kind::Move);
        assert_eq!(at(Some(Aim::Patrol), None), Kind::Patrol);
    }

    #[test]
    fn a_number_keeps_a_group_and_shows_it() {
        let mut v = seen();
        v.selected = vec![0];
        v.group(3, true);
        v.selected = vec![1];
        // Only one's own make a group.
        v.group(4, true);
        v.group(4, false);
        assert_eq!(v.selected, [1]);
        v.group(3, false);
        assert_eq!((v.selected.as_slice(), v.focus), (&[0][..], [0.0; 2]));
        v.group(3, false);
        assert_eq!((v.focus, v.above), (v.spot(0).0, START_ABOVE));
    }

    #[test]
    fn held_keys_gather_speed_and_the_wheel_dies_away() {
        let mut v = seen();
        let right = Drive::of([MapMove::Scroll([1, 0])], None);
        assert_eq!(right, Drive::of([], Some([1, 0])));
        v.steer(right, 0.1);
        let first = v.focus[0];
        v.steer(right, 0.1);
        assert!(v.focus[0] - first > first && first > 0.0);
        for _ in 0..9 {
            v.steer(Drive::default(), 0.1);
        }
        let rest = v.focus;
        v.steer(Drive::default(), 0.1);
        assert_eq!(v.focus, rest);
        // `;` lowers the camera and `=` nears it.
        let keys = [MapMove::Tilt { back: false }, MapMove::Zoom { out: false }];
        let (above, zoom) = (v.above, v.zoom);
        v.steer(Drive::of(keys, None), 0.1);
        assert!(v.above < above && v.zoom > zoom);
        let mut v = seen();
        v.wheel(1.0, 4);
        for _ in 0..30 {
            v.steer(Drive::default(), 0.02);
        }
        let once = v.zoom;
        assert!(once > 0.025 * 1.6 && once < 0.025 * 1.9, "{once}");
        v.steer(Drive::default(), 0.02);
        assert_eq!(v.zoom, once);
    }

    /// QA's port drew slowly, and three notches zoomed all the way out.
    #[test]
    fn a_notch_zooms_as_far_however_slow_the_battle_is_drawn() {
        let zoomed = |step: f32, notches: usize| {
            let mut v = seen();
            v.zoom = 0.12;
            for _ in 0..notches {
                v.wheel(-1.0, 4);
            }
            for _ in 0..(1.0 / step) as usize {
                v.steer(Drive::default(), step);
            }
            v.zoom / 0.12
        };
        let smooth = zoomed(FRAME, 1);
        assert!((0.55..0.65).contains(&smooth), "{smooth}");
        for step in [0.04, 0.1, 0.25] {
            let slow = zoomed(step, 1);
            assert!((slow - smooth).abs() < 0.03, "{step}: {slow} {smooth}");
        }
        // Notches in one frame are one, as in the original.
        assert_eq!(zoomed(FRAME, 3), smooth);
    }

    #[test]
    fn the_camera_follows_what_is_picked() {
        let mut v = seen();
        v.selected = vec![0];
        v.steer(Drive::default(), 0.1);
        assert_eq!(v.focus, [0.0; 2]);
        v.controls.follow = true;
        for _ in 0..100 {
            v.steer(Drive::default(), 0.1);
        }
        assert!(apart(v.focus, v.spot(0).0) < 10.0, "{:?}", v.focus);
        v.from_above();
        assert_eq!((v.focus, v.turn, v.above), ([0.0; 2], 0.0, ABOVE[1]));
    }
}
