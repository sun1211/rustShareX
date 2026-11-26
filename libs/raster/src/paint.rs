//! Paints, shaders, blend modes and sampling.

use crate::filter::color4;
use crate::{ColorFilter, Image, ImageFilter, RasterError, TileMode, f32_of, skia_point};
use skia_safe::gradient::{Colors, Gradient, Interpolation, shaders};
use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point};

/// How a source colour combines with what is already on the surface (Porter-Duff and separable blends).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    /// Remove everything.
    Clear,
    /// Replace the destination.
    Src,
    /// Source over destination (the default).
    SrcOver,
    /// Source where the destination exists.
    SrcIn,
    /// Source where the destination does not exist.
    SrcOut,
    /// Destination where the source exists.
    DstIn,
    /// Source and destination exclusive.
    Xor,
    /// Add the channels.
    Plus,
    /// Multiply the channels.
    Multiply,
    /// Inverse multiply.
    Screen,
    /// Multiply or screen depending on the destination.
    Overlay,
    /// The darker channel.
    Darken,
    /// The lighter channel.
    Lighten,
    /// Absolute difference.
    Difference,
}

impl BlendMode {
    /// The engine value.
    pub(crate) fn to_skia(self) -> skia_safe::BlendMode {
        match self {
            Self::Clear => skia_safe::BlendMode::Clear,
            Self::Src => skia_safe::BlendMode::Src,
            Self::SrcOver => skia_safe::BlendMode::SrcOver,
            Self::SrcIn => skia_safe::BlendMode::SrcIn,
            Self::SrcOut => skia_safe::BlendMode::SrcOut,
            Self::DstIn => skia_safe::BlendMode::DstIn,
            Self::Xor => skia_safe::BlendMode::Xor,
            Self::Plus => skia_safe::BlendMode::Plus,
            Self::Multiply => skia_safe::BlendMode::Multiply,
            Self::Screen => skia_safe::BlendMode::Screen,
            Self::Overlay => skia_safe::BlendMode::Overlay,
            Self::Darken => skia_safe::BlendMode::Darken,
            Self::Lighten => skia_safe::BlendMode::Lighten,
            Self::Difference => skia_safe::BlendMode::Difference,
        }
    }
}

/// Fill the inside, stroke the outline, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintStyle {
    /// Fill the shape.
    Fill,
    /// Stroke the outline.
    Stroke,
    /// Fill and stroke.
    StrokeAndFill,
}

/// End of an open stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeCap {
    /// Flat at the end point.
    Butt,
    /// Half circle past the end point.
    Round,
    /// Half square past the end point.
    Square,
}

/// Corner of a stroked polyline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeJoin {
    /// Sharp corner.
    Miter,
    /// Rounded corner.
    Round,
    /// Cut corner.
    Bevel,
}

/// How images are sampled when scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampling {
    /// Nearest pixel, no blending.
    Nearest,
    /// Bilinear.
    Linear,
    /// Bicubic, Catmull-Rom (sharp).
    CatmullRom,
    /// Bicubic, Mitchell (soft).
    Mitchell,
}

impl Sampling {
    /// The engine value.
    pub(crate) fn to_skia(self) -> skia_safe::SamplingOptions {
        // One engine option set per sampling kind
        match self {
            Self::Nearest => {
                skia_safe::SamplingOptions::new(skia_safe::FilterMode::Nearest, skia_safe::MipmapMode::None)
            }
            Self::Linear => {
                skia_safe::SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::None)
            }
            Self::CatmullRom => skia_safe::SamplingOptions::from(skia_safe::CubicResampler::catmull_rom()),
            Self::Mitchell => skia_safe::SamplingOptions::from(skia_safe::CubicResampler::mitchell()),
        }
    }
}

/// A colour source other than a flat colour: gradients and images.
#[derive(Clone)]
pub struct Shader {
    pub(crate) inner: skia_safe::Shader,
}

impl Shader {
    /// Linear gradient between two points through at least two evenly spaced colours (straight alpha).
    pub fn linear_gradient(
        from: Point<ImageSpace>,
        to: Point<ImageSpace>,
        colors: &[Rgba],
    ) -> Result<Self, RasterError> {
        let (a, b) = (skia_point(&from)?, skia_point(&to)?);
        let stops = Self::stops(colors)?;
        let gradient = Gradient::new(
            Colors::new(&stops, None, skia_safe::TileMode::Clamp, None),
            Interpolation::default(),
        );
        shaders::linear_gradient((a, b), &gradient, None)
            .map(|inner| Self { inner })
            .ok_or(RasterError::Engine("linear gradient"))
    }

    /// Radial gradient from the centre (first colour) to `radius` (last colour).
    pub fn radial_gradient(
        centre: Point<ImageSpace>,
        radius: f64,
        colors: &[Rgba],
    ) -> Result<Self, RasterError> {
        let c = Self::centre(&centre)?;
        let r = f32_of("radius", radius)?;
        // A radius of zero or less has no area to paint
        if r <= 0.0 {
            return Err(RasterError::InvalidArgument("radius must be positive"));
        }
        let stops = Self::stops(colors)?;
        let gradient = Gradient::new(
            Colors::new(&stops, None, skia_safe::TileMode::Clamp, None),
            Interpolation::default(),
        );
        shaders::radial_gradient((c, r), &gradient, None)
            .map(|inner| Self { inner })
            .ok_or(RasterError::Engine("radial gradient"))
    }

