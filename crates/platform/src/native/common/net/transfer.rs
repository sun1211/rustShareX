//! Byte counting, cancellation and the worker-to-caller events of one request.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

/// Largest slice of the body handed out per read, so progress and cancel have a fine grain.
pub(crate) const CHUNK: usize = 64 * 1024;

/// Text of the I/O error that aborts a body; the caller maps it back to `Cancelled` through the abort flag.
const ABORT_TEXT: &str = "request aborted";

/// Something the worker thread tells the calling thread.
pub(crate) enum Event {
    /// Request body bytes handed to the client: (sent, total).
    Upload(u64, u64),
    /// Response body bytes received: (received, total when known).
    Download(u64, Option<u64>),
}

/// The error a body reader returns once the request was aborted.
///
/// Why: never `ErrorKind::Interrupted`; `std::io::copy` retries that kind forever (RS7 finding 1).
pub(crate) fn abort_error() -> std::io::Error {
    std::io::Error::other(ABORT_TEXT)
}

/// A request body reader that counts what the client takes, reports it and fails once the request is aborted.
pub(crate) struct MeteredBody<'a> {
    data: &'a [u8],
    sent: usize,
    abort: &'a AtomicBool,
    events: &'a Sender<Event>,
    chunk: usize,
}

impl<'a> MeteredBody<'a> {
    /// A reader over `data`.
    pub(crate) fn new(
        data: &'a [u8],
        abort: &'a AtomicBool,
        events: &'a Sender<Event>,
        chunk: usize,
    ) -> Self {
        Self {
            data,
            sent: 0,
            abort,
            events,
            // A slice of no bytes would never end the body
            chunk: chunk.max(1),
        }
    }
}

impl Read for MeteredBody<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Stop pressed: the error makes the client drop the connection, so nothing more goes out
        if self.abort.load(Ordering::Acquire) {
            return Err(abort_error());
        }
        // The next slice: bounded by what is left, the caller's buffer and the progress grain
        let rest = self.data.get(self.sent..).unwrap_or_default();
        let n = rest.len().min(buf.len()).min(self.chunk);
        // Nothing left means the body is complete
        let (Some(source), Some(target)) = (rest.get(..n), buf.get_mut(..n)) else {
            return Ok(0);
        };
        target.copy_from_slice(source);
        self.sent += n;
        // Report real progress only; a closed channel means the caller already left
        if n > 0 {
            let _ = self
                .events
                .send(Event::Upload(self.sent as u64, self.data.len() as u64));
        }
        Ok(n)
    }
}

/// True when `error` is the abort marker of [`abort_error`].
pub(crate) fn is_abort(error: &std::io::Error) -> bool {
    error.to_string() == ABORT_TEXT
}
