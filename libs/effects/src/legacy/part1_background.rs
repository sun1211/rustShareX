//! The two legacy background drawings (original: `ShareX.ImageEffectsLib/Drawings/DrawBackground.cs`, `DrawBackgroundImage.cs`).
//!
//! Ported from: `$TS image-effects/legacy/drawings.ts`. The gradient is filled on the CPU because the raster crate's linear
//! gradient only spaces its stops evenly, while the original's default gradient has two stops at 50 %.

use super::part1_define::{LegacySpec, define_legacy, property};
use crate::adjustments::pixels::image_of;
use crate::helpers::{
    Gradient, GradientMode, GradientStop, default_gradient, read_bool, read_color, read_gradient,
};
use crate::{EffectCategory, EffectContext, EffectError, ImageEffect, LegacyKind, gradient_to_stored};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

/// The two effects in the order of the sorted original file list.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![draw_background(), draw_background_image()]
}

/// Start and end of the gradient axis for a picture, as the original's `GradientInfo.Mode` draws it.
fn axis(mode: GradientMode, width: f64, height: f64) -> ((f64, f64), (f64, f64)) {
    match mode {
        GradientMode::Horizontal => ((0.0, 0.0), (width, 0.0)),
        GradientMode::Vertical => ((0.0, 0.0), (0.0, height)),
        GradientMode::ForwardDiagonal => ((0.0, 0.0), (width, height)),
        GradientMode::BackwardDiagonal => ((width, 0.0), (0.0, height)),
    }
}

/// The colour of the sorted stops at `t` (0..=1): straight RGBA interpolated between the two surrounding stops.
fn color_at(stops: &[GradientStop], t: f64) -> [f64; 4] {
    let channels = |c: &Rgba| [f64::from(c.r), f64::from(c.g), f64::from(c.b), f64::from(c.a)];
    let position = |s: &GradientStop| f64::from((s.location / 100.0) as f32);
    // Before the first stop and after the last one the end colours extend
    let first = &stops[0];
    // Before the first stop the first colour holds
    if t <= position(first) {
        // The first colour as it is
        return channels(&first.color);
    }
    // Find the pair of stops around t and blend between them
    for pair in stops.windows(2) {
        let (from, to) = (position(&pair[0]), position(&pair[1]));
        // t lies in this segment
        if t <= to {
            // Two stops at the same location make a hard edge: the later one starts there
            let amount = if to > from { (t - from) / (to - from) } else { 1.0 };
            let (a, b) = (channels(&pair[0].color), channels(&pair[1].color));
            // The blend of the two colours
            return [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * amount);
        }
    }
    channels(&stops[stops.len() - 1].color)
}

/// Fills the gradient and draws the picture over it (straight alpha source-over); the output is opaque where a stop is.
fn gradient_background(image: &RgbaImage, gradient: &Gradient) -> Result<RgbaImage, EffectError> {
    let (width, height) = (image.width(), image.height());
    let mut stops = gradient.colors.clone();
    // Stops are drawn in location order (a stable sort keeps the stored order of equal locations)
    stops.sort_by(|a, b| a.location.total_cmp(&b.location));
    let ((x0, y0), (x1, y1)) = axis(gradient.mode, f64::from(width), f64::from(height));
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length_squared = dx * dx + dy * dy;
    let mut out = Vec::with_capacity(image.data().len());
    // Every pixel: sample the gradient at the pixel centre, then draw the source pixel over it
    for (index, pixel) in image.data().as_chunks::<4>().0.iter().enumerate() {
        let (px, py) = (
            (index as u32 % width) as f64 + 0.5,
            (index as u32 / width) as f64 + 0.5,
        );
        // A single stop (zero length axis never happens for a non-empty picture) is a solid colour
        let t = if stops.len() < 2 || length_squared == 0.0 {
            0.0
        } else {
            (((px - x0) * dx + (py - y0) * dy) / length_squared).clamp(0.0, 1.0)
        };
        let back = color_at(&stops, t);
        let source_alpha = f64::from(pixel[3]) / 255.0;
        let back_alpha = back[3] / 255.0;
        let out_alpha = source_alpha + back_alpha * (1.0 - source_alpha);
        // Nothing drawn at this pixel
        if out_alpha <= 0.0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        // Colour = (source * sa + back * ba * (1 - sa)) / out alpha
        for channel in 0..3 {
            let mixed =
                f64::from(pixel[channel]) * source_alpha + back[channel] * back_alpha * (1.0 - source_alpha);
            out.push((mixed / out_alpha).round().clamp(0.0, 255.0) as u8);
        }
        out.push((out_alpha * 255.0).round().clamp(0.0, 255.0) as u8);
    }
    image_of(width, height, out)
}

