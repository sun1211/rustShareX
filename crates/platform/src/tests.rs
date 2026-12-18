//! R1-10 acceptance: every fake passes its contract suite, plus the behaviour the suites cannot see.

use crate::contract::{self, UpdaterCase};
use crate::error::PlatformError;
use crate::fake::{
    FakeClock, FakeIntegration, FakePaths, FakePermissions, FakePolicySource, FakeProcessRunner,
    FakeSingleInstance, FakeUpdater, LaunchCall, ManualWatcher, MemoryFileSystem, ProcessRule,
    RecordingLauncher, RecordingPrinter, RecordingSoundPlayer, RecordingTray, ScriptedDialogs, SeededRandom,
};
use crate::fs::{FileSystem, Paths, WatchKind};
use crate::native::unsupported::Unsupported;
use crate::permissions::PermissionKind;
use crate::process::{OutputLine, OutputStream, ProcessOutput, ProcessRunner, SpawnRequest};
use crate::sound::Sound;
use crate::time::{Clock, Random};
use crate::tray::TrayEvent;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[test]
fn memory_file_system_passes_the_file_system_contract() {
    // The fake behaves like the real adapters the `$TS` contract was written for.
    let fs = MemoryFileSystem::new();
    contract::file_system(&fs, Path::new("/root"));
}

#[test]
fn memory_file_system_write_is_all_or_nothing() {
    let fs = MemoryFileSystem::new();
    fs.write_atomic(Path::new("/a/s.json"), b"old", false).unwrap();
    // A failing disk leaves the old content and creates no stray file.
    fs.set_failing(true);
    let err = fs.write_atomic(Path::new("/a/s.json"), b"new", true).unwrap_err();
    assert_eq!(err, PlatformError::Io("disk full".into()));
    assert_eq!(fs.read(Path::new("/a/s.json")).unwrap(), b"old");
    assert!(!fs.exists(Path::new("/a/s.json.bak")));
    assert_eq!(fs.list(Path::new("/a")).unwrap().len(), 1);
}

#[test]
fn memory_file_system_moves_directories_with_their_children_and_refuses_file_in_the_way() {
    let fs = MemoryFileSystem::new();
    fs.seed(Path::new("/d/one/two.txt"), b"x");
    fs.rename(Path::new("/d/one"), Path::new("/d/moved")).unwrap();
    assert_eq!(fs.read(Path::new("/d/moved/two.txt")).unwrap(), b"x");
    assert!(!fs.exists(Path::new("/d/one")));
    // A directory is never replaced by a rename, and a file cannot act as a parent.
    fs.seed(Path::new("/d/other/f"), b"y");
    assert!(matches!(
        fs.rename(Path::new("/d/moved"), Path::new("/d/other")),
        Err(PlatformError::AlreadyExists(_))
    ));
    assert!(matches!(
        fs.write_atomic(Path::new("/d/moved/two.txt/inner"), b"z", false),
        Err(PlatformError::AlreadyExists(_))
    ));
}

#[test]
fn manual_watcher_passes_the_watcher_contract() {
    // The manual watcher is driven by hand and must follow the same contract
    let w = ManualWatcher::new();
    let emitter = w.clone();
    contract::file_watcher(&w, Path::new("/watch"), &|p| emitter.emit(p, WatchKind::Created));
    let w2 = ManualWatcher::new();
    let emitter2 = w2.clone();
    contract::file_watcher_recursive(&w2, Path::new("/watch"), &|p| {
        emitter2.emit(p, WatchKind::Created)
    });
}

#[test]
fn recording_launcher_passes_its_contract_and_records_calls() {
    let fs = MemoryFileSystem::new();
    fs.seed(Path::new("/docs/a.png"), b"x");
    let l = RecordingLauncher::with_fs(fs);
    contract::launcher(&l, Path::new("/docs/a.png"), Path::new("/docs/missing.png"));
    // Rejected calls are not recorded.
    assert_eq!(
        l.calls(),
        [
            LaunchCall::Url("https://example.com/a?b=c".into()),
            LaunchCall::Url("mailto:me@example.com".into()),
            LaunchCall::Path("/docs/a.png".into()),
            LaunchCall::Reveal("/docs/a.png".into()),
        ]
    );
}

fn ffmpeg_runner() -> (FakeProcessRunner, MemoryFileSystem) {
    // The behaviour table of `fixtures/fake-ffmpeg/BEHAVIOUR.md`.
    let fs = MemoryFileSystem::new();
    let r = FakeProcessRunner::with_fs(fs.clone());
    r.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: Some("-version".into()),
        output: ProcessOutput {
            code: Some(0),
            stdout: b"ffmpeg version 6.1.1-fake".to_vec(),
            stderr: vec![],
        },
        writes_last_arg: None,
    });
    r.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: None,
        output: ProcessOutput {
            code: Some(0),
            stdout: vec![],
            stderr: b"frame=   10".to_vec(),
        },
        writes_last_arg: Some(b"fake media".to_vec()),
    });
    (r, fs)
}

