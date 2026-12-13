//! Commands of the GIF trimmer and the GIF maker, and the jobs behind them.

use super::{GifEnv, GifEnvData, GifState, MakerStatusView, OpenedGif, TrimStatusView, folder_of};
use crate::handles::RasterError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_kernel::effects::Effect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_tools_data::gif::{
    ExportRefusal, FrameSelection, GifMakerError, GifMakerOptions, add_gif_images, check_gif_export,
    clamp_gif_delay, clamp_gif_repeat, copy_gif_range, frame_delay, gif_maker_status_after,
    gif_maker_temporary_name, gif_output_suggestion, gif_trim_status_after, move_gif_image,
    needs_visual_validation, remove_gif_image, select_from_times, selection_times, set_selection_end,
    set_selection_start, validate_gif_maker, whole_selection,
};

/// Refusal key of a stopped job.
const CANCELLED: &str = "cancelled";

/// Text of a refused cut (`REFUSAL_TEXT` of the `$TS` service).
pub fn refusal_text(refusal: ExportRefusal) -> &'static str {
    // One message per refusal, as the service words them.
    match refusal {
        ExportRefusal::Range => "Select at least one frame to save.",
        ExportRefusal::SourceOverwrite => {
            "Choose a different file name; the original GIF is never overwritten."
        }
        ExportRefusal::OutputExtension => "The output file must be a .gif file.",
        ExportRefusal::DependentFrame => {
            "This cut needs earlier frames and cannot be saved losslessly. Select Re-encode trim mode and save again."
        }
    }
}

/// Text of a refused maker setup (`MAKER_TEXT` of the `$TS` service).
pub fn maker_text(error: GifMakerError) -> &'static str {
    match error {
        GifMakerError::TooFewImages => "Add at least two images.",
        GifMakerError::DelayTooSmall => "The frame delay must be at least 10 ms.",
        GifMakerError::DelayTooLarge => "The frame delay must be at most 655350 ms.",
        GifMakerError::RepeatNegative => "The repeat count cannot be negative.",
        GifMakerError::RepeatTooLarge => "The repeat count must be at most 65535.",
    }
}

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

/// Registers every command of the GIF tools.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The trimmer: open, select, cut, stop.
    ins.command::<OpenWindow>()?;
    ins.command::<OpenMaker>()?;
    ins.command::<Open>()?;
    ins.command::<Opened>()?;
    ins.command::<SelectFrames>()?;
    ins.command::<SelectTimes>()?;
    ins.command::<SetReencode>()?;
    ins.command::<SetTrimOutput>()?;
    ins.command::<Trim>()?;
    ins.command::<TrimFinished>()?;
    ins.command::<CancelTrim>()?;
    // The maker: list, options, preview, create.
    ins.command::<AddImages>()?;
    ins.command::<RemoveImage>()?;
    ins.command::<MoveImage>()?;
    ins.command::<Configure>()?;
    ins.command::<SetMakerOutput>()?;
    ins.command::<Preview>()?;
    ins.command::<PreviewDone>()?;
    ins.command::<Create>()?;
    ins.command::<CreateFinished>()?;
    Ok(())
}

/// The handles.
fn env(ctx: &Ctx) -> Result<Arc<GifEnvData>, CommandError> {
    Ok(Arc::clone(&ctx.read::<GifEnv>()?.0))
}

/// The state, copied.
fn state(ctx: &Ctx) -> Result<GifState, CommandError> {
    Ok(ctx.read::<GifState>()?.clone())
}

/// A path the file system can take.
fn check_path(path: &str, name: &str) -> Result<(), CommandError> {
    // An empty path or one with a NUL byte can never be opened.
    if path.is_empty() || path.contains('\0') {
        // Refuse it by name.
        return Err(CommandError::InvalidParams(name.to_owned()));
    }
    Ok(())
}

/// Reads and parses a GIF, remembering it as the open one.
fn load(env: &GifEnvData, path: &str) -> Result<Arc<OpenedGif>, String> {
    // 1. The bytes; an unreadable file is "not a GIF" to the user.
    let bytes = env
        .fs
        .read(Path::new(path))
        .map_err(|_| super::NOT_A_GIF.to_owned())?;
    // 2. Parse; the structure errors carry the `$TS` messages.
    let opened = Arc::new(OpenedGif::read(path, bytes).map_err(str::to_owned)?);
    // 3. Remember it (a poisoned lock only loses the cache).
    if let Ok(mut slot) = env.opened.lock() {
        *slot = Some(Arc::clone(&opened));
    }
    Ok(opened)
}

