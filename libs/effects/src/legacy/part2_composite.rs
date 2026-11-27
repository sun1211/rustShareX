//! Legacy filter effects Glow and Outline (sorted list 29 and 32).
//!
//! Original: `ShareX.ImageEffectsLib/Filters/{Glow,Outline}.cs`. Ported from: `$TS image-effects/legacy/filters.ts`
//! (`glow`, `gradientMask`, `outline`, `distanceToThreshold`).

use super::part1_define::{LegacyBody, LegacySpec, define_legacy, property};
use super::part2_support::{box_blur, default_value, gradient_pixels, pad_transparent};
use crate::adjustments::pixels::apply_color_matrix;
use crate::filters::common::{Rand, composite_at, new_image, to_byte};
use crate::helpers::{
    Gradient, GradientMode, read_bool, read_color, read_gradient, read_int, read_number, read_pair,
    two_color_gradient,
};
use crate::{EffectCategory, EffectContext, EffectError, ImageEffect, LegacyKind, number_value};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::RgbaImage;
use sx_sharex_json::Value;

/// Opaque black.
const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};
/// Opaque white.
const WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

/// Builds a filter of the legacy list.
fn filter(
    type_name: &str,
    name: &str,
    description: &str,
    parameters: Vec<crate::EffectParam>,
    apply: LegacyBody,
) -> Arc<dyn ImageEffect> {
    define_legacy(
        EffectCategory::Filters,
        LegacySpec {
            type_name,
            name,
            description,
            parameters,
            apply,
        },
    )
}

/// An opaque colour.
fn opaque(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

/// Original: the `Glow` constructor — one of three colour pairs, picked with `RandomFast.Next(0, 2)` (both ends inclusive).
fn random_gradient(context: &EffectContext) -> Gradient {
    let pairs = [
        (opaque(0, 187, 138), opaque(0, 105, 163)),
        (opaque(255, 3, 135), opaque(255, 143, 3)),
        (opaque(184, 11, 195), opaque(98, 54, 255)),
    ];
    // `next_int` excludes the upper bound, so 3 makes the original's 0..=2
    let index = Rand::new(context).next_int(0, 3).clamp(0, 2) as usize;
    let (from, to) = pairs.get(index).copied().unwrap_or(pairs[0]);
    two_color_gradient(GradientMode::ForwardDiagonal, from, to)
}

/// Original: `CreateGradientMask` — the gradient over the picture's rectangle with alpha = picture alpha * gradient alpha * opacity.
fn gradient_mask(image: &RgbaImage, gradient: &Gradient, opacity: f32) -> Result<RgbaImage, EffectError> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    // A zero opacity yields an empty mask
    if opacity <= 0.0 {
        return new_image(w, h, vec![0; w * h * 4]);
    }
    let mut data = gradient_pixels(w, h, gradient)?.into_data();
    let source = image.data();
    // Scale the gradient alpha by the picture alpha and the strength (single precision), cap at 255
    for (pixel, original) in data
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(source.as_chunks::<4>().0)
    {
        let gradient_alpha = f32::from(pixel.get(3).copied().unwrap_or(0));
        let image_alpha = f32::from(original.get(3).copied().unwrap_or(0));
        let alpha = ((image_alpha * (gradient_alpha / 255.0)) * opacity).min(255.0);
        // Write the alpha only when the pixel has that channel.
        if let Some(slot) = pixel.get_mut(3) {
            *slot = to_byte(f64::from(alpha));
        }
    }
    new_image(w, h, data)
}

/// Original: `ImageColorMatrix.Mask(strength, color)` — the flat colour with alpha `srcAlpha * color.A / 255 * strength`.
fn flat_mask(image: &RgbaImage, color: Rgba, strength: f32) -> Result<RgbaImage, EffectError> {
    // The alpha weight is a single-precision product like the original's matrix cell
    let k = f64::from((f32::from(color.a) / 255.0) * strength);
    #[rustfmt::skip]
    let matrix = [
        0.0, 0.0, 0.0, 0.0, f64::from(color.r) / 255.0,
        0.0, 0.0, 0.0, 0.0, f64::from(color.g) / 255.0,
        0.0, 0.0, 0.0, 0.0, f64::from(color.b) / 255.0,
        0.0, 0.0, 0.0, k, 0.0,
    ];
    apply_color_matrix(image, &matrix)
}

