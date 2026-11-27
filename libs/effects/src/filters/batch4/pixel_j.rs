//! Filter batch 4, part A: OldCameraFlashBurn, Outline, PaletteMap, PaperStencilMask, PencilSketch, PerlinNoise, PixelSorting,
//! Pixelate, PlasmaEnergyArcs.
//!
//! Original: `ImageEffects/Filters/{OldCameraFlashBurn, Outline, PaletteMap, PaperStencilMask, PencilSketch, PerlinNoise, PixelSorting,
//! Pixelate, PlasmaEnergyArcs}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/pixel-filters-j.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        old_camera_flash_burn(),
        outline(),
        palette_map(),
        paper_stencil_mask(),
        pencil_sketch(),
        perlin_noise(),
        pixel_sorting(),
        pixelate(),
        plasma_energy_arcs(),
    ]
}

/// Luminance of the pixel at (x, y) in 0..1.
fn lum01_at(image: &RgbaImage, x: usize, y: usize) -> f64 {
    let c = pixel_at(image, y * width_of(image) + x);
    luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
}

fn old_camera_flash_burn() -> Arc<dyn ImageEffect> {
    fx(
        "old_camera_flash_burn",
        "Old camera flash burn",
        "flashlight",
        "Simulates an old camera flash burn with warm glow and edge burn effects.",
        vec![
            fslider("flash_strength", "Flash strength", 0.0, 100.0, 70.0),
            fslider("flash_radius", "Flash radius", 20.0, 100.0, 68.0),
            fslider("edge_burn", "Edge burn", 0.0, 100.0, 45.0),
            fslider("warmth", "Warmth", 0.0, 100.0, 35.0),
            fslider("grain", "Grain", 0.0, 100.0, 20.0),
            fslider("center_x", "Center X", 0.0, 100.0, 50.0),
            fslider("center_y", "Center Y", 0.0, 100.0, 50.0),
        ],
        |image, v, _| {
            let flash_strength = clamp(n(v, "flash_strength"), 0.0, 100.0) / 100.0;
            let flash_radius = clamp(n(v, "flash_radius"), 20.0, 100.0) / 100.0;
            let edge_burn = clamp(n(v, "edge_burn"), 0.0, 100.0) / 100.0;
            let warmth = clamp(n(v, "warmth"), 0.0, 100.0);
            let grain = clamp(n(v, "grain"), 0.0, 100.0) / 100.0;
            // Nothing to apply
            if flash_strength <= 0.0001 && edge_burn <= 0.0001 && grain <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let right = (w as f64 - 1.0).max(1.0);
            let bottom = (h as f64 - 1.0).max(1.0);
            let cx = (clamp(n(v, "center_x"), 0.0, 100.0) / 100.0) * right;
            let cy = (clamp(n(v, "center_y"), 0.0, 100.0) / 100.0) * bottom;
            let sigma = 0.06 + flash_radius * 0.38;
            let sigma_inv = 1.0 / (2.0 * sigma * sigma).max(0.0001);
            generate_image(w, h, |x, y| {
                let c = pixel_at(image, y * w + x);
                let (mut r, mut g, mut b) = (c.r, c.g, c.b);
                let dx = (x as f64 - cx) / right;
                let dy = (y as f64 - cy) / bottom;
                let dist = (dx * dx + dy * dy).sqrt();
                // The flash: a Gaussian hot spot that blends towards a warm white
                let flash = flash_strength * (-(dist * dist) * sigma_inv).exp();
                // Only visible flashes blend
                if flash > 0.0001 {
                    let shoulder = flash.powf(0.72);
                    r = lerp(r, 255.0, shoulder);
                    g = lerp(g, 242.0 + warmth * 0.1, shoulder * 0.94);
                    b = lerp(b, 218.0 - warmth * 0.08, shoulder * 0.82);
                }
                // Edge burn: an orange-brown ring far from the centre, modulated by blocky noise
                if edge_burn > 0.0001 {
                    let burn_ring = smooth_step(0.54, 1.05, dist);
                    // Only inside the ring
                    if burn_ring > 0.0001 {
                        let noise_a = hash01(
                            (x as f64 * 0.12).trunc() as i64,
                            (y as f64 * 0.12).trunc() as i64,
                            611,
                        );
                        let noise_b = hash01(
                            (x as f64 * 0.032).trunc() as i64,
                            (y as f64 * 0.032).trunc() as i64,
                            1201,
                        );
                        let burn = burn_ring * edge_burn * (0.68 + 0.32 * (noise_a * 0.6 + noise_b * 0.4));
                        r = lerp(r, 220.0 + warmth * 0.22, burn * 0.44);
                        g = lerp(g, 98.0 + warmth * 0.18, burn * 0.38);
                        b = lerp(b, 36.0 + warmth * 0.12, burn * 0.3);
                        let dark = burn * 0.45;
                        r *= 1.0 - dark * 0.6;
                        g *= 1.0 - dark * 0.68;
                        b *= 1.0 - dark * 0.78;
                    }
                }
                // Film grain
                if grain > 0.0001 {
                    let noise = (hash01(x as i64, y as i64, 1703) * 2.0 - 1.0) * grain * 18.0;
                    r += noise * 1.05;
                    g += noise;
                    b += noise * 0.9;
                }
                px(r, g, b, c.a)
            })
        },
    )
}

