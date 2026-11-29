//! Port of `$TS` `apps/desktop/e2e/cov-c-toolbar.test.ts` (S-SHELL-09, S-SHELL-10, S-SHELL-13, F-UI-15, F-PIPE-01).
//!
//! The actions toolbar, its editor and the quick task editor are separate windows that no card has built yet; the
//! three cases have no test yet (listed in `E2E-REPORT.md` with their `$TS` names) until R9-07 (S-SHELL-09/10/13)
//! lands.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
