//! What the window's next drawing has to do first.
//!
//! Input can come faster than a full screen is laid out and sent to the
//! graphics card, and the window is drawn only once no input waits. So a
//! change may just say that the screen is out of date, and a layout keeps
//! its pictures here: the drawing lays out once and sends only the last.

use crate::image::Placed;

#[derive(Default)]
pub struct Frame {
    stale: bool,
    shown: Option<(Vec<Placed>, bool)>,
}

impl Frame {
    /// What shows is out of date.
    pub fn change(&mut self) {
        self.stale = true;
    }

    /// Whether the screen must be laid out before it is drawn.
    pub fn is_stale(&self) -> bool {
        self.stale
    }

    /// The screen is being laid out as things now stand.
    pub fn laid_out(&mut self) {
        self.stale = false;
    }

    /// Keeps `pictures` for the drawing in place of those before them;
    /// `scene` when the map under them is new too.
    pub fn show(&mut self, pictures: Vec<Placed>, scene: bool) {
        let scene = scene || self.shown.as_ref().is_some_and(|s| s.1);
        self.shown = Some((pictures, scene));
    }

    /// What the drawing has to send to the graphics card, once.
    pub fn take(&mut self) -> Option<(Vec<Placed>, bool)> {
        self.shown.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;

    fn pictures(n: usize) -> Vec<Placed> {
        let dot = Image {
            words: 0,
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        vec![Placed::at(dot, [0.0; 2]); n]
    }

    #[test]
    fn many_notches_are_laid_out_once() {
        let mut f = Frame::default();
        assert!(!f.is_stale());
        (0..40).for_each(|_| f.change());
        let mut layouts = 0;
        while f.is_stale() {
            f.laid_out();
            f.show(pictures(1), true);
            layouts += 1;
        }
        assert_eq!(layouts, 1);
        assert!(f.take().is_some());
        assert!(f.take().is_none(), "sent once");
    }

    #[test]
    fn only_the_last_layout_is_sent_and_a_new_map_with_it() {
        let mut f = Frame::default();
        f.show(pictures(1), true);
        f.show(pictures(3), false);
        let (last, scene) = f.take().unwrap();
        assert_eq!(last.len(), 3);
        assert!(scene, "the map laid out before it was never sent");
        f.show(pictures(2), false);
        assert!(!f.take().unwrap().1);
    }
}
