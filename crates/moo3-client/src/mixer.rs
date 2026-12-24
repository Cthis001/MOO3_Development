//! Sound and music mixed for the speakers (plan 6.3): the original's AIFF
//! sounds played once, and one music track looped, resampled to the
//! output's rate and spread over its channels.
//!
//! This half has no device, so it can be tested; the window's audio
//! thread (cpal) asks it to fill each buffer.

use moo3_data::assets::Aiff;
use std::sync::Arc;

/// A decoded sound, shared by every voice playing it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub channels: u16,
    pub rate: u32,
    /// Interleaved samples.
    pub samples: Arc<[i16]>,
}

impl Sound {
    pub fn from_aiff(a: &Aiff) -> Sound {
        Sound {
            channels: a.channels.max(1),
            rate: a.sample_rate.max(1),
            samples: a.samples.clone().into(),
        }
    }

    fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels)
    }

    /// How long the sound plays, in seconds.
    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate as f32
    }

    /// The sample at frame `f` for output channel `ch`: a mono sound
    /// goes to every channel; a stereo one to the first two (and its
    /// first channel to any more).
    fn at(&self, f: usize, ch: usize) -> f32 {
        let n = usize::from(self.channels);
        let c = if ch < n { ch } else { 0 };
        self.samples
            .get(f * n + c)
            .map_or(0.0, |&s| f32::from(s) / 32768.0)
    }
}

/// A sound playing: where it is, in its own frames.
#[derive(Debug, Clone)]
struct Voice {
    sound: Sound,
    at: f64,
    volume: f32,
    looped: bool,
    /// Volume lost a second.
    fade: f32,
    /// A space battle's sound, at the battle's own volume.
    combat: bool,
}

