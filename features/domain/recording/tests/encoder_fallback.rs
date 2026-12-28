//! D2 (gap G12): a hardware encoder that cannot run is replaced by software, once, and the recording goes on.
//! Ported from: `$TS packages/core/test/recording/recording-service.test.ts` ("a substituted hardware encoder that cannot
//! run is replaced by the configured codec and the recording goes on" [F-REC-04][FS-11-05]; "the failure names FFmpeg's last
//! messages" [FS-11-05]) and `packages/core/test/recording/plan.test.ts` (the hardware choice per OS [F-REC-20][FS-11-12]).
//!
//! What `$TS` does (`recording-service.ts`, the retry after a segment ends; `plan.ts`, the substitution):
//! - `ScreenRecordRequireHardwareEncoder` ON replaces a configured `libx264` by the first hardware H.264 encoder this FFmpeg
//!   lists for the OS. That replacement is the only case that is retried.
//! - The first segment is run again once, with the configured codec, when FFmpeg ended without its file or with a non-zero
//!   code that nobody asked for. The start delay is not counted down again, and nothing is reported as failed.
//! - Every other failure is a failure: a codec the user chose, a software codec, a second failure, a later segment, and a
//!   first frame that never came (`FFmpeg did not start capturing in time.`).
//!
//! FFmpeg is the existing `FakeProcessRunner` (a behaviour table, no process); `Gated` only keeps a chosen process alive
//! until it reads `q` or is killed, which the table cannot say.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::os::Os;
use sx_feature_recording::recorder::{
    Note, Outcome, Recorder, RecorderConfig, RecorderHost, StartMethod, Timing,
};
use sx_ffmpeg::FfmpegOptions;
use sx_geometry::{Physical, Rect};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeProcessRunner, MemoryFileSystem, ProcessRule};
use sx_platform::fs::FileSystem;
use sx_platform::process::{OutputLine, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::plan::{PlanCapture, RecordingOutput};
use sx_recording_model::state_machine::RecorderState;

/// The final file and the first segment of the recording (`segmentPath("/out/rec.mp4", 0)` in `$TS`).
const OUT: &str = "/out/rec.mp4";
const PART0: &str = "/out/rec.part0.mp4";
const PART1: &str = "/out/rec.part1.mp4";

/// FFmpeg's progress line: the first one means it is capturing.
const FRAME: &str = "frame=    1 fps=0.0 q=0.0 size=       0kB time=00:00:00.00 bitrate=N/A speed=N/A\n";

/// What FFmpeg prints before it exits with 234 (the `$TS` case "the failure names FFmpeg's last messages").
const LAST_WORDS: &str = "Option vf cannot be applied to input url pipe:0\nError parsing options for input file pipe:0.\nError opening input files: Invalid argument\n";

/// The failure text `$TS` builds from them: the exit code, then the last three messages without the progress line.
const LAST_WORDS_MESSAGE: &str = "FFmpeg stopped with exit code 234:\nOption vf cannot be applied to input url pipe:0\nError parsing options for input file pipe:0.\nError opening input files: Invalid argument";

/// A process that cannot run: it prints `stderr`, exits with `code` and leaves `file` behind when given.
fn dies(arg: Option<&str>, code: i32, stderr: &str, file: Option<&[u8]>) -> ProcessRule {
    ProcessRule {
        program: Some("ffmpeg".to_owned()),
        arg: arg.map(str::to_owned),
        output: ProcessOutput {
            code: Some(code),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        },
        writes_last_arg: file.map(<[u8]>::to_vec),
    }
}

/// A recording that works: it prints the first frame, exits 0 and leaves the bytes `video` in its output file.
fn records(arg: Option<&str>) -> ProcessRule {
    ProcessRule {
        program: Some("ffmpeg".to_owned()),
        arg: arg.map(str::to_owned),
        output: ProcessOutput {
            code: Some(0),
            stdout: Vec::new(),
            stderr: FRAME.as_bytes().to_vec(),
        },
        writes_last_arg: Some(b"video".to_vec()),
    }
}

/// Keeps the processes whose arguments contain one of the `hold` words running until they read `q` or are killed.
struct Gated {
    inner: FakeProcessRunner,
    hold: Vec<String>,
}

impl ProcessRunner for Gated {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        // Only the runs that name a held word (an encoder, an output file) are held; everything else ends as scripted
        let held = self.hold.iter().any(|word| request.args.contains(word));
        let process = self.inner.spawn(request)?;
        // A held run keeps going after its scripted output; the others end with it
        if held {
            return Ok(Box::new(Gate {
                inner: process,
                quit: false,
            }));
        }
        Ok(process)
    }
}

