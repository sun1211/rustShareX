//! Port of `$TS` `apps/desktop/e2e/cov-d-empty-states.test.ts` (F-SHELL-01, S-NEW-06): placeholder windows.
//!
//! These cases open each window kind with no request and read its empty placeholder. The channel cannot open a
//! window of a given kind yet and only the main window is registered (dialogs, toast, response, after-upload and pin
//! windows: R5-12; the region overlay: R5-11), so no case has a test yet; each is listed in `E2E-REPORT.md` with its
//! `$TS` name and the reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
