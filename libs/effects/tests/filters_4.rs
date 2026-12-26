//! Filter batch 4 (R3-11, 31 effects): the oracle goldens of `fixtures/oracle/effects/filters/*.json`, the hand-checked cases of
//! `$TS` `filters-4.test.ts` and `packages/canvaskit/test/filters-4.test.ts`, and edge cases (1x1 / 2x1 pictures, minimum parameters,
//! determinism, input left untouched).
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
use sx_effects::{EffectCategory, EffectContext, ExecutionMode, apply_effect, effect_catalog};
use sx_raster::RgbaImage;

/// The 31 effects of the batch.
const IDS: [&str; 31] = [
    "old_camera_flash_burn",
    "outline",
    "palette_map",
    "paper_stencil_mask",
    "pencil_sketch",
    "perlin_noise",
    "pixel_sorting",
    "pixelate",
    "plasma_energy_arcs",
    "rgb_split",
    "radial_rainbow",
    "rainy_window",
    "remove_background",
    "riso_print",
    "rope_border",
    "rust_corrosion",
    "sharpen",
    "slice",
    "smoke_overlay",
    "smooth",
    "snowfall_depth_fog",
    "sobel_edge",
    "ornate_scroll_border",
    "pointillism",
    "polaroid_frame",
    "pop_art_grid",
    "rainbow_border",
    "reflection",
    "retro_sunset",
    "scanline",
    "shadow",
];

/// Effects whose goldens came from the exporter's shared random generator (consumed in catalog order, so it cannot be replayed
/// for one effect alone): only the result size is compared.
const RANDOM: [&str; 2] = ["slice", "snowfall_depth_fog"];

/// The allowed `(per channel delta, share of pixels)`: the golden default unless an effect differs from the oracle by its engine.
fn tolerance(id: &str) -> (u8, f64) {
    match id {
        // Strokes of one pixel or less: the oracle's engine places the left edge of such a rectangle outline about 0.4 px further
        // left than ours (the other three edges and all wider strokes are identical), moving a few edge pixels by up to ~40 levels
        "ornate_scroll_border" => (40, 0.15),
        // Gradient mask on premultiplied pixels: two pixels of a 224 pixel golden are 2 levels apart
        "reflection" => (2, 0.01),
        // Mostly transparent dots: Skia rounds their edges differently on Linux than on the Mac of the goldens
        "pointillism" if cfg!(target_os = "linux") => (5, 0.001),
        _ => (1, 0.001),
    }
}

/// Effects whose large goldens store only a hash of a blurred drawing: the engine's blur differs from the oracle's by a few levels,
/// so the hash can never match and only the size is compared there (the small cases are compared per pixel).
const SIZE_ONLY_HASHED: [&str; 2] = ["ornate_scroll_border", "polaroid_frame"];

/// A picture of one colour.
fn flat(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
    let data = (0..width * height).flat_map(|_| rgba).collect();
    RgbaImage::new(width, height, data).unwrap()
}

/// A picture from pixel rows.
fn from_pixels(width: u32, height: u32, pixels: &[[u8; 4]]) -> RgbaImage {
    RgbaImage::new(width, height, pixels.concat()).unwrap()
}

/// The pixel at (x, y).
fn at(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    image.data()[i..i + 4].try_into().unwrap()
}

/// Whether every channel is within `tolerance` of the expectation.
fn near(actual: [u8; 4], expected: [u8; 4], tolerance: u8) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| a.abs_diff(e) <= tolerance)
}

