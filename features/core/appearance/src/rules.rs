//! Pure appearance rules: theme resolution, accent derivation, language matching.
//! Ported from: `$TS packages/tokens/src/accent.ts` (reproduced exactly), `packages/ui-dom/src/theme/theme.tsx`
//! (`resolveTheme`, `osFromPlatform`), `apps/desktop/src/renderer/theme.ts` (language direction).

use serde::{Deserialize, Serialize};

/// Original: `ApplicationThemeOptions` default accent.
pub const DEFAULT_ACCENT: &str = "#09AAFF";
/// The design's near-black ink on a light accent.
const DARK_FOREGROUND: &str = "#12181F";
/// White ink on a dark accent.
const LIGHT_FOREGROUND: &str = "#FFFFFF";
/// Original: the dark foreground wins only when its contrast is at least this many times the light one's.
const DARK_FOREGROUND_CONTRAST_RATIO: f64 = 1.75;
/// Languages written right to left (Arabic, Hebrew, Persian).
const RTL_LANGUAGES: [&str; 3] = ["ar", "he", "fa"];

/// The resolved theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Dark.
    Dark,
    /// Light.
    Light,
}

/// What the user chose: `system` follows the OS light/dark setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    /// Follow the OS.
    #[default]
    System,
    /// Always dark.
    Dark,
    /// Always light.
    Light,
}

/// Resolves `system` against the OS preference.
pub fn resolve_theme(choice: ThemeChoice, system_prefers_dark: bool) -> Theme {
    // Light and dark are explicit; the system choice follows the OS.
    match choice {
        // An explicit choice wins.
        ThemeChoice::Dark => Theme::Dark,
        ThemeChoice::Light => Theme::Light,
        // `system` follows the OS.
        ThemeChoice::System => {
            // The OS preference decides.
            if system_prefers_dark {
                Theme::Dark
            } else {
                Theme::Light
            }
        }
    }
}

/// An sRGB colour.
pub type Rgb = [u8; 3];

/// Parses `#RRGGBB` (or `RRGGBB`); anything else is `None`.
pub fn parse_hex(hex: &str) -> Option<Rgb> {
    let trimmed = hex.trim();
    // The hash is optional.
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    // Exactly six hex digits (ASCII only, so byte slicing is safe).
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    // Split the 24-bit value into its channels.
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// `#RRGGBB`, upper case.
pub fn to_hex(rgb: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// WCAG relative luminance; the sRGB linearisation threshold is 0.03928 (as the original).
pub fn relative_luminance(rgb: Rgb) -> f64 {
    let lin = |c: u8| {
        let s = f64::from(c) / 255.0;
        // Below the threshold the curve is linear.
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// WCAG contrast ratio of two colours (order does not matter).
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The accent set of one chosen colour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Accent {
    /// The chosen colour.
    pub start: String,
    /// Each channel × 0.90, rounded.
    pub end: String,
    /// Text on the accent: dark `#12181F` or white, by the contrast rule.
    pub foreground: String,
}

/// Darkens each channel by 10 % (× 0.90, rounded).
fn darken(rgb: Rgb) -> Rgb {
    // Channels are 0–255, so the rounded product always fits a byte.
    rgb.map(|c| (f64::from(c) * 0.9).round() as u8)
}

/// Derives the accent set; an invalid colour falls back to the default accent.
pub fn derive_accent(chosen: &str) -> Accent {
    // The default is a valid constant; the black fallback only exists so no unwrap is needed.
    let default = parse_hex(DEFAULT_ACCENT).unwrap_or([0, 0, 0]);
    let start = parse_hex(chosen).unwrap_or(default);
    let end = darken(start);
    let dark = parse_hex(DARK_FOREGROUND).unwrap_or([0, 0, 0]);
    let light = parse_hex(LIGHT_FOREGROUND).unwrap_or([255, 255, 255]);
    // Minimum contrast over both gradient ends: the weaker end decides readability.
    let min_contrast = |fg: Rgb| contrast_ratio(fg, start).min(contrast_ratio(fg, end));
    // Dark text only when it is clearly (1.75x) more readable than light text.
    let use_dark = min_contrast(dark) >= DARK_FOREGROUND_CONTRAST_RATIO * min_contrast(light);
    Accent {
        start: to_hex(start),
        end: to_hex(end),
        // Dark text on a light accent, light text otherwise.
        foreground: if use_dark {
            DARK_FOREGROUND
        } else {
            LIGHT_FOREGROUND
        }
        .to_owned(),
    }
}

/// The text direction of a language tag.
pub fn direction(tag: &str) -> &'static str {
    // Only the language part decides (`ar-EG` is Arabic).
    let base = tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    // The base language decides the direction.
    if RTL_LANGUAGES.contains(&base.as_str()) {
        "rtl"
    } else {
        "ltr"
    }
}

/// The available language that matches `tag`: exact (any case), else by language part (`de-AT` → `de`).
pub fn match_language<'a>(available: &'a [String], tag: &str) -> Option<&'a str> {
    // An exact match, ignoring case, wins.
    if let Some(hit) = available.iter().find(|a| a.eq_ignore_ascii_case(tag)) {
        return Some(hit);
    }
    // Otherwise the language part alone.
    let base = tag.split(['-', '_']).next().unwrap_or("");
    available
        .iter()
        .find(|a| a.eq_ignore_ascii_case(base))
        .map(String::as_str)
}
