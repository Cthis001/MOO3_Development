//! Reader for `.mob` archives.
//!
//! Every `.mob` file in the original game is an ordinary ZIP archive whose
//! entries are all *stored* (no compression). This reader handles exactly
//! that subset and rejects anything else with a clear error rather than
//! guessing: compressed, encrypted, multi-disk and ZIP64 archives.
//!
//! Every offset and length read from the file is bounds-checked against the
//! real file size before use, and every entry's CRC-32 is verified, so a
//! damaged archive gives an error instead of garbage data.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::error::{DataError, Result};
use crate::text::decode_cp1252;

const EOCD_SIG: u32 = 0x0605_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const LOCAL_SIG: u32 = 0x0403_4b50;
const EOCD_LEN: u64 = 22;
const CENTRAL_LEN: usize = 46;
const LOCAL_LEN: u64 = 30;
/// The EOCD record may be followed by a comment of up to 65535 bytes.
const MAX_EOCD_SEARCH: u64 = EOCD_LEN + 0xFFFF;

const METHOD_STORED: u16 = 0;
const FLAG_ENCRYPTED: u16 = 1 << 0;
const FLAG_UTF8: u16 = 1 << 11;

/// One file (or directory) inside an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobEntry {
    /// Path inside the archive, with `/` separators, as stored.
    pub name: String,
    /// Size in bytes.
    pub size: u32,
    pub crc32: u32,
    pub is_dir: bool,
    local_header_offset: u32,
}

/// An open `.mob` archive.
///
/// Generic over the reader so it can work on a file (see [`MobArchive::open`])
/// or bytes already in memory (see [`MobArchive::from_bytes`]).
#[derive(Debug)]
pub struct MobArchive<R> {
    reader: R,
    len: u64,
    entries: Vec<MobEntry>,
    /// Lower-cased name -> index into `entries`.
    index: BTreeMap<String, usize>,
    source: Option<PathBuf>,
}

impl MobArchive<BufReader<File>> {
    /// Open an archive on disk. Only reads the directory; file contents are
    /// read on demand.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = File::open(path).map_err(|e| DataError::io(path, e))?;
        let mut archive = Self::new(BufReader::new(file)).map_err(|e| match e {
            DataError::Io { path: None, source } => DataError::io(path, source),
            other => other,
        })?;
        archive.source = Some(path.to_path_buf());
        Ok(archive)
    }
}

impl MobArchive<Cursor<Vec<u8>>> {
    /// Read an archive that is already in memory.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        Self::new(Cursor::new(bytes))
    }
}

impl<R: Read + Seek> MobArchive<R> {
    /// Read the archive directory from any seekable reader.
    pub fn new(mut reader: R) -> Result<Self> {
        let len = reader.seek(SeekFrom::End(0))?;
        let (cd_offset, cd_size, count) = find_central_directory(&mut reader, len)?;

        let cd_bytes = read_exact_at(&mut reader, len, cd_offset, cd_size)?;
        let mut entries = Vec::with_capacity(usize::from(count));
        let mut pos = 0usize;
        for i in 0..count {
            let entry = parse_central_entry(&cd_bytes, &mut pos).ok_or_else(|| {
                DataError::BadArchive(format!(
                    "central directory entry {i} is truncated or damaged"
                ))
            })??;
            entries.push(entry);
        }

        let mut index = BTreeMap::new();
        for (i, e) in entries.iter().enumerate() {
            // First entry wins if a name repeats, which is what most ZIP
            // tools do. The shipped archives have no repeats.
            index.entry(normalize(&e.name)).or_insert(i);
        }

        Ok(Self {
            reader,
            len,
            entries,
            index,
            source: None,
        })
    }

    /// Path the archive was opened from, if it came from disk.
    pub fn source(&self) -> Option<&Path> {
        self.source.as_deref()
    }

    /// All entries in the order they appear in the archive.
    pub fn entries(&self) -> &[MobEntry] {
        &self.entries
    }

    /// Entries that are files (not directories).
    pub fn files(&self) -> impl Iterator<Item = &MobEntry> {
        self.entries.iter().filter(|e| !e.is_dir)
    }

    /// Find an entry by path. Matching ignores ASCII case and accepts `\`
    /// or `/` as the separator, since the game itself ran on case-insensitive
    /// file systems.
    pub fn entry(&self, name: &str) -> Option<&MobEntry> {
        self.index.get(&normalize(name)).map(|&i| &self.entries[i])
    }

    /// Read one file's contents, verifying its checksum.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let entry = self
            .entry(name)
            .cloned()
            .ok_or_else(|| DataError::MissingEntry(name.to_owned()))?;
        self.read_entry(&entry)
    }

    /// Read the contents of an entry returned by [`entries`](Self::entries).
    pub fn read_entry(&mut self, entry: &MobEntry) -> Result<Vec<u8>> {
        if entry.is_dir {
            return Ok(Vec::new());
        }
        let offset = u64::from(entry.local_header_offset);
        let header = read_exact_at(&mut self.reader, self.len, offset, LOCAL_LEN)?;
        if le_u32(&header, 0) != Some(LOCAL_SIG) {
            return Err(DataError::BadArchive(format!(
                "{}: local header signature missing",
                entry.name
            )));
        }
        let name_len = u64::from(le_u16(&header, 26).unwrap_or(0));
        let extra_len = u64::from(le_u16(&header, 28).unwrap_or(0));
        let data_start = offset + LOCAL_LEN + name_len + extra_len;
        let data = read_exact_at(
            &mut self.reader,
            self.len,
            data_start,
            u64::from(entry.size),
        )?;

        let actual = crc32(&data);
        if actual != entry.crc32 {
            return Err(DataError::ChecksumMismatch {
                name: entry.name.clone(),
                expected: entry.crc32,
                actual,
            });
        }
        Ok(data)
    }
}

