//! Port of `$TS packages/core/test/image-effects/beautifier.test.ts` (card R3-14): options, layout math, smart padding and
//! the watermark/thumbnail arithmetic. Pure numbers, no drawing.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_beautify::{
    BackgroundType, BeautifyOptions, EditorBackgroundFields, GRADIENT_PRESETS, Insets, OUTPUT_RATIOS,
    Thickness, ThumbnailSettings, WatermarkOptions, WatermarkPosition, beautify_options_from_editor,
    calculate_output_padding, canvas_shadow_color, detect_smart_padding_insets, parse_aspect_ratio,
    parse_background_color, parse_background_type, plan_beautify, scale_watermark_options_for_preview,
    should_create_thumbnail, thumbnail_file_name, thumbnail_size, watermark_location, watermark_preview_size,
};
use sx_color::Rgba;
use sx_raster::RgbaImage;

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

/// A picture of one colour whose pixels `paint` may change.
fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    let data: Vec<u8> = (0..width * height).flat_map(|_| c).collect();
    RgbaImage::new(width, height, data).expect("buffer")
}

/// The picture with a block of pixels recoloured.
fn with_block(image: &RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 4]) -> RgbaImage {
    let mut data = image.data().to_vec();
    // Every pixel of the block gets the colour
    for y in y0..y1 {
        for x in x0..x1 {
            let at = ((y * image.width() + x) * 4) as usize;
            data[at..at + 4].copy_from_slice(&c);
        }
    }
    RgbaImage::new(image.width(), image.height(), data).expect("buffer")
}

/// Covers: [F-BEA-01]
#[test]
fn defaults_are_the_image_editor_options_values() {
    // Ported: $TS beautifier.test.ts "[F-BEA-01] defaults are the ImageEditorOptions values"
    let d = BeautifyOptions::default();
    assert_eq!(
        (
            d.margin,
            d.padding,
            d.smart_padding,
            d.rounded_corner,
            d.shadow_radius,
            d.kind,
            d.output_ratio.as_str()
        ),
        (80.0, 40.0, true, 20.0, 30.0, BackgroundType::Transparent, "Auto")
    );
    let none = rgba(0, 0, 0, 0);
    assert_eq!(
        parse_background_color(&d.gradient_color1_hex, none),
        rgba(221, 36, 118, 255)
    );
    assert_eq!(parse_background_color(&d.color_hex, none), rgba(34, 34, 34, 255));
    assert_eq!(OUTPUT_RATIOS.len(), 9);
}

/// Covers: [F-BEA-01]
#[test]
fn starts_from_the_saved_editor_options() {
    // Ported: $TS beautifier.test.ts "starts from the saved editor options: sizes at least 0, bad colors fall back, unknown types are Transparent"
    // The saved defaults give the panel defaults
    let saved = EditorBackgroundFields::default();
    assert_eq!(
        beautify_options_from_editor(&saved, "Auto"),
        BeautifyOptions::default()
    );
    let odd = beautify_options_from_editor(
        &EditorBackgroundFields {
            margin: -5.0,
            kind: "gradient".into(),
            color_hex: "nonsense".into(),
            gradient_color1_hex: "#00112233".into(),
            ..EditorBackgroundFields::default()
        },
        "16:9",
    );
    assert_eq!(
        (
            odd.margin,
            odd.kind,
            odd.color_hex.as_str(),
            odd.gradient_color1_hex.as_str(),
            odd.output_ratio.as_str()
        ),
        (0.0, BackgroundType::Gradient, "#FF222222", "#00112233", "16:9")
    );
}

