//! The browser's side: one call per operation, each on its own session that is always closed.
//!
//! Original: `RemoteStorageBrowserViewModel`. Ported from: `$TS services/remote-storage-service.ts`. FTP, FTPS, SFTP and
//! Amazon S3 sit behind one session shape; the backend opens them.

use crate::model::RemoteItem;

/// The message when a server gives none.
pub const FAILED: &str = "The remote storage operation failed.";

/// One entry of the provider combo.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderInfo {
    /// `ftp:<index>` or `s3`.
    pub id: String,
    /// The combo text.
    pub label: String,
    /// Where browsing starts.
    pub root: String,
}

/// What the browser does on one server.
pub trait RemoteSession {
    /// The direct children of a folder.
    fn list(&mut self, path: &str) -> Result<Vec<RemoteItem>, String>;
    /// The content of a file.
    fn download(&mut self, path: &str) -> Result<Vec<u8>, String>;
    /// Writes a file, replacing an existing one.
    fn upload(&mut self, path: &str, bytes: &[u8]) -> Result<(), String>;
    /// Creates a folder.
    fn make_directory(&mut self, path: &str) -> Result<(), String>;
    /// Renames or moves an item.
    fn rename(&mut self, from: &str, to: &str) -> Result<(), String>;
    /// Removes a file, or a folder with its content.
    fn remove(&mut self, path: &str, is_directory: bool) -> Result<(), String>;
    /// The web address of a file, as an upload to the account would produce it.
    fn url(&mut self, path: &str) -> Result<String, String>;
    /// Closes the connection; closing twice is fine.
    fn close(&mut self);
}

/// Opens sessions for provider ids.
pub trait RemoteBackend {
    /// The providers on offer now.
    fn providers(&self) -> Vec<ProviderInfo>;
    /// Opens a session; an empty error text means the generic failure.
    fn open(&self, provider: &str) -> Result<Box<dyn RemoteSession>, String>;
}

/// A backend that can be shared between the kernel's job threads.
pub type SharedBackend = std::sync::Arc<dyn RemoteBackend + Send + Sync>;

impl<T: RemoteBackend + ?Sized> RemoteBackend for std::sync::Arc<T> {
    fn providers(&self) -> Vec<ProviderInfo> {
        (**self).providers()
    }

    fn open(&self, provider: &str) -> Result<Box<dyn RemoteSession>, String> {
        (**self).open(provider)
    }
}

/// The operations of the browser over a backend.
pub struct RemoteStorageService<B: RemoteBackend> {
    backend: B,
}

impl<B: RemoteBackend> RemoteStorageService<B> {
    /// A service over `backend`.
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    /// The providers on offer.
    pub fn providers(&self) -> Vec<ProviderInfo> {
        self.backend.providers()
    }

    /// Opens a session, runs `work`, and always closes; a failure becomes its message.
    fn with_session<T>(
        &self,
        provider: &str,
        work: impl FnOnce(&mut dyn RemoteSession) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut session = self.backend.open(provider).map_err(message_of)?;
        let result = work(session.as_mut()).map_err(message_of);
        // The connection closes whatever the outcome
        session.close();
        result
    }

    /// The direct children of a folder.
    pub fn list(&self, provider: &str, path: &str) -> Result<Vec<RemoteItem>, String> {
        self.with_session(provider, |s| s.list(path))
    }

    /// Creates a folder.
    pub fn create_folder(&self, provider: &str, path: &str) -> Result<(), String> {
        self.with_session(provider, |s| s.make_directory(path))
    }

    /// Writes a file.
    pub fn upload(&self, provider: &str, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.with_session(provider, |s| s.upload(path, bytes))
    }

    /// Reads a file.
    pub fn download(&self, provider: &str, path: &str) -> Result<Vec<u8>, String> {
        self.with_session(provider, |s| s.download(path))
    }

    /// Renames or moves an item.
    pub fn rename(&self, provider: &str, from: &str, to: &str) -> Result<(), String> {
        self.with_session(provider, |s| s.rename(from, to))
    }

    /// True when a folder holds anything (the delete prompt differs); a failed listing counts as empty.
    pub fn is_not_empty(&self, provider: &str, path: &str) -> bool {
        self.list(provider, path).is_ok_and(|items| !items.is_empty())
    }

    /// Removes a file, or a folder with its content.
    pub fn remove(&self, provider: &str, path: &str, is_directory: bool) -> Result<(), String> {
        self.with_session(provider, |s| s.remove(path, is_directory))
    }

    /// The web address of a file.
    pub fn url(&self, provider: &str, path: &str) -> Result<String, String> {
        self.with_session(provider, |s| s.url(path))
    }
}

/// A server message, or the generic text when it gave none.
fn message_of(message: String) -> String {
    // A blank message tells the user nothing
    if message.trim().is_empty() {
        FAILED.to_owned()
    } else {
        message
    }
}
