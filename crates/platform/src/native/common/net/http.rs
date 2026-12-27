//! The blocking HTTP client of the platform: `ureq` 3 with rustls (ADR 0007), streaming bodies, progress, cancel.
//!
//! Original: `WebClient`/`HttpClient` wrappers in `ShareX.UploadersLib`. Ported from `$TS node-http-client.ts`.
//!
//! One request runs on a short-lived worker thread; the calling thread polls the cancel token every
//! [`POLL`] and forwards progress events to the caller's callbacks, so Stop answers within a poll even while the
//! worker is blocked waiting for the server. A cancelled worker drops its connection at the next read or write (or
//! at the request timeout) and its result is discarded. Messages never contain the URL, its query, headers or body
//! (they may hold secrets).

use super::transfer::{CHUNK, Event, MeteredBody, is_abort};
use crate::error::{PlatformError, PlatformResult};
use crate::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use ureq::ResponseExt;
use ureq::config::RedirectAuthHeaders;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

/// Largest response body the client accepts by default; a bigger one is an `Io` failure (convention §7).
pub const MAX_RESPONSE_BYTES: u64 = 256 * 1024 * 1024;

/// How often the calling thread looks at the cancel token while the worker is busy.
const POLL: Duration = Duration::from_millis(25);

/// Methods the trait documents; anything else is `Invalid`.
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// Settings of the native client.
#[derive(Clone, Debug)]
pub struct NativeHttpConfig {
    /// Timeout of a request that sets none (the original `WebClient` waits 100 s).
    pub default_timeout: Duration,
    /// `User-Agent` sent when the request has none; empty keeps the library's own.
    pub user_agent: String,
    /// Proxy URL (`http://host:port`, `socks5h://host:port`); SOCKS names resolve at the proxy.
    pub proxy_url: Option<String>,
    /// DER certificates trusted instead of the OS store (a pinned certificate is a root store of one).
    pub trusted_roots_der: Vec<Vec<u8>>,
    /// Largest accepted response body in bytes.
    pub max_response_bytes: u64,
    /// Redirect hops followed before the request fails.
    pub max_redirects: u32,
}

impl Default for NativeHttpConfig {
    fn default() -> Self {
        Self {
            default_timeout: Duration::from_secs(100),
            user_agent: String::new(),
            proxy_url: None,
            trusted_roots_der: Vec::new(),
            max_response_bytes: MAX_RESPONSE_BYTES,
            max_redirects: 10,
        }
    }
}

/// The native HTTP client; cheap to share between threads (the connection pool is inside).
pub struct NativeHttpClient {
    agent: ureq::Agent,
    config: NativeHttpConfig,
}

impl NativeHttpClient {
    /// Builds a client; a proxy URL or certificate the TLS library cannot read is `Invalid`.
    pub fn new(config: NativeHttpConfig) -> PlatformResult<Self> {
        // Status codes are data for the caller, never errors; redirects are decided per request
        let mut builder = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // Same-host redirects keep credentials, other hosts never get them
            .redirect_auth_headers(RedirectAuthHeaders::SameHost);
        // An explicit User-Agent replaces the library default
        if !config.user_agent.is_empty() {
            builder = builder.user_agent(config.user_agent.clone());
        }
        // The proxy URL is parsed here so a typo fails at start-up, not at the first upload
        if let Some(url) = &config.proxy_url {
            let proxy = ureq::Proxy::new(url).map_err(|_| PlatformError::Invalid("proxy URL".to_owned()))?;
            builder = builder.proxy(Some(proxy));
        }
        // Pinned certificates replace the OS store; otherwise the OS verifier decides (ADR 0007)
        builder = builder.tls_config(build_tls(&config.trusted_roots_der));
        Ok(Self {
            agent: ureq::Agent::new_with_config(builder.build()),
            config,
        })
    }
}

