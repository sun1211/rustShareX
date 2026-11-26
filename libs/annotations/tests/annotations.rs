//! Port of `$TS packages/core/test/editor/annotations.test.ts` (card R3-15): defaults, colours, step labels, bounds, hit tests,
//! curves, arrow geometry, tails, move/scale/clone, cut-out, smart eraser fill and the changed paint region.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::indexing_slicing
)]

use sx_annotations::*;
use sx_raster::RgbaImage;

/// A fixed measurer so the step radius is predictable: 10 px per character, ascent 8, descent 2.
struct Measurer;

impl TextMeasurer for Measurer {
    fn measure(&self, text: &str, _size: f64, _bold: bool) -> TextExtent {
        TextExtent {
            width: text.chars().count() as f64 * 10.0,
            ascent: 8.0,
            descent: 2.0,
        }
    }
}

const ENV: Env<'static> = Some(&Measurer);

fn hit(a: &Annotation, p: Pt) -> bool {
    hit_test(a, p, 5.0, None)
}

fn boxed(mut a: Annotation, start: Pt, end: Pt) -> Annotation {
    a.start_point = start;
    a.end_point = end;
    a
}

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, (0..width * height).flat_map(|_| c).collect()).unwrap()
}

fn curve_of(a: &Annotation) -> (Pt, bool) {
    match &a.kind {
        Kind::Line {
            curve_point,
            curve_point_activated,
            ..
        }
        | Kind::Arrow {
            curve_point,
            curve_point_activated,
            ..
        } => (*curve_point, *curve_point_activated),
        _ => panic!("not a line or arrow"),
    }
}

fn arrow_with(style: ArrowStyle) -> Annotation {
    // A default arrow with the style and a visible stroke
    let mut a = boxed(create_arrow("a"), pt(0.0, 0.0), pt(100.0, 0.0));
    a.stroke_width = 4.0;
    // Set the style
    if let Kind::Arrow { style: s, .. } = &mut a.kind {
        *s = style;
    }
    a
}

fn tail_of(a: &Annotation) -> (Pt, bool, bool) {
    match &a.kind {
        Kind::Number {
            tail_point,
            tail_point_initialized,
            tail_enabled,
            ..
        }
        | Kind::SpeechBalloon {
            tail_point,
            tail_point_initialized,
            tail_enabled,
            ..
        } => (*tail_point, *tail_point_initialized, *tail_enabled),
        _ => panic!("no tail"),
    }
}

fn set_tail(a: &mut Annotation, point: Pt, initialized: bool, enabled: bool) {
    // Only numbers carry these tail members
    if let Kind::Number {
        tail_point,
        tail_point_initialized,
        tail_enabled,
        ..
    }
    | Kind::SpeechBalloon {
        tail_point,
        tail_point_initialized,
        tail_enabled,
        ..
    } = &mut a.kind
    {
        *tail_point = point;
        *tail_point_initialized = initialized;
        *tail_enabled = enabled;
    }
}

fn set_ellipse(a: &mut Annotation, value: bool) {
    if let Kind::Blur(e) | Kind::Pixelate(e) | Kind::Highlight(e) | Kind::Magnify(e) = &mut a.kind {
        e.is_ellipse = value;
    }
}

fn set_points(a: &mut Annotation, new_points: Vec<Pt>) {
    if let Kind::Freehand { points, .. } = &mut a.kind {
        *points = new_points;
    }
}

