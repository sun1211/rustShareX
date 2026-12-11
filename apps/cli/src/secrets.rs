//! The secret store of the command line (convention §13): the secrets of the configured destinations come from the
//! environment, because the desktop keeps its own in the OS keychain and the command line must also run without one.
//!
//! Original: none. Ported from: `$TS` `apps/cli/src/secrets.ts`. Two variables feed it:
//! `SHAREX_SECRETS` is a JSON object `{ "<store key>": "<value>" }` and `SHAREX_SECRETS_FILE` names a file (relative to
//! the working directory) that holds the same object; the variable wins over the file for the same key. Store keys are
//! `<scope>.<settings path>` as the settings feature writes them (`uploaders.EmailPassword`). Values set while the
//! command runs (a refreshed token) stay in memory: nothing is written back, and no value is ever printed.

use crate::Env;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fs::FileSystem;
use sx_platform::secure_store::SecureStore;

/// The prefix of the key the settings feature reads to list the secrets of one scope.
const INDEX_PREFIX: &str = "__secret-index__.";

/// The secrets of one run, held in memory only.
pub struct EnvSecrets {
    values: Mutex<BTreeMap<String, String>>,
}

/// Parses one JSON object of secrets; anything else is refused with the source named (never the value).
fn parse_secrets(text: &str, source: &str) -> Result<BTreeMap<String, String>, String> {
    let refused = || format!("{source} is not a JSON object of secrets.");
    // Broken JSON is a mistake the user must see, without the text that was broken
    let parsed: serde_json::Value = serde_json::from_str(text).map_err(|_| refused())?;
    // Only an object is a secret list
    let Some(object) = parsed.as_object() else {
        return Err(refused());
    };
    // Entries that are not text are not secrets and are skipped
    Ok(object
        .iter()
        .filter_map(|(key, value)| value.as_str().map(|text| (key.clone(), text.to_owned())))
        .collect())
}

impl EnvSecrets {
    /// Builds the store from `SHAREX_SECRETS_FILE`, then `SHAREX_SECRETS` on top; missing variables give an empty store.
    pub fn from_env(env: Env, fs: &dyn FileSystem) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        // 1. The file, when one is named (a relative path is taken from the working directory)
        if let Some(named) = env("SHAREX_SECRETS_FILE").filter(|name| !name.is_empty()) {
            // Each way the read can fail, as a message that never holds the path or the contents
            let bytes = fs.read(Path::new(&named)).map_err(|error| {
                // A named file that is missing is an error, not an empty store
                if matches!(error, PlatformError::NotFound(_)) {
                    "SHAREX_SECRETS_FILE names a file that does not exist.".to_owned()
                } else {
                    // Any other read failure names the variable only: the path and the OS text stay out
                    "SHAREX_SECRETS_FILE could not be read.".to_owned()
                }
            })?;
            let text = String::from_utf8_lossy(&bytes);
            values.extend(parse_secrets(&text, "SHAREX_SECRETS_FILE")?);
        }
        // 2. The variable's values replace the file's
        if let Some(inline) = env("SHAREX_SECRETS").filter(|text| !text.is_empty()) {
            values.extend(parse_secrets(&inline, "SHAREX_SECRETS")?);
        }
        Ok(Self {
            values: Mutex::new(values),
        })
    }
}

impl SecureStore for EnvSecrets {
    fn get(&self, key: &str) -> PlatformResult<Option<String>> {
        let values = self.values.lock().unwrap_or_else(PoisonError::into_inner);
        // The index of a scope lists every given key of that scope, so the settings loader joins them into the settings
        if let Some(scope) = key.strip_prefix(INDEX_PREFIX) {
            let prefix = format!("{scope}.");
            let names: Vec<&String> = values.keys().filter(|name| name.starts_with(&prefix)).collect();
            // The index is the JSON list of those names
            return Ok(serde_json::to_string(&names).ok());
        }
        Ok(values.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> PlatformResult<()> {
        // Memory only: the command line never writes secrets anywhere
        self.values
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> PlatformResult<()> {
        self.values
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
        Ok(())
    }
}
