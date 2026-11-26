//! Annotation colour strings.
//!
//! Original: `SKColor.Parse` / Avalonia `Color.Parse`: `#RGB`, `#ARGB`, `#RRGGBB`, `#AARRGGBB` or a colour name. Ported from:
//! `$TS .../editor/render/colors.ts` and `parseStoredColor` of `image-effects/legacy/values.ts`.

use sx_color::{ColorFormat, Rgba, hex_to_color, known_colors};

/// Fully transparent black: what an unreadable text draws.
pub const TRANSPARENT_BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};

/// `System.Drawing.Color.Transparent` is ARGB `0x00FFFFFF`.
const TRANSPARENT_WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 0,
};

/// A known colour name (case-insensitive) or `Transparent`.
fn named_color(text: &str) -> Option<Rgba> {
    // `Transparent` is not in the web colour table
    if text.eq_ignore_ascii_case("transparent") {
        return Some(TRANSPARENT_WHITE);
    }
    known_colors()
        .into_iter()
        .find(|k| k.name.eq_ignore_ascii_case(text))
        .map(|k| k.color)
}

/// Original: `parseStoredColor`: a name, `R, G, B` or `A, R, G, B`.
fn parse_stored_color(text: &str) -> Option<Rgba> {
    let text = text.trim();
    // A known colour name, case-insensitive
    if let Some(c) = named_color(text) {
        return Some(c);
    }
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    // Three or four parts, each 1..3 ASCII digits
    if (parts.len() != 3 && parts.len() != 4)
        || !parts
            .iter()
            .all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
    {
        // Wrong count or non-digit characters
        return None;
    }
    // Every channel must fit a byte
    let numbers: Option<Vec<u8>> = parts.iter().map(|p| p.parse::<u8>().ok()).collect();
    // Three numbers are RGB, four are ARGB
    match numbers?.as_slice() {
        // ARGB when four numbers are given
        [a, r, g, b] => Some(Rgba {
            r: *r,
            g: *g,
            b: *b,
            a: *a,
        }),
        // RGB otherwise
        [r, g, b] => Some(Rgba {
            r: *r,
            g: *g,
            b: *b,
            a: 255,
        }),
        _ => None,
    }
}

/// Parses the colour text of an annotation; an unreadable text is transparent (nothing is drawn with it).
pub fn parse_annotation_color(text: &str) -> Rgba {
    let value = text.trim();
    // Empty text draws nothing
    if value.is_empty() {
        return TRANSPARENT_BLACK;
    }
    // Hex forms start with "#"
    if let Some(digits) = value.strip_prefix('#') {
        // Only hex digits are valid in any form
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return TRANSPARENT_BLACK;
        }
        // #RGB and #ARGB double every digit
        if digits.len() == 3 || digits.len() == 4 {
            let doubled: String = digits.chars().flat_map(|d| [d, d]).collect();
            // Three digits carry no alpha
            let format = if digits.len() == 3 {
                ColorFormat::Rgb
            } else {
                ColorFormat::Argb
            };
            // The expanded form parses like the long one
            return hex_to_color(&doubled, format).unwrap_or(TRANSPARENT_BLACK);
        }
        // #RRGGBB and #AARRGGBB
        return match digits.len() {
            6 => hex_to_color(digits, ColorFormat::Rgb).unwrap_or(TRANSPARENT_BLACK),
            8 => hex_to_color(digits, ColorFormat::Argb).unwrap_or(TRANSPARENT_BLACK),
            _ => TRANSPARENT_BLACK,
        };
    }
    // Names ("Transparent", "Red") and "R, G, B" text
    parse_stored_color(value).unwrap_or(TRANSPARENT_BLACK)
}
