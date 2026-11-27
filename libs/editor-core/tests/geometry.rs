//! Ported from `$TS packages/core/test/editor/editor-core.test.ts` (handle, crop and image-operation helper cases).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    missing_docs,
    clippy::missing_docs_in_private_items
)]

use proptest::prelude::*;
use sx_annotations::{AnnotationType, Bounds, Kind, create_annotation, create_number, pt};
use sx_editor_core::{
    CropHandle, HandleKind, IntBox, RectXywh, auto_crop_region, crop_resize_bounds, cut_out_image,
    find_content_bounds, flip_annotations, get_handles, hit_handle, is_rotatable, resize_rect,
    resize_rotated, resize_square, rotate_annotations_arbitrary, rotate_annotations_orthogonal,
    rotation_from_pointer, snap_to_45_degrees,
};
use sx_raster::RgbaImage;

/// A solid opaque picture.
fn solid(w: u32, h: u32, r: u8, g: u8, b: u8) -> RgbaImage {
    let mut data = Vec::new();
    // One pixel per cell
    for _ in 0..w * h {
        data.extend_from_slice(&[r, g, b, 255]);
    }
    RgbaImage::new(w, h, data).unwrap()
}

/// A copy of `image` with one pixel replaced.
fn with_pixel(image: &RgbaImage, x: u32, y: u32, rgba: [u8; 4]) -> RgbaImage {
    let mut data = image.data().to_vec();
    let at = ((y * image.width() + x) * 4) as usize;
    data[at..at + 4].copy_from_slice(&rgba);
    RgbaImage::new(image.width(), image.height(), data).unwrap()
}

