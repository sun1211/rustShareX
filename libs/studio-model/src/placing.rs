//! Blocks that share a row of the timeline without overlapping: zooms, speed changes, annotations and sounds.
//!
//! Original: none (deviation X19, plan v8 U-13).

use crate::read::Span;

/// Shortest block, clips included (`$RL` `timeline/core/time.ts`, decision D18).
pub const MIN_BLOCK_MS: i64 = 100;
/// Longest block that is added without a length of its own (`$RL` `timeline/core/time.ts`).
const MAX_USUAL_MS: i64 = 30_000;
/// A new block covers this part of the timeline.
const USUAL_PART: f64 = 0.05;
/// Length of a new block on an empty timeline.
const EMPTY_USUAL_MS: i64 = 1000;

/// One end of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    /// Where it starts.
    Start,
    /// Where it ends.
    End,
}

/// Why a block did not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlaceError {
    /// Another block is there.
    #[error("there is no space for it here")]
    NoSpace,
    /// The value does not exist.
    #[error("this value is not offered")]
    BadValue,
    /// No block has this name.
    #[error("the block is gone")]
    Missing,
    /// The clips show footage from different places, or play differently.
    #[error("the clips cannot be one")]
    NotAlike,
}

/// Length of a new block on a timeline of `total_ms`.
pub fn usual_length(total_ms: i64) -> i64 {
    // Nothing to take a part of
    if total_ms <= 0 {
        return EMPTY_USUAL_MS;
    }
    ((total_ms as f64 * USUAL_PART).round() as i64).clamp(MIN_BLOCK_MS, MAX_USUAL_MS)
}

/// `prefix-1`, `prefix-2`, …: the first name that is free.
pub(crate) fn new_id<'a>(prefix: &str, used: impl Iterator<Item = &'a str>) -> String {
    let used: Vec<&str> = used.collect();
    let mut number = 1;
    // A list of n names leaves one of the first n + 1 free
    while used.contains(&format!("{prefix}-{number}").as_str()) {
        number += 1;
    }
    format!("{prefix}-{number}")
}

/// The free stretch of a row around `at`; `None` when a block other than `except` covers it.
fn free_around<T: Span>(list: &[T], track: u32, except: &str, at: i64, total_ms: i64) -> Option<(i64, i64)> {
    let (mut from, mut to) = (0, total_ms);
    // Every other block of the row cuts the stretch on its side
    for block in list {
        let (start, end) = block.span();
        // Other rows do not matter, nor does the block that moves
        if block.track() != track || block.id() == except {
            continue;
        }
        // Before, after, or right here
        if end <= at {
            from = from.max(end);
        } else if start > at {
            to = to.min(start);
        } else {
            // A block lies here
            return None;
        }
    }
    (from <= at && at < to).then_some((from, to))
}

/// Where a new block of `length` goes when it starts at `at`: shorter when the next block is near.
pub(crate) fn room_for<T: Span>(
    list: &[T],
    track: u32,
    at: i64,
    length: i64,
    total_ms: i64,
) -> Result<(i64, i64), PlaceError> {
    let (_, to) = free_around(list, track, "", at, total_ms).ok_or(PlaceError::NoSpace)?;
    let end = to.min(at + length);
    // Too little to be a block
    if end - at < MIN_BLOCK_MS {
        return Err(PlaceError::NoSpace);
    }
    Ok((at, end))
}

/// The first row with room for a new block at `at`; behind the last used row there always is some.
pub(crate) fn room_on_any_track<T: Span>(
    list: &[T],
    at: i64,
    length: i64,
    total_ms: i64,
) -> Result<(u32, (i64, i64)), PlaceError> {
    let rows = list.iter().map(|block| block.track() + 1).max().unwrap_or(0);
    let whole = length.min(total_ms - at);
    // Room for all of it counts; the new row at the end has it unless the timeline is over
    for track in 0..=rows {
        // Some other block is in the way here
        if let Ok(span) = room_for(list, track, at, length, total_ms)
            && span.1 - span.0 >= whole
        {
            // The first row that has it
            return Ok((track, span));
        }
    }
    Err(PlaceError::NoSpace)
}

/// Moves a block to `start`, up to its neighbours. On another row it needs room for its whole length.
pub(crate) fn move_block<T: Span>(
    list: &mut [T],
    id: &str,
    start: i64,
    track: Option<u32>,
    total_ms: i64,
) -> Result<(), PlaceError> {
    let block = list
        .iter()
        .find(|block| block.id() == id)
        .ok_or(PlaceError::Missing)?;
    let (old, end) = block.span();
    let length = end - old;
    let last = (total_ms.max(end) - length).max(0);
    let track = track.unwrap_or(block.track());
    // On its own row the neighbours stop it, on another one it must fit where it is dropped
    let (from, to) = if track == block.track() {
        free_around(list, track, id, old, total_ms.max(end)).ok_or(PlaceError::NoSpace)?
    } else {
        let at = start.clamp(0, last);
        let free = free_around(list, track, id, at, total_ms.max(end)).ok_or(PlaceError::NoSpace)?;
        // The next block begins too early
        if free.1 - at < length {
            return Err(PlaceError::NoSpace);
        }
        free
    };
    let start = start.min(to - length).max(from);
    // Found above
    if let Some(block) = list.iter_mut().find(|block| block.id() == id) {
        block.set_track(track);
        let (first, last) = block.span_mut();
        (*first, *last) = (start, start + length);
    }
    Ok(())
}

/// Moves one end of a block to `at`, up to the neighbour and not below the shortest length.
pub(crate) fn resize_block<T: Span>(
    list: &mut [T],
    id: &str,
    edge: Edge,
    at: i64,
    total_ms: i64,
) -> Result<(), PlaceError> {
    let block = list
        .iter()
        .find(|block| block.id() == id)
        .ok_or(PlaceError::Missing)?;
    let (start, end) = block.span();
    let (from, to) =
        free_around(list, block.track(), id, start, total_ms.max(end)).ok_or(PlaceError::NoSpace)?;
    // Found above
    if let Some(block) = list.iter_mut().find(|block| block.id() == id) {
        let (first, last) = block.span_mut();
        // The other end stays
        match edge {
            Edge::Start => *first = at.min(end - MIN_BLOCK_MS).max(from),
            Edge::End => *last = at.max(start + MIN_BLOCK_MS).min(to),
        }
    }
    Ok(())
}

/// Takes a block away; `false` when there is none of this name.
pub(crate) fn remove_block<T: Span>(list: &mut Vec<T>, id: &str) -> bool {
    let before = list.len();
    list.retain(|block| block.id() != id);
    list.len() < before
}
