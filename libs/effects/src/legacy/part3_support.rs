//! Shared pieces of the legacy effects 35..51: the definition helper, the box blur, crops, canvases, skews and resizes.
//!
//! Original: `ShareX.HelpersLib/Helpers/SkiaImageHelpers*.cs` (`BoxBlur`, `CropBitmap`, `AddCanvas`, `AddSkew`, `ResizeImage`,
//! `ApplyAspectRatio`). Ported from: `$TS image-effects/legacy/{define,surface,filters,manipulations}.ts`.

use crate::filters::common::{Canvas, new_image, rect};
use crate::{
    EffectCategory, EffectContext, EffectError, EffectParam, EffectSpec, ImageEffect, LegacyKind,
    define_effect, legacy_effect_id, legacy_param,
};
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::{BlendMode, Image, Paint, RgbaImage, Sampling};
use sx_sharex_json::{Object, Value};

/// The body of a legacy effect.
pub(crate) type Body =
    Arc<dyn Fn(&RgbaImage, &Object, &EffectContext) -> Result<RgbaImage, EffectError> + Send + Sync>;

/// A fully transparent colour.
pub(crate) const CLEAR: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};

/// Original: `Helpers.GetProperName` — a space before every capital, the rest lower case (`MaxAlpha` is `Max alpha`).
fn proper_name(name: &str) -> String {
    let mut text = String::with_capacity(name.len() + 4);
    // Walk the characters; a capital begins a new word
    for (index, c) in name.chars().enumerate() {
        // A capital after the first letter starts a word of its own
        if index > 0 && c.is_uppercase() {
            text.push(' ');
            text.extend(c.to_lowercase());
        } else {
            text.push(c);
        }
    }
    text
}

/// A property of the original: the label is made from the property name the way the original does.
pub(crate) fn prop(
    kind: LegacyKind,
    key: &str,
    default_value: Value,
    description: Option<&str>,
) -> EffectParam {
    legacy_param(kind, key, &proper_name(key), default_value, description, None)
}

/// An enum property with its member names.
pub(crate) fn choice(key: &str, default_value: &str, options: &[&str]) -> EffectParam {
    legacy_param(
        LegacyKind::Choice,
        key,
        &proper_name(key),
        Value::String(default_value.to_owned()),
        None,
        Some(options.iter().map(|option| (*option).to_owned()).collect()),
    )
}

/// What a legacy class needs to be registered.
pub(crate) struct Definition<'a> {
    /// Class name of the original (the `$type` of a stored entry).
    pub type_name: &'a str,
    /// The shown name (the `Description` attribute of the class, else `GetProperName`).
    pub name: &'a str,
    /// Tooltip.
    pub description: &'a str,
    /// The stored properties.
    pub parameters: Vec<EffectParam>,
    /// The body.
    pub apply: Body,
}

/// Builds the catalog definition of one legacy class.
pub(crate) fn define(category: EffectCategory, spec: Definition<'_>) -> Arc<dyn ImageEffect> {
    define_effect(
        category,
        EffectSpec {
            id: legacy_effect_id(spec.type_name),
            name: spec.name.to_owned(),
            icon_key: "wand".to_owned(),
            description: spec.description.to_owned(),
            parameters: spec.parameters,
            execution_mode: None,
            apply: spec.apply,
        },
    )
}

/// A canvas dimension; the original throws for a size below one.
pub(crate) fn dimension(value: i64) -> Result<usize, EffectError> {
    // A zero or negative size has no bitmap
    match usize::try_from(value) {
        Ok(size) if size > 0 => Ok(size),
        Ok(_) | Err(_) => Err(EffectError::Apply(format!("invalid bitmap size {value}"))),
    }
}

/// The pixels of a picture as one `[r, g, b, a]` group per pixel.
pub(crate) fn pixels_of(image: &RgbaImage) -> Vec<[u8; 4]> {
    image.data().as_chunks::<4>().0.to_vec()
}

/// A picture from its pixel groups.
pub(crate) fn image_of(width: usize, height: usize, pixels: &[[u8; 4]]) -> Result<RgbaImage, EffectError> {
    new_image(width, height, pixels.iter().flatten().copied().collect())
}

