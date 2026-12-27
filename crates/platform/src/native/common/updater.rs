//! The native `Updater` (card E4, gap G7): downloads an installer through the platform HTTP client, checks its SHA-256,
//! stages it in a folder and records that it is to be applied when the app quits.
//!
//! Original: `GitHubUpdateManager` + `DownloaderForm` (download, then run the installer). Ported from: `$TS updater.ts`
//! (electron-updater checks the published digest of every artifact; one that fails is discarded and never run).
//! The installer swap at quit is R9-11; this type only stages the verified file and remembers the request.

use crate::error::{PlatformError, PlatformResult};
use crate::net::{HttpClient, HttpOptions, HttpRequest};
use crate::updater::{StagedUpdate, Updater};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

/// How long one download may take; an installer is far bigger than a feed answer (the client default is 100 s).
const DOWNLOAD_TIMEOUT_MS: u64 = 30 * 60 * 1000;

/// What the updater remembers.
#[derive(Default)]
struct State {
    /// The verified installer waiting for the next quit.
    staged: Option<StagedUpdate>,
    /// `apply_on_quit` was accepted for the staged update.
    apply_requested: bool,
}

/// Downloads, verifies and stages installers.
pub struct NativeUpdater {
    http: Arc<dyn HttpClient>,
    staging: PathBuf,
    state: Mutex<State>,
}

impl NativeUpdater {
    /// An updater that downloads with `http` and stages under `staging` (created when the first update is staged).
    pub fn new(http: Arc<dyn HttpClient>, staging: PathBuf) -> Self {
        Self {
            http,
            staging,
            state: Mutex::new(State::default()),
        }
    }

    /// True once `apply_on_quit` was accepted; the quit path of R9-11 reads it.
    pub fn apply_requested(&self) -> bool {
        lock(&self.state).apply_requested
    }
}

/// Locks the state; a poisoned lock still holds a usable value.
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The file name of the installer in `url`: its last path segment without query or fragment, reduced to letters, digits,
/// dot, dash and underscore. The URL comes from the feed, so it never picks a folder or a hidden file.
fn file_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let segment = path.rsplit('/').next().unwrap_or(path);
    let name: String = segment
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .collect();
    // A leading dot would hide the file or name a parent folder
    let name = name.trim_start_matches('.');
    // A URL that ends in a slash has no file name
    match name.is_empty() {
        true => "update".to_owned(),
        false => name.to_owned(),
    }
}

/// SHA-256 of `bytes` as lower-case hex.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl NativeUpdater {
    /// The bytes served at `url`; any failure is an `Io` error (never `Invalid`, which means a digest mismatch).
    fn download(&self, url: &str) -> PlatformResult<Vec<u8>> {
        let request = HttpRequest {
            method: "GET".to_owned(),
            url: url.to_owned(),
            headers: Vec::new(),
            body: Vec::new().into(),
            timeout_ms: Some(DOWNLOAD_TIMEOUT_MS),
            follow_redirects: true,
        };
        // A transport failure keeps its reason but never claims the file was tampered with
        let response = self
            .http
            .request(&request, &HttpOptions::default())
            .map_err(|e| PlatformError::Io(format!("the download failed: {e}")))?;
        // Only 200 carries the installer; an error page must not be staged
        if response.status != 200 {
            return Err(PlatformError::Io(format!(
                "the download answered HTTP {}",
                response.status
            )));
        }
        Ok(response.body)
    }
}

impl Updater for NativeUpdater {
    fn stage(&self, version: &str, url: &str, sha256: &str) -> PlatformResult<StagedUpdate> {
        let bytes = self.download(url)?;
        // The digest is checked before anything is written, so a mismatch leaves no file behind
        if !sha256_hex(&bytes).eq_ignore_ascii_case(sha256.trim()) {
            return Err(PlatformError::Invalid("digest mismatch".to_owned()));
        }
        // The verified bytes are the file the installer will run
        std::fs::create_dir_all(&self.staging)
            .map_err(|e| PlatformError::Io(format!("cannot create the staging folder: {}", e.kind())))?;
        let path = self.staging.join(file_name(url));
        // A write that fails half way must not leave a file that looks like an installer
        if let Err(e) = std::fs::write(&path, &bytes) {
            let _ = std::fs::remove_file(&path);
            return Err(PlatformError::Io(format!(
                "cannot write the update: {}",
                e.kind()
            )));
        }
        let update = StagedUpdate {
            version: version.to_owned(),
            path,
        };
        // A newer stage replaces the older one, and its apply request starts over
        *lock(&self.state) = State {
            staged: Some(update.clone()),
            apply_requested: false,
        };
        Ok(update)
    }

    fn pending(&self) -> PlatformResult<Option<StagedUpdate>> {
        Ok(lock(&self.state).staged.clone())
    }

    fn apply_on_quit(&self) -> PlatformResult<()> {
        let mut state = lock(&self.state);
        // Nothing staged, nothing to apply
        if state.staged.is_none() {
            return Err(PlatformError::NotFound("staged update".to_owned()));
        }
        state.apply_requested = true;
        Ok(())
    }
}
