//! Port of `$TS` `apps/desktop/e2e/shell-toolbar-drop.test.ts` (F-UI-15, F-UI-16, F-APP-13, FS-19-05, FS-19-06): the
//! actions toolbar, the drag-and-drop window and the toolbar at start-up.
//!
//! The toolbar windows wait for R9-07 and the drop window for R7-13 (BLOCKED); no case has a test yet, and each is
//! listed in `E2E-REPORT.md` with its `$TS` name.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