#[test]
fn fake_process_runner_passes_its_contract() {
    let (r, _) = ffmpeg_runner();
    let known = SpawnRequest {
        program: "ffmpeg".into(),
        args: vec!["-version".into()],
        ..SpawnRequest::default()
    };
    contract::process_runner(&r, &known, "no-such-program");
}

#[test]
fn fake_process_runner_follows_the_behaviour_table_and_records_argv() {
    let (r, fs) = ffmpeg_runner();
    let version = SpawnRequest {
        program: "/usr/bin/ffmpeg".into(),
        args: vec!["-version".into()],
        ..SpawnRequest::default()
    };
    let out = r.spawn(version).unwrap().wait().unwrap();
    assert_eq!(out.stdout, b"ffmpeg version 6.1.1-fake");
    // A recording writes `fake media` to its last argument and the argv is kept unquoted.
    let record = SpawnRequest {
        program: "ffmpeg".into(),
        args: vec!["-f".into(), "x".into(), "/out dir/a b.mp4".into()],
        ..SpawnRequest::default()
    };
    let mut p = r.spawn(record.clone()).unwrap();
    p.write_stdin(b"q").unwrap();
    assert_eq!(p.wait().unwrap().code, Some(0));
    assert_eq!(fs.read(Path::new("/out dir/a b.mp4")).unwrap(), b"fake media");
    assert_eq!(r.spawned()[1], record);
    assert_eq!(r.stdin_of(1), b"q");
    assert_eq!(r.killed(), Vec::<usize>::new());
}

/// A runner scripted like `fixtures/fake-ffmpeg`: a recording prints progress on stderr, a sleeper prints nothing.
fn streaming_runner() -> FakeProcessRunner {
    let r = FakeProcessRunner::new();
    // `ffmpeg`: progress on stderr only, with `\r`, `\r\n` and an unterminated last line
    r.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: None,
        output: ProcessOutput {
            code: Some(0),
            stdout: vec![],
            stderr: b"frame=   3\rframe=   6\r\nframe=   9".to_vec(),
        },
        writes_last_arg: None,
    });
    // `mixed`: a banner on stdout as well, to prove both streams arrive tagged
    r.rule(ProcessRule {
        program: Some("mixed".into()),
        arg: None,
        output: ProcessOutput {
            code: Some(0),
            stdout: b"banner\n".to_vec(),
            stderr: b"frame=   3\rframe=   6\r\nframe=   9".to_vec(),
        },
        writes_last_arg: None,
    });
    r.rule(ProcessRule {
        program: Some("sleeper".into()),
        arg: None,
        output: ProcessOutput::default(),
        writes_last_arg: None,
    });
    r
}

/// Covers: [F-PROCESS-STREAM-CONTRACT] on the fake runner.
#[test]
fn fake_process_streams_lines_and_passes_its_contract() {
    let r = streaming_runner();
    let request = |program: &str| SpawnRequest {
        program: program.into(),
        ..SpawnRequest::default()
    };
    contract::process_streaming(&r, &request("ffmpeg"), &request("sleeper"), "no-such-program");
}

/// The fake cuts both scripted streams into lines (`\n`, `\r`, `\r\n`, an unterminated tail) and ends with `None`.
#[test]
fn fake_process_next_line_tags_streams_and_ends() {
    let r = streaming_runner();
    let mut p = r
        .spawn(SpawnRequest {
            program: "mixed".into(),
            ..SpawnRequest::default()
        })
        .unwrap();
    let wait = Duration::from_millis(10);
    let line = |stream, text: &str| {
        Some(OutputLine {
            stream,
            text: text.into(),
        })
    };
    assert_eq!(p.next_line(wait).unwrap(), line(OutputStream::Stdout, "banner"));
    assert_eq!(
        p.next_line(wait).unwrap(),
        line(OutputStream::Stderr, "frame=   3")
    );
    assert_eq!(
        p.next_line(wait).unwrap(),
        line(OutputStream::Stderr, "frame=   6")
    );
    assert_eq!(
        p.next_line(wait).unwrap(),
        line(OutputStream::Stderr, "frame=   9")
    );
    assert_eq!(p.next_line(wait).unwrap(), None);
    // the full output is still there for wait
    assert_eq!(p.wait().unwrap().stdout, b"banner\n");
}

