//! The speakers (plan 6.3): a cpal output stream that the mixer fills,
//! and the original's interface sounds and music, read once.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use moo3_client::mixer::{Mixer, Sound};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The interface sound a button click makes (`Sound/UI sounds`).
pub const CLICK: &str = "butmsedwn";
/// The music while playing the map (`Music/UI`).
pub const MAP_MUSIC: &str = "UI/UINavigation.aif";

/// Sound output while the window is open.
pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    /// The interface sounds, by file stem.
    sounds: HashMap<String, Sound>,
    music_dir: std::path::PathBuf,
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
            for e in entries.iter().filter(|e| e.name.contains("UI sounds/")) {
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
        let audio = Audio {
            mixer,
            sounds,
            music_dir: install.music_dir(),
            _stream: stream,
        };
        audio.music(MAP_MUSIC);
        Ok(audio)
    }

    /// Play the music file `name` (under `Music`) over and over in place
    /// of what plays now.
    pub fn music(&self, name: &str) {
        let music = std::fs::read(self.music_dir.join(name))
            .ok()
            .and_then(|b| moo3_data::assets::Aiff::parse(name, &b).ok())
            .map(|a| Sound::from_aiff(&a));
        if let (Some(m), Ok(mut mixer)) = (&music, self.mixer.lock()) {
            mixer.set_music(Some(m));
        }
    }

    /// Play a movie's sound track (FFmpeg's 16-bit stereo), or stop it.
    pub fn movie(&self, samples: Option<Vec<i16>>) {
        let sound = samples.map(|v| Sound {
            channels: moo3_client::movie::SOUND_CHANNELS,
            rate: moo3_client::movie::SOUND_RATE,
            samples: v.into(),
        });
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

    /// Play an interface sound by its file stem.
    pub fn play(&self, name: &str) {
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
