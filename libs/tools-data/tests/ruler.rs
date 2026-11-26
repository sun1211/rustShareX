//! Ported from `$TS packages/core/test/features/tools/ruler.test.ts`.
use sx_tools_data::ruler::*;

fn r(x: i32, y: i32, width: i32, height: i32) -> PixelRect {
    PixelRect { x, y, width, height }
}

fn p(x: i32, y: i32) -> PixelPoint {
    PixelPoint { x, y }
}

/// A 40 × 20 white picture with a black 10 × 6 box at (10, 5) and a (30,30,30) stripe at x = 30..33.
fn fixture() -> PixelImage {
    let (width, height) = (40usize, 20usize);
    let mut data = vec![255u8; width * height * 4];
    let mut set = |x: usize, y: usize, v: u8| {
        let i = (y * width + x) * 4;
        data[i] = v;
        data[i + 1] = v;
        data[i + 2] = v;
    };
    // 1. The black box
    for y in 5..11 {
        for x in 10..20 {
            set(x, y, 0);
        }
    }
    // 2. The nearly-black stripe
    for y in 0..20 {
        for x in 30..34 {
            set(x, y, 30);
        }
    }
    PixelImage {
        width: 40,
        height: 20,
        data,
    }
}

/// Covers: [F-T-26][S-TOOL-24]
#[test]
fn tolerance_percent_maps_onto_the_channel_budget() {
    assert_eq!([0.0, 10.0, 100.0].map(tolerance_from_percent), [0, 26, 255]);
}

/// Covers: [F-T-26][S-TOOL-24]
#[test]
fn a_colour_run_follows_the_colour_and_stops_at_the_edges() {
    let i = fixture();
    assert_eq!(find_color_run(&i, p(12, 7), true, 0), r(10, 7, 10, 1));
    assert_eq!(find_color_run(&i, p(12, 7), false, 0), r(12, 5, 1, 6));
    assert_eq!(find_color_run(&i, p(3, 2), true, 0), r(0, 2, 30, 1));
    assert_eq!(find_color_run(&i, p(99, 0), true, 0).width, 0);
    // Negative coordinates are outside as well
    assert_eq!(find_color_run(&i, p(-1, 0), true, 0).width, 0);
}

/// Covers: [F-T-26][S-TOOL-24]
#[test]
fn a_higher_tolerance_swallows_similar_colours() {
    let i = fixture();
    assert_eq!(
        find_color_run(&i, p(31, 2), true, tolerance_from_percent(0.0)).width,
        4
    );
    assert_eq!(
        find_color_run(&i, p(12, 7), true, tolerance_from_percent(35.0)).width,
        10
    );
}

/// Covers: [F-T-26][S-TOOL-24]
#[test]
fn content_bounds_shrink_a_selection() {
    let i = fixture();
    assert_eq!(snap_to_content_bounds(&i, r(5, 2, 20, 14), 0), r(10, 5, 10, 6));
    assert_eq!(snap_to_content_bounds(&i, r(0, 12, 8, 6), 0), r(0, 12, 8, 6));
    assert_eq!(snap_to_content_bounds(&i, r(3, 3, 1, 9), 0), r(3, 3, 1, 9));
}

