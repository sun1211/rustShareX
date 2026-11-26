//! DPAPI-marked string fields: opaque to this crate, decryption is delegated to the platform.
//!
//! Ported from: `$TS packages/core/src/formats/sharex-json/encrypted.ts`.

/// Marker of a DPAPI-protected string (Original: `DPAPIEncryptedStringValueProvider.encryptedTag`).
pub const DPAPI_TAG: &str = "$DPAPIEncrypted$";

/// A stored string classified by its marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredSecret {
    /// Not protected: the value as written.
    Plain(String),
    /// A DPAPI blob (text after the marker), kept so it can be written back when it cannot be decrypted.
    Dpapi(String),
}

/// Classifies a stored string. This crate never decrypts: a `Dpapi` blob goes to a later platform step.
pub fn classify_secret(stored: &str) -> StoredSecret {
    // The marker prefix decides; the rest is the opaque base64 blob
    match stored.strip_prefix(DPAPI_TAG) {
        Some(blob) => StoredSecret::Dpapi(blob.to_owned()),
        None => StoredSecret::Plain(stored.to_owned()),
    }
}

/// The stored form of a classified string.
pub fn write_secret(secret: &StoredSecret) -> String {
    match secret {
        StoredSecret::Dpapi(blob) => format!("{DPAPI_TAG}{blob}"),
        StoredSecret::Plain(value) => value.clone(),
    }
}
