//! Port of `$TS` `pipeline-flows.test.ts` (plan B-15, card R5-19): upload flows around the pipeline. Every case needs
//! the mock upload host (B-33) or the upload entries, so each is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]
