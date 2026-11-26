//! Plain zip read/write with the safety limits (Original: `HelpersLib/Zip/*`).
//!
//! Ported from `$TS packages/core/src/formats/zip/zip.ts`; entry count, symlink and real-size checks are additions
//! of the hardening in the card (a zip bomb can lie about its declared sizes).

use std::io::{Cursor, Read, Write};

use zip::CompressionMethod;
use zip::ZipArchive;
use zip::write::SimpleFileOptions;

use crate::error::ZipError;

/// One archive entry: a forward-slash relative name and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipEntry {
    /// Forward-slash relative path inside the archive.
    pub name: String,
    /// The uncompressed bytes.
    pub data: Vec<u8>,
}

/// Total uncompressed size cap in bytes (original: 1 GB).
pub const DEFAULT_MAX_ZIP_BYTES: u64 = 1024 * 1024 * 1024;

/// Most entries an archive may list; more is refused before anything is inflated.
pub const MAX_ENTRY_COUNT: usize = 10_000;

/// Deflate level of written archives (the usual speed/size balance).
const DEFLATE_LEVEL: i64 = 6;

/// Mask of the file-type bits inside an entry's unix mode.
const UNIX_TYPE_MASK: u32 = 0o170_000;

/// File-type bits of a symbolic link.
const UNIX_SYMLINK: u32 = 0o120_000;

/// Options of [`read_zip`].
#[derive(Clone, Debug)]
pub struct ReadZipOptions {
    /// Only entries with one of these extensions (lower-case, no dot) are returned; the rest are skipped unread.
    pub extensions: Option<Vec<String>>,
    /// Total uncompressed size cap in bytes; exceeding it fails before anything is returned.
    pub max_total_bytes: u64,
}

impl Default for ReadZipOptions {
    fn default() -> Self {
        Self {
            extensions: None,
            max_total_bytes: DEFAULT_MAX_ZIP_BYTES,
        }
    }
}

/// A listed archive member: its index, raw name and declared uncompressed size.
pub(crate) struct Listing {
    /// Position in the central directory.
    pub(crate) index: usize,
    /// The name exactly as stored.
    pub(crate) name: String,
    /// The declared uncompressed size.
    pub(crate) size: u64,
    /// Folder entries carry no data.
    pub(crate) is_dir: bool,
}

/// An open archive over borrowed bytes.
pub(crate) type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// Opens the archive and refuses it when it lists too many entries.
pub(crate) fn open(bytes: &[u8]) -> Result<Archive<'_>, ZipError> {
    // Anything the zip reader cannot parse means the bytes are not a zip
    let archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ZipError::NotAZip)?;
    // Entry-count guard: refuse before any entry is touched
    if archive.len() > MAX_ENTRY_COUNT {
        return Err(ZipError::TooManyEntries {
            limit: MAX_ENTRY_COUNT,
        });
    }
    Ok(archive)
}

/// Lists every entry without inflating, refusing the whole archive when one is a symlink.
pub(crate) fn list(archive: &mut Archive<'_>) -> Result<Vec<Listing>, ZipError> {
    let mut out = Vec::with_capacity(archive.len());
    // Walk the central directory by index
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(|_| ZipError::NotAZip)?;
        // A name that cannot be decoded makes the archive unusable
        let name = file.name().map_err(|_| ZipError::NotAZip)?.into_owned();
        // Symlinks are never extracted: the unix mode says the data is a link target, not file content
        if file
            .unix_mode()
            .is_some_and(|mode| mode & UNIX_TYPE_MASK == UNIX_SYMLINK)
        {
            // The mode says the data is a link target, so the archive is refused
            return Err(ZipError::Symlink { name });
        }
        out.push(Listing {
            index,
            is_dir: file.is_dir() || name.ends_with('/'),
            size: file.size(),
            name,
        });
    }
    Ok(out)
}

