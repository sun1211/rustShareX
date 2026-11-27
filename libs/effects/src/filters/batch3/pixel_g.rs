//! Filter batch 3, part B: InnerShadow, JpegArtifact, LensBlur.
//!
//! Original: `ImageEffects/Filters/{InnerShadow, JpegArtifact, LensBlur}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-g.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![inner_shadow(), jpeg_artifact(), lens_blur()]
}

fn inner_shadow() -> Arc<dyn ImageEffect> {
    fx(
        "inner_shadow",
        "Inner shadow",
        "square_dashed",
        "Adds an inner shadow along the edges of opaque regions.",
        vec![
            fslider("opacity", "Opacity", 0.0, 100.0, 70.0),
            islider("size", "Size", 0.0, 300.0, 20.0),
            cparam("color", "Color", [0, 0, 0, 255]),
            inum("offset_x", "Offset X", -300.0, 300.0, 0.0),
            inum("offset_y", "Offset Y", -300.0, 300.0, 0.0),
        ],
        |image, v, _| {
            let opacity = clamp(n(v, "opacity"), 0.0, 100.0) / 100.0;
            let size = clamp(n(v, "size"), 0.0, 300.0);
            let (offset_x, offset_y) = (n(v, "offset_x") as i64, n(v, "offset_y") as i64);
            let color = col(v, "color");
            // Invisible shadow
            if opacity <= 0.0 || (size <= 0.0 && offset_x == 0 && offset_y == 0) || color.a == 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            // 1. The alpha mask of the picture moved by minus the offset (what is pushed in from outside is transparent)
            let mask = generate_image(w, h, |x, y| {
                let (sx, sy) = (x as i64 + offset_x, y as i64 + offset_y);
                // No source pixel there
                if sx < 0 || sx >= w as i64 || sy < 0 || sy >= h as i64 {
                    return TRANSPARENT;
                }
                let a = pixel_at(image, sy as usize * w + sx as usize).a;
                px(a, a, a, a)
            })?;
            // 2. Blur the mask with the outside counted as transparent (radius is half the size)
            let blurred = if size > 0.0 {
                transparent_blur(&mask, size / 2.0)?
            } else {
                mask
            };
            let color_alpha = color.a / 255.0;
            // 3. Where the picture is more opaque than the shifted, blurred mask, the shadow colour shows
            map_pixels(image, |c, p| {
                let source_alpha = c.a / 255.0;
                // Transparent pixels are copied
                if source_alpha <= 0.0 {
                    return c;
                }
                let inner_coverage = clamp01(source_alpha - pixel_at(&blurred, p).a / 255.0);
                let mix = inner_coverage * opacity * color_alpha;
                px(
                    lerp(c.r, color.r, mix),
                    lerp(c.g, color.g, mix),
                    lerp(c.b, color.b, mix),
                    c.a,
                )
            })
        },
    )
}

/// Original: ToYCbCr — full-range BT.601 on 0..255 values.
fn to_ycbcr(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    (
        0.299 * r + 0.587 * g + 0.114 * b,
        128.0 - 0.168736 * r - 0.331264 * g + 0.5 * b,
        128.0 + 0.5 * r - 0.418688 * g - 0.081312 * b,
    )
}

/// Original: BoundaryFactor — 1 within two pixels of a block edge, else 0.
fn boundary_factor(x: usize, y: usize, block_size: usize) -> f64 {
    // Position inside the block on both axes
    let (local_x, local_y) = (x % block_size, y % block_size);
    // Inside the one-pixel seam at the block edges the factor is 1
    let fx = if local_x <= 1 || local_x + 2 >= block_size {
        1.0
    } else {
        0.0
    };
    // The same for the vertical seam
    let fy = if local_y <= 1 || local_y + 2 >= block_size {
        1.0
    } else {
        0.0
    };
    f64::max(fx, fy)
}

