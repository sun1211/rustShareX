//! Reading the system cursor on macOS keeps no memory.
//!
//! `NSCursor.currentSystemCursor` hands out new pictures of the cursor (over 1 MB) at every call, and Cocoa frees them when the
//! autorelease pool around the call ends. A worker thread has none, so every capture kept its pictures until the thread ended.
//! A file of its own, with one test: it counts the memory of the whole process, so no other test may run beside it.
//! Needs a macOS desktop session. Run: `cargo test -p sx-platform --features native-tests --test native_macos_cursor`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_platform::capture::CursorSource;
use sx_platform::native::macos::MacPlatform;

/// The bytes the program has asked `malloc` for and not given back.
fn bytes_in_use() -> usize {
    // SAFETY: all-zero is a valid value of a struct of four counters
    let mut stats: libc::malloc_statistics_t = unsafe { std::mem::zeroed() };
    // SAFETY: a null zone asks for the sum of all zones; `stats` is a valid place for the answer
    unsafe { libc::malloc_zone_statistics(std::ptr::null_mut(), &mut stats) };
    stats.size_in_use
}

/// Covers: [F-CAP-14] thirty reads on a worker thread leave less behind than the pictures of one read.
#[test]
fn reading_the_cursor_on_a_worker_thread_keeps_no_memory() {
    // SAFETY: the test only needs the application object to exist (the cursors have no picture without it); it is not used
    let mtm = unsafe { objc2::MainThreadMarker::new_unchecked() };
    let _app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    std::thread::spawn(|| {
        // The first read fills the caches of the system
        let first = MacPlatform.snapshot().unwrap();
        assert!(first.is_some(), "no cursor on this display: nothing was measured");
        let _ = MacPlatform.shape();
        let before = bytes_in_use();
        // Both ways the app reads it: the picture for a capture, the shape for a recording
        for _ in 0..30 {
            drop(MacPlatform.snapshot());
            let _ = MacPlatform.shape();
        }
        let kept = bytes_in_use().saturating_sub(before);
        assert!(kept < 1_000_000, "30 reads kept {kept} bytes");
    })
    .join()
    .unwrap();
}
