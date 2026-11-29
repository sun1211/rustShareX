//! What the browser shows. Names, paths and addresses are user content, so `state.inspect` shows counters only
//! (convention §13).

use crate::model::RemoteItem;
use crate::service::{ProviderInfo, RemoteStorageService, SharedBackend};
use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;

/// The service and the file system the commands use.
pub struct RemoteDeps {
    /// One session per operation over the backend.
    pub service: RemoteStorageService<SharedBackend>,
    /// Local files for upload and download.
    pub fs: Arc<dyn FileSystem>,
    /// Opens the address of a file in the browser.
    pub launcher: Arc<dyn Launcher>,
}

/// Holds [`RemoteDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct RemoteEnv(pub Arc<RemoteDeps>);

impl Serialize for RemoteEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth showing
        serializer.serialize_unit()
    }
}

/// The browser window's state.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteState {
    /// Counts every change so a window knows when to redraw.
    pub revision: u64,
    /// The window is asked to be open.
    pub open: bool,
    /// Counts the requests to open or close the window, so it follows each request once.
    pub seq: u64,
    /// A listing or an operation is running.
    pub busy: bool,
    /// The chosen provider id (`ftp:0`, `s3`), empty before the first load.
    #[serde(skip)]
    pub provider: String,
    /// The folder shown.
    #[serde(skip)]
    pub path: String,
    /// The providers on offer.
    #[serde(skip)]
    pub providers: Vec<ProviderInfo>,
    /// The listing of the folder.
    #[serde(skip)]
    pub items: Vec<RemoteItem>,
    /// The server's text when the last call failed.
    #[serde(skip)]
    pub error: Option<String>,
    /// The web address asked for last, with a counter so the window copies it once.
    #[serde(skip)]
    pub url: Option<(u64, String)>,
    /// The folder the last probe asked about and whether it holds anything.
    #[serde(skip)]
    pub probe: Option<(String, bool)>,
}
