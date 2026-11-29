//! Port of `$TS` `apps/desktop/e2e/idle-release.test.ts` (F-PIPE-06, F-RGN-01, F-TASK-10, PERF-SOAK): memory given back after
//! a burst of work. The `$TS` mechanisms replace an Electron utility process and two web pages after an idle delay; the Rust app
//! has no such process or pages, and its recycle switches (`SHAREX_E2E_IMAGING_RECYCLE_MS`, `SHAREX_E2E_OVERLAY_REFRESH_MS`,
//! `SHAREX_E2E_TOAST_REFRESH_MS`) are read but not consumed by anything, so every case is `#[ignore]`d.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