/// Covers: [F-T-26][S-TOOL-24]
#[test]
fn clamping_keeps_points_and_rectangles_inside() {
    let i = fixture();
    assert_eq!(clamp_point(&i, p(-5, 99)), p(0, 19));
    assert_eq!(clamp_rect(&i, r(-4, -4, 10, 10)), r(0, 0, 6, 6));
    assert_eq!(clamp_rect_preserving_size(&i, r(38, 18, 5, 5)), r(35, 15, 5, 5));
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn hover_axis_switching() {
    // Axis follows the key, then the cursor
    let mut s = RulerSession::new(fixture());
    s.pointer_move(p(12, 7));
    let h = s.view().hover.expect("hover");
    assert_eq!((h.kind, h.bounds.width), (MeasurementKind::Line, 10));
    s.set_axis(RulerAxis::Vertical);
    assert_eq!(s.view().axis, RulerAxis::Vertical);
    assert_eq!(measurement_text(&s.view().hover.expect("hover")), "6 px");
    s.toggle_axis();
    assert_eq!(s.view().axis, RulerAxis::Horizontal);
    s.middle_click(p(12, 7));
    assert_eq!(s.view().axis, RulerAxis::Vertical);
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn a_click_keeps_the_line_and_copy_text_is_the_newest() {
    // Click, then read the copy text
    let mut s = RulerSession::new(fixture());
    s.pointer_move(p(12, 7));
    s.pointer_down(p(12, 7));
    s.pointer_up(p(12, 7));
    assert_eq!(s.view().measurements.len(), 1);
    assert_eq!(s.copy_text().as_deref(), Some("10 px"));
    s.set_axis(RulerAxis::Vertical);
    s.pointer_down(p(12, 7));
    s.pointer_up(p(12, 7));
    assert_eq!(s.copy_text().as_deref(), Some("6 px"));
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn a_drag_past_the_threshold_keeps_a_snapped_rectangle() {
    // Drag over a flat block
    let mut s = RulerSession::new(fixture());
    s.pointer_down(p(6, 2));
    s.pointer_move(p(7, 3));
    assert_eq!(s.view().drag, None);
    s.pointer_move(p(24, 14));
    assert_eq!(s.view().drag, Some(r(6, 2, 19, 13)));
    assert!(s.view().hover.is_none());
    s.pointer_up(p(24, 14));
    let m = s.view().measurements;
    assert_eq!(
        (m[0].kind, m[0].bounds),
        (MeasurementKind::Rectangle, r(10, 5, 10, 6))
    );
    assert_eq!(s.copy_text().as_deref(), Some("10 × 6 px"));
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn right_click_removes_the_measurement_under_the_cursor() {
    // Make two, remove one
    let mut s = RulerSession::new(fixture());
    s.pointer_down(p(12, 7));
    s.pointer_up(p(12, 7));
    s.pointer_down(p(3, 2));
    s.pointer_up(p(3, 2));
    assert_eq!(s.view().measurements.len(), 2);
    assert!(s.remove_at(p(3, 3)));
    assert_eq!(s.view().measurements.len(), 1);
    assert!(!s.remove_at(p(39, 19)));
    s.clear();
    assert!(s.view().measurements.is_empty());
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn the_wheel_changes_tolerance_by_one_within_0_to_100() {
    // Step and clamp at both ends
    let mut s = RulerSession::new(fixture());
    s.pointer_move(p(12, 7));
    s.wheel(1.0, p(12, 7));
    assert_eq!(s.view().tolerance, 1);
    s.wheel(-5.0, p(12, 7));
    assert_eq!(s.view().tolerance, 0);
    // Spin past the upper bound
    for _ in 0..120 {
        s.wheel(1.0, p(12, 7));
    }
    assert_eq!(s.view().tolerance, 100);
    assert_eq!(s.view().hover.map(|h| h.bounds.width), Some(10));
    s.wheel(0.0, p(12, 7));
    assert_eq!(s.view().tolerance, 100);
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn arrows_nudge_the_newest_measurement() {
    // Draw a line, then nudge it
    // Then the same for a rectangle
    let mut s = RulerSession::new(fixture());
    s.pointer_down(p(12, 7));
    s.pointer_up(p(12, 7));
    s.nudge(0, -3);
    let b = s.view().measurements[0].bounds;
    assert_eq!((b.x, b.y, b.width), (0, 4, 30));
    s.clear();
    s.pointer_down(p(6, 2));
    s.pointer_move(p(24, 14));
    s.pointer_up(p(24, 14));
    s.nudge(1, 0);
    assert_eq!(s.view().measurements[0].source.x, 7);
    assert_eq!(RulerSession::new(fixture()).copy_text(), None);
    let mut empty = RulerSession::new(fixture());
    empty.nudge(1, 1);
    assert!(empty.view().measurements.is_empty());
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24]
#[test]
fn a_release_without_a_press_does_nothing() {
    let mut s = RulerSession::new(fixture());
    s.pointer_up(p(1, 1));
    assert!(s.view().measurements.is_empty());
}
