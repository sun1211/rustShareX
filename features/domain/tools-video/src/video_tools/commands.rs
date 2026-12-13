//! The `video_tools.*` commands: convert, create thumbnails, stop them. Jobs do the blocking FFmpeg work and end with
//! a job-only completion command (architect §7.1).
//!
//! Original: `VideoConverterForm`, `VideoThumbnailerForm`. Ported from: `$TS packages/core/src/services/
//! video-tools-service.ts` and `video-thumbnailer-service.ts`.

use crate::converter::convert;
use crate::thumbnailer::create;
use crate::video_tools::state::{VideoEnv, VideoState, current_token, fresh_token};
use crate::video_tools::{Failure, VideoDeps};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_contracts::ids::JobKey;
use sx_contracts::message::Message;
use sx_contracts::origin::Origin;
use sx_ffmpeg::CONVERTER_VIDEO_CODECS;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::message::message;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer, ReadView};
use sx_tools_data::video::{
    ConverterForm, ConverterStatus, ThumbnailLocation, ThumbnailStatus, VideoThumbnailOptions,
    can_create_thumbnails, can_start_conversion, converter_options_of, converter_status_after,
    thumbnail_status_after,
};

/// Longest path accepted.
pub const MAX_PATH_CHARS: usize = 4096;

/// The reason key when a run is already going.
const BUSY: &str = "video_tools.busy";
/// The reason key when there is nothing to stop.
const NOTHING_RUNNING: &str = "video_tools.nothing_running";

/// Metadata of a completion command, which only jobs send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// Parameters of `video_tools.open_converter`; a job carries more members than these, and they are ignored.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenConverterParams {
    /// The video the job was started with; none opens the window as it is.
    pub file: Option<String>,
}

/// Counts a request to open the converter window (`VideoConverter` job) and names the video the job carries.
pub struct OpenConverter;

impl Command for OpenConverter {
    const ID: &'static str = "video_tools.open_converter";
    type Params = OpenConverterParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.video_tools.open_converter")
    }

    fn run(ctx: &mut Ctx, p: OpenConverterParams) -> Result<(), CommandError> {
        // An empty name is no file; a path that cannot name one is a bad request
        let file = p.file.filter(|f| !f.is_empty());
        // Checked before anything changes, so a refused request does not open an empty window
        if let Some(path) = &file {
            check_path(path)?;
        }
        // The window takes the file once per request: it reads the count and the file together
        ctx.write::<VideoState, _>(|s| {
            s.converter_opens = s.converter_opens.saturating_add(1);
            s.converter_file = file;
        })
    }
}

/// Counts a request to open the thumbnailer window (`VideoThumbnailer` job).
pub struct OpenThumbnailer;

impl Command for OpenThumbnailer {
    const ID: &'static str = "video_tools.open_thumbnailer";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.video_tools.open_thumbnailer")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<VideoState, _>(|s| s.thumbnailer_opens = s.thumbnailer_opens.saturating_add(1))
    }
}

/// The deps, from the never-written env slice.
fn env(ctx: &Ctx) -> Result<VideoEnv, CommandError> {
    Ok(ctx.read::<VideoEnv>()?.clone())
}

/// Refuses a path that is empty-too-long or holds a NUL byte.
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

/// Either of two cancel tokens: the kernel's (quit) and the window's stop.
struct Either<'a>(&'a CancelToken, &'a CancelToken);

impl Cancel for Either<'_> {
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled() || self.1.is_cancelled()
    }
}

/// The completion request of a run.
fn completion(id: &'static str, generation: u64, result: Result<Vec<String>, Failure>) -> CommandRequest {
    let (ok, files, text, refusal) = match result {
        Ok(files) => (true, files, None, None),
        Err(Failure::Refused(r)) => (false, Vec::new(), None, Some(r.as_str())),
        Err(Failure::Failed(message)) => (false, Vec::new(), Some(message), None),
    };
    CommandRequest {
        id: id.into(),
        params: json!({ "generation": generation, "ok": ok, "files": files, "message": text, "refusal": refusal }),
    }
}

/// The result of a job.
#[derive(Deserialize, Serialize)]
pub struct DoneParams {
    /// Generation the run was started with.
    pub generation: u64,
    /// The run produced its files.
    pub ok: bool,
    /// The produced files.
    pub files: Vec<String>,
    /// The failure sentence.
    pub message: Option<String>,
    /// `ffmpeg` or `cancelled`.
    pub refusal: Option<String>,
}

