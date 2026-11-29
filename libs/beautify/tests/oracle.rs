//! Oracle replay: beautifier math, parsers, smart padding, tile scaling and thumbnail rules against `$TS` results
//! (`fixtures/oracle/beautify`, produced by `generator/oracle-export-beautify.test.ts`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::Value;
use sx_beautify::{
    BeautifyOptions, TILE_BOX, ThumbnailSettings, TileBox, calculate_output_padding, canvas_shadow_color,
    detect_smart_padding_insets, fit_within, parse_aspect_ratio, parse_background_color,
    parse_background_type, plan_beautify, scale_to_fit, should_create_thumbnail, thumbnail_file_name,
    thumbnail_size,
};
use sx_color::Rgba;
use sx_raster::RgbaImage;

const PARSERS: &str = include_str!("../../../fixtures/oracle/beautify/parsers.json");
const PADDING: &str = include_str!("../../../fixtures/oracle/beautify/output-padding.json");
const LAYOUTS: &str = include_str!("../../../fixtures/oracle/beautify/layouts.json");
const TILES: &str = include_str!("../../../fixtures/oracle/beautify/tiles.json");
const THUMBS: &str = include_str!("../../../fixtures/oracle/beautify/thumbnails.json");

/// Decodes a lowercase hex string.
fn unhex(text: &str) -> Vec<u8> {
    // Two digits per byte
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap())
        .collect()
}

/// Builds a picture from a `{width,height,data}` object.
fn image(v: &Value) -> RgbaImage {
    RgbaImage::new(
        v["width"].as_u64().unwrap() as u32,
        v["height"].as_u64().unwrap() as u32,
        unhex(v["data"].as_str().unwrap()),
    )
    .unwrap()
}

/// A number cell.
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

/// An `{r,g,b,a}` object.
fn rgba(v: &Value) -> Rgba {
    Rgba {
        r: v["r"].as_u64().unwrap() as u8,
        g: v["g"].as_u64().unwrap() as u8,
        b: v["b"].as_u64().unwrap() as u8,
        a: v["a"].as_u64().unwrap() as u8,
    }
}

/// Covers: [F-BEA-01]
#[test]
fn option_parsers_match_the_ts_results() {
    let doc: Value = serde_json::from_str(PARSERS).unwrap();
    let fallback = Rgba {
        r: 1,
        g: 2,
        b: 3,
        a: 4,
    };
    // Colours
    for row in doc["colors"].as_array().unwrap() {
        assert_eq!(
            parse_background_color(row[0].as_str().unwrap(), fallback),
            rgba(&row[1]),
            "color {row}"
        );
    }
    // Aspect ratios (null = Auto)
    for row in doc["ratios"].as_array().unwrap() {
        let want = row[1].as_f64();
        let got = parse_aspect_ratio(row[0].as_str().unwrap());
        assert_eq!(got.is_some(), want.is_some(), "ratio {row}");
        // Same quotient, compared exactly because both sides divide two doubles
        if let (Some(a), Some(b)) = (got, want) {
            assert!((a - b).abs() < 1e-12, "ratio {row}");
        }
    }
    // Background types, by their serialised name
    for row in doc["types"].as_array().unwrap() {
        let got = format!("{:?}", parse_background_type(row[0].as_str().unwrap()));
        assert_eq!(got, row[1].as_str().unwrap(), "type {row}");
    }
    // Canvas shadow colours
    for row in doc["shadows"].as_array().unwrap() {
        assert_eq!(
            canvas_shadow_color(row[0].as_str().unwrap()),
            rgba(&row[1]),
            "shadow {row}"
        );
    }
}

/// Covers: [F-BEA-01]
#[test]
fn output_padding_matches_the_ts_results() {
    let doc: Value = serde_json::from_str(PADDING).unwrap();
    let rows = doc["rows"].as_array().unwrap();
    // Every base x viewport x ratio row
    // One row per input set
    for row in rows {
        let t = calculate_output_padding(num(&row[0]), num(&row[1]), num(&row[2]), row[3].as_f64());
        // The four edges against their expected values
        for (got, want) in [
            (t.left, &row[4]),
            (t.top, &row[5]),
            (t.right, &row[6]),
            (t.bottom, &row[7]),
        ] {
            assert!((got - num(want)).abs() < 1e-9, "row {row}: {got}");
        }
    }
    assert_eq!(rows.len(), 3 * 8 * 7);
}

