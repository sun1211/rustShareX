//! Where the recorder's windows sit: a click-through border drawn just outside the region (so it is not in the
//! picture), the toolbar next to it, the setup window, and the timer text.
//!
//! Original: `ScreenRecordForm` / `ScreenRecorderBarWindow` placement. Ported from: `$TS features/recording/windows.ts`.

use sx_geometry::{Physical, Rect};

/// Width of the border outside the region.
pub const BORDER_WIDTH: f64 = 3.0;
/// Size of the toolbar.
pub const BAR_SIZE: (f64, f64) = (420.0, 52.0);
/// Size of the setup window: the toolbar plus the room its panels open into.
pub const SETUP_WINDOW_SIZE: (f64, f64) = (860.0, 470.0);
/// Distance between the region and a window next to it.
const GAP: f64 = 8.0;

/// The two windows around a region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecorderWindows {
    /// Covers the region plus the border; mouse events pass through it.
    pub border: Rect<Physical>,
    /// The toolbar.
    pub bar: Rect<Physical>,
}

/// JS `Math.round`: halves go toward +infinity.
fn round_half_up(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// The two windows for a region on a screen (all rectangles in the same coordinates).
pub fn recorder_windows(region: Rect<Physical>, screen: Rect<Physical>) -> RecorderWindows {
    let (bar_w, bar_h) = BAR_SIZE;
    // The border grows the region by its width on every side
    let border = Rect::new(
        region.x - BORDER_WIDTH,
        region.y - BORDER_WIDTH,
        region.width + 2.0 * BORDER_WIDTH,
        region.height + 2.0 * BORDER_WIDTH,
    );
    let below_y = border.y + border.height + GAP;
    let above_y = border.y - GAP - bar_h;
    let screen_bottom = screen.y + screen.height;
    // Below if the toolbar fits under the border, else above, else inside the region's bottom edge
    let y = if below_y + bar_h <= screen_bottom {
        below_y
    } else if above_y >= screen.y {
        above_y
    } else {
        screen.y.max(region.y + region.height - bar_h - GAP)
    };
    // Centred on the region, kept on the screen
    let centred = region.x + round_half_up((region.width - bar_w) / 2.0);
    let x = centred.max(screen.x).min(screen.x + screen.width - bar_w);
    RecorderWindows {
        border,
        bar: Rect::new(x, y, bar_w, bar_h),
    }
}

/// Where the setup window sits: centred under the region when there is room, else above it, else at the screen's
/// bottom edge.
pub fn recorder_setup_window(region: Rect<Physical>, screen: Rect<Physical>) -> Rect<Physical> {
    let (width, height) = SETUP_WINDOW_SIZE;
    let below_y = region.y + region.height + GAP;
    let above_y = region.y - GAP - height;
    let screen_bottom = screen.y + screen.height;
    // Below if the window fits under the region, else above, else pinned to the bottom of the screen
    let y = if below_y + height <= screen_bottom {
        below_y
    } else if above_y >= screen.y {
        above_y
    } else {
        screen.y.max(screen_bottom - height)
    };
    // Centred on the region, kept on the screen (a screen narrower than the window keeps its left edge)
    let centred = region.x + round_half_up((region.width - width) / 2.0);
    let x = centred
        .max(screen.x)
        .min(screen.x.max(screen.x + screen.width - width));
    Rect::new(x, y, width, height)
}

/// `00:01:05` for 65 000 ms (the timer of the bar); negative time reads as zero.
pub fn format_elapsed(ms: f64) -> String {
    // Whole seconds, never negative
    let total = (ms / 1000.0).floor().max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

/// A stretch of recording time; `to` is `None` while it still runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    /// Start in ms.
    pub from: f64,
    /// End in ms, or `None` when running.
    pub to: Option<f64>,
}

/// Elapsed recording time from the moments the recorder started and stopped running (pauses do not count).
pub fn elapsed_ms(segments: &[Segment], now: f64) -> f64 {
    segments.iter().map(|s| s.to.unwrap_or(now) - s.from).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
        Rect::new(x, y, w, h)
    }

    fn screen() -> Rect<Physical> {
        r(0.0, 0.0, 1920.0, 1080.0)
    }

    /// Covers: [F-REC-04], [S-REC-01]
    // Ported: windows.test.ts "the border sits just outside the region; the toolbar is below it, centred, when there is room"
    #[test]
    fn the_border_sits_outside_the_region_and_the_toolbar_is_below_it_centred() {
        // Scenario: a region in the upper middle
        let w = recorder_windows(r(500.0, 200.0, 400.0, 300.0), screen());
        assert_eq!(w.border, r(497.0, 197.0, 406.0, 306.0));
        assert_eq!(
            w.bar,
            r(
                500.0 + 200.0 - BAR_SIZE.0 / 2.0,
                200.0 + 300.0 + BORDER_WIDTH + 8.0,
                BAR_SIZE.0,
                BAR_SIZE.1
            )
        );
    }

    /// Covers: [F-REC-04], [S-REC-01]
    // Ported: windows.test.ts "with no room below the toolbar goes above; ... never leaves the screen sideways"
    #[test]
    fn the_toolbar_goes_above_or_inside_when_there_is_no_room_and_stays_on_the_screen() {
        // Scenario: low region, full-height region, region at the left edge and at the right edge
        assert_eq!(
            recorder_windows(r(500.0, 900.0, 400.0, 170.0), screen()).bar.y,
            900.0 - BORDER_WIDTH - 8.0 - BAR_SIZE.1
        );
        assert_eq!(
            recorder_windows(r(0.0, 0.0, 1920.0, 1080.0), screen()).bar.y,
            1080.0 - BAR_SIZE.1 - 8.0
        );
        assert_eq!(recorder_windows(r(0.0, 100.0, 100.0, 100.0), screen()).bar.x, 0.0);
        assert_eq!(
            recorder_windows(r(1850.0, 100.0, 70.0, 100.0), screen()).bar.x,
            1920.0 - BAR_SIZE.0
        );
    }

    /// Covers: [F-REC-04], [S-REC-01]
    // Ported: windows.test.ts "the timer reads hours, minutes and seconds; paused time does not count"
    #[test]
    fn the_timer_reads_hours_minutes_seconds_and_paused_time_does_not_count() {
        // Scenario: format; two running stretches around a pause
        let got = [0.0, 65_000.0, 3_725_900.0, -5.0].map(format_elapsed);
        assert_eq!(got, ["00:00:00", "00:01:05", "01:02:05", "00:00:00"]);
        let segments = [
            Segment {
                from: 1000.0,
                to: Some(4000.0),
            },
            Segment {
                from: 10_000.0,
                to: None,
            },
        ];
        assert_eq!(elapsed_ms(&segments, 12_500.0), 5500.0);
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // Ported: windows.test.ts "the setup window sits under the region, else above, else at the screen bottom, ..."
    #[test]
    fn the_setup_window_sits_under_the_region_else_above_else_at_the_bottom() {
        let (w, h) = SETUP_WINDOW_SIZE;
        // Scenario: a region in the middle, a low one, a full-screen one and one at the right edge
        assert_eq!(
            recorder_setup_window(r(500.0, 200.0, 400.0, 300.0), screen()),
            r(700.0 - w / 2.0, 508.0, w, h)
        );
        assert_eq!(
            recorder_setup_window(r(500.0, 800.0, 400.0, 200.0), screen()).y,
            800.0 - 8.0 - h
        );
        assert_eq!(
            recorder_setup_window(r(0.0, 0.0, 1920.0, 1080.0), screen()).y,
            1080.0 - h
        );
        assert_eq!(
            recorder_setup_window(r(1850.0, 100.0, 70.0, 100.0), screen()).x,
            1920.0 - w
        );
        // A screen narrower than the window keeps its left edge
        assert_eq!(
            recorder_setup_window(r(10.0, 10.0, 50.0, 50.0), r(0.0, 0.0, 500.0, 1080.0)).x,
            0.0
        );
    }
}
