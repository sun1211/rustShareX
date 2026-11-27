//! Pixel rendering of the combiner, splitter, resizer and thumbnailer.
//!
//! Original: `SkiaImageHelpers` (`CombineImages`, `SplitImage`, `ResizeImage`, `CreateThumbnail`) and the tool view models.
//! Ported from: `$TS packages/core/src/features/tools/image/{combiner,splitter,resizer,thumbnailer}.ts`.

use crate::combiner::{CombinerOptions, plan_combine};
use crate::draw::{draw_image_rect, render_surface, with_raster_image};
use crate::error::ToolError;
use crate::geometry::{Rect, Size};
use crate::resizer::{ResizeFormat, fill_source_rect, fit_destination_rect};
use crate::splitter::tile_size;
use crate::thumbnailer::thumbnail_source_rect;
use sx_codecs::{JpegOptions, JpegSubsampling, PngOptions, encode_jpeg, encode_png, fill_background};
use sx_color::Rgba;
use sx_raster::{RgbaImage, Sampling};

/// How the resizer maps the source into the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeMode {
    /// Crop the centre so the target is covered.
    Fill,
    /// Keep the whole picture, centred, with transparent bars.
    Fit,
    /// Ignore the aspect ratio.
    Stretch,
}

/// A float rectangle of the whole picture.
fn whole(width: u32, height: u32) -> Rect<f64> {
    Rect {
        x: 0.0,
        y: 0.0,
        width: f64::from(width),
        height: f64::from(height),
    }
}

/// A target size as pixels; below 1 or beyond `u32` is an invalid size.
fn target_size(width: i64, height: i64) -> Result<(u32, u32), ToolError> {
    // Sizes below 1 are programming errors in the original
    match (u32::try_from(width), u32::try_from(height)) {
        (Ok(w), Ok(h)) if w >= 1 && h >= 1 => Ok((w, h)),
        _ => Err(ToolError::InvalidSize { width, height }),
    }
}

/// Original: `CombineImages`. Fewer than two pictures give `None`; the canvas is cleared with the first picture's
/// bottom-right pixel when `auto_fill_background`, else transparent. Pictures are copied at their integer positions.
pub fn combine_images(
    images: &[RgbaImage],
    options: &CombinerOptions,
) -> Result<Option<RgbaImage>, ToolError> {
    // The view model needs two pictures
    if images.len() < 2 {
        return Ok(None);
    }
    let sizes: Vec<Size> = images
        .iter()
        .map(|i| Size {
            width: i.width(),
            height: i.height(),
        })
        .collect();
    // The plan always exists for a non-empty list
    let Some(plan) = plan_combine(&sizes, options) else {
        return Ok(None);
    };
    // Negative offsets (negative spacing) shift the whole plan into the canvas
    let left = plan.rects.iter().map(|r| r.x).min().unwrap_or(0);
    let top = plan.rects.iter().map(|r| r.y).min().unwrap_or(0);
    let (width, height) = (plan.width, plan.height);
    // The canvas must fit the engine's 32-bit sizes
    let (canvas_w, canvas_h) = match (u32::try_from(width), u32::try_from(height)) {
        (Ok(w), Ok(h)) => (w, h),
        // Negative or huge plans are invalid sizes
        _ => return Err(ToolError::InvalidSize { width, height }),
    };
    // The auto fill colour is the first picture's bottom-right pixel
    let fill = images.first().and_then(|first| {
        let len = first.data().len();
        let p = first.data().get(len.checked_sub(4)?..)?;
        Some(Rgba {
            r: *p.first()?,
            g: *p.get(1)?,
            b: *p.get(2)?,
            a: *p.get(3)?,
        })
    });
    let image = render_surface(canvas_w, canvas_h, |surface| {
        // Auto fill paints the background first
        if let (true, Some(color)) = (options.auto_fill_background, fill) {
            surface.clear(color);
        }
        // Each picture goes to its planned rectangle
        for (image, rect) in images.iter().zip(&plan.rects) {
            with_raster_image(image, |raster| {
                surface.draw_image(raster, (rect.x - left) as f64, (rect.y - top) as f64, None)?;
                Ok(())
            })?;
        }
        Ok(())
    })?;
    Ok(Some(image))
}

