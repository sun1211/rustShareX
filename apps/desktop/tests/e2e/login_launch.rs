//! Port of `$TS` `apps/desktop/e2e/login-launch.test.ts` (F-INT-08, F-INT-01, PS-09): a start by the OS login item behaves like
//! `-silent`. `SHAREX_E2E_LOGIN_LAUNCH` is read into the e2e fakes but no start-up code consumes it yet, so the login launch
//! still shows the main window.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
