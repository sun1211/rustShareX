//! Native R5-01 tests: the shared contract suites run against the real implementations of this machine, plus the edge
//! cases that only a real file system, socket, process or SQLite file can show. Headless: nothing opens, plays or
//! asks (the launcher and the sound player record the argv they would run; their real GUI effect is verified by hand).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::dialogs::{NativeDialogs, clean_extensions, parse_osascript_color};
use super::files::NativeFileSystem;
use super::history_db::{HISTORY_TABLE_SQL, NativeHistoryDb};
use super::launcher::NativeLauncher;
use super::os::{self, Argv, Os};
use super::paths::NativePaths;
use super::policy::{NativePolicySource, merge_layers, parse_policy_json, parse_reg_query};
use super::process::NativeProcessRunner;
use super::single_instance::NativeSingleInstance;
use super::sound::NativeSoundPlayer;
use super::watcher::NativeFileWatcher;
use crate::contract;
use crate::error::PlatformError;
use crate::fs::{FileSystem, FileWatcher, Paths, ReadingFileMapper};
use crate::history_db::{HistoryDb, HistoryFilter, HistoryItem, HistoryRecord};
use crate::launcher::Launcher;
use crate::native::memory::map::NativeFileMapper;
#[cfg(unix)]
use crate::process::{OutputLine, OutputStream};
use crate::process::{ProcessRunner, SpawnRequest};
use crate::single_instance::{InstanceRole, SingleInstance};
#[cfg(unix)]
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A unique folder in the OS temp folder, removed on drop. The name is short: socket paths are limited to ~100 bytes.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sx{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn recorder() -> (Arc<Mutex<Vec<Argv>>>, Arc<super::launcher::OpenerRun>) {
    // every argv handed to the runner is kept, and the run itself succeeds
    let seen: Arc<Mutex<Vec<Argv>>> = Arc::default();
    let sink = seen.clone();
    (
        seen,
        Arc::new(move |a: &Argv| {
            sink.lock().unwrap().push(a.clone());
            Ok(())
        }),
    )
}

/// Covers: [F-FILE-SYSTEM-CONTRACT] on the real file system.
#[test]
fn file_system_contract_on_real_files() {
    let dir = Scratch::new();
    contract::file_system(&NativeFileSystem, dir.path());
}

/// The files the mapper contract needs: a file that spans several pages and does not end on a page boundary, an empty
/// file, and a path that does not exist. Returns (full, bytes, empty, missing).
fn mapper_fixture(dir: &Path) -> (PathBuf, Vec<u8>, PathBuf, PathBuf) {
    // 70,001 bytes: 17 pages of 4 KiB and one byte; the pattern differs from page to page
    let bytes: Vec<u8> = (0..70_001_u32)
        .map(|i| u8::try_from(i.wrapping_mul(31) % 251).unwrap())
        .collect();
    let (full, empty) = (dir.join("full.bin"), dir.join("empty.bin"));
    std::fs::write(&full, &bytes).unwrap();
    std::fs::write(&empty, []).unwrap();
    (full, bytes, empty, dir.join("missing.bin"))
}

/// Covers: [F-FILE-MAP-CONTRACT] the reading mapper (the reference of the mapping one).
#[test]
fn a_mapped_file_equals_a_read_file_by_reading() {
    let dir = Scratch::new();
    let (full, bytes, empty, missing) = mapper_fixture(dir.path());
    contract::a_mapped_file_equals_a_read_file(&ReadingFileMapper, &full, &bytes, &empty, &missing);
}

/// Covers: [F-FILE-MAP-CONTRACT] the native mapper gives the same bytes as a read.
#[test]
fn a_mapped_file_equals_a_read_file_by_mapping() {
    let dir = Scratch::new();
    let (full, bytes, empty, missing) = mapper_fixture(dir.path());
    contract::a_mapped_file_equals_a_read_file(&NativeFileMapper, &full, &bytes, &empty, &missing);
}

/// A failed atomic write leaves the old file untouched and no temp sibling behind.
#[test]
fn atomic_write_failure_keeps_old_content() {
    let dir = Scratch::new();
    let target = dir.path().join("a.json");
    NativeFileSystem.write_atomic(&target, b"old", false).unwrap();
    // the target is a folder now: the rename must fail
    let blocked = dir.path().join("b");
    std::fs::create_dir(&blocked).unwrap();
    assert!(NativeFileSystem.write_atomic(&blocked, b"new", true).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 2, "no temp file left: {names:?}");
}

/// Covers: [F-FILE-WATCHER-CONTRACT] with real FSEvents/inotify events.
#[test]
fn file_watcher_contract_on_real_events() {
    let dir = Scratch::new();
    contract::file_watcher(&NativeFileWatcher, dir.path(), &|path| {
        std::fs::write(path, b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(900));
    });
}

/// Covers: [F-WF-01] recursive and flat watches with real events.
#[test]
fn file_watcher_recursive_on_real_events() {
    // A file created in a sub folder arrives through the recursive watch
    let dir = Scratch::new();
    contract::file_watcher_recursive(&NativeFileWatcher, dir.path(), &|path| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(900));
    });
}

