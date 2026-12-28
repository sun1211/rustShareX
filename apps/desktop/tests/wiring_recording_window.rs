//! R-08: recording the active window records that window (`ScreenRecorderActiveWindow`, `ScreenRecorderGIFActiveWindow`).
//!
//! Spec (`docs/flow/11-screen-recording.md` section 2): step 6 "Active window -> window rectangle", step 7 "Intersect with
//! the virtual screen; even width/height when ... the codec requires it", and `$TS` `toEvenSize` ("Round dimensions down to
//! even numbers (never grow past the captured area)"). Card R-08 of `docs/plan/v3/08-task-cards.md`: "Minimised, no window
//! or an error -> None" (the recorder then answers not started); Q5: with `CaptureClientArea` on, macOS records the full
//! window as `$TS` does.
//!
//! Bug: `DesktopScreens::active_window_rect` answered `None` for every call, so the two jobs never recorded anything.
//!
//! The tests run the real chain of the app: the desktop's `DesktopScreens` over the platform's window inspector and
//! displays, the recorder hub, and the real `Recorder`. Only the OS is scripted: the window list (`ScriptedWindowInspector`),
//! the displays (the `720p` fixture layout: one 1280 x 720 screen at the origin) and FFmpeg (a process double that records
//! the argv and writes the output file). The Windows argv names the capture rectangle in plain pairs
//! (`-offset_x X -offset_y Y -video_size WxH`, `$TS` `recording-args.ts`), so the expectations below are read straight off it.
//! Covers: [F-REC-01] [F-REC-02]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::recorder_host::DesktopScreens;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::os::Os;
use sx_feature_capture::overlay::hub::OverlayHub;
use sx_feature_recording::hub::RecorderHub;
use sx_feature_recording::recorder::{
    NotStarted, Outcome, Recorder, RecorderConfig, RecorderHost, StartMethod,
};
use sx_feature_recording::settings::RecordingSettings;
use sx_geometry::{Physical, Rect};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakePaths, FixtureScreenCapturer, MemoryFileSystem, ScriptedWindowInspector};
use sx_platform::process::{OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_platform::windows::{ControlInfo, WindowDetail, WindowInfo, WindowInspector};
use sx_recording_model::plan::RecordingOutput;
use sx_recording_model::state_machine::RecorderState;

/// Where the recording of every case goes.
const OUT: &str = "/out/rec.mp4";

/// One FFmpeg process: a capture prints a frame and ends when it reads `q`, like the real one.
struct Capture {
    quit: Arc<AtomicBool>,
    lines: Vec<OutputLine>,
}

impl Process for Capture {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        // `q` is how FFmpeg is asked to finish the file
        if bytes == b"q" {
            self.quit.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        std::thread::sleep(timeout.min(Duration::from_millis(5)));
        // The first frame line comes first
        if let Some(line) = self.lines.pop() {
            return Ok(Some(line));
        }
        // Closed once asked to end, quiet before
        if self.quit.load(Ordering::SeqCst) {
            Ok(None)
        } else {
            Err(PlatformError::TimedOut)
        }
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        Ok(ProcessOutput {
            code: Some(0),
            ..ProcessOutput::default()
        })
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        self.quit.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Starts the capture double for every spawn and keeps the argv of each.
struct Runner {
    fs: MemoryFileSystem,
    argvs: Arc<Mutex<Vec<Vec<String>>>>,
}

impl ProcessRunner for Runner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        self.argvs.lock().unwrap().push(request.args.clone());
        // The output file appears at once, as FFmpeg creates it when it starts
        let out = request.args.last().cloned().unwrap_or_default();
        self.fs.seed(Path::new(&out), b"video");
        Ok(Box::new(Capture {
            quit: Arc::new(AtomicBool::new(false)),
            lines: vec![OutputLine {
                stream: OutputStream::Stderr,
                text: "frame=    1 fps=0.0 q=0.0 size=       0kB time=00:00:00.00 bitrate=N/A speed=N/A"
                    .to_owned(),
            }],
        }))
    }
}

/// An inspector whose every question fails, like the macOS one without the screen-recording permission.
struct Refusing;

impl WindowInspector for Refusing {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        Err(PlatformError::Permission("screen recording".into()))
    }
    fn list_windows(&self, _include_children: bool) -> PlatformResult<Vec<WindowInfo>> {
        Err(PlatformError::Permission("screen recording".into()))
    }
    fn describe(&self, _id: &str) -> PlatformResult<Vec<WindowDetail>> {
        Ok(Vec::new())
    }
    fn control_at(&self, _point: sx_geometry::Point<Physical>) -> PlatformResult<Option<ControlInfo>> {
        Ok(None)
    }
    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        Ok(false)
    }
}

