//! Byte builders for the synthetic metadata fixtures, ported from `$TS packages/core/test/metadata/builders.ts`.
//! Every fixture is assembled from the format's published layout, so a test shows which bytes produce which row.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use sx_metadata::{MetadataFileInfo, bytes_source, read_metadata};

/// Anything that can be appended to a fixture: single bytes, byte lists and ASCII text.
pub trait Part {
    /// Appends this part's bytes.
    fn put(&self, out: &mut Vec<u8>);
}
impl Part for i32 {
    fn put(&self, out: &mut Vec<u8>) {
        // A number literal is one byte (low 8 bits), like the `$TS` builder.
        out.push((*self & 0xff) as u8);
    }
}
impl Part for u8 {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(*self);
    }
}
impl Part for &str {
    fn put(&self, out: &mut Vec<u8>) {
        // Text is Latin-1: one byte per char, like `charCodeAt(0) & 0xff`.
        out.extend(self.chars().map(|c| (c as u32 & 0xff) as u8));
    }
}
impl Part for Vec<u8> {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }
}
impl Part for &[u8] {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }
}
impl<const N: usize> Part for [u8; N] {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }
}
impl<const N: usize> Part for &[u8; N] {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(*self);
    }
}

/// Flattens numbers, byte lists and ASCII strings into one buffer.
macro_rules! bytes {
    ($($p:expr),* $(,)?) => {{
        let mut out: Vec<u8> = Vec::new();
        $( $crate::common::Part::put(&$p, &mut out); )*
        out
    }};
}

pub fn be16(n: u32) -> Vec<u8> {
    vec![(n >> 8) as u8, n as u8]
}
pub fn be32(n: u32) -> Vec<u8> {
    n.to_be_bytes().to_vec()
}
pub fn be64(n: u64) -> Vec<u8> {
    n.to_be_bytes().to_vec()
}
pub fn le16(n: u32) -> Vec<u8> {
    vec![n as u8, (n >> 8) as u8]
}
pub fn le32(n: u32) -> Vec<u8> {
    n.to_le_bytes().to_vec()
}
pub fn le64(n: u64) -> Vec<u8> {
    n.to_le_bytes().to_vec()
}
pub fn zeros(n: usize) -> Vec<u8> {
    vec![0; n]
}
pub fn utf16le(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect()
}
pub fn utf16be(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|c| c.to_be_bytes()).collect()
}

/// Reads all rows of `data` as `Group | Tag | Value` lines.
pub fn rows_of(data: &[u8], name: &str) -> Vec<String> {
    let extension = name.rfind('.').map(|i| name[i..].to_owned()).unwrap_or_default();
    let info = MetadataFileInfo {
        name: name.to_owned(),
        extension,
        created_ms: None,
        modified_ms: None,
        offset_minutes: 0,
    };
    read_metadata(&bytes_source(data), &info, None)
        .unwrap()
        .iter()
        .map(|v| format!("{} | {} | {}", v.group, v.tag, v.value))
        .collect()
}

/// Asserts that `rows` contains exactly `line`.
pub fn has(rows: &[String], line: &str) {
    assert!(
        rows.iter().any(|r| r == line),
        "missing row {line:?} in {rows:#?}"
    );
}

/// Epoch milliseconds of a UTC calendar time (`Date.UTC` with a 1-based month).
pub fn utc_ms(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, ms: i64) -> i64 {
    // Days since 1970-01-01 by the civil-from-days algorithm.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    ((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + ms
}

// ---- TIFF / EXIF -----------------------------------------------------------------------------------------------