/// Rectangular dilation of an 8-bit plane: every value becomes the maximum of its (2r+1) x (2r+1) window; outside counts as 0.
fn dilate_plane(plane: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    let mut horizontal = vec![0u8; plane.len()];
    // Horizontal pass, every row
    for y in 0..height {
        // Every pixel of the row
        for x in 0..width {
            let from = x.saturating_sub(radius);
            let to = (width - 1).min(x + radius);
            // Maximum along the window of the row
            let max = (from..=to)
                .map(|k| plane.get(y * width + k).copied().unwrap_or(0))
                .max();
            // Skip writes that fall outside the buffer.
            if let Some(slot) = horizontal.get_mut(y * width + x) {
                *slot = max.unwrap_or(0);
            }
        }
    }
    let mut out = vec![0u8; plane.len()];
    // Vertical pass over the horizontal result, every column
    for x in 0..width {
        // Every pixel of the column
        for y in 0..height {
            let from = y.saturating_sub(radius);
            let to = (height - 1).min(y + radius);
            // Maximum along the window of the column
            let max = (from..=to)
                .map(|k| horizontal.get(k * width + x).copied().unwrap_or(0))
                .max();
            // Skip writes that fall outside the buffer.
            if let Some(slot) = out.get_mut(y * width + x) {
                *slot = max.unwrap_or(0);
            }
        }
    }
    out
}

fn outline() -> Arc<dyn ImageEffect> {
    fx(
        "outline",
        "Outline",
        "square_dashed",
        "Applies an outline effect.",
        vec![
            islider("size", "Size", 1.0, 50.0, 3.0),
            islider("padding", "Padding", 0.0, 100.0, 0.0),
            bparam("outline_only", "Outline only", false),
            cparam("color", "Color", [0, 0, 0, 255]),
        ],
        |image, v, _| {
            let size = n(v, "size");
            let padding = n(v, "padding");
            // No outline
            if size <= 0.0 {
                return Ok(image.clone());
            }
            let expand = (size + padding) as usize;
            let (iw, ih) = (width_of(image), height_of(image));
            let (w, h) = (iw + expand * 2, ih + expand * 2);
            let color = col(v, "color");
            // 1. Alpha plane of the picture placed in the middle of the bigger canvas
            let mut alpha = vec![0u8; w * h];
            // Copy the alpha row by row
            for y in 0..ih {
                // Pixel by pixel
                for x in 0..iw {
                    // The alpha plane is padded by `expand` on every side; guard the index.
                    if let Some(slot) = alpha.get_mut((y + expand) * w + x + expand) {
                        *slot = pixel_at(image, y * iw + x).a as u8;
                    }
                }
            }
            // 2. The outline footprint: the dilated alpha, tinted with the colour, so its alpha is colour alpha times coverage
            let footprint = dilate_plane(&alpha, w, h, expand);
            // 3. A gap between picture and outline is carved with the dilation by the padding
            let gap = (padding > 0.0).then(|| dilate_plane(&alpha, w, h, padding as usize));
            let outline_only = b(v, "outline_only");
            let mut data = vec![0u8; w * h * 4];
            // 4. Compose per pixel: outline (with the gap), minus or plus the picture itself
            for i in 0..w * h {
                let mut da = (f64::from(footprint.get(i).copied().unwrap_or(0)) / 255.0) * (color.a / 255.0);
                // Carve the gap
                if let Some(gap) = &gap {
                    da *= 1.0 - f64::from(gap.get(i).copied().unwrap_or(0)) / 255.0;
                }
                let sa = f64::from(alpha.get(i).copied().unwrap_or(0)) / 255.0;
                let (x, y) = (i % w, i / w);
                let inside = x >= expand && x < expand + iw && y >= expand && y < expand + ih;
                // Outline only: the picture area is erased; otherwise the picture is drawn over the outline (source over)
                if outline_only {
                    let a = da * (1.0 - sa);
                    // Fully erased pixel
                    if a <= 0.0 {
                        continue;
                    }
                    put_pixel(
                        &mut data,
                        i,
                        px(color.r, color.g, color.b, clamp_to_byte(a * 255.0)),
                    );
                } else {
                    // The picture's own colour, only inside its rectangle
                    let s = if inside {
                        pixel_at(image, (y - expand) * iw + (x - expand))
                    } else {
                        TRANSPARENT
                    };
                    let out_a = sa + da * (1.0 - sa);
                    // Nothing here
                    if out_a <= 0.0 {
                        continue;
                    }
                    let mix =
                        |src: f64, over: f64| clamp_to_byte((src * sa + over * da * (1.0 - sa)) / out_a);
                    put_pixel(
                        &mut data,
                        i,
                        px(
                            mix(s.r, color.r),
                            mix(s.g, color.g),
                            mix(s.b, color.b),
                            clamp_to_byte(out_a * 255.0),
                        ),
                    );
                }
            }
            new_image(w, h, data)
        },
    )
}

