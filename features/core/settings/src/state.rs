//! Slices and injected pieces of the settings feature. The documents hold user content and secrets, so they are never
//! serialised; the inspect view shows flags and counters only (convention §13).

use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_config::platform::Platform as ConfigOs;
use sx_platform::fs::FileSystem;
use sx_platform::policy::PolicySource;
use sx_platform::secure_store::SecureStore;
use sx_platform::time::Clock;
use sx_sharex_json::Value;

/// Encrypts the secrets bundle of a `.sxb` archive (deviation X3). The production cipher is a later card; without
/// one an export with a password is refused, so a plain-text secret can never reach an archive.
pub trait SecretsCipher: Send + Sync {
    /// Encrypts `plain` with a key derived from `password`.
    fn encrypt(&self, password: &str, plain: &[u8]) -> Result<Vec<u8>, String>;
    /// Decrypts a bundle; a wrong password must fail rather than return garbage.
    fn decrypt(&self, password: &str, blob: &[u8]) -> Result<Vec<u8>, String>;
}

/// Decrypts a secret an install of the original wrote with Windows DPAPI (the text after the `$DPAPIEncrypted$` tag).
/// `None` means it could not be decrypted here; the import then blanks it and asks the user to enter it again.
pub trait LegacySecretDecryptor: Send + Sync {
    /// Decrypts one blob.
    fn decrypt(&self, blob: &str) -> Option<String>;
}

/// Everything the commands need from the outside. Jobs and commands do not receive the platform bundle, so the
/// composition root hands the pieces over when it builds the feature.
pub struct SettingsDeps {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// Secrets (one batch per save).
    pub secrets: Arc<dyn SecureStore>,
    /// Administrator policies (`DisableUpload`, …).
    pub policy: Arc<dyn PolicySource>,
    /// Wall clock for weekly backup names and `before-import` copies.
    pub clock: Arc<dyn Clock>,
    /// The personal folder; `None` is sandbox mode (nothing is read or written).
    pub personal: Option<String>,
    /// The OS whose path and default rules apply.
    pub os: ConfigOs,
    /// The parity ShareX version this build reports (D17).
    pub application_version: String,
    /// The host name for machine-specific uploader files.
    pub machine_name: String,
    /// The OS is 64-bit (a 15.0.1 migration input).
    pub is_64_bit: bool,
    /// Encrypts the `.sxb` secrets bundle; `None` until the production cipher lands.
    pub cipher: Option<Arc<dyn SecretsCipher>>,
    /// Decrypts DPAPI blobs of an imported install; `None` on every OS but Windows.
    pub legacy_decryptor: Option<Arc<dyn LegacySecretDecryptor>>,
    /// Folders to look in for an original install, in order (documents, home documents, OneDrive).
    pub install_candidates: Vec<String>,
    /// Where `PersonalPath.cfg` is written (the default folder's file); `None` where the folder cannot be changed.
    pub personal_config: Option<String>,
}

/// Holds [`SettingsDeps`] in a slice so a command can reach them. Never written.
#[derive(Clone)]
pub struct SettingsEnv(pub Arc<SettingsDeps>);

impl Serialize for SettingsEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only "is there a personal folder" is worth showing.
        serializer.serialize_bool(self.0.personal.is_some())
    }
}

/// The three documents in memory. Other features read the shared views, never this slice.
#[derive(Clone)]
pub struct SettingsDocs {
    /// `ApplicationConfig`.
    pub application: Value,
    /// `UploadersConfig`.
    pub uploaders: Value,
    /// `HotkeysConfig`.
    pub hotkeys: Value,
    /// Workflows the secret store held at the last load or save (stale `workflow.<i>` entries are removed).
    pub workflow_scopes: usize,
    /// Raised on every load and every applied write of the application document, so a reader that remembers the number it
    /// last saw knows when the document changed without comparing it (the original reads on its `changed` event).
    pub revision: u64,
}

impl Default for SettingsDocs {
    fn default() -> Self {
        Self {
            application: Value::Null,
            uploaders: Value::Null,
            hotkeys: Value::Null,
            workflow_scopes: 0,
            revision: 0,
        }
    }
}

impl Serialize for SettingsDocs {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Settings hold paths and secrets: the inspect view only says whether they were loaded.
        serializer.serialize_bool(!self.application.is_null())
    }
}

/// What the settings UI and the diagnostics show.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsState {
    /// The documents were loaded.
    pub loaded: bool,
    /// No stored `ApplicationVersion` was found.
    pub first_run: bool,
    /// The stored version was older than this build.
    pub upgraded: bool,
    /// Files of the last load that were unusable before another candidate worked (file names only).
    pub fallbacks: Vec<String>,
    /// Saves that wrote a file.
    pub saves: u64,
    /// Translation key of the last save failure, cleared by the next success.
    pub last_error: Option<String>,
    /// Hint key for the last failure (`antivirus-or-folder-access`).
    pub last_hint: Option<String>,
    /// An import or reset needs a restart to take effect.
    pub restart_required: bool,
    /// The administrator's `DisableUpdateCheck` policy was on at the last load (the app hands it to the update feature).
    pub update_check_disabled: bool,
}
