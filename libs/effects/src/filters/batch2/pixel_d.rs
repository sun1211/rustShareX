//! Filter batch 2, part B: Dithering, DoubleExposure, DreamGlow, EdgeDetect, EdgeFeather, Emboss.
//!
//! Original: `ImageEffects/Filters/{Dithering, DoubleExposure, DreamGlow, EdgeDetect, EdgeFeather, Emboss}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-d.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        dithering(),
        double_exposure(),
        dream_glow(),
        edge_detect(),
        edge_feather(),
        emboss(),
    ]
}

/// Original: QuantizeChannel — snaps a 0..255 value to the nearest of `levels` evenly spaced levels.
fn quantize_level(value: f64, levels: f64) -> f64 {
    let clamped = clamp(value, 0.0, 255.0) / 255.0;
    let steps = levels - 1.0;
    clamp_to_byte(((clamped * steps).round_ties_even() / steps) * 255.0)
}

/// Original: Quantize — the nearest colour of the palette for a (possibly out-of-range) colour.
fn quantize_to_palette(r: f64, g: f64, b: f64, palette: &str) -> [f64; 3] {
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    // Each palette has its own nearest-colour rule
    match palette {
        // 1-bit: black or white by luminance
        "OneBitBW" => {
            // Threshold at half brightness
            let bw = if luma >= 128.0 { 255.0 } else { 0.0 };
            [bw, bw, bw]
        }
        // Web safe: six levels per channel
        "WebSafe216" => [
            quantize_level(r, 6.0),
            quantize_level(g, 6.0),
            quantize_level(b, 6.0),
        ],
        // RGB332: eight levels for red and green, four for blue
        "RGB332" => [
            quantize_level(r, 8.0),
            quantize_level(g, 8.0),
            quantize_level(b, 4.0),
        ],
        // Grayscale 4: four gray levels by luminance
        _ => {
            let gray = quantize_level(luma, 4.0);
            [gray, gray, gray]
        }
    }
}

const BAYER_4X4: [f64; 16] = [
    0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0,
];

/// Adds a share of the error to a neighbour (ignored outside the image) and keeps it in range.
fn spread(work: &mut [[f64; 3]], width: usize, height: usize, x: i64, y: i64, error: [f64; 3], factor: f64) {
    // Outside the picture
    if x < 0 || x >= width as i64 || y < 0 || y >= height as i64 {
        return;
    }
    // The neighbour's working colour
    if let Some(slot) = work.get_mut(y as usize * width + x as usize) {
        // Each channel takes its share of the error
        for (value, e) in slot.iter_mut().zip(error) {
            *value = clamp(*value + e * factor, 0.0, 255.0);
        }
    }
}

/// Original: ApplyFloydSteinberg — error diffusion with optional serpentine scanning.
fn floyd_steinberg(image: &sx_raster::RgbaImage, palette: &str, serpentine: bool) -> Vec<[f64; 3]> {
    let (width, height) = (width_of(image), height_of(image));
    // Working copies of the colour channels that accumulate the diffused error
    let mut work: Vec<[f64; 3]> = (0..width * height)
        .map(|i| {
            let c = pixel_at(image, i);
            [c.r, c.g, c.b]
        })
        .collect();
    let mut out = vec![[0.0; 3]; width * height];
    // Row by row
    for y in 0..height {
        // Odd rows run right to left in serpentine mode
        let reverse = serpentine && (y & 1) == 1;
        // Odd rows scan backwards in serpentine mode
        let dir: i64 = if reverse { -1 } else { 1 };
        // Every pixel in scan order
        for step in 0..width {
            // A reversed row starts at its last pixel
            let x = if reverse { width - 1 - step } else { step };
            let index = y * width + x;
            let current = work.get(index).copied().unwrap_or([0.0; 3]);
            let q = quantize_to_palette(current[0], current[1], current[2], palette);
            // The slot always exists for an in-range pixel
            if let Some(slot) = out.get_mut(index) {
                *slot = q;
            }
            let error = [current[0] - q[0], current[1] - q[1], current[2] - q[2]];
            let (xi, yi) = (x as i64, y as i64);
            // The classic 7/16, 3/16, 5/16, 1/16 weights, mirrored when scanning right to left
            spread(&mut work, width, height, xi + dir, yi, error, 7.0 / 16.0);
            spread(&mut work, width, height, xi - dir, yi + 1, error, 3.0 / 16.0);
            spread(&mut work, width, height, xi, yi + 1, error, 5.0 / 16.0);
            spread(&mut work, width, height, xi + dir, yi + 1, error, 1.0 / 16.0);
        }
    }
    out
}

