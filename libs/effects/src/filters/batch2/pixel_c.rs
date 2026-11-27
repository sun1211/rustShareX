//! Filter batch 2, part A: CrystalPrism, CrystalizeShards, Cyanotype, DatamoshSmear, DisposableCamera.
//!
//! Original: `ImageEffects/Filters/{CrystalPrism, CrystalizeShards, Cyanotype, DatamoshSmear, DisposableCamera}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-c.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        crystal_prism(),
        crystalize_shards(),
        cyanotype(),
        datamosh_smear(),
        disposable_camera(),
    ]
}

/// The source byte of a channel as 0..1.
fn unit(value: f64) -> f64 {
    value / 255.0
}

fn crystal_prism() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 4771;
    fx(
        "crystal_prism",
        "Crystal prism",
        "gem",
        "Refracts and disperses light through crystal-like facets.",
        vec![
            islider("facetSize", "Facet size", 6.0, 96.0, 24.0),
            fslider("refraction", "Refraction", 0.0, 30.0, 8.0),
            fslider("dispersion", "Dispersion", 0.0, 20.0, 4.0),
            fslider("sparkle", "Sparkle", 0.0, 100.0, 25.0),
        ],
        |image, v, _| {
            let facet_size = clamp(n(v, "facetSize"), 6.0, 96.0);
            let refraction = clamp(n(v, "refraction"), 0.0, 30.0);
            let dispersion = clamp(n(v, "dispersion"), 0.0, 20.0);
            let sparkle = clamp(n(v, "sparkle"), 0.0, 100.0) / 100.0;
            // Nothing to refract, disperse or sparkle
            if refraction <= 0.0 && dispersion <= 0.0 && sparkle <= 0.0 {
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image), height_of(image));
            let blend_strength = 0.58 + 0.25 * (refraction / 30.0);
            generate_image(width, height, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let cell_x = (xf / facet_size).trunc();
                let cell_y = (yf / facet_size).trunc();
                let (cx, cy) = (cell_x as i64, cell_y as i64);
                let h0 = hash01(cx, cy, SEED);
                let h1 = hash01(cx, cy, SEED ^ 149);
                let h2 = hash01(cx, cy, SEED ^ 313);
                let h3 = hash01(cx, cy, SEED ^ 341);
                // Each facet has a jittered centre; the closer a pixel is to it the stronger the refraction
                let center_x = (cell_x + 0.2 + 0.6 * h0) * facet_size;
                let center_y = (cell_y + 0.2 + 0.6 * h1) * facet_size;
                let dist = ((xf - center_x) * (xf - center_x) + (yf - center_y) * (yf - center_y)).sqrt();
                let radial = 1.0 - clamp01(dist / (facet_size * 0.85));
                // Every facet bends the light in its own direction
                let angle = h2 * std::f64::consts::PI * 2.0;
                let (dir_x, dir_y) = (angle.cos(), angle.sin());
                let offset_mag = refraction * (0.3 + 0.7 * radial);
                let sample_x = xf + dir_x * offset_mag;
                let sample_y = yf + dir_y * offset_mag;
                // Dispersion separates red and blue sideways from the refraction direction
                let disp = dispersion * (0.25 + 0.75 * radial);
                let c_r = bilinear_sample(image, sample_x + dir_y * disp, sample_y - dir_x * disp);
                let c_g = bilinear_sample(image, sample_x, sample_y);
                let c_b = bilinear_sample(image, sample_x - dir_y * disp, sample_y + dir_x * disp);
                let shade = 0.88 + (h3 - 0.5) * 0.3;
                let mut pr = unit(c_r.r) * shade;
                let mut pg = unit(c_g.g) * shade;
                let mut pb = unit(c_b.b) * shade;
                // Facet borders sparkle: the closer to the cell edge the stronger
                let fx = (xf % facet_size) / facet_size;
                let fy = (yf % facet_size) / facet_size;
                let border = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
                let edge = 1.0 - smooth_step(0.04, 0.28, border);
                let sparkle_mask = edge * edge * sparkle;
                pr += sparkle_mask * 0.32;
                pg += sparkle_mask * 0.34;
                pb += sparkle_mask * 0.38;
                let src = pixel_at(image, y * width + x);
                px(
                    clamp_to_byte(lerp(unit(src.r), pr, blend_strength) * 255.0),
                    clamp_to_byte(lerp(unit(src.g), pg, blend_strength) * 255.0),
                    clamp_to_byte(lerp(unit(src.b), pb, blend_strength) * 255.0),
                    src.a,
                )
            })
        },
    )
}

