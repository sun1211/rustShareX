//! Tests of the second half of the manipulation effects (R3-06 part 2): polar warp, resize canvas, resize image, ripple
//! refraction, the four rotations, rounded corners, scale, skew, symmetry, tile repeat, tile shuffle, twirl and wave
//! distortion. The `$TS` manipulations suite is ported case by case for these ids, plus a replay of the oracle goldens in
//! `fixtures/oracle/effects/manipulations` and edge cases (one pixel, zero and extreme parameters).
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
    EffectCategory, EffectContext, ExecutionMode, ImageEffect, ParamKind, apply_effect, effect_catalog,
    resolve_values,
};
use sx_raster::RgbaImage;

/// The 16 effects of this half, in alphabetical order of their ids.
const IDS: [&str; 16] = [
    "polar_warp",
    "resize_canvas",
    "resize_image",
    "ripple_refraction",
    "rotate_180",
    "rotate_90_clockwise",
    "rotate_90_counter_clockwise",
    "rotate_custom_angle",
    "rounded_corners",
    "scale",
    "skew",
    "symmetry",
    "tile_repeat",
    "tile_shuffle",
    "twirl",
    "wave_distortion",
];

/// A w x h picture whose red channel numbers the pixels 1.. (row-major, saturating), green = x, blue = y, opaque.
fn numbered(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // Fill: red = running number, green = column, blue = row
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[(y * width + x + 1).min(255) as u8, x as u8, y as u8, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// A picture of one colour.
fn flat(width: u32, height: u32, level: u8) -> RgbaImage {
    let mut data = vec![level; (width * height * 4) as usize];
    // Opaque
    for alpha in data.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// The (column, row) a source pixel at (x, y) came from, read from the green and blue channels.
fn origin(image: &RgbaImage, x: u32, y: u32) -> String {
    let at = ((y * image.width() + x) * 4) as usize;
    format!("{},{}", image.data()[at + 1], image.data()[at + 2])
}

/// One channel of every pixel.
fn channel(image: &RgbaImage, offset: usize) -> Vec<u8> {
    image.data().iter().skip(offset).step_by(4).copied().collect()
}

fn reds(image: &RgbaImage) -> Vec<u8> {
    channel(image, 0)
}

fn alphas(image: &RgbaImage) -> Vec<u8> {
    channel(image, 3)
}

/// Applies a catalog effect with raw values (resolved against its schema, like a preset would).
fn run(id: &str, values: &str, image: &RgbaImage) -> RgbaImage {
    apply_effect(
        effect_catalog(),
        id,
        image,
        Some(&obj(values)),
        &EffectContext::new(false),
    )
    .unwrap()
    .unwrap_or_else(|| panic!("{id} is not registered"))
}

/// The effect of an id.
fn effect(id: &str) -> std::sync::Arc<dyn ImageEffect> {
    effect_catalog()
        .get(id)
        .unwrap_or_else(|| panic!("{id} is not registered"))
        .clone()
}

mod catalog {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn lists_the_sixteen_effects_of_this_half_with_unique_ids_in_the_manipulations_category() {
        // Every id is registered in the manipulations category
        let mut seen: Vec<&str> = Vec::new();
        // One check per id
        for id in IDS {
            let found = effect(id);
            assert_eq!(found.category(), EffectCategory::Manipulations, "{id}");
            assert!(!seen.contains(&id), "{id} listed twice");
            seen.push(id);
        }
        // The immediate ones are exactly the three quarter and half turns of this half
        let mut immediate: Vec<&str> = IDS
            .iter()
            .copied()
            .filter(|id| effect(id).execution_mode() == ExecutionMode::Immediate)
            .collect();
        immediate.sort_unstable();
        assert_eq!(
            immediate,
            ["rotate_180", "rotate_90_clockwise", "rotate_90_counter_clockwise"]
        );
        // The commented-out 3D rotations are absent
        assert!(effect_catalog().get("rotate_3d").is_none());
        assert!(effect_catalog().get("rotate_3d_box").is_none());
    }

    /// Covers: [F-FX-01]
    #[test]
    fn every_effect_runs_with_defaults_and_with_numeric_parameters_at_their_maximum_returning_a_well_formed_image()
     {
        let source = numbered(12, 9);
        // Defaults then the largest allowed numbers (sizes may change for resize and rotate effects)
        for id in IDS {
            let effect = effect(id);
            let mut maxima = String::from("{");
            // The numeric parameters up to 1000 go to their maximum
            for param in effect.parameters() {
                // Only the bounded kinds have a maximum
                let maximum = match &param.kind {
                    ParamKind::IntSlider(s) | ParamKind::FloatSlider(s) => Some(s.maximum),
                    ParamKind::IntNumeric(n) | ParamKind::DoubleNumeric(n) => Some(n.maximum),
                    _ => None,
                };
                // Only bounded parameters of a sensible size
                if let Some(value) = maximum.filter(|m| *m <= 1000.0) {
                    maxima.push_str(&format!("\"{}\":{value},", param.key));
                }
            }
            maxima.push('}');
            let maxima = maxima.replace(",}", "}");
            // One run per raw set
            for raw in ["{}", maxima.as_str()] {
                let resolved = resolve_values(effect.parameters(), Some(&obj(raw)));
                let result = effect
                    .apply(&source, &resolved, &EffectContext::new(false))
                    .unwrap();
                assert!(
                    result.width() > 0
                        && result.height() > 0
                        && result.data().len() == (result.width() * result.height() * 4) as usize,
                    "{id} {raw}"
                );
            }
        }
    }
}

mod rotating_and_resizing {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn half_turn_moves_pixels_exactly() {
        assert_eq!(
            reds(&run("rotate_180", "{}", &numbered(2, 3))),
            [6, 5, 4, 3, 2, 1]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn quarter_turns_swap_the_dimensions_and_turn_the_right_way() {
        // A 2x3 picture numbered 1..6; each quarter turn is an exact pixel permutation
        let source = numbered(2, 3);
        let cw = run("rotate_90_clockwise", "{}", &source);
        assert_eq!(
            (cw.width(), cw.height(), reds(&cw)),
            (3, 2, vec![5, 3, 1, 6, 4, 2])
        );
        let ccw = run("rotate_90_counter_clockwise", "{}", &source);
        assert_eq!(
            (ccw.width(), ccw.height(), reds(&ccw)),
            (3, 2, vec![2, 4, 6, 1, 3, 5])
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn custom_rotation_multiples_of_90_turn_exactly_other_angles_grow_the_canvas_and_auto_resize_off_clips() {
        let source = numbered(2, 3);
        assert_eq!(
            reds(&run("rotate_custom_angle", r#"{"angle":90}"#, &source)),
            [5, 3, 1, 6, 4, 2]
        );
        assert_eq!(
            reds(&run("rotate_custom_angle", r#"{"angle":-90}"#, &source)),
            [2, 4, 6, 1, 3, 5]
        );
        assert_eq!(
            reds(&run("rotate_custom_angle", r#"{"angle":180}"#, &source)),
            [6, 5, 4, 3, 2, 1]
        );
        assert_eq!(
            reds(&run("rotate_custom_angle", r#"{"angle":0}"#, &source)),
            [1, 2, 3, 4, 5, 6]
        );
        // 45 degrees of a 10x10 square needs ceil(10 * sqrt(2)) = 15 pixels each way
        let square = numbered(10, 10);
        let turned = run("rotate_custom_angle", r#"{"angle":45}"#, &square);
        assert_eq!((turned.width(), turned.height()), (15, 15));
        // The corners of the grown canvas are empty
        assert_eq!(alphas(&turned)[0], 0);
        // Without auto resize the canvas stays 10x10 and the corners are cut off
        let clipped = run(
            "rotate_custom_angle",
            r#"{"angle":45,"auto_resize":false}"#,
            &square,
        );
        assert_eq!(
            (clipped.width(), clipped.height(), alphas(&clipped)[0]),
            (10, 10, 0)
        );
        assert_eq!(alphas(&clipped)[5 * 10 + 5], 255);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn resize_canvas_adds_margins_in_the_background_color_and_removes_them_when_negative() {
        let grown = run(
            "resize_canvas",
            r#"{"left":1,"top":1,"right":1,"bottom":0,"background_color":{"r":9,"g":8,"b":7,"a":255}}"#,
            &numbered(2, 2),
        );
        assert_eq!((grown.width(), grown.height()), (4, 3));
        assert_eq!(&grown.data()[..4], [9, 8, 7, 255]);
        assert_eq!(reds(&grown)[4 + 1], 1);
        // A negative margin crops
        let cut = run("resize_canvas", r#"{"left":-1}"#, &numbered(3, 1));
        assert_eq!((cut.width(), reds(&cut)), (2, vec![2, 3]));
        // A result with no pixels leaves the image alone
        assert_eq!(run("resize_canvas", r#"{"left":-5}"#, &numbered(3, 1)).width(), 3);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn resize_and_scale_use_the_originals_target_size_rules_and_keep_flat_colors_flat() {
        let source = flat(8, 4, 77);
        let half = run(
            "resize_image",
            r#"{"width":4,"maintain_aspect_ratio":true}"#,
            &source,
        );
        assert_eq!((half.width(), half.height()), (4, 2));
        assert!(reds(&half).iter().all(|v| *v == 77));
        // Both dimensions with the aspect ratio kept: the result covers the requested box (the larger ratio wins)
        let covered = run(
            "resize_image",
            r#"{"width":4,"height":4,"maintain_aspect_ratio":true}"#,
            &source,
        );
        assert_eq!((covered.width(), covered.height()), (8, 4));
        // Free resize with one dimension zero keeps that dimension
        let freed = run("resize_image", r#"{"width":3}"#, &source);
        assert_eq!((freed.width(), freed.height()), (3, 4));
        // Scale: 50 % wide, height follows
        let scaled = run(
            "scale",
            r#"{"width_percentage":50,"height_percentage":0}"#,
            &source,
        );
        assert_eq!((scaled.width(), scaled.height()), (4, 2));
        assert_eq!(
            run(
                "scale",
                r#"{"width_percentage":0,"height_percentage":0}"#,
                &source
            )
            .width(),
            8
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn catmull_rom_resizing_is_exact_for_a_1_to_1_size_and_interpolates_between_pixels_when_enlarging() {
        let ramp = numbered(4, 1);
        assert_eq!(
            reds(&run("resize_image", r#"{"width":4,"height":1}"#, &ramp)),
            [1, 2, 3, 4]
        );
        let doubled = reds(&run("resize_image", r#"{"width":8,"height":1}"#, &ramp));
        // A smooth ramp stays monotonic and between the original extremes
        assert!(doubled.windows(2).all(|pair| pair[1] >= pair[0]));
        assert_eq!((doubled[0], doubled[7]), (1, 4));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn skew_shifts_rows_by_the_tangent_of_the_angle_and_grows_the_canvas() {
        let skewed = run("skew", r#"{"horizontally":45}"#, &numbered(4, 4));
        assert_eq!((skewed.width(), skewed.height()), (8, 4));
        let red = |x: u32, y: u32| skewed.data()[((y * skewed.width() + x) * 4) as usize];
        let alpha = |x: u32, y: u32| skewed.data()[((y * skewed.width() + x) * 4 + 3) as usize];
        // Top row stays; on the bottom row the first source pixel sits 3 pixels to the right and the space left of it is empty
        assert_eq!(red(0, 0), 1);
        assert_eq!((red(3, 3), alpha(2, 3)), (13, 0));
        assert_eq!(run("skew", "{}", &numbered(2, 2)).width(), 2);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn rounded_corners_make_the_corners_transparent_and_keep_the_middle_of_the_edges_opaque() {
        let solid = flat(10, 10, 100);
        let a = alphas(&run("rounded_corners", r#"{"corner_radius":5}"#, &solid));
        assert_eq!([a[0], a[9], a[90], a[99]], [0, 0, 0, 0]);
        // A pixel on the arc is partially covered
        assert!(a[11] > 0 && a[11] < 255);
        // With a smaller radius the middle of each edge is untouched
        let small = alphas(&run("rounded_corners", r#"{"corner_radius":3}"#, &solid));
        assert_eq!([small[5], small[50], small[55], small[94]], [255, 255, 255, 255]);
        // Radius 0 changes nothing
        assert!(
            alphas(&run("rounded_corners", r#"{"corner_radius":0}"#, &solid))
                .iter()
                .all(|v| *v == 255)
        );
    }
}

mod mirrored_and_tiled_layouts {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn symmetry_mirrors_the_chosen_half_onto_the_other() {
        // A 4x1 row (and below a 1x4 column) so each direction is one line of pixels
        let row = numbered(4, 1);
        assert_eq!(
            reds(&run("symmetry", r#"{"direction":"LeftToRight"}"#, &row)),
            [1, 2, 2, 1]
        );
        assert_eq!(
            reds(&run("symmetry", r#"{"direction":"RightToLeft"}"#, &row)),
            [4, 3, 3, 4]
        );
        let column = numbered(1, 4);
        assert_eq!(
            reds(&run("symmetry", r#"{"direction":"TopToBottom"}"#, &column)),
            [1, 2, 2, 1]
        );
        assert_eq!(
            reds(&run("symmetry", r#"{"direction":"BottomToTop"}"#, &column)),
            [4, 3, 3, 4]
        );
    }

    /// Covers: [F-FX-01]
    #[test]
    fn tile_repeat_draws_a_scaled_copy_of_the_image_in_every_cell() {
        let tiled = run("tile_repeat", r#"{"columns":2,"rows":2}"#, &numbered(4, 4));
        let at = |x: usize, y: usize| tiled.data()[(y * 4 + x) * 4];
        // Nearest sampling of the 4x4 source into 2x2 tiles picks the source pixels (1,1) (3,1) (1,3) (3,3)
        assert_eq!([at(0, 0), at(1, 0), at(0, 1), at(1, 1)], [6, 8, 14, 16]);
        assert_eq!([at(2, 0), at(0, 2), at(3, 3)], [6, 6, 16]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn tile_shuffle_rearranges_the_tiles_deterministically_without_losing_any() {
        // 2x2 tiles of one pixel each: the four values must all still be present, in the order the seeded shuffle gives
        let shuffled = run(
            "tile_shuffle",
            r#"{"columns":2,"rows":2,"gap":0}"#,
            &numbered(2, 2),
        );
        // Reference: Fisher-Yates with xorshift32, seed 42 (same steps as the original)
        let mut indices = [0usize, 1, 2, 3];
        let mut rng: i32 = 42;
        // Same steps as the original: xorshift32 state, modulo the remaining count
        for i in (1..4).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let j = ((rng & 0x7fff_ffff) as usize) % (i + 1);
            indices.swap(i, j);
        }
        let expected: Vec<u8> = indices.iter().map(|i| *i as u8 + 1).collect();
        assert_eq!(reds(&shuffled), expected);
        let mut sorted = reds(&shuffled);
        sorted.sort_unstable();
        assert_eq!(sorted, [1, 2, 3, 4]);
        // A gap paints the gap color between tiles: 4x4 image, 2x2 tiles, gap 2 leaves a 1 px border inside each tile
        let gapped = run(
            "tile_shuffle",
            r#"{"columns":2,"rows":2,"gap":2,"gap_color":{"r":5,"g":6,"b":7,"a":255}}"#,
            &numbered(4, 4),
        );
        assert_eq!(&gapped.data()[..4], [5, 6, 7, 255]);
    }
}

mod distortions {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn wave_distortion_moves_rows_by_the_truncated_sine_and_leaves_empty_space() {
        let waved = run(
            "wave_distortion",
            r#"{"amplitude":10,"wavelength":40,"direction":"Horizontal"}"#,
            &numbered(40, 40),
        );
        let at = |x: usize, y: usize| waved.data()[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4].to_vec();
        // Row 10: sin(pi/2) = 1 -> offset +10 -> pixel 0 shows source column 10, the last 10 columns fall outside
        assert_eq!(at(0, 10), [255, 10, 10, 255]);
        assert_eq!(at(35, 10)[3], 0);
        // Row 0: sin(0) = 0 -> unchanged
        assert_eq!(at(7, 0), [8, 7, 0, 255]);
    }

    /// Covers: [F-FX-01]
    #[test]
    fn twirl_keeps_the_center_and_everything_outside_the_radius_and_moves_pixels_inside() {
        let source = numbered(21, 21);
        let twirled = run("twirl", r#"{"angle":90,"radius_percentage":50}"#, &source);
        assert_eq!(origin(&twirled, 10, 10), "10,10");
        assert_eq!(origin(&twirled, 0, 0), "0,0");
        // A point halfway to the radius samples from a rotated position
        assert_ne!(origin(&twirled, 15, 10), "15,10");
        assert_eq!(reds(&run("twirl", r#"{"angle":0}"#, &source)), reds(&source));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn ripple_refraction_with_zero_amplitude_returns_the_image_unchanged_and_moves_pixels_otherwise() {
        let source = numbered(9, 9);
        assert_eq!(
            reds(&run("ripple_refraction", r#"{"amplitude":0}"#, &source)),
            reds(&source)
        );
        let rippled = run(
            "ripple_refraction",
            r#"{"amplitude":6,"wavelength":8}"#,
            &numbered(21, 21),
        );
        // The center stays, the ring around it moves
        assert_eq!(origin(&rippled, 10, 10), "10,10");
        assert!((1..10).any(|d| origin(&rippled, 10 + d, 10) != format!("{},10", 10 + d)));
    }

    /// Covers: [F-FX-01]
    #[test]
    fn polar_warp_produces_same_size_images_and_polar_to_cartesian_is_transparent_outside_the_disc() {
        let source = numbered(30, 30);
        let flattened = run("polar_warp", r#"{"mode":"PolarToCartesian"}"#, &source);
        assert_eq!((flattened.width(), flattened.height()), (30, 30));
        // Outside the disc the polar-to-Cartesian result is transparent
        assert_eq!(flattened.data()[3], 0);
        // The center of the disc is sampled
        assert_eq!(alphas(&flattened)[15 * 30 + 15], 255);
        let wrapped = run("polar_warp", "{}", &source);
        assert_eq!((wrapped.width(), wrapped.height()), (30, 30));
        // Row 0 is the radius 0 ring: every pixel samples the center of the disc
        assert_eq!(&wrapped.data()[..4], &wrapped.data()[4..8]);
    }
}

mod edge_cases {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn a_one_pixel_picture_survives_every_effect_with_defaults_minimum_and_maximum_values() {
        let source = numbered(1, 1);
        // Every effect of this half
        for id in IDS {
            let effect = effect(id);
            // The bounded parameters at their minimum, and (when small enough) at their maximum
            for pick_max in [false, true] {
                let mut raw = Vec::new();
                // Collect the bounded parameters
                for param in effect.parameters() {
                    // Only the slider and numeric kinds have bounds
                    let bounds = match &param.kind {
                        ParamKind::IntSlider(s) | ParamKind::FloatSlider(s) => Some((s.minimum, s.maximum)),
                        ParamKind::IntNumeric(n) | ParamKind::DoubleNumeric(n) => {
                            Some((n.minimum, n.maximum))
                        }
                        _ => None,
                    };
                    // Only bounded parameters; sizes above 1000 would allocate gigabytes
                    if let Some((lo, hi)) = bounds {
                        let value = if pick_max { hi } else { lo };
                        // Skip the huge canvases
                        if value.abs() <= 1000.0 {
                            raw.push(format!("\"{}\":{value}", param.key));
                        }
                    }
                }
                let result = run(id, &format!("{{{}}}", raw.join(",")), &source);
                assert!(result.width() > 0 && result.height() > 0, "{id}");
                assert_eq!(
                    result.data().len(),
                    (result.width() * result.height() * 4) as usize,
                    "{id}"
                );
            }
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn zero_strength_settings_return_the_picture_unchanged() {
        let source = numbered(9, 7);
        let same = reds(&source);
        // Each effect with its neutral setting
        for (id, values) in [
            ("rounded_corners", r#"{"corner_radius":0}"#),
            ("twirl", r#"{"angle":0}"#),
            ("wave_distortion", r#"{"amplitude":0}"#),
            ("skew", "{}"),
            ("scale", r#"{"width_percentage":0,"height_percentage":0}"#),
            ("resize_canvas", "{}"),
            ("rotate_custom_angle", "{}"),
            ("ripple_refraction", r#"{"amplitude":0}"#),
        ] {
            assert_eq!(reds(&run(id, values, &source)), same, "{id}");
        }
    }

    /// Covers: [F-FX-01]
    #[test]
    fn unchanged_results_are_new_pictures_the_source_is_never_modified() {
        let source = numbered(4, 4);
        let before = source.data().to_vec();
        // Two effects that draw into a copy
        run("tile_shuffle", r#"{"columns":4,"rows":4,"gap":3}"#, &source);
        run("symmetry", r#"{"direction":"RightToLeft"}"#, &source);
        // The source bytes are untouched
        assert_eq!(source.data(), before);
    }
}

mod golden_replay {
    use super::*;

    /// Covers: [F-FX-01]
    #[test]
    fn every_golden_case_of_the_sixteen_effects_matches_within_delta_1_on_at_most_a_tenth_of_a_percent_of_pixels()
     {
        let only: Vec<String> = IDS.iter().map(|id| (*id).to_owned()).collect();
        // Every case of the exporter: default, minimum, maximum, each enum option and each flipped checkbox
        let failures = oracle_support::replay("manipulations", &only, |_| (1, 0.001));
        assert!(
            failures.is_empty(),
            "{} mismatches:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
