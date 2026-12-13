//! Commands of the video trimmer and the FFmpeg jobs behind them.

use super::{TrimmerEnv, TrimmerEnvData, TrimmerState, TrimmerStatus};
use crate::handles::{RunError, exists, last_error_line, log_of, probe, run_ffmpeg};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_kernel::effects::Effect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_tools_data::video::{
    TrimRefusal, TrimSelection, build_trim_command, check_trim, clamp_selection, format_trim_time,
    parse_trim_time, trim_output_suggestion, trim_status_after, trim_temporary_name,
};

/// The shortest selection the window keeps (`clampSelection` default of the `$TS` model).
const MIN_LENGTH: f64 = 0.001;
/// Refusal key of a declined FFmpeg download (`ToolResult.refusal`).
const REFUSAL_FFMPEG: &str = "ffmpeg";
/// Refusal key of a stopped cut.
const REFUSAL_CANCELLED: &str = "cancelled";

/// Metadata of a command any origin but events may run.
fn meta(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// Metadata of a command only a finished job sends.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// For commands without parameters.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// Registers every command of the trimmer.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Opening a video: the request and the probe answer.
    ins.command::<Open>()?;
    ins.command::<Opened>()?;
    ins.command::<OpenWindow>()?;
    // The window's fields.
    ins.command::<Select>()?;
    ins.command::<SetTime>()?;
    ins.command::<SetPrecise>()?;
    ins.command::<SetOutput>()?;
    // Cutting: start, stop and the job answer.
    ins.command::<Start>()?;
    ins.command::<Cancel>()?;
    ins.command::<Finished>()?;
    Ok(())
}

/// The handles of the feature.
fn env(ctx: &Ctx) -> Result<Arc<TrimmerEnvData>, CommandError> {
    Ok(Arc::clone(&ctx.read::<TrimmerEnv>()?.0))
}

/// The state, copied.
fn state(ctx: &Ctx) -> Result<TrimmerState, CommandError> {
    Ok(ctx.read::<TrimmerState>()?.clone())
}

/// Writes a selection into the state with the matching texts.
fn put_selection(s: &mut TrimmerState, selection: TrimSelection) {
    s.start = selection.start;
    s.end = selection.end;
    s.start_text = format_trim_time(selection.start);
    s.end_text = format_trim_time(selection.end);
}

/// Parameters of `video_trimmer.open_window`; a job carries more members than these, and they are ignored.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenWindowParams {
    /// The video the job was started with; none opens the window empty.
    pub file: Option<String>,
}

/// Counts a request to open the window (`VideoTrimmer` job) and loads the video the job carries.
pub struct OpenWindow;

impl Command for OpenWindow {
    const ID: &'static str = "video_trimmer.open_window";
    type Params = OpenWindowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.open_window")
    }

    fn run(ctx: &mut Ctx, p: OpenWindowParams) -> Result<(), CommandError> {
        ctx.write::<TrimmerState, _>(|s| s.window_opens = s.window_opens.saturating_add(1))?;
        // A job without a file (a hotkey) opens the window empty
        let Some(path) = p.file.filter(|f| !f.is_empty()) else {
            return Ok(());
        };
        // A path that cannot name a video is a bad request, as for the task menu's open
        check_path(&path)?;
        // A cut in progress keeps its video: the window still opens, the new file is not loaded over it
        if state(ctx)?.running {
            return Ok(());
        }
        // Original: `VideoTrimmerForm` with the job's input; the same load as the task menu's Trim video
        begin_open(ctx, path)
    }
}

/// Refuses a path that is empty or holds a NUL byte (it would cut the path short in C APIs).
fn check_path(path: &str) -> Result<(), CommandError> {
    // No path, no video.
    if path.is_empty() || path.contains('\0') {
        return Err(CommandError::InvalidParams("path".to_owned()));
    }
    Ok(())
}

/// Parameters of `video_trimmer.open`.
#[derive(Deserialize, Serialize)]
pub struct OpenParams {
    /// The video to read.
    pub path: String,
}

/// Reads the details of a video; the answer is `video_trimmer.opened`.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "video_trimmer.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        check_path(&p.path)?;
        // A cut in progress keeps its video.
        if state(ctx)?.running {
            return Err(CommandError::InvalidParams("running".to_owned()));
        }
        begin_open(ctx, p.path)
    }
}

