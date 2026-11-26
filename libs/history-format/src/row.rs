//! Row mapping of the `History` SQLite table and .NET round-trip date parsing.
//!
//! Original: `HistoryManagerSQLite` (the `DateTime` column holds `DateTime.ToString("o")` text, `Tags` a JSON object).
//! Ported from: `$TS packages/core/src/formats/history/sqlite-row.ts`.

use sx_sharex_json::read_json;

use crate::item::{HistoryItem, HistoryRecord, Tags, non_empty};

/// The original table definition.
pub const HISTORY_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS History (
    Id INTEGER PRIMARY KEY AUTOINCREMENT,
    FileName TEXT,
    FilePath TEXT,
    DateTime TEXT,
    Type TEXT,
    Host TEXT,
    URL TEXT,
    ThumbnailURL TEXT,
    DeletionURL TEXT,
    ShortenedURL TEXT,
    Tags TEXT
);";

/// One row of the `History` table; NULL columns are `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryRow {
    /// `Id` (absent before the first insert).
    pub id: Option<i64>,
    /// `FileName`.
    pub file_name: Option<String>,
    /// `FilePath`.
    pub file_path: Option<String>,
    /// `DateTime` (`DateTime.ToString("o")` text).
    pub date_time: Option<String>,
    /// `Type`.
    pub item_type: Option<String>,
    /// `Host`.
    pub host: Option<String>,
    /// `URL`.
    pub url: Option<String>,
    /// `ThumbnailURL`.
    pub thumbnail_url: Option<String>,
    /// `DeletionURL`.
    pub deletion_url: Option<String>,
    /// `ShortenedURL`.
    pub shortened_url: Option<String>,
    /// `Tags` (a JSON object as text).
    pub tags: Option<String>,
}

/// Reads the `Tags` cell; a corrupt or non-object cell loses the tags but not the row.
fn tags_from_cell(cell: Option<&str>) -> Option<Tags> {
    // NULL and empty cells have no tags
    let text = cell.filter(|t| !t.is_empty())?;
    let value = read_json(text).ok()?;
    let object = value.as_object()?;
    // Null (Favorite) and non-string values read as valueless tags
    Some(
        object
            .iter()
            .map(|(key, value)| (key.to_owned(), value.as_str().map(str::to_owned)))
            .collect(),
    )
}

/// Row → record; a missing id reads as 0 and NULL or empty columns read as absent.
pub fn item_from_row(row: &HistoryRow) -> HistoryRecord {
    HistoryRecord {
        id: row.id.unwrap_or(0),
        item: HistoryItem {
            file_name: non_empty(row.file_name.as_deref()),
            file_path: non_empty(row.file_path.as_deref()),
            date_time: non_empty(row.date_time.as_deref()),
            item_type: non_empty(row.item_type.as_deref()),
            host: non_empty(row.host.as_deref()),
            url: non_empty(row.url.as_deref()),
            thumbnail_url: non_empty(row.thumbnail_url.as_deref()),
            deletion_url: non_empty(row.deletion_url.as_deref()),
            shortened_url: non_empty(row.shortened_url.as_deref()),
            tags: tags_from_cell(row.tags.as_deref()),
        },
    }
}

/// A JSON string literal (JSON.stringify escaping).
fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len().saturating_add(2));
    out.push('"');
    // Quote, backslash and control characters are escaped; everything else is written as is
    for c in value.chars() {
        // Each character is escaped or copied
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Item → row (no id). A valueless tag (Favorite) is written as `null`, as in the original.
pub fn row_from_item(item: &HistoryItem) -> HistoryRow {
    // The tags column is a compact JSON object in tag order; valueless tags are null
    let tags = item.tags.as_ref().map(|tags| {
        let members: Vec<String> = tags
            .iter()
            .map(|(key, value)| {
                let value = value.map_or_else(|| "null".to_owned(), json_string);
                format!("{}:{value}", json_string(key))
            })
            .collect();
        format!("{{{}}}", members.join(","))
    });
    // Every other column is copied; empty strings stay as they are (the writer, not the row, drops them)
    HistoryRow {
        id: None,
        file_name: item.file_name.clone(),
        file_path: item.file_path.clone(),
        date_time: item.date_time.clone(),
        item_type: item.item_type.clone(),
        host: item.host.clone(),
        url: item.url.clone(),
        thumbnail_url: item.thumbnail_url.clone(),
        deletion_url: item.deletion_url.clone(),
        shortened_url: item.shortened_url.clone(),
        tags,
    }
}

/// Days from 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Months are counted from March so the leap day is the last day of the (shifted) year
    let y = if month <= 2 { year.saturating_sub(1) } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    // January and February count as months 10 and 11 of the previous year; March is 0
    let shifted_month = if month > 2 {
        month.saturating_sub(3)
    } else {
        month.saturating_add(9)
    };
    let day_of_year = (153_i64.saturating_mul(shifted_month).saturating_add(2) / 5)
        .saturating_add(day)
        .saturating_sub(1);
    let day_of_era = year_of_era
        .saturating_mul(365)
        .saturating_add(year_of_era / 4)
        .saturating_sub(year_of_era / 100)
        .saturating_add(day_of_year);
    era.saturating_mul(146_097)
        .saturating_add(day_of_era)
        .saturating_sub(719_468)
}

