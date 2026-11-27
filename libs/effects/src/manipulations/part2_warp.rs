//! Distortion manipulations of the second half (polar warp, ripple refraction) and the list of the whole second half.
//! Original: `ImageEffects/Manipulations/{PolarWarp, RippleRefraction}ImageEffect.cs`. Ported from:
//! `$TS manipulations/warp-effects.ts`.

use super::part1_pixels::{
    CLEAR, Pixel, generate_image, percentage_to_x, percentage_to_y, pixel_at, sample_clamped, wrap_angle,
};
use crate::adjustments::SLIDER;
use crate::adjustments::pixels::clamp;
use crate::helpers::{num, str_of};
use crate::{EffectError, EffectParam, ImageEffect, bool_param, enum_param, float_slider};
use std::sync::Arc;
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// Original: SampleTransparent — transparent outside [0, size - 1], bilinear inside.
fn sample_transparent(image: &RgbaImage, x: f64, y: f64) -> Pixel {
    // Outside the pixel grid there is nothing to sample
    if x < 0.0 || x > f64::from(image.width()) - 1.0 || y < 0.0 || y > f64::from(image.height()) - 1.0 {
        return CLEAR;
    }
    sample_clamped(image, x, y)
}

/// Original: PolarWarpImageEffect — converts between Cartesian and polar coordinates.
fn polar_warp(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (image.width(), image.height());
    let to_polar = str_of(v, "mode") == "CartesianToPolar";
    let radius_scale = clamp(num(v, "radius_scale"), 20.0, 200.0) / 100.0;
    let rotation = num(v, "rotation") * (std::f64::consts::PI / 180.0);
    let center_x = percentage_to_x(width, num(v, "center_x_percentage"));
    let center_y = percentage_to_y(height, num(v, "center_y_percentage"));
    let max_radius = f64::from(width - 1).min(f64::from(height - 1)) * 0.5 * radius_scale;
    // Degenerate radius: unchanged
    if max_radius <= 0.5 {
        return Ok(image.clone());
    }
    let width_range = f64::from(width - 1).max(1.0);
    let height_range = f64::from(height - 1).max(1.0);
    let two_pi = std::f64::consts::PI * 2.0;
    generate_image(width, height, |x, y| {
        let (x, y) = (x as f64, y as f64);
        // Rectangle → disc: x is the angle, y the radius
        if to_polar {
            let polar_angle = (x / width_range) * two_pi + rotation;
            let radius = (y / height_range) * max_radius;
            // The sampled position on the disc
            return sample_transparent(
                image,
                center_x + polar_angle.cos() * radius,
                center_y + polar_angle.sin() * radius,
            );
        }
        // Disc → rectangle: outside the disc is transparent
        let dx = x - center_x;
        let dy = y - center_y;
        let distance = (dx * dx + dy * dy).sqrt();
        // Outside the disc everything is transparent
        if distance > max_radius {
            return CLEAR;
        }
        let angle = wrap_angle(dy.atan2(dx) - rotation);
        sample_clamped(
            image,
            (angle / two_pi) * width_range,
            (distance / max_radius) * height_range,
        )
    })
}

/// Original: RippleRefractionImageEffect — concentric waves displace the sampling distance.
fn ripple_refraction(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let amplitude = clamp(num(v, "amplitude"), 0.0, 80.0);
    // Almost flat water: unchanged
    if amplitude <= 0.01 {
        return Ok(image.clone());
    }
    let wavelength = clamp(num(v, "wavelength"), 4.0, 400.0);
    let phase_radians = num(v, "phase") * (std::f64::consts::PI / 180.0);
    let refraction01 = clamp(num(v, "refraction"), 0.0, 100.0) / 100.0;
    let center_x = percentage_to_x(image.width(), num(v, "center_x_percentage"));
    let center_y = percentage_to_y(image.height(), num(v, "center_y_percentage"));
    let wave_scale = (std::f64::consts::PI * 2.0) / wavelength;
    let width = image.width() as usize;
    generate_image(image.width(), image.height(), |x, y| {
        let dx = x as f64 - center_x;
        let dy = y as f64 - center_y;
        let distance = (dx * dx + dy * dy).sqrt();
        // The center itself does not move
        if distance <= 0.0001 {
            return pixel_at(image, y as usize * width + x as usize);
        }
        let wave_phase = distance * wave_scale + phase_radians;
        let sample_distance =
            distance + wave_phase.sin() * amplitude + wave_phase.cos() * amplitude * refraction01 * 0.35;
        let ratio = sample_distance / distance;
        sample_clamped(image, center_x + dx * ratio, center_y + dy * ratio)
    })
}

/// The two distortions of this file.
fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // The enum defaults are valid by construction; a failing builder would only drop its effect (the catalog test counts)
    let mode = enum_param(
        "mode",
        "Mode",
        "CartesianToPolar",
        &[
            ("Cartesian to polar", "CartesianToPolar"),
            ("Polar to Cartesian", "PolarToCartesian"),
        ],
        None,
    )
    .unwrap_or_else(|_| bool_param("mode", "Mode", false, None));
    let polar_params: Vec<EffectParam> = vec![
        mode,
        float_slider("rotation", "Rotation", -360.0, 360.0, 0.0, &SLIDER),
        float_slider("radius_scale", "Radius scale", 20.0, 200.0, 100.0, &SLIDER),
        float_slider("center_x_percentage", "Center X %", 0.0, 100.0, 50.0, &SLIDER),
        float_slider("center_y_percentage", "Center Y %", 0.0, 100.0, 50.0, &SLIDER),
    ];
    vec![
        super::part2_layout::define(
            "polar_warp",
            "Polar warp",
            "orbit",
            "Converts between Cartesian and polar coordinate systems.",
            polar_params,
            polar_warp,
        ),
        super::part2_layout::define(
            "ripple_refraction",
            "Ripple refraction",
            "waves",
            "Applies a ripple refraction distortion effect.",
            vec![
                float_slider("amplitude", "Amplitude", 0.0, 80.0, 12.0, &SLIDER),
                float_slider("wavelength", "Wavelength", 4.0, 400.0, 32.0, &SLIDER),
                float_slider("phase", "Phase", -360.0, 360.0, 0.0, &SLIDER),
                float_slider("refraction", "Refraction", 0.0, 100.0, 35.0, &SLIDER),
                float_slider("center_x_percentage", "Center X %", 0.0, 100.0, 50.0, &SLIDER),
                float_slider("center_y_percentage", "Center Y %", 0.0, 100.0, 50.0, &SLIDER),
            ],
            ripple_refraction,
        ),
    ]
}

/// The 16 effects of the second half in alphabetical order of their ids (R3-06 part 2).
pub(crate) fn part2() -> Vec<Arc<dyn ImageEffect>> {
    let mut all = effects();
    all.extend(super::part2_layout::effects());
    // Alphabetical order of the ids, as the catalog lists them
    all.sort_by(|a, b| a.id().cmp(b.id()));
    all
}