/// Covers: [F-BEA-01]
#[test]
fn reads_colors_types_and_ratios() {
    // Ported: $TS beautifier.test.ts "reads colors as #AARRGGBB or #RRGGBB, background types case-insensitively, and ratios as w:h"
    let fallback = rgba(1, 1, 1, 1);
    assert_eq!(
        parse_background_color("#80FF0000", fallback),
        rgba(255, 0, 0, 128)
    );
    assert_eq!(parse_background_color("00FF00", fallback), rgba(0, 255, 0, 255));
    assert_eq!(parse_background_color("nope", rgba(1, 2, 3, 4)), rgba(1, 2, 3, 4));
    assert_eq!(parse_background_type("gradient"), BackgroundType::Gradient);
    assert_eq!(parse_background_type("Sparkles"), BackgroundType::Transparent);
    assert!((parse_aspect_ratio("16:9").unwrap() - 16.0 / 9.0).abs() < 1e-9);
    // Auto, blank, zero and malformed ratios keep the natural ratio
    for bad in ["Auto", "", "0:3", "a:b", "1:2:3"] {
        assert_eq!(parse_aspect_ratio(bad), None, "{bad}");
    }
}

/// Covers: [F-BEA-01]
#[test]
fn lists_the_sixty_gradient_presets_first_sunset_glow() {
    // Ported: $TS beautifier.test.ts "lists the 60 gradient presets of the panel, first Sunset Glow"
    assert_eq!(GRADIENT_PRESETS.len(), 60);
    assert_eq!(
        (
            GRADIENT_PRESETS[0].name,
            GRADIENT_PRESETS[0].color1,
            GRADIENT_PRESETS[0].color2
        ),
        ("Sunset Glow", "#FF7E5F", "#FEB47B")
    );
    let names: std::collections::HashSet<_> = GRADIENT_PRESETS.iter().map(|p| p.name).collect();
    assert_eq!(names.len(), 60);
    // Every preset colour is a readable #RRGGBB
    for preset in GRADIENT_PRESETS.iter() {
        assert_ne!(
            parse_background_color(preset.color1, rgba(1, 2, 3, 4)),
            rgba(1, 2, 3, 4),
            "{}",
            preset.name
        );
        assert_ne!(
            parse_background_color(preset.color2, rgba(1, 2, 3, 4)),
            rgba(1, 2, 3, 4),
            "{}",
            preset.name
        );
    }
}

