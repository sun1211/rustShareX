//! Filter batch 3, part A: HeatHazeRefraction, HeatMap, HologramScan, HolographicFoilShimmer, InfraredFalseColor, InkSplatterDrips.
//!
//! Original: `ImageEffects/Filters/{HeatHazeRefraction, HeatMap, HologramScan, HolographicFoilShimmer, InfraredFalseColor,
//! InkSplatterDrips}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/pixel-filters-f.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::{EffectContext, ImageEffect};
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        heat_haze_refraction(),
        heat_map(),
        hologram_scan(),
        holographic_foil_shimmer(),
        infrared_false_color(),
        ink_splatter_drips(),
    ]
}

/// A seed from the context's random source (the original draws a new one per run).
fn random_seed(context: &EffectContext) -> i64 {
    1 + (Rand::new(context).next() * 2_147_483_646.0).floor() as i64
}

const HAZE_SEED: i64 = 2026;

fn heat_haze_refraction() -> Arc<dyn ImageEffect> {
    fx(
        "heat_haze_refraction",
        "Heat haze refraction",
        "thermometer_sun",
        "Simulates heat haze refraction with wavy distortion.",
        vec![
            fslider("strength", "Strength", 0.0, 100.0, 45.0),
            fslider("frequency", "Frequency", 0.0, 100.0, 40.0),
            fslider("blur_radius", "Blur radius", 0.0, 200.0, 10.0),
            fslider("offset", "Offset", -200.0, 200.0, 6.0),
            fslider("luminance_influence", "Luminance influence", 0.0, 100.0, 55.0),
        ],
        |image, v, _| {
            let strength01 = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            // No strength: unchanged
            if strength01 <= 0.0 {
                return Ok(image.clone());
            }
            let frequency01 = clamp(n(v, "frequency"), 0.0, 100.0) / 100.0;
            let blur_radius = clamp(n(v, "blur_radius"), 0.0, 30.0);
            let max_offset = clamp(n(v, "offset"), -200.0, 200.0) * (0.5 + 1.2 * frequency01) * strength01;
            let lum_influence = clamp(n(v, "luminance_influence"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            // One blurred copy that is mixed into the warped samples for a softer refraction
            let blurred = if blur_radius > 0.01 && strength01 > 0.01 {
                Some(blur_image(image, blur_radius, blur_radius)?)
            } else {
                None
            };
            let inv_w = 1.0 / (w as f64 - 1.0).max(1.0);
            let inv_h = 1.0 / (h as f64 - 1.0).max(1.0);
            let phase = (HAZE_SEED % 10000) as f64 * 0.017;
            generate_image(w, h, |x, y| {
                let p = y * w + x;
                let src = pixel_at(image, p);
                let lum01 = luminance01(px(src.r, src.g, src.b, 255.0));
                // Bright areas shimmer more than dark ones, as far as the influence says
                let lum_weight = lerp(1.0, lum01, lum_influence);
                let (u, v01) = (x as f64 * inv_w, y as f64 * inv_h);
                // Two travelling waves give the shimmer direction
                let w1 = ((u * 10.0 + v01 * 6.0) * (0.6 + frequency01 * 1.8) + phase).sin();
                let w2 = ((u * 7.0 - v01 * 12.0) * (0.4 + frequency01 * 1.7) - phase * 1.23).cos();
                let dx = (w1 * 0.6 + w2 * 0.4) * max_offset * lum_weight;
                let dy = (w2 * 0.55 - w1 * 0.45) * max_offset * lum_weight;
                let warped = bilinear_sample(image, x as f64 + dx, y as f64 + dy);
                let (mut wr, mut wg, mut wb) = (warped.r / 255.0, warped.g / 255.0, warped.b / 255.0);
                // Mix in the blurred pixel
                if let Some(blurred) = &blurred {
                    let blur_mix = strength01 * (0.25 + 0.75 * (blur_radius / 30.0));
                    let b = pixel_at(blurred, p);
                    wr = lerp(wr, b.r / 255.0, blur_mix);
                    wg = lerp(wg, b.g / 255.0, blur_mix);
                    wb = lerp(wb, b.b / 255.0, blur_mix);
                }
                px(
                    lerp(src.r / 255.0, wr, strength01) * 255.0,
                    lerp(src.g / 255.0, wg, strength01) * 255.0,
                    lerp(src.b / 255.0, wb, strength01) * 255.0,
                    src.a,
                )
            })
        },
    )
}

/// Original: HeatColor — black, blue, cyan, green, yellow, red, white ramp over five segments (byte casts truncate).
fn heat_color(t: f64) -> (f64, f64, f64) {
    // Black → blue
    if t < 0.2 {
        return (0.0, 0.0, ((t / 0.2) * 255.0).trunc());
    }
    // Blue → cyan
    if t < 0.4 {
        return (0.0, (((t - 0.2) / 0.2) * 255.0).trunc(), 255.0);
    }
    // Cyan → green
    if t < 0.6 {
        return (0.0, 255.0, ((1.0 - (t - 0.4) / 0.2) * 255.0).trunc());
    }
    // Green → yellow
    if t < 0.8 {
        return ((((t - 0.6) / 0.2) * 255.0).trunc(), 255.0, 0.0);
    }
    // Yellow → red/white end
    let s = (t - 0.8) / 0.2;
    (255.0, ((1.0 - s) * 255.0).trunc(), (s * 255.0).trunc())
}

fn heat_map() -> Arc<dyn ImageEffect> {
    fx(
        "heat_map",
        "Heat map",
        "flame",
        "Maps image luminance to a fire-like color gradient.",
        Vec::new(),
        |image, _, _| {
            // Every pixel maps its luminance to the ramp
            map_pixels(image, |c, _| {
                let (r, g, b) = heat_color(luminance01(px(c.r, c.g, c.b, 255.0)));
                px(r, g, b, c.a)
            })
        },
    )
}

const HOLOGRAM_SEED: i64 = 6006;

fn hologram_scan() -> Arc<dyn ImageEffect> {
    fx(
        "hologram_scan",
        "Hologram scan",
        "scan_face",
        "Applies a holographic scanline effect with glitch and glow.",
        vec![
            fslider("scanline_strength", "Scanline strength", 0.0, 100.0, 45.0),
            fslider("glitch_amount", "Glitch amount", 0.0, 100.0, 25.0),
            islider("chroma_shift", "Chroma shift", 0.0, 12.0, 2.0),
            fslider("glow_amount", "Glow amount", 0.0, 100.0, 30.0),
        ],
        |image, v, _| {
            let scanline = clamp(n(v, "scanline_strength"), 0.0, 100.0) / 100.0;
            let glitch = clamp(n(v, "glitch_amount"), 0.0, 100.0) / 100.0;
            let chroma = clamp(n(v, "chroma_shift"), 0.0, 12.0);
            let glow = clamp(n(v, "glow_amount"), 0.0, 100.0) / 100.0;
            // Nothing to apply
            if scanline <= 0.0 && glitch <= 0.0 && chroma <= 0.0 && glow <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            // Per row values, computed once for every row
            let rows: Vec<(f64, f64, f64)> = (0..h)
                .map(|y| {
                    // Bands of 6 rows share a glitch decision
                    let band = (y / 6) as i64;
                    let band_noise = hash01(band, 13, HOLOGRAM_SEED);
                    let band_sign = hash01(band, 31, HOLOGRAM_SEED) * 2.0 - 1.0;
                    let max_shift = glitch * 18.0;
                    // Only the top 40 percent of the noise range glitches, stronger the higher it is
                    let burst = if band_noise > 0.6 {
                        (band_noise - 0.6) / 0.4
                    } else {
                        0.0
                    };
                    let row_shift = burst * max_shift * band_sign
                        + (y as f64 * 0.11 + HOLOGRAM_SEED as f64 * 0.001).sin() * glitch * 2.5;
                    let line_sine = 0.5 + 0.5 * (y as f64 * std::f64::consts::PI).sin();
                    (band_noise, row_shift, 1.0 - scanline * (0.3 + 0.7 * line_sine))
                })
                .collect();
            generate_image(w, h, |x, y| {
                let (band_noise, row_shift, scanline_factor) =
                    rows.get(y).copied().unwrap_or((0.0, 0.0, 1.0));
                let fx = x as f64 + row_shift;
                let sample_r = bilinear_sample(image, fx + chroma, y as f64);
                let sample_g = bilinear_sample(image, fx, y as f64);
                let sample_b = bilinear_sample(image, fx - chroma, y as f64);
                let (r, g, b) = (sample_r.r / 255.0, sample_g.g / 255.0, sample_b.b / 255.0);
                let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                // Tint towards cyan/blue, with a pulsing brightness
                let mut hr = luminance * 0.18 + r * 0.2;
                let mut hg = luminance * 0.85 + g * 0.35;
                let mut hb = luminance * 1.25 + b * 0.45;
                let pulse =
                    0.85 + 0.15 * (y as f64 * 0.45 + x as f64 * 0.03 + HOLOGRAM_SEED as f64 * 0.0003).sin();
                hr *= scanline_factor * pulse;
                hg *= scanline_factor * pulse;
                hb *= scanline_factor * pulse;
                // Bright areas glow blue
                let glow_boost = glow * luminance.powf(2.2);
                hr += glow_boost * 0.08;
                hg += glow_boost * 0.25;
                hb += glow_boost * 0.45;
                // Rare white sparks inside the strongest glitch bands
                if band_noise > 0.92 && hash01(x as i64, y as i64, HOLOGRAM_SEED ^ 99) > 0.97 {
                    hr += 0.35;
                    hg += 0.35;
                    hb += 0.35;
                }
                px(hr * 255.0, hg * 255.0, hb * 255.0, sample_g.a)
            })
        },
    )
}

const FOIL_SEED: i64 = 2026;

fn holographic_foil_shimmer() -> Arc<dyn ImageEffect> {
    fx(
        "holographic_foil_shimmer",
        "Holographic foil shimmer",
        "rainbow",
        "Overlays a rainbow holographic foil shimmer effect.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 65.0),
            fslider("scale", "Scale", 40.0, 300.0, 120.0),
            fslider("shift", "Shift", 0.0, 360.0, 0.0),
            fslider("specular", "Specular", 0.0, 100.0, 45.0),
            fslider("grain", "Grain", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            let intensity = clamp(n(v, "intensity"), 0.0, 100.0) / 100.0;
            let inv_scale = 1.0 / clamp(n(v, "scale"), 40.0, 300.0);
            let phase = clamp(n(v, "shift"), 0.0, 360.0) * (std::f64::consts::PI / 180.0);
            let specular = clamp(n(v, "specular"), 0.0, 100.0) / 100.0;
            let grain = clamp(n(v, "grain"), 0.0, 100.0) / 100.0;
            // No foil
            if intensity <= 0.0001 {
                return Ok(image.clone());
            }
            let w = width_of(image);
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as i64, (p / w) as i64);
                let (sr, sg, sb) = (c.r / 255.0, c.g / 255.0, c.b / 255.0);
                let lum = 0.2126 * sr + 0.7152 * sg + 0.0722 * sb;
                let (u, wv) = (x as f64 * inv_scale, y as f64 * inv_scale);
                // Three interfering waves decide the rainbow hue
                let wave = (u * 2.7 + wv * 1.9 + phase).sin() * 0.45
                    + (u * 3.6 - wv * 2.2 - phase * 0.7).cos() * 0.35
                    + ((u + wv) * 4.1 + phase * 1.3).sin() * 0.2;
                let mut hue = wave * 0.5 + 0.5 + u * 0.08 + wv * 0.04;
                hue -= hue.floor();
                let [hr, hg, hb] = hsv_to_rgb(hue, 0.65 + 0.25 * lum, 0.8 + 0.2 * lum);
                let scan = 0.5 + 0.5 * ((u + wv * 0.35) * 35.0 + phase * 2.0).sin();
                let shimmer = intensity * (scan * 0.55 + 0.45);
                let spec_band = (u * 8.0 - wv * 5.0 + phase * 1.5).sin().max(0.0).powf(8.0) * specular;
                let mut over_r = hr * shimmer + spec_band;
                let mut over_g = hg * shimmer + spec_band * 0.92;
                let mut over_b = hb * shimmer + spec_band * 1.08;
                // Sparkles: the hash to the 22nd power is only large for the rare high values
                if grain > 0.001 {
                    let sparkle = hash01(x, y, FOIL_SEED).powf(22.0) * grain * 1.8;
                    over_r += sparkle;
                    over_g += sparkle * 0.95;
                    over_b += sparkle * 1.1;
                }
                let blend = intensity * (0.42 + 0.58 * lum);
                let screened = |base: f64, over: f64| {
                    lerp(base, 1.0 - (1.0 - base) * (1.0 - over.min(1.0)), blend) * 255.0
                };
                px(
                    screened(sr, over_r),
                    screened(sg, over_g),
                    screened(sb, over_b),
                    c.a,
                )
            })
        },
    )
}