/// The chain under test with the scripted OS around it.
struct Rig {
    recorder: Arc<Recorder>,
    windows: ScriptedWindowInspector,
    fs: MemoryFileSystem,
    argvs: Arc<Mutex<Vec<Vec<String>>>>,
}

/// A window of the scripted desktop.
fn window(id: &str, bounds: Rect<Physical>, minimised: bool) -> WindowInfo {
    WindowInfo {
        id: id.to_owned(),
        title: "Notes".to_owned(),
        process_name: "Notes".to_owned(),
        bounds,
        is_minimized: minimised,
        is_maximized: false,
        parent_id: None,
    }
}

/// Builds the chain; `inspector` is the platform's window inspector (the scripted one unless a case replaces it).
fn rig_over(inspector: Arc<dyn WindowInspector>, windows: ScriptedWindowInspector) -> Rig {
    let fs = MemoryFileSystem::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The app's displays: one 1280 x 720 screen at the origin
    let layout =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/720p");
    let screen = FixtureScreenCapturer::from_folder(&layout).unwrap();
    platform.displays = Arc::new(screen.clone());
    platform.capturer = Arc::new(screen);
    platform.windows = inspector;
    // The services and the hub exactly as `compose` builds them
    let overlay = Arc::new(OverlayHub::new(None));
    let hub = RecorderHub::new(Arc::new(DesktopScreens::new(&platform, overlay)));
    let argvs = Arc::new(Mutex::new(Vec::new()));
    let runner = Runner {
        fs: fs.clone(),
        argvs: Arc::clone(&argvs),
    };
    let recorder = Recorder::new(
        Arc::new(runner),
        Arc::new(fs.clone()),
        Arc::clone(&hub) as Arc<dyn RecorderHost>,
    );
    Rig {
        recorder,
        windows,
        fs,
        argvs,
    }
}

/// The chain over a scripted desktop.
fn rig() -> Rig {
    let windows = ScriptedWindowInspector::new();
    rig_over(Arc::new(windows.clone()), windows)
}

/// The recorder's settings: x264 video of the screen through `gdigrab`, the Windows backend that names the rectangle in pairs.
fn config(client_area: bool) -> RecorderConfig {
    let settings = RecordingSettings::from_json(&serde_json::json!({
        "CaptureSettings": { "FFmpegOptions": { "videoSource": "gdigrab", "videoCodec": "libx264" } }
    }));
    RecorderConfig {
        ffmpeg: Some("/fake/ffmpeg".to_owned()),
        options: settings.options,
        capture: settings.capture,
        platform: Os::Windows,
        output_path: OUT.to_owned(),
        confirm_abort: false,
        sound: sx_feature_recording::recorder::Sound::default(),
        encoders: None,
        after_capture_window: false,
        client_area,
    }
}

impl Rig {
    /// Starts an active-window recording on a thread, waits until it records, stops it and returns how it ended.
    fn record(&self, client_area: bool) -> Outcome {
        let recorder = Arc::clone(&self.recorder);
        let cfg = config(client_area);
        let run = std::thread::spawn(move || {
            recorder.start(StartMethod::ActiveWindow, RecordingOutput::Video, &cfg)
        });
        let end = Instant::now() + Duration::from_secs(5);
        // Poll until the recorder records (or the run already ended without starting)
        while self.recorder.state() != RecorderState::Recording && !run.is_finished() {
            assert!(Instant::now() < end, "the recording never started");
            std::thread::sleep(Duration::from_millis(2));
        }
        self.recorder.stop();
        run.join().unwrap()
    }

    /// The argv of the first FFmpeg start, `None` when none started.
    fn first_argv(&self) -> Option<Vec<String>> {
        self.argvs.lock().unwrap().first().cloned()
    }
}

/// The value after `flag` in an argv.
fn after<'a>(argv: &'a [String], flag: &str) -> Option<&'a str> {
    argv.iter()
        .position(|a| a == flag)
        .and_then(|i| argv.get(i + 1))
        .map(String::as_str)
}

/// The capture rectangle of an argv as (x, y, "WxH").
fn rectangle(argv: &[String]) -> (Option<&str>, Option<&str>, Option<&str>) {
    (
        after(argv, "-offset_x"),
        after(argv, "-offset_y"),
        after(argv, "-video_size"),
    )
}

