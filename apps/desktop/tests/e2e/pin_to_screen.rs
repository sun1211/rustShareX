//! Port of `$TS` `pin-to-screen` e2e (S-PIN-01, S-PIN-02, F-PIN-*): the start-up window offers the three sources, a file
//! pins into a borderless window, and Close all removes it.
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

/// Waits until the viewport draws `marker`.
fn drawn(s: &mut Session, viewport: &str, marker: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), "the pin window", || {
        s.client
            .inspect(viewport)
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == marker))
    })
    .map(|_| ())
}

/// Covers: [S-PIN-01] PinToScreen without a file opens the start-up window with the three sources
#[test]
fn the_startup_window_offers_region_clipboard_and_file() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        trigger_job(&mut s.client, "pin.run", json!({}))?;
        // Each step is checked in turn
        for id in ["pin-startup-screen", "pin-startup-clipboard", "pin-startup-file"] {
            drawn(&mut s, "pin-startup", id)?;
        }
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-PIN-02][F-PIN-01] pinning a file opens the pin window with its picture; Close all removes it
#[test]
fn a_file_pins_into_a_window_and_close_all_removes_it() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let file = s.personal_folder.join("pin-source").join("a.png");
        write_png(&file);
        trigger_job(
            &mut s.client,
            "pin.from_file",
            json!({ "file": file.to_string_lossy() }),
        )?;
        drawn(&mut s, "pin", "pin")?;
        trigger_job(&mut s.client, "pin.close_all", json!({}))?;
        wait_for(Duration::from_secs(10), "the pin closed", || {
            let gone = s
                .client
                .inspect("pin")
                .map_or(true, |t| !test_ids_in(&t).iter().any(|i| i == "pin"));
            gone.then_some(())
        })
    })();
    s.close();
    outcome.unwrap();
}
