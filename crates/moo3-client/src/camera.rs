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
}

/// The closest and farthest the map zooms, in pixels per parsec.
pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 200.0;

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
        }
    }

    /// The pixel a galaxy point is drawn at.
    pub fn to_screen(&self, p: [f32; 2]) -> [f32; 2] {
        [
            (p[0] - self.center[0]) * self.zoom + self.viewport[0] / 2.0,
            (p[1] - self.center[1]) * self.zoom + self.viewport[1] / 2.0,
        ]
    }

    /// The galaxy point under a pixel.
    pub fn to_world(&self, px: [f32; 2]) -> [f32; 2] {
        [
            (px[0] - self.viewport[0] / 2.0) / self.zoom + self.center[0],
            (px[1] - self.viewport[1] / 2.0) / self.zoom + self.center[1],
        ]
    }

    /// Moves the map by a drag of `dx, dy` pixels.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.center[0] -= dx / self.zoom;
        self.center[1] -= dy / self.zoom;
    }

    /// Zooms by `factor`, keeping the galaxy point under `px` where it is.
    pub fn zoom_at(&mut self, px: [f32; 2], factor: f32) {
        let before = self.to_world(px);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.to_world(px);
        self.center[0] += before[0] - after[0];
        self.center[1] += before[1] - after[1];
    }

    /// Centres and zooms so that the box from `min` to `max` fills the
    /// window, with a margin.
    pub fn fit(&mut self, min: [f32; 2], max: [f32; 2]) {
        self.center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
        let w = (max[0] - min[0]).max(1.0);
        let h = (max[1] - min[1]).max(1.0);
        let zoom = (self.viewport[0] / w).min(self.viewport[1] / h) * 0.9;
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// The view a game opens on, as the original's: `home` at the centre,
    /// [`OPENING_ZOOM`] pixels a parsec of the original's screen, which
    /// the window shows `scale` times as big.
    pub fn open_on(&mut self, home: [f32; 2], scale: f32) {
        self.center = home;
        self.zoom = (OPENING_ZOOM * scale).clamp(MIN_ZOOM, MAX_ZOOM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn screen_and_world_round_trip() {
        let mut c = Camera::new([800.0, 600.0]);
        c.center = [10.0, -5.0];
        c.zoom = 4.0;
        assert!(close(c.to_screen([10.0, -5.0]), [400.0, 300.0]));
        // A larger y is lower on the screen, as in the original.
        assert!(c.to_screen([10.0, 0.0])[1] > 300.0);
        let p = [37.5, 12.25];
        assert!(close(c.to_world(c.to_screen(p)), p));
    }

    #[test]
    fn the_opening_view_matches_the_originals_turn_one_map() {
        // Unuk and Zhardan from the original's turn-1 save; on its
        // 800 by 600 screen Zhardan's star is 320 left of and 237 above
        // Unuk's.
        let unuk = [-4.340866, 67.89087];
        let zhardan = [-57.341843, 28.423813];
        let mut c = Camera::new([800.0, 600.0]);
        c.open_on(unuk, 1.0);
        let at = c.to_screen(zhardan);
        assert!((at[0] - (400.0 - 320.0)).abs() < 2.0, "{at:?}");
        assert!((at[1] - (300.0 - 237.0)).abs() < 2.0, "{at:?}");
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut c = Camera::new([800.0, 600.0]);
        let cursor = [600.0, 100.0];
        let under = c.to_world(cursor);
        c.zoom_at(cursor, 2.5);
        assert!(close(c.to_world(cursor), under));
        c.zoom_at(cursor, 1e9);
        assert_eq!(c.zoom, MAX_ZOOM);
    }

    #[test]
    fn pan_follows_the_drag() {
        let mut c = Camera::new([800.0, 600.0]);
        let p = [3.0, 4.0];
        let before = c.to_screen(p);
        c.pan(20.0, -10.0);
        assert!(close(c.to_screen(p), [before[0] + 20.0, before[1] - 10.0]));
    }

    #[test]
    fn fit_shows_the_whole_box() {
        let mut c = Camera::new([800.0, 600.0]);
        c.fit([-100.0, -50.0], [300.0, 50.0]);
        for p in [[-100.0, -50.0], [300.0, 50.0]] {
            let s = c.to_screen(p);
            assert!((0.0..=800.0).contains(&s[0]) && (0.0..=600.0).contains(&s[1]));
        }
    }
}
