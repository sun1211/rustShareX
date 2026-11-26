//! Preparing a `.sxcu` file for import: read, check, migrate. Applying it to the uploaders config and the task
//! settings belongs to the uploaders feature (it owns that config).
//!
//! Original: `CustomUploaderItem` import in `UploadersConfigForm`. Ported from: `$TS import.ts` (`prepareCustomUploaderImport`).

use crate::compat::check_backward_compatibility;
use crate::error::SxcuError;
use crate::item::{Item, decode_sxcu};

/// A file that can be imported.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedImport {
    /// The migrated item.
    pub item: Item,
    /// The name shown to the user.
    pub name: String,
    /// The destination bit mask; 0 imports as "add only".
    pub destinations: u8,
}

/// Reads the text of a `.sxcu` file, refuses unsupported versions and migrates old syntax.
pub fn prepare_import(text: &str, current_version: &str) -> Result<PreparedImport, SxcuError> {
    let decoded = decode_sxcu(text)?;
    let item = check_backward_compatibility(&decoded, current_version)?;
    Ok(PreparedImport {
        name: item.display_name(),
        destinations: item.destination_type,
        item,
    })
}
