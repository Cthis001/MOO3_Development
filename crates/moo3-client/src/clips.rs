//! The talking ambassadors (plan 9.19): the clips and voices that play as
//! a message of another empire is viewed.
//!
//! The original draws up to three clips for each message as it builds the
//! main screen (`0x42f520`), by the sender's race and by how the message
//! is put, each with a voice of the same number. Viewing the message
//! plays them once, one after another, over the ambassador's still
//! picture (`0x42f760`); the last picture stays. See "The talking
//! ambassadors" in `docs/reverse-engineering/diplomacy.md`.

use crate::ambassador::Dice;
use crate::movie::Movie;
use crate::Image;
use moo3_data::MobArchive;
use std::collections::VecDeque;
use std::path::Path;
use std::time::Instant;

/// The races' clips and voices (tables `0x8f5438` and `0x8f547c`), in the
/// order of the ambassadors' still pictures. Some races share a voice.
const RACES: [(&str, &str); 17] = [
    ("Cynoid", "Cyn"),
    ("Eoladi", "Eth"),
    ("Evon", "Evo"),
    ("Grendarl", "Sau"),
    ("Human", "Hum"),
    ("Imsaeis", "Eth"),
    ("Ithkul", "Har"),
    ("Klackon", "Ins"),
    ("Meklar", "Mek"),
    ("Nommo", "Ith"),
    ("Psilon", "Psi"),
    ("Raas", "Sau"),
    ("Sakkra", "Sau"),
    ("Silicoid", "Geo"),
    ("Tachidi", "Ins"),
    ("Trilarian", "Ith"),
    ("Antaran", "Ant"),
];
/// How many clips a message has at most, the highest number tried, and
/// how many numbers without a clip are tried.
const CLIPS: usize = 3;
const NUMBERS: usize = 6;
const TRIES: usize = 100;
/// A still's white frame, a pixel wide, which the clip leaves showing.
const FRAME: u32 = 1;

/// A message being viewed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewed {
    /// The turn, who sent it and its place among theirs.
    pub message: (u32, u32, u32),
    /// The ambassador's race, by its place in the stills' table, and the
    /// name of its still.
    pub race: usize,
    pub still: String,
    /// How the message is put, 0 (beg) to 6 (demand).
    pub emphasis: u8,
    pub seed: u32,
}

/// The letter of a clip's mood (`0x43bf00`): conciliatory for a message
/// that begs or pleads, neutral for one that reasons or states, aggressive
/// for the rest.
fn mood(emphasis: u8) -> char {
    match emphasis {
        0 | 1 => 'C',
        2 | 3 => 'N',
        _ => 'A',
    }
}

/// The clips drawn for a message and their voices, of those `there`.
fn draw(viewed: &Viewed, there: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let Some((race, voice)) = RACES.get(viewed.race) else {
        return Vec::new();
    };
    let mood = mood(viewed.emphasis);
    // Apart from the dice of the message's words.
    let mut dice = Dice::new(viewed.seed ^ 0x5bd1_e995);
    let mut numbers = Vec::new();
    let mut out = Vec::new();
    let mut missing = 0;
    // The original draws a number it already has for free. A race and mood
    // with one or two clips only ends by running out of tries.
    for _ in 0..TRIES * NUMBERS * 4 {
        let n = dice.below(NUMBERS) + 1;
        if numbers.contains(&n) {
            continue;
        }
        let clip = format!("Movies/Diplomacy/POL {race} {mood} {n:02}.bik");
        if there(&clip) {
            numbers.push(n);
            out.push((clip, format!("Po{mood}{voice}{n:02}")));
        }
        missing += 1;
        if missing == TRIES || out.len() == CLIPS {
            break;
        }
    }
    out
}

/// Plays the clips of the message being viewed.
pub struct Clips {
    movies: MobArchive<std::io::BufReader<std::fs::File>>,
    viewed: Option<Viewed>,
    left: VecDeque<String>,
    /// The clip playing, and when its first picture came.
    now: Option<(Movie, Option<Instant>)>,
}

impl Clips {
    /// Over the clips in the archive at `path` (`Movies.mob`).
    pub fn open(path: &Path) -> Result<Clips, String> {
        Ok(Clips {
            movies: MobArchive::open(path).map_err(|e| e.to_string())?,
            viewed: None,
            left: VecDeque::new(),
            now: None,
        })
    }

    /// Say what is being viewed now. When that is something new, its clips
    /// start, and the voices to play with them are given; none when
    /// nothing is viewed any more.
    pub fn view(&mut self, viewed: Option<Viewed>) -> Option<Vec<String>> {
        if viewed == self.viewed {
            return None;
        }
        self.now = None;
        self.left.clear();
        let mut voices = Vec::new();
        if let Some(v) = &viewed {
            for (clip, voice) in draw(v, |name| self.movies.entry(name).is_some()) {
                self.left.push_back(clip);
                voices.push(voice);
            }
        }
        self.viewed = viewed;
        Some(voices)
    }

    /// Whether there is more to play.
    pub fn playing(&self) -> bool {
        self.now.is_some() || !self.left.is_empty()
    }

