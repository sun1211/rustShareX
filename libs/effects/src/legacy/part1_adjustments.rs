//! The 15 legacy adjustment effects (original: `ShareX.ImageEffectsLib/Adjustments/*.cs`).
//!
//! Ported from: `$TS image-effects/legacy/adjustments.ts`. Thirteen run a colour matrix or the gamma table; ReplaceColor and
//! SelectiveColor are the two pixel loops. Pixels are read and written as the original's unpremultiplied buffer does: a fully
//! transparent pixel is stored as 0, 0, 0, 0 because the Skia bitmap is premultiplied.

use super::part1_define::{LegacyBody, LegacySpec, define_legacy, property};
use super::part1_matrices::{self as matrices, Matrix};
use crate::adjustments::pixels::{image_of, map_pixels};
use crate::helpers::{TRANSPARENT, read_bool, read_color, read_int, read_number};
use crate::{EffectCategory, ImageEffect, LegacyKind, number_value};
use std::sync::Arc;
use sx_color::{Rgba, colors_are_close, lerp_color, perceived_brightness, round_half_even};
use sx_sharex_json::{Object, Value};

/// The shown names that differ from `GetProperName(type name)` (the `Description` attribute of the class).
const WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};
const RED: Rgba = Rgba {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

/// One matrix effect: the matrix comes from the stored values, the picture goes through it.
fn matrix_body(build: fn(&Object) -> Matrix) -> LegacyBody {
    Arc::new(move |image, values, _| matrices::apply(image, &build(values)))
}

/// A float property of the original (`float Value`): the stored number narrowed to single precision.
fn float_of(values: &Object, key: &str, fallback: f64) -> f32 {
    read_number(values, key, fallback) as f32
}

/// The `Value` property shared by most matrix effects.
fn value_property(default_value: f64, description: Option<&str>) -> crate::EffectParam {
    property(
        LegacyKind::Number,
        "Value",
        number_value(default_value),
        description,
    )
}

/// Builds an adjustment from its parts.
fn adjustment(
    type_name: &str,
    name: &str,
    description: &str,
    parameters: Vec<crate::EffectParam>,
    apply: LegacyBody,
) -> Arc<dyn ImageEffect> {
    define_legacy(
        EffectCategory::Adjustments,
        LegacySpec {
            type_name,
            name,
            description,
            parameters,
            apply,
        },
    )
}

/// The 15 adjustments in the order of the sorted original file list.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        alpha(),
        black_white(),
        brightness(),
        colorize(),
        contrast(),
        gamma(),
        grayscale(),
        hue(),
        inverse(),
        matrix_color(),
        polaroid(),
        replace_color(),
        saturation(),
        selective_color(),
        sepia(),
    ]
}

/// Original: Alpha — pixel alpha = alpha * Value + Addition.
fn alpha() -> Arc<dyn ImageEffect> {
    adjustment(
        "Alpha",
        "Alpha",
        "Pixel alpha = Pixel alpha * Value + Addition",
        vec![
            value_property(
                1.0,
                Some("Pixel alpha = Pixel alpha * Value\r\nExample 0.5 will decrease alpha of pixel 50%"),
            ),
            property(
                LegacyKind::Number,
                "Addition",
                number_value(0.0),
                Some(
                    "Pixel alpha = Pixel alpha + Addition\r\nExample 0.5 will increase alpha of pixel 127.5",
                ),
            ),
        ],
        matrix_body(|v| matrices::alpha(float_of(v, "Value", 1.0), float_of(v, "Addition", 0.0))),
    )
}

/// Original: BlackWhite.
fn black_white() -> Arc<dyn ImageEffect> {
    adjustment(
        "BlackWhite",
        "Black & white",
        "Turns the image black and white.",
        Vec::new(),
        matrix_body(|_| matrices::black_white()),
    )
}

