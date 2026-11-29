//! Port of `$TS` `apps/desktop/e2e/overlay-crash-recovery.test.ts` (F-RGN-01): a crashed overlay ends its capture as cancelled.
//! The region overlay is not built (B-12, blocked on OI-B1).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
