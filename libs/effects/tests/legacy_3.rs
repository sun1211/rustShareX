//! Tests of the legacy `ImageEffectsLib` effects 35..51 (R3-13 part 3): Reflection, Shadow, Sharpen, Slice, Smooth, TornEdge,
//! WaveEdge and the manipulations AutoCrop, Canvas, Crop, Flip, ForceProportions, Resize, Rotate, RoundedCorners, Scale, Skew.
//! The `$TS` suites `image-effects/legacy-1.test.ts` and `canvaskit/legacy-1.test.ts` are ported case by case for these
//! types, plus a replay of the oracle goldens `fixtures/oracle/effects/{filters,manipulations}/legacy.<Type>.json` and edge
//! cases (one pixel, zero parameters, the defaults of the original).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;
mod oracle_support;

use common::obj;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_effects::{EffectCategory, EffectContext, apply_effect, effect_catalog, resolve_values};
use sx_raster::RgbaImage;
use sx_sharex_json::Value;

/// The 17 types of this part, in the order of the sorted original file list.
const TYPES: [&str; 17] = [
    "Reflection",
    "Shadow",
    "Sharpen",
    "Slice",
    "Smooth",
    "TornEdge",
    "WaveEdge",
    "AutoCrop",
    "Canvas",
    "Crop",
    "Flip",
    "ForceProportions",
    "Resize",
    "Rotate",
    "RoundedCorners",
    "Scale",
    "Skew",
];

/// A picture of one colour.
fn solid(width: u32, height: u32, r: u8, g: u8, b: u8, a: u8) -> RgbaImage {
    let data = [r, g, b, a].repeat((width * height) as usize);
    RgbaImage::new(width, height, data).unwrap()
}

