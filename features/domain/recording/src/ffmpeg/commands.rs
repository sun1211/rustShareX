//! The `ffmpeg.*` commands (architect §7.1): check, ensure (the prompt loop as a state machine), answer, download,
//! cancel, configure and the update check. Jobs do the blocking work; completions are job-only commands.
//!
//! Original: `FFmpegOptions`, `FFmpegDownloader`, `FFmpegUpdateChecker`. Ported from: `$TS packages/core/src/
//! services/ffmpeg-service.ts` (`check`, `useCustomPath`, `download`, `ensure`).

use crate::ffmpeg::install::{InstallFailure, install};
use crate::ffmpeg::locate::{FfmpegStatus, problem_text};
use crate::ffmpeg::source::source_for;
use crate::ffmpeg::state::{
    DownloadOffer, FfmpegDeps, FfmpegEnv, FfmpegSettings, FfmpegState, Phase, UpdateInfo,
};
use crate::ffmpeg::update::{RELEASE_FEED_URL, is_newer, parse_release};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::message::message;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer, ReadView};
use sx_platform::net::{HttpOptions, HttpRequest};

/// Longest custom path accepted.
pub const MAX_PATH_CHARS: usize = 4096;

/// Metadata of a completion command, which only jobs send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// The platform pieces, from the never-written env slice.
fn deps(ctx: &Ctx) -> Result<Arc<FfmpegDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<FfmpegEnv>()?.0))
}

/// Refuses a path that is too long or holds a NUL byte.
fn check_path(path: &str) -> Result<(), CommandError> {
    // Too long is junk
    if path.chars().count() > MAX_PATH_CHARS {
        return Err(CommandError::InvalidParams("path too long".to_owned()));
    }
    // A NUL cannot be part of any path and would truncate it in C APIs
    if path.contains('\0') {
        return Err(CommandError::InvalidParams("path contains NUL".to_owned()));
    }
    Ok(())
}

/// The key of the problem a status shows in the prompt; `None` for a ready one.
fn problem_key(status: &FfmpegStatus) -> Option<&'static str> {
    match status {
        FfmpegStatus::Ready { .. } => None,
        FfmpegStatus::Missing => Some("ffmpeg.problem.missing"),
        FfmpegStatus::Unusable { .. } => Some("ffmpeg.problem.unusable"),
    }
}

/// The offer the prompt shows for this system.
fn offer_of(deps: &FfmpegDeps) -> Option<DownloadOffer> {
    source_for(deps.os, deps.arch).map(|s| DownloadOffer {
        provider: s.provider,
        size_mb: s.size_mb,
        license: s.license,
    })
}

/// Starts the check job. `ensure` makes a failed check open the prompt; `after_choice` shows "missing" as a problem
/// too (the first prompt only names an unusable file).
fn start_check(ctx: &mut Ctx, ensure: bool, after_choice: bool) -> Result<(), CommandError> {
    let deps = deps(ctx)?;
    let settings = ctx.read::<FfmpegSettings>()?.clone();
    let last = ctx.read::<FfmpegState>()?.status.clone();
    let generation = ctx.write::<FfmpegState, _>(|s| {
        s.generation += 1;
        s.phase = Phase::Checking;
        s.generation
    })?;
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: Some(JobKey("ffmpeg.check".to_owned())),
        group: None,
        name: "ffmpeg.check",
        run: Box::new(move |_env| {
            let locator = deps.locator();
            // A known-good copy is not probed again unless it went away
            let status = match &last {
                Some(known) => locator.still_ready(known, settings.override_path, &settings.cli_path),
                None => locator.check(settings.override_path, &settings.cli_path),
            };
            checked_request(generation, ensure, after_choice, &status)
        }),
        failure: checked_request(generation, ensure, after_choice, &FfmpegStatus::Missing),
    });
    Ok(())
}

fn checked_request(
    generation: u64,
    ensure: bool,
    after_choice: bool,
    status: &FfmpegStatus,
) -> CommandRequest {
    CommandRequest {
        id: "ffmpeg.checked".into(),
        params: json!({ "generation": generation, "ensure": ensure, "afterChoice": after_choice, "status": status }),
    }
}

/// No parameters.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// Sets the custom path (`FFmpegOptions.OverrideCLIPath` and `CLIPath`).
pub struct Configure;

/// Parameters of [`Configure`].
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// Use the custom path first.
    pub override_path: bool,
    /// The custom path.
    pub cli_path: String,
}

impl Command for Configure {
    const ID: &'static str = "ffmpeg.configure";
    type Params = ConfigureParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<(), CommandError> {
        check_path(&p.cli_path)?;
        ctx.write::<FfmpegSettings, _>(|s| {
            s.override_path = p.override_path;
            s.cli_path = p.cli_path;
        })
    }
}

