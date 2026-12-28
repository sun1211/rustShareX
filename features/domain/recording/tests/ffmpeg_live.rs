//! The supervisor against a REAL ffmpeg process: progress arrives while it runs and a stop ends it fast.
//! Run: `cargo test -p sx-feature-recording --test ffmpeg_live -- --ignored` (needs `ffmpeg` at /opt/homebrew/bin,
//! /usr/local/bin or /usr/bin).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::time::{Duration, Instant};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_feature_recording::ffmpeg::supervise::{SuperviseError, run};
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::SpawnRequest;

/// The first installed ffmpeg of the usual places.
fn ffmpeg() -> String {
    [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
    .expect("no ffmpeg installed; install it to run this test")
    .to_owned()
}

/// A real-time synthetic source of `secs` seconds written to the null muxer, with a progress stream on stdout.
fn request(secs: u32) -> SpawnRequest {
    let args = [
        "-hide_banner",
        "-nostdin",
        "-progress",
        "pipe:1",
        "-nostats",
        "-re",
        "-f",
        "lavfi",
        "-i",
        &format!("testsrc=size=64x64:rate=10:duration={secs}"),
        "-f",
        "null",
        "-",
    ];
    SpawnRequest {
        program: ffmpeg(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        env: Vec::new(),
        cwd: None,
    }
}

/// Covers: [F-REC-23] progress reaches the callback while FFmpeg still runs, then the run ends at the exit code.
#[test]
#[ignore = "needs a real ffmpeg"]
fn ffmpeg_live_progress_arrives_before_the_process_exits() {
    let started = Instant::now();
    let mut stamps: Vec<(Duration, f64)> = Vec::new();
    let done = run(
        &NativeProcessRunner,
        request(3),
        &CancelToken::default(),
        Some(3000),
        &mut |p| {
            stamps.push((started.elapsed(), p));
        },
    )
    .unwrap();
    // The run ended cleanly
    assert_eq!(done.code, Some(0));
    // Several percentages were reported
    assert!(stamps.len() >= 3, "{stamps:?}");
    // The first one came long before the end (a replay after exit would be at the very end)
    assert!(
        stamps[0].0 < started.elapsed() - Duration::from_millis(1000),
        "{stamps:?}"
    );
    // Percentages never go backwards
    assert!(stamps.windows(2).all(|w| w[0].1 <= w[1].1), "{stamps:?}");
}

/// Covers: [F-REC-23] a stop while running writes `q` and the run ends within two seconds, as cancelled.
#[test]
#[ignore = "needs a real ffmpeg"]
fn ffmpeg_live_stop_ends_the_run_within_two_seconds() {
    let source = CancelToken::default();
    let token = source.clone();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        source.cancel();
    });
    let started = Instant::now();
    // Thirty seconds of source would run for thirty seconds without the stop
    let result = run(
        &NativeProcessRunner,
        request(30),
        &token,
        Some(30000),
        &mut |_| {},
    );
    stopper.join().unwrap();
    assert_eq!(result, Err(SuperviseError::Cancelled));
    assert!(
        started.elapsed() < Duration::from_millis(2700),
        "{:?}",
        started.elapsed()
    );
}

// ---- The recorder over a real ffmpeg. The screen itself is replaced by lavfi `testsrc` (real capture needs the
// ---- screen-recording permission, NOT VERIFIED); everything after the source is real: argv, process, stop, join, encode.

use std::sync::Arc;
use sx_contracts::os::Os;
use sx_feature_recording::recorder::{Outcome, Recorder, RecorderConfig, RecorderHost, StartMethod, Timing};
use sx_ffmpeg::FfmpegOptions;
use sx_geometry::{Physical, Rect};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_recording_model::plan::{PlanCapture, RecordingOutput};
use sx_recording_model::state_machine::RecorderState;

/// A host with a fixed region that answers every question yes.
struct FixedHost;

