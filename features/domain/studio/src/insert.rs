//! Puts another recording into the timeline. The editor knows one recording, so both become one new file: the open one, whose times
//! stay as they are, and the other one behind it.
//!
//! Original: none (deviation X19, plan v8 U-20).

use crate::commands::{NoParams, StudioEnv, StudioState, StudioStatus, chosen_ffmpeg};
use crate::decode::{DecodeError, FrameSource};
use crate::open::{RECORDLY, display_name, read_project, read_telemetry};
use crate::recordly_sound::join_sounds;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_cursor_telemetry::{Sample, append, telemetry_path, to_json};
use sx_ffmpeg::{CombineInput, CombinePart, build_combine_args, fit_inside};
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_studio_model::Footage;

/// The end of the name of the folder with the files the editor makes for a recording.
const MEDIA: &str = ".media";

/// Why the recordings were not combined.
#[derive(Debug, thiserror::Error)]
pub enum InsertError {
    /// The file is no session, project or video.
    #[error("the file cannot be read")]
    Unreadable,
    /// One of the recordings cannot be decoded.
    #[error(transparent)]
    Decode(#[from] DecodeError),
    /// FFmpeg ended early; the text is what it said.
    #[error("the recordings were not combined: {0}")]
    Encoder(String),
    /// A file or process could not be used.
    #[error(transparent)]
    Platform(#[from] PlatformError),
}

/// The new file and what it holds.
pub struct Combined {
    /// The file with both recordings.
    pub video: String,
    /// The same, open.
    pub source: FrameSource,
    /// The cursor in both.
    pub samples: Vec<Sample>,
    /// The other recording in the new file.
    pub footage: Footage,
}

/// The folder for the new files of the recording `video`; it is made when it is missing.
pub(crate) fn media_folder(fs: &dyn FileSystem, video: &str) -> Result<PathBuf, PlatformError> {
    let video = Path::new(video);
    let inside = |folder: &Path| folder.to_string_lossy().ends_with(MEDIA);
    // A file that was combined before is in the folder already
    let folder = match video.parent().filter(|folder| inside(folder)) {
        Some(folder) => folder.to_path_buf(),
        None => video.with_file_name(display_name(&video.to_string_lossy()) + MEDIA),
    };
    fs.create_dir_all(&folder)?;
    Ok(folder)
}

/// The first free name `<name>-N.<end>` for a file made for the recording `video`.
pub(crate) fn free_name(
    fs: &dyn FileSystem,
    video: &str,
    name: &str,
    end: &str,
) -> Result<PathBuf, PlatformError> {
    let folder = media_folder(fs, video)?;
    let mut number = 1;
    // Every file stays, because undo and older projects may need it
    loop {
        let path = folder.join(format!("{name}-{number}.{end}"));
        // Nothing is ever written over
        if fs.stat(&path).is_err() {
            return Ok(path);
        }
        number += 1;
    }
}

/// How many pictures at `fps` hold all of `ms`.
fn frames_in(ms: u64, fps: f64) -> u64 {
    (ms as f64 * fps / 1000.0).ceil() as u64
}

/// Writes a new file with the recording `video` and the one behind `path`, and its telemetry. `video` and `path` are not touched.
///
/// # Errors
/// [`InsertError`].
pub fn combine(
    runner: &Arc<dyn ProcessRunner>,
    fs: &dyn FileSystem,
    ffmpeg: &str,
    video: &str,
    path: &str,
) -> Result<Combined, InsertError> {
    let mut other = read_project(fs, path).ok_or(InsertError::Unreadable)?;
    // A Recordly project keeps its sound beside the video
    if path.ends_with(RECORDLY)
        && let Some(joined) = join_sounds(runner, fs, ffmpeg, &other.video_path)?
    {
        other.video_path = joined;
    }
    let first = FrameSource::open(Arc::clone(runner), ffmpeg, Path::new(video))?;
    let second = FrameSource::open(Arc::clone(runner), ffmpeg, Path::new(&other.video_path))?;
    let (fps, size) = (first.fps(), first.size());
    let part = |input: &str, source: &FrameSource| CombinePart {
        input: input.to_owned(),
        tracks: source.sounds().to_vec(),
        frames: frames_in(source.duration_ms(), fps),
    };
    let input = CombineInput {
        first: part(video, &first),
        second: part(&other.video_path, &second),
        size,
        fps,
        output: String::new(),
    };
    let output = free_name(fs, video, "combined", "mkv")?;
    let unfinished = output.with_extension("part");
    let request = SpawnRequest {
        program: ffmpeg.to_owned(),
        args: build_combine_args(&CombineInput {
            output: unfinished.to_string_lossy().into_owned(),
            ..input.clone()
        }),
        ..SpawnRequest::default()
    };
    let ended = runner.spawn(request)?.wait()?;
    // Half a file is of no use
    if ended.code != Some(0) {
        let _ = fs.delete(&unfinished);
        let said = String::from_utf8_lossy(&ended.stderr);
        // The last line of FFmpeg says what went wrong
        return Err(InsertError::Encoder(
            said.lines().last().unwrap_or_default().to_owned(),
        ));
    }
    fs.rename(&unfinished, &output)?;
    let starts_at = input.first.frames as f64 * 1000.0 / fps;
    let shown = fit_inside(second.size(), size);
    let share = (
        f64::from(shown.0) / f64::from(size.0.max(1)),
        f64::from(shown.1) / f64::from(size.1.max(1)),
    );
    let samples = append(
        read_telemetry(fs, video),
        &read_telemetry(fs, &other.video_path),
        starts_at,
        share,
    );
    let combined = output.to_string_lossy().into_owned();
    // A recording without telemetry gets no empty file
    if !samples.is_empty() {
        fs.write_atomic(
            Path::new(&telemetry_path(&combined)),
            to_json(&samples).as_bytes(),
            false,
        )?;
    }
    // What the other one leaves out at its ends stays out; its countdown is the usual case
    let offset = starts_at.round() as i64;
    let end = offset + i64::try_from(second.duration_ms()).unwrap_or(i64::MAX - offset);
    other.editor.bind_footage(end - offset);
    let clips = &other.editor.clips;
    let footage = Footage {
        min_ms: offset,
        max_ms: end,
        start_ms: offset + clips.iter().map(|clip| clip.source_start()).min().unwrap_or(0),
        end_ms: (offset + clips.iter().map(|clip| clip.source_end()).max().unwrap_or(0)).min(end),
    };
    Ok(Combined {
        source: FrameSource::open(Arc::clone(runner), ffmpeg, &output)?,
        video: combined,
        samples,
        footage,
    })
}

/// Parameters of `studio.insert`.
#[derive(Deserialize, Serialize)]
pub struct InsertParams {
    /// A session, a project or a video.
    pub path: String,
    /// The place on the timeline; the recording goes to the nearest cut.
    pub at: i64,
}

/// Puts another recording into the timeline.
pub struct Insert;

impl Command for Insert {
    const ID: &'static str = "studio.insert";
    type Params = InsertParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.insert")
    }

    fn run(ctx: &mut Ctx, p: InsertParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        // One at a time, because the next one needs the file of this one
        let (Some(project), StudioStatus::Ready, false) = (&state.project, state.status, state.inserting)
        else {
            return Err(CommandError::InvalidParams(
                "no recording is open, or one is being inserted".to_owned(),
            ));
        };
        let (run, video) = (state.opens, project.video_path.clone());
        // The parts are joined by a job, because that takes a while
        let env = ctx.read::<StudioEnv>()?.clone();
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        ctx.write::<StudioState, _>(|s| {
            s.inserting = true;
            s.notice = None;
        })?;
        let answer = move || CommandRequest {
            id: "studio.inserted".into(),
            params: json!({}),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.insert",
            run: Box::new(move |_env| {
                let combined = (env.hub.ffmpeg)(chosen.as_deref()).and_then(|ffmpeg| {
                    combine(&env.hub.process, &*env.hub.fs, &ffmpeg, &video, &p.path).ok()
                });
                env.put_combined(combined.map(|combined| (run, p.at, combined)));
                answer()
            }),
            failure: answer(),
        });
        Ok(())
    }
}

