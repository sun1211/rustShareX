//! The recording commands on the test kernel: the jobs of the original `HotkeyType` start a recording through the
//! command layer, stop / pause / abort reach the running recorder, and a delivered file becomes `FileCaptured`.
//! The FFmpeg process is a double that blocks until it reads `q`, like the real one; the real capture is NOT VERIFIED
//! here (it needs the screen-recording permission, see the handoff).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::events::capture::FileCaptured;
use sx_contracts::origin::Origin;
use sx_feature_recording::commands::RecordingState;
use sx_feature_recording::recorder::{Recorder, RecorderHost};
use sx_feature_recording::settings::RecordingSettings;
use sx_feature_recording::{Recording, ffmpeg::source::Arch};
use sx_geometry::{Physical, Rect};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;
use sx_platform::process::{OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::state_machine::RecorderState;
use sx_studio_model::SourceName;

const BANNER: &str = "ffmpeg version 6.1.1 Copyright (c) 2000-2023 the FFmpeg developers";
const FFMPEG: &str = "/opt/ffmpeg";

/// One FFmpeg process: a probe answers at once, a capture prints a frame and ends when it reads `q`.
struct Fake {
    probe: bool,
    quit: Arc<AtomicBool>,
    lines: VecDeque<OutputLine>,
}

impl Process for Fake {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        // `q` is how FFmpeg is asked to finish the file
        if bytes == b"q" {
            self.quit.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        std::thread::sleep(timeout.min(Duration::from_millis(5)));
        // Scripted lines come first
        if let Some(line) = self.lines.pop_front() {
            // The line is handed out
            return Ok(Some(line));
        }
        // Closed once asked to end; quiet before
        if self.quit.load(Ordering::SeqCst) {
            Ok(None)
        } else {
            Err(PlatformError::TimedOut)
        }
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        // Only the probe has a banner
        let stdout = if self.probe {
            BANNER.as_bytes().to_vec()
        } else {
            Vec::new()
        };
        Ok(ProcessOutput {
            code: Some(0),
            stdout,
            stderr: Vec::new(),
        })
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        self.quit.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Runs the double and writes the output file the way FFmpeg would.
struct Runner {
    fs: Arc<MemoryFileSystem>,
    /// The arguments of every run that is not a probe.
    argvs: Argvs,
}

/// The arguments of the FFmpeg runs, in order.
type Argvs = Arc<Mutex<Vec<Vec<String>>>>;

/// What `-list_devices` prints on a Mac with one microphone.
struct Listing;

impl sx_feature_recording::devices::DeviceListingSource for Listing {
    fn listings(&self) -> PlatformResult<sx_recording_model::devices::DeviceListings> {
        let line = |text: &str| format!("[AVFoundation indev @ 0x1] {text}\n");
        Ok(sx_recording_model::devices::DeviceListings {
            avfoundation: Some(
                [
                    "AVFoundation video devices:",
                    "[0] USB Camera",
                    "AVFoundation audio devices:",
                    "[0] Desk Mic",
                ]
                .map(line)
                .concat(),
            ),
            ..Default::default()
        })
    }
}

impl ProcessRunner for Runner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        let probe = request.args == ["-version"];
        let mut lines = VecDeque::new();
        // A capture writes its file and prints its first frame; a concat finishes by itself
        if !probe {
            self.argvs.lock().unwrap().push(request.args.clone());
            let out = request.args.last().cloned().unwrap_or_default();
            self.fs.seed(Path::new(&out), b"video");
            let concat = request.args.iter().any(|a| a == "concat");
            // The second pass of a GIF reads the recorded file (an absolute `-i`) and ends by itself, like a concat
            let encode = request
                .args
                .windows(2)
                .any(|w| w[0] == "-i" && w[1].starts_with('/'));
            // A concat prints no frame
            if !concat {
                lines.push_back(OutputLine {
                    stream: OutputStream::Stderr,
                    text: "frame=    1 fps=0.0 q=0.0 size=       0kB time=00:00:00.00 bitrate=N/A speed=N/A"
                        .to_owned(),
                });
            }
            // A concat ends by itself, a capture waits for `q`
            return Ok(Box::new(Fake {
                probe,
                quit: Arc::new(AtomicBool::new(concat || encode)),
                lines,
            }));
        }
        Ok(Box::new(Fake {
            probe,
            quit: Arc::new(AtomicBool::new(true)),
            lines,
        }))
    }
}

/// The app side: a fixed region and a log of the files handed to the file task.
#[derive(Default)]
struct Host {
    region: Option<Rect<Physical>>,
    files: Mutex<Vec<String>>,
    /// How often the user was asked for a region.
    picks: AtomicUsize,
}

impl RecorderHost for Host {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        self.picks.fetch_add(1, Ordering::SeqCst);
        self.region
    }
    fn active_window_rect(&self, _client_area: bool) -> Option<Rect<Physical>> {
        self.region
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
    fn run_file_job(&self, path: &str) {
        self.files.lock().unwrap().push(path.to_owned());
    }
}

/// Stands in for the tasks feature: remembers each `FileCaptured`.
#[derive(Clone, Default)]
struct Files(
    Arc<Mutex<Vec<(u64, String)>>>,
    // The task settings each file came with
    Arc<Mutex<Vec<Option<serde_json::Value>>>>,
);

impl Feature for Files {
    fn id(&self) -> &'static str {
        "files"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The two lists the closure fills, one entry per finished file
        let seen = Arc::clone(&self.0);
        let settings = Arc::clone(&self.1);
        ins.subscribe::<FileCaptured>(move |e, _view, _rx| {
            // The settings of the run first, then the task and its path
            settings.lock().unwrap().push(e.task_settings.clone());
            seen.lock().unwrap().push((e.task.0, e.path.clone()))
        });
        Ok(())
    }
}

