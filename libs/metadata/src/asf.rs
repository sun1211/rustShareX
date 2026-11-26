//! ASF / Windows Media files: WMV, WMA, ASF. The header object lists child objects (file properties, streams,
//! content description…); objects are read into memory up to 64 MB each.
//!
//! Original: `AsfMetadataReader.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/asf.ts`.

use crate::bytes::{ascii_string, i32le, sub, to_usize, u16le, u32le, u64le, utf16le_string};
use crate::collector::{DateKind, MetadataCollector, MetadataDate};
use crate::error::MetadataError;
use crate::number_format::{format_count, format_custom, format_duration};
use crate::source::{Cursor, MetadataSource, Signal, check_signal};

/// Largest object held in memory.
const MAXIMUM_OBJECT_READ_SIZE: u64 = 64 * 1024 * 1024;
/// Milliseconds from 1601-01-01 (Windows FILETIME) to 1970-01-01.
const FILETIME_TO_UNIX_MS: i64 = 11_644_473_600_000;
/// Largest FILETIME that `DateTime.FromFileTimeUtc` accepts (end of year 9999).
const MAX_FILETIME: u64 = 2_650_467_743_999_999_999;

/// Value of one hex digit.
const fn hex_value(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 0,
    }
}

/// .NET stores the first three GUID groups little-endian, so the text form "75B22630-668E-11CF-…" appears on disk as
/// `30 26 B2 75 8E 66 CF 11 …`; this builds those bytes from the text at compile time.
#[allow(clippy::indexing_slicing)]
const fn guid(text: &[u8; 36]) -> [u8; 16] {
    let mut raw = [0u8; 16];
    let mut i = 0;
    let mut j = 0;
    // Pair up the hex digits, skipping the dashes
    while i < 36 {
        // Dashes separate the groups
        if text[i] == b'-' {
            i += 1;
        } else {
            raw[j] = hex_value(text[i]) * 16 + hex_value(text[i + 1]);
            j += 1;
            i += 2;
        }
    }
    // Groups 1-3 (4, 2 and 2 bytes) are byte-reversed on disk
    let mut out = raw;
    let mut k = 0;
    // Groups 1-3 swap their bytes; the first group is four bytes long
    while k < 4 {
        out[k] = raw[3 - k];
        k += 1;
    }
    out[4] = raw[5];
    out[5] = raw[4];
    out[6] = raw[7];
    out[7] = raw[6];
    out
}

/// Inverse of [`guid`]: lower-case "d" format, like `Guid.ToString()`.
fn guid_text(d: &[u8]) -> String {
    // A group of bytes, optionally reversed, as hex
    let part = |from: usize, len: usize, reverse: bool| -> String {
        let mut slice = sub(d, from, len).to_vec();
        // Groups 1-3 are little-endian on disk
        if reverse {
            slice.reverse();
        }
        slice.iter().map(|b| format!("{b:02x}")).collect()
    };
    format!(
        "{}-{}-{}-{}-{}",
        part(0, 4, true),
        part(4, 2, true),
        part(6, 2, true),
        part(8, 2, false),
        part(10, 6, false)
    )
}

/// Header object.
pub(crate) const HEADER_OBJECT: [u8; 16] = guid(b"75B22630-668E-11CF-A6D9-00AA0062CE6C");
/// File properties object.
pub(crate) const FILE_PROPERTIES: [u8; 16] = guid(b"8CABDCA1-A947-11CF-8EE4-00C00C205365");
/// Stream properties object.
const STREAM_PROPERTIES: [u8; 16] = guid(b"B7DC0791-A9B7-11CF-8EE6-00C00C205365");
/// Content description object.
pub(crate) const CONTENT_DESCRIPTION: [u8; 16] = guid(b"75B22633-668E-11CF-A6D9-00AA0062CE6C");
/// Extended content description object.
pub(crate) const EXTENDED_CONTENT_DESCRIPTION: [u8; 16] = guid(b"D2D0A440-E307-11D2-97F0-00A0C95EA850");
/// Header extension object.
pub(crate) const HEADER_EXTENSION: [u8; 16] = guid(b"5FBF03B5-A92E-11CF-8EE3-00C00C205365");
/// Metadata object (inside the header extension).
pub(crate) const METADATA_OBJECT: [u8; 16] = guid(b"C5F8CBEA-5BAF-4877-8467-AA8C44FA4CCA");
/// Metadata library object (inside the header extension).
pub(crate) const METADATA_LIBRARY: [u8; 16] = guid(b"44231C94-9498-49D1-A141-1D134E457054");
/// Padding object.
pub(crate) const PADDING_OBJECT: [u8; 16] = guid(b"1806D474-CADF-4509-A4BA-9AABCB96AAE8");
/// Audio media stream type.
const AUDIO_MEDIA: [u8; 16] = guid(b"F8699E40-5B4D-11CF-A8FD-00805F5C442B");
/// Video media stream type.
const VIDEO_MEDIA: [u8; 16] = guid(b"BC19EFC0-5B4D-11CF-A8FD-00805F5C442B");

