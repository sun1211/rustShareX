//! Legacy manipulations AutoCrop, Canvas, Crop, Flip and ForceProportions (legacy effects 42..46 of the sorted list).
//!
//! Original: `ShareX.ImageEffectsLib/Manipulations/{AutoCrop,Canvas,Crop,Flip,ForceProportions}.cs` over `SkiaImageHelpers`
//! (`AutoCropImage`, `AddCanvas`, `CropBitmap`, `Flip`). Ported from: `$TS image-effects/legacy/manipulations.ts`.
//! Deviations: a crop rectangle that `CropBitmap` rejects (null in the original) keeps the picture; the proportions of
//! ForceProportions are divided in single precision like the original floats (the `$TS` used doubles).

use super::part3_support::{
    Definition, add_canvas, choice, crop_rect, define, dimension, image_of, pixels_of, prop,
};
use crate::filters::common::Canvas;
use crate::helpers::{read_bool, read_color, read_enum_value, read_int, read_margins, read_sides};
use crate::{EffectCategory, EffectContext, EffectError, ImageEffect, LegacyKind, number_value};
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

/// `ImageSides.Top`.
const TOP: i64 = 1;
/// `ImageSides.Bottom`.
const BOTTOM: i64 = 2;
/// `ImageSides.Left`.
const LEFT: i64 = 4;
/// `ImageSides.Right`.
const RIGHT: i64 = 8;

/// The picture, unchanged (the original returns the same bitmap).
fn unchanged(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    Ok(image.clone())
}

/// Original: `AutoCropImage(bmp, sameColorCrop: true, sides, padding)` — removes the border that has the colour of the
/// top-left pixel on the chosen sides.
fn auto_crop(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let sides = read_sides(values, "Sides", 15);
    let padding = read_int(values, "Padding", 0);
    let (width, height) = (image.width() as usize, image.height() as usize);
    let pixels = pixels_of(image);
    let argb = |p: &[u8; 4]| {
        (u32::from(p[3]) << 24) | (u32::from(p[0]) << 16) | (u32::from(p[1]) << 8) | u32::from(p[2])
    };
    let reference = pixels.first().map_or(0, argb);
    // A transparent reference compares the alpha byte only (mask 0xFF000000)
    let mask = if reference >> 24 == 0 {
        0xFF00_0000
    } else {
        0xFFFF_FFFF
    };
    let differs = |x: usize, y: usize| {
        pixels
            .get(y * width + x)
            .is_some_and(|p| argb(p) & mask != reference & mask)
    };
    let column_differs = |x: usize| (0..height).any(|y| differs(x, y));
    let row_differs = |y: usize| (0..width).any(|x| differs(x, y));
    let (mut crop_x, mut crop_y, mut crop_w, mut crop_h) = (0usize, 0usize, width, height);
    // 1. Left: first column that has a differing pixel; none at all means the picture is one colour and is kept as it is
    // 1. Find the first differing column from the left.
    if sides & LEFT != 0 {
        // A fully uniform picture is returned unchanged.
        match (0..width).find(|&x| column_differs(x)) {
            Some(x) => {
                crop_x = x;
                crop_w -= x;
            }
            // No differing column means nothing to crop.
            None => return unchanged(image),
        }
    }
    // 2. Top: first row that has a differing pixel
    if sides & TOP != 0
        && let Some(y) = (0..height).find(|&y| row_differs(y))
    {
        crop_y = y;
        crop_h -= y;
    }
    // 3. Right: last column that has a differing pixel (the reference stays the top-left pixel)
    if sides & RIGHT != 0
        && let Some(x) = (0..width).rev().find(|&x| column_differs(x))
    {
        crop_w = (x + 1).saturating_sub(crop_x);
    }
    // 4. Bottom: last row that has a differing pixel
    if sides & BOTTOM != 0
        && let Some(y) = (0..height).rev().find(|&y| row_differs(y))
    {
        crop_h = (y + 1).saturating_sub(crop_y);
    }
    // 5. Unchanged rectangle: nothing to crop
    if crop_x == 0 && crop_y == 0 && crop_w == width && crop_h == height {
        return unchanged(image);
    }
    // 6. A rectangle `CropBitmap` rejects keeps the picture
    let Some(cropped) = crop_rect(image, crop_x as i64, crop_y as i64, crop_w as i64, crop_h as i64)? else {
        return unchanged(image);
    };
    // 7. Padding grows the canvas again with the top-left colour of the source
    if padding > 0 {
        let [r, g, b, a] = pixels.first().copied().unwrap_or([0; 4]);
        let padded = add_canvas(&cropped, [padding; 4], Rgba { r, g, b, a })?;
        // Fall back to the cropped picture when no padding was added.
        return Ok(padded.unwrap_or(cropped));
    }
    Ok(cropped)
}

