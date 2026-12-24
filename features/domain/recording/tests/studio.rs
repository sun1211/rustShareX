//! A Studio recording over a scripted FFmpeg (plan v8 K-04): segments, telemetry, camera, system audio and the manifest.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::unreachable)]

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::os::Os;
use sx_cursor_telemetry::{Interaction, Sample, from_json, to_lines};
use sx_feature_recording::recorder::{
    Note, Outcome, PickedSource, Recorder, RecorderConfig, RecorderHost, StartMethod, Timing,
};
use sx_feature_recording::studio::StudioSetup;
use sx_feature_recording::telemetry::TelemetryDeps;
use sx_ffmpeg::FfmpegOptions;
use sx_ffmpeg::studio::StudioTrack;
use sx_geometry::{Physical, Point, Rect};
use sx_kernel::scheduler::FakeClock;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{
    FakeCursorAndWallpaper, FakeGlobalHotkeys, FakeInputHooks, FakeMediaDevices, MemoryFileSystem,
    ScriptedWindowInspector,
};
use sx_platform::fs::FileSystem;
use sx_platform::input::MouseEvent;
use sx_platform::media::{PcmStream, SystemAudio};
use sx_platform::process::{OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::extras::LeftOut;
use sx_recording_model::plan::PlanCapture;
use sx_recording_model::state_machine::RecorderState;
use sx_studio_model::{CaptureSourceKind, SessionManifest, SessionState, SourceName};

/// FFmpeg with a script: a capture prints its first frame and runs until `q`, everything else ends at once. Every output
/// file exists from the start.
#[derive(Clone, Default)]
struct Ffmpeg {
    fs: MemoryFileSystem,
    argvs: Arc<Mutex<Vec<Vec<String>>>>,
    /// The capture with this number (from 0) dies after its first frame.
    dies: Option<usize>,
}

struct Run {
    lines: VecDeque<OutputLine>,
    log: String,
    ended: bool,
    code: i32,
}

impl ProcessRunner for Ffmpeg {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        let args = request.args;
        let capture = args.iter().any(|a| a == "x11grab");
        let number = self.captures().len();
        self.argvs.lock().unwrap().push(args.clone());
        // Each `-y` stands before an output
        for output in args.windows(2).filter(|pair| pair[0] == "-y") {
            self.fs.seed(Path::new(&output[1]), b"media");
        }
        let line = |text: &str| OutputLine {
            stream: OutputStream::Stderr,
            text: text.to_owned(),
        };
        // The device started 600 ms before the clock of the test, which stands at 100.6 s
        let lines = [
            line("  Duration: N/A, start: 100.000000, bitrate: N/A"),
            line("frame=   15 fps=30 q=0.0 size=       1kB time=00:00:00.50 bitrate=   1kbits/s"),
        ];
        let dies = capture && self.dies == Some(number);
        Ok(Box::new(Run {
            // Only a capture talks
            lines: if capture { lines.into() } else { VecDeque::new() },
            // The segment is 2 s long; the camera file starts 40 ms late
            // A capture reports its length, a description its start
            log: if capture {
                "frame=60 time=00:00:02.00 bitrate=1kbits/s".into()
            } else {
                "  Duration: 00:00:04.00, start: 0.040000, bitrate: 1 kb/s".into()
            },
            ended: !capture || dies,
            code: i32::from(dies),
        }))
    }
}

impl Ffmpeg {
    fn captures(&self) -> Vec<String> {
        let argvs = self.argvs.lock().unwrap();
        argvs
            .iter()
            .map(|args| args.join(" "))
            .filter(|args| args.contains("x11grab"))
            .collect()
    }
}

impl Process for Run {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        self.ended |= bytes == b"q";
        Ok(())
    }
    fn next_line(&mut self, _timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        std::thread::sleep(Duration::from_millis(2));
        // The script first, then silence until the end
        match self.lines.pop_front() {
            Some(line) => Ok(Some(line)),
            None if self.ended => Ok(None),
            None => Err(PlatformError::TimedOut),
        }
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        Ok(ProcessOutput {
            code: Some(self.code),
            stdout: Vec::new(),
            stderr: self.log.clone().into_bytes(),
        })
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        self.ended = true;
        Ok(())
    }
}

