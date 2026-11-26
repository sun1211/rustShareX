//! Errors of the zip-safe library.

/// Why an archive could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ZipError {
    /// The bytes are not a readable zip archive.
    #[error("Not a valid zip archive")]
    NotAZip,
    /// The uncompressed total is above the cap (zip bomb guard).
    #[error("Archive is larger than {limit} bytes")]
    TooLarge {
        /// The cap that was exceeded, in bytes.
        limit: u64,
    },
    /// The archive lists more entries than allowed.
    #[error("Archive has more than {limit} entries")]
    TooManyEntries {
        /// The entry-count cap.
        limit: usize,
    },
    /// An entry is a symbolic link; links are never followed or extracted.
    #[error("Archive entry is a symbolic link: {name}")]
    Symlink {
        /// The entry name.
        name: String,
    },
    /// The archive could not be written (an entry name or size the format cannot hold).
    #[error("Could not write the archive: {0}")]
    Write(String),
}

/// The reason a `.sxie` package is rejected (Original: `ImageEffectPackager` validation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SxieErrorCode {
    /// The bytes are not a zip archive (or contain a symlink or too many entries).
    NotAZip,
    /// An entry path leaves the extraction folder.
    UnsafePath,
    /// The uncompressed total is above the cap.
    TooLarge,
    /// An entry other than `Config.json` is not an image.
    NonImageAsset,
    /// There is no root `Config.json`.
    NoConfig,
    /// `Config.json` is not UTF-8 text.
    InvalidConfig,
    /// The package could not be written.
    WriteFailed,
}

/// A rejected `.sxie` package: the code and, when one entry caused it, its name.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("Invalid image effect package: {code:?}{}", entry_suffix(.entry))]
pub struct SxieError {
    /// What is wrong.
    pub code: SxieErrorCode,
    /// The offending entry, when there is one.
    pub entry: Option<String>,
}

/// Formats the optional entry name as ` (name)`.
fn entry_suffix(entry: &Option<String>) -> String {
    // Show the entry only when the failure names one
    match entry {
        Some(name) => format!(" ({name})"),
        None => String::new(),
    }
}

impl SxieError {
    /// An error without an entry name.
    pub fn new(code: SxieErrorCode) -> Self {
        Self { code, entry: None }
    }

    /// An error caused by one entry.
    pub fn with_entry(code: SxieErrorCode, entry: &str) -> Self {
        Self {
            code,
            entry: Some(entry.to_owned()),
        }
    }
}
