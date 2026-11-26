//! Metadata stripping. Pure planners: image formats are rewritten into new bytes, media containers are patched in
//! place (metadata boxes become JUNK/free/Void/Padding). The adapter that owns the file applies the result; nothing
//! here touches the disk.
//!
//! Original: `MetadataStripper.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/strip.ts`.

use crate::asf::{
    CONTENT_DESCRIPTION, EXTENDED_CONTENT_DESCRIPTION, HEADER_EXTENSION, HEADER_OBJECT, METADATA_LIBRARY,
    METADATA_OBJECT, PADDING_OBJECT,
};
use crate::bytes::{
    ascii_string, byte, latin1_string, sub, tail, to_u64, to_usize, u16be, u32be, u32le, u64be, u64le,
};
use crate::error::StripError;
use crate::format::{MetadataFormat, detect_metadata_format};
use crate::matroska::{ID_EBML, ID_INFO, ID_SEGMENT, ID_TAGS, ID_TRACKS, StreamElement, read_file_element};
use crate::source::{Cursor, MetadataSource, Signal, check_signal};

/// Nesting cap for AVI lists (an addition to `$TS`: hostile files cannot recurse without bound).
const MAX_AVI_DEPTH: usize = 16;

/// One write the adapter performs on the open file: literal bytes, or a run of zeros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Patch {
    /// Write these bytes at `offset`.
    Bytes {
        /// File offset.
        offset: u64,
        /// The bytes to write.
        bytes: Vec<u8>,
    },
    /// Write `count` zero bytes at `offset`.
    Zeros {
        /// File offset.
        offset: u64,
        /// Number of zeros.
        count: u64,
    },
}

/// What the adapter must do with the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StripOutcome {
    /// The file is replaced by `output`; `None` means there was nothing to remove (leave the file alone).
    Rewrite {
        /// The new content.
        output: Option<Vec<u8>>,
    },
    /// The file is modified in place by these writes, in order.
    Patch {
        /// The writes.
        patches: Vec<Patch>,
    },
}

/// Original: `IsIsoVideoPath`: HEIC/AVIF stills are not stripped, only video containers.
fn is_iso_video_path(extension: &str) -> bool {
    [".mp4", ".m4v", ".mov", ".3gp", ".3g2", ".mqv"].contains(&extension.to_lowercase().as_str())
}

/// Original: `MetadataService.CanStripMetadata`, given the detected format and the file's extension.
pub fn can_strip_metadata(format: MetadataFormat, extension: &str) -> bool {
    match format {
        // Only video containers are stripped
        MetadataFormat::IsoBaseMedia => is_iso_video_path(extension),
        MetadataFormat::Jpeg
        | MetadataFormat::Png
        | MetadataFormat::Gif
        | MetadataFormat::WebP
        | MetadataFormat::Matroska
        | MetadataFormat::Avi
        | MetadataFormat::Asf => true,
        MetadataFormat::Unknown | MetadataFormat::Bmp | MetadataFormat::Tiff | MetadataFormat::Icon => false,
    }
}

/// Apply patches to an in-memory copy (tests, small files); writes outside the data are ignored.
pub fn apply_patches(data: &[u8], patches: &[Patch]) -> Vec<u8> {
    let mut out = data.to_vec();
    // Writes happen in order, as they would on the file
    for patch in patches {
        // Bytes are written as given; zero runs are materialised (never beyond the data)
        let (offset, bytes) = match patch {
            Patch::Bytes { offset, bytes } => (*offset, bytes.clone()),
            Patch::Zeros { offset, count } => {
                (*offset, vec![0u8; to_usize((*count).min(to_u64(data.len())))])
            }
        };
        let start = to_usize(offset);
        // Each byte lands inside the copy; anything beyond is dropped
        for (slot, value) in out.iter_mut().skip(start).zip(bytes) {
            *slot = value;
        }
    }
    out
}

