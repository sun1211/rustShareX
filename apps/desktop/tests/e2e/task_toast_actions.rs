//! Port of `$TS` `task-toast-actions.test.ts` (plan B-15, card R5-19): the completion toast text and its click
//! actions. The toast's tree and pointer are not reachable over the control channel (B-30 windows follow-up) and the
//! completion toast needs uploads (B-33), so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]