/// Writes through a hidden temporary file next to the output, then moves it into place.
fn write_through(env: &GifEnvData, output: &str, bytes: &[u8], id: &str) -> Result<(), String> {
    let name = Path::new(output)
        .file_name()
        .map_or_else(|| output.to_owned(), |n| n.to_string_lossy().into_owned());
    let temporary: PathBuf = folder_of(output).join(gif_maker_temporary_name(&name, id));
    // The bytes land in the temporary file first, so a failure never leaves half a GIF at the output.
    env.fs
        .write_atomic(&temporary, bytes, false)
        .map_err(|e| e.to_string())?;
    // Then the move; a failed move removes the temporary file.
    env.fs.rename(&temporary, Path::new(output)).map_err(|e| {
        // The temporary file may not exist; that is fine.
        let _ = env.fs.delete(&temporary);
        e.to_string()
    })
}

/// What a trim or create job reports.
struct Outcome {
    ok: bool,
    message: Option<String>,
    refusal: Option<String>,
}

impl Outcome {
    fn done() -> Self {
        Self {
            ok: true,
            message: None,
            refusal: None,
        }
    }

    fn failed(message: &str, refusal: Option<&str>) -> Self {
        Self {
            ok: false,
            message: Some(message.to_owned()),
            refusal: refusal.map(str::to_owned),
        }
    }

    fn raster(error: RasterError) -> Self {
        Self::failed(&error.0, None)
    }
}

/// Parameters of `gif_tools.open_window`; a job carries more members than these, and they are ignored.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenWindowParams {
    /// The GIF the job was started with; none opens the window empty.
    pub file: Option<String>,
}

/// Counts a request to open the trimmer window (`AnimatedGifTrimmer` job) and loads the GIF the job carries.
pub struct OpenWindow;

impl Command for OpenWindow {
    const ID: &'static str = "gif_tools.open_window";
    type Params = OpenWindowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.open_window")
    }

    fn run(ctx: &mut Ctx, p: OpenWindowParams) -> Result<(), CommandError> {
        ctx.write::<GifState, _>(|s| s.window_opens = s.window_opens.saturating_add(1))?;
        // A job without a file (a hotkey) opens the window empty
        let Some(path) = p.file.filter(|f| !f.is_empty()) else {
            return Ok(());
        };
        // A path that cannot name a GIF is a bad request, as for the task menu's open
        check_path(&path, "path")?;
        // A cut in progress keeps its GIF: the window still opens, the new file is not loaded over it
        if state(ctx)?.trimming {
            return Ok(());
        }
        // Original: `AnimatedGifTrimmerForm` with the job's input; the same load as the task menu's Trim GIF
        begin_open(ctx, path)
    }
}

/// Counts a request to open the maker window (the AnimatedGifMaker tool).
pub struct OpenMaker;

impl Command for OpenMaker {
    const ID: &'static str = "gif_tools.open_maker";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.open_maker")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<GifState, _>(|s| s.maker_opens = s.maker_opens.saturating_add(1))
    }
}

/// Parameters of `gif_tools.open`.
#[derive(Deserialize, Serialize)]
pub struct OpenParams {
    /// The GIF to cut.
    pub path: String,
}

/// Reads a GIF; the answer is `gif_tools.opened`.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "gif_tools.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        check_path(&p.path, "path")?;
        // A cut in progress keeps its GIF.
        if state(ctx)?.trimming {
            return Err(CommandError::InvalidParams("running".to_owned()));
        }
        begin_open(ctx, p.path)
    }
}

/// Starts reading the GIF at `path` (already checked): the job answers with `gif_tools.opened`. Shared by the open
/// command and the window job that carries a file.
fn begin_open(ctx: &mut Ctx, path: String) -> Result<(), CommandError> {
    let env = env(ctx)?;
    let generation = state(ctx)?.generation.saturating_add(1);
    ctx.write::<GifState, _>(|s| s.generation = generation)?;
    let answer = move |path: &str, message: Option<String>| CommandRequest {
        id: "gif_tools.opened".into(),
        params: json!({ "generation": generation, "path": path, "message": message }),
    };
    let failed = answer("", Some(super::NOT_A_GIF.to_owned()));
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: Some(JobKey("gif_tools.open".to_owned())),
        group: None,
        name: "gif_tools.open",
        // The job reads the file; the answer carries the message when it failed.
        run: Box::new(move |_job| match load(&env, &path) {
            Ok(_) => answer(&path, None),
            Err(message) => answer(&path, Some(message)),
        }),
        failure: failed,
    });
    Ok(())
}