/// A scripted process that does not end before `q` (or a kill), like a recording that runs.
struct Gate {
    inner: Box<dyn Process>,
    quit: bool,
}

impl Process for Gate {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        // `q` is how FFmpeg is asked to finish its file
        if bytes == b"q" {
            self.quit = true;
        }
        self.inner.write_stdin(bytes)
    }
    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        // The scripted lines come out first; after them the process only waits to be told to end
        match self.inner.next_line(timeout)? {
            Some(line) => Ok(Some(line)),
            None if self.quit => Ok(None),
            None => {
                std::thread::sleep(timeout.min(Duration::from_millis(5)));
                Err(PlatformError::TimedOut)
            }
        }
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        self.inner.wait()
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        // A kill ends the process too
        self.quit = true;
        self.inner.kill_tree()
    }
}

/// The app around the recorder: the region it answers and the files it was handed.
#[derive(Default)]
struct Host {
    files: Mutex<Vec<String>>,
}

impl RecorderHost for Host {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        Some(Rect::new(100.0, 100.0, 101.0, 51.0))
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
        false
    }
    fn review_after_capture(&self, file_name: &str) -> Option<String> {
        Some(file_name.to_owned())
    }
    fn run_file_job(&self, path: &str) {
        self.files.lock().unwrap().push(path.to_owned());
    }
}

/// One recorder over the scripted FFmpeg and an in-memory file system, and what it announced.
struct Rig {
    recorder: Arc<Recorder>,
    fs: MemoryFileSystem,
    runner: FakeProcessRunner,
    host: Arc<Host>,
    notes: Arc<Mutex<Vec<String>>>,
}

impl Rig {
    /// The arguments of every FFmpeg start, oldest first.
    fn argvs(&self) -> Vec<Vec<String>> {
        self.runner.spawned().into_iter().map(|r| r.args).collect()
    }
    /// What the recorder announced: states by name (`failed`, `done`), the countdown as `countdown:N`.
    fn heard(&self) -> Vec<String> {
        self.notes.lock().unwrap().clone()
    }
}

/// A recorder whose FFmpeg answers from `rules` (the first matching one) and keeps the runs naming a `hold` word running.
fn rig(rules: Vec<ProcessRule>, hold: &[&str], timing: Timing) -> Rig {
    let fs = MemoryFileSystem::new();
    let fake = FakeProcessRunner::with_fs(fs.clone());
    // The behaviour table, in order
    for rule in rules {
        fake.rule(rule);
    }
    let runner = Arc::new(Gated {
        inner: fake.clone(),
        hold: hold.iter().map(|p| (*p).to_owned()).collect(),
    });
    let host = Arc::new(Host::default());
    let recorder = Recorder::with_timing(runner, Arc::new(fs.clone()), host.clone(), timing);
    // Every announcement as text
    let notes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&notes);
    recorder.subscribe(Arc::new(move |note| {
        // A state keeps its lower-case name, the countdown its second, the second pass only that it runs
        let text = match note {
            Note::State(state) => format!("{state:?}").to_lowercase(),
            Note::Countdown(left) => format!("countdown:{left}"),
            Note::Encoding(_) => "encoding%".to_owned(),
            Note::LeftOut(_) => "left-out".to_owned(),
        };
        sink.lock().unwrap().push(text);
    }));
    Rig {
        recorder,
        fs,
        runner: fake,
        host,
        notes,
    }
}

/// The default waits: no start delay, a first frame is awaited 15 s.
fn timing() -> Timing {
    Timing::default()
}

