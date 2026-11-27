//! Ported from `$TS packages/core/test/scrolling/stitch.test.ts` and `test/imaging/stitch.test.ts`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::missing_docs_in_private_items
)]

use sx_raster::RgbaImage;
use sx_stitching::{
    DisplayFrame, FrameBounds, ScrollingCaptureStatus, ScrollingStitcher, StitchOptions, combine_frame,
    create_stitch_state, images_equal, rows_equal, stitch_frames,
};

const WIDTH: usize = 200;

/// Deterministic, row-unique pixel values: every row of a page differs from every other row.
fn page_row(y: usize) -> Vec<u8> {
    // Base bytes of the row
    let b0 = (y * 37 + 11) & 255;
    let b1 = (y * 91 + 5) & 255;
    let b2 = (y >> 8) & 255;
    let mut row = Vec::new();
    // Vary along the row too, so a row only matches itself
    for x in 0..WIDTH {
        row.extend([(b0 ^ (x & 7)) as u8, b1 as u8, ((b2 + y) & 255) as u8, 255]);
    }
    row
}

fn image_of(rows: &[Vec<u8>]) -> RgbaImage {
    RgbaImage::new(WIDTH as u32, rows.len() as u32, rows.concat()).unwrap()
}

fn page(height: usize) -> Vec<Vec<u8>> {
    (0..height).map(page_row).collect()
}

fn footer_row(r: usize) -> Vec<u8> {
    (0..WIDTH).flat_map(|_| [200, (10 + r) as u8, 10, 255]).collect()
}

/// A frame as the screen shows it: a window of `height` rows starting at `offset`, with an optional fixed footer.
fn frame(rows: &[Vec<u8>], offset: usize, height: usize, footer: usize) -> RgbaImage {
    let mut out: Vec<Vec<u8>> = rows[offset..offset + height - footer].to_vec();
    out.extend((0..footer).map(footer_row));
    image_of(&out)
}

fn rows_of(img: &RgbaImage) -> Vec<Vec<u8>> {
    img.data().chunks(WIDTH * 4).map(<[u8]>::to_vec).collect()
}

const AUTO: StitchOptions = StitchOptions {
    auto_ignore_bottom_edge: true,
};

fn tiny(bytes: &[u8]) -> RgbaImage {
    RgbaImage::new(2, 1, bytes.to_vec()).unwrap()
}

