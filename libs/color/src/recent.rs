//! The recent colours of the colour picker. Original: `ColorPickerWindow.AddRecentColor`,
//! `HelpersOptions.RecentColors`: newest first, no duplicates, at most 32, stored in `ApplicationConfig.RecentColors`
//! as `#RRGGBB` / `#AARRGGBB` text.

use sx_sharex_json::Value;

use crate::model::{ColorFormat, Rgba};
use crate::text::{color_to_hex, hex_to_color};

/// Original: `HelpersOptions.RecentColorsMax`.
pub const RECENT_COLORS_MAX: usize = 32;

/// The colour moves to the front (equal colours, alpha included, are removed); the list is cut to the maximum.
pub fn add_recent_color(recent: &[Rgba], color: Rgba) -> Vec<Rgba> {
    let mut list = Vec::with_capacity(recent.len() + 1);
    list.push(color);
    // Keep the older entries that are not the same colour
    list.extend(recent.iter().copied().filter(|c| *c != color));
    // Drop the oldest beyond the maximum
    list.truncate(RECENT_COLORS_MAX);
    list
}

/// Saved text of a colour: `#RRGGBB` when opaque, `#AARRGGBB` otherwise.
pub fn recent_color_to_text(color: &Rgba) -> String {
    // Opaque colours drop the alpha digits
    if color.a == 255 {
        format!("#{}", color_to_hex(color, ColorFormat::Rgb))
    } else {
        format!("#{}", color_to_hex(color, ColorFormat::Argb))
    }
}

/// Reads saved colours, skipping entries this build cannot read (a newer ShareX may store other shapes).
pub fn recent_colors_from_settings(stored: &[Value]) -> Vec<Rgba> {
    let mut colors = Vec::new();
    // One pass over the stored entries, in order
    for item in stored {
        // Only text entries are colours
        let Some(text) = item.as_str() else { continue };
        // One leading "#" is optional; 8 digits are ARGB, 6 are RGB, anything else is unreadable
        let text = text.strip_prefix('#').unwrap_or(text);
        // The digit count picks the format
        let color = match text.chars().count() {
            8 => hex_to_color(text, ColorFormat::Argb),
            6 => hex_to_color(text, ColorFormat::Rgb),
            _ => None,
        };
        // Unreadable text is skipped
        if let Some(color) = color {
            colors.push(color);
        }
    }
    colors.truncate(RECENT_COLORS_MAX);
    colors
}
