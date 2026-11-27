//! Filter batch 1, part B: CRT, CandyCaneBorder, CartoonStickerCutout, ChalkDrawing, ChromaticAberration, ClaymationTexture,
//! Clouds, ColorDepth, ColorSplash, ConvolutionMatrix, Crosshatch.
//!
//! Original: `ImageEffects/Filters/{CRT, CandyCaneBorder, CartoonStickerCutout, ChalkDrawing, ChromaticAberration,
//! ClaymationTexture, Clouds, ColorDepth, ColorSplash, ConvolutionMatrix, Crosshatch}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-b.ts`.
// The literals 0.70710678 and 0.7071 are the original's own (single precision / rounded); they are kept so the output matches.
#![allow(clippy::approx_constant)]

use super::super::common::*;
use super::super::dsl::*;
use super::pixel_a::random_seed;
use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        crt(),
        candy_cane_border(),
        cartoon_sticker_cutout(),
        chalk_drawing(),
        chromatic_aberration(),
        claymation_texture(),
        clouds(),
        color_depth(),
        color_splash(),
        convolution_matrix(),
        crosshatch(),
    ]
}

/// Shadow-mask tint of the three phosphor columns: [red, green, blue] multipliers by `x % 3`.
const CRT_MASKS: [[f64; 3]; 3] = [[1.06, 0.97, 0.93], [0.93, 1.06, 0.97], [0.97, 0.93, 1.06]];

/// One noise value of the CRT grain: C# integer division truncates toward zero.
fn crt_noise(hash: u32, amplitude: i64) -> i64 {
    (i64::from(hash & 0xff) - 128) * amplitude / 128
}

fn crt() -> Arc<dyn ImageEffect> {
    fx(
        "crt",
        "CRT",
        "monitor",
        "Simulates a CRT monitor with scanlines, RGB shift, noise, and vignette.",
        vec![
            fslider("scanlineStrength", "Scanline strength", 0.0, 100.0, 35.0),
            islider("rgbShift", "RGB shift", 0.0, 8.0, 1.0),
            fslider("noiseAmount", "Noise amount", 0.0, 100.0, 8.0),
            fslider("vignetteStrength", "Vignette strength", 0.0, 100.0, 18.0),
        ],
        |image, v, _| {
            let scanline = clamp(n(v, "scanlineStrength"), 0.0, 100.0) / 100.0;
            let shift = clamp(n(v, "rgbShift"), 0.0, 8.0).trunc() as i64;
            let noise = clamp(n(v, "noiseAmount"), 0.0, 100.0);
            let vignette = clamp(n(v, "vignetteStrength"), 0.0, 100.0) / 100.0;
            // Every part is off: nothing to draw
            if scanline <= 0.0 && shift == 0 && noise <= 0.0 && vignette <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let right = w as i64 - 1;
            // Single precision product, like the original
            let noise_amplitude = f64::from((noise * 0.6) as f32).round_ties_even() as i64;
            let (cx, cy) = ((w as f64 - 1.0) * 0.5, (h as f64 - 1.0) * 0.5);
            // A single column or row has no extent to normalise by
            let inv_cx = if cx > 0.0 { 1.0 / cx } else { 1.0 };
            let inv_cy = if cy > 0.0 { 1.0 / cy } else { 1.0 };
            let inv_sqrt2 = 0.707_106_78;
            // The noise seed is the fixed original seed 1337 spread by an odd multiplier
            let seed = 1337u32.wrapping_mul(747_796_405);
            map_pixels(image, |c, idx| {
                let (x, y) = ((idx % w) as i64, (idx / w) as i64);
                let row = (y as usize) * w;
                // Even rows lose more light than odd rows, which makes the scanlines
                let line_factor = if scanline > 0.0 {
                    1.0 - scanline * if y & 1 == 0 { 0.62 } else { 0.18 }
                } else {
                    1.0
                };
                // The red channel is read from the right neighbour and the blue channel from the left one (clamped at the edges)
                let xr = (x + shift).clamp(0, right) as usize;
                let xb = (x - shift).clamp(0, right) as usize;
                let mask = CRT_MASKS[(x % 3) as usize];
                let mut vignette_factor = 1.0;
                // The vignette darkens from 55 percent of the way to the corner, with a smooth step
                if vignette > 0.0 {
                    let dx = (x as f64 - cx) * inv_cx;
                    let dy = (y as f64 - cy) * inv_cy;
                    let distance01 = (dx * dx + dy * dy).sqrt() * inv_sqrt2;
                    let t = clamp((distance01 - 0.55) / 0.45, 0.0, 1.0);
                    vignette_factor = 1.0 - vignette * (t * t * (3.0 - 2.0 * t));
                }
                let brightness = line_factor * vignette_factor;
                let (mut nr, mut ng, mut nb) = (0, 0, 0);
                // Three chained hashes give independent grain per channel
                if noise_amplitude > 0 {
                    let mut hash = mix_hash32((idx as u32) ^ seed);
                    nr = crt_noise(hash, noise_amplitude);
                    hash = mix_hash32(hash ^ 0x9e37_79b9);
                    ng = crt_noise(hash, noise_amplitude);
                    hash = mix_hash32(hash ^ 0x85eb_ca6b);
                    nb = crt_noise(hash, noise_amplitude);
                }
                let red = pixel_at(image, row + xr).r;
                let blue = pixel_at(image, row + xb).b;
                px(
                    (red * mask[0] * brightness).round_ties_even() + nr as f64,
                    (c.g * mask[1] * brightness).round_ties_even() + ng as f64,
                    (blue * mask[2] * brightness).round_ties_even() + nb as f64,
                    c.a,
                )
            })
        },
    )
}

