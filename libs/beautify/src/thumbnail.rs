//! Thumbnails of captures: the capture resized with the legacy Resize effect (Mitchell) and flattened on white.
//!
//! Original: `TaskHelpers.CreateThumbnail` + `TaskSettingsImage` thumbnail fields (flow 06 §11). Ported from:
//! `$TS packages/core/src/features/thumbnails/thumbnail.ts` and `pipeline/thumbnail.ts`. The caller encodes the result as JPEG
//! with [`THUMBNAIL_JPEG_QUALITY`] and applies the file-exists policy to the name from [`thumbnail_file_name`].

use sx_geometry::Rect;
use sx_raster::{Image, RasterError, RgbaImage, Sampling, Surface};

/// Thumbnails are always JPEG at quality 90 on a white background.
pub const THUMBNAIL_JPEG_QUALITY: u8 = 90;

/// The thumbnail settings of a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailSettings {
    /// Target width (0 keeps the aspect ratio of the height).
    pub width: i32,
    /// Target height (0 keeps the aspect ratio of the width).
    pub height: i32,
    /// Suffix added to the file name.
    pub name: String,
    /// Only make a thumbnail when the image is larger than both dimensions.
    pub check_size: bool,
}

/// A thumbnail is made when a size is set and, with `check_size`, the image is larger than both dimensions.
pub fn should_create_thumbnail(settings: &ThumbnailSettings, image_width: u32, image_height: u32) -> bool {
    // Some size must be asked for (a negative size counts as unset)
    let sized = settings.width > 0 || settings.height > 0;
    // The size check compares against the raw settings, so a 0 side never blocks it
    let bigger = i64::from(image_width) > i64::from(settings.width)
        && i64::from(image_height) > i64::from(settings.height);
    sized && (!settings.check_size || bigger)
}

/// The thumbnail's file name: the name without its extension, the suffix, `.jpg`.
pub fn thumbnail_file_name(file_name: &str, settings: &ThumbnailSettings) -> String {
    // A leading dot is part of the name, not an extension
    let stem = match file_name.rfind('.') {
        Some(dot) if dot > 0 => &file_name[..dot],
        _ => file_name,
    };
    format!("{stem}{}.jpg", settings.name)
}

/// Target size: a 0 dimension keeps the aspect ratio of the other (rounded, at least 1).
pub fn thumbnail_size(settings: &ThumbnailSettings, image_width: u32, image_height: u32) -> (u32, u32) {
    let scaled = |value: u32, num: i32, den: u32| {
        ((f64::from(value) * f64::from(num) / f64::from(den.max(1))).round() as u32).max(1)
    };
    // Both sizes set: use them as given
    if settings.width > 0 && settings.height > 0 {
        return (settings.width as u32, settings.height as u32);
    }
    // Only the width is set: the height follows the aspect ratio
    if settings.width > 0 {
        return (
            settings.width as u32,
            scaled(image_height, settings.width, image_width),
        );
    }
    // Only the height is set: the width follows the aspect ratio
    if settings.height > 0 {
        return (
            scaled(image_width, settings.height, image_height),
            settings.height as u32,
        );
    }
    // No size at all: the image keeps its own
    (image_width, image_height)
}

/// Original: `ResizeImage` — Mitchell cubic into a new bitmap; the same size is the picture itself.
fn resize_mitchell(image: &RgbaImage, width: u32, height: u32) -> Result<RgbaImage, RasterError> {
    // The same size needs no drawing
    if image.width() == width && image.height() == height {
        return Ok(image.clone());
    }
    let source = Image::from_rgba(image)?;
    let mut surface = Surface::new(width, height)?;
    surface.draw_image_rect(
        &source,
        Rect::new(0.0, 0.0, f64::from(image.width()), f64::from(image.height())),
        Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
        Sampling::Mitchell,
        None,
    )?;
    surface.read_rgba()
}

/// Original: `Resize(width, height).Apply` + `FillBackground(white)`. `None` when the settings ask for no thumbnail.
///
/// # Errors
/// Any error of the drawing engine (for example a target size too large to allocate).
pub fn create_thumbnail(
    image: &RgbaImage,
    settings: &ThumbnailSettings,
) -> Result<Option<RgbaImage>, RasterError> {
    // Settings or the size check say no thumbnail
    if !should_create_thumbnail(settings, image.width(), image.height()) {
        return Ok(None);
    }
    let (width, height) = thumbnail_size(settings, image.width(), image.height());
    let resized = resize_mitchell(image, width, height)?;
    let mut data = Vec::with_capacity(resized.data().len());
    // Flatten on white: JPEG has no alpha, the picture is drawn over a white canvas
    for pixel in resized.data().as_chunks::<4>().0 {
        let alpha = f64::from(pixel[3]) / 255.0;
        // JS Math.round: halves go up
        let over_white = |c: u8| {
            ((f64::from(c) * alpha + 255.0 * (1.0 - alpha)) + 0.5)
                .floor()
                .clamp(0.0, 255.0) as u8
        };
        data.extend_from_slice(&[
            over_white(pixel[0]),
            over_white(pixel[1]),
            over_white(pixel[2]),
            255,
        ]);
    }
    RgbaImage::new(resized.width(), resized.height(), data).map(Some)
}