fn palette_map() -> Arc<dyn ImageEffect> {
    fx(
        "palette_map",
        "Palette map",
        "swatch_book",
        "Reduces the image to a limited color palette by quantization.",
        vec![islider("levels", "Color levels", 2.0, 32.0, 6.0)],
        |image, v, _| {
            let levels = clamp(n(v, "levels"), 2.0, 32.0);
            let step = 255.0 / (levels - 1.0);
            // Snap every colour channel to the nearest level (the final cast truncates); alpha stays
            map_pixels(image, |c, _| {
                let snap = |value: f64| {
                    clamp(
                        ((value / step).round_ties_even().clamp(0.0, levels - 1.0) * step).trunc(),
                        0.0,
                        255.0,
                    )
                };
                px(snap(c.r), snap(c.g), snap(c.b), c.a)
            })
        },
    )
}

fn paper_stencil_mask() -> Arc<dyn ImageEffect> {
    fx(
        "paper_stencil_mask",
        "Paper stencil mask",
        "stamp",
        "Applies a paper stencil mask effect with adjustable threshold and edge strength.",
        vec![
            fslider("threshold", "Threshold", 0.0, 255.0, 140.0),
            fslider("feather_radius", "Feather radius", 0.0, 200.0, 8.0),
            fslider("edge_strength", "Edge strength", 0.0, 100.0, 70.0),
            fslider("background_dim", "Background dim", 0.0, 100.0, 35.0),
            bparam("invert_mask", "Invert mask", false),
            cparam("stencil_color", "Stencil color", [0, 0, 0, 220]),
        ],
        |image, v, _| {
            let threshold01 = clamp(n(v, "threshold"), 0.0, 255.0) / 255.0;
            let feather = clamp(clamp(n(v, "feather_radius"), 0.0, 200.0), 0.0, 30.0) / 30.0;
            let feather_range = 0.02 + 0.13 * feather;
            let edge_strength01 = clamp(n(v, "edge_strength"), 0.0, 100.0) / 100.0;
            // Neither stencil nor dimming
            if edge_strength01 <= 0.0 && n(v, "background_dim") <= 0.0 {
                return Ok(image.clone());
            }
            let dim_factor = clamp01(1.0 - clamp(n(v, "background_dim"), 0.0, 100.0) / 100.0);
            let stencil = col(v, "stencil_color");
            let stencil_mix_cap = (stencil.a / 255.0) * edge_strength01;
            let invert = b(v, "invert_mask");
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            generate_image(w, h, |x, y| {
                let c = pixel_at(image, y * w + x);
                let lum = lum01_at(image, x, y);
                // A tiny deterministic jitter avoids banding at large feathers
                let jitter = (hash01(x as i64, y as i64, 1337 ^ 0xcafe) * 2.0 - 1.0) * 0.003;
                let mut mask_alpha = smooth_step(
                    threshold01 - feather_range + jitter,
                    threshold01 + feather_range + jitter,
                    lum,
                );
                // The inverted mask swaps stencil and paper
                if invert {
                    mask_alpha = 1.0 - mask_alpha;
                }
                let stencil_mix = clamp01(mask_alpha * stencil_mix_cap);
                let mix = |value: f64, over: f64| {
                    lerp((value / 255.0) * dim_factor, over / 255.0, stencil_mix) * 255.0
                };
                px(mix(c.r, stencil.r), mix(c.g, stencil.g), mix(c.b, stencil.b), c.a)
            })
        },
    )
}

