//! Port of `$TS` `apps/desktop/e2e/cov-c-backup.test.ts` (S-SET-01, F-SET-14, F-SET-15, F-APP-06): the backup dialogs and the
//! personal folder status. All three cases answer a native file or folder dialog, which the app cannot be scripted for yet
//! (R5-13 gap: no dialog fake in the e2e build).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
