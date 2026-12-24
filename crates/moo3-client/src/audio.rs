//! The speakers (plan 6.3): a cpal output stream that the mixer fills,
//! and the original's interface sounds and music, read once.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use moo3_client::battle_view::{Crowd, Noise};
use moo3_client::mixer::{Cue, Mixer, Sound};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The interface sound a button click makes (`Sound/UI sounds`).
pub const CLICK: &str = "butmsedwn";
/// The music while playing the map (`Music/UI`).
pub const MAP_MUSIC: &str = "UI/UINavigation.aif";
/// The language whose voices play.
const LANGUAGE: &str = "English";

/// Sound output while the window is open.
pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    /// The interface and space battle sounds, by file stem.
    sounds: HashMap<String, Sound>,
    /// The voices (`EnglishSound.mob`), by file stem in capitals.
    voices: HashMap<String, Sound>,
    /// How each weapon's shots sound (`SCD_Effects`).
    effects: Vec<moo3_data::rules::effects::WeaponEffect>,
    music_dir: std::path::PathBuf,
    /// `Music.txt`, and every track under `Music`.
    table: moo3_data::music::MusicTable,
    tracks: Vec<moo3_data::music::Track>,
    /// The file playing now: the same one asked for again plays on
    /// (`0x4ad970` compares the names).
    playing: std::cell::RefCell<String>,
    /// The mood and race last asked for, so asking again keeps the track
    /// that was drawn.
    asked: std::cell::Cell<Option<(moo3_data::music::Mood, i64, i64)>>,
    /// Kept so the stream keeps playing.
    _stream: cpal::Stream,
}

