//! Image container readers: JPEG, PNG, GIF, BMP, ICO. TIFF and WebP are delegated to their own readers.
//! All parsing is byte-exact against the original: chunk limits, field names and value formats.
//!
//! Original: `ImageMetadataReader.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/image.ts`.

use std::collections::BTreeMap;

use crate::bytes::{
    ascii_string, byte, decode_text, i32be, i32le, index_of_byte, latin1_string, starts_with_at, sub, tail,
    to_f64, to_usize, u16be, u16le, u32be, u32le, utf8_string,
};
use crate::collector::{MetadataCollector, MetadataInput, utc_date};
use crate::error::MetadataError;
use crate::format::MetadataFormat;
use crate::icc::read_icc;
use crate::number_format::{format_custom, format_duration};
use crate::riff::read_webp;
use crate::source::{Cursor, MetadataSource, Signal, check_signal};
use crate::tiff::{read_tiff, read_tiff_file};
use crate::xmp::read_xmp;

/// Largest metadata chunk the readers will take into memory (original: 32 MB).
pub(crate) const MAXIMUM_METADATA_CHUNK_SIZE: u64 = 32 * 1024 * 1024;

/// Dispatch to the reader of `format`.
pub(crate) fn read_image_metadata(
    source: &dyn MetadataSource,
    format: MetadataFormat,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    // One reader per image container; other formats have their own modules
    match format {
        MetadataFormat::Jpeg => read_jpeg(source, metadata, signal),
        MetadataFormat::Png => read_png(source, metadata, signal),
        MetadataFormat::Gif => read_gif(source, metadata, signal),
        MetadataFormat::Bmp => {
            read_bmp(source, metadata);
            Ok(())
        }
        MetadataFormat::Tiff => {
            read_tiff_file(source, metadata);
            Ok(())
        }
        MetadataFormat::WebP => read_webp(source, metadata, signal),
        MetadataFormat::Icon => {
            read_icon(source, metadata);
            Ok(())
        }
        MetadataFormat::Unknown
        | MetadataFormat::IsoBaseMedia
        | MetadataFormat::Matroska
        | MetadataFormat::Avi
        | MetadataFormat::Asf => Ok(()),
    }
}

// ── JPEG ─────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Start-of-frame markers.
fn is_start_of_frame(m: u8) -> bool {
    matches!(
        m,
        0xc0 | 0xc1 | 0xc2 | 0xc3 | 0xc5 | 0xc6 | 0xc7 | 0xc9 | 0xca | 0xcb | 0xcd | 0xce | 0xcf
    )
}

/// Name of a JPEG encoding process.
fn jpeg_encoding(marker: u8) -> String {
    match marker {
        0xc0 => "Baseline DCT, Huffman coding".to_owned(),
        0xc1 => "Extended sequential DCT, Huffman coding".to_owned(),
        0xc2 => "Progressive DCT, Huffman coding".to_owned(),
        0xc3 => "Lossless, Huffman coding".to_owned(),
        0xc5 => "Differential sequential DCT, Huffman coding".to_owned(),
        0xc6 => "Differential progressive DCT, Huffman coding".to_owned(),
        0xc7 => "Differential lossless, Huffman coding".to_owned(),
        0xc9 => "Extended sequential DCT, arithmetic coding".to_owned(),
        0xca => "Progressive DCT, arithmetic coding".to_owned(),
        0xcb => "Lossless, arithmetic coding".to_owned(),
        other => format!("SOF marker 0x{other:02X}"),
    }
}

/// Next marker byte: skip to an 0xFF, skip fill 0xFFs, and reject marker 0 (a stuffed byte).
fn read_jpeg_marker(c: &mut Cursor<'_>) -> Option<u8> {
    // Skip to the next 0xFF
    loop {
        // An 0xFF starts a marker
        if c.read_byte()? == 0xff {
            break;
        }
    }
    // Skip fill bytes: the marker is the first non-0xFF byte
    let marker = loop {
        let value = c.read_byte()?;
        // The first non-fill byte is the marker code
        if value != 0xff {
            break value;
        }
    };
    // A zero code is a stuffed byte, not a marker
    if marker == 0 { None } else { Some(marker) }
}

