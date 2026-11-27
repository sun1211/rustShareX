//! Filter batch 3, part D: MeanRemoval, MedianFilter, Miniature, MotionBlur, NebulaStarfield, NeonEdgeGlow, NightVision, OilPaint,
//! OilSlickInterference.
//!
//! Original: `ImageEffects/Filters/{MeanRemoval, MedianFilter, Miniature, MotionBlur, NebulaStarfield, NeonEdgeGlow, NightVision,
//! OilPaint, OilSlickInterference}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/pixel-filters-i.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        mean_removal(),
        median_filter(),
        miniature(),
        motion_blur(),
        nebula_starfield(),
        neon_edge_glow(),
        night_vision(),
        oil_paint(),
        oil_slick_interference(),
    ]
}

/// Luminance of the pixel at (x, y) on the 0..1 scale.
fn lum01_at(image: &RgbaImage, x: usize, y: usize) -> f64 {
    let c = pixel_at(image, y * width_of(image) + x);
    luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
}

/// The coordinate clamped into `0..size`.
fn edge(value: i64, size: usize) -> usize {
    value.clamp(0, size as i64 - 1) as usize
}

fn mean_removal() -> Arc<dyn ImageEffect> {
    fx(
        "mean_removal",
        "Mean removal",
        "sigma",
        "Removes the mean value from colors.",
        Vec::new(),
        // A sharpening kernel: the centre weighs 9, the eight neighbours -1 (the weights sum to 1)
        |image, _, _| {
            convolve3x3(
                image,
                &[-1.0, -1.0, -1.0, -1.0, 9.0, -1.0, -1.0, -1.0, -1.0],
                1.0,
                0.0,
                false,
            )
        },
    )
}

