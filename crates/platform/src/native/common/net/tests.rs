//! Native HTTP client against a local real server (R7-01). Run with
//! `cargo test -p sx-platform --features native-tests -- --ignored net`.
//!
//! Covers: [F-HTTP-CONTRACT, F-UP-26]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::test_server::{self, Server};
use super::{NativeHttpClient, NativeHttpConfig};
use crate::contract;
use crate::error::PlatformError;
use crate::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};

/// A client with the default settings.
fn client() -> NativeHttpClient {
    NativeHttpClient::new(NativeHttpConfig::default()).unwrap()
}

/// A request with `method` and `url` that follows redirects.
fn req(method: &str, url: &str) -> HttpRequest {
    HttpRequest {
        method: method.into(),
        url: url.into(),
        follow_redirects: true,
        ..HttpRequest::default()
    }
}

/// Sends `request` with no options.
fn send(c: &NativeHttpClient, request: &HttpRequest) -> Result<HttpResponse, PlatformError> {
    c.request(request, &HttpOptions::default())
}

/// Text of a response body.
fn text(r: &HttpResponse) -> String {
    String::from_utf8_lossy(&r.body).into_owned()
}

/// Value of header `name` (case-insensitive) of a response.
fn header(r: &HttpResponse, name: &str) -> Option<String> {
    r.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
}

