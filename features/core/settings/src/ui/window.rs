//! The settings window as the shell's window content: reads the document, draws the page, reports the changes.
//!
//! Original: `ApplicationSettingsWindow`. Ported from: `$TS` settings host in `apps/desktop/src/renderer`.

use super::editors::{FormatsEditor, IntegrationList, IntegrationRow};
use super::events::{Action, FormatAction, apply_actions};
use super::model::Support;
use super::pages::application_pages;
use super::render::{Draw, show_settings};
use super::render_editors::{ChecklistHook, EditorsView};
use super::windows::{Pick, SettingsHost};
use crate::state::{SettingsDocs, SettingsState};
use std::sync::Arc;
use sx_sharex_json::Value;
use sx_shell::panels::PagePanel;
use sx_shell::windows::{WindowContent, WindowCx};

/// The window content registered for `ViewportKind::Settings`.
pub struct SettingsWindow {
    pages: Vec<super::model::Page>,
    selected: String,
    restart_pending: bool,
    features: Box<dyn Fn(&str) -> Support>,
    platform: &'static str,
    formats: FormatsEditor,
    integrations: Option<Arc<dyn IntegrationList>>,
    rows: Vec<IntegrationRow>,
    integration_error: String,
    personal: String,
    checklist: Option<Box<dyn PagePanel>>,
    host: Option<Arc<dyn SettingsHost>>,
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
            formats: FormatsEditor::default(),
            integrations: None,
            rows: Vec::new(),
            integration_error: String::new(),
            personal: String::new(),
            checklist: None,
            host: None,
        }
    }

    /// Draws the Checklist page with `panel` (the permissions feature's checklist).
    pub fn with_checklist(mut self, panel: Box<dyn PagePanel>) -> Self {
        self.checklist = Some(panel);
        self
    }

    /// Lists and switches the OS integrations through `list`.
    #[must_use]
    pub fn with_integrations(mut self, list: Arc<dyn IntegrationList>) -> Self {
        self.integrations = Some(list);
        self
    }

    /// Picks the folders of the Browse… buttons through `host`; without one a press does nothing.
    #[must_use]
    pub fn with_host(mut self, host: Arc<dyn SettingsHost>) -> Self {
        self.host = Some(host);
        self
    }

    /// The personal folder shown on the Paths page.
    #[must_use]
    pub fn with_personal_folder(mut self, folder: &str) -> Self {
        folder.clone_into(&mut self.personal);
        self
    }

    /// Reads the integration rows again.
    fn refresh_rows(&mut self) {
        // Without a host there is nothing to list
        if let Some(list) = &self.integrations {
            self.rows = list.rows();
        }
    }

    /// Applies a clipboard formats action; the new list is a `Set` for the document.
    fn format_set(&mut self, action: &FormatAction, config: &Value) -> Option<Action> {
        // Remove and Save produce a new list; the others only change the editor
        // One editor method per action
        let value = match action {
            FormatAction::Select(row) => {
                self.formats.select(*row);
                None
            }
            FormatAction::Add => {
                self.formats.begin_add();
                None
            }
            FormatAction::Edit => {
                self.formats.begin_edit(config);
                None
            }
            FormatAction::Remove => self.formats.remove(config),
            FormatAction::Description(text) => {
                self.formats.set_description(text);
                None
            }
            FormatAction::Text(text) => {
                self.formats.set_format(text);
                None
            }
            FormatAction::Insert(variable) => {
                self.formats.insert(variable);
                None
            }
            FormatAction::Save => self.formats.save(config),
            FormatAction::Cancel => {
                self.formats.cancel();
                None
            }
        };
        value.map(|value| Action::Set {
            path: super::model::document_path("clipboardContentFormats"),
            value,
        })
    }

    /// Switches an integration and re-reads the rows; a refusal is kept for display.
    fn switch_integration(&mut self, id: &str, on: bool) {
        self.integration_error.clear();
        // Without a host the switch does nothing
        if let Some(list) = &self.integrations {
            // The OS may refuse: show why, and the rows stay as they were
            if let Err(reason) = list.set(id, on) {
                self.integration_error = reason;
            }
        }
        self.refresh_rows();
    }

    /// Asks the host for a folder; the picked one becomes the setting, a cancelled dialog changes nothing.
    fn browse(&self, path: &str) -> Option<Action> {
        let folder = self.host.as_ref()?.pick(Pick::Folder)?;
        Some(Action::Set {
            path: path.to_owned(),
            value: serde_json::Value::String(folder),
        })
    }

    /// Notes the window's own actions: a page choice, an editor use, or a setting that needs a restart; returns the
    /// settings the editors produced.
    fn absorb(&mut self, actions: &[Action], config: &Value) -> Vec<Action> {
        let mut produced = Vec::new();
        // Note every action the renderers returned
        for action in actions {
            // Navigation changes the page; a restart-only setting raises the banner
            match action {
                Action::Navigate(id) => {
                    self.selected.clone_from(id);
                    self.refresh_rows();
                }
                Action::Set { path, .. } => self.restart_pending |= self.restarts(path),
                Action::Format(format) => produced.extend(self.format_set(format, config)),
                Action::Integration { id, on } => self.switch_integration(id, *on),
                Action::Browse { path } => produced.extend(self.browse(path)),
                // The store page is opened by the host, if the window has one
                Action::OpenUrl(url) => self.host.iter().for_each(|host| host.open_url(url)),
                // A folder is opened by the host the same way
                Action::OpenPath(path) => self.host.iter().for_each(|host| host.open_path(path)),
                // Every other action is handled by the intent mapping
                Action::Run(_) | Action::RestartNow | Action::Panel(_) => {}
            }
        }
        produced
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
            editors: &EditorsView {
                personal: &self.personal,
                integrations: &self.rows,
                integration_error: &self.integration_error,
                formats: &self.formats,
                checklist: self
                    .checklist
                    .as_deref()
                    .map(|panel| ChecklistHook { panel, view: cx.view }),
            },
        };
        // Draw, then handle our own actions and send the rest on
        let actions = show_settings(ui, &draw);
        let produced = self.absorb(&actions, config);
        apply_actions(&actions, cx.intents);
        apply_actions(&produced, cx.intents);
    }
}