/// Parameters of [`Convert`] (the converter form).
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertParams {
    /// Input file.
    pub input: String,
    /// Output file.
    pub output: String,
    /// Index into the converter's codec list (the original's order).
    pub codec: usize,
    /// Quality slider value.
    pub quality: f64,
    /// The "Use a target bitrate" choice.
    pub use_bitrate: bool,
    /// Bitrate in kbit/s.
    pub bitrate: f64,
}

/// Converts a video.
pub struct Convert;

impl Command for Convert {
    const ID: &'static str = "video_tools.convert";
    type Params = ConvertParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.video_tools.convert")
    }

    fn enabled(view: &ReadView, p: &ConvertParams) -> Result<(), Message> {
        let running = view.get::<VideoState>().is_some_and(|s| s.converter.is_running());
        // Start needs an input, an output and no running job
        if can_start_conversion(&p.input, &p.output, running) {
            Ok(())
        } else {
            Err(message(BUSY))
        }
    }

    fn run(ctx: &mut Ctx, p: ConvertParams) -> Result<(), CommandError> {
        check_path(&p.input)?;
        check_path(&p.output)?;
        // The codec comes from the original's list; an index outside it is junk
        let Some(codec) = CONVERTER_VIDEO_CODECS.get(p.codec).copied() else {
            return Err(CommandError::InvalidParams("unknown codec".to_owned()));
        };
        // The command may be sent without the UI's enabled check
        let running = ctx.read::<VideoState>()?.converter.is_running();
        // Not startable now: busy or missing input
        if !can_start_conversion(&p.input, &p.output, running) {
            // Refuse with the busy reason
            return Err(CommandError::Disabled(message(BUSY)));
        }
        let env = env(ctx)?;
        let options = converter_options_of(&ConverterForm {
            input: p.input,
            output: p.output,
            codec,
            quality: p.quality,
            use_bitrate: p.use_bitrate,
            bitrate: p.bitrate,
        });
        let token = fresh_token(&env.0.convert_cancel);
        let generation = ctx.write::<VideoState, _>(|s| s.converter.begin())?;
        let deps: Arc<VideoDeps> = Arc::clone(&env.0.deps);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("video_tools.convert".to_owned())),
            group: None,
            name: "video_tools.convert",
            run: Box::new(move |job| {
                let cancel = Either(job.cancel, &token);
                let result = convert(&deps, &options, &cancel, &mut |percent| {
                    job.progress.set(percent as u64, 100);
                });
                completion(
                    "video_tools.converted",
                    generation,
                    result.map(|output| vec![output]),
                )
            }),
            failure: completion(
                "video_tools.converted",
                generation,
                Err(Failure::Failed("The conversion failed.".to_owned())),
            ),
        });
        Ok(())
    }
}

/// Records the end of a conversion.
pub struct Converted;

impl Command for Converted {
    const ID: &'static str = "video_tools.converted";
    type Params = DoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.video_tools.converted")
    }

    fn run(ctx: &mut Ctx, p: DoneParams) -> Result<(), CommandError> {
        ctx.write::<VideoState, _>(|s| {
            // An older run answered late: drop it
            if p.generation != s.converter.generation {
                return;
            }
            let output = p.files.first().map(String::as_str);
            // The helper tells a stop and a missing FFmpeg apart from a failure
            let status = converter_status_after(p.ok, output, p.message.as_deref(), p.refusal.as_deref());
            // Map the helper's status to the word the windows show
            s.converter.status = match status {
                ConverterStatus::Done { .. } => "done",
                ConverterStatus::Stopped => "stopped",
                ConverterStatus::NoFfmpeg => "noffmpeg",
                ConverterStatus::Failed { .. } => "failed",
                ConverterStatus::Idle
                | ConverterStatus::Ready
                | ConverterStatus::Running
                | ConverterStatus::Stopping => "idle",
            };
            // A finished conversion is at 100
            if p.ok {
                s.converter.progress = 100;
            }
            s.converter.files = p.files;
            s.converter.message = p.message;
        })
    }
}

/// Asks the running conversion to stop.
pub struct StopConvert;

