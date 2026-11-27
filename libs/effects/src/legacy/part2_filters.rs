//! Legacy filter effects 24..31 of the sorted list: Blur, ColorDepth, EdgeDetect, Emboss, GaussianBlur, MatrixConvolution,
//! MeanRemoval and (with them in this file) RGBSplit and Pixelate.
//!
//! Original: `ShareX.ImageEffectsLib/Filters/{Blur,ColorDepth,EdgeDetect,Emboss,GaussianBlur,MatrixConvolution,MeanRemoval,
//! RGBSplit,Pixelate}.cs`. Ported from: `$TS image-effects/legacy/filters.ts`.

use super::part1_define::{LegacyBody, LegacySpec, define_legacy, property};
use super::part2_support::{
    Kernel, box_blur, convolve, edge_detect_kernel, emboss_kernel, gaussian_kernel, mean_removal_kernel,
};
use crate::EffectParam;
use crate::filters::common::{new_image, rect, to_byte};
use crate::helpers::{read_color, read_int, read_number, read_pair};
use crate::{EffectCategory, EffectError, ImageEffect, LegacyKind, number_value};
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::{Image, Paint, PaintStyle, RgbaImage, Sampling, Shader, StrokeJoin, Surface, TileMode};
use sx_sharex_json::Value;

/// Opaque black, the default of the border colours.
const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

/// Builds a filter of the legacy list.
fn filter(
    type_name: &str,
    name: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    apply: LegacyBody,
) -> Arc<dyn ImageEffect> {
    define_legacy(
        EffectCategory::Filters,
        LegacySpec {
            type_name,
            name,
            description,
            parameters,
            apply,
        },
    )
}

/// A filter that runs one fixed kernel.
fn kernel_filter(
    type_name: &str,
    name: &str,
    description: &str,
    build: fn() -> Kernel,
) -> Arc<dyn ImageEffect> {
    filter(
        type_name,
        name,
        description,
        Vec::new(),
        Arc::new(move |image, _, _| convolve(image, &build())),
    )
}

/// Original: `Blur` — radius at least 3 and odd (the property setter), then the box blur.
fn blur() -> Arc<dyn ImageEffect> {
    filter(
        "Blur",
        "Blur",
        "Blurs the image with a box filter.",
        vec![property(LegacyKind::Int, "Radius", number_value(15.0), None)],
        Arc::new(|image, values, _| {
            // The property keeps the radius at 3 or more
            let mut radius = read_int(values, "Radius", 15).max(3);
            // An even radius becomes the next odd one
            if radius % 2 == 0 {
                radius += 1;
            }
            box_blur(image, radius)
        }),
    )
}

/// Original: `ColorDepth` — every colour channel snapped to the nearest of `2^bits` levels.
fn color_depth() -> Arc<dyn ImageEffect> {
    filter(
        "ColorDepth",
        "Color depth",
        "Reduces the number of colors per channel.",
        vec![property(
            LegacyKind::Int,
            "BitsPerChannel",
            number_value(4.0),
            None,
        )],
        Arc::new(|image, values, _| {
            // The property clamps the bits to 1..8
            let bits = read_int(values, "BitsPerChannel", 4).clamp(1, 8);
            // Distance between two levels
            let interval = 255.0 / (2f64.powi(bits as i32) - 1.0);
            let mut data = image.data().to_vec();
            // R, G and B are remapped to the nearest multiple of the interval (banker's rounding twice); alpha stays
            for pixel in data.as_chunks_mut::<4>().0 {
                for channel in pixel.iter_mut().take(3) {
                    let level = round_half_even(f64::from(*channel) / interval);
                    *channel = round_half_even(level * interval).clamp(0.0, 255.0) as u8;
                }
            }
            new_image(image.width() as usize, image.height() as usize, data)
        }),
    )
}

/// Original: `GaussianBlur` — radius at least 1, a kernel of `2r + 1` cells with sigma `r / 3`, applied in two passes.
fn gaussian_blur() -> Arc<dyn ImageEffect> {
    filter(
        "GaussianBlur",
        "Gaussian blur",
        "Blurs the image with a Gaussian kernel.",
        vec![property(LegacyKind::Int, "Radius", number_value(15.0), None)],
        Arc::new(|image, values, _| {
            // The property keeps the radius at 1 or more
            let radius = read_int(values, "Radius", 15).max(1);
            let size = (radius * 2 + 1) as usize;
            // 1. The horizontal kernel: one row of weights
            let horizontal = gaussian_kernel(1, size, radius as f64 / 3.0);
            // 2. The vertical kernel carries the same weights as one column
            let vertical = Kernel {
                width: 1,
                height: size,
                values: horizontal.values.clone(),
                offset: 0.0,
                consider_alpha: true,
            };
            convolve(&convolve(image, &horizontal)?, &vertical)
        }),
    )
}