/// Counts requests the server saw for a path.
fn hits(s: &Server, line: &str) -> usize {
    s.stats
        .lines
        .lock()
        .unwrap()
        .iter()
        .filter(|l| *l == line)
        .count()
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_contract_http_client_suite() {
    // The generic suite of R1-11 runs unchanged against the real client
    let s = test_server::start();
    contract::http_client(
        &client(),
        &format!("{}/ok", s.base),
        &format!("{}/missing", s.base),
        &format!("{}/echo", s.base),
    );
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_methods_headers_and_body_roundtrip() {
    let s = test_server::start();
    let c = client();
    // Every method the trait names reaches the server with its custom header
    for method in ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
        let mut r = req(method, &format!("{}/headers", s.base));
        r.headers = vec![("X-Probe".into(), "abc".into())];
        let got = send(&c, &r).unwrap();
        assert_eq!(got.status, 200, "{method}");
        let body = text(&got);
        assert!(body.contains(&format!("method: {method}")), "{method}: {body}");
        assert!(body.contains("x-probe: abc"), "{body}");
    }
    // HEAD carries no body but a status and headers
    let head = send(&c, &req("HEAD", &format!("{}/ok", s.base))).unwrap();
    assert_eq!(head.status, 200);
    assert!(head.body.is_empty());
    // A body goes out byte for byte, including NUL and CRLF
    let mut post = req("POST", &format!("{}/echo", s.base));
    post.body = vec![0, 13, 10, 255, 0, 7].into();
    assert_eq!(send(&c, &post).unwrap().body, vec![0, 13, 10, 255, 0, 7]);
    // An empty POST is valid and answers
    let empty = send(&c, &req("POST", &format!("{}/echo", s.base))).unwrap();
    assert_eq!((empty.status, empty.body.len()), (200, 0));
    // The default User-Agent applies only when the request sets none
    let with_ua = NativeHttpClient::new(NativeHttpConfig {
        user_agent: "ShareX-Test/1".into(),
        ..NativeHttpConfig::default()
    })
    .unwrap();
    let ua = text(&send(&with_ua, &req("GET", &format!("{}/headers", s.base))).unwrap());
    assert!(ua.contains("user-agent: ShareX-Test/1"), "{ua}");
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_error_statuses_are_data() {
    let s = test_server::start();
    let c = client();
    // 4xx and 5xx never become errors and keep their body
    for code in [400u16, 401, 403, 404, 429, 500, 503] {
        let got = send(&c, &req("GET", &format!("{}/status/{code}", s.base))).unwrap();
        assert_eq!(got.status, code);
        assert_eq!(text(&got), "status");
    }
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_redirects_follow_stop_and_loop() {
    let s = test_server::start();
    let c = client();
    let target = format!("{}/ok", s.base);
    // Every redirect status moves to the target and reports the final URL
    for code in [301, 302, 303, 307, 308] {
        let got = send(
            &c,
            &req("GET", &format!("{}/redirect?to={target}&code={code}", s.base)),
        )
        .unwrap();
        assert_eq!((got.status, text(&got)), (200, "ok".to_owned()), "{code}");
        assert_eq!(got.url, target, "{code}");
    }
    // With follow_redirects off the 302 is returned as data with its Location
    let mut stop = req("GET", &format!("{}/redirect?to={target}&code=302", s.base));
    stop.follow_redirects = false;
    let got = send(&c, &stop).unwrap();
    assert_eq!(got.status, 302);
    assert_eq!(header(&got, "location").as_deref(), Some(target.as_str()));
    // A redirect loop ends with an error after the hop limit, not forever
    let looped = send(&c, &req("GET", &format!("{}/loop", s.base)));
    assert!(matches!(looped, Err(PlatformError::Io(_))), "{looped:?}");
    assert!(hits(&s, "GET /loop") <= 12);
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_redirect_to_another_host_drops_authorization() {
    let s = test_server::start();
    let c = client();
    // Same server through another host name: the credential must not follow the redirect
    let port = s.base.rsplit(':').next().unwrap();
    let target = format!("http://localhost:{port}/headers");
    let mut r = req("GET", &format!("{}/redirect?to={target}", s.base));
    r.headers = vec![("Authorization".into(), "Bearer secret-token".into())];
    let got = send(&c, &r).unwrap();
    assert_eq!(got.status, 200);
    assert!(!text(&got).contains("secret-token"), "{}", text(&got));
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_timeouts_per_request_and_default() {
    let s = test_server::start();
    // A per-request timeout shorter than the answer fails inside a bound, as Io
    let mut r = req("GET", &format!("{}/slow?ms=1500", s.base));
    r.timeout_ms = Some(300);
    let started = Instant::now();
    let got = send(&client(), &r);
    assert!(matches!(got, Err(PlatformError::Io(_))), "{got:?}");
    assert!(
        started.elapsed() < Duration::from_millis(1200),
        "{:?}",
        started.elapsed()
    );
    // The client default applies when the request sets none
    let short = NativeHttpClient::new(NativeHttpConfig {
        default_timeout: Duration::from_millis(300),
        ..NativeHttpConfig::default()
    })
    .unwrap();
    let got = send(&short, &req("GET", &format!("{}/slow?ms=1500", s.base)));
    assert!(matches!(got, Err(PlatformError::Io(_))), "{got:?}");
    // A generous timeout lets the same slow answer through
    let mut ok = req("GET", &format!("{}/slow?ms=200", s.base));
    ok.timeout_ms = Some(5_000);
    assert_eq!(text(&send(&client(), &ok).unwrap()), "late");
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_cancel_before_start_sends_nothing() {
    let s = test_server::start();
    let token = CancelToken::default();
    token.cancel();
    // A token that is already set answers Cancelled without touching the network
    let got = client().request(
        &req("GET", &format!("{}/ok", s.base)),
        &HttpOptions {
            cancel: Some(&token),
            ..HttpOptions::default()
        },
    );
    assert_eq!(got, Err(PlatformError::Cancelled));
    assert_eq!(s.stats.requests.load(Ordering::SeqCst), 0);
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_cancel_mid_upload_stops_the_body() {
    let s = test_server::start();
    let token = CancelToken::default();
    let total: u64 = 128 * 1024 * 1024;
    let mut r = req("POST", &format!("{}/upload", s.base));
    r.body = vec![0xCD; usize::try_from(total).unwrap()].into();
    // Stop pressed after 2 MB went out
    let on_progress = |sent: u64, _total: u64| {
        // Cancel once enough bytes are away
        if sent >= 2 * 1024 * 1024 {
            token.cancel();
        }
    };
    let started = Instant::now();
    let got = client().request(
        &r,
        &HttpOptions {
            on_upload_progress: Some(&on_progress),
            cancel: Some(&token),
            ..HttpOptions::default()
        },
    );
    assert_eq!(got, Err(PlatformError::Cancelled));
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    // Give the server a moment to drain, then check it never saw the whole body
    std::thread::sleep(Duration::from_millis(300));
    let seen = s.stats.uploaded.load(Ordering::SeqCst);
    // Loopback is fast, so the poll interval lets a lot through; the point is the body was cut short
    assert!(seen < total, "server received {seen} of {total}");
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_cancel_mid_download_returns_quickly() {
    let s = test_server::start();
    let token = CancelToken::default();
    let r = req(
        "GET",
        &format!("{}/download?bytes={}", s.base, 200u64 * 1024 * 1024),
    );
    let seen = Mutex::new(0u64);
    // Cancel after 2 MB came in
    let on_progress = |received: u64, _total: Option<u64>| {
        *seen.lock().unwrap() = received;
        // Cancel once enough has arrived
        if received >= 2 * 1024 * 1024 {
            token.cancel();
        }
    };
    let started = Instant::now();
    let got = client().request(
        &r,
        &HttpOptions {
            on_download_progress: Some(&on_progress),
            cancel: Some(&token),
            ..HttpOptions::default()
        },
    );
    assert_eq!(got, Err(PlatformError::Cancelled));
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    // The client stopped reading near the cancel point, not at the end
    assert!(*seen.lock().unwrap() < 64 * 1024 * 1024);
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_cancel_while_waiting_for_the_answer() {
    let s = test_server::start();
    let token = CancelToken::default();
    let canceller = token.clone();
    // The server sits on the request for 3 s; Stop comes after 150 ms
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        canceller.cancel();
    });
    let started = Instant::now();
    let got = client().request(
        &req("GET", &format!("{}/slow?ms=3000", s.base)),
        &HttpOptions {
            cancel: Some(&token),
            ..HttpOptions::default()
        },
    );
    assert_eq!(got, Err(PlatformError::Cancelled));
    // Returned long before the server would have answered
    assert!(
        started.elapsed() < Duration::from_millis(1000),
        "{:?}",
        started.elapsed()
    );
}

#[test]
#[ignore = "needs loopback sockets"]
/// Covers: [F-UP-26] upload progress is monotonic, against one total and ends exact.
fn net_upload_progress_is_monotonic_and_exact() {
    let s = test_server::start();
    // 5 MB plus an odd tail, so the last chunk is short
    let total: usize = 5 * 1024 * 1024 + 123;
    let mut r = req("POST", &format!("{}/upload", s.base));
    // A constant fill is enough: the server counts bytes
    r.body = vec![7u8; total].into();
    // Every callback is recorded for the checks below
    let seen = Mutex::new(Vec::<(u64, u64)>::new());
    let on_progress = |sent: u64, all: u64| seen.lock().unwrap().push((sent, all));
    let got = client()
        .request(
            &r,
            &HttpOptions {
                on_upload_progress: Some(&on_progress),
                ..HttpOptions::default()
            },
        )
        .unwrap();
    assert_eq!(text(&got), format!("received={total}"));
    let seen = seen.lock().unwrap();
    // Several steps, never going back, always against the same total, ending at sent == total
    assert!(seen.len() > 5, "{}", seen.len());
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));
    assert!(seen.iter().all(|(_, all)| *all == total as u64));
    assert_eq!(seen.last().copied(), Some((total as u64, total as u64)));
    assert_eq!(s.stats.uploaded.load(Ordering::SeqCst), total as u64);
}

#[test]
#[ignore = "needs loopback sockets"]
/// Covers: [F-UP-26] the buffer size is the grain of the upload progress: no step is larger than it, and the body arrives whole.
fn net_upload_chunk_size_limits_every_progress_step() {
    let s = test_server::start();
    // 100 000 bytes in slices of 1 000: no HTTP library reads less than that at once, so only the option can make the steps small
    let total: usize = 100_000;
    let mut r = req("POST", &format!("{}/upload", s.base));
    r.body = vec![9u8; total].into();
    let seen = Mutex::new(Vec::<u64>::new());
    let on_progress = |sent: u64, _all: u64| seen.lock().unwrap().push(sent);
    let got = client()
        .request(
            &r,
            &HttpOptions {
                on_upload_progress: Some(&on_progress),
                chunk_size: Some(1_000),
                ..HttpOptions::default()
            },
        )
        .unwrap();
    // 1. The server got every byte
    assert_eq!(text(&got), format!("received={total}"));
    let seen = seen.lock().unwrap();
    // 2. At least 100 steps, none larger than the buffer, ending at the whole body
    let mut before = 0u64;
    // Each step is the difference to the one before
    for sent in seen.iter() {
        assert!(sent - before <= 1_000, "a step of {} bytes", sent - before);
        before = *sent;
    }
    assert!(seen.len() >= 100, "{} steps", seen.len());
    assert_eq!(seen.last().copied(), Some(total as u64));
}

#[test]
#[ignore = "needs loopback sockets"]
/// Covers: [F-UP-26] download progress knows the total and ends complete.
fn net_download_progress_reports_total_and_body() {
    let s = test_server::start();
    let len: u64 = 3 * 1024 * 1024 + 17;
    let seen = Mutex::new(Vec::<(u64, Option<u64>)>::new());
    let on_progress = |got: u64, all: Option<u64>| seen.lock().unwrap().push((got, all));
    let got = client()
        .request(
            &req("GET", &format!("{}/download?bytes={len}", s.base)),
            &HttpOptions {
                on_download_progress: Some(&on_progress),
                ..HttpOptions::default()
            },
        )
        .unwrap();
    // Every byte arrived and has the expected value
    assert_eq!(got.body.len() as u64, len);
    assert!(got.body.iter().all(|b| *b == 0xAB));
    // Progress is monotonic, knows the total from Content-Length and ends complete
    let seen = seen.lock().unwrap();
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));
    assert!(seen.iter().all(|(_, all)| *all == Some(len)));
    assert_eq!(seen.last().copied(), Some((len, Some(len))));
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_multipart_body_passes_through_intact() {
    let s = test_server::start();
    let boundary = "----sxBoundary7MA4YWxkTrZu0gW";
    // A binary file whose bytes contain CRLF and a lookalike boundary prefix
    let mut file = Vec::new();
    // Fill the file with a repeating pattern
    for i in 0..(3 * 1024 * 1024) {
        file.push((i % 251) as u8);
    }
    file.extend_from_slice(b"\r\n--not-the-boundary\r\n");
    let mut body = Vec::new();
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"token\"\r\n\r\nabc\r\n").as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.bin\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&file);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let mut r = req("POST", &format!("{}/multipart", s.base));
    r.headers = vec![(
        "Content-Type".into(),
        format!("multipart/form-data; boundary={boundary}"),
    )];
    r.body = body.into();
    let got = send(&client(), &r).unwrap();
    // The server parsed two parts with the exact file length
    assert_eq!(
        text(&got),
        format!("token||3\nfile|a.bin|{}", file.len()),
        "multipart summary"
    );
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_invalid_requests_and_unreachable_hosts() {
    let c = client();
    // Requests that are malformed are Invalid and never hit the network
    for url in [
        "",
        "/relative/path",
        "example.com/x",
        "ftp://example.com/x",
        "file:///etc/passwd",
    ] {
        let got = send(&c, &req("GET", url));
        assert!(matches!(got, Err(PlatformError::Invalid(_))), "{url}: {got:?}");
    }
    // An unknown method and a header with a line break are Invalid too
    let got = send(&c, &req("BREW", "http://127.0.0.1:9/x"));
    assert!(matches!(got, Err(PlatformError::Invalid(_))), "{got:?}");
    let mut bad = req("GET", "http://127.0.0.1:9/x");
    bad.headers = vec![("X-A".into(), "a\r\nInjected: 1".into())];
    let got = send(&c, &bad);
    assert!(matches!(got, Err(PlatformError::Invalid(_))), "{got:?}");
    // A closed port is an Io failure, and the message leaves out the URL and its query (they may hold secrets)
    let got = send(&c, &req("GET", "http://127.0.0.1:9/x?token=sekrit-value"));
    // The failure carries neither the host nor the secret
    match got {
        Err(PlatformError::Io(message)) => {
            assert!(!message.contains("sekrit-value"), "{message}");
            assert!(!message.contains("127.0.0.1"), "{message}");
        }
        other => panic!("expected Io, got {other:?}"),
    }
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_response_over_the_limit_is_refused() {
    let s = test_server::start();
    let small = NativeHttpClient::new(NativeHttpConfig {
        max_response_bytes: 1024,
        ..NativeHttpConfig::default()
    })
    .unwrap();
    // Known length above the limit is refused before reading it
    let got = send(&small, &req("GET", &format!("{}/download?bytes=100000", s.base)));
    assert!(matches!(got, Err(PlatformError::Io(_))), "{got:?}");
    // At the limit it is accepted
    let got = send(&small, &req("GET", &format!("{}/download?bytes=1024", s.base))).unwrap();
    assert_eq!(got.body.len(), 1024);
    // An unannounced (chunked) body over the limit is cut off while it streams
    let got = send(
        &small,
        &req("GET", &format!("{}/download?bytes=100000&chunked=1", s.base)),
    );
    assert!(matches!(got, Err(PlatformError::Io(_))), "{got:?}");
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_tls_trusts_only_what_it_is_told() {
    let tls = test_server::start_tls();
    // A client that trusts the server's certificate connects and reads the body
    let trusting = NativeHttpClient::new(NativeHttpConfig {
        trusted_roots_der: vec![tls.cert_der.clone()],
        ..NativeHttpConfig::default()
    })
    .unwrap();
    let got = send(&trusting, &req("GET", &format!("{}/x", tls.base))).unwrap();
    assert_eq!((got.status, text(&got)), (200, "ok".to_owned()));
    assert!(got.url.starts_with("https://"));
    // The default client (OS trust store) refuses the unknown certificate and says nothing about the URL
    let got = send(
        &client(),
        &req("GET", &format!("{}/x?key=sekrit-value", tls.base)),
    );
    // Io without the secret is the only acceptable answer
    match got {
        Err(PlatformError::Io(message)) => assert!(!message.contains("sekrit-value"), "{message}"),
        other => panic!("expected Io, got {other:?}"),
    }
    // A client that trusts a different certificate refuses this server as well
    let other = test_server::start_tls();
    let wrong = NativeHttpClient::new(NativeHttpConfig {
        trusted_roots_der: vec![other.cert_der],
        ..NativeHttpConfig::default()
    })
    .unwrap();
    let got = send(&wrong, &req("GET", &format!("{}/x", tls.base)));
    assert!(matches!(got, Err(PlatformError::Io(_))), "{got:?}");
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_bad_proxy_url_is_invalid_at_construction() {
    // A proxy that is not a URL is rejected when the client is built, not on the first request
    let got = NativeHttpClient::new(NativeHttpConfig {
        proxy_url: Some("not a proxy".into()),
        ..NativeHttpConfig::default()
    });
    assert!(matches!(got, Err(PlatformError::Invalid(_))), "{:?}", got.err());
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_parallel_requests_share_one_client() {
    let s = test_server::start();
    let c = client();
    let failures = AtomicBool::new(false);
    // Eight threads upload at once through the same client
    std::thread::scope(|scope| {
        // One thread per body
        for i in 0..8u8 {
            let (c, base, failures) = (&c, &s.base, &failures);
            scope.spawn(move || {
                let mut r = req("POST", &format!("{base}/echo"));
                r.body = vec![i; 100_000].into();
                // Each thread must get its own body back
                let ok = send(c, &r).map(|g| g.body == vec![i; 100_000]).unwrap_or(false);
                // A failed exchange flags the whole test
                if !ok {
                    failures.store(true, Ordering::SeqCst);
                }
            });
        }
    });
    assert!(!failures.load(Ordering::SeqCst));
}

#[test]
#[ignore = "needs loopback sockets"]
fn net_cancel_token_is_polled_through_the_trait_object() {
    // The client takes `&dyn Cancel`: a custom implementation works as well as `CancelToken`
    struct Flag(AtomicBool);
    impl Cancel for Flag {
        fn is_cancelled(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }
    let s = test_server::start();
    let flag = Flag(AtomicBool::new(false));
    let c = client();
    // Not set: the request completes
    let ok = c
        .request(
            &req("GET", &format!("{}/ok", s.base)),
            &HttpOptions {
                cancel: Some(&flag),
                ..HttpOptions::default()
            },
        )
        .unwrap();
    assert_eq!(text(&ok), "ok");
    // Set: Cancelled
    flag.0.store(true, Ordering::SeqCst);
    let got = c.request(
        &req("GET", &format!("{}/ok", s.base)),
        &HttpOptions {
            cancel: Some(&flag),
            ..HttpOptions::default()
        },
    );
    assert_eq!(got, Err(PlatformError::Cancelled));
}
