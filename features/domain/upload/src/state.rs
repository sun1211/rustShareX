//! Slices of the upload feature. The uploaders document holds secrets (tokens, passwords), so it lives only in the
//! non-serialised environment slice; the inspected state shows counts and the active indexes, nothing else (convention §13).

use crate::config::UploaderConfig;
use crate::custom::CustomUploaderService;
use serde::{Serialize, Serializer};
use std::sync::Arc;

/// The services the commands call (never inspected).
pub struct UploadDeps {
    /// The page fields of the settings window.
    pub config: UploaderConfig,
    /// The custom uploader library.
    pub custom: CustomUploaderService,
}

/// The environment slice: shared handle to the services.
#[derive(Clone)]
pub struct UploadEnv(pub Arc<UploadDeps>);

impl Serialize for UploadEnv {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Services and the document behind them never show in `state.inspect`
        s.serialize_unit()
    }
}

/// What `state.inspect` shows of the upload feature.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadState {
    /// How many custom uploaders exist.
    pub custom_count: usize,
    /// The active custom uploader per destination type (image, text, file, shortener, sharing).
    pub selected: [usize; 5],
}
