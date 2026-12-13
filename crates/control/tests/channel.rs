//! The control channel end to end: a real server on a loopback port, a raw TCP client, a real egui pass loop.
//!
//! Covers: [R5-07a] negative cases of App. D §2 (no token, wrong token, oversized line, unknown method, unknown id,
//! settle timeout) and the live bridge (inspect, click by stable id, text, engine calls from another thread).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use eframe::egui;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_control::{ControlConfig, EngineHost, EngineQueue, Limits, Router, Server, UiBridge, base64};

const TOKEN: &str = "secret";

/// An engine host with a fixed command, a settable busy list and a log of executed commands.
#[derive(Default)]
struct FakeHost {
    busy: Arc<Mutex<Vec<String>>>,
    executed: Arc<Mutex<Vec<(String, Value)>>>,
}

impl EngineHost for FakeHost {
    fn commands(&self) -> Value {
        json!([{"id": "demo.run"}])
    }
    fn execute(&mut self, id: &str, params: Value) -> Result<Value, String> {
        // Only `demo.run` exists
        if id != "demo.run" {
            return Err(format!("unknown command {id}"));
        }
        self.executed.lock().unwrap().push((id.to_owned(), params));
        Ok(json!({"ran": true}))
    }
    fn inspect(&self, _feature: Option<&str>, _since: Option<u64>) -> Value {
        json!({"version": 1})
    }
    fn busy(&self) -> Vec<String> {
        self.busy.lock().unwrap().clone()
    }
}

/// A running app stand-in: server, frame loop thread and handles to what the tests check.
struct Rig {
    server: Server,
    stop: Arc<AtomicBool>,
    clicks: Arc<AtomicU32>,
    text: Arc<Mutex<String>>,
    quit: Arc<Mutex<Option<bool>>>,
    busy: Arc<Mutex<Vec<String>>>,
    executed: Arc<Mutex<Vec<(String, Value)>>>,
    /// Every viewport command that left a pass, after the bridge's own output hook ran (so a dropped one is absent).
    commands: Arc<Mutex<Vec<(egui::ViewportId, egui::ViewportCommand)>>>,
}

impl Rig {
    fn start(limits: Limits) -> Self {
        Self::start_with_window(limits, None)
    }