/// Original: `MatrixConvolution` — the nine cells divided by the factor, plus a byte offset.
fn matrix_convolution() -> Arc<dyn ImageEffect> {
    let mut parameters = Vec::new();
    // X is the column and Y the row; the centre cell defaults to 1 (the identity)
    for y in 0..3 {
        for x in 0..3 {
            // The identity kernel has a 1 in the centre.
            let default = if x == 1 && y == 1 { 1.0 } else { 0.0 };
            parameters.push(property(
                LegacyKind::Int,
                &format!("X{x}Y{y}"),
                number_value(default),
                None,
            ));
        }
    }
    parameters.push(property(LegacyKind::Number, "Factor", number_value(1.0), None));
    parameters.push(property(LegacyKind::Int, "Offset", number_value(0.0), None));
    filter(
        "MatrixConvolution",
        "Convolution matrix",
        "Applies a custom 3x3 convolution matrix.",
        parameters,
        Arc::new(|image, values, _| {
            let factor = read_number(values, "Factor", 1.0);
            let mut cells = Vec::with_capacity(9);
            // Row-major: each cell is its stored integer divided by the factor (double precision)
            for y in 0..3 {
                for x in 0..3 {
                    // The identity kernel has a 1 in the centre.
                    let default = if x == 1 && y == 1 { 1 } else { 0 };
                    cells.push(read_int(values, &format!("X{x}Y{y}"), default) as f64 / factor);
                }
            }
            let kernel = Kernel {
                width: 3,
                height: 3,
                values: cells,
                // The offset is a byte
                offset: read_int(values, "Offset", 0).clamp(0, 255) as f64,
                consider_alpha: false,
            };
            convolve(image, &kernel)
        }),
    )
}

/// The source pixel a channel is taken from: the position moved by the offset and clamped into the picture.
fn shifted_index(x: usize, y: usize, shift: (i64, i64), width: usize, height: usize) -> usize {
    let sx = (x as i64 - shift.0).clamp(0, width as i64 - 1) as usize;
    let sy = (y as i64 - shift.1).clamp(0, height as i64 - 1) as usize;
    (sy * width + sx) * 4
}

/// Original: `RGBSplit` — each channel comes from its own shifted position and is multiplied by that pixel's alpha.
fn rgb_split() -> Arc<dyn ImageEffect> {
    filter(
        "RGBSplit",
        "RGB split",
        "Shifts the red, green and blue channels apart.",
        vec![
            property(LegacyKind::Point, "OffsetRed", Value::from("-5, 0"), None),
            property(LegacyKind::Point, "OffsetGreen", Value::from("0, 0"), None),
            property(LegacyKind::Point, "OffsetBlue", Value::from("5, 0"), None),
        ],
        Arc::new(|image, values, _| {
            let shift = |key: &str, default: (f64, f64)| {
                let (x, y) = read_pair(values, key, default);
                (x as i64, y as i64)
            };
            let (red, green, blue) = (
                shift("OffsetRed", (-5.0, 0.0)),
                shift("OffsetGreen", (0.0, 0.0)),
                shift("OffsetBlue", (5.0, 0.0)),
            );
            let (w, h) = (image.width() as usize, image.height() as usize);
            let source = image.data();
            let at = |i: usize| i64::from(source.get(i).copied().unwrap_or(0));
            let mut out = vec![0u8; source.len()];
            // An empty picture has no pixels to move
            if w == 0 || h == 0 {
                return new_image(w, h, out);
            }
            // Every output pixel takes each channel from its own shifted source position
            for y in 0..h {
                for x in 0..w {
                    let r = shifted_index(x, y, red, w, h);
                    let g = shifted_index(x, y, green, w, h);
                    let b = shifted_index(x, y, blue, w, h);
                    let o = (y * w + x) * 4;
                    // Channel times its own alpha and the alpha mean use integer math (truncating)
                    let pixel = [
                        at(r) * at(r + 3) / 255,
                        at(g + 1) * at(g + 3) / 255,
                        at(b + 2) * at(b + 3) / 255,
                        (at(r + 3) + at(g + 3) + at(b + 3)) / 3,
                    ];
                    // Write each shifted channel into the output pixel.
                    for (c, value) in pixel.into_iter().enumerate() {
                        // Skip channels that fall outside the buffer.
                        if let Some(slot) = out.get_mut(o + c) {
                            *slot = value as u8;
                        }
                    }
                }
            }
            new_image(w, h, out)
        }),
    )
}

