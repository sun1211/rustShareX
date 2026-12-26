//! The local offset from UTC on Windows.
//!
//! Original: `DateTime.Now`.

use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

/// The offset in minutes, positive east. Windows stores the opposite: the minutes to add to local time to get UTC.
fn offset(season: u32, bias: i32, standard: i32, daylight: i32) -> i64 {
    // 1 is standard time, 2 daylight time, 0 a zone without seasons
    let total = match season {
        0 => bias,
        1 => bias + standard,
        2 => bias + daylight,
        // The call failed: UTC
        _ => 0,
    };
    -i64::from(total)
}

/// The local offset from UTC in minutes, positive east, at this moment; 0 where Windows gives no answer.
#[must_use]
pub fn local_utc_offset_minutes() -> i64 {
    let mut zone = TIME_ZONE_INFORMATION::default();
    // SAFETY: the pointer is valid for the call
    let season = unsafe { GetTimeZoneInformation(&raw mut zone) };
    offset(season, zone.Bias, zone.StandardBias, zone.DaylightBias)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [S1-3] the season picks the bias, and the sign is turned to "positive east"
    #[test]
    fn the_season_picks_the_bias() {
        // Berlin: UTC+1, in summer UTC+2
        assert_eq!(offset(1, -60, 0, -60), 60);
        assert_eq!(offset(2, -60, 0, -60), 120);
        // Newfoundland in winter, and Vietnam without seasons
        assert_eq!(offset(1, 210, 0, -60), -210);
        assert_eq!(offset(0, -420, 0, -60), 420);
        // `TIME_ZONE_ID_INVALID`
        assert_eq!(offset(u32::MAX, -60, 0, -60), 0);
    }
}