    /// Like `start`, with a second window the frame loop shows and the bridge knows by `window` (a viewer, a dialog).
    fn start_with_window(limits: Limits, window: Option<&'static str>) -> Self {
        let ctx = egui::Context::default();
        // Like a real event loop, a frame runs only after a repaint request
        let wanted = Arc::new(Mutex::new(Some(Instant::now())));
        let wanted_at = Arc::clone(&wanted);
        ctx.set_request_repaint_callback(move |info| {
            let at = Instant::now() + info.delay;
            let mut slot = wanted_at.lock().unwrap();
            // The earliest request wins
            *slot = Some(slot.map_or(at, |old| old.min(at)));
        });
        let ui = UiBridge::new();
        ui.install(&ctx);
        // A window the shell would name: the protocol can address it by `window`
        if let Some(name) = window {
            ui.name_viewport(name);
        }
        let wake_ctx = ctx.clone();
        let queue = EngineQueue::new(Arc::new(move || wake_ctx.request_repaint()));
        let quit = Arc::new(Mutex::new(None));
        let quit_slot = Arc::clone(&quit);
        let router = Router::new(
            ui,
            Arc::clone(&queue),
            Arc::new(move |force| *quit_slot.lock().unwrap() = Some(force)),
        );
        let server = Server::start(0, TOKEN.to_owned(), limits, Arc::new(router)).expect("server");
        let host = FakeHost::default();
        let (busy, executed) = (Arc::clone(&host.busy), Arc::clone(&host.executed));
        let stop = Arc::new(AtomicBool::new(false));
        let clicks = Arc::new(AtomicU32::new(0));
        let text = Arc::new(Mutex::new(String::new()));
        let (loop_stop, loop_clicks, loop_text) = (Arc::clone(&stop), Arc::clone(&clicks), Arc::clone(&text));
        let commands = Arc::new(Mutex::new(Vec::new()));
        let loop_commands = Arc::clone(&commands);
        // The frame loop: pump the engine queue, run one pass, repeat until stopped
        std::thread::spawn(move || {
            let mut host = host;
            let mut time = 0.0;
            // Frame loop until the test ends
            while !loop_stop.load(Ordering::SeqCst) {
                queue.pump(&mut host);
                // Idle: wait for the next request instead of drawing
                let due = wanted.lock().unwrap().is_some_and(|at| at <= Instant::now());
                // Draw only when a repaint is due
                if !due {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }
                *wanted.lock().unwrap() = None;
                time += 0.01;
                let input = egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 300.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let button = ui.button("Increment");
                    let _ = ui.ctx().accesskit_node_builder(button.id, |n| {
                        n.set_author_id("s-test-increment".to_owned())
                    });
                    // A click on the button counts
                    if button.clicked() {
                        loop_clicks.fetch_add(1, Ordering::SeqCst);
                    }
                    let mut buffer = loop_text.lock().unwrap().clone();
                    let edit = ui.text_edit_singleline(&mut buffer);
                    let _ = ui
                        .ctx()
                        .accesskit_node_builder(edit.id, |n| n.set_author_id("s-test-input".to_owned()));
                    *loop_text.lock().unwrap() = buffer;
                    // The second window is on screen every pass, like an open viewer
                    if let Some(name) = window {
                        ui.ctx().show_viewport_deferred(
                            egui::ViewportId::from_hash_of(name),
                            egui::ViewportBuilder::default(),
                            |_ui, _class| {},
                        );
                    }
                });
                // What the pass asks of the OS windows, as eframe would receive it
                for (id, viewport) in &output.viewport_output {
                    loop_commands
                        .lock()
                        .unwrap()
                        .extend(viewport.commands.iter().map(|command| (*id, command.clone())));
                }
                output.textures_delta.clear();
            }
        });
        Self {
            server,
            stop,
            clicks,
            text,
            quit,
            busy,
            executed,
            commands,
        }
    }

    /// The viewports that were asked for the OS focus so far, in order.
    fn focus_requests(&self) -> Vec<egui::ViewportId> {
        self.commands
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, command)| matches!(command, egui::ViewportCommand::Focus))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Connects and authenticates.
    fn client(&self) -> Client {
        let mut client = Client::connect(self);
        assert_eq!(
            client.call("auth", json!({"token": TOKEN})),
            Ok(json!("authenticated"))
        );
        client
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// A line-based client.
struct Client {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next: u64,
}

impl Client {
    fn connect(rig: &Rig) -> Self {
        let stream = TcpStream::connect(rig.server.addr()).expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        Self {
            writer: stream.try_clone().unwrap(),
            reader: BufReader::new(stream),
            next: 1,
        }
    }

    /// Sends one raw line and reads one reply line; `None` when the server closed the connection.
    fn raw(&mut self, line: &str) -> Option<Value> {
        self.writer.write_all(line.as_bytes()).ok()?;
        self.writer.write_all(b"\n").ok()?;
        self.read()
    }

    fn read(&mut self) -> Option<Value> {
        let mut reply = String::new();
        // Zero bytes read means the server closed the connection
        if self.reader.read_line(&mut reply).ok()? == 0 {
            return None;
        }
        serde_json::from_str(&reply).ok()
    }

    /// A request answered with its result or error text.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let line = json!({"id": self.next, "method": method, "params": params}).to_string();
        let reply = self.raw(&line).ok_or("connection closed")?;
        // The reply carries the id of its request
        assert_eq!(reply["id"], json!(self.next));
        // An error reply or a result
        match reply.get("error") {
            Some(error) => Err(error.as_str().unwrap_or_default().to_owned()),
            None => Ok(reply["result"].clone()),
        }
    }

    /// Whether the server has closed the connection.
    fn closed(&mut self) -> bool {
        let mut byte = [0u8; 1];
        matches!(self.reader.read(&mut byte), Ok(0) | Err(_))
    }
}

#[test]
fn without_a_token_nothing_listens() {
    // No variables: no config, so the app never binds
    let none = ControlConfig::from_env(&|_| None);
    assert_eq!(none, None);
    // A port nobody listens on refuses connections
    let free = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    assert!(TcpStream::connect(free).is_err());
}

#[test]
fn a_wrong_token_closes_the_connection() {
    let rig = Rig::start(Limits::default());
    let mut client = Client::connect(&rig);
    // The refusal is an error reply, then the connection closes
    assert_eq!(
        client.call("auth", json!({"token": "nope"})),
        Err("unauthorized".to_owned())
    );
    assert!(client.closed());
}

