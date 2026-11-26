//! RS5 spike (R0-14): eframe app with two viewports, a TCP control channel that bridges into the UI thread through
//! an egui `Plugin`, `ui.inspect` from the AccessKit tree, `ui.clickId` as injected egui events, `ui.screenshot`
//! through `ViewportCommand::Screenshot`, and settled detection.

use eframe::egui::{self, accesskit};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// State the UI mutates and `state.get` reads (the "intents" side of the bridge).
#[derive(Default)]
struct AppState {
    counter: u64,
    text: String,
    second_clicks: u64,
}

/// Events queued by the control thread for one viewport, consumed in that viewport's `input_hook`.
struct Inject {
    viewport: egui::ViewportId,
    events: Vec<egui::Event>,
}

/// Everything shared between the control threads and the UI thread.
#[derive(Default)]
struct Shared {
    ctx: OnceLock<egui::Context>,
    inject: Mutex<Vec<Inject>>,
    // Latest full AccessKit node list per viewport (egui sends the whole tree each pass).
    tree: Mutex<HashMap<egui::ViewportId, Vec<(accesskit::NodeId, accesskit::Node)>>>,
    // Repaint delay each viewport asked for in the most recent pass; ZERO means "busy".
    delays: Mutex<HashMap<egui::ViewportId, Duration>>,
    passes: AtomicU64,
    pending_screenshots: AtomicU64,
    app: Mutex<AppState>,
}

fn second_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("second")
}

fn viewport_by_name(name: &str) -> Option<egui::ViewportId> {
    match name {
        "root" => Some(egui::ViewportId::ROOT),
        "second" => Some(second_id()),
        _ => None,
    }
}

/// The plugin is the bridge: it sees every pass's input (to inject events) and output (to read the AccessKit tree).
struct Bridge {
    shared: Arc<Shared>,
    // Viewport whose pass is running; passes of different viewports run one after the other on the UI thread.
    current: egui::ViewportId,
}

impl egui::Plugin for Bridge {
    fn debug_name(&self) -> &'static str {
        "rs5-bridge"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        self.current = input.viewport_id;
        // Take only the injections addressed to the viewport that is about to run.
        let mut queue = self.shared.inject.lock().unwrap();
        let mut keep = Vec::new();
        for job in queue.drain(..) {
            if job.viewport == input.viewport_id {
                input.events.extend(job.events);
            } else {
                keep.push(job);
            }
        }
        *queue = keep;
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        // Keep the newest tree of the viewport that just ran.
        if let Some(update) = &output.platform_output.accesskit_update {
            self.shared.tree.lock().unwrap().insert(self.current, update.nodes.clone());
        }
        // Remember what every viewport asked for, to detect "settled".
        let mut delays = self.shared.delays.lock().unwrap();
        for (id, out) in &output.viewport_output {
            delays.insert(*id, out.repaint_delay);
        }
        self.shared.passes.fetch_add(1, Ordering::SeqCst);
    }
}

struct App {
    shared: Arc<Shared>,
}

/// Draws the content of either viewport; both go through here so the accessibility tree has stable labels.
fn draw(ui: &mut egui::Ui, shared: &Shared, second: bool) {
    let mut state = shared.app.lock().unwrap();
    if second {
        ui.heading("Second viewport");
        if ui.button("Open sesame").clicked() {
            state.second_clicks += 1;
        }
        ui.label(format!("second clicks: {}", state.second_clicks));
    } else {
        ui.heading("Control channel spike");
        if ui.button("Increment").clicked() {
            state.counter += 1;
        }
        ui.label(format!("counter: {}", state.counter));
        ui.add(egui::TextEdit::singleline(&mut state.text).hint_text("type here"));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Declare the second viewport every pass (deferred: it keeps its own pass cycle).
        let shared = self.shared.clone();
        ui.ctx().show_viewport_deferred(
            second_id(),
            egui::ViewportBuilder::default()
                .with_title("rs5 second")
                .with_inner_size([320.0, 160.0])
                .with_position([620.0, 80.0]),
            move |ui, _class| {
                egui::CentralPanel::default().show(ui, |ui| draw(ui, &shared, true));
            },
        );
        egui::CentralPanel::default().show(ui, |ui| draw(ui, &self.shared, false));
    }
}

