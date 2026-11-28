//! Cursor glyphs and the insert-image placement. Ported from `$TS packages/ui-dom/test/editor-pickers.test.tsx`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sx_annotations::CursorType;
use sx_feature_editor::cursor_glyphs::{ALL_CURSOR_TYPES, cursor_glyph, render_cursor_image};

/// Alpha of the pixel at (x, y) of a square image.
fn alpha(image: &sx_raster::RgbaImage, x: u32, y: u32) -> u8 {
    image.data()[((y * image.width() + x) * 4 + 3) as usize]
}

/// Covers: [F-ED-05] every one of the 28 cursor types has a glyph; rotated types reuse a base path
#[test]
fn every_cursor_type_has_a_glyph() {
    // The table has every type of the original
    assert_eq!(ALL_CURSOR_TYPES.len(), 28);
    // Each has a non-trivial path
    for t in ALL_CURSOR_TYPES {
        assert!(cursor_glyph(t).path.len() > 10, "{t:?}");
    }
    let angles = [
        CursorType::PanEast,
        CursorType::PanNW,
        CursorType::SizeWE,
        CursorType::Arrow,
    ]
    .map(|t| cursor_glyph(t).angle);
    assert_eq!(angles, [90.0, 315.0, 90.0, 0.0]);
}

/// Covers: [F-ED-05] painting draws a white fill with a black outline scaled to the size; size 0 gives no picture
#[test]
fn rendering_draws_white_fill_with_black_outline() {
    let image = render_cursor_image(CursorType::Arrow, 64).unwrap();
    assert_eq!((image.width(), image.height()), (64, 64));
    // (6, 12) in 32px space is deep inside the arrow: opaque white
    let d = image.data();
    let at = |x: u32, y: u32| &d[((y * 64 + x) * 4) as usize..][..4];
    assert_eq!(at(12, 24), [255, 255, 255, 255]);
    // A corner far from the glyph stays transparent
    assert_eq!(alpha(&image, 2, 2), 0);
    // Some pixel of the outline is dark
    assert!(d.chunks(4).any(|p| p[3] > 200 && p[0] < 40));
    assert!(render_cursor_image(CursorType::Hand, 0).is_none());
}

/// Covers: [F-ED-05] the No glyph is a ring: its circle arcs draw, its centre is open
#[test]
fn circle_arcs_draw_the_no_ring() {
    let image = render_cursor_image(CursorType::No, 32).unwrap();
    // The ring passes the top of the circle at (16, 3)
    assert!(alpha(&image, 16, 4) > 0);
    // The far corner is outside the ring
    assert_eq!(alpha(&image, 0, 0), 0);
}
