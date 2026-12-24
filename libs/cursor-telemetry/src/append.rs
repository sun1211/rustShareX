//! The telemetry of two recordings that became one.

use crate::sample::Sample;

/// The samples of `first` followed by those of `second`, which starts at `offset_ms`. The picture of the second one covers `share` of
/// the width and the height, in the middle; so do its positions.
pub fn append(first: Vec<Sample>, second: &[Sample], offset_ms: f64, share: (f64, f64)) -> Vec<Sample> {
    let mut all = first;
    // The recorder may have written a little longer than the video runs
    all.retain(|sample| sample.time_ms < offset_ms);
    // The middle stays the middle
    let place = |position: f64, share: f64| 0.5 + (position - 0.5) * share;
    all.extend(second.iter().map(|sample| Sample {
        time_ms: sample.time_ms + offset_ms,
        cx: place(sample.cx, share.0),
        cy: place(sample.cy, share.1),
        ..*sample
    }));
    all
}
