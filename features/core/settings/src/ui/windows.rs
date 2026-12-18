//! The backup dialog, the import wizard and the import report as shell window contents.
//!
//! Original: `BackupDialog`, `ImportWizard`, `ImportReportDialog`. Ported from: `$TS` settings dialogs. The dialogs are
//! open while their flow slice says so; every button becomes a command.

use super::backup::{BackupAction, BackupDraw, BackupForm, show_backup};
use super::report::{ReportAction, ReportDraw, show_report};
use super::wizard::{WizardAction, WizardDraw, WizardForm, show_wizard};
use crate::flows::{BackupFlow, BackupOp, ImportFlow};
use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};

/// The kind of file dialog a window needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Choose where to write a `.sxb` backup.
    SaveBackup,
    /// Choose a `.sxb` backup to read.
    OpenBackup,
    /// Choose a folder.
    Folder,
}

/// What the dialogs need from the operating system.
pub trait SettingsHost: Send + Sync {
    /// Shows the file dialog and returns the chosen path.
    fn pick(&self, kind: Pick) -> Option<String>;
    /// Opens a web page in the user's browser (the store pages of the Integration page).
    fn open_url(&self, url: &str);
    /// Opens a folder in the file manager (the Open… button of the personal folder).
    fn open_path(&self, path: &str);
}

/// A command request from the UI.
fn command(id: &str, params: Value) -> Intent {
    Intent::Run(Request::new(id, Origin::Ui).params(params))
}

/// Runs a command with no parameters.
fn plain(intents: &mut Intents, id: &str) {
    intents.push(command(id, json!({})));
}

/// The backup dialog (`ViewportKind::BackupDialog`).
pub struct BackupWindow {
    host: Arc<dyn SettingsHost>,
    form: BackupForm,
}

impl BackupWindow {
    /// A dialog that picks files through `host`.
    pub fn new(host: Arc<dyn SettingsHost>) -> Self {
        Self {
            host,
            form: BackupForm::default(),
        }
    }

    /// The file dialog the operation needs.
    fn pick_kind(op: BackupOp) -> Pick {
        // Export writes a file, import reads one, the others take a folder
        match op {
            BackupOp::Export => Pick::SaveBackup,
            BackupOp::Import => Pick::OpenBackup,
            BackupOp::Reset | BackupOp::PersonalFolder => Pick::Folder,
        }
    }

    /// Turns one action into commands.
    fn apply(&mut self, action: BackupAction, flow: &BackupFlow, intents: &mut Intents) {
        match action {
            BackupAction::Close => plain(intents, "settings.backup.close"),
            BackupAction::Choose => self.choose(flow.op, intents),
            BackupAction::Run => self.start(flow, intents),
            BackupAction::RestartNow => intents.push(Intent::Restart),
        }
    }

    /// Asks the host for a path and tells the flow.
    fn choose(&self, op: BackupOp, intents: &mut Intents) {
        // A cancelled dialog changes nothing
        if let Some(path) = self.host.pick(Self::pick_kind(op)) {
            intents.push(command("settings.backup.choose", json!({ "path": path })));
            // The personal folder dialog has no run button, so the pick is also the change (Original: the Browse button of the
            // personal folder path stores the folder at once)
            if op == BackupOp::PersonalFolder {
                intents.push(self.run(&path));
            }
        }
    }

    /// Runs the operation; an export first asks where to write the file.
    fn start(&self, flow: &BackupFlow, intents: &mut Intents) {
        // The other operations already hold their path
        let path = if flow.op == BackupOp::Export {
            self.host.pick(Pick::SaveBackup)
        } else {
            Some(flow.chosen.clone().unwrap_or_default())
        };
        // A cancelled save dialog runs nothing
        if let Some(path) = path {
            intents.push(self.run(&path));
        }
    }

    /// The run command with what the form holds.
    fn run(&self, path: &str) -> Intent {
        command(
            "settings.backup.run",
            json!({
                "path": path,
                "settings": self.form.settings,
                "history": self.form.history,
                "password": (!self.form.password.is_empty()).then(|| self.form.password.clone()),
                "restoreHistory": self.form.restore_history,
            }),
        )
    }
}