/// The JPEG segment walker.
fn read_jpeg(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    // 1. SOI marker
    if c.read_byte() != Some(0xff) || c.read_byte() != Some(0xd8) {
        return Ok(());
    }
    let mut icc_chunks: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut icc_chunk_count = 0u8;
    // 2. Segments until EOI/SOS or no more markers: each has a marker and a 2-byte length (which includes itself)
    while let Some(marker) = read_jpeg_marker(&mut c) {
        check_signal(signal)?;
        // EOI or SOS: the metadata segments are behind us
        if marker == 0xd9 || marker == 0xda {
            break;
        }
        // Markers without a length: TEM and RST0..7
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        // Truncated segment header
        let Some(length_bytes) = c.try_read_exactly(2) else {
            break;
        };
        let length_with_header = u16be(&length_bytes, 0);
        // A length outside the file is corrupt
        if length_with_header < 2 {
            break;
        }
        let length = length_with_header - 2;
        // Oversized or truncated segments end the scan
        if length > MAXIMUM_METADATA_CHUNK_SIZE || length > c.length().saturating_sub(c.position) {
            break;
        }
        // Truncated segment
        let Some(span) = c.try_read_exactly(length).as_deref().map(<[u8]>::to_vec) else {
            break;
        };
        // 3. Per-marker interpretation
        if is_start_of_frame(marker) && span.len() >= 6 {
            metadata.add("JPEG", "Encoding Process", jpeg_encoding(marker));
            metadata.add("JPEG", "Bits Per Sample", byte(&span, 0));
            metadata.add_size("JPEG", u16be(&span, 3), u16be(&span, 1));
            metadata.add("JPEG", "Color Components", byte(&span, 5));
        } else if marker == 0xe0 && span.starts_with(b"JFIF\0") && span.len() >= 14 {
            metadata.add(
                "JFIF",
                "JFIF Version",
                format!("{}.{:02}", byte(&span, 5), byte(&span, 6)),
            );
            // JFIF density unit code
            let unit = match byte(&span, 7) {
                1 => "inches",
                2 => "centimeters",
                _ => "none",
            };
            metadata.add("JFIF", "Resolution Unit", unit);
            metadata.add("JFIF", "X Resolution", u16be(&span, 8));
            metadata.add("JFIF", "Y Resolution", u16be(&span, 10));
            metadata.add(
                "JFIF",
                "Thumbnail Size",
                format!("{} x {}", byte(&span, 12), byte(&span, 13)),
            );
        } else if marker == 0xe1 && span.starts_with(b"Exif\0\0") {
            read_tiff(tail(&span, 6), metadata, "EXIF");
        } else if marker == 0xe1 && span.starts_with(b"http://ns.adobe.com/xap/1.0/\0") {
            read_xmp(tail(&span, 29), metadata);
        } else if marker == 0xe2 && span.starts_with(b"ICC_PROFILE\0") && span.len() >= 14 {
            // ICC profiles are split over several APP2 segments (sequence 1..count) and joined at the end
            let sequence = byte(&span, 12);
            icc_chunk_count = icc_chunk_count.max(byte(&span, 13));
            // Keep the first copy of each sequence number
            if sequence > 0 {
                icc_chunks
                    .entry(sequence)
                    .or_insert_with(|| tail(&span, 14).to_vec());
            }
        } else if marker == 0xed && span.starts_with(b"Photoshop 3.0\0") {
            read_photoshop_resources(tail(&span, 14), metadata);
        } else if marker == 0xee && span.starts_with(b"Adobe") && span.len() >= 12 {
            metadata.add("Adobe", "DCT Encode Version", u16be(&span, 5));
            // Adobe colour transform code
            let transform = match byte(&span, 11) {
                0 => MetadataInput::Text("Unknown (RGB or CMYK)".to_owned()),
                1 => MetadataInput::Text("YCbCr".to_owned()),
                2 => MetadataInput::Text("YCCK".to_owned()),
                other => MetadataInput::Int(i128::from(other)),
            };
            metadata.add("Adobe", "Color Transform", transform);
        } else if marker == 0xfe {
            metadata.add("JPEG", "Comment", decode_text(&span));
        }
    }
    // 4. A complete multi-segment ICC profile is parsed once, in sequence order
    if icc_chunk_count > 0 && icc_chunks.len() == usize::from(icc_chunk_count) {
        // BTreeMap iterates in sequence order
        let profile: Vec<u8> = icc_chunks
            .values()
            .flat_map(|part| part.iter().copied())
            .collect();
        read_icc(&profile, metadata);
    }
    Ok(())
}

