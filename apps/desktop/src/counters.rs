//! The counters the e2e suites read through `app.counters` (plan v6 card P2b).
//!
//! Original: none. In the e2e build `bump` and `set` count in `sx_control::counters`; in a normal build they are empty
//! functions, so the release binary holds neither the counters nor the method (invariant I14). The card that owns an event
//! adds its `bump` call and the test that asserts the value.

/// The names registered at start, all at 0: windows opened in the history, window contents built and dropped, GPU surfaces
/// created, toasts requested, and four gauges: the number of parked windows, the number of i18n catalogs still pending (row K7-03), the number of live UI objects (plan v6 card R-02:
/// the native windows the shell has created and not released, each with its GPU surface, the root window included) and the number of egui
/// contexts that exist (row K7-09: a context that a stray clone keeps alive after the UI stack went Down shows here).
#[cfg(feature = "e2e")]
pub const NAMES: [&str; 9] = [
    "history_opened",
    "window_contents_built",
    "window_contents_dropped",
    "gpu_surface_created",
    "toast_requested",
    "parked_windows",
    "live_ui_objects",
    "i18n_catalogs_pending",
    "live_contexts",
];

/// Makes every name of [`NAMES`] answer 0 from the start.
#[cfg(feature = "e2e")]
pub fn register() {
    sx_control::counters::register(&NAMES);
}

/// Adds one to the counter `name`.
#[cfg(feature = "e2e")]
pub fn bump(name: &'static str) {
    sx_control::counters::bump(name);
}

/// Sets the gauge `name` to `value`.
#[cfg(feature = "e2e")]
pub fn set(name: &'static str, value: u64) {
    sx_control::counters::set(name, value);
}

/// Adds one to the counter `name`: nothing in a normal build.
#[cfg(not(feature = "e2e"))]
#[inline(always)]
pub fn bump(_name: &'static str) {}

/// Sets the gauge `name`: nothing in a normal build.
#[cfg(not(feature = "e2e"))]
#[inline(always)]
pub fn set(_name: &'static str, _value: u64) {}
