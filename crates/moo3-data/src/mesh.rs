//! Reader for the orbital bases' models (`.QSM`, "quick static mesh") in
//! `Graphics.mob`.
//!
//! Unlike the ships' voxels ([`crate::model`]) these are textured
//! triangles. The format was read out of the original's loader
//! (`0x4f7950`); `docs/reverse-engineering/3d-models.md` has the notes.
//!
//! Numbers are big-endian. The file is the vertices, a list of triangle
//! strips' starts (not needed to draw it), the triangles and the names of
//! its textures.

use crate::error::{DataError, Result};

/// The folder in `Graphics.mob` with the models, and the one with their
/// textures.
pub const FOLDER: &str = "Graphics/Space Combat/QSMs/";
pub const TEXTURES: &str = "Graphics/Space Combat/QSMs/Orbital Textures/";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub at: [f32; 3],
    /// Which way the surface faces. A few files have some that are not
    /// numbers; the original lights those as if turned from the light.
    pub normal: [f32; 3],
    /// Its place in the texture, which repeats past 1.
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Face {
    /// Its corners' places in [`Mesh::vertices`], all within it.
    pub corners: [u16; 3],
    /// 0 for none, else one more than its texture's place in
    /// [`Mesh::textures`].
    pub texture: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub faces: Vec<Face>,
    /// The textures' file names, in [`TEXTURES`]. The lists of some files
    /// run on with names no face uses.
    pub textures: Vec<String>,
}

struct Reader<'a> {
    name: &'a str,
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n);
        let bytes = end.and_then(|end| self.data.get(self.at..end));
        let bytes = bytes.ok_or_else(|| self.err("runs past the end"))?;
        self.at += n;
        Ok(bytes)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            let b = self.take(4)?;
            *v = f32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        Ok(out)
    }

    fn err(&self, message: &str) -> DataError {
        DataError::Binary {
            file: self.name.to_owned(),
            offset: self.at,
            message: message.to_owned(),
        }
    }
}

impl Mesh {
    pub fn parse(name: &str, data: &[u8]) -> Result<Mesh> {
        let mut r = Reader { name, data, at: 0 };
        let mut vertices = Vec::new();
        for _ in 0..r.u16()? {
            vertices.push(Vertex {
                at: r.floats()?,
                normal: r.floats()?,
                uv: r.floats()?,
            });
        }
        let strips = r.u16()?;
        r.take(usize::from(strips) * 8)?;
        let mut faces = Vec::new();
        for _ in 0..r.u16()? {
            // The face's own direction, for the flat light no screen uses.
            r.floats::<3>()?;
            let corners = [r.u16()?, r.u16()?, r.u16()?];
            if corners.iter().any(|&c| usize::from(c) >= vertices.len()) {
                return Err(r.err("a face has a corner that is not there"));
            }
            let texture = r.u8()?;
            faces.push(Face { corners, texture });
        }
        let count = r.u8()?;
        let used = faces.iter().map(|f| f.texture).max().unwrap_or(0);
        if used > count {
            return Err(r.err("a face has a texture that is not there"));
        }
        let mut textures = Vec::new();
        // Only the ones in use: the rest of the list can be rubbish.
        for _ in 0..used {
            let rest = &data[r.at..];
            let long = rest.iter().position(|&b| b == 0);
            let long = long.ok_or_else(|| r.err("a name runs past the end"))?;
            let text = r.take(long)?;
            textures.push(String::from_utf8_lossy(text).into_owned());
            r.take(1)?;
            // How fast it plays, when it is an animation; none is.
            r.floats::<1>()?;
        }
        Ok(Mesh {
            vertices,
            faces,
            textures,
        })
    }
}