/// Flattens an AccessKit node into the JSON the client sees.
fn node_json(id: &accesskit::NodeId, node: &accesskit::Node) -> Value {
    let rect = node.bounds().map(|r| json!([r.x0, r.y0, r.x1, r.y1]));
    json!({
        "id": id.0,
        "role": format!("{:?}", node.role()),
        "label": node.label(),
        "value": node.value(),
        "bounds": rect,
        "children": node.children().iter().map(|c| c.0).collect::<Vec<_>>(),
    })
}

/// Blocks until every viewport is idle (asks for no near repaint), no injection or screenshot is pending, and the
/// pass counter has been still for two polls; returns the passes seen and whether it settled before the timeout.
fn settle(shared: &Shared, timeout: Duration) -> (u64, bool) {
    let start = Instant::now();
    let mut last = shared.passes.load(Ordering::SeqCst);
    let mut calm = 0;
    while start.elapsed() < timeout {
        std::thread::sleep(Duration::from_millis(5));
        let now = shared.passes.load(Ordering::SeqCst);
        let idle = shared.inject.lock().unwrap().is_empty()
            && shared.pending_screenshots.load(Ordering::SeqCst) == 0
            && shared.delays.lock().unwrap().values().all(|d| *d > Duration::from_millis(100));
        // Two consecutive still polls with idle repaint delays count as settled.
        if now == last && idle {
            calm += 1;
            if calm >= 2 {
                return (now, true);
            }
        } else {
            calm = 0;
        }
        last = now;
    }
    (last, false)
}

