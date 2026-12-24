//! Writes the timeline as a video file: decode, draw the scene, encode. The preview uses the same scene (RL-EX-01).
//!
//! Original: none (deviation X19, plan v8 K-09).

use crate::decode::{DecodeError, FrameSource};
use crate::draw_frames::{Order, draw_in_order};
use crate::gif::{GifLook, GifRun, Shrunk};
use crate::open::read_telemetry;
use crate::scene::{Assets, Footage, ProjectScene};
use crate::timeline::TimelineFrames;
use crate::webcam_track::{WebcamFile, WebcamFrames, get_backdrop};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_cursor_telemetry::Sample;
use sx_ffmpeg::{ExportArgsInput, ExportSound, Music, Packing, SoundPiece, TrackLevel, build_export_args};
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::process::{PipedProcess, ProcessRunner, SpawnRequest};
use sx_raster::RasterError;
use sx_studio_model::{
    AudioRegion, Clip, Editor, Project, ShownCue, effective_speed, timeline_duration, timeline_to_output,
    to_srt, to_vtt,
};

/// The kind of file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// A video with sound.
    Mp4(Packing),
    /// A GIF.
    Gif(GifLook),
}

impl FileKind {
    /// The ending of its name.
    pub fn extension(self) -> &'static str {
        // One ending each
        match self {
            Self::Mp4(_) => "mp4",
            Self::Gif(_) => "gif",
        }
    }
}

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
    /// MP4 or GIF.
    pub kind: FileKind,
    /// The file to write.
    pub output: String,
    /// Write the captions as `.srt` and `.vtt` beside it.
    pub captions: bool,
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

/// The sound of one clip, cut where a speed region begins or ends, with the loudness the user gave each track in it.
fn clip_pieces(editor: &Editor, clip: &Clip, tracks: &[String], duration_ms: i64) -> Vec<SoundPiece> {
    let speeds = &editor.speeds;
    let levels = tracks.iter().map(|track| {
        let sound = editor.source_audio(&clip.id, track);
        TrackLevel {
            volume: sound.volume,
            normalize: sound.normalize,
        }
    });
    let levels: Vec<TrackLevel> = levels.collect();
    let mut edges: Vec<i64> = speeds
        .iter()
        .flat_map(|region| [region.start_ms, region.end_ms])
        .filter(|edge| clip.start_ms < *edge && *edge < clip.end_ms)
        .chain([clip.start_ms, clip.end_ms])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let source =
        |time: i64| clip.source_start() + ((time - clip.start_ms) as f64 * clip.safe_speed()).round() as i64;
    let ends = edges.iter().skip(1);
    // One piece per speed
    edges
        .iter()
        .zip(ends)
        .map(|(from, to)| SoundPiece {
            at_ms: timeline_to_output(*from as f64, speeds, duration_ms).round() as i64,
            from_ms: source(*from),
            to_ms: source(*to),
            speed: effective_speed(*from, std::slice::from_ref(clip), speeds),
            levels: levels.clone(),
        })
        .collect()
}

/// What the clip `id` plays, from its own beginning, and its length in the video. `None` when it has no sound.
pub(crate) fn clip_sound(project: &Project, source: &FrameSource, id: &str) -> Option<(ExportSound, i64)> {
    let (clips, speeds) = (&project.editor.clips, &project.editor.speeds);
    let duration = timeline_duration(clips, i64::try_from(source.duration_ms()).unwrap_or(i64::MAX));
    let clip = clips.iter().find(|clip| clip.id == id && !clip.muted)?;
    let mut pieces = clip_pieces(&project.editor, clip, source.sounds(), duration);
    let output = |time: i64| timeline_to_output(time as f64, speeds, duration).round() as i64;
    let start = output(clip.start_ms);
    // The file begins with the clip
    for piece in &mut pieces {
        piece.at_ms -= start;
    }
    let heard = pieces
        .iter()
        .any(|piece| piece.levels.iter().any(|level| level.volume > 0.0));
    let sound = ExportSound {
        input: project.video_path.clone(),
        tracks: source.sounds().len(),
        pieces,
        music: Vec::new(),
    };
    heard.then_some((sound, output(clip.end_ms) - start))
}

