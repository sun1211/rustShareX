//! RIFF containers: WebP and AVI.
//!
//! Original: `RiffMetadataReader.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/riff.ts`.

use crate::bytes::{ascii_string, byte, decode_text, i32le, sub, tail, to_f64, u16le, u32le};
use crate::collector::{MetadataCollector, MetadataInput};
use crate::error::MetadataError;
use crate::icc::read_icc;
use crate::number_format::{format_custom, format_duration};
use crate::source::{Cursor, MetadataSource, Signal, check_signal};
use crate::tiff::read_tiff;
use crate::xmp::read_xmp;

/// Largest chunk the readers take into memory.
const MAXIMUM_CHUNK_READ_SIZE: u64 = 32 * 1024 * 1024;
/// Nesting cap for AVI LIST chunks (real files nest 3 deep).
const MAX_LIST_DEPTH: usize = 16;

/// RIFF four-character code: plain ASCII, no trimming.
fn riff_cc(d: &[u8], o: usize) -> String {
    ascii_string(sub(d, o, 4))
}

/// Little-endian 24-bit value.
fn u24le(d: &[u8], o: usize) -> u64 {
    u64::from(byte(d, o)) | (u64::from(byte(d, o + 1)) << 8) | (u64::from(byte(d, o + 2)) << 16)
}

/// `Infinite` for zero, otherwise the number.
fn loop_count(loops: u64) -> MetadataInput {
    // Zero loops means forever
    if loops == 0 {
        MetadataInput::Text("Infinite".to_owned())
    } else {
        MetadataInput::Int(i128::from(loops))
    }
}

/// The WebP chunk reader.
pub(crate) fn read_webp(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    // Skip "RIFF" size "WEBP"; chunks are fourcc, size (LE), data, padded to even
    c.position = 12;
    let mut frame_count = 0u64;
    // Chunks until the end of the file
    while c.position.saturating_add(8) <= c.length() {
        check_signal(signal)?;
        // Truncated file
        let Some(header) = c.try_read_exactly(8) else {
            break;
        };
        let kind = riff_cc(&header, 0);
        let size = u32le(&header, 4);
        let next = c.position.saturating_add(size).saturating_add(size & 1);
        // A chunk reaching past the end is corrupt
        if next > c.length() {
            break;
        }
        // Oversized chunks are skipped without reading
        let data = if size <= MAXIMUM_CHUNK_READ_SIZE {
            c.try_read_exactly(size).unwrap_or_default()
        } else {
            Vec::new()
        };
        // One case per chunk we interpret
        match kind.as_str() {
            "VP8X" if data.len() >= 10 => {
                // Extended header: canvas size minus one in 24 bits, feature flags in the first byte
                metadata.add_size("WebP", 1 + u24le(&data, 4), 1 + u24le(&data, 7));
                let flags = byte(&data, 0);
                // Feature bits of the VP8X header
                let features: Vec<&str> = [
                    (0x20, "ICC profile"),
                    (0x10, "Alpha"),
                    (0x08, "EXIF"),
                    (0x04, "XMP"),
                    (0x02, "Animation"),
                ]
                .iter()
                .filter(|(bit, _)| flags & bit != 0)
                .map(|(_, name)| *name)
                .collect();
                metadata.add("WebP", "Features", features.join(", "));
            }
            // Lossy key frame: start code 9D 01 2A, then 14-bit width and height
            "VP8 "
                if data.len() >= 10
                    && byte(&data, 3) == 0x9d
                    && byte(&data, 4) == 0x01
                    && byte(&data, 5) == 0x2a =>
            {
                metadata.add_size("WebP", u16le(&data, 6) & 0x3fff, u16le(&data, 8) & 0x3fff);
                metadata.add("WebP", "Compression", "Lossy VP8");
            }
            // Lossless: signature 0x2F, then 14-bit width-1 and height-1 packed in 28 bits
            "VP8L" if data.len() >= 5 && byte(&data, 0) == 0x2f => {
                let width = 1 + u64::from(byte(&data, 1)) + ((u64::from(byte(&data, 2)) & 0x3f) << 8);
                let height = 1
                    + ((u64::from(byte(&data, 2)) >> 6)
                        | (u64::from(byte(&data, 3)) << 2)
                        | ((u64::from(byte(&data, 4)) & 0x0f) << 10));
                metadata.add_size("WebP", width, height);
                metadata.add("WebP", "Compression", "Lossless VP8L");
            }
            "ANIM" if data.len() >= 6 => {
                metadata.add("WebP", "Animation Loop Count", loop_count(u16le(&data, 4)))
            }
            "ANMF" => frame_count += 1,
            // EXIF may or may not carry the JPEG-style "Exif\0\0" prefix
            "EXIF" => {
                // The prefix is optional
                let body = if data.starts_with(b"Exif\0\0") {
                    tail(&data, 6)
                } else {
                    data.as_slice()
                };
                read_tiff(body, metadata, "EXIF");
            }
            "XMP " => read_xmp(&data, metadata),
            "ICCP" => read_icc(&data, metadata),
            _ => {}
        }
        c.position = next;
    }
    // Animated files report their frame count
    if frame_count > 0 {
        metadata.add("WebP", "Animation Frames", frame_count);
    }
    Ok(())
}

