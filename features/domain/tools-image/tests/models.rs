//! Tests of the model manifest and the checksum-verified model download against a real local HTTP server.
//!
//! The download is new in this port (the original ShareX has the user drop `.onnx` files into the Models folder), so it
//! is labelled as an addition in the handoff.

#![allow(clippy::unwrap_used)]

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_feature_tools_image::models::{DownloadError, ModelDownloader, ModelManifestEntry, parse_manifest};
use sx_platform::native::common::net::{NativeHttpClient, NativeHttpConfig};
use sx_platform::native::shell::files::NativeFileSystem;

/// How the fixture server answers.
#[derive(Clone)]
enum Reply {
    /// 200 with the body.
    Body(Vec<u8>),
    /// A status without a body.
    Status(u16),
    /// Announces more bytes than it sends, then closes.
    Truncated(Vec<u8>),
}

/// Starts a one-shot-per-connection server; returns its URL and the number of requests it served.
fn serve(reply: Reply) -> (String, Arc<AtomicU64>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.onnx", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&hits);
    std::thread::spawn(move || {
        // Every connection gets one answer, whatever it asked.
        for stream in listener.incoming() {
            // A failed accept ends the server.
            let Ok(mut stream) = stream else { return };
            let mut head = [0u8; 2048];
            let _ = stream.read(&mut head);
            counter.fetch_add(1, Ordering::SeqCst);
            // The three answers the tests need.
            let bytes = match &reply {
                Reply::Body(b) => [
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        b.len()
                    )
                    .into_bytes(),
                    b.clone(),
                ]
                .concat(),
                Reply::Status(code) => {
                    format!("HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .into_bytes()
                }
                Reply::Truncated(b) => [
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        b.len() + 100
                    )
                    .into_bytes(),
                    b.clone(),
                ]
                .concat(),
            };
            let _ = stream.write_all(&bytes);
        }
    });
    (url, hits)
}

/// The lowercase hex SHA-256 of `bytes`.
fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A fresh Models folder below the target directory.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("models").join(name);
    // Start from nothing so an earlier run cannot satisfy a check.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The downloader over the real HTTP client and files.
fn downloader() -> ModelDownloader {
    ModelDownloader::new(
        Arc::new(NativeHttpClient::new(NativeHttpConfig::default()).unwrap()),
        Arc::new(NativeFileSystem),
    )
}

/// A manifest entry for `url` expecting `bytes`.
fn entry(url: &str, bytes: &[u8]) -> ModelManifestEntry {
    ModelManifestEntry {
        id: "fixture".to_owned(),
        file_name: "fixture.onnx".to_owned(),
        url: url.to_owned(),
        sha256: sha(bytes),
        size: bytes.len() as u64,
        license: "MIT".to_owned(),
    }
}

/// The names in a folder.
fn names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Covers: [F-IMG-REMOVE-DL]
#[test]
fn a_download_with_the_right_checksum_lands_in_the_models_folder() {
    // Scenario: 300 KB of data, served over HTTP.
    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let (url, hits) = serve(Reply::Body(data.clone()));
    let dir = folder("good");
    let seen = std::sync::Mutex::new(0u64);
    let path = downloader()
        .download(
            &entry(&url, &data),
            &dir,
            &|received, _| *seen.lock().unwrap() = received,
            None,
        )
        .unwrap();
    assert_eq!(path, dir.join("fixture.onnx"));
    assert_eq!(std::fs::read(&path).unwrap(), data);
    // Progress reached the full size, and only the model is in the folder (no partial file).
    assert_eq!(*seen.lock().unwrap(), data.len() as u64);
    assert_eq!(names(&dir), vec!["fixture.onnx".to_owned()]);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

/// Covers: [F-IMG-REMOVE-DL]
#[test]
fn a_wrong_checksum_is_refused_and_nothing_is_left_behind() {
    // Scenario: the server sends other bytes than the manifest promises (same length).
    let served = vec![1u8; 1000];
    let promised = vec![2u8; 1000];
    let (url, _) = serve(Reply::Body(served));
    let dir = folder("bad-sum");
    let result = downloader().download(&entry(&url, &promised), &dir, &|_, _| {}, None);
    assert_eq!(result, Err(DownloadError::Checksum));
    assert!(names(&dir).is_empty());
}

/// Covers: [F-IMG-REMOVE-DL]
#[test]
fn a_wrong_size_a_missing_file_and_a_cut_connection_all_fail_cleanly() {
    let data = vec![7u8; 5000];
    let dir = folder("failures");
    // A 404 is a failure with its status, not a model.
    let (url, _) = serve(Reply::Status(404));
    assert_eq!(
        downloader().download(&entry(&url, &data), &dir, &|_, _| {}, None),
        Err(DownloadError::Http(404))
    );
    // The manifest size differs from what arrives.
    let (url, _) = serve(Reply::Body(data.clone()));
    let mut wrong_size = entry(&url, &data);
    wrong_size.size += 1;
    assert_eq!(
        downloader().download(&wrong_size, &dir, &|_, _| {}, None),
        Err(DownloadError::Size)
    );
    // The connection closes before the announced length.
    let (url, _) = serve(Reply::Truncated(data.clone()));
    assert!(matches!(
        downloader().download(&entry(&url, &data), &dir, &|_, _| {}, None),
        Err(DownloadError::Network(_))
    ));
    // A server that is not there.
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead = format!("http://{}/m.onnx", closed.local_addr().unwrap());
    drop(closed);
    assert!(matches!(
        downloader().download(&entry(&dead, &data), &dir, &|_, _| {}, None),
        Err(DownloadError::Network(_))
    ));
    // None of the failures left a file or a partial.
    assert!(names(&dir).is_empty());
}

/// Covers: [F-IMG-REMOVE-DL]
#[test]
fn a_model_that_is_already_there_with_the_right_checksum_is_not_fetched_again() {
    // Scenario: second download of the same model; a corrupt copy is replaced.
    let data = vec![9u8; 2048];
    let (url, hits) = serve(Reply::Body(data.clone()));
    let dir = folder("again");
    let item = entry(&url, &data);
    downloader().download(&item, &dir, &|_, _| {}, None).unwrap();
    downloader().download(&item, &dir, &|_, _| {}, None).unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    // A damaged copy fails the checksum and is fetched again.
    std::fs::write(dir.join("fixture.onnx"), b"damaged").unwrap();
    downloader().download(&item, &dir, &|_, _| {}, None).unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 2);
    assert_eq!(std::fs::read(dir.join("fixture.onnx")).unwrap(), data);
}

/// Covers: [F-IMG-REMOVE-DL]
#[test]
fn the_manifest_accepts_https_entries_and_rejects_unsafe_ones() {
    let ok = r#"[{"id":"u2net","fileName":"u2net.onnx","url":"https://example.com/u2net.onnx",
        "sha256":"0000000000000000000000000000000000000000000000000000000000000000","size":10,"license":"Apache-2.0"}]"#;
    assert_eq!(parse_manifest(ok).unwrap()[0].file_name, "u2net.onnx");
    // Each variation breaks one rule: path in the name, not .onnx, plain http, short digest, not JSON.
    for (from, to) in [
        ("u2net.onnx\",\"url", "../u2net.onnx\",\"url"),
        ("\"fileName\":\"u2net.onnx\"", "\"fileName\":\"u2net.bin\""),
        ("https://example.com", "http://example.com"),
        ("\"sha256\":\"0000", "\"sha256\":\"00"),
    ] {
        assert!(parse_manifest(&ok.replace(from, to)).is_err(), "{to}");
    }
    assert!(parse_manifest("nope").is_err());
}
