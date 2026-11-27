//! Filter batch 1, part A: AddNoise, Anaglyph3D, AnamorphicLensFlare, AnimeSpeedLines, Bevel, BlockGlitch, BloodSplash, Bloom,
//! BlueprintDrawing, Blur.
//!
//! Original: `ImageEffects/Filters/{AddNoise, Anaglyph3D, AnamorphicLensFlare, AnimeSpeedLines, Bevel, BlockGlitch, BloodSplash,
//! Bloom, BlueprintDrawing, Blur}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/pixel-filters-a.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        add_noise(),
        anaglyph_3d(),
        anamorphic_lens_flare(),
        anime_speed_lines(),
        bevel(),
        block_glitch(),
        blood_splash(),
        bloom(),
        blueprint_drawing(),
        blur(),
    ]
}

/// A seed from the context's random source (the original draws a new one per run).
pub(super) fn random_seed(context: &crate::effect::EffectContext) -> i64 {
    1 + (Rand::new(context).next() * 2_147_483_646.0).floor() as i64
}

/// Plain int clamp used by the noise effect (no rounding involved).
fn int_byte(value: i64) -> f64 {
    value.clamp(0, 255) as f64
}

fn add_noise() -> Arc<dyn ImageEffect> {
    fx(
        "add_noise",
        "Add noise",
        "spray_can",
        "Adds random noise to the image.",
        vec![fslider("amount", "Amount", 0.0, 100.0, 8.0)],
        |image, v, _| {
            let amount = clamp(n(v, "amount"), 0.0, 100.0);
            let amplitude = (amount * 1.27).round_ties_even() as i64;
            // No noise requested
            if amplitude <= 0 {
                return Ok(image.clone());
            }
            let seed = 1337u32.wrapping_mul(747_796_405);
            map_pixels(image, |c, i| {
                // Three independent noise values per pixel from chained hashes; C# int division truncates toward zero
                let mut h = mix_hash32((i as u32) ^ seed);
                let nr = (((h & 0xff) as i64 - 128) * amplitude) / 128;
                h = mix_hash32(h ^ 0x9e37_79b9);
                let ng = (((h & 0xff) as i64 - 128) * amplitude) / 128;
                h = mix_hash32(h ^ 0x85eb_ca6b);
                let nb = (((h & 0xff) as i64 - 128) * amplitude) / 128;
                px(
                    int_byte(c.r as i64 + nr),
                    int_byte(c.g as i64 + ng),
                    int_byte(c.b as i64 + nb),
                    c.a,
                )
            })
        },
    )
}

fn anaglyph_3d() -> Arc<dyn ImageEffect> {
    fx(
        "anaglyph_3d",
        "Anaglyph 3D",
        "glasses",
        "Simulates a retro anaglyph 3D stereoscopic effect.",
        vec![
            eparam(
                "mode",
                "Mode",
                "RedCyan",
                &[
                    ("Red / Cyan", "RedCyan"),
                    ("Amber / Blue", "AmberBlue"),
                    ("Green / Magenta", "GreenMagenta"),
                ],
            ),
            islider("separation_x", "Separation X", -100.0, 100.0, 10.0),
            islider("separation_y", "Separation Y", -100.0, 100.0, 0.0),
            fslider("ghost_reduction", "Ghost reduction", 0.0, 100.0, 45.0),
        ],
        |image, v, _| {
            let ghost = clamp(n(v, "ghost_reduction"), 0.0, 100.0) / 100.0;
            let (sep_x, sep_y) = (n(v, "separation_x"), n(v, "separation_y"));
            // No separation: the two eyes see the same picture
            if sep_x == 0.0 && sep_y == 0.0 {
                return Ok(image.clone());
            }
            let mode = s(v, "mode");
            let (half_x, half_y) = (sep_x * 0.5, sep_y * 0.5);
            let w = width_of(image);
            map_pixels(image, |_, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                let left = sample_clamped(image, x - half_x, y - half_y);
                let right = sample_clamped(image, x + half_x, y + half_y);
                let (lg, rg) = (luminance01(left), luminance01(right));
                // Each mode takes some channels from the left eye and some from the right eye, desaturated by the ghost reduction
                let (r, g, b) = match mode.as_str() {
                    "AmberBlue" => (
                        lerp(left.r / 255.0, lg, ghost * 0.85),
                        lerp(left.g / 255.0, lg, ghost * 0.5),
                        lerp(right.b / 255.0, rg, ghost),
                    ),
                    "GreenMagenta" => (
                        lerp(right.r / 255.0, rg, ghost * 0.85),
                        lerp(left.g / 255.0, lg, ghost),
                        lerp(right.b / 255.0, rg, ghost * 0.85),
                    ),
                    _ => (
                        lerp(left.r / 255.0, lg, ghost),
                        lerp(right.g / 255.0, rg, ghost * 0.9),
                        lerp(right.b / 255.0, rg, ghost),
                    ),
                };
                px(
                    clamp_to_byte(r * 255.0),
                    clamp_to_byte(g * 255.0),
                    clamp_to_byte(b * 255.0),
                    ((left.a + right.a) / 2.0).trunc(),
                )
            })
        },
    )
}

