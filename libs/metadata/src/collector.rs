//! The row collector shared by every reader.
//!
//! Original: `MetadataReader.cs` `MetadataCollector`.
//! Ported from: `$TS packages/core/src/formats/metadata/collector.ts`.

use std::collections::HashSet;

use crate::number_format::dot_net_double;

/// Original: `MetadataValue(group, tag, value)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataValue {
    /// The group heading, e.g. `EXIF`.
    pub group: String,
    /// The tag name, e.g. `Make`.
    pub tag: String,
    /// The formatted value.
    pub value: String,
}

/// Whether a date prints `Z` or an offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateKind {
    /// Prints `Z`.
    Utc,
    /// Prints the offset (`+hh:mm`).
    Local,
}

/// A date with its zone, printed like `DateTime.ToString("yyyy-MM-dd HH:mm:ss.fff K")`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataDate {
    /// Milliseconds since 1970-01-01T00:00:00Z.
    pub epoch_ms: i64,
    /// `Utc` prints `Z`; `Local` prints the offset.
    pub kind: DateKind,
    /// Minutes east of UTC, used by `Local`.
    pub offset_minutes: i32,
}

/// The values a reader can hand to [`MetadataCollector::add`].
#[derive(Debug, Clone, PartialEq)]
pub enum MetadataInput {
    /// Free text.
    Text(String),
    /// An integer, printed plain.
    Int(i128),
    /// A double, printed like .NET `double.ToString()`.
    Float(f64),
    /// A date.
    Date(MetadataDate),
}

impl From<&str> for MetadataInput {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}
impl From<String> for MetadataInput {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}
impl From<f64> for MetadataInput {
    fn from(v: f64) -> Self {
        Self::Float(v)
    }
}
impl From<MetadataDate> for MetadataInput {
    fn from(v: MetadataDate) -> Self {
        Self::Date(v)
    }
}
impl From<i128> for MetadataInput {
    fn from(v: i128) -> Self {
        Self::Int(v)
    }
}
impl From<i64> for MetadataInput {
    fn from(v: i64) -> Self {
        Self::Int(v.into())
    }
}
impl From<u64> for MetadataInput {
    fn from(v: u64) -> Self {
        Self::Int(v.into())
    }
}
impl From<i32> for MetadataInput {
    fn from(v: i32) -> Self {
        Self::Int(v.into())
    }
}
impl From<u32> for MetadataInput {
    fn from(v: u32) -> Self {
        Self::Int(v.into())
    }
}
impl From<u8> for MetadataInput {
    fn from(v: u8) -> Self {
        Self::Int(v.into())
    }
}
impl From<u16> for MetadataInput {
    fn from(v: u16) -> Self {
        Self::Int(v.into())
    }
}
impl From<usize> for MetadataInput {
    fn from(v: usize) -> Self {
        Self::Int(i128::from(u64::try_from(v).unwrap_or(u64::MAX)))
    }
}

/// At most this many rows are kept.
const MAXIMUM_ENTRIES: usize = 2048;
/// At most this many characters of one value are kept.
const MAXIMUM_LENGTH: usize = 4096;

/// Days since 1970-01-01 to `(year, month, day)` (Howard Hinnant's civil-from-days).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    // Shift to a March-based year starting in the year 0 era
    let z = days.saturating_add(719_468);
    // 400-year eras and the day within the era
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    // Year of the era, day of the (March-based) year, then month and day from them
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // Month numbers run March..February in this algorithm
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // January and February belong to the previous year of the March-based calendar
    let y = if month <= 2 { year - 1 } else { year };
    // 400-year eras have a fixed length, so the rest is plain arithmetic
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Days in a month of a Gregorian year (`month` is 1..=12).
fn days_in_month(year: i64, month: i64) -> i64 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    // February depends on the leap rule, the rest on the month alone
    match month {
        2 => {
            // Leap years have 29 days in February
            if leap { 29 } else { 28 }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Prints a date as `yyyy-MM-dd HH:mm:ss.fff` plus `Z` or the offset.
fn format_date(d: MetadataDate) -> String {
    // Local dates are shifted by their offset; UTC ones are not
    let offset = if d.kind == DateKind::Utc {
        0
    } else {
        i64::from(d.offset_minutes)
    };
    // Split the shifted time into days and the time of day
    let local_ms = d.epoch_ms.saturating_add(offset.saturating_mul(60_000));
    let days = local_ms.div_euclid(86_400_000);
    let in_day = local_ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    // Hours, minutes, seconds and milliseconds of the day
    let stamp = format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}.{:03}",
        in_day / 3_600_000,
        (in_day / 60_000) % 60,
        (in_day / 1000) % 60,
        in_day % 1000
    );
    // UTC dates print "Z", local ones the offset
    if d.kind == DateKind::Utc {
        return format!("{stamp} Z");
    }
    // The sign of the offset, then its hours and minutes
    let sign = if offset < 0 { '-' } else { '+' };
    format!("{stamp} {sign}{:02}:{:02}", offset.abs() / 60, offset.abs() % 60)
}

