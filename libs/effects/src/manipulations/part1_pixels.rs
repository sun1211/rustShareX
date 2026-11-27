//! Distortion helpers of the manipulation effects (Original: `ImageEffects/Helpers/DistortionEffectHelper.cs`).
//! Ported from: `$TS image-effects/helpers/distortion.ts`. Computation is in doubles; results are whole bytes.

use crate::EffectError;
use crate::adjustments::pixels::{clamp, clamp_to_byte, clamp01, lerp};
use sx_raster::RgbaImage;

/// One straight RGBA pixel.
pub(crate) type Pixel = [u8; 4];

/// The fully transparent pixel.
pub(crate) const CLEAR: Pixel = [0, 0, 0, 0];

/// Pixel number `p` of a picture (transparent when out of range).
pub(crate) fn pixel_at(image: &RgbaImage, p: usize) -> Pixel {
    // A position past the buffer reads as transparent, like a missing array entry
    match image.data().get(p * 4..p * 4 + 4) {
        Some(px) => [px[0], px[1], px[2], px[3]],
        None => CLEAR,
    }
}

/// The pixel at an in-range column and row.
pub(crate) fn pixel_xy(image: &RgbaImage, x: i64, y: i64) -> Pixel {
    pixel_at(image, (y * i64::from(image.width()) + x).max(0) as usize)
}

/// Builds a picture by calling `pixel(x, y)` for every position, row by row.
pub(crate) fn generate_image<F>(width: u32, height: u32, mut pixel: F) -> Result<RgbaImage, EffectError>
where
    F: FnMut(i64, i64) -> Pixel,
{
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    // Row by row, left to right
    for y in 0..i64::from(height) {
        for x in 0..i64::from(width) {
            data.extend_from_slice(&pixel(x, y));
        }
    }
    Ok(RgbaImage::new(width, height, data)?)
}

/// Percentage 0..100 to an x position in pixels (0 .. width - 1).
pub(crate) fn percentage_to_x(width: u32, percentage: f64) -> f64 {
    (clamp(percentage, 0.0, 100.0) / 100.0) * f64::from(width.saturating_sub(1))
}

/// Percentage 0..100 to a y position in pixels (0 .. height - 1).
pub(crate) fn percentage_to_y(height: u32, percentage: f64) -> f64 {
    (clamp(percentage, 0.0, 100.0) / 100.0) * f64::from(height.saturating_sub(1))
}

/// Original: SampleClamped — bilinear with the coordinates clamped to the picture.
pub(crate) fn sample_clamped(image: &RgbaImage, x: f64, y: f64) -> Pixel {
    let right = f64::from(image.width() - 1);
    let bottom = f64::from(image.height() - 1);
    // 1. Clamp the position and find the four neighbours (NaN counts as the origin)
    // A NaN position cannot be clamped
    let cx = if x.is_nan() { 0.0 } else { clamp(x, 0.0, right) };
    let cy = if y.is_nan() { 0.0 } else { clamp(y, 0.0, bottom) };
    let (x0, y0) = (cx.floor(), cy.floor());
    // The second neighbour stays on the edge at the last pixel
    let x1 = if x0 < right { x0 + 1.0 } else { right };
    let y1 = if y0 < bottom { y0 + 1.0 } else { bottom };
    let (tx, ty) = (cx - x0, cy - y0);
    let at = |px: f64, py: f64| pixel_xy(image, px as i64, py as i64);
    let (p00, p10, p01, p11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    let mut out = CLEAR;
    // 2. Per channel: blend horizontally on both rows, then vertically
    for c in 0..4 {
        let top = f64::from(p00[c]) + (f64::from(p10[c]) - f64::from(p00[c])) * tx;
        let low = f64::from(p01[c]) + (f64::from(p11[c]) - f64::from(p01[c])) * tx;
        out[c] = clamp_to_byte(top + (low - top) * ty);
    }
    out
}

/// Original: Blend — per channel lerp (alpha included) with the amount clamped to 0..1.
pub(crate) fn blend_pixels(from: Pixel, to: Pixel, amount: f64) -> Pixel {
    let t = clamp01(amount);
    let mut out = CLEAR;
    // Each of the four channels
    for c in 0..4 {
        out[c] = clamp_to_byte(lerp(f64::from(from[c]), f64::from(to[c]), t));
    }
    out
}

/// Original: MultiplyRgb — scales the colour channels (never below 0), alpha untouched.
pub(crate) fn multiply_rgb(color: Pixel, factor: f64) -> Pixel {
    let value = factor.max(0.0);
    [
        clamp_to_byte(f64::from(color[0]) * value),
        clamp_to_byte(f64::from(color[1]) * value),
        clamp_to_byte(f64::from(color[2]) * value),
        color[3],
    ]
}

/// Original: WrapAngle — radians into [0, 2π).
pub(crate) fn wrap_angle(radians: f64) -> f64 {
    let two_pi = std::f64::consts::PI * 2.0;
    // The truncated remainder like C#'s %, then negative results are lifted
    let wrapped = radians % two_pi;
    // A negative remainder wraps around to the same angle
    if wrapped < 0.0 { wrapped + two_pi } else { wrapped }
}

/// Original: SmoothStep with its degenerate-edge rule.
pub(crate) fn smooth_step(edge0: f64, edge1: f64, value: f64) -> f64 {
    // Edges (almost) equal: a hard step at the edge
    if (edge1 - edge0).abs() < 0.000_001 {
        return if value >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp01((value - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}
