//! Matching of scrolled frames (`$TS` `scrolling-capture/stitch.ts`, original `CombineImages`).

use crate::compare::{BYTES_PER_PIXEL, images_equal, rows_equal};
use sx_raster::RgbaImage;

/// Outcome of a scrolling capture (Original: `ScrollingCaptureStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollingCaptureStatus {
    /// Stitching failed.
    Failed,
    /// A best guess was used at least once.
    PartiallySuccessful,
    /// Every frame matched.
    Successful,
}

/// The options that influence stitching.
#[derive(Clone, Copy, Debug)]
pub struct StitchOptions {
    /// Original: `ScrollingCaptureOptions.AutoIgnoreBottomEdge` (default true).
    pub auto_ignore_bottom_edge: bool,
}

/// Matching state carried from frame to frame (the original's fields of the same names).
#[derive(Clone, Debug)]
pub struct StitchState {
    /// The stitched picture so far.
    pub result: Option<RgbaImage>,
    /// Outcome so far.
    pub status: ScrollingCaptureStatus,
    /// Length of the longest row match so far.
    pub best_match_count: usize,
    /// Frame row of the longest match.
    pub best_match_index: usize,
    /// Footer offset used with the longest match.
    pub best_ignore_bottom_offset: usize,
}

/// A state before any frame.
pub fn create_stitch_state() -> StitchState {
    StitchState {
        result: None,
        status: ScrollingCaptureStatus::Failed,
        best_match_count: 0,
        best_match_index: 0,
        best_ignore_bottom_offset: 0,
    }
}

/// Byte offset of a row start (signed: a row above the picture gives a negative offset that never matches).
fn row_offset(side_bytes: usize, row: i64, stride: usize) -> i64 {
    // Rows are counted from the top; the side bytes are skipped inside the row
    let side = i64::try_from(side_bytes).unwrap_or(i64::MAX);
    side.saturating_add(row.saturating_mul(i64::try_from(stride).unwrap_or(i64::MAX)))
}

/// The first `keep_rows` rows of `first` followed by `second_rows` rows of `second` from `second_from`.
fn join_rows(
    first: &RgbaImage,
    keep_rows: usize,
    second: &RgbaImage,
    second_from: usize,
    second_rows: usize,
    width: usize,
) -> Option<Vec<u8>> {
    // Rows are contiguous in RGBA data, so one block copy covers all of them
    let stride = width * BYTES_PER_PIXEL;
    let head = first.data().get(..keep_rows * stride)?;
    let tail = second
        .data()
        .get(second_from * stride..(second_from + second_rows) * stride)?;
    let mut data = Vec::with_capacity(head.len() + tail.len());
    data.extend_from_slice(head);
    data.extend_from_slice(tail);
    Some(data)
}

