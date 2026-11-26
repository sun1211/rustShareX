//! Readers for the stored property values of the legacy `ImageEffectsLib` effects, and the typed reads of resolved values.
//!
//! Original: Newtonsoft.Json with the `System.ComponentModel` type converters (Color, Point, Size, `ImageMargins`,
//! `ImageFont`, `GradientInfo`, enums, flags enums). Ported from: `$TS packages/core/src/features/image-effects/legacy/values.ts`.
//! Every reader falls back to the property's default for a missing or malformed value.

use sx_color::{Rgba, known_colors, round_half_even};
use sx_sharex_json::{Object, Value};

/// `System.Drawing.Color.Transparent` is ARGB 0x00FFFFFF.
pub const TRANSPARENT: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 0,
};

/// The number of a resolved value (0 when missing or not a number), for effect bodies.
pub fn num(values: &Object, key: &str) -> f64 {
    values.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

/// The flag of a resolved value (false when missing).
pub fn bool_of(values: &Object, key: &str) -> bool {
    values.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The text of a resolved value (empty when missing).
pub fn str_of(values: &Object, key: &str) -> String {
    values
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The `{r, g, b, a}` colour of a resolved value (opaque black when missing).
pub fn color_of(values: &Object, key: &str) -> Rgba {
    let opaque_black = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    // A missing or malformed colour is opaque black
    values
        .get(key)
        .and_then(color_from_object)
        .unwrap_or(opaque_black)
}

/// A channel of a stored object as a byte (rounded, clamped).
fn channel(object: &Object, key: &str) -> Option<u8> {
    let value = object.get(key)?.as_f64()?;
    Some(round_half_even(value).clamp(0.0, 255.0) as u8)
}

/// The colour of a `{r, g, b, a?}` object; the alpha is 255 when absent or not a number.
fn color_from_object(value: &Value) -> Option<Rgba> {
    let object = value.as_object()?;
    Some(Rgba {
        r: channel(object, "r")?,
        g: channel(object, "g")?,
        b: channel(object, "b")?,
        a: channel(object, "a").unwrap_or(255),
    })
}

/// A finite number from a JSON number or numeric text.
fn number_of(value: &Value) -> Option<f64> {
    // A JSON number is used as it is; numeric text is parsed (Newtonsoft converts "5" to a number)
    let number = match value {
        Value::Number(_) => value.as_f64()?,
        Value::String(text) => {
            let trimmed = text.trim();
            // Blank text is not a number
            if trimmed.is_empty() {
                return None;
            }
            trimmed.parse::<f64>().ok()?
        }
        // Only numbers and numeric text are numbers
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => return None,
    };
    // Infinity and NaN are not numbers of a preset
    number.is_finite().then_some(number)
}

/// Number property; strings and numerals both count, anything else is the default.
pub fn read_number(values: &Object, key: &str, fallback: f64) -> f64 {
    values.get(key).and_then(number_of).unwrap_or(fallback)
}

/// Integer property: a stored fraction is truncated like a JSON number converted to int.
pub fn read_int(values: &Object, key: &str, fallback: i64) -> i64 {
    // Truncate toward zero; the cast saturates for huge values
    read_number(values, key, fallback as f64).trunc() as i64
}

/// Flag property: a JSON bool or the text `true` / `false` in any case.
pub fn read_bool(values: &Object, key: &str, fallback: bool) -> bool {
    match values.get(key) {
        Some(Value::Bool(flag)) => *flag,
        // Newtonsoft accepts the invariant text form
        Some(Value::String(text)) if text.eq_ignore_ascii_case("true") => true,
        Some(Value::String(text)) if text.eq_ignore_ascii_case("false") => false,
        Some(_) | None => fallback,
    }
}

/// Text property.
pub fn read_string(values: &Object, key: &str, fallback: &str) -> String {
    values
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .to_owned()
}

/// Enum property by member name (case-insensitive) or index; the result is the member's own spelling.
pub fn read_enum_value(values: &Object, key: &str, names: &[&str], fallback: &str) -> String {
    match values.get(key) {
        // A name matches ignoring case
        Some(Value::String(text)) => names
            .iter()
            .find(|name| name.eq_ignore_ascii_case(text.trim()))
            .map_or_else(|| fallback.to_owned(), |name| (*name).to_owned()),
        // A whole number is an index into the members
        Some(value @ Value::Number(_)) => value
            .as_f64()
            .filter(|n| n.fract() == 0.0 && *n >= 0.0)
            .and_then(|n| names.get(n as usize))
            .map_or_else(|| fallback.to_owned(), |name| (*name).to_owned()),
        Some(_) | None => fallback.to_owned(),
    }
}

/// Parts of comma separated text, trimmed.
fn comma_parts(text: &str) -> Vec<&str> {
    text.split(',').map(str::trim).collect()
}

/// Whole number text, optionally negative.
pub(crate) fn parse_whole(part: &str) -> Option<i64> {
    let digits = part.strip_prefix('-').unwrap_or(part);
    // Only ASCII digits make a whole number
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse::<i64>().ok()
}

/// Parses the converter text of a Color: a name, `R, G, B` or `A, R, G, B`; an object `{r,g,b,a}` is accepted too.
pub fn parse_stored_color(stored: &Value) -> Option<Rgba> {
    // An object or a string is a colour; any other JSON type is not
    let text = match stored {
        // An already structured colour
        Value::Object(_) => return color_from_object(stored),
        Value::String(text) => text.trim(),
        // Not a colour at all
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => return None,
    };
    // A known colour name resolves straight to its colour, ignoring case
    if text.eq_ignore_ascii_case("transparent") {
        return Some(TRANSPARENT);
    }
    // Look the text up among the named colours
    if let Some(known) = known_colors()
        .into_iter()
        .find(|k| k.name.eq_ignore_ascii_case(text))
    {
        // A named colour needs no number parsing
        return Some(known.color);
    }
    let parts = comma_parts(text);
    // Only "R, G, B" or "A, R, G, B"
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let mut numbers = Vec::with_capacity(4);
    // Every part is one to three ASCII digits and at most 255
    for part in &parts {
        // Reject empty, too long or non-digit parts (signs, spaces, decimals)
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value = u8::try_from(part.parse::<u32>().ok()?).ok()?;
        numbers.push(value);
    }
    // ARGB when four numbers are given, RGB otherwise
    match numbers.as_slice() {
        [a, r, g, b] => Some(Rgba {
            r: *r,
            g: *g,
            b: *b,
            a: *a,
        }),
        [r, g, b] => Some(Rgba {
            r: *r,
            g: *g,
            b: *b,
            a: 255,
        }),
        _ => None,
    }
}

/// Colour property.
pub fn read_color(values: &Object, key: &str, fallback: Rgba) -> Rgba {
    values.get(key).and_then(parse_stored_color).unwrap_or(fallback)
}

/// Point / Size: `x, y` text, or a `{X,Y}` / `{Width,Height}` object.
pub fn read_pair(values: &Object, key: &str, fallback: (f64, f64)) -> (f64, f64) {
    // The value is an object, text, or anything else (then the fallback applies)
    match values.get(key) {
        Some(Value::Object(object)) => {
            // First spelling that exists wins
            let pick = |names: [&str; 4]| names.iter().find_map(|n| object.get(n));
            let a = pick(["X", "Width", "x", "width"]).and_then(|v| v.as_f64());
            let b = pick(["Y", "Height", "y", "height"]).and_then(|v| v.as_f64());
            // Both coordinates must be numbers
            match (a, b) {
                (Some(a), Some(b)) => (a, b),
                _ => fallback,
            }
        }
        Some(Value::String(text)) => {
            let parts = comma_parts(text);
            // Two whole numbers
            match parts.as_slice() {
                [a, b] => match (parse_whole(a), parse_whole(b)) {
                    (Some(a), Some(b)) => (a as f64, b as f64),
                    _ => fallback,
                },
                _ => fallback,
            }
        }
        Some(_) | None => fallback,
    }
}

/// `ImageMargins`: one number for all sides or `left, top, right, bottom`.
pub fn read_margins(values: &Object, key: &str, fallback: [f64; 4]) -> [f64; 4] {
    // The value is an object, a number, text, or anything else (then the fallback applies)
    match values.get(key) {
        Some(Value::Object(object)) => {
            // A side by either spelling; a missing side is 0
            let side = |a: &str, b: &str| {
                object
                    .get(a)
                    .or_else(|| object.get(b))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
            };
            [
                side("Left", "left"),
                side("Top", "top"),
                side("Right", "right"),
                side("Bottom", "bottom"),
            ]
        }
        // A bare number applies to all sides
        Some(value @ Value::Number(_)) => value.as_f64().map_or(fallback, |n| [n; 4]),
        Some(Value::String(text)) => {
            let parsed: Option<Vec<i64>> = comma_parts(text).into_iter().map(parse_whole).collect();
            // The number of values decides the meaning
            match parsed.as_deref() {
                // One value: all sides
                Some([all]) => [*all as f64; 4],
                // Four values: left, top, right, bottom
                Some([l, t, r, b]) => [*l as f64, *t as f64, *r as f64, *b as f64],
                Some(_) | None => fallback,
            }
        }
        Some(_) | None => fallback,
    }
}

/// Original `ImageGradientMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientMode {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    Vertical,
    /// Top left to bottom right.
    ForwardDiagonal,
    /// Top right to bottom left.
    BackwardDiagonal,
}

impl GradientMode {
    /// The member names, in declaration order.
    pub const NAMES: [&'static str; 4] = ["Horizontal", "Vertical", "ForwardDiagonal", "BackwardDiagonal"];

    /// The member's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Horizontal => "Horizontal",
            Self::Vertical => "Vertical",
            Self::ForwardDiagonal => "ForwardDiagonal",
            Self::BackwardDiagonal => "BackwardDiagonal",
        }
    }

    /// The member of a name (any case).
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Horizontal,
            Self::Vertical,
            Self::ForwardDiagonal,
            Self::BackwardDiagonal,
        ]
        .into_iter()
        .find(|mode| mode.name().eq_ignore_ascii_case(name))
    }
}