/// Original: `MetadataStripper.Strip`: choose the strategy by detected format.
pub fn plan_strip_metadata(
    source: &dyn MetadataSource,
    extension: &str,
    signal: Signal<'_>,
) -> Result<StripOutcome, StripError> {
    let format = detect_metadata_format(&source.read(0, 32), extension);
    // Images are small enough to rewrite from memory
    let rewrite = match format {
        MetadataFormat::Jpeg => Some(strip_jpeg(&source.read(0, source.size()))?),
        MetadataFormat::Png => Some(strip_png(&source.read(0, source.size()))?),
        MetadataFormat::Gif => Some(strip_gif(&source.read(0, source.size()))?),
        MetadataFormat::Unknown
        | MetadataFormat::Bmp
        | MetadataFormat::Tiff
        | MetadataFormat::WebP
        | MetadataFormat::Icon
        | MetadataFormat::IsoBaseMedia
        | MetadataFormat::Matroska
        | MetadataFormat::Avi
        | MetadataFormat::Asf => None,
    };
    // An image format was rewritten
    if let Some(output) = rewrite {
        // Nothing else to plan
        return Ok(StripOutcome::Rewrite { output });
    }
    // Media containers are patched in place
    let patches = match format {
        MetadataFormat::WebP => plan_webp(source, signal)?,
        MetadataFormat::Avi => plan_avi(source, signal)?,
        MetadataFormat::IsoBaseMedia if is_iso_video_path(extension) => plan_iso(source, signal)?,
        MetadataFormat::Matroska => plan_matroska(source, signal)?,
        MetadataFormat::Asf => plan_asf(source, signal)?,
        // Everything else cannot be stripped
        MetadataFormat::IsoBaseMedia
        | MetadataFormat::Unknown
        | MetadataFormat::Jpeg
        | MetadataFormat::Png
        | MetadataFormat::Gif
        | MetadataFormat::Bmp
        | MetadataFormat::Tiff
        | MetadataFormat::Icon => {
            // No planner for this format
            return Err(StripError::Unsupported(extension.to_owned()));
        }
    };
    Ok(StripOutcome::Patch { patches })
}

// ---- Image rewrites ------------------------------------------------------------------------------------------

/// JPEG: drop APP1 (EXIF/XMP), APP13 (Photoshop/IPTC) and comments; ICC, JFIF and image data stay.
pub fn strip_jpeg(data: &[u8]) -> Result<Option<Vec<u8>>, StripError> {
    // 1. SOI
    if byte(data, 0) != 0xff || byte(data, 1) != 0xd8 {
        return Err(StripError::Invalid("Invalid JPEG header."));
    }
    let mut out = vec![0xff, 0xd8];
    let mut pos = 2usize;
    let mut changed = false;
    // 2. Segment by segment until EOI/SOS
    loop {
        // Find the next marker: an 0xFF followed by a non-0xFF byte
        while pos < data.len() && byte(data, pos) != 0xff {
            pos += 1;
        }
        // Skip the run of 0xFF fill bytes before the marker code
        while pos < data.len() && byte(data, pos) == 0xff {
            pos += 1;
        }
        let marker = data.get(pos).copied();
        pos += 1;
        // Out of data or a stuffed zero: the file is truncated
        let Some(marker) = marker.filter(|m| *m != 0) else {
            return Err(StripError::Invalid("JPEG end marker was not found."));
        };
        // EOI ends the image; trailing bytes are kept so the rewrite loses nothing (the original dropped them)
        if marker == 0xd9 {
            out.extend_from_slice(&[0xff, marker]);
            out.extend_from_slice(tail(data, pos));
            // Report the rewrite, or nothing when no segment was dropped
            return Ok(changed.then_some(out));
        }
        // Markers without a length are copied as is
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            out.extend_from_slice(&[0xff, marker]);
            continue;
        }
        // The two length bytes must exist
        if pos + 2 > data.len() {
            return Err(StripError::Invalid("Unexpected end of JPEG."));
        }
        let length = u16be(data, pos);
        pos += 2;
        // A length below its own two bytes, or outside the file, is corrupt
        if length < 2 || to_usize(length - 2) > data.len() - pos {
            return Err(StripError::Invalid("Invalid JPEG segment length."));
        }
        let length = to_usize(length - 2);
        // APP1, APP13 and COM carry metadata: skip them
        if matches!(marker, 0xe1 | 0xed | 0xfe) {
            changed = true;
        } else {
            out.extend_from_slice(&[0xff, marker]);
            out.extend_from_slice(sub(data, pos - 2, length + 2));
        }
        pos += length;
        // After the scan header the entropy-coded data follows; copy the rest untouched
        if marker == 0xda {
            out.extend_from_slice(tail(data, pos));
            return Ok(changed.then_some(out));
        }
    }
}