/// TLS settings: the pinned certificates when given, the OS trust store otherwise.
fn build_tls(pinned: &[Vec<u8>]) -> TlsConfig {
    // Nothing pinned: the platform verifier (Security.framework, SChannel, the system bundle)
    if pinned.is_empty() {
        return TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .build();
    }
    // Pinned: exactly these roots, nothing else
    let certs: Vec<Certificate<'static>> = pinned
        .iter()
        .map(|der| Certificate::from_der(der).to_owned())
        .collect();
    TlsConfig::builder()
        .root_certs(RootCerts::Specific(Arc::new(certs)))
        .build()
}

impl HttpClient for NativeHttpClient {
    fn request(&self, request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // Validate before any I/O so a malformed request never reaches the network
        validate(request)?;
        // A token that is already set stops the request before the first byte
        if is_cancelled(options) {
            return Err(PlatformError::Cancelled);
        }
        // Run on a worker; this thread only relays events and watches the token
        let abort = Arc::new(AtomicBool::new(false));
        let (events, inbox) = channel::<Event>();
        let (done, result) = channel::<PlatformResult<HttpResponse>>();
        let job = Job {
            agent: self.agent.clone(),
            // The body is shared with the caller, not copied: a cancelled caller leaves before this worker ends
            request: request.clone(),
            timeout: request
                .timeout_ms
                .map_or(self.config.default_timeout, Duration::from_millis),
            max_redirects: self.config.max_redirects,
            max_response_bytes: self.config.max_response_bytes,
            abort: Arc::clone(&abort),
            // The caller's buffer size, else the default slice
            chunk: options.chunk_size.unwrap_or(CHUNK),
        };
        let spawned = std::thread::Builder::new()
            .name("sx-http".to_owned())
            .spawn(move || {
                // The caller may have left; a closed channel is fine
                let _ = done.send(job.run(&events));
            });
        // No thread, no request
        if spawned.is_err() {
            return Err(PlatformError::Io("could not start the request thread".to_owned()));
        }
        relay(&inbox, &result, options, &abort)
    }
}

/// True when the caller's token is set.
fn is_cancelled(options: &HttpOptions<'_>) -> bool {
    options.cancel.is_some_and(|c| c.is_cancelled())
}

/// Forwards progress events and the final result to the caller, watching the cancel token between them.
fn relay(
    inbox: &Receiver<Event>,
    result: &Receiver<PlatformResult<HttpResponse>>,
    options: &HttpOptions<'_>,
    abort: &AtomicBool,
) -> PlatformResult<HttpResponse> {
    // Poll until the worker answers or the caller cancels
    loop {
        // 1. Deliver every event that is waiting, in order
        while let Ok(event) = inbox.try_recv() {
            deliver(&event, options);
        }
        // 2. Stop pressed (possibly by a progress callback): tell the worker, answer at once
        if is_cancelled(options) {
            abort.store(true, Ordering::Release);
            // The worker is abandoned and stops at its next read, write or timeout
            return Err(PlatformError::Cancelled);
        }
        // 3. Wait a poll slice for the result; a timeout just loops back to the token
        match result.recv_timeout(POLL) {
            Ok(outcome) => {
                // Events sent before the result are still queued: deliver them so the last call is exact
                while let Ok(event) = inbox.try_recv() {
                    deliver(&event, options);
                }
                // A cancel that arrived during the final callbacks still wins
                if is_cancelled(options) {
                    return Err(PlatformError::Cancelled);
                }
                return outcome;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                // The worker died without answering (a panic): report it instead of waiting forever
                return Err(PlatformError::Io(
                    "the request thread ended unexpectedly".to_owned(),
                ));
            }
        }
    }
}

/// Calls the matching progress callback.
fn deliver(event: &Event, options: &HttpOptions<'_>) {
    // One arm per direction, each calls its own callback
    match *event {
        Event::Upload(sent, total) => {
            // Only when the caller asked for upload progress
            if let Some(callback) = options.on_upload_progress {
                callback(sent, total);
            }
        }
        Event::Download(received, total) => {
            // Only when the caller asked for download progress
            if let Some(callback) = options.on_download_progress {
                callback(received, total);
            }
        }
    }
}

