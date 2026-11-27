//! Tests of the E2E client against in-process stand-ins: the real control server, the mock host and temp folders.
//!
//! Covers: [R5-07b] `visual::difference_share` with the `$TS` thresholds, `png`, base64, the mock host and the client.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use sx_control::{Handler, Limits, Server};
use sx_e2e_client::harness::{screenshot_files, wait_for};
use sx_e2e_client::history_fixture::solid_png;
use sx_e2e_client::mock_http::{MockReply, MockServer};
use sx_e2e_client::png::{decode_png, fixture_pixel, pixel_at};
use sx_e2e_client::screens::{Theme, screen_root, test_ids_in};
use sx_e2e_client::visual::{Update, compare_baseline, difference_share, visual_os};
use sx_e2e_client::{Client, base64_decode};

/// Echoes the method; `fail` is an error.
struct Echo;

impl Handler for Echo {
    fn call(&self, method: &str, params: &Value) -> Result<Value, String> {
        // `fail` answers an error, anything else echoes the method and params
        if method == "fail" {
            return Err("it failed".to_owned());
        }
        Ok(json!({ "method": method, "params": params }))
    }
}

/// A folder under the temp folder, unique per test name.
fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sx-e2e-client-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn base64_round_trips_every_length() {
    // Lengths 0..=5 cover each padding case
    for len in 0..=5u8 {
        let bytes: Vec<u8> = (0..len).map(|i| i.wrapping_mul(97).wrapping_add(200)).collect();
        assert_eq!(base64_decode(&sx_control::base64(&bytes)).unwrap(), bytes);
    }
    // A character outside the alphabet is refused
    assert!(base64_decode("ab*d").is_err());
}

#[test]
fn identical_pictures_do_not_differ_and_sizes_decide_first() {
    let a = solid_png(10, 10, [10, 20, 30, 255]).unwrap();
    assert_eq!(difference_share(&a, &a).unwrap(), 0.0);
    // A different size is a full difference
    let b = solid_png(10, 11, [10, 20, 30, 255]).unwrap();
    assert_eq!(difference_share(&a, &b).unwrap(), 1.0);
}

#[test]
fn channel_tolerance_is_8_inclusive() {
    let base = solid_png(4, 4, [100, 100, 100, 255]).unwrap();
    // 8 apart is within the tolerance, 9 apart counts as different
    let near = solid_png(4, 4, [108, 100, 100, 255]).unwrap();
    let far = solid_png(4, 4, [109, 100, 100, 255]).unwrap();
    assert_eq!(difference_share(&base, &near).unwrap(), 0.0);
    assert_eq!(difference_share(&base, &far).unwrap(), 1.0);
}