impl Audio {
    /// Open the default output and read the sounds. `None`, with the
    /// reason, when there is no output or no install to read from: the
    /// game plays on in silence.
    pub fn start(install: &moo3_data::Install) -> Result<Audio, String> {
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        let stream = open(mixer.clone())?;
        let mut sounds = HashMap::new();
        if let Ok(mut mob) = moo3_data::mob::MobArchive::open(install.sound_mob()) {
            let entries: Vec<_> = mob.files().cloned().collect();
            let folders = ["UI sounds/", "SpaceCombat/", "Political/"];
            let wanted = |n: &str| folders.iter().any(|f| n.contains(f));
            for e in entries.iter().filter(|e| wanted(&e.name)) {
                let Ok(bytes) = mob.read_entry(e) else {
                    continue;
                };
                let Ok(aiff) = moo3_data::assets::Aiff::parse(&e.name, &bytes) else {
                    continue;
                };
                let stem = e
                    .name
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(".aif")
                    .to_owned();
                sounds.insert(stem, Sound::from_aiff(&aiff));
            }
        }
        let mut voices = HashMap::new();
        if let Ok(mut mob) = moo3_data::mob::MobArchive::open(install.voice_mob(LANGUAGE)) {
            let entries: Vec<_> = mob.files().cloned().collect();
            for e in &entries {
                let Ok(bytes) = mob.read_entry(e) else {
                    continue;
                };
                let Ok(aiff) = moo3_data::assets::Aiff::parse(&e.name, &bytes) else {
                    continue;
                };
                let stem = e.name.rsplit('/').next().unwrap_or("");
                let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s);
                voices.insert(stem.to_ascii_uppercase(), Sound::from_aiff(&aiff));
            }
        }
        let music_dir = install.music_dir();
        let rules = install.rules().ok();
        let table = rules
            .as_ref()
            .map(moo3_data::music::table)
            .unwrap_or_default();
        let effects = rules
            .as_ref()
            .and_then(|r| moo3_data::rules::effects::load(r).ok())
            .unwrap_or_default();
        let tracks = moo3_data::music::tracks(&music_dir).unwrap_or_default();
        let audio = Audio {
            mixer,
            sounds,
            voices,
            effects,
            music_dir,
            table,
            tracks,
            playing: std::cell::RefCell::new(String::new()),
            asked: std::cell::Cell::new(None),
            _stream: stream,
        };
        audio.music(MAP_MUSIC);
        Ok(audio)
    }

    /// Play the music file `name` (under `Music`) over and over in place
    /// of what plays now.
    pub fn music(&self, name: &str) {
        // Known by its file name, as the original's tracks are, so the
        // map music from the menu plays on into the game.
        let path = self.music_dir.join(name);
        let key = name.rsplit('/').next().unwrap_or(name);
        self.asked.set(None);
        self.play_music(key, Some(&path));
    }

    /// No music, until some is asked for.
    pub fn no_music(&self) {
        self.asked.set(None);
        self.play_music("", None);
    }

    /// Play the original's music for `mood` and a race (its species
    /// family and race number), as `0x4ada50` does: the track
    /// `Music.txt` names, found in whichever folder holds it; silence
    /// when the race has none or the file is missing (the original's
    /// playback finds nothing to open).
    pub fn mood(&self, mood: moo3_data::music::Mood, species: i64, race: i64) {
        if self.asked.get() == Some((mood, species, race)) {
            return;
        }
        self.asked.set(Some((mood, species, race)));
        // The original draws the track number from the game's random
        // numbers; here the clock does, outside the game.
        let pick = |n: i64| {
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| i64::from(d.subsec_nanos()));
            1 + t % n.max(1)
        };
        let name = self.table.track(mood, species, race, pick);
        let path = name
            .as_deref()
            .and_then(|n| moo3_data::music::find(&self.tracks, n));
        let key = name.unwrap_or_default();
        self.play_music(&key, path.as_deref());
    }

    /// Play the file at `path` (under the name `key`), unless it plays
    /// already; nothing stops the music.
    fn play_music(&self, key: &str, path: Option<&std::path::Path>) {
        if *self.playing.borrow() == key {
            return;
        }
        *self.playing.borrow_mut() = key.to_owned();
        let music = path
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| moo3_data::assets::Aiff::parse(key, &b).ok())
            .map(|a| Sound::from_aiff(&a));
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.set_music(music.as_ref());
        }
    }

    /// Play an ambassador's voices one after another, by file stem in any
    /// case. Those of the message before play no further than the one that
    /// has begun.
    pub fn talk(&self, names: &[String]) {
        let named = |n: &String| {
            let mut all = self.sounds.iter();
            all.find(|(stem, _)| stem.eq_ignore_ascii_case(n))
        };
        let voices = names.iter().filter_map(named).map(|(_, s)| s.clone());
        if let Ok(mut m) = self.mixer.lock() {
            m.talk(voices.collect());
        }
    }

    /// The sounds of a planet under fire, most of them from the voices'
    /// archive.
    pub fn scene(&self, cue: Cue) {
        let Ok(mut m) = self.mixer.lock() else {
            return;
        };
        match cue {
            Cue::Fade(seconds) => m.fade_scene(seconds),
            Cue::Play(names) => {
                let find = |(name, volume, looped): (&str, f32, bool)| {
                    let voice = self.voices.get(&name.to_ascii_uppercase());
                    let sound = voice.or_else(|| self.sounds.get(name))?;
                    Some((sound.clone(), volume, looped))
                };
                m.play_scene(names.into_iter().filter_map(find).collect());
            }
        }
    }

    /// Play a movie's sound track, or stop it.
    pub fn movie(&self, sound: Option<Sound>) {
        if let Ok(mut m) = self.mixer.lock() {
            m.set_movie(sound.as_ref());
        }
    }

    /// Set how loud interface sounds and music play, 0 to 1.
    pub fn set_volumes(&self, effects: f32, music: f32) {
        if let Ok(mut m) = self.mixer.lock() {
            m.effects_volume = effects;
            m.music_volume = music;
        }
    }

    /// How loud a space battle's sounds play, 0 to 1.
    pub fn set_combat_volume(&self, volume: f32) {
        if let Ok(mut m) = self.mixer.lock() {
            m.combat_volume = volume;
        }
    }

    fn voice(&self, tag: &str) -> Option<&Sound> {
        let tag = tag.to_ascii_uppercase();
        self.voices.get(moo3_data::rules::radio::voice(&tag))
    }

    /// How long the voice `tag` plays, in seconds; `None` without it.
    /// File names are matched whatever their case, as Windows finds them.
    pub fn voice_length(&self, tag: &str) -> Option<f32> {
        self.voice(tag).map(Sound::seconds)
    }

    /// Play the voice `tag`, at the interface sounds' volume.
    pub fn play_voice(&self, tag: &str) {
        if let (Some(s), Ok(mut m)) = (self.voice(tag), self.mixer.lock()) {
            m.play(s);
        }
    }

    /// How each weapon's shots sound.
    pub fn effects(&self) -> &[moo3_data::rules::effects::WeaponEffect] {
        &self.effects
    }

    /// Play a space battle's sound at `now` in the battle, if those
    /// playing let it in; one the install does not have stays silent.
    pub fn play_combat(&self, n: &Noise, crowd: &mut Crowd, now: f32) {
        let Some(s) = self.sounds.get(&n.name) else {
            return;
        };
        if !crowd.admits(n.kind, s.seconds(), now) {
            return;
        }
        if let Ok(mut m) = self.mixer.lock() {
            m.play_combat(s, n.volume, n.fade);
        }
    }

    /// Play an interface sound by its file stem. `Moo3Sounds.txt` names a
    /// file for text drawing that did not ship; the one that did plays.
    pub fn play(&self, name: &str) {
        let name = if name == "textdrawA" {
            "textdrawD"
        } else {
            name
        };
        if let (Some(s), Ok(mut m)) = (self.sounds.get(name), self.mixer.lock()) {
            m.play(s);
        }
    }
}

/// The default output device's stream, in its own sample format.
pub fn open(mixer: Arc<Mutex<Mixer>>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no sound output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &config, mixer),
        SampleFormat::I16 => build::<i16>(&device, &config, mixer),
        SampleFormat::U16 => build::<u16>(&device, &config, mixer),
        SampleFormat::I32 => build::<i32>(&device, &config, mixer),
        other => return Err(format!("sound output format {other} is not handled")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let rate = config.sample_rate;
    let channels = config.channels;
    let mut buffer: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            *config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                buffer.resize(out.len(), 0.0);
                match mixer.lock() {
                    Ok(mut m) => m.fill(&mut buffer, rate, channels),
                    Err(_) => buffer.fill(0.0),
                }
                for (o, s) in out.iter_mut().zip(&buffer) {
                    *o = T::from_sample(*s);
                }
            },
            |e| eprintln!("sound: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
