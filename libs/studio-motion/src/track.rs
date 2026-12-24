//! Reading the telemetry at any moment: place, shape and visibility of the recorded cursor.

use sx_cursor_telemetry::{CursorShape, Interaction, Sample};

/// The samples up to and including `time`.
pub(crate) fn until(samples: &[Sample], time: f64) -> &[Sample] {
    let count = samples.partition_point(|sample| sample.time_ms <= time);
    samples.get(..count).unwrap_or_default()
}

/// The place of the cursor at `time`, on a straight line between two samples.
pub(crate) fn place_at(samples: &[Sample], time: f64) -> Option<(f64, f64)> {
    let before = until(samples, time);
    let next = samples.get(before.len());
    // Between two samples, or at the first or last one
    match (before.last(), next) {
        (Some(a), Some(b)) => {
            // Share of the way: (t - a) / (b - a)
            let share = (time - a.time_ms) / (b.time_ms - a.time_ms);
            Some((a.cx + (b.cx - a.cx) * share, a.cy + (b.cy - a.cy) * share))
        }
        (Some(only), None) | (None, Some(only)) => Some((only.cx, only.cy)),
        (None, None) => None,
    }
}

/// The shape at `time`: the last recorded one. A press can carry the shape of the moment before it, so its shape does not count.
pub(crate) fn shape_at(samples: &[Sample], time: f64) -> CursorShape {
    until(samples, time)
        .iter()
        .rev()
        .filter(|sample| !sample.interaction.is_some_and(Interaction::is_press))
        .find_map(|sample| sample.cursor_shape)
        .unwrap_or(CursorShape::Arrow)
}

/// Whether the system showed the cursor at `time`; it does until a sample says otherwise.
pub(crate) fn visible_at(samples: &[Sample], time: f64) -> bool {
    until(samples, time)
        .iter()
        .rev()
        .find_map(|sample| sample.cursor_visible)
        .unwrap_or(true)
}
