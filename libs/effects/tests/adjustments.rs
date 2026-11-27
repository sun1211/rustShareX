//! Tests of the 32 adjustment effects (R3-05): the `$TS` adjustments suite ported case by case, plus a replay of the oracle
//! goldens in `fixtures/oracle/effects/adjustments` and edge cases (one pixel, extremes).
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
use sx_effects::{
    EffectCategory, EffectContext, ExecutionMode, apply_effect, effect_catalog, resolve_values,
};
use sx_raster::RgbaImage;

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

/// Applies a catalog effect with raw values (resolved against its schema, like a preset would).
fn run(id: &str, values: &str, pixels: &[[u8; 4]]) -> Vec<[u8; 4]> {
    let result = apply_effect(
        effect_catalog(),
        id,
        &image(pixels),
        Some(&obj(values)),
        &EffectContext::new(false),
    )
    .unwrap()
    .unwrap();
    pixels_of(&result)
}

/// The modern adjustments of the catalog (the `legacy.` ones of R3-13 are counted in `legacy_*` tests).
fn adjustments() -> Vec<std::sync::Arc<dyn sx_effects::ImageEffect>> {
    effect_catalog()
        .by_category(EffectCategory::Adjustments)
        .into_iter()
        .filter(|effect| !effect.id().starts_with("legacy."))
        .cloned()
        .collect()
}

/// A flat picture of one grey level.
fn flat(width: u32, height: u32, level: u8) -> RgbaImage {
    RgbaImage::new(width, height, vec![level; (width * height * 4) as usize]).unwrap()
}

