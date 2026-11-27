//! Adjustments built on colour matrices and tables: alpha, brightness, contrast, colour matrix, colorize, cross process,
//! gamma, grayscale, hue, invert, lomo, polaroid, saturation, sepia.
//! Original: `ImageEffects/Adjustments/*ImageEffect.cs`. Ported from: `$TS adjustments/matrix-effects.ts`.

use super::pixels::{
    apply_color_matrix, blend_with_identity, clamp, clamp_to_byte, clamp01, composite_src_over, fround,
    map_pixels,
};
use super::{SLIDER, define, tenths};
use crate::helpers::{color_of, num};
use crate::{EffectError, ImageEffect, NumericOptions, color_param, double_numeric, float_slider};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// The keys of the 4x5 matrix of the colour matrix effect.
const MATRIX_KEYS: [&str; 20] = [
    "rr", "rg", "rb", "ra", "ro", "gr", "gg", "gb", "ga", "go", "br", "bg", "bb", "ba", "bo", "ar", "ag",
    "ab", "aa", "ao",
];

/// A copy of the picture (the result is always a new picture).
fn same(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    Ok(image.clone())
}

/// The fourteen matrix based adjustments.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // The colour matrix effect has 20 numeric parameters built from the key names
    let matrix_params = MATRIX_KEYS
        .iter()
        .map(|key| {
            let bytes = key.as_bytes();
            let is_offset = key.ends_with('o');
            // Diagonal entries (rr, gg, bb, aa) default to 1, everything else to 0
            let default_value = if bytes[0] == bytes[1] { 1.0 } else { 0.0 };
            let label = format!("{}{}", key[..1].to_uppercase(), &key[1..]);
            // Offsets are on the 0..255 scale with whole steps
            if is_offset {
                double_numeric(
                    key,
                    &label,
                    -255.0,
                    255.0,
                    0.0,
                    &NumericOptions {
                        increment: Some(1.0),
                        format_string: Some("0".into()),
                        description: None,
                    },
                )
            } else {
                double_numeric(
                    key,
                    &label,
                    -5.0,
                    5.0,
                    default_value,
                    &NumericOptions {
                        increment: Some(0.1),
                        ..NumericOptions::default()
                    },
                )
            }
        })
        .collect();
    vec![
        define(
            "alpha",
            "Alpha",
            "droplet",
            "Adjusts the alpha transparency.",
            vec![float_slider("amount", "Alpha", 0.0, 100.0, 100.0, &SLIDER)],
            alpha,
        ),
        define(
            "brightness",
            "Brightness",
            "sun_medium",
            "Adjusts image brightness.",
            vec![float_slider("amount", "Amount", -100.0, 100.0, 0.0, &SLIDER)],
            brightness,
        ),
        define(
            "contrast",
            "Contrast",
            "contrast",
            "Adjusts image contrast.",
            vec![float_slider("amount", "Amount", -100.0, 100.0, 0.0, &SLIDER)],
            contrast,
        ),
        define(
            "color_matrix",
            "Color matrix",
            "grid_3x3",
            "Applies a color matrix transformation.",
            matrix_params,
            color_matrix,
        ),
        define(
            "colorize",
            "Colorize",
            "palette",
            "Colorizes the image.",
            vec![
                color_param(
                    "color",
                    "Color",
                    Rgba {
                        r: 255,
                        g: 165,
                        b: 0,
                        a: 255,
                    },
                    None,
                ),
                float_slider("strength", "Strength", 0.0, 100.0, 50.0, &SLIDER),
            ],
            colorize,
        ),
        define(
            "cross_process",
            "Cross process",
            "camera",
            "Simulates film cross-processing with shifted colors and high contrast.",
            vec![float_slider("strength", "Strength", 0.0, 100.0, 100.0, &SLIDER)],
            cross_process,
        ),
        define(
            "gamma",
            "Gamma",
            "gauge",
            "Adjusts the gamma level.",
            vec![float_slider("amount", "Amount", 0.1, 5.0, 1.0, &tenths())],
            gamma,
        ),
        define(
            "grayscale",
            "Grayscale",
            "eclipse",
            "Converts the image to grayscale.",
            vec![float_slider("strength", "Strength", 0.0, 100.0, 100.0, &SLIDER)],
            grayscale,
        ),
        define(
            "hue",
            "Hue",
            "pipette",
            "Adjusts the hue of the image.",
            vec![float_slider("amount", "Amount", -180.0, 180.0, 0.0, &SLIDER)],
            hue,
        ),
        define(
            "invert",
            "Invert",
            "refresh_ccw_dot",
            "Inverts image colors.",
            Vec::new(),
            invert,
        ),
        define(
            "lomo",
            "Lomo",
            "aperture",
            "Applies a lomography look with high contrast, warm tones, and vignette.",
            vec![float_slider("strength", "Strength", 0.0, 100.0, 100.0, &SLIDER)],
            lomo,
        ),
        define(
            "polaroid",
            "Polaroid",
            "camera",
            "Applies a Polaroid effect.",
            Vec::new(),
            polaroid,
        ),
        define(
            "saturation",
            "Saturation",
            "droplets",
            "Adjusts the color saturation.",
            vec![float_slider("amount", "Amount", -100.0, 100.0, 0.0, &SLIDER)],
            saturation,
        ),
        define(
            "sepia",
            "Sepia",
            "coffee",
            "Applies a sepia tone effect.",
            vec![float_slider("strength", "Strength", 0.0, 100.0, 100.0, &SLIDER)],
            sepia,
        ),
    ]
}