// ── PNG ──────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// PNG chunk types that are read into memory.
const PNG_READ_CHUNKS: [&str; 15] = [
    "IHDR", "pHYs", "gAMA", "sRGB", "cHRM", "cICP", "mDCV", "cLLI", "tIME", "tEXt", "zTXt", "iTXt", "eXIf",
    "iCCP", "acTL",
];

/// `0.#####` of a hundred-thousandths fixed point value (PNG chromaticity).
fn png_point(d: &[u8], o: usize) -> String {
    format!(
        "{}, {}",
        format_custom(to_f64(u32be(d, o)) / 100_000.0, 0, 5, 1),
        format_custom(to_f64(u32be(d, o + 4)) / 100_000.0, 0, 5, 1)
    )
}

/// The PNG chunk walker.
fn read_png(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    // Skip the 8-byte signature; each chunk is length(4) type(4) data crc(4)
    c.position = 8;
    // Chunks until the end (a chunk needs at least 12 bytes: length, type, CRC)
    while c.position.saturating_add(12) <= c.length() {
        check_signal(signal)?;
        // Truncated file
        let Some(header) = c.try_read_exactly(8) else {
            break;
        };
        let chunk_length = u32be(&header, 0);
        let chunk_type = ascii_string(sub(&header, 4, 4));
        // A length beyond the file is corrupt
        if chunk_length > 0x7fff_ffff
            || chunk_length > c.length().saturating_sub(c.position).saturating_sub(4)
        {
            break;
        }
        // Only the chunks listed above are read into memory; the rest (pixel data) are skipped
        let should_read =
            chunk_length <= MAXIMUM_METADATA_CHUNK_SIZE && PNG_READ_CHUNKS.contains(&chunk_type.as_str());
        let mut data: Vec<u8> = Vec::new();
        // Read the chunk body only for the chunks we interpret
        if should_read {
            // Truncated chunk
            let Some(read) = c.try_read_exactly(chunk_length) else {
                break;
            };
            data = read;
        } else {
            c.position = c.position.saturating_add(chunk_length);
        }
        // CRC
        c.position = c.position.saturating_add(4);
        read_png_chunk(&chunk_type, &data, metadata);
        // IEND is the last chunk
        if chunk_type == "IEND" {
            break;
        }
    }
    Ok(())
}

/// Name of a PNG colour type.
fn png_color_type(n: u8) -> String {
    match n {
        0 => "Grayscale".to_owned(),
        2 => "Truecolor".to_owned(),
        3 => "Indexed color".to_owned(),
        4 => "Grayscale with alpha".to_owned(),
        6 => "Truecolor with alpha".to_owned(),
        other => format!("Unknown ({other})"),
    }
}

