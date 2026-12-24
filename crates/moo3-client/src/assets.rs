//! The original's pictures and fonts, read from the player's install.

use moo3_data::assets::FontTable;
use moo3_data::layout::LayoutFile;
use moo3_data::mesh::{self, Mesh};
use moo3_data::model::ModelFile;
use moo3_data::{Install, MobArchive};

use crate::image::Image;

type Archive = MobArchive<std::io::BufReader<std::fs::File>>;

/// An orbital base: its model and its textures, in the model's order.
type Base = (Mesh, Vec<Option<Image>>);

/// The asset archives of an install, opened once.
/// Seconds a frame of a layout's animation shows.
const ANIMATION_STEP: f32 = 0.05;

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
    /// The orbital bases' models read so far, each with its textures.
    bases: std::collections::BTreeMap<String, Option<Base>>,
    /// How long the 3D models have been turning, in seconds.
    pub model_time: f32,
    /// Whether a turning model was drawn since this was last cleared: the
    /// window then draws again soon.
    pub turning: bool,
    /// The `.ifl` animations read so far, by path.
    animations: std::collections::BTreeMap<String, Vec<Image>>,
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
            bases: Default::default(),
            model_time: 0.0,
            turning: false,
            animations: Default::default(),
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
        let path = self.by_name.get(&name.to_ascii_lowercase())?.clone();
        if path.to_ascii_lowercase().ends_with(".ifl") {
            // The frame for now: `ANIMBMP`s play at a twentieth of a
            // second a frame (their field 6, 0.05), round and round, as
            // the star markers spin (plan 7.14, C6).
            if !self.animations.contains_key(&path) {
                let frames = self.animation(&path);
                self.animations.insert(path.clone(), frames);
            }
            let frames = self.animations.get(&path)?;
            if frames.len() > 1 {
                self.turning = true;
            }
            let n = frames.len().max(1);
            let at = (self.model_time / ANIMATION_STEP) as usize % n;
            return frames.get(at).cloned();
        }
        self.picture(&path).ok()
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
        let time = self.model_time;
        let model = self.model_file(file)?;
        let image = crate::model::draw(model, object, display, time, size, zoom)?;
        self.turning |= display.spin != [0.0; 3];
        Some(image)
    }

    /// An orbital base (a `.QSM` file) as the shipyards show it now, in a
    /// rect of `size` layout pixels of `zoom` window pixels; `least` is
    /// the light its dark side gets.
    pub fn base(&mut self, file: &str, least: f32, size: [f32; 2], zoom: f32) -> Option<Image> {
        if !self.bases.contains_key(file) {
            let read = self.graphics.read(&format!("{}{file}", mesh::FOLDER)).ok();
            let mesh = read.and_then(|b| Mesh::parse(file, &b).ok());
            let read = mesh.map(|m| {
                let skin = |t: &String| self.picture(&format!("{}{t}", mesh::TEXTURES)).ok();
                let skins = m.textures.iter().map(skin).collect();
                (m, skins)
            });
            self.bases.insert(file.to_owned(), read);
        }
        let (mesh, skins) = self.bases.get(file)?.as_ref()?;
        let time = self.model_time;
        self.turning = true;
        Some(crate::base_model::draw(
            mesh, skins, least, time, size, zoom,
        ))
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
    pub fn font(&mut self, file: &str) -> Result<ab_glyph::FontVec, String> {
        let bytes = self
            .fonts
            .read(&format!("Fonts/{file}"))
            .map_err(|e| e.to_string())?;
        ab_glyph::FontVec::try_from_vec(bytes).map_err(|e| format!("{file}: {e}"))
    }
}
