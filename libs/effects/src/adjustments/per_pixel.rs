//! Adjustments computed per pixel: auto contrast, black & white, channel swap, clarity, colour balance, dehaze, duotone
//! gradient map, exposure, film emulation, levels, posterize, replace colour, shadows / highlights, solarize, split
//! toning, temperature / tint, threshold, vibrance.
//! Original: `ImageEffects/Adjustments/*ImageEffect.cs`. Ported from: `$TS adjustments/pixel-effects.ts`.

use super::pixels::{clamp, clamp_to_byte, clamp01, hash01, js_min, lerp, map_pixels};
use super::{SLIDER, define, tenths};
use crate::helpers::{color_of, num, str_of};
use crate::{EffectError, ImageEffect, color_param, enum_param, float_slider, int_slider};
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::{Image, ImageFilter, Paint, RgbaImage, Surface, TileMode};
use sx_sharex_json::Object;

/// A copy of the picture (the result is always a new picture).
fn same(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    Ok(image.clone())
}

/// The eighteen per-pixel adjustments in catalog order.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let swap_options = [
        ("Red ↔ Green", "RedGreen"),
        ("Red ↔ Blue", "RedBlue"),
        ("Green ↔ Blue", "GreenBlue"),
        ("Rotate R→G→B", "RotateRGB"),
        ("Rotate B→G→R", "RotateBGR"),
    ];
    let film_options = [
        ("Classic", "Classic"),
        ("Warm", "Warm"),
        ("Cool", "Cool"),
        ("Faded", "Faded"),
        ("Cross processed", "CrossProcessed"),
    ];
    // The enum defaults are valid by construction; a failing builder would only drop its effect (the catalog test counts)
    let channel_swap_effect = enum_param("mode", "Swap mode", "RedGreen", &swap_options, None)
        .ok()
        .map(|p| {
            define(
                "channel_swap",
                "Channel swap",
                "shuffle",
                "Swaps color channels for creative color effects.",
                vec![p],
                channel_swap,
            )
        });
    let film_effect = enum_param("preset", "Preset", "Classic", &film_options, None)
        .ok()
        .map(|p| {
            define(
                "film_emulation",
                "Film emulation",
                "film",
                "Applies cinematic analog film looks with grain and fade.",
                vec![
                    p,
                    float_slider("tone_strength", "Tone strength", 0.0, 100.0, 65.0, &SLIDER),
                    float_slider("grain_amount", "Grain amount", 0.0, 100.0, 12.0, &SLIDER),
                    float_slider("fade_amount", "Fade amount", 0.0, 100.0, 10.0, &SLIDER),
                    float_slider("contrast_amount", "Contrast amount", 50.0, 150.0, 110.0, &SLIDER),
                ],
                film_emulation,
            )
        });
    let balance_params = COLOR_BALANCE_KEYS
        .iter()
        .zip(COLOR_BALANCE_LABELS)
        .map(|(key, label)| float_slider(key, label, -100.0, 100.0, 0.0, &SLIDER))
        .collect();
    let tinted = |key: &str, label: &str, c: Rgba| color_param(key, label, c, None);
    [
        Some(define(
            "auto_contrast",
            "Auto contrast",
            "wand_sparkles",
            "Automatically adjusts the contrast.",
            vec![float_slider(
                "clip_percent",
                "Clip percent",
                0.0,
                20.0,
                0.5,
                &tenths(),
            )],
            auto_contrast,
        )),
        Some(define(
            "black_and_white",
            "Black & White",
            "contrast",
            "Converts the image to black and white.",
            Vec::new(),
            black_and_white,
        )),
        channel_swap_effect,
        Some(define(
            "clarity",
            "Clarity",
            "eye",
            "Enhances midtone contrast for added depth and punch.",
            vec![float_slider("amount", "Amount", -100.0, 100.0, 0.0, &SLIDER)],
            clarity,
        )),
        Some(define(
            "color_balance",
            "Color Balance",
            "sliders_horizontal",
            "Adjusts color balance in shadows, midtones, and highlights.",
            balance_params,
            color_balance,
        )),
        Some(define(
            "dehaze",
            "Dehaze",
            "sunset",
            "Removes or adds atmospheric haze.",
            vec![float_slider("amount", "Amount", -100.0, 100.0, 50.0, &SLIDER)],
            dehaze,
        )),
        Some(define(
            "duotone_gradient_map",
            "Duotone / Gradient map",
            "blend",
            "Maps grayscale tones to a custom multi-color gradient.",
            vec![
                tinted(
                    "shadow_color",
                    "Shadow color",
                    Rgba {
                        r: 24,
                        g: 28,
                        b: 78,
                        a: 255,
                    },
                ),
                tinted(
                    "midtone_color",
                    "Midtone color",
                    Rgba {
                        r: 182,
                        g: 60,
                        b: 132,
                        a: 255,
                    },
                ),
                tinted(
                    "highlight_color",
                    "Highlight color",
                    Rgba {
                        r: 255,
                        g: 224,
                        b: 132,
                        a: 255,
                    },
                ),
                float_slider("contrast", "Contrast", 50.0, 200.0, 110.0, &SLIDER),
                float_slider("gamma", "Gamma", 0.1, 5.0, 1.0, &tenths()),
                float_slider("blend", "Blend", 0.0, 100.0, 100.0, &SLIDER),
            ],
            duotone,
        )),
        Some(define(
            "exposure",
            "Exposure",
            "aperture",
            "Adjusts the exposure level.",
            vec![float_slider("amount", "Exposure", -100.0, 100.0, 0.0, &SLIDER)],
            exposure,
        )),
        film_effect,
        Some(define(
            "levels",
            "Levels",
            "sliders_vertical",
            "Adjusts image color levels.",
            vec![
                int_slider("input_black", "Input black", 0.0, 255.0, 0.0, &SLIDER),
                int_slider("input_white", "Input white", 0.0, 255.0, 255.0, &SLIDER),
                float_slider("gamma", "Gamma", 0.1, 5.0, 1.0, &tenths()),
                int_slider("output_black", "Output black", 0.0, 255.0, 0.0, &SLIDER),
                int_slider("output_white", "Output white", 0.0, 255.0, 255.0, &SLIDER),
            ],
            levels,
        )),
        Some(define(
            "posterize",
            "Posterize",
            "layers_3",
            "Reduces the number of colors to create a poster-like effect.",
            vec![int_slider("levels", "Levels", 2.0, 64.0, 8.0, &SLIDER)],
            posterize,
        )),
        Some(define(
            "replace_color",
            "Replace Color",
            "replace",
            "Replaces a specific color.",
            vec![
                tinted(
                    "target_color",
                    "Target color",
                    Rgba {
                        r: 255,
                        g: 255,
                        b: 255,
                        a: 255,
                    },
                ),
                tinted(
                    "replace_color",
                    "Replace color",
                    Rgba {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    },
                ),
                float_slider("tolerance", "Tolerance", 0.0, 255.0, 40.0, &SLIDER),
            ],
            replace_color,
        )),
        Some(define(
            "shadows_highlights",
            "Shadows / Highlights",
            "sun_moon",
            "Adjusts shadows and highlights.",
            vec![
                float_slider("shadows", "Shadows", -100.0, 100.0, 0.0, &SLIDER),
                float_slider("highlights", "Highlights", -100.0, 100.0, 0.0, &SLIDER),
            ],
            shadows_highlights,
        )),
        Some(define(
            "solarize",
            "Solarize",
            "sun",
            "Applies a solarize effect.",
            vec![int_slider("threshold", "Threshold", 0.0, 255.0, 128.0, &SLIDER)],
            solarize,
        )),
        Some(define(
            "split_toning",
            "Split Toning",
            "blend",
            "Tints shadows and highlights with different colors.",
            vec![
                tinted(
                    "shadow_tint",
                    "Shadow Tint",
                    Rgba {
                        r: 40,
                        g: 50,
                        b: 120,
                        a: 255,
                    },
                ),
                tinted(
                    "highlight_tint",
                    "Highlight Tint",
                    Rgba {
                        r: 200,
                        g: 170,
                        b: 100,
                        a: 255,
                    },
                ),
                float_slider("strength", "Strength", 0.0, 100.0, 30.0, &SLIDER),
                float_slider("balance", "Balance", -100.0, 100.0, 0.0, &SLIDER),
            ],
            split_toning,
        )),
        Some(define(
            "temperature_tint",
            "Temperature / Tint",
            "thermometer",
            "Adjusts the color temperature and tint.",
            vec![
                float_slider("temperature", "Temperature", -100.0, 100.0, 0.0, &SLIDER),
                float_slider("tint", "Tint", -100.0, 100.0, 0.0, &SLIDER),
            ],
            temperature_tint,
        )),
        Some(define(
            "threshold",
            "Threshold",
            "binary",
            "Applies a contrast threshold.",
            vec![int_slider("value", "Threshold", 0.0, 255.0, 128.0, &SLIDER)],
            threshold,
        )),
        Some(define(
            "vibrance",
            "Vibrance",
            "sparkles",
            "Adjusts the color vibrance.",
            vec![float_slider("amount", "Amount", -100.0, 100.0, 0.0, &SLIDER)],
            vibrance,
        )),
    ]
    .into_iter()
    .flatten()
    .collect()
}

