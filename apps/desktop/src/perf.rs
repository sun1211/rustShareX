//! The perf marks of the app (plan v6 card P2): named points in time, written when `SHAREX_PERF=1`.
//!
//! Original: none. The trace itself is `sx_kernel::observe::Perf` (convention §13: no user content, nothing measured or
//! written unless asked for). This module keeps one of it for the whole process and names the marks. A mark is a static name
//! and the milliseconds since `run` began: `[perf] +123.4ms tray_ready`; with `SHAREX_PERF_FILE` the same line is appended to
//! that file. The measurement harness (`cargo xtask resource`) takes the time of a mark from the moment it first sees the
//! line. Marks are compiled into the release build (plan decision D1); without `SHAREX_PERF=1` a mark costs one read of a
//! `OnceLock` and writes nothing.
//!
//! A mark that belongs to a state the user can reach again (`main_window_first_frame` after every show, `overlay_first_frame`
//! and `toast_first_frame` for every capture or toast) is written each time, so the harness reads the first line after the
//! event it started from. The first presented frame is taken at the end of the pass that drew it: the OS presents it a moment
//! later (one frame, about 8 to 16 ms).

use std::sync::OnceLock;
use sx_kernel::observe::Perf;

/// The one trace of the process, created by [`init`].
static PERF: OnceLock<Perf> = OnceLock::new();

/// The first line of `run`.
pub const MAIN_ENTERED: &str = "main_entered";
/// The kernel is composed.
pub const KERNEL_READY: &str = "kernel_ready";
/// The tray icon exists.
pub const TRAY_READY: &str = "tray_ready";
/// The window loop's creator has built the whole app.
pub const UI_READY: &str = "ui_ready";
/// The first pass that drew the main window after it was shown (at start, or after a second launch or a tray click).
pub const MAIN_WINDOW_FIRST_FRAME: &str = "main_window_first_frame";
/// The first pass that drew a region overlay window of a capture request.
pub const OVERLAY_FIRST_FRAME: &str = "overlay_first_frame";
/// The first pass that drew the content of a toast window after it opened.
pub const TOAST_FIRST_FRAME: &str = "toast_first_frame";
/// A second launch's arguments reached the running app.
pub const LAUNCH_RECEIVED: &str = "launch_received";
/// The OS reported a registered hotkey.
pub const HOTKEY_PRESSED: &str = "hotkey_pressed";

/// Creates the trace from `SHAREX_PERF` and `SHAREX_PERF_FILE`; called once, first thing in `run`.
pub fn init() {
    // A second call keeps the first trace and its start time
    PERF.get_or_init(Perf::from_env);
}

/// Writes the mark `name` when the trace is on; before [`init`] or with the trace off it does nothing.
pub fn mark(name: &'static str) {
    // No trace, no mark
    if let Some(perf) = PERF.get() {
        perf.mark(name);
    }
}