fn infrared_false_color() -> Arc<dyn ImageEffect> {
    fx(
        "infrared_false_color",
        "Infrared false color",
        "flame",
        "Simulates infrared false color photography.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 68.0),
            fslider("foliage_shift", "Foliage shift", 0.0, 100.0, 78.0),
            fslider("sky_darkening", "Sky darkening", 0.0, 100.0, 44.0),
            fslider("glow", "Glow", 0.0, 100.0, 20.0),
            fslider("contrast", "Contrast", 50.0, 200.0, 118.0),
        ],
        |image, v, _| {
            let intensity = clamp(n(v, "intensity"), 0.0, 100.0) / 100.0;
            let foliage_shift = clamp(n(v, "foliage_shift"), 0.0, 100.0) / 100.0;
            let sky_darkening = clamp(n(v, "sky_darkening"), 0.0, 100.0) / 100.0;
            let glow = clamp(n(v, "glow"), 0.0, 100.0) / 100.0;
            let contrast = clamp(n(v, "contrast"), 50.0, 200.0) / 100.0;
            // No effect
            if intensity <= 0.0001 {
                return Ok(image.clone());
            }
            // The glow layer is a strongly blurred copy (radius grows with the glow amount)
            let glow_image = if glow > 0.01 {
                blurred_clamp(image, 6.0 + glow * 12.0)?
            } else {
                image.clone()
            };
            map_pixels(image, |c, p| {
                let (h, s, l) = rgb_to_hsl(c.r, c.g, c.b);
                // Foliage (green hues) turns pink/red and brighter, sky (blue hues) turns dark cyan, the rest shifts slightly
                let (nh, ns, nl) = if (45.0..=170.0).contains(&h) && s >= 18.0 {
                    (
                        lerp(h, 8.0 + l * 0.16, foliage_shift * (0.55 + intensity * 0.35)),
                        (s * (1.0 + 0.18 * intensity + 0.32 * foliage_shift)).min(100.0),
                        (l + intensity * 14.0 + foliage_shift * 10.0).min(100.0),
                    )
                } else if (170.0..=260.0).contains(&h) && s >= 12.0 {
                    (
                        lerp(h, 196.0, 0.22 + intensity * 0.28),
                        (s * (1.03 + 0.1 * intensity)).min(100.0),
                        (l * (1.0 - sky_darkening * 0.46)).max(0.0),
                    )
                } else {
                    (
                        lerp(h, h + 6.0, intensity * 0.1),
                        (s * (1.0 + intensity * 0.06)).min(100.0),
                        clamp(l + intensity * 3.0, 0.0, 100.0),
                    )
                };
                let mapped = hsl_to_rgb(nh, ns, nl, c.a);
                let mut r = apply_contrast(mapped.r / 255.0, contrast);
                let mut g = apply_contrast(mapped.g / 255.0, contrast);
                let mut b = apply_contrast(mapped.b / 255.0, contrast);
                // Bright parts of the blurred layer bloom pink
                if glow > 0.0001 {
                    let g_px = pixel_at(&glow_image, p);
                    let lum_glow = luminance01(px(g_px.r, g_px.g, g_px.b, 255.0));
                    let glow_mask = ((lum_glow - 0.52) / 0.48).max(0.0).powf(1.55) * glow;
                    r = screen(r, glow_mask * 0.8);
                    g = screen(g, glow_mask * 0.18);
                    b = screen(b, glow_mask * 0.42);
                }
                px(r * 255.0, g * 255.0, b * 255.0, c.a)
            })
        },
    )
}

