//! Port of `$TS` `cov-d-toast-viewer.test.ts` (plan B-15, card R5-19): the toast thumbnail and the viewer stage.
//! The toast case needs an uploaded picture, so it stays `#[ignore]`d with its owner; the viewer case drives the real
//! viewer window (B-28).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{run, text_of, write_png};
use sx_e2e_client::harness::{trigger_job, wait_for};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [S-SHELL-08][F-TASK-07] the completion toast of an uploaded picture shows the picture as its thumbnail
#[test]
#[ignore = "needs an uploaded picture: B-33 (mock host); the toast tree is also not inspectable: B-30"]
fn the_completion_toast_of_an_uploaded_picture_shows_the_picture_as_its_thumbnail() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-VIEW-01][F-VIEW-01] holds the picture; the wheel over the stage steps to the next picture of the folder
#[test]
fn holds_the_picture_the_wheel_over_the_stage_steps_to_the_next_picture_of_the_folder() {
    run(APP, |s| {
        // 1. Two pictures of different sizes in one folder; the viewer opens on the first
        let folder = s.personal_folder.join("viewer-stage");
        write_png(&folder.join("a.png"), 40, 20, [0x90, 0x90, 0x90, 0xff])?;
        write_png(&folder.join("b.png"), 60, 30, [0x90, 0x90, 0x90, 0xff])?;
        trigger_job(
            &mut s.client,
            "viewer.open",
            json!({ "file": folder.join("a.png").to_string_lossy() }),
        )?;
        let wait_status = |s: &mut sx_e2e_client::session::Session, text: &str| {
            wait_for(Duration::from_secs(15), text, || {
                text_of(&mut s.client, "viewer", "viewer-status")
                    .starts_with(text)
                    .then_some(())
            })
        };
        wait_status(s, "1 / 2  |  a.png  |  40 × 20")?;
        // 2. A wheel turn down over the stage steps to the next picture of the folder
        let state = s.client.call("viewer.probe", json!({}))?;
        let (x, y) = (
            state["window"][2].as_f64().unwrap_or(400.0) / 2.0,
            state["window"][3].as_f64().unwrap_or(300.0) / 2.0,
        );
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": -100.0, "viewport": "viewer" }),
        )?;
        wait_status(s, "2 / 2  |  b.png  |  60 × 30")
    });
}
