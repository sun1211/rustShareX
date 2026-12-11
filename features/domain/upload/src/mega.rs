//! Destination actions of the settings pages: MEGA login with the two-factor retry, folder listing and disconnect.
//!
//! Ported from: `$TS destination-actions.ts` (the MEGA part). The MEGA protocol and its key derivation are R7-10; here it is an
//! injected [`MegaClient`], as the `$TS` service injected `MegaClient`. The other logins and lists belong with their destination cards.

use crate::config::UploadersStore;
use std::sync::Arc;
use sx_sharex_json::{Object, Value};

/// MEGA answers a login of an account with two-factor authentication with this error code.
pub const MEGA_TWO_FACTOR_REQUIRED: i64 = -26;
/// Shown when a login lacks credentials.
pub const LOGIN_FAILED_MESSAGE: &str = "Login failed.";
/// Shown when a list needs an account that is not connected.
pub const NO_ACCOUNT_MESSAGE: &str = "Connect the account first.";

/// A MEGA session: the session id and the master key (base64url).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegaSession {
    /// The session id.
    pub session_id: String,
    /// The master key in base64url.
    pub master_key: String,
}

/// A MEGA error: the API's code and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegaError {
    /// The API error code (negative).
    pub code: i64,
    /// MEGA's own text for the code.
    pub message: String,
}

/// A folder of the MEGA tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The node id.
    pub id: String,
    /// The folder name.
    pub name: String,
}

/// The MEGA calls (R7-10 implements them over the platform HTTP client).
pub trait MegaClient: Send + Sync {
    /// Logs in; `code` is the two-factor code of a retry.
    fn login(&self, email: &str, password: &str, code: Option<&str>) -> Result<MegaSession, MegaError>;
    /// The folders below `parent_id` (empty for the root).
    fn folders(&self, session: &MegaSession, parent_id: &str) -> Result<Vec<Folder>, MegaError>;
}

/// What an action reports to the window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionOutcome {
    /// Whether it worked.
    pub ok: bool,
    /// MEGA asked for the two-factor code: the page asks for it and logs in again.
    pub needs_code: bool,
    /// The text to show on a failure.
    pub message: Option<String>,
    /// The listed folders.
    pub items: Vec<Folder>,
}

impl ActionOutcome {
    /// A success.
    pub(crate) fn ok() -> Self {
        Self {
            ok: true,
            ..Self::default()
        }
    }

    /// A failure with a text.
    pub(crate) fn failed(message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
            ..Self::default()
        }
    }
}

/// The actions over the uploaders settings and a MEGA client.
pub struct DestinationActions {
    store: Arc<dyn UploadersStore>,
    mega: Arc<dyn MegaClient>,
}

/// A text member of the document, empty when absent.
fn text(doc: &Value, key: &str) -> String {
    doc.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

impl DestinationActions {
    /// Actions over `store` using `mega` for the MEGA calls.
    pub fn new(store: Arc<dyn UploadersStore>, mega: Arc<dyn MegaClient>) -> Self {
        Self { store, mega }
    }

    /// Writes members into the document and schedules the save.
    fn update(&self, edits: &[(&str, Value)]) {
        let mut doc = self.store.get();
        // Each edit replaces one top-level member
        if let Some(obj) = doc.as_object_mut() {
            // One insert per member
            for (key, value) in edits {
                obj.insert(*key, value.clone());
            }
        }
        self.store.replace(doc);
        self.store.save_soon();
    }

    /// Logs in to MEGA with the stored credentials; `code` is the two-factor code of the retry.
    pub fn login_mega(&self, code: Option<&str>) -> ActionOutcome {
        let doc = self.store.get();
        let email = text(&doc, "MegaEmail");
        let password = text(&doc, "MegaPassword");
        // Both credentials are needed
        if email.trim().is_empty() || password.is_empty() {
            return ActionOutcome::failed(LOGIN_FAILED_MESSAGE);
        }
        // A refused login carries MEGA's error code; −26 asks for the two-factor code
        match self.mega.login(email.trim(), &password, code) {
            Ok(session) => {
                // Keep the session and drop the password
                self.update(&[
                    ("MegaSessionID", Value::String(session.session_id)),
                    ("MegaMasterKey", Value::String(session.master_key)),
                    ("MegaPassword", Value::String(String::new())),
                ]);
                ActionOutcome::ok()
            }
            Err(e) if e.code == MEGA_TWO_FACTOR_REQUIRED => ActionOutcome {
                needs_code: true,
                message: Some(e.message),
                ..ActionOutcome::default()
            },
            Err(e) => ActionOutcome::failed(e.message),
        }
    }

    /// The folders below `parent_id`; needs a stored session.
    pub fn list_mega(&self, parent_id: &str) -> ActionOutcome {
        let doc = self.store.get();
        let session = MegaSession {
            session_id: text(&doc, "MegaSessionID"),
            master_key: text(&doc, "MegaMasterKey"),
        };
        // MEGA lists only with a session
        if session.session_id.is_empty() || session.master_key.is_empty() {
            return ActionOutcome::failed(NO_ACCOUNT_MESSAGE);
        }
        // Errors carry MEGA's own text
        match self.mega.folders(&session, parent_id) {
            Ok(items) => ActionOutcome {
                ok: true,
                items,
                ..ActionOutcome::default()
            },
            Err(e) => ActionOutcome::failed(e.message),
        }
    }

    /// Forgets the session and puts the picked folder back to the root (Original: Disconnect).
    pub fn mega_logout(&self) {
        let mut root = Object::new();
        // The schema's members are `ID` and `Name` (`MegaFolderInfo`), the key the uploader reads as `MegaSelectedFolder.ID`
        root.insert("ID", Value::String(String::new()));
        root.insert("Name", Value::String(String::new()));
        self.update(&[
            ("MegaSessionID", Value::String(String::new())),
            ("MegaMasterKey", Value::String(String::new())),
            ("MegaSelectedFolder", Value::Object(root)),
        ]);
    }
}