/// The sound of the clips that are not muted, cut where a speed region begins or ends; a timeline without clips plays the
/// recording as it is.
pub(crate) fn sound_of(editor: &Editor, source: &FrameSource, duration_ms: i64) -> ExportSound {
    let speeds = &editor.speeds;
    // Without clips the whole recording is one
    let whole = [Clip {
        end_ms: i64::try_from(source.duration_ms()).unwrap_or(i64::MAX),
        ..Clip::default()
    }];
    let own = &editor.clips;
    // A project without cuts plays all of it
    let clips: &[Clip] = if own.is_empty() { &whole } else { own };
    // Muted clips leave silence
    let heard = clips.iter().filter(|clip| !clip.muted);
    let pieces = heard
        .flat_map(|clip| clip_pieces(editor, clip, source.sounds(), duration_ms))
        .collect();
    let output = |time: i64| timeline_to_output(time as f64, speeds, duration_ms).round() as i64;
    // What lies behind the end of the timeline is not heard
    let heard = |region: &&AudioRegion| region.start_ms < duration_ms && region.volume > 0.0;
    let regions = editor.audio.iter().filter(heard);
    let music = regions
        .map(|region| Music {
            input: region.audio_path.clone(),
            at_ms: output(region.start_ms),
            length_ms: output(region.end_ms) - output(region.start_ms),
            volume: region.volume,
            normalize: region.normalize,
        })
        .collect();
    ExportSound {
        input: source.file().to_owned(),
        tracks: source.sounds().len(),
        pieces,
        music,
    }
}

/// The name a file has until it is complete.
fn part_of(output: &str, extension: &str) -> String {
    let path = Path::new(output).with_extension(format!("part.{extension}"));
    path.to_string_lossy().into_owned()
}

