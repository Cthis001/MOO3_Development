//! The original's pictures and fonts, read from the player's install.

use moo3_data::assets::FontTable;
use moo3_data::{Install, MobArchive};

use crate::image::Image;

type Archive = MobArchive<std::io::BufReader<std::fs::File>>;

/// The asset archives of an install, opened once.
pub struct Assets {
    graphics: Archive,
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
        Ok(Assets {
            graphics,
            fonts,
            font_table,
        })
    }

    /// A picture from `Graphics.mob`, by its path there (`Graphics/...`).
    pub fn picture(&mut self, name: &str) -> Result<Image, String> {
        let bytes = self.graphics.read(name).map_err(|e| e.to_string())?;
        Image::from_png(&bytes).map_err(|e| format!("{name}: {e}"))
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
