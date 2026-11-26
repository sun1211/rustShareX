//! Matroska and WebM. EBML elements are walked from the file; the info, tracks and tags elements (up to 128 MB each)
//! are read into memory and parsed from there.
//!
//! Original: `MatroskaMetadataReader.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/matroska.ts`.

use crate::bytes::{byte, latin1_string, sub, to_f64, to_usize};
use crate::collector::{DateKind, MetadataCollector, MetadataDate};
use crate::error::MetadataError;
use crate::number_format::{format_count, format_custom, format_duration};
use crate::source::{Cursor, MetadataSource, Signal, check_signal};

/// Largest element held in memory.
const MAXIMUM_ELEMENT_READ_SIZE: u64 = 128 * 1024 * 1024;
/// 2001-01-01T00:00:00Z in epoch milliseconds (Matroska dates count from here).
const MATROSKA_EPOCH_MS: i64 = 978_307_200_000;
/// At most this many elements are listed per payload.
const MAX_ELEMENTS: usize = 100_000;
/// Nesting cap for SimpleTag.
const MAX_TAG_DEPTH: usize = 16;

/// EBML header id.
pub(crate) const ID_EBML: u64 = 0x1a45_dfa3;
/// Segment id.
pub(crate) const ID_SEGMENT: u64 = 0x1853_8067;
/// Segment information id.
pub(crate) const ID_INFO: u64 = 0x1549_a966;
/// Tracks id.
pub(crate) const ID_TRACKS: u64 = 0x1654_ae6b;
/// Tags id.
pub(crate) const ID_TAGS: u64 = 0x1254_c367;

/// An element inside an in-memory payload.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MemoryElement {
    /// Element id (with its length marker).
    pub id: u64,
    /// Offset of the payload.
    pub payload_offset: usize,
    /// Payload size.
    pub size: usize,
}

/// An element header read from the file.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamElement {
    /// Element id (with its length marker).
    pub id: u64,
    /// Offset of the header.
    pub offset: u64,
    /// Offset of the payload.
    pub payload_offset: u64,
    /// Payload size (0 when unknown).
    pub size: u64,
    /// True when the size field was all ones.
    pub unknown_size: bool,
}

/// The payload of `e`.
pub(crate) fn payload_of<'a>(data: &'a [u8], e: &MemoryElement) -> &'a [u8] {
    sub(data, e.payload_offset, e.size)
}

/// Number of bytes of a variable-length integer from its first byte (leading zeros + 1), or 0 when invalid.
pub(crate) fn vint_width(first: u8) -> usize {
    // The position of the first set bit gives the width; zero has none
    if first == 0 {
        0
    } else {
        usize::try_from(first.leading_zeros()).unwrap_or(8) + 1
    }
}

/// A parsed variable-length integer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VInt {
    /// The value (ids keep their marker bit, sizes drop it).
    pub value: u64,
    /// All value bits set: "unknown size".
    pub unknown: bool,
}

/// Combine the first byte and the following bytes into one value; ids keep their length marker bit, sizes drop it.
pub(crate) fn build_vint(first: u8, rest: &[u8], keep_marker: bool) -> Option<VInt> {
    let width = vint_width(first);
    // Ids are at most 4 bytes, sizes at most 8
    if width == 0 || width > if keep_marker { 4 } else { 8 } {
        return None;
    }
    // The continuation bytes must match the width
    if rest.len() != width - 1 {
        return None;
    }
    // Widened so that an 8-byte width (mask 0) does not overflow the shift
    let low_mask = u8::try_from(0xffu16 >> width).unwrap_or(0);
    // Ids keep their marker bit, sizes lose it
    let mut value = u64::from(if keep_marker { first } else { first & low_mask });
    let mut all_ones = !keep_marker && (first & low_mask) == low_mask;
    // Remaining bytes, big-endian; an all-ones value marks "unknown size"
    for &next in rest {
        value = (value << 8) | u64::from(next);
        all_ones = all_ones && next == 0xff;
    }
    Some(VInt {
        value,
        unknown: all_ones,
    })
}