impl RecorderHost for FixedHost {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        Some(Rect::new(0.0, 0.0, 160.0, 120.0))
    }
    fn active_window_rect(&self, _client_area: bool) -> Option<Rect<Physical>> {
        None
    }
    fn custom_region(&self) -> Option<Rect<Physical>> {
        None
    }
    fn virtual_screen(&self) -> Rect<Physical> {
        Rect::new(0.0, 0.0, 1920.0, 1080.0)
    }
    fn confirm_abort(&self) -> bool {
        true
    }
    fn review_after_capture(&self, file_name: &str) -> Option<String> {
        Some(file_name.to_owned())
    }
    fn run_file_job(&self, _path: &str) {}
}

/// A fresh output folder under the build directory (never /tmp).
fn out_dir(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/live-rec")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

/// A recording config whose capture command is `template` over the program `program`.
fn live_config(program: String, template: &str, out: &str, name: &str) -> RecorderConfig {
    RecorderConfig {
        ffmpeg: Some(program),
        options: FfmpegOptions {
            use_custom_commands: true,
            custom_commands: template.to_owned(),
            video_codec: "libx264".to_owned(),
            ..FfmpegOptions::default()
        },
        capture: PlanCapture {
            screen_record_fps: 10,
            gif_fps: 10,
            two_pass_encoding: false,
            require_hardware_encoder: false,
            video_bitrate: 500.0,
            start_delay_enabled: false,
            start_delay: 0.0,
            fixed_duration: false,
            duration: 0.0,
        },
        platform: Os::Macos,
        output_path: format!("{out}/{name}.mp4"),
        confirm_abort: false,
        sound: sx_feature_recording::recorder::Sound::default(),
        after_capture_window: false,
        client_area: false,
        encoders: None,
    }
}

/// Starts a recording on a thread and waits until the first frame made it `Recording`.
fn go(
    recorder: &Arc<Recorder>,
    output: RecordingOutput,
    cfg: RecorderConfig,
) -> std::thread::JoinHandle<Outcome> {
    let r = Arc::clone(recorder);
    let handle = std::thread::spawn(move || r.start(StartMethod::Region, output, &cfg));
    let deadline = Instant::now() + Duration::from_secs(20);
    // Poll until the first frame or give up
    while recorder.state() != RecorderState::Recording {
        assert!(
            Instant::now() < deadline,
            "never recorded: {:?}",
            recorder.state()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    handle
}

const LIVE_SOURCE: &str =
    "-re -f lavfi -i testsrc=size=160x120:rate=$fps$ -c:v libx264 -pix_fmt yuv420p -y $output$";

/// Covers: [F-REC-01][F-REC-04] a real ffmpeg records until the stop, then the file is a real mp4.
#[test]
#[ignore = "needs a real ffmpeg"]
fn live_recording_stops_and_leaves_a_real_mp4() {
    let out = out_dir("mp4");
    let recorder = Recorder::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(FixedHost),
    );
    let done = go(
        &recorder,
        RecordingOutput::Video,
        live_config(ffmpeg(), LIVE_SOURCE, &out, "rec"),
    );
    std::thread::sleep(Duration::from_millis(1200));
    recorder.stop();
    // let Outcome::Done { path } = done.join().unwrap() else { panic!("not done") }
    let Outcome::Done { path } = done.join().unwrap() else {
        panic!("not done")
    };
    let bytes = std::fs::read(&path).unwrap();
    // An mp4 starts with an `ftyp` box
    assert_eq!(&bytes[4..8], b"ftyp", "{path}");
    // The segment file is gone after the join
    assert!(!Path::new(&format!("{out}/rec.part0.mp4")).exists());
}

/// Covers: [F-REC-08] pause and resume with a real ffmpeg join two real segments into one file.
#[test]
#[ignore = "needs a real ffmpeg"]
fn live_pause_and_resume_join_two_segments() {
    let out = out_dir("pause");
    let recorder = Recorder::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(FixedHost),
    );
    let done = go(
        &recorder,
        RecordingOutput::Video,
        live_config(ffmpeg(), LIVE_SOURCE, &out, "rec"),
    );
    std::thread::sleep(Duration::from_millis(800));
    recorder.pause();
    let deadline = Instant::now() + Duration::from_secs(10);
    // Wait for the first segment to end
    while recorder.state() != RecorderState::Paused {
        assert!(Instant::now() < deadline, "never paused");
        std::thread::sleep(Duration::from_millis(20));
    }
    recorder.resume();
    std::thread::sleep(Duration::from_millis(1200));
    recorder.stop();
    // let Outcome::Done { path } = done.join().unwrap() else { panic!("not done") }
    let Outcome::Done { path } = done.join().unwrap() else {
        panic!("not done")
    };
    assert_eq!(&std::fs::read(&path).unwrap()[4..8], b"ftyp");
    // Both segments were joined and removed
    assert!(!Path::new(&format!("{out}/rec.part0.mp4")).exists());
    assert!(!Path::new(&format!("{out}/rec.part1.mp4")).exists());
}

/// Covers: [F-REC-11] a GIF recording is recorded lossless, then encoded to a real GIF by a second real ffmpeg.
#[test]
#[ignore = "needs a real ffmpeg"]
fn live_gif_recording_encodes_a_real_gif() {
    let out = out_dir("gif");
    let recorder = Recorder::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(FixedHost),
    );
    let done = go(
        &recorder,
        RecordingOutput::Gif,
        live_config(ffmpeg(), LIVE_SOURCE, &out, "rec"),
    );
    std::thread::sleep(Duration::from_millis(1500));
    recorder.stop();
    // let Outcome::Done { path } = done.join().unwrap() else { panic!("not done") }
    let Outcome::Done { path } = done.join().unwrap() else {
        panic!("not done")
    };
    assert!(path.ends_with(".gif"), "{path}");
    // A GIF starts with its signature
    assert_eq!(&std::fs::read(&path).unwrap()[..3], b"GIF");
    // The lossless intermediate was deleted
    assert!(!Path::new(&format!("{out}/rec.mp4")).exists());
}