/// Original: `SplitImage` through a surface: tiles go through the engine's premultiplied pixels, so translucent colours can
/// move by a level compared with the exact crops of [`crate::split_image`]. A grid finer than the picture gives no tiles.
pub fn render_split_tiles(image: &RgbaImage, rows: i64, columns: i64) -> Result<Vec<RgbaImage>, ToolError> {
    let rows = rows.max(1);
    let columns = columns.max(1);
    let size = tile_size(image.width(), image.height(), rows, columns);
    // A zero-sized tile cannot exist
    if size.width == 0 || size.height == 0 {
        return Ok(Vec::new());
    }
    // Both counts fit: the tile size is at least one pixel
    let rows = u32::try_from(rows).unwrap_or(u32::MAX);
    let columns = u32::try_from(columns).unwrap_or(u32::MAX);
    let mut tiles = Vec::new();
    // Tiles are numbered row by row
    for row in 0..rows {
        for column in 0..columns {
            let src = Rect {
                x: f64::from(column) * f64::from(size.width),
                y: f64::from(row) * f64::from(size.height),
                width: f64::from(size.width),
                height: f64::from(size.height),
            };
            tiles.push(render_surface(size.width, size.height, |surface| {
                draw_image_rect(
                    surface,
                    image,
                    src,
                    whole(size.width, size.height),
                    Sampling::Nearest,
                )
            })?);
        }
    }
    Ok(tiles)
}

/// Original: `ResizeImage` (Mitchell sampling). Fill crops, Fit letterboxes, Stretch scales; sizes below 1 are errors.
pub fn resize_for_tool(
    source: &RgbaImage,
    width: i64,
    height: i64,
    mode: ResizeMode,
) -> Result<RgbaImage, ToolError> {
    let (w, h) = target_size(width, height)?;
    let (sw, sh) = (source.width(), source.height());
    // One source and destination rectangle per mode
    let (src, dst) = match mode {
        ResizeMode::Fill => {
            let r = fill_source_rect(sw as f32, sh as f32, w as f32, h as f32);
            (
                Rect {
                    x: f64::from(r.x),
                    y: f64::from(r.y),
                    width: f64::from(r.width),
                    height: f64::from(r.height),
                },
                whole(w, h),
            )
        }
        ResizeMode::Fit => {
            let r = fit_destination_rect(i64::from(sw), i64::from(sh), width, height);
            (
                whole(sw, sh),
                Rect {
                    x: r.x as f64,
                    y: r.y as f64,
                    width: r.width as f64,
                    height: r.height as f64,
                },
            )
        }
        ResizeMode::Stretch => (whole(sw, sh), whole(w, h)),
    };
    render_surface(w, h, |surface| {
        draw_image_rect(surface, source, src, dst, Sampling::Mitchell)
    })
}

/// A quality clamped into the encoder's 0..=100.
fn clamp_quality(quality: i64) -> i32 {
    quality.clamp(0, 100) as i32
}

/// A JPEG of the picture flattened on `background` (its alpha is ignored).
fn flattened_jpeg(image: &RgbaImage, quality: i64, background: [u8; 3]) -> Result<Vec<u8>, ToolError> {
    let flat = fill_background(image, background)?;
    Ok(encode_jpeg(
        &flat,
        &JpegOptions {
            quality: clamp_quality(quality),
            subsampling: JpegSubsampling::S420,
        },
    ))
}

/// Original: the resizer's save step: PNG keeps the alpha, JPEG is flattened on the background colour.
pub fn encode_resizer_output(
    image: &RgbaImage,
    format: ResizeFormat,
    jpeg_quality: i64,
    background: [u8; 4],
) -> Result<Vec<u8>, ToolError> {
    // One encoder per output format
    match format {
        ResizeFormat::Png => Ok(encode_png(image, &PngOptions::default())?
            .bytes
            .unwrap_or_default()),
        ResizeFormat::Jpeg => {
            flattened_jpeg(image, jpeg_quality, [background[0], background[1], background[2]])
        }
    }
}

/// Original: `CreateThumbnail`: the centred cover crop scaled to the target (Mitchell).
pub fn create_tool_thumbnail(source: &RgbaImage, width: i64, height: i64) -> Result<RgbaImage, ToolError> {
    let (w, h) = target_size(width, height)?;
    // The crop is absent only for an empty source, which cannot exist
    let Some(r) = thumbnail_source_rect(source.width(), source.height(), w, h) else {
        return Err(ToolError::InvalidSize { width, height });
    };
    let src = Rect {
        x: f64::from(r.x),
        y: f64::from(r.y),
        width: f64::from(r.width),
        height: f64::from(r.height),
    };
    render_surface(w, h, |surface| {
        draw_image_rect(surface, source, src, whole(w, h), Sampling::Mitchell)
    })
}

/// The thumbnail as a JPEG flattened on white; the quality is clamped into 0..=100.
pub fn encode_tool_thumbnail(
    source: &RgbaImage,
    width: i64,
    height: i64,
    quality: i64,
) -> Result<Vec<u8>, ToolError> {
    let thumbnail = create_tool_thumbnail(source, width, height)?;
    flattened_jpeg(&thumbnail, quality, [255, 255, 255])
}
