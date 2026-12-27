//! The original's pictures and fonts, read from the player's install.

use moo3_data::assets::FontTable;
use moo3_data::layout::LayoutFile;
use moo3_data::model::ModelFile;
use moo3_data::qsm::{self, Mesh};
use moo3_data::{Install, MobArchive};

use crate::image::Image;
use crate::turning::{Part, Turning};

type Archive = MobArchive<std::io::BufReader<std::fs::File>>;

/// Seconds a frame of a layout's animation shows.
const ANIMATION_STEP: f32 = 0.05;

/// The asset archives of an install, opened once.
pub struct Assets {
    graphics: Archive,
    /// Picture paths by lower-case file name without extension.
    by_name: std::collections::BTreeMap<String, String>,
    fonts: Archive,
    pub font_table: FontTable,
    objects: Option<Archive>,
    /// The `.vsx` files read so far; `None` for one that is missing or
    /// damaged.
    models: std::collections::BTreeMap<String, Option<ModelFile>>,
    /// The orbital stations' models read so far, with their textures.
    stations: std::collections::BTreeMap<String, Option<Station>>,
    /// How long the 3D models have been turning, in seconds.
    pub model_time: f32,
    /// What was drawn since this was last cleared that turns or plays by
    /// itself: the window then draws again soon.
    pub turning: Vec<Turning>,
    /// The `.ifl` animations read so far, by path.
    animations: std::collections::BTreeMap<String, Vec<Image>>,
    movies: Option<Archive>,
    /// The last sun drawn, by name.
    sun: Option<(String, Sun)>,
    /// A picture that stands in for the one of that name for now: a
    /// talking ambassador for their still.
    pub live: Option<(String, Image)>,
    /// How lit words that pulse are now, 0 to 1.
    pub pulse: f32,
}

/// A station's model and its textures.
type Station = (Mesh, Vec<Option<Image>>);

/// A sun's movie: its frames, and how many a second.
type Sun = (Vec<Image>, f64);

fn sun_frames(name: &str, data: Vec<u8>) -> Result<Sun, String> {
    let movie = moo3_data::bink::Movie::parse(name, data).map_err(|e| e.to_string())?;
    let mut video = movie.video();
    let mut frames = Vec::new();
    for i in 0..movie.header.frames as usize {
        let Some((_, packet)) = movie.packets(i) else {
            break;
        };
        video.decode(packet).map_err(|e| e.to_string())?;
        frames.push(Image {
            words: 0,
            lift: 0,
            width: movie.header.width,
            height: movie.header.height,
            rgba: video.rgba(),
        });
    }
    Ok((frames, movie.header.fps()))
}

impl Assets {
    pub fn open(install: &Install) -> Result<Assets, String> {
        let graphics = MobArchive::open(install.graphics_mob()).map_err(|e| e.to_string())?;
        let mut fonts = MobArchive::open(install.fonts_mob()).map_err(|e| e.to_string())?;
        let font_table = FontTable::parse(&String::from_utf8_lossy(
            &fonts.read("Fonts/fonts.txt").map_err(|e| e.to_string())?,
        ));
        let mut by_name = std::collections::BTreeMap::new();
        for e in graphics.files() {
            let lower = e.name.to_ascii_lowercase();
            if lower.ends_with(".ifl") {
                let file = lower.rsplit('/').next().unwrap_or(&lower);
                by_name
                    .entry(file.to_owned())
                    .or_insert_with(|| e.name.clone());
            } else if let Some(stem) = lower.strip_suffix(".png") {
                let base = stem.rsplit('/').next().unwrap_or(stem);
                by_name
                    .entry(base.to_owned())
                    .or_insert_with(|| e.name.clone());
            }
        }
        Ok(Assets {
            graphics,
            by_name,
            fonts,
            font_table,
            // Only the turning ships need it.
            objects: MobArchive::open(install.objects_mob()).ok(),
            models: std::collections::BTreeMap::new(),
            stations: std::collections::BTreeMap::new(),
            model_time: 0.0,
            turning: Vec::new(),
            animations: Default::default(),
            movies: MobArchive::open(install.movies_mob()).ok(),
            sun: None,
            live: None,
            pulse: 1.0,
        })
    }

    /// A picture from `Graphics.mob`, by its path there (`Graphics/...`).
    pub fn picture(&mut self, name: &str) -> Result<Image, String> {
        let bytes = self.graphics.read(name).map_err(|e| e.to_string())?;
        Image::from_png(&bytes).map_err(|e| format!("{name}: {e}"))
    }

    /// A picture by its bare name, as screen layouts give it
    /// (`pic_background_1pb`). An animation (`name.ifl`) gives its first
    /// frame.
    pub fn picture_named(&mut self, name: &str) -> Option<Image> {
        if self.live.as_ref().is_some_and(|l| l.0 == name) {
            return self.turning(Part::Talking(name.to_owned()));
        }
        let path = self.by_name.get(&name.to_ascii_lowercase())?.clone();
        if path.to_ascii_lowercase().ends_with(".ifl") {
            // The frame for now: `ANIMBMP`s play at a twentieth of a
            // second a frame (their field 6, 0.05), round and round, as
            // the star markers spin (plan 7.14, C6).
            if !self.animations.contains_key(&path) {
                let frames = self.animation(&path);
                self.animations.insert(path.clone(), frames);
            }
            if self.animations.get(&path)?.len() > 1 {
                return self.turning(Part::Animation(path));
            }
            return self.animation_now(&path);
        }
        self.picture(&path).ok()
    }

