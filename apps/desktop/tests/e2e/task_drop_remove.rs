//! Port of `$TS` `task-drop-remove.test.ts` (plan B-15, card R5-19): drop on the main window, removing a task and the
//! task states. Drops need the OS file-drop hook (R7-13) and the states need uploads (B-33), so every case is
//! `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]
