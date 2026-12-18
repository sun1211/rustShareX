//! E2E of the capture kinds on the real app (plan B-11, card R5-10; flow FS-05).
//!
//! Every test starts the real `sharex-desktop` and drives the engine through the control channel, as the tray, the menu,
//! a hotkey and a job do. The fake variants read the pixels from `fixtures/display-layouts/*`
//! (`SHAREX_E2E_FAKE_CAPTURE`); the real variant uses the macOS screen capture and is graceful when the permission is
//! denied: it then shows a toast and writes nothing.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();
static REAL: FileSession = OnceLock::new();

/// A display-layout fixture folder of the repository.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
        .canonicalize()
        .expect("the fixture folder exists")
}

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture("single").to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// The app on the real screens.
fn real_options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Settings that only save the file, so a test never touches the real clipboard.
fn save_only() -> Value {
    json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" })
}

/// Decodes a PNG file into its size and RGBA bytes.
fn decode(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).expect("open")));
    let mut reader = decoder.read_info().expect("png header");
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).expect("png data");
    buffer.truncate(info.buffer_size());
    // A fixture or a capture may be RGB; compare everything as RGBA
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        other @ (png::ColorType::Grayscale | png::ColorType::Indexed | png::ColorType::GrayscaleAlpha) => {
            panic!("unexpected colour type {other:?}")
        }
    };
    (info.width, info.height, rgba)
}

/// Covers: [F-CAP-01][FS-05-01] a fullscreen capture through the control channel saves the exact pixels and adds a task
#[test]
fn a_fullscreen_capture_saves_the_exact_pixels_of_the_fixture_and_adds_a_task() {
    run_test(&APP, &options(), "capture_kinds", "fullscreen", |s| {
        when_idle(&mut s.client)?;
        // 1. Nothing is saved before the capture
        assert!(screenshot_files(&s.personal_folder).is_empty());
        // 2. The capture runs on a job and answers with its key
        let started = trigger_job(
            &mut s.client,
            "capture.fullscreen",
            json!({ "settings": save_only() }),
        )?;
        assert!(started["capture"].is_u64(), "{started}");
        // 3. The file appears in the screenshots folder
        let personal = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(20), "a saved screenshot", || {
            Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
        })?;
        when_idle(&mut s.client)?;
        assert_eq!(files.len(), 1, "{files:?}");
        // 4. The pixels are those of the fixture, not a resampled copy
        let saved = decode(&files[0]);
        let expected = decode(&fixture("single").join("display-1.png"));
        assert_eq!((saved.0, saved.1), (expected.0, expected.1));
        assert!(saved.2 == expected.2, "the saved pixels differ from the fixture");
        // 5. The task is in the state (task list or history) with the saved file
        let document = s.client.call("state.inspect", json!({}))?;
        let text = document.to_string();
        let name = files[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            text.contains(&name),
            "no task for {name}; slices: {:?}",
            document["slices"]
                .as_object()
                .map(|m| m.keys().collect::<Vec<_>>())
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-CAP-02][FS-05-02] the monitor capture of display 0 and a second run each add a file
#[test]
fn a_monitor_capture_and_a_second_fullscreen_each_save_a_file() {
    run_test(&APP, &options(), "capture_kinds", "monitor", |s| {
        s.reset()?;
        when_idle(&mut s.client)?;
        // 1. Monitor 0 of the fixture
        trigger_job(
            &mut s.client,
            "capture.monitor",
            json!({ "settings": save_only(), "monitorIndex": 0 }),
        )?;
        let personal = s.personal_folder.clone();
        wait_for(Duration::from_secs(20), "the monitor screenshot", || {
            Some(screenshot_files(&personal)).filter(|f| f.len() == 1)
        })?;
        // 2. A second capture does not overwrite the first. The names carry the second (X17), so the second capture waits for
        //    the next second; in the same second it would meet the first file and ask what to do with the name
        std::thread::sleep(Duration::from_millis(1100));
        trigger_job(
            &mut s.client,
            "capture.fullscreen",
            json!({ "settings": save_only() }),
        )?;
        wait_for(Duration::from_secs(20), "the second screenshot", || {
            Some(screenshot_files(&personal)).filter(|f| f.len() == 2)
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-CAP-03][FS-05-04] the tray's Capture submenu lists the monitor of the fixture
#[test]
fn the_tray_capture_menu_lists_the_monitors_and_has_every_capture_row() {
    run_test(&APP, &options(), "capture_kinds", "tray", |s| {
        when_idle(&mut s.client)?;
        let menu = s.client.call("tray.menu", json!({}))?;
        let text = menu.to_string();
        // 1. The monitor row shows the fixture's size
        assert!(text.contains("1. 320x200"), "{text}");
        // 2. The kinds with a row of their own are reachable from the tray, windows come from the real desktop
        for id in [
            "capture:window",
            "capture:monitor:0",
            "job:PrintScreen",
            "job:RectangleRegion",
            "job:LastRegion",
        ] {
            assert!(text.contains(id), "no {id} in the tray menu");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-CAP-01][FS-05-01] real screen capture: saved when the permission is granted, a toast when it is denied
#[test]
#[ignore = "needs the real screen and the Screen Recording permission of the terminal (run with --ignored)"]
fn a_real_fullscreen_capture_saves_a_file_or_reports_the_missing_permission() {
    run_test(&REAL, &real_options(), "capture_kinds", "real", |s| {
        when_idle(&mut s.client)?;
        trigger_job(
            &mut s.client,
            "capture.fullscreen",
            json!({ "settings": save_only() }),
        )?;
        let personal = s.personal_folder.clone();
        let saved = wait_for(Duration::from_secs(20), "a real screenshot", || {
            Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
        });
        // Granted: a file exists. Denied: the app lives and shows the permission toast
        // The outcome is printed so the report can name it
        if let Ok(files) = &saved {
            eprintln!("real capture: GRANTED, saved {files:?}");
        } else {
            when_idle(&mut s.client)?;
            let tree = s.client.inspect("main")?;
            eprintln!(
                "real capture: DENIED or failed, toast shown: {}",
                tree.to_string().contains("Screen Recording")
            );
            assert!(tree.to_string().contains("Screen Recording"), "{tree}");
        }
        Ok(())
    })
    .unwrap();
}
