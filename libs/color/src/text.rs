//! Colour text: hex, decimal, the colour picker's free-form input and the "copy" description. Original:
//! `ColorHelpers.{ColorToHex,ColorToDecimal,HexToColor,DecimalToColor,DecimalToHex,ParseColor}` and `MyColor.ToString`.

use crate::convert::ColorModel;
use crate::model::{ColorFormat, Rgba, brightness100, hue360, saturation100};

/// Two upper-case hex digits.
fn hex2(n: u8) -> String {
    format!("{n:02X}")
}

/// Original: `ColorToHex`. Upper-case digits, no `#`.
pub fn color_to_hex(c: &Rgba, format: ColorFormat) -> String {
    // The byte order follows the format; RGB drops alpha
    match format {
        ColorFormat::Rgba => hex2(c.r) + &hex2(c.g) + &hex2(c.b) + &hex2(c.a),
        ColorFormat::Argb => hex2(c.a) + &hex2(c.r) + &hex2(c.g) + &hex2(c.b),
        ColorFormat::Rgb => hex2(c.r) + &hex2(c.g) + &hex2(c.b),
    }
}

/// Original: `ColorToDecimal`. C# `int` arithmetic wraps at 32 bits (ARGB with alpha >= 128 is negative), and so
/// does the cast from `u32`.
pub fn color_to_decimal(c: &Rgba, format: ColorFormat) -> i32 {
    let (r, g, b, a) = (u32::from(c.r), u32::from(c.g), u32::from(c.b), u32::from(c.a));
    // Pack the channels in the order of the format, then reinterpret as the signed int the original returns
    let packed = match format {
        ColorFormat::Rgba => (r << 24) | (g << 16) | (b << 8) | a,
        ColorFormat::Argb => (a << 24) | (r << 16) | (g << 8) | b,
        ColorFormat::Rgb => (r << 16) | (g << 8) | b,
    };
    packed as i32
}

/// Original: `HexToColor`. `None` where the original returns `Color.Empty` (wrong length or bad digits); an optional
/// `#` or `0x` prefix is accepted.
pub fn hex_to_color(hex: &str, format: ColorFormat) -> Option<Rgba> {
    // Empty text → no colour
    if hex.is_empty() {
        return None;
    }
    // 1. Drop an optional "#" or "0x" prefix
    let text = if let Some(rest) = hex.strip_prefix('#') {
        rest
    } else if hex.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("0x")) {
        &hex[2..]
    } else {
        hex
    };
    // 2. The digit count must match the format: 8 for RGBA/ARGB, 6 for RGB
    let wanted = if format == ColorFormat::Rgb { 6 } else { 8 };
    if text.chars().count() != wanted {
        return None;
    }
    // Only hex digits (the original would throw on others); this also makes every character one byte
    if !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    // 3. Read two digits per channel in the order of the format
    let byte = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).ok();
    // Channel order depends on the format
    match format {
        ColorFormat::Rgb => Some(Rgba {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: 255,
        }),
        ColorFormat::Rgba => Some(Rgba {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: byte(6)?,
        }),
        ColorFormat::Argb => Some(Rgba {
            a: byte(0)?,
            r: byte(2)?,
            g: byte(4)?,
            b: byte(6)?,
        }),
    }
}

/// Original: `DecimalToColor`. `dec` is a signed 32-bit int.
pub fn decimal_to_color(dec: i32, format: ColorFormat) -> Rgba {
    // Reinterpret as unsigned so shifts are logical; each channel is one byte of the value
    let v = dec as u32;
    let byte = |shift: u32| ((v >> shift) & 0xff) as u8;
    // Channel order depends on the format
    match format {
        ColorFormat::Rgba => Rgba {
            r: byte(24),
            g: byte(16),
            b: byte(8),
            a: byte(0),
        },
        ColorFormat::Argb => Rgba {
            a: byte(24),
            r: byte(16),
            g: byte(8),
            b: byte(0),
        },
        ColorFormat::Rgb => Rgba {
            r: byte(16),
            g: byte(8),
            b: byte(0),
            a: 255,
        },
    }
}

/// Original: `DecimalToHex` (`ToString("X6")`): at least six upper-case digits, negative values as 32-bit two's
/// complement.
pub fn decimal_to_hex(dec: i32) -> String {
    format!("{:06X}", dec as u32)
}