#[test]
fn a_first_request_other_than_auth_closes_the_connection() {
    let rig = Rig::start(Limits::default());
    let mut client = Client::connect(&rig);
    // Even a valid method is refused before authentication
    assert_eq!(
        client.call("engine.commands", json!({})),
        Err("unauthorized".to_owned())
    );
    assert!(client.closed());
}

#[test]
fn a_line_over_one_mib_is_refused_and_the_channel_stays_alive() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    // One byte over the limit
    let big = "x".repeat(1024 * 1024 + 1);
    let reply = client.raw(&big).expect("refusal reply");
    assert_eq!(reply["error"], json!("line too long"));
    // The next request on the same connection still works
    assert_eq!(
        client.call("engine.commands", json!({})),
        Ok(json!([{"id": "demo.run"}]))
    );
}

#[test]
fn a_line_of_exactly_one_mib_is_accepted_as_a_line() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    // Padding inside a JSON string keeps the line valid; the total is the limit exactly
    let prefix = r#"{"id":9,"method":"engine.commands","params":{"pad":""#;
    let suffix = r#""}}"#;
    let pad = "x".repeat(1024 * 1024 - prefix.len() - suffix.len());
    let reply = client.raw(&format!("{prefix}{pad}{suffix}")).expect("reply");
    assert_eq!(reply["result"], json!([{"id": "demo.run"}]));
}

#[test]
fn bad_json_and_unknown_methods_give_errors_and_keep_the_channel() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    // Not JSON
    let reply = client.raw("{not json").expect("reply");
    assert!(reply["error"].as_str().unwrap().starts_with("bad json"));
    // An unknown method names itself
    assert_eq!(
        client.call("nope.nothing", json!({})),
        Err("unknown method nope.nothing".to_owned())
    );
    // The channel is alive
    assert_eq!(
        client.call("engine.commands", json!({})),
        Ok(json!([{"id": "demo.run"}]))
    );
}

#[test]
fn an_idle_connection_is_closed() {
    let rig = Rig::start(Limits {
        max_line: 1024,
        idle: Duration::from_millis(150),
    });
    let mut client = rig.client();
    // Silence longer than the limit: the server says so and closes
    let reply = client.read().expect("idle notice");
    assert_eq!(reply["error"], json!("idle timeout"));
    assert!(client.closed());
}

#[test]
fn engine_calls_run_on_the_ui_thread_and_come_back() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    // A command runs with its params
    assert_eq!(
        client.call("engine.execute", json!({"id": "demo.run", "params": {"a": 1}})),
        Ok(json!({"ran": true}))
    );
    assert_eq!(
        rig.executed.lock().unwrap().as_slice(),
        &[("demo.run".to_owned(), json!({"a": 1}))]
    );
    // A host error is the reply's error
    assert_eq!(
        client.call("engine.execute", json!({"id": "other"})),
        Err("unknown command other".to_owned())
    );
    // State comes from the host too
    assert_eq!(client.call("state.inspect", json!({})), Ok(json!({"version": 1})));
}

#[test]
fn ui_inspect_lists_widgets_by_stable_id() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    client.call("app.settle", json!({})).expect("settle");
    let tree = client.call("ui.inspect", json!({})).expect("inspect");
    // The annotated button is in the tree with its role and label
    let nodes = tree["nodes"].as_array().unwrap();
    let button = nodes
        .iter()
        .find(|n| n["id"] == json!("s-test-increment"))
        .expect("button node");
    assert_eq!(button["label"], json!("Increment"));
    assert_eq!(button["enabled"], json!(true));
    assert!(tree["frame"].as_u64().unwrap() > 0);
}

#[test]
fn clicking_by_id_and_by_text_reaches_the_widget() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    client.call("app.settle", json!({})).expect("settle");
    // By stable id, then by label
    assert_eq!(
        client.call("ui.clickId", json!({"id": "s-test-increment"})),
        Ok(json!("queued"))
    );
    assert_eq!(
        client.call("ui.clickText", json!({"text": "Increment"})),
        Ok(json!("queued"))
    );
    client.call("app.settle", json!({})).expect("settle");
    assert_eq!(rig.clicks.load(Ordering::SeqCst), 2);
}