/// Original: BoxBlur (PencilSketch): a separable box blur with clamped coordinates over a float plane.
fn box_blur_plane(source: &[f64], width: usize, height: usize, radius: i64) -> Vec<f64> {
    let (right, bottom) = (width as i64 - 1, height as i64 - 1);
    let window = (radius * 2 + 1) as f64;
    let at = |plane: &[f64], index: i64| plane.get(index as usize).copied().unwrap_or(0.0);
    let mut horizontal = vec![0.0; source.len()];
    // Horizontal pass with a sliding sum, row by row
    for y in 0..height as i64 {
        let row = y * width as i64;
        let mut acc = 0.0;
        // Initial window around x = 0
        for k in -radius..=radius {
            acc += at(source, row + k.clamp(0, right));
        }
        // Slide to the right: add the entering sample, drop the leaving one
        for x in 0..=right {
            // Guard the running-sum slot against the buffer bounds.
            if let Some(slot) = horizontal.get_mut((row + x) as usize) {
                *slot = acc / window;
            }
            acc += at(source, row + (x + radius + 1).clamp(0, right))
                - at(source, row + (x - radius).clamp(0, right));
        }
    }
    let mut vertical = vec![0.0; source.len()];
    let stride = width as i64;
    // Vertical pass, column by column
    for x in 0..stride {
        let mut acc = 0.0;
        // Initial window around y = 0
        for k in -radius..=radius {
            acc += at(&horizontal, k.clamp(0, bottom) * stride + x);
        }
        // Slide down
        for y in 0..=bottom {
            // Guard the running-sum slot against the buffer bounds.
            if let Some(slot) = vertical.get_mut((y * stride + x) as usize) {
                *slot = acc / window;
            }
            acc += at(&horizontal, (y + radius + 1).clamp(0, bottom) * stride + x)
                - at(&horizontal, (y - radius).clamp(0, bottom) * stride + x);
        }
    }
    vertical
}

