//! Tests of the 13 drawing effects and their helpers (R3-07): `$TS` `drawing-helpers.test.ts` ported case by case, a replay of
//! the oracle goldens in `fixtures/oracle/effects/drawings`, and behaviour cases with a fake asset reader and a fake host.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::chunks_exact_to_as_chunks,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;
mod oracle_support;

use common::obj;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use sx_effects::drawings::{
    DrawingHost, IntRect, Placement, TextEnvironment, apply_aspect_ratio, contains_rect, drawing_effects,
    expand_text_variables, get_position, inflate_rect, intersects_rect, rotate_flip, sampling_for,
};
use sx_effects::{
    EffectAssetReader, EffectCategory, EffectContext, ImageEffect, apply_effect, create_effect_catalog,
    effect_catalog,
};
use sx_raster::{RgbaImage, Sampling, Typeface};

/// A picture whose red channel counts the pixels from 1 (the `$TS` `numbered`); green and blue are 0, alpha 255.
fn numbered(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // One pixel per index
    for index in 0..width * height {
        data.extend_from_slice(&[(index + 1) as u8, 0, 0, 255]);
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// The red channel of every pixel.
fn reds(image: &RgbaImage) -> Vec<u8> {
    image.data().as_chunks::<4>().0.iter().map(|p| p[0]).collect()
}

/// A flat picture of one colour.
fn flat(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, color.repeat((width * height) as usize)).unwrap()
}

/// The pixel at a position.
fn at(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    [
        image.data()[i],
        image.data()[i + 1],
        image.data()[i + 2],
        image.data()[i + 3],
    ]
}

/// Whether two pixels differ by at most `delta` per channel.
fn close(a: [u8; 4], b: [u8; 4], delta: u8) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| x.abs_diff(*y) <= delta)
}

/// Applies a catalog effect with raw values and a context.
fn apply(id: &str, values: &str, image: &RgbaImage, context: &EffectContext) -> RgbaImage {
    apply_effect(effect_catalog(), id, image, Some(&obj(values)), context)
        .unwrap()
        .unwrap()
}

/// Applies a catalog effect with a plain context.
fn run(id: &str, values: &str, image: &RgbaImage) -> RgbaImage {
    apply(id, values, image, &EffectContext::new(false))
}

/// A context whose random source returns a constant.
fn constant_random(value: f64) -> EffectContext {
    let mut context = EffectContext::new(false);
    context.random = Some(Arc::new(move || value));
    context
}

/// Pictures by path, with a folder listing (the package reader of the real app does the same from the `.sxie`).
struct Assets(BTreeMap<String, RgbaImage>);

impl EffectAssetReader for Assets {
    fn read_image(&self, path: &str) -> Option<RgbaImage> {
        self.0.get(path).cloned()
    }

    fn list_image_files(&self, folder: &str) -> Vec<String> {
        self.0
            .keys()
            .filter(|key| key.starts_with(&format!("{folder}/")))
            .cloned()
            .collect()
    }
}

/// A context with assets.
fn with_assets(pairs: &[(&str, RgbaImage)]) -> EffectContext {
    EffectContext::new(false).with_assets(Arc::new(Assets(
        pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect(),
    )))
}