fn anamorphic_lens_flare() -> Arc<dyn ImageEffect> {
    fx(
        "anamorphic_lens_flare",
        "Anamorphic lens flare",
        "sparkle",
        "Adds cinematic horizontal lens flare streaks to bright areas.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 60.0),
            fslider("threshold", "Threshold", 0.0, 100.0, 72.0),
            fslider("streak_length", "Streak length", 0.0, 100.0, 55.0),
            fslider("warmth", "Warmth", 0.0, 100.0, 45.0),
            fslider("ghosting", "Ghosting", 0.0, 100.0, 35.0),
        ],
        |image, v, _| {
            let pct = |key: &str| clamp(n(v, key), 0.0, 100.0) / 100.0;
            let (intensity, threshold, streak_length, warmth, ghosting) = (
                pct("intensity"),
                pct("threshold"),
                pct("streak_length"),
                pct("warmth"),
                pct("ghosting"),
            );
            // No intensity: unchanged
            if intensity <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let (center_x, center_y) = ((w as f64 - 1.0) * 0.5, (h as f64 - 1.0) * 0.5);
            let sigma = 0.14 + streak_length * 0.22;
            let sigma_inv = 1.0 / (2.0 * sigma * sigma).max(0.0001);
            let max_offset = 10.0 + streak_length * 120.0;
            let steps = 5 + (streak_length * 4.0).round_ties_even() as i64;
            let lum = |c: Px| (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) / 255.0;
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                let y_norm = (y - center_y) / (h as f64 - 1.0).max(1.0);
                let streak_profile = 0.62 + 0.38 * (-(y_norm * y_norm) * sigma_inv).exp();
                // 1. Bright areas smear horizontally: weighted sum of thresholded luminance along the row
                let mut flare = 0.0;
                // Sample the row at offsets -steps..steps around the pixel
                for i in -steps..=steps {
                    let offset = (i as f64 / (steps as f64).max(1.0)) * max_offset;
                    let bright = clamp01(
                        (lum(sample_clamped(image, x + offset, y)) - threshold)
                            / (1.0 - threshold).max(0.0001),
                    );
                    flare += bright * (1.0 / (1.0 + (i as f64).abs() * 0.7));
                }
                // 2. A mirrored ghost of the bright areas
                let ghost_x = w as f64 - 1.0 - x + (x - center_x) * (0.4 + ghosting * 0.85);
                let ghost_threshold = threshold * 0.82;
                let ghost = clamp01(
                    (lum(sample_clamped(image, ghost_x, y)) - ghost_threshold)
                        / (1.0 - ghost_threshold).max(0.0001),
                ) * intensity
                    * ghosting
                    * 0.55
                    * streak_profile;
                let strength = flare * intensity * 0.12 * streak_profile;
                // 3. Warm streak colour and cooler ghost colour, screened over the picture
                let over_r = strength + ghost * lerp(0.88, 1.0, warmth);
                let over_g = strength * lerp(1.0, 0.86, warmth) + ghost * 0.82;
                let over_b = strength * lerp(1.0, 0.58, warmth) + ghost * lerp(1.0, 0.74, warmth);
                let blend = |base: f64, over: f64| 1.0 - (1.0 - base) * (1.0 - over.clamp(0.0, 1.0));
                px(
                    clamp_to_byte(blend(c.r / 255.0, over_r) * 255.0),
                    clamp_to_byte(blend(c.g / 255.0, over_g) * 255.0),
                    clamp_to_byte(blend(c.b / 255.0, over_b) * 255.0),
                    c.a,
                )
            })
        },
    )
}

