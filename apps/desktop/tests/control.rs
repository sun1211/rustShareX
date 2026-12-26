//! The real app with its control channel: start the binary, authenticate, inspect the `main` window, quit.
//!
//! Covers: [R5-07a] live `ui.inspect` of the running app, `app.quit` exits 0, and no listener without the variables.
//! Needs a window system (a desktop session), like every E2E run.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A port that was free a moment ago.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Starts the app in a sandbox with the given control variables.
fn spawn(port: Option<u16>, token: Option<&str>) -> Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"));
    command
        .args(["-sandbox", "-multi"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Each variable is set only when given
    if let Some(port) = port {
        command.env("SHAREX_CONTROL_PORT", port.to_string());
    }
    // Set only the variables that were given
    if let Some(token) = token {
        command.env("SHAREX_CONTROL_TOKEN", token);
    }
    command.spawn().expect("start the app")
}

/// Connects once the app listens, waiting up to 30 s.
fn connect(port: u16) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(30);
    // Retry until the app listens or the deadline passes
    loop {
        // The window system takes a moment to come up
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => return stream,
            Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            Err(error) => panic!("the app never listened: {error}"),
        }
    }
}

/// One request and its reply.
fn call(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>, method: &str, params: Value) -> Value {
    writeln!(stream, "{}", json!({"id": 1, "method": method, "params": params})).unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn the_running_app_answers_auth_inspect_and_quits_with_code_zero() {
    let port = free_port();
    let mut app = spawn(Some(port), Some("t"));
    let mut stream = connect(port);
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    // Authenticate, then wait for the first frame to settle
    assert_eq!(
        call(&mut stream, &mut reader, "auth", json!({"token": "t"}))["result"],
        json!("authenticated")
    );
    assert_eq!(
        call(&mut stream, &mut reader, "app.settle", json!({}))["result"],
        json!("ok")
    );
    // The main window's tree has the stable root id
    let tree = call(
        &mut stream,
        &mut reader,
        "ui.inspect",
        json!({"viewport": "main"}),
    );
    let nodes = tree["result"]["nodes"].as_array().expect("nodes");
    assert!(nodes.iter().any(|n| n["id"] == json!("s-main-root")), "{tree}");
    // The catalog answers through the engine bridge
    let commands = call(&mut stream, &mut reader, "engine.commands", json!({}));
    assert!(
        commands["result"].as_array().is_some_and(|c| c.len() > 100),
        "{commands}"
    );
    // Quit ends the process with exit code 0
    assert_eq!(
        call(&mut stream, &mut reader, "app.quit", json!({}))["result"],
        json!({})
    );
    let status = app.wait().expect("exit");
    assert_eq!(status.code(), Some(0));
}

#[test]
fn a_port_without_a_token_opens_nothing() {
    let port = free_port();
    // The port alone is not enough: the token is missing
    let mut app = spawn(Some(port), None);
    std::thread::sleep(Duration::from_secs(3));
    let refused = TcpStream::connect(("127.0.0.1", port)).is_err();
    let _ = app.kill();
    let _ = app.wait();
    assert!(refused);
}

/// Whether a process still exists (`kill -0` sends no signal).
#[cfg(unix)]
fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// An app whose launching process exits without closing it ends itself (the leak of a never-dropped test session).
#[cfg(unix)]
#[test]
fn the_app_ends_when_its_launcher_exits_without_closing_it() {
    // The shell is the launcher: it names itself as the parent, starts the app in the background and exits.
    let script = format!(
        "SHAREX_E2E_PARENT_PID=$$ SHAREX_CONTROL_PORT={} SHAREX_CONTROL_TOKEN=orphan {} -sandbox -multi >/dev/null 2>&1 & echo $!",
        free_port(),
        env!("CARGO_BIN_EXE_sharex-desktop"),
    );
    let output = Command::new("sh").args(["-c", &script]).output().unwrap();
    let pid = String::from_utf8(output.stdout).unwrap().trim().to_owned();
    assert!(!pid.is_empty(), "the shell printed no pid");
    let deadline = Instant::now() + Duration::from_secs(15);
    // Wait for the watcher to notice the launcher is gone.
    while alive(&pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    let still_alive = alive(&pid);
    // A survivor would leak: stop it by pid before failing.
    if still_alive {
        let _ = Command::new("kill").arg(&pid).status();
    }
    assert!(!still_alive, "the app outlived its launcher");
}