mod catalog {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn lists_the_32_adjustment_effects_with_unique_ids_and_immediate_ones_have_no_parameters() {
        // The catalog holds 32 distinct adjustments
        let all = adjustments();
        let mut ids: Vec<&str> = all.iter().map(|e| e.id()).collect();
        assert_eq!(ids.len(), 32);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 32);
        let mut immediate: Vec<&str> = all
            .iter()
            .filter(|e| e.execution_mode() == ExecutionMode::Immediate)
            .map(|e| e.id())
            .collect();
        immediate.sort_unstable();
        assert_eq!(immediate, ["black_and_white", "invert", "polaroid"]);
        assert!(
            all.iter()
                .filter(|e| e.execution_mode() == ExecutionMode::Immediate)
                .all(|e| e.parameters().is_empty())
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn every_effect_runs_with_defaults_and_with_numeric_parameters_at_their_maximum_keeping_the_size() {
        let source = image(&[
            [10, 200, 90, 255],
            [250, 3, 77, 128],
            [0, 0, 0, 0],
            [128, 128, 128, 255],
        ]);
        // Defaults first, then the largest allowed numbers
        for effect in adjustments() {
            let defaults = effect
                .apply(
                    &source,
                    &resolve_values(effect.parameters(), None),
                    &EffectContext::new(false),
                )
                .unwrap();
            let max = oracle_support::cases(effect.as_ref())
                .into_iter()
                .find(|(name, _)| name == "max");
            let raw = max.map(|(_, values)| obj(&serde_json::Value::Object(values).to_string()));
            let high = effect
                .apply(
                    &source,
                    &resolve_values(effect.parameters(), raw.as_ref()),
                    &EffectContext::new(true),
                )
                .unwrap();
            assert_eq!((defaults.width(), defaults.height()), (4, 1), "{}", effect.id());
            assert_eq!((high.width(), high.height()), (4, 1), "{}", effect.id());
        }
    }
}

mod matrix {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn alpha_scales_the_alpha_channel_and_50_percent_of_255_rounds_half_to_even() {
        assert_eq!(
            run("alpha", r#"{"amount":50}"#, &[[100, 150, 200, 255]]),
            [[100, 150, 200, 128]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn brightness_adds_the_amount_as_a_fraction_of_255() {
        assert_eq!(
            run("brightness", r#"{"amount":20}"#, &[[100, 150, 200, 255]]),
            [[151, 201, 251, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn contrast_zero_is_the_identity_and_50_scales_by_2_25_around_mid_grey() {
        assert_eq!(
            run("contrast", r#"{"amount":0}"#, &[[100, 150, 200, 255]]),
            [[100, 150, 200, 255]]
        );
        // 100 * 2.25 - 0.625 * 255 = 65.625
        assert_eq!(
            run("contrast", r#"{"amount":50}"#, &[[100, 100, 100, 255]]),
            [[66, 66, 66, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn color_matrix_is_the_identity_by_default_and_rg_one_copies_green_into_red() {
        assert_eq!(run("color_matrix", "{}", &[[10, 20, 30, 40]]), [[10, 20, 30, 40]]);
        assert_eq!(
            run("color_matrix", r#"{"rr":0,"rg":1}"#, &[[10, 20, 30, 255]]),
            [[20, 20, 30, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn colorize_modulates_luma_with_the_color_and_below_100_percent_blends_with_the_original() {
        let orange = r#""color":{"r":255,"g":165,"b":0,"a":255}"#;
        assert_eq!(
            run(
                "colorize",
                &format!("{{{orange},\"strength\":100}}"),
                &[[255, 255, 255, 255]]
            ),
            [[255, 165, 0, 255]]
        );
        // 50 % uses paint alpha 127: g = 165*127/255 + 255*128/255 = 210.2, b = 128
        assert_eq!(
            run(
                "colorize",
                &format!("{{{orange},\"strength\":50}}"),
                &[[255, 255, 255, 255]]
            ),
            [[255, 210, 128, 255]]
        );
        // Zero strength changes nothing
        assert_eq!(
            run(
                "colorize",
                &format!("{{{orange},\"strength\":0}}"),
                &[[1, 2, 3, 4]]
            ),
            [[1, 2, 3, 4]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn cross_process_strength_zero_is_the_identity_and_100_uses_the_matrix() {
        assert_eq!(
            run("cross_process", r#"{"strength":0}"#, &[[100, 200, 50, 255]]),
            [[100, 200, 50, 255]]
        );
        let out = run("cross_process", r#"{"strength":100}"#, &[[100, 200, 50, 255]]);
        // r = (120 + 20 - 5) / 255 + 0.05 → 148; g saturates at 255
        assert_eq!([out[0][0], out[0][1]], [148, 255]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn gamma_uses_a_truncating_lookup_table() {
        // pow(64/255, 0.5) * 255 = 127.75 → 127
        assert_eq!(
            run("gamma", r#"{"amount":2}"#, &[[64, 255, 0, 200]]),
            [[127, 255, 0, 200]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn grayscale_full_strength_uses_rec_709_luma_and_50_percent_mixes_with_the_original() {
        assert_eq!(
            run("grayscale", r#"{"strength":100}"#, &[[100, 150, 200, 255]]),
            [[143, 143, 143, 255]]
        );
        assert_eq!(
            run("grayscale", r#"{"strength":50}"#, &[[100, 150, 200, 255]]),
            [[121, 146, 171, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn hue_rotates_180_degrees_through_the_matrix() {
        assert_eq!(
            run("hue", r#"{"amount":180}"#, &[[100, 50, 200, 255]]),
            [[43, 93, 0, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn invert_flips_the_color_channels_and_keeps_alpha() {
        assert_eq!(
            run("invert", "{}", &[[10, 20, 30, 255], [10, 20, 30, 77]]),
            [[245, 235, 225, 255], [245, 235, 225, 77]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn lomo_applies_the_matrix_at_the_center_where_the_vignette_is_still_zero() {
        assert_eq!(
            run("lomo", r#"{"strength":100}"#, &[[100, 100, 100, 255]]),
            [[135, 109, 80, 255]]
        );
        assert_eq!(
            run("lomo", r#"{"strength":0}"#, &[[100, 100, 100, 255]]),
            [[100, 100, 100, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn lomo_darkens_the_corners_of_a_larger_image_and_leaves_the_center_brighter() {
        let out = apply_effect(
            effect_catalog(),
            "lomo",
            &flat(21, 21, 200),
            Some(&obj(r#"{"strength":100}"#)),
            &EffectContext::new(false),
        )
        .unwrap()
        .unwrap();
        let at = |x: usize, y: usize| out.data()[(y * 21 + x) * 4];
        // Corners are the darkest, the center is untouched by the vignette
        assert!(at(0, 0) < at(10, 10));
        assert!(at(0, 0) < at(10, 0));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn polaroid_saturation_and_sepia_use_their_matrices() {
        assert_eq!(
            run("polaroid", "{}", &[[100, 100, 100, 255]]),
            [[131, 113, 145, 255]]
        );
        // Saturation -100 collapses to the 0.3086 / 0.6094 / 0.082 weighted grey
        assert_eq!(
            run("saturation", r#"{"amount":-100}"#, &[[100, 150, 200, 255]]),
            [[139, 139, 139, 255]]
        );
        assert_eq!(
            run("sepia", r#"{"strength":100}"#, &[[100, 100, 100, 255]]),
            [[135, 120, 94, 255]]
        );
        assert_eq!(
            run("sepia", r#"{"strength":0}"#, &[[100, 100, 100, 255]]),
            [[100, 100, 100, 255]]
        );
    }
}

mod per_pixel {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn auto_contrast_stretches_each_channel_between_its_clipped_extremes() {
        // Levels 50 and 200 become black and white, 100 lands at 85
        assert_eq!(
            run(
                "auto_contrast",
                r#"{"clip_percent":0}"#,
                &[[50, 50, 50, 255], [100, 100, 100, 255], [200, 200, 200, 255]]
            ),
            [[0, 0, 0, 255], [85, 85, 85, 255], [255, 255, 255, 255]]
        );
        // A flat image has nothing to stretch
        assert_eq!(
            run("auto_contrast", "{}", &[[9, 9, 9, 255], [9, 9, 9, 255]]),
            [[9, 9, 9, 255], [9, 9, 9, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn black_and_white_thresholds_the_luma_at_127_and_makes_the_pixel_opaque() {
        assert_eq!(
            run(
                "black_and_white",
                "{}",
                &[[200, 200, 200, 10], [127, 127, 127, 255]]
            ),
            [[255, 255, 255, 255], [0, 0, 0, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn channel_swap_exchanges_or_rotates_channels_per_mode_and_an_unknown_mode_is_the_default() {
        // Six modes, the last one unknown
        let one = [[1, 2, 3, 4]];
        assert_eq!(
            run("channel_swap", r#"{"mode":"RedGreen"}"#, &one),
            [[2, 1, 3, 4]]
        );
        assert_eq!(run("channel_swap", r#"{"mode":"RedBlue"}"#, &one), [[3, 2, 1, 4]]);
        assert_eq!(
            run("channel_swap", r#"{"mode":"GreenBlue"}"#, &one),
            [[1, 3, 2, 4]]
        );
        assert_eq!(
            run("channel_swap", r#"{"mode":"RotateRGB"}"#, &one),
            [[3, 1, 2, 4]]
        );
        assert_eq!(
            run("channel_swap", r#"{"mode":"RotateBGR"}"#, &one),
            [[2, 3, 1, 4]]
        );
        assert_eq!(run("channel_swap", r#"{"mode":"Nope"}"#, &one), [[2, 1, 3, 4]]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn clarity_detail_grows_beside_an_edge_and_zero_is_the_identity() {
        let context = EffectContext::new(false);
        // A step edge: left half dark grey, right half light grey, all opaque
        let mut data = Vec::new();
        // Each of the four rows gets the same step
        for _y in 0..4 {
            // Dark left half, light right half
            for x in 0..32 {
                // The column decides the grey
                data.extend_from_slice(if x < 16 {
                    &[100, 100, 100, 255]
                } else {
                    &[160, 160, 160, 255]
                });
            }
        }
        let edge = RgbaImage::new(32, 4, data).unwrap();
        let sharp = apply_effect(
            effect_catalog(),
            "clarity",
            &edge,
            Some(&obj(r#"{"amount":100}"#)),
            &context,
        )
        .unwrap()
        .unwrap();
        let (left, right) = (
            i32::from(sharp.data()[(32 + 15) * 4]),
            i32::from(sharp.data()[(32 + 16) * 4]),
        );
        assert!(right - left > 60, "{left} {right}");
        assert_eq!(run("clarity", r#"{"amount":0}"#, &[[1, 2, 3, 4]]), [[1, 2, 3, 4]]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn color_balance_shifts_midtones_toward_red_and_all_zero_is_the_identity() {
        assert_eq!(
            run(
                "color_balance",
                r#"{"mid_cyan_red":100}"#,
                &[[128, 128, 128, 255]]
            ),
            [[255, 128, 128, 255]]
        );
        assert_eq!(
            run("color_balance", "{}", &[[128, 64, 32, 255]]),
            [[128, 64, 32, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn dehaze_with_a_negative_amount_blends_every_pixel_into_the_atmospheric_color() {
        // The brightest pixel (200, 100, 50) defines the atmosphere; -100 replaces everything by it
        assert_eq!(
            run(
                "dehaze",
                r#"{"amount":-100}"#,
                &[[0, 0, 0, 255], [200, 100, 50, 255]]
            ),
            [[200, 100, 50, 255], [200, 100, 50, 255]]
        );
        assert_eq!(
            run("dehaze", r#"{"amount":0}"#, &[[5, 6, 7, 255]]),
            [[5, 6, 7, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn duotone_maps_black_to_the_shadow_color_and_white_to_the_highlight_color_and_blend_zero_keeps_the_image()
     {
        assert_eq!(
            run(
                "duotone_gradient_map",
                "{}",
                &[[0, 0, 0, 255], [255, 255, 255, 255]]
            ),
            [[24, 28, 78, 255], [255, 224, 132, 255]]
        );
        assert_eq!(
            run("duotone_gradient_map", r#"{"blend":0}"#, &[[10, 20, 30, 99]]),
            [[10, 20, 30, 99]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn exposure_doubles_per_stop_and_saturates() {
        assert_eq!(
            run("exposure", r#"{"amount":1}"#, &[[100, 50, 200, 255]]),
            [[200, 100, 255, 255]]
        );
        assert_eq!(
            run("exposure", r#"{"amount":-1}"#, &[[100, 50, 200, 255]]),
            [[50, 25, 100, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn film_emulation_neutral_settings_are_the_identity_and_fade_lifts_blacks() {
        let neutral = r#"{"tone_strength":0,"grain_amount":0,"fade_amount":0,"contrast_amount":100}"#;
        assert_eq!(
            run("film_emulation", neutral, &[[10, 20, 30, 255]]),
            [[10, 20, 30, 255]]
        );
        // fade 100: v * 0.65 + 0.06 → 100/255*0.65+0.06 = 0.3149 → 80; black → 15
        let faded = r#"{"tone_strength":0,"grain_amount":0,"fade_amount":100,"contrast_amount":100}"#;
        assert_eq!(
            run("film_emulation", faded, &[[100, 100, 100, 255], [0, 0, 0, 255]]),
            [[80, 80, 80, 255], [15, 15, 15, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn film_grain_is_deterministic_and_position_dependent() {
        let grain = r#"{"tone_strength":0,"grain_amount":100,"fade_amount":0,"contrast_amount":100}"#;
        let pair = [[128, 128, 128, 255], [128, 128, 128, 255]];
        let first = run("film_emulation", grain, &pair);
        assert_eq!(first, run("film_emulation", grain, &pair));
        // The two identical pixels get different noise
        assert_ne!(first[0], first[1]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn levels_remaps_the_input_range_to_the_output_range_and_swaps_an_inverted_output_range() {
        // 75 in [50, 150] → 0.25 → 63.75 → 64
        assert_eq!(
            run(
                "levels",
                r#"{"input_black":50,"input_white":150}"#,
                &[[75, 75, 75, 255]]
            ),
            [[64, 64, 64, 255]]
        );
        // An inverted output range (255 → 0) is swapped first, which makes the settings an identity
        assert_eq!(
            run(
                "levels",
                r#"{"output_black":255,"output_white":0}"#,
                &[[10, 20, 30, 255]]
            ),
            [[10, 20, 30, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn posterize_snaps_to_the_nearest_of_n_levels() {
        assert_eq!(
            run("posterize", r#"{"levels":2}"#, &[[100, 200, 128, 255]]),
            [[0, 255, 255, 255]]
        );
        assert_eq!(
            run("posterize", r#"{"levels":4}"#, &[[100, 100, 100, 255]]),
            [[85, 85, 85, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn replace_color_swaps_pixels_within_the_tolerance_of_the_target_comparing_alpha_too() {
        let values = r#"{"target_color":{"r":255,"g":255,"b":255,"a":255},"replace_color":{"r":0,"g":0,"b":0,"a":255},"tolerance":40}"#;
        // Tolerance 40 → 102 levels per channel: only the first pixel is close enough in all four channels
        assert_eq!(
            run(
                "replace_color",
                values,
                &[[250, 250, 250, 255], [100, 250, 250, 255], [250, 250, 250, 100]]
            ),
            [[0, 0, 0, 255], [100, 250, 250, 255], [250, 250, 250, 100]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn shadows_highlights_lift_dark_and_darken_bright_pixels() {
        assert_eq!(
            run("shadows_highlights", r#"{"shadows":100}"#, &[[0, 0, 0, 255]]),
            [[255, 255, 255, 255]]
        );
        assert_eq!(
            run(
                "shadows_highlights",
                r#"{"highlights":100}"#,
                &[[255, 255, 255, 255]]
            ),
            [[0, 0, 0, 255]]
        );
        assert_eq!(
            run("shadows_highlights", "{}", &[[9, 9, 9, 255]]),
            [[9, 9, 9, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn solarize_inverts_channels_above_the_threshold() {
        assert_eq!(
            run("solarize", r#"{"threshold":128}"#, &[[100, 200, 128, 255]]),
            [[100, 55, 128, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn split_toning_tints_shadows_and_leaves_black_and_white_where_soft_light_cannot_change_them() {
        assert_eq!(
            run("split_toning", r#"{"strength":50}"#, &[[51, 51, 51, 255]]),
            [[35, 36, 43, 255]]
        );
        assert_eq!(
            run(
                "split_toning",
                r#"{"strength":100}"#,
                &[[0, 0, 0, 255], [255, 255, 255, 255]]
            ),
            [[0, 0, 0, 255], [255, 255, 255, 255]]
        );
        assert_eq!(
            run("split_toning", r#"{"strength":0}"#, &[[51, 52, 53, 77]]),
            [[51, 52, 53, 77]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn temperature_tint_shift_red_and_blue_oppositely_and_green_with_the_tint() {
        assert_eq!(
            run(
                "temperature_tint",
                r#"{"temperature":100}"#,
                &[[100, 100, 100, 255]]
            ),
            [[164, 100, 36, 255]]
        );
        assert_eq!(
            run("temperature_tint", r#"{"tint":100}"#, &[[100, 100, 100, 255]]),
            [[84, 164, 84, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn threshold_uses_the_integer_luma_77_150_29_over_256() {
        assert_eq!(
            run(
                "threshold",
                r#"{"value":128}"#,
                &[[128, 128, 128, 40], [127, 127, 127, 255]]
            ),
            [[255, 255, 255, 40], [0, 0, 0, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn vibrance_boosts_dull_colors_more_than_saturated_ones_and_minus_100_desaturates() {
        assert_eq!(
            run(
                "vibrance",
                r#"{"amount":100}"#,
                &[[100, 100, 100, 255], [200, 100, 100, 255]]
            ),
            [[100, 100, 100, 255], [241, 80, 80, 255]]
        );
        assert_eq!(
            run("vibrance", r#"{"amount":-100}"#, &[[200, 100, 100, 255]]),
            [[133, 133, 133, 255]]
        );
    }
}

mod edges {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn every_adjustment_handles_a_single_pixel_at_the_minimum_and_maximum_of_each_parameter() {
        let source = image(&[[200, 100, 50, 255]]);
        // Defaults, minimum and maximum cases of every adjustment keep the 1x1 size and do not fail
        for effect in adjustments() {
            for (name, values) in oracle_support::cases(effect.as_ref()) {
                let result =
                    oracle_support::run_case(effect.id(), &source, &values, &EffectContext::new(false));
                let result = result.unwrap_or_else(|e| panic!("{}/{name}: {e}", effect.id()));
                assert_eq!(
                    (result.width(), result.height()),
                    (1, 1),
                    "{}/{name}",
                    effect.id()
                );
            }
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn dehaze_on_an_all_black_picture_does_not_blow_up_and_stays_black() {
        assert_eq!(
            run("dehaze", r#"{"amount":100}"#, &[[0, 0, 0, 255]]),
            [[0, 0, 0, 255]]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn the_source_picture_is_never_modified() {
        let source = image(&[[10, 20, 30, 255]]);
        let before = source.data().to_vec();
        let _ = apply_effect(
            effect_catalog(),
            "invert",
            &source,
            None,
            &EffectContext::new(false),
        )
        .unwrap();
        assert_eq!(source.data(), before.as_slice());
    }
}

mod oracle {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn matrix_and_table_adjustments_match_the_oracle_goldens() {
        // Float matrices may differ by one level on rare ties (ADR 0019); everything else is exact
        let failures =
            oracle_support::replay("adjustments", &oracle_support::ids("adjustments"), |_| (1, 0.001));
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