/// One case per PNG metadata chunk type.
fn read_png_chunk(chunk_type: &str, data: &[u8], metadata: &mut MetadataCollector) {
    // Dispatch on the chunk type; sizes are checked in the guards
    match chunk_type {
        "IHDR" if data.len() == 13 => {
            // Size, depth, colour type and interlace method
            metadata.add_size("PNG", i32be(data, 0), i32be(data, 4));
            metadata.add("PNG", "Bit Depth", byte(data, 8));
            metadata.add("PNG", "Color Type", png_color_type(byte(data, 9)));
            metadata.add(
                "PNG",
                "Interlace",
                // Method 1 is Adam7
                if byte(data, 12) == 1 { "Adam7" } else { "None" },
            );
        }
        "pHYs" if data.len() == 9 => {
            // Pixels per unit on both axes
            let x = u32be(data, 0);
            let y = u32be(data, 4);
            metadata.add("PNG", "Pixels Per Unit X", x);
            metadata.add("PNG", "Pixels Per Unit Y", y);
            metadata.add(
                "PNG",
                "Pixel Units",
                // Unit 1 is the meter
                if byte(data, 8) == 1 { "meters" } else { "unknown" },
            );
            // Pixels per meter → dots per inch (0.0254 m per inch)
            if byte(data, 8) == 1 {
                metadata.add(
                    "PNG",
                    "Resolution",
                    format!(
                        "{} x {} DPI",
                        format_custom(to_f64(x) * 0.0254, 0, 2, 1),
                        format_custom(to_f64(y) * 0.0254, 0, 2, 1)
                    ),
                );
            }
        }
        "gAMA" if data.len() == 4 => metadata.add("PNG", "Gamma", to_f64(u32be(data, 0)) / 100_000.0),
        "sRGB" if data.len() == 1 => {
            // Rendering intent code
            let intent = match byte(data, 0) {
                0 => "Perceptual".to_owned(),
                1 => "Relative colorimetric".to_owned(),
                2 => "Saturation".to_owned(),
                3 => "Absolute colorimetric".to_owned(),
                other => other.to_string(),
            };
            metadata.add("PNG", "Rendering Intent", intent);
        }
        "cHRM" if data.len() == 32 => {
            metadata.add("PNG", "White Point", png_point(data, 0));
            metadata.add("PNG", "Red Primary", png_point(data, 8));
            metadata.add("PNG", "Green Primary", png_point(data, 16));
            metadata.add("PNG", "Blue Primary", png_point(data, 24));
        }
        "cICP" if data.len() == 4 => {
            metadata.add("PNG", "Color Primaries", byte(data, 0));
            metadata.add("PNG", "Transfer Characteristics", byte(data, 1));
            metadata.add("PNG", "Matrix Coefficients", byte(data, 2));
            metadata.add("PNG", "Video Full Range Flag", byte(data, 3));
        }
        "tIME" if data.len() == 7 => {
            let field = |i: usize| i64::from(byte(data, i));
            let time = utc_date(
                i64::try_from(u16be(data, 0)).unwrap_or(0),
                field(2),
                field(3),
                field(4),
                field(5),
                field(6),
            );
            // Impossible dates are skipped
            if let Some(time) = time {
                metadata.add("PNG", "Modification Time", time);
            }
        }
        "tEXt" => read_png_text(data, metadata, false),
        "zTXt" => read_png_text(data, metadata, true),
        "iTXt" => read_png_international_text(data, metadata),
        "eXIf" => read_tiff(data, metadata, "EXIF"),
        "iCCP" => read_png_icc(data, metadata),
        "acTL" if data.len() == 8 => {
            metadata.add("PNG", "Animation Frames", u32be(data, 0));
            let plays = u32be(data, 4);
            metadata.add(
                "PNG",
                "Animation Plays",
                // Zero plays means forever
                if plays == 0 {
                    MetadataInput::Text("Infinite".to_owned())
                } else {
                    plays.into()
                },
            );
        }
        _ => {}
    }
}

