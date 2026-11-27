//! Adjustments (R3-05): 32 colour and tone effects, 14 on matrices and tables and 18 per pixel.
//!
//! Original: `ImageEffects/Adjustments`. Ported from: `$TS image-effects/adjustments`.

#[allow(clippy::chunks_exact_to_as_chunks)]
mod matrix;
#[allow(clippy::chunks_exact_to_as_chunks)]
mod per_pixel;
#[allow(clippy::chunks_exact_to_as_chunks)]
pub(crate) mod pixels;

use crate::{
    EffectCategory, EffectError, EffectParam, EffectSpec, ImageEffect, SliderOptions, define_effect,
};
use std::sync::Arc;
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// A slider with the builders' defaults.
pub(crate) const SLIDER: SliderOptions = SliderOptions {
    tick_frequency: None,
    is_snap_to_tick_enabled: None,
    value_string_format: None,
    description: None,
};

/// A slider in tenths without snapping (gamma, clip percent).
pub(crate) fn tenths() -> SliderOptions {
    SliderOptions {
        tick_frequency: Some(0.1),
        is_snap_to_tick_enabled: Some(false),
        value_string_format: Some("{}{0:0.0}".into()),
        description: None,
    }
}

/// The body of an effect that needs nothing but the picture and its values.
pub(crate) type Body = fn(&RgbaImage, &Object) -> Result<RgbaImage, EffectError>;

/// Builds an effect of the adjustments category (without parameters it runs at once).
pub(crate) fn define(
    id: &str,
    name: &str,
    icon_key: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    body: Body,
) -> Arc<dyn ImageEffect> {
    define_in(
        EffectCategory::Adjustments,
        id,
        name,
        icon_key,
        description,
        parameters,
        body,
    )
}

/// Builds an effect of any category from a plain body.
pub(crate) fn define_in(
    category: EffectCategory,
    id: &str,
    name: &str,
    icon_key: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    body: Body,
) -> Arc<dyn ImageEffect> {
    define_effect(
        category,
        EffectSpec {
            id: id.into(),
            name: name.into(),
            icon_key: icon_key.into(),
            description: description.into(),
            parameters,
            execution_mode: None,
            apply: Arc::new(move |image, values, _| body(image, values)),
        },
    )
}

/// All 32 adjustments in catalog order.
pub(crate) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let mut all = matrix::effects();
    all.extend(per_pixel::effects());
    all
}