/// Original: `Canvas` — margins around the picture, absolute or as a percentage of the picture size.
fn canvas(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let [mut left, mut top, mut right, mut bottom] =
        read_margins(values, "Margin", [0.0; 4]).map(|side| side as i64);
    // 1. Percentages are of the picture size, rounded half to even (single precision like the original)
    if read_enum_value(
        values,
        "MarginMode",
        &["AbsoluteSize", "PercentageOfCanvas"],
        "AbsoluteSize",
    ) == "PercentageOfCanvas"
    {
        let percent = |side: i64, dimension: u32| {
            round_half_even(f64::from((side as f32 / 100.0) * dimension as f32)) as i64
        };
        left = percent(left, image.width());
        right = percent(right, image.width());
        top = percent(top, image.height());
        bottom = percent(bottom, image.height());
    }
    // 2. AddCanvas gives nothing when the margins are empty, and the picture is kept
    let color = read_color(values, "Color", super::part3_support::CLEAR);
    Ok(add_canvas(image, [left, top, right, bottom], color)?.unwrap_or_else(|| image.clone()))
}

/// Original: `Crop` — cuts the margins off the picture.
fn crop(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let [left, top, right, bottom] = read_margins(values, "Margin", [0.0; 4]).map(|side| side as i64);
    // 1. A negative side makes the setter ignore the whole value, so the margin stays 0, 0, 0, 0
    if left < 0 || top < 0 || right < 0 || bottom < 0 {
        return unchanged(image);
    }
    // 2. Margin.All == 0 means all four sides are zero: nothing to cut
    if left == 0 && top == 0 && right == 0 && bottom == 0 {
        return unchanged(image);
    }
    // 3. A rectangle `CropBitmap` rejects (empty or outside) keeps the picture
    let (width, height) = (i64::from(image.width()), i64::from(image.height()));
    Ok(
        crop_rect(image, left, top, width - left - right, height - top - bottom)?
            .unwrap_or_else(|| image.clone()),
    )
}

/// Original: `Flip` — mirrors the picture horizontally, vertically or both.
fn flip(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let horizontal = read_bool(values, "Horizontally", false);
    let vertical = read_bool(values, "Vertically", false);
    // 1. No flip requested
    if !horizontal && !vertical {
        return unchanged(image);
    }
    let (width, height) = (image.width() as usize, image.height() as usize);
    let pixels = pixels_of(image);
    let mut out = Vec::with_capacity(pixels.len());
    // 2. Every target pixel reads from the mirrored source position
    for y in 0..height {
        for x in 0..width {
            // Flip vertically by reading from the mirrored row.
            let from_y = if vertical { height - 1 - y } else { y };
            // Flip horizontally by reading from the mirrored column.
            let from_x = if horizontal { width - 1 - x } else { x };
            out.push(pixels.get(from_y * width + from_x).copied().unwrap_or([0; 4]));
        }
    }
    image_of(width, height, &out)
}

