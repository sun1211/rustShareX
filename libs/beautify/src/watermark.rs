//! Image watermark tool logic: a text or image watermark on one of nine positions with margin, opacity, size/scale and rotation.
//!
//! Original: `ShareX.Tools/Tools/ImageWatermark/ImageWatermarkService`. Ported from:
//! `$TS packages/core/src/features/watermark/watermark.ts`. Reading and writing files is the host's job.

use sx_color::Rgba;
use sx_geometry::Rect;
use sx_raster::{Font, Image, Paint, RasterError, RgbaImage, Sampling, Surface, Typeface};

/// What the watermark is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkType {
    /// A text drawn with the default typeface.
    #[default]
    Text,
    /// A picture scaled to a percentage of the canvas.
    Image,
}

/// Original: `ImageWatermarkPosition`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkPosition {
    /// Top-left corner.
    TopLeft,
    /// Top edge, centred.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Left edge, centred.
    MiddleLeft,
    /// Centre.
    Center,
    /// Right edge, centred.
    MiddleRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, centred.
    BottomCenter,
    /// Bottom-right corner.
    #[default]
    BottomRight,
}

/// Everything that decides how the watermark looks and where it sits.
#[derive(Debug, Clone, PartialEq)]
pub struct WatermarkOptions {
    /// Text or image.
    pub kind: WatermarkType,
    /// The text of a text watermark (lines split by `\n`).
    pub text: String,
    /// Where it sits.
    pub position: WatermarkPosition,
    /// Distance from the chosen edges.
    pub margin: f64,
    /// 0..=100.
    pub opacity: f64,
    /// Text size in pixels.
    pub text_size: f64,
    /// Text colour (its alpha is replaced by the opacity).
    pub text_color: Rgba,
    /// Image watermark: percent of the canvas (1..=100) the picture may fill.
    pub image_scale: f64,
    /// Rotation in degrees.
    pub rotation: f64,
}

impl Default for WatermarkOptions {
    fn default() -> Self {
        Self {
            kind: WatermarkType::Text,
            text: "ShareX".into(),
            position: WatermarkPosition::BottomRight,
            margin: 10.0,
            opacity: 50.0,
            text_size: 32.0,
            text_color: Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
            image_scale: 20.0,
            rotation: 0.0,
        }
    }
}

/// Resources a watermark may need.
#[derive(Clone, Copy, Default)]
pub struct WatermarkResources<'a> {
    /// The default typeface; without one a text watermark draws nothing.
    pub typeface: Option<&'a Typeface>,
    /// The picture of an image watermark.
    pub watermark_image: Option<&'a RgbaImage>,
}

/// Original: `GetLocation` — integer division like C#, margin measured inwards from the chosen edges.
pub fn watermark_location(
    canvas_width: f64,
    canvas_height: f64,
    width: f64,
    height: f64,
    position: WatermarkPosition,
    margin: f64,
) -> (f64, f64) {
    let left = margin;
    let center_x = ((canvas_width - width) / 2.0).trunc();
    let right = canvas_width - width - margin;
    let top = margin;
    let center_y = ((canvas_height - height) / 2.0).trunc();
    let bottom = canvas_height - height - margin;
    // One case per position
    match position {
        WatermarkPosition::TopLeft => (left, top),
        WatermarkPosition::TopCenter => (center_x, top),
        WatermarkPosition::TopRight => (right, top),
        WatermarkPosition::MiddleLeft => (left, center_y),
        WatermarkPosition::Center => (center_x, center_y),
        WatermarkPosition::MiddleRight => (right, center_y),
        WatermarkPosition::BottomLeft => (left, bottom),
        WatermarkPosition::BottomCenter => (center_x, bottom),
        WatermarkPosition::BottomRight => (right, bottom),
    }
}

/// Original: `GetPreviewSize` — the picture is scaled down so its larger side is at most 1600 pixels.
pub const MAX_PREVIEW_DIMENSION: u32 = 1600;

/// The preview size of a picture (half-even rounding like .NET, at least 1 pixel per side).
pub fn watermark_preview_size(width: u32, height: u32) -> (u32, u32) {
    let largest = width.max(height);
    // Small pictures are previewed at full size
    if largest <= MAX_PREVIEW_DIMENSION {
        return (width, height);
    }
    let scale = f64::from(MAX_PREVIEW_DIMENSION) / f64::from(largest);
    let side = |v: u32| ((f64::from(v) * scale).round_ties_even() as u32).max(1);
    (side(width), side(height))
}

