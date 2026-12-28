//! R8-03: the headless recorder (start methods, toggle, pause, restart, abort, after-capture hand-over, exit while recording).
//! Ported from: `$TS packages/core/test/recording/recording-service.test.ts` and `services/app-service.test.ts` (F-APP-16).
//! FFmpeg is a scripted process that runs until it reads `q` (or is killed) and creates its output file in memory.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::os::Os;
use sx_feature_recording::recorder::{
    NotStarted, Note, Outcome, Recorder, RecorderConfig, RecorderHost, StartMethod, Timing,
};
use sx_ffmpeg::FfmpegOptions;
use sx_geometry::{Physical, Rect};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::process::{OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::plan::{PlanCapture, RecordingOutput};
use sx_recording_model::state_machine::RecorderState;

/// A scripted FFmpeg: the output file appears at once; the process runs until `q` or a kill (a concat ends at once).
struct LiveFfmpeg {
    fs: MemoryFileSystem,
    argvs: Mutex<Vec<Vec<String>>>,
    killed: Mutex<usize>,
    /// FFmpeg that never prints a frame.
    silent: AtomicBool,
    /// A recording whose arguments contain this text dies at once with exit code 1 and no file.
    dies_with: Mutex<Option<String>>,
}

struct LiveProcess {
    quit: Arc<AtomicBool>,
    killed: Arc<AtomicBool>,
    runner: Arc<LiveFfmpeg>,
    lines: std::collections::VecDeque<OutputLine>,
    stderr: Vec<u8>,
    code: i32,
}

impl Process for LiveProcess {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        // `q` is how FFmpeg is asked to finish the file
        if bytes == b"q" {
            self.quit.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        // Quiet until asked to end
        std::thread::sleep(timeout.min(Duration::from_millis(5)));
        // Scripted lines first
        if let Some(line) = self.lines.pop_front() {
            return Ok(Some(line));
        }
        // Asked to end: the streams close
        if self.quit.load(Ordering::SeqCst) {
            // No more lines
            return Ok(None);
        }
        Err(PlatformError::TimedOut)
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        // A killed process has no exit code
        let code = if self.killed.load(Ordering::SeqCst) {
            None
        } else {
            Some(self.code)
        };
        Ok(ProcessOutput {
            code,
            stdout: Vec::new(),
            stderr: self.stderr.clone(),
        })
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        self.killed.store(true, Ordering::SeqCst);
        self.quit.store(true, Ordering::SeqCst);
        *self.runner.killed.lock().unwrap() += 1;
        Ok(())
    }
}

/// The runner handed to the recorder.
struct Runner(Arc<LiveFfmpeg>);

impl ProcessRunner for Runner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        self.0.argvs.lock().unwrap().push(request.args.clone());
        let out = request.args.last().cloned().unwrap_or_default();
        let joined = request.args.join(" ");
        let dies = self
            .0
            .dies_with
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|text| joined.contains(text.as_str()));
        // A concat and an encode (an absolute input file) have no capture to wait for
        let encode = request
            .args
            .windows(2)
            .any(|w| w[0] == "-i" && w[1].starts_with('/'));
        let fixed = request.args.iter().any(|a| a == "-t");
        let finite = request.args.iter().any(|a| a == "concat") || encode || fixed;
        let mut lines = std::collections::VecDeque::new();
        let mut stderr = Vec::new();
        // A recording that cannot run says why and leaves no file
        if dies {
            stderr = b"Unknown encoder 'h264_videotoolbox'\n".to_vec();
        } else {
            self.0.fs.seed(Path::new(&out), b"video");
            let text = |stream, text: &str| OutputLine {
                stream,
                text: text.to_owned(),
            };
            // A capture prints its first frame; an encode prints progress blocks
            if encode {
                // for block in ["out_time_ms=500000", "progress=continue", "out_time_ms=1000000", "progress=
                for block in [
                    "out_time_ms=500000",
                    "progress=continue",
                    "out_time_ms=1000000",
                    "progress=end",
                ] {
                    lines.push_back(text(OutputStream::Stdout, block));
                }
            } else if !concat_args(&request.args) && !self.0.silent.load(Ordering::SeqCst) {
                lines.push_back(text(
                    OutputStream::Stderr,
                    "frame=    1 fps=0.0 q=0.0 size=       0kB time=00:00:00.00 bitrate=N/A speed=N/A",
                ));
            }
        }
        Ok(Box::new(LiveProcess {
            quit: Arc::new(AtomicBool::new(finite || dies)),
            killed: Arc::new(AtomicBool::new(false)),
            runner: Arc::clone(&self.0),
            lines,
            stderr,
            code: i32::from(dies),
        }))
    }
}

/// True for the join of the segments.
fn concat_args(args: &[String]) -> bool {
    args.iter().any(|a| a == "concat")
}