/// Original: `ForceProportions` — grows the canvas with the fill colour, or crops around the centre, to a width:height ratio.
fn force_proportions(
    image: &RgbaImage,
    values: &Object,
    _context: &EffectContext,
) -> Result<RgbaImage, EffectError> {
    // 1. Both proportions are at least 1 (the property setters clamp)
    let proportional_width = read_int(values, "ProportionalWidth", 1).max(1);
    let proportional_height = read_int(values, "ProportionalHeight", 1).max(1);
    let (width, height) = (i64::from(image.width()), i64::from(image.height()));
    // 2. Ratios in single precision, like the original floats
    let current_ratio = width as f32 / height as f32;
    let target_ratio = proportional_width as f32 / proportional_height as f32;
    let target_wider = target_ratio > current_ratio;
    let by_height = round_half_even(f64::from(height as f32 * target_ratio)) as i64;
    let by_width = round_half_even(f64::from(width as f32 / target_ratio)) as i64;
    // 3. Crop: cut the longer side around the centre
    if read_enum_value(values, "Method", &["Grow", "Crop"], "Grow") == "Crop" {
        // A wider target ratio shortens the height, otherwise the width
        let (target_w, target_h, margin_left, margin_top) = if target_wider {
            (width, by_width, 0, (height - by_width) / 2)
        } else {
            (by_height, height, (width - by_height) / 2, 0)
        };
        // Crop to the proportional rectangle, keeping the picture if the crop is empty.
        return Ok(
            crop_rect(image, margin_left, margin_top, target_w, target_h)?.unwrap_or_else(|| image.clone())
        );
    }
    // 4. Grow: enlarge the canvas on the shorter side and centre the picture on the fill colour
    let (target_w, target_h) = if target_wider {
        (by_height, height)
    } else {
        (width, by_width)
    };
    let mut canvas = Canvas::new(dimension(target_w)?, dimension(target_h)?)?;
    canvas.clear(crate::filters::common::px_of(read_color(
        values,
        "GrowFillColor",
        super::part3_support::CLEAR,
    )));
    canvas.draw_picture(
        image,
        ((target_w - width) / 2) as f64,
        ((target_h - height) / 2) as f64,
    )?;
    canvas.finish()
}

/// Legacy effects AutoCrop, Canvas, Crop, Flip and ForceProportions.
pub(crate) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // Small builders shared by the effect definitions below.
    let int = |key: &str, default: i64, text: Option<&str>| {
        prop(LegacyKind::Int, key, number_value(default as f64), text)
    };
    // Margins default to zero on every side.
    let margin = || {
        prop(
            LegacyKind::Margins,
            "Margin",
            Value::String("0, 0, 0, 0".to_owned()),
            None,
        )
    };
    let transparent = |key: &str| {
        prop(
            LegacyKind::ColorText,
            key,
            Value::String("Transparent".to_owned()),
            None,
        )
    };
    let flag = |key: &str| prop(LegacyKind::Flag, key, Value::Bool(false), None);
    vec![
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "AutoCrop",
                name: "Auto crop",
                description: "Removes the uniform border around the picture.",
                parameters: vec![
                    int("Sides", 15, Some("Flags: Top=1, Bottom=2, Left=4, Right=8")),
                    int("Padding", 0, None),
                ],
                apply: Arc::new(auto_crop),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Canvas",
                name: "Canvas",
                description: "Adds margins around the picture.",
                parameters: vec![
                    margin(),
                    {
                        let mut mode = choice(
                            "MarginMode",
                            "AbsoluteSize",
                            &["AbsoluteSize", "PercentageOfCanvas"],
                        );
                        mode.description =
                            Some("How the margin around the canvas will be calculated.".to_owned());
                        mode
                    },
                    transparent("Color"),
                ],
                apply: Arc::new(canvas),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Crop",
                name: "Crop",
                description: "Cuts margins off the picture.",
                parameters: vec![margin()],
                apply: Arc::new(crop),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Flip",
                name: "Flip",
                description: "Mirrors the picture.",
                parameters: vec![flag("Horizontally"), flag("Vertically")],
                apply: Arc::new(flip),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "ForceProportions",
                name: "Force proportions",
                description: "Grows or crops the picture to a width:height ratio.",
                parameters: vec![
                    int("ProportionalWidth", 1, None),
                    int("ProportionalHeight", 1, None),
                    choice("Method", "Grow", &["Grow", "Crop"]),
                    transparent("GrowFillColor"),
                ],
                apply: Arc::new(force_proportions),
            },
        ),
    ]
}
