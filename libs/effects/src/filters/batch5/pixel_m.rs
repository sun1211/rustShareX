//! Filter batch 5, part B: SurfaceBlur, TVStatic, ThermalVision, TiltShift.
//!
//! Original: `ImageEffects/Filters/{SurfaceBlur, TVStatic, ThermalVision, TiltShift}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-m.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![surface_blur(), tv_static(), thermal_vision(), tilt_shift()]
}

/// Edge-preserving blur: neighbours of a similar colour are averaged in, the closer in colour the heavier.
fn surface_blur() -> Arc<dyn ImageEffect> {
    fx(
        "surface_blur",
        "Surface blur",
        "waves",
        "Blurs while preserving edges based on color similarity.",
        vec![
            islider("radius", "Radius", 1.0, 8.0, 3.0),
            islider("threshold", "Threshold", 1.0, 100.0, 24.0),
        ],
        |image, v, _| {
            let radius = clamp(n(v, "radius"), 1.0, 8.0) as i64;
            let threshold = clamp(n(v, "threshold"), 1.0, 100.0);
            let threshold_sum = threshold * 3.0;
            let weight_scale = 0.65 / threshold_sum.max(1.0);
            let w = width_of(image) as i64;
            // Every pixel is averaged with the neighbours whose colour is close to its own
            map_pixels(image, |c, p| {
                let (x, y) = (p as i64 % w, p as i64 / w);
                let (mut sr, mut sg, mut sb, mut sa, mut sw) = (c.r, c.g, c.b, c.a, 1.0);
                // The (2r+1)^2 window without the centre, clamped at the borders
                for ky in -radius..=radius {
                    for kx in -radius..=radius {
                        // The centre is already counted
                        if kx == 0 && ky == 0 {
                            continue;
                        }
                        let nb = pixel_clamped(image, x + kx, y + ky);
                        let delta = (nb.r - c.r).abs() + (nb.g - c.g).abs() + (nb.b - c.b).abs();
                        // Too different: it does not take part
                        if delta > threshold_sum {
                            continue;
                        }
                        let weight = 1.0 - delta * weight_scale;
                        sr += nb.r * weight;
                        sg += nb.g * weight;
                        sb += nb.b * weight;
                        sa += nb.a * weight;
                        sw += weight;
                    }
                }
                let inv = 1.0 / sw.max(0.0001);
                px(sr * inv, sg * inv, sb * inv, sa * inv)
            })
        },
    )
}

/// Black-and-white TV static blended over the picture (`System.Random(42)`: the same static on every run).
fn tv_static() -> Arc<dyn ImageEffect> {
    fx(
        "tv_static",
        "TV static",
        "tv",
        "Blends black-and-white TV static noise over the image.",
        vec![fslider("amount", "Amount", 0.0, 100.0, 40.0)],
        |image, v, _| {
            let blend = clamp(n(v, "amount") / 100.0, 0.0, 1.0);
            // No static
            if blend <= 0.0 {
                return Ok(image.clone());
            }
            let mut random = DotNetRandom::new(42);
            // One gray noise value per pixel, mixed in per channel (the byte cast truncates)
            map_pixels(image, |c, _| {
                let noise = random.next_below(256) as f64;
                let mix = |channel: f64| (channel + (noise - channel) * blend).trunc();
                px(mix(c.r), mix(c.g), mix(c.b), c.a)
            })
        },
    )
}

/// The thermal ramp: dark blue, blue, cyan, aqua, yellow, orange, white, with the stop positions.
const THERMAL_STOPS: [(f64, [f64; 3]); 7] = [
    (0.0, [0.0, 0.0, 52.0]),
    (0.2, [0.0, 34.0, 170.0]),
    (0.4, [0.0, 160.0, 255.0]),
    (0.6, [0.0, 255.0, 210.0]),
    (0.76, [255.0, 255.0, 0.0]),
    (0.9, [255.0, 80.0, 0.0]),
    (1.0, [255.0, 255.0, 255.0]),
];

/// Original: SampleThermalGradient — piecewise linear between the stops, bytes rounded per segment.
fn thermal_color(t: f64) -> [f64; 3] {
    let x = clamp(t, 0.0, 1.0);
    // Find the segment that contains x
    for i in 1..THERMAL_STOPS.len() {
        let (p1, c1) = THERMAL_STOPS[i];
        // The first stop at or beyond x ends the search
        if x <= p1 {
            let (p0, c0) = THERMAL_STOPS[i - 1];
            let k = (x - p0) / (p1 - p0);
            // Linear interpolation between the two surrounding colour stops.
            return [
                clamp_to_byte(lerp(c0[0], c1[0], k)),
                clamp_to_byte(lerp(c0[1], c1[1], k)),
                clamp_to_byte(lerp(c0[2], c1[2], k)),
            ];
        }
    }
    [255.0, 255.0, 255.0]
}

