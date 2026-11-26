//! History filtering: favorites, type, host, wildcard file name (and tag values), URL, date range, maximum count.
//!
//! Original: `HistoryFilter.ApplyFilter` (flow 17 §2). Ported from: `$TS packages/core/src/features/history/filter.ts`.

use std::borrow::Borrow;

use crate::item::HistoryItem;

/// The filter a history window runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryFilter {
    /// File name wildcard (`*`, `?`), also matched against tag values.
    pub filename: Option<String>,
    /// URL substring.
    pub url: Option<String>,
    /// Date range on/off.
    pub filter_date: bool,
    /// First day (inclusive); only the date part counts.
    pub from_date: Option<String>,
    /// Last day (inclusive); only the date part counts.
    pub to_date: Option<String>,
    /// Type filter on/off.
    pub filter_type: bool,
    /// Type (case-insensitive equality).
    pub item_type: Option<String>,
    /// Host filter on/off.
    pub filter_host: bool,
    /// Host (case-insensitive substring).
    pub host: Option<String>,
    /// Favorites only; overrides every other filter except the maximum.
    pub filter_favorites: bool,
    /// Maximum count, applied last; 0 or `None` = unlimited.
    pub max_item_count: Option<usize>,
    /// Whether the file name wildcard also searches tag values (`None` = true).
    pub search_in_tags: Option<bool>,
}

/// Lower-cases a string character by character (case-insensitive comparison).
fn lower(text: &str) -> Vec<char> {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// Case-insensitive "contains" on a possibly absent value.
fn contains_ci(value: Option<&str>, needle: &str) -> bool {
    let needle = lower(needle);
    // An absent or empty value never contains a non-empty needle
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return false;
    };
    let haystack = lower(value);
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// Original: `Regex(Regex.Escape(pattern).Replace("\\?", ".").Replace("\\*", ".*"), IgnoreCase).IsMatch(text)`:
/// an unanchored, case-insensitive match where `?` is one character and `*` any run (neither crosses a newline).
fn wildcard_matches(pattern: &str, text: &str) -> bool {
    let pattern = lower(pattern);
    let text = lower(text);
    // `reach[t]` = the pattern prefix handled so far can match some substring that ends at text position `t`
    // Unanchored: an empty pattern prefix matches at every start position
    let mut reach = vec![true; text.len().saturating_add(1)];
    // Advance one pattern character at a time
    for &p in &pattern {
        let mut next = vec![false; reach.len()];
        // `*` stays put or consumes any non-newline character; `?` and literals consume exactly one character
        match p {
            '*' => {
                // Left to right, so a run of consumed characters carries forward
                for t in 0..reach.len() {
                    let stay = reach.get(t).copied().unwrap_or(false);
                    let extend = t > 0
                        && next.get(t.saturating_sub(1)).copied().unwrap_or(false)
                        && text.get(t.saturating_sub(1)).is_some_and(|&c| c != '\n');
                    // The slot always exists: `next` has the length of `reach`
                    if let Some(slot) = next.get_mut(t) {
                        *slot = stay || extend;
                    }
                }
            }
            _ => {
                // Each text character may be the one this pattern character consumes
                for (t, &c) in text.iter().enumerate() {
                    let before = reach.get(t).copied().unwrap_or(false);
                    // `?` takes any non-newline character, a literal only itself
                    let ok = if p == '?' { c != '\n' } else { c == p };
                    // Position t + 1 is reached when the prefix reached t and this character fits
                    if let Some(slot) = next.get_mut(t.saturating_add(1)) {
                        *slot = before && ok;
                    }
                }
            }
        }
        reach = next;
    }
    reach.iter().any(|&r| r)
}

/// The date part (first ten characters) of an ISO date text.
fn day(iso: &str) -> String {
    iso.chars().take(10).collect()
}

/// Whether one item passes every enabled filter except the maximum count.
fn matches(item: &HistoryItem, f: &HistoryFilter) -> bool {
    // Favorites short-circuits every other filter (original behaviour)
    if f.filter_favorites {
        // Only the Favorite tag decides
        return item.favorite();
    }
    // Type: case-insensitive equality
    if f.filter_type
        && let Some(wanted) = f.item_type.as_deref().filter(|t| !t.is_empty())
    {
        let same = item
            .item_type
            .as_deref()
            .filter(|t| !t.is_empty())
            .is_some_and(|t| lower(t) == lower(wanted));
        // A different or missing type drops the row
        if !same {
            return false;
        }
    }
    // Host: case-insensitive "contains"
    if f.filter_host
        && let Some(wanted) = f.host.as_deref().filter(|h| !h.is_empty())
        && !contains_ci(item.host.as_deref(), wanted)
    {
        // The host does not contain the text
        return false;
    }
    // File name wildcard, also matched against tag values unless disabled
    if let Some(pattern) = f.filename.as_deref().filter(|p| !p.is_empty()) {
        let in_name = item
            .file_name
            .as_deref()
            .is_some_and(|n| wildcard_matches(pattern, n));
        let in_tags = f.search_in_tags.unwrap_or(true)
            && item.tags.as_ref().is_some_and(|tags| {
                tags.iter()
                    .any(|(_, v)| v.is_some_and(|v| !v.is_empty() && wildcard_matches(pattern, v)))
            });
        // Neither the name nor a tag value matches
        if !(in_name || in_tags) {
            return false;
        }
    }
    // URL: case-insensitive "contains"
    if let Some(wanted) = f.url.as_deref().filter(|u| !u.is_empty())
        && !contains_ci(item.url.as_deref(), wanted)
    {
        // The URL does not contain the text
        return false;
    }
    // Date: inclusive day range on the date part only; an undated row never matches
    if f.filter_date {
        let from = f.from_date.as_deref().map(day).unwrap_or_default();
        let to = f.to_date.as_deref().map_or_else(|| "9999-12-31".to_owned(), day);
        // A row without a date cannot be in a range
        let Some(date) = item.date_time.as_deref().map(day) else {
            // Undated rows are dropped
            return false;
        };
        // Outside the inclusive range
        if date < from || date > to {
            return false;
        }
    }
    true
}

/// Applies `filter` to `items` (newest first as given); the maximum count is applied last.
pub fn filter_history<T: Borrow<HistoryItem> + Clone>(items: &[T], filter: &HistoryFilter) -> Vec<T> {
    let mut out: Vec<T> = items
        .iter()
        .filter(|item| matches(Borrow::<HistoryItem>::borrow(*item), filter))
        .cloned()
        .collect();
    // Max count counts the already filtered list; 0 means unlimited
    if let Some(max) = filter.max_item_count.filter(|&m| m > 0) {
        out.truncate(max);
    }
    out
}
