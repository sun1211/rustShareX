//! Filter batch 4, part B: RGBSplit, RadialRainbow, RainyWindow, RemoveBackground, RisoPrint, RopeBorder, RustCorrosion, Sharpen, Slice,
//! SmokeOverlay, Smooth, SnowfallDepthFog, SobelEdge.
//!
//! Original: `ImageEffects/Filters/{RGBSplit, RadialRainbow, RainyWindow, RemoveBackground, RisoPrint, RopeBorder, RustCorrosion, Sharpen,
//! Slice, SmokeOverlay, Smooth, SnowfallDepthFog, SobelEdge}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/pixel-filters-k.ts`.
//!
//! Deviation (RemoveBackground): the original, like the `$TS` port, is a classical colour-clustering and flood-fill method with no
//! machine-learning model, so it is ported in full; there is no ML runtime to wait for.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use std::sync::Arc;
use sx_raster::{Image, RgbaImage, Sampling, Surface};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        rgb_split(),
        radial_rainbow(),
        rainy_window(),
        remove_background(),
        riso_print(),
        rope_border(),
        rust_corrosion(),
        sharpen(),
        slice(),
        smoke_overlay(),
        smooth(),
        snowfall_depth_fog(),
        sobel_edge(),
    ]
}

/// Luminance of the pixel at (x, y) in 0..1.
fn lum01_at(image: &RgbaImage, x: usize, y: usize) -> f64 {
    let c = pixel_at(image, y * width_of(image) + x);
    luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
}

/// The edge strength of the pixel at (x, y): luminance differences to the right/left and below/above neighbours.
fn edge_at(image: &RgbaImage, x: usize, y: usize) -> f64 {
    let (w, h) = (width_of(image), height_of(image));
    clamp01(
        ((lum01_at(image, (w - 1).min(x + 1), y) - lum01_at(image, x.saturating_sub(1), y)).abs()
            + (lum01_at(image, x, (h - 1).min(y + 1)) - lum01_at(image, x, y.saturating_sub(1))).abs())
            * 1.1,
    )
}

fn rgb_split() -> Arc<dyn ImageEffect> {
    fx(
        "rgb_split",
        "RGB split",
        "split",
        "Splits and offsets the red, green, and blue color channels.",
        vec![
            islider("offset_red_x", "Offset red X", -100.0, 100.0, -5.0),
            islider("offset_red_y", "Offset red Y", -100.0, 100.0, 0.0),
            islider("offset_green_x", "Offset green X", -100.0, 100.0, 0.0),
            islider("offset_green_y", "Offset green Y", -100.0, 100.0, 0.0),
            islider("offset_blue_x", "Offset blue X", -100.0, 100.0, 5.0),
            islider("offset_blue_y", "Offset blue Y", -100.0, 100.0, 0.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            let offsets = |kx: &str, ky: &str| (n(v, kx) as i64, n(v, ky) as i64);
            let (red, green, blue) = (
                offsets("offset_red_x", "offset_red_y"),
                offsets("offset_green_x", "offset_green_y"),
                offsets("offset_blue_x", "offset_blue_y"),
            );
            // Source pixel of a channel for the destination pixel (clamped to the picture)
            let source =
                |x: usize, y: usize, (dx, dy): (i64, i64)| pixel_clamped(image, x as i64 - dx, y as i64 - dy);
            // Every pixel reads each channel from its own offset; the colour is premultiplied by that pixel's alpha (integer math)
            generate_image(w, h, |x, y| {
                let (r, g, b) = (source(x, y, red), source(x, y, green), source(x, y, blue));
                px(
                    (r.r * r.a / 255.0).trunc(),
                    (g.g * g.a / 255.0).trunc(),
                    (b.b * b.a / 255.0).trunc(),
                    ((r.a + g.a + b.a) / 3.0).trunc(),
                )
            })
        },
    )
}

fn radial_rainbow() -> Arc<dyn ImageEffect> {
    fx(
        "radial_rainbow",
        "Radial rainbow",
        "rainbow",
        "Applies a rainbow hue shift based on angle from center.",
        vec![
            fslider("strength", "Strength", 0.0, 100.0, 50.0),
            islider("rotations", "Rotations", 1.0, 5.0, 1.0),
        ],
        |image, v, _| {
            let strength = clamp(n(v, "strength") / 100.0, 0.0, 1.0);
            // No shift
            if strength <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
            let rotations = n(v, "rotations").max(1.0);
            // Every pixel shifts its hue by its angle around the centre
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                let angle = (y - cy).atan2(x - cx);
                let hue_shift =
                    ((angle + std::f64::consts::PI) / (2.0 * std::f64::consts::PI)) * 360.0 * rotations;
                let (hue0, sat, light) = rgb_to_hsl(c.r, c.g, c.b);
                let mut hue = (hue0 + hue_shift * strength) % 360.0;
                // C# remainder can be negative: wrap into 0..360
                if hue < 0.0 {
                    hue += 360.0;
                }
                hsl_to_rgb(hue, sat, light, c.a)
            })
        },
    )
}

const RAIN_SEED: i64 = 8723;