/// One colour stop; `location` is a percentage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// The colour.
    pub color: Rgba,
    /// 0..=100.
    pub location: f64,
}

/// Original `GradientInfo`.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// Direction.
    pub mode: GradientMode,
    /// Stops in stored order.
    pub colors: Vec<GradientStop>,
}

/// A gradient object `{Type, Colors:[{Color, Location}]}`; an invalid one is the fallback.
pub fn read_gradient(values: &Object, key: &str, fallback: Gradient) -> Gradient {
    // A gradient is stored as an object with a colour list
    let Some(Value::Object(record)) = values.get(key) else {
        return fallback;
    };
    // The stops must be an array under either spelling of the key
    let Some(Value::Array(list)) = record.get("Colors").or_else(|| record.get("colors")) else {
        // No usable stop list: keep the fallback gradient
        return fallback;
    };
    let mut colors = Vec::with_capacity(list.len());
    // Each stop has a colour and a 0..100 location
    for item in list {
        // A stop that is not an object invalidates the whole gradient
        let Some(stop) = item.as_object() else {
            return fallback;
        };
        let color = stop
            .get("Color")
            .or_else(|| stop.get("color"))
            .and_then(parse_stored_color);
        let location = stop
            .get("Location")
            .or_else(|| stop.get("location"))
            // Only a real number is a location; text is not coerced
            .and_then(|v| match v {
                Value::Number(_) => v.as_f64(),
                Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => None,
            });
        // A malformed stop invalidates the whole gradient
        let (Some(color), Some(location)) = (color, location) else {
            return fallback;
        };
        colors.push(GradientStop {
            color,
            location: location.clamp(0.0, 100.0),
        });
    }
    let mode = record
        .get("Type")
        .or_else(|| record.get("type"))
        .and_then(Value::as_str)
        .and_then(|name| GradientMode::from_name(name.trim()))
        .unwrap_or(GradientMode::Vertical);
    Gradient { mode, colors }
}

