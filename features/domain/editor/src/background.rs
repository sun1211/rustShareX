//! The Background panel of the editor (S-ED-01, F-BEA-01, FS-14-09): which control writes which option, the fill
//! controls of each type, the host-read sources and the beautified export.
//!
//! Original: `ImageEditorForm` background panel and `ImageBeautifier` (`Beautifier` pipeline). Ported from:
//! `$TS packages/ui-dom/src/editor/background-panel.tsx` and `background-compose.ts`; the drawing is `libs/beautify`.
use sx_beautify::{
    BackgroundSources, EditorBackgroundFields, GRADIENT_PRESETS, OUTPUT_RATIOS, WallpaperLayout,
    beautify_image, beautify_options_from_editor,
};
use sx_editor_core::{BackgroundPatch, EditorCore};
use sx_raster::RgbaImage;

/// What the panel reads from the host: the wallpaper and a background picture.
pub trait BackgroundHost {
    /// True when the host can read the wallpaper (so the type picker lists it).
    fn offers_wallpaper(&self) -> bool;
    /// Reads the wallpaper and its layout; `None` when it cannot be located.
    fn read_wallpaper(&self) -> Option<(RgbaImage, WallpaperLayout)>;
    /// Asks for a background picture; `None` when cancelled.
    fn pick_image(&self) -> Option<(String, RgbaImage)>;
}

/// One control of the panel.
#[derive(Clone, Debug, PartialEq)]
pub enum BackgroundControl {
    /// Margin slider.
    Margin(f64),
    /// Padding slider.
    Padding(f64),
    /// Smart padding check box.
    SmartPadding(bool),
    /// Rounded corner slider.
    RoundedCorner(f64),
    /// Shadow slider.
    ShadowRadius(f64),
    /// Background type by name.
    Type(String),
    /// First gradient colour (`#AARRGGBB`).
    Gradient1(String),
    /// Second gradient colour (`#AARRGGBB`).
    Gradient2(String),
    /// A gradient preset by position in the 60-entry table.
    Preset(usize),
    /// Flat colour (`#AARRGGBB`).
    Color(String),
    /// Output ratio button.
    Ratio(String),
    /// Browse for the background picture.
    Browse,
}

/// Which fill controls the type shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillControls {
    /// Two colours and the presets.
    Gradient,
    /// One colour.
    Color,
    /// A path and Browse.
    Image,
    /// No extra controls (Transparent, Wallpaper).
    None,
}

/// The fill controls of a background type name.
#[must_use]
pub fn fill_controls(kind: &str) -> FillControls {
    // One set of controls per type; Wallpaper and Transparent need none
    match kind.to_ascii_lowercase().as_str() {
        "gradient" => FillControls::Gradient,
        "color" => FillControls::Color,
        "image" => FillControls::Image,
        _ => FillControls::None,
    }
}

/// The panel's state: open or closed and the pixels the host supplied.
#[derive(Clone, Debug, Default)]
pub struct BackgroundPanel {
    open: bool,
    sources: BackgroundSources,
}

impl BackgroundPanel {
    /// Opens the panel (the frame is on).
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the panel: the frame is off and the sources are dropped with the preview.
    pub fn close(&mut self) {
        self.open = false;
        self.sources = BackgroundSources::default();
    }

    /// True while the panel is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The pixels read from the host.
    #[must_use]
    pub const fn sources(&self) -> &BackgroundSources {
        &self.sources
    }

    /// The types the picker lists; Wallpaper only when the host reads it.
    #[must_use]
    pub fn types(&self, host: &dyn BackgroundHost) -> Vec<&'static str> {
        let mut types = vec!["Gradient", "Color", "Transparent", "Image"];
        // The wallpaper is offered only when the host can read it
        if host.offers_wallpaper() {
            types.push("Wallpaper");
        }
        types
    }

    /// Applies one control to the editor options (and reads the host when the control needs pixels).
    pub fn apply(&mut self, core: &mut EditorCore, control: BackgroundControl, host: &dyn BackgroundHost) {
        let mut patch = BackgroundPatch::default();
        // Each control sets exactly its own option
        match control {
            BackgroundControl::Margin(v) => patch.margin = Some(v),
            BackgroundControl::Padding(v) => patch.padding = Some(v),
            BackgroundControl::SmartPadding(v) => patch.smart_padding = Some(v),
            BackgroundControl::RoundedCorner(v) => patch.rounded_corner = Some(v),
            BackgroundControl::ShadowRadius(v) => patch.shadow_radius = Some(v),
            BackgroundControl::Gradient1(hex) => patch.gradient_color1_hex = Some(hex),
            BackgroundControl::Gradient2(hex) => patch.gradient_color2_hex = Some(hex),
            BackgroundControl::Color(hex) => patch.color_hex = Some(hex),
            BackgroundControl::Ratio(ratio) => {
                // Only the nine buttons of the panel are ratios
                if !OUTPUT_RATIOS.contains(&ratio.as_str()) {
                    return;
                }
                patch.output_ratio = Some(ratio);
            }
            BackgroundControl::Preset(index) => {
                // A position beyond the table is ignored
                let Some(preset) = GRADIENT_PRESETS.get(index) else {
                    return;
                };
                // The presets are #RRGGBB; the options keep #AARRGGBB
                patch.gradient_color1_hex = Some(format!("#FF{}", &preset.color1[1..]));
                patch.gradient_color2_hex = Some(format!("#FF{}", &preset.color2[1..]));
            }
            BackgroundControl::Type(kind) => {
                // Choosing Wallpaper reads it once; a failed read drops the source so the frame is transparent
                if kind == "Wallpaper" {
                    self.sources.wallpaper = host.read_wallpaper();
                }
                patch.background_type = Some(kind);
            }
            BackgroundControl::Browse => {
                // A cancelled picker keeps the old picture
                let Some((path, image)) = host.pick_image() else {
                    return;
                };
                self.sources.image = Some(image);
                patch.image_path = Some(path);
            }
        }
        core.change_background(&patch);
    }
}

/// The beautified picture for the saved background options: the framed export of the Background panel.
/// A picture that cannot be framed (too large for the drawing engine) is exported as it is.
#[must_use]
pub fn beautify_composite(core: &EditorCore, picture: &RgbaImage, sources: &BackgroundSources) -> RgbaImage {
    let o = core.tool_options();
    let fields = EditorBackgroundFields {
        margin: o.background_margin,
        padding: o.background_padding,
        smart_padding: o.background_smart_padding,
        rounded_corner: o.background_rounded_corner,
        shadow_radius: o.background_shadow_radius,
        kind: o.background_type.clone(),
        gradient_color1_hex: o.background_gradient_color1_hex.clone(),
        gradient_color2_hex: o.background_gradient_color2_hex.clone(),
        color_hex: o.background_color_hex.clone(),
        image_path: o.background_image_path.clone(),
        shadow_color_hex: o.shadow_color_hex.clone(),
    };
    let options = beautify_options_from_editor(&fields, core.background_ratio());
    // The framed picture, or the plain one when the drawing fails
    beautify_image(picture, &options, sources).unwrap_or_else(|_| picture.clone())
}
