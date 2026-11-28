//! Fonts: parsing, measuring and ink bounds.

use crate::{RasterError, f32_of, rect_back};
use skia_safe::{Data, FontMgr};
use sx_geometry::{Image as ImageSpace, Rect};

/// A parsed font file (TTF/OTF/TTC); cloning shares the data.
#[derive(Clone)]
pub struct Typeface {
    inner: skia_safe::Typeface,
}

impl Typeface {
    /// Parses font bytes; anything that is not a font is refused.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RasterError> {
        FontMgr::default()
            .new_from_data(Data::new_copy(bytes), None)
            .map(|inner| Self { inner })
            .ok_or(RasterError::Engine("font data"))
    }
}

impl Typeface {
    /// An installed face of `family` in the requested weight and slant; an unknown family gets the system's default face.
    pub fn from_system(family: &str, bold: bool, italic: bool) -> Option<Self> {
        let style = skia_safe::FontStyle::new(
            // Bold or regular weight
            if bold {
                skia_safe::font_style::Weight::BOLD
            } else {
                skia_safe::font_style::Weight::NORMAL
            },
            skia_safe::font_style::Width::NORMAL,
            // Italic or upright slant
            if italic {
                skia_safe::font_style::Slant::Italic
            } else {
                skia_safe::font_style::Slant::Upright
            },
        );
        let manager = FontMgr::default();
        // The family by name first, then whatever the system calls its default face
        manager
            .match_family_style(family, style)
            .or_else(|| manager.legacy_make_typeface(None, style))
            .map(|inner| Self { inner })
    }
}

/// A typeface at a size in pixels.
#[derive(Clone)]
pub struct Font {
    pub(crate) inner: skia_safe::Font,
}

/// Advance width and vertical extent of one string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMetrics {
    /// Advance width in pixels.
    pub width: f64,
    /// Distance from the baseline up to the font's top (positive).
    pub ascent: f64,
    /// Distance from the baseline down to the font's bottom (positive).
    pub descent: f64,
}

/// Line metrics of a font.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// Distance from the baseline up to the font's top (positive).
    pub ascent: f64,
    /// Distance from the baseline down to the font's bottom (positive).
    pub descent: f64,
    /// Extra space between lines (not negative).
    pub leading: f64,
}

impl Font {
    /// The typeface at `size` pixels; a size that is not a positive finite number is refused.
    pub fn new(typeface: &Typeface, size: f64) -> Result<Self, RasterError> {
        let size = f32_of("font size", size)?;
        // A zero or negative size cannot draw anything
        if size <= 0.0 {
            return Err(RasterError::InvalidArgument("font size must be positive"));
        }
        Ok(Self {
            inner: skia_safe::Font::from_typeface(typeface.inner.clone(), size),
        })
    }

    /// Width of `text` and the font's ascent and descent.
    pub fn measure(&self, text: &str) -> TextMetrics {
        let (advance, _) = self.inner.measure_str(text, None);
        let (_, metrics) = self.inner.metrics();
        TextMetrics {
            width: f64::from(advance),
            ascent: f64::from(-metrics.ascent),
            descent: f64::from(metrics.descent),
        }
    }

    /// Line metrics of the font.
    pub fn metrics(&self) -> FontMetrics {
        let (_, metrics) = self.inner.metrics();
        FontMetrics {
            ascent: f64::from(-metrics.ascent),
            descent: f64::from(metrics.descent),
            leading: f64::from(metrics.leading.max(0.0)),
        }
    }

    /// The box around the painted pixels of `text`, relative to the baseline origin (`y` is negative above it);
    /// blank text has zero width and height.
    pub fn ink_bounds(&self, text: &str) -> Rect<ImageSpace> {
        let (_, bounds) = self.inner.measure_str(text, None);
        rect_back(&bounds)
    }
}
