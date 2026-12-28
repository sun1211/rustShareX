//! One authenticated connection to the control channel (`docs/control-protocol.md`).

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// A connection; every call is one request and one reply.
pub struct Client {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next: u64,
}

impl Client {
    /// Connects to `127.0.0.1:port`, retrying until the app listens or `wait` passes, then authenticates.
    pub fn connect(port: u16, token: &str, wait: Duration) -> Result<Self, String> {
        let deadline = Instant::now() + wait;
        // Retry while the app is still starting
        let stream = loop {
            // A refused connection means the app is not listening yet
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(stream) => break stream,
                // The window system takes a moment to come up
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                // Out of time: report the last error
                Err(error) => return Err(format!("the app never listened on {port}: {error}")),
            }
        };
        // Requests are small and latency matters more than batching
        stream.set_nodelay(true).map_err(|e| e.to_string())?;
        let reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let mut client = Self {
            reader,
            writer: stream,
            next: 0,
        };
        client.call("auth", json!({ "token": token }))?;
        Ok(client)
    }

    /// Sends one request and returns its result, or the error text of the reply.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let request = json!({ "id": self.next, "method": method, "params": params });
        writeln!(self.writer, "{request}").map_err(|e| format!("send {method}: {e}"))?;
        let mut line = String::new();
        let read = self
            .reader
            .read_line(&mut line)
            .map_err(|e| format!("read {method}: {e}"))?;
        // A closed connection means the app went away
        if read == 0 {
            return Err(format!("{method}: the app closed the connection"));
        }
        let mut reply: Value =
            serde_json::from_str(&line).map_err(|e| format!("{method}: bad reply: {e}"))?;
        // An error reply carries its text
        if let Some(error) = reply.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        Ok(reply["result"].take())
    }

    /// The accessibility tree of a viewport: `{viewport, frame, settled, nodes}`.
    pub fn inspect(&mut self, viewport: &str) -> Result<Value, String> {
        self.call("ui.inspect", json!({ "viewport": viewport }))
    }

    /// Waits until the engine and the UI are idle.
    pub fn settle(&mut self, timeout: Duration) -> Result<(), String> {
        let millis = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
        self.call("app.settle", json!({ "timeout_ms": millis }))
            .map(|_| ())
    }

    /// Clicks the widget with this accessibility id, then settles.
    pub fn click_id(&mut self, id: &str) -> Result<(), String> {
        self.call("ui.clickId", json!({ "id": id }))?;
        self.settle(Duration::from_secs(5))
    }

    /// Presses Escape in `viewport` and answers Yes to the question it opens (owner review 2026-12-28 #6).
    pub fn escape_and_confirm(&mut self, viewport: &str) -> Result<(), String> {
        self.call("ui.key", json!({ "key": "Escape", "viewport": viewport }))?;
        // Wait for the question, then answer it
        crate::harness::wait_for(Duration::from_secs(5), "the question of Escape", || {
            self.inspect(viewport).ok().filter(|tree| {
                crate::screens::test_ids_in(tree)
                    .iter()
                    .any(|id| id == "s-escape-yes")
            })
        })?;
        self.call(
            "ui.clickId",
            json!({ "id": "s-escape-yes", "viewport": viewport }),
        )
        .map(|_| ())
    }

    /// Moves the pointer onto the widget with this accessibility id, then settles.
    pub fn hover_id(&mut self, id: &str) -> Result<(), String> {
        self.call("ui.hoverId", json!({ "id": id }))?;
        self.settle(Duration::from_secs(5))
    }

    /// Makes the window lose focus, then settles.
    pub fn blur(&mut self) -> Result<(), String> {
        self.call("ui.blur", json!({}))?;
        self.settle(Duration::from_secs(5))
    }

    /// A screenshot of a viewport as PNG bytes.
    pub fn screenshot(&mut self, viewport: &str) -> Result<Vec<u8>, String> {
        self.screenshot_scaled(viewport).map(|(png, _)| png)
    }

    /// A screenshot of a viewport as PNG bytes and the display scale (pixels per point) the app states for it.
    pub fn screenshot_scaled(&mut self, viewport: &str) -> Result<(Vec<u8>, f64), String> {
        // eframe cannot read back an immediate viewport: the app crops a real screen capture for those
        let method = if viewport == "main" {
            "ui.screenshot"
        } else {
            "app.windowshot"
        };
        let reply = self.call(method, json!({ "viewport": viewport }))?;
        scaled_png(&reply)
    }
}

/// The picture and the scale of a screenshot reply. A reply without a scale is an error: the scale is what the app says it
/// is, never a guess from the picture size.
pub fn scaled_png(reply: &Value) -> Result<(Vec<u8>, f64), String> {
    let text = reply["png"].as_str().ok_or("screenshot reply has no png")?;
    // The scale the app reported for this picture
    let scale = reply["scale"]
        .as_f64()
        .filter(|s| *s > 0.0)
        .ok_or("screenshot reply has no scale")?;
    Ok((base64_decode(text)?, scale))
}

/// Decodes standard base64 (RFC 4648, with or without padding).
pub fn base64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0u32);
    // Each character carries 6 bits; every 8 collected bits make a byte
    for byte in text.bytes().filter(|b| *b != b'=') {
        // Map one base64 character to its 6-bit value
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            // Anything outside the alphabet is not base64
            _ => return Err(format!("not base64: byte {byte}")),
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        // A full byte is available
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [UI-P-1-04] A screenshot reply gives its picture and the scale the app stated; a reply without a scale (or with
    /// a zero one) is an error and is never completed by a guess.
    #[test]
    fn ui_p_1_04_a_screenshot_reply_needs_its_scale() {
        // "AQID" is the base64 of the bytes 1, 2, 3
        let (png, scale) = scaled_png(&json!({"png": "AQID", "scale": 2.0})).expect("a reply with a scale");
        assert_eq!((png, scale), (vec![1, 2, 3], 2.0));
        // No scale, and a scale of zero, are both refused
        assert_eq!(
            scaled_png(&json!({"png": "AQID"})),
            Err("screenshot reply has no scale".to_owned())
        );
        assert!(scaled_png(&json!({"png": "AQID", "scale": 0.0})).is_err());
        // A reply without a picture is refused first
        assert_eq!(
            scaled_png(&json!({"scale": 1.0})),
            Err("screenshot reply has no png".to_owned())
        );
    }
}
