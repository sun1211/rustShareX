//! RS5 client: connects to the control channel, runs the scenario and measures round-trip times.
//! Usage: rs5_client [port] [out_dir]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Instant;

struct Conn {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next: u64,
}

impl Conn {
    /// Sends one request and returns `(result, round-trip ms)`; an error reply panics so the run fails loudly.
    fn call(&mut self, method: &str, params: Value) -> (Value, f64) {
        self.next += 1;
        let req = json!({"id": self.next, "method": method, "params": params});
        let t = Instant::now();
        writeln!(self.writer, "{req}").unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert!(reply["error"].is_null(), "{method} failed: {}", reply["error"]);
        (reply["result"].clone(), ms)
    }
}

/// Median, p95 and max of a sample set, in ms.
fn stats(mut v: Vec<f64>) -> String {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
    format!("n={} median={:.2} ms p95={:.2} ms max={:.2} ms", v.len(), p(0.5), p(0.95), v[v.len() - 1])
}

fn main() {
    let port = std::env::args().nth(1).unwrap_or_else(|| "47631".into());
    let out = std::env::args().nth(2).unwrap_or_else(|| ".".into());
    let stream = TcpStream::connect(format!("127.0.0.1:{port}")).expect("connect");
    stream.set_nodelay(true).unwrap();
    let mut c = Conn { reader: BufReader::new(stream.try_clone().unwrap()), writer: stream, next: 0 };
    let mut failures = 0;
    let mut check = |name: &str, ok: bool, detail: String| {
        println!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            failures += 1;
        }
    };

    // ping x200: pure channel cost without touching the UI.
    let ping: Vec<f64> = (0..200).map(|_| c.call("ping", json!({})).1).collect();
    println!("ping        {}", stats(ping));

    // ui.inspect on both viewports.
    let (tree, _) = c.call("ui.inspect", json!({"viewport": "root"}));
    let labels: Vec<String> = tree.as_array().unwrap().iter().filter_map(|n| n["label"].as_str().map(String::from)).collect();
    println!("root nodes={} labels={labels:?}", tree.as_array().unwrap().len());
    check("inspect root has Increment button", labels.iter().any(|l| l == "Increment"), format!("{labels:?}"));
    let (tree2, _) = c.call("ui.inspect", json!({"viewport": "second"}));
    let labels2: Vec<String> = tree2.as_array().unwrap().iter().filter_map(|n| n["label"].as_str().map(String::from)).collect();
    check("inspect second has Open sesame button", labels2.iter().any(|l| l == "Open sesame"), format!("{labels2:?}"));
    let inspect: Vec<f64> = (0..200).map(|_| c.call("ui.inspect", json!({"viewport": "root"})).1).collect();
    println!("ui.inspect  {}", stats(inspect));

    // ui.clickId x20 on root, each verified through state.get; round-trip includes the settle wait.
    let before = c.call("state.get", json!({})).0["counter"].as_u64().unwrap();
    let mut click_ms = Vec::new();
    let mut first_ms = Vec::new();
    for _ in 0..20 {
        let (r, ms) = c.call("ui.clickId", json!({"viewport": "root", "label": "Increment"}));
        assert_eq!(r["settled"], true, "not settled: {r}");
        click_ms.push(ms);
        first_ms.push(r["first_pass_ms"].as_f64().unwrap());
    }
    let after = c.call("state.get", json!({})).0["counter"].as_u64().unwrap();
    check("20 injected clicks reach the button handler", after == before + 20, format!("counter {before} -> {after}"));
    println!("ui.clickId  {}", stats(click_ms));
    println!("  of which until the first pass saw the input: {}", stats(first_ms));

    // Click in the second viewport.
    let (_, ms) = c.call("ui.clickId", json!({"viewport": "second", "label": "Open sesame"}));
    let s = c.call("state.get", json!({})).0;
    check("click reaches the second viewport", s["second_clicks"] == 1, format!("second_clicks={} in {ms:.1} ms", s["second_clicks"]));

    // Typing: focus the text edit through its node then send text.
    let (tree, _) = c.call("ui.inspect", json!({"viewport": "root"}));
    let edit = tree.as_array().unwrap().iter().find(|n| n["role"] == "TextInput" || n["role"] == "MultilineTextInput").cloned();
    println!("text edit node: {edit:?}");
    if let Some(e) = edit {
        c.call("ui.typeText", json!({"viewport": "root", "id": e["id"], "text": "hello ShareX"}));
        let s = c.call("state.get", json!({})).0;
        check("injected text reaches the TextEdit", s["text"] == "hello ShareX", format!("text={}", s["text"]));
    } else {
        check("text edit node exists", false, "no TextInput role".into());
    }

    // Settled detection on an idle UI.
    let (r, ms) = c.call("ui.settle", json!({}));
    check("idle UI settles", r["settled"] == true, format!("{r} in {ms:.1} ms"));

    // Screenshots of both viewports through the egui path.
    let mut shot_ms = Vec::new();
    for _ in 0..10 {
        shot_ms.push(c.call("ui.screenshot", json!({"viewport": "root", "path": format!("{out}/root.png")})).1);
    }
    println!("ui.screenshot {}", stats(shot_ms));
    let (r, _) = c.call("ui.screenshot", json!({"viewport": "root", "path": format!("{out}/root.png")}));
    check("root screenshot has content", r["non_uniform"] == true, r.to_string());
    let (r, _) = c.call("ui.screenshot", json!({"viewport": "second", "path": format!("{out}/second.png")}));
    check("second screenshot has content", r["non_uniform"] == true, r.to_string());

    // Error path: an unknown node, an unknown method and garbage input each return an error and keep the channel usable.
    for (method, params) in [("ui.clickId", json!({"label": "No such button"})), ("nope", json!({}))] {
        c.next += 1;
        writeln!(c.writer, "{}", json!({"id": c.next, "method": method, "params": params})).unwrap();
        let mut line = String::new();
        c.reader.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        check(&format!("error reply for {method}"), reply["error"].is_string(), reply.to_string());
    }
    writeln!(c.writer, "not json").unwrap();
    let mut line = String::new();
    c.reader.read_line(&mut line).unwrap();
    check("garbage line gets an error reply", line.contains("error"), line.trim().to_owned());
    check("channel still works after errors", c.call("ping", json!({})).0 == "pong", "pong".into());
    println!("failures: {failures}");
    std::process::exit(i32::from(failures > 0));
}