/// PNG: drop eXIf, tEXt, zTXt, iTXt and tIME chunks; iCCP, pHYs and image data stay.
pub fn strip_png(data: &[u8]) -> Result<Option<Vec<u8>>, StripError> {
    // 1. Signature
    if !data.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Err(StripError::Invalid("Invalid PNG header."));
    }
    let mut out = sub(data, 0, 8).to_vec();
    let mut pos = 8usize;
    let mut changed = false;
    // 2. Chunks: length(4) type(4) data CRC(4)
    while pos + 12 <= data.len() {
        let size = to_usize(u32be(data, pos));
        pos += 8;
        // A chunk reaching past the file is corrupt
        if size > data.len() - pos - 4 {
            return Err(StripError::Invalid("Invalid PNG chunk length."));
        }
        let kind = ascii_string(sub(data, pos - 4, 4));
        // Chunks that hold text, EXIF or the modification time are dropped
        if ["eXIf", "tEXt", "zTXt", "iTXt", "tIME"].contains(&kind.as_str()) {
            changed = true;
        } else {
            out.extend_from_slice(sub(data, pos - 8, size + 12));
        }
        pos += size + 4;
        // IEND is the last chunk
        if kind == "IEND" {
            return Ok(changed.then_some(out));
        }
    }
    // No IEND chunk: the file is truncated
    Err(StripError::Invalid("PNG end chunk was not found."))
}

/// A GIF byte cursor that fails on reads past the end.
struct GifReader<'a> {
    /// The whole file.
    data: &'a [u8],
    /// Next byte to read.
    pos: usize,
}

impl GifReader<'_> {
    /// Reads past the end are a truncated file.
    fn need(&self, n: usize) -> Result<(), StripError> {
        // A read past the end means a truncated file
        if self.pos.saturating_add(n) > self.data.len() {
            // Report it with the original's message
            return Err(StripError::Invalid("Unexpected end of GIF."));
        }
        Ok(())
    }

    /// Next byte.
    fn next(&mut self) -> Result<u8, StripError> {
        self.need(1)?;
        let b = byte(self.data, self.pos);
        self.pos += 1;
        Ok(b)
    }

    /// Sub-blocks: size byte + bytes, ending with a zero size.
    fn skip_sub_blocks(&mut self) -> Result<(), StripError> {
        // One sub-block per round until the zero size
        loop {
            let size = usize::from(self.next()?);
            // A zero-sized sub-block ends the list
            if size == 0 {
                return Ok(());
            }
            self.need(size)?;
            self.pos += size;
        }
    }

    /// A color table described by the low three bits of `flags`.
    fn skip_color_table(&mut self, flags: u8) -> Result<(), StripError> {
        let table = 3usize << ((flags & 7) + 1);
        self.need(table)?;
        self.pos += table;
        Ok(())
    }

    /// A one-byte-length block followed by sub-blocks.
    fn skip_block(&mut self) -> Result<(), StripError> {
        let first = usize::from(self.next()?);
        self.need(first)?;
        self.pos += first;
        self.skip_sub_blocks()
    }
}