/// Starts reading `path` (already checked): the probe job answers with `video_trimmer.opened`. Shared by the open
/// command and the window job that carries a file.
fn begin_open(ctx: &mut Ctx, path: String) -> Result<(), CommandError> {
    let env = env(ctx)?;
    let generation = state(ctx)?.generation.saturating_add(1);
    ctx.write::<TrimmerState, _>(|s| s.generation = generation)?;
    let answer = move |duration_ms: Option<u64>, error: Option<&str>, path: &str| CommandRequest {
        id: "video_trimmer.opened".into(),
        params: json!({ "generation": generation, "path": path, "durationMs": duration_ms, "error": error }),
    };
    let failed = answer(None, Some("unreadable"), "");
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: Some(JobKey("video_trimmer.probe".to_owned())),
        group: None,
        name: "video_trimmer.probe",
        // The answer is one of four cases, each with its own text.
        run: Box::new(move |_job| match probe(&env.deps, &path) {
            // Readable media: its length.
            Ok(Some(info)) => answer(Some(info.duration_ms), None, &path),
            // FFmpeg ran but the file is not media.
            Ok(None) => answer(None, Some("unreadable"), &path),
            // The download was declined.
            Err(RunError::NoFfmpeg) => answer(None, Some(REFUSAL_FFMPEG), &path),
            // FFmpeg could not be started.
            Err(RunError::Spawn(_)) => answer(None, Some("unreadable"), &path),
        }),
        failure: failed,
    });
    Ok(())
}

/// The probe answer.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedParams {
    /// The open request it answers.
    pub generation: u64,
    /// The video.
    pub path: String,
    /// Length in milliseconds when the file was readable.
    #[serde(default)]
    pub duration_ms: Option<u64>,
    /// `unreadable` or `ffmpeg` when it was not.
    #[serde(default)]
    pub error: Option<String>,
}

/// Shows the video: the full range selected and the suggested output.
pub struct Opened;

impl Command for Opened {
    const ID: &'static str = "video_trimmer.opened";
    type Params = OpenedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.video_trimmer.opened")
    }

    fn run(ctx: &mut Ctx, p: OpenedParams) -> Result<(), CommandError> {
        // The answer to an older open is dropped.
        if state(ctx)?.generation != p.generation {
            return Ok(());
        }
        ctx.write::<TrimmerState, _>(|s| {
            // A readable video with a length can be cut.
            if let Some(ms) = p.duration_ms.filter(|ms| *ms > 0) {
                let duration = ms as f64 / 1000.0;
                s.suggested_output = trim_output_suggestion(&p.path, s.precise);
                s.output = s.suggested_output.clone();
                s.input = Some(p.path.clone());
                s.opened = true;
                s.duration = duration;
                put_selection(
                    s,
                    TrimSelection {
                        start: 0.0,
                        end: duration,
                    },
                );
                s.percent = 0.0;
                s.status = TrimmerStatus::Idle;
                // Done: the failure branch below is for the other case.
                return;
            }
            // Not readable: the old video stays and the status says why.
            s.status = if p.error.as_deref() == Some(REFUSAL_FFMPEG) {
                TrimmerStatus::NoFfmpeg
            } else {
                TrimmerStatus::Failed {
                    message: "The video could not be read.".to_owned(),
                }
            };
        })
    }
}

/// Parameters of `video_trimmer.select`.
#[derive(Deserialize, Serialize)]
pub struct SelectParams {
    /// New start in seconds.
    #[serde(default)]
    pub start: Option<f64>,
    /// New end in seconds.
    #[serde(default)]
    pub end: Option<f64>,
}

/// Moves the selection, kept inside the video.
pub struct Select;

impl Command for Select {
    const ID: &'static str = "video_trimmer.select";
    type Params = SelectParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.select")
    }

    fn run(ctx: &mut Ctx, p: SelectParams) -> Result<(), CommandError> {
        let s = state(ctx)?;
        // Nothing to select before a video is open.
        if !s.opened {
            return Err(CommandError::InvalidParams("no video".to_owned()));
        }
        // Times that are not numbers are refused before anything changes.
        if p.start.is_some_and(|v| !v.is_finite()) || p.end.is_some_and(|v| !v.is_finite()) {
            return Err(CommandError::InvalidParams("time".to_owned()));
        }
        let wanted = TrimSelection {
            start: p.start.unwrap_or(s.start),
            end: p.end.unwrap_or(s.end),
        };
        let clamped = clamp_selection(wanted, s.duration, MIN_LENGTH);
        ctx.write::<TrimmerState, _>(|s| put_selection(s, clamped))
    }
}

