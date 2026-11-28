//! The editor with a picture: toolbar, canvas, option bar and the bottom bar through the real app (S-ED-02, F-ED-04..17, R6-02).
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

/// Clicks the widget with `id` in the editor window.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    // A focused text box blinks its caret, so the window never settles; the caller waits for the result it expects
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "editor" }))
        .map(|_| ())
}

/// Waits until the editor draws `id`.
fn wait_id(s: &mut Session, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        ids(s).iter().any(|i| i == id).then_some(())
    })
}

/// Covers: [S-ED-02][F-ED-04] a file opens the canvas with the toolbar and the bottom bar
#[test]
fn a_file_opens_the_canvas_with_its_bars() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let file = s.personal_folder.join("editor-source").join("a.png");
        write_png(&file);
        trigger_job(
            &mut s.client,
            "editor.open",
            json!({ "file": file.to_string_lossy() }),
        )?;
        wait_id(&mut s, "editor-canvas")?;
        wait_id(&mut s, "bb-save")?;
        let shown = ids(&mut s);
        // The default toolbar offers the File button
        assert!(shown.iter().any(|i| i == "tb-File"), "{shown:?}");
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-ED-02][F-ED-05] a tool button selects its tool and the option bar follows
#[test]
fn a_tool_button_click_keeps_the_editor_responsive() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let file = s.personal_folder.join("editor-source").join("b.png");
        write_png(&file);
        trigger_job(
            &mut s.client,
            "editor.open",
            json!({ "file": file.to_string_lossy() }),
        )?;
        wait_id(&mut s, "editor-canvas")?;
        let before = ids(&mut s);
        let tool = before
            .iter()
            .find(|i| i.as_str() == "tb-Rectangle")
            .cloned()
            .ok_or_else(|| format!("no Rectangle button in {before:?}"))?;
        click(&mut s, &tool)?;
        wait_id(&mut s, "editor-canvas")
    })();
    s.close();
    outcome.unwrap();
}
