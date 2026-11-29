//! What the print options window shows and does (S-COM-07). Ported from `$TS print-windows.tsx` (`PrintOptionsWindow`).

use crate::device::print_button_label;
use crate::hub::PrintUiHost;
use crate::service::{PrintOptions, PrintOutcome, PrintSession, PrintWindows};
use sx_kernel::i18n::I18n;

/// What the user asked for in the window.
#[derive(Debug, Clone, PartialEq)]
pub enum OptionsAction {
    /// The margin was edited.
    Margin(f64),
    /// Auto rotate was flipped.
    Rotate(bool),
    /// Auto scale was flipped.
    Scale(bool),
    /// Allow enlarge was flipped.
    Enlarge(bool),
    /// Center was flipped.
    Center(bool),
    /// Open the preview.
    Preview,
    /// Print.
    Print,
    /// OK in settings-only mode.
    Ok,
    /// Cancel.
    Cancel,
}

/// What a frame does after applying the actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followup {
    /// The window stays.
    Stay,
    /// The window closes.
    Close,
}

/// What the window shows.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionsView {
    /// Title text.
    pub title: String,
    /// Subtitle text.
    pub subtitle: String,
    /// The settings.
    pub settings: PrintOptions,
    /// Allow enlarge and Center follow Auto scale.
    pub scale_dependents_enabled: bool,
    /// Settings-only mode shows OK instead of Print.
    pub settings_only: bool,
    /// The Preview button works only with an image.
    pub preview_enabled: bool,
    /// The Print button text.
    pub print_label: String,
    /// The last failure to show.
    pub message: Option<String>,
}

/// The state of the options window.
pub struct OptionsState {
    host: PrintUiHost,
    message: Option<String>,
}

impl OptionsState {
    /// A state over `host`.
    pub fn new(host: PrintUiHost) -> Self {
        Self { host, message: None }
    }

    /// The running session.
    pub fn session(&self) -> Option<PrintSession> {
        self.host.service.session()
    }

    /// What to draw; `None` until the session exists.
    pub fn view(&self, i18n: &I18n) -> Option<OptionsView> {
        let session = self.session()?;
        let s = session.settings;
        Some(OptionsView {
            title: i18n.tr("print-options-title"),
            subtitle: i18n.tr("print-options-subtitle"),
            scale_dependents_enabled: s.auto_scale_image,
            settings_only: session.settings_only,
            preview_enabled: !session.settings_only,
            print_label: print_button_label(s.show_print_dialog, &i18n.tr("print-print")),
            message: self.message.clone(),
            settings: s,
        })
    }

    /// Applies one action.
    pub fn apply(&mut self, action: OptionsAction) -> Followup {
        // no session means nothing to edit
        let Some(session) = self.session() else {
            return Followup::Stay; // ignore the action
        };
        let mut next = session.settings;
        // each action edits one setting or ends the session
        match action {
            OptionsAction::Margin(v) => next.margin = v,
            OptionsAction::Rotate(v) => next.auto_rotate_image = v,
            OptionsAction::Scale(v) => next.auto_scale_image = v,
            OptionsAction::Enlarge(v) => next.allow_enlarge_image = v,
            OptionsAction::Center(v) => next.center_image = v,
            OptionsAction::Preview => {
                self.host.service.open_preview();
                return Followup::Stay; // a failed preview keeps the window
            }
            OptionsAction::Print => return self.print(), // print ends the session on success
            OptionsAction::Ok | OptionsAction::Cancel => return self.close(), // Ok and Cancel close the window
        }
        // Every edit is saved at once with the full settings
        self.host.service.update(next);
        Followup::Stay
    }

    /// Prints; a printed job closes the window, a failure shows its message.
    fn print(&mut self) -> Followup {
        // the outcome decides whether the window closes
        match self.host.service.print() {
            PrintOutcome::Printed => self.close(),
            PrintOutcome::Failed(message) => {
                self.message = message;
                Followup::Stay
            }
        }
    }

    /// Ends the session and closes the window.
    pub fn close(&mut self) -> Followup {
        self.host.service.end();
        self.host.hub.close_options();
        Followup::Close
    }
}
