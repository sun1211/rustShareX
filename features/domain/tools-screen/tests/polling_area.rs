//! The mouse highlighter asks for the area of its overlay when it starts, not when the app is built (plan v6 card S2, item (f)):
//! the area comes from the display list, which asks the window server (about 9 ms of CPU at every app start in the start-up
//! profile of card P5), and most runs never switch the highlighter on.
//!
//! Spec: `HighlighterBackend::area` "the display the overlay covers"; the hub keeps it for the overlay window. A start that does
//! turn the highlighter on reads the area then, so it is fresher than one read at launch. Covers: [S2-f]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_feature_tools_screen::highlighter::MouseSample;
use sx_feature_tools_screen::host::ScreenToolsHub;
use sx_feature_tools_screen::polling::{HighlighterBackend, polling_highlighter};
use sx_tools_data::mouse_highlighter::HighlighterOptions;

/// A backend whose display answers the same way every time and counts how often it was asked.
struct CountingBackend {
    area_asked: AtomicU32,
}

impl HighlighterBackend for CountingBackend {
    fn options(&self) -> HighlighterOptions {
        HighlighterOptions::default()
    }

    fn read_mouse(&self) -> Option<MouseSample> {
        None
    }

    fn has_buttons(&self) -> bool {
        true
    }

    fn area(&self) -> (f32, f32, f32, f32) {
        self.area_asked.fetch_add(1, Ordering::SeqCst);
        (10.0, 20.0, 300.0, 200.0)
    }

    fn check(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Covers: [S2-f] building the highlighter does not ask for the display area; switching it on does, and the overlay gets it.
#[test]
fn the_overlay_area_is_read_when_the_highlighter_starts() {
    let backend = Arc::new(CountingBackend {
        area_asked: AtomicU32::new(0),
    });
    let hub = ScreenToolsHub::default();
    let service = polling_highlighter(backend.clone(), hub.clone());
    // Built, never switched on: the display list was not asked for
    assert_eq!(
        backend.area_asked.load(Ordering::SeqCst),
        0,
        "the area was read at build"
    );
    // Switched on: the area is read, and the overlay window of the hub has it
    assert_eq!(service.set_active(true), None);
    assert_eq!(backend.area_asked.load(Ordering::SeqCst), 1);
    assert_eq!(hub.overlay_area(), (10.0, 20.0, 300.0, 200.0));
    // Switched off again: the poll thread ends
    assert_eq!(service.set_active(false), None);
}