/// Covers: [F-WF-01] a file written after the watch started arrives as Created, not only as Changed (watch folders upload on Created).
#[test]
fn a_fresh_file_arrives_as_created_on_real_events() {
    // Collect the kinds the real backend reports for one new file
    let dir = Scratch::new();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = std::sync::Arc::clone(&seen);
    let _handle = NativeFileWatcher
        .watch(
            dir.path(),
            &crate::fs::WatchSpec::default(),
            Box::new(move |event| sink.lock().unwrap().push(event.kind)),
        )
        .unwrap();
    std::fs::write(dir.path().join("fresh.png"), b"x").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(900));
    let kinds = seen.lock().unwrap().clone();
    // At least one event must say Created
    assert!(kinds.contains(&crate::fs::WatchKind::Created), "{kinds:?}");
}

#[test]
fn file_watcher_rejects_a_missing_folder() {
    let dir = Scratch::new();
    let result = NativeFileWatcher.watch(
        &dir.path().join("none"),
        &crate::fs::WatchSpec::default(),
        Box::new(|_| {}),
    );
    assert!(
        matches!(result, Err(PlatformError::NotFound(_))),
        "{:?}",
        result.err()
    );
}

/// Covers: [F-LAUNCHER-CONTRACT] with the opener recorded instead of run.
#[test]
fn launcher_contract_records_argv() {
    let dir = Scratch::new();
    let existing = dir.path().join("a.png");
    std::fs::write(&existing, b"x").unwrap();
    let (seen, run) = recorder();
    let launcher = NativeLauncher::with_runner(Os::current(), run);
    contract::launcher(&launcher, &existing, &dir.path().join("none.png"));
    let seen = seen.lock().unwrap();
    // only calls that passed validation started a program
    assert!(!seen.is_empty() && seen.len() <= 4, "{seen:?}");
}

#[test]
fn urls_are_validated_before_any_program_starts() {
    // a bad URL is refused and no program is started for it
    let (seen, run) = recorder();
    let launcher = NativeLauncher::with_runner(Os::MacOs, run);
    // each entry breaks one rule: scheme, whitespace, control character, empty rest
    for bad in [
        "",
        "no scheme",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "x-app://run",
        "https://a b",
        "https:",
        "https://a\nb",
        "1http://a",
    ] {
        assert!(
            matches!(launcher.open_url(bad), Err(PlatformError::Invalid(_))),
            "{bad:?}"
        );
    }
    assert!(seen.lock().unwrap().is_empty());
    launcher.open_url("HTTPS://example.com/a?b=1&c=2").unwrap();
    assert_eq!(seen.lock().unwrap()[0].args, ["HTTPS://example.com/a?b=1&c=2"]);
}

#[test]
fn argv_builders_per_os() {
    // macOS: one argument per value, a leading dash cannot become an option
    let p = Path::new("/a b/-x.png");
    assert_eq!(os::open_path(Os::MacOs, p).args, ["/a b/-x.png"]);
    assert_eq!(os::open_path(Os::MacOs, Path::new("-x.png")).args, ["./-x.png"]);
    assert_eq!(os::reveal(Os::MacOs, p).args, ["-R", "/a b/-x.png"]);
    assert_eq!(os::reveal(Os::Linux, p).args, ["/a b"]);
    assert_eq!(os::open_target(Os::Linux, "https://x").program, "xdg-open");
    // Windows: no shell, so `&` in a URL stays data
    let win = os::open_target(Os::Windows, "https://x?a=1&calc");
    assert_eq!(
        (win.program.as_str(), win.args[1].as_str()),
        ("rundll32.exe", "https://x?a=1&calc")
    );
    assert_eq!(
        os::reveal(Os::Windows, Path::new("C:\\a b\\c.png")).args,
        ["/select,C:\\a b\\c.png"]
    );
    let sound = os::play_file(Os::Windows, Path::new("C:\\a'b.wav"));
    assert!(
        sound
            .env
            .contains(&("SX_SOUND_FILE".to_owned(), "C:\\a'b.wav".to_owned()))
    );
    assert!(!sound.args.iter().any(|a| a.contains("a'b")));
    assert_eq!(os::play_file(Os::MacOs, Path::new("/x.wav")).program, "afplay");
}

#[cfg(unix)]
fn sleeper(seconds: &str) -> SpawnRequest {
    SpawnRequest {
        program: "sleep".into(),
        args: vec![seconds.into()],
        ..SpawnRequest::default()
    }
}

/// The app is gone when the input ends: the program gets a `q` (`grep` finds it) and its exit code comes back; the input before
/// that end reaches it too. Covers: [F-RL-REC-13]
#[cfg(unix)]
#[test]
fn the_guard_asks_the_program_to_finish_when_the_input_ends() {
    let run = |args: &[&str], input: &'static [u8]| {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        super::guard::run(&args, input)
    };
    assert_eq!(run(&["grep", "-qx", "q"], b""), 0);
    assert_eq!(run(&["grep", "-qx", "first"], b"first\n"), 0);
    // grep answers 1 when the text is not there, and a program that is not there has no code
    assert_eq!(run(&["grep", "-qx", "other"], b""), 1);
    assert_eq!(run(&["/no/such/ffmpeg"], b""), 255);
}

/// A program that is not there is told before a guard starts, as without one. Covers: [F-RL-REC-13]
#[test]
fn a_guarded_program_that_is_missing_is_not_found() {
    let runner = super::guard::GuardedRunner {
        guard: "sleep".into(),
    };
    let program = std::env::temp_dir().join("no-such-ffmpeg").display().to_string();
    let started = runner.spawn_guarded(SpawnRequest {
        program,
        ..SpawnRequest::default()
    });
    assert!(matches!(started.err(), Some(PlatformError::NotFound(_))));
}