fn rainy_window() -> Arc<dyn ImageEffect> {
    fx(
        "rainy_window",
        "Rainy window",
        "cloud_rain",
        "Simulates looking through a rain-streaked window with distortion and mist.",
        vec![
            fslider("distortion", "Distortion", 0.0, 30.0, 8.0),
            fslider("streak_density", "Streak density", 0.0, 100.0, 45.0),
            fslider("mist_amount", "Mist amount", 0.0, 100.0, 25.0),
            fslider("droplet_amount", "Droplet amount", 0.0, 100.0, 35.0),
        ],
        |image, v, _| {
            let distortion = clamp(n(v, "distortion"), 0.0, 30.0);
            let streak_density = clamp(n(v, "streak_density"), 0.0, 100.0) / 100.0;
            let mist = clamp(n(v, "mist_amount"), 0.0, 100.0) / 100.0;
            let droplets = clamp(n(v, "droplet_amount"), 0.0, 100.0) / 100.0;
            // Nothing to apply
            if distortion <= 0.0 && streak_density <= 0.0 && mist <= 0.0 && droplets <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let cell_size = (30.0 - droplets * 22.0).max(8.0);
            generate_image(w, h, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let y_wave = yf * 0.09;
                // Vertical wobble per 8 px column
                let column_phase = hash01((x / 8) as i64, 3, RAIN_SEED) * std::f64::consts::PI * 2.0;
                let wave_a = (yf * 0.075 + column_phase).sin();
                let wave_b = (xf * 0.022 + yf * 0.15 + column_phase * 0.5).sin();
                let sx = xf + distortion * (0.38 * wave_a + 0.18 * wave_b);
                let sy = yf + distortion * 0.08 * (xf * 0.08 + column_phase * 1.3).sin();
                let mut base = bilinear_sample(image, sx, sy);
                // Mist: blend with the average of four samples around the warped position (integer averages)
                if mist > 0.0 {
                    let b0 = bilinear_sample(image, sx - 1.25, sy);
                    let b1 = bilinear_sample(image, sx + 1.25, sy);
                    let b2 = bilinear_sample(image, sx, sy - 1.25);
                    let b3 = bilinear_sample(image, sx, sy + 1.25);
                    let average = px(
                        ((b0.r + b1.r + b2.r + b3.r) / 4.0).trunc(),
                        ((b0.g + b1.g + b2.g + b3.g) / 4.0).trunc(),
                        ((b0.b + b1.b + b2.b + b3.b) / 4.0).trunc(),
                        ((b0.a + b1.a + b2.a + b3.a) / 4.0).trunc(),
                    );
                    base = blend_pixels(base, average, mist * 0.45);
                }
                // Streaks: only some 6 px columns carry a running streak
                let column_noise = hash01((x / 6) as i64, 11, RAIN_SEED);
                let mut streak = 0.0;
                // Only some columns carry a running streak
                if column_noise > 1.0 - 0.72 * streak_density {
                    streak = (y_wave + column_noise * 18.0).sin().max(0.0).powf(3.0) * streak_density;
                }
                // Droplets: a jittered disc per cell, for the cells above the threshold
                let mut droplet_mask = 0.0;
                let cell_x = (xf / cell_size).trunc() as i64;
                let cell_y = (yf / cell_size).trunc() as i64;
                // Only cells with a high enough noise value hold a droplet
                if hash01(cell_x, cell_y, RAIN_SEED ^ 0x2a31) > 0.93 - 0.55 * droplets {
                    let cx = (cell_x as f64 + hash01(cell_x, cell_y, RAIN_SEED ^ 193)) * cell_size;
                    let cy = (cell_y as f64 + hash01(cell_x, cell_y, RAIN_SEED ^ 431)) * cell_size;
                    let radius = cell_size * (0.12 + 0.24 * hash01(cell_x, cell_y, RAIN_SEED ^ 997));
                    droplet_mask = 1.0
                        - smooth_step(
                            0.2,
                            1.0,
                            ((xf - cx) * (xf - cx) + (yf - cy) * (yf - cy)).sqrt() / radius.max(0.001),
                        );
                }
                let lum = luminance(base) / 255.0;
                // Dark areas fog more than bright ones
                let fogged = blend_pixels(
                    base,
                    px(186.0, 196.0, 206.0, base.a),
                    mist * (0.2 + (1.0 - lum) * 0.8),
                );
                let wet_shade = 1.0 - (0.08 * mist + 0.06 * streak);
                let highlight = droplet_mask * 0.5 + streak * 0.2;
                px(
                    fogged.r * wet_shade + highlight * 88.0,
                    fogged.g * wet_shade + highlight * 96.0,
                    fogged.b * wet_shade + highlight * 116.0,
                    fogged.a,
                )
            })
        },
    )
}

const TRANSPARENT_ALPHA_THRESHOLD: f64 = 20.0;
const MAX_PROCESS_DIMENSION: f64 = 256.0;

/// The four colour features the background model works with.
#[derive(Clone, Copy)]
struct Feature {
    luma: f64,
    blue_difference: f64,
    red_difference: f64,
    saturation: f64,
}

/// Original: PixelFeature.FromColor.
fn feature_of(r8: f64, g8: f64, b8: f64) -> Feature {
    // Channels on the 0..1 scale
    let (r, g, b) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    Feature {
        luma,
        blue_difference: (b - luma) * 1.15,
        red_difference: (r - luma) * 1.15,
        saturation: r.max(g).max(b) - r.min(g).min(b),
    }
}

/// Original: PixelFeature.DistanceSquared — weighted squared distance.
fn feature_distance_squared(left: Feature, right: Feature) -> f64 {
    // Per-feature differences
    let luma = left.luma - right.luma;
    let blue = left.blue_difference - right.blue_difference;
    let red = left.red_difference - right.red_difference;
    let saturation = left.saturation - right.saturation;
    luma * luma * 0.52 + blue * blue * 0.94 + red * red * 0.94 + saturation * saturation * 0.35
}

/// Original: FindNearestDistance — distance to the closest of the first `count` prototypes (1 when there are none).
fn nearest_distance(feature: Feature, prototypes: &[Feature], count: usize) -> f64 {
    // No prototypes: a default distance
    if count == 0 {
        return 1.0;
    }
    let mut nearest = f64::MAX;
    // Scan the prototypes
    for prototype in prototypes.iter().take(count) {
        nearest = nearest.min(feature_distance_squared(feature, *prototype));
    }
    nearest.sqrt()
}

/// Original: FindNearestIndex.
fn nearest_index(feature: Feature, prototypes: &[Feature]) -> usize {
    let (mut best, mut best_distance) = (0, f64::MAX);
    // Scan the prototypes, the first one wins ties
    for (i, prototype) in prototypes.iter().enumerate() {
        let d = feature_distance_squared(feature, *prototype);
        // Strictly closer
        if d < best_distance {
            best_distance = d;
            best = i;
        }
    }
    best
}

/// Original: BuildPrototypes — farthest-point seeding followed by five k-means iterations.
fn build_prototypes(samples: &[Feature], max_count: usize) -> Vec<Feature> {
    // Nothing to cluster
    let Some(&first) = samples.first() else {
        return Vec::new();
    };
    // A count of zero asks for no prototypes
    if max_count == 0 {
        return Vec::new();
    }
    let count = max_count.min(samples.len());
    let mut prototypes = vec![first];
    // Seeding: each new prototype is the sample farthest from the existing ones
    for i in 1..count {
        let (mut farthest_index, mut farthest_distance) = (0, -1.0);
        // Scan all samples
        for (s, sample) in samples.iter().enumerate() {
            let d = nearest_distance(*sample, &prototypes, i);
            // Strictly farther
            if d > farthest_distance {
                farthest_distance = d;
                farthest_index = s;
            }
        }
        prototypes.push(samples.get(farthest_index).copied().unwrap_or(first));
    }
    // Five refinement rounds: assign every sample to its nearest prototype and move the prototypes to the means
    for _ in 0..5 {
        // (luma, blue, red, saturation, count) per prototype
        let mut sums = vec![(0.0, 0.0, 0.0, 0.0, 0usize); count];
        // Accumulate
        for sample in samples {
            // The sum of the nearest prototype always exists
            if let Some(sum) = sums.get_mut(nearest_index(*sample, &prototypes)) {
                sum.0 += sample.luma;
                sum.1 += sample.blue_difference;
                sum.2 += sample.red_difference;
                sum.3 += sample.saturation;
                sum.4 += 1;
            }
        }
        // Move (an empty cluster is re-seeded from the samples)
        for (p, sum) in sums.iter().enumerate() {
            // Empty clusters keep their previous prototype.
            let moved = if sum.4 == 0 {
                samples.get(p * samples.len() / count).copied().unwrap_or(first)
            } else {
                let k = sum.4 as f64;
                Feature {
                    luma: sum.0 / k,
                    blue_difference: sum.1 / k,
                    red_difference: sum.2 / k,
                    saturation: sum.3 / k,
                }
            };
            // The slot of a prototype always exists
            if let Some(slot) = prototypes.get_mut(p) {
                *slot = moved;
            }
        }
    }
    prototypes
}