/// Original: `CropBitmap` — a copy of the rectangle, or `None` when it is empty or not inside the picture.
pub(crate) fn crop_rect(
    image: &RgbaImage,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
) -> Result<Option<RgbaImage>, EffectError> {
    let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
    // An empty or outside rectangle yields nothing, like the original
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x + w > iw || y + h > ih {
        return Ok(None);
    }
    let all = pixels_of(image);
    let mut out = Vec::with_capacity((w * h) as usize);
    // Copy one row of the rectangle at a time
    for row in y..y + h {
        let start = (row * iw + x) as usize;
        // The row is inside the picture by the bounds check above
        if let Some(line) = all.get(start..start + w as usize) {
            out.extend_from_slice(line);
        }
    }
    Ok(Some(image_of(w as usize, h as usize, &out)?))
}

/// Original: `AddCanvas(bmp, margin, color)` — the picture inside new margins whose bands are painted with `Src` blending.
/// `None` where the original returns null: all margins zero, or no canvas left.
pub(crate) fn add_canvas(
    image: &RgbaImage,
    margin: [i64; 4],
    color: Rgba,
) -> Result<Option<RgbaImage>, EffectError> {
    let [left, top, right, bottom] = margin;
    let width = i64::from(image.width()) + left + right;
    let height = i64::from(image.height()) + top + bottom;
    // Margins that are all zero or that leave no canvas give nothing (the caller keeps the source)
    if (left == 0 && top == 0 && right == 0 && bottom == 0) || width < 1 || height < 1 {
        return Ok(None);
    }
    let mut canvas = Canvas::new(width as usize, height as usize)?;
    canvas.draw_picture(image, left as f64, top as f64)?;
    // A transparent canvas colour leaves the bands empty
    if color.a == 0 {
        return Ok(Some(canvas.finish()?));
    }
    let paint = Paint {
        color,
        blend_mode: BlendMode::Src,
        anti_alias: false,
        ..Paint::default()
    };
    let (w, h) = (width as f64, height as f64);
    // Each positive margin gets its band; left and right bands span the full height, top and bottom the full width
    // The left band spans the full height.
    if left > 0 {
        canvas.rect(0.0, 0.0, left as f64, h, &paint)?;
    }
    // The top band spans the full width.
    if top > 0 {
        canvas.rect(0.0, 0.0, w, top as f64, &paint)?;
    }
    // The right band spans the full height.
    if right > 0 {
        canvas.rect(w - right as f64, 0.0, right as f64, h, &paint)?;
    }
    // The bottom band spans the full width.
    if bottom > 0 {
        canvas.rect(0.0, h - bottom as f64, w, bottom as f64, &paint)?;
    }
    Ok(Some(canvas.finish()?))
}

/// Original: `AddSkew(bmp, x, y)` — the picture mapped onto a parallelogram in a canvas grown by `|x|` and `|y|`.
pub(crate) fn skew_image(image: &RgbaImage, x: i64, y: i64) -> Result<RgbaImage, EffectError> {
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    // Destination points of the picture's top-left, top-right and bottom-left corners
    let (start_x, start_y) = (-x.min(0), -y.min(0));
    let (end_x, end_y) = (x.max(0), y.max(0));
    let (p0x, p0y) = (start_x as f64, start_y as f64);
    let (p1x, p1y) = ((start_x + w - 1) as f64, end_y as f64);
    let (p2x, p2y) = (end_x as f64, (start_y + h - 1) as f64);
    let mut canvas = Canvas::new(dimension(w + x.abs())?, dimension(h + y.abs())?)?;
    // The matrix maps (0,0), (w,0) and (0,h) onto the three points (Original: SkiaDrawing.DrawImage with three points)
    canvas.surface.concat([
        (p1x - p0x) / w as f64,
        (p2x - p0x) / h as f64,
        p0x,
        (p1y - p0y) / w as f64,
        (p2y - p0y) / h as f64,
        p0y,
    ])?;
    canvas.draw_picture(image, 0.0, 0.0)?;
    canvas.finish()
}

/// Original: `ResizeImage(bmp, w, h)` — Mitchell cubic into a new bitmap; `None` (the source is kept) for a size below 1 or
/// equal to the source.
pub(crate) fn resize_mitchell(
    image: &RgbaImage,
    width: i64,
    height: i64,
) -> Result<Option<RgbaImage>, EffectError> {
    let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
    // Nothing to do for an empty target or the same size
    if width < 1 || height < 1 || (iw == width && ih == height) {
        return Ok(None);
    }
    let mut canvas = Canvas::new(width as usize, height as usize)?;
    canvas.surface.draw_image_rect(
        &Image::from_rgba(image)?,
        rect(0.0, 0.0, iw as f64, ih as f64),
        rect(0.0, 0.0, width as f64, height as f64),
        Sampling::Mitchell,
        None,
    )?;
    Ok(Some(canvas.finish()?))
}