/// Covers: [F-REC-11][FS-11-03] two-pass: a real intermediate, then a real VP9 encode into a `.webm`.
#[test]
#[ignore = "needs a real ffmpeg"]
fn live_two_pass_recording_encodes_a_real_webm() {
    // let out = out_dir("twopass")
    let out = out_dir("twopass");
    let recorder = Recorder::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(FixedHost),
    );
    let mut cfg = live_config(ffmpeg(), LIVE_SOURCE, &out, "rec");
    cfg.capture.two_pass_encoding = true;
    cfg.options.video_codec = "libvpx_vp9".to_owned();
    let done = go(&recorder, RecordingOutput::Video, cfg);
    std::thread::sleep(Duration::from_millis(1500));
    recorder.stop();
    // let Outcome::Done { path } = done.join().unwrap() else { panic!("not done") }
    let Outcome::Done { path } = done.join().unwrap() else {
        panic!("not done")
    };
    assert!(path.ends_with(".webm"), "{path}");
    // A WebM starts with the EBML magic
    assert_eq!(&std::fs::read(&path).unwrap()[..4], [0x1A, 0x45, 0xDF, 0xA3]);
    assert!(!Path::new(&format!("{out}/rec.mp4")).exists());
}

/// Covers: [F-REC-09] a real process that never prints a frame is killed at the deadline and the run fails.
/// The program is `sleep` (a silent real process), not ffmpeg.
#[test]
#[ignore = "runs real processes"]
fn live_silent_process_hits_the_first_frame_deadline() {
    let out = out_dir("deadline");
    let timing = Timing {
        first_frame: Duration::from_millis(800),
        ..Timing::default()
    };
    let recorder = Recorder::with_timing(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(FixedHost),
        timing,
    );
    let cfg = live_config("/bin/sleep".to_owned(), "30", &out, "rec");
    let started = Instant::now();
    let outcome = recorder.start(StartMethod::Region, RecordingOutput::Video, &cfg);
    // Failed with the deadline message, long before the 30 s of the process
    assert_eq!(
        outcome,
        Outcome::Failed {
            message: "FFmpeg did not start capturing in time.".to_owned()
        }
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}