    /// Sweep (conic) gradient around the centre, a full turn through the colours.
    pub fn sweep_gradient(centre: Point<ImageSpace>, colors: &[Rgba]) -> Result<Self, RasterError> {
        let c = Self::centre(&centre)?;
        let stops = Self::stops(colors)?;
        let gradient = Gradient::new(
            Colors::new(&stops, None, skia_safe::TileMode::Clamp, None),
            Interpolation::default(),
        );
        shaders::sweep_gradient(c, (0.0, 360.0), &gradient, None)
            .map(|inner| Self { inner })
            .ok_or(RasterError::Engine("sweep gradient"))
    }

    /// The picture itself as a colour source (for example to fill a polygon with the image).
    pub fn image(image: &Image, tile: TileMode, sampling: Sampling) -> Result<Self, RasterError> {
        image
            .inner
            .to_shader((tile.to_skia(), tile.to_skia()), sampling.to_skia(), None)
            .map(|inner| Self { inner })
            .ok_or(RasterError::Engine("image shader"))
    }

    /// The gradient colours as engine floats; fewer than two is not a gradient.
    fn stops(colors: &[Rgba]) -> Result<Vec<skia_safe::Color4f>, RasterError> {
        // A gradient needs a start and an end colour
        if colors.len() < 2 {
            return Err(RasterError::InvalidArgument(
                "a gradient needs at least two colors",
            ));
        }
        Ok(colors.iter().map(|c| color4(*c)).collect())
    }

    /// A checked centre point (named after the argument so the error says which number was bad).
    fn centre(point: &Point<ImageSpace>) -> Result<skia_safe::Point, RasterError> {
        Ok(skia_safe::Point::new(
            f32_of("centre.x", point.x)?,
            f32_of("centre.y", point.y)?,
        ))
    }
}

/// Everything that decides how a shape is drawn.
#[derive(Clone)]
pub struct Paint {
    /// Flat colour (ignored when a shader is set), straight alpha.
    pub color: Rgba,
    /// Fill, stroke or both.
    pub style: PaintStyle,
    /// Stroke width in pixels (not negative).
    pub stroke_width: f64,
    /// End of open strokes.
    pub cap: StrokeCap,
    /// Corner of stroked polylines.
    pub join: StrokeJoin,
    /// Smooth edges.
    pub anti_alias: bool,
    /// How the colour combines with the destination.
    pub blend_mode: BlendMode,
    /// Gradient or image instead of the flat colour.
    pub shader: Option<Shader>,
    /// Filter applied to the drawn pixels.
    pub image_filter: Option<ImageFilter>,
    /// Colour transform applied to the drawn pixels.
    pub color_filter: Option<ColorFilter>,
    /// Gaussian blur of the shape's coverage (soft edges), in pixels.
    pub mask_blur_sigma: Option<f64>,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            style: PaintStyle::Fill,
            stroke_width: 1.0,
            cap: StrokeCap::Butt,
            join: StrokeJoin::Miter,
            anti_alias: true,
            blend_mode: BlendMode::SrcOver,
            shader: None,
            image_filter: None,
            color_filter: None,
            mask_blur_sigma: None,
        }
    }
}

impl Paint {
    /// The engine paint; negative or non-finite widths and sigmas are refused.
    pub(crate) fn to_skia(&self) -> Result<skia_safe::Paint, RasterError> {
        let width = f32_of("stroke_width", self.stroke_width)?;
        // A negative stroke width has no meaning
        if width < 0.0 {
            return Err(RasterError::InvalidArgument("stroke width is negative"));
        }
        let mut paint = skia_safe::Paint::default();
        paint
            .set_color(skia_safe::Color::from_argb(
                self.color.a,
                self.color.r,
                self.color.g,
                self.color.b,
            ))
            .set_anti_alias(self.anti_alias)
            .set_blend_mode(self.blend_mode.to_skia())
            .set_stroke_width(width)
            // Each style enum maps one to one onto the engine's
            .set_style(match self.style {
                PaintStyle::Fill => skia_safe::PaintStyle::Fill,
                PaintStyle::Stroke => skia_safe::PaintStyle::Stroke,
                PaintStyle::StrokeAndFill => skia_safe::PaintStyle::StrokeAndFill,
            })
            // Cap shape at the ends of an open stroke
            .set_stroke_cap(match self.cap {
                StrokeCap::Butt => skia_safe::PaintCap::Butt,
                StrokeCap::Round => skia_safe::PaintCap::Round,
                StrokeCap::Square => skia_safe::PaintCap::Square,
            })
            // Join shape where two stroke segments meet
            .set_stroke_join(match self.join {
                StrokeJoin::Miter => skia_safe::PaintJoin::Miter,
                StrokeJoin::Round => skia_safe::PaintJoin::Round,
                StrokeJoin::Bevel => skia_safe::PaintJoin::Bevel,
            });
        // Optional parts are set only when present
        if let Some(shader) = &self.shader {
            paint.set_shader(shader.inner.clone());
        }
        // Image filter (blur, shadow, ...)
        if let Some(filter) = &self.image_filter {
            paint.set_image_filter(filter.inner.clone());
        }
        // Colour filter (matrix, blend)
        if let Some(filter) = &self.color_filter {
            paint.set_color_filter(filter.inner.clone());
        }
        // Mask blur: the soft-edge sigma must be a non-negative finite number
        if let Some(sigma) = self.mask_blur_sigma {
            let sigma = f32_of("mask_blur_sigma", sigma)?;
            // A negative sigma has no meaning
            if sigma < 0.0 {
                // Refuse instead of letting the engine guess
                return Err(RasterError::InvalidArgument("mask blur sigma is negative"));
            }
            paint.set_mask_filter(skia_safe::MaskFilter::blur(
                skia_safe::BlurStyle::Normal,
                sigma,
                None,
            ));
        }
        Ok(paint)
    }
}