fn crystalize_shards() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 4242;
    fx(
        "crystalize_shards",
        "Crystalize shards",
        "diamond",
        "Breaks the image into crystalline Voronoi shards with edge highlights.",
        vec![
            islider("shardSize", "Shard size", 6.0, 80.0, 22.0),
            fslider("jitter", "Jitter", 0.0, 100.0, 65.0),
            fslider("edgeStrength", "Edge strength", 0.0, 100.0, 75.0),
            fslider("shine", "Shine", 0.0, 100.0, 30.0),
        ],
        |image, v, _| {
            let cell_size = clamp(n(v, "shardSize"), 6.0, 80.0);
            let jitter = clamp(n(v, "jitter"), 0.0, 100.0) / 100.0;
            let edge_strength = clamp(n(v, "edgeStrength"), 0.0, 100.0) / 100.0;
            let shine = clamp(n(v, "shine"), 0.0, 100.0) / 100.0;
            generate_image(width_of(image), height_of(image), |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let cx = (xf / cell_size).floor() as i64;
                let cy = (yf / cell_size).floor() as i64;
                let mut nearest_dist = f64::MAX;
                let mut second_dist = f64::MAX;
                let (mut nearest_seed_x, mut nearest_seed_y) = (xf, yf);
                let (mut nearest_cell_x, mut nearest_cell_y) = (cx, cy);
                // The nine neighbouring cells: every pixel finds its two nearest jittered seeds
                for oy in -1..=1i64 {
                    // One row of three cells
                    for ox in -1..=1i64 {
                        let (cell_x, cell_y) = (cx + ox, cy + oy);
                        let jx = (hash01(cell_x, cell_y, SEED) * 2.0 - 1.0) * 0.45 * jitter;
                        let jy = (hash01(cell_x, cell_y, SEED ^ 911) * 2.0 - 1.0) * 0.45 * jitter;
                        let seed_x = (cell_x as f64 + 0.5 + jx) * cell_size;
                        let seed_y = (cell_y as f64 + 0.5 + jy) * cell_size;
                        let dist = (seed_x - xf) * (seed_x - xf) + (seed_y - yf) * (seed_y - yf);
                        // A new nearest seed pushes the old one to second place; otherwise it may still be the second
                        if dist < nearest_dist {
                            second_dist = nearest_dist;
                            nearest_dist = dist;
                            nearest_seed_x = seed_x;
                            nearest_seed_y = seed_y;
                            nearest_cell_x = cell_x;
                            nearest_cell_y = cell_y;
                        } else if dist < second_dist {
                            second_dist = dist;
                        }
                    }
                }
                // The whole shard takes the colour under its seed
                let sample = bilinear_sample(image, nearest_seed_x, nearest_seed_y);
                let (mut r, mut g, mut b) = (sample.r, sample.g, sample.b);
                let nearest = nearest_dist.max(0.0).sqrt();
                let second = second_dist.max(0.0).sqrt();
                // Close to the border between two shards the edge factor goes to 1
                let edge = (1.0 - smooth_step(0.0, cell_size * 0.12, second - nearest)) * edge_strength;
                let facet_noise = hash01(nearest_cell_x, nearest_cell_y, SEED ^ 1777);
                let center_factor = 1.0 - (nearest / cell_size.max(1.0)).min(1.0);
                let shade = 1.0 + (facet_noise - 0.5) * 0.25 + center_factor * shine * 0.45;
                r *= shade;
                g *= shade;
                b *= shade;
                // Edges get darkened and a bluish glint
                if edge > 0.001 {
                    let edge_dark = edge * 0.78;
                    r = lerp(r, r * 0.22, edge_dark);
                    g = lerp(g, g * 0.26, edge_dark);
                    b = lerp(b, b * 0.34, edge_dark);
                    let glint = edge * (0.2 + facet_noise * 0.25);
                    r += 38.0 * glint;
                    g += 52.0 * glint;
                    b += 80.0 * glint;
                }
                px(
                    clamp_to_byte(r),
                    clamp_to_byte(g),
                    clamp_to_byte(b),
                    clamp_to_byte(sample.a),
                )
            })
        },
    )
}