/// One AVI stream (a `strl` list).
struct AviStream {
    /// 1-based track number.
    index: u64,
    /// Stream type fourcc (`vids`, `auds`, …).
    kind: String,
    /// Output group.
    group: String,
}

/// The AVI chunk reader.
pub(crate) fn read_avi(
    source: &dyn MetadataSource,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    let mut c = Cursor::new(source);
    let mut streams = 0u64;
    read_avi_chunks(&mut c, 12, source.size(), metadata, signal, &mut streams, None, 0)
}

/// Walk the chunks in `start..end`.
#[allow(clippy::too_many_arguments)]
fn read_avi_chunks(
    c: &mut Cursor<'_>,
    start: u64,
    end: u64,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
    streams: &mut u64,
    mut stream: Option<&mut AviStream>,
    depth: usize,
) -> Result<(), MetadataError> {
    c.position = start;
    // Chunks until the end of this list
    while c.position.saturating_add(8) <= end {
        check_signal(signal)?;
        // Truncated file
        let Some(header) = c.try_read_exactly(8) else {
            return Ok(());
        };
        let kind = riff_cc(&header, 0);
        let size = u32le(&header, 4);
        let content_start = c.position;
        let chunk_end = content_start.saturating_add(size);
        let next = chunk_end.saturating_add(size & 1);
        // A chunk that runs past its parent (or the file) ends the walk
        if chunk_end > end || chunk_end > c.length() {
            return Ok(());
        }
        // LIST chunks nest other chunks; everything else is a leaf
        if kind == "LIST" && size >= 4 {
            let list_type = riff_cc(&c.try_read_exactly(4).unwrap_or_else(|| vec![0; 4]), 0);
            // Pathological nesting is not followed
            if depth < MAX_LIST_DEPTH {
                // Each list type has its own handling
                match list_type.as_str() {
                    // One stream list: its strh/strf chunks belong to a new numbered track
                    "strl" => {
                        *streams += 1;
                        let mut context = AviStream {
                            index: *streams,
                            kind: String::new(),
                            group: format!("Track {}", *streams),
                        };
                        read_avi_chunks(
                            c,
                            content_start + 4,
                            chunk_end,
                            metadata,
                            signal,
                            streams,
                            Some(&mut context),
                            depth + 1,
                        )?;
                    }
                    "INFO" => read_avi_info(c, content_start + 4, chunk_end, metadata, signal)?,
                    "hdrl" | "odml" => {
                        read_avi_chunks(
                            c,
                            content_start + 4,
                            chunk_end,
                            metadata,
                            signal,
                            streams,
                            stream.as_deref_mut(),
                            depth + 1,
                        )?;
                    }
                    _ => {}
                }
            }
        } else if size <= MAXIMUM_CHUNK_READ_SIZE {
            let data = c.try_read_exactly(size).unwrap_or_default();
            // Dispatch by chunk type; stream chunks need the open stream
            match (kind.as_str(), stream.as_deref_mut()) {
                ("avih", _) => read_avi_header(&data, metadata),
                ("strh", Some(s)) => read_avi_stream_header(&data, s, metadata),
                ("strf", Some(s)) => read_avi_stream_format(&data, s, metadata),
                _ => {}
            }
        }
        c.position = next;
    }
    Ok(())
}

/// Main AVI header (`avih`): timing, size, stream count.
fn read_avi_header(data: &[u8], metadata: &mut MetadataCollector) {
    // A short header is ignored
    if data.len() < 40 {
        return;
    }
    let micros = u32le(data, 0);
    let max_bytes = u32le(data, 4);
    let total_frames = u32le(data, 16);
    // Frame timing needs a non-zero frame period
    let period = if micros > 0 { Some(to_f64(micros)) } else { None };
    metadata.add_opt(
        "AVI",
        "Frame Rate",
        period.map(|p| format!("{} fps", format_custom(1_000_000.0 / p, 0, 3, 1)).into()),
    );
    metadata.add("AVI", "Frame Count", total_frames);
    metadata.add_opt(
        "AVI",
        "Duration",
        period.map(|p| format_duration(to_f64(total_frames) * p / 1_000_000.0).into()),
    );
    metadata.add_opt(
        "AVI",
        "Maximum Data Rate",
        (max_bytes > 0).then(|| {
            format!(
                "{} Mbps",
                format_custom(to_f64(max_bytes) * 8.0 / 1_000_000.0, 0, 3, 1)
            )
            .into()
        }),
    );
    metadata.add("AVI", "Stream Count", u32le(data, 24));
    metadata.add_size("AVI", i32le(data, 32), i32le(data, 36));
}

