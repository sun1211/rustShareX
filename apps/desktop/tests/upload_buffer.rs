//! The upload buffer of the settings (F-UP-26): `BufferSizePower` becomes the slice size of the request bodies.
//!
//! Ported from: original `Uploader.BufferSize = Math.Pow(2, BufferSizePower) * 1024` (`WorkerTask`), `$TS` application-pages
//! `BUFFER_SIZES`.

#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};
use sharex_desktop::runtime_settings::buffer_size;

/// Covers: [F-UP-26] the upload buffer is 2^n KiB for `BufferSizePower` n of 0..=10; a missing or odd setting is the default power 5
/// Ported: original `Math.Pow(2, BufferSizePower) * 1024`; `$TS` application-pages `BUFFER_SIZES` (11 options, 1 KiB .. 1024 KiB)
#[test]
fn the_upload_buffer_is_two_to_the_power_kib_within_the_pages_range() {
    let of = |value: Value| buffer_size(&json!({ "BufferSizePower": value }));
    // 1. The ends of the page's list and the default
    assert_eq!(
        [of(json!(0)), of(json!(5)), of(json!(10))],
        [1024, 32 * 1024, 1024 * 1024]
    );
    // 2. Outside the list the power is cut to it (`coerceValue`), a text or null is the default
    assert_eq!([of(json!(-3)), of(json!(99))], [1024, 1024 * 1024]);
    assert_eq!([of(json!("6")), of(json!(null))], [32 * 1024, 32 * 1024]);
    // 3. A document without the member is the default too
    assert_eq!(buffer_size(&json!({})), 32 * 1024);
}
