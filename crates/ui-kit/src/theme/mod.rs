//! Design tokens, light/dark palettes, accent derivation and the egui style they produce (card R5-05).
//!
//! Original: `ThemeManager` and the theme `.axaml` files. Ported from: `$TS tools/sync-design.mjs`.

pub mod accent;
#[cfg(test)]
mod generator;
#[rustfmt::skip]
pub mod generated;
mod style;

pub use accent::Accent;
pub use generated::{Palette, TEXT_TOKENS, TextToken};
pub use style::{get_text_style, text_style_name};

use egui::Color32;

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The default, dark theme.
    #[default]
    Dark,
    /// The light theme.
    Light,
}

/// The active theme: a palette plus the derived accent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Light or dark.
    pub mode: Mode,
    /// The accent and its shades.
    pub accent: Accent,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(Mode::Dark, Accent::default_accent())
    }
}

impl Theme {
    /// A theme of one mode and accent.
    pub fn new(mode: Mode, accent: Accent) -> Self {
        Self { mode, accent }
    }

    /// The same mode with a user-chosen accent colour.
    pub fn with_accent_color(mode: Mode, accent: Color32) -> Self {
        Self::new(mode, Accent::derive(accent))
    }

    /// The colour palette of the mode.
    pub fn palette(&self) -> &'static Palette {
        get_palette(self.mode)
    }

    /// Whether this is the dark theme.
    pub fn is_dark(&self) -> bool {
        self.mode == Mode::Dark
    }

    /// Installs the theme into the context: visuals, spacing, text styles. Widgets read it back with
    /// [`Theme::current`].
    pub fn apply(&self, ctx: &egui::Context) {
        // The mode wins over the OS preference, otherwise a light OS paints the dark palette's text on light fills
        ctx.set_theme(self.get_preference());
        // The text styles name weight families; make sure they exist before anything is laid out
        crate::fonts::ensure_installed(ctx);
        style::apply(ctx, self);
        // A glyph no font has (a script the bundled fonts lack) draws a box instead of aborting the frame
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(THEME_KEY), *self));
    }

    /// The egui theme preference that matches the mode.
    fn get_preference(&self) -> egui::ThemePreference {
        // One preference per mode
        match self.mode {
            Mode::Dark => egui::ThemePreference::Dark,
            Mode::Light => egui::ThemePreference::Light,
        }
    }

    /// The theme last passed to [`Theme::apply`] on this context (the default theme when none was).
    pub fn current(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp::<Self>(egui::Id::unique(THEME_KEY)))
            .unwrap_or_default()
    }
}

/// Memory key of the installed theme.
const THEME_KEY: &str = "sx-ui-kit-theme";

/// The palette of one mode.
pub fn get_palette(mode: Mode) -> &'static Palette {
    // A static per mode keeps `Theme` `Copy` and cheap
    match mode {
        Mode::Dark => &generated::DARK,
        Mode::Light => &generated::LIGHT,
    }
}

#[cfg(test)]
mod tests;