/// What the host was asked, and how it answers.
#[derive(Default)]
struct Host {
    calls: Mutex<Vec<String>>,
    confirm: AtomicBool,
    region: Mutex<Option<Rect<Physical>>>,
    review: Mutex<Option<Option<String>>>,
    displays: Mutex<Vec<sx_recording_model::mac_screen::RecordingDisplay>>,
    screens: Mutex<Vec<sx_recording_model::devices::CatalogDevice>>,
    x11_display: Mutex<Option<String>>,
}

impl Host {
    fn log(&self, what: String) {
        self.calls.lock().unwrap().push(what);
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl RecorderHost for Host {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        (*self.region.lock().unwrap()).or(Some(Rect::new(100.0, 100.0, 101.0, 51.0)))
    }
    fn active_window_rect(&self, client_area: bool) -> Option<Rect<Physical>> {
        self.log(format!("window client={client_area}"));
        Some(Rect::new(10.0, 10.0, 400.0, 300.0))
    }
    fn custom_region(&self) -> Option<Rect<Physical>> {
        Some(Rect::new(0.0, 0.0, 640.0, 480.0))
    }
    fn virtual_screen(&self) -> Rect<Physical> {
        Rect::new(0.0, 0.0, 1920.0, 1080.0)
    }
    fn confirm_abort(&self) -> bool {
        self.log("confirm".to_owned());
        self.confirm.load(Ordering::SeqCst)
    }
    fn review_after_capture(&self, file_name: &str) -> Option<String> {
        self.log(format!("review {file_name}"));
        // `None` answers Cancel; no scripted answer keeps the name
        self.review
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(Some(file_name.to_owned()))
    }
    fn run_file_job(&self, path: &str) {
        self.log(format!("file {path}"));
    }
    fn x11_display(&self) -> Option<String> {
        self.x11_display.lock().unwrap().clone()
    }
    fn displays(&self) -> Vec<sx_recording_model::mac_screen::RecordingDisplay> {
        self.displays.lock().unwrap().clone()
    }
    fn screens(&self) -> Vec<sx_recording_model::devices::CatalogDevice> {
        self.screens.lock().unwrap().clone()
    }
}

struct Rig {
    recorder: Arc<Recorder>,
    fs: MemoryFileSystem,
    runner: Arc<LiveFfmpeg>,
    host: Arc<Host>,
}

fn rig() -> Rig {
    rig_timed(Timing::default())
}

fn rig_timed(timing: Timing) -> Rig {
    // The runner and the recorder share one in-memory file system
    let fs = MemoryFileSystem::new();
    let runner = Arc::new(LiveFfmpeg {
        fs: fs.clone(),
        argvs: Mutex::default(),
        killed: Mutex::default(),
        silent: AtomicBool::new(false),
        dies_with: Mutex::default(),
    });
    let host = Arc::new(Host::default());
    let recorder = Recorder::with_timing(
        Arc::new(Runner(Arc::clone(&runner))),
        Arc::new(fs.clone()),
        host.clone(),
        timing,
    );
    Rig {
        recorder,
        fs,
        runner,
        host,
    }
}

fn config() -> RecorderConfig {
    RecorderConfig {
        ffmpeg: Some("/fake/ffmpeg".to_owned()),
        options: FfmpegOptions {
            video_source: "screen-capture-recorder".to_owned(),
            audio_source: String::new(),
            video_codec: "libx264".to_owned(),
            ..FfmpegOptions::default()
        },
        capture: PlanCapture {
            screen_record_fps: 30,
            gif_fps: 15,
            two_pass_encoding: false,
            require_hardware_encoder: false,
            video_bitrate: 3000.0,
            start_delay_enabled: false,
            start_delay: 0.0,
            fixed_duration: false,
            duration: 0.0,
        },
        platform: Os::Linux,
        output_path: "/out/rec.mp4".to_owned(),
        confirm_abort: false,
        sound: sx_feature_recording::recorder::Sound::default(),
        after_capture_window: false,
        client_area: false,
        encoders: None,
    }
}

/// Starts a recording on a thread and waits until it records.
fn start(r: &Rig, method: StartMethod, cfg: RecorderConfig) -> std::thread::JoinHandle<Outcome> {
    let recorder = Arc::clone(&r.recorder);
    let handle = std::thread::spawn(move || recorder.start(method, RecordingOutput::Video, &cfg));
    until(|| r.recorder.state() == RecorderState::Recording);
    handle
}

/// Polls until `condition` holds; a wrong expectation fails instead of hanging.
fn until(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    // Poll every few milliseconds
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn exists(r: &Rig, path: &str) -> bool {
    r.fs.exists(Path::new(path))
}

fn argvs(r: &Rig) -> Vec<Vec<String>> {
    r.runner.argvs.lock().unwrap().clone()
}

/// Covers: [F-REC-01] each start method gets its rectangle from the right place; the region is cut to even size and remembered.
#[test]
fn recording_start_methods_take_the_rectangle_from_the_right_place() {
    // Region: 101 x 51 is cut to 100 x 50, recorded into the first segment, joined on stop and handed to the file task
    let r = rig();
    let done = start(&r, StartMethod::Region, config());
    assert_eq!(argvs(&r)[0].last().unwrap(), "/out/rec.part0.mp4");
    assert!(argvs(&r)[0].join(" ").contains("100x50"), "{:?}", argvs(&r)[0]);
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    assert!(exists(&r, "/out/rec.mp4") && !exists(&r, "/out/rec.part0.mp4"));
    assert_eq!(r.host.calls(), ["file /out/rec.mp4"]);
    assert_eq!(
        r.recorder.last_region().map(|l| (l.width, l.height)),
        Some((100.0, 50.0))
    );

    // Active window: the client-area setting reaches the host
    let w = rig();
    let mut cfg = config();
    cfg.client_area = true;
    let done = start(&w, StartMethod::ActiveWindow, cfg);
    w.recorder.stop();
    done.join().unwrap();
    assert_eq!(w.host.calls()[0], "window client=true");

    // Custom region
    let c = rig();
    let done = start(&c, StartMethod::CustomRegion, config());
    c.recorder.stop();
    done.join().unwrap();
    assert_eq!(
        c.recorder.last_region().map(|l| (l.width, l.height)),
        Some((640.0, 480.0))
    );

    // Last region: the remembered one is recorded again; with none remembered nothing starts
    let l = rig();
    l.recorder.set_last_region(Rect::new(5.0, 6.0, 320.0, 200.0));
    let done = start(&l, StartMethod::LastRegion, config());
    assert!(argvs(&l)[0].join(" ").contains("320x200"));
    l.recorder.stop();
    done.join().unwrap();
    let never = rig();
    assert_eq!(
        never
            .recorder
            .start(StartMethod::LastRegion, RecordingOutput::Video, &config()),
        Outcome::NotStarted(NotStarted::Cancelled)
    );
}

/// Covers: [F-REC-04] toggle starts when idle and stops when recording.
#[test]
fn recording_toggle_starts_when_idle_and_stops_when_recording() {
    let r = rig();
    let recorder = Arc::clone(&r.recorder);
    let started =
        std::thread::spawn(move || recorder.toggle(StartMethod::Region, RecordingOutput::Video, &config()));
    until(|| r.recorder.state() == RecorderState::Recording);
    // The second press stops and returns nothing of its own
    assert_eq!(
        r.recorder
            .toggle(StartMethod::Region, RecordingOutput::Video, &config()),
        None
    );
    assert_eq!(
        started.join().unwrap(),
        Some(Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        })
    );
    assert_eq!(r.recorder.state(), RecorderState::Done);
}

/// Covers: [F-REC-09] restart throws away what was recorded and records again from the start.
#[test]
fn recording_restart_throws_away_the_recording_and_records_again() {
    let r = rig();
    let done = start(&r, StartMethod::Region, config());
    r.recorder.restart();
    // A second FFmpeg starts for the same first segment after the first one ended
    until(|| argvs(&r).len() == 2);
    until(|| r.recorder.state() == RecorderState::Recording);
    assert_eq!(argvs(&r)[1].last().unwrap(), "/out/rec.part0.mp4");
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    // Only one file is left: the second take
    assert!(exists(&r, "/out/rec.mp4") && !exists(&r, "/out/rec.part0.mp4"));
}

/// Covers: [F-REC-10] abort ends FFmpeg, deletes every file and reaches no after-capture step; with the confirmation on it asks first.
#[test]
fn recording_abort_deletes_the_files_and_asks_first_when_set() {
    // Without the confirmation the abort is immediate
    let r = rig();
    let done = start(&r, StartMethod::Region, config());
    assert!(r.recorder.abort(false));
    assert_eq!(done.join().unwrap(), Outcome::Aborted);
    assert!(!exists(&r, "/out/rec.part0.mp4") && !exists(&r, "/out/rec.mp4"));
    assert!(r.host.calls().is_empty());
    assert_eq!(r.recorder.state(), RecorderState::Aborted);

    // With the confirmation on: No keeps recording, Yes aborts
    let mut cfg = config();
    cfg.confirm_abort = true;
    let r = rig();
    let done = start(&r, StartMethod::Region, cfg);
    assert!(!r.recorder.abort(false));
    assert_eq!(r.recorder.state(), RecorderState::Recording);
    r.host.confirm.store(true, Ordering::SeqCst);
    assert!(r.recorder.abort(false));
    assert_eq!(done.join().unwrap(), Outcome::Aborted);
    assert_eq!(r.host.calls(), ["confirm", "confirm"]);

    // Nothing running: abort answers false and asks nothing
    let idle = rig();
    assert!(!idle.recorder.abort(false));
    assert!(idle.host.calls().is_empty());
}

/// Covers: [F-REC-22] without the after-capture window the file goes straight to the file task; with it a name can change; Cancel starts no task.
#[test]
fn recording_after_capture_window_renames_or_cancels() {
    // No window: straight to the file task
    let r = rig();
    let done = start(&r, StartMethod::Region, config());
    r.recorder.stop();
    done.join().unwrap();
    assert_eq!(r.host.calls(), ["file /out/rec.mp4"]);

    // The window renames the file; the job gets the new path
    let r = rig();
    *r.host.review.lock().unwrap() = Some(Some("renamed.mp4".to_owned()));
    let mut cfg = config();
    cfg.after_capture_window = true;
    let done = start(&r, StartMethod::Region, cfg.clone());
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/renamed.mp4".to_owned()
        }
    );
    assert_eq!(r.host.calls(), ["review rec.mp4", "file /out/renamed.mp4"]);
    assert!(exists(&r, "/out/renamed.mp4") && !exists(&r, "/out/rec.mp4"));

    // A taken name keeps the old file name
    let r = rig();
    r.fs.seed(Path::new("/out/taken.mp4"), b"other");
    *r.host.review.lock().unwrap() = Some(Some("taken.mp4".to_owned()));
    let done = start(&r, StartMethod::Region, cfg.clone());
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    assert_eq!(r.host.calls().last().unwrap(), "file /out/rec.mp4");

    // Cancel keeps the recording and starts no file task
    let r = rig();
    *r.host.review.lock().unwrap() = Some(None);
    let done = start(&r, StartMethod::Region, cfg);
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    assert!(exists(&r, "/out/rec.mp4"));
    assert_eq!(r.host.calls(), ["review rec.mp4"]);
}

