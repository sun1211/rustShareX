//! macOS cannot change another application's window level or opacity, and says so up front (FR-11, v4/03 D-6).
//!
//! Spec (`$TS` = commit `6f1119d1`): `window-inspector.ts` (`MAC_TOPMOST_IMPOSSIBLE`, "Not possible on macOS: there is no public
//! API to keep another application's window always on top") and `window-tools-service.ts` (`topMostImpossible`,
//! `opacitySupported`) tell the Inspect window to disable its switch and slider on macOS; the macOS `WindowController`
//! (`crates/platform/src/native/macos/cursor.rs`) answers both calls with `Unsupported`.
//! The capability answers read no OS state, so no desktop session or permission is needed.
//! Covers: [F-T-25] [S-TOOL-23]
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_platform::native::macos::MacPlatform;
use sx_platform::windows::WindowController;

/// Spec: the macOS controller can keep no window on top and fade none.
#[test]
fn macos_cannot_keep_a_window_on_top_or_fade_it() {
    assert!(!MacPlatform.can_set_top_most());
    assert!(!MacPlatform.can_set_opacity());
}
