//! The display list is asked for at start only when a saved window position has to be checked (plan v6 card S2, item (f) found by
//! the start-up profile of card P5: listing the displays costs about 7 ms of CPU and about 12 ms of waiting on the window server,
//! and a start with no remembered position did it for nothing).
//!
//! Spec: `start_bounds` (`apps/desktop/src/main_bounds.rs`): "a remembered position on no display is dropped"; without a remembered
//! position there is nothing to check. Covers: [S2-f]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::main_bounds::start_bounds_on;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_geometry::{Physical, Rect};
use sx_menu_model::SavedBounds;
use sx_platform::displays::{DisplayInfo, Displays, DisplaysSink};
use sx_platform::error::PlatformResult;

/// One display of 1920 x 1080 at the origin that counts how often it was listed.
struct CountingDisplays {
    listed: AtomicU32,
}

impl Displays for CountingDisplays {
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>> {
        self.listed.fetch_add(1, Ordering::SeqCst);
        Ok(vec![DisplayInfo {
            id: "1".to_owned(),
            name: "Display".to_owned(),
            bounds: Rect::<Physical>::new(0.0, 0.0, 1920.0, 1080.0),
            work_area: Rect::<Physical>::new(0.0, 0.0, 1920.0, 1080.0),
            scale_factor: 1.0,
            is_primary: true,
        }])
    }

    fn set_change_sink(&self, _sink: DisplaysSink) -> PlatformResult<()> {
        Ok(())
    }
}

/// Settings that remember the position and the size.
fn saved(position: Option<(f64, f64)>) -> SavedBounds {
    SavedBounds {
        remember_position: true,
        position,
        remember_size: true,
        size: Some((900.0, 720.0)),
    }
}

/// Covers: [S2-f] a start with no remembered position never lists the displays.
#[test]
fn a_start_without_a_saved_position_does_not_list_the_displays() {
    let displays = CountingDisplays {
        listed: AtomicU32::new(0),
    };
    let bounds = start_bounds_on(&saved(None), &displays);
    assert_eq!((bounds.x, bounds.y), (None, None));
    assert_eq!(
        displays.listed.load(Ordering::SeqCst),
        0,
        "the displays were listed for nothing"
    );
}

/// Covers: [S2-f] a remembered position is checked against the displays, once: it is kept on a display and dropped off every one.
#[test]
fn a_saved_position_is_checked_against_the_displays_once() {
    let displays = CountingDisplays {
        listed: AtomicU32::new(0),
    };
    // On the display: kept
    let kept = start_bounds_on(&saved(Some((100.0, 50.0))), &displays);
    assert_eq!((kept.x, kept.y), (Some(100.0), Some(50.0)));
    assert_eq!(displays.listed.load(Ordering::SeqCst), 1);
    // Off every display: dropped, so the system places the window
    let dropped = start_bounds_on(&saved(Some((9000.0, 50.0))), &displays);
    assert_eq!((dropped.x, dropped.y), (None, None));
    assert_eq!(displays.listed.load(Ordering::SeqCst), 2);
}