impl Command for StopConvert {
    const ID: &'static str = "video_tools.stop_convert";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.video_tools.stop_convert")
    }

    fn enabled(view: &ReadView, _p: &NoParams) -> Result<(), Message> {
        // Only a running conversion can be stopped
        match view.get::<VideoState>() {
            Some(s) if s.converter.is_running() => Ok(()),
            Some(_) | None => Err(message(NOTHING_RUNNING)),
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        // The command may be sent without the UI's enabled check
        if !ctx.read::<VideoState>()?.converter.is_running() {
            return Err(CommandError::Disabled(message(NOTHING_RUNNING)));
        }
        current_token(&env(ctx)?.0.convert_cancel).cancel();
        ctx.write::<VideoState, _>(|s| s.converter.status = "stopping")
    }
}

/// No parameters.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// Parameters of [`Thumbnails`] (the thumbnailer form).
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailsParams {
    /// The video.
    pub path: String,
    /// `default`, `parent` or `custom`; `default` when missing.
    #[serde(default)]
    pub location: Option<String>,
    /// Folder for `custom`.
    #[serde(default)]
    pub custom_folder: Option<String>,
    /// The configured screenshots folder for `default`.
    #[serde(default)]
    pub default_folder: Option<String>,
    /// Image format name.
    #[serde(default)]
    pub format: Option<String>,
    /// Number of frames.
    #[serde(default)]
    pub count: Option<u32>,
    /// Combine into one sheet.
    #[serde(default)]
    pub combine: Option<bool>,
    /// Keep the single frames after combining.
    #[serde(default)]
    pub keep_frames: Option<bool>,
    /// Draw the video info header.
    #[serde(default)]
    pub add_info: Option<bool>,
    /// Draw a stamp on each cell.
    #[serde(default)]
    pub add_timestamp: Option<bool>,
    /// Pick a random frame inside each slice.
    #[serde(default)]
    pub random_frame: Option<bool>,
}

/// The options a form sends, on top of the original's defaults.
fn thumbnail_options(p: &ThumbnailsParams) -> Result<VideoThumbnailOptions, CommandError> {
    let defaults = VideoThumbnailOptions::default();
    // The location word decides where the files go
    let output_location = match p.location.as_deref() {
        None | Some("default") => ThumbnailLocation::DefaultFolder,
        Some("parent") => ThumbnailLocation::ParentFolder,
        Some("custom") => ThumbnailLocation::CustomFolder,
        // Anything else is junk
        Some(_) => return Err(CommandError::InvalidParams("unknown location".to_owned())),
    };
    // Folders are paths: bounded and free of NUL
    for folder in [&p.custom_folder, &p.default_folder].into_iter().flatten() {
        check_path(folder)?;
    }
    Ok(VideoThumbnailOptions {
        output_location,
        custom_output_directory: p.custom_folder.clone().unwrap_or_default(),
        default_output_directory: p.default_folder.clone(),
        image_format: p.format.clone().unwrap_or(defaults.image_format),
        thumbnail_count: p.count.unwrap_or(defaults.thumbnail_count),
        combine_screenshots: p.combine.unwrap_or(defaults.combine_screenshots),
        keep_screenshots: p.keep_frames.unwrap_or(defaults.keep_screenshots),
        add_video_info: p.add_info.unwrap_or(defaults.add_video_info),
        add_timestamp: p.add_timestamp.unwrap_or(defaults.add_timestamp),
        random_frame: p.random_frame.unwrap_or(defaults.random_frame),
        ..defaults
    })
}

/// Creates the thumbnails of a video.
pub struct Thumbnails;

