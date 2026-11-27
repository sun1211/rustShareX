//! Cropping, flipping and tiling: auto crop, crop, flip, flip horizontal, flip vertical, mirror tiles.
//! Original: `ImageEffects/Manipulations/{AutoCrop, Crop, Flip*, MirrorTiles}ImageEffect.cs`.
//! Ported from: `$TS image-effects/manipulations/{geometry,warp}-effects.ts`.

use super::part1_pixels::{CLEAR, Pixel, generate_image, pixel_at, pixel_xy, sample_clamped};
use crate::adjustments::pixels::clamp;
use crate::adjustments::{SLIDER, define_in};
use crate::helpers::{bool_of, num};
use crate::{EffectCategory, EffectError, ImageEffect, NumericOptions, bool_param, int_numeric, int_slider};
use std::sync::Arc;
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// A picture of one transparent pixel: what the original gives for an empty crop.
fn empty_pixel() -> Result<RgbaImage, EffectError> {
    Ok(RgbaImage::new(1, 1, CLEAR.to_vec())?)
}

/// Pixel rectangle copy of `image` (clipped to it); one transparent pixel when nothing is left.
fn crop_pixels(image: &RgbaImage, x: i64, y: i64, width: i64, height: i64) -> Result<RgbaImage, EffectError> {
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    let (left, top) = (x.max(0), y.max(0));
    let (right, bottom) = ((x + width).min(w), (y + height).min(h));
    // Nothing left inside the picture: the original returns an empty bitmap
    if right <= left || bottom <= top {
        return empty_pixel();
    }
    let mut data = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
    // Copy row by row
    for row in top..bottom {
        let from = ((row * w + left) * 4) as usize;
        let to = ((row * w + right) * 4) as usize;
        data.extend_from_slice(&image.data()[from..to]);
    }
    Ok(RgbaImage::new(
        (right - left) as u32,
        (bottom - top) as u32,
        data,
    )?)
}

/// Original: ColorsMatch — all four channels within the tolerance.
fn colors_match(a: Pixel, b: Pixel, tolerance: f64) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| (f64::from(*x) - f64::from(*y)).abs() <= tolerance)
}