/// The open answer.
#[derive(Deserialize, Serialize)]
pub struct OpenedParams {
    /// The open it answers.
    pub generation: u64,
    /// The GIF.
    pub path: String,
    /// Why it could not be opened.
    #[serde(default)]
    pub message: Option<String>,
}

/// Shows the opened GIF with the whole animation selected.
pub struct Opened;

impl Command for Opened {
    const ID: &'static str = "gif_tools.opened";
    type Params = OpenedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.gif_tools.opened")
    }

    fn run(ctx: &mut Ctx, p: OpenedParams) -> Result<(), CommandError> {
        // The answer to an older open is dropped.
        if state(ctx)?.generation != p.generation {
            return Ok(());
        }
        let opened = env(ctx)?.opened.lock().ok().and_then(|o| o.clone());
        ctx.write::<GifState, _>(|s| {
            // The GIF that the job parsed, when it is the one asked for.
            if let (None, Some(o)) = (&p.message, opened.filter(|o| o.path == p.path)) {
                let all = whole_selection(&o.timeline);
                s.source = Some(p.path.clone());
                s.trim_output = String::new();
                s.opened = true;
                s.starts.clone_from(&o.timeline.starts);
                s.frame_count = o.timeline.frame_count;
                s.duration = o.timeline.duration;
                s.width = o.width;
                s.height = o.height;
                (s.first, s.end_exclusive) = (all.first, all.end_exclusive);
                s.percent = 0.0;
                s.trim_status = TrimStatusView::Idle;
                // Done: the failure branch below is for the other case.
                return;
            }
            // Not openable: the message is the status; an earlier GIF stays.
            s.trim_status = TrimStatusView::Failed {
                message: p.message.clone().unwrap_or_else(|| super::NOT_A_GIF.to_owned()),
            };
        })
    }
}

/// The selection of the open GIF, from the state.
fn selection_of(s: &GifState) -> FrameSelection {
    FrameSelection {
        first: s.first,
        end_exclusive: s.end_exclusive,
    }
}

/// Parameters of `gif_tools.select_frames`.
#[derive(Deserialize, Serialize)]
pub struct SelectFramesParams {
    /// New first frame.
    #[serde(default)]
    pub first: Option<usize>,
    /// New last frame (inclusive).
    #[serde(default)]
    pub last: Option<usize>,
}

/// Moves the selection by frames.
pub struct SelectFrames;

impl Command for SelectFrames {
    const ID: &'static str = "gif_tools.select_frames";
    type Params = SelectFramesParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.select_frames")
    }

    fn run(ctx: &mut Ctx, p: SelectFramesParams) -> Result<(), CommandError> {
        let s = state(ctx)?;
        // Nothing to select before a GIF is open.
        if !s.opened {
            return Err(CommandError::InvalidParams("no gif".to_owned()));
        }
        let mut selection = selection_of(&s);
        // Each given side moves; the other side is kept inside.
        if let Some(first) = p.first {
            selection = set_selection_start(selection, first, s.frame_count);
        }
        // Then the end, so both given sides apply in order.
        if let Some(last) = p.last {
            selection = set_selection_end(selection, last, s.frame_count);
        }
        ctx.write::<GifState, _>(|s| (s.first, s.end_exclusive) = (selection.first, selection.end_exclusive))
    }
}

/// Parameters of `gif_tools.select_times`.
#[derive(Deserialize, Serialize)]
pub struct SelectTimesParams {
    /// Start in seconds.
    pub start: f64,
    /// End in seconds.
    pub end: f64,
}

/// The answer of `gif_tools.select_times`: what the selection covers.
#[derive(Serialize)]
pub struct SelectedTimes {
    /// Start of the first kept frame in seconds.
    pub start: f64,
    /// End of the last kept frame in seconds.
    pub end: f64,
    /// Length in seconds.
    pub length: f64,
}

/// Moves the selection by times, snapping to frame boundaries.
pub struct SelectTimes;

