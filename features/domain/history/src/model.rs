//! Data that crosses the command boundary: JSON params and the row view the UI reads.
//!
//! Original: `HistoryItem` and `HistoryFilter` of `ShareX.HistoryLib`. Ported from: `$TS interfaces/history-store.ts`.
//! The platform's `HistoryItem` has no serde, so these mirrors carry it through JSON; the field names stay snake_case.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use sx_platform::history_db::{HistoryFilter, HistoryItem, HistoryRecord};

/// What kind of data a finished task produced (`TaskInfo.dataType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataType {
    /// A picture.
    Image,
    /// Text.
    Text,
    /// Any other file.
    File,
}

/// A history row as JSON. Empty strings mean "absent", as in the original's table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemDto {
    /// File name.
    pub file_name: String,
    /// Local path.
    pub file_path: String,
    /// ISO date-time.
    pub date_time: String,
    /// `Image`, `Text`, `File` or `URL`.
    pub item_type: String,
    /// Upload host.
    pub host: String,
    /// Result URL.
    pub url: String,
    /// Thumbnail URL.
    pub thumbnail_url: String,
    /// Deletion URL.
    pub deletion_url: String,
    /// Shortened URL.
    pub short_url: String,
    /// Tags; a `null` value is a tag without a value (Favorite).
    pub tags: BTreeMap<String, Option<String>>,
}

impl From<&HistoryItem> for ItemDto {
    fn from(item: &HistoryItem) -> Self {
        Self {
            file_name: item.file_name.clone(),
            file_path: item.file_path.clone(),
            date_time: item.date_time.clone(),
            item_type: item.item_type.clone(),
            host: item.host.clone(),
            url: item.url.clone(),
            thumbnail_url: item.thumbnail_url.clone(),
            deletion_url: item.deletion_url.clone(),
            short_url: item.short_url.clone(),
            tags: item.tags.clone(),
        }
    }
}

impl From<ItemDto> for HistoryItem {
    fn from(dto: ItemDto) -> Self {
        Self {
            file_name: dto.file_name,
            file_path: dto.file_path,
            date_time: dto.date_time,
            item_type: dto.item_type,
            host: dto.host,
            url: dto.url,
            thumbnail_url: dto.thumbnail_url,
            deletion_url: dto.deletion_url,
            short_url: dto.short_url,
            tags: dto.tags,
        }
    }
}

/// A stored row as the UI reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowDto {
    /// Database id.
    pub id: i64,
    /// The row's fields.
    pub item: ItemDto,
}

impl From<&HistoryRecord> for RowDto {
    fn from(record: &HistoryRecord) -> Self {
        Self {
            id: record.id,
            item: ItemDto::from(&record.item),
        }
    }
}

/// The history filter as JSON (every text filter is case-insensitive; see `HistoryFilter`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterParams {
    /// File name with `*` and `?` wildcards.
    pub filename: String,
    /// Substring of the URL.
    pub url: String,
    /// Apply the date range.
    pub filter_date: bool,
    /// First day, inclusive.
    pub from_date: Option<String>,
    /// Last day, inclusive.
    pub to_date: Option<String>,
    /// Apply `item_type`.
    pub filter_type: bool,
    /// Exact type.
    pub item_type: String,
    /// Apply `host`.
    pub filter_host: bool,
    /// Substring of the host.
    pub host: String,
    /// Only favourites; every other filter is ignored.
    pub filter_favorites: bool,
    /// Cap on the result, applied last; 0 means no cap.
    pub max_item_count: usize,
    /// Match the file-name filter against tag values too.
    pub search_in_tags: bool,
}

impl From<FilterParams> for HistoryFilter {
    fn from(p: FilterParams) -> Self {
        Self {
            filename: p.filename,
            url: p.url,
            filter_date: p.filter_date,
            from_date: p.from_date,
            to_date: p.to_date,
            filter_type: p.filter_type,
            item_type: p.item_type,
            filter_host: p.filter_host,
            host: p.host,
            filter_favorites: p.filter_favorites,
            max_item_count: p.max_item_count,
            search_in_tags: p.search_in_tags,
        }
    }
}

/// What the tasks feature decided about a finished task (`CompletionInput`, the three fields history needs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompletionParams {
    /// The task produced a result text (shortened URL, URL or file path).
    pub has_result: bool,
    /// The `HistorySaveTasks` setting.
    pub history_save_tasks: bool,
    /// The `HistoryCheckURL` setting.
    pub history_check_url: bool,
    /// The result has a URL.
    pub has_url: bool,
}

/// The finished task, as much of `TaskInfo` as history stores (`itemFor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordParams {
    /// File name of the result.
    pub file_name: String,
    /// Local path, when a file was saved.
    #[serde(default)]
    pub file_path: Option<String>,
    /// Kind of data.
    pub data_type: DataType,
    /// Completion time, ISO local (`2024-03-09T12:00:00`).
    pub date_time: String,
    /// Upload host.
    #[serde(default)]
    pub host: Option<String>,
    /// Result URL.
    #[serde(default)]
    pub url: Option<String>,
    /// Thumbnail URL.
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    #[serde(default)]
    pub deletion_url: Option<String>,
    /// Shortened URL.
    #[serde(default)]
    pub shortened_url: Option<String>,
    /// Title of the captured window (stored as the `WindowTitle` tag).
    #[serde(default)]
    pub window_title: Option<String>,
    /// Process of the captured window (stored as the `ProcessName` tag).
    #[serde(default)]
    pub process_name: Option<String>,
    /// The completion decision inputs.
    #[serde(default)]
    pub completion: CompletionParams,
}

/// Paging and the image-history rules of one query (Original: `ImageHistoryWindow.ApplyFilterAsync`, `LoadNextBatch`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImagePaging {
    /// Only picture and video files.
    pub image_only: bool,
    /// Hide rows whose file is missing.
    pub hide_missing: bool,
    /// Tiles per batch; 0 shows them all.
    pub batch_size: usize,
    /// Batches loaded so far.
    pub pages: usize,
}