/// GIF: drop comment, plain-text and XMP application extensions.
pub fn strip_gif(data: &[u8]) -> Result<Option<Vec<u8>>, StripError> {
    // 1. Header and logical screen descriptor
    if data.len() < 13 {
        return Err(StripError::Invalid("Unexpected end of GIF."));
    }
    let signature = ascii_string(sub(data, 0, 6));
    // Only GIF87a and GIF89a exist
    if signature != "GIF87a" && signature != "GIF89a" {
        return Err(StripError::Invalid("Invalid GIF header."));
    }
    let mut out: Vec<u8> = Vec::new();
    let mut r = GifReader { data, pos: 13 };
    let mut start = 0usize;
    let mut changed = false;
    // A global color table follows the screen descriptor
    if byte(data, 10) & 0x80 != 0 {
        r.skip_color_table(byte(data, 10))?;
    }
    // 2. Blocks until the trailer
    while r.pos < data.len() {
        let introducer = r.next()?;
        // Trailer: keep everything up to and including it
        if introducer == 0x3b {
            out.extend_from_slice(sub(data, start, r.pos - start));
            return Ok(changed.then_some(out));
        }
        // Each block kind has its own layout
        match introducer {
            // Image descriptor, optional local color table, LZW code size, image sub-blocks (kept as is)
            0x2c => {
                r.need(9)?;
                let flags = byte(data, r.pos + 8);
                r.pos += 9;
                // A local color table follows when the flag is set
                if flags & 0x80 != 0 {
                    r.skip_color_table(flags)?;
                }
                r.need(1)?;
                r.pos += 1;
                r.skip_sub_blocks()?;
            }
            // Extension: comment and plain-text go, XMP goes, the rest stays
            0x21 => {
                let block_start = r.pos - 1;
                let label = r.next()?;
                // Comment and plain-text extensions: drop the whole block
                if label == 0xfe || label == 0x01 {
                    r.skip_block()?;
                    out.extend_from_slice(sub(data, start, block_start - start));
                    start = r.pos;
                    changed = true;
                } else if label == 0xff {
                    // Application extension: identifier block, then data sub-blocks
                    let size = usize::from(r.next()?);
                    r.need(size)?;
                    let identifier = ascii_string(sub(data, r.pos, size));
                    r.pos += size;
                    r.skip_sub_blocks()?;
                    // XMP lives in an application extension named "XMP DataXMP"
                    if identifier.starts_with("XMP DataXMP") {
                        out.extend_from_slice(sub(data, start, block_start - start));
                        start = r.pos;
                        changed = true;
                    }
                } else {
                    // Graphic control and other extensions are kept
                    r.skip_block()?;
                }
            }
            // Any other introducer means a corrupt stream
            _ => return Err(StripError::Invalid("Invalid GIF block.")),
        }
    }
    // No trailer byte: the file is truncated
    Err(StripError::Invalid("GIF trailer was not found."))
}

// ---- In-place patches ----------------------------------------------------------------------------------------

/// Original: `OverwriteRiffChunkAsJunk`: the chunk keeps its size, becomes "JUNK" and zeros.
fn junk_patches(ranges: &[(u64, u64)]) -> Vec<Patch> {
    let mut patches = Vec::new();
    // Two writes per chunk
    for &(offset, total) in ranges {
        patches.push(Patch::Bytes {
            offset,
            bytes: b"JUNK".to_vec(),
        });
        patches.push(Patch::Zeros {
            offset: offset + 8,
            count: total - 8,
        });
    }
    patches
}