/// A little-endian EXIF block: Make, Orientation, an EXIF IFD (exposure, f-number, ISO) and a GPS IFD.
pub fn exif_block() -> Vec<u8> {
    bytes![
        "II",
        le16(42),
        le32(8),
        // IFD0 at 8: 4 entries, data from 62
        le16(4),
        le16(0x010f),
        le16(2),
        le32(6),
        le32(62),
        le16(0x0112),
        le16(3),
        le32(1),
        le16(6),
        le16(0),
        le16(0x8769),
        le16(4),
        le32(1),
        le32(68),
        le16(0x8825),
        le16(4),
        le32(1),
        le32(126),
        le32(0),
        "Canon\0",
        // EXIF IFD at 68: 3 entries, data from 110
        le16(3),
        le16(0x829a),
        le16(5),
        le32(1),
        le32(110),
        le16(0x829d),
        le16(5),
        le32(1),
        le32(118),
        le16(0x8827),
        le16(3),
        le32(1),
        le16(400),
        le16(0),
        le32(0),
        le32(1),
        le32(100),
        le32(28),
        le32(10),
        // GPS IFD at 126: 4 entries, data from 180
        le16(4),
        le16(0x0001),
        le16(2),
        le32(2),
        "N\0\0\0",
        le16(0x0002),
        le16(5),
        le32(3),
        le32(180),
        le16(0x0003),
        le16(2),
        le32(2),
        "E\0\0\0",
        le16(0x0004),
        le16(5),
        le32(3),
        le32(204),
        le32(0),
        le32(37),
        le32(1),
        le32(25),
        le32(1),
        le32(30),
        le32(1),
        le32(122),
        le32(1),
        le32(5),
        le32(1),
        le32(0),
        le32(1),
    ]
}

// ---- JPEG ------------------------------------------------------------------------------------------------------

pub fn jpeg_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    bytes![0xff, marker, be16(payload.len() as u32 + 2), payload]
}

pub const XMP_PACKET: &str = r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:CreatorTool="ShareX Test"><dc:title><rdf:Alt><rdf:li xml:lang="x-default">Hello XMP</rdf:li></rdf:Alt></dc:title><dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#;

/// JFIF + EXIF + XMP + Photoshop IPTC + comment + a 40x30 baseline frame + scan + EOI.
pub fn jpeg_with_metadata() -> Vec<u8> {
    // Segments: IPTC, XMP, ICC, JFIF, Adobe and EXIF
    let iptc = bytes![
        0x1c,
        2,
        5,
        be16(5),
        "Title",
        0x1c,
        2,
        25,
        be16(3),
        "key",
        0x1c,
        3,
        5,
        be16(1),
        "x"
    ];
    // Pad to an even length
    let pad: Vec<u8> = if iptc.len() % 2 == 1 { vec![0] } else { vec![] };
    let photoshop = bytes![
        "Photoshop 3.0\0",
        "8BIM",
        be16(0x0404),
        0,
        0,
        be32(iptc.len() as u32),
        iptc,
        pad
    ];
    bytes![
        0xff,
        0xd8,
        jpeg_segment(0xe0, &bytes!["JFIF\0", 1, 2, 1, be16(72), be16(72), 0, 0]),
        jpeg_segment(0xe1, &bytes!["Exif\0\0", exif_block()]),
        jpeg_segment(0xe1, &bytes!["http://ns.adobe.com/xap/1.0/\0", XMP_PACKET]),
        jpeg_segment(0xed, &photoshop),
        jpeg_segment(0xee, &bytes!["Adobe", be16(100), be16(0), be16(0), 1]),
        jpeg_segment(0xfe, &bytes!["a comment"]),
        jpeg_segment(
            0xc0,
            &bytes![8, be16(30), be16(40), 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]
        ),
        jpeg_segment(0xda, &bytes![3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]),
        0x12,
        0x34,
        0xff,
        0xd9,
    ]
}

// ---- PNG -------------------------------------------------------------------------------------------------------

pub fn png_chunk(kind: &str, data: &[u8]) -> Vec<u8> {
    bytes![be32(data.len() as u32), kind, data, 0, 0, 0, 0]
}

pub fn png_signature() -> Vec<u8> {
    vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
}

pub fn png_with_metadata() -> Vec<u8> {
    let ztxt = miniz_oxide::deflate::compress_to_vec_zlib(b"compressed text", 6);
    bytes![
        png_signature(),
        png_chunk("IHDR", &bytes![be32(64), be32(48), 8, 6, 0, 0, 0]),
        png_chunk("pHYs", &bytes![be32(2835), be32(2835), 1]),
        png_chunk("gAMA", &bytes![be32(45455)]),
        png_chunk("sRGB", &bytes![0]),
        png_chunk("tIME", &bytes![be16(2024), 3, 9, 13, 45, 30]),
        png_chunk("tEXt", &bytes!["Software\0ShareX"]),
        png_chunk("zTXt", &bytes!["Comment\0", 0, ztxt]),
        png_chunk(
            "iTXt",
            &bytes!["Title\0", 0, 0, "de\0", "Titel\0", "Grüße".as_bytes()]
        ),
        png_chunk("eXIf", &exif_block()),
        png_chunk("IDAT", &bytes![1, 2, 3, 4]),
        png_chunk("IEND", &[]),
    ]
}

