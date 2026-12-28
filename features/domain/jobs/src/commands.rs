//! The commands of the jobs feature (architect §7.1).

use crate::state::{JobExecuting, JobRejected, JobsDeps, JobsEnv, JobsState, Pending, ShellJob};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use sx_cli_args::{AppIntent, IntentEnv, build_intents, parse_command_line};
use sx_config::task::resolve_effective_task_settings;
use sx_contracts::capabilities::{Capability, PlatformFeature, SupportLevel};
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_sharex_json::Value;

/// The handles.
fn deps(ctx: &Ctx) -> Result<Arc<JobsDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<JobsEnv>()?.0))
}

/// A refusal of params the type cannot rule out.
fn invalid(reason: &str) -> CommandError {
    CommandError::InvalidParams(reason.to_owned())
}

/// The job named `name` (the original member name).
fn parse_job(name: &str) -> Result<JobKind, CommandError> {
    // Names come from the CLI and native messaging, so they are untrusted.
    serde_json::from_value::<JobKind>(json!(name)).map_err(|_| invalid("unknown job"))
}

/// The first feature `job` needs that the platform lacks; a feature the table does not list counts as lacking.
///
/// Original: none. Ported from: `$TS packages/core/src/features/jobs/requirements.ts` `missingFeature` (the Rust
/// requirement list is flat: every listed feature is needed).
fn missing_feature(job: JobKind, table: &BTreeMap<PlatformFeature, SupportLevel>) -> Option<PlatformFeature> {
    job.row()
        .requires
        .iter()
        .copied()
        // The first required feature without any support is the one the refusal names.
        .find(|f| table.get(f).copied().unwrap_or(SupportLevel::None) == SupportLevel::None)
}

/// Which workflow triggered a job.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WorkflowRef {
    /// Position in the list.
    pub index: usize,
    /// Its description (user content).
    #[serde(default)]
    pub description: String,
}

/// Params of `jobs.run`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunParams {
    /// The job (original member name).
    pub job: String,
    /// The triggering workflow, if any.
    pub workflow: Option<WorkflowRef>,
    /// A file the job works on (CLI, shell integration).
    pub file: Option<String>,
    /// The workflow's settings; the defaults when absent (`-<Job>` always uses the defaults).
    pub task_settings: Option<Value>,
    /// Started from the main window or tray Upload menu.
    #[serde(default)]
    pub main_window: bool,
}

/// What `jobs.run` did.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOutput {
    /// `none`, `rejected` or `dispatched`.
    pub status: &'static str,
    /// The command that got the job (`dispatched`).
    pub handler: Option<&'static str>,
    /// The missing platform feature (`rejected`).
    pub missing: Option<String>,
}

/// Dispatches a job (Original: `TaskHelpers.ExecuteJob`).
pub struct Run;

impl Command for Run {
    const ID: &'static str = "jobs.run";
    type Params = RunParams;
    type Output = RunOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.run")
    }

    fn run(ctx: &mut Ctx, p: RunParams) -> Result<RunOutput, CommandError> {
        let job = parse_job(&p.job)?;
        // Job None does nothing.
        if job == JobKind::None {
            return Ok(RunOutput {
                status: "none",
                handler: None,
                missing: None,
            });
        }
        let state = ctx.read::<JobsState>()?;
        // The platform gate: the first required feature the platform lacks refuses the job.
        if let Some(table) = &state.capabilities
            && let Some(feature) = missing_feature(job, table)
        {
            ctx.write::<JobsState, _>(|s| s.rejected += 1)?;
            ctx.emit(JobRejected { job, feature });
            // The user asked for a function that cannot run here, and nothing else would say so
            ctx.enqueue(CommandRequest {
                id: "notifications.show_tip".into(),
                params: json!({
                    "title": sx_menu_model::job_title(job.row().name),
                    "text": "This function is not supported on this system.",
                }),
            });
            // The refusal is a result, so the rejected event survives.
            return Ok(RunOutput {
                status: "rejected",
                handler: None,
                missing: serde_json::to_value(feature)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned)),
            });
        }
        // The effective settings: the workflow's own sections, the rest from the defaults; the job is forced.
        let defaults = state.defaults.clone();
        let mut settings =
            resolve_effective_task_settings(p.task_settings.as_ref().unwrap_or(&defaults), &defaults);
        // The settings are an object; anything else cannot carry the job.
        if let Some(object) = settings.as_object_mut() {
            object.insert("Job", Value::from(job.row().name));
        }
        // No handler: planned for a later card, or a wiring gap.
        let Some(handler) = deps(ctx)?.table.get(job) else {
            let card = state
                .pending
                .iter()
                .find(|x| x.job == job)
                .map(|x| x.card.clone());
            // The detail names the card when the gap is planned.
            return Err(CommandError::Failed {
                key: "job.not-handled".to_owned(),
                // A marker adds the card.
                detail: match card {
                    Some(card) => format!("job.{}@{card}", job.row().name),
                    None => format!("job.{}", job.row().name),
                },
            });
        };
        ctx.write::<JobsState, _>(|s| {
            s.dispatched += 1;
            s.last_job = Some(job);
        })?;
        ctx.emit(JobExecuting { job });
        // The handler gets the job, the settings and where it came from; the origin carries through.
        ctx.enqueue(CommandRequest {
            id: handler.into(),
            params: json!({
                "job": job.row().name,
                "taskSettings": settings,
                "file": p.file,
                "workflow": p.workflow,
                "mainWindow": p.main_window,
            }),
        });
        Ok(RunOutput {
            status: "dispatched",
            handler: Some(handler),
            missing: None,
        })
    }
}