    /// The frame an animation read before shows now.
    pub(crate) fn animation_now(&self, path: &str) -> Option<Image> {
        let frames = self.animations.get(path)?;
        let at = (self.model_time / ANIMATION_STEP) as usize % frames.len().max(1);
        frames.get(at).cloned()
    }

    /// Show a clip's picture `clip` where the still `name` goes.
    pub fn show_clip(&mut self, name: &str, clip: &Image) {
        // Not over the clip's last picture.
        self.live = None;
        let still = self.picture_named(name);
        self.live = still.map(|s| (name.to_owned(), crate::clips::over(&s, clip)));
    }

    /// The star system screen's sun now: the frame of its small movie,
    /// which plays round and round (`0x492190`), 128 by 128.
    pub fn sun(&mut self, name: &str) -> Option<Image> {
        self.turning(Part::Sun(name.to_owned()))
    }

    pub(crate) fn sun_now(&mut self, name: &str) -> Option<Image> {
        if self.sun.as_ref().is_none_or(|s| s.0 != name) {
            let clip = format!("Movies/Suns/{name}.bik");
            let data = self.movies.as_mut()?.read(&clip);
            let frames = data
                .map_err(|e| e.to_string())
                .and_then(|d| sun_frames(&clip, d))
                .unwrap_or_else(|e| {
                    eprintln!("sun: {e}");
                    (Vec::new(), 1.0)
                });
            self.sun = Some((name.to_owned(), frames));
        }
        let (_, (frames, fps)) = self.sun.as_ref()?;
        let now = (f64::from(self.model_time) * fps) as usize;
        frames.get(now % frames.len().max(1)).cloned()
    }

    /// The frames of an `.ifl` animation, by its path in `Graphics.mob`.
    pub fn animation(&mut self, path: &str) -> Vec<Image> {
        let Ok(text) = self.graphics.read(path) else {
            return Vec::new();
        };
        let folder = &path[..path.rfind('/').map_or(0, |i| i + 1)];
        moo3_data::music::ifl_frames(&String::from_utf8_lossy(&text))
            .iter()
            .filter_map(|f| self.picture(&format!("{folder}{f}")).ok())
            .collect()
    }

    /// An object of a `.vsx` file in `Objects.mob` as `display` shows it
    /// now, in a rect of `size` layout pixels of `zoom` window pixels.
    pub fn model(
        &mut self,
        file: &str,
        object: &str,
        display: &crate::model::Display,
        size: [f32; 2],
        zoom: f32,
    ) -> Option<Image> {
        if display.spin == [0.0; 3] {
            return self.model_now(file, object, display, size, zoom);
        }
        self.turning(Part::Model {
            file: file.to_owned(),
            object: object.to_owned(),
            display: *display,
            size,
            zoom,
        })
    }

    pub(crate) fn model_now(
        &mut self,
        file: &str,
        object: &str,
        display: &crate::model::Display,
        size: [f32; 2],
        zoom: f32,
    ) -> Option<Image> {
        let time = self.model_time;
        let model = self.model_file(file)?;
        crate::model::draw(model, object, display, time, size, zoom)
    }

    /// An orbital station (a `.QSM` file in `Graphics.mob`) as it stands
    /// now, in a rect of `size` layout pixels of `zoom` window pixels.
    pub fn station(&mut self, file: &str, size: [f32; 2], zoom: f32) -> Option<Image> {
        self.turning(Part::Station {
            file: file.to_owned(),
            size,
            zoom,
        })
    }

    pub(crate) fn station_now(&mut self, file: &str, size: [f32; 2], zoom: f32) -> Option<Image> {
        if !self.stations.contains_key(file) {
            let read = self.read_station(file);
            self.stations.insert(file.to_owned(), read);
        }
        let (mesh, textures) = self.stations.get(file)?.as_ref()?;
        let time = self.model_time;
        Some(crate::station::draw(file, mesh, textures, time, size, zoom))
    }

    fn read_station(&mut self, file: &str) -> Option<Station> {
        let bytes = self.graphics.read(&format!("{}{file}", qsm::FOLDER)).ok()?;
        let mesh = Mesh::parse(file, &bytes).ok()?;
        let of = |name: &String| self.picture(&format!("{}{name}", qsm::TEXTURES)).ok();
        let textures = mesh.textures.iter().map(of).collect();
        Some((mesh, textures))
    }

    /// A `.vsx` file in `Objects.mob`, read once.
    pub fn model_file(&mut self, file: &str) -> Option<&ModelFile> {
        if !self.models.contains_key(file) {
            let path = format!("Objects/{file}");
            let read = self.objects.as_mut().and_then(|o| o.read(&path).ok());
            let model = read.and_then(|b| ModelFile::parse(file, b).ok());
            self.models.insert(file.to_owned(), model);
        }
        self.models.get(file)?.as_ref()
    }

    /// A screen layout from `DataTags.mob`.
    pub fn layouts(install: &Install) -> Result<Vec<(String, LayoutFile)>, String> {
        moo3_data::layout::from_mob_file(install.layouts_mob()).map_err(|e| e.to_string())
    }

    /// A font from `Fonts.mob`, by its file name (`EUBC____.ttf`).
    pub fn font(&mut self, file: &str) -> Result<crate::image::Face, String> {
        let bytes = self
            .fonts
            .read(&format!("Fonts/{file}"))
            .map_err(|e| e.to_string())?;
        ab_glyph::FontVec::try_from_vec(bytes)
            .map(Into::into)
            .map_err(|e| format!("{file}: {e}"))
    }
}
