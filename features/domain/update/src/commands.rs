//! Commands of the update manager (flow 01 §8): configure, tick, check, answer and the About probe.
//!
//! Original: `GitHubUpdateManager`. Ported from: `$TS update-service.ts`. Time comes from the scheduler (timers), the
//! feed and the download run inside jobs, and the question is state the window reads.

use crate::model::{UpdateCheck, UpdateInfo};
use crate::state::{Notice, Probe, Question, UpdateEnv, UpdateState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::effects::Effect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::scheduler::TimerKey;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::error::PlatformError;

/// Original: every hour.
pub const UPDATE_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// X15: the first check at start-up waits a minute (the network is often not up at boot; review PS-12).
pub const STARTUP_DELAY: Duration = Duration::from_secs(60);

/// Shown when the installer is missing its URL or digest.
const UNVERIFIABLE: &str = "The update cannot be verified.";
/// Shown when staging failed because the digest did not match.
const TAMPERED: &str = "The update's signature could not be verified.";
/// Shown when the download itself failed.
const DOWNLOAD_FAILED: &str = "The update could not be downloaded.";
/// Shown when the feed job died.
const CHECK_FAILED: &str = "The update check failed.";
/// What a manual check says until its answer is there.
const CHECKING: &str = "Checking for updates…";
/// What a manual check that found nothing newer tells the user.
const UP_TO_DATE: &str = "ShareX is up to date.";

/// The timer of the hourly check.
fn tick_key() -> TimerKey {
    TimerKey("update.tick".to_owned())
}

/// A request for command `id` with `params`.
fn request(id: &'static str, params: serde_json::Value) -> CommandRequest {
    CommandRequest {
        id: id.into(),
        params,
    }
}

/// Metadata of a command only the job that ended may send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// The feed and platform pieces.
fn env(ctx: &Ctx) -> Result<Arc<crate::state::UpdateDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<UpdateEnv>()?.0))
}

/// Starts a feed request on the IO pool; its answer arrives as `done`.
fn ask_feed(ctx: &mut Ctx, channel: String, done: &'static str, manual: bool) -> Result<(), CommandError> {
    let deps = env(ctx)?;
    let failed = UpdateCheck::Failed(CHECK_FAILED.to_owned());
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "update.check",
        run: Box::new(move |_env| {
            let result = deps.source.check(&channel);
            request(done, json!({ "manual": manual, "result": result }))
        }),
        // A panicking feed ends as a failed check.
        failure: request(done, json!({ "manual": manual, "result": failed })),
    });
    Ok(())
}

/// Opens the question for `info`; the window stays open until it is answered and installed.
fn open_question(s: &mut UpdateState, info: UpdateInfo) {
    // The question remembers whether it is the first check of the session.
    let first = s.first_check;
    s.first_check = false;
    s.window_open = true;
    s.notice = None;
    s.question = Some(Question { info, first });
}

/// Params of `update.configure`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// `AutoCheckUpdate`.
    pub auto_check: bool,
    /// `UpdateChannel`.
    #[serde(default = "default_channel")]
    pub channel: String,
    /// The `DisableUpdateCheck` policy.
    #[serde(default)]
    pub policy_disabled: bool,
    /// A portable build.
    #[serde(default)]
    pub portable: bool,
    /// The call made when the app starts: only it waits [`STARTUP_DELAY`] before the first check.
    #[serde(default)]
    pub at_startup: bool,
}

/// The default channel.
fn default_channel() -> String {
    "Release".to_owned()
}