/// Original: DetermineAffinityScale.
fn affinity_scale(samples: &[Feature], prototypes: &[Feature], fallback: f64) -> f64 {
    // No data: the fallback
    if samples.is_empty() || prototypes.is_empty() {
        return fallback;
    }
    let sum: f64 = samples
        .iter()
        .map(|s| nearest_distance(*s, prototypes, prototypes.len()))
        .sum();
    fallback.max((sum / samples.len() as f64) * 2.8 + fallback * 0.4)
}

/// Original: SelectForegroundSamples — the centre candidates that are far from the background prototypes.
fn select_foreground_samples(candidates: &[Feature], background: &[Feature]) -> Vec<Feature> {
    // Without a model there is nothing to filter
    if candidates.is_empty() || background.is_empty() {
        return candidates.to_vec();
    }
    let distances: Vec<f64> = candidates
        .iter()
        .map(|c| nearest_distance(*c, background, background.len()))
        .collect();
    let sum: f64 = distances.iter().sum();
    let max = distances.iter().fold(0.0, |a: f64, b| a.max(*b));
    let average = sum / candidates.len().max(1) as f64;
    let by_cutoff = |cutoff: f64| -> Vec<Feature> {
        candidates
            .iter()
            .zip(&distances)
            .filter(|(_, d)| **d >= cutoff)
            .map(|(c, _)| *c)
            .collect()
    };
    let selected = by_cutoff(average + (max - average) * 0.18);
    // Enough far samples: done; otherwise relax the cutoff to the average
    if selected.len() >= 16.max(candidates.len() / 8) {
        return selected;
    }
    let relaxed = by_cutoff(average);
    // Even the relaxed set may be too small: then every candidate counts
    if relaxed.len() >= 8 {
        relaxed
    } else {
        candidates.to_vec()
    }
}

/// Original: ComputeEdgeMagnitude — Sobel on the luma, normalized (clamped coordinates).
fn edge_magnitudes(luma: &[f64], width: usize, height: usize) -> Vec<f64> {
    let at = |x: i64, y: i64| {
        let (cx, cy) = (
            x.clamp(0, width as i64 - 1) as usize,
            y.clamp(0, height as i64 - 1) as usize,
        );
        luma.get(cy * width + cx).copied().unwrap_or(0.0)
    };
    let mut edges = vec![0.0; luma.len()];
    // Every pixel
    for y in 0..height as i64 {
        // Every column
        for x in 0..width as i64 {
            let gx = -at(x - 1, y - 1)
                + at(x + 1, y - 1)
                + (-2.0 * at(x - 1, y) + 2.0 * at(x + 1, y))
                + (-at(x - 1, y + 1) + at(x + 1, y + 1));
            let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)
                + (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1));
            // The slot of the pixel always exists
            if let Some(slot) = edges.get_mut(y as usize * width + x as usize) {
                *slot = clamp((gx * gx + gy * gy).sqrt() / 1.35, 0.0, 1.0);
            }
        }
    }
    edges
}

/// Original: GetCenterWeight — 1 in the middle of the picture, falling to 0 at the border.
fn center_weight(x: usize, y: usize, width: usize, height: usize) -> f64 {
    let dx = (x as f64 - (width as f64 - 1.0) * 0.5) / (width as f64 * 0.5).max(1.0);
    let dy = (y as f64 - (height as f64 - 1.0) * 0.5) / (height as f64 * 0.5).max(1.0);
    1.0 - smooth_step(0.22, 1.0, (dx * dx + dy * dy).sqrt())
}

/// The per-pixel model of the flood: alpha, background likelihood, edge strength and removal penalty.
struct FloodInput<'a> {
    alpha: &'a [f64],
    likelihood: &'a [f64],
    edges: &'a [f64],
    penalty: &'a [f64],
}

/// Original: FloodBackground — breadth-first flood from the border pixels that look like background; a neighbour joins when its
/// penalty is below a threshold that depends on its edge strength and background likelihood. Returns the visited flags.
fn flood_background(input: &FloodInput, width: usize, height: usize, sensitivity: f64) -> Vec<bool> {
    let at = |plane: &[f64], i: usize| plane.get(i).copied().unwrap_or(0.0);
    let mut visited = vec![false; input.penalty.len()];
    let mut queue: Vec<usize> = Vec::new();
    let base_threshold = 0.19 + sensitivity * 0.28;
    let seed_threshold = base_threshold + 0.04;
    let certainty_boost = 0.04 + sensitivity * 0.06;
    // Seeds: transparent, low penalty or very background-like border pixels
    let mut try_seed = |index: usize, visited: &mut Vec<bool>| {
        // Already queued
        if visited.get(index).copied().unwrap_or(true) {
            return;
        }
        // A background-like border pixel starts the flood
        if at(input.alpha, index) <= TRANSPARENT_ALPHA_THRESHOLD
            || at(input.penalty, index) <= seed_threshold
            || at(input.likelihood, index) >= 0.82
        {
            // The flag of the pixel always exists
            if let Some(flag) = visited.get_mut(index) {
                *flag = true;
            }
            queue.push(index);
        }
    };
    // Top and bottom rows
    for x in 0..width {
        try_seed(x, &mut visited);
        try_seed((height - 1) * width + x, &mut visited);
    }
    // Then the first and last pixel of the interior rows
    for y in 1..height.saturating_sub(1) {
        try_seed(y * width, &mut visited);
        try_seed(y * width + (width - 1), &mut visited);
    }
    let mut head = 0;
    // Breadth-first growth over the eight neighbours
    while let Some(&index) = queue.get(head) {
        head += 1;
        let (x, y) = ((index % width) as i64, (index / width) as i64);
        // The eight neighbours
        for oy in -1..=1i64 {
            // Columns of the neighbourhood
            for ox in -1..=1i64 {
                let (nx, ny) = (x + ox, y + oy);
                // Itself or outside the picture
                if (ox == 0 && oy == 0) || nx < 0 || nx >= width as i64 || ny < 0 || ny >= height as i64 {
                    continue;
                }
                let neighbour = ny as usize * width + nx as usize;
                // Already visited
                if visited.get(neighbour).copied().unwrap_or(true) {
                    continue;
                }
                // Transparent pixels always join; others when their penalty is low enough
                if at(input.alpha, neighbour) <= TRANSPARENT_ALPHA_THRESHOLD
                    || at(input.penalty, neighbour)
                        <= base_threshold
                            + (1.0 - at(input.edges, neighbour)) * 0.05
                            + at(input.likelihood, neighbour) * certainty_boost
                {
                    // The flag of the neighbour always exists
                    if let Some(flag) = visited.get_mut(neighbour) {
                        *flag = true;
                    }
                    queue.push(neighbour);
                }
            }
        }
    }
    visited
}

/// Resizes with Catmull-Rom through the raster engine.
fn resize_image(image: &RgbaImage, width: usize, height: usize) -> Result<RgbaImage, EffectError> {
    // Same size
    if width_of(image) == width && height_of(image) == height {
        return Ok(image.clone());
    }
    let source = Image::from_rgba(image)?;
    let mut surface = Surface::new(width as u32, height as u32)?;
    // A cubic resample of the whole picture onto the new size
    surface.draw_image_rect(
        &source,
        rect(0.0, 0.0, width_of(image) as f64, height_of(image) as f64),
        rect(0.0, 0.0, width as f64, height as f64),
        Sampling::CatmullRom,
        None,
    )?;
    Ok(surface.read_rgba()?)
}