/// Inflates one entry, never producing more than `budget` bytes (the declared size can lie).
pub(crate) fn inflate(
    archive: &mut Archive<'_>,
    index: usize,
    budget: u64,
    limit: u64,
) -> Result<Vec<u8>, ZipError> {
    let file = archive.by_index(index).map_err(|_| ZipError::NotAZip)?;
    let mut data = Vec::new();
    // Read one byte past the budget so an over-budget stream is detected without unbounded allocation
    let read = file
        .take(budget.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(|_| ZipError::NotAZip)?;
    // More real bytes than the budget allows: the archive lied about its size
    if u64::try_from(read).map_or(true, |n| n > budget) {
        return Err(ZipError::TooLarge { limit });
    }
    Ok(data)
}

/// Writes the entries as a deflate zip; a later entry with the same name replaces the earlier one.
pub fn write_zip(entries: &[ZipEntry]) -> Result<Vec<u8>, ZipError> {
    // 1. Same-name entries collapse to one: first position, last data (like keys of a JS object)
    let mut unique: Vec<&ZipEntry> = Vec::with_capacity(entries.len());
    // One entry per unique name
    for entry in entries {
        // A repeated name takes the slot of the earlier entry
        if let Some(slot) = unique.iter_mut().find(|e| e.name == entry.name) {
            *slot = entry;
        } else {
            unique.push(entry);
        }
    }
    // 2. The archive must stay readable by this library
    if unique.len() > MAX_ENTRY_COUNT {
        return Err(ZipError::Write(format!("more than {MAX_ENTRY_COUNT} entries")));
    }
    // 3. Deflate every entry at level 6
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(DEFLATE_LEVEL));
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // Write the entries in order
    for entry in unique {
        writer
            .start_file(entry.name.as_str(), options)
            .map_err(|e| ZipError::Write(e.to_string()))?;
        writer
            .write_all(&entry.data)
            .map_err(|e| ZipError::Write(e.to_string()))?;
    }
    writer
        .finish()
        .map(Cursor::into_inner)
        .map_err(|e| ZipError::Write(e.to_string()))
}

/// Rejects names that would escape the target folder (zip-slip) or are absolute.
pub fn is_safe_zip_path(name: &str) -> bool {
    // A NUL byte truncates the name in C APIs, so it never counts as safe
    if name.contains('\0') {
        return false;
    }
    // Backslashes count as separators, as on Windows
    let normalized = name.replace('\\', "/");
    // Absolute paths and drive letters (`C:`) leave the target folder
    let mut chars = normalized.chars();
    let drive_letter = matches!(
        (chars.next(), chars.next()),
        (Some(first), Some(':')) if first.is_ascii_alphabetic()
    );
    // Absolute paths and drive letters are unsafe
    if normalized.starts_with('/') || drive_letter {
        // The path would leave the target folder
        return false;
    }
    // Any `..` segment can climb out of the folder
    !normalized.split('/').any(|segment| segment == "..")
}

/// Lower-case extension of a name without the dot (empty when there is none).
fn extension_of(name: &str) -> String {
    // The text after the last dot, as the original compared extensions
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

/// Reads the safe entries of an archive.
///
/// Folder entries, unsafe paths and entries with other extensions are skipped without inflating; symlinks, too many
/// entries and a total above the cap fail the whole read.
pub fn read_zip(bytes: &[u8], options: &ReadZipOptions) -> Result<Vec<ZipEntry>, ZipError> {
    // 1. Normalise the extension filter: lower-case, no leading dot
    let extensions: Option<Vec<String>> = options.extensions.as_ref().map(|list| {
        list.iter()
            .map(|e| e.to_lowercase().trim_start_matches('.').to_owned())
            .collect()
    });
    // 2. Open and list without inflating
    let mut archive = open(bytes)?;
    let listing = list(&mut archive)?;
    // 3. Select entries before inflating and cap the declared total (zip bomb)
    let mut selected = Vec::new();
    let mut declared: u64 = 0;
    // Examine each listed entry
    for item in listing {
        // Folders carry no data and unsafe paths are skipped
        if item.is_dir || !is_safe_zip_path(&item.name) {
            continue;
        }
        // Skip entries with other extensions
        if let Some(wanted) = &extensions
            && !wanted.contains(&extension_of(&item.name))
        {
            continue;
        }
        declared = declared.saturating_add(item.size);
        // Zip-bomb guard: the sum of declared uncompressed sizes is capped
        if declared > options.max_total_bytes {
            return Err(ZipError::TooLarge {
                limit: options.max_total_bytes,
            });
        }
        selected.push(item);
    }
    // 4. Inflate with a running budget so a lying header cannot exceed the cap either
    let mut remaining = options.max_total_bytes;
    let mut out: Vec<ZipEntry> = Vec::with_capacity(selected.len());
    // Inflate each selected entry
    for item in selected {
        let data = inflate(&mut archive, item.index, remaining, options.max_total_bytes)?;
        remaining = remaining.saturating_sub(u64::try_from(data.len()).unwrap_or(u64::MAX));
        // A later entry with the same name replaces the earlier one
        if let Some(slot) = out.iter_mut().find(|e| e.name == item.name) {
            slot.data = data;
        } else {
            out.push(ZipEntry {
                name: item.name,
                data,
            });
        }
    }
    Ok(out)
}