/// Applies the settings: starts or stops the hourly check (at start and after a settings save).
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "update.configure";
    type Params = ConfigureParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.update.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<bool, CommandError> {
        let enabled = !p.policy_disabled && p.auto_check;
        let was_running = ctx.read::<UpdateState>()?.running;
        // The settings are stored whatever the timer does.
        ctx.write::<UpdateState, _>(|s| {
            s.auto_check = p.auto_check;
            s.channel = p.channel.clone();
            s.policy_disabled = p.policy_disabled;
            s.portable = p.portable;
        })?;
        // Unchanged state keeps the running timer: a settings save must not trigger a new check.
        if enabled == was_running {
            return Ok(enabled);
        }
        // Policy or the setting turns the check off.
        if !enabled {
            ctx.cancel_timer(tick_key());
            ctx.write::<UpdateState, _>(|s| s.running = false)?;
            // The check is off: no timer, nothing running.
            return Ok(false);
        }
        ctx.write::<UpdateState, _>(|s| s.running = true)?;
        // Only the start-up call waits; a user who turns the check on in Settings gets it at once.
        let delay = if p.at_startup {
            STARTUP_DELAY
        } else {
            Duration::ZERO
        };
        // No delay: the first check is queued now (a timer at zero would wait for the next pump).
        if delay.is_zero() {
            ctx.enqueue(request("update.tick", json!({})));
        } else {
            ctx.schedule(tick_key(), delay, request("update.tick", json!({})));
        }
        Ok(true)
    }
}

/// The hourly timer: checks when allowed, then schedules the next tick.
pub struct Tick;

impl Command for Tick {
    const ID: &'static str = "update.tick";
    type Params = serde_json::Value;
    type Output = bool;

    fn metadata() -> CommandMeta {
        // The timer fires it and the first check of `configure` is queued as a follow-up.
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.update.tick")
        }
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<bool, CommandError> {
        let s = ctx.read::<UpdateState>()?.clone();
        // A tick after the timer was turned off does nothing.
        if !s.running {
            return Ok(false);
        }
        // The next tick is due in an hour whatever this one does.
        ctx.schedule(tick_key(), UPDATE_INTERVAL, request("update.tick", json!({})));
        // A tick checks only while the session flag is on and no update window is open.
        if !s.session_enabled || s.window_open {
            return Ok(false);
        }
        ask_feed(ctx, s.channel, "update.checked", false)?;
        Ok(true)
    }
}

/// Params of `update.check`.
#[derive(Serialize, Deserialize)]
pub struct CheckParams {
    /// A manual check says "up to date" or the failure.
    #[serde(default)]
    pub manual: bool,
    /// Overrides the setting ("Install dev build…" asks `Dev`).
    #[serde(default)]
    pub channel: Option<String>,
}

/// Check for updates now (About window, tray, Install dev build…).
pub struct Check;

impl Command for Check {
    const ID: &'static str = "update.check";
    type Params = CheckParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.update.check")
    }

    fn run(ctx: &mut Ctx, p: CheckParams) -> Result<bool, CommandError> {
        let s = ctx.read::<UpdateState>()?.clone();
        // A window that is already open answers the question.
        if s.window_open {
            return Ok(false);
        }
        // The dev button asks the dev feed whatever channel is chosen.
        let channel = p.channel.unwrap_or(s.channel);
        ask_feed(ctx, channel, "update.checked", p.manual)?;
        // The answer can take a while: the user who asked sees that the check runs
        if p.manual {
            ctx.enqueue(request("notifications.show_tip", json!({ "text": CHECKING })));
        }
        Ok(true)
    }
}

/// Params of the feed completions.
#[derive(Serialize, Deserialize)]
pub struct CheckedParams {
    /// The check was manual.
    pub manual: bool,
    /// What the feed said.
    pub result: UpdateCheck,
}

/// The feed answered a check.
pub struct Checked;

impl Command for Checked {
    const ID: &'static str = "update.checked";
    type Params = CheckedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.update.checked")
    }

    fn run(ctx: &mut Ctx, p: CheckedParams) -> Result<(), CommandError> {
        // The result decides what the state shows, and what the user is told (nothing for an automatic check).
        let tip = ctx.write::<UpdateState, _>(|s| match p.result {
            // An update starts the question, unless one is already open.
            UpdateCheck::UpdateAvailable(info) => {
                // Only one question at a time.
                if !s.window_open {
                    open_question(s, info);
                }
                None
            }
            // The rest only matters to a manual check.
            UpdateCheck::UpToDate => {
                // Silent unless the user asked.
                p.manual.then(|| {
                    s.notice = Some(Notice::UpToDate);
                    UP_TO_DATE.to_owned()
                })
            }
            UpdateCheck::Failed(text) => {
                // Silent unless the user asked.
                p.manual.then(|| {
                    s.notice = Some(Notice::Failed(text.clone()));
                    text
                })
            }
        })?;
        // The answer is a tip, shown every time the user asks (`index.ts:689` `notifications.showTip`)
        if let Some(text) = tip {
            ctx.enqueue(request("notifications.show_tip", json!({ "text": text })));
        }
        Ok(())
    }
}