/// Original: `CombineImages(result, current)`. Returns the next state; `result` is `None` when no overlap was found
/// (status `Failed`), which ends the capture. A first frame becomes the result as is.
pub fn combine_frame(state: &StitchState, current: &RgbaImage, options: StitchOptions) -> StitchState {
    // 1. The first frame starts the result
    let Some(result) = state.result.as_ref() else {
        return StitchState {
            result: Some(current.clone()),
            status: ScrollingCaptureStatus::Successful,
            ..state.clone()
        };
    };
    let failed = |s: &StitchState| StitchState {
        result: None,
        status: ScrollingCaptureStatus::Failed,
        ..s.clone()
    };
    // Frames of another width cannot be stitched
    if result.width() != current.width() {
        return failed(state);
    }
    let width = current.width() as usize;
    let height = current.height() as usize;
    // 2. Search window: ignore the sides (scroll bars, shadows) and compare the rest of each row
    let match_limit = height / 2;
    let ignore_side_offset = (width / 20).max(50).min(width / 3);
    let compare_length = BYTES_PER_PIXEL * (width - ignore_side_offset * 2);
    let side_bytes = BYTES_PER_PIXEL * ignore_side_offset;
    let stride = width * BYTES_PER_PIXEL;
    let result_height = result.height() as usize;
    let ignore_bottom_max = height / 3;
    let mut ignore_bottom = (height / 10).max(50);
    let (mut best_count, mut best_index, mut best_ignore) = (
        state.best_match_count,
        state.best_match_index,
        state.best_ignore_bottom_offset,
    );
    // 3. Sticky footer: rows at the bottom identical in both images do not scroll; skip them plus the first differing one
    // Only when automatic footer detection is on
    if options.auto_ignore_bottom_edge {
        // Walk up from the bottom row
        for i in 0..=ignore_bottom_max {
            // The first row pair that differs ends the footer
            let a = row_offset(side_bytes, result_height as i64 - 1 - i as i64, stride);
            let b = row_offset(side_bytes, height as i64 - 1 - i as i64, stride);
            // A differing pair ends the footer
            if !rows_equal(result, a, current, b, compare_length) {
                ignore_bottom += i;
                break;
            }
        }
        // Never go below what worked before
        ignore_bottom = ignore_bottom.max(best_ignore);
    }
    ignore_bottom = ignore_bottom.min(ignore_bottom_max);
    // The row of the result where matching starts (counted from the bottom, minus the ignored footer)
    let rect_bottom = result_height as i64 - ignore_bottom as i64 - 1;
    let mut match_count = 0_usize;
    let mut match_index = 0_usize;
    // 4. For every row of the new frame (bottom up), count how many rows above it also equal the result's rows above rect_bottom
    let mut current_y = height;
    // Candidates run bottom up until a run is long enough
    while current_y > 0 && match_count < match_limit {
        current_y -= 1;
        let mut run = 0_usize;
        // Count consecutive equal rows going upwards from this candidate
        while current_y >= run && run < match_limit {
            let a = row_offset(side_bytes, rect_bottom - run as i64, stride);
            let b = row_offset(side_bytes, (current_y - run) as i64, stride);
            // Stop at the first row pair that differs
            if !rows_equal(result, a, current, b, compare_length) {
                break;
            }
            run += 1;
        }
        // Keep the longest run (first found wins ties, i.e. the lowest position)
        if run > match_count {
            match_count = run;
            match_index = current_y;
        }
    }
    // 5. No match now but one earlier: assume the page scrolled by the same amount (best guess)
    let mut best_guess = false;
    // The previous best match is the fallback when this frame has none
    if match_count == 0 && best_count > 0 {
        match_count = best_count;
        match_index = best_index;
        ignore_bottom = best_ignore;
        best_guess = true;
    }
    // Something matched (now or by guess): attach the new rows
    if match_count > 0 {
        // The new part of the frame starts right below the matched row
        let match_height = height.saturating_sub(match_index + 1);
        // Nothing to attach when the match is the last row
        if match_height > 0 {
            // Remember the strongest match for later best guesses
            if match_count > best_count {
                best_count = match_count;
                best_index = match_index;
                best_ignore = ignore_bottom;
            }
            // 6. New result = old result without the ignored footer + the new rows of the frame
            let keep_rows = result_height.saturating_sub(ignore_bottom);
            let joined = join_rows(result, keep_rows, current, match_index + 1, match_height, width)
                .and_then(|data| {
                    RgbaImage::new(
                        current.width(),
                        u32::try_from(keep_rows + match_height).ok()?,
                        data,
                    )
                    .ok()
                });
            // Only when the joined image could be built
            if let Some(image) = joined {
                // A best guess marks the capture partially successful; a clean match never downgrades that
                let status = if best_guess {
                    ScrollingCaptureStatus::PartiallySuccessful
                } else if state.status == ScrollingCaptureStatus::PartiallySuccessful {
                    state.status
                } else {
                    ScrollingCaptureStatus::Successful
                };
                // Hand back the extended result
                return StitchState {
                    result: Some(image),
                    status,
                    best_match_count: best_count,
                    best_match_index: best_index,
                    best_ignore_bottom_offset: best_ignore,
                };
            }
        }
    }
    // 7. Nothing to attach: the capture ends as failed
    StitchState {
        best_match_count: best_count,
        best_match_index: best_index,
        best_ignore_bottom_offset: best_ignore,
        ..failed(state)
    }
}

/// The loop of `ScrollingCaptureManager.StartCapture` without its scrolling and timing: feed frames, ask for the result.
pub struct ScrollingStitcher {
    options: StitchOptions,
    state: StitchState,
    previous: Option<RgbaImage>,
}

impl ScrollingStitcher {
    /// A stitcher with no frames yet.
    pub fn new(options: StitchOptions) -> Self {
        Self {
            options,
            state: create_stitch_state(),
            previous: None,
        }
    }

    /// True when the frame equals the previous one: the page cannot scroll further (original: `CompareLastTwoImages`).
    pub fn is_end(&self, frame: &RgbaImage) -> bool {
        images_equal(Some(frame), self.previous.as_ref())
    }

    /// Adds the frame to the result; false when stitching failed and the capture must stop.
    pub fn add(&mut self, frame: &RgbaImage) -> bool {
        let next = combine_frame(&self.state, frame, self.options);
        let ok = next.result.is_some();
        // A failed combination keeps what was stitched so far (the original keeps the old result and breaks)
        self.state = if ok {
            next
        } else {
            StitchState {
                result: self.state.result.take(),
                ..next
            }
        };
        self.previous = Some(frame.clone());
        ok
    }

    /// The stitched picture so far.
    pub fn result(&self) -> Option<&RgbaImage> {
        self.state.result.as_ref()
    }

    /// Outcome so far.
    pub fn status(&self) -> ScrollingCaptureStatus {
        self.state.status
    }
}
