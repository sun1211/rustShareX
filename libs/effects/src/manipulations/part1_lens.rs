//! Radial and wave distortions: cylinder wrap, fisheye lens, fold crease warp, glass sphere, kaleidoscope, liquify push /
//! smudge, pinch / bulge. Original: `ImageEffects/Manipulations/{CylinderWrap, FisheyeLens, FoldCreaseWarp, GlassSphere,
//! Kaleidoscope, LiquifyPushSmudge, PinchBulge}ImageEffect.cs`. Ported from: `$TS image-effects/manipulations/warp-effects.ts`.

use super::part1_pixels::{
    generate_image, multiply_rgb, percentage_to_x, percentage_to_y, pixel_xy, sample_clamped, smooth_step,
    wrap_angle,
};
use crate::adjustments::pixels::{clamp, clamp_to_byte};
use crate::adjustments::{SLIDER, define_in};
use crate::helpers::{num, str_of};
use crate::{EffectCategory, EffectError, ImageEffect, SliderOptions, enum_param, float_slider, int_slider};
use std::sync::Arc;
use sx_color::round_half_even;
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// Original: CylinderWrap — arcsine mapping of one axis, edges shaded by the surface angle.
fn cylinder_wrap(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let curvature = clamp(num(values, "curvature"), 0.0, 100.0) / 100.0;
    // Flat cylinder: unchanged
    if curvature <= 0.0 {
        return Ok(image.clone());
    }
    let shading = clamp(num(values, "edge_shading"), 0.0, 100.0) / 100.0;
    let vertical = str_of(values, "orientation") == "Vertical";
    let max_angle = 0.12 + curvature * 1.28;
    let sin_max = max_angle.sin();
    let width_range = f64::from(image.width().saturating_sub(1).max(1));
    let height_range = f64::from(image.height().saturating_sub(1).max(1));
    generate_image(image.width(), image.height(), |x, y| {
        // Position along the wrapped axis, mapped to the angle on the cylinder and back to a source coordinate
        let along = if vertical {
            x as f64 / width_range
        } else {
            y as f64 / height_range
        };
        let projected = along * 2.0 - 1.0;
        let angle = clamp(projected * sin_max, -1.0, 1.0).asin();
        let u = (angle / max_angle + 1.0) * 0.5;
        let shade = 1.0 - shading * (1.0 - angle.cos()) * 0.65;
        // The wrapped axis follows the arcsine, the other stays
        let sampled = if vertical {
            sample_clamped(image, u * width_range, y as f64)
        } else {
            sample_clamped(image, x as f64, u * height_range)
        };
        multiply_rgb(sampled, shade)
    })
}

/// Original: FisheyeLens — pixels inside the radius sample from distance^(1 + 2.4 * strength).
fn fisheye_lens(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let strength = clamp(num(values, "strength"), 0.0, 100.0) / 100.0;
    // No strength: unchanged
    if strength <= 0.0 {
        return Ok(image.clone());
    }
    let (width, height) = (image.width(), image.height());
    let radius =
        (f64::from(width.min(height)) * clamp(num(values, "radius_percentage"), 1.0, 100.0) / 100.0).max(1.0);
    let center_x = percentage_to_x(width, num(values, "center_x_percentage"));
    let center_y = percentage_to_y(height, num(values, "center_y_percentage"));
    let exponent = 1.0 + strength * 2.4;
    generate_image(width, height, |x, y| {
        let dx = x as f64 - center_x;
        let dy = y as f64 - center_y;
        let distance = (dx * dx + dy * dy).sqrt();
        // The centre point and everything outside the lens stay as they are
        if distance <= 0.0001 || distance >= radius {
            return pixel_xy(image, x, y);
        }
        let scale = ((distance / radius).powf(exponent) * radius) / distance;
        sample_clamped(image, center_x + dx * scale, center_y + dy * scale)
    })
}