impl Command for SelectTimes {
    const ID: &'static str = "gif_tools.select_times";
    type Params = SelectTimesParams;
    type Output = SelectedTimes;

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.select_times")
    }

    fn run(ctx: &mut Ctx, p: SelectTimesParams) -> Result<SelectedTimes, CommandError> {
        // Times that are not numbers are refused.
        if !p.start.is_finite() || !p.end.is_finite() {
            return Err(CommandError::InvalidParams("time".to_owned()));
        }
        let s = state(ctx)?;
        let opened = env(ctx)?.opened.lock().ok().and_then(|o| o.clone());
        // The timeline of the open GIF is needed.
        let (true, Some(opened)) = (s.opened, opened) else {
            return Err(CommandError::InvalidParams("no gif".to_owned()));
        };
        let selection = select_from_times(&opened.timeline, p.start, p.end);
        let times = selection_times(&opened.timeline, selection);
        ctx.write::<GifState, _>(|s| {
            (s.first, s.end_exclusive) = (selection.first, selection.end_exclusive)
        })?;
        Ok(SelectedTimes {
            start: times.start,
            end: times.end,
            length: times.length,
        })
    }
}

/// Parameters of `gif_tools.set_reencode`.
#[derive(Deserialize, Serialize)]
pub struct ReencodeParams {
    /// Redraw the frames instead of copying blocks.
    pub reencode: bool,
}

/// Chooses the trim mode.
pub struct SetReencode;

impl Command for SetReencode {
    const ID: &'static str = "gif_tools.set_reencode";
    type Params = ReencodeParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.set_reencode")
    }

    fn run(ctx: &mut Ctx, p: ReencodeParams) -> Result<(), CommandError> {
        ctx.write::<GifState, _>(|s| s.reencode = p.reencode)
    }
}

/// Parameters of a path setting.
#[derive(Deserialize, Serialize)]
pub struct PathParams {
    /// The path.
    pub path: String,
}

/// Sets where the cut goes.
pub struct SetTrimOutput;

impl Command for SetTrimOutput {
    const ID: &'static str = "gif_tools.set_trim_output";
    type Params = PathParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.set_trim_output")
    }

    fn run(ctx: &mut Ctx, p: PathParams) -> Result<(), CommandError> {
        // A path with a NUL byte can never be opened.
        if p.path.contains('\0') {
            return Err(CommandError::InvalidParams("path".to_owned()));
        }
        ctx.write::<GifState, _>(|s| s.trim_output = p.path)
    }
}

/// The answer of `gif_tools.trim` and `gif_tools.create`.
#[derive(Serialize)]
pub struct Started {
    /// The job was requested; a refusal shows in the status instead.
    pub started: bool,
}

/// Everything one cut needs.
struct TrimJob {
    source: String,
    output: String,
    selection: FrameSelection,
    reencode: bool,
    generation: u64,
}

