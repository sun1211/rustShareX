//! `ApplicationConfig`: defaults, lenient reading and the version stamps (flow 02).
//!
//! Original: `ApplicationConfig.cs`. Ported from: `$TS packages/core/src/features/settings/`.

use crate::codec::{Decoded, decode_text, default_value};
use crate::error::ConfigError;
use sx_sharex_json::Value;

/// The class name in the generated schema.
pub const CLASS: &str = "ApplicationConfig";

/// The key the rebuild writes next to the parity `ApplicationVersion` (D17); the original ignores it.
pub const REBUILD_VERSION_KEY: &str = "RebuildVersion";

/// The version of this rebuild.
pub fn rebuild_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// A default `ApplicationConfig`.
pub fn create() -> Result<Value, ConfigError> {
    default_value(CLASS)
}

/// Reads `ApplicationConfig` text leniently.
pub fn decode(text: &str) -> Result<Decoded, ConfigError> {
    decode_text(CLASS, text)
}

/// Stamps the parity version and the rebuild version before a save.
pub fn stamp_versions(config: &mut Value, application_version: &str) {
    // Only an object can carry the stamps
    if let Some(object) = config.as_object_mut() {
        object.insert("ApplicationVersion", Value::from(application_version));
        object.insert(REBUILD_VERSION_KEY, Value::from(rebuild_version()));
    }
}
