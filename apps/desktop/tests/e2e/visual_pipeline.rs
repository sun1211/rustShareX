//! Port of `$TS` `apps/desktop/e2e/visual-pipeline.test.ts` (D20, S-PIPE-01..06, S-UPL-01..04): baselines of the
//! pipeline windows (plan B-15, card R5-19).
//!
//! The file-exists window opens end to end, but a screenshot of a child viewport does not come back yet. The other
//! windows are not asked by the pipeline yet (B-14 follow-up) or need the mock host (B-33). Every case keeps its `$TS`
//! name as an `#[ignore]`d case naming the owner, so no baseline exists yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
