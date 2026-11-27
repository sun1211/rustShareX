//! Tests of the legacy effects 1..17 of 51 (R3-13, part 1): the `$TS` legacy suite ported case by case, the defaults of the
//! original classes, and edge cases (one pixel, zero values, missing or wrongly typed values).
//! Pixel parity with the original is NOT VERIFIED: there are no legacy oracle goldens, the expected values are derived by hand
//! from the original code (see the handoff).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;

use common::obj;
use std::sync::Arc;
use sx_effects::{
    EffectAssetReader, EffectCategory, EffectContext, LEGACY_EFFECTS, apply_effect, default_values,
    effect_catalog, is_known_legacy_type, legacy_effect_id,
};
use sx_raster::RgbaImage;

/// The 17 effects of this part, in the sorted order of the original files.
const PART: [&str; 17] = [
    "Alpha",
    "BlackWhite",
    "Brightness",
    "Colorize",
    "Contrast",
    "Gamma",
    "Grayscale",
    "Hue",
    "Inverse",
    "MatrixColor",
    "Polaroid",
    "ReplaceColor",
    "Saturation",
    "SelectiveColor",
    "Sepia",
    "DrawBackground",
    "DrawBackgroundImage",
];

/// A one-row picture.
fn image(pixels: &[[u8; 4]]) -> RgbaImage {
    RgbaImage::new(pixels.len() as u32, 1, pixels.concat()).unwrap()
}

/// The pixels of a picture.
fn pixels_of(result: &RgbaImage) -> Vec<[u8; 4]> {
    result
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect()
}

/// Applies a legacy effect with raw stored values.
fn run_with(type_name: &str, values: &str, pixels: &[[u8; 4]], context: &EffectContext) -> Vec<[u8; 4]> {
    let result = apply_effect(
        effect_catalog(),
        &legacy_effect_id(type_name),
        &image(pixels),
        Some(&obj(values)),
        context,
    )
    .unwrap()
    .unwrap();
    pixels_of(&result)
}

/// Applies a legacy effect without assets.
fn run(type_name: &str, values: &str, pixels: &[[u8; 4]]) -> Vec<[u8; 4]> {
    run_with(type_name, values, pixels, &EffectContext::new(false))
}

/// True when every channel differs by at most `tolerance`.
fn near(actual: [u8; 4], expected: [u8; 4], tolerance: i32) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
}

mod catalog {
    use super::*;

