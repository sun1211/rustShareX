//! D5: the native macOS `Platform` captures system audio (ScreenCaptureKit, macOS 13+).
//!
//! Spec (cited per test): the `SystemAudio` and `PcmStream` traits in `crates/platform/src/media.rs` (raw PCM, "signed
//! 16-bit little-endian stereo, 48 kHz"; `Ok(0)` is the end; "stopping twice is fine"; `Permission` or `Unsupported`
//! lets the recording go on without it), the contract `contract::system_audio` (crates/platform/src/contract/media.rs:49:
//! "stopping twice is fine and a stopped stream stays at its end") and the `$TS` source (`git show
//! 6f1119d1:packages/node/src/system-audio-source.ts`, `git show
//! 6f1119d1:apps/desktop/native/macos/sharex-audio.swift`: 48 kHz, 2 channels, s16le; Screen Recording missing is the
//! permission failure; `firstAudioTimeoutMs` default 5 s; stop must end the stream).
//!
//! The Screen Recording grant of this process is read with the never-prompting `PermissionInspector::status`. When it
//! is not `Granted` the tests assert `Permission` instead of capturing and print `NOT VERIFIED`; then
//! `SystemAudio::start` must refuse WITHOUT asking ScreenCaptureKit, because that call is what opens the system prompt.
//! Silence is valid PCM: no sound has to play, and the tests never look at sample values.
//!
//! Needs a macOS desktop session. Run: `cargo test -p sx-platform --features native-tests --test
//! native_macos_system_audio`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeMediaDevices, FakePermissions};
use sx_platform::media::{PcmStream, SystemAudio};
use sx_platform::native::platform::{NativeConfig, platform};
use sx_platform::permissions::{PermissionInspector, PermissionKind, PermissionStatus};

/// One frame is two channels of 16 bits: 4 bytes.
const BYTES_PER_FRAME: usize = 4;
/// 48 kHz x 4 bytes: what a second of the agreed format weighs (the `$TS` FFmpeg test: "192000 bytes per second").
const BYTES_PER_SECOND: f64 = 192_000.0;
/// How long the first audio may take: the `$TS` default `firstAudioTimeoutMs` is 5 s; twice that leaves room for the
/// first use of ScreenCaptureKit on a cold machine.
const FIRST_AUDIO_WAIT: Duration = Duration::from_secs(10);
/// How long audio is measured after the first chunk.
const MEASURE: Duration = Duration::from_secs(2);
/// The longest a stopped stream may keep delivering, and the longest one `stop` may take (the `$TS` helper is killed
/// 3 s after SIGINT).
const STOP_WAIT: Duration = Duration::from_secs(5);
/// The size of one read.
const READ_SIZE: usize = 4096;
/// The rate may be this far from 192 000 bytes per second (timing jitter of a loaded machine).
const RATE_TOLERANCE: f64 = 0.10;

/// The bundle is built once: only one global hotkey manager can exist in a process.
static PLATFORM: OnceLock<Platform> = OnceLock::new();
/// ScreenCaptureKit is one resource of the process, so the native tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// The bundle of the native macOS platform.
fn bundle() -> &'static Platform {
    // The immutable bundle is cached (one hotkey manager per process, so it cannot be rebuilt per test)
    PLATFORM.get_or_init(|| {
        platform(&NativeConfig {
            user_name: "tester".to_owned(),
            secure_service: "ShareX-native-system-audio-test".to_owned(),
            instance_id: "native-system-audio-test".to_owned(),
            history_db: None,
            guard: None,
        })
        .expect("the macOS platform builds")
    })
}

/// Waits for the turn; a panicking test poisons the lock, which guards nothing but the order.
fn exclusive() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a call of the stream thread is asked to do.
enum Request {
    /// One `PcmStream::read` into a fresh buffer.
    Read,
    /// `PcmStream::stop`.
    Stop,
}

/// What the stream thread answered.
enum Reply {
    /// The bytes one read returned (empty: the source ended), or its error.
    Read(PlatformResult<Vec<u8>>),
    /// The result of one stop.
    Stop(PlatformResult<()>),
}

