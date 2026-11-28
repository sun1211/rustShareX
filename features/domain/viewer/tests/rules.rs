//! The viewer rules, ported from `$TS packages/core/test/image-viewer/viewer.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_viewer::rules::{
    IDENTITY_VIEWER_TRANSFORM, StatusInfo, ViewerTransform, can_navigate, can_navigate_left,
    can_navigate_right, is_viewer_image_path, navigate_index, viewer_status_text, zoom_viewer_at,
};

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] Ctrl+wheel zooms by 1.2 per notch, clamps to 0.1-10 and keeps the pointer's point fixed
#[test]
fn zoom_is_1_2_per_notch_clamped_and_anchored_at_the_pointer() {
    // Zoom in one notch at (100, 50), check the anchor, then hit both limits
    let zoomed = zoom_viewer_at(IDENTITY_VIEWER_TRANSFORM, 1.0, (100.0, 50.0));
    assert!((zoomed.scale - 1.2_f64).abs() < 1e-10);
    // The point under the pointer: scale * local + translation is unchanged
    assert!((1.2_f64 * 100.0 + zoomed.x - 100.0).abs() < 1e-8);
    assert!((1.2_f64 * 50.0 + zoomed.y - 50.0).abs() < 1e-8);
    let top = ViewerTransform {
        scale: 9.9,
        x: 0.0,
        y: 0.0,
    };
    assert_eq!(zoom_viewer_at(top, 5.0, (0.0, 0.0)).scale, 10.0);
    let bottom = ViewerTransform {
        scale: 0.11,
        x: 0.0,
        y: 0.0,
    };
    assert_eq!(zoom_viewer_at(bottom, -5.0, (0.0, 0.0)).scale, 0.1);
    // A notch out undoes a notch in
    assert!((zoom_viewer_at(zoomed, -1.0, (100.0, 50.0)).scale - 1.0).abs() < 1e-10);
}

/// Covers: [F-VIEW-01][S-VIEW-01] navigation stops at the ends without wrapping and goes round with it; one picture cannot navigate
#[test]
fn navigation_stops_at_the_ends_or_wraps() {
    // Three pictures
    assert_eq!(
        [
            navigate_index(0, 3, -1, false),
            navigate_index(2, 3, 1, false),
            navigate_index(1, 3, 1, false)
        ],
        [0, 2, 2]
    );
    assert_eq!(
        [
            navigate_index(0, 3, -1, true),
            navigate_index(2, 3, 1, true),
            navigate_index(0, 3, -4, true)
        ],
        [2, 0, 2]
    );
    assert_eq!(
        (navigate_index(0, 1, 1, false), can_navigate(1), can_navigate(2)),
        (0, false, true)
    );
    assert_eq!(
        [
            can_navigate_left(0, 3, false),
            can_navigate_right(0, 3, false),
            can_navigate_left(2, 3, false),
            can_navigate_right(2, 3, false),
            can_navigate_left(0, 3, true),
            can_navigate_right(2, 3, true)
        ],
        [false, true, true, false, true, true]
    );
}

/// Covers: [F-VIEW-01][S-VIEW-01] the status line joins the position, the name (cut at 128) and the size
#[test]
fn status_line_joins_position_name_and_size() {
    // A list, a long name, a picture without a file
    let list = StatusInfo {
        index: 1,
        count: 5,
        name: Some("a.png"),
        size: Some((640, 480)),
    };
    assert_eq!(viewer_status_text(&list), "2 / 5  |  a.png  |  640 × 480");
    let one = StatusInfo {
        index: 0,
        count: 1,
        name: Some("a.png"),
        size: Some((4, 3)),
    };
    assert_eq!(viewer_status_text(&one), "a.png  |  4 × 3");
    let long = "x".repeat(200);
    let cut = StatusInfo {
        index: 0,
        count: 1,
        name: Some(&long),
        size: None,
    };
    assert_eq!(viewer_status_text(&cut), format!("{}...", "x".repeat(125)));
    let bare = StatusInfo {
        index: 0,
        count: 1,
        name: None,
        size: Some((2, 2)),
    };
    assert_eq!(viewer_status_text(&bare), "2 × 2");
}

/// Covers: [F-VIEW-01][S-VIEW-01] pictures are recognised by extension in any letter case
#[test]
fn pictures_are_recognised_by_extension() {
    // Pictures, a document, a name without extension and a dotted folder
    let names = ["a.PNG", "b.jpeg", "c.Webp", "d.txt", "noext", "dir.v2/file"];
    assert_eq!(
        names.map(is_viewer_image_path),
        [true, true, true, false, false, false]
    );
}
