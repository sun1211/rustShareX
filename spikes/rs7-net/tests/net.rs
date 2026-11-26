//! RS7 acceptance probes (R0-16): upload progress, cancel mid-body and mid-response, timeout, proxy, throughput.
//! Each probe runs against both clients.

use rs7_net::{Metered, Outcome, Pattern, start_server, with_reqwest, with_ureq};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MB: u64 = 1024 * 1024;

fn metered(len: u64, cancel_after: Option<u64>) -> (Metered<Pattern>, Arc<AtomicU64>) {
    let sent = Arc::new(AtomicU64::new(0));
    let body = Metered::new(Pattern::new(len), Arc::clone(&sent), Arc::new(AtomicBool::new(false)), cancel_after);
    (body, sent)
}

#[test]
fn upload_progress_reaches_the_full_length_ureq() {
    let server = start_server();
    let (body, sent) = metered(8 * MB, None);
    let out = with_ureq::upload(&format!("{}/upload", server.base), body, None);
    assert_eq!(out, Outcome::Done(200, "ok".into()));
    assert_eq!(sent.load(Ordering::SeqCst), 8 * MB);
    assert_eq!(server.stats.received.load(Ordering::SeqCst), 8 * MB);
}

#[test]
fn upload_progress_reaches_the_full_length_reqwest() {
    let server = start_server();
    let (body, sent) = metered(8 * MB, None);
    let out = with_reqwest::upload(&format!("{}/upload", server.base), body, None);
    assert_eq!(out, Outcome::Done(200, "ok".into()));
    assert_eq!(sent.load(Ordering::SeqCst), 8 * MB);
    assert_eq!(server.stats.received.load(Ordering::SeqCst), 8 * MB);
}

#[test]
fn cancel_mid_upload_stops_sending_ureq() {
    let server = start_server();
    let (body, sent) = metered(512 * MB, Some(2 * MB));
    let started = Instant::now();
    let out = with_ureq::upload(&format!("{}/upload", server.base), body, None);
    let took = started.elapsed();
    eprintln!("ureq cancel mid-upload: {out:?} after {} bytes in {took:?}", sent.load(Ordering::SeqCst));
    assert!(matches!(out, Outcome::Failed(_)));
    // The client stopped reading its body shortly after the cancel (well below the 512 MB).
    assert!(sent.load(Ordering::SeqCst) < 16 * MB);
    assert!(took < Duration::from_secs(2));
}

#[test]
fn cancel_mid_upload_stops_sending_reqwest() {
    let server = start_server();
    let (body, sent) = metered(512 * MB, Some(2 * MB));
    let started = Instant::now();
    let out = with_reqwest::upload(&format!("{}/upload", server.base), body, None);
    let took = started.elapsed();
    eprintln!("reqwest cancel mid-upload: {out:?} after {} bytes in {took:?}", sent.load(Ordering::SeqCst));
    assert!(matches!(out, Outcome::Failed(_)));
    assert!(sent.load(Ordering::SeqCst) < 16 * MB);
    assert!(took < Duration::from_secs(2));
}

#[test]
fn cancel_mid_download_returns_quickly_ureq() {
    let server = start_server();
    let started = Instant::now();
    let out = with_ureq::download(&format!("{}/download?mb=512", server.base), |t| t >= 2 * MB);
    assert!(matches!(out, Outcome::Failed(m) if m.starts_with("cancelled")));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn cancel_mid_download_returns_quickly_reqwest() {
    let server = start_server();
    let started = Instant::now();
    let out = with_reqwest::download(&format!("{}/download?mb=512", server.base), |t| t >= 2 * MB);
    assert!(matches!(out, Outcome::Failed(m) if m.starts_with("cancelled")));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn timeout_fires_before_a_slow_answer_ureq() {
    let server = start_server();
    let started = Instant::now();
    let out = with_ureq::get(&format!("{}/slow", server.base), Some(Duration::from_millis(300)), None);
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert!(started.elapsed() < Duration::from_millis(1200));
}

#[test]
fn timeout_fires_before_a_slow_answer_reqwest() {
    let server = start_server();
    let started = Instant::now();
    let out = with_reqwest::get(&format!("{}/slow", server.base), Some(Duration::from_millis(300)), None);
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert!(started.elapsed() < Duration::from_millis(1200));
}

#[test]
fn a_configured_http_proxy_receives_the_request_ureq() {
    let proxy = start_server();
    // The target host does not exist: only the proxy can answer.
    let out = with_ureq::get("http://example.invalid/x", Some(Duration::from_secs(3)), Some(&proxy.base));
    // Finding: ureq 3 tunnels even plain http through `CONNECT`, so a forward-only proxy reply is not understood,
    // but the proxy is reached with the tunnel request line.
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert_eq!(proxy.stats.last_line.lock().unwrap().as_str(), "CONNECT example.invalid:80");
}

#[test]
fn a_configured_http_proxy_receives_the_request_reqwest() {
    let proxy = start_server();
    let out = with_reqwest::get("http://example.invalid/x", Some(Duration::from_secs(3)), Some(&proxy.base));
    assert_eq!(out, Outcome::Done(200, "via-proxy".into()));
    assert_eq!(proxy.stats.last_line.lock().unwrap().as_str(), "GET http://example.invalid/x");
}

#[test]
fn connection_refused_is_a_failure_not_a_panic() {
    // Port 1 is closed on every test machine.
    assert!(matches!(with_ureq::get("http://127.0.0.1:1/", Some(Duration::from_secs(2)), None), Outcome::Failed(_)));
    assert!(matches!(with_reqwest::get("http://127.0.0.1:1/", Some(Duration::from_secs(2)), None), Outcome::Failed(_)));
}

#[test]
fn throughput_of_256_mb_over_loopback() {
    let server = start_server();
    let url = format!("{}/upload", server.base);
    let (body, _) = metered(256 * MB, None);
    let t = Instant::now();
    with_ureq::upload(&url, body, None);
    let ureq_up = t.elapsed();
    let (body, _) = metered(256 * MB, None);
    let t = Instant::now();
    with_reqwest::upload(&url, body, None);
    let reqwest_up = t.elapsed();
    let t = Instant::now();
    with_ureq::download(&format!("{}/download?mb=256", server.base), |_| false);
    let ureq_down = t.elapsed();
    let t = Instant::now();
    with_reqwest::download(&format!("{}/download?mb=256", server.base), |_| false);
    let reqwest_down = t.elapsed();
    eprintln!("256 MB upload: ureq {ureq_up:?}, reqwest {reqwest_up:?}; download: ureq {ureq_down:?}, reqwest {reqwest_down:?}");
}