fn anime_speed_lines() -> Arc<dyn ImageEffect> {
    fx(
        "anime_speed_lines",
        "Anime speed lines",
        "scan_line",
        "Overlays radial speed lines in a manga/anime style.",
        vec![
            fslider("density", "Density", 10.0, 100.0, 70.0),
            fslider("strength", "Strength", 0.0, 100.0, 65.0),
            fslider("focus_radius", "Focus radius", 0.0, 80.0, 18.0),
            fslider("center_x", "Center X", 0.0, 100.0, 50.0),
            fslider("center_y", "Center Y", 0.0, 100.0, 50.0),
            fslider("contrast", "Contrast", 0.0, 100.0, 35.0),
        ],
        |image, v, _| {
            let density = clamp(n(v, "density"), 10.0, 100.0) / 100.0;
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            let focus_radius = clamp(n(v, "focus_radius"), 0.0, 80.0) / 100.0;
            let contrast = clamp(n(v, "contrast"), 0.0, 100.0) / 100.0;
            // No strength: unchanged
            if strength <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let center_x = (clamp(n(v, "center_x"), 0.0, 100.0) / 100.0) * (w as f64 - 1.0);
            let center_y = (clamp(n(v, "center_y"), 0.0, 100.0) / 100.0) * (h as f64 - 1.0);
            let min_dim = w.min(h) as f64;
            let focus_px = min_dim * focus_radius;
            let feather_px = (min_dim * 0.22).max(8.0);
            let freq = 40.0 + density * 180.0;
            let seed = 9911;
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as f64, (p / w) as f64);
                // 1. Desaturate a little: more with higher contrast
                let gray = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
                let base_desat = 0.25 + contrast * 0.45;
                let (mut r, mut g, mut b) = (
                    lerp(c.r, gray, base_desat),
                    lerp(c.g, gray, base_desat),
                    lerp(c.b, gray, base_desat),
                );
                // 2. Lines are strongest outside the focus circle
                let (dx, dy) = (x - center_x, y - center_y);
                let dist = (dx * dx + dy * dy).sqrt();
                let radial_mask = smooth_step(focus_px, focus_px + feather_px, dist);
                // 3. Angular stripes with a little hashed jitter; bright and dark lines
                let theta = dy.atan2(dx);
                let band_phase = dist * 0.018
                    + hash01((dist * 0.12).trunc() as i64, (theta * 160.0).trunc() as i64, seed) * 0.85;
                let stripe = 0.5 + 0.5 * (theta * freq + band_phase).sin();
                let line_mask = radial_mask * strength;
                let bright_mix = stripe.powf(36.0) * line_mask * 0.92;
                let dark_mix = (1.0 - stripe).powf(30.0) * line_mask * 0.58;
                r = lerp(lerp(r, 255.0, bright_mix), 0.0, dark_mix);
                g = lerp(lerp(g, 255.0, bright_mix), 0.0, dark_mix);
                b = lerp(lerp(b, 255.0, bright_mix), 0.0, dark_mix);
                px(r, g, b, c.a)
            })
        },
    )
}

/// Original: BuildEdgeWeights — 1 at the edge falling to 0 at `size` pixels in (smoothstep).
fn build_edge_weights(length: usize, size: f64, from_start: bool) -> Vec<f64> {
    (0..length)
        .map(|i| {
            // Distance from the edge the weights start at (the far edge counts backwards)
            let distance = if from_start {
                i as f64
            } else {
                length as f64 - 1.0 - i as f64
            };
            // Farther than `size` from the edge: no weight
            if distance < 0.0 || distance >= size {
                0.0
            } else {
                1.0 - smooth_step(0.0, size, distance)
            }
        })
        .collect()
}

/// Original: SampleAlpha — bilinear alpha sample with clamped coordinates, 0..1.
fn sample_alpha(image: &RgbaImage, x: f64, y: f64) -> f64 {
    // 1. The four neighbouring pixels of the (clamped) position
    let (right, bottom) = (f64::from(image.width()) - 1.0, f64::from(image.height()) - 1.0);
    let (cx, cy) = (clamp(x, 0.0, right), clamp(y, 0.0, bottom));
    let (x0, y0) = (cx.floor(), cy.floor());
    // The second neighbour is the next pixel, or the edge pixel at the border
    let x1 = if x0 < right { x0 + 1.0 } else { right };
    // Same for the row
    let y1 = if y0 < bottom { y0 + 1.0 } else { bottom };
    let w = width_of(image);
    // Alpha of the pixel at integer coordinates
    let alpha = |xx: f64, yy: f64| pixel_at(image, yy as usize * w + xx as usize).a;
    // 2. Blend the two rows horizontally, then vertically
    let top = lerp(alpha(x0, y0), alpha(x1, y0), cx - x0);
    let lower = lerp(alpha(x0, y1), alpha(x1, y1), cx - x0);
    lerp(top, lower, cy - y0) / 255.0
}