/// WebP: EXIF and XMP chunks become JUNK; the VP8X flags are cleared to match.
fn plan_webp(source: &dyn MetadataSource, signal: Signal<'_>) -> Result<Vec<Patch>, StripError> {
    let mut c = Cursor::new(source);
    // 1. RIFF header "RIFF" size "WEBP"
    if c.try_read_exactly(12).is_none() {
        return Err(StripError::Invalid("Unexpected end of WebP."));
    }
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    let mut feature_flags_offset: Option<u64> = None;
    let mut position = 12u64;
    // 2. Chunks: fourcc, size, data, padding to even
    while position + 8 <= source.size() {
        check_signal(signal).map_err(|_| StripError::Cancelled)?;
        c.position = position;
        // Truncated chunk header
        let Some(header) = c.try_read_exactly(8) else {
            return Err(StripError::Invalid("Unexpected end of WebP."));
        };
        let kind = ascii_string(sub(&header, 0, 4));
        let size = u32le(&header, 4);
        let end = position + 8 + size + (size & 1);
        // A chunk reaching past the file is corrupt
        if end > source.size() {
            return Err(StripError::Invalid("Invalid WebP chunk length."));
        }
        // EXIF and XMP chunks are overwritten; VP8X holds the feature flags
        if kind == "EXIF" || kind == "XMP " {
            ranges.push((position, 8 + size + (size & 1)));
        } else if kind == "VP8X" && size >= 1 {
            feature_flags_offset = Some(position + 8);
        }
        position = end;
    }
    let mut patches = junk_patches(&ranges);
    // 3. Clear the EXIF (0x08) and XMP (0x04) bits so readers do not look for the removed chunks
    if let (Some(offset), false) = (feature_flags_offset, ranges.is_empty()) {
        let flags = byte(&source.read(offset, 1), 0);
        patches.push(Patch::Bytes {
            offset,
            bytes: vec![flags & !0x0c],
        });
    }
    Ok(patches)
}

/// AVI: INFO lists become JUNK.
fn plan_avi(source: &dyn MetadataSource, signal: Signal<'_>) -> Result<Vec<Patch>, StripError> {
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    collect_avi_info_ranges(
        &mut Cursor::new(source),
        12,
        source.size(),
        &mut ranges,
        signal,
        0,
    )?;
    Ok(junk_patches(&ranges))
}

/// Chunks of one level; INFO lists are overwritten, hdrl/odml lists are searched.
fn collect_avi_info_ranges(
    c: &mut Cursor<'_>,
    start: u64,
    end: u64,
    ranges: &mut Vec<(u64, u64)>,
    signal: Signal<'_>,
    depth: usize,
) -> Result<(), StripError> {
    let mut position = start;
    // Chunks of this level
    while position + 8 <= end {
        check_signal(signal).map_err(|_| StripError::Cancelled)?;
        c.position = position;
        // Truncated chunk header
        let Some(header) = c.try_read_exactly(8) else {
            return Err(StripError::Invalid("Unexpected end of AVI."));
        };
        let kind = ascii_string(sub(&header, 0, 4));
        let size = u32le(&header, 4);
        let chunk_end = position + 8 + size;
        let next = chunk_end + (size & 1);
        // A chunk reaching past its list is corrupt
        if chunk_end > end {
            return Err(StripError::Invalid("Invalid AVI chunk length."));
        }
        // LIST chunks nest others; INFO is overwritten, hdrl/odml are searched
        if kind == "LIST" && size >= 4 {
            let list_type = ascii_string(&c.try_read_exactly(4).unwrap_or_else(|| vec![0; 4]));
            // INFO lists are removed
            if list_type == "INFO" {
                ranges.push((position, 8 + size + (size & 1)));
            } else if (list_type == "hdrl" || list_type == "odml") && depth < MAX_AVI_DEPTH {
                collect_avi_info_ranges(c, position + 12, chunk_end, ranges, signal, depth + 1)?;
            }
        }
        position = next;
    }
    Ok(())
}

/// A box located for removal.
struct IsoRange {
    /// Four-character type.
    kind: String,
    /// Offset of the box.
    offset: u64,
    /// Total size.
    size: u64,
    /// Header size (8 or 16).
    header_size: u64,
}

/// Original: `TryReadIsoBox`.
fn read_iso_range(source: &dyn MetadataSource, offset: u64, parent_end: u64) -> Option<IsoRange> {
    let header = source.read(offset, 16);
    // Truncated header
    if header.len() < 8 {
        return None;
    }
    let size32 = u32be(&header, 0);
    let kind = latin1_string(sub(&header, 4, 4));
    let mut header_size = 8u64;
    let mut size = size32;
    // Large box: 64-bit size after the type
    if size32 == 1 {
        if header.len() < 16 {
            return None;
        }
        size = u64be(&header, 8);
        header_size = 16;
    } else if size32 == 0 {
        // A zero size runs to the end of the parent
        size = parent_end.saturating_sub(offset);
    }
    // A box smaller than its header or reaching past the parent is corrupt
    if size < header_size || offset.saturating_add(size) > parent_end {
        return None;
    }
    Some(IsoRange {
        kind,
        offset,
        size,
        header_size,
    })
}

