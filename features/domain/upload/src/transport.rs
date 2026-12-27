//! Adapts the platform `HttpClient` to the uploaders `Transport` (the account flows and the engine send through it).
//!
//! Original: none. Ported from: `$TS` `HttpClient` use in `account-service.ts`. Error text names the failure only: the URL
//! and its query (which can hold tokens) never go into it.

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_http_codec::{Body, HttpResponse as CodecResponse};
use sx_platform::error::PlatformError;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest as PlatformRequest};
use sx_uploaders::request::{Reply, Transport, TransportError};

/// How long the caller waits for a progress report before checking whether the request ended.
const POLL: Duration = Duration::from_millis(20);

/// The transport over a platform HTTP client.
pub struct PlatformTransport {
    client: Arc<dyn HttpClient>,
}

impl PlatformTransport {
    /// A transport that sends through `client`.
    pub fn new(client: Arc<dyn HttpClient>) -> Self {
        Self { client }
    }
}

impl PlatformTransport {
    /// Sends `request` like [`Transport::send`], and ends it as `Cancelled` soon after `cancel` is set: the platform
    /// client answers a set token while the host is still silent, so a stopped upload does not wait for the host.
    ///
    /// `cancel` is read on the calling thread only (it need not be `Sync`); the client's worker sees a private token
    /// that the calling thread sets.
    pub fn send_cancellable(
        &self,
        request: &sx_http_codec::HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
        cancel: Option<&dyn Cancel>,
    ) -> Result<Reply, TransportError> {
        // The body kind decides how it is sent
        let body = match &request.body {
            // Bytes in memory go out as they are, shared with the caller.
            Body::Bytes(bytes) => Arc::clone(bytes),
            // No body is an empty one.
            Body::Empty => Arc::default(),
        };
        let wire = PlatformRequest {
            method: request.method.as_str().to_owned(),
            url: request.url.clone(),
            headers: request.headers.clone(),
            body,
            timeout_ms: None,
            follow_redirects: true,
        };
        // The token the client's thread watches; this thread copies the caller's token into it
        let stop = CancelToken::default();
        // A token that is set before the first byte refuses the request without any I/O
        if cancel.is_some_and(Cancel::is_cancelled) {
            return Err(TransportError::Cancelled);
        }
        let (tx, rx) = channel::<(u64, u64)>();
        let tx = std::sync::Mutex::new(tx);
        let report = move |sent: u64, total: u64| {
            // A closed receiver only means nobody listens any more.
            if let Ok(tx) = tx.lock() {
                let _ = tx.send((sent, total));
            }
        };
        // The request runs on its own thread so the caller's (non-Sync) progress callback can be called from here, live.
        let answer = std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                let options = HttpOptions {
                    on_upload_progress: Some(&report),
                    cancel: Some(&stop),
                    ..HttpOptions::default()
                };
                self.client.request(&wire, &options)
            });
            // Forward reports until the worker finishes.
            loop {
                // The caller's stop reaches the client, which answers `Cancelled` within one poll of its own
                if cancel.is_some_and(Cancel::is_cancelled) {
                    stop.cancel();
                }
                // Wait briefly for a report, so a finished worker is noticed.
                match rx.recv_timeout(POLL) {
                    Ok((sent, total)) => progress(sent, total),
                    Err(RecvTimeoutError::Timeout) if !worker.is_finished() => {}
                    // The worker ended: drain what it sent, then stop.
                    Err(_) => break,
                }
            }
            // Reports sent just before the worker ended.
            while let Ok((sent, total)) = rx.try_recv() {
                progress(sent, total);
            }
            worker.join()
        });
        // A panicking client is a failed request, not a crash of the caller.
        let answer = answer.map_err(|_| TransportError::Failed("the HTTP client failed".to_owned()))?;
        // The client's answer maps onto the transport's reply or error
        match answer {
            Ok(response) => Ok(Reply {
                url: response.url,
                response: CodecResponse {
                    status: response.status,
                    headers: response.headers,
                    body: response.body,
                },
            }),
            // The user stopped it.
            Err(PlatformError::Cancelled) => Err(TransportError::Cancelled),
            // The platform's text carries no query string or secret.
            Err(other) => Err(TransportError::Failed(other.to_string())),
        }
    }
}

impl Transport for PlatformTransport {
    fn send(
        &self,
        request: &sx_http_codec::HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        // Nothing stops this request from outside
        self.send_cancellable(request, progress, None)
    }
}

/// The transport of one run that can be stopped: every request it sends watches the run's cancel token.
pub struct StoppableTransport<'a> {
    /// The platform transport the requests go through.
    pub inner: &'a PlatformTransport,
    /// The token of the run (the task's stop).
    pub cancel: &'a dyn Cancel,
}

impl Transport for StoppableTransport<'_> {
    fn send(
        &self,
        request: &sx_http_codec::HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        // Each request of the run stops with the run
        self.inner.send_cancellable(request, progress, Some(self.cancel))
    }
}