/// zlib-inflate with the 32 MB cap; `None` on bad data or when the cap is hit. Like `fflate` (`$TS`) the Adler-32 trailer is not checked.
pub(crate) fn try_decompress(compressed: &[u8]) -> Option<Vec<u8>> {
    // The two header bytes: method 8, window <= 32 KiB, a multiple of 31, no preset dictionary
    let (&cmf, &flg) = (compressed.first()?, compressed.get(1)?);
    // Anything else is not zlib data
    if cmf & 15 != 8 || cmf >> 4 > 7 || (u32::from(cmf) * 256 + u32::from(flg)) % 31 != 0 || flg & 32 != 0 {
        return None;
    }
    // The limit stops a decompression bomb before it allocates the full output; the deflate body is inflated raw
    miniz_oxide::inflate::decompress_to_vec_with_limit(
        compressed.get(2..)?,
        to_usize(MAXIMUM_METADATA_CHUNK_SIZE),
    )
    .ok()
}

/// `tEXt` / `zTXt`: keyword NUL value (zTXt: compression method byte 0 then zlib data).
fn read_png_text(data: &[u8], metadata: &mut MetadataCollector, compressed: bool) {
    // No keyword
    let Some(separator) = index_of_byte(data, 0, 0).filter(|s| *s > 0) else {
        return;
    };
    let keyword = latin1_string(sub(data, 0, separator));
    let mut value = tail(data, separator + 1).to_vec();
    // zTXt: compression method byte 0, then zlib data
    if compressed {
        // Only method 0 (deflate) exists
        if value.len() < 2 || byte(&value, 0) != 0 {
            return;
        }
        // Bad zlib data or over the size cap
        let Some(inflated) = try_decompress(tail(&value, 1)) else {
            return;
        };
        value = inflated;
    }
    add_text_metadata(&keyword, &decode_text(&value), metadata);
}

/// `iTXt`: keyword, flags, language tag, translated keyword, text.
fn read_png_international_text(data: &[u8], metadata: &mut MetadataCollector) {
    // Keyword NUL, compressed flag, compression method, language NUL, translated keyword NUL, text
    let Some(keyword_end) = index_of_byte(data, 0, 0).filter(|s| *s > 0 && s + 5 <= data.len()) else {
        return;
    };
    let keyword = latin1_string(sub(data, 0, keyword_end));
    let compressed = byte(data, keyword_end + 1) == 1;
    // Compression method must be 0 (deflate)
    if byte(data, keyword_end + 2) != 0 {
        return;
    }
    let position = keyword_end + 3;
    // Language tag must end
    let Some(language_end) = index_of_byte(data, 0, position) else {
        return;
    };
    let language = ascii_string(sub(data, position, language_end - position));
    // Translated keyword must end
    let Some(translated_end) = index_of_byte(data, 0, language_end + 1) else {
        return;
    };
    let mut value = tail(data, translated_end + 1).to_vec();
    // Compressed text is zlib data
    if compressed {
        // Bad zlib data or over the size cap
        let Some(inflated) = try_decompress(&value) else {
            return;
        };
        value = inflated;
    }
    // A blank language tag leaves the keyword alone
    let tag = if language.trim().is_empty() {
        keyword
    } else {
        format!("{keyword} ({language})")
    };
    add_text_metadata(&tag, &utf8_string(&value), metadata);
}

/// The XMP packet travels in an iTXt chunk named "XML:com.adobe.xmp"; other keywords are plain text rows.
fn add_text_metadata(keyword: &str, value: &str, metadata: &mut MetadataCollector) {
    // XMP packets go to the XMP reader
    if keyword.eq_ignore_ascii_case("xml:com.adobe.xmp") {
        read_xmp(value.as_bytes(), metadata);
    } else {
        metadata.add("PNG Text", keyword, value);
    }
}

/// `iCCP`: profile name NUL, compression method 0, zlib data.
fn read_png_icc(data: &[u8], metadata: &mut MetadataCollector) {
    // Keyword, NUL, compression method 0 and zlib data
    let Some(separator) =
        index_of_byte(data, 0, 0).filter(|s| *s > 0 && s + 2 <= data.len() && byte(data, s + 1) == 0)
    else {
        // Malformed header: nothing to read
        return;
    };
    metadata.add(
        "ICC Profile",
        "Profile Name",
        latin1_string(sub(data, 0, separator)),
    );
    // A profile that inflates is parsed like any other
    if let Some(profile) = try_decompress(tail(data, separator + 2)) {
        read_icc(&profile, metadata);
    }
}

