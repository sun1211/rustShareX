//! A stop reaches the request in flight: the transport and the engine hand the task's cancel token to the platform HTTP
//! client, whose contract is "a set cancel token is `Cancelled`" (`HttpOptions::cancel`), so a stopped upload ends at
//! once and not when the host finally answers. Ported from: `$TS` (`StopUploads` aborts the request's `AbortSignal`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_feature_upload::config::MemoryStore;
use sx_feature_upload::engine::{Refused, UploadServices};
use sx_feature_upload::transport::PlatformTransport;
use sx_http_codec::{Body, HttpMethod, HttpRequest};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::FakeClock;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest as WireRequest, HttpResponse};
use sx_sharex_json::read_json;
use sx_uploaders::request::{Transport, TransportError};

/// How long the host holds a request when nobody stops it: far longer than any test waits.
const HOLD: Duration = Duration::from_secs(20);

/// A host that holds every request until the cancel token is set, as the native client's contract says it is
/// answered, or until [`HOLD`] passes and it answers with a link.
#[derive(Clone, Default)]
struct HoldingClient {
    /// How many requests reached the host.
    calls: Arc<AtomicUsize>,
}

impl HttpClient for HoldingClient {
    fn request(&self, _request: &WireRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let started = Instant::now();
        // Wait for the host's answer, looking at the token like the native client does
        loop {
            // A set token ends the request as a cancel
            if options.cancel.is_some_and(|c| c.is_cancelled()) {
                return Err(PlatformError::Cancelled);
            }
            // The host answers at last
            if started.elapsed() >= HOLD {
                return Ok(HttpResponse {
                    status: 200,
                    body: br#"{"link":"https://cdn.example.test/slow.png"}"#.to_vec(),
                    ..HttpResponse::default()
                });
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// A POST with a small body.
fn post() -> HttpRequest {
    HttpRequest {
        method: HttpMethod::Post,
        url: "https://h.test/upload".to_owned(),
        headers: Vec::new(),
        body: Body::Bytes(b"12345678".to_vec()),
    }
}

/// The engine over `client` with one custom file uploader that posts to `h.test`.
fn engine(client: HoldingClient) -> UploadServices {
    let doc = read_json(
        r#"{"CustomUploadersList":[{"Version":"17.0.0","Name":"e2e","DestinationType":"FileUploader",
        "RequestMethod":"POST","RequestURL":"https://h.test/upload","Body":"MultipartFormData",
        "FileFormName":"file","URL":"{json:link}"}],"CustomFileUploaderSelected":0}"#,
    )
    .unwrap();
    UploadServices::new(
        Arc::new(client),
        Arc::new(MemoryStore::new(doc)),
        Arc::new(FakeClock::new(1_700_000_000_000, 0)),
    )
}

/// Sets `token` after `ms`, from another thread (the Stop button).
fn stop_after(token: &CancelToken, ms: u64) -> std::thread::JoinHandle<()> {
    let token = token.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        token.cancel();
    })
}

/// Covers: [FS-04-01]
/// Failure path: the host holds the request, the user stops: the transport answers `Cancelled` within a moment.
#[test]
fn a_stop_during_a_held_request_ends_the_transport_send_at_once() {
    let client = HoldingClient::default();
    let transport = PlatformTransport::new(Arc::new(client.clone()));
    let token = CancelToken::default();
    let stopper = stop_after(&token, 150);
    let started = Instant::now();
    let answer = transport.send_cancellable(&post(), &mut |_, _| {}, Some(&token));
    stopper.join().unwrap();
    // 1. It is a cancel, not a failure and not the host's late answer
    assert!(matches!(answer, Err(TransportError::Cancelled)), "{answer:?}");
    // 2. It came right after the stop, long before the host would have answered
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(client.calls.load(Ordering::SeqCst), 1);
}

/// Edge case: no token means no change: the plain `Transport::send` waits for the host's answer.
#[test]
fn without_a_token_the_send_is_the_plain_one() {
    // A host that answers at once
    #[derive(Clone)]
    struct Quick;
    impl HttpClient for Quick {
        fn request(&self, _r: &WireRequest, _o: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
            Ok(HttpResponse {
                status: 200,
                body: b"ok".to_vec(),
                ..HttpResponse::default()
            })
        }
    }
    let transport = PlatformTransport::new(Arc::new(Quick));
    // Both entry points answer the same
    let plain = transport.send(&post(), &mut |_, _| {}).expect("sent");
    let token = CancelToken::default();
    let with_token = transport
        .send_cancellable(&post(), &mut |_, _| {}, Some(&token))
        .expect("sent");
    assert_eq!(
        (plain.response.status, plain.response.body.clone()),
        (200, b"ok".to_vec())
    );
    assert_eq!(with_token.response.body, plain.response.body);
    // A token that is already set refuses before anything is sent
    token.cancel();
    let refused = transport.send_cancellable(&post(), &mut |_, _| {}, Some(&token));
    assert!(matches!(refused, Err(TransportError::Cancelled)), "{refused:?}");
}

/// Covers: [FS-04-01]
/// The engine: the host holds the upload, the task's token is set: the engine answers `Cancelled` at once, whatever
/// destination step it was in.
#[test]
fn a_stop_during_a_held_upload_ends_the_engine_run_at_once() {
    let client = HoldingClient::default();
    let services = engine(client.clone());
    let token = CancelToken::default();
    let stopper = stop_after(&token, 150);
    let started = Instant::now();
    let answer = services.upload("file:CustomFileUploader", "a.png", b"PIXELS", Some(0), &token);
    stopper.join().unwrap();
    // 1. The upload ended as a stop, not as an error text and not as the late link
    assert_eq!(answer.unwrap_err(), Refused::Cancelled);
    // 2. At once: the host would have held it for 20 s
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    // 3. The request did reach the host first, so the stop really interrupted it
    assert_eq!(client.calls.load(Ordering::SeqCst), 1);
}

/// Edge case: a token that is never set changes nothing, and one that is set before the call refuses the upload.
#[test]
fn an_unset_token_lets_the_upload_finish_and_a_set_one_refuses_it() {
    // 1. A host that answers at once: the upload completes with its link
    #[derive(Clone)]
    struct Quick;
    impl HttpClient for Quick {
        fn request(&self, _r: &WireRequest, _o: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
            Ok(HttpResponse {
                status: 200,
                body: br#"{"link":"https://cdn.example.test/a.png"}"#.to_vec(),
                ..HttpResponse::default()
            })
        }
    }
    let doc = read_json(
        r#"{"CustomUploadersList":[{"Version":"17.0.0","Name":"e2e","DestinationType":"FileUploader",
        "RequestMethod":"POST","RequestURL":"https://h.test/upload","Body":"MultipartFormData",
        "FileFormName":"file","URL":"{json:link}"}],"CustomFileUploaderSelected":0}"#,
    )
    .unwrap();
    let services = UploadServices::new(
        Arc::new(Quick),
        Arc::new(MemoryStore::new(doc)),
        Arc::new(FakeClock::new(1_700_000_000_000, 0)),
    );
    let token = CancelToken::default();
    let outcome = services
        .upload("file:CustomFileUploader", "a.png", b"PIXELS", Some(0), &token)
        .unwrap();
    assert_eq!(outcome.url.as_deref(), Some("https://cdn.example.test/a.png"));
    // 2. A token set beforehand stops the upload before the host is asked
    token.cancel();
    assert_eq!(
        services
            .upload("file:CustomFileUploader", "a.png", b"PIXELS", Some(0), &token)
            .unwrap_err(),
        Refused::Cancelled
    );
}
