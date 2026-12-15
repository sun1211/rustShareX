//! The dialog flows of the settings window: the backup dialogs (export, import, reset, personal folder) and the import
//! wizard (R5-13). They are commands over the existing ones that leave their outcome in a slice, so the window reads it
//! from the store and a failure turns into a message key instead of a lost toast.
//!
//! Original: none (rebuild feature). Ported from: `$TS packages/ui-dom/src/settings/application/{backup-dialogs,
//! import-wizard}.tsx` (the service calls and their outcomes).

use crate::archive;
use crate::commands::{Export, ExportParams, Import, ImportParams, Reset, ResetParams, enabled, env, failed};
use crate::install_import::{ImportInstall, ImportInstallParams, ImportReport, Inspect, InspectParams};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};

/// What the backup dialog does.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackupOp {
    /// Writes a `.sxb`.
    #[default]
    Export,
    /// Reads a `.sxb`.
    Import,
    /// Deletes the settings files.
    Reset,
    /// Stores the personal folder in `PersonalPath.cfg`.
    PersonalFolder,
}

/// The state of the backup dialog. Paths never reach the inspect view.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFlow {
    /// The dialog is on screen.
    pub open: bool,
    /// What it does.
    pub op: BackupOp,
    /// The archive chosen for an import.
    #[serde(skip)]
    pub chosen: Option<String>,
    /// The chosen archive has secrets, so the password box shows.
    pub needs_password: bool,
    /// The chosen archive has history, so the restore choice shows.
    pub has_history: bool,
    /// The action finished.
    pub done: bool,
    /// A restart is needed for the change to apply.
    pub restart: bool,
    /// Translation key of the reason the action did not finish.
    pub message_key: Option<String>,
}

/// A value of an imported document that is kept but does nothing on this machine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InertLine {
    /// The document (`ApplicationConfig`).
    pub file: String,
    /// The dotted key.
    pub key: String,
    /// `path`, `device` or `font`.
    pub kind: String,
    /// The value as stored.
    pub value: String,
}

impl InertLine {
    /// The line of the report window: `B2UploadPath (path): ShareX/%y/%mo`.
    pub fn window_line(&self) -> String {
        format!("{} ({}): {}", self.key, self.kind, self.value)
    }

    /// The line of the copied text, which names the document too (`$TS import-report-text.ts`).
    pub fn text_line(&self) -> String {
        format!("{} {}", self.file, self.window_line())
    }
}

/// What the import report shows. Names only: no secret value and no document content travels here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportView {
    /// The folder the import came from.
    pub source_folder: String,
    /// Items that were imported, as `item: what it brought`.
    pub imported: Vec<String>,
    /// Items that were left out, with the reason.
    pub skipped: Vec<(String, String)>,
    /// Values that cannot work on this machine.
    pub inert: Vec<InertLine>,
    /// Secrets that moved to the secret store.
    pub secrets_moved: Vec<String>,
    /// Secrets that have to be typed again.
    pub secrets_to_reenter: Vec<String>,
    /// Accounts whose sign-in has to be repeated.
    pub accounts_to_reconnect: Vec<String>,
    /// Integrations to switch on again.
    pub integrations_to_reapply: Vec<String>,
    /// Anything else the user should know.
    pub warnings: Vec<String>,
}

impl ReportView {
    /// The sections of the window that have content, as `(heading, lines)` in the order of the report text; the inert
    /// values are sorted by key.
    pub fn sections(&self) -> Vec<(&'static str, Vec<String>)> {
        self.sections_in(false)
    }

    /// The sections of the window (`text` false) or of the copied text (`text` true); they differ in the inert lines only.
    fn sections_in(&self, text: bool) -> Vec<(&'static str, Vec<String>)> {
        // The window sorts the inert values by key and leaves the file out; the text keeps the order and names the file
        let mut inert: Vec<&InertLine> = self.inert.iter().collect();
        // Only the window sorts
        if !text {
            inert.sort_by(|a, b| a.key.cmp(&b.key));
        }
        let inert = inert
            .into_iter()
            .map(|line| {
                // The text form names the file, the window line does not
                if text {
                    line.text_line()
                } else {
                    line.window_line()
                }
            })
            .collect();
        let skipped = self
            .skipped
            .iter()
            .map(|(item, why)| format!("{item}: {why}"))
            .collect();
        let all = [
            ("Imported", self.imported.clone()),
            ("Skipped", skipped),
            ("Inert on this machine", inert),
            ("Secrets to re-enter", self.secrets_to_reenter.clone()),
            ("Accounts to reconnect", self.accounts_to_reconnect.clone()),
            ("Integrations to re-apply", self.integrations_to_reapply.clone()),
            ("Warnings", self.warnings.clone()),
        ];
        // An empty section leaves no heading
        all.into_iter().filter(|(_, lines)| !lines.is_empty()).collect()
    }