// ---------------------------------------------------------------------------------------------------------------------
// Auto contrast

/// Original: FindRange — first level (from each end) where the cumulative count exceeds the clip count.
fn find_range(histogram: &[u64; 256], clip_count: u64) -> (u8, u8) {
    let (mut min, mut sum) = (0u8, 0u64);
    // From black upward until more than clip_count pixels are below
    for (i, count) in histogram.iter().enumerate() {
        sum += count;
        // Enough pixels clipped: this is the new black point
        if sum > clip_count {
            min = i as u8;
            break;
        }
    }
    let (mut max, mut sum) = (255u8, 0u64);
    // From white downward likewise
    for (i, count) in histogram.iter().enumerate().rev() {
        sum += count;
        // Enough pixels clipped: this is the new white point
        if sum > clip_count {
            max = i as u8;
            break;
        }
    }
    (min, max)
}

/// Linear stretch of one level between the black and white points.
fn stretch(value: f64, min: u8, max: u8) -> u8 {
    let (lo, hi) = (f64::from(min), f64::from(max));
    // Degenerate range leaves the value alone
    if hi <= lo {
        return value as u8;
    }
    // Below the black point
    if value <= lo {
        return 0;
    }
    // Above the white point
    if value >= hi {
        return 255;
    }
    round_half_even(((value - lo) * 255.0) / (hi - lo)) as u8
}