/// Original: ApplyBayer — ordered dithering with a 4x4 threshold matrix.
fn bayer(image: &sx_raster::RgbaImage, palette: &str) -> Vec<[f64; 3]> {
    let (width, height) = (width_of(image), height_of(image));
    let mut out = Vec::with_capacity(width * height);
    // Every pixel gets a position dependent bias before it is quantized
    for y in 0..height {
        // One row
        for x in 0..width {
            let c = pixel_at(image, y * width + x);
            let bias = (BAYER_4X4.get((y & 3) * 4 + (x & 3)).copied().unwrap_or(0.0) / 16.0 - 0.5) * 36.0;
            out.push(quantize_to_palette(c.r + bias, c.g + bias, c.b + bias, palette));
        }
    }
    out
}

fn dithering() -> Arc<dyn ImageEffect> {
    fx(
        "dithering",
        "Dithering",
        "grid_2x2_check",
        "Applies dithering to reduce color depth with various methods and palettes.",
        vec![
            eparam(
                "method",
                "Method",
                "FloydSteinberg",
                &[("Floyd-Steinberg", "FloydSteinberg"), ("Bayer 4x4", "Bayer4x4")],
            ),
            eparam(
                "palette",
                "Palette",
                "OneBitBW",
                &[
                    ("1-bit B&W", "OneBitBW"),
                    ("Web safe 216", "WebSafe216"),
                    ("RGB332", "RGB332"),
                    ("Grayscale 4", "Grayscale4"),
                ],
            ),
            bparam("serpentine", "Serpentine", true),
            fslider("strength", "Strength", 0.0, 100.0, 100.0),
        ],
        |image, v, _| {
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            // Nothing to dither
            if image.width() == 0 || image.height() == 0 || strength <= 0.0 {
                return Ok(image.clone());
            }
            let palette = s(v, "palette");
            // The method picks ordered or error-diffusion dithering
            let dithered = if s(v, "method") == "Bayer4x4" {
                bayer(image, &palette)
            } else {
                floyd_steinberg(image, &palette, b(v, "serpentine"))
            };
            // Strength blends the original with the dithered picture
            map_pixels(image, |c, i| {
                let d = dithered.get(i).copied().unwrap_or([0.0; 3]);
                px(
                    clamp_to_byte(lerp(c.r, d[0], strength)),
                    clamp_to_byte(lerp(c.g, d[1], strength)),
                    clamp_to_byte(lerp(c.b, d[2], strength)),
                    c.a,
                )
            })
        },
    )
}

fn double_exposure() -> Arc<dyn ImageEffect> {
    fx(
        "double_exposure",
        "Double exposure",
        "images",
        "Blends a blurred ghost of the image over itself to simulate double exposure.",
        vec![
            fslider("blend_amount", "Blend amount", 0.0, 100.0, 62.0),
            inum("offset_x", "Offset X", -500.0, 500.0, 22.0),
            inum("offset_y", "Offset Y", -500.0, 500.0, -14.0),
            fslider("ghost_blur", "Ghost blur", 0.0, 30.0, 8.0),
            fslider("highlight_bias", "Highlight bias", 0.0, 100.0, 55.0),
            fslider("contrast", "Contrast", 50.0, 200.0, 112.0),
        ],
        |image, v, _| {
            let blend = clamp(n(v, "blend_amount"), 0.0, 100.0) / 100.0;
            let blur = clamp(n(v, "ghost_blur"), 0.0, 30.0);
            let highlight_bias = clamp(n(v, "highlight_bias"), 0.0, 100.0) / 100.0;
            let contrast = clamp(n(v, "contrast"), 50.0, 200.0) / 100.0;
            let (offset_x, offset_y) = (n(v, "offset_x"), n(v, "offset_y"));
            // Nothing to blend, blur or move
            if blend <= 0.0001 && blur <= 0.0001 && offset_x == 0.0 && offset_y == 0.0 {
                return Ok(image.clone());
            }
            let w = width_of(image);
            // The ghost is the (edge-extended) blurred picture, or the picture itself when the blur is tiny
            let ghost_image = if blur > 0.01 {
                blurred_clamp(image, blur)?
            } else {
                image.clone()
            };
            map_pixels(image, |src, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                let ghost = bilinear_sample(&ghost_image, x - offset_x, y - offset_y);
                let ghost_lum = luminance01(ghost);
                // The ghost is pulled towards a warm-tinted luminance before its contrast is adjusted
                let ghost_r = apply_contrast(
                    lerp(ghost.r / 255.0, ghost_lum * (1.12 + highlight_bias * 0.48), 0.68),
                    contrast,
                );
                let ghost_g = apply_contrast(lerp(ghost.g / 255.0, ghost_lum * 0.95, 0.78), contrast);
                let ghost_b = apply_contrast(lerp(ghost.b / 255.0, ghost_lum * 0.82, 0.84), contrast);
                let local_blend = blend * (0.55 + ghost_lum * 0.45);
                let (sr, sg, sb) = (src.r / 255.0, src.g / 255.0, src.b / 255.0);
                px(
                    clamp_to_byte(lerp(sr, screen(sr, ghost_r), local_blend) * 255.0),
                    clamp_to_byte(lerp(sg, screen(sg, ghost_g), local_blend * 0.92) * 255.0),
                    clamp_to_byte(lerp(sb, screen(sb, ghost_b), local_blend * 0.88) * 255.0),
                    src.a,
                )
            })
        },
    )
}

