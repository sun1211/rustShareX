//! RS7 spike: a local HTTP server plus the two client candidates behind one small interface.
//!
//! The server counts what it receives so a test can prove that a cancelled upload really stopped sending.

pub mod loopback;
pub mod socks;

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// A reader that counts bytes (progress) and fails once `cancel` is set (cancel mid-body).
pub struct Metered<R> {
    inner: R,
    /// Bytes handed to the HTTP client so far.
    pub sent: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    /// Sets `cancel` after this many bytes (simulates the user pressing Stop).
    cancel_after: Option<u64>,
}

impl<R: Read> Metered<R> {
    /// Wraps `inner`.
    pub fn new(inner: R, sent: Arc<AtomicU64>, cancel: Arc<AtomicBool>, cancel_after: Option<u64>) -> Self {
        Self { inner, sent, cancel, cancel_after }
    }
}

impl<R: Read> Read for Metered<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Stop pressed: abort the body with an error the client turns into a failed request. Not `Interrupted`:
        // `std::io::copy` (used by suppaftp) retries that kind forever, which spun at 100 % CPU in the first run.
        if self.cancel.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = self.inner.read(buf)?;
        let total = self.sent.fetch_add(n as u64, Ordering::SeqCst) + n as u64;
        // Simulated Stop once enough bytes went out.
        if self.cancel_after.is_some_and(|limit| total >= limit) {
            self.cancel.store(true, Ordering::SeqCst);
        }
        Ok(n)
    }
}

/// `len` bytes of a repeating pattern, produced on demand so large bodies need no memory.
pub struct Pattern {
    left: u64,
}

impl Pattern {
    /// A body of `len` bytes.
    pub fn new(len: u64) -> Self {
        Self { left: len }
    }
}

impl Read for Pattern {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = usize::try_from(self.left).unwrap_or(usize::MAX).min(buf.len());
        buf[..n].fill(0xAB);
        self.left -= n as u64;
        Ok(n)
    }
}

/// What the test server saw.
#[derive(Default)]
pub struct ServerStats {
    /// Request body bytes received by `/upload`, counted while they arrive.
    pub received: AtomicU64,
    /// Requests that reached the server.
    pub requests: AtomicU64,
    /// Method and target of the newest request (`CONNECT example.invalid:80` for a tunnelling proxy client).
    pub last_line: std::sync::Mutex<String>,
}

/// A running local server and its address.
pub struct Server {
    /// `http://127.0.0.1:port`.
    pub base: String,
    /// What it saw.
    pub stats: Arc<ServerStats>,
}

/// Starts the server on a free port. Routes: `POST /upload`, `GET /download?mb=N`, `GET /slow`, `GET /hello`.
pub fn start_server() -> Server {
    let http = Arc::new(tiny_http::Server::http("127.0.0.1:0").expect("bind"));
    let port = http.server_addr().to_ip().expect("ip").port();
    let stats = Arc::new(ServerStats::default());
    let worker_stats = Arc::clone(&stats);
    std::thread::spawn(move || {
        // One thread per request so a stalled client never blocks the others.
        for request in http.incoming_requests() {
            let stats = Arc::clone(&worker_stats);
            std::thread::spawn(move || handle(request, &stats));
        }
    });
    Server { base: format!("http://127.0.0.1:{port}"), stats }
}

fn handle(mut request: tiny_http::Request, stats: &ServerStats) {
    stats.requests.fetch_add(1, Ordering::SeqCst);
    let url = request.url().to_owned();
    // Remember the request line for the proxy probes.
    if let Ok(mut line) = stats.last_line.lock() {
        *line = format!("{} {}", request.method(), url);
    }
    // Route on the path only.
    if url.starts_with("/upload") {
        let mut buf = vec![0u8; 64 * 1024];
        // Count the body as it arrives; a client that aborts ends the loop with a read error.
        loop {
            match request.as_reader().read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    stats.received.fetch_add(n as u64, Ordering::SeqCst);
                }
            }
        }
        let _ = request.respond(tiny_http::Response::from_string("ok"));
    } else if let Some(mb) = url.strip_prefix("/download?mb=") {
        let len = mb.parse::<u64>().unwrap_or(1) * 1024 * 1024;
        let body = Pattern::new(len);
        let _ = request.respond(tiny_http::Response::new(
            tiny_http::StatusCode(200),
            Vec::new(),
            body,
            Some(len as usize),
            None,
        ));
    } else if url.starts_with("/slow") {
        std::thread::sleep(Duration::from_millis(1500));
        let _ = request.respond(tiny_http::Response::from_string("late"));
    } else if url.starts_with("http://") {
        // An absolute-form request line means the client used us as its HTTP proxy.
        let _ = request.respond(tiny_http::Response::from_string("via-proxy"));
    } else {
        let _ = request.respond(tiny_http::Response::from_string("hello"));
    }
}