/// Request checks that need no network: URL scheme, method, header syntax.
fn validate(request: &HttpRequest) -> PlatformResult<()> {
    // Only absolute http(s) URLs: relative ones and other schemes are the caller's bug
    let lower = request.url.to_ascii_lowercase();
    // Refused before any socket is opened
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(PlatformError::Invalid(
            "URL must be absolute http or https".to_owned(),
        ));
    }
    // Methods outside the documented set are refused (the original sends only these)
    if !METHODS.contains(&request.method.to_ascii_uppercase().as_str()) {
        // Same: nothing is sent
        return Err(PlatformError::Invalid("unsupported HTTP method".to_owned()));
    }
    // A header name or value with a line break would split the request
    for (name, value) in &request.headers {
        // The first bad header rejects the whole request
        if name.is_empty() || name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
            // Names are not echoed back
            return Err(PlatformError::Invalid("malformed header".to_owned()));
        }
    }
    Ok(())
}

/// Everything the worker thread owns.
struct Job {
    agent: ureq::Agent,
    request: HttpRequest,
    timeout: Duration,
    max_redirects: u32,
    max_response_bytes: u64,
    abort: Arc<AtomicBool>,
    chunk: usize,
}

impl Job {
    /// Sends the request and reads the whole response, reporting progress through `events`.
    fn run(&self, events: &Sender<Event>) -> PlatformResult<HttpResponse> {
        // Any failure after an abort is a cancel, whatever error the library surfaced
        match self.exchange(events) {
            Err(_) if self.abort.load(Ordering::Acquire) => Err(PlatformError::Cancelled),
            other => other,
        }
    }

    /// One request/response exchange.
    fn exchange(&self, events: &Sender<Event>) -> PlatformResult<HttpResponse> {
        let r = &self.request;
        // 1. Build the request line and headers
        let mut builder = ureq::http::Request::builder()
            .method(r.method.to_ascii_uppercase().as_str())
            .uri(r.url.as_str());
        // Every caller header goes out as given
        for (name, value) in &r.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        // A known length avoids chunked encoding, which many upload hosts refuse
        let has_length = r
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
        // Only add the length when the caller did not set one
        if !r.body.is_empty() && !has_length {
            builder = builder.header("Content-Length", r.body.len().to_string());
        }
        // 2. No body goes out as `()`; otherwise it streams through a counting reader that fails once aborted
        let malformed = |_| PlatformError::Invalid("malformed request".to_owned());
        // The empty body needs no counting reader
        if r.body.is_empty() {
            let request = builder.body(()).map_err(malformed)?;
            // Straight to the wire
            return self.dispatch(request, events);
        }
        let mut body = MeteredBody::new(&r.body, &self.abort, events, self.chunk);
        let request = builder
            .body(ureq::SendBody::from_reader(&mut body))
            .map_err(malformed)?;
        self.dispatch(request, events)
    }