/// The settings of one recording: x264 unless `codec` says otherwise, hardware required or not, the encoders FFmpeg lists.
fn config(platform: Os, codec: &str, require_hardware: bool, encoders: Option<&[&str]>) -> RecorderConfig {
    // The screen source of each OS
    let video_source = match platform {
        Os::Windows => "gdigrab",
        Os::Macos => "avfoundation",
        Os::Linux => "screen-capture-recorder",
    };
    RecorderConfig {
        ffmpeg: Some("/fake/ffmpeg".to_owned()),
        options: FfmpegOptions {
            video_source: video_source.to_owned(),
            audio_source: String::new(),
            video_codec: codec.to_owned(),
            ..FfmpegOptions::default()
        },
        capture: PlanCapture {
            screen_record_fps: 30,
            gif_fps: 15,
            two_pass_encoding: false,
            require_hardware_encoder: require_hardware,
            video_bitrate: 3000.0,
            start_delay_enabled: false,
            start_delay: 0.0,
            fixed_duration: false,
            duration: 0.0,
        },
        platform,
        output_path: OUT.to_owned(),
        confirm_abort: false,
        sound: sx_feature_recording::recorder::Sound::default(),
        after_capture_window: false,
        client_area: false,
        encoders: encoders.map(|list| list.iter().map(|e| (*e).to_owned()).collect()),
    }
}

/// The video encoder an FFmpeg command line names (`-c:v <codec>`).
fn codec_of(args: &[String]) -> Option<&str> {
    args.iter()
        .position(|a| a == "-c:v")
        .and_then(|at| args.get(at + 1))
        .map(String::as_str)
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

/// The checks every recording that was saved by the software retry shares.
fn assert_saved_by_the_retry(t: &Rig, outcome: &Outcome, hardware: &str, label: &str) {
    // The recording went on and finished: the file is the retry's, the first segment's name is gone
    assert_eq!(*outcome, Outcome::Done { path: OUT.to_owned() }, "{label}");
    assert_eq!(t.fs.read(OUT.as_ref()).unwrap(), b"video", "{label}");
    assert!(!t.fs.exists(PART0.as_ref()), "{label}");
    assert_eq!(t.host.files.lock().unwrap().clone(), [OUT], "{label}");
    // Exactly one retry: the hardware encoder first, then x264, into the same segment file
    let runs = t.argvs();
    assert_eq!(runs.len(), 2, "{label}: {runs:?}");
    assert_eq!(codec_of(&runs[0]), Some(hardware), "{label}: {:?}", runs[0]);
    assert_eq!(codec_of(&runs[1]), Some("libx264"), "{label}: {:?}", runs[1]);
    assert_eq!(runs[0].last().map(String::as_str), Some(PART0), "{label}");
    assert_eq!(runs[1].last().map(String::as_str), Some(PART0), "{label}");
    // Nothing is reported as failed
    assert!(
        !t.heard().contains(&"failed".to_owned()),
        "{label}: {:?}",
        t.heard()
    );
    assert_eq!(t.heard().last().map(String::as_str), Some("done"), "{label}");
    assert_eq!(t.recorder.state(), RecorderState::Done, "{label}");
}

/// Covers: [F-REC-04][FS-11-05] a substituted hardware encoder that cannot run is replaced by the configured codec once,
/// and the recording goes on without a failure.
#[test]
fn hardware_encoder_that_cannot_start_is_retried_once_with_x264() {
    // Scenario: hardware encoding is required and FFmpeg lists h264_nvenc, but the machine cannot open it (exit code 1)
    let t = rig(
        vec![
            dies(
                Some("h264_nvenc"),
                1,
                "OpenEncodeSessionEx failed: unsupported device (2)\n",
                None,
            ),
            records(None),
        ],
        &[],
        timing(),
    );
    let outcome = t.recorder.start(
        StartMethod::Region,
        RecordingOutput::Video,
        &config(Os::Linux, "libx264", true, Some(&["h264_nvenc"])),
    );
    // Expectations: the first run asked for NVENC, the second for the configured x264, nothing failed, the file is delivered once
    assert_saved_by_the_retry(&t, &outcome, "h264_nvenc", "nvenc on linux");
}

/// Covers: [F-REC-04][F-REC-20][FS-11-12] whichever hardware encoder the OS's list picked, its failure falls back to x264.
#[test]
fn hardware_encoder_of_every_os_falls_back_to_x264() {
    // Scenario: (OS, what FFmpeg lists, the encoder the plan picks first): Windows with AMF only, macOS VideoToolbox, Linux QSV
    let cases: [(Os, &[&str], &str); 4] = [
        (Os::Windows, &["h264_amf"], "h264_amf"),
        (Os::Windows, &["h264_qsv", "h264_amf", "h264_nvenc"], "h264_nvenc"),
        (Os::Macos, &["h264_videotoolbox"], "h264_videotoolbox"),
        (Os::Linux, &["h264_qsv"], "h264_qsv"),
    ];
    // One recording per OS, the picked encoder always dies
    for (platform, listed, picked) in cases {
        let label = format!("{platform:?} {listed:?}");
        let t = rig(
            vec![dies(Some(picked), 1, "Unknown encoder\n", None), records(None)],
            &[],
            timing(),
        );
        let outcome = t.recorder.start(
            StartMethod::Region,
            RecordingOutput::Video,
            &config(platform, "libx264", true, Some(listed)),
        );
        // The picked encoder ran first, x264 second
        assert_saved_by_the_retry(&t, &outcome, picked, &label);
    }
}

/// Covers: [FS-11-05] the hardware run counts as failed when it ends without its file or with an exit code nobody asked for,
/// whatever it printed or left behind first.
#[test]
fn hardware_encoder_run_that_ends_badly_is_retried_whatever_it_left_behind() {
    // Scenario: the four ways a run ends that `$TS` calls failed: no file and code 1; Windows' 4294967256 (-40 as a signed
    // code); a first frame, then an error and a half-written file; code 0 but no file at all
    let partial: &[u8] = b"partial";
    let cases = [
        (
            "code 1, no file",
            dies(Some("h264_nvenc"), 1, "Unknown encoder 'h264_nvenc'\n", None),
        ),
        (
            "code -40, no file",
            dies(
                Some("h264_nvenc"),
                -40,
                "OpenEncodeSessionEx failed: out of memory (10)\n",
                None,
            ),
        ),
        (
            "first frame, then an error, half a file",
            dies(
                Some("h264_nvenc"),
                1,
                &format!("{FRAME}Error while encoding stream 0:0\n"),
                Some(partial),
            ),
        ),
        ("code 0 but no file", dies(Some("h264_nvenc"), 0, "", None)),
    ];
    // Each way of failing gets its own recording
    for (label, hardware_run) in cases {
        let t = rig(vec![hardware_run, records(None)], &[], timing());
        let outcome = t.recorder.start(
            StartMethod::Region,
            RecordingOutput::Video,
            &config(Os::Linux, "libx264", true, Some(&["h264_nvenc"])),
        );
        // Retried once with x264; the half-written file never reaches the result
        assert_saved_by_the_retry(&t, &outcome, "h264_nvenc", label);
    }
}

/// One recording the plan does not substitute a hardware encoder for.
struct NoSubstitution {
    label: &'static str,
    platform: Os,
    require_hardware: bool,
    listed: Option<&'static [&'static str]>,
    configured: &'static str,
    two_pass: bool,
}

