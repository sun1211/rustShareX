//! The effect-preview worker of the editor starts its thread with the first request, not with the editor (plan v6 card C4:
//! "effects-browser (`editor-effect-preview`) threads start on first use"). It is the only test of this file, so the threads
//! of other tests cannot disturb the count.
//!
//! Covers: [C4-5]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;
use sx_feature_editor::effects_browser::PreviewWorker;
use sx_platform::native::memory::threads::thread_names;
use sx_raster::RgbaImage;

/// How many threads of this process are named like the preview worker.
fn preview_threads() -> usize {
    // Linux keeps the first 15 bytes of a thread name
    let name = if cfg!(target_os = "linux") {
        "editor-effect-p"
    } else {
        "editor-effect-preview"
    };
    thread_names().iter().filter(|n| *n == name).count()
}

/// Covers: [C4-5] a new worker has no thread; the first request starts it, and it answers.
#[test]
fn the_preview_thread_starts_with_the_first_request() {
    let worker = PreviewWorker::default();
    // Built, never asked: no thread
    assert_eq!(preview_threads(), 0, "the thread started with the worker");
    let image = RgbaImage::new(8, 8, vec![100; 8 * 8 * 4]).unwrap();
    let mut values = sx_sharex_json::Object::new();
    values.insert("amount", sx_sharex_json::Value::from(30_i64));
    worker.submit("brightness", &image, "brightness", &values);
    // The request is answered, so the thread exists and works
    assert!(worker.wait(Duration::from_secs(10)).is_some(), "no answer");
    assert_eq!(preview_threads(), 1);
}
