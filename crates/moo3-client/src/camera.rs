//! The galaxy map's view: which point of the galaxy is at the window's
//! centre and how many pixels a parsec takes.

/// Screen pixels and the galaxy both have y growing downwards: the
/// original draws a star with a larger y lower on the screen (its turn-1
/// map has Zhardan up and to the left of Unuk, whose y is the larger).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The galaxy point at the window's centre, in parsecs.
    pub center: [f32; 2],
    /// Pixels per parsec.
    pub zoom: f32,
    /// The window's size in pixels.
    pub viewport: [f32; 2],
    /// How far the map is turned about the line of sight and tilted, in
    /// radians; 0 and 0 as a game opens.
    pub turn: f32,
    pub tilt: f32,
}

/// The farthest and closest the map zooms, in pixels of the original's
/// 800 by 600 screen a parsec (`0x567c00`).
pub const MIN_ZOOM: f32 = 1.0;
pub const MAX_ZOOM: f32 = 6.0;

/// The map writes no names and draws no system panel or empire marks at
/// this many pixels a parsec or fewer (`0x90f268`, `+0xe8`).
pub const FAR_ZOOM: f32 = 2.5;

/// How many pixels of the original's 800 by 600 screen a parsec takes
/// when a game opens. Measured on the original's turn-1 map: its
/// neighbours lie 6.0 pixels a parsec from the home star, across and
/// down alike, so the view is straight from above.
pub const OPENING_ZOOM: f32 = 6.0;

impl Camera {
    pub fn new(viewport: [f32; 2]) -> Self {
        Camera {
            center: [0.0, 0.0],
            zoom: 1.0,
            viewport,
            turn: 0.0,
            tilt: 0.0,
        }
    }

    /// A galaxy point as the turned map has it, from the middle of the
    /// view: across the screen, down it, and towards the viewer. The map
    /// is turned about the line of sight, then tilted about the screen's
    /// own level line (`0x6eb780`); nothing shrinks with distance.
    pub fn turned(&self, p: [f32; 3]) -> [f32; 3] {
        let (rs, rc) = self.turn.sin_cos();
        let (ts, tc) = self.tilt.sin_cos();
        let (x, y) = (p[0] - self.center[0], p[1] - self.center[1]);
        let down = x * rs + y * rc;
        [
            x * rc - y * rs,
            down * tc - p[2] * ts,
            down * ts + p[2] * tc,
        ]
    }

    /// The point of the plane drawn where the galaxy point `p` is, on a
    /// map that is not turned: what the shaders take.
    pub fn flat(&self, p: [f32; 3]) -> [f32; 2] {
        let t = self.turned(p);
        [t[0] + self.center[0], t[1] + self.center[1]]
    }

    /// The pixel a galaxy point is drawn at, and how many pixels it is
    /// nearer the viewer than the view's middle.
    pub fn project(&self, p: [f32; 3]) -> ([f32; 2], f32) {
        let t = self.turned(p).map(|v| v * self.zoom);
        let half = self.viewport.map(|v| v / 2.0);
        ([t[0] + half[0], t[1] + half[1]], t[2])
    }

    /// The pixel a galaxy point is drawn at.
    pub fn to_screen(&self, p: [f32; 3]) -> [f32; 2] {
        self.project(p).0
    }

