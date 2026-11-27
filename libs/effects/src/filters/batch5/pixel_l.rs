//! Filter batch 5, part A: SoftDiffusion, SpinBlur, StainedGlass, StarFilter.
//!
//! Original: `ImageEffects/Filters/{SoftDiffusion, SpinBlur, StainedGlass, StarFilter}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-l.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![soft_diffusion(), spin_blur(), stained_glass(), star_filter()]
}

/// A bloomed, warmed and contrast-softened glow over the picture.
fn soft_diffusion() -> Arc<dyn ImageEffect> {
    fx(
        "soft_diffusion",
        "Soft diffusion",
        "circle_fading_plus",
        "Applies a soft diffusion glow with bloom and warmth.",
        vec![
            fslider("amount", "Amount", 0.0, 100.0, 52.0),
            fslider("radius", "Radius", 0.0, 30.0, 12.0),
            fslider("highlight_bloom", "Highlight bloom", 0.0, 100.0, 40.0),
            fslider("contrast_softening", "Contrast softening", 0.0, 100.0, 28.0),
            fslider("warmth", "Warmth", 0.0, 100.0, 22.0),
        ],
        |image, v, _| {
            let amount = clamp(n(v, "amount"), 0.0, 100.0) / 100.0;
            let radius = clamp(n(v, "radius"), 0.0, 30.0);
            let bloom = clamp(n(v, "highlight_bloom"), 0.0, 100.0) / 100.0;
            let softness = clamp(n(v, "contrast_softening"), 0.0, 100.0) / 100.0;
            let warmth = clamp(n(v, "warmth"), 0.0, 100.0) / 100.0;
            // No diffusion
            if amount <= 0.0001 {
                return Ok(image.clone());
            }
            let blurred = blurred_clamp(image, radius.max(0.1))?;
            let post_contrast = 1.0 - softness * 0.28;
            // Every pixel
            map_pixels(image, |src, i| {
                let blur = pixel_at(&blurred, i);
                let blur_lum = luminance01(px(blur.r, blur.g, blur.b, 255.0));
                // Bright parts of the blurred copy bloom more
                let bloom_mask = 0.45 + bloom * blur_lum.powf(1.7) * 0.85;
                let (sr, sg, sb) = (src.r / 255.0, src.g / 255.0, src.b / 255.0);
                let mut r = lerp(
                    sr,
                    screen(sr, (blur.r / 255.0) * bloom_mask * (1.02 + warmth * 0.08)),
                    amount,
                );
                let mut g = lerp(sg, screen(sg, (blur.g / 255.0) * bloom_mask * 0.96), amount);
                let mut b = lerp(
                    sb,
                    screen(sb, (blur.b / 255.0) * bloom_mask * (0.92 - warmth * 0.06)),
                    amount,
                );
                r = apply_contrast(r, post_contrast);
                g = apply_contrast(g, post_contrast);
                b = apply_contrast(b, post_contrast);
                // A warm cast in the bright areas
                if warmth > 0.0001 {
                    let warm_mask = warmth * blur_lum.powf(1.35) * 0.22;
                    r = screen(r, warm_mask);
                    g = screen(g, warm_mask * 0.55);
                    b = lerp(b, (b - warm_mask * 0.12).max(0.0), warm_mask);
                }
                px(r * 255.0, g * 255.0, b * 255.0, src.a)
            })
        },
    )
}

/// A rotational motion blur around a centre point.
fn spin_blur() -> Arc<dyn ImageEffect> {
    fx(
        "spin_blur",
        "Spin blur",
        "rotate_cw",
        "Applies a rotational motion blur around a center point.",
        vec![
            fslider("angle", "Angle", 0.0, 180.0, 20.0),
            islider("samples", "Samples", 4.0, 64.0, 24.0),
            fslider("center_x", "Center X", 0.0, 100.0, 50.0),
            fslider("center_y", "Center Y", 0.0, 100.0, 50.0),
        ],
        |image, v, _| {
            let angle = clamp(n(v, "angle"), 0.0, 180.0);
            // No rotation: the picture is returned as it is
            if angle <= 0.001 {
                return Ok(image.clone());
            }
            let sample_count = clamp(n(v, "samples"), 4.0, 64.0) as usize;
            let (w, h) = (width_of(image), height_of(image));
            let cx = (clamp(n(v, "center_x"), 0.0, 100.0) / 100.0) * (w as f64 - 1.0);
            let cy = (clamp(n(v, "center_y"), 0.0, 100.0) / 100.0) * (h as f64 - 1.0);
            let max_radians = angle * (std::f64::consts::PI / 180.0);
            let half = (sample_count as f64 - 1.0) * 0.5;
            // A single sample has no spread, so avoid dividing by zero.
            let inv_half = if half <= 0.0001 { 1.0 } else { 1.0 / half };
            // Rotation angles spread evenly from -angle to +angle; samples near the middle weigh more
            let turns: Vec<f64> = (0..sample_count)
                .map(|i| ((i as f64 - half) * inv_half) * max_radians)
                .collect();
            let sines: Vec<f64> = turns.iter().map(|t| t.sin()).collect();
            let cosines: Vec<f64> = turns.iter().map(|t| t.cos()).collect();
            let weights: Vec<f64> = (0..sample_count)
                .map(|i| 1.0 - ((i as f64 - half) * inv_half).abs() * 0.7)
                .collect();
            generate_image(w, h, |x, y| {
                let dx = x as f64 - cx;
                let dy = y as f64 - cy;
                // The exact centre does not move
                if dx * dx + dy * dy < 0.25 {
                    return pixel_at(image, y * w + x);
                }
                let (mut sr, mut sg, mut sb, mut sa, mut sw) = (0.0, 0.0, 0.0, 0.0, 0.0);
                // Average of the pixel's positions rotated around the centre
                for i in 0..sample_count {
                    let s = bilinear_sample(
                        image,
                        cx + (dx * cosines[i] - dy * sines[i]),
                        cy + (dx * sines[i] + dy * cosines[i]),
                    );
                    sr += s.r * weights[i];
                    sg += s.g * weights[i];
                    sb += s.b * weights[i];
                    sa += s.a * weights[i];
                    sw += weights[i];
                }
                let inv = 1.0 / sw.max(0.0001);
                px(sr * inv, sg * inv, sb * inv, sa * inv)
            })
        },
    )
}

