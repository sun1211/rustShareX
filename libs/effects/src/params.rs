//! Parameter schema, builders and value resolution.
//!
//! Original: `Parameters/EffectParameters.cs` and `EffectParameter.Apply`.
//! Ported from: `$TS packages/core/src/features/image-effects/parameters.ts` (and the parameter types of `types.ts`).

use crate::error::EffectError;
use sx_color::{Rgba, round_half_even};
use sx_sharex_json::{Object, Value};

/// One option of an enum parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectOption {
    /// The shown text.
    pub label: String,
    /// The stored value (the enum member name).
    pub value: String,
}

/// Original `SliderEffectParameter`: int and float sliders differ only in how the value is converted when applied.
#[derive(Clone, Debug, PartialEq)]
pub struct Slider {
    /// Lowest value.
    pub minimum: f64,
    /// Highest value.
    pub maximum: f64,
    /// Value of a fresh effect.
    pub default_value: f64,
    /// Distance between ticks.
    pub tick_frequency: f64,
    /// Whether the thumb snaps to the ticks.
    pub is_snap_to_tick_enabled: bool,
    /// Avalonia format string; `{}{0:0}` shows the value without decimals.
    pub value_string_format: String,
}

/// Original `NumericEffectParameter`: int numeric rounds away from zero, double numeric passes the value through.
#[derive(Clone, Debug, PartialEq)]
pub struct Numeric {
    /// Lowest value.
    pub minimum: f64,
    /// Highest value.
    pub maximum: f64,
    /// Value of a fresh effect.
    pub default_value: f64,
    /// Spinner step.
    pub increment: f64,
    /// Display format of the value.
    pub format_string: String,
}

/// The plain property kinds of the legacy `ImageEffectsLib` classes (the editor effects do not use them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyKind {
    /// A gradient object.
    Gradient,
    /// A `Point`.
    Point,
    /// A `Size`.
    Size,
    /// A font.
    Font,
    /// `ImageMargins`.
    Margins,
    /// A floating-point number.
    Number,
    /// An integer.
    Int,
    /// A bool (flag).
    Flag,
    /// A colour stored as converter text.
    ColorText,
    /// Plain text.
    String,
    /// An enum choice.
    Choice,
}

/// What a parameter is and how its value is converted.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    /// Rounded half to even when applied (.NET `Math.Round`).
    IntSlider(Slider),
    /// Narrowed to single precision when applied.
    FloatSlider(Slider),
    /// A checkbox.
    Bool {
        /// Value of a fresh effect.
        default_value: bool,
    },
    /// One of a fixed list of member names.
    Enum {
        /// The members, in declaration order.
        options: Vec<EffectOption>,
        /// Index of the default in `options`.
        default_index: usize,
    },
    /// An RGBA colour (an object `{r, g, b, a}` in values).
    Color {
        /// Value of a fresh effect.
        default_value: Rgba,
    },
    /// Rounded away from zero when applied.
    IntNumeric(Numeric),
    /// Passed through when applied.
    DoubleNumeric(Numeric),
    /// Free text.
    Text {
        /// Value of a fresh effect.
        default_value: String,
    },
    /// A path to a file of the image effects folder.
    FilePath {
        /// Value of a fresh effect.
        default_value: String,
        /// The file dialog filter.
        file_filter: Option<String>,
    },
    /// A legacy property kept as plain data.
    Legacy {
        /// The property kind.
        kind: LegacyKind,
        /// The stored form of the default.
        default_value: Value,
        /// Member names of a `Choice`, in declaration order.
        options: Option<Vec<String>>,
    },
}

/// One parameter of an effect.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectParam {
    /// Key in the values (and in presets).
    pub key: String,
    /// The shown label.
    pub label: String,
    /// Optional tooltip.
    pub description: Option<String>,
    /// Kind and defaults.
    pub kind: ParamKind,
}

/// Optional parts of a slider (the builders' defaults match the original).
#[derive(Clone, Debug, Default)]
pub struct SliderOptions {
    /// Default 1.
    pub tick_frequency: Option<f64>,
    /// Default true.
    pub is_snap_to_tick_enabled: Option<bool>,
    /// Default `{}{0:0}`.
    pub value_string_format: Option<String>,
    /// Tooltip.
    pub description: Option<String>,
}

/// Optional parts of a numeric box.
#[derive(Clone, Debug, Default)]
pub struct NumericOptions {
    /// Default 1.
    pub increment: Option<f64>,
    /// Default `0` (int) or `0.0` (double).
    pub format_string: Option<String>,
    /// Tooltip.
    pub description: Option<String>,
}

/// Original: `EffectParameters.IntSlider`.
pub fn int_slider(
    key: &str,
    label: &str,
    minimum: f64,
    maximum: f64,
    default_value: f64,
    options: &SliderOptions,
) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: options.description.clone(),
        kind: ParamKind::IntSlider(slider_of(minimum, maximum, default_value, options)),
    }
}

