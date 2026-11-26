//! The video trimmer on the test kernel with a scripted FFmpeg and an in-memory file system.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_tools_video::handles::{FfmpegDeps, FfmpegLocator};
use sx_feature_tools_video::trimmer::{TrimmerState, TrimmerStatus, VideoTrimmer};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, robustness};
use sx_platform::fake::{FakeProcessRunner, MemoryFileSystem, ProcessRule};
use sx_platform::process::ProcessOutput;

/// The probe output of a 10 s video.
const PROBE: &str = "Input #0, mov,mp4, from 'in.mp4':\n  Duration: 00:00:10.00, start: 0.000000, bitrate: 800 kb/s\n  \
    Stream #0:0: Video: h264 (High), yuv420p, 640x360, 800 kb/s, 30 fps, 30 tbr\n";

/// A locator with a fixed answer.
struct Locator(Option<&'static str>);

impl FfmpegLocator for Locator {
    fn ensure(&self) -> Option<String> {
        self.0.map(str::to_owned)
    }
}

struct Rig {
    k: TestKernel,
    fs: MemoryFileSystem,
    runner: FakeProcessRunner,
}

impl Rig {
    fn new(ffmpeg: Option<&'static str>) -> Self {
        // The runner writes into the same file system the feature sees.
        let fs = MemoryFileSystem::new();
        let runner = FakeProcessRunner::with_fs(fs.clone());
        // Jobs get no platform bundle: the feature holds these handles.
        let deps = FfmpegDeps {
            fs: Arc::new(fs.clone()),
            process: Arc::new(runner.clone()),
            ffmpeg: Arc::new(Locator(ffmpeg)),
        };
        let k = TestKernel::with(KernelBuilder::new().add(VideoTrimmer::new(deps)))
            .start()
            .unwrap();
        Self { k, fs, runner }
    }

    /// Counts the cut runs (the probe has no `-nostdin`).
    fn cuts(&self) -> usize {
        self.runner
            .spawned()
            .iter()
            .filter(|s| s.args.iter().any(|a| a == "-nostdin"))
            .count()
    }

    /// Scripts the probe (`-i` without an output) to print `PROBE`.
    fn probe_ok(&self) {
        self.runner.rule(ProcessRule {
            program: Some("ffmpeg".into()),
            arg: Some("-hide_banner".into()),
            output: ProcessOutput {
                code: Some(1),
                stderr: PROBE.as_bytes().to_vec(),
                ..ProcessOutput::default()
            },
            writes_last_arg: None,
        });
    }

    fn ui(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    fn state(&self) -> TrimmerState {
        self.k.view().get::<TrimmerState>().unwrap().clone()
    }

    /// Opens `/v/in.mp4` and waits for the answer.
    fn open(&mut self) {
        self.fs.seed(Path::new("/v/in.mp4"), b"video");
        self.ui("video_trimmer.open", json!({ "path": "/v/in.mp4" }));
    }
}

/// Covers: [F-T-19]
#[test]
fn opening_a_video_selects_all_of_it_and_suggests_an_output() {
    // A readable 10 s video selects 0..10 and names the cut next to it.
    let mut r = Rig::new(Some("ffmpeg"));
    r.probe_ok();
    r.open();
    let s = r.state();
    assert!(s.opened);
    assert_eq!((s.start, s.end, s.duration), (0.0, 10.0, 10.0));
    assert_eq!(s.end_text, "00:10.000");
    assert!(s.output.starts_with("/v/") && s.output.ends_with(".mp4") || s.output.ends_with(".mkv"));
    assert_ne!(s.output, "/v/in.mp4");
}

/// Covers: [F-T-19]
#[test]
fn an_unreadable_video_shows_a_failure_and_stays_closed() {
    // The probe prints nothing useful.
    let mut r = Rig::new(Some("ffmpeg"));
    r.runner.rule(ProcessRule::default());
    r.open();
    assert!(!r.state().opened);
    assert!(matches!(r.state().status, TrimmerStatus::Failed { .. }));
}

/// Covers: [F-T-19]
#[test]
fn a_missing_ffmpeg_is_reported_not_run() {
    // No locator answer: no process may start.
    let mut r = Rig::new(None);
    r.open();
    assert!(r.runner.spawned().is_empty());
    assert!(!r.state().opened);
}

/// Covers: [F-T-19]
#[test]
fn typed_times_commit_or_revert_and_stay_inside_the_video() {
    // Good text moves the field; junk reverts it; beyond the end clamps.
    let mut r = Rig::new(Some("ffmpeg"));
    r.probe_ok();
    r.open();
    let out = r.ui(
        "video_trimmer.set_time",
        json!({ "field": "start", "text": "00:02.500" }),
    );
    assert_eq!(out["accepted"], true);
    assert_eq!(r.state().start, 2.5);
    let out = r.ui(
        "video_trimmer.set_time",
        json!({ "field": "start", "text": "abc" }),
    );
    assert_eq!(out["accepted"], false);
    assert_eq!(
        (r.state().start, r.state().start_text),
        (2.5, "00:02.500".to_owned())
    );
    r.ui(
        "video_trimmer.set_time",
        json!({ "field": "end", "text": "01:00.000" }),
    );
    assert_eq!(r.state().end, 10.0);
    // A start after the end pulls the end along or is clamped below it.
    r.ui("video_trimmer.select", json!({ "start": 9.0, "end": 3.0 }));
    assert!(r.state().start <= r.state().end);
}

/// Covers: [F-T-19]
#[test]
fn start_cuts_into_a_temporary_file_then_moves_it_into_place() {
    // The argv targets the hidden temporary name; the output appears only after the cut.
    let mut r = Rig::new(Some("ffmpeg"));
    // The cut rule goes first: the first matching rule answers and both runs carry `-hide_banner`.
    r.runner.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: Some("-nostdin".into()),
        output: ProcessOutput {
            code: Some(0),
            ..ProcessOutput::default()
        },
        writes_last_arg: Some(b"cut".to_vec()),
    });
    r.probe_ok();
    r.open();
    r.ui("video_trimmer.select", json!({ "start": 1.0, "end": 4.0 }));
    let out = r.state().output.clone();
    let started = r.ui("video_trimmer.start", json!({}));
    assert_eq!(started["started"], true);
    let run = r.runner.spawned().into_iter().last().unwrap();
    let target = run.args.last().unwrap().clone();
    assert_ne!(target, out);
    assert!(
        Path::new(&target)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(".sharex-trim-")
    );
    assert!(r.fs.exists(Path::new(&out)));
    assert!(!r.fs.exists(Path::new(&target)));
    assert_eq!(r.state().status, TrimmerStatus::Saved);
    assert!(!r.state().running);
}

