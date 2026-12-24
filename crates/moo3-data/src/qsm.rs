//! The orbital stations' models (`.QSM`) in `Graphics.mob`: triangles with
//! textures, unlike the ships' voxels ([`crate::model`]). The notes are in
//! `docs/reverse-engineering/3d-models.md`.

use crate::error::{DataError, Result};

/// The archive folders of the models and their textures.
pub const FOLDER: &str = "Graphics/Space Combat/QSMs/";
pub const TEXTURES: &str = "Graphics/Space Combat/QSMs/Orbital Textures/";

/// A corner: where it is, which way its surface faces, and its place in
/// the texture (0 to 1 across and down, repeating outside that).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    pub texture: [f32; 2],
}

/// Three corners and what covers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triangle {
    pub corners: [u16; 3],
    /// Its place in [`Mesh::textures`], or `None` for the plain one.
    pub texture: Option<u8>,
}

/// A parsed `.QSM` file.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    pub triangles: Vec<Triangle>,
    /// The texture files' names, only as many as the triangles use.
    pub textures: Vec<String>,
}

struct Reader<'a> {
    file: &'a str,
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn bad(&self, message: &str) -> DataError {
        DataError::Binary {
            file: self.file.to_owned(),
            offset: self.at,
            message: message.to_owned(),
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n);
        let part = end.and_then(|end| self.data.get(self.at..end));
        let part = part.ok_or_else(|| self.bad("the file is cut off"))?;
        self.at += n;
        Ok(part)
    }

    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u16(&mut self) -> Result<u16> {
        self.bytes().map(u16::from_be_bytes)
    }

    fn f32s<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            // The human stations have corners that face no way at all.
            let read = f32::from_be_bytes(self.bytes()?);
            *v = if read.is_finite() { read } else { 0.0 };
        }
        Ok(out)
    }
}

impl Mesh {
    /// Parses a `.QSM` file (`0x4f7950`). `file` names it in errors.
    pub fn parse(file: &str, data: &[u8]) -> Result<Mesh> {
        let mut r = Reader { file, data, at: 0 };
        let count = r.u16()?;
        let mut corners = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            corners.push(Corner {
                at: r.f32s()?,
                normal: r.f32s()?,
                texture: r.f32s()?,
            });
        }
        // The flat faces, for a way of drawing no screen asks for.
        let faces = r.u16()?;
        r.take(usize::from(faces) * 8)?;
        let count = r.u16()?;
        let mut triangles = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            // The way the whole triangle faces, for the same.
            r.f32s::<3>()?;
            let three = [r.u16()?, r.u16()?, r.u16()?];
            if three.iter().any(|c| usize::from(*c) >= corners.len()) {
                return Err(r.bad("a triangle has a corner that is not there"));
            }
            let [texture] = r.bytes()?;
            triangles.push(Triangle {
                corners: three,
                texture: texture.checked_sub(1),
            });
        }
        // Most files say they have far more textures than they do, and go
        // on into rubbish after the last.
        let [named] = r.bytes()?;
        let used = triangles.iter().filter_map(|t| t.texture).max();
        let used = used.map_or(0, |t| usize::from(t) + 1);
        if used > usize::from(named) {
            return Err(r.bad("a triangle has a texture that is not there"));
        }
        let mut textures = Vec::with_capacity(used);
        for _ in 0..used {
            let rest = r.data.get(r.at..).unwrap_or_default();
            let end = rest.iter().position(|b| *b == 0);
            let end = end.ok_or_else(|| r.bad("a texture's name does not end"))?;
            let name = r.take(end)?;
            textures.push(String::from_utf8_lossy(name).into_owned());
            // The end of the name, and the seconds an animation takes.
            r.take(5)?;
        }
        Ok(Mesh {
            corners,
            triangles,
            textures,
        })
    }
}

