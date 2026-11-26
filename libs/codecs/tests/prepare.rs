//! Ported from `$TS packages/core/test/imaging/prepare-image.test.ts`, plus real-file, hostile-input and property tests.
//! Original: `TaskHelpers.PrepareImage`, `SkiaImageHelpers.FillBackground` / `Decode`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::chunks_exact_to_as_chunks
)]
use sx_codecs::{
    BmpBitDepth, CodecError, JpegOptions, JpegSubsampling, PrepareSettings, PreparedFormat, StoredEnum,
    decode_image, decode_image_raw, encode_bmp, encode_jpeg, fill_background, prepare_image,
};
use sx_raster::RgbaImage;

// Deterministic "noise": a linear congruential generator makes a picture that PNG cannot compress well
fn noisy(width: u32, height: u32) -> RgbaImage {
    let mut data = vec![0u8; (width * height * 4) as usize];
    let mut seed: i64 = 12345;
    // Fill every channel with pseudo random bytes, opaque alpha
    for (i, byte) in data.iter_mut().enumerate() {
        seed = (seed * 1_103_515_245 + 12345) & 0x7fff_ffff;
        // Every 4th byte is alpha
        *byte = if i % 4 == 3 {
            255
        } else {
            ((seed >> 16) & 255) as u8
        };
    }
    RgbaImage::new(width, height, data).expect("image")
}

fn flat(width: u32, height: u32, alpha: u8) -> RgbaImage {
    let data = (0..width * height * 4)
        // Alpha channel or the flat grey
        .map(|i| if i % 4 == 3 { alpha } else { 200 })
        .collect();
    RgbaImage::new(width, height, data).expect("image")
}

fn settings(change: impl FnOnce(&mut PrepareSettings)) -> PrepareSettings {
    let mut s = PrepareSettings::default();
    change(&mut s);
    s
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, 0x50])
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8])
}

/// Covers: [F-PIPE-26]
#[test]
fn encodes_in_the_configured_format_and_reports_the_extension() {
    let image = flat(16, 16, 255);
    // 1. PNG is the default
    let png = prepare_image(
        &image,
        &settings(|s| {
            s.image_format = "PNG".into();
            s.auto_use_jpeg = false;
        }),
    )
    .expect("png");
    assert_eq!(
        (png.format, png.extension, is_png(&png.bytes)),
        (PreparedFormat::Png, "png", true)
    );
    // 2. JPEG uses the jpg extension
    let jpeg = prepare_image(&image, &settings(|s| s.image_format = "JPEG".into())).expect("jpeg");
    assert_eq!(
        (jpeg.format, jpeg.extension, is_jpeg(&jpeg.bytes)),
        (PreparedFormat::Jpeg, "jpg", true)
    );
    // 3. BMP
    let bmp = prepare_image(
        &image,
        &settings(|s| {
            s.image_format = "BMP".into();
            s.auto_use_jpeg = false;
        }),
    )
    .expect("bmp");
    assert_eq!(
        (bmp.format, bmp.extension, bmp.bytes[0], bmp.bytes[1]),
        (PreparedFormat::Bmp, "bmp", 0x42, 0x4d)
    );
    // 4. An unknown stored format falls back to PNG
    let unknown = prepare_image(
        &image,
        &settings(|s| {
            s.image_format = "TIFF".into();
            s.auto_use_jpeg = false;
        }),
    )
    .expect("unknown");
    assert_eq!(unknown.format, PreparedFormat::Png);
}

/// Covers: [F-PIPE-26]
#[test]
fn gif_uses_the_built_in_encoder_with_the_configured_quality() {
    let image = flat(4, 4, 255);
    let built = prepare_image(
        &image,
        &settings(|s| {
            s.image_format = "GIF".into();
            s.gif_quality = "Grayscale".into();
            s.auto_use_jpeg = false;
        }),
    )
    .expect("gif");
    assert_eq!(
        (built.format, built.extension, &built.bytes[..6]),
        (PreparedFormat::Gif, "gif", b"GIF89a".as_slice())
    );
    // The quality name reaches the quantiser: Grayscale writes a 256-entry table, Bit4 a 16-entry one
    let bit4 = prepare_image(
        &image,
        &settings(|s| {
            s.image_format = "GIF".into();
            s.gif_quality = "Bit4".into();
            s.auto_use_jpeg = false;
        }),
    )
    .expect("gif");
    assert_ne!(built.bytes, bit4.bytes);
}

