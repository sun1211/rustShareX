//! ISO base media files: MP4, MOV, 3GP, HEIC, AVIF. Boxes are walked from the file; `ftyp`, `moov` and a top-level
//! `meta` are read into memory (up to 128 MB) and parsed from there.
//!
//! Original: `IsoBaseMediaMetadataReader.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/iso.ts`.

use crate::bytes::{
    byte, i16be, i32be, i64be, latin1_string, sub, tail, to_f64, to_u64, to_usize, u16be, u32be, u64be,
    utf16be_string,
};
use crate::collector::{DateKind, MetadataCollector, MetadataDate};
use crate::error::MetadataError;
use crate::number_format::{format_count, format_custom, format_duration};
use crate::source::{Cursor, MetadataSource, Signal, check_signal};

/// Largest box payload held in memory.
const MAXIMUM_BOX_READ_SIZE: u64 = 128 * 1024 * 1024;
/// Seconds between 1904-01-01 (QuickTime epoch) and 1970-01-01 (Unix epoch).
const QUICKTIME_TO_UNIX_SECONDS: i64 = 2_082_844_800;
/// At most this many boxes are listed per payload.
const MAX_BOXES: usize = 100_000;

/// FourCC as the original reads it: Latin-1 (so "©nam" works), trailing NUL/space trimmed.
fn cc(d: &[u8], o: usize) -> String {
    latin1_string(sub(d, o, 4))
        .trim_end_matches(['\0', ' '])
        .to_owned()
}

/// A 16.16 fixed point number.
fn fixed16(d: &[u8], o: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let v = i32be(d, o) as f64;
    v / 65536.0
}

/// Strict UTF-8 else Latin-1, without trimming NULs.
fn utf8_text(d: &[u8]) -> String {
    match std::str::from_utf8(d) {
        Ok(text) => text.to_owned(),
        Err(_) => latin1_string(d),
    }
}

/// Drop trailing NUL padding.
fn trim_zero(d: &[u8]) -> &[u8] {
    let mut end = d.len();
    // Walk back over the zero padding
    while end > 0 && byte(d, end - 1) == 0 {
        end -= 1;
    }
    sub(d, 0, end)
}

/// A box inside an in-memory payload.
struct MemoryBox {
    /// Offset of the box in the payload.
    offset: usize,
    /// Total size including the header.
    size: usize,
    /// 8, or 16 for large boxes.
    header_size: usize,
    /// The type as a number.
    type_code: u64,
    /// The type as text.
    kind: String,
}

/// The payload bytes of `b`.
fn payload_of<'a>(data: &'a [u8], b: &MemoryBox) -> &'a [u8] {
    sub(data, b.offset + b.header_size, b.size - b.header_size)
}

/// Original: `GetBoxes`: the child boxes of an in-memory payload (at most 100,000).
fn get_boxes(data: &[u8]) -> Vec<MemoryBox> {
    let mut boxes = Vec::new();
    let mut position = 0usize;
    // Each box: size(4) type(4) [largesize(8) when size == 1]; size 0 means "until the end"
    while position + 8 <= data.len() && boxes.len() < MAX_BOXES {
        let size32 = u32be(data, position);
        let type_code = u32be(data, position + 4);
        let mut header_size = 8usize;
        let mut size = to_usize(size32);
        // Large box: 64-bit size after the type
        if size32 == 1 {
            // The 64-bit size must fit
            if position + 16 > data.len() {
                break;
            }
            let extended = u64be(data, position + 8);
            // Boxes beyond 2 GB cannot be held in memory
            if extended > 0x7fff_ffff {
                break;
            }
            size = to_usize(extended);
            header_size = 16;
        } else if size32 == 0 {
            // Extends to the end of the parent
            size = data.len() - position;
        }
        // A box smaller than its header or reaching past the parent is corrupt
        if size < header_size || position + size > data.len() {
            break;
        }
        boxes.push(MemoryBox {
            offset: position,
            size,
            header_size,
            type_code,
            kind: cc(data, position + 4),
        });
        position += size;
    }
    boxes
}

