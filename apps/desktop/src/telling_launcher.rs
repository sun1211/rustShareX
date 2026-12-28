//! A launcher that tells the user when something could not be opened (owner review 2026-12-28 #14).
//!
//! Original: `URLHelpers.OpenURL` and `FileHelpers.OpenFile` show a message box or do nothing. Most callers here have no place of
//! their own to show a failure, so the one launcher of the app says it in a toast, whoever asked. The toast never names the file
//! or the address (user content, convention section 13).

use crate::toolbar_host::LateSender;
use std::path::Path;
use std::sync::Arc;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::launcher::Launcher;

/// What a link that did not open says.
pub const LINK_FAILED: &str = "The link could not be opened.";
/// What a file or folder that is gone says.
pub const FILE_GONE: &str = "The file or folder could not be found. It may have been moved or deleted.";
/// What a file or folder that the OS refuses says.
pub const FILE_FAILED: &str = "The file or folder could not be opened.";

/// `inner`, with a toast for each failure.
pub struct TellingLauncher {
    inner: Arc<dyn Launcher>,
    sender: Arc<LateSender>,
}

impl TellingLauncher {
    /// Opens through `inner` and says what failed through `sender`.
    pub fn new(inner: Arc<dyn Launcher>, sender: Arc<LateSender>) -> Self {
        Self { inner, sender }
    }

    /// Passes `result` on, with a toast when it is a failure.
    fn told(&self, result: PlatformResult<()>, failed: &str) -> PlatformResult<()> {
        // What opened needs no word
        if let Err(error) = &result {
            // A path that is gone is the common case and has a text of its own
            let text = if matches!(error, PlatformError::NotFound(_)) {
                FILE_GONE
            } else {
                failed
            };
            self.sender
                .post("notifications.show_tip", serde_json::json!({ "text": text }));
        }
        result
    }
}

impl Launcher for TellingLauncher {
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        self.told(self.inner.open_url(url), LINK_FAILED)
    }

    fn open_path(&self, path: &Path) -> PlatformResult<()> {
        self.told(self.inner.open_path(path), FILE_FAILED)
    }

    fn reveal(&self, path: &Path) -> PlatformResult<()> {
        self.told(self.inner.reveal(path), FILE_FAILED)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use sx_kernel::inbox::Inbox;
    use sx_platform::fake::{MemoryFileSystem, RecordingLauncher};

    /// Covers: [F-TASK-24] what does not open is told, once and without its name; what opens is not
    #[test]
    fn a_failed_launch_is_told_and_a_working_one_is_not() {
        let fs = MemoryFileSystem::new();
        fs.seed(Path::new("/here.png"), b"A");
        let (receiver, sender) = Inbox::channel(None);
        let late = Arc::new(LateSender::default());
        late.set(sender);
        let launcher = TellingLauncher::new(Arc::new(RecordingLauncher::with_fs(fs)), late);
        // The texts said since the last call
        let said = || -> Vec<String> {
            receiver
                .drain(10)
                .iter()
                .map(|item| item.request.params["text"].as_str().unwrap().to_owned())
                .collect()
        };
        launcher.open_path(Path::new("/here.png")).unwrap();
        launcher.open_url("https://example.com").unwrap();
        assert!(said().is_empty());
        // Each kind of failure, and the caller still gets its error
        assert!(launcher.open_path(Path::new("/gone.png")).is_err());
        assert_eq!(said(), [FILE_GONE]);
        assert!(launcher.reveal(Path::new("/gone.png")).is_err());
        assert_eq!(said(), [FILE_GONE]);
        assert!(launcher.open_url("no link").is_err());
        assert_eq!(said(), [LINK_FAILED]);
    }
}
