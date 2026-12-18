//! Zoom and pan of the editor canvas. Ported from `$TS packages/ui-dom/test/editor-viewport.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::float_cmp)]

use sx_feature_editor::viewport::{
    MAX_ZOOM, MIN_ZOOM, Pt, Rect, Size, Viewport, actual_size, centered, clamp_pan, fit_viewport,
    image_to_screen, is_smoothed, pan_by, screen_to_image, visible_image_rect, wheel_factor, zoom_at,
    zoom_percent_text,
};

const fn vp(zoom: f64, offset_x: f64, offset_y: f64) -> Viewport {
    Viewport {
        zoom,
        offset_x,
        offset_y,
    }
}
const fn sz(width: f64, height: f64) -> Size {
    Size { width, height }
}
const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Covers: [F-ED-28][S-ED-01] maps between screen and image coordinates and back
#[test]
fn maps_between_screen_and_image_coordinates_and_back() {
    // 1. Zoom 2 with the image starting at (10, 20).
    let v = vp(2.0, 10.0, 20.0);
    assert_eq!(screen_to_image(v, pt(110.0, 120.0)), pt(50.0, 50.0));
    assert_eq!(image_to_screen(v, pt(50.0, 50.0)), pt(110.0, 120.0));
    // 2. A round trip returns the same point.
    let round = image_to_screen(v, screen_to_image(v, pt(33.3, 77.7)));
    assert!((round.x - 33.3).abs() < 1e-9 && (round.y - 77.7).abs() < 1e-9);
}

/// Covers: [F-ED-28][S-ED-01] fits a large image with a margin, never enlarges a small one unless asked, and centers
#[test]
fn fits_a_large_image_with_a_margin_and_centers() {
    // 1. 1000x500 in 532x332: margin 16 leaves 500x300, zoom 0.5.
    assert_eq!(
        fit_viewport(sz(532.0, 332.0), sz(1000.0, 500.0), 16.0, false, 1.0),
        vp(0.5, 16.0, 41.0)
    );
    // 2. A small image stays at 100% and is centered.
    assert_eq!(
        fit_viewport(sz(400.0, 300.0), sz(100.0, 100.0), 16.0, false, 1.0),
        vp(1.0, 150.0, 100.0)
    );
    assert_eq!(
        fit_viewport(sz(400.0, 300.0), sz(100.0, 100.0), 0.0, true, 1.0).zoom,
        3.0
    );
    // 3. Nothing to fit: 100% at the origin.
    assert_eq!(
        fit_viewport(sz(0.0, 0.0), sz(10.0, 10.0), 16.0, false, 1.0),
        vp(1.0, 0.0, 0.0)
    );
    assert_eq!(
        actual_size(sz(200.0, 100.0), sz(100.0, 50.0), 1.0),
        centered(sz(200.0, 100.0), sz(100.0, 50.0), 1.0)
    );
}

/// Covers: [F-ED-28][S-ED-01] zooms around the pointer so the point under it does not move, within the limits
#[test]
fn zooms_around_the_pointer_within_the_limits() {
    let v = vp(1.0, 0.0, 0.0);
    let anchor = pt(200.0, 100.0);
    // 1. Zoom 2 keeps the anchor's image point.
    let zoomed = zoom_at(v, anchor, 2.0);
    assert_eq!(zoomed.zoom, 2.0);
    assert_eq!(screen_to_image(zoomed, anchor), pt(200.0, 100.0));
    // 2. The extreme factors stop at the limits.
    assert_eq!(
        (zoom_at(v, anchor, 1e9).zoom, zoom_at(v, anchor, 1e-9).zoom),
        (MAX_ZOOM, MIN_ZOOM)
    );
}

/// Covers: [F-ED-28][S-ED-01] wheel: a notch is one step, pinch is smooth
#[test]
fn wheel_notch_is_one_step_and_pinch_is_smooth() {
    // A notch is one step; a pinch is smooth
    assert!(wheel_factor(-100.0, false) > 1.0);
    assert!(wheel_factor(100.0, false) < 1.0);
    assert!(wheel_factor(-1.0, true) > 1.0);
    assert_eq!(wheel_factor(0.0, true), 1.0);
    assert!((wheel_factor(-100.0, false) * wheel_factor(100.0, false) - 1.0).abs() < 1e-10);
}