/// Covers: [FS-11-05][F-REC-20] only a hardware encoder the plan substituted is retried; a failure of x264, of any codec the
/// user chose, or of a recording the plan did not substitute (setting off, nothing listed, unknown list, two-pass) is final.
#[test]
fn failure_without_a_substituted_hardware_encoder_is_not_retried() {
    // Scenario: each row runs the configured codec as it is (the plan keeps it), and that run fails
    let row = |label, platform, require_hardware, listed, configured, two_pass| NoSubstitution {
        label,
        platform,
        require_hardware,
        listed,
        configured,
        two_pass,
    };
    let nvenc: Option<&'static [&'static str]> = Some(&["h264_nvenc"]);
    let cases = [
        row("setting off, x264", Os::Linux, false, nvenc, "libx264", false),
        row(
            "required, FFmpeg lists nothing",
            Os::Windows,
            true,
            Some(&[]),
            "libx264",
            false,
        ),
        row(
            "required, encoder list unknown",
            Os::Linux,
            true,
            None,
            "libx264",
            false,
        ),
        row(
            "required, only an encoder of another OS",
            Os::Linux,
            true,
            Some(&["h264_amf"]),
            "libx264",
            false,
        ),
        row(
            "required, two-pass keeps x264",
            Os::Windows,
            true,
            nvenc,
            "libx264",
            true,
        ),
        row(
            "required, user chose x265",
            Os::Linux,
            true,
            nvenc,
            "libx265",
            false,
        ),
        row(
            "required, user chose h264_nvenc",
            Os::Linux,
            true,
            nvenc,
            "h264_nvenc",
            false,
        ),
        row(
            "required, user chose hevc_nvenc",
            Os::Windows,
            true,
            Some(&["hevc_nvenc"]),
            "hevc_nvenc",
            false,
        ),
    ];
    // Each recording has one FFmpeg run, and it fails
    for case in cases {
        let label = case.label;
        let t = rig(
            vec![dies(None, 234, &format!("{FRAME}{LAST_WORDS}"), None)],
            &[],
            timing(),
        );
        let mut cfg = config(case.platform, case.configured, case.require_hardware, case.listed);
        cfg.capture.two_pass_encoding = case.two_pass;
        let outcome = t
            .recorder
            .start(StartMethod::Region, RecordingOutput::Video, &cfg);
        // Failed with FFmpeg's code and its last three messages, not retried
        assert_eq!(
            outcome,
            Outcome::Failed {
                message: LAST_WORDS_MESSAGE.to_owned()
            },
            "{label}"
        );
        let runs = t.argvs();
        assert_eq!(runs.len(), 1, "{label}: {runs:?}");
        assert_eq!(
            codec_of(&runs[0]),
            Some(case.configured),
            "{label}: {:?}",
            runs[0]
        );
        // The state is Failed and no file is left
        assert_eq!(t.recorder.state(), RecorderState::Failed, "{label}");
        assert_eq!(t.heard().last().map(String::as_str), Some("failed"), "{label}");
        assert!(
            !t.fs.exists(PART0.as_ref()) && !t.fs.exists(OUT.as_ref()),
            "{label}"
        );
        assert!(t.host.files.lock().unwrap().is_empty(), "{label}");
    }
}

