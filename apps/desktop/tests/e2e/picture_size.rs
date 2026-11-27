//! Port of `$TS` `picture-size.test.ts` (plan B-15, card R5-19): the editor opened from a capture. The editor is not
//! built yet, so the case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-ED-03][S-ED-01][PS-13] opens sized to a 1280 × 720 capture without decoding it on the main thread, and the editor shows that picture
#[test]
#[ignore = "the editor window is not built yet: B-22"]
fn opens_sized_to_a_1280_x_720_capture_without_decoding_it_on_the_main_thread() {
    panic!("not ported yet: see the ignore reason");
}