/// Covers: [F-ED-28][S-ED-01] pans, and clamping keeps part of the image reachable
#[test]
fn pans_and_clamping_keeps_part_of_the_image_reachable() {
    let view = sz(800.0, 600.0);
    let image = sz(1000.0, 1000.0);
    assert_eq!(pan_by(vp(1.0, 5.0, 5.0), 10.0, -20.0), vp(1.0, 15.0, -15.0));
    // 1. Dragged far away in every direction: 64 px stay visible.
    let far = clamp_pan(vp(1.0, 5000.0, -9000.0), view, image, 64.0);
    assert_eq!((far.offset_x, far.offset_y), (800.0 - 64.0, 64.0 - 1000.0));
    // 2. A small image can always be fully visible.
    assert_eq!(
        clamp_pan(vp(1.0, -500.0, 0.0), view, sz(30.0, 30.0), 64.0).offset_x,
        0.0
    );
}

/// Covers: [F-ED-28][S-ED-01] the percent text rounds and the visible rectangle is clipped to the image
#[test]
fn percent_text_rounds_and_the_visible_rectangle_is_clipped() {
    assert_eq!(zoom_percent_text(1.5, 1.0), "150%");
    assert_eq!(zoom_percent_text(0.333, 1.0), "33%");
    // 1. Zoom 2, offset (-100, -100): the 800x600 view shows image x 50..450, y 50..350.
    let rect = visible_image_rect(vp(2.0, -100.0, -100.0), sz(800.0, 600.0), sz(1000.0, 1000.0));
    assert_eq!(
        rect,
        Rect {
            x: 50.0,
            y: 50.0,
            width: 400.0,
            height: 300.0
        }
    );
    // 2. An image smaller than the view: the whole image.
    let rect = visible_image_rect(vp(1.0, 100.0, 100.0), sz(800.0, 600.0), sz(200.0, 100.0));
    assert_eq!(
        rect,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0
        }
    );
}

/// Covers: [F-ED-01] 100% and the fit cap are one image pixel per device pixel on a scaled display
#[test]
fn nothing_is_stretched_at_150_percent_scaling() {
    let view = sz(400.0, 300.0);
    let image = sz(100.0, 100.0);
    // 1. A small capture opens at 1:1 device pixels, not enlarged to zoom 1.
    assert!((fit_viewport(view, image, 16.0, false, 1.5).zoom - 2.0 / 3.0).abs() < 1e-12);
    assert!((actual_size(view, image, 1.5).zoom - 2.0 / 3.0).abs() < 1e-12);
    // 2. The status bar still reads 100%.
    assert_eq!(zoom_percent_text(2.0 / 3.0, 1.5), "100%");
    // 3. A big capture still shrinks to fit.
    assert_eq!(fit_viewport(view, sz(1000.0, 500.0), 0.0, false, 1.5).zoom, 0.4);
}

/// Covers: [F-ED-28][S-ED-01] the picture is smoothed while it shows below 2 device pixels per picture pixel, crisp from there
#[test]
fn smooths_the_picture_only_below_two_device_pixels_per_picture_pixel() {
    // 1. Shrunk or near 100% on a normal display: smoothed.
    assert!(is_smoothed(0.32, 1.0));
    assert!(is_smoothed(1.0, 1.0));
    assert!(is_smoothed(1.99, 1.0));
    // 2. From 2 device pixels per picture pixel on, pixels stay square (pixel art, text edges).
    assert!(!is_smoothed(2.0, 1.0));
    assert!(!is_smoothed(8.0, 1.0));
    // 3. The device pixel ratio counts: 100% on a 2x display is 2 device pixels per picture pixel, 75% is 1.5.
    assert!(!is_smoothed(1.0, 2.0));
    assert!(is_smoothed(0.75, 2.0));
}
