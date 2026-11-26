//! FFmpeg download, checksum, unpack and install.
//! Ported from: `$TS packages/node/test/ffmpeg.test.ts` ("FFmpeg installer": good archive, wrong checksum, 404,
//! missing binary, cancelled), with a replayed HTTP client and a fake `tar`, plus size-limit and failure paths.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::ArchiveRunner;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::install::{InstallDeps, InstallFailure, install};
use sx_feature_recording::ffmpeg::source::{Arch, source_for};
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};
use sx_platform::error::PlatformError;
use sx_platform::fake::{Exchange, FakeProcessRunner, MemoryFileSystem, ReplayHttpClient};
use sx_platform::fs::FileSystem;
use sx_zip_safe::{ZipEntry, write_zip};

const LIMIT: u64 = 10_000_000;

fn zip_of(name: &str, data: &[u8]) -> Vec<u8> {
    write_zip(&[ZipEntry {
        name: name.to_owned(),
        data: data.to_vec(),
    }])
    .unwrap()
}

struct Rig {
    deps: InstallDeps,
    fs: MemoryFileSystem,
    http: ReplayHttpClient,
}

fn rig(
    os: Os,
    exchanges: Vec<Exchange>,
    process: Option<Arc<dyn sx_platform::process::ProcessRunner>>,
) -> Rig {
    let fs = MemoryFileSystem::new();
    let http = ReplayHttpClient::new(exchanges);
    let process = process.unwrap_or_else(|| Arc::new(FakeProcessRunner::with_fs(fs.clone())));
    Rig {
        deps: InstallDeps {
            http: Arc::new(http.clone()),
            fs: Arc::new(fs.clone()),
            process,
            os,
        },
        fs,
        http,
    }
}

fn run(
    r: &Rig,
    os: Os,
    arch: Arch,
    max: u64,
    cancel: &CancelToken,
) -> Result<std::path::PathBuf, InstallFailure> {
    let source = source_for(os, arch).unwrap();
    install(
        &r.deps,
        &source,
        Path::new("/test/app"),
        Path::new("/test/work"),
        max,
        cancel,
        &|_, _| {},
    )
}

