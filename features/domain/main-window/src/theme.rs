//! Theme toggle logic of the main window title bar (F-UI-10).
//!
//! Ported from: `$TS packages/ui-dom/src/main-window/title-bar.tsx` (`isDarkTheme`, `themeToggleText`,
//! `nextThemeSettings`).

use serde_json::Value;

/// The theme shown: the OS preference when following the system, else the chosen theme (unset = Dark).
pub fn is_dark_theme(application: Option<&Value>, system_prefers_dark: bool) -> bool {
    let options = application.and_then(|a| a.get("themeOptions"));
    // Following the system: the OS decides
    if options
        .and_then(|o| o.get("useSystemTheme"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        // The OS decides
        return system_prefers_dark;
    }
    // An unset theme is the original default, Dark
    options
        .and_then(|o| o.get("theme"))
        .and_then(Value::as_str)
        .unwrap_or("Dark")
        != "Light"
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