/// Original: FoldCreaseWarp — sinusoidal displacement across the fold axis with crease shading.
fn fold_crease_warp(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let fold_count = clamp(num(values, "fold_count"), 1.0, 10.0);
    let depth = clamp(num(values, "fold_depth"), 0.0, 100.0) / 100.0;
    // No depth: unchanged
    if depth <= 0.0 {
        return Ok(image.clone());
    }
    let shadow = clamp(num(values, "shadow_strength"), 0.0, 100.0) / 100.0;
    let vertical = str_of(values, "orientation") == "Vertical";
    // The fold axis decides which size spans the folds
    let extent = if vertical { image.width() } else { image.height() };
    let span = f64::from(extent.saturating_sub(1).max(1)) / fold_count;
    let displacement = span * (0.06 + depth * 0.22);
    generate_image(image.width(), image.height(), |x, y| {
        // The coordinate along the fold axis
        let primary = if vertical { x } else { y } as f64;
        let phase = (primary / span.max(1.0)) * std::f64::consts::PI;
        let offset = phase.sin() * displacement;
        // The fold moves pixels across its axis only
        let sampled = if vertical {
            sample_clamped(image, x as f64 + offset, y as f64)
        } else {
            sample_clamped(image, x as f64, y as f64 + offset)
        };
        // Shade by the curvature (|sin|) and the slope (cos) of the fold
        let shade = 1.0 - shadow * phase.sin().abs() * 0.22 + shadow * phase.cos() * 0.08;
        multiply_rgb(sampled, shade)
    })
}

/// Original: GlassSphere — spherical refraction inside a centred circle, nearest sampling by truncation.
fn glass_sphere(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (image.width(), image.height());
    let (cx, cy) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
    let radius = (f64::from(width.min(height)) * num(values, "radius")) / 200.0;
    let refraction = num(values, "refraction");
    generate_image(width, height, |x, y| {
        let dx = x as f64 - cx;
        let dy = y as f64 - cy;
        let dist2 = dx * dx + dy * dy;
        // Outside the sphere the pixel is unchanged
        if dist2 >= radius * radius {
            return pixel_xy(image, x, y);
        }
        let dist = dist2.sqrt();
        let theta = (dist / radius).asin();
        let new_dist = (radius * (theta * refraction).sin()) / (theta + 0.0001).sin();
        // The centre itself has no direction: ratio 1
        let ratio = if dist > 0.0001 { new_dist / dist } else { 1.0 };
        let sx = (cx + dx * ratio).trunc();
        let sy = (cy + dy * ratio).trunc();
        // A sample outside the picture keeps the original pixel
        // (the negated form also catches NaN)
        if !(sx >= 0.0 && sx < f64::from(width) && sy >= 0.0 && sy < f64::from(height)) {
            return pixel_xy(image, x, y);
        }
        pixel_xy(image, sx as i64, sy as i64)
    })
}

/// Original: Kaleidoscope — angular segments mirrored alternately around the centre.
fn kaleidoscope(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let segment_count = clamp(num(values, "segments"), 2.0, 24.0);
    let zoom = clamp(num(values, "zoom"), 20.0, 300.0) / 100.0;
    let rotation = num(values, "rotation") * (std::f64::consts::PI / 180.0);
    let center_x = percentage_to_x(image.width(), num(values, "center_x_percentage"));
    let center_y = percentage_to_y(image.height(), num(values, "center_y_percentage"));
    let segment_angle = (std::f64::consts::PI * 2.0) / segment_count;
    // Each output pixel is mapped into its angular segment, then sampled back at the mirrored angle
    generate_image(image.width(), image.height(), |x, y| {
        // Position relative to the zoomed centre, as distance and wrapped angle
        let dx = (x as f64 - center_x) / zoom;
        let dy = (y as f64 - center_y) / zoom;
        let distance = (dx * dx + dy * dy).sqrt();
        let angle = wrap_angle(dy.atan2(dx) - rotation);
        // The segment number and the angle inside the segment
        let segment_index = (angle / segment_angle).floor();
        let mut local_angle = angle - segment_index * segment_angle;
        // Odd segments are mirrored
        if (segment_index as i64) & 1 == 1 {
            local_angle = segment_angle - local_angle;
        }
        // Back to the picture: the rotation is added again and the distance kept
        let sample_angle = local_angle + rotation;
        sample_clamped(
            image,
            center_x + sample_angle.cos() * distance,
            center_y + sample_angle.sin() * distance,
        )
    })
}