/// Original: SampleSplatMask — the strongest blob among the 3x3 cells around the pixel.
fn sample_splat_mask(x: f64, y: f64, cell_size: f64, radius: f64, density: f64, seed: i64) -> f64 {
    let cell_x = (x / cell_size).floor() as i64;
    let cell_y = (y / cell_size).floor() as i64;
    let mut best: f64 = 0.0;
    // Nine neighbouring cells
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (nx, ny) = (cell_x + ox, cell_y + oy);
            // Cells above the density threshold hold no blob
            if hash01(nx, ny, seed) > density {
                continue;
            }
            let center_x = (nx as f64 + hash01(nx, ny, seed ^ 177)) * cell_size;
            let center_y = (ny as f64 + hash01(nx, ny, seed ^ 571)) * cell_size;
            let dist = ((x - center_x) * (x - center_x) + (y - center_y) * (y - center_y)).sqrt();
            let local_radius = radius * (0.42 + hash01(nx, ny, seed ^ 887) * 0.95);
            best = best.max(1.0 - smooth_step(local_radius * 0.28, local_radius, dist));
        }
    }
    best
}

/// The shape parameters of the drip columns.
struct Drips {
    height: f64,
    cell_width: f64,
    probability: f64,
    length: f64,
    spread: f64,
    seed: i64,
}

