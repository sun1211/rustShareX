//! The local time zone on macOS, for the offset the name patterns of file names and folders need.
//!
//! Original: `DateTime.Now` (the local clock) in `NameParser`. Ported from: none; `$TS` reads `Date.getTimezoneOffset()`.

use objc2_foundation::{NSDate, NSProcessInfo, NSTimeZone};

/// The offset of the local time zone from UTC at this moment, in minutes east of UTC (daylight saving included).
pub fn local_utc_offset_minutes() -> i32 {
    // `localTimeZone` follows the zone the user chose in System Settings, also after they change it while the app runs
    let zone = NSTimeZone::localTimeZone();
    // The offset depends on the date (daylight saving), so it is asked for now
    let seconds = zone.secondsFromGMTForDate(&NSDate::now());
    // The OS answers whole seconds; a zone offset is whole minutes in practice, and a larger one is never real
    i32::try_from(seconds / 60).unwrap_or(0)
}

/// Milliseconds since the computer started, without the time it slept.
pub fn uptime_ms() -> f64 {
    NSProcessInfo::processInfo().systemUptime() * 1000.0
}