fn remove_background() -> Arc<dyn ImageEffect> {
    fx(
        "remove_background",
        "Remove background",
        "scissors",
        "Removes border-connected background colors and turns them transparent.",
        vec![
            fslider("sensitivity", "Sensitivity (%)", 0.0, 100.0, 60.0),
            fslider("center_protection", "Center protection (%)", 0.0, 100.0, 65.0),
            fslider("edge_feather", "Edge feather (px)", 0.0, 24.0, 4.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let sensitivity = clamp(n(v, "sensitivity"), 0.0, 100.0) / 100.0;
            let center_protection = clamp(n(v, "center_protection"), 0.0, 100.0) / 100.0;
            let feather_radius = clamp(n(v, "edge_feather"), 0.0, 24.0);
            // A picture without any visible pixel has nothing to remove
            if !image
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| f64::from(p[3]) > TRANSPARENT_ALPHA_THRESHOLD)
            {
                // Already has transparency, so there is no background to remove.
                return Ok(image.clone());
            }
            // The analysis runs on a version scaled down to at most 256 px
            let process_scale = (MAX_PROCESS_DIMENSION / w.max(h) as f64).min(1.0);
            let pw = ((w as f64 * process_scale).round_ties_even() as usize).max(1);
            let ph = ((h as f64 * process_scale).round_ties_even() as usize).max(1);
            // Only downscale when the picture exceeds the processing size.
            let working = if process_scale < 0.999 {
                resize_image(image, pw, ph)?
            } else {
                image.clone()
            };
            let count = pw * ph;
            let mut features = Vec::with_capacity(count);
            let mut luma = vec![0.0; count];
            let mut alpha = vec![0.0; count];
            let (mut border_samples, mut center_candidates) = (Vec::new(), Vec::new());
            let border_band = clamp((pw.min(ph) as f64 * 0.08).round_ties_even(), 1.0, 24.0) as usize;
            let inset_x = clamp(
                (pw as f64 * 0.22).round_ties_even(),
                border_band as f64,
                border_band.max(pw / 2) as f64,
            ) as usize;
            let inset_y = clamp(
                (ph as f64 * 0.18).round_ties_even(),
                border_band as f64,
                border_band.max(ph / 2) as f64,
            ) as usize;
            let (center_left, center_top) = (inset_x, inset_y);
            let center_right = center_left.max(pw.saturating_sub(inset_x + 1));
            let center_bottom = center_top.max(ph.saturating_sub(inset_y + 1));
            // 1. Features of every pixel; border pixels feed the background model, central ones the foreground model
            for index in 0..count {
                let (x, y) = (index % pw, index / pw);
                let c = pixel_at(&working, index);
                let feature = feature_of(c.r, c.g, c.b);
                features.push(feature);
                // The slots of a pixel always exist
                if let (Some(a), Some(l)) = (alpha.get_mut(index), luma.get_mut(index)) {
                    *a = c.a;
                    *l = feature.luma;
                }
                // Transparent pixels carry no colour information
                if c.a <= TRANSPARENT_ALPHA_THRESHOLD {
                    continue;
                }
                // The border band feeds the background model
                if y < border_band || y + border_band >= ph || x < border_band || x + border_band >= pw {
                    border_samples.push(feature);
                }
                // The central window feeds the foreground model
                if y >= center_top && y <= center_bottom && x >= center_left && x <= center_right {
                    center_candidates.push(feature);
                }
            }
            // Too few border samples to model a background
            if border_samples.len() < 12 {
                return Ok(image.clone());
            }
            let background_prototypes = build_prototypes(&border_samples, 4);
            let foreground_samples = select_foreground_samples(&center_candidates, &background_prototypes);
            let foreground_prototypes = build_prototypes(&foreground_samples, 3);
            let background_scale = affinity_scale(&border_samples, &background_prototypes, 0.045);
            // Without foreground prototypes fall back to a fixed affinity scale.
            let foreground_scale = if foreground_prototypes.is_empty() {
                0.08
            } else {
                affinity_scale(&foreground_samples, &foreground_prototypes, 0.055)
            };
            let edges = edge_magnitudes(&luma, pw, ph);
            let mut likelihood = vec![0.0; count];
            let mut penalty = vec![0.0; count];
            // 2. Background likelihood and a removal penalty per pixel
            for (index, feature) in features.iter().enumerate() {
                let (x, y) = (index % pw, index / pw);
                let a = alpha.get(index).copied().unwrap_or(0.0);
                // Transparent pixels are certainly background
                if a <= TRANSPARENT_ALPHA_THRESHOLD {
                    // The slots of a pixel always exist
                    if let Some(l) = likelihood.get_mut(index) {
                        *l = 1.0;
                    }
                    continue;
                }
                let background_distance =
                    nearest_distance(*feature, &background_prototypes, background_prototypes.len());
                // With no foreground prototype, assume it is slightly farther than the background.
                let foreground_distance = if foreground_prototypes.is_empty() {
                    background_distance + 0.16
                } else {
                    nearest_distance(*feature, &foreground_prototypes, foreground_prototypes.len())
                };
                let background_affinity = (-background_distance / background_scale).exp();
                // With no foreground prototype, use a low constant affinity.
                let foreground_affinity = if foreground_prototypes.is_empty() {
                    0.16
                } else {
                    (-foreground_distance / foreground_scale).exp()
                };
                let likely = background_affinity / (background_affinity + foreground_affinity + 0.0001);
                let alpha_lift = 1.0 - a / 255.0;
                let edge = edges.get(index).copied().unwrap_or(0.0);
                // The slots of a pixel always exist
                if let (Some(l), Some(p)) = (likelihood.get_mut(index), penalty.get_mut(index)) {
                    *l = likely;
                    *p = ((1.0 - likely) * 0.72
                        + edge * 0.18
                        + center_weight(x, y, pw, ph) * center_protection * 0.22
                        - alpha_lift * 0.12)
                        .max(0.0);
                }
            }
            // 3. Flood the background from the border and turn it into a mask (0 = background)
            let input = FloodInput {
                alpha: &alpha,
                likelihood: &likelihood,
                edges: &edges,
                penalty: &penalty,
            };
            let background = flood_background(&input, pw, ph, sensitivity);
            let small_mask = map_pixels(&empty_image(pw, ph)?, |_, p| {
                // Flooded background pixels are masked out, the rest is kept.
                let keep = if background.get(p).copied().unwrap_or(false) {
                    0.0
                } else {
                    255.0
                };
                px(keep, keep, keep, keep)
            })?;
            // 4. Scale the mask back up and feather it (transparent outside)
            let scaled_mask = resize_image(&small_mask, w, h)?;
            // A negligible feather radius means no blur is needed.
            let final_mask = if feather_radius > 0.05 {
                transparent_blur(&scaled_mask, feather_radius)?
            } else {
                scaled_mask
            };
            // 5. Colours stay, alpha is multiplied by the mask
            map_pixels(image, |c, p| {
                px(
                    c.r,
                    c.g,
                    c.b,
                    clamp_to_byte(c.a * (pixel_at(&final_mask, p).a / 255.0)),
                )
            })
        },
    )
}

