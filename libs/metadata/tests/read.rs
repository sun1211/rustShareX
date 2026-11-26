//! Ported from `$TS packages/core/test/metadata/read.test.ts` (card R2-12): the readers, the collector, the number
//! formatting and the format detection. Every fixture is built from the format's layout in `common`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[macro_use]
mod common;

use common::*;
use sx_metadata::{
    DateKind, MetadataCollector, MetadataDate, MetadataFileInfo, MetadataFormat, MetadataInput,
    MetadataSource, bytes_source, can_strip_metadata, detect_metadata_format, dot_net_double, format_custom,
    format_metadata_file_size, metadata_format_name, metadata_mime_type, read_icc, read_metadata, read_xmp,
};

fn utc(epoch_ms: i64) -> MetadataDate {
    MetadataDate {
        epoch_ms,
        kind: DateKind::Utc,
        offset_minutes: 0,
    }
}

fn head(prefix: &[u8]) -> Vec<u8> {
    bytes![prefix, zeros(32)]
}

// ---- metadata collector ----------------------------------------------------------------------------------------

/// Covers: [F-T-06]
// Ported: "normalises white space, drops blanks and duplicates, and formats numbers invariantly"
// Original: MetadataCollector.Sanitize / Add
#[test]
fn collector_normalises_white_space_drops_blanks_and_duplicates() {
    // Whitespace, blanks and duplicates
    let mut m = MetadataCollector::new();
    m.add("G", "a", "  two\t\nlines\u{0}here  ");
    m.add("G", "a", "two lines here");
    m.add("G", "blank", "   ");
    m.add_opt("G", "undef", None);
    m.add("G", "int", 42_i64);
    m.add("G", "double", 0.45455_f64);
    m.add("G", "big", 12_345_678_901_234_567_890_u64);
    m.add("G", "utc", utc(utc_ms(2024, 3, 9, 13, 45, 30, 7)));
    m.add(
        "G",
        "local",
        MetadataDate {
            epoch_ms: utc_ms(2024, 3, 9, 13, 45, 30, 0),
            kind: DateKind::Local,
            offset_minutes: -330,
        },
    );
    let rows: Vec<String> = m
        .items()
        .iter()
        .map(|i| format!("{}={}", i.tag, i.value))
        .collect();
    assert_eq!(
        rows,
        [
            "a=two lines here",
            "int=42",
            "double=0.45455",
            "big=12345678901234567890",
            "utc=2024-03-09 13:45:30.007 Z",
            "local=2024-03-09 08:15:30.000 -05:30"
        ]
    );
}

/// Covers: [F-T-06]
// Ported: "caps rows at 2048 and text at 4096 characters"
#[test]
fn collector_caps_rows_and_text() {
    let mut m = MetadataCollector::new();
    // More rows than the cap
    for i in 0..3000 {
        m.add("G", &format!("t{i}"), "v");
    }
    assert_eq!(m.items().len(), 2048);
    let mut long = MetadataCollector::new();
    long.add("G", "x", "a".repeat(5000).as_str());
    assert_eq!(long.items()[0].value.chars().count(), 4096);
}

/// Covers: [F-T-06]
// Ported: "adds the three size rows only for positive dimensions"
#[test]
fn collector_adds_size_rows_only_for_positive_dimensions() {
    // Zero and negative sizes add nothing
    let mut m = MetadataCollector::new();
    m.add_size("A", 640, 480);
    m.add_size("B", 0, 480);
    m.add_size("C", 10, -1);
    let rows: Vec<String> = m
        .items()
        .iter()
        .map(|i| format!("{}|{}|{}", i.group, i.tag, i.value))
        .collect();
    assert_eq!(
        rows,
        [
            "A|Image Width|640 px",
            "A|Image Height|480 px",
            "A|Image Size|640 x 480"
        ]
    );
}

/// Covers: [F-T-06]
// Ported: edge case of the Rust API: an impossible calendar date is not a date
#[test]
fn utc_date_rejects_impossible_dates() {
    // Month, day and leap-year bounds
    assert!(sx_metadata::utc_date(2024, 2, 30, 0, 0, 0).is_none());
    assert!(sx_metadata::utc_date(2024, 13, 1, 0, 0, 0).is_none());
    assert!(sx_metadata::utc_date(2024, 2, 29, 23, 59, 59).is_some());
    assert!(sx_metadata::utc_date(2023, 2, 29, 0, 0, 0).is_none());
    assert!(sx_metadata::utc_date(0, 1, 1, 0, 0, 0).is_none());
}

// ---- .NET number formatting ------------------------------------------------------------------------------------