/// A box header read from the file.
struct FileBox {
    /// The type as text.
    kind: String,
    /// Offset in the file.
    offset: u64,
    /// Total size including the header.
    size: u64,
    /// 8, or 16 for large boxes.
    header_size: u64,
}

/// Original: `TryReadBoxHeader`: size and type from the file; extended and "to the end" sizes included.
fn read_file_box_header(c: &mut Cursor<'_>, offset: u64, parent_end: u64) -> Option<FileBox> {
    c.position = offset;
    // Truncated header
    let header = c.try_read_exactly(8)?;
    let size32 = u32be(&header, 0);
    let kind = cc(&header, 4);
    let mut header_size = 8u64;
    let mut size = size32;
    // Large box: 64-bit size after the type
    if size32 == 1 {
        // Truncated header
        let extended = u64be(&c.try_read_exactly(8)?, 0);
        // Sizes beyond 2^53 cannot be addressed
        if extended > (1 << 53) - 1 {
            return None;
        }
        size = extended;
        header_size = 16;
    } else if size32 == 0 {
        size = parent_end.saturating_sub(offset);
    }
    // A box smaller than its header or reaching past the parent is corrupt
    if size < header_size || offset.saturating_add(size) > parent_end {
        return None;
    }
    Some(FileBox {
        kind,
        offset,
        size,
        header_size,
    })
}

/// The top-level box walker.
pub(crate) fn read_iso_base_media(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    let mut track_number = 0u64;
    let mut position = 0u64;
    // 1. Walk the top-level boxes of the file
    while position.saturating_add(8) <= source.size() {
        check_signal(signal)?;
        // Corrupt or truncated box: stop
        let Some(header) = read_file_box_header(&mut c, position, source.size()) else {
            break;
        };
        // 2. Only ftyp, moov and meta are interesting, and only when small enough to hold in memory
        let payload_size = header.size - header.header_size;
        // Only the boxes that hold metadata, and only when small enough, are read
        if payload_size <= MAXIMUM_BOX_READ_SIZE && matches!(header.kind.as_str(), "ftyp" | "moov" | "meta") {
            let payload = source.read(header.offset + header.header_size, payload_size);
            // A short read means the file ended inside the box
            if to_u64(payload.len()) == payload_size {
                // Dispatch on the box type
                match header.kind.as_str() {
                    "ftyp" => read_file_type(&payload, metadata),
                    "moov" => read_movie(&payload, metadata, &mut track_number),
                    _ => read_top_level_meta(&payload, metadata),
                }
            }
        }
        position = header.offset + header.size;
    }
    Ok(())
}

/// `ftyp`: brands.
fn read_file_type(data: &[u8], metadata: &mut MetadataCollector) {
    // Too short for brand + version
    if data.len() < 8 {
        return;
    }
    metadata.add("ISO Base Media", "Major Brand", cc(data, 0));
    metadata.add("ISO Base Media", "Minor Version", u32be(data, 4));
    let mut brands: Vec<String> = Vec::new();
    let mut position = 8usize;
    // Compatible brands: 4-byte entries after the first 8 bytes
    while position + 4 <= data.len() {
        let brand = cc(data, position);
        // Blank entries and repeats are skipped
        if !brand.trim().is_empty() && !brands.contains(&brand) {
            brands.push(brand);
        }
        position += 4;
    }
    metadata.add("ISO Base Media", "Compatible Brands", brands.join(", "));
}

/// `moov`: header, tracks, user data, metadata.
fn read_movie(data: &[u8], metadata: &mut MetadataCollector, track_number: &mut u64) {
    // Children of moov
    for b in get_boxes(data) {
        let payload = payload_of(data, &b);
        // Dispatch on the box type
        match b.kind.as_str() {
            "mvhd" => read_movie_header(payload, metadata),
            "trak" => {
                *track_number += 1;
                read_track(payload, metadata, *track_number);
            }
            "udta" => read_user_data(payload, metadata, "QuickTime Metadata"),
            "meta" => read_meta(payload, metadata),
            _ => {}
        }
    }
}

/// A 32-bit field (version 0) or 64-bit field (version 1).
fn version_field(data: &[u8], version1: bool, offset: usize) -> u64 {
    // Version 1 stores 64-bit values
    if version1 {
        u64be(data, offset)
    } else {
        u32be(data, offset)
    }
}

