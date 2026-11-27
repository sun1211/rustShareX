//! Ported from `$TS packages/core/test/tools/image-tools.test.ts` and `image-comparer.test.ts`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::missing_docs_in_private_items
)]

use sx_raster::RgbaImage;
use sx_tools_image::{
    CombinerAlignment, CombinerOptions, CombinerOrientation, ConverterFormat, ConverterOptions, Rect,
    ResizeFormat, Size, add_existing_files, batch_output_path, can_combine, can_convert,
    can_generate_thumbnails, can_resize, can_split, combine_path, compare_images, comparer_preview_size,
    converter_extension, converter_output_path, default_split_output_folder, directory_of,
    file_name_without_extension, fill_source_rect, fit_destination_rect, grid_size, has_background_color,
    has_quality, is_identical, move_item, plan_combine, remove_selected, resizer_output_path, split_image,
    split_output_paths, thumbnail_source_rect, thumbnailer_output_path, tile_size, tool_preview_size,
    with_extension,
};

fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|i| (*i).to_owned()).collect()
}

/// Covers: [F-T-09]
#[test]
fn path_helpers_work_with_both_separator_styles() {
    // Ported: names, folders and extensions of Windows and POSIX paths
    assert_eq!(
        file_name_without_extension("C:\\pics\\photo.final.png"),
        "photo.final"
    );
    assert_eq!(file_name_without_extension("/home/u/.hidden"), ".hidden");
    assert_eq!(file_name_without_extension("noext"), "noext");
    assert_eq!(directory_of("C:\\pics\\photo.png"), "C:\\pics");
    assert_eq!(directory_of("/photo.png"), "/");
    assert_eq!(directory_of("photo.png"), "");
    assert_eq!(combine_path("C:\\out", "a.png"), "C:\\out\\a.png");
    assert_eq!(combine_path("/out/", "a.png"), "/out/a.png");
    assert_eq!(combine_path("/out", "/abs/a.png"), "/abs/a.png");
    assert_eq!(combine_path("", "a.png"), "a.png");
    assert_eq!(with_extension("/x.y/name", "jpg"), "/x.y/name.jpg");
    assert_eq!(with_extension("/x/name.png", ".jpg"), "/x/name.jpg");
}

/// Covers: [F-T-09][F-T-10]
#[test]
fn output_names_replace_every_filename_token_and_take_the_format_extension() {
    // Ported: resizer, converter and thumbnailer names
    assert_eq!(
        batch_output_path("/out", "$filename_resized", "/in/Cat.jpeg", "png"),
        "/out/Cat_resized.png"
    );
    assert_eq!(
        batch_output_path("/out", "$filename-$filename", "/in/a.png", "jpg"),
        "/out/a-a.jpg"
    );
    // The replacement is case sensitive
    assert_eq!(
        batch_output_path("/out", "$FILENAME", "/in/a.png", "png"),
        "/out/$FILENAME.png"
    );
    assert_eq!(
        resizer_output_path("/out", "$filename_resized", "/in/a.png", ResizeFormat::Jpeg),
        "/out/a_resized.jpg"
    );
    assert_eq!(
        converter_output_path("/out", "$filename_converted", "/in/a.png", ConverterFormat::Webp),
        "/out/a_converted.webp"
    );
    assert_eq!(
        thumbnailer_output_path("/out", "$filename_th", "/in/a.png"),
        "/out/a_th.jpg"
    );
}

/// Covers: [F-T-09]
#[test]
fn the_file_list_keeps_existing_files_removes_the_selection_and_moves_items() {
    // Ported: add, remove, move
    let exists = |p: &str| p != "/missing.png";
    assert_eq!(
        add_existing_files(&s(&["a"]), Some(&s(&["b", "/missing.png", "c", "b"])), &exists),
        s(&["a", "b", "c", "b"])
    );
    assert_eq!(add_existing_files(&s(&["a"]), None, &exists), s(&["a"]));
    assert_eq!(
        remove_selected(&s(&["a", "b", "c"]), &s(&["a", "c"]), Some("b")),
        s(&["b"])
    );
    assert_eq!(
        remove_selected(&s(&["a", "b", "c"]), &[], Some("b")),
        s(&["a", "c"])
    );
    assert_eq!(remove_selected(&s(&["a", "b"]), &[], None), s(&["a", "b"]));
    assert_eq!(
        move_item(&s(&["a", "b", "c"]), Some("c"), -1),
        s(&["a", "c", "b"])
    );
    assert_eq!(
        move_item(&s(&["a", "b", "c"]), Some("a"), -1),
        s(&["a", "b", "c"])
    );
    assert_eq!(move_item(&s(&["a", "b", "c"]), Some("c"), 1), s(&["a", "b", "c"]));
    assert_eq!(
        move_item(&s(&["a", "b", "c"]), Some("zzz"), 1),
        s(&["a", "b", "c"])
    );
}

