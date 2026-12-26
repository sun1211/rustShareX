//! The offset of the local time zone from UTC, read in this process (plan v6 card S1: it was read by running `date +%z`, one
//! child process on every start).

/// The local offset from UTC in minutes, positive east, at this moment; 0 where the OS gives no answer.
#[must_use]
pub fn local_utc_offset_minutes() -> i64 {
    #[cfg(unix)]
    {
        unix_offset_minutes()
    }
    #[cfg(target_os = "windows")]
    {
        super::windows::local_utc_offset_minutes()
    }
    // Elsewhere the offset is unknown, so UTC (what a missing `date` gave before)
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        0
    }
}

/// `localtime_r` fills the broken-down local time, and with it the offset in seconds.
#[cfg(unix)]
fn unix_offset_minutes() -> i64 {
    // The time zone of the environment (`TZ`) is read again, so a zone set by the user is used
    unsafe extern "C" {
        /// POSIX `tzset`: reads `TZ` and the zone files into the C library's state.
        safe fn tzset();
    }
    tzset();
    // A clock before 1970 reads as 0
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| libc::time_t::try_from(d.as_secs()).unwrap_or(0));
    // SAFETY: a zeroed `tm` is a valid value (integers and a pointer that `localtime_r` overwrites)
    let mut broken_down: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid for the call: `now` is read and `broken_down` is written
    let filled = unsafe { libc::localtime_r(&raw const now, &raw mut broken_down) };
    // A refusal means no answer
    if filled.is_null() {
        return 0;
    }
    // `tm_gmtoff` is a `long`: 32 bits on some targets, so the conversion is not always the identity
    #[allow(clippy::useless_conversion)]
    let seconds = i64::from(broken_down.tm_gmtoff);
    seconds / 60
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::local_utc_offset_minutes;

    /// What `date +%z` prints, as minutes: the way the offset was read before the card.
    fn offset_of_date_command() -> i64 {
        let output = std::process::Command::new("date").arg("+%z").output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        // "+0700" or "-0330": sign, hours, minutes
        let sign = if text.starts_with('-') { -1 } else { 1 };
        let hours: i64 = text[1..3].parse().unwrap();
        let minutes: i64 = text[3..5].parse().unwrap();
        sign * (hours * 60 + minutes)
    }

    /// Covers: [S1-3] the offset read in this process is the one `date +%z` prints.
    #[test]
    fn the_offset_is_what_the_date_command_prints() {
        assert_eq!(local_utc_offset_minutes(), offset_of_date_command());
    }
}