/// A variable-length integer from the file.
fn read_file_vint(c: &mut Cursor<'_>, keep_marker: bool) -> Option<VInt> {
    // EOF or a zero byte (no marker bit) is invalid
    let first = c.read_byte().filter(|b| *b != 0)?;
    let width = vint_width(first);
    // Ids are at most 4 bytes, sizes at most 8
    if width > if keep_marker { 4 } else { 8 } {
        return None;
    }
    let rest = c.try_read_exactly(u64::try_from(width - 1).unwrap_or(0))?;
    build_vint(first, &rest, keep_marker)
}

/// Original: `TryReadElementHeader` on a stream: id, size, payload offset.
pub(crate) fn read_file_element(c: &mut Cursor<'_>, parent_end: u64) -> Option<StreamElement> {
    let offset = c.position;
    // Not an id: truncated or invalid
    let id = read_file_vint(c, true)?;
    // Not a size: truncated or invalid
    let size = read_file_vint(c, false)?;
    let payload_offset = c.position;
    // A known size must stay inside the parent
    if !size.unknown && payload_offset.saturating_add(size.value) > parent_end {
        return None;
    }
    Some(StreamElement {
        id: id.value,
        offset,
        payload_offset,
        // An unknown size is reported as zero
        size: if size.unknown { 0 } else { size.value },
        unknown_size: size.unknown,
    })
}

/// Original: `GetElements`: the elements of an in-memory payload (at most 100,000).
pub(crate) fn get_elements(data: &[u8]) -> Vec<MemoryElement> {
    let mut elements = Vec::new();
    let mut position = 0usize;
    // Elements back to back until the data ends
    while position < data.len() && elements.len() < MAX_ELEMENTS {
        let first = byte(data, position);
        // A zero byte cannot start an id
        if first == 0 {
            break;
        }
        let id_width = vint_width(first);
        // Invalid id width or no room for a size
        if id_width > 4 || position + id_width >= data.len() {
            break;
        }
        let size_start = position + id_width;
        let size_first = byte(data, size_start);
        let size_width = vint_width(size_first);
        // Invalid size marker, or the size field does not fit
        if size_first == 0 || size_width == 0 || size_width > 8 || size_start + size_width > data.len() {
            break;
        }
        let id = build_vint(first, sub(data, position + 1, id_width - 1), true);
        let size = build_vint(size_first, sub(data, size_start + 1, size_width - 1), false);
        // Unparsable id or size
        let (Some(id), Some(size)) = (id, size) else { break };
        let payload_offset = size_start + size_width;
        // Unknown size: the element runs to the end of the data; a known one must fit
        let length = if size.unknown {
            data.len() - payload_offset
        } else if size.value > 0x7fff_ffff || payload_offset.saturating_add(to_usize(size.value)) > data.len()
        {
            break;
        } else {
            to_usize(size.value)
        };
        elements.push(MemoryElement {
            id: id.value,
            payload_offset,
            size: length,
        });
        // After an unknown-size element nothing reliable follows
        if size.unknown {
            break;
        }
        position = payload_offset + length;
    }
    elements
}

/// Unsigned big-endian value of at most 8 bytes.
fn read_unsigned(v: &[u8]) -> u64 {
    // At most 8 bytes, big-endian
    sub(v, 0, 8)
        .iter()
        .fold(0u64, |acc, &b| (acc << 8) | u64::from(b))
}

/// Signed big-endian value of 1..=8 bytes.
fn read_signed(v: &[u8]) -> i64 {
    // Only 1..8 byte values are integers
    if v.is_empty() || v.len() > 8 {
        return 0;
    }
    // Sign-extend from the top bit of the value
    let fill = if byte(v, 0) & 0x80 != 0 { 0xff } else { 0 };
    let mut padded = [fill; 8];
    // Right-align the value in the 8-byte buffer
    for (slot, &b) in padded.iter_mut().skip(8 - v.len()).zip(v) {
        *slot = b;
    }
    i64::from_be_bytes(padded)
}

/// Big-endian IEEE single or double.
fn read_float(v: &[u8]) -> f64 {
    // 4-byte single or 8-byte double, big-endian
    match v.len() {
        4 => f64::from(f32::from_bits(u32::from_be_bytes([
            byte(v, 0),
            byte(v, 1),
            byte(v, 2),
            byte(v, 3),
        ]))),
        8 => f64::from_bits(read_unsigned(v)),
        _ => 0.0,
    }
}