/// The `trim` of the `$TS` GIF service.
fn trim_gif(env: &GifEnvData, job: &TrimJob) -> Outcome {
    // 1. The GIF must be the one opened; it is read again when not.
    let cached = env
        .opened
        .lock()
        .ok()
        .and_then(|o| o.clone())
        .filter(|o| o.path == job.source);
    // The open GIF when it is the source, else a fresh read.
    let opened = match cached {
        Some(o) => o,
        // Not the open one: read it now.
        None => match load(env, &job.source) {
            Ok(o) => o,
            // An unreadable source ends the cut with the open message.
            Err(message) => return Outcome::failed(&message, None),
        },
    };
    let (first, end) = (job.selection.first, job.selection.end_exclusive);
    // 2. The guards, in the original's order, before anything is written.
    if let Some(refusal) = check_gif_export(
        &opened.parsed,
        &job.source,
        &job.output,
        i64::try_from(first).unwrap_or(i64::MAX),
        i64::try_from(end).unwrap_or(i64::MAX),
        job.reencode,
    ) {
        // The refusal ends the cut with its text and key.
        return Outcome::failed(refusal_text(refusal), Some(refusal_text_key(refusal)));
    }
    let stopped = || env.stopped.load(Ordering::Acquire) >= job.generation;
    // The decoded frames (decoded once per opened GIF).
    let frames = match opened.frames(env.raster.as_ref()) {
        Ok(f) => f,
        // The raster could not decode: say so.
        Err(e) => return Outcome::raster(e),
    };
    // Re-encode redraws the frames; lossless copies the blocks.
    let bytes = if job.reencode {
        // 3a. Re-encode: the frames of the range are quantized again with the original delays.
        let (Some(range), true) = (frames.get(first..end), !stopped()) else {
            return Outcome::failed("Cancelled.", Some(CANCELLED));
        };
        let delays: Vec<u32> = (first..end).map(|i| frame_delay(&opened.parsed, i)).collect();
        // The raster quantizes the kept frames again.
        match env.raster.encode(
            range,
            &delays,
            opened.parsed.looped,
            u32::from(opened.parsed.repeat_count),
        ) {
            Ok(b) => b,
            // An encoder failure ends the cut.
            Err(e) => return Outcome::raster(e),
        }
    } else {
        // 3b. Lossless: the blocks of the range are copied.
        let bytes = match copy_gif_range(&opened.bytes, &opened.parsed, first, end) {
            Ok(b) => b,
            // A range that cannot be copied is the dependent-frame refusal.
            Err(_) => {
                // Same text as the guard.
                return Outcome::failed(
                    refusal_text(ExportRefusal::DependentFrame),
                    Some("dependent-frame"),
                );
            }
        };
        // A cut that starts on a partial or transparent frame must still look like the original at its first frame.
        if needs_visual_validation(&opened.parsed, first) {
            let same = env
                .raster
                .decode(&bytes)
                .ok()
                .and_then(|cut| cut.into_iter().next())
                .is_some_and(|cut| frames.get(first).is_some_and(|orig| *orig == cut));
            // A different (or undecodable) first frame means the cut depended on earlier frames.
            if !same {
                return Outcome::failed(
                    refusal_text(ExportRefusal::DependentFrame),
                    Some("dependent-frame"),
                );
            }
        }
        bytes
    };
    // 4. A stop before the write drops the result.
    if stopped() {
        return Outcome::failed("Cancelled.", Some(CANCELLED));
    }
    // The write goes through a temporary file.
    match write_through(env, &job.output, &bytes, &job.generation.to_string()) {
        Ok(()) => Outcome::done(),
        Err(message) => Outcome::failed(&message, None),
    }
}

/// The refusal key a window can act on.
fn refusal_text_key(refusal: ExportRefusal) -> &'static str {
    match refusal {
        ExportRefusal::Range => "range",
        ExportRefusal::SourceOverwrite => "source-overwrite",
        ExportRefusal::OutputExtension => "output-extension",
        ExportRefusal::DependentFrame => "dependent-frame",
    }
}

/// Starts the cut.
pub struct Trim;

impl Command for Trim {
    const ID: &'static str = "gif_tools.trim";
    type Params = NoParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.trim")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Started, CommandError> {
        let s = state(ctx)?;
        let env = env(ctx)?;
        // Cannot start another cut while one runs; needs an open GIF too.
        let Some(source) = s.source.clone().filter(|_| s.opened && !s.trimming) else {
            // Not started; the window shows nothing new.
            return Ok(Started { started: false });
        };
        let generation = s.generation.saturating_add(1);
        ctx.write::<GifState, _>(|s| {
            s.generation = generation;
            s.trimming = true;
            s.percent = 0.0;
            s.trim_status = TrimStatusView::Saving;
        })?;
        // Everything the job needs is copied: it runs without the kernel state.
        let job = TrimJob {
            source,
            output: s.trim_output.clone(),
            selection: selection_of(&s),
            reencode: s.reencode,
            generation,
        };
        let answer = move |o: Outcome| CommandRequest {
            id: "gif_tools.trim_finished".into(),
            params: json!({ "generation": generation, "ok": o.ok, "message": o.message, "refusal": o.refusal }),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("gif_tools.trim".to_owned())),
            group: None,
            name: "gif_tools.trim",
            run: Box::new(move |_job| answer(trim_gif(&env, &job))),
            failure: CommandRequest {
                id: "gif_tools.trim_finished".into(),
                params: json!({ "generation": generation, "ok": false, "message": "The trim failed.", "refusal": null }),
            },
        });
        Ok(Started { started: true })
    }
}

/// The job answer of a trim or create.
#[derive(Deserialize, Serialize)]
pub struct FinishedParams {
    /// The start it answers.
    pub generation: u64,
    /// The file is in place.
    pub ok: bool,
    /// Why not.
    #[serde(default)]
    pub message: Option<String>,
    /// `cancelled` or a refusal key.
    #[serde(default)]
    pub refusal: Option<String>,
}

/// Ends the cut: shows the status.
pub struct TrimFinished;