/// A started stream moved to a thread of its own so that every call has a deadline: a blocked `read` cannot be
/// interrupted from outside, so the test fails with a message instead of hanging (the thread ends with the process).
struct Remote {
    requests: Sender<Request>,
    replies: Receiver<Reply>,
}

impl Remote {
    /// Starts capturing; a refusal here fails the test (the callers hold the Screen Recording grant).
    fn start(audio: &dyn SystemAudio) -> Self {
        let mut stream = audio
            .start()
            .expect("system audio starts when Screen Recording is granted");
        let (requests, inbox) = mpsc::channel::<Request>();
        let (outbox, replies) = mpsc::channel::<Reply>();
        std::thread::spawn(move || {
            // Serve one request at a time until the test drops its end
            for request in inbox {
                // One reply per request: a read hands back only the bytes it filled, a stop its result
                let reply = match request {
                    Request::Read => {
                        let mut buf = vec![0_u8; READ_SIZE];
                        Reply::Read(stream.read(&mut buf).map(|n| {
                            buf.truncate(n);
                            buf
                        }))
                    }
                    Request::Stop => Reply::Stop(stream.stop()),
                };
                // The test gave up on a deadline and nobody listens any more
                if outbox.send(reply).is_err() {
                    break;
                }
            }
        });
        Self { requests, replies }
    }

    /// One read, answered within `wait`: the bytes (empty means the source ended) or the stream's error.
    fn read(&self, wait: Duration) -> PlatformResult<Vec<u8>> {
        self.requests
            .send(Request::Read)
            .expect("the stream thread is alive");
        // Exactly one reply per request, and it must come in time
        match self.replies.recv_timeout(wait) {
            Ok(Reply::Read(bytes)) => bytes,
            Ok(Reply::Stop(_)) => panic!("a read was answered with a stop"),
            Err(RecvTimeoutError::Timeout) => panic!("no PCM within {wait:?}: read did not return"),
            Err(RecvTimeoutError::Disconnected) => panic!("the stream thread ended"),
        }
    }

    /// One stop, answered within [`STOP_WAIT`].
    fn stop(&self) -> PlatformResult<()> {
        self.requests
            .send(Request::Stop)
            .expect("the stream thread is alive");
        // Exactly one reply per request, and it must come in time
        match self.replies.recv_timeout(STOP_WAIT) {
            Ok(Reply::Stop(result)) => result,
            Ok(Reply::Read(_)) => panic!("a stop was answered with a read"),
            Err(RecvTimeoutError::Timeout) => panic!("stop did not return within {STOP_WAIT:?}"),
            Err(RecvTimeoutError::Disconnected) => panic!("the stream thread ended"),
        }
    }

    /// Reads what is left after a stop until the source ends; fails when it still delivers [`STOP_WAIT`] after the stop.
    fn drain(&self) -> Vec<u8> {
        let deadline = Instant::now() + STOP_WAIT;
        let mut all = Vec::new();
        // Read to the end of the source
        loop {
            // A read that blocks for the whole bound fails inside `read`
            let chunk = self.read(STOP_WAIT).expect("a read after stop answers");
            // `Ok(0)` is the end of the source
            if chunk.is_empty() {
                return all;
            }
            all.extend(chunk);
            // Still delivering after the deadline: the stop did not end the stream
            assert!(
                Instant::now() < deadline,
                "the stream still delivers audio {STOP_WAIT:?} after stop ({} bytes so far)",
                all.len()
            );
        }
    }
}

