//! Shared pixel helpers of the effect ports (Original: `ProceduralEffectHelper` and `AdjustmentImageEffectBase`).
//! Ported from: `$TS image-effects/helpers/pixels.ts`. Computation is in doubles and rounds half to even like `MathF.Round`.

use crate::EffectError;
use sx_color::round_half_even;
use sx_raster::RgbaImage;

/// Original: ClampToByte — at or below 0 gives 0, at or above 255 gives 255, otherwise half-to-even rounding.
pub(crate) fn clamp_to_byte(value: f64) -> u8 {
    // Out-of-range values saturate (NaN saturates low)
    if value.is_nan() || value <= 0.0 {
        return 0;
    }
    // The top end saturates
    if value >= 255.0 {
        return 255;
    }
    round_half_even(value) as u8
}

/// Original: Clamp01.
pub(crate) fn clamp01(value: f64) -> f64 {
    // Saturate at the bottom
    if value <= 0.0 {
        return 0.0;
    }
    // The upper end saturates
    if value >= 1.0 {
        return 1.0;
    }
    value
}

/// `Math.min(max, Math.max(min, value))`.
pub(crate) fn clamp(value: f64, min: f64, max: f64) -> f64 {
    max.min(min.max(value))
}

/// `Math.min` of two numbers: a NaN on either side gives NaN (Rust's `f64::min` would ignore it).
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    // NaN propagates like in the script
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    a.min(b)
}

/// Original: Lerp.
pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `Math.fround`.
pub(crate) fn fround(value: f64) -> f64 {
    f64::from(value as f32)
}

/// Original: Hash01 — FNV-1a style 32-bit hash of (x, y, seed) mapped to [0, 1] (single precision).
pub(crate) fn hash01(x: i64, y: i64, seed: i64) -> f64 {
    let mut h: u32 = 2_166_136_261;
    // Fold the three integers in one after another (uint32 arithmetic)
    for part in [x, y, seed] {
        h = (h ^ (part as u32)).wrapping_mul(16_777_619);
    }
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    fround(f64::from(h & 0x00ff_ffff) / 16_777_215.0)
}

/// A picture from a pixel buffer.
pub(crate) fn image_of(width: u32, height: u32, data: Vec<u8>) -> Result<RgbaImage, EffectError> {
    Ok(RgbaImage::new(width, height, data)?)
}

/// Maps every pixel (straight RGBA, channels as 0..255 numbers) to a new one; the source is not modified.
pub(crate) fn map_pixels<F>(image: &RgbaImage, mut operation: F) -> Result<RgbaImage, EffectError>
where
    F: FnMut(f64, f64, f64, f64, usize) -> [u8; 4],
{
    let mut data = Vec::with_capacity(image.data().len());
    // Apply the operation to each pixel in order
    for (p, px) in image.data().chunks_exact(4).enumerate() {
        data.extend_from_slice(&operation(
            f64::from(px[0]),
            f64::from(px[1]),
            f64::from(px[2]),
            f64::from(px[3]),
            p,
        ));
    }
    image_of(image.width(), image.height(), data)
}

/// Original: `SKColorFilter.CreateColorMatrix` — a 4x5 matrix (row-major, offsets 0..1) on the straight channels in 0..1,
/// clamped to 0..1 and stored rounded.
pub(crate) fn apply_color_matrix(image: &RgbaImage, m: &[f64; 20]) -> Result<RgbaImage, EffectError> {
    map_pixels(image, |r8, g8, b8, a8, _| {
        // 1. Normalise the channels, then (2.) one matrix row per output channel
        let (r, g, b, a) = (r8 / 255.0, g8 / 255.0, b8 / 255.0, a8 / 255.0);
        let out = |row: usize| {
            let at = row * 5;
            clamp_to_byte(
                clamp01(m[at] * r + m[at + 1] * g + m[at + 2] * b + m[at + 3] * a + m[at + 4]) * 255.0,
            )
        };
        [out(0), out(1), out(2), out(3)]
    })
}

/// Source-over of `top` onto `base` (same size) with an extra opacity 0..1, straight alpha in and out.
pub(crate) fn composite_src_over(
    base: &RgbaImage,
    top: &RgbaImage,
    opacity: f64,
) -> Result<RgbaImage, EffectError> {
    let top_data = top.data();
    map_pixels(base, |br, bg, bb, ba, p| {
        let i = p * 4;
        let ta = (f64::from(top_data[i + 3]) / 255.0) * opacity;
        let da = ba / 255.0;
        let out_a = ta + da * (1.0 - ta);
        // Nothing visible
        if out_a <= 0.0 {
            return [0, 0, 0, 0];
        }
        let mix = |t: u8, d: f64| clamp_to_byte((f64::from(t) * ta + d * da * (1.0 - ta)) / out_a);
        [
            mix(top_data[i], br),
            mix(top_data[i + 1], bg),
            mix(top_data[i + 2], bb),
            clamp_to_byte(out_a * 255.0),
        ]
    })
}

/// The identity colour matrix.
pub(crate) const IDENTITY: [f64; 20] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
];

/// Identity * (1 - s) + matrix * s, element by element (Sepia, Lomo, CrossProcess).
pub(crate) fn blend_with_identity(matrix: &[f64; 20], strength: f64) -> [f64; 20] {
    let mut out = IDENTITY;
    // Blend each of the 20 entries
    for (value, (identity, target)) in out.iter_mut().zip(IDENTITY.iter().zip(matrix)) {
        *value = identity * (1.0 - strength) + target * strength;
    }
    out
}
