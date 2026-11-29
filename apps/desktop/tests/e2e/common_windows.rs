//! Port of `$TS` `apps/desktop/e2e/common-windows.test.ts` (S-COM-07, S-REC-03, S-COM-02, S-COM-03): print options and preview,
//! the screen recording options and the input / output box of a custom uploader.
//! Every case needs a window or a pipeline piece that is not built yet, so each is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