/// Covers: [F-APP-16] exit while recording asks, aborts on Yes and does not exit; No keeps everything running.
#[test]
fn app_exit_while_recording_asks_to_abort() {
    let r = rig();
    // Idle: the app may exit and nothing is asked
    assert!(r.recorder.request_exit());
    assert!(r.host.calls().is_empty());

    let done = start(&r, StartMethod::Region, config());
    // No: the recording goes on and the app stays
    assert!(!r.recorder.request_exit());
    assert_eq!(r.recorder.state(), RecorderState::Recording);
    // Yes: aborted, and the app still does not exit in the same step
    r.host.confirm.store(true, Ordering::SeqCst);
    assert!(!r.recorder.request_exit());
    assert_eq!(done.join().unwrap(), Outcome::Aborted);
}

/// Covers: [F-REC-08] pause ends the segment, resume records the next, stop joins the two with a concat that copies.
#[test]
fn recording_pause_and_resume_join_the_segments() {
    let r = rig();
    let done = start(&r, StartMethod::Region, config());
    r.recorder.pause();
    until(|| r.recorder.state() == RecorderState::Paused);
    r.recorder.resume();
    until(|| r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    let all = argvs(&r);
    // Segment 0, segment 1, then the concat
    assert_eq!(all[1].last().unwrap(), "/out/rec.part1.mp4");
    assert!(all[2].iter().any(|a| a == "concat") && all[2].iter().any(|a| a == "copy"));
    assert!(
        exists(&r, "/out/rec.mp4") && !exists(&r, "/out/rec.part0.mp4") && !exists(&r, "/out/rec.part1.mp4")
    );
}

/// The message of a recording that failed.
fn failure(outcome: Outcome) -> String {
    // Any other end is a failed test
    let Outcome::Failed { message } = outcome else {
        panic!("the recording did not fail: {outcome:?}")
    };
    message
}

/// The toast shows one line of about 54 characters: the kept file's name must be inside it, for the names the app gives.
fn assert_names(message: &str, file: &str) {
    let (before, _) = message
        .split_once(file)
        .unwrap_or_else(|| panic!("{file} not in: {message}"));
    assert!(
        before.len() + "ScreenRecording-999.part0.mp4".len() <= 54,
        "cut off: {message}"
    );
}

/// Covers: [F-REC-08] what was recorded is deleted only on abort (convention 11.4): a failed join keeps the segments and says where.
#[test]
fn recording_a_failed_join_keeps_the_segments_and_names_their_place() {
    let r = rig();
    // Only the join fails; the pause makes it two segments
    *r.runner.dies_with.lock().unwrap() = Some("concat".to_owned());
    let done = start(&r, StartMethod::Region, config());
    r.recorder.pause();
    until(|| r.recorder.state() == RecorderState::Paused);
    r.recorder.resume();
    until(|| r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    let message = failure(done.join().unwrap());
    assert!(exists(&r, "/out/rec.part0.mp4") && exists(&r, "/out/rec.part1.mp4"));
    assert_names(&message, "rec.part0.mp4");
}

/// Covers: [F-REC-11] a failed GIF conversion keeps the recording it was made from and says where it is.
#[test]
fn recording_a_failed_gif_conversion_keeps_the_recording_and_names_its_place() {
    let r = rig();
    // Only the conversion writes the GIF
    *r.runner.dies_with.lock().unwrap() = Some("/out/rec.gif".to_owned());
    let recorder = Arc::clone(&r.recorder);
    let done =
        std::thread::spawn(move || recorder.start(StartMethod::Region, RecordingOutput::Gif, &config()));
    until(|| r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    let message = failure(done.join().unwrap());
    assert!(exists(&r, "/out/rec.mp4") && !exists(&r, "/out/rec.gif"));
    assert_names(&message, "rec.mp4");
}

/// Covers: [F-REC-03] no FFmpeg, no source, a region outside the screens and a busy recorder do not start.
#[test]
fn recording_refusals_do_not_start() {
    // No FFmpeg
    let r = rig();
    let mut cfg = config();
    cfg.ffmpeg = None;
    assert_eq!(
        r.recorder
            .start(StartMethod::Region, RecordingOutput::Video, &cfg),
        Outcome::NotStarted(NotStarted::Ffmpeg)
    );
    // No source
    let mut cfg = config();
    cfg.options.video_source = String::new();
    assert!(matches!(
        r.recorder.start(StartMethod::Region, RecordingOutput::Video, &cfg),
        Outcome::NotStarted(NotStarted::Problem(m)) if m == "The video and audio source both can't be None."
    ));
    // A region outside the screens
    *r.host.region.lock().unwrap() = Some(Rect::new(5000.0, 5000.0, 100.0, 100.0));
    assert!(matches!(
        r.recorder
            .start(StartMethod::Region, RecordingOutput::Video, &config()),
        Outcome::NotStarted(NotStarted::Problem(_))
    ));
    // Busy: a second start while one records
    *r.host.region.lock().unwrap() = None;
    let done = start(&r, StartMethod::Region, config());
    assert_eq!(
        r.recorder
            .start(StartMethod::Region, RecordingOutput::Video, &config()),
        Outcome::NotStarted(NotStarted::Busy)
    );
    r.recorder.stop();
    done.join().unwrap();
}

/// What a recorder told its listeners, as readable strings (`recording`, `countdown:3`, `encoding`, ...).
fn heard(r: &Rig) -> Arc<Mutex<Vec<String>>> {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    r.recorder.subscribe(Arc::new(move |note| {
        // Every state keeps its name, the countdown its second, the second pass only that it runs
        let text = match note {
            Note::State(state) => format!("{state:?}").to_lowercase(),
            Note::Countdown(left) => format!("countdown:{left}"),
            Note::Encoding(_) => "encoding%".to_owned(),
            Note::LeftOut(_) => "left-out".to_owned(),
        };
        sink.lock().unwrap().push(text);
    }));
    heard
}

fn timed(step_ms: u64, frame_ms: u64) -> Timing {
    Timing {
        countdown_step: Duration::from_millis(step_ms),
        first_frame: Duration::from_millis(frame_ms),
    }
}

fn delayed(seconds: f64) -> RecorderConfig {
    let mut cfg = config();
    cfg.capture.start_delay_enabled = true;
    cfg.capture.start_delay = seconds;
    cfg
}

/// Starts on a thread and waits for `state`.
fn start_until(
    r: &Rig,
    cfg: RecorderConfig,
    output: RecordingOutput,
    state: RecorderState,
) -> std::thread::JoinHandle<Outcome> {
    let recorder = Arc::clone(&r.recorder);
    let handle = std::thread::spawn(move || recorder.start(StartMethod::Region, output, &cfg));
    until(|| r.recorder.state() == state);
    handle
}

/// Covers: [F-REC-06] the start delay counts down once, announced second by second, before FFmpeg starts.
#[test]
fn recording_start_delay_counts_down_before_ffmpeg_starts() {
    // let r = rig_timed(timed(20, 5000))
    let r = rig_timed(timed(20, 5000));
    let notes = heard(&r);
    let done = start(&r, StartMethod::Region, delayed(3.0));
    r.recorder.stop();
    assert!(matches!(done.join().unwrap(), Outcome::Done { .. }));
    assert_eq!(
        *notes.lock().unwrap(),
        [
            "beforestart",
            "countdown",
            "countdown:3",
            "countdown:2",
            "countdown:1",
            "recording",
            "stopping",
            "done"
        ]
    );
    assert_eq!(argvs(&r).len(), 1);
}

/// Covers: [F-REC-06][FS-11-02] Start during the start delay skips the rest of it and records at once.
#[test]
fn recording_start_during_the_delay_skips_the_rest() {
    // A one-minute step: only a skip can reach Recording in time
    let r = rig_timed(timed(60_000, 5000));
    let done = start_until(&r, delayed(5.0), RecordingOutput::Video, RecorderState::Countdown);
    assert!(argvs(&r).is_empty());
    r.recorder.stop();
    until(|| r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    assert!(matches!(done.join().unwrap(), Outcome::Done { .. }));
}

/// Covers: [F-REC-10] abort during the start delay ends the recording before FFmpeg ever starts.
#[test]
fn recording_abort_during_the_delay_never_starts_ffmpeg() {
    // let r = rig_timed(timed(60_000, 5000))
    let r = rig_timed(timed(60_000, 5000));
    let done = start_until(&r, delayed(5.0), RecordingOutput::Video, RecorderState::Countdown);
    assert!(r.recorder.abort(true));
    assert_eq!(done.join().unwrap(), Outcome::Aborted);
    assert!(argvs(&r).is_empty());
    assert_eq!(r.recorder.state(), RecorderState::Aborted);
}

/// Covers: [F-REC-09] restart during the start delay counts down again from the beginning.
#[test]
fn recording_restart_during_the_delay_counts_down_again() {
    // let r = rig_timed(timed(40, 5000))
    let r = rig_timed(timed(40, 5000));
    let notes = heard(&r);
    let done = start_until(&r, delayed(2.0), RecordingOutput::Video, RecorderState::Countdown);
    until(|| notes.lock().unwrap().iter().any(|n| n == "countdown:1"));
    r.recorder.restart();
    until(|| r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    done.join().unwrap();
    let counts: Vec<String> = notes
        .lock()
        .unwrap()
        .iter()
        .filter(|n| n.starts_with("countdown:"))
        .cloned()
        .collect();
    assert_eq!(
        counts,
        ["countdown:2", "countdown:1", "countdown:2", "countdown:1"]
    );
}

/// Covers: [F-REC-07] a fixed duration ends the segment by itself and the recording completes.
#[test]
fn recording_fixed_duration_ends_by_itself() {
    // let r = rig()
    let r = rig();
    let mut cfg = config();
    cfg.capture.fixed_duration = true;
    cfg.capture.duration = 2.0;
    let out = r
        .recorder
        .start(StartMethod::Region, RecordingOutput::Video, &cfg);
    assert_eq!(
        out,
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    assert!(
        argvs(&r)[0].windows(2).any(|w| w[0] == "-t" && w[1] == "2.0"),
        "{:?}",
        argvs(&r)[0]
    );
}

/// Covers: [FS-11-05] FFmpeg that never prints a frame is given up after the deadline: killed, files removed, a failure.
#[test]
fn recording_without_a_first_frame_is_given_up_after_the_deadline() {
    // let r = rig_timed(timed(20, 150))
    let r = rig_timed(timed(20, 150));
    r.runner.silent.store(true, Ordering::SeqCst);
    let out = r
        .recorder
        .start(StartMethod::Region, RecordingOutput::Video, &config());
    assert_eq!(
        out,
        Outcome::Failed {
            message: "FFmpeg did not start capturing in time.".to_owned()
        }
    );
    assert_eq!(*r.runner.killed.lock().unwrap(), 1);
    assert!(!exists(&r, "/out/rec.part0.mp4") && !exists(&r, "/out/rec.mp4"));
    assert_eq!(r.recorder.state(), RecorderState::Failed);
}

/// Covers: [FS-11-05] FFmpeg that dies on its own is a failure with its exit code and its last messages.
#[test]
fn recording_that_dies_fails_with_the_exit_code_and_last_messages() {
    // let r = rig()
    let r = rig();
    *r.runner.dies_with.lock().unwrap() = Some("libx264".to_owned());
    // let Outcome::Failed { message } = r.recorder.start(StartMethod::Region, RecordingOutput::V
    let Outcome::Failed { message } =
        r.recorder
            .start(StartMethod::Region, RecordingOutput::Video, &config())
    else {
        panic!("a dying FFmpeg must fail the recording");
    };
    assert!(
        message.starts_with("FFmpeg stopped with exit code 1:"),
        "{message}"
    );
    assert!(message.contains("Unknown encoder"), "{message}");
    assert!(!exists(&r, "/out/rec.part0.mp4"));
}

/// Covers: [F-REC-04][FS-11-05] a substituted hardware encoder that cannot run is replaced by the configured codec.
#[test]
fn recording_hardware_encoder_that_fails_falls_back_to_the_configured_codec() {
    // let r = rig()
    let r = rig();
    *r.runner.dies_with.lock().unwrap() = Some("h264_nvenc".to_owned());
    let mut cfg = config();
    cfg.capture.require_hardware_encoder = true;
    cfg.encoders = Some(["h264_nvenc".to_owned()].into_iter().collect());
    let done = start(&r, StartMethod::Region, cfg);
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mp4".to_owned()
        }
    );
    let runs = argvs(&r);
    assert!(runs[0].contains(&"h264_nvenc".to_owned()), "{:?}", runs[0]);
    assert!(
        runs[1].contains(&"libx264".to_owned()) && !runs[1].contains(&"h264_nvenc".to_owned()),
        "{:?}",
        runs[1]
    );
}

/// Covers: [FS-11-01] macOS records the screen holding the region, found by name, and crops relative to it.
#[test]
fn recording_macos_records_the_screen_holding_the_region() {
    // use sx_recording_model::devices::CatalogDevice
    use sx_recording_model::devices::CatalogDevice;
    use sx_recording_model::mac_screen::RecordingDisplay;
    let r = rig();
    let screen = |n: u32| CatalogDevice {
        id: format!("Capture screen {n}"),
        name: format!("Capture screen {n}"),
        kind: sx_recording_model::devices::MediaDeviceKind::Screen,
        index: Some(n + 1),
    };
    *r.host.screens.lock().unwrap() = vec![screen(0), screen(1)];
    *r.host.displays.lock().unwrap() = vec![
        RecordingDisplay {
            bounds: Rect::new(0.0, 0.0, 1000.0, 800.0),
            is_primary: true,
        },
        RecordingDisplay {
            bounds: Rect::new(1000.0, 0.0, 800.0, 600.0),
            is_primary: false,
        },
    ];
    *r.host.region.lock().unwrap() = Some(Rect::new(1100.0, 50.0, 200.0, 100.0));
    let mut cfg = config();
    cfg.platform = Os::Macos;
    // cfg.options.video_source = "Capture screen 0".to_owned()
    cfg.options.video_source = "Capture screen 0".to_owned();
    let done = start(&r, StartMethod::Region, cfg);
    let argv = argvs(&r)[0].clone();
    r.recorder.stop();
    done.join().unwrap();
    let at = argv.iter().position(|a| a == "-i").unwrap();
    assert_eq!(argv[at + 1], "2:none", "{argv:?}");
    let vf = argv.iter().position(|a| a == "-vf").unwrap();
    assert_eq!(argv[vf + 1], "crop=200:100:100:50", "{argv:?}");
}

/// Covers: [FS-11-01] Linux records the X11 screen this session runs on, which is often not `:0`.
#[test]
fn recording_linux_records_the_screen_of_this_session() {
    let r = rig();
    *r.host.x11_display.lock().unwrap() = Some(":99".to_owned());
    *r.host.region.lock().unwrap() = Some(Rect::new(300.0, 200.0, 360.0, 270.0));
    let mut cfg = config();
    cfg.options.video_source = "x11grab".to_owned();
    let done = start(&r, StartMethod::Region, cfg);
    let argv = argvs(&r)[0].clone();
    r.recorder.stop();
    done.join().unwrap();
    // The value FFmpeg opens
    let at = argv.iter().position(|a| a == "-i").unwrap();
    assert_eq!(argv[at + 1], ":99+300,200", "{argv:?}");
}

/// Covers: [F-REC-02][F-REC-11][FS-11-03] GIF records a lossless MP4, encodes it with the GIF frame rate, deletes the intermediate and delivers the GIF.
#[test]
fn recording_gif_encodes_the_lossless_intermediate_and_deletes_it() {
    // let r = rig()
    let r = rig();
    let notes = heard(&r);
    let mut cfg = config();
    cfg.capture.gif_fps = 12;
    let recorder = Arc::clone(&r.recorder);
    let done = std::thread::spawn(move || recorder.start(StartMethod::Region, RecordingOutput::Gif, &cfg));
    until(|| r.recorder.state() == RecorderState::Recording);
    assert!(argvs(&r)[0].join(" ").contains("-r 12"), "{:?}", argvs(&r)[0]);
    // r.recorder.stop()
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.gif".to_owned()
        }
    );
    let encode = argvs(&r).last().unwrap().clone();
    assert!(encode.contains(&"/out/rec.mp4".to_owned()), "{encode:?}");
    assert_eq!(encode.last().unwrap(), "/out/rec.gif");
    assert!(!exists(&r, "/out/rec.mp4") && exists(&r, "/out/rec.gif"));
    assert!(notes.lock().unwrap().contains(&"encoding".to_owned()));
    assert!(
        notes.lock().unwrap().contains(&"encoding%".to_owned()),
        "the second pass reports its progress"
    );
    assert_eq!(r.host.calls(), ["file /out/rec.gif"]);
}

/// Covers: [F-REC-11][FS-11-03] two-pass encoding keeps the codec's extension and encodes after recording.
#[test]
fn recording_two_pass_keeps_the_codecs_extension() {
    // let r = rig()
    let r = rig();
    let mut cfg = config();
    cfg.capture.two_pass_encoding = true;
    cfg.options.video_codec = "libvpx_vp9".to_owned();
    let done = start(&r, StartMethod::Region, cfg);
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.webm".to_owned()
        }
    );
    assert!(exists(&r, "/out/rec.webm") && !exists(&r, "/out/rec.mp4"));
}