/// Lower-case and use `/` separators, for name lookup.
fn normalize(name: &str) -> String {
    name.replace('\\', "/").to_ascii_lowercase()
}

/// Locate and parse the end-of-central-directory record.
/// Returns (central directory offset, size, entry count).
fn find_central_directory<R: Read + Seek>(reader: &mut R, len: u64) -> Result<(u64, u64, u16)> {
    if len < EOCD_LEN {
        return Err(DataError::BadArchive("file too small to be a ZIP".into()));
    }
    let tail_len = len.min(MAX_EOCD_SEARCH);
    let tail = read_exact_at(reader, len, len - tail_len, tail_len)?;
    let sig = EOCD_SIG.to_le_bytes();
    let at = (0..=tail.len() - EOCD_LEN as usize)
        .rev()
        .find(|&i| tail[i..i + 4] == sig)
        .ok_or_else(|| DataError::BadArchive("no end-of-central-directory record".into()))?;
    let eocd = &tail[at..];
    let field16 = |o| le_u16(eocd, o).unwrap_or(0);
    let field32 = |o| le_u32(eocd, o).unwrap_or(0);

    let (disk, cd_disk) = (field16(4), field16(6));
    let (on_disk, total) = (field16(8), field16(10));
    let (cd_size, cd_offset) = (field32(12), field32(16));
    if disk != 0 || cd_disk != 0 || on_disk != total {
        return Err(DataError::UnsupportedArchive("multi-disk ZIP".into()));
    }
    if total == 0xFFFF || cd_size == u32::MAX || cd_offset == u32::MAX {
        return Err(DataError::UnsupportedArchive("ZIP64".into()));
    }
    Ok((u64::from(cd_offset), u64::from(cd_size), total))
}

/// Parse one central directory record at `*pos`, advancing it.
/// Outer `None` means the bytes ran out; inner `Err` is a semantic problem.
fn parse_central_entry(cd: &[u8], pos: &mut usize) -> Option<Result<MobEntry>> {
    let p = *pos;
    if le_u32(cd, p)? != CENTRAL_SIG {
        return None;
    }
    let flags = le_u16(cd, p + 8)?;
    let method = le_u16(cd, p + 10)?;
    let crc32 = le_u32(cd, p + 16)?;
    let compressed = le_u32(cd, p + 20)?;
    let size = le_u32(cd, p + 24)?;
    let name_len = usize::from(le_u16(cd, p + 28)?);
    let extra_len = usize::from(le_u16(cd, p + 30)?);
    let comment_len = usize::from(le_u16(cd, p + 32)?);
    let local_header_offset = le_u32(cd, p + 42)?;
    let name_start = p + CENTRAL_LEN;
    let raw_name = cd.get(name_start..name_start + name_len)?;
    *pos = name_start + name_len + extra_len + comment_len;
    if *pos > cd.len() {
        return None;
    }

    // Names without the UTF-8 flag are in the writer's code page; for these
    // Windows-made archives that is Windows-1252.
    let name = if flags & FLAG_UTF8 != 0 {
        String::from_utf8_lossy(raw_name).into_owned()
    } else {
        decode_cp1252(raw_name)
    };

    let check = || -> Result<()> {
        if flags & FLAG_ENCRYPTED != 0 {
            return Err(DataError::UnsupportedArchive(format!("{name}: encrypted")));
        }
        if method != METHOD_STORED {
            return Err(DataError::UnsupportedArchive(format!(
                "{name}: compression method {method} (only stored entries are supported)"
            )));
        }
        if compressed != size {
            return Err(DataError::BadArchive(format!(
                "{name}: stored entry with different packed and unpacked sizes"
            )));
        }
        if compressed == u32::MAX || local_header_offset == u32::MAX {
            return Err(DataError::UnsupportedArchive(format!("{name}: ZIP64")));
        }
        Ok(())
    };
    if let Err(e) = check() {
        return Some(Err(e));
    }

    Some(Ok(MobEntry {
        is_dir: name.ends_with('/') || name.ends_with('\\'),
        name,
        size,
        crc32,
        local_header_offset,
    }))
}

/// Read exactly `len` bytes at `offset`, after checking the range lies
/// within the file. Never allocates more than the file could hold.
fn read_exact_at<R: Read + Seek>(
    reader: &mut R,
    file_len: u64,
    offset: u64,
    len: u64,
) -> Result<Vec<u8>> {
    if offset.checked_add(len).map_or(true, |end| end > file_len) {
        return Err(DataError::BadArchive(format!(
            "range {offset}+{len} runs past end of file ({file_len} bytes)"
        )));
    }
    let len = usize::try_from(len)
        .map_err(|_| DataError::BadArchive("entry too large for this platform".into()))?;
    reader.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0; len];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

fn le_u16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn le_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// CRC-32 (IEEE 802.3, as used by ZIP), bitwise with a table built at
/// compile time.
pub fn crc32(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                k += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };
    !data
        .iter()
        .fold(!0u32, |c, &b| TABLE[usize::from((c as u8) ^ b)] ^ (c >> 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_values() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn rejects_non_zip() {
        assert!(matches!(
            MobArchive::from_bytes(b"not a zip file at all, really".to_vec()),
            Err(DataError::BadArchive(_))
        ));
        assert!(matches!(
            MobArchive::from_bytes(Vec::new()),
            Err(DataError::BadArchive(_))
        ));
    }
}
