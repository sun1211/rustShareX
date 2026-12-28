//! Slices of the upload feature. The uploaders document holds secrets (tokens, passwords), so it lives only in the
//! non-serialised environment slice; the inspected state shows counts and the active indexes, nothing else (convention §13).

use crate::accounts::AccountService;
use crate::bridge::SyncedStore;
use crate::config::UploaderConfig;
use crate::custom::{CustomHost, CustomUploaderService, TestOutcome};
use crate::destination_actions::HostActions;
use crate::engine::UploadServices;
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
    /// The logins, lists and links of the destination pages (absent without the platform pieces).
    pub hosts: Option<Arc<HostActions>>,
    /// The folders of the last folder listing (MEGA, OneDrive, Box; user content: never inspected).
    pub folders: Mutex<Vec<Folder>>,
    /// The pickers, the files and the browser of the custom uploader window (absent without the platform pieces).
    pub desktop: Option<Arc<CustomHost>>,
    /// What the last import and test of the custom uploader window answered (user content: never inspected).
    pub custom_last: Mutex<CustomLast>,
    /// The engine the task pipeline uploads through (absent without the platform pieces); the app reads it from the slice to give
    /// it the host of its windows.
    pub services: Option<Arc<UploadServices>>,
}

/// The texts and results of the last import and test of the custom uploader window. They may quote a file or a host's answer,
/// so they stay out of the inspected state; `UploadState::custom` only says that they changed.
#[derive(Debug, Default)]
pub struct CustomLast {
    /// Why the last refused file was refused.
    pub import_error: Option<String>,
    /// What the last test answered; `None` while a test runs or when its job failed.
    pub test: Option<TestOutcome>,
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
    /// The last destination page step that ended (no credentials, no names).
    pub dest: Option<DestOutcome>,
    /// The last request to open the destination settings window, with the page to show.
    pub dest_nav: Option<DestNav>,
    /// How the last import or test of the custom uploader window ended (fixed words and counts, nothing a file or a host said).
    pub custom: Option<CustomOutcome>,
    /// The account whose browser sign-in is being waited for (the Google loopback flow); the S-DEST-02 window is open while it is set.
    pub authorizing: Option<String>,
    /// Counts the account and destination steps that ended, so a window notices each one (and any edit they made).
    pub done_seq: u64,
    /// Steps that talk to a server right now: sign-ins, listings and tests.
    pub running: usize,
}

impl UploadState {
    /// One step that talked to a server ended.
    pub(crate) fn step_ended(&mut self) {
        self.running = self.running.saturating_sub(1);
    }
}

/// How the last destination page step ended (login, list or pick).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DestOutcome {
    /// The step's number in `UploadState::done_seq`, so two equal outcomes in a row are told apart.
    pub seq: u64,
    /// `login` or `list`.
    pub action: String,
    /// The destination page.
    pub page: String,
    /// Whether it worked.
    pub ok: bool,
    /// MEGA asked for the two-factor code.
    pub needs_code: bool,
    /// The text of a failure.
    pub message: Option<String>,
    /// How many items a listing returned.
    pub items: usize,
}

/// How the last import or test of the custom uploader window (S-CU-01) ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomOutcome {
    /// Counts the outcomes, so a window notices each one (two equal outcomes in a row are told apart).
    pub seq: u64,
    /// `import` or `test`.
    pub action: String,
    /// An import: `imported`, `refused` or `nothing`. A test: `completed`, `failed` or `cancelled`.
    pub status: String,
    /// An import: how many uploaders it added. A test: 0.
    pub count: usize,
}

/// A request to open the destination settings window (`NavigateTo(pageId)` of the design).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DestNav {
    /// Counts the requests, so the window follows each one once.
    pub seq: u64,
    /// The page to show, empty to keep the current one.
    pub page: String,
}

/// How the last account step ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountOutcome {
    /// The step's number in `UploadState::done_seq`.
    #[serde(default)]
    pub seq: u64,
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