/// Params of `jobs.configure`; absent members keep their value.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// What the platform supports.
    pub capabilities: Option<Vec<Capability>>,
    /// The application's default task settings.
    pub default_task_settings: Option<Value>,
}

/// Takes the platform capabilities and the default task settings.
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "jobs.configure";
    type Params = ConfigureParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<(), CommandError> {
        // A default that is not an object would break every later run.
        if p.default_task_settings
            .as_ref()
            .is_some_and(|d| d.as_object().is_none())
        {
            // Refuse before anything changes.
            return Err(invalid("default task settings must be an object"));
        }
        ctx.write::<JobsState, _>(|s| {
            // Present capabilities replace the table.
            if let Some(rows) = p.capabilities {
                s.capability_rows = rows.len();
                s.capabilities = Some(
                    rows.into_iter()
                        .map(|c| (c.feature, c.level))
                        .collect::<BTreeMap<_, _>>(),
                );
            }
            // Present defaults replace the old ones.
            if let Some(defaults) = p.default_task_settings {
                s.defaults = defaults;
            }
        })?;
        Ok(())
    }
}

/// One job the platform refuses, with the first feature it lacks.
#[derive(Serialize)]
pub struct Refused {
    /// The job (original member name).
    pub job: &'static str,
    /// The first missing platform feature (`capture.displays`, …).
    pub feature: PlatformFeature,
}

/// Answer of `jobs.unsupported`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsupportedOutput {
    /// The composition root pushed a capability table; without one the gate is off and nothing is refused.
    pub configured: bool,
    /// Every job `jobs.run` refuses on this platform.
    pub unsupported: Vec<Refused>,
}

/// Lists the jobs the platform cannot run, as `jobs.run` would refuse them.
///
/// Original: none. Ported from: the test API `unsupportedJobs` of `$TS apps/desktop/src/main/index.ts` (it maps every
/// job through `missingFeature`). Read-only; a test or a menu reads what the running jobs feature holds.
pub struct Unsupported;

impl Command for Unsupported {
    const ID: &'static str = "jobs.unsupported";
    type Params = ();
    type Output = UnsupportedOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.unsupported")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<UnsupportedOutput, CommandError> {
        let state = ctx.read::<JobsState>()?;
        // Without a table the gate is off, so no job is refused.
        let Some(table) = &state.capabilities else {
            return Ok(UnsupportedOutput {
                configured: false,
                unsupported: Vec::new(),
            });
        };
        let unsupported = JobKind::ALL
            .into_iter()
            // None is not a job that runs.
            .filter(|job| *job != JobKind::None)
            // Keep the jobs the same gate as `jobs.run` refuses, each with its first missing feature.
            .filter_map(|job| {
                missing_feature(job, table).map(|feature| Refused {
                    job: job.row().name,
                    feature,
                })
            })
            .collect();
        Ok(UnsupportedOutput {
            configured: true,
            unsupported,
        })
    }
}

/// Params of `jobs.mark_pending`.
#[derive(Deserialize, Serialize)]
pub struct PendingParams {
    /// Jobs whose handler arrives later.
    pub jobs: Vec<JobKind>,
    /// The card that brings them.
    pub card: String,
}

/// Marks jobs that have no handler yet (the list must be empty at the R9 gate).
pub struct MarkPending;