#[test]
fn baseline_flow_missing_same_differs_and_update() {
    let root = temp("baseline");
    let one = solid_png(20, 20, [0, 0, 0, 255]).unwrap();
    let two = solid_png(20, 20, [255, 255, 255, 255]).unwrap();
    // 1. No baseline: fails; `Missing` writes it
    let missing = compare_baseline(&root, "macos", "s-x", Theme::Light, &one, Update::Off).unwrap();
    assert!(missing.unwrap().contains("No baseline"));
    assert_eq!(
        compare_baseline(&root, "macos", "s-x", Theme::Light, &one, Update::Missing).unwrap(),
        None
    );
    assert!(root.join("mac/s-x.light.png").exists());
    // 2. The same picture matches
    assert_eq!(
        compare_baseline(&root, "macos", "s-x", Theme::Light, &one, Update::Off).unwrap(),
        None
    );
    // 3. A different picture fails and keeps `.actual.png`; `Missing` does not overwrite
    let differs = compare_baseline(&root, "macos", "s-x", Theme::Light, &two, Update::Missing).unwrap();
    assert!(differs.unwrap().contains("100.00% of pixels"));
    assert!(root.join("mac/s-x.light.actual.png").exists());
    // 4. `All` overwrites it
    assert_eq!(
        compare_baseline(&root, "macos", "s-x", Theme::Light, &two, Update::All).unwrap(),
        None
    );
    assert_eq!(
        compare_baseline(&root, "macos", "s-x", Theme::Light, &two, Update::Off).unwrap(),
        None
    );
    assert_eq!(visual_os("windows"), "win");
    assert_eq!(visual_os("linux"), "linux");
    assert_eq!(Update::from_env(Some("all")), Update::All);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn png_pixels_and_fixture_colours() {
    let picture = decode_png(&solid_png(3, 2, [1, 2, 3, 4]).unwrap()).unwrap();
    assert_eq!(pixel_at(&picture, 2, 1).unwrap(), [1, 2, 3, 4]);
    // Outside the picture is an error, not a wrapped pixel
    assert!(pixel_at(&picture, 3, 0).is_err());
    assert_eq!(fixture_pixel(10, 20, 1), [30, 100, 150, 255]);
    // The channels wrap at 256 like the `$TS` generator
    assert_eq!(fixture_pixel(100, 100, 0), [44, 244, 50, 255]);
}

#[test]
fn screens_name_roots_and_list_ids() {
    assert_eq!(screen_root("S-SHELL-01"), "s-shell-01");
    let tree = json!({ "nodes": [{ "id": "s-a" }, { "id": "" }, { "role": "x" }, { "id": "s-b" }] });
    assert_eq!(test_ids_in(&tree), vec!["s-a", "s-b"]);
}

#[test]
fn client_authenticates_calls_and_reports_errors() {
    let server = Server::start(0, "secret".into(), Limits::default(), Arc::new(Echo)).unwrap();
    let port = server.addr().port();
    let mut client = Client::connect(port, "secret", Duration::from_secs(2)).unwrap();
    assert_eq!(client.call("hello", json!({"a": 1})).unwrap()["params"]["a"], 1);
    // An error reply carries its text and the connection stays usable
    assert_eq!(client.call("fail", json!({})).unwrap_err(), "it failed");
    assert!(client.call("again", json!({})).is_ok());
    // A wrong token never connects
    assert!(Client::connect(port, "wrong", Duration::from_secs(2)).is_err());
    // Nothing listens on a closed port: the retry gives up at the deadline
    drop(server);
    assert!(Client::connect(port, "secret", Duration::from_millis(300)).is_err());
}

#[test]
fn mock_host_records_scripts_sequences_and_resets() {
    let server = MockServer::start().unwrap();
    server.reply(
        "POST /upload",
        MockReply {
            status: 201,
            body: b"made".to_vec(),
            ..MockReply::default()
        },
    );
    server.reply_sequence(
        "GET /poll*",
        vec![
            MockReply {
                body: b"first".to_vec(),
                ..MockReply::default()
            },
            MockReply {
                body: b"last".to_vec(),
                ..MockReply::default()
            },
        ],
    );
    let ask = |request: &str| -> String {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        out
    };
    let post = ask("POST /upload HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc");
    assert!(post.starts_with("HTTP/1.1 201") && post.ends_with("made"));
    // The sequence answers in turn and repeats the last reply
    assert!(ask("GET /poll?x=1 HTTP/1.1\r\n\r\n").ends_with("first"));
    assert!(ask("GET /poll?x=2 HTTP/1.1\r\n\r\n").ends_with("last"));
    assert!(ask("GET /poll?x=3 HTTP/1.1\r\n\r\n").ends_with("last"));
    // Unscripted requests get the empty JSON object
    assert!(ask("GET /nothing HTTP/1.1\r\n\r\n").ends_with("{}"));
    let received = server.received();
    assert_eq!(
        (received[0].method.as_str(), received[0].body.as_slice()),
        ("POST", b"abc".as_slice())
    );
    assert_eq!(received.len(), 5);
    server.reset();
    assert!(server.received().is_empty());
}

#[test]
fn wait_for_returns_the_value_or_times_out() {
    let mut calls = 0;
    // The condition is true on the third poll
    let found = wait_for(Duration::from_secs(2), "third call", || {
        calls += 1;
        (calls == 3).then_some(calls)
    });
    assert_eq!(found, Ok(3));
    assert_eq!(
        wait_for::<()>(Duration::from_millis(120), "never", || None),
        Err("Timed out waiting for never".to_owned())
    );
}

#[test]
fn screenshot_files_finds_images_in_nested_folders_only() {
    let personal = temp("shots");
    let nested = personal.join("Screenshots/2026-01");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("a.PNG"), b"x").unwrap();
    std::fs::write(nested.join("note.txt"), b"x").unwrap();
    std::fs::write(personal.join("outside.png"), b"x").unwrap();
    // Only images below Screenshots count
    assert_eq!(screenshot_files(&personal), vec![nested.join("a.PNG")]);
    // A missing folder is empty
    assert!(screenshot_files(&personal.join("none")).is_empty());
    let _ = std::fs::remove_dir_all(personal);
}