/// `mvhd`.
fn read_movie_header(data: &[u8], metadata: &mut MetadataCollector) {
    // Too short for the fixed header
    if data.len() < 24 {
        return;
    }
    let version1 = byte(data, 0) == 1;
    let modification_offset = if version1 { 12 } else { 8 }; // version 1 has 64-bit times
    let timescale_offset = if version1 { 20 } else { 12 }; // so every later field moves
    let duration_offset = if version1 { 24 } else { 16 }; // by the same amount
    // The duration field must fit
    if data.len() < duration_offset + if version1 { 8 } else { 4 } {
        return;
    }
    let timescale = u32be(data, timescale_offset);
    let duration = version_field(data, version1, duration_offset);
    add_quicktime_date(
        metadata,
        "Movie",
        "Creation Time",
        version_field(data, version1, 4),
    );
    add_quicktime_date(
        metadata,
        "Movie",
        "Modification Time",
        version_field(data, version1, modification_offset),
    );
    metadata.add("Movie", "Time Scale", timescale);
    // All ones means "unknown duration"
    if timescale > 0 && duration != u64::MAX {
        metadata.add(
            "Movie",
            "Duration",
            format_duration(to_f64(duration) / to_f64(timescale)),
        );
    }
    let rate_offset = if version1 { 32 } else { 20 }; // after the version-dependent fields
    let volume_offset = rate_offset + 4;
    // Rate and volume follow the duration
    if data.len() >= volume_offset + 2 {
        metadata.add("Movie", "Preferred Rate", fixed16(data, rate_offset));
        #[allow(clippy::cast_precision_loss)]
        let volume = i16be(data, volume_offset) as f64 / 256.0;
        metadata.add("Movie", "Preferred Volume", volume);
    }
}

/// `trak`.
fn read_track(data: &[u8], metadata: &mut MetadataCollector, track_number: u64) {
    let group = format!("Track {track_number}");
    let mut media: Option<MemoryBox> = None;
    // Track header and user data now; the media box last because it needs its own pass
    for b in get_boxes(data) {
        // Dispatch on the box type
        match b.kind.as_str() {
            "tkhd" => read_track_header(payload_of(data, &b), metadata, &group),
            "mdia" => media = Some(b),
            "udta" => read_user_data(payload_of(data, &b), metadata, &group),
            _ => {}
        }
    }
    // The media box is parsed last, with the group name ready
    if let Some(m) = media {
        read_media(payload_of(data, &m), metadata, &group);
    }
}

/// A rounded-half-even double as an integer (saturating).
fn round_even(v: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let n = v.round_ties_even() as i64;
    n
}

/// `tkhd`.
fn read_track_header(data: &[u8], metadata: &mut MetadataCollector, group: &str) {
    // Too short for the fixed header
    if data.len() < 84 {
        return;
    }
    let version1 = byte(data, 0) == 1;
    let track_id_offset = if version1 { 20 } else { 12 }; // version 1 has 64-bit times
    let duration_offset = if version1 { 28 } else { 20 }; // so every later field moves
    let matrix_offset = if version1 { 52 } else { 40 }; // by the same amount
    let width_offset = if version1 { 88 } else { 76 }; // for the dimensions too
    // Width and height (16.16 fixed point) must fit
    if data.len() < width_offset + 8 {
        return;
    }
    metadata.add(group, "Track ID", u32be(data, track_id_offset));
    let duration = version_field(data, version1, duration_offset);
    // Zero and "unknown" durations are not shown
    if duration != 0 && duration != u64::MAX {
        metadata.add(group, "Duration Units", duration);
    }
    let width = round_even(fixed16(data, width_offset));
    let height = round_even(fixed16(data, width_offset + 4));
    // Only a visible track has a size
    if width > 0 && height > 0 {
        metadata.add_size(group, width, height);
    }
    // The 2×2 part of the transformation matrix encodes the display rotation
    if data.len() >= matrix_offset + 20 {
        let a = fixed16(data, matrix_offset);
        let b = fixed16(data, matrix_offset + 4);
        // A transform matrix of a quarter turn means rotated video
        let rotation = if (b - 1.0).abs() < 0.01 && a.abs() < 0.01 {
            90
        } else if (a + 1.0).abs() < 0.01 && b.abs() < 0.01 {
            180
        } else if (b + 1.0).abs() < 0.01 && a.abs() < 0.01 {
            270
        } else {
            0
        };
        // Only rotated tracks report a rotation
        if rotation != 0 {
            metadata.add(group, "Rotation", format!("{rotation}°"));
        }
    }
}