/// How a client call ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// HTTP status and body text.
    Done(u16, String),
    /// The request failed (cancelled, timed out, refused); the text is the client's error.
    Failed(String),
}

/// ureq 3 (blocking) implementations.
pub mod with_ureq {
    use super::*;

    fn agent(timeout: Option<Duration>, proxy: Option<&str>) -> ureq::Agent {
        let mut builder = ureq::Agent::config_builder().http_status_as_error(false);
        // Global timeout covers connect, send and receive.
        if let Some(t) = timeout {
            builder = builder.timeout_global(Some(t));
        }
        // Proxy by URL (http:// or socks5://).
        if let Some(p) = proxy {
            builder = builder.proxy(ureq::Proxy::new(p).ok());
        }
        builder.build().into()
    }

    /// Streams `body` as a POST.
    pub fn upload(url: &str, body: impl Read, timeout: Option<Duration>) -> Outcome {
        let mut body = body;
        let agent = agent(timeout, None);
        match agent.post(url).send(ureq::SendBody::from_reader(&mut body)) {
            Ok(mut r) => Outcome::Done(r.status().as_u16(), r.body_mut().read_to_string().unwrap_or_default()),
            Err(e) => Outcome::Failed(e.to_string()),
        }
    }

    /// Reads a response body in chunks; `stop(total)` returning true abandons it (cancel mid-response).
    pub fn download(url: &str, mut stop: impl FnMut(u64) -> bool) -> Outcome {
        let agent = agent(None, None);
        let mut response = match agent.get(url).call() {
            Ok(r) => r,
            Err(e) => return Outcome::Failed(e.to_string()),
        };
        let mut reader = response.body_mut().as_reader();
        let mut buf = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        // Read until the end or until the caller says stop; dropping the reader closes the connection.
        loop {
            match reader.read(&mut buf) {
                Ok(0) => return Outcome::Done(200, total.to_string()),
                Ok(n) => total += n as u64,
                Err(e) => return Outcome::Failed(e.to_string()),
            }
            if stop(total) {
                return Outcome::Failed(format!("cancelled after {total}"));
            }
        }
    }

    /// GET with a timeout and an optional proxy.
    pub fn get(url: &str, timeout: Option<Duration>, proxy: Option<&str>) -> Outcome {
        match agent(timeout, proxy).get(url).call() {
            Ok(mut r) => Outcome::Done(r.status().as_u16(), r.body_mut().read_to_string().unwrap_or_default()),
            Err(e) => Outcome::Failed(e.to_string()),
        }
    }
}

/// reqwest (blocking) implementations.
pub mod with_reqwest {
    use super::*;

    fn client(timeout: Option<Duration>, proxy: Option<&str>) -> reqwest::blocking::Client {
        let mut builder = reqwest::blocking::Client::builder().no_proxy();
        if let Some(t) = timeout {
            builder = builder.timeout(t);
        }
        if let Some(p) = proxy {
            builder = builder.proxy(reqwest::Proxy::all(p).expect("proxy url"));
        }
        builder.build().expect("client")
    }

    /// Streams `body` as a POST.
    pub fn upload(url: &str, body: impl Read + Send + 'static, timeout: Option<Duration>) -> Outcome {
        match client(timeout, None).post(url).body(reqwest::blocking::Body::new(body)).send() {
            Ok(r) => Outcome::Done(r.status().as_u16(), r.text().unwrap_or_default()),
            Err(e) => Outcome::Failed(e.to_string()),
        }
    }

    /// Reads a response body in chunks; `stop(total)` returning true abandons it.
    pub fn download(url: &str, mut stop: impl FnMut(u64) -> bool) -> Outcome {
        let mut response = match client(None, None).get(url).send() {
            Ok(r) => r,
            Err(e) => return Outcome::Failed(e.to_string()),
        };
        let mut buf = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        // Same loop as the ureq variant.
        loop {
            match response.read(&mut buf) {
                Ok(0) => return Outcome::Done(200, total.to_string()),
                Ok(n) => total += n as u64,
                Err(e) => return Outcome::Failed(e.to_string()),
            }
            if stop(total) {
                return Outcome::Failed(format!("cancelled after {total}"));
            }
        }
    }

    /// GET with a timeout and an optional proxy.
    pub fn get(url: &str, timeout: Option<Duration>, proxy: Option<&str>) -> Outcome {
        match client(timeout, proxy).get(url).send() {
            Ok(r) => Outcome::Done(r.status().as_u16(), r.text().unwrap_or_default()),
            Err(e) => Outcome::Failed(e.to_string()),
        }
    }
}

/// Writes `bytes` to a writer in chunks (helper for ad-hoc experiments).
pub fn write_chunks(w: &mut impl Write, bytes: &[u8]) -> std::io::Result<()> {
    for chunk in bytes.chunks(64 * 1024) {
        w.write_all(chunk)?;
    }
    Ok(())
}
