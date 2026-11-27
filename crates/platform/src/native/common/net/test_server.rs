//! A local HTTP(S) server for the native network tests: real sockets on 127.0.0.1, no mocks of the client.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the server saw, readable while requests are in flight.
#[derive(Default)]
pub(super) struct Stats {
    /// Requests that reached a handler.
    pub requests: AtomicU64,
    /// Body bytes counted by `/upload`, while they arrive.
    pub uploaded: AtomicU64,
    /// Request lines (`METHOD /path`) in arrival order.
    pub lines: Mutex<Vec<String>>,
}

/// A running plain-HTTP server.
pub(super) struct Server {
    /// `http://127.0.0.1:port`.
    pub base: String,
    /// Counters.
    pub stats: Arc<Stats>,
}

/// A body of `len` repeating bytes produced on demand, so a 512 MB response needs no memory.
struct Pattern {
    left: u64,
}

impl Read for Pattern {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Hand out at most what is left, never more than the buffer holds
        let n = usize::try_from(self.left).unwrap_or(usize::MAX).min(buf.len());
        buf[..n].fill(0xAB);
        self.left -= n as u64;
        Ok(n)
    }
}

/// Value of query parameter `key` in `/path?a=1&b=2`.
fn query(url: &str, key: &str) -> Option<String> {
    // Everything after the first `?`, split on `&`, then on the first `=`
    let (_, q) = url.split_once('?')?;
    q.split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_owned())
}

/// Starts the server on a free port; every request runs on its own thread so a stalled one blocks nobody.
pub(super) fn start() -> Server {
    let http = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let port = http.server_addr().to_ip().unwrap().port();
    let stats = Arc::new(Stats::default());
    let worker_stats = Arc::clone(&stats);
    std::thread::spawn(move || {
        // One thread per request
        for request in http.incoming_requests() {
            let stats = Arc::clone(&worker_stats);
            std::thread::spawn(move || handle(request, &stats));
        }
    });
    Server {
        base: format!("http://127.0.0.1:{port}"),
        stats,
    }
}

/// Answers one request by its path.
fn handle(mut request: tiny_http::Request, stats: &Stats) {
    stats.requests.fetch_add(1, Ordering::SeqCst);
    let url = request.url().to_owned();
    let path = url.split('?').next().unwrap_or("").to_owned();
    stats
        .lines
        .lock()
        .unwrap()
        .push(format!("{} {}", request.method(), path));
    // Route on the path; every branch answers exactly once
    if path == "/ok" {
        let _ = request.respond(tiny_http::Response::from_string("ok"));
    } else if path == "/missing" {
        let _ = request.respond(tiny_http::Response::from_string("nope").with_status_code(404));
    } else if let Some(code) = path.strip_prefix("/status/") {
        // `/status/N` answers N, a server error being data like any other status
        let code = code.parse::<u16>().unwrap_or(500);
        let _ = request.respond(tiny_http::Response::from_string("status").with_status_code(code));
    } else if path == "/echo" {
        // Reflects the request body
        let mut body = Vec::new();
        let _ = request.as_reader().read_to_end(&mut body);
        let _ = request.respond(tiny_http::Response::from_data(body));
    } else if path == "/headers" {
        // Reflects method and headers (lower-cased names) one per line
        let mut text = format!("method: {}\n", request.method());
        // One line per request header
        for h in request.headers() {
            text.push_str(&format!(
                "{}: {}\n",
                h.field.as_str().as_str().to_ascii_lowercase(),
                h.value
            ));
        }
        let _ = request.respond(tiny_http::Response::from_string(text));
    } else if path == "/redirect" {
        // `/redirect?to=<url>&code=302`
        let to = query(&url, "to").unwrap_or_default();
        let code = query(&url, "code")
            .and_then(|c| c.parse::<u16>().ok())
            .unwrap_or(302);
        let location = tiny_http::Header::from_bytes("Location", to.as_bytes()).unwrap();
        let _ = request.respond(
            tiny_http::Response::from_string("moved")
                .with_status_code(code)
                .with_header(location),
        );
    } else if path == "/loop" {
        // Redirects to itself forever
        let location = tiny_http::Header::from_bytes("Location", "/loop").unwrap();
        let _ = request.respond(
            tiny_http::Response::from_string("")
                .with_status_code(302)
                .with_header(location),
        );
    } else if path == "/slow" {
        // `/slow?ms=N` waits N ms before answering
        let ms = query(&url, "ms").and_then(|v| v.parse().ok()).unwrap_or(1000);
        std::thread::sleep(Duration::from_millis(ms));
        let _ = request.respond(tiny_http::Response::from_string("late"));
    } else if path == "/upload" {
        // Counts body bytes as they arrive; a client that aborts ends the loop with a read error
        let mut buf = vec![0u8; 64 * 1024];
        // Drain the body until it ends or the client hangs up
        loop {
            // A read error (client gone after a cancel) ends the drain
            match request.as_reader().read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    stats.uploaded.fetch_add(n as u64, Ordering::SeqCst);
                }
            }
        }
        let total = stats.uploaded.load(Ordering::SeqCst);
        let _ = request.respond(tiny_http::Response::from_string(format!("received={total}")));
    } else if path == "/download" {
        // `/download?bytes=N` streams N bytes with a Content-Length
        let len = query(&url, "bytes").and_then(|v| v.parse().ok()).unwrap_or(0u64);
        let body = Pattern { left: len };
        // `&chunked=1` leaves the length out so the body arrives chunked
        let length = if query(&url, "chunked").is_some() {
            None
        } else {
            usize::try_from(len).ok()
        };
        // tiny_http switches to chunked above 32 KiB unless the threshold is raised
        let _ = request.respond(
            tiny_http::Response::new(tiny_http::StatusCode(200), Vec::new(), body, length, None)
                .with_chunked_threshold(usize::MAX),
        );
    } else if path == "/multipart" {
        // Summarises each part as `name|filename|length`
        let content_type = request
            .headers()
            .iter()
            .find(|h| h.field.equiv("Content-Type"))
            .map(|h| h.value.to_string())
            .unwrap_or_default();
        let mut body = Vec::new();
        let _ = request.as_reader().read_to_end(&mut body);
        let summary = summarise_multipart(&content_type, &body);
        let _ = request.respond(tiny_http::Response::from_string(summary));
    } else {
        // Anything else is unknown
        let _ = request.respond(tiny_http::Response::from_string("?").with_status_code(404));
    }
}

