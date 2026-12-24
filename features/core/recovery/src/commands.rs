//! The commands of the recovery feature (architect §7.1). `install` registers them all.

use crate::jobs::{self, Outcome};
use crate::rules::{self, RendererAction};
use crate::state::{RecoveryDeps, RecoveryEnv, RecoveryFile, RecoveryState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::message::message;
use sx_kernel::redact::redact;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// Translation key shown when the recovery folder could not be read or a file could not be deleted.
pub const STORAGE_ERROR: &str = "error.storage";
/// Origins of a completion command: only the job that ends.
const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Metadata of a completion command, which only jobs send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: JOB_ONLY,
        ..CommandMeta::new(label)
    }
}

/// The platform pieces and the folder; the folder commands are disabled in sandbox mode.
fn enabled(ctx: &Ctx) -> Result<(Arc<RecoveryDeps>, PathBuf), CommandError> {
    let deps = Arc::clone(&ctx.read::<RecoveryEnv>()?.0);
    // No folder means no personal folder: the commands are greyed out.
    match deps.folder.clone() {
        Some(folder) => Ok((deps, folder)),
        None => Err(CommandError::Disabled(message("recovery.disabled"))),
    }
}

/// Refuses a name that is not one file of the folder.
fn check_name(name: &str) -> Result<(), CommandError> {
    // Anything that could leave the folder is refused before any file system call.
    if rules::valid_name(name) {
        Ok(())
    } else {
        Err(CommandError::InvalidParams(
            "name must be a single file name".to_owned(),
        ))
    }
}

/// Params of `recovery.scan`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ScanParams {
    /// Look for unfinished Studio recordings too. Only right at the start, when none can be under way.
    pub sessions: bool,
}

/// Answer of `recovery.scan`.
#[derive(Serialize)]
pub struct ScanStarted {
    /// Generation of the scan that was started.
    pub generation: u64,
}

/// Lists the recovery folder as a keyed job (latest wins).
pub struct Scan;

impl Command for Scan {
    const ID: &'static str = "recovery.scan";
    type Params = ScanParams;
    type Output = ScanStarted;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.scan")
    }

    fn run(ctx: &mut Ctx, p: ScanParams) -> Result<ScanStarted, CommandError> {
        let (deps, folder) = enabled(ctx)?;
        // A new generation makes every older answer stale.
        let generation = ctx.write::<RecoveryState, _>(|s| {
            s.generation += 1;
            s.scanning = true;
            s.generation
        })?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("recovery.scan".to_owned())),
            group: None,
            name: "recovery.scan",
            run: Box::new(move |_env| {
                // A failed listing is reported for this generation, never a panic.
                let mut request = match jobs::scan(deps.fs.as_ref(), &folder) {
                    Ok(files) => scanned(generation, &files, false),
                    Err(_) => scanned(generation, &[], true),
                };
                // The recordings are in a folder of their own
                if p.sessions {
                    request.params["sessions"] = json!(jobs::unfinished(deps.fs.as_ref(), &deps.recordings));
                }
                request
            }),
            // A panicking job still ends the scan.
            failure: scanned(generation, &[], true),
        });
        Ok(ScanStarted { generation })
    }
}

/// The completion request of a scan.
fn scanned(generation: u64, files: &[RecoveryFile], failed: bool) -> CommandRequest {
    CommandRequest {
        id: "recovery.scanned".into(),
        params: json!({ "generation": generation, "files": files, "failed": failed }),
    }
}

/// The answer of a scan job.
#[derive(Deserialize, Serialize)]
pub struct ScannedParams {
    /// The scan this answers.
    pub generation: u64,
    /// The files found.
    pub files: Vec<RecoveryFile>,
    /// The folder could not be read.
    pub failed: bool,
    /// The unfinished Studio recordings; absent when they were not looked for.
    #[serde(default)]
    pub sessions: Option<Vec<String>>,
}

/// Stores the files a scan found.
pub struct Scanned;