/// What `tasks.start_file` received (the tasks feature is not part of this kernel).
#[derive(Clone, Default, serde::Serialize)]
struct StartFileCalls {
    calls: Vec<serde_json::Value>,
}

/// Stands in for the tasks feature's `tasks.start_file`: it only records its params.
struct StartFileProbe;

impl Command for StartFileProbe {
    const ID: &'static str = "tasks.start_file";
    type Params = serde_json::Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.tasks.start_file")
        }
    }
    fn run(ctx: &mut Ctx, p: serde_json::Value) -> Result<(), CommandError> {
        ctx.write::<StartFileCalls, _>(|r| r.calls.push(p))
    }
}

/// What `notifications.show_tip` received (the notifications feature is not part of this kernel).
#[derive(Clone, Default, serde::Serialize)]
struct Tips {
    texts: Vec<String>,
}

/// Stands in for the notifications feature's `notifications.show_tip`.
struct TipProbe;

impl Command for TipProbe {
    const ID: &'static str = "notifications.show_tip";
    type Params = serde_json::Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.notifications.show_tip")
        }
    }
    fn run(ctx: &mut Ctx, p: serde_json::Value) -> Result<(), CommandError> {
        ctx.write::<Tips, _>(|t| t.texts.push(p["text"].as_str().unwrap_or_default().to_owned()))
    }
}

impl Feature for StartFileProbe {
    fn id(&self) -> &'static str {
        "start-file-probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, StartFileCalls::default())?;
        ins.command::<StartFileProbe>()?;
        ins.slice(true, Tips::default())?;
        ins.command::<TipProbe>()
    }
}

/// What `studio.open` received, with whether the file existed then (the studio feature is not part of this kernel).
#[derive(Clone, Default, serde::Serialize)]
struct StudioOpens {
    calls: Vec<String>,
    /// The settings `studio.hud_open` received.
    pills: Vec<serde_json::Value>,
}

/// Stands in for the studio feature's `studio.open`.
struct StudioProbe;

impl Command for StudioProbe {
    const ID: &'static str = "studio.open";
    type Params = serde_json::Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.studio.open")
        }
    }
    fn run(ctx: &mut Ctx, p: serde_json::Value) -> Result<(), CommandError> {
        ctx.write::<StudioOpens, _>(|r| r.calls.push(p["path"].as_str().unwrap_or_default().to_owned()))
    }
}

/// Stands in for the studio feature's `studio.hud_open`.
struct PillProbe;