struct Host;

impl RecorderHost for Host {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        Some(Rect::new(100.0, 100.0, 200.0, 100.0))
    }
    fn pick_source(&self) -> Option<PickedSource> {
        self.pick_region().map(|rect| PickedSource {
            name: SourceName::Window("Notes".to_owned()),
            window_id: Some("101".to_owned()),
            ..PickedSource::area(rect)
        })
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
    fn review_after_capture(&self, _file_name: &str) -> Option<String> {
        unreachable!("the Studio opens its editor instead")
    }
    fn run_file_job(&self, _path: &str) {
        unreachable!("the raw recording is not a finished file")
    }
}

/// System audio that never ends: 10 ms of it every 2 ms.
struct Tone;

impl SystemAudio for Tone {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        Ok(Box::new(Tone))
    }
}

impl PcmStream for Tone {
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize> {
        std::thread::sleep(Duration::from_millis(2));
        buf[..1920].fill(7);
        Ok(1920)
    }
    fn stop(&mut self) -> PlatformResult<()> {
        Ok(())
    }
}

/// The clock of the capture devices in ms since the start of the computer. It stands until a test moves it.
#[derive(Clone)]
struct Uptime(Arc<Mutex<f64>>);

impl sx_platform::time::Clock for Uptime {
    fn now_ms(&self) -> u64 {
        1_700_000_000_000
    }
    fn utc_offset_minutes(&self) -> i32 {
        0
    }
    fn uptime_ms(&self) -> Option<f64> {
        Some(*self.0.lock().unwrap())
    }
}

struct Rig {
    ffmpeg: Ffmpeg,
    fs: MemoryFileSystem,
    hooks: FakeInputHooks,
    clock: FakeClock,
    uptime: Uptime,
    recorder: Arc<Recorder>,
}

fn rig(dies: Option<usize>) -> Rig {
    let fs = MemoryFileSystem::new();
    let ffmpeg = Ffmpeg {
        fs: fs.clone(),
        dies,
        ..Ffmpeg::default()
    };
    Rig {
        // A second of the countdown takes 60 ms
        recorder: Recorder::with_timing(
            Arc::new(ffmpeg.clone()),
            Arc::new(fs.clone()),
            Arc::new(Host),
            Timing {
                countdown_step: Duration::from_millis(60),
                ..Timing::default()
            },
        ),
        ffmpeg,
        fs,
        hooks: FakeInputHooks::default(),
        clock: FakeClock::default(),
        uptime: Uptime(Arc::new(Mutex::new(100_600.0))),
    }
}

impl Rig {
    /// Starts a recording of a window with a microphone, a camera and system audio, and waits until it runs.
    fn start(&self) -> std::thread::JoinHandle<Outcome> {
        let running = self.start_after(0.0);
        self.until("recording", || self.recorder.state() == RecorderState::Recording);
        running
    }

    /// Starts the same recording after a countdown of `delay` seconds.
    fn start_after(&self, delay: f64) -> std::thread::JoinHandle<Outcome> {
        self.start_with(delay, Arc::new(Tone))
    }

    /// Starts it with another sound of the computer.
    fn start_with(&self, delay: f64, sound: Arc<dyn SystemAudio>) -> std::thread::JoinHandle<Outcome> {
        // One of everything
        let setup = StudioSetup {
            tracks: vec![StudioTrack {
                title: "mic".into(),
                input_args: vec!["-i".into(), "MIC".into()],
                gain: 1.0,
            }],
            camera: Some(vec!["-i".into(), "CAM".into()]),
            left_out: LeftOut::default(),
            system_audio: Some(sound),
            telemetry: TelemetryDeps {
                hooks: Arc::new(self.hooks.clone()),
                hotkeys: Arc::new(FakeGlobalHotkeys::new()),
                cursor: Arc::new(FakeCursorAndWallpaper::default()),
                windows: Arc::new(ScriptedWindowInspector::default()),
                fs: Arc::new(self.fs.clone()),
                clock: Arc::new(self.clock.clone()),
            },
            time: Arc::new(self.uptime.clone()),
        };
        let config = RecorderConfig {
            ffmpeg: Some("/fake/ffmpeg".into()),
            options: FfmpegOptions {
                video_source: "x11grab".into(),
                video_codec: "libx264".into(),
                ..FfmpegOptions::default()
            },
            capture: PlanCapture {
                screen_record_fps: 30,
                gif_fps: 15,
                two_pass_encoding: true,
                require_hardware_encoder: false,
                video_bitrate: 3000.0,
                start_delay_enabled: delay > 0.0,
                start_delay: delay,
                fixed_duration: false,
                duration: 0.0,
            },
            platform: Os::Linux,
            output_path: "/out/rec.mp4".into(),
            confirm_abort: false,
            after_capture_window: true,
            client_area: false,
            encoders: None,
        };
        let recorder = Arc::clone(&self.recorder);
        std::thread::spawn(move || recorder.start_studio(StartMethod::Region, &config, setup))
    }

