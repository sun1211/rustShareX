//! Port of `$TS` `apps/desktop/e2e/cov-c-onboarding.test.ts` (S-NEW-01, S-NEW-02, F-UI-18): the onboarding window and the
//! checklist detail (macOS). The app does not open the onboarding at start-up yet (R5-15 gap: `permissions.request_missing`
//! is not called at start), so the onboarding cases wait for that wiring.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