/// Covers: [F-T-09]
#[test]
fn preview_sizes_are_capped_at_1600_on_the_larger_side() {
    // Ported: small and big sizes
    assert_eq!(
        tool_preview_size(800, 600),
        Size {
            width: 800,
            height: 600
        }
    );
    assert_eq!(
        tool_preview_size(3200, 1800),
        Size {
            width: 1600,
            height: 900
        }
    );
    assert_eq!(
        tool_preview_size(1, 4000),
        Size {
            width: 1,
            height: 1600
        }
    );
}

fn sizes() -> Vec<Size> {
    vec![
        Size {
            width: 100,
            height: 40,
        },
        Size {
            width: 60,
            height: 80,
        },
        Size {
            width: 80,
            height: 20,
        },
    ]
}

fn rect(x: i64, y: i64, width: i64, height: i64) -> Rect<i64> {
    Rect { x, y, width, height }
}

/// Covers: [F-T-09]
#[test]
fn combiner_defaults_and_can_combine_match_the_original() {
    // Ported: defaults are vertical, left, no space, no wrap, auto fill
    let o = CombinerOptions::default();
    assert_eq!(
        (
            o.orientation,
            o.alignment,
            o.space,
            o.wrap_after,
            o.auto_fill_background
        ),
        (
            CombinerOrientation::Vertical,
            CombinerAlignment::LeftOrTop,
            0,
            0,
            true
        )
    );
    assert!(can_combine(2, false));
    assert!(!can_combine(1, false));
    assert!(!can_combine(3, true));
}

