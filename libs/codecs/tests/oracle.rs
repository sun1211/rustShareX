//! Byte-for-byte comparison with the `$TS` encoders. `tests/data/oracle/expected.json` was produced by running the `$TS`
//! sources under node (the script is in the history: `git show f01a9efd:libs/codecs/tests/data/oracle/export.mjs`). Original: the `$TS` writers are ports of
//! `SkiaImageHelpers.SaveJPEG/SaveGIF` and `ImageHelpers.SaveBMP`, so equality with them is the parity evidence.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use sx_codecs::gif::encode_gif;
use sx_codecs::{BmpBitDepth, JpegOptions, JpegSubsampling, encode_bmp, encode_jpeg};
use sx_raster::RgbaImage;

// The picture of the script
fn picture(transparent: bool) -> RgbaImage {
    let (width, height) = (37u32, 23u32);
    let mut data = Vec::new();
    // Same formulas as the exporter, wrapped to a byte like `& 255`
    for y in 0..height {
        for x in 0..width {
            // Every 11th pixel is transparent when asked
            let alpha = if transparent && (x + y) % 11 == 0 { 0 } else { 255 };
            data.extend_from_slice(&[
                ((x * 7 + y * 3) & 255) as u8,
                ((x * 5 + y * 11) & 255) as u8,
                ((x * y + 13) & 255) as u8,
                alpha,
            ]);
        }
    }
    RgbaImage::new(width, height, data).expect("picture")
}

fn expected() -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/oracle/expected.json");
    serde_json::from_slice(&std::fs::read(path).expect("expected.json")).expect("json")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn assert_same(key: &str, actual: &[u8]) {
    let oracle = expected();
    let want = oracle[key].as_str().expect(key);
    assert_eq!(hex(actual), want, "{key} differs from the $TS output");
}

/// Covers: [F-PIPE-26]
#[test]
fn gif_bytes_equal_the_ts_encoder_for_every_quality() {
    // Each quality exercises a different quantiser (adaptive Wu, grayscale, octree 15, octree 255)
    for quality in ["Adaptive", "Grayscale", "Bit4", "Default"] {
        assert_same(
            &format!("gif_{quality}"),
            &encode_gif(&picture(true), quality).expect("gif"),
        );
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn bmp_bytes_equal_the_ts_encoder_for_every_depth() {
    for (name, depth) in [
        ("bit24", BmpBitDepth::Bit24),
        ("bit32", BmpBitDepth::Bit32),
        ("automatic", BmpBitDepth::Automatic),
    ] {
        assert_same(&format!("bmp_{name}"), &encode_bmp(&picture(true), depth));
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn jpeg_bytes_equal_the_ts_encoder_for_every_subsampling_and_quality() {
    // Each subsampling mode
    for (name, subsampling) in [
        ("420", JpegSubsampling::S420),
        ("422", JpegSubsampling::S422),
        ("444", JpegSubsampling::S444),
    ] {
        // Each quality
        for quality in [30, 90] {
            assert_same(
                &format!("jpeg_{name}_q{quality}"),
                &encode_jpeg(&picture(false), &JpegOptions { quality, subsampling }),
            );
        }
    }
}