impl Command for Thumbnails {
    const ID: &'static str = "video_tools.thumbnails";
    type Params = ThumbnailsParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.video_tools.thumbnails")
    }

    fn enabled(view: &ReadView, p: &ThumbnailsParams) -> Result<(), Message> {
        let running = view
            .get::<VideoState>()
            .is_some_and(|s| s.thumbnailer.is_running());
        // Bad options are the run's InvalidParams; here only the form's own rule
        match thumbnail_options(p) {
            Ok(options) if !can_create_thumbnails(&p.path, &options, running) => Err(message(BUSY)),
            Ok(_) | Err(_) => Ok(()),
        }
    }

    fn run(ctx: &mut Ctx, p: ThumbnailsParams) -> Result<(), CommandError> {
        // Paths are checked before anything else
        check_path(&p.path)?;
        // Bad options are junk
        let options = thumbnail_options(&p)?;
        // The command may be sent without the UI's enabled check
        let running = ctx.read::<VideoState>()?.thumbnailer.is_running();
        // Not startable now: busy or no path
        if !can_create_thumbnails(&p.path, &options, running) {
            // Refuse with the busy reason
            return Err(CommandError::Disabled(message(BUSY)));
        }
        // The job's own deps and a fresh stop token
        let env = env(ctx)?;
        let token = fresh_token(&env.0.thumbnails_cancel);
        let generation = ctx.write::<VideoState, _>(|s| s.thumbnailer.begin())?;
        let deps: Arc<VideoDeps> = Arc::clone(&env.0.deps);
        let media = p.path;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("video_tools.thumbnails".to_owned())),
            group: None,
            name: "video_tools.thumbnails",
            run: Box::new(move |job| {
                let cancel = Either(job.cancel, &token);
                let result = create(&deps, &media, &options, &cancel, &mut |percent| {
                    job.progress.set(percent as u64, 100);
                });
                completion("video_tools.thumbnailed", generation, result)
            }),
            failure: completion(
                "video_tools.thumbnailed",
                generation,
                Err(Failure::Failed("The thumbnails could not be created.".to_owned())),
            ),
        });
        Ok(())
    }
}

/// Records the end of a thumbnail run.
pub struct Thumbnailed;

impl Command for Thumbnailed {
    const ID: &'static str = "video_tools.thumbnailed";
    type Params = DoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.video_tools.thumbnailed")
    }

    fn run(ctx: &mut Ctx, p: DoneParams) -> Result<(), CommandError> {
        ctx.write::<VideoState, _>(|s| {
            // An older run answered late: drop it
            if p.generation != s.thumbnailer.generation {
                return;
            }
            // The helper tells a stop and a missing FFmpeg apart from a failure
            let status = thumbnail_status_after(p.ok, &p.files, p.message.as_deref(), p.refusal.as_deref());
            // Map the helper's status to the word the windows show
            s.thumbnailer.status = match status {
                ThumbnailStatus::Done { .. } => "done",
                ThumbnailStatus::Cancelled => "cancelled",
                ThumbnailStatus::NoFfmpeg => "noffmpeg",
                ThumbnailStatus::Failed { .. } => "failed",
                ThumbnailStatus::Idle | ThumbnailStatus::Running => "idle",
            };
            // A finished run is at 100
            if p.ok {
                s.thumbnailer.progress = 100;
            }
            s.thumbnailer.files = p.files;
            s.thumbnailer.message = p.message;
        })
    }
}

/// Asks the running thumbnail job to stop.
pub struct StopThumbnails;

impl Command for StopThumbnails {
    const ID: &'static str = "video_tools.stop_thumbnails";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.video_tools.stop_thumbnails")
    }

    fn enabled(view: &ReadView, _p: &NoParams) -> Result<(), Message> {
        // Only a running job can be stopped
        match view.get::<VideoState>() {
            Some(s) if s.thumbnailer.is_running() => Ok(()),
            Some(_) | None => Err(message(NOTHING_RUNNING)),
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        // The command may be sent without the UI's enabled check
        if !ctx.read::<VideoState>()?.thumbnailer.is_running() {
            return Err(CommandError::Disabled(message(NOTHING_RUNNING)));
        }
        current_token(&env(ctx)?.0.thumbnails_cancel).cancel();
        ctx.write::<VideoState, _>(|s| s.thumbnailer.status = "stopping")
    }
}

/// Registers the commands.
pub fn install_commands(ins: &mut Installer) -> Result<(), InstallError> {
    // The window openers of the two jobs
    ins.command::<OpenConverter>()?;
    ins.command::<OpenThumbnailer>()?;
    // The converter
    ins.command::<Convert>()?;
    ins.command::<Converted>()?;
    ins.command::<StopConvert>()?;
    // The thumbnailer
    ins.command::<Thumbnails>()?;
    ins.command::<Thumbnailed>()?;
    ins.command::<StopThumbnails>()?;
    Ok(())
}
