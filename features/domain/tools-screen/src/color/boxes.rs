//! The value boxes of the colour picker window. Original: `ColorPickerWindow.SetColor` and the `On*ValueChanged`
//! handlers; ported from `$TS packages/core/src/features/tools/color-picker/boxes.ts`. Every colour model shows in whole
//! numbers and an edit in one box recomputes the colour, which refills all the others.

use sx_color::{
    ColorFormat, Rgba, brightness100, cmyk_to_color, color_to_cmyk, color_to_decimal, color_to_hex,
    color_to_hsb, create_cmyk, create_rgba, decimal_to_color, find_closest_known_color, hex_to_color,
    hsb_from_display, hsb_to_color, hue360, saturation100,
};

/// What every box of the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorBoxValues {
    /// Red 0..=255.
    pub red: i32,
    /// Green 0..=255.
    pub green: i32,
    /// Blue 0..=255.
    pub blue: i32,
    /// Alpha 0..=255.
    pub alpha: i32,
    /// Hue in degrees.
    pub hue: i32,
    /// Saturation in percent.
    pub saturation: i32,
    /// Brightness in percent.
    pub brightness: i32,
    /// Cyan in percent.
    pub cyan: i32,
    /// Magenta in percent.
    pub magenta: i32,
    /// Yellow in percent.
    pub yellow: i32,
    /// Key (black) in percent.
    pub key: i32,
    /// `#RRGGBB`.
    pub hex: String,
    /// The decimal value (RGB order).
    pub decimal: i32,
    /// The nearest known colour's name (a read-only box).
    pub name: String,
}

/// Rounds like JavaScript's `Math.round` (half up) to a whole number.
fn whole(value: f64) -> i32 {
    // Half rounds up, as in the `$TS` boxes
    (value + 0.5).floor() as i32
}

/// Original: `SetColor`: whole numbers for every box.
pub fn color_box_values(color: Rgba) -> ColorBoxValues {
    let hsb = color_to_hsb(&color);
    let cmyk = color_to_cmyk(&color);
    ColorBoxValues {
        red: i32::from(color.r),
        green: i32::from(color.g),
        blue: i32::from(color.b),
        alpha: i32::from(color.a),
        hue: whole(hue360(&hsb)),
        saturation: whole(saturation100(&hsb)),
        brightness: whole(brightness100(&hsb)),
        cyan: whole(cmyk.cyan * 100.0),
        magenta: whole(cmyk.magenta * 100.0),
        yellow: whole(cmyk.yellow * 100.0),
        key: whole(cmyk.key * 100.0),
        hex: format!("#{}", color_to_hex(&color, ColorFormat::Rgb)),
        decimal: color_to_decimal(&color, ColorFormat::Rgb),
        name: find_closest_known_color(&color).name.to_owned(),
    }
}

/// Original: `OnRgbValueChanged`; out-of-range values clamp.
pub fn color_from_rgb_boxes(r: i32, g: i32, b: i32, a: i32) -> Rgba {
    create_rgba(r, g, b, a)
}

/// Original: `OnHsbValueChanged`: degrees and percents.
pub fn color_from_hsb_boxes(hue: i32, saturation: i32, brightness: i32, alpha: i32) -> Rgba {
    hsb_to_color(&hsb_from_display(
        f64::from(hue),
        f64::from(saturation),
        f64::from(brightness),
        alpha,
    ))
}

/// Original: `OnCmykValueChanged`: percents.
pub fn color_from_cmyk_boxes(c: i32, m: i32, y: i32, k: i32, alpha: i32) -> Rgba {
    cmyk_to_color(&create_cmyk(
        f64::from(c) / 100.0,
        f64::from(m) / 100.0,
        f64::from(y) / 100.0,
        f64::from(k) / 100.0,
        alpha,
    ))
}

/// Original: `OnHexTextChanged`: eight digits are RGBA, otherwise RGB; `None` while the text is not a colour yet (the box
/// keeps its text and the colour stays).
pub fn color_from_hex_text(text: &str) -> Option<Rgba> {
    let trimmed = text.trim();
    // Eight digits carry the alpha, anything else is read as RGB
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed).chars().count();
    // Alpha-carrying text is RGBA, the rest RGB
    let format = if digits == 8 {
        ColorFormat::Rgba
    } else {
        ColorFormat::Rgb
    };
    hex_to_color(trimmed, format)
}

/// Original: `OnDecimalValueChanged`.
pub fn color_from_decimal_box(value: i32) -> Rgba {
    decimal_to_color(value, ColorFormat::Rgb)
}
