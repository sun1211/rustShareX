//! The settings window as the shell's window content: reads the document, draws the page, reports the changes.
//!
//! Original: `ApplicationSettingsWindow`. Ported from: `$TS` settings host in `apps/desktop/src/renderer`.

use super::events::{Action, apply_actions};
use super::model::Support;
use super::pages::application_pages;
use super::render::{Draw, show_settings};
use crate::state::{SettingsDocs, SettingsState};
use sx_sharex_json::Value;
use sx_shell::windows::{WindowContent, WindowCx};

/// The window content registered for `ViewportKind::Settings`.
pub struct SettingsWindow {
    pages: Vec<super::model::Page>,
    selected: String,
    restart_pending: bool,
    features: Box<dyn Fn(&str) -> Support>,
    platform: &'static str,
}

impl SettingsWindow {
    /// A window for a platform: `features` answers what it supports.
    pub fn new(platform: &'static str, features: Box<dyn Fn(&str) -> Support>) -> Self {
        Self {
            pages: application_pages(),
            selected: "general".to_owned(),
            restart_pending: false,
            features,
            platform,
        }
    }

    /// Notes the window's own actions: a page choice, or a setting that needs a restart.
    fn absorb(&mut self, actions: &[Action]) {
        for action in actions {
            // Navigation changes the page; a restart-only setting raises the banner
            match action {
                Action::Navigate(id) => self.selected.clone_from(id),
                Action::Set { path, .. } => self.restart_pending |= self.restarts(path),
                // Every other action is handled by the intent mapping
                Action::Run(_) | Action::RestartNow => {}
            }
        }
    }

    /// Whether the control bound to the document path needs a restart.
    fn restarts(&self, path: &str) -> bool {
        self.pages
            .iter()
            .flat_map(|p| &p.cards)
            .flat_map(|c| &c.controls)
            .any(|c| c.restart && c.path.is_some_and(|p| super::model::document_path(p) == path))
    }
}

impl WindowContent for SettingsWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The documents in the store, or a null config before they load
        let docs = cx.view.get::<SettingsDocs>();
        let empty = Value::Null;
        let config = docs.as_ref().map_or(&empty, |d| &d.application);
        let flagged = cx.view.get::<SettingsState>().is_some_and(|s| s.restart_required);
        // What one frame reads
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            pages: &self.pages,
            config,
            features: &*self.features,
            platform: self.platform,
            selected: &self.selected,
            restart_required: flagged || self.restart_pending,
        };
        // Draw, then handle our own actions and send the rest on
        let actions = show_settings(ui, &draw);
        self.absorb(&actions);
        apply_actions(&actions, cx.intents);
    }
}