/// A UTC calendar date as a [`MetadataDate`], or `None` when the parts are not a real date (original:
/// `ArgumentOutOfRangeException`).
pub fn utc_date(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) -> Option<MetadataDate> {
    // Out-of-range parts are not a date
    if !(1..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day < 1
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
    {
        // Some part is out of range
        return None;
    }
    // A day past the end of its month (31 February) is not a date either
    if day > days_in_month(year, month) {
        // No such day
        return None;
    }
    let days = days_from_civil(year, month, day);
    let epoch_ms = (((days * 24 + hour) * 60 + minute) * 60 + second) * 1000;
    Some(MetadataDate {
        epoch_ms,
        kind: DateKind::Utc,
        offset_minutes: 0,
    })
}

/// Original: `MetadataCollector.Sanitize`: control/white-space runs become one space, 4096 characters at most, trimmed.
fn sanitize(value: &str) -> String {
    let mut out = String::new();
    let mut count = 0_usize;
    let mut previous_whitespace = false;
    // Count white space and control characters as one separator
    for ch in value.chars() {
        // char.IsWhiteSpace || char.IsControl (JS `\s` also counts U+FEFF)
        let whitespace = ch.is_whitespace() || ch.is_control() || ch == '\u{feff}';
        // Collapse runs into a single space
        if whitespace {
            if !previous_whitespace {
                out.push(' ');
                count += 1;
                previous_whitespace = true;
            }
        } else {
            out.push(ch);
            count += 1;
            previous_whitespace = false;
        }
        // Hard length cap
        if count >= MAXIMUM_LENGTH {
            break;
        }
    }
    out.trim().to_owned()
}

/// Collects metadata rows: blank and duplicate values are dropped, text is normalised, rows are capped.
#[derive(Debug, Default)]
pub struct MetadataCollector {
    list: Vec<MetadataValue>,
    keys: HashSet<String>,
}

impl MetadataCollector {
    /// An empty collector.
    pub fn new() -> Self {
        Self::default()
    }

    /// The rows collected so far, in insertion order.
    pub fn items(&self) -> &[MetadataValue] {
        &self.list
    }

    /// Original: `Add(group, tag, object)`. Empty, duplicate and over-limit values are dropped.
    pub fn add(&mut self, group: &str, tag: &str, value: impl Into<MetadataInput>) {
        // 1. The row limit
        if self.list.len() >= MAXIMUM_ENTRIES {
            return;
        }
        // 2. Text per input type (invariant culture, like IFormattable.ToString(null, InvariantCulture))
        let text = match value.into() {
            MetadataInput::Text(t) => t,
            MetadataInput::Int(i) => i.to_string(),
            MetadataInput::Float(f) => dot_net_double(f),
            MetadataInput::Date(d) => format_date(d),
        };
        let text = sanitize(&text);
        // Blank values are not shown
        if text.trim().is_empty() {
            return;
        }
        // 3. Identical group/tag/value rows appear once
        let key = format!("{group}\0{tag}\0{text}");
        // `insert` is false when the row exists already
        if !self.keys.insert(key) {
            return;
        }
        self.list.push(MetadataValue {
            group: group.to_owned(),
            tag: tag.to_owned(),
            value: text,
        });
    }

    /// Like [`add`](Self::add) for a value that may be missing (the `undefined` of the `$TS` readers).
    pub fn add_opt(&mut self, group: &str, tag: &str, value: Option<MetadataInput>) {
        // A missing value adds nothing
        if let Some(v) = value {
            self.add(group, tag, v);
        }
    }

    /// Original: `AddSize`: three rows, only for positive dimensions.
    pub fn add_size(&mut self, group: &str, width: impl Into<i128>, height: impl Into<i128>) {
        let (w, h) = (width.into(), height.into());
        // Both dimensions must be positive
        if w > 0 && h > 0 {
            self.add(group, "Image Width", format!("{w} px"));
            self.add(group, "Image Height", format!("{h} px"));
            self.add(group, "Image Size", format!("{w} x {h}"));
        }
    }
}
