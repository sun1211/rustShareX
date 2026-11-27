//! Port of `$TS` `apps/desktop/e2e/overlay-crash-recovery.test.ts` (F-RGN-01): a crashed overlay ends its capture as cancelled.
//! The region overlay is not built (B-12, blocked on OI-B1).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-RGN-01] a crashed overlay ends its capture as cancelled, gets a new window, and the next capture works
#[test]
#[ignore = "needs the region overlay: B-12 (blocked on OI-B1)"]
fn a_crashed_overlay_ends_its_capture_as_cancelled_gets_a_new_window_and_the_next_capture_works() {
    panic!("not ported yet: see the ignore reason");
}
