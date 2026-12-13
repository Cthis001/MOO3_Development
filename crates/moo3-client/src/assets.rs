//! The original's pictures and fonts, read from the player's install.

use moo3_data::assets::FontTable;
use moo3_data::layout::LayoutFile;
use moo3_data::{Install, MobArchive};

use crate::image::Image;

type Archive = MobArchive<std::io::BufReader<std::fs::File>>;

/// The asset archives of an install, opened once.
pub struct Assets {
    graphics: Archive,
    /// Picture paths by lower-case file name without extension.
    by_name: std::collections::BTreeMap<String, String>,
    fonts: Archive,
    pub font_table: FontTable,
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
            return self.animation(&path).into_iter().next();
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
