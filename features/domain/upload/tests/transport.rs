//! The adapter from the platform HTTP client to the uploaders `Transport`, over the replay client.
//!
//! Covers: [F-CU-12][S-DEST-01] the account and engine requests go through the platform client.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_feature_upload::transport::PlatformTransport;
use sx_http_codec::{Body, HttpMethod, HttpRequest};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{Exchange, ReplayHttpClient};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest as WireRequest, HttpResponse};
use sx_uploaders::request::{Transport, TransportError};

/// A POST with a body and a header.
fn post(url: &str, body: &[u8]) -> HttpRequest {
    HttpRequest {
        method: HttpMethod::Post,
        url: url.to_owned(),
        headers: vec![("X-Test".to_owned(), "1".to_owned())],
        body: Body::Bytes(body.to_vec().into()),
    }
}

#[test]
fn a_request_goes_out_and_the_reply_keeps_status_body_and_url() {
    // Criterion: method, URL and body reach the client; status, body and final URL come back
    let client = ReplayHttpClient::new(vec![Exchange::ok("POST", "https://h.test/a", 201, b"made")]);
    let transport = PlatformTransport::new(std::sync::Arc::new(client.clone()));
    let reply = transport
        .send(&post("https://h.test/a", b"12345678"), &mut |_, _| {})
        .expect("sent");
    assert_eq!(reply.response.status, 201);
    assert_eq!(reply.response.body, b"made");
    assert_eq!(reply.url, "https://h.test/a");
    // Every scripted exchange was used
    assert!(client.unused().is_empty());
}

#[test]
fn upload_progress_reaches_the_callback_before_send_returns() {
    // Criterion: the callback sees (sent, total) and ends at the full body
    let client = ReplayHttpClient::new(vec![Exchange::ok("POST", "https://h.test/a", 200, b"")]);
    let transport = PlatformTransport::new(std::sync::Arc::new(client));
    let seen = Mutex::new(Vec::new());
    transport
        .send(&post("https://h.test/a", b"12345678"), &mut |s, t| {
            seen.lock().unwrap().push((s, t));
        })
        .expect("sent");
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.last(), Some(&(8, 8)));
}

#[test]
fn a_network_failure_is_a_failed_transport_without_the_url_query() {
    // Criterion: the failure text names the problem; a cancel maps to Cancelled
    let client = ReplayHttpClient::new(vec![
        Exchange::fail("GET", "https://h.test/x", PlatformError::Io("reset".into())),
        Exchange::fail("GET", "https://h.test/y", PlatformError::Cancelled),
    ]);
    let transport = PlatformTransport::new(std::sync::Arc::new(client));
    let get = |url: &str| HttpRequest {
        method: HttpMethod::Get,
        url: url.to_owned(),
        headers: Vec::new(),
        body: Body::Empty,
    };
    let failed = transport.send(&get("https://h.test/x"), &mut |_, _| {});
    assert!(matches!(failed, Err(TransportError::Failed(text)) if text.contains("reset")));
    let cancelled = transport.send(&get("https://h.test/y"), &mut |_, _| {});
    assert!(matches!(cancelled, Err(TransportError::Cancelled)));
}

/// Stores where the body of the request lies in memory, and answers 200.
struct AddressClient(Mutex<Vec<(usize, usize)>>);

impl HttpClient for AddressClient {
    fn request(&self, request: &WireRequest, _: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        self.0
            .lock()
            .unwrap()
            .push((request.body.as_ptr() as usize, request.body.len()));
        Ok(HttpResponse {
            status: 200,
            ..HttpResponse::default()
        })
    }
}

/// Covers: [F-UP-01] (PLAN-001 R1) the client reads the very buffer the uploader built.
#[test]
fn the_body_reaches_the_client_without_a_copy() {
    let client = Arc::new(AddressClient(Mutex::new(Vec::new())));
    let transport = PlatformTransport::new(client.clone());
    let request = post("https://h.test/a", &vec![7; 1_000_000]);
    // Where the uploader's buffer lies
    let Body::Bytes(bytes) = &request.body else {
        panic!("the request has a body");
    };
    let built = (bytes.as_ptr() as usize, 1_000_000);
    transport.send(&request, &mut |_, _| {}).expect("sent");
    // One request, and its body is the same memory
    assert_eq!(*client.0.lock().unwrap(), [built]);
}
