//! Port of `$TS` `task-tiles.test.ts` (plan B-15, card R5-19): the tile of a capture without a file. The tiles draw no
//! pictures yet and the imaging process is not exposed to the control channel, so every case is `#[ignore]`d.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-TASK-28][F-UI-08][PS-01][PS-02] a copy-only capture shows a 320 × 180 tile made in the imaging process: no main-thread decode, no file, the clipboard has the full capture
#[test]
#[ignore = "the tile picture and the imaging-process counters are not exposed yet: B-34 (grid follow-up)"]
fn a_copy_only_capture_shows_a_320_x_180_tile_made_in_the_imaging_process() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-28][F-UI-08][PS-01][PS-02] an editor-cancelled capture keeps its tile: the picture was made before the editor opened
#[test]
#[ignore = "the editor window is not built yet: B-22; the tile picture: B-34"]
fn an_editor_cancelled_capture_keeps_its_tile() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-28][F-UI-08][PS-01][PS-02] a capture that saves a file draws its tile from the file, scaled by the scaler
#[test]
#[ignore = "the tile picture and the scaler counters are not exposed yet: B-34 (grid follow-up)"]
fn a_capture_that_saves_a_file_draws_its_tile_from_the_file_scaled_by_the_scaler() {
    panic!("not ported yet: see the ignore reason");
}