/// Writes the GIF of `job` to `part`: the exact pictures first, the palette from all of them after that.
fn write_gif(
    (runner, fs): (&Arc<dyn ProcessRunner>, &dyn FileSystem),
    (job, look): (&ExportJob, GifLook),
    files: &Files,
    part: &str,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(i64, Option<Shrunk>), ExportError> {
    let video = part_of(&job.output, "mkv");
    let mut shrunk = None;
    let duration =
        write_video(runner, job, files, &video, cancel, on_progress).and_then(|(duration, size)| {
            let run = GifRun {
                runner,
                fs,
                ffmpeg: &job.ffmpeg,
                cancel,
                video: &video,
                size,
            };
            shrunk = run.run(look, part)?;
            Ok(duration)
        });
    // It is large and nobody else reads it
    let _ = fs.delete(Path::new(&video));
    Ok((duration?, shrunk))
}

/// Writes the file of `job`. `on_progress` is called after every frame. A cancelled or failed export leaves no file. The answer says what
/// the smaller GIF saved, when one was asked for.
///
/// # Errors
/// [`ExportError`].
pub fn export(
    runner: &Arc<dyn ProcessRunner>,
    fs: &dyn FileSystem,
    job: &ExportJob,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Option<Shrunk>, ExportError> {
    let part = part_of(&job.output, job.kind.extension());
    let files = Files {
        assets: Assets::default().completed(fs, &job.project.editor),
        samples: read_telemetry(fs, &job.project.video_path).into(),
    };
    // Each kind has its own way to the unfinished file
    let written = match job.kind {
        FileKind::Mp4(_) => write_video(runner, job, &files, &part, cancel, on_progress)
            .map(|(duration_ms, _)| (duration_ms, None)),
        FileKind::Gif(look) => write_gif((runner, fs), (job, look), &files, &part, cancel, on_progress),
    };
    let written = written.and_then(|(duration_ms, shrunk)| {
        write_captions(fs, job, duration_ms)?;
        fs.rename(Path::new(&part), Path::new(&job.output))?;
        Ok(shrunk)
    });
    // Half a video is of no use to anyone
    if written.is_err() {
        let _ = fs.delete(Path::new(&part));
    }
    written
}

/// The captions at the times of the video, where speed regions make them shorter or longer.
pub fn video_captions(project: &Project, duration_ms: i64) -> Vec<ShownCue> {
    let speeds = &project.editor.speeds;
    let output = |time: i64| timeline_to_output(time as f64, speeds, duration_ms).round() as i64;
    let mut cues = project.editor.shown_captions();
    // The words are not in the files
    for cue in &mut cues {
        cue.start_ms = output(cue.start_ms);
        cue.end_ms = output(cue.end_ms);
    }
    cues
}

/// Writes the captions beside the video when they are asked for. A project without captions has nothing to write.
fn write_captions(fs: &dyn FileSystem, job: &ExportJob, duration_ms: i64) -> Result<(), ExportError> {
    let cues = video_captions(&job.project, duration_ms);
    // Not asked for, or nothing is said
    if !job.captions || cues.is_empty() {
        return Ok(());
    }
    // Both players' formats
    for (extension, text) in [("srt", to_srt(&cues)), ("vtt", to_vtt(&cues))] {
        let path = Path::new(&job.output).with_extension(extension);
        fs.write_atomic(&path, text.as_bytes(), false)?;
    }
    Ok(())
}

/// What is read once before the first frame.
struct Files {
    assets: Assets,
    /// The cursor in the recording.
    samples: Arc<[Sample]>,
}

/// Decodes, draws and encodes every frame into `part`; answers the length of the timeline and the size of the pictures.
fn write_video(
    runner: &Arc<dyn ProcessRunner>,
    job: &ExportJob,
    files: &Files,
    part: &str,
    cancel: &dyn Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(i64, (u32, u32)), ExportError> {
    let video = Path::new(&job.project.video_path);
    let source = FrameSource::open(Arc::clone(runner), &job.ffmpeg, video)?;
    let editor = &job.project.editor;
    let webcam = WebcamFile::default().open(runner, &job.ffmpeg, &editor.webcam);
    let behind = get_backdrop(&editor.frame);
    let backdrop = WebcamFile::default().open(runner, &job.ffmpeg, &behind);
    let footage = Footage {
        size: source.size(),
        duration_ms: source.duration_ms(),
        samples: &files.samples,
        webcam: webcam.as_deref().map(FrameSource::size),
        backdrop: backdrop.as_deref().map(FrameSource::size),
    };
    let scene = ProjectScene::new(editor, &files.assets, &footage, job.longest)?;
    let pair = webcam.as_deref().zip(scene.webcam);
    let mut faces = pair.map(|(webcam, size)| WebcamFrames::new(&editor.webcam, webcam, size));
    let pair = backdrop.as_deref().zip(scene.backdrop);
    let mut scenery = pair.map(|(video, size)| WebcamFrames::new(&behind, video, size));
    let timeline = (&*editor.clips, &*editor.speeds);
    let mut frames = TimelineFrames::new(&source, timeline, f64::from(job.fps), scene.decoded);
    let duration_ms = frames.duration_ms();
    // A GIF has no sound and is made from exact pictures
    let (packing, sound) = match job.kind {
        FileKind::Mp4(packing) => (packing, sound_of(&job.project.editor, &source, duration_ms)),
        FileKind::Gif(_) => (Packing::Lossless, ExportSound::default()),
    };
    let request = SpawnRequest {
        program: job.ffmpeg.clone(),
        args: build_export_args(&ExportArgsInput {
            size: scene.canvas(),
            fps: job.fps,
            duration_ms: frames.output_ms().round() as i64,
            sound,
            packing,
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
    let decode = move || {
        // No picture is left
        let Some((at, frame)) = frames.advance()? else {
            return Ok(None);
        };
        Ok(Some(Order {
            at,
            frame: frame.clone(),
            webcam: faces.as_mut().and_then(|faces| faces.at(at.source_ms)).cloned(),
            // The video behind runs with the clock of the finished video
            backdrop: scenery
                .as_mut()
                .and_then(|scenery| scenery.at(at.output_ms))
                .cloned(),
        }))
    };
    let encoded = std::thread::scope(|scope| {
        // One frame of the output after the other
        for picture in draw_in_order(scope, &scene, decode) {
            // Between two frames, so that no picture is half written
            if cancel.is_cancelled() {
                control.kill_tree()?;
                control.wait()?;
                // The caller removes the unfinished file
                return Err(ExportError::Cancelled);
            }
            // An encoder that ended closes its pipe; its exit code and last words are read below
            if stdin.write_all(picture?.data()).is_err() {
                break;
            }
            progress.done += 1;
            on_progress(progress);
        }
        Ok(())
    });
    encoded?;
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
    Ok((duration_ms, scene.canvas()))
}
