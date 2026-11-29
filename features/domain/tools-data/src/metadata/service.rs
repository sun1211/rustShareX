//! The metadata tool (original `MetadataService`): read the tags of a file and strip them. The container readers and
//! the strip planner are pure (`sx_metadata`); this service connects them to the files the host opens.
//! Ported from: `$TS packages/core/src/services/metadata-service.ts`.

use std::sync::Arc;
use sx_metadata::{
    MetadataFileInfo, MetadataSource, MetadataValue, Patch, StripOutcome, can_strip_metadata,
    detect_metadata_format, plan_strip_metadata, read_metadata,
};

/// The message of a file that does not exist.
const NOT_FOUND: &str = "The file could not be found.";

/// A file opened for reading, with what the file system knows about it.
pub struct OpenedFile {
    /// Random access to its bytes (large media files are never loaded whole).
    pub source: Box<dyn MetadataSource>,
    /// Name, extension and times.
    pub info: MetadataFileInfo,
}

/// Files as the metadata tool needs them.
pub trait MetadataFiles: Send + Sync {
    /// The file opened for reading; `None` when it does not exist.
    fn open(&self, path: &str) -> Option<OpenedFile>;
    /// Replaces the file's bytes (written next to it first, then moved over it).
    fn rewrite(&self, path: &str, bytes: &[u8]) -> Result<(), String>;
    /// Applies the writes in place, in order.
    fn patch(&self, path: &str, patches: &[Patch]) -> Result<(), String>;
}

/// What a read produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataRead {
    /// The file name.
    pub name: String,
    /// The path that was read.
    pub path: String,
    /// The rows, file rows first.
    pub rows: Vec<MetadataValue>,
    /// The file's format can have its metadata removed.
    pub can_strip: bool,
}

/// The outcome of a read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetadataOutcome {
    /// The rows of the file.
    Read(MetadataRead),
    /// Why nothing was read.
    Failed(String),
}

/// The outcome of a strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StripResult {
    /// Stripped; `removed` is false when there was nothing to remove.
    Done {
        /// Whether anything was removed.
        removed: bool,
    },
    /// Why it failed.
    Failed(String),
}

/// The metadata tool over the files of the host.
#[derive(Clone)]
pub struct MetadataService {
    files: Arc<dyn MetadataFiles>,
}

impl MetadataService {
    /// A service over `files`.
    pub fn new(files: Arc<dyn MetadataFiles>) -> Self {
        Self { files }
    }

    /// Reads the rows of `path`.
    pub fn read(&self, path: &str) -> MetadataOutcome {
        // The file must exist
        let Some(file) = self.files.open(path) else {
            return MetadataOutcome::Failed(NOT_FOUND.to_owned());
        };
        // A damaged file shows the reason instead of failing the window
        let rows = match read_metadata(file.source.as_ref(), &file.info, None) {
            Ok(rows) => rows,
            Err(error) => return MetadataOutcome::Failed(error.to_string()),
        };
        let format = detect_metadata_format(&file.source.read(0, 32), &file.info.extension);
        MetadataOutcome::Read(MetadataRead {
            name: file.info.name.clone(),
            path: path.to_owned(),
            rows,
            can_strip: can_strip_metadata(format, &file.info.extension),
        })
    }

    /// Removes all non-essential metadata in place; `removed` is false when there was nothing to remove.
    pub fn strip(&self, path: &str) -> StripResult {
        // Strip needs the file to exist
        let Some(file) = self.files.open(path) else {
            return StripResult::Failed(NOT_FOUND.to_owned());
        };
        // Plan with the file open, apply after closing it (a rewrite replaces the file)
        let planned = plan_strip_metadata(file.source.as_ref(), &file.info.extension, None);
        drop(file);
        // Each case has its own outcome
        let outcome = match planned {
            Ok(outcome) => outcome,
            // Nothing more to do here
            Err(error) => return StripResult::Failed(error.to_string()),
        };
        // Apply the plan: a rewrite replaces the file, patches change it in place
        let (result, removed) = match outcome {
            // A rewrite without output means the file had nothing to strip
            StripOutcome::Rewrite { output: None } => return StripResult::Done { removed: false },
            StripOutcome::Rewrite { output: Some(bytes) } => (self.files.rewrite(path, &bytes), true),
            StripOutcome::Patch { patches } => (self.files.patch(path, &patches), !patches.is_empty()),
        };
        // Each case has its own outcome
        match result {
            Ok(()) => StripResult::Done { removed },
            Err(message) => StripResult::Failed(message),
        }
    }
}
