//! The pure view model of the history windows: filter inputs, tag text, suggestions and the image history grid.
//!
//! Original: `HistoryForm`, `ImageHistoryWindow`. Ported from: `$TS packages/core/src/features/history/window-model.ts`.
//! Window placement and the local-time date text depend on the shell and the clock, so they are not here.

use std::collections::HashSet;

use crate::filter::HistoryFilter;
use crate::item::{HistoryItem, HistoryRecord, Tags};

/// The state of the filter inputs of a history window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryFilterState {
    /// Search box.
    pub search: String,
    /// Favorites only.
    pub favorites: bool,
    /// Advanced file name.
    pub file_name: String,
    /// Advanced URL.
    pub url: String,
    /// Type box ticked.
    pub type_on: bool,
    /// Type value.
    pub item_type: String,
    /// Host box ticked.
    pub host_on: bool,
    /// Host value.
    pub host: String,
    /// Date box ticked.
    pub date_on: bool,
    /// From date.
    pub from: String,
    /// To date.
    pub to: String,
}

/// `Some(text)` unless the text is empty.
fn some(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

/// `Some(text)` only when its box is ticked and it is not empty.
fn when(on: bool, text: &str) -> Option<String> {
    on.then(|| some(text)).flatten()
}

/// The filter the host runs: the search box is the file name (and tag) wildcard unless the advanced file name field is
/// used; each advanced filter counts only when its box is ticked and it has a value; a maximum of 0 is unlimited.
pub fn filter_from_state(state: &HistoryFilterState, max_item_count: Option<usize>) -> HistoryFilter {
    HistoryFilter {
        // The advanced file name wins over the search box
        filename: some(&state.file_name).or_else(|| some(&state.search)),
        url: some(&state.url),
        filter_favorites: state.favorites,
        filter_type: state.type_on && !state.item_type.is_empty(),
        item_type: when(state.type_on, &state.item_type),
        filter_host: state.host_on && !state.host.is_empty(),
        host: when(state.host_on, &state.host),
        // The date filter counts with its box; an empty end stays open
        filter_date: state.date_on,
        from_date: when(state.date_on, &state.from),
        to_date: when(state.date_on, &state.to),
        max_item_count: max_item_count.filter(|&m| m > 0),
        search_in_tags: None,
    }
}

/// The icon name of a row's data type (images, text, links and everything else).
pub fn history_type_icon(item_type: Option<&str>) -> &'static str {
    match item_type {
        Some("Image") => "image",
        Some("Text") => "file-text",
        Some("URL") => "link",
        _ => "file",
    }
}

/// `key=value` per line; a tag without a value (Favorite) is written as the bare key.
pub fn tags_to_text(tags: Option<&Tags>) -> String {
    let lines: Vec<String> = tags
        .map(|t| {
            t.iter()
                // A tag with a value is `key=value`; one without is the bare key
                .map(|(key, value)| match value.filter(|v| !v.is_empty()) {
                    Some(v) => format!("{key}={v}"),
                    None => key.to_owned(),
                })
                .collect()
        })
        .unwrap_or_default();
    lines.join("\n")
}

/// The inverse of [`tags_to_text`]: blank lines are skipped, a line without `=` is a tag without a value.
pub fn tags_from_text(text: &str) -> Tags {
    let mut tags = Tags::new();
    // One tag per non-blank line (CRLF and LF)
    for line in text.lines() {
        let trimmed = line.trim();
        // Blank lines carry no tag
        if trimmed.is_empty() {
            continue;
        }
        // Without "=" the whole line is the key; otherwise split at the first "="
        match trimmed.split_once('=') {
            Some((key, value)) => tags.insert(key.trim(), Some(value.trim().to_owned())),
            None => tags.insert(trimmed, None),
        }
    }
    tags
}

/// Auto-complete entries for the search box: file names and tag values that contain the typed text, without repeats,
/// in list order, at most `limit`.
pub fn search_suggestions(rows: &[HistoryRecord], text: &str, limit: usize) -> Vec<String> {
    let needle = text.trim().to_lowercase();
    // Nothing typed, nothing suggested; a limit of 0 allows nothing either
    if needle.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut seen: Vec<String> = Vec::new();
    // Names first, then tag values, row by row
    for row in rows {
        let tag_values = row.item.tags.iter().flat_map(Tags::iter).map(|(_, v)| v);
        // The name, then the tag values of this row
        for candidate in std::iter::once(row.item.file_name.as_deref()).chain(tag_values) {
            // A new, matching candidate is added once
            if let Some(c) = candidate.filter(|c| !c.is_empty() && c.to_lowercase().contains(&needle))
                && !seen.iter().any(|s| s == c)
            {
                seen.push(c.to_owned());
            }
            // The limit is checked after every candidate, like the original list
            if seen.len() >= limit {
                return seen;
            }
        }
    }
    seen
}

/// The distinct non-empty values of a column, sorted case-insensitively, for the type and host combos.
pub fn distinct_values<'a>(
    rows: &'a [HistoryRecord],
    pick: impl Fn(&'a HistoryItem) -> Option<&'a str>,
) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();
    // Distinct, case-sensitively like a set
    for value in rows
        .iter()
        .filter_map(|r| pick(&r.item))
        .filter(|v| !v.is_empty())
    {
        // Each distinct value is kept once
        if !values.iter().any(|v| v == value) {
            values.push(value.to_owned());
        }
    }
    values.sort_by_cached_key(|v| v.to_lowercase());
    values
}

/// Which wording the delete prompt uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteSubject {
    /// "this item".
    ThisItem,
    /// "this file".
    ThisFile,
    /// "these N items".
    TheseItems,
    /// "these N files".
    TheseFiles,
}

