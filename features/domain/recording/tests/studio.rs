//! A Studio recording over a scripted FFmpeg (plan v8 K-04): segments, telemetry, camera, system audio and the manifest.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::unreachable)]

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::os::Os;
use sx_cursor_telemetry::{Interaction, from_json};
use sx_feature_recording::recorder::{Outcome, Recorder, RecorderConfig, RecorderHost, StartMethod};
use sx_feature_recording::studio::StudioSetup;
use sx_feature_recording::telemetry::TelemetryDeps;
use sx_ffmpeg::FfmpegOptions;
use sx_ffmpeg::studio::StudioTrack;
use sx_geometry::{Physical, Point, Rect};
use sx_kernel::scheduler::FakeClock;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeCursorAndWallpaper, FakeInputHooks, MemoryFileSystem, ScriptedWindowInspector};
use sx_platform::fs::FileSystem;
use sx_platform::input::MouseEvent;
use sx_platform::media::{PcmStream, SystemAudio};
use sx_platform::process::{OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::plan::PlanCapture;
use sx_recording_model::state_machine::RecorderState;
use sx_studio_model::{CaptureSourceKind, SessionManifest};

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

/// The clock of the capture devices, standing at 100.6 s since the start of the computer.
struct Uptime;

impl sx_platform::time::Clock for Uptime {
    fn now_ms(&self) -> u64 {
        1_700_000_000_000
    }
    fn utc_offset_minutes(&self) -> i32 {
        0
    }
    fn uptime_ms(&self) -> Option<f64> {
        Some(100_600.0)
    }
}

struct Rig {
    ffmpeg: Ffmpeg,
    fs: MemoryFileSystem,
    hooks: FakeInputHooks,
    clock: FakeClock,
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
        recorder: Recorder::new(Arc::new(ffmpeg.clone()), Arc::new(fs.clone()), Arc::new(Host)),
        ffmpeg,
        fs,
        hooks: FakeInputHooks::default(),
        clock: FakeClock::default(),
    }
}

impl Rig {
    /// Starts a recording of a window with a microphone, a camera and system audio, and waits until it runs.
    fn start(&self) -> std::thread::JoinHandle<Outcome> {
        // One of everything
        let setup = StudioSetup {
            tracks: vec![StudioTrack {
                title: "mic".into(),
                input_args: vec!["-i".into(), "MIC".into()],
                gain: 1.0,
            }],
            camera: Some(vec!["-i".into(), "CAM".into()]),
            system_audio: Some(Arc::new(Tone)),
            source_kind: CaptureSourceKind::Window,
            telemetry: TelemetryDeps {
                hooks: Arc::new(self.hooks.clone()),
                cursor: Arc::new(FakeCursorAndWallpaper::default()),
                windows: Arc::new(ScriptedWindowInspector::default()),
                fs: Arc::new(self.fs.clone()),
                clock: Arc::new(self.clock.clone()),
            },
            time: Arc::new(Uptime),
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
                start_delay_enabled: false,
                start_delay: 0.0,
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
        let running = std::thread::spawn(move || recorder.start_studio(StartMethod::Region, &config, setup));
        self.until("recording", || self.recorder.state() == RecorderState::Recording);
        running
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