/// Position along the perimeter of the inner rectangle, measured clockwise from the top-left corner (top, right, bottom and left
/// side, then the corner points), for the closest point `(cx, cy)` on that rectangle.
fn perimeter_position(
    cx: f64,
    cy: f64,
    (left, top, right, bottom): (f64, f64, f64, f64),
    (iw, ih): (f64, f64),
) -> f64 {
    // The four sides first, then the corners the side tests skip
    if cy == top && cx > left {
        cx - left
    } else if cx == right && cy > top {
        iw + (cy - top)
    } else if cy == bottom && cx < right {
        iw + ih + (right - cx)
    } else if cx == left && cy < bottom {
        iw * 2.0 + ih + (bottom - cy)
    } else if cx == right && cy == top {
        iw
    } else if cx == right && cy == bottom {
        iw + ih
    } else if cx == left && cy == bottom {
        iw * 2.0 + ih
    } else {
        0.0
    }
}

fn candy_cane_border() -> Arc<dyn ImageEffect> {
    fx(
        "candy_cane_border",
        "Candy Cane Border",
        "candy_cane",
        "Adds a candy cane striped border around the image.",
        vec![
            islider("border_width", "Border Width", 1.0, 200.0, 10.0),
            fslider("stripe_width", "Stripe Width", 2.0, 60.0, 12.0),
            cparam("color_a", "Color A", [220, 20, 20, 255]),
            cparam("color_b", "Color B", [255, 255, 255, 255]),
            fslider("gloss", "Gloss", 0.0, 100.0, 50.0),
            bparam("rounded_corners", "Rounded Corners", true),
        ],
        |image, v, _| {
            let bw = clamp(n(v, "border_width"), 1.0, 500.0);
            let sw = clamp(n(v, "stripe_width"), 1.0, 200.0);
            let gloss_amount = clamp(n(v, "gloss"), 0.0, 100.0) / 100.0;
            let rounded = b(v, "rounded_corners");
            let (color_a, color_b) = (col(v, "color_a"), col(v, "color_b"));
            let (img_w, img_h) = (width_of(image), height_of(image));
            let border = bw as usize;
            let (new_w, new_h) = (img_w + border * 2, img_h + border * 2);
            // Rounded corners use a radius of 40 % of the border
            let corner_radius = if rounded { bw * 0.4 } else { 0.0 };
            let mut data = vec![0u8; new_w * new_h * 4];
            // The inner rectangle is where the picture goes; the stripe pattern follows its perimeter
            let inner = (bw, bw, bw + img_w as f64 - 1.0, bw + img_h as f64 - 1.0);
            let sizes = (img_w as f64, img_h as f64);
            // Every canvas pixel
            for y in 0..new_h {
                let in_band = y < border || y >= border + img_h;
                // Every column of the row
                for x in 0..new_w {
                    // Pixels under the picture are not part of the frame
                    if !in_band && x >= border && x < border + img_w {
                        continue;
                    }
                    let (fx_, fy_) = (x as f64, y as f64);
                    // The closest point on the inner rectangle gives a position along the perimeter and the distance across the band
                    let clamped_x = fx_.clamp(inner.0, inner.2);
                    let clamped_y = fy_.clamp(inner.1, inner.3);
                    let dist_to_inner = ((fx_ - clamped_x).powi(2) + (fy_ - clamped_y).powi(2)).sqrt();
                    let cross_ratio = clamp(dist_to_inner / bw, 0.0, 1.0);
                    let along = perimeter_position(clamped_x, clamped_y, inner, sizes);
                    // Rounded corners: pixels outside the corner arc stay transparent
                    if rounded && corner_radius > 0.0 {
                        let in_corner_x = fx_ < corner_radius || fx_ > new_w as f64 - 1.0 - corner_radius;
                        let in_corner_y = fy_ < corner_radius || fy_ > new_h as f64 - 1.0 - corner_radius;
                        // Only the four corner squares can be cut
                        if in_corner_x && in_corner_y {
                            // Centre of the arc of this corner
                            let outer_cx = if fx_ < corner_radius {
                                corner_radius
                            } else {
                                new_w as f64 - 1.0 - corner_radius
                            };
                            // Vertical position in the corner, else the plain position
                            let outer_cy = if fy_ < corner_radius {
                                corner_radius
                            } else {
                                new_h as f64 - 1.0 - corner_radius
                            };
                            // Beyond the arc: leave the pixel transparent
                            if ((fx_ - outer_cx).powi(2) + (fy_ - outer_cy).powi(2)).sqrt() > corner_radius {
                                continue;
                            }
                        }
                    }
                    // Diagonal stripes: a sine of the perimeter position plus the cross offset
                    let stripe_phase = (along + cross_ratio * bw) / sw;
                    let mut stripe_t = ((stripe_phase * std::f64::consts::PI * 2.0).sin() + 1.0) * 0.5;
                    // Smoothsteps sharpen the sine into stripes with soft edges
                    stripe_t = if stripe_t < 0.5 {
                        smooth_step(0.15, 0.45, stripe_t)
                    } else {
                        1.0 - smooth_step(0.55, 0.85, 1.0 - stripe_t)
                    };
                    let mut r = lerp(color_a.r / 255.0, color_b.r / 255.0, stripe_t);
                    let mut g = lerp(color_a.g / 255.0, color_b.g / 255.0, stripe_t);
                    let mut bl = lerp(color_a.b / 255.0, color_b.b / 255.0, stripe_t);
                    // Cylindrical gloss: a highlight along the middle of the band and darker edges
                    if gloss_amount > 0.001 {
                        let centered = (cross_ratio - 0.5) * 2.0;
                        let highlight = (-3.0 * centered * centered).exp();
                        let combined = 1.0 - 0.15 * (1.0 - highlight) + highlight * 0.25 * gloss_amount;
                        r = clamp01(r * combined);
                        g = clamp01(g * combined);
                        bl = clamp01(bl * combined);
                    }
                    put_pixel(
                        &mut data,
                        y * new_w + x,
                        px(r * 255.0, g * 255.0, bl * 255.0, 255.0),
                    );
                }
            }
            // The picture is drawn on top of the frame at the border offset (a plain copy: the frame is transparent there)
            for y in 0..img_h {
                let from = y * img_w * 4;
                let to = ((y + border) * new_w + border) * 4;
                // Both row slices exist for a picture that fits its frame
                if let (Some(src), Some(dst)) = (
                    image.data().get(from..from + img_w * 4),
                    data.get_mut(to..to + img_w * 4),
                ) {
                    dst.copy_from_slice(src);
                }
            }
            new_image(new_w, new_h, data)
        },
    )
}

