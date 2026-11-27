//! Legacy filters Reflection, Shadow, Sharpen and Smooth (legacy effects 35, 36, 37 and 39 of the sorted list).
//!
//! Original: `ShareX.ImageEffectsLib/Filters/{Reflection,Shadow,Sharpen,Smooth}.cs` over `SkiaImageHelpers`
//! (`AddReflection`, `AddShadow`, `BoxBlur`) and `SkiaConvolutionMatrixManager`. Ported from: `$TS image-effects/legacy/filters.ts`.
//! Deviations: the shadow mask and darkness steps work on premultiplied bytes as the Skia colour filter does.

use super::part3_support::{Definition, box_blur, define, dimension, prop, skew_image};
use crate::filters::common::{Canvas, new_image};
use crate::helpers::{read_bool, read_color, read_int, read_number, read_pair};
use crate::{EffectCategory, EffectContext, EffectError, ImageEffect, LegacyKind, number_value};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

/// A 0..1 value as a stored byte, rounded the way the engine quantizes a colour channel.
fn quantize(value: f32) -> u8 {
    (value * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// Original: the `ColorMatrix` of `Mask` — every colour channel becomes the colour, the alpha becomes `alpha * color.a * opacity`.
/// The result is premultiplied, like the bytes of the engine's bitmap.
fn mask_premultiplied(padded: &RgbaImage, color: Rgba, opacity: f32) -> Vec<u8> {
    let factor = (f32::from(color.a) / 255.0) * opacity;
    let mut out = Vec::with_capacity(padded.data().len());
    // One pixel at a time: only the alpha of the source matters
    for pixel in padded.data().as_chunks::<4>().0 {
        let [_, _, _, a] = pixel;
        let source = f32::from(*a) / 255.0;
        let alpha = (source * factor).clamp(0.0, 1.0);
        // The colour is stored premultiplied by the new alpha
        for channel in [color.r, color.g, color.b] {
            out.push(quantize(f32::from(channel) / 255.0 * alpha));
        }
        out.push(quantize(alpha));
    }
    out
}

/// Original: `Alpha(darkness)` colour matrix — the alpha of the shadow is multiplied, the colour stays.
fn darken_premultiplied(data: &mut [u8], darkness: f32) {
    // One pixel at a time
    for pixel in data.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = *pixel;
        // A transparent pixel has no colour to keep
        if a == 0 {
            continue;
        }
        let alpha = f32::from(a) / 255.0;
        let boosted = (alpha * darkness).clamp(0.0, 1.0);
        // The straight colour times the new alpha
        for (slot, channel) in pixel.iter_mut().zip([r, g, b]) {
            *slot = quantize((f32::from(channel) / 255.0 / alpha).min(1.0) * boosted);
        }
        // Alpha is adjusted only when the pixel has that channel.
        if let Some(slot) = pixel.get_mut(3) {
            *slot = quantize(boosted);
        }
    }
}

/// Premultiplied bytes as a straight picture (what reading the engine's bitmap gives).
fn straight_from_premultiplied(width: usize, height: usize, data: &[u8]) -> Result<RgbaImage, EffectError> {
    let mut out = Vec::with_capacity(data.len());
    // One pixel at a time
    for pixel in data.as_chunks::<4>().0 {
        // Transparent pixels, opaque pixels and the rest are converted differently.
        match pixel {
            // Fully transparent pixels carry no colour
            [_, _, _, 0] => out.extend_from_slice(&[0, 0, 0, 0]),
            [r, g, b, a] => {
                // Divide the premultiplied colour by the alpha, rounding to nearest
                for channel in [r, g, b] {
                    out.push(
                        ((u32::from(*channel) * 255 + u32::from(*a) / 2) / u32::from(*a)).min(255) as u8,
                    );
                }
                out.push(*a);
            }
        }
    }
    new_image(width, height, out)
}

/// Original: `Shadow` — a blurred, coloured copy of the picture's alpha behind the picture.
fn shadow(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    // 1. Property limits: opacity 0.1..1, size 0+; the darkness argument is Darkness + 1
    let opacity = (read_number(values, "Opacity", 0.6) as f32).clamp(0.1, 1.0);
    let size = read_int(values, "Size", 10).max(0);
    let darkness = (read_number(values, "Darkness", 0.0) + 1.0) as f32;
    let color = read_color(
        values,
        "Color",
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
    );
    let (offset_x, offset_y) = read_pair(values, "Offset", (0.0, 0.0));
    let (offset_x, offset_y) = (offset_x as i64, offset_y as i64);
    let (width, height) = (i64::from(image.width()), i64::from(image.height()));
    // 2. The shadow canvas is the picture plus `size` on every side, holding the masked picture in the middle
    let (shade_w, shade_h) = (width + size * 2, height + size * 2);
    let mut padded = Canvas::new(dimension(shade_w)?, dimension(shade_h)?)?;
    padded.draw_picture(image, size as f64, size as f64)?;
    let mut shade = mask_premultiplied(&padded.finish()?, color, opacity);
    // 3. Blur, then darken by scaling the alpha when the factor is above 1
    box_blur(&mut shade, shade_w as usize, shade_h as usize, size as usize);
    // A darkness above 1 multiplies the shadow alpha
    if darkness > 1.0 {
        darken_premultiplied(&mut shade, darkness);
    }
    let shade = straight_from_premultiplied(shade_w as usize, shade_h as usize, &shade)?;
    // 4. Auto resize grows the canvas by the offset; otherwise the shadow is cropped to the picture
    if read_bool(values, "AutoResize", true) {
        let mut canvas = Canvas::new(
            dimension(shade_w + offset_x.abs())?,
            dimension(shade_h + offset_y.abs())?,
        )?;
        canvas.draw_picture(&shade, offset_x.max(0) as f64, offset_y.max(0) as f64)?;
        canvas.draw_picture(
            image,
            (size).max(-offset_x + size) as f64,
            (size).max(-offset_y + size) as f64,
        )?;
        // The shadow and picture are composed, so the canvas is the result.
        return canvas.finish();
    }
    let mut canvas = Canvas::new(image.width() as usize, image.height() as usize)?;
    canvas.draw_picture(&shade, (-size + offset_x) as f64, (-size + offset_y) as f64)?;
    canvas.draw_picture(image, 0.0, 0.0)?;
    canvas.finish()
}

/// Original: `AddReflection` — the flipped picture cut to `Percentage` of the height with the alpha fading from `MaxAlpha`
/// to `MinAlpha`, stacked under the picture `Offset` pixels below it.
fn reflection(
    image: &RgbaImage,
    values: &Object,
    _context: &EffectContext,
) -> Result<RgbaImage, EffectError> {
    // 1. Property limits
    let percentage = read_int(values, "Percentage", 20).clamp(1, 100);
    let max_alpha = read_int(values, "MaxAlpha", 255).clamp(0, 255);
    let min_alpha = read_int(values, "MinAlpha", 0).clamp(0, 255);
    let offset = read_int(values, "Offset", 0);
    let skew_size = read_int(values, "SkewSize", 25);
    let (width, full_height) = (image.width() as usize, i64::from(image.height()));
    // 2. The reflection is the lower part of the picture drawn upside down
    let height = (((full_height * percentage) as f32 / 100.0) as i64).max(1);
    let mut flipped = Canvas::new(width, dimension(height)?)?;
    flipped.surface.translate(0.0, full_height as f64)?;
    flipped.surface.scale(1.0, -1.0)?;
    flipped.draw_picture(image, 0.0, 0.0)?;
    let flipped = flipped.finish()?;
    let mut data = flipped.data().to_vec();
    // Row y keeps at most the alpha of its position in the fade (integer truncation of the float)
    for (y, row) in data.chunks_exact_mut(width * 4).enumerate() {
        let fade = ((max_alpha - min_alpha) * y as i64) as f32 / (height - 1).max(1) as f32;
        let limit = ((max_alpha as f32 - fade) as i64).clamp(0, 255) as u8;
        // Cap every pixel of the row at the fade limit
        for pixel in row.as_chunks_mut::<4>().0 {
            // Only pixels with an alpha channel are capped.
            if let Some(alpha) = pixel.get_mut(3) {
                *alpha = (*alpha).min(limit);
            }
        }
    }
    let faded = new_image(width, height as usize, data)?;
    // 3. Optional skew of the reflection (the original skews even by 0, which changes nothing), then stack both
    let skewed = if read_bool(values, "Skew", false) && skew_size != 0 {
        skew_image(&faded, skew_size, 0)?
    } else {
        faded
    };
    let mut canvas = Canvas::new(
        skewed.width() as usize,
        dimension(full_height + i64::from(skewed.height()) + offset)?,
    )?;
    canvas.draw_picture(image, 0.0, 0.0)?;
    canvas.draw_picture(&skewed, 0.0, (full_height + offset) as f64)?;
    canvas.finish()
}

/// Original: `ConvolutionMatrix.Apply3x3` on straight bytes — edge pixels repeat, the alpha is copied, the clamped sum is
/// truncated by the `(byte)` cast.
fn convolve(image: &RgbaImage, kernel: &[f64; 9]) -> Result<RgbaImage, EffectError> {
    let (w, h) = (image.width() as i64, image.height() as i64);
    let data = image.data();
    let mut out = Vec::with_capacity(data.len());
    // Rows top to bottom, columns left to right; every pixel is computed from the source only
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f64; 3];
            // Weighted sum of the neighbourhood; coordinates clamp at the edges so border pixels repeat
            for fy in 0..3i64 {
                for fx in 0..3i64 {
                    let sx = (x + fx - 1).clamp(0, w - 1);
                    let sy = (y + fy - 1).clamp(0, h - 1);
                    let weight = kernel.get((fy * 3 + fx) as usize).copied().unwrap_or(0.0);
                    let at = ((sy * w + sx) * 4) as usize;
                    // Add the weighted channels of this neighbour
                    for (total, channel) in sum.iter_mut().zip(0..3) {
                        *total += weight * f64::from(data.get(at + channel).copied().unwrap_or(0));
                    }
                }
            }
            // Clamp to 0..255 and truncate; the alpha is not convolved
            out.extend(sum.map(|value| value.clamp(0.0, 255.0) as u8));
            out.push(data.get(((y * w + x) * 4 + 3) as usize).copied().unwrap_or(0));
        }
    }
    new_image(w as usize, h as usize, out)
}