/// ISO media: udta anywhere and meta under moov/trak become `free` boxes.
fn plan_iso(source: &dyn MetadataSource, signal: Signal<'_>) -> Result<Vec<Patch>, StripError> {
    let mut ranges: Vec<IsoRange> = Vec::new();
    let mut position = 0u64;
    // 1. Top-level boxes; only moov is searched
    while position + 8 <= source.size() {
        // Corrupt or truncated box: stop
        let Some(boxed) = read_iso_range(source, position, source.size()) else {
            break;
        };
        // Only the movie box holds the metadata we remove
        if boxed.kind == "moov" {
            collect_iso_ranges(
                source,
                boxed.offset + boxed.header_size,
                boxed.offset + boxed.size,
                "moov",
                &mut ranges,
                signal,
                0,
            )?;
        }
        position = boxed.offset + boxed.size;
    }
    let mut patches = Vec::new();
    // 2. Each metadata box becomes a "free" box: its type is renamed and the payload zeroed
    for r in ranges {
        patches.push(Patch::Bytes {
            offset: r.offset + 4,
            bytes: b"free".to_vec(),
        });
        patches.push(Patch::Zeros {
            offset: r.offset + r.header_size,
            count: r.size - r.header_size,
        });
    }
    Ok(patches)
}

/// Boxes of one level inside moov/trak.
fn collect_iso_ranges(
    source: &dyn MetadataSource,
    start: u64,
    end: u64,
    parent: &str,
    ranges: &mut Vec<IsoRange>,
    signal: Signal<'_>,
    depth: usize,
) -> Result<(), StripError> {
    let mut position = start;
    // Boxes of this level
    while position + 8 <= end {
        check_signal(signal).map_err(|_| StripError::Cancelled)?;
        // Corrupt or truncated box: stop
        let Some(boxed) = read_iso_range(source, position, end) else {
            break;
        };
        let next = boxed.offset + boxed.size;
        // udta anywhere; meta only directly in moov or trak (item metadata of stills is left alone)
        if boxed.kind == "udta" || (boxed.kind == "meta" && (parent == "moov" || parent == "trak")) {
            ranges.push(boxed);
        } else if (boxed.kind == "moov" || boxed.kind == "trak") && depth < MAX_AVI_DEPTH {
            collect_iso_ranges(
                source,
                boxed.offset + boxed.header_size,
                next,
                &boxed.kind,
                ranges,
                signal,
                depth + 1,
            )?;
        }
        position = next;
    }
    Ok(())
}

/// Matroska elements removed from Segment Information: title, date, apps, filenames.
const MATROSKA_INFO_LEAVES: [u64; 7] = [0x7ba9, 0x4461, 0x4d80, 0x5741, 0x7384, 0x3c_83ab, 0x3e_83bb];
/// Track name.
const ID_TRACK_NAME: u64 = 0x536e;

/// End offset of an element.
fn element_end(e: &StreamElement) -> u64 {
    e.payload_offset.saturating_add(e.size)
}

