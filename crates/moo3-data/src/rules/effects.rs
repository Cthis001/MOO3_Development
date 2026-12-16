//! How weapons' shots look and sound in a space battle
//! (`SCD_Effects.txt`): one table for energy bolts and one for beams,
//! each row found by the `Visual` number of a `WeaponsTable` row.
//!
//! The original reads both tables in `0x537630` and keeps a row's two
//! sounds, the shot's (`A_SoundFile`) and the hit's (`H_SoundFile`); see
//! "Battle sounds" in `docs/reverse-engineering/combat-and-columns.md`.
//! The file is optional: without it shots make no sound.

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const EFFECTS_FILE: &str = "SCD_Effects";
pub const BOLTS: &str = "SCD_BoltWeaponEffects";
pub const BEAMS: &str = "SCD_BeamWeaponEffects";

/// One kind of shot.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponEffect {
    /// The number a weapon's `Visual` names (`ID`).
    pub id: i64,
    /// A beam (drawn from the gun to the target at once) rather than a
    /// bolt that flies.
    pub beam: bool,
    /// The shot's pictures: the base of their names, and how many.
    pub texture: String,
    pub frames: i64,
    /// Pictures a second (`A_FPS`), and a bolt's size against its
    /// picture's (`A_Scale`).
    pub fps: f64,
    pub scale: f64,
    /// A beam's width and how fast its pictures slide along it, in world
    /// units (`A_Width`, `A_Scroll`), and how often its picture repeats
    /// along it (`A_Comp`).
    pub width: f64,
    pub scroll: f64,
    pub compression: f64,
    /// What a bolt flies at, in world units a second (`A_Speed`); a
    /// beam's how long it lasts, in seconds (`A_Duration`).
    pub speed: f64,
    pub duration: f64,
    /// The sound as it is fired and as it hits, without `.aif`.
    pub attack_sound: String,
    pub hit_sound: String,
    /// The hit's pictures.
    pub hit_texture: String,
    pub hit_frames: i64,
    pub hit_fps: f64,
    pub hit_scale: f64,
}

/// Every row of both tables, bolts first; none without the file.
pub fn load(set: &RuleSet) -> Result<Vec<WeaponEffect>> {
    if set.sheet(EFFECTS_FILE).is_none() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (table, beam) in [(BOLTS, false), (BEAMS, true)] {
        let cx = Ctx::new(set, EFFECTS_FILE, table)?;
        for row in &cx.table.rows {
            let number = |c: &str| cx.str_or_empty(row, c).trim().parse::<f64>().unwrap_or(0.0);
            out.push(WeaponEffect {
                id: cx.i64(row, "ID")?,
                beam,
                texture: cx
                    .str_or_empty(row, "AttackTextureFileBase")
                    .trim()
                    .to_owned(),
                frames: number("A_NumFrames") as i64,
                fps: number("A_FPS"),
                scale: number("A_Scale"),
                width: number("A_Width"),
                scroll: number("A_Scroll"),
                compression: number("A_Comp"),
                speed: number("A_Speed"),
                duration: number("A_Duration"),
                attack_sound: cx.str_or_empty(row, "A_SoundFile").trim().to_owned(),
                hit_sound: cx.str_or_empty(row, "H_SoundFile").to_owned(),
                hit_texture: cx.str_or_empty(row, "HitTextureFileBase").trim().to_owned(),
                hit_frames: number("H_NumFrames") as i64,
                hit_fps: number("H_FPS"),
                hit_scale: number("H_Scale"),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    /// A made-up file shaped like the original's: notes before each
    /// table, and a hit sound with a space in its name, kept as it is.
    #[test]
    fn reads_bolts_and_beams() {
        let text = "Notes on bolts:\t\t\n\n\
TableStart\tSCD_BoltWeaponEffects\n\
ColumnHeadingsStart\tID\tAttackTextureFileBase\tA_NumFrames\tA_FPS\tA_Scale\tA_Speed\tA_SoundFile\tHitTextureFileBase\tH_NumFrames\tH_FPS\tH_Scale\tH_SoundFile\n\
RowHeadingsStart\n\
Effect_0\t7\tZap\t3\t15\t0.4\t5000\ts_zap\tBoom\t15\t15\t1.0\th_zap\n\
TableEnd\n\
Notes on beams:\n\
TableStart\tSCD_BeamWeaponEffects\n\
ColumnHeadingsStart\tID\tAttackTextureFileBase\tA_NumFrames\tA_FPS\tA_Comp\tA_Scroll\tA_Width\tA_Duration\tA_SoundFile\tHitTextureFileBase\tH_NumFrames\tH_FPS\tH_Scale\tH_SoundFile\n\
RowHeadingsStart\n\
Effect_1\t107\tRay\t1\t0\t0.5\t0\t10\t0.50\ts_ray\tFlash\t15\t15\t1.0\th_ ray\n\
TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(EFFECTS_FILE, text).unwrap());
        let all = load(&set).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].id, all[0].beam, all[0].attack_sound.as_str()),
            (7, false, "s_zap")
        );
        assert_eq!((all[0].frames, all[0].speed), (3, 5000.0));
        assert_eq!((all[1].id, all[1].beam, all[1].duration), (107, true, 0.5));
        assert_eq!(all[1].hit_sound, "h_ ray");
        assert_eq!(
            (all[0].fps, all[0].scale, all[0].hit_scale),
            (15.0, 0.4, 1.0)
        );
        let ray = &all[1];
        assert_eq!((ray.width, ray.scroll, ray.compression), (10.0, 0.0, 0.5));
        assert_eq!(
            (ray.hit_texture.as_str(), ray.hit_frames, ray.hit_fps),
            ("Flash", 15, 15.0)
        );
        assert!(load(&RuleSet::default()).unwrap().is_empty());
    }
}
