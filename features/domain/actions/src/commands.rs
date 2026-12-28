//! The commands of the actions feature (architect §7.1). `install` registers them all.

use crate::model::ExternalProgram;
use crate::rules;
use crate::run::{self, RunEnv, RunOutcome};
use crate::state::{ActionsDeps, ActionsEnv, ActionsState, PendingConfirm};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// Origins of a completion command: only the job that ends.
const JOB_ONLY: &[Origin] = &[Origin::Job];
/// Origins that may answer a confirmation: a click in the dialog, or the control channel.
const ANSWERERS: &[Origin] = &[Origin::Ui, Origin::Control];

/// Metadata of a completion command, which only jobs send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: JOB_ONLY,
        ..CommandMeta::new(label)
    }
}

/// The platform pieces the jobs use.
fn deps(ctx: &Ctx) -> Result<Arc<ActionsDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<ActionsEnv>()?.0))
}

/// Params of `actions.run`.
#[derive(Deserialize, Serialize)]
pub struct RunParams {
    /// The program to run.
    pub program: ExternalProgram,
    /// The file to run it on.
    pub input: String,
}

/// Answer of the run commands: the number of the run that was started.
#[derive(Serialize)]
pub struct RunStarted {
    /// The run an `actions.finished` answers.
    pub run: u64,
}

/// The completion request of a run.
fn finished(
    run: u64,
    outcome: &str,
    path: Option<&str>,
    changed: bool,
    ran: usize,
    delete_failures: usize,
) -> CommandRequest {
    CommandRequest {
        id: "actions.finished".into(),
        params: json!({
            "run": run, "outcome": outcome, "path": path, "changed": changed,
            "ran": ran, "deleteFailures": delete_failures,
        }),
    }
}

/// Counts a run and returns its number.
fn next_run(ctx: &mut Ctx) -> Result<u64, CommandError> {
    ctx.write::<ActionsState, _>(|s| {
        s.runs += 1;
        s.runs
    })
}

/// Runs one program on a file as an IO job.
pub struct Run;

impl Command for Run {
    const ID: &'static str = "actions.run";
    type Params = RunParams;
    type Output = RunStarted;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.actions.run")
    }

    fn run(ctx: &mut Ctx, p: RunParams) -> Result<RunStarted, CommandError> {
        let deps = deps(ctx)?;
        let run = next_run(ctx)?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "actions.run",
            run: Box::new(move |_env| {
                let env = RunEnv {
                    fs: deps.fs.as_ref(),
                    process: deps.process.as_ref(),
                    expand: deps.expand.as_ref(),
                };
                // The outcome decides what the completion carries.
                let outcome = run::run_program(&env, &p.program, &p.input);
                // Only a run that ended can delete its input.
                match &outcome {
                    RunOutcome::Ran(result) => {
                        // The input goes only after the program ended; a failed delete is counted, not fatal.
                        let failed = result
                            .delete_input
                            .as_deref()
                            .is_some_and(|old| env.fs.delete(Path::new(old)).is_err());
                        let changed = result.delete_input.is_some() || result.path != p.input;
                        finished(
                            run,
                            outcome.key(),
                            Some(&result.path),
                            changed,
                            1,
                            usize::from(failed),
                        )
                    }
                    RunOutcome::Skipped(_) | RunOutcome::StartFailed => {
                        finished(run, outcome.key(), None, false, 0, 0)
                    }
                }
            }),
            // A panicking job still ends the run.
            failure: finished(run, "start_failed", None, false, 0, 0),
        });
        Ok(RunStarted { run })
    }
}

/// Params of `actions.run_all`.
#[derive(Deserialize, Serialize)]
pub struct RunAllParams {
    /// The list; only active programs run.
    pub programs: Vec<ExternalProgram>,
    /// The start file.
    pub path: String,
}

/// Runs the active programs of a list, in order, as an IO job.
pub struct RunAllCmd;

impl Command for RunAllCmd {
    const ID: &'static str = "actions.run_all";
    type Params = RunAllParams;
    type Output = RunStarted;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.actions.run_all")
    }

    fn run(ctx: &mut Ctx, p: RunAllParams) -> Result<RunStarted, CommandError> {
        let deps = deps(ctx)?;
        let run = next_run(ctx)?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "actions.run_all",
            run: Box::new(move |_env| {
                let env = RunEnv {
                    fs: deps.fs.as_ref(),
                    process: deps.process.as_ref(),
                    expand: deps.expand.as_ref(),
                };
                let all = run::run_all(&env, &p.programs, &p.path);
                // `ran` when at least one program ran, else the list did nothing.
                let outcome = if all.ran > 0 { "ran" } else { "skipped_none" };
                finished(
                    run,
                    outcome,
                    Some(&all.file_path),
                    all.changed,
                    all.ran,
                    all.delete_failures,
                )
            }),
            // A panicking job still ends the run.
            failure: finished(run, "start_failed", None, false, 0, 0),
        });
        Ok(RunStarted { run })
    }
}

/// The answer of a run job.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedParams {
    /// The run this answers.
    pub run: u64,
    /// Key of the outcome.
    pub outcome: String,
    /// The file left for the pipeline.
    pub path: Option<String>,
    /// It differs from the start file.
    pub changed: bool,
    /// Programs that ran.
    pub ran: usize,
    /// Inputs that could not be deleted.
    pub delete_failures: usize,
}

/// Records the end of a run.
pub struct Finished;