/// A rectangle annotation with the given corners.
fn rect(id: &str, a: (f64, f64), b: (f64, f64)) -> sx_annotations::Annotation {
    let mut r = create_annotation(AnnotationType::Rectangle, id);
    r.start_point = pt(a.0, a.1);
    r.end_point = pt(b.0, b.1);
    r
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#38
#[test]
fn resize_rect_moves_the_dragged_edges_and_respects_the_minimum() {
    let r = RectXywh {
        x: 10.0,
        y: 10.0,
        width: 40.0,
        height: 30.0,
    };
    assert_eq!(
        resize_rect(r, HandleKind::BottomRight, pt(5.0, 5.0), 1.0, 1.0),
        RectXywh {
            x: 10.0,
            y: 10.0,
            width: 45.0,
            height: 35.0
        }
    );
    assert_eq!(
        resize_rect(r, HandleKind::TopLeft, pt(5.0, 5.0), 1.0, 1.0),
        RectXywh {
            x: 15.0,
            y: 15.0,
            width: 35.0,
            height: 25.0
        }
    );
    assert_eq!(
        resize_rect(r, HandleKind::LeftCenter, pt(100.0, 0.0), 1.0, 1.0),
        RectXywh {
            x: 49.0,
            y: 10.0,
            width: 1.0,
            height: 30.0
        }
    );
    // The rotate handle is not a resize handle
    assert_eq!(resize_rect(r, HandleKind::Rotate, pt(5.0, 5.0), 1.0, 1.0), r);
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#39
#[test]
fn rotated_resize_keeps_the_opposite_corner_fixed_and_emoji_stay_square() {
    let bounds = Bounds {
        left: 0.0,
        top: 0.0,
        right: 40.0,
        bottom: 20.0,
    };
    let resized = resize_rotated(&bounds, 0.0, pt(60.0, 20.0), HandleKind::BottomRight, 1.0, 1.0).unwrap();
    assert_eq!(
        resized,
        RectXywh {
            x: 0.0,
            y: 0.0,
            width: 60.0,
            height: 20.0
        }
    );
    let sq = Bounds {
        left: 0.0,
        top: 0.0,
        right: 20.0,
        bottom: 20.0,
    };
    assert_eq!(
        resize_square(&sq, 0.0, pt(50.0, 30.0), HandleKind::BottomRight, 16.0).unwrap(),
        RectXywh {
            x: 0.0,
            y: 0.0,
            width: 50.0,
            height: 50.0
        }
    );
    assert_eq!(
        resize_square(&sq, 0.0, pt(5.0, 5.0), HandleKind::BottomRight, 16.0)
            .unwrap()
            .width,
        16.0
    );
    // Edge: a non-resize handle and an empty box give nothing
    assert!(resize_square(&sq, 0.0, pt(5.0, 5.0), HandleKind::Rotate, 16.0).is_none());
    assert!(
        resize_rotated(
            &Bounds::default(),
            0.0,
            pt(1.0, 1.0),
            HandleKind::BottomRight,
            1.0,
            1.0
        )
        .is_none()
    );
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#40
#[test]
fn rotation_snaps_to_45_degrees_with_shift_and_snapping_a_drag_keeps_its_length() {
    assert!((rotation_from_pointer(pt(0.0, 0.0), pt(10.0, 0.0), false) - 90.0).abs() < 1e-9);
    assert_eq!(rotation_from_pointer(pt(0.0, 0.0), pt(10.0, -1.0), true), 90.0);
    assert!(rotation_from_pointer(pt(0.0, 0.0), pt(0.0, -10.0), false).abs() < 1e-9);
    let snapped = snap_to_45_degrees(pt(0.0, 0.0), pt(10.0, 4.0));
    assert!(snapped.y.abs() < 1e-9);
    assert!((snapped.x.hypot(snapped.y) - 10.0_f64.hypot(4.0)).abs() < 1e-9);
    // A zero-length drag has no direction
    assert_eq!(snap_to_45_degrees(pt(1.0, 1.0), pt(1.0, 1.0)), pt(1.0, 1.0));
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#41
#[test]
fn crop_handles_clamp_to_the_canvas_with_a_16_px_minimum() {
    let original = RectXywh {
        x: 50.0,
        y: 50.0,
        width: 100.0,
        height: 60.0,
    };
    assert_eq!(
        crop_resize_bounds(
            CropHandle::BottomRight,
            pt(0.0, 0.0),
            pt(500.0, 500.0),
            original,
            200.0,
            100.0
        ),
        RectXywh {
            x: 50.0,
            y: 50.0,
            width: 150.0,
            height: 50.0
        }
    );
    assert_eq!(
        crop_resize_bounds(
            CropHandle::TopLeft,
            pt(0.0, 0.0),
            pt(140.0, 100.0),
            original,
            200.0,
            100.0
        ),
        RectXywh {
            x: 134.0,
            y: 84.0,
            width: 16.0,
            height: 16.0
        }
    );
    assert_eq!(
        crop_resize_bounds(
            CropHandle::Move,
            pt(60.0, 60.0),
            pt(500.0, -50.0),
            original,
            200.0,
            100.0
        ),
        RectXywh {
            x: 100.0,
            y: 0.0,
            width: 100.0,
            height: 60.0
        }
    );
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#42
#[test]
fn handles_of_each_annotation_kind() {
    let r = rect("r", (10.0, 10.0), (50.0, 30.0));
    // Handle order is clockwise from the top-left, with rotate last
    let kinds: Vec<HandleKind> = get_handles(&r, None).iter().map(|h| h.kind).collect();
    assert_eq!(
        kinds,
        vec![
            HandleKind::TopLeft,
            HandleKind::TopCenter,
            HandleKind::TopRight,
            HandleKind::RightCenter,
            HandleKind::BottomRight,
            HandleKind::BottomCenter,
            HandleKind::BottomLeft,
            HandleKind::LeftCenter,
            HandleKind::Rotate
        ]
    );
    let handles = get_handles(&r, None);
    // The rotate handle floats above the top edge
    assert_eq!(
        handles
            .iter()
            .find(|h| h.kind == HandleKind::Rotate)
            .unwrap()
            .position,
        pt(30.0, -20.0)
    );
    assert!(is_rotatable(&r));
    assert_eq!(
        hit_handle(&handles, pt(52.0, 32.0)),
        Some(HandleKind::BottomRight)
    );
    assert_eq!(hit_handle(&handles, pt(300.0, 300.0)), None);
    let mut spot = create_annotation(AnnotationType::Spotlight, "s");
    spot.start_point = pt(0.0, 0.0);
    spot.end_point = pt(10.0, 10.0);
    assert_eq!(get_handles(&spot, None).len(), 8);
    // Freehand and cursor annotations have no resize handles
    assert!(get_handles(&create_annotation(AnnotationType::Freehand, "f"), None).is_empty());
    assert!(get_handles(&create_annotation(AnnotationType::Cursor, "c"), None).is_empty());
    let mut balloon = create_annotation(AnnotationType::SpeechBalloon, "b");
    balloon.start_point = pt(0.0, 0.0);
    balloon.end_point = pt(100.0, 50.0);
    assert!(
        get_handles(&balloon, None)
            .iter()
            .any(|h| h.kind == HandleKind::BalloonTail)
    );
    let mut number = create_number("n");
    // A number without a tail has nothing to drag
    if let Kind::Number { tail_enabled, .. } = &mut number.kind {
        *tail_enabled = false;
    }
    assert!(get_handles(&number, None).is_empty());
    assert!(!is_rotatable(&create_annotation(
        AnnotationType::SmartEraser,
        "e"
    )));
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#43
#[test]
fn annotation_transforms_orthogonal_and_arbitrary_rotation_and_flips() {
    let r = rect("r", (10.0, 20.0), (30.0, 40.0));
    // A quarter turn maps the rectangle around the canvas centre
    let turned = &rotate_annotations_orthogonal(std::slice::from_ref(&r), 270, 100.0, 50.0)[0];
    assert_eq!(
        (turned.start_point, turned.end_point, turned.rotation_angle),
        (pt(20.0, 90.0), pt(40.0, 70.0), 270.0)
    );
    let arbitrary =
        &rotate_annotations_arbitrary(std::slice::from_ref(&r), 180.0, 100.0, 50.0, 100.0, 50.0, true)[0];
    assert!((arbitrary.start_point.x - 90.0).abs() < 1e-9);
    assert!((arbitrary.start_point.y - 30.0).abs() < 1e-9);
    let mut tilted = r;
    tilted.rotation_angle = 30.0;
    let flipped = &flip_annotations(&[tilted], true, false, 100.0, 50.0)[0];
    assert_eq!(
        (flipped.start_point, flipped.rotation_angle),
        (pt(90.0, 20.0), 330.0)
    );
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#44
#[test]
fn content_bounds_and_the_auto_crop_region() {
    let image = with_pixel(&solid(20, 10, 255, 255, 255), 5, 4, [0, 0, 0, 255]);
    // A single dark pixel on white defines the content box
    assert_eq!(
        find_content_bounds(&image, 10),
        Some(IntBox {
            left: 5,
            top: 4,
            right: 6,
            bottom: 5
        })
    );
    assert_eq!(find_content_bounds(&solid(5, 5, 9, 9, 9), 0), None);
    assert_eq!(
        auto_crop_region(Some(&image), 40.0, 20.0),
        RectXywh {
            x: 10.0,
            y: 8.0,
            width: 2.0,
            height: 2.0
        }
    );
    assert_eq!(
        auto_crop_region(Some(&solid(5, 5, 9, 9, 9)), 5.0, 5.0),
        RectXywh {
            x: 0.0,
            y: 0.0,
            width: 5.0,
            height: 5.0
        }
    );
    assert_eq!(
        auto_crop_region(None, 7.0, 8.0),
        RectXywh {
            x: 0.0,
            y: 0.0,
            width: 7.0,
            height: 8.0
        }
    );
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#28
#[test]
fn cut_out_joins_the_rest_and_refuses_invalid_ranges() {
    let image = solid(10, 4, 1, 1, 1);
    let cut = cut_out_image(&image, 6, 2, true);
    assert_eq!((cut.width(), cut.height()), (6, 4));
    let rows = cut_out_image(&image, 1, 3, false);
    assert_eq!((rows.width(), rows.height()), (10, 2));
    // Edge: an empty range and a range covering everything return the picture unchanged
    assert_eq!(cut_out_image(&image, 3, 3, true), image);
    assert_eq!(cut_out_image(&image, 0, 10, true), image);
}

proptest! {
    /// Covers: [F-ED-29]
    #[test]
    fn crop_bounds_always_stay_inside_the_canvas(
        x in -50.0f64..400.0, y in -50.0f64..400.0, tag in 0usize..9,
        ox in 0.0f64..100.0, oy in 0.0f64..50.0, w in 16.0f64..100.0, h in 16.0f64..50.0,
    ) {
        let tags = [CropHandle::TopLeft, CropHandle::TopCenter, CropHandle::TopRight, CropHandle::RightCenter, CropHandle::BottomRight,
            CropHandle::BottomCenter, CropHandle::BottomLeft, CropHandle::LeftCenter, CropHandle::Move];
        let original = RectXywh { x: ox, y: oy, width: w, height: h };
        let r = crop_resize_bounds(tags[tag], pt(0.0, 0.0), pt(x, y), original, 200.0, 100.0);
        // Never outside the canvas, never below the minimum
        prop_assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.width <= 200.0 + 1e-9 && r.y + r.height <= 100.0 + 1e-9);
        prop_assert!(r.width >= 16.0 && r.height >= 16.0);
    }

    /// Covers: [F-ED-29]
    #[test]
    fn four_quarter_turns_restore_the_annotation(ax in 0.0f64..100.0, ay in 0.0f64..50.0) {
        let r = rect("r", (ax, ay), (ax + 5.0, ay + 5.0));
        let mut list = vec![r.clone()];
        let (mut w, mut h) = (100.0, 50.0);
        // Four 90° turns, the canvas swapping its sides each time
        for _ in 0..4 {
            list = rotate_annotations_orthogonal(&list, 90, w, h);
            std::mem::swap(&mut w, &mut h);
        }
        // Equal up to floating-point rounding of the repeated mapping
        prop_assert!((list[0].start_point.x - r.start_point.x).abs() < 1e-9);
        prop_assert!((list[0].start_point.y - r.start_point.y).abs() < 1e-9);
        prop_assert_eq!(list[0].rotation_angle, 0.0);
    }
}