/// Original: `ApplyAspectRatio` — a zero dimension follows the other one with the bitmap's ratio, in single precision.
pub(crate) fn aspect_ratio(width: i64, height: i64, bitmap_width: i64, bitmap_height: i64) -> (i64, i64) {
    // Width 0: derive it from the height
    if width == 0 {
        let ratio = height as f32 / bitmap_height as f32;
        return (
            round_half_even(f64::from(ratio * bitmap_width as f32)) as i64,
            height,
        );
    }
    // Height 0: derive it from the width
    if height == 0 {
        let ratio = width as f32 / bitmap_width as f32;
        return (
            width,
            round_half_even(f64::from(ratio * bitmap_height as f32)) as i64,
        );
    }
    (width, height)
}

/// One running-sum pass of the box blur along the rows (`horizontal`) or the columns; each output is the integer average of
/// the window `[p - half, p + half]` clipped to the line.
fn blur_pass(data: &mut [u8], width: usize, height: usize, range: usize, horizontal: bool) {
    let half = (range / 2) as i64;
    // Horizontal passes walk rows of `width` pixels; vertical passes walk columns.
    let (lines, length) = if horizontal {
        (height, width)
    } else {
        (width, height)
    };
    let mut next = vec![[0u8; 4]; length];
    // Every row (or column) is blurred on its own
    for line in 0..lines {
        let index = |position: i64| -> usize {
            // Map the position along the line to a pixel byte offset for the pass direction.
            (if horizontal {
                line * width + position as usize
            } else {
                position as usize * width + line
            }) * 4
        };
        let channel = |data: &[u8], at: usize| -> [i64; 4] {
            // Out-of-range reads contribute a zero pixel instead of panicking.
            match data.get(at..at + 4) {
                Some([r, g, b, a]) => [i64::from(*r), i64::from(*g), i64::from(*b), i64::from(*a)],
                _ => [0; 4],
            }
        };
        let (mut hits, mut sum) = (0i64, [0i64; 4]);
        // The window slides from `-half` so the first outputs only see the pixels inside the picture
        for p in -half..length as i64 {
            let old = p - half - 1;
            // 1. The pixel that leaves the window on the left
            if old >= 0 {
                let leaving = channel(data, index(old));
                sum.iter_mut().zip(leaving).for_each(|(s, v)| *s -= v);
                hits -= 1;
            }
            let new = p + half;
            // 2. The pixel that enters on the right
            if new < length as i64 {
                let entering = channel(data, index(new));
                sum.iter_mut().zip(entering).for_each(|(s, v)| *s += v);
                hits += 1;
            }
            // 3. Integer (truncating) average of the window once it overlaps the picture
            if p >= 0 {
                let average = sum.map(|s| (s / hits.max(1)) as u8);
                // Only store the average when the position is inside the line buffer.
                if let Some(slot) = next.get_mut(p as usize) {
                    *slot = average;
                }
            }
        }
        // 4. Write the blurred line back
        for (p, value) in next.iter().enumerate() {
            // Write the blurred pixel back only if its byte range exists in the image data.
            if let Some(slot) = data.get_mut(index(p as i64)..index(p as i64) + 4) {
                slot.copy_from_slice(value);
            }
        }
    }
}

/// Original: `BoxBlur(bmp, range)` on the raw bitmap bytes: ranges of 1 or less do nothing, even ranges become odd; two rounds
/// of a horizontal then a vertical pass.
pub(crate) fn box_blur(data: &mut [u8], width: usize, height: usize, range: usize) {
    // A radius of 1 or less leaves the picture alone
    if range <= 1 {
        return;
    }
    // The box kernel needs an odd width to stay centred on the pixel.
    let odd = if range.is_multiple_of(2) { range + 1 } else { range };
    // Two rounds of horizontal then vertical approximate a smooth blur
    for _ in 0..2 {
        blur_pass(data, width, height, odd, true);
        blur_pass(data, width, height, odd, false);
    }
}
