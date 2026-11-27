//! Tests of the first half of the manipulation effects (R3-06 part 1): the `$TS` manipulations suite ported case by case for
//! the 16 effects auto_crop_image .. pinch_bulge, a replay of their oracle goldens in `fixtures/oracle/effects/manipulations`
//! and edge cases (one pixel, extreme parameters).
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
use sx_effects::{
    EffectAssetReader, EffectCategory, EffectContext, ExecutionMode, apply_effect, effect_catalog,
};
use sx_raster::RgbaImage;

/// The effects of this half, in alphabetical order of their ids.
const PART1: [&str; 16] = [
    "auto_crop_image",
    "crop_image",
    "cylinder_wrap",
    "displacement_map",
    "fisheye_lens",
    "flip",
    "flip_horizontal",
    "flip_vertical",
    "fold_crease_warp",
    "glass_sphere",
    "kaleidoscope",
    "liquify_push_smudge",
    "mirror_tiles",
    "page_curl",
    "perspective_warp",
    "pinch_bulge",
];

/// A w x h picture whose red channel numbers the pixels 1.. (saturating at 255), green = x, blue = y, opaque.
fn numbered(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // Row by row, left to right
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[(y * width + x + 1).min(255) as u8, x as u8, y as u8, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// A flat opaque picture of one level.
fn flat(width: u32, height: u32, level: u8) -> RgbaImage {
    let mut data = Vec::new();
    // Every pixel the same grey
    for _ in 0..width * height {
        data.extend_from_slice(&[level, level, level, 255]);
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// The (column, row) a pixel came from, read from the green and blue channels, as `"x,y"`.
fn origin(image: &RgbaImage, x: u32, y: u32) -> String {
    let at = ((y * image.width() + x) * 4) as usize;
    format!("{},{}", image.data()[at + 1], image.data()[at + 2])
}

/// The red channel of every pixel.
fn reds(image: &RgbaImage) -> Vec<u8> {
    image.data().as_chunks::<4>().0.iter().map(|p| p[0]).collect()
}

/// The alpha channel of every pixel.
fn alphas(image: &RgbaImage) -> Vec<u8> {
    image.data().as_chunks::<4>().0.iter().map(|p| p[3]).collect()
}

/// Applies a catalog effect with raw values and a context.
fn run_with(id: &str, values: &str, image: &RgbaImage, context: &EffectContext) -> RgbaImage {
    apply_effect(effect_catalog(), id, image, Some(&obj(values)), context)
        .unwrap()
        .unwrap_or_else(|| panic!("{id} is not registered"))
}

/// Applies a catalog effect with raw values (resolved against its schema, like a preset would).
fn run(id: &str, values: &str, image: &RgbaImage) -> RgbaImage {
    run_with(id, values, image, &EffectContext::new(false))
}

mod catalog {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn registers_the_16_effects_of_this_half_as_manipulations_and_only_the_flips_are_immediate() {
        // Every id of the half is registered once, in the manipulations category
        let mut immediate = Vec::new();
        // Check each id of the half
        for id in PART1 {
            let effect = effect_catalog()
                .get(id)
                .unwrap_or_else(|| panic!("{id} is not registered"));
            assert_eq!(effect.category(), EffectCategory::Manipulations, "{id}");
            // Collect the effects that run without a panel
            if effect.execution_mode() == ExecutionMode::Immediate {
                immediate.push(id);
            }
        }
        assert_eq!(immediate, ["flip_horizontal", "flip_vertical"]);
        let mut sorted = PART1;
        sorted.sort_unstable();
        assert_eq!(sorted, PART1);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn every_effect_runs_with_defaults_minimum_maximum_enums_and_flags_returning_a_well_formed_image() {
        let source = numbered(12, 9);
        // Every exporter case of every effect gives a picture whose buffer matches its size
        for id in PART1 {
            let effect = effect_catalog().get(id).unwrap().clone();
            // One run per case
            for (name, values) in oracle_support::cases(effect.as_ref()) {
                let result = oracle_support::run_case(id, &source, &values, &EffectContext::new(false))
                    .unwrap_or_else(|e| panic!("{id}/{name}: {e}"));
                assert_eq!(
                    result.data().len(),
                    (result.width() * result.height() * 4) as usize,
                    "{id}/{name}"
                );
            }
        }
    }
}

mod cropping_flipping {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn auto_crop_keeps_the_bounding_box_of_everything_that_differs_from_the_top_left_pixel() {
        // 5x4 picture of one colour with a 2x1 block of other colours at (2,1)-(3,1)
        let mut data = Vec::new();
        // Constant grey opaque background
        for _ in 0..20 {
            data.extend_from_slice(&[10, 10, 10, 255]);
        }
        data[(5 + 2) * 4..(5 + 2) * 4 + 4].copy_from_slice(&[200, 10, 10, 255]);
        data[(5 + 3) * 4..(5 + 3) * 4 + 4].copy_from_slice(&[10, 200, 10, 255]);
        let image = RgbaImage::new(5, 4, data).unwrap();
        let cropped = run("auto_crop_image", "{}", &image);
        assert_eq!(
            (cropped.width(), cropped.height(), reds(&cropped)),
            (2, 1, vec![200, 10])
        );
        // A tolerance wide enough to treat the block as background leaves the 1x1 empty result of a uniform picture
        let uniform = run("auto_crop_image", r#"{"tolerance":255}"#, &image);
        assert_eq!(
            (uniform.width(), uniform.height(), alphas(&uniform)),
            (1, 1, vec![0])
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn crop_takes_the_rectangle_and_ignores_empty_rectangles() {
        let out = run(
            "crop_image",
            r#"{"x":1,"y":1,"width":2,"height":2}"#,
            &numbered(4, 3),
        );
        assert_eq!(
            (out.width(), out.height(), reds(&out)),
            (2, 2, vec![6, 7, 10, 11])
        );
        // A rectangle starting outside the picture is clamped to nothing, so the picture is returned unchanged
        let same = run(
            "crop_image",
            r#"{"x":50,"y":50,"width":2,"height":2}"#,
            &numbered(4, 3),
        );
        assert_eq!((same.width(), same.height()), (4, 3));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn flips_move_pixels_exactly() {
        let source = numbered(2, 3);
        assert_eq!(reds(&run("flip_horizontal", "{}", &source)), [2, 1, 4, 3, 6, 5]);
        assert_eq!(reds(&run("flip_vertical", "{}", &source)), [5, 6, 3, 4, 1, 2]);
        // The parameterised flip: neither axis keeps the picture, both is a 180 turn
        assert_eq!(reds(&run("flip", "{}", &source)), [1, 2, 3, 4, 5, 6]);
        assert_eq!(
            reds(&run(
                "flip",
                r#"{"horizontally":true,"vertically":true}"#,
                &source
            )),
            [6, 5, 4, 3, 2, 1]
        );
        assert_eq!(
            reds(&run("flip", r#"{"vertically":true}"#, &source)),
            [5, 6, 3, 4, 1, 2]
        );
    }
}

mod layouts {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn mirror_tiles_repeat_the_picture_mirrored_on_alternate_tiles() {
        let mirrored = reds(&run(
            "mirror_tiles",
            r#"{"columns":2,"rows":1,"mirror_alternate_columns":true,"mirror_alternate_rows":true}"#,
            &numbered(8, 1),
        ));
        // The left edge equals the right edge
        assert_eq!((mirrored[0], mirrored[1]), (mirrored[7], mirrored[6]));
        // Without mirroring the second tile repeats the first
        let plain = reds(&run(
            "mirror_tiles",
            r#"{"columns":2,"rows":1,"mirror_alternate_columns":false}"#,
            &numbered(8, 1),
        ));
        assert_eq!(plain[..4], plain[4..]);
        // One plain tile is the picture itself
        assert_eq!(
            reds(&run(
                "mirror_tiles",
                r#"{"columns":1,"rows":1,"mirror_alternate_columns":false,"mirror_alternate_rows":false}"#,
                &numbered(3, 1)
            )),
            [1, 2, 3]
        );
    }
}

mod distortions {
    use super::*;

    /// A picture reader with one map.
    struct Maps(RgbaImage);

    impl EffectAssetReader for Maps {
        fn read_image(&self, path: &str) -> Option<RgbaImage> {
            // Only one path is known
            (path == "map.png").then(|| self.0.clone())
        }

        fn list_image_files(&self, _folder: &str) -> Vec<String> {
            Vec::new()
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn effects_with_a_zero_strength_setting_return_the_picture_unchanged() {
        let source = numbered(9, 9);
        let same = reds(&source);
        // The neutral value of each main control gives the picture back
        for (id, values) in [
            ("cylinder_wrap", r#"{"curvature":0}"#),
            ("fisheye_lens", r#"{"strength":0}"#),
            ("fold_crease_warp", r#"{"fold_depth":0}"#),
            ("pinch_bulge", r#"{"strength":0}"#),
            ("liquify_push_smudge", r#"{"distance":0}"#),
            ("perspective_warp", "{}"),
            ("displacement_map", r#"{"amount_x":0,"amount_y":0}"#),
        ] {
            assert_eq!(reds(&run(id, values, &source)), same, "{id}");
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn pinch_fisheye_and_glass_sphere_leave_the_centre_and_the_outside_alone_and_change_the_area_between() {
        let source = numbered(41, 41);
        // Each lens effect in turn; the glass sphere is centred at (20.5, 20.5), between pixels, so it has no unchanged centre
        for (id, values, centre_stays) in [
            ("pinch_bulge", r#"{"strength":80}"#, true),
            ("fisheye_lens", r#"{"strength":80,"radius_percentage":50}"#, true),
            ("glass_sphere", r#"{"radius":60}"#, false),
        ] {
            let out = run(id, values, &source);
            // The far corner keeps its pixel, a point inside the lens moves, the exact centre stays where it applies
            assert_eq!(origin(&out, 0, 0), "0,0", "{id} corner");
            assert_ne!(origin(&out, 28, 20), "28,20", "{id} inside");
            assert!(!centre_stays || origin(&out, 20, 20) == "20,20", "{id} centre");
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn page_curl_changes_the_chosen_corner_only() {
        let curled = run(
            "page_curl",
            r#"{"corner":"TopLeft","curl_size":25}"#,
            &numbered(40, 40),
        );
        // Far from the corner nothing changes; near it the fold shows the back of the page
        assert_eq!(origin(&curled, 39, 39), "39,39");
        assert_ne!(curled.data()[(2 * 40 + 2) * 4 + 1], 2);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn kaleidoscope_produces_a_same_size_picture() {
        let k = run("kaleidoscope", r#"{"segments":6}"#, &numbered(30, 30));
        assert_eq!((k.width(), k.height()), (30, 30));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn perspective_warp_moves_a_corner_the_vacated_area_is_transparent_and_the_opposite_corner_stays() {
        let warped = run(
            "perspective_warp",
            r#"{"top_left_x":8,"top_left_y":8}"#,
            &numbered(20, 20),
        );
        assert_eq!(warped.data()[3], 0);
        assert_eq!(origin(&warped, 19, 19), "19,19");
    }

    /// Covers: [F-FX-01]
    #[test]
    fn displacement_map_shifts_pixels_by_the_red_and_green_channels_and_a_missing_map_uses_the_source() {
        let source = numbered(8, 1);
        // A 1x1 map with red 255 pushes the sampling position +amount (clamped to the picture)
        let map = RgbaImage::new(1, 1, vec![255, 128, 0, 255]).unwrap();
        let context = EffectContext::new(false).with_assets(Arc::new(Maps(map)));
        let shifted = run_with(
            "displacement_map",
            r#"{"map_file_path":"map.png","amount_x":3,"amount_y":0}"#,
            &source,
            &context,
        );
        assert_eq!(reds(&shifted), [4, 5, 6, 7, 8, 8, 8, 8]);
        // An unreadable path falls back to the source as its own map
        let fallback = run_with(
            "displacement_map",
            r#"{"map_file_path":"nope.png","amount_x":3,"amount_y":3}"#,
            &source,
            &context,
        );
        assert_eq!(fallback.width(), 8);
    }
}

mod edges {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn a_single_pixel_survives_every_case_of_every_effect() {
        let source = numbered(1, 1);
        // The size-changing effects may return 1x1 only; all others keep the size
        for id in PART1 {
            let effect = effect_catalog().get(id).unwrap().clone();
            // One run per case
            for (name, values) in oracle_support::cases(effect.as_ref()) {
                let out = oracle_support::run_case(id, &source, &values, &EffectContext::new(false))
                    .unwrap_or_else(|e| panic!("{id}/{name}: {e}"));
                assert_eq!((out.width(), out.height()), (1, 1), "{id}/{name}");
            }
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn flat_pictures_stay_flat_under_the_pure_resampling_effects() {
        let source = flat(7, 5, 90);
        // Resampling a flat opaque picture keeps every colour (the lens effects never invent colours)
        for id in [
            "fisheye_lens",
            "glass_sphere",
            "kaleidoscope",
            "pinch_bulge",
            "mirror_tiles",
            "liquify_push_smudge",
        ] {
            let out = run(id, "{}", &source);
            assert!(
                out.data()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| *p == [90, 90, 90, 255]),
                "{id}"
            );
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn crop_larger_than_the_picture_is_clamped_and_extreme_corners_do_not_panic() {
        let out = run(
            "crop_image",
            r#"{"x":2,"y":0,"width":100000,"height":100000}"#,
            &numbered(4, 3),
        );
        assert_eq!((out.width(), out.height()), (2, 3));
        // A degenerate quad (all corners collapsed onto one point) leaves the picture alone or empties it, never panics
        let collapsed = run(
            "perspective_warp",
            r#"{"top_left_x":500,"top_left_y":500,"top_right_x":-500,"top_right_y":500,"bottom_right_x":-500,"bottom_right_y":-500,"bottom_left_x":500,"bottom_left_y":-500}"#,
            &numbered(10, 10),
        );
        assert_eq!((collapsed.width(), collapsed.height()), (10, 10));
    }
}

mod oracle {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn goldens_of_the_16_effects_match_within_delta_1_on_at_most_a_tenth_of_a_percent_of_the_pixels() {
        let only: Vec<String> = oracle_support::ids("manipulations")
            .into_iter()
            .filter(|id| PART1.contains(&id.as_str()))
            .collect();
        assert_eq!(only.len(), 16);
        let failures = oracle_support::replay("manipulations", &only, |_| (1, 0.001));
        assert!(
            failures.is_empty(),
            "{} mismatches:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