/// Position of `needle` in `hay` at or after `from`.
fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    // Naive scan: bodies here are a few MB at most
    hay.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

/// Splits a multipart body on its boundary and lists the parts.
fn summarise_multipart(content_type: &str, body: &[u8]) -> String {
    // The boundary parameter of the content type
    let Some(boundary) = content_type.split("boundary=").nth(1) else {
        return "no boundary".to_owned();
    };
    let delimiter = format!("--{boundary}");
    let mut lines = Vec::new();
    let mut at = 0;
    // Each part starts after a delimiter line and ends at the next `\r\n--boundary`
    while let Some(start) = find(body, delimiter.as_bytes(), at) {
        let part_start = start + delimiter.len();
        // `--` right after the delimiter is the closing one
        if body.get(part_start..part_start + 2) == Some(b"--") {
            break;
        }
        // A part without a blank line after its headers ends the summary
        let Some(headers_end) = find(body, b"\r\n\r\n", part_start) else {
            break;
        };
        let headers = String::from_utf8_lossy(&body[part_start..headers_end]).into_owned();
        let data_start = headers_end + 4;
        // A part without a closing delimiter ends the summary
        let Some(next) = find(body, format!("\r\n{delimiter}").as_bytes(), data_start) else {
            break;
        };
        // name="x" and filename="y" out of the Content-Disposition header
        let pick = |key: &str| {
            headers
                .split(&format!("{key}=\""))
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .unwrap_or("")
                .to_owned()
        };
        lines.push(format!(
            "{}|{}|{}",
            pick("name"),
            pick("filename"),
            next - data_start
        ));
        at = next + 2;
    }
    lines.join("\n")
}

/// A one-shot-per-connection HTTPS server with a throw-away certificate for 127.0.0.1.
pub(super) struct TlsServer {
    /// `https://127.0.0.1:port`.
    pub base: String,
    /// The certificate (DER) a client must trust to connect.
    pub cert_der: Vec<u8>,
}

/// Starts the HTTPS server; it answers `200 ok` to any request and closes the connection.
pub(super) fn start_tls() -> TlsServer {
    // Throw-away self-signed certificate for the loopback address
    let certified = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
    let cert_der = certified.cert.der().to_vec();
    let key = rustls::pki_types::PrivateKeyDer::try_from(certified.signing_key.serialize_der()).unwrap();
    let config =
        rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![rustls::pki_types::CertificateDer::from(cert_der.clone())],
                key,
            )
            .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        // One thread per connection
        for stream in listener.incoming().flatten() {
            let config = Arc::clone(&config);
            std::thread::spawn(move || serve_tls(stream, config));
        }
    });
    TlsServer {
        base: format!("https://127.0.0.1:{port}"),
        cert_der,
    }
}

/// Completes the handshake, reads the request head and answers `ok`.
fn serve_tls(stream: std::net::TcpStream, config: Arc<rustls::ServerConfig>) {
    // A failed handshake (an untrusting client hangs up) just ends the connection
    let Ok(connection) = rustls::ServerConnection::new(config) else {
        return;
    };
    let mut tls = rustls::StreamOwned::new(connection, stream);
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    // Read until the blank line that ends the request head
    // Read the request head byte by byte up to the blank line
    while !head.ends_with(b"\r\n\r\n") {
        // A handshake or read failure just drops the connection
        match tls.read(&mut byte) {
            Ok(1) => head.push(byte[0]),
            // Anything but one byte is a closed or failed connection
            Ok(_) | Err(_) => return,
        }
    }
    let _ = tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
    let _ = tls.flush();
}