/// `mdia`.
fn read_media(data: &[u8], metadata: &mut MetadataCollector, group: &str) {
    let mut handler_type = String::new();
    // mdhd (timing, language), hdlr (kind of track), minf (sample descriptions)
    for b in get_boxes(data) {
        let payload = payload_of(data, &b);
        // Dispatch on the box type
        match b.kind.as_str() {
            "mdhd" => read_media_header(payload, metadata, group),
            "hdlr" => handler_type = read_handler(payload, metadata, group),
            "minf" => read_media_information(payload, metadata, group, &handler_type),
            _ => {}
        }
    }
}

/// `mdhd`.
fn read_media_header(data: &[u8], metadata: &mut MetadataCollector, group: &str) {
    // Too short for the fixed header
    if data.len() < 24 {
        return;
    }
    let version1 = byte(data, 0) == 1;
    let timescale_offset = if version1 { 20 } else { 12 }; // version 1 has 64-bit times
    let duration_offset = if version1 { 24 } else { 16 }; // so every later field moves
    let language_offset = if version1 { 32 } else { 20 }; // by the same amount
    // Language field must fit
    if data.len() < language_offset + 2 {
        return;
    }
    let timescale = u32be(data, timescale_offset);
    let duration = version_field(data, version1, duration_offset);
    metadata.add(group, "Media Time Scale", timescale);
    // All ones means "unknown duration"
    if timescale > 0 && duration != u64::MAX {
        metadata.add(
            group,
            "Media Duration",
            format_duration(to_f64(duration) / to_f64(timescale)),
        );
    }
    let language = u16be(data, language_offset);
    // Packed ISO-639-2/T: three 5-bit letters, each offset from 0x60; 0 and 0x7FFF mean undetermined
    if language != 0 && language != 0x7fff {
        let letter = |shift: u32| char::from(u8::try_from(((language >> shift) & 31) + 0x60).unwrap_or(b'?'));
        metadata.add(
            group,
            "Language",
            [letter(10), letter(5), letter(0)].iter().collect::<String>(),
        );
    }
}

/// `hdlr`: returns the handler type.
fn read_handler(data: &[u8], metadata: &mut MetadataCollector, group: &str) -> String {
    // Too short for type and flags
    if data.len() < 12 {
        return String::new();
    }
    let kind = cc(data, 8);
    // Map the four-character handler code to a friendly name
    let shown = match kind.as_str() {
        "vide" => "Video",
        "soun" => "Audio",
        "text" | "sbtl" | "subt" => "Subtitle",
        "meta" => "Metadata",
        "hint" => "Hint",
        other => other,
    };
    metadata.add(group, "Handler Type", shown);
    // The handler name starts at byte 24, either a Pascal string (QuickTime) or plain text (MP4)
    if data.len() > 24 {
        let mut name = trim_zero(tail(data, 24));
        // A leading length byte equal to the remaining length marks a Pascal string
        if !name.is_empty() {
            if usize::from(byte(name, 0)) == name.len() - 1 {
                name = tail(name, 1);
            }
            metadata.add(group, "Handler Name", utf8_text(name));
        }
    }
    kind
}

/// `minf`: only the sample table (`stbl`) → sample descriptions (`stsd`) matter.
fn read_media_information(data: &[u8], metadata: &mut MetadataCollector, group: &str, handler_type: &str) {
    // Only the sample table holds sample descriptions
    for b in get_boxes(data).iter().filter(|b| b.kind == "stbl") {
        let table = payload_of(data, b);
        // stsd lists the codecs
        for child in get_boxes(table).iter().filter(|b| b.kind == "stsd") {
            read_sample_descriptions(payload_of(table, child), metadata, group, handler_type);
        }
    }
}

