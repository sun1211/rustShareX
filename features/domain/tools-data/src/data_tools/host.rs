//! The host of the data tools: the services, the hub and the questions to the user, in one handle.

use super::hub::DataToolsHub;
use crate::hash::host::HashHost;
use crate::indexer::service::{IndexResult, IndexerService};
use crate::metadata::service::{MetadataService, StripResult};
use crate::qr::service::QrService;
use std::sync::Arc;

/// What the tools ask the user and tell the user.
pub trait ToolsIo: Send + Sync {
    /// Asks for a file; `None` when cancelled.
    fn pick_file(&self) -> Option<String>;
    /// Asks for a folder; `None` when cancelled.
    fn pick_folder(&self) -> Option<String>;
    /// Asks where to save, suggesting a file name; `None` when cancelled.
    fn pick_save(&self, suggested: &str) -> Option<String>;
    /// Tells the user a short message.
    fn say(&self, text: &str);
    /// Puts text on the clipboard.
    fn copy_text(&self, text: &str);
}

/// The tools of the data windows.
#[derive(Clone)]
pub struct DataTools {
    hub: DataToolsHub,
    qr: QrService,
    hash: HashHost,
    metadata: MetadataService,
    indexer: IndexerService,
    io: Arc<dyn ToolsIo>,
}

impl DataTools {
    /// The tools over their services.
    pub fn new(
        hub: DataToolsHub,
        qr: QrService,
        hash: HashHost,
        metadata: MetadataService,
        indexer: IndexerService,
        io: Arc<dyn ToolsIo>,
    ) -> Self {
        Self {
            hub,
            qr,
            hash,
            metadata,
            indexer,
            io,
        }
    }

    /// The same tools with the indexer keeping its options in `store` (the app's settings document).
    #[must_use]
    pub fn with_indexer_store(
        mut self,
        store: Arc<dyn crate::indexer::service::IndexerSettingsStore>,
    ) -> Self {
        self.indexer = self.indexer.with_store(store);
        self
    }

    /// The window state.
    pub fn hub(&self) -> &DataToolsHub {
        &self.hub
    }

    /// The QR service.
    pub fn qr(&self) -> &QrService {
        &self.qr
    }

    /// The hash checker.
    pub fn hash(&self) -> &HashHost {
        &self.hash
    }

    /// The metadata service.
    pub fn metadata(&self) -> &MetadataService {
        &self.metadata
    }

    /// The indexer service.
    pub fn indexer(&self) -> &IndexerService {
        &self.indexer
    }

    /// The questions to the user.
    pub fn io(&self) -> &Arc<dyn ToolsIo> {
        &self.io
    }

    /// The `StripMetadata` job: the job's file or a picked one; the user hears the outcome.
    pub fn strip_metadata(&self, file: Option<&str>) {
        // A job without a file asks for one; cancelling does nothing
        let Some(path) = file.map(str::to_owned).or_else(|| self.io.pick_file()) else {
            return;
        };
        // The message follows the outcome
        let message = match self.metadata.strip(&path) {
            StripResult::Done { removed: true } => "Metadata removed.".to_owned(),
            StripResult::Done { removed: false } => "There was no metadata to remove.".to_owned(),
            StripResult::Failed(message) => message,
        };
        self.io.say(&message);
    }

    /// The `IndexFolder` job: the job's folder or a picked one; the text goes to the upload pipeline.
    pub fn index_folder(&self, folder: Option<&str>) {
        // A job without a folder asks for one; cancelling does nothing
        let Some(path) = folder.map(str::to_owned).or_else(|| self.io.pick_folder()) else {
            return;
        };
        // A failure is told, a success is uploaded with its extension
        match self.indexer.generate(&path, None) {
            IndexResult::Done { text, extension, .. } => self.indexer.upload(&text, &extension),
            IndexResult::Failed(message) => self.io.say(&message),
        }
    }
}
