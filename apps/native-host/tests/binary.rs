//! The built `sharex-native-host` executable run for real (card R9-09).
//!
//! Original: `ShareX.NativeMessagingHost`. Ported from: `$TS apps/desktop/test/native-host-binary.test.ts`.
//! A fake app (a shell script) records the arguments and the file it is given, so the hand-over to the app is checked
//! end to end without starting ShareX.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sx_native_message::encode_native_frame;

/// A fresh folder below the cargo target directory (never the system temp folder).
fn folder(name: &str) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("native-host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes an executable shell script.
fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Waits until a file exists (the detached app writes it a moment after the host exits).
fn wait_for(path: &Path) {
    let start = Instant::now();
    // Poll for up to ten seconds.
    while !path.exists() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Runs the host with `input` on stdin; returns what it wrote to stdout.
fn run_host(dir: &Path, app: &Path, input: &[u8]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sharex-native-host"))
        .env("SHAREX_APP", app)
        .env("TMPDIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    // Closing stdin ends the host's read loop even when the frame is incomplete.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);
    let mut out = Vec::new();
    child.stdout.take().unwrap().read_to_end(&mut out).unwrap();
    child.wait().unwrap();
    out
}

/// Covers: [F-INT-03][F-INT-04][FS-18-04][FS-18-05]
#[test]
fn a_framed_message_is_echoed_and_reaches_the_app_as_native_messaging_input_with_a_temp_file() {
    // Scenario: a fake app records its arguments and the content of the file it was given.
    let dir = folder("echo");
    let report = dir.join("report.txt");
    let app = dir.join("fake-app.sh");
    script(
        &app,
        &format!(
            "printf '%s\\n' \"$1\" \"$2\" > '{0}.tmp'\ncat \"$2\" >> '{0}.tmp'\nmv '{0}.tmp' '{0}'",
            report.display()
        ),
    );
    let message = r#"{"Action":"UploadText","Text":"from the browser"}"#;
    let frame = encode_native_frame(message);
    let out = run_host(&dir, &app, &frame);
    // The echo is the same frame.
    assert_eq!(out, frame);
    wait_for(&report);
    let seen = std::fs::read_to_string(&report).unwrap();
    let mut lines = seen.lines();
    // The app got the flag, a file named message.json, and that file holds the message.
    assert_eq!(lines.next(), Some("-NativeMessagingInput"));
    assert!(lines.next().is_some_and(|p| p.ends_with("message.json")));
    assert_eq!(lines.next(), Some(message));
}

/// Covers: [F-INT-03][F-INT-04][FS-18-04][FS-18-05]
#[test]
fn an_empty_message_launches_nothing() {
    // Scenario: the browser sends an empty frame (length zero).
    let dir = folder("empty");
    let marker = dir.join("launched");
    let app = dir.join("fake-app.sh");
    script(&app, &format!("echo x > '{}'", marker.display()));
    let out = run_host(&dir, &app, &[0, 0, 0, 0]);
    // Nothing is echoed and, after a grace period, the app was not started.
    assert!(out.is_empty());
    std::thread::sleep(Duration::from_millis(500));
    assert!(!marker.exists());
}

/// Covers: [F-INT-03][FS-18-05]
#[test]
fn a_cut_frame_launches_nothing() {
    // Edge: stdin closes before the whole body arrived.
    let dir = folder("cut");
    let marker = dir.join("launched");
    let app = dir.join("fake-app.sh");
    script(&app, &format!("echo x > '{}'", marker.display()));
    let frame = encode_native_frame("hello");
    let out = run_host(&dir, &app, frame.get(..6).unwrap());
    assert!(out.is_empty());
    std::thread::sleep(Duration::from_millis(500));
    assert!(!marker.exists());
}
