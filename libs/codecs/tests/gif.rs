//! Ported from `$TS packages/core/test/formats/gif.test.ts`, plus edge cases the TS suite does not have.
//! Original: `ShareX.HelpersLib` GIF encoder (`GifEncoder`, `LZWEncoder`, octree quantiser).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::chunks_exact_to_as_chunks
)]
use sx_codecs::CodecError;
use sx_codecs::gif::{
    AnimatedGifBuilder, AnimatedGifOptions, DecodedGif, GifColor, GifFrame, IndexedImage, decode_gif,
    encode_gif, gif_frame, gif_frames_to_rgba, gif_header, gif_loop_block, lzw_compress, lzw_decompress,
    quantize_adaptive, quantize_grayscale, quantize_image, quantize_octree, quantize_to_palette, save_gif,
};
use sx_raster::RgbaImage;

fn rgba(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> RgbaImage {
    let mut data = Vec::new();
    // Fill from the pixel function, row by row
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&pixel(x, y));
        }
    }
    RgbaImage::new(width, height, data).expect("valid image")
}

fn gray(n: u8) -> GifColor {
    GifColor {
        r: n,
        g: n,
        b: n,
        a: 255,
    }
}

fn palette3() -> Vec<GifColor> {
    vec![
        gray(0),
        gray(255),
        GifColor {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        },
    ]
}

fn indexed(width: u32, height: u32, pixels: &[u8], colors: Vec<GifColor>) -> IndexedImage {
    IndexedImage::new(width, height, pixels.to_vec(), colors).expect("valid indexed image")
}

fn color_of(image: &IndexedImage, pixel: usize) -> [u8; 3] {
    let c = image.palette()[usize::from(image.pixels()[pixel])];
    [c.r, c.g, c.b]
}

/// Covers: [F-PIPE-26]
#[test]
fn lzw_matches_the_well_known_10x10_example_from_the_gif_format_walkthrough() {
    // Indices of the 10x10 sample image (palette: white, red, blue, black) and the expected code stream for minimum code size 2
    let pixels: Vec<u8> = vec![
        1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 0,
        0, 0, 0, 2, 2, 2, 1, 1, 1, 0, 0, 0, 0, 2, 2, 2, 2, 2, 2, 0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 0, 0, 0, 0, 1,
        1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1,
    ];
    let expected: Vec<u8> = vec![
        0x8c, 0x2d, 0x99, 0x87, 0x2a, 0x1c, 0xdc, 0x33, 0xa0, 0x02, 0x75, 0xec, 0x95, 0xfa, 0xa8, 0xde, 0x60,
        0x8c, 0x04, 0x91, 0x4c, 0x01,
    ];
    assert_eq!(lzw_compress(&pixels, 2), expected);
    assert_eq!(lzw_decompress(&expected, 2, 100), pixels);
}

