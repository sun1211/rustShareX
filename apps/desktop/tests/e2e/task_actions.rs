//! Port of `$TS` `task-actions.test.ts` (plan B-15, card R5-19): the task tile's open and copy actions and the
//! thumbnail click actions. The tiles need finished uploads (B-33) and the task context menu (B-34 for history
//! hand-off), so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]
