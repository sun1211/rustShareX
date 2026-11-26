//! `.sxie` image effect packages (Original: `ImageEffectPackager`, `ImageEffectPathHelpers`).
//!
//! Ported from `$TS packages/core/src/formats/sxie/`. Reading is stricter than the original, which skipped bad
//! entries: anything unsafe or not an image rejects the whole package and nothing is returned.

use crate::error::{SxieError, SxieErrorCode, ZipError};
use crate::zip_io::{self, ZipEntry};

/// Original: `FileHelpers.ImageFileExtensions`.
pub const IMAGE_FILE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "ico"];

/// Name of the configuration entry (written first).
pub const SXIE_CONFIG_NAME: &str = "Config.json";

/// Original: the extraction cap passed to `ZipManager.Extract`.
pub const SXIE_MAX_TOTAL_BYTES: u64 = 100_000_000;

/// An image asset of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SxieAsset {
    /// Path inside the package, forward slashes (e.g. `Assets/logo.png`).
    pub name: String,
    /// The asset bytes.
    pub data: Vec<u8>,
}

/// A validated package.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SxiePackage {
    /// The text of `Config.json`, without a byte order mark.
    pub config_json: String,
    /// The image assets.
    pub assets: Vec<SxieAsset>,
}

/// Original: `FileHelpers.IsImageFile`, by extension and case-insensitive.
pub fn is_image_file_name(name: &str) -> bool {
    // No dot, or a name that ends with the dot, has no extension
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    // Compare the lower-cased extension with the image list
    let ext = ext.to_lowercase();
    IMAGE_FILE_EXTENSIONS.contains(&ext.as_str())
}

/// Original: `IsRemoteOrDevicePath`: UNC (`\\server`, `//server`), device (`\\.\`, `\\?\`) and empty paths.
pub fn is_remote_or_device_path(path: &str) -> bool {
    let trimmed = path.trim();
    // Empty or whitespace-only paths are never valid
    if trimmed.is_empty() {
        return true;
    }
    trimmed.starts_with("\\\\") || trimmed.starts_with("//")
}

/// True for a Windows drive prefix such as `C:`.
fn has_drive_letter(path: &str) -> bool {
    let mut chars = path.chars();
    matches!((chars.next(), chars.next()), (Some(c), Some(':')) if c.is_ascii_alphabetic())
}

/// A relative entry name: forward or back slashes, no `..`, no drive letter, no UNC/device prefix, no NUL.
pub fn is_safe_package_entry_name(name: &str) -> bool {
    // Empty names and names with a NUL byte are rejected outright
    if name.is_empty() || name.contains('\0') {
        return false;
    }
    let normalized = name.replace('\\', "/");
    // Absolute paths, UNC/device prefixes and drive letters leave the extraction folder
    if normalized.starts_with('/') || is_remote_or_device_path(name) || has_drive_letter(&normalized) {
        return false;
    }
    !normalized.split('/').any(|segment| segment == "..")
}

/// Splits on both separators, drops empty and `.` segments and resolves `..`; `None` when `..` climbs above the start.
fn normalize_segments(path: &str) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    // Walk the segments, resolving . and ..
    for segment in path.replace('\\', "/").split('/') {
        // Empty segments and "." change nothing
        if segment.is_empty() || segment == "." {
            continue;
        }
        // ".." removes the previous segment; with none left the path escapes
        if segment == ".." {
            out.pop()?;
            continue;
        }
        out.push(segment.to_lowercase());
    }
    Some(out)
}

/// True for `C:\` / `C:/` prefixes and for paths starting with `/`.
fn is_rooted(path: &str) -> bool {
    let mut chars = path.chars();
    let drive = matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(c), Some(':'), Some('\\' | '/')) if c.is_ascii_alphabetic()
    );
    drive || path.starts_with('/')
}

/// Original: `IsPathInFolder`: `path` equals `folder` or lies below it, compared case-insensitively.
///
/// Both must be absolute non-UNC paths; relative paths and remote/device paths are not inside anything.
pub fn is_path_in_folder(path: &str, folder: &str) -> bool {
    // Remote and device paths are never allowed
    if is_remote_or_device_path(path) || is_remote_or_device_path(folder) {
        return false;
    }
    // Only absolute paths can be compared reliably
    if !is_rooted(path) || !is_rooted(folder) {
        return false;
    }
    // A path that climbs above its root is invalid
    let (Some(path_parts), Some(folder_parts)) = (normalize_segments(path), normalize_segments(folder))
    else {
        return false;
    };
    // The folder's segments must be a prefix of the path's
    path_parts.starts_with(&folder_parts)
}