/// Matroska: Tags go entirely; Info and track names lose selected children; everything becomes EBML Void.
fn plan_matroska(source: &dyn MetadataSource, signal: Signal<'_>) -> Result<Vec<Patch>, StripError> {
    let mut c = Cursor::new(source);
    // 1. EBML header, then the segment; not a Matroska file means nothing to strip
    let Some(ebml) = read_file_element(&mut c, source.size()).filter(|e| e.id == ID_EBML) else {
        return Ok(Vec::new());
    };
    let mut segment: Option<StreamElement> = None;
    let mut segment_position = element_end(&ebml);
    // Skip elements until the segment
    while segment_position < source.size() {
        c.position = segment_position;
        // Unreadable element: nothing to strip
        let Some(candidate) = read_file_element(&mut c, source.size()) else {
            return Ok(Vec::new());
        };
        // Found the segment
        if candidate.id == ID_SEGMENT {
            segment = Some(candidate);
            break;
        }
        // Cannot skip an element of unknown size
        if candidate.unknown_size {
            return Ok(Vec::new());
        }
        segment_position = element_end(&candidate);
    }
    // No segment, nothing to strip
    let Some(segment) = segment else {
        return Ok(Vec::new());
    };
    // An unknown-size segment runs to the end of the file
    let segment_end = if segment.unknown_size {
        source.size()
    } else {
        element_end(&segment)
    };
    let mut ranges: Vec<StreamElement> = Vec::new();
    let mut position = segment.payload_offset;
    // 2. Top-level elements: Tags go entirely, Info and Tracks lose selected children
    while position < segment_end {
        check_signal(signal).map_err(|_| StripError::Cancelled)?;
        c.position = position;
        // Unreadable element: stop
        let Some(element) = read_file_element(&mut c, segment_end) else {
            break;
        };
        // Tags are removed whole; Info and Tracks only lose selected children
        if element.id == ID_TAGS {
            ranges.push(element);
        } else if !element.unknown_size && element.id == ID_INFO {
            collect_leaves(&mut c, &element, &MATROSKA_INFO_LEAVES, &mut ranges);
        } else if !element.unknown_size && element.id == ID_TRACKS {
            collect_track_names(&mut c, &element, &mut ranges);
        }
        // Cannot skip an element of unknown size
        if element.unknown_size {
            break;
        }
        position = element_end(&element);
    }
    let mut patches = Vec::new();
    // 3. Each removed element becomes an EBML Void element of the same total size
    for element in &ranges {
        patches.extend(void_patches(element)?);
    }
    Ok(patches)
}

/// Direct children of `parent` whose id is listed.
fn collect_leaves(c: &mut Cursor<'_>, parent: &StreamElement, ids: &[u64], ranges: &mut Vec<StreamElement>) {
    let end = element_end(parent);
    let mut position = parent.payload_offset;
    // Direct children only
    while position < end {
        c.position = position;
        // Unreadable child: stop
        let Some(child) = read_file_element(c, end) else {
            break;
        };
        // Remember the children we remove
        if ids.contains(&child.id) {
            ranges.push(child);
        }
        // Cannot skip an element of unknown size
        if child.unknown_size {
            break;
        }
        position = element_end(&child);
    }
}

/// Track entries (0xAE) may hold a Name.
fn collect_track_names(c: &mut Cursor<'_>, tracks: &StreamElement, ranges: &mut Vec<StreamElement>) {
    let end = element_end(tracks);
    let mut position = tracks.payload_offset;
    // Each TrackEntry may hold a Name
    while position < end {
        c.position = position;
        // Unreadable track: stop
        let Some(track) = read_file_element(c, end) else {
            break;
        };
        // Only track entries can hold a Name
        if track.id == 0xae && !track.unknown_size {
            collect_leaves(c, &track, &[ID_TRACK_NAME], ranges);
        }
        // Cannot skip an element of unknown size
        if track.unknown_size {
            break;
        }
        position = element_end(&track);
    }
}