/// A change in the sounds of a planet under fire.
#[derive(Debug, Clone, PartialEq)]
pub enum Cue {
    /// These start, by file stem, each with its volume and whether it
    /// plays over and over; those before fade away.
    Play(Vec<(&'static str, f32, bool)>),
    /// All fade away, in so many seconds.
    Fade(f32),
}

/// Seconds the sounds of one attack take to fade when the next begins.
const SCENE_FADE: f32 = 1.0;
/// And those that play over and over, when the one they go with ends
/// (`0x43ec20`).
const WITH_FADE: f32 = 0.5;

/// Everything playing.
#[derive(Debug, Default)]
pub struct Mixer {
    effects: Vec<Voice>,
    music: Option<Voice>,
    /// A movie's sound track: played once, with the music held while it
    /// plays.
    movie: Option<Voice>,
    /// An ambassador's voice, and those to follow it.
    talking: Option<Voice>,
    to_say: std::collections::VecDeque<Sound>,
    /// The sounds of a planet under fire.
    scene: Vec<Voice>,
    /// Volumes, 0 to 1: interface sounds, music, and a space battle's
    /// sounds (the original's `SpaceCombatSoundEffectsVolume`).
    pub effects_volume: f32,
    pub music_volume: f32,
    pub combat_volume: f32,
}

/// At most this many sounds play at once; the oldest goes first.
pub const MAX_VOICES: usize = 16;

impl Mixer {
    pub fn new() -> Mixer {
        Mixer {
            effects_volume: 0.8,
            music_volume: 0.5,
            combat_volume: 0.8,
            ..Mixer::default()
        }
    }

    /// Play a sound once.
    pub fn play(&mut self, sound: &Sound) {
        self.play_as(sound, false);
    }

    /// Play a space battle's sound once, `volume` as loud as the battle's
    /// volume, dying away in `fade` seconds if it does.
    pub fn play_combat(&mut self, sound: &Sound, volume: f32, fade: Option<f32>) {
        self.play_as(sound, true);
        if let Some(v) = self.effects.last_mut() {
            v.volume = volume;
            v.fade = fade.map_or(0.0, |s| volume / s.max(0.01));
        }
    }

    fn play_as(&mut self, sound: &Sound, combat: bool) {
        if self.effects.len() >= MAX_VOICES {
            self.effects.remove(0);
        }
        self.effects.push(Voice {
            sound: sound.clone(),
            at: 0.0,
            volume: 1.0,
            looped: false,
            fade: 0.0,
            combat,
        });
    }

    /// Loop `track` as the music, from its start; `None` stops it. The
    /// same track again carries on where it is.
    pub fn set_music(&mut self, track: Option<&Sound>) {
        match (track, &self.music) {
            (Some(t), Some(m)) if Arc::ptr_eq(&t.samples, &m.sound.samples) => {}
            (Some(t), _) => {
                self.music = Some(Voice {
                    sound: t.clone(),
                    at: 0.0,
                    volume: 1.0,
                    looped: true,
                    fade: 0.0,
                    combat: false,
                })
            }
            (None, _) => self.music = None,
        }
    }

    /// Play a movie's sound track once (`None` stops it). The music
    /// holds its place until it ends.
    pub fn set_movie(&mut self, track: Option<&Sound>) {
        self.movie = track.map(|t| Voice {
            sound: t.clone(),
            at: 0.0,
            volume: 1.0,
            looped: false,
            fade: 0.0,
            combat: false,
        });
    }

    /// Play `sounds` one after another, with the interface sounds'
    /// volume, in place of those still to come from the last call. The
    /// one playing goes on to its end.
    pub fn talk(&mut self, sounds: Vec<Sound>) {
        if let Some(v) = self.talking.take() {
            self.effects.push(v);
        }
        self.to_say = sounds.into();
    }

    /// Play `sounds` together, each with its volume and whether it goes
    /// over and over; those of the call before fade away. Once the first
    /// that does not go on is over, those that do fade too.
    pub fn play_scene(&mut self, sounds: Vec<(Sound, f32, bool)>) {
        self.fade_scene(SCENE_FADE);
        let new = sounds.into_iter().map(|(sound, volume, looped)| Voice {
            sound,
            at: 0.0,
            volume,
            looped,
            fade: 0.0,
            combat: false,
        });
        self.scene.extend(new);
    }

    /// The scene's sounds die away in `seconds`.
    pub fn fade_scene(&mut self, seconds: f32) {
        for s in &mut self.scene {
            s.fade = s.fade.max(s.volume / seconds.max(0.01));
        }
    }

    /// Whether a movie's sound is playing.
    pub fn movie_playing(&self) -> bool {
        self.movie.is_some()
    }

    /// How many sounds are playing, music aside.
    pub fn playing(&self) -> usize {
        self.effects.len()
    }

    /// Fill `out` (interleaved, `channels` a frame, `rate` frames a
    /// second) with everything playing, and move each voice on.
    pub fn fill(&mut self, out: &mut [f32], rate: u32, channels: u16) {
        out.fill(0.0);
        let channels = usize::from(channels.max(1));
        let rate = f64::from(rate.max(1));
        if self.talking.is_none() {
            self.talking = self.to_say.pop_front().map(|sound| Voice {
                sound,
                at: 0.0,
                volume: 1.0,
                looped: false,
                fade: 0.0,
                combat: false,
            });
        }
        let (fx, mv, cv) = (self.effects_volume, self.music_volume, self.combat_volume);
        let music = if self.movie.is_some() {
            None
        } else {
            self.music.as_mut()
        };
        let seconds = (out.len() / channels) as f32 / rate as f32;
        for s in self.scene.iter_mut().chain(&mut self.effects) {
            s.volume = (s.volume - s.fade * seconds).max(0.0);
        }
        let voices = self
            .effects
            .iter_mut()
            .map(|v| {
                let volume = if v.combat { cv } else { fx };
                (v, volume)
            })
            .chain(self.talking.iter_mut().map(|v| (v, fx)))
            .chain(self.scene.iter_mut().map(|v| (v, fx)))
            .chain(self.movie.iter_mut().map(|v| (v, 1.0)))
            .chain(music.into_iter().map(|v| (v, mv)));
        for (v, volume) in voices {
            let step = f64::from(v.sound.rate) / rate;
            let frames = v.sound.frames();
            if frames == 0 {
                continue;
            }
            let gain = v.volume * volume;
            for frame in out.chunks_mut(channels) {
                let mut f = v.at as usize;
                if f >= frames {
                    if !v.looped {
                        break;
                    }
                    v.at -= frames as f64;
                    f = v.at as usize;
                }
                for (ch, s) in frame.iter_mut().enumerate() {
                    *s += v.sound.at(f, ch) * gain;
                }
                v.at += step;
            }
        }
        for s in out.iter_mut() {
            *s = s.clamp(-1.0, 1.0);
        }
        self.effects
            .retain(|v| (v.at as usize) < v.sound.frames() && (v.volume > 0.0 || v.fade == 0.0));
        let over = |v: &Voice| !v.looped && v.at as usize >= v.sound.frames();
        if self.scene.iter().any(|s| s.fade == 0.0 && over(s)) {
            self.fade_scene(WITH_FADE);
        }
        self.scene.retain(|s| s.volume > 0.0 && !over(s));
        for once in [&mut self.movie, &mut self.talking] {
            if once
                .as_ref()
                .is_some_and(|v| v.at as usize >= v.sound.frames())
            {
                *once = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(channels: u16, rate: u32, samples: &[i16]) -> Sound {
        Sound {
            channels,
            rate,
            samples: samples.into(),
        }
    }

    #[test]
    fn a_mono_sound_plays_once_on_both_channels() {
        let mut m = Mixer::new();
        m.effects_volume = 1.0;
        m.play(&sound(1, 100, &[16384, -16384]));
        let mut out = [9.0; 8];
        m.fill(&mut out, 100, 2);
        assert_eq!(out, [0.5, 0.5, -0.5, -0.5, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(m.playing(), 0);
    }

    #[test]
    fn a_scenes_sounds_fade_with_the_one_they_go_with() {
        let mut m = Mixer::new();
        let once = sound(1, 10, &[100; 10]);
        let humming = sound(1, 10, &[100; 3]);
        m.play_scene(vec![(once, 0.75, false), (humming.clone(), 1.0, true)]);
        // One second: the first is over, the other fades in half a second.
        m.fill(&mut [0.0; 10], 10, 1);
        m.fill(&mut [0.0; 1], 10, 1);
        assert_eq!(m.scene.len(), 1);
        m.fill(&mut [0.0; 5], 10, 1);
        assert!(m.scene.is_empty());
        // One that goes on does so until told.
        m.play_scene(vec![(humming, 1.0, true)]);
        m.fill(&mut [0.0; 100], 10, 1);
        assert_eq!(m.scene.len(), 1);
        m.fade_scene(1.0);
        m.fill(&mut [0.0; 10], 10, 1);
        assert!(m.scene.is_empty());
    }

    /// A battle's sound is as loud as its place has it, and dies away.
    #[test]
    fn a_battles_sound_dies_away() {
        let mut m = Mixer::new();
        m.combat_volume = 1.0;
        m.play_combat(&sound(1, 10, &[16384; 40]), 0.5, Some(1.0));
        let mut out = [0.0; 5];
        m.fill(&mut out, 10, 1);
        assert_eq!(out, [0.125; 5]);
        m.fill(&mut out, 10, 1);
        assert_eq!((out, m.playing()), ([0.0; 5], 0));
        m.play_combat(&sound(1, 10, &[16384; 40]), 1.0, None);
        m.fill(&mut out, 10, 1);
        assert_eq!((out, m.playing()), ([0.5; 5], 1));
    }

    #[test]
    fn voices_follow_one_another() {
        let mut m = Mixer::new();
        m.effects_volume = 1.0;
        let said = |m: &mut Mixer, n: usize| {
            let mut out = [0.0];
            (0..n)
                .map(|_| {
                    m.fill(&mut out, 100, 1);
                    out[0]
                })
                .collect::<Vec<_>>()
        };
        m.talk(vec![
            sound(1, 100, &[16384; 2]),
            sound(1, 100, &[8192; 2]),
            sound(1, 100, &[4096]),
        ]);
        assert_eq!(said(&mut m, 3), [0.5, 0.5, 0.25]);
        // Another message: the voice that has begun ends beside its first.
        m.talk(vec![sound(1, 100, &[16384; 2])]);
        assert_eq!(said(&mut m, 3), [0.75, 0.5, 0.0]);
    }

    #[test]
    fn sounds_are_resampled_to_the_output_rate() {
        let mut m = Mixer::new();
        m.effects_volume = 1.0;
        // 50 frames a second played at 100: each frame twice.
        m.play(&sound(1, 50, &[8192, 16384]));
        let mut out = [0.0; 5];
        m.fill(&mut out, 100, 1);
        assert_eq!(out, [0.25, 0.25, 0.5, 0.5, 0.0]);
    }

    #[test]
    fn music_loops_and_mixes_under_the_sounds() {
        let mut m = Mixer::new();
        m.effects_volume = 1.0;
        m.music_volume = 0.5;
        let track = sound(2, 10, &[16384, 0, 0, 16384]);
        m.set_music(Some(&track));
        let mut out = [0.0; 10];
        m.fill(&mut out, 10, 2);
        assert_eq!(out, [0.25, 0.0, 0.0, 0.25, 0.25, 0.0, 0.0, 0.25, 0.25, 0.0]);
        // The same track carries on; a click plays on top, clipped at 1.
        m.set_music(Some(&track));
        m.play(&sound(1, 10, &[32767]));
        let mut out = [0.0; 2];
        m.fill(&mut out, 10, 2);
        assert_eq!(out[1], 1.0);
        assert!((out[0] - 1.0).abs() < 1e-4);
        m.set_music(None);
        m.fill(&mut out, 10, 2);
        assert_eq!(out, [0.0, 0.0]);
    }

    /// Real install: the click and the map music the window uses are
    /// there, parse, and sound.
    #[test]
    fn real_click_and_music_play() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let install = install.unwrap();
        let mut mob = moo3_data::mob::MobArchive::open(install.sound_mob()).unwrap();
        let click = mob.read("Sound/UI sounds/butmsedwn.aif").unwrap();
        let click = Sound::from_aiff(&Aiff::parse("click", &click).unwrap());
        let music = std::fs::read(install.music_dir().join("UI/UINavigation.aif")).unwrap();
        let music = Sound::from_aiff(&Aiff::parse("music", &music).unwrap());
        let mut m = Mixer::new();
        m.set_music(Some(&music));
        m.play(&click);
        let mut out = vec![0.0; 48_000 * 2];
        m.fill(&mut out, 48_000, 2);
        assert!(out.iter().any(|s| s.abs() > 0.01));
    }

    #[test]
    fn a_movie_holds_the_music_until_it_ends() {
        let mut m = Mixer::new();
        m.music_volume = 1.0;
        m.set_music(Some(&sound(1, 10, &[8192, 16384])));
        m.set_movie(Some(&sound(1, 10, &[-16384])));
        let mut out = [0.0; 3];
        m.fill(&mut out, 10, 1);
        // The movie's one frame, and the music held for the buffer.
        assert_eq!(out, [-0.5, 0.0, 0.0]);
        assert!(!m.movie_playing());
        // Then the music from where it was.
        m.fill(&mut out, 10, 1);
        assert_eq!(out, [0.25, 0.5, 0.25]);
    }

    #[test]
    fn the_oldest_sound_gives_way() {
        let mut m = Mixer::new();
        for _ in 0..MAX_VOICES + 3 {
            m.play(&sound(1, 10, &[1; 100]));
        }
        assert_eq!(m.playing(), MAX_VOICES);
    }
}
