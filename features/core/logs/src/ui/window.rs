//! The debug log window as the shell's window content (S-SHELL-07).
//!
//! Original: `DebugForm`. Ported from: `$TS` `debug-log.tsx`: the history first, then every new line as the store
//! reports it; the buttons ask the host, and the upload asks the user first.

use super::debug_log::{DebugLogAction, DebugLogDraw, show_debug_log};
use crate::state::LogsState;
use std::sync::Arc;
use sx_kernel::i18n::I18n;
use sx_shell::host::{AppHost, os_label};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// The window content registered for `ViewportKind::DebugLog`.
pub struct DebugLogWindow {
    host: Arc<dyn AppHost>,
    /// The lines the "Loaded components" button added to what the store holds.
    extra: Vec<String>,
    /// The upload confirmation is open.
    confirming: bool,
}

/// The lines of the store and the added ones as one text.
fn join_lines(stored: &[String], extra: &[String]) -> String {
    stored
        .iter()
        .chain(extra)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

impl DebugLogWindow {
    /// The window over the application's host.
    pub fn new(host: Arc<dyn AppHost>) -> Self {
        Self {
            host,
            extra: Vec::new(),
            confirming: false,
        }
    }

    /// The line the original lists as "Loaded assemblies": the build and the system.
    fn components_line(&self, i18n: &I18n) -> String {
        let info = self.host.info();
        let args = [
            ("version", info.version.as_str().into()),
            ("commit", info.commit.as_str().into()),
            ("os", os_label(info.os).into()),
            ("arch", info.arch.as_str().into()),
        ];
        i18n.tr_args("debuglog-components", &args, None)
    }

    /// Does what an action asks for.
    fn apply(&mut self, action: DebugLogAction, text: &str, i18n: &I18n, intents: &mut Intents) {
        // One round per action
        match action {
            DebugLogAction::Components => self.extra.push(self.components_line(i18n)),
            DebugLogAction::Copy => intents.push(Intent::CopyText(text.to_owned())),
            DebugLogAction::OpenLogFile => self.host.open_log_file(),
            DebugLogAction::OpenAppFolder => self.host.open_app_folder(),
            // Original: the confirmation opens only when there is text to upload
            DebugLogAction::AskUpload => self.confirming = !text.is_empty(),
            DebugLogAction::CancelUpload => self.confirming = false,
            DebugLogAction::ConfirmUpload => {
                self.confirming = false;
                self.host.upload_log(text);
            }
        }
    }
}

impl DebugLogWindow {
    /// One frame over the lines the store holds.
    pub fn frame(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        i18n: &I18n,
        stored: &[String],
        intents: &mut Intents,
    ) {
        let text = join_lines(stored, &self.extra);
        let draw = DebugLogDraw {
            theme,
            i18n,
            text: &text,
            confirming: self.confirming,
        };
        // One round per action
        for action in show_debug_log(ui, &draw) {
            self.apply(action, &text, i18n, intents);
        }
    }
}

impl WindowContent for DebugLogWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        let stored = cx
            .view
            .get::<LogsState>()
            .map(|s| s.lines.clone())
            .unwrap_or_default();
        self.frame(ui, cx.theme, cx.i18n, &stored, cx.intents);
    }
}