/// Display name of a codec sample entry.
fn codec_name(codec: &str) -> String {
    match codec {
        // H.264 and HEVC keep the sample entry name in brackets
        "avc1" | "avc3" => format!("H.264 / AVC ({codec})"),
        "hvc1" | "hev1" => format!("H.265 / HEVC ({codec})"),
        "av01" => "AV1".to_owned(),
        "vp09" => "VP9".to_owned(),
        "mp4v" => "MPEG-4 Visual".to_owned(),
        "jpeg" => "Motion JPEG".to_owned(),
        "ap4h" => "Apple ProRes 4444".to_owned(),
        "apch" => "Apple ProRes 422 HQ".to_owned(),
        "apcn" => "Apple ProRes 422".to_owned(),
        "apcs" => "Apple ProRes 422 LT".to_owned(),
        "apco" => "Apple ProRes 422 Proxy".to_owned(),
        "mp4a" => "MPEG-4 Audio / AAC".to_owned(),
        "ac-3" => "Dolby Digital (AC-3)".to_owned(),
        "ec-3" => "Dolby Digital Plus (E-AC-3)".to_owned(),
        "alac" => "Apple Lossless".to_owned(),
        "Opus" => "Opus".to_owned(),
        "flac" => "FLAC".to_owned(),
        other => other.to_owned(),
    }
}

/// `stsd`.
fn read_sample_descriptions(data: &[u8], metadata: &mut MetadataCollector, group: &str, handler_type: &str) {
    // Too short for the entry count
    if data.len() < 8 {
        return;
    }
    let count = to_usize(u32be(data, 4).min(64));
    let mut position = 8usize;
    // One entry per codec; entries are size(4) format(4) then format-specific fields
    for index in 0..count {
        // The entry header must fit
        if position + 8 > data.len() {
            break;
        }
        let size = to_usize(u32be(data, position));
        // A corrupt entry size ends the list
        if size < 8 || position + size > data.len() {
            break;
        }
        let entry = sub(data, position, size);
        // The first entry is the codec; later ones are numbered
        let label = if index == 0 {
            "Codec".to_owned()
        } else {
            format!("Codec {}", index + 1)
        };
        metadata.add(group, &label, codec_name(&cc(entry, 4)));
        // Video entries carry size and depth, audio entries channels and rate
        if handler_type == "vide" && entry.len() >= 36 {
            // VisualSampleEntry: width/height at 32/34, depth at 82
            metadata.add_size(group, u16be(entry, 32), u16be(entry, 34));
            // Long entries carry the bit depth
            if entry.len() >= 84 {
                metadata.add(group, "Bit Depth", u16be(entry, 82));
            }
        } else if handler_type == "soun" && entry.len() >= 36 {
            // AudioSampleEntry: channels at 24, sample size at 26, sample rate (16.16) at 32
            metadata.add(group, "Channels", u16be(entry, 24));
            metadata.add(group, "Bits Per Sample", u16be(entry, 26));
            metadata.add(
                group,
                "Sample Rate",
                format!("{} Hz", format_custom(fixed16(entry, 32), 0, 3, 1)),
            );
        }
        position += size;
    }
}

/// Display name of an iTunes/QuickTime atom.
fn metadata_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "©nam" => "Title",
        "©ART" => "Artist",
        "©alb" => "Album",
        "©day" => "Date",
        "©too" => "Encoder",
        "©cmt" => "Comment",
        "©gen" => "Genre",
        "©wrt" => "Composer",
        "©cpy" => "Copyright",
        "©grp" => "Grouping",
        "aART" => "Album Artist",
        "desc" => "Description",
        "ldes" => "Long Description",
        "©xyz" => "Location",
        "keyw" => "Keywords",
        "purd" => "Purchase Date",
        "tvsh" => "TV Show",
        "tven" => "TV Episode ID",
        "tvnn" => "TV Network",
        "catg" => "Category",
        "purl" => "Podcast URL",
        "egid" => "Episode Global ID",
        "covr" => "Cover Art",
        "trkn" => "Track Number",
        "disk" => "Disc Number",
        "tmpo" => "Tempo",
        _ => return None,
    })
}