impl WindowContent for BackupWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The OS close button does what the Close button does
        if is_close_requested(ui) {
            plain(cx.intents, "settings.backup.close");
        }
        // Nothing to draw before the flow exists
        let Some(flow) = cx.view.get::<BackupFlow>() else {
            return;
        };
        let draw = BackupDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            flow,
        };
        // Draw, then turn the answer into commands
        if let Some(action) = show_backup(ui, &draw, &mut self.form) {
            self.apply(action, flow, cx.intents);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(view.get::<BackupFlow>().is_some_and(|f| f.open))
    }
}

/// The import wizard (`ViewportKind::ImportWizard`).
pub struct ImportWizardWindow {
    host: Arc<dyn SettingsHost>,
    form: WizardForm,
    /// Set while the wizard is closed so the next opening starts from the first step.
    fresh: std::cell::Cell<bool>,
}

impl ImportWizardWindow {
    /// A wizard that picks folders through `host`.
    pub fn new(host: Arc<dyn SettingsHost>) -> Self {
        Self {
            host,
            form: WizardForm::default(),
            fresh: std::cell::Cell::new(true),
        }
    }

    /// Turns one action into commands.
    fn apply(&mut self, action: WizardAction, intents: &mut Intents) {
        self.form.apply(&action);
        // Each answer from the dialog maps to one flow step
        match action {
            WizardAction::Browse => self.browse(intents),
            WizardAction::Run { folder, items } => {
                intents.push(command(
                    "settings.wizard.run",
                    json!({ "folder": folder, "items": items }),
                ));
            }
            WizardAction::Cancel => plain(intents, "settings.wizard.close"),
            WizardAction::ImportBackup => self.import_backup(intents),
            WizardAction::Next | WizardAction::Back => {}
        }
    }

    /// Picks a folder and looks into it.
    fn browse(&mut self, intents: &mut Intents) {
        // A cancelled dialog changes nothing
        if let Some(folder) = self.host.pick(Pick::Folder) {
            self.form.selected = Some(folder.clone());
            intents.push(command("settings.wizard.inspect", json!({ "folder": folder })));
        }
    }

    /// Leaves the wizard for the backup import.
    fn import_backup(&mut self, intents: &mut Intents) {
        plain(intents, "settings.wizard.close");
        intents.push(command("settings.backup.open", json!({ "op": "import" })));
    }
}

impl WindowContent for ImportWizardWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The OS close button does what Cancel does
        if is_close_requested(ui) {
            plain(cx.intents, "settings.wizard.close");
        }
        // Nothing to draw before the flow exists
        let Some(flow) = cx.view.get::<ImportFlow>() else {
            return;
        };
        let draw = WizardDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            flow,
        };
        // A fresh opening starts from the first step
        if self.fresh.replace(false) {
            self.form = WizardForm::default();
        }
        // Draw, then turn the answer into commands
        if let Some(action) = show_wizard(ui, &draw, &mut self.form) {
            self.apply(action, cx.intents);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let open = view
            .get::<ImportFlow>()
            .is_some_and(|f| f.open && f.report.is_none());
        // Remember that the wizard was away
        if !open {
            self.fresh.set(true);
        }
        Some(open)
    }
}

/// The import report (`ViewportKind::ImportReport`).
pub struct ImportReportWindow;

impl WindowContent for ImportReportWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The OS close button does what the Close button does
        if is_close_requested(ui) {
            plain(cx.intents, "settings.wizard.close");
        }
        // Nothing to draw before a report exists
        let Some(flow) = cx.view.get::<ImportFlow>() else {
            return;
        };
        // Without a report there is nothing to show
        let Some(report) = flow.report.as_ref() else {
            // Leave the window empty
            return;
        };
        let draw = ReportDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            report,
        };
        // Draw, then turn the answer into commands
        match show_report(ui, &draw) {
            Some(ReportAction::Copy) => cx.intents.push(Intent::CopyText(report.text())),
            Some(ReportAction::Close) => plain(cx.intents, "settings.wizard.close"),
            // Reconnecting is done from the destinations page; the report only closes
            Some(ReportAction::OpenDestination(_) | ReportAction::OpenIntegrations) => {
                plain(cx.intents, "settings.wizard.close");
            }
            None => {}
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(
            view.get::<ImportFlow>()
                .is_some_and(|f| f.open && f.report.is_some()),
        )
    }
}