/// Original: `Glow` — a blurred, coloured copy of the picture's alpha behind the picture.
fn glow() -> Arc<dyn ImageEffect> {
    filter(
        "Glow",
        "Glow",
        "Draws a soft glow behind the image.",
        vec![
            property(LegacyKind::Int, "Size", number_value(20.0), None),
            property(LegacyKind::Number, "Strength", number_value(1.0), None),
            property(LegacyKind::ColorText, "Color", Value::from("White"), None),
            property(LegacyKind::Flag, "UseGradient", Value::Bool(false), None),
            property(
                LegacyKind::Gradient,
                "Gradient",
                default_value(
                    r#"{"Type":"ForwardDiagonal","Colors":[{"Color":"0, 187, 138","Location":0},{"Color":"0, 105, 163","Location":100}]}"#,
                ),
                None,
            ),
            property(LegacyKind::Point, "Offset", Value::from("0, 0"), None),
        ],
        Arc::new(|image, values, context| {
            // 1. The setters keep the size at 0+ and the strength at 0.1+ (single precision)
            let size = read_int(values, "Size", 20).max(0);
            let strength = (read_number(values, "Strength", 1.0) as f32).max(0.1);
            let color = read_color(values, "Color", WHITE);
            let (offset_x, offset_y) = read_pair(values, "Offset", (0.0, 0.0));
            let (offset_x, offset_y) = (offset_x as i64, offset_y as i64);
            // 2. A missing gradient is a random pair, as the constructor picks one
            let gradient = read_gradient(values, "Gradient", random_gradient(context));
            // 3. Blur a padded copy (size > 0), otherwise use the picture itself
            let blurred = if size > 0 {
                box_blur(&pad_transparent(image, size as usize)?, size)?
            } else {
                image.clone()
            };
            // 4. The mask is the gradient clipped by the blurred alpha, or the flat colour
            let mask = if read_bool(values, "UseGradient", false) && !gradient.colors.is_empty() {
                gradient_mask(&blurred, &gradient, strength)?
            } else {
                flat_mask(&blurred, color, strength)?
            };
            // 5. Compose: the offsets grow the canvas, the mask sits first and the picture on top of it
            let width = mask.width() as usize + offset_x.unsigned_abs() as usize;
            let height = mask.height() as usize + offset_y.unsigned_abs() as usize;
            let mut canvas = vec![0u8; width * height * 4];
            composite_at(
                &mut canvas,
                width,
                height,
                &mask,
                offset_x.max(0),
                offset_y.max(0),
            );
            composite_at(
                &mut canvas,
                width,
                height,
                image,
                size.max(-offset_x + size),
                size.max(-offset_y + size),
            );
            new_image(width, height, canvas)
        }),
    )
}

/// Original: `DistanceToThreshold` — distance to the nearest fully opaque pixel within `radius`, or beyond the radius when none.
fn distance_to_opaque(image: &RgbaImage, x: usize, y: usize, radius: i64) -> f32 {
    let (w, h) = (image.width() as i64, image.height() as i64);
    let (x, y) = (x as i64, y as i64);
    // The square around the pixel, clipped to the picture
    let (min_x, max_x) = ((x - radius).max(0), (x + radius).min(w - 1));
    let (min_y, max_y) = ((y - radius).max(0), (y + radius).min(h - 1));
    let mut best = radius * radius + 1;
    let data = image.data();
    // Scan the square for opaque pixels
    for tx in min_x..=max_x {
        for ty in min_y..=max_y {
            let alpha = data.get(((ty * w + tx) * 4 + 3) as usize).copied().unwrap_or(0);
            // Only fully opaque pixels count (threshold 255); keep the smallest squared distance
            if alpha == 255 {
                best = best.min((tx - x) * (tx - x) + (ty - y) * (ty - y));
            }
        }
    }
    (best as f64).sqrt() as f32
}

/// The alpha of a ring pixel: full inside, fading over one pixel at the inner and the outer edge (single precision).
fn ring_alpha(distance: f32, min_radius: f32, max_radius: f32) -> u8 {
    // Inner edge fades in
    if distance - min_radius < 1.0 {
        return to_byte(f64::from(255.0 * (distance - min_radius)));
    }
    // Outer edge fades out
    if max_radius - distance < 1.0 {
        return to_byte(f64::from(255.0 * (max_radius - distance)));
    }
    255
}

/// Original: `Outline` — a ring of `size` pixels around the opaque shapes, optionally the ring alone.
fn outline() -> Arc<dyn ImageEffect> {
    filter(
        "Outline",
        "Outline",
        "Draws an outline around the opaque shapes.",
        vec![
            property(LegacyKind::Int, "Size", number_value(1.0), None),
            property(LegacyKind::Int, "Padding", number_value(0.0), None),
            property(LegacyKind::ColorText, "Color", Value::from("Black"), None),
            property(LegacyKind::Flag, "OutlineOnly", Value::Bool(false), None),
        ],
        Arc::new(|image, values, _| {
            // 1. The setters keep the size at 1+ and the padding at 0+
            let size = read_int(values, "Size", 1).max(1);
            let padding = read_int(values, "Padding", 0).max(0);
            let color = read_color(values, "Color", BLACK);
            let min_radius = padding;
            let max_radius = padding + size + 1;
            let (w, h) = (image.width() as usize, image.height() as usize);
            let mut ring = vec![0u8; w * h * 4];
            // 2. Pixels whose distance to a shape lies between the radii form the ring
            for y in 0..h {
                for x in 0..w {
                    let distance = distance_to_opaque(image, x, y, max_radius);
                    // Outside the ring nothing is drawn
                    if distance > min_radius as f32 && distance < max_radius as f32 {
                        let alpha = ring_alpha(distance, min_radius as f32, max_radius as f32);
                        // A fully transparent pixel stores no colour (premultiplied storage)
                        let rgb = if alpha == 0 {
                            [0, 0, 0]
                        } else {
                            [color.r, color.g, color.b]
                        };
                        let o = (y * w + x) * 4;
                        // Ignore offsets beyond the ring buffer.
                        if let Some(slot) = ring.get_mut(o..o + 4) {
                            slot.copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
                        }
                    }
                }
            }
            let ring_image = new_image(w, h, ring)?;
            // 3. Outline only: the ring replaces the picture
            if read_bool(values, "OutlineOnly", false) {
                return Ok(ring_image);
            }
            // 4. Otherwise the ring is drawn over the picture
            let mut data = image.data().to_vec();
            composite_at(&mut data, w, h, &ring_image, 0, 0);
            // Transparent pixels carry no colour in the golden output
            for pixel in data.as_chunks_mut::<4>().0 {
                // Only fully transparent pixels are touched.
                if pixel.get(3) == Some(&0) {
                    pixel.fill(0);
                }
            }
            new_image(w, h, data)
        }),
    )
}

/// Glow and Outline.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![glow(), outline()]
}