impl Command for Scanned {
    const ID: &'static str = "recovery.scanned";
    type Params = ScannedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.recovery.scanned")
    }

    fn run(ctx: &mut Ctx, p: ScannedParams) -> Result<(), CommandError> {
        ctx.write::<RecoveryState, _>(|s| {
            // An answer of an older scan is dropped.
            if p.generation != s.generation {
                return;
            }
            s.scanning = false;
            // A scan of the folder alone says nothing about the recordings
            if let Some(sessions) = p.sessions {
                s.sessions = sessions;
            }
            // A failed listing keeps the old list and shows a key; a good one replaces it.
            if p.failed {
                s.last_error = Some(STORAGE_ERROR.to_owned());
            } else {
                s.available = p.files.len();
                s.files = p.files;
                s.last_error = None;
            }
        })
    }
}

/// Params naming one recovery file.
#[derive(Deserialize, Serialize)]
pub struct NameParams {
    /// File name inside the recovery folder.
    pub name: String,
}

/// Starts a task from a listed recovery file.
pub struct Restore;

impl Command for Restore {
    const ID: &'static str = "recovery.restore";
    type Params = NameParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.restore")
    }

    fn run(ctx: &mut Ctx, p: NameParams) -> Result<(), CommandError> {
        let (_deps, folder) = enabled(ctx)?;
        check_name(&p.name)?;
        // Only a file the user was offered can be restored.
        if !ctx
            .read::<RecoveryState>()?
            .files
            .iter()
            .any(|f| f.name == p.name)
        {
            // Refused: the name was never offered.
            return Err(CommandError::InvalidParams(
                "not a listed recovery file".to_owned(),
            ));
        }
        // The task starts from the file where it is; it is deleted later, by `recovery.cleanup`, once a copy exists.
        ctx.enqueue(CommandRequest {
            id: "tasks.start_file".into(),
            params: json!({ "path": folder.join(&p.name).to_string_lossy(), "recovered": true }),
        });
        Ok(())
    }
}

/// The completion request of a removal.
fn removed(name: &str, outcome: Outcome) -> CommandRequest {
    CommandRequest {
        id: "recovery.removed".into(),
        params: json!({ "name": name, "outcome": outcome }),
    }
}

/// Runs `work` on the IO pool and reports its outcome to `recovery.removed`.
fn remove_job(
    ctx: &mut Ctx,
    name: String,
    work: impl FnOnce(&RecoveryDeps, &std::path::Path) -> Outcome + Send + 'static,
) -> Result<(), CommandError> {
    let (deps, folder) = enabled(ctx)?;
    let failure = removed(&name, Outcome::Failed);
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "recovery.remove",
        run: Box::new(move |_env| {
            let path = folder.join(&name);
            removed(&name, work(&deps, &path))
        }),
        // A panicking job still ends as a failed removal.
        failure,
    });
    Ok(())
}

/// The user chose to throw a recovery file away.
pub struct Discard;

impl Command for Discard {
    const ID: &'static str = "recovery.discard";
    type Params = NameParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.discard")
    }

    fn run(ctx: &mut Ctx, p: NameParams) -> Result<(), CommandError> {
        // Refuse before anything is scheduled; a disabled feature answers first.
        enabled(ctx)?;
        check_name(&p.name)?;
        // An explicit user choice: the file goes without looking for another copy.
        remove_job(ctx, p.name, |deps, path| jobs::remove(deps.fs.as_ref(), path))
    }
}

/// Params naming one unfinished Studio recording.
#[derive(Deserialize, Serialize)]
pub struct SessionParams {
    /// Its session file.
    pub path: String,
}

/// Takes a recording from the list, or refuses one that was never offered.
fn take_session(ctx: &mut Ctx, path: &str) -> Result<(), CommandError> {
    let listed = ctx.write::<RecoveryState, _>(|s| {
        let before = s.sessions.len();
        s.sessions.retain(|session| session != path);
        before != s.sessions.len()
    })?;
    // Only what the user was offered can be opened or thrown away
    if listed {
        Ok(())
    } else {
        Err(CommandError::InvalidParams("not a listed recording".to_owned()))
    }
}