/// Covers: [F-PROCESS-RUNNER-CONTRACT] with real child processes.
#[cfg(unix)]
#[test]
fn process_runner_contract_on_real_processes() {
    contract::process_runner(&NativeProcessRunner, &sleeper("1"), "sx-no-such-program-xyz");
}

/// Output of both streams is captured; arguments with spaces and quotes arrive unchanged (no shell).
#[cfg(unix)]
#[test]
fn process_runner_captures_output_without_a_shell() {
    // `$HOME` and quotes in an argument must arrive literally
    let request = SpawnRequest {
        program: "sh".into(),
        args: vec![
            "-c".into(),
            "printf '%s' \"$1\"; printf err >&2; exit 3".into(),
            "sh".into(),
            "a b; echo $HOME 'q'".into(),
        ],
        ..SpawnRequest::default()
    };
    let mut child = NativeProcessRunner.spawn(request).unwrap();
    let out = child.wait().unwrap();
    assert_eq!(out.code, Some(3));
    assert_eq!(out.stdout, b"a b; echo $HOME 'q'");
    assert_eq!(out.stderr, b"err");
}

/// Piped streams carry any byte unchanged, and closing the input lets the process finish.
#[cfg(unix)]
#[test]
fn piped_process_passes_binary_data_through() {
    // Every byte value, line ends and NUL included
    let sent: Vec<u8> = (0..=255).collect();
    let request = SpawnRequest {
        program: "cat".into(),
        ..SpawnRequest::default()
    };
    let mut child = NativeProcessRunner.spawn_piped(request).unwrap();
    child.stdin.write_all(&sent).unwrap();
    drop(child.stdin);
    let mut got = Vec::new();
    child.stdout.read_to_end(&mut got).unwrap();
    assert_eq!(got, sent);
    assert_eq!(child.control.wait().unwrap().code, Some(0));
}

