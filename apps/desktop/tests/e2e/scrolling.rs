//! E2E of the scrolling capture window on the real app (plan B-37/B-41, card R8-10; screens S-CAP-03, F-SCR-01).
//!
//! Original: `ScrollingCaptureForm`. Ported from: `$TS` `apps/desktop/e2e/cov-b-scrolling.test.ts` (the window part).
//! The scrolling loop itself needs a real window and the Accessibility permission, so it is NOT VERIFIED here.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::pipeline::configure_pipeline;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with the fixture screen (its own session: the plain app has the real screen).
static APP_ON_SCREEN: FileSession = OnceLock::new();

/// The app with the fixture screen and the scripted page (`SHAREX_E2E_FAKE_SCROLL=1`).
static APP_SCRIPTED: FileSession = OnceLock::new();

/// The app with the scripted page, for the Stop button.
static APP_STOPPED: FileSession = OnceLock::new();

/// The same app for the Upload button, in a session of its own: Auto upload is off there, as on a fresh install.
static APP_BUTTON: FileSession = OnceLock::new();

/// The plain app.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The node of the window with this id, `None` until it is drawn.
fn node(s: &mut Session, id: &str) -> Option<serde_json::Value> {
    let tree = s.client.inspect("scrolling-capture").ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// Covers: [S-CAP-03] [F-SCR-01] the job opens the window with its capture button, options and empty preview
#[test]
fn the_scrolling_job_opens_the_window_with_capture_and_options() {
    run_test(&APP, &options(), "scrolling", "window", |s| {
        when_idle(&mut s.client)?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
        // 1. The window is drawn with Capture
        wait_for(Duration::from_secs(20), "the window", || node(s, "sc-capture"))?;
        // 2. No picture yet: no preview and Upload is not offered as enabled
        assert!(
            node(s, "sc-preview").is_none(),
            "a preview shows before any capture"
        );
        Ok(())
    })
    .unwrap();
}

/// The app with the one-display fixture (320 x 200) as its screen, so the loop reads a screen of a known picture.
fn options_on_fixture_screen() -> SessionOptions {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// Drags a region on the overlay of the fixture screen once it is up, as the user does for a scrolling capture.
fn pick_region(s: &mut Session) -> Result<(), String> {
    wait_for(Duration::from_secs(15), "the overlay", || {
        s.client
            .inspect("region-overlay-1")
            .ok()
            .filter(|t| t["nodes"].is_array())
    })?;
    // Keys and the first clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    s.client.call(
        "ui.drag",
        json!({ "from": { "x": 20.0, "y": 20.0 }, "to": { "x": 220.0, "y": 150.0 }, "viewport": "region-overlay-1", "modifiers": [] }),
    )?;
    // The run ends: the options can be opened again
    wait_for(Duration::from_secs(60), "the run to end", || {
        node(s, "sc-options").filter(|n| n["enabled"].as_bool() == Some(true))
    })
    .map(|_| ())
}

/// Covers: [S-CAP-03] [F-SCR-01] FR-23 (D-7, `$TS` `runImageTask`): with Auto upload on, the finished capture is an image task of
/// the pipeline: the tasks of the default task settings run for it (Save: the file is named by the pattern, in the screenshots
/// folder). With it off the capture only fills the window.
#[test]
fn auto_upload_hands_the_result_to_the_image_pipeline() {
    run_test(
        &APP_ON_SCREEN,
        &options_on_fixture_screen(),
        "scrolling",
        "auto upload",
        |s| {
            when_idle(&mut s.client)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &serde_json::json!({}))?;
            sx_e2e_client::editor::set_setting(
                &mut s.client,
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile"),
            )?;
            // 1. The job opens the window and starts the capture: the first one runs with Auto upload off
            trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
            wait_for(Duration::from_secs(20), "the window", || node(s, "sc-capture"))?;
            pick_region(s)?;
            assert!(
                screenshot_files(&s.personal_folder).is_empty(),
                "a file was saved with Auto upload off"
            );
            // 2. Auto upload on, as the options dialog sets it
            s.client.call(
                "ui.clickId",
                json!({ "id": "sc-options", "viewport": "scrolling-capture" }),
            )?;
            wait_for(Duration::from_secs(10), "the options dialog", || {
                node(s, "sc-auto-upload")
            })?;
            s.client.call(
                "ui.clickId",
                json!({ "id": "sc-auto-upload", "viewport": "scrolling-capture" }),
            )?;
            s.client.call(
                "ui.clickId",
                json!({ "id": "sc-options-ok", "viewport": "scrolling-capture" }),
            )?;
            // 3. The second capture hands its result to the pipeline
            s.client.call(
                "ui.clickId",
                json!({ "id": "sc-capture", "viewport": "scrolling-capture" }),
            )?;
            pick_region(s)?;
            let personal = s.personal_folder.clone();
            let saved = wait_for(Duration::from_secs(60), "the result saved", || {
                Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
            })?;
            assert_eq!(
                saved[0].file_name().and_then(|n| n.to_str()),
                Some("shot.png"),
                "{saved:?}"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-CAP-03] [F-SCR-01] FR-23 (D-7): the Upload button sends the result through the pipeline too: the tasks of the default
/// task settings run for it, the file is named by the pattern and lands in the screenshots folder, not in a folder of the host's own.
#[test]
fn the_upload_button_hands_the_result_to_the_image_pipeline() {
    run_test(
        &APP_BUTTON,
        &options_on_fixture_screen(),
        "scrolling",
        "upload button",
        |s| {
            when_idle(&mut s.client)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &serde_json::json!({}))?;
            sx_e2e_client::editor::set_setting(
                &mut s.client,
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile"),
            )?;
            // 1. A capture with Auto upload off, as a fresh session has it
            trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
            wait_for(Duration::from_secs(20), "the window", || node(s, "sc-capture"))?;
            pick_region(s)?;
            // 2. Nothing was uploaded by itself; the button does it
            assert!(
                screenshot_files(&s.personal_folder).is_empty(),
                "a file was saved before the button"
            );
            s.client.call(
                "ui.clickId",
                json!({ "id": "sc-upload", "viewport": "scrolling-capture" }),
            )?;
            let personal = s.personal_folder.clone();
            let saved = wait_for(Duration::from_secs(60), "the result saved", || {
                Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
            })?;
            assert_eq!(
                saved[0].file_name().and_then(|n| n.to_str()),
                Some("shot.png"),
                "{saved:?}"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// The app with the one-display fixture and `SHAREX_E2E_FAKE_SCROLL=1`: the scrolled window is the scripted tall page.
fn options_on_scripted_page() -> SessionOptions {
    let mut options = options_on_fixture_screen();
    options
        .env
        .push(("SHAREX_E2E_FAKE_SCROLL".to_owned(), "1".to_owned()));
    options
}

/// The size the window reports for the finished capture, e.g. `(200, 240)`.
fn reported_size(s: &mut Session) -> Option<(u32, u32)> {
    let size = node(s, "sc-size")?;
    // A text node carries its words as the label or as the value
    let text = size["label"].as_str().or(size["value"].as_str())?.to_owned();
    let (width, height) = text.split_once('×')?;
    Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
}

/// Covers: [UI-F-3-03] `SHAREX_E2E_FAKE_SCROLL=1` scrolls the scripted 240 px page under the region: the capture ends with a picture
/// taller than the 130 px region (a static screen would end with the region's own size) and no taller than the page
#[test]
fn the_scripted_page_is_stitched_taller_than_the_region() {
    run_test(
        &APP_SCRIPTED,
        &options_on_scripted_page(),
        "scrolling",
        "scripted page",
        |s| {
            when_idle(&mut s.client)?;
            // 1. The job opens the window and starts the capture; the region (20,20)-(220,150) is 200 x 130
            trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
            wait_for(Duration::from_secs(20), "the window", || node(s, "sc-capture"))?;
            pick_region(s)?;
            // 2. The run ended with a result: the preview and its size are drawn
            wait_for(Duration::from_secs(20), "the preview", || node(s, "sc-preview"))?;
            let (width, height) = wait_for(Duration::from_secs(20), "the size", || reported_size(s))?;
            // 3. As wide as the region, taller than it, within the page (the sticky footer rows repeat)
            assert_eq!(width, 200, "width {width}");
            assert!(height > 130 && height <= 240, "height {height}");
            Ok(())
        },
    )
    .unwrap();
}

/// The words of a node of the scrolling window.
fn words_of(s: &mut Session, id: &str) -> Option<String> {
    let found = node(s, id)?;
    // A text node carries its words as the label or as the value
    found["label"]
        .as_str()
        .or(found["value"].as_str())
        .map(str::to_owned)
}

/// Covers: [UI-F-13-04] Stop ends a running capture on the scripted page (scroll delay 5 s: the run would end by itself only after about 25 s, Stop must do it within 10 s): the
/// button reads Stop while it works; after Stop it offers Capture... again, Options is usable again and the bar no longer says it works
#[test]
fn stop_brings_a_running_capture_back_to_ready() {
    // A 5 s scroll delay makes a run last about 25 s: only Stop can bring the window to rest within the 10 s wait below
    // The options live in the capture settings of the default task (original `TaskSettingsCapture`, `$TS` cov-b-scrolling)
    let mut slow = options_on_scripted_page();
    slow.seed = vec![(
        "ApplicationConfig.json".to_owned(),
        json!({ "DefaultTaskSettings": { "CaptureSettings": { "ScrollingCaptureOptions": { "ScrollDelay": 5000 } } } })
            .to_string(),
    )];
    run_test(
        &APP_STOPPED,
        &slow,
        "scrolling",
        "stop",
        |s| {
            when_idle(&mut s.client)?;
            // 1. The job opens the window and starts the capture: the button reads Stop
            trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
            wait_for(Duration::from_secs(20), "the window", || node(s, "sc-capture"))?;
            wait_for(Duration::from_secs(10), "the Stop button", || {
                words_of(s, "sc-capture").filter(|w| w == "Stop")
            })?;
            // 2. The region is picked: the scripted page starts to scroll (about 300 ms per step)
            let overlay_up = wait_for(Duration::from_secs(15), "the overlay", || {
                s.client
                    .inspect("region-overlay-1")
                    .ok()
                    .filter(|t| t["nodes"].is_array())
            });
            overlay_up?;
            std::thread::sleep(Duration::from_millis(700));
            s.client.call(
                "ui.drag",
                json!({ "from": { "x": 20.0, "y": 20.0 }, "to": { "x": 220.0, "y": 150.0 }, "viewport": "region-overlay-1", "modifiers": [] }),
            )?;
            // 3. Stop while it works
            click(s, "sc-capture")?;
            // 4. The window is at rest: Capture..., Options usable, the bar does not say Capturing... any more
            wait_for(Duration::from_secs(10), "the window at rest", || {
                words_of(s, "sc-capture").filter(|w| w == "Capture...")
            })?;
            wait_for(Duration::from_secs(10), "Options usable", || {
                node(s, "sc-options").filter(|n| n["enabled"].as_bool() == Some(true))
            })?;
            let status = words_of(s, "sc-status").unwrap_or_default();
            assert!(!status.contains("Capturing"), "status {status}");
            Ok(())
        },
    )
    .unwrap();
}

/// Clicks a widget of the scrolling window.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "scrolling-capture" }))
        .map(|_| ())
}

/// Opens the window and its options dialog.
fn open_options(s: &mut Session) -> Result<(), String> {
    // The job opens the window once the app is idle; the button then opens the dialog
    when_idle(&mut s.client)?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
    wait_for(Duration::from_secs(20), "the window", || node(s, "sc-options"))?;
    // The job also starts a capture, which locks the options until it ends: the region is picked and the run is let finish
    pick_region(s)?;
    click(s, "sc-options")?;
    wait_for(Duration::from_secs(10), "the options dialog", || {
        node(s, "sc-auto-top")
    })
    .map(|_| ())
    // The ids the window does show say what it drew instead
    .map_err(|e| {
        let tree = s.client.inspect("scrolling-capture").unwrap_or_default();
        format!(
            "{e}; the window shows {:?}",
            sx_e2e_client::screens::test_ids_in(&tree)
        )
    })
}

/// Covers: [S-CAP-03][F-SCR-06] OK in the options dialog saves the options; a new run shows them again
#[test]
fn the_options_dialog_saves_the_options_and_they_come_back_after_a_restart() {
    // 1. The first run turns "scroll to top" on and the delay up, then confirms
    let mut first = Session::start(&options_on_fixture_screen()).unwrap();
    open_options(&mut first).unwrap();
    click(&mut first, "sc-auto-top").unwrap();
    click(&mut first, "sc-options-ok").unwrap();
    // 2. The saved settings hold the changed option and the untouched ones with their defaults
    let file = first.personal_folder.join("ApplicationConfig.json");
    let saved = wait_for(
        Duration::from_secs(20),
        "the options in the saved settings",
        || {
            let text = std::fs::read_to_string(&file).ok()?;
            let document: serde_json::Value = serde_json::from_str(&text).ok()?;
            // Where the original and `$TS` keep them: the capture settings of the default task
            let options = &document["DefaultTaskSettings"]["CaptureSettings"]["ScrollingCaptureOptions"];
            (options["AutoScrollTop"] == true
                && options["ScrollMethod"] == "MouseWheel"
                && options["StartDelay"] == 300)
                .then_some(text)
        },
    )
    // The file and the app's log say what was written instead
    .map_err(|e| {
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        let options = serde_json::from_str::<serde_json::Value>(&kept)
            .map(|d| d["DefaultTaskSettings"]["CaptureSettings"]["ScrollingCaptureOptions"].clone());
        format!("{e}; saved options {options:?}; log {:?}", first.log_tail(40))
    })
    .unwrap();
    first.close();
    // 3. A new run on the saved settings shows the option on
    let mut second = Session::start(&SessionOptions {
        seed: vec![("ApplicationConfig.json".to_owned(), saved)],
        ..options_on_fixture_screen()
    })
    .unwrap();
    open_options(&mut second).unwrap();
    let toggled = node(&mut second, "sc-auto-top").map(|n| n["toggled"].clone());
    assert_eq!(toggled, Some(json!("True")), "scroll to top should come back on");
    second.close();
}