/// Luminance mapped to a thermal colour gradient.
fn thermal_vision() -> Arc<dyn ImageEffect> {
    fx(
        "thermal_vision",
        "Thermal vision",
        "thermometer_sun",
        "Maps image luminance to a thermal color gradient.",
        vec![
            islider("levels", "Levels", 3.0, 16.0, 8.0),
            fslider("contrast", "Contrast", 50.0, 200.0, 135.0),
            fslider("glow", "Glow", 0.0, 100.0, 28.0),
            fslider("blend", "Blend", 0.0, 100.0, 100.0),
            bparam("invert", "Invert", false),
        ],
        |image, v, _| {
            let levels = clamp(n(v, "levels"), 3.0, 16.0);
            let contrast = clamp(n(v, "contrast"), 50.0, 200.0) / 100.0;
            let glow = clamp(n(v, "glow"), 0.0, 100.0) / 100.0;
            let blend = clamp(n(v, "blend"), 0.0, 100.0) / 100.0;
            let invert = b(v, "invert");
            // Every pixel maps its (contrast stretched) luminance, quantized to the number of levels, onto the ramp
            map_pixels(image, |c, _| {
                let mut lum = clamp(
                    ((0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) / 255.0 - 0.5) * contrast + 0.5,
                    0.0,
                    1.0,
                );
                // Invert flips hot and cold
                if invert {
                    lum = 1.0 - lum;
                }
                let quantized = (lum * (levels - 1.0)).round_ties_even() / (levels - 1.0).max(1.0);
                let thermal = thermal_color(quantized);
                let glow_boost = glow * quantized.powf(2.2);
                px(
                    lerp(c.r, thermal[0] + thermal[0] * glow_boost * 0.2, blend),
                    lerp(c.g, thermal[1] + thermal[1] * glow_boost * 0.25, blend),
                    lerp(c.b, thermal[2] + thermal[2] * glow_boost * 0.35, blend),
                    c.a,
                )
            })
        },
    )
}

/// Selective focus: a linear or radial in-focus zone with the rest blurred, and more saturation in focus.
fn tilt_shift() -> Arc<dyn ImageEffect> {
    fx(
        "tilt_shift",
        "Tilt-shift",
        "focus",
        "Simulates a tilt-shift lens with selective focus.",
        vec![
            eparam(
                "mode",
                "Mode",
                "Linear",
                &[("Linear", "Linear"), ("Radial", "Radial")],
            ),
            fslider("blur_radius", "Blur radius", 0.0, 30.0, 12.0),
            fslider("focus_size", "Focus size", 5.0, 90.0, 30.0),
            fslider("focus_position_x", "Focus position X", 0.0, 100.0, 50.0),
            fslider("focus_position_y", "Focus position Y", 0.0, 100.0, 50.0),
            fslider("falloff", "Falloff", 1.0, 60.0, 24.0),
            fslider("saturation_boost", "Saturation boost", 0.0, 100.0, 35.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let blur = clamp(n(v, "blur_radius"), 0.0, 30.0);
            let focus_size = clamp(n(v, "focus_size"), 5.0, 90.0) / 100.0;
            let cx = (clamp(n(v, "focus_position_x"), 0.0, 100.0) / 100.0) * (w as f64 - 1.0);
            let cy = (clamp(n(v, "focus_position_y"), 0.0, 100.0) / 100.0) * (h as f64 - 1.0);
            let falloff = clamp(n(v, "falloff"), 1.0, 60.0) / 100.0;
            let saturation = clamp(n(v, "saturation_boost"), 0.0, 100.0) / 100.0;
            let radial = s(v, "mode") == "Radial";
            // A positive blur radius selects the blurred source, otherwise the original.
            let blurred = if blur > 0.01 {
                blur_image(image, blur, blur)?
            } else {
                image.clone()
            };
            let min_dimension = w.min(h) as f64;
            let focus_half_linear = h as f64 * focus_size * 0.5;
            let focus_radius_radial = min_dimension * focus_size * 0.5;
            let falloff_linear = (h as f64 * falloff).max(1.0);
            let falloff_radial = (min_dimension * falloff).max(1.0);
            // Every pixel: the mask is 0 in the focus area and 1 far from it
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                // Radial mode measures from the centre, linear mode along one axis.
                let mask = if radial {
                    let distance = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
                    smooth_step(
                        focus_radius_radial,
                        focus_radius_radial + falloff_radial,
                        distance,
                    )
                } else {
                    smooth_step(
                        focus_half_linear,
                        focus_half_linear + falloff_linear,
                        (y - cy).abs(),
                    )
                };
                let bl = pixel_at(&blurred, p);
                let (mut r, mut g, mut b) = (
                    lerp(c.r, bl.r, mask),
                    lerp(c.g, bl.g, mask),
                    lerp(c.b, bl.b, mask),
                );
                let boost = saturation * (1.0 - mask * 0.7);
                // The in-focus area gets more saturated
                if boost > 0.0 {
                    let gray = (r + g + b) / 3.0;
                    let factor = 1.0 + boost;
                    r = gray + (r - gray) * factor;
                    g = gray + (g - gray) * factor;
                    b = gray + (b - gray) * factor;
                }
                px(r, g, b, c.a)
            })
        },
    )
}
