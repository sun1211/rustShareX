//! The shared mock HTTP host of the E2E suites (`$TS` `support/mock-server.ts`): it records every request and answers
//! from a script, so a suite never writes its own server.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One request the server received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    /// `GET`, `POST`, …
    pub method: String,
    /// Path and query as sent.
    pub url: String,
    /// Header names (lower case) and values.
    pub headers: HashMap<String, String>,
    /// The body (`Content-Length` framing only).
    pub body: Vec<u8>,
}

/// A scripted answer.
#[derive(Clone, Debug)]
pub struct MockReply {
    /// HTTP status, 200 by default.
    pub status: u16,
    /// Extra headers (`Content-Type: application/json` is the default).
    pub headers: Vec<(String, String)>,
    /// The body, `{}` by default.
    pub body: Vec<u8>,
    /// Wait this long before answering (progress, cancel and timeout scenarios).
    pub delay: Option<Duration>,
}

impl Default for MockReply {
    fn default() -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: b"{}".to_vec(),
            delay: None,
        }
    }
}

/// The script: fixed routes and reply sequences.
#[derive(Default)]
struct Script {
    received: Vec<Received>,
    routes: HashMap<String, MockReply>,
    sequences: HashMap<String, Vec<MockReply>>,
}

impl Script {
    /// The scripted reply for a request: exact `METHOD path`, the path alone, then `METHOD prefix*` routes.
    fn scripted(&mut self, method: &str, url: &str) -> Option<MockReply> {
        let full = format!("{method} {url}");
        // An exact route always wins over a prefix
        if let Some(reply) = self.routes.get(&full).or_else(|| self.routes.get(url)) {
            return Some(reply.clone());
        }
        let key = self
            .sequences
            .keys()
            .chain(self.routes.keys())
            .find(|k| k.strip_suffix('*').is_some_and(|prefix| full.starts_with(prefix)))
            .cloned()?;
        // A sequence hands out its replies in turn and keeps the last one
        if let Some(queue) = self.sequences.get_mut(&key) {
            return if queue.len() > 1 {
                Some(queue.remove(0))
            } else {
                queue.first().cloned()
            };
        }
        self.routes.get(&key).cloned()
    }
}

/// A mock host on a free loopback port; dropping it stops it.
pub struct MockServer {
    addr: SocketAddr,
    script: Arc<Mutex<Script>>,
    stop: Arc<AtomicBool>,
}

impl MockServer {
    /// Starts a host on a free port. Unscripted requests answer 200 with an empty JSON object.
    pub fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let script = Arc::new(Mutex::new(Script::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, halt) = (Arc::clone(&script), Arc::clone(&stop));
        std::thread::spawn(move || {
            // One thread per connection; `Drop` ends the loop with a wake-up connection
            for stream in listener.incoming() {
                // Stopped: leave
                if halt.load(Ordering::SeqCst) {
                    return;
                }
                // A failed accept is skipped
                let Ok(stream) = stream else { continue };
                let shared = Arc::clone(&shared);
                std::thread::spawn(move || serve(stream, &shared));
            }
        });
        Ok(Self { addr, script, stop })
    }

    /// The port.
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// `http://127.0.0.1:<port>`.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.addr.port())
    }

    /// Every request so far, oldest first.
    pub fn received(&self) -> Vec<Received> {
        self.with(|s| s.received.clone())
    }

    /// Replaces the answer for requests whose `METHOD path` matches; `*` is the fallback.
    pub fn reply(&self, route: &str, reply: MockReply) {
        self.with(|s| s.routes.insert(route.to_owned(), reply));
    }

    /// Answers the next requests of a route with these replies in turn; the last one repeats.
    pub fn reply_sequence(&self, route: &str, replies: Vec<MockReply>) {
        self.with(|s| s.sequences.insert(route.to_owned(), replies));
    }

    /// Forgets the recorded requests only and keeps the scripted replies (`$TS` `forgetRequests`: `received.splice(0)`).
    pub fn forget_requests(&self) {
        self.with(|s| s.received.clear());
    }

    /// Forgets recorded requests and scripted replies (between tests).
    pub fn reset(&self) {
        self.with(|s| *s = Script::default());
    }

    /// Runs `f` on the script; a poisoned lock still holds a usable script.
    fn with<R>(&self, f: impl FnOnce(&mut Script) -> R) -> R {
        f(&mut self
            .script
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop so it sees the flag
        let _ = TcpStream::connect(self.addr);
    }
}

/// Reads one request, records it and sends the scripted reply.
fn serve(stream: TcpStream, script: &Mutex<Script>) {
    // Without a request line there is nothing to answer
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let mut head = String::new();
    // An empty read is a closed connection (the wake-up of `Drop`)
    if reader.read_line(&mut head).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = head.split_whitespace();
    let (method, url) = (
        parts.next().unwrap_or("").to_owned(),
        parts.next().unwrap_or("").to_owned(),
    );
    let mut headers = HashMap::new();
    // Headers end with an empty line
    loop {
        let mut line = String::new();
        // A closed connection or the blank line ends the head
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        // `name: value`
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_lowercase(), value.trim().to_owned());
        }
    }
    let length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; length];
    // A short body is recorded as far as it came
    let got = reader.read_exact(&mut body).map(|()| length).unwrap_or(0);
    body.truncate(got);
    let reply = {
        let mut script = script.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        script.received.push(Received {
            method: method.clone(),
            url: url.clone(),
            headers,
            body,
        });
        // The most specific script wins, then the fallback, then the default
        script
            .scripted(&method, &url)
            .or_else(|| script.routes.get("*").cloned())
            .unwrap_or_default()
    };
    // A delayed answer keeps the connection open for that long
    if let Some(delay) = reply.delay {
        std::thread::sleep(delay);
    }
    let mut out = format!(
        "HTTP/1.1 {} X\r\nContent-Type: application/json\r\n",
        reply.status
    );
    // Extra headers follow the default content type (a later duplicate wins at the client)
    for (name, value) in &reply.headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        reply.body.len()
    ));
    let mut stream = stream;
    let _ = stream
        .write_all(out.as_bytes())
        .and_then(|()| stream.write_all(&reply.body));
}
