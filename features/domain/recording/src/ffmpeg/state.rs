//! Slices of the FFmpeg part of the recording feature. Paths are user content, so they are skipped when the state
//! is inspected (convention §13); the inspect view shows phase, kind, version and keys only.

use crate::ffmpeg::install::InstallDeps;
use crate::ffmpeg::locate::{FfmpegStatus, Location, Locator};
use crate::ffmpeg::source::Arch;
use serde::{Serialize, Serializer};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::CancelToken;
use sx_contracts::os::Os;
use sx_platform::bundle::Platform;
use sx_platform::fs::{FileSystem, Paths};
use sx_platform::net::HttpClient;
use sx_platform::process::ProcessRunner;

/// Largest FFmpeg download accepted (the Windows build is about 100 MB).
pub const MAX_DOWNLOAD_BYTES: u64 = 500 * 1024 * 1024;

/// The platform pieces the FFmpeg jobs use. Jobs do not receive the platform bundle yet, so the composition root
/// hands the pieces over when it builds the feature.
pub struct FfmpegDeps {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// Downloads and the update feed.
    pub http: Arc<dyn HttpClient>,
    /// Probes, `tar`, `chmod`.
    pub process: Arc<dyn ProcessRunner>,
    /// Well-known folders.
    pub paths: Arc<dyn Paths>,
    /// The running OS.
    pub os: Os,
    /// The CPU family.
    pub arch: Arch,
    /// The value of `PATH`, read by the composition root (the platform traits have no environment access).
    pub path_env: String,
    /// Largest accepted download.
    pub max_download_bytes: u64,
    /// Cancel token of the running download; replaced by each new download.
    pub download_cancel: Mutex<CancelToken>,
}

impl FfmpegDeps {
    /// Deps taken from the platform bundle.
    pub fn new(platform: &Platform, os: Os, arch: Arch, path_env: String) -> Self {
        Self {
            fs: Arc::clone(&platform.fs),
            http: Arc::clone(&platform.http),
            process: Arc::clone(&platform.process),
            paths: Arc::clone(&platform.paths),
            os,
            arch,
            path_env,
            max_download_bytes: MAX_DOWNLOAD_BYTES,
            download_cancel: Mutex::default(),
        }
    }

    /// The folder of the app's own copy.
    pub fn app_folder(&self) -> PathBuf {
        self.paths.data().join("ffmpeg")
    }

    /// The scratch folder of an install.
    pub fn work_folder(&self) -> PathBuf {
        self.paths.temp().join("ffmpeg-install")
    }

    /// A locator over these deps.
    pub fn locator(&self) -> Locator {
        Locator::new(
            Arc::clone(&self.fs),
            Arc::clone(&self.process),
            self.os,
            self.app_folder().to_string_lossy().into_owned(),
            self.path_env.clone(),
        )
    }

    /// The handles an install needs.
    pub fn install_deps(&self) -> InstallDeps {
        InstallDeps {
            http: Arc::clone(&self.http),
            fs: Arc::clone(&self.fs),
            process: Arc::clone(&self.process),
            os: self.os,
        }
    }

    /// Installs a fresh cancel token for a new download and returns it.
    pub fn new_download_token(&self) -> CancelToken {
        let token = CancelToken::default();
        // A poisoned lock still holds a usable token slot
        *self
            .download_cancel
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = token.clone();
        token
    }

    /// The token of the current download.
    pub fn current_download_token(&self) -> CancelToken {
        self.download_cancel
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Holds [`FfmpegDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct FfmpegEnv(pub Arc<FfmpegDeps>);

impl Serialize for FfmpegEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing in the platform handles is worth showing
        serializer.serialize_unit()
    }
}

/// The FFmpeg options this feature owns until the settings feature exists (`FFmpegOptions.OverrideCLIPath`,
/// `CLIPath`).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegSettings {
    /// Use `cli_path` first.
    pub override_path: bool,
    /// The chosen FFmpeg; a path, so it is not inspectable.
    #[serde(skip)]
    pub cli_path: String,
}

/// Where the FFmpeg flow stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Nothing asked yet.
    #[default]
    Idle,
    /// A check is running.
    Checking,
    /// The user is asked to download, choose or cancel.
    Prompting,
    /// A download is running.
    Downloading,
    /// FFmpeg works.
    Ready,
    /// The user cancelled the prompt.
    GaveUp,
}

/// What the prompt shows about the download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOffer {
    /// Who publishes the build.
    pub provider: &'static str,
    /// Size in megabytes.
    pub size_mb: u32,
    /// The licence.
    pub license: &'static str,
}

/// The newest release the update check found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// The version.
    pub version: String,
    /// Newer than the installed FFmpeg.
    pub available: bool,
    /// Marked a prerelease.
    pub prerelease: bool,
    /// The asset URL.
    pub url: String,
}

/// What the FFmpeg windows show.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegState {
    /// Where the flow stands.
    pub phase: Phase,
    /// `ready`, `missing` or `unusable`; empty before the first check.
    pub status_kind: &'static str,
    /// The found version.
    pub version: Option<String>,
    /// Where the found copy lives.
    pub location: Option<Location>,
    /// The full status, with paths: for commands and jobs, not for inspection.
    #[serde(skip)]
    pub status: Option<FfmpegStatus>,
    /// Translation key of the problem shown in the prompt.
    pub problem: Option<String>,
    /// The English sentence with the path and reason (a path, so not inspectable).
    #[serde(skip)]
    pub problem_detail: Option<String>,
    /// What the download button offers; `None` when there is no build for this system.
    pub offer: Option<DownloadOffer>,
    /// Generation of the newest check or download; an older answer is ignored.
    pub generation: u64,
    /// The newest release, once checked.
    pub update: Option<UpdateInfo>,
    /// Translation key of the last failure of the update check.
    pub last_error: Option<String>,
}

impl FfmpegState {
    /// Records a check result: kind, version and location follow the status.
    pub fn set_status(&mut self, status: FfmpegStatus) {
        // The summary fields mirror the status
        match &status {
            FfmpegStatus::Ready {
                version, location, ..
            } => {
                self.status_kind = "ready";
                self.version = Some(version.clone());
                self.location = Some(*location);
            }
            FfmpegStatus::Missing => {
                self.status_kind = "missing";
                self.version = None;
                self.location = None;
            }
            FfmpegStatus::Unusable { .. } => {
                self.status_kind = "unusable";
                self.version = None;
                self.location = None;
            }
        }
        self.status = Some(status);
    }
}