fn cyanotype() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 1842;
    const PAPER: Px = px(241.0, 236.0, 220.0, 255.0);
    const MID_BLUE: Px = px(87.0, 136.0, 170.0, 255.0);
    const DEEP_BLUE: Px = px(11.0, 45.0, 92.0, 255.0);
    fx(
        "cyanotype",
        "Cyanotype",
        "swatch_book",
        "Simulates a cyanotype photographic printing process with blue-toned output.",
        vec![
            fslider("contrast", "Contrast", 50.0, 200.0, 118.0),
            fslider("paper_texture", "Paper texture", 0.0, 100.0, 34.0),
            fslider("stain", "Stain", 0.0, 100.0, 28.0),
            fslider("grain", "Grain", 0.0, 100.0, 12.0),
            fslider("vignette", "Vignette", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            // Every strength is a 0..1 share (contrast around 1)
            let contrast = clamp(n(v, "contrast"), 50.0, 200.0) / 100.0;
            let paper_texture = clamp(n(v, "paper_texture"), 0.0, 100.0) / 100.0;
            let stain = clamp(n(v, "stain"), 0.0, 100.0) / 100.0;
            let grain = clamp(n(v, "grain"), 0.0, 100.0) / 100.0;
            let vignette = clamp(n(v, "vignette"), 0.0, 100.0) / 100.0;
            // The vignette darkens with the distance from the centre
            let (width, height) = (width_of(image), height_of(image));
            let center_x = (width as f64 - 1.0) * 0.5;
            let center_y = (height as f64 - 1.0) * 0.5;
            let max_dist = (center_x * center_x + center_y * center_y).sqrt().max(1.0);
            generate_image(width, height, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let src = pixel_at(image, y * width + x);
                // Luminance after contrast, inverted into the amount of ink
                let lum = apply_contrast(luminance01(px(src.r, src.g, src.b, 255.0)), contrast);
                let ink = 1.0 - lum;
                // Light areas fade from paper to mid blue, dark areas from mid blue to deep blue
                let tone = if ink < 0.36 {
                    lerp_color(PAPER, MID_BLUE, ink / 0.36)
                } else {
                    lerp_color(MID_BLUE, DEEP_BLUE, (ink - 0.36) / 0.64)
                };
                // Paper fibre, stain blotches and film grain all shift the tone
                let paper_noise =
                    (fractal_noise(xf * 0.022, yf * 0.022, 4, 2.1, 0.55, SEED) - 0.5) * paper_texture;
                let stain_noise = fractal_noise(xf * 0.006, yf * 0.006, 5, 2.0, 0.5, SEED ^ 901);
                let stain_mask = smooth_step(0.56, 0.92, stain_noise) * stain;
                let grain_noise = (hash01(x as i64, y as i64, SEED ^ 2111) * 2.0 - 1.0) * grain * 0.08;
                let radial = ((xf - center_x).powi(2) + (yf - center_y).powi(2)).sqrt() / max_dist;
                let vignette_mask = clamp01(1.0 - vignette * radial.powf(1.7) * 0.24);
                // Each channel takes the noise terms with its own weights, then the vignette
                let channel = |value: f64, paper_k: f64, stain_k: f64| {
                    clamp_to_byte(
                        clamp01(
                            (value / 255.0 + paper_noise * paper_k + stain_mask * stain_k + grain_noise)
                                * vignette_mask,
                        ) * 255.0,
                    )
                };
                px(
                    channel(tone.r, 0.08, 0.06),
                    channel(tone.g, 0.1, 0.08),
                    channel(tone.b, 0.14, 0.1),
                    src.a,
                )
            })
        },
    )
}

