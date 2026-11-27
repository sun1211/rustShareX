//! `SecureStore` on the OS credential store (`keyring`: Keychain, Credential Manager, Secret Service).
//!
//! Original: DPAPI-protected fields. Secrets never reach settings JSON or logs; error texts never contain the value.

use crate::error::{PlatformError, PlatformResult};
use crate::secure_store::SecureStore;

/// The service name of the real app.
pub const SERVICE: &str = "org.sharex.desktop";

/// Secrets of one service name in the OS credential store.
#[derive(Clone, Debug)]
pub struct NativeSecureStore {
    service: String,
}

impl Default for NativeSecureStore {
    fn default() -> Self {
        Self::new(SERVICE)
    }
}

impl NativeSecureStore {
    /// A store for `service` (tests use a unique one so they never touch real secrets).
    pub fn new(service: &str) -> Self {
        Self {
            service: service.to_owned(),
        }
    }

    fn entry(&self, key: &str) -> PlatformResult<keyring::Entry> {
        // An empty key cannot name an item
        if key.is_empty() {
            return Err(PlatformError::Invalid("empty secret key".to_owned()));
        }
        keyring::Entry::new(&self.service, key).map_err(|e| failure(&e))
    }
}

/// A keyring error as a platform error (the text names the problem, never the secret).
fn failure(error: &keyring::Error) -> PlatformError {
    PlatformError::Io(format!("secure store: {error}"))
}

impl SecureStore for NativeSecureStore {
    fn get(&self, key: &str) -> PlatformResult<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            // Absence is a normal answer
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(failure(&e)),
        }
    }

    fn set(&self, key: &str, value: &str) -> PlatformResult<()> {
        self.entry(key)?.set_password(value).map_err(|e| failure(&e))
    }

    fn delete(&self, key: &str) -> PlatformResult<()> {
        match self.entry(key)?.delete_credential() {
            // A missing key is fine
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(failure(&e)),
        }
    }
}