/// Which time field a text belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeField {
    /// The start field.
    Start,
    /// The end field.
    End,
}

/// Parameters of `video_trimmer.set_time`.
#[derive(Deserialize, Serialize)]
pub struct SetTimeParams {
    /// The field.
    pub field: TimeField,
    /// What the user typed.
    pub text: String,
}

/// The answer of `video_trimmer.set_time`.
#[derive(Serialize)]
pub struct TimeSet {
    /// The text was a time and was taken; otherwise the field went back to its last good value.
    pub accepted: bool,
}

/// Commits a typed time.
pub struct SetTime;

impl Command for SetTime {
    const ID: &'static str = "video_trimmer.set_time";
    type Params = SetTimeParams;
    type Output = TimeSet;

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.set_time")
    }

    fn run(ctx: &mut Ctx, p: SetTimeParams) -> Result<TimeSet, CommandError> {
        let s = state(ctx)?;
        // Nothing to edit before a video is open.
        if !s.opened {
            return Err(CommandError::InvalidParams("no video".to_owned()));
        }
        // A text that is not a time puts the last good value back.
        let Some(seconds) = parse_trim_time(&p.text) else {
            ctx.write::<TrimmerState, _>(|s| {
                put_selection(
                    s,
                    TrimSelection {
                        start: s.start,
                        end: s.end,
                    },
                )
            })?;
            // The field shows its last good value again.
            return Ok(TimeSet { accepted: false });
        };
        // The edited side moves; the other keeps its value.
        let wanted = match p.field {
            TimeField::Start => TrimSelection {
                start: seconds,
                end: s.end,
            },
            TimeField::End => TrimSelection {
                start: s.start,
                end: seconds,
            },
        };
        let clamped = clamp_selection(wanted, s.duration, MIN_LENGTH);
        ctx.write::<TrimmerState, _>(|s| put_selection(s, clamped))?;
        Ok(TimeSet { accepted: true })
    }
}

/// Parameters of `video_trimmer.set_precise`.
#[derive(Deserialize, Serialize)]
pub struct PreciseParams {
    /// Re-encode for a frame-accurate cut.
    pub precise: bool,
}

/// Switches between the stream copy and the precise cut.
pub struct SetPrecise;

impl Command for SetPrecise {
    const ID: &'static str = "video_trimmer.set_precise";
    type Params = PreciseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.set_precise")
    }

    fn run(ctx: &mut Ctx, p: PreciseParams) -> Result<(), CommandError> {
        ctx.write::<TrimmerState, _>(|s| {
            s.precise = p.precise;
            // The container follows the mode, but a name the user typed is kept.
            if let Some(input) = s.input.clone() {
                // Only an untouched suggestion is replaced.
                if s.output == s.suggested_output {
                    s.suggested_output = trim_output_suggestion(&input, p.precise);
                    s.output = s.suggested_output.clone();
                }
            }
        })
    }
}

/// Parameters of `video_trimmer.set_output`.
#[derive(Deserialize, Serialize)]
pub struct OutputParams {
    /// Where the cut goes.
    pub path: String,
}

/// Sets the output file.
pub struct SetOutput;

impl Command for SetOutput {
    const ID: &'static str = "video_trimmer.set_output";
    type Params = OutputParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.set_output")
    }

    fn run(ctx: &mut Ctx, p: OutputParams) -> Result<(), CommandError> {
        // A path with a NUL byte can never be opened.
        if p.path.contains('\0') {
            return Err(CommandError::InvalidParams("path".to_owned()));
        }
        ctx.write::<TrimmerState, _>(|s| s.output = p.path)
    }
}

/// The answer of `video_trimmer.start`.
#[derive(Serialize)]
pub struct Started {
    /// The cut was requested; a refusal shows in the status instead.
    pub started: bool,
}

/// Text of a refusal of the cut (the `$TS` service reports the key itself).
fn refusal_key(refusal: TrimRefusal) -> &'static str {
    match refusal {
        TrimRefusal::Range => "range",
        TrimRefusal::SourceOverwrite => "source-overwrite",
        TrimRefusal::OutputExtension => "output-extension",
    }
}