/// A kill from another thread ends a process that someone already waits for.
#[cfg(unix)]
#[test]
fn piped_process_is_killed_while_another_thread_waits() {
    let child = NativeProcessRunner.spawn_piped(sleeper("30")).unwrap();
    let control = std::sync::Arc::new(child.control);
    let waiter = std::sync::Arc::clone(&control);
    let started = std::time::Instant::now();
    let waiting = std::thread::spawn(move || waiter.wait().unwrap());
    // Give the other thread time to take the lock of the child
    std::thread::sleep(std::time::Duration::from_millis(200));
    control.kill_tree().unwrap();
    assert_eq!(waiting.join().unwrap().code, None);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

/// kill_tree also stops grandchildren (a process group), checked through a pid file.
#[cfg(unix)]
#[test]
fn kill_tree_stops_grandchildren() {
    let dir = Scratch::new();
    let pid_file = dir.path().join("pid");
    let request = SpawnRequest {
        program: "sh".into(),
        args: vec![
            "-c".into(),
            format!("sleep 30 & echo $! > '{}'; wait", pid_file.display()),
        ],
        ..SpawnRequest::default()
    };
    let mut child = NativeProcessRunner.spawn(request).unwrap();
    // wait for the grandchild's pid
    let mut pid = String::new();
    // poll up to 5 s
    for _ in 0..100 {
        pid = std::fs::read_to_string(&pid_file).unwrap_or_default();
        // the newline marks a complete pid
        if pid.ends_with('\n') {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    child.kill_tree().unwrap();
    child.wait().unwrap();
    // `kill -0` only asks whether the process still exists
    std::thread::sleep(std::time::Duration::from_millis(300));
    let alive = std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .output()
        .unwrap()
        .status
        .success();
    assert!(!alive, "grandchild {pid} survived kill_tree");
}

/// Compiles `fixtures/fake-ffmpeg` (std only) into `dir` and returns the binary, as `cargo xtask fixtures
/// build-fake-ffmpeg` does.
#[cfg(unix)]
fn build_fake_ffmpeg(dir: &Path) -> PathBuf {
    // The fixture source lives at the repository root, two levels above this crate
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fake-ffmpeg/fake_ffmpeg.rs");
    let exe = dir.join("ffmpeg");
    // Plain `rustc` (no cargo, no dependencies): the fixture is std-only, so this is quick and hermetic
    let status = std::process::Command::new("rustc")
        .args(["--edition", "2024", "-O"])
        .arg(&source)
        .arg("-o")
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success(), "rustc failed on fake_ffmpeg.rs");
    exe
}

/// Covers: [F-PROCESS-STREAM-CONTRACT] with the real fake FFmpeg binary and a real `sleep`.
#[cfg(unix)]
#[test]
fn process_streaming_contract_on_real_processes() {
    let dir = Scratch::new();
    let ffmpeg = build_fake_ffmpeg(dir.path());
    // a recording: progress every 100 ms until `q`
    let recording = SpawnRequest {
        program: ffmpeg.display().to_string(),
        args: vec![
            "-f".into(),
            "avfoundation".into(),
            // The fake writes to what stands behind `-y`, so it comes right before the output
            "-y".into(),
            dir.path().join("out.mp4").display().to_string(),
        ],
        ..SpawnRequest::default()
    };
    contract::process_streaming(
        &NativeProcessRunner,
        &recording,
        &sleeper("30"),
        "sx-no-such-program-xyz",
    );
}

/// Lines of both streams arrive tagged while the child is still running; `\r` ends a line; an unterminated tail is a
/// line; the end is `None`; `wait` still returns every byte.
#[cfg(unix)]
#[test]
fn next_line_reads_both_streams_before_exit() {
    let dir = Scratch::new();
    let gate = dir.path().join("gate");
    // the child prints, then waits for a gate file, so the lines must come before it exits
    let script = format!(
        "printf 'one\\ntwo\\r\\nthree'; printf 'p25\\rp50\\r' >&2; while [ ! -e '{}' ]; do sleep 0.05; done; printf ' tail'",
        gate.display()
    );
    let request = SpawnRequest {
        program: "sh".into(),
        args: vec!["-c".into(), script],
        ..SpawnRequest::default()
    };
    let mut child = NativeProcessRunner.spawn(request).unwrap();
    let mut got = Vec::new();
    // four lines are complete before the gate opens ("three" has no terminator yet)
    while got.len() < 4 {
        got.push(child.next_line(Duration::from_secs(5)).unwrap().unwrap());
    }
    // the process is alive: nothing more arrives, and the quiet wait is a timeout
    assert_eq!(
        child.next_line(Duration::from_millis(100)),
        Err(PlatformError::TimedOut)
    );
    std::fs::write(&gate, b"").unwrap();
    // The gate is open: read until both streams close (`None`), collecting the tail lines too
    while let Some(line) = child.next_line(Duration::from_secs(5)).unwrap() {
        got.push(line);
    }
    let line = |stream, text: &str| OutputLine {
        stream,
        text: text.into(),
    };
    let stdout: Vec<_> = got
        .iter()
        .filter(|l| l.stream == OutputStream::Stdout)
        .cloned()
        .collect();
    let stderr: Vec<_> = got
        .iter()
        .filter(|l| l.stream == OutputStream::Stderr)
        .cloned()
        .collect();
    assert_eq!(
        stdout,
        [
            line(OutputStream::Stdout, "one"),
            line(OutputStream::Stdout, "two"),
            line(OutputStream::Stdout, "three tail"),
        ]
    );
    assert_eq!(
        stderr,
        [
            line(OutputStream::Stderr, "p25"),
            line(OutputStream::Stderr, "p50")
        ]
    );
    // the end of both streams stays the end
    assert_eq!(child.next_line(Duration::from_millis(10)).unwrap(), None);
    let out = child.wait().unwrap();
    assert_eq!(out.code, Some(0));
    assert_eq!(out.stdout, b"one\ntwo\r\nthree tail");
    assert_eq!(out.stderr, b"p25\rp50\r");
    // after wait there is nothing to read
    assert_eq!(child.next_line(Duration::from_millis(10)).unwrap(), None);
}

/// A child that never prints and never exits: `next_line` times out and does not block; `kill_tree` ends it.
#[cfg(unix)]
#[test]
fn next_line_on_a_silent_process_times_out_and_kill_ends_it() {
    let mut child = NativeProcessRunner.spawn(sleeper("30")).unwrap();
    let started = std::time::Instant::now();
    assert_eq!(
        child.next_line(Duration::from_millis(100)),
        Err(PlatformError::TimedOut)
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    child.kill_tree().unwrap();
    // a killed child closes its pipes, so the stream ends
    assert_eq!(child.next_line(Duration::from_secs(2)).unwrap(), None);
    assert_eq!(child.wait().unwrap().code, None);
}

/// Covers: [F-SOUND-PLAYER-CONTRACT]; the player command is recorded, never started.
#[test]
fn sound_player_contract_stages_built_ins() {
    // the built-in is written to the cache and handed to the (recording) player
    let dir = Scratch::new();
    let (seen, start) = recorder();
    let player = NativeSoundPlayer::with_starter(
        Os::MacOs,
        dir.path().join("cache"),
        Arc::new(NativeFileSystem),
        start,
    );
    contract::sound_player(&player, &dir.path().join("none.wav"));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    let staged = PathBuf::from(&seen[0].args[0]);
    assert!(staged.starts_with(dir.path().join("cache")));
    let bytes = std::fs::read(&staged).unwrap();
    assert_eq!(&bytes[..4], b"RIFF", "a real WAV was staged");
}

/// Covers: [F-SINGLE-INSTANCE-CONTRACT] over real local sockets.
#[test]
fn single_instance_contract_over_sockets() {
    let dir = Scratch::new();
    let first = NativeSingleInstance::new(dir.path(), "a");
    let second = NativeSingleInstance::new(dir.path(), "a");
    contract::single_instance(&first, &second);
}

/// Covers: [C1] the accept thread sleeps in the kernel until a peer connects. The card says "at most 5 ms in 2 s", but the 20 ms
/// poll of today's code already measures 1.9 to 2.4 ms there (STOP-5, `handoffs/E-08.md`), so the bound is taken from the gate it
/// serves: T2a is 0.05 % of a core for the whole process, 1 ms in 2 s, and this one thread may use half of it.
#[cfg(target_os = "macos")]
#[test]
fn the_accept_thread_does_not_wake_while_nothing_connects() {
    let dir = Scratch::new();
    let primary = NativeSingleInstance::new(dir.path(), "idle");
    assert_eq!(primary.acquire().unwrap(), InstanceRole::Primary);
    // The thread starts and registers itself, then settles
    std::thread::sleep(Duration::from_millis(300));
    let before = primary
        .accept_thread_cpu_micros()
        .expect("the accept thread registered");
    std::thread::sleep(Duration::from_secs(2));
    let after = primary
        .accept_thread_cpu_micros()
        .expect("the accept thread is still there");
    let used = after - before;
    println!("accept thread CPU over 2 s with no peer: {used} us");
    assert!(
        used <= 500,
        "the accept thread used {used} us of CPU in 2 s while nothing connected"
    );
    primary.release().unwrap();
}

/// Covers: [C1] the watcher's delivery thread blocks without a timeout while its batch is empty, and waits one quiet window only
/// while paths are pending.
#[test]
fn an_empty_batch_blocks_without_a_timeout() {
    use super::watcher::wait_for_event;
    use crate::fs::WatchKind;
    let (sender, receiver) = std::sync::mpsc::channel::<(PathBuf, WatchKind)>();
    let quiet = Duration::from_millis(10);
    // 1. A batch with paths pending: silence for one window ends it
    assert!(matches!(
        wait_for_event(&receiver, false, quiet),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
    ));
    // 2. An empty batch: the call does not come back after 15 quiet windows, it waits for an event
    let (done, finished) = std::sync::mpsc::channel();
    // The receiver moves to the waiting thread (it can be sent, not shared)
    std::thread::spawn(move || {
        let _ = done.send(wait_for_event(&receiver, true, quiet).is_ok());
    });
    assert!(
        finished.recv_timeout(Duration::from_millis(150)).is_err(),
        "an empty batch must not wake on a timer"
    );
    // 3. The event wakes it
    sender.send((PathBuf::from("a.png"), WatchKind::Created)).unwrap();
    assert!(
        finished
            .recv_timeout(Duration::from_secs(2))
            .expect("the event must wake the wait")
    );
}

/// Covers: [C1] stopping the primary wakes its blocked accept: `release` returns within 100 ms and the socket file is gone.
#[cfg(unix)]
#[test]
fn stop_returns_within_100_ms_and_removes_the_socket() {
    let dir = Scratch::new();
    let primary = NativeSingleInstance::new(dir.path(), "stop");
    assert_eq!(primary.acquire().unwrap(), InstanceRole::Primary);
    let socket = dir.path().join("stop.sock");
    assert!(socket.exists(), "the primary owns a socket file");
    // `release` runs on a helper thread, so a hang fails this test instead of blocking it
    let (done, finished) = std::sync::mpsc::channel();
    let started = std::time::Instant::now();
    std::thread::spawn(move || {
        primary.release().unwrap();
        let _ = done.send(());
    });
    // The stop must wake the blocked accept at once, not at the next poll
    finished
        .recv_timeout(Duration::from_millis(100))
        .expect("release must return within 100 ms");
    println!("release took {:?}", started.elapsed());
    // The listener drops with the accept loop, and its file with it
    assert!(
        !socket.exists(),
        "the socket file is removed when the primary stops"
    );
}

/// Covers: [C1] a connection that sends no line (a probe, the wake-up of a stop) is not a launch: the receiver hears nothing,
/// and a real forward after it still arrives.
#[cfg(unix)]
#[test]
fn a_connection_that_sends_no_line_is_not_a_launch() {
    let dir = Scratch::new();
    let primary = NativeSingleInstance::new(dir.path(), "silent");
    let second = NativeSingleInstance::new(dir.path(), "silent");
    assert_eq!(primary.acquire().unwrap(), InstanceRole::Primary);
    assert_eq!(second.acquire().unwrap(), InstanceRole::Secondary);
    let got: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let sink = got.clone();
    primary
        .set_receiver(Box::new(move |args| sink.lock().unwrap().push(args)))
        .unwrap();
    // A peer that connects and hangs up without a word
    drop(std::os::unix::net::UnixStream::connect(dir.path().join("silent.sock")).unwrap());
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        got.lock().unwrap().is_empty(),
        "a silent connection must not reach the receiver"
    );
    // A real forward still works afterwards
    second.forward(vec!["x.png".into()]).unwrap();
    assert_eq!(*got.lock().unwrap(), [vec!["x.png"]]);
    primary.release().unwrap();
}

/// A socket file left by a crashed primary does not block the next start.
#[cfg(unix)]
#[test]
fn single_instance_recovers_from_a_stale_socket() {
    let dir = Scratch::new();
    let stale = dir.path().join("b.sock");
    // a bound-then-abandoned socket: the file stays but nobody listens
    drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());
    assert!(stale.exists());
    let instance = NativeSingleInstance::new(dir.path(), "b");
    assert_eq!(instance.acquire().unwrap(), InstanceRole::Primary);
    instance.release().unwrap();
}

/// A peer that connects and writes only later is still served: on macOS and BSD an accepted socket inherits the
/// listener's non-blocking flag, and the handler used to give up on the first empty read (the flaky "Broken pipe").
#[cfg(unix)]
#[test]
fn single_instance_serves_a_peer_that_writes_after_connecting() {
    use std::io::{BufRead, BufReader, Write};
    let dir = Scratch::new();
    let primary = NativeSingleInstance::new(dir.path(), "d");
    assert_eq!(primary.acquire().unwrap(), InstanceRole::Primary);
    let got: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let sink = got.clone();
    primary
        .set_receiver(Box::new(move |a| sink.lock().unwrap().push(a)))
        .unwrap();
    // 1. Connect, then stay silent long enough for the handler to try its first read
    let mut peer = std::os::unix::net::UnixStream::connect(dir.path().join("d.sock")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    // 2. The late line is accepted and acknowledged
    peer.write_all(b"[\"-late\"]\n").unwrap();
    let mut ack = String::new();
    BufReader::new(&peer).read_line(&mut ack).unwrap();
    assert_eq!(ack.trim_end(), "ok");
    assert_eq!(*got.lock().unwrap(), [vec!["-late".to_owned()]]);
    primary.release().unwrap();
}

/// A connection that outlives the primary for a moment does not stop the next start (quit and open again): on Windows it keeps the
/// name of the pipe alive.
#[test]
fn single_instance_starts_again_while_an_old_connection_ends() {
    let dir = Scratch::new();
    let first = NativeSingleInstance::new(dir.path(), "again");
    let second = NativeSingleInstance::new(dir.path(), "again");
    assert_eq!(first.acquire().unwrap(), InstanceRole::Primary);
    let old = second.connect().unwrap();
    first.release().unwrap();
    // The old peer goes while the new instance is already starting
    let peer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(old);
    });
    let (send, answer) = std::sync::mpsc::channel();
    // On its own thread, so an endless wait is a failure and not a test that never ends
    std::thread::spawn(move || send.send(second.acquire()));
    let role = answer
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("an answer in time");
    assert_eq!(role.unwrap(), InstanceRole::Primary);
    peer.join().unwrap();
}

