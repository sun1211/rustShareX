//! A picture can sit on a buffer it shares with its maker (plan v6 card L2): no copy between a capture frame, a blob and the
//! pipeline. The pictures stay read-only, so sharing cannot show: a step that changes one makes a new one.
//!
//! Spec: card L2 (3) "read-only steps share; a step that mutates gets its own buffer through one copy-on-write".
//! Run: `cargo test -p sx-raster --test shared_buffer`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_raster::{RasterError, RgbaImage};

/// The bytes of a 4 x 2 picture, as a capture frame holds them.
fn frame() -> Arc<[u8]> {
    Arc::from((0..32_u8).collect::<Vec<u8>>())
}

/// Covers: [L2] a picture made over a shared buffer holds that very buffer and copies nothing.
#[test]
fn a_picture_over_a_shared_buffer_copies_nothing() {
    let frame = frame();
    let image = RgbaImage::from_shared(4, 2, Arc::clone(&frame)).unwrap();
    // The count rose by one and the picture's buffer is the frame's allocation
    assert_eq!(Arc::strong_count(&frame), 2);
    assert!(Arc::ptr_eq(image.shared().unwrap(), &frame));
    assert_eq!(image.data(), &frame[..]);
    // A clone of the picture shares it too
    let clone = image.clone();
    assert_eq!(Arc::strong_count(&frame), 3);
    drop(clone);
}

/// Covers: [L2] the same checks as `new`: a wrong size or a wrong length is refused.
#[test]
fn a_shared_buffer_of_the_wrong_length_is_refused_like_an_owned_one() {
    assert!(matches!(
        RgbaImage::from_shared(4, 2, Arc::from(vec![0_u8; 31])),
        Err(RasterError::BadBuffer {
            expected: 32,
            actual: 31
        })
    ));
    assert!(RgbaImage::from_shared(0, 2, Arc::from(Vec::<u8>::new())).is_err());
}

/// Covers: [L2] a shared picture equals an owned one with the same pixels.
#[test]
fn shared_and_owned_pictures_with_the_same_pixels_are_equal() {
    let owned = RgbaImage::new(4, 2, (0..32_u8).collect()).unwrap();
    let shared = RgbaImage::from_shared(4, 2, frame()).unwrap();
    assert_eq!(owned, shared);
    assert!(owned.shared().is_none());
}

/// Covers: [L2] `into_data` gives an owned buffer back without a copy and copies a shared one (others still hold it).
#[test]
fn into_data_moves_an_owned_buffer_and_copies_a_shared_one() {
    // 1. Owned: the very allocation comes back
    let bytes: Vec<u8> = (0..32_u8).collect();
    let address = bytes.as_ptr();
    let back = RgbaImage::new(4, 2, bytes).unwrap().into_data();
    assert_eq!(back.as_ptr(), address, "an owned buffer was copied");
    // 2. Shared: a copy, and the frame is untouched
    let frame = frame();
    let copy = RgbaImage::from_shared(4, 2, Arc::clone(&frame))
        .unwrap()
        .into_data();
    assert_ne!(copy.as_ptr(), frame.as_ptr());
    assert_eq!(&copy[..], &frame[..]);
    assert_eq!(Arc::strong_count(&frame), 1);
}