/// What a cut job reports.
struct CutOutcome {
    ok: bool,
    message: Option<String>,
    refusal: Option<String>,
}

impl CutOutcome {
    fn failed(message: &str, refusal: Option<&str>) -> Self {
        Self {
            ok: false,
            message: Some(message.to_owned()),
            refusal: refusal.map(str::to_owned),
        }
    }
}

/// Everything one cut needs.
struct CutJob {
    input: String,
    output: String,
    start: f64,
    end: f64,
    precise: bool,
    id: String,
    generation: u64,
}

/// The `trim` of the `$TS` video tools service: probe, refuse, cut into a hidden temporary file, move it into place.
fn cut(env: &TrimmerEnvData, job: &CutJob) -> CutOutcome {
    // 1. The length is read again so the range is checked against the real file.
    let info = match probe(&env.deps, &job.input) {
        Ok(Some(info)) => info,
        // Not media: nothing to cut.
        Ok(None) | Err(RunError::Spawn(_)) => {
            // Report it as unreadable.
            return CutOutcome::failed("The video could not be read.", None);
        }
        // The download was declined.
        Err(RunError::NoFfmpeg) => {
            // Refusal key `ffmpeg` lets the window offer the download.
            return CutOutcome::failed("FFmpeg is not available.", Some(REFUSAL_FFMPEG));
        }
    };
    // 2. A range or name FFmpeg cannot honour is refused before anything runs.
    let duration = info.duration_ms as f64 / 1000.0;
    // The refusal key is also its message.
    if let Some(refusal) = check_trim(&job.input, &job.output, job.start, job.end, duration, job.precise) {
        // Nothing has run yet.
        return CutOutcome::failed(refusal_key(refusal), Some(refusal_key(refusal)));
    }
    // 3. The cut goes to a hidden file next to the output; an existing output is never replaced.
    let extension = job
        .output
        .rfind('.')
        .map_or("", |dot| job.output.get(dot..).unwrap_or(""));
    let temporary = Path::new(&job.output)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(trim_temporary_name(&job.id, extension));
    // An existing output is never replaced.
    if exists(&env.deps.fs, &job.output) {
        // Nothing was written yet.
        return CutOutcome::failed("The output file already exists.", None);
    }
    let temporary_text = temporary.to_string_lossy().into_owned();
    let args = build_trim_command(&job.input, &temporary_text, job.start, job.end, job.precise);
    let result = run_ffmpeg(&env.deps, args);
    // 4. A stop (or any failure) removes the temporary file and reports why.
    let stopped = env.stopped.load(Ordering::Acquire) >= job.generation;
    // The run's end decides: clean exit, other exit or no process.
    match result {
        // FFmpeg ended cleanly and nobody stopped the run: go on.
        Ok(output) if output.code == Some(0) && !stopped => {}
        Ok(output) => {
            // The temporary file may not exist; that is fine.
            let _ = env.deps.fs.delete(&temporary);
            // A stop wins over FFmpeg's own error; otherwise its last error line is the message.
            return if stopped {
                CutOutcome::failed("The trim was stopped.", Some(REFUSAL_CANCELLED))
            } else {
                CutOutcome::failed(&last_error_line(&log_of(&output)), None)
            };
        }
        Err(RunError::NoFfmpeg) => {
            // The download was declined between the probe and the cut.
            return CutOutcome::failed("FFmpeg is not available.", Some(REFUSAL_FFMPEG));
        }
        Err(RunError::Spawn(message)) => {
            // The temporary file may not exist; that is fine.
            let _ = env.deps.fs.delete(&temporary);
            // The process could not be started or waited for.
            return CutOutcome::failed(&message, None);
        }
    }
    // 5. Move the cut into place.
    if let Err(error) = env.deps.fs.rename(&temporary, Path::new(&job.output)) {
        // The temporary file may be left over after a failed rename.
        let _ = env.deps.fs.delete(&temporary);
        // The move failed: say why.
        return CutOutcome::failed(&error.to_string(), None);
    }
    CutOutcome {
        ok: true,
        message: None,
        refusal: None,
    }
}

/// Starts the cut.
pub struct Start;