/// Original: ComputeDotMask — a halftone dot per cell whose radius follows the ink coverage, with noisy radius and edge.
fn dot_mask(x: i64, y: i64, cell: f64, coverage: f64, ink_noise: f64, seed: i64, ink_noise_seed: i64) -> f64 {
    // Centre of the cell that contains the pixel
    let cx = (x as f64 / cell).trunc() * cell + (cell / 2.0).trunc();
    let cy = (y as f64 / cell).trunc() * cell + (cell / 2.0).trunc();
    let dist = ((x as f64 - cx) * (x as f64 - cx) + (y as f64 - cy) * (y as f64 - cy)).sqrt();
    let jitter = (hash01(x, y, seed ^ ink_noise_seed) * 2.0 - 1.0) * ink_noise;
    let radius = cell * 0.45 * coverage.max(0.0).sqrt() * (1.0 + 0.25 * jitter);
    1.0 - smooth_step(radius, radius + (1.0 + 0.8 * ink_noise), dist)
}

fn riso_print() -> Arc<dyn ImageEffect> {
    fx(
        "riso_print",
        "Riso print",
        "printer",
        "Simulates a risograph print with halftone dots and ink colors.",
        vec![
            fslider("ink_strength", "Ink strength", 0.0, 100.0, 70.0),
            fslider("paper_fade", "Paper fade", 0.0, 100.0, 25.0),
            fslider("offset", "Offset", -200.0, 200.0, 3.0),
            fslider("dot_scale", "Dot scale", 0.0, 100.0, 18.0),
            fslider("ink_noise", "Ink noise", 0.0, 100.0, 35.0),
            cparam("ink_color_a", "Ink color A", [220, 70, 70, 255]),
            cparam("ink_color_b", "Ink color B", [70, 200, 210, 255]),
        ],
        |image, v, _| {
            let ink_strength = clamp(n(v, "ink_strength"), 0.0, 100.0) / 100.0;
            // No ink
            if ink_strength <= 0.0 {
                return Ok(image.clone());
            }
            let paper_fade = clamp(n(v, "paper_fade"), 0.0, 100.0) / 100.0;
            let dot_scale = clamp(n(v, "dot_scale"), 0.0, 100.0) / 100.0;
            let ink_noise = clamp(n(v, "ink_noise"), 0.0, 100.0) / 100.0;
            let misregistration = clamp(n(v, "offset"), -200.0, 200.0) * 0.3;
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let (ink_a, ink_b) = (col(v, "ink_color_a"), col(v, "ink_color_b"));
            let cell = clamp((4.0 + dot_scale * 20.0).round_ties_even(), 3.0, 28.0);
            let a_weight = (ink_a.a / 255.0) * ink_strength;
            let b_weight = (ink_b.a / 255.0) * ink_strength;
            let paper_keep = clamp01(1.0 - paper_fade * 0.9);
            generate_image(w, h, |x, y| {
                let (xi, yi) = (x as i64, y as i64);
                // Darker means more ink; ink B is registered slightly to the side
                let coverage = clamp01(1.0 - lum01_at(image, x, y));
                let a =
                    clamp01(dot_mask(xi, yi, cell, coverage, ink_noise, 2026, 0xa11) * a_weight * paper_keep);
                let shifted = (x as f64 + misregistration).round_ties_even() as i64;
                let b = clamp01(
                    dot_mask(shifted, yi, cell, coverage, ink_noise, 2026, 0xb22) * b_weight * paper_keep,
                );
                // White paper, ink A over it, then ink B over that
                let mut out_r = (1.0 - a) + (ink_a.r / 255.0) * a;
                let mut out_g = (1.0 - a) + (ink_a.g / 255.0) * a;
                let mut out_b = (1.0 - a) + (ink_a.b / 255.0) * a;
                out_r = out_r * (1.0 - b) + (ink_b.r / 255.0) * b;
                out_g = out_g * (1.0 - b) + (ink_b.g / 255.0) * b;
                out_b = out_b * (1.0 - b) + (ink_b.b / 255.0) * b;
                // Grain on the ink
                if ink_noise > 0.001 {
                    let grain = (hash01(xi, yi, 2026 ^ 0x99) * 2.0 - 1.0) * ink_noise * 0.06;
                    out_r = (out_r + grain).max(0.0);
                    out_g = (out_g + grain * 0.92).max(0.0);
                    out_b = (out_b + grain * 1.06).max(0.0);
                }
                px(
                    out_r * 255.0,
                    out_g * 255.0,
                    out_b * 255.0,
                    pixel_at(image, y * w + x).a,
                )
            })
        },
    )
}

const ROPE_SEED: i64 = 8271;

fn rope_border() -> Arc<dyn ImageEffect> {
    fx(
        "rope_border",
        "Rope border",
        "link",
        "Adds a twisted rope/cord border with braided fiber detail and shading.",
        vec![
            inum("border_size", "Border size", 12.0, 200.0, 40.0),
            cparam("rope_color", "Rope color", [180, 145, 90, 255]),
            cparam("bg_color", "Background color", [60, 45, 30, 255]),
            fslider("twist_density", "Twist density", 10.0, 100.0, 50.0),
            fslider("fiber_detail", "Fiber detail", 0.0, 100.0, 55.0),
        ],
        |image, v, _| {
            let border_f = clamp(n(v, "border_size"), 12.0, 200.0);
            let border = border_f as usize;
            let twist_freq = clamp(n(v, "twist_density"), 10.0, 100.0) / 1000.0;
            let fiber = clamp(n(v, "fiber_detail"), 0.0, 100.0) / 100.0;
            let (rope, bg) = (col(v, "rope_color"), col(v, "bg_color"));
            let (iw, ih) = (width_of(image), height_of(image));
            let (new_w, new_h) = (iw + border * 2, ih + border * 2);
            let rope_radius = border_f * 0.42;
            let strand_radius = rope_radius * 0.38;
            let rope_center_cross = border_f * 0.5;
            let mut data = vec![0u8; new_w * new_h * 4];
            // Pixels of the four bands
            for y in 0..new_h {
                // Every pixel of the row
                for x in 0..new_w {
                    let top = y < border;
                    let bottom = y >= border + ih;
                    let left = x < border;
                    let right = x >= border + iw;
                    // The picture area is not part of the frame
                    if !top && !bottom && !left && !right {
                        continue;
                    }
                    let (xf, yf) = (x as f64, y as f64);
                    let (nwf, nhf) = (new_w as f64, new_h as f64);
                    // The rope runs along each side; along/across are measured in that side's own direction
                    let (along, across, board_seed) = if top {
                        (xf, yf - rope_center_cross, ROPE_SEED ^ 0x1a)
                    } else if bottom {
                        (
                            nwf - xf,
                            -(yf - (nhf - border_f) - (border_f - rope_center_cross)),
                            ROPE_SEED ^ 0x2b,
                        )
                    } else if left {
                        (nhf - yf, xf - rope_center_cross, ROPE_SEED ^ 0x3c)
                    } else {
                        (
                            yf,
                            -(xf - (nwf - border_f) - (border_f - rope_center_cross)),
                            ROPE_SEED ^ 0x4d,
                        )
                    };
                    let (mut best_dist, mut best_shade) = (f64::MAX, 0.0);
                    // Three strands twisted around each other, each offset by a sine with a different phase
                    for s in 0..3 {
                        let phase = f64::from(s) * ((std::f64::consts::PI * 2.0) / 3.0);
                        let strand_dist = (across
                            - (along * twist_freq * std::f64::consts::PI * 2.0 + phase).sin()
                                * rope_radius
                                * 0.45)
                            .abs();
                        // The closest strand within its radius wins; its shade is rounded (parabolic)
                        if strand_dist < strand_radius && strand_dist < best_dist {
                            best_dist = strand_dist;
                            best_shade = 1.0 - (strand_dist / strand_radius) * (strand_dist / strand_radius);
                        }
                    }
                    // Pixels within a strand get the rope colour, others the gap colour.
                    let color = if best_dist < strand_radius {
                        // Inside a strand: rope colour with shading, twist highlight and fiber noise
                        let fiber_noise = if fiber > 0.0 {
                            (hash01(
                                (along * 1.5).trunc() as i64,
                                (across * 3.0).trunc() as i64,
                                board_seed,
                            ) * 2.0
                                - 1.0)
                                * fiber
                                * 0.18
                        } else {
                            0.0
                        };
                        let shade = best_shade * 0.35
                            + (along * twist_freq * std::f64::consts::PI * 2.0).cos() * 0.08
                            + fiber_noise;
                        px(
                            (rope.r / 255.0 + shade) * 255.0,
                            (rope.g / 255.0 + shade * 0.8) * 255.0,
                            (rope.b / 255.0 + shade * 0.5) * 255.0,
                            255.0,
                        )
                    } else {
                        bg
                    };
                    put_pixel(&mut data, y * new_w + x, color);
                }
            }
            composite_at(&mut data, new_w, new_h, image, border as i64, border as i64);
            new_image(new_w, new_h, data)
        },
    )
}

