//! Edge cases of the R3-15 renderers: invalid numbers, off-canvas and zero-size annotations, extreme parameters, helpers.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::chunks_exact_to_as_chunks,
    clippy::indexing_slicing
)]

use sx_annotations::*;
use sx_raster::RgbaImage;

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, (0..width * height).flat_map(|_| c).collect()).unwrap()
}

fn boxed(mut a: Annotation, start: Pt, end: Pt) -> Annotation {
    a.start_point = start;
    a.end_point = end;
    a
}

fn draw(base: &RgbaImage, annotations: &[Annotation]) -> RgbaImage {
    render_annotations(&RenderContext::default(), base, annotations).unwrap()
}

fn every_type() -> Vec<Annotation> {
    [
        AnnotationType::Rectangle,
        AnnotationType::Ellipse,
        AnnotationType::Line,
        AnnotationType::Arrow,
        AnnotationType::Freehand,
        AnnotationType::Crop,
        AnnotationType::CutOut,
        AnnotationType::Image,
        AnnotationType::Cursor,
        AnnotationType::Emoji,
        AnnotationType::SmartEraser,
        AnnotationType::Text,
        AnnotationType::Number,
        AnnotationType::SpeechBalloon,
        AnnotationType::Blur,
        AnnotationType::Pixelate,
        AnnotationType::Highlight,
        AnnotationType::Magnify,
        AnnotationType::Spotlight,
    ]
    .into_iter()
    .map(|t| create_annotation(t, "x"))
    .collect()
}

/// Covers: [F-ED-12]
#[test]
fn no_annotations_returns_the_picture() {
    let base = solid(20, 10, [1, 2, 3, 255]);
    assert_eq!(draw(&base, &[]).data(), base.data());
}

/// Covers: [F-ED-12]
#[test]
fn non_finite_coordinates_are_skipped_not_fatal() {
    let base = solid(40, 30, [255; 4]);
    // Every invalid number
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        // Every kind of annotation with a bad end point renders without error
        for a in every_type() {
            let mut a = boxed(a, pt(5.0, 5.0), pt(bad, 20.0));
            a.stroke_width = 3.0;
            a.rotation_angle = bad;
            let out = render_annotations(&RenderContext::default(), &base, &[a]);
            assert!(out.is_ok(), "{bad} must not fail the render");
        }
    }
}

/// Covers: [F-ED-12]
#[test]
fn off_canvas_annotations_leave_the_picture_alone() {
    // Far outside in each direction
    let base = solid(40, 30, [255; 4]);
    let mut r = boxed(create_rectangle("r"), pt(500.0, 500.0), pt(600.0, 600.0));
    r.fill_color = "#FF0000".into();
    let mut shadowed = r.clone();
    shadowed.shadow_enabled = true;
    let mut e = boxed(create_ellipse("e"), pt(-300.0, -300.0), pt(-100.0, -100.0));
    e.fill_color = "#FF0000".into();
    assert_eq!(draw(&base, &[r, shadowed, e]).data(), base.data());
}

/// Covers: [F-ED-12]
#[test]
fn zero_size_and_zero_width_shapes_draw_nothing_harmful() {
    let base = solid(40, 30, [255; 4]);
    let mut r = boxed(create_rectangle("r"), pt(10.0, 10.0), pt(10.0, 10.0));
    r.stroke_width = 0.0;
    r.fill_color = "#FF0000".into();
    assert_eq!(draw(&base, &[r]).data(), base.data());
    // A zero-length line and a zero-width stroke leave the picture as it is
    let mut l = boxed(create_line("l"), pt(10.0, 10.0), pt(10.0, 10.0));
    l.stroke_width = 0.0;
    assert_eq!(draw(&base, &[l]).data(), base.data());
}