/// Covers: [F-T-19]
#[test]
fn refusals_come_before_ffmpeg_runs() {
    // Output equal to the source, a wrong extension and an empty range never start a process.
    let mut r = Rig::new(Some("ffmpeg"));
    r.probe_ok();
    r.open();
    r.ui("video_trimmer.set_output", json!({ "path": "/v/in.mp4" }));
    assert_eq!(r.ui("video_trimmer.start", json!({}))["started"], false);
    assert_eq!(
        r.state().status,
        TrimmerStatus::Failed {
            message: "source-overwrite".into()
        }
    );
    r.ui("video_trimmer.set_output", json!({ "path": "/v/out.txt" }));
    r.ui("video_trimmer.start", json!({}));
    assert_eq!(
        r.state().status,
        TrimmerStatus::Failed {
            message: "output-extension".into()
        }
    );
    // Zero length cannot be selected: the end is kept after the start.
    r.ui("video_trimmer.set_output", json!({ "path": "/v/out.mp4" }));
    r.ui("video_trimmer.select", json!({ "start": 5.0, "end": 5.0 }));
    assert!(r.state().end > r.state().start);
    assert_eq!(r.cuts(), 0);
}

/// Covers: [F-T-19]
#[test]
fn an_existing_output_is_never_replaced() {
    // The file is there already: no ffmpeg run, the old bytes stay.
    let mut r = Rig::new(Some("ffmpeg"));
    r.probe_ok();
    r.open();
    r.fs.seed(Path::new("/v/out.mp4"), b"old");
    r.ui("video_trimmer.set_output", json!({ "path": "/v/out.mp4" }));
    r.ui("video_trimmer.start", json!({}));
    // Only the re-probe ran; the cut did not.
    assert_eq!(r.cuts(), 0);
    assert_eq!(
        r.state().status,
        TrimmerStatus::Failed {
            message: "The output file already exists.".into()
        }
    );
}

/// Covers: [F-T-19]
#[test]
fn a_failed_cut_removes_the_temporary_file_and_shows_ffmpegs_error() {
    // FFmpeg writes a partial file and exits 1.
    let mut r = Rig::new(Some("ffmpeg"));
    // The cut rule goes first: the first matching rule answers and both runs carry `-hide_banner`.
    r.runner.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: Some("-nostdin".into()),
        output: ProcessOutput {
            code: Some(1),
            stderr: b"something\nError while decoding stream\n".to_vec(),
            ..ProcessOutput::default()
        },
        writes_last_arg: Some(b"partial".to_vec()),
    });
    r.probe_ok();
    r.open();
    let out = r.state().output.clone();
    r.ui("video_trimmer.start", json!({}));
    let target = r
        .runner
        .spawned()
        .into_iter()
        .last()
        .unwrap()
        .args
        .last()
        .unwrap()
        .clone();
    assert!(!r.fs.exists(Path::new(&target)));
    assert!(!r.fs.exists(Path::new(&out)));
    assert_eq!(
        r.state().status,
        TrimmerStatus::Failed {
            message: "Error while decoding stream".into()
        }
    );
}

/// Covers: [F-T-19]
#[test]
fn cancel_when_idle_is_a_no_op_and_precise_resuggests_the_output() {
    // Nothing runs, so nothing is cancelled; the precise mode picks the MP4 suggestion.
    let mut r = Rig::new(Some("ffmpeg"));
    r.probe_ok();
    r.open();
    assert_eq!(r.ui("video_trimmer.cancel", json!({}))["cancelled"], false);
    let before = r.state().output.clone();
    r.ui("video_trimmer.set_precise", json!({ "precise": true }));
    assert!(r.state().precise);
    assert!(
        r.state().output.ends_with(".mp4"),
        "{before} -> {}",
        r.state().output
    );
}

/// Covers: [F-T-19]
#[test]
fn the_video_trimmer_job_opens_the_window() {
    // The tools-menu job reaches the window command.
    let mut r = Rig::new(Some("ffmpeg"));
    assert!(
        r.k.dispatcher()
            .registry()
            .handler_for(JobKind::VideoTrimmer)
            .is_some()
    );
    r.ui("video_trimmer.open_window", json!({}));
    assert_eq!(r.state().window_opens, 1);
}

/// Covers: [F-T-19]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    // Every command, every origin, junk shapes.
    let mut r = Rig::new(Some("ffmpeg"));
    let report = robustness::run(&mut r.k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(
        report.dispatched,
        r.k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
}