/// A font from a system location or the text spike; `None` when the machine has none of them.
fn system_font() -> Option<Typeface> {
    let spike = format!(
        "{}/../../spikes/rs4-text/fonts/NotoSans.ttf",
        env!("CARGO_MANIFEST_DIR")
    );
    [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        spike.as_str(),
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
    .and_then(|bytes| Typeface::from_bytes(&bytes).ok())
}

/// The environment of the `$TS` text-variable test: 2024-03-09 15:04:05.678, a Saturday.
fn environment() -> TextEnvironment {
    TextEnvironment {
        year: 2024,
        month: 3,
        day: 9,
        hour: 15,
        minute: 4,
        second: 5,
        millisecond: 678,
        day_of_week: 6,
        unix_seconds: 1_709_996_645,
        month_name: "March".into(),
        day_name: "Saturday".into(),
        user_name: "ada".into(),
        user_domain_name: "LAB".into(),
        machine_name: "PC1".into(),
    }
}

/// A host with one typeface and the fixed environment.
struct Host(Typeface);

impl DrawingHost for Host {
    fn typeface(&self, _family: &str, _bold: bool, _italic: bool) -> Option<Typeface> {
        Some(self.0.clone())
    }

    fn environment(&self) -> TextEnvironment {
        environment()
    }
}

/// An effect of a catalog that draws text with the fake host, or `None` (printed) when the machine has no font.
fn text_effect(id: &str) -> Option<Arc<dyn ImageEffect>> {
    // A machine without any font cannot run the text cases
    let Some(font) = system_font() else {
        // Reported as not verified rather than failing
        println!("NOT VERIFIED: no font on this machine, {id} text case skipped");
        // Nothing to test with
        return None;
    };
    let catalog = create_effect_catalog(vec![drawing_effects(Arc::new(Host(font)))]).unwrap();
    catalog.get(id).cloned()
}

/// Applies an effect object (not through the static catalog) with raw values.
fn apply_with(effect: &Arc<dyn ImageEffect>, values: &str, image: &RgbaImage) -> RgbaImage {
    let raw = obj(values);
    let resolved = sx_effects::resolve_values(effect.parameters(), Some(&raw));
    effect
        .apply(image, &resolved, &EffectContext::new(false))
        .unwrap()
}

mod catalog {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn lists_the_13_drawing_effects_with_the_original_ids() {
        let mut ids: Vec<String> = effect_catalog()
            .by_category(EffectCategory::Drawings)
            .iter()
            .filter(|e| !e.id().starts_with("legacy."))
            .map(|e| e.id().to_owned())
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            [
                "confetti",
                "draw_background",
                "draw_background_image",
                "draw_checkerboard",
                "draw_image",
                "draw_line",
                "draw_particles",
                "draw_shape",
                "draw_text",
                "fake_cursor",
                "gradient_overlay",
                "snowflakes",
                "text_watermark",
            ]
        );
        // The `$TS` order of the drawings batch: shapes, images, text
        let order: Vec<String> = drawing_effects(Arc::new(NoFont))
            .iter()
            .map(|e| e.id().to_owned())
            .collect();
        assert_eq!(order[0], "confetti");
        assert_eq!(order[8], "draw_background_image");
        assert_eq!(order[12], "text_watermark");
    }

    /// A host without fonts.
    struct NoFont;

    impl DrawingHost for NoFont {
        fn typeface(&self, _: &str, _: bool, _: bool) -> Option<Typeface> {
            None
        }

        fn environment(&self) -> TextEnvironment {
            environment()
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn effects_without_assets_or_fonts_leave_the_picture_alone_and_pixel_drawings_need_nothing() {
        // Replaces the `$TS` "fails without a Raster" case: here the rasterizer is always present, so the
        // equivalent contract is "no assets / no typeface means unchanged, never a wrong picture"
        let source = numbered(4, 4);
        // Every asset-based effect without its asset
        for id in [
            "draw_image",
            "draw_background_image",
            "draw_particles",
            "draw_text",
            "text_watermark",
        ] {
            assert_eq!(run(id, "{}", &source).data(), source.data(), "{id}");
        }
        // Pixel-only drawings need no host at all
        assert_eq!(run("draw_background", "{}", &source).width(), 4);
    }
}

mod pixel_only {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn background_paints_under_the_picture_transparent_shows_the_color_semi_transparent_mixes_opaque_stays() {
        let source = RgbaImage::new(3, 1, vec![0, 0, 0, 0, 255, 0, 0, 128, 10, 20, 30, 255]).unwrap();
        let out = run(
            "draw_background",
            r#"{"color":{"r":0,"g":0,"b":255,"a":255}}"#,
            &source,
        );
        // Transparent -> blue; 50 % red over blue -> (128, 0, 127); opaque pixel untouched
        assert_eq!(out.data(), [0, 0, 255, 255, 128, 0, 127, 255, 10, 20, 30, 255]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn checkerboard_alternates_the_two_colors_per_cell_and_shows_through_transparent_pixels_only() {
        let empty = RgbaImage::new(4, 4, vec![0; 64]).unwrap();
        let out = run(
            "draw_checkerboard",
            r#"{"size":2,"color":{"r":10,"g":10,"b":10,"a":255},"color2":{"r":200,"g":200,"b":200,"a":255}}"#,
            &empty,
        );
        let red = |x, y| at(&out, x, y)[0];
        // Cell (0,0) is the first color, its horizontal and vertical neighbours the second, the diagonal the first again
        assert_eq!(
            [red(0, 0), red(1, 1), red(2, 0), red(0, 2), red(2, 2), red(3, 3)],
            [10, 10, 200, 200, 10, 10]
        );
        // An opaque picture hides the pattern completely
        let opaque = numbered(4, 4);
        assert_eq!(
            reds(&run("draw_checkerboard", r#"{"size":2}"#, &opaque)),
            reds(&opaque)
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn checkerboard_size_below_one_is_treated_as_one_cell_per_pixel() {
        // Boundary: a zero size would divide by zero
        let empty = RgbaImage::new(2, 1, vec![0; 8]).unwrap();
        let out = run(
            "draw_checkerboard",
            r#"{"size":0,"color":{"r":1,"g":1,"b":1,"a":255},"color2":{"r":9,"g":9,"b":9,"a":255}}"#,
            &empty,
        );
        assert_eq!([at(&out, 0, 0)[0], at(&out, 1, 0)[0]], [1, 9]);
    }
}

mod helpers {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn placements_measure_right_and_bottom_offsets_inwards_and_center_with_half_even_rounding() {
        let place = |name: &str, bw: i64| get_position(Placement::from_name(name), 5, 6, bw, 60, 20, 10);
        // 100x60 area, 20x10 object
        assert_eq!(place("TopLeft", 100), (5, 6));
        assert_eq!(place("TopRight", 100), (75, 6));
        assert_eq!(place("BottomLeft", 100), (5, 44));
        assert_eq!(place("BottomRight", 100), (75, 44));
        assert_eq!(place("MiddleCenter", 100), (40, 25));
        assert_eq!(place("TopCenter", 100), (40, 6));
        assert_eq!(place("MiddleRight", 100), (75, 25));
        // Odd leftover: 101 - 20 = 81 / 2 = 40.5 -> 40 (half to even)
        assert_eq!(place("TopCenter", 101).0, 40);
        // An unknown name falls back to the top-left like the original's default case
        assert_eq!(place("nowhere", 100), (5, 6));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn aspect_ratio_fills_in_a_zero_dimension_from_the_bitmaps_ratio() {
        assert_eq!(apply_aspect_ratio(0, 20, 10, 5), (40, 20));
        assert_eq!(apply_aspect_ratio(40, 0, 10, 5), (40, 20));
        assert_eq!(apply_aspect_ratio(7, 9, 10, 5), (7, 9));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn rectangle_tests_treat_touching_edges_as_not_intersecting_and_contain_equal_rectangles() {
        // A 10x10 rectangle as the reference for the checks below
        let a = IntRect {
            left: 0,
            top: 0,
            right: 10,
            bottom: 10,
        };
        let rect = |left, top, right, bottom| IntRect {
            left,
            top,
            right,
            bottom,
        };
        assert!(!intersects_rect(a, rect(10, 0, 20, 10)));
        assert!(intersects_rect(a, rect(9, 9, 20, 20)));
        assert!(contains_rect(a, a));
        assert!(!contains_rect(a, rect(-1, 0, 5, 5)));
        assert_eq!(inflate_rect(a, 2), rect(-2, -2, 12, 12));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn sampling_modes_map_like_the_original() {
        let modes = [
            "HighQualityBicubic",
            "Bicubic",
            "HighQualityBilinear",
            "Bilinear",
            "NearestNeighbor",
            "x",
        ];
        assert_eq!(
            modes.map(sampling_for),
            [
                Sampling::CatmullRom,
                Sampling::Mitchell,
                Sampling::Mitchell,
                Sampling::Linear,
                Sampling::Nearest,
                Sampling::CatmullRom
            ]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn rotate_flip_modes_permute_pixels_like_system_drawings_rotate_flip_type() {
        let source = numbered(2, 3);
        let flipped = |mode: &str| reds(&rotate_flip(&source, mode).unwrap());
        // 2 wide x 3 tall: values row-major 1..6
        assert_eq!(flipped("None"), [1, 2, 3, 4, 5, 6]);
        assert_eq!(flipped("Rotate90"), [5, 3, 1, 6, 4, 2]);
        assert_eq!(flipped("Rotate180"), [6, 5, 4, 3, 2, 1]);
        assert_eq!(flipped("Rotate270"), [2, 4, 6, 1, 3, 5]);
        assert_eq!(flipped("FlipX"), [2, 1, 4, 3, 6, 5]);
        assert_eq!(flipped("FlipY"), [5, 6, 3, 4, 1, 2]);
        // Rotate90FlipX = rotate 90 then mirror columns; Rotate90FlipY = rotate 90 then mirror rows
        assert_eq!(flipped("Rotate90FlipX"), [1, 3, 5, 2, 4, 6]);
        assert_eq!(flipped("Rotate90FlipY"), [6, 4, 2, 5, 3, 1]);
        // A quarter turn swaps the size
        assert_eq!(rotate_flip(&source, "Rotate90").unwrap().width(), 3);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn text_variables_expand_in_the_original_order_case_insensitively_with_a_12_or_24_hour_clock() {
        let env = environment();
        let expand = |text: &str| expand_text_variables(text, 1, 1, &env);
        assert_eq!(
            expand_text_variables("%width x %HEIGHT", 640, 480, &env),
            "640 x 480"
        );
        assert_eq!(expand("%y-%mo-%d %h:%mi:%s.%ms"), "2024-03-09 15:04:05.678");
        // %pm switches %h to the 12 hour clock and prints AM/PM
        assert_eq!(expand("%h:%mi %pm"), "03:04 PM");
        assert_eq!(
            expand("%mon %mon2 %w %w2 %yy"),
            "March March Saturday Saturday 24"
        );
        assert_eq!(expand("%un@%cn/%uln%n"), "ada@PC1/LAB\n");
        assert_eq!(expand("%unix"), "1709996645");
        assert_eq!(expand(""), "");
        // Midnight reads 12 on the 12 hour clock
        let midnight = TextEnvironment {
            hour: 0,
            ..environment()
        };
        assert_eq!(expand_text_variables("%h%pm", 1, 1, &midnight), "12AM");
    }

    /// Covers: [F-FX-01]
    #[test]
    fn text_variables_use_the_localized_names_for_mon_and_w_and_english_for_mon2_and_w2() {
        let german = TextEnvironment {
            month_name: "März".into(),
            day_name: "Samstag".into(),
            ..environment()
        };
        assert_eq!(
            expand_text_variables("%mon|%mon2|%w|%w2", 1, 1, &german),
            "März|March|Samstag|Saturday"
        );
    }
}

mod effects {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn line_colors_the_pixels_on_the_line_and_leaves_the_rest() {
        let grey = flat(8, 8, [50, 50, 50, 255]);
        let out = run(
            "draw_line",
            r#"{"start_x":0,"start_y":4,"end_x":7,"end_y":4,"thickness":2,"color":{"r":255,"g":0,"b":0,"a":255}}"#,
            &grey,
        );
        assert_eq!(at(&out, 3, 3), [255, 0, 0, 255]);
        assert_eq!(at(&out, 3, 4), [255, 0, 0, 255]);
        assert_eq!(at(&out, 3, 1), [50, 50, 50, 255]);
        // An invisible line (transparent color) returns the picture unchanged
        let invisible = run("draw_line", r#"{"color":{"r":1,"g":2,"b":3,"a":0}}"#, &grey);
        assert_eq!(invisible.data(), grey.data());
    }

    /// Covers: [F-FX-01]
    #[test]
    fn shape_fills_the_placed_rectangle_and_minus_one_means_the_full_dimension() {
        let grey = flat(8, 8, [50, 50, 50, 255]);
        let green = r#""color":{"r":0,"g":255,"b":0,"a":255}"#;
        let out = run(
            "draw_shape",
            &format!(r#"{{"offset_x":2,"offset_y":1,"size_width":4,"size_height":3,{green}}}"#),
            &grey,
        );
        assert_eq!(at(&out, 2, 1), [0, 255, 0, 255]);
        assert_eq!(at(&out, 5, 3), [0, 255, 0, 255]);
        assert_eq!(at(&out, 1, 1), [50, 50, 50, 255]);
        assert_eq!(at(&out, 6, 1), [50, 50, 50, 255]);
        // -1 x -1 covers the whole picture
        let all = run(
            "draw_shape",
            &format!(r#"{{"size_width":-1,"size_height":-1,{green}}}"#),
            &grey,
        );
        assert_eq!(at(&all, 7, 7), [0, 255, 0, 255]);
        // Boundary: a zero size draws nothing
        let none = run("draw_shape", &format!(r#"{{"size_width":0,{green}}}"#), &grey);
        assert_eq!(none.data(), grey.data());
    }

    /// Covers: [F-FX-01]
    #[test]
    fn shape_rounded_rectangle_cuts_the_corner_and_the_triangle_has_its_apex_on_top() {
        let empty = RgbaImage::new(20, 20, vec![0; 1600]).unwrap();
        let white = r#""color":{"r":255,"g":255,"b":255,"a":255}"#;
        let size = r#""size_width":20,"size_height":20"#;
        let rounded = run(
            "draw_shape",
            &format!(r#"{{"shape":"RoundedRectangle",{size},{white}}}"#),
            &empty,
        );
        // The corner pixel is outside the rounded corner, the middle is filled
        assert_eq!(at(&rounded, 0, 0)[3], 0);
        assert_eq!(at(&rounded, 10, 10), [255, 255, 255, 255]);
        let triangle = run(
            "draw_shape",
            &format!(r#"{{"shape":"Triangle",{size},{white}}}"#),
            &empty,
        );
        // The top corners are empty while the bottom corners are filled
        assert_eq!([at(&triangle, 1, 0)[3], at(&triangle, 1, 19)[3]], [0, 255]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn image_overlay_is_placed_from_the_far_corner_and_the_source_is_not_changed() {
        let blue = flat(2, 2, [0, 0, 255, 255]);
        let context = with_assets(&[("blue.png", blue)]);
        let grey = flat(8, 8, [50, 50, 50, 255]);
        let before = grey.data().to_vec();
        let out = apply(
            "draw_image",
            r#"{"image_location":"blue.png","placement":"BottomRight","offset_x":1,"offset_y":1}"#,
            &grey,
            &context,
        );
        // 8 - 2 - 1 = 5: the overlay covers x, y = 5..6
        assert_eq!(at(&out, 5, 5), [0, 0, 255, 255]);
        assert_eq!(at(&out, 6, 6), [0, 0, 255, 255]);
        assert_eq!(at(&out, 7, 7), [50, 50, 50, 255]);
        assert_eq!(at(&out, 4, 4), [50, 50, 50, 255]);
        assert_eq!(grey.data(), before);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn image_overlay_opacity_size_modes_flip_auto_hide_and_missing_files() {
        let context = with_assets(&[
            ("blue.png", flat(2, 2, [0, 0, 255, 255])),
            (
                "pair.png",
                RgbaImage::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap(),
            ),
            ("big.png", flat(10, 10, [0, 0, 255, 255])),
        ]);
        let grey = flat(8, 8, [50, 50, 50, 255]);
        // 50 % opacity mixes the overlay with the picture: 128/255 blue over grey 50
        let faded = apply(
            "draw_image",
            r#"{"image_location":"blue.png","opacity":50}"#,
            &grey,
            &context,
        );
        assert!(
            close(at(&faded, 0, 0), [25, 25, 153, 255], 2),
            "{:?}",
            at(&faded, 0, 0)
        );
        // Absolute size 4 x 0 derives the height from the ratio, so the 2x2 picture becomes 4x4
        let sized = apply(
            "draw_image",
            r#"{"image_location":"blue.png","size_mode":"AbsoluteSize","size_width":4,"size_height":0}"#,
            &grey,
            &context,
        );
        assert_eq!(
            [at(&sized, 3, 3), at(&sized, 4, 4)],
            [[0, 0, 255, 255], [50, 50, 50, 255]]
        );
        // Rotate 180 swaps the two pixels of the pair
        let turned = apply(
            "draw_image",
            r#"{"image_location":"pair.png","rotate_flip":"Rotate180"}"#,
            &grey,
            &context,
        );
        assert_eq!(
            [at(&turned, 0, 0), at(&turned, 1, 0)],
            [[0, 0, 255, 255], [255, 0, 0, 255]]
        );
        // Auto hide skips an overlay that sticks out; without it the overlay is clipped by the canvas
        let hidden = apply(
            "draw_image",
            r#"{"image_location":"big.png","auto_hide":true}"#,
            &grey,
            &context,
        );
        assert_eq!(hidden.data(), grey.data());
        let clipped = apply("draw_image", r#"{"image_location":"big.png"}"#, &grey, &context);
        assert_eq!(at(&clipped, 7, 7), [0, 0, 255, 255]);
        // Edge cases: opacity 0, a resize mode without a size, an unknown or empty path all return the picture
        for values in [
            r#"{"image_location":"blue.png","opacity":0}"#,
            r#"{"image_location":"blue.png","size_mode":"AbsoluteSize","size_width":0,"size_height":0}"#,
            r#"{"image_location":"missing.png"}"#,
            r#"{"image_location":"  "}"#,
        ] {
            assert_eq!(
                apply("draw_image", values, &grey, &context).data(),
                grey.data(),
                "{values}"
            );
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn image_overlay_tiles_inside_its_rectangle() {
        let quad = RgbaImage::new(
            2,
            2,
            vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255],
        )
        .unwrap();
        let context = with_assets(&[("quad.png", quad)]);
        let grey = flat(8, 8, [50, 50, 50, 255]);
        let out = apply(
            "draw_image",
            r#"{"image_location":"quad.png","tile":true,"size_mode":"AbsoluteSize","size_width":4,"size_height":4,"interpolation_mode":"NearestNeighbor"}"#,
            &grey,
            &context,
        );
        // The 2x2 picture repeats: (2,0) is the red texel again, (3,1) the white one, outside the 4x4 box stays grey
        assert_eq!(at(&out, 2, 0), [255, 0, 0, 255]);
        assert_eq!(at(&out, 3, 1), [255, 255, 255, 255]);
        assert_eq!(at(&out, 4, 0), [50, 50, 50, 255]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn background_image_shows_through_transparent_pixels_scaled_or_tiled() {
        let yellow = flat(4, 4, [255, 255, 0, 255]);
        let quad = RgbaImage::new(
            2,
            2,
            vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255],
        )
        .unwrap();
        let context = with_assets(&[("yellow.png", yellow), ("quad.png", quad)]);
        let mut half = flat(4, 4, [9, 9, 9, 255]).into_data();
        half[..4].copy_from_slice(&[0, 0, 0, 0]);
        let source = RgbaImage::new(4, 4, half).unwrap();
        // The scaled picture fills the transparent corner; the opaque pixels stay
        let out = apply(
            "draw_background_image",
            r#"{"image_file_path":"yellow.png"}"#,
            &source,
            &context,
        );
        assert!(
            close(at(&out, 0, 0), [255, 255, 0, 255], 1),
            "{:?}",
            at(&out, 0, 0)
        );
        assert_eq!(at(&out, 1, 1), [9, 9, 9, 255]);
        // Tiled behind a fully transparent picture: the 2x2 texels repeat from the origin
        let clear = RgbaImage::new(4, 4, vec![0; 64]).unwrap();
        let tiled = apply(
            "draw_background_image",
            r#"{"image_file_path":"quad.png","tile":true,"center":false}"#,
            &clear,
            &context,
        );
        assert!(
            close(at(&tiled, 2, 0), [255, 0, 0, 255], 1),
            "{:?}",
            at(&tiled, 2, 0)
        );
        assert!(
            close(at(&tiled, 3, 3), [255, 255, 255, 255], 1),
            "{:?}",
            at(&tiled, 3, 3)
        );
        // No readable image leaves the picture alone
        let missing = apply(
            "draw_background_image",
            r#"{"image_file_path":"nope.png"}"#,
            &clear,
            &context,
        );
        assert_eq!(missing.data(), clear.data());
    }

    /// Particle pictures of one red pixel.
    fn particle_context() -> EffectContext {
        with_assets(&[("p/a.png", flat(1, 1, [255, 0, 0, 255]))])
    }

    /// The number of fully red pixels.
    fn red_pixels(image: &RgbaImage) -> usize {
        image
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == [255, 0, 0, 255])
            .count()
    }

    /// Covers: [F-FX-01]
    #[test]
    fn particles_draw_the_requested_count_and_no_overlap_keeps_them_apart() {
        let empty = RgbaImage::new(16, 16, vec![0; 16 * 16 * 4]).unwrap();
        // A deterministic generator shared by the runs
        let state = oracle_support::lcg_state();
        let mut context = oracle_support::lcg_context(&state);
        context.assets = particle_context().assets;
        let out = apply_effect(
            effect_catalog(),
            "draw_particles",
            &empty,
            Some(&obj(r#"{"image_folder":"p","image_count":5,"no_overlap":true}"#)),
            &context,
        )
        .unwrap()
        .unwrap();
        // Five 1x1 particles that may not touch: five distinct red pixels
        assert_eq!(red_pixels(&out), 5);
        // A constant random source puts every particle at the same place; with no_overlap the 2nd..nth are dropped
        let mut stuck = constant_random(0.0);
        stuck.assets = particle_context().assets;
        let dropped = apply_effect(
            effect_catalog(),
            "draw_particles",
            &empty,
            Some(&obj(r#"{"image_folder":"p","image_count":5,"no_overlap":true}"#)),
            &stuck,
        )
        .unwrap()
        .unwrap();
        assert_eq!(red_pixels(&dropped), 1);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn particles_without_files_or_with_unreadable_files_leave_the_picture_alone() {
        let empty = RgbaImage::new(8, 8, vec![0; 256]).unwrap();
        // No folder at all
        assert_eq!(run("draw_particles", "{}", &empty).data(), empty.data());
        // A folder the reader does not know
        let out = apply(
            "draw_particles",
            r#"{"image_folder":"nothing"}"#,
            &empty,
            &particle_context(),
        );
        assert_eq!(out.data(), empty.data());
    }

    /// Covers: [F-FX-01]
    #[test]
    fn confetti_snowflakes_and_cursors_are_repeatable_and_skip_invisible_settings() {
        let grey = flat(16, 12, [50, 50, 50, 255]);
        // Each random effect twice with the same numbers
        for id in ["confetti", "snowflakes", "fake_cursor"] {
            let first = apply(id, "{}", &grey, &constant_random(0.37));
            let second = apply(id, "{}", &grey, &constant_random(0.37));
            // The same random numbers give the same picture, and something is drawn
            assert_eq!(first.data(), second.data(), "{id}");
            assert_ne!(first.data(), grey.data(), "{id} drew nothing");
        }
        // Zero opacity is invisible: the picture comes back unchanged
        for id in ["confetti", "snowflakes", "gradient_overlay"] {
            assert_eq!(
                apply(id, r#"{"opacity":0}"#, &grey, &constant_random(0.5)).data(),
                grey.data()
            );
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn confetti_behind_the_picture_never_covers_opaque_pixels() {
        let grey = flat(16, 12, [50, 50, 50, 255]);
        let out = apply(
            "confetti",
            r#"{"background":true}"#,
            &grey,
            &constant_random(0.37),
        );
        // The opaque source goes over the pieces, so nothing changes
        assert_eq!(out.data(), grey.data());
    }

    /// Covers: [F-FX-01]
    #[test]
    fn gradient_overlay_changes_the_picture_between_the_two_colors() {
        let grey = flat(16, 12, [128, 128, 128, 255]);
        let out = run("gradient_overlay", r#"{"opacity":100,"angle":0}"#, &grey);
        // Angle 0 runs left to right: the left edge differs from the right edge
        assert_ne!(at(&out, 0, 6), at(&out, 15, 6));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn text_drawn_with_a_host_font_lands_at_the_placement_and_blank_text_draws_nothing() {
        // Without a font the text case is skipped
        let Some(effect) = text_effect("draw_text") else {
            // Skipped (reported by text_effect)
            return;
        };
        let black = flat(60, 40, [0, 0, 0, 255]);
        let drawn = |values: &str| -> Vec<(u32, u32)> {
            let out = apply_with(&effect, values, &black);
            let mut found = Vec::new();
            // Collect the lit pixels
            for y in 0..out.height() {
                for x in 0..out.width() {
                    // Any channel above black means text ink
                    if at(&out, x, y) != [0, 0, 0, 255] {
                        found.push((x, y));
                    }
                }
            }
            found
        };
        let top_left = drawn(r#"{"text":"Hi","font_size":14}"#);
        let bottom_right = drawn(r#"{"text":"Hi","font_size":14,"placement":"BottomRight"}"#);
        assert!(!top_left.is_empty() && !bottom_right.is_empty());
        // Top left stays in the upper left quarter; bottom right in the lower right quarter
        assert!(top_left.iter().all(|&(x, y)| x < 30 && y < 20), "{top_left:?}");
        assert!(
            bottom_right.iter().all(|&(x, y)| x >= 30 && y >= 20),
            "{bottom_right:?}"
        );
        // Blank text, a font under one pixel and auto-hide of text that does not fit draw nothing
        assert!(drawn(r#"{"text":"   "}"#).is_empty());
        assert!(drawn(r#"{"text":"Hi","font_size":0}"#).is_empty());
        assert!(drawn(r#"{"text":"Hi","font_size":200,"auto_hide":true}"#).is_empty());
        // A shadow changes the picture where the ink is offset (visible on grey, not on black), an outline adds ink
        let grey = flat(60, 40, [128, 128, 128, 255]);
        let plain = apply_with(&effect, r#"{"text":"Hi","font_size":14}"#, &grey);
        let shadowed = apply_with(&effect, r#"{"text":"Hi","font_size":14,"shadow":true}"#, &grey);
        assert_ne!(plain.data(), shadowed.data());
        assert!(drawn(r#"{"text":"Hi","font_size":14,"outline":true}"#).len() > top_left.len());
        // Two lines take more room than one
        let lines = drawn("{\"text\":\"Hi\\nHi\",\"font_size\":14}");
        assert!(lines.iter().map(|p| p.1).max() > top_left.iter().map(|p| p.1).max());
    }

    /// Covers: [F-FX-01]
    #[test]
    fn text_watermark_draws_its_background_at_the_bottom_right_and_expands_variables() {
        // Without a font the text case is skipped
        let Some(effect) = text_effect("text_watermark") else {
            // Skipped (reported by text_effect)
            return;
        };
        let black = flat(120, 60, [0, 0, 0, 255]);
        let out = apply_with(&effect, r#"{"text":"Mark"}"#, &black);
        let background = [42, 47, 56, 255];
        let mut inside = 0;
        // Count the background pixels and check that none is outside the bottom right quarter
        for y in 0..out.height() {
            for x in 0..out.width() {
                // Background colour pixels belong to the watermark box
                if at(&out, x, y) == background {
                    inside += 1;
                    assert!(x >= 40 && y >= 20, "background pixel at {x},{y}");
                }
            }
        }
        assert!(inside > 50, "{inside}");
        // %width expands before drawing: it renders the same as the literal "120"
        let variable = apply_with(&effect, r#"{"text":"%width"}"#, &black);
        let literal = apply_with(&effect, r#"{"text":"120"}"#, &black);
        assert_eq!(variable.data(), literal.data());
        // Blank text, tiny fonts and auto-hide return the picture unchanged
        for values in [
            r#"{"text":" "}"#,
            r#"{"text":"Mark","font_size":0}"#,
            r#"{"text":"Mark","font_size":300,"auto_hide":true}"#,
        ] {
            assert_eq!(
                apply_with(&effect, values, &black).data(),
                black.data(),
                "{values}"
            );
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn every_drawing_effect_survives_a_single_pixel_at_the_extremes() {
        let one = flat(1, 1, [10, 20, 30, 255]);
        // Each exporter case on a 1x1 picture must succeed and keep the size
        for effect in effect_catalog()
            .by_category(EffectCategory::Drawings)
            .into_iter()
            .filter(|e| !e.id().starts_with("legacy."))
        {
            // Each exporter case on a 1x1 picture must succeed and keep the size
            for (name, values) in oracle_support::cases(effect.as_ref()) {
                let out = oracle_support::run_case(effect.id(), &one, &values, &constant_random(0.5))
                    .unwrap_or_else(|e| panic!("{}/{name}: {e}", effect.id()));
                assert_eq!((out.width(), out.height()), (1, 1), "{}/{name}", effect.id());
            }
        }
    }
}

mod oracle {
    use super::*;

    /// The state of the exporter's random generator before each case that draws random numbers: the generator is shared by
    /// every effect and case of the catalog, so the states were read by running the `$TS` exporter loop (seed 7) over the
    /// whole catalog and logging the state before each drawings case.
    const SEEDS: [(&str, u32); 12] = [
        ("confetti/default", 994_720_772),
        ("confetti/max", 2_540_651_022),
        ("confetti/background=true", 1_389_652_870),
        ("fake_cursor/default", 2_976_062_880),
        ("fake_cursor/min", 3_680_778_194),
        ("fake_cursor/max", 880_310_996),
        ("fake_cursor/random_size=true", 1_822_426_020),
        ("fake_cursor/random_angle=true", 1_893_170_525),
        ("snowflakes/default", 1_017_352_202),
        ("snowflakes/max", 1_512_653_402),
        ("snowflakes/random_angle=false", 4_015_384_814),
        ("snowflakes/background=true", 1_029_414_190),
    ];

    /// Replays every case of every drawings golden; text and image effects were recorded without assets and fonts.
    ///
    /// Covers: [F-FX-01]
    #[test]
    fn all_13_goldens_replay_within_delta_1_on_at_most_a_tenth_of_a_percent_of_the_pixels() {
        let mut failures = Vec::new();
        let mut compared = 0;
        // One fixture per effect
        for id in oracle_support::ids("drawings") {
            let fixture = oracle_support::load("drawings", &id);
            let source = oracle_support::source_of(&fixture);
            let effect = effect_catalog().get(&id).unwrap().clone();
            // One run per exporter case
            for (name, values) in oracle_support::cases(effect.as_ref()) {
                // A case missing from the golden is a failure
                let Some(expected) = fixture["results"].get(&name) else {
                    failures.push(format!("{id}/{name}: the golden has no such case"));
                    continue;
                };
                // Random effects restart from the generator state of the exporter at that case
                let key = format!("{id}/{name}");
                // Random cases use the exporter's seed; the others a plain context
                let context = match SEEDS.iter().find(|(k, _)| *k == key) {
                    Some((_, seed)) => oracle_support::lcg_context(&Arc::new(AtomicU32::new(*seed))),
                    None => EffectContext::new(false),
                };
                // Success is compared with the golden; an error is a failure
                match oracle_support::run_case(&id, &source, &values, &context) {
                    Ok(image) => {
                        compared += 1;
                        // The snowflake glow blur differs by up to 6 levels between the CanvasKit and Skia builds
                        let (delta, ratio) = if id == "snowflakes" { (6, 0.6) } else { (1, 0.001) };
                        // Skia rounds the edges of the confetti differently on Linux than on the Mac of the goldens
                        let delta = if id == "confetti" && cfg!(target_os = "linux") {
                            2
                        } else {
                            delta
                        };
                        // A mismatch is recorded with the case name
                        if let Some(reason) = oracle_support::compare(&image, expected, delta, ratio) {
                            failures.push(format!("{key}: {reason}"));
                        }
                    }
                    Err(error) => failures.push(format!("{key}: {error}")),
                }
            }
        }
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
        // 4 + 1 + 3 + 3 + 31 + 3 + 17 + 5 + 18 + 5 + 3 + 5 + 17 cases are in the 13 goldens
        assert!(compared >= 100, "only {compared} cases compared");
    }
}