/// The picture compressed block by block (quantised luma/chroma).
fn jpeg_blocks(
    image: &sx_raster::RgbaImage,
    block_size: usize,
    amount: f64,
    chroma_bleed: f64,
) -> Result<sx_raster::RgbaImage, crate::error::EffectError> {
    let (w, h) = (width_of(image), height_of(image));
    let luma_step = 1.0 + amount * 22.0;
    let chroma_step = 2.0 + amount * 38.0;
    let mut data = vec![0u8; w * h * 4];
    // 1. Per block: average luma/chroma, pull the pixels towards it, quantize with coarse steps (chroma coarser than luma)
    for by in (0..h).step_by(block_size) {
        let y1 = h.min(by + block_size);
        // Blocks of the row
        for bx in (0..w).step_by(block_size) {
            let x1 = w.min(bx + block_size);
            let (mut avg_y, mut avg_cb, mut avg_cr, mut count) = (0.0, 0.0, 0.0, 0usize);
            // Sum the block
            for y in by..y1 {
                for x in bx..x1 {
                    let c = pixel_at(image, y * w + x);
                    let (yy, cb, cr) = to_ycbcr(c.r, c.g, c.b);
                    avg_y += yy;
                    avg_cb += cb;
                    avg_cr += cr;
                    count += 1;
                }
            }
            // Average (blocks always have pixels, the guard mirrors the original)
            if count > 0 {
                avg_y /= count as f64;
                avg_cb /= count as f64;
                avg_cr /= count as f64;
            }
            // Re-encode every pixel of the block
            for y in by..y1 {
                for x in bx..x1 {
                    let c = pixel_at(image, y * w + x);
                    let (yy, cb, cr) = to_ycbcr(c.r, c.g, c.b);
                    let chroma_pull = 0.15 + chroma_bleed * 0.7 + amount * 0.08;
                    let quant_y = (lerp(yy, avg_y, amount * 0.16) / luma_step).round_ties_even() * luma_step;
                    let quant_cb =
                        (lerp(cb, avg_cb, chroma_pull) / chroma_step).round_ties_even() * chroma_step;
                    let quant_cr =
                        (lerp(cr, avg_cr, chroma_pull) / chroma_step).round_ties_even() * chroma_step;
                    put_pixel(
                        &mut data,
                        y * w + x,
                        px(
                            quant_y + 1.402 * (quant_cr - 128.0),
                            quant_y - 0.344136 * (quant_cb - 128.0) - 0.714136 * (quant_cr - 128.0),
                            quant_y + 1.772 * (quant_cb - 128.0),
                            c.a,
                        ),
                    );
                }
            }
        }
    }
    new_image(w, h, data)
}

fn jpeg_artifact() -> Arc<dyn ImageEffect> {
    fx(
        "jpeg_artifact",
        "JPEG artifact",
        "file_image",
        "Simulates JPEG compression artifacts with blocking and ringing.",
        vec![
            fslider("compression", "Compression", 0.0, 100.0, 62.0),
            islider("block_size", "Block size", 4.0, 32.0, 8.0),
            fslider("chroma_bleed", "Chroma bleed", 0.0, 100.0, 45.0),
            fslider("ringing", "Ringing", 0.0, 100.0, 28.0),
        ],
        |image, v, _| {
            let amount = clamp(n(v, "compression"), 0.0, 100.0) / 100.0;
            let block_size = clamp(n(v, "block_size"), 4.0, 32.0) as usize;
            let chroma_bleed = clamp(n(v, "chroma_bleed"), 0.0, 100.0) / 100.0;
            let ringing = clamp(n(v, "ringing"), 0.0, 100.0) / 100.0;
            // Nothing to degrade
            if amount <= 0.0001 && ringing <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let compressed = jpeg_blocks(image, block_size, amount, chroma_bleed)?;
            // No ringing: done
            if ringing <= 0.0001 {
                return Ok(compressed);
            }
            let lum_at = |x: usize, y: usize| {
                let c = pixel_at(&compressed, y * w + x);
                luminance(px(c.r, c.g, c.b, 255.0))
            };
            // 2. Ringing: near block borders an oscillating copy of the local edge strength is added
            generate_image(w, h, |x, y| {
                let c = pixel_at(&compressed, y * w + x);
                let boundary = boundary_factor(x, y, block_size);
                // Inside a block: copy
                if boundary <= 0.0 {
                    return c;
                }
                let edge = (lum_at((w - 1).min(x + 1), y) - lum_at(x.saturating_sub(1), y)
                    + (lum_at(x, (h - 1).min(y + 1)) - lum_at(x, y.saturating_sub(1))))
                    * 0.25;
                let oscillation =
                    ((x + y) as f64 * 0.82 + ((x / block_size) + (y / block_size)) as f64 * 1.7).sin();
                let sharpen = edge * oscillation * ringing * boundary * 0.32;
                px(
                    c.r + sharpen * 1.05,
                    c.g + sharpen * 0.86,
                    c.b - sharpen * 0.3,
                    c.a,
                )
            })
        },
    )
}

