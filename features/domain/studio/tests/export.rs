//! The export against a real FFmpeg (plan v8 K-09; `Recordly-analysis.md` lines 352-366). Without an installed FFmpeg the tests
//! say so and stop.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use sx_beautify::BackgroundSources;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_feature_studio::decode::FrameSource;
use sx_feature_studio::export::{ExportError, ExportJob, FileKind, export};
use sx_feature_studio::gif::{GifLook, Shrunk};
use sx_feature_studio::open::read_project;
use sx_platform::error::PlatformResult;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::{Process as Running, ProcessRunner, SpawnRequest};
use sx_raster::RgbaImage;
use sx_studio_model::{AudioRegion, Clip, Project, SourceAudio, SpeedRegion, timeline_duration};
use sx_studio_scene::{SceneRenderer, Shot, canvas_size};

/// An installed program of the FFmpeg package.
fn tool(name: &str) -> Option<String> {
    let found = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .into_iter()
        .map(|folder| format!("{folder}/{name}"))
        .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    if found.is_none() {
        eprintln!("skipped: no {name} installed");
    }
    found
}

fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/studio")
        .join(name)
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn project() -> Project {
    read_project(&NativeFileSystem, &fixture("project-v1.sxstudio")).unwrap()
}

/// A folder of its own for each test.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("sx-studio-export-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn job(ffmpeg: &str, project: Project, output: &Path) -> ExportJob {
    ExportJob {
        ffmpeg: ffmpeg.to_owned(),
        project,
        // Small pictures keep the test short
        longest: Some(320),
        fps: 30,
        output: output.to_string_lossy().into_owned(),
        captions: false,
        kind: FileKind::Mp4(sx_ffmpeg::Packing::Steady),
    }
}

fn run(
    job: &ExportJob,
    cancel: &CancelToken,
    on_frame: impl FnMut(u64, u64),
) -> Result<Option<Shrunk>, ExportError> {
    run_with(Arc::new(NativeProcessRunner), job, cancel, on_frame)
}

fn run_with(
    runner: Arc<dyn ProcessRunner>,
    job: &ExportJob,
    cancel: &CancelToken,
    mut on_frame: impl FnMut(u64, u64),
) -> Result<Option<Shrunk>, ExportError> {
    export(&runner, &NativeFileSystem, job, cancel, &mut |progress| {
        on_frame(progress.done, progress.total);
    })
}

/// `key=value` lines of ffprobe.
fn probe(ffprobe: &str, file: &Path, entries: &str, stream: &str) -> Vec<String> {
    let output = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            stream,
            "-count_frames",
            "-show_entries",
            entries,
        ])
        .args(["-of", "default=noprint_wrappers=1"])
        .arg(file)
        .output()
        .unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The loudness in dB of a stretch of the sound around one frequency.
fn level(ffmpeg: &str, file: &Path, from: f64, seconds: f64, hertz: u32) -> f64 {
    // Everything but this tone is taken away first
    let filter = format!("bandpass=f={hertz}:width_type=h:w=40,volumedetect");
    let output = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-nostdin",
            "-ss",
            &from.to_string(),
            "-t",
            &seconds.to_string(),
            "-i",
        ])
        .arg(file)
        .args(["-vn", "-af", &filter, "-f", "null", "-"])
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    let text = log
        .split("mean_volume: ")
        .nth(1)
        .unwrap_or_else(|| panic!("no level: {log}"));
    text.split(' ').next().unwrap().parse().unwrap()
}