/// Covers: [F-REC-25][FS-11-07] audio-only records with no picture, whatever the region, into the audio container.
#[test]
fn recording_audio_only_ignores_the_region() {
    // let r = rig()
    let r = rig();
    *r.host.region.lock().unwrap() = Some(Rect::new(5000.0, 5000.0, 0.0, 0.0));
    let mut cfg = config();
    cfg.options.video_source = String::new();
    cfg.options.audio_source = "default".to_owned();
    cfg.options.audio_codec = "libvoaacenc".to_owned();
    let done = start(&r, StartMethod::Region, cfg);
    r.recorder.stop();
    assert_eq!(
        done.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.m4a".to_owned()
        }
    );
}

/// Covers: [FS-11-05] Stop before the first frame still finishes the file; Pause there is ignored.
#[test]
fn recording_stop_before_the_first_frame_finishes_the_file() {
    // let r = rig()
    let r = rig();
    r.runner.silent.store(true, Ordering::SeqCst);
    let notes = heard(&r);
    let done = start_until(&r, config(), RecordingOutput::Video, RecorderState::BeforeStart);
    until(|| !argvs(&r).is_empty());
    r.recorder.pause();
    assert_eq!(r.recorder.state(), RecorderState::BeforeStart);
    r.recorder.stop();
    assert!(matches!(done.join().unwrap(), Outcome::Done { .. }));
    assert!(notes.lock().unwrap().contains(&"stopping".to_owned()));
}

