//! The parts of a screen that turn or play by themselves: ships, stations,
//! suns, planets and the markers' little animations.
//!
//! A step of theirs, every fifteenth of a second, changes nothing else on
//! the screen. So a layout notes what it drew of them ([`Turning`]), they
//! are looked up among its pictures ([`find`]), and a step draws only them
//! anew ([`Assets::turned`]) in the places they have.

use crate::assets::Assets;
use crate::battle_canvas::Canvas;
use crate::image::{Image, Placed};

/// Something that turns or plays, as it is drawn anew.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// An `.ifl` animation, by its path.
    Animation(String),
    /// A star system's sun, by its movie's name.
    Sun(String),
    Model {
        file: String,
        object: String,
        display: crate::model::Display,
        size: [f32; 2],
        zoom: f32,
    },
    Station {
        file: String,
        size: [f32; 2],
        zoom: f32,
    },
    /// The ring round a picked planet of this size.
    Target(u8),
    /// The talking ambassador in place of this still ([`Assets::show_clip`]).
    Talking(String),
    /// Words of this opacity that pulse ([`Assets::pulse`]).
    Pulse { words: Image, opacity: f32 },
    /// The selected star's planet, a ball this many pixels wide.
    Ball { map: Option<Image>, wide: u32 },
}

impl Part {
    /// Whether it goes by [`Assets::model_time`]; the others have a clock of
    /// their own.
    pub fn steps(&self) -> bool {
        !matches!(self, Part::Talking(_) | Part::Pulse { .. })
    }
}

/// A part as a layout drew it.
#[derive(Debug, Clone)]
pub struct Turning {
    pub part: Part,
    pub shown: Image,
}

/// A part and its places among the pictures of the map's stars (`stars`)
/// and those over the map (`over`).
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub part: Part,
    pub stars: Vec<usize>,
    pub over: Vec<usize>,
}

/// Where the parts a layout drew are among its pictures. `None` unless each
/// is there as it was drawn, as often as it was: one cut at an edge or faded
/// has to be laid out again.
pub fn find(drawn: Vec<Turning>, stars: &[Placed], over: &[Placed]) -> Option<Vec<Spot>> {
    let mut kinds: Vec<(Turning, usize)> = Vec::new();
    for t in drawn {
        match kinds.iter_mut().find(|(k, _)| k.part == t.part) {
            Some((_, times)) => *times += 1,
            None => kinds.push((t, 1)),
        }
    }
    let same = |list: &[Placed], shown: &Image| -> Vec<usize> {
        let same = |(i, p): (usize, &Placed)| (p.image == *shown).then_some(i);
        list.iter().enumerate().filter_map(same).collect()
    };
    let spot = |(t, times): (Turning, usize)| {
        let (stars, over) = (same(stars, &t.shown), same(over, &t.shown));
        (stars.len() + over.len() == times).then_some(Spot {
            part: t.part,
            stars,
            over,
        })
    };
    kinds.into_iter().map(spot).collect()
}

/// The selected star's planet `seconds` on, in a picture `wide` across.
pub fn ball(map: Option<&Image>, wide: u32, seconds: f32) -> Image {
    let half = wide as f32 / 2.0;
    let mut c = Canvas::new([wide, wide]);
    c.globe([half, half], half - 1.0, map, seconds / 60.0);
    see_past(&mut c.image);
    c.image
}

/// The black outside a planet's ball shows what is behind.
pub fn see_past(image: &mut Image) {
    for p in image.rgba.chunks_exact_mut(4) {
        if p[..3] == [0, 0, 0] {
            p[3] = 0;
        }
    }
}

impl Assets {
    /// `part` as it is now, and noted for the steps after this one.
    pub fn turning(&mut self, part: Part) -> Option<Image> {
        let shown = self.turned(&part)?;
        self.turning.push(Turning {
            part,
            shown: shown.clone(),
        });
        Some(shown)
    }

    /// `part` as it is now.
    pub fn turned(&mut self, part: &Part) -> Option<Image> {
        match part {
            Part::Animation(path) => self.animation_now(path),
            Part::Sun(name) => self.sun_now(name),
            Part::Model {
                file,
                object,
                display,
                size,
                zoom,
            } => self.model_now(file, object, display, *size, *zoom),
            Part::Station { file, size, zoom } => self.station_now(file, *size, *zoom),
            Part::Target(size) => self.picture_named(&crate::system_screen::target_picture(
                *size,
                self.model_time,
            )),
            Part::Talking(name) => {
                let live = self.live.as_ref().filter(|l| l.0 == *name);
                live.map(|l| l.1.clone())
            }
            Part::Pulse { words, opacity } => {
                let mut now = words.clone();
                now.fade(opacity * self.pulse);
                Some(now)
            }
            Part::Ball { map, wide } => Some(ball(map.as_ref(), *wide, self.model_time)),
        }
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

    fn drawn(name: &str, v: u8) -> Turning {
        Turning {
            part: Part::Animation(name.into()),
            shown: dot(v),
        }
    }

    fn list(of: &[u8]) -> Vec<Placed> {
        of.iter().map(|v| Placed::at(dot(*v), [0.0; 2])).collect()
    }

    #[test]
    fn each_part_is_found_where_it_was_drawn() {
        let parts = vec![drawn("a", 5), drawn("b", 6), drawn("a", 5)];
        let found = find(parts, &list(&[1, 5]), &list(&[6, 2, 5])).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!((&found[0].stars, &found[0].over), (&vec![1], &vec![2]));
        assert_eq!((&found[1].stars, &found[1].over), (&vec![], &vec![0]));
    }

    #[test]
    fn a_part_that_is_not_there_as_drawn_is_not_guessed() {
        // Cut or faded, it is not found.
        assert!(find(vec![drawn("a", 5)], &[], &list(&[4])).is_none());
        // Another picture that looks the same may stand still.
        assert!(find(vec![drawn("a", 5)], &[], &list(&[5, 5])).is_none());
        // Two parts that look the same cannot be told apart.
        let two = vec![drawn("a", 5), drawn("b", 5)];
        assert!(find(two, &[], &list(&[5, 5])).is_none());
        assert_eq!(find(Vec::new(), &[], &list(&[5])), Some(Vec::new()));
    }
}