/// Looks for FFmpeg and reports the status; opens no prompt.
pub struct Check;

impl Command for Check {
    const ID: &'static str = "ffmpeg.check";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.check")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        start_check(ctx, false, false)
    }
}

/// Starts the check that opens the prompt when FFmpeg is missing (what `ffmpeg.ensure` does).
pub(crate) fn ensure(ctx: &mut Ctx) -> Result<(), CommandError> {
    start_check(ctx, true, false)
}

/// Finds FFmpeg or opens the prompt (download, choose a file, cancel).
pub struct Ensure;

impl Command for Ensure {
    const ID: &'static str = "ffmpeg.ensure";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.ensure")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        start_check(ctx, true, false)
    }
}

/// The result of a check job.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckedParams {
    /// Generation the check was started with.
    pub generation: u64,
    /// Open the prompt when FFmpeg is not ready.
    pub ensure: bool,
    /// The check followed a chosen file: "missing" is a problem too.
    pub after_choice: bool,
    /// What was found.
    pub status: FfmpegStatus,
}

/// Records a check result.
pub struct Checked;

impl Command for Checked {
    const ID: &'static str = "ffmpeg.checked";
    type Params = CheckedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.ffmpeg.checked")
    }

    fn run(ctx: &mut Ctx, p: CheckedParams) -> Result<(), CommandError> {
        let deps = deps(ctx)?;
        let offer = offer_of(&deps);
        ctx.write::<FfmpegState, _>(|s| {
            // An older check answered late: drop it
            if p.generation != s.generation {
                return;
            }
            let ready = matches!(p.status, FfmpegStatus::Ready { .. });
            let key = problem_key(&p.status);
            let detail = problem_text(&p.status);
            s.set_status(p.status);
            // Ready ends the flow; a failed ensure opens the prompt; a failed plain check just goes idle
            if ready {
                s.phase = Phase::Ready;
                s.problem = None;
                s.problem_detail = None;
            } else if p.ensure {
                s.phase = Phase::Prompting;
                // The first prompt only names an unusable file; after a choice every problem is named
                let shown = key.filter(|k| p.after_choice || *k == "ffmpeg.problem.unusable");
                s.problem = shown.map(str::to_owned);
                s.problem_detail = shown.map(|_| detail);
                s.offer = offer;
            } else {
                s.phase = Phase::Idle;
            }
        })
    }
}

/// What the user chose in the prompt.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// Download FFmpeg.
    Download,
    /// Use a file the user picked.
    Choose,
    /// Give up.
    Cancel,
}

/// Parameters of [`Answer`].
#[derive(Deserialize, Serialize)]
pub struct AnswerParams {
    /// The choice.
    pub choice: Choice,
    /// The picked file; `None` when the file dialog was cancelled.
    pub path: Option<String>,
}

/// Answers the prompt.
pub struct Answer;

/// The reason key when no prompt is open.
const NOT_PROMPTING: &str = "ffmpeg.not_prompting";

impl Command for Answer {
    const ID: &'static str = "ffmpeg.answer";
    type Params = AnswerParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.answer")
    }

    fn enabled(view: &ReadView, _p: &AnswerParams) -> Result<(), sx_contracts::message::Message> {
        // Only an open prompt can be answered
        match view.get::<FfmpegState>() {
            Some(s) if s.phase == Phase::Prompting => Ok(()),
            Some(_) | None => Err(message(NOT_PROMPTING)),
        }
    }

    fn run(ctx: &mut Ctx, p: AnswerParams) -> Result<(), CommandError> {
        // The command may be sent without the UI's enabled check
        if ctx.read::<FfmpegState>()?.phase != Phase::Prompting {
            return Err(CommandError::Disabled(message(NOT_PROMPTING)));
        }
        // Each choice is one branch of the prompt
        match p.choice {
            Choice::Cancel => ctx.write::<FfmpegState, _>(|s| {
                s.phase = Phase::GaveUp;
                s.problem = None;
                s.problem_detail = None;
            }),
            // A picked file is validated and checked; no file means the dialog was cancelled
            Choice::Choose => match p.path.filter(|path| !path.is_empty()) {
                // A cancelled file dialog asks again: the prompt stays as it is
                None => Ok(()),
                Some(path) => {
                    check_path(&path)?;
                    ctx.write::<FfmpegSettings, _>(|s| {
                        s.override_path = true;
                        s.cli_path = path;
                    })?;
                    start_check(ctx, true, true)
                }
            },
            Choice::Download => {
                // No build for this system: say so and ask again
                if source_for(deps(ctx)?.os, deps(ctx)?.arch).is_none() {
                    return ctx.write::<FfmpegState, _>(|s| {
                        s.problem = Some("ffmpeg.problem.unsupported".to_owned());
                        s.problem_detail = Some(InstallFailure::Unsupported.message());
                    });
                }
                start_download(ctx)
            }
        }
    }
}