/// Maps a zip-level failure to the package code (a symlink or too many entries also make it "not a package").
fn map_zip_error(error: ZipError) -> SxieError {
    // Every low-level failure of this library has a package-level meaning
    match error {
        ZipError::TooLarge { .. } => SxieError::new(SxieErrorCode::TooLarge),
        ZipError::NotAZip | ZipError::TooManyEntries { .. } | ZipError::Symlink { .. } => {
            SxieError::new(SxieErrorCode::NotAZip)
        }
        ZipError::Write(_) => SxieError::new(SxieErrorCode::WriteFailed),
    }
}

/// Reads and validates a package; unsafe or oversize content is rejected before anything is inflated.
pub fn read_sxie(bytes: &[u8], max_total_bytes: u64) -> Result<SxiePackage, SxieError> {
    // 1. Pass one lists entries without inflating them
    let mut archive = zip_io::open(bytes).map_err(map_zip_error)?;
    let listing = zip_io::list(&mut archive).map_err(map_zip_error)?;
    // 2. Validate every file entry; folder entries carry nothing
    let mut total: u64 = 0;
    let mut config_index: Option<usize> = None;
    let mut files = Vec::new();
    // Check each file entry in archive order
    for item in listing.into_iter().filter(|item| !item.is_dir) {
        // Paths that leave the extraction folder reject the package
        if !is_safe_package_entry_name(&item.name) {
            return Err(SxieError::with_entry(SxieErrorCode::UnsafePath, &item.name));
        }
        total = total.saturating_add(item.size);
        // The sum of the uncompressed sizes is capped (zip bomb)
        if total > max_total_bytes {
            return Err(SxieError::new(SxieErrorCode::TooLarge));
        }
        // The first root-level Config.json (case-insensitive) is the configuration
        if config_index.is_none() && item.name.eq_ignore_ascii_case(SXIE_CONFIG_NAME) {
            config_index = Some(item.index);
            files.push(item);
            continue;
        }
        // Everything else must be an image
        if !is_image_file_name(&item.name) {
            return Err(SxieError::with_entry(SxieErrorCode::NonImageAsset, &item.name));
        }
        files.push(item);
    }
    // A package without a configuration is useless
    let Some(config_index) = config_index else {
        return Err(SxieError::new(SxieErrorCode::NoConfig));
    };
    // 3. Pass two inflates the accepted entries under a running budget
    let mut remaining = max_total_bytes;
    let mut package = SxiePackage::default();
    // Inflate the config and every asset
    for item in files {
        let data =
            zip_io::inflate(&mut archive, item.index, remaining, max_total_bytes).map_err(map_zip_error)?;
        remaining = remaining.saturating_sub(u64::try_from(data.len()).unwrap_or(u64::MAX));
        // The configuration is decoded strictly: invalid UTF-8 rejects the package
        if item.index == config_index {
            let text = String::from_utf8(data).map_err(|_| SxieError::new(SxieErrorCode::InvalidConfig))?;
            // A UTF-8 byte order mark is not part of the JSON text
            package.config_json = text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned();
        } else {
            package.assets.push(SxieAsset {
                name: item.name.replace('\\', "/"),
                data,
            });
        }
    }
    Ok(package)
}

/// Writes a package: `Config.json` first, then the image assets under their forward-slash names.
///
/// Original: `Package`. Non-image or unsafe assets are rejected.
pub fn write_sxie(package: &SxiePackage) -> Result<Vec<u8>, SxieError> {
    let mut entries = vec![ZipEntry {
        name: SXIE_CONFIG_NAME.to_owned(),
        data: package.config_json.clone().into_bytes(),
    }];
    // Add each asset after checking its name
    for asset in &package.assets {
        // The package format only carries safe relative image paths
        if !is_safe_package_entry_name(&asset.name) {
            // An unsafe name rejects the whole package
            return Err(SxieError::with_entry(SxieErrorCode::UnsafePath, &asset.name));
        }
        // Only image assets are allowed next to the config
        if !is_image_file_name(&asset.name) {
            // A non-image asset rejects the whole package
            return Err(SxieError::with_entry(SxieErrorCode::NonImageAsset, &asset.name));
        }
        entries.push(ZipEntry {
            name: asset.name.replace('\\', "/"),
            data: asset.data.clone(),
        });
    }
    zip_io::write_zip(&entries).map_err(map_zip_error)
}
