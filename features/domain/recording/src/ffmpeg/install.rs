//! Download, verify, unpack and place FFmpeg.
//!
//! Original: `FFmpegDownloader` + `FFmpegUpdateChecker` download part. Ported from: `$TS packages/node/src/
//! ffmpeg-installer.ts` (`createNodeFfmpegInstaller`). Added: the download size limit (labelled addition, the
//! `$TS` installer had none).

use crate::ffmpeg::source::{
    ArchiveKind, ChecksumKind, FfmpegSource, checksum_from, ffmpeg_file_name, matches_binary_pattern,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sx_contracts::cancel::Cancel;
use sx_contracts::os::Os;
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_zip_safe::{ReadZipOptions, read_zip};

/// Largest checksum file read; they are one line long.
const MAX_CHECKSUM_BYTES: u64 = 64 * 1024;
/// Deepest folder level searched for the binary and removed from the work folder.
const MAX_DEPTH: usize = 32;
/// Most entries visited while searching an unpacked archive.
const MAX_ENTRIES: usize = 100_000;

/// Why an install failed. The text of each is what the prompt shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallFailure {
    /// The server refused (status) or the connection broke (`None`).
    Network(Option<u16>),
    /// The checksum is missing, unreadable or does not match.
    Checksum,
    /// The archive cannot be read or has no FFmpeg in it, or the binary cannot be placed.
    Extract,
    /// The user cancelled.
    Cancelled,
    /// No download exists for this system.
    Unsupported,
    /// The download is bigger than the allowed size.
    TooLarge,
}

impl InstallFailure {
    /// The sentence shown to the user (`$TS` wording).
    pub fn message(&self) -> String {
        match self {
            Self::Network(Some(status)) => format!("The download failed (HTTP {status})."),
            Self::Network(None) => "The download failed.".to_owned(),
            Self::Checksum => "The download is damaged (the checksum does not match).".to_owned(),
            Self::Extract => "The archive does not contain FFmpeg.".to_owned(),
            Self::Cancelled => "The download was cancelled.".to_owned(),
            Self::Unsupported => "No FFmpeg download is available for this system.".to_owned(),
            Self::TooLarge => "The download is larger than expected.".to_owned(),
        }
    }

    /// The failure a key stands for; a failed HTTP status is not kept in a key, so it reads as a plain network error.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "ffmpeg.failure.network" => Some(Self::Network(None)),
            "ffmpeg.failure.checksum" => Some(Self::Checksum),
            "ffmpeg.failure.extract" => Some(Self::Extract),
            "ffmpeg.failure.cancelled" => Some(Self::Cancelled),
            "ffmpeg.problem.unsupported" => Some(Self::Unsupported),
            "ffmpeg.failure.too_large" => Some(Self::TooLarge),
            _ => None,
        }
    }

    /// The translation key of the failure (state holds keys, never sentences).
    pub fn key(&self) -> &'static str {
        match self {
            Self::Network(_) => "ffmpeg.failure.network",
            Self::Checksum => "ffmpeg.failure.checksum",
            Self::Extract => "ffmpeg.failure.extract",
            Self::Cancelled => "ffmpeg.failure.cancelled",
            Self::Unsupported => "ffmpeg.problem.unsupported",
            Self::TooLarge => "ffmpeg.failure.too_large",
        }
    }
}

/// The platform handles an install uses.
pub struct InstallDeps {
    /// Downloads.
    pub http: Arc<dyn HttpClient>,
    /// Writes the binary and the work folder.
    pub fs: Arc<dyn FileSystem>,
    /// Runs `tar` and `chmod`.
    pub process: Arc<dyn ProcessRunner>,
    /// The OS: names the binary and decides whether it needs `chmod`.
    pub os: Os,
}

/// The user's cancel combined with the size guard: either one stops the request.
struct Guard<'a> {
    user: &'a (dyn Cancel + Sync),
    too_large: AtomicBool,
}

impl Cancel for Guard<'_> {
    fn is_cancelled(&self) -> bool {
        self.user.is_cancelled() || self.too_large.load(Ordering::Acquire)
    }
}

