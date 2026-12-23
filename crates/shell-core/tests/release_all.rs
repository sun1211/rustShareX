//! The window registry when the UI stack goes Down (plan v7 card K7-09): no native window survives, and the next one is made anew.
//!
//! Spec: v6 B6 "Teardown: drop windows … drop UI-side window contents"; the gauge `live_ui_objects` (card R-02) counts the
//! windows the registry holds as created, and in the state Down it must be 0.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;
use sx_shell_core::kinds::ViewportKind;
use sx_shell_core::viewports::Viewports;

/// Covers: [K7-09] `release_all` forgets every window, open or only hidden, and says which ones had a native window.
#[test]
fn release_all_forgets_every_window_and_a_show_creates_it_again() {
    let mut viewports = Viewports::default();
    // The registry starts with Main open; Settings opens, Editor opens and closes (hidden, still created)
    viewports.show(ViewportKind::Settings);
    viewports.show(ViewportKind::Editor);
    viewports.close(ViewportKind::Editor, Duration::from_secs(5));
    assert!(
        viewports.is_created(ViewportKind::Editor),
        "a closed window keeps its native window for a while"
    );
    // Down: every native window goes, the open ones with the hidden ones
    let released = viewports.release_all();
    assert_eq!(
        released,
        vec![ViewportKind::Main, ViewportKind::Settings, ViewportKind::Editor]
    );
    // No kind keeps a native window or an open flag
    for kind in ViewportKind::ALL.iter().copied() {
        assert!(!viewports.is_created(kind), "{kind:?} is still created");
        assert!(!viewports.is_open(kind), "{kind:?} is still open");
    }
    // Nothing left: a second Down releases nothing
    assert_eq!(viewports.release_all(), Vec::<ViewportKind>::new());
    // Up again: a window that opens gets a native window again
    assert!(viewports.show(ViewportKind::Settings));
    assert!(viewports.is_created(ViewportKind::Settings));
}