fn bevel() -> Arc<dyn ImageEffect> {
    fx(
        "bevel",
        "Bevel",
        "layers_2",
        "Adds a beveled edge effect with highlights and shadows.",
        vec![
            islider("size", "Size", 1.0, 40.0, 10.0),
            fslider("strength", "Strength", 0.0, 100.0, 70.0),
            fslider("light_angle", "Light angle", 0.0, 360.0, 225.0),
            cparam("highlight_color", "Highlight color", [255, 255, 255, 217]),
            cparam("shadow_color", "Shadow color", [0, 0, 0, 176]),
        ],
        |image, v, _| {
            let size = clamp(n(v, "size"), 1.0, 40.0);
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            let (highlight, shadow) = (col(v, "highlight_color"), col(v, "shadow_color"));
            // Nothing visible
            if strength <= 0.0 || (highlight.a == 0.0 && shadow.a == 0.0) {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let has_transparent = (0..w * h).any(|p| pixel_at(image, p).a != 255.0);
            let angle = n(v, "light_angle") * std::f64::consts::PI / 180.0;
            let (dir_x, dir_y) = (angle.cos(), angle.sin());
            let sample_count = clamp(size, 1.0, 12.0) as usize;
            // Sample offsets along the light direction and their falling weights
            let mut offsets = Vec::new();
            let mut weights = Vec::new();
            let mut weight_sum = 0.0;
            // Offsets and weights along the light direction
            for i in 0..sample_count {
                let t = (i as f64 + 1.0) / sample_count as f64;
                offsets.push(t * size);
                weights.push(1.0 - t * 0.72);
                weight_sum += 1.0 - t * 0.72;
            }
            let (highlight_alpha, shadow_alpha) = (highlight.a / 255.0, shadow.a / 255.0);
            let (left, right) = (
                build_edge_weights(w, size, true),
                build_edge_weights(w, size, false),
            );
            let (top, bottom) = (
                build_edge_weights(h, size, true),
                build_edge_weights(h, size, false),
            );
            let off_x: Vec<f64> = offsets.iter().map(|o| (dir_x * o).round_ties_even()).collect();
            let off_y: Vec<f64> = offsets.iter().map(|o| (dir_y * o).round_ties_even()).collect();
            map_pixels(image, |c, p| {
                // Fully transparent pixels stay as they are
                if c.a == 0.0 {
                    return c;
                }
                let (x, y) = (p % w, p / w);
                let original_alpha = c.a / 255.0;
                let (lw, rw, tw, bw) = (left[x], right[x], top[y], bottom[y]);
                // 1. Response of the image border to the light direction
                let bound_response = lw * -dir_x + rw * dir_x + tw * -dir_y + bw * dir_y;
                let mut edge_presence =
                    clamp01(lw.max(rw).max(tw.max(bw)) + (lw + rw + tw + bw).min(1.0) * 0.35);
                let mut response = bound_response * 0.95;
                // 2. Transparent regions have their own edges: compare alpha toward and away from the light
                if has_transparent {
                    let (mut alpha_response, mut alpha_presence) = (0.0, 0.0);
                    // Weighted alpha differences along the light direction
                    for i in 0..sample_count {
                        let (dx, dy) = (off_x[i], off_y[i]);
                        let delta = sample_alpha(image, x as f64 - dx, y as f64 - dy)
                            - sample_alpha(image, x as f64 + dx, y as f64 + dy);
                        alpha_response += delta * weights[i];
                        alpha_presence += delta.abs() * weights[i];
                    }
                    alpha_response /= weight_sum;
                    alpha_presence = clamp01((alpha_presence / weight_sum) * 1.45);
                    response += alpha_response * 1.25;
                    edge_presence = clamp01(edge_presence.max(alpha_presence));
                }
                let highlight_mix = clamp01(response.max(0.0) * 1.55 * strength)
                    * edge_presence
                    * highlight_alpha
                    * original_alpha;
                let shadow_mix = clamp01((-response).max(0.0) * 1.55 * strength)
                    * edge_presence
                    * shadow_alpha
                    * original_alpha;
                let (mut red, mut green, mut blue) = (c.r, c.g, c.b);
                // 3. Shadow first, then highlight, then a small brightness lift
                if shadow_mix > 0.0 {
                    red = lerp(red, shadow.r, shadow_mix);
                    green = lerp(green, shadow.g, shadow_mix);
                    blue = lerp(blue, shadow.b, shadow_mix);
                }
                // The highlight is skipped when it has no weight
                if highlight_mix > 0.0 {
                    red = lerp(red, highlight.r, highlight_mix);
                    green = lerp(green, highlight.g, highlight_mix);
                    blue = lerp(blue, highlight.b, highlight_mix);
                }
                let lift = (highlight_mix - shadow_mix) * 26.0 * strength;
                px(red + lift, green + lift, blue + lift, c.a)
            })
        },
    )
}

fn block_glitch() -> Arc<dyn ImageEffect> {
    fx(
        "block_glitch",
        "Block glitch / Databending",
        "cpu",
        "Simulates digital glitch artifacts with displaced color blocks.",
        vec![
            islider("block_count", "Block count", 1.0, 240.0, 36.0),
            islider("min_block_width", "Min block width", 4.0, 400.0, 24.0),
            islider("max_block_width", "Max block width", 4.0, 900.0, 200.0),
            islider("min_block_height", "Min block height", 2.0, 200.0, 6.0),
            islider("max_block_height", "Max block height", 2.0, 500.0, 50.0),
            islider("max_displacement", "Max displacement", 0.0, 500.0, 50.0),
            islider("channel_shift", "Channel shift", 0.0, 64.0, 4.0),
            fslider("noise_amount", "Noise amount", 0.0, 100.0, 10.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image) as i64, height_of(image) as i64);
            let block_count = clamp(n(v, "block_count"), 1.0, 240.0) as i64;
            let min_w = clamp(n(v, "min_block_width"), 4.0, 400.0);
            let max_w = clamp(n(v, "max_block_width"), min_w, 900.0) as i64;
            let min_h = clamp(n(v, "min_block_height"), 2.0, 200.0);
            let max_h = clamp(n(v, "max_block_height"), min_h, 500.0) as i64;
            let (min_w, min_h) = (min_w as i64, min_h as i64);
            let max_shift = clamp(n(v, "max_displacement"), 0.0, 500.0) as i64;
            let channel_shift = clamp(n(v, "channel_shift"), 0.0, 64.0) as i64;
            let noise = clamp(n(v, "noise_amount"), 0.0, 100.0) / 100.0;
            let mut dst = image.data().to_vec();
            // The generator is seeded like the original, so the same blocks appear
            let mut random = DotNetRandom::new(1945);
            let at = |x: i64, y: i64| pixel_clamped(image, x, y);
            // Each glitch block: a random rectangle filled from a displaced position with shifted red and blue channels
            for _ in 0..block_count {
                let bw = random.next_range(min_w, max_w + 1);
                let bh = random.next_range(min_h, max_h + 1);
                let x = random.next_range(0, (w - 1).max(1));
                let y = random.next_range(0, (h - 1).max(1));
                let (right, bottom) = (w.min(x + bw), h.min(y + bh));
                // An empty block consumes no more random numbers
                if right <= x || bottom <= y {
                    continue;
                }
                let dx = random.next_range(-max_shift, max_shift + 1);
                let sixth = max_shift / 6;
                let dy = random.next_range(-sixth.max(1), (sixth + 1).max(2));
                let red_shift = random.next_range(-channel_shift, channel_shift + 1);
                let blue_shift = random.next_range(-channel_shift, channel_shift + 1);
                // Every pixel of the block
                for py in y..bottom {
                    for pxl in x..right {
                        let sx = (pxl + dx).clamp(0, w - 1);
                        let sy = (py + dy).clamp(0, h - 1);
                        let base = at(sx, sy);
                        let r_color = at((sx + red_shift).clamp(0, w - 1), sy);
                        let b_color = at((sx - blue_shift).clamp(0, w - 1), sy);
                        // Optional per-channel noise (three random numbers each time)
                        let mut noise_value = || {
                            // Without noise the generator is not advanced
                            if noise > 0.0 {
                                (random.next_double() * 2.0 - 1.0) * noise * 48.0
                            } else {
                                0.0
                            }
                        };
                        let (nr, ng, nb) = (noise_value(), noise_value(), noise_value());
                        put_pixel(
                            &mut dst,
                            (py * w + pxl) as usize,
                            px(r_color.r + nr, base.g + ng, b_color.b + nb, base.a),
                        );
                    }
                }
            }
            new_image(w as usize, h as usize, dst)
        },
    )
}