fn thick(l: f64, t: f64, r: f64, b: f64) -> Thickness {
    Thickness {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

/// Covers: [F-BEA-01]
/// Ports: R3-16 editor-core#48
#[test]
fn adds_ratio_padding_on_two_sides_only() {
    // Ported: $TS beautifier.test.ts "adds ratio padding on two sides only and does not count the frame padding"
    // 100x100 + margin 10 -> 120x120; a 2:1 target needs 120 more width, split to both sides
    assert_eq!(
        calculate_output_padding(10.0, 100.0, 100.0, Some(2.0)),
        thick(70.0, 10.0, 70.0, 10.0)
    );
    // A tall target adds vertical space
    assert_eq!(
        calculate_output_padding(10.0, 100.0, 100.0, Some(0.5)),
        thick(10.0, 70.0, 10.0, 70.0)
    );
    // Already at the ratio, no ratio, or an empty picture: the plain margin
    assert_eq!(
        calculate_output_padding(10.0, 100.0, 100.0, Some(1.0)),
        thick(10.0, 10.0, 10.0, 10.0)
    );
    assert_eq!(calculate_output_padding(10.0, 100.0, 100.0, None).left, 10.0);
    assert_eq!(calculate_output_padding(10.0, 0.0, 100.0, Some(2.0)).left, 10.0);
}

/// Covers: [F-BEA-01]
#[test]
fn scales_the_editor_shadow_alpha_by_80_over_128() {
    // Ported: $TS beautifier.test.ts "scales the editor shadow alpha by 80/128"
    assert_eq!(canvas_shadow_color("#80000000"), rgba(0, 0, 0, 80));
    assert_eq!(canvas_shadow_color("#FF102030"), rgba(16, 32, 48, 159));
    // An unreadable colour is the default shadow
    assert_eq!(canvas_shadow_color("???"), rgba(0, 0, 0, 80));
}

/// Covers: [F-BEA-01]
#[test]
fn smart_padding_finds_the_content_box_within_a_tolerance_of_30() {
    // Ported: $TS beautifier.test.ts "smart padding finds the content box within a tolerance of 30 against the top-left pixel"
    let white = solid(20, 12, [255; 4]);
    // A dark 4x3 block at (5, 4); a slightly different pixel (within 30) at (0, 5) is not content
    let image = with_block(
        &with_block(&white, 5, 4, 9, 7, [0, 0, 0, 255]),
        0,
        5,
        1,
        6,
        [240, 240, 240, 255],
    );
    assert_eq!(
        detect_smart_padding_insets(&image),
        Insets {
            left: 5,
            top: 4,
            right: 11,
            bottom: 5
        }
    );
    // One colour: nothing to crop
    assert_eq!(
        detect_smart_padding_insets(&solid(8, 8, [9; 4])),
        Insets::default()
    );
}

/// Covers: [F-BEA-01]
#[test]
fn smart_padding_tolerance_boundary_and_alpha() {
    // A difference of exactly 30 is still border, 31 is content; alpha counts like a colour channel
    let base = solid(6, 6, [100, 100, 100, 255]);
    let edge = with_block(&base, 2, 2, 3, 3, [130, 100, 100, 255]);
    assert_eq!(detect_smart_padding_insets(&edge), Insets::default());
    let over = with_block(&base, 2, 2, 3, 3, [131, 100, 100, 255]);
    assert_eq!(
        detect_smart_padding_insets(&over),
        Insets {
            left: 2,
            top: 2,
            right: 3,
            bottom: 3
        }
    );
    let faint = with_block(&base, 4, 1, 5, 2, [100, 100, 100, 200]);
    assert_eq!(
        detect_smart_padding_insets(&faint),
        Insets {
            left: 4,
            top: 1,
            right: 1,
            bottom: 4
        }
    );
}

/// Covers: [F-BEA-01]
#[test]
fn plans_the_output_size() {
    // Ported: $TS beautifier.test.ts "plans the output size: viewport + frame padding + margin, rounded; smart padding shrinks the viewport"
    let image = with_block(&solid(100, 60, [255; 4]), 20, 10, 80, 40, [0, 0, 0, 255]);
    let plain = plan_beautify(
        &image,
        &BeautifyOptions {
            smart_padding: false,
            ..BeautifyOptions::default()
        },
    );
    assert_eq!((plain.width, plain.height), (100 + 80 + 160, 60 + 80 + 160));
    let smart = plan_beautify(&image, &BeautifyOptions::default());
    // Viewport 60x30 -> card 140x110 -> output 300x270
    assert_eq!(
        (smart.viewport, smart.width, smart.height),
        ((20, 10, 60, 30), 300, 270)
    );
    // A 1:1 ratio widens the shorter side
    let square = plan_beautify(
        &image,
        &BeautifyOptions {
            output_ratio: "1:1".into(),
            ..BeautifyOptions::default()
        },
    );
    assert_eq!((square.width, square.height), (300, 300));
}

/// Covers: [F-BEA-01]
#[test]
fn plan_survives_extreme_and_non_finite_options() {
    // Negative and NaN sizes count as 0, a huge size stays a number (the drawing step refuses it), the output is >= 1 px
    let image = solid(10, 10, [1, 2, 3, 255]);
    let odd = BeautifyOptions {
        margin: f64::NAN,
        padding: -4.0,
        smart_padding: false,
        rounded_corner: f64::INFINITY,
        ..BeautifyOptions::default()
    };
    let plan = plan_beautify(&image, &odd);
    assert_eq!((plan.width, plan.height), (10, 10));
    assert!(plan.corner_radius.is_finite());
    let huge = plan_beautify(
        &image,
        &BeautifyOptions {
            margin: 1e12,
            ..BeautifyOptions::default()
        },
    );
    assert!(huge.width > 32_767);
}

/// Covers: [F-PIPE-30]
#[test]
fn places_the_watermark_on_nine_positions_with_integer_division() {
    // Ported: $TS beautifier.test.ts "places the watermark on nine positions with C# integer division"
    // A 101x51 canvas, a 20x10 mark and a 5 px margin
    let place = |p| watermark_location(101.0, 51.0, 20.0, 10.0, p, 5.0);
    assert_eq!(place(WatermarkPosition::TopLeft), (5.0, 5.0));
    assert_eq!(place(WatermarkPosition::TopCenter), (40.0, 5.0));
    assert_eq!(place(WatermarkPosition::TopRight), (76.0, 5.0));
    assert_eq!(place(WatermarkPosition::MiddleLeft), (5.0, 20.0));
    assert_eq!(place(WatermarkPosition::Center), (40.0, 20.0));
    assert_eq!(place(WatermarkPosition::MiddleRight), (76.0, 20.0));
    assert_eq!(place(WatermarkPosition::BottomLeft), (5.0, 36.0));
    assert_eq!(place(WatermarkPosition::BottomCenter), (40.0, 36.0));
    assert_eq!(place(WatermarkPosition::BottomRight), (76.0, 36.0));
}

/// Covers: [F-PIPE-30]
#[test]
fn previews_at_most_1600_px_and_scales_margin_and_text_size() {
    // Ported: $TS beautifier.test.ts "previews at most 1600 px on the larger side and scales margin and text size with it"
    assert_eq!(watermark_preview_size(800, 600), (800, 600));
    assert_eq!(watermark_preview_size(3200, 1600), (1600, 800));
    let base = WatermarkOptions {
        margin: 10.0,
        text_size: 40.0,
        ..WatermarkOptions::default()
    };
    let scaled = scale_watermark_options_for_preview(&base, 0.5);
    assert_eq!((scaled.margin, scaled.text_size), (5.0, 20.0));
    let tiny = scale_watermark_options_for_preview(
        &WatermarkOptions {
            margin: 1.0,
            text_size: 1.0,
            ..WatermarkOptions::default()
        },
        0.1,
    );
    assert_eq!((tiny.margin, tiny.text_size), (0.0, 1.0));
    // A 1-pixel-high strip keeps at least one pixel
    assert_eq!(watermark_preview_size(10_000, 1), (1600, 1));
}

fn settings(w: i32, h: i32, check: bool) -> ThumbnailSettings {
    ThumbnailSettings {
        width: w,
        height: h,
        name: "-t".into(),
        check_size: check,
    }
}

/// Covers: [F-T-13]
#[test]
fn thumbnail_rules_size_name_and_skip() {
    // Ported: $TS pipeline thumbnail rules used by createThumbnail ("skips when both sizes are 0 or ... not bigger")
    assert!(!should_create_thumbnail(&settings(0, 0, false), 50, 50));
    assert!(!should_create_thumbnail(&settings(100, 100, true), 50, 50));
    // 50 > 25 and 50 > 0: a 0 side never blocks the check
    assert!(should_create_thumbnail(&settings(25, 0, true), 50, 50));
    assert!(should_create_thumbnail(&settings(25, 0, false), 50, 50));
    // A negative size counts as unset
    assert!(!should_create_thumbnail(&settings(-5, -5, false), 50, 50));
    // A zero side keeps the aspect ratio, rounded, at least 1
    assert_eq!(thumbnail_size(&settings(100, 0, false), 400, 200), (100, 50));
    assert_eq!(thumbnail_size(&settings(0, 10, false), 400, 200), (20, 10));
    assert_eq!(thumbnail_size(&settings(100, 0, false), 10_000, 1), (100, 1));
    assert_eq!(thumbnail_size(&settings(30, 40, false), 400, 200), (30, 40));
    assert_eq!(
        thumbnail_file_name("shot.png", &settings(1, 1, false)),
        "shot-t.jpg"
    );
    assert_eq!(
        thumbnail_file_name(".hidden", &settings(1, 1, false)),
        ".hidden-t.jpg"
    );
    assert_eq!(
        thumbnail_file_name("a.b.png", &settings(1, 1, false)),
        "a.b-t.jpg"
    );
}
