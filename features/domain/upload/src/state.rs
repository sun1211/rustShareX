//! Slices of the upload feature. The uploaders document holds secrets (tokens, passwords), so it lives only in the
//! non-serialised environment slice; the inspected state shows counts and the active indexes, nothing else (convention §13).

use crate::accounts::AccountService;
use crate::bridge::SyncedStore;
use crate::config::UploaderConfig;
use crate::custom::CustomUploaderService;
use crate::mega::{DestinationActions, Folder};
use serde::{Deserialize, Serialize, Serializer};
use std::sync::{Arc, Mutex};

/// The services the commands call (never inspected).
pub struct UploadDeps {
    /// The page fields of the settings window.
    pub config: UploaderConfig,
    /// The custom uploader library.
    pub custom: CustomUploaderService,
    /// The link to the settings document (absent over a custom store).
    pub bridge: Option<Arc<SyncedStore>>,
    /// The account flows (absent without the platform pieces).
    pub accounts: Option<Arc<AccountService>>,
    /// The MEGA and destination actions.
    pub actions: Arc<DestinationActions>,
    /// The folders of the last MEGA listing (user content: never inspected).
    pub folders: Mutex<Vec<Folder>>,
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
    /// The last account step that ended (no tokens, no codes).
    pub account: Option<AccountOutcome>,
    /// The last MEGA step that ended (no credentials, no folder names).
    pub mega: Option<MegaOutcome>,
}

/// How the last account step ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountOutcome {
    /// `start`, `complete`, `refresh` or `connect`.
    pub action: String,
    /// The account member.
    pub member: String,
    /// Whether it worked.
    pub ok: bool,
    /// The fixed message of a failure.
    pub message: Option<String>,
}

/// How the last MEGA step ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MegaOutcome {
    /// `login` or `list`.
    pub action: String,
    /// Whether it worked.
    pub ok: bool,
    /// MEGA wants the two-factor code.
    pub needs_code: bool,
    /// The text of a failure.
    pub message: Option<String>,
    /// How many folders the listing returned.
    pub folders: usize,
}