/// Covers: [F-REC-04][FS-11-05] when the software retry fails too the recording fails with the retry's exit code and
/// messages, after exactly two runs.
#[test]
fn retry_that_fails_too_fails_the_recording_with_the_retrys_messages() {
    // Scenario: NVENC cannot open (code 1), then x264 is refused the options (code 234)
    let t = rig(
        vec![
            dies(Some("h264_nvenc"), 1, "Unknown encoder 'h264_nvenc'\n", None),
            dies(Some("libx264"), 234, &format!("{FRAME}{LAST_WORDS}"), None),
        ],
        &[],
        timing(),
    );
    let outcome = t.recorder.start(
        StartMethod::Region,
        RecordingOutput::Video,
        &config(Os::Linux, "libx264", true, Some(&["h264_nvenc"])),
    );
    // Expectation: the message is the second run's, not the first one's, and no third run follows
    assert_eq!(
        outcome,
        Outcome::Failed {
            message: LAST_WORDS_MESSAGE.to_owned()
        }
    );
    let runs = t.argvs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(codec_of(&runs[0]), Some("h264_nvenc"));
    assert_eq!(codec_of(&runs[1]), Some("libx264"));
    // The recording is failed (once), nothing was delivered and no part is left
    assert_eq!(t.recorder.state(), RecorderState::Failed);
    let failed = t.heard().iter().filter(|n| *n == "failed").count();
    assert_eq!(failed, 1, "{:?}", t.heard());
    assert!(!t.fs.exists(PART0.as_ref()) && !t.fs.exists(OUT.as_ref()));
    assert!(t.host.files.lock().unwrap().is_empty());
}