// ---- GIF -------------------------------------------------------------------------------------------------------

pub fn gif_with_metadata() -> Vec<u8> {
    bytes![
        "GIF89a",
        le16(16),
        le16(8),
        0x80 | 0x70,
        0,
        0,
        0,
        0,
        0,
        255,
        255,
        255,
        0x21,
        0xff,
        11,
        "NETSCAPE2.0",
        3,
        1,
        le16(0),
        0,
        0x21,
        0xf9,
        4,
        0,
        le16(10),
        0,
        0,
        0x2c,
        le16(0),
        le16(0),
        le16(16),
        le16(8),
        0,
        2,
        2,
        0x44,
        0x01,
        0,
        0x21,
        0xfe,
        5,
        "hello",
        0,
        0x21,
        0xf9,
        4,
        0,
        le16(20),
        0,
        0,
        0x2c,
        le16(0),
        le16(0),
        le16(16),
        le16(8),
        0,
        2,
        2,
        0x44,
        0x01,
        0,
        0x3b,
    ]
}

// ---- RIFF ------------------------------------------------------------------------------------------------------

pub fn riff_chunk(id: &str, data: &[u8]) -> Vec<u8> {
    // RIFF chunks are padded to even length
    let pad: Vec<u8> = if data.len() % 2 == 1 { vec![0] } else { vec![] };
    bytes![id, le32(data.len() as u32), data, pad]
}

pub fn riff(form: &str, chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = bytes![form];
    // Append every chunk after the form type
    for c in chunks {
        body.extend_from_slice(c);
    }
    bytes!["RIFF", le32(body.len() as u32), body]
}

/// Extended WebP (VP8X) with EXIF and XMP, lossless 100x50 image.
pub fn webp_with_metadata() -> Vec<u8> {
    riff(
        "WEBP",
        &[
            riff_chunk("VP8X", &bytes![0x08 | 0x04, 0, 0, 0, le16(99), 0, le16(49), 0]),
            riff_chunk("VP8L", &bytes![0x2f, 99, 0x40, 12, 0]),
            riff_chunk("EXIF", &bytes!["Exif\0\0", exif_block()]),
            riff_chunk("XMP ", XMP_PACKET.as_bytes()),
        ],
    )
}

fn riff_list(kind: &str, chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = bytes![kind];
    // Append every child chunk after the list type
    for c in chunks {
        body.extend_from_slice(c);
    }
    riff_chunk("LIST", &body)
}

/// AVI with a main header, one video stream, one audio stream and an INFO list.
pub fn avi_with_metadata() -> Vec<u8> {
    // Header list, stream list and an INFO list
    let avih = bytes![
        le32(40000),
        le32(1_000_000),
        le32(0),
        le32(0),
        le32(250),
        le32(0),
        le32(2),
        le32(0),
        le32(640),
        le32(480),
        zeros(16)
    ];
    let strh_video = bytes![
        "vids",
        "H264",
        le32(0),
        le16(0),
        le16(0),
        le32(0),
        le32(1),
        le32(25),
        le32(0),
        le32(250),
        le32(0),
        le32(0),
        le32(0),
        zeros(8)
    ];
    let strf_video = bytes![
        le32(40),
        le32(640),
        le32(480),
        le16(1),
        le16(24),
        "H264",
        zeros(20)
    ];
    let strh_audio = bytes![
        "auds",
        le32(0),
        le32(0),
        le16(0),
        le16(0),
        le32(0),
        le32(1),
        le32(44100),
        le32(0),
        le32(441000),
        le32(0),
        le32(0),
        le32(4),
        zeros(8)
    ];
    let strf_audio = bytes![le16(0x55), le16(2), le32(44100), le32(16000), le16(4), le16(16)];
    riff(
        "AVI ",
        &[
            riff_list(
                "hdrl",
                &[
                    riff_chunk("avih", &avih),
                    riff_list(
                        "strl",
                        &[riff_chunk("strh", &strh_video), riff_chunk("strf", &strf_video)],
                    ),
                    riff_list(
                        "strl",
                        &[riff_chunk("strh", &strh_audio), riff_chunk("strf", &strf_audio)],
                    ),
                ],
            ),
            riff_list(
                "INFO",
                &[
                    riff_chunk("INAM", &bytes!["My Movie\0"]),
                    riff_chunk("ISFT", &bytes!["ShareX\0"]),
                ],
            ),
            riff_chunk("JUNK", &zeros(4)),
        ],
    )
}