/// "Yes" or "No".
fn yes_no(flag: bool) -> &'static str {
    // The flag picks the word
    if flag { "Yes" } else { "No" }
}

/// UTF-16LE text without trailing NULs.
fn read_unicode(v: &[u8]) -> String {
    utf16le_string(v).trim_end_matches('\0').to_owned()
}

/// Display name of an audio codec tag.
fn audio_codec(tag: u64) -> String {
    match tag {
        1 => "PCM".to_owned(),
        2 => "Microsoft ADPCM".to_owned(),
        3 => "IEEE float".to_owned(),
        0x50 => "MPEG".to_owned(),
        0x55 => "MP3".to_owned(),
        0xff => "AAC".to_owned(),
        0x161 => "Windows Media Audio".to_owned(),
        0x162 => "Windows Media Audio Professional".to_owned(),
        0x163 => "Windows Media Audio Lossless".to_owned(),
        0x2000 => "AC-3".to_owned(),
        other => format!("0x{other:04X}"),
    }
}

/// The ASF header object reader.
pub(crate) fn read_asf(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    // 1. Header object: GUID(16), size(8), object count(4), two reserved bytes; not an ASF header object otherwise
    let Some(header) = c.try_read_exactly(30).filter(|h| sub(h, 0, 16) == HEADER_OBJECT) else {
        return Ok(());
    };
    let header_size = u64le(&header, 16);
    let object_count = u32le(&header, 24);
    metadata.add(
        "ASF",
        "Header Size",
        format!("{} bytes", format_count(i128::from(header_size))),
    );
    metadata.add("ASF", "Header Object Count", object_count);
    let header_end = header_size.min(source.size());
    let mut track_index = 0u64;
    let mut index = 0u64;
    // 2. Child objects: GUID(16) + size(8) + payload; the size includes the 24 header bytes
    while index < object_count && c.position.saturating_add(24) <= header_end {
        check_signal(signal)?;
        index += 1;
        let offset = c.position;
        // Not an ASF header object
        let Some(object_header) = c.try_read_exactly(24) else {
            break;
        };
        let id = sub(&object_header, 0, 16);
        let size = u64le(&object_header, 16);
        // A size below the header, or past the header object, is corrupt
        if size < 24 || offset.saturating_add(size) > header_end {
            break;
        }
        let payload_size = (size - 24).min(MAXIMUM_OBJECT_READ_SIZE);
        // An empty payload needs no read
        let data = if payload_size > 0 {
            c.try_read_exactly(payload_size).unwrap_or_default()
        } else {
            Vec::new()
        };
        // 3. Only a few object types are interesting
        if id == FILE_PROPERTIES {
            read_file_properties(&data, metadata);
        } else if id == STREAM_PROPERTIES {
            track_index += 1;
            read_stream_properties(&data, metadata, track_index);
        } else if id == CONTENT_DESCRIPTION {
            read_content_description(&data, metadata);
        } else if id == EXTENDED_CONTENT_DESCRIPTION {
            read_extended_content_description(&data, metadata);
        } else if id == HEADER_EXTENSION {
            read_header_extension(&data, metadata);
        }
        c.position = offset.saturating_add(size);
    }
    Ok(())
}

