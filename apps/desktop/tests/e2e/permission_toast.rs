//! Port of `$TS` `apps/desktop/e2e/permission-toast.test.ts` (S-NEW-02, S-SHELL-08, F-CAP-02): the "Permission needed" message
//! of a screenshot without Screen Recording (macOS). The toast of a failed capture and its click action belong to B-30.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