/// Covers: [F-PIPE-26]
#[test]
fn jpeg_output_is_composited_on_white_no_alpha_in_jpeg() {
    // A fully transparent picture becomes white: compare with encoding the white picture directly
    let transparent = flat(8, 8, 0);
    let via_prepare = prepare_image(
        &transparent,
        &settings(|s| {
            s.image_format = "JPEG".into();
            s.jpeg_quality = 80;
        }),
    )
    .expect("jpeg");
    let white = RgbaImage::new(8, 8, vec![255; 8 * 8 * 4]).expect("white");
    let direct = prepare_image(
        &white,
        &settings(|s| {
            s.image_format = "JPEG".into();
            s.jpeg_quality = 80;
        }),
    )
    .expect("jpeg");
    assert_eq!(via_prepare.bytes, direct.bytes);
}

/// Covers: [F-PIPE-27]
#[test]
fn auto_jpeg_a_png_that_fits_stays_png_one_over_the_limit_becomes_a_jpeg_at_the_fixed_quality() {
    let image = noisy(64, 64);
    let png_size = prepare_image(&image, &settings(|s| s.auto_use_jpeg = false))
        .expect("png")
        .bytes
        .len() as u64;
    // The limit is in KB (1000 bytes): choose one just above and just below the PNG size
    let above = png_size.div_ceil(1000) + 1;
    let below = png_size / 1000 - 1;
    let stays = prepare_image(
        &image,
        &settings(|s| {
            s.auto_use_jpeg = true;
            s.auto_use_jpeg_size = above;
        }),
    )
    .expect("stays");
    assert_eq!((stays.format, is_png(&stays.bytes)), (PreparedFormat::Png, true));
    let switched = prepare_image(
        &image,
        &settings(|s| {
            s.auto_use_jpeg = true;
            s.auto_use_jpeg_size = below;
            s.auto_jpeg_quality = false;
            s.jpeg_quality = 77;
        }),
    )
    .expect("switched");
    assert_eq!(
        (switched.format, switched.extension, is_jpeg(&switched.bytes)),
        (PreparedFormat::Jpeg, "jpg", true)
    );
    // The fixed quality is the one used
    let expected = prepare_image(
        &image,
        &settings(|s| {
            s.image_format = "JPEG".into();
            s.jpeg_quality = 77;
        }),
    )
    .expect("jpeg");
    assert_eq!(switched.bytes, expected.bytes);
}

/// Covers: [F-PIPE-27]
#[test]
fn auto_jpeg_quality_search_picks_the_best_quality_under_the_limit_or_the_lowest_tried() {
    let image = noisy(64, 64);
    let size_at = |q: i32| {
        prepare_image(
            &image,
            &settings(|s| {
                s.image_format = "JPEG".into();
                s.jpeg_quality = q;
                s.auto_use_jpeg = false;
            }),
        )
        .expect("jpeg")
        .bytes
        .len()
    };
    let (fixed, low) = (size_at(100), size_at(70));
    // A limit between the quality-70 and quality-100 sizes forces a search result below 100
    let limit_kb = ((low + fixed) / 2 / 1000) as u64;
    let searched = prepare_image(
        &image,
        &settings(|s| {
            s.auto_use_jpeg = true;
            s.auto_use_jpeg_size = limit_kb;
            s.auto_jpeg_quality = true;
        }),
    )
    .expect("search");
    assert_eq!(searched.format, PreparedFormat::Jpeg);
    assert!(searched.bytes.len() as u64 <= limit_kb * 1000);
    assert!(searched.bytes.len() < fixed);
    // An impossible limit returns the lowest quality tried (70) instead of failing
    let impossible = prepare_image(
        &image,
        &settings(|s| {
            s.auto_use_jpeg = true;
            s.auto_use_jpeg_size = 0;
            s.auto_jpeg_quality = true;
        }),
    )
    .expect("impossible");
    assert_eq!(impossible.bytes.len(), low);
}

/// Covers: [F-PIPE-27]
#[test]
fn auto_jpeg_never_applies_when_the_chosen_format_is_already_jpeg() {
    // A limit of zero would switch any PNG, but the format is JPEG already
    let result = prepare_image(
        &noisy(32, 32),
        &settings(|s| {
            s.image_format = "JPEG".into();
            s.auto_use_jpeg = true;
            s.auto_use_jpeg_size = 0;
        }),
    )
    .expect("jpeg");
    assert_eq!(result.format, PreparedFormat::Jpeg);
}