// ── Photoshop resources and IPTC ─────────────────────────────────────────────────────────────────────────────────────

/// Image resource blocks: "8BIM", id(2), Pascal name (padded to even), size(4), data (padded to even).
fn read_photoshop_resources(data: &[u8], metadata: &mut MetadataCollector) {
    let mut position = 0usize;
    // One block per iteration while the "8BIM" signature matches
    while position + 12 <= data.len() && starts_with_at(data, b"8BIM", position) {
        let id = u16be(data, position + 4);
        let mut name_field = 1 + usize::from(byte(data, position + 6));
        // Pascal name fields are padded to an even length
        if name_field & 1 != 0 {
            name_field += 1;
        }
        let size_position = position + 6 + name_field;
        // Truncated block
        if size_position + 4 > data.len() {
            break;
        }
        let size = u32be(data, size_position);
        let value_position = size_position + 4;
        // Size beyond the data is corrupt
        if size > 0x7fff_ffff || value_position.saturating_add(to_usize(size)) > data.len() {
            break;
        }
        let value = sub(data, value_position, to_usize(size));
        // 0x0404 is IPTC-NAA, 0x0424 an XMP packet
        if id == 0x0404 {
            read_iptc(value, metadata);
        } else if id == 0x0424 {
            read_xmp(value, metadata);
        }
        position = value_position + to_usize(size) + to_usize(size & 1);
    }
}

/// IPTC dataset names.
fn iptc_name(dataset: u8) -> Option<&'static str> {
    Some(match dataset {
        5 => "Object Name",
        7 => "Edit Status",
        10 => "Urgency",
        15 => "Category",
        20 => "Supplemental Category",
        25 => "Keywords",
        40 => "Special Instructions",
        55 => "Date Created",
        60 => "Time Created",
        65 => "Originating Program",
        70 => "Program Version",
        80 => "By-line",
        85 => "By-line Title",
        90 => "City",
        92 => "Sub-location",
        95 => "Province/State",
        100 => "Country Code",
        101 => "Country",
        103 => "Original Transmission Reference",
        105 => "Headline",
        110 => "Credit",
        115 => "Source",
        116 => "Copyright Notice",
        118 => "Contact",
        120 => "Caption/Abstract",
        122 => "Writer/Editor",
        _ => return None,
    })
}

/// Datasets start with 0x1C, record, dataset, length(2); only record 2 (application) is shown.
fn read_iptc(data: &[u8], metadata: &mut MetadataCollector) {
    let mut position = 0usize;
    // One dataset per iteration
    while position + 5 <= data.len() {
        // Datasets start with 0x1C; skip anything else
        if byte(data, position) != 0x1c {
            position += 1;
            continue;
        }
        let record = byte(data, position + 1);
        let dataset = byte(data, position + 2);
        let length = to_usize(u16be(data, position + 3));
        position += 5;
        // Truncated dataset
        if position + length > data.len() {
            break;
        }
        // Only application-record (2) datasets with a known name are shown
        if let (2, Some(name)) = (record, iptc_name(dataset)) {
            metadata.add("IPTC", name, decode_text(sub(data, position, length)));
        }
        position += length;
    }
}

// ── GIF ──────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Sub-blocks: a size byte and that many bytes, ending with size 0.
fn read_gif_sub_blocks(c: &mut Cursor<'_>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // One sub-block per iteration
    loop {
        // Size 0 (or EOF) ends the sub-blocks
        let size = u64::from(c.read_byte().unwrap_or(0));
        // The terminator ends the collection
        if size == 0 {
            break;
        }
        // Too much data: skip the rest of the blocks
        if (out.len() as u64).saturating_add(size) > MAXIMUM_METADATA_CHUNK_SIZE {
            c.position = c.position.saturating_add(size);
            skip_gif_sub_blocks(c);
            break;
        }
        // Truncated block
        let Some(buffer) = c.try_read_exactly(size) else {
            break;
        };
        out.extend_from_slice(&buffer);
    }
    out
}

