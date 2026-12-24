//! The egui windows of the Studio: the pill (S-STU-01), the camera (S-STU-04), Home and the editor (S-STU-10), its preview and transport (S-STU-12). Every branch is one
//! `render_*` call (convention §8).

pub mod clips;
pub mod crop;
pub mod export_dialog;
pub mod home;
pub mod hud;
pub mod inspectors;
pub mod keys;
pub mod menus;
pub mod preview;
pub mod relink;
pub mod shell;
pub mod shortcuts_dialog;
mod speech_dialog;
pub mod timeline;
pub mod transport;
pub mod webcam_preview;

use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::Theme;

/// Everything the window is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// A command the window asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct StudioCmd {
    /// The command id.
    pub id: &'static str,
    /// Its parameters.
    pub params: serde_json::Value,
}

impl StudioCmd {
    /// A command with parameters.
    pub fn new(id: &'static str, params: serde_json::Value) -> Self {
        Self { id, params }
    }
}
