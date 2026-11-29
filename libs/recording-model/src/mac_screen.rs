//! The avfoundation screen of a macOS recording: avfoundation captures one whole screen ("Capture screen N"), so the
//! recording must open the screen that holds the region, crop relative to that screen, and never crop outside it
//! (FFmpeg's crop fails on an area larger than its input). Pure, so it is tested without a display.
//!
//! Ported from: `$TS features/recording/mac-screen.ts`.

use crate::devices::CatalogDevice;
use sx_ffmpeg::parse::devices::{IndexedDevice, find_avfoundation_screen_index};
use sx_ffmpeg::recording::AvfoundationSource;
use sx_geometry::{Physical, Rect};

/// One display as the OS reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordingDisplay {
    /// Physical pixels in virtual-screen coordinates.
    pub bounds: Rect<Physical>,
    /// The main display.
    pub is_primary: bool,
}

/// The screen to open and the region clipped to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvfoundationScreen {
    /// Device index and origin.
    pub source: AvfoundationSource,
    /// The region clipped to that screen.
    pub area: Rect<Physical>,
}

/// Overlap area of two rectangles (0 when they do not overlap).
fn overlap_area(a: &Rect<Physical>, b: &Rect<Physical>) -> f64 {
    let both = a.intersect(b);
    // Disjoint rectangles share nothing
    if both.is_empty() {
        0.0
    } else {
        both.width * both.height
    }
}

/// The screen to open for `rect`: the display holding most of it (the main display when it touches none). macOS numbers
/// its screens with the main display first, so the main one is "Capture screen 0"; the device index is found by that
/// name in the catalog, since cameras are listed before the screens.
pub fn resolve_avfoundation_screen(
    rect: Rect<Physical>,
    displays: &[RecordingDisplay],
    screens: &[CatalogDevice],
) -> Option<AvfoundationScreen> {
    // 1. Number the displays the way avfoundation does: the main display first
    let ordered: Vec<&RecordingDisplay> = displays
        .iter()
        .filter(|d| d.is_primary)
        .chain(displays.iter().filter(|d| !d.is_primary))
        .collect();
    // No display known: nothing to choose from
    if ordered.is_empty() {
        return None;
    }
    // 2. The display with the largest share of the region; the first (main) one wins ties and an off-screen region
    let mut best = 0;
    // Each later display is scored against the best so far
    for n in 1..ordered.len() {
        // A strictly larger overlap moves the recording to that display
        if overlap_area(&rect, &ordered[n].bounds) > overlap_area(&rect, &ordered[best].bounds) {
            best = n;
        }
    }
    let display = ordered[best];
    // 3. Its device index by name (a screen without an index never matches); without a catalog entry one camera
    // before the screens is assumed
    let listed: Vec<IndexedDevice> = screens
        .iter()
        .filter_map(|s| {
            s.index.map(|index| IndexedDevice {
                index,
                name: s.name.clone(),
            })
        })
        .collect();
    let screen_index =
        find_avfoundation_screen_index(&listed, best as u32).map_or(best as i32 + 1, |i| i as i32);
    // 4. The region is clipped to that screen; a region off every screen records the whole screen
    let clipped = rect.intersect(&display.bounds);
    // An empty intersection means the region is off this screen: record the whole screen
    let area = if clipped.is_empty() {
        display.bounds
    } else {
        clipped
    };
    Some(AvfoundationScreen {
        source: AvfoundationSource {
            screen_index,
            screen_origin: (display.bounds.x as i32, display.bounds.y as i32),
        },
        area,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::MediaDeviceKind;

    fn main_display() -> RecordingDisplay {
        RecordingDisplay {
            bounds: Rect::new(0.0, 0.0, 2560.0, 1440.0),
            is_primary: true,
        }
    }

    fn side_display() -> RecordingDisplay {
        RecordingDisplay {
            bounds: Rect::new(2560.0, -200.0, 1080.0, 1920.0),
            is_primary: false,
        }
    }

    // One camera is listed first, so the screens are devices 1 and 2
    fn screens() -> Vec<CatalogDevice> {
        (0..2)
            .map(|n| CatalogDevice {
                id: format!("Capture screen {n}"),
                name: format!("Capture screen {n}"),
                kind: MediaDeviceKind::Screen,
                index: Some(n + 1),
            })
            .collect()
    }

    fn src(index: i32, x: i32, y: i32) -> AvfoundationSource {
        AvfoundationSource {
            screen_index: index,
            screen_origin: (x, y),
        }
    }

    /// Covers: [FS-11-01]
    // Ported: mac-screen.test.ts "picks the main display for a region on it, with its device index from the catalog"
    #[test]
    fn picks_the_main_display_for_a_region_on_it() {
        // Scenario: the side display is listed first by the OS; the main one is still "Capture screen 0"
        let region = Rect::new(100.0, 100.0, 640.0, 400.0);
        let got = resolve_avfoundation_screen(region, &[side_display(), main_display()], &screens());
        assert_eq!(
            got,
            Some(AvfoundationScreen {
                source: src(1, 0, 0),
                area: region
            })
        );
    }

    /// Covers: [FS-11-01]
    // Ported: mac-screen.test.ts "opens the display holding most of the region and clips the region to it"
    #[test]
    fn opens_the_display_holding_most_of_the_region_and_clips_it() {
        // Scenario: the region straddles both displays, mostly on the side one
        let region = Rect::new(2500.0, 100.0, 700.0, 500.0);
        let got = resolve_avfoundation_screen(region, &[main_display(), side_display()], &screens());
        // Expectation: device 2, origin of the side display, the part left of x=2560 cut off
        assert_eq!(
            got,
            Some(AvfoundationScreen {
                source: src(2, 2560, -200),
                area: Rect::new(2560.0, 100.0, 640.0, 500.0)
            })
        );
    }

    /// Covers: [FS-11-01]
    // Ported: mac-screen.test.ts "falls back to the default numbering without a catalog and to the whole screen ..."
    #[test]
    fn falls_back_to_default_numbering_and_the_whole_screen() {
        // Scenario: no device list, region outside every display
        let got = resolve_avfoundation_screen(
            Rect::new(-5000.0, 0.0, 100.0, 100.0),
            &[main_display(), side_display()],
            &[],
        );
        assert_eq!(
            got,
            Some(AvfoundationScreen {
                source: src(1, 0, 0),
                area: main_display().bounds
            })
        );
        // Scenario: no displays known
        assert_eq!(
            resolve_avfoundation_screen(Rect::new(0.0, 0.0, 10.0, 10.0), &[], &screens()),
            None
        );
    }
}
