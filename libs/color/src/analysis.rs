//! Colour analysis helpers. Original: `ColorHelpers.{PerceivedBrightness,IsLightColor,VisibleColor,Lerp,
//! ColorDifference,RandomColor,StandardColors}`.

use crate::model::Rgba;

/// Opaque white.
pub const WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
/// Opaque black.
pub const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

/// Original: `PerceivedBrightness` — Rec. 601 weights on squared channels, truncated to int.
pub fn perceived_brightness(c: &Rgba) -> i32 {
    let (r, g, b) = (f64::from(c.r), f64::from(c.g), f64::from(c.b));
    // The sum is evaluated left to right in double precision like the original (white comes out as 254)
    (r * r * 0.299 + g * g * 0.587 + b * b * 0.114).sqrt().trunc() as i32
}

/// Original: `IsLightColor` (threshold 130).
pub fn is_light_color(c: &Rgba) -> bool {
    perceived_brightness(c) > 130
}

/// The opposite of [`is_light_color`].
pub fn is_dark_color(c: &Rgba) -> bool {
    !is_light_color(c)
}

/// Original: `VisibleColor` — the text colour that reads on `color`: `dark` on light colours, `light` on dark ones.
pub fn visible_color(color: &Rgba, light: &Rgba, dark: &Rgba) -> Rgba {
    // Light backgrounds get the dark text colour
    if is_light_color(color) { *dark } else { *light }
}

/// Original: `MathHelpers.Lerp(float, float, float)`; the arithmetic is single precision.
pub fn lerp_float(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

/// Original: `ColorHelpers.Lerp` — channels truncated to int; the result is always opaque.
pub fn lerp_color(from: &Rgba, to: &Rgba, amount: f64) -> Rgba {
    let amount = amount as f32;
    // Truncate toward zero; the cast saturates, so a wild amount cannot wrap a channel
    let channel = |a: u8, b: u8| lerp_float(f32::from(a), f32::from(b), amount).trunc() as u8;
    Rgba {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
        a: 255,
    }
}

/// Lerp toward white.
pub fn lighter_color(color: &Rgba, amount: f64) -> Rgba {
    lerp_color(color, &WHITE, amount)
}

/// Lerp toward black.
pub fn darker_color(color: &Rgba, amount: f64) -> Rgba {
    lerp_color(color, &BLACK, amount)
}

/// Original: `ColorDifference` — Manhattan distance over RGB (alpha ignored).
pub fn color_difference(a: &Rgba, b: &Rgba) -> i32 {
    (i32::from(a.r) - i32::from(b.r)).abs()
        + (i32::from(a.g) - i32::from(b.g)).abs()
        + (i32::from(a.b) - i32::from(b.b)).abs()
}

/// True when the colours are within `threshold` of each other (inclusive).
pub fn colors_are_close(a: &Rgba, b: &Rgba, threshold: i32) -> bool {
    color_difference(a, b) <= threshold
}

/// Original: `RandomColor` draws each channel from `Next(255)`, i.e. 0..=254. `next(max)` returns an int in
/// `[0, max)`.
pub fn random_color(next: &mut dyn FnMut(u32) -> u32) -> Rgba {
    // Saturate so a misbehaving source cannot wrap a channel
    let mut channel = || u8::try_from(next(255)).unwrap_or(u8::MAX);
    Rgba {
        r: channel(),
        g: channel(),
        b: channel(),
        a: 255,
    }
}

/// Original: `DeterministicStringToColor` used `string.GetHashCode()`, which .NET randomizes per process, so the
/// original is not actually deterministic. The port uses FNV-1a over UTF-16 units so the same text always gives the
/// same colour (a documented deviation).
pub fn deterministic_string_to_color(text: &str) -> Rgba {
    // FNV-1a offset basis, then xor each unit and multiply by the FNV prime (32-bit wraparound)
    let mut hash: u32 = 0x811c_9dc5;
    // One UTF-16 unit at a time
    for unit in text.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    // The low three bytes become R, G, B
    Rgba {
        r: ((hash >> 16) & 0xff) as u8,
        g: ((hash >> 8) & 0xff) as u8,
        b: (hash & 0xff) as u8,
        a: 255,
    }
}

/// Original: `ColorHelpers.StandardColors` — the 32 swatches of the colour picker's palette (2 rows of 16).
pub const STANDARD_COLORS: [Rgba; 32] = {
    const fn c(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }
    [
        c(0, 0, 0),
        c(64, 64, 64),
        c(255, 0, 0),
        c(255, 106, 0),
        c(255, 216, 0),
        c(182, 255, 0),
        c(76, 255, 0),
        c(0, 255, 33),
        c(0, 255, 144),
        c(0, 255, 255),
        c(0, 148, 255),
        c(0, 38, 255),
        c(72, 0, 255),
        c(178, 0, 255),
        c(255, 0, 220),
        c(255, 0, 110),
        c(255, 255, 255),
        c(128, 128, 128),
        c(127, 0, 0),
        c(127, 51, 0),
        c(127, 106, 0),
        c(91, 127, 0),
        c(38, 127, 0),
        c(0, 127, 14),
        c(0, 127, 70),
        c(0, 127, 127),
        c(0, 74, 127),
        c(0, 19, 127),
        c(33, 0, 127),
        c(87, 0, 127),
        c(127, 0, 110),
        c(127, 0, 55),
    ]
};