/// Stream header (`strh`): type, codec, scale/rate, length.
fn read_avi_stream_header(data: &[u8], stream: &mut AviStream, metadata: &mut MetadataCollector) {
    // A short header is ignored
    if data.len() < 48 {
        return;
    }
    stream.kind = riff_cc(data, 0);
    // The stream kind picks the group label
    let (label, long) = match stream.kind.as_str() {
        "vids" => ("Video Track", "Video"),
        "auds" => ("Audio Track", "Audio"),
        "txts" => ("Text Track", "Text"),
        other => ("Track", other),
    };
    stream.group = format!("{label} {}", stream.index);
    let group = stream.group.clone();
    metadata.add(&group, "Stream Type", long);
    metadata.add(&group, "Codec", riff_cc(data, 4));
    let scale = u32le(data, 20);
    let rate = u32le(data, 24);
    let length = u32le(data, 32);
    // Frame rate = rate / scale
    if scale > 0 && rate > 0 {
        let name = if stream.kind == "vids" {
            "Frame Rate"
        } else {
            "Rate"
        };
        metadata.add(&group, name, format_custom(to_f64(rate) / to_f64(scale), 0, 3, 1));
        metadata.add(
            &group,
            "Duration",
            format_duration(to_f64(length) * to_f64(scale) / to_f64(rate)),
        );
    }
    metadata.add(&group, "Length", length);
    let sample_size = u32le(data, 44);
    // Only fixed-size samples report a size
    if sample_size > 0 {
        metadata.add(&group, "Sample Size", format!("{sample_size} bytes"));
    }
}

/// Wave format names.
fn wave_format(tag: u64) -> String {
    match tag {
        1 => "PCM".to_owned(),
        2 => "Microsoft ADPCM".to_owned(),
        3 => "IEEE float".to_owned(),
        6 => "A-law".to_owned(),
        7 => "mu-law".to_owned(),
        0x50 => "MPEG".to_owned(),
        0x55 => "MP3".to_owned(),
        0xff => "AAC".to_owned(),
        0x161 => "Windows Media Audio".to_owned(),
        0x2000 => "AC-3".to_owned(),
        other => format!("0x{other:04X}"),
    }
}

/// Stream format (`strf`): a BITMAPINFOHEADER for video, a WAVEFORMAT for audio.
fn read_avi_stream_format(data: &[u8], stream: &AviStream, metadata: &mut MetadataCollector) {
    let group = stream.group.as_str();
    // Video and audio streams have different layouts
    if stream.kind == "vids" && data.len() >= 20 {
        // BITMAPINFOHEADER: width, height (negative = top-down), bit count, compression fourcc
        metadata.add_size(group, i32le(data, 4), i32le(data, 8).abs());
        metadata.add(group, "Bits Per Pixel", u16le(data, 14));
        metadata.add(group, "Compression", riff_cc(data, 16));
    } else if stream.kind == "auds" && data.len() >= 16 {
        // WAVEFORMAT: tag, channels, sample rate, byte rate, block align, bits
        metadata.add(group, "Audio Format", wave_format(u16le(data, 0)));
        metadata.add(group, "Channels", u16le(data, 2));
        metadata.add(group, "Sample Rate", format!("{} Hz", u32le(data, 4)));
        metadata.add(
            group,
            "Average Bitrate",
            format!(
                "{} kbps",
                format_custom(to_f64(u32le(data, 8)) * 8.0 / 1000.0, 0, 3, 1)
            ),
        );
        metadata.add(group, "Bits Per Sample", u16le(data, 14));
    }
}

/// Display names of the INFO chunks.
fn info_name(kind: &str) -> &str {
    match kind {
        "INAM" => "Title",
        "IART" => "Artist",
        "ICMT" => "Comment",
        "ICOP" => "Copyright",
        "ICRD" => "Creation Date",
        "ISFT" => "Software",
        "IGNR" => "Genre",
        "IKEY" => "Keywords",
        "ISBJ" => "Subject",
        "ISRC" => "Source",
        "ITCH" => "Technician",
        "IDIT" => "Date/Time Original",
        other => other,
    }
}

/// The `INFO` list: short text chunks.
fn read_avi_info(
    c: &mut Cursor<'_>,
    start: u64,
    end: u64,
    metadata: &mut MetadataCollector,
    signal: Signal<'_>,
) -> Result<(), MetadataError> {
    c.position = start;
    // Chunks until the end of the list
    while c.position.saturating_add(8) <= end {
        check_signal(signal)?;
        // Truncated file
        let Some(header) = c.try_read_exactly(8) else {
            return Ok(());
        };
        let kind = riff_cc(&header, 0);
        let size = u32le(&header, 4);
        let next = c.position.saturating_add(size).saturating_add(size & 1);
        // A chunk reaching past the list is corrupt
        if next > end {
            return Ok(());
        }
        // Only short text chunks are read
        if size <= 1024 * 1024 {
            let value = c.try_read_exactly(size).unwrap_or_default();
            metadata.add("AVI Info", info_name(&kind), decode_text(&value));
        }
        c.position = next;
    }
    Ok(())
}