/// Original: `EffectParameters.FloatSlider`.
pub fn float_slider(
    key: &str,
    label: &str,
    minimum: f64,
    maximum: f64,
    default_value: f64,
    options: &SliderOptions,
) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: options.description.clone(),
        kind: ParamKind::FloatSlider(slider_of(minimum, maximum, default_value, options)),
    }
}

/// The slider part with the builders' defaults filled in.
fn slider_of(minimum: f64, maximum: f64, default_value: f64, options: &SliderOptions) -> Slider {
    Slider {
        minimum,
        maximum,
        default_value,
        tick_frequency: options.tick_frequency.unwrap_or(1.0),
        is_snap_to_tick_enabled: options.is_snap_to_tick_enabled.unwrap_or(true),
        value_string_format: options
            .value_string_format
            .clone()
            .unwrap_or_else(|| "{}{0:0}".to_owned()),
    }
}

/// A checkbox.
pub fn bool_param(key: &str, label: &str, default_value: bool, description: Option<&str>) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: description.map(str::to_owned),
        kind: ParamKind::Bool { default_value },
    }
}

/// Original: `EffectParameters.Enum` — the default must be one of the options, otherwise it is a programming error.
pub fn enum_param(
    key: &str,
    label: &str,
    default_value: &str,
    options: &[(&str, &str)],
    description: Option<&str>,
) -> Result<EffectParam, EffectError> {
    // The original throws ArgumentOutOfRangeException for a default that is not in the list
    let Some(default_index) = options.iter().position(|(_, value)| *value == default_value) else {
        // Report which parameter has the bad default
        return Err(EffectError::EnumDefaultMissing {
            key: key.into(),
            default: default_value.into(),
        });
    };
    Ok(EffectParam {
        key: key.into(),
        label: label.into(),
        description: description.map(str::to_owned),
        kind: ParamKind::Enum {
            options: options
                .iter()
                .map(|(option_label, value)| EffectOption {
                    label: (*option_label).into(),
                    value: (*value).into(),
                })
                .collect(),
            default_index,
        },
    })
}

/// A colour picker.
pub fn color_param(key: &str, label: &str, default_value: Rgba, description: Option<&str>) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: description.map(str::to_owned),
        kind: ParamKind::Color { default_value },
    }
}

/// Original: `EffectParameters.IntNumeric` — the applied value is rounded away from zero.
pub fn int_numeric(
    key: &str,
    label: &str,
    minimum: f64,
    maximum: f64,
    default_value: f64,
    options: &NumericOptions,
) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: options.description.clone(),
        kind: ParamKind::IntNumeric(numeric_of(minimum, maximum, default_value, options, "0")),
    }
}

/// Original: `EffectParameters.DoubleNumeric` — one decimal by default.
pub fn double_numeric(
    key: &str,
    label: &str,
    minimum: f64,
    maximum: f64,
    default_value: f64,
    options: &NumericOptions,
) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: options.description.clone(),
        kind: ParamKind::DoubleNumeric(numeric_of(minimum, maximum, default_value, options, "0.0")),
    }
}

/// The numeric part with the builders' defaults filled in.
fn numeric_of(
    minimum: f64,
    maximum: f64,
    default_value: f64,
    options: &NumericOptions,
    default_format: &str,
) -> Numeric {
    Numeric {
        minimum,
        maximum,
        default_value,
        increment: options.increment.unwrap_or(1.0),
        format_string: options
            .format_string
            .clone()
            .unwrap_or_else(|| default_format.to_owned()),
    }
}

/// A text box.
pub fn text_param(key: &str, label: &str, default_value: &str, description: Option<&str>) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: description.map(str::to_owned),
        kind: ParamKind::Text {
            default_value: default_value.into(),
        },
    }
}

/// A file picker.
pub fn file_path_param(
    key: &str,
    label: &str,
    default_value: &str,
    file_filter: Option<&str>,
    description: Option<&str>,
) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: description.map(str::to_owned),
        kind: ParamKind::FilePath {
            default_value: default_value.into(),
            file_filter: file_filter.map(str::to_owned),
        },
    }
}

/// Legacy kinds (gradient, point, size, font, margins, ...): the value is plain data and is used as given.
pub fn legacy_param(
    kind: LegacyKind,
    key: &str,
    label: &str,
    default_value: Value,
    description: Option<&str>,
    options: Option<Vec<String>>,
) -> EffectParam {
    EffectParam {
        key: key.into(),
        label: label.into(),
        description: description.map(str::to_owned),
        kind: ParamKind::Legacy {
            kind,
            default_value,
            options,
        },
    }
}

/// A number as a JSON value: whole numbers are written without a fraction, everything else as the shortest double text.
pub fn number_value(value: f64) -> Value {
    // 2^53 is the last range where every whole double is an exact integer
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        return Value::from(value as i64);
    }
    Value::from_f64(value)
}