/// Original: SampleDroplet — soft round blob with a hashed irregular radius.
fn sample_droplet(x: f64, y: f64, cx: f64, cy: f64, radius: f64, seed: i64) -> f64 {
    let dist = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
    let edge_noise = hash01((cx * 0.25).trunc() as i64, (cy * 0.25).trunc() as i64, seed);
    let irregular = radius * (0.78 + edge_noise * 0.34);
    1.0 - smooth_step(irregular * 0.22, irregular, dist)
}

fn sample_splash_mask(x: f64, y: f64, cell: f64, radius: f64, density: f64, seed: i64) -> f64 {
    let (cell_x, cell_y) = ((x / cell).floor() as i64, (y / cell).floor() as i64);
    let mut strongest: f64 = 0.0;
    // Look at the 3x3 cells around the pixel
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (nx, ny) = (cell_x + ox, cell_y + oy);
            // Only some cells hold a splash
            if hash01(nx, ny, seed) > density {
                continue;
            }
            let center_x = (nx as f64 + hash01(nx, ny, seed ^ 157)) * cell;
            let center_y = (ny as f64 + hash01(nx, ny, seed ^ 389)) * cell;
            let local_radius = radius * (0.48 + hash01(nx, ny, seed ^ 701) * 0.92);
            strongest = strongest.max(sample_droplet(x, y, center_x, center_y, local_radius, seed ^ 911));
            // Up to three satellite droplets around the main one
            for i in 0..3i64 {
                let chance = hash01(nx * 17 + i, ny * 19 - i, seed ^ 1237);
                // Most cells skip some satellites
                if chance > 0.82 {
                    continue;
                }
                let angle = hash01(nx * 23 + i, ny * 29 + i, seed ^ 1601) * std::f64::consts::PI * 2.0;
                let orbit = local_radius * (0.32 + hash01(nx * 31 + i, ny * 37 + i, seed ^ 1907) * 1.12);
                let sat_x = center_x + angle.cos() * orbit;
                let sat_y = center_y + angle.sin() * orbit * (0.72 + chance * 0.55);
                strongest = strongest.max(sample_droplet(
                    x,
                    y,
                    sat_x,
                    sat_y,
                    local_radius * (0.16 + chance * 0.32),
                    seed ^ (2401 + i),
                ));
            }
        }
    }
    strongest
}

fn sample_droplet_field(x: f64, y: f64, cell: f64, radius: f64, density: f64, seed: i64) -> f64 {
    let (cell_x, cell_y) = ((x / cell).floor() as i64, (y / cell).floor() as i64);
    let mut strongest: f64 = 0.0;
    // Look at the 3x3 cells around the pixel
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (nx, ny) = (cell_x + ox, cell_y + oy);
            // Only some cells hold a droplet
            if hash01(nx, ny, seed) > density {
                continue;
            }
            let center_x = (nx as f64 + hash01(nx, ny, seed ^ 223)) * cell;
            let center_y = (ny as f64 + hash01(nx, ny, seed ^ 521)) * cell;
            let r = radius * (0.65 + hash01(nx, ny, seed ^ 883) * 0.9);
            strongest = strongest.max(sample_droplet(x, y, center_x, center_y, r, seed ^ 1291));
        }
    }
    strongest
}