    fn until(&self, what: &str, condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        // A wrong expectation fails instead of hanging
        while !condition() {
            assert!(Instant::now() < deadline, "{what}: never");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn click(&self) {
        self.hooks.inject(MouseEvent::Down(1, Point::new(150.0, 125.0)));
    }

    fn pass(&self, ms: u64) {
        self.clock.advance(Duration::from_millis(ms));
    }

    /// The names in the output folder.
    fn files(&self) -> Vec<String> {
        let list = self.fs.list(Path::new("/out")).unwrap_or_default();
        list.into_iter().map(|entry| entry.name).collect()
    }
}

/// IT-K04-6. Covers: [F-RL-REC-04][F-RL-REC-05][F-RL-REC-02]
#[test]
fn a_paused_recording_becomes_one_session() {
    let r = rig(None);
    let running = r.start();
    // The first frame is 600 ms old when FFmpeg says so; 400 ms later is recording time 1000
    r.pass(400);
    r.click();
    r.pass(100);
    r.recorder.pause();
    // The pause: nothing is recorded, however long it takes
    r.click();
    r.until("paused", || r.recorder.state() == RecorderState::Paused);
    r.pass(60_000);
    r.click();
    r.recorder.resume();
    r.until("second segment", || {
        r.recorder.state() == RecorderState::Recording && r.ffmpeg.captures().len() == 2
    });
    // The first segment is 2000 ms long by FFmpeg's count, and this picture is 600 ms old again
    r.pass(200);
    r.click();
    r.recorder.stop();
    assert_eq!(
        running.join().unwrap(),
        Outcome::Done {
            path: "/out/rec.mkv".into()
        }
    );

    // Only the session is left, no segment and no raw sound
    assert_eq!(
        r.files(),
        [
            "rec.mkv",
            "rec.mkv.cursor.json",
            "rec.session.json",
            "rec.webcam.mkv"
        ]
    );
    let samples =
        from_json(&String::from_utf8(r.fs.read(Path::new("/out/rec.mkv.cursor.json")).unwrap()).unwrap());
    let clicks: Vec<f64> = samples
        .unwrap()
        .iter()
        .filter(|sample| sample.interaction == Some(Interaction::Click))
        .map(|sample| sample.time_ms)
        .collect();
    assert_eq!(clicks, [1000.0, 2800.0]);
    let manifest = String::from_utf8(r.fs.read(Path::new("/out/rec.session.json")).unwrap()).unwrap();
    let expected = SessionManifest {
        video_file_name: "rec.mkv".into(),
        webcam_file_name: Some("rec.webcam.mkv".into()),
        time_offset_ms: 40,
        capture_source_kind: CaptureSourceKind::Window,
        ..SessionManifest::default()
    };
    assert_eq!(SessionManifest::from_json(&manifest), Some(expected));
    // Each segment got its own system audio
    let argvs = r.ffmpeg.argvs.lock().unwrap();
    let mixes = argvs
        .iter()
        .filter(|args| args.iter().any(|a| a.ends_with(".system.pcm")))
        .count();
    assert_eq!(mixes, 2);
}

/// Covers: [F-RL-REC-04]
#[test]
fn an_abort_leaves_nothing_behind() {
    let r = rig(None);
    let running = r.start();
    r.click();
    // Long enough for the telemetry to write its part file
    r.pass(1500);
    assert!(r.recorder.abort(true));
    assert_eq!(running.join().unwrap(), Outcome::Aborted);
    assert_eq!(r.files(), Vec::<String>::new());
}

/// A crash of FFmpeg in the second segment must not cost the first. Covers: [F-RL-REC-05]
#[test]
fn a_failure_keeps_what_was_recorded() {
    let r = rig(Some(1));
    let running = r.start();
    r.recorder.pause();
    r.until("paused", || r.recorder.state() == RecorderState::Paused);
    r.recorder.resume();
    assert!(matches!(running.join().unwrap(), Outcome::Failed { .. }));
    let files = r.files();
    // The picture and the camera of the first segment
    for file in ["rec.part0.mkv", "rec.part0.webcam.mkv"] {
        assert!(
            files.iter().any(|name| name == file),
            "{file} is not in {files:?}"
        );
    }
}

/// IT-U07-1: FFmpeg runs from the first second of the countdown; the session says how long, and the telemetry starts at zero
/// when the countdown ends. Covers: [F-RL-REC-11]
#[test]
fn ffmpeg_starts_under_the_countdown() {
    // FFmpeg runs while the countdown is shown
    let r = rig(None);
    let running = r.start_after(3.0);
    r.until("the countdown over FFmpeg", || {
        r.recorder.state() == RecorderState::Countdown && r.ffmpeg.captures().len() == 1
    });
    // The first frame was taken at 100.0 s; the countdown ends at 103.0 s
    *r.uptime.0.lock().unwrap() = 103_000.0;
    r.until("recording", || r.recorder.state() == RecorderState::Recording);
    r.pass(500);
    r.click();
    r.recorder.stop();
    assert!(matches!(running.join().unwrap(), Outcome::Done { .. }));
    assert_eq!(
        r.ffmpeg.captures().len(),
        1,
        "the countdown was recorded by another FFmpeg"
    );
    let manifest = r.fs.read(Path::new("/out/rec.session.json")).unwrap();
    let manifest = SessionManifest::from_json(&String::from_utf8(manifest).unwrap()).unwrap();
    assert!(
        (2_900..=3_100).contains(&manifest.start_offset_ms),
        "{manifest:?}"
    );
    let telemetry = r.fs.read(Path::new("/out/rec.mkv.cursor.json")).unwrap();
    let telemetry = from_json(&String::from_utf8(telemetry).unwrap()).unwrap();
    let click = telemetry
        .iter()
        .find(|sample| sample.interaction == Some(Interaction::Click))
        .unwrap();
    assert_eq!(click.time_ms, 500.0);
}

/// IT-U07-3: a cancelled countdown leaves nothing, although FFmpeg was recording. Covers: [F-RL-REC-11]
#[test]
fn a_cancelled_countdown_leaves_no_files() {
    let r = rig(None);
    let running = r.start_after(600.0);
    // The countdown has not ended yet
    r.until("the raw files", || !r.files().is_empty());
    assert_eq!(r.recorder.state(), RecorderState::Countdown);
    r.recorder.abort(true);
    assert_eq!(running.join().unwrap(), Outcome::Aborted);
    assert_eq!(r.files(), Vec::<String>::new());
}

/// Stop during the countdown starts the recording at once, as in the classic recorder; an FFmpeg that dies under the countdown
/// ends it. Covers: [F-RL-REC-11]
#[test]
fn the_countdown_can_be_skipped_and_ends_with_ffmpeg() {
    let r = rig(None);
    let running = r.start_after(600.0);
    r.until("the countdown", || r.recorder.state() == RecorderState::Countdown);
    r.until("FFmpeg", || r.ffmpeg.captures().len() == 1);
    r.recorder.stop();
    r.until("recording", || r.recorder.state() == RecorderState::Recording);
    r.recorder.stop();
    assert!(matches!(running.join().unwrap(), Outcome::Done { .. }));
    // The other one: FFmpeg ends with an error after its first frame
    let r = rig(Some(0));
    assert!(matches!(
        r.start_after(600.0).join().unwrap(),
        Outcome::Failed { .. }
    ));
}

/// E-U08-2 without the toast: a refused system audio is told once, also over a pause, and the recording goes on without it.
/// Covers: [F-RL-REC-12]
#[test]
fn a_refused_system_audio_is_told_once() {
    let r = rig(None);
    let told = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&told);
    r.recorder.subscribe(Arc::new(move |note| {
        // The other notes are of no interest here
        if let Note::LeftOut(missing) = note {
            sink.lock().unwrap().push(missing);
        }
    }));
    // These devices refuse the sound
    let running = r.start_with(0.0, Arc::new(FakeMediaDevices::default()));
    r.until("recording", || r.recorder.state() == RecorderState::Recording);
    r.recorder.pause();
    r.until("paused", || r.recorder.state() == RecorderState::Paused);
    r.recorder.resume();
    r.until("second segment", || {
        r.recorder.state() == RecorderState::Recording && r.ffmpeg.captures().len() == 2
    });
    r.recorder.stop();
    assert!(matches!(running.join().unwrap(), Outcome::Done { .. }));
    let expected = LeftOut {
        system_audio: true,
        ..LeftOut::default()
    };
    assert_eq!(*told.lock().unwrap(), [expected]);
}

/// IT-U10-2: what a killed app leaves (two segments, the raw sound of one, the camera of the other, the telemetry up to its last
/// flush, a session that says "recording") becomes an ordinary session. Covers: [F-RL-REC-13]
#[test]
fn a_killed_recording_is_finished_later() {
    let r = rig(None);
    let sample = Sample::new(250.0, 0.5, 0.5, Interaction::Click);
    let session = SessionManifest {
        video_file_name: "rec.mkv".into(),
        webcam_file_name: Some("rec.webcam.mkv".into()),
        start_offset_ms: 3_000,
        state: SessionState::Recording,
        ..SessionManifest::default()
    };
    // What a killed app leaves behind
    for (name, bytes) in [
        ("rec.part0.mkv", "media".to_owned()),
        ("rec.part0.system.pcm", "sound".to_owned()),
        ("rec.part1.mkv", "media".to_owned()),
        ("rec.part1.webcam.mkv", "media".to_owned()),
        (
            "rec.mkv.cursor.json.part",
            to_lines(std::slice::from_ref(&sample)) + "{\"timeMs\": 9",
        ),
        ("rec.session.json", session.to_json()),
    ] {
        r.fs.seed(&Path::new("/out").join(name), bytes.as_bytes());
    }
    r.recorder
        .recover("/fake/ffmpeg", "/out/rec.session.json")
        .unwrap();
    assert_eq!(
        r.files(),
        [
            "rec.mkv",
            "rec.mkv.cursor.json",
            "rec.session.json",
            "rec.webcam.mkv"
        ]
    );
    let read = |name: &str| String::from_utf8(r.fs.read(&Path::new("/out").join(name)).unwrap()).unwrap();
    assert_eq!(from_json(&read("rec.mkv.cursor.json")).unwrap(), [sample]);
    let expected = SessionManifest {
        // The camera file starts 40 ms late
        time_offset_ms: 40,
        state: SessionState::Done,
        ..session
    };
    assert_eq!(
        SessionManifest::from_json(&read("rec.session.json")),
        Some(expected)
    );
}

/// The session is on the disk from the first frame, says that it is not finished, and goes with an abort.
/// Covers: [F-RL-REC-13]
#[test]
fn the_session_is_written_with_the_first_frame() {
    let r = rig(None);
    let running = r.start();
    // Long before the end
    let bytes = r.fs.read(Path::new("/out/rec.session.json")).unwrap();
    let session = SessionManifest::from_json(&String::from_utf8(bytes).unwrap()).unwrap();
    assert_eq!(session.state, SessionState::Recording);
    assert_eq!(session.webcam_file_name.as_deref(), Some("rec.webcam.mkv"));
    r.recorder.abort(true);
    assert_eq!(running.join().unwrap(), Outcome::Aborted);
    assert_eq!(r.files(), Vec::<String>::new());
}