/// Covers: [F-PIPE-26]
#[test]
fn lzw_round_trips_every_minimum_code_size_including_dictionary_resets_past_4096_codes() {
    // Deterministic pseudo random bytes (the LCG of the TS test)
    let mut seed: i64 = 7;
    let mut random = |limit: i64| -> u8 {
        seed = (seed * 1_103_515_245 + 12345) & 0x7fff_ffff;
        ((seed >> 8) % limit) as u8
    };
    // Each code size with: all one value, a repeating pattern, and noise long enough to fill the dictionary
    for bits in 2..=8u32 {
        let limit = 1i64 << bits;
        let pattern: Vec<u8> = (0..3000).map(|i| (i % limit.min(7)) as u8).collect();
        let noise: Vec<u8> = (0..20000).map(|_| random(limit)).collect();
        let cases: Vec<Vec<u8>> = vec![vec![1u8; 500], pattern, noise];
        // Compress then decompress each case
        for pixels in cases {
            let restored = lzw_decompress(&lzw_compress(&pixels, bits), bits, pixels.len());
            assert_eq!(restored, pixels, "code size {bits}");
        }
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn lzw_a_single_pixel_still_produces_clear_code_end() {
    assert_eq!(lzw_decompress(&lzw_compress(&[3], 2), 2, 1), vec![3]);
}

/// Covers: [F-PIPE-26]
#[test]
fn writes_the_header_the_netscape_loop_block_and_a_frame_with_a_padded_local_color_table() {
    let image = indexed(2, 2, &[0, 1, 2, 1], palette3());
    // Header: GIF89a, 2x2, packed 0x70, background 0, aspect 0
    assert_eq!(
        gif_header(&image).expect("header"),
        vec![0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 2, 0, 2, 0, 0x70, 0, 0]
    );
    // Loop block: extension introducer, app extension, "NETSCAPE2.0", sub-block 3 bytes: 1, count LE, terminator
    let mut loop_block = vec![0x21, 0xff, 0x0b];
    loop_block.extend_from_slice(b"NETSCAPE2.0");
    loop_block.extend_from_slice(&[3, 1, 0x02, 0x01, 0]);
    assert_eq!(gif_loop_block(0x0102), loop_block);
    let frame = gif_frame(&image, 250).expect("frame");
    // GCE: disposal 2 (8), no transparency, delay 25 hundredths, transparent index 0
    assert_eq!(&frame[0..8], &[0x21, 0xf9, 4, 8, 25, 0, 0, 0]);
    // Image descriptor: 0,0, 2x2, local table of 4 entries (bits 2 -> size field 1)
    assert_eq!(&frame[8..18], &[0x2c, 0, 0, 0, 0, 2, 0, 2, 0, 0x81]);
    // Local table: 4 entries, the 4th is black padding
    assert_eq!(&frame[18..30], &[0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0, 0]);
    // Minimum code size 2, then sub-blocks ending with a 0 terminator
    assert_eq!(frame[30], 2);
    assert_eq!(frame.last(), Some(&0));
}

/// Covers: [F-PIPE-26]
#[test]
fn flags_the_first_palette_entry_with_alpha_below_128_as_transparent_and_clamps_the_delay() {
    let with_transparent = indexed(
        1,
        1,
        &[1],
        vec![
            gray(10),
            GifColor {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
        ],
    );
    let frame = gif_frame(&with_transparent, 1_000_000).expect("frame");
    // GCE flags 8 | 1, delay clamped to 65535, transparent index 1
    assert_eq!(&frame[3..8], &[9, 0xff, 0xff, 1, 0]);
    // Negative delays become 0
    assert_eq!(&gif_frame(&with_transparent, -50).expect("frame")[4..6], &[0, 0]);
}

/// Covers: [F-PIPE-26]
#[test]
fn round_trips_indices_palette_delay_transparency_and_loop_count_through_the_decoder() {
    let image = indexed(5, 3, &[0, 1, 2, 0, 1, 2, 1, 0, 1, 2, 0, 0, 2, 2, 1], palette3());
    let bytes = save_gif(&image).expect("gif");
    assert_eq!((bytes[0], bytes.last().copied()), (0x47, Some(0x3b)));
    let decoded = decode_gif(&bytes).expect("decode");
    assert_eq!(
        (
            decoded.width,
            decoded.height,
            decoded.frames.len(),
            decoded.loop_count
        ),
        (5, 3, 1, None)
    );
    assert_eq!(decoded.frames[0].indices, image.pixels());
    // The decoded palette has the four table entries (3 colors + black padding)
    let first: Vec<[u8; 3]> = decoded.frames[0]
        .palette
        .iter()
        .take(3)
        .map(|c| [c.r, c.g, c.b])
        .collect();
    assert_eq!(first, vec![[0, 0, 0], [255, 255, 255], [255, 0, 0]]);
}

/// Covers: [F-PIPE-26]
#[test]
fn builds_an_animation_with_one_header_loop_block_per_frame_delays_and_trailer() {
    let mut builder = AnimatedGifBuilder::new(AnimatedGifOptions {
        delay: 100,
        repeat: 3,
        loop_extension: true,
    });
    builder
        .add_frame(&indexed(2, 1, &[0, 1], palette3()), None)
        .expect("frame 1");
    builder
        .add_frame(&indexed(2, 1, &[1, 2], palette3()), Some(40))
        .expect("frame 2");
    assert_eq!(builder.frame_count(), 2);
    let gif = decode_gif(&builder.finish()).expect("decode");
    let delays: Vec<u32> = gif.frames.iter().map(|f| f.delay_ms).collect();
    assert_eq!(
        (gif.frames.len(), gif.loop_count, delays),
        (2, Some(3), vec![100, 40])
    );
    assert_eq!(gif.frames[1].indices, vec![1, 2]);
    // Without the loop extension there is no loop count; an empty builder writes nothing
    let mut no_loop = AnimatedGifBuilder::new(AnimatedGifOptions {
        delay: 10,
        repeat: 0,
        loop_extension: false,
    });
    no_loop
        .add_frame(&indexed(1, 1, &[0], palette3()), None)
        .expect("frame");
    assert_eq!(decode_gif(&no_loop.finish()).expect("decode").loop_count, None);
    assert!(
        AnimatedGifBuilder::new(AnimatedGifOptions::default())
            .finish()
            .is_empty()
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn composites_frames_with_their_disposal_methods() {
    // Two 2x1 frames: the first disposes to background, the second has a transparent pixel and shows what is beneath
    let red = GifColor {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    let blue = GifColor {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };
    let frame = |left, width, index: Vec<u8>, palette, transparent_index, disposal| GifFrame {
        left,
        top: 0,
        width,
        height: 1,
        indices: index,
        palette,
        delay_ms: 0,
        transparent_index,
        disposal,
    };
    let gif = DecodedGif {
        width: 2,
        height: 1,
        loop_count: None,
        frames: vec![
            frame(0, 2, vec![0, 0], vec![red], None, 2),
            frame(0, 1, vec![0], vec![blue], None, 1),
            frame(1, 1, vec![0], vec![red], Some(0), 0),
        ],
    };
    let frames = gif_frames_to_rgba(&gif).expect("composite");
    assert_eq!(frames[0].data(), &[255, 0, 0, 255, 255, 0, 0, 255]);
    // After frame 1 was disposed to background, frame 2 paints one blue pixel on transparent
    assert_eq!(frames[1].data(), &[0, 0, 255, 255, 0, 0, 0, 0]);
    // Frame 3's only pixel is transparent, so the canvas is unchanged
    assert_eq!(frames[2].data(), frames[1].data());
}

/// Covers: [F-PIPE-26]
#[test]
fn rejects_non_gif_data_and_oversized_images() {
    // 1. Bytes that are not a GIF
    assert!(matches!(
        decode_gif(&[1, 2, 3, 4, 5, 6, 7]),
        Err(CodecError::Invalid { format: "gif", .. })
    ));
    // 2. Invalid indexed images: size 0, wrong pixel count, empty palette
    assert!(IndexedImage::new(0, 1, vec![], palette3()).is_err());
    assert!(IndexedImage::new(2, 2, vec![0; 3], palette3()).is_err());
    assert!(IndexedImage::new(1, 1, vec![0], vec![]).is_err());
    // 3. A frame wider than the 16-bit descriptor
    let wide = indexed(70_000, 1, &vec![0; 70_000], palette3());
    assert!(matches!(
        gif_header(&wide),
        Err(CodecError::OutOfRange { format: "gif", .. })
    ));
}

/// Covers: [F-PIPE-26]
#[test]
fn deinterlaces_interlaced_frames() {
    // A 1x8 interlaced image stores rows 0,4,2,6,1,3,5,7: build it by hand through the LZW encoder
    let stored = [10u8, 14, 12, 16, 11, 13, 15, 17];
    let compressed = lzw_compress(&stored, 5);
    let mut bytes = b"GIF89a".to_vec();
    bytes.extend_from_slice(&[1, 0, 8, 0, 0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 8, 0, 0x80 | 0x40 | 4]);
    // 32-entry gray local table
    for i in 0..32u8 {
        bytes.extend_from_slice(&[i, i, i]);
    }
    bytes.extend_from_slice(&[5, compressed.len() as u8]);
    bytes.extend_from_slice(&compressed);
    bytes.extend_from_slice(&[0, 0x3b]);
    // Rows come back in display order
    assert_eq!(
        decode_gif(&bytes).expect("decode").frames[0].indices,
        vec![10, 11, 12, 13, 14, 15, 16, 17]
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn octree_255_few_colors_keep_their_exact_colors_and_transparent_pixels_use_entry_255() {
    // Left half red, right half blue, one fully transparent pixel
    let image = rgba(4, 2, |x, y| {
        // The corner pixel is transparent
        if x == 3 && y == 1 {
            [0, 0, 0, 0]
        } else if x < 2 {
            [200, 16, 32, 255]
        } else {
            [16, 32, 200, 255]
        }
    });
    let result = quantize_octree(&image, 255, 4).expect("octree");
    assert_eq!(result.palette().len(), 256);
    assert_eq!(
        result.palette()[255],
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        }
    );
    assert_eq!(result.pixels()[7], 255);
    // Both opaque colors are represented exactly by their palette entries
    assert_eq!(color_of(&result, 0), [200, 16, 32]);
    assert_eq!(color_of(&result, 3), [16, 32, 200]);
    // Same colors share an index
    assert_eq!(result.pixels()[0], result.pixels()[1]);
    assert_ne!(result.pixels()[0], result.pixels()[2]);
}

fn mean_error(image: &RgbaImage, quantized: &IndexedImage) -> f64 {
    let mut error = 0u64;
    // Mean absolute channel error against the source
    for (p, source) in image.data().chunks_exact(4).enumerate() {
        let c = color_of(quantized, p);
        error += (0..3).map(|k| u64::from(c[k].abs_diff(source[k]))).sum::<u64>();
    }
    error as f64 / (image.data().len() / 4 * 3) as f64
}

/// Covers: [F-PIPE-26]
#[test]
fn octree_reduces_many_colors_to_at_most_max_colors_minus_one_leaves_and_puts_transparency_at_max_colors() {
    // 64 x 64 smooth gradient: thousands of distinct colors
    let image = rgba(64, 64, |x, y| {
        [(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]
    });
    let bit4 = quantize_octree(&image, 15, 4).expect("bit4");
    assert_eq!(
        bit4.palette()[15],
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        }
    );
    let used: std::collections::BTreeSet<u8> = bit4.pixels().iter().copied().collect();
    // At most 14 tree colors are used, all with indices below 15
    assert!(used.len() <= 14);
    assert!(used.iter().all(|&i| i < 15));
    let bit8 = quantize_octree(&image, 255, 4).expect("bit8");
    assert!(
        bit8.pixels()
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            <= 254
    );
    // Mean color error of the 255 palette is small on a smooth gradient
    assert!(mean_error(&image, &bit8) < 12.0);
}

/// Covers: [F-PIPE-26]
#[test]
fn octree_validates_its_arguments_like_the_original() {
    let image = rgba(1, 1, |_, _| [0, 0, 0, 255]);
    assert!(matches!(
        quantize_octree(&image, 256, 4),
        Err(CodecError::OutOfRange { .. })
    ));
    assert!(matches!(
        quantize_octree(&image, 255, 0),
        Err(CodecError::OutOfRange { .. })
    ));
    assert!(matches!(
        quantize_octree(&image, 255, 9),
        Err(CodecError::OutOfRange { .. })
    ));
}

/// Covers: [F-PIPE-26]
#[test]
fn grayscale_has_256_gray_entries_index_is_rounded_luma_alpha_ignored() {
    // White, red, transparent
    let image = rgba(3, 1, |x, _| match x {
        0 => [255, 255, 255, 255],
        1 => [255, 0, 0, 255],
        _ => [0, 0, 0, 0],
    });
    let result = quantize_grayscale(&image).expect("gray");
    assert_eq!(result.palette().len(), 256);
    assert_eq!(result.palette()[100], gray(100));
    // 255*0.299 = 76.245 -> +0.5 -> 76
    assert_eq!(result.pixels(), &[255, 76, 0]);
}

/// Covers: [F-PIPE-26]
#[test]
fn fixed_palette_nearest_color_exact_match_wins_alpha_0_uses_the_first_transparent_entry() {
    // A tiny palette: black, white and a transparent entry
    let colors = vec![
        gray(0),
        gray(255),
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
    ];
    // Near-black, near-white, white, then the rest
    let image = rgba(4, 1, |x, _| match x {
        0 => [10, 10, 10, 255],
        1 => [250, 240, 245, 255],
        2 => [255, 255, 255, 255],
        _ => [9, 9, 9, 0],
    });
    let result = quantize_to_palette(&image, &colors).expect("palette");
    assert_eq!(result.pixels(), &[0, 1, 1, 2]);
    assert_eq!(result.palette().len(), 256);
}

/// Covers: [F-PIPE-26]
#[test]
fn adaptive_two_colors_are_exact_mostly_transparent_pixels_use_index_255_all_transparent_works() {
    let image = rgba(4, 2, |x, y| {
        // One mostly transparent pixel
        if y == 1 && x == 3 {
            [1, 2, 3, 127]
        } else if x < 2 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    });
    let result = quantize_adaptive(&image).expect("adaptive");
    assert_eq!(result.palette().len(), 256);
    assert_eq!(
        result.palette()[255],
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        }
    );
    // Alpha 127 is below the threshold of 128
    assert_eq!(result.pixels()[7], 255);
    assert_eq!(color_of(&result, 0), [255, 0, 0]);
    assert_eq!(color_of(&result, 2), [0, 0, 255]);
    // Nothing opaque: a black palette entry and all pixels transparent
    let empty = quantize_adaptive(&rgba(2, 2, |_, _| [5, 5, 5, 0])).expect("empty");
    assert_eq!(empty.pixels(), &[255, 255, 255, 255]);
    assert_eq!(
        empty.palette()[0],
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        }
    );
}

/// Covers: [F-PIPE-26]
#[test]
fn adaptive_a_smooth_gradient_keeps_at_most_255_colors_with_a_small_mean_error() {
    // A smooth RGB gradient over a 80x60 picture
    let image = rgba(80, 60, |x, y| {
        [(x * 3) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]
    });
    let result = quantize_adaptive(&image).expect("adaptive");
    assert!(
        result
            .pixels()
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            <= 255
    );
    assert!(mean_error(&image, &result) < 6.0);
}

/// Covers: [F-PIPE-26]
#[test]
fn quality_names_map_to_the_original_quantizers() {
    let image = rgba(8, 8, |x, y| [(x * 30) as u8, (y * 30) as u8, 7, 255]);
    // Grayscale keeps all 256 grays; Bit4 limits the tree to 15; Adaptive reserves 255; an unknown name behaves like Default
    assert_eq!(
        quantize_image(&image, "Grayscale").expect("q").palette()[10],
        gray(10)
    );
    assert_eq!(quantize_image(&image, "Bit4").expect("q").palette()[15].a, 0);
    assert_eq!(quantize_image(&image, "Adaptive").expect("q").palette()[255].a, 0);
    assert_eq!(quantize_image(&image, "Default").expect("q").palette()[255].a, 0);
    assert_eq!(quantize_image(&image, "Whatever").expect("q").palette()[255].a, 0);
    // The full pipeline produces a decodable GIF of the right size
    let decoded = decode_gif(&encode_gif(&image, "Adaptive").expect("gif")).expect("decode");
    assert_eq!((decoded.width, decoded.height, decoded.frames.len()), (8, 8, 1));
}

/// Covers: [F-PIPE-26]
#[test]
fn every_truncation_of_a_valid_gif_is_an_error_or_a_value_never_a_panic() {
    let image = rgba(9, 7, |x, y| [(x * 20) as u8, (y * 30) as u8, 90, 255]);
    let bytes = encode_gif(&image, "Adaptive").expect("gif");
    // Cut the file at every length
    for cut in 0..bytes.len() {
        let result = decode_gif(&bytes[..cut]);
        // Anything short of the trailer is incomplete data and a decode error is expected for the tiny prefixes
        if cut < 13 {
            assert!(result.is_err(), "prefix of {cut} bytes");
        }
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn a_gif_header_declaring_a_huge_screen_is_refused_without_allocating_it() {
    // 65535 x 65535 screen with one 1x1 frame: 4 G pixels exceed the engine limit
    let mut bytes = b"GIF89a".to_vec();
    bytes.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x70, 0, 0]);
    bytes.extend_from_slice(&[
        0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0x80, 0, 0, 0, 0xff, 0xff, 0xff, 2, 2, 0x44, 0x01, 0, 0x3b,
    ]);
    // Decoding the structure may succeed, but compositing must be refused
    if let Ok(gif) = decode_gif(&bytes) {
        assert!(gif_frames_to_rgba(&gif).is_err());
    }
}

/// Covers: [F-PIPE-26]
#[test]
fn zero_sized_screens_and_wrong_formats_are_errors() {
    assert!(decode_gif(&[]).is_err());
    assert!(decode_gif(b"GIF89a").is_err());
    // A PNG signature is not a GIF
    assert!(decode_gif(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0, 0]).is_err());
    // A zero-sized logical screen cannot be composited
    let mut bytes = b"GIF89a".to_vec();
    bytes.extend_from_slice(&[0, 0, 0, 0, 0x70, 0, 0, 0x3b]);
    // A decoder may reject the file, but when it accepts it no frame may appear
    if let Ok(gif) = decode_gif(&bytes) {
        assert!(gif_frames_to_rgba(&gif).map(|f| f.is_empty()).unwrap_or(true));
    }
}