    /// The plain-text report the user can copy. Names only; no secret value is ever in it.
    pub fn text(&self) -> String {
        let mut blocks = vec![format!("Import from {}", self.source_folder)];
        // One block per section: the heading with its count, then one line per entry
        for (heading, lines) in self.sections_in(true) {
            let items: Vec<String> = lines.iter().map(|line| format!("  - {line}")).collect();
            blocks.push(format!("{heading} ({})\n{}", lines.len(), items.join("\n")));
        }
        blocks.join("\n\n").trim().to_owned()
    }
}

/// The state of the import wizard.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFlow {
    /// The wizard is on screen.
    pub open: bool,
    /// Folders that hold an installation (found or unreadable), in order.
    #[serde(skip)]
    pub detected: Vec<String>,
    /// `found`, `nothing-found` or `unreadable` per inspected folder.
    #[serde(skip)]
    pub states: BTreeMap<String, String>,
    /// The report of the last import.
    #[serde(skip)]
    pub report: Option<ReportView>,
    /// Translation key of the reason the last import failed.
    pub error_key: Option<String>,
}

/// The translation key of a failure, the way the dialogs show it.
fn key_of(error: &CommandError, fallback: &str) -> String {
    match error {
        CommandError::Failed { key, .. } => key.clone(),
        CommandError::Disabled(_) => "settings.sandbox".to_owned(),
        CommandError::InvalidParams(_)
        | CommandError::Unknown(_)
        | CommandError::Forbidden(_)
        | CommandError::NeedsForce
        | CommandError::NoDocument
        | CommandError::Internal => fallback.to_owned(),
    }
}

/// Params of `settings.backup.open`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenParams {
    /// What the dialog does.
    pub op: BackupOp,
}

/// Opens a backup dialog with a clean outcome.
pub struct BackupOpen;

impl Command for BackupOpen {
    const ID: &'static str = "settings.backup.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.backup.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        // A fresh dialog never shows the last outcome.
        ctx.write::<BackupFlow, _>(|f| {
            *f = BackupFlow {
                open: true,
                op: p.op,
                ..BackupFlow::default()
            }
        })?;
        Ok(())
    }
}

/// Params of the commands without any.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct NoParams {}

/// Closes the backup dialog.
pub struct BackupClose;

impl Command for BackupClose {
    const ID: &'static str = "settings.backup.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.backup.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<BackupFlow, _>(|f| f.open = false)?;
        Ok(())
    }
}

/// Params of `settings.backup.choose`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ChooseParams {
    /// The archive picked for an import.
    pub path: String,
}

/// Looks into a chosen archive to know which questions to ask.
pub struct BackupChoose;

impl Command for BackupChoose {
    const ID: &'static str = "settings.backup.choose";
    type Params = ChooseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.backup.choose")
    }

    fn run(ctx: &mut Ctx, p: ChooseParams) -> Result<(), CommandError> {
        let deps = env(ctx)?;
        // An import looks into the archive; the other operations only remember the destination.
        let importing = ctx.read::<BackupFlow>()?.op == BackupOp::Import;
        // An import reads the archive, an export writes it
        let outcome = if importing {
            archive::inspect(&deps, &p.path)
        } else {
            Ok(archive::Inspected::default())
        };
        ctx.write::<BackupFlow, _>(|f| {
            f.chosen = Some(p.path.clone());
            // The questions follow what the archive holds; a bad file keeps the form open with the reason.
            match &outcome {
                Ok(found) => {
                    f.needs_password = found.needs_password;
                    f.has_history = found.has_history;
                    f.message_key = None;
                }
                Err(error) => {
                    f.needs_password = false;
                    f.has_history = false;
                    f.message_key = Some(key_of(error, "settings.import_invalid"));
                }
            }
        })?;
        Ok(())
    }
}

/// Params of `settings.backup.run`.
#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct RunParams {
    /// The file (export, import) or folder (personal folder) the user picked.
    pub path: String,
    /// Export: include the settings files.
    pub settings: bool,
    /// Export: include the history.
    pub history: bool,
    /// The password of the secrets bundle.
    pub password: Option<String>,
    /// Import: restore the history too.
    pub restore_history: bool,
}

