//! E2E of the auto capture window on the real app (plan B-38/B-41, card R8-10; screen S-CAP-05, F-AUTO-02).
//!
//! Original: `AutoCaptureForm`. Ported from: `$TS` `apps/desktop/e2e/cov-b-auto-capture.test.ts`. The screen is the
//! one-display fixture, so a shot that fires never reads the real screen.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::pipeline::{configure_pipeline, read_clipboard};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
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

/// The node of the window with this id, `None` until it is drawn.
fn node(s: &mut Session, id: &str) -> Option<serde_json::Value> {
    let tree = s.client.inspect("auto-capture").ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// Whether a widget is drawn and enabled.
fn is_enabled(s: &mut Session, id: &str) -> Option<bool> {
    node(s, id).map(|n| n["enabled"].as_bool() == Some(true))
}

/// Covers: [S-CAP-05] [F-AUTO-02] the window shows Ready, locks its three options while a run is active and unlocks on Stop
#[test]
fn the_timing_options_lock_while_the_run_is_active_and_unlock_on_stop() {
    run_test(&APP, &options(), "auto_capture", "lock", |s| {
        when_idle(&mut s.client)?;
        // 1. The window opens from its job; the minimize option is off so a shot cannot hide the app
        trigger_job(
            &mut s.client,
            "auto_capture.configure",
            json!({ "minimizeToTray": false }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "AutoCapture" }))?;
        wait_for(Duration::from_secs(20), "the window", || {
            node(s, "auto-start-stop")
        })?;
        let status = node(s, "auto-status").and_then(|n| n["value"].as_str().map(str::to_owned));
        assert_eq!(status.as_deref(), Some("Ready"));
        // 2. All three options start enabled
        // Every option is enabled before a run
        for id in ["auto-repeat", "auto-minimize", "auto-wait"] {
            assert_eq!(is_enabled(s, id), Some(true), "{id} should start enabled");
        }
        // 3. Start locks them
        s.client.call(
            "ui.clickId",
            json!({ "id": "auto-start-stop", "viewport": "auto-capture" }),
        )?;
        wait_for(Duration::from_secs(10), "locked while running", || {
            (is_enabled(s, "auto-repeat") == Some(false)).then_some(())
        })?;
        // The other two follow the repeat box
        for id in ["auto-minimize", "auto-wait"] {
            assert_eq!(is_enabled(s, id), Some(false), "{id} should lock while running");
        }
        // 4. Stop unlocks them again
        s.client.call(
            "ui.clickId",
            json!({ "id": "auto-start-stop", "viewport": "auto-capture" }),
        )?;
        wait_for(Duration::from_secs(10), "unlocked after stop", || {
            (is_enabled(s, "auto-repeat") == Some(true)).then_some(())
        })?;
        // Likewise after Stop
        for id in ["auto-minimize", "auto-wait"] {
            assert_eq!(is_enabled(s, id), Some(true), "{id} should unlock after stop");
        }
        Ok(())
    })
    .unwrap();
}

/// Sets the after-capture tasks of the default task settings the way the settings window does, then starts a run that names
/// none: one shot comes after a second, the next a minute later, so a test sees exactly one.
fn start_run_with_default_tasks(s: &mut Session, tasks: &str) -> Result<(), String> {
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    sx_e2e_client::editor::set_setting(&mut s.client, "DefaultTaskSettings.AfterCaptureJob", json!(tasks))?;
    // The minimize option is off so a shot cannot hide the app
    trigger_job(
        &mut s.client,
        "auto_capture.configure",
        json!({ "minimizeToTray": false, "waitUpload": false }),
    )?;
    trigger_job(&mut s.client, "auto_capture.start", json!({})).map(|_| ())
}

