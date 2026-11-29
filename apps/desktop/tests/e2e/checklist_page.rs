//! Port of `$TS` `apps/desktop/e2e/checklist-page.test.ts` (S-NEW-02, S-SET-01, F-NEW-02): the Checklist settings page (macOS).
//! Both cases wait for pieces the page does not expose to the control channel yet.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