/// Skip sub-blocks up to the terminator.
fn skip_gif_sub_blocks(c: &mut Cursor<'_>) {
    // One sub-block per iteration; the cursor moves every time, so the loop ends at the end of the source
    loop {
        // Size 0 (or EOF) ends the sub-blocks
        let size = u64::from(c.read_byte().unwrap_or(0));
        // Terminator reached
        if size == 0 {
            // Nothing more to skip
            return;
        }
        c.position = c.position.saturating_add(size);
    }
}

/// A fixed-size block whose size byte comes first; missing data reads as empty.
fn read_gif_sized_block(c: &mut Cursor<'_>) -> Vec<u8> {
    let size = u64::from(c.read_byte().unwrap_or(0));
    // A zero size has no body
    if size > 0 {
        c.try_read_exactly(size).unwrap_or_default()
    } else {
        Vec::new()
    }
}

/// The GIF block walker.
fn read_gif(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    // 1. Header (6) + logical screen descriptor (7); truncated file
    let Some(header) = c.try_read_exactly(13) else {
        return Ok(());
    };
    metadata.add("GIF", "Version", ascii_string(sub(&header, 3, 3)));
    metadata.add_size("GIF", u16le(&header, 6), u16le(&header, 8));
    let packed = byte(&header, 10);
    metadata.add("GIF", "Color Resolution", ((packed >> 4) & 7) + 1);
    metadata.add("GIF", "Background Color Index", byte(&header, 11));
    // A global color table follows: 3 bytes per entry, size from the low three bits
    if packed & 0x80 != 0 {
        let table_size = 3u64 << ((packed & 7) + 1);
        c.position = c.position.saturating_add(table_size);
        metadata.add("GIF", "Global Color Table", format!("{} colors", table_size / 3));
    }
    let mut frame_count = 0u64;
    let mut duration = 0f64;
    // 2. Blocks: image descriptors (0x2C) count frames, extensions (0x21) carry delays, loop counts, comments, XMP
    while c.position < c.length() {
        check_signal(signal)?;
        // Trailer (0x3B) or EOF ends the stream
        let introducer = c.read_byte();
        // End of stream
        if introducer.is_none() || introducer == Some(0x3b) {
            break;
        }
        // Image descriptor: a frame
        if introducer == Some(0x2c) {
            // Image descriptor: counts a frame; truncated descriptor ends the walk
            let Some(descriptor) = c.try_read_exactly(9) else {
                break;
            };
            frame_count += 1;
            // A local color table follows when the flag is set
            let flags = byte(&descriptor, 8);
            // Bit 7 flags a local colour table
            if flags & 0x80 != 0 {
                c.position = c.position.saturating_add(3u64 << ((flags & 7) + 1));
            }
            // LZW minimum code size
            if c.read_byte().is_none() {
                break;
            }
            skip_gif_sub_blocks(&mut c);
        } else if introducer == Some(0x21) {
            let label = c.read_byte();
            // Graphic control extension
            if label == Some(0xf9) {
                // Graphic control extension: delay in 1/100 s at bytes 1..2
                let block = read_gif_sized_block(&mut c);
                c.read_byte();
                // The delay is in the block's bytes 1..2
                if block.len() >= 3 {
                    duration += to_f64(u16le(&block, 1)) / 100.0;
                }
            } else if label == Some(0xff) {
                let application = read_gif_sized_block(&mut c);
                let content = read_gif_sub_blocks(&mut c);
                let identifier = ascii_string(&application);
                // NETSCAPE2.0 holds the loop count (sub-block id 1)
                if identifier.starts_with("NETSCAPE2.0") && content.len() >= 3 && byte(&content, 0) == 1 {
                    let loops = u16le(&content, 1);
                    // Zero loops means forever
                    let shown = if loops == 0 {
                        MetadataInput::Text("Infinite".to_owned())
                    } else {
                        loops.into()
                    };
                    metadata.add("GIF", "Animation Loop Count", shown);
                } else if identifier.starts_with("XMP DataXMP") {
                    read_xmp(&content, metadata);
                } else {
                    metadata.add("GIF", "Application Extension", identifier);
                }
            } else if label == Some(0xfe) {
                metadata.add("GIF", "Comment", decode_text(&read_gif_sub_blocks(&mut c)));
            } else {
                skip_gif_sub_blocks(&mut c);
            }
        } else {
            break;
        }
    }
    metadata.add("GIF", "Frame Count", frame_count);
    // Total duration of all frames
    if duration > 0.0 {
        metadata.add("GIF", "Duration", format_duration(duration));
    }
    Ok(())
}