fn rust_corrosion() -> Arc<dyn ImageEffect> {
    fx(
        "rust_corrosion",
        "Rust / corrosion",
        "brush_cleaning",
        "Simulates rust and corrosion effects with pitting and streaks.",
        vec![
            fslider("corrosion", "Corrosion", 0.0, 100.0, 58.0),
            fslider("pitting", "Pitting", 0.0, 100.0, 44.0),
            fslider("streaks", "Streaks", 0.0, 100.0, 36.0),
            fslider("dirt", "Dirt", 0.0, 100.0, 26.0),
            fslider("edge_wear", "Edge wear", 0.0, 100.0, 52.0),
        ],
        |image, v, _| {
            let corrosion = clamp(n(v, "corrosion"), 0.0, 100.0) / 100.0;
            let pitting = clamp(n(v, "pitting"), 0.0, 100.0) / 100.0;
            let streaks = clamp(n(v, "streaks"), 0.0, 100.0) / 100.0;
            let dirt = clamp(n(v, "dirt"), 0.0, 100.0) / 100.0;
            let edge_wear = clamp(n(v, "edge_wear"), 0.0, 100.0) / 100.0;
            // No corrosion
            if corrosion <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            generate_image(w, h, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let vv = yf / (h as f64 - 1.0).max(1.0);
                let c = pixel_at(image, y * w + x);
                let (mut r, mut g, mut b) = (c.r, c.g, c.b);
                let edge = edge_at(image, x, y);
                // The sample position is warped by low frequency noise
                let warp_scale = 3.5 + corrosion * 12.0;
                let sample_x =
                    xf + (fractal_noise(xf * 0.01, yf * 0.01, 3, 2.05, 0.55, 541) * 2.0 - 1.0) * warp_scale;
                let sample_y = yf
                    + (fractal_noise((xf + 91.7) * 0.01, (yf - 63.4) * 0.01, 3, 2.0, 0.55, 887) * 2.0 - 1.0)
                        * warp_scale
                        * 0.75;
                let coarse = fractal_noise(sample_x * 0.016, sample_y * 0.016, 3, 2.0, 0.56, 701);
                let medium = fractal_noise(sample_x * 0.04, sample_y * 0.04, 3, 2.15, 0.52, 1301);
                let fine = fractal_noise(sample_x * 0.105, sample_y * 0.105, 2, 2.3, 0.6, 1907);
                // Vertical rust streaks grow towards the bottom
                let mut streak = smooth_step(
                    0.7 - streaks * 0.08,
                    0.98,
                    fractal_noise(xf * 0.012 + 17.2, yf * 0.0035 + 4.1, 3, 2.0, 0.58, 2203),
                ) * streaks
                    * vv;
                streak *=
                    0.42 + 0.58 * fractal_noise((xf - 41.3) * 0.022, (yf + 18.7) * 0.06, 2, 2.2, 0.62, 3251);
                let mut mask = smooth_step(
                    0.48 - corrosion * 0.18,
                    0.94,
                    coarse * 0.52 + medium * 0.32 + fine * 0.16,
                );
                mask = mask.max(edge * edge_wear * 0.72);
                mask = clamp01(mask * corrosion + streak);
                // Rust colour, with pitting, where the mask is non-zero
                if mask > 0.0001 {
                    let tone = coarse * 0.56 + medium * 0.32 + fine * 0.12;
                    let warmth = fractal_noise(
                        (sample_x + 37.1) * 0.03,
                        (sample_y - 22.4) * 0.03,
                        2,
                        2.1,
                        0.6,
                        4783,
                    );
                    r = lerp(r, lerp(126.0, 214.0, tone * 0.72 + warmth * 0.28), mask * 0.86);
                    g = lerp(g, lerp(44.0, 108.0, tone), mask * 0.82);
                    b = lerp(b, lerp(12.0, 40.0, tone * 0.88), mask * 0.78);
                    let pit = smooth_step(
                        0.72,
                        0.96,
                        fractal_noise(sample_x * 0.15, sample_y * 0.15, 2, 2.35, 0.58, 6121),
                    ) * pitting
                        * mask;
                    r *= 1.0 - pit * 0.26;
                    g *= 1.0 - pit * 0.34;
                    b *= 1.0 - pit * 0.38;
                }
                // Dirt: low frequency brightness variation
                if dirt > 0.0001 {
                    let grime =
                        (fractal_noise(xf * 0.028, yf * 0.028, 3, 2.2, 0.55, 4021) * 2.0 - 1.0) * dirt * 14.0;
                    r += grime * 0.8;
                    g += grime * 0.7;
                    b += grime * 0.55;
                }
                px(r, g, b, c.a)
            })
        },
    )
}

fn sharpen() -> Arc<dyn ImageEffect> {
    fx(
        "sharpen",
        "Sharpen",
        "crosshair",
        "Sharpens the image.",
        vec![islider("strength", "Strength", 0.0, 100.0, 50.0)],
        |image, v, _| {
            // No strength
            if n(v, "strength") <= 0.0 {
                return Ok(image.clone());
            }
            let s = clamp(n(v, "strength") / 100.0, 0.0, 1.0);
            // A cross-shaped sharpening kernel; alpha is convolved too (as in the original)
            convolve3x3(
                image,
                &[0.0, -s, 0.0, -s, 1.0 + 4.0 * s, -s, 0.0, -s, 0.0],
                1.0,
                0.0,
                true,
            )
        },
    )
}