fn points_of(a: &Annotation) -> Vec<Pt> {
    match &a.kind {
        Kind::Freehand { points, .. } => points.clone(),
        _ => panic!("not freehand"),
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> sx_color::Rgba {
    sx_color::Rgba { r, g, b, a }
}

/// Covers: [F-ED-05] [FS-14-06]
#[test]
fn creates_all_19_types_with_the_original_defaults() {
    // Every discriminator creates its own type with the shared base defaults
    for kind in ALL_TYPES {
        let a = create_annotation(kind, &format!("id-{kind:?}"));
        assert_eq!(a.annotation_type(), kind);
        assert_eq!(
            (a.id.clone(), a.z_index, a.rotation_angle),
            (format!("id-{kind:?}"), 0, 0.0)
        );
    }
    assert_eq!(ALL_TYPES.len(), 19);
    let r = create_rectangle("r");
    assert_eq!(r.stroke_color, "#ef4444");
    assert_eq!(r.stroke_width, 4.0);
    assert_eq!(r.fill_color, "#00000000");
    assert!(!r.shadow_enabled);
    // `$ORIG` Annotation: blur 4, opacity 1, offset 3/3 (the `$TS` test expected 2 / 0.6 / 1 / 1)
    assert_eq!(r.shadow_color, "#80000000");
    assert_eq!(
        (
            r.shadow_blur_radius,
            r.shadow_opacity,
            r.shadow_offset_x,
            r.shadow_offset_y
        ),
        (4.0, 1.0, 3.0, 3.0)
    );
    assert!(matches!(
        r.kind,
        Kind::Rectangle {
            border_style: BorderStyle::Solid,
            corner_radius
        } if corner_radius == 0.0
    ));
}

/// Covers: [F-ED-05]
#[test]
fn type_specific_defaults() {
    // Each factory sets its own members
    // Each type overrides some of the base defaults
    let b = create_speech_balloon("b");
    assert_eq!(
        (b.stroke_width, b.stroke_color.as_str(), b.fill_color.as_str()),
        (2.0, "#FF000000", "#FFFFFFFF")
    );
    assert!(matches!(
        b.kind,
        Kind::SpeechBalloon { font_size, corner_radius, tail_enabled: true, .. } if font_size == 20.0 && corner_radius == 10.0
    ));
    let n = create_number("n");
    assert!(matches!(
        &n.kind,
        Kind::Number { number: 1, step_type: StepType::Numeric, font_size, text_color, is_bold: true, tail_enabled: true, .. }
            if *font_size == 24.0 && text_color == "#FFFFFFFF"
    ));
    let t = create_text("t");
    assert!(matches!(
        &t.kind,
        Kind::Text { font_size, font_family, horizontal_alignment: TextHorizontalAlignment::Center, text_color, .. }
            if *font_size == 48.0 && font_family == "Segoe UI" && text_color == "#FF000000"
    ));
    let s = create_smart_eraser("s");
    assert_eq!(
        (s.stroke_color.as_str(), s.fill_color.as_str(), s.stroke_width),
        ("#80FF0000", "#80FF0000", 0.0)
    );
    assert!(matches!(
        s.kind,
        Kind::SmartEraser {
            fill_mode: SmartEraserFillMode::SolidColor,
            ..
        }
    ));
    let x = create_blur("x");
    assert_eq!((x.stroke_width, x.stroke_color.as_str()), (0.0, "#00000000"));
    assert_eq!(x.effect().unwrap().amount, 10.0);
    assert_eq!(
        create_annotation(AnnotationType::Magnify, "m")
            .effect()
            .unwrap()
            .amount,
        2.0
    );
    let h = create_annotation(AnnotationType::Highlight, "h");
    assert_eq!(
        (h.fill_color.as_str(), h.stroke_color.as_str()),
        ("#FFFF00", "Transparent")
    );
    assert!(matches!(
        create_spotlight("p").kind,
        Kind::Spotlight { darken_opacity, blur_amount, is_ellipse: false, .. } if darken_opacity == 180.0 && blur_amount == 0.0
    ));
}

/// Covers: [F-ED-05]
#[test]
fn parses_annotation_colors() {
    // Hex forms of 3, 4, 6 and 8 digits, then names and bad input
    assert_eq!(parse_annotation_color("#ef4444"), rgba(239, 68, 68, 255));
    assert_eq!(parse_annotation_color("#80000000"), rgba(0, 0, 0, 128));
    assert_eq!(parse_annotation_color("#f00"), rgba(255, 0, 0, 255));
    assert_eq!(parse_annotation_color("#8f00"), rgba(255, 0, 0, 136));
    assert_eq!(parse_annotation_color("Transparent").a, 0);
    assert_eq!(parse_annotation_color("Red"), rgba(255, 0, 0, 255));
    assert_eq!(parse_annotation_color(""), rgba(0, 0, 0, 0));
    assert_eq!(parse_annotation_color("#12"), rgba(0, 0, 0, 0));
}

/// Covers: [F-ED-05]
#[test]
fn formats_step_numbers_as_numbers_letters_and_roman_numerals() {
    let letters = |ns: &[i32], t| ns.iter().map(|n| format_step(*n, t)).collect::<Vec<_>>();
    assert_eq!(
        letters(&[1, 2, 26, 27, 52, 53], StepType::UppercaseLetter),
        ["A", "B", "Z", "AA", "AZ", "BA"]
    );
    assert_eq!(letters(&[1, 27], StepType::LowercaseLetter), ["a", "aa"]);
    assert_eq!(
        letters(&[4, 9, 14, 40, 90, 1994], StepType::UppercaseRoman),
        ["IV", "IX", "XIV", "XL", "XC", "MCMXCIV"]
    );
    assert_eq!(format_step(4, StepType::LowercaseRoman), "iv");
    // Zero and negative values print as plain numbers
    assert_eq!(
        [
            format_step(0, StepType::UppercaseLetter),
            format_step(-3, StepType::UppercaseRoman),
            format_step(7, StepType::Numeric)
        ],
        ["0", "-3", "7"]
    );
    assert_eq!(step_preview_text(StepType::UppercaseRoman), "I, II, III ...");
    assert_eq!(step_preview_text(StepType::Numeric), "1, 2, 3 ...");
}

/// Covers: [F-ED-06]
#[test]
fn rectangle_bounds_and_hit_test_respect_tolerance_and_rotation() {
    let rect = boxed(create_rectangle("r"), pt(100.0, 50.0), pt(20.0, 10.0));
    assert_eq!(
        get_bounds(&rect, None),
        Bounds {
            left: 20.0,
            top: 10.0,
            right: 100.0,
            bottom: 50.0
        }
    );
    assert!(hit(&rect, pt(60.0, 30.0)));
    // Just outside the box is a hit within the tolerance of 5 but not beyond
    assert!(hit(&rect, pt(104.0, 30.0)));
    assert!(!hit(&rect, pt(110.0, 30.0)));
    // Rotated by 90 degrees: a wide box becomes tall; (50, 5) lies above the box normally but inside the rotated one
    let mut tall = boxed(create_rectangle("t"), pt(0.0, 40.0), pt(100.0, 60.0));
    tall.rotation_angle = 90.0;
    assert!(hit(&tall, pt(50.0, 5.0)));
    tall.rotation_angle = 0.0;
    assert!(!hit(&tall, pt(50.0, 5.0)));
}

/// Covers: [F-ED-06]
#[test]
fn ellipse_hits_follow_the_ellipse_not_its_corners() {
    let e = boxed(create_ellipse("e"), pt(0.0, 0.0), pt(100.0, 50.0));
    assert!(hit(&e, pt(50.0, 25.0)));
    assert!(!hit(&e, pt(2.0, 2.0)));
    assert!(hit(&e, pt(-3.0, 25.0)));
}

/// Covers: [F-ED-06]
#[test]
fn freehand_bounds_and_hit_test_use_the_path_points() {
    // An empty path first, then a three-point polyline
    let empty = create_freehand("f");
    assert_eq!(get_bounds(&empty, None), Bounds::default());
    let mut line = empty;
    set_points(&mut line, vec![pt(0.0, 0.0), pt(100.0, 0.0), pt(100.0, 100.0)]);
    assert_eq!(
        get_bounds(&line, None),
        Bounds {
            left: 0.0,
            top: 0.0,
            right: 100.0,
            bottom: 100.0
        }
    );
    assert!(hit(&line, pt(50.0, 3.0)));
    assert!(!hit(&line, pt(50.0, 50.0)));
    assert!(hit(&line, pt(103.0, 60.0)));
}

/// Covers: [F-ED-06]
#[test]
fn text_boxes_are_at_least_10_by_10_crop_hits_border_cut_out_hits_line() {
    // Each case builds its annotation and probes points
    let text = boxed(create_text("t"), pt(5.0, 5.0), pt(7.0, 6.0));
    assert_eq!(
        get_bounds(&text, None),
        Bounds {
            left: 5.0,
            top: 5.0,
            right: 15.0,
            bottom: 15.0
        }
    );
    let crop = boxed(create_crop("c"), pt(0.0, 0.0), pt(100.0, 100.0));
    assert!(!hit(&crop, pt(50.0, 50.0)));
    assert!(hit(&crop, pt(2.0, 50.0)));
    // A vertical cut-out first
    let mut cut = boxed(create_cut_out("v"), pt(40.0, 0.0), pt(60.0, 100.0));
    // Switch to vertical
    if let Kind::CutOut { is_vertical } = &mut cut.kind {
        *is_vertical = true;
    }
    assert!(hit(&cut, pt(52.0, 30.0)));
    assert!(!hit(&cut, pt(70.0, 30.0)));
    // Then the horizontal one
    if let Kind::CutOut { is_vertical } = &mut cut.kind {
        *is_vertical = false;
    }
    assert!(hit(&cut, pt(0.0, 52.0)));
}

/// Covers: [F-ED-06]
#[test]
fn effect_annotations_hit_as_ellipses_when_asked() {
    // Rectangular by default, elliptical when asked
    let mut blur = boxed(create_blur("b"), pt(0.0, 0.0), pt(100.0, 100.0));
    set_ellipse(&mut blur, true);
    assert!(hit(&blur, pt(50.0, 50.0)));
    assert!(!hit(&blur, pt(4.0, 4.0)));
    set_ellipse(&mut blur, false);
    assert!(hit(&blur, pt(4.0, 4.0)));
    // The ellipse flag switches the hit shape
    let mut spot = boxed(create_spotlight("s"), pt(0.0, 0.0), pt(100.0, 100.0));
    // Make it an ellipse
    if let Kind::Spotlight { is_ellipse, .. } = &mut spot.kind {
        *is_ellipse = true;
    }
    assert!(!hit(&spot, pt(2.0, 2.0)));
}

/// Covers: [F-ED-07]
#[test]
fn a_line_is_straight_until_its_curve_point_is_dragged() {
    let line = boxed(create_line("l"), pt(0.0, 0.0), pt(100.0, 0.0));
    assert!(!has_curve(&line));
    assert_eq!(path_points(&line, 24), vec![pt(0.0, 0.0), pt(100.0, 0.0)]);
    let activated = ensure_curve_activated(&line);
    assert_eq!(curve_of(&activated), (pt(50.0, 0.0), true));
    assert!(!has_curve(&activated));
    let curved = set_curve_point(&line, pt(50.0, 40.0));
    assert!(has_curve(&curved));
    // The curve passes through the curve point at t = 0.5
    let samples = path_points(&curved, 24);
    assert_eq!(samples.len(), 25);
    assert!((samples[12].x - 50.0).abs() < 1e-6 && (samples[12].y - 40.0).abs() < 1e-6);
    assert!((curved_bounds(&curved).bottom - 40.0).abs() < 1e-6);
    // A hit on the curve, and none on the straight chord
    assert!(hit(&curved, pt(50.0, 40.0)));
    assert!(!hit(&curved, pt(50.0, 0.0)));
    assert!(!has_curve(&reset_curve_point(&curved)));
}

/// Covers: [F-ED-07]
#[test]
fn moving_a_curved_line_moves_its_curve_point_and_endpoint_edits_keep_a_neutral_curve_neutral() {
    // Move first, then edit endpoints
    let line = boxed(create_line("l"), pt(0.0, 0.0), pt(100.0, 0.0));
    let curved = set_curve_point(&line, pt(50.0, 40.0));
    let moved = move_by(&curved, 10.0, 5.0);
    assert_eq!(
        (moved.start_point, curve_of(&moved).0),
        (pt(10.0, 5.0), pt(60.0, 45.0))
    );
    let neutral = ensure_curve_activated(&line);
    let resized = set_endpoints(&neutral, pt(0.0, 0.0), pt(200.0, 0.0));
    assert_eq!(curve_of(&resized).0, pt(100.0, 0.0));
}

/// Covers: [F-ED-07]
#[test]
fn the_modern_arrow_never_curves_other_styles_do() {
    let modern = arrow_with(ArrowStyle::Modern);
    assert!(!has_curve(&set_curve_point(&modern, pt(50.0, 40.0))));
    let classic = arrow_with(ArrowStyle::Classic);
    assert!(has_curve(&set_curve_point(&classic, pt(50.0, 40.0))));
}

/// Covers: [F-ED-08]
#[test]
fn arrow_head_widths_per_style() {
    let widths: Vec<f64> = [
        ArrowStyle::Classic,
        ArrowStyle::Double,
        ArrowStyle::Basic,
        ArrowStyle::Line,
        ArrowStyle::Modern,
    ]
    .into_iter()
    .map(arrow_head_width_multiplier)
    .collect();
    assert_eq!(widths, [2.0, 2.0, 1.75, 1.75, 3.0]);
}

/// Covers: [F-ED-08]
#[test]
fn classic_cap_points_sit_three_half_widths_behind_the_tip() {
    let cap = compute_arrow_cap_points(pt(100.0, 0.0), pt(100.0, 0.0), 8.0).unwrap();
    assert_eq!(cap.left_base, pt(76.0, 8.0));
    assert_eq!(cap.right_base, pt(76.0, -8.0));
    assert_eq!(cap.back_curve_control, pt(84.0, 0.0));
    assert_eq!(cap.back_curve_depth, 4.0);
    // A zero-length tangent has no head
    assert!(compute_arrow_cap_points(pt(0.0, 0.0), pt(0.0, 0.0), 8.0).is_none());
}

/// Covers: [F-ED-09]
#[test]
fn a_freehand_arrow_head_follows_the_stroke_direction_not_the_jitter() {
    // A stroke heading right with a one-pixel wobble in its last step: stroke width 4 -> half width 8, head length 24
    let head =
        freehand_arrow_head(&[pt(0.0, 0.0), pt(40.0, 0.0), pt(80.0, 0.0), pt(100.0, 1.0)], 4.0).unwrap();
    // The head starts with a move and a line
    let (PathCommand::Move(tip), PathCommand::Line(left)) = (head.commands[0], head.commands[1]) else {
        panic!("a head starts with move + line");
    };
    // The tip is the last point; the wings are about a head length behind it
    assert_eq!(tip, pt(100.0, 1.0));
    assert!(left.x < 80.0);
    // Too few points or a stroke that never moved has no direction
    assert!(freehand_arrow_head(&[pt(1.0, 1.0)], 4.0).is_none());
    assert!(freehand_arrow_head(&[pt(1.0, 1.0), pt(1.0, 1.0)], 4.0).is_none());
}

/// Covers: [F-ED-08]
#[test]
fn builds_the_figures_per_style() {
    let counts: Vec<usize> = [
        ArrowStyle::Classic,
        ArrowStyle::Double,
        ArrowStyle::Basic,
        ArrowStyle::Line,
        ArrowStyle::Modern,
    ]
    .into_iter()
    .map(|s| arrow_figures(&arrow_with(s)).len())
    .collect();
    assert_eq!(counts, [2, 3, 2, 2, 1]);
    let modern = arrow_figures(&arrow_with(ArrowStyle::Modern));
    assert_eq!(modern[0].commands.len(), 7);
    // A zero-length arrow is a dot
    let mut zero = arrow_with(ArrowStyle::Classic);
    zero.end_point = pt(0.0, 0.0);
    assert_eq!(
        arrow_figures(&zero),
        vec![ArrowFigure {
            commands: vec![],
            dot: Some(pt(0.0, 0.0))
        }]
    );
    // A curved classic arrow replaces the straight shaft with a quadratic segment
    let curved = arrow_figures(&set_curve_point(&arrow_with(ArrowStyle::Classic), pt(50.0, 30.0)));
    assert!(matches!(
        curved[0].commands.as_slice(),
        [PathCommand::Move(_), PathCommand::Quad(..)]
    ));
}

/// Covers: [F-ED-09]
#[test]
fn the_step_radius_is_the_larger_of_the_font_minimum_and_the_measured_text() {
    // A one-digit number
    let mut one = create_number("n");
    // A small font keeps the radius predictable
    if let Kind::Number { font_size, .. } = &mut one.kind {
        *font_size = 24.0;
    }
    // Font 24: base 16.8; text "1" at 14.4 px: width 10, height 10 -> 5 + max(6, 8.4) = 13.4 -> 16.8
    assert!((number_radius(&one, ENV) - 16.8).abs() < 1e-6);
    // Three characters are wider: 30 / 2 + 8.4 = 23.4
    if let Kind::Number { number, .. } = &mut one.kind {
        *number = 100;
    }
    assert!((number_radius(&one, ENV) - 23.4).abs() < 1e-6);
}

/// Covers: [F-ED-09]
#[test]
fn the_step_tail_exists_only_when_placed_outside_the_circle_and_tangent_to_it() {
    let step = boxed(create_number("n"), pt(100.0, 100.0), pt(100.0, 100.0));
    assert!(number_tail_polygon(&step, ENV).is_none());
    let mut placed = step.clone();
    set_tail(&mut placed, pt(200.0, 100.0), true, true);
    let tail = number_tail_polygon(&placed, ENV).unwrap();
    assert_eq!(tail[1], pt(200.0, 100.0));
    // The base corners are symmetric around the axis and lie on the circle
    let radius = number_radius(&placed, ENV);
    // The base corners sit on the circle
    for corner in [tail[0], tail[2]] {
        assert!((((corner.x - 100.0).powi(2) + (corner.y - 100.0).powi(2)).sqrt() - radius).abs() < 1e-6);
    }
    assert!((tail[0].y + tail[2].y - 200.0).abs() < 1e-6);
    // A tail point inside the circle, or a disabled tail, gives nothing
    let mut inside = placed.clone();
    set_tail(&mut inside, pt(105.0, 100.0), true, true);
    assert!(number_tail_polygon(&inside, ENV).is_none());
    let mut off = placed.clone();
    set_tail(&mut off, pt(200.0, 100.0), true, false);
    assert!(number_tail_polygon(&off, ENV).is_none());
    // Hit tests include the tail, interaction bounds grow to it
    assert!(hit_test(&placed, pt(150.0, 100.0), 5.0, ENV));
    assert!(!hit_test(&placed, pt(150.0, 130.0), 5.0, ENV));
    assert!(get_interaction_bounds(&placed, 0.0, ENV).right >= 200.0);
}

/// Covers: [F-ED-09]
#[test]
fn the_speech_balloon_puts_its_default_tail_30px_below_and_hides_an_inner_tail() {
    let balloon = boxed(create_speech_balloon("b"), pt(0.0, 0.0), pt(100.0, 60.0));
    assert_eq!(balloon_default_tail_point(&balloon), pt(50.0, 90.0));
    assert!(balloon_tail_visible(&balloon));
    let polygon = balloon_tail_polygon(&balloon).unwrap();
    // The tip is the default tail point; both base corners sit on the bottom edge
    assert_eq!(polygon[1], pt(50.0, 90.0));
    assert_eq!([polygon[0].y, polygon[2].y], [60.0, 60.0]);
    let mut off = balloon.clone();
    set_tail(&mut off, pt(0.0, 0.0), false, false);
    assert!(balloon_tail_polygon(&off).is_none());
    let mut inside = balloon.clone();
    set_tail(&mut inside, pt(50.0, 30.0), true, true);
    assert!(!balloon_tail_visible(&inside));
    assert!(balloon_tail_polygon(&inside).is_none());
    // Hit test covers the tail
    assert!(hit(&balloon, pt(50.0, 80.0)));
    assert!(!hit(&balloon, pt(10.0, 80.0)));
}

/// Covers: [F-ED-09]
#[test]
fn moving_a_balloon_moves_its_implicit_tail_resizing_keeps_the_relative_position() {
    // Move, then resize
    let balloon = boxed(create_speech_balloon("b"), pt(0.0, 0.0), pt(100.0, 60.0));
    let moved = move_by(&balloon, 10.0, 20.0);
    let (point, initialized, _) = tail_of(&moved);
    assert_eq!((point, initialized), (pt(60.0, 110.0), true));
    let mut placed = balloon.clone();
    set_tail(&mut placed, pt(50.0, 90.0), true, true);
    let resized = resize_balloon_tail(
        &placed,
        &Bounds {
            left: 0.0,
            top: 0.0,
            right: 100.0,
            bottom: 60.0,
        },
        &Bounds {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 120.0,
        },
    );
    assert_eq!(tail_of(&resized).0, pt(100.0, 180.0));
}

/// Covers: [F-ED-10]
#[test]
fn move_by_scale_freehand_and_text() {
    let rect = boxed(create_rectangle("r"), pt(10.0, 10.0), pt(20.0, 20.0));
    let moved = move_by(&rect, 5.0, -5.0);
    assert_eq!(
        (moved.start_point, moved.end_point),
        (pt(15.0, 5.0), pt(25.0, 15.0))
    );
    // A freehand moves its points only
    let mut freehand = boxed(create_freehand("f"), pt(3.0, 3.0), pt(4.0, 4.0));
    set_points(&mut freehand, vec![pt(0.0, 0.0), pt(10.0, 10.0)]);
    let moved = move_by(&freehand, 1.0, 2.0);
    assert_eq!(
        (points_of(&moved), moved.start_point),
        (vec![pt(1.0, 2.0), pt(11.0, 12.0)], pt(3.0, 3.0))
    );
    // Scale multiplies points and the stroke by the smaller factor
    let scaled = scale_annotation(&rect, 2.0, 3.0);
    assert_eq!(
        (scaled.start_point, scaled.end_point, scaled.stroke_width),
        (pt(20.0, 30.0), pt(40.0, 60.0), 8.0)
    );
    // Text scales its font by the vertical factor
    let mut text = create_text("t");
    text.stroke_width = 2.0;
    // Set the font size
    if let Kind::Text { font_size, .. } = &mut text.kind {
        *font_size = 10.0;
    }
    let scaled = scale_annotation(&text, 2.0, 4.0);
    assert!(matches!(scaled.kind, Kind::Text { font_size, .. } if font_size == 40.0));
    assert_eq!(scaled.stroke_width, 4.0);
}

/// Covers: [F-ED-10]
#[test]
fn clones_deeply_and_keeps_the_id() {
    let mut freehand = create_freehand("keep");
    set_points(&mut freehand, vec![pt(0.0, 0.0), pt(1.0, 1.0)]);
    let copy = clone_annotation(&freehand);
    assert_eq!(copy, freehand);
    // The clone owns its own point buffer
    let (copy_points, own_points) = (points_of(&copy), points_of(&freehand));
    assert_eq!(copy_points, own_points);
    let mut changed = copy.clone();
    set_points(&mut changed, vec![pt(9.0, 9.0)]);
    assert_eq!(points_of(&freehand), own_points);
    // A picture annotation keeps its pixels in its own buffer
    // Give the picture its pixels
    let mut picture = create_annotation(AnnotationType::Image, "img");
    // A 2x2 picture
    if let Kind::Image { image, .. } = &mut picture.kind {
        *image = Pixels(Some(solid(2, 2, [1, 2, 3, 255])));
    }
    let picture_copy = clone_annotation(&picture);
    assert_eq!(picture_copy.id, "img");
    assert_eq!(picture_copy.pixels(), picture.pixels());
    assert!(picture_copy.pixels().is_some());
}

fn rect_at(left: f64, right: f64) -> Annotation {
    boxed(create_rectangle("r"), pt(left, 0.0), pt(right, 10.0))
}

/// Covers: [F-ED-18]
#[test]
fn cut_out_drops_inside_shifts_after_and_collapses_crossing() {
    // Cut the columns 40..60 (20 wide)
    assert!(adjust_annotation_for_cut_out(&rect_at(45.0, 55.0), 40.0, 60.0, true).is_none());
    assert_eq!(
        adjust_annotation_for_cut_out(&rect_at(0.0, 30.0), 40.0, 60.0, true),
        Some(rect_at(0.0, 30.0))
    );
    let after = adjust_annotation_for_cut_out(&rect_at(70.0, 90.0), 40.0, 60.0, true).unwrap();
    assert_eq!(
        (after.start_point, after.end_point),
        (pt(50.0, 0.0), pt(70.0, 10.0))
    );
    // Ending inside the strip (not past it) is left alone, like the original
    assert_eq!(
        adjust_annotation_for_cut_out(&rect_at(30.0, 50.0), 40.0, 60.0, true),
        Some(rect_at(30.0, 50.0))
    );
    // Reaching past the strip: every end point shifts back by the cut length (30 -> 10, 70 -> 50)
    let across = adjust_annotation_for_cut_out(&rect_at(30.0, 70.0), 40.0, 60.0, true).unwrap();
    assert_eq!(
        (across.start_point, across.end_point),
        (pt(10.0, 0.0), pt(50.0, 10.0))
    );
    // A start inside the strip snaps to the strip start before shifting (50 -> 40 -> 20)
    let snapped = adjust_annotation_for_cut_out(&rect_at(50.0, 90.0), 40.0, 60.0, true).unwrap();
    assert_eq!(
        (snapped.start_point, snapped.end_point),
        (pt(20.0, 0.0), pt(70.0, 10.0))
    );
    // Horizontal cuts work on y
    let tall = boxed(create_rectangle("r"), pt(0.0, 70.0), pt(10.0, 90.0));
    let cut = adjust_annotation_for_cut_out(&tall, 40.0, 60.0, false).unwrap();
    assert_eq!((cut.start_point, cut.end_point), (pt(0.0, 50.0), pt(10.0, 70.0)));
}

fn gray(rows: &[&[u8]]) -> RgbaImage {
    let data: Vec<u8> = rows
        .iter()
        .flat_map(|r| r.iter().flat_map(|v| [*v, *v, *v, 255]))
        .collect();
    RgbaImage::new(rows[0].len() as u32, rows.len() as u32, data).unwrap()
}

fn fill_of(a: &Annotation) -> (SmartEraserFillMode, Option<Vec<u32>>) {
    match &a.kind {
        Kind::SmartEraser {
            fill_mode,
            edge_pixels,
            ..
        } => (*fill_mode, edge_pixels.clone()),
        _ => panic!("not an eraser"),
    }
}

fn reds(pixels: &[u32]) -> Vec<u8> {
    pixels.iter().map(|p| unpack_color(*p).r).collect()
}

/// Covers: [F-ED-11] [F-ED-19]
#[test]
fn smart_eraser_stretches_horizontally_when_left_and_right_columns_match() {
    // Matching edge columns choose the horizontal stretch
    let eraser = boxed(create_smart_eraser("e"), pt(0.0, 0.0), pt(3.0, 3.0));
    let result = configure_smart_eraser_fill(&eraser, &gray(&[&[10, 50, 10], &[20, 60, 20], &[30, 70, 30]]));
    let (mode, edge) = fill_of(&result);
    assert_eq!(mode, SmartEraserFillMode::StretchHorizontally);
    assert_eq!(reds(&edge.unwrap()), [10, 20, 30]);
}

/// Covers: [F-ED-11] [F-ED-19]
#[test]
fn smart_eraser_stretches_vertically_when_top_and_bottom_match_else_solid() {
    let eraser = boxed(create_smart_eraser("e"), pt(0.0, 0.0), pt(3.0, 3.0));
    let (mode, edge) = fill_of(&configure_smart_eraser_fill(
        &eraser,
        &gray(&[&[10, 20, 30], &[5, 5, 5], &[10, 20, 30]]),
    ));
    assert_eq!(mode, SmartEraserFillMode::StretchVertically);
    assert_eq!(reds(&edge.unwrap()), [10, 20, 30]);
    // A stale sample (different size) must be refreshed
    let mut stale = eraser.clone();
    // Make the sample stale
    if let Kind::SmartEraser {
        fill_mode,
        edge_pixels,
        ..
    } = &mut stale.kind
    {
        *fill_mode = SmartEraserFillMode::StretchHorizontally;
        *edge_pixels = Some(vec![1]);
    }
    let (mode, edge) = fill_of(&configure_smart_eraser_fill(
        &stale,
        &gray(&[&[1, 2, 3], &[4, 5, 6], &[7, 8, 9]]),
    ));
    assert_eq!((mode, edge), (SmartEraserFillMode::SolidColor, None));
    // Packing round trip
    assert_eq!(unpack_color(pack_color(1, 2, 3, 4)), rgba(1, 2, 3, 4));
}

fn rect_x(id: &str, x: f64) -> Annotation {
    let mut a = boxed(create_rectangle(id), pt(x, 10.0), pt(x + 20.0, 30.0));
    a.stroke_width = 2.0;
    a
}

fn contains(outer: &Bounds, inner: &Bounds) -> bool {
    outer.left <= inner.left
        && outer.top <= inner.top
        && outer.right >= inner.right
        && outer.bottom >= inner.bottom
}

fn region_box(r: Option<Region>) -> Bounds {
    match r {
        Some(Region::Box(b)) => b,
        other => panic!("expected a box region, got {other:?}"),
    }
}

/// Covers: [F-ED-12]
#[test]
fn nothing_changed_gives_none_and_a_moved_shape_covers_old_and_new_place() {
    let a = rect_x("a", 10.0);
    let b = rect_x("b", 200.0);
    let list = vec![a.clone(), b.clone()];
    assert_eq!(changed_paint_region(&list, &list, None), None);
    // The same values in a new list: still nothing to repaint
    assert_eq!(changed_paint_region(&list, &[a, b.clone()], None), None);
    let moved = rect_x("a", 60.0);
    let region = region_box(changed_paint_region(&list, &[moved, b], None));
    // Old (10..30) and new (60..80) places with the stroke, but not the untouched shape at x=200
    assert!(contains(
        &region,
        &Bounds {
            left: 10.0,
            top: 10.0,
            right: 80.0,
            bottom: 30.0
        }
    ));
    assert!(region.right < 200.0);
}

/// Covers: [F-ED-12]
#[test]
fn a_shadow_widens_the_region_adding_and_removing_count() {
    // A shadow pushed 20 px right with a 4 px blur
    let plain = rect_x("a", 10.0);
    let mut shadowed = plain.clone();
    shadowed.shadow_enabled = true;
    shadowed.shadow_offset_x = 20.0;
    shadowed.shadow_offset_y = 0.0;
    shadowed.shadow_blur_radius = 4.0;
    let added = region_box(changed_paint_region(&[], &[shadowed], None));
    assert!(added.right >= 30.0 + 20.0 + 4.0);
    assert_eq!(
        changed_paint_region(std::slice::from_ref(&plain), &[], None),
        changed_paint_region(&[], &[plain], None)
    );
}

/// Covers: [F-ED-12]
#[test]
fn a_spotlight_dirties_everything_crop_nothing_a_reorder_both_shapes() {
    let spot = boxed(create_spotlight("s"), pt(0.0, 0.0), pt(10.0, 10.0));
    assert_eq!(changed_paint_region(&[], &[spot], None), Some(Region::All));
    let crop = boxed(create_crop("c"), pt(0.0, 0.0), pt(10.0, 10.0));
    assert_eq!(changed_paint_region(&[], &[crop], None), None);
    let a = rect_x("a", 10.0);
    let b = rect_x("b", 100.0);
    // Bring to front: same shapes, other order
    let region = region_box(changed_paint_region(&[a.clone(), b.clone()], &[b, a], None));
    assert!(region.left <= 10.0 && region.right >= 120.0);
}

/// Covers: [F-ED-12]
#[test]
fn a_growing_freehand_repaints_only_its_new_tail_any_other_change_the_whole_stroke() {
    // A long stroke gets one more point at its end
    let mut stroke = create_freehand("f");
    stroke.stroke_width = 4.0;
    set_points(
        &mut stroke,
        vec![pt(0.0, 0.0), pt(400.0, 0.0), pt(400.0, 300.0), pt(500.0, 300.0)],
    );
    let mut grown = stroke.clone();
    let mut longer = points_of(&stroke);
    longer.push(pt(510.0, 305.0));
    set_points(&mut grown, longer);
    let tail = region_box(changed_paint_region(
        std::slice::from_ref(&stroke),
        std::slice::from_ref(&grown),
        None,
    ));
    // Only the last segment and the new one with the stroke margin, not the stroke's 0..510 box
    assert!(contains(
        &tail,
        &Bounds {
            left: 400.0,
            top: 300.0,
            right: 510.0,
            bottom: 305.0
        }
    ));
    assert!(tail.left > 300.0 && tail.top > 200.0);
    // A new colour changes every pixel of the stroke
    let mut recoloured = grown.clone();
    recoloured.stroke_color = "#00FF00".to_owned();
    let all = region_box(changed_paint_region(&[stroke], &[recoloured], None));
    assert!(all.left <= 0.0 && all.top <= 0.0);
}

/// Covers: [F-ED-12]
#[test]
fn a_moving_spotlight_repaints_old_and_new_place_a_new_darkness_the_whole_picture() {
    // The spotlight remembers the canvas size
    let mut spot = boxed(create_spotlight("s"), pt(10.0, 10.0), pt(50.0, 50.0));
    // A different canvas size
    if let Kind::Spotlight { canvas_size, .. } = &mut spot.kind {
        *canvas_size = CanvasSize {
            width: 500.0,
            height: 500.0,
        };
    }
    let moved = boxed(spot.clone(), pt(20.0, 20.0), pt(60.0, 60.0));
    let region = region_box(changed_paint_region(
        std::slice::from_ref(&spot),
        std::slice::from_ref(&moved),
        None,
    ));
    // Outside both places the darkening stays the same
    assert!(contains(
        &region,
        &Bounds {
            left: 10.0,
            top: 10.0,
            right: 60.0,
            bottom: 60.0
        }
    ));
    assert!(region.right < 100.0);
    // A stronger darkening changes the paint region
    let mut darker = moved.clone();
    // Much stronger darkening
    if let Kind::Spotlight { darken_opacity, .. } = &mut darker.kind {
        *darken_opacity = 10.0;
    }
    assert_eq!(changed_paint_region(&[spot], &[darker], None), Some(Region::All));
}

/// Covers: [F-ED-12]
#[test]
fn pixel_rect_of_snaps_outward_and_clips_extent_touches_tests_overlap() {
    // Snap outward, clip, then test overlap
    assert_eq!(
        pixel_rect_of(
            &Bounds {
                left: -5.5,
                top: 2.2,
                right: 10.1,
                bottom: 8.9
            },
            8,
            8
        ),
        Some(PixelRect {
            x: 0,
            y: 2,
            width: 8,
            height: 6
        })
    );
    assert_eq!(
        pixel_rect_of(
            &Bounds {
                left: 20.0,
                top: 20.0,
                right: 30.0,
                bottom: 30.0
            },
            8,
            8
        ),
        None
    );
    let r = PixelRect {
        x: 0,
        y: 0,
        width: 10,
        height: 10,
    };
    let small = |l, t, rr, b| {
        PaintExtent::Box(Bounds {
            left: l,
            top: t,
            right: rr,
            bottom: b,
        })
    };
    assert_eq!(
        [
            extent_touches(&PaintExtent::All, &r),
            extent_touches(&PaintExtent::None, &r),
            extent_touches(&small(5.0, 5.0, 6.0, 6.0), &r),
            extent_touches(&small(10.0, 0.0, 12.0, 2.0), &r)
        ],
        [true, false, true, false]
    );
}