/// Original: `SkiaConvolutionMatrixManager.Sharpen(11)` — factor `weight - 8`, the four neighbours `-2 / factor`.
fn sharpen(image: &RgbaImage, _values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let (weight, factor) = (11.0, 3.0);
    let edge = -2.0 / factor;
    convolve(
        image,
        &[0.0, edge, 0.0, edge, weight / factor, edge, 0.0, edge, 0.0],
    )
}

/// Original: `SkiaConvolutionMatrixManager.Smooth(1)` — every cell `1 / factor` with factor `weight + 8`.
fn smooth(image: &RgbaImage, _values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let (weight, factor) = (1.0, 9.0);
    let cell = 1.0 / factor;
    convolve(
        image,
        &[cell, cell, cell, cell, weight / factor, cell, cell, cell, cell],
    )
}

/// Legacy effects Reflection, Shadow, Sharpen and Smooth.
pub(crate) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let int = |key: &str, default: i64, text: Option<&str>| {
        prop(LegacyKind::Int, key, number_value(default as f64), text)
    };
    vec![
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "Reflection",
                name: "Reflection",
                description: "Mirrored, fading reflection under the picture.",
                parameters: vec![
                    int(
                        "Percentage",
                        20,
                        Some(
                            "Reflection height size relative to screenshot height.\nValue need to be between 1 to 100.",
                        ),
                    ),
                    int(
                        "MaxAlpha",
                        255,
                        Some(
                            "Reflection transparency start from this value to MinAlpha.\nValue need to be between 0 to 255.",
                        ),
                    ),
                    int(
                        "MinAlpha",
                        0,
                        Some(
                            "Reflection transparency start from MaxAlpha to this value.\nValue need to be between 0 to 255.",
                        ),
                    ),
                    int(
                        "Offset",
                        0,
                        Some("Reflection start position will be: Screenshot height + Offset"),
                    ),
                    prop(
                        LegacyKind::Flag,
                        "Skew",
                        Value::Bool(false),
                        Some("Adding skew to reflection from bottom left to bottom right."),
                    ),
                    int("SkewSize", 25, Some("How much pixel skew left to right.")),
                ],
                apply: Arc::new(reflection),
            },
        ),
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "Shadow",
                name: "Shadow",
                description: "Drop shadow.",
                parameters: vec![
                    prop(
                        LegacyKind::Number,
                        "Opacity",
                        number_value(0.6),
                        Some("Choose a value between 0.1 and 1.0"),
                    ),
                    int("Size", 10, None),
                    prop(LegacyKind::Number, "Darkness", number_value(0.0), None),
                    prop(
                        LegacyKind::ColorText,
                        "Color",
                        Value::String("Black".to_owned()),
                        None,
                    ),
                    prop(
                        LegacyKind::Point,
                        "Offset",
                        Value::String("0, 0".to_owned()),
                        None,
                    ),
                    prop(LegacyKind::Flag, "AutoResize", Value::Bool(true), None),
                ],
                apply: Arc::new(shadow),
            },
        ),
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "Sharpen",
                name: "Sharpen",
                description: "Sharpen.",
                parameters: Vec::new(),
                apply: Arc::new(sharpen),
            },
        ),
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "Smooth",
                name: "Smooth",
                description: "Smooth.",
                parameters: Vec::new(),
                apply: Arc::new(smooth),
            },
        ),
    ]
}