/// Downloads `url` into memory: progress goes to `on_progress`, a body past `max_bytes` stops the transfer.
fn fetch(
    deps: &InstallDeps,
    url: &str,
    max_bytes: u64,
    cancel: &(dyn Cancel + Sync),
    on_progress: &(dyn Fn(u64, Option<u64>) + Sync),
) -> Result<Vec<u8>, InstallFailure> {
    let guard = Guard {
        user: cancel,
        too_large: AtomicBool::new(false),
    };
    // Every progress report also checks the size, so an endless body is cut off early
    let hook = |done: u64, total: Option<u64>| {
        // Past the limit, or announced bigger than the limit
        if done > max_bytes || total.is_some_and(|t| t > max_bytes) {
            guard.too_large.store(true, Ordering::Release);
        }
        on_progress(done, total);
    };
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: url.to_owned(),
        headers: Vec::new(),
        body: Vec::new().into(),
        timeout_ms: None,
        follow_redirects: true,
    };
    let response = deps.http.request(
        &request,
        &HttpOptions {
            on_upload_progress: None,
            on_download_progress: Some(&hook),
            cancel: Some(&guard),
            chunk_size: None,
        },
    );
    // Map the transport result to an install failure
    match response {
        // The client stopped because of the size guard or because the user cancelled
        Err(PlatformError::Cancelled) => Err(if guard.too_large.load(Ordering::Acquire) {
            InstallFailure::TooLarge
        } else {
            InstallFailure::Cancelled
        }),
        Err(_) => Err(InstallFailure::Network(None)),
        // 4xx and 5xx are data, not errors, for the HTTP client
        Ok(r) if !(200..300).contains(&r.status) => Err(InstallFailure::Network(Some(r.status))),
        // A client that ignored the progress hook can still hand over too much
        Ok(r) if r.body.len() as u64 > max_bytes => Err(InstallFailure::TooLarge),
        Ok(r) => Ok(r.body),
    }
}

/// Compares the archive with the checksum file; any problem with the file counts as a mismatch.
fn verify(
    deps: &InstallDeps,
    source: &FfmpegSource,
    archive: &[u8],
    cancel: &(dyn Cancel + Sync),
) -> Result<(), InstallFailure> {
    // A source without a checksum (macOS) is not verified
    let (Some(url), Some(kind)) = (&source.checksum_url, source.checksum) else {
        return Ok(());
    };
    // Fetch the checksum file; its failure is the download's failure
    let text = match fetch(deps, url, MAX_CHECKSUM_BYTES, cancel, &|_, _| {}) {
        Ok(body) => String::from_utf8_lossy(&body).into_owned(),
        // The user's cancel stays a cancel; every other problem fetching the checksum is a damaged download
        Err(InstallFailure::Cancelled) => return Err(InstallFailure::Cancelled),
        Err(_) => return Err(InstallFailure::Checksum),
    };
    // The digest the source publishes
    let algorithm = match kind {
        ChecksumKind::Sha256 => DigestAlgorithm::Sha256,
        ChecksumKind::Md5 => DigestAlgorithm::Md5,
    };
    // The published digest must be readable and equal to the digest of the bytes
    match checksum_from(&text) {
        Some(expected) if expected == digest_hex(algorithm, archive) => Ok(()),
        Some(_) | None => Err(InstallFailure::Checksum),
    }
}

/// The binary's bytes from a zip held in memory.
fn binary_from_zip(archive: &[u8], pattern: &str) -> Result<Vec<u8>, InstallFailure> {
    // A file that is no zip is an extract failure
    let entries = read_zip(archive, &ReadZipOptions::default()).map_err(|_| InstallFailure::Extract)?;
    // The first entry whose path fits the pattern is the binary
    entries
        .into_iter()
        .find(|e| matches_binary_pattern(&e.name, pattern))
        .map(|e| e.data)
        .ok_or(InstallFailure::Extract)
}

/// Finds a file below `root` whose relative path fits `pattern`.
fn find_file(fs: &dyn FileSystem, root: &Path, pattern: &str) -> Option<PathBuf> {
    // Depth-first walk with explicit bounds so a hostile archive cannot run it forever
    let mut stack = vec![(root.to_path_buf(), String::new(), 0usize)];
    let mut visited = 0usize;
    // One folder per turn
    while let Some((dir, relative, depth)) = stack.pop() {
        // An unreadable folder is skipped
        let Ok(entries) = fs.list(&dir) else {
            continue;
        };
        // Every entry of the folder
        for entry in entries {
            visited += 1;
            // Stop on an absurd entry count
            if visited > MAX_ENTRIES {
                // Give up: no binary found within bounds
                return None;
            }
            // The path relative to the root, matched against the pattern
            let rel = if relative.is_empty() {
                entry.name.clone()
            } else {
                format!("{relative}/{}", entry.name)
            };
            let path = dir.join(&entry.name);
            // Folders are queued, files are matched
            if entry.is_dir {
                // Too deep is not searched
                if depth < MAX_DEPTH {
                    stack.push((path, rel, depth + 1));
                }
            } else if matches_binary_pattern(&rel, pattern) {
                // The first match wins
                return Some(path);
            }
        }
    }
    None
}