/// Covers: [F-T-09]
#[test]
fn stacks_vertically_and_aligns_inside_the_widest_image() {
    // Ported: three alignments of a vertical stack with 5 px spacing
    let left = plan_combine(
        &sizes(),
        &CombinerOptions {
            space: 5,
            ..CombinerOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        left.rects,
        vec![rect(0, 0, 100, 40), rect(0, 45, 60, 80), rect(0, 130, 80, 20)]
    );
    assert_eq!((left.width, left.height), (100, 150));
    let center = plan_combine(
        &sizes(),
        &CombinerOptions {
            alignment: CombinerAlignment::Center,
            ..CombinerOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        center.rects.iter().map(|r| r.x).collect::<Vec<_>>(),
        vec![0, 20, 10]
    );
    let right = plan_combine(
        &sizes(),
        &CombinerOptions {
            alignment: CombinerAlignment::RightOrBottom,
            ..CombinerOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        right.rects.iter().map(|r| r.x).collect::<Vec<_>>(),
        vec![0, 40, 20]
    );
}

/// Covers: [F-T-09]
#[test]
fn lays_out_horizontally_with_alignment_on_the_tallest_image() {
    // Ported: a horizontal row
    let o = CombinerOptions {
        orientation: CombinerOrientation::Horizontal,
        alignment: CombinerAlignment::Center,
        space: 10,
        ..CombinerOptions::default()
    };
    let row = plan_combine(&sizes(), &o).unwrap();
    assert_eq!(
        row.rects,
        vec![rect(0, 20, 100, 40), rect(110, 0, 60, 80), rect(180, 30, 80, 20)]
    );
    assert_eq!((row.width, row.height), (260, 80));
}

/// Covers: [F-T-09]
#[test]
fn wraps_after_n_images_into_rows_or_columns() {
    // Ported: wrap after two images
    let h = CombinerOptions {
        orientation: CombinerOrientation::Horizontal,
        wrap_after: 2,
        space: 4,
        ..CombinerOptions::default()
    };
    assert_eq!(
        plan_combine(&sizes(), &h).unwrap().rects,
        vec![rect(0, 0, 100, 40), rect(104, 0, 60, 80), rect(0, 84, 80, 20)]
    );
    let v = CombinerOptions {
        wrap_after: 2,
        space: 4,
        ..CombinerOptions::default()
    };
    let columns = plan_combine(&sizes(), &v).unwrap();
    assert_eq!(
        columns.rects,
        vec![rect(0, 0, 100, 40), rect(0, 44, 60, 80), rect(104, 0, 80, 20)]
    );
    assert_eq!((columns.width, columns.height), (184, 124));
    // Edge: nothing to place
    assert!(plan_combine(&[], &v).is_none());
}

/// Covers: [F-T-10]
#[test]
fn splitting_rules_tile_sizes_and_names() {
    // Ported: grid rules
    assert!(!can_split(false, true, true, 1, 1));
    assert!(can_split(false, true, true, 2, 1));
    assert!(!can_split(true, true, true, 2, 2));
    assert!(!can_split(false, false, true, 2, 2));
    assert_eq!(
        tile_size(100, 50, 3, 7),
        Size {
            width: 14,
            height: 16
        }
    );
    assert_eq!(grid_size(2.9, 3.2), (2, 3));
    assert_eq!(
        split_output_paths("/in/photo.png", "/out", 3),
        s(&["/out/photo1.png", "/out/photo2.png", "/out/photo3.png"])
    );
    assert_eq!(default_split_output_folder("", "/in"), "/in");
    assert_eq!(default_split_output_folder("/chosen", "/in"), "/chosen");
}

fn gradient(width: u32, height: u32) -> RgbaImage {
    // Pixel bytes, row by row
    let mut data = Vec::new();
    // Rows
    for y in 0..height {
        // Columns: colour encodes the position
        for x in 0..width {
            data.extend([x as u8, y as u8, 7, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// Covers: [F-T-10]
#[test]
fn split_image_cuts_row_by_row_and_drops_the_remainder() {
    // Ported: SplitImage tiles are exact crops numbered row by row; extra pixels at the right/bottom are dropped
    let tiles = split_image(&gradient(7, 5), 2, 3);
    assert_eq!(tiles.len(), 6);
    assert_eq!((tiles[0].width(), tiles[0].height()), (2, 2));
    // Tile 1 (row 0, column 1) starts at x = 2
    assert_eq!(&tiles[1].data()[..4], &[2, 0, 7, 255]);
    // Tile 3 (row 1, column 0) starts at y = 2
    assert_eq!(&tiles[3].data()[..4], &[0, 2, 7, 255]);
    // Edge: counts below 1 are treated as 1
    assert_eq!(split_image(&gradient(4, 4), 0, 0).len(), 1);
}

/// Covers: [F-T-10]
#[test]
fn resizer_fill_crops_and_fit_letterboxes_with_integer_rounding() {
    // Ported: a 200x100 source into 100x100 and a 10x10 one into 5x100
    assert_eq!(
        fill_source_rect(200.0, 100.0, 100.0, 100.0),
        Rect {
            x: 50.0,
            y: 0.0,
            width: 100.0,
            height: 100.0
        }
    );
    assert_eq!(
        fill_source_rect(100.0, 200.0, 100.0, 100.0),
        Rect {
            x: 0.0,
            y: 50.0,
            width: 100.0,
            height: 100.0
        }
    );
    assert_eq!(fit_destination_rect(200, 100, 100, 100), rect(0, 25, 100, 50));
    assert_eq!(fit_destination_rect(10, 10, 5, 100), rect(0, 47, 5, 5));
    assert!(can_resize(false, 1, 10, 10, true, "$filename_x"));
    assert!(!can_resize(false, 0, 10, 10, true, "x"));
    assert!(!can_resize(false, 1, 0, 10, true, "x"));
    assert!(!can_resize(false, 1, 10, 10, false, "x"));
    assert!(!can_resize(false, 1, 10, 10, true, "  "));
}

/// Covers: [F-T-10]
#[test]
fn converter_extensions_quality_and_background_rules() {
    // Ported: format switches
    let ext: Vec<_> = [
        ConverterFormat::Png,
        ConverterFormat::Jpeg,
        ConverterFormat::Webp,
        ConverterFormat::Gif,
        ConverterFormat::Bmp,
    ]
    .into_iter()
    .map(converter_extension)
    .collect();
    assert_eq!(ext, vec!["png", "jpg", "webp", "gif", "bmp"]);
    assert_eq!(
        (
            has_quality(ConverterFormat::Jpeg),
            has_quality(ConverterFormat::Webp),
            has_quality(ConverterFormat::Png)
        ),
        (true, true, false)
    );
    let d = ConverterOptions::default();
    assert_eq!(
        (
            d.quality,
            d.png_compression_level,
            d.output_file_name.as_str(),
            d.gif_quality.as_str()
        ),
        (90, 1, "$filename_converted", "Adaptive")
    );
    // PNG automatic / 24 bit and BMP 24 bit need a background, 32 bit does not; JPEG always; GIF and WebP never
    let with = |format, png, bmp| ConverterOptions {
        format,
        png_bit_depth_index: png,
        bmp_bit_depth_index: bmp,
        ..ConverterOptions::default()
    };
    assert!(has_background_color(&with(ConverterFormat::Jpeg, 0, 2)));
    assert!(!has_background_color(&with(ConverterFormat::Png, 1, 2)));
    assert!(has_background_color(&with(ConverterFormat::Png, 2, 2)));
    assert!(has_background_color(&with(ConverterFormat::Bmp, 0, 2)));
    assert!(!has_background_color(&with(ConverterFormat::Bmp, 0, 1)));
    // Edge: an out-of-range index clamps to the last depth (24 bit)
    assert!(has_background_color(&with(ConverterFormat::Png, 99, 2)));
    assert!(!has_background_color(&with(ConverterFormat::Gif, 0, 2)));
    assert!(can_convert(false, 2, true, "$filename_c"));
    assert!(!can_convert(true, 2, true, "$filename_c"));
}

/// Covers: [F-T-10]
#[test]
fn thumbnailer_rules_and_cover_crop() {
    // Ported: enabling rules; the crop covers the target with its aspect ratio, centred
    assert!(can_generate_thumbnails(false, 1, 150, 150, true, "$filename_th"));
    assert!(!can_generate_thumbnails(false, 1, 150, 0, true, "$filename_th"));
    assert_eq!(
        thumbnail_source_rect(200, 100, 100, 100),
        Some(Rect {
            x: 50.0,
            y: 0.0,
            width: 100.0,
            height: 100.0
        })
    );
    // Edge: a size below 1 has no crop (the original throws)
    assert_eq!(thumbnail_source_rect(200, 100, 0, 100), None);
}

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, c.repeat((width * height) as usize)).unwrap()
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

/// Covers: [F-T-15]
#[test]
fn identical_images_match_completely_and_the_diff_is_black() {
    // Ported: two equal pictures
    let r = compare_images(
        &solid(4, 3, [10, 20, 30, 255]),
        &solid(4, 3, [10, 20, 30, 255]),
        2048,
    )
    .unwrap();
    assert_eq!(
        (r.matching_pixels, r.total_pixels, r.similarity_percentage),
        (12, 12, 100.0)
    );
    assert_eq!(
        (r.diff.width(), r.diff.height(), px(&r.diff, 2, 1)),
        (4, 3, [0, 0, 0, 255])
    );
    assert!(is_identical(r.similarity_percentage));
}

/// Covers: [F-T-15]
#[test]
fn differing_pixels_turn_white_and_lower_the_similarity() {
    // Ported: one changed pixel out of ten
    let a = solid(5, 2, [100, 100, 100, 255]);
    let mut data = a.data().to_vec();
    data[3 * 4] = 101;
    let b = RgbaImage::new(5, 2, data).unwrap();
    let r = compare_images(&a, &b, 2048).unwrap();
    assert_eq!(
        (r.matching_pixels, r.total_pixels, r.similarity_percentage),
        (9, 10, 90.0)
    );
    assert_eq!(px(&r.diff, 3, 0), [255, 255, 255, 255]);
    assert_eq!(px(&r.diff, 2, 0), [0, 0, 0, 255]);
    assert!(!is_identical(90.0));
}

/// Covers: [F-T-15]
#[test]
fn the_area_outside_the_overlap_counts_as_different() {
    // Ported: a 4x2 and a 2x4 picture of the same color
    let r = compare_images(&solid(4, 2, [5, 5, 5, 255]), &solid(2, 4, [5, 5, 5, 255]), 2048).unwrap();
    assert_eq!((r.total_pixels, r.matching_pixels), (16, 4));
    assert_eq!((r.diff.width(), r.diff.height()), (4, 4));
    assert_eq!(px(&r.diff, 0, 0), [0, 0, 0, 255]);
    assert_eq!(px(&r.diff, 1, 1), [0, 0, 0, 255]);
    assert_eq!(px(&r.diff, 3, 0), [255, 255, 255, 255]);
    assert_eq!(px(&r.diff, 0, 3), [255, 255, 255, 255]);
}

/// Covers: [F-T-15]
#[test]
fn transparent_pixels_compare_premultiplied() {
    // Ported: hidden colors of fully transparent pixels do not matter
    let r = compare_images(&solid(2, 2, [255, 0, 0, 0]), &solid(2, 2, [0, 0, 255, 0]), 2048).unwrap();
    assert_eq!(r.similarity_percentage, 100.0);
}

/// Covers: [F-T-15]
#[test]
fn the_preview_scales_to_the_cap_and_maps_source_pixels() {
    // Ported: 8x4 with a cap of 4 gives a 4x2 preview; one differing pixel at x = 5, y = 1
    let a = solid(8, 4, [0, 0, 0, 255]);
    let mut data = a.data().to_vec();
    data[(8 + 5) * 4..(8 + 5) * 4 + 4].copy_from_slice(&[9, 9, 9, 255]);
    let b = RgbaImage::new(8, 4, data).unwrap();
    let r = compare_images(&a, &b, 4).unwrap();
    assert_eq!((r.diff.width(), r.diff.height()), (4, 2));
    assert_eq!(r.matching_pixels, 31);
    assert_eq!(px(&r.diff, 2, 0), [255, 255, 255, 255]);
    assert_eq!(px(&r.diff, 2, 1), [0, 0, 0, 255]);
    // Edge: a zero cap is refused
    assert!(compare_images(&a, &b, 0).is_none());
    assert_eq!(
        comparer_preview_size(4096, 1024, 2048),
        Size {
            width: 2048,
            height: 512
        }
    );
    assert_eq!(
        comparer_preview_size(100, 50, 2048),
        Size {
            width: 100,
            height: 50
        }
    );
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// Covers: [F-T-09]
        #[test]
        fn combine_plan_has_no_overlap_and_covers_every_image(
            dims in proptest::collection::vec((1_i64..40, 1_i64..40), 1..8),
            wrap in 0_i64..4,
            space in 0_i64..6,
            horizontal in any::<bool>(),
        ) {
            // Property: every placed rectangle lies inside the canvas and no two rectangles overlap
            let sizes: Vec<Size> = dims.iter().map(|(w, h)| Size { width: *w as u32, height: *h as u32 }).collect();
            let o = CombinerOptions {
                orientation: if horizontal { CombinerOrientation::Horizontal } else { CombinerOrientation::Vertical },
                space,
                wrap_after: wrap,
                ..CombinerOptions::default()
            };
            let plan = plan_combine(&sizes, &o).unwrap();
            for (i, a) in plan.rects.iter().enumerate() {
                prop_assert!(a.x >= 0 && a.y >= 0 && a.x + a.width <= plan.width && a.y + a.height <= plan.height);
                for b in &plan.rects[i + 1..] {
                    let apart = a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
                    prop_assert!(apart);
                }
            }
        }

        /// Covers: [F-T-15]
        #[test]
        fn comparing_an_image_with_itself_is_always_identical(w in 1_u32..12, h in 1_u32..12) {
            // Property: self comparison is 100 % for any size
            let img = gradient(w, h);
            let r = compare_images(&img, &img, 2048).unwrap();
            prop_assert!(is_identical(r.similarity_percentage));
        }
    }
}
