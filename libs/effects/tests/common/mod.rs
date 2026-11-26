//! Shared helpers of the framework tests.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::chunks_exact_to_as_chunks
)]

use std::sync::Arc;
use sx_effects::{
    EffectCategory, EffectContext, EffectSpec, ImageEffect, SliderOptions, define_effect, float_slider,
    helpers::num,
};
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value, read_json};

/// A JSON object from text (ordered, literal numbers).
pub fn obj(text: &str) -> Object {
    match read_json(text).unwrap() {
        Value::Object(object) => object,
        other => panic!("not an object: {other:?}"),
    }
}

/// Any JSON value from text.
pub fn json(text: &str) -> Value {
    read_json(text).unwrap()
}

/// A 1x1 grey picture.
pub fn pixel(value: u8) -> RgbaImage {
    RgbaImage::new(1, 1, vec![value, value, value, 255]).unwrap()
}

/// A tiny effect that adds `amount` to every colour channel (the `$TS` framework test effect).
pub fn brighten(id: &str, name: &str, category: EffectCategory) -> Arc<dyn ImageEffect> {
    define_effect(
        category,
        EffectSpec {
            id: id.into(),
            name: name.into(),
            icon_key: "sun".into(),
            description: "Adds to the color".into(),
            parameters: vec![float_slider(
                "amount",
                "Amount",
                -100.0,
                100.0,
                0.0,
                &SliderOptions::default(),
            )],
            execution_mode: None,
            apply: Arc::new(|image: &RgbaImage, values: &Object, _context: &EffectContext| {
                let amount = num(values, "amount");
                let mut data = image.data().to_vec();
                // Add to the three colour channels of every pixel, rounding half to even like a clamped array
                for pixel in data.chunks_exact_mut(4) {
                    for channel in pixel.iter_mut().take(3) {
                        let sum = f64::from(*channel) + amount;
                        *channel = sx_color::round_half_even(sum).clamp(0.0, 255.0) as u8;
                    }
                }
                Ok(RgbaImage::new(image.width(), image.height(), data)?)
            }),
        },
    )
}