/// JavaScript's `\s`: Unicode white space plus U+FEFF.
fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// `[1]?[0-9]?[0-9]|2[0-4][0-9]|25[0-5]` as a whole token: 1–2 digits, or 3 digits in 100..=255.
fn is_byte_text(token: &str) -> bool {
    // Only ASCII digits, at least one
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    // The digit count decides the range check
    match token.len() {
        // One or two digits are always in range (a leading zero is allowed)
        1 | 2 => true,
        // Three digits must start with 1 or 2 and stay within 255 (no leading zero)
        3 => token.starts_with(['1', '2']) && token.parse::<u16>().is_ok_and(|n| n <= 255),
        _ => false,
    }
}

/// The six hex digits of `#RRGGBB`, `0xRRGGBB` or `RRGGBB`.
fn six_hex_digits(text: &str) -> Option<&str> {
    // Try the text as is, without "#", and without "0x"
    let candidates = [
        Some(text),
        text.strip_prefix('#'),
        text.get(..2)
            .filter(|p| p.eq_ignore_ascii_case("0x"))
            .map(|_| &text[2..]),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Original: `ParseColor`. Accepts `#RRGGBB`, `0xRRGGBB`, `RRGGBB`, `r, g, b`, `r g b` and `rgb(r,g,b)`; text longer
/// than 20 characters is rejected before any matching.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let trimmed = text.trim_matches(is_space);
    // The length cap (in UTF-16 units, as the original counts) bounds the work on pasted text
    if trimmed.is_empty() || trimmed.encode_utf16().count() > 20 {
        return None;
    }
    // 1. Hex form: three byte pairs
    if let Some(digits) = six_hex_digits(trimmed) {
        return hex_to_color(digits, ColorFormat::Rgb);
    }
    // 2. Decimal form: three 0-255 numbers separated by spaces or commas, optionally inside rgb(...); the closing
    // bracket is optional on its own, as in the original pattern
    let body = trimmed.strip_prefix("rgb(").unwrap_or(trimmed);
    let body = body.strip_suffix(')').unwrap_or(body);
    let is_separator = |c: char| c == ',' || is_space(c);
    // A separator at either edge (inside the brackets) does not match the pattern
    if body.starts_with(is_separator) || body.ends_with(is_separator) {
        return None;
    }
    // Exactly three numbers; runs of separators count as one
    let tokens: Vec<&str> = body.split(is_separator).filter(|t| !t.is_empty()).collect();
    // Any other count or an out-of-range number is not a colour
    if tokens.len() != 3 || !tokens.iter().all(|t| is_byte_text(t)) {
        // Reject
        return None;
    }
    // Every token is 1–3 ASCII digits ≤ 255 here, so parsing cannot fail
    let value = |i: usize| tokens[i].parse::<u8>().ok();
    Some(Rgba {
        r: value(0)?,
        g: value(1)?,
        b: value(2)?,
        a: 255,
    })
}

/// `(Math.round(n * 10) / 10).toFixed(1)`: one decimal, halves rounded up.
fn one_decimal(n: f64) -> String {
    // JavaScript's Math.round is floor(x + 0.5)
    let rounded = (n * 10.0 + 0.5).floor() / 10.0;
    format!("{rounded:.1}")
}

/// Original: `MyColor.ToString` — the multi-line text of the colour picker's "copy" button.
pub fn describe_color_model(m: &ColorModel) -> String {
    [
        format!(
            "RGBA (Red, Green, Blue, Alpha) = {}, {}, {}, {}",
            m.rgba.r, m.rgba.g, m.rgba.b, m.rgba.a
        ),
        format!(
            "HSB (Hue, Saturation, Brightness) = {}°, {}%, {}%",
            one_decimal(hue360(&m.hsb)),
            one_decimal(saturation100(&m.hsb)),
            one_decimal(brightness100(&m.hsb))
        ),
        format!(
            "CMYK (Cyan, Magenta, Yellow, Key) = {}%, {}%, {}%, {}%",
            one_decimal(m.cmyk.cyan * 100.0),
            one_decimal(m.cmyk.magenta * 100.0),
            one_decimal(m.cmyk.yellow * 100.0),
            one_decimal(m.cmyk.key * 100.0)
        ),
        format!(
            "Hex (RGB, RGBA, ARGB) = #{}, #{}, #{}",
            color_to_hex(&m.rgba, ColorFormat::Rgb),
            color_to_hex(&m.rgba, ColorFormat::Rgba),
            color_to_hex(&m.rgba, ColorFormat::Argb)
        ),
        format!(
            "Decimal (RGB, RGBA, ARGB) = {}, {}, {}",
            color_to_decimal(&m.rgba, ColorFormat::Rgb),
            color_to_decimal(&m.rgba, ColorFormat::Rgba),
            color_to_decimal(&m.rgba, ColorFormat::Argb)
        ),
    ]
    .join("\n")
}