/// Starts the download job; the state must not already be downloading.
fn start_download(ctx: &mut Ctx) -> Result<(), CommandError> {
    let deps = deps(ctx)?;
    // No build for this system: nothing to start
    let Some(source) = source_for(deps.os, deps.arch) else {
        return Err(CommandError::Disabled(message("ffmpeg.problem.unsupported")));
    };
    // One download at a time
    if ctx.read::<FfmpegState>()?.phase == Phase::Downloading {
        return Err(CommandError::Disabled(message("ffmpeg.downloading")));
    }
    let settings = ctx.read::<FfmpegSettings>()?.clone();
    let token = deps.new_download_token();
    let generation = ctx.write::<FfmpegState, _>(|s| {
        s.generation += 1;
        s.phase = Phase::Downloading;
        s.problem = None;
        s.problem_detail = None;
        s.generation
    })?;
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: Some(JobKey("ffmpeg.download".to_owned())),
        group: Some("ffmpeg.download".to_owned()),
        name: "ffmpeg.download",
        run: Box::new(move |env| {
            // The kernel's cancel (quit) and the window's cancel command both stop the download
            let either = Either(env.cancel, &token);
            let progress = |done: u64, total: Option<u64>| env.progress.set(done, total.unwrap_or(0));
            let result = install(
                &deps.install_deps(),
                &source,
                &deps.app_folder(),
                &deps.work_folder(),
                deps.max_download_bytes,
                &either,
                &progress,
            );
            // The install result decides what the completion carries
            match result {
                // Installed: check again like the original does, so the status is the real one
                Ok(_) => {
                    let status = deps.locator().check(settings.override_path, &settings.cli_path);
                    downloaded_request(generation, None, Some(&status))
                }
                Err(failure) => downloaded_request(generation, Some(failure.key()), None),
            }
        }),
        failure: downloaded_request(generation, Some("ffmpeg.failure.network"), None),
    });
    Ok(())
}

/// Either of two cancel tokens.
struct Either<'a>(&'a CancelToken, &'a CancelToken);

impl Cancel for Either<'_> {
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled() || self.1.is_cancelled()
    }
}

fn downloaded_request(
    generation: u64,
    failure: Option<&str>,
    status: Option<&FfmpegStatus>,
) -> CommandRequest {
    CommandRequest {
        id: "ffmpeg.downloaded".into(),
        params: json!({ "generation": generation, "failure": failure, "status": status }),
    }
}

/// Downloads and installs FFmpeg.
pub struct Download;

impl Command for Download {
    const ID: &'static str = "ffmpeg.download";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.download")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        start_download(ctx)
    }
}

/// The result of a download job.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedParams {
    /// Generation the download was started with.
    pub generation: u64,
    /// Translation key of the failure; `None` on success.
    pub failure: Option<String>,
    /// The check after a successful install.
    pub status: Option<FfmpegStatus>,
}

/// Records the end of a download.
pub struct Downloaded;

impl Command for Downloaded {
    const ID: &'static str = "ffmpeg.downloaded";
    type Params = DownloadedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.ffmpeg.downloaded")
    }

    fn run(ctx: &mut Ctx, p: DownloadedParams) -> Result<(), CommandError> {
        let deps = deps(ctx)?;
        let offer = offer_of(&deps);
        ctx.write::<FfmpegState, _>(|s| {
            // A newer check or download superseded this one
            if p.generation != s.generation {
                return;
            }
            s.offer = offer;
            // A failed download comes back in the next prompt with its reason
            if let Some(key) = p.failure {
                s.phase = Phase::Prompting;
                s.problem_detail = InstallFailure::from_key(&key).map(|f| f.message());
                s.problem = Some(key);
                // Nothing else to record for a failure
                return;
            }
            // Installed: the new check decides
            match p.status {
                Some(status) => {
                    let ready = matches!(status, FfmpegStatus::Ready { .. });
                    s.problem = problem_key(&status).map(str::to_owned);
                    s.problem_detail = (!ready).then(|| problem_text(&status));
                    s.set_status(status);
                    // A working copy ends the flow; anything else asks again
                    s.phase = if ready { Phase::Ready } else { Phase::Prompting };
                }
                // A completion without a status is a failed download
                None => {
                    s.phase = Phase::Prompting;
                    s.problem = Some("ffmpeg.failure.network".to_owned());
                }
            }
        })
    }
}

