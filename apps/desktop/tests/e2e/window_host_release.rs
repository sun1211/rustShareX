//! Port of `$TS` `apps/desktop/e2e/window-host-release.test.ts` (F-APP-01, PF-02): the protocol host of a window is released
//! when the window is destroyed. The `$TS` case measures the Node main-process heap after creating and destroying Electron
//! windows; the Rust app has no per-window protocol host, so there is nothing to measure.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
