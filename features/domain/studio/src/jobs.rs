//! The export as a background job, and its hand-over to the file task (plan v8 K-09; RL-EX-06, CC7).

use crate::commands::{NoParams, StudioEnv, StudioState, StudioStatus, chosen_ffmpeg};
use crate::export::{ExportError, ExportJob, FileKind, Progress, export};
use crate::gif::{GifLook, Shrunk};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_contracts::events::capture::FileCaptured;
use sx_contracts::ids::{JobKey, TaskId};
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::task_list::TaskList;
use sx_ffmpeg::Packing;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_pipeline_plan::unique_file_name;
use sx_platform::fs::FileSystem;
use sx_studio_model::{EncodingMode, ExportFormat, ExportPrefs, Project};
use sx_studio_scene::canvas_size;

/// Pictures per second of an MP4 unless the caller says otherwise.
const DEFAULT_FPS: u32 = 30;

/// Where the export is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportStatus {
    /// None was started.
    #[default]
    Idle,
    /// One runs.
    Running,
    /// The last one is a file.
    Done,
    /// The user stopped the last one.
    Cancelled,
    /// The last one failed.
    Failed,
}

/// What the running job and the commands share.
#[derive(Default)]
pub struct ExportShared(Mutex<Running>);

#[derive(Default)]
struct Running {
    cancel: CancelToken,
    progress: Progress,
    /// Why the last one failed.
    failure: Option<String>,
    /// The file of the last one that was finished.
    output: Option<String>,
    /// What the smaller GIF of the last one saved.
    shrunk: Option<Shrunk>,
    /// The lowest task id not given out yet.
    next_task: u64,
}

impl ExportShared {
    fn lock(&self) -> MutexGuard<'_, Running> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Frames done and to do.
    pub fn progress(&self) -> Progress {
        self.lock().progress
    }

    /// What the encoder said when the last export failed.
    pub fn failure(&self) -> Option<String> {
        self.lock().failure.clone()
    }

    /// The finished file and what its smaller GIF saved.
    pub fn result(&self) -> (Option<String>, Option<Shrunk>) {
        let running = self.lock();
        (running.output.clone(), running.shrunk)
    }

    /// An id for a file task; `listed` is the highest one in the task list.
    fn next_task(&self, listed: Option<u64>) -> u64 {
        let mut running = self.lock();
        let id = running.next_task.max(listed.map_or(1, |id| id.saturating_add(1)));
        running.next_task = id.saturating_add(1);
        id
    }

    /// Forgets the last export; the result is the token of the next one.
    fn begin(&self) -> CancelToken {
        let mut running = self.lock();
        *running = Running {
            next_task: running.next_task,
            ..Running::default()
        };
        running.cancel.clone()
    }
}

/// The kernel's cancel (quit) or the user's.
pub(crate) struct Either<'a>(pub &'a CancelToken, pub &'a CancelToken);

impl Cancel for Either<'_> {
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled() || self.1.is_cancelled()
    }
}

/// The file `name` beside the recording; a number keeps it apart from a file that is there. With `captions` their two files need a free
/// name as well.
fn output_beside(
    fs: &dyn FileSystem,
    video: &str,
    (name, extension): (&str, &str),
    captions: bool,
) -> String {
    let at = |file: &str| Path::new(video).with_file_name(file);
    // A subtitle file of the user must not be written over
    let is_there = |file: &str, extension| fs.stat(&at(file).with_extension(extension)).is_ok();
    let file = unique_file_name(&format!("{name}.{extension}"), &|file| {
        fs.stat(&at(file)).is_ok() || captions && (is_there(file, "srt") || is_there(file, "vtt"))
    });
    at(&file).to_string_lossy().into_owned()
}

/// Parameters of `studio.export`.
#[derive(Deserialize, Serialize)]
pub struct ExportParams {
    /// The longer side in pixels; without it the size of the recording.
    #[serde(default)]
    pub longest: Option<u32>,
    /// Pictures per second.
    #[serde(default)]
    pub fps: Option<u32>,
    /// Write the captions as `.srt` and `.vtt` beside the video.
    #[serde(default)]
    pub captions: bool,
    /// The choices of the dialog; they come before the values above.
    #[serde(default)]
    pub prefs: Option<ExportPrefs>,
}

/// What an export makes.
struct Order {
    longest: Option<u32>,
    fps: u32,
    kind: FileKind,
    captions: bool,
    /// Run the after-capture tasks with the file.
    run_tasks: bool,
}

impl Order {
    /// The order of the parameters for a recording of `source` pixels.
    fn new(p: &ExportParams, project: &Project, source: (u32, u32)) -> Self {
        // A script without choices gets a video of a steady quality
        let Some(prefs) = p.prefs else {
            return Self {
                longest: p.longest,
                fps: p.fps.unwrap_or(DEFAULT_FPS).max(1),
                kind: FileKind::Mp4(Packing::Steady),
                captions: p.captions,
                run_tasks: true,
            };
        };
        let look = &project.editor.frame;
        // Each kind has its own size and speed
        let (longest, fps, kind) = match prefs.format {
            ExportFormat::Mp4 => {
                let longest = prefs.resolution.longest(prefs.custom);
                let size = canvas_size(look, source, longest);
                let packing = Packing::Rate {
                    bits: prefs.video_rate(size) as u64,
                    preset: effort(prefs.mode),
                };
                (longest, prefs.fps, FileKind::Mp4(packing))
            }
            ExportFormat::Gif => {
                let longest = prefs.gif_size.longest(canvas_size(look, source, None));
                let look = GifLook {
                    looped: prefs.gif_loop,
                    optimize: prefs.gif_optimize,
                };
                (Some(longest), prefs.gif_fps, FileKind::Gif(look))
            }
        };
        Self {
            longest,
            fps,
            kind,
            captions: prefs.captions && prefs.format == ExportFormat::Mp4,
            run_tasks: prefs.run_tasks,
        }
    }
}