/// IT-K09-3: the fixture project has clips of 4 s and, at double speed, 3 s. Covers: [F-RL-EX-07][F-RL-EX-08]
#[test]
fn the_file_is_as_long_as_the_timeline_even_and_bt709() {
    // Nothing to test without it
    let (Some(ffmpeg), Some(ffprobe)) = (tool("ffmpeg"), tool("ffprobe")) else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("probe");
    let output = folder.join("a.mp4");
    let project = project();
    assert_eq!(timeline_duration(&project.editor.clips, 10_000), 7000);
    let mut seen = Vec::new();
    run(
        &job(&ffmpeg, project, &output),
        &CancelToken::default(),
        |done, total| seen.push((done, total)),
    )
    .unwrap();
    // Every frame is reported: 7 s x 30
    assert_eq!((seen.len(), seen[0], seen[209]), (210, (1, 210), (210, 210)));
    let video = probe(
        &ffprobe,
        &output,
        "stream=codec_name,width,height,pix_fmt,color_space,color_transfer,color_primaries,r_frame_rate,nb_read_frames",
        "v",
    );
    // The project is 16:9 with 320 as the longer side
    for line in [
        "codec_name=h264",
        "width=320",
        "height=180",
        "pix_fmt=yuv420p",
        "color_space=bt709",
        "color_transfer=bt709",
        "color_primaries=bt709",
        "r_frame_rate=30/1",
        "nb_read_frames=210",
    ] {
        assert!(video.contains(&line.to_owned()), "{line} is missing in {video:?}");
    }
    // The sound is as long as the picture, one frame of either codec more or less
    let sound = probe(&ffprobe, &output, "stream=duration", "a");
    let seconds: f64 = sound[0].trim_start_matches("duration=").parse().unwrap();
    assert!((seconds - 7.0).abs() <= 1.0 / 30.0, "{seconds} s of sound");
    // `+faststart`: the index stands before the pictures
    let bytes = std::fs::read(&output).unwrap();
    let find = |name: &[u8]| bytes.windows(4).position(|w| w == name).unwrap();
    assert!(find(b"moov") < find(b"mdat"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// Both sound tracks (440 and 880 Hz) are heard, at their own pitch also at double speed, and a muted clip is silent.
/// Covers: [F-RL-EX-08]
#[test]
fn the_sound_follows_the_clips() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("sound");
    let output = folder.join("a.mp4");
    let mut project = project();
    let clip = |start_ms: i64, end_ms: i64, source: i64, speed: f64, muted: bool| Clip {
        id: format!("c{start_ms}"),
        start_ms,
        end_ms,
        source_start_ms: Some(source),
        speed,
        muted,
        ..Clip::default()
    };
    // Normal, double speed, muted
    project.editor.clips = vec![
        clip(0, 1000, 0, 1.0, false),
        clip(1000, 2000, 4000, 2.0, false),
        clip(2000, 3000, 7000, 1.0, true),
    ];
    run(
        &job(&ffmpeg, project, &output),
        &CancelToken::default(),
        |_, _| (),
    )
    .unwrap();
    // The middle of each clip
    for (from, heard) in [(0.2, true), (1.2, true), (2.2, false)] {
        for hertz in [440, 880] {
            let level = level(&ffmpeg, &output, from, 0.6, hertz);
            assert_eq!(level > -45.0, heard, "{hertz} Hz at {from} s: {level} dB");
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// U-15: a speed region shortens the video, and the sound keeps its pitch and its place. Covers: [F-RL-TL-05][F-RL-EX-08]
#[test]
fn a_speed_region_shortens_the_file() {
    // Nothing to test without it
    let (Some(ffmpeg), Some(ffprobe)) = (tool("ffmpeg"), tool("ffprobe")) else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("speed");
    let output = folder.join("a.mp4");
    let mut project = project();
    let clip = |start_ms: i64, end_ms: i64, muted: bool| Clip {
        id: format!("c{start_ms}"),
        start_ms,
        end_ms,
        source_start_ms: Some(start_ms),
        muted,
        ..Clip::default()
    };
    // The region covers the second half of the first clip: 1 s + 1 s / 2 heard, then 1 s of silence
    project.editor.clips = vec![clip(0, 2000, false), clip(2000, 3000, true)];
    project.editor.speeds = vec![SpeedRegion {
        id: "s".into(),
        start_ms: 1000,
        end_ms: 2000,
        speed: 2.0,
    }];
    run(
        &job(&ffmpeg, project, &output),
        &CancelToken::default(),
        |_, _| (),
    )
    .unwrap();
    let frames = probe(&ffprobe, &output, "stream=nb_read_frames", "v");
    assert_eq!(frames, ["nb_read_frames=75"]);
    // Normal, double speed, after both
    for (from, heard) in [(0.3, true), (1.1, true), (1.7, false)] {
        let level = level(&ffmpeg, &output, from, 0.3, 440);
        assert_eq!(level > -45.0, heard, "440 Hz at {from} s: {level} dB");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// IT-U17-3: a sound file is heard only in its region, and the file stays as long as the timeline. Covers: [F-RL-TL-07][F-RL-EX-08]
#[test]
fn music_is_heard_in_its_region() {
    // Nothing to test without it
    let (Some(ffmpeg), Some(ffprobe)) = (tool("ffmpeg"), tool("ffprobe")) else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("music");
    let (music, output) = (folder.join("m.wav"), folder.join("a.mp4"));
    // A tone the recording does not have
    let made = Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=2000:duration=5",
        ])
        .arg(&music)
        .status()
        .unwrap();
    assert!(made.success());
    let mut project = project();
    project.editor.audio = vec![AudioRegion {
        id: "m".into(),
        start_ms: 2000,
        end_ms: 4000,
        audio_path: music.to_string_lossy().into_owned(),
        ..AudioRegion::default()
    }];
    run(
        &job(&ffmpeg, project, &output),
        &CancelToken::default(),
        |_, _| (),
    )
    .unwrap();
    // Before, inside and after the region
    for (from, heard) in [(1.0, false), (2.2, true), (3.2, true), (4.3, false)] {
        let level = level(&ffmpeg, &output, from, 0.6, 2000);
        assert_eq!(level > -40.0, heard, "2000 Hz at {from} s: {level} dB");
    }
    let sound = probe(&ffprobe, &output, "stream=duration", "a");
    let seconds: f64 = sound[0].trim_start_matches("duration=").parse().unwrap();
    assert!((seconds - 7.0).abs() <= 1.0 / 30.0, "{seconds} s of sound");
    std::fs::remove_dir_all(folder).unwrap();
}

/// IT-U31-2: the microphone (880 Hz in the fixture) is silent in the second clip only; the system sound (440 Hz) goes on.
/// Covers: [F-RL-LK-14][F-RL-EX-08]
#[test]
fn a_track_is_silent_in_one_clip_only() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("tracks");
    let output = folder.join("a.mp4");
    let mut project = project();
    let clip = |id: &str, start_ms: i64| Clip {
        id: id.into(),
        start_ms,
        end_ms: start_ms + 2000,
        source_start_ms: Some(start_ms),
        ..Clip::default()
    };
    project.editor.clips = vec![clip("a", 0), clip("b", 2000)];
    let silent = SourceAudio {
        volume: 0.0,
        normalize: false,
    };
    assert!(project.editor.set_source_audio(Some("b"), "mic", silent));
    run(
        &job(&ffmpeg, project, &output),
        &CancelToken::default(),
        |_, _| (),
    )
    .unwrap();
    let levels = |hertz| [0.5, 2.5].map(|from| level(&ffmpeg, &output, from, 1.0, hertz));
    let (system, mic) = (levels(440), levels(880));
    assert!(system.iter().all(|level| *level > -40.0), "440 Hz {system:?} dB");
    assert!(mic[0] > -40.0 && mic[1] < -50.0, "880 Hz {mic:?} dB");
    std::fs::remove_dir_all(folder).unwrap();
}

/// The picture of the file is the scene the preview draws, for a time in the fast clip: 5 s on the timeline is 6 s in the
/// recording. Covers: [F-RL-EX-01]
#[test]
fn a_frame_of_the_file_is_the_scene_at_its_time() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("frame");
    let output = folder.join("a.mp4");
    let project = project();
    let look = project.editor.frame.clone();
    run(
        &job(&ffmpeg, project, &output),
        &CancelToken::default(),
        |_, _| (),
    )
    .unwrap();
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
    let file = FrameSource::open(Arc::clone(&runner), &ffmpeg, &output).unwrap();
    let written = file.frame_at(5000, (320, 180)).unwrap();
    // The scene from the recording itself
    let recording = FrameSource::open(runner, &ffmpeg, Path::new(&fixture("screen-720p30-10s.mkv"))).unwrap();
    let difference = |source_ms: u64| {
        let canvas = canvas_size(&look, recording.size(), Some(320));
        let scene =
            SceneRenderer::new(&look, &BackgroundSources::default(), recording.size(), canvas).unwrap();
        let frame = recording.frame_at(source_ms, (320, 180)).unwrap();
        let frame = RgbaImage::new(320, 180, frame.rgba.clone()).unwrap();
        let drawn = scene.render(&frame, &Shot::default(), &[]).unwrap();
        // Mean difference of all colour values
        let sum: u64 = drawn
            .data()
            .iter()
            .zip(&written.rgba)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        sum as f64 / written.rgba.len() as f64
    };
    let (right, wrong) = (difference(6000), difference(5000));
    // The encoder loses a little; another moment of the recording differs much more
    assert!(
        right < 4.0 && right * 2.0 < wrong,
        "right {right:.2}, other moment {wrong:.2}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

/// IT-K09-4: a cancelled export leaves nothing. Covers: [F-RL-EX-06]
#[test]
fn a_cancelled_export_leaves_no_file() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("cancel");
    let cancel = CancelToken::default();
    let result = run(
        &job(&ffmpeg, project(), &folder.join("a.mp4")),
        &cancel,
        |done, _| {
            // In the middle of the work
            if done == 20 {
                cancel.cancel();
            }
        },
    );
    assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

/// An encoder that fails says why and leaves nothing either. Covers: [F-RL-EX-06]
#[test]
fn a_failed_export_says_why() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    // A folder that does not exist
    let output = std::env::temp_dir().join("sx-no-such-folder/a.mp4");
    let result = run(
        &job(&ffmpeg, project(), &output),
        &CancelToken::default(),
        |_, _| (),
    );
    assert!(
        matches!(&result, Err(ExportError::Encoder(text)) if text.contains("No such file")),
        "{result:?}"
    );
}

/// IT-U38-4: the caption files stand beside the video and have its times: the region at double speed halves what lies in it.
/// Covers: [F-RL-EX-05]
#[test]
fn captions_are_written_beside_the_video() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("captions");
    let mut project = project();
    project.editor.clips.clear();
    project.editor.zooms.clear();
    project.editor.speeds = vec![SpeedRegion {
        id: "s".into(),
        start_ms: 0,
        end_ms: 2000,
        speed: 2.0,
    }];
    project.editor.captions.clear();
    project.editor.add_caption(1000, 3000, "one");
    project.editor.add_caption(4000, 5000, "two");
    let mut job = job(&ffmpeg, project, &folder.join("a.mp4"));
    job.captions = true;
    run(&job, &CancelToken::default(), |_, _| {}).unwrap();
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().collect();
    files.sort_by_key(|file| file.as_ref().unwrap().file_name());
    let names: Vec<_> = files.into_iter().map(|file| file.unwrap().file_name()).collect();
    assert_eq!(names, ["a.mp4", "a.srt", "a.vtt"]);
    // 1 s at double speed is 0.5 s; everything behind the region comes 1 s earlier
    let srt = std::fs::read_to_string(folder.join("a.srt")).unwrap();
    assert_eq!(
        srt,
        "1\n00:00:00,500 --> 00:00:02,000\none\n\n2\n00:00:03,000 --> 00:00:04,000\ntwo\n"
    );
}

/// A job that makes a GIF of the first second of a moving picture.
fn gif_job(ffmpeg: &str, folder: &Path, look: GifLook) -> ExportJob {
    // One second at normal speed, without zooms
    let mut project = project();
    project.editor.clips = vec![Clip {
        id: "one".into(),
        end_ms: 1000,
        ..Clip::default()
    }];
    project.editor.zooms.clear();
    project.editor.speeds.clear();
    let mut job = job(ffmpeg, project, &folder.join("a.gif"));
    (job.kind, job.fps) = (FileKind::Gif(look), 15);
    job
}

/// The names in a folder.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// IT-U42-1, IT-U42-2: the speed, the loop and the height that were asked for, and no other file is left. Covers: [F-RL-EX-03]
#[test]
fn a_gif_has_the_speed_the_loop_and_the_height() {
    // Nothing to test without them
    let (Some(ffmpeg), Some(ffprobe)) = (tool("ffmpeg"), tool("ffprobe")) else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("gif");
    // Once with the loop and once without
    for looped in [true, false] {
        let mut job = gif_job(
            &ffmpeg,
            &folder,
            GifLook {
                looped,
                optimize: false,
            },
        );
        job.longest = Some(sx_studio_model::GifSize::Medium.longest((1920, 1080)));
        assert_eq!(run(&job, &CancelToken::default(), |_, _| {}).unwrap(), None);
        assert_eq!(names(&folder), ["a.gif"]);
        let file = folder.join("a.gif");
        let lines = probe(
            &ffprobe,
            &file,
            "stream=height,r_frame_rate,nb_read_frames",
            "v:0",
        );
        assert!(lines.contains(&"height=720".to_owned()), "{lines:?}");
        assert!(lines.contains(&"r_frame_rate=15/1".to_owned()), "{lines:?}");
        // The block that makes a player start over; a zero means for ever
        let bytes = std::fs::read(&file).unwrap();
        let block = b"NETSCAPE2.0\x03\x01\x00\x00";
        let loops = bytes.windows(block.len()).any(|part| part == block);
        assert_eq!(loops, looped);
    }
}

/// Real FFmpeg, but the smaller GIF comes out as this test wants it.
struct OtherTry {
    /// Arguments in place of those of the try.
    args: Vec<String>,
}

impl ProcessRunner for OtherTry {
    fn spawn(&self, mut request: SpawnRequest) -> PlatformResult<Box<dyn Running>> {
        // The first GIF is written as it should be
        if let Some(output) = request.args.last().filter(|arg| arg.ends_with(".try.gif")) {
            let mut args = self.args.clone();
            args.push(output.clone());
            request.args = args;
        }
        NativeProcessRunner.spawn(request)
    }

    fn spawn_piped(&self, request: SpawnRequest) -> PlatformResult<sx_platform::process::PipedProcess> {
        NativeProcessRunner.spawn_piped(request)
    }
}

/// IT-U42-3: the smaller file takes the place of the full one; a larger one or a failed try leaves it. Covers: [F-RL-EX-03]
#[test]
fn a_gif_never_grows_when_it_is_made_smaller() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("smaller");
    let look = GifLook {
        looped: true,
        optimize: true,
    };
    let mut job = gif_job(&ffmpeg, &folder, look);
    job.longest = Some(640);
    let bytes = || std::fs::metadata(folder.join("a.gif")).unwrap().len();
    let saved = run(&job, &CancelToken::default(), |_, _| {}).unwrap().unwrap();
    assert!(saved.after < saved.before && !saved.failed, "{saved:?}");
    assert_eq!(bytes(), saved.after);
    assert_eq!(names(&folder), ["a.gif"]);
    // A try that is much larger
    let args = |text: &str| text.split(' ').map(str::to_owned).collect();
    let larger = OtherTry {
        args: args("-y -v error -f lavfi -i testsrc2=s=1280x720:r=15:d=2"),
    };
    let kept = run_with(Arc::new(larger), &job, &CancelToken::default(), |_, _| {});
    let kept = kept.unwrap().unwrap();
    assert_eq!((kept.after, kept.failed, kept.percent()), (kept.before, false, 0));
    assert_eq!(bytes(), saved.before);
    // A try that fails
    let broken = OtherTry {
        args: args("-y -v error -i /no/such/file"),
    };
    let kept = run_with(Arc::new(broken), &job, &CancelToken::default(), |_, _| {});
    let kept = kept.unwrap().unwrap();
    assert_eq!((kept.after, kept.failed), (kept.before, true));
    assert_eq!(names(&folder), ["a.gif"]);
}

/// Real FFmpeg, but reading the recording breaks off after some pictures.
#[cfg(unix)]
struct BrokenRecording;

#[cfg(unix)]
impl ProcessRunner for BrokenRecording {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Running>> {
        NativeProcessRunner.spawn(request)
    }

    fn spawn_piped(&self, mut request: SpawnRequest) -> PlatformResult<sx_platform::process::PipedProcess> {
        // The decoder writes to its standard output; the encoder writes a file
        if request.args.last().is_some_and(|arg| arg == "-") {
            request.program = "/bin/sh".to_owned();
            request.args = ["-c", "head -c 5000000 /dev/zero; exit 3"]
                .map(str::to_owned)
                .to_vec();
        }
        NativeProcessRunner.spawn_piped(request)
    }
}

/// N-04: a recording that cannot be read to its end gives an error and no file, never a shorter video that looks finished.
/// Covers: [F-RL-EX-06]
#[cfg(unix)]
#[test]
fn a_recording_that_breaks_off_leaves_no_file() {
    // Nothing to test without it
    let Some(ffmpeg) = tool("ffmpeg") else {
        // `tool` said so in the log
        return;
    };
    let folder = folder("broken");
    let job = job(&ffmpeg, project(), &folder.join("a.mp4"));
    let mut done = 0;
    let result = run_with(
        Arc::new(BrokenRecording),
        &job,
        &CancelToken::default(),
        |frame, _| {
            done = frame;
        },
    );
    assert!(matches!(result, Err(ExportError::Decode(_))), "{result:?}");
    // It really was in the middle
    assert!(done > 5, "{done}");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}
