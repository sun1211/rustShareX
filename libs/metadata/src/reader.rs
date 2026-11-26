//! Entry point of the metadata reader: detects the container and runs the matching reader.
//!
//! Original: `MetadataReader.Read` / `MetadataService.ReadMetadataAsync`.
//! Ported from: `$TS packages/core/src/formats/metadata/reader.ts`.

use crate::asf::read_asf;
use crate::collector::{DateKind, MetadataCollector, MetadataDate, MetadataValue};
use crate::error::MetadataError;
use crate::format::{
    MetadataFormat, detect_metadata_format, format_metadata_file_size, metadata_format_name,
    metadata_mime_type,
};
use crate::image::read_image_metadata;
use crate::iso::read_iso_base_media;
use crate::matroska::read_matroska;
use crate::riff::read_avi;
use crate::source::{MetadataSource, Signal};

/// What the file system knows about the file. Times are epoch milliseconds; the offset is minutes east of UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataFileInfo {
    /// File name.
    pub name: String,
    /// With the dot, e.g. `.jpg`; empty when there is none.
    pub extension: String,
    /// Creation time, when known.
    pub created_ms: Option<i64>,
    /// Modification time, when known.
    pub modified_ms: Option<i64>,
    /// Local UTC offset in minutes east of UTC.
    pub offset_minutes: i32,
}

/// Original: `MetadataReader.Read`: file rows first, then the rows of the container reader.
pub fn read_metadata(
    source: &dyn MetadataSource,
    file: &MetadataFileInfo,
    signal: Signal<'_>,
) -> Result<Vec<MetadataValue>, MetadataError> {
    let format = detect_metadata_format(&source.read(0, 32), &file.extension);
    let mut metadata = MetadataCollector::new();
    // 1. File rows: always shown, even for unknown formats
    metadata.add("File", "File Name", file.name.as_str());
    metadata.add("File", "File Size", format_metadata_file_size(source.size()));
    metadata.add("File", "File Type", metadata_format_name(format, &file.extension));
    // Extension without the dot, in capitals
    metadata.add(
        "File",
        "File Type Extension",
        file.extension
            .strip_prefix('.')
            .unwrap_or(&file.extension)
            .to_uppercase(),
    );
    metadata.add("File", "MIME Type", metadata_mime_type(format, &file.extension));
    // Times are optional; the adapter passes what the file system has
    if let Some(epoch_ms) = file.created_ms {
        metadata.add(
            "File System",
            "Created",
            MetadataDate {
                epoch_ms,
                kind: DateKind::Local,
                offset_minutes: file.offset_minutes,
            },
        );
    }
    // The modification time is shown when the file system has it
    if let Some(epoch_ms) = file.modified_ms {
        metadata.add(
            "File System",
            "Modified",
            MetadataDate {
                epoch_ms,
                kind: DateKind::Local,
                offset_minutes: file.offset_minutes,
            },
        );
    }
    // 2. Container-specific rows
    match format {
        MetadataFormat::Jpeg
        | MetadataFormat::Png
        | MetadataFormat::Gif
        | MetadataFormat::Bmp
        | MetadataFormat::Tiff
        | MetadataFormat::WebP
        | MetadataFormat::Icon => read_image_metadata(source, format, &mut metadata, signal)?,
        MetadataFormat::IsoBaseMedia => read_iso_base_media(source, &mut metadata, signal)?,
        MetadataFormat::Matroska => read_matroska(source, &mut metadata, signal)?,
        MetadataFormat::Avi => read_avi(source, &mut metadata, signal)?,
        MetadataFormat::Asf => read_asf(source, &mut metadata, signal)?,
        MetadataFormat::Unknown => {}
    }
    Ok(metadata.items().to_vec())
}
