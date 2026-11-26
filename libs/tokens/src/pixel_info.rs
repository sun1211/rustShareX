//! Colour and position tokens for region-info text and colour-picker formats. Original:
//! `CodeMenuEntryPixelInfo.Parse`.

use crate::color_names::get_color_name;

/// An 8-bit RGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelColor {
    /// Red 0..=255.
    pub r: u8,
    /// Green 0..=255.
    pub g: u8,
    /// Blue 0..=255.
    pub b: u8,
}

/// A screen position (may be negative on multi-monitor layouts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelPosition {
    /// `$x`.
    pub x: i32,
    /// `$y`.
    pub y: i32,
}

/// Two upper-case hex digits.
fn hex2(n: u8) -> String {
    format!("{n:02X}")
}

/// .NET `Math.Round(x, digits, AwayFromZero)` then the default `ToString` (no trailing zeros, `.` separator).
fn round_away(value: f64, digits: i32) -> String {
    // The tiny epsilon lifts values like 1.005 (stored as 1.00499…) onto the half so they round away from zero
    let factor = 10f64.powi(digits);
    let rounded = (value.abs() * factor + 1e-9).round() / factor;
    // Rust prints 100.0 as "100" and never uses an exponent; the sign of zero is dropped
    let signed = if value < 0.0 { -rounded } else { rounded };
    if signed == 0.0 {
        "0".to_string()
    } else {
        signed.to_string()
    }
}

/// CMYK in 0..1 (original: `ColorHelpers.ColorToCMYK`); black is (0, 0, 0, 1) to avoid dividing by zero.
fn to_cmyk(color: &PixelColor) -> (f64, f64, f64, f64) {
    // Black has no CMY ink (avoids 0/0 below)
    if color.r == 0 && color.g == 0 && color.b == 0 {
        return (0.0, 0.0, 0.0, 1.0);
    }
    // Ink amounts without black are the complements of the channels
    let c = 1.0 - f64::from(color.r) / 255.0;
    let m = 1.0 - f64::from(color.g) / 255.0;
    let y = 1.0 - f64::from(color.b) / 255.0;
    // K takes the common part; the rest is rescaled into the space left (1 - k is not 0 here)
    let k = c.min(m).min(y);
    ((c - k) / (1.0 - k), (m - k) / (1.0 - k), (y - k) / (1.0 - k), k)
}

/// Replace every ASCII-case-insensitive occurrence of `token` (tokens are ASCII, so byte offsets of the lower-cased
/// copy equal those of the text and untouched parts keep their case).
fn replace_ignore_case(text: &str, token: &str, value: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let needle = token.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    // Find every occurrence and copy the text between them unchanged
    while let Some(found) = lower[at..].find(&needle) {
        let start = at + found;
        out.push_str(&text[at..start]);
        out.push_str(value);
        at = start + needle.len();
    }
    out.push_str(&text[at..]);
    out
}

/// Replace every case-sensitive occurrence of `token`.
fn replace_exact(text: &str, token: &str, value: &str) -> String {
    text.replace(token, value)
}

/// Original: `StringExtensions.ForEachBetween` — every `front…back` span (the whole span and its inner text),
/// scanning left to right.
fn for_each_between(text: &str, front: &str, back: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    // Scan left to right for opening markers
    while from < text.len() {
        // The next opening marker; none left → done
        let Some(open) = text[from..].find(front).map(|i| from + i) else {
            break;
        };
        // Its closing marker; an unclosed opener ends the scan
        let Some(close) = text[open + front.len()..]
            .find(back)
            .map(|i| open + front.len() + i)
        else {
            break;
        };
        let whole = &text[open..close + back.len()];
        found.push((
            whole.to_string(),
            whole[front.len()..whole.len() - back.len()].to_string(),
        ));
        // Continue right after the opener so overlapping spans are still seen
        from = open + front.len();
    }
    found
}

