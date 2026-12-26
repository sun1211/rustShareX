//! Port of `$TS packages/canvaskit/test/editor-render.test.ts` (card R3-15): shape, text and effect rendering, region exactness
//! and the live caches, plus goldens. Text tests need a system font and return early (NOT VERIFIED) when none is installed.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::chunks_exact_to_as_chunks,
    clippy::indexing_slicing
)]

use sx_annotations::*;
use sx_raster::{RgbaImage, Typeface};
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance};

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, (0..width * height).flat_map(|_| c).collect()).unwrap()
}

fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    [
        image.data()[i],
        image.data()[i + 1],
        image.data()[i + 2],
        image.data()[i + 3],
    ]
}

fn near(actual: [u8; 4], expected: [u8; 4], tolerance: u8) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| a.abs_diff(e) <= tolerance)
}

/// A picture whose red channel ramps with x and green with y, so blur, pixelate and magnify have something to work on.
fn ramp(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // Red ramps left to right, green top to bottom
    for y in 0..height {
        for x in 0..width {
            data.extend([
                (f64::from(x) * 255.0 / f64::from(width - 1)).round() as u8,
                (f64::from(y) * 255.0 / f64::from(height - 1)).round() as u8,
                100,
                255,
            ]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// A system font the way the beautify tests find one.
fn system_font() -> Option<Typeface> {
    [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
    .and_then(|bytes| Typeface::from_bytes(&bytes).ok())
}

struct Fonts(Typeface);

impl TypefaceResolver for Fonts {
    fn resolve(&self, _family: &str, _bold: bool, _italic: bool) -> Option<Typeface> {
        Some(self.0.clone())
    }
}

fn render(base: &RgbaImage, annotations: &[Annotation], font: Option<&Typeface>) -> RgbaImage {
    let resolver = font.map(|f| Fonts(f.clone()));
    let context = RenderContext {
        typefaces: resolver.as_ref().map(|r| r as &dyn TypefaceResolver),
        ..RenderContext::default()
    };
    render_annotations(&context, base, annotations).unwrap()
}

fn plain(base: &RgbaImage, annotations: &[Annotation]) -> RgbaImage {
    render(base, annotations, None)
}

fn tweak(mut a: Annotation, f: impl FnOnce(&mut Kind)) -> Annotation {
    f(&mut a.kind);
    a
}

fn boxed(mut a: Annotation, start: Pt, end: Pt) -> Annotation {
    a.start_point = start;
    a.end_point = end;
    a
}

fn text_ann(id: &str, text: &str, end: Pt, size: f64) -> Annotation {
    // A borderless text box from the origin to `end`
    let mut a = boxed(create_text(id), pt(0.0, 0.0), end);
    a.stroke_width = 0.0;
    // Set the text members
    if let Kind::Text {
        text: t, font_size, ..
    } = &mut a.kind
    {
        *t = text.to_owned();
        *font_size = size;
    }
    a
}

fn with_border(mut a: Annotation, style: BorderStyle) -> Annotation {
    // Every type with a border style takes it
    match &mut a.kind {
        Kind::Rectangle { border_style, .. }
        | Kind::Ellipse { border_style }
        | Kind::Freehand { border_style, .. } => {
            *border_style = style;
        }
        _ => panic!("no border style"),
    }
    a
}

fn with_points(mut a: Annotation, points: Vec<Pt>) -> Annotation {
    // Only freehand strokes carry points
    if let Kind::Freehand { points: p, .. } = &mut a.kind {
        *p = points;
    }
    a
}

fn with_amount(mut a: Annotation, amount: f64) -> Annotation {
    match &mut a.kind {
        Kind::Blur(p) | Kind::Pixelate(p) | Kind::Highlight(p) | Kind::Magnify(p) => p.amount = amount,
        _ => panic!("not an effect"),
    }
    a
}

fn with_ellipse(mut a: Annotation) -> Annotation {
    match &mut a.kind {
        Kind::Magnify(p) => p.is_ellipse = true,
        Kind::Spotlight { is_ellipse, .. } => *is_ellipse = true,
        _ => panic!("no ellipse option"),
    }
    a
}

fn dark_count(image: &RgbaImage, limit: u8) -> usize {
    image.data().chunks_exact(4).filter(|p| p[0] < limit).count()
}

fn golden(name: &str, image: &RgbaImage) {
    let golden = GoldenRgba::new(image.width(), image.height(), image.data().to_vec()).unwrap();
    // The name is checked by the macro against the fixture directory
    match name {
        "shapes" => sx_test_support::assert_golden!("annotations/shapes", &golden, Tolerance::FLOAT),
        "effects" => sx_test_support::assert_golden!("annotations/effects", &golden, Tolerance::FLOAT),
        _ => panic!("unknown golden"),
    }
}

// ---------------------------------------------------------------- shapes

/// Covers: [F-ED-12]
#[test]
fn rectangle_stroke_fill_radius_and_dashes() {
    let base = solid(60, 40, [255; 4]);
    let mut rect = boxed(create_rectangle("r"), pt(10.0, 10.0), pt(50.0, 30.0));
    rect.stroke_color = "#FF0000".into();
    rect.stroke_width = 4.0;
    rect.fill_color = "#0000FF".into();
    let out = plain(&base, &[rect.clone()]);
    // The stroke covers the 4 px just inside the bounds; the fill is inside it; outside stays white
    assert!(near(px(&out, 11, 20), [255, 0, 0, 255], 2));
    assert!(near(px(&out, 30, 20), [0, 0, 255, 255], 2));
    assert_eq!(px(&out, 8, 20), [255; 4]);
    // A large corner radius clears the corner pixel
    // Rounded corners
    let rounded = tweak(rect.clone(), |k| {
        // Round the corners
        if let Kind::Rectangle { corner_radius, .. } = k {
            *corner_radius = 12.0;
        }
    });
    assert_eq!(px(&plain(&base, &[rounded]), 10, 10), [255; 4]);
    // A dashed outline leaves gaps along its top edge
    let mut dashed = with_border(rect, BorderStyle::Dash);
    dashed.end_point = pt(110.0, 30.0);
    dashed.fill_color = "#00000000".into();
    let out = plain(&solid(120, 40, [255; 4]), &[dashed]);
    let row: Vec<u8> = (0..100).map(|i| px(&out, 12 + i, 11)[1]).collect();
    assert!(row.iter().any(|v| *v < 60) && row.iter().any(|v| *v > 200));
}

/// Covers: [F-ED-12]
#[test]
fn ellipse_fills_and_strokes() {
    let base = solid(60, 40, [255; 4]);
    let mut e = boxed(create_ellipse("e"), pt(10.0, 5.0), pt(50.0, 35.0));
    e.stroke_color = "#00FF00".into();
    e.stroke_width = 4.0;
    e.fill_color = "#FF00FF".into();
    let out = plain(&base, &[e.clone()]);
    assert!(near(px(&out, 30, 20), [255, 0, 255, 255], 2));
    assert_eq!(px(&out, 11, 6), [255; 4]);
    // Zero width draws only the fill
    e.stroke_width = 0.0;
    assert!(near(px(&plain(&base, &[e]), 30, 20), [255, 0, 255, 255], 2));
}

/// Covers: [F-ED-12]
#[test]
fn lines_curves_and_freehand() {
    let base = solid(60, 40, [255; 4]);
    let mut line = boxed(create_line("l"), pt(5.0, 20.0), pt(55.0, 20.0));
    line.stroke_color = "#000000".into();
    line.stroke_width = 3.0;
    let straight = plain(&base, &[line.clone()]);
    assert!(px(&straight, 30, 20)[0] < 80);
    assert_eq!(px(&straight, 30, 10)[0], 255);
    let curved = plain(&base, &[set_curve_point(&line, pt(30.0, 5.0))]);
    // The curve passes through (30, 5) and leaves the chord
    assert!(px(&curved, 30, 5)[0] < 120);
    assert_eq!(px(&curved, 30, 20)[0], 255);
    let mut freehand = with_points(
        create_freehand("f"),
        vec![pt(5.0, 5.0), pt(30.0, 35.0), pt(55.0, 5.0)],
    );
    freehand.stroke_color = "#000000".into();
    freehand.stroke_width = 3.0;
    assert!(dark_count(&plain(&base, &[freehand.clone()]), 100) > 0);
    // Fewer than two points draw nothing
    let single = with_points(freehand.clone(), vec![pt(5.0, 5.0)]);
    assert_eq!(plain(&base, &[single]).data(), base.data());
    // A freehand arrow draws a head wider than the stroke near its end; without the option that spot stays empty
    let flat = with_points(freehand, vec![pt(5.0, 20.0), pt(30.0, 20.0), pt(55.0, 20.0)]);
    let without = dark_count(&plain(&base, std::slice::from_ref(&flat)), 128);
    // The same stroke with an arrow head
    let headed = tweak(flat, |k| {
        // Add the head
        if let Kind::Freehand { arrow_head, .. } = k {
            *arrow_head = true;
        }
    });
    assert!(dark_count(&plain(&base, &[headed]), 128) > without);
}

/// Covers: [F-ED-12]
#[test]
fn arrows_head_dot_and_styles() {
    let base = solid(60, 40, [255; 4]);
    let mut arrow = boxed(create_arrow("a"), pt(5.0, 20.0), pt(55.0, 20.0));
    arrow.stroke_color = "#FF0000".into();
    arrow.stroke_width = 3.0;
    let out = plain(&base, &[arrow.clone()]);
    // Shaft in the middle and a thicker head near the tip
    assert!(near(px(&out, 20, 20), [255, 0, 0, 255], 40));
    assert!(px(&out, 50, 17)[1] < 100);
    assert!(px(&out, 20, 17)[1] > 200);
    let mut zero = arrow.clone();
    zero.end_point = pt(5.0, 20.0);
    assert!(px(&plain(&base, &[zero]), 5, 20)[1] < 100);
    // Every style draws something
    for style in [
        ArrowStyle::Modern,
        ArrowStyle::Double,
        ArrowStyle::Basic,
        ArrowStyle::Line,
    ] {
        // One arrow per style
        let styled = tweak(arrow.clone(), |k| {
            // Apply the style
            if let Kind::Arrow { style: s, .. } = k {
                *s = style;
            }
        });
        assert_ne!(plain(&base, &[styled]).data(), base.data());
    }
}

/// Covers: [F-ED-12]
#[test]
fn rotation_shadow_and_z_order() {
    // A bar to rotate, shadow and reorder
    let base = solid(60, 40, [255; 4]);
    let mut bar = boxed(create_rectangle("bar"), pt(10.0, 18.0), pt(50.0, 22.0));
    bar.stroke_width = 0.0;
    bar.fill_color = "#000000".into();
    let mut turned = bar.clone();
    turned.rotation_angle = 90.0;
    let out = plain(&base, &[turned]);
    assert!(px(&out, 30, 5)[0] < 60);
    assert_eq!(px(&out, 12, 20)[0], 255);
    let mut shadowed = bar.clone();
    shadowed.shadow_enabled = true;
    shadowed.shadow_color = "#FF000000".into();
    shadowed.shadow_blur_radius = 2.0;
    shadowed.shadow_offset_x = 6.0;
    shadowed.shadow_offset_y = 6.0;
    // The shadow shows right-below the bar
    assert!(px(&plain(&base, &[shadowed]), 30, 27)[0] < 200);
    assert_eq!(px(&base, 30, 27)[0], 255);
    // The higher z-index wins where shapes overlap
    let mut red = bar.clone();
    red.id = "red".into();
    red.fill_color = "#FF0000".into();
    red.z_index = 2;
    let mut blue = bar;
    blue.id = "blue".into();
    blue.fill_color = "#0000FF".into();
    blue.z_index = 1;
    assert!(near(px(&plain(&base, &[red, blue]), 30, 20), [255, 0, 0, 255], 2));
}

/// Covers: [F-ED-15] [F-ED-16] [F-ED-19]
#[test]
fn picture_annotations_and_smart_eraser() {
    let base = solid(60, 40, [255; 4]);
    // The cursor needs pixels
    let mut picture = boxed(create_cursor("c"), pt(10.0, 10.0), pt(30.0, 30.0));
    // A 4x2 green picture
    if let Kind::Cursor { image, .. } = &mut picture.kind {
        *image = Pixels(Some(solid(4, 2, [0, 255, 0, 255])));
    }
    let out = plain(&base, &[picture]);
    // 4x2 into 20x20: uniform fit gives 20 x 10 centred vertically
    assert!(near(px(&out, 20, 20), [0, 255, 0, 255], 3));
    assert_eq!(px(&out, 20, 12), [255; 4]);
    // No pixels: nothing
    let none = boxed(create_cursor("none"), pt(10.0, 10.0), pt(30.0, 30.0));
    assert_eq!(plain(&base, &[none]).data(), base.data());
    // An eraser with an edge sample
    let mut eraser = boxed(create_smart_eraser("e"), pt(10.0, 10.0), pt(20.0, 20.0));
    // Stretch the sample over the box
    if let Kind::SmartEraser {
        fill_mode,
        edge_pixels,
        ..
    } = &mut eraser.kind
    {
        *fill_mode = SmartEraserFillMode::StretchHorizontally;
        *edge_pixels = Some((0..10u32).map(|i| (255 << 24) | ((i * 20) << 16)).collect());
    }
    let erased = plain(&base, &[eraser]);
    assert!(px(&erased, 15, 10)[0] < px(&erased, 15, 19)[0]);
    let mut solid_eraser = boxed(create_smart_eraser("s"), pt(10.0, 10.0), pt(20.0, 20.0));
    solid_eraser.fill_color = "#00FF00".into();
    assert!(near(
        px(&plain(&base, &[solid_eraser]), 15, 15),
        [0, 255, 0, 255],
        2
    ));
}

// ---------------------------------------------------------------- text

/// Covers: [F-ED-13]
#[test]
fn text_fill_outline_and_missing_font_or_text() {
    // No font installed: not verifiable here
    let Some(font) = system_font() else { return };
    let base = solid(200, 80, [255; 4]);
    let mut text = text_ann("t", "Hello", pt(200.0, 80.0), 30.0);
    text.stroke_width = 0.0;
    let out = render(&base, &[text.clone()], Some(&font));
    assert!(dark_count(&out, 100) > 0);
    // An outline in another colour
    let mut outlined = text.clone();
    outlined.stroke_width = 3.0;
    outlined.stroke_color = "#FFFF0000".into();
    let out = render(&base, &[outlined], Some(&font));
    assert!(out.data().chunks_exact(4).any(|p| p[0] > 200 && p[1] < 60));
    // No font and no text draw nothing
    assert_eq!(render(&base, &[text.clone()], None).data(), base.data());
    let empty = text_ann("e", "", pt(200.0, 80.0), 30.0);
    assert_eq!(render(&base, &[empty], Some(&font)).data(), base.data());
    // Right alignment pushes the ink to the right half
    // Right-aligned text
    let right = tweak(text, |k| {
        // Align right
        if let Kind::Text {
            horizontal_alignment, ..
        } = k
        {
            *horizontal_alignment = TextHorizontalAlignment::Right;
        }
    });
    let out = render(&base, &[right], Some(&font));
    let left_ink = (0..80).any(|y| (0..60).any(|x| px(&out, x, y)[0] < 100));
    assert!(!left_ink);
}

/// Covers: [F-ED-13]
#[test]
fn text_background_fill() {
    // No font installed: not verifiable here
    let Some(font) = system_font() else { return };
    let base = solid(200, 80, [255; 4]);
    let mut text = text_ann("t", "Hi", pt(200.0, 80.0), 30.0);
    text.fill_color = "#FF0000FF".into();
    // A corner of the box, away from the letters, is blue
    assert_eq!(
        px(&render(&base, &[text.clone()], Some(&font)), 2, 2),
        [0, 0, 255, 255]
    );
    text.fill_color = "#00000000".into();
    assert_eq!(px(&render(&base, &[text], Some(&font)), 2, 2), [255; 4]);
}

/// Covers: [F-ED-08]
#[test]
fn text_box_a_pixel_short_keeps_its_line() {
    // No font installed: not verifiable here
    let Some(face) = system_font() else { return };
    let font = sx_raster::Font::new(&face, 30.0).unwrap();
    let line_width = font.measure("Hello world").width.ceil();
    let wide = solid(400, 120, [255; 4]);
    let padding = text_inset(0.0);
    let text = text_ann(
        "t",
        "Hello world",
        pt(line_width - 1.0 + padding * 2.0, 60.0),
        30.0,
    );
    // The box is one pixel shorter than the line
    let text = tweak(text, |k| {
        // Align left
        if let Kind::Text {
            horizontal_alignment, ..
        } = k
        {
            *horizontal_alignment = TextHorizontalAlignment::Left;
        }
    });
    let out = render(&wide, &[text], Some(&face));
    // The last letter is drawn on the first row: ink in the right part of the box
    let from = (line_width * 3.0 / 4.0) as u32;
    let right_ink = (0..60).any(|y| (from..(line_width + padding) as u32).any(|x| px(&out, x, y)[0] < 100));
    assert!(right_ink);
}

/// Covers: [F-ED-13]
#[test]
fn underline_adds_an_ink_row() {
    // No font installed: not verifiable here
    let Some(font) = system_font() else { return };
    let base = solid(200, 80, [255; 4]);
    let text = text_ann("t", "Hello", pt(200.0, 80.0), 30.0);
    let ink_per_row = |image: &RgbaImage| -> usize {
        (0..80)
            .map(|y| (0..200).filter(|x| px(image, *x, y)[0] < 100).count())
            .max()
            .unwrap_or(0)
    };
    // The same text underlined
    let underlined = tweak(text.clone(), |k| {
        // Underline it
        if let Kind::Text { is_underline, .. } = k {
            *is_underline = true;
        }
    });
    // A glyph row never covers the whole word; the underline row does
    assert!(
        ink_per_row(&render(&base, &[underlined], Some(&font)))
            > ink_per_row(&render(&base, &[text], Some(&font)))
    );
}

/// Covers: [F-ED-13]
#[test]
fn text_wraps_at_the_box_width() {
    // No font installed: not verifiable here
    let Some(font) = system_font() else { return };
    let base = solid(200, 80, [255; 4]);
    let narrow = text_ann("t", "aaa bbb ccc ddd", pt(70.0, 80.0), 20.0);
    let out = render(&base, &[narrow], Some(&font));
    let rows = (0..80)
        .filter(|y| (0..200).any(|x| px(&out, x, *y)[0] < 100))
        .count();
    // Several lines of text cover more rows than one line of 20 px text could
    assert!(rows > 30);
}

/// Covers: [F-ED-13]
#[test]
fn step_numbers_circle_label_and_tail() {
    // Circle, label, then the tail
    let base = solid(200, 80, [255; 4]);
    let mut step = boxed(create_number("n"), pt(40.0, 40.0), pt(40.0, 40.0));
    step.fill_color = "#FFFF0000".into();
    step.stroke_color = "#00000000".into();
    step.stroke_width = 0.0;
    // Number members
    if let Kind::Number {
        number, text_color, ..
    } = &mut step.kind
    {
        *number = 7;
        *text_color = "#FFFFFFFF".into();
    }
    let out = plain(&base, &[step.clone()]);
    assert!(near(px(&out, 40, 25), [255, 0, 0, 255], 40));
    assert_eq!(px(&out, 90, 40), [255; 4]);
    // With a tail
    let tailed = tweak(step.clone(), |k| {
        // Place the tail
        if let Kind::Number {
            tail_point,
            tail_point_initialized,
            ..
        } = k
        {
            *tail_point = pt(120.0, 40.0);
            *tail_point_initialized = true;
        }
    });
    assert!(near(px(&plain(&base, &[tailed]), 80, 40), [255, 0, 0, 255], 40));
    // With a font the label's white pixels show inside the red circle
    if let Some(font) = system_font() {
        let labelled = render(&base, &[step], Some(&font));
        let white_inside = (32..48).any(|x| (28..52).any(|y| px(&labelled, x, y)[1] > 200));
        assert!(white_inside);
    }
}

/// Covers: [F-ED-13]
#[test]
fn speech_balloon_body_tail_and_text() {
    let base = solid(200, 80, [255; 4]);
    let mut balloon = boxed(create_speech_balloon("b"), pt(20.0, 5.0), pt(180.0, 50.0));
    balloon.fill_color = "#FFFFFF00".into();
    balloon.stroke_color = "#FF000000".into();
    balloon.stroke_width = 2.0;
    // Balloon members
    if let Kind::SpeechBalloon {
        text,
        font_size,
        corner_radius,
        ..
    } = &mut balloon.kind
    {
        *text = "Hi there".into();
        *font_size = 20.0;
        *corner_radius = 10.0;
    }
    let font = system_font();
    let out = render(&base, &[balloon.clone()], font.as_ref());
    assert!(near(px(&out, 30, 12), [255, 255, 0, 255], 40));
    // The default tail points below the body
    assert!(px(&out, 100, 60)[2] < 200);
    // Tail off: nothing below the body
    // The tail switched off
    let off = tweak(balloon, |k| {
        // Disable the tail
        if let Kind::SpeechBalloon { tail_enabled, .. } = k {
            *tail_enabled = false;
        }
    });
    assert_eq!(px(&render(&base, &[off], font.as_ref()), 100, 60), [255; 4]);
}

// ---------------------------------------------------------------- effects

/// Covers: [F-ED-14] [F-ED-20]
#[test]
fn blur_smooths_an_edge_inside_its_bounds() {
    // Black left half, white right half
    let mut data = Vec::new();
    // Every row
    for _y in 0..60 {
        // Every column
        for x in 0..80 {
            // Left of the edge is black
            data.extend(if x < 40 { [0, 0, 0, 255] } else { [255; 4] });
        }
    }
    let edge = RgbaImage::new(80, 60, data).unwrap();
    let blur = with_amount(boxed(create_blur("b"), pt(20.0, 10.0), pt(60.0, 50.0)), 4.0);
    let out = plain(&edge, std::slice::from_ref(&blur));
    // At the edge the value is in between; outside the box it is unchanged
    assert!(px(&out, 40, 30)[0] > 40 && px(&out, 40, 30)[0] < 215);
    assert_eq!(px(&out, 10, 30)[0], 0);
    assert_eq!(px(&out, 70, 30)[0], 255);
    // Rotated blur still draws
    let mut rotated = blur;
    rotated.rotation_angle = 30.0;
    assert_ne!(plain(&edge, &[rotated]).data(), edge.data());
}

/// Covers: [F-ED-21] [F-ED-22]
#[test]
fn pixelate_highlight_and_off_image_bitmap() {
    let source = ramp(80, 60);
    let pix = plain(
        &source,
        &[with_amount(
            boxed(create_pixelate("p"), pt(0.0, 0.0), pt(40.0, 40.0)),
            20.0,
        )],
    );
    // Within a 20 px block the colour is flat
    assert_eq!(px(&pix, 3, 3), px(&pix, 15, 15));
    assert_ne!(px(&pix, 3, 3), px(&source, 3, 3));
    let mut h = boxed(create_highlight("h"), pt(0.0, 0.0), pt(80.0, 60.0));
    h.fill_color = "#FFFF00".into();
    let out = plain(&source, &[h]);
    // Blue is capped at 0 by #FFFF00, red and green stay
    let s = px(&source, 40, 30);
    assert_eq!(px(&out, 40, 30), [s[0], s[1], 0, 255]);
    let off = effect_bitmap(
        None,
        &source,
        &boxed(create_blur("o"), pt(200.0, 200.0), pt(240.0, 240.0)),
    )
    .unwrap()
    .unwrap();
    assert_eq!(px(&off, 5, 5)[3], 0);
    let zero = effect_bitmap(
        None,
        &source,
        &boxed(create_blur("z"), pt(10.0, 10.0), pt(10.0, 10.0)),
    )
    .unwrap();
    assert!(zero.is_none());
}

/// Covers: [F-ED-14] [F-ED-23]
#[test]
fn magnify_zooms_the_centre_optionally_in_an_ellipse() {
    let source = ramp(80, 60);
    let magnify = with_amount(boxed(create_magnify("m"), pt(20.0, 10.0), pt(60.0, 50.0)), 2.0);
    let out = plain(&source, std::slice::from_ref(&magnify));
    // The box edge shows content from nearer the centre (2x zoom): the left edge column is brighter than the original
    assert!(px(&out, 21, 30)[0] > px(&source, 21, 30)[0]);
    assert_eq!(px(&out, 5, 30), px(&source, 5, 30));
    let ellipse = plain(&source, &[with_ellipse(magnify)]);
    // The box corner is outside the ellipse: the source shows through
    assert_eq!(px(&ellipse, 21, 11), px(&source, 21, 11));
    assert_ne!(px(&ellipse, 21, 11), px(&out, 21, 11));
}

/// Covers: [F-ED-24]
#[test]
fn spotlights_darken_all_but_their_area() {
    let light = solid(80, 60, [200, 200, 200, 255]);
    let mut spot = boxed(create_spotlight("s"), pt(20.0, 10.0), pt(60.0, 50.0));
    // Strong darkening
    if let Kind::Spotlight { darken_opacity, .. } = &mut spot.kind {
        *darken_opacity = 200.0;
    }
    let out = plain(&light, &[spot.clone()]);
    assert_eq!(px(&out, 40, 30), [200, 200, 200, 255]);
    assert!(px(&out, 5, 5)[0] < 80);
    // Two spotlights share one overlay
    let mut second = boxed(create_spotlight("s2"), pt(0.0, 0.0), pt(10.0, 10.0));
    // Weaker darkening for the second one
    if let Kind::Spotlight { darken_opacity, .. } = &mut second.kind {
        *darken_opacity = 100.0;
    }
    let both = plain(&light, &[spot.clone(), second]);
    assert_eq!(px(&both, 5, 5)[0], 200);
    assert!(px(&both, 70, 55)[0] < 80);
    // An ellipse spotlight keeps the corner dark; a blurred one still renders
    assert!(px(&plain(&light, &[with_ellipse(spot.clone())]), 21, 11)[0] < 80);
    let blurred = tweak(spot.clone(), |k| {
        // Blur the background
        if let Kind::Spotlight { blur_amount, .. } = k {
            *blur_amount = 3.0;
        }
    });
    assert_eq!(plain(&light, &[blurred]).width(), 80);
    // A shape drawn on top of the dark overlay keeps its colour
    let mut rect = boxed(create_rectangle("r"), pt(0.0, 0.0), pt(20.0, 20.0));
    rect.stroke_width = 0.0;
    rect.fill_color = "#FF0000".into();
    assert!(near(px(&plain(&light, &[spot, rect]), 5, 5), [255, 0, 0, 255], 2));
}

// ---------------------------------------------------------------- regions and caches

/// Whether two renders are the same picture. On Linux (Intel and AMD) Skia rounds a pixel one level differently when the drawing
/// starts at another column.
fn same_pixels(a: &[u8], b: &[u8]) -> bool {
    let allowed = u8::from(cfg!(target_os = "linux"));
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= allowed)
}

/// The pixels of `rect` cut out of a full render.
fn cut(image: &RgbaImage, rect: PixelRect) -> Vec<u8> {
    let mut out = Vec::new();
    // Row by row, the bytes of the rectangle
    for y in rect.y..rect.y + rect.height {
        let from = ((y * i64::from(image.width()) + rect.x) * 4) as usize;
        out.extend_from_slice(&image.data()[from..from + rect.width as usize * 4]);
    }
    out
}

fn shadowed(mut a: Annotation) -> Annotation {
    // Enable the shadow with fixed values
    a.shadow_enabled = true;
    a.shadow_color = "#FF000000".into();
    a.shadow_opacity = 0.6;
    a.shadow_blur_radius = 10.0;
    a.shadow_offset_x = 6.0;
    a.shadow_offset_y = 4.0;
    a
}

fn region_scene() -> Vec<Annotation> {
    // A mix of shapes, text and shadows
    let mut r = boxed(create_rectangle("r"), pt(10.0, 10.0), pt(70.0, 50.0));
    r.stroke_color = "#0000FF".into();
    r.stroke_width = 5.0;
    let mut e = boxed(create_ellipse("e"), pt(60.0, 40.0), pt(130.0, 90.0));
    e.stroke_color = "#00AA00".into();
    e.stroke_width = 4.0;
    e.rotation_angle = 30.0;
    let mut a = boxed(create_arrow("a"), pt(20.0, 100.0), pt(90.0, 60.0));
    a.stroke_color = "#FF00FF".into();
    a.stroke_width = 6.0;
    let mut f = with_points(
        create_freehand("f"),
        vec![pt(100.0, 10.0), pt(120.0, 40.0), pt(90.0, 70.0), pt(140.0, 80.0)],
    );
    f.stroke_color = "#000000".into();
    f.stroke_width = 3.0;
    let b = with_amount(boxed(create_blur("b"), pt(70.0, 20.0), pt(110.0, 60.0)), 4.0);
    let mut t = boxed(create_text("t"), pt(40.0, 60.0), pt(120.0, 100.0));
    // The text and size
    if let Kind::Text { text, font_size, .. } = &mut t.kind {
        *text = "Hello".into();
        *font_size = 24.0;
    }
    vec![shadowed(r), shadowed(e), shadowed(a), f, b, shadowed(t)]
}

/// Covers: [F-ED-12]
#[test]
fn region_equals_the_full_render_with_everything_crossing_its_edges() {
    let base = ramp(160, 120);
    let annotations = region_scene();
    let font = system_font();
    let resolver = font.clone().map(Fonts);
    let context = RenderContext {
        typefaces: resolver.as_ref().map(|r| r as &dyn TypefaceResolver),
        ..RenderContext::default()
    };
    let full = render_annotations(&context, &base, &annotations).unwrap();
    // A region inside, one on the picture's corner, one partly off the picture (cut to it)
    for (x, y, w, h) in [(50, 30, 40, 35), (0, 0, 25, 25), (140, 100, 40, 40)] {
        let region = PixelRect {
            x,
            y,
            width: w,
            height: h,
        };
        let part = render_annotations_region(&context, &base, &annotations, region)
            .unwrap()
            .unwrap();
        let clipped = PixelRect {
            width: w.min(160 - x),
            height: h.min(120 - y),
            ..region
        };
        assert_eq!(
            (i64::from(part.width()), i64::from(part.height())),
            (clipped.width, clipped.height)
        );
        // The region must hold exactly the pixels of the full render (no seams when patched into the composite)
        assert_eq!(part.data(), cut(&full, clipped).as_slice());
    }
}

/// Covers: [F-ED-12]
#[test]
fn region_matches_under_spotlights_and_misses_off_the_picture() {
    // Spotlights touch the whole picture, so regions must match
    let base = ramp(80, 60);
    let mut spot = boxed(create_spotlight("s"), pt(20.0, 10.0), pt(60.0, 50.0));
    // Darkening
    if let Kind::Spotlight { darken_opacity, .. } = &mut spot.kind {
        *darken_opacity = 150.0;
    }
    let mut line = boxed(create_line("l"), pt(0.0, 0.0), pt(80.0, 60.0));
    line.stroke_color = "#FF0000".into();
    line.stroke_width = 4.0;
    let annotations = [spot, line];
    let context = RenderContext::default();
    let full = render_annotations(&context, &base, &annotations).unwrap();
    let region = PixelRect {
        x: 10,
        y: 5,
        width: 30,
        height: 30,
    };
    let part = render_annotations_region(&context, &base, &annotations, region)
        .unwrap()
        .unwrap();
    assert!(same_pixels(part.data(), &cut(&full, region)), "{region:?}");
    let off = PixelRect {
        x: 100,
        y: 100,
        width: 10,
        height: 10,
    };
    assert!(
        render_annotations_region(&context, &base, &annotations, off)
            .unwrap()
            .is_none()
    );
}

/// Covers: [F-ED-12]
#[test]
fn a_blur_dragged_bigger_or_smaller_equals_blurring_it_alone() {
    let mut data = ramp(200, 150).data().to_vec();
    // Green noise on every third pixel so the blur has detail to mix
    for i in (0..data.len()).step_by(12) {
        data[i + 1] = (i * 13 % 256) as u8;
    }
    let picture = RgbaImage::new(200, 150, data).unwrap();
    let cache = RenderCache::new();
    let at = |l: f64, t: f64, r: f64, b: f64| with_amount(boxed(create_blur("b"), pt(l, t), pt(r, b)), 6.0);
    // The drag: growing, then shrinking, then crossing the picture's edges
    for blur in [
        at(40.0, 40.0, 60.0, 60.0),
        at(40.0, 40.0, 120.0, 90.0),
        at(10.0, 5.0, 190.0, 145.0),
        at(50.0, 50.0, 80.0, 70.0),
        at(-20.0, -10.0, 230.0, 170.0),
    ] {
        let live = effect_bitmap(Some(&cache), &picture, &blur).unwrap().unwrap();
        let alone = effect_bitmap(None, &picture, &blur).unwrap().unwrap();
        assert_eq!(live.data(), alone.data());
    }
}

/// Covers: [F-ED-12]
#[test]
fn live_regions_through_the_cache_equal_the_full_render() {
    let base = ramp(160, 120);
    let cache = RenderCache::new();
    let live = RenderContext {
        cache: Some(&cache),
        ..RenderContext::default()
    };
    let mut stroke = with_points(
        create_freehand("f"),
        vec![pt(10.0, 10.0), pt(60.0, 30.0), pt(80.0, 70.0)],
    );
    stroke.stroke_color = "#000000".into();
    stroke.stroke_width = 4.0;
    let mut longer_points = vec![pt(10.0, 10.0), pt(60.0, 30.0), pt(80.0, 70.0)];
    longer_points.push(pt(120.0, 90.0));
    let longer = with_points(stroke.clone(), longer_points);
    let blur = with_amount(boxed(create_blur("b"), pt(20.0, 60.0), pt(70.0, 110.0)), 5.0);
    let mut spot = boxed(create_spotlight("s"), pt(90.0, 10.0), pt(140.0, 50.0));
    // Blur
    if let Kind::Spotlight { blur_amount, .. } = &mut spot.kind {
        *blur_amount = 3.0;
    }
    let moved = boxed(spot.clone(), pt(95.0, 15.0), pt(145.0, 55.0));
    let before = [blur.clone(), spot, stroke];
    let after = [blur, moved, longer];
    render_annotations(&live, &base, &before).unwrap();
    let full = render_annotations(&RenderContext::default(), &base, &after).unwrap();
    // Each live region equals the matching part of a fresh full render
    for (x, y, w, h) in [(70, 60, 60, 40), (85, 5, 70, 60), (15, 55, 60, 60)] {
        let region = PixelRect {
            x,
            y,
            width: w,
            height: h,
        };
        let part = render_annotations_region(&live, &base, &after, region)
            .unwrap()
            .unwrap();
        assert!(same_pixels(part.data(), &cut(&full, region)), "{region:?}");
    }
    // A full render through the caches is the same picture as one without them
    assert_eq!(
        render_annotations(&live, &base, &after).unwrap().data(),
        full.data()
    );
}

// ---------------------------------------------------------------- goldens

fn shapes_scene() -> Vec<Annotation> {
    // A mix of the vector shapes
    let mut r = boxed(create_rectangle("r"), pt(8.0, 8.0), pt(60.0, 44.0));
    r.stroke_color = "#E53935".into();
    r.stroke_width = 4.0;
    r.fill_color = "#8043A047".into();
    let mut e = boxed(create_ellipse("e"), pt(50.0, 30.0), pt(112.0, 70.0));
    // An ellipse, an arrow and a dashed rectangle follow the shadowed one
    e.stroke_color = "#1E88E5".into();
    e.stroke_width = 3.0;
    let mut a = boxed(create_arrow("a"), pt(10.0, 70.0), pt(60.0, 52.0));
    a.stroke_color = "#000000".into();
    a.stroke_width = 3.0;
    let l = with_border(
        {
            let mut d = boxed(create_rectangle("d"), pt(70.0, 6.0), pt(116.0, 26.0));
            d.stroke_color = "#6A1B9A".into();
            d.stroke_width = 2.0;
            d
        },
        BorderStyle::Dash,
    );
    vec![shadowed(r), e, a, l]
}

/// Covers: [F-ED-12]
#[test]
fn golden_shapes() {
    golden("shapes", &plain(&solid(120, 80, [250; 4]), &shapes_scene()));
}

/// Covers: [F-ED-14]
#[test]
fn golden_effects() {
    // Blur, pixelate and highlight over a ramp
    let base = ramp(120, 80);
    let blur = with_amount(boxed(create_blur("b"), pt(5.0, 5.0), pt(50.0, 40.0)), 4.0);
    let pix = with_amount(boxed(create_pixelate("p"), pt(60.0, 5.0), pt(110.0, 40.0)), 8.0);
    let mut hi = boxed(create_highlight("h"), pt(5.0, 45.0), pt(50.0, 75.0));
    hi.fill_color = "#FFFF00".into();
    let mag = with_ellipse(with_amount(
        boxed(create_magnify("m"), pt(60.0, 45.0), pt(110.0, 75.0)),
        2.0,
    ));
    golden("effects", &plain(&base, &[blur, pix, hi, mag]));
}

/// Covers: [F-ED-08]
/// Ports: R3-16 editor-core#6
#[test]
fn letters_are_centered_in_the_text_box_with_equal_gaps_above_and_below() {
    // No font installed: not verifiable here
    let Some(face) = system_font() else { return };
    let font = sx_raster::Font::new(&face, 48.0).unwrap();
    // Gap above the first line's glyphs and below the last line's, for a text drawn in a box of `height`
    let gaps = |text: &str, height: f64| -> (f64, f64) {
        let layout = layout_text(text, &font, 0.0);
        let top = ink_centered_top(&layout, &font, height);
        // The glyph edges measured from the block top, like the layout places them
        let first = font.ink_bounds(&layout.lines[0].text);
        let last = font.ink_bounds(&layout.lines[layout.lines.len() - 1].text);
        let ink_top = top + layout.ascent + first.y;
        let ink_bottom = top
            + (layout.lines.len() as f64 - 1.0) * layout.line_height
            + layout.ascent
            + last.y
            + last.height;
        (ink_top, height - ink_bottom)
    };
    // One line, two lines, and a last line with a descender: equal gaps every time
    for (text, height) in [
        ("Hello", 92.0),
        ("Hello\nWorld", 152.0),
        ("Hello\nWorld g", 152.0),
    ] {
        let (above, below) = gaps(text, height);
        assert!((above - below).abs() < 1e-6, "{text:?}: {above} vs {below}");
    }
}