/// File properties object.
fn read_file_properties(data: &[u8], metadata: &mut MetadataCollector) {
    // Too short for the fixed layout
    if data.len() < 80 {
        return;
    }
    let file_size = u64le(data, 16);
    let creation = u64le(data, 24);
    let play_duration = u64le(data, 40);
    let preroll = u64le(data, 56);
    metadata.add(
        "ASF",
        "Declared File Size",
        format!("{} bytes", format_count(i128::from(file_size))),
    );
    metadata.add("ASF", "Data Packet Count", u64le(data, 32));
    // FILETIME counts 100 ns ticks since 1601; zero and out-of-range values are not shown
    if creation > 0 && creation <= MAX_FILETIME {
        let epoch_ms = i64::try_from(creation / 10_000).unwrap_or(0) - FILETIME_TO_UNIX_MS;
        metadata.add(
            "ASF",
            "Creation Time",
            MetadataDate {
                epoch_ms,
                kind: DateKind::Utc,
                offset_minutes: 0,
            },
        );
    }
    // Play duration is in 100 ns units and includes the preroll (ms), which is subtracted
    let seconds = crate::bytes::to_f64(play_duration) / 10_000_000.0 - crate::bytes::to_f64(preroll) / 1000.0;
    // A play duration shorter than the preroll leaves nothing to show
    if seconds > 0.0 {
        metadata.add("ASF", "Duration", format_duration(seconds));
    }
    metadata.add("ASF", "Preroll", format!("{preroll} ms"));
    let flags = u32le(data, 64);
    metadata.add("ASF", "Broadcast", yes_no(flags & 1 != 0));
    metadata.add("ASF", "Seekable", yes_no(flags & 2 != 0));
    metadata.add("ASF", "Minimum Packet Size", u32le(data, 68));
    metadata.add("ASF", "Maximum Packet Size", u32le(data, 72));
    metadata.add(
        "ASF",
        "Maximum Bitrate",
        format!(
            "{} kbps",
            format_custom(crate::bytes::to_f64(u32le(data, 76)) / 1000.0, 0, 3, 1)
        ),
    );
}

/// Stream properties object.
fn read_stream_properties(data: &[u8], metadata: &mut MetadataCollector, index: u64) {
    // Too short for the fixed layout
    if data.len() < 54 {
        return;
    }
    let kind = sub(data, 0, 16);
    let is_video = kind == VIDEO_MEDIA;
    let is_audio = kind == AUDIO_MEDIA;
    // The group name carries the stream kind
    let group = if is_video {
        format!("Video Track {index}")
    } else if is_audio {
        format!("Audio Track {index}")
    } else {
        format!("Track {index}")
    };
    // Unknown stream kinds show their GUID
    let stream_type = if is_video {
        "Video".to_owned()
    } else if is_audio {
        "Audio".to_owned()
    } else {
        guid_text(kind)
    };
    metadata.add(&group, "Stream Type", stream_type);
    let type_data_length = to_usize(u32le(data, 40));
    let flags = u16le(data, 48);
    metadata.add(&group, "Stream Number", flags & 0x7f);
    metadata.add(&group, "Encrypted", yes_no(flags & 0x8000 != 0));
    // The type-specific data must fit
    if type_data_length > data.len() - 54 {
        return;
    }
    let format = sub(data, 54, type_data_length);
    // Audio streams carry a WAVEFORMATEX
    if is_audio && format.len() >= 16 {
        // WAVEFORMATEX
        metadata.add(&group, "Codec", audio_codec(u16le(format, 0)));
        metadata.add(&group, "Channels", u16le(format, 2));
        metadata.add(&group, "Sample Rate", format!("{} Hz", u32le(format, 4)));
        metadata.add(
            &group,
            "Average Bitrate",
            format!(
                "{} kbps",
                format_custom(crate::bytes::to_f64(u32le(format, 8)) * 8.0 / 1000.0, 0, 3, 1)
            ),
        );
        metadata.add(&group, "Bits Per Sample", u16le(format, 14));
    } else if is_video && format.len() >= 51 {
        // Video format data: width, height, then a BITMAPINFOHEADER from byte 11
        metadata.add_size(&group, i32le(format, 0), i32le(format, 4).abs());
        metadata.add(&group, "Bits Per Pixel", u16le(format, 25));
        // Trailing NULs/spaces of the four-character codec
        metadata.add(
            &group,
            "Codec",
            ascii_string(sub(format, 27, 4)).trim_end_matches(['\0', ' ']),
        );
    }
}

