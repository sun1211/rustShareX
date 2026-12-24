//! From timeline time to recording time and back, and the order of the clips.

use crate::regions::{Clip, Trim};

/// One moment in the three times there are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// In the finished video.
    pub output_ms: f64,
    /// On the timeline; differs from the video where a speed region is.
    pub timeline_ms: f64,
    /// In the recording.
    pub source_ms: f64,
}

/// The clips by their place on the timeline.
pub(crate) fn sorted(clips: &[Clip]) -> Vec<&Clip> {
    let mut list: Vec<&Clip> = clips.iter().collect();
    list.sort_by_key(|clip| clip.start_ms);
    list
}

/// The moment of the recording shown at timeline time `t`. Outside every clip it is the nearest clip edge.
pub fn timeline_to_source(t: i64, clips: &[Clip]) -> i64 {
    let ordered = sorted(clips);
    // Inside a clip: source = source start + time since the clip's start x speed
    if let Some(clip) = ordered
        .iter()
        .find(|clip| (clip.start_ms..clip.end_ms).contains(&t))
    {
        // Rounded to the whole millisecond the seek uses
        return (clip.source_start() as f64 + (t - clip.start_ms) as f64 * clip.safe_speed()).round() as i64;
    }
    let edges = ordered.iter().flat_map(|clip| {
        [
            (clip.start_ms, clip.source_start()),
            (clip.end_ms, clip.source_end()),
        ]
    });
    nearest(t, edges)
}

/// The timeline time of a moment of the recording. For a moment that is cut away it is the nearest clip edge.
pub fn source_to_timeline(source: i64, clips: &[Clip]) -> i64 {
    let ordered = sorted(clips);
    let inside = |clip: &&&Clip| (clip.source_start()..clip.source_end()).contains(&source);
    // Inside a clip: time = clip start + source time since the clip's source start / speed
    if let Some(clip) = ordered.iter().find(inside) {
        return (clip.start_ms as f64 + (source - clip.source_start()) as f64 / clip.safe_speed()).round()
            as i64;
    }
    let edges = ordered.iter().flat_map(|clip| {
        [
            (clip.source_start(), clip.start_ms),
            (clip.source_end(), clip.end_ms),
        ]
    });
    nearest(source, edges)
}

/// The second value of the pair whose first value is closest to `at`; the first of equals wins. Without pairs time is
/// the same on both sides.
fn nearest(at: i64, pairs: impl Iterator<Item = (i64, i64)>) -> i64 {
    pairs
        .min_by_key(|(from, _)| (at - from).abs())
        .map_or(at, |(_, to)| to)
}

/// The clip under timeline time `t`.
pub fn clip_at(t: i64, clips: &[Clip]) -> Option<&Clip> {
    clips
        .iter()
        .find(|clip| (clip.start_ms..clip.end_ms).contains(&t))
}

/// Length of the timeline: the end of the last clip, or the whole recording when there are no clips.
pub fn timeline_duration(clips: &[Clip], source_duration_ms: i64) -> i64 {
    clips
        .iter()
        .map(|clip| clip.end_ms)
        .max()
        .unwrap_or(source_duration_ms)
        .max(0)
}

/// Puts the clips one after the other without gaps. Each keeps its length and the footage it shows.
pub fn pack_gaps(clips: &[Clip]) -> Vec<Clip> {
    pack(sorted(clips).into_iter().cloned().collect())
}

/// [`pack_gaps`] in the order of the list, whatever the places say.
pub(crate) fn pack(mut clips: Vec<Clip>) -> Vec<Clip> {
    let mut cursor = 0;
    // Every clip starts where the one before it ends
    for clip in &mut clips {
        // A clip that moves must first remember where its footage starts
        if clip.start_ms != cursor {
            clip.source_start_ms = Some(clip.source_start());
        }
        clip.end_ms += cursor - clip.start_ms;
        clip.start_ms = cursor;
        cursor = clip.end_ms;
    }
    clips
}

/// The parts of the recording that no clip shows.
pub fn clips_to_trims(clips: &[Clip], total_ms: i64) -> Vec<Trim> {
    // No clips means nothing was cut yet
    if clips.is_empty() {
        return Vec::new();
    }
    let kept = clips
        .iter()
        .map(|clip| (clip.source_start(), clip.source_end()))
        .collect();
    uncovered(kept, total_ms)
        .into_iter()
        .enumerate()
        .map(|(index, (start_ms, end_ms))| Trim {
            id: format!("trim-gap-{}", index + 1),
            start_ms,
            end_ms,
        })
        .collect()
}

/// The parts of the recording that no trim removes, as clips at normal speed.
pub fn trims_to_clips(trims: &[Trim], total_ms: i64) -> Vec<Clip> {
    let removed = trims.iter().map(|trim| (trim.start_ms, trim.end_ms)).collect();
    uncovered(removed, total_ms)
        .into_iter()
        .enumerate()
        .map(|(index, (start_ms, end_ms))| Clip {
            id: format!("clip-{}", index + 1),
            start_ms,
            end_ms,
            ..Clip::default()
        })
        .collect()
}

/// What `spans` leave free between 0 and `total_ms`.
fn uncovered(mut spans: Vec<(i64, i64)>, total_ms: i64) -> Vec<(i64, i64)> {
    spans.retain(|(start, end)| end > start);
    spans.sort_unstable();
    // The end of the recording closes the last gap
    spans.push((total_ms, total_ms));
    let mut cursor = 0;
    let mut free = Vec::new();
    // Walk along the recording and note each stretch before the next span
    for (start, end) in spans {
        // Overlapping spans leave nothing between them
        if start > cursor {
            free.push((cursor, start.min(total_ms)));
        }
        cursor = cursor.max(end);
    }
    free
}