/// Covers: [F-ED-12]
#[test]
fn extreme_parameters_finish() {
    // Huge stroke, shadow, amount and rotation must all terminate
    let base = solid(50, 40, [200, 100, 50, 255]);
    let huge = 1.0e9;
    // Every type gets the extreme values
    let mut shapes = Vec::new();
    // Each type with extreme geometry
    for mut a in every_type() {
        a.start_point = pt(5.0, 5.0);
        a.end_point = pt(45.0, 35.0);
        a.stroke_width = huge;
        a.shadow_enabled = true;
        a.shadow_blur_radius = huge;
        a.shadow_offset_x = -huge;
        a.rotation_angle = 1.0e12;
        // Type-specific extremes
        match &mut a.kind {
            Kind::Rectangle { corner_radius, .. } | Kind::SmartEraser { corner_radius, .. } => {
                *corner_radius = huge
            }
            Kind::Blur(p) | Kind::Pixelate(p) | Kind::Highlight(p) | Kind::Magnify(p) => p.amount = huge,
            Kind::Spotlight {
                darken_opacity,
                blur_amount,
                ..
            } => {
                *darken_opacity = huge;
                *blur_amount = 500.0;
            }
            _ => {}
        }
        shapes.push(a);
    }
    // Each one alone, so a failure names its type
    for a in shapes {
        let ty = a.annotation_type();
        let out = render_annotations(&RenderContext::default(), &base, &[a]);
        assert!(out.is_ok(), "{ty:?} failed: {:?}", out.err());
    }
}

/// Covers: [F-ED-12]
#[test]
fn hair_thin_dashed_stroke_on_a_huge_shape_terminates() {
    // The dash cap bounds the work
    let base = solid(50, 50, [255; 4]);
    let mut r = with_dash(boxed(create_rectangle("r"), pt(0.0, 0.0), pt(1.0e7, 1.0e7)));
    r.stroke_width = 0.001;
    r.stroke_color = "#000000".into();
    let started = std::time::Instant::now();
    assert!(render_annotations(&RenderContext::default(), &base, &[r]).is_ok());
    assert!(started.elapsed().as_secs() < 30);
}

fn with_dash(mut a: Annotation) -> Annotation {
    // Only rectangles carry the border style here
    if let Kind::Rectangle { border_style, .. } = &mut a.kind {
        *border_style = BorderStyle::DashDotDot;
    }
    a
}

/// Covers: [F-ED-12]
#[test]
fn dash_patterns_are_multiples_of_the_stroke_width() {
    // Each style has a fixed pattern
    assert_eq!(dash_array(BorderStyle::Solid, 4.0), None);
    assert_eq!(dash_array(BorderStyle::Dash, 2.0), Some(vec![6.0, 2.0]));
    assert_eq!(dash_array(BorderStyle::Dot, 2.0), Some(vec![2.0, 2.0]));
    assert_eq!(
        dash_array(BorderStyle::DashDot, 1.0),
        Some(vec![3.0, 1.0, 1.0, 1.0])
    );
    assert_eq!(
        dash_array(BorderStyle::DashDotDot, 1.0),
        Some(vec![3.0, 1.0, 1.0, 1.0, 1.0, 1.0])
    );
}

/// Covers: [F-ED-12]
#[test]
fn crop_and_cut_out_never_reach_the_output() {
    let base = solid(30, 30, [9, 9, 9, 255]);
    let crop = boxed(create_crop("c"), pt(5.0, 5.0), pt(20.0, 20.0));
    let cut = boxed(create_cut_out("k"), pt(5.0, 5.0), pt(20.0, 20.0));
    assert_eq!(draw(&base, &[crop, cut]).data(), base.data());
}

/// Covers: [F-ED-12]
#[test]
fn region_edge_cases() {
    let base = solid(30, 20, [9, 9, 9, 255]);
    let context = RenderContext::default();
    let at = |x, y, width, height| PixelRect { x, y, width, height };
    // Zero-size, negative-size and far-away regions miss the picture
    for region in [
        at(5, 5, 0, 0),
        at(5, 5, -4, 3),
        at(-50, -50, 10, 10),
        at(30, 0, 5, 5),
    ] {
        assert!(
            render_annotations_region(&context, &base, &[], region)
                .unwrap()
                .is_none()
        );
    }
    // A region covering more than the picture is the whole render
    let whole = render_annotations_region(&context, &base, &[], at(-10, -10, 500, 500))
        .unwrap()
        .unwrap();
    assert_eq!((whole.width(), whole.height()), (30, 20));
}