/// A killed fake process prints nothing more.
#[test]
fn fake_process_next_line_after_kill_is_the_end() {
    let r = streaming_runner();
    let mut p = r
        .spawn(SpawnRequest {
            program: "ffmpeg".into(),
            ..SpawnRequest::default()
        })
        .unwrap();
    p.kill_tree().unwrap();
    assert_eq!(p.next_line(Duration::from_millis(10)).unwrap(), None);
}

#[test]
fn recording_tray_passes_its_contract_and_delivers_clicks() {
    let t = RecordingTray::new();
    contract::tray(&t);
    assert!(!t.visible());
    assert_eq!(t.tooltip(), "ShareX");
    assert_eq!(t.menu()[0].children[0].id, "region");
    // Events reach the sink that was set last.
    let got: Arc<Mutex<Vec<TrayEvent>>> = Arc::default();
    let sink = got.clone();
    crate::tray::Tray::set_sink(&t, Box::new(move |e| sink.lock().unwrap().push(e))).unwrap();
    assert!(t.send(TrayEvent::MenuItem("quit".into())));
    assert_eq!(*got.lock().unwrap(), [TrayEvent::MenuItem("quit".into())]);
    assert!(!RecordingTray::new().send(TrayEvent::Click));
    // `ToggleTrayMenu`: every show-menu request is counted, so a test sees exactly how often the app asked. The contract
    // run above asked once; one more ask makes two
    assert_eq!(t.menu_shown(), 1);
    crate::tray::Tray::show_menu(&t).unwrap();
    assert_eq!(t.menu_shown(), 2);
}

#[test]
fn scripted_dialogs_cancel_when_unscripted_and_answer_in_order() {
    // Unscripted dialogs cancel; scripted answers come in order.
    let d = ScriptedDialogs::new();
    contract::dialogs_cancel(&d);
    d.answer_save(Some(PathBuf::from("/x/a.png")));
    d.answer_save(None);
    let o = crate::dialogs::FileDialogOptions::default();
    assert_eq!(
        crate::dialogs::Dialogs::save_file(&d, &o).unwrap(),
        Some("/x/a.png".into())
    );
    assert_eq!(crate::dialogs::Dialogs::save_file(&d, &o).unwrap(), None);
    assert_eq!(d.shown().len(), 3 + 2);
}

#[test]
fn sound_and_print_fakes_pass_their_contracts() {
    // Both fakes run their shared contract, then show what they recorded.
    let fs = MemoryFileSystem::new();
    let s = RecordingSoundPlayer::with_fs(fs);
    contract::sound_player(&s, Path::new("/sounds/missing.wav"));
    assert_eq!(s.played(), [Sound::Builtin("capture".into())]);
    let p = RecordingPrinter::new();
    contract::printer(&p);
    assert_eq!(p.jobs().len(), 1);
}

#[test]
fn integration_policy_and_permission_fakes_pass_their_contracts() {
    // Policy values set by a test come back unchanged.
    contract::integration(&FakeIntegration::new());
    let policies = FakePolicySource::new();
    policies.set("DisableUpload", serde_json::json!(true));
    contract::policy_source(&policies);
    assert_eq!(
        crate::policy::PolicySource::read(&policies).unwrap()["DisableUpload"],
        serde_json::json!(true)
    );
    contract::permissions(&FakePermissions::new(), PermissionKind::ScreenRecording);
}

#[test]
fn permission_request_honours_a_scripted_denial_and_keeps_decided_status() {
    let p = FakePermissions::new();
    p.answer_request(
        PermissionKind::Microphone,
        crate::permissions::PermissionStatus::Denied,
    );
    let got = crate::permissions::PermissionInspector::request(&p, PermissionKind::Microphone).unwrap();
    assert_eq!(got, crate::permissions::PermissionStatus::Denied);
}

#[test]
fn fake_single_instance_passes_its_contract() {
    let machine = FakeSingleInstance::new();
    contract::single_instance(&machine.process(), &machine.process());
}

#[test]
fn fake_updater_passes_its_contract() {
    // Serve a download, stage it, and see that apply was requested.
    let u = FakeUpdater::new();
    u.serve("https://x.test/setup.exe", b"installer");
    let case = UpdaterCase {
        version: "1.2.3".into(),
        url: "https://x.test/setup.exe".into(),
        sha256: crate::fake::fake_digest(b"installer"),
    };
    contract::updater(&u, &case);
    assert!(u.apply_requested());
}