/// Original: LiquifyPushSmudge — pixels near the centre are pushed along a direction, optionally smeared over several samples.
fn liquify_push_smudge(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let distance = clamp(num(values, "distance"), -200.0, 200.0);
    // Almost no push: unchanged
    if distance.abs() <= 0.01 {
        return Ok(image.clone());
    }
    let (width, height) = (image.width(), image.height());
    let radius =
        (f64::from(width.min(height)) * clamp(num(values, "radius_percentage"), 1.0, 100.0) / 100.0).max(1.0);
    let smudge = clamp(num(values, "smudge"), 0.0, 100.0) / 100.0;
    let samples = 1 + round_half_even(smudge * 5.0) as i64;
    let angle = num(values, "angle") * (std::f64::consts::PI / 180.0);
    let (direction_x, direction_y) = (angle.cos(), angle.sin());
    let center_x = percentage_to_x(width, num(values, "center_x_percentage"));
    let center_y = percentage_to_y(height, num(values, "center_y_percentage"));
    generate_image(width, height, |x, y| {
        let point_distance = (x as f64 - center_x).hypot(y as f64 - center_y);
        // Outside the brush radius nothing moves
        if point_distance >= radius {
            return pixel_xy(image, x, y);
        }
        // Influence falls off with a squared inverse smoothstep
        let mut influence = 1.0 - smooth_step(0.0, 1.0, point_distance / radius);
        influence *= influence;
        let push = distance * influence;
        // Without smudging one sample is enough
        if samples <= 1 {
            return sample_clamped(
                image,
                x as f64 - direction_x * push,
                y as f64 - direction_y * push,
            );
        }
        let mut sums = [0.0_f64; 4];
        // Average several samples along the push direction, the later ones pushed less
        for i in 0..samples {
            let t = i as f64 / (samples - 1) as f64;
            let offset = push * (1.0 - t * smudge);
            let sample = sample_clamped(
                image,
                x as f64 - direction_x * offset,
                y as f64 - direction_y * offset,
            );
            // Accumulate the four channels
            for (sum, channel) in sums.iter_mut().zip(sample) {
                *sum += f64::from(channel);
            }
        }
        let inverse = 1.0 / samples as f64;
        [
            clamp_to_byte(sums[0] * inverse),
            clamp_to_byte(sums[1] * inverse),
            clamp_to_byte(sums[2] * inverse),
            clamp_to_byte(sums[3] * inverse),
        ]
    })
}

/// Original: PinchBulge — radial scaling with a quadratic falloff, nearest sampling.
fn pinch_bulge(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (image.width(), image.height());
    let right = f64::from(width) - 1.0;
    let bottom = f64::from(height) - 1.0;
    let radius =
        (f64::from(width.min(height)) * clamp(num(values, "radius_percentage"), 1.0, 100.0) / 100.0).max(1.0);
    let cx = (clamp(num(values, "center_x_percentage"), 0.0, 100.0) / 100.0) * right;
    let cy = (clamp(num(values, "center_y_percentage"), 0.0, 100.0) / 100.0) * bottom;
    let strength = clamp(num(values, "strength"), -100.0, 100.0) / 100.0;
    // No strength: unchanged
    if strength.abs() < 0.0001 {
        return Ok(image.clone());
    }
    generate_image(width, height, |x, y| {
        let dx = x as f64 - cx;
        let dy = y as f64 - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        // Outside the radius (and at the exact centre) the pixel stays
        if dist >= radius || dist <= 0.0001 {
            return pixel_xy(image, x, y);
        }
        let normalized = dist / radius;
        let amount = (1.0 + strength * (1.0 - normalized * normalized)).max(0.05);
        let scale = dist / amount / dist;
        let sy = clamp(round_half_even(cy + dy * scale), 0.0, bottom) as i64;
        let sx = clamp(round_half_even(cx + dx * scale), 0.0, right) as i64;
        pixel_xy(image, sx, sy)
    })
}

/// The orientation choice of the cylinder and the fold.
fn orientation() -> Option<crate::EffectParam> {
    enum_param(
        "orientation",
        "Orientation",
        "Vertical",
        &[("Vertical", "Vertical"), ("Horizontal", "Horizontal")],
        None,
    )
    .ok()
}

