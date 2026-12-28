//! What the window's next drawing has to do first.
//!
//! Input can come faster than a full screen is laid out and sent to the
//! graphics card, and the window is drawn only once no input waits. So a
//! change may just say that the screen is out of date, and a layout keeps
//! its pictures here: the drawing lays out once and sends only the last.
//! What turns by itself is drawn anew in its place, without a layout.

use crate::image::{Image, Placed};
use crate::turning::{Part, Spot};

#[derive(Default)]
pub struct Frame {
    stale: bool,
    /// The pictures over the map, as last laid out.
    pictures: Vec<Placed>,
    /// Where the parts that turn are in it and among the map's stars, if
    /// each was found.
    spots: Option<Vec<Spot>>,
    due: Option<Due>,
}

/// What a drawing has to send to the graphics card.
#[derive(Debug, Clone, PartialEq)]
pub enum Due {
    /// All pictures, and with `scene` the map and its stars.
    All { scene: bool },
    /// These of the map's stars and of the pictures over it.
    Some { stars: Vec<usize>, over: Vec<usize> },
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
        let scene = scene || self.due == Some(Due::All { scene: true });
        self.pictures = pictures;
        self.spots = None;
        self.due = Some(Due::All { scene });
    }

    /// The pictures over the map.
    pub fn pictures(&self) -> &[Placed] {
        &self.pictures
    }

    /// Where the parts that turn are in what was just laid out.
    pub fn turns(&mut self, spots: Option<Vec<Spot>>) {
        self.spots = spots;
    }

    /// Puts each part that turns in its place as `draw` has it now; `stars`
    /// are the map's. Only those `of` picks. False when the screen has to be
    /// laid out for it, also if none is there.
    pub fn turn(
        &mut self,
        stars: &mut [Placed],
        of: impl Fn(&Part) -> bool,
        mut draw: impl FnMut(&Part) -> Option<Image>,
    ) -> bool {
        let Some(spots) = self.spots.as_ref().filter(|_| !self.stale) else {
            return false;
        };
        if !spots.iter().any(|s| of(&s.part)) {
            return false;
        }
        let (mut in_stars, mut in_over) = (Vec::new(), Vec::new());
        for s in spots.iter().filter(|s| of(&s.part)) {
            let Some(now) = draw(&s.part) else {
                return false;
            };
            let lists = [
                (&mut *stars, &s.stars, &mut in_stars),
                (&mut self.pictures[..], &s.over, &mut in_over),
            ];
            for (list, places, changed) in lists {
                for &i in places {
                    let Some(p) = list.get_mut(i) else {
                        return false;
                    };
                    // A picture of another size may have another place.
                    if [p.image.width, p.image.height] != [now.width, now.height] {
                        return false;
                    }
                    if p.image != now {
                        p.image = now.clone();
                        changed.push(i);
                    }
                }
            }
        }
        match &mut self.due {
            Some(Due::All { .. }) => {}
            Some(Due::Some { stars, over }) => {
                stars.extend(in_stars);
                over.extend(in_over);
            }
            None => {
                self.due = Some(Due::Some {
                    stars: in_stars,
                    over: in_over,
                });
            }
        }
        true
    }

    /// What the drawing has to send to the graphics card, once.
    pub fn take(&mut self) -> Option<Due> {
        self.due.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(v: u8) -> Image {
        Image {
            words: 0,
            lift: 0,
            width: 1,
            height: 1,
            rgba: vec![v; 4],
        }
    }

    fn pictures(n: usize) -> Vec<Placed> {
        vec![Placed::at(dot(0), [0.0; 2]); n]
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
        assert_eq!(f.pictures().len(), 3);
        let all = |scene| Some(Due::All { scene });
        assert_eq!(f.take(), all(true), "the map before it was never sent");
        f.show(pictures(2), false);
        assert_eq!(f.take(), all(false));
    }

    fn turning(stars: Vec<usize>, over: Vec<usize>) -> Option<Vec<Spot>> {
        let part = Part::Target(1);
        Some(vec![Spot { part, stars, over }])
    }

    #[test]
    fn a_step_changes_only_what_turns() {
        let mut f = Frame::default();
        let mut stars = pictures(2);
        f.show(pictures(3), true);
        f.turns(turning(vec![1], vec![2]));
        // Before anything was sent, all of it still is.
        assert!(f.turn(&mut stars, Part::steps, |_| Some(dot(1))));
        assert_eq!(f.take(), Some(Due::All { scene: true }));
        assert!(f.turn(&mut stars, Part::steps, |_| Some(dot(2))));
        assert_eq!([&stars[0].image, &stars[1].image], [&dot(0), &dot(2)]);
        assert_eq!(f.pictures()[1].image, dot(0));
        assert_eq!(f.pictures()[2].image, dot(2));
        let (stars_due, over) = (vec![1], vec![2]);
        assert_eq!(
            f.take(),
            Some(Due::Some {
                stars: stars_due,
                over
            })
        );
    }

    #[test]
    fn a_step_that_needs_a_layout_says_so() {
        let mut f = Frame::default();
        f.show(pictures(1), true);
        assert!(!f.turn(&mut [], Part::steps, |_| Some(dot(1))), "not found");
        f.turns(turning(vec![], vec![0]));
        assert!(!f.turn(&mut [], Part::steps, |_| None));
        assert!(
            !f.turn(&mut [], Part::steps, |_| Some(Image::new(2, 1))),
            "another size"
        );
        assert!(f.turn(&mut [], Part::steps, |_| Some(dot(1))));
        assert!(!f.turn(&mut [], |p| !p.steps(), |_| Some(dot(2))), "none");
        f.change();
        assert!(
            !f.turn(&mut [], Part::steps, |_| Some(dot(1))),
            "out of date"
        );
        f.laid_out();
        f.show(pictures(1), true);
        assert!(
            !f.turn(&mut [], Part::steps, |_| Some(dot(1))),
            "a new layout"
        );
    }
}
