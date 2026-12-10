//! Error type for everything in this crate.

use std::fmt;
use std::io;
use std::path::PathBuf;

pub type Result<T, E = DataError> = std::result::Result<T, E>;

#[derive(Debug)]
pub enum DataError {
    /// An I/O error, with the file it happened on when known.
    Io {
        path: Option<PathBuf>,
        source: io::Error,
    },
    /// The archive is not a ZIP file or is damaged.
    BadArchive(String),
    /// The archive uses a ZIP feature the original game never used
    /// (compression, encryption, ZIP64).
    UnsupportedArchive(String),
    /// A file was asked for that the archive does not contain.
    MissingEntry(String),
    /// A stored file's checksum does not match its contents.
    ChecksumMismatch {
        name: String,
        expected: u32,
        actual: u32,
    },
    /// A spreadsheet file is malformed.
    Sheet {
        file: String,
        line: usize,
        message: String,
    },
    /// A table that a typed view needs is missing or has unexpected content.
    Rules { file: String, message: String },
    /// A text file cannot be decoded.
    Text { file: String, message: String },
    /// A binary data file is malformed; `offset` is where reading stopped.
    Binary {
        file: String,
        offset: usize,
        message: String,
    },
}

impl DataError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            path: Some(path.into()),
            source,
        }
    }

    pub(crate) fn rules(file: &str, message: impl Into<String>) -> Self {
        Self::Rules {
            file: file.to_owned(),
            message: message.into(),
        }
    }
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                path: Some(p),
                source,
            } => write!(f, "{}: {source}", p.display()),
            Self::Io { path: None, source } => write!(f, "{source}"),
            Self::BadArchive(m) => write!(f, "bad archive: {m}"),
            Self::UnsupportedArchive(m) => write!(f, "unsupported archive: {m}"),
            Self::MissingEntry(n) => write!(f, "archive has no file named {n:?}"),
            Self::ChecksumMismatch {
                name,
                expected,
                actual,
            } => write!(
                f,
                "{name}: CRC-32 mismatch (expected {expected:08x}, got {actual:08x})"
            ),
            Self::Sheet {
                file,
                line,
                message,
            } => write!(f, "{file}, line {line}: {message}"),
            Self::Rules { file, message } | Self::Text { file, message } => {
                write!(f, "{file}: {message}")
            }
            Self::Binary {
                file,
                offset,
                message,
            } => write!(f, "{file}, offset 0x{offset:x}: {message}"),
        }
    }
}

impl std::error::Error for DataError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<io::Error> for DataError {
    fn from(source: io::Error) -> Self {
        Self::Io { path: None, source }
    }
}