/// `udta`.
fn read_user_data(data: &[u8], metadata: &mut MetadataCollector, group: &str) {
    // One child box per iteration
    for b in get_boxes(data) {
        let mut payload = payload_of(data, &b);
        // A nested meta box holds a key/value list
        if b.kind == "meta" {
            read_meta(payload, metadata);
            continue;
        }
        // Unknown boxes and empty payloads carry nothing we show
        let Some(name) = metadata_name(&b.kind).filter(|_| !payload.is_empty()) else {
            continue;
        };
        // QuickTime text atoms: 2-byte length and 2-byte language before the text
        if payload.len() >= 4 {
            let length = to_usize(u16be(payload, 0));
            // A text length that fits the box selects the text
            if length > 0 && length <= payload.len() - 4 {
                payload = sub(payload, 4, length);
            }
        }
        metadata.add(group, name, utf8_text(trim_zero(payload)));
    }
}

/// `meta`: a full box with a keys list and an item list.
fn read_meta(data: &[u8], metadata: &mut MetadataCollector) {
    // meta is a full box: 4 bytes of version/flags precede the children
    if data.len() < 4 {
        return;
    }
    let children = tail(data, 4);
    let mut keys: Vec<String> = Vec::new();
    let mut item_list: Option<MemoryBox> = None;
    // keys list and item list
    for b in get_boxes(children) {
        // Dispatch on the box type
        match b.kind.as_str() {
            "keys" => keys = read_metadata_keys(payload_of(children, &b)),
            "ilst" => item_list = Some(b),
            _ => {}
        }
    }
    // Items are named through the keys list, so it is read first
    if let Some(list) = item_list {
        read_item_list(payload_of(children, &list), &keys, metadata);
    }
}

/// `keys`.
fn read_metadata_keys(data: &[u8]) -> Vec<String> {
    let mut keys = Vec::new();
    // Too short for the entry count
    if data.len() < 8 {
        return keys;
    }
    let count = to_usize(u32be(data, 4).min(4096));
    let mut position = 8usize;
    // Each key: size(4) namespace(4) name
    for _ in 0..count {
        // The entry header must fit
        if position + 8 > data.len() {
            break;
        }
        let size = to_usize(u32be(data, position));
        // A corrupt entry size ends the list
        if size < 8 || position + size > data.len() {
            break;
        }
        keys.push(utf8_text(sub(data, position + 8, size - 8)));
        position += size;
    }
    keys
}

/// `ilst`.
fn read_item_list(data: &[u8], keys: &[String], metadata: &mut MetadataCollector) {
    // One item per iteration
    for item in get_boxes(data) {
        // The item's type is either a 1-based index into `keys` (QuickTime keyed metadata) or an iTunes atom name
        let keyed = if item.type_code > 0 {
            keys.get(to_usize(item.type_code) - 1)
        } else {
            None
        };
        // Keyed items use the key's name; others the box type
        let name = match keyed {
            Some(key) => key.clone(),
            None => metadata_name(&item.kind).map_or_else(|| item.kind.clone(), str::to_owned),
        };
        let item_data = payload_of(data, &item);
        // Free-form iTunes item: a "name" box followed by "data" boxes
        if item.kind == "----" {
            let mut custom = String::new();
            // Children in order: the name applies to the data boxes after it
            for child in get_boxes(item_data) {
                let payload = payload_of(item_data, &child);
                // A "name" box overrides the label; a "data" box holds the value
                if child.kind == "name" && payload.len() > 4 {
                    custom = utf8_text(tail(payload, 4));
                } else if child.kind == "data" {
                    // The custom name wins when present
                    add_item_data(if custom.is_empty() { &name } else { &custom }, payload, metadata);
                }
            }
        } else {
            // Plain item: every data child is a value
            for child in get_boxes(item_data).iter().filter(|b| b.kind == "data") {
                add_item_data(&name, payload_of(item_data, child), metadata);
            }
        }
    }
}

/// Big-endian signed integers of 1, 2, 4 or 8+ bytes; other lengths read as 0.
fn read_signed_integer(d: &[u8]) -> String {
    // Pick the width from the value length
    match d.len() {
        1 => i64::from(i8::from_be_bytes([byte(d, 0)])).to_string(),
        2 => i16be(d, 0).to_string(),
        4 => i32be(d, 0).to_string(),
        n if n >= 8 => i64be(d, 0).to_string(),
        _ => "0".to_owned(),
    }
}

