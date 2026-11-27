//! Helpers shared by the filter effects of batches 1-4 (pixel maths, noise, blur, convolution, drawing kit).
//!
//! Original: `ImageEffects/Helpers/{ProceduralEffectHelper, AnalogEffectHelper, ConvolutionHelper, DistortionEffectHelper}.cs`.
//! Ported from: `$TS .../image-effects/helpers/{pixels, analog, blur, distortion, dotnet-random, raster-draw}.ts`.
//! The original computes in single precision; this port uses doubles and rounds half to even like `MathF.Round`.

use crate::effect::EffectContext;
use crate::error::EffectError;
use std::cell::Cell;
use std::sync::Arc;
use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point, Rect};
use sx_raster::{Image, ImageFilter, Paint, PaintStyle, RgbaImage, Surface, TileMode};

/// A straight RGBA pixel with channels as numbers (0..255 on entry, any value in between).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Px {
    /// Red.
    pub r: f64,
    /// Green.
    pub g: f64,
    /// Blue.
    pub b: f64,
    /// Alpha.
    pub a: f64,
}

/// Shorthand constructor.
pub const fn px(r: f64, g: f64, b: f64, a: f64) -> Px {
    Px { r, g, b, a }
}

/// A fully transparent pixel.
pub const TRANSPARENT: Px = px(0.0, 0.0, 0.0, 0.0);

/// The pixel of a colour parameter.
pub fn px_of(color: Rgba) -> Px {
    px(
        f64::from(color.r),
        f64::from(color.g),
        f64::from(color.b),
        f64::from(color.a),
    )
}

/// The colour of a pixel (channels rounded and clamped).
pub fn rgba_of(p: Px) -> Rgba {
    Rgba {
        r: to_byte(p.r),
        g: to_byte(p.g),
        b: to_byte(p.b),
        a: to_byte(p.a),
    }
}

/// Original: ClampToByte as a byte — values at or below 0 give 0, at or above 255 give 255, otherwise half-even rounding.
pub fn to_byte(value: f64) -> u8 {
    // NaN has no meaning: a clamped array stores 0
    if value.is_nan() || value <= 0.0 {
        return 0;
    }
    // Saturate at the top
    if value >= 255.0 {
        return 255;
    }
    value.round_ties_even() as u8
}

/// Original: ClampToByte, kept as a number.
pub fn clamp_to_byte(value: f64) -> f64 {
    f64::from(to_byte(value))
}

/// Original: Clamp01.
pub fn clamp01(value: f64) -> f64 {
    // Saturate at both ends (NaN stays NaN like the original)
    if value <= 0.0 {
        return 0.0;
    }
    // Upper end
    if value >= 1.0 {
        return 1.0;
    }
    value
}

/// `Math.min(max, Math.max(min, value))`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    max.min(min.max(value))
}