/// Arguments forwarded before the receiver is set are delivered once it is.
#[test]
fn single_instance_queues_until_the_receiver_exists() {
    // first is the primary, second only forwards
    let dir = Scratch::new();
    let first = NativeSingleInstance::new(dir.path(), "c");
    let second = NativeSingleInstance::new(dir.path(), "c");
    assert_eq!(first.acquire().unwrap(), InstanceRole::Primary);
    assert_eq!(second.acquire().unwrap(), InstanceRole::Secondary);
    second
        .forward(vec!["early \"quoted\" é".into(), String::new()])
        .unwrap();
    let got: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let sink = got.clone();
    first
        .set_receiver(Box::new(move |a| sink.lock().unwrap().push(a)))
        .unwrap();
    // delivery happens on another thread: poll up to 2.5 s
    for _ in 0..50 {
        // the first delivery ends the wait
        if !got.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(
        *got.lock().unwrap(),
        [vec!["early \"quoted\" é".to_owned(), String::new()]]
    );
    first.release().unwrap();
}

/// Covers: [F-POLICY-SOURCE-CONTRACT] on the real machine (managed policies are usually absent).
#[test]
fn policy_source_contract_on_this_machine() {
    contract::policy_source(&NativePolicySource::new("nobody-sx"));
}

#[test]
fn policy_parsers() {
    // JSON: only booleans (numbers only for MDM), non-empty path, no unknown keys
    let json =
        r#"{"DisableUpload":true,"DisableLogging":1,"DisableUpdateCheck":"yes","PersonalPath":"","Other":1}"#;
    let strict = parse_policy_json(json, false);
    assert_eq!(strict.keys().collect::<Vec<_>>(), ["DisableUpload"]);
    let mdm = parse_policy_json(json, true);
    assert_eq!(mdm["DisableLogging"], true);
    assert!(parse_policy_json("not json", true).is_empty());
    assert!(parse_policy_json("[1]", true).is_empty());
    // registry: DWORD hex, quoted words, a path with a space
    let reg = "HKEY_LOCAL_MACHINE\\SOFTWARE\\ShareX\r\n    DisableUpload    REG_DWORD    0x1\r\n    PersonalPath    REG_SZ    C:\\My Files\r\n    DisableLogging    REG_SZ    false\r\n";
    let map = parse_reg_query(reg);
    assert_eq!(map["DisableUpload"], true);
    assert_eq!(map["DisableLogging"], false);
    assert_eq!(map["PersonalPath"], "C:\\My Files");
    // machine over user, key by key
    let merged = merge_layers(
        parse_policy_json(r#"{"DisableUpload":true}"#, false),
        parse_policy_json(r#"{"DisableUpload":false,"DisableLogging":true}"#, false),
    );
    assert_eq!(merged["DisableUpload"], true);
    assert_eq!(merged["DisableLogging"], true);
}

/// A managed-preferences file is read through `plutil` (real binary on macOS), machine over user.
#[cfg(target_os = "macos")]
#[test]
fn policy_source_reads_a_real_plist() {
    // an XML plist as MDM writes it, converted by the real `plutil`
    let dir = Scratch::new();
    let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>DisableUpload</key><true/><key>DisableLogging</key><integer>1</integer><key>PersonalPath</key><string>/Volumes/x</string></dict></plist>";
    std::fs::write(dir.path().join("org.sharex.desktop.plist"), plist).unwrap();
    let source = NativePolicySource::with_io(
        Os::MacOs,
        "nobody",
        dir.path().to_path_buf(),
        dir.path().join("none.json"),
        Arc::new(super::policy::exec_text),
        Arc::new(super::policy::read_text),
    );
    let map = crate::policy::PolicySource::read(&source).unwrap();
    assert_eq!(map["DisableUpload"], true);
    assert_eq!(map["DisableLogging"], true);
    assert_eq!(map["PersonalPath"], "/Volumes/x");
}

/// Covers: [S1-1] managed preferences are read without a child process (plan v6 card S1): the program runner the source was
/// given is never called, an XML plist and a binary plist give the same policies, and a missing or broken file gives none.
#[cfg(target_os = "macos")]
#[test]
fn reading_policies_spawns_no_process() {
    let dir = Scratch::new();
    // The machine-wide plist is XML, the per-user one binary (what `defaults write` makes)
    let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>DisableUpload</key><true/><key>PersonalPath</key><string>/Volumes/x</string></dict></plist>";
    std::fs::write(dir.path().join("org.sharex.desktop.plist"), xml).unwrap();
    let user_dir = dir.path().join("nobody");
    std::fs::create_dir_all(&user_dir).unwrap();
    let user_plist = user_dir.join("org.sharex.desktop.plist");
    std::fs::write(
        &user_plist,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>DisableLogging</key><integer>1</integer><key>DisableUpload</key><false/></dict></plist>",
    )
    .unwrap();
    // The fixture is turned into a binary plist by the system tool; the source under test never runs a program
    let status = std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "binary1"])
        .arg(&user_plist)
        .status()
        .unwrap();
    assert!(status.success());
    // A program runner that counts its calls, standing in for `Launcher`/`posix_spawn`
    let spawns = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&spawns);
    let source = NativePolicySource::with_io(
        Os::MacOs,
        "nobody",
        dir.path().to_path_buf(),
        dir.path().join("none.json"),
        Arc::new(move |_argv: &Argv| {
            counter.fetch_add(1, Ordering::SeqCst);
            None
        }),
        Arc::new(super::policy::read_text),
    );
    let map = crate::policy::PolicySource::read(&source).unwrap();
    // The machine layer wins over the user layer for the flag both set (`merge_layers`); the number 1 reads as true; the path
    // comes through
    assert_eq!(map["DisableUpload"], true);
    assert_eq!(map["DisableLogging"], true);
    assert_eq!(map["PersonalPath"], "/Volumes/x");
    assert_eq!(
        spawns.load(Ordering::SeqCst),
        0,
        "a program was started to read the policies"
    );
    // A broken file is no policy, and still no program
    std::fs::write(&user_plist, b"not a plist").unwrap();
    let broken = crate::policy::PolicySource::read(&source).unwrap();
    assert_eq!(broken["DisableUpload"], true, "the machine layer stays");
    assert!(!broken.contains_key("DisableLogging"));
    assert_eq!(spawns.load(Ordering::SeqCst), 0);
}

