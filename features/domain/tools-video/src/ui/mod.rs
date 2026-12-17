//! The egui windows of the video tools (S-TOOL-14..19): one module per window, each with its own view data, `render_*`
//! functions (every branch one call, convention §8) and shell content. The OS (pickers, reveal) is the [`host`].

pub mod converter;
pub mod feed;
pub mod gif_maker;
pub mod gif_trimmer;
pub mod host;
pub mod parts;
pub mod player;
pub mod thumbnailer;
pub mod trimmer;

use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::Theme;

/// Everything a window is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// A command a window asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoCmd {
    /// The command id.
    pub id: &'static str,
    /// Its parameters.
    pub params: serde_json::Value,
}

impl VideoCmd {
    /// A command with parameters.
    pub fn new(id: &'static str, params: serde_json::Value) -> Self {
        Self { id, params }
    }
}