/// Strict UTF-8 first, Latin-1 otherwise; trailing NULs are padding.
fn read_string(v: &[u8]) -> String {
    let text = match std::str::from_utf8(v) {
        Ok(t) => t.to_owned(),
        Err(_) => latin1_string(v),
    };
    text.trim_end_matches('\0').to_owned()
}

/// Upper-case hex.
fn hex(v: &[u8]) -> String {
    v.iter().map(|b| format!("{b:02X}")).collect()
}

/// Display name of a track type.
fn track_type(n: u64) -> String {
    match n {
        1 => "Video".to_owned(),
        2 => "Audio".to_owned(),
        3 => "Complex".to_owned(),
        16 => "Logo".to_owned(),
        17 => "Subtitle".to_owned(),
        18 => "Buttons".to_owned(),
        32 => "Control".to_owned(),
        33 => "Metadata".to_owned(),
        other => other.to_string(),
    }
}

/// The Matroska reader.
pub(crate) fn read_matroska(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    // 1. The file must start with an EBML header element; not a Matroska/WebM file otherwise
    let Some(ebml) = read_file_element(&mut c, source.size()).filter(|e| e.id == ID_EBML) else {
        return Ok(());
    };
    // Very large EBML headers are skipped
    if ebml.size <= MAXIMUM_ELEMENT_READ_SIZE {
        read_ebml_header(&source.read(ebml.payload_offset, ebml.size), metadata);
    }
    // 2. Find the segment after the EBML header
    let mut segment: Option<StreamElement> = None;
    let mut position = ebml.payload_offset.saturating_add(ebml.size);
    // Skip elements until the segment
    while position < source.size() {
        c.position = position;
        // Unreadable element: give up
        let Some(candidate) = read_file_element(&mut c, source.size()) else {
            return Ok(());
        };
        // Found the segment
        if candidate.id == ID_SEGMENT {
            segment = Some(candidate);
            break;
        }
        // Cannot skip an element of unknown size
        if candidate.unknown_size {
            return Ok(());
        }
        position = candidate.payload_offset.saturating_add(candidate.size);
    }
    // No segment, nothing to read
    let Some(segment) = segment else { return Ok(()) };
    // 3. Walk the segment's top-level elements; unknown size extends to the end of the file
    let segment_end = if segment.unknown_size {
        source.size()
    } else {
        segment.payload_offset.saturating_add(segment.size)
    };
    c.position = segment.payload_offset;
    // Top-level elements of the segment
    while c.position < segment_end {
        check_signal(signal)?;
        let start = c.position;
        // Unreadable element: stop
        let Some(element) = read_file_element(&mut c, segment_end) else {
            break;
        };
        // Info, Tracks and Tags are small: read and parse them
        if !element.unknown_size
            && element.size <= MAXIMUM_ELEMENT_READ_SIZE
            && matches!(element.id, ID_INFO | ID_TRACKS | ID_TAGS)
        {
            let data = source.read(element.payload_offset, element.size);
            // Each element id has its own reader
            match element.id {
                ID_INFO => read_info(&data, metadata),
                ID_TRACKS => read_tracks(&data, metadata),
                _ => read_tags(&data, metadata),
            }
        }
        // Cannot skip an element of unknown size
        if element.unknown_size {
            break;
        }
        c.position = element.payload_offset.saturating_add(element.size);
        // No progress means a zero-sized loop: stop
        if c.position <= start {
            break;
        }
    }
    Ok(())
}

/// The EBML header fields.
fn read_ebml_header(data: &[u8], metadata: &mut MetadataCollector) {
    // One field per element
    for element in get_elements(data) {
        let value = payload_of(data, &element);
        // EBML header fields: document type and version limits
        match element.id {
            0x4282 => metadata.add("EBML", "Document Type", read_string(value)),
            0x4287 => metadata.add("EBML", "Document Type Version", read_unsigned(value)),
            0x4285 => metadata.add("EBML", "Document Type Read Version", read_unsigned(value)),
            0x42f7 => metadata.add("EBML", "EBML Read Version", read_unsigned(value)),
            0x42f2 => metadata.add("EBML", "Maximum ID Length", read_unsigned(value)),
            0x42f3 => metadata.add("EBML", "Maximum Size Length", read_unsigned(value)),
            _ => {}
        }
    }
}