/// Original: `CreatePreview` — margin and text size follow the preview scale (margin >= 0, text size >= 1).
pub fn scale_watermark_options_for_preview(
    options: &WatermarkOptions,
    preview_scale: f64,
) -> WatermarkOptions {
    WatermarkOptions {
        margin: (options.margin * preview_scale).round_ties_even().max(0.0),
        text_size: (options.text_size * preview_scale).max(1.0),
        ..options.clone()
    }
}

/// Text alpha byte: `opacity / 100 * 255` rounded half to even (a non-finite opacity is 0).
fn text_alpha(opacity: f64) -> u8 {
    // A NaN/infinite opacity is treated as a default instead of poisoning the alpha maths
    let percent = if opacity.is_finite() {
        opacity.clamp(0.0, 100.0)
    } else {
        0.0
    };
    (percent / 100.0 * 255.0).round_ties_even().clamp(0.0, 255.0) as u8
}

/// Image alpha byte: `opacity * 2.55` rounded half to even (a non-finite opacity is 0).
fn image_alpha(opacity: f64) -> u8 {
    // A NaN/infinite opacity is treated as a default instead of poisoning the alpha maths
    let percent = if opacity.is_finite() {
        opacity.clamp(0.0, 100.0)
    } else {
        0.0
    };
    (percent * 2.55).round_ties_even().clamp(0.0, 255.0) as u8
}

/// A drawing step that could not allocate its surface means "no watermark" (the original's out-of-memory path).
fn or_nothing<T>(result: Result<T, RasterError>) -> Result<Option<T>, RasterError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(RasterError::TooLarge { .. } | RasterError::ZeroSize { .. }) => Ok(None),
        Err(other) => Err(other),
    }
}

/// Original: `CreateTextWatermark` — lines drawn 2 px in, size ceil(width) + 4 by ceil(lineHeight * lines) + 4.
fn create_text_watermark(
    options: &WatermarkOptions,
    resources: &WatermarkResources<'_>,
) -> Result<Option<RgbaImage>, RasterError> {
    // Blank text and a missing typeface draw nothing
    let Some(typeface) = resources.typeface else {
        return Ok(None);
    };
    // Blank text draws nothing
    if options.text.trim().is_empty() {
        // No watermark is produced, which the caller treats as "leave the picture untouched"
        return Ok(None);
    }
    // A NaN/infinite size falls back to a default so the layout stays finite
    let size = if options.text_size.is_finite() {
        options.text_size.max(1.0)
    } else {
        1.0
    };
    let font = Font::new(typeface, size)?;
    let text = options.text.replace('\r', "");
    let lines: Vec<&str> = text.split('\n').collect();
    let metrics = font.metrics();
    let line_height = metrics.descent + metrics.ascent + metrics.leading;
    // The widest line decides the width
    let widest = lines
        .iter()
        .map(|line| font.measure(line).width)
        .fold(0.0_f64, f64::max);
    let width = (widest.ceil() + 4.0).max(1.0);
    let height = ((line_height * lines.len() as f64).ceil() + 4.0).max(1.0);
    // A size beyond the engine's limits is the out-of-memory case: no watermark
    let (w, h) = (
        width.min(f64::from(u32::MAX)) as u32,
        height.min(f64::from(u32::MAX)) as u32,
    );
    // A zero-sized or unallocatable surface means there is nothing to draw
    let Some(mut surface) = or_nothing(Surface::new(w, h))? else {
        // Report "no watermark" rather than an error
        return Ok(None);
    };
    // Alpha = opacity / 100 * 255, rounded half to even
    let paint = Paint {
        color: Rgba {
            a: text_alpha(options.opacity),
            ..options.text_color
        },
        anti_alias: true,
        ..Paint::default()
    };
    // Each line sits at x = 2 and a baseline of 2 + ascent + index * lineHeight
    for (index, line) in lines.iter().enumerate() {
        surface.draw_text(
            line,
            2.0,
            2.0 + metrics.ascent + index as f64 * line_height,
            &font,
            &paint,
        )?;
    }
    surface.read_rgba().map(Some)
}

