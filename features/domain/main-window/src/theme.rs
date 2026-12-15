//! Theme toggle logic of the main window title bar (F-UI-10).
//!
//! Ported from: `$TS packages/ui-dom/src/main-window/title-bar.tsx` (`isDarkTheme`, `themeToggleText`,
//! `nextThemeSettings`).

use serde_json::Value;

/// The theme shown: the OS preference when following the system, else the chosen theme (unset = Dark).
pub fn is_dark_theme(application: Option<&Value>, system_prefers_dark: bool) -> bool {
    let options = application.and_then(|a| member(a, "ThemeOptions"));
    // Following the system: the OS decides
    if options
        .and_then(|o| member(o, "UseSystemTheme"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        // The OS decides
        return system_prefers_dark;
    }
    // An unset theme is the original default, Dark
    options
        .and_then(|o| member(o, "Theme"))
        .and_then(Value::as_str)
        .unwrap_or("Dark")
        != "Light"
}

/// The accent colour the theme options choose: `AccentColorHex` as `#RRGGBB` or `RRGGBB`. Absent or not a colour gives `None`
/// (the default accent). `UseSystemAccentColor` takes the OS accent only where the OS gives one; none is read here, so the
/// chosen colour stays (`$TS` `resolveThemeSettings`: "undefined when the OS gives none").
pub fn accent_rgb_of(application: Option<&Value>) -> Option<[u8; 3]> {
    let hex = application
        .and_then(|a| member(a, "ThemeOptions"))
        .and_then(|o| member(o, "AccentColorHex"))
        .and_then(Value::as_str)?;
    let digits = hex.trim().trim_start_matches('#');
    // Exactly six hex digits, as `parseHex` of the accent rules accepts
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    // The three channels of the 24-bit value
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// A member in either casing: the stored document spells it `ThemeOptions`, the ported tests `themeOptions`.
fn member<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    // The key as given, then with a lower-case first letter
    value.get(key).or_else(|| {
        let mut chars = key.chars();
        let first = chars.next()?.to_lowercase().collect::<String>();
        value.get(format!("{first}{}", chars.as_str()))
    })
}

/// The name of the theme shown now (tooltip and accessible name of the toggle).
pub fn theme_toggle_text(dark: bool) -> &'static str {
    // The name matches the theme shown now
    if dark { "Dark" } else { "Light" }
}

/// The settings a toggle click writes in order: follow-system off, then the other theme.
pub fn next_theme_settings(dark: bool) -> Vec<(&'static str, Value)> {
    vec![
        ("themeOptions.useSystemTheme", Value::Bool(false)),
        (
            "themeOptions.theme",
            Value::String(if dark { "Light" } else { "Dark" }.to_owned()),
        ),
    ]
}
