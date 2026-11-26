//! Port of `$TS packages/core/test/features/tile-picture.test.ts` (card R3-14, thumbnails/tile).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_beautify::{TILE_BOX, TileBox, fit_within, scale_to_fit};
use sx_raster::RgbaImage;

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, (0..width * height).flat_map(|_| c).collect()).expect("buffer")
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn tile_box_is_320_by_240() {
    // Ported: $TS tile-picture.test.ts "is the 320 × 240 box the main window and the picture history already use"
    assert_eq!(
        TILE_BOX,
        TileBox {
            width: 320,
            height: 240
        }
    );
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn fit_within_keeps_proportions_and_never_enlarges() {
    // Ported: $TS tile-picture.test.ts "keeps the proportions, fits the box, and never enlarges"
    // Width decides, height decides, already smaller, and a one-pixel strip
    assert_eq!(fit_within(2560, 1440, TILE_BOX), (320, 180));
    assert_eq!(fit_within(1000, 4000, TILE_BOX), (60, 240));
    assert_eq!(fit_within(100, 50, TILE_BOX), (100, 50));
    assert_eq!(fit_within(10_000, 1, TILE_BOX), (320, 1));
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn fit_within_edge_cases() {
    // A zero-sized picture has nothing to fit: it stays 1x1 rather than dividing by zero
    assert_eq!(fit_within(0, 0, TILE_BOX), (1, 1));
    // An empty box shrinks to the 1 pixel minimum
    assert_eq!(fit_within(100, 100, TileBox { width: 0, height: 0 }), (1, 1));
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn scale_to_fit_returns_a_fitting_picture_unchanged() {
    // Ported: $TS tile-picture.test.ts "returns a picture that already fits as the very same object"
    let small = solid(100, 50, [1, 2, 3, 255]);
    let same = scale_to_fit(&small, TILE_BOX);
    // Borrowed means nothing was copied
    assert!(matches!(same, std::borrow::Cow::Borrowed(p) if std::ptr::eq(p, &small)));
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn scale_to_fit_averages_the_covered_area() {
    // Ported: $TS tile-picture.test.ts "averages the area each output pixel covers ..."
    // 4x4 with a red left half and a blue right half into 2x2: every output pixel sits inside one colour
    let mut data = Vec::new();
    // Build the image row by row (4 rows)
    for _ in 0..4 {
        // Walk each column of the row
        for x in 0..4 {
            // Left half (x < 2) is red, right half is blue
            data.extend_from_slice(if x < 2 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
    }
    let halves = RgbaImage::new(4, 4, data).unwrap();
    let two = scale_to_fit(&halves, TileBox { width: 2, height: 2 });
    assert_eq!((two.width(), two.height()), (2, 2));
    assert_eq!(&two.data()[0..4], &[255, 0, 0, 255]);
    assert_eq!(&two.data()[4..8], &[0, 0, 255, 255]);
    // A 3-pixel row [0, 90, 180] into 2 pixels: the first covers 1 and 1/2 pixels, the second 1/2 and 1 -> 30 and 150
    let row = RgbaImage::new(3, 1, vec![0, 0, 0, 255, 90, 90, 90, 255, 180, 180, 180, 255]).unwrap();
    let blended = scale_to_fit(&row, TileBox { width: 2, height: 1 });
    assert_eq!((blended.data()[0], blended.data()[4]), (30, 150));
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn scale_to_fit_keeps_transparency() {
    // Ported: $TS tile-picture.test.ts "keeps transparency: a transparent pixel does not tint its neighbour ..."
    // An opaque blue pixel next to a fully transparent red one, scaled into one pixel
    let pair = RgbaImage::new(2, 1, vec![0, 0, 255, 255, 255, 0, 0, 0]).unwrap();
    let one = scale_to_fit(&pair, TileBox { width: 1, height: 1 });
    // The colour is the blue, the alpha is the mean of 255 and 0 (127.5 rounds half to even = 128)
    assert_eq!(one.data(), &[0, 0, 255, 128]);
}

/// Covers: [F-TASK-28][PS-01]
#[test]
fn scale_to_fit_keeps_a_flat_screen_flat() {
    // Ported: $TS tile-picture.test.ts "scales a large screen to the tile size with a flat area staying exactly flat"
    let screen = solid(2560, 1440, [10, 120, 230, 255]);
    let tile = scale_to_fit(&screen, TILE_BOX);
    assert_eq!((tile.width(), tile.height()), (320, 180));
    assert_eq!(&tile.data()[..4], &[10, 120, 230, 255]);
    assert_eq!(&tile.data()[tile.data().len() - 4..], &[10, 120, 230, 255]);
}
