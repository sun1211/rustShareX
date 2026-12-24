//! The frame decoder against a real FFmpeg and the frame-counter recording of `fixtures/studio` (plan v8 K-05).
//! Without an installed FFmpeg the tests say so and stop.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    clippy::print_stdout
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;
use sx_feature_studio::decode::{DecodeError, FrameSource};
use sx_platform::native::shell::process::NativeProcessRunner;

/// Small enough for quick tests, large enough that the burned-in counter changes the picture.
const SIZE: (u32, u32) = (640, 360);

/// The first installed FFmpeg of the usual places.
fn ffmpeg() -> Option<&'static str> {
    let found = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    if found.is_none() {
        eprintln!("skipped: no FFmpeg installed");
    }
    found
}

/// The recording: 10 s, 30 fps, a key frame every 60 frames, sound a little longer than the picture.
fn recording() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio/screen-720p30-10s.mkv")
}

/// The decoder on the recording.
fn source(program: &str) -> FrameSource {
    FrameSource::open(Arc::new(NativeProcessRunner), program, &recording()).unwrap()
}

/// Frame `number` picked by counting from the first frame, without any seek: the reference of the seek tests.
fn reference(program: &str, number: u32) -> Vec<u8> {
    let filter = format!("select=eq(n\\,{number}),scale={}:{}", SIZE.0, SIZE.1);
    let output = Command::new(program)
        .args(["-v", "error", "-i"])
        .arg(recording())
        .args([
            "-vf",
            &filter,
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-",
        ])
        .output()
        .unwrap();
    assert_eq!(output.stdout.len(), (SIZE.0 * SIZE.1 * 4) as usize);
    output.stdout
}

/// IT-K05-1. Covers: [F-RL-EX-01]
#[test]
fn the_frame_at_a_time_is_the_exact_frame() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let source = source(program);
    // A key frame, its last moment, and frames between two key frames
    for (time, number) in [
        (2000, 60),
        (2033, 60),
        (2034, 61),
        (2500, 75),
        (3966, 118),
        (0, 0),
    ] {
        let frame = source.frame_at(time, SIZE).unwrap();
        assert_eq!((frame.width, frame.height), SIZE);
        assert!(
            frame.rgba == reference(program, number),
            "{time} ms is not frame {number}"
        );
    }
}

/// IT-K05-2. Covers: [F-RL-EX-01]
#[test]
fn playing_delivers_every_frame_in_order() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let source = source(program);
    let frames: Vec<_> = source.play_from(0, SIZE).unwrap().map(Result::unwrap).collect();
    // 10 s at 30 fps
    assert_eq!(frames.len(), 300);
    assert!(frames[75].rgba == reference(program, 75));
    let late = source.play_from(9500, SIZE).unwrap().next().unwrap().unwrap();
    assert!(late.rgba == frames[285].rgba);
}

/// How many FFmpeg processes this test program has started and not ended.
fn children() -> usize {
    let output = Command::new("pgrep")
        .args(["-P", &std::process::id().to_string(), "ffmpeg"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).lines().count()
}

/// IT-K05-3. Runs alone in its own process, because it counts the children of the process.
/// Covers: [F-RL-EX-01]
#[test]
fn a_seek_during_play_ends_the_old_process() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    // The child run does the work; the other tests of this file have FFmpeg children of their own
    if std::env::var_os("SX_ALONE").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "a_seek_during_play_ends_the_old_process",
                "--nocapture",
            ])
            .env("SX_ALONE", "1")
            .status()
            .unwrap();
        assert!(status.success());
        // The child has checked everything
        return;
    }
    let source = source(program);
    let mut first = source.play_from(0, SIZE).unwrap();
    first.next().unwrap().unwrap();
    assert_eq!(children(), 1);
    // The new position replaces the old one, which reports that it was cancelled and not that the video ended
    let mut second = source.play_from(5000, SIZE).unwrap();
    second.next().unwrap().unwrap();
    assert!(matches!(first.last(), Some(Err(DecodeError::Cancelled))));
    assert_eq!(children(), 1);
    drop(second);
    assert_eq!(children(), 0);
}

/// IT-K05-4. Covers: [F-RL-EX-01]
#[test]
fn a_time_past_the_end_shows_the_last_frame() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let source = source(program);
    let last = reference(program, 299);
    // The sound ends at 10.021 s, so the first time is inside the file but after the last picture
    for time in [10_010, 60_000] {
        assert!(source.frame_at(time, SIZE).unwrap().rgba == last, "{time} ms");
    }
}

/// A file without a video cannot be opened.
#[test]
fn a_file_that_is_no_video_is_refused() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let opened = FrameSource::open(Arc::new(NativeProcessRunner), program, &file);
    assert!(matches!(opened, Err(DecodeError::NotAVideo)));
}

/// The time per frame of a 1080p recording at preview size; run by hand, the file is made by the command in
/// `fixtures/studio/README.md`.
#[test]
#[ignore = "timing on a generated file: set SX_1080P to its path"]
fn timing_of_a_1080p_recording() {
    let program = ffmpeg().unwrap();
    let file = PathBuf::from(std::env::var_os("SX_1080P").unwrap());
    let source = FrameSource::open(Arc::new(NativeProcessRunner), program, &file).unwrap();
    let started = Instant::now();
    let frames = source
        .play_from(0, (960, 540))
        .unwrap()
        .map(Result::unwrap)
        .count();
    println!(
        "play: {:.2} ms per frame",
        started.elapsed().as_secs_f64() * 1000.0 / frames as f64
    );
    // Seeks to places that are not key frames
    let started = Instant::now();
    // Spread over the whole file
    for step in 0..20 {
        source.frame_at(step * 470 + 133, (960, 540)).unwrap();
    }
    println!(
        "seek: {:.1} ms per seek",
        started.elapsed().as_secs_f64() * 1000.0 / 20.0
    );
}
