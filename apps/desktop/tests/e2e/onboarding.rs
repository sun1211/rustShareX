//! Port of `$TS` `apps/desktop/e2e/onboarding.test.ts` (S-NEW-01, S-NEW-02): the permission onboarding (macOS). The app does
//! not open the onboarding at start-up yet (R5-15 gap: `permissions.request_missing` is not called at start).
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
