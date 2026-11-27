//! Legacy manipulations Resize, Rotate, RoundedCorners, Scale and Skew (legacy effects 47..51 of the sorted list).
//!
//! Original: `ShareX.ImageEffectsLib/Manipulations/{Resize,Rotate,RoundedCorners,Scale,Skew}.cs` over `SkiaImageHelpers`
//! (`ResizeImage`, `RotateImage`, `RoundedCorners`, `AddSkew`). Ported from: `$TS image-effects/legacy/manipulations.ts`.

use super::part3_support::{
    Definition, aspect_ratio, choice, define, dimension, prop, resize_mitchell, skew_image,
};
use crate::filters::common::{Canvas, rect};
use crate::helpers::{read_bool, read_enum_value, read_int, read_number};
use crate::{EffectCategory, EffectContext, EffectError, ImageEffect, LegacyKind, number_value};
use std::sync::Arc;
use sx_color::round_half_even;
use sx_raster::{Image, Paint, Path, RgbaImage, Sampling, Shader, TileMode};
use sx_sharex_json::{Object, Value};

/// The names of `ImageResizeMode`.
const MODES: [&str; 3] = ["ResizeAll", "ResizeIfBigger", "ResizeIfSmaller"];

/// Resizes to a size already adjusted for the aspect ratio, honouring the mode; the picture is kept when nothing changes.
fn resize_to(image: &RgbaImage, width: i64, height: i64, mode: &str) -> Result<RgbaImage, EffectError> {
    let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
    let (target_w, target_h) = aspect_ratio(width, height, iw, ih);
    // ResizeIfBigger skips a picture that already fits; ResizeIfSmaller skips one that is already at least as large
    if (mode == "ResizeIfBigger" && iw <= target_w && ih <= target_h)
        || (mode == "ResizeIfSmaller" && iw >= target_w && ih >= target_h)
    {
        // A picture that already satisfies the mode is returned as it is.
        return Ok(image.clone());
    }
    Ok(resize_mitchell(image, target_w, target_h)?.unwrap_or_else(|| image.clone()))
}

/// Original: `Resize` — to a width and height in pixels, a zero side follows the aspect ratio.
fn resize(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let width = read_int(values, "Width", 250);
    let height = read_int(values, "Height", 0);
    // 1. Nothing requested
    if width <= 0 && height <= 0 {
        return Ok(image.clone());
    }
    let mode = read_enum_value(values, "Mode", &MODES, "ResizeAll");
    resize_to(image, width, height, &mode)
}

/// Original: `Rotate` — by an angle in degrees, optionally upsizing the canvas or clipping.
fn rotate(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let angle = read_number(values, "Angle", 0.0) as f32;
    let upsize = read_bool(values, "Upsize", true);
    let clip = read_bool(values, "Clip", false);
    // 1. No rotation
    if angle == 0.0 {
        return Ok(image.clone());
    }
    let (old_w, old_h) = (i64::from(image.width()), i64::from(image.height()));
    let (mut new_w, mut new_h) = (old_w, old_h);
    let mut scale = 1.0f32;
    // 2. Upsizing, or no clipping allowed: the canvas becomes the bounding box of the rotated picture
    if upsize || !clip {
        let radians = f64::from(angle) * std::f64::consts::PI / 180.0;
        let (cos, sin) = (radians.cos().abs(), radians.sin().abs());
        new_w = round_half_even(old_w as f64 * cos + old_h as f64 * sin) as i64;
        new_h = round_half_even(old_w as f64 * sin + old_h as f64 * cos) as i64;
    }
    // 3. No upsizing and no clipping: keep the size and shrink the picture so it fits
    if !upsize && !clip {
        scale = (old_w as f32 / new_w as f32).min(old_h as f32 / new_h as f32);
        new_w = old_w;
        new_h = old_h;
    }
    let mut canvas = Canvas::new(dimension(new_w.max(1))?, dimension(new_h.max(1))?)?;
    canvas.surface.translate(new_w as f64 / 2.0, new_h as f64 / 2.0)?;
    // The shrink step only applies when it is not the identity
    if scale != 1.0 {
        canvas.surface.scale(f64::from(scale), f64::from(scale))?;
    }
    canvas.surface.rotate(f64::from(angle))?;
    canvas
        .surface
        .translate(-(old_w as f64) / 2.0, -(old_h as f64) / 2.0)?;
    canvas.draw_picture(image, 0.0, 0.0)?;
    canvas.finish()
}