fn datamosh_smear() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 9011;
    fx(
        "datamosh_smear",
        "Datamosh smear",
        "cpu",
        "Simulates digital datamoshing with smeared pixel blocks and channel splitting.",
        vec![
            eparam(
                "direction",
                "Direction",
                "Horizontal",
                &[("Horizontal", "Horizontal"), ("Vertical", "Vertical")],
            ),
            fslider("smear_amount", "Smear amount", 0.0, 100.0, 58.0),
            fslider("corruption", "Corruption", 0.0, 100.0, 36.0),
            islider("block_size", "Block size", 4.0, 64.0, 12.0),
            fslider("drift", "Drift", -100.0, 100.0, 24.0),
            fslider("channel_split", "Channel split", 0.0, 100.0, 25.0),
        ],
        |image, v, _| {
            let smear = clamp(n(v, "smear_amount"), 0.0, 100.0) / 100.0;
            let corruption = clamp(n(v, "corruption"), 0.0, 100.0) / 100.0;
            let block_size = clamp(n(v, "block_size"), 4.0, 64.0);
            let drift = clamp(n(v, "drift"), -100.0, 100.0);
            let channel_split = (clamp(n(v, "channel_split"), 0.0, 100.0) / 100.0) * 7.0;
            // Nothing to smear, corrupt or drift
            if smear <= 0.0001 && corruption <= 0.0001 && drift.abs() <= 0.0001 {
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image), height_of(image));
            let smear_distance = smear * block_size * 5.5;
            let horizontal = s(v, "direction") == "Horizontal";
            let mut data = vec![0u8; width * height * 4];
            // Number of lines (rows when horizontal, columns when vertical) and the length of each
            let (lines, length) = if horizontal {
                (height, width)
            } else {
                (width, height)
            };
            let block = block_size.max(1.0);
            let step = block_size as usize;
            // Every line is processed independently: a carry accumulates the smear and decays over uncorrupted blocks
            for line in 0..lines {
                let line_group = ((line as f64) / block).trunc() as i64;
                // The seed offset keeps the two directions' noise apart
                let line_noise = hash01(line_group, if horizontal { 7 } else { 11 }, SEED) * 2.0 - 1.0;
                let lf = line as f64;
                // Rows wobble with a sine and columns with a cosine of a different frequency and phase
                let base_shift = if horizontal {
                    ((lf * 0.09 + 0.4).sin() + line_noise * 1.15) * drift * 0.34
                } else {
                    ((lf * 0.07 + 1.1).cos() + line_noise * 1.2) * drift * 0.34
                };
                let mut carry = 0.0;
                // Walk the line block by block
                for block_start in (0..length).step_by(step.max(1)) {
                    let block_index = (block_start as f64 / block_size).trunc() as i64;
                    // The block trigger hashes the block along the scan direction
                    let trigger = if horizontal {
                        hash01(block_index, line_group, SEED ^ 313)
                    } else {
                        hash01(line_group, block_index, SEED ^ 919)
                    };
                    // A corrupted block adds a random push to the carry; the others let it fade
                    if trigger > 1.0 - corruption * 0.78 {
                        let sign = if horizontal {
                            hash01(block_index, line as i64, SEED ^ 743)
                        } else {
                            hash01(line as i64, block_index, SEED ^ 1597)
                        } * 2.0
                            - 1.0;
                        carry += sign * smear_distance * (0.35 + trigger);
                    } else {
                        carry *= 0.82;
                    }
                    let end = length.min(block_start + step);
                    // Every pixel of the block reads from the smeared position, with red and blue split sideways
                    for t in block_start..end {
                        let f = t as f64 - carry - base_shift;
                        let sample = |offset: f64| {
                            // The sampling position runs along the line: x for rows, y for columns
                            if horizontal {
                                bilinear_sample(image, f + offset, lf)
                            } else {
                                bilinear_sample(image, lf, f + offset)
                            }
                        };
                        let (sr, sg, sb) = (sample(channel_split), sample(0.0), sample(-channel_split));
                        // Row-major index of the target pixel in either direction
                        let o = if horizontal {
                            line * width + t
                        } else {
                            t * width + line
                        };
                        put_pixel(&mut data, o, px(sr.r, sg.g, sb.b, sg.a));
                    }
                }
            }
            new_image(width, height, data)
        },
    )
}

