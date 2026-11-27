//! The colour matrices of the legacy adjustments, in the original's row-vector form and single precision.
//!
//! Original: `ShareX.HelpersLib/SkiaColorMatrixManager.cs` and `ImageColorMatrix.CreateFilter`. Ported from:
//! `$TS features/color/matrices.ts`. The arithmetic is done in `f32` like the original's `float` expressions.

use crate::EffectError;
use crate::adjustments::pixels::apply_color_matrix;
use sx_color::Rgba;
use sx_raster::RgbaImage;

/// `m[source][target]`: rows are the source channels (R, G, B, A, offset), columns the target channels.
pub(super) type Matrix = [[f32; 5]; 5];

/// Grayscale weights (the active pair of the original; the commented-out 0.3086 set is unused).
const RW: f32 = 0.212_671;
const GW: f32 = 0.715_16;
const BW: f32 = 0.072_169;

/// Original: `ImageColorMatrix.CreateFilter` — Skia takes the transposed 4x5 form with offsets already in 0..1.
pub(super) fn apply(image: &RgbaImage, m: &Matrix) -> Result<RgbaImage, EffectError> {
    let mut skia = [0.0f64; 20];
    // Row `target` of the Skia matrix lists how every source channel (and the offset) feeds that output channel
    for target in 0..4 {
        for source in 0..5 {
            skia[target * 5 + source] = f64::from(m[source][target]);
        }
    }
    apply_color_matrix(image, &skia)
}

/// Original: `Inverse()`.
pub(super) fn inverse() -> Matrix {
    [
        [-1.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, -1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [1.0, 1.0, 1.0, 0.0, 1.0],
    ]
}

/// Original: `Alpha(value, add)`; 1 and 0 change nothing.
pub(super) fn alpha(value: f32, add: f32) -> Matrix {
    [
        [1.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, value, 0.0],
        [0.0, 0.0, 0.0, add, 1.0],
    ]
}

/// Original: `Brightness(value)`; 0 changes nothing.
pub(super) fn brightness(value: f32) -> Matrix {
    [
        [1.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [value, value, value, 0.0, 1.0],
    ]
}

/// Original: `Contrast(value)`; 1 changes nothing.
pub(super) fn contrast(value: f32) -> Matrix {
    [
        [value, 0.0, 0.0, 0.0, 0.0],
        [0.0, value, 0.0, 0.0, 0.0],
        [0.0, 0.0, value, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}

/// Original: `BlackWhite()`.
pub(super) fn black_white() -> Matrix {
    [
        [1.5, 1.5, 1.5, 0.0, 0.0],
        [1.5, 1.5, 1.5, 0.0, 0.0],
        [1.5, 1.5, 1.5, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [-1.0, -1.0, -1.0, 0.0, 1.0],
    ]
}

/// Original: `Polaroid()`.
pub(super) fn polaroid() -> Matrix {
    [
        [1.438, -0.062, -0.062, 0.0, 0.0],
        [-0.122, 1.378, -0.122, 0.0, 0.0],
        [-0.016, -0.016, 1.483, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [-0.03, 0.05, -0.02, 0.0, 1.0],
    ]
}

/// Original: `Grayscale(value)`; 1 is full grayscale.
pub(super) fn grayscale(value: f32) -> Matrix {
    [
        [RW * value, RW * value, RW * value, 0.0, 0.0],
        [GW * value, GW * value, GW * value, 0.0, 0.0],
        [BW * value, BW * value, BW * value, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}

/// Original: `Sepia(value)`; 1 is full sepia.
pub(super) fn sepia(value: f32) -> Matrix {
    [
        [0.393 * value, 0.349 * value, 0.272 * value, 0.0, 0.0],
        [0.769 * value, 0.686 * value, 0.534 * value, 0.0, 0.0],
        [0.189 * value, 0.168 * value, 0.131 * value, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}

/// Original: `Hue(angle)` in degrees; 0 changes nothing. Cos and sin are narrowed to `float` like the original's casts.
pub(super) fn hue(angle: f32) -> Matrix {
    // 1. Degrees to radians, in single precision after the double-precision constant is narrowed
    let a = angle * (std::f64::consts::PI / 180.0) as f32;
    // 2. The trigonometry runs in double precision and is cast to float
    let c = f64::from(a).cos() as f32;
    let s = f64::from(a).sin() as f32;
    [
        [
            (RW + (c * (1.0 - RW))) + (s * -RW),
            (RW + (c * -RW)) + (s * 0.143),
            (RW + (c * -RW)) + (s * -(1.0 - RW)),
            0.0,
            0.0,
        ],
        [
            (GW + (c * -GW)) + (s * -GW),
            (GW + (c * (1.0 - GW))) + (s * 0.14),
            (GW + (c * -GW)) + (s * GW),
            0.0,
            0.0,
        ],
        [
            (BW + (c * -BW)) + (s * (1.0 - BW)),
            (BW + (c * -BW)) + (s * -0.283),
            (BW + (c * (1.0 - BW))) + (s * BW),
            0.0,
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}

/// Original: `Saturation(value)`; 1 changes nothing, 0 is grayscale.
pub(super) fn saturation(value: f32) -> Matrix {
    let inv = 1.0 - value;
    [
        [(inv * RW) + value, inv * RW, inv * RW, 0.0, 0.0],
        [inv * GW, (inv * GW) + value, inv * GW, 0.0, 0.0],
        [inv * BW, inv * BW, (inv * BW) + value, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}

/// Original: `Colorize(color, value)`; 0 changes nothing.
pub(super) fn colorize(color: Rgba, value: f32) -> Matrix {
    // The colour as 0..1 floats
    let r = f32::from(color.r) / 255.0;
    let g = f32::from(color.g) / 255.0;
    let b = f32::from(color.b) / 255.0;
    // The share of the original picture that stays
    let inv = 1.0 - value;
    // Each row mixes the original channel with the colour weighted by the luminance coefficients
    [
        [inv + (value * r * RW), value * g * RW, value * b * RW, 0.0, 0.0],
        [value * r * GW, inv + (value * g * GW), value * b * GW, 0.0, 0.0],
        [value * r * BW, value * g * BW, inv + (value * b * BW), 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}