/// Segment information.
fn read_info(data: &[u8], metadata: &mut MetadataCollector) {
    // Default timestamp scale: 1,000,000 ns (1 ms)
    let mut timestamp_scale = 1_000_000u64;
    let mut duration: Option<f64> = None;
    // Each child element is one Segment Information field
    for element in get_elements(data) {
        let value = payload_of(data, &element);
        // One Segment Information field per id
        match element.id {
            0x2a_d7b1 => {
                timestamp_scale = read_unsigned(value);
                metadata.add(
                    "Matroska Info",
                    "Timestamp Scale",
                    format!("{} ns", format_count(i128::from(timestamp_scale))),
                );
            }
            0x4489 => duration = Some(read_float(value)),
            // Date UTC: signed nanoseconds since 2001-01-01
            0x4461 if value.len() == 8 => {
                let epoch_ms =
                    MATROSKA_EPOCH_MS.saturating_add((read_signed(value) / 100).div_euclid(10_000));
                // Skip dates outside the valid calendar range (years 1..9999)
                if (-62_135_596_800_000..=253_402_300_799_999).contains(&epoch_ms) {
                    metadata.add(
                        "Matroska Info",
                        "Date UTC",
                        MetadataDate {
                            epoch_ms,
                            kind: DateKind::Utc,
                            offset_minutes: 0,
                        },
                    );
                }
            }
            0x7ba9 => metadata.add("Matroska Info", "Title", read_string(value)),
            0x4d80 => metadata.add("Matroska Info", "Muxing Application", read_string(value)),
            0x5741 => metadata.add("Matroska Info", "Writing Application", read_string(value)),
            0x7384 => metadata.add("Matroska Info", "Segment Filename", read_string(value)),
            0x73a4 => metadata.add("Matroska Info", "Segment UID", hex(value)),
            _ => {}
        }
    }
    // Duration is in timestamp-scale units
    if let Some(d) = duration.filter(|d| *d > 0.0) {
        metadata.add(
            "Matroska Info",
            "Duration",
            format_duration(d * to_f64(timestamp_scale) / 1_000_000_000.0),
        );
    }
}

/// Tracks: each TrackEntry (0xAE) becomes "Track N".
fn read_tracks(data: &[u8], metadata: &mut MetadataCollector) {
    let mut index = 0u64;
    // One entry per track
    for element in get_elements(data).iter().filter(|e| e.id == 0xae) {
        index += 1;
        read_track(payload_of(data, element), metadata, index);
    }
}

/// Yes/No of an unsigned flag.
fn yes_no(v: &[u8]) -> &'static str {
    // Any non-zero value is true
    if read_unsigned(v) != 0 { "Yes" } else { "No" }
}

/// Nanoseconds as `0.### ms`.
fn millis(v: &[u8]) -> String {
    format!(
        "{} ms",
        format_custom(to_f64(read_unsigned(v)) / 1_000_000.0, 0, 3, 1)
    )
}

/// One TrackEntry.
fn read_track(data: &[u8], metadata: &mut MetadataCollector, index: u64) {
    let group = format!("Track {index}");
    let mut video: Option<&[u8]> = None;
    let mut audio: Option<&[u8]> = None;
    // Each child element is one track field
    for element in get_elements(data) {
        let value = payload_of(data, &element);
        // One track field per id
        match element.id {
            0xd7 => metadata.add(&group, "Track Number", read_unsigned(value)),
            0x73c5 => metadata.add(&group, "Track UID", read_unsigned(value)),
            0x83 => metadata.add(&group, "Track Type", track_type(read_unsigned(value))),
            0xb9 => metadata.add(&group, "Enabled", yes_no(value)),
            0x88 => metadata.add(&group, "Default", yes_no(value)),
            0x55aa => metadata.add(&group, "Forced", yes_no(value)),
            0x9c => metadata.add(&group, "Lacing", yes_no(value)),
            0x23_e383 => metadata.add(&group, "Default Frame Duration", millis(value)),
            0x536e => metadata.add(&group, "Name", read_string(value)),
            0x22_b59c => metadata.add(&group, "Language", read_string(value)),
            0x22_b59d => metadata.add(&group, "Language (BCP 47)", read_string(value)),
            0x86 => metadata.add(&group, "Codec ID", read_string(value)),
            0x25_8688 => metadata.add(&group, "Codec Name", read_string(value)),
            0x56aa => metadata.add(&group, "Codec Delay", millis(value)),
            0x56bb => metadata.add(&group, "Seek Pre-roll", millis(value)),
            0xe0 => video = Some(value),
            0xe1 => audio = Some(value),
            _ => {}
        }
    }
    // Video and audio settings are nested elements, shown after the track's own fields
    if let Some(v) = video {
        read_video_track(v, metadata, &group);
    }
    // Audio settings follow the video ones
    if let Some(a) = audio {
        read_audio_track(a, metadata, &group);
    }
}