fn dream_glow() -> Arc<dyn ImageEffect> {
    fx(
        "dream_glow",
        "Dream glow",
        "cloud",
        "Creates a dreamy soft glow by blending a blurred copy over the original.",
        vec![
            islider("radius", "Blur radius", 1.0, 50.0, 15.0),
            fslider("opacity", "Blend opacity", 0.0, 100.0, 50.0),
        ],
        |image, v, _| {
            let alpha = clamp(n(v, "opacity") / 100.0, 0.0, 1.0);
            let radius = n(v, "radius");
            // No blend or no blur: unchanged
            if alpha <= 0.0 || radius <= 0.0 {
                return Ok(image.clone());
            }
            // 1. Blurred copy (sigma = radius)
            let blurred = blur_image(image, radius, radius)?;
            // 2. The glow layer is a white paint whose alpha is the byte (255 * opacity), screened over the original in premultiplied space
            let layer_alpha = (255.0 * alpha).trunc() / 255.0;
            // A fully transparent result stays transparent black through map_pixels
            map_pixels(image, |src, p| {
                let blur = pixel_at(&blurred, p);
                let da = src.a / 255.0;
                let sa = (blur.a / 255.0) * layer_alpha;
                let out_alpha = sa + da - sa * da;
                // A fully transparent result has no colour
                if out_alpha <= 0.0 {
                    return TRANSPARENT;
                }
                // Screen on the premultiplied colours: S + D - S * D
                let mix = |b: f64, d: f64| {
                    let s = (b / 255.0) * sa;
                    let d = (d / 255.0) * da;
                    clamp_to_byte(((s + d - s * d) / out_alpha) * 255.0)
                };
                px(
                    mix(blur.r, src.r),
                    mix(blur.g, src.g),
                    mix(blur.b, src.b),
                    clamp_to_byte(out_alpha * 255.0),
                )
            })
        },
    )
}

// Both pass a raw bias of 127 (0..1 units), so the result saturates exactly like in the original
fn edge_detect() -> Arc<dyn ImageEffect> {
    fx(
        "edge_detect",
        "Edge detect",
        "scan_search",
        "Detects visible edges in the image.",
        vec![],
        |image, _, _| {
            convolve3x3(
                image,
                &[-1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                1.0,
                127.0,
                false,
            )
        },
    )
}

fn emboss() -> Arc<dyn ImageEffect> {
    fx(
        "emboss",
        "Emboss",
        "stamp",
        "Applies an emboss effect.",
        vec![],
        |image, _, _| {
            convolve3x3(
                image,
                &[-1.0, 0.0, -1.0, 0.0, 4.0, 0.0, -1.0, 0.0, -1.0],
                1.0,
                127.0,
                false,
            )
        },
    )
}

fn edge_feather() -> Arc<dyn ImageEffect> {
    /// Pixels with an alpha above this count as solid when the feather mask is built.
    const MASK_THRESHOLD: f64 = 16.0;
    fx(
        "edge_feather",
        "Edge feather",
        "circle_dashed",
        "Softens the edges of non-transparent regions with a feathered alpha falloff.",
        vec![fslider("radius", "Radius", 0.0, 100.0, 12.0)],
        |image, v, _| {
            let radius = clamp(n(v, "radius"), 0.0, 100.0);
            // Empty picture or no feathering
            if image.width() == 0 || image.height() == 0 || radius <= 0.01 {
                return Ok(image.clone());
            }
            // 1. Binary mask of the solid area (alpha above the threshold is solid)
            let mask = map_pixels(image, |c, _| {
                // Solid pixels are opaque white, the rest transparent black
                if c.a > MASK_THRESHOLD {
                    px(255.0, 255.0, 255.0, 255.0)
                } else {
                    TRANSPARENT
                }
            })?;
            // 2. Blur it with the outside counted as transparent, so the picture border feathers too
            let feathered = transparent_blur(&mask, radius)?;
            // 3. The colours are kept, the alpha is multiplied by the feathered mask
            map_pixels(image, |c, p| {
                px(
                    c.r,
                    c.g,
                    c.b,
                    clamp_to_byte(c.a * (pixel_at(&feathered, p).a / 255.0)),
                )
            })
        },
    )
}
