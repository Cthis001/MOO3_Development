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
            if let Some(stem) = lower.strip_suffix(".png") {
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
    /// (`pic_background_1pb`).
    pub fn picture_named(&mut self, name: &str) -> Option<Image> {
        let path = self.by_name.get(&name.to_ascii_lowercase())?.clone();
        self.picture(&path).ok()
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