/// The file of an orbital base (`0x523630`): by its owner's family, as
/// [`crate::model::ships_file`] counts them (19 is the New Orions'), and
/// the place of its hull in the ship size box.
pub fn base_file(species: i64, hull: usize) -> &'static str {
    // The hull's `UseGraph`, 1 to 7, as the ships' objects have.
    let graph = (hull / 2).min(6) + 1;
    if species == 19 {
        return if graph <= 3 {
            "ShpOriSta2.QSM"
        } else {
            "ShpOriSta1.QSM"
        };
    }
    let kinds = match species {
        1 => ["ShpEthDoom.QSM", "ShpEthSta1.QSM", "ShpEthSta2.QSM"],
        2 => ["ShpGeoDoom.QSM", "ShpGeoSta1.QSM", "ShpGeoSta2.QSM"],
        3 => ["ShpCybDoom.QSM", "ShpCybSta1.QSM", "ShpCybSta2.QSM"],
        4 => ["ShpIchDoom.QSM", "ShpIchSta1.QSM", "ShpIchSta2.QSM"],
        5 => ["ShpHarDoom.QSM", "ShpHarSta1.QSM", "ShpHarSta2.QSM"],
        6 => ["ShpInsDoom.QSM", "ShpInsSta1.QSM", "ShpInsSta2.QSM"],
        7 => ["ShpSauDoom.QSM", "ShpSauSta1.QSM", "ShpSauSta2.QSM"],
        _ => ["ShpHumDoom.QSM", "ShpHumSta1.QSM", "ShpHumSta2.QSM"],
    };
    kinds[match graph {
        1 | 2 => 0,
        3..=5 => 1,
        _ => 2,
    }]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A made-up triangle with one texture and a second, unused name that
    /// is cut short.
    fn file(corner: u16, texture: u8) -> Vec<u8> {
        let mut out = 3u16.to_be_bytes().to_vec();
        for i in 0..24u8 {
            out.extend(f32::from(i).to_be_bytes());
        }
        out.extend(1u16.to_be_bytes());
        out.extend([0; 8]);
        out.extend(1u16.to_be_bytes());
        out.extend([0; 12]);
        for c in [0, 1, corner] {
            out.extend(c.to_be_bytes());
        }
        out.extend([texture, 2]);
        out.extend(b"skin.png\0");
        out.extend(1f32.to_be_bytes());
        out.extend(b"rub");
        out
    }

    #[test]
    fn a_mesh_is_read() {
        let m = Mesh::parse("t", &file(2, 1)).unwrap();
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.vertices[1].at, [8.0, 9.0, 10.0]);
        assert_eq!(m.vertices[1].normal, [11.0, 12.0, 13.0]);
        assert_eq!(m.vertices[2].uv, [22.0, 23.0]);
        let face = Face {
            corners: [0, 1, 2],
            texture: 1,
        };
        assert_eq!(m.faces, [face]);
        assert_eq!(m.textures, ["skin.png"]);
    }

    #[test]
    fn damaged_meshes_are_errors() {
        assert!(Mesh::parse("t", &file(3, 1)).is_err());
        assert!(Mesh::parse("t", &file(2, 2)).is_err());
        assert!(Mesh::parse("t", &file(2, 3)).is_err());
        let whole = file(2, 1);
        for n in 0..whole.len() - 3 {
            assert!(Mesh::parse("t", &whole[..n]).is_err(), "{n}");
        }
    }

    #[test]
    fn a_base_goes_by_its_family_and_hull() {
        assert_eq!(base_file(6, 5), "ShpInsSta1.QSM");
        assert_eq!(base_file(6, 0), "ShpInsDoom.QSM");
        assert_eq!(base_file(0, 3), "ShpHumDoom.QSM");
        assert_eq!(base_file(7, 9), "ShpSauSta1.QSM");
        assert_eq!(base_file(1, 10), "ShpEthSta2.QSM");
        assert_eq!(base_file(12, 13), "ShpHumSta2.QSM");
        assert_eq!(base_file(19, 5), "ShpOriSta2.QSM");
        assert_eq!(base_file(19, 6), "ShpOriSta1.QSM");
    }
}