/// A colour as the `{r, g, b, a}` object the values hold.
pub fn color_to_value(color: Rgba) -> Value {
    // One integer member per channel
    let mut object = Object::new();
    object.insert("r", Value::from(i64::from(color.r)));
    object.insert("g", Value::from(i64::from(color.g)));
    object.insert("b", Value::from(i64::from(color.b)));
    object.insert("a", Value::from(i64::from(color.a)));
    Value::Object(object)
}

/// The colour of a `{r, g, b, a}` value: all four channels must be whole numbers 0..=255.
fn color_from_value(value: &Value) -> Option<Rgba> {
    // The value must be an object to hold channels
    let Value::Object(object) = value else {
        // Only an object carries channels
        return None;
    };
    // One channel by its key; a missing or fractional or out-of-range one makes the whole value invalid
    let channel = |key: &str| -> Option<u8> {
        let number = object.get(key)?.as_f64()?;
        // A byte holds 0..=255 whole numbers only
        if number.fract() != 0.0 || !(0.0..=255.0).contains(&number) {
            return None;
        }
        Some(number as u8)
    };
    Some(Rgba {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a")?,
    })
}

/// The default value of one parameter.
pub fn default_of(param: &EffectParam) -> Value {
    // Each kind stores its default in its own form
    match &param.kind {
        ParamKind::IntSlider(slider) | ParamKind::FloatSlider(slider) => number_value(slider.default_value),
        ParamKind::IntNumeric(numeric) | ParamKind::DoubleNumeric(numeric) => {
            number_value(numeric.default_value)
        }
        ParamKind::Bool { default_value } => Value::Bool(*default_value),
        // The enum stores the member name of the default option
        ParamKind::Enum {
            options,
            default_index,
        } => options
            .get(*default_index)
            .map_or(Value::Null, |option| Value::String(option.value.clone())),
        ParamKind::Color { default_value } => color_to_value(*default_value),
        ParamKind::Text { default_value } | ParamKind::FilePath { default_value, .. } => {
            Value::String(default_value.clone())
        }
        ParamKind::Legacy { default_value, .. } => default_value.clone(),
    }
}

/// The default values of a schema.
pub fn default_values(params: &[EffectParam]) -> Object {
    params
        .iter()
        .map(|param| (param.key.clone(), default_of(param)))
        .collect()
}

/// Original: `EffectParameter.Apply` — a missing value or one of the wrong type falls back to the default, sliders and numeric
/// boxes convert their number the way their builder does, enum values must be one of the options. Keys that are not in the
/// schema are dropped.
pub fn resolve_values(params: &[EffectParam], raw: Option<&Object>) -> Object {
    let mut resolved = Object::new();
    // Resolve each declared parameter against its own rule
    for param in params {
        let value = raw.and_then(|object| object.get(&param.key));
        // Only a JSON number counts as numeric input
        let number = value.and_then(|v| match v {
            Value::Number(n) => n.as_f64(),
            Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => None,
        });
        // The conversion rule of each kind; anything of the wrong type is the default
        let resolved_value = match (&param.kind, value) {
            (ParamKind::IntSlider(_), _) => {
                number.map_or_else(|| default_of(param), |n| number_value(round_half_even(n)))
            }
            // Single precision, widened back for storage
            (ParamKind::FloatSlider(_), _) => {
                number.map_or_else(|| default_of(param), |n| number_value(f64::from(n as f32)))
            }
            // `round` goes away from zero on halves, like `MidpointRounding.AwayFromZero`
            (ParamKind::IntNumeric(_), _) => {
                number.map_or_else(|| default_of(param), |n| number_value(n.round()))
            }
            (ParamKind::DoubleNumeric(_), _) => number.map_or_else(|| default_of(param), number_value),
            (ParamKind::Bool { .. }, Some(Value::Bool(flag))) => Value::Bool(*flag),
            // An enum value must be one of the options
            (ParamKind::Enum { options, .. }, Some(Value::String(text)))
                if options.iter().any(|o| o.value == *text) =>
            {
                Value::String(text.clone())
            }
            (ParamKind::Color { .. }, Some(candidate)) => {
                color_from_value(candidate).map_or_else(|| default_of(param), color_to_value)
            }
            (ParamKind::Text { .. } | ParamKind::FilePath { .. }, Some(Value::String(text))) => {
                Value::String(text.clone())
            }
            // Legacy kinds carry plain data of their own shape
            (ParamKind::Legacy { .. }, Some(stored)) => stored.clone(),
            (
                ParamKind::Bool { .. }
                | ParamKind::Enum { .. }
                | ParamKind::Color { .. }
                | ParamKind::Text { .. }
                | ParamKind::FilePath { .. }
                | ParamKind::Legacy { .. },
                _,
            ) => default_of(param),
        };
        resolved.insert(param.key.clone(), resolved_value);
    }
    resolved
}
