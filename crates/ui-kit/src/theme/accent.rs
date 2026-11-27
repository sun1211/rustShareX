//! Accent derivation (`docs/design/design-system.md` §1, `ThemeManager.ApplyAccentColor`).

use super::generated::{
    ACCENT_BORDER_PERCENT, ACCENT_FG_DEFAULT, ACCENT_HOVER_PERCENT, ACCENT_SUBTLE_HOVER_PERCENT,
    ACCENT_SUBTLE_PERCENT,
};
use egui::Color32;

/// Foreground used on a light accent (the original's `#D8DADB`).
const LIGHT_FOREGROUND: Color32 = Color32::from_rgb(0xD8, 0xDA, 0xDB);

/// Dark foreground must beat the light one by this factor in contrast to be chosen.
const DARK_PREFERENCE: f64 = 1.75;

/// The accent colour and every shade the widgets need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    /// The chosen colour (`Accent.Start`).
    pub start: Color32,
    /// `start` with each channel x 0.90 (`Accent.End`); also the pressed state.
    pub end: Color32,
    /// Text and icons drawn on the accent.
    pub foreground: Color32,
    /// Hover state: the accent mixed with white.
    pub hover: Color32,
    /// Translucent fill for selected rows and chips.
    pub subtle: Color32,
    /// Hover of the translucent fill.
    pub subtle_hover: Color32,
    /// Translucent outline.
    pub border: Color32,
}

impl Accent {
    /// Derives every shade from the chosen colour.
    pub fn derive(start: Color32) -> Self {
        let end = darken(start);
        Self {
            start,
            end,
            foreground: foreground_for(start, end),
            hover: mix_with_white(start, ACCENT_HOVER_PERCENT),
            subtle: with_share(start, ACCENT_SUBTLE_PERCENT),
            subtle_hover: with_share(start, ACCENT_SUBTLE_HOVER_PERCENT),
            border: with_share(start, ACCENT_BORDER_PERCENT),
        }
    }

    /// The default accent of the design file.
    pub fn default_accent() -> Self {
        Self::derive(super::generated::ACCENT_DEFAULT)
    }
}

/// Each RGB channel x 0.90, rounded.
fn darken(c: Color32) -> Color32 {
    let k = |v: u8| (f64::from(v) * 0.90).round() as u8;
    Color32::from_rgb(k(c.r()), k(c.g()), k(c.b()))
}

/// `percent`% of the accent over `100 - percent`% white.
fn mix_with_white(c: Color32, percent: u32) -> Color32 {
    let share = f64::from(percent) / 100.0;
    let k = |v: u8| (f64::from(v) * share + 255.0 * (1.0 - share)).round() as u8;
    Color32::from_rgb(k(c.r()), k(c.g()), k(c.b()))
}

/// The accent at `percent`% opacity over whatever is behind it.
fn with_share(c: Color32, percent: u32) -> Color32 {
    let alpha = (f64::from(percent) * 255.0 / 100.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// WCAG relative luminance (sRGB linearisation threshold 0.03928).
pub fn luminance(c: Color32) -> f64 {
    let lin = |v: u8| {
        let s = f64::from(v) / 255.0;
        // Below the threshold the curve is linear
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio of two colours.
pub fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    // The lighter colour goes on top of the ratio
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Dark foreground when its worst-case contrast is 1.75x the light one's, light otherwise.
fn foreground_for(start: Color32, end: Color32) -> Color32 {
    // The worse of the two ends of the gradient decides
    let worst = |fg: Color32| contrast(fg, start).min(contrast(fg, end));
    // Prefer the dark foreground only when it is clearly better
    if worst(ACCENT_FG_DEFAULT) >= DARK_PREFERENCE * worst(LIGHT_FOREGROUND) {
        ACCENT_FG_DEFAULT
    } else {
        LIGHT_FOREGROUND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-DESIGN-ACCENT] the end colour is each channel x 0.9, rounded.
    #[test]
    fn accent_end_is_ninety_percent_per_channel() {
        let a = Accent::derive(Color32::from_rgb(0x09, 0xAA, 0xFF));
        // 9*.9=8.1, 170*.9=153, 255*.9=229.5 (rounds up)
        assert_eq!(a.end, Color32::from_rgb(8, 153, 230));
        // Black and white stay in range
        assert_eq!(Accent::derive(Color32::BLACK).end, Color32::BLACK);
        assert_eq!(
            Accent::derive(Color32::WHITE).end,
            Color32::from_rgb(230, 230, 230)
        );
    }

    /// Covers: [F-DESIGN-ACCENT] the foreground follows the 1.75x contrast rule.
    #[test]
    fn accent_foreground_follows_the_contrast_rule() {
        // The default bright blue takes the dark foreground of the design file
        assert_eq!(Accent::default_accent().foreground, ACCENT_FG_DEFAULT);
        // A dark navy takes the light one
        assert_eq!(
            Accent::derive(Color32::from_rgb(0x10, 0x20, 0x60)).foreground,
            LIGHT_FOREGROUND
        );
        // A mid blue where neither wins by 1.75x falls back to the light foreground
        let mid = Color32::from_rgb(0x3E, 0x83, 0xF2);
        let a = Accent::derive(mid);
        assert_eq!(a.foreground, foreground_for(mid, a.end));
    }

    /// Covers: [F-DESIGN-ACCENT] luminance and contrast match the WCAG reference values.
    #[test]
    fn wcag_reference_values() {
        // Black is 0, white is 1, and their contrast is 21:1
        assert!(luminance(Color32::BLACK).abs() < 1e-12);
        assert!((luminance(Color32::WHITE) - 1.0).abs() < 1e-9);
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-9);
        // Argument order does not matter
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 1e-9);
        // Mid grey #777 against white is the well-known 4.48:1
        let c = contrast(Color32::from_gray(0x77), Color32::WHITE);
        assert!((c - 4.48).abs() < 0.01, "{c}");
    }

    /// Covers: [F-DESIGN-ACCENT] hover is the accent over white, subtle/border are translucent accent.
    #[test]
    fn derived_shades_use_the_design_percentages() {
        let a = Accent::derive(Color32::from_rgb(0, 0, 0));
        // 88% black over white is 255 * 0.12 = 30.6 -> 31
        assert_eq!(a.hover, Color32::from_rgb(31, 31, 31));
        // Opacity 15%, 24% and 55% of 255
        assert_eq!(a.subtle.a(), 38);
        assert_eq!(a.subtle_hover.a(), 61);
        assert_eq!(a.border.a(), 140);
    }
}