/// The eight effects of this file (an enum with a bad default would only drop its effect; the tests count).
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let manipulations = EffectCategory::Manipulations;
    // The refraction slider moves in hundredths without snapping
    let refraction = SliderOptions {
        tick_frequency: Some(0.05),
        is_snap_to_tick_enabled: Some(false),
        value_string_format: Some("{}{0:0.00}".into()),
        description: None,
    };
    // The two centre sliders shared by the lens effects, labelled with the unit word of each effect
    let center = |label: &str| {
        [
            float_slider(
                "center_x_percentage",
                &format!("Center X {label}"),
                0.0,
                100.0,
                50.0,
                &SLIDER,
            ),
            float_slider(
                "center_y_percentage",
                &format!("Center Y {label}"),
                0.0,
                100.0,
                50.0,
                &SLIDER,
            ),
        ]
    };
    let mut all = Vec::new();
    // The two orientation effects exist only when their enum builds
    if let Some(orientation) = orientation() {
        all.push(define_in(
            manipulations,
            "cylinder_wrap",
            "Cylinder wrap",
            "cylinder",
            "Wraps the image around a cylindrical surface.",
            vec![
                orientation.clone(),
                float_slider("curvature", "Curvature", 0.0, 100.0, 65.0, &SLIDER),
                float_slider("edge_shading", "Edge shading", 0.0, 100.0, 35.0, &SLIDER),
            ],
            cylinder_wrap,
        ));
        all.push(define_in(
            manipulations,
            "fold_crease_warp",
            "Fold crease warp",
            "newspaper",
            "Simulates a folded paper crease distortion.",
            vec![
                orientation,
                int_slider("fold_count", "Fold count", 1.0, 10.0, 3.0, &SLIDER),
                float_slider("fold_depth", "Fold depth", 0.0, 100.0, 30.0, &SLIDER),
                float_slider("shadow_strength", "Shadow strength", 0.0, 100.0, 40.0, &SLIDER),
            ],
            fold_crease_warp,
        ));
    }
    let [fisheye_x, fisheye_y] = center("percentage");
    all.push(define_in(
        manipulations,
        "fisheye_lens",
        "Fisheye lens",
        "circle_gauge",
        "Applies a fisheye lens distortion effect.",
        vec![
            float_slider("strength", "Strength", 0.0, 100.0, 58.0, &SLIDER),
            float_slider(
                "radius_percentage",
                "Radius percentage",
                1.0,
                100.0,
                100.0,
                &SLIDER,
            ),
            fisheye_x,
            fisheye_y,
        ],
        fisheye_lens,
    ));
    all.push(define_in(
        manipulations,
        "glass_sphere",
        "Glass sphere",
        "globe",
        "Applies a spherical glass lens distortion at the center.",
        vec![
            float_slider("radius", "Radius %", 10.0, 100.0, 50.0, &SLIDER),
            float_slider("refraction", "Refraction", 0.1, 2.0, 1.5, &refraction),
        ],
        glass_sphere,
    ));
    let [kaleidoscope_x, kaleidoscope_y] = center("percentage");
    all.push(define_in(
        manipulations,
        "kaleidoscope",
        "Kaleidoscope",
        "loader_pinwheel",
        "Creates a kaleidoscope mirror pattern.",
        vec![
            int_slider("segments", "Segments", 2.0, 24.0, 8.0, &SLIDER),
            float_slider("rotation", "Rotation", 0.0, 360.0, 0.0, &SLIDER),
            float_slider("zoom", "Zoom", 20.0, 300.0, 100.0, &SLIDER),
            kaleidoscope_x,
            kaleidoscope_y,
        ],
        kaleidoscope,
    ));
    let [liquify_x, liquify_y] = center("percentage");
    all.push(define_in(
        manipulations,
        "liquify_push_smudge",
        "Liquify push / smudge",
        "droplet",
        "Pushes and smudges pixels in a direction.",
        vec![
            float_slider("angle", "Angle", 0.0, 360.0, 0.0, &SLIDER),
            float_slider("distance", "Distance", -200.0, 200.0, 40.0, &SLIDER),
            float_slider(
                "radius_percentage",
                "Radius percentage",
                1.0,
                100.0,
                25.0,
                &SLIDER,
            ),
            float_slider("smudge", "Smudge", 0.0, 100.0, 35.0, &SLIDER),
            liquify_x,
            liquify_y,
        ],
        liquify_push_smudge,
    ));
    let [pinch_x, pinch_y] = center("%");
    all.push(define_in(
        manipulations,
        "pinch_bulge",
        "Pinch / bulge",
        "maximize",
        "Applies a pinch or bulge distortion to the image.",
        vec![
            float_slider("strength", "Strength", -100.0, 100.0, 35.0, &SLIDER),
            float_slider("radius_percentage", "Radius %", 1.0, 100.0, 50.0, &SLIDER),
            pinch_x,
            pinch_y,
        ],
        pinch_bulge,
    ));
    all
}