/// Covers: [F-SCR-04]
#[test]
fn compares_byte_ranges_and_refuses_ranges_outside_the_data() {
    // Ported: compares byte ranges and refuses ranges outside the data
    let a = tiny(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let b = tiny(&[0, 0, 3, 4, 5, 6, 0, 0]);
    assert!(rows_equal(&a, 2, &b, 2, 4));
    assert!(!rows_equal(&a, 0, &b, 0, 4));
    assert!(!rows_equal(&a, 6, &b, 6, 4));
    assert!(!rows_equal(&a, -1, &b, 0, 1));
    // Edge: a count that would overflow the offset arithmetic
    assert!(!rows_equal(&a, 1, &b, 1, usize::MAX));
}

/// Covers: [F-SCR-04]
#[test]
fn identical_images_are_the_end_of_the_page() {
    // Ported: treats identical images as the end of the page and anything else as not
    let rows = page(10);
    assert!(images_equal(Some(&image_of(&rows)), Some(&image_of(&rows))));
    assert!(!images_equal(Some(&image_of(&rows)), Some(&image_of(&page(11)))));
    let mut changed = rows[..9].to_vec();
    changed.push(page_row(99));
    assert!(!images_equal(Some(&image_of(&rows)), Some(&image_of(&changed))));
    assert!(!images_equal(None, Some(&image_of(&rows))));
    assert!(!images_equal(Some(&image_of(&rows)), None));
}

/// Covers: [F-SCR-04][FS-12-01]
#[test]
fn reproduces_a_page_from_overlapping_frames_exactly() {
    // Ported: a 900-row page seen through a 300-row window scrolled 200 rows at a time
    let rows = page(900);
    let mut stitcher = ScrollingStitcher::new(AUTO);
    // Feed each scroll position in order
    for offset in [0, 200, 400, 600] {
        assert!(stitcher.add(&frame(&rows, offset, 300, 0)));
    }
    assert_eq!(stitcher.status(), ScrollingCaptureStatus::Successful);
    assert_eq!(rows_of(stitcher.result().unwrap()), rows);
}

/// Covers: [F-SCR-04][FS-12-01]
#[test]
fn a_sticky_footer_is_kept_once_at_the_end_and_never_repeated() {
    // Ported: 30 fixed footer rows inside each 300-row window, 150 rows of scrolling per step
    let rows = page(900);
    let footer = 30;
    let mut stitcher = ScrollingStitcher::new(AUTO);
    // Feed each scroll position in order
    for offset in [0, 150, 300, 450] {
        assert!(stitcher.add(&frame(&rows, offset, 300, footer)));
    }
    let mut expected = rows[..450 + 300 - footer].to_vec();
    expected.extend((0..footer).map(footer_row));
    assert_eq!(rows_of(stitcher.result().unwrap()), expected);
    assert_eq!(stitcher.status(), ScrollingCaptureStatus::Successful);
}

/// Covers: [F-SCR-04][FS-12-04]
#[test]
fn stitching_works_with_automatic_bottom_edge_detection_off() {
    // Ported: fixed 50-row default still covers the 30-row footer
    let rows = page(900);
    let mut stitcher = ScrollingStitcher::new(StitchOptions {
        auto_ignore_bottom_edge: false,
    });
    // Two scroll positions are enough here
    for offset in [0, 150] {
        stitcher.add(&frame(&rows, offset, 300, 30));
    }
    assert!(stitcher.result().unwrap().height() > 0);
    assert_ne!(stitcher.status(), ScrollingCaptureStatus::Failed);
}

/// Covers: [F-SCR-04][FS-12-01]
#[test]
fn an_identical_frame_is_detected_as_the_end_before_it_is_added() {
    // Ported: end of page
    let rows = page(500);
    let mut stitcher = ScrollingStitcher::new(AUTO);
    let first = frame(&rows, 0, 300, 0);
    let last = frame(&rows, 200, 300, 0);
    assert!(!stitcher.is_end(&first));
    stitcher.add(&first);
    assert!(!stitcher.is_end(&last));
    stitcher.add(&last);
    assert!(stitcher.is_end(&frame(&rows, 200, 300, 0)));
    assert_eq!(rows_of(stitcher.result().unwrap()), rows);
}

/// Covers: [F-SCR-04]
#[test]
fn the_first_frame_becomes_the_result() {
    // Ported: the first frame becomes the result as a copy
    let first = frame(&page(300), 0, 300, 0);
    let state = combine_frame(&create_stitch_state(), &first, AUTO);
    assert_eq!(state.status, ScrollingCaptureStatus::Successful);
    assert_eq!(state.result.as_ref().unwrap().data(), first.data());
}

/// Covers: [F-SCR-04]
#[test]
fn an_unmatched_frame_fails_the_capture_and_keeps_the_earlier_result() {
    // Ported: a frame that matches nothing
    let rows = page(900);
    let mut stitcher = ScrollingStitcher::new(AUTO);
    stitcher.add(&frame(&rows, 0, 300, 0));
    let unrelated = image_of(&(0..300).map(|y| page_row(5000 + y)).collect::<Vec<_>>());
    assert!(!stitcher.add(&unrelated));
    assert_eq!(stitcher.status(), ScrollingCaptureStatus::Failed);
    assert_eq!(rows_of(stitcher.result().unwrap()), rows[..300].to_vec());
}

/// Covers: [F-SCR-04]
#[test]
fn a_frame_without_match_after_a_good_one_uses_the_best_guess_and_is_partial() {
    // Ported: best guess falls back to the earlier match position
    let rows = page(1200);
    let mut stitcher = ScrollingStitcher::new(AUTO);
    stitcher.add(&frame(&rows, 0, 300, 0));
    stitcher.add(&frame(&rows, 200, 300, 0));
    assert_eq!(stitcher.status(), ScrollingCaptureStatus::Successful);
    let glitch = image_of(&(0..300).map(|y| page_row(7000 + y)).collect::<Vec<_>>());
    assert!(stitcher.add(&glitch));
    assert_eq!(stitcher.status(), ScrollingCaptureStatus::PartiallySuccessful);
    assert!(stitcher.result().unwrap().height() > 500);
}

/// Covers: [F-SCR-04]
#[test]
fn frames_of_another_width_cannot_be_stitched() {
    // Ported: frames of another width
    let narrow = RgbaImage::new(100, 300, vec![0; 100 * 300 * 4]).unwrap();
    let state = combine_frame(&create_stitch_state(), &frame(&page(300), 0, 300, 0), AUTO);
    assert_eq!(
        combine_frame(&state, &narrow, AUTO).status,
        ScrollingCaptureStatus::Failed
    );
}

fn solid(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, color.repeat((width * height) as usize)).unwrap()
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

/// Covers: [F-CAP-06]
#[test]
fn joins_two_side_by_side_displays_exactly() {
    // Ported: union bounds and the pixels of each frame are exact; the gap stays transparent
    let joined = stitch_frames(&[
        DisplayFrame {
            image: solid(4, 3, [255, 0, 0, 255]),
            bounds: FrameBounds {
                x: 0,
                y: 0,
                width: 4,
                height: 3,
            },
        },
        DisplayFrame {
            image: solid(2, 2, [0, 0, 255, 255]),
            bounds: FrameBounds {
                x: 4,
                y: 1,
                width: 2,
                height: 2,
            },
        },
    ])
    .unwrap();
    assert_eq!(
        joined.bounds,
        FrameBounds {
            x: 0,
            y: 0,
            width: 6,
            height: 3
        }
    );
    assert_eq!(px(&joined.image, 0, 0), [255, 0, 0, 255]);
    assert_eq!(px(&joined.image, 5, 2), [0, 0, 255, 255]);
    assert_eq!(px(&joined.image, 5, 0), [0, 0, 0, 0]);
}

/// Covers: [F-CAP-06]
#[test]
fn a_negative_origin_and_no_frames_are_handled() {
    // Ported: a display left of the primary; no frames give nothing
    let joined = stitch_frames(&[
        DisplayFrame {
            image: solid(2, 2, [10, 10, 10, 255]),
            bounds: FrameBounds {
                x: -2,
                y: 0,
                width: 2,
                height: 2,
            },
        },
        DisplayFrame {
            image: solid(2, 2, [20, 20, 20, 255]),
            bounds: FrameBounds {
                x: 0,
                y: 0,
                width: 2,
                height: 2,
            },
        },
    ])
    .unwrap();
    assert_eq!(
        joined.bounds,
        FrameBounds {
            x: -2,
            y: 0,
            width: 4,
            height: 2
        }
    );
    assert_eq!(px(&joined.image, 0, 0), [10, 10, 10, 255]);
    assert_eq!(px(&joined.image, 3, 1), [20, 20, 20, 255]);
    assert!(stitch_frames(&[]).is_none());
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        /// Covers: [F-SCR-04]
        #[test]
        fn any_overlapping_scroll_reproduces_the_page(step in 60_usize..200, frames in 2_usize..5) {
            // Property: windows of 300 rows moved by `step` (< half window) rebuild the page exactly
            let total = 300 + step * (frames - 1);
            let rows = page(total);
            let mut stitcher = ScrollingStitcher::new(AUTO);
            for i in 0..frames {
                prop_assert!(stitcher.add(&frame(&rows, i * step, 300, 0)));
            }
            prop_assert_eq!(rows_of(stitcher.result().unwrap()), rows);
        }

        /// Covers: [F-SCR-04]
        #[test]
        fn row_compare_never_panics(a in -5_i64..40, b in -5_i64..40, count in 0_usize..64) {
            // Property: any offsets and counts answer true/false without panicking
            let x = tiny(&[1; 8]);
            let _ = rows_equal(&x, a, &x, b, count);
        }
    }
}