fn disposable_camera() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 1996;
    fx(
        "disposable_camera",
        "Disposable camera",
        "camera",
        "Simulates the look of a disposable film camera with flash, grain, and warmth.",
        vec![
            fslider("flash", "Flash", 0.0, 100.0, 55.0),
            fslider("softness", "Softness", 0.0, 24.0, 8.0),
            fslider("grain", "Grain", 0.0, 100.0, 24.0),
            fslider("vignette", "Vignette", 0.0, 100.0, 34.0),
            fslider("warmth", "Warmth", 0.0, 100.0, 42.0),
        ],
        |image, v, _| {
            let flash = clamp(n(v, "flash"), 0.0, 100.0) / 100.0;
            let softness = clamp(n(v, "softness"), 0.0, 24.0);
            let grain = clamp(n(v, "grain"), 0.0, 100.0) / 100.0;
            let vignette = clamp(n(v, "vignette"), 0.0, 100.0) / 100.0;
            let warmth = clamp(n(v, "warmth"), 0.0, 100.0) / 100.0;
            // Everything off: unchanged
            if flash <= 0.0001
                && softness <= 0.0001
                && grain <= 0.0001
                && vignette <= 0.0001
                && warmth <= 0.0001
            {
                // Nothing to apply, the picture comes back as it is
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image), height_of(image));
            let center_x = (width as f64 - 1.0) * 0.56;
            let center_y = (height as f64 - 1.0) * 0.44;
            let max_dist = (center_x * center_x + center_y * center_y).sqrt().max(1.0);
            // The soft version of the picture blends in a little (only when the radius is meaningful)
            let blurred = if softness > 0.01 {
                blurred_clamp(image, softness)?
            } else {
                image.clone()
            };
            let sigma_inv = 1.0 / (2.0 * (0.22 + flash * 0.2).powi(2)).max(0.0001);
            let softness_mix = (softness / 24.0) * 0.34;
            let contrast = 1.08 + flash * 0.16 + warmth * 0.08;
            generate_image(width, height, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let src = pixel_at(image, y * width + x);
                let soft = pixel_at(&blurred, y * width + x);
                let mut r = apply_contrast(lerp(unit(src.r), unit(soft.r), softness_mix), contrast);
                let mut g = apply_contrast(lerp(unit(src.g), unit(soft.g), softness_mix), contrast);
                let mut b = apply_contrast(lerp(unit(src.b), unit(soft.b), softness_mix), contrast);
                // The flash is a Gaussian hot spot slightly right of and above the centre, screened on top
                let dx = (xf - center_x) / (width as f64 - 1.0).max(1.0);
                let dy = (yf - center_y) / (height as f64 - 1.0).max(1.0);
                let flash_mask = flash * (-(dx * dx + dy * dy) * sigma_inv).exp();
                r = screen(r, flash_mask * (0.22 + warmth * 0.1));
                g = screen(g, flash_mask * 0.18);
                b = screen(b, flash_mask * (0.11 - warmth * 0.02));
                // Warmth pushes red/green up and blue down, more so under the flash
                if warmth > 0.0001 {
                    let warm_mix = warmth * (0.14 + flash_mask * 0.3);
                    r = lerp(r, (r + 0.22).min(1.0), warm_mix);
                    g = lerp(g, (g + 0.1).min(1.0), warm_mix * 0.75);
                    b = lerp(b, (b - 0.05).max(0.0), warm_mix * 0.7);
                }
                let radial = ((xf - (width as f64 - 1.0) * 0.5).powi(2)
                    + (yf - (height as f64 - 1.0) * 0.5).powi(2))
                .sqrt()
                    / max_dist;
                let vignette_mask = clamp01(1.0 - vignette * radial.powf(1.85) * 0.62);
                let noise = (hash01(x as i64, y as i64, SEED) * 2.0 - 1.0) * grain * 0.11;
                px(
                    clamp_to_byte(clamp01(r * vignette_mask + noise * 1.02) * 255.0),
                    clamp_to_byte(clamp01(g * vignette_mask + noise) * 255.0),
                    clamp_to_byte(clamp01(b * vignette_mask + noise * 0.92) * 255.0),
                    src.a,
                )
            })
        },
    )
}
