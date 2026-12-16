//! Panels: content a feature draws inside a page of another window (plan R5-15).
//!
//! Original: none (WinForms embeds a `UserControl`). Ported from: `$TS` settings page `checklist` rendering the
//! `Checklist` component of the permissions UI. The settings feature may not depend on the permissions feature, so
//! the page only knows this trait; the host hands the settings window the permissions panel.

use eframe::egui::Ui;
use serde_json::Value;
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::Theme;

use crate::kinds::ViewportKind;

/// What a panel asks for, in terms the hosting window can pass on.
#[derive(Clone, Debug, PartialEq)]
pub enum PanelEvent {
    /// Run a command.
    Run {
        /// The command id.
        id: String,
        /// Its parameters.
        params: Value,
    },
    /// Open a window.
    Open(ViewportKind),
}

/// Content drawn inside a page of another window.
pub trait PagePanel {
    /// Draws the panel and returns what the user asked for.
    fn show(&self, ui: &mut Ui, theme: &Theme, i18n: &I18n, view: &ReadView) -> Vec<PanelEvent>;

    /// Draws the panel's button in the right end of the heading of the card around it (`$TS` `CardAction`: the Checklist's
    /// Refresh) and returns what the user asked for. A panel without one leaves the heading alone.
    fn action(&self, _ui: &mut Ui, _theme: &Theme, _i18n: &I18n, _view: &ReadView) -> Vec<PanelEvent> {
        Vec::new()
    }
}