/// The delete prompt wording for `count` rows (singular only for exactly one).
pub fn delete_subject(count: usize, files: bool) -> DeleteSubject {
    match (count == 1, files) {
        (true, false) => DeleteSubject::ThisItem,
        (true, true) => DeleteSubject::ThisFile,
        (false, false) => DeleteSubject::TheseItems,
        (false, true) => DeleteSubject::TheseFiles,
    }
}

/// Original: `FileHelpers.IsVideoFile` extensions.
const VIDEO_EXTENSIONS: [&str; 20] = [
    "mp4", "webm", "mkv", "avi", "vob", "ogv", "ogg", "mov", "qt", "wmv", "m4p", "m4v", "mpg", "mp2", "mpeg",
    "mpe", "mpv", "m2v", "flv", "f4v",
];
/// Original: `FileHelpers.ImageFileExtensions`.
const IMAGE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "ico"];
/// The viewer's picture list (task actions): wider than the original's, so webp and tiff open in the viewer.
const VIEWER_IMAGE_EXTENSIONS: [&str; 9] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico"];
/// The viewer's video list.
const VIEWER_VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "webm", "mkv", "mov", "avi", "wmv", "flv", "m4v"];
/// The viewer's text list.
const VIEWER_TEXT_EXTENSIONS: [&str; 15] = [
    "txt", "log", "md", "json", "xml", "csv", "html", "htm", "css", "js", "ts", "cs", "ini", "yaml", "yml",
];

/// The lower-case text after the last dot of the last path segment; empty when there is none.
fn extension_of(path: &str) -> String {
    // The segment after the last separator of either kind
    let name = path.rsplit(['/', '\\']).next().unwrap_or("");
    match name.rsplit_once('.') {
        Some((_, ext)) => ext.to_lowercase(),
        None => String::new(),
    }
}

/// Options of [`image_history_rows`].
#[derive(Debug, Clone, Copy)]
pub struct ImageHistoryOptions<'a> {
    /// Only picture and video files.
    pub image_only: bool,
    /// Hide rows whose file is missing.
    pub hide_missing: bool,
    /// Ids whose file exists.
    pub existing: &'a HashSet<i64>,
}

/// Rows an image history window shows (Original: `ImageHistoryWindow.ApplyFilterAsync`): only rows with a file; pictures and
/// videos (by extension) when "image and video files only" is on; files that exist when missing ones are hidden.
pub fn image_history_rows(rows: &[HistoryRecord], options: ImageHistoryOptions<'_>) -> Vec<HistoryRecord> {
    rows.iter()
        .filter(|row| {
            let path = row.item.file_path.as_deref().unwrap_or("");
            // A row without a file (a URL or a text upload) never has a tile
            if path.trim().is_empty() {
                return false;
            }
            // Media only: the original's IsImageFile / IsVideoFile on the path
            let ext = extension_of(path);
            // Not a picture or a video
            if options.image_only
                && !IMAGE_EXTENSIONS.contains(&ext.as_str())
                && !VIDEO_EXTENSIONS.contains(&ext.as_str())
            {
                // The tile is not shown
                return false;
            }
            // Missing files are hidden only when asked
            !options.hide_missing || options.existing.contains(&row.id)
        })
        .cloned()
        .collect()
}

/// A tile with a play badge: a video file by the original's extension list (`FileHelpers.IsVideoFile`).
pub fn image_history_is_video(item: &HistoryItem) -> bool {
    let path = item
        .file_path
        .as_deref()
        .or(item.file_name.as_deref())
        .unwrap_or("");
    VIDEO_EXTENSIONS.contains(&extension_of(path).as_str())
}

/// How many of the filtered tiles are on screen after `pages` batches (Original: `LoadNextBatch`); a batch size of 0
/// shows them all.
pub fn image_history_visible_count(total: usize, batch_size: usize, pages: usize) -> usize {
    // 0 means no batching
    if batch_size == 0 {
        return total;
    }
    total.min(batch_size.saturating_mul(pages))
}

/// The next batch loads when the bottom of the grid is this close (Original: `OnScrollChanged`, `Max(120, thumbnail height)`).
pub fn image_history_load_distance(thumbnail_height: u32) -> u32 {
    thumbnail_height.max(120)
}

/// How many rows on each side of the selection the viewer gets (Original: `ShowSelectedImage`).
pub const PREVIEW_NEIGHBOURS: usize = 100;

/// The ids offered to the viewer around the row at `index`: up to 100 before it and a window of 201 in all.
pub fn preview_neighbours(ids: &[i64], index: usize) -> Vec<i64> {
    let start = index.saturating_sub(PREVIEW_NEIGHBOURS);
    // The window is 201 long, clipped to the list
    let end = ids
        .len()
        .min(start.saturating_add(PREVIEW_NEIGHBOURS.saturating_mul(2).saturating_add(1)));
    ids.get(start..end).map(<[i64]>::to_vec).unwrap_or_default()
}

/// What opening an image history tile does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenKind {
    /// Show in the viewer.
    Viewer,
    /// Open in the associated app.
    Open,
    /// Ask "Open file?" first.
    Ask,
}

/// Original: `ImageHistoryWindow.OpenSelectedItem`: a picture goes to the viewer, text and video open in their app,
/// anything else asks first; the kind comes from the extension.
pub fn image_history_open_kind(file_path: Option<&str>) -> OpenKind {
    let ext = extension_of(file_path.unwrap_or(""));
    // Pictures are shown, text and video opened, the rest confirmed
    if VIEWER_IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        OpenKind::Viewer
    } else if VIEWER_TEXT_EXTENSIONS.contains(&ext.as_str())
        || VIEWER_VIDEO_EXTENSIONS.contains(&ext.as_str())
    {
        OpenKind::Open
    } else {
        OpenKind::Ask
    }
}
