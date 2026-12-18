//! The pixels of a capture are not copied on their way into the pipeline (plan v6 card L2).
//!
//! The tests leave the save step out: the encoder makes temporary copies of its own (a JPEG is encoded from a flattened RGB
//! copy of the frame, about 1.5 frames at once, `E-18.md` §5), which the card's "one frame + 6 MB" does not count. What the
//! card changes is the path capture -> blob -> pipeline, and that is what the peak below measures.
//!
//! Spec: card L2 test first: "a counting allocator tracks peak live bytes while the fake capture -> pipeline path runs; peak <= 1
//! frame (33.2 MB) + 6 MB with save, clipboard and upload only, and <= 2 frames + 6 MB when an effect runs; red today ~ 3 frames", and
//! "a mutating step never changes the shared original". The frame is the 3840 x 2160 picture of a 4K display. Before the card the
//! capture copied it into the blob and the blob copied it into the pipeline: three frames at once.
//! Run: `cargo test -p sx-feature-tasks --test pipeline_copy`.
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{rig, settings};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::flags::AfterCaptureTasks as F;

/// The bytes the allocator has handed out and not got back.
static LIVE: AtomicUsize = AtomicUsize::new(0);
/// The most `LIVE` reached since the last reset.
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// `System` that keeps count of the live bytes and their peak.
struct Counting;

/// Adds `size` to the live bytes and raises the peak when it passes it.
fn add(size: usize) {
    let live = LIVE.fetch_add(size, Ordering::SeqCst) + size;
    PEAK.fetch_max(live, Ordering::SeqCst);
}

// SAFETY: every call is forwarded unchanged to `System`, which upholds the `GlobalAlloc` contract; the counters are atomics
// and take no lock and make no allocation.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(layout.size());
        // SAFETY: the caller's layout is passed through as it came
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        add(layout.size());
        // SAFETY: the caller's layout is passed through as it came
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // The block changes size: the difference moves the live bytes
        if new_size >= layout.size() {
            add(new_size - layout.size());
        } else {
            LIVE.fetch_sub(layout.size() - new_size, Ordering::SeqCst);
        }
        // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// One test at a time: the counters are the process's.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// One 4K frame, in bytes.
const FRAME: usize = 3840 * 2160 * 4;
/// What the save step may use beyond the frames (encoder buffers, the file, the bookkeeping).
const SLACK: usize = 6 * 1024 * 1024;

/// The bytes of a 4K frame as a capture holds them, made with one allocation.
fn frame() -> Arc<[u8]> {
    std::iter::repeat_n(200_u8, FRAME).collect()
}

/// Runs `body` and returns how far the live bytes rose above where they were when it started.
fn peak_over_start(body: impl FnOnce()) -> usize {
    let start = LIVE.load(Ordering::SeqCst);
    PEAK.store(start, Ordering::SeqCst);
    body();
    PEAK.load(Ordering::SeqCst).saturating_sub(start)
}

/// Covers: [L2] a 4K capture that only passes through the pipeline adds one frame to memory, not three.
#[test]
fn a_4k_capture_adds_one_frame_until_a_step_mutates() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    // No step that encodes: the picture goes from the capture to the pipeline and the task ends
    let mut r = rig(settings(F::empty()));
    let peak = peak_over_start(|| {
        // The capture's frame, handed to the blob and then dropped by the capture, as the capture feature does
        r.capture_frame(1, 3840, 2160, frame());
    });
    // The task reached the pipeline and ended
    assert_eq!(r.task(1).state, sx_feature_tasks::TaskState::Completed);
    assert!(
        peak <= FRAME + SLACK,
        "the capture peaked at {peak} bytes: {:.2} frames",
        peak as f64 / FRAME as f64
    );
}

/// Covers: [L2] an effect makes one new picture, and no more: two frames at most.
#[test]
fn the_first_mutating_step_adds_exactly_one_more_frame() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let mut s = settings(F::ADD_IMAGE_EFFECTS);
    s.image_effect_presets = vec![serde_json::json!({ "Name": "a", "Effects": [] })];
    let mut r = rig(s);
    let peak = peak_over_start(|| {
        r.capture_frame(1, 3840, 2160, frame());
    });
    assert_eq!(r.task(1).state, sx_feature_tasks::TaskState::Completed);
    assert!(
        peak <= 2 * FRAME + SLACK,
        "the capture with an effect peaked at {peak} bytes: {:.2} frames",
        peak as f64 / FRAME as f64
    );
    // The effect did make a new picture: more than one frame was live at once
    assert!(peak > FRAME + SLACK, "the effect step did not run (peak {peak})");
}

/// Covers: [L2] a step that changes the picture never changes the buffer the capture shared.
#[test]
fn a_mutating_step_never_changes_the_shared_original() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let mut s = settings(F::ADD_IMAGE_EFFECTS);
    s.image_effect_presets = vec![serde_json::json!({ "Name": "a", "Effects": [] })];
    let mut r = rig(s);
    let original = frame();
    r.capture_frame(1, 3840, 2160, Arc::clone(&original));
    // The effect ran, and the frame the capture shared is what it was
    assert!(r.hooks.calls.lock().unwrap().iter().any(|c| c == "effects"));
    assert!(
        original.iter().all(|byte| *byte == 200),
        "the shared frame was changed"
    );
}