// ---- ISO base media --------------------------------------------------------------------------------------------

pub fn iso_box(kind: &str, payload: &[u8]) -> Vec<u8> {
    bytes![be32(payload.len() as u32 + 8), kind, payload]
}

/// An MP4 with ftyp, a movie header, one video track (avc1, 320x240, rotated 90 degrees) and title/artist user data.
pub fn mp4_with_metadata() -> Vec<u8> {
    // ftyp, moov (movie header, track, user data)
    let mvhd = bytes![
        0,
        0,
        0,
        0,
        be32(3_000_000_000),
        be32(3_000_000_100),
        be32(1000),
        be32(5500),
        be32(0x0001_0000),
        be16(0x0100),
        zeros(10),
        zeros(36)
    ];
    let matrix = bytes![
        be32(0),
        be32(0x0001_0000),
        be32(0),
        be32(0xffff_0000),
        be32(0),
        be32(0),
        be32(0),
        be32(0),
        be32(0x4000_0000)
    ];
    let tkhd = bytes![
        0,
        0,
        0,
        7,
        be32(0),
        be32(0),
        be32(1),
        be32(0),
        be32(5500),
        zeros(8),
        be16(0),
        be16(0),
        be16(0),
        be16(0),
        matrix,
        be32(320 * 65536),
        be32(240 * 65536)
    ];
    let mdhd = bytes![
        0,
        0,
        0,
        0,
        be32(0),
        be32(0),
        be32(1000),
        be32(5500),
        be16(0x15c7),
        be16(0)
    ];
    let hdlr = bytes![0, 0, 0, 0, be32(0), "vide", zeros(12), "VideoHandler\0"];
    let avc1 = iso_box(
        "avc1",
        &bytes![
            zeros(6),
            be16(1),
            zeros(16),
            be16(320),
            be16(240),
            be32(0x0048_0000),
            be32(0x0048_0000),
            be32(0),
            be16(1),
            zeros(32),
            be16(24),
            be16(0xffff)
        ],
    );
    let stsd = iso_box("stsd", &bytes![0, 0, 0, 0, be32(1), avc1]);
    let minf = iso_box("minf", &iso_box("stbl", &stsd));
    let udta = iso_box(
        "udta",
        &bytes![
            iso_box("\u{a9}nam", &bytes![be16(5), be16(0), "Title"]),
            iso_box("\u{a9}ART", &bytes![be16(3), be16(0), "Ada"])
        ],
    );
    let mdia = iso_box(
        "mdia",
        &bytes![iso_box("mdhd", &mdhd), iso_box("hdlr", &hdlr), minf],
    );
    let trak = iso_box("trak", &bytes![iso_box("tkhd", &tkhd), mdia]);
    bytes![
        iso_box("ftyp", &bytes!["isom", be32(512), "isom", "mp41"]),
        iso_box("moov", &bytes![iso_box("mvhd", &mvhd), trak, udta]),
        iso_box("mdat", &zeros(8)),
    ]
}

// ---- Matroska --------------------------------------------------------------------------------------------------

/// EBML element with a one-byte size (payload under 127 bytes) or an eight-byte size when `wide`.
pub fn ebml(id: u32, payload: &[u8], wide: bool) -> Vec<u8> {
    // The id keeps its leading zero bytes trimmed
    let id_bytes = if id > 0xff_ffff {
        be32(id)
    } else if id > 0xffff {
        vec![(id >> 16) as u8, (id >> 8) as u8, id as u8]
    } else if id > 0xff {
        be16(id)
    } else {
        vec![id as u8]
    };
    // Wide sizes use an 8-byte vint
    let size = if wide {
        bytes![0x01, 0, 0, 0, be32(payload.len() as u32)]
    } else {
        vec![0x80 | payload.len() as u8]
    };
    bytes![id_bytes, size, payload]
}