#[allow(clippy::too_many_arguments)]
fn sample_drip_mask(
    x: f64,
    y: f64,
    height: f64,
    cell_width: f64,
    probability: f64,
    drip_length: f64,
    spread: f64,
    seed: i64,
) -> f64 {
    let column = (x / cell_width).floor() as i64;
    let mut strongest: f64 = 0.0;
    // The two columns on each side can reach into this pixel
    for c in column - 2..=column + 2 {
        // Only some columns have a drip
        if hash01(c, 0, seed) > probability {
            continue;
        }
        let base_x = (c as f64 + hash01(c, 1, seed ^ 191)) * cell_width;
        let start_y = hash01(c, 2, seed ^ 487) * height * 0.58;
        let length = (0.12 + drip_length * 0.9) * (0.36 + hash01(c, 3, seed ^ 761) * 0.88) * height;
        let thickness = (1.15 + spread * 3.8) * (0.68 + hash01(c, 4, seed ^ 1033) * 0.85);
        let dy = y - start_y;
        // Above the start or below the end of the drip
        if dy < 0.0 || dy > length {
            continue;
        }
        let sway = (hash01(c, 5, seed ^ 1327) * 2.0 - 1.0) * spread * 5.5;
        let frequency = 0.012 + hash01(c, 6, seed ^ 1607) * 0.035;
        let phase = hash01(c, 7, seed ^ 1931) * std::f64::consts::PI * 2.0;
        let lane_x = base_x + (dy * frequency + phase).sin() * sway + dy * sway * 0.018;
        let line = 1.0 - smooth_step(thickness * 0.45, thickness, (x - lane_x).abs());
        // Outside the lane
        if line <= 0.0 {
            continue;
        }
        let fade = 1.0 - smooth_step(0.0, length, dy);
        let drip = line * (0.48 + 0.52 * fade);
        let tip_dist = ((x - lane_x).powi(2) + (y - (start_y + length)).powi(2) * 0.52).sqrt();
        let tip = 1.0 - smooth_step(thickness * 0.24, thickness * 1.75, tip_dist);
        let shoulder_dist = ((x - base_x).powi(2) + (y - start_y).powi(2) * 0.7).sqrt();
        let shoulder = 1.0 - smooth_step(thickness * 0.2, thickness * 1.9, shoulder_dist);
        strongest = strongest.max(drip.max((tip * 0.92).max(shoulder * 0.38)));
    }
    strongest
}

fn blood_splash() -> Arc<dyn ImageEffect> {
    fx(
        "blood_splash",
        "Blood splash",
        "droplet",
        "Overlays procedural blood splash and drip effects.",
        vec![
            fslider("splash_amount", "Splash amount", 0.0, 100.0, 52.0),
            fslider("drip_length", "Drip length", 0.0, 100.0, 48.0),
            fslider("spread", "Spread", 0.0, 100.0, 42.0),
            fslider("darkness", "Darkness", 0.0, 100.0, 58.0),
            fslider("wet_shine", "Wet shine", 0.0, 100.0, 30.0),
        ],
        |image, v, context| {
            let pct = |key: &str| clamp(n(v, key), 0.0, 100.0) / 100.0;
            let (splash_amount, drip_length, spread, darkness, wet_shine) = (
                pct("splash_amount"),
                pct("drip_length"),
                pct("spread"),
                pct("darkness"),
                pct("wet_shine"),
            );
            // No splashes requested
            if splash_amount <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            // The original draws a new random seed on every run; the context's random source stands in for it
            let seed = random_seed(context);
            let splash_cell = 18.0 + (1.0 - spread) * 20.0;
            let splash_radius = 5.5 + spread * 15.5;
            let splash_density = 0.025 + splash_amount * 0.16;
            let spray_cell = 10.0 + (1.0 - spread) * 10.0;
            let spray_radius = 0.85 + spread * 2.5;
            let spray_density = 0.035 + splash_amount * 0.22;
            let drip_cell = 16.0 + (1.0 - spread) * 18.0;
            let drip_probability = 0.08 + splash_amount * 0.26;
            map_pixels(image, |c, p| {
                let (xi, yi) = ((p % w) as i64, (p / w) as i64);
                let (x, y) = (xi as f64, yi as f64);
                let (mut r, mut g, mut b) = (c.r, c.g, c.b);
                let splash = sample_splash_mask(x, y, splash_cell, splash_radius, splash_density, seed ^ 991);
                let spray = sample_droplet_field(x, y, spray_cell, spray_radius, spray_density, seed ^ 2081);
                let drips = sample_drip_mask(
                    x,
                    y,
                    h as f64,
                    drip_cell,
                    drip_probability,
                    drip_length,
                    spread,
                    seed ^ 4201,
                );
                let mist = hash01(xi, yi, seed ^ 6311).powf(24.0) * splash_amount * (0.18 + spread * 0.45);
                let mask = clamp(
                    splash * 0.98 + spray * 0.58 + drips * 0.88 + mist * 0.32,
                    0.0,
                    1.0,
                ) * (0.52 + splash_amount * 0.48);
                // Blood only where the mask is visible
                if mask > 0.0001 {
                    let clot = (splash - 0.32).max(0.0) * (0.85 + darkness * 0.35);
                    let pooled = clot.max(drips * 0.28);
                    let dark_mix = clamp(darkness * 0.72 + pooled * 0.55, 0.0, 1.0);
                    let coverage = clamp(mask + splash * 0.12, 0.0, 1.0);
                    r = lerp(r, lerp(198.0, 78.0, dark_mix), coverage);
                    g = lerp(g, lerp(24.0, 6.0, dark_mix), coverage);
                    b = lerp(b, lerp(26.0, 10.0, dark_mix), coverage);
                    let absorb = clamp(pooled * 0.24 + darkness * mask * 0.16, 0.0, 0.42);
                    r *= 1.0 - absorb * 0.18;
                    g *= 1.0 - absorb * 0.34;
                    b *= 1.0 - absorb * 0.38;
                    // Wet shine: bright speckles on the thick parts
                    if wet_shine > 0.0001 {
                        let shine_noise =
                            hash01((x * 0.28).trunc() as i64, (y * 0.28).trunc() as i64, seed ^ 7607);
                        let thick = splash.max(drips);
                        let shine = smooth_step(0.76, 0.985, shine_noise)
                            * smooth_step(0.22, 0.82, thick)
                            * wet_shine
                            * (0.25 + 0.75 * thick);
                        // Only noticeable shine is applied
                        if shine > 0.0001 {
                            r = lerp(r, 255.0, shine * 0.24);
                            g = lerp(g, 132.0, shine * 0.2);
                            b = lerp(b, 122.0, shine * 0.14);
                        }
                    }
                }
                px(r, g, b, c.a)
            })
        },
    )
}

