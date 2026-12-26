//! The frame loop of the app without eframe (plan v7 card K7-08).
//!
//! Original: the WinForms message loop. Ported from: `$TS` Electron main loop. [`plan`] is the part with no OS in it: when the
//! event loop sleeps, when it wakes, and which window is asked to redraw. [`native`] is the loop: winit, egui-winit and
//! egui-wgpu, a copy of eframe's native path that this repository owns (`vendor/ui-host-native`).

/// Which graphics drivers the windows need on Linux.
pub use sx_ui_host_native::drivers;
/// The state machine of the UI stack and its table of states, events and actions.
pub use sx_ui_host_native::lifecycle;
/// When the event loop sleeps and which window redraws; the loop of `native` runs on it.
pub use sx_ui_host_native::plan;

/// The loop and its types (`App`, `Frame`, `NativeOptions`, `run_native`), the same names eframe has.
pub use sx_ui_host_native as native;