/// Original: SampleDripMask — the strongest vertical drip among the three columns around the pixel.
fn sample_drip_mask(x: f64, y: f64, d: &Drips) -> f64 {
    let column = (x / d.cell_width).floor() as i64;
    let mut strongest: f64 = 0.0;
    // Three neighbouring columns
    for c in column - 1..=column + 1 {
        // Only some columns have a drip
        if hash01(c, 0, d.seed) > d.probability {
            continue;
        }
        let center_x = (c as f64 + hash01(c, 1, d.seed ^ 211)) * d.cell_width;
        let start_y = hash01(c, 2, d.seed ^ 419) * d.height * 0.75;
        let length = (0.08 + d.length * 0.85) * (0.4 + hash01(c, 3, d.seed ^ 677) * 0.9) * d.height;
        let thickness = (0.9 + d.spread * 3.2) * (0.65 + hash01(c, 4, d.seed ^ 991) * 0.95);
        let dy = y - start_y;
        // Above the start or below the end of the drip
        if dy < 0.0 || dy > length {
            continue;
        }
        let line = 1.0 - smooth_step(thickness * 0.45, thickness, (x - center_x).abs());
        // Beside the drip
        if line <= 0.0 {
            continue;
        }
        let tail_fade = 1.0 - smooth_step(0.0, length, dy);
        let mut drip = line * (0.55 + 0.45 * tail_fade);
        // The bulb at the end of the drip
        let tip_dx = x - center_x;
        let tip_dy = y - (start_y + length);
        let tip = 1.0
            - smooth_step(
                thickness * 0.2,
                thickness * 1.6,
                (tip_dx * tip_dx + tip_dy * tip_dy * 0.55).sqrt(),
            );
        drip = drip.max(tip * 0.9);
        strongest = strongest.max(drip);
    }
    strongest
}

