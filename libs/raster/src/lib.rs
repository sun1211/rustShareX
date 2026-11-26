//! Drawing engine wrapper over `skia-safe` (CPU raster): surfaces, images, paints, paths, shaders, filters, text.
//!
//! Original: `System.Drawing` (`Graphics`, `Bitmap`, `Pen`, `Brush`) as used by ShareX.ImageEffectsLib and
//! ShareX.ScreenCaptureLib. Ported from: `$TS packages/core/src/interfaces/raster.ts`, `packages/canvaskit/src/`.
//!
//! The engine types never leave this crate (ADR 0006): callers see [`Surface`], [`Image`], [`Paint`], [`Path`],
//! [`Shader`], [`ImageFilter`], [`ColorFilter`], [`Typeface`] and [`Font`]. Pixels cross the boundary as straight
//! (non-premultiplied) RGBA8 in [`RgbaImage`]; surfaces hold premultiplied pixels internally and un-premultiply on
//! read, exactly like the CanvasKit the goldens were made with. Encoding and decoding belong to `libs/codecs` (R3-03).
//! Every number a caller passes is checked, so a bad value is an error and never a crash.
#![forbid(unsafe_code)]

mod error;
mod filter;
mod image;
mod paint;
mod path;
mod surface;
mod text;

pub use error::RasterError;
pub use filter::{ColorFilter, ImageFilter, TileMode};
pub use image::{Image, RgbaImage};
pub use paint::{BlendMode, Paint, PaintStyle, Sampling, Shader, StrokeCap, StrokeJoin};
pub use path::{Path, PathOp};
pub use surface::Surface;
pub use text::{Font, FontMetrics, TextMetrics, Typeface};

use sx_geometry::{Image as ImageSpace, Point, Rect};

/// Largest width or height of a surface or image in pixels (Skia addresses pixels with 32-bit signed integers).
pub const MAX_DIMENSION: u32 = 32_767;

/// Largest pixel count of a surface or image (about 1 GiB of RGBA); beyond it allocation would abort the process.
pub const MAX_PIXELS: u64 = 1 << 28;

/// Validates a pixel size and returns it as the engine's signed integers.
pub(crate) fn checked_size(width: u32, height: u32) -> Result<(i32, i32), RasterError> {
    // An empty surface or image has no pixels to draw on or read
    if width == 0 || height == 0 {
        return Err(RasterError::ZeroSize { width, height });
    }
    // Reject sizes the engine cannot address or that would exhaust memory
    if width > MAX_DIMENSION || height > MAX_DIMENSION || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(RasterError::TooLarge { width, height });
    }
    // Both fit in i32 because MAX_DIMENSION < i32::MAX
    Ok((width as i32, height as i32))
}

/// A finite `f32` from a caller's `f64`; NaN, infinity and values beyond `f32` range are refused by name.
pub(crate) fn f32_of(name: &'static str, value: f64) -> Result<f32, RasterError> {
    // NaN and infinities are never valid coordinates, sizes or angles
    if !value.is_finite() {
        return Err(RasterError::NonFinite(name));
    }
    let narrowed = value as f32;
    // A finite f64 beyond f32 range would become infinite in the engine
    if !narrowed.is_finite() {
        return Err(RasterError::NonFinite(name));
    }
    Ok(narrowed)
}

/// An engine rectangle from an image-space rectangle (every edge checked).
pub(crate) fn skia_rect(rect: &Rect<ImageSpace>) -> Result<skia_safe::Rect, RasterError> {
    let (x, y) = (f32_of("rect.x", rect.x)?, f32_of("rect.y", rect.y)?);
    let (w, h) = (
        f32_of("rect.width", rect.width)?,
        f32_of("rect.height", rect.height)?,
    );
    Ok(skia_safe::Rect::from_xywh(x, y, w, h))
}

/// An engine point from an image-space point.
pub(crate) fn skia_point(point: &Point<ImageSpace>) -> Result<skia_safe::Point, RasterError> {
    Ok(skia_safe::Point::new(
        f32_of("point.x", point.x)?,
        f32_of("point.y", point.y)?,
    ))
}

/// An image-space rectangle from an engine rectangle.
pub(crate) fn rect_back(rect: &skia_safe::Rect) -> Rect<ImageSpace> {
    Rect::new(
        f64::from(rect.left),
        f64::from(rect.top),
        f64::from(rect.width()),
        f64::from(rect.height()),
    )
}
