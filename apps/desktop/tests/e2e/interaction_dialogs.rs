//! Port of `$TS` `apps/desktop/e2e/interaction-dialogs.test.ts` (F-PIPE-01, F-PIPE-02, F-PIPE-29): the quick task menu, the
//! after-capture window and the file exists dialog. The pipeline asks only the file-exists question today (B-14), and that
//! case is ported in `pipeline_dialogs.rs`; the other three wait for their questions.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
