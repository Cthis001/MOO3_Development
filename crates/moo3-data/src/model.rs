//! Reader for the 3D models (`.vsx`) in `Objects.mob`.
//!
//! A model is made of small coloured cubes (voxels), each with a surface
//! direction for the lighting; there are no triangles. One file holds a
//! set of objects (a race family's ships, say), each at several levels
//! of detail, every level half the size of the one before. The format was
//! read out of the original's drawing code (`0x75fc40`, the chunk
//! directory at `0x79e180` and `0x79e310`);
//! `docs/reverse-engineering/3d-models.md` has the notes.
//!
//! Numbers are big-endian. The file is a collection of chunks found by a
//! four-letter tag and a number: `CKHD` the header with the palette,
//! `CKNM` an object's name, `CKSQ` a sequence (an object at one level of
//! detail), `CKFR` a frame, `CKMT` the packed voxels of every frame, and
//! `CKFV` which blocks of a frame show from each side (a shortcut for the
//! original's drawing, not read here).

use std::collections::BTreeMap;

use crate::error::{DataError, Result};

/// The collection's first bytes, and the header chunk's.
const COLLECTION: u32 = 0xCC00_0001;
const HEADER: u32 = 0x0306_0903;

/// An empty block in a frame's list.
const NO_BLOCK: u32 = u32::MAX;

/// Where the palette starts in the header chunk.
const PALETTE: usize = 0xA8;

/// One coloured cube of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voxel {
    pub at: [u8; 3],
    /// Its colour's place in the file's palette.
    pub color: u8,
    /// Which of the original's 256 surface directions it faces.
    pub normal: u8,
}

/// An object at one level of detail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sequence {
    /// Its size against the finest level: 1, 1/2, 1/4, 1/8.
    pub scale: f32,
    /// How long it runs before starting over; nothing in the shipped
    /// files moves.
    pub duration: u32,
    /// Its first frame, and how many it has.
    pub first_frame: u32,
    pub frames: u32,
}

/// One frame's voxels.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub scale: f32,
    /// The box around the voxels.
    pub min: [i32; 3],
    pub max: [i32; 3],
    /// The point the object turns about.
    pub pivot: [i32; 3],
    pub voxels: Vec<Voxel>,
}

/// A `.vsx` file.
#[derive(Debug, Clone)]
pub struct ModelFile {
    file: String,
    data: Vec<u8>,
    /// Each chunk's start and end by tag and number.
    chunks: BTreeMap<([u8; 4], u32), (usize, usize)>,
    /// The objects' names, as the file spells them (`SHP01`).
    pub names: Vec<String>,
    /// Red, green and blue.
    pub palette: Vec<[u8; 3]>,
    /// How many levels of detail each object has.
    pub levels: u32,
}

impl ModelFile {
    /// Reads the chunk directory, names and palette; frames are unpacked
    /// one at a time by [`ModelFile::frame`].
    pub fn parse(file: &str, data: Vec<u8>) -> Result<ModelFile> {
        let mut out = ModelFile {
            file: file.to_owned(),
            data,
            chunks: BTreeMap::new(),
            names: Vec::new(),
            palette: Vec::new(),
            levels: 0,
        };
        if out.u32(0)? != COLLECTION {
            return Err(out.err(0, "not a model collection"));
        }
        let directory = out.u32(4)? as usize;
        let count = out.u32(directory)? as usize;
        for i in 0..count {
            let at = directory + 4 + i * 24;
            let t = out.bytes(at, 4)?;
            let tag = [t[0], t[1], t[2], t[3]];
            let number = out.u32(at + 4)?;
            let start = out.u32(at + 8)? as usize;
            let size = out.u32(at + 12)? as usize;
            out.bytes(start, size)?;
            out.chunks.insert((tag, number), (start, start + size));
        }
        let (head, head_end) = out.chunk(b"CKHD", 0)?;
        if out.u32(head)? != HEADER {
            return Err(out.err(head, "unknown model version"));
        }
        let colors = out.u32(head + 0x10)? as usize;
        out.levels = out.u32(head + 0x18)?;
        let objects = out.u32(head + 0x1C)?;
        if head + PALETTE + colors.saturating_mul(4) > head_end {
            return Err(out.err(head, "the palette runs past its chunk"));
        }
        for i in 0..colors {
            let c = out.bytes(head + PALETTE + i * 4, 4)?;
            let rgb = [c[1], c[2], c[3]];
            out.palette.push(rgb);
        }
        for i in 0..objects {
            let (start, end) = out.chunk(b"CKNM", i)?;
            let name = out.bytes(start, end - start)?;
            let name = name.split(|&b| b == 0).next().unwrap_or_default();
            let name = String::from_utf8_lossy(name).into_owned();
            out.names.push(name);
        }
        Ok(out)
    }