#[test]
fn hovering_and_blurring_queue_input_without_clicking() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    client.call("app.settle", json!({})).expect("settle");
    // A hover by id and by point, and a focus loss, are accepted
    assert_eq!(
        client.call("ui.hoverId", json!({"id": "s-test-increment"})),
        Ok(json!("queued"))
    );
    assert_eq!(
        client.call("ui.hover", json!({"x": 5.0, "y": 5.0})),
        Ok(json!("queued"))
    );
    assert_eq!(client.call("ui.blur", json!({})), Ok(json!("queued")));
    client.call("app.settle", json!({})).expect("settle");
    // None of them pressed the button
    assert_eq!(rig.clicks.load(Ordering::SeqCst), 0);
    // An unknown id is an error, never a silent success
    assert!(client.call("ui.hoverId", json!({"id": "s-missing"})).is_err());
}

/// Covers: [FS-14-13] `ui.focus` (docs/control-protocol.md) brings a window to the front: it answers `"queued"` and
/// asks the OS to focus the named window (default `main`) and no other; an unknown window is refused.
#[test]
fn ui_focus_asks_the_os_to_focus_the_named_window_and_no_other() {
    let rig = Rig::start_with_window(Limits::default(), Some("viewer"));
    let mut client = rig.client();
    client.call("app.settle", json!({})).expect("settle");
    let viewer = egui::ViewportId::from_hash_of("viewer");
    // 1. Nothing has asked for the OS focus yet (the bridge also drops the app's own requests)
    assert_eq!(rig.focus_requests(), Vec::<egui::ViewportId>::new());
    // 2. Without `viewport` the main window is the target
    assert_eq!(client.call("ui.focus", json!({})), Ok(json!("queued")));
    client.call("app.settle", json!({})).expect("settle");
    assert_eq!(rig.focus_requests(), vec![egui::ViewportId::ROOT]);
    // 3. A named window is the target, and the main window is not asked again
    assert_eq!(
        client.call("ui.focus", json!({"viewport": "viewer"})),
        Ok(json!("queued"))
    );
    client.call("app.settle", json!({})).expect("settle");
    assert_eq!(rig.focus_requests(), vec![egui::ViewportId::ROOT, viewer]);
    // 4. A window nobody named is refused with its name, and nothing is queued for it
    let error = client.call("ui.focus", json!({"viewport": "ghost"})).unwrap_err();
    assert!(
        error.contains("unknown viewport") && error.contains("ghost"),
        "{error}"
    );
    client.call("app.settle", json!({})).expect("settle");
    assert_eq!(rig.focus_requests().len(), 2, "{:?}", rig.focus_requests());
}

#[test]
fn typing_goes_to_the_focused_field() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    client.call("app.settle", json!({})).expect("settle");
    // The id focuses the field first, then the text goes in
    assert_eq!(
        client.call("ui.text", json!({"id": "s-test-input", "text": "hello"})),
        Ok(json!("queued"))
    );
    client.call("app.settle", json!({})).expect("settle");
    assert_eq!(rig.text.lock().unwrap().as_str(), "hello");
}

#[test]
fn clicking_an_unknown_id_names_it() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    client.call("app.settle", json!({})).expect("settle");
    let error = client.call("ui.clickId", json!({"id": "s-missing"})).unwrap_err();
    assert!(error.contains("s-missing"), "{error}");
    // An unknown viewport is refused too
    let error = client
        .call("ui.inspect", json!({"viewport": "ghost"}))
        .unwrap_err();
    assert!(error.contains("ghost"), "{error}");
}

#[test]
fn settle_times_out_and_lists_what_is_busy() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    rig.busy.lock().unwrap().push("jobs".to_owned());
    let error = client.call("app.settle", json!({"timeout_ms": 200})).unwrap_err();
    assert!(error.contains("still busy") && error.contains("jobs"), "{error}");
    // Once idle it settles
    rig.busy.lock().unwrap().clear();
    assert_eq!(
        client.call("app.settle", json!({"timeout_ms": 5000})),
        Ok(json!("ok"))
    );
}

#[test]
fn quit_calls_the_app_and_unbuilt_fakes_say_so() {
    let rig = Rig::start(Limits::default());
    let mut client = rig.client();
    // Force flag travels to the app
    assert_eq!(client.call("app.quit", json!({"force": true})), Ok(json!({})));
    assert_eq!(*rig.quit.lock().unwrap(), Some(true));
    // A fake that is not built is an explicit error, not a silent success
    let error = client
        .call("platform.fake.clock.advance", json!({"ms": 1}))
        .unwrap_err();
    assert!(error.starts_with("unsupported"), "{error}");
}

#[test]
fn base64_helper_is_public_for_the_client() {
    // The screenshot reply uses it
    assert_eq!(base64(b"ShareX"), "U2hhcmVY");
}
