//! Calendar arithmetic of the name parser clock (civil dates without a time-zone database).
//!
//! Ported from: `$TS formats/name-pattern/clock.ts` (Howard Hinnant's days-from-civil algorithms).

use crate::error::NameError;

/// Milliseconds in one day.
const MS_PER_DAY: i64 = 86_400_000;

/// Date/time broken into the fields the tokens need, in the target time zone (the caller applies `UseCustomTimeZone`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NameClock {
    /// Full year (2024).
    pub year: i32,
    /// Month, 1..=12.
    pub month: i32,
    /// Day of the month, 1..=31.
    pub day: i32,
    /// Hour, 0..=23.
    pub hour: i32,
    /// Minute, 0..=59.
    pub minute: i32,
    /// Second, 0..=59.
    pub second: i32,
    /// Millisecond, 0..=999.
    pub millisecond: i32,
    /// 0 = Sunday (the original's `DayOfWeek`).
    pub day_of_week: i32,
    /// Original `DateTime.WeekOfYear()`: first-day rule, weeks start on Monday.
    pub week_of_year: i32,
    /// Unix time in seconds; always UTC whatever zone the pattern is rendered in.
    pub unix_seconds: i64,
}

/// Days since 1970-01-01 for a civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    // Years start in March so the leap day is the last day of the (shifted) year
    let yy = if m <= 2 { y - 1 } else { y };
    // Era = a 400-year cycle
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    // Day of the March-based year
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date `(year, month, day)` from days since the epoch.
fn civil_from_days(z0: i64) -> (i64, i64, i64) {
    // Shift to the algorithm's March-based year
    let z = z0 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    // January and February belong to the next calendar year of the March-based count
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    // January and February belong to the next calendar year
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Day of the week of a civil date, 0 = Sunday (matches `DayOfWeek`).
pub fn day_of_week_of(y: i64, m: i64, d: i64) -> i64 {
    // 1970-01-01 was a Thursday (4)
    (days_from_civil(y, m, d) + 4).rem_euclid(7)
}

/// Original: `DateTime.WeekOfYear()` = `Calendar.GetWeekOfYear(CalendarWeekRule.FirstDay, DayOfWeek.Monday)`: week 1 is
/// the week (starting Monday) that contains January 1st, even when it is only one day long.
pub fn week_of_year_first_day_monday(y: i64, m: i64, d: i64) -> i64 {
    // Day of year (1-based); January 1st's weekday decides how far week 1 is shifted
    let day_of_year = days_from_civil(y, m, d) - days_from_civil(y, 1, 1) + 1;
    // Monday = 0
    let jan1_monday_based = (day_of_week_of(y, 1, 1) + 6) % 7;
    (day_of_year - 1 + jan1_monday_based) / 7 + 1
}

/// Builds the name-parser clock from an instant (ms since the epoch) and the zone's offset in minutes east of UTC.
///
/// Fails with [`NameError::ClockOutOfRange`] when the instant is outside the representable calendar.
pub fn name_clock_at(epoch_ms: i64, offset_minutes: i32) -> Result<NameClock, NameError> {
    // 1. Shift the instant into the target zone (checked: the instant comes from outside)
    let shift = i64::from(offset_minutes) * 60_000;
    let local = epoch_ms.checked_add(shift).ok_or(NameError::ClockOutOfRange)?;
    // Whole days and the time of day (floor division so instants before 1970 still land in [0, day))
    let days = local.div_euclid(MS_PER_DAY);
    let ms_of_day = local.rem_euclid(MS_PER_DAY);
    // 2. Civil date and the derived day/week numbers
    let (y, m, d) = civil_from_days(days);
    let narrow = |v: i64| i32::try_from(v).map_err(|_| NameError::ClockOutOfRange);
    Ok(NameClock {
        year: narrow(y)?,
        month: narrow(m)?,
        day: narrow(d)?,
        hour: narrow(ms_of_day / 3_600_000)?,
        minute: narrow(ms_of_day % 3_600_000 / 60_000)?,
        second: narrow(ms_of_day % 60_000 / 1000)?,
        millisecond: narrow(ms_of_day % 1000)?,
        day_of_week: narrow(day_of_week_of(y, m, d))?,
        week_of_year: narrow(week_of_year_first_day_monday(y, m, d))?,
        // Unix time is always UTC, whatever zone the pattern is rendered in
        unix_seconds: epoch_ms.div_euclid(1000),
    })
}
