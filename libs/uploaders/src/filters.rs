//! Uploader filters: an extension to destination table.
//!
//! Original: `UploaderFilter.cs`, `WorkerTask.CheckUploadFilters`. Ported from: `$TS uploaders/filters.ts`.

use crate::file_types::raw_extension;
use crate::registry::{UploaderMeta, resolve_filter_destination};

/// One stored filter: the extensions it takes and the destination it names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploaderFilter {
    /// The destination's enum name (`Uploader` in the settings).
    pub uploader: String,
    /// The listed extensions (with or without dots).
    pub extensions: Vec<String>,
}

/// Original: `IsValidFilter`: the file's extension is in the filter's list (dots and case ignored).
pub fn is_valid_filter(filter: &UploaderFilter, file_name: &str) -> bool {
    let extension = raw_extension(file_name);
    // A file without extension matches nothing
    if extension.is_empty() {
        return false;
    }
    // Listed extensions lose their leading dots (".png" and "png" are the same)
    filter
        .extensions
        .iter()
        .any(|listed| listed.trim_start_matches('.').to_lowercase() == extension.to_lowercase())
}

/// Original: `SetExtensions`: comma separated text to a list; blanks are dropped.
pub fn parse_filter_extensions(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Original: `GetExtensions`.
pub fn format_filter_extensions(filter: &UploaderFilter) -> String {
    filter.extensions.join(", ")
}

/// The destination the first matching filter names, if any (Original: `CheckUploadFilters`).
pub fn match_uploader_filter<'a>(
    filters: &'a [UploaderFilter],
    file_name: &str,
) -> Option<(&'a UploaderFilter, &'static UploaderMeta)> {
    // The first filter that matches the extension and names a known destination wins
    for filter in filters {
        // A filter for other extensions is skipped
        if !is_valid_filter(filter, file_name) {
            continue;
        }
        // Only a filter that names a known destination applies
        if let Some(destination) = resolve_filter_destination(Some(&filter.uploader)) {
            return Some((filter, destination));
        }
    }
    None
}
