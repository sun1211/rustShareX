//! Ported from `$TS packages/core/test/formats/image-encoders.test.ts`: PNG, BMP, ICO and JPEG writers, the stored-setting
//! parsers and the EXIF orientation (same behaviour sentences, same expected values).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::chunks_exact_to_as_chunks
)]

use miniz_oxide::inflate::decompress_to_vec_zlib;
use sx_codecs::{
    BmpBitDepth, ExifOrientation, IconBitDepth, JpegOptions, JpegSubsampling, PngBitDepth, PngFilter,
    PngOptions, StoredEnum, apply_exif_orientation, encode_bmp, encode_icon_bitmap, encode_icon_entry,
    encode_indexed_png, encode_jpeg, encode_png, icon_palette_color, icon_palette_index, parse_bmp_bit_depth,
    parse_jpeg_subsampling, parse_png_bit_depth, parse_png_filter, read_exif_orientation, strip_png_chunks,
    strip_png_color_space, wrap_png_as_icon, write_icon,
};
use sx_raster::RgbaImage;

/// A small picture with gradients, an opaque area and a transparent area so every filter and bit depth has something to do.
fn picture(width: u32, height: u32, opaque: bool) -> RgbaImage {
    let mut data = Vec::new();
    // Fill every pixel from its position
    for y in 0..height {
        for x in 0..width {
            data.push((x * 37 + y * 11) as u8);
            data.push((y * 53 + x * 3) as u8);
            data.push((x * y * 7) as u8);
            // The right quarter is semi transparent unless the picture is opaque
            data.push(if opaque || x < (width * 3) / 4 { 255 } else { 128 });
        }
    }
    RgbaImage::new(width, height, data).expect("picture size is valid")
}

/// A decoded view of a PNG produced by the writer: IHDR size, channels, unfiltered pixels and the chunk names.
struct ReadPng {
    width: u32,
    height: u32,
    channels: usize,
    pixels: Vec<u8>,
    chunks: Vec<String>,
}

/// Reference PNG reader for the tests: IHDR, concatenated IDAT, inflate, undo the five filters.
fn read_png(png: &[u8]) -> ReadPng {
    let mut chunks = Vec::new();
    let mut idat = Vec::new();
    let (mut width, mut height, mut channels) = (0u32, 0u32, 0usize);
    let mut pos = 8usize;
    // Walk the chunks: length, type, data, crc
    while pos + 8 <= png.len() {
        let length = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = String::from_utf8_lossy(&png[pos + 4..pos + 8]).to_string();
        // IHDR carries the size and the colour type (2 = RGB, 6 = RGBA)
        if kind == "IHDR" {
            width = u32::from_be_bytes(png[pos + 8..pos + 12].try_into().unwrap());
            height = u32::from_be_bytes(png[pos + 12..pos + 16].try_into().unwrap());
            // RGBA (colour type 6) or RGB
            channels = if png[pos + 17] == 6 { 4 } else { 3 };
        }
        // Image data may be split over several chunks
        if kind == "IDAT" {
            idat.extend_from_slice(&png[pos + 8..pos + 8 + length]);
        }
        chunks.push(kind);
        pos += 12 + length;
    }
    let raw = decompress_to_vec_zlib(&idat).expect("valid zlib stream");
    let stride = width as usize * channels;
    let mut pixels = vec![0u8; stride * height as usize];
    // Undo the filter of each row using the already reconstructed previous row
    for y in 0..height as usize {
        let filter = raw[y * (stride + 1)];
        // Undo the filter byte by byte
        for i in 0..stride {
            let value = raw[y * (stride + 1) + 1 + i] as i32;
            // No left neighbour in the first pixel
            let left = if i >= channels {
                pixels[y * stride + i - channels] as i32
            } else {
                0
            };
            // No row above the first row
            let up = if y > 0 {
                pixels[(y - 1) * stride + i] as i32
            } else {
                0
            };
            // Neither a row above nor a pixel to the left at the edges
            let up_left = if y > 0 && i >= channels {
                pixels[(y - 1) * stride + i - channels] as i32
            } else {
                0
            };
            let p = left + up - up_left;
            let (pa, pb, pc) = ((p - left).abs(), (p - up).abs(), (p - up_left).abs());
            // The Paeth predictor picks the neighbour closest to left + up - up_left
            let paeth = if pa <= pb && pa <= pc {
                left
            } else if pb <= pc {
                up
            } else {
                up_left
            };
            // Filter types: 0 none, 1 sub, 2 up, 3 average, 4 paeth
            let predictor = [0, left, up, (left + up) >> 1, paeth][filter as usize];
            pixels[y * stride + i] = (value + predictor) as u8;
        }
    }
    ReadPng {
        width,
        height,
        channels,
        pixels,
        chunks,
    }
}