#[test]
fn paths_per_os() {
    // the environment of a test user, one variable per line
    let env = |k: &str| match k {
        "HOME" => Some("/Users/u".to_owned()),
        "USERPROFILE" => Some("C:\\Users\\u".to_owned()),
        "APPDATA" => Some("C:\\Users\\u\\AppData\\Roaming".to_owned()),
        "LOCALAPPDATA" => Some("C:\\Users\\u\\AppData\\Local".to_owned()),
        _ => None,
    };
    let mac = NativePaths::resolve(Os::MacOs, &env, "/t".into(), "/bin".into());
    assert_eq!(
        mac.config(),
        Path::new("/Users/u/Library/Application Support/ShareX")
    );
    assert_eq!(mac.cache(), Path::new("/Users/u/Library/Caches/ShareX"));
    assert_eq!(mac.documents(), Path::new("/Users/u/Documents"));
    let linux = NativePaths::resolve(Os::Linux, &env, "/t".into(), "/bin".into());
    assert_eq!(linux.config(), Path::new("/Users/u/.config/ShareX"));
    // no home: falls back to the temp folder, never empty
    let none = NativePaths::resolve(Os::MacOs, &|_| Some(String::new()), "/t".into(), "/bin".into());
    assert!(none.data().starts_with("/t"));
    let real = NativePaths::detect();
    assert!(real.config().is_absolute() && real.temp().is_absolute());
}