/// Covers: [F-REC-18][FS-11-08] the format: bytes arrive within a bounded wait, at the rate of 48 kHz x 2 channels x
/// 16 bits (192 000 bytes per second, within [`RATE_TOLERANCE`]), and the whole capture is whole frames (a multiple of
/// 4 bytes) once the stream has ended.
fn check_format(audio: &dyn SystemAudio) {
    let stream = Remote::start(audio);
    // 1. The first audio arrives within the bound (silence is audio)
    let first = stream.read(FIRST_AUDIO_WAIT).expect("the first read answers");
    assert!(!first.is_empty(), "the stream ended before any audio");
    // 2. Count what arrives for a fixed time after the first chunk (that chunk may hold a start-up backlog)
    let started = Instant::now();
    let mut counted = 0_usize;
    // Keep reading until the window is over
    while started.elapsed() < MEASURE {
        let chunk = stream.read(STOP_WAIT).expect("a read answers");
        // The source must not end while capturing
        assert!(!chunk.is_empty(), "the stream ended while capturing");
        counted += chunk.len();
    }
    // 3. The rate, in bytes per second of the wall clock, is that of 48 kHz stereo s16le (mono, 24 kHz or f32 are not)
    let rate = counted as f64 / started.elapsed().as_secs_f64();
    let (low, high) = (
        BYTES_PER_SECOND * (1.0 - RATE_TOLERANCE),
        BYTES_PER_SECOND * (1.0 + RATE_TOLERANCE),
    );
    assert!(
        (low..=high).contains(&rate),
        "audio rate is {rate:.0} bytes per second, expected {BYTES_PER_SECOND:.0} (48 kHz, 2 channels, s16le)"
    );
    // 4. Stop, take what is queued: the capture holds whole frames only
    stream.stop().expect("stop succeeds");
    let total = first.len() + counted + stream.drain().len();
    assert_eq!(
        total % BYTES_PER_FRAME,
        0,
        "{total} bytes are not whole frames of {BYTES_PER_FRAME} bytes"
    );
}

/// Covers: [F-REC-18][FS-11-08] `PcmStream::stop` (crates/platform/src/media.rs:35) "stopping twice is fine" and the
/// contract (crates/platform/src/contract/media.rs:67) "a stopped stream stays at its end"; `$TS system-audio.test.ts`
/// "stop ends a running helper": after the stop the stream delivers what is queued and then `Ok(0)`, and keeps saying it.
fn check_stop(audio: &dyn SystemAudio) {
    let stream = Remote::start(audio);
    // 1. Running: audio flows
    let first = stream.read(FIRST_AUDIO_WAIT).expect("the first read answers");
    assert!(!first.is_empty(), "the stream ended before any audio");
    // 2. Two stops in a row are both fine
    stream.stop().expect("the first stop succeeds");
    stream.stop().expect("stopping twice is fine");
    // 3. The stream ends within the bound ...
    stream.drain();
    // 4. ... and stays ended
    let after = stream.read(STOP_WAIT).expect("a read of an ended stream answers");
    assert!(
        after.is_empty(),
        "a stopped stream delivered {} more bytes after its end",
        after.len()
    );
}

/// Covers: [F-REC-18][FS-11-08] a recording can be made again: after a stop, a new `start` captures again (the first
/// stream is kept alive, so a stop must release the capture and not only the handle).
fn check_restart(audio: &dyn SystemAudio) {
    // 1. A first capture, stopped and ended
    let first = Remote::start(audio);
    assert!(
        !first
            .read(FIRST_AUDIO_WAIT)
            .expect("the first read answers")
            .is_empty(),
        "no audio on the first start"
    );
    first.stop().expect("stop succeeds");
    first.drain();
    // 2. A second capture delivers audio again
    let second = Remote::start(audio);
    assert!(
        !second
            .read(FIRST_AUDIO_WAIT)
            .expect("the second read answers")
            .is_empty(),
        "no audio after a restart"
    );
    second.stop().expect("the second stop succeeds");
    second.drain();
}

/// A check of one rule, run on a source.
type Check = fn(&dyn SystemAudio);

/// Runs `check` on `audio` when `permissions` says Screen Recording is granted; otherwise asserts that `start` refuses
/// with `Permission` and prints `NOT VERIFIED`.
fn on_permission(permissions: &dyn PermissionInspector, audio: &dyn SystemAudio, what: &str, check: Check) {
    // The status never prompts
    let status = permissions.status(PermissionKind::ScreenRecording).unwrap();
    // Granted: capture for real
    if status == PermissionStatus::Granted {
        check(audio);
        return;
    }
    // Not granted: the recording goes on without system audio, so the refusal must be `Permission`
    let refused = audio.start().err();
    assert!(
        matches!(refused, Some(PlatformError::Permission(_))),
        "Screen Recording is {status:?}: start must be refused with Permission, got {refused:?}"
    );
    eprintln!(
        "NOT VERIFIED here: {what} (Screen Recording is {status:?} for this process; grant it and re-run)"
    );
}

