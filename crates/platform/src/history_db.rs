//! `HistoryDb`: the upload history (architect §7.11). Original: `HistoryManagerSQLite` and `HistoryFilter`
//! (`ShareX.HistoryLib`). Ported from: `$TS packages/core/src/interfaces/history-store.ts` and
//! `features/history/filter.ts`. The row fields are those of the original `History` table.

use crate::error::PlatformResult;
use std::collections::BTreeMap;

/// The tag whose presence marks a favourite (value empty).
pub const FAVORITE_TAG: &str = "Favorite";

/// One history row without its database id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryItem {
    /// File name.
    pub file_name: String,
    /// Local path.
    pub file_path: String,
    /// ISO local time, `2024-01-01T10:00:00`.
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
    /// Tags; a `None` value is a tag without a value.
    pub tags: BTreeMap<String, Option<String>>,
}

impl HistoryItem {
    /// True when the item carries the favourite tag.
    pub fn is_favorite(&self) -> bool {
        self.tags.contains_key(FAVORITE_TAG)
    }
}

/// A stored row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryRecord {
    /// Database id, increasing.
    pub id: i64,
    /// The row.
    pub item: HistoryItem,
}

/// What to show; every text filter is case-insensitive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryFilter {
    /// File name with `*` and `?` wildcards (matches anywhere), also matched against tag values.
    pub filename: String,
    /// Substring of the URL.
    pub url: String,
    /// Apply the date range.
    pub filter_date: bool,
    /// First day, inclusive (`YYYY-MM-DD…`).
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
    /// Only favourites; short-circuits every other filter.
    pub filter_favorites: bool,
    /// Cap on the result, applied last; 0 means no cap.
    pub max_item_count: usize,
    /// Match the file-name filter against tag values too.
    pub search_in_tags: bool,
}

/// Case-insensitive, unanchored match of a `*` / `?` wildcard pattern (`Regex.Escape` then `?`→`.`, `*`→`.*`).
fn wildcard_contains(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    // dp[j]: pattern[..i] can match a substring of text ending at j (any start, since the match is unanchored)
    let mut dp = vec![true; t.len() + 1];
    // One DP row per pattern character.
    for pc in &p {
        let mut next = vec![false; t.len() + 1];
        // Wildcard versus single-character step.
        match pc {
            // `*` extends over any run of characters
            '*' => {
                let mut seen = false;
                // Once any earlier position matched, every later one does too.
                for (j, slot) in next.iter_mut().enumerate() {
                    seen = seen || dp.get(j).copied().unwrap_or(false);
                    *slot = seen;
                }
            }
            // `?` and literals consume exactly one character
            _ => {
                // Text positions are 1-based because index 0 is the empty prefix.
                for j in 1..=t.len() {
                    let prev = dp.get(j - 1).copied().unwrap_or(false);
                    let ch_ok = *pc == '?' || t.get(j - 1) == Some(pc);
                    // The slot is always in range; this only avoids indexing.
                    if let Some(slot) = next.get_mut(j) {
                        *slot = prev && ch_ok;
                    }
                }
            }
        }
        dp = next;
    }
    dp.iter().any(|v| *v)
}

/// The first ten characters of an ISO date-time.
fn day(iso: &str) -> String {
    iso.chars().take(10).collect()
}

/// Applies `filter` to `rows` (already newest first) the way `HistoryFilter.ApplyFilter` does.
pub fn apply_filter(rows: Vec<HistoryRecord>, filter: &HistoryFilter) -> Vec<HistoryRecord> {
    let mut out = rows;
    // Favourites mode ignores the other filters entirely.
    if filter.filter_favorites {
        // Favourites short-circuit every other filter.
        out.retain(|r| r.item.is_favorite());
    } else {
        // Type filter: case-insensitive exact match.
        if filter.filter_type && !filter.item_type.is_empty() {
            let wanted = filter.item_type.to_lowercase();
            out.retain(|r| !r.item.item_type.is_empty() && r.item.item_type.to_lowercase() == wanted);
        }
        // Host filter: case-insensitive substring.
        if filter.filter_host && !filter.host.is_empty() {
            let wanted = filter.host.to_lowercase();
            out.retain(|r| r.item.host.to_lowercase().contains(&wanted));
        }
        // File name filter: wildcard match, optionally also over tag values.
        if !filter.filename.is_empty() {
            out.retain(|r| {
                wildcard_contains(&filter.filename, &r.item.file_name)
                    || (filter.search_in_tags
                        && r.item
                            .tags
                            .values()
                            .flatten()
                            .any(|v| !v.is_empty() && wildcard_contains(&filter.filename, v)))
            });
        }
        // URL filter: case-insensitive substring.
        if !filter.url.is_empty() {
            let wanted = filter.url.to_lowercase();
            out.retain(|r| r.item.url.to_lowercase().contains(&wanted));
        }
        // Date filter applies only when enabled.
        if filter.filter_date {
            // Inclusive range on the date part only.
            let from = filter.from_date.as_deref().map(day).unwrap_or_default();
            let to = filter
                .to_date
                .as_deref()
                .map_or_else(|| "9999-12-31".to_owned(), day);
            out.retain(|r| {
                let d = day(&r.item.date_time);
                !r.item.date_time.is_empty() && d >= from && d <= to
            });
        }
    }
    // The cap comes last, on the filtered list.
    if filter.max_item_count > 0 {
        out.truncate(filter.max_item_count);
    }
    out
}

/// The history database (original SQLite schema, ADR 0011).
pub trait HistoryDb: Send + Sync {
    /// Adds a row and returns its id (greater than every earlier id).
    fn add(&self, item: &HistoryItem) -> PlatformResult<i64>;
    /// Rows matching `filter`, newest first.
    fn query(&self, filter: &HistoryFilter) -> PlatformResult<Vec<HistoryRecord>>;
    /// The rows with these ids in the order given; unknown ids are skipped.
    fn by_ids(&self, ids: &[i64]) -> PlatformResult<Vec<HistoryRecord>>;
    /// Replaces the row with the same id; an unknown id is `NotFound`.
    fn update(&self, record: &HistoryRecord) -> PlatformResult<()>;
    /// Deletes rows; unknown ids are skipped.
    fn delete(&self, ids: &[i64]) -> PlatformResult<()>;
    /// Adds legacy items, skipping any whose path, URL and time equal an existing row's.
    fn import_legacy(&self, items: &[HistoryItem]) -> PlatformResult<()>;
}
