//! The `tools-image` feature: the background remover and Analyze image (plan R9-02).
//!
//! The pure steps live in `sx-tools-image` (masks, tensors) and `sx-tools-data` (providers, the analysis service);
//! this crate holds the services that tie them to the Models folder and the window. Inference runs behind
//! [`remover::RemoveProcess`], the AI exchange behind `sx_tools_data::analyze_image::AiHttp` with keys from the secret store.

pub mod analyze_host;
pub mod commands;
pub mod host;
pub mod models;
pub mod real;
pub mod tools;
#[cfg(feature = "ui")]
pub mod ui;

/// The English texts of the image-tool windows.
pub const TOOLS_IMAGE_EN: &str = include_str!("../i18n/en.ftl");
pub mod remover;

use crate::analyze_host::Analysis;
use crate::models::{ModelDownloader, ModelManifestEntry};
use crate::remover::{RemoveProcess, RemoverFiles, RemoverStore};
use serde::{Serialize, Serializer};
use std::sync::{Arc, Mutex};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_tools_data::analyze_image::Clock;

/// Everything the image-tool commands reach the outside through.
pub struct ToolsImageDeps {
    /// The Models folder, pictures and results.
    pub files: Arc<dyn RemoverFiles + Send + Sync>,
    /// The model run (the ML runtime on the CPU pool).
    pub process: Arc<dyn RemoveProcess + Send + Sync>,
    /// The saved remover options.
    pub store: Arc<dyn RemoverStore + Send + Sync>,
    /// The clock that times a removal.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The AI provider access.
    pub analysis: Arc<dyn Analysis + Send + Sync>,
    /// The model download.
    pub downloader: ModelDownloader,
    /// The downloadable models.
    pub manifest: Vec<ModelManifestEntry>,
}

/// Where the model download stands (the status command shows it; the path is a model file, not user content).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum DownloadState {
    /// No download ran yet.
    #[default]
    Idle,
    /// A download runs.
    Running,
    /// The model was verified and stored.
    Done {
        /// The model file.
        path: String,
    },
    /// The download failed or was stopped; `key` is the translation key.
    Failed {
        /// The error key.
        key: String,
    },
}

/// The one model download: its id, progress and the way to stop it.
#[derive(Clone, Debug, Default)]
pub struct DownloadStatus {
    /// The manifest id of the latest download.
    pub id: String,
    /// Where it stands.
    pub state: DownloadState,
    /// Bytes received.
    pub received: u64,
    /// Bytes promised (0 when unknown).
    pub total: u64,
    /// Stops the running download.
    pub stop: sx_contracts::cancel::CancelToken,
}

/// The deps and the last removed picture, behind a slice nothing writes.
#[derive(Clone)]
pub struct ToolsImageEnv {
    /// The outside pieces.
    pub deps: Arc<ToolsImageDeps>,
    /// The last finished removal, waiting for `save` (pixels stay out of the command boundary).
    pub last_png: Arc<Mutex<Option<Vec<u8>>>>,
    /// The model download.
    pub download: Arc<Mutex<DownloadStatus>>,
}

impl Serialize for ToolsImageEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting (and the picture is user content).
        serializer.serialize_unit()
    }
}

/// The feature.
pub struct ToolsImage {
    env: ToolsImageEnv,
}

impl ToolsImage {
    /// The feature over its adapters.
    pub fn new(deps: ToolsImageDeps) -> Self {
        Self::shared(Arc::new(deps))
    }

    /// The feature over deps the windows share.
    pub fn shared(deps: Arc<ToolsImageDeps>) -> Self {
        Self {
            env: ToolsImageEnv {
                deps,
                last_png: Arc::new(Mutex::new(None)),
                download: Arc::new(Mutex::new(DownloadStatus::default())),
            },
        }
    }
}

impl Feature for ToolsImage {
    fn id(&self) -> &'static str {
        "tools-image"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The deps first: commands read them from this slice.
        ins.slice(false, self.env.clone())?;
        commands::install(ins)
    }
}