/// Original: Quantize — rounds to the nearest of the evenly spaced levels.
fn quantize_channel(value: f64, step: f64) -> u8 {
    to_byte((value / step).round_ties_even() * step)
}

/// Edge strength 0..255 of every pixel from the colour differences of the opposite neighbours of the posterized picture.
fn sticker_edges(quantized: &[u8], w: usize, h: usize, threshold: f64) -> Vec<u8> {
    let (right, bottom) = (w.saturating_sub(1), h.saturating_sub(1));
    let channel =
        |x: usize, y: usize, c: usize| i64::from(quantized.get((y * w + x) * 4 + c).copied().unwrap_or(0));
    let mut mask = vec![0u8; w * h];
    // Every row
    for y in 0..h {
        let y_up = y.saturating_sub(1);
        // The neighbours stay inside the picture
        let y_down = if y < bottom { y + 1 } else { bottom };
        // Every pixel of the row
        for x in 0..w {
            let x_left = x.saturating_sub(1);
            // The neighbours stay inside the picture
            let x_right = if x < right { x + 1 } else { right };
            let (mut grad_x, mut grad_y) = (0, 0);
            // Sum of the absolute differences of red, green and blue
            for c in 0..3 {
                grad_x += (channel(x_right, y, c) - channel(x_left, y, c)).abs();
                grad_y += (channel(x, y_down, c) - channel(x, y_up, c)).abs();
            }
            // C# integer division truncates; the threshold is mapped to 0..255
            let edge = (grad_x + grad_y) / 6;
            let normalized = ((edge as f64 - threshold) * 255.0 / (255.0 - threshold).max(1.0)).trunc();
            // Weak edges vanish, strong ones saturate
            if let Some(slot) = mask.get_mut(y * w + x) {
                *slot = if normalized <= 0.0 {
                    0
                } else {
                    normalized.min(255.0) as u8
                };
            }
        }
    }
    mask
}

/// The strongest edge inside a disc of `radius` around every pixel (the sticker border).
fn sticker_border(edges: &[u8], w: usize, h: usize, radius: i64) -> Vec<u8> {
    let (right, bottom) = (w as i64 - 1, h as i64 - 1);
    let radius_sq = radius * radius;
    let mut mask = vec![0u8; edges.len()];
    // Every pixel
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let mut max = 0u8;
            // The scan stops early once the maximum is reached (the original `goto Done`)
            'scan: for ky in -radius..=radius {
                let sy = (y + ky).clamp(0, bottom);
                // Every column of the window
                for kx in -radius..=radius {
                    // Outside the disc
                    if kx * kx + ky * ky > radius_sq {
                        continue;
                    }
                    let sx = (x + kx).clamp(0, right);
                    let value = edges.get((sy * w as i64 + sx) as usize).copied().unwrap_or(0);
                    // Keep the largest edge value
                    if value > max {
                        max = value;
                        // Nothing can be larger: stop scanning
                        if max == 255 {
                            break 'scan;
                        }
                    }
                }
            }
            // The slot exists for every in-range position
            if let Some(slot) = mask.get_mut((y * w as i64 + x) as usize) {
                *slot = max;
            }
        }
    }
    mask
}