/// Original: Brightness — pixel colour + Value.
fn brightness() -> Arc<dyn ImageEffect> {
    adjustment(
        "Brightness",
        "Brightness",
        "Pixel color = Pixel color + Value",
        vec![value_property(
            0.0,
            Some("Pixel color = Pixel color + Value\r\nExample 0.5 will increase color of pixel 127.5"),
        )],
        matrix_body(|v| matrices::brightness(float_of(v, "Value", 0.0))),
    )
}

/// Original: Colorize — the colour's luminance mixed in by Value.
fn colorize() -> Arc<dyn ImageEffect> {
    adjustment(
        "Colorize",
        "Colorize",
        "Tints the image with a color.",
        vec![
            property(LegacyKind::ColorText, "Color", Value::from("Red"), None),
            value_property(0.0, None),
        ],
        matrix_body(|v| matrices::colorize(read_color(v, "Color", RED), float_of(v, "Value", 0.0))),
    )
}

/// Original: Contrast — pixel colour * Value.
fn contrast() -> Arc<dyn ImageEffect> {
    adjustment(
        "Contrast",
        "Contrast",
        "Pixel color = Pixel color * Value",
        vec![value_property(
            1.0,
            Some("Pixel color = Pixel color * Value\r\nExample 1.5 will increase color of pixel 50%"),
        )],
        matrix_body(|v| matrices::contrast(float_of(v, "Value", 1.0))),
    )
}

/// Original: `ChangeGamma` — a 256 entry table per colour channel, alpha untouched.
fn gamma() -> Arc<dyn ImageEffect> {
    adjustment(
        "Gamma",
        "Gamma",
        "Changes the gamma. Min 0.1, Max 5.0",
        vec![value_property(1.0, Some("Min 0.1, Max 5.0"))],
        Arc::new(|image, values, _| {
            // 1. The value is clamped to 0.1..5 in single precision
            let value = float_of(values, "Value", 1.0).clamp(0.1, 5.0);
            // 2. The exponent is a float division widened to double before Math.Pow
            let exponent = f64::from(1.0f32 / value);
            let mut table = [0u8; 256];
            // 3. table[x] = clamp(round_half_even(255 * (x / 255)^exponent), 0, 255)
            for (level, slot) in table.iter_mut().enumerate() {
                let mapped = 255.0 * (level as f64 / 255.0).powf(exponent);
                *slot = round_half_even(mapped).clamp(0.0, 255.0) as u8;
            }
            map_pixels(image, |r, g, b, a, _| {
                // A fully transparent pixel is 0, 0, 0, 0 in the premultiplied bitmap and the table keeps 0 at 0
                if a == 0.0 {
                    return [0, 0, 0, 0];
                }
                [table[r as usize], table[g as usize], table[b as usize], a as u8]
            })
        }),
    )
}

/// Original: Grayscale.
fn grayscale() -> Arc<dyn ImageEffect> {
    adjustment(
        "Grayscale",
        "Grayscale",
        "Turns the image gray.",
        vec![value_property(1.0, None)],
        matrix_body(|v| matrices::grayscale(float_of(v, "Value", 1.0))),
    )
}

/// Original: Hue — rotates the hue by Angle degrees.
fn hue() -> Arc<dyn ImageEffect> {
    adjustment(
        "Hue",
        "Hue",
        "Rotates the hue. From 0 to 360",
        vec![property(
            LegacyKind::Number,
            "Angle",
            number_value(0.0),
            Some("From 0 to 360"),
        )],
        matrix_body(|v| matrices::hue(float_of(v, "Angle", 0.0))),
    )
}

/// Original: Inverse.
fn inverse() -> Arc<dyn ImageEffect> {
    adjustment(
        "Inverse",
        "Inverse",
        "Inverts the colors.",
        Vec::new(),
        matrix_body(|_| matrices::inverse()),
    )
}

/// The 20 members of the original's colour matrix, in declaration order: row = output channel, column = source channel.
const MATRIX_KEYS: [&str; 20] = [
    "Rr", "Rg", "Rb", "Ra", "Ro", "Gr", "Gg", "Gb", "Ga", "Go", "Br", "Bg", "Bb", "Ba", "Bo", "Ar", "Ag",
    "Ab", "Aa", "Ao",
];

