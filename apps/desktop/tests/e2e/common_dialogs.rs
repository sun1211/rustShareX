//! Port of `$TS` `apps/desktop/e2e/common-dialogs.test.ts` (F-UI-20): the error window for an unhandled exception.
//! Opening an error prompt from a test needs a control hook the app does not have yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