/// The file of an orbital design (`0x523630`): its race family (19 is the
/// New Orions) and its hull's place in the ship size box. The names are
/// not what they seem: the smallest hulls get the `Doom` ones.
pub fn orbital_file(species: i64, hull: usize) -> String {
    // The model's number, 1 to 7, as the ships' (`ship_object`).
    let number = (hull / 2).min(6) + 1;
    if species == 19 {
        return format!("ShpOriSta{}.QSM", if number <= 3 { 2 } else { 1 });
    }
    let family = match species {
        1 => "Eth",
        2 => "Geo",
        3 => "Cyb",
        4 => "Ich",
        5 => "Har",
        6 => "Ins",
        7 => "Sau",
        _ => "Hum",
    };
    let kind = match number {
        1 | 2 => "Doom",
        3..=5 => "Sta1",
        _ => "Sta2",
    };
    format!("Shp{family}{kind}.QSM")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// One triangle with the second of two textures, then rubbish.
    fn file() -> Vec<u8> {
        let mut out = vec![0, 3];
        for i in 0..24u8 {
            out.extend(f32::from(i).to_be_bytes());
        }
        out.extend([0, 1, 0, 3, 0, 0, 0, 1, 0, 0]);
        out.extend([0, 1]);
        out.extend([0; 12]);
        out.extend([0, 2, 0, 1, 0, 0, 2]);
        out.extend(b"\x3bone.png\0\x3f\x80\0\0two.png\0\x3f\x80\0\0\xc0\x96");
        out
    }

    #[test]
    fn a_model_is_read() {
        let m = Mesh::parse("t", &file()).unwrap();
        assert_eq!(m.corners.len(), 3);
        assert_eq!(m.corners[1].at, [8.0, 9.0, 10.0]);
        assert_eq!(m.corners[1].normal, [11.0, 12.0, 13.0]);
        assert_eq!(m.corners[1].texture, [14.0, 15.0]);
        assert_eq!(m.triangles.len(), 1);
        assert_eq!(m.triangles[0].corners, [2, 1, 0]);
        assert_eq!(m.triangles[0].texture, Some(1));
        assert_eq!(m.textures, ["one.png", "two.png"]);
    }

    #[test]
    fn a_damaged_model_is_an_error() {
        let whole = file();
        for n in 0..whole.len() - 2 {
            assert!(Mesh::parse("t", &whole[..n]).is_err(), "{n}");
        }
        // A corner past the end.
        let mut bad = whole.clone();
        bad[2 + 96 + 10 + 2 + 12 + 1] = 3;
        assert!(Mesh::parse("t", &bad).is_err());
    }

    #[test]
    fn hulls_have_their_models() {
        assert_eq!(orbital_file(0, 0), "ShpHumDoom.QSM");
        assert_eq!(orbital_file(4, 3), "ShpIchDoom.QSM");
        assert_eq!(orbital_file(7, 4), "ShpSauSta1.QSM");
        assert_eq!(orbital_file(7, 9), "ShpSauSta1.QSM");
        assert_eq!(orbital_file(1, 13), "ShpEthSta2.QSM");
        assert_eq!(orbital_file(19, 5), "ShpOriSta2.QSM");
        assert_eq!(orbital_file(19, 6), "ShpOriSta1.QSM");
        assert_eq!(orbital_file(32, 13), "ShpHumSta2.QSM");
    }

    #[test]
    fn every_model_and_its_textures_are_there() {
        let Some(install) = crate::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut mob = crate::mob::MobArchive::open(install.unwrap().graphics_mob()).unwrap();
        for species in (0..8).chain([19]) {
            for hull in 0..14 {
                let file = orbital_file(species, hull);
                let bytes = mob.read(&format!("{FOLDER}{file}")).unwrap();
                let mesh = Mesh::parse(&file, &bytes).unwrap();
                assert!(mesh.triangles.len() > 100, "{file}");
                assert!(!mesh.textures.is_empty(), "{file}");
                for t in &mesh.textures {
                    let at = format!("{TEXTURES}{t}");
                    assert!(mob.entry(&at).is_some(), "{file}: {t}");
                }
            }
        }
    }
}