    /// Sends a built request and reads the response.
    fn dispatch<B: ureq::AsSendBody>(
        &self,
        http_request: ureq::http::Request<B>,
        events: &Sender<Event>,
    ) -> PlatformResult<HttpResponse> {
        let r = &self.request;
        // 3. Per-request limits: timeout for the whole call and the redirect policy
        let max_redirects = if r.follow_redirects { self.max_redirects } else { 0 };
        let configured = self
            .agent
            .configure_request(http_request)
            .timeout_global(Some(self.timeout))
            .max_redirects(max_redirects)
            // Not following: the 3xx is the answer; following: running out of hops is a failure
            .max_redirects_will_error(r.follow_redirects)
            .build();
        // 4. Send and wait for the head; 4xx/5xx arrive as responses
        let response = self.agent.run(configured).map_err(describe)?;
        let final_url = response.get_uri().to_string();
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_owned(),
                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                )
            })
            .collect();
        let total = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        // 5. A declared size over the limit is refused before reading a byte
        if total.is_some_and(|t| t > self.max_response_bytes) {
            return Err(PlatformError::Io(
                "response is larger than the allowed size".to_owned(),
            ));
        }
        // 6. Read the body in chunks, counting, aborting and capping as it comes in
        let body = self.read_body(response.into_body().into_reader(), total, events)?;
        Ok(HttpResponse {
            status,
            headers,
            body,
            url: final_url,
        })
    }

    /// Reads `reader` to the end in [`CHUNK`]s.
    fn read_body(
        &self,
        mut reader: impl Read,
        total: Option<u64>,
        events: &Sender<Event>,
    ) -> PlatformResult<Vec<u8>> {
        // Reserve what the server announced, capped so a lie cannot allocate the limit up front
        let reserve = usize::try_from(total.unwrap_or(0).min(1024 * 1024)).unwrap_or(0);
        let mut out = Vec::with_capacity(reserve);
        let mut chunk = vec![0u8; CHUNK];
        // Read chunk by chunk until the server closes the body
        loop {
            // Stop pressed: leave now, the dropped reader closes the connection
            if self.abort.load(Ordering::Acquire) {
                // Nothing partial is returned
                return Err(PlatformError::Cancelled);
            }
            // Zero bytes is the end; an abort marker is a cancel; anything else is a transport failure
            let n = match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => n,
                // Our own reader error means the user stopped
                Err(e) if is_abort(&e) => return Err(PlatformError::Cancelled),
                // A genuine failure is mapped to a fixed message
                Err(e) => return Err(describe_io(&e)),
            };
            // The slice cannot fail; the fallback ends the loop instead of panicking
            let Some(part) = chunk.get(..n) else { break };
            out.extend_from_slice(part);
            // A body past the limit (no or wrong Content-Length) is refused as soon as it is seen
            if out.len() as u64 > self.max_response_bytes {
                // The cap hit: a size refusal, not a cancel
                return Err(PlatformError::Io(
                    "response is larger than the allowed size".to_owned(),
                ));
            }
            // Report the running total
            let _ = events.send(Event::Download(out.len() as u64, total));
        }
        Ok(out)
    }
}

/// Maps a library error to a `PlatformError` with a fixed message: no URL, query or header text.
fn describe(error: ureq::Error) -> PlatformError {
    #[allow(clippy::wildcard_enum_match_arm)]
    // One fixed message per error family
    match error {
        ureq::Error::BadUri(_) | ureq::Error::Http(_) => {
            PlatformError::Invalid("malformed request".to_owned())
        }
        ureq::Error::InvalidProxyUrl => PlatformError::Invalid("proxy URL".to_owned()),
        ureq::Error::Timeout(_) => PlatformError::Io("request timed out".to_owned()),
        ureq::Error::HostNotFound => PlatformError::Io("host not found".to_owned()),
        ureq::Error::ConnectionFailed => PlatformError::Io("connection failed".to_owned()),
        ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => {
            PlatformError::Io("too many or failed redirects".to_owned())
        }
        ureq::Error::BodyExceedsLimit(_) => {
            PlatformError::Io("response is larger than the allowed size".to_owned())
        }
        ureq::Error::Io(e) => describe_io(&e),
        ureq::Error::Tls(_) | ureq::Error::Pem(_) | ureq::Error::Rustls(_) => {
            PlatformError::Io("TLS failure: certificate or handshake rejected".to_owned())
        }
        ureq::Error::StatusCode(_) | ureq::Error::Protocol(_) => {
            PlatformError::Io("the server broke the HTTP protocol".to_owned())
        }
        // Other and future variants: the category only
        _ => PlatformError::Io("transport error".to_owned()),
    }
}

/// An I/O error as a message that names its kind, never its text (the OS text can carry host names).
fn describe_io(error: &std::io::Error) -> PlatformError {
    // The abort marker is a cancel
    if is_abort(error) {
        return PlatformError::Cancelled;
    }
    PlatformError::Io(format!("network I/O failure ({:?})", error.kind()))
}
