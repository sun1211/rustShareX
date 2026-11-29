//! Port of `$TS` `apps/desktop/e2e/w3-int-launch.test.ts` (FS-18-09): command lines forwarded while the settings reload run once
//! the launch router is released. The Rust app has no launch router hold (pause / resume) control hook yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
