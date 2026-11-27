//! Adapts the platform `HttpClient` to the uploaders `Transport` (the account flows and the engine send through it).
//!
//! Original: none. Ported from: `$TS` `HttpClient` use in `account-service.ts`. Error text names the failure only: the URL
//! and its query (which can hold tokens) never go into it.

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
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

impl Transport for PlatformTransport {
    fn send(
        &self,
        request: &sx_http_codec::HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        // The body kind decides how it is sent
        let body = match &request.body {
            // Bytes in memory go out as they are.
            Body::Bytes(bytes) => bytes.clone(),
            // No body is an empty one.
            Body::Empty => Vec::new(),
        };
        let wire = PlatformRequest {
            method: request.method.as_str().to_owned(),
            url: request.url.clone(),
            headers: request.headers.clone(),
            body,
            timeout_ms: None,
            follow_redirects: true,
        };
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
                    ..HttpOptions::default()
                };
                self.client.request(&wire, &options)
            });
            // Forward reports until the worker finishes.
            loop {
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