#[test]
fn clock_and_random_fakes_pass_their_contracts_and_are_deterministic() {
    contract::clock(&FakeClock::new(1_700_000_000_000, 120));
    contract::clock(&crate::time::SystemClock);
    contract::random(&SeededRandom::new(7));
    // The same seed gives the same bytes; another seed does not.
    let bytes = |seed| {
        let mut b = [0u8; 20];
        SeededRandom::new(seed).fill(&mut b);
        b
    };
    assert_eq!(bytes(7), bytes(7));
    assert_ne!(bytes(7), bytes(8));
    // Time moves only when told to.
    let c = FakeClock::new(1000, 0);
    c.advance_ms(500);
    assert_eq!(c.now_ms(), 1500);
}

#[test]
fn fake_paths_are_distinct_folders_under_the_root() {
    // Six folders, all below the root and all different.
    let p = FakePaths::new("/sandbox");
    let all = [
        p.documents(),
        p.config(),
        p.data(),
        p.cache(),
        p.temp(),
        p.executable_dir(),
    ];
    assert!(all.iter().all(|d| d.starts_with("/sandbox")));
    let mut unique = all.to_vec();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), all.len());
}

#[test]
fn unsupported_answers_unsupported_and_never_succeeds() {
    use crate::dialogs::Dialogs;
    use crate::launcher::Launcher;
    let u = Unsupported;
    // Each call names its capability; none returns Ok.
    assert_eq!(
        u.read(Path::new("/a")),
        Err(PlatformError::Unsupported("fs.read"))
    );
    assert!(matches!(
        u.open_url("https://a.b"),
        Err(PlatformError::Unsupported(_))
    ));
    assert!(matches!(u.pick_color([0; 4]), Err(PlatformError::Unsupported(_))));
    let spawn = u.spawn(SpawnRequest {
        program: "x".into(),
        ..SpawnRequest::default()
    });
    assert!(matches!(spawn, Err(PlatformError::Unsupported("process.spawn"))));
}

/// Covers: [F-APP-01] `clear` forgets what the launcher and the sound player recorded (the e2e `app.reset`).
#[test]
fn recorders_forget_their_calls_on_clear() {
    // 1. Both record one call
    let launcher = RecordingLauncher::new();
    let sound = RecordingSoundPlayer::new();
    crate::launcher::Launcher::open_url(&launcher, "https://example.com/").unwrap();
    crate::sound::SoundPlayer::play(&sound, &Sound::Builtin("capture".into())).unwrap();
    let clipboard = crate::fake::RecordingClipboard::new();
    crate::clipboard::Clipboard::write_text(&clipboard, "x").unwrap();
    assert_eq!((launcher.calls().len(), sound.played().len()), (1, 1));
    // 2. Clearing empties both, and a clone shares the emptied log
    let shared = launcher.clone();
    launcher.clear();
    sound.clear();
    clipboard.clear();
    assert_eq!(crate::clipboard::Clipboard::read_text(&clipboard).unwrap(), None);
    assert!(clipboard.writes().is_empty());
    assert!(shared.calls().is_empty());
    assert!(sound.played().is_empty());
}

/// Covers: [F-WF-02] wildcard names: `*` and `?`, case-insensitive, empty and `*.*` match all, dots are literal.
#[test]
fn name_matches_wildcards() {
    use crate::fs::name_matches;
    let got = [
        name_matches("a.PNG", "*.png"),
        name_matches("a.jpg", "*.png"),
        name_matches("shot1.png", "shot?.png"),
        name_matches("shot12.png", "shot?.png"),
        name_matches("x", ""),
        name_matches("x", "*.*"),
        name_matches("a.b.png", "*.png"),
        name_matches("a+b.png", "a+b.*"),
        name_matches("axb", "a.b"),
    ];
    assert_eq!(got, [true, false, true, false, true, true, true, true, false]);
}

/// Covers: [F-PIPE-31] the system clock reports the offset of the OS time zone, so a date-time file name shows the local
/// time of the user and not UTC (the regression: the offset was always 0, a UTC+7 user got names 7 hours behind).
#[cfg(target_os = "macos")]
#[test]
fn the_system_clock_reports_the_local_time_zone_offset() {
    // The independent oracle is the OS itself: `date +%z` prints the local offset as `+0700` or `-0330`
    let output = std::process::Command::new("date").arg("+%z").output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let text = text.trim();
    // Sign, then two digits of hours and two of minutes
    let sign = if text.starts_with('-') { -1 } else { 1 };
    let hours: i32 = text.get(1..3).unwrap().parse().unwrap();
    let minutes: i32 = text.get(3..5).unwrap().parse().unwrap();
    assert_eq!(
        crate::time::SystemClock.utc_offset_minutes(),
        sign * (hours * 60 + minutes),
        "`date +%z` said {text}"
    );
}