impl Command for MarkPending {
    const ID: &'static str = "jobs.mark_pending";
    type Params = PendingParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.mark_pending")
    }

    fn run(ctx: &mut Ctx, p: PendingParams) -> Result<(), CommandError> {
        let table = deps(ctx)?.table.clone();
        ctx.write::<JobsState, _>(|s| {
            // A marker only counts for a job that still has no handler, and each job has one marker.
            for job in p.jobs {
                // Skip handled and already marked jobs.
                if table.get(job).is_none() && !s.pending.iter().any(|x| x.job == job) {
                    s.pending.push(Pending {
                        job,
                        card: p.card.clone(),
                    });
                }
            }
        })?;
        Ok(())
    }
}

/// Answer of `jobs.status`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Jobs with a handler.
    pub handled: usize,
    /// Jobs with a marker and no handler.
    pub not_yet_ported: Vec<Pending>,
    /// Jobs with neither (a wiring gap once the catalog is complete: invariant I12).
    pub unhandled: Vec<&'static str>,
}

/// Which jobs are handled, planned or missing.
pub struct StatusCmd;

impl Command for StatusCmd {
    const ID: &'static str = "jobs.status";
    type Params = ();
    type Output = Status;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.status")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<Status, CommandError> {
        let table = deps(ctx)?.table.clone();
        let state = ctx.read::<JobsState>()?;
        let mut handled = 0;
        let mut unhandled = Vec::new();
        // Classify every real job.
        for job in JobKind::ALL {
            // None is not a job that runs.
            if job == JobKind::None {
                continue;
            }
            // A handler wins over a marker; a marker explains a gap.
            if table.get(job).is_some() {
                handled += 1;
            } else if !state.pending.iter().any(|x| x.job == job) {
                unhandled.push(job.row().name);
            }
        }
        Ok(Status {
            handled,
            not_yet_ported: state
                .pending
                .iter()
                .filter(|x| table.get(x.job).is_none())
                .cloned()
                .collect(),
            unhandled,
        })
    }
}

/// Params of `jobs.shell`.
#[derive(Deserialize, Serialize)]
pub struct ShellParams {
    /// The app-shell job.
    pub job: JobKind,
}

/// Handler of the app-shell jobs: raises the event the host acts on.
pub struct Shell;

impl Command for Shell {
    const ID: &'static str = "jobs.shell";
    type Params = ShellParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.shell")
    }

    fn run(ctx: &mut Ctx, p: ShellParams) -> Result<(), CommandError> {
        ctx.emit(ShellJob { job: p.job });
        Ok(())
    }
}

/// Params of `jobs.launch`.
#[derive(Deserialize, Serialize)]
pub struct LaunchParams {
    /// The command line without the program name.
    pub args: Vec<String>,
    /// The working directory relative paths resolve against.
    #[serde(default)]
    pub cwd: String,
}

/// What `jobs.launch` did with the command line.
#[derive(Serialize)]
pub struct LaunchOutput {
    /// Jobs and workflows started.
    pub started: usize,
    /// Intents that need the window layer (the two imports ask first); the caller routes them.
    pub deferred: Vec<&'static str>,
    /// The `.sxcu` files of `-CustomUploader <file>` (absolute paths): the caller asks the user about each one and imports it.
    pub custom_uploaders: Vec<String>,
    /// The `.sxie` files of `-ImageEffect <file>` (absolute paths): the caller asks the user about each one and imports it.
    pub image_effects: Vec<String>,
    /// Commands that were understood but skipped.
    pub skipped: usize,
}

/// Answers the intent builder's questions with the platform file system.
struct LaunchEnv<'a> {
    deps: &'a JobsDeps,
    cwd: &'a str,
}

impl IntentEnv for LaunchEnv<'_> {
    fn file_exists(&self, path: &str) -> bool {
        self.deps.fs.stat(Path::new(path)).is_ok()
    }

    fn absolute_path(&self, path: &str) -> String {
        // Absolute paths stay; relative ones join the working directory.
        if Path::new(path).is_absolute() || self.cwd.is_empty() {
            path.to_owned()
        } else {
            Path::new(self.cwd).join(path).to_string_lossy().into_owned()
        }
    }

    fn is_valid_url(&self, text: &str) -> bool {
        // The schemes the original downloads from.
        ["http://", "https://", "ftp://"]
            .iter()
            .any(|s| text.to_lowercase().starts_with(s))
    }
}

