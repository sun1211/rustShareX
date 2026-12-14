//! Where the drag-and-drop upload window sits and how opaque it is (FR-52, v4/03 A-7).
//!
//! Ported from `$TS` `packages/core/test/pipeline/drop-window.test.ts` (commit `6f1119d1`): the two cases keep their
//! expected numbers. The reader cases come from the schema defaults of `ApplicationConfig`
//! (`DropSize` 150, `DropOffset` 5, `DropAlignment` BottomRight, `DropOpacity` 100, `DropHoverOpacity` 255).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_feature_tasks::drop_window::{
    DropRect, DropWindowSettings, drop_opacity_of, drop_window_bounds, drop_window_settings_of,
};

/// The work area of the `$TS` test: a 25 point menu bar on a 1000x800 screen.
const AREA: DropRect = DropRect {
    x: 0.0,
    y: 25.0,
    width: 1000.0,
    height: 775.0,
};

/// A 150 square with a 5 offset in `alignment`.
fn at(alignment: &str) -> DropRect {
    drop_window_bounds(AREA, 150.0, 5.0, alignment)
}

/// A rectangle.
fn rect(x: f64, y: f64, width: f64, height: f64) -> DropRect {
    DropRect { x, y, width, height }
}

/// Covers: [F-UP-19][S-SHELL-11][F-UI-16][FS-19-06] sits in the corner or on the edge the alignment names, `DropOffset` away,
/// inside the work area (`$TS` case 1, same numbers).
#[test]
fn the_window_sits_where_the_alignment_names() {
    assert_eq!(at("TopLeft"), rect(5.0, 30.0, 150.0, 150.0));
    assert_eq!(at("TopRight"), rect(845.0, 30.0, 150.0, 150.0));
    assert_eq!(at("BottomLeft"), rect(5.0, 645.0, 150.0, 150.0));
    assert_eq!(at("BottomRight"), rect(845.0, 645.0, 150.0, 150.0));
    assert_eq!(at("TopCenter"), rect(425.0, 30.0, 150.0, 150.0));
    // The middle row is centred with `Math.round`: 25 + round(312.5) = 338
    assert_eq!(at("MiddleCenter"), rect(425.0, 338.0, 150.0, 150.0));
    assert_eq!(at("MiddleLeft").x, 5.0);
    assert_eq!(at("BottomCenter").y, 645.0);
}

/// Covers: [F-UI-16][FS-19-06] a size below 1 is raised to 1 and opacity maps 0-255 to 0-1 (`$TS` case 2, same numbers).
#[test]
fn a_size_below_one_is_raised_and_opacity_maps_to_zero_to_one() {
    assert_eq!(drop_window_bounds(AREA, 0.0, 0.0, "TopLeft").width, 1.0);
    // Boundary: the ends and values beyond them
    assert_eq!(
        [
            drop_opacity_of(0.0),
            drop_opacity_of(255.0),
            drop_opacity_of(300.0),
            drop_opacity_of(-5.0)
        ],
        [0.0, 1.0, 1.0, 0.0]
    );
    assert!((drop_opacity_of(100.0) - 0.392).abs() < 0.001);
}

/// Covers: [F-UI-16] the five members are read from the application document; a missing or mistyped member keeps its
/// schema default, so an edited document never leaves the window without a size.
#[test]
fn the_settings_come_from_the_document_with_the_schema_defaults() {
    // Nothing set: the defaults of the schema
    assert_eq!(
        drop_window_settings_of(&json!({})),
        DropWindowSettings {
            size: 150.0,
            offset: 5.0,
            alignment: "BottomRight".into(),
            opacity: 100.0,
            hover_opacity: 255.0,
        }
    );
    // Every member set
    let all = json!({ "DropSize": 400, "DropOffset": 12, "DropAlignment": "TopLeft", "DropOpacity": 30, "DropHoverOpacity": 200 });
    assert_eq!(
        drop_window_settings_of(&all),
        DropWindowSettings {
            size: 400.0,
            offset: 12.0,
            alignment: "TopLeft".into(),
            opacity: 30.0,
            hover_opacity: 200.0,
        }
    );
    // Failure path: wrong types keep the defaults
    let bad = json!({ "DropSize": "big", "DropAlignment": 7, "DropOpacity": null });
    assert_eq!(drop_window_settings_of(&bad), DropWindowSettings::default());
}
