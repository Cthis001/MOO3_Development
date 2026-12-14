//! The technology section (`TECHNOSV`, `0x4ac910` then `0x618380`):
//! every technology application the game knows, then each empire slot's
//! research. See `docs/reverse-engineering/save-files.md`.
//!
//! Tags are 8-byte names stored back to front, as elsewhere; they are kept
//! as the game's text, such as `TAHULL00`.

use super::small::{tag_value, TagValue};
use super::{Reader, Save};
use crate::error::Result;

/// An 8-byte tag as text (`Hull00`, `SocSc`), its padding spaces kept.
fn tag(r: &mut Reader) -> Result<String> {
    r.tag()
}

/// A technology application (`0x617770`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    /// Its name, such as `Rail Gun`.
    pub name: String,
    /// Its own tag (`Mass_10`), its kind (`ShWepSys`), its two text
    /// tags (`TAMASS10`, `TBMASS10`) and a last tag (`SDDIRFIR`, or
    /// `NONE`).
    pub tags: [String; 5],
    pub field_44: Vec<u64>,
    /// For each empire slot, a list of a tag and a byte (`0x617720`).
    pub by_empire: Vec<Vec<(u64, u8)>>,
    /// The field it belongs to, such as `TFBemWep` or `Armor`.
    pub field: String,
    pub field_1d4: Vec<TagValue>,
    pub field_1e0: Vec<TagValue>,
    pub field_1e8: u32,
    /// Its id: every application has its own, from 0 up (not in list
    /// order).
    pub id: u32,
}

fn application(r: &mut Reader) -> Result<Application> {
    r.version()?;
    let name = r.string()?;
    let tags = [tag(r)?, tag(r)?, tag(r)?, tag(r)?, tag(r)?];
    let field_44 = r.list32(|r| r.u64())?;
    let mut by_empire = Vec::with_capacity(32);
    for _ in 0..32 {
        by_empire.push(r.list32(|r| {
            r.version()?;
            Ok((r.u64()?, r.u8()?))
        })?);
    }
    Ok(Application {
        name,
        tags,
        field_44,
        by_empire,
        field: r.ascii()?,
        field_1d4: r.list32(tag_value)?,
        field_1e0: r.list32(tag_value)?,
        field_1e8: r.u32()?,
        id: r.u32()?,
    })
}

/// One of an empire's six research areas (`0x617c80`): `EB`, `MC`, `EN`,
/// `BS`, `PS`, `SS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub tag: String,
    pub field_08: u8,
    pub field_09: u8,
    pub field_0c: u32,
    pub field_10: u32,
}

/// One of an empire's six fields of study (`0x617d30`): social science,
/// biology, energy, mathematics, construction and economics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyField {
    pub tag: String,
    pub field_08: u8,
    pub field_0c: u32,
    /// The field's level and the next one.
    pub level: u8,
    pub field_11: u8,
    /// Research points: so far, and some second figure.
    pub points: u32,
    pub field_18: u32,
    pub field_1c: u8,
    pub field_20: u32,
}

/// Research on one application (`tApplicationResearchProgress`,
/// `0x617f90`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub field_04: u8,
    pub numbers: [u32; 9],
    pub field_30: i64,
    pub field_38: u32,
    pub field_3c: u32,
    pub field_40: u8,
    pub field_48: i64,
    /// The application's tag, such as `Hull00`.
    pub application: String,
    pub field_58: u32,
    pub field_5c: String,
}

/// An empire slot's research (`0x618180`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Research {
    pub areas: Vec<Area>,
    pub fields: Vec<StudyField>,
    pub progress: Vec<Progress>,
    pub field_34: Vec<u64>,
}

fn research(r: &mut Reader) -> Result<Research> {
    r.version()?;
    let areas = r.list32(|r| {
        r.version()?;
        Ok(Area {
            tag: tag(r)?,
            field_08: r.u8()?,
            field_09: r.u8()?,
            field_0c: r.u32()?,
            field_10: r.u32()?,
        })
    })?;
    let fields = r.list32(|r| {
        r.version()?;
        Ok(StudyField {
            tag: tag(r)?,
            field_08: r.u8()?,
            field_0c: r.u32()?,
            level: r.u8()?,
            field_11: r.u8()?,
            points: r.u32()?,
            field_18: r.u32()?,
            field_1c: r.u8()?,
            field_20: r.u32()?,
        })
    })?;
    let progress = r.list32(|r| {
        r.version()?;
        Ok(Progress {
            field_04: r.u8()?,
            numbers: r.array(|r| r.u32())?,
            field_30: r.fixed()?,
            field_38: r.u32()?,
            field_3c: r.u32()?,
            field_40: r.u8()?,
            field_48: r.fixed()?,
            application: tag(r)?,
            field_58: r.u32()?,
            field_5c: r.string()?,
        })
    })?;
    Ok(Research {
        areas,
        fields,
        progress,
        field_34: r.list32(|r| r.u64())?,
    })
}

/// The technology section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Technology {
    pub applications: Vec<Application>,
    /// Each empire slot's research, 32 of them.
    pub research: Vec<Research>,
    pub field_414: u32,
    pub field_418: u32,
}

fn technology(r: &mut Reader) -> Result<Technology> {
    r.version()?;
    Ok(Technology {
        applications: r.list32(application)?,
        research: r.list32(research)?,
        field_414: r.u32()?,
        field_418: r.u32()?,
    })
}

impl Save<'_> {
    /// Reads the technology section whole.
    pub fn technology(&self, file: &str) -> Result<Technology> {
        super::small::whole(self, file, "TECHNOSV", technology)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag_bytes(s: &str) -> Vec<u8> {
        let mut b = format!("{s:>8}").into_bytes();
        b.reverse();
        b
    }

    #[test]
    fn a_study_field_reads() {
        let mut b = vec![0xc1, 0, 0, 0, 0, 0, 0, 0, 1, 0xc1];
        b.extend(tag_bytes("Energ"));
        b.push(0);
        b.extend(2u32.to_be_bytes());
        b.extend([11, 16]);
        b.extend(300u32.to_be_bytes());
        b.extend(250u32.to_be_bytes());
        b.push(100);
        b.extend(20u32.to_be_bytes());
        b.extend([0; 8]);
        let mut r = Reader::new("test", &b);
        let v = research(&mut r).unwrap();
        r.end("test").unwrap();
        assert!(v.areas.is_empty());
        assert_eq!(v.fields[0].tag.trim(), "Energ");
        assert_eq!((v.fields[0].level, v.fields[0].points), (11, 300));
    }
}