/// The request that uploads a bare file or URL: with `-task <description>` the named workflow's settings apply (the workflows
/// feature looks it up), without it the default task settings do. Original: `ShareXCLIManager` bare-argument upload.
fn bare_upload(job: JobKind, target: String, workflow: Option<String>) -> CommandRequest {
    // One branch per way the settings are chosen
    match workflow {
        // The workflows feature owns the list, so it resolves the settings and then runs the job
        Some(description) => CommandRequest {
            id: "workflows.run_with_file".into(),
            params: json!({ "description": description, "job": job.row().name, "file": target }),
        },
        // No `-task`: the job runs with the defaults, like `-<Job> <file>`
        None => CommandRequest {
            id: Run::ID.into(),
            params: json!({ "job": job.row().name, "file": target }),
        },
    }
}

/// Turns the command line into jobs (origin `Launch` or `NativeMessage` carries through).
pub struct Launch;

impl Command for Launch {
    const ID: &'static str = "jobs.launch";
    type Params = LaunchParams;
    type Output = LaunchOutput;

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Launch, Origin::Cli, Origin::Control],
            ..CommandMeta::new("cmd.jobs.launch")
        }
    }

    fn run(ctx: &mut Ctx, p: LaunchParams) -> Result<LaunchOutput, CommandError> {
        let env = deps(ctx)?;
        let parsed = parse_command_line(&p.args);
        let launch_env = LaunchEnv {
            deps: &env,
            cwd: &p.cwd,
        };
        let defaults = ctx.read::<JobsState>()?.defaults.clone();
        let result = build_intents(&parsed.commands, &launch_env);
        let mut started = 0;
        let mut deferred = Vec::new();
        let mut custom_uploaders = Vec::new();
        let mut image_effects = Vec::new();
        // Each intent starts a job, runs a workflow, or belongs to another feature.
        for intent in result.intents {
            // Every intent kind has its own branch.
            match intent {
                // `-<Job> [file]` runs with the default task settings.
                AppIntent::Job { job, file_path } => {
                    ctx.enqueue(CommandRequest {
                        id: Run::ID.into(),
                        params: json!({ "job": job.row().name, "file": file_path }),
                    });
                    started += 1;
                }
                // `-workflow "<description>"` runs that workflow.
                AppIntent::Workflow { description } => {
                    ctx.enqueue(CommandRequest {
                        id: "workflows.trigger_by_description".into(),
                        params: json!({ "description": description }),
                    });
                    started += 1;
                }
                // The question needs the window layer, so the caller gets the file (relative to the launch's folder) to ask about
                AppIntent::ImportCustomUploader { file } => {
                    deferred.push("import-custom-uploader");
                    custom_uploaders.push(launch_env.absolute_path(&file));
                }
                // The question needs the window layer too: the caller gets the `.sxie` file to ask about
                AppIntent::ImportImageEffect { file } => {
                    deferred.push("import-image-effect");
                    image_effects.push(launch_env.absolute_path(&file));
                }
                // The browser extension's message: the tasks feature reads, deletes and acts on the file
                AppIntent::NativeMessagingInput { file } => {
                    ctx.enqueue(CommandRequest {
                        id: "tasks.job_native_message".into(),
                        params: json!({
                            "file": launch_env.absolute_path(&file),
                            // The message's picture runs with the application's default task settings
                            "taskSettings": defaults,
                        }),
                    });
                    started += 1;
                }
                // A bare URL is downloaded and uploaded as the `UploadURL` job
                AppIntent::UploadUrl { url, workflow } => {
                    ctx.enqueue(bare_upload(JobKind::UploadURL, url, workflow));
                    started += 1;
                }
                // A bare path (file or folder) is uploaded as the `FileUpload` job
                AppIntent::UploadFile { path, workflow } => {
                    ctx.enqueue(bare_upload(
                        JobKind::FileUpload,
                        launch_env.absolute_path(&path),
                        workflow,
                    ));
                    started += 1;
                }
            }
        }
        Ok(LaunchOutput {
            started,
            deferred,
            custom_uploaders,
            image_effects,
            skipped: result.skipped.len(),
        })
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Dispatch and the app-shell handler.
    ins.command::<Run>()?;
    ins.command::<Shell>()?;
    // Command-line intents.
    ins.command::<Launch>()?;
    // Configuration and the handler report.
    ins.command::<Configure>()?;
    ins.command::<Unsupported>()?;
    ins.command::<MarkPending>()?;
    ins.command::<StatusCmd>()?;
    Ok(())
}
