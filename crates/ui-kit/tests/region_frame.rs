//! The frame around a region being captured or recorded (`$TS recorder-bar.tsx` `BORDER_STYLE`: `2px dashed #ff4d4d`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Color32, Pos2, Rect, Shape, vec2};
use egui_kittest::Harness;
use sx_ui_kit::widgets::region_frame;

/// Covers: [UI-S-07-06] the four sides are short red dashes of 2 points, inside the region, and no side is one solid line
#[test]
fn the_region_frame_is_dashed_on_all_four_sides() {
    let area = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 168.0));
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 168.0))
        .build_ui(move |ui| region_frame(ui.painter(), area));
    h.run();
    let segments: Vec<([Pos2; 2], f32, Color32)> = h
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| {
            // Each dash is one line segment
            let Shape::LineSegment { points, stroke } = &clipped.shape else {
                return None;
            };
            Some((*points, stroke.width, stroke.color))
        })
        .collect();
    let red = Color32::from_rgb(0xff, 0x4d, 0x4d);
    assert!(segments.len() > 60, "{} dashes", segments.len());
    // Each dash is 2 thick, red and short
    for (points, width, colour) in &segments {
        assert_eq!((*width, *colour), (2.0, red));
        assert!(points[0].distance(points[1]) <= 5.5, "{points:?}");
    }
    // Every side has dashes along its middle line, one point inside the region
    let on = |pick: fn(&Pos2) -> f32, at: f32| {
        segments
            .iter()
            .filter(|(p, ..)| (pick(&p[0]) - at).abs() < 0.1 && (pick(&p[1]) - at).abs() < 0.1)
            .count()
    };
    assert!(on(|p| p.y, 1.0) > 20 && on(|p| p.y, 167.0) > 20);
    assert!(on(|p| p.x, 1.0) > 10 && on(|p| p.x, 299.0) > 10);
}