/// Covers: [F-ED-14]
#[test]
fn effect_bitmap_rejects_non_effects_and_absurd_sizes() {
    let source = solid(20, 20, [1, 2, 3, 255]);
    let rect = boxed(create_rectangle("r"), pt(0.0, 0.0), pt(10.0, 10.0));
    assert!(effect_bitmap(None, &source, &rect).unwrap().is_none());
    // Absurd sizes are an error, not an allocation
    let huge = boxed(create_blur("b"), pt(0.0, 0.0), pt(1.0e9, 1.0e9));
    assert!(effect_bitmap(None, &source, &huge).is_err());
    // NaN bounds have no area
    let nan = boxed(create_blur("b"), pt(f64::NAN, 0.0), pt(10.0, 10.0));
    assert!(effect_bitmap(None, &source, &nan).unwrap().is_none());
}

/// Covers: [F-ED-14]
#[test]
fn pixelate_and_blur_whole_picture_extremes() {
    let source = solid(16, 16, [10, 20, 30, 255]);
    // A pixel size larger than the picture keeps one pixel; amounts below 1 act as 1
    let big = pixelate_whole_picture(&source, 1000.0).unwrap();
    assert_eq!((big.width(), big.height()), (16, 16));
    assert_eq!(
        pixelate_whole_picture(&source, -3.0).unwrap().data(),
        source.data()
    );
    // A blur of a flat picture is flat, also with a huge sigma and with none
    assert_eq!(blur_whole_picture(&source, 0.0).unwrap().data(), source.data());
    let flat = blur_whole_picture(&source, 50.0).unwrap();
    assert!(
        flat.data()
            .chunks_exact(4)
            .all(|p| p[0].abs_diff(10) <= 1 && p[3] == 255)
    );
}

/// Covers: [F-ED-14]
#[test]
fn highlight_caps_channels_and_defaults_to_yellow() {
    // Capping and the empty-colour default
    let source = solid(2, 2, [200, 200, 200, 128]);
    let out = highlight_pixels(&source, "").unwrap();
    assert_eq!(&out.data()[..4], &[200, 200, 0, 128]);
    let red = highlight_pixels(&source, "#FF0000").unwrap();
    assert_eq!(&red.data()[..4], &[200, 0, 0, 128]);
}

/// Covers: [F-ED-13]
#[test]
fn text_helpers() {
    // Alignment, insets and boxes
    // Trailing empty lines go, inner ones and trailing spaces after text stay
    assert_eq!(finished_text("a\nb\r\n  \n\t"), "a\nb");
    assert_eq!(finished_text("a \n\nb  "), "a \n\nb  ");
    assert_eq!(finished_text("\n\n"), "");
    assert_eq!(finished_text(""), "");
    assert_eq!(text_inset(2.0), 10.0);
    let (start, end) = text_box_around(pt(20.0, 30.0), 50.0, 10.0, 2.0);
    assert_eq!((start, end), (pt(10.0, 20.0), pt(80.0, 50.0)));
    assert_eq!(align_offset(TextHorizontalAlignment::Left, 100.0, 40.0), 0.0);
    assert_eq!(align_offset(TextHorizontalAlignment::Center, 100.0, 40.0), 30.0);
    assert_eq!(align_offset(TextHorizontalAlignment::Right, 100.0, 40.0), 60.0);
    let mut t = boxed(create_text("t"), pt(10.0, 10.0), pt(60.0, 40.0));
    t.stroke_width = 3.0;
    assert_eq!(text_origin_of(&t), pt(21.0, 21.0));
}

