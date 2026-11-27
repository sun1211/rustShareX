//! The transport: loopback TCP, one JSON object per line, one reply per request (App. D §2).
//!
//! Original: none. Ported from: `spikes/rs5-control` and the `$TS` test hook. The first request of a connection must be
//! `auth {token}`; anything else, or a wrong token, closes it. A line over the limit is refused with an error reply and
//! the connection stays usable. A connection idle for longer than the limit is closed.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Longest accepted request line.
pub const MAX_LINE: usize = 1024 * 1024;
/// Longest a connection may stay silent.
pub const IDLE_LIMIT: Duration = Duration::from_secs(10 * 60);

/// Answers authenticated requests.
pub trait Handler: Send + Sync {
    /// Runs `method`; the error text goes back to the client as the reply's `error`.
    fn call(&self, method: &str, params: &Value) -> Result<Value, String>;
}

/// Size and time limits of a connection.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Longest request line in bytes.
    pub max_line: usize,
    /// Longest silence before the connection closes.
    pub idle: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_line: MAX_LINE,
            idle: IDLE_LIMIT,
        }
    }
}

/// A listening server; dropping it stops accepting new connections.
pub struct Server {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
}

impl Server {
    /// Listens on `127.0.0.1:port` (0 picks a free port) and serves each connection on its own thread.
    pub fn start(
        port: u16,
        token: String,
        limits: Limits,
        handler: Arc<dyn Handler>,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        let addr = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let accept_stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            // One thread per connection; the loop ends when `stop` is set and a wake-up connection arrives
            for stream in listener.incoming() {
                // The wake-up connection of `Drop` ends the loop
                if accept_stop.load(Ordering::SeqCst) {
                    return;
                }
                // A failed accept is skipped
                let Ok(stream) = stream else { continue };
                let (token, handler) = (token.clone(), Arc::clone(&handler));
                std::thread::spawn(move || serve(stream, &token, limits, handler.as_ref()));
            }
        });
        Ok(Self { addr, stop })
    }

    /// The address the server listens on.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Set the flag, then connect once so the blocked accept returns
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
    }
}

/// One line read from a connection.
enum Line {
    /// A whole line without its newline.
    Text(String),
    /// A line over the limit; its bytes were discarded up to the newline.
    TooLong,
    /// The peer closed the connection.
    Closed,
}

/// Reads one line, keeping at most `max` bytes of it.
fn read_line(reader: &mut BufReader<TcpStream>, max: usize) -> std::io::Result<Line> {
    let mut bytes: Vec<u8> = Vec::new();
    let mut too_long = false;
    // Read buffer by buffer until the newline
    loop {
        let chunk = reader.fill_buf()?;
        // An empty buffer is the end of the stream
        if chunk.is_empty() {
            return Ok(Line::Closed);
        }
        let newline = chunk.iter().position(|b| *b == b'\n');
        let take = newline.unwrap_or(chunk.len());
        // Keep the bytes only while the line is within the limit; afterwards just discard
        if !too_long && bytes.len() + take <= max {
            bytes.extend_from_slice(&chunk[..take]);
        } else {
            too_long = true;
            bytes.clear();
        }
        let used = newline.map_or(take, |i| i + 1);
        reader.consume(used);
        // The newline ends the line
        if newline.is_some() {
            // Invalid UTF-8 counts as a line the JSON parser will reject
            return Ok(if too_long {
                Line::TooLong
            } else {
                Line::Text(String::from_utf8_lossy(&bytes).into_owned())
            });
        }
    }
}

/// Whether two tokens are equal, in time that does not depend on where they differ.
fn token_matches(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    // Different lengths already differ; the length is not a secret
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Writes one reply line.
fn reply(writer: &mut TcpStream, value: &Value) -> bool {
    writeln!(writer, "{value}").and_then(|()| writer.flush()).is_ok()
}

/// Serves one connection until it closes, goes idle, or fails authentication.
fn serve(stream: TcpStream, token: &str, limits: Limits, handler: &dyn Handler) {
    // Reads time out after the idle limit, which ends the connection
    let _ = stream.set_read_timeout(Some(limits.idle));
    // A connection that cannot be split cannot be served
    let Ok(mut writer) = stream.try_clone() else {
        // Nothing to serve
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut authenticated = false;
    // One request per iteration
    loop {
        // What the line turned out to be
        let line = match read_line(&mut reader, limits.max_line) {
            Ok(Line::Text(text)) => text,
            // An oversized line is refused; before authentication it also ends the connection
            Ok(Line::TooLong) => {
                let ok = reply(&mut writer, &json!({"id": null, "error": "line too long"}));
                // The channel stays usable once authenticated
                if ok && authenticated {
                    continue;
                }
                break;
            }
            // Closed, idle or broken: nothing more to answer
            Ok(Line::Closed) => break,
            Err(error) => {
                // A timeout is the idle limit; say so before closing
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
                    let _ = reply(&mut writer, &json!({"id": null, "error": "idle timeout"}));
                }
                break;
            }
        };
        // Parse the line as JSON
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            // Not JSON: an error reply, the channel stays alive once authenticated
            Err(error) => {
                let ok = reply(
                    &mut writer,
                    &json!({"id": null, "error": format!("bad json: {error}")}),
                );
                // Authenticated connections keep going
                if ok && authenticated {
                    continue;
                }
                break;
            }
        };
        let id = request["id"].clone();
        let method = request["method"].as_str().unwrap_or("");
        let params = &request["params"];
        // The first request must be a correct `auth`
        if !authenticated {
            let good = method == "auth" && params["token"].as_str().is_some_and(|t| token_matches(t, token));
            // Anything else closes the connection after a refusal
            if !good {
                let _ = reply(&mut writer, &json!({"id": id, "error": "unauthorized"}));
                break;
            }
            authenticated = true;
            // Only a correct auth opens the channel
            if !reply(&mut writer, &json!({"id": id, "result": "authenticated"})) {
                break;
            }
            continue;
        }
        // A second `auth` is harmless
        let answer = if method == "auth" {
            Ok(json!("authenticated"))
        } else {
            handler.call(method, params)
        };
        // The handler's answer becomes a reply
        let message = match answer {
            Ok(result) => json!({"id": id, "result": result}),
            Err(error) => json!({"id": id, "error": error}),
        };
        // A write failure means the peer is gone
        if !reply(&mut writer, &message) {
            break;
        }
    }
    let _ = writer.shutdown(Shutdown::Both);
}