/// Covers: [F-T-06]
// Ported: "prints doubles like double.ToString() in the invariant culture"
#[test]
fn dot_net_double_matches_the_invariant_culture() {
    // Shortest round-trip text, as .NET prints it
    assert_eq!(dot_net_double(0.45455), "0.45455");
    assert_eq!(dot_net_double(1.5), "1.5");
    assert_eq!(dot_net_double(-2.5), "-2.5");
    assert_eq!(dot_net_double(0.0001), "0.0001");
    assert_eq!(dot_net_double(0.00001), "1E-05");
    assert_eq!(dot_net_double(123_456_789_012_345.0), "123456789012345");
    assert_eq!(dot_net_double(1e15), "1E+15");
    assert_eq!(dot_net_double(1.2345e20), "1.2345E+20");
    assert_eq!(dot_net_double(f64::NAN), "NaN");
    assert_eq!(dot_net_double(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(dot_net_double(0.0), "0");
    assert_eq!(dot_net_double(-0.0), "-0");
}

/// Covers: [F-T-06]
// Ported: "applies custom formats with optional decimals"
#[test]
fn format_custom_applies_optional_decimals() {
    // Mandatory and optional decimal places
    assert_eq!(format_custom(2.8, 1, 2, 1), "2.8");
    assert_eq!(format_custom(2.0, 1, 2, 1), "2.0");
    assert_eq!(format_custom(2.675, 1, 2, 1), "2.68");
    assert_eq!(format_custom(72.009, 0, 2, 1), "72.01");
    assert_eq!(format_custom(-0.0001, 0, 3, 1), "0");
    assert_eq!(format_custom(5.0, 0, 3, 2), "05");
}

// ---- format detection ------------------------------------------------------------------------------------------

/// Covers: [F-T-06]
// Ported: "recognises every container by its signature"
#[test]
fn detects_every_container_by_its_signature() {
    // One signature per container kind
    assert_eq!(
        detect_metadata_format(&head(&[0xff, 0xd8]), ".x"),
        MetadataFormat::Jpeg
    );
    assert_eq!(
        detect_metadata_format(&head(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), ""),
        MetadataFormat::Png
    );
    assert_eq!(
        detect_metadata_format(&bytes!["GIF87a", zeros(10)], ""),
        MetadataFormat::Gif
    );
    assert_eq!(
        detect_metadata_format(&bytes!["BM", zeros(10)], ""),
        MetadataFormat::Bmp
    );
    assert_eq!(
        detect_metadata_format(&head(&[0x4d, 0x4d, 0, 0x2a]), ""),
        MetadataFormat::Tiff
    );
    assert_eq!(
        detect_metadata_format(&bytes!["RIFF", le32(4), "WEBP", zeros(8)], ""),
        MetadataFormat::WebP
    );
    assert_eq!(
        detect_metadata_format(&bytes!["RIFF", le32(4), "AVI ", zeros(8)], ""),
        MetadataFormat::Avi
    );
    assert_eq!(
        detect_metadata_format(&head(&[0, 0, 2, 0]), ""),
        MetadataFormat::Icon
    );
    assert_eq!(
        detect_metadata_format(&head(&[0x1a, 0x45, 0xdf, 0xa3]), ""),
        MetadataFormat::Matroska
    );
    assert_eq!(
        detect_metadata_format(&bytes![be32(24), "ftypisom", zeros(8)], ""),
        MetadataFormat::IsoBaseMedia
    );
    assert_eq!(
        detect_metadata_format(&head(&[1, 2, 3, 4]), ".bin"),
        MetadataFormat::Unknown
    );
}

/// Covers: [F-T-06]
// Ported: "treats an old QuickTime file without ftyp as ISO only by extension and box name"
#[test]
fn old_quicktime_is_iso_only_by_extension_and_box_name() {
    let moov = bytes![be32(8), "moov", zeros(24)];
    assert_eq!(
        detect_metadata_format(&moov, ".MOV"),
        MetadataFormat::IsoBaseMedia
    );
    assert_eq!(detect_metadata_format(&moov, ".bin"), MetadataFormat::Unknown);
    assert_eq!(
        detect_metadata_format(&bytes![be32(8), "abcd", zeros(24)], ".mov"),
        MetadataFormat::Unknown
    );
}

/// Covers: [F-T-06]
// Ported: "names types and MIME types, with the extension deciding for ISO media"
#[test]
fn names_types_and_mime_types() {
    // Display name and MIME type per format
    let iso = MetadataFormat::IsoBaseMedia;
    assert_eq!(metadata_format_name(iso, ".HEIC"), "HEIF");
    assert_eq!(metadata_format_name(iso, ".mov"), "QuickTime");
    assert_eq!(metadata_format_name(iso, ".3gp"), "3GPP");
    assert_eq!(metadata_format_name(iso, ".avif"), "AVIF");
    assert_eq!(metadata_format_name(iso, ".mp4"), "ISO Base Media");
    assert_eq!(metadata_mime_type(iso, ".mp4"), "video/mp4");
    assert_eq!(metadata_mime_type(iso, ".heic"), "image/heif");
    assert_eq!(
        metadata_mime_type(MetadataFormat::Unknown, ""),
        "application/octet-stream"
    );
    assert_eq!(metadata_mime_type(MetadataFormat::Jpeg, ".jpg"), "image/jpeg");
}

/// Covers: [F-T-06]
// Ported: "prints file sizes with binary units and the exact byte count"
#[test]
fn prints_file_sizes_with_binary_units() {
    // Unit boundaries at powers of 1024
    assert_eq!(format_metadata_file_size(512), "512 B");
    assert_eq!(format_metadata_file_size(1536), "1.5 KiB (1,536 bytes)");
    assert_eq!(
        format_metadata_file_size(5 * 1024 * 1024),
        "5 MiB (5,242,880 bytes)"
    );
    assert_eq!(format_metadata_file_size(0), "0 B");
    assert_eq!(format_metadata_file_size(1024), "1 KiB (1,024 bytes)");
}

/// Covers: [F-T-06]
// Ported: "says which containers can be stripped; HEIC and AVIF stills cannot"
#[test]
fn says_which_containers_can_be_stripped() {
    // Strippable and read-only formats
    assert!(can_strip_metadata(MetadataFormat::Jpeg, ".jpg"));
    assert!(!can_strip_metadata(MetadataFormat::Bmp, ".bmp"));
    assert!(can_strip_metadata(MetadataFormat::IsoBaseMedia, ".mp4"));
    assert!(!can_strip_metadata(MetadataFormat::IsoBaseMedia, ".heic"));
    assert!(!can_strip_metadata(MetadataFormat::Unknown, ""));
}

// ---- JPEG ------------------------------------------------------------------------------------------------------

/// Covers: [F-T-06][FS-15-06]
// Ported: "reads JFIF, frame, EXIF, GPS, XMP, IPTC, Adobe and comment segments"
#[test]
fn jpeg_reads_every_metadata_segment() {
    let rows = rows_of(&jpeg_with_metadata(), "a.jpg");
    // Every expected row must be present
    for line in [
        "File | File Type | JPEG",
        "File | MIME Type | image/jpeg",
        "File | File Type Extension | JPG",
        "JPEG | Encoding Process | Baseline DCT, Huffman coding",
        "JPEG | Bits Per Sample | 8",
        "JPEG | Image Size | 40 x 30",
        "JPEG | Color Components | 3",
        "JFIF | JFIF Version | 1.02",
        "JFIF | Resolution Unit | inches",
        "JFIF | X Resolution | 72",
        "JFIF | Thumbnail Size | 0 x 0",
        "EXIF | Byte Order | Little-endian (Intel)",
        "EXIF | Make | Canon",
        "EXIF | Orientation | Rotate 90 CW",
        "EXIF | Exposure Time | 1/100 s",
        "EXIF | F Number | f/2.8",
        "EXIF | ISO | 400",
        "GPS | Latitude Reference | N",
        "GPS | Latitude | 37° 25' 30\"",
        "GPS | Longitude | 122° 5' 0\"",
        "GPS | GPS Position | 37.425, 122.083333",
        "GPS | Map | https://www.openstreetmap.org/?mlat=37.425&mlon=122.083333#map=16/37.425/122.083333",
        "XMP | XMP CreatorTool | ShareX Test",
        "IPTC | Object Name | Title",
        "IPTC | Keywords | key",
        "Adobe | DCT Encode Version | 100",
        "Adobe | Color Transform | YCbCr",
        "JPEG | Comment | a comment",
    ] {
        has(&rows, line);
    }
    // IPTC records other than 2 (application) are ignored
    assert_eq!(rows.iter().filter(|r| r.starts_with("IPTC |")).count(), 2);
}

/// Covers: [F-T-06]
// Ported: "stops at a truncated segment without throwing"
#[test]
fn jpeg_stops_at_a_truncated_segment() {
    let data = jpeg_with_metadata();
    let rows = rows_of(&data[..60], "cut.jpg");
    has(&rows, "File | File Type | JPEG");
    has(&rows, "JFIF | JFIF Version | 1.02");
}

/// Covers: [F-T-06]
// Ported: "joins an ICC profile split over several APP2 segments"
#[test]
fn jpeg_joins_an_icc_profile_split_over_app2_segments() {
    // A 128-byte profile header split in two chunks (sequence 1 and 2 of 2)
    let header = bytes![
        be32(128),
        "lcms",
        2,
        0x10,
        0,
        0,
        "mntr",
        "RGB ",
        "XYZ ",
        be16(2024),
        be16(3),
        be16(9),
        be16(13),
        be16(45),
        be16(30),
        "acsp",
        "APPL",
        zeros(4),
        "none",
        "none",
        zeros(4),
        zeros(4),
        be32(0),
        zeros(12),
        "lcms",
        zeros(44)
    ];
    assert_eq!(header.len(), 128);
    let (first, second) = header.split_at(64);
    let seg = |n: i32, part: &[u8]| {
        bytes![
            0xff,
            0xe2,
            be16(part.len() as u32 + 16),
            "ICC_PROFILE\0",
            n,
            2,
            part
        ]
    };
    let jpeg = bytes![0xff, 0xd8, seg(1, first), seg(2, second), 0xff, 0xd9];
    let rows = rows_of(&jpeg, "icc.jpg");
    has(&rows, "ICC Profile | Profile Class | Display device");
    has(&rows, "ICC Profile | Color Space | RGB");
    // Bytes 8-9 are 2, 0x10: major 2, minor 1, bug-fix 0 (the original printed "0.2.1")
    has(&rows, "ICC Profile | Profile Version | 2.1.0");
    has(
        &rows,
        "ICC Profile | Profile Date/Time | 2024-03-09 13:45:30.000 Z",
    );
    has(&rows, "ICC Profile | Rendering Intent | Perceptual");
    // A profile with a missing chunk is not parsed at all
    let broken = rows_of(&bytes![0xff, 0xd8, seg(1, first), 0xff, 0xd9], "icc2.jpg");
    assert!(!broken.iter().any(|r| r.starts_with("ICC Profile")));
}

// ---- PNG -------------------------------------------------------------------------------------------------------

/// Covers: [F-T-06][FS-15-06]
// Ported: "reads header, resolution, gamma, time, text chunks and EXIF"
#[test]
fn png_reads_header_resolution_gamma_time_text_and_exif() {
    let rows = rows_of(&png_with_metadata(), "a.png");
    // Every expected row must be present
    for line in [
        "PNG | Image Size | 64 x 48",
        "PNG | Bit Depth | 8",
        "PNG | Color Type | Truecolor with alpha",
        "PNG | Interlace | None",
        "PNG | Pixels Per Unit X | 2835",
        "PNG | Pixel Units | meters",
        "PNG | Resolution | 72.01 x 72.01 DPI",
        "PNG | Gamma | 0.45455",
        "PNG | Rendering Intent | Perceptual",
        "PNG | Modification Time | 2024-03-09 13:45:30.000 Z",
        "PNG Text | Software | ShareX",
        "PNG Text | Comment | compressed text",
        "PNG Text | Title (de) | Grüße",
        "EXIF | Make | Canon",
    ] {
        has(&rows, line);
    }
}

/// Covers: [F-T-06]
// Ported: "ignores impossible dates and bad zlib data"
#[test]
fn png_ignores_impossible_dates_and_bad_zlib_data() {
    // tIME with month 13, and a zTXt whose zlib data is garbage
    let png = bytes![
        png_signature(),
        0,
        0,
        0,
        7,
        "tIME",
        be16(2024),
        13,
        1,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        14,
        "zTXt",
        "Comment\0",
        0,
        1,
        2,
        3,
        4,
        5,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        "IEND",
        0,
        0,
        0,
        0,
    ];
    let rows = rows_of(&png, "bad.png");
    assert!(!rows.iter().any(|r| r.contains("Modification Time")));
    assert!(!rows.iter().any(|r| r.contains("PNG Text")));
}

// ---- GIF, BMP, ICO ---------------------------------------------------------------------------------------------

/// Covers: [F-T-06]
// Ported: "reads a looping two-frame GIF with delays and a comment"
#[test]
fn gif_reads_a_looping_two_frame_file() {
    let rows = rows_of(&gif_with_metadata(), "a.gif");
    // Every expected row must be present
    for line in [
        "GIF | Version | 89a",
        "GIF | Image Size | 16 x 8",
        "GIF | Color Resolution | 8",
        "GIF | Global Color Table | 2 colors",
        "GIF | Animation Loop Count | Infinite",
        "GIF | Comment | hello",
        "GIF | Frame Count | 2",
        "GIF | Duration | 0:00.300",
    ] {
        has(&rows, line);
    }
}

/// Covers: [F-T-06]
// Ported: "reads a BMP info header (negative height means top-down)"
#[test]
fn bmp_reads_the_info_header() {
    let bmp = bytes![
        "BM",
        le32(54),
        le32(0),
        le32(54),
        le32(40),
        le32(100),
        le32((-50_i32) as u32),
        le16(1),
        le16(24),
        le32(0),
        zeros(20)
    ];
    let rows = rows_of(&bmp, "a.bmp");
    // Every expected row must be present
    for line in [
        "BMP | DIB Header | BITMAPINFOHEADER",
        "BMP | Image Size | 100 x 50",
        "BMP | Bits Per Pixel | 24",
        "BMP | Compression | Uncompressed",
        "BMP | Image Data Offset | 54",
    ] {
        has(&rows, line);
    }
}

/// Covers: [F-T-06]
// Ported: "lists icon directory entries; width 0 means 256"
#[test]
fn ico_lists_directory_entries() {
    // A zero width or height means 256
    let entry =
        |w: i32, h: i32, bpp: u32, size: u32| bytes![w, h, 0, 0, le16(1), le16(bpp), le32(size), le32(0)];
    let ico = bytes![0, 0, 1, 0, le16(2), entry(16, 16, 32, 1000), entry(0, 0, 8, 4000)];
    let rows = rows_of(&ico, "a.ico");
    has(&rows, "ICO | Resource Type | Icon");
    has(&rows, "ICO | Image Count | 2");
    has(&rows, "ICO | Image 1 | 16 x 16, 0 colors, 32 bpp, 1000 bytes");
    has(&rows, "ICO | Image 2 | 256 x 256, 0 colors, 8 bpp, 4000 bytes");
}

// ---- TIFF and WebP ---------------------------------------------------------------------------------------------

/// Covers: [F-T-06]
// Ported: "reads a TIFF file with its IFDs under the TIFF group"
#[test]
fn tiff_reads_ifds_under_the_tiff_group() {
    // Byte order and IFD entries
    let rows = rows_of(&exif_block(), "a.tif");
    has(&rows, "File | File Type | TIFF");
    has(&rows, "TIFF | Byte Order | Little-endian (Intel)");
    has(&rows, "TIFF | Make | Canon");
    has(&rows, "EXIF | F Number | f/2.8");
}

/// A source that claims 300 MB but serves only the TIFF header.
struct BigTiff;
impl MetadataSource for BigTiff {
    fn size(&self) -> u64 {
        300 * 1024 * 1024
    }
    fn read(&self, offset: u64, length: u64) -> Vec<u8> {
        // Only offset 0 has data: a TIFF header padded with zeros
        if offset != 0 {
            return Vec::new();
        }
        let mut data = bytes!["II", le16(42)];
        data.resize(length.min(64) as usize, 0);
        data.truncate(length as usize);
        data
    }
}

/// Covers: [F-T-06]
// Ported: "reports a notice instead of reading a TIFF over 256 MB"
#[test]
fn tiff_over_256_mb_gives_a_notice() {
    let info = MetadataFileInfo {
        name: "big.tif".into(),
        extension: ".tif".into(),
        created_ms: None,
        modified_ms: None,
        offset_minutes: 0,
    };
    let values = read_metadata(&BigTiff, &info, None).unwrap();
    let notice = values
        .iter()
        .find(|v| v.tag == "Metadata Notice")
        .map(|v| v.value.as_str());
    assert_eq!(
        notice,
        Some("The TIFF is too large for the built-in metadata reader.")
    );
}

/// Covers: [F-T-06]
// Ported: "guards against IFD loops, absurd counts and truncated data"
#[test]
fn tiff_guards_against_loops_absurd_counts_and_truncation() {
    // An IFD whose next pointer leads back to itself: read once, no hang
    let looped = bytes![
        "II",
        le16(42),
        le32(8),
        le16(1),
        le16(0x010f),
        le16(2),
        le32(4),
        "abc\0",
        le32(8)
    ];
    has(&rows_of(&looped, "loop.tif"), "TIFF | Make | abc");
    // Entry count larger than the data: nothing but the byte order is shown
    let huge = bytes!["II", le16(42), le32(8), le16(4000), zeros(10)];
    let tiff_rows: Vec<String> = rows_of(&huge, "huge.tif")
        .into_iter()
        .filter(|r| r.starts_with("TIFF |"))
        .collect();
    assert_eq!(tiff_rows, ["TIFF | Byte Order | Little-endian (Intel)"]);
}

/// Covers: [F-T-06]
// Ported: "reads an extended WebP with EXIF and XMP chunks"
#[test]
fn webp_reads_exif_and_xmp_chunks() {
    let rows = rows_of(&webp_with_metadata(), "a.webp");
    // Every expected row must be present
    for line in [
        "File | MIME Type | image/webp",
        "WebP | Image Size | 100 x 50",
        "WebP | Features | EXIF, XMP",
        "WebP | Compression | Lossless VP8L",
        "EXIF | Make | Canon",
        "XMP | XMP CreatorTool | ShareX Test",
    ] {
        has(&rows, line);
    }
}

// ---- XMP and ICC readers ---------------------------------------------------------------------------------------

fn tag_value_rows(m: &MetadataCollector) -> Vec<String> {
    m.items()
        .iter()
        .map(|i| format!("{}|{}", i.tag, i.value))
        .collect()
}

/// Covers: [F-T-06]
// Ported: "shows a language alternative under its property name"
// Deliberate fix of an original bug: rdf:li inside rdf:Alt was skipped, so dc:title never showed
#[test]
fn xmp_shows_a_language_alternative_under_its_property_name() {
    let mut m = MetadataCollector::new();
    read_xmp(XMP_PACKET.as_bytes(), &mut m);
    let rows = tag_value_rows(&m);
    // The Alt item is named after dc:title and carries its xml:lang; the Seq item after dc:creator
    assert!(
        rows.contains(&"Dublin Core title (x-default)|Hello XMP".to_owned()),
        "{rows:?}"
    );
    assert!(rows.contains(&"Dublin Core creator|Ada".to_owned()), "{rows:?}");
}

/// Covers: [F-T-06]
// Ported: "shows attributes, leaf elements and language alternatives; skips RDF plumbing"
#[test]
fn xmp_shows_attributes_leaves_and_alternatives() {
    let mut m = MetadataCollector::new();
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/" photoshop:City="Paris"><dc:format>image/jpeg</dc:format><dc:rights xml:lang="en">Free &amp; open</dc:rights><dc:subject><rdf:Bag><rdf:li>x</rdf:li></rdf:Bag></dc:subject></rdf:Description></rdf:RDF></x:xmpmeta>"#;
    read_xmp(
        format!("<?xpacket begin=\"\"?>{xmp}<?xpacket end=\"w\"?>").as_bytes(),
        &mut m,
    );
    let rows: Vec<String> = m
        .items()
        .iter()
        .map(|i| format!("{}|{}|{}", i.group, i.tag, i.value))
        .collect();
    assert_eq!(
        rows,
        [
            "XMP|Photoshop City|Paris",
            "XMP|lang|en",
            "XMP|Dublin Core format|image/jpeg",
            "XMP|Dublin Core rights (en)|Free & open",
            // The Bag item is named after the property that owns the Bag
            "XMP|Dublin Core subject|x"
        ]
    );
}

/// Covers: [F-T-06]
// Ported: "ignores malformed XML, DTDs and unknown entities without throwing"
#[test]
fn xmp_ignores_malformed_xml_dtds_and_unknown_entities() {
    let mut m = MetadataCollector::new();
    // Each input is broken in a different way (mismatched tag, DTD, unknown entity, no XML, cut off, bad attribute)
    for bad in [
        "<a><b></a>",
        "<!DOCTYPE a [<!ENTITY x 'y'>]><a>&x;</a>",
        "<a>&nope;</a>",
        "no xml here",
        "<a",
        "<a b=1/>",
    ] {
        read_xmp(bad.as_bytes(), &mut m);
    }
    assert!(m.items().is_empty(), "{:?}", m.items());
}

/// Covers: [F-T-06]
// Ported: "caps XMP output at 256 rows"
#[test]
fn xmp_caps_output_at_256_rows() {
    let mut m = MetadataCollector::new();
    let attrs: Vec<String> = (0..400).map(|i| format!("a{i}=\"v{i}\"")).collect();
    read_xmp(format!("<r {}/>", attrs.join(" ")).as_bytes(), &mut m);
    assert_eq!(m.items().len(), 256);
}

/// Covers: [F-T-06]
// Ported: "reads ICC tag text (desc, text and mluc) and ignores profiles shorter than a header"
#[test]
fn icc_reads_tag_text_and_ignores_short_profiles() {
    let mut m = MetadataCollector::new();
    read_icc(&[0; 100], &mut m);
    assert!(m.items().is_empty());
    let desc = bytes!["desc", be32(0), be32(5), "sRGB\0"];
    let text = bytes!["text", be32(0), "Free\0"];
    let mluc = bytes![
        "mluc",
        be32(0),
        be32(1),
        be32(12),
        "enUS",
        be32(8),
        be32(28),
        utf16be("Hi!!")
    ];
    let header = bytes![be32(0), "lcms", 4, 0x30, 0, 0, "prtr", "CMYK", "Lab ", zeros(104)];
    let tags: [(&str, &Vec<u8>); 3] = [("desc", &desc), ("cprt", &text), ("dmnd", &mluc)];
    let mut offset = 132 + tags.len() * 12;
    let mut table: Vec<u8> = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    // Tag table entries point at data after the table
    for (sig, body) in tags {
        table.extend(bytes![sig, be32(offset as u32), be32(body.len() as u32)]);
        data.extend_from_slice(body);
        offset += body.len();
    }
    let profile = bytes![&header[..128], be32(tags.len() as u32), table, data];
    read_icc(&profile, &mut m);
    let rows: Vec<String> = m
        .items()
        .iter()
        .map(|i| format!("{}={}", i.tag, i.value))
        .collect();
    assert!(
        rows.contains(&"Profile Class=Output device".to_owned()),
        "{rows:?}"
    );
    // Bytes 4, 0x30: 4.3.0
    assert!(rows.contains(&"Profile Version=4.3.0".to_owned()), "{rows:?}");
    assert!(rows.contains(&"Profile Description=sRGB".to_owned()), "{rows:?}");
    assert!(rows.contains(&"Copyright=Free".to_owned()), "{rows:?}");
    assert!(
        rows.contains(&"Device Manufacturer Description=Hi!!".to_owned()),
        "{rows:?}"
    );
}

// ---- media containers ------------------------------------------------------------------------------------------

/// Covers: [F-T-06][FS-15-06]
// Ported: "reads an AVI: main header, two streams and an INFO list"
#[test]
fn avi_reads_header_streams_and_info_list() {
    let rows = rows_of(&avi_with_metadata(), "a.avi");
    // Every expected row must be present
    for line in [
        "File | File Type | AVI",
        "AVI | Frame Rate | 25 fps",
        "AVI | Frame Count | 250",
        "AVI | Duration | 0:10.000",
        "AVI | Maximum Data Rate | 8 Mbps",
        "AVI | Stream Count | 2",
        "AVI | Image Size | 640 x 480",
        "Video Track 1 | Stream Type | Video",
        "Video Track 1 | Codec | H264",
        "Video Track 1 | Frame Rate | 25",
        "Video Track 1 | Duration | 0:10.000",
        "Video Track 1 | Bits Per Pixel | 24",
        "Audio Track 2 | Stream Type | Audio",
        "Audio Track 2 | Rate | 44100",
        "Audio Track 2 | Audio Format | MP3",
        "Audio Track 2 | Channels | 2",
        "Audio Track 2 | Sample Rate | 44100 Hz",
        "Audio Track 2 | Average Bitrate | 128 kbps",
        "AVI Info | Title | My Movie",
        "AVI Info | Software | ShareX",
    ] {
        has(&rows, line);
    }
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "reads an MP4: brands, movie header, track, codec and user data"
#[test]
fn mp4_reads_brands_movie_track_codec_and_user_data() {
    let rows = rows_of(&mp4_with_metadata(), "a.mp4");
    // Every expected row must be present
    for line in [
        "File | File Type | ISO Base Media",
        "File | MIME Type | video/mp4",
        "ISO Base Media | Major Brand | isom",
        "ISO Base Media | Minor Version | 512",
        "ISO Base Media | Compatible Brands | isom, mp41",
        "Movie | Creation Time | 1999-01-24 05:20:00.000 Z",
        "Movie | Modification Time | 1999-01-24 05:21:40.000 Z",
        "Movie | Time Scale | 1000",
        "Movie | Duration | 0:05.500",
        "Movie | Preferred Rate | 1",
        "Movie | Preferred Volume | 1",
        "Track 1 | Track ID | 1",
        "Track 1 | Duration Units | 5500",
        "Track 1 | Image Size | 320 x 240",
        "Track 1 | Rotation | 90°",
        "Track 1 | Media Time Scale | 1000",
        "Track 1 | Media Duration | 0:05.500",
        "Track 1 | Language | eng",
        "Track 1 | Handler Type | Video",
        "Track 1 | Handler Name | VideoHandler",
        "Track 1 | Codec | H.264 / AVC (avc1)",
        "Track 1 | Bit Depth | 24",
        "QuickTime Metadata | Title | Title",
        "QuickTime Metadata | Artist | Ada",
    ] {
        has(&rows, line);
    }
}

/// Builds an ISO box from parts, like the local `box` helpers of the `$TS` tests.
fn item(name: &str, children: &[Vec<u8>]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    // Concatenate the children into the box body
    for c in children {
        body.extend_from_slice(c);
    }
    bytes![be32(8 + body.len() as u32), name, body]
}

/// Covers: [F-T-06]
// Ported: "reads keyed and iTunes style metadata lists (meta/keys/ilst, ©nam, covr)"
#[test]
fn mp4_reads_ilst_metadata_lists() {
    // Keyed and free-form items
    let data_box =
        |kind: u32, value: &[u8]| bytes![be32(16 + value.len() as u32), "data", be32(kind), be32(0), value];
    let ilst = item(
        "ilst",
        &[
            item("\u{a9}nam", &[data_box(1, b"Song")]),
            item("trkn", &[data_box(21, &be32(7))]),
            item("covr", &[data_box(14, &zeros(2000))]),
            item("tmpo", &[data_box(22, &be16(120))]),
        ],
    );
    let meta = item("meta", &[vec![0, 0, 0, 0], ilst]);
    let mp4 = bytes![item("ftyp", &[b"M4A ".to_vec(), be32(0)]), item("moov", &[meta])];
    let rows = rows_of(&mp4, "a.m4a");
    has(&rows, "Metadata | Title | Song");
    has(&rows, "Metadata | Track Number | 7");
    has(&rows, "Metadata | Cover Art | PNG image (2,000 bytes)");
    has(&rows, "Metadata | Tempo | 120");
}

/// Covers: [F-T-06]
// Ported: "a HEIF still shows its ispe image size"
// Deliberate fix of an original bug: ReadTopLevelMeta started at the meta box version/flags, so ispe was never found
#[test]
fn heif_still_shows_its_ispe_image_size() {
    let ispe = item("ispe", &[be32(0), be32(4032), be32(3024)]);
    let heic = bytes![
        item("ftyp", &[b"heic".to_vec(), be32(0), b"mif1".to_vec()]),
        item("meta", &[be32(0), item("iprp", &[item("ipco", &[ispe])])])
    ];
    let rows = rows_of(&heic, "a.heic");
    has(&rows, "File | File Type | HEIF");
    // The ispe box inside iprp/ipco yields the size row
    assert!(rows.iter().any(|r| r.starts_with("Image Properties")), "{rows:?}");
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "reads a WebM: EBML header, segment info, tracks and tags"
#[test]
fn webm_reads_header_info_tracks_and_tags() {
    let rows = rows_of(&webm_with_metadata(), "a.webm");
    // Every expected row must be present
    for line in [
        "File | File Type | Matroska / WebM",
        "EBML | Document Type | webm",
        "EBML | Document Type Version | 4",
        "Matroska Info | Timestamp Scale | 1,000,000 ns",
        "Matroska Info | Duration | 0:06.000",
        "Matroska Info | Title | Clip",
        "Matroska Info | Muxing Application | libwebm",
        "Track 1 | Track Number | 1",
        "Track 1 | Track Type | Video",
        "Track 1 | Codec ID | V_VP9",
        "Track 1 | Name | Main",
        "Track 1 | Image Size | 640 x 360",
        "Matroska Tags | ARTIST | Ada",
    ] {
        has(&rows, line);
    }
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "reads a WMV: header counts, file properties, video stream and content description"
#[test]
fn wmv_reads_header_properties_stream_and_content() {
    let rows = rows_of(&wmv_with_metadata(), "a.wmv");
    // Every expected row must be present
    for line in [
        "File | File Type | ASF / Windows Media",
        "ASF | Header Object Count | 3",
        "ASF | Declared File Size | 1,000,000 bytes",
        "ASF | Data Packet Count | 10",
        "ASF | Creation Time | 2024-03-09 13:45:30.000 Z",
        "ASF | Duration | 0:04.000",
        "ASF | Preroll | 1000 ms",
        "ASF | Broadcast | No",
        "ASF | Seekable | Yes",
        "ASF | Maximum Bitrate | 128 kbps",
        "Video Track 1 | Stream Type | Video",
        "Video Track 1 | Image Size | 320 x 240",
        "Video Track 1 | Bits Per Pixel | 24",
        "Video Track 1 | Codec | WMV3",
        "ASF Metadata | Title | Song",
        "ASF Metadata | Author | Ada",
    ] {
        has(&rows, line);
    }
}

/// Covers: [F-T-06]
// Ported: "shows only the file rows for unknown content and for truncated containers"
#[test]
fn unknown_content_and_truncated_containers_show_only_what_is_readable() {
    let unknown = rows_of(&[1, 2, 3, 4, 5], "x.bin");
    let tags: Vec<&str> = unknown.iter().filter_map(|r| r.split(" | ").nth(1)).collect();
    assert_eq!(
        tags,
        [
            "File Name",
            "File Size",
            "File Type",
            "File Type Extension",
            "MIME Type"
        ]
    );
    has(&unknown, "File | File Type | Unknown");
    // Cutting every container at an awkward place must never panic
    let cases = [
        ("a.mp4", mp4_with_metadata()),
        ("a.webm", webm_with_metadata()),
        ("a.wmv", wmv_with_metadata()),
        ("a.avi", avi_with_metadata()),
        ("a.webp", webp_with_metadata()),
    ];
    // Every fixture
    for (name, data) in cases {
        // Several cut points
        for cut in [5, 13, 31, 47, data.len() / 2, data.len() - 3] {
            assert!(!rows_of(&data[..cut], name).is_empty(), "{name} cut at {cut}");
        }
    }
}

/// Covers: [F-T-06]
// Ported: "reads file system times with their zone offset"
#[test]
fn file_system_times_carry_their_zone_offset() {
    // Created and modified times with the local offset
    let info = MetadataFileInfo {
        name: "x".into(),
        extension: String::new(),
        created_ms: Some(utc_ms(2024, 1, 2, 3, 4, 5, 0)),
        modified_ms: Some(utc_ms(2024, 1, 2, 3, 4, 6, 0)),
        offset_minutes: 60,
    };
    let values = read_metadata(&bytes_source(&[1, 2]), &info, None).unwrap();
    let created = values
        .iter()
        .find(|v| v.tag == "Created")
        .map(|v| v.value.as_str());
    assert_eq!(created, Some("2024-01-02 04:04:05.000 +01:00"));
    assert_eq!(
        values
            .iter()
            .find(|v| v.tag == "Modified")
            .map(|v| v.group.as_str()),
        Some("File System")
    );
}

/// Covers: [F-T-06]
// Ported: "stops when the caller aborts"
#[test]
fn reading_stops_when_the_caller_aborts() {
    let aborted = std::sync::atomic::AtomicBool::new(true);
    let info = MetadataFileInfo {
        name: "a.png".into(),
        extension: ".png".into(),
        created_ms: None,
        modified_ms: None,
        offset_minutes: 0,
    };
    let result = read_metadata(&bytes_source(&png_with_metadata()), &info, Some(&aborted));
    assert!(result.unwrap_err().to_string().contains("cancelled"));
}

/// Keeps `MetadataInput` public conversions exercised: text, integers, floats and dates all become rows.
/// Covers: [F-T-06]
#[test]
fn collector_accepts_every_input_kind() {
    // Text, numbers, booleans and byte counts
    let mut m = MetadataCollector::new();
    m.add_opt("G", "t", Some(MetadataInput::Text("x".into())));
    m.add_opt("G", "i", Some(MetadataInput::Int(-7)));
    m.add_opt("G", "f", Some(MetadataInput::Float(1.5)));
    let rows = tag_value_rows(&m);
    assert_eq!(rows, ["t|x", "i|-7", "f|1.5"]);
}