impl Default for RunParams {
    fn default() -> Self {
        Self {
            path: String::new(),
            settings: true,
            history: false,
            password: None,
            restore_history: false,
        }
    }
}

/// What a run left behind.
struct Outcome {
    /// The action finished.
    done: bool,
    /// A restart is needed.
    restart: bool,
    /// Why it did not finish.
    message_key: Option<String>,
    /// The import still needs its password.
    needs_password: bool,
}

impl Outcome {
    /// A finished action.
    fn finished(restart: bool) -> Self {
        Self {
            done: true,
            restart,
            message_key: None,
            needs_password: false,
        }
    }

    /// An action that did not finish, with its reason.
    fn refused(key: &str) -> Self {
        Self {
            done: false,
            restart: false,
            message_key: Some(key.to_owned()),
            needs_password: false,
        }
    }
}

/// Stores the personal folder where the next start reads it.
fn store_personal_folder(ctx: &mut Ctx, path: &str) -> Result<(), CommandError> {
    let deps = env(ctx)?;
    // A build that cannot change the folder (portable, sandbox) says so.
    let Some(config) = deps.personal_config.clone() else {
        return Err(failed("settings.personal_folder_failed", "no PersonalPath.cfg"));
    };
    // An empty folder would make the next start fall back silently.
    if path.trim().is_empty() {
        return Err(CommandError::InvalidParams("path".to_owned()));
    }
    deps.fs
        .write_atomic(Path::new(&config), path.trim().as_bytes(), false)
        .map_err(|e| failed("settings.personal_folder_failed", &e.to_string()))
}

/// Runs the action of the dialog.
fn perform(ctx: &mut Ctx, op: BackupOp, p: RunParams) -> Result<Outcome, CommandError> {
    // Each operation asks for what it needs first
    match op {
        BackupOp::Export => {
            Export::run(
                ctx,
                ExportParams {
                    path: p.path,
                    settings: p.settings,
                    history: p.history,
                    password: p.password,
                },
            )?;
            Ok(Outcome::finished(false))
        }
        BackupOp::Import => {
            let out = Import::run(
                ctx,
                ImportParams {
                    path: p.path,
                    password: p.password,
                    restore_history: p.restore_history,
                },
            )?;
            // The archive wants its password first; nothing was changed.
            if out.needs_password {
                let mut asked = Outcome::refused("set-backup-needs-password");
                asked.needs_password = true;
                // The question was asked; the operation waits for the answer
                return Ok(asked);
            }
            Ok(Outcome::finished(out.restart_required))
        }
        BackupOp::Reset => {
            // The dialog asked in words, so the force check of the dispatcher is not repeated.
            let out = Reset::run(ctx, ResetParams {})?;
            Ok(Outcome::finished(out.restart_required))
        }
        BackupOp::PersonalFolder => {
            store_personal_folder(ctx, &p.path)?;
            Ok(Outcome::finished(true))
        }
    }
}

/// Runs the action of the open dialog and leaves its outcome in the slice.
pub struct BackupRun;

impl Command for BackupRun {
    const ID: &'static str = "settings.backup.run";
    type Params = RunParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.backup.run")
    }

    fn run(ctx: &mut Ctx, p: RunParams) -> Result<(), CommandError> {
        let op = ctx.read::<BackupFlow>()?.op;
        // A failure becomes the dialog's message, never an exception to the window.
        let outcome = match perform(ctx, op, p) {
            Ok(outcome) => outcome,
            Err(error) => {
                // An import falls back to the import message, an export to the export message
                let fallback = if op == BackupOp::Import {
                    "settings.import_failed"
                } else {
                    "set-backup-failed"
                };
                Outcome::refused(&key_of(&error, fallback))
            }
        };
        ctx.write::<BackupFlow, _>(|f| {
            f.done = outcome.done;
            f.restart = outcome.restart;
            f.message_key = outcome.message_key.clone();
            // A password question stays once asked.
            f.needs_password |= outcome.needs_password;
        })?;
        Ok(())
    }
}

/// Opens the import wizard and looks at the default places.
pub struct WizardOpen;

