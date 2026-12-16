//! The editor's operations, effects and Background panels through the real app (S-ED-04, S-ED-05, F-BEA-01, R6-03/R6-04).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::Path;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Writes a small PNG.
fn write_png(path: &Path) {
    // Step of the scenario, checked against the real app
    std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    let file = std::fs::File::create(path).expect("create");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), 8, 6);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&[200u8; 8 * 6 * 4]).expect("pixels");
}

/// The ids the editor window draws now.
fn ids(s: &mut Session) -> Vec<String> {
    s.client
        .inspect("editor")
        .map(|t| test_ids_in(&t))
        .unwrap_or_default()
}

/// Waits until the editor draws `id`.
fn wait_id(s: &mut Session, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        ids(s).iter().any(|i| i == id).then_some(())
    })
}

/// Covers: [F-BEA-01][FS-14-01] the ImageBeautifier job opens the editor with the Background panel
#[test]
fn the_beautifier_job_opens_the_background_panel() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let file = s.personal_folder.join("editor-source").join("c.png");
        write_png(&file);
        trigger_job(
            &mut s.client,
            "editor.beautify",
            json!({ "file": file.to_string_lossy() }),
        )?;
        wait_id(&mut s, "editor-canvas")?;
        wait_id(&mut s, "bg-margin")
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [F-ED-18][S-ED-05] the Image effects toolbar button opens the effects browser with its search box
#[test]
fn the_effects_button_opens_the_effects_browser() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let file = s.personal_folder.join("editor-source").join("d.png");
        write_png(&file);
        trigger_job(
            &mut s.client,
            "editor.open",
            json!({ "file": file.to_string_lossy() }),
        )?;
        wait_id(&mut s, "tb-ImageEffects")?;
        // The window opens 1200 wide and a narrower screen then shrinks it, which slides the centred bar: wait until the
        // button stays put before the press (Playwright's `click` waits for that by itself)
        let place = |s: &mut Session| {
            sx_e2e_client::editor::node(&mut s.client, "editor", "tb-ImageEffects")
                .map(|n| n["bounds"].clone())
        };
        let mut last = place(&mut s);
        wait_for(Duration::from_secs(15), "a button that stays put", || {
            std::thread::sleep(Duration::from_millis(500));
            let now = place(&mut s);
            // The same place twice in a row: it has stopped moving
            let still = now == last;
            last = now;
            still.then_some(())
        })?;
        s.client.call(
            "ui.clickId",
            json!({ "id": "tb-ImageEffects", "viewport": "editor" }),
        )?;
        wait_id(&mut s, "fx-search")
    })();
    s.close();
    outcome.unwrap();
}