pub fn webm_with_metadata() -> Vec<u8> {
    // EBML header, then a segment with info, tracks and tags
    let e = |id: u32, p: &[u8]| ebml(id, p, false);
    let header = e(0x1a45_dfa3, &bytes![e(0x4282, b"webm"), e(0x4287, &[4])]);
    let info = e(
        0x1549_a966,
        &bytes![
            e(0x2a_d7b1, &be32(1_000_000)),
            e(0x4489, &be32(0x45bb_8000)),
            e(0x7ba9, b"Clip"),
            e(0x4d80, b"libwebm")
        ],
    );
    let video = e(0xe0, &bytes![e(0xb0, &be16(640)), e(0xba, &be16(360))]);
    let track = e(
        0xae,
        &bytes![
            e(0xd7, &[1]),
            e(0x83, &[1]),
            e(0x86, b"V_VP9"),
            e(0x536e, b"Main"),
            video
        ],
    );
    let tracks = e(0x1654_ae6b, &track);
    let tags = e(
        0x1254_c367,
        &e(
            0x7373,
            &e(0x67c8, &bytes![e(0x45a3, b"ARTIST"), e(0x4487, b"Ada")]),
        ),
    );
    bytes![header, ebml(0x1853_8067, &bytes![info, tracks, tags], true)]
}

// ---- ASF -------------------------------------------------------------------------------------------------------

/// A GUID in its on-disk form: the first three groups are little-endian.
pub fn guid(text: &str) -> Vec<u8> {
    // Mixed-endian layout: the first three groups are little-endian
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    let raw: Vec<u8> = (0..16)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let mut out: Vec<u8> = raw[..4].iter().rev().copied().collect();
    out.extend(raw[4..6].iter().rev());
    out.extend(raw[6..8].iter().rev());
    out.extend(&raw[8..]);
    out
}

pub fn asf_object(id: &str, payload: &[u8]) -> Vec<u8> {
    bytes![guid(id), le64(payload.len() as u64 + 24), payload]
}

/// WMV with file properties (5 s, 1 s preroll, created 2024-03-09 13:45:30 UTC), a video stream and title/author.
pub fn wmv_with_metadata() -> Vec<u8> {
    let file_props = bytes![
        zeros(16),
        le64(1_000_000),
        le64(133_544_655_300_000_000),
        le64(10),
        le64(50_000_000),
        le64(0),
        le64(1000),
        le32(2),
        le32(1500),
        le32(1500),
        le32(128_000)
    ];
    let video_format = bytes![
        le32(320),
        le32(240),
        2,
        le16(40),
        le32(40),
        le32(320),
        le32(240),
        le16(1),
        le16(24),
        "WMV3",
        zeros(20)
    ];
    let stream_props = bytes![
        guid("BC19EFC0-5B4D-11CF-A8FD-00805F5C442B"),
        zeros(16),
        le64(0),
        le32(video_format.len() as u32),
        le32(0),
        le16(1),
        le32(0),
        video_format
    ];
    let title = utf16le("Song\0");
    let author = utf16le("Ada\0");
    let content = bytes![
        le16(title.len() as u32),
        le16(author.len() as u32),
        le16(0),
        le16(0),
        le16(0),
        title,
        author
    ];
    let objects = [
        asf_object("8CABDCA1-A947-11CF-8EE4-00C00C205365", &file_props),
        asf_object("B7DC0791-A9B7-11CF-8EE6-00C00C205365", &stream_props),
        asf_object("75B22633-668E-11CF-A6D9-00AA0062CE6C", &content),
    ];
    let total: usize = 30 + objects.iter().map(Vec::len).sum::<usize>();
    let mut out = bytes![
        guid("75B22630-668E-11CF-A6D9-00AA0062CE6C"),
        le64(total as u64),
        le32(objects.len() as u32),
        1,
        2
    ];
    // Append every object after the 30-byte header
    for o in &objects {
        out.extend_from_slice(o);
    }
    out
}