    /// Moves the map by a drag of `dx, dy` pixels, along the screen's
    /// axes however it is turned (`0x5676f0`, `0x5677c0`): a map seen from
    /// behind goes the other way up, and a tilted one lags the pointer.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (s, c) = self.turn.sin_cos();
        let dy = if self.tilt.cos() < 0.0 { -dy } else { dy };
        self.center[0] -= (dx * c + dy * s) / self.zoom;
        self.center[1] -= (dy * c - dx * s) / self.zoom;
    }

    /// Moves the map by what the right button dragged it, `dx, dy` pixels,
    /// in one picture (`0x567c00`, `0x5676f0`): 2.35 times as far as the
    /// pointer at the speed `setting` (`MapScrollingSpeed`) 50 and the
    /// closest zoom. As in the original it goes by whole steps of a third of
    /// a parsec on the screen, what is over is lost, and more than 127 steps
    /// turn round (a signed byte).
    pub fn drag(&mut self, dx: f32, dy: f32, setting: u32) {
        // In the original's pixels, so that a bigger window goes as far.
        let scale = self.scale();
        let zoom = self.zoom / scale;
        // The original's third, a little over one: whole steps fall short.
        let step = f64::from(zoom) * f64::from(0.333_333_34_f32);
        let [across, down] = [dx, dy].map(|d| f64::from(d / scale) / step);
        // The original keeps the way down in 32 bits before it cuts it to
        // whole steps, which rounds 2.9999999 up to 3, and the way across
        // not: 6 pixels at the closest zoom are 2 steps across and 3 down.
        let steps = [across as i32, down as f32 as i32].map(|n| f32::from(n as i8));
        let by = 0.01 * crate::cursors::scroll_speed(setting, zoom) * self.zoom;
        self.pan(steps[0] * by, steps[1] * by);
    }

    /// Keeps the middle of the view near the stars, whose box is `lo` to
    /// `hi` (`0x5678e0`). The original cuts the box to whole parsecs and
    /// holds it against the middle with its sign turned, so it lies mirrored.
    pub fn keep_in(&mut self, (lo, hi): ([f32; 2], [f32; 2])) {
        for i in 0..2 {
            let (lo, hi) = (lo[i].min(0.0).trunc(), hi[i].max(0.0).trunc());
            self.center[i] = self.center[i].clamp(-hi, -lo);
        }
    }

    /// Turns and tilts the map by these parts of a circle, without end.
    pub fn turn_by(&mut self, turn: f32, tilt: f32) {
        use std::f32::consts::TAU;
        self.turn = (self.turn + turn * TAU).rem_euclid(TAU);
        self.tilt = (self.tilt + tilt * TAU).rem_euclid(TAU);
    }

    /// The map seen straight from above again, as it opens (`0x5678c0`).
    pub fn level(&mut self) {
        self.turn = 0.0;
        self.tilt = 0.0;
    }

    /// How big the window shows the original's 800 by 600 screen.
    fn scale(&self) -> f32 {
        crate::main_screen::fit(self.viewport).0.max(0.01)
    }

    fn limited(&self, zoom: f32) -> f32 {
        zoom.clamp(MIN_ZOOM * self.scale(), MAX_ZOOM * self.scale())
    }

    /// Whether the map is close enough for the stars' names.
    pub fn near(&self) -> bool {
        self.zoom / self.scale() > FAR_ZOOM
    }

    /// The window has a new size: the same part of the galaxy shows. A
    /// minimised one has none, and the view waits as it is.
    pub fn resize(&mut self, viewport: [f32; 2]) {
        if viewport.iter().any(|v| *v < 1.0) {
            return;
        }
        let before = self.scale();
        self.viewport = viewport;
        self.zoom = self.limited(self.zoom / before * self.scale());
    }

    /// Zooms by `factor` about the middle of the view (`0x567c00`).
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = self.limited(self.zoom * factor);
    }

    /// Goes to `at` as close as the map gets, turned as it is.
    pub fn look_at(&mut self, at: [f32; 2]) {
        self.center = at;
        self.zoom = self.limited(OPENING_ZOOM * self.scale());
    }

    /// Goes to the star at `at`, which the original does by whole parsecs:
    /// the fraction is cut off, and the star is that far from the middle
    /// (`0x570a70`; a ship picture's place is not cut, `0x570ea0`).
    pub fn look_at_star(&mut self, at: [f32; 2]) {
        self.look_at(at.map(f32::trunc));
    }

    /// Centres and zooms so that the box from `min` to `max` fills the
    /// window, with a margin.
    pub fn fit(&mut self, min: [f32; 2], max: [f32; 2]) {
        self.level();
        self.center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
        let w = (max[0] - min[0]).max(1.0);
        let h = (max[1] - min[1]).max(1.0);
        let zoom = (self.viewport[0] / w).min(self.viewport[1] / h) * 0.9;
        self.zoom = self.limited(zoom);
    }

    /// The view a game opens on, as the original's: at the star `home`,
    /// [`OPENING_ZOOM`] pixels a parsec of the original's screen, however
    /// big the window shows it.
    pub fn open_on(&mut self, home: [f32; 2]) {
        self.level();
        self.look_at_star(home);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn a_larger_y_is_lower_on_the_screen() {
        let mut c = Camera::new([800.0, 600.0]);
        c.center = [10.0, -5.0];
        c.zoom = 4.0;
        assert!(close(c.to_screen([10.0, -5.0, 9.0]), [400.0, 300.0]));
        assert!(c.to_screen([10.0, 0.0, 0.0])[1] > 300.0);
    }

    #[test]
    fn the_map_turns_and_tilts_as_the_originals() {
        let mut c = Camera::new([800.0, 600.0]);
        // A quarter turn clockwise: what was right of the middle is below.
        c.turn_by(0.25, 0.0);
        assert!(close(c.to_screen([10.0, 0.0, 0.0]), [400.0, 310.0]));
        // A drag still follows the pointer.
        let before = c.to_screen([3.0, 4.0, 0.0]);
        c.pan(20.0, -10.0);
        let after = c.to_screen([3.0, 4.0, 0.0]);
        assert!(close(after, [before[0] + 20.0, before[1] - 10.0]));
        c.center = [0.0; 2];
        c.level();
        // Tilted, a star above the plane goes up the screen and one at the
        // foot of it comes nearer.
        c.turn_by(0.0, 0.05);
        assert!(c.to_screen([0.0, 0.0, 10.0])[1] < 300.0);
        assert!(c.project([0.0, 10.0, 0.0]).1 > 0.0);
        // Once round is back where it was.
        for _ in 0..19 {
            c.turn_by(0.0, 0.05);
        }
        assert!(close(c.to_screen([7.0, 8.0, 0.0]), [407.0, 308.0]));
    }

    #[test]
    fn the_opening_view_matches_the_originals_turn_one_map() {
        // Unuk and Zhardan from the original's turn-1 save; on its
        // 800 by 600 screen Zhardan's star is 320 left of and 237 above
        // Unuk's.
        let unuk = [-4.340866, 67.89087];
        let zhardan = [-57.341843, 28.423813, 0.0];
        let mut c = Camera::new([800.0, 600.0]);
        c.open_on(unuk);
        let home = c.to_screen([unuk[0], unuk[1], 0.0]);
        let at = c.to_screen(zhardan);
        assert!((home[0] - at[0] - 320.0).abs() < 2.0, "{at:?}");
        assert!((home[1] - at[1] - 237.0).abs() < 2.0, "{at:?}");
    }

    /// Read from the running original's memory: where the map was centred on
    /// two saves, and the pixel it drew the home star at.
    #[test]
    fn a_star_is_looked_at_by_whole_parsecs() {
        let voross = [43.742096, 10.56543];
        let mut c = Camera::new([800.0, 600.0]);
        c.look_at_star(voross);
        assert_eq!(c.center, [43.0, 10.0]);
        let at = c.to_screen([voross[0], voross[1], 22.0]);
        assert!(close(at, [404.45258, 303.39258]), "{at:?}");
        c.open_on([-4.340866, 67.89087]);
        assert_eq!(c.center, [-4.0, 67.0]);
        // A ship picture is looked at where it is.
        c.look_at(voross);
        assert_eq!(c.center, voross);
    }

    /// Measured in the running original (HUMAN turn 5): how far a drag of
    /// so many pixels both ways a picture moved the map, across and down.
    #[test]
    fn a_drag_goes_by_whole_steps_a_picture() {
        for (scale, zoom, times, pixels, far) in [
            (1.0, 6.0, 1, 100.0, [38.3446, 39.1271]),
            (1.0, 6.0, 10, 10.0, [31.3017, 39.1271]),
            (1.0, 6.0, 30, 3.0, [23.4763, 23.4763]),
            (1.0, 6.0, 50, 2.0, [0.0, 39.1271]),
            // The farthest zoom, and one between that is no whole number.
            (1.0, 1.0, 10, 6.0, [85.0, 90.0]),
            (1.0, 1.0, 50, 2.0, [125.0, 150.0]),
            (1.0, 4.0225, 50, 2.0, [35.405, 35.405]),
            // The same in a window twice as big.
            (2.0, 6.0, 10, 20.0, [31.3017, 39.1271]),
            // Too far for one picture: 149 steps are 107 the other way.
            (1.0, 6.0, 1, 300.0, [-83.732, -82.9495]),
        ] {
            let mut c = Camera::new([800.0 * scale, 600.0 * scale]);
            c.zoom = zoom * scale;
            for _ in 0..times {
                c.drag(-pixels, -pixels, 50);
            }
            let near = (0..2).all(|i| (c.center[i] - far[i]).abs() < 0.01);
            assert!(near, "{zoom} {pixels} {c:?}");
        }
    }

    /// Seen in the original on KLACKON turn 200 (QA): 100 pixels left and 50
    /// up in 8 pictures move the view 207 pixels across and 112 up. Its 6
    /// pixels a picture are 2 steps across, but 3 up.
    #[test]
    fn a_drag_goes_farther_up_than_across() {
        for scale in [1.0, 1.28, 4.0 / 3.0, 1.5, 1.8, 2.0, 2.4] {
            let mut c = Camera::new([800.0 * scale, 600.0 * scale]);
            c.zoom_by(1e9);
            let mut from = [500.0_f32, 350.0];
            for i in 1..=8 {
                let to = [
                    500.0 - (12.5 * i as f32).floor(),
                    350.0 - (6.25 * i as f32).floor(),
                ];
                c.drag((to[0] - from[0]) * scale, (to[1] - from[1]) * scale, 50);
                from = to;
            }
            let moved = c.center.map(|v| v * MAX_ZOOM);
            assert!((moved[0] - 206.6).abs() < 0.1, "{scale} {moved:?}");
            assert!((moved[1] - 112.7).abs() < 0.1, "{scale} {moved:?}");
        }
    }

    /// Where the original's map stopped on HUMAN turn 1.
    #[test]
    fn the_box_that_stops_the_map_is_mirrored() {
        let stars = ([-273.54, -194.59], [264.5, 187.08]);
        let mut c = Camera::new([800.0, 600.0]);
        for (to, stops) in [
            ([-900.0, -900.0], [-264.0, -187.0]),
            ([900.0, 900.0], [273.0, 194.0]),
        ] {
            c.center = to;
            c.keep_in(stars);
            assert_eq!(c.center, stops);
        }
    }

    #[test]
    fn zoom_keeps_the_middle_and_its_limits() {
        let mut c = Camera::new([800.0, 600.0]);
        c.center = [12.0, 34.0];
        c.zoom_by(2.4);
        assert_eq!(c.center, [12.0, 34.0]);
        assert!(!c.near());
        c.zoom_by(1e9);
        assert_eq!(c.zoom, MAX_ZOOM);
        assert!(c.near());
        // A window twice as big shows the same stars, and no closer.
        c.resize([1600.0, 1200.0]);
        assert_eq!(c.zoom, MAX_ZOOM * 2.0);
        c.zoom_by(1e-9);
        assert_eq!(c.zoom, MIN_ZOOM * 2.0);
    }

    #[test]
    fn a_series_of_resizes_leaves_the_view_as_it_was() {
        let mut c = Camera::new([1560.0, 830.0]);
        c.open_on([12.0, 34.0]);
        c.zoom_by(0.5);
        c.turn_by(0.1, 0.05);
        let before = c;
        let sizes = [
            [700.0, 860.0],
            [1560.0, 560.0],
            // Minimised.
            [0.0, 0.0],
            [2560.0, 1440.0],
            [160.0, 40.0],
            [1560.0, 830.0],
        ];
        for size in sizes {
            c.resize(size);
            assert_eq!(c.center, before.center);
            let zoom = c.zoom / c.scale() / (before.zoom / before.scale());
            assert!((zoom - 1.0).abs() < 1e-4, "{size:?} {zoom}");
            assert_eq!((c.turn, c.tilt), (before.turn, before.tilt));
        }
        // A minimised window keeps the size it had.
        c.resize([0.0, 0.0]);
        assert_eq!(c.viewport, before.viewport);
    }

    #[test]
    fn pan_follows_the_drag() {
        let mut c = Camera::new([800.0, 600.0]);
        let p = [3.0, 4.0, 0.0];
        let before = c.to_screen(p);
        c.pan(20.0, -10.0);
        assert!(close(c.to_screen(p), [before[0] + 20.0, before[1] - 10.0]));
    }

    #[test]
    fn fit_shows_the_whole_box() {
        let mut c = Camera::new([800.0, 600.0]);
        c.fit([-100.0, -50.0], [300.0, 50.0]);
        for p in [[-100.0, -50.0, 0.0], [300.0, 50.0, 0.0]] {
            let s = c.to_screen(p);
            assert!((0.0..=800.0).contains(&s[0]) && (0.0..=600.0).contains(&s[1]));
        }
    }
}