    /// Covers: [F-FX-02]
    #[test]
    fn all_seventeen_are_registered_with_their_folder_category() {
        // Every effect is known, registered under legacy.<Type> and in the category of its original folder
        for type_name in PART {
            assert!(is_known_legacy_type(type_name), "{type_name}");
            let effect = effect_catalog()
                .get(&legacy_effect_id(type_name))
                .expect(type_name);
            let folder = LEGACY_EFFECTS
                .iter()
                .find(|e| e.type_name == type_name)
                .unwrap()
                .folder;
            assert_eq!(effect.category(), folder, "{type_name}");
            assert!(!effect.name().is_empty());
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn shown_names_follow_the_original() {
        // The shown names, as the original's Description attributes give them
        let name = |t: &str| {
            effect_catalog()
                .get(&legacy_effect_id(t))
                .unwrap()
                .name()
                .to_owned()
        };
        assert_eq!(name("BlackWhite"), "Black & white");
        assert_eq!(name("MatrixColor"), "Color matrix");
        assert_eq!(name("ReplaceColor"), "Replace color");
        assert_eq!(name("SelectiveColor"), "Selective color");
        assert_eq!(name("DrawBackground"), "Background");
        assert_eq!(name("DrawBackgroundImage"), "Background image");
        assert_eq!(name("Sepia"), "Sepia");
    }

    /// Covers: [F-FX-02]
    #[test]
    fn parameters_keep_the_original_property_names_and_defaults() {
        let defaults = |t: &str| -> Vec<(String, String)> {
            let effect = effect_catalog().get(&legacy_effect_id(t)).unwrap();
            let values = default_values(effect.parameters());
            effect
                .parameters()
                .iter()
                .map(|p| (p.key.clone(), format!("{:?}", values.get(&p.key).unwrap())))
                .collect()
        };
        let keys = |t: &str| defaults(t).into_iter().map(|(k, _)| k).collect::<Vec<_>>();
        assert_eq!(keys("Alpha"), ["Value", "Addition"]);
        assert_eq!(keys("Brightness"), ["Value"]);
        assert_eq!(keys("Colorize"), ["Color", "Value"]);
        assert_eq!(keys("Hue"), ["Angle"]);
        assert_eq!(
            keys("ReplaceColor"),
            ["SourceColor", "AutoSourceColor", "TargetColor", "Threshold"]
        );
        assert_eq!(keys("SelectiveColor"), ["LightColor", "DarkColor", "PaletteSize"]);
        assert_eq!(keys("DrawBackground"), ["Color", "UseGradient", "Gradient"]);
        assert_eq!(keys("DrawBackgroundImage"), ["ImageFilePath", "Center", "Tile"]);
        // No parameters at all
        for type_name in ["BlackWhite", "Inverse", "Polaroid"] {
            assert!(keys(type_name).is_empty(), "{type_name}");
        }
        // The matrix has 20 members and an identity default
        let matrix = defaults("MatrixColor");
        assert_eq!(matrix.len(), 20);
        // Only the diagonal members default to 1
        for (key, value) in &matrix {
            let diagonal = ["Rr", "Gg", "Bb", "Aa"].contains(&key.as_str());
            assert_eq!(value.contains('1'), diagonal, "{key} {value}");
        }
        // Defaults of the original classes
        assert!(defaults("Alpha")[0].1.contains('1'));
        assert!(defaults("Gamma")[0].1.contains('1'));
        assert!(defaults("SelectiveColor")[2].1.contains("10"));
        assert!(defaults("DrawBackgroundImage")[1].1.contains("true"));
        assert!(defaults("DrawBackground")[0].1.contains("Black"));
        assert!(defaults("Colorize")[0].1.contains("Red"));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn labels_are_proper_names_of_the_keys() {
        let params = effect_catalog()
            .get(&legacy_effect_id("ReplaceColor"))
            .unwrap()
            .parameters()
            .to_vec();
        let labels: Vec<_> = params.iter().map(|p| p.label.clone()).collect();
        assert_eq!(
            labels,
            ["Source color", "Auto source color", "Target color", "Threshold"]
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn drawing_effects_are_in_the_drawings_category() {
        let drawings = effect_catalog().by_category(EffectCategory::Drawings);
        // Both are registered next to the modern drawings
        for type_name in ["DrawBackground", "DrawBackgroundImage"] {
            let id = legacy_effect_id(type_name);
            assert!(drawings.iter().any(|e| e.id() == id), "{type_name}");
        }
    }
}

mod adjustments {
    use super::*;

    const GRAY100: [[u8; 4]; 1] = [[100, 100, 100, 255]];

    /// Covers: [F-FX-02]
    #[test]
    fn alpha_scales_and_adds() {
        assert_eq!(
            run("Alpha", r#"{"Value":0.5}"#, &[[10, 20, 30, 200]]),
            [[10, 20, 30, 100]]
        );
        assert_eq!(
            run("Alpha", r#"{"Addition":-0.2}"#, &[[10, 20, 30, 200]]),
            [[10, 20, 30, 149]]
        );
        // Defaults leave the picture alone
        assert_eq!(run("Alpha", "{}", &[[10, 20, 30, 200]]), [[10, 20, 30, 200]]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn brightness_adds_to_the_colours() {
        assert!(near(
            run("Brightness", r#"{"Value":0.1}"#, &GRAY100)[0],
            [126, 126, 126, 255],
            1
        ));
        assert_eq!(run("Brightness", "{}", &GRAY100), GRAY100);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn inverse_flips_the_colours_and_keeps_alpha() {
        assert_eq!(run("Inverse", "{}", &[[10, 20, 30, 77]]), [[245, 235, 225, 77]]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn grayscale_keeps_gray_and_zero_is_black() {
        assert!(near(
            run("Grayscale", "{}", &[[90, 90, 90, 255]])[0],
            [90, 90, 90, 255],
            1
        ));
        assert!(near(
            run("Grayscale", r#"{"Value":0}"#, &GRAY100)[0],
            [0, 0, 0, 255],
            0
        ));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn black_white_thresholds_through_a_contrast_matrix() {
        let out = run("BlackWhite", "{}", &[[100, 100, 100, 255], [200, 200, 200, 128]]);
        assert!(near(out[0], [195, 195, 195, 255], 1), "{out:?}");
        assert!(near(out[1], [255, 255, 255, 128], 0), "{out:?}");
    }

    /// Covers: [F-FX-02]
    #[test]
    fn gamma_follows_the_table_and_clamps() {
        let g = |v: &str, level: u8| run("Gamma", v, &[[level, level, level, 255]])[0];
        assert_eq!(g(r#"{"Value":2}"#, 128), [181, 181, 181, 255]);
        assert_eq!(g(r#"{"Value":1}"#, 77), [77, 77, 77, 255]);
        // Clamped to 0.1 and 5
        assert_eq!(g(r#"{"Value":0}"#, 128), g(r#"{"Value":0.1}"#, 128));
        assert_eq!(g(r#"{"Value":99}"#, 128), g(r#"{"Value":5}"#, 128));
        // Alpha is kept, a transparent pixel is 0, 0, 0, 0
        assert_eq!(run("Gamma", r#"{"Value":2}"#, &[[200, 100, 50, 33]])[0][3], 33);
        assert_eq!(
            run("Gamma", r#"{"Value":2}"#, &[[200, 100, 50, 0]]),
            [[0, 0, 0, 0]]
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn matrix_color_default_is_identity_and_members_map_by_name() {
        let px = [[10, 20, 30, 255]];
        assert_eq!(run("MatrixColor", "{}", &px), px);
        // Rr 0 and Rb 1: output red takes the blue input
        assert_eq!(run("MatrixColor", r#"{"Rr":0,"Rb":1}"#, &px), [[30, 20, 30, 255]]);
        // Ro adds an offset of 0.2 (51)
        assert_eq!(run("MatrixColor", r#"{"Ro":0.2}"#, &px), [[61, 20, 30, 255]]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn polaroid_sepia_saturation_hue_colorize() {
        // Hand derived from the matrices of the original (tolerance for the single precision sums)
        assert!(near(run("Polaroid", "{}", &GRAY100)[0], [122, 143, 125, 255], 2));
        assert!(near(run("Sepia", "{}", &GRAY100)[0], [135, 120, 94, 255], 40));
        assert!(near(
            run("Sepia", "{}", &GRAY100)[0],
            run("Sepia", r#"{"Value":1}"#, &GRAY100)[0],
            0
        ));
        assert_eq!(run("Sepia", r#"{"Value":0}"#, &GRAY100), [[0, 0, 0, 255]]);
        let px = [[10, 120, 200, 255]];
        // Saturation 0 is a grayscale; saturation 1 and hue 0 or 360 leave the colours alone
        assert!(near(
            run("Saturation", r#"{"Value":0}"#, &px)[0],
            run("Grayscale", "{}", &px)[0],
            1
        ));
        assert!(near(run("Saturation", "{}", &px)[0], px[0], 1));
        assert!(near(run("Hue", "{}", &px)[0], px[0], 1));
        assert!(near(run("Hue", r#"{"Angle":360}"#, &px)[0], px[0], 2));
        assert_eq!(
            run("Colorize", r#"{"Color":"Red","Value":1}"#, &GRAY100),
            [[100, 0, 0, 255]]
        );
        assert_eq!(run("Colorize", r#"{"Color":"Red","Value":0}"#, &GRAY100), GRAY100);
        assert_eq!(run("Contrast", r#"{"Value":0}"#, &GRAY100), [[0, 0, 0, 255]]);
        assert_eq!(run("Contrast", "{}", &GRAY100), GRAY100);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn replace_color_exact_threshold_and_auto_source() {
        let px = [[255, 255, 255, 255], [250, 250, 250, 255], [0, 0, 0, 255]];
        // Exact match, default target Transparent
        let out = run("ReplaceColor", "{}", &px);
        assert_eq!(out.iter().map(|p| p[3]).collect::<Vec<_>>(), [0, 255, 255]);
        // Threshold 15 catches the near white
        let out = run("ReplaceColor", r#"{"Threshold":15,"TargetColor":"Red"}"#, &px);
        assert_eq!(out, [[255, 0, 0, 255], [255, 0, 0, 255], [0, 0, 0, 255]]);
        // Negative threshold never matches
        assert_eq!(run("ReplaceColor", r#"{"Threshold":-1}"#, &px), px);
        // Auto source: the first pixel is replaced regardless of the stored source colour
        let out = run(
            "ReplaceColor",
            r#"{"AutoSourceColor":true,"SourceColor":"Black","TargetColor":"Blue"}"#,
            &px,
        );
        assert_eq!(out, [[0, 0, 255, 255], px[1], px[2]]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn selective_color_maps_onto_the_palette() {
        let px = [[10, 20, 30, 77], [200, 210, 220, 255], [128, 128, 128, 255]];
        let two = run("SelectiveColor", r#"{"PaletteSize":2}"#, &px);
        // Only black and white come out of a two colour palette
        for p in &two {
            assert!(p[..3].iter().all(|c| *c == 0 || *c == 255), "{p:?}");
        }
        assert_eq!(two[0][3], 77);
        // A size below 2 is 2
        assert_eq!(run("SelectiveColor", r#"{"PaletteSize":0}"#, &px), two);
        // Black and white on a black and white palette are fixed points
        assert_eq!(
            run("SelectiveColor", "{}", &[[0, 0, 0, 255], [255, 255, 255, 255]]),
            [[0, 0, 0, 255], [255, 255, 255, 255]]
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn one_pixel_pictures_work_for_every_adjustment() {
        // One pixel through every adjustment keeps one pixel
        for type_name in &PART[..15] {
            let out = run(type_name, "{}", &[[1, 2, 3, 4]]);
            assert_eq!(out.len(), 1, "{type_name}");
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn wrongly_typed_values_fall_back_to_the_defaults() {
        assert_eq!(
            run("Alpha", r#"{"Value":"x"}"#, &[[1, 2, 3, 200]]),
            [[1, 2, 3, 200]]
        );
        assert_eq!(
            run("Gamma", r#"{"Value":null}"#, &[[77, 77, 77, 255]]),
            [[77, 77, 77, 255]]
        );
    }
}

mod background {
    use super::*;

    /// A reader with one 2x1 red, blue picture.
    struct Assets;

    impl EffectAssetReader for Assets {
        fn read_image(&self, path: &str) -> Option<RgbaImage> {
            (path == "bg.png").then(|| image(&[[255, 0, 0, 255], [0, 0, 255, 255]]))
        }

        fn list_image_files(&self, _folder: &str) -> Vec<String> {
            Vec::new()
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn flat_color_goes_behind_the_picture() {
        // Default colour is black
        assert_eq!(run("DrawBackground", "{}", &[[0, 0, 0, 0]]), [[0, 0, 0, 255]]);
        assert_eq!(
            run("DrawBackground", "{}", &[[255, 0, 0, 128]]),
            [[128, 0, 0, 255]]
        );
        assert_eq!(run("DrawBackground", "{}", &[[9, 8, 7, 255]]), [[9, 8, 7, 255]]);
        assert_eq!(
            run("DrawBackground", r#"{"Color":"Red"}"#, &[[0, 0, 0, 0]]),
            [[255, 0, 0, 255]]
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn default_gradient_has_a_hard_edge_in_the_middle() {
        // A 1x100 transparent column filled with the default four stop gradient
        let blank = vec![[0, 0, 0, 0]; 100];
        let one_column = RgbaImage::new(1, 100, blank.concat()).unwrap();
        let out = apply_effect(
            effect_catalog(),
            &legacy_effect_id("DrawBackground"),
            &one_column,
            Some(&obj(r#"{"UseGradient":true}"#)),
            &EffectContext::new(false),
        )
        .unwrap()
        .unwrap();
        let px = pixels_of(&out);
        assert!(near(px[0], [67, 119, 193, 255], 1), "{:?}", px[0]);
        assert!(near(px[49], [14, 59, 123, 255], 1), "{:?}", px[49]);
        assert!(near(px[50], [6, 37, 79, 255], 1), "{:?}", px[50]);
        assert!(near(px[99], [23, 88, 173, 255], 1), "{:?}", px[99]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn stored_gradient_mode_and_degenerate_stop_lists() {
        let blank = vec![[0, 0, 0, 0]; 100];
        let gradient = r#"{"UseGradient":true,"Gradient":{"Type":"Horizontal","Colors":[{"Color":"255, 255, 0, 0","Location":0},{"Color":"255, 0, 0, 255","Location":100}]}}"#;
        let out = run("DrawBackground", gradient, &blank);
        assert!(near(out[0], [254, 0, 1, 255], 1), "{:?}", out[0]);
        assert!(near(out[99], [1, 0, 254, 255], 1), "{:?}", out[99]);
        // No stops: the flat colour applies
        let empty = r#"{"UseGradient":true,"Color":"Red","Gradient":{"Type":"Vertical","Colors":[]}}"#;
        assert_eq!(run("DrawBackground", empty, &[[0, 0, 0, 0]]), [[255, 0, 0, 255]]);
        // One stop: solid
        let one = r#"{"UseGradient":true,"Gradient":{"Type":"Vertical","Colors":[{"Color":"255, 0, 255, 0","Location":30}]}}"#;
        assert_eq!(run("DrawBackground", one, &blank)[60], [0, 255, 0, 255]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn background_image_tiles_with_and_without_centering() {
        // A 4x1 transparent picture over a 2x1 red, blue tile
        let context = EffectContext::new(false).with_assets(Arc::new(Assets));
        let blank = [[0, 0, 0, 0]; 4];
        let off = run_with(
            "DrawBackgroundImage",
            r#"{"ImageFilePath":"bg.png","Center":false,"Tile":true}"#,
            &blank,
            &context,
        );
        assert_eq!(
            off,
            [
                [255, 0, 0, 255],
                [0, 0, 255, 255],
                [255, 0, 0, 255],
                [0, 0, 255, 255]
            ]
        );
        let on = run_with(
            "DrawBackgroundImage",
            r#"{"ImageFilePath":"bg.png","Center":true,"Tile":true}"#,
            &blank,
            &context,
        );
        assert_eq!(
            on,
            [
                [0, 0, 255, 255],
                [255, 0, 0, 255],
                [0, 0, 255, 255],
                [255, 0, 0, 255]
            ]
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn background_image_without_a_readable_file_is_unchanged() {
        let px = [[1, 2, 3, 4], [5, 6, 7, 8]];
        assert_eq!(run("DrawBackgroundImage", "{}", &px), px);
        let context = EffectContext::new(false).with_assets(Arc::new(Assets));
        assert_eq!(
            run_with(
                "DrawBackgroundImage",
                r#"{"ImageFilePath":"missing.png"}"#,
                &px,
                &context
            ),
            px
        );
    }
}
