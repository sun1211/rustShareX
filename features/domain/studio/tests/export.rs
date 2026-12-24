//! The export against a real FFmpeg (plan v8 K-09; `Recordly-analysis.md` lines 352-366). Without an installed FFmpeg the tests
//! say so and stop.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use sx_beautify::BackgroundSources;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_feature_studio::decode::FrameSource;
use sx_feature_studio::export::{ExportError, ExportJob, export};
use sx_feature_studio::open::read_project;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::ProcessRunner;
use sx_raster::RgbaImage;
use sx_studio_model::{Clip, Project, timeline_duration};
use sx_studio_scene::{SceneRenderer, canvas_size};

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
    }
}

fn run(job: &ExportJob, cancel: &CancelToken, mut on_frame: impl FnMut(u64, u64)) -> Result<(), ExportError> {
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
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
        let drawn = scene.render(&frame, 5000.0, &[]).unwrap();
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