/// A flat colour behind the picture.
fn flat_background(image: &RgbaImage, color: Rgba) -> Result<RgbaImage, EffectError> {
    // A one stop gradient is the solid fill
    let stop = GradientStop { color, location: 0.0 };
    gradient_background(
        image,
        &Gradient {
            mode: GradientMode::Vertical,
            colors: vec![stop],
        },
    )
}

/// Original: DrawBackground — a colour or gradient behind the picture.
fn draw_background() -> Arc<dyn ImageEffect> {
    define_legacy(
        EffectCategory::Drawings,
        LegacySpec {
            type_name: "DrawBackground",
            name: "Background",
            description: "Draws a color or gradient behind the image.",
            parameters: vec![
                property(LegacyKind::ColorText, "Color", Value::from("Black"), None),
                property(LegacyKind::Flag, "UseGradient", Value::Bool(false), None),
                property(
                    LegacyKind::Gradient,
                    "Gradient",
                    gradient_to_stored(&default_gradient()),
                    None,
                ),
            ],
            apply: Arc::new(|image, values: &Object, _: &EffectContext| {
                let black = Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                };
                let gradient = read_gradient(values, "Gradient", default_gradient());
                // The gradient is used only when asked for and valid (at least one stop); otherwise the flat colour
                if read_bool(values, "UseGradient", false) && !gradient.colors.is_empty() {
                    gradient_background(image, &gradient)
                } else {
                    flat_background(image, read_color(values, "Color", black))
                }
            }),
        },
    )
}

/// Original: DrawBackgroundImage — delegates to the modern effect, which is a faithful twin of the legacy drawing.
fn draw_background_image() -> Arc<dyn ImageEffect> {
    // The modern effect keeps its parameters in snake case
    let modern = crate::drawings::effects()
        .into_iter()
        .find(|effect| effect.id() == "draw_background_image");
    define_legacy(
        EffectCategory::Drawings,
        LegacySpec {
            type_name: "DrawBackgroundImage",
            name: "Background image",
            description: "Draws a background image behind the image.",
            parameters: vec![
                property(LegacyKind::String, "ImageFilePath", Value::from(""), None),
                property(LegacyKind::Flag, "Center", Value::Bool(true), None),
                property(LegacyKind::Flag, "Tile", Value::Bool(false), None),
            ],
            apply: Arc::new(move |image, values: &Object, context: &EffectContext| {
                // The modern effect is always in the catalog; without it the picture stays
                let Some(effect) = &modern else {
                    return Ok(image.clone());
                };
                let mut translated = Object::new();
                translated.insert(
                    "image_file_path".to_owned(),
                    values
                        .get("ImageFilePath")
                        .cloned()
                        .unwrap_or_else(|| Value::from("")),
                );
                translated.insert(
                    "center".to_owned(),
                    Value::Bool(read_bool(values, "Center", true)),
                );
                translated.insert("tile".to_owned(), Value::Bool(read_bool(values, "Tile", false)));
                effect.apply(image, &translated, context)
            }),
        },
    )
}
