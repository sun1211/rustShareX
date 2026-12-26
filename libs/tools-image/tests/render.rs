//! Pixel rendering of the image tools: combiner, splitter, resizer, thumbnailer, converter, icon converter and the tool
//! runner. Ported from `$TS packages/core/test/tools/image-tools.test.ts` (the Raster-backed parts: `combineImages`,
//! `splitImage`, `resizeForTool`, `createToolThumbnail`, `encodeConverted`, `convertToIcon`, `runImageTool`); the
//! pixels are checked on exact values, on real file round trips and against goldens made through `sx-test-support`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::missing_docs_in_private_items
)]

use sx_codecs::{IconBitDepth, decode_image, encode_png};
use sx_raster::{RasterError, RgbaImage, Sampling};
use sx_test_support::golden::GoldenStore;
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance, decode_png};
use sx_tools_image::{
    CombinerAlignment, CombinerOptions, CombinerOrientation, ConverterFormat, ConverterOptions,
    ImageToolRequest, Rect, ResizeFormat, ResizeMode, ToolError, combine_images, convert_to_icon,
    create_tool_thumbnail, draw_image_rect, encode_converted, encode_resizer_output, encode_tool_thumbnail,
    render_split_tiles, render_surface, resize_for_tool, run_image_tool, split_image, with_raster_image,
};

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, c.repeat((width * height) as usize)).unwrap()
}