/// Covers: [S-CAP-05] [F-AUTO-02] FR-23 (B-4): a shot is an image task of the pipeline, so it is saved in the screenshots
/// folder under the name pattern, not as `AutoCapture-<time>.png` in a fixed folder.
#[test]
fn auto_capture_shots_follow_the_screenshots_folder_and_name_pattern() {
    run_test(&APP, &options(), "auto_capture", "folder and name", |s| {
        start_run_with_default_tasks(s, "SaveImageToFile")?;
        let personal = s.personal_folder.clone();
        let saved = wait_for(Duration::from_secs(30), "the first shot", || {
            Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
        })?;
        trigger_job(&mut s.client, "auto_capture.stop", json!({}))?;
        // The file is the pattern's name (`shot` in the test setup), under the screenshots root of the settings
        assert_eq!(
            saved[0].file_name().and_then(|n| n.to_str()),
            Some("shot.png"),
            "{saved:?}"
        );
        assert!(saved[0].starts_with(personal.join("Screenshots")), "{saved:?}");
        // The picture is the 320 x 200 fixture screen
        let picture = image::open(&saved[0]).map_err(|e| e.to_string())?;
        assert_eq!((picture.width(), picture.height()), (320, 200));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CAP-05] [F-AUTO-02] FR-23 (B-4): the tasks of the default task settings run for a shot (Copy: the clipboard
/// holds the picture) and the ones that are not ticked do not (no file is saved).
#[test]
fn auto_capture_runs_the_after_capture_tasks_of_the_default_task_settings() {
    run_test(&APP, &options(), "auto_capture", "after capture tasks", |s| {
        start_run_with_default_tasks(s, "CopyImageToClipboard")?;
        let clip = wait_for(Duration::from_secs(30), "the shot on the clipboard", || {
            read_clipboard(&mut s.client).ok().filter(|c| c.has_image)
        })?;
        trigger_job(&mut s.client, "auto_capture.stop", json!({}))?;
        assert_eq!(clip.image_size, Some((320, 200)));
        // Save was not ticked
        assert!(
            screenshot_files(&s.personal_folder).is_empty(),
            "a file was saved"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CAP-05] [F-AUTO-02] FR-23 (`$TS` `flags.delete("AnnotateImage")`): nobody is there to annotate, so a default
/// that ticks the editor still saves the shot at once instead of waiting in the editor.
#[test]
fn auto_capture_drops_the_annotation_task_of_the_default_task_settings() {
    run_test(&APP, &options(), "auto_capture", "no annotate", |s| {
        start_run_with_default_tasks(s, "AnnotateImage, SaveImageToFile")?;
        // With the editor in the way the task would wait there and nothing would be saved
        let personal = s.personal_folder.clone();
        let saved = wait_for(
            Duration::from_secs(30),
            "the shot saved without the editor",
            || Some(screenshot_files(&personal)).filter(|f| !f.is_empty()),
        )?;
        trigger_job(&mut s.client, "auto_capture.stop", json!({}))?;
        assert_eq!(saved.len(), 1, "{saved:?}");
        Ok(())
    })
    .unwrap();
}

/// The application settings of a first run, once `read` finds what it waits for in them.
fn saved_settings(
    s: &Session,
    what: &str,
    read: impl Fn(&serde_json::Value) -> bool,
) -> Result<String, String> {
    // The settings document is the file the app writes in its personal folder
    let file = s.personal_folder.join("ApplicationConfig.json");
    // The write follows the change after a moment: the file is read until it holds what is asked
    wait_for(Duration::from_secs(20), what, || {
        let text = std::fs::read_to_string(&file).ok()?;
        let document: serde_json::Value = serde_json::from_str(&text).ok()?;
        read(&document).then_some(text)
    })
}

/// Opens the window of a session whose minimize option is read back from the settings.
fn open_window(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "AutoCapture" }))?;
    wait_for(Duration::from_secs(20), "the window", || {
        node(s, "auto-start-stop")
    })
    .map(|_| ())
}

/// Covers: [F-AUTO-01][F-AUTO-02] the three options and the region are saved when they change and come back after a restart
#[test]
fn the_options_are_saved_and_come_back_after_a_restart() {
    // 1. The first run changes the options and the region: all four reach ApplicationConfig.json
    let mut first = Session::start(&options()).unwrap();
    when_idle(&mut first.client).unwrap();
    trigger_job(
        &mut first.client,
        "auto_capture.configure",
        json!({ "repeatTime": 7.0, "minimizeToTray": false, "waitUpload": false }),
    )
    .unwrap();
    trigger_job(
        &mut first.client,
        "auto_capture.set_region",
        json!({ "region": { "x": 10, "y": 20, "width": 100, "height": 50 } }),
    )
    .unwrap();
    let saved = saved_settings(&first, "the options in the saved settings", |d| {
        d["AutoCaptureRepeatTime"] == 7.0
            && d["AutoCaptureMinimizeToTray"] == false
            && d["AutoCaptureWaitUpload"] == false
            && d["AutoCaptureRegion"]["Width"] == 100
    })
    .unwrap();
    first.close();
    // 2. A new run on the saved settings shows the window with the saved options
    let mut second = Session::start(&SessionOptions {
        seed: vec![("ApplicationConfig.json".to_owned(), saved)],
        ..options()
    })
    .unwrap();
    open_window(&mut second).unwrap();
    // The repeat time and both boxes are what the first run left
    let repeat = wait_for(Duration::from_secs(10), "the repeat time", || {
        node(&mut second, "auto-repeat").and_then(|n| n["value"].as_str().map(str::to_owned))
    })
    .unwrap();
    assert!(repeat.starts_with('7'), "the repeat time shows {repeat}");
    // Both boxes were saved as off
    for id in ["auto-minimize", "auto-wait"] {
        let toggled = node(&mut second, id).map(|n| n["toggled"].clone());
        assert_eq!(toggled, Some(json!("False")), "{id} should come back off");
    }
    // 3. The region shows as chosen, not as the full screen
    let region = node(&mut second, "auto-region-text").map(|n| n.to_string());
    assert!(
        region
            .as_deref()
            .is_some_and(|n| n.contains("100") && n.contains("50")),
        "the region text: {region:?}"
    );
    second.close();
}