impl Command for WizardOpen {
    const ID: &'static str = "settings.wizard.open";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.wizard.open")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = env(ctx)?;
        let mut flow = ImportFlow {
            open: true,
            ..ImportFlow::default()
        };
        // 1. Every default place is looked at once, duplicates skipped.
        for folder in &deps.install_candidates {
            // A folder listed twice or the one in use is not a source.
            if flow.states.contains_key(folder) || deps.personal.as_deref() == Some(folder.as_str()) {
                continue;
            }
            let state = Inspect::run(
                ctx,
                InspectParams {
                    folder: Some(folder.clone()),
                },
            )?
            .status;
            flow.states.insert(folder.clone(), state.to_owned());
            // Only a place with something in it is offered.
            if state != "nothing-found" {
                flow.detected.push(folder.clone());
            }
        }
        ctx.write::<ImportFlow, _>(|f| *f = flow)?;
        Ok(())
    }
}

/// Closes the import wizard.
pub struct WizardClose;

impl Command for WizardClose {
    const ID: &'static str = "settings.wizard.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.wizard.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<ImportFlow, _>(|f| f.open = false)?;
        Ok(())
    }
}

/// Params of `settings.wizard.inspect`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FolderParams {
    /// The folder to look at.
    pub folder: String,
}

/// Looks at one folder and records what it holds.
pub struct WizardInspect;

impl Command for WizardInspect {
    const ID: &'static str = "settings.wizard.inspect";
    type Params = FolderParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.wizard.inspect")
    }

    fn run(ctx: &mut Ctx, p: FolderParams) -> Result<(), CommandError> {
        let state = Inspect::run(
            ctx,
            InspectParams {
                folder: Some(p.folder.clone()),
            },
        )?
        .status;
        ctx.write::<ImportFlow, _>(|f| {
            f.states.insert(p.folder.clone(), state.to_owned());
        })?;
        Ok(())
    }
}

/// The names of an import, ready for the report.
fn view_of(folder: &str, report: &ImportReport) -> ReportView {
    let mut view = ReportView {
        source_folder: folder.to_owned(),
        secrets_moved: report.secrets_moved.clone(),
        secrets_to_reenter: report.secrets_to_reenter.clone(),
        accounts_to_reconnect: report.accounts_to_reconnect.clone(),
        integrations_to_reapply: report
            .integrations_to_reapply
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        ..ReportView::default()
    };
    // 1. Items split by their status.
    for item in &report.items {
        // A skipped item keeps its reason.
        if item.status == "skipped" {
            view.skipped
                .push((item.item.clone(), item.reason.clone().unwrap_or_default()));
        } else {
            // An imported item says what it brought
            view.imported.push(format!(
                "{}: {}",
                item.item,
                item.detail.clone().unwrap_or_default()
            ));
        }
    }
    // The values that do nothing on this machine
    view.inert = report
        .inert
        .iter()
        .map(|entry| InertLine {
            file: entry.file.clone(),
            key: entry.key.clone(),
            kind: entry.kind.to_owned(),
            value: entry.value.clone(),
        })
        .collect();
    view
}

/// Params of `settings.wizard.run`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct WizardRunParams {
    /// The installation's folder.
    pub folder: String,
    /// The items to import.
    pub items: Vec<String>,
}

/// Imports the chosen items and keeps the report.
pub struct WizardRun;

impl Command for WizardRun {
    const ID: &'static str = "settings.wizard.run";
    type Params = WizardRunParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.wizard.run")
    }

    fn run(ctx: &mut Ctx, p: WizardRunParams) -> Result<(), CommandError> {
        // Sandbox mode has no files to import into.
        enabled(ctx)?;
        let folder = p.folder.clone();
        let result = ImportInstall::run(
            ctx,
            ImportInstallParams {
                folder: p.folder,
                items: p.items,
            },
        );
        // Store the result of the import in the flow
        ctx.write::<ImportFlow, _>(|f| match &result {
            Ok(report) => {
                f.report = Some(view_of(&folder, report));
                f.error_key = None;
            }
            Err(error) => {
                f.report = None;
                f.error_key = Some(key_of(error, "settings.import_failed"));
            }
        })?;
        Ok(())
    }
}

/// Registers the flow commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Register the flow state
    // Register the commands that run the flows
    // Register the handlers the dialogs call
    ins.command::<BackupOpen>()?;
    ins.command::<BackupClose>()?;
    ins.command::<BackupChoose>()?;
    ins.command::<BackupRun>()?;
    ins.command::<WizardOpen>()?;
    ins.command::<WizardClose>()?;
    ins.command::<WizardInspect>()?;
    ins.command::<WizardRun>()?;
    Ok(())
}