/// Big-endian unsigned integers of 1, 2, 4 or 8+ bytes; other lengths read as 0.
fn read_unsigned_integer(d: &[u8]) -> String {
    // Pick the width from the value length; the cases mirror `read_signed_integer`
    match d.len() {
        1 => byte(d, 0).to_string(),
        2 => u16be(d, 0).to_string(),
        4 => u32be(d, 0).to_string(),
        n if n >= 8 => u64be(d, 0).to_string(),
        _ => "0".to_owned(),
    }
}

/// Original: `IsMostlyText`: at least three quarters printable ASCII or UTF-8 lead/continuation bytes.
fn is_mostly_text(d: &[u8]) -> bool {
    // An empty value is not text
    if d.is_empty() {
        return false;
    }
    // Printable ASCII, or a byte that can start a multi-byte UTF-8 sequence
    let text_bytes = d
        .iter()
        .filter(|&&v| (0x20..0x7f).contains(&v) || v >= 0xc2)
        .count();
    text_bytes >= d.len() * 3 / 4
}

/// One `data` box of an item.
fn add_item_data(name: &str, data: &[u8], metadata: &mut MetadataCollector) {
    // Too short for type and locale
    if data.len() < 8 {
        return;
    }
    // data box: type indicator (24 bits) + locale, then the value
    let kind = u32be(data, 0) & 0x00ff_ffff;
    let value = tail(data, 8);
    let count = |n: usize| format_count(i128::from(to_u64(n)));
    // Well-known data types: 1 UTF-8, 2 UTF-16, 13/14 images, 21/22 integers
    let text = match kind {
        1 => utf8_text(value),
        2 => utf16be_string(value),
        13 => format!("JPEG image ({} bytes)", count(value.len())),
        14 => format!("PNG image ({} bytes)", count(value.len())),
        21 => read_signed_integer(value),
        22 => read_unsigned_integer(value),
        _ if is_mostly_text(value) => utf8_text(trim_zero(value)),
        _ => format!("{} bytes", count(value.len())),
    };
    metadata.add("Metadata", name, text);
}

/// Top-level `meta`: items, plus HEIC/AVIF image dimensions.
fn read_top_level_meta(data: &[u8], metadata: &mut MetadataCollector) {
    read_meta(data, metadata);
    // HEIC/AVIF: image dimensions live in ispe boxes inside iprp/ipco
    // The meta box is a full box: skip its 4 version/flags bytes so the child boxes line up (the original did not)
    find_image_spatial_extents(tail(data, 4), metadata, 0);
}

/// `ispe` boxes under `iprp`/`ipco`.
fn find_image_spatial_extents(data: &[u8], metadata: &mut MetadataCollector, depth: usize) {
    // Bounded recursion: malicious files can nest boxes arbitrarily
    if depth > 8 {
        return;
    }
    // One child box per iteration
    for b in get_boxes(data) {
        let payload = payload_of(data, &b);
        // Image spatial extents: version/flags then width and height
        if b.kind == "ispe" && payload.len() >= 12 {
            metadata.add_size("Image Properties", i32be(payload, 4), i32be(payload, 8));
        } else if matches!(b.kind.as_str(), "iprp" | "ipco" | "iref" | "iinf" | "dinf") {
            find_image_spatial_extents(payload, metadata, depth + 1);
        }
    }
}

/// Original: `AddQuickTimeDate`: seconds since 1904, ignored when zero or implausibly large.
fn add_quicktime_date(metadata: &mut MetadataCollector, group: &str, name: &str, seconds: u64) {
    // Zero and implausible values are ignored
    if seconds == 0 || seconds > 10_000_000_000 {
        return;
    }
    let unix = i64::try_from(seconds).unwrap_or(0) - QUICKTIME_TO_UNIX_SECONDS;
    metadata.add(
        group,
        name,
        MetadataDate {
            epoch_ms: unix * 1000,
            kind: DateKind::Utc,
            offset_minutes: 0,
        },
    );
}
