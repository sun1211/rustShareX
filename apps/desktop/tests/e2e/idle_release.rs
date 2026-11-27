//! Port of `$TS` `apps/desktop/e2e/idle-release.test.ts` (F-PIPE-06, F-RGN-01, F-TASK-10, PERF-SOAK): memory given back after
//! a burst of work. The `$TS` mechanisms replace an Electron utility process and two web pages after an idle delay; the Rust app
//! has no such process or pages, and its recycle switches (`SHAREX_E2E_IMAGING_RECYCLE_MS`, `SHAREX_E2E_OVERLAY_REFRESH_MS`,
//! `SHAREX_E2E_TOAST_REFRESH_MS`) are read but not consumed by anything, so every case is `#[ignore]`d.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-PIPE-06][PERF-SOAK] after work and the idle delay the imaging process is a new one, and the next capture is saved
#[test]
#[ignore = "the Rust app has no imaging process to recycle; the soak check of the capture path is B-52"]
fn after_work_and_the_idle_delay_the_imaging_process_is_a_new_one_and_the_next_capture_is_saved() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-PIPE-06][PERF-SOAK] an idle process that never worked is kept
#[test]
#[ignore = "the Rust app has no imaging process to recycle; the soak check of the capture path is B-52"]
fn an_idle_process_that_never_worked_is_kept() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-RGN-01][PERF-SOAK] an overlay that showed a frame is made again after the idle delay, and the next region capture works on the new page
#[test]
#[ignore = "needs the region overlay: B-12 (blocked on OI-B1)"]
fn an_overlay_that_showed_a_frame_is_made_again_after_the_idle_delay_and_the_next_region_capture_works_on_the_new_page()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-RGN-01][PERF-SOAK] without the hook an E2E run never refreshes the overlay
#[test]
#[ignore = "needs the region overlay: B-12 (blocked on OI-B1)"]
fn without_the_hook_an_e2e_run_never_refreshes_the_overlay() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-10][PERF-SOAK] after a toast and the idle delay the toast page is a new process, and the next toast shows on it
#[test]
#[ignore = "the Rust toast is one egui window, not a web page to recreate; the soak check is B-52"]
fn after_a_toast_and_the_idle_delay_the_toast_page_is_a_new_process_and_the_next_toast_shows_on_it() {
    panic!("not ported yet: see the ignore reason");
}
