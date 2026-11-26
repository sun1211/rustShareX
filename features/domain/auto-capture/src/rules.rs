//! Pure rules of auto capture. Original: `AutoCaptureWindow` timer. Ported from: `$TS packages/core/src/services/
//! auto-capture-service.ts` (`snapshot`, `loop`, `configure`).

use crate::model::Region;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::shared::task_list::{TaskList, TaskPhase};

/// The first shot comes one second after Start.
pub const FIRST_DELAY_MS: u64 = 1000;
/// A busy task queue postpones the shot by one second.
pub const RETRY_DELAY_MS: u64 = 1000;
/// The countdown moves in steps of this many milliseconds.
pub const STEP_MS: u64 = 100;
/// The repeat delay never goes below this many milliseconds.
pub const MIN_DELAY_MS: u64 = 100;
/// The repeat time the window accepts, in seconds.
pub const REPEAT_RANGE: (f64, f64) = (1.0, 86_400.0);

/// The time left before the next shot, as the window shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Countdown {
    /// Seconds until the next shot, rounded up.
    pub seconds_left: u64,
    /// The part of the interval that has passed, 0..=100.
    pub percent: f64,
}

/// Keeps the repeat time inside 1..=86400 seconds; `None` for NaN or infinity (not a time).
pub fn clamp_repeat(seconds: f64) -> Option<f64> {
    // A non-finite value cannot be clamped into a meaningful time.
    if !seconds.is_finite() {
        return None;
    }
    Some(seconds.clamp(REPEAT_RANGE.0, REPEAT_RANGE.1))
}

/// Milliseconds from the end of one shot to the next: the repeat time, at least 100 ms.
pub fn next_delay_ms(repeat_time: f64) -> u64 {
    // A broken value falls back to the floor instead of a huge or negative delay.
    if !repeat_time.is_finite() || repeat_time <= 0.0 {
        return MIN_DELAY_MS;
    }
    // Seconds to milliseconds, rounded; the cast is exact because the value is positive and small after clamping.
    let ms = (repeat_time.min(REPEAT_RANGE.1) * 1000.0).round() as u64;
    ms.max(MIN_DELAY_MS)
}

/// The countdown for an interval of `interval_ms` of which `elapsed_ms` have passed.
pub fn countdown(interval_ms: u64, elapsed_ms: u64) -> Countdown {
    let left = interval_ms.saturating_sub(elapsed_ms);
    // Nothing counts down over an empty interval.
    let percent = if interval_ms == 0 {
        0.0
    } else {
        // The part already passed, never above 100.
        ((interval_ms - left) as f64 / interval_ms as f64 * 100.0).min(100.0)
    };
    Countdown {
        seconds_left: left.div_ceil(1000),
        percent,
    }
}

/// The after-capture tasks of a run: nobody is there to annotate, so `AnnotateImage` is removed.
pub fn run_flags(bits: u32) -> u32 {
    (AfterCaptureTasks::from_bits_truncate(bits) - AfterCaptureTasks::ANNOTATE_IMAGE).bits()
}

/// Whether tasks are still running or waiting (uploads pending).
pub fn is_busy(tasks: &TaskList) -> bool {
    tasks
        .rows
        .iter()
        .any(|row| matches!(row.phase, TaskPhase::Queued | TaskPhase::Running))
}

/// A region the user drew: usable ones are kept, anything else is refused.
pub fn accept_region(region: Region) -> Option<Region> {
    region.is_usable().then_some(region)
}