/// Video settings: pixel size, display size, interlacing, stereo and alpha modes.
fn read_video_track(data: &[u8], metadata: &mut MetadataCollector, group: &str) {
    let mut width = 0u64;
    let mut height = 0u64;
    // Each child element is one video field
    for element in get_elements(data) {
        let value = payload_of(data, &element);
        // One video field per id
        match element.id {
            0xb0 => width = read_unsigned(value).min(0x7fff_ffff),
            0xba => height = read_unsigned(value).min(0x7fff_ffff),
            0x54b0 => metadata.add(group, "Display Width", read_unsigned(value)),
            0x54ba => metadata.add(group, "Display Height", read_unsigned(value)),
            0x9a => {
                // 1 interlaced, 2 progressive, anything else undetermined
                let shown = match read_unsigned(value) {
                    1 => "Yes",
                    2 => "No",
                    _ => "Unknown",
                };
                metadata.add(group, "Interlaced", shown);
            }
            0x53b8 => metadata.add(group, "Stereo Mode", read_unsigned(value)),
            0x53c0 => metadata.add(group, "Alpha Mode", read_unsigned(value)),
            _ => {}
        }
    }
    metadata.add_size(group, width, height);
}

/// Audio settings.
fn read_audio_track(data: &[u8], metadata: &mut MetadataCollector, group: &str) {
    // Each child element is one audio field
    for element in get_elements(data) {
        let value = payload_of(data, &element);
        // One audio field per id
        match element.id {
            0xb5 => metadata.add(
                group,
                "Sampling Frequency",
                format!("{} Hz", format_custom(read_float(value), 0, 3, 1)),
            ),
            0x78b5 => metadata.add(
                group,
                "Output Sampling Frequency",
                format!("{} Hz", format_custom(read_float(value), 0, 3, 1)),
            ),
            0x9f => metadata.add(group, "Channels", read_unsigned(value)),
            0x6264 => metadata.add(group, "Bit Depth", read_unsigned(value)),
            _ => {}
        }
    }
}

/// Tags (0x7373) hold SimpleTags (0x67C8); unnamed ones are called "Tag N".
fn read_tags(data: &[u8], metadata: &mut MetadataCollector) {
    let mut tag_index = 0u64;
    // One Tag element per iteration
    for tag in get_elements(data).iter().filter(|e| e.id == 0x7373) {
        let tag_data = payload_of(data, tag);
        // One SimpleTag per child
        for child in get_elements(tag_data).iter().filter(|e| e.id == 0x67c8) {
            tag_index += 1;
            read_simple_tag(
                payload_of(tag_data, child),
                metadata,
                &format!("Tag {tag_index}"),
                0,
            );
        }
    }
}

/// One SimpleTag (and its nested ones).
fn read_simple_tag(data: &[u8], metadata: &mut MetadataCollector, fallback_name: &str, depth: usize) {
    let mut name = fallback_name.to_owned();
    let mut value: Option<String> = None;
    let mut nested: Vec<&[u8]> = Vec::new();
    // Each child element is a part of the simple tag
    for element in get_elements(data) {
        let payload = payload_of(data, &element);
        // TagName, TagString, TagBinary (size only), nested SimpleTag
        match element.id {
            0x45a3 => name = read_string(payload),
            0x4487 => value = Some(read_string(payload)),
            0x4485 => {
                value = Some(format!(
                    "{} bytes",
                    format_count(i128::try_from(payload.len()).unwrap_or(0))
                ))
            }
            0x67c8 => nested.push(payload),
            _ => {}
        }
    }
    // A tag without a string value shows nothing itself
    if let Some(v) = value {
        metadata.add("Matroska Tags", &name, v);
    }
    // Pathological nesting is not followed
    if depth >= MAX_TAG_DEPTH {
        return;
    }
    // Nested tags inherit this tag's name as their fallback
    for child in nested {
        read_simple_tag(child, metadata, &name, depth + 1);
    }
}