impl Command for Start {
    const ID: &'static str = "video_trimmer.start";
    type Params = NoParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.start")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Started, CommandError> {
        let s = state(ctx)?;
        let env = env(ctx)?;
        // Only one cut at a time, and only for an open video.
        let Some(input) = s.input.clone().filter(|_| s.opened && !s.running) else {
            return Ok(Started { started: false });
        };
        // The refusals the window can see are shown at once, before any process starts.
        if let Some(refusal) = check_trim(&input, &s.output, s.start, s.end, s.duration, s.precise) {
            let key = refusal_key(refusal);
            ctx.write::<TrimmerState, _>(|s| {
                s.status = trim_status_after(false, None, Some(key), Some(key)).into()
            })?;
            // Refused: nothing starts.
            return Ok(Started { started: false });
        }
        let generation = s.generation.saturating_add(1);
        ctx.write::<TrimmerState, _>(|s| {
            s.generation = generation;
            s.running = true;
            s.percent = 0.0;
            s.status = TrimmerStatus::Saving;
        })?;
        let job = CutJob {
            input,
            output: s.output.clone(),
            start: s.start,
            end: s.end,
            precise: s.precise,
            id: generation.to_string(),
            generation,
        };
        let answer = move |o: CutOutcome, output: &str| CommandRequest {
            id: "video_trimmer.finished".into(),
            params: json!({
                "generation": generation, "ok": o.ok, "output": output,
                "message": o.message, "refusal": o.refusal,
            }),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("video_trimmer.cut".to_owned())),
            group: None,
            name: "video_trimmer.cut",
            run: Box::new(move |_job| {
                let outcome = cut(&env, &job);
                answer(outcome, &job.output)
            }),
            failure: CommandRequest {
                id: "video_trimmer.finished".into(),
                params: json!({ "generation": generation, "ok": false, "message": "The trim failed.", "refusal": null }),
            },
        });
        Ok(Started { started: true })
    }
}

/// The answer of `video_trimmer.cancel`.
#[derive(Serialize)]
pub struct Cancelled {
    /// A cut was running and is now stopped.
    pub cancelled: bool,
}

/// Stops the running cut.
pub struct Cancel;

impl Command for Cancel {
    const ID: &'static str = "video_trimmer.cancel";
    type Params = NoParams;
    type Output = Cancelled;

    fn metadata() -> CommandMeta {
        meta("cmd.video_trimmer.cancel")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Cancelled, CommandError> {
        let s = state(ctx)?;
        // Nothing to stop.
        if !s.running {
            return Ok(Cancelled { cancelled: false });
        }
        let env = env(ctx)?;
        let generation = s.generation;
        // The job looks at this mark when FFmpeg ends and then drops its result and temporary file.
        ctx.effect(Effect {
            name: "video_trimmer.stop",
            run: Box::new(move |_env| {
                env.stopped.fetch_max(generation, Ordering::AcqRel);
                None
            }),
            failure: None,
        });
        ctx.write::<TrimmerState, _>(|s| {
            s.running = false;
            s.status = trim_status_after(false, None, None, Some(REFUSAL_CANCELLED)).into();
        })?;
        Ok(Cancelled { cancelled: true })
    }
}

/// The job answer.
#[derive(Deserialize, Serialize)]
pub struct FinishedParams {
    /// The start it answers.
    pub generation: u64,
    /// The file is in place.
    pub ok: bool,
    /// The output path.
    #[serde(default)]
    pub output: Option<String>,
    /// Why not.
    #[serde(default)]
    pub message: Option<String>,
    /// `cancelled`, `ffmpeg` or a refusal key.
    #[serde(default)]
    pub refusal: Option<String>,
}

/// Ends the cut: shows the status.
pub struct Finished;

impl Command for Finished {
    const ID: &'static str = "video_trimmer.finished";
    type Params = FinishedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.video_trimmer.finished")
    }

    fn run(ctx: &mut Ctx, p: FinishedParams) -> Result<(), CommandError> {
        let s = state(ctx)?;
        // The answer of a stopped or older cut is dropped (a stop already showed its status).
        if !s.running || s.generation != p.generation {
            return Ok(());
        }
        ctx.write::<TrimmerState, _>(|s| {
            s.running = false;
            // A finished cut is at 100 %.
            s.percent = if p.ok { 100.0 } else { s.percent };
            s.status = trim_status_after(
                p.ok,
                p.output.as_deref(),
                p.message.as_deref(),
                p.refusal.as_deref(),
            )
            .into();
        })
    }
}