/// Original: AlphaImageEffect — alpha scaled by Amount / 100.
fn alpha(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let a = num(v, "amount") / 100.0;
    apply_color_matrix(
        image,
        &[
            1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, a, 0.0,
        ],
    )
}

/// Original: BrightnessImageEffect — adds Amount / 100 to the colour channels.
fn brightness(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let x = num(v, "amount") / 100.0;
    apply_color_matrix(
        image,
        &[
            1.0, 0.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, x, 0.0, 0.0, 1.0, 0.0, x, 0.0, 0.0, 0.0, 1.0, 0.0,
        ],
    )
}

/// Original: ContrastImageEffect — scale = ((100 + Amount) / 100)^2 around mid grey.
fn contrast(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let base = (100.0 + num(v, "amount")) / 100.0;
    let scale = base * base;
    let shift = 0.5 * (1.0 - scale);
    apply_color_matrix(
        image,
        &[
            scale, 0.0, 0.0, 0.0, shift, 0.0, scale, 0.0, 0.0, shift, 0.0, 0.0, scale, 0.0, shift, 0.0, 0.0,
            0.0, 1.0, 0.0,
        ],
    )
}

/// Original: ColorMatrixImageEffect — 20 numbers, offsets used as given.
fn color_matrix(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let mut m = [0.0; 20];
    // Each entry is narrowed to single precision like the original float
    for (slot, key) in m.iter_mut().zip(MATRIX_KEYS) {
        *slot = fround(num(v, key));
    }
    apply_color_matrix(image, &m)
}

/// Original: CrossProcessImageEffect — identity blended with a cross-processing matrix by Strength.
fn cross_process(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let s = clamp(num(v, "strength") / 100.0, 0.0, 1.0);
    // Nothing to do at strength 0
    if s <= 0.0 {
        return same(image);
    }
    let m = [
        1.2, 0.1, -0.1, 0.0, 0.05, -0.1, 1.3, 0.0, 0.0, 0.02, -0.1, 0.0, 0.8, 0.0, 0.1, 0.0, 0.0, 0.0, 1.0,
        0.0,
    ];
    apply_color_matrix(image, &blend_with_identity(&m, s))
}

/// Original: GammaImageEffect — a 256 entry table per channel, entries truncated (not rounded) to bytes.
fn gamma(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let amount = num(v, "amount");
    let mut table = [0u8; 256];
    // The table maps each level through val^(1/amount) and truncates
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = ((i as f64 / 255.0).powf(1.0 / amount).clamp(0.0, 1.0) * 255.0).trunc() as u8;
    }
    map_pixels(image, |r, g, b, a, _| {
        [table[r as usize], table[g as usize], table[b as usize], a as u8]
    })
}

/// Original: GrayscaleImageEffect — Rec. 709 luma matrix, blended with the identity below 100 %.
fn grayscale(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let strength = num(v, "strength");
    // Zero strength changes nothing
    if strength <= 0.0 {
        return same(image);
    }
    // Strength saturates at 100 %
    let s = if strength >= 100.0 { 1.0 } else { strength / 100.0 };
    let inv = 1.0 - s;
    apply_color_matrix(
        image,
        &[
            0.2126 * s + inv,
            0.7152 * s,
            0.0722 * s,
            0.0,
            0.0,
            0.2126 * s,
            0.7152 * s + inv,
            0.0722 * s,
            0.0,
            0.0,
            0.2126 * s,
            0.7152 * s,
            0.0722 * s + inv,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
        ],
    )
}

/// Original: HueImageEffect — rotation of the colour space around the grey axis.
fn hue(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let radians = fround(num(v, "amount") * std::f64::consts::PI / 180.0);
    let (c, s) = (fround(radians.cos()), fround(radians.sin()));
    apply_color_matrix(
        image,
        &[
            0.213 + c * 0.787 - s * 0.213,
            0.715 - c * 0.715 - s * 0.715,
            0.072 - c * 0.072 + s * 0.928,
            0.0,
            0.0,
            0.213 - c * 0.213 + s * 0.143,
            0.715 + c * 0.285 + s * 0.14,
            0.072 - c * 0.072 - s * 0.283,
            0.0,
            0.0,
            0.213 - c * 0.213 - s * 0.787,
            0.715 - c * 0.715 + s * 0.715,
            0.072 + c * 0.928 + s * 0.072,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
        ],
    )
}