/// JavaScript `parseInt(text, 10) || 0`: optional sign and leading digits, anything else (or nothing) is 0.
fn parse_int_or_zero(text: &str) -> i64 {
    let trimmed = text.trim_start();
    // One optional sign decides the sign and what remains
    let (negative, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    // Take the leading run of ASCII digits and saturate on overflow (the caller clamps to 0..=15 anyway)
    let value = digits
        .chars()
        .take_while(char::is_ascii_digit)
        .fold(0i64, |acc, d| {
            acc.saturating_mul(10).saturating_add(i64::from(d as u8 - b'0'))
        });
    // Apply the sign
    if negative { -value } else { value }
}

/// Expand the colour and position tokens of `template`.
///
/// `new_line` is what `$n` becomes. Replacement order follows the original exactly (the case-sensitive `HEX` family
/// runs before the case-insensitive `hex` family, `$y100` before `$y`, `$name` before `$n`).
pub fn format_pixel_info(
    template: &str,
    color: &PixelColor,
    position: &PixelPosition,
    new_line: &str,
) -> String {
    // 1. Precompute the derived values every token needs
    let (r, g, b) = (color.r, color.g, color.b);
    let (c, m, y, k) = to_cmyk(color);
    let hex_upper = format!("{}{}{}", hex2(r), hex2(g), hex2(b));
    // 2. Replace tokens in the original's order
    let mut out = template.to_string();
    out = replace_ignore_case(&out, "$r255", &r.to_string());
    out = replace_ignore_case(&out, "$g255", &g.to_string());
    out = replace_ignore_case(&out, "$b255", &b.to_string());
    out = replace_exact(&out, "$rHEX", &hex2(r));
    out = replace_exact(&out, "$gHEX", &hex2(g));
    out = replace_exact(&out, "$bHEX", &hex2(b));
    out = replace_ignore_case(&out, "$rhex", &hex2(r).to_lowercase());
    out = replace_ignore_case(&out, "$ghex", &hex2(g).to_lowercase());
    out = replace_ignore_case(&out, "$bhex", &hex2(b).to_lowercase());
    out = replace_exact(&out, "$HEX", &hex_upper);
    out = replace_ignore_case(&out, "$hex", &hex_upper.to_lowercase());
    out = replace_ignore_case(&out, "$c100", &round_away(c * 100.0, 2));
    out = replace_ignore_case(&out, "$m100", &round_away(m * 100.0, 2));
    out = replace_ignore_case(&out, "$y100", &round_away(y * 100.0, 2));
    out = replace_ignore_case(&out, "$k100", &round_away(k * 100.0, 2));
    out = replace_ignore_case(&out, "$name", &get_color_name(r, g, b));
    out = replace_ignore_case(&out, "$x", &position.x.to_string());
    out = replace_ignore_case(&out, "$y", &position.y.to_string());
    out = replace_ignore_case(&out, "$n", new_line);

    // 3. `$r1{digits}`: normalised 0..1 with 0..15 decimals; the bare `$r1` uses 3
    let normalized = [("$r1", r), ("$g1", g), ("$b1", b)];
    // Replace the `{n}` forms (n decimals) before the bare forms
    for (token, channel) in normalized {
        for (whole, inner) in for_each_between(&out.clone(), &format!("{token}{{"), "}") {
            // Only the part before a comma is the digit count; garbage counts as 0, the count is clamped to 0..=15
            let first = inner.split(',').next().unwrap_or("");
            let digits = parse_int_or_zero(first).clamp(0, 15) as i32;
            out = replace_ignore_case(&out, &whole, &round_away(f64::from(channel) / 255.0, digits));
        }
    }
    // Bare `$r1/$g1/$b1` use 3 decimals
    for (token, channel) in normalized {
        out = replace_ignore_case(&out, token, &round_away(f64::from(channel) / 255.0, 3));
    }

    // 4. Legacy bare `$r/$g/$b` still work (kept for old saved formats)
    out = replace_ignore_case(&out, "$r", &r.to_string());
    out = replace_ignore_case(&out, "$g", &g.to_string());
    out = replace_ignore_case(&out, "$b", &b.to_string());
    out
}