impl Command for TrimFinished {
    const ID: &'static str = "gif_tools.trim_finished";
    type Params = FinishedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.gif_tools.trim_finished")
    }

    fn run(ctx: &mut Ctx, p: FinishedParams) -> Result<(), CommandError> {
        let s = state(ctx)?;
        // The answer of a stopped or older cut is dropped.
        if !s.trimming || s.generation != p.generation {
            return Ok(());
        }
        ctx.write::<GifState, _>(|s| {
            s.trimming = false;
            // A finished cut is 100%; a failed one keeps where it got to.
            s.percent = if p.ok { 100.0 } else { s.percent };
            s.trim_status =
                gif_trim_status_after(p.ok, None, p.message.as_deref(), p.refusal.as_deref()).into();
        })
    }
}

/// The answer of `gif_tools.cancel_trim`.
#[derive(Serialize)]
pub struct Cancelled {
    /// A cut was running and is now stopped.
    pub cancelled: bool,
}

/// Stops the running cut.
pub struct CancelTrim;

impl Command for CancelTrim {
    const ID: &'static str = "gif_tools.cancel_trim";
    type Params = NoParams;
    type Output = Cancelled;

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.cancel_trim")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Cancelled, CommandError> {
        let s = state(ctx)?;
        // Nothing to stop.
        if !s.trimming {
            return Ok(Cancelled { cancelled: false });
        }
        let env = env(ctx)?;
        let generation = s.generation;
        // The job checks this mark before it writes.
        ctx.effect(Effect {
            name: "gif_tools.stop",
            run: Box::new(move |_env| {
                env.stopped.fetch_max(generation, Ordering::AcqRel);
                None
            }),
            failure: None,
        });
        ctx.write::<GifState, _>(|s| {
            s.trimming = false;
            s.trim_status = gif_trim_status_after(false, None, None, Some(CANCELLED)).into();
        })?;
        Ok(Cancelled { cancelled: true })
    }
}

/// Parameters of `gif_tools.add_images`.
#[derive(Deserialize, Serialize)]
pub struct ImagesParams {
    /// Image files to append.
    pub paths: Vec<String>,
}

/// Appends images to the maker's list; the first one suggests the output name.
pub struct AddImages;

impl Command for AddImages {
    const ID: &'static str = "gif_tools.add_images";
    type Params = ImagesParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.add_images")
    }

    fn run(ctx: &mut Ctx, p: ImagesParams) -> Result<(), CommandError> {
        // A path with a NUL byte can never be opened.
        if p.paths.iter().any(|path| path.contains('\0')) {
            return Err(CommandError::InvalidParams("paths".to_owned()));
        }
        ctx.write::<GifState, _>(|s| {
            s.images = add_gif_images(&s.images, &p.paths);
            s.image_count = s.images.len();
            // The first image names the GIF, unless the user chose a name.
            if s.maker_output.is_empty()
                && let Some(first) = s.images.first()
            {
                s.maker_output = gif_output_suggestion(first);
            }
        })
    }
}

/// Parameters of `gif_tools.remove_image`.
#[derive(Deserialize, Serialize)]
pub struct IndexParams {
    /// Position in the list.
    pub index: usize,
}

/// Removes one image.
pub struct RemoveImage;

impl Command for RemoveImage {
    const ID: &'static str = "gif_tools.remove_image";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.remove_image")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        ctx.write::<GifState, _>(|s| {
            s.images = remove_gif_image(&s.images, p.index);
            s.image_count = s.images.len();
        })
    }
}

/// Parameters of `gif_tools.move_image`.
#[derive(Deserialize, Serialize)]
pub struct MoveParams {
    /// Position in the list.
    pub index: usize,
    /// -1 up, 1 down.
    pub direction: i8,
}

/// Moves one image up or down.
pub struct MoveImage;

impl Command for MoveImage {
    const ID: &'static str = "gif_tools.move_image";
    type Params = MoveParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.move_image")
    }

    fn run(ctx: &mut Ctx, p: MoveParams) -> Result<(), CommandError> {
        // Only the two directions exist.
        if p.direction != 1 && p.direction != -1 {
            return Err(CommandError::InvalidParams("direction".to_owned()));
        }
        ctx.write::<GifState, _>(|s| s.images = move_gif_image(&s.images, p.index, p.direction))
    }
}

/// Parameters of `gif_tools.configure`; absent fields keep their value.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// Frame delay in milliseconds.
    #[serde(default)]
    pub delay: Option<f64>,
    /// Loop forever.
    #[serde(default)]
    pub looped: Option<bool>,
    /// Repeat count.
    #[serde(default)]
    pub repeat_count: Option<f64>,
}