/// Covers: [F-PIPE-26]
#[test]
fn png_options_come_from_the_settings_filter_level_bit_depth() {
    let image = noisy(24, 24);
    let base = settings(|s| {
        s.auto_use_jpeg = false;
        s.png_bit_depth = "Bit24".into();
        s.png_compression_level = 9;
        s.png_filter = Some(StoredEnum::Name("Sub".into()));
    });
    let rgb = prepare_image(&image, &base).expect("rgb").bytes;
    // Color type byte of IHDR: 2 = RGB for Bit24
    assert_eq!(rgb[25], 2);
    assert_eq!(
        prepare_image(
            &image,
            &settings(|s| {
                *s = base.clone();
                s.png_bit_depth = "Bit32".into();
            })
        )
        .expect("rgba")
        .bytes[25],
        6
    );
    // Level 0 stores the data uncompressed, so a compressible picture gets larger than at level 9
    let smooth = flat(32, 32, 255);
    let stored = prepare_image(
        &smooth,
        &settings(|s| {
            *s = base.clone();
            s.png_compression_level = 0;
        }),
    )
    .expect("stored")
    .bytes
    .len();
    assert!(stored > prepare_image(&smooth, &base).expect("packed").bytes.len());
    // Out-of-range levels are clamped instead of failing
    assert!(is_png(
        &prepare_image(
            &image,
            &settings(|s| {
                *s = base.clone();
                s.png_compression_level = 99;
            })
        )
        .expect("clamped")
        .bytes
    ));
}