fn smooth() -> Arc<dyn ImageEffect> {
    fx(
        "smooth",
        "Smooth",
        "waves",
        "Applies a smoothing effect.",
        Vec::new(),
        // A 3x3 box blur
        |image, _, _| convolve3x3(image, &[1.0 / 9.0; 9], 1.0, 0.0, false),
    )
}

fn slice() -> Arc<dyn ImageEffect> {
    fx(
        "slice",
        "Slice",
        "slice",
        "Slices the image.",
        vec![
            islider("min_height", "Min Height", 1.0, 100.0, 10.0),
            islider("max_height", "Max Height", 1.0, 200.0, 100.0),
            islider("min_shift", "Min Shift", 0.0, 100.0, 0.0),
            islider("max_shift", "Max Shift", 0.0, 100.0, 10.0),
        ],
        |image, v, context| {
            let (min_height, max_height) = (n(v, "min_height") as i64, n(v, "max_height") as i64);
            // No slice height
            if min_height <= 0 && max_height <= 0 {
                return Ok(image.clone());
            }
            let min_slice = 1.max(min_height.min(max_height));
            let max_slice = min_slice.max(min_height.max(max_height));
            let (shift_a, shift_b) = ((n(v, "min_shift") as i64).abs(), (n(v, "max_shift") as i64).abs());
            let (min_shift, max_shift) = (shift_a.min(shift_b), shift_a.max(shift_b));
            let random = Rand::new(context);
            let (iw, ih) = (width_of(image), height_of(image));
            let out_w = iw + max_shift as usize * 2;
            let mut data = vec![0u8; out_w * ih * 4];
            let mut y = 0usize;
            // Cut the picture into horizontal slices of random height and paste each at a random sideways shift
            while y < ih {
                let slice_height = (random.next_int(min_slice, max_slice + 1) as usize).min(ih - y);
                // Pick the shift direction with a coin flip.
                let shift = if random.next_int(0, 2) == 0 {
                    random.next_int(-max_shift, -min_shift + 1)
                } else {
                    random.next_int(min_shift, max_shift + 1)
                };
                // Copy the slice row by row
                for row in y..y + slice_height {
                    let from = row * iw * 4;
                    let to = (row * out_w + (max_shift + shift) as usize) * 4;
                    // Both row slices exist for a slice that fits the picture
                    if let (Some(src), Some(dst)) = (
                        image.data().get(from..from + iw * 4),
                        data.get_mut(to..to + iw * 4),
                    ) {
                        dst.copy_from_slice(src);
                    }
                }
                y += slice_height;
            }
            new_image(out_w, ih, data)
        },
    )
}

fn smoke_overlay() -> Arc<dyn ImageEffect> {
    fx(
        "smoke_overlay",
        "Smoke overlay",
        "haze",
        "Adds a soft procedural smoke overlay to the image.",
        vec![
            fslider("density", "Density", 0.0, 100.0, 42.0),
            fslider("scale", "Scale", 0.0, 100.0, 68.0),
            fslider("drift", "Drift", -100.0, 100.0, 18.0),
            fslider("softness", "Softness", 0.0, 100.0, 55.0),
            fslider("contrast", "Contrast", 0.0, 100.0, 48.0),
        ],
        |image, v, _| {
            let density = clamp(n(v, "density"), 0.0, 100.0) / 100.0;
            let scale = clamp(n(v, "scale"), 0.0, 100.0) / 100.0;
            let drift = clamp(n(v, "drift"), -100.0, 100.0) / 100.0;
            let softness = clamp(n(v, "softness"), 0.0, 100.0) / 100.0;
            let contrast = clamp(n(v, "contrast"), 0.0, 100.0) / 100.0;
            // No smoke
            if density <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            // Three noise octaves share one base frequency scaled by the scale slider.
            let coarse_freq = 0.012 + (1.0 - scale) * 0.035;
            let medium_freq = coarse_freq * 2.2;
            let fine_freq = coarse_freq * 4.4;
            generate_image(w, h, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let drift_offset = drift * yf * 0.014;
                let noise_x = (xf + drift_offset) * coarse_freq;
                let noise_y = yf * coarse_freq;
                // Domain-warped fractal noise at three scales
                let warp_x = (fractal_noise(noise_x * 0.85 + 7.2, noise_y * 0.85 - 3.1, 3, 2.05, 0.56, 911)
                    * 2.0
                    - 1.0)
                    * (0.75 + scale * 1.45);
                let warp_y = (fractal_noise(noise_x * 0.9 - 5.4, noise_y * 0.9 + 11.8, 3, 2.0, 0.56, 1201)
                    * 2.0
                    - 1.0)
                    * (0.6 + scale * 1.15);
                let (sample_x, sample_y) = (noise_x + warp_x, noise_y + warp_y);
                let coarse = fractal_noise(sample_x, sample_y, 4, 2.0, 0.55, 1559);
                let medium = fractal_noise(
                    sample_x * (medium_freq / coarse_freq) + 13.1,
                    sample_y * (medium_freq / coarse_freq) - 7.6,
                    3,
                    2.1,
                    0.52,
                    2081,
                );
                let fine = fractal_noise(
                    sample_x * (fine_freq / coarse_freq) - 9.4,
                    sample_y * (fine_freq / coarse_freq) + 4.7,
                    2,
                    2.2,
                    0.58,
                    2593,
                );
                let flow_a = (xf * coarse_freq * 16.0 + yf * coarse_freq * 6.0 + 0.7).sin();
                let flow_b = (xf * coarse_freq * 9.0 - yf * coarse_freq * 13.0 - 1.4).cos();
                let wisps = 1.0 - (medium * 2.0 - 1.0).abs();
                let mut smoke =
                    clamp01(coarse * 0.58 + wisps * 0.24 + fine * 0.18 + flow_a * 0.08 + flow_b * 0.06);
                smoke = clamp01((smoke - 0.5) * (0.92 + contrast * 1.5) + 0.5);
                let alpha = smooth_step(0.44 - density * 0.16, 0.96, smoke).powf(1.55 - softness * 1.1)
                    * density
                    * 0.68;
                let c = pixel_at(image, y * w + x);
                px(
                    lerp(c.r / 255.0, 0.82 + smoke * 0.1, alpha) * 255.0,
                    lerp(c.g / 255.0, 0.84 + smoke * 0.1, alpha) * 255.0,
                    lerp(c.b / 255.0, 0.86 + smoke * 0.12, alpha) * 255.0,
                    c.a,
                )
            })
        },
    )
}

