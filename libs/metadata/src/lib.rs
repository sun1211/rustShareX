//! Metadata readers and strip planners for JPEG/EXIF, PNG, GIF, BMP, ICO, TIFF, WebP/AVI (RIFF), ISO-BMFF, Matroska
//! and ASF: `read_metadata` returns `Group | Tag | Value` rows, `plan_strip_metadata` returns the rewrite or the
//! in-place patches that remove the metadata. Everything works on bytes from a [`MetadataSource`]; nothing here
//! touches the disk, and corrupt or truncated input yields rows left out or an error, never a panic.
//!
//! Original: `ShareX.HelpersLib/Metadata/*` (`MetadataReader`, `MetadataStripper`, `*MetadataReader`).
//! Ported from: `$TS packages/core/src/formats/metadata/`.
#![forbid(unsafe_code)]
#![deny(clippy::indexing_slicing)]

mod asf;
mod bytes;
mod collector;
mod error;
mod format;
mod icc;
mod image;
mod iso;
mod matroska;
mod number_format;
mod reader;
mod riff;
mod source;
mod strip;
mod tiff;
mod xml_lite;
mod xmp;

pub use collector::{DateKind, MetadataCollector, MetadataDate, MetadataInput, MetadataValue, utc_date};
pub use error::{MetadataError, StripError};
pub use format::{
    MetadataFormat, detect_metadata_format, format_metadata_file_size, metadata_format_name,
    metadata_mime_type,
};
pub use icc::read_icc;
pub use number_format::{dot_net_double, format_custom};
pub use reader::{MetadataFileInfo, read_metadata};
pub use source::{BytesSource, MetadataSource, Signal, bytes_source};
pub use strip::{
    Patch, StripOutcome, apply_patches, can_strip_metadata, plan_strip_metadata, strip_gif, strip_jpeg,
    strip_png,
};
pub use xmp::read_xmp;