/// Covers: [F-BEA-01]
#[test]
fn smart_padding_and_layouts_match_the_ts_results() {
    let doc: Value = serde_json::from_str(LAYOUTS).unwrap();
    let images: Vec<RgbaImage> = doc["images"].as_array().unwrap().iter().map(image).collect();
    // Smart padding insets per picture
    for row in doc["insets"].as_array().unwrap() {
        let ins = detect_smart_padding_insets(&images[row[0].as_u64().unwrap() as usize]);
        let got = [ins.left, ins.top, ins.right, ins.bottom].map(f64::from);
        let want = [&row[1], &row[2], &row[3], &row[4]].map(num);
        assert_eq!(got, want, "insets {row}");
    }
    let plans = doc["plans"].as_array().unwrap();
    // Layouts per option set
    for row in plans {
        let options = BeautifyOptions {
            smart_padding: num(&row[1]) == 1.0,
            output_ratio: row[2].as_str().unwrap().to_owned(),
            margin: num(&row[3]),
            padding: num(&row[4]),
            rounded_corner: num(&row[5]),
            ..BeautifyOptions::default()
        };
        let layout = plan_beautify(&images[row[0].as_u64().unwrap() as usize], &options);
        let got = [
            f64::from(layout.width),
            f64::from(layout.height),
            layout.canvas_padding.left,
            layout.canvas_padding.top,
            layout.canvas_padding.right,
            layout.canvas_padding.bottom,
            f64::from(layout.viewport.0),
            f64::from(layout.viewport.1),
            f64::from(layout.viewport.2),
            f64::from(layout.viewport.3),
            layout.card_width,
            layout.card_height,
            layout.corner_radius,
        ];
        // Columns 6.. of the row hold the expected numbers in the same order
        for (i, g) in got.iter().enumerate() {
            assert!((g - num(&row[6 + i])).abs() < 1e-9, "plan {row} column {i}: {g}");
        }
    }
    assert_eq!(plans.len(), 20 * 32);
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn tile_sizes_and_downscales_match_the_ts_results() {
    let doc: Value = serde_json::from_str(TILES).unwrap();
    // Fit sizes against the standard box
    for row in doc["fits"].as_array().unwrap() {
        let got = fit_within(num(&row[0]) as u32, num(&row[1]) as u32, TILE_BOX);
        assert_eq!(
            [got.0, got.1],
            [num(&row[2]) as u32, num(&row[3]) as u32],
            "fit {row}"
        );
    }
    let scaled = doc["scaled"].as_array().unwrap();
    // Area-average downscales, pixel by pixel (the same algorithm on both sides)
    for case in scaled {
        let src = image(&case["src"]);
        let box_ = TileBox {
            width: num(&case["box"][0]) as u32,
            height: num(&case["box"][1]) as u32,
        };
        let out = scale_to_fit(&src, box_);
        assert_eq!(
            [out.width(), out.height()],
            [num(&case["width"]) as u32, num(&case["height"]) as u32]
        );
        let want = unhex(case["data"].as_str().unwrap());
        let worst = out
            .data()
            .iter()
            .zip(&want)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        // One level of rounding slack at most
        assert!(worst <= 1, "downscale differs by {worst}: {case}");
    }
    assert_eq!(scaled.len(), 12);
}

/// Covers: [F-PIPE-30]
#[test]
fn thumbnail_rules_match_the_ts_results() {
    let doc: Value = serde_json::from_str(THUMBS).unwrap();
    let rows = doc["rows"].as_array().unwrap();
    // Size rule and the decision per row
    for row in rows {
        let s = ThumbnailSettings {
            width: num(&row[0]) as i32,
            height: num(&row[1]) as i32,
            name: "_t".to_owned(),
            check_size: num(&row[2]) == 1.0,
        };
        let (w, h) = (num(&row[3]) as u32, num(&row[4]) as u32);
        let should = should_create_thumbnail(&s, w, h);
        assert_eq!(should, num(&row[5]) == 1.0, "row {row}");
        // A size is only recorded when a thumbnail is made
        if let Some(size) = row[6].as_array() {
            assert_eq!(
                thumbnail_size(&s, w, h),
                (num(&size[0]) as u32, num(&size[1]) as u32),
                "row {row}"
            );
        }
    }
    assert_eq!(rows.len(), 7 * 2 * 7);
    // File names with and without a suffix
    for row in doc["names"].as_array().unwrap() {
        for (suffix, want) in [("_thumb", &row[1]), ("", &row[2])] {
            let s = ThumbnailSettings {
                width: 1,
                height: 1,
                name: suffix.to_owned(),
                check_size: false,
            };
            assert_eq!(
                thumbnail_file_name(row[0].as_str().unwrap(), &s),
                want.as_str().unwrap()
            );
        }
    }
}