/// Covers: [F-REC-06][FS-11-11] moving the region while waiting or paused records the next segment there, kept on the screen.
#[test]
fn recording_move_region_while_waiting_or_paused_is_clamped_to_the_screens() {
    let r = rig_timed(timed(60_000, 5000));
    let done = start_until(&r, delayed(1.0), RecordingOutput::Video, RecorderState::Countdown);
    assert!(r.recorder.move_region(50.0, 20.0));
    r.recorder.stop();
    until(|| r.recorder.state() == RecorderState::Recording);
    let first = argvs(&r)[0].join(" ");
    assert!(first.contains("150") && first.contains("120"), "{first}");
    // Recording: the region cannot move
    assert!(!r.recorder.move_region(5.0, 5.0));
    r.recorder.pause();
    until(|| r.recorder.state() == RecorderState::Paused);
    assert!(r.recorder.move_region(5000.0, 0.0));
    r.recorder.resume();
    until(|| argvs(&r).len() == 2);
    assert!(argvs(&r)[1].join(" ").contains("1820"), "{:?}", argvs(&r)[1]);
    until(|| r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    assert!(matches!(done.join().unwrap(), Outcome::Done { .. }));
    // Nothing records any more: moving is refused
    assert!(!r.recorder.move_region(1.0, 1.0));
}

/// A configuration with a microphone, on Linux names.
fn with_microphone() -> RecorderConfig {
    let mut cfg = config();
    let microphone = sx_recording_model::extras::LeftOut {
        microphone: true,
        ..Default::default()
    };
    cfg.sound = sx_feature_recording::recorder::Sound {
        inputs: vec![sx_ffmpeg::mix::ExtraAudioInput {
            input_args: ["-f", "pulse", "-i", "mic0"].map(String::from).to_vec(),
            gain: 1.0,
        }],
        recorded: microphone,
        left_out: Default::default(),
    };
    cfg
}

/// Covers: [F-REC-18] owner review 2026-12-28 #5: every segment of a video recording has the microphone, also after a pause
#[test]
fn every_segment_records_the_microphone() {
    let r = rig();
    let heard = heard(&r);
    let done = start(&r, StartMethod::Region, with_microphone());
    // A pause and a resume make a second segment
    r.recorder.pause();
    until(|| r.recorder.state() == RecorderState::Paused);
    r.recorder.resume();
    until(|| r.recorder.state() == RecorderState::Recording && argvs(&r).len() == 2);
    r.recorder.stop();
    assert!(matches!(done.join().unwrap(), Outcome::Done { .. }));
    // Both segments open the device and write its sound into the file
    for args in &argvs(&r)[..2] {
        let line = args.join(" ");
        assert!(
            line.contains("-f pulse -i mic0") && line.contains("-map [aout]"),
            "{line}"
        );
    }
    assert!(!heard.lock().unwrap().contains(&"left-out".to_owned()));
}

/// Covers: [F-REC-18] owner review 2026-12-28 #5: a microphone that cannot be opened (no permission) does not cost the recording:
/// it goes on without sound and the user is told once
#[test]
fn a_microphone_that_fails_leaves_the_video_and_a_message() {
    let r = rig();
    let heard = heard(&r);
    // FFmpeg ends at once when it is asked for this microphone
    *r.runner.dies_with.lock().unwrap() = Some("mic0".to_owned());
    let done = start(&r, StartMethod::Region, with_microphone());
    r.recorder.stop();
    assert!(matches!(done.join().unwrap(), Outcome::Done { .. }));
    assert!(!argvs(&r)[1].join(" ").contains("mic0"));
    let told = heard.lock().unwrap().iter().filter(|t| *t == "left-out").count();
    assert_eq!(told, 1);
}