/// Covers: [FS-11-05] a hardware run that prints no first frame in time is a failure, not a retry (`FFmpeg did not start
/// capturing in time.`); FFmpeg is killed once.
#[test]
fn hardware_encoder_without_a_first_frame_is_a_failure_not_a_retry() {
    // Scenario: NVENC starts but prints nothing and does not end; the first-frame deadline is 150 ms
    let t = rig(
        vec![dies(Some("h264_nvenc"), 0, "", Some(b"half")), records(None)],
        &["h264_nvenc"],
        Timing {
            countdown_step: Duration::from_millis(20),
            first_frame: Duration::from_millis(150),
        },
    );
    let outcome = t.recorder.start(
        StartMethod::Region,
        RecordingOutput::Video,
        &config(Os::Linux, "libx264", true, Some(&["h264_nvenc"])),
    );
    // Expectation: the deadline's message, one run only (the hardware one), killed, nothing left
    assert_eq!(
        outcome,
        Outcome::Failed {
            message: "FFmpeg did not start capturing in time.".to_owned()
        }
    );
    let runs = t.argvs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(codec_of(&runs[0]), Some("h264_nvenc"));
    assert_eq!(t.runner.killed(), [0]);
    assert_eq!(t.recorder.state(), RecorderState::Failed);
    assert!(!t.fs.exists(PART0.as_ref()) && !t.fs.exists(OUT.as_ref()));
}

/// Covers: [F-REC-06][F-REC-04] the retry does not count the start delay down a second time.
#[test]
fn retry_does_not_repeat_the_start_delay() {
    // Scenario: a 2 s start delay (20 ms steps), NVENC dies once the countdown is over
    let t = rig(
        vec![
            dies(Some("h264_nvenc"), 1, "Unknown encoder 'h264_nvenc'\n", None),
            records(None),
        ],
        &[],
        Timing {
            countdown_step: Duration::from_millis(20),
            first_frame: Duration::from_secs(5),
        },
    );
    let mut cfg = config(Os::Linux, "libx264", true, Some(&["h264_nvenc"]));
    cfg.capture.start_delay_enabled = true;
    cfg.capture.start_delay = 2.0;
    let outcome = t
        .recorder
        .start(StartMethod::Region, RecordingOutput::Video, &cfg);
    // Expectation: saved by the retry, and the countdown ran once: two announced seconds, one countdown state
    assert_saved_by_the_retry(&t, &outcome, "h264_nvenc", "start delay");
    let heard = t.heard();
    let seconds: Vec<&String> = heard.iter().filter(|n| n.starts_with("countdown:")).collect();
    assert_eq!(seconds, ["countdown:2", "countdown:1"], "{heard:?}");
    assert_eq!(heard.iter().filter(|n| *n == "countdown").count(), 1, "{heard:?}");
}

/// Covers: [F-REC-04][FS-11-05][F-REC-08] only the first segment is redone: a hardware encoder that works for the first
/// segment and dies for the one after a pause is a failure.
#[test]
fn hardware_encoder_failing_in_a_later_segment_is_not_retried() {
    // Scenario: NVENC records segment 0 until the pause; after the resume it cannot open (exit code 1)
    let t = rig(
        vec![
            dies(Some(PART1), 1, "Unknown encoder 'h264_nvenc'\n", None),
            records(None),
        ],
        &[PART0],
        timing(),
    );
    let recorder = Arc::clone(&t.recorder);
    let cfg = config(Os::Linux, "libx264", true, Some(&["h264_nvenc"]));
    let done = std::thread::spawn(move || recorder.start(StartMethod::Region, RecordingOutput::Video, &cfg));
    // Record, pause (the first segment ends and is kept), resume (the second segment starts and dies)
    until(|| t.recorder.state() == RecorderState::Recording);
    t.recorder.pause();
    until(|| t.recorder.state() == RecorderState::Paused);
    t.recorder.resume();
    // Expectation: failed with FFmpeg's code and messages after exactly two runs, both with the hardware encoder
    assert_eq!(
        done.join().unwrap(),
        Outcome::Failed {
            message: "FFmpeg stopped with exit code 1:\nUnknown encoder 'h264_nvenc'".to_owned()
        }
    );
    let runs = t.argvs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(codec_of(&runs[0]), Some("h264_nvenc"));
    assert_eq!(codec_of(&runs[1]), Some("h264_nvenc"));
    assert_eq!(runs[1].last().map(String::as_str), Some(PART1));
    // The recorded part is thrown away with the failed recording
    assert_eq!(t.recorder.state(), RecorderState::Failed);
    assert!(!t.fs.exists(PART0.as_ref()) && !t.fs.exists(OUT.as_ref()));
    assert!(t.host.files.lock().unwrap().is_empty());
}