fn cartoon_sticker_cutout() -> Arc<dyn ImageEffect> {
    fx(
        "cartoon_sticker_cutout",
        "Cartoon sticker cutout",
        "sticker",
        "Applies a cartoon sticker cutout effect with quantized colors and ink edges.",
        vec![
            islider("colorLevels", "Color levels", 2.0, 20.0, 8.0),
            islider("edgeThreshold", "Edge threshold", 5.0, 120.0, 32.0),
            fslider("inkStrength", "Ink strength", 0.0, 100.0, 85.0),
            islider("stickerBorder", "Sticker border", 0.0, 10.0, 3.0),
            fslider("borderStrength", "Border strength", 0.0, 100.0, 90.0),
        ],
        |image, v, _| {
            let levels = clamp(n(v, "colorLevels"), 2.0, 20.0);
            let edge_threshold = clamp(n(v, "edgeThreshold"), 5.0, 120.0);
            let ink_strength = clamp(n(v, "inkStrength"), 0.0, 100.0) / 100.0;
            let border_radius = clamp(n(v, "stickerBorder"), 0.0, 10.0).trunc() as i64;
            let border_strength = clamp(n(v, "borderStrength"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            let step = 255.0 / (levels - 1.0);
            // 1. Posterize all colour channels (alpha stays)
            let quantized: Vec<u8> = image
                .data()
                .iter()
                .enumerate()
                .map(|(i, &byte)| {
                    // Every fourth byte is alpha: unchanged
                    if i % 4 == 3 {
                        byte
                    } else {
                        quantize_channel(f64::from(byte), step)
                    }
                })
                .collect();
            // 2. Edge mask from the colour differences of the opposite neighbours
            let edges = sticker_edges(&quantized, w, h, edge_threshold);
            // 3. Sticker border: the strongest edge inside a disc around every pixel, only with a radius and some strength
            let border_mask = if border_radius > 0 && border_strength > 0.001 {
                Some(sticker_border(&edges, w, h, border_radius))
            } else {
                None
            };
            // 4. Compose: white outline first, ink on top
            map_pixels(image, |c, i| {
                let channel = |k: usize| f64::from(quantized.get(i * 4 + k).copied().unwrap_or(0));
                let (mut r, mut g, mut bl) = (channel(0), channel(1), channel(2));
                let edge = f64::from(edges.get(i).copied().unwrap_or(0)) / 255.0;
                let ink_mix = edge * ink_strength;
                // Border pixels are the ones near an edge but not on it
                if let Some(mask) = &border_mask {
                    let border = f64::from(mask.get(i).copied().unwrap_or(0)) / 255.0;
                    let border_mix = (border - edge * 0.65).max(0.0) * border_strength;
                    // Fade towards white
                    if border_mix > 0.001 {
                        r = lerp(r, 255.0, border_mix);
                        g = lerp(g, 255.0, border_mix);
                        bl = lerp(bl, 255.0, border_mix);
                    }
                }
                // Ink fades towards black
                if ink_mix > 0.001 {
                    r = lerp(r, 0.0, ink_mix);
                    g = lerp(g, 0.0, ink_mix);
                    bl = lerp(bl, 0.0, ink_mix);
                }
                px(r, g, bl, c.a)
            })
        },
    )
}

/// Sobel magnitude of the interior pixels, normalised to 0..1 (the border rows and columns stay 0).
fn sobel_edges(lum: &[f64], w: usize, h: usize) -> Vec<f64> {
    let mut edge = vec![0.0; w * h];
    let mut max_edge = 0.0f64;
    let l = |x: usize, y: usize| lum.get(y * w + x).copied().unwrap_or(0.0);
    // Interior rows
    for y in 1..h.saturating_sub(1) {
        // Interior columns
        for x in 1..w.saturating_sub(1) {
            let gx = -l(x - 1, y - 1) + l(x + 1, y - 1) - 2.0 * l(x - 1, y) + 2.0 * l(x + 1, y)
                - l(x - 1, y + 1)
                + l(x + 1, y + 1);
            let gy = -l(x - 1, y - 1) - 2.0 * l(x, y - 1) - l(x + 1, y - 1)
                + l(x - 1, y + 1)
                + 2.0 * l(x, y + 1)
                + l(x + 1, y + 1);
            let magnitude = (gx * gx + gy * gy).sqrt();
            edge[y * w + x] = magnitude;
            // Remember the strongest edge for normalization
            if magnitude > max_edge {
                max_edge = magnitude;
            }
        }
    }
    // Normalize to 0..1
    if max_edge > 0.0 {
        // Scale every value by the strongest edge
        for value in &mut edge {
            *value /= max_edge;
        }
    }
    edge
}

fn chalk_drawing() -> Arc<dyn ImageEffect> {
    fx(
        "chalk_drawing",
        "Chalk Drawing",
        "brush",
        "Simulates a chalk drawing on a dark surface.",
        vec![
            fslider("detail", "Detail", 0.0, 100.0, 50.0),
            fslider("roughness", "Roughness", 0.0, 100.0, 40.0),
            cparam("chalk_color", "Chalk Color", [255, 255, 255, 255]),
            cparam("board_color", "Board Color", [30, 50, 40, 255]),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            let detail = clamp(n(v, "detail"), 0.0, 100.0) / 100.0;
            let roughness = clamp(n(v, "roughness"), 0.0, 100.0) / 100.0;
            let (chalk, board) = (col(v, "chalk_color"), col(v, "board_color"));
            let count = w * h;
            // 1. Luminance with the Rec. 601 weights
            let lum: Vec<f64> = (0..count)
                .map(|i| {
                    let c = pixel_at(image, i);
                    (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255.0
                })
                .collect();
            // 2. Sobel magnitude on the interior pixels
            let edge = sobel_edges(&lum, w, h);
            // 3. Deterministic xorshift noise (32-bit signed arithmetic like the C# int)
            let mut rng: i32 = 12345;
            let noise: Vec<f64> = (0..count)
                .map(|_| {
                    rng ^= rng << 13;
                    // C# `>>` on a signed int is an arithmetic shift, as here
                    rng ^= rng >> 17;
                    rng ^= rng << 5;
                    f64::from(rng & 0x7fff_ffff) / 2_147_483_647.0
                })
                .collect();
            // Low detail leans on luminance, high detail on edges
            let edge_weight = 0.3 + detail * 0.7;
            let lum_weight = 1.0 - edge_weight * 0.5;
            // 4. Combine the three inputs
            map_pixels(image, |c, i| {
                let l = lum.get(i).copied().unwrap_or(0.0);
                let mut intensity =
                    clamp01(edge.get(i).copied().unwrap_or(0.0) * edge_weight + l * lum_weight);
                // Roughness knocks out random specks of chalk
                intensity *= 1.0 - roughness * (1.0 - noise.get(i).copied().unwrap_or(0.0)) * 0.6;
                // Very dark areas get no chalk so the board stays visible
                intensity = clamp01(intensity * l.powf(0.5));
                let mix = |b: f64, ch: f64| clamp01((b + (ch - b) * intensity) / 255.0) * 255.0;
                px(
                    mix(board.r, chalk.r),
                    mix(board.g, chalk.g),
                    mix(board.b, chalk.b),
                    c.a,
                )
            })
        },
    )
}

fn chromatic_aberration() -> Arc<dyn ImageEffect> {
    fx(
        "chromatic_aberration",
        "Chromatic aberration",
        "aperture",
        "Simulates lens chromatic aberration with RGB channel splitting.",
        vec![
            fslider("amount", "Amount", 0.0, 40.0, 8.0),
            fslider("edgeStart", "Edge start", 0.0, 0.95, 0.2),
            fslider("strength", "Strength", 0.0, 100.0, 75.0),
        ],
        |image, v, _| {
            let amount = clamp(n(v, "amount"), 0.0, 40.0);
            let edge_start = clamp(n(v, "edgeStart"), 0.0, 0.95);
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            // No shift or no strength: unchanged
            if amount <= 0.0 || strength <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let (cx, cy) = ((w as f64 - 1.0) * 0.5, (h as f64 - 1.0) * 0.5);
            // A single column or row has no radial extent
            let inv_cx = if cx > 0.0 { 1.0 / cx } else { 0.0 };
            let inv_cy = if cy > 0.0 { 1.0 / cy } else { 0.0 };
            let inv_sqrt2 = 0.707_106_78;
            let lum = |c: Px| (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) / 255.0;
            map_pixels(image, |original, idx| {
                let (x, y) = ((idx % w) as f64, (idx / w) as f64);
                let dx_norm = (x - cx) * inv_cx;
                let dy_norm = (y - cy) * inv_cy;
                let dir_length = (dx_norm * dx_norm + dy_norm * dy_norm).sqrt();
                let radial_mask = smooth_step(edge_start, 1.0, dir_length * inv_sqrt2);
                let mix = strength * radial_mask;
                // Inside the unaffected centre (or too weak to see): copy
                if radial_mask <= 0.0 || mix <= 0.0001 {
                    return original;
                }
                // Unit direction away from the centre
                let (dir_x, dir_y) = if dir_length > 0.0001 {
                    (dx_norm / dir_length, dy_norm / dir_length)
                } else {
                    (0.0, 0.0)
                };
                let shift = amount * radial_mask;
                // Red is read from further out, blue from further in
                let sample_r = bilinear_sample(image, x + dir_x * shift, y + dir_y * shift);
                let sample_b = bilinear_sample(image, x - dir_x * shift, y - dir_y * shift);
                let split_contrast = smooth_step(0.01, 0.3, (lum(sample_r) - lum(sample_b)).abs());
                let boost = mix * (0.85 + 1.35 * split_contrast);
                px(
                    lerp(original.r, sample_r.r, mix) + (sample_r.r - original.r) * boost,
                    lerp(
                        original.g,
                        (sample_r.g + original.g + sample_b.g) / 3.0,
                        mix * 0.06,
                    ),
                    lerp(original.b, sample_b.b, mix) + (sample_b.b - original.b) * boost,
                    lerp(original.a, (sample_r.a + original.a + sample_b.a) / 3.0, mix),
                )
            })
        },
    )
}

fn claymation_texture() -> Arc<dyn ImageEffect> {
    fx(
        "claymation_texture",
        "Claymation texture",
        "paint_roller",
        "Gives the image a sculpted claymation look with chunky quantization and relief texture.",
        vec![
            islider("chunkSize", "Chunk size", 3.0, 18.0, 8.0),
            fslider("smoothness", "Smoothness", 0.0, 100.0, 55.0),
            fslider("relief", "Relief", 0.0, 100.0, 35.0),
            fslider("saturation", "Saturation", -100.0, 100.0, 20.0),
            fslider("textureGrain", "Texture grain", 0.0, 100.0, 30.0),
        ],
        |image, v, context| {
            let chunk_size = clamp(n(v, "chunkSize"), 3.0, 18.0);
            let smoothness = clamp(n(v, "smoothness"), 0.0, 100.0) / 100.0;
            let relief = clamp(n(v, "relief"), 0.0, 100.0) / 100.0;
            let saturation = clamp(n(v, "saturation"), -100.0, 100.0) / 100.0;
            let texture_grain = clamp(n(v, "textureGrain"), 0.0, 100.0) / 100.0;
            // The original draws a new seed on every run: Random.Shared.Next(1, int.MaxValue)
            let seed = random_seed(context);
            let (w, h) = (width_of(image) as i64, height_of(image) as i64);
            let blur_radius = clamp((chunk_size / 4.0).trunc(), 1.0, 4.0) as i64;
            let smooth_mix = smoothness * 0.9;
            let sat_factor = 1.0 + saturation;
            let cell_size = chunk_size * 1.85;
            let levels = clamp(20.0 - chunk_size, 5.0, 18.0);
            let quant_step = 255.0 / (levels - 1.0);
            // A small weighted cross (plus two diagonals) as the smoothing kernel: centre 3, four neighbours 1.5, two diagonals 1
            let weights = [3.0, 1.5, 1.5, 1.5, 1.5, 1.0, 1.0];
            map_pixels(image, |c, idx| {
                let (x, y) = (idx as i64 % w, idx as i64 / w);
                let y_up = (y - blur_radius).max(0);
                let y_down = (y + blur_radius).min(h - 1);
                let x_left = (x - blur_radius).max(0);
                let x_right = (x + blur_radius).min(w - 1);
                let taps = [
                    (x, y),
                    (x, y_up),
                    (x, y_down),
                    (x_left, y),
                    (x_right, y),
                    (x_left, y_up),
                    (x_right, y_down),
                ];
                // Weighted sum of the taps for one channel, mixed with the original by the smoothness
                let smoothed = |select: fn(Px) -> f64, own: f64| -> f64 {
                    let sum: f64 = taps
                        .iter()
                        .zip(weights)
                        .map(|(&(tx, ty), weight)| select(pixel_at(image, (ty * w + tx) as usize)) * weight)
                        .sum();
                    lerp(own, sum / 10.0, smooth_mix)
                };
                let r0 = smoothed(|p| p.r, c.r);
                let g0 = smoothed(|p| p.g, c.g);
                let b0 = smoothed(|p| p.b, c.b);
                let mut r = (r0 / quant_step).round_ties_even() * quant_step;
                let mut g = (g0 / quant_step).round_ties_even() * quant_step;
                let mut bl = (b0 / quant_step).round_ties_even() * quant_step;
                // Coarse value noise on a grid of `cell_size`, bilinearly interpolated
                let (fx_, fy_) = (x as f64 / cell_size, y as f64 / cell_size);
                let (cx, cy) = (fx_.floor(), fy_.floor());
                let (tx, ty) = (fx_ - cx, fy_ - cy);
                let (cxi, cyi) = (cx as i64, cy as i64);
                let coarse = lerp(
                    lerp(hash01(cxi, cyi, seed), hash01(cxi + 1, cyi, seed), tx),
                    lerp(hash01(cxi, cyi + 1, seed), hash01(cxi + 1, cyi + 1, seed), tx),
                    ty,
                );
                let ridge = (((x as f64 + coarse * 13.0) / cell_size) * std::f64::consts::PI * 2.0).sin()
                    * (((y as f64 - coarse * 11.0) / cell_size) * std::f64::consts::PI * 2.0).cos();
                let fine = (hash01(x, y, seed ^ 919) * 2.0 - 1.0) * texture_grain;
                let offset =
                    ((coarse - 0.5) * 2.0 + ridge * 0.65) * relief * 23.0 + fine * (4.0 + relief * 7.0);
                // Relief lightens red and darkens blue a little, like warm light on clay
                r += offset + relief * 2.0;
                g += offset;
                bl += offset - relief * 2.5;
                let gray = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
                px(
                    clamp_to_byte(gray + (r - gray) * sat_factor),
                    clamp_to_byte(gray + (g - gray) * sat_factor),
                    clamp_to_byte(gray + (bl - gray) * sat_factor),
                    c.a,
                )
            })
        },
    )
}

/// Field, light and shadow accumulated from the puffs around one point.
#[derive(Default)]
struct CloudSample {
    field: f64,
    light: f64,
    shadow: f64,
}

/// Original: AccumulatePuff — adds one elliptical puff to the accumulators.
fn accumulate_puff(x: f64, y: f64, center: (f64, f64), radius: f64, sample: &mut CloudSample) {
    let nx = (x - center.0) / (radius * 1.18);
    let dy = y - center.1;
    // The upper half of the puff is taller than the flat underside
    let ny = if dy < 0.0 {
        dy / (radius * 0.96)
    } else {
        dy / (radius * 0.7)
    };
    let dist = (nx * nx + ny * ny).sqrt();
    // Outside the ellipse: no contribution
    if dist >= 1.0 {
        return;
    }
    let puff = 1.0 - smooth_step(0.1, 1.0, dist);
    let local_light = clamp01(0.72 - nx * 0.34 - ny * 0.58);
    let underside = clamp01(ny * 0.9 + 0.12);
    sample.field = 1.0 - (1.0 - sample.field) * (1.0 - puff);
    sample.light = sample.light.max(puff * local_light);
    sample.shadow = sample.shadow.max(puff * (1.0 - local_light) * underside);
}

/// Original: SampleCloudLayer — puffs (and optional satellites) of the 3x3 neighbouring cells.
fn sample_cloud_layer(x: f64, y: f64, cell_size: f64, spawn_threshold: f64, seed: i64) -> CloudSample {
    let mut sample = CloudSample::default();
    let (cell_x, cell_y) = ((x / cell_size).floor() as i64, (y / cell_size).floor() as i64);
    // The nine cells around the point
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (nx, ny) = (cell_x + ox, cell_y + oy);
            // Cells below the spawn threshold hold no cloud
            if hash01(nx, ny, seed) < spawn_threshold {
                continue;
            }
            let center_x = (nx as f64 + 0.18 + hash01(nx, ny, seed ^ 0x0713) * 0.64) * cell_size;
            let center_y = (ny as f64 + 0.22 + hash01(nx, ny, seed ^ 0x1731) * 0.52) * cell_size;
            let radius = cell_size * (0.28 + hash01(nx, ny, seed ^ 0x2a51) * 0.2);
            accumulate_puff(x, y, (center_x, center_y), radius, &mut sample);
            // Most cells also get a smaller satellite puff next to the main one
            if hash01(nx, ny, seed ^ 0x3c17) > 0.32 {
                let angle = hash01(nx, ny, seed ^ 0x49d3) * (std::f64::consts::PI * 2.0);
                let offset = radius * (0.35 + hash01(nx, ny, seed ^ 0x5123) * 0.4);
                let satellite_radius = radius * (0.42 + hash01(nx, ny, seed ^ 0x6891) * 0.28);
                let satellite = (
                    center_x + angle.cos() * offset,
                    center_y + angle.sin() * offset * 0.72,
                );
                accumulate_puff(x, y, satellite, satellite_radius, &mut sample);
            }
        }
    }
    sample
}

/// Original: SampleBillow — fractal noise folded into ridges.
fn sample_billow(x: f64, y: f64, octaves: i64, lacunarity: f64, gain: f64, seed: i64) -> f64 {
    1.0 - (fractal_noise(x, y, octaves, lacunarity, gain, seed) * 2.0 - 1.0).abs()
}

fn clouds() -> Arc<dyn ImageEffect> {
    fx(
        "clouds",
        "Clouds",
        "cloud",
        "Overlays procedurally generated clouds onto the image.",
        vec![
            fslider("coverage", "Coverage", 0.0, 100.0, 55.0),
            fslider("scale", "Scale", 0.0, 100.0, 72.0),
            fslider("heightBias", "Height bias", 0.0, 100.0, 62.0),
            fslider("softness", "Softness", 0.0, 100.0, 64.0),
            fslider("sunlight", "Sunlight", 0.0, 100.0, 38.0),
        ],
        |image, v, _| {
            let pct = |key: &str| clamp(n(v, key), 0.0, 100.0) / 100.0;
            let (coverage, scale, height_bias, softness, sunlight) = (
                pct("coverage"),
                pct("scale"),
                pct("heightBias"),
                pct("softness"),
                pct("sunlight"),
            );
            let (w, h) = (width_of(image), height_of(image));
            // No clouds requested or no pixels
            if coverage <= 0.0001 || w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let cell_size = 36.0 + scale * 140.0;
            let detail_cell_size = (cell_size * 0.52).max(18.0);
            let warp_freq = 0.0045 + (1.0 - scale) * 0.012;
            let warp_amount = 10.0 + scale * 40.0;
            let erosion_freq = 0.01 + (1.0 - scale) * 0.02;
            let spawn_threshold = 0.82 - coverage * 0.45;
            // One pixel wide or high: the normalised position stays 0
            let inv_width = if w > 1 { 1.0 / (w as f64 - 1.0) } else { 0.0 };
            let inv_height = if h > 1 { 1.0 / (h as f64 - 1.0) } else { 0.0 };
            let band_start = 0.2 + height_bias * 0.55;
            map_pixels(image, |c, idx| {
                let (x, y) = ((idx % w) as f64, (idx / w) as f64);
                let vv = y * inv_height;
                // The vertical mask fades the clouds towards the bottom
                let vertical_mask = 1.0 - smooth_step(band_start, 1.0, vv);
                let u = x * inv_width;
                // Domain warp so the cells do not look like a grid
                let warp_x = (fractal_noise(
                    x * warp_freq + 4.7,
                    y * warp_freq * 0.92 - 2.1,
                    3,
                    2.02,
                    0.56,
                    1411,
                ) * 2.0
                    - 1.0)
                    * warp_amount;
                let warp_y = (fractal_noise(
                    x * warp_freq * 0.88 - 6.4,
                    y * warp_freq + 3.6,
                    3,
                    2.1,
                    0.54,
                    2311,
                ) * 2.0
                    - 1.0)
                    * (warp_amount * 0.65);
                let (sample_x, sample_y) = (x + warp_x, y + warp_y);
                let macro_layer = sample_cloud_layer(sample_x, sample_y, cell_size, spawn_threshold, 3571);
                let detail = sample_cloud_layer(
                    sample_x + cell_size * 0.24,
                    sample_y - cell_size * 0.15,
                    detail_cell_size,
                    spawn_threshold + 0.08,
                    5171,
                );
                let field = 1.0 - (1.0 - macro_layer.field) * (1.0 - detail.field * 0.72);
                let breakup = sample_billow(
                    sample_x * erosion_freq - 3.2,
                    sample_y * erosion_freq + 5.9,
                    3,
                    2.0,
                    0.56,
                    6211,
                );
                let curls = fractal_noise(
                    sample_x * erosion_freq * 2.2 + 11.3,
                    sample_y * erosion_freq * 1.9 - 7.6,
                    2,
                    2.12,
                    0.58,
                    7351,
                );
                let bank_wave = 0.5 + 0.5 * (u * 5.6 + vv * 1.7 + 0.8).sin();
                let structure = clamp01(field * (0.72 + 0.22 * breakup + 0.1 * curls) + bank_wave * 0.07);
                let threshold = 0.3 - coverage * 0.18 - vertical_mask * 0.08;
                // Softness widens the falloff of the cloud edge through the exponent
                let mask = smooth_step(threshold, 0.84, structure * (0.7 + 0.3 * vertical_mask))
                    .powf(1.45 - softness * 0.95);
                let cloud_light = macro_layer.light.max(detail.light * 0.88);
                let cloud_shadow = macro_layer.shadow.max(detail.shadow * 0.92);
                let sunlight_bias = clamp01(0.68 + ((0.78 - u) * 0.42 + (0.4 - vv) * 0.74));
                let highlight = sunlight * mask * (0.18 + 0.34 * cloud_light + 0.18 * sunlight_bias);
                let shade = mask * ((0.08 + 0.22 * cloud_shadow) * (0.9 - sunlight * 0.2));
                let body = 0.79 + 0.12 * structure + 0.05 * breakup;
                let cloud_r = clamp01(body - shade + highlight * 1.06);
                let cloud_g = clamp01(body + 0.03 - shade * 0.94 + highlight);
                let cloud_b = clamp01(body + 0.08 - shade * 0.84 + highlight * 0.82);
                // A faint blue haze over the sky area, then the cloud on top
                let ambient_haze = coverage * vertical_mask * (0.006 + 0.016 * structure);
                let blend = mask * (0.52 + coverage * 0.34);
                let compose = |source: f64, haze: f64, cloud: f64| {
                    lerp(lerp(source / 255.0, haze, ambient_haze), cloud, blend) * 255.0
                };
                px(
                    compose(c.r, 0.84, cloud_r),
                    compose(c.g, 0.89, cloud_g),
                    compose(c.b, 0.95, cloud_b),
                    c.a,
                )
            })
        },
    )
}

fn color_depth() -> Arc<dyn ImageEffect> {
    fx(
        "color_depth",
        "Color depth",
        "layers_2",
        "Reduces the number of bits per color channel.",
        vec![islider("bitsPerChannel", "Bits per channel", 1.0, 8.0, 4.0)],
        |image, v, _| {
            let bits = clamp(n(v, "bitsPerChannel"), 1.0, 8.0);
            // Eight bits is the full depth
            if bits == 8.0 {
                return Ok(image.clone());
            }
            let interval = 255.0 / (2f64.powf(bits) - 1.0);
            // Colour channels snap to the nearest level; alpha stays
            let snap = |value: f64| ((value / interval).round_ties_even() * interval).round_ties_even();
            map_pixels(image, |c, _| px(snap(c.r), snap(c.g), snap(c.b), c.a))
        },
    )
}

fn color_splash() -> Arc<dyn ImageEffect> {
    fx(
        "color_splash",
        "Color splash",
        "droplets",
        "Keeps one color and desaturates the rest of the image.",
        vec![
            islider("hue", "Target hue", 0.0, 360.0, 0.0),
            islider("tolerance", "Tolerance", 1.0, 180.0, 30.0),
        ],
        |image, v, _| {
            let (target_hue, tolerance) = (n(v, "hue"), n(v, "tolerance"));
            map_pixels(image, |c, _| {
                let (hue, saturation, _) = rgb_to_hsl(c.r, c.g, c.b);
                let mut diff = (hue - target_hue).abs();
                // The hue circle wraps: take the shorter way round
                if diff > 180.0 {
                    diff = 360.0 - diff;
                }
                // Close enough to the target hue and not nearly gray: keep the colour
                if diff <= tolerance && saturation > 5.0 {
                    return c;
                }
                // Otherwise gray; the byte cast truncates
                let gray = (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b).trunc();
                px(gray, gray, gray, c.a)
            })
        },
    )
}

/// Keys of the nine kernel cells, row by row.
const KERNEL_KEYS: [&str; 9] = [
    "x0y0", "x1y0", "x2y0", "x0y1", "x1y1", "x2y1", "x0y2", "x1y2", "x2y2",
];

fn convolution_matrix() -> Arc<dyn ImageEffect> {
    let mut parameters: Vec<_> = KERNEL_KEYS
        .iter()
        .map(|key| {
            let label = format!("X{} Y{}", &key[1..2], &key[3..4]);
            // The center cell defaults to 1 (identity kernel), the others to 0
            inum(key, &label, -99.0, 99.0, if *key == "x1y1" { 1.0 } else { 0.0 })
        })
        .collect();
    parameters.push(fslider("factor", "Factor", 0.01, 10.0, 1.0));
    parameters.push(inum("offset", "Offset", -255.0, 255.0, 0.0));
    fx(
        "convolution_matrix",
        "Convolution matrix",
        "grid_3x3",
        "Applies a custom 3x3 convolution kernel to the image.",
        parameters,
        |image, v, _| {
            let factor = n(v, "factor").max(0.01);
            let mut kernel = [0.0; 9];
            // Read the nine cells in row order
            for (slot, key) in kernel.iter_mut().zip(KERNEL_KEYS) {
                *slot = n(v, key);
            }
            // The original hands the raw offset to Skia, whose bias is in 0..1 colour units; convolve3x3 takes the same unit, so a
            // non-zero offset pushes the result to white or black exactly like the original
            convolve3x3(image, &kernel, 1.0 / factor, n(v, "offset"), false)
        },
    )
}

/// The six hatch layers switch on at these darkness levels.
const HATCH_THRESHOLDS: [f64; 6] = [0.14, 0.28, 0.42, 0.58, 0.74, 0.88];

/// Original: IsLine — true when `value` lies within half a thickness of a multiple of the spacing.
fn is_line(value: f64, spacing: f64, thickness: f64) -> bool {
    let mut modulo = value % spacing;
    // The remainder keeps the sign of the dividend: lift into 0..spacing
    if modulo < 0.0 {
        modulo += spacing;
    }
    modulo.min(spacing - modulo) <= thickness * 0.5
}

fn crosshatch() -> Arc<dyn ImageEffect> {
    fx(
        "crosshatch",
        "Crosshatch",
        "hash",
        "Renders the image as a crosshatch pen drawing.",
        vec![
            islider("lineSpacing", "Line spacing", 4.0, 24.0, 8.0),
            fslider("lineThickness", "Line thickness", 0.5, 4.0, 1.2),
            fslider("contrast", "Contrast", 50.0, 200.0, 120.0),
            islider("layerCount", "Layer count", 1.0, 6.0, 4.0),
        ],
        |image, v, _| {
            let spacing = clamp(n(v, "lineSpacing"), 4.0, 24.0);
            let thickness = clamp(n(v, "lineThickness"), 0.5, 4.0);
            let contrast = clamp(n(v, "contrast"), 50.0, 200.0) / 100.0;
            let layers = clamp(n(v, "layerCount"), 1.0, 6.0) as usize;
            let w = width_of(image);
            map_pixels(image, |c, idx| {
                let (x, y) = ((idx % w) as f64, (idx / w) as f64);
                let lum = clamp01((luminance01(px(c.r, c.g, c.b, 255.0)) - 0.5) * contrast + 0.5);
                let darkness = 1.0 - lum;
                // The six line directions: two diagonals, horizontal, vertical and two shallow diagonals
                let positions = [
                    ((x + y) * 0.7071).abs(),
                    ((x - y) * 0.7071).abs(),
                    y,
                    x,
                    x * 0.5 + y,
                    x * 0.5 - y,
                ];
                // A layer inks the pixel when it is dark enough for that layer and lies on one of its lines
                let active = (0..layers)
                    .filter(|&layer| {
                        darkness > HATCH_THRESHOLDS[layer] && is_line(positions[layer], spacing, thickness)
                    })
                    .count();
                let ink = active as f64 / layers as f64;
                // The ink may darken the pixel but never brighten it beyond a small margin
                let value = clamp01((lum * (1.0 - ink * 0.94)).min(lum + 0.06));
                let byte = clamp_to_byte(value * 255.0);
                px(byte, byte, byte, c.a)
            })
        },
    )
}
