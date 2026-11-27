//! Filter batch 3, part C: LiquidGlass, LiquidMercury, LuminanceContourLines.
//!
//! Original: `ImageEffects/Filters/{LiquidGlass, LiquidMercury, LuminanceContourLines}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-h.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![liquid_glass(), liquid_mercury(), luminance_contour_lines()]
}

/// Luminance of the pixel at (x, y) in 0..1.
fn lum01_at(image: &RgbaImage, x: usize, y: usize) -> f64 {
    let c = pixel_at(image, y * width_of(image) + x);
    luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
}

const GLASS_SEED: i64 = 9421;

fn liquid_glass() -> Arc<dyn ImageEffect> {
    fx(
        "liquid_glass",
        "Liquid glass",
        "glass_water",
        "Distorts the image as if viewed through liquid glass.",
        vec![
            fslider("distortion", "Distortion", 0.0, 35.0, 9.0),
            fslider("refraction", "Refraction", 0.0, 100.0, 45.0),
            islider("chroma_shift", "Chroma shift", 0.0, 8.0, 1.0),
            fslider("gloss", "Gloss", 0.0, 100.0, 40.0),
            fslider("flow_scale", "Flow scale", 40.0, 220.0, 100.0),
        ],
        |image, v, _| {
            let distortion = clamp(n(v, "distortion"), 0.0, 35.0);
            let refraction = clamp(n(v, "refraction"), 0.0, 100.0) / 100.0;
            let chroma = clamp(n(v, "chroma_shift"), 0.0, 8.0);
            let gloss = clamp(n(v, "gloss"), 0.0, 100.0) / 100.0;
            let flow_scale = clamp(n(v, "flow_scale"), 40.0, 220.0) / 100.0;
            // Nothing to do
            if distortion <= 0.0 && refraction <= 0.0 && chroma <= 0.0 && gloss <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let freq_x = 0.072 / flow_scale;
            let freq_y = 0.061 / flow_scale;
            generate_image(w, h, |x, y| {
                let y_top = y.saturating_sub(1);
                // Neighbours below and right stay inside the picture
                let y_bottom = if y + 1 < h { y + 1 } else { h - 1 };
                let x_left = x.saturating_sub(1);
                // (right neighbour)
                let x_right = if x + 1 < w { x + 1 } else { w - 1 };
                let (xf, yf) = (x as f64, y as f64);
                // Three waves, phase-shifted by blocky (18 px) noise, give the flowing offset
                let cell_noise = hash01((x / 18) as i64, (y / 18) as i64, GLASS_SEED) * 2.0 - 1.0;
                let wave1 =
                    (xf * freq_x + yf * (freq_y * 0.45) + cell_noise * 2.4 + GLASS_SEED as f64 * 0.001).sin();
                let wave2 = (xf * (freq_x * 0.58) - yf * (freq_y * 1.12) + cell_noise * 1.7).cos();
                let wave3 = ((xf + yf) * (freq_x * 0.62) + cell_noise * 3.1).sin();
                let mut offset_x = distortion * (0.52 * wave1 + 0.26 * wave3);
                let mut offset_y = distortion * (0.46 * wave2 - 0.22 * wave3);
                // Refraction: edges bend the sample position more, following the luminance gradient
                if refraction > 0.0 {
                    let grad_x = lum01_at(image, x_right, y) - lum01_at(image, x_left, y);
                    let grad_y = lum01_at(image, x, y_bottom) - lum01_at(image, x, y_top);
                    let edge_boost = 1.0 + (grad_x * grad_x + grad_y * grad_y).sqrt() * 3.2 * refraction;
                    offset_x = offset_x * edge_boost + grad_x * refraction * distortion * 3.0;
                    offset_y = offset_y * edge_boost + grad_y * refraction * distortion * 3.0;
                }
                let (sample_x, sample_y) = (xf + offset_x, yf + offset_y);
                let (mut r, mut g, mut b, a);
                // Chromatic shift reads red and blue a little to either side of green
                if chroma > 0.0 {
                    let shift = chroma * 0.75;
                    r = bilinear_sample(image, sample_x + shift, sample_y - shift * 0.15).r;
                    let sg = bilinear_sample(image, sample_x, sample_y);
                    g = sg.g;
                    a = sg.a;
                    b = bilinear_sample(image, sample_x - shift, sample_y + shift * 0.15).b;
                } else {
                    let sample = bilinear_sample(image, sample_x, sample_y);
                    (r, g, b, a) = (sample.r, sample.g, sample.b, sample.a);
                }
                // Refraction also blurs a little
                if refraction > 0.0 {
                    let n1 = bilinear_sample(image, sample_x + 1.0, sample_y);
                    let n2 = bilinear_sample(image, sample_x - 1.0, sample_y);
                    let n3 = bilinear_sample(image, sample_x, sample_y + 1.0);
                    let n4 = bilinear_sample(image, sample_x, sample_y - 1.0);
                    let blur_mix = 0.06 + 0.18 * refraction;
                    r = lerp(r, (n1.r + n2.r + n3.r + n4.r) * 0.25, blur_mix);
                    g = lerp(g, (n1.g + n2.g + n3.g + n4.g) * 0.25, blur_mix);
                    b = lerp(b, (n1.b + n2.b + n3.b + n4.b) * 0.25, blur_mix);
                }
                // Gloss: highlights where the waves cancel, plus a streak and bright areas
                let ridge = (wave1 - wave2).abs();
                let micro = wave3.abs();
                let spec = (1.0 - ridge * 1.35).max(0.0).powf(6.0);
                let streak = (1.0 - micro * 1.55).max(0.0).powf(4.0);
                let luminance_now = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
                let highlight = gloss * (spec * 0.62 + streak * 0.24 + luminance_now.powf(2.8) * 0.14);
                r += highlight * 88.0;
                g += highlight * 102.0;
                b += highlight * 126.0;
                let tint = (0.04 + 0.1 * refraction) * (0.4 + 0.6 * gloss);
                px(
                    lerp(r, r + 6.0, tint),
                    lerp(g, g + 12.0, tint),
                    lerp(b, b + 22.0, tint),
                    a,
                )
            })
        },
    )
}

