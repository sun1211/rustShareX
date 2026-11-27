//! Port of `$TS` `cov-d-toast-viewer.test.ts` (plan B-15, card R5-19): the toast thumbnail and the viewer stage.
//! Both need an uploaded picture or the viewer, so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [S-SHELL-08][F-TASK-07] the completion toast of an uploaded picture shows the picture as its thumbnail
#[test]
#[ignore = "needs an uploaded picture: B-33 (mock host); the toast tree is also not inspectable: B-30"]
fn the_completion_toast_of_an_uploaded_picture_shows_the_picture_as_its_thumbnail() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-VIEW-01][F-VIEW-01] holds the picture; the wheel over the stage steps to the next picture of the folder
#[test]
#[ignore = "the image viewer window is not built yet: B-28"]
fn holds_the_picture_the_wheel_over_the_stage_steps_to_the_next_picture_of_the_folder() {
    panic!("not ported yet: see the ignore reason");
}