impl Command for Finished {
    const ID: &'static str = "actions.finished";
    type Params = FinishedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.actions.finished")
    }

    fn run(ctx: &mut Ctx, p: FinishedParams) -> Result<(), CommandError> {
        // The user started the program: a run that did nothing says why
        if let Some(text) = run::refusal_text(&p.outcome) {
            ctx.enqueue(CommandRequest {
                id: "notifications.show_tip".into(),
                params: json!({ "text": text }),
            });
        }
        // Keep the run's result for whoever continues the pipeline.
        ctx.write::<ActionsState, _>(|s| {
            s.revision += 1;
            s.last_outcome = Some(p.outcome);
            s.last_path = p.path;
            s.last_changed = p.changed;
            s.last_ran = p.ran;
            s.delete_failures += p.delete_failures as u64;
        })
    }
}

/// Params of `actions.defaults`.
#[derive(Deserialize, Serialize)]
pub struct DefaultsParams {
    /// The programs the user already has; they are never touched.
    pub existing: Vec<ExternalProgram>,
}

/// Looks for the default programs of this OS as an IO job.
pub struct Defaults;

impl Command for Defaults {
    const ID: &'static str = "actions.defaults";
    type Params = DefaultsParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.actions.defaults")
    }

    fn run(ctx: &mut Ctx, p: DefaultsParams) -> Result<(), CommandError> {
        let deps = deps(ctx)?;
        let existing = p.existing.clone();
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "actions.defaults",
            run: Box::new(move |_env| {
                // Candidates are looked up through the file system trait, never the real disk directly.
                let list = rules::add_default_actions(&p.existing, deps.os, |candidate| {
                    rules::resolve_program(candidate, |path| deps.fs.stat(path).is_ok(), &deps.search_path)
                });
                let added = list.len().saturating_sub(p.existing.len());
                CommandRequest {
                    id: "actions.defaults_ready".into(),
                    params: json!({ "programs": list, "added": added }),
                }
            }),
            // A panicking lookup leaves the list as it was.
            failure: CommandRequest {
                id: "actions.defaults_ready".into(),
                params: json!({ "programs": existing, "added": 0 }),
            },
        });
        Ok(())
    }
}

/// The answer of the defaults job.
#[derive(Deserialize, Serialize)]
pub struct DefaultsReadyParams {
    /// The list with the found defaults added.
    pub programs: Vec<ExternalProgram>,
    /// How many were added.
    pub added: usize,
}

/// Stores the list the defaults lookup built.
pub struct DefaultsReady;

impl Command for DefaultsReady {
    const ID: &'static str = "actions.defaults_ready";
    type Params = DefaultsReadyParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.actions.defaults_ready")
    }

    fn run(ctx: &mut Ctx, p: DefaultsReadyParams) -> Result<(), CommandError> {
        ctx.write::<ActionsState, _>(|s| {
            s.revision += 1;
            s.defaults = p.programs;
            s.defaults_added = p.added;
        })
    }
}

/// Params of `actions.confirm_request`.
#[derive(Deserialize, Serialize)]
pub struct ConfirmRequestParams {
    /// The programs about to be saved.
    pub programs: Vec<ExternalProgram>,
}

/// Answer of `actions.confirm_request`.
#[derive(Serialize)]
pub struct ConfirmRequested {
    /// Answers must quote this token; 0 when nothing needs approval.
    pub token: u64,
    /// A question was opened.
    pub needed: bool,
}

/// Asks the user to approve what would run, before programs are saved.
pub struct ConfirmRequest;

impl Command for ConfirmRequest {
    const ID: &'static str = "actions.confirm_request";
    type Params = ConfirmRequestParams;
    type Output = ConfirmRequested;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.actions.confirm_request")
    }

    fn run(ctx: &mut Ctx, p: ConfirmRequestParams) -> Result<ConfirmRequested, CommandError> {
        // Nothing to run means nothing to approve.
        let Some(text) = rules::confirm_text(&p.programs) else {
            ctx.write::<ActionsState, _>(|s| s.last_answer = Some(true))?;
            return Ok(ConfirmRequested {
                token: 0,
                needed: false,
            });
        };
        // A new token makes an older open question unanswerable.
        let token = ctx.write::<ActionsState, _>(|s| {
            s.confirm_token += 1;
            s.confirm_pending = true;
            s.last_answer = None;
            s.pending = Some(PendingConfirm {
                token: s.confirm_token,
                text,
            });
            s.confirm_token
        })?;
        Ok(ConfirmRequested { token, needed: true })
    }
}

/// Params of `actions.confirm_answer`.
#[derive(Deserialize, Serialize)]
pub struct ConfirmAnswerParams {
    /// The token of the question.
    pub token: u64,
    /// The user allowed it.
    pub allow: bool,
}

/// The user's answer to the open question.
pub struct ConfirmAnswer;

impl Command for ConfirmAnswer {
    const ID: &'static str = "actions.confirm_answer";
    type Params = ConfirmAnswerParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: ANSWERERS,
            ..CommandMeta::new("cmd.actions.confirm_answer")
        }
    }

    fn run(ctx: &mut Ctx, p: ConfirmAnswerParams) -> Result<(), CommandError> {
        // Only the open question can be answered, and only once.
        let open = ctx
            .read::<ActionsState>()?
            .pending
            .as_ref()
            .is_some_and(|q| q.token == p.token);
        // No such open question: refused.
        if !open {
            // The state is left as it was.
            return Err(CommandError::InvalidParams("no such question".to_owned()));
        }
        ctx.write::<ActionsState, _>(|s| {
            s.pending = None;
            s.confirm_pending = false;
            s.last_answer = Some(p.allow);
            s.revision += 1;
        })
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Running programs and the completion of the jobs.
    ins.command::<Run>()?;
    ins.command::<RunAllCmd>()?;
    ins.command::<Finished>()?;
    // The default programs.
    ins.command::<Defaults>()?;
    ins.command::<DefaultsReady>()?;
    // The approval before saving.
    ins.command::<ConfirmRequest>()?;
    ins.command::<ConfirmAnswer>()?;
    Ok(())
}
