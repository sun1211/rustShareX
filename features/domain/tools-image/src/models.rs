//! The model manifest and the checksum-verified model download into the Models folder.
//!
//! New in this port: the original ShareX has the user drop `.onnx` files into the Models folder (flow 15 §9), so this
//! download is a labelled addition. A model is only written after its SHA-256 and size match the manifest, through an
//! atomic write, so a failed or tampered download leaves nothing in the folder.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};

/// One downloadable model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelManifestEntry {
    /// Stable id.
    pub id: String,
    /// The file name inside the Models folder (a plain `.onnx` name).
    pub file_name: String,
    /// Where it is fetched from (https).
    pub url: String,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    /// The size in bytes.
    pub size: u64,
    /// The licence the user accepts by downloading.
    pub license: String,
}

/// Why a download failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadError {
    /// The server answered another status than 200.
    Http(u16),
    /// The connection failed or ended early; the text carries no URL.
    Network(String),
    /// The body is not what the manifest promises (length).
    Size,
    /// The SHA-256 does not match the manifest.
    Checksum,
    /// The file could not be written.
    Write(String),
    /// The user cancelled.
    Cancelled,
}

/// Reads the manifest JSON; every entry must be safe to download.
pub fn parse_manifest(json: &str) -> Result<Vec<ModelManifestEntry>, String> {
    let entries: Vec<ModelManifestEntry> =
        serde_json::from_str(json).map_err(|_| "The model manifest is not valid.".to_owned())?;
    // Each entry is checked on its own so one bad row rejects the whole manifest.
    for entry in &entries {
        // The name becomes a path inside the Models folder: no separators, no parent hops, `.onnx` only.
        let plain_name = !entry.file_name.contains(['/', '\\']) && !entry.file_name.starts_with('.');
        // Each row must pass every rule.
        if !plain_name || !entry.file_name.to_lowercase().ends_with(".onnx") {
            // One bad name rejects the manifest.
            return Err("A model file name is not allowed.".to_owned());
        }
        // Models come over TLS only.
        if !entry.url.starts_with("https://") {
            return Err("A model URL must use https.".to_owned());
        }
        // A SHA-256 is 64 hex digits.
        if entry.sha256.len() != 64 || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("A model checksum is not valid.".to_owned());
        }
    }
    Ok(entries)
}

/// The lowercase hex SHA-256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Downloads models over the platform HTTP client into a folder on the platform files.
pub struct ModelDownloader {
    http: Arc<dyn HttpClient>,
    fs: Arc<dyn FileSystem>,
}

impl ModelDownloader {
    /// A downloader over the given client and files.
    pub fn new(http: Arc<dyn HttpClient>, fs: Arc<dyn FileSystem>) -> Self {
        Self { http, fs }
    }

    /// Whether the file of `entry` is already in `folder` with the promised checksum.
    fn present(&self, entry: &ModelManifestEntry, target: &Path) -> bool {
        // An unreadable or missing file is simply not there.
        match self.fs.read(target) {
            Ok(bytes) => sha256_hex(&bytes).eq_ignore_ascii_case(&entry.sha256),
            Err(_) => false,
        }
    }

    /// Fetches `entry` into `folder`; `progress` gets (received, total when known). Returns the model path.
    pub fn download(
        &self,
        entry: &ModelManifestEntry,
        folder: &Path,
        progress: &(dyn Fn(u64, Option<u64>) + Sync),
        cancel: Option<&(dyn Cancel + Sync)>,
    ) -> Result<PathBuf, DownloadError> {
        let target = folder.join(&entry.file_name);
        // A good copy needs no network.
        if self.present(entry, &target) {
            return Ok(target);
        }
        let request = HttpRequest {
            method: "GET".to_owned(),
            url: entry.url.clone(),
            follow_redirects: true,
            ..HttpRequest::default()
        };
        let options = HttpOptions {
            on_download_progress: Some(progress),
            cancel,
            ..HttpOptions::default()
        };
        // Transport failures never echo the URL.
        let response = self.http.request(&request, &options).map_err(|e| match e {
            PlatformError::Cancelled => DownloadError::Cancelled,
            PlatformError::Unsupported(_)
            | PlatformError::Permission(_)
            | PlatformError::NotFound(_)
            | PlatformError::AlreadyExists(_)
            | PlatformError::Io(_)
            | PlatformError::Invalid(_)
            | PlatformError::TimedOut => {
                DownloadError::Network("The model could not be downloaded.".to_owned())
            }
        })?;
        // Anything but 200 is not the model.
        if response.status != 200 {
            return Err(DownloadError::Http(response.status));
        }
        // The length is checked before the (costlier) digest.
        if response.body.len() as u64 != entry.size {
            return Err(DownloadError::Size);
        }
        // The digest decides; a mismatch writes nothing.
        if !sha256_hex(&response.body).eq_ignore_ascii_case(&entry.sha256) {
            return Err(DownloadError::Checksum);
        }
        // Atomic: a reader sees the old file or the complete new one, never a partial.
        self.fs
            .write_atomic(&target, &response.body, false)
            .map_err(|_| DownloadError::Write("The model could not be saved.".to_owned()))?;
        Ok(target)
    }
}