/// Params of `update.answer`.
#[derive(Serialize, Deserialize)]
pub struct AnswerParams {
    /// The user said Yes.
    pub yes: bool,
}

/// Verifies and stages the installer; the text of the failure is fixed, never the platform's message.
fn stage(deps: &crate::state::UpdateDeps, info: &UpdateInfo) -> Result<(), &'static str> {
    // Without a URL and a digest nothing can be verified, so nothing is downloaded.
    let (Some(url), Some(sha)) = (info.download_url.as_deref(), info.sha256.as_deref()) else {
        return Err(UNVERIFIABLE);
    };
    // The platform downloads, checks the digest and stages; a mismatch stages nothing.
    match deps.updater.stage(&info.latest_version, url, sha) {
        Ok(_) => {}
        Err(PlatformError::Invalid(_)) => return Err(TAMPERED),
        Err(_) => return Err(DOWNLOAD_FAILED),
    }
    // Only a staged update is applied when the app quits.
    deps.updater.apply_on_quit().map_err(|_| DOWNLOAD_FAILED)
}

/// Answers the open question.
pub struct Answer;

impl Command for Answer {
    const ID: &'static str = "update.answer";
    type Params = AnswerParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.update.answer")
    }

    fn run(ctx: &mut Ctx, p: AnswerParams) -> Result<bool, CommandError> {
        let s = ctx.read::<UpdateState>()?.clone();
        // An answer with no question open changes nothing.
        let Some(question) = s.question else {
            return Ok(false);
        };
        // The question was answered Yes and the install runs: later answers (a double click, the OS close button) are ignored.
        if s.progress.is_some() {
            return Ok(false);
        }
        // No stops the automatic checks for this session.
        if !p.yes {
            ctx.write::<UpdateState, _>(|s| {
                s.session_enabled = false;
                s.question = None;
                s.window_open = false;
            })?;
            // Answered: the window is done.
            return Ok(true);
        }
        // Yes: the install starts.
        let deps = env(ctx)?;
        // Portable builds cannot update themselves: the release page opens instead.
        if s.portable {
            let url = question.info.release_url.clone();
            ctx.effect(Effect {
                name: "update.open_release",
                run: Box::new(move |_env| {
                    // A launcher that refuses is a quiet no-op.
                    let _ = deps.launcher.open_url(&url);
                    None
                }),
                failure: None,
            });
            ctx.write::<UpdateState, _>(|s| {
                s.question = None;
                s.window_open = false;
            })?;
            // The install is under way: the question is closed.
            return Ok(true);
        }
        // The offer stays on screen with the progress until the install ends (`staged` clears it).
        ctx.write::<UpdateState, _>(|s| s.progress = Some(0))?;
        let info = question.info;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "update.stage",
            run: Box::new(move |_env| {
                // The failure text is fixed; the platform's message may name URLs.
                let message = stage(&deps, &info).err();
                request(
                    "update.staged",
                    json!({ "ok": message.is_none(), "message": message }),
                )
            }),
            // A panicking download is a failed install.
            failure: request(
                "update.staged",
                json!({ "ok": false, "message": DOWNLOAD_FAILED }),
            ),
        });
        Ok(true)
    }
}

/// Params of `update.staged`.
#[derive(Serialize, Deserialize)]
pub struct StagedParams {
    /// The update is staged and verified.
    pub ok: bool,
    /// Why not.
    #[serde(default)]
    pub message: Option<String>,
}

/// The download ended.
pub struct Staged;