/// The default of a matrix member: 1 on the diagonal (Rr, Gg, Bb, Aa), 0 elsewhere.
fn matrix_default(key: &str) -> f64 {
    let bytes = key.as_bytes();
    // The first two letters name the same channel on the diagonal; the offsets (`o`) never do
    if bytes[0].to_ascii_lowercase() == bytes[1] {
        1.0
    } else {
        0.0
    }
}

/// Original: MatrixColor — a custom colour matrix of 20 numbers.
fn matrix_color() -> Arc<dyn ImageEffect> {
    let parameters = MATRIX_KEYS
        .iter()
        .map(|key| {
            let description =
                (*key == "Rr").then_some("Red = (Red * Rr) + (Green * Rg) + (Blue * Rb) + (Alpha * Ra) + Ro");
            property(
                LegacyKind::Number,
                key,
                number_value(matrix_default(key)),
                description,
            )
        })
        .collect();
    adjustment(
        "MatrixColor",
        "Color matrix",
        "Applies a custom color matrix.",
        parameters,
        matrix_body(|v| {
            // 1. Read the 20 numbers by name, defaulting to the identity matrix
            let n = |key: &str| float_of(v, key, matrix_default(key));
            // 2. The original builds the 5x5 with the source channels as rows: Rr, Gr, Br, Ar come first
            [
                [n("Rr"), n("Gr"), n("Br"), n("Ar"), 0.0],
                [n("Rg"), n("Gg"), n("Bg"), n("Ag"), 0.0],
                [n("Rb"), n("Gb"), n("Bb"), n("Ab"), 0.0],
                [n("Ra"), n("Ga"), n("Ba"), n("Aa"), 0.0],
                [n("Ro"), n("Go"), n("Bo"), n("Ao"), 1.0],
            ]
        }),
    )
}

/// Original: Polaroid.
fn polaroid() -> Arc<dyn ImageEffect> {
    adjustment(
        "Polaroid",
        "Polaroid",
        "Polaroid film look.",
        Vec::new(),
        matrix_body(|_| matrices::polaroid()),
    )
}

/// A pixel as the premultiplied bitmap holds it: fully transparent pixels carry no colour.
fn normalized(color: Rgba) -> Rgba {
    // Zero alpha wipes the colour channels
    if color.a == 0 {
        return Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        };
    }
    color
}

/// Original: `SkiaImageHelpers.ReplaceColor`.
fn replace_color() -> Arc<dyn ImageEffect> {
    adjustment(
        "ReplaceColor",
        "Replace color",
        "Replaces one color with another.",
        vec![
            property(LegacyKind::ColorText, "SourceColor", Value::from("White"), None),
            property(LegacyKind::Flag, "AutoSourceColor", Value::Bool(false), None),
            property(
                LegacyKind::ColorText,
                "TargetColor",
                Value::from("Transparent"),
                None,
            ),
            property(LegacyKind::Int, "Threshold", number_value(0.0), None),
        ],
        Arc::new(|image, values, _| {
            let mut source = normalized(read_color(values, "SourceColor", WHITE));
            let target = normalized(read_color(values, "TargetColor", TRANSPARENT));
            // The threshold is an int; a value beyond the int range saturates
            let threshold =
                read_int(values, "Threshold", 0).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            let data = image.data();
            // 1. Auto source: the top-left pixel is the colour to replace
            if read_bool(values, "AutoSourceColor", false) {
                source = normalized(Rgba {
                    r: data[0],
                    g: data[1],
                    b: data[2],
                    a: data[3],
                });
            }
            let mut out = Vec::with_capacity(data.len());
            // 2. Exact match of all four channels without a threshold, otherwise a summed RGB distance (alpha is ignored)
            for pixel in data.as_chunks::<4>().0 {
                let color = normalized(Rgba {
                    r: pixel[0],
                    g: pixel[1],
                    b: pixel[2],
                    a: pixel[3],
                });
                // Without a threshold all four channels must match, else the distance decides
                let matches = if threshold == 0 {
                    color == source
                } else {
                    colors_are_close(&color, &source, threshold)
                };
                // 3. A matching pixel becomes the target colour including its alpha
                let result = if matches { target } else { color };
                out.extend_from_slice(&[result.r, result.g, result.b, result.a]);
            }
            image_of(image.width(), image.height(), out)
        }),
    )
}