fn bloom() -> Arc<dyn ImageEffect> {
    fx(
        "bloom",
        "Bloom",
        "sparkle",
        "Adds a soft glow bloom effect to bright areas.",
        vec![
            fslider("threshold", "Threshold", 0.0, 100.0, 65.0),
            fslider("soft_knee", "Soft knee", 0.0, 100.0, 35.0),
            fslider("radius", "Radius", 1.0, 100.0, 24.0),
            fslider("intensity", "Intensity", 0.0, 200.0, 85.0),
        ],
        |image, v, _| {
            let threshold = clamp(n(v, "threshold"), 0.0, 100.0) / 100.0;
            let soft_knee = clamp(n(v, "soft_knee"), 0.0, 100.0) / 100.0;
            let radius = clamp(n(v, "radius"), 1.0, 100.0);
            let intensity = clamp(n(v, "intensity"), 0.0, 200.0) / 100.0;
            // No intensity: unchanged
            if intensity <= 0.0 {
                return Ok(image.clone());
            }
            let half_knee = soft_knee * 0.5;
            let low = clamp(threshold - half_knee, 0.0, 1.0);
            let high = clamp(threshold + half_knee, 0.0, 1.0);
            // 1. Bright pass: pixels above the threshold (soft knee) keep their colour scaled by a gain
            let bright = map_pixels(image, |c, _| {
                let lum = (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) / 255.0;
                // Soft knee: smooth ramp between the two edges; no knee: a hard threshold
                let mask = if soft_knee > 0.0 {
                    smooth_step(low, high, lum)
                } else if lum >= threshold {
                    1.0
                } else {
                    0.0
                };
                // Below the knee nothing passes
                if mask <= 0.0 {
                    return TRANSPARENT;
                }
                let gain = mask * (0.35 + 0.65 * lum);
                px(c.r * gain, c.g * gain, c.b * gain, c.a * gain)
            })?;
            // 2. Blur it and screen it back over the picture
            let blurred = blurred_clamp(&bright, radius)?;
            let channel = |source: f64, bloom_channel: f64| -> f64 {
                let s = source / 255.0;
                let glow = (bloom_channel / 255.0) * intensity;
                let mut screened = 1.0 - (1.0 - s) * (1.0 - glow.clamp(0.0, 1.0));
                // Intensities above 1 add a little extra
                if glow > 1.0 {
                    screened += (glow - 1.0) * 0.4;
                }
                screened * 255.0
            };
            map_pixels(image, |c, p| {
                let o = pixel_at(&blurred, p);
                px(channel(c.r, o.r), channel(c.g, o.g), channel(c.b, o.b), c.a)
            })
        },
    )
}