/// Changes the maker's options; the form clamps its fields to the limits.
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "gif_tools.configure";
    type Params = ConfigureParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<(), CommandError> {
        // Numbers only.
        if p.delay.is_some_and(|v| !v.is_finite()) || p.repeat_count.is_some_and(|v| !v.is_finite()) {
            return Err(CommandError::InvalidParams("number".to_owned()));
        }
        ctx.write::<GifState, _>(|s| {
            // Each given field replaces the stored one.
            if let Some(v) = p.delay {
                s.delay = i64::from(clamp_gif_delay(v));
            }
            // The loop flag as given.
            if let Some(v) = p.looped {
                s.looped = v;
            }
            // The repeat count, clamped to the limits.
            if let Some(v) = p.repeat_count {
                s.repeat_count = i64::from(clamp_gif_repeat(v));
            }
        })
    }
}

/// Sets where the GIF goes.
pub struct SetMakerOutput;

impl Command for SetMakerOutput {
    const ID: &'static str = "gif_tools.set_maker_output";
    type Params = PathParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.set_maker_output")
    }

    fn run(ctx: &mut Ctx, p: PathParams) -> Result<(), CommandError> {
        // A path with a NUL byte can never be opened.
        if p.path.contains('\0') {
            return Err(CommandError::InvalidParams("path".to_owned()));
        }
        ctx.write::<GifState, _>(|s| s.maker_output = p.path)
    }
}

/// Reads every image of the list.
fn read_images(env: &GifEnvData, paths: &[String]) -> Result<Vec<Vec<u8>>, String> {
    paths
        .iter()
        .map(|p| env.fs.read(Path::new(p)).map_err(|e| e.to_string()))
        .collect()
}

/// Shows the frames the GIF would have (`preview` of the `$TS` service).
pub struct Preview;

impl Command for Preview {
    const ID: &'static str = "gif_tools.preview";
    type Params = NoParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.preview")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Started, CommandError> {
        let s = state(ctx)?;
        let env = env(ctx)?;
        // At least two images make an animation.
        let defaults = GifMakerOptions {
            delay: 100,
            looped: true,
            repeat_count: 0,
        };
        // Too few images show the message and start nothing.
        if let Some(problem) = validate_gif_maker(s.images.len(), &defaults) {
            ctx.write::<GifState, _>(|s| {
                s.maker_status = MakerStatusView::Failed {
                    message: maker_text(problem).to_owned(),
                };
            })?;
            // The status shows why.
            return Ok(Started { started: false });
        }
        let generation = s.generation.saturating_add(1);
        ctx.write::<GifState, _>(|s| s.generation = generation)?;
        let images = s.images.clone();
        let answer = move |frames: Option<usize>, message: Option<String>| CommandRequest {
            id: "gif_tools.preview_done".into(),
            params: json!({ "generation": generation, "frames": frames, "message": message }),
        };
        let failed = answer(None, Some("The preview failed.".to_owned()));
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("gif_tools.preview".to_owned())),
            group: None,
            name: "gif_tools.preview",
            run: Box::new(move |_job| {
                // Read the images, then let the raster scale them down.
                let result =
                    read_images(&env, &images).and_then(|bytes| env.raster.preview(&bytes).map_err(|e| e.0));
                // Frames made: keep them; else report why.
                match result {
                    Ok(frames) => {
                        let count = frames.len();
                        // A poisoned lock only loses the pictures.
                        if let Ok(mut slot) = env.preview.lock() {
                            *slot = frames;
                        }
                        answer(Some(count), None)
                    }
                    Err(message) => answer(None, Some(message)),
                }
            }),
            failure: failed,
        });
        Ok(Started { started: true })
    }
}

/// The preview answer.
#[derive(Deserialize, Serialize)]
pub struct PreviewDoneParams {
    /// The preview it answers.
    pub generation: u64,
    /// Frames made.
    #[serde(default)]
    pub frames: Option<usize>,
    /// Why not.
    #[serde(default)]
    pub message: Option<String>,
}

/// Shows how many preview frames are ready.
pub struct PreviewDone;

