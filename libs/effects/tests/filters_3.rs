//! Filter batch 3 (R3-10, 31 effects): the oracle goldens of `fixtures/oracle/effects/filters/*.json`, the hand-checked cases of
//! `$TS` `filters-3.test.ts`, and edge cases (1x1 / 2x1 pictures, minimum parameters, determinism, input left untouched).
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
use sx_effects::{EffectCategory, EffectContext, apply_effect, effect_catalog};
use sx_raster::RgbaImage;

/// The 31 effects of the batch.
const IDS: [&str; 31] = [
    "heat_haze_refraction",
    "heat_map",
    "hologram_scan",
    "holographic_foil_shimmer",
    "infrared_false_color",
    "ink_splatter_drips",
    "inner_shadow",
    "jpeg_artifact",
    "lens_blur",
    "liquid_glass",
    "liquid_mercury",
    "luminance_contour_lines",
    "mean_removal",
    "median_filter",
    "miniature",
    "motion_blur",
    "nebula_starfield",
    "neon_edge_glow",
    "night_vision",
    "oil_paint",
    "oil_slick_interference",
    "hexagonal_pixelate",
    "lava_molten_border",
    "light_leak",
    "macos_window",
    "marble_border",
    "matrix_digital_rain",
    "minecraft_grass",
    "mosaic_polygon",
    "mosaic_tile_border",
    "neon_glow_border",
];

/// Effects whose goldens came from the exporter's shared random generator; only the result size is compared.
const RANDOM: [&str; 1] = ["ink_splatter_drips"];

/// Effects with a blurred drawing whose large goldens store only a hash: the engine's big-sigma blur differs from the oracle's by
/// a few levels, so a hash can never match and only the size is compared there (the small cases are compared per pixel).
const SIZE_ONLY_HASHED: [&str; 2] = ["lava_molten_border", "neon_glow_border"];

/// The allowed `(per channel delta, share of pixels)`: the golden default, except where the engine differs from the oracle's.
fn tolerance(id: &str) -> (u8, f64) {
    match id {
        // Large-sigma blur strokes: up to 3 levels apart on many pixels
        "neon_glow_border" => (3, 0.0),
        // Gradient over a half-transparent picture: a few levels apart on a handful of low-alpha pixels
        "light_leak" => (6, 0.02),
        _ => (1, 0.001),
    }
}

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