// ── BMP and ICO ──────────────────────────────────────────────────────────────────────────────────────────────────────

/// BMP: the file header and the DIB header.
fn read_bmp(source: &dyn MetadataSource, metadata: &mut MetadataCollector) {
    // Truncated file
    let Some(header) = Cursor::new(source).try_read_exactly(54) else {
        return;
    };
    let dib_size = u32le(&header, 14);
    // The header size names the DIB variant
    let name = match dib_size {
        12 => "BITMAPCOREHEADER".to_owned(),
        40 => "BITMAPINFOHEADER".to_owned(),
        108 => "BITMAPV4HEADER".to_owned(),
        124 => "BITMAPV5HEADER".to_owned(),
        other => format!("{other} bytes"),
    };
    metadata.add("BMP", "DIB Header", name);
    // BITMAPINFOHEADER and later share this layout
    if dib_size >= 40 {
        metadata.add_size("BMP", i32le(&header, 18), i32le(&header, 22).abs());
        metadata.add("BMP", "Bits Per Pixel", u16le(&header, 28));
        let compression = u32le(&header, 30);
        // Compression code to label
        let label = match compression {
            0 => "Uncompressed".to_owned(),
            1 => "RLE 8-bit".to_owned(),
            2 => "RLE 4-bit".to_owned(),
            3 => "Bit fields".to_owned(),
            4 => "JPEG".to_owned(),
            5 => "PNG".to_owned(),
            6 => "Alpha bit fields".to_owned(),
            other => format!("Unknown ({other})"),
        };
        metadata.add("BMP", "Compression", label);
        metadata.add("BMP", "Image Data Offset", u32le(&header, 10));
    }
}

/// ICO / CUR: the directory.
fn read_icon(source: &dyn MetadataSource, metadata: &mut MetadataCollector) {
    let mut c = Cursor::new(source);
    // Truncated file
    let Some(header) = c.try_read_exactly(6) else {
        return;
    };
    let count = u16le(&header, 4);
    metadata.add(
        "ICO",
        "Resource Type",
        // Type 2 is a cursor
        if u16le(&header, 2) == 2 { "Cursor" } else { "Icon" },
    );
    metadata.add("ICO", "Image Count", count);
    // 16-byte directory entries; at most 256 are listed
    for index in 0..count.min(256) {
        // Truncated directory
        let Some(entry) = c.try_read_exactly(16) else {
            break;
        };
        // A stored 0 means 256
        let width = if byte(&entry, 0) == 0 {
            256
        } else {
            u32::from(byte(&entry, 0))
        };
        // A stored 0 means 256
        let height = if byte(&entry, 1) == 0 {
            256
        } else {
            u32::from(byte(&entry, 1))
        };
        metadata.add(
            "ICO",
            &format!("Image {}", index + 1),
            format!(
                "{width} x {height}, {} colors, {} bpp, {} bytes",
                byte(&entry, 2),
                u16le(&entry, 6),
                u32le(&entry, 8)
            ),
        );
    }
}