fn ink_splatter_drips() -> Arc<dyn ImageEffect> {
    fx(
        "ink_splatter_drips",
        "Ink splatter + drips",
        "paintbrush",
        "Adds ink splatter blobs and vertical drip marks.",
        vec![
            fslider("ink_amount", "Ink amount", 0.0, 100.0, 55.0),
            fslider("drip_length", "Drip length", 0.0, 100.0, 45.0),
            fslider("spread", "Spread", 0.0, 100.0, 35.0),
            fslider("paper_fade", "Paper fade", 0.0, 100.0, 20.0),
        ],
        |image, v, context| {
            let ink_amount = clamp(n(v, "ink_amount"), 0.0, 100.0) / 100.0;
            let drip_length = clamp(n(v, "drip_length"), 0.0, 100.0) / 100.0;
            let spread = clamp(n(v, "spread"), 0.0, 100.0) / 100.0;
            let paper_fade = clamp(n(v, "paper_fade"), 0.0, 100.0) / 100.0;
            // Nothing to draw
            if ink_amount <= 0.0001 && paper_fade <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            // The original draws a new seed on every run
            let seed = random_seed(context);
            let splat_cell = 14.0 + (1.0 - spread) * 16.0;
            let splat_radius = 3.6 + spread * 11.5;
            let splat_density = 0.04 + ink_amount * 0.25;
            let drips = Drips {
                height: h as f64,
                cell_width: 12.0 + (1.0 - spread) * 24.0,
                probability: 0.12 + ink_amount * 0.42,
                length: drip_length,
                spread,
                seed: seed ^ 3701,
            };
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as i64, (p / w) as i64);
                let (mut r, mut g, mut b) = (c.r, c.g, c.b);
                // Paper fade: pull towards a slightly lighter gray with noise
                if paper_fade > 0.0001 {
                    let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                    let paper_noise = (hash01(x, y, seed ^ 131) * 2.0 - 1.0) * paper_fade * 8.0;
                    let paper_target = gray + 9.0 * paper_fade + paper_noise;
                    let paper_mix = paper_fade * 0.48;
                    r = lerp(r, paper_target, paper_mix);
                    g = lerp(g, paper_target, paper_mix);
                    b = lerp(b, paper_target + 4.0, paper_mix);
                }
                let (xf, yf) = (x as f64, y as f64);
                let splatter = sample_splat_mask(xf, yf, splat_cell, splat_radius, splat_density, seed ^ 991);
                let drip = sample_drip_mask(xf, yf, &drips);
                let speckle = hash01(x, y, seed ^ 5239).powf(26.0) * ink_amount * 0.85;
                let ink_mask = clamp01(splatter * 0.9 + drip * 0.85 + speckle) * ink_amount;
                // Ink: near-black with a slight blue bleed at the blob cores
                if ink_mask > 0.0001 {
                    let bleed = (splatter - 0.25).max(0.0) * 0.3;
                    r = lerp(r, 11.0 + bleed * 10.0, ink_mask);
                    g = lerp(g, 11.0 + bleed * 8.0, ink_mask);
                    b = lerp(b, 15.0 + bleed * 12.0, ink_mask);
                }
                px(r, g, b, c.a)
            })
        },
    )
}
