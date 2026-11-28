//! Port of `$TS` `image-viewer` e2e (S-VIEW-01, F-VIEW-01): a file opens the viewer with its folder's pictures, and
//! closing the session removes the window.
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

/// The ids the viewer window draws now.
fn ids(s: &mut Session) -> Vec<String> {
    s.client
        .inspect("viewer")
        .map(|t| test_ids_in(&t))
        .unwrap_or_default()
}

/// Covers: [S-VIEW-01][F-VIEW-01] the first picture of a folder shows the next chevron and the status line, then Close ends it
#[test]
fn a_file_opens_with_its_folder_and_closes() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let folder = s.personal_folder.join("viewer-source");
        // Each step is checked in turn
        for name in ["a.png", "b.png", "c.png"] {
            write_png(&folder.join(name));
        }
        let first = folder.join("a.png");
        trigger_job(
            &mut s.client,
            "viewer.open",
            json!({ "file": first.to_string_lossy() }),
        )?;
        wait_for(Duration::from_secs(15), "the viewer", || {
            let ids = ids(&mut s);
            (ids.iter().any(|i| i == "viewer-next") && ids.iter().any(|i| i == "viewer-status")).then_some(())
        })?;
        // The first picture has nothing before it
        assert!(!ids(&mut s).iter().any(|i| i == "viewer-prev"));
        trigger_job(&mut s.client, "viewer.close", json!({ "id": 1 }))?;
        wait_for(Duration::from_secs(10), "the viewer closed", || {
            ids(&mut s).iter().all(|i| i != "viewer-status").then_some(())
        })
    })();
    s.close();
    outcome.unwrap();
}
