//! Port of `$TS` `apps/desktop/e2e/import-wizard.test.ts` (S-NEW-03, S-NEW-04, F-SET-20, FS-02-12, FS-10-10): the import wizard
//! of an existing ShareX folder. Every case picks a folder or a file through a native dialog, which the e2e build cannot
//! answer yet (R5-13 gap).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
