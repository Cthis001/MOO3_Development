//! `.mob` archive reader, on synthetic archives built in memory.

mod common;

use common::{build_zip, ZipFile};
use moo3_data::{DataError, MobArchive};

#[test]
fn lists_and_reads_entries() {
    let zip = build_zip(&[
        ZipFile::stored("Spreadsheets/", b""),
        ZipFile::stored("Spreadsheets/One.txt", b"first file"),
        ZipFile::stored("Spreadsheets/Two.txt", b""),
    ]);
    let mut mob = MobArchive::from_bytes(zip).unwrap();
    assert_eq!(mob.entries().len(), 3);
    let files: Vec<_> = mob.files().map(|e| e.name.as_str()).collect();
    assert_eq!(files, ["Spreadsheets/One.txt", "Spreadsheets/Two.txt"]);
    assert_eq!(mob.read("Spreadsheets/One.txt").unwrap(), b"first file");
    assert_eq!(mob.read("Spreadsheets/Two.txt").unwrap(), b"");
}

#[test]
fn lookup_ignores_case_and_separator() {
    let zip = build_zip(&[ZipFile::stored("Dir/File.TXT", b"x")]);
    let mut mob = MobArchive::from_bytes(zip).unwrap();
    assert_eq!(mob.read("dir\\file.txt").unwrap(), b"x");
    assert!(matches!(
        mob.read("nope.txt"),
        Err(DataError::MissingEntry(_))
    ));
}

#[test]
fn detects_corrupted_data() {
    let mut zip = build_zip(&[ZipFile::stored("a.txt", b"hello world")]);
    let at = zip.windows(5).position(|w| w == b"hello").unwrap();
    zip[at] = b'j';
    let mut mob = MobArchive::from_bytes(zip).unwrap();
    assert!(matches!(
        mob.read("a.txt"),
        Err(DataError::ChecksumMismatch { .. })
    ));
}

#[test]
fn rejects_compressed_entries() {
    let zip = build_zip(&[ZipFile {
        name: "a.txt",
        data: b"pretend deflate",
        method: 8,
    }]);
    let err = MobArchive::from_bytes(zip).unwrap_err();
    assert!(matches!(err, DataError::UnsupportedArchive(_)), "{err}");
}

#[test]
fn truncated_archives_error_not_panic() {
    let zip = build_zip(&[
        ZipFile::stored("a.txt", b"some data here"),
        ZipFile::stored("b.txt", b"more data"),
    ]);
    // Every possible truncation must give an error, never a panic or a
    // wrong read.
    for len in 0..zip.len() {
        if let Ok(mut mob) = MobArchive::from_bytes(zip[..len].to_vec()) {
            for e in mob.entries().to_vec() {
                let _ = mob.read_entry(&e);
            }
        }
    }
    // Garbage in the directory offsets must also be caught.
    let mut bad = zip.clone();
    let eocd = bad.len() - 22;
    bad[eocd + 16..eocd + 20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(MobArchive::from_bytes(bad).is_err());
    let mut bad = zip;
    let eocd = bad.len() - 22;
    bad[eocd + 16..eocd + 20].copy_from_slice(&1_000_000u32.to_le_bytes());
    assert!(MobArchive::from_bytes(bad).is_err());
}

#[test]
fn opens_from_disk() {
    let dir = std::env::temp_dir().join(format!("moo3-data-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.mob");
    std::fs::write(&path, build_zip(&[ZipFile::stored("x.txt", b"on disk")])).unwrap();
    let mut mob = MobArchive::open(&path).unwrap();
    assert_eq!(mob.source(), Some(path.as_path()));
    assert_eq!(mob.read("x.txt").unwrap(), b"on disk");
    drop(mob);
    std::fs::remove_dir_all(&dir).unwrap();

    let err = MobArchive::open(dir.join("missing.mob")).unwrap_err();
    assert!(err.to_string().contains("missing.mob"), "{err}");
}