/// How much work the encoder puts into the same number of bits.
fn effort(mode: EncodingMode) -> &'static str {
    // One preset of x264 each
    match mode {
        EncodingMode::Fast => "veryfast",
        EncodingMode::Balanced => "medium",
        EncodingMode::Quality => "slow",
    }
}

/// Writes the open project as a file beside its recording.
pub struct Export;

impl Command for Export {
    const ID: &'static str = "studio.export";
    type Params = ExportParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.export")
    }

    fn run(ctx: &mut Ctx, p: ExportParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        // Only an open recording can be written, and one at a time
        let (Some(project), StudioStatus::Ready, false) = (
            &state.project,
            state.status,
            state.export == ExportStatus::Running,
        ) else {
            // The button is off in this state, so only a script gets here
            return Err(CommandError::InvalidParams(
                "no recording is open, or an export runs".to_owned(),
            ));
        };
        // The dialog says it before; a script learns it here
        if p.prefs.is_some_and(|prefs| !prefs.is_valid()) {
            return Err(CommandError::InvalidParams(
                "sides are even and between 2 and 8192".to_owned(),
            ));
        }
        let (project, name) = (project.as_ref().clone(), state.name.clone());
        let env = ctx.read::<StudioEnv>()?.clone();
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        let source = env.hub.footage().unwrap_or_default().0;
        let order = Order::new(&p, &project, source);
        let run_tasks = order.run_tasks;
        // The numbers of the export before are gone from here on
        let token = env.export.begin();
        ctx.write::<StudioState, _>(|s| s.export = ExportStatus::Running)?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("studio.export".to_owned())),
            group: None,
            name: "studio.export",
            run: Box::new(move |job_env| {
                let name = (name.as_str(), order.kind.extension());
                let output = output_beside(&*env.hub.fs, &project.video_path, name, order.captions);
                let written = (env.hub.ffmpeg)(chosen.as_deref())
                    .ok_or_else(|| ExportError::Encoder("FFmpeg was not found".to_owned()))
                    .and_then(|ffmpeg| {
                        let job = ExportJob {
                            ffmpeg,
                            project,
                            longest: order.longest,
                            fps: order.fps,
                            kind: order.kind,
                            output: output.clone(),
                            captions: order.captions,
                        };
                        export(
                            &env.hub.process,
                            &*env.hub.fs,
                            &job,
                            &Either(job_env.cancel, &token),
                            &mut |progress| {
                                env.export.lock().progress = progress;
                                job_env.progress.set(progress.done, progress.total);
                                // The dialog shows how far it is
                                env.hub.wake();
                            },
                        )
                    });
                // One answer per ending; only a finished file has a path
                match written {
                    Ok(shrunk) => {
                        let mut running = env.export.lock();
                        (running.output, running.shrunk) = (Some(output.clone()), shrunk);
                        exported(ExportStatus::Done, Some(output), run_tasks)
                    }
                    Err(ExportError::Cancelled) => exported(ExportStatus::Cancelled, None, false),
                    Err(error) => {
                        env.export.lock().failure = Some(error.to_string());
                        exported(ExportStatus::Failed, None, false)
                    }
                }
            }),
            failure: exported(ExportStatus::Failed, None, false),
        });
        Ok(())
    }
}

/// The answer of the job.
fn exported(status: ExportStatus, path: Option<String>, run_tasks: bool) -> CommandRequest {
    CommandRequest {
        id: "studio.exported".into(),
        params: json!({ "status": status, "path": path, "runTasks": run_tasks }),
    }
}

/// Parameters of `studio.exported`.
#[derive(Deserialize, Serialize)]
pub struct ExportedParams {
    /// How it ended.
    pub status: ExportStatus,
    /// The finished file.
    pub path: Option<String>,
    /// Run the after-capture tasks with it.
    #[serde(default, rename = "runTasks")]
    pub run_tasks: bool,
}

/// The job ended.
pub struct Exported;

impl Command for Exported {
    const ID: &'static str = "studio.exported";
    type Params = ExportedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.exported")
        }
    }

    fn run(ctx: &mut Ctx, p: ExportedParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.export = p.status)?;
        // Only a finished file goes on
        let Some(path) = p.path else {
            return Ok(());
        };
        // Above every id the list shows and every id given before
        let listed = ctx
            .read::<TaskList>()
            .ok()
            .and_then(|list| list.rows.iter().map(|row| row.id.0).max());
        let task = TaskId(ctx.read::<StudioEnv>()?.export.next_task(listed));
        // A file task without settings runs no after-capture task, so it gets those of the settings document when it should run them
        let config = ctx.read::<AppConfigView>().ok().filter(|_| p.run_tasks);
        let task_settings =
            config.and_then(|config| config.menu_settings.get("DefaultTaskSettings").cloned());
        // The way of every captured file: after-capture tasks, upload, history
        ctx.emit(FileCaptured {
            task,
            path,
            task_settings,
        });
        Ok(())
    }
}

/// Stops the export that runs.
pub struct ExportCancel;

impl Command for ExportCancel {
    const ID: &'static str = "studio.export_cancel";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.export_cancel")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.read::<StudioEnv>()?.export.lock().cancel.cancel();
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Export>()?;
    ins.command::<Exported>()?;
    ins.command::<ExportCancel>()
}