impl Command for Staged {
    const ID: &'static str = "update.staged";
    type Params = StagedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.update.staged")
    }

    fn run(ctx: &mut Ctx, p: StagedParams) -> Result<(), CommandError> {
        ctx.write::<UpdateState, _>(|s| {
            // Whatever happened, the update window goes away and forgets the question.
            s.progress = None;
            s.question = None;
            s.window_open = false;
            // A failed or untrusted download is reported and nothing runs.
            if p.ok {
                s.install_pending = true;
            } else {
                s.notice = Some(Notice::Failed(p.message.unwrap_or_default()));
            }
        })
    }
}

/// Opens the release page of the question on screen (the changelog link of the update window).
pub struct OpenChangelog;

impl Command for OpenChangelog {
    const ID: &'static str = "update.open_changelog";
    type Params = serde_json::Value;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.update.open_changelog")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<bool, CommandError> {
        // The page is the one of the question on screen (also while the download runs); the UI supplies no URL.
        let Some(question) = ctx.read::<UpdateState>()?.question.clone() else {
            return Ok(false);
        };
        let deps = env(ctx)?;
        let url = question.info.release_url;
        ctx.effect(Effect {
            name: "update.open_changelog",
            run: Box::new(move |_env| {
                // A launcher that refuses is a quiet no-op.
                let _ = deps.launcher.open_url(&url);
                None
            }),
            failure: None,
        });
        Ok(true)
    }
}

/// The About window's quiet check: the result only, no question.
pub struct ProbeNow;

impl Command for ProbeNow {
    const ID: &'static str = "update.probe";
    type Params = serde_json::Value;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.update.probe")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<bool, CommandError> {
        let s = ctx.read::<UpdateState>()?.clone();
        // The policy hides the About update panel entirely: no feed request at all.
        if s.policy_disabled {
            ctx.write::<UpdateState, _>(|s| s.probe = Some(Probe::Disabled))?;
            return Ok(false);
        }
        ask_feed(ctx, s.channel, "update.probed", false)?;
        Ok(true)
    }
}

/// The probe's feed answered.
pub struct Probed;

impl Command for Probed {
    const ID: &'static str = "update.probed";
    type Params = CheckedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.update.probed")
    }

    fn run(ctx: &mut Ctx, p: CheckedParams) -> Result<(), CommandError> {
        // The probe's result decides what About offers.
        ctx.write::<UpdateState, _>(|s| match p.result {
            // Remember the update so the About link can offer it without asking the feed again.
            UpdateCheck::UpdateAvailable(info) => {
                s.found = Some(info);
                s.probe = Some(Probe::Available);
            }
            UpdateCheck::UpToDate => {
                s.found = None;
                s.probe = Some(Probe::UpToDate);
            }
            UpdateCheck::Failed(_) => {
                s.found = None;
                s.probe = Some(Probe::Failed);
            }
        })
    }
}

/// "A newer version is available" in About: asks about the update the last probe found.
pub struct OfferFound;

impl Command for OfferFound {
    const ID: &'static str = "update.offer_found";
    type Params = serde_json::Value;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.update.offer_found")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<bool, CommandError> {
        let s = ctx.read::<UpdateState>()?.clone();
        // Nothing found, or the question is already on screen.
        let Some(info) = s.found else {
            return Ok(false);
        };
        // A question already on screen is not asked twice.
        if s.window_open {
            // Nothing to open.
            return Ok(false);
        }
        ctx.write::<UpdateState, _>(|s| open_question(s, info))?;
        Ok(true)
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Settings and the hourly timer.
    ins.command::<Configure>()?;
    ins.command::<Tick>()?;
    // Checks and their answers.
    ins.command::<Check>()?;
    ins.command::<Checked>()?;
    // The question and the install.
    ins.command::<Answer>()?;
    ins.command::<Staged>()?;
    ins.command::<OpenChangelog>()?;
    // The About window.
    ins.command::<ProbeNow>()?;
    ins.command::<Probed>()?;
    ins.command::<OfferFound>()
}