/// Covers: [F-PIPE-26]
#[test]
fn strip_setting_judges_the_limit_on_the_stripped_png() {
    let image = noisy(32, 32);
    let stripped = prepare_image(
        &image,
        &settings(|s| {
            s.auto_use_jpeg = true;
            s.auto_use_jpeg_size = 1000;
            s.strip_png_color_space = true;
        }),
    )
    .expect("strip");
    // 32x32 noise is about 4 KB: far under 1000 KB, so it stays PNG and no color-space chunk is left
    assert_eq!(stripped.format, PreparedFormat::Png);
    assert!(
        !stripped
            .bytes
            .windows(4)
            .any(|w| w == b"gAMA" || w == b"sRGB" || w == b"iCCP" || w == b"cHRM")
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn fill_background_composites_over_a_color_with_8_bit_rounding_and_makes_the_result_opaque() {
    let half = RgbaImage::new(2, 1, vec![255, 0, 0, 128, 10, 20, 30, 255]).expect("image");
    let out = fill_background(&half, [255, 255, 255]).expect("fill");
    // 255*128/255 + 255*127/255 = 255; 0 + 127 = 127; alpha becomes 255; the opaque pixel is untouched
    assert_eq!(out.data(), &[255, 127, 127, 255, 10, 20, 30, 255]);
}

fn orientation_6_jpeg_header() -> Vec<u8> {
    // The TIFF block of the TS test: one IFD entry, tag 0x0112 (Orientation) = 6, little endian
    let tiff: Vec<u8> = vec![
        0x49, 0x49, 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0,
    ];
    let length = 2 + 6 + tiff.len();
    let mut file = vec![
        0xff,
        0xd8,
        0xff,
        0xe1,
        (length >> 8) as u8,
        (length & 255) as u8,
        0x45,
        0x78,
        0x69,
        0x66,
        0,
        0,
    ];
    file.extend_from_slice(&tiff);
    file
}

/// Covers: [F-PIPE-26]
#[test]
fn decodes_a_real_jpeg_and_applies_the_exif_orientation_of_the_file() {
    // A real JPEG (our encoder) 2 wide and 1 tall with an Exif APP1 spliced in after SOI: orientation 6 rotates it to 1x2
    let image = RgbaImage::new(2, 1, vec![200, 0, 0, 255, 0, 0, 200, 255]).expect("image");
    let plain = encode_jpeg(
        &image,
        &JpegOptions {
            quality: 95,
            subsampling: JpegSubsampling::S444,
        },
    );
    let mut file = orientation_6_jpeg_header();
    file.extend_from_slice(&plain[2..]);
    let rotated = decode_image(&file, true).expect("decode");
    assert_eq!((rotated.width(), rotated.height()), (1, 2));
    // Orientation 6: the first pixel (red) ends up on top
    assert!(rotated.data()[0] > 150 && rotated.data()[2] < 80);
    // Skipping the orientation keeps the decoded layout
    assert_eq!(decode_image(&file, false).expect("decode").width(), 2);
}

/// Covers: [F-PIPE-26]
#[test]
fn bytes_that_are_no_image_are_an_error_not_a_panic() {
    assert_eq!(decode_image(&[1, 2, 3], true), Err(CodecError::Unrecognised));
    assert!(decode_image(&[], true).is_err());
}

/// Covers: [F-PIPE-26]
#[test]
fn decodes_real_png_jpeg_gif_bmp_and_tiff_files_from_disk() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    // Every real file was produced by the system image tool from the same 64x32 picture
    for name in ["real.png", "real.jpg", "real.gif", "real.bmp", "real.tif"] {
        let bytes = std::fs::read(dir.join(name)).expect(name);
        let image = decode_image(&bytes, true).expect(name);
        assert_eq!((image.width(), image.height()), (64, 32), "{name}");
        // Not an all-black or all-transparent decode
        assert!(
            image
                .data()
                .chunks_exact(4)
                .any(|p| p[0] > 50 || p[1] > 50 || p[2] > 50),
            "{name}"
        );
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn truncated_real_files_never_panic_and_a_cut_png_is_an_error() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    // Cut each real file at many lengths: any outcome but a panic is fine
    for name in ["real.png", "real.jpg", "real.gif", "real.bmp", "real.tif"] {
        let bytes = std::fs::read(dir.join(name)).expect(name);
        // Cut the file at every 7th byte
        for cut in (0..bytes.len()).step_by(7) {
            let _ = decode_image_raw(&bytes[..cut]);
        }
    }
    let png = std::fs::read(dir.join("real.png")).expect("png");
    assert!(decode_image_raw(&png[..png.len() / 2]).is_err());
}

/// Covers: [F-PIPE-26]
#[test]
fn our_own_encoders_decode_back_with_the_image_crate_reader() {
    let image = noisy(33, 17);
    // PNG is lossless
    let png = prepare_image(&image, &settings(|s| s.auto_use_jpeg = false)).expect("png");
    assert_eq!(decode_image_raw(&png.bytes).expect("decode png"), image);
    // BMP 32-bit is lossless too
    assert_eq!(
        decode_image_raw(&encode_bmp(&image, BmpBitDepth::Bit32)).expect("decode bmp"),
        image
    );
    // JPEG is lossy: the size matches and colours are close on a flat picture
    let flat_image = flat(16, 16, 255);
    let jpeg = encode_jpeg(
        &flat_image,
        &JpegOptions {
            quality: 95,
            subsampling: JpegSubsampling::S444,
        },
    );
    let back = decode_image_raw(&jpeg).expect("decode jpeg");
    assert_eq!((back.width(), back.height()), (16, 16));
    assert!(back.data().chunks_exact(4).all(|p| p[0].abs_diff(200) < 6));
    // GIF: 2 flat colors survive the quantiser exactly
    let gif = prepare_image(
        &flat_image,
        &settings(|s| {
            s.image_format = "GIF".into();
            s.auto_use_jpeg = false;
        }),
    )
    .expect("gif");
    let gif_back = decode_image_raw(&gif.bytes).expect("decode gif");
    assert_eq!(gif_back.data()[..4], [200, 200, 200, 255]);
}

mod props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// Covers: [F-PIPE-26]
        #[test]
        fn random_bytes_never_panic_in_decode(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
            let _ = decode_image(&bytes, true);
        }

        /// Covers: [F-PIPE-26]
        #[test]
        fn random_bytes_behind_real_signatures_never_panic(tail in proptest::collection::vec(any::<u8>(), 0..300), kind in 0usize..5) {
            // Real signatures reach deeper into each decoder than pure noise does
            let heads: [&[u8]; 5] = [b"GIF89a", &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], &[0xff, 0xd8, 0xff, 0xe0], b"BM", b"RIFF\0\0\0\0WEBP"];
            let mut bytes = heads[kind].to_vec();
            bytes.extend(tail);
            let _ = decode_image(&bytes, true);
        }
    }
}
