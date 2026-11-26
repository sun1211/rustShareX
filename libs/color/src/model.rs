//! Colour model types and their clamping constructors. Original: `ShareX.HelpersLib` `Colors/{RGBA,HSB,CMYK}.cs` and
//! `ColorHelpers.ValidColor`. The original's clamping property setters become the `create_*` functions, so a model
//! built through them can never hold an out-of-range value.

/// 8-bit channels, straight (non-premultiplied) alpha. Original: `System.Drawing.Color` / `RGBA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba {
    /// Red 0..=255.
    pub r: u8,
    /// Green 0..=255.
    pub g: u8,
    /// Blue 0..=255.
    pub b: u8,
    /// Alpha 0..=255 (255 is opaque).
    pub a: u8,
}

/// Hue, saturation and brightness in 0..1; alpha 0..=255. Original: `HSB` (`Hue360`, `Saturation100` are display
/// scales, see [`hue360`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsb {
    /// Hue 0..1 (a full turn).
    pub hue: f64,
    /// Saturation 0..1.
    pub saturation: f64,
    /// Brightness 0..1.
    pub brightness: f64,
    /// Alpha 0..=255.
    pub alpha: u8,
}

/// Cyan, magenta, yellow and key in 0..1; alpha 0..=255.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cmyk {
    /// Cyan 0..1.
    pub cyan: f64,
    /// Magenta 0..1.
    pub magenta: f64,
    /// Yellow 0..1.
    pub yellow: f64,
    /// Key (black) 0..1.
    pub key: f64,
    /// Alpha 0..=255.
    pub alpha: u8,
}

/// Original: `ColorFormat` — the byte order of hex and decimal text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorFormat {
    /// Red, green, blue (alpha is dropped on write and opaque on read).
    Rgb,
    /// Red, green, blue, alpha.
    Rgba,
    /// Alpha, red, green, blue.
    Argb,
}

/// Original: `ColorHelpers.ValidColor` for doubles.
pub fn clamp01(value: f64) -> f64 {
    // NaN becomes 0 (the JavaScript original would let NaN through)
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Original: `ColorHelpers.ValidColor` for ints.
pub fn clamp_byte(value: i32) -> u8 {
    // Clamp into the byte range first, so the narrowing below cannot wrap
    value.clamp(0, 255) as u8
}

/// .NET `Math.Round(double)`: halves go to the even neighbour (`MidpointRounding.ToEven`).
pub fn round_half_even(value: f64) -> f64 {
    let floor = value.floor();
    let diff = value - floor;
    // Below the half → down; above the half → up
    if diff < 0.5 {
        return floor;
    }
    // Above the half
    if diff > 0.5 {
        // Round up
        return floor + 1.0;
    }
    // Exactly half → the even neighbour
    if floor % 2.0 == 0.0 { floor } else { floor + 1.0 }
}

/// Narrow a channel value that is already integral to a byte (out-of-range values saturate, NaN is 0).
pub(crate) fn to_byte(value: f64) -> u8 {
    value.clamp(0.0, 255.0) as u8
}

/// An RGBA colour from any ints; every channel is clamped to 0..=255.
pub fn create_rgba(r: i32, g: i32, b: i32, a: i32) -> Rgba {
    Rgba {
        r: clamp_byte(r),
        g: clamp_byte(g),
        b: clamp_byte(b),
        a: clamp_byte(a),
    }
}

/// An HSB colour; hue, saturation and brightness are clamped to 0..1, alpha to 0..=255.
pub fn create_hsb(hue: f64, saturation: f64, brightness: f64, alpha: i32) -> Hsb {
    Hsb {
        hue: clamp01(hue),
        saturation: clamp01(saturation),
        brightness: clamp01(brightness),
        alpha: clamp_byte(alpha),
    }
}

/// Original: `new HSB(int hue, int saturation, int brightness)` — degrees and percent.
pub fn hsb_from_display(hue360: f64, saturation100: f64, brightness100: f64, alpha: i32) -> Hsb {
    create_hsb(
        hue360 / 360.0,
        saturation100 / 100.0,
        brightness100 / 100.0,
        alpha,
    )
}

/// A CMYK colour; the inks are clamped to 0..1, alpha to 0..=255.
pub fn create_cmyk(cyan: f64, magenta: f64, yellow: f64, key: f64, alpha: i32) -> Cmyk {
    Cmyk {
        cyan: clamp01(cyan),
        magenta: clamp01(magenta),
        yellow: clamp01(yellow),
        key: clamp01(key),
        alpha: clamp_byte(alpha),
    }
}

/// Hue in degrees (0..360).
pub fn hue360(hsb: &Hsb) -> f64 {
    hsb.hue * 360.0
}

/// Saturation in percent (0..100).
pub fn saturation100(hsb: &Hsb) -> f64 {
    hsb.saturation * 100.0
}

/// Brightness in percent (0..100).
pub fn brightness100(hsb: &Hsb) -> f64 {
    hsb.brightness * 100.0
}
