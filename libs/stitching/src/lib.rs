//! Stitching of scrolled capture frames and of multi-display frames.
//!
//! Original: `ScrollingCaptureManager.CombineImages` and the loop around it. Ported from `$TS`
//! `packages/core/src/features/scrolling-capture/{compare,stitch,status}.ts` and the display-frame stitcher. The result
//! grows by the part of each new frame that is not already in it; the overlap is found by matching rows, ignoring the
//! sides (scroll bars) and the bottom (sticky footers). Pure pixels in, pixels out: scrolling and timing are the
//! platform's job.
#![forbid(unsafe_code)]

mod compare;
mod displays;
mod service;
mod stitch;

pub use compare::{BYTES_PER_PIXEL, images_equal, rows_equal};
pub use displays::{DisplayFrame, FrameBounds, JoinedFrames, stitch_frames};
pub use service::{
    HostError, ScrollMethod, ScrollingCapture, ScrollingEvent, ScrollingHost, ScrollingMessage,
    ScrollingOptions, ScrollingState, ScrollingTarget, StopHandle,
};
pub use stitch::{
    ScrollingCaptureStatus, ScrollingStitcher, StitchOptions, StitchState, combine_frame, create_stitch_state,
};