/// Finishes the files of an unfinished recording and opens it in the Studio.
pub struct OpenSession;

impl Command for OpenSession {
    const ID: &'static str = "recovery.open_session";
    type Params = SessionParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.open_session")
    }

    fn run(ctx: &mut Ctx, p: SessionParams) -> Result<(), CommandError> {
        take_session(ctx, &p.path)?;
        // The recorder knows how its files belong together
        ctx.enqueue(CommandRequest {
            id: "recording.recover".into(),
            params: json!({ "path": p.path }),
        });
        Ok(())
    }
}

/// Moves the files of an unfinished recording to the trash.
pub struct DiscardSession;

impl Command for DiscardSession {
    const ID: &'static str = "recovery.discard_session";
    type Params = SessionParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.discard_session")
    }

    fn run(ctx: &mut Ctx, p: SessionParams) -> Result<(), CommandError> {
        take_session(ctx, &p.path)?;
        let deps = Arc::clone(&ctx.read::<RecoveryEnv>()?.0);
        // The answer says when the trash refused the files
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "recovery.discard_session",
            run: Box::new(move |_env| {
                let moved = jobs::trash_session(deps.fs.as_ref(), std::path::Path::new(&p.path));
                session_discarded(moved.is_err())
            }),
            failure: session_discarded(true),
        });
        Ok(())
    }
}

/// The completion request of a discarded recording.
fn session_discarded(failed: bool) -> CommandRequest {
    CommandRequest {
        id: "recovery.session_discarded".into(),
        params: json!({ "failed": failed }),
    }
}

/// The answer of the job that discards a recording.
#[derive(Deserialize, Serialize)]
pub struct SessionDiscardedParams {
    /// A file could not be moved; the session is found again at the next start.
    pub failed: bool,
}

/// Records how the discarding ended.
pub struct SessionDiscarded;

impl Command for SessionDiscarded {
    const ID: &'static str = "recovery.session_discarded";
    type Params = SessionDiscardedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.recovery.session_discarded")
    }

    fn run(ctx: &mut Ctx, p: SessionDiscardedParams) -> Result<(), CommandError> {
        ctx.write::<RecoveryState, _>(|s| {
            s.last_error = p.failed.then(|| STORAGE_ERROR.to_owned());
        })
    }
}

/// Params of `recovery.cleanup`.
#[derive(Deserialize, Serialize)]
pub struct CleanupParams {
    /// The recovery file the finished task started from.
    pub name: String,
    /// The task ended without error.
    pub ok: bool,
    /// Where the finished task left its own copy (saved or uploaded file), when it did.
    #[serde(default)]
    pub kept: Option<String>,
}

/// Deletes a recovery file after its task finished, when a second copy exists.
pub struct Cleanup;

impl Command for Cleanup {
    const ID: &'static str = "recovery.cleanup";
    type Params = CleanupParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.cleanup")
    }

    fn run(ctx: &mut Ctx, p: CleanupParams) -> Result<(), CommandError> {
        // Refuse before anything is scheduled; a disabled feature answers first.
        let (_deps, folder) = enabled(ctx)?;
        check_name(&p.name)?;
        remove_job(ctx, p.name, move |deps, path| {
            jobs::cleanup(deps.fs.as_ref(), &folder, path, p.ok, p.kept.as_deref())
        })
    }
}

/// The answer of a removal job.
#[derive(Deserialize, Serialize)]
pub struct RemovedParams {
    /// The file concerned.
    pub name: String,
    /// What happened.
    pub outcome: Outcome,
}

/// Records the outcome of a removal.
pub struct Removed;

impl Command for Removed {
    const ID: &'static str = "recovery.removed";
    type Params = RemovedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.recovery.removed")
    }

    fn run(ctx: &mut Ctx, p: RemovedParams) -> Result<(), CommandError> {
        ctx.write::<RecoveryState, _>(|s| {
            s.last_outcome = Some(p.outcome.key().to_owned());
            // A refusal of the file system shows a key; anything else clears the previous one.
            s.last_error = (p.outcome == Outcome::Failed).then(|| STORAGE_ERROR.to_owned());
            // A deleted or vanished file is no longer offered; a kept or failed one stays in the list.
            if matches!(p.outcome, Outcome::Deleted | Outcome::Missing) {
                s.files.retain(|f| f.name != p.name);
                s.available = s.files.len();
            }
        })
    }
}