    /// The still the clips play over.
    pub fn still(&self) -> Option<&str> {
        self.viewed.as_ref().map(|v| v.still.as_str())
    }

    /// The picture due at `now`, when it is a new one.
    pub fn picture(&mut self, now: Instant) -> Option<Image> {
        if self.now.is_none() {
            let name = self.left.pop_front()?;
            let clip = self.movies.read(&name).map_err(|e| e.to_string());
            match clip.and_then(|data| Movie::decode(&name, data)) {
                Ok(m) => self.now = Some((m, None)),
                Err(e) => eprintln!("clip {name}: {e}"),
            }
        }
        let (movie, started) = self.now.as_mut()?;
        if !movie.ready() {
            return None;
        }
        let start = *started.get_or_insert(now);
        let picture = movie.picture(now.duration_since(start).as_secs_f64());
        if movie.finished() {
            self.now = None;
        }
        picture
    }
}

/// `still` with a clip's picture inside its frame.
pub fn over(still: &Image, clip: &Image) -> Image {
    let mut out = still.clone();
    let row = |i: &Image, y: u32| (y * i.width * 4) as usize;
    let across = clip.width.min(out.width.saturating_sub(2 * FRAME)) as usize * 4;
    for y in 0..clip.height.min(out.height.saturating_sub(2 * FRAME)) {
        let to = row(&out, y + FRAME) + FRAME as usize * 4;
        let from = row(clip, y);
        out.rgba[to..to + across].copy_from_slice(&clip.rgba[from..from + across]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn viewed(race: usize, emphasis: u8, seed: u32) -> Viewed {
        Viewed {
            message: (1, 2, 0),
            race,
            still: "still".into(),
            emphasis,
            seed,
        }
    }

    #[test]
    fn a_message_draws_three_different_clips_of_its_mood() {
        for seed in 0..50 {
            let all = draw(&viewed(4, 1, seed), |_| true);
            assert_eq!(all.len(), 3);
            for (i, (clip, voice)) in all.iter().enumerate() {
                assert!(clip.starts_with("Movies/Diplomacy/POL Human C 0"), "{clip}");
                assert_eq!(clip[clip.len() - 6..clip.len() - 4], voice[6..]);
                assert!(voice.starts_with("PoCHum"));
                assert!(all[..i].iter().all(|(c, _)| c != clip));
            }
        }
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 6].map(mood).iter().collect::<String>(),
            "CCNNAAA"
        );
    }

    #[test]
    fn a_race_short_of_clips_plays_what_it_has() {
        let one = draw(&viewed(16, 6, 7), |c| c.ends_with("Antaran A 01.bik"));
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].1, "PoAAnt01");
        assert!(draw(&viewed(4, 6, 7), |_| false).is_empty());
        assert!(draw(&viewed(17, 6, 7), |_| true).is_empty());
    }

    #[test]
    fn a_clip_leaves_the_stills_frame() {
        let mut still = Image::new(4, 4);
        still.rgba.fill(255);
        let clip = Image::new(2, 2);
        let out = over(&still, &clip);
        let at = |x: usize, y: usize| out.rgba[(y * 4 + x) * 4];
        assert_eq!([at(0, 0), at(1, 1), at(2, 2), at(3, 3)], [255, 0, 0, 255]);
        // A clip larger than its still is cut off.
        assert_eq!(over(&still, &Image::new(9, 9)).rgba.len(), 64);
    }

    /// Real install: every race and mood has a clip, and one plays to its
    /// end and leaves its last picture.
    #[test]
    fn real_ambassadors_talk() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut clips = Clips::open(&install.unwrap().movies_mob()).unwrap();
        for race in 0..RACES.len() {
            for emphasis in [0, 2, 4] {
                let v = viewed(race, emphasis, 3);
                assert!(
                    !draw(&v, |n| clips.movies.entry(n).is_some()).is_empty(),
                    "{v:?}"
                );
            }
        }
        let v = viewed(16, 6, 3);
        assert_eq!(clips.view(Some(v.clone())).unwrap(), ["PoAAnt01"]);
        assert_eq!(clips.view(Some(v)), None);
        // The clip's clock goes on a frame for each picture that comes, so a
        // slow machine drops none; only one that stops coming fails.
        let mut now = Instant::now();
        let mut came = Instant::now();
        let (mut pictures, mut frames) = (0, 0);
        while clips.playing() {
            let picture = clips.picture(now);
            if let Some((movie, _)) = &clips.now {
                frames = movie.header.frames;
                if picture.is_some() {
                    // A little more than a frame, or rounding would keep the
                    // clock short of the end.
                    now += Duration::from_secs_f64(1.0 / movie.header.fps() + 1e-6);
                }
            }
            if let Some(p) = picture {
                assert_eq!((p.width, p.height), (400, 299));
                pictures += 1;
                came = Instant::now();
            } else {
                assert!(came.elapsed().as_secs() < 120, "no more pictures");
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(pictures > 10);
        assert_eq!(pictures, frames);
        assert_eq!(clips.view(None), Some(Vec::new()));
        assert_eq!(clips.still(), None);
    }
}
