//! `Clock` and `Random` (architect §7.11): the only sources of wall-clock time and entropy for libraries.
//!
//! Original: `DateTime.Now` and `Random` use in `NameParser` and `TaskHelpers`.

/// Wall-clock time.
pub trait Clock: Send + Sync {
    /// Milliseconds since the Unix epoch, UTC.
    fn now_ms(&self) -> u64;
    /// Local offset from UTC in minutes (positive east).
    fn utc_offset_minutes(&self) -> i32;
}

/// Random bytes.
pub trait Random: Send + Sync {
    /// Fills `buf` with random bytes.
    fn fill(&self, buf: &mut [u8]);
}

/// The system clock. The UTC offset is the OS time zone where a native reader exists (macOS); the other systems report
/// 0 (UTC) until their native card reads the time zone.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        // A clock before 1970 reads as 0.
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }

    fn utc_offset_minutes(&self) -> i32 {
        local_utc_offset_minutes()
    }
}

/// macOS: the zone the user chose in System Settings, so a date-time file name shows local time.
#[cfg(target_os = "macos")]
fn local_utc_offset_minutes() -> i32 {
    crate::native::macos::local_utc_offset_minutes()
}

/// Elsewhere no native reader exists yet: UTC.
#[cfg(not(target_os = "macos"))]
fn local_utc_offset_minutes() -> i32 {
    0
}