/// Original: Lerp.
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Original: SmoothStep with its degenerate-edge rule.
pub fn smooth_step(edge0: f64, edge1: f64, value: f64) -> f64 {
    // Edges (almost) equal: a hard step at the edge
    if (edge1 - edge0).abs() < 0.000001 {
        return if value >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp01((value - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}

/// Original: Hash01 — FNV-1a style 32-bit hash of (x, y, seed) mapped to [0, 1] (single precision like the original).
pub fn hash01(x: i64, y: i64, seed: i64) -> f64 {
    let mut h: u32 = 2_166_136_261;
    // Fold the three integers in one after another (uint32 arithmetic)
    h = (h ^ (x as u32)).wrapping_mul(16_777_619);
    h = (h ^ (y as u32)).wrapping_mul(16_777_619);
    h = (h ^ (seed as u32)).wrapping_mul(16_777_619);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    f64::from(((h & 0x00ff_ffff) as f64 / 16_777_215.0) as f32)
}

/// Quintic ease curve of the noise.
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Original: ValueNoise — smooth interpolation of hashed lattice values.
pub fn value_noise(x: f64, y: f64, seed: i64) -> f64 {
    // The four lattice corners around the point and the eased fractions inside the cell
    let x0 = x.floor();
    let y0 = y.floor();
    let tx = fade(x - x0);
    let ty = fade(y - y0);
    let (xi, yi) = (x0 as i64, y0 as i64);
    let top = lerp(hash01(xi, yi, seed), hash01(xi + 1, yi, seed), tx);
    let bottom = lerp(hash01(xi, yi + 1, seed), hash01(xi + 1, yi + 1, seed), tx);
    lerp(top, bottom, ty)
}

/// Original: FractalNoise — summed octaves of value noise, normalized to [0, 1].
pub fn fractal_noise(x: f64, y: f64, octaves: i64, lacunarity: f64, gain: f64, seed: i64) -> f64 {
    let mut value = 0.0;
    let mut amplitude = 1.0;
    let mut frequency = 1.0;
    let mut normalization = 0.0;
    // Each octave doubles the detail (by the lacunarity) and weakens it (by the gain)
    for i in 0..octaves {
        value += value_noise(x * frequency, y * frequency, seed + i * 1619) * amplitude;
        normalization += amplitude;
        frequency *= lacunarity;
        amplitude *= gain;
    }
    // No octave: no noise
    if normalization > 0.0 {
        value / normalization
    } else {
        0.0
    }
}

/// The 32-bit integer mixer used by several noise effects (murmur-like finalizer on an unsigned value).
pub fn mix_hash32(value: u32) -> u32 {
    // Three xor-shift/multiply rounds spread the input bits over the whole word
    let mut x = value;
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Original: SKColor.ToHsl — hue 0..360, saturation and lightness 0..100.
pub fn rgb_to_hsl(r8: f64, g8: f64, b8: f64) -> (f64, f64, f64) {
    let (r, g, b) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    // Gray: no hue or saturation
    if max == min {
        return (0.0, 0.0, l * 100.0);
    }
    let d = max - min;
    // Saturation divides by the distance to white for light colours, to black for dark ones
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    // The hue sector depends on which channel is the largest
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s * 100.0, l * 100.0)
}

/// SKColor.FromHsl: h in degrees, s and l in percent.
pub fn hsl_to_rgb(h: f64, s: f64, l: f64, alpha: f64) -> Px {
    let hue = (((h % 360.0) + 360.0) % 360.0) / 360.0;
    let sat = clamp(s, 0.0, 100.0) / 100.0;
    let light = clamp(l, 0.0, 100.0) / 100.0;
    // Gray: all channels equal the lightness
    if sat == 0.0 {
        let v = clamp_to_byte(light * 255.0);
        return px(v, v, v, alpha);
    }
    // The upper bound of the hue ramp depends on the lightness half
    let q = if light < 0.5 {
        light * (1.0 + sat)
    } else {
        light + sat - light * sat
    };
    let p = 2.0 * light - q;
    // One channel of the hue ramp
    let channel = |offset: f64| -> f64 {
        let mut t = hue + offset;
        // Wrap the hue position into 0..1
        if t < 0.0 {
            t += 1.0;
        }
        // Upper wrap
        if t > 1.0 {
            t -= 1.0;
        }
        // The four segments of the ramp
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    px(
        clamp_to_byte(channel(1.0 / 3.0) * 255.0),
        clamp_to_byte(channel(0.0) * 255.0),
        clamp_to_byte(channel(-1.0 / 3.0) * 255.0),
        alpha,
    )
}

/// Hue 0..1 (wrapped), saturation and value 0..1 → RGB 0..1.
pub fn hsv_to_rgb(hue: f64, s: f64, v: f64) -> [f64; 3] {
    let h = hue - hue.floor();
    // Gray: all channels equal the value
    if s <= 0.0001 {
        return [v, v, v];
    }
    let scaled = h * 6.0;
    let sector = scaled.floor();
    let frac = scaled - sector;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * frac);
    let t = v * (1.0 - s * (1.0 - frac));
    // Six hue sectors (anything above 4 falls in the last one)
    match sector as i64 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// Original: Luminance — Rec. 709 weights on the 0..255 scale.
pub fn luminance(c: Px) -> f64 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// Original: Luminance01.
pub fn luminance01(c: Px) -> f64 {
    luminance(c) / 255.0
}

/// Original: LerpColor — per channel (alpha included) with the amount clamped to 0..1.
pub fn lerp_color(from: Px, to: Px, t: f64) -> Px {
    let a = clamp01(t);
    px(
        clamp_to_byte(lerp(from.r, to.r, a)),
        clamp_to_byte(lerp(from.g, to.g, a)),
        clamp_to_byte(lerp(from.b, to.b, a)),
        clamp_to_byte(lerp(from.a, to.a, a)),
    )
}

/// Original: ApplyContrast.
pub fn apply_contrast(value: f64, contrast: f64) -> f64 {
    clamp01((value - 0.5) * contrast + 0.5)
}

/// Original: Screen blend of two 0..1 values.
pub fn screen(base: f64, blend: f64) -> f64 {
    1.0 - (1.0 - clamp01(base)) * (1.0 - clamp01(blend))
}

/// Original: Overlay blend of two 0..1 values.
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn overlay(base: f64, blend: f64) -> f64 {
    let (b, s) = (clamp01(base), clamp01(blend));
    // Dark bases multiply, light bases screen
    if b < 0.5 {
        2.0 * b * s
    } else {
        1.0 - 2.0 * (1.0 - b) * (1.0 - s)
    }
}

/// Original: Blend — per channel lerp (alpha included) with the amount clamped to 0..1.
pub fn blend_pixels(from: Px, to: Px, amount: f64) -> Px {
    lerp_color(from, to, amount)
}

/// Original: MultiplyRgb — scales the colour channels (never below 0), alpha untouched.
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn multiply_rgb(c: Px, factor: f64) -> Px {
    let v = factor.max(0.0);
    px(
        clamp_to_byte(c.r * v),
        clamp_to_byte(c.g * v),
        clamp_to_byte(c.b * v),
        c.a,
    )
}

/// Original: WrapAngle — radians into [0, 2π).
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn wrap_angle(radians: f64) -> f64 {
    let two_pi = std::f64::consts::PI * 2.0;
    // Truncated remainder like C#'s %, then lift negative results
    let wrapped = radians % two_pi;
    // Negative remainders wrap around to the same angle
    if wrapped < 0.0 { wrapped + two_pi } else { wrapped }
}

/// A picture from raw bytes, as an effect error when the size is refused.
pub fn new_image(width: usize, height: usize, data: Vec<u8>) -> Result<RgbaImage, EffectError> {
    Ok(RgbaImage::new(width as u32, height as u32, data)?)
}

/// A transparent picture of a size.
pub fn empty_image(width: usize, height: usize) -> Result<RgbaImage, EffectError> {
    new_image(
        width,
        height,
        vec![0; width.saturating_mul(height).saturating_mul(4)],
    )
}

/// Width of a picture as an index type.
pub fn width_of(image: &RgbaImage) -> usize {
    image.width() as usize
}

/// Height of a picture as an index type.
pub fn height_of(image: &RgbaImage) -> usize {
    image.height() as usize
}

/// The pixel at index `p` (row-major); a position beyond the buffer is transparent.
pub fn pixel_at(image: &RgbaImage, p: usize) -> Px {
    let data = image.data();
    // Out of range: nothing there
    match data.get(p * 4..p * 4 + 4) {
        Some([r, g, b, a]) => px(f64::from(*r), f64::from(*g), f64::from(*b), f64::from(*a)),
        _ => TRANSPARENT,
    }
}

/// The pixel at (x, y) with the coordinates clamped into the picture.
pub fn pixel_clamped(image: &RgbaImage, x: i64, y: i64) -> Px {
    let cx = x.clamp(0, i64::from(image.width()) - 1) as usize;
    let cy = y.clamp(0, i64::from(image.height()) - 1) as usize;
    pixel_at(image, cy * width_of(image) + cx)
}

/// Writes a pixel into raw bytes at pixel index `p` (rounded and clamped).
pub fn put_pixel(data: &mut [u8], p: usize, c: Px) {
    // Ignore positions beyond the buffer
    if let Some(slot) = data.get_mut(p * 4..p * 4 + 4) {
        slot.copy_from_slice(&[to_byte(c.r), to_byte(c.g), to_byte(c.b), to_byte(c.a)]);
    }
}

/// Maps every pixel (straight RGBA) to a new one; the source is not modified. The closure gets the pixel and its index.
pub fn map_pixels(
    image: &RgbaImage,
    mut operation: impl FnMut(Px, usize) -> Px,
) -> Result<RgbaImage, EffectError> {
    let count = width_of(image) * height_of(image);
    let mut data = vec![0u8; count * 4];
    // Apply the operation to each pixel
    for p in 0..count {
        put_pixel(&mut data, p, operation(pixel_at(image, p), p));
    }
    new_image(width_of(image), height_of(image), data)
}

/// Builds a picture by calling `pixel(x, y)` for every position, row by row.
pub fn generate_image(
    width: usize,
    height: usize,
    mut pixel: impl FnMut(usize, usize) -> Px,
) -> Result<RgbaImage, EffectError> {
    let mut data = vec![0u8; width * height * 4];
    // Row by row, left to right
    for y in 0..height {
        for x in 0..width {
            put_pixel(&mut data, y * width + x, pixel(x, y));
        }
    }
    new_image(width, height, data)
}

/// Original: BilinearSample — clamped coordinates, per-channel bilinear blend, ClampToByte on the result.
pub fn bilinear_sample(image: &RgbaImage, x: f64, y: f64) -> Px {
    // 1. Clamp the sample position to the image and find the four neighbouring pixels
    let right = f64::from(image.width()) - 1.0;
    let bottom = f64::from(image.height()) - 1.0;
    let cx = clamp(x, 0.0, right);
    let cy = clamp(y, 0.0, bottom);
    let (x0, y0) = (cx.floor(), cy.floor());
    // The second neighbour is the next pixel, or the edge pixel itself at the border
    let x1 = if x0 < right { x0 + 1.0 } else { right };
    // Same for the row
    let y1 = if y0 < bottom { y0 + 1.0 } else { bottom };
    let (tx, ty) = (cx - x0, cy - y0);
    let (w, xi0, xi1, yi0, yi1) = (
        width_of(image),
        x0 as usize,
        x1 as usize,
        y0 as usize,
        y1 as usize,
    );
    let p00 = pixel_at(image, yi0 * w + xi0);
    let p10 = pixel_at(image, yi0 * w + xi1);
    let p01 = pixel_at(image, yi1 * w + xi0);
    let p11 = pixel_at(image, yi1 * w + xi1);
    // 2. Per channel: blend horizontally on both rows, then vertically
    let mix = |a: f64, b: f64, c: f64, d: f64| -> f64 {
        let top = a + (b - a) * tx;
        let bottom_row = c + (d - c) * tx;
        clamp_to_byte(top + (bottom_row - top) * ty)
    };
    px(
        mix(p00.r, p10.r, p01.r, p11.r),
        mix(p00.g, p10.g, p01.g, p11.g),
        mix(p00.b, p10.b, p01.b, p11.b),
        mix(p00.a, p10.a, p01.a, p11.a),
    )
}

/// Original: SampleClamped — bilinear with the coordinates clamped to the image.
pub fn sample_clamped(image: &RgbaImage, x: f64, y: f64) -> Px {
    bilinear_sample(image, x, y)
}

/// Original: SampleTransparent — transparent outside [0, size - 1], bilinear inside.
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn sample_transparent(image: &RgbaImage, x: f64, y: f64) -> Px {
    // Outside the pixel grid there is nothing to sample
    if x < 0.0 || x > f64::from(image.width()) - 1.0 || y < 0.0 || y > f64::from(image.height()) - 1.0 {
        return TRANSPARENT;
    }
    bilinear_sample(image, x, y)
}

/// Percentage 0..100 → x position in pixels (0 .. width - 1).
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn percentage_to_x(width: usize, percentage: f64) -> f64 {
    (clamp(percentage, 0.0, 100.0) / 100.0) * (width as f64 - 1.0).max(0.0)
}

/// Percentage 0..100 → y position in pixels (0 .. height - 1).
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn percentage_to_y(height: usize, percentage: f64) -> f64 {
    percentage_to_x(height, percentage)
}

/// Copy of the picture extended by `padding` pixels on every side with its edge pixels (clamp tiling).
pub fn pad_clamped(image: &RgbaImage, padding: usize) -> Result<RgbaImage, EffectError> {
    let (w, h) = (width_of(image) + padding * 2, height_of(image) + padding * 2);
    let pad = padding as i64;
    // Every output pixel copies the nearest source pixel
    generate_image(w, h, |x, y| pixel_clamped(image, x as i64 - pad, y as i64 - pad))
}

/// Crops `padding` pixels away from every side of a picture padded with `pad_clamped`.
pub fn crop_padding(image: &RgbaImage, padding: usize) -> Result<RgbaImage, EffectError> {
    let w = width_of(image).saturating_sub(padding * 2).max(1);
    let h = height_of(image).saturating_sub(padding * 2).max(1);
    let src_w = width_of(image);
    // Copy row by row
    generate_image(w, h, |x, y| pixel_at(image, (y + padding) * src_w + x + padding))
}

/// One-axis convolution on premultiplied floats; taps outside the picture are zero (decal).
fn convolve_axis(src: &[f32], width: usize, height: usize, kernel: &[f32], horizontal: bool) -> Vec<f32> {
    let mut out = vec![0f32; src.len()];
    let radius = (kernel.len() as i64 - 1) / 2;
    // A horizontal pass walks the rows along x, a vertical pass the columns along y
    let (length, lines) = if horizontal {
        (width, height)
    } else {
        (height, width)
    };
    // Every row (or column) is filtered independently
    for line in 0..lines {
        // Every position along it
        for pos in 0..length {
            let mut sum = [0f32; 4];
            // Weighted sum of the taps that fall inside the image
            for k in -radius..=radius {
                let at = pos as i64 + k;
                // Outside the image counts as transparent
                if at < 0 || at >= length as i64 {
                    continue;
                }
                let weight = kernel.get((k + radius) as usize).copied().unwrap_or(0.0);
                // Buffer offset of the tap (four floats per pixel)
                let index = if horizontal {
                    line * width + at as usize
                } else {
                    at as usize * width + line
                } * 4;
                // Accumulate the four channels
                for (c, slot) in sum.iter_mut().enumerate() {
                    *slot += src.get(index + c).copied().unwrap_or(0.0) * weight;
                }
            }
            // Buffer offset of the pixel that receives the sums
            let target = if horizontal {
                line * width + pos
            } else {
                pos * width + line
            } * 4;
            // Store the sums
            for (c, value) in sum.iter().enumerate() {
                // The target always exists; the guard only avoids indexing
                if let Some(slot) = out.get_mut(target + c) {
                    *slot = *value;
                }
            }
        }
    }
    out
}

/// Normalised Gaussian kernel for a sigma below 2.
fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    let radius = ((sigma * 3.0).ceil() as i64).max(1);
    let weights: Vec<f64> = (-radius..=radius)
        .map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f64 = weights.iter().sum();
    // Normalise so the kernel keeps the brightness
    weights.iter().map(|w| (w / sum) as f32).collect()
}

/// Pure blur on premultiplied floats along one axis (Gaussian kernel for the small sigmas the engine path does not take).
fn blur_axis(data: Vec<f32>, width: usize, height: usize, sigma: f64, horizontal: bool) -> Vec<f32> {
    // No blur on this axis
    if sigma <= 0.0 {
        return data;
    }
    convolve_axis(&data, width, height, &gaussian_kernel(sigma), horizontal)
}

/// Pure blur (decal edges), straight RGBA in and out; used for sigma below 2 where both implementations are the exact kernel.
pub fn blur_rgba_js(image: &RgbaImage, sigma_x: f64, sigma_y: f64) -> Result<RgbaImage, EffectError> {
    let (w, h) = (width_of(image), height_of(image));
    let mut premul = vec![0f32; w * h * 4];
    // 1. To premultiplied floats (blurring must weight colours by alpha)
    for p in 0..w * h {
        let c = pixel_at(image, p);
        let a = c.a / 255.0;
        // Colour channels weighted by alpha, alpha itself on the 0..255 scale
        for (i, v) in [c.r * a, c.g * a, c.b * a, a * 255.0].iter().enumerate() {
            // Store the channel (the slot always exists)
            if let Some(slot) = premul.get_mut(p * 4 + i) {
                *slot = *v as f32;
            }
        }
    }
    // 2. Horizontal then vertical
    let blurred = blur_axis(blur_axis(premul, w, h, sigma_x, true), w, h, sigma_y, false);
    let mut data = vec![0u8; w * h * 4];
    // 3. Back to straight bytes
    for p in 0..w * h {
        let at = |i: usize| f64::from(blurred.get(p * 4 + i).copied().unwrap_or(0.0));
        let a = at(3) / 255.0;
        // A fully transparent result has no colour
        if a <= 0.0 {
            continue;
        }
        put_pixel(&mut data, p, px(at(0) / a, at(1) / a, at(2) / a, a * 255.0));
    }
    new_image(w, h, data)
}

/// Gaussian blur through the raster engine for sigma ≥ 2 (decal tiling), else in pure code (`blurImage`).
pub fn blur_image(image: &RgbaImage, sigma_x: f64, sigma_y: f64) -> Result<RgbaImage, EffectError> {
    // Small sigma uses the exact kernel in both implementations
    if sigma_x.max(sigma_y) < 2.0 {
        return blur_rgba_js(image, sigma_x, sigma_y);
    }
    let source = Image::from_rgba(image)?;
    let mut surface = Surface::new(image.width(), image.height())?;
    let paint = Paint {
        image_filter: Some(ImageFilter::blur(
            sigma_x.max(0.0),
            sigma_y.max(0.0),
            TileMode::Decal,
        )?),
        ..Paint::default()
    };
    surface.draw_image(&source, 0.0, 0.0, Some(&paint))?;
    Ok(surface.read_rgba()?)
}

/// Original: CreateBlurredClamp — blur with the edge pixels extended, so the border does not fade to transparent.
pub fn blurred_clamp(image: &RgbaImage, radius: f64) -> Result<RgbaImage, EffectError> {
    // Tiny radius: nothing to blur
    if radius <= 0.01 {
        return Ok(image.clone());
    }
    let padding = ((radius * 2.0).ceil() as usize).max(2);
    let sigma = (radius / 3.0).max(0.001);
    crop_padding(&blur_image(&pad_clamped(image, padding)?, sigma, sigma)?, padding)
}

/// Original: ApplyTransparentBlur — blur where everything outside the picture counts as transparent.
pub fn transparent_blur(image: &RgbaImage, radius: f64) -> Result<RgbaImage, EffectError> {
    // Tiny radius: nothing to blur
    if radius <= 0.01 {
        return Ok(image.clone());
    }
    let padding = ((radius * 2.0).ceil() as usize).max(2);
    let (iw, ih) = (width_of(image), height_of(image));
    let (w, h) = (iw + padding * 2, ih + padding * 2);
    let mut data = vec![0u8; w * h * 4];
    // Copy the picture into the middle of the transparent frame, row by row
    for y in 0..ih {
        let from = y * iw * 4;
        let to = ((y + padding) * w + padding) * 4;
        // Both row slices exist for a picture that fits its frame
        if let (Some(src), Some(dst)) = (
            image.data().get(from..from + iw * 4),
            data.get_mut(to..to + iw * 4),
        ) {
            dst.copy_from_slice(src);
        }
    }
    let sigma = (radius / 3.0).max(0.001);
    crop_padding(&blur_image(&new_image(w, h, data)?, sigma, sigma)?, padding)
}

/// Original: ConvolutionHelper.Apply3x3 (clamp tiling): tap `kernel[row * 3 + col]` weighs the pixel at (x + col - 1, y + row - 1),
/// the sum is scaled by `gain`, `bias` (0..1) is added; with `convolve_alpha` the premultiplied RGBA is convolved in all channels.
pub fn convolve3x3(
    image: &RgbaImage,
    kernel: &[f64; 9],
    gain: f64,
    bias: f64,
    convolve_alpha: bool,
) -> Result<RgbaImage, EffectError> {
    let (w, h) = (width_of(image) as i64, height_of(image) as i64);
    // Alpha is the fourth convolved channel only on request
    let channels = if convolve_alpha { 4 } else { 3 };
    // Source values: premultiplied when alpha is convolved, straight otherwise
    let values: Vec<[f64; 4]> = (0..(w * h) as usize)
        .map(|p| {
            let c = pixel_at(image, p);
            // Premultiply the colour channels when the alpha takes part
            if convolve_alpha {
                [c.r * c.a / 255.0, c.g * c.a / 255.0, c.b * c.a / 255.0, c.a]
            } else {
                [c.r, c.g, c.b, c.a]
            }
        })
        .collect();
    let mut data = vec![0u8; (w * h) as usize * 4];
    // Every output pixel
    for y in 0..h {
        for x in 0..w {
            let mut sums = [0f64; 4];
            // Each convolved channel is the weighted sum over the 3x3 neighbourhood with clamped coordinates
            for (c, slot) in sums.iter_mut().enumerate().take(channels) {
                let mut sum = 0.0;
                // The three kernel rows and columns
                for row in 0..3i64 {
                    let sy = (y + row - 1).clamp(0, h - 1);
                    // Columns of the kernel row
                    for col in 0..3i64 {
                        let sx = (x + col - 1).clamp(0, w - 1);
                        let tap = kernel.get((row * 3 + col) as usize).copied().unwrap_or(0.0);
                        sum += tap * values.get((sy * w + sx) as usize).map_or(0.0, |v| v[c]);
                    }
                }
                *slot = clamp_to_byte(sum * gain + bias * 255.0);
            }
            let p = (y * w + x) as usize;
            // Alpha follows the pixel itself when it is not convolved; premultiplied colours are converted back
            let out = if convolve_alpha {
                let a = sums[3];
                // A transparent pixel is black; otherwise un-premultiply (capped at alpha)
                if a == 0.0 {
                    px(0.0, 0.0, 0.0, 0.0)
                } else {
                    px(
                        clamp_to_byte(sums[0].min(a) * (255.0 / a)),
                        clamp_to_byte(sums[1].min(a) * (255.0 / a)),
                        clamp_to_byte(sums[2].min(a) * (255.0 / a)),
                        a,
                    )
                }
            } else {
                px(sums[0], sums[1], sums[2], pixel_at(image, p).a)
            };
            put_pixel(&mut data, p, out);
        }
    }
    new_image(w as usize, h as usize, data)
}

/// Draws `top` onto `base` at an offset with source-over compositing (straight alpha), in place; parts outside are dropped.
pub fn composite_at(
    base: &mut [u8],
    base_w: usize,
    base_h: usize,
    top: &RgbaImage,
    offset_x: i64,
    offset_y: i64,
) {
    // Every top pixel that lands inside the base
    for y in 0..height_of(top) {
        for x in 0..width_of(top) {
            let (bx, by) = (x as i64 + offset_x, y as i64 + offset_y);
            // Outside the destination
            if bx < 0 || bx >= base_w as i64 || by < 0 || by >= base_h as i64 {
                continue;
            }
            let src = pixel_at(top, y * width_of(top) + x);
            let to = by as usize * base_w + bx as usize;
            // The destination pixel; a short buffer ends the blend of this pixel
            let dst = match base.get(to * 4..to * 4 + 4) {
                Some([r, g, b, a]) => px(f64::from(*r), f64::from(*g), f64::from(*b), f64::from(*a)),
                _ => continue,
            };
            let (sa, da) = (src.a / 255.0, dst.a / 255.0);
            let out_a = sa + da * (1.0 - sa);
            // Fully transparent result
            if out_a <= 0.0 {
                continue;
            }
            // Blend each colour channel with the weights of the two alphas
            let mix = |s: f64, d: f64| clamp_to_byte((s * sa + d * da * (1.0 - sa)) / out_a);
            put_pixel(
                base,
                to,
                px(
                    mix(src.r, dst.r),
                    mix(src.g, dst.g),
                    mix(src.b, dst.b),
                    clamp_to_byte(out_a * 255.0),
                ),
            );
        }
    }
}

/// `System.Random(seed)`: Knuth's subtractive generator, so seeded effects match the original.
pub struct DotNetRandom {
    seed_array: [i32; 56],
    inext: usize,
    inextp: usize,
}

impl DotNetRandom {
    /// A generator for a seed.
    pub fn new(seed: i32) -> Self {
        const MBIG: i32 = i32::MAX;
        const MSEED: i32 = 161_803_398;
        let mut seed_array = [0i32; 56];
        // Int32.MinValue has no absolute value; the original maps it to Int32.MaxValue
        let subtraction = if seed == i32::MIN { MBIG } else { seed.abs() };
        let mut mj = MSEED - subtraction;
        seed_array[55] = mj;
        let mut mk = 1i32;
        // Fill the table in the odd order the algorithm prescribes (index 21 * i mod 55)
        for i in 1..55usize {
            let ii = (21 * i) % 55;
            seed_array[ii] = mk;
            mk = mj.wrapping_sub(mk);
            // Keep values non-negative
            if mk < 0 {
                mk = mk.wrapping_add(MBIG);
            }
            mj = seed_array[ii];
        }
        // Scramble four times
        for _ in 1..5 {
            for i in 1..56usize {
                let other = seed_array[1 + ((i + 30) % 55)];
                seed_array[i] = seed_array[i].wrapping_sub(other);
                // Keep values non-negative
                if seed_array[i] < 0 {
                    seed_array[i] = seed_array[i].wrapping_add(MBIG);
                }
            }
        }
        Self {
            seed_array,
            inext: 0,
            inextp: 21,
        }
    }

    /// The raw sample.
    fn internal_sample(&mut self) -> i32 {
        let mut next = self.inext + 1;
        let mut nextp = self.inextp + 1;
        // The two cursors wrap around the 55 element table (index 0 is unused)
        if next >= 56 {
            next = 1;
        }
        // Second cursor wraps the same way
        if nextp >= 56 {
            nextp = 1;
        }
        let mut result = self.seed_array[next].wrapping_sub(self.seed_array[nextp]);
        // MBIG is reserved, negative values are lifted
        if result == i32::MAX {
            result -= 1;
        }
        // Lift negatives
        if result < 0 {
            result = result.wrapping_add(i32::MAX);
        }
        self.seed_array[next] = result;
        self.inext = next;
        self.inextp = nextp;
        result
    }

    /// Uniform double in [0, 1).
    pub fn next_double(&mut self) -> f64 {
        f64::from(self.internal_sample()) * (1.0 / f64::from(i32::MAX))
    }

    /// Non-negative int32 (`Next()`).
    #[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
    pub fn next_raw(&mut self) -> i32 {
        self.internal_sample()
    }

    /// An int below `max` (`Next(max)`).
    pub fn next_below(&mut self, max: i64) -> i64 {
        (self.next_double() * max as f64).trunc() as i64
    }

    /// An int in [min, max) (`Next(min, max)`).
    pub fn next_range(&mut self, min: i64, max: i64) -> i64 {
        (self.next_double() * (max - min) as f64).trunc() as i64 + min
    }
}

/// The uniform random source of an effect run: the context's, or a time-seeded generator (`Random.Shared`).
pub struct Rand {
    source: Option<Arc<dyn Fn() -> f64 + Send + Sync>>,
    state: Cell<u64>,
}

impl Rand {
    /// The source of a context.
    pub fn new(context: &EffectContext) -> Self {
        // Process default: seeded from the clock
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64)
            | 1;
        Self {
            source: context.random.clone(),
            state: Cell::new(seed),
        }
    }

    /// A number in [0, 1).
    pub fn next(&self) -> f64 {
        // The injected source wins (tests fix it)
        if let Some(source) = &self.source {
            return source();
        }
        // xorshift64*: enough for visual noise
        let mut x = self.state.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state.set(x);
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Original: `Random.Shared.Next(min, max)` — integer in [min, max).
    pub fn next_int(&self, min: i64, max: i64) -> i64 {
        min + (self.next() * (max - min) as f64).floor() as i64
    }
}

/// An image-space rectangle.
pub fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect<ImageSpace> {
    Rect::new(x, y, width, height)
}

/// An image-space point.
pub fn point(x: f64, y: f64) -> Point<ImageSpace> {
    Point::new(x, y)
}

/// A filled anti-aliased paint.
pub fn fill_paint(color: Px) -> Paint {
    Paint {
        color: rgba_of(color),
        ..Paint::default()
    }
}

/// A stroked anti-aliased paint.
pub fn stroke_paint(color: Px, width: f64) -> Paint {
    Paint {
        color: rgba_of(color),
        style: PaintStyle::Stroke,
        stroke_width: width,
        ..Paint::default()
    }
}

/// A drawing surface with a few shorthand shape calls.
pub struct Canvas {
    /// The underlying surface.
    pub surface: Surface,
}

impl Canvas {
    /// A transparent surface.
    pub fn new(width: usize, height: usize) -> Result<Self, EffectError> {
        Ok(Self {
            surface: Surface::new(width as u32, height as u32)?,
        })
    }

    /// A surface holding a copy of the picture.
    pub fn from_image(image: &RgbaImage) -> Result<Self, EffectError> {
        let mut canvas = Self::new(width_of(image), height_of(image))?;
        canvas.draw_picture(image, 0.0, 0.0)?;
        Ok(canvas)
    }

    /// Fills the whole surface with a colour (replacing what is there).
    pub fn clear(&mut self, color: Px) {
        self.surface.clear(rgba_of(color));
    }

    /// Draws a rectangle.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, paint: &Paint) -> Result<(), EffectError> {
        Ok(self.surface.draw_rect(rect(x, y, w, h), paint)?)
    }

    /// Draws a rounded rectangle.
    pub fn round_rect(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        rx: f64,
        paint: &Paint,
    ) -> Result<(), EffectError> {
        Ok(self.surface.draw_round_rect(rect(x, y, w, h), rx, rx, paint)?)
    }

    /// Draws an oval inscribed in a rectangle.
    pub fn oval(&mut self, x: f64, y: f64, w: f64, h: f64, paint: &Paint) -> Result<(), EffectError> {
        Ok(self.surface.draw_oval(rect(x, y, w, h), paint)?)
    }

    /// Draws a circle.
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, paint: &Paint) -> Result<(), EffectError> {
        self.oval(cx - r, cy - r, r * 2.0, r * 2.0, paint)
    }

    /// Draws a line.
    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, paint: &Paint) -> Result<(), EffectError> {
        Ok(self.surface.draw_line(point(x1, y1), point(x2, y2), paint)?)
    }

    /// Draws a path.
    pub fn path(&mut self, path: &sx_raster::Path, paint: &Paint) -> Result<(), EffectError> {
        Ok(self.surface.draw_path(path, paint)?)
    }

    /// Draws a picture with its top-left corner at (x, y).
    pub fn draw_picture(&mut self, image: &RgbaImage, x: f64, y: f64) -> Result<(), EffectError> {
        Ok(self.surface.draw_image(&Image::from_rgba(image)?, x, y, None)?)
    }

    /// Draws a picture through a paint (filters, blend mode).
    pub fn draw_picture_with(
        &mut self,
        image: &RgbaImage,
        x: f64,
        y: f64,
        paint: &Paint,
    ) -> Result<(), EffectError> {
        Ok(self
            .surface
            .draw_image(&Image::from_rgba(image)?, x, y, Some(paint))?)
    }

    /// The pixels drawn so far.
    pub fn finish(self) -> Result<RgbaImage, EffectError> {
        Ok(self.surface.read_rgba()?)
    }
}
