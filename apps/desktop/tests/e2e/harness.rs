//! Port of `$TS` `apps/desktop/e2e/harness.test.ts` (flow 01). One app per file; reset before each test.
//!
//! The mock-host test is ported in full. The three session tests need the clipboard, the shell/toast/sound logs and
//! extra windows, which the fakes of B-7 and later add, so they stay `#[ignore]` with their `$TS` names (E2E-REPORT).
//! `starts_the_app_connects_and_resets_between_tests` is Rust-only: it proves the client reaches the real app.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::OnceLock;
use sx_e2e_client::mock_http::{MockReply, MockServer};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file: the e2e build of the binary Cargo just built.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// One raw HTTP exchange with the mock host: the reply's status line and body.
fn fetch(server: &MockServer, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    // The request carries its body length so the host reads exactly the body
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, text.split("\r\n\r\n").nth(1).unwrap_or("").to_owned())
}

/// Covers: [F-APP-01] Rust-only: the client starts the real app, authenticates, and every test begins from a reset.
#[test]
fn starts_the_app_connects_and_resets_between_tests() {
    run_test(&APP, &options(), "harness", "starts_the_app", |s| {
        // 1. The app answers `ui.inspect` for its main window
        let tree = s.client.inspect("main")?;
        let ids = sx_e2e_client::screens::test_ids_in(&tree);
        assert!(
            ids.iter().any(|id| id == "s-main-root"),
            "main window tree: {ids:?}"
        );
        // 2. The engine is live: the catalog registered its commands
        let commands = sx_e2e_client::harness::command_ids(&mut s.client)?;
        assert!(commands.len() > 100, "{} commands", commands.len());
        // 3. A reset between tests leaves the app reachable and the personal folder in place
        s.reset()?;
        assert!(s.personal_folder.exists());
        sx_e2e_client::harness::when_idle(&mut s.client)
    })
    .unwrap();
}

/// Covers: [F-APP-01] reset() empties the clipboard and the logs
#[test]
#[ignore = "needs the clipboard and the shell, toast and sound logs (fakes of B-7 and later)"]
fn reset_empties_the_clipboard_and_the_logs() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-APP-01] starts each test from a reset app
#[test]
#[ignore = "needs the clipboard fake (B-7 and later)"]
fn starts_each_test_from_a_reset_app() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-APP-01] reset() closes extra windows but keeps the main one
#[test]
fn reset_closes_extra_windows_but_keeps_the_main_one() {
    run_test(&APP, &options(), "harness", "reset_closes_extra_windows", |s| {
        // 1. An editor window is open
        sx_e2e_client::harness::trigger_job(&mut s.client, "editor.open", serde_json::json!({}))?;
        sx_e2e_client::editor::wait_id(&mut s.client, "editor-start-new")?;
        // 2. A reset closes it
        s.reset()?;
        sx_e2e_client::editor::wait_no_id(&mut s.client, "editor-start-new")?;
        // 3. The main window stays
        let ids = sx_e2e_client::screens::test_ids_in(&s.client.inspect("main")?);
        assert!(
            ids.iter().any(|id| id == "s-main-root"),
            "main window gone: {ids:?}"
        );
        // 4. Nothing is left busy once the editor is gone
        sx_e2e_client::harness::when_idle(&mut s.client)
    })
    .unwrap();
}

/// Covers: [F-APP-01] records requests, answers from the script and resets
#[test]
fn records_requests_answers_from_the_script_and_resets() {
    let server = MockServer::start().unwrap();
    server.reply(
        "POST /upload",
        MockReply {
            status: 201,
            body: br#"{"url":"http://x/y"}"#.to_vec(),
            ..MockReply::default()
        },
    );
    // 1. A scripted route answers as told
    let (status, body) = fetch(&server, "POST", "/upload", "payload");
    assert_eq!((status, body.as_str()), (201, r#"{"url":"http://x/y"}"#));
    // 2. An unscripted route falls back to 200 {}
    assert_eq!(fetch(&server, "GET", "/other", "").0, 200);
    let received = server.received();
    let seen: Vec<String> = received
        .iter()
        .map(|r| format!("{} {}", r.method, r.url))
        .collect();
    assert_eq!(seen, ["POST /upload", "GET /other"]);
    assert_eq!(received[0].body, b"payload");
    // 3. Reset forgets both requests and scripts
    server.reset();
    assert!(server.received().is_empty());
    assert_eq!(fetch(&server, "POST", "/upload", "").0, 200);
}