/// One tap of the disc kernel.
struct KernelOffset {
    x: i64,
    y: i64,
    weight: f64,
}

/// Original: BuildDiskKernel — every integer offset inside the disc, weighted down towards the rim (aperture falloff).
fn build_disk_kernel(radius: i64) -> Vec<KernelOffset> {
    let mut offsets = Vec::new();
    // Scan the bounding square
    for y in -radius..=radius {
        for x in -radius..=radius {
            let dist_sq = x * x + y * y;
            // Outside the disc
            if dist_sq > radius * radius {
                continue;
            }
            offsets.push(KernelOffset {
                x,
                y,
                weight: 1.0 - (dist_sq as f64).sqrt() * (1.0 / radius as f64) * 0.35,
            });
        }
    }
    offsets
}

fn lens_blur() -> Arc<dyn ImageEffect> {
    fx(
        "lens_blur",
        "Lens blur (bokeh)",
        "aperture",
        "Applies a disc-shaped lens blur with highlight boost.",
        vec![
            islider("radius", "Radius", 1.0, 15.0, 8.0),
            fslider("highlight_threshold", "Highlight threshold", 0.0, 100.0, 70.0),
            fslider("highlight_boost", "Highlight boost", 0.0, 200.0, 85.0),
        ],
        |image, v, _| {
            let radius = clamp(n(v, "radius"), 1.0, 15.0);
            let threshold = clamp(n(v, "highlight_threshold"), 0.0, 100.0) / 100.0;
            let boost = clamp(n(v, "highlight_boost"), 0.0, 200.0) / 100.0;
            let use_boost = boost > 0.001;
            let threshold_inv = 1.0 / (1.0 - threshold).max(0.0001);
            // A radius of one without boost does not blur
            if radius <= 1.0 && boost <= 0.01 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image) as i64, height_of(image) as i64);
            let kernel = build_disk_kernel(radius as i64);
            // Luminance of every pixel, used to weight the highlights
            let lum: Vec<f64> = if use_boost {
                (0..(w * h) as usize)
                    .map(|i| {
                        let c = pixel_at(image, i);
                        luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
                    })
                    .collect()
            } else {
                Vec::new()
            };
            // Every pixel is the weighted average of the disc around it
            generate_image(w as usize, h as usize, |x, y| {
                let (mut sum_r, mut sum_g, mut sum_b, mut sum_a, mut sum_w) = (0.0, 0.0, 0.0, 0.0, 0.0);
                // Every tap of the disc
                for k in &kernel {
                    let sx = (w - 1).min(0.max(x as i64 + k.x));
                    let sy = (h - 1).min(0.max(y as i64 + k.y));
                    let index = (sy * w + sx) as usize;
                    let mut highlight_weight = 1.0;
                    let tap_lum = lum.get(index).copied().unwrap_or(0.0);
                    // Bright taps weigh more, which makes highlights bloom into bokeh discs
                    if use_boost && tap_lum > threshold {
                        highlight_weight += ((tap_lum - threshold) * threshold_inv) * boost;
                    }
                    let weight = k.weight * highlight_weight;
                    let c = pixel_at(image, index);
                    sum_r += c.r * weight;
                    sum_g += c.g * weight;
                    sum_b += c.b * weight;
                    sum_a += c.a * weight;
                    sum_w += weight;
                }
                // No weight at all: keep the pixel
                if sum_w <= 0.0001 {
                    return pixel_at(image, y * w as usize + x);
                }
                px(sum_r / sum_w, sum_g / sum_w, sum_b / sum_w, sum_a / sum_w)
            })
        },
    )
}
