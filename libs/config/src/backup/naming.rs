//! Weekly backup names, the name clock and the candidate files a settings load tries.
//!
//! Original: `SettingManager` (weekly backup `{name}-{yyyy}-{MM}-W{ww}.json`), `NameParser`. Ported from:
//! `$TS .../settings/backup-policy.ts` and `formats/name-pattern/clock.ts` (test tag F-PIPE-31 is the same file).
use std::cmp::Ordering;

/// A wall-clock time broken into the parts file-name patterns use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameClock {
    /// Year.
    pub year: i64,
    /// Month 1-12.
    pub month: u32,
    /// Day of month 1-31.
    pub day: u32,
    /// Hour 0-23.
    pub hour: u32,
    /// Minute 0-59.
    pub minute: u32,
    /// Second 0-59.
    pub second: u32,
    /// Millisecond 0-999.
    pub millisecond: u32,
    /// Day of week, 0 = Sunday.
    pub day_of_week: u32,
    /// Week of year (first day of year starts week 1, weeks start on Monday).
    pub week_of_year: u32,
    /// Unix time in whole seconds (UTC, not shifted by the zone).
    pub unix_seconds: i64,
}

/// Days since 1970-01-01 of a civil date (Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    // The algorithm counts years from March
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let month_index = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_index + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The civil date of a day count since 1970-01-01 (inverse of [`days_from_civil`]).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    // Shift the epoch to 0000-03-01 and split into 400-year eras
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    // Year of the era, then day and month counted from March
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    // January and February belong to the next civil year
    let month = if month_index < 10 {
        // March to December
        month_index + 3
    } else {
        // January and February
        month_index - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Day of week (0 = Sunday) of a day count since 1970-01-01 (a Thursday).
fn weekday_of_days(days: i64) -> u32 {
    (days + 4).rem_euclid(7) as u32
}

/// The week of the year with .NET's `FirstDay` rule and Monday as the first day: week 1 holds January 1st even when
/// it is one day long.
pub fn week_of_year_first_day_monday(year: i64, month: u32, day: u32) -> u32 {
    let jan_first = days_from_civil(year, 1, 1);
    // Monday = 0 … Sunday = 6
    let jan_offset = (weekday_of_days(jan_first) + 6) % 7;
    let day_of_year = days_from_civil(year, month, day) - jan_first;
    ((day_of_year + i64::from(jan_offset)) / 7) as u32 + 1
}

/// The clock of an instant in a zone given as minutes east of UTC.
pub fn name_clock_at(epoch_ms: i64, offset_minutes: i32) -> NameClock {
    // Shift to local time, then split into whole days and the time of day (floor division for dates before 1970)
    let local_ms = epoch_ms + i64::from(offset_minutes) * 60_000;
    let days = local_ms.div_euclid(86_400_000);
    let ms_of_day = local_ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    // The parts of the day follow from the milliseconds of the day
    NameClock {
        year,
        month,
        day,
        hour: (ms_of_day / 3_600_000) as u32,
        minute: (ms_of_day / 60_000 % 60) as u32,
        second: (ms_of_day / 1000 % 60) as u32,
        millisecond: (ms_of_day % 1000) as u32,
        day_of_week: weekday_of_days(days),
        week_of_year: week_of_year_first_day_monday(year, month, day),
        unix_seconds: epoch_ms.div_euclid(1000),
    }
}

/// Splits `name.ext` at the last dot (no dot: the whole name and no extension).
fn split_extension(file_name: &str) -> (&str, &str) {
    // The extension includes its dot
    match file_name.rfind('.') {
        Some(index) => file_name.split_at(index),
        None => (file_name, ""),
    }
}

/// `ApplicationConfig.json` at a time → `ApplicationConfig-2024-03-W10.json`.
pub fn weekly_backup_name(file_name: &str, epoch_ms: i64, offset_minutes: i32) -> String {
    let clock = name_clock_at(epoch_ms, offset_minutes);
    let (stem, extension) = split_extension(file_name);
    format!(
        "{stem}-{:04}-{:02}-W{:02}{extension}",
        clock.year, clock.month, clock.week_of_year
    )
}

/// Ordinal comparison of UTF-16 code units, like .NET's `string.CompareOrdinal`.
fn compare_ordinal(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The newest weekly backup of a file among folder entries (the last name in ordinal order).
pub fn newest_weekly_backup(names: &[&str], file_name: &str) -> Option<String> {
    let (stem, _) = split_extension(file_name);
    let prefix = format!("{stem}-");
    names
        .iter()
        .filter(|name| name.starts_with(&prefix))
        .max_by(|a, b| compare_ordinal(a, b))
        .map(|name| (*name).to_owned())
}

/// The files a settings load tries in order: the file, its `.temp`, its backup copy and its newest weekly backup.
pub fn load_candidates(
    file_path: &str,
    backup_folder: Option<&str>,
    backup_names: &[&str],
    sep: &str,
) -> Vec<String> {
    let mut candidates = vec![file_path.to_owned(), format!("{file_path}.temp")];
    // Backups only exist when there is a backup folder
    if let Some(folder) = backup_folder {
        // The base name follows the last separator of either flavour
        let file_name = file_path.rsplit(['/', '\\']).next().unwrap_or(file_path);
        candidates.push(format!("{folder}{sep}{file_name}"));
        // A weekly backup only when one exists
        if let Some(weekly) = newest_weekly_backup(backup_names, file_name) {
            candidates.push(format!("{folder}{sep}{weekly}"));
        }
    }
    candidates
}
