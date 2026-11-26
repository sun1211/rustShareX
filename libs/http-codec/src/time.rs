//! UTC timestamps as the token expiry dates use them: `YYYY-MM-DDTHH:MM:SS[.fff]Z`.

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Shift the year so March is the first month
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date for a day count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    // Shift to a March-based year starting at 0000-03-01, then split into 400-year eras
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // March-based month back to January-based; Jan and Feb belong to the next civil year
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Parses a fixed-width digit run.
fn num(text: &str) -> Option<i64> {
    // Only ASCII digits (no sign, no spaces)
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fff]Z` to Unix milliseconds; `None` for anything else.
pub fn parse_iso_utc(text: &str) -> Option<i64> {
    let body = text.strip_suffix('Z')?;
    let (date, time) = body.split_once('T')?;
    let mut d = date.split('-');
    let (year, month, day) = (num(d.next()?)?, num(d.next()?)?, num(d.next()?)?);
    // Exactly three date parts
    if d.next().is_some() || date.len() != 10 {
        return None;
    }
    let (clock, fraction) = time.split_once('.').map_or((time, ""), |(c, f)| (c, f));
    let mut t = clock.split(':');
    let (hour, minute, second) = (num(t.next()?)?, num(t.next()?)?, num(t.next()?)?);
    // Exactly three time parts, in range
    if t.next().is_some()
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        // A field out of range
        return None;
    }
    // Milliseconds: the first three fraction digits, padded
    let millis = if fraction.is_empty() {
        0
    } else {
        num(&format!("{fraction:0<3}")[..3])?
    };
    // The day must exist in that month (no rolling over)
    let days = days_from_civil(year, month, day);
    // Feb 30 and friends do not round-trip
    if civil_from_days(days) != (year, month, day) {
        // Reject
        return None;
    }
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis)
}

/// Formats Unix milliseconds as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub fn format_iso_utc(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn round_trips_and_known_values() {
        assert_eq!(parse_iso_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_utc("2000-02-29T12:00:00.5Z"), Some(951_825_600_500));
        assert_eq!(format_iso_utc(951_825_600_500), "2000-02-29T12:00:00.500Z");
        assert_eq!(
            parse_iso_utc(&format_iso_utc(1_700_000_123_456)),
            Some(1_700_000_123_456)
        );
        // Before the epoch
        assert_eq!(format_iso_utc(-1), "1969-12-31T23:59:59.999Z");
    }

    /// Covers: [F-UP-01]
    #[test]
    fn rejects_invalid_dates() {
        // Invalid: no zone, bad month, Feb 30, short, signs, empty
        for bad in [
            "",
            "2020-01-01T00:00:00",
            "2020-13-01T00:00:00Z",
            "2021-02-30T00:00:00Z",
            "2020-1-1T0:0:0Z",
            "-020-01-01T00:00:00Z",
        ] {
            assert_eq!(parse_iso_utc(bad), None, "{bad}");
        }
    }
}