/// Original: `RoundedCorners` — the picture is the texture of a filled rounded rectangle (`AddRoundedRectangleProper`).
fn rounded_corners(
    image: &RgbaImage,
    values: &Object,
    _context: &EffectContext,
) -> Result<RgbaImage, EffectError> {
    // The setter keeps the radius at 0 or above
    let radius = read_int(values, "CornerRadius", 20).max(0) as f64;
    let mut canvas = Canvas::new(image.width() as usize, image.height() as usize)?;
    let mut path = Path::new();
    path.add_round_rect(
        rect(0.0, 0.0, f64::from(image.width()), f64::from(image.height())),
        radius,
        radius,
    );
    let paint = Paint {
        shader: Some(Shader::image(
            &Image::from_rgba(image)?,
            TileMode::Repeat,
            Sampling::Nearest,
        )?),
        ..Paint::default()
    };
    canvas.path(&path, &paint)?;
    canvas.finish()
}

/// Original: `Scale` — by percentages of the picture size, a zero percentage follows the aspect ratio.
fn scale(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let width_percentage = read_number(values, "WidthPercentage", 100.0) as f32;
    let height_percentage = read_number(values, "HeightPercentage", 0.0) as f32;
    // 1. Both percentages zero or less: unchanged
    if width_percentage <= 0.0 && height_percentage <= 0.0 {
        return Ok(image.clone());
    }
    // 2. Percent of the source size, rounded half to even (single precision like the original)
    let of =
        |percentage: f32, size: u32| round_half_even(f64::from((percentage / 100.0) * size as f32)) as i64;
    resize_to(
        image,
        of(width_percentage, image.width()),
        of(height_percentage, image.height()),
        "ResizeAll",
    )
}

/// Original: `Skew` — shears the picture by pixels left to right and top to bottom.
fn skew(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let x = read_int(values, "Horizontally", 0);
    let y = read_int(values, "Vertically", 0);
    // 1. No skew
    if x == 0 && y == 0 {
        return Ok(image.clone());
    }
    skew_image(image, x, y)
}

/// Legacy effects Resize, Rotate, RoundedCorners, Scale and Skew.
pub(crate) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // Small builders shared by the effect definitions below.
    let int = |key: &str, default: i64, text: Option<&str>| {
        prop(LegacyKind::Int, key, number_value(default as f64), text)
    };
    let number = |key: &str, default: f64, text: Option<&str>| {
        prop(LegacyKind::Number, key, number_value(default), text)
    };
    let flag =
        |key: &str, default: bool, text: &str| prop(LegacyKind::Flag, key, Value::Bool(default), Some(text));
    vec![
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Resize",
                name: "Resize",
                description: "Resizes the picture to a width and height in pixels.",
                parameters: vec![
                    int(
                        "Width",
                        250,
                        Some("Use width as 0 to automatically adjust width to maintain aspect ratio."),
                    ),
                    int(
                        "Height",
                        0,
                        Some("Use height as 0 to automatically adjust height to maintain aspect ratio."),
                    ),
                    choice("Mode", "ResizeAll", &MODES),
                ],
                apply: Arc::new(resize),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Rotate",
                name: "Rotate",
                description: "Rotates the picture by an angle between -360 and 360.",
                parameters: vec![
                    number("Angle", 0.0, Some("Choose a value between -360 and 360.")),
                    flag(
                        "Upsize",
                        true,
                        "If true, output image will be larger than the input and no clipping will occur.",
                    ),
                    flag(
                        "Clip",
                        false,
                        "Upsize must be false for this setting to work. If true, clipping will occur or else image size will be reduced.",
                    ),
                ],
                apply: Arc::new(rotate),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "RoundedCorners",
                name: "Rounded corners",
                description: "Rounds the corners of the picture.",
                parameters: vec![int("CornerRadius", 20, None)],
                apply: Arc::new(rounded_corners),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Scale",
                name: "Scale",
                description: "Scales the picture by percentages of its size.",
                parameters: vec![
                    number(
                        "WidthPercentage",
                        100.0,
                        Some(
                            "Use width percentage as 0 to maintain aspect ratio by automatically adjusting width.",
                        ),
                    ),
                    number(
                        "HeightPercentage",
                        0.0,
                        Some(
                            "Use height percentage as 0 to maintain aspect ratio by automatically adjusting height.",
                        ),
                    ),
                ],
                apply: Arc::new(scale),
            },
        ),
        define(
            EffectCategory::Manipulations,
            Definition {
                type_name: "Skew",
                name: "Skew",
                description: "Skews the picture by pixels.",
                parameters: vec![
                    int("Horizontally", 0, Some("How much pixel skew left to right.")),
                    int("Vertically", 0, Some("How much pixel skew top to bottom.")),
                ],
                apply: Arc::new(skew),
            },
        ),
    ]
}