/// Original: InvertImageEffect.
fn invert(image: &RgbaImage, _: &Object) -> Result<RgbaImage, EffectError> {
    apply_color_matrix(
        image,
        &[
            -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0,
            0.0,
        ],
    )
}

/// Original: PolaroidImageEffect.
fn polaroid(image: &RgbaImage, _: &Object) -> Result<RgbaImage, EffectError> {
    apply_color_matrix(
        image,
        &[
            1.438, -0.062, -0.062, 0.0, 0.0, -0.122, 1.378, -0.122, 0.0, 0.0, -0.016, -0.016, 1.483, 0.0,
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ],
    )
}

/// Original: SaturationImageEffect — the classic luminance-preserving saturation matrix (weights 0.3086, 0.6094, 0.0820).
fn saturation(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let x = 1.0 + num(v, "amount") / 100.0;
    let inv = 1.0 - x;
    let (r, g, b) = (inv * 0.3086, inv * 0.6094, inv * 0.082);
    apply_color_matrix(
        image,
        &[
            r + x,
            g,
            b,
            0.0,
            0.0,
            r,
            g + x,
            b,
            0.0,
            0.0,
            r,
            g,
            b + x,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
        ],
    )
}

/// Original: SepiaImageEffect — identity blended with the sepia matrix by Strength.
fn sepia(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let s = clamp(num(v, "strength") / 100.0, 0.0, 1.0);
    // Zero strength changes nothing
    if s <= 0.0 {
        return same(image);
    }
    let m = [
        0.393, 0.769, 0.189, 0.0, 0.0, 0.349, 0.686, 0.168, 0.0, 0.0, 0.272, 0.534, 0.131, 0.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
    ];
    apply_color_matrix(image, &blend_with_identity(&m, s))
}

/// Original: ColorizeImageEffect — luma grey modulated by the colour, blended over the image below 100 %.
fn colorize(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let color = color_of(v, "color");
    let strength = num(v, "strength");
    // No strength: unchanged copy
    if strength <= 0.0 {
        return same(image);
    }
    let strength = strength.min(100.0);
    // 1. Grey (Rec. 709), then Modulate with the colour: channels multiply, alpha multiplies
    let filtered = map_pixels(image, |r, g, b, a, _| {
        let gray = clamp01((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0);
        let out = |c: u8| clamp_to_byte(gray * (f64::from(c) / 255.0) * 255.0);
        [
            out(color.r),
            out(color.g),
            out(color.b),
            clamp_to_byte(a * f64::from(color.a) / 255.0),
        ]
    })?;
    // 2. Full strength replaces the image; otherwise blend over it with the truncated paint alpha
    if strength >= 100.0 {
        return Ok(filtered);
    }
    composite_src_over(image, &filtered, (255.0 * (strength / 100.0)).trunc() / 255.0)
}

/// Original: LomoImageEffect — warm contrasty matrix plus a radial black vignette from 50 % of the radius.
fn lomo(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let s = clamp(num(v, "strength") / 100.0, 0.0, 1.0);
    // Zero strength changes nothing
    if s <= 0.0 {
        return same(image);
    }
    // 1. The warm matrix
    let m = [
        1.3, 0.05, -0.05, 0.0, 0.02, -0.02, 1.1, -0.02, 0.0, 0.01, -0.05, 0.0, 0.9, 0.0, -0.02, 0.0, 0.0,
        0.0, 1.0, 0.0,
    ];
    let colored = apply_color_matrix(image, &blend_with_identity(&m, s))?;
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let (cx, cy) = (width / 2.0, height / 2.0);
    let radius = (width * width + height * height).sqrt() * 0.5;
    let max_alpha = (180.0 * s).trunc() / 255.0;
    let w = image.width() as usize;
    // 2. Vignette: alpha rises linearly from 0 at half the radius to the maximum at the radius (at pixel centres)
    map_pixels(&colored, |r, g, b, a, p| {
        let x = (p % w) as f64 + 0.5;
        let y = (p / w) as f64 + 0.5;
        let t = clamp01((x - cx).hypot(y - cy) / radius);
        let va = max_alpha * clamp01((t - 0.5) / 0.5);
        // Black over the pixel: the colour darkens by (1 - va); alpha becomes va + a * (1 - va)
        let out_a = va + (a / 255.0) * (1.0 - va);
        // Fully transparent result has no colour
        if out_a <= 0.0 {
            return [0, 0, 0, 0];
        }
        let dark = |c: f64| clamp_to_byte(c * (a / 255.0) * (1.0 - va) / out_a);
        [dark(r), dark(g), dark(b), clamp_to_byte(out_a * 255.0)]
    })
}
