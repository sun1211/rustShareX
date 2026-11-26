//! `.sxb` settings backup layout (Original: `SettingManager.Export/Import`; deviation X3).
//!
//! Ported from `$TS packages/core/src/features/settings/archive.ts`. Only the entry layout lives here: the secrets
//! bundle arrives already encrypted (R4-01), so a plain-text secret can never enter the archive from this library.

use crate::error::ZipError;
use crate::zip_io::{ReadZipOptions, ZipEntry, read_zip, write_zip};

/// The three config entries of a settings backup, in archive order.
pub const SXB_FILES: [&str; 3] = [
    "ApplicationConfig.json",
    "UploadersConfig.json",
    "HotkeysConfig.json",
];

/// Entry of the encrypted secrets bundle.
pub const SECRETS_ENTRY: &str = "Secrets.enc";

/// Entry of the history database.
pub const HISTORY_ENTRY: &str = "History.db";

/// What a backup archive holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SxbContents {
    /// Text of `ApplicationConfig.json`.
    pub application_config: Option<String>,
    /// Text of `UploadersConfig.json`.
    pub uploaders_config: Option<String>,
    /// Text of `HotkeysConfig.json`.
    pub hotkeys_config: Option<String>,
    /// Bytes of `History.db`.
    pub history: Option<Vec<u8>>,
    /// The already-encrypted bytes of `Secrets.enc` (X3: never plain text).
    pub secrets_blob: Option<Vec<u8>>,
    /// Entries read that are not part of the layout; ignored when writing.
    pub skipped: Vec<String>,
}

/// Writes a backup: the configs that are present, then the history database, then the secrets bundle.
pub fn write_sxb(contents: &SxbContents) -> Result<Vec<u8>, ZipError> {
    let mut entries = Vec::new();
    let configs = [
        (SXB_FILES[0], &contents.application_config),
        (SXB_FILES[1], &contents.uploaders_config),
        (SXB_FILES[2], &contents.hotkeys_config),
    ];
    // 1. A config left out of the export has no entry (a history-only export has none)
    for (name, text) in configs {
        // Only configs that were given become entries
        if let Some(text) = text {
            entries.push(ZipEntry {
                name: name.to_owned(),
                data: text.clone().into_bytes(),
            });
        }
    }
    // 2. Optional history database
    if let Some(history) = &contents.history {
        entries.push(ZipEntry {
            name: HISTORY_ENTRY.to_owned(),
            data: history.clone(),
        });
    }
    // 3. Secrets travel only as the encrypted bundle the caller made
    if let Some(blob) = &contents.secrets_blob {
        entries.push(ZipEntry {
            name: SECRETS_ENTRY.to_owned(),
            data: blob.clone(),
        });
    }
    write_zip(&entries)
}

/// Reads a backup, sorting entries into configs, history, secrets bundle and skipped names.
pub fn read_sxb(bytes: &[u8]) -> Result<SxbContents, ZipError> {
    let mut contents = SxbContents::default();
    // Original extracted only json/xml; History.db and the secrets bundle are read explicitly here
    // Sort each entry by its name
    for entry in read_zip(bytes, &ReadZipOptions::default())? {
        // Config text is decoded leniently like the original's UTF-8 reader
        let text = || String::from_utf8_lossy(&entry.data).into_owned();
        // Known names fill their slot; anything else is reported as skipped
        match entry.name.as_str() {
            "ApplicationConfig.json" => contents.application_config = Some(text()),
            "UploadersConfig.json" => contents.uploaders_config = Some(text()),
            "HotkeysConfig.json" => contents.hotkeys_config = Some(text()),
            HISTORY_ENTRY => contents.history = Some(entry.data.clone()),
            SECRETS_ENTRY => contents.secrets_blob = Some(entry.data.clone()),
            _ => contents.skipped.push(entry.name.clone()),
        }
    }
    Ok(contents)
}