/// The job has combined the recordings.
pub struct Inserted;

impl Command for Inserted {
    const ID: &'static str = "studio.inserted";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.inserted")
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        let state = ctx.read::<StudioState>()?;
        let opens = state.opens;
        let project = state.project.clone();
        let combined = env.take_combined();
        // Another recording was opened meanwhile: the new file belongs to nothing
        let (Some((run, at, combined)), Some(project)) = (combined, project) else {
            return ctx.write::<StudioState, _>(|s| {
                // Only the recording that waited is told
                if s.inserting {
                    s.say("studio-insert-failed");
                }
                s.inserting = false;
            });
        };
        // Its answer comes too late
        if run != opens {
            return Ok(());
        }
        let mut project = project.as_ref().clone();
        project.video_path.clone_from(&combined.video);
        let id = project.editor.insert_clip(at, &combined.footage);
        let start = project.editor.clips.iter().find(|clip| clip.id == id);
        let start = start.map_or(0, |clip| clip.start_ms);
        env.hub
            .replace(combined.source, combined.samples, &project.editor);
        env.hub.seek(start.max(0).unsigned_abs());
        ctx.write::<StudioState, _>(|s| {
            s.inserting = false;
            s.selection.clip = Some(id);
        })?;
        crate::edit::commit(ctx, project, false)
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Insert>()?;
    ins.command::<Inserted>()
}