fn median_filter() -> Arc<dyn ImageEffect> {
    fx(
        "median_filter",
        "Median filter",
        "filter",
        "Applies a median filter to reduce noise while preserving edges.",
        vec![islider("radius", "Radius", 1.0, 5.0, 1.0)],
        |image, v, _| {
            let radius = clamp(n(v, "radius"), 1.0, 5.0) as i64;
            let (w, h) = (width_of(image), height_of(image));
            generate_image(w, h, |x, y| {
                let mut values: [Vec<u8>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
                // Collect the window with clamped coordinates
                for ky in -radius..=radius {
                    let sy = edge(y as i64 + ky, h);
                    // Columns of the window row
                    for kx in -radius..=radius {
                        let c = pixel_at(image, sy * w + edge(x as i64 + kx, w));
                        // Store the four channels of this window pixel
                        for (list, value) in values.iter_mut().zip([c.r, c.g, c.b, c.a]) {
                            list.push(value as u8);
                        }
                    }
                }
                // Sort each channel and take the middle (count >> 1)
                let mut middle = [0.0; 4];
                // Sort each channel's list and take its middle
                for (slot, list) in middle.iter_mut().zip(values.iter_mut()) {
                    list.sort_unstable();
                    *slot = f64::from(list.get(list.len() >> 1).copied().unwrap_or(0));
                }
                px(middle[0], middle[1], middle[2], middle[3])
            })
        },
    )
}

fn miniature() -> Arc<dyn ImageEffect> {
    fx(
        "miniature",
        "Miniature",
        "box",
        "Creates a toy miniature look by blurring top and bottom with boosted saturation.",
        vec![
            islider("blur_radius", "Blur radius", 2.0, 40.0, 15.0),
            fslider("focus_position", "Focus position %", 10.0, 90.0, 50.0),
            fslider("focus_band", "Focus band %", 5.0, 50.0, 20.0),
            fslider("saturation", "Saturation boost", 0.0, 50.0, 20.0),
        ],
        |image, v, _| {
            let radius = n(v, "blur_radius").max(1.0);
            let (w, h) = (width_of(image), height_of(image));
            let blurred = blur_image(image, radius, radius)?;
            let focus_y = (h as f64 * n(v, "focus_position")) / 100.0;
            let band_half = (h as f64 * n(v, "focus_band")) / 200.0;
            let top_edge = focus_y - band_half;
            let bottom_edge = focus_y + band_half;
            let sat_boost = 1.0 + n(v, "saturation") / 100.0;
            generate_image(w, h, |x, y| {
                let yf = y as f64;
                // Above the band, below the band, or inside it
                let t = if yf < top_edge {
                    1.0 - clamp((top_edge - yf) / (top_edge + 1.0), 0.0, 1.0)
                } else if yf > bottom_edge {
                    1.0 - clamp((yf - bottom_edge) / (h as f64 - bottom_edge + 1.0), 0.0, 1.0)
                } else {
                    1.0
                };
                let sharp_weight = t * t * (3.0 - 2.0 * t);
                let (src, soft) = (pixel_at(image, y * w + x), pixel_at(&blurred, y * w + x));
                // Mix sharp and blurred (byte casts truncate), then boost the HSL saturation
                let mix = |a: f64, b: f64| (a * sharp_weight + b * (1.0 - sharp_weight)).trunc();
                let (hue, sat, light) =
                    rgb_to_hsl(mix(src.r, soft.r), mix(src.g, soft.g), mix(src.b, soft.b));
                hsl_to_rgb(hue, clamp(sat * sat_boost, 0.0, 100.0), light, src.a)
            })
        },
    )
}

fn motion_blur() -> Arc<dyn ImageEffect> {
    fx(
        "motion_blur",
        "Motion blur",
        "move_horizontal",
        "Applies a directional motion blur at a specified angle.",
        vec![
            islider("distance", "Distance", 1.0, 200.0, 12.0),
            fslider("angle", "Angle", 0.0, 360.0, 0.0),
        ],
        |image, v, _| {
            let distance = clamp(n(v, "distance"), 1.0, 200.0);
            // A distance of one does not blur
            if distance <= 1.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let radians = n(v, "angle") * (std::f64::consts::PI / 180.0);
            let (dx, dy) = (radians.cos(), radians.sin());
            // The window is centred (for even distances one sample more on the positive side)
            let start = -(((distance - 1.0) / 2.0).trunc() as i64);
            let end = (distance / 2.0).trunc() as i64;
            generate_image(w, h, |x, y| {
                let mut sums = [0.0; 4];
                let mut samples = 0.0;
                // Samples along the direction, rounded to whole pixels and clamped to the picture
                for i in start..=end {
                    let sx = edge((x as f64 + i as f64 * dx).round_ties_even() as i64, w);
                    let sy = edge((y as f64 + i as f64 * dy).round_ties_even() as i64, h);
                    let c = pixel_at(image, sy * w + sx);
                    // Add the four channels of this sample
                    for (sum, value) in sums.iter_mut().zip([c.r, c.g, c.b, c.a]) {
                        *sum += value;
                    }
                    samples += 1.0;
                }
                // Integer averages (the byte casts truncate)
                px(
                    (sums[0] / samples).trunc(),
                    (sums[1] / samples).trunc(),
                    (sums[2] / samples).trunc(),
                    (sums[3] / samples).trunc(),
                )
            })
        },
    )
}

const NEBULA_SEED: i64 = 1337;

fn nebula_starfield() -> Arc<dyn ImageEffect> {
    fx(
        "nebula_starfield",
        "Nebula starfield",
        "sparkles",
        "Generates a procedural nebula and starfield overlay.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 70.0),
            fslider("scale", "Scale", 0.0, 100.0, 80.0),
            fslider("hue_shift", "Hue shift", -180.0, 180.0, -15.0),
            fslider("star_density", "Star density", 0.0, 100.0, 55.0),
            fslider("star_size", "Star size", 0.0, 200.0, 10.0),
            fslider("twinkle", "Twinkle", 0.0, 100.0, 40.0),
            fslider("vignette_strength", "Vignette strength", 0.0, 100.0, 18.0),
        ],
        |image, v, _| {
            let intensity01 = clamp(n(v, "intensity"), 0.0, 100.0) / 100.0;
            // No overlay
            if intensity01 <= 0.0 {
                return Ok(image.clone());
            }
            let scale01 = clamp(n(v, "scale"), 0.0, 100.0) / 100.0;
            let hue_shift = clamp(n(v, "hue_shift"), -180.0, 180.0);
            let star_density01 = clamp(n(v, "star_density"), 0.0, 100.0) / 100.0;
            let star_size01 = clamp(n(v, "star_size"), 0.0, 200.0) / 200.0;
            let twinkle01 = clamp(n(v, "twinkle"), 0.0, 100.0) / 100.0;
            let vignette01 = clamp(n(v, "vignette_strength"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let (wf, hf) = (w as f64, h as f64);
            // The nebula centre is seeded; its colour comes from the hue shift
            let cx = hash01(NEBULA_SEED, 1, NEBULA_SEED ^ 31) * (wf - 1.0);
            let cy = hash01(NEBULA_SEED, 2, NEBULA_SEED ^ 47) * (hf - 1.0);
            let max_dist = ((wf - 1.0) * (wf - 1.0) + (hf - 1.0) * (hf - 1.0))
                .sqrt()
                .max(1.0);
            let [neb_r, neb_g, neb_b] = hsv_to_rgb((hue_shift + 180.0) * (1.0 / 360.0), 0.85, 1.0);
            // Bigger stars use a finer cell grid (a quirk of the original)
            let cell = clamp((10.0 - star_size01 * 6.0).round_ties_even(), 3.0, 16.0);
            let star_threshold = 1.0 - star_density01;
            let radius_base = 0.18 + 0.55 * star_size01;
            let radius_feather = 0.05 + 0.1 * star_size01;
            let freq = 0.25 + scale01 * 2.25;
            let phase = (NEBULA_SEED % 1000) as f64 * 0.013;
            map_pixels(image, |c, p| {
                let (xi, yi) = ((p % w) as i64, (p / w) as i64);
                let (x, y) = (xi as f64, yi as f64);
                let (nx, ny) = ((x - cx) / wf, (y - cy) / hf);
                let dist = (nx * nx + ny * ny).sqrt();
                // Nebula: three layered waves with a radial falloff around the centre
                let u = x / (wf - 1.0).max(1.0);
                let wv = y / (hf - 1.0).max(1.0);
                let wave_a = (u * freq * 8.0 + wv * freq * 5.0 + phase).sin();
                let wave_b = (u * freq * 13.0 - wv * freq * 9.0 + phase * 1.37).sin();
                let wave_c = ((u + wv) * freq * 7.0 + phase * 0.77).sin();
                let nebula_noise = (wave_a * 0.45 + wave_b * 0.35 + wave_c * 0.2) * 0.5 + 0.5;
                let falloff = (-(dist * dist) * (2.2 + scale01 * 3.2)).exp();
                let nebula_strength = intensity01 * (0.1 + 0.9 * nebula_noise) * falloff;
                // Stars: at most one per grid cell, with a smooth disc and a twinkling streak
                let cell_x = (x / cell).trunc() as i64;
                let cell_y = (y / cell).trunc() as i64;
                let mut star_mask = 0.0;
                // Cells below the density threshold have no star
                if hash01(cell_x, cell_y, NEBULA_SEED ^ 0x3a17) > star_threshold {
                    let star_cx = cell_x as f64 * cell + hash01(cell_x, cell_y, NEBULA_SEED ^ 0xbeef) * cell;
                    let star_cy = cell_y as f64 * cell + hash01(cell_x, cell_y, NEBULA_SEED ^ 0xcafe) * cell;
                    let (dx, dy) = (x - star_cx, y - star_cy);
                    let mut d01 = (dx * dx + dy * dy).sqrt() / (cell * 0.5);
                    let twinkle_seed = hash01(cell_x, cell_y, NEBULA_SEED ^ 0x51a7);
                    let twinkle_wave = 0.5
                        + 0.5
                            * (twinkle_seed * std::f64::consts::PI * 10.0
                                + phase
                                + cell_x as f64 * 0.91
                                + cell_y as f64 * 1.37)
                                .sin();
                    let twinkle_radius = lerp(1.0, 0.82 + twinkle_wave * 0.7, twinkle01);
                    let twinkle_intensity = lerp(1.0, 0.35 + twinkle_wave * 1.65, twinkle01);
                    d01 /= twinkle_radius.max(0.35);
                    let r = radius_base;
                    let feather = radius_feather * lerp(1.0, 1.35, twinkle01);
                    star_mask = 1.0 - smooth_step(r, r + feather, d01);
                    // Twinkle adds glint streaks along both axes
                    if twinkle01 > 0.001 {
                        let streak_scale = 0.08 + star_size01 * 0.2;
                        let axis_x = dx.abs() / (cell * streak_scale).max(0.0001);
                        let axis_y = dy.abs() / (cell * streak_scale).max(0.0001);
                        let streak_x = 1.0 - smooth_step(0.2, 1.45, axis_x);
                        let streak_y = 1.0 - smooth_step(0.2, 1.45, axis_y);
                        let halo = 1.0 - smooth_step(r * 0.7, r + (1.25 + star_size01), d01);
                        let glint = streak_x.max(streak_y) * halo;
                        star_mask = star_mask * twinkle_intensity
                            + glint * twinkle01 * (twinkle_intensity - 1.0).max(0.0) * 0.45;
                    }
                }
                let star_strength = intensity01 * star_mask * (0.25 + 0.75 * star_size01);
                let r_from_center = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt() / max_dist;
                let vign = clamp01(1.0 - vignette01 * r_from_center * r_from_center);
                // The overlay replaces part of the picture with the nebula colour
                let add = (nebula_strength + star_strength).min(1.0);
                let remaining = 1.0 - add;
                let channel = |src: f64, neb: f64| {
                    ((src / 255.0) * remaining + neb * nebula_strength + neb * star_strength) * vign * 255.0
                };
                px(channel(c.r, neb_r), channel(c.g, neb_g), channel(c.b, neb_b), c.a)
            })
        },
    )
}

/// Original: ToEdgeMask — zero below the threshold, then a smoothstep ramp up to 255.
fn to_edge_mask(magnitude: f64, threshold: f64) -> f64 {
    // Weak edges are ignored
    if magnitude <= threshold {
        return 0.0;
    }
    let t = clamp01((magnitude - threshold) / (255.0 - threshold).max(1.0));
    t * t * (3.0 - 2.0 * t)
}

fn neon_edge_glow() -> Arc<dyn ImageEffect> {
    fx(
        "neon_edge_glow",
        "Neon edge glow",
        "zap",
        "Detects edges and applies a neon glow effect.",
        vec![
            fslider("edge_strength", "Edge strength", 0.1, 6.0, 2.2),
            islider("threshold", "Threshold", 0.0, 255.0, 36.0),
            fslider("glow_radius", "Glow radius", 0.0, 40.0, 8.0),
            fslider("glow_intensity", "Glow intensity", 0.0, 250.0, 120.0),
            fslider("base_dim", "Base dim", 0.0, 100.0, 30.0),
            cparam("neon_color", "Neon color", [0, 240, 255, 255]),
        ],
        |image, v, _| {
            let edge_strength = clamp(n(v, "edge_strength"), 0.1, 6.0);
            let threshold = clamp(n(v, "threshold"), 0.0, 255.0);
            let glow_radius = clamp(n(v, "glow_radius"), 0.0, 40.0);
            let glow_intensity = clamp(n(v, "glow_intensity"), 0.0, 250.0) / 100.0;
            let base_dim = clamp(n(v, "base_dim"), 0.0, 100.0) / 100.0;
            let neon = col(v, "neon_color");
            let (w, h) = (width_of(image), height_of(image));
            // Integer luma (77, 150, 29 over 256) is what the edge detection works on
            let luma: Vec<i64> = (0..w * h)
                .map(|i| {
                    let c = pixel_at(image, i);
                    ((c.r as i64) * 77 + (c.g as i64) * 150 + (c.b as i64) * 29) >> 8
                })
                .collect();
            let luma_at = |x: i64, y: usize| luma.get(y * w + edge(x, w)).copied().unwrap_or(0);
            let neon_alpha = neon.a / 255.0;
            // Sobel on the luma gives the neon core
            let core = generate_image(w, h, |x, y| {
                let (row0, row2) = (edge(y as i64 - 1, h), edge(y as i64 + 1, h));
                let xi = x as i64;
                let (p00, p01, p02) = (luma_at(xi - 1, row0), luma_at(xi, row0), luma_at(xi + 1, row0));
                let (p10, p12) = (luma_at(xi - 1, y), luma_at(xi + 1, y));
                let (p20, p21, p22) = (luma_at(xi - 1, row2), luma_at(xi, row2), luma_at(xi + 1, row2));
                let gx = (-p00 + p02 + (-2 * p10 + 2 * p12) + (-p20 + p22)) as f64;
                let gy = (-p00 - 2 * p01 - p02 + (p20 + 2 * p21 + p22)) as f64;
                let mask = to_edge_mask((gx * gx + gy * gy).sqrt() * edge_strength, threshold) * neon_alpha;
                // Each channel is stored as a byte, like the clamped array of the original
                px(
                    clamp_to_byte(neon.r * mask),
                    clamp_to_byte(neon.g * mask),
                    clamp_to_byte(neon.b * mask),
                    clamp_to_byte(pixel_at(image, y * w + x).a * mask),
                )
            })?;
            let glow = blurred_clamp(&core, glow_radius)?;
            let base_factor = 1.0 - base_dim;
            let core_gain = 0.85 + 0.35 * glow_intensity.min(1.6);
            // Base picture (dimmed) plus the core and the blurred glow; alpha is kept
            map_pixels(image, |c, p| {
                let (k, g) = (pixel_at(&core, p), pixel_at(&glow, p));
                px(
                    c.r * base_factor + k.r * core_gain + g.r * glow_intensity,
                    c.g * base_factor + k.g * core_gain + g.g * glow_intensity,
                    c.b * base_factor + k.b * core_gain + g.b * glow_intensity,
                    c.a,
                )
            })
        },
    )
}

fn night_vision() -> Arc<dyn ImageEffect> {
    fx(
        "night_vision",
        "Night vision",
        "scan_eye",
        "Simulates a night vision green phosphor display effect.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 78.0),
            fslider("glow", "Glow", 0.0, 100.0, 42.0),
            fslider("noise", "Noise", 0.0, 100.0, 18.0),
            fslider("vignette", "Vignette", 0.0, 100.0, 45.0),
            fslider("scanlines", "Scanlines", 0.0, 100.0, 35.0),
        ],
        |image, v, _| {
            let intensity = clamp(n(v, "intensity"), 0.0, 100.0) / 100.0;
            let glow = clamp(n(v, "glow"), 0.0, 100.0) / 100.0;
            let noise = clamp(n(v, "noise"), 0.0, 100.0) / 100.0;
            let vignette = clamp(n(v, "vignette"), 0.0, 100.0) / 100.0;
            let scanlines = clamp(n(v, "scanlines"), 0.0, 100.0) / 100.0;
            // No effect
            if intensity <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let center_x = (w as f64 - 1.0) * 0.5;
            let center_y = (h as f64 - 1.0) * 0.5;
            let max_dist = (center_x * center_x + center_y * center_y).sqrt().max(1.0);
            generate_image(w, h, |x, y| {
                let lum = lum01_at(image, x, y);
                // The glow averages the pixel with its four neighbours
                let avg = (lum
                    + lum01_at(image, x.saturating_sub(1), y)
                    + lum01_at(image, (w - 1).min(x + 1), y)
                    + lum01_at(image, x, y.saturating_sub(1))
                    + lum01_at(image, x, (h - 1).min(y + 1)))
                    / 5.0;
                let phosphor =
                    (lerp(lum, avg, glow * 0.45) + lum.powf(0.82) * glow * 0.26) * (0.72 + intensity * 0.68);
                let (dx, dy) = (x as f64 - center_x, y as f64 - center_y);
                let dist = (dx * dx + dy * dy).sqrt() / max_dist;
                let vignette_mask = clamp01(1.0 - vignette * dist * dist) * (1.02 - dist * 0.08);
                let scan = 1.0 - scanlines * 0.16 * (0.5 + 0.5 * (y as f64 * std::f64::consts::PI).sin());
                let grain = (hash01(x as i64, y as i64, 1229) * 2.0 - 1.0) * noise * 0.12;
                px(
                    clamp01((phosphor * 0.12 + grain * 0.35) * vignette_mask * scan) * 255.0,
                    clamp01((phosphor * 1.08 + grain) * vignette_mask * scan) * 255.0,
                    clamp01((phosphor * 0.18 + grain * 0.28) * vignette_mask * scan) * 255.0,
                    pixel_at(image, y * w + x).a,
                )
            })
        },
    )
}

fn oil_paint() -> Arc<dyn ImageEffect> {
    fx(
        "oil_paint",
        "Oil paint",
        "paintbrush_vertical",
        "Simulates an oil painting by quantizing color intensity levels.",
        vec![
            islider("radius", "Radius", 1.0, 6.0, 3.0),
            islider("levels", "Levels", 8.0, 64.0, 24.0),
        ],
        |image, v, _| {
            let radius = clamp(n(v, "radius"), 1.0, 6.0) as i64;
            let levels = clamp(n(v, "levels"), 8.0, 64.0) as usize;
            let (w, h) = (width_of(image), height_of(image));
            generate_image(w, h, |x, y| {
                // Per intensity bucket: pixel count and the sums of the four channels
                let mut count = vec![0i64; levels];
                let mut sums = vec![[0i64; 4]; levels];
                // Fill the buckets from the window (clamped coordinates)
                for ky in -radius..=radius {
                    let sy = edge(y as i64 + ky, h);
                    // Columns of the window row
                    for kx in -radius..=radius {
                        let c = pixel_at(image, sy * w + edge(x as i64 + kx, w));
                        let (r, g, b, a) = (c.r as i64, c.g as i64, c.b as i64, c.a as i64);
                        // Integer division by 768 (3 * 256); the top bucket absorbs the rounding case
                        let bucket = ((((r + g + b) * levels as i64) / 768) as usize).min(levels - 1);
                        // Accumulate the count and the four channels in the bucket
                        if let (Some(n), Some(sum)) = (count.get_mut(bucket), sums.get_mut(bucket)) {
                            *n += 1;
                            *sum = [sum[0] + r, sum[1] + g, sum[2] + b, sum[3] + a];
                        }
                    }
                }
                let mut best = 0;
                // The first bucket with the highest count wins
                // The fullest bucket wins; the first one on ties
                for i in 1..levels {
                    // A strictly fuller bucket replaces the best one
                    if count.get(i).copied().unwrap_or(0) > count.get(best).copied().unwrap_or(0) {
                        best = i;
                    }
                }
                let best_count = count.get(best).copied().unwrap_or(0).max(1);
                let sum = sums.get(best).copied().unwrap_or([0; 4]);
                // Average of the winning bucket per channel (integer division truncates)
                px(
                    (sum[0] / best_count) as f64,
                    (sum[1] / best_count) as f64,
                    (sum[2] / best_count) as f64,
                    (sum[3] / best_count) as f64,
                )
            })
        },
    )
}

fn oil_slick_interference() -> Arc<dyn ImageEffect> {
    fx(
        "oil_slick_interference",
        "Oil slick interference",
        "rainbow",
        "Simulates iridescent oil slick interference patterns.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 58.0),
            fslider("scale", "Scale", 0.0, 100.0, 70.0),
            fslider("darkness", "Darkness", 0.0, 100.0, 45.0),
            fslider("gloss", "Gloss", 0.0, 100.0, 60.0),
            fslider("shift", "Shift", 0.0, 360.0, 0.0),
        ],
        |image, v, _| {
            let intensity = clamp(n(v, "intensity"), 0.0, 100.0) / 100.0;
            let inv_scale = 1.0 / (24.0 + (clamp(n(v, "scale"), 0.0, 100.0) / 100.0) * 180.0);
            let darkness = clamp(n(v, "darkness"), 0.0, 100.0) / 100.0;
            let gloss = clamp(n(v, "gloss"), 0.0, 100.0) / 100.0;
            let shift = clamp(n(v, "shift"), 0.0, 360.0) / 360.0;
            // No slick
            if intensity <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            generate_image(w, h, |x, y| {
                let c = pixel_at(image, y * w + x);
                let (sr, sg, sb) = (c.r / 255.0, c.g / 255.0, c.b / 255.0);
                let lum = 0.2126 * sr + 0.7152 * sg + 0.0722 * sb;
                // Edge strength from the luminance differences of the direct neighbours
                let edge_strength = clamp01(
                    ((lum01_at(image, (w - 1).min(x + 1), y) - lum01_at(image, x.saturating_sub(1), y))
                        .abs()
                        + (lum01_at(image, x, (h - 1).min(y + 1)) - lum01_at(image, x, y.saturating_sub(1)))
                            .abs())
                        * 1.2,
                );
                let (u, wv) = (x as f64 * inv_scale, y as f64 * inv_scale);
                let bands = ((u * 2.7 + wv * 1.6 + 0.7).sin() * 0.4
                    + (u * 4.4 - wv * 2.8 - 1.1).cos() * 0.34
                    + ((u + wv) * 3.6 + 1.9).sin() * 0.26)
                    * 0.5
                    + 0.5;
                let hue = shift + bands * 0.32 + u * 0.06 + wv * 0.03;
                let slick_mask =
                    clamp01(intensity * ((1.0 - lum) * 0.45 + edge_strength * 0.3 + bands * 0.25));
                let [ir, ig, ib] = hsv_to_rgb(hue, 0.84, 0.92 + gloss * 0.08);
                let gloss_mask = gloss * smooth_step(0.58, 0.96, bands);
                // Darkened picture, then the iridescent overlay screened on top
                let screened = |base: f64, over: f64| (1.0 - (1.0 - base) * (1.0 - clamp01(over))) * 255.0;
                px(
                    screened(sr * (1.0 - darkness * 0.58), ir * slick_mask + gloss_mask * 0.24),
                    screened(sg * (1.0 - darkness * 0.6), ig * slick_mask + gloss_mask * 0.2),
                    screened(sb * (1.0 - darkness * 0.66), ib * slick_mask + gloss_mask * 0.28),
                    c.a,
                )
            })
        },
    )
}
