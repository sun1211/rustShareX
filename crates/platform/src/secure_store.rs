//! `SecureStore`: secrets by key (architect §7.11, §13).
//!
//! Original: `DPAPI`-protected fields and the settings password. Ported from: `$TS packages/core/src/interfaces/system.ts`
//! (`SecureStore`). Secrets live only here, never in settings JSON or logs.

use crate::error::PlatformResult;

/// A key-value store backed by the OS keychain.
pub trait SecureStore: Send + Sync {
    /// The secret, `None` when absent (the empty string is a value, not absence).
    fn get(&self, key: &str) -> PlatformResult<Option<String>>;
    /// Stores or replaces a secret.
    fn set(&self, key: &str, value: &str) -> PlatformResult<()>;
    /// Removes a secret; a missing key is fine.
    fn delete(&self, key: &str) -> PlatformResult<()>;
    /// Removes `deleted` first, then writes `entries`, so a key in both ends up written.
    fn set_many(&self, entries: &[(String, String)], deleted: &[String]) -> PlatformResult<()> {
        // Removals first, then the writes, one call per key.
        for key in deleted {
            self.delete(key)?;
        }
        // Writes are applied in the given order.
        for (key, value) in entries {
            self.set(key, value)?;
        }
        Ok(())
    }
}