/// Whether `year` is a Gregorian leap year.
fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// A run of exactly `len` ASCII digits at `pos`, as a number.
fn digits(bytes: &[u8], pos: usize, len: usize) -> Option<i64> {
    let slice = bytes.get(pos..pos.checked_add(len)?)?;
    // Every byte must be an ASCII digit
    if !slice.iter().all(u8::is_ascii_digit) {
        return None;
    }
    slice.iter().try_fold(0_i64, |acc, b| {
        acc.checked_mul(10)?.checked_add(i64::from(b - b'0'))
    })
}

/// Parses a .NET round-trip (`"o"`) date such as `2024-03-09T15:04:05.1234567+01:00` or `…Z` to epoch milliseconds.
/// The fraction is cut to milliseconds, the zone offset is subtracted, no zone means UTC; impossible dates are `None`.
pub fn parse_round_trip_date(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    // Fixed layout `YYYY-MM-DDTHH:MM:SS`
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    // Every separator must sit at its fixed position
    if !separators.iter().all(|&(at, c)| bytes.get(at) == Some(&c)) {
        // Not a round-trip date
        return None;
    }
    let year = digits(bytes, 0, 4)?;
    let month = digits(bytes, 5, 2)?;
    let day = digits(bytes, 8, 2)?;
    let hour = digits(bytes, 11, 2)?;
    let minute = digits(bytes, 14, 2)?;
    let second = digits(bytes, 17, 2)?;
    // Range checks, including the length of the month
    let month_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        // Any other month number is impossible
        _ => return None,
    };
    // Day, hour, minute and second ranges
    if day < 1 || day > month_days || hour > 23 || minute > 59 || second > 59 {
        // An impossible date or time
        return None;
    }
    // Optional fraction: one or more digits, the first three are the milliseconds
    let mut pos = 19_usize;
    let mut millis = 0_i64;
    // A dot starts the fraction
    if bytes.get(pos) == Some(&b'.') {
        pos = pos.saturating_add(1);
        let start = pos;
        // Consume every fraction digit (7 for .NET ticks)
        while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
            pos = pos.saturating_add(1);
        }
        // A dot without digits is not a round-trip date
        if pos == start {
            return None;
        }
        // Pad or cut to exactly three digits
        let mut scale = 100_i64;
        // Only the first three digits count
        for b in bytes.get(start..pos)?.iter().take(3) {
            millis = millis.saturating_add(i64::from(b - b'0').saturating_mul(scale));
            scale /= 10;
        }
    }
    // Optional zone: `Z` or `±HH:MM`; none means UTC here
    let offset_minutes = match bytes.get(pos) {
        None => 0,
        Some(b'Z') => {
            pos = pos.saturating_add(1);
            0
        }
        Some(&sign @ (b'+' | b'-')) => {
            let hours = digits(bytes, pos.saturating_add(1), 2)?;
            let minutes = digits(bytes, pos.saturating_add(4), 2)?;
            // The colon must be present and the offset sane
            if bytes.get(pos.saturating_add(3)) != Some(&b':') || hours > 23 || minutes > 59 {
                // A malformed offset
                return None;
            }
            pos = pos.saturating_add(6);
            let total = hours.saturating_mul(60).saturating_add(minutes);
            // A minus sign is west of UTC
            if sign == b'-' {
                total.saturating_neg()
            } else {
                total
            }
        }
        // Any other trailing character is not a zone
        Some(_) => return None,
    };
    // Nothing may follow the zone
    if pos != bytes.len() {
        // Trailing garbage
        return None;
    }
    let seconds = days_from_civil(year, month, day)
        .saturating_mul(86_400)
        .saturating_add(hour.saturating_mul(3600))
        .saturating_add(minute.saturating_mul(60))
        .saturating_add(second)
        .saturating_sub(offset_minutes.saturating_mul(60));
    Some(seconds.saturating_mul(1000).saturating_add(millis))
}