impl Command for PillProbe {
    const ID: &'static str = "studio.hud_open";
    type Params = serde_json::Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.studio.hud_open")
        }
    }
    fn run(ctx: &mut Ctx, p: serde_json::Value) -> Result<(), CommandError> {
        ctx.write::<StudioOpens, _>(|r| r.pills.push(p["settings"].clone()))
    }
}

impl Feature for StudioProbe {
    fn id(&self) -> &'static str {
        "studio-probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, StudioOpens::default())?;
        ins.command::<StudioProbe>()?;
        ins.command::<PillProbe>()
    }
}

struct Rig {
    k: TestKernel,
    fs: Arc<MemoryFileSystem>,
    files: Files,
    host: Arc<Host>,
    recorder: Arc<Recorder>,
    argvs: Argvs,
}

/// A kernel with the recording feature over the double; `ffmpeg` = the program exists.
fn rig(region: Option<Rect<Physical>>, ffmpeg: bool) -> Rig {
    // The files live in memory; FFmpeg is one file in it
    let fs = Arc::new(MemoryFileSystem::new());
    // A missing FFmpeg is a missing file
    if ffmpeg {
        fs.seed(Path::new(FFMPEG), b"binary");
    }
    let mut platform = fake_platform();
    platform.fs = Arc::clone(&fs) as Arc<dyn FileSystem>;
    let argvs = Argvs::default();
    platform.process = Arc::new(Runner {
        fs: Arc::clone(&fs),
        argvs: Arc::clone(&argvs),
    });
    let host = Arc::new(Host {
        region,
        files: Mutex::default(),
        picks: AtomicUsize::default(),
    });
    let recording = Recording::with_host(
        &platform,
        sx_contracts::os::Os::Macos,
        Arch::Arm64,
        String::new(),
        Arc::clone(&host) as Arc<dyn RecorderHost>,
    )
    .with_listing_source(Arc::new(Listing));
    let recorder = recording.recorder();
    let files = Files::default();
    let k = TestKernel::with(
        KernelBuilder::new()
            .add(files.clone())
            .add(StartFileProbe)
            .add(StudioProbe)
            .add(recording),
    )
    .platform(platform)
    .start()
    .unwrap();
    Rig {
        k,
        fs,
        files,
        host,
        recorder,
        argvs,
    }
}

/// The settings that point at the double.
fn settings() -> serde_json::Value {
    json!({ "CaptureSettings": { "FFmpegOptions": { "overrideCLIPath": true, "cliPath": FFMPEG, "videoSource": "avfoundation" } } })
}

fn region() -> Option<Rect<Physical>> {
    Some(Rect::new(100.0, 100.0, 640.0, 360.0))
}

fn until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    // Polls until the condition holds or the deadline passes
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn state(r: &Rig) -> RecordingState {
    r.k.view().get::<RecordingState>().unwrap().clone()
}

/// Covers: [F-REC-01] [F-REC-04] a recording job starts from a job origin and stop delivers the file as `FileCaptured`.
#[test]
fn a_recording_job_runs_until_stop_and_the_file_becomes_a_file_event() {
    let mut r = rig(region(), true);
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    assert!(state(&r).running);
    // Stop reaches the running recorder through the command layer
    r.k.dispatch_as(Origin::Ui, "recording.stop", json!({})).unwrap();
    r.k.settle().unwrap();
    let seen = r.files.0.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].1.ends_with(".mp4"), "{seen:?}");
    // The file task got the same file the recorder handed over
    assert_eq!(*r.host.files.lock().unwrap(), [seen[0].1.clone()]);
    let s = state(&r);
    assert_eq!((s.running, s.finished, s.failed, s.aborted), (false, 1, 0, 0));
}

/// Covers: [F-REC-01] [F-REC-04] FR-21 / v4/01 G-1 (ADR 0023): the effective task settings of a recording run travel with its
/// file, so the file task follows its workflow. (A run with no settings of its own cannot record in this rig, which takes the
/// FFmpeg path from the settings, so the "none" case is not run here.)
#[test]
fn a_recording_hands_its_run_settings_to_its_file_task() {
    let mut r = rig(region(), true);
    // The job request names the settings `taskSettings`
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    r.k.dispatch_as(Origin::Ui, "recording.stop", json!({})).unwrap();
    r.k.settle().unwrap();
    // The file arrives with the settings of its run
    assert_eq!(r.files.0.lock().unwrap().len(), 1);
    assert_eq!(*r.files.1.lock().unwrap(), [Some(settings())]);
}

