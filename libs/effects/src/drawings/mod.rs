//! Drawings (R3-07): 13 effects that paint shapes, patterns, pictures and text onto the picture.
//!
//! Original: `ImageEffects/Drawings`. Ported from: `$TS image-effects/drawings` (`shape-effects`, `image-effects`,
//! `text-effects`). The anti-aliased drawing goes through `sx_raster`; text needs a [`DrawingHost`] (see `host.rs`).

mod common;
mod host;
mod images;
mod shapes;
mod text;

pub use common::{
    IntRect, Placement, apply_aspect_ratio, contains_rect, expand_text_variables, get_position, inflate_rect,
    intersects_rect, rotate_flip, sampling_for,
};
pub use host::{DrawingHost, NoHost, TextEnvironment};

use crate::{
    EffectCategory, EffectContext, EffectError, EffectParam, EffectSpec, ImageEffect, define_effect,
};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{ColorFilter, Image, RgbaImage, Surface};
use sx_sharex_json::Object;

/// The drawing effects of the built-in catalog: the text effects have no host and leave the picture alone.
pub(crate) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    drawing_effects(Arc::new(NoHost))
}

/// The 13 drawing effects with a host that supplies fonts and the clock to the text effects.
pub fn drawing_effects(host: Arc<dyn DrawingHost>) -> Vec<Arc<dyn ImageEffect>> {
    let mut all = shapes::effects();
    all.extend(images::effects());
    all.extend(text::effects(host));
    all
}

/// Builds an effect of the drawings category.
pub(crate) fn define(
    id: &str,
    name: &str,
    icon_key: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    apply: impl Fn(&RgbaImage, &Object, &EffectContext) -> Result<RgbaImage, EffectError> + Send + Sync + 'static,
) -> Arc<dyn ImageEffect> {
    define_effect(
        EffectCategory::Drawings,
        EffectSpec {
            id: id.into(),
            name: name.into(),
            icon_key: icon_key.into(),
            description: description.into(),
            parameters,
            execution_mode: None,
            apply: Arc::new(apply),
        },
    )
}

/// Creates a surface the size of `image`, optionally paints the image onto it first, lets `draw` add to it, and returns
/// the pixels. Original: `drawOnSurface`.
pub(crate) fn draw_on_surface(
    image: &RgbaImage,
    draw_source: bool,
    draw: impl FnOnce(&mut Surface, &Image) -> Result<(), EffectError>,
) -> Result<RgbaImage, EffectError> {
    let source = Image::from_rgba(image)?;
    let mut surface = Surface::new(image.width(), image.height())?;
    // 1. The picture goes in first so the drawing lands on top of it
    if draw_source {
        surface.draw_image(&source, 0.0, 0.0, None)?;
    }
    // 2. Effect specific drawing, then the pixels
    draw(&mut surface, &source)?;
    Ok(surface.read_rgba()?)
}

/// Original: `color.WithAlpha((byte)(color.Alpha * factor))` — the product is truncated and wrapped into a byte.
pub(crate) fn with_alpha(color: Rgba, factor: f64) -> Rgba {
    Rgba {
        a: ((f64::from(color.a) * factor).trunc() as i64 & 255) as u8,
        ..color
    }
}

/// A rotation of `degrees` around a point (the surface only rotates around the origin).
pub(crate) fn rotate_about(surface: &mut Surface, degrees: f64, cx: f64, cy: f64) -> Result<(), EffectError> {
    surface.translate(cx, cy)?;
    surface.rotate(degrees)?;
    surface.translate(-cx, -cy)?;
    Ok(())
}

/// The colour filter that modulates a picture with white at alpha `alpha` (0..255): only the alpha channel is scaled.
pub(crate) fn fade_filter(alpha: f64) -> Result<ColorFilter, EffectError> {
    let k = (alpha / 255.0) as f32;
    // Identity on the colour rows, the alpha row scaled by the fade
    #[rustfmt::skip]
    let matrix = [
        1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 0.0, k, 0.0,
    ];
    Ok(ColorFilter::matrix(&matrix)?)
}
