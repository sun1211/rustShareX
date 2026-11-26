//! Image filters and colour filters.

use crate::{RasterError, f32_of};
use skia_safe::{color_filters, image_filters};
use sx_color::Rgba;

/// What a blur or shader samples beyond the picture's edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileMode {
    /// Repeat the edge pixel.
    Clamp,
    /// Tile the picture.
    Repeat,
    /// Tile the picture mirrored.
    Mirror,
    /// Transparent beyond the edge.
    Decal,
}

impl TileMode {
    /// The engine value.
    pub(crate) fn to_skia(self) -> skia_safe::TileMode {
        match self {
            Self::Clamp => skia_safe::TileMode::Clamp,
            Self::Repeat => skia_safe::TileMode::Repeat,
            Self::Mirror => skia_safe::TileMode::Mirror,
            Self::Decal => skia_safe::TileMode::Decal,
        }
    }
}

/// A filter applied to everything a paint draws (blur, drop shadow, morphology, colour).
#[derive(Clone)]
pub struct ImageFilter {
    pub(crate) inner: skia_safe::ImageFilter,
}

impl ImageFilter {
    /// Gaussian blur with standard deviations in pixels; a negative or non-finite sigma is refused.
    pub fn blur(sigma_x: f64, sigma_y: f64, tile: TileMode) -> Result<Self, RasterError> {
        let (sx, sy) = (f32_of("sigma_x", sigma_x)?, f32_of("sigma_y", sigma_y)?);
        // A negative deviation has no meaning
        if sx < 0.0 || sy < 0.0 {
            return Err(RasterError::InvalidArgument("blur sigma is negative"));
        }
        image_filters::blur((sx, sy), tile.to_skia(), None, None)
            .map(|inner| Self { inner })
            .ok_or(RasterError::Engine("blur filter"))
    }

    /// Drop shadow: the picture plus a blurred, tinted copy offset by `(dx, dy)`; `None` for bad numbers.
    pub fn drop_shadow(dx: f64, dy: f64, sigma_x: f64, sigma_y: f64, color: Rgba) -> Option<Self> {
        let (dx, dy) = (f32_of("dx", dx).ok()?, f32_of("dy", dy).ok()?);
        let (sx, sy) = (f32_of("sigma_x", sigma_x).ok()?, f32_of("sigma_y", sigma_y).ok()?);
        // A negative deviation has no meaning
        if sx < 0.0 || sy < 0.0 {
            return None;
        }
        image_filters::drop_shadow((dx, dy), (sx, sy), color4(color), None, None, None)
            .map(|inner| Self { inner })
    }

    /// Colour filter as an image filter, so it can be combined with other filters.
    pub fn color_filter(filter: &ColorFilter) -> Option<Self> {
        let inner = filter.inner.clone()?;
        image_filters::color_filter(inner, None, None).map(|inner| Self { inner })
    }

    /// Morphological dilate (grow bright / opaque areas) by the radii; `None` for negative or non-finite radii.
    pub fn dilate(radius_x: f64, radius_y: f64) -> Option<Self> {
        let (rx, ry) = Self::radii(radius_x, radius_y)?;
        image_filters::dilate((rx, ry), None, None).map(|inner| Self { inner })
    }

    /// Morphological erode (shrink bright / opaque areas) by the radii; `None` for negative or non-finite radii.
    pub fn erode(radius_x: f64, radius_y: f64) -> Option<Self> {
        let (rx, ry) = Self::radii(radius_x, radius_y)?;
        image_filters::erode((rx, ry), None, None).map(|inner| Self { inner })
    }

    /// Radii as engine floats, or `None` when one is negative or not finite.
    fn radii(x: f64, y: f64) -> Option<(f32, f32)> {
        let (rx, ry) = (f32_of("radius_x", x).ok()?, f32_of("radius_y", y).ok()?);
        // A negative radius has no meaning
        if rx < 0.0 || ry < 0.0 {
            return None;
        }
        Some((rx, ry))
    }
}

/// A per-pixel colour transform (matrix or blend with a constant).
#[derive(Clone)]
pub struct ColorFilter {
    pub(crate) inner: Option<skia_safe::ColorFilter>,
}

impl ColorFilter {
    /// 4x5 row-major matrix (`out = M * [r g b a 1]`); channel entries are plain factors, the offsets in columns
    /// 4, 9, 14 and 19 are on the 0..255 scale like the `$TS` adapter, and a non-finite entry is refused.
    pub fn matrix(values: &[f32; 20]) -> Result<Self, RasterError> {
        let mut scaled = *values;
        // Walk every entry: reject non-finite values and bring the offsets to the engine's 0..1 scale
        for (index, value) in scaled.iter_mut().enumerate() {
            // A NaN or infinite entry would poison the whole filter
            if !value.is_finite() {
                return Err(RasterError::NonFinite("matrix entry"));
            }
            // Columns 4 of each row are the offsets
            if index % 5 == 4 {
                *value /= 255.0;
            }
        }
        Ok(Self {
            inner: Some(color_filters::matrix_row_major(&scaled, None)),
        })
    }

    /// Blends every pixel with a constant colour in the given mode (`src-in` tints a shape).
    pub fn blend(color: Rgba, mode: crate::BlendMode) -> Self {
        Self {
            inner: color_filters::blend(
                skia_safe::Color::from_argb(color.a, color.r, color.g, color.b),
                mode.to_skia(),
            ),
        }
    }
}

/// A float colour with straight alpha.
pub(crate) fn color4(c: Rgba) -> skia_safe::Color4f {
    skia_safe::Color4f::new(
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    )
}