/// Covers: [F-HISTORY-DB-CONTRACT] on a real SQLite file.
#[test]
fn history_db_contract_on_a_sqlite_file() {
    let dir = Scratch::new();
    contract::history_db(&NativeHistoryDb::open(&dir.path().join("sub").join("History.db")).unwrap());
}

fn sample(name: &str) -> HistoryItem {
    HistoryItem {
        file_name: name.into(),
        file_path: format!("/p/{name}"),
        date_time: "2024-05-01T10:00:00".into(),
        item_type: "Image".into(),
        host: "imgur".into(),
        url: format!("https://x/{name}"),
        ..HistoryItem::default()
    }
}

/// Rows survive closing and reopening; the table has the original columns; empty cells are NULL.
#[test]
fn history_db_persists_and_keeps_the_original_schema() {
    // write with one connection, read back with a fresh one
    let dir = Scratch::new();
    let file = dir.path().join("History.db");
    let mut item = sample("a.png");
    item.tags.insert("Favorite".into(), None);
    item.tags.insert("Project".into(), Some("Q\"1\"".into()));
    let id = NativeHistoryDb::open(&file).unwrap().add(&item).unwrap();
    let db = NativeHistoryDb::open(&file).unwrap();
    let back = db.by_ids(&[id]).unwrap();
    assert_eq!(back[0].item, item);
    // read with a second, raw connection: columns, NULL for empty cells, compact JSON tags
    let raw = rusqlite::Connection::open(&file).unwrap();
    let columns: Vec<String> = raw
        .prepare("SELECT name FROM pragma_table_info('History')")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        columns,
        [
            "Id",
            "FileName",
            "FilePath",
            "DateTime",
            "Type",
            "Host",
            "URL",
            "ThumbnailURL",
            "DeletionURL",
            "ShortenedURL",
            "Tags"
        ]
    );
    let (thumb, tags): (Option<String>, String) = raw
        .query_row("SELECT ThumbnailURL, Tags FROM History", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(thumb, None);
    assert_eq!(tags, r#"{"Favorite":null,"Project":"Q\"1\""}"#);
    assert!(HISTORY_TABLE_SQL.contains("AUTOINCREMENT"));
}

/// A database written by the original app (NULL cells, bad Tags) opens; hostile text is data, never SQL.
#[test]
fn history_db_reads_foreign_rows_and_binds_parameters() {
    // a row as the original app leaves it: most columns NULL, Tags not JSON
    let dir = Scratch::new();
    let file = dir.path().join("History.db");
    {
        let raw = rusqlite::Connection::open(&file).unwrap();
        raw.execute_batch(HISTORY_TABLE_SQL).unwrap();
        raw.execute(
            "INSERT INTO History (FileName, Tags) VALUES ('only-name', '{broken')",
            [],
        )
        .unwrap();
    }
    let db = NativeHistoryDb::open(&file).unwrap();
    let rows = db.query(&HistoryFilter::default()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].item.file_name, "only-name");
    assert!(rows[0].item.tags.is_empty() && rows[0].item.url.is_empty());
    // SQL in a value is stored as text, the table survives
    let evil = sample("x'); DROP TABLE History; --");
    db.add(&evil).unwrap();
    assert_eq!(db.query(&HistoryFilter::default()).unwrap().len(), 2);
}