/// Runs `check` on the native system audio of this process, one native test at a time.
fn on_native(what: &str, check: Check) {
    let _turn = exclusive();
    let bundle = bundle();
    on_permission(
        bundle.permissions.as_ref(),
        bundle.system_audio.as_ref(),
        what,
        check,
    );
}

/// Covers: [D5][F-REC-18][FS-11-08] the PCM of the native capture is 48 kHz, 2 channels, s16le (`sharex-audio.swift`
/// configuration: `sampleRate = 48000`, `channelCount = 2`, signed 16-bit little-endian), delivered within a bounded wait.
#[test]
fn native_system_audio_delivers_48khz_stereo_s16le_pcm() {
    on_native("PCM format", check_format);
}

/// Covers: [D5][F-REC-18][FS-11-08] stop ends the stream, stopping twice is fine, and the stopped stream stays at its end.
#[test]
fn native_system_audio_stops_and_stopping_twice_is_fine() {
    on_native("stop and stop twice", check_stop);
}

/// Covers: [D5][F-REC-18][FS-11-08] start after stop works.
#[test]
fn native_system_audio_starts_again_after_a_stop() {
    on_native("start after stop", check_restart);
}

/// A deliberate defect of the control source, one per check that must catch it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Behaves like the spec.
    None,
    /// Delivers half the bytes per second (mono at 48 kHz).
    HalfRate,
    /// Ends with two stray bytes after the stop: not whole frames.
    OddTail,
    /// Keeps delivering after the stop.
    NeverEnds,
    /// The second stop fails.
    SecondStopFails,
    /// Only the first start works.
    RestartFails,
}

/// The control source: silence paced in real time at 48 kHz stereo s16le, with an optional [`Fault`]. It proves the
/// checks can pass and can fail; it is never the unit under test.
struct PacedSilence {
    fault: Fault,
    starts: AtomicUsize,
}

/// The stream of [`PacedSilence`].
struct PacedStream {
    fault: Fault,
    started: Instant,
    delivered: usize,
    stops: usize,
    tail_sent: bool,
}

impl SystemAudio for PacedSilence {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        // The first start is number 0
        let number = self.starts.fetch_add(1, Ordering::SeqCst);
        // A source that cannot be started a second time
        if self.fault == Fault::RestartFails && number > 0 {
            return Err(PlatformError::Io("the device is busy".to_owned()));
        }
        Ok(Box::new(PacedStream {
            fault: self.fault,
            started: Instant::now(),
            delivered: 0,
            stops: 0,
            tail_sent: false,
        }))
    }
}

