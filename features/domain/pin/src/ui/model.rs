//! What each pin screen shows: pure data built from the hub, so the drawing code only reads it.

use crate::hub::{PinEntry, PinMessage, StartupState};
use egui::Color32;
use sx_capture_math::pin::{
    PIN_SHADOW_MARGIN, PinSettings, PinSize, Placement, Rgba, is_pin_toolbar_visible, pin_image_size,
    pin_outer_inset, pin_window_opacity,
};

/// The start-up window (S-PIN-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartupView {
    /// Fluent id of the failure line; `None` shows none.
    pub error_key: Option<&'static str>,
}

/// Builds the start-up view.
pub fn build_startup_view(state: &StartupState) -> StartupView {
    StartupView {
        error_key: state.error.map(PinMessage::key),
    }
}

/// The pinned picture (S-PIN-02).
#[derive(Clone, Debug, PartialEq)]
pub struct PinnedView {
    /// The pin.
    pub id: u64,
    /// Width of the drawn picture in points.
    pub image_width: f32,
    /// Height of the drawn picture in points.
    pub image_height: f32,
    /// Distance from the window edge to the picture (shadow margin and border).
    pub inset: f32,
    /// Opacity of the picture, 0.1..=1.
    pub opacity: f32,
    /// Border width and colour; `None` without a border.
    pub border: Option<(f32, Color32)>,
    /// A soft shadow around the picture.
    pub shadow: bool,
    /// Behind the picture.
    pub background: Color32,
    /// The hover toolbar shows.
    pub toolbar: bool,
    /// The scale as the toolbar shows it.
    pub scale_text: String,
    /// The minimised preview shows.
    pub minimized: bool,
}

/// An egui colour from the geometry colour.
pub fn color_of(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// The geometry colour of an egui colour.
pub fn rgba_of(c: Color32) -> Rgba {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Rgba { r, g, b, a }
}

/// Builds the pinned-picture view; `pointer_inside` is whether the pointer is over the window.
pub fn build_pinned_view(entry: &PinEntry, pointer_inside: bool) -> PinnedView {
    let size: PinSize = pin_image_size(&entry.state, entry.picture.size(), &entry.settings);
    let s = &entry.settings;
    // The border draws only when the options turn it on
    let border = s.border.then(|| (s.border_size as f32, color_of(s.border_color)));
    PinnedView {
        id: entry.id,
        image_width: size.width as f32,
        image_height: size.height as f32,
        inset: pin_outer_inset(s) as f32,
        opacity: pin_window_opacity(&entry.state) as f32,
        border,
        shadow: s.shadow,
        background: color_of(s.background_color),
        toolbar: is_pin_toolbar_visible(pointer_inside, size),
        scale_text: format!("{}%", entry.state.scale),
        minimized: entry.state.minimized,
    }
}

/// The shadow margin in points.
pub const SHADOW_MARGIN: f32 = PIN_SHADOW_MARGIN as f32;

/// The options being edited (S-PIN-03); `to_settings` turns it back into clamped settings.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionsDraft {
    /// Initial scale, percent.
    pub initial_scale: f64,
    /// Scale step, percent.
    pub scale_step: f64,
    /// Initial opacity, percent.
    pub initial_opacity: f64,
    /// Opacity step, percent.
    pub opacity_step: f64,
    /// High quality scaling.
    pub high_quality_scale: bool,
    /// Placement index in [`Placement::ALL`].
    pub placement: Option<usize>,
    /// Distance from the screen edge.
    pub placement_offset: f64,
    /// Zoom around the centre.
    pub keep_center_location: bool,
    /// Always on top.
    pub top_most: bool,
    /// Shadow.
    pub shadow: bool,
    /// Border.
    pub border: bool,
    /// Border width.
    pub border_size: f64,
    /// Border colour.
    pub border_color: Color32,
    /// Background colour.
    pub background_color: Color32,
    /// Minimised width.
    pub minimize_width: f64,
    /// Minimised height.
    pub minimize_height: f64,
}

impl OptionsDraft {
    /// The draft of the current settings.
    pub fn from_settings(s: &PinSettings) -> Self {
        Self {
            initial_scale: s.initial_scale as f64,
            scale_step: s.scale_step as f64,
            initial_opacity: s.initial_opacity as f64,
            opacity_step: s.opacity_step as f64,
            high_quality_scale: s.high_quality_scale,
            placement: Placement::ALL.iter().position(|p| *p == s.placement),
            placement_offset: s.placement_offset as f64,
            keep_center_location: s.keep_center_location,
            top_most: s.top_most,
            shadow: s.shadow,
            border: s.border,
            border_size: s.border_size as f64,
            border_color: color_of(s.border_color),
            background_color: color_of(s.background_color),
            minimize_width: s.minimize_size.width as f64,
            minimize_height: s.minimize_size.height as f64,
        }
    }

    /// The settings of the draft, started from `base` so nothing the form does not edit is lost.
    pub fn to_settings(&self, base: &PinSettings) -> PinSettings {
        // Whole numbers inside the ranges the card sets
        let whole = |v: f64, lo: i64, hi: i64| (v.round() as i64).clamp(lo, hi);
        PinSettings {
            initial_scale: whole(self.initial_scale, 20, 500),
            scale_step: whole(self.scale_step, 1, 100),
            initial_opacity: whole(self.initial_opacity, 10, 100),
            opacity_step: whole(self.opacity_step, 1, 90),
            high_quality_scale: self.high_quality_scale,
            placement: self
                .placement
                .and_then(|i| Placement::ALL.get(i).copied())
                .unwrap_or(base.placement),
            placement_offset: whole(self.placement_offset, 0, 300),
            keep_center_location: self.keep_center_location,
            top_most: self.top_most,
            shadow: self.shadow,
            border: self.border,
            border_size: whole(self.border_size, 1, 30),
            border_color: rgba_of(self.border_color),
            background_color: rgba_of(self.background_color),
            minimize_size: PinSize {
                width: whole(self.minimize_width, 10, 10_000),
                height: whole(self.minimize_height, 10, 10_000),
            },
        }
    }

    /// The border colour only matters with a border.
    pub fn is_border_color_enabled(&self) -> bool {
        self.border
    }
}
