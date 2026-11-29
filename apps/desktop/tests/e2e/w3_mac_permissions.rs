//! Port of `$TS` `apps/desktop/e2e/w3-mac-permissions.test.ts` (MAC-21, S-NEW-01, S-NEW-02, F-UI-18): macOS permission states and
//! System Settings links (macOS). The start-up does not open the onboarding or a System Settings pane yet (R5-15 gap).
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