/// Default gradient of DrawBackground, DrawBorder and DrawText (four stops).
pub fn default_gradient() -> Gradient {
    let stop = |r: u8, g: u8, b: u8, location: f64| GradientStop {
        color: Rgba { r, g, b, a: 255 },
        location,
    };
    Gradient {
        mode: GradientMode::Vertical,
        colors: vec![
            stop(68, 120, 194, 0.0),
            stop(13, 58, 122, 50.0),
            stop(6, 36, 78, 50.0),
            stop(23, 89, 174, 100.0),
        ],
    }
}

/// Two-colour gradient helper for the effects that pick random pairs.
pub fn two_color_gradient(mode: GradientMode, from: Rgba, to: Rgba) -> Gradient {
    Gradient {
        mode,
        colors: vec![
            GradientStop {
                color: from,
                location: 0.0,
            },
            GradientStop {
                color: to,
                location: 100.0,
            },
        ],
    }
}

/// A stored font `Name, 11.25pt, style=Bold, Italic`.
#[derive(Clone, Debug, PartialEq)]
pub struct LegacyFont {
    /// Family name.
    pub family: String,
    /// Size in pixels at 96 dpi.
    pub size_px: f64,
    /// Bold style.
    pub bold: bool,
    /// Italic style.
    pub italic: bool,
    /// Underline style.
    pub underline: bool,
    /// Strikeout style.
    pub strikeout: bool,
}