/// Auto crop: the box of everything that differs from the top-left pixel.
fn auto_crop(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let tolerance = num(values, "tolerance");
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    // The catalog entry always uses the top-left pixel as the background colour
    let background = pixel_at(image, 0);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, -1, -1);
    // Find the bounds of everything that differs from the background
    for y in 0..h {
        for x in 0..w {
            // Pixels that match the background do not extend the content
            if colors_match(pixel_xy(image, x, y), background, tolerance) {
                continue;
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    // A uniform picture has no content: the original yields an empty 1x1 bitmap
    if max_x < 0 {
        return empty_pixel();
    }
    crop_pixels(image, min_x, min_y, max_x + 1 - min_x, max_y + 1 - min_y)
}

/// Crop: the rectangle of the parameters clamped to the picture.
fn crop(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let (w, h) = (f64::from(image.width()), f64::from(image.height()));
    let crop_x = clamp(num(values, "x"), 0.0, w);
    let crop_y = clamp(num(values, "y"), 0.0, h);
    let crop_w = clamp(num(values, "width"), 0.0, w - crop_x);
    let crop_h = clamp(num(values, "height"), 0.0, h - crop_y);
    // An empty crop leaves the picture alone
    if crop_w <= 0.0 || crop_h <= 0.0 {
        return Ok(image.clone());
    }
    crop_pixels(image, crop_x as i64, crop_y as i64, crop_w as i64, crop_h as i64)
}

/// Mirrors the pixel grid; exact because pixel centres map onto pixel centres.
pub(crate) fn flip_pixels(
    image: &RgbaImage,
    horizontal: bool,
    vertical: bool,
) -> Result<RgbaImage, EffectError> {
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    // Each source coordinate runs backwards on a flipped axis
    generate_image(image.width(), image.height(), |x, y| {
        // Mirrored column, then mirrored row
        let from_x = if horizontal { w - 1 - x } else { x };
        // Only the chosen axes are mirrored
        let from_y = if vertical { h - 1 - y } else { y };
        pixel_xy(image, from_x, from_y)
    })
}

/// Flip with the two checkboxes.
fn flip(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let (horizontal, vertical) = (bool_of(values, "horizontally"), bool_of(values, "vertically"));
    // Neither axis chosen: unchanged
    if !horizontal && !vertical {
        return Ok(image.clone());
    }
    flip_pixels(image, horizontal, vertical)
}

/// The position inside the tile (0..1) of one coordinate, mirrored on odd tiles when asked.
fn tile_local(position: i64, length: u32, count: f64, mirror: bool) -> f64 {
    let tiled = ((position as f64 + 0.5) / f64::from(length)) * count;
    let tile = (count - 1.0).min(tiled.floor().max(0.0));
    let mut local = tiled - tile;
    // The last tile absorbs the rounding of the grid
    if tile == count - 1.0 {
        local = local.min(1.0);
    }
    // Odd tiles are flipped when mirroring is on
    if mirror && (tile as i64) & 1 == 1 {
        local = 1.0 - local;
    }
    local
}

/// Mirror tiles: the picture repeated on a grid, alternate tiles mirrored.
fn mirror_tiles(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let columns = clamp(num(values, "columns"), 1.0, 16.0);
    let rows = clamp(num(values, "rows"), 1.0, 16.0);
    let mirror_columns = bool_of(values, "mirror_alternate_columns");
    let mirror_rows = bool_of(values, "mirror_alternate_rows");
    // A single unmirrored tile is the picture itself
    if columns == 1.0 && rows == 1.0 && !mirror_columns && !mirror_rows {
        return Ok(image.clone());
    }
    let (width, height) = (image.width(), image.height());
    // The sampling range of each axis
    let span_x = f64::from(width.saturating_sub(1));
    let span_y = f64::from(height.saturating_sub(1));
    // Each output pixel samples the position inside its (possibly mirrored) tile
    generate_image(width, height, |x, y| {
        let local_y = tile_local(y, height, rows, mirror_rows);
        let local_x = tile_local(x, width, columns, mirror_columns);
        // Local positions 0..1 scale to the picture's pixel range
        sample_clamped(image, local_x * span_x, local_y * span_y)
    })
}

/// The six effects of this file.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let manipulations = EffectCategory::Manipulations;
    let numeric = NumericOptions::default();
    vec![
        define_in(
            manipulations,
            "auto_crop_image",
            "Auto crop image",
            "scan",
            "Automatically crops the image using tolerance on edge pixels.",
            vec![int_slider("tolerance", "Tolerance", 0.0, 255.0, 0.0, &SLIDER)],
            auto_crop,
        ),
        define_in(
            manipulations,
            "crop_image",
            "Crop image",
            "crop",
            "Crops the image.",
            vec![
                int_numeric("x", "X", 0.0, 100_000.0, 0.0, &numeric),
                int_numeric("y", "Y", 0.0, 100_000.0, 0.0, &numeric),
                int_numeric("width", "Width", 1.0, 100_000.0, 100.0, &numeric),
                int_numeric("height", "Height", 1.0, 100_000.0, 100.0, &numeric),
            ],
            crop,
        ),
        define_in(
            manipulations,
            "flip",
            "Flip",
            "flip_horizontal",
            "Flips the image horizontally or vertically.",
            vec![
                bool_param("horizontally", "Horizontally", false, None),
                bool_param("vertically", "Vertically", false, None),
            ],
            flip,
        ),
        define_in(
            manipulations,
            "flip_horizontal",
            "Flip horizontal",
            "flip_horizontal",
            "Flips the image horizontally.",
            Vec::new(),
            |image, _| flip_pixels(image, true, false),
        ),
        define_in(
            manipulations,
            "flip_vertical",
            "Flip vertical",
            "flip_vertical",
            "Flips the image vertically.",
            Vec::new(),
            |image, _| flip_pixels(image, false, true),
        ),
        define_in(
            manipulations,
            "mirror_tiles",
            "Mirror tiles",
            "flip_horizontal_2",
            "Tiles the image with alternating mirrored reflections.",
            vec![
                int_slider("columns", "Columns", 1.0, 16.0, 3.0, &SLIDER),
                int_slider("rows", "Rows", 1.0, 16.0, 3.0, &SLIDER),
                bool_param("mirror_alternate_columns", "Mirror alternate columns", true, None),
                bool_param("mirror_alternate_rows", "Mirror alternate rows", true, None),
            ],
            mirror_tiles,
        ),
    ]
}