/// Original: AutoContrastImageEffect.
fn auto_contrast(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let clip_percent = clamp(num(v, "clip_percent"), 0.0, 20.0);
    let total = u64::from(image.width()) * u64::from(image.height());
    // Empty image
    if total == 0 {
        return same(image);
    }
    let clip_count = round_half_even(total as f64 * (clip_percent / 100.0)) as u64;
    let mut hist = [[0u64; 256]; 3];
    // Count the levels of each channel
    for px in image.data().chunks_exact(4) {
        for (channel, histogram) in hist.iter_mut().enumerate() {
            histogram[usize::from(px[channel])] += 1;
        }
    }
    let ranges: Vec<(u8, u8)> = hist.iter().map(|h| find_range(h, clip_count)).collect();
    // Nothing to stretch in any channel
    if ranges.iter().all(|(min, max)| max <= min) {
        return same(image);
    }
    map_pixels(image, |r, g, b, a, _| {
        [
            stretch(r, ranges[0].0, ranges[0].1),
            stretch(g, ranges[1].0, ranges[1].1),
            stretch(b, ranges[2].0, ranges[2].1),
            a as u8,
        ]
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Black & white, channel swap, threshold, solarize, posterize

/// Original: BlackAndWhiteImageEffect — the result is fully opaque whatever the source alpha was.
fn black_and_white(image: &RgbaImage, _: &Object) -> Result<RgbaImage, EffectError> {
    map_pixels(image, |r, g, b, _, _| {
        let luma = f64::from((0.2126 * r + 0.7152 * g + 0.0722 * b) as f32);
        // Brighter than mid grey becomes white
        if luma > 127.0 {
            [255, 255, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    })
}

/// Original: ChannelSwapImageEffect.
fn channel_swap(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let mode = str_of(v, "mode");
    map_pixels(image, |r, g, b, a, _| {
        let (r, g, b, a) = (r as u8, g as u8, b as u8, a as u8);
        // Output (red, green, blue) taken from the input channels per mode
        match mode.as_str() {
            "RedGreen" => [g, r, b, a],
            "RedBlue" => [b, g, r, a],
            "GreenBlue" => [r, b, g, a],
            "RotateRGB" => [b, r, g, a],
            "RotateBGR" => [g, b, r, a],
            _ => [r, g, b, a],
        }
    })
}

/// Original: ThresholdImageEffect — integer luma (77, 150, 29) / 256.
fn threshold(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    // Integer luma against the level, the alpha is kept
    let level = clamp(num(v, "value"), 0.0, 255.0);
    map_pixels(image, |r, g, b, a, _| {
        let luma = ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as f64;
        // At or above the level is white
        let bw = if luma >= level { 255 } else { 0 };
        [bw, bw, bw, a as u8]
    })
}

/// Original: SolarizeImageEffect — channels above the threshold are inverted.
fn solarize(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    // Invert only the channels above the threshold
    let level = clamp(num(v, "threshold"), 0.0, 255.0);
    map_pixels(image, |r, g, b, a, _| {
        // Truncating conversion like the typed-array store
        let flip = |c: f64| if c > level { (255.0 - c) as u8 } else { c as u8 };
        [flip(r), flip(g), flip(b), a as u8]
    })
}

/// Original: PosterizeImageEffect.
fn posterize(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let scale = clamp(num(v, "levels"), 2.0, 64.0) - 1.0;
    let quantize = |value: f64| clamp_to_byte(round_half_even(value * scale / 255.0) * 255.0 / scale);
    map_pixels(image, |r, g, b, a, _| {
        [quantize(r), quantize(g), quantize(b), a as u8]
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Clarity, colour balance, dehaze

/// Gaussian blur with decal edges of a whole picture (the engine's blur filter on a surface).
fn blur_decal(image: &RgbaImage, sigma: f64) -> Result<RgbaImage, EffectError> {
    // Draw the picture through the blur filter onto a transparent surface
    let mut surface = Surface::new(image.width(), image.height())?;
    let picture = Image::from_rgba(image)?;
    let paint = Paint {
        image_filter: Some(ImageFilter::blur(sigma, sigma, TileMode::Decal)?),
        ..Paint::default()
    };
    surface.draw_image(&picture, 0.0, 0.0, Some(&paint))?;
    Ok(surface.read_rgba()?)
}

/// Original: ClarityImageEffect.
fn clarity(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let amount = clamp(num(v, "amount"), -100.0, 100.0) / 100.0;
    // Almost no effect requested
    if amount.abs() < 0.001 {
        return same(image);
    }
    // 1. Low-frequency version: blur sigma is 2 % of the larger side, at least 3
    let sigma = (f64::from(image.width().max(image.height())) * 0.02).max(3.0);
    let blurred = blur_decal(image, sigma)?;
    let low = blurred.data();
    // 2. Add the high-pass detail back, weighted by a bell curve around mid grey
    map_pixels(image, |r8, g8, b8, a, p| {
        let (sr, sg, sb) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
        let lum = 0.299 * sr + 0.587 * sg + 0.114 * sb;
        let diff = lum - 0.5;
        let strength = amount * (-8.0 * diff * diff).exp() * 1.5;
        let channel = |src: f64, offset: usize| {
            clamp_to_byte(clamp01(src + (src - f64::from(low[p * 4 + offset]) / 255.0) * strength) * 255.0)
        };
        [channel(sr, 0), channel(sg, 1), channel(sb, 2), a as u8]
    })
}

/// Keys of the nine colour balance sliders.
const COLOR_BALANCE_KEYS: [&str; 9] = [
    "shadow_cyan_red",
    "shadow_magenta_green",
    "shadow_yellow_blue",
    "mid_cyan_red",
    "mid_magenta_green",
    "mid_yellow_blue",
    "highlight_cyan_red",
    "highlight_magenta_green",
    "highlight_yellow_blue",
];
/// Labels of the nine colour balance sliders.
const COLOR_BALANCE_LABELS: [&str; 9] = [
    "Shadows: Cyan-Red",
    "Shadows: Magenta-Green",
    "Shadows: Yellow-Blue",
    "Midtones: Cyan-Red",
    "Midtones: Magenta-Green",
    "Midtones: Yellow-Blue",
    "Highlights: Cyan-Red",
    "Highlights: Magenta-Green",
    "Highlights: Yellow-Blue",
];

/// Original: ColorBalanceImageEffect.
fn color_balance(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    // 1. The nine slider values (shadows, midtones, highlights x three axes)
    let values: Vec<f64> = COLOR_BALANCE_KEYS.iter().map(|key| num(v, key)).collect();
    // All sliders at (almost) zero: unchanged
    if values.iter().all(|value| value.abs() < 0.01) {
        return same(image);
    }
    let n: Vec<f64> = values.iter().map(|value| value / 100.0).collect();
    map_pixels(image, |r8, g8, b8, a, _| {
        let (r, g, b) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        // Tonal weights: shadows fade out by a quarter luma, highlights fade in above 0.75, midtones take the rest
        let shadow_weight = clamp01(1.0 - lum * 4.0);
        let highlight_weight = clamp01((lum - 0.75) * 4.0);
        let mid_weight = (1.0 - shadow_weight - highlight_weight).max(0.0);
        let shift = |axis: usize| {
            (n[axis] * shadow_weight + n[axis + 3] * mid_weight + n[axis + 6] * highlight_weight) * 0.5
        };
        [
            clamp_to_byte(clamp01(r + shift(0)) * 255.0),
            clamp_to_byte(clamp01(g + shift(1)) * 255.0),
            clamp_to_byte(clamp01(b + shift(2)) * 255.0),
            a as u8,
        ]
    })
}

/// Original: DehazeImageEffect.
fn dehaze(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let amount = clamp(num(v, "amount"), -100.0, 100.0) / 100.0;
    // Almost no effect requested
    if amount.abs() < 0.001 {
        return same(image);
    }
    let data = image.data();
    let count = data.len() / 4;
    let top_n = (count / 1000).max(1);
    // 1. Mean brightness of every pixel
    let brightness: Vec<f64> = data
        .chunks_exact(4)
        .map(|px| (f64::from(px[0]) + f64::from(px[1]) + f64::from(px[2])) / 3.0)
        .collect();
    // 2. Atmospheric light: mean colour of the brightest 0.1 % of pixels
    let mut sorted = brightness.clone();
    sorted.sort_by(f64::total_cmp);
    let threshold = sorted.get(count.saturating_sub(top_n)).copied().unwrap_or(0.0);
    let (mut sum_r, mut sum_g, mut sum_b, mut atm_count) = (0.0, 0.0, 0.0, 0u64);
    // Collect the pixels at or above the threshold brightness
    for (px, level) in data.chunks_exact(4).zip(&brightness) {
        // Only bright pixels contribute
        if *level >= threshold {
            sum_r += f64::from(px[0]);
            sum_g += f64::from(px[1]);
            sum_b += f64::from(px[2]);
            atm_count += 1;
        }
    }
    // Average the atmosphere pixels, or a neutral grey when there are none
    let (atm_r, atm_g, atm_b) = if atm_count > 0 {
        let n = atm_count as f64;
        (sum_r / n, sum_g / n, sum_b / n)
    } else {
        (200.0, 200.0, 200.0)
    };
    map_pixels(image, |r, g, b, a, _| {
        // Positive amounts remove haze with a dark-channel transmission estimate
        if amount > 0.0 {
            let dark = js_min(r / atm_r, js_min(g / atm_g, b / atm_b));
            // A NaN transmission propagates like Math.max in JS
            let transmission = if (1.0 - amount * dark).is_nan() {
                f64::NAN
            } else {
                (1.0 - amount * dark).max(0.1)
            };
            let out = |c: f64, atm: f64| clamp_to_byte((c - atm * (1.0 - transmission)) / transmission);
            // Positive amounts finish here
            return [out(r, atm_r), out(g, atm_g), out(b, atm_b), a as u8];
        }
        // Negative amounts blend toward the atmosphere
        let haze = -amount;
        [
            clamp_to_byte(r + (atm_r - r) * haze),
            clamp_to_byte(g + (atm_g - g) * haze),
            clamp_to_byte(b + (atm_b - b) * haze),
            a as u8,
        ]
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Duotone, exposure, film emulation, levels

/// Colour lerp used by the gradient map (rounded channels).
fn lerp_color(a: Rgba, b: Rgba, t: f64) -> [u8; 3] {
    let at = |x: u8, y: u8| clamp_to_byte(lerp(f64::from(x), f64::from(y), t));
    [at(a.r, b.r), at(a.g, b.g), at(a.b, b.b)]
}

/// Original: DuotoneGradientMapImageEffect.
fn duotone(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (shadows, mids, highs) = (
        color_of(v, "shadow_color"),
        color_of(v, "midtone_color"),
        color_of(v, "highlight_color"),
    );
    let contrast = clamp(num(v, "contrast"), 50.0, 200.0) / 100.0;
    let gamma = clamp(num(v, "gamma"), 0.3, 3.0);
    let blend = clamp(num(v, "blend"), 0.0, 100.0) / 100.0;
    map_pixels(image, |r, g, b, a, _| {
        // Luma, contrast around mid grey, gamma, then a lookup in the three-colour gradient
        let mut lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
        lum = clamp01((lum - 0.5) * contrast + 0.5);
        lum = lum.powf(1.0 / gamma);
        // The lower half blends shadows to mids, the upper half mids to highlights
        let mapped = if lum <= 0.5 {
            lerp_color(shadows, mids, lum * 2.0)
        } else {
            lerp_color(mids, highs, (lum - 0.5) * 2.0)
        };
        [
            clamp_to_byte(lerp(r, f64::from(mapped[0]), blend)),
            clamp_to_byte(lerp(g, f64::from(mapped[1]), blend)),
            clamp_to_byte(lerp(b, f64::from(mapped[2]), blend)),
            a as u8,
        ]
    })
}

/// Original: ExposureImageEffect.
fn exposure(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let amount = clamp(num(v, "amount"), -10.0, 10.0);
    // Almost no effect requested
    if amount.abs() < 0.0001 {
        return same(image);
    }
    let gain = 2f64.powf(amount);
    map_pixels(image, |r, g, b, a, _| {
        [
            clamp_to_byte(r * gain),
            clamp_to_byte(g * gain),
            clamp_to_byte(b * gain),
            a as u8,
        ]
    })
}

/// Original: the five FilmEmulationPreset tone curves, all clamped to 0..1.
fn film_preset(preset: &str, r: f64, g: f64, b: f64) -> [f64; 3] {
    // One curve per preset; anything else is Classic
    let curve = match preset {
        "Warm" => [r * 1.1 + g * 0.015, g * 1.04, b * 0.88 + r * 0.01],
        "Cool" => [r * 0.94 + b * 0.02, g * 1.01 + b * 0.01, b * 1.1 + g * 0.01],
        "Faded" => {
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            [
                lerp(r, lum + 0.04, 0.22),
                lerp(g, lum + 0.03, 0.18),
                lerp(b, lum - 0.01, 0.26),
            ]
        }
        "CrossProcessed" => [
            r.max(0.0001).powf(0.88) * 1.08,
            g.max(0.0001).powf(1.05) * 0.98,
            b.max(0.0001).powf(0.82) * 1.12,
        ],
        _ => [r * 1.05 + g * 0.02, g * 1.02 + r * 0.01, b * 0.94 + g * 0.02],
    };
    [clamp01(curve[0]), clamp01(curve[1]), clamp01(curve[2])]
}

/// Seed of the deterministic film grain.
const FILM_SEED: i64 = 1977;

/// Original: FilmEmulationImageEffect.
fn film_emulation(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let preset = str_of(v, "preset");
    let tone = clamp(num(v, "tone_strength"), 0.0, 100.0) / 100.0;
    let grain = clamp(num(v, "grain_amount"), 0.0, 100.0) / 100.0;
    let fade = clamp(num(v, "fade_amount"), 0.0, 100.0) / 100.0;
    let contrast = clamp(num(v, "contrast_amount"), 50.0, 150.0) / 100.0;
    // Every control at its neutral position
    if tone <= 0.0 && grain <= 0.0 && fade <= 0.0 && (contrast - 1.0).abs() < 0.0001 {
        return same(image);
    }
    let width = image.width() as usize;
    map_pixels(image, |r8, g8, b8, a, p| {
        let (x, y) = ((p % width) as i64, (p / width) as i64);
        let (mut r, mut g, mut b) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
        // 1. Tone curve of the preset, mixed in by the tone strength
        let [tr, tg, tb] = film_preset(&preset, r, g, b);
        (r, g, b) = (lerp(r, tr, tone), lerp(g, tg, tone), lerp(b, tb, tone));
        // 2. Contrast around mid grey
        (r, g, b) = (
            (r - 0.5) * contrast + 0.5,
            (g - 0.5) * contrast + 0.5,
            (b - 0.5) * contrast + 0.5,
        );
        // 3. Fade: compress toward a lifted black
        let (fade_scale, black_lift) = (1.0 - fade * 0.35, fade * 0.06);
        (r, g, b) = (
            r * fade_scale + black_lift,
            g * fade_scale + black_lift,
            b * fade_scale + black_lift,
        );
        // 4. Deterministic per-pixel grain, one hash per channel
        if grain > 0.0 {
            let amplitude = grain * 0.1;
            r += (hash01(x, y, FILM_SEED) * 2.0 - 1.0) * amplitude;
            g += (hash01(x, y, FILM_SEED ^ 117) * 2.0 - 1.0) * amplitude;
            b += (hash01(x, y, FILM_SEED ^ 911) * 2.0 - 1.0) * amplitude;
        }
        [
            clamp_to_byte(clamp01(r) * 255.0),
            clamp_to_byte(clamp01(g) * 255.0),
            clamp_to_byte(clamp01(b) * 255.0),
            a as u8,
        ]
    })
}

/// Original: LevelsImageEffect.
fn levels(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let in_black = clamp(num(v, "input_black"), 0.0, 255.0);
    let mut in_white = clamp(num(v, "input_white"), 0.0, 255.0);
    let mut out_black = clamp(num(v, "output_black"), 0.0, 255.0);
    let mut out_white = clamp(num(v, "output_white"), 0.0, 255.0);
    let gamma = clamp(num(v, "gamma"), 0.1, 5.0);
    // The input range must have a positive width
    if in_white <= in_black {
        in_white = 255f64.min(in_black + 1.0);
    }
    // An inverted output range is swapped
    if out_white < out_black {
        std::mem::swap(&mut out_black, &mut out_white);
    }
    // Identity settings
    if in_black == 0.0
        && in_white == 255.0
        && (gamma - 1.0).abs() < 0.0001
        && out_black == 0.0
        && out_white == 255.0
    {
        // Neutral settings: an unchanged copy
        return same(image);
    }
    let (in_range, out_range) = (in_white - in_black, out_white - out_black);
    let map = |value: f64| {
        clamp_to_byte(out_black + clamp01((value - in_black) / in_range).powf(gamma) * out_range)
    };
    map_pixels(image, |r, g, b, a, _| [map(r), map(g), map(b), a as u8])
}

// ---------------------------------------------------------------------------------------------------------------------
// Replace colour, shadows / highlights, split toning, temperature / tint, vibrance

/// Original: ReplaceColorImageEffect — (int)(Tolerance * 2.55f) levels per channel.
fn replace_color(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (target, replacement) = (color_of(v, "target_color"), color_of(v, "replace_color"));
    let tolerance = f64::from((num(v, "tolerance") * 2.55) as f32).trunc();
    map_pixels(image, |r, g, b, a, _| {
        // All four channels must be within the tolerance of the target
        let matches = (r - f64::from(target.r)).abs() <= tolerance
            && (g - f64::from(target.g)).abs() <= tolerance
            && (b - f64::from(target.b)).abs() <= tolerance
            && (a - f64::from(target.a)).abs() <= tolerance;
        // Matching pixels take the replacement, others stay
        if matches {
            [replacement.r, replacement.g, replacement.b, replacement.a]
        } else {
            [r as u8, g as u8, b as u8, a as u8]
        }
    })
}

/// Original: ShadowsHighlightsImageEffect.
fn shadows_highlights(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let shadows = clamp(num(v, "shadows"), -100.0, 100.0);
    let highlights = clamp(num(v, "highlights"), -100.0, 100.0);
    // Both at zero
    if shadows.abs() < 0.0001 && highlights.abs() < 0.0001 {
        return same(image);
    }
    let (s_strength, h_strength) = (shadows / 100.0, highlights / 100.0);
    map_pixels(image, |r, g, b, a, _| {
        let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
        let delta = (s_strength * (1.0 - luma) * (1.0 - luma) - h_strength * luma * luma) * 255.0;
        [
            clamp_to_byte(r + delta),
            clamp_to_byte(g + delta),
            clamp_to_byte(b + delta),
            a as u8,
        ]
    })
}

/// Soft-light blend of one channel.
fn soft_light(base: f64, blend: f64) -> f64 {
    (1.0 - 2.0 * blend) * base * base + 2.0 * blend * base
}

/// The original's smooth step (a hard step for a zero range).
fn smooth(edge0: f64, edge1: f64, x: f64) -> f64 {
    let range = edge1 - edge0;
    // Zero range is a hard step
    if range <= 0.0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp((x - edge0) / range, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Original: SplitToningImageEffect.
fn split_toning(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (shadow, highlight) = (color_of(v, "shadow_tint"), color_of(v, "highlight_tint"));
    let strength = clamp(num(v, "strength"), 0.0, 100.0) / 100.0;
    // Almost no strength
    if strength < 0.001 {
        return same(image);
    }
    // Balance -100..100 remaps to the luma split point 0..1
    let balance = clamp(num(v, "balance"), -100.0, 100.0) / 200.0 + 0.5;
    map_pixels(image, |r8, g8, b8, a, _| {
        let (r, g, b) = (r8 / 255.0, g8 / 255.0, b8 / 255.0);
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        let shadow_weight = 1.0 - smooth(0.0, balance, lum);
        let highlight_weight = smooth(balance, 1.0, lum);
        let tint =
            |s: u8, h: u8| (f64::from(s) / 255.0) * shadow_weight + (f64::from(h) / 255.0) * highlight_weight;
        [
            clamp_to_byte(lerp(r, soft_light(r, tint(shadow.r, highlight.r)), strength) * 255.0),
            clamp_to_byte(lerp(g, soft_light(g, tint(shadow.g, highlight.g)), strength) * 255.0),
            clamp_to_byte(lerp(b, soft_light(b, tint(shadow.b, highlight.b)), strength) * 255.0),
            a as u8,
        ]
    })
}

/// Original: TemperatureTintImageEffect.
fn temperature_tint(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let temperature = clamp(num(v, "temperature"), -100.0, 100.0);
    let tint = clamp(num(v, "tint"), -100.0, 100.0);
    // Both at zero
    if temperature.abs() < 0.0001 && tint.abs() < 0.0001 {
        return same(image);
    }
    let (temp_delta, tint_delta) = ((temperature / 100.0) * 64.0, (tint / 100.0) * 64.0);
    map_pixels(image, |r, g, b, a, _| {
        [
            clamp_to_byte(r + temp_delta - tint_delta * 0.25),
            clamp_to_byte(g + tint_delta),
            clamp_to_byte(b - temp_delta - tint_delta * 0.25),
            a as u8,
        ]
    })
}

/// Original: VibranceImageEffect.
fn vibrance(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    // 1. Amount as -1..1
    let amount = clamp(num(v, "amount"), -100.0, 100.0) / 100.0;
    // Almost no effect requested
    if amount.abs() < 0.0001 {
        return same(image);
    }
    map_pixels(image, |r, g, b, a, _| {
        let saturation = (r.max(g).max(b) - r.min(g).min(b)) / 255.0;
        let gray = (r + g + b) / 3.0;
        // Positive amounts boost dull colours more; negative amounts desaturate evenly
        let factor = if amount >= 0.0 {
            1.0 + amount * (1.0 - saturation)
        } else {
            1.0 + amount
        };
        [
            clamp_to_byte(gray + (r - gray) * factor),
            clamp_to_byte(gray + (g - gray) * factor),
            clamp_to_byte(gray + (b - gray) * factor),
            a as u8,
        ]
    })
}
