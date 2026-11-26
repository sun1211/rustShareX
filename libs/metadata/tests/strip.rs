//! Ported from `$TS packages/core/test/metadata/strip.test.ts` (card R2-12): the strip planners of JPEG, PNG, GIF,
//! WebP, AVI, MP4, WebM and WMV, checked by reading the stripped file back with the reader.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[macro_use]
mod common;

use common::*;
use std::sync::atomic::AtomicBool;
use sx_metadata::{
    Patch, StripError, StripOutcome, apply_patches, bytes_source, plan_strip_metadata, strip_gif, strip_jpeg,
    strip_png,
};

/// Plans, applies (rewrite or patches) and returns the resulting file, or `None` when nothing changed.
fn strip(data: &[u8], name: &str) -> Option<Vec<u8>> {
    let extension = &name[name.rfind('.').unwrap()..];
    match plan_strip_metadata(&bytes_source(data), extension, None).unwrap() {
        StripOutcome::Rewrite { output } => output,
        StripOutcome::Patch { patches } => Some(apply_patches(data, &patches)),
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn message(e: StripError) -> String {
    e.to_string()
}

// ---- stripping images ------------------------------------------------------------------------------------------

/// Covers: [F-T-06][FS-15-06]
// Ported: "JPEG: removes EXIF/XMP (APP1), IPTC (APP13) and comments, keeps JFIF, Adobe and pixels"
#[test]
fn jpeg_removes_exif_xmp_iptc_and_comments() {
    let original = jpeg_with_metadata();
    let stripped = strip(&original, "a.jpg").unwrap();
    let rows = rows_of(&stripped, "a.jpg");
    assert!(!rows.iter().any(|r| r.starts_with("EXIF |")
        || r.starts_with("GPS |")
        || r.starts_with("XMP |")
        || r.starts_with("IPTC |")));
    assert!(!rows.contains(&"JPEG | Comment | a comment".to_owned()));
    has(&rows, "JFIF | JFIF Version | 1.02");
    has(&rows, "Adobe | Color Transform | YCbCr");
    has(&rows, "JPEG | Image Size | 40 x 30");
    // Scan data and EOI are byte for byte the original's tail
    assert_eq!(&stripped[stripped.len() - 4..], [0x12, 0x34, 0xff, 0xd9]);
    assert!(stripped.len() < original.len());
}

/// Covers: [F-T-06]
// Ported: "JPEG: bytes after EOI survive a rewrite"
// Deliberate fix of an original bug: bytes behind the EOI marker were dropped by a rewrite
#[test]
fn jpeg_bytes_after_eoi_survive_a_rewrite() {
    // An APP1 segment (to be removed), EOI, then trailing bytes
    let with_trailer = bytes![
        0xff,
        0xd8,
        jpeg_segment(0xe1, &bytes!["Exif\0\0"]),
        0xff,
        0xd9,
        1,
        2,
        3
    ];
    // The segment is gone, the marker and the trailer are kept
    assert_eq!(
        strip_jpeg(&with_trailer).unwrap(),
        Some(bytes![0xff, 0xd8, 0xff, 0xd9, 1, 2, 3])
    );
}

/// Covers: [F-T-06]
// Ported: "JPEG: a file without metadata is left alone (undefined)"
#[test]
fn jpeg_without_metadata_is_left_alone() {
    let clean = bytes![
        0xff,
        0xd8,
        jpeg_segment(0xe0, &bytes!["JFIF\0", 1, 1, 0, le16(1), le16(1), 0, 0]),
        0xff,
        0xd9
    ];
    assert_eq!(strip_jpeg(&clean).unwrap(), None);
}

/// Covers: [F-T-06]
// Ported: "JPEG: copies restart/TEM markers and rejects corrupt files"
#[test]
fn jpeg_copies_restart_markers_and_rejects_corrupt_files() {
    // Restart markers survive; broken segments error
    let with_comment = bytes![
        0xff,
        0xd8,
        0xff,
        0x01,
        jpeg_segment(0xfe, b"x"),
        0xff,
        0xd0,
        0xff,
        0xd9
    ];
    assert_eq!(
        strip_jpeg(&with_comment).unwrap(),
        Some(bytes![0xff, 0xd8, 0xff, 0x01, 0xff, 0xd0, 0xff, 0xd9])
    );
    assert!(strip_jpeg(&[1, 2, 3]).is_err());
    assert_eq!(
        message(strip_jpeg(&bytes![0xff, 0xd8, 0xff, 0xe1, 0xff, 0xff, 1]).unwrap_err()),
        "Invalid JPEG segment length."
    );
    assert_eq!(
        message(strip_jpeg(&bytes![0xff, 0xd8, jpeg_segment(0xe0, b"JFIF\0")]).unwrap_err()),
        "JPEG end marker was not found."
    );
    assert!(strip_jpeg(&bytes![0xff, 0xd8, 0xff, 0xe0, 0]).is_err());
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "PNG: removes text, EXIF and time chunks, keeps header, resolution, gamma and pixels"
#[test]
fn png_removes_text_exif_and_time_chunks() {
    // The metadata chunks are dropped, image chunks kept
    let stripped = strip(&png_with_metadata(), "a.png").unwrap();
    let rows = rows_of(&stripped, "a.png");
    assert!(
        !rows
            .iter()
            .any(|r| r.starts_with("PNG Text") || r.starts_with("EXIF") || r.contains("Modification Time"))
    );
    has(&rows, "PNG | Image Size | 64 x 48");
    has(&rows, "PNG | Gamma | 0.45455");
    has(&rows, "PNG | Resolution | 72.01 x 72.01 DPI");
    assert!(contains_bytes(&stripped, b"IDAT"));
}

/// Covers: [F-T-06]
// Ported: "PNG: a clean file is unchanged; bad signatures and truncated chunks are rejected"
#[test]
fn png_clean_file_is_unchanged_and_corrupt_files_are_rejected() {
    // Nothing to remove gives no output; bad files error
    let ihdr = png_chunk("IHDR", &bytes![be32(1), be32(1), 8, 0, 0, 0, 0]);
    let clean = bytes![png_signature(), ihdr, png_chunk("IEND", &[])];
    assert_eq!(strip_png(&clean).unwrap(), None);
    assert_eq!(
        message(strip_png(&[1, 2, 3, 4, 5, 6, 7, 8, 9]).unwrap_err()),
        "Invalid PNG header."
    );
    assert_eq!(
        message(strip_png(&bytes![png_signature(), be32(9999), "tEXt", zeros(8)]).unwrap_err()),
        "Invalid PNG chunk length."
    );
    assert_eq!(
        message(strip_png(&bytes![png_signature(), ihdr]).unwrap_err()),
        "PNG end chunk was not found."
    );
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "GIF: removes the comment, keeps loop count, frames and delays"
#[test]
fn gif_removes_the_comment_and_keeps_frames() {
    // The comment extension is dropped
    let stripped = strip(&gif_with_metadata(), "a.gif").unwrap();
    let rows = rows_of(&stripped, "a.gif");
    assert!(!rows.iter().any(|r| r.contains("GIF | Comment")));
    has(&rows, "GIF | Animation Loop Count | Infinite");
    has(&rows, "GIF | Frame Count | 2");
    has(&rows, "GIF | Duration | 0:00.300");
}

/// Covers: [F-T-06]
// Ported: "GIF: drops an XMP application extension and plain-text blocks, rejects broken files"
#[test]
fn gif_drops_xmp_and_plain_text_and_rejects_broken_files() {
    // XMP and plain-text extensions go; broken files error
    let gif = |blocks: &[Vec<u8>]| {
        let mut out = bytes!["GIF89a", le16(1), le16(1), 0, 0, 0];
        // Append each block before the trailer
        for b in blocks {
            out.extend_from_slice(b);
        }
        out.push(0x3b);
        out
    };
    let xmp = bytes![0x21, 0xff, 11, "XMP DataXMP", 3, 1, 2, 3, 0];
    let plain = bytes![0x21, 0x01, 12, zeros(12), 2, 0x41, 0x42, 0];
    let kept = bytes![0x21, 0xf9, 4, 0, 0, 0, 0, 0];
    assert_eq!(
        strip_gif(&gif(&[kept.clone(), xmp, plain])).unwrap(),
        Some(gif(std::slice::from_ref(&kept)))
    );
    assert_eq!(strip_gif(&gif(&[kept])).unwrap(), None);
    assert_eq!(
        message(strip_gif(&bytes!["GIF90a", zeros(20)]).unwrap_err()),
        "Invalid GIF header."
    );
    assert_eq!(
        message(strip_gif(&bytes!["GIF89a", le16(1), le16(1), 0, 0, 0, 0x99, 0x3b]).unwrap_err()),
        "Invalid GIF block."
    );
    assert_eq!(
        message(strip_gif(&bytes!["GIF89a", le16(1), le16(1), 0, 0, 0]).unwrap_err()),
        "GIF trailer was not found."
    );
    assert!(strip_gif(&bytes!["GIF89a"]).is_err());
}

// ---- stripping media containers in place -----------------------------------------------------------------------

/// Covers: [F-T-06][FS-15-06]
// Ported: "WebP: EXIF and XMP chunks become JUNK, the feature flags are cleared, the size stays"
#[test]
fn webp_exif_and_xmp_become_junk() {
    let original = webp_with_metadata();
    let stripped = strip(&original, "a.webp").unwrap();
    assert_eq!(stripped.len(), original.len());
    let rows = rows_of(&stripped, "a.webp");
    assert!(!rows.iter().any(|r| r.starts_with("EXIF") || r.starts_with("XMP")));
    has(&rows, "WebP | Image Size | 100 x 50");
    // Flags 0x0C cleared: the Features row is empty and therefore absent
    assert!(!rows.iter().any(|r| r.contains("Features")));
    assert!(contains_bytes(&stripped, b"JUNK"));
}

/// Covers: [F-T-06]
// Ported: "WebP: nothing to strip gives no patches; a chunk past the end is corrupt"
#[test]
fn webp_nothing_to_strip_and_corrupt_chunk() {
    // A clean file is unchanged; a bad chunk errors
    let plain = bytes![
        "RIFF",
        le16(0),
        0,
        0,
        "WEBP",
        "VP8L",
        5,
        0,
        0,
        0,
        0x2f,
        99,
        0x40,
        12,
        0,
        0
    ];
    let outcome = plan_strip_metadata(&bytes_source(&plain), ".webp", None).unwrap();
    assert_eq!(outcome, StripOutcome::Patch { patches: vec![] });
    let corrupt = bytes!["RIFF", 0, 0, 0, 0, "WEBP", "EXIF", 255, 255, 0, 0, 1];
    let err = plan_strip_metadata(&bytes_source(&corrupt), ".webp", None).unwrap_err();
    assert_eq!(message(err), "Invalid WebP chunk length.");
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "AVI: the INFO list becomes JUNK"
#[test]
fn avi_info_list_becomes_junk() {
    // The INFO list is patched into a JUNK chunk
    let original = avi_with_metadata();
    let stripped = strip(&original, "a.avi").unwrap();
    let rows = rows_of(&stripped, "a.avi");
    assert_eq!(stripped.len(), original.len());
    assert!(!rows.iter().any(|r| r.starts_with("AVI Info")));
    has(&rows, "AVI | Frame Count | 250");
    has(&rows, "Video Track 1 | Codec | H264");
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "MP4: the user data box becomes a free box"
#[test]
fn mp4_user_data_becomes_a_free_box() {
    // The udta box is patched into a free box
    let original = mp4_with_metadata();
    let stripped = strip(&original, "a.mp4").unwrap();
    let rows = rows_of(&stripped, "a.mp4");
    assert_eq!(stripped.len(), original.len());
    assert!(!rows.iter().any(|r| r.starts_with("QuickTime Metadata")));
    has(&rows, "Movie | Duration | 0:05.500");
    has(&rows, "Track 1 | Codec | H.264 / AVC (avc1)");
    assert!(contains_bytes(&stripped, b"free"));
}

/// Covers: [F-T-06]
// Ported: "MP4: HEIC stills are not stripped; unknown formats throw"
#[test]
fn heic_and_unknown_formats_are_not_stripped() {
    // Unsupported formats report an error
    let heic = bytes![be32(16), "ftypheic", zeros(8)];
    let err = plan_strip_metadata(&bytes_source(&heic), ".heic", None).unwrap_err();
    assert!(message(err).contains("not supported for .heic"));
    let bmp = bytes!["BM", zeros(60)];
    assert!(matches!(
        plan_strip_metadata(&bytes_source(&bmp), ".bmp", None),
        Err(StripError::Unsupported(_))
    ));
    let err = plan_strip_metadata(&bytes_source(&[1, 2, 3]), ".bin", None).unwrap_err();
    assert!(message(err).contains("not supported"));
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "WebM: tags, title, apps and track names become EBML Void elements of the same size"
#[test]
fn webm_metadata_becomes_void_elements() {
    let original = webm_with_metadata();
    let stripped = strip(&original, "a.webm").unwrap();
    let rows = rows_of(&stripped, "a.webm");
    assert_eq!(stripped.len(), original.len());
    assert!(!rows.iter().any(|r| r.starts_with("Matroska Tags")));
    // Every removed row must be gone
    for gone in [
        "Matroska Info | Title | Clip",
        "Matroska Info | Muxing Application | libwebm",
        "Track 1 | Name | Main",
    ] {
        assert!(!rows.contains(&gone.to_owned()), "{gone} survived");
    }
    // Technical information stays
    has(&rows, "Matroska Info | Timestamp Scale | 1,000,000 ns");
    has(&rows, "Matroska Info | Duration | 0:06.000");
    has(&rows, "Track 1 | Codec ID | V_VP9");
    has(&rows, "Track 1 | Image Size | 640 x 360");
}

/// Covers: [F-T-06]
// Ported: "WebM: voids of every size encode a valid EBML size (1..8 bytes wide)"
#[test]
fn webm_voids_encode_a_valid_ebml_size() {
    // Fixture: an empty EBML header, then a segment (8-byte size) holding one Tags element (id 4 bytes, 2-byte size 130)
    let header = bytes![0x1a, 0x45, 0xdf, 0xa3, 0x80];
    let long_tag = bytes![0x12, 0x54, 0xc3, 0x67, 0x40, 130, zeros(130)];
    let file = bytes![
        header,
        0x18,
        0x53,
        0x80,
        0x67,
        0x01,
        0,
        0,
        0,
        be32(long_tag.len() as u32),
        long_tag
    ];
    let outcome = plan_strip_metadata(&bytes_source(&file), ".webm", None).unwrap();
    // The planner must have produced patches
    let StripOutcome::Patch { patches } = outcome else {
        panic!("patch expected");
    };
    // Void id, then a two-byte size: marker bit 0x40 plus the payload size (136 - 1 - 2 = 133); the Tags element starts
    // after the 5-byte header and the 12-byte segment header (4-byte id + 8-byte size)
    assert_eq!(
        patches.first(),
        Some(&Patch::Bytes {
            offset: 17,
            bytes: vec![0xec, 0x40, 133]
        })
    );
    assert_eq!(
        patches.get(1),
        Some(&Patch::Zeros {
            offset: 20,
            count: 133
        })
    );
}

/// Covers: [F-T-06][FS-15-06]
// Ported: "WMV: content and metadata objects become padding objects"
#[test]
fn wmv_content_objects_become_padding() {
    // Content description objects are patched into padding
    let original = wmv_with_metadata();
    let stripped = strip(&original, "a.wmv").unwrap();
    let rows = rows_of(&stripped, "a.wmv");
    assert_eq!(stripped.len(), original.len());
    assert!(!rows.iter().any(|r| r.starts_with("ASF Metadata")));
    has(&rows, "ASF | Seekable | Yes");
    has(&rows, "Video Track 1 | Image Size | 320 x 240");
}

/// Covers: [F-T-06]
// Ported: "patches apply in order and never touch the input buffer"
#[test]
fn patches_apply_in_order_without_touching_the_input() {
    let data = vec![1, 2, 3, 4, 5, 6];
    let out = apply_patches(
        &data,
        &[
            Patch::Bytes {
                offset: 1,
                bytes: vec![9, 9],
            },
            Patch::Zeros { offset: 2, count: 3 },
        ],
    );
    assert_eq!(out, [1, 9, 0, 0, 0, 6]);
    assert_eq!(data, [1, 2, 3, 4, 5, 6]);
}

/// Covers: [F-T-06]
// Ported: "the strip planner stops when the caller aborts"
#[test]
fn the_strip_planner_stops_when_the_caller_aborts() {
    let aborted = AtomicBool::new(true);
    let err = plan_strip_metadata(&bytes_source(&avi_with_metadata()), ".avi", Some(&aborted)).unwrap_err();
    assert!(message(err).contains("cancelled"));
}
