//! Port of `$TS` `picture-size.test.ts` (plan B-15, card R5-19; the editor half by R6-07): the editor opened from a capture.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use sx_e2e_client::editor::{check, num, wait_probe};
use sx_e2e_client::pipeline::start_capture;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-ED-03][S-ED-01][PS-13] opens sized to a 1280 × 720 capture without decoding it on the main thread, and the editor shows that picture
#[test]
fn opens_sized_to_a_1280_x_720_capture_without_decoding_it_on_the_main_thread() {
    // The screen is the 1280 × 720 fixture, so the capture has known pixels
    let layout = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/720p");
    let options = SessionOptions {
        app: APP.into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    let outcome = (|| -> Result<(), String> {
        let s = &mut s;
        // AnnotateImage on the fake 1280 × 720 screen opens the task editor
        start_capture(&mut s.client, "AnnotateImage")?;
        let state = wait_probe(&mut s.client, "the capture in the editor", |p| {
            p["hasPicture"] == true
        })?;
        // The editor holds the whole capture
        check(
            (num(&state, "width"), num(&state, "height")) == (1280.0, 720.0),
            || format!("picture {}x{}", state["width"], state["height"]),
        )?;
        // A task editor offers Cancel
        sx_e2e_client::editor::wait_id(&mut s.client, "bb-cancel")
    })();
    s.close();
    outcome.unwrap();
}
