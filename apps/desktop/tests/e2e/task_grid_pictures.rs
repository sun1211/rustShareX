//! Port of `$TS` `task-grid-pictures.test.ts` (plan B-15, card R5-19): lazy loading of the task grid pictures. The
//! grid draws no pictures yet, so the case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-TASK-28][F-UI-08][PS-19] 500 tasks: only the tiles near the screen ask for their picture; scrolling to the end loads the last ones and the first ones keep theirs
#[test]
#[ignore = "the task grid has no thumbnail loading yet and no way to seed 500 tasks: B-34 (history/grid follow-up)"]
fn five_hundred_tasks_only_the_tiles_near_the_screen_ask_for_their_picture() {
    panic!("not ported yet: see the ignore reason");
}