/// Original: Saturation.
fn saturation() -> Arc<dyn ImageEffect> {
    adjustment(
        "Saturation",
        "Saturation",
        "Changes the color saturation.",
        vec![value_property(1.0, None)],
        matrix_body(|v| matrices::saturation(float_of(v, "Value", 1.0))),
    )
}

/// The palette of `SelectiveColor`: one colour per distinct perceived brightness, the first one winning.
fn palette_of(light: Rgba, dark: Rgba, size: i64) -> Vec<(i32, Rgba)> {
    let mut palette: Vec<(i32, Rgba)> = Vec::new();
    // Step i of the blend: 0 is the light colour and size - 1 the dark colour
    for step in 0..size {
        // The fraction is a float division, like `(float)i / (paletteSize - 1)`
        let amount = f64::from(step as f32 / (size - 1) as f32);
        let color = lerp_color(&light, &dark, amount);
        let key = perceived_brightness(&color);
        // A brightness that is already in the palette keeps its first colour
        if !palette.iter().any(|(existing, _)| *existing == key) {
            palette.push((key, color));
        }
    }
    palette
}

/// Original: `SkiaImageHelpers.SelectiveColor` — every pixel takes the palette colour of the closest brightness.
fn selective_color() -> Arc<dyn ImageEffect> {
    adjustment(
        "SelectiveColor",
        "Selective color",
        "Maps every pixel onto a palette between a light and a dark color.",
        vec![
            property(LegacyKind::ColorText, "LightColor", Value::from("White"), None),
            property(LegacyKind::ColorText, "DarkColor", Value::from("Black"), None),
            property(LegacyKind::Int, "PaletteSize", number_value(10.0), None),
        ],
        Arc::new(|image, values, _| {
            // 1. The palette size is clamped to 2..100 by the effect
            let size = read_int(values, "PaletteSize", 10).clamp(2, 100);
            let light = read_color(values, "LightColor", WHITE);
            let dark = read_color(values, "DarkColor", BLACK);
            let palette = palette_of(light, dark, size);
            let data = image.data();
            let mut out = Vec::with_capacity(data.len());
            // 2. Every pixel takes the palette colour with the closest brightness; alpha is kept
            for pixel in data.as_chunks::<4>().0 {
                let color = normalized(Rgba {
                    r: pixel[0],
                    g: pixel[1],
                    b: pixel[2],
                    a: pixel[3],
                });
                let brightness = perceived_brightness(&color);
                let mut best = palette[0];
                // The original's Aggregate keeps the current entry only when it is strictly closer, so the last of equals wins
                for entry in &palette[1..] {
                    // The later entry replaces the kept one unless the kept one is strictly closer
                    if (best.0 - brightness).abs() >= (entry.0 - brightness).abs() {
                        best = *entry;
                    }
                }
                let result = normalized(Rgba {
                    r: best.1.r,
                    g: best.1.g,
                    b: best.1.b,
                    a: color.a,
                });
                out.extend_from_slice(&[result.r, result.g, result.b, result.a]);
            }
            image_of(image.width(), image.height(), out)
        }),
    )
}

/// Original: Sepia.
fn sepia() -> Arc<dyn ImageEffect> {
    adjustment(
        "Sepia",
        "Sepia",
        "Sepia tone.",
        vec![value_property(1.0, None)],
        matrix_body(|v| matrices::sepia(float_of(v, "Value", 1.0))),
    )
}