fn png_options(bit_depth: PngBitDepth, filter: PngFilter, level: i32) -> PngOptions {
    PngOptions {
        bit_depth,
        filter,
        compression_level: level,
        size_limit: None,
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn png_round_trips_rgba_exactly_with_every_filter_and_compression_level() {
    let source = picture(13, 9, false);
    // Each filter and a few levels must reproduce the pixels bit for bit
    for filter in [
        PngFilter::None,
        PngFilter::Sub,
        PngFilter::Up,
        PngFilter::Avg,
        PngFilter::Paeth,
        PngFilter::All,
    ] {
        // Every compression level must decode to the same pixels
        for level in [0, 1, 9] {
            let png = encode_png(&source, &png_options(PngBitDepth::Bit32, filter, level))
                .unwrap()
                .bytes
                .unwrap();
            let decoded = read_png(&png);
            assert_eq!((decoded.width, decoded.height, decoded.channels), (13, 9, 4));
            assert_eq!(decoded.pixels, source.data());
        }
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn a_letterboxed_picture_with_repeated_rows_stays_readable() {
    // Regression of the $TS row-by-row streaming deflate that wrote unreadable PNGs: transparent side bars around 4 colour
    // bands of 5 rows each (the image tools' Fit output); rows repeat, so the compressor reaches back across rows
    let bands = [[255u8, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
    // 40 variants of the picture, each must inflate and round-trip
    for k in 0..40u32 {
        let (width, height) = (40u32, 20 + (k % 7));
        let mut data = vec![0u8; (width * height * 4) as usize];
        // Paint the middle 20 columns; edge rows of each band are darkened by a per-variant amount
        for y in 0..height {
            for x in 10..30 {
                let i = ((y * width + x) * 4) as usize;
                let colour = bands[((y / 5) as usize).min(3)];
                // Edge rows of a band are darkened
                let edge = if y % 5 == 4 || y % 5 == 0 {
                    ((k * 13) % 50) as u8
                } else {
                    0
                };
                data[i] = colour[0].saturating_sub(edge);
                data[i + 1] = colour[1].saturating_sub(edge);
                data[i + 2] = colour[2];
                data[i + 3] = 255;
            }
        }
        let image = RgbaImage::new(width, height, data.clone()).unwrap();
        let decoded = read_png(&encode_png(&image, &PngOptions::default()).unwrap().bytes.unwrap());
        assert_eq!(decoded.pixels, data, "variant {k}");
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn png_bit_depth_24_drops_alpha_automatic_follows_transparency_default_keeps_alpha() {
    let transparent = picture(6, 4, false);
    let opaque = picture(6, 4, true);
    let channels = |image: &RgbaImage, depth| {
        let options = PngOptions {
            bit_depth: depth,
            ..PngOptions::default()
        };
        read_png(&encode_png(image, &options).unwrap().bytes.unwrap()).channels
    };
    // 24-bit: RGB only, the colour bytes are kept even where alpha was 128
    let rgb = read_png(
        &encode_png(
            &transparent,
            &PngOptions {
                bit_depth: PngBitDepth::Bit24,
                ..PngOptions::default()
            },
        )
        .unwrap()
        .bytes
        .unwrap(),
    );
    assert_eq!(rgb.channels, 3);
    assert_eq!(rgb.pixels[0], transparent.data()[0]);
    // Automatic: RGB for an opaque image, RGBA when something is transparent
    assert_eq!(channels(&opaque, PngBitDepth::Automatic), 3);
    assert_eq!(channels(&transparent, PngBitDepth::Automatic), 4);
    // Default and 32-bit always write RGBA
    assert_eq!(channels(&opaque, PngBitDepth::Default), 4);
    assert_eq!(channels(&opaque, PngBitDepth::Bit32), 4);
}

/// Covers: [F-PIPE-26]
#[test]
fn a_smaller_png_size_limit_reports_limit_exceeded_instead_of_bytes() {
    let source = picture(64, 64, false);
    let full = encode_png(&source, &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    // Exactly the size fits, one byte less does not
    let fits = encode_png(
        &source,
        &PngOptions {
            size_limit: Some(full.len()),
            ..PngOptions::default()
        },
    )
    .unwrap();
    assert!(!fits.limit_exceeded);
    let over = encode_png(
        &source,
        &PngOptions {
            size_limit: Some(full.len() - 1),
            ..PngOptions::default()
        },
    )
    .unwrap();
    assert!(over.limit_exceeded);
    assert!(over.bytes.is_none());
}

/// Covers: [F-PIPE-26]
#[test]
fn png_strips_only_the_color_space_chunks_and_keeps_the_rest_intact() {
    let png = encode_png(&picture(4, 4, false), &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    // One chunk: length, type, data; the CRC is left zero because the test reader ignores it
    let chunk = |kind: &str, data: &[u8]| {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind.as_bytes());
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out
    };
    // Insert gAMA, sRGB and a text chunk after IHDR (length 25 + signature 8)
    let mut with_extra = png[..33].to_vec();
    with_extra.extend(chunk("gAMA", &[0, 0, 177, 143]));
    with_extra.extend(chunk("sRGB", &[0]));
    with_extra.extend(chunk("tEXt", &[65, 0, 66]));
    with_extra.extend_from_slice(&png[33..]);
    assert_eq!(
        read_png(&with_extra).chunks,
        ["IHDR", "gAMA", "sRGB", "tEXt", "IDAT", "IEND"]
    );
    // The colour space chunks go, the others stay, and the image data is untouched
    assert_eq!(
        read_png(&strip_png_color_space(&with_extra)).chunks,
        ["IHDR", "tEXt", "IDAT", "IEND"]
    );
    assert_eq!(strip_png_chunks(&with_extra, &["tEXt", "gAMA", "sRGB"]), png);
}

/// Pixel rows of a BMP as stored bytes, top row first (the file stores them bottom up).
fn bmp_rows(bmp: &[u8], width: usize, bytes_per_pixel: usize, height: usize) -> Vec<Vec<u8>> {
    let offset = u32::from_le_bytes(bmp[10..14].try_into().unwrap()) as usize;
    let stride = (width * bytes_per_pixel).div_ceil(4) * 4;
    // Bottom-up rows: the first stored row is the last picture row
    (0..height)
        .map(|y| {
            let start = offset + (height - 1 - y) * stride;
            bmp[start..start + width * bytes_per_pixel].to_vec()
        })
        .collect()
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn le16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

/// Covers: [F-PIPE-26]
#[test]
fn bmp_writes_24_bit_bgr_rows_bottom_up_padded_to_4_bytes() {
    let source = picture(3, 2, true);
    let bmp = encode_bmp(&source, BmpBitDepth::Bit24);
    // Header fields: signature, total size, pixel offset, header size
    assert_eq!(
        [
            le16(&bmp, 0) as u32,
            le32(&bmp, 2),
            le32(&bmp, 10),
            le32(&bmp, 14)
        ],
        [0x4d42, bmp.len() as u32, 54, 40]
    );
    // Width, height, planes, bits, compression
    assert_eq!(
        [
            le32(&bmp, 18),
            le32(&bmp, 22),
            le16(&bmp, 26) as u32,
            le16(&bmp, 28) as u32,
            le32(&bmp, 30)
        ],
        [3, 2, 1, 24, 0]
    );
    // 3 pixels x 3 bytes = 9, padded to 12 per row
    assert_eq!(bmp.len(), 54 + 12 * 2);
    let d = source.data();
    assert_eq!(
        bmp_rows(&bmp, 3, 3, 2)[0],
        [d[2], d[1], d[0], d[6], d[5], d[4], d[10], d[9], d[8]]
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn bmp_writes_32_bit_with_a_v4_header_masks_and_alpha_automatic_picks_by_transparency() {
    let source = picture(4, 2, false);
    let bmp = encode_bmp(&source, BmpBitDepth::Bit32);
    // V4 header: size 108, 32 bits, BI_BITFIELDS, masks R G B A, sRGB tag
    assert_eq!(
        [le32(&bmp, 14), le16(&bmp, 28) as u32, le32(&bmp, 30)],
        [108, 32, 3]
    );
    assert_eq!(
        [
            le32(&bmp, 54),
            le32(&bmp, 58),
            le32(&bmp, 62),
            le32(&bmp, 66),
            le32(&bmp, 70)
        ],
        [0xff0000, 0xff00, 0xff, 0xff000000, 0x7352_4742]
    );
    // Alpha is the 4th byte of every pixel
    let rows = bmp_rows(&bmp, 4, 4, 2);
    assert_eq!(rows[1][3], source.data()[3]);
    assert_eq!(rows[0][15], 128);
    assert_eq!(le16(&encode_bmp(&source, BmpBitDepth::Automatic), 28), 32);
    assert_eq!(
        le16(&encode_bmp(&picture(4, 2, true), BmpBitDepth::Automatic), 28),
        24
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn ico_builds_the_originals_palette_with_transparent_entry_0_and_gray_tail() {
    // Index 0 is transparent; alpha below 128 maps to it
    assert_eq!(icon_palette_index(10, 20, 30, 127), 0);
    assert_eq!(icon_palette_index(0, 0, 0, 255), 1);
    assert_eq!(icon_palette_index(255, 255, 255, 255), 1 + 5 * 42 + 6 * 6 + 5);
    // The colour for an index is close to the colour that produced it
    let index = icon_palette_index(255, 0, 0, 255);
    assert_eq!(icon_palette_color(index).as_tuple(), (255, 0, 0));
    assert_eq!(icon_palette_color(253).as_tuple(), (85, 85, 85));
    assert_eq!(icon_palette_color(255).as_tuple(), (255, 255, 255));
}

/// Covers: [F-PIPE-26]
#[test]
fn ico_writes_a_bitmap_entry_with_double_height_xor_rows_and_an_and_mask() {
    let source = picture(16, 16, false);
    let entry = encode_icon_bitmap(&source, IconBitDepth::Bit32).unwrap();
    // BITMAPINFOHEADER: 40, width, height*2, planes 1, 32 bits
    assert_eq!(
        [
            le32(&entry, 0),
            le32(&entry, 4),
            le32(&entry, 8),
            le16(&entry, 12) as u32,
            le16(&entry, 14) as u32
        ],
        [40, 16, 32, 1, 32]
    );
    // 16x16 BGRA (1024) + mask rows of 4 bytes (64)
    assert_eq!(entry.len(), 40 + 1024 + 64);
    // Bottom row first: pixel (0, 15) B, G, R, A
    let d = source.data();
    let last = 15 * 16 * 4;
    assert_eq!(entry[40..44], [d[last + 2], d[last + 1], d[last], d[last + 3]]);
    // The indexed form has a 256 entry palette and one byte per pixel
    assert_eq!(
        encode_icon_bitmap(&source, IconBitDepth::Indexed8).unwrap().len(),
        40 + 1024 + 16 * 16 + 64
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn ico_writes_the_directory_with_256_stored_as_0_png_for_256_and_offsets_that_line_up() {
    let small = encode_icon_entry(&picture(16, 16, false), IconBitDepth::Bit32).unwrap();
    let big = encode_icon_entry(&picture(256, 256, false), IconBitDepth::Bit32).unwrap();
    let (small_len, big_len) = (small.data.len(), big.data.len());
    let ico = write_icon(&[small, big]).unwrap();
    // ICONDIR: reserved 0, type 1, count 2
    assert_eq!([le16(&ico, 0), le16(&ico, 2), le16(&ico, 4)], [0, 1, 2]);
    // Entry 0: 16x16; entry 1: 256 stored as 0
    assert_eq!([ico[6], ico[7], ico[22], ico[23]], [16, 16, 0, 0]);
    assert_eq!(le32(&ico, 6 + 12) as usize, 6 + 32);
    assert_eq!(le32(&ico, 22 + 12) as usize, 6 + 32 + small_len);
    // The 256 entry is a PNG
    let png_at = 6 + 32 + small_len;
    assert_eq!(ico[png_at..png_at + 4], [137, 80, 78, 71]);
    assert_eq!(ico.len(), 6 + 32 + small_len + big_len);
}

/// Covers: [F-PIPE-26]
#[test]
fn ico_writes_an_indexed_png_with_plte_and_trns_for_the_8_bit_256_entry() {
    let png = encode_indexed_png(&picture(8, 8, false)).unwrap();
    let mut chunks = Vec::new();
    let mut pos = 8usize;
    // Collect chunk names
    while pos + 8 <= png.len() {
        chunks.push(String::from_utf8_lossy(&png[pos + 4..pos + 8]).to_string());
        pos += 12 + u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
    }
    assert_eq!(chunks, ["IHDR", "PLTE", "tRNS", "IDAT", "IEND"]);
    // Colour type 3 (indexed), 8 bits
    assert_eq!([png[24], png[25]], [8, 3]);
}

/// Covers: [F-PIPE-26]
#[test]
fn ico_wraps_a_png_as_a_single_image_icon() {
    let png = encode_png(&picture(32, 32, false), &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    let ico = wrap_png_as_icon(&png, 32, 32);
    assert_eq!([ico[6], ico[7]], [32, 32]);
    assert_eq!(le32(&ico, 18), 22);
    assert_eq!(ico.len(), 22 + png.len());
    // 256 and larger store 0
    assert_eq!(wrap_png_as_icon(&png, 256, 300)[6], 0);
}

/// Position of the SOF0 marker (FF C0) in a JPEG.
fn sof0(jpeg: &[u8]) -> usize {
    (0..jpeg.len() - 1)
        .find(|&i| jpeg[i] == 0xff && jpeg[i + 1] == 0xc0)
        .expect("SOF0 present")
}

/// Covers: [F-PIPE-26]
#[test]
fn jpeg_writes_soi_jfif_tables_a_baseline_frame_with_the_right_size_and_sampling_and_eoi() {
    let jpeg = encode_jpeg(
        &picture(20, 10, true),
        &JpegOptions {
            quality: 80,
            subsampling: JpegSubsampling::S422,
        },
    );
    assert_eq!(jpeg[..2], [0xff, 0xd8]);
    assert_eq!(jpeg[jpeg.len() - 2..], [0xff, 0xd9]);
    // SOF0: precision 8, height, width, 3 components, luma sampling 2x1 for 4:2:2
    let sof = sof0(&jpeg);
    assert!(sof > 0);
    let word = |at: usize| ((jpeg[at] as u32) << 8) | jpeg[at + 1] as u32;
    assert_eq!(
        [
            jpeg[sof + 4] as u32,
            word(sof + 5),
            word(sof + 7),
            jpeg[sof + 9] as u32,
            jpeg[sof + 11] as u32
        ],
        [8, 10, 20, 3, 0x21]
    );
    // 4:2:0 uses 2x2 and 4:4:4 uses 1x1
    let sampling = |subsampling| {
        let bytes = encode_jpeg(
            &picture(8, 8, true),
            &JpegOptions {
                subsampling,
                ..JpegOptions::default()
            },
        );
        bytes[sof0(&bytes) + 11]
    };
    assert_eq!(
        [sampling(JpegSubsampling::S420), sampling(JpegSubsampling::S444)],
        [0x22, 0x11]
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn jpeg_higher_quality_makes_bigger_files_and_byte_stuffing_never_leaves_a_bare_ff_in_the_scan() {
    let source = picture(48, 48, true);
    let low = encode_jpeg(
        &source,
        &JpegOptions {
            quality: 20,
            ..JpegOptions::default()
        },
    );
    let high = encode_jpeg(
        &source,
        &JpegOptions {
            quality: 95,
            ..JpegOptions::default()
        },
    );
    assert!(high.len() > low.len());
    // After the SOS header every 0xFF inside the entropy data is followed by 0x00 (the final EOI excepted)
    let sos = (0..high.len() - 1)
        .find(|&i| high[i] == 0xff && high[i + 1] == 0xda)
        .unwrap();
    let scan_start = sos + 14;
    // Scan every byte of the entropy-coded segment
    for i in scan_start..high.len() - 2 {
        // A 0xFF data byte must be followed by a stuffed 0x00
        if high[i] == 0xff {
            assert_eq!(high[i + 1], 0, "bare 0xFF at {i}");
        }
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn settings_accept_names_and_numbers_for_the_opaque_skiasharp_enums_and_fall_back_to_the_defaults() {
    let num = |n| Some(StoredEnum::Number(n));
    let name = |s: &str| Some(StoredEnum::Name(s.to_string()));
    // Exactly one filter flag is used as is; combined or unknown values mean all filters
    let filters = [
        parse_png_filter(num(0x08).as_ref()),
        parse_png_filter(name("Paeth").as_ref()),
        parse_png_filter(num(0xf8).as_ref()),
        parse_png_filter(name("AllFilters").as_ref()),
        parse_png_filter(None),
        parse_png_filter(num(0x18).as_ref()),
    ];
    assert_eq!(
        filters,
        [
            PngFilter::None,
            PngFilter::Paeth,
            PngFilter::All,
            PngFilter::All,
            PngFilter::All,
            PngFilter::All
        ]
    );
    let subsamplings = [
        parse_jpeg_subsampling(num(0).as_ref()),
        parse_jpeg_subsampling(name("Downsample444").as_ref()),
        parse_jpeg_subsampling(name("Downsample422").as_ref()),
        parse_jpeg_subsampling(num(9).as_ref()),
        parse_jpeg_subsampling(None),
    ];
    assert_eq!(
        subsamplings,
        [
            JpegSubsampling::S420,
            JpegSubsampling::S444,
            JpegSubsampling::S422,
            JpegSubsampling::S420,
            JpegSubsampling::S420
        ]
    );
    assert_eq!(
        [
            parse_png_bit_depth("Bit24"),
            parse_png_bit_depth("Automatic"),
            parse_png_bit_depth("whatever")
        ],
        [PngBitDepth::Bit24, PngBitDepth::Automatic, PngBitDepth::Default]
    );
    assert_eq!(
        [
            parse_bmp_bit_depth("Bit32"),
            parse_bmp_bit_depth("Automatic"),
            parse_bmp_bit_depth("x")
        ],
        [BmpBitDepth::Bit32, BmpBitDepth::Automatic, BmpBitDepth::Bit24]
    );
}

/// A 2x3 image whose red channel numbers the pixels 1..6 (row-major).
fn numbered() -> RgbaImage {
    let data: Vec<u8> = (1u8..=6).flat_map(|n| [n, 0, 0, 255]).collect();
    RgbaImage::new(2, 3, data).unwrap()
}

fn reds(image: &RgbaImage) -> Vec<u8> {
    image.data().chunks(4).map(|p| p[0]).collect()
}

/// Covers: [F-PIPE-26]
#[test]
fn exif_orientation_moves_pixels_for_all_eight_orientations() {
    // Expected (width, height, red values row-major) for each orientation of the 2 wide x 3 tall picture
    let expected: [(u16, u32, u32, [u8; 6]); 8] = [
        (1, 2, 3, [1, 2, 3, 4, 5, 6]),
        (2, 2, 3, [2, 1, 4, 3, 6, 5]),
        (3, 2, 3, [6, 5, 4, 3, 2, 1]),
        (4, 2, 3, [5, 6, 3, 4, 1, 2]),
        (5, 3, 2, [1, 3, 5, 2, 4, 6]),
        (6, 3, 2, [5, 3, 1, 6, 4, 2]),
        (7, 3, 2, [6, 4, 2, 5, 3, 1]),
        (8, 3, 2, [2, 4, 6, 1, 3, 5]),
    ];
    // Check every orientation against its table row
    for (value, w, h, want) in expected {
        let orientation = ExifOrientation::from_value(value);
        let result = apply_exif_orientation(numbered(), orientation).unwrap();
        assert_eq!(
            (result.width(), result.height(), reds(&result)),
            (w, h, want.to_vec()),
            "orientation {value}"
        );
    }
    // Orientation 1 and absent leave the picture as it is
    assert_eq!(apply_exif_orientation(numbered(), None).unwrap(), numbered());
}

/// A TIFF block with one IFD0 entry: tag 0x0112, type SHORT, count 1, value `value`.
fn tiff_block(little: bool, value: u16) -> Vec<u8> {
    // Byte order of the 16-bit fields
    let u16b = |v: u16| if little { v.to_le_bytes() } else { v.to_be_bytes() };
    // Byte order of the 32-bit fields
    let u32b = |v: u32| if little { v.to_le_bytes() } else { v.to_be_bytes() };
    // "II" or "MM" byte order mark
    let mut out = if little {
        vec![0x49, 0x49]
    } else {
        vec![0x4d, 0x4d]
    };
    // Magic 42, IFD0 at offset 8, one entry
    out.extend(u16b(42));
    out.extend(u32b(8));
    out.extend(u16b(1));
    out.extend(u16b(0x0112));
    out.extend(u16b(3));
    out.extend(u32b(1));
    out.extend(u16b(value));
    out.extend([0, 0]);
    out.extend(u32b(0));
    out
}

/// Covers: [F-PIPE-26]
#[test]
fn exif_orientation_is_read_from_a_jpeg_app1_a_png_exif_chunk_and_a_webp_exif_chunk_in_both_byte_orders() {
    let exif = [0x45, 0x78, 0x69, 0x66, 0, 0];
    // Both byte orders must give the same answer
    for little in [true, false] {
        let block = tiff_block(little, 6);
        // JPEG: APP1 segment with the Exif header
        let segment_length = (2 + exif.len() + block.len()) as u16;
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
        jpeg.extend(segment_length.to_be_bytes());
        jpeg.extend(exif);
        jpeg.extend(&block);
        jpeg.extend([0xff, 0xd9]);
        assert_eq!(read_exif_orientation(&jpeg), ExifOrientation::from_value(6));
        // PNG: signature then an eXIf chunk
        let mut png = vec![
            0x89,
            0x50,
            0x4e,
            0x47,
            0x0d,
            0x0a,
            0x1a,
            0x0a,
            0,
            0,
            0,
            block.len() as u8,
            0x65,
            0x58,
            0x49,
            0x66,
        ];
        png.extend(&block);
        png.extend([0, 0, 0, 0]);
        assert_eq!(read_exif_orientation(&png), ExifOrientation::from_value(6));
        let mut webp = vec![
            0x52,
            0x49,
            0x46,
            0x46,
            0,
            0,
            0,
            0,
            0x57,
            0x45,
            0x42,
            0x50,
            0x45,
            0x58,
            0x49,
            0x46,
            block.len() as u8,
            0,
            0,
            0,
        ];
        webp.extend(&block);
        assert_eq!(read_exif_orientation(&webp), ExifOrientation::from_value(6));
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn exif_orientation_is_absent_for_files_without_it_junk_or_out_of_range_values() {
    assert_eq!(read_exif_orientation(&[1, 2, 3]), None);
    // A JPEG with no APP1 before the scan
    assert_eq!(read_exif_orientation(&[0xff, 0xd8, 0xff, 0xda, 0, 2]), None);
    // Orientation value 9 does not exist
    let block = [
        0x49, 0x49, 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 9, 0, 0, 0, 0, 0,
    ];
    let mut png = vec![
        0x89,
        0x50,
        0x4e,
        0x47,
        0x0d,
        0x0a,
        0x1a,
        0x0a,
        0,
        0,
        0,
        block.len() as u8,
        0x65,
        0x58,
        0x49,
        0x66,
    ];
    png.extend(block);
    png.extend([0, 0, 0, 0]);
    assert_eq!(read_exif_orientation(&png), None);
}

/// Covers: [F-PIPE-26]
#[test]
fn png_compression_levels_all_decode_to_the_same_filtered_rows() {
    // Replaces the $TS "supplied native deflate" case (RF-22): Rust has one deflate, so every level must agree on the pixels
    let source = picture(16, 8, false);
    let reference = read_png(
        &encode_png(&source, &png_options(PngBitDepth::Bit32, PngFilter::Sub, 6))
            .unwrap()
            .bytes
            .unwrap(),
    );
    // Each level writes different compressed bytes but the same pixels
    for level in [0, 1, 9] {
        let other = read_png(
            &encode_png(&source, &png_options(PngBitDepth::Bit32, PngFilter::Sub, level))
                .unwrap()
                .bytes
                .unwrap(),
        );
        assert_eq!(other.pixels, reference.pixels, "level {level}");
    }
    // The limit applies to the compressed output
    let tiny = PngOptions {
        size_limit: Some(10),
        ..png_options(PngBitDepth::Bit32, PngFilter::All, 6)
    };
    assert!(encode_png(&source, &tiny).unwrap().limit_exceeded);
}
