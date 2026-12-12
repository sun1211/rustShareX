//! E4 / R9-11 (gap G7): the native `Updater` downloads an installer through the platform HTTP client, checks its SHA-256,
//! stages it in a folder and marks it to be applied when the app quits.
//!
//! Spec (cited per test): the `Updater` trait docs in `crates/platform/src/updater.rs`, the generic suite
//! `contract::updater` (`crates/platform/src/contract/system.rs:207`), plan `docs/plan/migrations_rust/phase-R9-tools-release.md:133`
//! ("`Updater`: download, verify signature/checksum, stage, apply on quit") and the `$TS` updater tests
//! (`git show 6f1119d1:apps/desktop/test/updater.test.ts:60-70`).
//!
//! Interface the implementation must add (proposed, plan row E4 names only "platform `updater`"): the type
//! `sx_platform::native::common::updater::NativeUpdater` with `NativeUpdater::new(http: Arc<dyn HttpClient>, staging:
//! PathBuf) -> NativeUpdater` and `impl Updater for NativeUpdater`. The network is the HTTP boundary (the replay fake);
//! the digest check and the files are real. Run: `cargo test -p sx-platform --features native-tests --test native_updater`.
#![cfg(feature = "native-tests")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_platform::contract::{self, UpdaterCase};
use sx_platform::error::PlatformError;
use sx_platform::fake::{Exchange, ReplayHttpClient};
use sx_platform::native::common::updater::NativeUpdater;
use sx_platform::updater::Updater;

/// Where the installer is served (never contacted: the HTTP client is the replay fake).
const URL: &str = "https://downloads.example.test/ShareX-macos-arm64.pkg";
/// The installer bytes.
const BYTES: &[u8] = b"abc";
/// FIPS 180-2 appendix B.1: the SHA-256 of "abc", as lower-case hex.
const SHA256_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// A staging folder of this test: empty, removed first and last by the caller.
fn staging(test: &str) -> PathBuf {
    // One folder per test, named after the test and the process, so parallel tests never share files
    let dir = std::env::temp_dir().join(format!("sx-native-updater-{}-{test}", std::process::id()));
    // A folder left by an earlier run must not leak into this one
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The files under `dir` (a missing folder has none).
fn files(dir: &Path) -> Vec<String> {
    // A folder that was never made holds nothing
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// An updater over `exchanges` and the staging folder `dir`.
fn updater(dir: &Path, exchanges: Vec<Exchange>) -> (NativeUpdater, ReplayHttpClient) {
    let http = ReplayHttpClient::new(exchanges);
    (
        NativeUpdater::new(Arc::new(http.clone()), dir.to_path_buf()),
        http,
    )
}

/// One successful download of the installer.
fn download() -> Exchange {
    Exchange::ok("GET", URL, 200, BYTES)
}

/// Covers: [F-UPD-03][F-UPD-08]
///
/// Spec `contract::updater`: nothing is staged at first; applying with nothing staged is refused; a wrong digest is
/// `Invalid` and stages nothing; the right digest stages and `pending()` returns what was staged; applying is then
/// accepted. The staged file holds exactly the downloaded bytes (what the installer will run).
#[test]
fn the_native_updater_passes_the_updater_contract_and_stages_the_exact_bytes() {
    let dir = staging("contract");
    // The contract downloads twice: once with a wrong digest, once with the right one
    let (u, http) = updater(&dir, vec![download(), download()]);
    contract::updater(
        &u,
        &UpdaterCase {
            version: "1.2.3".into(),
            url: URL.into(),
            sha256: SHA256_ABC.into(),
        },
    );
    // 1. What is pending is the staged version, in the staging folder, with the downloaded bytes
    let staged = u.pending().unwrap().unwrap();
    assert_eq!(staged.version, "1.2.3");
    assert!(
        staged.path.starts_with(&dir),
        "{:?} is outside {dir:?}",
        staged.path
    );
    assert_eq!(std::fs::read(&staged.path).unwrap(), BYTES);
    // 2. Both scripted downloads were requested
    assert!(http.unused().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Covers: [F-UPD-08]
///
/// Spec `updater.rs`: "a mismatch is `Invalid` and nothing stays staged"; `updater.test.ts:60-67`: a checksum failure
/// "could not be verified and was discarded" - no file of the rejected download stays on disk.
#[test]
fn a_wrong_digest_is_invalid_and_leaves_no_file_behind() {
    let dir = staging("mismatch");
    let (u, _) = updater(&dir, vec![download()]);
    // 1. The digest of other bytes
    let refused = u.stage("1.2.3", URL, &"0".repeat(64));
    assert!(matches!(refused, Err(PlatformError::Invalid(_))), "{refused:?}");
    // 2. Nothing is pending and nothing was kept in the folder
    assert_eq!(u.pending().unwrap(), None);
    assert_eq!(files(&dir), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Covers: [F-UPD-03][F-UPD-08]
///
/// Spec `updater.test.ts:68-69`: a network failure "keeps its reason" and is reported as a download failure, not as
/// unverifiable (the feature maps `Invalid` to the signature text, every other error to "could not be downloaded"). So
/// an HTTP error status and a transport failure must not be `Invalid`, and they stage nothing.
#[test]
fn a_failed_download_is_not_reported_as_tampering_and_stages_nothing() {
    // The three ways a download can fail
    let failures = [
        // The server answers 404
        Exchange::ok("GET", URL, 404, b"not found"),
        // The server answers 500
        Exchange::ok("GET", URL, 500, b"boom"),
        // The network is down
        Exchange::fail("GET", URL, PlatformError::Io("offline".into())),
    ];
    // Each failure gets its own folder and client
    for (n, exchange) in failures.into_iter().enumerate() {
        let dir = staging(&format!("failure-{n}"));
        let (u, _) = updater(&dir, vec![exchange]);
        let result = u.stage("1.2.3", URL, SHA256_ABC);
        // It is an error that is not a digest mismatch
        assert!(
            matches!(&result, Err(e) if !matches!(e, PlatformError::Invalid(_))),
            "failure {n}: {result:?}"
        );
        // Nothing is staged and nothing is left on disk
        assert_eq!(u.pending().unwrap(), None);
        assert_eq!(files(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Covers: [F-UPD-08]
///
/// Spec `updater.rs`: "checks `sha256` (hex)": the digest is SHA-256 of the whole file. The FIPS 180-2 vector of "abc"
/// stages; the same bytes with the digest of "abd" (one character off) are refused.
#[test]
fn the_digest_is_sha256_of_the_whole_download() {
    let dir = staging("digest");
    let (u, _) = updater(&dir, vec![download(), download()]);
    // 1. One hex digit off: refused
    let mut off = SHA256_ABC.to_owned();
    off.replace_range(63.., "e");
    assert!(matches!(
        u.stage("1.0.0", URL, &off),
        Err(PlatformError::Invalid(_))
    ));
    // 2. The real digest: staged
    assert!(u.stage("1.0.0", URL, SHA256_ABC).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}
