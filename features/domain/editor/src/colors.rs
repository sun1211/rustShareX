//! Colour values of the editor's colour panel. Ported from `$TS packages/ui-dom/src/editor/options/color-picker.tsx`.

/// A colour with straight alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// The swatches of the panel (Original: the default swatches).
pub const PALETTE: [&str; 24] = [
    "#00000000",
    "#FFFFFF",
    "#000000",
    "#808080",
    "#C0C0C0",
    "#F23C3C",
    "#EF4444",
    "#F97316",
    "#F59E0B",
    "#FACC15",
    "#84CC16",
    "#22C55E",
    "#10B981",
    "#14B8A6",
    "#06B6D4",
    "#3B82F6",
    "#1074C1",
    "#6366F1",
    "#8B5CF6",
    "#A855F7",
    "#D946EF",
    "#EC4899",
    "#F43F5E",
    "#78350F",
];

/// Parses `#RRGGBB`, `#AARRGGBB` or `Transparent`; `None` for anything else.
#[must_use]
pub fn parse_hex(text: &str) -> Option<Rgba> {
    let value = text.trim();
    // The original's keyword for no colour
    if value.eq_ignore_ascii_case("transparent") {
        return Some(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        });
    }
    let digits = value.strip_prefix('#').unwrap_or(value);
    // Only 6 or 8 hexadecimal digits are a colour
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // Two digits at `at`
    let byte = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    // Alpha leads the eight digit form
    let offset = digits.len() - 6;
    // Six digits are opaque
    let a = if offset == 2 { byte(0)? } else { 255 };
    Some(Rgba {
        r: byte(offset)?,
        g: byte(offset + 2)?,
        b: byte(offset + 4)?,
        a,
    })
}

/// `#RRGGBB` for opaque colours, `#AARRGGBB` otherwise (the form the settings store).
#[must_use]
pub fn format_hex(color: Rgba) -> String {
    // Opaque colours drop the alpha pair
    if color.a == 255 {
        format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", color.a, color.r, color.g, color.b)
    }
}

/// CSS colour of a stored hex; an unreadable value shows transparent.
#[must_use]
pub fn css_color(hex: &str) -> String {
    // Unreadable values draw nothing
    let Some(c) = parse_hex(hex) else {
        return "transparent".to_owned();
    };
    // Alpha as a fraction with three decimals, trailing zeros trimmed
    let alpha = format!("{:.3}", f64::from(c.a) / 255.0);
    let alpha = alpha.trim_end_matches('0').trim_end_matches('.');
    format!("rgba({},{},{},{})", c.r, c.g, c.b, alpha)
}

/// The same colour with `percent` (0..=100) opacity; unreadable text is returned unchanged.
#[must_use]
pub fn with_opacity(hex: &str, percent: u8) -> String {
    // Unreadable text stays as typed
    let Some(c) = parse_hex(hex) else {
        return hex.to_owned();
    };
    // round(percent / 100 * 255)
    let a = (f64::from(percent.min(100)) / 100.0 * 255.0).round() as u8;
    format_hex(Rgba { a, ..c })
}