fn blueprint_drawing() -> Arc<dyn ImageEffect> {
    fx(
        "blueprint_drawing",
        "Blueprint drawing",
        "drafting_compass",
        "Transforms the image into a blueprint-style drawing.",
        vec![
            fslider("line_strength", "Line strength", 0.0, 100.0, 75.0),
            fslider("detail", "Detail", 0.0, 100.0, 45.0),
            fslider("grid_intensity", "Grid intensity", 0.0, 100.0, 30.0),
            fslider("texture", "Texture", 0.0, 100.0, 25.0),
            fslider("glow", "Glow", 0.0, 100.0, 35.0),
        ],
        |image, v, context| {
            let pct = |key: &str| clamp(n(v, key), 0.0, 100.0) / 100.0;
            let (line_strength, detail, grid, texture, glow) = (
                pct("line_strength"),
                pct("detail"),
                pct("grid_intensity"),
                pct("texture"),
                pct("glow"),
            );
            let seed = random_seed(context);
            let (w, h) = (width_of(image), height_of(image));
            let (right, bottom) = (w - 1, h - 1);
            let (center_x, center_y) = (right as f64 * 0.5, bottom as f64 * 0.5);
            // Grid spacing grows from 10 to 30 pixels as the detail falls
            let inv_spacing = 1.0 / (10.0 + (1.0 - detail) * 20.0);
            // Luminance of every pixel, read many times by the gradient
            let lum: Vec<f64> = (0..w * h)
                .map(|i| luminance(pixel_at(image, i)) / 255.0)
                .collect();
            map_pixels(image, |c, index| {
                let (x, y) = (index % w, index / w);
                // Neighbour columns and rows, clamped at the picture border
                let x_left = x.saturating_sub(1);
                // Right neighbour stays on the edge column
                let x_right = if x < right { x + 1 } else { right };
                let y_up = y.saturating_sub(1);
                // Lower neighbour stays on the last row
                let y_down = if y < bottom { y + 1 } else { bottom };
                // 1. Edge strength from the luminance gradient, plus a tonal line for dark areas
                let grad_x = (lum[y * w + x_right] - lum[y * w + x_left]).abs();
                let grad_y = (lum[y_down * w + x] - lum[y_up * w + x]).abs();
                let edge = clamp((grad_x + grad_y) * (1.7 + line_strength * 2.4), 0.0, 1.0);
                let tonal_line = (1.0 - lum[index]).powf(0.65 + (1.0 - detail) * 1.5) * (0.2 + detail * 0.35);
                let line_mask = clamp(edge * (0.72 + line_strength * 0.75) + tonal_line, 0.0, 1.0);
                // 2. Paper: vignetted blue base, grid lines and fine noise
                let nx = x as f64 / (right as f64).max(1.0);
                let ny = y as f64 / (bottom as f64).max(1.0);
                let dist = (((x as f64 - center_x) / (right as f64).max(1.0)).powi(2)
                    + ((y as f64 - center_y) / (bottom as f64).max(1.0)).powi(2))
                .sqrt();
                let base_shade = 0.42 + 0.38 * (1.0 - smooth_step(0.35, 0.95, dist));
                let gx = x as f64 * inv_spacing;
                let gy = y as f64 * inv_spacing;
                let grid_x = (gx - gx.round_ties_even()).abs();
                let grid_y = (gy - gy.round_ties_even()).abs();
                let grid_line = clamp((1.0 - grid_x * 18.0).max(1.0 - grid_y * 18.0), 0.0, 1.0) * grid * 0.45;
                let noise_a =
                    (hash01((nx * 1024.0).trunc() as i64, (ny * 1024.0).trunc() as i64, seed) * 2.0 - 1.0)
                        * texture;
                let noise_b = (hash01(
                    (nx * 320.0).trunc() as i64,
                    (ny * 320.0).trunc() as i64,
                    seed ^ 431,
                ) * 2.0
                    - 1.0)
                    * texture
                    * 0.6;
                let paper = (noise_a + noise_b) * 12.0;
                let br = 10.0 + 12.0 * base_shade + 16.0 * grid_line + paper;
                let bg = 52.0 + 46.0 * base_shade + 28.0 * grid_line + paper;
                let bb = 122.0 + 88.0 * base_shade + 46.0 * grid_line + paper;
                // 3. White lines with a cyan glow on the edges
                let glow_mix = line_mask * (0.55 + glow * 0.45);
                let cyan_edge = line_mask * glow * 0.28;
                px(
                    lerp(lerp(br, 230.0, glow_mix), 136.0, cyan_edge),
                    lerp(lerp(bg, 242.0, glow_mix), 224.0, cyan_edge),
                    lerp(lerp(bb, 255.0, glow_mix), 255.0, cyan_edge),
                    c.a,
                )
            })
        },
    )
}

fn blur() -> Arc<dyn ImageEffect> {
    fx(
        "blur",
        "Blur",
        "focus",
        "Applies a blur effect.",
        vec![islider("radius", "Radius", 1.0, 200.0, 10.0)],
        |image, v, _| {
            let radius = n(v, "radius");
            // No radius: unchanged
            if radius <= 0.0 {
                return Ok(image.clone());
            }
            // The edge pixels are extended by twice the radius so the border does not fade; sigma equals the radius
            let padding = (radius * 2.0) as usize;
            crop_padding(
                &blur_image(&pad_clamped(image, padding)?, radius, radius)?,
                padding,
            )
        },
    )
}