/// Original: Hash01 (StainedGlass): its own uint32 hash of the cell coordinates and a seed, narrowed to single precision.
fn glass_hash(x: i64, y: i64, seed: u32) -> f64 {
    let h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    f64::from((f64::from(mix_hash32(h ^ seed) & 0x00ff_ffff) / 16_777_215.0) as f32)
}

/// A jittered cell centre of the stained glass with its colour.
struct GlassCell {
    x: f64,
    y: f64,
    color: Px,
}

/// A jittered-grid mosaic with lead lines between the cells.
fn stained_glass() -> Arc<dyn ImageEffect> {
    fx(
        "stained_glass",
        "Stained glass",
        "hexagon",
        "Creates a stained glass mosaic effect with lead borders.",
        vec![
            islider("tile_size", "Tile size", 6.0, 120.0, 22.0),
            fslider("irregularity", "Irregularity", 0.0, 100.0, 55.0),
            fslider("lead_width", "Lead width", 0.0, 12.0, 1.8),
            fslider("lead_opacity", "Lead opacity", 0.0, 100.0, 85.0),
            fslider("color_boost", "Color boost", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            let tile = clamp(n(v, "tile_size"), 6.0, 120.0);
            let irregularity = clamp(n(v, "irregularity"), 0.0, 100.0) / 100.0;
            let lead_width = clamp(n(v, "lead_width"), 0.0, 12.0);
            let lead_opacity = clamp(n(v, "lead_opacity"), 0.0, 100.0) / 100.0;
            let color_boost = clamp(n(v, "color_boost"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let (right, bottom) = (w as f64 - 1.0, h as f64 - 1.0);
            let grid_w = (w as f64 / tile).ceil() as usize + 2;
            let grid_h = (h as f64 / tile).ceil() as usize + 2;
            let jitter = tile * 0.5 * irregularity;
            // The fixed seed 1337 times a large odd multiplier (uint32 arithmetic)
            let base_seed = 1337u32.wrapping_mul((-2_048_144_777i32) as u32);
            let mut grid: Vec<GlassCell> = Vec::with_capacity(grid_w * grid_h);
            // One jittered cell centre per grid point, with the colour of the pixel under it
            for gy in 0..grid_h {
                for gx in 0..grid_w {
                    let jx = (glass_hash(gx as i64, gy as i64, base_seed ^ 0x9e37_79b9) * 2.0 - 1.0) * jitter;
                    let jy = (glass_hash(gx as i64, gy as i64, base_seed ^ 0x85eb_ca6b) * 2.0 - 1.0) * jitter;
                    let cx = clamp((gx as f64 - 1.0 + 0.5) * tile + jx, 0.0, right);
                    let cy = clamp((gy as f64 - 1.0 + 0.5) * tile + jy, 0.0, bottom);
                    let sx = clamp(cx.round_ties_even(), 0.0, right) as usize;
                    let sy = clamp(cy.round_ties_even(), 0.0, bottom) as usize;
                    let mut color = pixel_at(image, sy * w + sx);
                    // Colour boost pushes the channels away from their mean (integer rounding like the original)
                    if color_boost > 0.0 {
                        let gray = (color.r + color.g + color.b) / 3.0;
                        let factor = 1.0 + color_boost;
                        let push = |c: f64| clamp((gray + (c - gray) * factor).round_ties_even(), 0.0, 255.0);
                        color = px(push(color.r), push(color.g), push(color.b), color.a);
                    }
                    grid.push(GlassCell { x: cx, y: cy, color });
                }
            }
            // Every pixel takes the colour of the nearest cell; lead lines darken it near the border to the second nearest
            generate_image(w, h, |x, y| {
                let gy = (y as f64 / tile).trunc() as usize + 1;
                let gx = (x as f64 / tile).trunc() as usize + 1;
                let (mut nearest, mut second) = (f64::MAX, f64::MAX);
                let mut nearest_color = pixel_at(image, y * w + x);
                // The 3x3 grid cells around the pixel's cell
                for ny in gy - 1..=gy + 1 {
                    for nx in gx - 1..=gx + 1 {
                        let cell = &grid[ny * grid_w + nx];
                        let d2 = (x as f64 - cell.x).powi(2) + (y as f64 - cell.y).powi(2);
                        // Track the two nearest distances
                        if d2 < nearest {
                            second = nearest;
                            nearest = d2;
                            nearest_color = cell.color;
                        } else if d2 < second {
                            second = d2;
                        }
                    }
                }
                let mut output = nearest_color;
                // Lead: darken towards black within `lead_width` of the border between two cells
                if lead_width > 0.0 && second < f64::MAX {
                    let edge_distance = (second.sqrt() - nearest.sqrt()) * 0.5;
                    // Only pixels close to the border are darkened
                    if edge_distance < lead_width {
                        let keep = 1.0 - clamp(lead_opacity * (1.0 - edge_distance / lead_width), 0.0, 1.0);
                        let dark = |c: f64| clamp((c * keep).round_ties_even(), 0.0, 255.0);
                        output = px(dark(output.r), dark(output.g), dark(output.b), output.a);
                    }
                }
                output
            })
        },
    )
}

/// Star-shaped light streaks from the bright areas.
fn star_filter() -> Arc<dyn ImageEffect> {
    fx(
        "star_filter",
        "Star filter",
        "star",
        "Adds star-shaped light streaks to bright areas.",
        vec![
            fslider("threshold", "Threshold", 0.0, 100.0, 74.0),
            fslider("length", "Length", 4.0, 80.0, 40.0),
            fslider("strength", "Strength", 0.0, 100.0, 58.0),
            fslider("rotation", "Rotation", 0.0, 360.0, 0.0),
            fslider("warmth", "Warmth", 0.0, 100.0, 48.0),
        ],
        |image, v, _| {
            let threshold = clamp(n(v, "threshold"), 0.0, 100.0) / 100.0;
            let length = clamp(n(v, "length"), 4.0, 80.0);
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            let warmth = clamp(n(v, "warmth"), 0.0, 100.0) / 100.0;
            // No streaks: the picture is returned as it is
            if strength <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, _) = (width_of(image), height_of(image));
            let sample_count = clamp((length / 4.0).round_ties_even(), 3.0, 18.0) as usize;
            let step = (length / sample_count as f64).max(1.0);
            let base = n(v, "rotation") * (std::f64::consts::PI / 180.0);
            let pi = std::f64::consts::PI;
            // Four streak directions: two main axes and two weaker diagonals
            let angles = [base, base + pi * 0.5, base + pi * 0.25, base + pi * 0.75];
            let weights = [1.0, 1.0, 0.68, 0.68];
            let norm = (1.0 - threshold).max(0.0001);
            // Direction vectors and falloffs do not depend on the pixel
            let dirs: Vec<(f64, f64)> = angles.iter().map(|a| (a.cos(), a.sin())).collect();
            let falloffs: Vec<f64> = (0..sample_count)
                .map(|k| 1.0 - (k as f64 + 1.0) / (sample_count as f64 + 1.0))
                .collect();
            // Brightness above the threshold of a (byte-rounded) bilinear sample, normalised
            let bright =
                |s: Px| ((0.2126 * s.r + 0.7152 * s.g + 0.0722 * s.b) / 255.0 - threshold).max(0.0) / norm;
            // Every pixel collects light from bright pixels along the four lines through it
            map_pixels(image, |src, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                let mut streak = 0.0;
                // Each direction
                for (d, (dir_x, dir_y)) in dirs.iter().enumerate() {
                    // Samples on both sides, weaker with distance
                    for i in 1..=sample_count {
                        let offset = i as f64 * step;
                        let a = bright(bilinear_sample(image, x + dir_x * offset, y + dir_y * offset));
                        let b = bright(bilinear_sample(image, x - dir_x * offset, y - dir_y * offset));
                        streak += (a * a + b * b) * falloffs[i - 1] * weights[d];
                    }
                }
                let star = strength * (streak / (sample_count as f64 * 3.6));
                px(
                    screen(src.r / 255.0, star * (0.9 + warmth * 0.18)) * 255.0,
                    screen(src.g / 255.0, star * (0.74 + warmth * 0.08)) * 255.0,
                    screen(src.b / 255.0, star * (0.52 - warmth * 0.16)) * 255.0,
                    src.a,
                )
            })
        },
    )
}