    /// The object called `name`, its case ignored as the game's own
    /// lookups do (its code asks for `shp01`, the files say `SHP01`).
    pub fn object(&self, name: &str) -> Option<u32> {
        let i = self
            .names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))?;
        u32::try_from(i).ok()
    }

    /// An object at a level of detail, 0 the finest (`0x75f3a0`: the
    /// sequences run through the objects at one level, then the next).
    pub fn sequence(&self, object: u32, level: u32) -> Result<Sequence> {
        if object as usize >= self.names.len() || level >= self.levels {
            return Err(DataError::MissingEntry(format!(
                "{}: object {object} at level {level}",
                self.file
            )));
        }
        let number = level * self.names.len() as u32 + object;
        let (at, _) = self.chunk(b"CKSQ", number)?;
        Ok(Sequence {
            scale: f32::from_bits(self.u32(at)?),
            duration: self.u32(at + 0x10)?,
            first_frame: self.u32(at + 0x14)?,
            frames: self.u32(at + 0x18)?,
        })
    }

    /// Unpacks a frame.
    pub fn frame(&self, number: u32) -> Result<Frame> {
        let (at, end) = self.chunk(b"CKFR", number)?;
        let (blocks, blocks_end) = self.chunk(b"CKMT", 0)?;
        let triple = |from: usize| -> Result<[i32; 3]> {
            Ok([
                self.u32(from)? as i32,
                self.u32(from + 4)? as i32,
                self.u32(from + 8)? as i32,
            ])
        };
        let mut out = Frame {
            scale: f32::from_bits(self.u32(at)?),
            min: triple(at + 0x04)?,
            max: triple(at + 0x10)?,
            pivot: triple(at + 0x1C)?,
            voxels: Vec::new(),
        };
        let count = self.u32(at + 0x38)? as usize;
        if at + 0x3C + count.saturating_mul(4) > end {
            return Err(self.err(at, "the block list runs past its chunk"));
        }
        for i in 0..count {
            let offset = self.u32(at + 0x3C + i * 4)?;
            if offset != NO_BLOCK {
                let start = blocks + offset as usize;
                self.block(start, blocks_end, &mut out.voxels)?;
            }
        }
        Ok(out)
    }

    /// One block: up to 64 voxels of a cube four to a side. The first
    /// byte says how the positions, colours and surface directions are
    /// packed; the next three are the cube's corner.
    fn block(&self, start: usize, end: usize, out: &mut Vec<Voxel>) -> Result<()> {
        let mut at = start;
        let mut take = |n: usize| -> Result<&[u8]> {
            if at + n > end {
                return Err(self.err(at, "a block runs past its chunk"));
            }
            let s = self.bytes(at, n)?;
            at += n;
            Ok(s)
        };
        let head = take(4)?;
        let (mode, corner) = (head[0], [head[1], head[2], head[3]]);
        let places: Vec<u8> = if mode & 8 == 0 {
            take(usize::from(mode & 7))?.to_vec()
        } else {
            // A bit for each place, the first in the highest bit.
            let mask = take(8)?;
            (0..64)
                .filter(|&i: &u8| mask[usize::from(i / 8)] & (0x80 >> (i % 8)) != 0)
                .collect()
        };
        // One value a voxel, one for all, or four bits a voxel added to a
        // base.
        let mut values = |how: u8, n: usize| -> Result<Vec<u8>> {
            Ok(match how {
                0 => take(n)?.to_vec(),
                1 => vec![take(1)?[0]; n],
                2 => {
                    let base = take(1)?[0];
                    take(n.div_ceil(2))?
                        .iter()
                        .flat_map(|b| [base.wrapping_add(b >> 4), base.wrapping_add(b & 15)])
                        .take(n)
                        .collect()
                }
                _ => return Err(self.err(start, "unknown packing")),
            })
        };
        let n = places.len();
        let colors = values(mode >> 6, n)?;
        // The original keeps finer tables of directions and lets a block
        // pick one; every shipped block picks the first.
        if values(0, 1)? != [0] {
            return Err(self.err(start, "unknown table of surface directions"));
        }
        let normals = values(mode >> 4 & 3, n)?;
        for ((place, color), normal) in places.into_iter().zip(colors).zip(normals) {
            let inside = [place >> 4 & 3, place >> 2 & 3, place & 3];
            out.push(Voxel {
                at: [
                    corner[0].wrapping_add(inside[0]),
                    corner[1].wrapping_add(inside[1]),
                    corner[2].wrapping_add(inside[2]),
                ],
                color,
                normal,
            });
        }
        Ok(())
    }

    fn chunk(&self, tag: &[u8; 4], number: u32) -> Result<(usize, usize)> {
        self.chunks.get(&(*tag, number)).copied().ok_or_else(|| {
            DataError::MissingEntry(format!(
                "{}: {} {number}",
                self.file,
                String::from_utf8_lossy(tag)
            ))
        })
    }

    fn bytes(&self, at: usize, n: usize) -> Result<&[u8]> {
        at.checked_add(n)
            .and_then(|end| self.data.get(at..end))
            .ok_or_else(|| self.err(at, "runs past the end"))
    }

    fn u32(&self, at: usize) -> Result<u32> {
        let b = self.bytes(at, 4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn err(&self, offset: usize, message: &str) -> DataError {
        DataError::Binary {
            file: self.file.clone(),
            offset,
            message: message.to_owned(),
        }
    }
}

/// The file of a race family's ships (`0x4dff20`): the family's number in
/// the race table, and whether the double-size set is wanted, as the
/// ship pictures do (the space battle uses the other). Any other number
/// gets the human ships.
pub fn ships_file(species: i64, large: bool) -> String {
    let family = match species {
        1 => "eth",
        2 => "geo",
        3 => "cyb",
        4 => "ich",
        5 => "har",
        6 => "ins",
        7 => "sau",
        _ => "hum",
    };
    format!("{family}_all{}.vsx", if large { 50 } else { 25 })
}

/// The space battle's files of a race family: its ships and its wrecks'
/// pieces (`0x4d94e0`). The New Orions are family 19 and the Guardian 32.
pub fn battle_files(species: i64) -> (String, &'static str) {
    match species {
        19 => ("neworions25.vsx".into(), "OrionDebris25.vsx"),
        32 => ("guardian25.vsx".into(), "OrionDebris25.vsx"),
        _ => {
            let debris = match species {
                1 => "EtherDebris25.vsx",
                2 => "GeoDebris25.vsx",
                3 => "CybDebris25.vsx",
                4 => "IchthysDebris25.vsx",
                5 => "HarvDebris25.vsx",
                6 => "insectDebris25.vsx",
                7 => "SaurDebris25.vsx",
                _ => "HumanDebris25.vsx",
            };
            (ships_file(species, false), debris)
        }
    }
}

/// The object that shows the hull at a place in the ship size box
/// (`0x4d5db0`): seven, each for two places next to each other.
pub fn ship_object(hull: usize) -> String {
    format!("shp0{}", (hull / 2).min(6) + 1)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn be(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_be_bytes()).collect()
    }

    /// A made-up collection: one object of one frame over `blocks`.
    fn file(blocks: &[Vec<u8>]) -> Vec<u8> {
        let mut head = be(&[HEADER, 0, 0, 0, 256, 8, 1, 1, 1, 1]);
        head.resize(PALETTE, 0);
        for i in 0..256u32 {
            head.extend(be(&[i << 16 | 7 << 8 | 9]));
        }
        let mut offsets = vec![NO_BLOCK];
        let mut packed = Vec::new();
        for b in blocks {
            offsets.push(packed.len() as u32);
            packed.extend(b);
        }
        let one = 1.0f32.to_bits();
        let mut frame = be(&[one, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 100_000, 0, 0]);
        frame.extend(be(&[offsets.len() as u32]));
        frame.extend(be(&offsets));
        let mut name = b"TEST01".to_vec();
        name.resize(16, 0);
        let chunks: [(&[u8; 4], Vec<u8>); 5] = [
            (b"CKFR", frame),
            (b"CKHD", head),
            (b"CKMT", packed),
            (b"CKNM", name),
            (b"CKSQ", be(&[one, 0, 0, 0, 100_000, 0, 1])),
        ];
        let mut body = vec![0; 0x40];
        let mut directory = be(&[chunks.len() as u32]);
        for (tag, data) in &chunks {
            directory.extend(*tag);
            directory.extend(be(&[0, body.len() as u32, data.len() as u32, 0, 0]));
            body.extend(data);
        }
        let start = be(&[COLLECTION, body.len() as u32]);
        body[..8].copy_from_slice(&start);
        body.extend(directory);
        body
    }

    fn voxel(at: [u8; 3], color: u8, normal: u8) -> Voxel {
        Voxel { at, color, normal }
    }

    #[test]
    fn reads_every_way_of_packing_a_block() {
        let f = file(&[
            // Two listed places, a colour and a direction each.
            vec![0x02, 8, 12, 16, 0, 0b11_01_10, 5, 6, 0, 70, 71],
            // A mask with three places; one colour; one direction.
            vec![0x58, 0, 0, 0, 0x80, 0, 0x01, 0, 0, 0, 0, 0x01, 9, 0, 33],
            // Three places; colours and directions from a base.
            vec![0xA3, 4, 4, 4, 1, 2, 3, 100, 0x12, 0x3F, 0, 200, 0x45, 0x60],
        ]);
        let m = ModelFile::parse("made-up.vsx", f).unwrap();
        assert_eq!(m.names, ["TEST01"]);
        assert_eq!(m.object("test01"), Some(0));
        assert_eq!(m.object("test02"), None);
        assert_eq!(m.palette[20], [20, 7, 9]);
        let s = m.sequence(0, 0).unwrap();
        assert_eq!((s.scale, s.first_frame, s.frames), (1.0, 0, 1));
        assert!(m.sequence(0, 1).is_err());
        assert!(m.sequence(1, 0).is_err());
        let frame = m.frame(0).unwrap();
        assert_eq!(frame.min, [1, 2, 3]);
        assert_eq!(frame.max, [4, 5, 6]);
        assert_eq!(frame.pivot, [7, 8, 9]);
        assert_eq!(
            frame.voxels,
            [
                voxel([8, 12, 16], 5, 70),
                voxel([11, 13, 18], 6, 71),
                voxel([0, 0, 0], 9, 33),
                voxel([1, 1, 3], 9, 33),
                voxel([3, 3, 3], 9, 33),
                voxel([4, 4, 5], 101, 204),
                voxel([4, 4, 6], 102, 205),
                voxel([4, 4, 7], 103, 206),
            ]
        );
    }

    #[test]
    fn damaged_files_are_refused() {
        let ok = file(&[vec![0x01, 0, 0, 0, 0, 1, 0, 2]]);
        assert!(ModelFile::parse("a", ok.clone()).is_ok());
        assert!(ModelFile::parse("a", Vec::new()).is_err());
        assert!(ModelFile::parse("a", ok[..ok.len() - 30].to_vec()).is_err());
        let mut other = ok.clone();
        other[3] = 2;
        assert!(ModelFile::parse("a", other).is_err());
        // A block cut short, a packing of 3, and an unknown table.
        for bad in [
            vec![0x02, 0, 0, 0, 0],
            vec![0xC1, 0, 0, 0, 0, 1, 0, 2],
            vec![0x01, 0, 0, 0, 0, 1, 1, 2],
        ] {
            let m = ModelFile::parse("a", file(&[bad])).unwrap();
            assert!(m.frame(0).is_err());
        }
    }

    #[test]
    fn a_design_shows_its_familys_ship() {
        assert_eq!(ships_file(0, true), "hum_all50.vsx");
        assert_eq!(ships_file(3, false), "cyb_all25.vsx");
        assert_eq!(ships_file(19, true), "hum_all50.vsx");
        assert_eq!(battle_files(7).0, "sau_all25.vsx");
        assert_eq!(battle_files(19).0, "neworions25.vsx");
        assert_eq!(ship_object(0), "shp01");
        assert_eq!(ship_object(1), "shp01");
        assert_eq!(ship_object(5), "shp03");
        assert_eq!(ship_object(13), "shp07");
        assert_eq!(ship_object(40), "shp07");
    }
}