/// Covers: [F-ED-08]
/// Ports: R3-16 editor-core#49
#[test]
fn font_face_choice() {
    let face = |family: &str, style: &str| FontFaceInfo {
        family: family.into(),
        style: style.into(),
    };
    assert_eq!(pick_font_face(&[], "Arial", false, false), None);
    let faces = [
        face("Inter", "Regular"),
        face("Inter", "Bold"),
        face("Inter", "Italic"),
        face("Arial", "Regular"),
    ];
    // The requested family, closest weight and slant
    assert_eq!(pick_font_face(&faces, "inter", true, false), Some(1));
    assert_eq!(pick_font_face(&faces, " Inter ", false, true), Some(2));
    // Not installed: a fallback family (Arial), then the first face
    assert_eq!(pick_font_face(&faces, "Nope", false, false), Some(3));
    assert_eq!(
        pick_font_face(&[face("Odd", "Regular")], "Nope", false, false),
        Some(0)
    );
    // An empty family goes straight to the fallbacks
    assert_eq!(pick_font_face(&faces, "", false, false), Some(3));
}

/// Covers: [F-ED-15] [F-ED-16]
#[test]
fn insertion_assets() {
    let pixels = solid(40, 20, [1, 2, 3, 255]);
    // Fitted: scaled down only, keeping the aspect ratio
    assert_eq!(fitted_size(40, 20, 0.0), (40.0, 20.0));
    assert_eq!(fitted_size(40, 20, f64::NAN), (40.0, 20.0));
    assert_eq!(fitted_size(40, 20, 100.0), (40.0, 20.0));
    assert_eq!(fitted_size(40, 20, 20.0), (20.0, 10.0));
    let image = insert_image("i", "a.png", pixels.clone(), pt(100.0, 50.0), 20.0);
    assert_eq!(
        (image.start_point, image.end_point),
        (pt(90.0, 45.0), pt(110.0, 55.0))
    );
    assert_eq!(image.stroke_width, 0.0);
    assert_eq!(image.pixels(), Some(&pixels));
    let cursor = insert_cursor("c", CursorType::Hand, pixels.clone(), pt(0.0, 0.0), 0.0);
    assert!(matches!(
        cursor.kind,
        Kind::Cursor {
            cursor_type: CursorType::Hand,
            ..
        }
    ));
    assert_eq!(cursor.start_point, pt(-20.0, -10.0));
    let emoji = insert_emoji("e", "1F600", "grinning", pixels, pt(10.0, 10.0), 10.0);
    // The emoji keeps its code point and name
    match &emoji.kind {
        Kind::Emoji {
            unicode_sequence,
            display_name,
            ..
        } => assert_eq!(
            (unicode_sequence.as_str(), display_name.as_str()),
            ("1F600", "grinning")
        ),
        _ => panic!("not an emoji"),
    }
    // An inserted picture renders into its box
    let out = draw(
        &solid(30, 30, [255; 4]),
        &[insert_image(
            "i",
            "",
            solid(4, 4, [0, 0, 255, 255]),
            pt(15.0, 15.0),
            10.0,
        )],
    );
    assert_eq!(&out.data()[(15 * 30 + 15) * 4..][..4], &[0, 0, 255, 255]);
}

/// Covers: [F-ED-12]
#[test]
fn cache_invalidate_forgets_the_picture() {
    // Edit in place, invalidate, render again
    let cache = RenderCache::new();
    let context = RenderContext {
        cache: Some(&cache),
        ..RenderContext::default()
    };
    // A blur with a known pixel size
    let mut blur = boxed(create_blur("b"), pt(2.0, 2.0), pt(12.0, 12.0));
    // A fixed pixel amount
    if let Kind::Blur(p) = &mut blur.kind {
        p.amount = 3.0;
    }
    let a = solid(20, 20, [10, 10, 10, 255]);
    let first = render_annotations(&context, &a, &[blur.clone()]).unwrap();
    // The same picture size with other pixels: the cache must not serve the old result after invalidation
    let mut data = a.data().to_vec();
    // Invert the colour channels in place
    for p in data.chunks_exact_mut(4) {
        p[0] = 200;
    }
    let b = RgbaImage::new(20, 20, data).unwrap();
    cache.invalidate();
    let second = render_annotations(&context, &b, &[blur]).unwrap();
    assert_ne!(first.data(), second.data());
    assert_eq!(second.data()[0], 200);
}