impl Command for PreviewDone {
    const ID: &'static str = "gif_tools.preview_done";
    type Params = PreviewDoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.gif_tools.preview_done")
    }

    fn run(ctx: &mut Ctx, p: PreviewDoneParams) -> Result<(), CommandError> {
        // The answer to an older preview is dropped.
        if state(ctx)?.generation != p.generation {
            return Ok(());
        }
        // Frames mean success, otherwise the message is the status.
        ctx.write::<GifState, _>(|s| match (p.frames, p.message) {
            // Frames are ready.
            (Some(n), _) => {
                s.preview_count = n;
                s.maker_status = MakerStatusView::Idle;
            }
            // The raster or a file failed.
            (None, message) => {
                s.maker_status = MakerStatusView::Failed {
                    message: message.unwrap_or_default(),
                };
            }
        })
    }
}

/// Parameters of `gif_tools.create`; absent options use the stored ones.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateParams {
    /// Frame delay in milliseconds, checked against the limits.
    #[serde(default)]
    pub delay: Option<i64>,
    /// Loop forever.
    #[serde(default)]
    pub looped: Option<bool>,
    /// Repeat count, checked against the limits.
    #[serde(default)]
    pub repeat_count: Option<i64>,
}

/// Makes the GIF from the list.
pub struct Create;

impl Command for Create {
    const ID: &'static str = "gif_tools.create";
    type Params = CreateParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        meta("cmd.gif_tools.create")
    }

    fn run(ctx: &mut Ctx, p: CreateParams) -> Result<Started, CommandError> {
        let s = state(ctx)?;
        let env = env(ctx)?;
        // Only one at a time.
        if s.creating {
            return Ok(Started { started: false });
        }
        let options = GifMakerOptions {
            delay: p.delay.unwrap_or(s.delay),
            looped: p.looped.unwrap_or(s.looped),
            repeat_count: p.repeat_count.unwrap_or(s.repeat_count),
        };
        // 1. Validate before any work.
        if let Some(problem) = validate_gif_maker(s.images.len(), &options) {
            let text = maker_text(problem);
            ctx.write::<GifState, _>(|s| {
                s.maker_status = gif_maker_status_after(false, None, Some(text)).into();
            })?;
            // Refused: nothing starts.
            return Ok(Started { started: false });
        }
        // The output must be named.
        if s.maker_output.is_empty() {
            return Err(CommandError::InvalidParams("output".to_owned()));
        }
        let generation = s.generation.saturating_add(1);
        ctx.write::<GifState, _>(|s| {
            s.generation = generation;
            s.creating = true;
            s.maker_status = MakerStatusView::Creating;
        })?;
        let (images, output) = (s.images.clone(), s.maker_output.clone());
        let answer = move |o: Outcome| CommandRequest {
            id: "gif_tools.create_finished".into(),
            params: json!({ "generation": generation, "ok": o.ok, "message": o.message, "refusal": o.refusal }),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("gif_tools.create".to_owned())),
            group: None,
            name: "gif_tools.create",
            run: Box::new(move |_job| {
                // 2. Build the GIF in memory, 3. move it into place through a temporary file.
                let built = read_images(&env, &images).and_then(|bytes| {
                    // The delay and repeat were validated to fit the types.
                    let delay = u32::try_from(options.delay).unwrap_or(u32::MAX);
                    let repeat = u32::try_from(options.repeat_count).unwrap_or(0);
                    env.raster.make(&bytes, delay, options.looped, repeat).map_err(|e| e.0)
                });
                // Success only when both the build and the write worked.
                match built.and_then(|bytes| write_through(&env, &output, &bytes, &generation.to_string())) {
                    Ok(()) => answer(Outcome::done()),
                    Err(message) => answer(Outcome::failed(&message, None)),
                }
            }),
            failure: CommandRequest {
                id: "gif_tools.create_finished".into(),
                params: json!({ "generation": generation, "ok": false, "message": "The GIF could not be created.", "refusal": null }),
            },
        });
        Ok(Started { started: true })
    }
}

/// Ends the creation: shows the status.
pub struct CreateFinished;

impl Command for CreateFinished {
    const ID: &'static str = "gif_tools.create_finished";
    type Params = FinishedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.gif_tools.create_finished")
    }

    fn run(ctx: &mut Ctx, p: FinishedParams) -> Result<(), CommandError> {
        let s = state(ctx)?;
        // The answer of an older run is dropped.
        if !s.creating || s.generation != p.generation {
            return Ok(());
        }
        ctx.write::<GifState, _>(|s| {
            s.creating = false;
            s.maker_status = gif_maker_status_after(p.ok, None, p.message.as_deref()).into();
        })
    }
}
