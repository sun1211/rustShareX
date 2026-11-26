//! Safe zip containers: the `.sxb` settings backup and the `.sxie` image effect package.
//!
//! Original: `HelpersLib/Zip/*`, `SettingManager.Export/Import`, `ImageEffectPackager`, `ImageEffectPathHelpers`.
//! Ported from: `$TS packages/core/src/formats/zip/`, `formats/sxie/` and `features/settings/archive.ts`.
//!
//! Every read checks the entry count, the declared and the real uncompressed size, path traversal and symlinks before
//! anything is returned, so a caller never writes a partial or hostile extraction.
#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

mod error;
mod sxb;
mod sxie;
mod zip_io;

pub use error::{SxieError, SxieErrorCode, ZipError};
pub use sxb::{HISTORY_ENTRY, SECRETS_ENTRY, SXB_FILES, SxbContents, read_sxb, write_sxb};
pub use sxie::{
    IMAGE_FILE_EXTENSIONS, SXIE_CONFIG_NAME, SXIE_MAX_TOTAL_BYTES, SxieAsset, SxiePackage,
    is_image_file_name, is_path_in_folder, is_remote_or_device_path, is_safe_package_entry_name, read_sxie,
    write_sxie,
};
pub use zip_io::{
    DEFAULT_MAX_ZIP_BYTES, MAX_ENTRY_COUNT, ReadZipOptions, ZipEntry, is_safe_zip_path, read_zip, write_zip,
};
