//! Port of `$TS` `apps/desktop/e2e/visual-common.test.ts` (D20): light and dark visual baselines of the common windows
//! S-COM-01..09 and S-NEW-01, S-NEW-02, S-NEW-06. No baselines exist for these windows (R5-15 gap), and several windows are
//! not built, so every case is `#[ignore]`d until the visual comparison sheet (B-52) records them.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
