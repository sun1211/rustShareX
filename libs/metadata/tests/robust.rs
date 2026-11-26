//! Robustness checks of card R2-12: truncated, corrupt, empty and random input must produce an error or fewer rows,
//! never a panic. Fuzzing with `cargo-fuzz` is not run here (see the handoff).
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[macro_use]
mod common;

use common::*;
use proptest::prelude::*;
use sx_metadata::{
    MetadataCollector, MetadataFileInfo, MetadataFormat, StripError, StripOutcome, apply_patches,
    bytes_source, detect_metadata_format, plan_strip_metadata, read_icc, read_metadata, read_xmp, strip_gif,
    strip_jpeg, strip_png,
};

/// Every fixture with the extension that selects its container.
fn fixtures() -> Vec<(Vec<u8>, &'static str)> {
    vec![
        (jpeg_with_metadata(), ".jpg"),
        (png_with_metadata(), ".png"),
        (gif_with_metadata(), ".gif"),
        (webp_with_metadata(), ".webp"),
        (avi_with_metadata(), ".avi"),
        (mp4_with_metadata(), ".mp4"),
        (webm_with_metadata(), ".webm"),
        (wmv_with_metadata(), ".wmv"),
    ]
}

/// Reads and plans a strip of `data`; only the absence of a panic matters.
fn exercise(data: &[u8], extension: &str) {
    let info = MetadataFileInfo {
        name: format!("x{extension}"),
        extension: extension.to_owned(),
        created_ms: None,
        modified_ms: None,
        offset_minutes: 0,
    };
    let source = bytes_source(data);
    let _ = read_metadata(&source, &info, None);
    // A plan that succeeds must also apply without panicking
    if let Ok(StripOutcome::Patch { patches }) = plan_strip_metadata(&source, extension, None) {
        let _ = apply_patches(data, &patches);
    }
    let _ = strip_jpeg(data);
    let _ = strip_png(data);
    let _ = strip_gif(data);
    let mut sink = MetadataCollector::new();
    read_xmp(data, &mut sink);
    read_icc(data, &mut sink);
}

/// Covers: [F-T-06]
#[test]
fn every_truncation_of_every_fixture_is_survived() {
    // Each prefix of each fixture, including the empty one
    for (data, extension) in fixtures() {
        for len in 0..=data.len() {
            exercise(&data[..len], extension);
        }
    }
}

/// Covers: [F-T-06]
#[test]
fn every_single_byte_corruption_of_every_fixture_is_survived() {
    // Each byte replaced by the extreme values that break lengths and counts
    for (data, extension) in fixtures() {
        for index in 0..data.len() {
            for value in [0x00u8, 0xff, 0x80, 0x7f] {
                let mut copy = data.clone();
                copy[index] = value;
                exercise(&copy, extension);
            }
        }
    }
}

/// Covers: [F-T-06]
#[test]
fn empty_input_is_an_error_or_no_rows_never_a_panic() {
    // The rewriters reject a missing signature
    assert_eq!(strip_jpeg(&[]), Err(StripError::Invalid("Invalid JPEG header.")));
    assert_eq!(strip_png(&[]), Err(StripError::Invalid("Invalid PNG header.")));
    assert_eq!(strip_gif(&[]), Err(StripError::Invalid("Unexpected end of GIF.")));
    // An empty file is of unknown format: only the file rows, and no strip plan
    let source = bytes_source(&[]);
    assert_eq!(detect_metadata_format(&[], ".jpg"), MetadataFormat::Unknown);
    assert!(matches!(
        plan_strip_metadata(&source, ".jpg", None),
        Err(StripError::Unsupported(_))
    ));
    // Every supported extension must survive empty input
    for extension in [
        ".jpg", ".png", ".gif", ".webp", ".avi", ".mp4", ".webm", ".wmv", ".bmp", ".ico", ".tif",
    ] {
        exercise(&[], extension);
    }
}

/// Covers: [F-T-06]
#[test]
fn truncated_images_report_the_original_messages() {
    let jpeg = jpeg_with_metadata();
    // Cut inside the first segment
    assert_eq!(
        strip_jpeg(&jpeg[..8]),
        Err(StripError::Invalid("Invalid JPEG segment length."))
    );
    // Only the signature: no end marker
    assert_eq!(
        strip_jpeg(&jpeg[..2]),
        Err(StripError::Invalid("JPEG end marker was not found."))
    );
    let png = png_with_metadata();
    // Cut before IEND
    assert!(strip_png(&png[..png.len() - 12]).is_err());
    let gif = gif_with_metadata();
    // Cut before the trailer
    assert!(strip_gif(&gif[..gif.len() - 1]).is_err());
}

proptest! {
    /// Covers: [F-T-06]
    #[test]
    fn random_bytes_never_panic(data in proptest::collection::vec(any::<u8>(), 0..2048)) {
        for extension in [".jpg", ".png", ".gif", ".webp", ".avi", ".mov", ".webm", ".wmv", ".bmp", ".ico", ".tif"] {
            exercise(&data, extension);
        }
    }

    /// Covers: [F-T-06]
    #[test]
    fn random_bytes_behind_a_valid_signature_never_panic(
        which in 0usize..8,
        tail in proptest::collection::vec(any::<u8>(), 0..1024),
        keep in 0usize..64,
    ) {
        let (data, extension) = fixtures().swap_remove(which);
        // A genuine prefix followed by garbage reaches the deep parsers
        let mut mixed = data[..keep.min(data.len())].to_vec();
        mixed.extend_from_slice(&tail);
        exercise(&mixed, extension);
    }

    /// Covers: [F-T-06]
    #[test]
    fn random_bit_flips_never_panic(which in 0usize..8, flips in proptest::collection::vec((any::<usize>(), 0u8..8), 1..8)) {
        let (mut data, extension) = fixtures().swap_remove(which);
        // Flip a few bits anywhere in a valid file
        for (index, bit) in flips {
            let at = index % data.len();
            data[at] ^= 1 << bit;
        }
        exercise(&data, extension);
    }
}