/// Original: SampleFlakeLayer — the strongest flake among the 3x3 cells around the (wind-shifted) pixel.
fn sample_flake_layer(
    x: f64,
    y: f64,
    cell_size: f64,
    radius: f64,
    density: f64,
    wind_offset: f64,
    seed: i64,
) -> f64 {
    let shifted_x = x + wind_offset;
    let cell_x = (shifted_x / cell_size).floor() as i64;
    let cell_y = (y / cell_size).floor() as i64;
    let mut strongest: f64 = 0.0;
    // Nine neighbouring cells
    for oy in -1..=1i64 {
        // Columns of the neighbourhood
        for ox in -1..=1i64 {
            let (nx, ny) = (cell_x + ox, cell_y + oy);
            // Cells above the density threshold hold no flake
            if hash01(nx, ny, seed) > density {
                continue;
            }
            let center_x = (nx as f64 + hash01(nx, ny, seed ^ 1777)) * cell_size;
            let center_y = (ny as f64 + hash01(nx, ny, seed ^ 3907)) * cell_size;
            let dist_sq = (shifted_x - center_x) * (shifted_x - center_x) + (y - center_y) * (y - center_y);
            let flake_radius = radius * (0.6 + hash01(nx, ny, seed ^ 727) * 0.9);
            // Outside the flake
            if dist_sq >= flake_radius * flake_radius {
                continue;
            }
            strongest = strongest.max(1.0 - smooth_step(flake_radius * 0.3, flake_radius, dist_sq.sqrt()));
        }
    }
    strongest
}

fn snowfall_depth_fog() -> Arc<dyn ImageEffect> {
    fx(
        "snowfall_depth_fog",
        "Snowfall + depth fog",
        "cloud_snow",
        "Simulates snowfall with depth-based fog.",
        vec![
            fslider("snow_amount", "Snow amount", 0.0, 100.0, 55.0),
            fslider("flake_size", "Flake size", 1.0, 14.0, 5.0),
            fslider("wind", "Wind", -100.0, 100.0, 20.0),
            fslider("fog_amount", "Fog amount", 0.0, 100.0, 40.0),
            fslider("fog_height", "Fog height", 10.0, 100.0, 65.0),
        ],
        |image, v, context| {
            let snow_amount = clamp(n(v, "snow_amount"), 0.0, 100.0) / 100.0;
            let flake_size = clamp(n(v, "flake_size"), 1.0, 14.0);
            let wind = clamp(n(v, "wind"), -100.0, 100.0) / 100.0;
            let fog_amount = clamp(n(v, "fog_amount"), 0.0, 100.0) / 100.0;
            let fog_height = clamp(n(v, "fog_height"), 10.0, 100.0) / 100.0;
            // Neither snow nor fog
            if snow_amount <= 0.0001 && fog_amount <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let bottom = h as f64 - 1.0;
            // The original draws a new seed on every run
            let seed = 1 + (Rand::new(context).next() * 2_147_483_646.0).floor() as i64;
            let inv_height = 1.0 / bottom.max(1.0);
            let layer_one_cell = clamp(22.0 - flake_size * 0.9, 8.0, 24.0);
            let layer_two_cell = (layer_one_cell * 0.58).max(6.0);
            let layer_one_radius = 0.9 + flake_size * 0.22;
            let layer_two_radius = 0.55 + flake_size * 0.14;
            let layer_one_density = 0.015 + snow_amount * 0.22;
            let layer_two_density = 0.04 + snow_amount * 0.3;
            let fog_start_depth = 1.0 - fog_height;
            generate_image(w, h, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let norm_y = yf * inv_height;
                let depth = 1.0 - norm_y;
                let perspective = 0.55 + norm_y * 0.45;
                let wind_offset = wind * yf * 0.38;
                let c = pixel_at(image, y * w + x);
                let (mut r, mut g, mut b) = (c.r, c.g, c.b);
                // Fog is thicker towards the top of the picture (far away)
                if fog_amount > 0.0001 {
                    let fog_mask = smooth_step(fog_start_depth, 1.0, depth);
                    // Only where the fog is visible
                    if fog_mask > 0.0001 {
                        let fog_noise =
                            hash01((xf * 0.06).trunc() as i64, (yf * 0.06).trunc() as i64, seed ^ 191) * 0.65
                                + hash01(
                                    (xf * 0.018).trunc() as i64,
                                    (yf * 0.018).trunc() as i64,
                                    seed ^ 379,
                                ) * 0.35;
                        let fog = fog_amount * fog_mask * (0.75 + 0.25 * fog_noise) * (0.62 + 0.38 * depth);
                        r = lerp(r, 226.0, fog);
                        g = lerp(g, 236.0, fog);
                        b = lerp(b, 248.0, fog);
                    }
                }
                // Two layers of flakes plus sparkles, stronger near the bottom (close)
                if snow_amount > 0.0001 {
                    let layer_one = sample_flake_layer(
                        xf,
                        yf,
                        layer_one_cell,
                        layer_one_radius,
                        layer_one_density,
                        wind_offset,
                        seed ^ 911,
                    );
                    let layer_two = sample_flake_layer(
                        xf,
                        yf,
                        layer_two_cell,
                        layer_two_radius,
                        layer_two_density,
                        wind_offset * 1.3,
                        seed ^ 3001,
                    );
                    let sparkle = hash01(x as i64, y as i64, seed ^ 4451).powf(20.0) * snow_amount * 0.9;
                    let snow = clamp(
                        (layer_one * 0.72 + layer_two * 0.48 + sparkle) * perspective,
                        0.0,
                        1.0,
                    );
                    // Only visible snow blends
                    if snow > 0.0001 {
                        r = lerp(r, 255.0, snow);
                        g = lerp(g, 255.0, snow);
                        b = lerp(b, 255.0, snow);
                    }
                }
                px(r, g, b, c.a)
            })
        },
    )
}

fn sobel_edge() -> Arc<dyn ImageEffect> {
    fx(
        "sobel_edge",
        "Sobel edge",
        "scan",
        "Detects edges using the Sobel operator.",
        vec![
            fslider("strength", "Strength", 0.1, 5.0, 1.2),
            islider("threshold", "Threshold", 0.0, 255.0, 20.0),
        ],
        |image, v, _| {
            let strength = clamp(n(v, "strength"), 0.1, 5.0);
            let threshold = clamp(n(v, "threshold"), 0.0, 255.0);
            let (w, h) = (width_of(image), height_of(image));
            // Integer luma (77, 150, 29 over 256)
            let luma: Vec<i64> = (0..w * h)
                .map(|p| {
                    let c = pixel_at(image, p);
                    (c.r as i64 * 77 + c.g as i64 * 150 + c.b as i64 * 29) >> 8
                })
                .collect();
            let at = |x: i64, y: i64| {
                let (cx, cy) = (
                    x.clamp(0, w as i64 - 1) as usize,
                    y.clamp(0, h as i64 - 1) as usize,
                );
                luma.get(cy * w + cx).copied().unwrap_or(0) as f64
            };
            // Every pixel: Sobel magnitude times the strength, zero below the threshold
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as i64, (p / w) as i64);
                let gx = -at(x - 1, y - 1)
                    + at(x + 1, y - 1)
                    + (-2.0 * at(x - 1, y) + 2.0 * at(x + 1, y))
                    + (-at(x - 1, y + 1) + at(x + 1, y + 1));
                let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)
                    + (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1));
                let magnitude = (gx * gx + gy * gy).sqrt() * strength;
                // Magnitudes below the threshold are not edges.
                let edge = if magnitude >= threshold {
                    clamp_to_byte(magnitude)
                } else {
                    0.0
                };
                px(edge, edge, edge, c.a)
            })
        },
    )
}