fn pencil_sketch() -> Arc<dyn ImageEffect> {
    fx(
        "pencil_sketch",
        "Pencil sketch",
        "pencil_line",
        "Converts the image to a pencil sketch style drawing.",
        vec![
            islider("blur_radius", "Blur radius", 1.0, 24.0, 8.0),
            fslider("edge_strength", "Edge strength", 0.0, 160.0, 65.0),
            fslider("pencil_darkness", "Pencil darkness", 0.0, 100.0, 70.0),
            fslider("paper_brightness", "Paper brightness", 40.0, 130.0, 100.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let blur_radius = clamp(n(v, "blur_radius"), 1.0, 24.0) as i64;
            let edge_strength = clamp(n(v, "edge_strength"), 0.0, 160.0) / 100.0;
            let darkness = clamp(n(v, "pencil_darkness"), 0.0, 100.0) / 100.0;
            let paper = clamp(n(v, "paper_brightness"), 40.0, 130.0) / 100.0;
            let count = w * h;
            // 1. Luminance and its inverse
            let gray: Vec<f64> = (0..count).map(|i| lum01_at(image, i % w, i / w)).collect();
            let inverse: Vec<f64> = gray.iter().map(|g| 1.0 - g).collect();
            // 2. Blurred inverse (colour dodge source) and Sobel edge strength
            let blurred_inverse = box_blur_plane(&inverse, w, h, blur_radius);
            let g = |x: i64, y: i64| {
                let (cx, cy) = (
                    x.clamp(0, w as i64 - 1) as usize,
                    y.clamp(0, h as i64 - 1) as usize,
                );
                gray.get(cy * w + cx).copied().unwrap_or(0.0)
            };
            let mut edges = vec![0.0; count];
            // Sobel on the clamped neighbourhood
            for y in 0..h as i64 {
                // Every column
                for x in 0..w as i64 {
                    let gx = -g(x - 1, y - 1)
                        + g(x + 1, y - 1)
                        + (-2.0 * g(x - 1, y) + 2.0 * g(x + 1, y))
                        + (-g(x - 1, y + 1) + g(x + 1, y + 1));
                    let gy = -g(x - 1, y - 1) - 2.0 * g(x, y - 1) - g(x + 1, y - 1)
                        + (g(x - 1, y + 1) + 2.0 * g(x, y + 1) + g(x + 1, y + 1));
                    // Store the edge strength only when the index is in range.
                    if let Some(slot) = edges.get_mut(y as usize * w + x as usize) {
                        *slot = clamp((gx * gx + gy * gy).sqrt() / 4.0, 0.0, 1.0);
                    }
                }
            }
            // 3. Colour dodge of the gray over the blurred inverse, darkened by edges, gamma and paper brightness
            map_pixels(image, |c, i| {
                let gray_i = gray.get(i).copied().unwrap_or(0.0);
                let sketch = clamp(
                    gray_i / (1.0 - blurred_inverse.get(i).copied().unwrap_or(0.0)).max(0.03),
                    0.0,
                    1.0,
                );
                let mut value = clamp(
                    sketch - edges.get(i).copied().unwrap_or(0.0) * edge_strength * 0.85,
                    0.0,
                    1.0,
                );
                value = value.powf(1.0 + darkness * 1.75);
                value = lerp(value, 1.0, clamp(paper - 1.0, 0.0, 0.6));
                let byte = clamp_to_byte(value * 255.0);
                px(byte, byte, byte, c.a)
            })
        },
    )
}

/// Ken Perlin's reference permutation table.
const PERM: [u8; 256] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69, 142, 8, 99,
    37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219, 203, 117, 35, 11, 32,
    57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175, 74, 165, 71, 134, 139, 48, 27,
    166, 77, 146, 158, 231, 83, 111, 229, 122, 60, 211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244,
    102, 143, 54, 65, 25, 63, 161, 1, 216, 80, 73, 209, 76, 132, 187, 208, 89, 18, 169, 200, 196, 135, 130,
    116, 188, 159, 86, 164, 100, 109, 198, 173, 186, 3, 64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147,
    118, 126, 255, 82, 85, 212, 207, 206, 59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119,
    248, 152, 2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110,
    79, 113, 224, 232, 178, 185, 112, 104, 218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179,
    162, 241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184, 84, 204, 176,
    115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141, 128, 195, 78,
    66, 215, 61, 156, 180,
];

/// The permutation entry for an index (wrapped to the 256 table).
fn perm(i: i64) -> i64 {
    i64::from(PERM.get((i & 255) as usize).copied().unwrap_or(0))
}

fn fade_curve(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Original: Grad: the low two bits of the hash pick one of four diagonal gradients.
fn grad(hash: i64, x: f64, y: f64) -> f64 {
    // Four diagonal directions
    match hash & 3 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        _ => -x - y,
    }
}

/// Original: PerlinNoise: classic 2D gradient noise in about -1..1.
fn perlin(x: f64, y: f64) -> f64 {
    // Lattice cell (wrapped to the 256 table) and the position inside it
    let xi = (x.floor() as i64) & 255;
    let yi = (y.floor() as i64) & 255;
    let (xf, yf) = (x - x.floor(), y - y.floor());
    let (u, w) = (fade_curve(xf), fade_curve(yf));
    let aa = perm(perm(xi) + yi);
    let ab = perm(perm(xi) + yi + 1);
    let ba = perm(perm((xi + 1) & 255) + yi);
    let bb = perm(perm((xi + 1) & 255) + yi + 1);
    lerp(
        lerp(grad(aa, xf, yf), grad(ba, xf - 1.0, yf), u),
        lerp(grad(ab, xf, yf - 1.0), grad(bb, xf - 1.0, yf - 1.0), u),
        w,
    )
}

/// Original: FractalPerlin: summed octaves normalized by the total amplitude, offset per seed and octave to decorrelate.
fn fractal_perlin(x: f64, y: f64, octaves: i64, persistence: f64, seed: f64) -> f64 {
    let (mut value, mut amplitude, mut frequency, mut max_amplitude) = (0.0, 1.0, 1.0, 0.0);
    // Each octave doubles the frequency and scales the amplitude by the persistence
    for i in 0..octaves {
        let o = i as f64;
        value += perlin(
            x * frequency + (seed * 137.3 + o * 47.7),
            y * frequency + (seed * 251.1 + o * 89.3),
        ) * amplitude;
        max_amplitude += amplitude;
        frequency *= 2.0;
        amplitude *= persistence;
    }
    // No amplitude at all gives no noise
    if max_amplitude > 0.0 {
        value / max_amplitude
    } else {
        0.0
    }
}