/// The settings that point at the double, with `ScreenRecordMouseHighlighter` set to `on`.
fn settings_with_highlighter(on: bool) -> serde_json::Value {
    let mut s = settings();
    s["CaptureSettings"]["ScreenRecordMouseHighlighter"] = json!(on);
    s
}

/// Covers: [F-T-27] FR-42: the state says that the run under way asked for the mouse highlighter, until the run ends; a run that
/// did not ask never says so.
#[test]
fn the_state_says_whether_the_run_under_way_asked_for_the_mouse_highlighter() {
    let mut r = rig(region(), true);
    // A run that does not ask
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen",
        json!({ "taskSettings": settings_with_highlighter(false) }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    assert!(!state(&r).highlighter);
    r.k.dispatch_as(Origin::Ui, "recording.stop", json!({})).unwrap();
    r.k.settle().unwrap();
    // A run that asks: said while it records, and no longer once it is done
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen",
        json!({ "taskSettings": settings_with_highlighter(true) }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    assert!(state(&r).highlighter);
    r.k.dispatch_as(Origin::Ui, "recording.stop", json!({})).unwrap();
    r.k.settle().unwrap();
    let after = state(&r);
    assert!((after.running, after.highlighter) == (false, false), "{after:?}");
}

/// Covers: [F-REC-08] pause and resume are one command; stop joins the segments into one file.
#[test]
fn pause_toggles_between_paused_and_recording() {
    // The active-window job records the region the host names
    let mut r = rig(region(), true);
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen_active_window",
        json!({ "settings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    r.k.dispatch_as(Origin::Ui, "recording.pause", json!({})).unwrap();
    until("paused", || r.recorder.state() == RecorderState::Paused);
    r.k.dispatch_as(Origin::Ui, "recording.pause", json!({})).unwrap();
    until("resumed", || r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    r.k.settle().unwrap();
    assert_eq!(state(&r).finished + state(&r).failed, 1);
}

/// Covers: [F-REC-10] abort through the command ends the run with no file event.
#[test]
fn abort_ends_the_run_and_delivers_nothing() {
    // Abort is asked on a job, so the recording ends without a file
    let mut r = rig(region(), true);
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    r.k.dispatch_as(Origin::Ui, "recording.abort", json!({})).unwrap();
    r.k.settle().unwrap();
    assert!(r.files.0.lock().unwrap().is_empty());
    let s = state(&r);
    assert_eq!((s.running, s.aborted, s.finished), (false, 1, 0));
}

/// Covers: [F-REC-04] the start hotkey is a toggle: the second press stops the recording.
#[test]
fn the_start_job_toggles_the_last_region_recording() {
    let mut r = rig(None, true);
    r.recorder.set_last_region(Rect::new(0.0, 0.0, 400.0, 300.0));
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen_start",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    // The second press answers without starting another run
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen_start",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    r.k.settle().unwrap();
    assert_eq!(r.files.0.lock().unwrap().len(), 1);
    assert_eq!(state(&r).finished, 1);
}

/// Covers: [F-REC-03] no region, no FFmpeg: nothing records, nothing is delivered and the state says why.
#[test]
fn a_run_that_cannot_start_is_counted_with_its_reason() {
    // 1. The user cancels the region
    let mut cancelled = rig(None, true);
    cancelled
        .k
        .dispatch_as(
            Origin::Job,
            "recording.screen",
            json!({ "taskSettings": settings() }),
        )
        .unwrap();
    cancelled.k.settle().unwrap();
    let s = state(&cancelled);
    assert_eq!(
        (s.not_started, s.last_not_started, s.running),
        (1, Some("cancelled"), false)
    );
    // 2. FFmpeg is not there
    let mut missing = rig(region(), false);
    missing
        .k
        .dispatch_as(
            Origin::Job,
            "recording.screen",
            json!({ "taskSettings": settings() }),
        )
        .unwrap();
    missing.k.settle().unwrap();
    assert_eq!(state(&missing).last_not_started, Some("ffmpeg"));
    assert!(missing.files.0.lock().unwrap().is_empty());
}

/// Covers: [F-REC-01] a forged completion from any origin but the job is refused.
#[test]
fn the_completion_accepts_only_the_job_origin() {
    let mut r = rig(region(), true);
    // Each origin but the job is refused
    for origin in Origin::ALL.into_iter().filter(|o| *o != Origin::Job) {
        assert!(
            r.k.dispatch_as(origin, "recording.done", json!({ "run": 1 }))
                .is_err(),
            "{origin:?}"
        );
    }
}

/// Covers: [F-REC-02] the settings are read tolerantly: defaults for junk, bounds for numbers, the flag list for the window.
#[test]
fn settings_read_defaults_bounds_and_the_after_capture_flag() {
    // Junk values fall back to the defaults and the bounds
    let junk = RecordingSettings::from_json(&json!({
        "CaptureSettings": { "ScreenRecordFPS": "abc", "GIFFPS": 500, "ScreenRecordStartDelay": -4, "CaptureCustomRegion": { "X": 1, "Y": 2, "Width": 0, "Height": 5 } }
    }));
    assert_eq!((junk.capture.screen_record_fps, junk.capture.gif_fps), (30, 30));
    assert_eq!(junk.capture.start_delay, 0.0);
    assert!(junk.custom_region.is_none());
    let set = RecordingSettings::from_json(&json!({
        "AfterCaptureJob": "CopyImageToClipboard, ShowAfterCaptureWindow",
        "CaptureSettings": { "ScreenRecordFPS": 60, "CaptureCustomRegion": { "X": 1, "Y": 2, "Width": 30, "Height": 40 } }
    }));
    assert_eq!(set.capture.screen_record_fps, 60);
    assert!(set.after_capture_window);
    assert_eq!(set.custom_region, Some(Rect::new(1.0, 2.0, 30.0, 40.0)));
    assert!(!RecordingSettings::from_json(&json!(null)).after_capture_window);
}

/// The settings of a run whose task settings ask for the after-capture window.
fn settings_with_window() -> serde_json::Value {
    let mut s = settings();
    s["AfterCaptureJob"] = json!("CopyImageToClipboard, ShowAfterCaptureWindow");
    s
}

/// What `tasks.start_file` received so far.
fn start_file_calls(r: &Rig) -> Vec<serde_json::Value> {
    r.k.view().get::<StartFileCalls>().unwrap().calls.clone()
}

/// Records one run of `job` with `settings` until stop and waits for the hand-over to settle.
fn record_once(r: &mut Rig, job: &str, settings: serde_json::Value) {
    r.k.dispatch_as(Origin::Job, job, json!({ "taskSettings": settings }))
        .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    r.k.dispatch_as(Origin::Ui, "recording.stop", json!({})).unwrap();
    r.k.settle().unwrap();
}

/// Covers: [F-REC-22] R-09 rows "flag set -> `tasks.start_file { path, review: true }` instead of the `FileCaptured` event" and
/// "flag off -> as before" (and the request of one run never reaches the next)
#[test]
fn a_run_that_asks_for_the_window_starts_the_file_task_with_review_and_the_next_run_does_not() {
    let mut r = rig(region(), true);
    // 1. The flag is set: the file task starts with `review`, and no `FileCaptured` event is sent for it
    record_once(&mut r, "recording.screen", settings_with_window());
    let calls = start_file_calls(&r);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["review"], json!(true));
    assert!(
        calls[0]["path"]
            .as_str()
            .unwrap()
            .ends_with("/ScreenRecording-1.mp4"),
        "{calls:?}"
    );
    assert!(calls[0]["task"].as_u64().unwrap() >= 1);
    assert!(
        r.files.0.lock().unwrap().is_empty(),
        "no FileCaptured for a reviewed run"
    );
    assert_eq!(state(&r).finished, 1);
    // 2. The next run has no flag: the old hand-over (the event) and no second `tasks.start_file`
    record_once(&mut r, "recording.screen", settings());
    let seen = r.files.0.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert!(seen[0].1.ends_with("/ScreenRecording-2.mp4"), "{seen:?}");
    assert_eq!(
        start_file_calls(&r).len(),
        1,
        "the review request leaked into the next run"
    );
    assert_eq!(state(&r).finished, 2);
}

/// Covers: [F-REC-22] R-09 row "GIF recording -> same"
#[test]
fn a_gif_run_that_asks_for_the_window_starts_the_file_task_with_review_on_the_gif() {
    let mut r = rig(region(), true);
    record_once(&mut r, "recording.gif", settings_with_window());
    let calls = start_file_calls(&r);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["review"], json!(true));
    assert!(
        calls[0]["path"]
            .as_str()
            .unwrap()
            .ends_with("/ScreenRecording-1.gif"),
        "{calls:?}"
    );
    assert!(r.files.0.lock().unwrap().is_empty());
    // Without the flag the GIF goes the old way
    record_once(&mut r, "recording.gif", settings());
    assert_eq!(r.files.0.lock().unwrap().len(), 1);
    assert_eq!(start_file_calls(&r).len(), 1);
}

/// Studio's Record makes its own files, a second press of the job stops it, and the editor opens on the session: no file task
/// runs, so the after-capture tasks of the classic recorder stay out of it.
/// Covers: [F-RL-REC-01]
#[test]
fn the_studio_job_opens_the_editor_on_the_saved_session() {
    // The pill has been asked to record
    let mut r = rig(region(), true);
    r.k.dispatch_as(
        Origin::Ui,
        "recording.studio_record",
        json!({ "settings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    assert!(state(&r).studio, "the recorder bar would open beside the pill");
    r.k.dispatch_as(
        Origin::Job,
        "recording.studio",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    r.k.settle().unwrap();
    let opened = r.k.view().get::<StudioOpens>().unwrap().calls.clone();
    assert_eq!(opened.len(), 1, "{:?}", state(&r).notice);
    assert!(opened[0].ends_with(".session.json"), "{opened:?}");
    // The manifest is on the disk and names the video, which is there too
    let manifest = r.fs.read(Path::new(&opened[0])).unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let video = Path::new(&opened[0]).with_file_name(manifest["videoFileName"].as_str().unwrap());
    assert!(r.fs.stat(&video).is_ok(), "{video:?}");
    assert!(r.files.0.lock().unwrap().is_empty());
    assert_eq!(state(&r).finished, 1);
}

/// While nothing records the job opens the pill with the settings of the job, and records nothing by itself.
/// Covers: [F-RL-REC-07]
#[test]
fn the_studio_job_opens_the_pill() {
    let mut r = rig(region(), true);
    r.k.dispatch_as(
        Origin::Job,
        "recording.studio",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    // The job itself records nothing
    r.k.settle().unwrap();
    assert_eq!(r.k.view().get::<StudioOpens>().unwrap().pills, [settings()]);
    assert_eq!((state(&r).running, state(&r).finished), (false, 0));
}

/// The source is asked for once: Source keeps it, and the recordings after it do not ask again.
/// Covers: [F-RL-REC-07]
#[test]
fn a_picked_source_is_kept_for_the_recordings() {
    let mut r = rig(region(), true);
    r.k.dispatch_as(Origin::Ui, "recording.studio_pick", json!({}))
        .unwrap();
    r.k.settle().unwrap();
    assert_eq!(state(&r).studio_source, Some(SourceName::Area(640, 360)));
    assert!(!state(&r).picking_source);
    // Two recordings of it
    for _ in 0..2 {
        r.k.dispatch_as(
            Origin::Ui,
            "recording.studio_record",
            json!({ "settings": settings() }),
        )
        .unwrap();
        until("recording", || r.recorder.state() == RecorderState::Recording);
        r.recorder.stop();
        r.k.settle().unwrap();
    }
    assert_eq!(state(&r).finished, 2);
    assert_eq!(r.host.picks.load(Ordering::SeqCst), 1);
}

/// A cancelled region opens nothing. Covers: [F-RL-REC-01]
#[test]
fn a_cancelled_studio_recording_opens_nothing() {
    let mut r = rig(None, true);
    // The region selection answers nothing
    r.k.dispatch_as(
        Origin::Ui,
        "recording.studio_record",
        json!({ "settings": settings() }),
    )
    .unwrap();
    r.k.settle().unwrap();
    assert!(r.k.view().get::<StudioOpens>().unwrap().calls.is_empty());
    assert_eq!(state(&r).last_not_started, Some("cancelled"));
}

/// Covers: [F-REC-08] the user is told that a recording failed (flow 11: a failed join fails the recording).
#[test]
fn a_failed_recording_tells_the_user_why() {
    let mut r = rig(region(), true);
    r.k.dispatch_as(
        Origin::Job,
        "recording.screen",
        json!({ "taskSettings": settings() }),
    )
    .unwrap();
    until("recording", || r.recorder.state() == RecorderState::Recording);
    // The file FFmpeg writes is lost under it
    let part = fake_platform()
        .paths
        .documents()
        .join("ShareX/Screenshots/ScreenRecording-1.part0.mp4");
    r.fs.delete(&part).unwrap();
    r.k.dispatch_as(Origin::Ui, "recording.stop", json!({})).unwrap();
    r.k.settle().unwrap();
    assert_eq!(state(&r).failed, 1);
    let tips = r.k.view().get::<Tips>().unwrap().texts.clone();
    assert_eq!(tips.len(), 1, "{tips:?}");
    assert!(tips[0].starts_with("FFmpeg stopped"), "{tips:?}");
}

/// Covers: [F-REC-08] the kept segment of a failed recording keeps its number: the next recording does not write over it.
#[test]
fn a_new_recording_does_not_take_the_number_of_a_kept_segment() {
    let mut r = rig(region(), true);
    record_once(&mut r, "recording.screen", settings());
    let first = r.files.0.lock().unwrap()[0].1.clone();
    // The next number has only a segment
    let kept = first.replace("ScreenRecording-1.mp4", "ScreenRecording-2.part0.mp4");
    r.fs.seed(Path::new(&kept), b"kept");
    record_once(&mut r, "recording.screen", settings());
    let second = r.files.0.lock().unwrap()[1].1.clone();
    assert!(second.ends_with("/ScreenRecording-3.mp4"), "{second}");
}

/// Records once with these capture settings and returns the arguments of the capture.
fn capture_args(job: &str, extra: serde_json::Value) -> String {
    let mut r = rig(region(), true);
    let mut settings = settings();
    let capture = settings["CaptureSettings"].as_object_mut().unwrap();
    capture.extend(extra.as_object().unwrap().clone());
    record_once(&mut r, job, settings);
    // The first run that writes a file; the listing of the encoders comes before it
    let runs = r.argvs.lock().unwrap().clone();
    runs.iter()
        .find(|args| args.iter().any(|a| a == "-y"))
        .unwrap()
        .join(" ")
}

/// Covers: [F-REC-18] owner review 2026-12-28 #5: a screen recording with the microphone on records it, a stored device by its
/// name and the default as the first one; the camera is not part of it. Off, or for a GIF, there is no sound.
#[test]
fn a_screen_recording_records_the_microphone_of_the_settings() {
    let on = json!({ "ScreenRecordSystemAudio": false, "ScreenRecordMicrophone": true, "ScreenRecordMicrophoneGain": 0.5,
        "ScreenRecordCamera": true });
    let args = capture_args("recording.screen", on.clone());
    assert!(args.contains("-f avfoundation -i none:Desk Mic"), "{args}");
    assert!(
        args.contains("volume=0.5") && args.contains("-map [aout]"),
        "{args}"
    );
    assert!(!args.contains("overlay"), "{args}");
    // Off
    let off = json!({ "ScreenRecordSystemAudio": false, "ScreenRecordMicrophone": false });
    assert!(!capture_args("recording.screen", off).contains("Desk Mic"));
    // An animated picture carries no sound
    assert!(!capture_args("recording.gif", on).contains("Desk Mic"));
}

/// Covers: [F-REC-08] owner review 2026-12-28 #14: the stop and pause hotkeys say that nothing is being recorded instead of doing nothing
#[test]
fn stop_and_pause_without_a_recording_are_refused_with_a_reason() {
    let mut r = rig(region(), true);
    // Neither has anything to act on
    for command in ["recording.stop", "recording.pause"] {
        let refused = r.k.dispatch_as(Origin::Ui, command, json!({})).unwrap_err();
        assert!(
            matches!(&refused, sx_kernel::CommandError::Disabled(m) if m.key == "recorder.not_recording"),
            "{command}: {refused:?}"
        );
    }
}