/// Original: SampleEnvironment — a procedural sky the surface reflects, 0..1.
fn sample_environment(u: f64, v: f64) -> f64 {
    let wave_a = (u * 11.5 + v * 2.1 + 0.7).sin();
    let wave_b = (u * 18.5 - v * 8.2 - 1.1).cos();
    let wave_c = ((u * 0.82 + v * 1.28) * 12.0 + 2.6).sin();
    (wave_a * 0.42 + wave_b * 0.36 + wave_c * 0.22) * 0.5 + 0.5
}

fn liquid_mercury() -> Arc<dyn ImageEffect> {
    fx(
        "liquid_mercury",
        "Liquid mercury",
        "droplet",
        "Transforms the image into a reflective liquid mercury surface.",
        vec![
            fslider("reflection", "Reflection", 0.0, 100.0, 78.0),
            fslider("ripple", "Ripple", 0.0, 100.0, 42.0),
            fslider("shine", "Shine", 0.0, 100.0, 82.0),
            fslider("fluidity", "Fluidity", 0.0, 100.0, 55.0),
            fslider("depth", "Depth", 0.0, 100.0, 65.0),
        ],
        |image, v, _| {
            let reflection = clamp(n(v, "reflection"), 0.0, 100.0) / 100.0;
            let ripple = clamp(n(v, "ripple"), 0.0, 100.0) / 100.0;
            let shine = clamp(n(v, "shine"), 0.0, 100.0) / 100.0;
            let fluidity = clamp(n(v, "fluidity"), 0.0, 100.0) / 100.0;
            let depth = clamp(n(v, "depth"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let inv_width = 1.0 / (w as f64 - 1.0).max(1.0);
            let inv_height = 1.0 / (h as f64 - 1.0).max(1.0);
            generate_image(w, h, |x, y| {
                let vv = y as f64 * inv_height;
                let lum = lum01_at(image, x, y);
                // The luminance gradient acts as the height field slope
                let grad_x = lum01_at(image, (w - 1).min(x + 1), y) - lum01_at(image, x.saturating_sub(1), y);
                let grad_y = lum01_at(image, x, (h - 1).min(y + 1)) - lum01_at(image, x, y.saturating_sub(1));
                let u = x as f64 * inv_width;
                let wave_a = (u * 12.0 + vv * 6.5 + 0.8).sin();
                let wave_b = (u * 7.5 - vv * 14.0 - 1.4).cos();
                let ripple_field = (wave_a * 0.6 + wave_b * 0.4) * ripple;
                // Surface normal from the slope and the ripple field, then normalized
                let mut nx = -grad_x * (1.35 + depth * 3.8) + ripple_field * 0.45;
                let mut ny = -grad_y * (1.35 + depth * 3.8) + ripple_field * 0.22;
                let mut nz = 1.0;
                let len = (nx * nx + ny * ny + nz * nz).sqrt();
                // A degenerate normal points straight up
                if len <= 0.0001 {
                    (nx, ny, nz) = (0.0, 0.0, 1.0);
                } else {
                    nx /= len;
                    ny /= len;
                    nz /= len;
                }
                let reflect_u = u + nx * (0.55 + fluidity * 0.55) + wave_b * fluidity * 0.05;
                let reflect_v = vv - ny * (0.85 + fluidity * 0.45) + wave_a * fluidity * 0.03;
                let env = sample_environment(reflect_u, reflect_v);
                let diffuse = clamp01(nz * 0.65 + 0.15);
                let fresnel = (1.0 - clamp01(nz)).powf(2.7);
                let specular = clamp01(nx * -0.22 + ny * -0.32 + nz * 0.92).powf(12.0 + shine * 42.0);
                let mut base_metal = clamp01(lum * 0.2 + diffuse * 0.26 + env * (0.32 + reflection * 0.42));
                base_metal = clamp01((base_metal - 0.5) * (1.15 + depth * 1.55) + 0.5);
                let mut silver = lerp(0.06, 0.94, base_metal);
                silver = lerp(silver, 1.0, specular * (0.34 + shine * 0.46));
                silver = lerp(silver, 1.0, fresnel * (0.2 + reflection * 0.22));
                // A very slight cool tint
                let cool_shift = 0.01 + env * 0.03;
                px(
                    clamp01(silver - cool_shift) * 255.0,
                    clamp01(silver) * 255.0,
                    clamp01(silver + cool_shift * 1.25) * 255.0,
                    pixel_at(image, y * w + x).a,
                )
            })
        },
    )
}

fn luminance_contour_lines() -> Arc<dyn ImageEffect> {
    fx(
        "luminance_contour_lines",
        "Luminance contour lines",
        "waypoints",
        "Draws contour lines based on luminance quantization levels.",
        vec![
            islider("levels", "Levels", 2.0, 64.0, 12.0),
            fslider("line_width", "Line width", 0.0, 200.0, 6.0),
            fslider("line_strength", "Line strength", 0.0, 100.0, 65.0),
            fslider("background_strength", "Background strength", 0.0, 100.0, 20.0),
            fslider("threshold", "Threshold", 0.0, 255.0, 0.0),
            bparam("invert", "Invert", false),
            cparam("line_color", "Line color", [0, 0, 0, 255]),
        ],
        |image, v, _| {
            let levels = clamp(n(v, "levels"), 2.0, 64.0);
            let background_strength = clamp(n(v, "background_strength"), 0.0, 100.0) / 100.0;
            let line_strength = clamp(n(v, "line_strength"), 0.0, 100.0) / 100.0;
            // Neither lines nor background
            if line_strength <= 0.0 && background_strength <= 0.0 {
                return Ok(image.clone());
            }
            let threshold_bias = clamp(n(v, "threshold"), 0.0, 255.0) / 255.0;
            let feather = 0.04 + 0.22 * (clamp(n(v, "line_width"), 0.0, 200.0) / 200.0);
            let line = col(v, "line_color");
            let invert = b(v, "invert");
            // Empty picture
            if width_of(image) == 0 || height_of(image) == 0 {
                return Ok(image.clone());
            }
            map_pixels(image, |c, _| {
                let lum = clamp01(luminance(px(c.r, c.g, c.b, 255.0)) / 255.0 + threshold_bias);
                let scaled = lum * levels;
                let q_index = scaled.floor();
                // Position inside the current luminance bucket, and the bucket's quantized value for the background
                let frac = scaled - q_index;
                let q_lum = clamp01((q_index + 0.5) / levels);
                // Lines appear near the bucket boundaries (frac close to 0 or 1)
                let dist_to_boundary = frac.min(1.0 - frac);
                let mut line_mask = 1.0 - smooth_step(0.0, feather, dist_to_boundary);
                line_mask *= line_mask;
                // Invert swaps lines and background
                if invert {
                    line_mask = 1.0 - line_mask;
                }
                let bg_lum = clamp01(lerp(lum, q_lum, background_strength));
                let line_mix = line_mask * line_strength * (line.a / 255.0);
                px(
                    lerp(bg_lum, line.r / 255.0, line_mix) * 255.0,
                    lerp(bg_lum, line.g / 255.0, line_mix) * 255.0,
                    lerp(bg_lum, line.b / 255.0, line_mix) * 255.0,
                    c.a,
                )
            })
        },
    )
}