fn perlin_noise() -> Arc<dyn ImageEffect> {
    fx(
        "perlin_noise",
        "Perlin noise",
        "waves",
        "Generates a Perlin noise pattern and blends it with the image.",
        vec![
            fslider("scale", "Scale", 1.0, 500.0, 64.0),
            islider("octaves", "Octaves", 1.0, 8.0, 4.0),
            fslider("persistence", "Persistence", 0.0, 1.0, 0.5),
            fslider("strength", "Strength", 0.0, 100.0, 50.0),
            bparam("monochrome", "Monochrome", true),
        ],
        |image, v, _| {
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            // No noise
            if strength <= 0.0 {
                return Ok(image.clone());
            }
            let inv_scale = 1.0 / n(v, "scale").max(1.0);
            let octaves = clamp(n(v, "octaves"), 1.0, 8.0) as i64;
            let persistence = clamp(n(v, "persistence"), 0.0, 1.0);
            let monochrome = b(v, "monochrome");
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            generate_image(w, h, |x, y| {
                let c = pixel_at(image, y * w + x);
                // One noise value for all channels, or one per channel
                let noise = |channel: f64| {
                    // Monochrome noise shares one seed across channels.
                    let seed = if monochrome { 0.0 } else { channel };
                    (fractal_perlin(
                        x as f64 * inv_scale,
                        y as f64 * inv_scale,
                        octaves,
                        persistence,
                        seed,
                    ) + 1.0)
                        * 0.5
                };
                px(
                    lerp(c.r / 255.0, noise(0.0), strength) * 255.0,
                    lerp(c.g / 255.0, noise(1.0), strength) * 255.0,
                    lerp(c.b / 255.0, noise(2.0), strength) * 255.0,
                    c.a,
                )
            })
        },
    )
}

const SORT_SEED: i64 = 3110;