/// Covers: [F-REC-01] R-08 row "fake active window 400x300 -> the FFmpeg arguments record 400x300 at its position"
#[test]
fn the_active_window_is_recorded_at_its_size_and_position() {
    let r = rig();
    r.windows.set_windows(
        vec![window("w1", Rect::new(10.0, 10.0, 400.0, 300.0), false)],
        Some("w1"),
    );
    // 1. The recording ends well with the file in place
    let outcome = r.record(false);
    assert_eq!(outcome, Outcome::Done { path: OUT.to_owned() });
    assert!(r.fs.exists(Path::new(OUT)));
    // 2. FFmpeg was started once, on the window's rectangle
    let argv = r.first_argv().expect("FFmpeg was started");
    assert_eq!(
        rectangle(&argv),
        (Some("10"), Some("10"), Some("400x300")),
        "argv: {argv:?}"
    );
    // 3. The recorder remembers the region as the last region of the app
    assert_eq!(
        r.recorder.last_region().map(|g| (g.x, g.y, g.width, g.height)),
        Some((10.0, 10.0, 400.0, 300.0))
    );
}

/// Covers: [F-REC-02] R-08 row "odd size 401x301 -> even size" (flow 11 step 7, `$TS` `toEvenSize`: round down)
#[test]
fn an_odd_sized_window_is_rounded_down_to_an_even_size() {
    let r = rig();
    r.windows.set_windows(
        vec![window("w1", Rect::new(11.0, 21.0, 401.0, 301.0), false)],
        Some("w1"),
    );
    r.record(false);
    let argv = r.first_argv().expect("FFmpeg was started");
    // The position stays, each odd side loses one pixel
    assert_eq!(
        rectangle(&argv),
        (Some("11"), Some("21"), Some("400x300")),
        "argv: {argv:?}"
    );
}

/// Covers: [F-REC-02] R-08 row "the window is partly off screen -> cut to the screen"
#[test]
fn a_window_partly_off_the_screen_is_cut_to_the_screen() {
    // 1. Past the right and bottom edges of the 1280 x 720 screen: 1200..1600 -> 80 wide, 600..900 -> 120 high
    let r = rig();
    r.windows.set_windows(
        vec![window("w1", Rect::new(1200.0, 600.0, 400.0, 300.0), false)],
        Some("w1"),
    );
    r.record(false);
    let argv = r.first_argv().expect("FFmpeg was started");
    assert_eq!(
        rectangle(&argv),
        (Some("1200"), Some("600"), Some("80x120")),
        "argv: {argv:?}"
    );
    // 2. Past the left and top edges: -50..350 and -30..270 leave 350 x 270 at the origin
    let r = rig();
    r.windows.set_windows(
        vec![window("w1", Rect::new(-50.0, -30.0, 400.0, 300.0), false)],
        Some("w1"),
    );
    r.record(false);
    let argv = r.first_argv().expect("FFmpeg was started");
    assert_eq!(
        rectangle(&argv),
        (Some("0"), Some("0"), Some("350x270")),
        "argv: {argv:?}"
    );
}

/// Covers: [F-REC-01] R-08 rows "no active window -> not started, no file" and "minimised, or an error -> None"
#[test]
fn no_window_a_minimised_window_or_an_inspector_error_starts_nothing() {
    // 1. No active window: the recorder answers not started (cancelled), FFmpeg never starts, no file
    let r = rig();
    assert_eq!(r.record(false), Outcome::NotStarted(NotStarted::Cancelled));
    assert_eq!(r.first_argv(), None, "FFmpeg must not start without a window");
    assert!(!r.fs.exists(Path::new(OUT)) && !r.fs.exists(Path::new("/out/rec.part0.mp4")));
    // 2. A minimised active window has nothing on the screen to record
    let r = rig();
    r.windows.set_windows(
        vec![window("w1", Rect::new(10.0, 10.0, 400.0, 300.0), true)],
        Some("w1"),
    );
    assert_eq!(r.record(false), Outcome::NotStarted(NotStarted::Cancelled));
    assert_eq!(r.first_argv(), None);
    // 3. An inspector that cannot answer (no permission) is the same
    let r = rig_over(Arc::new(Refusing), ScriptedWindowInspector::new());
    assert_eq!(r.record(false), Outcome::NotStarted(NotStarted::Cancelled));
    assert_eq!(r.first_argv(), None);
    assert!(!r.fs.exists(Path::new(OUT)));
}

/// Covers: [F-REC-01] Q5 "with `CaptureClientArea` on, macOS records the full window, as `$TS`"
#[test]
fn the_client_area_setting_still_records_the_whole_window() {
    // The scripted desktop has one window, the active one
    let r = rig();
    r.windows.set_windows(
        vec![window("w1", Rect::new(10.0, 10.0, 400.0, 300.0), false)],
        Some("w1"),
    );
    // The client-area flag is on, and macOS has no client-area query to honour it with
    r.record(true);
    // The whole window is recorded: the same rectangle as with the flag off
    let argv = r.first_argv().expect("FFmpeg was started");
    assert_eq!(
        rectangle(&argv),
        (Some("10"), Some("10"), Some("400x300")),
        "argv: {argv:?}"
    );
}