/// Original: `CreateImageWatermark` — scaled to fit `imageScale` percent of the canvas, opacity as paint alpha.
fn create_image_watermark(
    canvas_width: u32,
    canvas_height: u32,
    options: &WatermarkOptions,
    resources: &WatermarkResources<'_>,
) -> Result<Option<RgbaImage>, RasterError> {
    // No picture: nothing to draw (a picture always has at least one pixel)
    let Some(picture) = resources.watermark_image else {
        return Ok(None);
    };
    let (pw, ph) = (f64::from(picture.width()), f64::from(picture.height()));
    // A NaN/infinite scale falls back to a default so the size stays finite
    let scale_percent = if options.image_scale.is_finite() {
        options.image_scale.clamp(1.0, 100.0)
    } else {
        1.0
    };
    let percentage = scale_percent / 100.0;
    let scale = (f64::from(canvas_width) * percentage / pw).min(f64::from(canvas_height) * percentage / ph);
    let side = |v: f64| ((v * scale).round_ties_even().max(1.0)).min(f64::from(u32::MAX)) as u32;
    let (width, height) = (side(pw), side(ph));
    let source = Image::from_rgba(picture)?;
    // A zero-sized or unallocatable surface means there is nothing to draw
    let Some(mut surface) = or_nothing(Surface::new(width, height))? else {
        // Report "no watermark" rather than an error
        return Ok(None);
    };
    // The opacity is the paint alpha; the colour channels are ignored when drawing an image
    let paint = Paint {
        color: Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: image_alpha(options.opacity),
        },
        ..Paint::default()
    };
    surface.draw_image_rect(
        &source,
        Rect::new(0.0, 0.0, pw, ph),
        Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
        Sampling::Mitchell,
        Some(&paint),
    )?;
    surface.read_rgba().map(Some)
}

/// Original: `Rotate` — the watermark on a canvas that holds the rotated bounding box; angles below 0.01° copy it.
fn rotate_watermark(watermark: RgbaImage, angle: f64) -> Result<RgbaImage, RasterError> {
    // A non-finite angle means no rotation; otherwise wrap to one full turn
    let turn = if angle.is_finite() { angle % 360.0 } else { 0.0 };
    // Practically no rotation
    if turn.abs() < 0.01 {
        return Ok(watermark);
    }
    let radians = turn.to_radians();
    let (sin, cos) = (radians.sin().abs(), radians.cos().abs());
    let (ww, wh) = (f64::from(watermark.width()), f64::from(watermark.height()));
    let width = ((ww * cos + wh * sin).ceil().max(1.0)).min(f64::from(u32::MAX)) as u32;
    let height = ((ww * sin + wh * cos).ceil().max(1.0)).min(f64::from(u32::MAX)) as u32;
    let source = Image::from_rgba(&watermark)?;
    // Out of memory: keep the unrotated watermark
    let Some(mut surface) = or_nothing(Surface::new(width, height))? else {
        return Ok(watermark);
    };
    surface.translate(f64::from(width) / 2.0, f64::from(height) / 2.0)?;
    surface.rotate(turn)?;
    surface.translate(-ww / 2.0, -wh / 2.0)?;
    surface.draw_image(&source, 0.0, 0.0, None)?;
    surface.read_rgba()
}

/// Original: `Apply` — a copy of `source` with the watermark drawn at its position; unchanged when there is nothing to draw.
///
/// # Errors
/// Any error of the drawing engine (a watermark too large to allocate is skipped, not an error).
pub fn apply_watermark(
    source: &RgbaImage,
    options: &WatermarkOptions,
    resources: &WatermarkResources<'_>,
) -> Result<RgbaImage, RasterError> {
    // Text or image, per the options
    let made = match options.kind {
        WatermarkType::Text => create_text_watermark(options, resources)?,
        WatermarkType::Image => create_image_watermark(source.width(), source.height(), options, resources)?,
    };
    // Nothing to draw: the copy
    let Some(watermark) = made else {
        return Ok(source.clone());
    };
    let rotated = rotate_watermark(watermark, options.rotation)?;
    // A non-finite margin counts as 0
    let margin = if options.margin.is_finite() {
        options.margin
    } else {
        0.0
    };
    let (x, y) = watermark_location(
        f64::from(source.width()),
        f64::from(source.height()),
        f64::from(rotated.width()),
        f64::from(rotated.height()),
        options.position,
        margin,
    );
    let base = Image::from_rgba(source)?;
    let top = Image::from_rgba(&rotated)?;
    let mut surface = Surface::new(source.width(), source.height())?;
    surface.draw_image(&base, 0.0, 0.0, None)?;
    surface.draw_image(&top, x, y, None)?;
    surface.read_rgba()
}