/// Original: `OverwriteAsEbmlVoid`: id 0xEC, a size field as narrow as possible, then zeros, filling the old element.
fn void_patches(element: &StreamElement) -> Result<Vec<Patch>, StripError> {
    let total = element_end(element) - element.offset;
    let mut width = 1u32;
    // The size field takes `width` bytes; find the smallest width whose maximum covers the remaining payload
    let payload = loop {
        let candidate = total.checked_sub(1 + u64::from(width));
        let maximum = (1u64 << (7 * width)) - 2;
        // The payload fits this width
        if let Some(p) = candidate.filter(|p| *p <= maximum) {
            break p;
        }
        width += 1;
        // Sizes are at most 8 bytes wide
        if width > 8 {
            return Err(StripError::Invalid(
                "Matroska element is too large to replace with Void.",
            ));
        }
    };
    // Size value with the marker bit for its width, big-endian after the id
    let encoded = payload | (1u64 << (7 * width));
    let mut bytes = vec![0xec];
    bytes.extend_from_slice(sub(
        &encoded.to_be_bytes(),
        8 - to_usize(u64::from(width)),
        to_usize(u64::from(width)),
    ));
    Ok(vec![
        Patch::Bytes {
            offset: element.offset,
            bytes,
        },
        Patch::Zeros {
            offset: element.offset + 1 + u64::from(width),
            count: payload,
        },
    ])
}

/// ASF: description objects and header-extension metadata objects become Padding objects.
fn plan_asf(source: &dyn MetadataSource, signal: Signal<'_>) -> Result<Vec<Patch>, StripError> {
    let mut c = Cursor::new(source);
    // 1. Header object; truncated means an error
    let Some(header) = c.try_read_exactly(30) else {
        return Err(StripError::Invalid("Unexpected end of ASF."));
    };
    // Not an ASF header: nothing to strip
    if sub(&header, 0, 16) != HEADER_OBJECT {
        return Ok(Vec::new());
    }
    let header_end = u64le(&header, 16).min(source.size());
    let count = u32le(&header, 24);
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    let mut position = 30u64;
    let mut index = 0u64;
    // 2. Child objects: description objects go entirely, the header extension is searched
    while index < count && position + 24 <= header_end {
        check_signal(signal).map_err(|_| StripError::Cancelled)?;
        index += 1;
        c.position = position;
        // Truncated object header
        let Some(object_header) = c.try_read_exactly(24) else {
            break;
        };
        let id = sub(&object_header, 0, 16);
        let size = u64le(&object_header, 16);
        // A corrupt size ends the walk
        if size < 24 || position.saturating_add(size) > header_end {
            break;
        }
        // Content description objects hold title, author, copyright...
        if id == CONTENT_DESCRIPTION || id == EXTENDED_CONTENT_DESCRIPTION {
            ranges.push((position, size));
        } else if id == HEADER_EXTENSION {
            collect_asf_extension(&mut c, position + 24, size - 24, &mut ranges);
        }
        position += size;
    }
    let mut patches = Vec::new();
    // 3. Each object turns into a padding object: its GUID is replaced, the payload zeroed, the size kept
    for (offset, size) in ranges {
        patches.push(Patch::Bytes {
            offset,
            bytes: PADDING_OBJECT.to_vec(),
        });
        patches.push(Patch::Zeros {
            offset: offset + 24,
            count: size - 24,
        });
    }
    Ok(patches)
}

/// Metadata and metadata-library objects inside a header extension.
fn collect_asf_extension(c: &mut Cursor<'_>, offset: u64, payload_size: u64, ranges: &mut Vec<(u64, u64)>) {
    // Too small for the extension header
    if payload_size < 22 {
        return;
    }
    c.position = offset + 18;
    // Truncated extension header
    let Some(size_bytes) = c.try_read_exactly(4) else {
        return;
    };
    let extension_size = u32le(&size_bytes, 0);
    let mut position = offset + 22;
    let end = (position + extension_size).min(offset + payload_size);
    // Extension objects: only metadata and metadata-library objects are removed
    while position + 24 <= end {
        c.position = position;
        // Truncated object header
        let Some(header) = c.try_read_exactly(24) else {
            return;
        };
        let id = sub(&header, 0, 16);
        let size = u64le(&header, 16);
        // A corrupt size ends the walk
        if size < 24 || position.saturating_add(size) > end {
            break;
        }
        // Metadata objects are replaced by padding
        if id == METADATA_OBJECT || id == METADATA_LIBRARY {
            ranges.push((position, size));
        }
        position += size;
    }
}
