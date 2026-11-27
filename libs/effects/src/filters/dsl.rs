//! Short builders for the effect definitions of the filter batches.

use super::common::{Px, px_of};
use crate::effect::{EffectCategory, EffectContext, EffectSpec, ImageEffect, define_effect};
use crate::error::EffectError;
use crate::helpers::{bool_of, color_of, num, str_of};
use crate::params::{
    EffectParam, NumericOptions, SliderOptions, bool_param, color_param, double_numeric, enum_param,
    float_slider, int_numeric, int_slider,
};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// A float slider with the builder's default options.
pub fn fslider(key: &str, label: &str, min: f64, max: f64, default: f64) -> EffectParam {
    float_slider(key, label, min, max, default, &SliderOptions::default())
}

/// An int slider with the builder's default options.
pub fn islider(key: &str, label: &str, min: f64, max: f64, default: f64) -> EffectParam {
    int_slider(key, label, min, max, default, &SliderOptions::default())
}

/// An int numeric box.
pub fn inum(key: &str, label: &str, min: f64, max: f64, default: f64) -> EffectParam {
    int_numeric(key, label, min, max, default, &NumericOptions::default())
}

/// A double numeric box.
#[allow(dead_code)] // ported helper of the original, not called by a built-in effect yet
pub fn dnum(key: &str, label: &str, min: f64, max: f64, default: f64) -> EffectParam {
    double_numeric(key, label, min, max, default, &NumericOptions::default())
}

/// A checkbox.
pub fn bparam(key: &str, label: &str, default: bool) -> EffectParam {
    bool_param(key, label, default, None)
}

/// An enum from `(label, value)` pairs; a default that is not an option is a programming error caught by the schema test.
pub fn eparam(key: &str, label: &str, default: &str, options: &[(&str, &str)]) -> EffectParam {
    enum_param(key, label, default, options, None).unwrap_or_else(|_| bool_param(key, label, false, None))
}

/// A colour picker from `[r, g, b, a]`.
pub fn cparam(key: &str, label: &str, default: [u8; 4]) -> EffectParam {
    color_param(
        key,
        label,
        Rgba {
            r: default[0],
            g: default[1],
            b: default[2],
            a: default[3],
        },
        None,
    )
}

/// The number of a resolved value.
pub fn n(values: &Object, key: &str) -> f64 {
    num(values, key)
}

/// The flag of a resolved value.
pub fn b(values: &Object, key: &str) -> bool {
    bool_of(values, key)
}

/// The text (enum member) of a resolved value.
pub fn s(values: &Object, key: &str) -> String {
    str_of(values, key)
}

/// The colour of a resolved value as a pixel.
pub fn col(values: &Object, key: &str) -> Px {
    px_of(color_of(values, key))
}

/// A filter effect from its parts.
pub fn fx(
    id: &str,
    name: &str,
    icon: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    apply: impl Fn(&RgbaImage, &Object, &EffectContext) -> Result<RgbaImage, EffectError> + Send + Sync + 'static,
) -> Arc<dyn ImageEffect> {
    define_effect(
        EffectCategory::Filters,
        EffectSpec {
            id: id.into(),
            name: name.into(),
            icon_key: icon.into(),
            description: description.into(),
            parameters,
            execution_mode: None,
            apply: Arc::new(apply),
        },
    )
}