#[test]
fn history_db_update_missing_and_import_dedup() {
    // updating an absent row fails; importing twice adds each row once
    let db = NativeHistoryDb::open_in_memory().unwrap();
    let ghost = HistoryRecord {
        id: 99,
        item: sample("g"),
    };
    assert!(matches!(db.update(&ghost), Err(PlatformError::NotFound(_))));
    db.import_legacy(&[sample("a"), sample("a"), sample("b")])
        .unwrap();
    db.import_legacy(&[sample("b"), sample("c")]).unwrap();
    assert_eq!(db.query(&HistoryFilter::default()).unwrap().len(), 3);
    assert!(db.by_ids(&[12345]).unwrap().is_empty());
    db.delete(&[1, 2, 777]).unwrap();
    assert_eq!(db.query(&HistoryFilter::default()).unwrap().len(), 1);
}

#[test]
fn dialog_helpers() {
    assert_eq!(
        clean_extensions(&[".png".into(), " jpg ".into(), String::new(), ".".into()]),
        ["png", "jpg"]
    );
    assert_eq!(
        parse_osascript_color("65535, 0, 32768\n"),
        Some([255, 0, 128, 255])
    );
    // wrong count, non-numbers, out of range, negative
    for bad in ["", "1,2", "1,2,3,4", "a,b,c", "70000,0,0", "-1,0,0"] {
        assert_eq!(parse_osascript_color(bad), None, "{bad:?}");
    }
    // building the dialog objects needs no display; showing them does (verified by hand)
    let _ = NativeDialogs;
}

/// A USB stick or share without hard links must still get the capture (Windows: `ERROR_INVALID_FUNCTION`).
#[cfg(windows)]
#[test]
fn a_volume_without_hard_links_still_creates_the_file_once() {
    let dir = Scratch::new();
    let path = dir.0.join("shot.png");
    let refused = || Err(std::io::Error::from_raw_os_error(1));
    assert!(super::files::place_exclusive(refused(), &path, b"one").unwrap());
    // The second create finds the file and leaves it alone
    assert!(!super::files::place_exclusive(refused(), &path, b"two").unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), b"one");
}

/// `reg.exe` writes in the OEM code page: a letter such as `é` must not empty the whole answer.
#[cfg(windows)]
#[test]
fn program_output_that_is_not_utf8_is_still_read() {
    let argv = Argv {
        program: "cmd.exe".to_owned(),
        args: vec!["/c".to_owned(), "echo \u{e9} DisableUpload".to_owned()],
        env: Vec::new(),
    };
    let text = super::policy::exec_text(&argv).unwrap_or_default();
    assert!(text.contains("DisableUpload"), "{text:?}");
}

/// Stopping a process that ended by itself is the goal reached, not a failure.
#[cfg(windows)]
#[test]
fn killing_a_piped_process_that_already_ended_is_not_an_error() {
    let request = SpawnRequest {
        program: "cmd.exe".to_owned(),
        args: vec!["/c".to_owned(), "exit 0".to_owned()],
        ..SpawnRequest::default()
    };
    let piped = NativeProcessRunner.spawn_piped(request).unwrap();
    // It ends on its own; nobody has waited for it yet
    std::thread::sleep(Duration::from_secs(2));
    piped.control.kill_tree().unwrap();
}

/// Explorer opens Documents when the whole `/select,` argument is quoted: only the path is.
#[cfg(windows)]
#[test]
fn explorer_gets_only_the_path_quoted() {
    let argv = os::reveal(Os::Windows, Path::new("C:\\a b\\shot.png"));
    let argument = super::launcher::explorer_select(&argv);
    assert_eq!(argument.as_deref(), Some("/select,\"C:\\a b\\shot.png\""));
    // No other program is touched
    let other = os::reveal(Os::MacOs, Path::new("/a b/shot.png"));
    assert_eq!(super::launcher::explorer_select(&other), None);
}
