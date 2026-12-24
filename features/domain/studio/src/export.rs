//! Writes the timeline as a video file: decode, draw the scene, encode. The preview uses the same scene (RL-EX-01).
//!
//! Original: none (deviation X19, plan v8 K-09).

use crate::decode::{DecodeError, FrameSource};
use crate::hub::decode_size;
use crate::timeline::TimelineFrames;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_beautify::BackgroundSources;
use sx_contracts::cancel::Cancel;
use sx_ffmpeg::{ExportArgsInput, ExportSound, SoundPiece, build_export_args};
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::process::{PipedProcess, ProcessRunner, SpawnRequest};
use sx_raster::{RasterError, RgbaImage};
use sx_studio_model::{Clip, Project};
use sx_studio_scene::{SceneRenderer, canvas_size};

/// What to export.
#[derive(Clone, Debug)]
pub struct ExportJob {
    /// The FFmpeg to use.
    pub ffmpeg: String,
    /// The project; its video path is absolute.
    pub project: Project,
    /// The longer side of the picture; `None` keeps the size of the recording.
    pub longest: Option<u32>,
    /// Pictures per second.
    pub fps: u32,
    /// The MP4 to write.
    pub output: String,
}

/// How far an export is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Frames written.
    pub done: u64,
    /// Frames of the whole video.
    pub total: u64,
}

/// Why there is no file.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// The user stopped it.
    #[error("the export was cancelled")]
    Cancelled,
    /// The recording cannot be read.
    #[error(transparent)]
    Decode(#[from] DecodeError),
    /// The scene cannot be drawn.
    #[error(transparent)]
    Draw(#[from] RasterError),
    /// FFmpeg ended early; the text is what it said.
    #[error("the encoder failed: {0}")]
    Encoder(String),
    /// A file or process could not be used.
    #[error(transparent)]
    Platform(#[from] PlatformError),
}

/// The sound of the clips that are not muted; a timeline without clips plays the recording as it is.
fn sound_of(project: &Project, source: &FrameSource) -> ExportSound {
    let piece = |clip: &Clip| SoundPiece {
        at_ms: clip.start_ms,
        from_ms: clip.source_start(),
        to_ms: clip.source_end(),
        speed: clip.safe_speed(),
    };
    let clips = &project.editor.clips;
    // Without clips the whole recording is one
    let whole = Clip {
        end_ms: i64::try_from(source.duration_ms()).unwrap_or(i64::MAX),
        ..Clip::default()
    };
    ExportSound {
        input: project.video_path.clone(),
        tracks: source.sounds(),
        // Muted clips leave silence
        pieces: if clips.is_empty() {
            vec![piece(&whole)]
        } else {
            clips.iter().filter(|clip| !clip.muted).map(piece).collect()
        },
    }
}

/// The name the file has until it is complete.
fn part_of(output: &str) -> String {
    let path = Path::new(output);
    path.with_extension("part.mp4").to_string_lossy().into_owned()
}

/// Writes the video of `job`. `on_progress` is called after every frame. A cancelled or failed export leaves no file.
///
/// # Errors
/// [`ExportError`].
pub fn export(
    runner: &Arc<dyn ProcessRunner>,
    fs: &dyn FileSystem,
    job: &ExportJob,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), ExportError> {
    let part = part_of(&job.output);
    let written = write_video(runner, job, &part, cancel, on_progress)
        .and_then(|()| Ok(fs.rename(Path::new(&part), Path::new(&job.output))?));
    // Half a video is of no use to anyone
    if written.is_err() {
        let _ = fs.delete(Path::new(&part));
    }
    written
}

/// Decodes, draws and encodes every frame into `part`.
fn write_video(
    runner: &Arc<dyn ProcessRunner>,
    job: &ExportJob,
    part: &str,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), ExportError> {
    let video = Path::new(&job.project.video_path);
    let source = FrameSource::open(Arc::clone(runner), &job.ffmpeg, video)?;
    let look = &job.project.editor.frame;
    let canvas = canvas_size(look, source.size(), job.longest);
    let scene = SceneRenderer::new(look, &BackgroundSources::default(), source.size(), canvas)?;
    let size = decode_size(look, source.size(), scene.layout());
    let mut frames = TimelineFrames::new(&source, &job.project.editor.clips, job.fps, size);
    let request = SpawnRequest {
        program: job.ffmpeg.clone(),
        args: build_export_args(&ExportArgsInput {
            size: canvas,
            fps: job.fps,
            duration_ms: frames.duration_ms(),
            sound: sound_of(&job.project, &source),
            output: part.to_owned(),
        }),
        ..SpawnRequest::default()
    };
    // Dropping the control on any early return kills the encoder
    let PipedProcess {
        mut stdin, control, ..
    } = runner.spawn_piped(request)?;
    let mut progress = Progress {
        done: 0,
        total: frames.total(),
    };
    // One frame of the output after the other
    while let Some((time_ms, frame)) = frames.advance()? {
        // Between two frames, so that no picture is half written
        if cancel.is_cancelled() {
            control.kill_tree()?;
            control.wait()?;
            // The caller removes the unfinished file
            return Err(ExportError::Cancelled);
        }
        let picture = RgbaImage::new(frame.width, frame.height, frame.rgba.clone())?;
        // An encoder that ended closes its pipe; its exit code and last words are read below
        if stdin
            .write_all(scene.render(&picture, time_ms, &[])?.data())
            .is_err()
        {
            break;
        }
        progress.done += 1;
        on_progress(progress);
    }
    // The end of the input lets the encoder finish the file
    drop(stdin);
    let output = control.wait()?;
    // Anything but a clean end is a failure
    if output.code != Some(0) {
        let log = String::from_utf8_lossy(&output.stderr);
        return Err(ExportError::Encoder(
            log.lines().last().unwrap_or_default().to_owned(),
        ));
    }
    Ok(())
}