/// Stops the running download; its job ends as cancelled and the prompt comes back.
pub struct CancelDownload;

impl Command for CancelDownload {
    const ID: &'static str = "ffmpeg.cancel_download";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.cancel_download")
    }

    fn enabled(view: &ReadView, _p: &NoParams) -> Result<(), sx_contracts::message::Message> {
        // Only a running download can be stopped
        match view.get::<FfmpegState>() {
            Some(s) if s.phase == Phase::Downloading => Ok(()),
            Some(_) | None => Err(message("ffmpeg.not_downloading")),
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        // The command may be sent without the UI's enabled check
        if ctx.read::<FfmpegState>()?.phase != Phase::Downloading {
            return Err(CommandError::Disabled(message("ffmpeg.not_downloading")));
        }
        deps(ctx)?.current_download_token().cancel();
        Ok(())
    }
}

/// Reads the release feed of the original and compares it with the installed FFmpeg.
pub struct CheckUpdate;

impl Command for CheckUpdate {
    const ID: &'static str = "ffmpeg.check_update";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ffmpeg.check_update")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = deps(ctx)?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("ffmpeg.update".to_owned())),
            group: None,
            name: "ffmpeg.update",
            run: Box::new(move |env| {
                let request = HttpRequest {
                    method: "GET".to_owned(),
                    url: RELEASE_FEED_URL.to_owned(),
                    headers: vec![("Accept".to_owned(), "application/vnd.github+json".to_owned())],
                    body: Vec::new().into(),
                    timeout_ms: Some(30_000),
                    follow_redirects: true,
                };
                let options = HttpOptions {
                    on_upload_progress: None,
                    on_download_progress: None,
                    cancel: Some(env.cancel),
                    chunk_size: None,
                };
                // Any failure of the feed is one failed check, never a panic
                let release = match deps.http.request(&request, &options) {
                    Ok(r) if r.status == 200 => {
                        parse_release(&String::from_utf8_lossy(&r.body), deps.os, deps.arch)
                    }
                    Ok(_) | Err(_) => None,
                };
                // A parsed release or a failed check, both as a completion
                match release {
                    Some(r) => update_request(Some((&r.version, &r.url, r.prerelease))),
                    None => update_request(None),
                }
            }),
            failure: update_request(None),
        });
        Ok(())
    }
}

fn update_request(release: Option<(&String, &String, bool)>) -> CommandRequest {
    CommandRequest {
        id: "ffmpeg.update_checked".into(),
        params: match release {
            Some((version, url, prerelease)) => {
                json!({ "version": version, "url": url, "prerelease": prerelease })
            }
            None => json!({ "version": null, "url": null, "prerelease": false }),
        },
    }
}

/// The result of the update check.
#[derive(Deserialize, Serialize)]
pub struct UpdateCheckedParams {
    /// The newest version; `None` when the feed failed or has no asset for this system.
    pub version: Option<String>,
    /// The asset URL.
    pub url: Option<String>,
    /// Marked a prerelease.
    pub prerelease: bool,
}

/// Records the update check.
pub struct UpdateChecked;

impl Command for UpdateChecked {
    const ID: &'static str = "ffmpeg.update_checked";
    type Params = UpdateCheckedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.ffmpeg.update_checked")
    }

    fn run(ctx: &mut Ctx, p: UpdateCheckedParams) -> Result<(), CommandError> {
        // A complete answer updates the release; anything else records the failure
        ctx.write::<FfmpegState, _>(|s| match (p.version, p.url) {
            (Some(version), Some(url)) => {
                // A git build or an unknown version is never reported as outdated
                let available = s
                    .version
                    .as_deref()
                    .is_some_and(|installed| is_newer(installed, &version));
                s.update = Some(UpdateInfo {
                    version,
                    available,
                    prerelease: p.prerelease,
                    url,
                });
                s.last_error = None;
            }
            // The old answer stays; the failure shows as a key
            (None, _) | (_, None) => s.last_error = Some("ffmpeg.update.failed".to_owned()),
        })
    }
}

/// Registers the commands.
pub fn install_commands(ins: &mut Installer) -> Result<(), InstallError> {
    // Options and the check flow
    ins.command::<Configure>()?;
    ins.command::<Check>()?;
    ins.command::<Checked>()?;
    ins.command::<Ensure>()?;
    // The prompt and the download flow
    ins.command::<Answer>()?;
    ins.command::<Download>()?;
    ins.command::<Downloaded>()?;
    ins.command::<CancelDownload>()?;
    // The update check
    ins.command::<CheckUpdate>()?;
    ins.command::<UpdateChecked>()?;
    Ok(())
}