/// Original: `Pixelate` cell average — the alpha-weighted mean colour of one cell in single precision (`SkiaImageHelpers`).
fn cell_average(source: &[u8], width: usize, x: usize, y: usize, x_limit: usize, y_limit: usize) -> [u8; 4] {
    let at = |i: usize| f32::from(source.get(i).copied().unwrap_or(0));
    let pixel_count = ((x_limit - x) * (y_limit - y)) as f32;
    let (mut r, mut g, mut b, mut a, mut weighted) = (0f32, 0f32, 0f32, 0f32, 0f32);
    // Sum the cell, weighting every pixel by its own alpha
    for y2 in y..y_limit {
        for x2 in x..x_limit {
            let i = (y2 * width + x2) * 4;
            let weight = at(i + 3) / 255.0;
            r += at(i) * weight;
            g += at(i + 1) * weight;
            b += at(i + 2) * weight;
            a += at(i + 3) * weight;
            weighted += weight;
        }
    }
    // The C# `(byte)` of a float: NaN (a fully transparent cell) is 0
    let byte = |value: f32| to_byte(f64::from(value));
    [
        byte(r / weighted),
        byte(g / weighted),
        byte(b / weighted),
        byte(a / pixel_count),
    ]
}

/// The grid of a pixelated picture: one cell texture holding an inset stroked rectangle, repeated over the picture.
fn draw_grid(
    pixelated: &RgbaImage,
    size: usize,
    border: usize,
    color: Rgba,
) -> Result<RgbaImage, EffectError> {
    let (w, h) = (pixelated.width(), pixelated.height());
    // 1. The cell texture: a rectangle inset by half the pen so the pen stays inside the cell
    let mut cell = Surface::new(size as u32, size as u32)?;
    let pen = Paint {
        color,
        style: PaintStyle::Stroke,
        stroke_width: border as f64,
        join: StrokeJoin::Round,
        ..Paint::default()
    };
    let inset = border as f64 / 2.0;
    let side = (size as f64 - border as f64).max(0.0);
    cell.draw_rect(rect(inset, inset, side, side), &pen)?;
    // 2. The picture first, then the repeated texture over the whole area
    let mut surface = Surface::new(w, h)?;
    surface.draw_image(&Image::from_rgba(pixelated)?, 0.0, 0.0, None)?;
    let texture = Shader::image(&cell.snapshot(), TileMode::Repeat, Sampling::Nearest)?;
    let brush = Paint {
        shader: Some(texture),
        ..Paint::default()
    };
    surface.draw_rect(rect(0.0, 0.0, f64::from(w), f64::from(h)), &brush)?;
    Ok(surface.read_rgba()?)
}

/// Original: `Pixelate` — every `size` x `size` cell becomes its average colour, optionally with a grid line.
fn pixelate() -> Arc<dyn ImageEffect> {
    filter(
        "Pixelate",
        "Pixelate",
        "Replaces blocks of pixels with their average color.",
        vec![
            property(LegacyKind::Int, "Size", number_value(10.0), None),
            property(LegacyKind::Int, "BorderSize", number_value(0.0), None),
            property(LegacyKind::ColorText, "BorderColor", Value::from("Black"), None),
        ],
        Arc::new(|image, values, _| {
            // The properties keep the size at 2+ and the border at 0+
            let size = read_int(values, "Size", 10).max(2) as usize;
            let border = read_int(values, "BorderSize", 0).max(0) as usize;
            let border_color = read_color(values, "BorderColor", BLACK);
            let (w, h) = (image.width() as usize, image.height() as usize);
            let source = image.data();
            let mut out = source.to_vec();
            // 1. Each cell is filled with its average
            for y in (0..h).step_by(size) {
                for x in (0..w).step_by(size) {
                    let (x_limit, y_limit) = ((x + size).min(w), (y + size).min(h));
                    let average = cell_average(source, w, x, y, x_limit, y_limit);
                    // Fill the whole cell
                    for y2 in y..y_limit {
                        for x2 in x..x_limit {
                            let o = (y2 * w + x2) * 4;
                            // Skip pixels that fall outside the buffer.
                            if let Some(slot) = out.get_mut(o..o + 4) {
                                slot.copy_from_slice(&average);
                            }
                        }
                    }
                }
            }
            let pixelated = new_image(w, h, out)?;
            // 2. No grid line requested (or an invisible one)
            if border == 0 || border_color.a == 0 {
                return Ok(pixelated);
            }
            draw_grid(&pixelated, size, border, border_color)
        }),
    )
}

/// The filters of this file in the order of the sorted list.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        blur(),
        color_depth(),
        kernel_filter(
            "EdgeDetect",
            "Edge detect",
            "Highlights the edges.",
            edge_detect_kernel,
        ),
        kernel_filter(
            "Emboss",
            "Emboss",
            "Gives the image a relief look.",
            emboss_kernel,
        ),
        gaussian_blur(),
    ]
}

/// The filters 30 and 31 plus the three that follow them (sorted: MatrixConvolution, MeanRemoval, Outline, Pixelate, RGBSplit).
pub(super) fn tail_effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        matrix_convolution(),
        kernel_filter(
            "MeanRemoval",
            "Mean removal",
            "Sharpens by removing the local mean.",
            mean_removal_kernel,
        ),
        pixelate(),
        rgb_split(),
    ]
}
