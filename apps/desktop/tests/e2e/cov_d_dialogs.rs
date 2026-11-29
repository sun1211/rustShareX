//! Port of `$TS` `apps/desktop/e2e/cov-d-dialogs.test.ts` (S-COM-01, S-COM-02, S-COM-05, S-NEW-10, S-DEST-03/04, S-UPL-01,
//! S-PIPE-03): the generic dialogs, the server trust text, the email and YouTube fields and the upload previews.
//! The generic dialogs need a control hook that opens a prompt with a payload; the others need windows of later steps.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