/// Original: ComputeHue: hue 0..1 (0 for grays).
fn hue_metric(r8: f64, g8: f64, b8: f64) -> f64 {
    let (r, g, b) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    // Gray: no hue
    if delta <= 0.0001 {
        return 0.0;
    }
    // The hue sector depends on the largest channel
    let mut hue = if max == r {
        ((g - b) / delta) % 6.0
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    hue /= 6.0;
    // Negative hues wrap around
    if hue < 0.0 { hue + 1.0 } else { hue }
}

fn pixel_sorting() -> Arc<dyn ImageEffect> {
    fx(
        "pixel_sorting",
        "Pixel sorting",
        "arrow_down_wide_narrow",
        "Sorts pixels along rows or columns based on brightness or hue thresholds.",
        vec![
            eparam(
                "direction",
                "Direction",
                "Vertical",
                &[("Horizontal", "Horizontal"), ("Vertical", "Vertical")],
            ),
            eparam(
                "metric",
                "Metric",
                "Brightness",
                &[("Brightness", "Brightness"), ("Hue", "Hue")],
            ),
            fslider("threshold_low", "Threshold low", 0.0, 100.0, 12.0),
            fslider("threshold_high", "Threshold high", 0.0, 100.0, 85.0),
            islider("min_span_length", "Min span length", 2.0, 256.0, 8.0),
            islider("max_span_length", "Max span length", 2.0, 512.0, 120.0),
            fslider("sort_probability", "Sort probability", 0.0, 100.0, 85.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let mut low = clamp(n(v, "threshold_low"), 0.0, 100.0) / 100.0;
            let mut high = clamp(n(v, "threshold_high"), 0.0, 100.0) / 100.0;
            // Swapped thresholds are put in order
            if high < low {
                std::mem::swap(&mut low, &mut high);
            }
            let min_span = clamp(n(v, "min_span_length"), 2.0, 256.0) as usize;
            let max_span = clamp(n(v, "max_span_length"), min_span as f64, 512.0) as usize;
            let probability = clamp(n(v, "sort_probability"), 0.0, 100.0) / 100.0;
            let horizontal = s(v, "direction") == "Horizontal";
            let use_hue = s(v, "metric") == "Hue";
            let mut pixels: Vec<Px> = (0..w * h).map(|p| pixel_at(image, p)).collect();
            // The sort key of a pixel: hue or brightness
            let metric = |c: Px| {
                // Hue or luminance, as chosen
                if use_hue {
                    hue_metric(c.r, c.g, c.b)
                } else {
                    luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
                }
            };
            // Horizontal sorting walks rows; vertical sorting walks columns.
            let (lines, length) = if horizontal { (h, w) } else { (w, h) };
            // Map (line, position) back to the flat pixel index for either direction.
            let index_at = |line: usize, p: usize| if horizontal { line * w + p } else { p * w + line };
            // Every row (or column): find runs of pixels whose metric is between the thresholds and sort the long enough ones
            for line in 0..lines {
                let mut pos = 0;
                // Walk the line
                while pos < length {
                    let m = metric(pixels.get(index_at(line, pos)).copied().unwrap_or(TRANSPARENT));
                    // Outside the thresholds: skip
                    if m < low || m > high {
                        pos += 1;
                        continue;
                    }
                    let start = pos;
                    pos += 1;
                    // Extend the run while the metric stays inside the thresholds
                    while pos < length {
                        let m = metric(pixels.get(index_at(line, pos)).copied().unwrap_or(TRANSPARENT));
                        // The run ends at the first pixel outside
                        if m < low || m > high {
                            break;
                        }
                        pos += 1;
                    }
                    // Runs shorter than the minimum are left alone
                    if pos - start < min_span {
                        continue;
                    }
                    let mut cursor = start;
                    // Long runs are cut into segments of at most max_span pixels; each is sorted with the given probability
                    while cursor < pos {
                        let segment_length = (pos - cursor).min(max_span);
                        // A short remainder is dropped
                        if segment_length < min_span {
                            break;
                        }
                        // The sort key reads the colour component chosen for this direction.
                        let selector = if horizontal {
                            hash01(cursor as i64, line as i64, SORT_SEED ^ 1187)
                        } else {
                            hash01(line as i64, cursor as i64, SORT_SEED ^ 7723)
                        };
                        // Only the selected segments are sorted
                        if selector <= probability {
                            let positions: Vec<usize> =
                                (0..segment_length).map(|i| index_at(line, cursor + i)).collect();
                            let mut keyed: Vec<(f64, Px)> = positions
                                .iter()
                                .map(|&p| {
                                    let c = pixels.get(p).copied().unwrap_or(TRANSPARENT);
                                    (metric(c), c)
                                })
                                .collect();
                            // Ascending by key; the sort is stable like the TS port's
                            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                            // Write the sorted pixels back along the segment
                            for (&p, (_, c)) in positions.iter().zip(keyed) {
                                // Write the sorted colour back only for valid positions.
                                if let Some(slot) = pixels.get_mut(p) {
                                    *slot = c;
                                }
                            }
                        }
                        cursor += segment_length;
                    }
                }
            }
            let mut data = vec![0u8; w * h * 4];
            // Back to bytes
            for (p, c) in pixels.into_iter().enumerate() {
                put_pixel(&mut data, p, c);
            }
            new_image(w, h, data)
        },
    )
}

fn pixelate() -> Arc<dyn ImageEffect> {
    fx(
        "pixelate",
        "Pixelate",
        "grid_2x2",
        "Pixelates the image.",
        vec![islider("size", "Size", 1.0, 200.0, 10.0)],
        |image, v, _| {
            let size = n(v, "size");
            // Size 1 is the identity
            if size <= 1.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let small_w = ((w as f64 / size).trunc() as usize).max(1);
            let small_h = ((h as f64 / size).trunc() as usize).max(1);
            // 1. Downscale with nearest sampling: each small pixel reads the source pixel under its centre
            let small: Vec<Px> = (0..small_w * small_h)
                .map(|k| {
                    let (i, j) = (k % small_w, k / small_w);
                    let sx = (w - 1).min((((i as f64 + 0.5) * w as f64) / small_w as f64).floor() as usize);
                    let sy = (h - 1).min((((j as f64 + 0.5) * h as f64) / small_h as f64).floor() as usize);
                    pixel_at(image, sy * w + sx)
                })
                .collect();
            // 2. Upscale back with nearest sampling
            generate_image(w, h, |x, y| {
                let i = (small_w - 1).min((((x as f64 + 0.5) * small_w as f64) / w as f64).floor() as usize);
                let j = (small_h - 1).min((((y as f64 + 0.5) * small_h as f64) / h as f64).floor() as usize);
                small.get(j * small_w + i).copied().unwrap_or(TRANSPARENT)
            })
        },
    )
}

fn plasma_energy_arcs() -> Arc<dyn ImageEffect> {
    fx(
        "plasma_energy_arcs",
        "Plasma energy arcs",
        "zap",
        "Generates plasma-like energy arcs overlaid on the image.",
        vec![
            fslider("energy", "Energy", 0.0, 100.0, 65.0),
            fslider("arc_density", "Arc density", 0.0, 100.0, 46.0),
            fslider("glow", "Glow", 0.0, 100.0, 70.0),
            fslider("turbulence", "Turbulence", 0.0, 100.0, 52.0),
            fslider("thickness", "Thickness", 0.0, 100.0, 38.0),
        ],
        |image, v, _| {
            let energy = clamp(n(v, "energy"), 0.0, 100.0) / 100.0;
            let arc_density = clamp(n(v, "arc_density"), 0.0, 100.0) / 100.0;
            let glow = clamp(n(v, "glow"), 0.0, 100.0) / 100.0;
            let turbulence = clamp(n(v, "turbulence"), 0.0, 100.0) / 100.0;
            let thickness = clamp(n(v, "thickness"), 0.0, 100.0) / 100.0;
            // No arcs
            if energy <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let inv_width = 1.0 / (w as f64 - 1.0).max(1.0);
            let inv_height = 1.0 / (h as f64 - 1.0).max(1.0);
            let line_width = 0.02 + (1.0 - thickness) * 0.1;
            let density_freq = 16.0 + arc_density * 18.0;
            let turbulence_freq = 2.0 + turbulence * 6.0;
            let screen_mix = |base: f64, overlay: f64| 1.0 - (1.0 - base) * (1.0 - clamp01(overlay));
            generate_image(w, h, |x, y| {
                let vv = y as f64 * inv_height;
                let u = x as f64 * inv_width;
                // Three warped waves: the arcs are where their mixes cross zero
                let field_a = (u * density_freq
                    + (vv * turbulence_freq * 2.4 + 0.7).sin() * (1.8 + turbulence * 4.5)
                    + 0.8)
                    .sin();
                let field_b = (vv * (density_freq * 0.92)
                    - (u * turbulence_freq * 1.6 - 1.1).sin() * (1.4 + turbulence * 4.2)
                    - 1.3)
                    .cos();
                let field_c = ((u + vv) * (10.0 + arc_density * 12.0) + 2.1).sin();
                let core_field = field_a * 0.46 + field_b * 0.34 + field_c * 0.2;
                let branch_field = field_a * 0.28 - field_b * 0.44 + field_c * 0.28;
                let core = 1.0 - smooth_step(line_width, line_width + 0.08, core_field.abs());
                let branch = 1.0 - smooth_step(line_width * 0.7, line_width * 0.7 + 0.09, branch_field.abs());
                let edge = clamp01(
                    ((lum01_at(image, (w - 1).min(x + 1), y) - lum01_at(image, x.saturating_sub(1), y))
                        .abs()
                        + (lum01_at(image, x, (h - 1).min(y + 1)) - lum01_at(image, x, y.saturating_sub(1)))
                            .abs())
                        * 1.1,
                );
                let arc = core.max(branch * 0.72) * (0.72 + edge * 0.28);
                let glow_mask = arc.max(0.0).powf(0.34) * glow;
                let core_mask = arc * energy;
                let c = pixel_at(image, y * w + x);
                // Screen the blue-white arc over the picture, then push the core towards white
                let out_r = lerp(
                    screen_mix(c.r / 255.0, core_mask * 0.2 + glow_mask * 0.1),
                    1.0,
                    core_mask * 0.18,
                );
                let out_g = lerp(
                    screen_mix(c.g / 255.0, core_mask * 0.7 + glow_mask * 0.26),
                    1.0,
                    core_mask * 0.22,
                );
                let out_b = lerp(
                    screen_mix(c.b / 255.0, core_mask + glow_mask * 0.34),
                    1.0,
                    core_mask * 0.28,
                );
                px(out_r * 255.0, out_g * 255.0, out_b * 255.0, c.a)
            })
        },
    )
}