/// Params of `recovery.renderer_gone`.
#[derive(Deserialize, Serialize)]
pub struct RendererGoneParams {
    /// The page URL of the window.
    pub url: String,
    /// Why it ended (`crashed`, `oom`, `clean-exit`…).
    pub reason: String,
}

/// What the shell must do, as JSON (`{ "action": "recoverOverlay", "display": "1" }`).
#[derive(Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum RendererOutput {
    /// Nothing.
    None,
    /// Cancel the pending request of this display's overlay and make its window again.
    RecoverOverlay {
        /// The display the overlay belongs to.
        display: String,
    },
    /// Load the page again.
    Reload,
}

/// A window's renderer ended: logs it and says what to do.
pub struct RendererGone;

impl Command for RendererGone {
    const ID: &'static str = "recovery.renderer_gone";
    type Params = RendererGoneParams;
    type Output = RendererOutput;

    fn metadata() -> CommandMeta {
        // The shell sends it from the window event, which has no origin of its own.
        CommandMeta::new("cmd.recovery.renderer_gone")
    }

    fn run(ctx: &mut Ctx, p: RendererGoneParams) -> Result<RendererOutput, CommandError> {
        let action = rules::renderer_gone(&p.url, &p.reason);
        // Every end is logged, even a clean one; the window kind and the reason are not user content.
        tracing::error!(
            kind = "renderer-gone",
            window = rules::window_of_url(&p.url).as_deref().unwrap_or("unknown window"),
            reason = %redact(&p.reason),
            "A window's renderer process ended"
        );
        ctx.write::<RecoveryState, _>(|s| {
            s.renderer_ends += 1;
            // Count what the shell is asked to do.
            match &action {
                RendererAction::RecoverOverlay(_) => s.overlay_recoveries += 1,
                RendererAction::Reload => s.reloads += 1,
                RendererAction::None => {}
            }
        })?;
        // The shell's instruction mirrors the decision.
        Ok(match action {
            RendererAction::None => RendererOutput::None,
            RendererAction::RecoverOverlay(display) => RendererOutput::RecoverOverlay { display },
            RendererAction::Reload => RendererOutput::Reload,
        })
    }
}

/// Params of `recovery.report_failure`.
#[derive(Deserialize, Serialize)]
pub struct ReportParams {
    /// The failure text; redacted before it is logged.
    pub text: String,
}

/// The line that was logged.
#[derive(Serialize)]
pub struct Reported {
    /// The redacted log line.
    pub line: String,
}

/// Logs a failure nobody handled, redacted.
pub struct ReportFailure;

impl Command for ReportFailure {
    const ID: &'static str = "recovery.report_failure";
    type Params = ReportParams;
    type Output = Reported;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recovery.report_failure")
    }

    fn run(ctx: &mut Ctx, p: ReportParams) -> Result<Reported, CommandError> {
        let line = rules::rejection_line(&p.text);
        tracing::error!(kind = "unhandled-rejection", "{line}");
        ctx.write::<RecoveryState, _>(|s| s.failures_logged += 1)?;
        Ok(Reported { line })
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The folder: list, restore, discard, cleanup and the completions of the jobs.
    ins.command::<Scan>()?;
    ins.command::<Scanned>()?;
    ins.command::<Restore>()?;
    ins.command::<Discard>()?;
    ins.command::<Cleanup>()?;
    ins.command::<Removed>()?;
    // The unfinished recordings of the Studio
    ins.command::<OpenSession>()?;
    ins.command::<DiscardSession>()?;
    ins.command::<SessionDiscarded>()?;
    // The crash handling of the windows and the log.
    ins.command::<RendererGone>()?;
    ins.command::<ReportFailure>()?;
    Ok(())
}