fn windows_exchanges(archive: &[u8], checksum: &str) -> Vec<Exchange> {
    let source = source_for(Os::Windows, Arch::X64).unwrap();
    vec![
        Exchange::ok("GET", source.url, 200, archive),
        Exchange::ok("GET", &source.checksum_url.unwrap(), 200, checksum.as_bytes()),
    ]
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_downloads_verifies_unpacks_and_places_the_binary_with_progress() {
    let archive = zip_of("ffmpeg-7.0-essentials/bin/ffmpeg.exe", b"BIN");
    let sum = digest_hex(DigestAlgorithm::Sha256, &archive);
    let r = rig(
        Os::Windows,
        windows_exchanges(&archive, &format!("{sum}  ffmpeg.zip\n")),
        None,
    );
    let seen = Mutex::new(Vec::new());
    let source = source_for(Os::Windows, Arch::X64).unwrap();
    let path = install(
        &r.deps,
        &source,
        Path::new("/test/app"),
        Path::new("/test/work"),
        LIMIT,
        &CancelToken::default(),
        &|done, total| seen.lock().unwrap().push((done, total)),
    )
    .unwrap();
    assert_eq!(path, Path::new("/test/app").join("ffmpeg.exe"));
    assert_eq!(r.fs.read(&path).unwrap(), b"BIN");
    // Progress reached the caller and ended at the full size
    let seen = seen.lock().unwrap();
    assert_eq!(seen.last().map(|(d, _)| *d), Some(archive.len() as u64));
    // The work folder is gone and every scripted request was made
    assert!(!r.fs.exists(Path::new("/test/work")));
    assert!(r.http.unused().is_empty());
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_wrong_checksum_unpacks_and_installs_nothing() {
    let archive = zip_of("x/bin/ffmpeg.exe", b"BIN");
    let wrong = digest_hex(DigestAlgorithm::Sha256, b"other");
    let r = rig(Os::Windows, windows_exchanges(&archive, &wrong), None);
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()),
        Err(InstallFailure::Checksum)
    );
    // Nothing is installed and the work folder is cleaned
    assert!(!r.fs.exists(Path::new("/test/app")));
    assert!(!r.fs.exists(Path::new("/test/work")));
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_missing_or_unreadable_checksum_is_a_checksum_failure() {
    let archive = zip_of("x/bin/ffmpeg.exe", b"BIN");
    // The checksum file has no hash in it
    let r = rig(Os::Windows, windows_exchanges(&archive, "not a hash"), None);
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()),
        Err(InstallFailure::Checksum)
    );
    // The checksum file is a 404
    let source = source_for(Os::Windows, Arch::X64).unwrap();
    let r = rig(
        Os::Windows,
        vec![
            Exchange::ok("GET", source.url, 200, &archive),
            Exchange::ok("GET", &source.checksum_url.unwrap(), 404, b""),
        ],
        None,
    );
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()),
        Err(InstallFailure::Checksum)
    );
    assert!(!r.fs.exists(Path::new("/test/app")));
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_failed_download_is_a_network_failure() {
    let source = source_for(Os::Windows, Arch::X64).unwrap();
    // A 404
    let r = rig(
        Os::Windows,
        vec![Exchange::ok("GET", source.url, 404, b"nope")],
        None,
    );
    let failure = run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()).unwrap_err();
    assert_eq!(failure, InstallFailure::Network(Some(404)));
    assert_eq!(failure.message(), "The download failed (HTTP 404).");
    // A connection that breaks
    let r = rig(
        Os::Windows,
        vec![Exchange::fail(
            "GET",
            source.url,
            PlatformError::Io("reset".into()),
        )],
        None,
    );
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()),
        Err(InstallFailure::Network(None))
    );
    assert!(!r.fs.exists(Path::new("/test/app")));
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_archive_without_the_binary_is_an_extract_failure() {
    let archive = zip_of("x/readme.txt", b"hi");
    let sum = digest_hex(DigestAlgorithm::Sha256, &archive);
    let r = rig(Os::Windows, windows_exchanges(&archive, &sum), None);
    let failure = run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()).unwrap_err();
    assert_eq!(failure, InstallFailure::Extract);
    assert_eq!(failure.message(), "The archive does not contain FFmpeg.");
    // Edge: bytes that are no archive at all
    let junk = b"not a zip".to_vec();
    let sum = digest_hex(DigestAlgorithm::Sha256, &junk);
    let r = rig(Os::Windows, windows_exchanges(&junk, &sum), None);
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, LIMIT, &CancelToken::default()),
        Err(InstallFailure::Extract)
    );
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_cancelled_before_and_during_the_download() {
    let source = source_for(Os::Windows, Arch::X64).unwrap();
    let archive = zip_of("x/bin/ffmpeg.exe", b"BIN");
    // Cancelled before the request: nothing is asked for
    let r = rig(Os::Windows, windows_exchanges(&archive, "x"), None);
    let token = CancelToken::default();
    token.cancel();
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, LIMIT, &token),
        Err(InstallFailure::Cancelled)
    );
    assert_eq!(r.http.unused().len(), 2);
    // Cancelled from the progress callback while the body comes in
    let r = rig(
        Os::Windows,
        vec![Exchange::ok("GET", source.url, 200, &archive)],
        None,
    );
    let token = CancelToken::default();
    let result = install(
        &r.deps,
        &source,
        Path::new("/test/app"),
        Path::new("/test/work"),
        LIMIT,
        &token,
        &|_, _| token.cancel(),
    );
    assert_eq!(result, Err(InstallFailure::Cancelled));
    assert_eq!(InstallFailure::Cancelled.message(), "The download was cancelled.");
    assert!(!r.fs.exists(Path::new("/test/app")));
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_refuses_a_download_over_the_size_limit() {
    let archive = zip_of("x/bin/ffmpeg.exe", &[7u8; 4096]);
    let sum = digest_hex(DigestAlgorithm::Sha256, &archive);
    let r = rig(Os::Windows, windows_exchanges(&archive, &sum), None);
    // A limit below the archive size
    assert_eq!(
        run(&r, Os::Windows, Arch::X64, 100, &CancelToken::default()),
        Err(InstallFailure::TooLarge)
    );
    assert!(!r.fs.exists(Path::new("/test/app")));
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_macos_has_no_checksum_and_makes_one_request() {
    // A zip with the binary at the top level
    let archive = zip_of("ffmpeg", b"MAC");
    let source = source_for(Os::Macos, Arch::Arm64).unwrap();
    let r = rig(
        Os::Macos,
        vec![Exchange::ok("GET", source.url, 200, &archive)],
        None,
    );
    let path = run(&r, Os::Macos, Arch::Arm64, LIMIT, &CancelToken::default()).unwrap();
    assert_eq!(r.fs.read(&path).unwrap(), b"MAC");
    assert!(r.http.unused().is_empty());
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_linux_tar_xz_with_md5_is_unpacked_by_tar_and_made_executable() {
    // The fake tar unpacks two files; the md5 file lists the archive's digest
    let fs = MemoryFileSystem::new();
    let tar = ArchiveRunner::new(&fs, vec![("x-1/ffmpeg", b"ELF"), ("x-1/ffprobe", b"P")], 0);
    let archive = b"fake tar.xz bytes".to_vec();
    // Digest of the archive, as the checksum file publishes it
    let sum = digest_hex(DigestAlgorithm::Md5, &archive);
    let source = source_for(Os::Linux, Arch::X64).unwrap();
    let http = ReplayHttpClient::new(vec![
        Exchange::ok("GET", source.url, 200, &archive),
        Exchange::ok(
            "GET",
            &source.checksum_url.clone().unwrap(),
            200,
            format!("{sum}  ffmpeg.tar.xz").as_bytes(),
        ),
    ]);
    let deps = InstallDeps {
        http: Arc::new(http),
        fs: Arc::new(fs.clone()),
        process: tar.clone(),
        os: Os::Linux,
    };
    let path = install(
        &deps,
        &source,
        Path::new("/test/app"),
        Path::new("/test/work"),
        LIMIT,
        &CancelToken::default(),
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(path, Path::new("/test/app/ffmpeg"));
    assert_eq!(fs.read(&path).unwrap(), b"ELF");
    let calls = tar.calls();
    // The archive went to `tar -xf <archive> -C <dir>` and the result was chmod 755
    assert_eq!(calls[0][..2], ["tar".to_owned(), "-xf".to_owned()]);
    assert_eq!(calls[0][3], "-C");
    assert_eq!(calls[1], ["chmod", "755", "/test/app/ffmpeg"]);
    assert!(!fs.exists(Path::new("/test/work")));
}

/// Covers: [F-REC-24]
#[test]
fn ffmpeg_install_tar_failure_is_an_extract_failure() {
    // A tar that exits with an error
    let fs = MemoryFileSystem::new();
    let tar = ArchiveRunner::new(&fs, vec![("x-1/ffmpeg", b"ELF")], 2);
    let archive = b"fake".to_vec();
    // The checksum is right, so only the unpack fails
    let sum = digest_hex(DigestAlgorithm::Md5, &archive);
    let source = source_for(Os::Linux, Arch::Arm64).unwrap();
    let http = ReplayHttpClient::new(vec![
        Exchange::ok("GET", source.url, 200, &archive),
        Exchange::ok("GET", &source.checksum_url.clone().unwrap(), 200, sum.as_bytes()),
    ]);
    let deps = InstallDeps {
        http: Arc::new(http),
        fs: Arc::new(fs.clone()),
        process: tar,
        os: Os::Linux,
    };
    let result = install(
        &deps,
        &source,
        Path::new("/test/app"),
        Path::new("/test/work"),
        LIMIT,
        &CancelToken::default(),
        &|_, _| {},
    );
    assert_eq!(result, Err(InstallFailure::Extract));
    assert!(!fs.exists(Path::new("/test/app/ffmpeg")));
    assert!(!fs.exists(Path::new("/test/work")));
}