/// A picture whose pixels all differ: red = x * 20 + 10, green = y * 20 + 10, blue = x + y, opaque.
fn pattern(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // One pixel per cell
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[(x * 20 + 10) as u8, (y * 20 + 10) as u8, (x + y) as u8, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// The pixel at (x, y).
fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    image.data()[i..i + 4].try_into().unwrap()
}

/// A copy of the picture with one pixel replaced.
fn with_pixel(image: &RgbaImage, x: u32, y: u32, value: [u8; 4]) -> RgbaImage {
    let mut data = image.data().to_vec();
    let i = ((y * image.width() + x) * 4) as usize;
    data[i..i + 4].copy_from_slice(&value);
    RgbaImage::new(image.width(), image.height(), data).unwrap()
}

/// Whether two pictures are identical (size and bytes).
fn same(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.width() == b.width() && a.height() == b.height() && a.data() == b.data()
}

/// The size of a picture.
fn size(image: &RgbaImage) -> [u32; 2] {
    [image.width(), image.height()]
}

/// A context whose random numbers come from a seeded generator, so the random effects repeat.
fn seeded(seed: u32) -> EffectContext {
    let state = Arc::new(AtomicU32::new(seed));
    let mut context = EffectContext::new(false);
    // Numerical Recipes generator scaled to [0, 1)
    context.random = Some(Arc::new(move || {
        let next = state
            .load(Ordering::SeqCst)
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        state.store(next, Ordering::SeqCst);
        f64::from(next) / 4_294_967_296.0
    }));
    context
}

/// Applies `legacy.<kind>` with the given values (JSON object text).
fn run(kind: &str, values: &str, image: &RgbaImage) -> RgbaImage {
    run_with(kind, values, image, &seeded(7))
}

/// Applies `legacy.<kind>` with a given context.
fn run_with(kind: &str, values: &str, image: &RgbaImage, context: &EffectContext) -> RgbaImage {
    let id = format!("legacy.{kind}");
    apply_effect(effect_catalog(), &id, image, Some(&obj(values)), context)
        .unwrap()
        .unwrap_or_else(|| panic!("{id} is not registered"))
}

/// A parameter default of an effect, as text.
fn default_text(kind: &str, key: &str) -> String {
    let effect = effect_catalog().get(&format!("legacy.{kind}")).unwrap().clone();
    let values = resolve_values(effect.parameters(), None);
    // Which parameter kinds exist decides how each value is rendered as text.
    match values.get(key).unwrap_or_else(|| panic!("{kind} has no {key}")) {
        Value::Bool(flag) => flag.to_string(),
        Value::String(text) => text.clone(),
        other => other
            .as_f64()
            .map_or_else(|| format!("{other:?}"), |n| n.to_string()),
    }
}

/// Covers: [F-FX-02]
#[test]
fn all_17_types_are_registered_in_their_category_with_the_original_defaults() {
    // The category of each type follows its folder in the original
    for kind in TYPES {
        let effect = effect_catalog()
            .get(&format!("legacy.{kind}"))
            .unwrap_or_else(|| panic!("legacy.{kind} is missing"))
            .clone();
        // These kinds are filters in the original; the rest are manipulations.
        let expected = if matches!(
            kind,
            "Reflection" | "Shadow" | "Sharpen" | "Slice" | "Smooth" | "TornEdge" | "WaveEdge"
        ) {
            EffectCategory::Filters
        } else {
            EffectCategory::Manipulations
        };
        assert_eq!(effect.category(), expected, "{kind}");
        assert!(!effect.description().is_empty(), "{kind} has no description");
    }
    // Defaults are the `[DefaultValue]` of the original properties
    let defaults = [
        ("Reflection", "Percentage", "20"),
        ("Reflection", "MaxAlpha", "255"),
        ("Reflection", "MinAlpha", "0"),
        ("Reflection", "Offset", "0"),
        ("Reflection", "Skew", "false"),
        ("Reflection", "SkewSize", "25"),
        ("Shadow", "Opacity", "0.6"),
        ("Shadow", "Size", "10"),
        ("Shadow", "Darkness", "0"),
        ("Shadow", "Color", "Black"),
        ("Shadow", "Offset", "0, 0"),
        ("Shadow", "AutoResize", "true"),
        ("Slice", "MinSliceHeight", "10"),
        ("Slice", "MaxSliceHeight", "100"),
        ("Slice", "MinSliceShift", "0"),
        ("Slice", "MaxSliceShift", "10"),
        ("TornEdge", "Depth", "15"),
        ("TornEdge", "Range", "20"),
        ("TornEdge", "Sides", "15"),
        ("TornEdge", "CurvedEdges", "true"),
        ("WaveEdge", "Depth", "15"),
        ("WaveEdge", "Range", "20"),
        ("WaveEdge", "Sides", "15"),
        ("AutoCrop", "Sides", "15"),
        ("AutoCrop", "Padding", "0"),
        ("Canvas", "Margin", "0, 0, 0, 0"),
        ("Canvas", "MarginMode", "AbsoluteSize"),
        ("Canvas", "Color", "Transparent"),
        ("Crop", "Margin", "0, 0, 0, 0"),
        ("Flip", "Horizontally", "false"),
        ("Flip", "Vertically", "false"),
        ("ForceProportions", "ProportionalWidth", "1"),
        ("ForceProportions", "ProportionalHeight", "1"),
        ("ForceProportions", "Method", "Grow"),
        ("ForceProportions", "GrowFillColor", "Transparent"),
        ("Resize", "Width", "250"),
        ("Resize", "Height", "0"),
        ("Resize", "Mode", "ResizeAll"),
        ("Rotate", "Angle", "0"),
        ("Rotate", "Upsize", "true"),
        ("Rotate", "Clip", "false"),
        ("RoundedCorners", "CornerRadius", "20"),
        ("Scale", "WidthPercentage", "100"),
        ("Scale", "HeightPercentage", "0"),
        ("Skew", "Horizontally", "0"),
        ("Skew", "Vertically", "0"),
    ];
    // Each default is checked against the original's value
    for (kind, key, expected) in defaults {
        assert_eq!(default_text(kind, key), expected, "{kind}.{key}");
    }
}

/// Covers: [F-FX-02]
#[test]
fn canvas_adds_absolute_or_percentage_margins_with_the_canvas_color_and_empty_margins_return_the_picture() {
    let image = solid(10, 6, 20, 40, 60, 255);
    // 1. Absolute: left 2, top 3, right 4, bottom 5 -> 16 x 14, red bands, picture inside
    let out = run("Canvas", r#"{"Margin": "2, 3, 4, 5", "Color": "Red"}"#, &image);
    assert_eq!(size(&out), [16, 14]);
    assert_eq!(px(&out, 0, 0), [255, 0, 0, 255]);
    assert_eq!(px(&out, 15, 13), [255, 0, 0, 255]);
    assert_eq!(px(&out, 2, 3), [20, 40, 60, 255]);
    assert_eq!(px(&out, 11, 8), [20, 40, 60, 255]);
    // 2. A transparent canvas color leaves the bands empty
    assert_eq!(px(&run("Canvas", r#"{"Margin": "2"}"#, &image), 0, 0)[3], 0);
    // 3. Percentage of canvas: 50% of 10 wide = 5 on each side
    let percent = run(
        "Canvas",
        r#"{"Margin": "50, 0, 50, 0", "MarginMode": "PercentageOfCanvas"}"#,
        &image,
    );
    assert_eq!(size(&percent), [20, 6]);
    // 4. All zero returns the same picture
    assert!(same(
        &run("Canvas", r#"{"Margin": "0, 0, 0, 0"}"#, &image),
        &image
    ));
}

/// Covers: [F-FX-02]
#[test]
fn resize_keeps_the_ratio_for_a_zero_side_and_honors_the_mode_and_scale_uses_percentages() {
    let image = solid(8, 4, 30, 60, 90, 255);
    // 1. Width 4 and height 0 keeps the ratio
    let wide = run("Resize", r#"{"Width": 4, "Height": 0}"#, &image);
    assert_eq!(size(&wide), [4, 2]);
    assert_eq!(px(&wide, 2, 1), [30, 60, 90, 255]);
    // 2. ResizeIfBigger skips when the picture already fits; ResizeIfSmaller skips when it is larger
    assert!(same(
        &run("Resize", r#"{"Width": 16, "Mode": "ResizeIfBigger"}"#, &image),
        &image
    ));
    assert!(same(
        &run("Resize", r#"{"Width": 4, "Mode": "ResizeIfSmaller"}"#, &image),
        &image
    ));
    assert_eq!(
        run("Resize", r#"{"Width": 16, "Mode": "ResizeIfSmaller"}"#, &image).width(),
        16
    );
    // 3. Scale: 50% of the width, the height follows the ratio
    let half = run(
        "Scale",
        r#"{"WidthPercentage": 50, "HeightPercentage": 0}"#,
        &image,
    );
    assert_eq!(size(&half), [4, 2]);
    // 4. 0 % of both is unchanged
    let none = run(
        "Scale",
        r#"{"WidthPercentage": 0, "HeightPercentage": 0}"#,
        &image,
    );
    assert!(same(&none, &image));
}

/// Covers: [F-FX-02]
#[test]
fn rotate_turns_the_canvas_to_the_bounding_box_keeps_the_size_when_not_upsizing_and_returns_for_0_degrees() {
    let image = solid(8, 4, 200, 50, 50, 255);
    // 1. 90 degrees swaps the sides
    let turned = run("Rotate", r#"{"Angle": 90}"#, &image);
    assert_eq!(size(&turned), [4, 8]);
    let middle = px(&turned, 2, 4);
    assert!(middle[0].abs_diff(200) <= 2 && middle[3] == 255, "{middle:?}");
    // 2. No upsize, no clip: same size, the picture shrinks to fit so the corners stay empty
    let fit = run(
        "Rotate",
        r#"{"Angle": 45, "Upsize": false, "Clip": false}"#,
        &image,
    );
    assert_eq!(size(&fit), [8, 4]);
    assert_eq!(px(&fit, 0, 0)[3], 0);
    // 3. Clip: same size, corners cut
    let clip = run(
        "Rotate",
        r#"{"Angle": 45, "Upsize": false, "Clip": true}"#,
        &image,
    );
    assert_eq!(size(&clip), [8, 4]);
    // 4. 0 degrees is the same picture
    assert!(same(&run("Rotate", r#"{"Angle": 0}"#, &image), &image));
}

/// Covers: [F-FX-02]
#[test]
fn skew_grows_the_canvas_by_the_skew_amounts_and_leaves_empty_triangles() {
    let out = run(
        "Skew",
        r#"{"Horizontally": 6, "Vertically": 0}"#,
        &solid(10, 10, 100, 150, 200, 255),
    );
    assert_eq!(size(&out), [16, 10]);
    // The top row starts at the left, the bottom row is shifted right by the skew
    assert!(px(&out, 1, 0)[3] > 200);
    assert_eq!(px(&out, 1, 8)[3], 0);
    // The last row maps to y = 9 (the original maps the bottom-left corner to height - 1), so row 8 is the lowest covered row
    assert!(px(&out, 12, 8)[3] > 200);
}

/// Covers: [F-FX-02]
#[test]
fn rounded_corners_cut_the_corner_pixels_and_keep_the_middle() {
    let flat = solid(20, 20, 10, 20, 30, 255);
    let out = run("RoundedCorners", r#"{"CornerRadius": 6}"#, &flat);
    assert_eq!(px(&out, 0, 0)[3], 0);
    assert_eq!(px(&out, 10, 10), [10, 20, 30, 255]);
    // A radius of zero keeps every pixel
    assert_eq!(
        px(&run("RoundedCorners", r#"{"CornerRadius": 0}"#, &flat), 0, 0),
        [10, 20, 30, 255]
    );
}

/// Covers: [F-FX-02]
#[test]
fn force_proportions_grows_with_the_fill_color_or_crops_around_the_center() {
    let image = solid(8, 4, 10, 20, 30, 255);
    // 1. Grow to a square
    let grown = run(
        "ForceProportions",
        r#"{"ProportionalWidth": 1, "ProportionalHeight": 1, "GrowFillColor": "Red"}"#,
        &image,
    );
    assert_eq!(size(&grown), [8, 8]);
    assert_eq!(px(&grown, 0, 0), [255, 0, 0, 255]);
    assert_eq!(px(&grown, 4, 4), [10, 20, 30, 255]);
    // 2. Crop to a square
    let cropped = run(
        "ForceProportions",
        r#"{"ProportionalWidth": 1, "ProportionalHeight": 1, "Method": "Crop"}"#,
        &image,
    );
    assert_eq!(size(&cropped), [4, 4]);
}

/// Covers: [F-FX-02]
#[test]
fn autocrop_padding_grows_the_cropped_picture_with_the_top_left_color_of_the_source() {
    // A single dark pixel marks the content to keep
    let image = with_pixel(&solid(10, 10, 255, 255, 255, 255), 5, 5, [0, 0, 0, 255]);
    let out = run("AutoCrop", r#"{"Padding": 2}"#, &image);
    assert_eq!(size(&out), [5, 5]);
    assert_eq!(px(&out, 0, 0), [255, 255, 255, 255]);
    assert_eq!(px(&out, 2, 2), [0, 0, 0, 255]);
}

/// Covers: [F-FX-02]
#[test]
fn flip_mirrors_horizontally_vertically_or_both_and_no_flip_returns_the_picture() {
    // A picture whose pixels are all different
    let image = pattern(5, 3);
    let h = run("Flip", r#"{"Horizontally": true}"#, &image);
    assert_eq!(px(&h, 0, 0), px(&image, 4, 0));
    let v = run("Flip", r#"{"Vertically": true}"#, &image);
    assert_eq!(px(&v, 2, 0), px(&image, 2, 2));
    let both = run("Flip", r#"{"Horizontally": true, "Vertically": true}"#, &image);
    assert_eq!(px(&both, 0, 0), px(&image, 4, 2));
    assert!(same(&run("Flip", "{}", &image), &image));
}

/// Covers: [F-FX-02]
#[test]
fn crop_cuts_the_margins_and_a_negative_side_or_empty_margin_or_margins_that_eat_everything_leave_the_picture()
 {
    let image = pattern(10, 8);
    let out = run("Crop", r#"{"Margin": "1, 2, 3, 1"}"#, &image);
    assert_eq!(size(&out), [6, 5]);
    assert_eq!(px(&out, 0, 0), px(&image, 1, 2));
    // The cases that return the picture unchanged
    assert!(same(&run("Crop", r#"{"Margin": "0, 0, 0, 0"}"#, &image), &image));
    assert!(same(&run("Crop", r#"{"Margin": "-1, 0, 0, 0"}"#, &image), &image));
    assert!(same(&run("Crop", r#"{"Margin": "6, 0, 6, 0"}"#, &image), &image));
}

/// Covers: [F-FX-02]
#[test]
fn autocrop_removes_the_uniform_border_on_the_chosen_sides_and_pads_with_the_corner_color() {
    // 10x8 white with a 2x3 black block at (3,2)
    let mut image = solid(10, 8, 255, 255, 255, 255);
    // Paint the black block (2 wide, 3 high) at x 3, y 2
    for (x, y) in [(3, 2), (4, 2), (3, 3), (4, 3), (3, 4), (4, 4)] {
        image = with_pixel(&image, x, y, [0, 0, 0, 255]);
    }
    let all = run("AutoCrop", "{}", &image);
    assert_eq!(size(&all), [2, 3]);
    assert_eq!(px(&all, 0, 0), [0, 0, 0, 255]);
    // Only the left and top sides: the right and bottom white stays
    let left_top = run("AutoCrop", r#"{"Sides": "Left, Top"}"#, &image);
    assert_eq!(size(&left_top), [7, 6]);
    // Nothing selected, or a one-color picture, is returned as it is
    assert!(same(&run("AutoCrop", r#"{"Sides": 0}"#, &image), &image));
    let flat = solid(4, 4, 9, 9, 9, 255);
    assert!(same(&run("AutoCrop", "{}", &flat), &flat));
}

/// Covers: [F-FX-02]
#[test]
fn early_returns_keep_the_picture_without_drawing() {
    let small = solid(30, 30, 1, 2, 3, 255);
    // Nothing to tear, too small, no sides: unchanged
    assert!(same(&run("TornEdge", r#"{"Range": 20}"#, &small), &small));
    assert!(same(&run("TornEdge", r#"{"Depth": 0}"#, &small), &small));
    assert!(same(&run("WaveEdge", r#"{"Sides": 0}"#, &small), &small));
    // The ones that return early in the manipulations
    assert_eq!(run("Rotate", r#"{"Angle": 0}"#, &small).width(), 30);
    assert_eq!(run("Skew", "{}", &small).width(), 30);
    assert_eq!(run("Resize", r#"{"Width": 0, "Height": 0}"#, &small).width(), 30);
}

/// Covers: [F-FX-02]
#[test]
fn the_convolution_filters_keep_flat_pictures_and_sharpen_and_smooth_follow_their_kernels() {
    let flat = solid(5, 5, 100, 100, 100, 255);
    // Smooth and sharpen keep a flat picture
    for kind in ["Smooth", "Sharpen"] {
        assert_eq!(px(&run(kind, "{}", &flat), 2, 2), [100, 100, 100, 255], "{kind}");
    }
    // A single bright dot in the dark: sharpen puts 11/3 of it on the dot and clamps the four neighbours to zero
    let dark = solid(5, 5, 0, 0, 0, 255);
    let dot = with_pixel(&dark, 2, 2, [30, 60, 90, 255]);
    let sharp = run("Sharpen", "{}", &dot);
    assert_eq!(px(&sharp, 2, 2), [110, 220, 255, 255]);
    assert_eq!(px(&sharp, 1, 2), [0, 0, 0, 255]);
    assert_eq!(px(&sharp, 1, 1), [0, 0, 0, 255]);
    // Smooth spreads a ninth of the dot onto every cell of the 3x3 block and leaves the rest
    let smooth = run("Smooth", "{}", &dot);
    assert_eq!(px(&smooth, 1, 1), [3, 6, 10, 255]);
    assert_eq!(px(&smooth, 3, 3), [3, 6, 10, 255]);
    assert_eq!(px(&smooth, 0, 0), [0, 0, 0, 255]);
    // The alpha channel is copied untouched
    let half = with_pixel(&dot, 0, 0, [0, 0, 0, 77]);
    assert_eq!(px(&run("Smooth", "{}", &half), 0, 0)[3], 77);
}

/// Covers: [F-FX-02]
#[test]
fn slice_keeps_the_size_shifts_rows_sideways_deterministically_and_zero_shifts_return_the_same_picture() {
    let image = solid(20, 30, 1, 2, 3, 255);
    let values = r#"{"MinSliceHeight": 5, "MaxSliceHeight": 10, "MinSliceShift": 3, "MaxSliceShift": 6}"#;
    let a = run("Slice", values, &image);
    let b = run("Slice", values, &image);
    assert_eq!(size(&a), [20, 30]);
    // The same random numbers give the same slices
    assert!(same(&a, &b));
    // Some rows lost pixels at an edge
    assert!(a.data().chunks(4).any(|pixel| pixel[3] == 0));
    // Without a shift the picture stays as it is
    assert!(same(
        &run("Slice", r#"{"MinSliceShift": 0, "MaxSliceShift": 0}"#, &image),
        &image
    ));
}

/// Covers: [F-FX-02]
#[test]
fn torn_edge_and_wave_edge_cut_the_corners_and_keep_the_middle_and_the_left_only_wave_keeps_the_right_side_straight()
 {
    let flat = solid(100, 100, 77, 88, 99, 255);
    let torn = run("TornEdge", r#"{"Depth": 12, "Range": 10}"#, &flat);
    assert_eq!(px(&torn, 50, 50), [77, 88, 99, 255]);
    assert!(px(&torn, 0, 0)[3] < 255);
    let wavy = run("WaveEdge", r#"{"Depth": 12, "Range": 20}"#, &flat);
    assert_eq!(px(&wavy, 50, 50), [77, 88, 99, 255]);
    assert_eq!(px(&wavy, 0, 0)[3], 0);
    // Only the left side waves: the right edge pixel at mid height stays opaque
    let left = run(
        "WaveEdge",
        r#"{"Depth": 12, "Range": 20, "Sides": "Left"}"#,
        &flat,
    );
    assert_eq!(px(&left, 99, 50)[3], 255);
    // Straight (non-curved) torn edges work as well
    let straight = run(
        "TornEdge",
        r#"{"Depth": 12, "Range": 10, "CurvedEdges": false}"#,
        &flat,
    );
    assert_eq!(px(&straight, 50, 50), [77, 88, 99, 255]);
}

/// Covers: [F-FX-02]
#[test]
fn shadow_grows_the_canvas_by_size_and_offset_darkness_raises_the_alpha_and_no_auto_resize_keeps_the_size() {
    let image = solid(10, 10, 255, 0, 0, 255);
    let out = run("Shadow", r#"{"Size": 4, "Offset": "3, 2", "Opacity": 1}"#, &image);
    // 10 + 2*4 + |3| by 10 + 2*4 + |2|
    assert_eq!(size(&out), [21, 20]);
    // The picture is at max(size, -offset + size) = 4; its center is still red
    assert_eq!(px(&out, 9, 9), [255, 0, 0, 255]);
    // The shadow shows to the right of the picture
    assert!(px(&out, 15, 9)[3] > 0);
    // No auto resize: same size as the picture
    let fixed = run("Shadow", r#"{"Size": 4, "AutoResize": false}"#, &image);
    assert_eq!(size(&fixed), [10, 10]);
    // More darkness makes the shadow denser
    let dense = run(
        "Shadow",
        r#"{"Size": 4, "Offset": "3, 2", "Opacity": 0.5, "Darkness": 2}"#,
        &image,
    );
    let light = run(
        "Shadow",
        r#"{"Size": 4, "Offset": "3, 2", "Opacity": 0.5, "Darkness": 0}"#,
        &image,
    );
    assert!(px(&dense, 15, 9)[3] > px(&light, 15, 9)[3]);
}

/// Covers: [F-FX-02]
#[test]
fn reflection_stacks_a_faded_mirror_under_the_picture_with_the_offset_and_optional_skew() {
    let image = solid(10, 20, 50, 100, 150, 255);
    let out = run(
        "Reflection",
        r#"{"Percentage": 50, "MaxAlpha": 200, "MinAlpha": 0, "Offset": 3}"#,
        &image,
    );
    // 20 + 3 + 10
    assert_eq!(size(&out), [10, 33]);
    assert_eq!(px(&out, 5, 5), [50, 100, 150, 255]);
    // The reflection starts at 20 + 3 with MaxAlpha and fades toward the bottom
    assert!(px(&out, 5, 23)[3] <= 200);
    assert!(px(&out, 5, 23)[3] > px(&out, 5, 32)[3]);
    // The offset gap stays empty
    assert_eq!(px(&out, 5, 21)[3], 0);
    // Skew widens the output by the skew size
    assert_eq!(
        run("Reflection", r#"{"Skew": true, "SkewSize": 6}"#, &image).width(),
        16
    );
}

/// Covers: [F-FX-02]
#[test]
fn edge_cases_one_pixel_pictures_and_zero_parameters_never_fail() {
    let one = solid(1, 1, 40, 50, 60, 255);
    // The expected size of each type on a 1x1 picture with the defaults of the original
    let expected = [
        ("Reflection", [1, 2]),
        ("Shadow", [21, 21]),
        ("Sharpen", [1, 1]),
        ("Slice", [1, 1]),
        ("Smooth", [1, 1]),
        ("TornEdge", [1, 1]),
        ("WaveEdge", [1, 1]),
        ("AutoCrop", [1, 1]),
        ("Canvas", [1, 1]),
        ("Crop", [1, 1]),
        ("Flip", [1, 1]),
        ("ForceProportions", [1, 1]),
        ("Resize", [250, 250]),
        ("Rotate", [1, 1]),
        ("RoundedCorners", [1, 1]),
        ("Scale", [1, 1]),
        ("Skew", [1, 1]),
    ];
    // Every type accepts a one-pixel picture
    for (kind, dimensions) in expected {
        assert_eq!(size(&run(kind, "{}", &one)), dimensions, "{kind}");
    }
    // Zero parameters: no tear depth, no slice heights below one, no sizes, no radius
    assert!(same(
        &run("TornEdge", r#"{"Range": 0}"#, &solid(60, 60, 1, 2, 3, 255)),
        &solid(60, 60, 1, 2, 3, 255)
    ));
    assert_eq!(
        size(&run(
            "Slice",
            r#"{"MinSliceHeight": 0, "MaxSliceHeight": 0}"#,
            &one
        )),
        [1, 1]
    );
    assert_eq!(size(&run("Shadow", r#"{"Size": 0}"#, &one)), [1, 1]);
    assert_eq!(
        size(&run(
            "Reflection",
            r#"{"Percentage": 0}"#,
            &solid(4, 10, 1, 2, 3, 255)
        )),
        [4, 11]
    );
    // A flat-colored 1x1 picture cannot be cropped by AutoCrop and Crop of everything keeps it
    assert!(same(&run("Crop", r#"{"Margin": "1"}"#, &one), &one));
    // Skew by a negative amount grows the canvas as well
    assert_eq!(
        size(&run(
            "Skew",
            r#"{"Horizontally": -4, "Vertically": -2}"#,
            &solid(10, 10, 1, 2, 3, 255)
        )),
        [14, 12]
    );
}

/// Covers: [F-FX-02]
#[test]
fn force_proportions_grows_the_height_of_a_wide_picture_rounding_half_to_even() {
    // 1000 x 333 to 16:9: the target is taller, so 1000 / (16/9) = 562.5 rounds half to even to 562 and the width stays
    let image = solid(1000, 333, 1, 2, 3, 255);
    let out = run(
        "ForceProportions",
        r#"{"ProportionalWidth": 16, "ProportionalHeight": 9, "Method": "Grow"}"#,
        &image,
    );
    // The width stays and the height grows
    assert_eq!(size(&out), [1000, 562]);
}

/// Covers: [F-FX-02]
#[test]
fn oracle_goldens_of_the_deterministic_types_replay_within_the_tolerance_of_the_skia_engine() {
    let filters: Vec<String> = [
        "Reflection",
        "Shadow",
        "Sharpen",
        "Smooth",
        "TornEdge",
        "WaveEdge",
    ]
    .iter()
    .map(|kind| format!("legacy.{kind}"))
    .collect();
    let manipulations: Vec<String> = [
        "AutoCrop",
        "Canvas",
        "Crop",
        "Flip",
        "ForceProportions",
        "Rotate",
        "RoundedCorners",
        "Scale",
        "Skew",
    ]
    .iter()
    .map(|kind| format!("legacy.{kind}"))
    .collect();
    // Resize is hash-only (250 x 188) and the engines differ in the last bit of the cubic filter: NOT VERIFIED
    let mut failures = oracle_support::replay("filters", &filters, |_| (1, 0.01));
    failures.extend(oracle_support::replay("manipulations", &manipulations, |_| {
        (1, 0.01)
    }));
    assert!(failures.is_empty(), "{failures:#?}");
}
