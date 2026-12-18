//! The image canvas surface: where the picture lands and how the transparency checkerboard is cut.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::canvas::{CHECKER_CELL, ImageCanvasSpec, checker_cells, image_canvas, image_screen_rect};
use crate::theme::{Accent, Mode, Theme};
use egui::{Pos2, Rect, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// Covers: [F-ED-28][S-ED-01] the picture sits at the viewport offset, scaled by the zoom
#[test]
fn image_lands_at_offset_and_zoom() {
    let origin = Pos2::new(100.0, 50.0);
    // 400x300 picture at 50% shifted by (20,10) inside the canvas
    let rect = image_screen_rect(origin, Vec2::new(20.0, 10.0), 0.5, Vec2::new(400.0, 300.0));
    assert_eq!(
        rect,
        Rect::from_min_size(Pos2::new(120.0, 60.0), Vec2::new(200.0, 150.0))
    );
}

/// Covers: [F-ED-28][S-ED-01] the checkerboard alternates cells and never leaves the picture's rectangle
#[test]
fn checkerboard_alternates_and_is_clipped() {
    let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(CHECKER_CELL * 2.5, CHECKER_CELL));
    let cells = checker_cells(area);
    // Two full cells and a clipped half cell, alternating
    assert_eq!(cells.len(), 3);
    assert_eq!(
        cells.iter().map(|c| c.1).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert!(cells.iter().all(|c| area.contains_rect(c.0)));
    assert_eq!(cells[2].0.width(), CHECKER_CELL * 0.5);
    // Nothing to cut in an empty area
    assert!(checker_cells(Rect::NOTHING).is_empty());
}

/// Covers: [F-ED-28][S-ED-01] the canvas is a named, draggable surface of the available size
#[test]
fn canvas_publishes_its_id_and_fills_the_space() {
    // A canvas with no texture still draws and reports its size
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let size = std::cell::Cell::new(Vec2::ZERO);
    let mut harness = Harness::new_ui(|ui| {
        theme.apply(ui.ctx());
        let spec = ImageCanvasSpec {
            texture: None,
            image_size: Vec2::new(10.0, 10.0),
            zoom: 1.0,
            offset: Vec2::ZERO,
            markers: &[Pos2::new(5.0, 5.0)],
            label: "Editor canvas",
        };
        size.set(image_canvas(ui, &theme, "editor-canvas", &spec).rect.size());
    });
    harness.run();
    assert!(
        harness
            .query_by(|n| n.author_id() == Some("editor-canvas"))
            .is_some()
    );
    assert!(size.get().x > 10.0 && size.get().y > 10.0);
}

/// Covers: [F-ED-28][S-ED-01] the picture is painted on whole device pixels, so a 150 % display does not resample it
#[test]
fn the_picture_lands_on_whole_device_pixels() {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let ctx = egui::Context::default();
    // A 150 % display: one point is 1.5 device pixels
    ctx.set_pixels_per_point(1.5);
    let texture = ctx.load_texture(
        "picture",
        egui::ColorImage::filled([4, 4], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(raw, |ui| {
        // A shrunk picture at an offset that falls between device pixels
        let spec = ImageCanvasSpec {
            texture: Some(&texture),
            image_size: Vec2::new(333.0, 211.0),
            zoom: 0.4,
            offset: Vec2::new(10.3, 7.1),
            markers: &[],
            label: "Editor canvas",
        };
        image_canvas(ui, &theme, "editor-canvas", &spec);
    });
    // No renderer takes the texture uploads in this test
    output.textures_delta.clear();
    // The picture is the mesh that samples the texture
    let mut corners: Vec<Pos2> = Vec::new();
    // Every painted shape is looked at once
    for clipped in &output.shapes {
        // Only a mesh of the picture's texture counts; the surface and the checkerboard are plain rectangles
        if let egui::Shape::Mesh(mesh) = &clipped.shape {
            // A mesh of another texture (none here) is skipped
            if mesh.texture_id == texture.id() {
                corners.extend(mesh.vertices.iter().map(|v| v.pos));
            }
        }
    }
    assert_eq!(corners.len(), 4, "one quad for the picture");
    // Every corner is a whole number of device pixels
    for corner in corners {
        let (x, y) = (corner.x * 1.5, corner.y * 1.5);
        assert!(
            (x - x.round()).abs() < 1e-3 && (y - y.round()).abs() < 1e-3,
            "corner {corner:?} is at device pixel ({x}, {y})"
        );
    }
}