/// Waits for `passes` to move past `from`, so a following inspect sees the effect of an injection.
fn wait_pass(shared: &Shared, from: u64) {
    let start = Instant::now();
    while shared.passes.load(Ordering::SeqCst) <= from && start.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Handles one request on the control thread; every UI effect goes through the bridge.
fn handle(shared: &Arc<Shared>, method: &str, params: &Value) -> Result<Value, String> {
    let ctx = shared.ctx.get().ok_or("ui not ready")?.clone();
    let viewport = viewport_by_name(params["viewport"].as_str().unwrap_or("root")).ok_or("unknown viewport")?;
    match method {
        "ping" => Ok(json!("pong")),
        "state.get" => {
            let s = shared.app.lock().unwrap();
            Ok(json!({"counter": s.counter, "text": s.text, "second_clicks": s.second_clicks,
                "passes": shared.passes.load(Ordering::SeqCst)}))
        }
        "ui.inspect" => {
            let tree = shared.tree.lock().unwrap();
            let nodes = tree.get(&viewport).ok_or("no tree yet")?;
            Ok(Value::Array(nodes.iter().map(|(i, n)| node_json(i, n)).collect()))
        }
        "ui.clickId" | "ui.typeText" => {
            // Find the node by label (or numeric id) and aim at the centre of its bounds.
            let want_label = params["label"].as_str();
            let want_id = params["id"].as_u64();
            let pos = {
                let tree = shared.tree.lock().unwrap();
                let nodes = tree.get(&viewport).ok_or("no tree yet")?;
                let hit = nodes
                    .iter()
                    .find(|(id, n)| want_id == Some(id.0) || (want_label.is_some() && n.label() == want_label));
                let (_, node) = hit.ok_or("no such node")?;
                let r = node.bounds().ok_or("node has no bounds")?;
                egui::pos2(((r.x0 + r.x1) / 2.0) as f32, ((r.y0 + r.y1) / 2.0) as f32)
            };
            let from = shared.passes.load(Ordering::SeqCst);
            let mut events = vec![egui::Event::PointerMoved(pos)];
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            events.push(button(true));
            events.push(button(false));
            shared.inject.lock().unwrap().push(Inject { viewport, events });
            let t0 = Instant::now();
            ctx.request_repaint_of(viewport);
            wait_pass(shared, from);
            let first_pass_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let (mut passes, mut settled) = settle(shared, Duration::from_secs(2));
            // Text goes in after the click settled, because focus only takes effect on the following pass.
            if method == "ui.typeText" {
                let text = params["text"].as_str().unwrap_or("").to_owned();
                shared.inject.lock().unwrap().push(Inject { viewport, events: vec![egui::Event::Text(text)] });
                ctx.request_repaint_of(viewport);
                wait_pass(shared, passes);
                (passes, settled) = settle(shared, Duration::from_secs(2));
            }
            Ok(json!({"passes": passes, "settled": settled, "first_pass_ms": first_pass_ms}))
        }
        "ui.settle" => {
            let (passes, settled) = settle(shared, Duration::from_secs(2));
            Ok(json!({"passes": passes, "settled": settled}))
        }
        "ui.screenshot" => {
            let path = params["path"].as_str().ok_or("path required")?.to_owned();
            let (tx, rx) = mpsc::channel();
            shared.pending_screenshots.fetch_add(1, Ordering::SeqCst);
            ctx.send_viewport_cmd_to(
                viewport,
                egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let _ = tx.send(img);
                })),
            );
            // The pixel read-back completes during a later frame, so keep the viewport repainting until it arrives.
            let deadline = Instant::now() + Duration::from_secs(5);
            let img = loop {
                match rx.recv_timeout(Duration::from_millis(5)) {
                    Ok(img) => break Ok(img),
                    Err(_) if Instant::now() < deadline => ctx.request_repaint_of(viewport),
                    Err(e) => break Err(format!("screenshot timed out: {e}")),
                }
            };
            shared.pending_screenshots.fetch_sub(1, Ordering::SeqCst);
            let img = img?;
            let [w, h] = img.size;
            // Convert to a flat RGBA buffer for the PNG encoder.
            let rgba: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
            image::save_buffer(&path, &rgba, w as u32, h as u32, image::ColorType::Rgba8).map_err(|e| e.to_string())?;
            let non_uniform = img.pixels.iter().any(|p| *p != img.pixels[0]);
            Ok(json!({"path": path, "width": w, "height": h, "non_uniform": non_uniform}))
        }
        other => Err(format!("unknown method {other}")),
    }
}

/// One connection: newline-delimited JSON requests `{id, method, params}` answered with `{id, result|error}`.
fn serve(shared: Arc<Shared>, stream: TcpStream) {
    let mut writer = stream.try_clone().expect("clone stream");
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => {
                let id = req["id"].clone();
                match handle(&shared, req["method"].as_str().unwrap_or(""), &req["params"]) {
                    Ok(result) => json!({"id": id, "result": result}),
                    Err(error) => json!({"id": id, "error": error}),
                }
            }
            Err(e) => json!({"id": null, "error": e.to_string()}),
        };
        if writeln!(writer, "{reply}").is_err() {
            return;
        }
    }
}

fn main() -> eframe::Result {
    // The port comes from the first argument; 0 lets the OS choose and the chosen one is printed.
    let port: u16 = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(47631);
    let shared = Arc::new(Shared::default());
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("bind control port");
    println!("control listening on {}", listener.local_addr().unwrap());
    let accept_shared = shared.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let s = accept_shared.clone();
            std::thread::spawn(move || serve(s, stream));
        }
    });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([480.0, 240.0]).with_position([80.0, 80.0]),
        ..Default::default()
    };
    let app_shared = shared.clone();
    eframe::run_native(
        "rs5-control",
        options,
        Box::new(move |cc| {
            // Register the bridge and force AccessKit output without a screen reader attached.
            cc.egui_ctx.enable_accesskit();
            cc.egui_ctx.add_plugin(Bridge { shared: app_shared.clone(), current: egui::ViewportId::ROOT });
            let _ = app_shared.ctx.set(cc.egui_ctx.clone());
            Ok(Box::new(App { shared: app_shared }))
        }),
    )
}
