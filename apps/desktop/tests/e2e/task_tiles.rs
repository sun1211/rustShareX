//! Port of `$TS` `task-tiles.test.ts` (plan B-15, card R5-19): the tile of a capture without a file. The tiles draw no
//! pictures yet and the imaging process is not exposed to the control channel, so every case is `#[ignore]`d.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]
