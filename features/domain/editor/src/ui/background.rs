//! The Background panel as plain data (S-ED-01, F-BEA-01): what each control shows, decided before drawing.
//! `background_render` turns a [`BackgroundView`] into widgets (convention §8).

use super::bars::ChromeUi;
use crate::background::{FillControls, fill_controls};
use crate::state::EditorState;
use sx_beautify::{GRADIENT_PRESETS, OUTPUT_RATIOS};

/// One gradient preset as a swatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetView {
    /// Position in the 60-entry table.
    pub index: usize,
    /// Display name.
    pub name: &'static str,
    /// The swatch colour.
    pub rgb: [u8; 3],
}

/// The bytes of a `#RRGGBB` preset colour; an unreadable one is black.
fn rgb_of(hex: &str) -> [u8; 3] {
    let digits = hex.trim_start_matches('#');
    // Two hex digits per channel
    let channel = |at: usize| {
        digits
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .unwrap_or(0)
    };
    [channel(0), channel(2), channel(4)]
}

/// What the Background panel draws.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundView {
    /// Margin in pixels.
    pub margin: f64,
    /// Padding in pixels.
    pub padding: f64,
    /// Smart padding is on.
    pub smart_padding: bool,
    /// Corner radius in pixels.
    pub rounded_corner: f64,
    /// Shadow blur in pixels.
    pub shadow_radius: f64,
    /// The chosen type name.
    pub kind: String,
    /// The types the picker lists.
    pub types: Vec<&'static str>,
    /// The fill controls the type shows.
    pub fill: FillControls,
    /// First gradient colour.
    pub gradient1: String,
    /// Second gradient colour.
    pub gradient2: String,
    /// Flat colour.
    pub color: String,
    /// The background picture's path.
    pub image_path: String,
    /// The chosen output ratio.
    pub ratio: String,
    /// The ratio buttons.
    pub ratios: Vec<&'static str>,
    /// The gradient presets.
    pub presets: Vec<PresetView>,
}

/// The panel's view; `None` while it is closed.
#[must_use]
pub fn build_background(state: &EditorState, ui: &ChromeUi) -> Option<BackgroundView> {
    // A closed panel draws nothing
    if !ui.background_open {
        return None;
    }
    let o = state.core.tool_options();
    // The wallpaper is listed only when the host can read it
    let mut types = vec!["Gradient", "Color", "Transparent", "Image"];
    // The wallpaper entry is listed only when the host can read it
    if ui.can_wallpaper {
        types.push("Wallpaper");
    }
    Some(BackgroundView {
        margin: o.background_margin,
        padding: o.background_padding,
        smart_padding: o.background_smart_padding,
        rounded_corner: o.background_rounded_corner,
        shadow_radius: o.background_shadow_radius,
        kind: o.background_type.clone(),
        types,
        fill: fill_controls(&o.background_type),
        gradient1: o.background_gradient_color1_hex.clone(),
        gradient2: o.background_gradient_color2_hex.clone(),
        color: o.background_color_hex.clone(),
        image_path: o.background_image_path.clone(),
        ratio: state.core.background_ratio().to_owned(),
        ratios: OUTPUT_RATIOS.to_vec(),
        presets: GRADIENT_PRESETS
            .iter()
            .enumerate()
            .map(|(index, p)| PresetView {
                index,
                name: p.name,
                rgb: rgb_of(p.color1),
            })
            .collect(),
    })
}
