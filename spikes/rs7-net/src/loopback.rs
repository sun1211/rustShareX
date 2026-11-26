//! OAuth loopback receiver (RS7, step 3): a `tiny_http` listener on an ephemeral port that waits for the redirect
//! `GET /callback?code=..&state=..`, answers the browser with a page and hands the result to the caller.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// What the redirect carried.
#[derive(Debug, PartialEq, Eq)]
pub enum Callback {
    /// `code` for the expected `state`.
    Code(String),
    /// The provider answered `error=..` (for example `access_denied`).
    Denied(String),
    /// The user pressed Cancel in the app.
    Cancelled,
    /// Nothing arrived before the deadline.
    TimedOut,
}

/// A bound listener; `redirect_uri` is what the authorisation URL carries.
pub struct Receiver {
    server: tiny_http::Server,
    /// `http://127.0.0.1:port/callback`.
    pub redirect_uri: String,
}

impl Receiver {
    /// Binds `127.0.0.1` on a free port (the OS picks it: no clash with other programs).
    pub fn bind() -> Self {
        let server = tiny_http::Server::http("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        Self { server, redirect_uri: format!("http://127.0.0.1:{port}/callback") }
    }

    /// Waits for the callback with the right `state`; other requests (favicon, probes, wrong state) are answered
    /// and ignored so a stray request cannot complete or break the flow.
    pub fn wait(&self, state: &str, timeout: Duration, cancel: &Arc<AtomicBool>) -> Callback {
        let deadline = Instant::now() + timeout;
        loop {
            // Poll in short slices so Cancel is honoured within 50 ms.
            if cancel.load(Ordering::SeqCst) {
                return Callback::Cancelled;
            }
            if Instant::now() >= deadline {
                return Callback::TimedOut;
            }
            let Ok(Some(request)) = self.server.recv_timeout(Duration::from_millis(50)) else { continue };
            let url = request.url().to_owned();
            let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
            // Only the redirect path is the callback.
            if path != "/callback" {
                let _ = request.respond(tiny_http::Response::from_string("not found").with_status_code(404));
                continue;
            }
            let params = parse_query(query);
            // A callback for another flow is rejected (CSRF protection).
            if params.get("state").map(String::as_str) != Some(state) {
                let _ = request.respond(tiny_http::Response::from_string("state mismatch").with_status_code(400));
                continue;
            }
            if let Some(error) = params.get("error") {
                let _ = request.respond(tiny_http::Response::from_string("Authorisation refused. You can close this tab."));
                return Callback::Denied(error.clone());
            }
            if let Some(code) = params.get("code") {
                let _ = request.respond(tiny_http::Response::from_string("Done. You can close this tab."));
                return Callback::Code(code.clone());
            }
            let _ = request.respond(tiny_http::Response::from_string("missing code").with_status_code(400));
        }
    }
}

/// Splits `a=1&b=%20x` into a map (percent-decoding, `+` as space).
fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(k), decode(v))
        })
        .collect()
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    // `%XX` becomes the byte, `+` a space, everything else is copied.
    while i < bytes.len() {
        match bytes[i] {
            b'%' if bytes.get(i + 1..i + 3).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("00");
                out.push(u8::from_str_radix(hex, 16).unwrap_or(b'?'));
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