impl PcmStream for PacedStream {
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize> {
        // 1. A stopped source ends, except under the faults that keep it going or leave a stray tail
        if self.stops > 0 && self.fault != Fault::NeverEnds {
            // Two bytes after the stop are not a whole frame
            if self.fault == Fault::OddTail && !self.tail_sent {
                self.tail_sent = true;
                buf[..2].fill(0);
                // The stray bytes are the last thing the stream delivers
                return Ok(2);
            }
            // The end of the source
            return Ok(0);
        }
        // 2. The bytes that real time has made due: whole frames, at the rate of the fault
        let rate = if self.fault == Fault::HalfRate {
            BYTES_PER_SECOND / 2.0
        } else {
            BYTES_PER_SECOND
        };
        // Wait until at least one frame is due
        loop {
            let due =
                (self.started.elapsed().as_secs_f64() * rate) as usize / BYTES_PER_FRAME * BYTES_PER_FRAME;
            let ready = due.saturating_sub(self.delivered);
            // Something is due: hand over whole frames that fit the buffer
            if ready > 0 {
                let n = ready.min(buf.len()) / BYTES_PER_FRAME * BYTES_PER_FRAME;
                buf[..n].fill(0);
                self.delivered += n;
                // The frames that were due
                return Ok(n);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn stop(&mut self) -> PlatformResult<()> {
        self.stops += 1;
        // A source that refuses to be stopped twice
        if self.fault == Fault::SecondStopFails && self.stops > 1 {
            return Err(PlatformError::Invalid("already stopped".to_owned()));
        }
        Ok(())
    }
}

/// The message of the panic a check raised, or `None` when it passed.
fn panic_message(run: impl FnOnce()) -> Option<String> {
    // The checks only read a source, so a half-run one cannot leave broken state behind
    let outcome = catch_unwind(AssertUnwindSafe(run));
    // A panic carries a `String` (formatted) or a `&str` (literal)
    outcome.err().map(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    })
}

/// A control source with its start counter at zero.
fn paced(fault: Fault) -> PacedSilence {
    PacedSilence {
        fault,
        starts: AtomicUsize::new(0),
    }
}

/// Control (green): the checks pass on a source that follows the spec, so a red native run points at the native
/// capture and not at the checks.
#[test]
fn the_checks_pass_on_a_source_that_follows_the_spec() {
    // Every check, each on a fresh source
    check_format(&paced(Fault::None));
    check_stop(&paced(Fault::None));
    check_restart(&paced(Fault::None));
}

/// Control (break-it): each check fails, with its own message, on a source that breaks the rule it guards.
#[test]
fn each_check_fails_on_a_source_that_breaks_its_rule() {
    // (defect, the check that must catch it, a phrase of the message it must give)
    let table: [(Fault, Check, &str); 5] = [
        (Fault::HalfRate, check_format, "audio rate is"),
        (Fault::OddTail, check_format, "are not whole frames"),
        (Fault::NeverEnds, check_stop, "still delivers audio"),
        (Fault::SecondStopFails, check_stop, "stopping twice is fine"),
        (Fault::RestartFails, check_restart, "system audio starts"),
    ];
    // One source per defect
    for (fault, check, needle) in table {
        let message = panic_message(|| check(&paced(fault)));
        // The check must fail, and for the reason it guards
        assert!(
            message.as_deref().is_some_and(|m| m.contains(needle)),
            "{fault:?} was not caught by its check (message: {message:?})"
        );
    }
}

/// A source that answers `Unsupported`, like the placeholder backend.
struct Placeholder;

impl SystemAudio for Placeholder {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        Err(PlatformError::Unsupported("record.systemAudio"))
    }
}

/// How many times [`counted`] ran.
static CHECKED: AtomicUsize = AtomicUsize::new(0);

/// A check that only counts its runs.
fn counted(_: &dyn SystemAudio) {
    CHECKED.fetch_add(1, Ordering::SeqCst);
}

/// Control: the permission branch of the native tests. With the grant the check runs; without it the check does not
/// run and only a `Permission` refusal passes (this machine holds the grant, so the native tests cannot show this).
#[test]
fn without_the_grant_start_must_be_refused_with_permission() {
    let permissions = FakePermissions::new();
    // 1. Granted: the check runs
    permissions.set(PermissionKind::ScreenRecording, PermissionStatus::Granted);
    on_permission(&permissions, &paced(Fault::None), "control", counted);
    assert_eq!(
        CHECKED.load(Ordering::SeqCst),
        1,
        "the check runs when Screen Recording is granted"
    );
    // 2. Denied and not asked yet: a `Permission` refusal passes and the check does not run
    for status in [PermissionStatus::Denied, PermissionStatus::NotDetermined] {
        permissions.set(PermissionKind::ScreenRecording, status);
        on_permission(&permissions, &FakeMediaDevices::default(), "control", counted);
    }
    assert_eq!(
        CHECKED.load(Ordering::SeqCst),
        1,
        "the check does not run without the grant"
    );
    // 3. Without the grant, `Unsupported` and a working capture both fail the branch
    permissions.set(PermissionKind::ScreenRecording, PermissionStatus::Denied);
    let sources: [(&str, &dyn SystemAudio); 2] =
        [("Unsupported", &Placeholder), ("a capture", &paced(Fault::None))];
    // One source per wrong answer
    for (name, audio) in sources {
        let message = panic_message(|| on_permission(&permissions, audio, "control", counted));
        assert!(
            message
                .as_deref()
                .is_some_and(|m| m.contains("must be refused with Permission")),
            "{name} without the grant was accepted (message: {message:?})"
        );
    }
}