/// Content description: five 16-bit lengths, then the five strings in the same order.
fn read_content_description(data: &[u8], metadata: &mut MetadataCollector) {
    // Too short for the lengths
    if data.len() < 10 {
        return;
    }
    let mut position = 10usize;
    // Names in the order the fields are stored
    for (index, name) in ["Title", "Author", "Copyright", "Description", "Rating"]
        .iter()
        .enumerate()
    {
        let length = to_usize(u16le(data, index * 2));
        // A length past the data ends the list
        if position + length > data.len() {
            break;
        }
        metadata.add("ASF Metadata", name, read_unicode(sub(data, position, length)));
        position += length;
    }
}

/// Extended content description: name, value type, value per descriptor.
fn read_extended_content_description(data: &[u8], metadata: &mut MetadataCollector) {
    // Too short for the entry count
    if data.len() < 2 {
        return;
    }
    let count = to_usize(u16le(data, 0).min(4096));
    let mut position = 2usize;
    // Each descriptor: name length, name, value type, value length, value
    for _ in 0..count {
        // The name length must fit
        if position + 2 > data.len() {
            break;
        }
        let name_length = to_usize(u16le(data, position));
        position += 2;
        // Name plus the 4 bytes of type and value length must fit
        if position + name_length + 4 > data.len() {
            break;
        }
        let name = read_unicode(sub(data, position, name_length));
        position += name_length;
        let kind = u16le(data, position);
        let value_length = to_usize(u16le(data, position + 2));
        position += 4;
        // A value past the data ends the list
        if position + value_length > data.len() {
            break;
        }
        let value = sub(data, position, value_length);
        // Value types: 0 string, 2 bool, 3 DWORD, 4 QWORD, 5 WORD, 6 GUID, others show their size
        let text = match kind {
            0 => read_unicode(value),
            2 if value.len() >= 4 => yes_no(u32le(value, 0) != 0).to_owned(),
            3 if value.len() >= 4 => u32le(value, 0).to_string(),
            4 if value.len() >= 8 => u64le(value, 0).to_string(),
            5 if value.len() >= 2 => u16le(value, 0).to_string(),
            6 if value.len() >= 16 => guid_text(sub(value, 0, 16)),
            _ => format!("{} bytes", format_count(i128::try_from(value.len()).unwrap_or(0))),
        };
        metadata.add("ASF Metadata", &name, text);
        position += value_length;
    }
}

/// Header extension: only the size of the metadata objects is shown.
fn read_header_extension(data: &[u8], metadata: &mut MetadataCollector) {
    // Reserved GUID(16) + reserved(2) + data size(4), then extension objects
    if data.len() < 22 {
        return;
    }
    let extension_size = to_usize(u32le(data, 18));
    // The extension data must fit
    if extension_size > data.len() - 22 {
        return;
    }
    let mut position = 22usize;
    let end = position + extension_size;
    // Extension objects: GUID(16) + size(8) + payload
    while position + 24 <= end {
        let id = sub(data, position, 16);
        let size = u64le(data, position + 16);
        // A size below the header or past the extension is corrupt
        if !(24..=0x7fff_ffff).contains(&size) || position + to_usize(size) > end {
            break;
        }
        let payload_length = to_usize(size) - 24;
        // Only the size of the metadata objects is shown
        if id == METADATA_OBJECT || id == METADATA_LIBRARY {
            let label = if id == METADATA_OBJECT {
                "Metadata Object"
            } else {
                "Metadata Library Object"
            };
            metadata.add(
                "ASF Metadata",
                label,
                format!(
                    "{} bytes",
                    format_count(i128::try_from(payload_length).unwrap_or(0))
                ),
            );
        }
        position += to_usize(size);
    }
}