/// The binary's bytes from a tar.xz, unpacked by the system `tar` into the work folder.
fn binary_from_tar(
    deps: &InstallDeps,
    archive: &[u8],
    pattern: &str,
    work: &Path,
) -> Result<Vec<u8>, InstallFailure> {
    let archive_path = work.join("archive.tar.xz");
    let unpacked = work.join("unpacked");
    // The work folder holds the archive and the unpacked tree
    deps.fs
        .create_dir_all(&unpacked)
        .map_err(|_| InstallFailure::Extract)?;
    deps.fs
        .write_atomic(&archive_path, archive, false)
        .map_err(|_| InstallFailure::Extract)?;
    // `tar -xf archive -C folder`: argv only, no shell
    let mut process = deps
        .process
        .spawn(SpawnRequest {
            program: "tar".to_owned(),
            args: vec![
                "-xf".to_owned(),
                archive_path.to_string_lossy().into_owned(),
                "-C".to_owned(),
                unpacked.to_string_lossy().into_owned(),
            ],
            env: Vec::new(),
            cwd: None,
        })
        .map_err(|_| InstallFailure::Extract)?;
    let output = process.wait().map_err(|_| InstallFailure::Extract)?;
    // A failing tar unpacked nothing usable
    if output.code != Some(0) {
        return Err(InstallFailure::Extract);
    }
    let found = find_file(deps.fs.as_ref(), &unpacked, pattern).ok_or(InstallFailure::Extract)?;
    deps.fs.read(&found).map_err(|_| InstallFailure::Extract)
}

/// Removes a file or a whole folder tree, ignoring failures (cleanup must never hide the real result).
fn remove_tree(fs: &dyn FileSystem, path: &Path, depth: usize) {
    // A missing path needs nothing
    let Ok(stat) = fs.stat(path) else {
        return;
    };
    // Empty the folder first: `delete` only removes files and empty folders
    if stat.is_dir
        && depth < MAX_DEPTH
        && let Ok(entries) = fs.list(path)
    {
        // Children first, so the folder is empty when it is removed
        for entry in entries {
            remove_tree(fs, &path.join(entry.name), depth + 1);
        }
    }
    let _ = fs.delete(path);
}

/// Downloads `source`, verifies it, unpacks it and places the binary in `target`; the work folder is always
/// removed. A checksum failure leaves nothing unpacked or installed.
pub fn install(
    deps: &InstallDeps,
    source: &FfmpegSource,
    target: &Path,
    work: &Path,
    max_bytes: u64,
    cancel: &(dyn Cancel + Sync),
    on_progress: &(dyn Fn(u64, Option<u64>) + Sync),
) -> Result<PathBuf, InstallFailure> {
    // Nothing is requested once the user has already cancelled
    if cancel.is_cancelled() {
        return Err(InstallFailure::Cancelled);
    }
    let result = install_inner(deps, source, target, work, max_bytes, cancel, on_progress);
    // The work folder never stays behind, whatever happened
    remove_tree(deps.fs.as_ref(), work, 0);
    result
}

fn install_inner(
    deps: &InstallDeps,
    source: &FfmpegSource,
    target: &Path,
    work: &Path,
    max_bytes: u64,
    cancel: &(dyn Cancel + Sync),
    on_progress: &(dyn Fn(u64, Option<u64>) + Sync),
) -> Result<PathBuf, InstallFailure> {
    // 1. Download with progress, 2. verify, 3. unpack: each step stops the install on failure
    let archive = fetch(deps, source.url, max_bytes, cancel, on_progress)?;
    verify(deps, source, &archive, cancel)?;
    // The archive kind decides how the binary is taken out
    let binary = match source.archive {
        ArchiveKind::Zip => binary_from_zip(&archive, source.binary_pattern)?,
        ArchiveKind::TarXz => binary_from_tar(deps, &archive, source.binary_pattern, work)?,
    };
    // 4. Place the binary
    let placed = target.join(ffmpeg_file_name(deps.os));
    deps.fs
        .create_dir_all(target)
        .map_err(|_| InstallFailure::Extract)?;
    deps.fs
        .write_atomic(&placed, &binary, false)
        .map_err(|_| InstallFailure::Extract)?;
    // 5. Unix needs the executable bit; the file system trait has no chmod. A failure here shows up as an
    // unusable copy in the next check, so it is not an install failure of its own.
    if deps.os != Os::Windows
        && let Ok(mut chmod) = deps.process.spawn(SpawnRequest {
            program: "chmod".to_owned(),
            args: vec!["755".to_owned(), placed.to_string_lossy().into_owned()],
            env: Vec::new(),
            cwd: None,
        })
    {
        let _ = chmod.wait();
    }
    Ok(placed)
}
