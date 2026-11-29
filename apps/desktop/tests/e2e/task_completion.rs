//! Port of `$TS` `task-completion.test.ts` (plan B-15, card R5-19): history, recent tasks, settings save and sounds on
//! completion. They all start from a finished upload (B-33), so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]