/// Left half `left`, right half `right`.
fn halves(width: u32, height: u32, left: [u8; 4], right: [u8; 4]) -> RgbaImage {
    let mut data = Vec::new();
    // Rows, then columns: the colour switches at half the width
    for _ in 0..height {
        for x in 0..width {
            // The colour switches at half the width
            data.extend(if x < width / 2 { left } else { right });
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// Colour encodes the position; fully opaque.
fn gradient(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::new();
    // Rows, then columns
    for y in 0..height {
        for x in 0..width {
            data.extend([
                (x * 255 / width.max(1)) as u8,
                (y * 255 / height.max(1)) as u8,
                90,
                255,
            ]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    [
        image.data()[i],
        image.data()[i + 1],
        image.data()[i + 2],
        image.data()[i + 3],
    ]
}

fn to_golden(image: &RgbaImage) -> GoldenRgba {
    GoldenRgba::new(image.width(), image.height(), image.data().to_vec()).unwrap()
}

/// Checks the image against the golden `tools_image/<case>` (bit exact: these are integer-position copies and encodes).
fn golden(case: &str, image: &RgbaImage) {
    // The one resampled picture: Skia rounds up to one level differently on Linux than on the Mac that made it
    let tolerance = if case == "resize_fit_30" && cfg!(target_os = "linux") {
        Tolerance {
            max_channel_delta: 1,
            max_differing_ratio: 0.0,
        }
    } else {
        Tolerance::EXACT
    };
    GoldenStore::from_env()
        .check(&format!("tools_image/{case}"), &to_golden(image), tolerance)
        .unwrap();
}

fn png_of(image: &RgbaImage) -> Vec<u8> {
    encode_png(image, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap()
}

fn max_delta(a: [u8; 4], b: [u8; 4]) -> u8 {
    a.iter().zip(b).map(|(x, y)| x.abs_diff(y)).max().unwrap()
}

// ---------------------------------------------------------------------------------------------------------------------
// Drawing helpers (`draw.ts`)
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-09]
#[test]
fn render_surface_returns_the_drawn_pixels_and_refuses_unusable_sizes() {
    // Ported: a new surface is transparent
    let blank = render_surface(3, 2, |_| Ok(())).unwrap();
    assert_eq!(blank.data(), CLEAR.repeat(6).as_slice());
    // Drawing through the helper lands on the surface
    let image = solid(2, 2, RED);
    let drawn = render_surface(4, 4, |surface| {
        draw_image_rect(
            surface,
            &image,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
            },
            Rect {
                x: 1.0,
                y: 1.0,
                width: 2.0,
                height: 2.0,
            },
            Sampling::Nearest,
        )
    })
    .unwrap();
    assert_eq!(px(&drawn, 1, 1), RED);
    assert_eq!(px(&drawn, 0, 0), CLEAR);
    // Edge: zero and absurd sizes are errors, never panics or huge allocations
    assert_eq!(
        render_surface(0, 5, |_| Ok(())).unwrap_err(),
        ToolError::Raster(RasterError::ZeroSize { width: 0, height: 5 })
    );
    assert!(matches!(
        render_surface(u32::MAX, u32::MAX, |_| Ok(())).unwrap_err(),
        ToolError::Raster(RasterError::TooLarge { .. })
    ));
    // The raster copy helper hands the picture to the closure and passes its value back
    assert_eq!(with_raster_image(&image, |raw| Ok(raw.width())).unwrap(), 2);
}

/// Covers: [F-T-09]
#[test]
fn an_empty_source_rectangle_is_an_error() {
    // Failure path: the engine refuses to scale nothing
    let image = solid(2, 2, RED);
    let result = render_surface(4, 4, |surface| {
        draw_image_rect(
            surface,
            &image,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 2.0,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
            },
            Sampling::Mitchell,
        )
    });
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------------------------------------------------
// Combiner
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-09]
#[test]
fn fewer_than_two_images_combine_into_nothing() {
    // Ported: the view model needs two
    let one = [solid(4, 4, RED)];
    assert!(
        combine_images(&one, &CombinerOptions::default())
            .unwrap()
            .is_none()
    );
    assert!(
        combine_images(&[], &CombinerOptions::default())
            .unwrap()
            .is_none()
    );
}

/// Covers: [F-T-09]
#[test]
fn a_vertical_stack_is_drawn_at_the_planned_rectangles_on_the_auto_fill_colour() {
    // Scenario: three solid images with 5 px spacing, left aligned; the first image's bottom-right pixel is the background
    let images = [solid(100, 40, RED), solid(60, 80, GREEN), solid(80, 20, BLUE)];
    let options = CombinerOptions {
        space: 5,
        ..CombinerOptions::default()
    };
    let combined = combine_images(&images, &options).unwrap().unwrap();
    assert_eq!((combined.width(), combined.height()), (100, 150));
    // Every image sits at its rectangle
    assert_eq!(px(&combined, 10, 10), RED);
    assert_eq!(px(&combined, 10, 50), GREEN);
    assert_eq!(px(&combined, 10, 135), BLUE);
    // The spacing and the free right side show the background colour (red: the first image's corner)
    assert_eq!(px(&combined, 10, 42), RED);
    assert_eq!(px(&combined, 90, 60), RED);
    // Edge pixels of an image are exact (no filtering bleed into the neighbour)
    assert_eq!(px(&combined, 59, 45), GREEN);
    assert_eq!(px(&combined, 59, 124), GREEN);
    // Without auto fill the free area stays transparent
    let plain = combine_images(
        &images,
        &CombinerOptions {
            auto_fill_background: false,
            ..options
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(px(&plain, 90, 60), CLEAR);
    assert_eq!(px(&plain, 10, 42), CLEAR);
    assert_eq!(px(&plain, 10, 10), RED);
}

/// Covers: [F-T-09]
#[test]
fn a_centred_row_matches_its_golden() {
    // Scenario: three gradients of different heights in a row, centred, 3 px apart
    let images = [gradient(24, 10), gradient(12, 16), gradient(16, 6)];
    let combined = combine_images(
        &images,
        &CombinerOptions {
            orientation: CombinerOrientation::Horizontal,
            alignment: CombinerAlignment::Center,
            space: 3,
            ..CombinerOptions::default()
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!((combined.width(), combined.height()), (24 + 12 + 16 + 6, 16));
    golden("combine_row_center", &combined);
}

/// Covers: [F-T-09]
#[test]
fn wrapped_groups_are_drawn_below_each_other() {
    // Scenario: four images, wrap after 2, horizontal: two rows
    let images = [
        solid(10, 4, RED),
        solid(6, 8, GREEN),
        solid(8, 2, BLUE),
        solid(8, 3, RED),
    ];
    let combined = combine_images(
        &images,
        &CombinerOptions {
            orientation: CombinerOrientation::Horizontal,
            wrap_after: 2,
            auto_fill_background: false,
            ..CombinerOptions::default()
        },
    )
    .unwrap()
    .unwrap();
    // Row 1 is 8 high, row 2 starts at y = 8 and is 3 high
    assert_eq!((combined.width(), combined.height()), (16, 11));
    assert_eq!(px(&combined, 12, 5), GREEN);
    assert_eq!(px(&combined, 2, 9), BLUE);
    assert_eq!(px(&combined, 10, 9), RED);
}

/// Covers: [F-T-09]
#[test]
fn one_pixel_wide_images_and_absurd_canvases_are_handled() {
    // Edge: 1xN pictures side by side, centred
    let combined = combine_images(
        &[solid(1, 5, RED), solid(1, 3, BLUE)],
        &CombinerOptions {
            orientation: CombinerOrientation::Horizontal,
            alignment: CombinerAlignment::Center,
            auto_fill_background: false,
            ..CombinerOptions::default()
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!((combined.width(), combined.height()), (2, 5));
    assert_eq!(px(&combined, 1, 0), CLEAR);
    assert_eq!(px(&combined, 1, 1), BLUE);
    // Edge: a canvas beyond the engine's limit is an error, not an allocation attempt or a panic
    let huge = combine_images(
        &[solid(8, 8, RED), solid(8, 8, RED)],
        &CombinerOptions {
            space: 4_000_000_000,
            ..CombinerOptions::default()
        },
    );
    assert!(huge.is_err());
    // Edge: a negative spacing that pulls an image above the canvas does not panic either
    let negative = combine_images(
        &[solid(8, 8, RED), solid(8, 8, BLUE)],
        &CombinerOptions {
            space: -1000,
            ..CombinerOptions::default()
        },
    );
    assert!(negative.is_ok() || negative.is_err());
}

// ---------------------------------------------------------------------------------------------------------------------
// Splitter
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-10]
#[test]
fn rendered_tiles_equal_the_exact_crops_on_opaque_pictures() {
    // Scenario: 7x5 into 2 rows x 3 columns: 2x2 tiles, the last column and row are dropped
    let image = gradient(7, 5);
    let rendered = render_split_tiles(&image, 2, 3).unwrap();
    let exact = split_image(&image, 2, 3);
    assert_eq!(rendered.len(), 6);
    // Every tile is the same picture as the byte crop
    for (a, b) in rendered.iter().zip(&exact) {
        assert_eq!(a.data(), b.data());
        assert_eq!((a.width(), a.height()), (2, 2));
    }
    golden("split_tile_4", &rendered[4]);
}

/// Covers: [F-T-10]
#[test]
fn rendered_tiles_go_through_premultiplied_pixels_like_the_original() {
    // Scenario: a half transparent picture; the surface stores premultiplied pixels, so colours may move by a level
    let image = solid(4, 2, [200, 100, 50, 128]);
    let tiles = render_split_tiles(&image, 1, 2).unwrap();
    assert_eq!(tiles.len(), 2);
    assert!(max_delta(px(&tiles[0], 0, 0), [200, 100, 50, 128]) <= 2);
    // A fully transparent pixel loses its colour
    let clear = render_split_tiles(&solid(2, 2, [9, 9, 9, 0]), 1, 2).unwrap();
    assert_eq!(px(&clear[0], 0, 0), CLEAR);
}

/// Covers: [F-T-10]
#[test]
fn splitting_edge_cases_one_pixel_strips_zero_counts_and_grids_finer_than_the_picture() {
    // Edge: a 1x7 strip cut into 7 rows gives 7 one-pixel tiles
    let strip = gradient(1, 7);
    let tiles = render_split_tiles(&strip, 7, 1).unwrap();
    assert_eq!(tiles.len(), 7);
    assert!(tiles.iter().all(|t| (t.width(), t.height()) == (1, 1)));
    assert_eq!(px(&tiles[3], 0, 0), px(&strip, 0, 3));
    // Edge: counts below 1 act as 1
    assert_eq!(render_split_tiles(&gradient(4, 4), 0, -3).unwrap().len(), 1);
    // Edge: more tiles than pixels gives none
    assert!(render_split_tiles(&gradient(3, 3), 5, 5).unwrap().is_empty());
    // Edge: an enormous grid does not allocate per tile
    assert!(
        render_split_tiles(&gradient(3, 3), i64::MAX, i64::MAX)
            .unwrap()
            .is_empty()
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// Resizer
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-11]
#[test]
fn fill_crops_fit_letterboxes_and_stretch_scales() {
    // Scenario: a 200x100 picture, red left half and blue right half
    let source = halves(200, 100, RED, BLUE);
    // Fill into 100x100 cuts x = 50..150 at scale 1
    let fill = resize_for_tool(&source, 100, 100, ResizeMode::Fill).unwrap();
    assert_eq!((fill.width(), fill.height()), (100, 100));
    // Mitchell is not interpolating, so the points stay clear of the colour edge at x = 50
    assert_eq!((px(&fill, 10, 50), px(&fill, 45, 50)), (RED, RED));
    assert_eq!((px(&fill, 55, 50), px(&fill, 90, 50)), (BLUE, BLUE));
    // Fit keeps the whole picture at 100x50, centred, with transparent bars
    let fit = resize_for_tool(&source, 100, 100, ResizeMode::Fit).unwrap();
    assert_eq!(px(&fit, 50, 10), CLEAR);
    assert_eq!(px(&fit, 50, 90), CLEAR);
    assert_eq!((px(&fit, 10, 50), px(&fit, 90, 50)), (RED, BLUE));
    // Stretch ignores the aspect ratio
    let stretch = resize_for_tool(&source, 100, 100, ResizeMode::Stretch).unwrap();
    assert_eq!((px(&stretch, 10, 2), px(&stretch, 90, 97)), (RED, BLUE));
    assert_eq!(px(&stretch, 50, 0)[3], 255);
}

/// Covers: [F-T-11]
#[test]
fn a_fit_resize_matches_its_golden() {
    // Scenario: a gradient 40x20 fitted into 30x30 (letterbox, Mitchell sampling)
    let fit = resize_for_tool(&gradient(40, 20), 30, 30, ResizeMode::Fit).unwrap();
    golden("resize_fit_30", &fit);
}

/// Covers: [F-T-11]
#[test]
fn resize_edge_cases_zero_negative_one_pixel_and_huge_targets() {
    let source = gradient(8, 8);
    // Failure path: sizes below 1 are programming errors in the original
    assert!(matches!(
        resize_for_tool(&source, 0, 10, ResizeMode::Fit),
        Err(ToolError::InvalidSize { .. })
    ));
    assert!(matches!(
        resize_for_tool(&source, 10, -5, ResizeMode::Stretch),
        Err(ToolError::InvalidSize { .. })
    ));
    // Edge: a 1x1 target and a 1xN source work in every mode
    for mode in [ResizeMode::Fill, ResizeMode::Fit, ResizeMode::Stretch] {
        let tiny = resize_for_tool(&source, 1, 1, mode).unwrap();
        assert_eq!((tiny.width(), tiny.height()), (1, 1));
        let strip = resize_for_tool(&gradient(1, 50), 5, 5, mode).unwrap();
        assert_eq!((strip.width(), strip.height()), (5, 5));
    }
    // Edge: a target beyond the engine's limit is an error
    assert!(resize_for_tool(&source, 100_000, 100_000, ResizeMode::Stretch).is_err());
    assert!(resize_for_tool(&source, i64::MAX, 10, ResizeMode::Stretch).is_err());
}

/// Covers: [F-T-11]
#[test]
fn resizer_output_flattens_jpeg_on_the_background_and_keeps_png_alpha() {
    // Scenario: a transparent picture saved both ways
    let transparent = solid(16, 16, CLEAR);
    let jpeg = encode_resizer_output(&transparent, ResizeFormat::Jpeg, 90, [0, 0, 255, 255]).unwrap();
    let decoded = decode_image(&jpeg, false).unwrap();
    // JPEG over blue (allow the lossy error)
    assert!(max_delta(px(&decoded, 8, 8), BLUE) <= 6);
    // PNG keeps every byte including the alpha
    let mut data = gradient(5, 3).into_data();
    data[3] = 40;
    let image = RgbaImage::new(5, 3, data).unwrap();
    let png = encode_resizer_output(&image, ResizeFormat::Png, 90, [255, 255, 255, 255]).unwrap();
    assert_eq!(decode_image(&png, false).unwrap().data(), image.data());
    // Edge: a JPEG quality outside 0..=100 is clamped by the encoder
    assert!(encode_resizer_output(&image, ResizeFormat::Jpeg, 9999, [0, 0, 0, 255]).is_ok());
    assert!(encode_resizer_output(&image, ResizeFormat::Jpeg, -1, [0, 0, 0, 255]).is_ok());
}

// ---------------------------------------------------------------------------------------------------------------------
// Thumbnailer
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-14]
#[test]
fn the_thumbnail_covers_the_target_with_a_centred_crop() {
    // Scenario: 200x100 into 50x50 cuts x = 50..150 and scales by 0.5
    let thumb = create_tool_thumbnail(&halves(200, 100, RED, BLUE), 50, 50).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (50, 50));
    assert_eq!((px(&thumb, 5, 25), px(&thumb, 45, 25)), (RED, BLUE));
    golden(
        "thumbnail_cover_40x30",
        &create_tool_thumbnail(&gradient(64, 32), 40, 30).unwrap(),
    );
}

/// Covers: [F-T-14]
#[test]
fn the_thumbnail_jpeg_is_flattened_on_white_and_the_quality_is_clamped() {
    // Scenario: a transparent source ends up white
    let jpeg = encode_tool_thumbnail(&solid(20, 20, CLEAR), 10, 10, 90).unwrap();
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    let decoded = decode_image(&jpeg, false).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (10, 10));
    assert!(max_delta(px(&decoded, 5, 5), [255, 255, 255, 255]) <= 4);
    // Edge: quality is truncated into 0..=100
    let source = gradient(30, 30);
    assert_eq!(
        encode_tool_thumbnail(&source, 16, 16, 500).unwrap(),
        encode_tool_thumbnail(&source, 16, 16, 100).unwrap()
    );
    assert_eq!(
        encode_tool_thumbnail(&source, 16, 16, -7).unwrap(),
        encode_tool_thumbnail(&source, 16, 16, 0).unwrap()
    );
}

/// Covers: [F-T-14]
#[test]
fn thumbnail_edge_cases_zero_sizes_and_one_pixel_sources() {
    // Failure path: a target below 1 is an error
    assert!(matches!(
        create_tool_thumbnail(&gradient(8, 8), 0, 5),
        Err(ToolError::InvalidSize { .. })
    ));
    assert!(matches!(
        encode_tool_thumbnail(&gradient(8, 8), 5, -1, 90),
        Err(ToolError::InvalidSize { .. })
    ));
    // Edge: 1x1 source into 1x1, and a very tall strip into a square
    assert_eq!(
        create_tool_thumbnail(&solid(1, 1, RED), 1, 1).unwrap().data(),
        &RED
    );
    let strip = create_tool_thumbnail(&gradient(1, 2000), 4, 4).unwrap();
    assert_eq!((strip.width(), strip.height()), (4, 4));
}

// ---------------------------------------------------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------------------------------------------------

/// A picture with an opaque, a half transparent and a transparent pixel.
fn translucent() -> RgbaImage {
    let mut data = Vec::new();
    // Three columns of two rows: alpha 255, 128 and 0
    for _ in 0..2 {
        data.extend([10, 200, 30, 255]);
        data.extend([200, 100, 50, 128]);
        data.extend([90, 90, 90, 0]);
    }
    RgbaImage::new(3, 2, data).unwrap()
}

fn options(format: ConverterFormat) -> ConverterOptions {
    ConverterOptions {
        format,
        ..ConverterOptions::default()
    }
}

/// Covers: [F-T-12]
#[test]
fn png_keeps_everything_at_32_bit_and_flattens_at_24_bit() {
    let image = translucent();
    // Scenario: 32 bit keeps the alpha channel exactly
    let png32 = encode_converted(
        &image,
        &ConverterOptions {
            png_bit_depth_index: 1,
            ..options(ConverterFormat::Png)
        },
    )
    .unwrap();
    assert_eq!(decode_image(&png32, false).unwrap().data(), image.data());
    // Scenario: 24 bit flattens on the background colour (here blue), alpha becomes opaque
    let png24 = encode_converted(
        &image,
        &ConverterOptions {
            png_bit_depth_index: 2,
            background_color: [0, 0, 255, 17],
            ..options(ConverterFormat::Png)
        },
    )
    .unwrap();
    let decoded = decode_image(&png24, false).unwrap();
    assert_eq!(px(&decoded, 0, 0), [10, 200, 30, 255]);
    // The background alpha is ignored; a fully transparent pixel is the background colour
    assert_eq!(px(&decoded, 2, 0), BLUE);
    // c * a + bg * (255 - a) over 255: red 200*128/255, green 100*128/255, blue (50*128 + 255*127)/255
    assert_eq!(px(&decoded, 1, 0), [100, 50, 152, 255]);
}

/// Covers: [F-T-12]
#[test]
fn bmp_flattens_at_24_bit_and_keeps_alpha_at_32_bit() {
    let image = translucent();
    // Scenario: the default is 24 bit on white
    let bmp24 = encode_converted(&image, &options(ConverterFormat::Bmp)).unwrap();
    assert_eq!(&bmp24[..2], b"BM");
    let decoded = decode_image(&bmp24, false).unwrap();
    assert_eq!(px(&decoded, 2, 1), [255, 255, 255, 255]);
    // Scenario: 32 bit keeps the alpha of every pixel
    let bmp32 = encode_converted(
        &image,
        &ConverterOptions {
            bmp_bit_depth_index: 1,
            ..options(ConverterFormat::Bmp)
        },
    )
    .unwrap();
    assert_eq!(decode_image(&bmp32, false).unwrap().data()[3], 255);
    assert_eq!(decode_image(&bmp32, false).unwrap().data()[7], 128);
}

/// Covers: [F-T-12]
#[test]
fn jpeg_gif_and_webp_encode_to_files_of_their_own_kind() {
    let image = gradient(24, 16);
    // JPEG: JFIF signature, same size, lossy but close
    let jpeg = encode_converted(&image, &options(ConverterFormat::Jpeg)).unwrap();
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    let decoded = decode_image(&jpeg, false).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (24, 16));
    assert!(max_delta(px(&decoded, 12, 8), px(&image, 12, 8)) <= 12);
    // GIF: signature and size
    let gif = encode_converted(&image, &options(ConverterFormat::Gif)).unwrap();
    assert_eq!(&gif[..3], b"GIF");
    assert_eq!(decode_image(&gif, false).unwrap().width(), 24);
    // WebP: lossless RGBA, the pixels come back exactly
    let webp = encode_converted(&translucent(), &options(ConverterFormat::Webp)).unwrap();
    assert_eq!(&webp[..4], b"RIFF");
    assert_eq!(&webp[8..12], b"WEBP");
    assert_eq!(decode_image(&webp, false).unwrap().data(), translucent().data());
}

/// Covers: [F-T-12]
#[test]
fn out_of_range_option_indexes_and_levels_are_clamped_not_panics() {
    let image = gradient(9, 9);
    // Failure path: stored indexes and levels beyond the lists
    let wild = ConverterOptions {
        quality: 100_000,
        png_compression_level: 99,
        png_filter_index: 99,
        png_bit_depth_index: 99,
        bmp_bit_depth_index: 99,
        jpeg_subsampling_index: 99,
        gif_quality: "NoSuchQuantizer".to_owned(),
        ..ConverterOptions::default()
    };
    // Every format either encodes or reports a typed error
    for format in [
        ConverterFormat::Png,
        ConverterFormat::Jpeg,
        ConverterFormat::Webp,
        ConverterFormat::Bmp,
        ConverterFormat::Gif,
    ] {
        let result = encode_converted(
            &image,
            &ConverterOptions {
                format,
                ..wild.clone()
            },
        );
        // Every format either encodes or reports a typed error
        assert!(result.is_ok() || matches!(result, Err(ToolError::Codec(_))));
    }
    // The last list entries are used: PNG index 99 is the 24-bit depth, flattening alpha
    let png = encode_converted(
        &translucent(),
        &ConverterOptions {
            png_bit_depth_index: 99,
            ..options(ConverterFormat::Png)
        },
    )
    .unwrap();
    assert_eq!(decode_image(&png, false).unwrap().data()[7], 255);
}

/// Covers: [F-T-12]
#[test]
fn a_converted_file_survives_a_real_write_and_read() {
    // Scenario: encode, write into the target folder, read back, decode
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    // Three formats, each with its own file name
    for (format, name) in [
        (ConverterFormat::Png, "convert.png"),
        (ConverterFormat::Webp, "convert.webp"),
        (ConverterFormat::Bmp, "convert.bmp"),
    ] {
        let image = gradient(33, 17);
        let bytes = encode_converted(
            &image,
            &ConverterOptions {
                bmp_bit_depth_index: 1,
                png_bit_depth_index: 1,
                ..options(format)
            },
        )
        .unwrap();
        let path = dir.join(name);
        std::fs::write(&path, &bytes).unwrap();
        let back = decode_image(&std::fs::read(&path).unwrap(), false).unwrap();
        assert_eq!(back.data(), image.data(), "{name}");
        std::fs::remove_file(&path).unwrap();
    }
}

/// Covers: [F-T-12]
#[test]
fn one_pixel_wide_pictures_encode_in_every_format() {
    // Edge: 1xN
    let strip = gradient(1, 300);
    // Every format decodes back to the same size
    for format in [
        ConverterFormat::Png,
        ConverterFormat::Jpeg,
        ConverterFormat::Webp,
        ConverterFormat::Gif,
        ConverterFormat::Bmp,
    ] {
        let bytes = encode_converted(&strip, &options(format)).unwrap();
        let back = decode_image(&bytes, false).unwrap();
        assert_eq!((back.width(), back.height()), (1, 300));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Icon converter
// ---------------------------------------------------------------------------------------------------------------------

/// The (width byte, offset, length) of every directory entry of an ICO file.
fn icon_entries(ico: &[u8]) -> Vec<(u8, usize, usize)> {
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    (0..count)
        .map(|i| {
            let e = &ico[6 + i * 16..6 + (i + 1) * 16];
            (
                e[0],
                u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize,
                u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize,
            )
        })
        .collect()
}

/// Covers: [F-T-16]
#[test]
fn the_icon_has_one_entry_per_distinct_size_in_ascending_order() {
    // Scenario: sizes given unsorted with a duplicate
    let ico = convert_to_icon(&gradient(40, 40), &[64, 16, 16, 256], IconBitDepth::Bit32).unwrap();
    // ICONDIR: reserved 0, type 1, count 3
    assert_eq!(&ico[..4], &[0, 0, 1, 0]);
    let entries = icon_entries(&ico);
    // 256 is stored as width byte 0
    assert_eq!(entries.iter().map(|e| e.0).collect::<Vec<_>>(), vec![16, 64, 0]);
    // The 256 entry is a PNG, the others are bitmaps
    let (_, offset, length) = entries[2];
    assert_eq!(&ico[offset..offset + 8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    assert_ne!(&ico[entries[0].1..entries[0].1 + 4], &[137, 80, 78, 71]);
    assert_eq!(offset + length, ico.len());
    // A real file round trip decodes
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("icon.ico");
    std::fs::write(&path, &ico).unwrap();
    assert!(decode_image(&std::fs::read(&path).unwrap(), false).is_ok());
    std::fs::remove_file(&path).unwrap();
}

/// Covers: [F-T-16]
#[test]
fn the_256_entry_fits_the_source_into_a_transparent_square() {
    // Scenario: a 2:1 source becomes a letterboxed square; its PNG matches the golden
    let ico = convert_to_icon(&halves(64, 32, RED, BLUE), &[256], IconBitDepth::Bit32).unwrap();
    let (_, offset, length) = icon_entries(&ico)[0];
    let square = decode_png(&ico[offset..offset + length]).unwrap();
    assert_eq!((square.width(), square.height()), (256, 256));
    let image = RgbaImage::new(256, 256, square.data().to_vec()).unwrap();
    // Bars above and below, picture in the middle, left red / right blue
    assert_eq!(px(&image, 128, 10), CLEAR);
    assert_eq!(px(&image, 128, 250), CLEAR);
    assert_eq!((px(&image, 20, 128), px(&image, 230, 128)), (RED, BLUE));
    golden("icon_256_letterbox", &image);
}

/// Covers: [F-T-16]
#[test]
fn icon_validation_no_size_unsupported_size_and_degenerate_sources() {
    let source = gradient(8, 8);
    // Failure path: nothing selected, and a size outside the six standard ones
    assert_eq!(
        convert_to_icon(&source, &[], IconBitDepth::Bit32).unwrap_err(),
        ToolError::NoIconSize
    );
    assert_eq!(
        convert_to_icon(&source, &[16, 20], IconBitDepth::Bit32).unwrap_err(),
        ToolError::UnsupportedIconSize(20)
    );
    assert_eq!(
        convert_to_icon(&source, &[0], IconBitDepth::Bit32).unwrap_err(),
        ToolError::UnsupportedIconSize(0)
    );
    // Edge: a 1x1 source and a 1x300 strip fill every standard size, at both depths
    let all = [16, 32, 48, 64, 128, 256];
    // Both depths accept every size
    for depth in [IconBitDepth::Bit32, IconBitDepth::Indexed8] {
        let one = convert_to_icon(&solid(1, 1, RED), &all, depth).unwrap();
        assert_eq!(icon_entries(&one).len(), 6);
        assert!(convert_to_icon(&gradient(1, 300), &all, depth).is_ok());
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The tool runner
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-T-09][F-T-10][F-T-11][F-T-12][F-T-14][F-T-15][F-T-16]
#[test]
fn the_runner_decodes_inputs_runs_each_tool_and_encodes_the_files() {
    let a = png_of(&halves(40, 20, RED, BLUE));
    let b = png_of(&solid(40, 20, GREEN));
    let inputs = [a.as_slice(), b.as_slice()];
    // Combine: one PNG plus the same bytes as the preview
    let combined = run_image_tool(&ImageToolRequest::Combine(CombinerOptions::default()), &inputs).unwrap();
    assert_eq!(combined.files.len(), 1);
    assert_eq!(combined.files[0].extension, "png");
    let image = decode_image(&combined.files[0].bytes, false).unwrap();
    assert_eq!((image.width(), image.height()), (40, 40));
    assert_eq!(
        combined.preview.as_deref(),
        Some(combined.files[0].bytes.as_slice())
    );
    // Resize: the first input only, jpg extension
    let resized = run_image_tool(
        &ImageToolRequest::Resize {
            width: 20,
            height: 10,
            mode: ResizeMode::Stretch,
            format: ResizeFormat::Jpeg,
            jpeg_quality: 90,
            background: [255, 255, 255, 255],
        },
        &inputs,
    )
    .unwrap();
    assert_eq!(resized.files[0].extension, "jpg");
    assert_eq!(decode_image(&resized.files[0].bytes, false).unwrap().width(), 20);
    // Convert: extension of the format, preview of the source
    let converted =
        run_image_tool(&ImageToolRequest::Convert(options(ConverterFormat::Bmp)), &inputs).unwrap();
    assert_eq!(converted.files[0].extension, "bmp");
    assert!(converted.preview.is_some());
    // Thumbnail, split and icon
    let thumb = run_image_tool(
        &ImageToolRequest::Thumbnail {
            width: 8,
            height: 8,
            quality: 80,
        },
        &inputs,
    )
    .unwrap();
    assert_eq!(thumb.files[0].extension, "jpg");
    let split = run_image_tool(&ImageToolRequest::Split { rows: 2, columns: 4 }, &inputs).unwrap();
    assert_eq!(split.files.len(), 8);
    assert!(split.files.iter().all(|f| f.extension == "png"));
    let icon = run_image_tool(
        &ImageToolRequest::Icon {
            sizes: vec![16, 32],
            bit_depth: IconBitDepth::Bit32,
        },
        &inputs,
    )
    .unwrap();
    assert_eq!(icon.files[0].extension, "ico");
    // Compare: no files, a diff preview and the counts
    let compared = run_image_tool(&ImageToolRequest::Compare, &inputs).unwrap();
    assert!(compared.files.is_empty());
    let summary = compared.comparison.unwrap();
    assert_eq!(summary.total_pixels, 800);
    // Red half differs from green, blue half too: nothing matches
    assert_eq!(summary.matching_pixels, 0);
    assert!(compared.preview.is_some());
}

/// Covers: [F-T-09][F-T-15]
#[test]
fn the_runner_reports_the_undecodable_input_and_missing_inputs() {
    let good = png_of(&solid(4, 4, RED));
    // Failure path: the second input is not a picture; it names itself (index 1)
    let bad = run_image_tool(
        &ImageToolRequest::Combine(CombinerOptions::default()),
        &[good.as_slice(), &[1, 2, 3]],
    );
    assert_eq!(bad.unwrap_err(), ToolError::Input { index: 1 });
    // One picture combine into nothing; no picture at all is an error for the single-input tools
    let one = run_image_tool(
        &ImageToolRequest::Combine(CombinerOptions::default()),
        &[good.as_slice()],
    )
    .unwrap();
    assert!(one.files.is_empty() && one.preview.is_none());
    assert_eq!(
        run_image_tool(&ImageToolRequest::Split { rows: 2, columns: 2 }, &[]).unwrap_err(),
        ToolError::TooFewImages
    );
    // Comparing needs two pictures
    assert_eq!(
        run_image_tool(&ImageToolRequest::Compare, &[good.as_slice()]).unwrap_err(),
        ToolError::TooFewImages
    );
}