impl Default for LegacyFont {
    fn default() -> Self {
        Self {
            family: "Arial".into(),
            size_px: 15.0,
            bold: false,
            italic: false,
            underline: false,
            strikeout: false,
        }
    }
}

/// Pixels per unit of a font size at 96 dpi.
fn font_unit_px(unit: &str) -> Option<f64> {
    match unit {
        "pt" => Some(96.0 / 72.0),
        "px" | "display" | "world" => Some(1.0),
        "in" => Some(96.0),
        "mm" => Some(96.0 / 25.4),
        "doc" => Some(96.0 / 300.0),
        _ => None,
    }
}

/// `<number><unit>` such as `11.25pt` as pixels.
fn parse_font_size(text: &str) -> Option<f64> {
    // The number part is digits with at most one inner dot
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let valid = !number.is_empty()
        && !number.starts_with('.')
        && !number.ends_with('.')
        && number.matches('.').count() <= 1;
    // A malformed number is no size
    if !valid {
        return None;
    }
    Some(number.parse::<f64>().ok()? * font_unit_px(unit)?)
}

/// Font converter text; a missing or malformed value is the fallback (Arial 15px when none is given).
pub fn read_font(values: &Object, key: &str, fallback: Option<LegacyFont>) -> LegacyFont {
    let fallback = fallback.unwrap_or_default();
    // Only the converter text is understood
    let Some(Value::String(text)) = values.get(key) else {
        return fallback;
    };
    let parts = comma_parts(text);
    let family = parts.first().copied().unwrap_or_default();
    // Family and size are mandatory
    let Some(size_px) = parts.get(1).and_then(|p| parse_font_size(p)) else {
        return fallback;
    };
    // A font without a family name cannot be used
    if family.is_empty() {
        // Keep the fallback font
        return fallback;
    }
    let styles = parts.get(2..).unwrap_or_default().join(",").to_lowercase();
    let styles = styles.strip_prefix("style=").unwrap_or(&styles).to_owned();
    LegacyFont {
        family: family.to_owned(),
        size_px,
        bold: styles.contains("bold"),
        italic: styles.contains("italic"),
        underline: styles.contains("underline"),
        strikeout: styles.contains("strikeout"),
    }
}

/// Flags enum `ImageSides` (Top=1, Bottom=2, Left=4, Right=8) stored as `"Top, Left"` or a number.
pub fn read_sides(values: &Object, key: &str, fallback: i64) -> i64 {
    // A number is the flag value, text is a list of names, anything else falls back
    match values.get(key) {
        // A whole number is the flag value itself
        Some(value @ Value::Number(_)) => value
            .as_f64()
            .filter(|n| n.fract() == 0.0)
            .map_or(fallback, |n| n as i64),
        Some(Value::String(text)) => {
            let mut flags = 0;
            // Each name adds its bit; an unknown name makes the whole value invalid
            for name in comma_parts(text) {
                // Flag names are matched ignoring case
                let bit = match name.to_lowercase().as_str() {
                    "none" => 0,
                    "top" => 1,
                    "bottom" => 2,
                    "left" => 4,
                    "right" => 8,
                    // Unknown name: the whole value is invalid
                    _ => return fallback,
                };
                flags |= bit;
            }
            flags
        }
        Some(_) | None => fallback,
    }
}

/// Member names of `ImageContentAlignment` by their flag value.
const PLACEMENTS: [(i64, &str); 9] = [
    (1, "TopLeft"),
    (2, "TopCenter"),
    (4, "TopRight"),
    (16, "MiddleLeft"),
    (32, "MiddleCenter"),
    (64, "MiddleRight"),
    (256, "BottomLeft"),
    (512, "BottomCenter"),
    (1024, "BottomRight"),
];

/// Placement property: a member name, or the flag number of the member.
pub fn read_placement(values: &Object, key: &str, fallback: &str) -> String {
    match values.get(key) {
        // A number is the flag value, not an index
        Some(value @ Value::Number(_)) => value
            .as_f64()
            .and_then(|n| PLACEMENTS.iter().find(|(flag, _)| *flag as f64 == n))
            .map_or_else(|| fallback.to_owned(), |(_, name)| (*name).to_owned()),
        Some(Value::String(text)) => PLACEMENTS
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(text.trim()))
            .map_or_else(|| fallback.to_owned(), |(_, name)| (*name).to_owned()),
        Some(_) | None => fallback.to_owned(),
    }
}