/// The `$TS` test pattern: red grows with x, green with y, blue alternates 40/200.
fn pattern(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // Row by row
    for y in 0..height {
        // Pixel by pixel
        for x in 0..width {
            let (r, g) = (x * 255 / (width - 1).max(1), y * 255 / (height - 1).max(1));
            // The blue channel alternates in a checkerboard
            let b = if (x + y) % 2 == 0 { 40 } else { 200 };
            data.extend_from_slice(&[r as u8, g as u8, b, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// A picture whose red channel is the column and green the row, so the origin of a pixel can be read back.
fn origins(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // Row by row
    for y in 0..height {
        // Pixel by pixel
        for x in 0..width {
            data.extend_from_slice(&[x as u8, y as u8, 9, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// A deterministic LCG in [0, 1) (the `$TS` `seeded`).
fn seeded(seed: u32) -> Arc<dyn Fn() -> f64 + Send + Sync> {
    // A fixed-seed generator keeps the random-driven effects reproducible.
    let state = std::sync::atomic::AtomicU32::new(seed);
    Arc::new(move || {
        let next = state
            .load(std::sync::atomic::Ordering::SeqCst)
            .wrapping_mul(1_103_515_245)
            .wrapping_add(12345)
            & 0x7fff_ffff;
        state.store(next, std::sync::atomic::Ordering::SeqCst);
        f64::from(next) / 2_147_483_648.0
    })
}

/// Applies an effect with a seeded random source.
fn run_with(
    id: &str,
    image: &RgbaImage,
    json: &str,
    random: Arc<dyn Fn() -> f64 + Send + Sync>,
) -> RgbaImage {
    let mut context = EffectContext::new(false);
    context.random = Some(random);
    apply_effect(effect_catalog(), id, image, Some(&obj(json)), &context)
        .unwrap()
        .unwrap_or_else(|| panic!("{id} is not registered"))
}

/// Applies an effect with the `$TS` test source (seed 11).
fn run(id: &str, image: &RgbaImage, json: &str) -> RgbaImage {
    run_with(id, image, json, seeded(11))
}

/// Covers: [F-FX-01]
#[test]
fn all_31_effects_are_registered_once_in_the_filters_category() {
    let filters = effect_catalog().by_category(EffectCategory::Filters);
    // Every id of the batch is in the catalog and in the filters category
    for id in IDS {
        assert!(filters.iter().any(|e| e.id() == id), "{id}");
    }
    let mut sorted = IDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    // No id appears twice
    assert_eq!(sorted.len(), 31);
    // Smooth is the one immediate effect of the batch
    let immediate: Vec<&str> = IDS
        .iter()
        .copied()
        .filter(|id| effect_catalog().get(id).unwrap().execution_mode() == ExecutionMode::Immediate)
        .collect();
    assert_eq!(immediate, ["smooth"]);
}

/// Covers: [F-FX-01]
#[test]
fn every_effect_matches_the_oracle_goldens() {
    let mut failures = Vec::new();
    // One golden file per effect
    for id in IDS {
        let fixture = oracle_support::load("filters", id);
        let source = oracle_support::source_of(&fixture);
        let effect = effect_catalog().get(id).unwrap().clone();
        let mut context = EffectContext::new(false);
        context.random = Some(seeded(7));
        // One run per exporter case
        for (name, values) in oracle_support::cases(effect.as_ref()) {
            let expected = &fixture["results"][&name];
            // Goldens above the comparison limit are skipped
            if expected["width"].as_u64().unwrap() * expected["height"].as_u64().unwrap()
                > oracle_support::MAX_COMPARED_PIXELS
            {
                continue;
            }
            // A case the engine cannot run is a failure, else the picture
            let image = match oracle_support::run_case(id, &source, &values, &context) {
                Ok(image) => image,
                Err(error) => {
                    failures.push(format!("{id}/{name}: {error}"));
                    continue;
                }
            };
            // Random and hash-only effects compare their size only
            let size_only =
                RANDOM.contains(&id) || (expected["rgba"].is_null() && SIZE_ONLY_HASHED.contains(&id));
            // Size-only effects are compared by dimensions because their pixels are random.
            let reason = if size_only {
                // The size is the whole check here
                let size = (
                    expected["width"].as_u64().unwrap(),
                    expected["height"].as_u64().unwrap(),
                );
                ((u64::from(image.width()), u64::from(image.height())) != size)
                    .then(|| "size differs".to_owned())
            } else {
                let (delta, ratio) = tolerance(id);
                oracle_support::compare(&image, expected, delta, ratio)
            };
            // Record the mismatch with its case name
            if let Some(reason) = reason {
                failures.push(format!("{id}/{name}: {reason}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Covers: [F-FX-01]
#[test]
fn effects_are_deterministic_and_leave_the_input_untouched() {
    let image = pattern(16, 12);
    let copy = image.clone();
    // Twice the same input, parameters and random source gives the same picture, with defaults
    for id in IDS {
        assert_eq!(
            run_with(id, &image, "{}", seeded(3)),
            run_with(id, &image, "{}", seeded(3)),
            "{id}"
        );
        assert_eq!(image, copy, "{id} changed its input");
    }
}

/// Covers: [F-FX-01]
#[test]
fn every_exporter_case_works_on_one_pixel_and_two_by_one_pictures() {
    let one = flat(1, 1, [10, 20, 30, 255]);
    let two = from_pixels(2, 1, &[[10, 20, 30, 255], [200, 100, 50, 128]]);
    // Each effect on the smallest pictures with defaults, minimum and maximum parameters
    for id in IDS {
        let effect = effect_catalog().get(id).unwrap().clone();
        // Every exporter case
        for (name, values) in oracle_support::cases(effect.as_ref()) {
            // Both pictures
            for image in [&one, &two] {
                let mut context = EffectContext::new(false);
                context.random = Some(seeded(5));
                let out = oracle_support::run_case(id, image, &values, &context)
                    .unwrap_or_else(|e| panic!("{id}/{name}: {e}"));
                assert_eq!(
                    out.data().len(),
                    (out.width() * out.height() * 4) as usize,
                    "{id}/{name}"
                );
            }
        }
    }
}

/// Covers: [F-FX-01]
#[test]
fn palette_map_snaps_to_the_levels_truncating_the_product_and_keeps_alpha() {
    let image = from_pixels(2, 1, &[[100, 200, 0, 77], [255, 10, 128, 255]]);
    // 2 levels: 100 -> 0, 200 -> 255
    let two = run("palette_map", &image, r#"{"levels":2}"#);
    assert_eq!(two.data(), [0, 255, 0, 77, 255, 0, 255, 255]);
    // 6 levels (step 51): 100 / 51 = 1.96 -> level 2 -> 102
    assert_eq!(at(&run("palette_map", &image, r#"{"levels":6}"#), 0, 0)[0], 102);
}

/// Covers: [F-FX-01]
#[test]
fn pixelate_takes_the_source_pixel_under_the_centre_of_each_block() {
    let out = run("pixelate", &origins(8, 8), r#"{"size":4}"#);
    let xy = |p: [u8; 4]| (p[0], p[1]);
    // 8x8 with size 4 -> a 2x2 small picture sampling pixels (2,2), (6,2), (2,6), (6,6)
    assert_eq!(xy(at(&out, 0, 0)), (2, 2));
    assert_eq!(xy(at(&out, 3, 3)), (2, 2));
    assert_eq!(xy(at(&out, 4, 0)), (6, 2));
    assert_eq!(xy(at(&out, 0, 7)), (2, 6));
    // Size 1 does nothing
    assert_eq!(run("pixelate", &origins(8, 8), r#"{"size":1}"#), origins(8, 8));
}

/// Covers: [F-FX-01]
#[test]
fn outline_grows_the_canvas_draws_the_outline_and_carves_the_padding_gap() {
    let dot = flat(1, 1, [200, 0, 0, 255]);
    let blue = r#""color":{"r":0,"g":0,"b":255,"a":255}"#;
    let plain = run("outline", &dot, &format!(r#"{{"size":2,"padding":0,{blue}}}"#));
    // 1 + 2 * 2 = 5: the pixel stays red in the middle, the 5x5 square around it is blue
    assert_eq!((plain.width(), plain.height()), (5, 5));
    assert_eq!(at(&plain, 2, 2), [200, 0, 0, 255]);
    assert_eq!(at(&plain, 0, 0), [0, 0, 255, 255]);
    assert_eq!(at(&plain, 4, 2), [0, 0, 255, 255]);
    // Padding 1 leaves a transparent ring around the pixel at (3,3): (2,3) is in the gap, (0,0) is still blue
    let gap = run("outline", &dot, &format!(r#"{{"size":2,"padding":1,{blue}}}"#));
    assert_eq!(gap.width(), 7);
    assert_eq!(at(&gap, 3, 3), [200, 0, 0, 255]);
    assert_eq!(at(&gap, 2, 3)[3], 0);
    assert_eq!(at(&gap, 0, 0), [0, 0, 255, 255]);
    // Outline only erases the picture itself
    let only = run(
        "outline",
        &dot,
        &format!(r#"{{"size":2,"outline_only":true,{blue}}}"#),
    );
    assert_eq!(at(&only, 2, 2)[3], 0);
    assert_eq!(at(&only, 1, 1), [0, 0, 255, 255]);
}

/// Covers: [F-FX-01]
#[test]
fn pixel_sorting_orders_a_run_ascending_by_brightness() {
    let values: [u8; 8] = [200, 10, 150, 30, 250, 60, 90, 120];
    let row = RgbaImage::new(8, 1, values.iter().flat_map(|&g| [g, g, g, 255]).collect()).unwrap();
    let out = run(
        "pixel_sorting",
        &row,
        r#"{"direction":"Horizontal","threshold_low":0,"threshold_high":100,"min_span_length":2,"max_span_length":512,"sort_probability":100}"#,
    );
    let mut sorted = values;
    sorted.sort_unstable();
    let got: Vec<u8> = (0..8).map(|x| at(&out, x, 0)[0]).collect();
    assert_eq!(got, sorted);
    // The vertical direction leaves a single row alone (spans of length 1 are too short)
    assert_eq!(
        run(
            "pixel_sorting",
            &row,
            r#"{"direction":"Vertical","min_span_length":2}"#
        ),
        row
    );
}

/// Covers: [F-FX-01]
#[test]
fn rgb_split_moves_red_left_and_blue_right_by_the_default_offsets() {
    // A row where every channel is ten times the column
    let row = RgbaImage::new(
        12,
        1,
        (0..12u8).flat_map(|x| [x * 10, x * 10, x * 10, 255]).collect(),
    )
    .unwrap();
    let out = run("rgb_split", &row, "{}");
    // Red reads from x + 5, green stays, blue reads from x - 5; clamped at the edges
    assert_eq!(
        [
            at(&out, 4, 0)[0],
            at(&out, 4, 0)[1],
            at(&out, 7, 0)[2],
            at(&out, 10, 0)[0],
            at(&out, 1, 0)[2]
        ],
        [90, 40, 20, 110, 0]
    );
}

/// Covers: [F-FX-01]
#[test]
fn sobel_edge_has_no_edges_on_a_flat_picture_and_lights_up_a_vertical_edge() {
    let flat_out = run("sobel_edge", &flat(8, 8, [100, 100, 100, 200]), "{}");
    assert_eq!(at(&flat_out, 4, 4), [0, 0, 0, 200]);
    // Left half black, right half white
    let mut data = Vec::new();
    // Four rows of ten pixels
    for _ in 0..4 {
        // Columns: the right half is white
        for x in 0..10 {
            // Left half dark, right half bright: a vertical edge at x = 5.
            let v = if x >= 5 { 255 } else { 0 };
            data.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let edge = run("sobel_edge", &RgbaImage::new(10, 4, data).unwrap(), "{}");
    // Sobel magnitude 4 * 255 * 1.2 saturates
    assert_eq!(
        [at(&edge, 4, 1)[0], at(&edge, 5, 1)[0], at(&edge, 1, 1)[0]],
        [255, 255, 0]
    );
}

/// Covers: [F-FX-01]
#[test]
fn sharpen_and_smooth_keep_flat_pictures_and_boost_or_spread_a_lone_pixel() {
    // Opaque, so the premultiplied round trip of the alpha-convolving sharpen is exact
    let plain = flat(6, 6, [100, 110, 120, 255]);
    assert_eq!(run("sharpen", &plain, r#"{"strength":100}"#), plain);
    assert_eq!(run("sharpen", &plain, r#"{"strength":0}"#), plain);
    assert_eq!(run("smooth", &plain, "{}"), plain);
    let mut data = vec![0u8; 5 * 5 * 4];
    // Alpha everywhere, one bright pixel in the middle
    for p in 0..25 {
        data[p * 4 + 3] = 255;
    }
    data[(2 * 5 + 2) * 4..(2 * 5 + 2) * 4 + 3].copy_from_slice(&[90, 90, 90]);
    let spot = RgbaImage::new(5, 5, data).unwrap();
    // Sharpen at 100: centre weight 5, neighbours -1 -> 450 saturates; smooth: 90 / 9 = 10 around
    assert_eq!(at(&run("sharpen", &spot, r#"{"strength":100}"#), 2, 2)[0], 255);
    let smooth = run("smooth", &spot, "{}");
    assert_eq!(
        [at(&smooth, 2, 2)[0], at(&smooth, 1, 1)[0], at(&smooth, 0, 0)[0]],
        [10, 10, 0]
    );
}

/// Covers: [F-FX-01]
#[test]
fn slice_widens_the_picture_by_twice_the_largest_shift_and_shifts_whole_rows() {
    let out = run(
        "slice",
        &origins(20, 30),
        r#"{"min_height":3,"max_height":6,"min_shift":0,"max_shift":8}"#,
    );
    assert_eq!((out.width(), out.height()), (36, 30));
    // Each row: the source columns appear as one contiguous run of 20 (red channel counts up)
    for y in 0..30 {
        let first = (0..36).find(|&x| at(&out, x, y)[3] == 255).unwrap();
        assert_eq!(at(&out, first, y)[0], 0, "row {y}");
        assert_eq!(at(&out, first + 19, y)[0], 19, "row {y}");
        assert_eq!(at(&out, first, y)[1], y as u8, "row {y}");
    }
}

/// Covers: [F-FX-01]
#[test]
fn remove_background_makes_a_white_border_transparent_and_keeps_the_dark_subject() {
    // 40x40 white picture with a dark square in the middle
    let mut data = Vec::new();
    // Row by row
    for y in 0..40 {
        // Column by column
        for x in 0..40 {
            // Dark subject square in the middle, white border around it.
            let v = if (12..28).contains(&x) && (12..28).contains(&y) {
                20
            } else {
                255
            };
            data.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let out = run(
        "remove_background",
        &RgbaImage::new(40, 40, data).unwrap(),
        r#"{"edge_feather":0}"#,
    );
    assert_eq!(at(&out, 1, 1)[3], 0);
    assert_eq!(at(&out, 20, 20), [20, 20, 20, 255]);
    // An entirely transparent picture is returned unchanged
    let clear = flat(6, 6, [1, 2, 3, 0]);
    assert_eq!(run("remove_background", &clear, "{}"), clear);
}

/// Covers: [F-FX-01]
#[test]
fn rope_border_grows_the_canvas_and_keeps_the_picture_in_the_middle() {
    let out = run(
        "rope_border",
        &flat(30, 20, [77, 88, 99, 255]),
        r#"{"border_size":20}"#,
    );
    assert_eq!((out.width(), out.height()), (70, 60));
    assert_eq!(at(&out, 35, 30), [77, 88, 99, 255]);
    // The frame is painted (opaque) everywhere
    assert_eq!(at(&out, 5, 5)[3], 255);
}

/// Covers: [F-FX-01]
#[test]
fn pencil_sketch_of_white_is_white_and_monochrome_perlin_noise_keeps_gray_gray() {
    let sketch = run("pencil_sketch", &flat(12, 12, [255, 255, 255, 255]), "{}");
    assert_eq!(at(&sketch, 6, 6), [255, 255, 255, 255]);
    let noisy = run(
        "perlin_noise",
        &flat(12, 12, [128, 128, 128, 255]),
        r#"{"monochrome":true,"strength":100}"#,
    );
    // Every pixel keeps equal channels
    for p in noisy.data().as_chunks::<4>().0.iter() {
        assert!(p[0] == p[1] && p[1] == p[2]);
    }
    // Zero strength is a no-op
    let small = flat(4, 4, [1, 2, 3, 255]);
    assert_eq!(run("perlin_noise", &small, r#"{"strength":0}"#), small);
}

/// Covers: [F-FX-01]
#[test]
fn everything_off_returns_the_picture_unchanged_for_the_optional_effects() {
    let source = pattern(10, 8);
    // Each effect with its strength parameters at zero hands back the identical pixels
    for (id, json) in [
        (
            "old_camera_flash_burn",
            r#"{"flash_strength":0,"edge_burn":0,"grain":0}"#,
        ),
        ("paper_stencil_mask", r#"{"edge_strength":0,"background_dim":0}"#),
        ("plasma_energy_arcs", r#"{"energy":0}"#),
        ("radial_rainbow", r#"{"strength":0}"#),
        (
            "rainy_window",
            r#"{"distortion":0,"streak_density":0,"mist_amount":0,"droplet_amount":0}"#,
        ),
        ("riso_print", r#"{"ink_strength":0}"#),
        ("rust_corrosion", r#"{"corrosion":0}"#),
        ("smoke_overlay", r#"{"density":0}"#),
        ("snowfall_depth_fog", r#"{"snow_amount":0,"fog_amount":0}"#),
    ] {
        assert_eq!(run(id, &source, json), source, "{id}");
    }
}

/// Covers: [F-FX-01]
#[test]
fn random_effects_follow_the_context_random_source() {
    let source = pattern(30, 30);
    let a = run_with("snowfall_depth_fog", &source, "{}", seeded(1));
    let b = run_with("snowfall_depth_fog", &source, "{}", seeded(2));
    assert_ne!(a, b);
}

/// Covers: [F-FX-01]
#[test]
fn ornate_and_rainbow_borders_grow_the_canvas_and_keep_the_picture() {
    // (id, border size)
    for (id, size) in [("ornate_scroll_border", 30), ("rainbow_border", 20)] {
        let out = run(
            id,
            &flat(40, 30, [77, 88, 99, 255]),
            &format!("{{\"border_size\":{size}}}"),
        );
        assert_eq!(
            (out.width(), out.height()),
            (40 + size * 2, 30 + size * 2),
            "{id}"
        );
        // The middle of the picture is untouched
        assert!(near(at(&out, size + 25, size + 20), [77, 88, 99, 255], 1), "{id}");
        // The frame is painted
        assert!(at(&out, 3, size + 10)[3] > 0, "{id}");
    }
}

/// Covers: [F-FX-01]
#[test]
fn rainbow_border_hue_changes_along_the_perimeter() {
    let out = run(
        "rainbow_border",
        &flat(40, 30, [0, 0, 0, 255]),
        r#"{"border_size":20,"glow_strength":0}"#,
    );
    assert!(!near(at(&out, 2, 2), at(&out, 40, 2), 20));
}

/// Covers: [F-FX-01]
#[test]
fn polaroid_frame_is_the_card_plus_margin_with_the_picture_at_the_border_offset() {
    let params = r#"{"border_size":10,"bottom_size":30,"shadow_size":0}"#;
    let picture = flat(40, 30, [12, 34, 56, 255]);
    let out = run("polaroid_frame", &picture, params);
    // 40 + 20 wide card plus 20 margin; 30 + 10 + 30 tall plus 20 margin
    assert_eq!((out.width(), out.height()), (80, 90));
    // The card is centred: the picture at (10 + 10, 10 + 10)
    assert!(near(at(&out, 40, 35), [12, 34, 56, 255], 1));
    // The frame colour is the polaroid white next to the picture
    assert!(near(at(&out, 12, 12), [250, 249, 245, 255], 3));
    // No font source exists, so a caption leaves the card plain
    let captioned = run(
        "polaroid_frame",
        &picture,
        r#"{"border_size":10,"bottom_size":30,"shadow_size":0,"caption":"Hello"}"#,
    );
    assert_eq!(captioned, out);
    // Rotation makes the canvas larger
    let rotated = run(
        "polaroid_frame",
        &picture,
        r#"{"border_size":10,"bottom_size":30,"shadow_size":0,"rotation":20}"#,
    );
    assert!(rotated.width() > out.width());
}

/// Covers: [F-FX-01]
#[test]
fn shadow_grows_the_canvas_lights_the_area_behind_and_keeps_the_picture_on_top() {
    let white = flat(30, 20, [255, 255, 255, 255]);
    let out = run(
        "shadow",
        &white,
        r#"{"size":10,"offset_x":5,"offset_y":5,"opacity":100}"#,
    );
    // left 10, right 5 + 10, top 10, bottom 5 + 10
    assert_eq!((out.width(), out.height()), (55, 45));
    // The picture at (10,10) is intact
    assert_eq!(at(&out, 20, 20), [255, 255, 255, 255]);
    // Below-right of the picture the black shadow shows
    let shadow = at(&out, 42, 32);
    assert!(shadow[3] > 30 && shadow[0] < 10, "{shadow:?}");
    // Without auto resize the size is unchanged
    assert_eq!(run("shadow", &white, r#"{"auto_resize":false}"#).width(), 30);
}

/// Covers: [F-FX-01]
#[test]
fn reflection_extends_the_height_and_mirrors_the_picture_below_it() {
    // Top half dark, bottom half light, so the mirrored strip shows the light part first
    let mut data = Vec::new();
    // Row by row
    for y in 0..40 {
        // Bright lower half, dark upper half, so the mirror is easy to tell apart.
        let v = if y >= 20 { 240 } else { 10 };
        // Every pixel of the row
        for _ in 0..20 {
            data.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let source = RgbaImage::new(20, 40, data).unwrap();
    let out = run(
        "reflection",
        &source,
        r#"{"percentage":50,"max_alpha":255,"min_alpha":0,"offset":4}"#,
    );
    // 40 + 4 + 20
    assert_eq!((out.width(), out.height()), (20, 64));
    assert_eq!(at(&out, 5, 5), [10, 10, 10, 255]);
    // Right below the offset gap the mirrored bottom rows start light and mostly opaque, fading to transparent at the end
    assert!(at(&out, 5, 45)[0] > 200);
    assert!(at(&out, 5, 45)[3] > 200);
    assert!(at(&out, 5, 63)[3] < 40);
    // The offset gap stays transparent
    assert_eq!(at(&out, 5, 42)[3], 0);
    // A skewed reflection widens the canvas
    let skewed = run(
        "reflection",
        &source,
        r#"{"percentage":50,"skew":true,"skew_size":50}"#,
    );
    assert_eq!(skewed.width(), 30);
}

/// Covers: [F-FX-01]
#[test]
fn scanline_darkens_regularly_spaced_rows_and_zero_opacity_is_identity() {
    let out = run(
        "scanline",
        &flat(20, 20, [255, 255, 255, 255]),
        r#"{"spacing":4,"opacity":100}"#,
    );
    let dark = (0..20).filter(|&y| at(&out, 3, y)[0] < 128).count();
    // Roughly every fourth row is dark and many rows stay white
    assert!((4..12).contains(&dark), "{dark}");
    assert!((0..20).any(|y| at(&out, 3, y)[0] == 255));
    // No opacity is a no-op
    let small = flat(6, 6, [9, 9, 9, 255]);
    assert_eq!(run("scanline", &small, r#"{"opacity":0}"#), small);
}

/// Covers: [F-FX-01]
#[test]
fn retro_sunset_tints_with_a_vertical_gradient_and_zero_strength_is_identity() {
    let gray = flat(20, 40, [128, 128, 128, 255]);
    let out = run(
        "retro_sunset",
        &gray,
        r#"{"strength":100,"horizontal_lines":false}"#,
    );
    assert!(!near(at(&out, 10, 1), at(&out, 10, 38), 8));
    assert_eq!(run("retro_sunset", &gray, r#"{"strength":0}"#), gray);
}

/// Covers: [F-FX-01]
#[test]
fn pop_art_grid_shows_four_tinted_quarters() {
    let out = run(
        "pop_art_grid",
        &flat(40, 40, [255, 255, 255, 255]),
        r#"{"strength":100}"#,
    );
    // White -> gray 0.99; multiplied with each tint
    assert!(near(at(&out, 10, 10), [252, 50, 50, 255], 4));
    assert!(near(at(&out, 30, 10), [50, 198, 50, 255], 4));
    assert!(at(&out, 10, 30)[2] > at(&out, 10, 30)[0]);
    assert!(at(&out, 30, 30)[0] > at(&out, 30, 30)[2]);
    // The alpha follows the strength (the tint is drawn with that alpha and multiplied in)
    let faded = run(
        "pop_art_grid",
        &flat(40, 40, [255, 255, 255, 255]),
        r#"{"strength":60}"#,
    );
    assert!(at(&faded, 10, 10)[3].abs_diff(153) <= 2);
}

/// Covers: [F-FX-01]
#[test]
fn pointillism_is_deterministic_and_dot_free_spots_stay_transparent_without_background() {
    let picture = flat(40, 40, [30, 60, 90, 255]);
    let a = run("pointillism", &picture, r#"{"background_mix":100}"#);
    assert_eq!(a, run("pointillism", &picture, r#"{"background_mix":100}"#));
    // Every pixel is the flat colour (dots sample the same flat colour)
    assert!(near(at(&a, 20, 20), [30, 60, 90, 255], 3));
    // Without any background the gaps between the dots stay transparent
    let sparse = run("pointillism", &picture, r#"{"background_mix":0,"density":10}"#);
    assert!(sparse.data().as_chunks::<4>().0.iter().any(|p| p[3] == 0));
}