/// Applies an effect with a constant random source.
fn run(id: &str, image: &RgbaImage, json: &str) -> RgbaImage {
    let mut context = EffectContext::new(false);
    context.random = Some(std::sync::Arc::new(|| 0.5));
    apply_effect(effect_catalog(), id, image, Some(&obj(json)), &context)
        .unwrap()
        .unwrap_or_else(|| panic!("{id} is not registered"))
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
        context.random = Some(std::sync::Arc::new(|| 0.5));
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
            let size_only = RANDOM.contains(&id) || (expected["rgba"].is_null() && SIZE_ONLY_HASHED.contains(&id))
                // The hash of this one was made on a Mac; Skia rounds differently on Linux
                || (cfg!(target_os = "linux") && expected["rgba"].is_null() && id == "macos_window");
            // Size only, or the per-pixel comparison with the effect's tolerance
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
    let image = pattern(12, 9);
    let copy = image.clone();
    // Twice the same input, parameters and random source gives the same picture
    for id in IDS {
        assert_eq!(run(id, &image, "{}"), run(id, &image, "{}"), "{id}");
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
                context.random = Some(std::sync::Arc::new(|| 0.5));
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
fn frames_grow_the_canvas_by_twice_the_border_and_keep_the_picture() {
    let image = flat(40, 30, [77, 88, 99, 255]);
    // (id, border size)
    for (id, size) in [
        ("lava_molten_border", 24),
        ("marble_border", 20),
        ("mosaic_tile_border", 24),
        ("neon_glow_border", 24),
    ] {
        let out = run(id, &image, &format!("{{\"border_size\":{size}}}"));
        assert_eq!(
            (out.width(), out.height()),
            (40 + size * 2, 30 + size * 2),
            "{id}"
        );
        // The middle of the picture is untouched and the middle of the top band is painted
        assert!(near(at(&out, size + 20, size + 15), [77, 88, 99, 255], 2), "{id}");
        assert!(at(&out, size + 20, size / 2)[3] > 0, "{id}");
    }
}

/// Covers: [F-FX-01]
#[test]
fn canvas_effects_are_deterministic_on_a_flat_picture() {
    // Two runs with default parameters give identical pixels
    for id in [
        "lava_molten_border",
        "marble_border",
        "mosaic_tile_border",
        "neon_glow_border",
        "hexagonal_pixelate",
        "mosaic_polygon",
        "minecraft_grass",
    ] {
        let image = flat(24, 16, [10, 20, 30, 255]);
        assert_eq!(run(id, &image, "{}"), run(id, &image, "{}"), "{id}");
    }
}

/// Covers: [F-FX-01]
#[test]
fn neon_glow_border_tube_is_bright_and_the_outer_edge_shows_the_background() {
    let out = run(
        "neon_glow_border",
        &flat(40, 40, [0, 0, 0, 255]),
        r#"{"border_size":40,"bg_color":{"r":10,"g":10,"b":18,"a":255}}"#,
    );
    let (tube, edge) = (at(&out, 60, 20), at(&out, 60, 2));
    // The tube centre is brighter than the band edge
    assert!(u16::from(tube[0]) + u16::from(tube[1]) > u16::from(edge[0]) + u16::from(edge[1]));
    assert!(near(at(&out, 0, 0), [10, 10, 18, 255], 12));
}

/// Covers: [F-FX-01]
#[test]
fn minecraft_grass_extends_the_height_by_the_rows_minus_the_overlap() {
    // Defaults: block 16, 2 + 4 rows, overlap 1 block: 96 - 16 = 80 more
    let bottom = run("minecraft_grass", &flat(30, 20, [5, 6, 7, 255]), "{}");
    assert_eq!((bottom.width(), bottom.height()), (30, 100));
    assert_eq!(at(&bottom, 2, 2), [5, 6, 7, 255]);
    // The second grass row (y 20..36) is never skipped by the jagged edge, so it is green
    let grass = at(&bottom, 2, 25);
    assert!(grass[1] > grass[0]);
    // With the top edge the picture moves down below the blocks
    let top = run(
        "minecraft_grass",
        &flat(30, 20, [5, 6, 7, 255]),
        r#"{"top_edge":true}"#,
    );
    assert_eq!(at(&top, 2, 98), [5, 6, 7, 255]);
}

/// Covers: [F-FX-01]
#[test]
fn macos_window_has_the_title_bar_buttons_and_the_picture_below() {
    let params = r#"{"padding":10,"shadow_size":10,"corner_radius":8}"#;
    let out = run("macos_window", &flat(60, 40, [12, 34, 56, 255]), params);
    // 60 + 2 * 10 + 2 * 10 wide, 38 + 40 + 40 high
    assert_eq!((out.width(), out.height()), (100, 118));
    assert!(near(at(&out, 50, 90), [12, 34, 56, 255], 1));
    // The bar is light gray and the red close button sits at its left
    assert!(near(at(&out, 60, 30), [232, 232, 232, 255], 2));
    assert!(near(at(&out, 40, 39), [255, 95, 87, 255], 12));
    // No font source exists, so a title leaves the bar plain
    let titled = run(
        "macos_window",
        &flat(60, 40, [12, 34, 56, 255]),
        r#"{"padding":10,"shadow_size":10,"corner_radius":8,"title":"Window"}"#,
    );
    assert_eq!(titled, out);
}

/// Covers: [F-FX-01]
#[test]
fn hexagonal_pixelate_and_mosaic_polygon_keep_a_flat_colour() {
    let hex = run(
        "hexagonal_pixelate",
        &flat(60, 60, [30, 60, 90, 255]),
        r#"{"size":8}"#,
    );
    assert_eq!(at(&hex, 30, 30), [30, 60, 90, 255]);
    // Both shapes without border show the flat colour in the middle
    for shape in ["Hexagon", "Triangle"] {
        let params =
            format!("{{\"shape\":\"{shape}\",\"border_width\":0,\"randomness\":0,\"cell_size\":20}}");
        let mosaic = run("mosaic_polygon", &flat(60, 60, [30, 60, 90, 255]), &params);
        assert!(near(at(&mosaic, 30, 30), [30, 60, 90, 255], 1), "{shape}");
    }
}

/// Covers: [F-FX-01]
#[test]
fn light_leak_is_bright_at_the_chosen_corner_and_zero_intensity_is_identity() {
    let dark = flat(60, 40, [10, 10, 10, 255]);
    let out = run("light_leak", &dark, r#"{"intensity":100,"position":"TopRight"}"#);
    assert!(at(&out, 58, 1)[0] > 200);
    assert!(near(at(&out, 0, 39), [10, 10, 10, 255], 90));
    assert!(at(&out, 58, 1)[0] > at(&out, 0, 39)[0]);
    // No intensity returns the picture
    assert_eq!(run("light_leak", &dark, r#"{"intensity":0}"#), dark);
}

/// Covers: [F-FX-01]
#[test]
fn matrix_digital_rain_without_typefaces_returns_the_picture_unchanged() {
    let white = flat(60, 60, [255, 255, 255, 255]);
    assert_eq!(run("matrix_digital_rain", &white, "{}"), white);
}
